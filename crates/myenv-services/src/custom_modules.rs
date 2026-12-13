use crate::downloader::{validate_sha256_hex, verify_file_sha256};
use crate::port_registry::{GlobalPortRegistry, PortBandTag, PortOwnerKind, PortProtocol};
use crate::supervisor::ProcessSupervisor;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::paths::{is_windows_reserved_device_name, validate_local_path_no_reparse};
use myenv_core::platform::{validate_non_shell_executable, NonShellCommand};
use myenv_core::{new_uuid_v4, utc_now_rfc3339};
use reqwest::Url;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Additional living-off-the-land Windows binaries strictly forbidden as Custom User Modules
/// (`ARCHITECTURE.md §9 #2`, `43`).
const FORBIDDEN_CUSTOM_MODULE_BINARIES: &[&str] = &[
    "rundll32",
    "rundll32.exe",
    "regsvr32",
    "regsvr32.exe",
    "certutil",
    "certutil.exe",
    "bitsadmin",
    "bitsadmin.exe",
];

const EXTRA_FORBIDDEN_EXEC_CHARS: &[char] = &['$', '^'];
const MAX_CUSTOM_MODULE_ARGS: usize = 256;
const MAX_CUSTOM_MODULE_ARG_BYTES: usize = 8192;
const ONESHOT_EXECUTION_TIMEOUT: Duration = Duration::from_secs(30);
const ONESHOT_PREVIEW_MAX_BYTES: usize = 8192;

/// Execution mode for a Custom User Module (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomModuleRunMode {
    Daemon,
    Oneshot,
}

impl CustomModuleRunMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Daemon => "daemon",
            Self::Oneshot => "oneshot",
        }
    }

    pub fn parse_str(raw: &str) -> MyEnvResult<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "daemon" => Ok(Self::Daemon),
            "oneshot" => Ok(Self::Oneshot),
            other => Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid custom module runMode '{other}' (expected 'daemon' or 'oneshot')"),
            )),
        }
    }
}

/// Live runtime state of a Custom User Module (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomModuleRuntimeState {
    Running,
    Stopped,
    Error,
}

/// Lifecycle control action for a Custom User Module (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CustomModuleAction {
    Start,
    Stop,
    Restart,
}

impl CustomModuleAction {
    pub fn parse_str(raw: &str) -> MyEnvResult<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "start" => Ok(Self::Start),
            "stop" => Ok(Self::Stop),
            "restart" => Ok(Self::Restart),
            other => Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid custom module action '{other}' (expected 'start', 'stop', or 'restart')"),
            )),
        }
    }
}

/// Persisted + live-enriched Custom User Module record (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomModuleRecord {
    pub id: String,
    pub label: String,
    pub category: String,
    pub run_mode: CustomModuleRunMode,
    pub is_tray: bool,
    pub executable: String,
    pub args: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declared_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub healthcheck_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256_expected: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid_file_path: Option<String>,
    pub config_paths: Vec<String>,
    pub log_paths: Vec<String>,
    pub runtime_state: CustomModuleRuntimeState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub running_pid: Option<u32>,
    pub created_at: String,
}

/// Input payload for creating or updating a Custom User Module (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertCustomModuleRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub label: String,
    pub category: String,
    pub run_mode: CustomModuleRunMode,
    pub is_tray: bool,
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default)]
    pub declared_port: Option<u16>,
    #[serde(default)]
    pub healthcheck_url: Option<String>,
    #[serde(default)]
    pub sha256_expected: Option<String>,
    #[serde(default)]
    pub config_paths: Vec<String>,
    #[serde(default)]
    pub log_paths: Vec<String>,
}

/// Result returned by `control_custom_module` (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomModuleControlResult {
    pub module: CustomModuleRecord,
    pub action: CustomModuleAction,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stdout_preview: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stderr_preview: Option<String>,
    pub message: String,
}

