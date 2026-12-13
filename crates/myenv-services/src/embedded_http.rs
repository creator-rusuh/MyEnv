use crate::port_registry::{
    GlobalPortRegistry, PortBandTag, PortOwnerKind, PortProtocol, PORT_HTTP_SERVER,
};
use axum::extract::{Request, State};
use axum::http::{header, Method, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::Router;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::paths::{
    is_metadata_reparse_or_symlink, is_windows_reserved_device_name, validate_local_path_no_reparse,
};
use myenv_core::utc_now_rfc3339;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tower_http::services::ServeFile;
use tower_http::trace::TraceLayer;

/// Maximum retained HTTP access log entries in the bounded ring buffer.
pub const MAX_EMBEDDED_HTTP_LOGS: usize = 200;

/// Single access log entry recorded by [`EmbeddedHttpServer`] (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedHttpLogEntry {
    pub timestamp_utc: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub bytes_sent: u64,
}

/// Live status snapshot returned by `services_embedded_http_status` / `control` (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedHttpStatus {
    pub running: bool,
    pub bind_addr: String,
    pub port: u16,
    pub url: String,
    pub root_dir: String,
    pub directory_listing: bool,
    pub request_count: u64,
    pub recent_logs: Vec<EmbeddedHttpLogEntry>,
}

struct HttpSharedState {
    root_dir: PathBuf,
    directory_listing: bool,
    request_count: AtomicU64,
    recent_logs: Mutex<VecDeque<EmbeddedHttpLogEntry>>,
}

impl HttpSharedState {
    fn record_log(&self, method: &Method, path: &str, status: StatusCode, bytes_sent: u64) {
        self.request_count.fetch_add(1, Ordering::Relaxed);
        let entry = EmbeddedHttpLogEntry {
            timestamp_utc: utc_now_rfc3339(),
            method: method.as_str().to_string(),
            path: path.to_string(),
            status: status.as_u16(),
            bytes_sent,
        };
        if let Ok(mut guard) = self.recent_logs.lock() {
            if guard.len() >= MAX_EMBEDDED_HTTP_LOGS {
                guard.pop_front();
            }
            guard.push_back(entry);
        }
    }
}

struct RunningHttpHandle {
    bind_addr: String,
    port: u16,
    root_dir: PathBuf,
    directory_listing: bool,
    shared: Arc<HttpSharedState>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
}

/// Built-in Instant Static HTTP Server (`httpserver`, `axum` + `tower-http`) bound strictly to
/// `127.0.0.1:<port>` with strict root confinement and symlink/reparse blocking.
pub struct EmbeddedHttpServer {
    default_root: PathBuf,
    inner: Mutex<Option<RunningHttpHandle>>,
    last_config: Mutex<(PathBuf, u16, bool)>,
}

impl std::fmt::Debug for EmbeddedHttpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let status = self.status();
        f.debug_struct("EmbeddedHttpServer")
            .field("running", &status.running)
            .field("bind_addr", &status.bind_addr)
            .field("port", &status.port)
            .finish()
    }
}

impl EmbeddedHttpServer {
    pub fn new(default_root: PathBuf) -> Self {
        Self {
            default_root: default_root.clone(),
            inner: Mutex::new(None),
            last_config: Mutex::new((default_root, PORT_HTTP_SERVER, false)),
        }
    }

