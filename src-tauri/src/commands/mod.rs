pub mod phase2;
pub mod phase3;
pub mod phase4;

pub use phase2::{
    pty_kill, pty_resize, pty_spawn, pty_write, services_diagnose_conflicts, services_list_catalog,
    services_list_installed, services_list_php_extensions, services_patch_visual_config,
    services_read_config, services_restart, services_revert_last_valid_config, services_start,
    services_stop, services_toggle_php_extension, services_validate_and_save_config,
    IpcConfigPatchResult, IpcConfigRevertResult, IpcConfigSaveResult, IpcPhpArch, IpcPhpCompiler,
    IpcPhpExtensionCatalogResponse, IpcPhpExtensionEntry, IpcPhpExtensionToggleResult,
    IpcPhpThreadSafety, IpcServiceCatalogItem, IpcServiceConfigDocument, IpcServiceLifecycleResult,
    IpcVisualConfigField, IpcVisualConfigPatch,
};
pub use phase3::{
    dashboard_get_topology, dashboard_reapply_all, dashboard_reload_all, dashboard_stop_all,
    dashboard_switch_global_php, databases_create, databases_create_snapshot,
    databases_drop_typed_confirm, databases_list, databases_list_engines, databases_list_snapshots,
    databases_open_admin_ui, databases_restore_snapshot_safe, databases_toggle_mongo_rs0,
    environment_get_toolchains, environment_inspect_shell_hooks, environment_install_shell_hook,
    environment_list_allowlist, environment_list_path_entries, environment_remove_allowlist_dir,
    environment_save_user_path, environment_trust_project_dir, environment_uninstall_shell_hook,
    git_commit, git_pull_push, git_stage_toggle, git_status, git_switch_branch,
    sites_control_process, sites_create, sites_delete, sites_get_vhost, sites_list,
    sites_list_processes, sites_park_dir, sites_read_env_masked, sites_save_env_entries,
    sites_save_vhost_template, sites_sync_myenv_json, sites_unpark_dir, sites_update,
    sites_upsert_process, startup_groups_delete, startup_groups_list, startup_groups_save,
    startup_groups_set_default, startup_groups_start, startup_groups_stop,
    startup_groups_validate_conflicts, tray_get_state, tray_quit_app, tray_set_style,
    tray_show_main_window, DashboardActionKind, DashboardActionResult, DashboardServiceNode,
    DashboardTopologySnapshot, SecondaryRuntimeSummary,
};
pub use phase4::{
    network_apply_hosts_profile, network_check_site_exposure, network_delete_hosts_profile,
    network_dns_status, network_export_root_ca, network_flush_dns, network_generate_qr_svg,
    network_get_proxy_config, network_list_hosts_profiles, network_list_site_certs,
    network_list_tunnels, network_reissue_site_certs, network_restore_nic_dns,
    network_retrust_all_runtimes, network_save_hosts_entries, network_save_hosts_profile,
    network_save_proxy_config, network_save_tunnel_token, network_start_cloudflare_tunnel,
    network_stop_all_tunnels, network_stop_tunnel, network_test_proxy_latency,
    network_toggle_local_dns, network_tunnel_stream_subscribe, services_control_custom_module,
    services_delete_custom_module, services_embedded_ftp_control, services_embedded_ftp_status,
    services_embedded_http_control, services_embedded_http_status, services_list_bundled_tools,
    services_list_custom_modules, services_upsert_custom_module,
};

