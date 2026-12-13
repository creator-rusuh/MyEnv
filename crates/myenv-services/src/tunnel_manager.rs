use async_trait::async_trait;
use myenv_core::env_file::is_app_debug_enabled_in_content;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::paths::{is_metadata_reparse_or_symlink, validate_local_path_no_reparse};
use myenv_core::platform::{validate_non_shell_executable, WIN32_CREATE_NO_WINDOW};
use myenv_core::proxy_secrets::{load_tunnel_token, validate_tunnel_profile_name};
use myenv_core::{new_uuid_v4, utc_now, utc_now_rfc3339};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{broadcast, oneshot};

/// Local database, cache, and search ports strictly blocked from public tunnel exposure (`33`).
pub const BLOCKED_TUNNEL_PORTS: &[u16] = &[
    3306,  // MySQL
    3307,  // MariaDB
    5432,  // PostgreSQL
    27017, // MongoDB
    6379,  // Redis
    11211, // Memcached
    6333,  // Qdrant HTTP
    6334,  // Qdrant gRPC
    9200,  // Elasticsearch HTTP
    9300,  // Elasticsearch Transport
];

/// Default quick tunnel auto-expiry duration (2 hours, `ARCHITECTURE.md §4.3 & §9 #7`).
pub const DEFAULT_QUICK_TUNNEL_EXPIRY_MINUTES: u32 = 120;

/// Maximum retained redacted log lines per tunnel session.
pub const MAX_TUNNEL_LOG_LINES: usize = 200;

/// Broadcast channel buffer capacity for live tunnel streaming (`Tauri v2 Channel`).
pub const TUNNEL_BROADCAST_CAPACITY: usize = 256;

fn default_quick_expiry_minutes() -> Option<u32> {
    Some(DEFAULT_QUICK_TUNNEL_EXPIRY_MINUTES)
}

/// Cloudflare Tunnel operating mode (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TunnelMode {
    Quick,
    Named,
}

/// Lifecycle state of a Cloudflared tunnel session (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TunnelState {
    Starting,
    Active,
    Stopping,
    Stopped,
    Expired,
    Error,
}

/// Stream source for live tunnel log events (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TunnelLogStream {
    Stdout,
    Stderr,
    System,
}

/// Pre-flight public exposure diagnostic (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelExposureCheck {
    pub local_url: String,
    pub target_port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_domain: Option<String>,
    pub app_debug_enabled: bool,
    pub blocked_database_port: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocked_reason: Option<String>,
    pub warnings: Vec<String>,
    pub recommended_expiry_minutes: u32,
}

/// Request payload for starting a Cloudflare Quick or Named Tunnel (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartTunnelRequest {
    pub mode: TunnelMode,
    pub local_url: String,
    #[serde(default)]
    pub site_id: Option<String>,
    #[serde(default)]
    pub site_domain: Option<String>,
    #[serde(default = "default_quick_expiry_minutes")]
    pub expiry_minutes: Option<u32>,
    #[serde(default)]
    pub token_profile_name: Option<String>,
    #[serde(default)]
    pub acknowledge_app_debug: Option<bool>,
}

/// Active or completed tunnel session snapshot (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelSessionRecord {
    pub id: String,
    pub mode: TunnelMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site_domain: Option<String>,
    pub local_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    pub state: TunnelState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub app_debug_warning: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expiry_minutes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at_utc: Option<String>,
    pub started_at_utc: String,
    pub recent_logs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

/// Streaming log event broadcast to Tauri v2 `Channel<TunnelLogEvent>` (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TunnelLogEvent {
    pub session_id: String,
    pub timestamp_utc: String,
    pub stream: TunnelLogStream,
    pub line: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<TunnelState>,
}

/// Share provider abstraction (`ARCHITECTURE.md §4.3`), implemented for **`cloudflared`** in v1.0.
#[async_trait]
pub trait ShareProvider: Send + Sync {
    fn provider_id(&self) -> &'static str;
    fn list_tunnels(&self) -> Vec<TunnelSessionRecord>;
    async fn start_tunnel(
        &self,
        data_dir: &Path,
        site_root: Option<&Path>,
        request: StartTunnelRequest,
    ) -> MyEnvResult<TunnelSessionRecord>;
    async fn stop_tunnel(&self, session_id: &str) -> MyEnvResult<TunnelSessionRecord>;
    async fn stop_all_tunnels(&self) -> usize;
}