    /// Returns the live status snapshot without blocking async runtimes.
    pub fn status(&self) -> EmbeddedHttpStatus {
        if let Ok(guard) = self.inner.lock() {
            if let Some(handle) = guard.as_ref() {
                let request_count = handle.shared.request_count.load(Ordering::Relaxed);
                let recent_logs = handle
                    .shared
                    .recent_logs
                    .lock()
                    .map(|q| q.iter().cloned().collect())
                    .unwrap_or_default();
                return EmbeddedHttpStatus {
                    running: true,
                    bind_addr: handle.bind_addr.clone(),
                    port: handle.port,
                    url: format!("http://127.0.0.1:{}", handle.port),
                    root_dir: handle.root_dir.to_string_lossy().into_owned(),
                    directory_listing: handle.directory_listing,
                    request_count,
                    recent_logs,
                };
            }
        }

        let (root, port, listing) = self
            .last_config
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|_| (self.default_root.clone(), PORT_HTTP_SERVER, false));
        EmbeddedHttpStatus {
            running: false,
            bind_addr: format!("127.0.0.1:{port}"),
            port,
            url: format!("http://127.0.0.1:{port}"),
            root_dir: root.to_string_lossy().into_owned(),
            directory_listing: listing,
            request_count: 0,
            recent_logs: Vec::new(),
        }
    }

    /// Starts the embedded HTTP server bound strictly to `127.0.0.1:<port>` (accepts `port == 0`
    /// for ephemeral test ports). Registers non-zero ports inside [`GlobalPortRegistry`].
    pub async fn start(
        &self,
        root_dir: &Path,
        port: u16,
        directory_listing: bool,
        mut port_registry: Option<&mut GlobalPortRegistry>,
    ) -> MyEnvResult<EmbeddedHttpStatus> {
        validate_local_path_no_reparse(root_dir)?;
        let root_meta = fs::symlink_metadata(root_dir).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "HTTP root directory '{}' does not exist: {e}",
                    root_dir.display()
                ),
            )
        })?;
        if !root_meta.is_dir() || is_metadata_reparse_or_symlink(&root_meta) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "HTTP root '{}' must be a regular non-reparse directory",
                    root_dir.display()
                ),
            ));
        }

        // Stop any existing running instance cleanly first.
        let _ = self.stop(port_registry.as_deref_mut()).await;

        if port > 0 {
            if let Some(reg) = port_registry.as_deref_mut() {
                reg.reserve(
                    port,
                    PortProtocol::Tcp,
                    PortOwnerKind::BuiltinService,
                    "httpserver",
                    PortBandTag::Core,
                    false,
                )?;
            }
        }

        let bind_socket = SocketAddr::from(([127, 0, 0, 1], port));
        let listener = match TcpListener::bind(bind_socket).await {
            Ok(l) => l,
            Err(err) => {
                if let Some(reg) = port_registry {
                    reg.release_owner(PortOwnerKind::BuiltinService, "httpserver");
                }
                return Err(MyEnvError::new(
                    ErrorCode::ErrPortInUse,
                    format!("Failed binding Embedded HTTP Server on {bind_socket}: {err}"),
                ));
            }
        };

        let bound_addr = listener
            .local_addr()
            .map_err(|e| MyEnvError::from_io("Failed reading HTTP listener local_addr", e))?;
        let bound_port = bound_addr.port();

        let shared = Arc::new(HttpSharedState {
            root_dir: root_dir.to_path_buf(),
            directory_listing,
            request_count: AtomicU64::new(0),
            recent_logs: Mutex::new(VecDeque::with_capacity(MAX_EMBEDDED_HTTP_LOGS)),
        });

        let router = Router::new()
            .fallback(handle_static_request)
            .layer(TraceLayer::new_for_http())
            .with_state(Arc::clone(&shared));

        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let task = tokio::spawn(async move {
            let server = axum::serve(listener, router).with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            });
            let _ = server.await;
        });

        if let Ok(mut cfg) = self.last_config.lock() {
            *cfg = (root_dir.to_path_buf(), bound_port, directory_listing);
        }
        if let Ok(mut guard) = self.inner.lock() {
            *guard = Some(RunningHttpHandle {
                bind_addr: format!("127.0.0.1:{bound_port}"),
                port: bound_port,
                root_dir: root_dir.to_path_buf(),
                directory_listing,
                shared,
                shutdown_tx: Some(shutdown_tx),
                task,
            });
        }

        Ok(self.status())
    }

    /// Gracefully shuts down the embedded HTTP server and releases its port registration.
    pub async fn stop(
        &self,
        port_registry: Option<&mut GlobalPortRegistry>,
    ) -> MyEnvResult<EmbeddedHttpStatus> {
        let taken = self.inner.lock().ok().and_then(|mut g| g.take());
        if let Some(mut handle) = taken {
            if let Some(tx) = handle.shutdown_tx.take() {
                let _ = tx.send(());
            }
            let _ = tokio::time::timeout(std::time::Duration::from_secs(3), handle.task).await;
        }
        if let Some(reg) = port_registry {
            reg.release_owner(PortOwnerKind::BuiltinService, "httpserver");
        }
        Ok(self.status())
    }

    /// Synchronous best-effort shutdown signal for Drop / application exit hooks.
    pub fn signal_stop_sync(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(mut handle) = guard.take() {
                if let Some(tx) = handle.shutdown_tx.take() {
                    let _ = tx.send(());
                }
                handle.task.abort();
            }
        }
    }

    /// High-level `start` / `stop` / `restart` controller matching `services_embedded_http_control`.
    pub async fn control(
        &self,
        action: &str,
        root_dir: Option<&Path>,
        port: Option<u16>,
        directory_listing: Option<bool>,
        port_registry: Option<&mut GlobalPortRegistry>,
    ) -> MyEnvResult<EmbeddedHttpStatus> {
        let (prev_root, prev_port, prev_listing) = self
            .last_config
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|_| (self.default_root.clone(), PORT_HTTP_SERVER, false));
        let eff_root = root_dir.map(Path::to_path_buf).unwrap_or(prev_root);
        let eff_port = port.unwrap_or(prev_port);
        let eff_listing = directory_listing.unwrap_or(prev_listing);

        match action.trim().to_ascii_lowercase().as_str() {
            "start" | "restart" => {
                self.start(&eff_root, eff_port, eff_listing, port_registry)
                    .await
            }
            "stop" => self.stop(port_registry).await,
            other => Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Unsupported embedded HTTP action '{other}' (expected 'start', 'stop', or 'restart')"),
            )),
        }
    }
}

