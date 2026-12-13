use crate::pty_manager::{PtyOutputEvent, PtySessionInfo, PtyShellKind};
use crate::AppState;
use myenv_core::config_patcher::{
    backup_path_for, normalize_php_ext_stem, patch_ini_directives_with_section,
    validate_config_syntax, ConfigDiagnostic, ConfigFormat, DiagnosticSeverity,
    MAX_CONFIG_RAW_BYTES, MAX_PATCH_KEY_BYTES, MAX_PATCH_VALUE_BYTES, MAX_SECTION_NAME_BYTES,
};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_helper::reject_reparse_points_in_ancestry;
use myenv_services::core_drivers::{
    config_format_for_service, config_path_for_service, service_install_dir, CoreServiceDriver,
};
use myenv_services::driver::{InstalledVersion, PlatformSupport, ServiceCategory};
use myenv_services::php_extensions::{
    builtin_php_extension_catalog, list_php_extensions as list_php_extensions_fs,
    toggle_php_extension as toggle_php_extension_fs, PhpCompiler, PhpExtensionEntry,
    PhpThreadSafety, MAX_PHP_EXT_DLL_BYTES,
};
use myenv_services::port_inspector::{inspect_live_tcp_ports, PortConflictDiagnosis};
use myenv_services::port_registry::{
    PortBandTag, PortOwnerKind, PortProtocol, PHP_FASTCGI_BAND, PHP_XDEBUG_BAND,
};
use myenv_services::service_manager::{
    check_live_ports_for_service_start, validate_port_override,
    ConfigSaveResult as InternalConfigSaveResult, ServiceActionResult,
    ServiceCatalogItem as InternalServiceCatalogItem, ServiceRuntimeState,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::State;

/// Hard cap for visual config patch entries accepted in a single IPC call.
const MAX_VISUAL_PATCHES: usize = 256;

// ---------------------------------------------------------------------------
// Strict Phase 2 IPC DTOs (100% Byte-for-Byte Parity with src/lib/phase2Ipc.ts)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcServiceCatalogItem {
    pub id: String,
    pub name: String,
    pub category: ServiceCategory,
    pub phase2_core: bool,
    pub exclusive_single_instance: bool,
    pub platform_support: PlatformSupport,
    pub default_ports: BTreeMap<String, u16>,
    pub installed_versions: Vec<InstalledVersion>,
    pub active_version: Option<String>,
    pub runtime_state: ServiceRuntimeState,
    pub running_pid: Option<u32>,
    pub windows_notes: String,
    pub data_dir_protected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcServiceLifecycleResult {
    pub service_id: String,
    pub version: String,
    pub runtime_state: ServiceRuntimeState,
    pub pid: Option<u32>,
    pub bound_ports: Vec<u16>,
    pub php_fastcgi_port: Option<u16>,
    pub php_xdebug_port: Option<u16>,
    pub rolled_back_to_backup: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcVisualConfigField {
    pub key: String,
    pub label: String,
    pub section: Option<String>,
    pub field_type: String,
    pub value: String,
    pub default_value: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcServiceConfigDocument {
    pub service_id: String,
    pub version: String,
    pub config_path: String,
    pub format: ConfigFormat,
    pub raw_content: String,
    pub visual_fields: Vec<IpcVisualConfigField>,
    pub diagnostics: Vec<ConfigDiagnostic>,
    pub raw_only: bool,
    pub has_backup: bool,
    pub last_valid_backup_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcVisualConfigPatch {
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub section: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcConfigPatchResult {
    pub patched_content: String,
    pub diagnostics: Vec<ConfigDiagnostic>,
    pub raw_only: bool,
    pub changed_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcConfigSaveResult {
    pub saved: bool,
    pub config_path: String,
    pub backup_path: Option<String>,
    pub diagnostics: Vec<ConfigDiagnostic>,
    pub raw_only: bool,
    pub restarted: bool,
    pub rolled_back: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcConfigRevertResult {
    pub restored_content: String,
    pub config_path: String,
    pub backup_path: String,
    pub lines_changed: usize,
    pub diagnostics: Vec<ConfigDiagnostic>,
}

/// Exact Phase 2 IPC PHP thread-safety enum (`"NTS"` | `"TS"`), accepting lowercase aliases on input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IpcPhpThreadSafety {
    #[serde(rename = "NTS", alias = "nts")]
    Nts,
    #[serde(rename = "TS", alias = "ts")]
    Ts,
}

impl From<PhpThreadSafety> for IpcPhpThreadSafety {
    fn from(value: PhpThreadSafety) -> Self {
        match value {
            PhpThreadSafety::Nts => Self::Nts,
            PhpThreadSafety::Ts => Self::Ts,
        }
    }
}

impl From<IpcPhpThreadSafety> for PhpThreadSafety {
    fn from(value: IpcPhpThreadSafety) -> Self {
        match value {
            IpcPhpThreadSafety::Nts => Self::Nts,
            IpcPhpThreadSafety::Ts => Self::Ts,
        }
    }
}

/// Exact Phase 2 IPC PHP compiler ABI enum (`"VS16"` | `"VS17"`), accepting lowercase aliases on input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IpcPhpCompiler {
    #[serde(rename = "VS16", alias = "vs16")]
    Vs16,
    #[serde(rename = "VS17", alias = "vs17")]
    Vs17,
}

impl From<PhpCompiler> for IpcPhpCompiler {
    fn from(value: PhpCompiler) -> Self {
        match value {
            PhpCompiler::Vs16 => Self::Vs16,
            PhpCompiler::Vs17 => Self::Vs17,
        }
    }
}

impl From<IpcPhpCompiler> for PhpCompiler {
    fn from(value: IpcPhpCompiler) -> Self {
        match value {
            IpcPhpCompiler::Vs16 => Self::Vs16,
            IpcPhpCompiler::Vs17 => Self::Vs17,
        }
    }
}

/// Exact Phase 2 IPC PHP architecture enum (`"x64"` | `"x86"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IpcPhpArch {
    #[serde(rename = "x64", alias = "X64")]
    X64,
    #[serde(rename = "x86", alias = "X86")]
    X86,
}

impl IpcPhpArch {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::X64 => "x64",
            Self::X86 => "x86",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("x86") {
            Self::X86
        } else {
            Self::X64
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcPhpExtensionEntry {
    pub id: String,
    pub name: String,
    pub dll_name: String,
    pub directive: String,
    pub description: String,
    pub category: String,
    pub enabled: bool,
    pub installed: bool,
    pub bundled: bool,
    pub compatible: bool,
    pub incompatibility_reason: Option<String>,
    pub supported_php_versions: Vec<String>,
    pub supported_thread_safety: Vec<IpcPhpThreadSafety>,
    pub supported_compilers: Vec<IpcPhpCompiler>,
    pub supported_arches: Vec<IpcPhpArch>,
    pub sha256: String,
    pub sha256_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcPhpExtensionCatalogResponse {
    pub php_version: String,
    pub php_major_minor: String,
    pub thread_safety: IpcPhpThreadSafety,
    pub compiler: IpcPhpCompiler,
    pub arch: IpcPhpArch,
    pub fastcgi_port: u16,
    pub xdebug_port: u16,
    pub extensions: Vec<IpcPhpExtensionEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IpcPhpExtensionToggleResult {
    pub extension_id: String,
    pub dll_name: String,
    pub enabled: bool,
    pub config_path: String,
    pub patched_content: String,
}

// ---------------------------------------------------------------------------
// Strict Boundary Validation & Reparse-Point Hardening
// ---------------------------------------------------------------------------

fn is_windows_reserved_device_name(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or(segment)
        .trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Strictly validates `service_id`, `version`, or `extension_id` BEFORE constructing any path
/// under `<DataDir>\services\<service_id>\<version>`.
///
/// Rejects empty strings, `.`, `..`, embedded `..`, `/`, `\`, `:`, NUL, trailing `.` or space,
/// leading/trailing whitespace, Windows reserved device names, and characters outside `[A-Za-z0-9._-]`.
pub(crate) fn validate_phase2_segment(label: &str, value: &str) -> MyEnvResult<()> {
    if value.is_empty() || value.trim().is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid {label}: value must not be empty"),
        )
        .with_detail("field", Value::String(label.to_string())));
    }

    if value.contains('\0')
        || value.contains('/')
        || value.contains('\\')
        || value.contains(':')
        || value == "."
        || value == ".."
        || value.contains("..")
        || value.ends_with('.')
        || value.ends_with(' ')
        || value.starts_with('.')
        || is_windows_reserved_device_name(value)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Unsafe {label} path segment rejected: '{value}'"),
        )
        .with_detail("field", Value::String(label.to_string())));
    }

    if value.len() > 64
        || value != value.trim()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Invalid {label} '{value}': only ASCII letters, digits, '.', '_', and '-' are allowed"
            ),
        )
        .with_detail("field", Value::String(label.to_string())));
    }

    Ok(())
}