/// Validates a custom module identifier (`^[A-Za-z0-9_-]{1,64}$`).
pub fn validate_custom_module_id(id: &str) -> MyEnvResult<String> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Custom module ID must be 1..=64 ASCII characters",
        ));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        || is_windows_reserved_device_name(trimmed)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid custom module ID '{trimmed}'"),
        ));
    }
    Ok(trimmed.to_string())
}

/// Enforces all hard security invariants for Custom User Module executables (`ARCHITECTURE.md §9 #2`):
/// - Rejects shell interpreters (`cmd`, `powershell`, `pwsh`, `bash`, `sh`, `wscript`, `cscript`,
///   `mshta`, `rundll32`, etc.) and script extensions (`.bat`, `.cmd`, `.ps1`, `.vbs`, ...).
/// - Rejects shell metacharacters, NUL/CR/LF control characters, UNC paths, ADS, `..`, and reparse points.
pub fn validate_custom_module_executable(executable: &str) -> MyEnvResult<()> {
    let trimmed = executable.trim();
    if trimmed.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            "Custom module executable path cannot be empty",
        ));
    }
    if trimmed
        .chars()
        .any(|c| EXTRA_FORBIDDEN_EXEC_CHARS.contains(&c))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            format!("Forbidden shell metacharacter in custom module executable '{trimmed}'"),
        ));
    }

    // Core non-shell guard (blocks cmd, powershell, pwsh, bash, sh, wscript, cscript, mshta,
    // script extensions, ADS, trailing dot/space, metacharacters).
    validate_non_shell_executable(trimmed)?;

    // Block additional Windows proxy execution binaries (rundll32, regsvr32, certutil, bitsadmin).
    let file_name = Path::new(trimmed)
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| trimmed.to_ascii_lowercase());
    let stem = file_name.strip_suffix(".exe").unwrap_or(&file_name);
    if FORBIDDEN_CUSTOM_MODULE_BINARIES
        .iter()
        .any(|&blocked| file_name == blocked || stem == blocked)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            format!(
                "System proxy executable '{trimmed}' is strictly forbidden as a Custom User Module"
            ),
        )
        .with_hint("Specify your target application executable binary directly with an explicit args[] array."));
    }

    // Enforce absolute local path with zero symlinks / NTFS reparse points in ancestry.
    validate_local_path_no_reparse(Path::new(trimmed))?;
    Ok(())
}

/// Validates an optional Custom User Module healthcheck URL (loopback HTTP/HTTPS only).
pub fn validate_custom_module_healthcheck_url(raw: &str) -> MyEnvResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let parsed = Url::parse(trimmed).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid healthcheckUrl '{trimmed}': {e}"),
        )
    })?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Custom module healthcheckUrl must use http:// or https://",
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Embedded credentials are forbidden inside healthcheckUrl",
        ));
    }
    let is_loopback = matches!(
        parsed.host_str().map(str::to_ascii_lowercase).as_deref(),
        Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
    );
    if !is_loopback {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Custom module healthcheckUrl host must be loopback (127.0.0.1 or localhost), got '{trimmed}'"
            ),
        )
        .with_hint("Point healthcheckUrl to a local loopback endpoint such as http://127.0.0.1:8090/health."));
    }
    Ok(trimmed.to_string())
}

fn supervised_id_for(module_id: &str) -> String {
    format!("custom:{module_id}")
}

fn validate_args_list(args: &[String]) -> MyEnvResult<()> {
    if args.len() > MAX_CUSTOM_MODULE_ARGS {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Custom module args count exceeds maximum ({MAX_CUSTOM_MODULE_ARGS})"),
        ));
    }
    for arg in args {
        if arg.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                "NUL bytes are forbidden in custom module arguments",
            ));
        }
        if arg.len() > MAX_CUSTOM_MODULE_ARG_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Custom module argument exceeds maximum length ({MAX_CUSTOM_MODULE_ARG_BYTES} bytes)"),
            ));
        }
    }
    Ok(())
}

