use crate::AppState;
use myenv_core::config_patcher::{
    patch_ini_directives_with_section, save_config_with_backup, ConfigFormat,
};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::hosts::{
    apply_hosts_atomic, delete_hosts_profile, get_hosts_profile, list_hosts_profiles,
    parse_hosts_content, render_hosts_with_custom_and_managed, save_hosts_profile,
    validate_host_entry, FlushDnsResult, HostsProfileRecord, HostsSaveResult,
    SaveHostsProfileRequest, SaveHostsRequest,
};
use myenv_core::paths::{
    is_metadata_reparse_or_symlink, to_forward_slash_quoted, validate_local_path_no_reparse,
    MyEnvPaths,
};
use myenv_core::platform::{NonShellCommand, OsPlatform, WindowsPlatform};
use myenv_core::proxy_secrets::{
    load_proxy_config_view, load_proxy_credentials, redact_proxy_url, save_proxy_config,
    save_tunnel_token, ProxyConfigView, ProxyLatencyResult, SaveProxyConfigRequest,
    SavedTunnelTokenInfo,
};
use myenv_core::qr::{generate_qr_svg, QrSvgResult};
use myenv_core::ssl::{
    export_root_ca_cert, inspect_ca_trust_matrix, list_site_certs, CaRuntimeId, CaTrustState,
    RenewAllCertsResult, RetrustRuntimesResult, RootCaExportResult, SiteCertInventoryItem,
};
use myenv_services::core_drivers::{list_bundled_tools, BundledToolStatus};
use myenv_services::custom_modules::{
    control_custom_module, delete_custom_module, list_custom_modules, upsert_custom_module,
    CustomModuleControlResult, CustomModuleRecord, UpsertCustomModuleRequest,
};
use myenv_services::downloader::{sanitize_url_for_display, DownloadManager, DownloadProxyConfig};
use myenv_services::embedded_dns::{EmbeddedDnsStatus, DEFAULT_DNS_TLD};
use myenv_services::embedded_ftp::EmbeddedFtpStatus;
use myenv_services::embedded_http::EmbeddedHttpStatus;
use myenv_services::port_registry::{
    PortBandTag, PortOwnerKind, PortProtocol, PORT_DNS, PORT_FTP, PORT_HTTP_SERVER,
};
use myenv_services::site_orchestrator::SiteOrchestrator;
use myenv_services::tunnel_manager::{
    check_site_exposure, ShareProvider, StartTunnelRequest, TunnelExposureCheck, TunnelLogEvent,
    TunnelSessionRecord, TunnelState,
};
use reqwest::Url;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::ipc::Channel;
use tauri::State;

const DEFAULT_PROXY_LATENCY_TARGET: &str = "https://cloudflare.com/cdn-cgi/trace";
const PROXY_LATENCY_TIMEOUT: Duration = Duration::from_secs(5);
const COMBINED_CA_BUNDLE_FILENAME: &str = "myenv-combined-ca-bundle.pem";

// ============================================================================
// Domain A — Bundled Tools, Custom User Modules & Embedded HTTP/FTP (9)
// ============================================================================

pub(crate) fn exec_services_list_bundled_tools(
    state: &AppState,
) -> MyEnvResult<Vec<BundledToolStatus>> {
    Ok(list_bundled_tools(
        state.service_manager.manifest(),
        &state.resolved_paths.data_dir,
    ))
}

pub(crate) fn exec_services_list_custom_modules(
    state: &AppState,
) -> MyEnvResult<Vec<CustomModuleRecord>> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    list_custom_modules(&db, &mut supervisor)
}

pub(crate) fn exec_services_upsert_custom_module(
    state: &AppState,
    request: UpsertCustomModuleRequest,
) -> MyEnvResult<CustomModuleRecord> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut port_registry = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    upsert_custom_module(&db, &mut port_registry, &mut supervisor, &request)
}

pub(crate) fn exec_services_delete_custom_module(
    state: &AppState,
    module_id: String,
) -> MyEnvResult<bool> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut port_registry = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    delete_custom_module(&db, &mut port_registry, &mut supervisor, &module_id)
}