fn validate_config_payload_limits(raw_content: &str) -> MyEnvResult<()> {
    if raw_content.len() > MAX_CONFIG_RAW_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Configuration content ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                raw_content.len()
            ),
        ));
    }
    if raw_content.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Configuration content must not contain NUL bytes",
        ));
    }
    Ok(())
}

fn default_section_for_service(service_id: &str) -> Option<&'static str> {
    match service_id {
        "php" => Some("PHP"),
        "mysql" | "mariadb" => Some("mysqld"),
        _ => None,
    }
}

fn map_catalog_item(item: InternalServiceCatalogItem) -> IpcServiceCatalogItem {
    IpcServiceCatalogItem {
        id: item.id,
        name: item.name,
        category: item.category,
        phase2_core: item.phase2_core,
        exclusive_single_instance: item.exclusive_single_instance,
        platform_support: item.platform_support,
        default_ports: item.default_ports,
        installed_versions: item.installed_versions,
        active_version: item.active_version,
        runtime_state: item.runtime_state,
        running_pid: item.pid,
        windows_notes: item.windows_notes,
        data_dir_protected: item.data_dir_protected,
    }
}

fn map_lifecycle_result(
    res: ServiceActionResult,
    rolled_back_to_backup: bool,
) -> IpcServiceLifecycleResult {
    let runtime_state = if res.running {
        ServiceRuntimeState::Running
    } else {
        ServiceRuntimeState::Stopped
    };
    let (php_fastcgi_port, php_xdebug_port) = if res.service_id == "php" {
        let fcgi = res
            .bound_ports
            .iter()
            .copied()
            .find(|p| PHP_FASTCGI_BAND.contains(p));
        let xd = res
            .bound_ports
            .iter()
            .copied()
            .find(|p| PHP_XDEBUG_BAND.contains(p));
        (fcgi, xd)
    } else {
        (None, None)
    };

    IpcServiceLifecycleResult {
        service_id: res.service_id,
        version: res.version,
        runtime_state,
        pid: res.pid,
        bound_ports: res.bound_ports,
        php_fastcgi_port,
        php_xdebug_port,
        rolled_back_to_backup,
        message: res.message,
    }
}