/// Lists all persisted Custom User Modules from SQLite table `custom_modules`, enriched with live
/// process state from [`ProcessSupervisor`].
pub fn list_custom_modules(
    conn: &Connection,
    supervisor: &mut ProcessSupervisor,
) -> MyEnvResult<Vec<CustomModuleRecord>> {
    let live_procs = supervisor.list_processes();
    let mut stmt = conn
        .prepare(
            "SELECT id, label, category, run_mode, is_tray, executable, args_json, working_dir,
                    declared_port, healthcheck_url, sha256_expected, pid_file_path,
                    config_paths_json, log_paths_json, created_at
             FROM custom_modules
             ORDER BY created_at DESC, label ASC",
        )
        .map_err(|e| MyEnvError::internal(format!("Failed preparing custom_modules query: {e}")))?;

    let rows = stmt
        .query_map([], decode_custom_module_row)
        .map_err(|e| MyEnvError::internal(format!("Failed querying custom_modules: {e}")))?;

    let mut out = Vec::new();
    for row in rows {
        let mut rec = row.map_err(|e| {
            MyEnvError::internal(format!("Failed decoding custom_modules row: {e}"))
        })?;
        enrich_runtime_state(&mut rec, &live_procs);
        out.push(rec);
    }
    Ok(out)
}

/// Loads a single Custom User Module by ID enriched with live process state.
pub fn get_custom_module(
    conn: &Connection,
    module_id: &str,
    supervisor: &mut ProcessSupervisor,
) -> MyEnvResult<CustomModuleRecord> {
    let valid_id = validate_custom_module_id(module_id)?;
    let row = conn
        .query_row(
            "SELECT id, label, category, run_mode, is_tray, executable, args_json, working_dir,
                    declared_port, healthcheck_url, sha256_expected, pid_file_path,
                    config_paths_json, log_paths_json, created_at
             FROM custom_modules
             WHERE id = ?1",
            params![valid_id],
            decode_custom_module_row,
        )
        .optional()
        .map_err(|e| {
            MyEnvError::internal(format!("Failed querying custom module '{module_id}': {e}"))
        })?;

    let mut rec = row.ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Custom module '{module_id}' not found"),
        )
    })?;
    let live_procs = supervisor.list_processes();
    enrich_runtime_state(&mut rec, &live_procs);
    Ok(rec)
}

fn decode_custom_module_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<CustomModuleRecord> {
    let id: String = row.get(0)?;
    let label: String = row.get(1)?;
    let category: String = row.get(2)?;
    let run_mode_raw: String = row.get(3)?;
    let is_tray_i64: i64 = row.get(4)?;
    let executable: String = row.get(5)?;
    let args_json: String = row.get(6)?;
    let working_dir: Option<String> = row.get(7)?;
    let declared_port_i64: Option<i64> = row.get(8)?;
    let healthcheck_url: Option<String> = row.get(9)?;
    let sha256_expected: Option<String> = row.get(10)?;
    let pid_file_path: Option<String> = row.get(11)?;
    let config_paths_json: String = row.get(12)?;
    let log_paths_json: String = row.get(13)?;
    let created_at: String = row.get(14)?;

    let run_mode = if run_mode_raw.eq_ignore_ascii_case("oneshot") {
        CustomModuleRunMode::Oneshot
    } else {
        CustomModuleRunMode::Daemon
    };
    let args: Vec<String> = serde_json::from_str(&args_json).unwrap_or_default();
    let config_paths: Vec<String> = serde_json::from_str(&config_paths_json).unwrap_or_default();
    let log_paths: Vec<String> = serde_json::from_str(&log_paths_json).unwrap_or_default();
    let declared_port = declared_port_i64.and_then(|p| u16::try_from(p).ok());

    Ok(CustomModuleRecord {
        id,
        label,
        category,
        run_mode,
        is_tray: is_tray_i64 != 0,
        executable,
        args,
        working_dir,
        declared_port,
        healthcheck_url,
        sha256_expected,
        pid_file_path,
        config_paths,
        log_paths,
        runtime_state: CustomModuleRuntimeState::Stopped,
        running_pid: None,
        created_at,
    })
}