pub(crate) async fn exec_services_control_custom_module(
    state: &AppState,
    module_id: String,
    action: String,
) -> MyEnvResult<CustomModuleControlResult> {
    let db_arc = Arc::clone(&state.db);
    let port_arc = Arc::clone(&state.port_registry);
    let sup_arc = Arc::clone(&state.process_supervisor);

    tokio::task::spawn_blocking(move || {
        // Strict canonical lock ordering: db -> port_registry -> process_supervisor (never across .await).
        let db = db_arc
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        let mut port_registry = port_arc
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        let mut supervisor = sup_arc
            .lock()
            .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
        control_custom_module(
            &db,
            &mut port_registry,
            &mut supervisor,
            &module_id,
            &action,
        )
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Custom module control task join failure: {e}")))?
}

pub(crate) fn exec_services_embedded_http_status(
    state: &AppState,
) -> MyEnvResult<EmbeddedHttpStatus> {
    Ok(state.embedded_http.status())
}

pub(crate) async fn exec_services_embedded_http_control(
    state: &AppState,
    action: String,
    root_dir: Option<String>,
    port: Option<u16>,
    directory_listing: Option<bool>,
) -> MyEnvResult<EmbeddedHttpStatus> {
    let normalized_action = action.trim().to_ascii_lowercase();
    let root_path = root_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    if matches!(normalized_action.as_str(), "start" | "restart") {
        let current = state.embedded_http.status();
        let default_http_port = if current.port > 0 {
            current.port
        } else {
            PORT_HTTP_SERVER
        };
        let target_port = port.unwrap_or(default_http_port);

        // Reserve port before async bind, releasing lock immediately (never hold across .await).
        if target_port > 0 {
            let mut reg = state
                .port_registry
                .lock()
                .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
            reg.release_owner(PortOwnerKind::BuiltinService, "httpserver");
            reg.reserve(
                target_port,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "httpserver",
                PortBandTag::Core,
                false,
            )?;
        }

        let res = state
            .embedded_http
            .control(
                &normalized_action,
                root_path.as_deref(),
                port,
                directory_listing,
                None,
            )
            .await;

        match res {
            Ok(status) => {
                let db = state
                    .db
                    .lock()
                    .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
                let reg = state
                    .port_registry
                    .lock()
                    .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
                let _ = reg.persist_to_sqlite(&db);
                Ok(status)
            }
            Err(err) => {
                if let Ok(mut reg) = state.port_registry.lock() {
                    reg.release_owner(PortOwnerKind::BuiltinService, "httpserver");
                }
                Err(err)
            }
        }
    } else if normalized_action == "stop" {
        let status = state
            .embedded_http
            .control("stop", None, None, None, None)
            .await?;
        let db = state
            .db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        let mut reg = state
            .port_registry
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        reg.release_owner(PortOwnerKind::BuiltinService, "httpserver");
        let _ = reg.persist_to_sqlite(&db);
        Ok(status)
    } else {
        Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Unsupported embedded HTTP action '{action}' (expected 'start', 'stop', or 'restart')"
            ),
        ))
    }
}

pub(crate) fn exec_services_embedded_ftp_status(
    state: &AppState,
) -> MyEnvResult<EmbeddedFtpStatus> {
    Ok(state.embedded_ftp.status())
}

pub(crate) async fn exec_services_embedded_ftp_control(
    state: &AppState,
    action: String,
    root_dir: Option<String>,
    port: Option<u16>,
    read_only: Option<bool>,
) -> MyEnvResult<EmbeddedFtpStatus> {
    let normalized_action = action.trim().to_ascii_lowercase();
    let root_path = root_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    if matches!(normalized_action.as_str(), "start" | "restart") {
        let current = state.embedded_ftp.status();
        let default_ftp_port = if current.port > 0 {
            current.port
        } else {
            PORT_FTP
        };
        let target_port = port.unwrap_or(default_ftp_port);

        if target_port > 0 {
            let mut reg = state
                .port_registry
                .lock()
                .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
            reg.release_owner(PortOwnerKind::BuiltinService, "ftp-srv");
            reg.reserve(
                target_port,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "ftp-srv",
                PortBandTag::Core,
                false,
            )?;
        }

        let res = state
            .embedded_ftp
            .control(
                &normalized_action,
                root_path.as_deref(),
                port,
                read_only,
                None,
            )
            .await;

        match res {
            Ok(status) => {
                let db = state
                    .db
                    .lock()
                    .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
                let reg = state
                    .port_registry
                    .lock()
                    .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
                let _ = reg.persist_to_sqlite(&db);
                Ok(status)
            }
            Err(err) => {
                if let Ok(mut reg) = state.port_registry.lock() {
                    reg.release_owner(PortOwnerKind::BuiltinService, "ftp-srv");
                }
                Err(err)
            }
        }
    } else if normalized_action == "stop" {
        let status = state
            .embedded_ftp
            .control("stop", None, None, None, None)
            .await?;
        let db = state
            .db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        let mut reg = state
            .port_registry
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        reg.release_owner(PortOwnerKind::BuiltinService, "ftp-srv");
        let _ = reg.persist_to_sqlite(&db);
        Ok(status)
    } else {
        Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Unsupported embedded FTP action '{action}' (expected 'start', 'stop', or 'restart')"
            ),
        ))
    }
}

// ============================================================================
// Domain B — Cloudflared Tunnels & Print-Safe QR (8)
// ============================================================================

pub(crate) fn exec_network_list_tunnels(state: &AppState) -> MyEnvResult<Vec<TunnelSessionRecord>> {
    Ok(state.tunnel_manager.list_sessions())
}

fn lookup_site_root_and_domain(
    state: &AppState,
    site_id: Option<&str>,
) -> MyEnvResult<(Option<PathBuf>, Option<String>)> {
    let Some(clean_id) = site_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok((None, None));
    };
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let sites = SiteOrchestrator::list_sites(&db, None)?;
    if let Some(site) = sites.into_iter().find(|s| s.id == clean_id) {
        Ok((Some(PathBuf::from(site.root_path)), Some(site.domain)))
    } else {
        Ok((None, None))
    }
}