/// Parses and validates a loopback local URL (`http://127.0.0.1:<port>`, `http://localhost:<port>`,
/// or `https://127.0.0.1:<port>`), returning `(normalized_url, target_port)`.
pub fn parse_and_validate_loopback_tunnel_url(raw: &str) -> MyEnvResult<(String, u16)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Tunnel localUrl must be a non-empty loopback URL (<= 512 chars)",
        ));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Tunnel localUrl must not contain whitespace or control characters",
        ));
    }

    let parsed = Url::parse(trimmed).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid tunnel localUrl '{trimmed}': {e}"),
        )
    })?;

    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Tunnel localUrl must use http:// or https://, got '{}'",
                parsed.scheme()
            ),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Embedded credentials are forbidden in tunnel localUrl",
        ));
    }

    let host_lower = parsed
        .host_str()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !matches!(
        host_lower.as_str(),
        "127.0.0.1" | "localhost" | "[::1]" | "::1"
    ) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Tunnel localUrl host '{host_lower}' is forbidden: only loopback addresses (127.0.0.1, localhost, ::1) may be shared"
            ),
        )
        .with_hint("Specify a local loopback target such as http://127.0.0.1:8080."));
    }

    let port = parsed.port_or_known_default().unwrap_or(80);
    if port == 0 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Tunnel target port cannot be 0",
        ));
    }

    Ok((trimmed.to_string(), port))
}

/// Checks whether exposing `local_url` (and optional `site_root`) hits a blocked database/cache
/// port or exposes a Laravel/PHP/Node app with `APP_DEBUG=true` in `.env` (`ARCHITECTURE.md §9 #7`).
pub fn check_site_exposure(
    _data_dir: &Path,
    site_root: Option<&Path>,
    site_id: Option<String>,
    site_domain: Option<String>,
    local_url: &str,
) -> MyEnvResult<TunnelExposureCheck> {
    let (normalized_url, target_port) = parse_and_validate_loopback_tunnel_url(local_url)?;
    let blocked_database_port = BLOCKED_TUNNEL_PORTS.contains(&target_port);
    let mut warnings = Vec::new();
    let blocked_reason = if blocked_database_port {
        let reason = format!(
            "Port {target_port} belongs to a local database, cache, or search engine and is hard-blocked from public tunnel exposure."
        );
        warnings.push(reason.clone());
        Some(reason)
    } else {
        None
    };

    let mut app_debug_enabled = false;
    if let Some(root) = site_root {
        let env_path = root.join(".env");
        if validate_local_path_no_reparse(&env_path).is_ok() {
            if let Ok(meta) = fs::symlink_metadata(&env_path) {
                if meta.is_file() && !is_metadata_reparse_or_symlink(&meta) {
                    if let Ok(content) = fs::read_to_string(&env_path) {
                        if is_app_debug_enabled_in_content(&content) {
                            app_debug_enabled = true;
                            warnings.push(
                                "APP_DEBUG=true detected in site .env: public exposure may leak stack traces, credentials, and environment variables. Disable APP_DEBUG or acknowledge the risk before sharing.".to_string(),
                            );
                        }
                    }
                }
            }
        }
    }

    let recommended_expiry_minutes = if app_debug_enabled {
        30
    } else {
        DEFAULT_QUICK_TUNNEL_EXPIRY_MINUTES
    };

    Ok(TunnelExposureCheck {
        local_url: normalized_url,
        target_port,
        site_id,
        site_domain,
        app_debug_enabled,
        blocked_database_port,
        blocked_reason,
        warnings,
        recommended_expiry_minutes,
    })
}

/// Extracts a `https://<slug>.trycloudflare.com` public URL from a `cloudflared` output line.
pub fn parse_trycloudflare_url(line: &str) -> Option<String> {
    let suffix = ".trycloudflare.com";
    let prefix = "https://";
    let mut search_from = 0usize;

    while let Some(rel_start) = line[search_from..].find(prefix) {
        let start = search_from + rel_start;
        let after_prefix = &line[start + prefix.len()..];
        if let Some(suffix_pos) = after_prefix.find(suffix) {
            let host_label = &after_prefix[..suffix_pos];
            let valid_label = !host_label.is_empty()
                && host_label.len() <= 63
                && !host_label.starts_with('-')
                && !host_label.ends_with('-')
                && host_label
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            let end_idx = start + prefix.len() + suffix_pos + suffix.len();
            let boundary_ok = line[end_idx..]
                .chars()
                .next()
                .map(|c| c.is_whitespace() || matches!(c, '|' | ')' | ']' | '"' | '\'' | ',' | '/'))
                .unwrap_or(true);
            if valid_label && boundary_ok {
                return Some(line[start..end_idx].to_string());
            }
        }
        search_from = start + prefix.len();
    }
    None
}