use crate::AppState;
use myenv_core::config::Settings;
use myenv_core::db::{verify_migration_sql, MigrationReport, MIGRATION_0001_INIT};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::hosts::{read_hosts_file, HostsDocument};
use myenv_core::nic_dns::{list_windows_nic_dns, NicDnsAdapter};
use myenv_core::paths::{MyEnvPaths, ResolvedDataDir};
use myenv_core::platform::{OsPlatform, WindowsPlatform};
use myenv_core::ssl::{
    inspect_ca_trust_matrix, CaTrustMatrix, RootCaInfo, SiteCertInfo, ROOT_CA_CERT_FILENAME,
};
use myenv_helper::{
    default_program_data_root, probe_helper_status, reject_reparse_points_in_ancestry, HelperStatus,
};
use myenv_services::downloader::{validate_sha256_hex, verify_file_sha256, ChecksumReport};
use myenv_services::port_inspector::{inspect_live_tcp_ports, LivePortOwner};
use myenv_services::port_registry::PortAllocation;
use myenv_services::supervisor::SupervisedProcessInfo;
use serde_json::Value;
use std::path::{Component, Path, PathBuf, Prefix};
use tauri::State;

pub(crate) fn exec_settings_get(state: &AppState) -> MyEnvResult<Settings> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    Settings::load_from_path(&paths.settings_file())
}

pub(crate) fn exec_settings_update(state: &AppState, settings: Settings) -> MyEnvResult<Settings> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    settings.save_atomic(&paths.settings_file())?;
    Ok(settings)
}

pub(crate) fn exec_dashboard_get_port_registry(
    state: &AppState,
) -> MyEnvResult<Vec<PortAllocation>> {
    let guard = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    Ok(guard.list_allocations())
}

pub(crate) async fn exec_network_get_ca_trust_matrix(
    state: &AppState,
) -> MyEnvResult<CaTrustMatrix> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let root_ca_path = paths.certs_ca_dir().join(ROOT_CA_CERT_FILENAME);
    let data_dir = paths.data_dir;

    tokio::task::spawn_blocking(move || Ok(inspect_ca_trust_matrix(&root_ca_path, &data_dir)))
        .await
        .map_err(|e| MyEnvError::internal(format!("CA trust matrix task join failure: {e}")))?
}

pub(crate) async fn exec_network_ensure_root_ca(state: &AppState) -> MyEnvResult<RootCaInfo> {
    let certs_dir = state.resolved_paths.data_dir.join("certs");
    state.ssl_manager.ensure_root_ca_async(certs_dir).await
}

pub(crate) async fn exec_network_issue_site_cert(
    state: &AppState,
    domain: String,
    extra_sans: Option<Vec<String>>,
) -> MyEnvResult<SiteCertInfo> {
    let certs_dir = state.resolved_paths.data_dir.join("certs");
    state
        .ssl_manager
        .issue_site_cert_async(certs_dir, domain, extra_sans.unwrap_or_default())
        .await
}

pub(crate) fn exec_supervisor_list_processes(
    state: &AppState,
) -> MyEnvResult<Vec<SupervisedProcessInfo>> {
    let mut guard = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    Ok(guard.list_processes())
}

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