pub(crate) fn exec_network_check_site_exposure(
    state: &AppState,
    site_id: Option<String>,
    local_url: String,
) -> MyEnvResult<TunnelExposureCheck> {
    let (site_root, site_domain) = lookup_site_root_and_domain(state, site_id.as_deref())?;
    check_site_exposure(
        &state.resolved_paths.data_dir,
        site_root.as_deref(),
        site_id,
        site_domain,
        &local_url,
    )
}

pub(crate) async fn exec_network_start_cloudflare_tunnel(
    state: &AppState,
    mut request: StartTunnelRequest,
) -> MyEnvResult<TunnelSessionRecord> {
    let (site_root, site_domain) = lookup_site_root_and_domain(state, request.site_id.as_deref())?;
    if request.site_domain.is_none() {
        request.site_domain = site_domain;
    }
    state
        .tunnel_manager
        .start_tunnel(
            &state.resolved_paths.data_dir,
            site_root.as_deref(),
            request,
        )
        .await
}

pub(crate) async fn exec_network_stop_tunnel(
    state: &AppState,
    session_id: String,
) -> MyEnvResult<TunnelSessionRecord> {
    state.tunnel_manager.stop_tunnel(&session_id).await
}

pub(crate) async fn exec_network_stop_all_tunnels(state: &AppState) -> MyEnvResult<usize> {
    Ok(state.tunnel_manager.stop_all_tunnels().await)
}

pub(crate) fn exec_network_generate_qr_svg(content: String) -> MyEnvResult<QrSvgResult> {
    generate_qr_svg(&content)
}

pub(crate) fn exec_network_save_tunnel_token(
    state: &AppState,
    profile_name: String,
    token: String,
) -> MyEnvResult<SavedTunnelTokenInfo> {
    save_tunnel_token(&state.resolved_paths.data_dir, &profile_name, &token)
}

// ============================================================================
// Domain C — Visual Hosts & Local Wildcard DNS :53 (9)
// ============================================================================

pub(crate) async fn exec_network_save_hosts_entries_at(
    hosts_path: PathBuf,
    request: SaveHostsRequest,
) -> MyEnvResult<HostsSaveResult> {
    tokio::task::spawn_blocking(move || save_hosts_entries_blocking(&hosts_path, &request))
        .await
        .map_err(|e| MyEnvError::internal(format!("Hosts save task join failure: {e}")))?
}

pub(crate) async fn exec_network_save_hosts_entries(
    request: SaveHostsRequest,
) -> MyEnvResult<HostsSaveResult> {
    let hosts_path = WindowsPlatform::new().hosts_file_path();
    exec_network_save_hosts_entries_at(hosts_path, request).await
}

fn save_hosts_entries_blocking(
    hosts_path: &Path,
    request: &SaveHostsRequest,
) -> MyEnvResult<HostsSaveResult> {
    for entry in &request.managed_entries {
        validate_host_entry(entry)?;
    }
    if let Some(custom) = &request.custom_entries {
        for entry in custom {
            validate_host_entry(entry)?;
        }
    }

    let existing = if hosts_path.exists() {
        fs::read_to_string(hosts_path).unwrap_or_default()
    } else {
        String::new()
    };

    let rendered = render_hosts_with_custom_and_managed(
        &existing,
        &request.managed_entries,
        request.custom_entries.as_deref(),
        request.include_ipv6_loopback,
    )?;
    let preview_doc = parse_hosts_content(&rendered);

    if !request.write_hosts_enabled {
        return Ok(HostsSaveResult {
            applied: false,
            pending_elevation: false,
            managed_count: preview_doc.managed_entries.len(),
            custom_count: preview_doc.custom_entries.len(),
            message:
                "Validated hosts changes without writing OS hosts file (writeHostsEnabled is off)."
                    .to_string(),
            document: preview_doc,
        });
    }

    match apply_hosts_atomic(
        hosts_path,
        &request.managed_entries,
        request.custom_entries.as_deref(),
        request.include_ipv6_loopback,
    ) {
        Ok(doc) => Ok(HostsSaveResult {
            applied: true,
            pending_elevation: false,
            managed_count: doc.managed_entries.len(),
            custom_count: doc.custom_entries.len(),
            message: format!(
                "Updated hosts file atomically ({} managed, {} custom entries).",
                doc.managed_entries.len(),
                doc.custom_entries.len()
            ),
            document: doc,
        }),
        Err(err) => {
            let is_perm_denied = err
                .details
                .as_ref()
                .and_then(|d| d.get("io_kind"))
                .and_then(|v| v.as_str())
                .map(|s| s.eq_ignore_ascii_case("PermissionDenied"))
                .unwrap_or(false)
                || err
                    .message
                    .to_ascii_lowercase()
                    .contains("access is denied");
            if is_perm_denied {
                Ok(HostsSaveResult {
                    applied: false,
                    pending_elevation: true,
                    managed_count: preview_doc.managed_entries.len(),
                    custom_count: preview_doc.custom_entries.len(),
                    message:
                        "Windows elevation (MyEnv Helper Daemon or On-Demand UAC) is required to write C:\\Windows\\System32\\drivers\\etc\\hosts."
                            .to_string(),
                    document: preview_doc,
                })
            } else {
                Err(err)
            }
        }
    }
}