fn map_save_result(res: InternalConfigSaveResult) -> IpcConfigSaveResult {
    let raw_only = res
        .diagnostics
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Error);
    let message = if let Some(reason) = res.rollback_reason {
        if res.rolled_back {
            format!("Service restart failed ({reason}); configuration rolled back to last valid .bak snapshot.")
        } else {
            format!("Service restart failed: {reason}")
        }
    } else if res.restarted {
        "Configuration saved and service restarted cleanly.".to_string()
    } else if res.saved {
        "Configuration saved cleanly.".to_string()
    } else {
        "Configuration save did not complete.".to_string()
    };

    IpcConfigSaveResult {
        saved: res.saved,
        config_path: res.config_path.to_string_lossy().into_owned(),
        backup_path: res.backup_path.map(|p| p.to_string_lossy().into_owned()),
        diagnostics: res.diagnostics,
        raw_only,
        restarted: res.restarted,
        rolled_back: res.rolled_back,
        message,
    }
}

fn compute_file_sha256_hex(path: &Path) -> Option<String> {
    reject_reparse_points_in_ancestry(path).ok()?;
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_PHP_EXT_DLL_BYTES {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16_384];
    let mut total_bytes: u64 = 0;
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        total_bytes = total_bytes.saturating_add(n as u64);
        if total_bytes > MAX_PHP_EXT_DLL_BYTES {
            return None;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

/// Computes `(sha256, sha256_verified)` honestly for a Windows PHP extension `.dll`:
/// - `sha256_verified` is `true` ONLY when BOTH `manifest_sha` (valid 64-hex) AND `computed_sha`
///   are present AND match case-insensitively.
/// - When `manifest_sha` is `None` and `computed_sha` is `Some(sha)`, returns `(sha, false)`.
/// - When `computed_sha` is `None` (not installed), returns `(manifest_sha.unwrap_or_default(), false)`.
pub(crate) fn verify_php_extension_sha256(
    manifest_sha: Option<String>,
    computed_sha: Option<String>,
) -> (String, bool) {
    match (manifest_sha, computed_sha) {
        (Some(manifest), Some(computed)) => {
            let trimmed = manifest.trim();
            let verified = trimmed.len() == 64
                && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
                && trimmed.eq_ignore_ascii_case(&computed);
            (computed, verified)
        }
        (None, Some(computed)) => (computed, false),
        (manifest, None) => (manifest.unwrap_or_default(), false),
    }
}

pub(crate) fn map_php_extension_entry(
    ext: PhpExtensionEntry,
    php_ext_dir: &Path,
) -> IpcPhpExtensionEntry {
    let dll_path = php_ext_dir.join(&ext.dll_name);
    let disk_sha = compute_file_sha256_hex(&dll_path);
    let (sha256, sha256_verified) = verify_php_extension_sha256(ext.sha256, disk_sha);

    IpcPhpExtensionEntry {
        id: ext.id,
        name: ext.name,
        dll_name: ext.dll_name,
        directive: ext.directive,
        description: ext.description,
        category: ext.category,
        enabled: ext.enabled,
        installed: ext.installed,
        bundled: ext.bundled,
        compatible: ext.compatible,
        incompatibility_reason: ext.incompatibility_reason,
        supported_php_versions: ext.supported_php_minors,
        supported_thread_safety: ext
            .supported_thread_safety
            .into_iter()
            .map(IpcPhpThreadSafety::from)
            .collect(),
        supported_compilers: ext
            .supported_compilers
            .into_iter()
            .map(IpcPhpCompiler::from)
            .collect(),
        supported_arches: vec![IpcPhpArch::from_str_lossy(&ext.arch)],
        sha256,
        sha256_verified,
    }
}

fn resolve_php_preview_ports(state: &AppState, version: &str) -> MyEnvResult<(u16, u16)> {
    let reg = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let allocations = reg.list_allocations();

    let fcgi_owner = format!("php:{version}");
    let xd_owner = format!("php:{version}:xdebug");

    let fastcgi_port = allocations
        .iter()
        .find(|a| a.owner_kind == PortOwnerKind::PhpFpmPool && a.owner_id == fcgi_owner)
        .map(|a| a.port)
        .or_else(|| {
            PHP_FASTCGI_BAND
                .clone()
                .find(|&p| reg.check_conflict(p, PortProtocol::Tcp).is_none())
        })
        .unwrap_or(*PHP_FASTCGI_BAND.start());

    let xdebug_port = allocations
        .iter()
        .find(|a| a.owner_kind == PortOwnerKind::PhpXdebugPool && a.owner_id == xd_owner)
        .map(|a| a.port)
        .or_else(|| {
            PHP_XDEBUG_BAND
                .clone()
                .find(|&p| reg.check_conflict(p, PortProtocol::Tcp).is_none())
        })
        .unwrap_or(*PHP_XDEBUG_BAND.start());

    Ok((fastcgi_port, xdebug_port))
}

fn build_port_override_map(
    state: &AppState,
    service_id: &str,
    port_override: Option<u16>,
) -> Option<BTreeMap<String, u16>> {
    let port = port_override?;
    let entry = state.service_manager.manifest().find_service(service_id)?;
    let mut map = BTreeMap::new();
    if entry.default_ports.contains_key("http") {
        map.insert("http".to_string(), port);
        if entry.default_ports.contains_key("https") {
            let paired_https = match port {
                8080 => Some(8443),
                8088 => Some(8444),
                8090 => Some(8445),
                _ => None,
            };
            if let Some(https) = paired_https {
                map.insert("https".to_string(), https);
            }
        }
    } else if entry.default_ports.contains_key("tcp") {
        map.insert("tcp".to_string(), port);
    } else if let Some(first_key) = entry.default_ports.keys().next() {
        map.insert(first_key.clone(), port);
    }
    Some(map)
}

// ---------------------------------------------------------------------------
// Testable Inner Execution Functions (Called by Tauri Commands & Unit Tests)
// ---------------------------------------------------------------------------

pub(crate) fn exec_services_list_catalog(
    state: &AppState,
) -> MyEnvResult<Vec<IpcServiceCatalogItem>> {
    let services_root = state.resolved_paths.data_dir.join("services");
    reject_reparse_points_in_ancestry(&services_root)?;

    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    let items = state
        .service_manager
        .list_catalog(&state.resolved_paths.data_dir, &mut supervisor)?;
    Ok(items.into_iter().map(map_catalog_item).collect())
}

pub(crate) fn exec_services_list_installed(
    state: &AppState,
    service_id: Option<String>,
) -> MyEnvResult<Vec<InstalledVersion>> {
    if let Some(ref id) = service_id {
        validate_phase2_segment("service_id", id)?;
    }

    let services_root = state.resolved_paths.data_dir.join("services");
    reject_reparse_points_in_ancestry(&services_root)?;
    if let Some(ref id) = service_id {
        reject_reparse_points_in_ancestry(&services_root.join(id))?;
    }

    state
        .service_manager
        .list_installed(&state.resolved_paths.data_dir, service_id.as_deref())
}

pub(crate) fn exec_services_start(
    state: &AppState,
    service_id: String,
    version: String,
    port_override: Option<u16>,
) -> MyEnvResult<IpcServiceLifecycleResult> {
    validate_phase2_segment("service_id", &service_id)?;
    validate_phase2_segment("version", &version)?;

    let entry = state
        .service_manager
        .manifest()
        .find_service(&service_id)
        .ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Unknown service ID '{service_id}' in MyEnv service manifest"),
            )
        })?
        .clone();

    // 1. Verify platform support BEFORE stopping any running exclusive peer.
    let support = entry
        .platform_support
        .get("windows-x64")
        .cloned()
        .unwrap_or(PlatformSupport::PlannedV2);
    if !support.is_installable_on_host() {
        return Err(MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Service '{}' cannot be started natively on windows-x64: {:?}",
                entry.id, support
            ),
        )
        .with_hint(entry.windows_notes.clone()));
    }

    // 2. Validate requested port_override (and paired HTTPS port if derived) BEFORE touching peers.
    if let Some(port) = port_override {
        validate_port_override(&entry, port)?;
    }
    let overrides = build_port_override_map(state, &service_id, port_override);
    if let Some(ref map) = overrides {
        for &port in map.values() {
            validate_port_override(&entry, port)?;
        }
    }

    // 3. Validate install_dir, config_path, and installed binary BEFORE touching any running peer.
    let install_dir = service_install_dir(&state.resolved_paths.data_dir, &service_id, &version)?;
    reject_reparse_points_in_ancestry(&install_dir)?;
    let config_path =
        config_path_for_service(&state.resolved_paths.data_dir, &service_id, &version)?;
    reject_reparse_points_in_ancestry(&config_path)?;

    let driver = CoreServiceDriver::new(entry.clone());
    let Some(bin_path) = driver.resolve_binary_path(&install_dir) else {
        return Err(MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Service '{service_id}@{version}' is not installed at '{}'",
                install_dir.display()
            ),
        )
        .with_hint("Install this service version before starting it."));
    };
    if !entry.bin_rel_path.starts_with("embedded://") {
        let discovered = state
            .service_manager
            .list_installed(&state.resolved_paths.data_dir, Some(&service_id))?;
        if !discovered.iter().any(|v| v.version == version) {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "Service '{service_id}@{version}' is not installed at '{}'",
                    install_dir.display()
                ),
            )
            .with_hint("Install this service version before starting it."));
        }
        reject_reparse_points_in_ancestry(&bin_path)?;
    }

    let mut registry = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

    // 4. Exclusive primary web servers (Nginx, Apache, Caddy): validate target ports against
    //    non-peer GlobalPortRegistry allocations, reserved bands, and live OS TCP sockets
    //    BEFORE stopping any competing healthy web server peer.
    if entry.exclusive_single_instance && entry.category == ServiceCategory::WebServer {
        let competing_ids: Vec<String> = state
            .service_manager
            .manifest()
            .services
            .iter()
            .filter(|other| {
                other.id != service_id
                    && other.exclusive_single_instance
                    && other.category == ServiceCategory::WebServer
            })
            .map(|other| other.id.clone())
            .collect();

        let mut effective_ports = entry.default_ports.clone();
        if let Some(ref map) = overrides {
            for (k, &v) in map {
                effective_ports.insert(k.clone(), v);
            }
        }
        let target_ports: Vec<u16> = effective_ports.values().copied().collect();

        let mut preflight_registry = registry.clone();
        for peer_id in &competing_ids {
            preflight_registry.release_owner(PortOwnerKind::BuiltinService, peer_id);
        }

        let mut reserve_probe = preflight_registry.clone();
        for &port in &target_ports {
            reserve_probe.reserve(
                port,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                &service_id,
                PortBandTag::Core,
                false,
            )?;
        }

        let live_procs = supervisor.list_processes();
        let mut running_peer_pids: HashSet<u32> = HashSet::new();
        let mut running_peer_roots: Vec<String> = Vec::new();
        for peer_id in &competing_ids {
            let peer_prefix = format!("{peer_id}:");
            let mut peer_running = false;
            for proc_info in &live_procs {
                if proc_info.running
                    && (proc_info.id == *peer_id || proc_info.id.starts_with(&peer_prefix))
                {
                    running_peer_pids.insert(proc_info.pid);
                    peer_running = true;
                }
            }
            if peer_running {
                let root = state
                    .resolved_paths
                    .data_dir
                    .join("services")
                    .join(peer_id)
                    .to_string_lossy()
                    .to_ascii_lowercase();
                running_peer_roots.push(root);
            }
        }

        let live_ports = inspect_live_tcp_ports()?;
        let non_peer_live_ports: Vec<_> = live_ports
            .into_iter()
            .filter(|owner| {
                if owner.is_pid4_http_sys || owner.pid == 4 {
                    return true;
                }
                if running_peer_pids.contains(&owner.pid) {
                    return false;
                }
                if let Some(ref exe) = owner.exe_path {
                    let normalized_exe = exe
                        .strip_prefix(r"\\?\")
                        .unwrap_or(exe)
                        .to_ascii_lowercase();
                    if running_peer_roots.iter().any(|root| {
                        normalized_exe.starts_with(root)
                            && matches!(
                                normalized_exe.as_bytes().get(root.len()),
                                Some(b'\\') | Some(b'/')
                            )
                    }) {
                        return false;
                    }
                }
                true
            })
            .collect();

        check_live_ports_for_service_start(
            &service_id,
            &target_ports,
            &preflight_registry,
            &non_peer_live_ports,
        )?;

        for peer_id in competing_ids {
            let _ =
                state
                    .service_manager
                    .stop_service(&peer_id, None, &mut registry, &mut supervisor);
            registry.release_owner(PortOwnerKind::BuiltinService, &peer_id);
        }
    }

    let result = state.service_manager.start_service(
        &state.resolved_paths.data_dir,
        &service_id,
        &version,
        overrides.as_ref(),
        &mut registry,
        &mut supervisor,
    )?;

    Ok(map_lifecycle_result(result, false))
}

