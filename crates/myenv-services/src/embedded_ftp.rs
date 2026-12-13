use crate::port_registry::{
    GlobalPortRegistry, PortBandTag, PortOwnerKind, PortProtocol, PORT_FTP,
};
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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// Maximum retained FTP log lines in bounded ring buffer.
pub const MAX_EMBEDDED_FTP_LOGS: usize = 200;
const MAX_FTP_COMMAND_LINE_BYTES: usize = 4096;
const MAX_FTP_UPLOAD_BYTES: u64 = 256 * 1024 * 1024;
const DATA_ACCEPT_TIMEOUT: Duration = Duration::from_secs(5);
const CONTROL_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

/// Live status snapshot returned by `services_embedded_ftp_status` / `control` (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedFtpStatus {
    pub running: bool,
    pub bind_addr: String,
    pub port: u16,
    pub url: String,
    pub root_dir: String,
    pub read_only: bool,
    pub active_connections: usize,
    pub recent_logs: Vec<String>,
}

struct FtpSharedState {
    root_dir: PathBuf,
    read_only: bool,
    active_connections: AtomicUsize,
    recent_logs: Mutex<VecDeque<String>>,
}

impl FtpSharedState {
    fn log(&self, message: impl Into<String>) {
        let entry = format!("[{}] {}", utc_now_rfc3339(), message.into());
        if let Ok(mut guard) = self.recent_logs.lock() {
            if guard.len() >= MAX_EMBEDDED_FTP_LOGS {
                guard.pop_front();
            }
            guard.push_back(entry);
        }
    }
}

struct ConnectionCountGuard(Arc<FtpSharedState>);

impl ConnectionCountGuard {
    fn acquire(shared: Arc<FtpSharedState>) -> Self {
        shared.active_connections.fetch_add(1, Ordering::Relaxed);
        Self(shared)
    }
}

impl Drop for ConnectionCountGuard {
    fn drop(&mut self) {
        self.0.active_connections.fetch_sub(1, Ordering::Relaxed);
    }
}

struct RunningFtpHandle {
    bind_addr: String,
    port: u16,
    root_dir: PathBuf,
    read_only: bool,
    shared: Arc<FtpSharedState>,
    shutdown_tx: watch::Sender<bool>,
    task: JoinHandle<()>,
}

/// Pure-Rust async Tokio RFC 959 Passive-Mode Embedded FTP Server (`ftp-srv`) bound strictly to
/// `127.0.0.1:<port>` (default `2121`), enforcing root confinement and optional read-only mode.
pub struct EmbeddedFtpServer {
    default_root: PathBuf,
    inner: Mutex<Option<RunningFtpHandle>>,
    last_config: Mutex<(PathBuf, u16, bool)>,
}

impl std::fmt::Debug for EmbeddedFtpServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let st = self.status();
        f.debug_struct("EmbeddedFtpServer")
            .field("running", &st.running)
            .field("bind_addr", &st.bind_addr)
            .field("port", &st.port)
            .field("read_only", &st.read_only)
            .finish()
    }
}

impl EmbeddedFtpServer {
    pub fn new(default_root: PathBuf) -> Self {
        Self {
            default_root: default_root.clone(),
            inner: Mutex::new(None),
            last_config: Mutex::new((default_root, PORT_FTP, true)),
        }
    }