/// Redacts any secret tunnel token substrings and `--token` / `TUNNEL_TOKEN=` values from a log line.
pub fn redact_tunnel_secrets(line: &str, secrets: &[String]) -> String {
    let mut redacted = line.to_string();
    for secret in secrets {
        if !secret.is_empty() && redacted.contains(secret.as_str()) {
            redacted = redacted.replace(secret.as_str(), "[REDACTED_TOKEN]");
        }
    }

    // Defense-in-depth scrubbing for TUNNEL_TOKEN=<value> patterns
    if let Some(pos) = redacted.find("TUNNEL_TOKEN=") {
        let val_start = pos + "TUNNEL_TOKEN=".len();
        let val_end = redacted[val_start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ';' | ','))
            .map(|rel| val_start + rel)
            .unwrap_or(redacted.len());
        if val_end > val_start {
            redacted.replace_range(val_start..val_end, "[REDACTED_TOKEN]");
        }
    }

    // Defense-in-depth scrubbing for --token <value> patterns
    if let Some(pos) = redacted.find("--token ") {
        let val_start = pos + "--token ".len();
        let val_end = redacted[val_start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ';' | ','))
            .map(|rel| val_start + rel)
            .unwrap_or(redacted.len());
        if val_end > val_start {
            redacted.replace_range(val_start..val_end, "[REDACTED_TOKEN]");
        }
    }

    redacted
}

/// Resolves `<DataDir>\tools\cloudflared\cloudflared.exe` (or validated binary on PATH), rejecting
/// symlinks/reparse points and shell wrappers.
pub fn resolve_cloudflared_binary(data_dir: &Path) -> MyEnvResult<PathBuf> {
    let managed = data_dir
        .join("tools")
        .join("cloudflared")
        .join("cloudflared.exe");
    if validate_local_path_no_reparse(&managed).is_ok() {
        if let Ok(meta) = fs::symlink_metadata(&managed) {
            if meta.is_file() && !is_metadata_reparse_or_symlink(&meta) {
                validate_non_shell_executable(&managed.to_string_lossy())?;
                return Ok(managed);
            }
        }
    }

    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("cloudflared.exe");
            if validate_local_path_no_reparse(&candidate).is_ok() {
                if let Ok(meta) = fs::symlink_metadata(&candidate) {
                    if meta.is_file() && !is_metadata_reparse_or_symlink(&meta) {
                        validate_non_shell_executable(&candidate.to_string_lossy())?;
                        return Ok(candidate);
                    }
                }
            }
        }
    }

    Err(MyEnvError::new(
        ErrorCode::ErrProcessStartFailed,
        format!(
            "cloudflared.exe was not found at '{}' or in PATH",
            managed.display()
        ),
    )
    .with_hint("Install the bundled 'cloudflared' tool under <DataDir>\\tools\\cloudflared\\cloudflared.exe."))
}

struct ManagedTunnelState {
    record: TunnelSessionRecord,
    log_ring: VecDeque<String>,
    broadcast_tx: broadcast::Sender<TunnelLogEvent>,
    child: Arc<tokio::sync::Mutex<Option<Child>>>,
    cancel_expiry_tx: Option<oneshot::Sender<()>>,
}

impl ManagedTunnelState {
    fn snapshot(&self) -> TunnelSessionRecord {
        let mut rec = self.record.clone();
        rec.recent_logs = self.log_ring.iter().cloned().collect();
        rec
    }

    fn push_log(&mut self, stream: TunnelLogStream, line: String) {
        if self.log_ring.len() >= MAX_TUNNEL_LOG_LINES {
            self.log_ring.pop_front();
        }
        self.log_ring.push_back(line.clone());

        let event = TunnelLogEvent {
            session_id: self.record.id.clone(),
            timestamp_utc: utc_now_rfc3339(),
            stream,
            line,
            public_url: self.record.public_url.clone(),
            state: Some(self.record.state),
        };
        let _ = self.broadcast_tx.send(event);
    }
}