pub(crate) fn exec_services_stop(
    state: &AppState,
    service_id: String,
    version: Option<String>,
) -> MyEnvResult<IpcServiceLifecycleResult> {
    validate_phase2_segment("service_id", &service_id)?;
    if let Some(ref ver) = version {
        validate_phase2_segment("version", ver)?;
    }

    if state
        .service_manager
        .manifest()
        .find_service(&service_id)
        .is_none()
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Unknown service ID '{service_id}' in MyEnv service manifest"),
        ));
    }

    let mut registry = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

    let mut result = state.service_manager.stop_service(
        &service_id,
        version.as_deref(),
        &mut registry,
        &mut supervisor,
    )?;
    if result.version.is_empty() {
        result.version = "default".to_string();
    }
    Ok(map_lifecycle_result(result, false))
}

pub(crate) fn exec_services_restart(
    state: &AppState,
    service_id: String,
    version: String,
) -> MyEnvResult<IpcServiceLifecycleResult> {
    validate_phase2_segment("service_id", &service_id)?;
    validate_phase2_segment("version", &version)?;

    let install_dir = service_install_dir(&state.resolved_paths.data_dir, &service_id, &version)?;
    reject_reparse_points_in_ancestry(&install_dir)?;
    let config_path =
        config_path_for_service(&state.resolved_paths.data_dir, &service_id, &version)?;
    reject_reparse_points_in_ancestry(&config_path)?;

    let mut registry = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

    let result = state.service_manager.restart_service(
        &state.resolved_paths.data_dir,
        &service_id,
        &version,
        None,
        &mut registry,
        &mut supervisor,
    )?;

    Ok(map_lifecycle_result(result, false))
}