    pub fn status(&self) -> EmbeddedFtpStatus {
        if let Ok(guard) = self.inner.lock() {
            if let Some(handle) = guard.as_ref() {
                let active_connections = handle.shared.active_connections.load(Ordering::Relaxed);
                let recent_logs = handle
                    .shared
                    .recent_logs
                    .lock()
                    .map(|q| q.iter().cloned().collect())
                    .unwrap_or_default();
                return EmbeddedFtpStatus {
                    running: true,
                    bind_addr: handle.bind_addr.clone(),
                    port: handle.port,
                    url: format!("ftp://127.0.0.1:{}", handle.port),
                    root_dir: handle.root_dir.to_string_lossy().into_owned(),
                    read_only: handle.read_only,
                    active_connections,
                    recent_logs,
                };
            }
        }

        let (root, port, read_only) = self
            .last_config
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|_| (self.default_root.clone(), PORT_FTP, true));
        EmbeddedFtpStatus {
            running: false,
            bind_addr: format!("127.0.0.1:{port}"),
            port,
            url: format!("ftp://127.0.0.1:{port}"),
            root_dir: root.to_string_lossy().into_owned(),
            read_only,
            active_connections: 0,
            recent_logs: Vec::new(),
        }
    }

    /// Starts the passive-mode FTP server bound strictly to `127.0.0.1:<port>` (`0` permitted for tests).
    pub async fn start(
        &self,
        root_dir: &Path,
        port: u16,
        read_only: bool,
        mut port_registry: Option<&mut GlobalPortRegistry>,
    ) -> MyEnvResult<EmbeddedFtpStatus> {
        validate_local_path_no_reparse(root_dir)?;
        let meta = fs::symlink_metadata(root_dir).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "FTP root directory '{}' does not exist: {e}",
                    root_dir.display()
                ),
            )
        })?;
        if !meta.is_dir() || is_metadata_reparse_or_symlink(&meta) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "FTP root '{}' must be a regular non-reparse directory",
                    root_dir.display()
                ),
            ));
        }

        let _ = self.stop(port_registry.as_deref_mut()).await;

        if port > 0 {
            if let Some(reg) = port_registry.as_deref_mut() {
                reg.reserve(
                    port,
                    PortProtocol::Tcp,
                    PortOwnerKind::BuiltinService,
                    "ftp-srv",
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
                    reg.release_owner(PortOwnerKind::BuiltinService, "ftp-srv");
                }
                return Err(MyEnvError::new(
                    ErrorCode::ErrPortInUse,
                    format!("Failed binding Embedded FTP Server on {bind_socket}: {err}"),
                ));
            }
        };

        let bound_port = listener
            .local_addr()
            .map_err(|e| MyEnvError::from_io("Failed reading FTP listener local_addr", e))?
            .port();

        let shared = Arc::new(FtpSharedState {
            root_dir: root_dir.to_path_buf(),
            read_only,
            active_connections: AtomicUsize::new(0),
            recent_logs: Mutex::new(VecDeque::with_capacity(MAX_EMBEDDED_FTP_LOGS)),
        });
        shared.log(format!(
            "FTP server listening on 127.0.0.1:{bound_port} (read_only={read_only})"
        ));

        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        let shared_loop = Arc::clone(&shared);
        let task = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    accepted = listener.accept() => {
                        let Ok((stream, _peer)) = accepted else {
                            break;
                        };
                        let conn_shared = Arc::clone(&shared_loop);
                        let conn_shutdown = shutdown_rx.clone();
                        tokio::spawn(async move {
                            handle_ftp_client(stream, conn_shared, conn_shutdown).await;
                        });
                    }
                }
            }
        });

        if let Ok(mut cfg) = self.last_config.lock() {
            *cfg = (root_dir.to_path_buf(), bound_port, read_only);
        }
        if let Ok(mut guard) = self.inner.lock() {
            *guard = Some(RunningFtpHandle {
                bind_addr: format!("127.0.0.1:{bound_port}"),
                port: bound_port,
                root_dir: root_dir.to_path_buf(),
                read_only,
                shared,
                shutdown_tx,
                task,
            });
        }

        Ok(self.status())
    }

    pub async fn stop(
        &self,
        port_registry: Option<&mut GlobalPortRegistry>,
    ) -> MyEnvResult<EmbeddedFtpStatus> {
        let taken = self.inner.lock().ok().and_then(|mut g| g.take());
        if let Some(handle) = taken {
            let _ = handle.shutdown_tx.send(true);
            let _ = tokio::time::timeout(Duration::from_secs(3), handle.task).await;
        }
        if let Some(reg) = port_registry {
            reg.release_owner(PortOwnerKind::BuiltinService, "ftp-srv");
        }
        Ok(self.status())
    }

    pub fn signal_stop_sync(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(handle) = guard.take() {
                let _ = handle.shutdown_tx.send(true);
                handle.task.abort();
            }
        }
    }

    pub async fn control(
        &self,
        action: &str,
        root_dir: Option<&Path>,
        port: Option<u16>,
        read_only: Option<bool>,
        port_registry: Option<&mut GlobalPortRegistry>,
    ) -> MyEnvResult<EmbeddedFtpStatus> {
        let (prev_root, prev_port, prev_ro) = self
            .last_config
            .lock()
            .map(|c| c.clone())
            .unwrap_or_else(|_| (self.default_root.clone(), PORT_FTP, true));
        let eff_root = root_dir.map(Path::to_path_buf).unwrap_or(prev_root);
        let eff_port = port.unwrap_or(prev_port);
        let eff_ro = read_only.unwrap_or(prev_ro);

        match action.trim().to_ascii_lowercase().as_str() {
            "start" | "restart" => {
                self.start(&eff_root, eff_port, eff_ro, port_registry).await
            }
            "stop" => self.stop(port_registry).await,
            other => Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Unsupported embedded FTP action '{other}' (expected 'start', 'stop', or 'restart')"),
            )),
        }
    }
}