impl Drop for EmbeddedHttpServer {
    fn drop(&mut self) {
        self.signal_stop_sync();
    }
}

async fn handle_static_request(
    State(shared): State<Arc<HttpSharedState>>,
    req: Request,
) -> Response {
    let method = req.method().clone();
    let raw_path = req.uri().path().to_string();

    if method != Method::GET && method != Method::HEAD {
        shared.record_log(&method, &raw_path, StatusCode::METHOD_NOT_ALLOWED, 0);
        return (StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed").into_response();
    }

    let rel_segments = match sanitize_uri_segments(&raw_path) {
        Ok(segs) => segs,
        Err(status) => {
            shared.record_log(&method, &raw_path, status, 0);
            return (status, "Forbidden").into_response();
        }
    };

    let resolved = match resolve_confined_path(&shared.root_dir, &rel_segments) {
        Ok(Some(path)) => path,
        Ok(None) => {
            shared.record_log(&method, &raw_path, StatusCode::NOT_FOUND, 0);
            return (StatusCode::NOT_FOUND, "Not Found").into_response();
        }
        Err(status) => {
            shared.record_log(&method, &raw_path, status, 0);
            return (status, "Forbidden").into_response();
        }
    };

    let Ok(meta) = fs::symlink_metadata(&resolved) else {
        shared.record_log(&method, &raw_path, StatusCode::NOT_FOUND, 0);
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    };
    if is_metadata_reparse_or_symlink(&meta) {
        shared.record_log(&method, &raw_path, StatusCode::FORBIDDEN, 0);
        return (StatusCode::FORBIDDEN, "Forbidden").into_response();
    }

    if meta.is_dir() {
        for index_name in ["index.html", "index.htm"] {
            let candidate = resolved.join(index_name);
            if let Ok(idx_meta) = fs::symlink_metadata(&candidate) {
                if idx_meta.is_file() && !is_metadata_reparse_or_symlink(&idx_meta) {
                    return serve_file_with_logging(&shared, &method, &raw_path, candidate, req)
                        .await;
                }
            }
        }

        if shared.directory_listing {
            let html = render_safe_directory_listing(&raw_path, &resolved);
            let len = html.len() as u64;
            shared.record_log(&method, &raw_path, StatusCode::OK, len);
            let mut resp = Html(html).into_response();
            resp.headers_mut().insert(
                header::X_CONTENT_TYPE_OPTIONS,
                header::HeaderValue::from_static("nosniff"),
            );
            return resp;
        }

        shared.record_log(&method, &raw_path, StatusCode::FORBIDDEN, 0);
        return (StatusCode::FORBIDDEN, "Directory listing disabled").into_response();
    }

    if meta.is_file() {
        return serve_file_with_logging(&shared, &method, &raw_path, resolved, req).await;
    }

    shared.record_log(&method, &raw_path, StatusCode::FORBIDDEN, 0);
    (StatusCode::FORBIDDEN, "Forbidden").into_response()
}

async fn serve_file_with_logging(
    shared: &Arc<HttpSharedState>,
    method: &Method,
    raw_path: &str,
    file_path: PathBuf,
    req: Request,
) -> Response {
    let file_size = fs::symlink_metadata(&file_path)
        .map(|m| m.len())
        .unwrap_or(0);
    let mut svc = ServeFile::new(file_path);
    match svc.try_call(req).await {
        Ok(resp) => {
            let status = resp.status();
            let bytes = if *method == Method::HEAD {
                0
            } else {
                resp.headers()
                    .get(header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(file_size)
            };
            shared.record_log(method, raw_path, status, bytes);
            let mut out = resp.into_response();
            out.headers_mut().insert(
                header::X_CONTENT_TYPE_OPTIONS,
                header::HeaderValue::from_static("nosniff"),
            );
            out
        }
        Err(_) => {
            shared.record_log(method, raw_path, StatusCode::INTERNAL_SERVER_ERROR, 0);
            (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
        }
    }
}

fn sanitize_uri_segments(raw_path: &str) -> Result<Vec<String>, StatusCode> {
    if raw_path.contains('\0') || raw_path.contains('\\') {
        return Err(StatusCode::FORBIDDEN);
    }

    let decoded = percent_decode_utf8(raw_path).ok_or(StatusCode::FORBIDDEN)?;
    if decoded.contains('\0') || decoded.contains('\\') || decoded.contains(':') {
        return Err(StatusCode::FORBIDDEN);
    }

    let mut segments = Vec::new();
    for raw_seg in decoded.split('/') {
        if raw_seg.is_empty() {
            continue;
        }
        if raw_seg == "."
            || raw_seg == ".."
            || raw_seg.contains("..")
            || raw_seg.ends_with('.')
            || raw_seg.ends_with(' ')
            || raw_seg.chars().any(|c| c.is_control())
            || is_windows_reserved_device_name(raw_seg)
        {
            return Err(StatusCode::FORBIDDEN);
        }
        segments.push(raw_seg.to_string());
    }
    Ok(segments)
}

fn percent_decode_utf8(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_nibble(bytes[i + 1])?;
            let lo = hex_nibble(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn resolve_confined_path(
    root_dir: &Path,
    segments: &[String],
) -> Result<Option<PathBuf>, StatusCode> {
    let mut current = root_dir.to_path_buf();
    for seg in segments {
        current.push(seg);
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if is_metadata_reparse_or_symlink(&meta) {
                    return Err(StatusCode::FORBIDDEN);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(StatusCode::FORBIDDEN),
        }
    }
    if !current.starts_with(root_dir) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(Some(current))
}

fn render_safe_directory_listing(request_path: &str, dir_path: &Path) -> String {
    let escaped_title = escape_html(request_path);
    let mut rows = Vec::new();

    if let Ok(entries) = fs::read_dir(dir_path) {
        let mut names: Vec<(String, bool, u64)> = entries
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let meta = fs::symlink_metadata(&p).ok()?;
                if is_metadata_reparse_or_symlink(&meta) {
                    return None;
                }
                let name = e.file_name().to_string_lossy().into_owned();
                Some((name, meta.is_dir(), meta.len()))
            })
            .collect();
        names.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let base = if request_path.ends_with('/') {
            request_path.to_string()
        } else {
            format!("{request_path}/")
        };

        for (name, is_dir, size) in names {
            let display_name = if is_dir {
                format!("{name}/")
            } else {
                name.clone()
            };
            let href = format!("{base}{}", percent_encode_segment(&name));
            let escaped_href = escape_html(&href);
            let escaped_name = escape_html(&display_name);
            let size_label = if is_dir {
                "-".to_string()
            } else {
                format!("{size} B")
            };
            rows.push(format!(
                "<li><a href=\"{escaped_href}\">{escaped_name}</a> <span>({size_label})</span></li>"
            ));
        }
    }

    format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Index of {escaped_title}</title></head>\
         <body><h1>Index of {escaped_title}</h1><ul>{}</ul></body></html>",
        rows.join("")
    )
}

fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn percent_encode_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for &b in segment.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::new_uuid_v4;
    use std::env;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    async fn send_raw_http_get(port: u16, target: &str) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let req =
            format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut resp = Vec::new();
        stream.read_to_end(&mut resp).await.unwrap();
        String::from_utf8_lossy(&resp).into_owned()
    }

    #[tokio::test]
    async fn embedded_http_serves_files_escapes_listing_and_blocks_traversal() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-http-test-{}", new_uuid_v4())));
        let root = dir.0.join("www");
        fs::create_dir_all(&root).unwrap();
        fs::write(dir.0.join("secret.txt"), b"TOP_SECRET_OUTSIDE_ROOT").unwrap();
        fs::write(root.join("hello.txt"), b"Hello MyEnv Static HTTP!").unwrap();

        let server = EmbeddedHttpServer::new(root.clone());
        let status = server.start(&root, 0, true, None).await.unwrap();
        assert!(status.running);
        assert!(status.port > 0);

        // 1. Serves local file cleanly
        let ok_resp = send_raw_http_get(status.port, "/hello.txt").await;
        assert!(ok_resp.starts_with("HTTP/1.1 200 OK"), "resp: {ok_resp}");
        assert!(ok_resp.contains("Hello MyEnv Static HTTP!"));

        // 2. Blocks raw and percent-encoded ../ path traversal (403/404, NEVER leaks secret)
        for traversal in ["/../secret.txt", "/%2e%2e/secret.txt", "/..%5csecret.txt"] {
            let resp = send_raw_http_get(status.port, traversal).await;
            assert!(
                resp.starts_with("HTTP/1.1 403") || resp.starts_with("HTTP/1.1 404"),
                "Expected 403/404 for '{traversal}', got: {resp}"
            );
            assert!(!resp.contains("TOP_SECRET_OUTSIDE_ROOT"));
        }

        // 3. Directory listing renders cleanly
        let list_resp = send_raw_http_get(status.port, "/").await;
        assert!(list_resp.starts_with("HTTP/1.1 200 OK"));
        assert!(list_resp.contains("hello.txt"));

        let after = server.status();
        assert!(after.request_count >= 5);
        assert!(!after.recent_logs.is_empty());

        let stopped = server.stop(None).await.unwrap();
        assert!(!stopped.running);
    }
}