pub(crate) async fn exec_services_diagnose_conflicts(
    state: &AppState,
    service_id: Option<String>,
) -> MyEnvResult<Vec<PortConflictDiagnosis>> {
    if let Some(ref id) = service_id {
        validate_phase2_segment("service_id", id)?;
    }

    let registry_snapshot = {
        let guard = state
            .port_registry
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        guard.clone()
    };

    let manager = state.service_manager.clone();
    tokio::task::spawn_blocking(move || {
        let all_conflicts = manager.diagnose_conflicts(&registry_snapshot)?;
        let Some(filter_id) = service_id else {
            return Ok(all_conflicts);
        };
        let is_web_server = manager
            .manifest()
            .find_service(&filter_id)
            .map(|entry| entry.category == ServiceCategory::WebServer)
            .unwrap_or(false);
        Ok(all_conflicts
            .into_iter()
            .filter(|conflict| {
                let owner = conflict.expected_owner_id.as_deref();
                owner == Some(filter_id.as_str()) || (is_web_server && owner == Some("web_server"))
            })
            .collect())
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Conflict diagnosis task join failure: {e}")))?
}

pub(crate) fn exec_services_read_config(
    state: &AppState,
    service_id: String,
    version: String,
) -> MyEnvResult<IpcServiceConfigDocument> {
    validate_phase2_segment("service_id", &service_id)?;
    validate_phase2_segment("version", &version)?;

    let config_path =
        config_path_for_service(&state.resolved_paths.data_dir, &service_id, &version)?;
    let backup_path = backup_path_for(&config_path);
    reject_reparse_points_in_ancestry(&config_path)?;
    reject_reparse_points_in_ancestry(&backup_path)?;

    let doc = state.service_manager.read_service_config(
        &state.resolved_paths.data_dir,
        &service_id,
        &version,
    )?;

    let default_sec = default_section_for_service(&service_id).map(str::to_string);
    let visual_fields = doc
        .visual_fields
        .into_iter()
        .map(|field| IpcVisualConfigField {
            key: field.key,
            label: field.label,
            section: default_sec.clone(),
            field_type: field.field_type,
            value: field.value,
            default_value: field.default_value,
            description: field.description,
            options: None,
        })
        .collect();

    Ok(IpcServiceConfigDocument {
        service_id: doc.service_id,
        version: doc.version,
        config_path: doc.config_path.to_string_lossy().into_owned(),
        format: doc.format,
        raw_content: doc.raw_content,
        visual_fields,
        diagnostics: doc.diagnostics,
        raw_only: doc.raw_only,
        has_backup: doc.has_backup,
        last_valid_backup_at: doc.last_valid_backup_at,
    })
}

pub(crate) fn exec_services_patch_visual_config(
    state: &AppState,
    service_id: String,
    version: String,
    raw_content: String,
    patches: Vec<IpcVisualConfigPatch>,
) -> MyEnvResult<IpcConfigPatchResult> {
    validate_phase2_segment("service_id", &service_id)?;
    validate_phase2_segment("version", &version)?;
    validate_config_payload_limits(&raw_content)?;

    if patches.len() > MAX_VISUAL_PATCHES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Too many visual config patches ({}); maximum allowed is {MAX_VISUAL_PATCHES}",
                patches.len()
            ),
        ));
    }

    for patch in &patches {
        if patch.key.is_empty() || patch.key.len() > MAX_PATCH_KEY_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Visual config patch key length ({} bytes) must be within 1..={MAX_PATCH_KEY_BYTES} bytes",
                    patch.key.len()
                ),
            ));
        }
        if patch.key.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Visual config patch key must not contain NUL bytes",
            ));
        }
        if patch.value.len() > MAX_PATCH_VALUE_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Visual config patch value for '{}' ({} bytes) exceeds maximum allowed size ({MAX_PATCH_VALUE_BYTES} bytes)",
                    patch.key,
                    patch.value.len()
                ),
            ));
        }
        if patch.value.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Visual config patch value for '{}' must not contain NUL bytes",
                    patch.key
                ),
            ));
        }
        if let Some(ref sec) = patch.section {
            if sec.len() > MAX_SECTION_NAME_BYTES {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Visual config patch section name ({} bytes) exceeds maximum allowed size ({MAX_SECTION_NAME_BYTES} bytes)",
                        sec.len()
                    ),
                ));
            }
            if sec.contains('\0') {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Visual config patch section name must not contain NUL bytes",
                ));
            }
            if !sec.is_empty()
                && (sec.trim().is_empty()
                    || !sec.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b' ')
                    }))
            {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Invalid visual config patch section name '{sec}': only ASCII letters, digits, '_', '.', '-', and spaces are allowed"
                    ),
                ));
            }
        }
    }

    if state
        .service_manager
        .manifest()
        .find_service(&service_id)
        .is_none()
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Unknown service ID '{service_id}' in MyEnv service manifest"),
        ));
    }

    let format = config_format_for_service(&service_id);
    if format == ConfigFormat::Ini {
        let default_sec = default_section_for_service(&service_id);
        let mut current = raw_content;
        let mut changed_keys: Vec<String> = Vec::new();
        let mut seen_keys: HashSet<String> = HashSet::new();

        if patches.is_empty() {
            let diagnostics = validate_config_syntax(format, &current);
            let raw_only = diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Error);
            return Ok(IpcConfigPatchResult {
                patched_content: current,
                diagnostics,
                raw_only,
                changed_keys,
            });
        }

        for patch in &patches {
            let mut single = BTreeMap::new();
            single.insert(patch.key.clone(), patch.value.clone());
            let target_section = patch
                .section
                .as_deref()
                .filter(|s| !s.is_empty())
                .or(default_sec);
            let outcome = patch_ini_directives_with_section(&current, &single, target_section)?;
            if outcome.raw_only {
                return Ok(IpcConfigPatchResult {
                    patched_content: current,
                    diagnostics: outcome.diagnostics,
                    raw_only: true,
                    changed_keys: Vec::new(),
                });
            }
            if outcome.content.len() > MAX_CONFIG_RAW_BYTES {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Patched configuration ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                        outcome.content.len()
                    ),
                ));
            }
            for k in outcome
                .updated_keys
                .into_iter()
                .chain(outcome.inserted_keys)
            {
                if seen_keys.insert(k.clone()) {
                    changed_keys.push(k);
                }
            }
            current = outcome.content;
        }

        if current.len() > MAX_CONFIG_RAW_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Patched configuration ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                    current.len()
                ),
            ));
        }

        let diagnostics = validate_config_syntax(format, &current);
        let raw_only = diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error);

        return Ok(IpcConfigPatchResult {
            patched_content: current,
            diagnostics,
            raw_only,
            changed_keys,
        });
    }

    let mut patch_map = BTreeMap::new();
    for patch in patches {
        patch_map.insert(patch.key, patch.value);
    }

    let patched = state.service_manager.patch_visual_config(
        &state.resolved_paths.data_dir,
        &service_id,
        &version,
        Some(&raw_content),
        &patch_map,
    )?;

    if patched.raw_content.len() > MAX_CONFIG_RAW_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Patched configuration ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                patched.raw_content.len()
            ),
        ));
    }

    let mut changed_keys = Vec::new();
    let mut seen = HashSet::new();
    for key in patched
        .updated_keys
        .into_iter()
        .chain(patched.inserted_keys)
    {
        if seen.insert(key.clone()) {
            changed_keys.push(key);
        }
    }

    Ok(IpcConfigPatchResult {
        patched_content: patched.raw_content,
        diagnostics: patched.diagnostics,
        raw_only: patched.raw_only,
        changed_keys,
    })
}