fn enrich_runtime_state(
    rec: &mut CustomModuleRecord,
    live_procs: &[crate::supervisor::SupervisedProcessInfo],
) {
    let sup_id = supervised_id_for(&rec.id);
    if let Some(proc_info) = live_procs.iter().find(|p| p.id == sup_id && p.running) {
        rec.runtime_state = CustomModuleRuntimeState::Running;
        rec.running_pid = Some(proc_info.pid);
    } else {
        rec.runtime_state = CustomModuleRuntimeState::Stopped;
        rec.running_pid = None;
    }
}

/// Validates and upserts a Custom User Module into SQLite table `custom_modules`, registering any
/// `declared_port` inside [`GlobalPortRegistry`] (`PortOwnerKind::CustomModule`).
pub fn upsert_custom_module(
    conn: &Connection,
    port_registry: &mut GlobalPortRegistry,
    supervisor: &mut ProcessSupervisor,
    request: &UpsertCustomModuleRequest,
) -> MyEnvResult<CustomModuleRecord> {
    let label = request.label.trim();
    if label.is_empty()
        || label.len() > 100
        || label.contains('\0')
        || label.contains('\n')
        || label.contains('\r')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Custom module label must be 1..=100 single-line characters",
        ));
    }

    let category = {
        let trimmed = request.category.trim();
        if trimmed.is_empty() {
            "other".to_string()
        } else if trimmed.len() > 48
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid custom module category '{trimmed}'"),
            ));
        } else {
            trimmed.to_ascii_lowercase()
        }
    };

    let executable = request.executable.trim().to_string();
    validate_custom_module_executable(&executable)?;
    validate_args_list(&request.args)?;

    let working_dir = match request
        .working_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(dir) => {
            validate_local_path_no_reparse(Path::new(dir))?;
            Some(dir.to_string())
        }
        None => None,
    };

    let healthcheck_url = match request
        .healthcheck_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(url) => Some(validate_custom_module_healthcheck_url(url)?),
        None => None,
    };

    let sha256_expected = match request
        .sha256_expected
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(hex_str) => Some(validate_sha256_hex(hex_str)?),
        None => None,
    };

    let mut clean_config_paths = Vec::with_capacity(request.config_paths.len());
    for p in &request.config_paths {
        let trimmed = p.trim();
        if trimmed.is_empty() {
            continue;
        }
        validate_local_path_no_reparse(Path::new(trimmed))?;
        clean_config_paths.push(trimmed.to_string());
    }

    let mut clean_log_paths = Vec::with_capacity(request.log_paths.len());
    for p in &request.log_paths {
        let trimmed = p.trim();
        if trimmed.is_empty() {
            continue;
        }
        validate_local_path_no_reparse(Path::new(trimmed))?;
        clean_log_paths.push(trimmed.to_string());
    }

    let id = match request
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(existing) => validate_custom_module_id(existing)?,
        None => new_uuid_v4().to_string(),
    };
    let owner_id = supervised_id_for(&id);

    // Reserve/update declared port cleanly in GlobalPortRegistry (with rollback on DB error).
    let prev_registry = port_registry.clone();
    port_registry.release_owner(PortOwnerKind::CustomModule, &owner_id);
    if let Some(port) = request.declared_port {
        if let Err(err) = port_registry.reserve(
            port,
            PortProtocol::Tcp,
            PortOwnerKind::CustomModule,
            &owner_id,
            PortBandTag::Core,
            false,
        ) {
            *port_registry = prev_registry;
            return Err(err);
        }
    }

    let existing_created_at: Option<String> = conn
        .query_row(
            "SELECT created_at FROM custom_modules WHERE id = ?1",
            params![&id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| {
            MyEnvError::internal(format!("Failed querying existing custom module: {e}"))
        })?;

    let created_at = existing_created_at.unwrap_or_else(utc_now_rfc3339);
    let args_json = serde_json::to_string(&request.args)?;
    let config_paths_json = serde_json::to_string(&clean_config_paths)?;
    let log_paths_json = serde_json::to_string(&clean_log_paths)?;
    let declared_port_i64 = request.declared_port.map(i64::from);

    let db_res = conn.execute(
        "INSERT INTO custom_modules (
             id, label, category, run_mode, is_tray, executable, args_json, working_dir,
             declared_port, healthcheck_url, sha256_expected, pid_file_path,
             config_paths_json, log_paths_json, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL, ?12, ?13, ?14)
         ON CONFLICT(id) DO UPDATE SET
             label = excluded.label,
             category = excluded.category,
             run_mode = excluded.run_mode,
             is_tray = excluded.is_tray,
             executable = excluded.executable,
             args_json = excluded.args_json,
             working_dir = excluded.working_dir,
             declared_port = excluded.declared_port,
             healthcheck_url = excluded.healthcheck_url,
             sha256_expected = excluded.sha256_expected,
             config_paths_json = excluded.config_paths_json,
             log_paths_json = excluded.log_paths_json",
        params![
            &id,
            label,
            &category,
            request.run_mode.as_str(),
            i64::from(request.is_tray),
            &executable,
            &args_json,
            &working_dir,
            declared_port_i64,
            &healthcheck_url,
            &sha256_expected,
            &config_paths_json,
            &log_paths_json,
            &created_at
        ],
    );

    if let Err(err) = db_res {
        *port_registry = prev_registry;
        return Err(MyEnvError::internal(format!(
            "Failed persisting custom module '{id}': {err}"
        )));
    }

    if let Err(err) = port_registry.persist_to_sqlite(conn) {
        *port_registry = prev_registry;
        return Err(err);
    }

    get_custom_module(conn, &id, supervisor)
}