impl Drop for EmbeddedFtpServer {
    fn drop(&mut self) {
        self.signal_stop_sync();
    }
}

async fn handle_ftp_client(
    stream: TcpStream,
    shared: Arc<FtpSharedState>,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    let _guard = ConnectionCountGuard::acquire(Arc::clone(&shared));
    let (read_half, mut writer) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    if write_reply(&mut writer, "220 MyEnv Embedded FTP Server ready\r\n")
        .await
        .is_err()
    {
        return;
    }

    let mut logged_in = false;
    let mut cwd_segments: Vec<String> = Vec::new();
    let mut pasv_listener: Option<TcpListener> = None;
    let mut line_buf = Vec::with_capacity(256);

    loop {
        line_buf.clear();
        let read_res = tokio::select! {
            _ = shutdown_rx.changed() => {
                if *shutdown_rx.borrow() {
                    let _ = write_reply(&mut writer, "421 Server shutting down\r\n").await;
                    break;
                }
                continue;
            }
            res = tokio::time::timeout(
                CONTROL_IDLE_TIMEOUT,
                read_bounded_line(&mut reader, &mut line_buf, MAX_FTP_COMMAND_LINE_BYTES),
            ) => res,
        };

        let Ok(Ok(bytes_read)) = read_res else {
            break;
        };
        if bytes_read == 0 {
            break;
        }

        let raw_line = String::from_utf8_lossy(&line_buf);
        let trimmed = raw_line.trim_end_matches(['\r', '\n']).trim();
        if trimmed.is_empty() {
            continue;
        }

        let (verb_raw, arg_raw) = match trimmed.split_once(' ') {
            Some((v, a)) => (v, a.trim()),
            None => (trimmed, ""),
        };
        let verb = verb_raw.to_ascii_uppercase();

        match verb.as_str() {
            "USER" => {
                let display_user = if arg_raw.is_empty() {
                    "anonymous"
                } else {
                    arg_raw
                };
                shared.log(format!("USER {display_user}"));
                let _ = write_reply(
                    &mut writer,
                    "331 Anonymous/local dev login ok, send PASS\r\n",
                )
                .await;
            }
            "PASS" => {
                // Never log passwords
                logged_in = true;
                shared.log("PASS [REDACTED] -> 230");
                let _ = write_reply(&mut writer, "230 Logged in to MyEnv Embedded FTP\r\n").await;
            }
            "SYST" => {
                let _ = write_reply(&mut writer, "215 UNIX Type: L8\r\n").await;
            }
            "FEAT" => {
                let _ = write_reply(
                    &mut writer,
                    "211-Features:\r\n PASV\r\n UTF8\r\n SIZE\r\n211 End\r\n",
                )
                .await;
            }
            "OPTS" => {
                let _ = write_reply(&mut writer, "200 OK\r\n").await;
            }
            "NOOP" => {
                let _ = write_reply(&mut writer, "200 NOOP ok\r\n").await;
            }
            "TYPE" => {
                let _ = write_reply(&mut writer, "200 Type set\r\n").await;
            }
            "QUIT" => {
                let _ = write_reply(&mut writer, "221 Goodbye\r\n").await;
                break;
            }
            _ if !logged_in => {
                let _ = write_reply(&mut writer, "530 Please login with USER and PASS\r\n").await;
            }
            "PWD" | "XPWD" => {
                let display = format_virtual_path(&cwd_segments);
                let _ = write_reply(
                    &mut writer,
                    &format!("257 \"{display}\" is current directory\r\n"),
                )
                .await;
            }
            "CDUP" => {
                cwd_segments.pop();
                let display = format_virtual_path(&cwd_segments);
                let _ = write_reply(
                    &mut writer,
                    &format!("250 Directory changed to {display}\r\n"),
                )
                .await;
            }
            "CWD" => {
                match resolve_ftp_virtual_path(&shared.root_dir, &cwd_segments, arg_raw, false) {
                    Ok((new_segs, target_path)) => {
                        if target_path.is_dir() {
                            cwd_segments = new_segs;
                            let display = format_virtual_path(&cwd_segments);
                            shared.log(format!("CWD {display} -> 250"));
                            let _ = write_reply(
                                &mut writer,
                                &format!("250 Directory changed to {display}\r\n"),
                            )
                            .await;
                        } else {
                            let _ = write_reply(&mut writer, "550 Not a directory\r\n").await;
                        }
                    }
                    Err(msg) => {
                        shared.log(format!("CWD blocked: {msg}"));
                        let _ = write_reply(&mut writer, &format!("550 {msg}\r\n")).await;
                    }
                }
            }
            "PASV" => match TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).await {
                Ok(data_listener) => {
                    let port = data_listener.local_addr().map(|a| a.port()).unwrap_or(0);
                    let p1 = port >> 8;
                    let p2 = port & 0xFF;
                    pasv_listener = Some(data_listener);
                    let _ = write_reply(
                        &mut writer,
                        &format!("227 Entering Passive Mode (127,0,0,1,{p1},{p2})\r\n"),
                    )
                    .await;
                }
                Err(_) => {
                    let _ = write_reply(&mut writer, "425 Failed opening passive data socket\r\n")
                        .await;
                }
            },
            "SIZE" => {
                match resolve_ftp_virtual_path(&shared.root_dir, &cwd_segments, arg_raw, false) {
                    Ok((_, target_path)) => match fs::symlink_metadata(&target_path) {
                        Ok(meta) if meta.is_file() && !is_metadata_reparse_or_symlink(&meta) => {
                            let _ =
                                write_reply(&mut writer, &format!("213 {}\r\n", meta.len())).await;
                        }
                        _ => {
                            let _ = write_reply(&mut writer, "550 File not found\r\n").await;
                        }
                    },
                    Err(msg) => {
                        let _ = write_reply(&mut writer, &format!("550 {msg}\r\n")).await;
                    }
                }
            }
            "LIST" | "NLST" => {
                let target_arg = if arg_raw.starts_with('-') {
                    ""
                } else {
                    arg_raw
                };
                let resolved = if target_arg.is_empty() {
                    resolve_ftp_virtual_path(&shared.root_dir, &cwd_segments, "", false)
                } else {
                    resolve_ftp_virtual_path(&shared.root_dir, &cwd_segments, target_arg, false)
                };
                match resolved {
                    Ok((_, dir_path)) => {
                        let Some(listener) = pasv_listener.take() else {
                            let _ = write_reply(&mut writer, "425 Use PASV first\r\n").await;
                            continue;
                        };
                        let _ = write_reply(
                            &mut writer,
                            "150 Opening ASCII mode data connection for file list\r\n",
                        )
                        .await;
                        match tokio::time::timeout(DATA_ACCEPT_TIMEOUT, listener.accept()).await {
                            Ok(Ok((mut data_stream, _))) => {
                                let listing = build_directory_listing(&dir_path, verb == "NLST");
                                let _ = data_stream.write_all(listing.as_bytes()).await;
                                let _ = data_stream.shutdown().await;
                                shared.log(format!("{verb} -> 226"));
                                let _ = write_reply(&mut writer, "226 Transfer complete\r\n").await;
                            }
                            _ => {
                                let _ = write_reply(
                                    &mut writer,
                                    "425 Timed out accepting passive data connection\r\n",
                                )
                                .await;
                            }
                        }
                    }
                    Err(msg) => {
                        shared.log(format!("{verb} blocked: {msg}"));
                        let _ = write_reply(&mut writer, &format!("550 {msg}\r\n")).await;
                    }
                }
            }
            "RETR" => {
                match resolve_ftp_virtual_path(&shared.root_dir, &cwd_segments, arg_raw, false) {
                    Ok((_, file_path)) => {
                        let Ok(meta) = fs::symlink_metadata(&file_path) else {
                            let _ = write_reply(&mut writer, "550 File not found\r\n").await;
                            continue;
                        };
                        if !meta.is_file() || is_metadata_reparse_or_symlink(&meta) {
                            let _ = write_reply(&mut writer, "550 Not a regular file\r\n").await;
                            continue;
                        }
                        let Some(listener) = pasv_listener.take() else {
                            let _ = write_reply(&mut writer, "425 Use PASV first\r\n").await;
                            continue;
                        };
                        let _ = write_reply(
                            &mut writer,
                            &format!(
                                "150 Opening BINARY data connection ({} bytes)\r\n",
                                meta.len()
                            ),
                        )
                        .await;
                        match tokio::time::timeout(DATA_ACCEPT_TIMEOUT, listener.accept()).await {
                            Ok(Ok((mut data_stream, _))) => match tokio::fs::File::open(&file_path)
                                .await
                            {
                                Ok(mut file) => {
                                    if tokio::io::copy(&mut file, &mut data_stream).await.is_ok() {
                                        let _ = data_stream.shutdown().await;
                                        shared.log(format!("RETR {arg_raw} -> 226"));
                                        let _ =
                                            write_reply(&mut writer, "226 Transfer complete\r\n")
                                                .await;
                                    } else {
                                        let _ =
                                            write_reply(&mut writer, "426 Transfer aborted\r\n")
                                                .await;
                                    }
                                }
                                Err(_) => {
                                    let _ = write_reply(&mut writer, "550 Failed opening file\r\n")
                                        .await;
                                }
                            },
                            _ => {
                                let _ = write_reply(
                                    &mut writer,
                                    "425 Timed out accepting passive data connection\r\n",
                                )
                                .await;
                            }
                        }
                    }
                    Err(msg) => {
                        shared.log(format!("RETR blocked: {msg}"));
                        let _ = write_reply(&mut writer, &format!("550 {msg}\r\n")).await;
                    }
                }
            }
            "STOR" | "APPE" => {
                if shared.read_only {
                    shared.log(format!("{verb} {arg_raw} blocked (read-only mode)"));
                    let _ = write_reply(
                        &mut writer,
                        "550 Permission denied: server is in read-only mode\r\n",
                    )
                    .await;
                    continue;
                }
                match resolve_ftp_virtual_path(&shared.root_dir, &cwd_segments, arg_raw, true) {
                    Ok((_, target_path)) => {
                        let Some(listener) = pasv_listener.take() else {
                            let _ = write_reply(&mut writer, "425 Use PASV first\r\n").await;
                            continue;
                        };
                        let _ =
                            write_reply(&mut writer, "150 Ready to receive data connection\r\n")
                                .await;
                        match tokio::time::timeout(DATA_ACCEPT_TIMEOUT, listener.accept()).await {
                            Ok(Ok((data_stream, _))) => {
                                let mut limited = data_stream.take(MAX_FTP_UPLOAD_BYTES + 1);
                                let mut payload = Vec::new();
                                if limited.read_to_end(&mut payload).await.is_ok() {
                                    if payload.len() as u64 > MAX_FTP_UPLOAD_BYTES {
                                        let _ = write_reply(
                                            &mut writer,
                                            "552 Exceeded maximum upload size\r\n",
                                        )
                                        .await;
                                    } else if tokio::fs::write(&target_path, &payload).await.is_ok()
                                    {
                                        shared.log(format!(
                                            "{verb} {arg_raw} ({} B) -> 226",
                                            payload.len()
                                        ));
                                        let _ =
                                            write_reply(&mut writer, "226 Transfer complete\r\n")
                                                .await;
                                    } else {
                                        let _ =
                                            write_reply(&mut writer, "550 Write failed\r\n").await;
                                    }
                                } else {
                                    let _ =
                                        write_reply(&mut writer, "426 Transfer aborted\r\n").await;
                                }
                            }
                            _ => {
                                let _ = write_reply(
                                    &mut writer,
                                    "425 Timed out accepting passive data connection\r\n",
                                )
                                .await;
                            }
                        }
                    }
                    Err(msg) => {
                        shared.log(format!("{verb} blocked: {msg}"));
                        let _ = write_reply(&mut writer, &format!("550 {msg}\r\n")).await;
                    }
                }
            }
            "DELE" => {
                if shared.read_only {
                    shared.log(format!("DELE {arg_raw} blocked (read-only mode)"));
                    let _ = write_reply(
                        &mut writer,
                        "550 Permission denied: server is in read-only mode\r\n",
                    )
                    .await;
                    continue;
                }
                match resolve_ftp_virtual_path(&shared.root_dir, &cwd_segments, arg_raw, false) {
                    Ok((_, target_path)) => match fs::symlink_metadata(&target_path) {
                        Ok(meta) if meta.is_file() && !is_metadata_reparse_or_symlink(&meta) => {
                            if fs::remove_file(&target_path).is_ok() {
                                shared.log(format!("DELE {arg_raw} -> 250"));
                                let _ = write_reply(&mut writer, "250 File deleted\r\n").await;
                            } else {
                                let _ = write_reply(&mut writer, "550 Delete failed\r\n").await;
                            }
                        }
                        _ => {
                            let _ = write_reply(&mut writer, "550 File not found\r\n").await;
                        }
                    },
                    Err(msg) => {
                        let _ = write_reply(&mut writer, &format!("550 {msg}\r\n")).await;
                    }
                }
            }
            "MKD" | "XMKD" | "RMD" | "XRMD" | "RNFR" | "RNTO" if shared.read_only => {
                let _ = write_reply(
                    &mut writer,
                    "550 Permission denied: server is in read-only mode\r\n",
                )
                .await;
            }
            _ => {
                let _ = write_reply(&mut writer, "502 Command not implemented\r\n").await;
            }
        }
    }
}