pub(crate) fn exec_services_validate_and_save_config(
    state: &AppState,
    service_id: String,
    version: String,
    raw_content: String,
    auto_restart: bool,
) -> MyEnvResult<IpcConfigSaveResult> {
    validate_phase2_segment("service_id", &service_id)?;
    validate_phase2_segment("version", &version)?;
    validate_config_payload_limits(&raw_content)?;

    let config_path =
        config_path_for_service(&state.resolved_paths.data_dir, &service_id, &version)?;
    let backup_path = backup_path_for(&config_path);
    reject_reparse_points_in_ancestry(&config_path)?;
    reject_reparse_points_in_ancestry(&backup_path)?;
    if auto_restart {
        let install_dir =
            service_install_dir(&state.resolved_paths.data_dir, &service_id, &version)?;
        reject_reparse_points_in_ancestry(&install_dir)?;
    }

    let mut registry = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

    let saved = state.service_manager.validate_and_save_config(
        &state.resolved_paths.data_dir,
        &service_id,
        &version,
        &raw_content,
        auto_restart,
        &mut registry,
        &mut supervisor,
    )?;

    Ok(map_save_result(saved))
}

pub(crate) fn exec_services_revert_last_valid_config(
    state: &AppState,
    service_id: String,
    version: String,
) -> MyEnvResult<IpcConfigRevertResult> {
    validate_phase2_segment("service_id", &service_id)?;
    validate_phase2_segment("version", &version)?;

    let config_path =
        config_path_for_service(&state.resolved_paths.data_dir, &service_id, &version)?;
    let backup_path = backup_path_for(&config_path);
    reject_reparse_points_in_ancestry(&config_path)?;
    reject_reparse_points_in_ancestry(&backup_path)?;

    let format = config_format_for_service(&service_id);
    let reverted = state.service_manager.revert_last_valid_config(
        &state.resolved_paths.data_dir,
        &service_id,
        &version,
    )?;
    let diagnostics = validate_config_syntax(format, &reverted.raw_content);

    Ok(IpcConfigRevertResult {
        restored_content: reverted.raw_content,
        config_path: reverted.config_path.to_string_lossy().into_owned(),
        backup_path: reverted.backup_path.to_string_lossy().into_owned(),
        lines_changed: reverted.lines_changed,
        diagnostics,
    })
}