pub(crate) fn exec_network_list_hosts_profiles(
    state: &AppState,
) -> MyEnvResult<Vec<HostsProfileRecord>> {
    list_hosts_profiles(&state.resolved_paths.data_dir)
}

pub(crate) fn exec_network_save_hosts_profile(
    state: &AppState,
    request: SaveHostsProfileRequest,
) -> MyEnvResult<HostsProfileRecord> {
    save_hosts_profile(&state.resolved_paths.data_dir, &request)
}

pub(crate) async fn exec_network_apply_hosts_profile(
    state: &AppState,
    profile_id: String,
) -> MyEnvResult<HostsSaveResult> {
    let data_dir = state.resolved_paths.data_dir.clone();
    let hosts_path = WindowsPlatform::new().hosts_file_path();

    tokio::task::spawn_blocking(move || {
        let profile = get_hosts_profile(&data_dir, &profile_id)?;
        let req = SaveHostsRequest {
            managed_entries: profile.managed_entries,
            custom_entries: Some(profile.custom_entries),
            include_ipv6_loopback: false,
            write_hosts_enabled: true,
        };
        let mut res = save_hosts_entries_blocking(&hosts_path, &req)?;
        if res.applied {
            res.message = format!(
                "Applied hosts profile '{}' ({} managed, {} custom entries).",
                profile.name, res.managed_count, res.custom_count
            );
        }
        Ok(res)
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Apply hosts profile task join failure: {e}")))?
}

pub(crate) fn exec_network_delete_hosts_profile(
    state: &AppState,
    profile_id: String,
) -> MyEnvResult<bool> {
    delete_hosts_profile(&state.resolved_paths.data_dir, &profile_id)
}

pub(crate) async fn exec_network_flush_dns() -> MyEnvResult<FlushDnsResult> {
    tokio::task::spawn_blocking(flush_dns_blocking)
        .await
        .map_err(|e| MyEnvError::internal(format!("Flush DNS task join failure: {e}")))?
}

#[cfg(windows)]
fn flush_dns_blocking() -> MyEnvResult<FlushDnsResult> {
    let cmd = NonShellCommand::new(r"C:\Windows\System32\ipconfig.exe")?.arg("/flushdns")?;
    let mut std_cmd = cmd.build_std_command()?;
    std_cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let output = std_cmd
        .output()
        .map_err(|e| MyEnvError::from_io("Failed executing ipconfig.exe /flushdns", e))?;
    let flushed = output.status.success();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let message = if flushed {
        if stdout.is_empty() {
            "Successfully flushed the Windows DNS Resolver Cache.".to_string()
        } else {
            stdout
        }
    } else if !stderr.is_empty() {
        format!(
            "DNS cache flush exited with status {}: {stderr}",
            output.status
        )
    } else {
        format!("DNS cache flush exited with status {}.", output.status)
    };

    Ok(FlushDnsResult {
        flushed,
        method: "ipconfig.exe /flushdns".to_string(),
        message,
    })
}

#[cfg(not(windows))]
fn flush_dns_blocking() -> MyEnvResult<FlushDnsResult> {
    Ok(FlushDnsResult {
        flushed: false,
        method: "unsupported_platform".to_string(),
        message: "DNS cache flush is only available on Windows in MyEnv v1.0.".to_string(),
    })
}

pub(crate) fn exec_network_dns_status(state: &AppState) -> MyEnvResult<EmbeddedDnsStatus> {
    Ok(state.embedded_dns.status())
}

pub(crate) async fn exec_network_toggle_local_dns(
    state: &AppState,
    enabled: bool,
    tld: Option<String>,
    port: Option<u16>,
) -> MyEnvResult<EmbeddedDnsStatus> {
    if enabled {
        let current = state.embedded_dns.status();
        let eff_tld = tld
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if current.tld.is_empty() {
                    DEFAULT_DNS_TLD.to_string()
                } else {
                    current.tld
                }
            });
        let default_dns_port = if current.port > 0 {
            current.port
        } else {
            PORT_DNS
        };
        let eff_port = port.unwrap_or(default_dns_port);

        if eff_port > 0 {
            let mut reg = state
                .port_registry
                .lock()
                .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
            reg.release_owner(PortOwnerKind::BuiltinService, "dns");
            reg.reserve(
                eff_port,
                PortProtocol::Udp,
                PortOwnerKind::BuiltinService,
                "dns",
                PortBandTag::Core,
                false,
            )?;
            if let Err(err) = reg.reserve(
                eff_port,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "dns",
                PortBandTag::Core,
                false,
            ) {
                reg.release_owner(PortOwnerKind::BuiltinService, "dns");
                return Err(err);
            }
        }

        let res = state
            .embedded_dns
            .start(&eff_tld, eff_port, true, None)
            .await;
        match res {
            Ok(status) => {
                let db = state
                    .db
                    .lock()
                    .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
                let reg = state
                    .port_registry
                    .lock()
                    .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
                let _ = reg.persist_to_sqlite(&db);
                Ok(status)
            }
            Err(err) => {
                if let Ok(mut reg) = state.port_registry.lock() {
                    reg.release_owner(PortOwnerKind::BuiltinService, "dns");
                }
                Err(err)
            }
        }
    } else {
        let status = state.embedded_dns.stop(true, None).await?;
        let db = state
            .db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        let mut reg = state
            .port_registry
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        reg.release_owner(PortOwnerKind::BuiltinService, "dns");
        let _ = reg.persist_to_sqlite(&db);
        Ok(status)
    }
}