/// Stops (if running), releases any reserved port in [`GlobalPortRegistry`], and deletes a Custom
/// User Module from SQLite.
pub fn delete_custom_module(
    conn: &Connection,
    port_registry: &mut GlobalPortRegistry,
    supervisor: &mut ProcessSupervisor,
    module_id: &str,
) -> MyEnvResult<bool> {
    let valid_id = validate_custom_module_id(module_id)?;
    let sup_id = supervised_id_for(&valid_id);
    let _ = supervisor.stop_managed(&sup_id);

    port_registry.release_owner(PortOwnerKind::CustomModule, &sup_id);
    let _ = port_registry.persist_to_sqlite(conn);

    let affected = conn
        .execute(
            "DELETE FROM custom_modules WHERE id = ?1",
            params![&valid_id],
        )
        .map_err(|e| {
            MyEnvError::internal(format!("Failed deleting custom module '{valid_id}': {e}"))
        })?;
    Ok(affected > 0)
}

/// Controls a Custom User Module (`start`, `stop`, `restart`) strictly unprivileged under User SID
/// using `CreateProcessW` non-shell argv[] + `CREATE_NO_WINDOW` (zero shell wrappers, zero helper pipe).
pub fn control_custom_module(
    conn: &Connection,
    port_registry: &mut GlobalPortRegistry,
    supervisor: &mut ProcessSupervisor,
    module_id: &str,
    action: &str,
) -> MyEnvResult<CustomModuleControlResult> {
    let parsed_action = CustomModuleAction::parse_str(action)?;
    let module = get_custom_module(conn, module_id, supervisor)?;
    let sup_id = supervised_id_for(&module.id);

    match parsed_action {
        CustomModuleAction::Stop => {
            if module.run_mode == CustomModuleRunMode::Daemon {
                let _ = supervisor.stop_managed(&sup_id);
            }
            port_registry.release_owner(PortOwnerKind::CustomModule, &sup_id);
            let _ = port_registry.persist_to_sqlite(conn);
            let updated = get_custom_module(conn, &module.id, supervisor)?;
            return Ok(CustomModuleControlResult {
                module: updated,
                action: CustomModuleAction::Stop,
                exit_code: None,
                stdout_preview: None,
                stderr_preview: None,
                message: format!("Stopped custom module '{}'.", module.label),
            });
        }
        CustomModuleAction::Restart => {
            if module.run_mode == CustomModuleRunMode::Daemon {
                let _ = supervisor.stop_managed(&sup_id);
            }
        }
        CustomModuleAction::Start => {}
    }

    // Re-validate executable, working_dir, args, and optional SHA-256 digest before EVERY launch!
    validate_custom_module_executable(&module.executable)?;
    validate_args_list(&module.args)?;
    let exe_path = Path::new(&module.executable);
    if !exe_path.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Custom module executable not found on disk: '{}'",
                exe_path.display()
            ),
        ));
    }

    if let Some(expected_sha) = &module.sha256_expected {
        verify_file_sha256(exe_path, expected_sha)?;
    }

    if let Some(dir) = &module.working_dir {
        let dir_path = Path::new(dir);
        validate_local_path_no_reparse(dir_path)?;
        if !dir_path.is_dir() {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("Custom module workingDir does not exist: '{dir}'"),
            ));
        }
    }

    if let Some(port) = module.declared_port {
        port_registry.reserve(
            port,
            PortProtocol::Tcp,
            PortOwnerKind::CustomModule,
            &sup_id,
            PortBandTag::Core,
            false,
        )?;
        port_registry.persist_to_sqlite(conn)?;
    }

    let mut cmd = NonShellCommand::new(&module.executable)?.args(module.args.iter().cloned())?;
    if let Some(dir) = &module.working_dir {
        cmd = cmd.current_dir(dir);
    }

    match module.run_mode {
        CustomModuleRunMode::Daemon => {
            let spawned = supervisor.spawn_managed(&sup_id, &cmd)?;
            let updated = get_custom_module(conn, &module.id, supervisor)?;
            Ok(CustomModuleControlResult {
                module: updated,
                action: parsed_action,
                exit_code: None,
                stdout_preview: None,
                stderr_preview: None,
                message: format!(
                    "Started custom module '{}' (PID {}) via Job Object supervisor.",
                    module.label, spawned.pid
                ),
            })
        }
        CustomModuleRunMode::Oneshot => {
            let (exit_code, stdout_preview, stderr_preview) = run_oneshot_bounded(&cmd)?;
            let updated = get_custom_module(conn, &module.id, supervisor)?;
            Ok(CustomModuleControlResult {
                module: updated,
                action: parsed_action,
                exit_code: Some(exit_code),
                stdout_preview: Some(stdout_preview),
                stderr_preview: Some(stderr_preview),
                message: format!(
                    "Executed oneshot custom module '{}' (exit code {exit_code}).",
                    module.label
                ),
            })
        }
    }
}