pub(crate) fn exec_services_list_php_extensions(
    state: &AppState,
    version: String,
    thread_safety: Option<IpcPhpThreadSafety>,
    compiler: Option<IpcPhpCompiler>,
    arch: Option<IpcPhpArch>,
) -> MyEnvResult<IpcPhpExtensionCatalogResponse> {
    validate_phase2_segment("version", &version)?;

    let php_dir = service_install_dir(&state.resolved_paths.data_dir, "php", &version)?;
    let php_ini = php_dir.join("php.ini");
    let php_ext_dir = php_dir.join("ext");
    reject_reparse_points_in_ancestry(&php_dir)?;
    reject_reparse_points_in_ancestry(&php_ini)?;
    reject_reparse_points_in_ancestry(&php_ext_dir)?;

    let target_arch = arch.unwrap_or(IpcPhpArch::X64);
    let internal = list_php_extensions_fs(
        &php_dir,
        &version,
        thread_safety.map(PhpThreadSafety::from),
        compiler.map(PhpCompiler::from),
        target_arch.as_str(),
    )?;

    let (fastcgi_port, xdebug_port) = resolve_php_preview_ports(state, &version)?;

    let extensions = internal
        .extensions
        .into_iter()
        .map(|ext| map_php_extension_entry(ext, &php_ext_dir))
        .collect();

    Ok(IpcPhpExtensionCatalogResponse {
        php_version: internal.php_version,
        php_major_minor: internal.php_major_minor,
        thread_safety: IpcPhpThreadSafety::from(internal.thread_safety),
        compiler: IpcPhpCompiler::from(internal.compiler),
        arch: IpcPhpArch::from_str_lossy(&internal.arch),
        fastcgi_port,
        xdebug_port,
        extensions,
    })
}

pub(crate) fn exec_services_toggle_php_extension(
    state: &AppState,
    version: String,
    extension_id: String,
    enabled: bool,
    thread_safety: Option<IpcPhpThreadSafety>,
    compiler: Option<IpcPhpCompiler>,
) -> MyEnvResult<IpcPhpExtensionToggleResult> {
    validate_phase2_segment("version", &version)?;
    validate_phase2_segment("extension_id", &extension_id)?;

    let php_dir = service_install_dir(&state.resolved_paths.data_dir, "php", &version)?;
    let php_ini = php_dir.join("php.ini");
    let php_ini_bak = backup_path_for(&php_ini);
    let php_ext_dir = php_dir.join("ext");
    reject_reparse_points_in_ancestry(&php_dir)?;
    reject_reparse_points_in_ancestry(&php_ini)?;
    reject_reparse_points_in_ancestry(&php_ini_bak)?;
    reject_reparse_points_in_ancestry(&php_ext_dir)?;

    // Reject symlinked or reparse-pointed target `.dll` files before mutating `php.ini`.
    let target_stem = normalize_php_ext_stem(&extension_id);
    if let Some(ext_entry) = builtin_php_extension_catalog().into_iter().find(|ext| {
        ext.id.eq_ignore_ascii_case(&target_stem)
            || ext.dll_name.eq_ignore_ascii_case(&extension_id)
    }) {
        let target_dll = php_ext_dir.join(&ext_entry.dll_name);
        reject_reparse_points_in_ancestry(&target_dll)?;
    }

    let toggled = toggle_php_extension_fs(
        &php_dir,
        &version,
        &extension_id,
        enabled,
        thread_safety.map(PhpThreadSafety::from),
        compiler.map(PhpCompiler::from),
        "x64",
    )?;

    Ok(IpcPhpExtensionToggleResult {
        extension_id: toggled.extension_id,
        dll_name: toggled.dll_name,
        enabled: toggled.enabled,
        config_path: toggled.php_ini_path.to_string_lossy().into_owned(),
        patched_content: toggled.patched_content,
    })
}