/// Manages active Cloudflare Quick & Named Tunnels (`cloudflared` only), enforcing DB port blocking,
/// `.env` `APP_DEBUG=true` exposure warnings, DPAPI `TUNNEL_TOKEN` env injection, bounded log
/// streaming (`broadcast`), Quick Tunnel auto-expiry, and zero-orphan cleanup on quit/drop.
#[derive(Clone)]
pub struct TunnelManager {
    sessions: Arc<Mutex<BTreeMap<String, ManagedTunnelState>>>,
    binary_override: Option<PathBuf>,
}

impl std::fmt::Debug for TunnelManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.sessions.lock().map(|m| m.len()).unwrap_or(0);
        f.debug_struct("TunnelManager")
            .field("provider", &"cloudflared")
            .field("session_count", &count)
            .finish()
    }
}

impl Default for TunnelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TunnelManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(BTreeMap::new())),
            binary_override: None,
        }
    }

    /// Creates a `TunnelManager` pointing to an explicit validated non-shell executable (useful for
    /// deterministic isolated testing without external network binaries).
    pub fn with_binary_override(binary_path: PathBuf) -> Self {
        Self {
            sessions: Arc::new(Mutex::new(BTreeMap::new())),
            binary_override: Some(binary_path),
        }
    }

    /// Subscribes to live [`TunnelLogEvent`] notifications for a session (used by Tauri v2 `Channel`
    /// streaming in `network_tunnel_stream_subscribe`), returning `(recent_backlog, receiver)`.
    pub fn subscribe_session(
        &self,
        session_id: &str,
    ) -> MyEnvResult<(Vec<TunnelLogEvent>, broadcast::Receiver<TunnelLogEvent>)> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| MyEnvError::internal("Tunnel manager lock poisoned"))?;
        let state = guard.get(session_id).ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Tunnel session '{session_id}' not found"),
            )
        })?;
        let backlog = state
            .log_ring
            .iter()
            .map(|line| TunnelLogEvent {
                session_id: state.record.id.clone(),
                timestamp_utc: state.record.started_at_utc.clone(),
                stream: TunnelLogStream::System,
                line: line.clone(),
                public_url: state.record.public_url.clone(),
                state: Some(state.record.state),
            })
            .collect();
        Ok((backlog, state.broadcast_tx.subscribe()))
    }

    /// Lists all tracked tunnel sessions sorted by `started_at_utc` desc.
    pub fn list_sessions(&self) -> Vec<TunnelSessionRecord> {
        let Ok(guard) = self.sessions.lock() else {
            return Vec::new();
        };
        let mut list: Vec<TunnelSessionRecord> = guard.values().map(|s| s.snapshot()).collect();
        list.sort_by(|a, b| b.started_at_utc.cmp(&a.started_at_utc));
        list
    }

    /// Starts a Quick or Named Cloudflare Tunnel with an optional explicit `expiry_duration_override`
    /// (used internally by `start_tunnel` and unit tests).
    async fn start_tunnel_internal(
        &self,
        data_dir: &Path,
        site_root: Option<&Path>,
        request: StartTunnelRequest,
        expiry_duration_override: Option<Duration>,
    ) -> MyEnvResult<TunnelSessionRecord> {
        let exposure = check_site_exposure(
            data_dir,
            site_root,
            request.site_id.clone(),
            request.site_domain.clone(),
            &request.local_url,
        )?;

        if exposure.blocked_database_port {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                exposure.blocked_reason.unwrap_or_else(|| {
                    format!(
                        "Port {} is a blocked database/cache port and cannot be exposed via tunnel",
                        exposure.target_port
                    )
                }),
            )
            .with_hint("Only expose web application HTTP/HTTPS ports, never local database or cache ports.")
            .with_detail("blockedDatabasePort", Value::Bool(true))
            .with_detail("targetPort", Value::from(exposure.target_port)));
        }

        if exposure.app_debug_enabled && !request.acknowledge_app_debug.unwrap_or(false) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "APP_DEBUG=true detected in site .env — explicit acknowledgement is required before starting a public tunnel",
            )
            .with_hint("Set APP_DEBUG=false in .env or re-submit with acknowledgeAppDebug=true.")
            .with_detail("appDebugEnabled", Value::Bool(true)));
        }

        let bin_path = if let Some(override_bin) = &self.binary_override {
            validate_local_path_no_reparse(override_bin)?;
            validate_non_shell_executable(&override_bin.to_string_lossy())?;
            if !override_bin.is_file() {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!(
                        "Configured tunnel binary override does not exist: '{}'",
                        override_bin.display()
                    ),
                ));
            }
            override_bin.clone()
        } else {
            resolve_cloudflared_binary(data_dir)?
        };

        let mut secrets_to_redact: Vec<String> = Vec::new();
        let mut cmd = Command::new(&bin_path);
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        #[cfg(windows)]
        {
            cmd.creation_flags(WIN32_CREATE_NO_WINDOW);
        }

        let (expiry_minutes, expires_at_utc, expiry_duration) = match request.mode {
            TunnelMode::Quick => {
                cmd.args(["tunnel", "--url", &exposure.local_url, "--no-autoupdate"]);
                let mins = request.expiry_minutes.filter(|&m| m > 0);
                let dur = expiry_duration_override
                    .or_else(|| mins.map(|m| Duration::from_secs(u64::from(m) * 60)));
                let exp_utc = dur.map(|d| {
                    let secs = i64::try_from(d.as_secs()).unwrap_or(7200);
                    (utc_now() + chrono::Duration::seconds(secs)).to_rfc3339()
                });
                (mins, exp_utc, dur)
            }
            TunnelMode::Named => {
                let raw_profile = request
                    .token_profile_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        MyEnvError::new(
                            ErrorCode::ErrConfigSyntaxInvalid,
                            "Named Cloudflare Tunnel requires a saved DPAPI tokenProfileName",
                        )
                        .with_hint("Save a Cloudflare Zero Trust token profile first via network_save_tunnel_token.")
                    })?;
                let profile_name = validate_tunnel_profile_name(raw_profile)?;
                let token = load_tunnel_token(data_dir, &profile_name)?;
                // SECURITY INVARIANT: pass token ONLY via env var TUNNEL_TOKEN, NEVER CLI args!
                cmd.env("TUNNEL_TOKEN", &token);
                cmd.args(["tunnel", "--no-autoupdate", "run"]);
                secrets_to_redact.push(token);
                (None, None, None)
            }
        };

        let mut child = cmd.spawn().map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "Failed starting cloudflared binary '{}': {e}",
                    bin_path.display()
                ),
            )
            .with_detail("executable", Value::String(bin_path.display().to_string()))
        })?;

        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let session_id = new_uuid_v4().to_string();
        let started_at_utc = utc_now_rfc3339();
        let (broadcast_tx, _) = broadcast::channel(TUNNEL_BROADCAST_CAPACITY);
        let child_arc = Arc::new(tokio::sync::Mutex::new(Some(child)));

        let (cancel_expiry_tx, cancel_expiry_rx) = oneshot::channel::<()>();

        let initial_record = TunnelSessionRecord {
            id: session_id.clone(),
            mode: request.mode,
            site_id: exposure.site_id,
            site_domain: exposure.site_domain,
            local_url: exposure.local_url.clone(),
            public_url: None,
            state: TunnelState::Starting,
            pid,
            app_debug_warning: exposure.app_debug_enabled,
            expiry_minutes,
            expires_at_utc,
            started_at_utc,
            recent_logs: Vec::new(),
            error_message: None,
        };

        {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|_| MyEnvError::internal("Tunnel manager lock poisoned"))?;
            let mut managed = ManagedTunnelState {
                record: initial_record.clone(),
                log_ring: VecDeque::with_capacity(MAX_TUNNEL_LOG_LINES),
                broadcast_tx,
                child: Arc::clone(&child_arc),
                cancel_expiry_tx: Some(cancel_expiry_tx),
            };
            managed.push_log(
                TunnelLogStream::System,
                format!(
                    "Started {:?} cloudflared tunnel targeting {} (PID {:?})",
                    request.mode, exposure.local_url, pid
                ),
            );
            guard.insert(session_id.clone(), managed);
        }

        // Spawn stdout/stderr redacted log capture tasks
        if let Some(out_pipe) = stdout {
            spawn_tunnel_stream_reader(
                Arc::clone(&self.sessions),
                session_id.clone(),
                TunnelLogStream::Stdout,
                out_pipe,
                secrets_to_redact.clone(),
            );
        }
        if let Some(err_pipe) = stderr {
            spawn_tunnel_stream_reader(
                Arc::clone(&self.sessions),
                session_id.clone(),
                TunnelLogStream::Stderr,
                err_pipe,
                secrets_to_redact,
            );
        }

        // Spawn optional auto-expiry timer for Quick tunnels
        if let Some(dur) = expiry_duration {
            let sessions_ref = Arc::clone(&self.sessions);
            let child_ref = Arc::clone(&child_arc);
            let sid = session_id.clone();
            tokio::spawn(async move {
                tokio::select! {
                    _ = cancel_expiry_rx => {
                        // Cancelled cleanly by manual stop
                    }
                    _ = tokio::time::sleep(dur) => {
                        kill_child_handle(&child_ref).await;
                        if let Ok(mut guard) = sessions_ref.lock() {
                            if let Some(st) = guard.get_mut(&sid) {
                                if !matches!(st.record.state, TunnelState::Stopped | TunnelState::Expired) {
                                    st.record.state = TunnelState::Expired;
                                    st.record.pid = None;
                                    st.push_log(
                                        TunnelLogStream::System,
                                        "Quick tunnel auto-expired and cloudflared process terminated cleanly.".to_string(),
                                    );
                                }
                            }
                        }
                    }
                }
            });
        }

        // Return freshly snapped record
        let guard = self
            .sessions
            .lock()
            .map_err(|_| MyEnvError::internal("Tunnel manager lock poisoned"))?;
        Ok(guard
            .get(&session_id)
            .map(ManagedTunnelState::snapshot)
            .unwrap_or(initial_record))
    }

    /// Synchronously terminates all remaining tunnel PIDs during `Drop` / shutdown fallback.
    pub fn force_kill_all_sync(&self) {
        if let Ok(mut guard) = self.sessions.lock() {
            for state in guard.values_mut() {
                if let Some(cancel) = state.cancel_expiry_tx.take() {
                    let _ = cancel.send(());
                }
                if let Some(pid) = state.record.pid.take() {
                    terminate_pid_sync_guarded(pid);
                }
                if !matches!(
                    state.record.state,
                    TunnelState::Stopped | TunnelState::Expired
                ) {
                    state.record.state = TunnelState::Stopped;
                }
            }
        }
    }
}