fn run_oneshot_bounded(cmd: &NonShellCommand) -> MyEnvResult<(i32, String, String)> {
    let mut std_cmd = cmd.build_std_command()?;
    std_cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = std_cmd.spawn().map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Failed spawning oneshot custom module '{}': {e}",
                cmd.executable()
            ),
        )
        .with_detail("executable", Value::String(cmd.executable().to_string()))
    })?;

    let stdout_handle = child.stdout.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = (&mut pipe)
                .take(ONESHOT_PREVIEW_MAX_BYTES as u64)
                .read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        })
    });
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = (&mut pipe)
                .take(ONESHOT_PREVIEW_MAX_BYTES as u64)
                .read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        })
    });

    let deadline = Instant::now() + ONESHOT_EXECUTION_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(MyEnvError::new(
                        ErrorCode::ErrProcessStartFailed,
                        format!(
                            "Oneshot custom module '{}' timed out after {}s",
                            cmd.executable(),
                            ONESHOT_EXECUTION_TIMEOUT.as_secs()
                        ),
                    ));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(MyEnvError::from_io(
                    "Failed waiting for oneshot custom module",
                    e,
                ));
            }
        }
    };

    let stdout_preview = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_preview = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let code = status.code().unwrap_or(-1);
    Ok((code, stdout_preview, stderr_preview))
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::db::sqlite_runner::run_migrations;
    use sha2::{Digest, Sha256};
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn setup_db(dir: &Path) -> Connection {
        run_migrations(&dir.join("myenv.db")).expect("SQLite migrations should succeed")
    }

    #[test]
    fn rejects_shells_metacharacters_bad_ports_and_remote_healthchecks() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-cm-sec-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();
        let conn = setup_db(&dir.0);
        let mut registry = GlobalPortRegistry::with_v1_defaults();
        let mut supervisor = ProcessSupervisor::new().unwrap();

        let forbidden_execs = [
            r"C:\Windows\System32\cmd.exe",
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            r"C:\Program Files\PowerShell\7\pwsh.exe",
            r"C:\Program Files\Git\bin\bash.exe",
            r"C:\Windows\System32\wscript.exe",
            r"C:\Windows\System32\cscript.exe",
            r"C:\Windows\System32\mshta.exe",
            r"C:\Windows\System32\rundll32.exe",
            r"C:\Tools\worker.bat",
            r"C:\Tools\worker.exe && calc.exe",
            r"C:\Tools\worker.exe | whoami",
            r"C:\Tools\worker.exe;dir",
            r"C:\Tools\worker$evil.exe",
            "relative\\worker.exe",
            r"\\attacker\share\worker.exe",
        ];

        for exe in forbidden_execs {
            let err = upsert_custom_module(
                &conn,
                &mut registry,
                &mut supervisor,
                &UpsertCustomModuleRequest {
                    id: None,
                    label: "Bad Module".to_string(),
                    category: "other".to_string(),
                    run_mode: CustomModuleRunMode::Daemon,
                    is_tray: false,
                    executable: exe.to_string(),
                    args: vec![],
                    working_dir: None,
                    declared_port: None,
                    healthcheck_url: None,
                    sha256_expected: None,
                    config_paths: vec![],
                    log_paths: vec![],
                },
            )
            .unwrap_err();
            assert!(
                matches!(
                    err.code,
                    ErrorCode::ErrShellInvocationForbidden | ErrorCode::ErrPathOutsideAllowlist
                ),
                "Expected shell/path rejection for '{exe}', got {:?}",
                err
            );
        }

        // Reserved v2 port band (13300+) and port 0 rejected
        for bad_port in [0u16, 13306, 23306, 33306, 9500] {
            let err = upsert_custom_module(
                &conn,
                &mut registry,
                &mut supervisor,
                &UpsertCustomModuleRequest {
                    id: None,
                    label: "Bad Port".to_string(),
                    category: "other".to_string(),
                    run_mode: CustomModuleRunMode::Daemon,
                    is_tray: false,
                    executable: r"C:\Windows\System32\ping.exe".to_string(),
                    args: vec!["-n".into(), "1".into(), "127.0.0.1".into()],
                    working_dir: None,
                    declared_port: Some(bad_port),
                    healthcheck_url: None,
                    sha256_expected: None,
                    config_paths: vec![],
                    log_paths: vec![],
                },
            )
            .unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrPortInUse);
        }

        // Non-loopback healthcheck URL rejected (anti-SSRF)
        let ssrf_err =
            validate_custom_module_healthcheck_url("http://169.254.169.254/latest/meta-data")
                .unwrap_err();
        assert_eq!(ssrf_err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(validate_custom_module_healthcheck_url("http://127.0.0.1:8899/health").is_ok());

        // Real Windows NTFS reparse point / junction rejection (no shell spawning needed)
        #[cfg(windows)]
        {
            let win_junction = Path::new(r"C:\Users\All Users");
            if let Ok(meta) = fs::symlink_metadata(win_junction) {
                if myenv_core::paths::is_metadata_reparse_or_symlink(&meta) {
                    let rep_err =
                        validate_custom_module_executable(r"C:\Users\All Users\worker.exe")
                            .unwrap_err();
                    assert_eq!(rep_err.code, ErrorCode::ErrPathOutsideAllowlist);
                }
            }
        }
    }

    #[test]
    fn custom_module_sqlite_crud_port_registry_and_sha256_verification() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-cm-crud-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();
        let conn = setup_db(&dir.0);
        let mut registry = GlobalPortRegistry::with_v1_defaults();
        let mut supervisor = ProcessSupervisor::new().unwrap();

        let ping_exe = PathBuf::from(r"C:\Windows\System32\ping.exe");
        let ping_bytes = fs::read(&ping_exe).expect("ping.exe should be readable on Windows");
        let actual_sha = hex::encode(Sha256::digest(&ping_bytes));
        let wrong_sha = "0".repeat(64);

        // Save with mismatched SHA-256 -> save succeeds, launch MUST abort with ErrChecksumMismatch!
        let created = upsert_custom_module(
            &conn,
            &mut registry,
            &mut supervisor,
            &UpsertCustomModuleRequest {
                id: Some("my-worker-1".to_string()),
                label: "Local Ping Worker".to_string(),
                category: "worker".to_string(),
                run_mode: CustomModuleRunMode::Oneshot,
                is_tray: true,
                executable: ping_exe.to_string_lossy().into_owned(),
                args: vec!["-n".into(), "1".into(), "127.0.0.1".into()],
                working_dir: Some(dir.0.to_string_lossy().into_owned()),
                declared_port: Some(18085),
                healthcheck_url: Some("http://127.0.0.1:18085/health".to_string()),
                sha256_expected: Some(wrong_sha),
                config_paths: vec![],
                log_paths: vec![],
            },
        )
        .unwrap();
        assert_eq!(created.id, "my-worker-1");
        assert_eq!(created.declared_port, Some(18085));
        assert!(registry.check_conflict(18085, PortProtocol::Tcp).is_some());

        let sha_err = control_custom_module(
            &conn,
            &mut registry,
            &mut supervisor,
            "my-worker-1",
            "start",
        )
        .unwrap_err();
        assert_eq!(sha_err.code, ErrorCode::ErrChecksumMismatch);

        // Update with matching SHA-256 -> oneshot execution succeeds under User SID!
        let updated = upsert_custom_module(
            &conn,
            &mut registry,
            &mut supervisor,
            &UpsertCustomModuleRequest {
                id: Some("my-worker-1".to_string()),
                label: "Local Ping Worker".to_string(),
                category: "worker".to_string(),
                run_mode: CustomModuleRunMode::Oneshot,
                is_tray: true,
                executable: ping_exe.to_string_lossy().into_owned(),
                args: vec!["-n".into(), "1".into(), "127.0.0.1".into()],
                working_dir: Some(dir.0.to_string_lossy().into_owned()),
                declared_port: Some(18085),
                healthcheck_url: Some("http://127.0.0.1:18085/health".to_string()),
                sha256_expected: Some(actual_sha),
                config_paths: vec![],
                log_paths: vec![],
            },
        )
        .unwrap();
        assert_eq!(updated.id, "my-worker-1");

        let run_res = control_custom_module(
            &conn,
            &mut registry,
            &mut supervisor,
            "my-worker-1",
            "start",
        )
        .unwrap();
        assert_eq!(run_res.exit_code, Some(0));
        assert!(run_res
            .stdout_preview
            .unwrap_or_default()
            .contains("127.0.0.1"));

        // Stop releases port in GlobalPortRegistry
        let stop_res =
            control_custom_module(&conn, &mut registry, &mut supervisor, "my-worker-1", "stop")
                .unwrap();
        assert_eq!(stop_res.action, CustomModuleAction::Stop);
        assert!(registry.check_conflict(18085, PortProtocol::Tcp).is_none());

        // List & delete cleanly
        let listed = list_custom_modules(&conn, &mut supervisor).unwrap();
        assert_eq!(listed.len(), 1);
        assert!(
            delete_custom_module(&conn, &mut registry, &mut supervisor, "my-worker-1").unwrap()
        );
        assert!(list_custom_modules(&conn, &mut supervisor)
            .unwrap()
            .is_empty());
    }
}