pub(crate) async fn exec_network_restore_nic_dns(
    state: &AppState,
) -> MyEnvResult<EmbeddedDnsStatus> {
    let status = state.embedded_dns.stop(true, None).await?;
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut reg = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    reg.release_owner(PortOwnerKind::BuiltinService, "dns");
    let _ = reg.persist_to_sqlite(&db);
    Ok(status)
}

// ============================================================================
// Domain D — DPAPI Proxy & Multi-Runtime Local CA (7)
// ============================================================================

pub(crate) fn exec_network_get_proxy_config(state: &AppState) -> MyEnvResult<ProxyConfigView> {
    load_proxy_config_view(&state.resolved_paths.data_dir)
}

pub(crate) fn exec_network_save_proxy_config(
    state: &AppState,
    request: SaveProxyConfigRequest,
) -> MyEnvResult<ProxyConfigView> {
    save_proxy_config(&state.resolved_paths.data_dir, &request)
}

fn validate_latency_target_url(raw: Option<String>) -> MyEnvResult<String> {
    let candidate = raw
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_PROXY_LATENCY_TARGET);

    if candidate.len() > 512
        || candidate
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Invalid proxy latency test target URL",
        ));
    }

    let parsed = Url::parse(candidate).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Malformed latency test target URL '{candidate}': {e}"),
        )
    })?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Embedded credentials are forbidden in latency test target URL",
        ));
    }

    let host_lower = parsed
        .host_str()
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let is_loopback = matches!(
        host_lower.as_str(),
        "127.0.0.1" | "localhost" | "[::1]" | "::1"
    );
    let scheme_allowed = match parsed.scheme() {
        "https" => true,
        "http" => is_loopback,
        _ => false,
    };
    if !scheme_allowed {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Proxy latency probe requires https:// (or loopback http://127.0.0.1 / http://localhost), got '{}'",
                sanitize_url_for_display(candidate)
            ),
        ));
    }

    Ok(candidate.to_string())
}