#[async_trait]
impl ShareProvider for TunnelManager {
    fn provider_id(&self) -> &'static str {
        "cloudflared"
    }

    fn list_tunnels(&self) -> Vec<TunnelSessionRecord> {
        self.list_sessions()
    }

    async fn start_tunnel(
        &self,
        data_dir: &Path,
        site_root: Option<&Path>,
        request: StartTunnelRequest,
    ) -> MyEnvResult<TunnelSessionRecord> {
        self.start_tunnel_internal(data_dir, site_root, request, None)
            .await
    }

    async fn stop_tunnel(&self, session_id: &str) -> MyEnvResult<TunnelSessionRecord> {
        let child_ref = {
            let mut guard = self
                .sessions
                .lock()
                .map_err(|_| MyEnvError::internal("Tunnel manager lock poisoned"))?;
            let state = guard.get_mut(session_id).ok_or_else(|| {
                MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!("Tunnel session '{session_id}' not found"),
                )
            })?;
            if let Some(cancel) = state.cancel_expiry_tx.take() {
                let _ = cancel.send(());
            }
            if !matches!(
                state.record.state,
                TunnelState::Stopped | TunnelState::Expired
            ) {
                state.record.state = TunnelState::Stopping;
            }
            Arc::clone(&state.child)
        };

        kill_child_handle(&child_ref).await;

        let mut guard = self
            .sessions
            .lock()
            .map_err(|_| MyEnvError::internal("Tunnel manager lock poisoned"))?;
        let state = guard.get_mut(session_id).ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Tunnel session '{session_id}' disappeared while stopping"),
            )
        })?;
        if state.record.state != TunnelState::Expired {
            state.record.state = TunnelState::Stopped;
        }
        state.record.pid = None;
        state.push_log(
            TunnelLogStream::System,
            "Tunnel stopped cleanly.".to_string(),
        );
        Ok(state.snapshot())
    }

    async fn stop_all_tunnels(&self) -> usize {
        let active_ids: Vec<String> = {
            let Ok(guard) = self.sessions.lock() else {
                return 0;
            };
            guard
                .values()
                .filter(|s| {
                    matches!(
                        s.record.state,
                        TunnelState::Starting | TunnelState::Active | TunnelState::Stopping
                    ) || s.record.pid.is_some()
                })
                .map(|s| s.record.id.clone())
                .collect()
        };

        let mut stopped_count = 0usize;
        for id in active_ids {
            if self.stop_tunnel(&id).await.is_ok() {
                stopped_count += 1;
            }
        }
        stopped_count
    }
}