/// Pure in-memory validation & Windows case-insensitive component normalization (zero disk I/O).
/// Rejects empty strings, interior NULs, UNC/device prefixes (`\\`, `//`, `\\.\`, `\\?\`),
/// NTFS Alternate Data Streams (`:` outside drive prefix), `.`/`..` traversal, relative paths,
/// non-disk prefixes, trailing dots/spaces, and Windows reserved device names.
fn normalize_absolute_disk_path_ci(path: &Path) -> MyEnvResult<PathBuf> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        if path.as_os_str().encode_wide().any(|unit| unit == 0) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                "Path contains forbidden interior NUL code unit",
            ));
        }
    }

    let raw = path.to_string_lossy();
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            "Path is empty or contains NUL bytes",
        ));
    }

    if raw.starts_with(r"\\") || raw.starts_with("//") {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("UNC or device namespace path is forbidden: '{raw}'"),
        ));
    }

    let mut colon_indices = raw.match_indices(':').map(|(i, _)| i);
    if let Some(first) = colon_indices.next() {
        let valid_drive_colon = first == 1
            && raw
                .as_bytes()
                .first()
                .map(|b| b.is_ascii_alphabetic())
                .unwrap_or(false);
        if !valid_drive_colon || colon_indices.next().is_some() {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!("NTFS Alternate Data Stream or malformed colon forbidden in path: '{raw}'"),
            ));
        }
    }

    for segment in raw.split(['\\', '/']) {
        if segment == "." || segment == ".." {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Relative dot segment ('{segment}') is strictly forbidden in path: '{raw}'"
                ),
            ));
        }
        if !segment.is_empty() && (segment.ends_with('.') || segment.ends_with(' ')) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!("Windows-unsafe trailing dot or space in path segment '{segment}'"),
            ));
        }
    }

    let mut drive_letter: Option<char> = None;
    let mut has_root_dir = false;
    let mut normal_segments: Vec<String> = Vec::new();

    for comp in path.components() {
        match comp {
            Component::ParentDir | Component::CurDir => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!("Path traversal or curdir component is strictly forbidden: '{raw}'"),
                ));
            }
            Component::Prefix(prefix_comp) => match prefix_comp.kind() {
                Prefix::Disk(drive_byte) => {
                    drive_letter = Some((drive_byte as char).to_ascii_lowercase());
                }
                _ => {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!("Non-disk path prefix is forbidden: '{raw}'"),
                    ));
                }
            },
            Component::RootDir => {
                has_root_dir = true;
            }
            Component::Normal(seg) => {
                let seg_str = seg.to_string_lossy();
                if is_windows_reserved_device_name(&seg_str) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!("Windows reserved device name '{seg_str}' is forbidden in path: '{raw}'"),
                    ));
                }
                normal_segments.push(seg_str.to_ascii_lowercase());
            }
        }
    }

    #[cfg(windows)]
    let mut normalized = {
        let Some(drive) = drive_letter else {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Checksum verification requires an absolute drive-letter path, got '{raw}'"
                ),
            ));
        };
        if !has_root_dir {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Checksum verification requires an absolute drive-letter path, got '{raw}'"
                ),
            ));
        }
        PathBuf::from(format!("{drive}:\\"))
    };

    #[cfg(not(windows))]
    let mut normalized = {
        let _ = drive_letter;
        if !has_root_dir {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!("Checksum verification requires an absolute path, got '{raw}'"),
            ));
        }
        PathBuf::from("/")
    };

    for seg in normal_segments {
        normalized.push(seg);
    }

    Ok(normalized)
}

/// Lexically confines `candidate` strictly inside one of MyEnv's three managed checksum
/// subdirectories (`<DataDir>\downloads`, `<DataDir>\models\gguf`, `<DataDir>\services`)
/// without touching disk.
fn confine_checksum_path_lexical(data_dir: &Path, candidate: &Path) -> MyEnvResult<()> {
    let norm_candidate = normalize_absolute_disk_path_ci(candidate)?;

    let allowed_roots = [
        data_dir.join("downloads"),
        data_dir.join("models").join("gguf"),
        data_dir.join("services"),
    ];

    for root in &allowed_roots {
        let norm_root = normalize_absolute_disk_path_ci(root)?;
        if norm_candidate.starts_with(&norm_root) && norm_candidate != norm_root {
            return Ok(());
        }
    }

    Err(MyEnvError::new(
        ErrorCode::ErrPathOutsideAllowlist,
        format!(
            "Checksum verification path '{}' is outside MyEnv managed directories (downloads, models\\gguf, services)",
            candidate.display()
        ),
    )
    .with_hint(
        "Verify only files located inside <DataDir>\\downloads, <DataDir>\\models\\gguf, or <DataDir>\\services.",
    )
    .with_detail("path", Value::String(candidate.display().to_string())))
}