async fn write_reply(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    reply: &str,
) -> std::io::Result<()> {
    writer.write_all(reply.as_bytes()).await?;
    writer.flush().await
}

async fn read_bounded_line<R: AsyncBufReadExt + Unpin>(
    reader: &mut R,
    out: &mut Vec<u8>,
    max_bytes: usize,
) -> std::io::Result<usize> {
    let mut total = 0usize;
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return Ok(total);
        }
        let newline_pos = available.iter().position(|&b| b == b'\n');
        let to_take = match newline_pos {
            Some(pos) => pos + 1,
            None => available.len(),
        };
        if total + to_take > max_bytes {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "FTP command line exceeds maximum length",
            ));
        }
        out.extend_from_slice(&available[..to_take]);
        reader.consume(to_take);
        total += to_take;
        if newline_pos.is_some() {
            return Ok(total);
        }
    }
}

fn format_virtual_path(segments: &[String]) -> String {
    if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    }
}

/// Strictly resolves an FTP path argument confined inside `root_dir`, rejecting `..`, `\`, `:`,
/// Windows reserved device names, and any symlink or NTFS reparse point along the path.
fn resolve_ftp_virtual_path(
    root_dir: &Path,
    cwd_segments: &[String],
    raw_arg: &str,
    allow_missing_leaf: bool,
) -> Result<(Vec<String>, PathBuf), String> {
    if raw_arg.contains('\0')
        || raw_arg.contains('\r')
        || raw_arg.contains('\n')
        || raw_arg.contains('\\')
        || raw_arg.contains(':')
    {
        return Err("Access denied: forbidden path characters".to_string());
    }

    let mut segments = if raw_arg.starts_with('/') {
        Vec::new()
    } else {
        cwd_segments.to_vec()
    };

    for part in raw_arg.split('/') {
        if part.is_empty() {
            continue;
        }
        if part == "." || part == ".." || part.contains("..") {
            return Err("Access denied: path traversal blocked".to_string());
        }
        if part.ends_with('.') || part.ends_with(' ') || is_windows_reserved_device_name(part) {
            return Err("Access denied: unsafe Windows filename".to_string());
        }
        segments.push(part.to_string());
    }

    let mut current = root_dir.to_path_buf();
    let total_segs = segments.len();
    for (idx, seg) in segments.iter().enumerate() {
        current.push(seg);
        let is_leaf = idx + 1 == total_segs;
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                if is_metadata_reparse_or_symlink(&meta) {
                    return Err("Access denied: symlink or reparse point blocked".to_string());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if !(allow_missing_leaf && is_leaf) {
                    return Err("File or directory not found".to_string());
                }
            }
            Err(_) => return Err("Access denied".to_string()),
        }
    }

    if !current.starts_with(root_dir) {
        return Err("Access denied: path escaped root directory".to_string());
    }
    Ok((segments, current))
}