impl Drop for TunnelManager {
    fn drop(&mut self) {
        // Only terminate when this is the final strong owner of the shared sessions map.
        if Arc::strong_count(&self.sessions) == 1 {
            self.force_kill_all_sync();
        }
    }
}

fn spawn_tunnel_stream_reader<R>(
    sessions: Arc<Mutex<BTreeMap<String, ManagedTunnelState>>>,
    session_id: String,
    stream_kind: TunnelLogStream,
    pipe: R,
    secrets: Vec<String>,
) where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(pipe).lines();
        while let Ok(Some(raw_line)) = lines.next_line().await {
            let clean_line = redact_tunnel_secrets(&raw_line, &secrets);
            let detected_url = parse_trycloudflare_url(&clean_line);
            if let Ok(mut guard) = sessions.lock() {
                if let Some(state) = guard.get_mut(&session_id) {
                    if let Some(url) = detected_url {
                        state.record.public_url = Some(url);
                        if state.record.state == TunnelState::Starting {
                            state.record.state = TunnelState::Active;
                        }
                    }
                    state.push_log(stream_kind, clean_line);
                } else {
                    break;
                }
            }
        }
    });
}

async fn kill_child_handle(child_arc: &Arc<tokio::sync::Mutex<Option<Child>>>) {
    let mut guard = child_arc.lock().await;
    if let Some(mut child) = guard.take() {
        let _ = child.start_kill();
        let _ = tokio::time::timeout(Duration::from_secs(3), child.wait()).await;
    }
}