pub(crate) async fn exec_network_test_proxy_latency(
    state: &AppState,
    target_url: Option<String>,
) -> MyEnvResult<ProxyLatencyResult> {
    let clean_target = validate_latency_target_url(target_url)?;
    let data_dir = state.resolved_paths.data_dir.clone();

    let (view, creds) = tokio::task::spawn_blocking(move || -> MyEnvResult<_> {
        let view = load_proxy_config_view(&data_dir)?;
        let creds = if view.proxy_auth_enabled {
            load_proxy_credentials(&data_dir)?
        } else {
            None
        };
        Ok((view, creds))
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Proxy config load task join failure: {e}")))??;

    let active_proxy_url = if !view.http_proxy_url.is_empty() {
        Some(view.http_proxy_url.clone())
    } else if !view.socks5_proxy_url.is_empty() {
        Some(view.socks5_proxy_url.clone())
    } else {
        None
    };

    let (proxy_cfg, proxy_summary) = match active_proxy_url {
        Some(url) => {
            let safe_display = redact_proxy_url(&url);
            let summary = if view.proxy_auth_enabled {
                format!("{safe_display} (DPAPI auth)")
            } else {
                safe_display
            };
            let cfg = DownloadProxyConfig {
                url,
                username: creds.as_ref().map(|c| c.username.clone()),
                password: creds.as_ref().map(|c| c.password.clone()),
            };
            (Some(cfg), summary)
        }
        None => (None, "Direct (no proxy configured)".to_string()),
    };

    let client = DownloadManager::build_client(proxy_cfg.as_ref())?;
    let started = Instant::now();
    let resp_res = client
        .get(&clean_target)
        .timeout(PROXY_LATENCY_TIMEOUT)
        .send()
        .await;
    let latency_ms = started.elapsed().as_millis() as u64;

    match resp_res {
        Ok(resp) => {
            let code = resp.status().as_u16();
            Ok(ProxyLatencyResult {
                reachable: true,
                target_url: sanitize_url_for_display(&clean_target),
                proxy_summary: proxy_summary.clone(),
                latency_ms,
                status_code: Some(code),
                message: format!(
                    "Connected to {} (HTTP {code}) in {latency_ms}ms via {proxy_summary}.",
                    sanitize_url_for_display(&clean_target)
                ),
            })
        }
        Err(err) => {
            let mut safe_err = sanitize_url_for_display(&err.without_url().to_string());
            if let Some(c) = &creds {
                if !c.password.is_empty() {
                    safe_err = safe_err.replace(&c.password, "[REDACTED]");
                }
            }
            Ok(ProxyLatencyResult {
                reachable: false,
                target_url: sanitize_url_for_display(&clean_target),
                proxy_summary: proxy_summary.clone(),
                latency_ms,
                status_code: None,
                message: format!("Proxy connectivity probe failed via {proxy_summary}: {safe_err}"),
            })
        }
    }
}

pub(crate) fn exec_network_list_site_certs(
    state: &AppState,
) -> MyEnvResult<Vec<SiteCertInventoryItem>> {
    let certs_dir = state.resolved_paths.data_dir.join("certs");
    list_site_certs(&certs_dir)
}

pub(crate) async fn exec_network_reissue_site_certs(
    state: &AppState,
    domains: Option<Vec<String>>,
) -> MyEnvResult<RenewAllCertsResult> {
    let certs_dir = state.resolved_paths.data_dir.join("certs");

    let target_domains: Vec<String> = match domains {
        Some(list) if !list.is_empty() => {
            let mut set = BTreeSet::new();
            for d in list {
                let clean = d.trim().to_ascii_lowercase();
                if !clean.is_empty() {
                    set.insert(clean);
                }
            }
            set.into_iter().collect()
        }
        _ => {
            let mut set = BTreeSet::new();
            // Collect domains from SQLite sites table, dropping DB lock immediately.
            {
                let db = state
                    .db
                    .lock()
                    .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
                if let Ok(sites) = SiteOrchestrator::list_sites(&db, None) {
                    for s in sites {
                        set.insert(s.domain.to_ascii_lowercase());
                    }
                }
            }
            // Merge with already-issued site certificates on disk.
            if let Ok(existing) = list_site_certs(&certs_dir) {
                for item in existing {
                    set.insert(item.domain.to_ascii_lowercase());
                }
            }
            set.into_iter().collect()
        }
    };

    let mut renewed_count = 0usize;
    let mut failed_domains = Vec::new();
    for domain in &target_domains {
        match state
            .ssl_manager
            .issue_site_cert_async(certs_dir.clone(), domain.clone(), Vec::new())
            .await
        {
            Ok(_) => renewed_count += 1,
            Err(_) => failed_domains.push(domain.clone()),
        }
    }

    let certs_dir_list = certs_dir.clone();
    let certs = tokio::task::spawn_blocking(move || list_site_certs(&certs_dir_list))
        .await
        .map_err(|e| {
            MyEnvError::internal(format!("Site cert inventory task join failure: {e}"))
        })??;

    let message = if target_domains.is_empty() {
        "No site domains found to renew.".to_string()
    } else if failed_domains.is_empty() {
        format!("Renewed {renewed_count} local SAN site certificate(s) cleanly.")
    } else {
        format!(
            "Renewed {renewed_count} site certificate(s); {} domain(s) failed.",
            failed_domains.len()
        )
    };

    Ok(RenewAllCertsResult {
        renewed_count,
        failed_domains,
        certs,
        message,
    })
}

pub(crate) fn exec_network_export_root_ca(
    state: &AppState,
    destination_dir: Option<String>,
) -> MyEnvResult<RootCaExportResult> {
    let certs_dir = state.resolved_paths.data_dir.join("certs");
    // Ensure Root CA exists first so export works cleanly out-of-the-box.
    let _ = state.ssl_manager.ensure_root_ca(&certs_dir)?;

    let dest_dir = match destination_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(custom) => PathBuf::from(custom),
        None => state.resolved_paths.data_dir.join("exports"),
    };
    validate_local_path_no_reparse(&dest_dir)?;
    export_root_ca_cert(&certs_dir, &dest_dir)
}

pub(crate) async fn exec_network_retrust_all_runtimes(
    state: &AppState,
) -> MyEnvResult<RetrustRuntimesResult> {
    let data_dir = state.resolved_paths.data_dir.clone();
    let ssl_manager = state.ssl_manager.clone();

    tokio::task::spawn_blocking(move || {
        let paths = MyEnvPaths::new(data_dir.clone(), data_dir.join("Sites"));
        let certs_dir = data_dir.join("certs");
        let root_info = ssl_manager.ensure_root_ca(&certs_dir)?;
        let bundle_path = paths.certs_ca_dir().join(COMBINED_CA_BUNDLE_FILENAME);
        let combined =
            ssl_manager.build_combined_ca_bundle(&[], &root_info.cert_path, &bundle_path)?;

        let mut updated_runtimes: Vec<String> = Vec::new();
        let mut php_patched_count = 0usize;

        // Losslessly update all installed managed PHP php.ini files via CST span-patcher.
        let php_services_root = paths.services_dir().join("php");
        if php_services_root.is_dir() && validate_local_path_no_reparse(&php_services_root).is_ok()
        {
            if let Ok(entries) = fs::read_dir(&php_services_root) {
                let quoted_bundle = to_forward_slash_quoted(&combined);
                for entry in entries.flatten() {
                    let ver_dir = entry.path();
                    let Ok(meta) = fs::symlink_metadata(&ver_dir) else {
                        continue;
                    };
                    if !meta.is_dir() || is_metadata_reparse_or_symlink(&meta) {
                        continue;
                    }
                    let php_ini = ver_dir.join("php.ini");
                    let Ok(ini_meta) = fs::symlink_metadata(&php_ini) else {
                        continue;
                    };
                    if !ini_meta.is_file() || is_metadata_reparse_or_symlink(&ini_meta) {
                        continue;
                    }
                    if let Ok(raw) = fs::read_to_string(&php_ini) {
                        let mut patches = std::collections::BTreeMap::new();
                        patches.insert("curl.cainfo".to_string(), quoted_bundle.clone());
                        patches.insert("openssl.cafile".to_string(), quoted_bundle.clone());
                        if let Ok(outcome) =
                            patch_ini_directives_with_section(&raw, &patches, Some("PHP"))
                        {
                            if save_config_with_backup(&php_ini, &outcome.content, ConfigFormat::Ini)
                                .is_ok()
                            {
                                php_patched_count += 1;
                            }
                        }
                    }
                }
            }
        }
        if php_patched_count > 0 {
            updated_runtimes.push("php_openssl_cafile".to_string());
        }

        let matrix = inspect_ca_trust_matrix(&root_info.cert_path, &data_dir);
        let mut pending_elevation_runtimes: Vec<String> = Vec::new();
        for row in &matrix.runtimes {
            if matches!(
                row.runtime,
                CaRuntimeId::WindowsRoot | CaRuntimeId::FirefoxEnterpriseRoots
            ) && !matches!(row.state, CaTrustState::Trusted | CaTrustState::NotInstalled)
            {
                let key = match row.runtime {
                    CaRuntimeId::WindowsRoot => "windows_root",
                    CaRuntimeId::FirefoxEnterpriseRoots => "firefox_enterprise_roots",
                    _ => continue,
                };
                pending_elevation_runtimes.push(key.to_string());
            }
        }

        let combined_bundle_path = combined.to_string_lossy().into_owned();
        let message = if pending_elevation_runtimes.is_empty() {
            format!(
                "Rebuilt combined CA bundle at '{combined_bundle_path}' and verified local runtime trust."
            )
        } else {
            format!(
                "Rebuilt combined CA bundle at '{combined_bundle_path}' ({} managed PHP config(s) synced); {} runtime(s) require elevated Windows trust installation.",
                php_patched_count,
                pending_elevation_runtimes.len()
            )
        };

        Ok(RetrustRuntimesResult {
            updated_runtimes,
            pending_elevation_runtimes,
            combined_bundle_path,
            matrix,
            message,
        })
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Retrust runtimes task join failure: {e}")))?
}

// ============================================================================
// Tauri v2 IPC Command Wrappers (Exact 33 Commands per phase4_ipc_contract.md)
// ============================================================================

#[tauri::command]
pub fn services_list_bundled_tools(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<BundledToolStatus>> {
    exec_services_list_bundled_tools(&state)
}

#[tauri::command]
pub fn services_list_custom_modules(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<CustomModuleRecord>> {
    exec_services_list_custom_modules(&state)
}

#[tauri::command]
pub fn services_upsert_custom_module(
    state: State<'_, AppState>,
    request: UpsertCustomModuleRequest,
) -> MyEnvResult<CustomModuleRecord> {
    exec_services_upsert_custom_module(&state, request)
}

#[tauri::command]
pub fn services_delete_custom_module(
    state: State<'_, AppState>,
    module_id: String,
) -> MyEnvResult<bool> {
    exec_services_delete_custom_module(&state, module_id)
}

#[tauri::command]
pub async fn services_control_custom_module(
    state: State<'_, AppState>,
    module_id: String,
    action: String,
) -> MyEnvResult<CustomModuleControlResult> {
    exec_services_control_custom_module(&state, module_id, action).await
}

#[tauri::command]
pub fn services_embedded_http_status(
    state: State<'_, AppState>,
) -> MyEnvResult<EmbeddedHttpStatus> {
    exec_services_embedded_http_status(&state)
}

#[tauri::command]
pub async fn services_embedded_http_control(
    state: State<'_, AppState>,
    action: String,
    root_dir: Option<String>,
    port: Option<u16>,
    directory_listing: Option<bool>,
) -> MyEnvResult<EmbeddedHttpStatus> {
    exec_services_embedded_http_control(&state, action, root_dir, port, directory_listing).await
}

#[tauri::command]
pub fn services_embedded_ftp_status(state: State<'_, AppState>) -> MyEnvResult<EmbeddedFtpStatus> {
    exec_services_embedded_ftp_status(&state)
}

#[tauri::command]
pub async fn services_embedded_ftp_control(
    state: State<'_, AppState>,
    action: String,
    root_dir: Option<String>,
    port: Option<u16>,
    read_only: Option<bool>,
) -> MyEnvResult<EmbeddedFtpStatus> {
    exec_services_embedded_ftp_control(&state, action, root_dir, port, read_only).await
}

#[tauri::command]
pub fn network_list_tunnels(state: State<'_, AppState>) -> MyEnvResult<Vec<TunnelSessionRecord>> {
    exec_network_list_tunnels(&state)
}

#[tauri::command]
pub fn network_check_site_exposure(
    state: State<'_, AppState>,
    site_id: Option<String>,
    local_url: String,
) -> MyEnvResult<TunnelExposureCheck> {
    exec_network_check_site_exposure(&state, site_id, local_url)
}

#[tauri::command]
pub async fn network_start_cloudflare_tunnel(
    state: State<'_, AppState>,
    request: StartTunnelRequest,
) -> MyEnvResult<TunnelSessionRecord> {
    exec_network_start_cloudflare_tunnel(&state, request).await
}

#[tauri::command]
pub async fn network_stop_tunnel(
    state: State<'_, AppState>,
    session_id: String,
) -> MyEnvResult<TunnelSessionRecord> {
    exec_network_stop_tunnel(&state, session_id).await
}

#[tauri::command]
pub async fn network_stop_all_tunnels(state: State<'_, AppState>) -> MyEnvResult<usize> {
    exec_network_stop_all_tunnels(&state).await
}

#[tauri::command]
pub fn network_generate_qr_svg(content: String) -> MyEnvResult<QrSvgResult> {
    exec_network_generate_qr_svg(content)
}

#[tauri::command]
pub async fn network_tunnel_stream_subscribe(
    state: State<'_, AppState>,
    session_id: String,
    on_event: Channel<TunnelLogEvent>,
) -> MyEnvResult<()> {
    let (backlog, mut rx) = state.tunnel_manager.subscribe_session(&session_id)?;
    for event in backlog {
        if on_event.send(event).is_err() {
            return Ok(());
        }
    }

    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    let is_terminal = matches!(
                        event.state,
                        Some(TunnelState::Stopped | TunnelState::Expired)
                    );
                    if on_event.send(event).is_err() || is_terminal {
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    Ok(())
}

#[tauri::command]
pub fn network_save_tunnel_token(
    state: State<'_, AppState>,
    profile_name: String,
    token: String,
) -> MyEnvResult<SavedTunnelTokenInfo> {
    exec_network_save_tunnel_token(&state, profile_name, token)
}

#[tauri::command]
pub async fn network_save_hosts_entries(request: SaveHostsRequest) -> MyEnvResult<HostsSaveResult> {
    exec_network_save_hosts_entries(request).await
}

#[tauri::command]
pub fn network_list_hosts_profiles(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<HostsProfileRecord>> {
    exec_network_list_hosts_profiles(&state)
}

#[tauri::command]
pub fn network_save_hosts_profile(
    state: State<'_, AppState>,
    request: SaveHostsProfileRequest,
) -> MyEnvResult<HostsProfileRecord> {
    exec_network_save_hosts_profile(&state, request)
}

#[tauri::command]
pub async fn network_apply_hosts_profile(
    state: State<'_, AppState>,
    profile_id: String,
) -> MyEnvResult<HostsSaveResult> {
    exec_network_apply_hosts_profile(&state, profile_id).await
}

#[tauri::command]
pub fn network_delete_hosts_profile(
    state: State<'_, AppState>,
    profile_id: String,
) -> MyEnvResult<bool> {
    exec_network_delete_hosts_profile(&state, profile_id)
}

#[tauri::command]
pub async fn network_flush_dns() -> MyEnvResult<FlushDnsResult> {
    exec_network_flush_dns().await
}

#[tauri::command]
pub fn network_dns_status(state: State<'_, AppState>) -> MyEnvResult<EmbeddedDnsStatus> {
    exec_network_dns_status(&state)
}

#[tauri::command]
pub async fn network_toggle_local_dns(
    state: State<'_, AppState>,
    enabled: bool,
    tld: Option<String>,
    port: Option<u16>,
) -> MyEnvResult<EmbeddedDnsStatus> {
    exec_network_toggle_local_dns(&state, enabled, tld, port).await
}

#[tauri::command]
pub async fn network_restore_nic_dns(state: State<'_, AppState>) -> MyEnvResult<EmbeddedDnsStatus> {
    exec_network_restore_nic_dns(&state).await
}

#[tauri::command]
pub fn network_get_proxy_config(state: State<'_, AppState>) -> MyEnvResult<ProxyConfigView> {
    exec_network_get_proxy_config(&state)
}

#[tauri::command]
pub fn network_save_proxy_config(
    state: State<'_, AppState>,
    request: SaveProxyConfigRequest,
) -> MyEnvResult<ProxyConfigView> {
    exec_network_save_proxy_config(&state, request)
}

#[tauri::command]
pub async fn network_test_proxy_latency(
    state: State<'_, AppState>,
    target_url: Option<String>,
) -> MyEnvResult<ProxyLatencyResult> {
    exec_network_test_proxy_latency(&state, target_url).await
}

#[tauri::command]
pub fn network_list_site_certs(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<SiteCertInventoryItem>> {
    exec_network_list_site_certs(&state)
}

#[tauri::command]
pub async fn network_reissue_site_certs(
    state: State<'_, AppState>,
    domains: Option<Vec<String>>,
) -> MyEnvResult<RenewAllCertsResult> {
    exec_network_reissue_site_certs(&state, domains).await
}

#[tauri::command]
pub fn network_export_root_ca(
    state: State<'_, AppState>,
    destination_dir: Option<String>,
) -> MyEnvResult<RootCaExportResult> {
    exec_network_export_root_ca(&state, destination_dir)
}

#[tauri::command]
pub async fn network_retrust_all_runtimes(
    state: State<'_, AppState>,
) -> MyEnvResult<RetrustRuntimesResult> {
    exec_network_retrust_all_runtimes(&state).await
}