pub(crate) fn exec_pty_spawn_with_callback(
    state: &AppState,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    shell: Option<String>,
    on_event: Arc<dyn Fn(PtyOutputEvent) + Send + Sync>,
) -> MyEnvResult<PtySessionInfo> {
    let parsed_shell = match shell {
        Some(raw) => Some(PtyShellKind::parse(&raw)?),
        None => None,
    };

    state
        .pty_manager
        .spawn_with_callback(cols, rows, cwd.as_deref(), parsed_shell, on_event)
}

pub(crate) fn exec_pty_write(
    state: &AppState,
    session_id: String,
    data: String,
) -> MyEnvResult<()> {
    state.pty_manager.write(&session_id, &data)
}

pub(crate) fn exec_pty_resize(
    state: &AppState,
    session_id: String,
    cols: u16,
    rows: u16,
) -> MyEnvResult<()> {
    state.pty_manager.resize(&session_id, cols, rows)
}

pub(crate) fn exec_pty_kill(state: &AppState, session_id: String) -> MyEnvResult<()> {
    state.pty_manager.kill(&session_id)
}

// ---------------------------------------------------------------------------
// 16 Exported Phase 2 Tauri v2 Commands (Exact Names & camelCase Parameters)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn services_list_catalog(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<IpcServiceCatalogItem>> {
    exec_services_list_catalog(&state)
}

#[tauri::command]
pub async fn services_list_installed(
    state: State<'_, AppState>,
    service_id: Option<String>,
) -> MyEnvResult<Vec<InstalledVersion>> {
    exec_services_list_installed(&state, service_id)
}

#[tauri::command]
pub async fn services_start(
    state: State<'_, AppState>,
    service_id: String,
    version: String,
    port_override: Option<u16>,
) -> MyEnvResult<IpcServiceLifecycleResult> {
    exec_services_start(&state, service_id, version, port_override)
}

#[tauri::command]
pub async fn services_stop(
    state: State<'_, AppState>,
    service_id: String,
    version: Option<String>,
) -> MyEnvResult<IpcServiceLifecycleResult> {
    exec_services_stop(&state, service_id, version)
}

#[tauri::command]
pub async fn services_restart(
    state: State<'_, AppState>,
    service_id: String,
    version: String,
) -> MyEnvResult<IpcServiceLifecycleResult> {
    exec_services_restart(&state, service_id, version)
}

#[tauri::command]
pub async fn services_diagnose_conflicts(
    state: State<'_, AppState>,
    service_id: Option<String>,
) -> MyEnvResult<Vec<PortConflictDiagnosis>> {
    exec_services_diagnose_conflicts(&state, service_id).await
}

#[tauri::command]
pub async fn services_read_config(
    state: State<'_, AppState>,
    service_id: String,
    version: String,
) -> MyEnvResult<IpcServiceConfigDocument> {
    exec_services_read_config(&state, service_id, version)
}

#[tauri::command]
pub async fn services_patch_visual_config(
    state: State<'_, AppState>,
    service_id: String,
    version: String,
    raw_content: String,
    patches: Vec<IpcVisualConfigPatch>,
) -> MyEnvResult<IpcConfigPatchResult> {
    exec_services_patch_visual_config(&state, service_id, version, raw_content, patches)
}

#[tauri::command]
pub async fn services_validate_and_save_config(
    state: State<'_, AppState>,
    service_id: String,
    version: String,
    raw_content: String,
    auto_restart: bool,
) -> MyEnvResult<IpcConfigSaveResult> {
    exec_services_validate_and_save_config(&state, service_id, version, raw_content, auto_restart)
}

#[tauri::command]
pub async fn services_revert_last_valid_config(
    state: State<'_, AppState>,
    service_id: String,
    version: String,
) -> MyEnvResult<IpcConfigRevertResult> {
    exec_services_revert_last_valid_config(&state, service_id, version)
}

#[tauri::command]
pub async fn services_list_php_extensions(
    state: State<'_, AppState>,
    version: String,
    thread_safety: Option<IpcPhpThreadSafety>,
    compiler: Option<IpcPhpCompiler>,
    arch: Option<IpcPhpArch>,
) -> MyEnvResult<IpcPhpExtensionCatalogResponse> {
    exec_services_list_php_extensions(&state, version, thread_safety, compiler, arch)
}

#[tauri::command]
pub async fn services_toggle_php_extension(
    state: State<'_, AppState>,
    version: String,
    extension_id: String,
    enabled: bool,
    thread_safety: Option<IpcPhpThreadSafety>,
    compiler: Option<IpcPhpCompiler>,
) -> MyEnvResult<IpcPhpExtensionToggleResult> {
    exec_services_toggle_php_extension(
        &state,
        version,
        extension_id,
        enabled,
        thread_safety,
        compiler,
    )
}

#[tauri::command]
pub async fn pty_spawn(
    state: State<'_, AppState>,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    shell: Option<String>,
    on_event: Channel<PtyOutputEvent>,
) -> MyEnvResult<PtySessionInfo> {
    let callback: Arc<dyn Fn(PtyOutputEvent) + Send + Sync> = Arc::new(move |event| {
        let _ = on_event.send(event);
    });
    exec_pty_spawn_with_callback(&state, cols, rows, cwd, shell, callback)
}

#[tauri::command]
pub async fn pty_write(
    state: State<'_, AppState>,
    session_id: String,
    data: String,
) -> MyEnvResult<()> {
    exec_pty_write(&state, session_id, data)
}

#[tauri::command]
pub async fn pty_resize(
    state: State<'_, AppState>,
    session_id: String,
    cols: u16,
    rows: u16,
) -> MyEnvResult<()> {
    exec_pty_resize(&state, session_id, cols, rows)
}

#[tauri::command]
pub async fn pty_kill(state: State<'_, AppState>, session_id: String) -> MyEnvResult<()> {
    exec_pty_kill(&state, session_id)
}