#[cfg(windows)]
fn terminate_pid_sync_guarded(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    // Absolute PID 4 (HTTP.sys) & system PID guard (`ARCHITECTURE.md §9 #3`).
    if pid <= 4 {
        return;
    }
    // SAFETY: Targeted cleanup of a child tunnel PID spawned by this TunnelManager.
    let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if !handle.is_null() {
        unsafe {
            let _ = TerminateProcess(handle, 1);
            CloseHandle(handle);
        }
    }
}

#[cfg(not(windows))]
fn terminate_pid_sync_guarded(_pid: u32) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::supervisor::is_pid_running;
    use myenv_core::proxy_secrets::save_tunnel_token;
    use std::env;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn exposure_guard_detects_app_debug_and_hard_blocks_database_cache_ports() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-tunnel-exp-{}", new_uuid_v4())));
        let site_root = dir.0.join("shop");
        fs::create_dir_all(&site_root).unwrap();
        fs::write(site_root.join(".env"), "APP_NAME=Shop\nAPP_DEBUG=true\n").unwrap();

        let check = check_site_exposure(
            &dir.0,
            Some(&site_root),
            Some("site-1".to_string()),
            Some("shop.test".to_string()),
            "http://127.0.0.1:8080",
        )
        .unwrap();
        assert!(check.app_debug_enabled);
        assert!(!check.blocked_database_port);
        assert_eq!(check.target_port, 8080);
        assert_eq!(check.recommended_expiry_minutes, 30);
        assert!(!check.warnings.is_empty());

        // Hard-block all database/cache/search ports
        for db_port in [
            3306u16, 3307, 5432, 27017, 6379, 11211, 6333, 6334, 9200, 9300,
        ] {
            let db_check = check_site_exposure(
                &dir.0,
                None,
                None,
                None,
                &format!("http://127.0.0.1:{db_port}"),
            )
            .unwrap();
            assert!(
                db_check.blocked_database_port,
                "Expected port {db_port} to be hard-blocked"
            );
            assert!(db_check.blocked_reason.is_some());
        }

        // Non-loopback host rejected outright
        let non_loop =
            check_site_exposure(&dir.0, None, None, None, "http://192.168.1.10:8080").unwrap_err();
        assert_eq!(non_loop.code, ErrorCode::ErrConfigSyntaxInvalid);
    }

    #[test]
    fn parses_trycloudflare_urls_and_redacts_tokens_from_logs() {
        let sample = "2026-12-11T10:00:00Z INF |  https://amber-breeze-42.trycloudflare.com   |";
        assert_eq!(
            parse_trycloudflare_url(sample).as_deref(),
            Some("https://amber-breeze-42.trycloudflare.com")
        );
        assert_eq!(parse_trycloudflare_url("https://example.com"), None);

        let secret = "eyJ_SUPER_SECRET_CF_TOKEN_987654321".to_string();
        let raw_log = format!("starting tunnel with TUNNEL_TOKEN={secret} and --token {secret}");
        let clean = redact_tunnel_secrets(&raw_log, &[secret]);
        assert!(!clean.contains("SUPER_SECRET_CF_TOKEN"));
        assert!(clean.contains("[REDACTED_TOKEN]"));
    }

    #[tokio::test]
    async fn tunnel_manager_blocks_db_ports_enforces_app_debug_ack_and_cleans_up_on_stop_all() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-tunnel-mgr-{}", new_uuid_v4())));
        let site_root = dir.0.join("site");
        fs::create_dir_all(&site_root).unwrap();
        fs::write(site_root.join(".env"), "APP_DEBUG=true\n").unwrap();

        let ping_exe = PathBuf::from(r"C:\Windows\System32\ping.exe");
        let mgr = TunnelManager::with_binary_override(ping_exe);

        // 1. Database port :3306 hard-blocked before spawning anything
        let db_err = mgr
            .start_tunnel(
                &dir.0,
                None,
                StartTunnelRequest {
                    mode: TunnelMode::Quick,
                    local_url: "http://127.0.0.1:3306".to_string(),
                    site_id: None,
                    site_domain: None,
                    expiry_minutes: Some(30),
                    token_profile_name: None,
                    acknowledge_app_debug: Some(true),
                },
            )
            .await
            .unwrap_err();
        assert_eq!(db_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 2. APP_DEBUG=true without acknowledgement rejected cleanly
        let debug_err = mgr
            .start_tunnel(
                &dir.0,
                Some(&site_root),
                StartTunnelRequest {
                    mode: TunnelMode::Quick,
                    local_url: "http://127.0.0.1:8080".to_string(),
                    site_id: Some("s1".to_string()),
                    site_domain: Some("shop.test".to_string()),
                    expiry_minutes: Some(30),
                    token_profile_name: None,
                    acknowledge_app_debug: Some(false),
                },
            )
            .await
            .unwrap_err();
        assert_eq!(debug_err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(debug_err.message.contains("APP_DEBUG=true"));

        // 3. Named tunnel loads DPAPI token and injects TUNNEL_TOKEN cleanly; stop_all cleans up 0 orphans!
        save_tunnel_token(&dir.0, "prod-zero-trust", "cf_secret_token_value_abc").unwrap();
        let named = mgr
            .start_tunnel(
                &dir.0,
                Some(&site_root),
                StartTunnelRequest {
                    mode: TunnelMode::Named,
                    local_url: "http://127.0.0.1:8080".to_string(),
                    site_id: Some("s1".to_string()),
                    site_domain: Some("shop.test".to_string()),
                    expiry_minutes: None,
                    token_profile_name: Some("prod-zero-trust".to_string()),
                    acknowledge_app_debug: Some(true),
                },
            )
            .await
            .unwrap();
        assert_eq!(named.mode, TunnelMode::Named);
        assert!(named.app_debug_warning);
        let pid = named.pid.expect("spawned process should have PID");

        let stopped_count = mgr.stop_all_tunnels().await;
        assert_eq!(stopped_count, 1);
        assert!(
            !is_pid_running(pid),
            "Tunnel PID {pid} must not survive stop_all_tunnels"
        );

        // Verify token never appeared in any session logs
        for session in mgr.list_tunnels() {
            for log in &session.recent_logs {
                assert!(!log.contains("cf_secret_token_value_abc"));
            }
        }

        // 4. Quick tunnel auto-expiry kills process and transitions state to Expired with 0 orphans
        let quick = mgr
            .start_tunnel_internal(
                &dir.0,
                None,
                StartTunnelRequest {
                    mode: TunnelMode::Quick,
                    local_url: "http://127.0.0.1:8080".to_string(),
                    site_id: None,
                    site_domain: Some("demo.test".to_string()),
                    expiry_minutes: Some(120),
                    token_profile_name: None,
                    acknowledge_app_debug: Some(true),
                },
                Some(Duration::from_millis(120)),
            )
            .await
            .unwrap();
        let quick_pid = quick.pid.expect("quick tunnel process should have PID");
        assert!(quick.expires_at_utc.is_some());

        tokio::time::sleep(Duration::from_millis(350)).await;
        let expired_session = mgr
            .list_tunnels()
            .into_iter()
            .find(|s| s.id == quick.id)
            .unwrap();
        assert_eq!(expired_session.state, TunnelState::Expired);
        assert_eq!(expired_session.pid, None);
        assert!(
            !is_pid_running(quick_pid),
            "Expired quick tunnel PID {quick_pid} must be terminated"
        );
    }
}