fn build_directory_listing(dir_path: &Path, names_only: bool) -> String {
    let Ok(entries) = fs::read_dir(dir_path) else {
        return String::new();
    };
    let mut rows: Vec<(String, bool, u64)> = entries
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let meta = fs::symlink_metadata(&p).ok()?;
            if is_metadata_reparse_or_symlink(&meta) {
                return None;
            }
            Some((
                e.file_name().to_string_lossy().into_owned(),
                meta.is_dir(),
                meta.len(),
            ))
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out = String::new();
    for (name, is_dir, size) in rows {
        if names_only {
            out.push_str(&format!("{name}\r\n"));
        } else {
            let mode = if is_dir { "drwxr-xr-x" } else { "-rw-r--r--" };
            out.push_str(&format!(
                "{mode} 1 myenv myenv {size:>10} Jan 01 00:00 {name}\r\n"
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::new_uuid_v4;
    use std::env;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    async fn read_ftp_line(reader: &mut BufReader<tokio::net::tcp::OwnedReadHalf>) -> String {
        let mut s = String::new();
        reader.read_line(&mut s).await.unwrap();
        s
    }

    fn parse_pasv_port(reply: &str) -> u16 {
        let open = reply.find('(').unwrap();
        let close = reply.find(')').unwrap();
        let nums: Vec<u16> = reply[open + 1..close]
            .split(',')
            .map(|n| n.trim().parse::<u16>().unwrap())
            .collect();
        (nums[4] << 8) | nums[5]
    }

    #[tokio::test]
    async fn embedded_ftp_serves_list_retr_blocks_traversal_and_blocks_stor_when_readonly() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ftp-test-{}", new_uuid_v4())));
        let root = dir.0.join("ftp-root");
        fs::create_dir_all(&root).unwrap();
        fs::write(dir.0.join("outside.txt"), b"OUTSIDE_SECRET").unwrap();
        fs::write(root.join("readme.txt"), b"MyEnv FTP payload 2026").unwrap();

        let server = EmbeddedFtpServer::new(root.clone());
        let st = server.start(&root, 0, true, None).await.unwrap();
        assert!(st.running);
        assert!(st.read_only);

        let stream = TcpStream::connect(("127.0.0.1", st.port)).await.unwrap();
        let (read_half, mut writer) = stream.into_split();
        let mut reader = BufReader::new(read_half);

        // Greeting + login
        assert!(read_ftp_line(&mut reader).await.starts_with("220"));
        writer.write_all(b"USER anonymous\r\n").await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("331"));
        writer.write_all(b"PASS secretpass\r\n").await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("230"));

        // PASV + LIST
        writer.write_all(b"PASV\r\n").await.unwrap();
        let pasv1 = read_ftp_line(&mut reader).await;
        assert!(pasv1.starts_with("227"));
        let data_port1 = parse_pasv_port(&pasv1);
        let mut data1 = TcpStream::connect(("127.0.0.1", data_port1)).await.unwrap();
        writer.write_all(b"LIST\r\n").await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("150"));
        let mut list_buf = Vec::new();
        data1.read_to_end(&mut list_buf).await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("226"));
        assert!(String::from_utf8_lossy(&list_buf).contains("readme.txt"));

        // PASV + RETR
        writer.write_all(b"PASV\r\n").await.unwrap();
        let pasv2 = read_ftp_line(&mut reader).await;
        let data_port2 = parse_pasv_port(&pasv2);
        let mut data2 = TcpStream::connect(("127.0.0.1", data_port2)).await.unwrap();
        writer.write_all(b"RETR readme.txt\r\n").await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("150"));
        let mut file_buf = Vec::new();
        data2.read_to_end(&mut file_buf).await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("226"));
        assert_eq!(file_buf, b"MyEnv FTP payload 2026");

        // Block ../ traversal on RETR & CWD
        writer.write_all(b"RETR ../outside.txt\r\n").await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("550"));
        writer.write_all(b"CWD ..\r\n").await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("550"));

        // Block STOR in read_only mode
        writer.write_all(b"STOR upload.txt\r\n").await.unwrap();
        let stor_reply = read_ftp_line(&mut reader).await;
        assert!(stor_reply.starts_with("550"));
        assert!(stor_reply.contains("read-only"));
        assert!(!root.join("upload.txt").exists());

        writer.write_all(b"QUIT\r\n").await.unwrap();
        assert!(read_ftp_line(&mut reader).await.starts_with("221"));

        // Logs must never echo the password
        let status_after = server.status();
        assert!(status_after
            .recent_logs
            .iter()
            .all(|l| !l.contains("secretpass")));

        let stopped = server.stop(None).await.unwrap();
        assert!(!stopped.running);
    }
}