pub(crate) async fn exec_downloads_verify_file_sha256(
    state: &AppState,
    file_path: String,
    expected_sha256: String,
) -> MyEnvResult<ChecksumReport> {
    let candidate = PathBuf::from(&file_path);
    // 1. Confine path lexically inside managed DataDir subdirectories BEFORE touching disk.
    confine_checksum_path_lexical(&state.resolved_paths.data_dir, &candidate)?;
    // 2. Validate expected SHA-256 is strictly 64 ASCII hex characters BEFORE touching disk.
    let normalized_sha = validate_sha256_hex(&expected_sha256)?;

    tokio::task::spawn_blocking(move || {
        // 3. Reject any NTFS symlink, junction, or reparse point along the ancestry.
        reject_reparse_points_in_ancestry(&candidate)?;
        verify_file_sha256(&candidate, &normalized_sha)
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Checksum verification task join failure: {e}")))?
}

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> MyEnvResult<Settings> {
    exec_settings_get(&state)
}

#[tauri::command]
pub fn settings_update(state: State<'_, AppState>, settings: Settings) -> MyEnvResult<Settings> {
    exec_settings_update(&state, settings)
}

#[tauri::command]
pub fn paths_resolve(state: State<'_, AppState>) -> ResolvedDataDir {
    state.resolved_paths.clone()
}

#[tauri::command]
pub fn dashboard_get_port_registry(state: State<'_, AppState>) -> MyEnvResult<Vec<PortAllocation>> {
    exec_dashboard_get_port_registry(&state)
}

#[tauri::command]
pub fn db_verify_schema() -> MyEnvResult<MigrationReport> {
    verify_migration_sql(MIGRATION_0001_INIT)
}

#[tauri::command]
pub async fn dashboard_inspect_live_ports() -> MyEnvResult<Vec<LivePortOwner>> {
    tokio::task::spawn_blocking(inspect_live_tcp_ports)
        .await
        .map_err(|e| MyEnvError::internal(format!("Port inspection task join failure: {e}")))?
}

#[tauri::command]
pub async fn helper_get_status() -> MyEnvResult<HelperStatus> {
    tokio::task::spawn_blocking(|| {
        let program_data_root = default_program_data_root()?;
        Ok(probe_helper_status(&program_data_root))
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Helper probe task join failure: {e}")))?
}

#[tauri::command]
pub async fn network_list_hosts() -> MyEnvResult<HostsDocument> {
    tokio::task::spawn_blocking(|| {
        let hosts_path = WindowsPlatform::new().hosts_file_path();
        read_hosts_file(&hosts_path)
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Hosts read task join failure: {e}")))?
}

#[tauri::command]
pub async fn network_get_ca_trust_matrix(state: State<'_, AppState>) -> MyEnvResult<CaTrustMatrix> {
    exec_network_get_ca_trust_matrix(&state).await
}

#[tauri::command]
pub async fn network_ensure_root_ca(state: State<'_, AppState>) -> MyEnvResult<RootCaInfo> {
    exec_network_ensure_root_ca(&state).await
}

#[tauri::command]
pub async fn network_issue_site_cert(
    state: State<'_, AppState>,
    domain: String,
    extra_sans: Option<Vec<String>>,
) -> MyEnvResult<SiteCertInfo> {
    exec_network_issue_site_cert(&state, domain, extra_sans).await
}

#[tauri::command]
pub async fn network_list_nic_dns() -> MyEnvResult<Vec<NicDnsAdapter>> {
    tokio::task::spawn_blocking(list_windows_nic_dns)
        .await
        .map_err(|e| MyEnvError::internal(format!("NIC DNS inspection task join failure: {e}")))?
}

#[tauri::command]
pub fn supervisor_list_processes(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<SupervisedProcessInfo>> {
    exec_supervisor_list_processes(&state)
}

#[tauri::command]
pub async fn downloads_verify_file_sha256(
    state: State<'_, AppState>,
    file_path: String,
    expected_sha256: String,
) -> MyEnvResult<ChecksumReport> {
    exec_downloads_verify_file_sha256(&state, file_path, expected_sha256).await
}
