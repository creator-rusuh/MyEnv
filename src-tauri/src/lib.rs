pub mod commands;
pub mod pty_manager;
pub mod tray;

use crate::pty_manager::PtyManager;
use myenv_core::db::sqlite_runner::run_migrations;
use myenv_core::dispatch::has_portable_flag;
use myenv_core::error::MyEnvResult;
use myenv_core::paths::{resolve_current_data_dir, MyEnvPaths, ResolvedDataDir};
use myenv_core::ssl::SslManager;
use myenv_services::embedded_dns::{
    nic_dns_snapshot_path, restore_nic_dns_snapshot, EmbeddedDnsServer,
};
use myenv_services::embedded_ftp::EmbeddedFtpServer;
use myenv_services::embedded_http::EmbeddedHttpServer;
use myenv_services::port_registry::GlobalPortRegistry;
use myenv_services::service_manager::ServiceManager;
use myenv_services::startup_groups::StartupGroupManager;
use myenv_services::supervisor::ProcessSupervisor;
use myenv_services::tunnel_manager::TunnelManager;
use rusqlite::Connection;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Manager, WindowEvent};

/// Shared Phase 1–4 application state registered in Tauri v2 managed state.
pub struct AppState {
    pub resolved_paths: ResolvedDataDir,
    pub db: Arc<Mutex<Connection>>,
    pub port_registry: Arc<Mutex<GlobalPortRegistry>>,
    pub process_supervisor: Arc<Mutex<ProcessSupervisor>>,
    pub service_manager: ServiceManager,
    pub pty_manager: PtyManager,
    pub ssl_manager: SslManager,
    pub embedded_http: EmbeddedHttpServer,
    pub embedded_ftp: EmbeddedFtpServer,
    pub embedded_dns: EmbeddedDnsServer,
    pub tunnel_manager: TunnelManager,
    pub quitting: AtomicBool,
}

impl AppState {
    pub fn new(resolved_paths: ResolvedDataDir) -> MyEnvResult<Self> {
        let paths = MyEnvPaths::from_resolved(&resolved_paths);
        let db = run_migrations(&paths.db_file())?;
        StartupGroupManager::ensure_default_group(&db)?;

        // NIC DNS crash-recovery guard: if a previous unclean shutdown left a stale
        // `nic-dns-snapshot.json` armed while embedded DNS is not running, restore/clear it cleanly.
        if nic_dns_snapshot_path(&resolved_paths.data_dir).is_file() {
            let _ = restore_nic_dns_snapshot(&resolved_paths.data_dir);
        }

        let supervisor = ProcessSupervisor::new()?;
        let service_manager = ServiceManager::for_data_dir(&resolved_paths.data_dir)?;
        let pty_manager = PtyManager::new(
            resolved_paths.projects_dir.clone(),
            resolved_paths.data_dir.clone(),
        );
        let embedded_http = EmbeddedHttpServer::new(resolved_paths.projects_dir.clone());
        let embedded_ftp = EmbeddedFtpServer::new(resolved_paths.projects_dir.clone());
        let embedded_dns = EmbeddedDnsServer::new(resolved_paths.data_dir.clone());
        let tunnel_manager = TunnelManager::new();
        Ok(Self {
            resolved_paths,
            db: Arc::new(Mutex::new(db)),
            port_registry: Arc::new(Mutex::new(GlobalPortRegistry::with_v1_defaults())),
            process_supervisor: Arc::new(Mutex::new(supervisor)),
            service_manager,
            pty_manager,
            ssl_manager: SslManager::new(),
            embedded_http,
            embedded_ftp,
            embedded_dns,
            tunnel_manager,
            quitting: AtomicBool::new(false),
        })
    }

    /// Cleanly terminates all active tunnels, embedded HTTP/FTP/DNS servers (restoring NIC DNS
    /// snapshot), ConPTY sessions, and supervised service/site child processes, then flushes SQLite
    /// WAL so zero orphan processes or uncommitted WAL frames survive exit (`ARCHITECTURE.md §8.3`).
    pub fn shutdown_all(&self) {
        self.quitting.store(true, Ordering::SeqCst);
        self.tunnel_manager.force_kill_all_sync();
        self.embedded_http.signal_stop_sync();
        self.embedded_ftp.signal_stop_sync();
        self.embedded_dns.signal_stop_sync();
        let _ = self.embedded_dns.restore_nic_dns();
        self.pty_manager.kill_all();
        if let Ok(mut supervisor) = self.process_supervisor.lock() {
            supervisor.stop_all();
        }
        if let Ok(conn) = self.db.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let portable_flag = has_portable_flag(std::env::args());
    let resolved_paths = resolve_current_data_dir(portable_flag)
        .expect("Failed to resolve MyEnv DataDir (ensure it is not inside a cloud-sync folder)");

    let app_state = AppState::new(resolved_paths)
        .expect("Failed to initialize MyEnv ProcessSupervisor and application state");

    let app = tauri::Builder::default()
        .manage(app_state)
        .setup(|app| {
            tray::init_system_tray(app.handle())?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == tray::MAIN_WINDOW_LABEL {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    tray::handle_main_window_close_requested(window.app_handle(), api);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // Phase 0 & Phase 1 commands (14)
            commands::settings_get,
            commands::settings_update,
            commands::paths_resolve,
            commands::dashboard_get_port_registry,
            commands::db_verify_schema,
            commands::dashboard_inspect_live_ports,
            commands::helper_get_status,
            commands::network_list_hosts,
            commands::network_get_ca_trust_matrix,
            commands::network_ensure_root_ca,
            commands::network_issue_site_cert,
            commands::network_list_nic_dns,
            commands::supervisor_list_processes,
            commands::downloads_verify_file_sha256,
            // Phase 2 commands (16)
            commands::phase2::services_list_catalog,
            commands::phase2::services_list_installed,
            commands::phase2::services_start,
            commands::phase2::services_stop,
            commands::phase2::services_restart,
            commands::phase2::services_diagnose_conflicts,
            commands::phase2::services_read_config,
            commands::phase2::services_patch_visual_config,
            commands::phase2::services_validate_and_save_config,
            commands::phase2::services_revert_last_valid_config,
            commands::phase2::services_list_php_extensions,
            commands::phase2::services_toggle_php_extension,
            commands::phase2::pty_spawn,
            commands::phase2::pty_write,
            commands::phase2::pty_resize,
            commands::phase2::pty_kill,
            // Phase 3 commands — Domain A: Sites, VHost, Park, myenv.json, .env, Workers & Git (19)
            commands::phase3::sites_list,
            commands::phase3::sites_create,
            commands::phase3::sites_update,
            commands::phase3::sites_delete,
            commands::phase3::sites_park_dir,
            commands::phase3::sites_unpark_dir,
            commands::phase3::sites_sync_myenv_json,
            commands::phase3::sites_read_env_masked,
            commands::phase3::sites_save_env_entries,
            commands::phase3::sites_list_processes,
            commands::phase3::sites_upsert_process,
            commands::phase3::sites_control_process,
            commands::phase3::sites_get_vhost,
            commands::phase3::sites_save_vhost_template,
            commands::phase3::git_status,
            commands::phase3::git_stage_toggle,
            commands::phase3::git_commit,
            commands::phase3::git_switch_branch,
            commands::phase3::git_pull_push,
            // Phase 3 commands — Domain B: Startup Groups & Hybrid System Tray (11)
            commands::phase3::startup_groups_list,
            commands::phase3::startup_groups_save,
            commands::phase3::startup_groups_delete,
            commands::phase3::startup_groups_validate_conflicts,
            commands::phase3::startup_groups_start,
            commands::phase3::startup_groups_stop,
            commands::phase3::startup_groups_set_default,
            commands::phase3::tray_get_state,
            commands::phase3::tray_set_style,
            commands::phase3::tray_show_main_window,
            commands::phase3::tray_quit_app,
            // Phase 3 commands — Domain C: Environment (.myenv & Windows PATH) (9)
            commands::phase3::environment_list_allowlist,
            commands::phase3::environment_trust_project_dir,
            commands::phase3::environment_remove_allowlist_dir,
            commands::phase3::environment_inspect_shell_hooks,
            commands::phase3::environment_install_shell_hook,
            commands::phase3::environment_uninstall_shell_hook,
            commands::phase3::environment_list_path_entries,
            commands::phase3::environment_save_user_path,
            commands::phase3::environment_get_toolchains,
            // Phase 3 commands — Domain D: 6 Portable Native Databases (9)
            commands::phase3::databases_list_engines,
            commands::phase3::databases_list,
            commands::phase3::databases_create,
            commands::phase3::databases_drop_typed_confirm,
            commands::phase3::databases_list_snapshots,
            commands::phase3::databases_create_snapshot,
            commands::phase3::databases_restore_snapshot_safe,
            commands::phase3::databases_toggle_mongo_rs0,
            commands::phase3::databases_open_admin_ui,
            // Phase 3 commands — Domain E: Live Dashboard Topology & Global Controls (5)
            commands::phase3::dashboard_get_topology,
            commands::phase3::dashboard_switch_global_php,
            commands::phase3::dashboard_reapply_all,
            commands::phase3::dashboard_reload_all,
            commands::phase3::dashboard_stop_all,
            // Phase 4 commands — Domain A: Bundled Tools, Custom Modules & Embedded HTTP/FTP (9)
            commands::phase4::services_list_bundled_tools,
            commands::phase4::services_list_custom_modules,
            commands::phase4::services_upsert_custom_module,
            commands::phase4::services_delete_custom_module,
            commands::phase4::services_control_custom_module,
            commands::phase4::services_embedded_http_status,
            commands::phase4::services_embedded_http_control,
            commands::phase4::services_embedded_ftp_status,
            commands::phase4::services_embedded_ftp_control,
            // Phase 4 commands — Domain B: Cloudflared Tunnels & Print-Safe QR (8)
            commands::phase4::network_list_tunnels,
            commands::phase4::network_check_site_exposure,
            commands::phase4::network_start_cloudflare_tunnel,
            commands::phase4::network_stop_tunnel,
            commands::phase4::network_stop_all_tunnels,
            commands::phase4::network_generate_qr_svg,
            commands::phase4::network_tunnel_stream_subscribe,
            commands::phase4::network_save_tunnel_token,
            // Phase 4 commands — Domain C: Visual Hosts & Local Wildcard DNS :53 (9)
            commands::phase4::network_save_hosts_entries,
            commands::phase4::network_list_hosts_profiles,
            commands::phase4::network_save_hosts_profile,
            commands::phase4::network_apply_hosts_profile,
            commands::phase4::network_delete_hosts_profile,
            commands::phase4::network_flush_dns,
            commands::phase4::network_dns_status,
            commands::phase4::network_toggle_local_dns,
            commands::phase4::network_restore_nic_dns,
            // Phase 4 commands — Domain D: DPAPI Proxy & Multi-Runtime Local CA (7)
            commands::phase4::network_get_proxy_config,
            commands::phase4::network_save_proxy_config,
            commands::phase4::network_test_proxy_latency,
            commands::phase4::network_list_site_certs,
            commands::phase4::network_reissue_site_certs,
            commands::phase4::network_export_root_ca,
            commands::phase4::network_retrust_all_runtimes,
        ])
        .build(tauri::generate_context!())
        .expect("error while building MyEnv Tauri application");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            app_handle.state::<AppState>().shutdown_all();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::error::ErrorCode;
    use myenv_core::new_uuid_v4;
    use myenv_core::paths::DataDirSource;
    use std::fs;
    use std::path::PathBuf;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_app_state(prefix: &str) -> (TempDirGuard, AppState) {
        let root = std::env::temp_dir().join(format!("{prefix}-{}", new_uuid_v4()));
        let data_dir = root.join("DataDir");
        let projects_dir = root.join("Sites");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&projects_dir).unwrap();

        let resolved = ResolvedDataDir {
            data_dir,
            projects_dir,
            is_portable: true,
            source: DataDirSource::PortableFlag,
        };
        let state = AppState::new(resolved).expect("AppState::new must succeed");
        (TempDirGuard(root), state)
    }

    #[test]
    fn db_verify_schema_command_validates_v15_ddl() {
        let report = commands::db_verify_schema().unwrap();
        assert!(report.wal_pragma_present);
        assert!(report.foreign_keys_pragma_present);
        assert_eq!(report.verified_virtual_tables, vec!["ai_memories_fts"]);
    }

    #[test]
    fn default_port_registry_initializes_without_collisions() {
        let registry = GlobalPortRegistry::with_v1_defaults();
        let allocations = registry.list_allocations();
        assert!(!allocations.is_empty());
        assert!(allocations
            .iter()
            .any(|a| a.owner_id == "mysql" && a.port == 3306));
        assert!(allocations
            .iter()
            .any(|a| a.owner_id == "mariadb" && a.port == 3307));
    }

    #[tokio::test]
    async fn phase1_readonly_ipc_commands_execute_cleanly() {
        // 1. Live TCP port inspection
        let live_ports = commands::dashboard_inspect_live_ports().await.unwrap();
        // Smoke-check JSON serialization uses camelCase
        let serialized = serde_json::to_value(&live_ports).unwrap();
        assert!(serialized.is_array());

        // 2. Helper daemon non-blocking status probe
        let helper = commands::helper_get_status().await.unwrap();
        assert!(!helper.mode_summary.is_empty());

        // 3. Read-only hosts file inspection
        let hosts = commands::network_list_hosts().await.unwrap();
        assert!(hosts.raw_line_count > 0);

        // 4. Read-only NIC DNS inspection
        let nics = commands::network_list_nic_dns().await.unwrap();
        for nic in &nics {
            assert!(!nic.interface_alias.is_empty());
        }
    }

    #[tokio::test]
    async fn phase1_stateful_pki_supervisor_and_sha256_commands_work_in_temp_dir() {
        let (root_guard, state) = temp_app_state("myenv-tauri-ipc");

        // 1. CA Trust Matrix before Root CA generation
        let matrix_before = commands::exec_network_get_ca_trust_matrix(&state)
            .await
            .unwrap();
        assert!(!matrix_before.root_ca_exists);
        assert_eq!(matrix_before.runtimes.len(), 6);

        // 2. Ensure Root CA + issue site leaf cert inside isolated temp DataDir
        let root_ca = commands::exec_network_ensure_root_ca(&state).await.unwrap();
        assert!(root_ca.cert_path.is_file());
        assert!(root_ca.key_path.is_file());

        let matrix_after = commands::exec_network_get_ca_trust_matrix(&state)
            .await
            .unwrap();
        assert!(matrix_after.root_ca_exists);
        assert_eq!(
            matrix_after.root_ca_sha256.as_deref(),
            Some(root_ca.sha256_thumbprint.as_str())
        );

        let site_cert = commands::exec_network_issue_site_cert(
            &state,
            "shop.test".to_string(),
            Some(vec!["api.shop.test".to_string()]),
        )
        .await
        .unwrap();
        assert_eq!(site_cert.domain, "shop.test");
        assert!(site_cert.cert_path.is_file());
        assert!(site_cert.sans.contains(&"shop.test".to_string()));
        assert!(site_cert.sans.contains(&"*.shop.test".to_string()));
        assert!(site_cert.sans.contains(&"api.shop.test".to_string()));

        // 3. Supervisor list starts empty cleanly
        let procs = commands::exec_supervisor_list_processes(&state).unwrap();
        assert!(procs.is_empty());

        // 4. SHA-256 verification IPC command succeeds inside <DataDir>\downloads and rejects mismatch
        let downloads_dir = state.resolved_paths.data_dir.join("downloads");
        fs::create_dir_all(&downloads_dir).unwrap();
        let sample_file = downloads_dir.join("sample.bin");
        fs::write(&sample_file, b"hello myenv phase 1").unwrap();
        let expected_sha256 =
            "b0685d7901f27a820a69bf6a2bb5437c694df42a8e439c113d76d9e0b16e3c96".to_string();

        // Compute real digest first via mismatch error details or directly check valid hash
        let wrong_err = commands::exec_downloads_verify_file_sha256(
            &state,
            sample_file.to_string_lossy().into_owned(),
            expected_sha256,
        )
        .await
        .unwrap_err();
        assert_eq!(wrong_err.code, ErrorCode::ErrChecksumMismatch);

        let actual_sha = wrong_err
            .details
            .as_ref()
            .and_then(|d| d.get("actualSha256"))
            .and_then(|v| v.as_str())
            .unwrap()
            .to_string();
        let ok_report = commands::exec_downloads_verify_file_sha256(
            &state,
            sample_file.to_string_lossy().into_owned(),
            actual_sha.clone(),
        )
        .await
        .unwrap();
        assert!(ok_report.verified);
        assert_eq!(ok_report.actual_sha256, actual_sha);
        assert_eq!(ok_report.bytes_read, b"hello myenv phase 1".len() as u64);

        // Keep temp root alive for full test duration
        let _ = &root_guard.0;
    }

    #[tokio::test]
    async fn downloads_verify_file_sha256_confines_paths_to_managed_allowlist_and_validates_hex() {
        let (_root_guard, state) = temp_app_state("myenv-tauri-sha-acl");
        let valid_dummy_sha = "a".repeat(64);

        // 1. Files inside all 3 managed subdirectories (<DataDir>\downloads, models\gguf, services)
        //    are permitted and verify cleanly.
        let allowed_subdirs = [
            state.resolved_paths.data_dir.join("downloads"),
            state.resolved_paths.data_dir.join("models").join("gguf"),
            state.resolved_paths.data_dir.join("services"),
        ];
        for (idx, dir) in allowed_subdirs.iter().enumerate() {
            fs::create_dir_all(dir).unwrap();
            let file_path = dir.join(format!("artifact-{idx}.bin"));
            fs::write(&file_path, format!("payload-{idx}")).unwrap();

            let mismatch = commands::exec_downloads_verify_file_sha256(
                &state,
                file_path.to_string_lossy().into_owned(),
                valid_dummy_sha.clone(),
            )
            .await
            .unwrap_err();
            assert_eq!(mismatch.code, ErrorCode::ErrChecksumMismatch);
            let actual_sha = mismatch
                .details
                .as_ref()
                .and_then(|d| d.get("actualSha256"))
                .and_then(|v| v.as_str())
                .unwrap()
                .to_string();

            let ok = commands::exec_downloads_verify_file_sha256(
                &state,
                file_path.to_string_lossy().into_owned(),
                actual_sha.clone(),
            )
            .await
            .unwrap();
            assert!(ok.verified);
            assert_eq!(ok.actual_sha256, actual_sha);
        }

        // 2. Malformed expected_sha256 rejected BEFORE touching disk (even on non-existent file).
        let nonexistent_inside = state
            .resolved_paths
            .data_dir
            .join("downloads")
            .join("not-created.zip");
        for bad_sha in ["", "abc123", &"g".repeat(64), &"a".repeat(63)] {
            let err = commands::exec_downloads_verify_file_sha256(
                &state,
                nonexistent_inside.to_string_lossy().into_owned(),
                bad_sha.to_string(),
            )
            .await
            .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrChecksumMismatch,
                "Expected ErrChecksumMismatch for malformed sha '{bad_sha}', got {err:?}"
            );
        }

        // 3. Arbitrary / traversal / UNC / device / prefix-spoof / ADS paths MUST ALL be rejected
        //    with ErrPathOutsideAllowlist BEFORE touching disk.
        let data_dir_str = state.resolved_paths.data_dir.to_string_lossy();
        let blocked_paths = [
            r"C:\Windows\System32\drivers\etc\hosts".to_string(),
            r"\\attacker.invalid\share\x".to_string(),
            r"\\.\CON".to_string(),
            format!(r"{data_dir_str}\downloads\..\evil.txt"),
            format!(r"{data_dir_str}\downloads_evil\payload.zip"),
            format!(r"{data_dir_str}\settings.json"),
            format!(r"{data_dir_str}\downloads"),
            format!(r"{data_dir_str}\downloads\sample.bin:hidden"),
            format!(r"{data_dir_str}\downloads\CON.txt"),
            r"relative\downloads\sample.bin".to_string(),
        ];

        for blocked in &blocked_paths {
            let err = commands::exec_downloads_verify_file_sha256(
                &state,
                blocked.clone(),
                valid_dummy_sha.clone(),
            )
            .await
            .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for blocked path '{blocked}', got {err:?}"
            );
        }
    }

    #[tokio::test]
    async fn phase2_catalog_installed_lifecycle_and_conflict_ipc_dtos_match_typescript_contract() {
        let (_root_guard, state) = temp_app_state("myenv-p2-catalog");

        // Prepare a mock installed Nginx binary directory and PHP directory to verify discovery
        let nginx_dir = state
            .resolved_paths
            .data_dir
            .join("services")
            .join("nginx")
            .join("1.27.4");
        fs::create_dir_all(&nginx_dir).unwrap();
        fs::write(nginx_dir.join("nginx.exe"), b"stub").unwrap();

        // 1. services_list_catalog -> exact 33 modules, 12 phase2Core, exact JSON field names
        let catalog = commands::phase2::exec_services_list_catalog(&state).unwrap();
        assert_eq!(catalog.len(), 33);
        assert_eq!(catalog.iter().filter(|c| c.phase2_core).count(), 12);

        let catalog_json = serde_json::to_value(&catalog).unwrap();
        let arr = catalog_json.as_array().unwrap();
        assert_eq!(arr.len(), 33);

        let nginx_json = arr.iter().find(|v| v["id"] == "nginx").unwrap();
        let nginx_obj = nginx_json.as_object().unwrap();
        for required_key in [
            "id",
            "name",
            "category",
            "phase2Core",
            "exclusiveSingleInstance",
            "platformSupport",
            "defaultPorts",
            "installedVersions",
            "activeVersion",
            "runtimeState",
            "runningPid",
            "windowsNotes",
            "dataDirProtected",
        ] {
            assert!(
                nginx_obj.contains_key(required_key),
                "Missing required ServiceCatalogItem key '{required_key}' in {nginx_json}"
            );
        }
        assert_eq!(nginx_json["phase2Core"], true);
        assert_eq!(nginx_json["runtimeState"], "stopped");
        assert!(nginx_json["runningPid"].is_null());
        assert_eq!(nginx_json["dataDirProtected"], false);
        assert_eq!(nginx_json["platformSupport"]["status"], "supported");
        assert_eq!(nginx_json["installedVersions"].as_array().unwrap().len(), 1);

        let frankenphp_json = arr.iter().find(|v| v["id"] == "frankenphp").unwrap();
        assert_eq!(frankenphp_json["runtimeState"], "unsupported");
        assert_eq!(
            frankenphp_json["platformSupport"]["status"],
            "unsupported_native"
        );

        let redis_json = arr.iter().find(|v| v["id"] == "redis").unwrap();
        assert_eq!(
            redis_json["platformSupport"]["status"],
            "community_windows_build"
        );

        // 2. services_list_installed -> filtered and unfiltered
        let installed_nginx =
            commands::phase2::exec_services_list_installed(&state, Some("nginx".to_string()))
                .unwrap();
        assert_eq!(installed_nginx.len(), 1);
        let inst_json = serde_json::to_value(&installed_nginx[0]).unwrap();
        assert_eq!(inst_json["serviceId"], "nginx");
        assert_eq!(inst_json["version"], "1.27.4");
        assert!(inst_json["installPath"].is_string());
        assert!(inst_json["binPath"].is_string());

        // 3. services_stop -> exact ServiceLifecycleResult JSON shape
        let stop_res = commands::phase2::exec_services_stop(
            &state,
            "nginx".to_string(),
            Some("1.27.4".to_string()),
        )
        .unwrap();
        let stop_json = serde_json::to_value(&stop_res).unwrap();
        let stop_obj = stop_json.as_object().unwrap();
        for required_key in [
            "serviceId",
            "version",
            "runtimeState",
            "pid",
            "boundPorts",
            "phpFastcgiPort",
            "phpXdebugPort",
            "rolledBackToBackup",
            "message",
        ] {
            assert!(
                stop_obj.contains_key(required_key),
                "Missing required ServiceLifecycleResult key '{required_key}' in {stop_json}"
            );
        }
        assert_eq!(stop_json["runtimeState"], "stopped");
        assert!(stop_json["pid"].is_null());
        assert_eq!(stop_json["rolledBackToBackup"], false);

        // 4. services_start on unsupported_native FrankenPHP returns structured ErrProcessStartFailed
        let franken_err = commands::phase2::exec_services_start(
            &state,
            "frankenphp".to_string(),
            "1.4.0".to_string(),
            None,
        )
        .unwrap_err();
        assert_eq!(franken_err.code, ErrorCode::ErrProcessStartFailed);

        // 5. services_diagnose_conflicts runs cleanly against real Windows TCP sockets
        let conflicts = commands::phase2::exec_services_diagnose_conflicts(&state, None)
            .await
            .unwrap();
        let conflicts_json = serde_json::to_value(&conflicts).unwrap();
        assert!(conflicts_json.is_array());
    }

    #[test]
    fn phase2_config_editor_and_php_extension_ipc_dtos_match_typescript_contract() {
        let (_root_guard, state) = temp_app_state("myenv-p2-config-php");
        let php_dir = state
            .resolved_paths
            .data_dir
            .join("services")
            .join("php")
            .join("8.4.5");
        let ext_dir = php_dir.join("ext");
        fs::create_dir_all(&ext_dir).unwrap();
        fs::write(php_dir.join("php.exe"), b"php-stub").unwrap();
        fs::write(php_dir.join("php8.dll"), b"nts-stub").unwrap();
        fs::write(ext_dir.join("php_mbstring.dll"), b"mbstring-bytes").unwrap();
        fs::write(ext_dir.join("php_xdebug.dll"), b"xdebug-bytes").unwrap();

        // 1. services_read_config -> exact ServiceConfigDocument JSON shape
        let doc = commands::phase2::exec_services_read_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
        )
        .unwrap();
        let doc_json = serde_json::to_value(&doc).unwrap();
        for required_key in [
            "serviceId",
            "version",
            "configPath",
            "format",
            "rawContent",
            "visualFields",
            "diagnostics",
            "rawOnly",
            "hasBackup",
            "lastValidBackupAt",
        ] {
            assert!(
                doc_json.as_object().unwrap().contains_key(required_key),
                "Missing required ServiceConfigDocument key '{required_key}' in {doc_json}"
            );
        }
        assert_eq!(doc_json["format"], "ini");
        assert_eq!(doc_json["rawOnly"], false);

        // Save initial valid baseline to disk
        let save1 = commands::phase2::exec_services_validate_and_save_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            doc.raw_content.clone(),
            false,
        )
        .unwrap();
        let save1_json = serde_json::to_value(&save1).unwrap();
        for required_key in [
            "saved",
            "configPath",
            "backupPath",
            "diagnostics",
            "rawOnly",
            "restarted",
            "rolledBack",
            "message",
        ] {
            assert!(
                save1_json.as_object().unwrap().contains_key(required_key),
                "Missing required ConfigSaveResult key '{required_key}' in {save1_json}"
            );
        }
        assert_eq!(save1_json["saved"], true);

        // 2. services_patch_visual_config -> exact ConfigPatchResult JSON (`patchedContent`, `changedKeys`)
        let patched = commands::phase2::exec_services_patch_visual_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            doc.raw_content.clone(),
            vec![commands::IpcVisualConfigPatch {
                key: "memory_limit".to_string(),
                value: "1G".to_string(),
                section: Some("PHP".to_string()),
            }],
        )
        .unwrap();
        let patch_json = serde_json::to_value(&patched).unwrap();
        for required_key in ["patchedContent", "diagnostics", "rawOnly", "changedKeys"] {
            assert!(
                patch_json.as_object().unwrap().contains_key(required_key),
                "Missing required ConfigPatchResult key '{required_key}' in {patch_json}"
            );
        }
        assert_eq!(patch_json["rawOnly"], false);
        assert!(patch_json["patchedContent"]
            .as_str()
            .unwrap()
            .contains("memory_limit = 1G ; Local development memory cap"));
        assert_eq!(
            patch_json["changedKeys"],
            serde_json::json!(["memory_limit"])
        );

        // Save v2 so `.bak` snapshots v1
        let save2 = commands::phase2::exec_services_validate_and_save_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            patched.patched_content.clone(),
            false,
        )
        .unwrap();
        assert!(save2.saved);
        assert!(save2.backup_path.is_some());

        // Broken syntax refuses save cleanly with ErrConfigSyntaxInvalid
        let broken_err = commands::phase2::exec_services_validate_and_save_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            "[PHP\r\nmemory_limit = 512M\r\n".to_string(),
            false,
        )
        .unwrap_err();
        assert_eq!(broken_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 3. services_revert_last_valid_config -> exact ConfigRevertResult JSON (`restoredContent`)
        let reverted = commands::phase2::exec_services_revert_last_valid_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
        )
        .unwrap();
        let revert_json = serde_json::to_value(&reverted).unwrap();
        for required_key in [
            "restoredContent",
            "configPath",
            "backupPath",
            "linesChanged",
            "diagnostics",
        ] {
            assert!(
                revert_json.as_object().unwrap().contains_key(required_key),
                "Missing required ConfigRevertResult key '{required_key}' in {revert_json}"
            );
        }
        assert_eq!(reverted.restored_content, doc.raw_content);
        assert_eq!(reverted.lines_changed, 1);

        // 4. services_list_php_extensions -> exact UPPERCASE NTS/VS17 + 14 extensions
        let ext_cat = commands::phase2::exec_services_list_php_extensions(
            &state,
            "8.4.5".to_string(),
            Some(commands::IpcPhpThreadSafety::Nts),
            Some(commands::IpcPhpCompiler::Vs17),
            Some(commands::IpcPhpArch::X64),
        )
        .unwrap();
        let ext_json = serde_json::to_value(&ext_cat).unwrap();
        assert_eq!(ext_json["phpVersion"], "8.4.5");
        assert_eq!(ext_json["phpMajorMinor"], "8.4");
        assert_eq!(ext_json["threadSafety"], "NTS");
        assert_eq!(ext_json["compiler"], "VS17");
        assert_eq!(ext_json["arch"], "x64");
        assert_eq!(ext_json["fastcgiPort"], 9500);
        assert_eq!(ext_json["xdebugPort"], 9600);
        let exts = ext_json["extensions"].as_array().unwrap();
        assert_eq!(exts.len(), 14);

        let xdebug_json = exts.iter().find(|e| e["id"] == "xdebug").unwrap();
        assert_eq!(xdebug_json["directive"], "zend_extension");
        assert_eq!(xdebug_json["compatible"], true);
        assert_eq!(xdebug_json["installed"], true);
        // Unverified on-disk DLL without a declared manifest SHA-256 MUST honestly report false.
        assert_eq!(xdebug_json["sha256Verified"], false);
        assert_eq!(xdebug_json["sha256"].as_str().unwrap().len(), 64);
        assert_eq!(
            xdebug_json["supportedThreadSafety"],
            serde_json::json!(["NTS", "TS"])
        );
        assert_eq!(
            xdebug_json["supportedCompilers"],
            serde_json::json!(["VS16", "VS17"])
        );
        assert_eq!(xdebug_json["supportedArches"], serde_json::json!(["x64"]));
        assert!(xdebug_json["supportedPhpVersions"].is_array());

        // Compiler mismatch (PHP 8.4 + VS16) marks extensions incompatible cleanly
        let mismatch_cat = commands::phase2::exec_services_list_php_extensions(
            &state,
            "8.4.5".to_string(),
            Some(commands::IpcPhpThreadSafety::Nts),
            Some(commands::IpcPhpCompiler::Vs16),
            Some(commands::IpcPhpArch::X64),
        )
        .unwrap();
        assert!(mismatch_cat.extensions.iter().all(|e| !e.compatible));

        // 5. services_toggle_php_extension -> exact PhpExtensionToggleResult JSON (`configPath`)
        let toggled = commands::phase2::exec_services_toggle_php_extension(
            &state,
            "8.4.5".to_string(),
            "xdebug".to_string(),
            true,
            Some(commands::IpcPhpThreadSafety::Nts),
            Some(commands::IpcPhpCompiler::Vs17),
        )
        .unwrap();
        let toggle_json = serde_json::to_value(&toggled).unwrap();
        for required_key in [
            "extensionId",
            "dllName",
            "enabled",
            "configPath",
            "patchedContent",
        ] {
            assert!(
                toggle_json.as_object().unwrap().contains_key(required_key),
                "Missing required PhpExtensionToggleResult key '{required_key}' in {toggle_json}"
            );
        }
        assert_eq!(toggle_json["extensionId"], "xdebug");
        assert_eq!(toggle_json["dllName"], "php_xdebug.dll");
        assert_eq!(toggle_json["enabled"], true);
        assert!(toggle_json["patchedContent"]
            .as_str()
            .unwrap()
            .contains("zend_extension=php_xdebug.dll"));
    }

    #[tokio::test]
    async fn phase2_ipc_rejects_path_traversal_and_malformed_identifiers_before_disk_io() {
        let (_root_guard, state) = temp_app_state("myenv-p2-sec");

        let traversal_inputs = [
            "..",
            ".",
            "../windows",
            r"php\..\evil",
            "php/evil",
            "php:ads",
            "CON",
            "NUL.txt",
            "8.4.",
            "8.4 ",
            "bad\0id",
            ".hidden",
        ];

        for bad in traversal_inputs {
            let err_read = commands::phase2::exec_services_read_config(
                &state,
                bad.to_string(),
                "8.4.5".to_string(),
            )
            .unwrap_err();
            assert_eq!(
                err_read.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for service_id '{bad}', got {err_read:?}"
            );

            let err_ver = commands::phase2::exec_services_read_config(
                &state,
                "php".to_string(),
                bad.to_string(),
            )
            .unwrap_err();
            assert_eq!(
                err_ver.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for version '{bad}', got {err_ver:?}"
            );

            let err_ext = commands::phase2::exec_services_toggle_php_extension(
                &state,
                "8.4.5".to_string(),
                bad.to_string(),
                true,
                None,
                None,
            )
            .unwrap_err();
            assert_eq!(
                err_ext.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for extension_id '{bad}', got {err_ext:?}"
            );

            let err_installed =
                commands::phase2::exec_services_list_installed(&state, Some(bad.to_string()))
                    .unwrap_err();
            assert_eq!(err_installed.code, ErrorCode::ErrPathOutsideAllowlist);

            let err_conflicts =
                commands::phase2::exec_services_diagnose_conflicts(&state, Some(bad.to_string()))
                    .await
                    .unwrap_err();
            assert_eq!(err_conflicts.code, ErrorCode::ErrPathOutsideAllowlist);
        }

        // Empty and invalid-character identifiers rejected cleanly with ErrConfigSyntaxInvalid
        for malformed in ["", "   ", "php;whoami", "8.4$1", "ext name"] {
            let err = commands::phase2::exec_services_read_config(
                &state,
                malformed.to_string(),
                "8.4.5".to_string(),
            )
            .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for '{malformed}', got {err:?}"
            );
        }

        // Verify no rogue directories were ever created under <DataDir>\services
        assert!(!state.resolved_paths.data_dir.join("services").exists());
    }

    #[test]
    fn phase2_php_extensions_sha256_verified_is_true_only_on_exact_manifest_match() {
        let (_root_guard, state) = temp_app_state("myenv-p2-sha-honest");
        let php_dir = state
            .resolved_paths
            .data_dir
            .join("services")
            .join("php")
            .join("8.4.5");
        let ext_dir = php_dir.join("ext");
        fs::create_dir_all(&ext_dir).unwrap();
        fs::write(php_dir.join("php.exe"), b"php-stub").unwrap();
        fs::write(php_dir.join("php8.dll"), b"nts-stub").unwrap();
        fs::write(ext_dir.join("php_xdebug.dll"), b"xdebug-stub-binary-v1").unwrap();

        // 1. Live IPC catalog: on-disk DLL with no manifest hash, uninstalled DLL, and bundled
        //    static bcmath without a DLL MUST ALL report sha256Verified == false.
        let cat = commands::phase2::exec_services_list_php_extensions(
            &state,
            "8.4.5".to_string(),
            Some(commands::IpcPhpThreadSafety::Nts),
            Some(commands::IpcPhpCompiler::Vs17),
            Some(commands::IpcPhpArch::X64),
        )
        .unwrap();

        let xdebug = cat.extensions.iter().find(|e| e.id == "xdebug").unwrap();
        assert!(xdebug.installed);
        assert_eq!(xdebug.sha256.len(), 64);
        assert!(
            !xdebug.sha256_verified,
            "On-disk DLL without a manifest SHA-256 must never report sha256Verified=true"
        );
        let actual_sha = xdebug.sha256.clone();

        let redis = cat.extensions.iter().find(|e| e.id == "redis").unwrap();
        assert!(!redis.installed);
        assert!(redis.sha256.is_empty());
        assert!(!redis.sha256_verified);

        let bcmath = cat.extensions.iter().find(|e| e.id == "bcmath").unwrap();
        assert!(bcmath.bundled);
        assert!(bcmath.installed);
        assert!(!bcmath.sha256_verified);

        // 2. Direct mapper verification against real on-disk php_xdebug.dll:
        //    - None manifest hash -> false
        //    - Mismatched manifest hash -> false
        //    - Exact match (lowercase and uppercase) -> true
        //    - Missing DLL even with manifest hash -> false
        let base_entry = myenv_services::php_extensions::builtin_php_extension_catalog()
            .into_iter()
            .find(|e| e.id == "xdebug")
            .unwrap();

        let mut no_manifest = base_entry.clone();
        no_manifest.sha256 = None;
        let mapped_no_manifest = commands::phase2::map_php_extension_entry(no_manifest, &ext_dir);
        assert_eq!(mapped_no_manifest.sha256, actual_sha);
        assert!(!mapped_no_manifest.sha256_verified);

        let mut mismatched = base_entry.clone();
        mismatched.sha256 = Some("0".repeat(64));
        let mapped_mismatch = commands::phase2::map_php_extension_entry(mismatched, &ext_dir);
        assert_eq!(mapped_mismatch.sha256, actual_sha);
        assert!(!mapped_mismatch.sha256_verified);

        let mut exact_lower = base_entry.clone();
        exact_lower.sha256 = Some(actual_sha.clone());
        let mapped_exact = commands::phase2::map_php_extension_entry(exact_lower, &ext_dir);
        assert_eq!(mapped_exact.sha256, actual_sha);
        assert!(mapped_exact.sha256_verified);

        let mut exact_upper = base_entry.clone();
        exact_upper.sha256 = Some(actual_sha.to_ascii_uppercase());
        let mapped_upper = commands::phase2::map_php_extension_entry(exact_upper, &ext_dir);
        assert_eq!(mapped_upper.sha256, actual_sha);
        assert!(mapped_upper.sha256_verified);

        let mut not_installed = myenv_services::php_extensions::builtin_php_extension_catalog()
            .into_iter()
            .find(|e| e.id == "redis")
            .unwrap();
        not_installed.sha256 = Some(actual_sha.clone());
        let mapped_missing = commands::phase2::map_php_extension_entry(not_installed, &ext_dir);
        assert_eq!(mapped_missing.sha256, actual_sha);
        assert!(!mapped_missing.sha256_verified);
    }

    #[test]
    fn phase2_services_start_validates_ports_and_installation_before_disturbing_peers() {
        use myenv_core::platform::NonShellCommand;
        use myenv_services::port_registry::{PortBandTag, PortOwnerKind, PortProtocol};
        use std::net::TcpListener;

        let (_root_guard, state) = temp_app_state("myenv-p2-safe-start");

        // Stage an active healthy Nginx peer in both GlobalPortRegistry and ProcessSupervisor.
        let nginx_dir = state
            .resolved_paths
            .data_dir
            .join("services")
            .join("nginx")
            .join("1.27.4");
        fs::create_dir_all(&nginx_dir).unwrap();
        fs::write(nginx_dir.join("nginx.exe"), b"nginx-stub").unwrap();

        {
            let mut reg = state.port_registry.lock().unwrap();
            reg.reserve(
                80,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "nginx",
                PortBandTag::Core,
                false,
            )
            .unwrap();
            reg.reserve(
                443,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "nginx",
                PortBandTag::Core,
                false,
            )
            .unwrap();
        }
        {
            let mut sup = state.process_supervisor.lock().unwrap();
            let benign = NonShellCommand::new(r"C:\Windows\System32\ping.exe")
                .unwrap()
                .args(["-n", "30", "127.0.0.1"])
                .unwrap();
            sup.spawn_managed("nginx:1.27.4", &benign).unwrap();
        }

        let assert_nginx_untouched = |state: &AppState| {
            let reg = state.port_registry.lock().unwrap();
            assert_eq!(
                reg.check_conflict(80, PortProtocol::Tcp)
                    .map(|a| a.owner_id.as_str()),
                Some("nginx"),
                "Nginx port 80 reservation must remain untouched on rejected start"
            );
            assert_eq!(
                reg.check_conflict(443, PortProtocol::Tcp)
                    .map(|a| a.owner_id.as_str()),
                Some("nginx"),
                "Nginx port 443 reservation must remain untouched on rejected start"
            );
            let mut sup = state.process_supervisor.lock().unwrap();
            let running = sup
                .list_processes()
                .into_iter()
                .any(|p| p.id == "nginx:1.27.4" && p.running);
            assert!(
                running,
                "Running Nginx peer process must not be terminated on rejected start"
            );
        };

        // 1. Privileged port_override = Some(80) on redis & mysql MUST be rejected cleanly.
        let redis_err = commands::phase2::exec_services_start(
            &state,
            "redis".to_string(),
            "7.4.0".to_string(),
            Some(80),
        )
        .unwrap_err();
        assert_eq!(redis_err.code, ErrorCode::ErrPortInUse);

        let mysql_err = commands::phase2::exec_services_start(
            &state,
            "mysql".to_string(),
            "8.4.4".to_string(),
            Some(80),
        )
        .unwrap_err();
        assert_eq!(mysql_err.code, ErrorCode::ErrPortInUse);
        assert_nginx_untouched(&state);

        // 2. Starting uninstalled apache MUST fail WITHOUT stopping running Nginx or releasing its ports.
        let uninstalled_apache_err = commands::phase2::exec_services_start(
            &state,
            "apache".to_string(),
            "2.4.62".to_string(),
            None,
        )
        .unwrap_err();
        assert_eq!(
            uninstalled_apache_err.code,
            ErrorCode::ErrProcessStartFailed
        );
        assert_nginx_untouched(&state);

        // 3. Even when apache IS installed, a non-peer port collision (3306 owned by mysql) OR
        //    a live non-peer TCP socket listener MUST reject BEFORE touching running Nginx.
        let apache_bin_dir = state
            .resolved_paths
            .data_dir
            .join("services")
            .join("apache")
            .join("2.4.62")
            .join("bin");
        fs::create_dir_all(&apache_bin_dir).unwrap();
        fs::write(apache_bin_dir.join("httpd.exe"), b"httpd-stub").unwrap();

        let non_peer_reg_err = commands::phase2::exec_services_start(
            &state,
            "apache".to_string(),
            "2.4.62".to_string(),
            Some(3306),
        )
        .unwrap_err();
        assert_eq!(non_peer_reg_err.code, ErrorCode::ErrPortInUse);
        assert_nginx_untouched(&state);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let busy_port = listener.local_addr().unwrap().port();
        let live_socket_err = commands::phase2::exec_services_start(
            &state,
            "apache".to_string(),
            "2.4.62".to_string(),
            Some(busy_port),
        )
        .unwrap_err();
        assert_eq!(live_socket_err.code, ErrorCode::ErrPortInUse);
        assert_nginx_untouched(&state);
        drop(listener);

        state.shutdown_all();
    }

    #[test]
    fn phase2_patch_visual_config_rejects_ini_section_injection_nginx_injection_and_oversized_patches(
    ) {
        use myenv_core::config_patcher::{
            MAX_CONFIG_RAW_BYTES, MAX_PATCH_KEY_BYTES, MAX_PATCH_VALUE_BYTES,
            MAX_SECTION_NAME_BYTES,
        };

        let (_root_guard, state) = temp_app_state("myenv-p2-patch-hardening");

        // 1. INI section injection (`PHP]\r\nauto_prepend_file=evil.php`) must be rejected.
        let ini_err = commands::phase2::exec_services_patch_visual_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            "[PHP]\r\nmemory_limit = 512M\r\n".to_string(),
            vec![commands::IpcVisualConfigPatch {
                key: "custom_key".to_string(),
                value: "1".to_string(),
                section: Some("PHP]\r\nauto_prepend_file=evil.php".to_string()),
            }],
        )
        .unwrap_err();
        assert_eq!(ini_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 2. Nginx directive injection (`; load_module evil.so;`) must be rejected.
        let nginx_base =
            "worker_processes auto;\r\nevents {\r\n    worker_connections 1024;\r\n}\r\n";
        for payload in ["auto; load_module evil.so;", "; load_module evil.so;"] {
            let nginx_err = commands::phase2::exec_services_patch_visual_config(
                &state,
                "nginx".to_string(),
                "1.27.4".to_string(),
                nginx_base.to_string(),
                vec![commands::IpcVisualConfigPatch {
                    key: "worker_processes".to_string(),
                    value: payload.to_string(),
                    section: None,
                }],
            )
            .unwrap_err();
            assert_eq!(
                nginx_err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for nginx payload '{payload}'"
            );
        }

        // 3. Oversized patch value, key, and section caps must be enforced at IPC boundary.
        let oversized_val_err = commands::phase2::exec_services_patch_visual_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            "[PHP]\r\nmemory_limit = 512M\r\n".to_string(),
            vec![commands::IpcVisualConfigPatch {
                key: "memory_limit".to_string(),
                value: "A".repeat(MAX_PATCH_VALUE_BYTES + 1),
                section: Some("PHP".to_string()),
            }],
        )
        .unwrap_err();
        assert_eq!(oversized_val_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        let oversized_key_err = commands::phase2::exec_services_patch_visual_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            "[PHP]\r\nmemory_limit = 512M\r\n".to_string(),
            vec![commands::IpcVisualConfigPatch {
                key: "k".repeat(MAX_PATCH_KEY_BYTES + 1),
                value: "1".to_string(),
                section: Some("PHP".to_string()),
            }],
        )
        .unwrap_err();
        assert_eq!(oversized_key_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        let oversized_sec_err = commands::phase2::exec_services_patch_visual_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            "[PHP]\r\nmemory_limit = 512M\r\n".to_string(),
            vec![commands::IpcVisualConfigPatch {
                key: "memory_limit".to_string(),
                value: "512M".to_string(),
                section: Some("S".repeat(MAX_SECTION_NAME_BYTES + 1)),
            }],
        )
        .unwrap_err();
        assert_eq!(oversized_sec_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 4. Post-patch total content exceeding MAX_CONFIG_RAW_BYTES must be rejected.
        let prefix = "[PHP]\r\nmemory_limit = 1M\r\n; ";
        let near_cap = format!(
            "{prefix}{}",
            "x".repeat(MAX_CONFIG_RAW_BYTES - prefix.len())
        );
        assert_eq!(near_cap.len(), MAX_CONFIG_RAW_BYTES);
        let overflow_post_err = commands::phase2::exec_services_patch_visual_config(
            &state,
            "php".to_string(),
            "8.4.5".to_string(),
            near_cap,
            vec![commands::IpcVisualConfigPatch {
                key: "memory_limit".to_string(),
                value: "512M".to_string(),
                section: Some("PHP".to_string()),
            }],
        )
        .unwrap_err();
        assert_eq!(overflow_post_err.code, ErrorCode::ErrConfigSyntaxInvalid);
    }

    #[tokio::test]
    async fn phase3_sites_vhost_myenv_json_env_masking_park_and_workers_ipc_contract() {
        use myenv_core::env_file::{SaveEnvEntryInput, ENV_SECRET_MASK_SENTINEL};
        use myenv_core::myenv_project::{
            MyEnvProjectConfig, MyEnvProjectPhpConfig, MYENV_LOCAL_OVERRIDE_FILENAME,
        };
        use myenv_core::vhost::VhostEngine;
        use myenv_services::database_manager::PortableDbEngineId;
        use myenv_services::site_orchestrator::{
            CreateSiteRequest, RestartPolicy, SiteDbChoice, SiteProcessKind, SiteType,
            UpdateSiteRequest, UpsertSiteProcessRequest,
        };
        use std::collections::BTreeMap;

        let (_root_guard, state) = temp_app_state("myenv-p3-sites");
        let app_dir = state.resolved_paths.projects_dir.join("shop");
        fs::create_dir_all(&app_dir).unwrap();

        // 1. Create site with SQLite DB auto-provisioning + SSL + VHost generation
        let prov = commands::phase3::exec_sites_create(
            &state,
            CreateSiteRequest {
                domain: "shop.test".to_string(),
                root_path: app_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: None,
                node_version: Some("22.14.0".to_string()),
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: true,
                db_engine: Some(SiteDbChoice::Sqlite),
                create_database_name: Some("shop_local".to_string()),
                scaffold_files: Some(true),
            },
        )
        .unwrap();

        assert!(prov.cert_issued);
        assert!(prov.hosts_pending_elevation);
        assert!(std::path::Path::new(&prov.vhost_path).is_file());

        // Verify exact camelCase serialization keys matching phase3_ipc_contract.md
        let prov_json = serde_json::to_value(&prov).unwrap();
        assert!(prov_json.get("vhostPath").is_some());
        assert!(prov_json.get("vhostEngine").is_some());
        assert!(prov_json.get("certIssued").is_some());
        assert!(prov_json.get("hostsPendingElevation").is_some());
        assert_eq!(prov_json["site"]["siteType"], "php");
        assert!(prov_json["site"].get("rootPath").is_some());
        assert!(prov_json["site"].get("docRoot").is_some());
        assert!(prov_json["site"].get("activeProcessCount").is_some());

        // Verify SQLite DB `shop_local` was auto-provisioned cleanly
        let sqlite_dbs =
            commands::phase3::exec_databases_list(&state, PortableDbEngineId::Sqlite).unwrap();
        assert!(sqlite_dbs.iter().any(|d| d.name == "shop_local"));

        // 2. myenv.json + myenv.local.json merge preserving local override verbatim
        let local_raw = "{\n  \"php\": { \"version\": \"8.3\" }\n}\n";
        let local_file = app_dir.join(MYENV_LOCAL_OVERRIDE_FILENAME);
        fs::write(&local_file, local_raw).unwrap();

        let sync = commands::phase3::exec_sites_sync_myenv_json(
            &state,
            prov.site.id.clone(),
            Some(MyEnvProjectConfig {
                schema_version: 1,
                php: Some(MyEnvProjectPhpConfig {
                    version: Some("8.4".to_string()),
                    extensions: vec!["pdo_sqlite".to_string()],
                    ini: BTreeMap::new(),
                }),
                node: None,
                services: vec!["nginx".to_string()],
                scripts: BTreeMap::new(),
            }),
        )
        .unwrap();
        assert!(sync.has_local_override);
        assert_eq!(
            sync.team_config.php.as_ref().unwrap().version.as_deref(),
            Some("8.4")
        );
        assert_eq!(
            sync.effective_config
                .php
                .as_ref()
                .unwrap()
                .version
                .as_deref(),
            Some("8.3")
        );
        assert!(sync
            .local_overridden_keys
            .contains(&"php.version".to_string()));
        assert_eq!(fs::read_to_string(&local_file).unwrap(), local_raw);

        // 3. `.env` masking + non-overwrite of `••••••••` sentinel
        let env_path = app_dir.join(".env");
        fs::write(
            &env_path,
            "# App config\nAPP_DEBUG=true\nDB_PASSWORD=top_secret_pw\n",
        )
        .unwrap();
        let env_masked =
            commands::phase3::exec_sites_read_env_masked(&state, prov.site.id.clone(), None)
                .unwrap();
        assert!(env_masked.app_debug_enabled);
        let pw_entry = env_masked
            .entries
            .iter()
            .find(|e| e.key == "DB_PASSWORD")
            .unwrap();
        assert!(pw_entry.is_masked);
        assert_eq!(pw_entry.display_value, ENV_SECRET_MASK_SENTINEL);

        let env_saved = commands::phase3::exec_sites_save_env_entries(
            &state,
            prov.site.id.clone(),
            vec![
                SaveEnvEntryInput {
                    key: "APP_DEBUG".to_string(),
                    value: "false".to_string(),
                    keep_existing_if_masked: false,
                    deleted: None,
                },
                SaveEnvEntryInput {
                    key: "DB_PASSWORD".to_string(),
                    value: ENV_SECRET_MASK_SENTINEL.to_string(),
                    keep_existing_if_masked: true,
                    deleted: None,
                },
            ],
        )
        .unwrap();
        assert!(!env_saved.app_debug_enabled);
        let raw_env = fs::read_to_string(&env_path).unwrap();
        assert!(raw_env.contains("DB_PASSWORD=top_secret_pw"));
        assert!(!raw_env.contains(ENV_SECRET_MASK_SENTINEL));

        // 4. Non-shell worker guard & Git option/traversal injection rejection
        let shell_err = commands::phase3::exec_sites_upsert_process(
            &state,
            UpsertSiteProcessRequest {
                id: None,
                site_id: prov.site.id.clone(),
                kind: SiteProcessKind::QueueWorker,
                name: "Forbidden Shell".to_string(),
                executable: "cmd.exe".to_string(),
                args: vec!["/c".to_string(), "dir".to_string()],
                auto_start: false,
                restart_policy: RestartPolicy::Never,
            },
        )
        .unwrap_err();
        assert_eq!(shell_err.code, ErrorCode::ErrShellInvocationForbidden);

        let git_path_err = commands::phase3::exec_git_stage_toggle(
            &state,
            prov.site.id.clone(),
            "--upload-pack=calc.exe".to_string(),
            true,
        )
        .await
        .unwrap_err();
        assert_eq!(git_path_err.code, ErrorCode::ErrPathOutsideAllowlist);

        let git_branch_err = commands::phase3::exec_git_switch_branch(
            &state,
            prov.site.id.clone(),
            "--orphan".to_string(),
            true,
        )
        .await
        .unwrap_err();
        assert_eq!(git_branch_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 5. VHost fetch & Site update + Folder Park/Unpark
        let vhost_doc = commands::phase3::exec_sites_get_vhost(
            &state,
            prov.site.id.clone(),
            Some(VhostEngine::Nginx),
            None,
            None,
        )
        .unwrap();
        assert!(vhost_doc.syntax_valid);
        assert_eq!(vhost_doc.variables_used.len(), 14);

        let updated = commands::phase3::exec_sites_update(
            &state,
            UpdateSiteRequest {
                id: prov.site.id.clone(),
                is_favorite: Some(true),
                ..UpdateSiteRequest::default()
            },
        )
        .unwrap();
        assert!(updated.site.is_favorite);

        let park_root = state.resolved_paths.projects_dir.join("parked-workspace");
        fs::create_dir_all(park_root.join("alpha").join("public")).unwrap();
        fs::create_dir_all(park_root.join("beta")).unwrap();
        let parked =
            commands::phase3::exec_sites_park_dir(&state, park_root.to_string_lossy().into_owned())
                .unwrap();
        assert_eq!(parked.added_sites.len(), 2);

        let unparked = commands::phase3::exec_sites_unpark_dir(
            &state,
            park_root.to_string_lossy().into_owned(),
        )
        .unwrap();
        assert_eq!(unparked, 2);

        assert!(commands::phase3::exec_sites_delete(&state, prov.site.id).unwrap());
    }

    #[tokio::test]
    async fn phase3_startup_groups_conflicts_guards_and_tray_state_ipc_contract() {
        use myenv_core::config::TrayStyle;
        use myenv_core::platform::NonShellCommand;
        use myenv_services::startup_groups::{
            SaveStartupGroupRequest, StartupFailurePolicy, StartupGroupItemInput, StartupItemType,
            DEFAULT_STARTUP_GROUP_ID,
        };
        use myenv_services::supervisor::is_pid_running;

        let (_root_guard, state) = temp_app_state("myenv-p3-groups-tray");

        let groups = commands::phase3::exec_startup_groups_list(&state).unwrap();
        assert_eq!(groups.len(), 1);
        assert!(groups[0].is_default);

        // Exclusive web servers (`nginx` + `apache`) detected before start
        let conflicts = commands::phase3::exec_startup_groups_validate_conflicts(
            &state,
            vec![
                StartupGroupItemInput {
                    item_type: StartupItemType::ServiceVersion,
                    target_id: "nginx".to_string(),
                    version_tag: None,
                },
                StartupGroupItemInput {
                    item_type: StartupItemType::ServiceVersion,
                    target_id: "apache".to_string(),
                    version_tag: None,
                },
            ],
        )
        .unwrap();
        assert!(conflicts.has_conflicts);
        let conflict_json = serde_json::to_value(&conflicts).unwrap();
        assert_eq!(conflict_json["hasConflicts"], true);

        // Save custom group with Continue policy & verify non-halting execution
        let custom = commands::phase3::exec_startup_groups_save(
            &state,
            SaveStartupGroupRequest {
                id: None,
                name: "API Stack".to_string(),
                description: "Uninstalled services continue policy test".to_string(),
                color: "#0EA5E9".to_string(),
                is_default: false,
                failure_policy: StartupFailurePolicy::Continue,
                items: vec![
                    StartupGroupItemInput {
                        item_type: StartupItemType::ServiceVersion,
                        target_id: "mysql".to_string(),
                        version_tag: Some("8.4.5".to_string()),
                    },
                    StartupGroupItemInput {
                        item_type: StartupItemType::ServiceVersion,
                        target_id: "redis".to_string(),
                        version_tag: Some("7.4.2".to_string()),
                    },
                ],
            },
        )
        .unwrap();
        let exec_res = commands::phase3::exec_startup_groups_start(&state, custom.id.clone())
            .await
            .unwrap();
        assert!(!exec_res.halted_early);
        assert_eq!(exec_res.steps.len(), 2);

        // Running Default group delete guard
        let ping = NonShellCommand::new(r"C:\Windows\System32\ping.exe")
            .unwrap()
            .args(["-n", "30", "127.0.0.1"])
            .unwrap();
        let spawned_pid = {
            let mut sup = state.process_supervisor.lock().unwrap();
            sup.spawn_managed("nginx:1.27.4", &ping).unwrap().pid
        };
        assert!(is_pid_running(spawned_pid));

        let blocked = commands::phase3::exec_startup_groups_delete(
            &state,
            DEFAULT_STARTUP_GROUP_ID.to_string(),
            Some(false),
        )
        .unwrap_err();
        assert_eq!(blocked.code, ErrorCode::ErrConfigSyntaxInvalid);

        // Tray state snapshot reflects active running service & persists tray style cleanly
        let tray_snap = commands::phase3::exec_tray_get_state(&state).unwrap();
        assert_eq!(tray_snap.style, TrayStyle::Classic);
        assert!(tray_snap.master_power_on);
        assert_eq!(tray_snap.running_count, 1);

        let tray_json = serde_json::to_value(&tray_snap).unwrap();
        assert_eq!(tray_json["style"], "classic");
        assert!(tray_json.get("defaultGroupId").is_some());
        assert!(tray_json.get("defaultGroupName").is_some());
        assert!(tray_json.get("masterPowerOn").is_some());
        assert!(tray_json.get("activeSitesCount").is_some());
        assert!(tray_json.get("helperStatus").is_some());

        let switched =
            commands::phase3::exec_tray_set_style(&state, TrayStyle::ModernPopover).unwrap();
        assert_eq!(switched.style, TrayStyle::ModernPopover);
        let persisted = commands::exec_settings_get(&state).unwrap();
        assert_eq!(persisted.tray.style, TrayStyle::ModernPopover);

        // Force-stop delete stops the running process and deletes default group cleanly
        assert!(commands::phase3::exec_startup_groups_delete(
            &state,
            DEFAULT_STARTUP_GROUP_ID.to_string(),
            Some(true),
        )
        .unwrap());
        assert!(!is_pid_running(spawned_pid));
    }

    #[tokio::test]
    async fn phase3_databases_6_engines_42a_42b_mongo_rs0_and_dashboard_global_php_ipc_contract() {
        use myenv_services::database_manager::{AdminUiKind, PortableDbEngineId};
        use myenv_services::site_orchestrator::{CreateSiteRequest, SiteType};

        let (_root_guard, state) = temp_app_state("myenv-p3-db-dash");

        // 1. All 6 portable DB engines returned with exact camelCase contract
        let engines = commands::phase3::exec_databases_list_engines(&state).unwrap();
        assert_eq!(engines.len(), 6);
        let eng_json = serde_json::to_value(&engines[0]).unwrap();
        assert!(eng_json.get("dataDirLocked").is_some());
        assert!(eng_json.get("mongoReplicaSetRs0").is_some());
        assert!(eng_json.get("dsnExample").is_some());

        // 2. 42A Auto Pre-Restore Safety Snapshot + 42B Typed-Confirm Drop preserving backups
        let created = commands::phase3::exec_databases_create(
            &state,
            PortableDbEngineId::Sqlite,
            "inventory_db".to_string(),
            None,
        )
        .unwrap();
        let db_file = PathBuf::from(created.file_path.unwrap());
        {
            let c = Connection::open(&db_file).unwrap();
            c.execute_batch("CREATE TABLE items (name TEXT); INSERT INTO items VALUES ('v1');")
                .unwrap();
        }
        let snap1 = commands::phase3::exec_databases_create_snapshot(
            &state,
            PortableDbEngineId::Sqlite,
            "inventory_db".to_string(),
            "Initial v1".to_string(),
            None,
        )
        .await
        .unwrap();
        {
            let c = Connection::open(&db_file).unwrap();
            c.execute("UPDATE items SET name = 'v2-bad'", []).unwrap();
        }
        let restore_res =
            commands::phase3::exec_databases_restore_snapshot_safe(&state, snap1.id.clone(), true)
                .await
                .unwrap();
        let safety = restore_res
            .safety_snapshot
            .expect("42A safety snapshot required");
        assert!(safety.is_pre_restore_safety);
        assert!(std::path::Path::new(&safety.file_path).is_file());
        {
            let c = Connection::open(&db_file).unwrap();
            let val: String = c
                .query_row("SELECT name FROM items LIMIT 1", [], |r| r.get(0))
                .unwrap();
            assert_eq!(val, "v1");
        }

        // 42B mismatch rejected; exact match drops DB while keeping both snapshots intact
        let bad_drop = commands::phase3::exec_databases_drop_typed_confirm(
            &state,
            PortableDbEngineId::Sqlite,
            "inventory_db".to_string(),
            "INVENTORY_DB".to_string(),
        )
        .await
        .unwrap_err();
        assert_eq!(bad_drop.code, ErrorCode::ErrConfigSyntaxInvalid);

        let drop_res = commands::phase3::exec_databases_drop_typed_confirm(
            &state,
            PortableDbEngineId::Sqlite,
            "inventory_db".to_string(),
            "inventory_db".to_string(),
        )
        .await
        .unwrap();
        assert!(drop_res.dropped);
        assert_eq!(drop_res.preserved_snapshots_count, 2);
        assert!(std::path::Path::new(&snap1.file_path).is_file());
        assert!(std::path::Path::new(&safety.file_path).is_file());

        // 3. MongoDB 1-node rs0 toggle & Hybrid Admin Launcher
        let mongo_on = commands::phase3::exec_databases_toggle_mongo_rs0(&state, true).unwrap();
        assert!(mongo_on.mongo_replica_set_rs0);
        assert!(mongo_on.dsn_example.contains("?replicaSet=rs0"));

        let qdrant_ui = commands::phase3::exec_databases_open_admin_ui(
            &state,
            PortableDbEngineId::Qdrant,
            AdminUiKind::QdrantDashboard,
            None,
        )
        .unwrap();
        assert_eq!(
            qdrant_ui.target_url_or_dsn,
            "http://127.0.0.1:6333/dashboard"
        );

        // 4. Environment allowlist + toolchains (strictly in temp DataDir)
        let proj_dir = state.resolved_paths.projects_dir.join("cli-app");
        fs::create_dir_all(&proj_dir).unwrap();
        fs::write(
            proj_dir.join(".myenv"),
            r#"{"allow":true,"env":{"php":"8.3.17"}}"#,
        )
        .unwrap();
        let trusted = commands::phase3::exec_environment_trust_project_dir(
            &state,
            proj_dir.to_string_lossy().into_owned(),
        )
        .unwrap();
        assert!(trusted.has_myenv_file);
        assert_eq!(
            commands::phase3::exec_environment_list_allowlist(&state)
                .unwrap()
                .len(),
            1
        );
        assert!(commands::phase3::exec_environment_remove_allowlist_dir(
            &state,
            proj_dir.to_string_lossy().into_owned(),
        )
        .unwrap());
        assert_eq!(
            commands::phase3::exec_environment_get_toolchains(&state)
                .unwrap()
                .len(),
            4
        );

        // 5. Dashboard topology + Global PHP switcher regenerating VHosts for Global-PHP sites
        let prov = commands::phase3::exec_sites_create(
            &state,
            CreateSiteRequest {
                domain: "globalphp.test".to_string(),
                root_path: proj_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: None, // pinned to Global PHP
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: Some(true),
            },
        )
        .unwrap();

        let switch_res =
            commands::phase3::exec_dashboard_switch_global_php(&state, "8.3.17".to_string())
                .unwrap();
        assert_eq!(switch_res.affected_sites, 1);
        assert_eq!(switch_res.topology.global_php_version, "8.3.17");
        assert!(std::path::Path::new(&prov.vhost_path).is_file());

        let topo_json = serde_json::to_value(&switch_res.topology).unwrap();
        assert!(topo_json.get("activeWebServer").is_some());
        assert!(topo_json.get("globalPhpVersion").is_some());
        assert!(topo_json.get("availablePhpVersions").is_some());
        assert!(topo_json.get("phpFastcgiPort").is_some());
        assert!(topo_json.get("phpXdebugPort").is_some());
        assert!(topo_json.get("frameworkBreakdown").is_some());
        assert!(topo_json.get("secondaryRuntimes").is_some());
        assert!(topo_json.get("allocatedPortsCount").is_some());

        let reapply = commands::phase3::exec_dashboard_reapply_all(&state)
            .await
            .unwrap();
        assert_eq!(reapply.affected_sites, 1);

        let stopped = commands::phase3::exec_dashboard_stop_all(&state)
            .await
            .unwrap();
        assert!(!stopped.topology.master_power_on);
        state.shutdown_all();
    }

    #[tokio::test]
    async fn phase3_remediation_obs_p3_03_p2_6_p1_3_and_p0_2_ipc_regression_guards() {
        use myenv_core::platform::NonShellCommand;
        use myenv_core::vhost::{VhostEngine, VhostRewritePreset};
        use myenv_services::database_manager::PortableDbEngineId;
        use myenv_services::port_registry::PortOwnerKind;
        use myenv_services::site_orchestrator::{CreateSiteRequest, SiteType};

        let (_root_guard, state) = temp_app_state("myenv-p3-remediation");

        let php_global_dir = state.resolved_paths.projects_dir.join("php-global");
        let php_pinned_dir = state.resolved_paths.projects_dir.join("php-pinned");
        let node_dir = state.resolved_paths.projects_dir.join("node-app");
        let static_dir = state.resolved_paths.projects_dir.join("static-app");
        for d in [&php_global_dir, &php_pinned_dir, &node_dir, &static_dir] {
            fs::create_dir_all(d).unwrap();
        }

        let php_global = commands::phase3::exec_sites_create(
            &state,
            CreateSiteRequest {
                domain: "php-global.test".to_string(),
                root_path: php_global_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: None,
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap();

        let _php_pinned = commands::phase3::exec_sites_create(
            &state,
            CreateSiteRequest {
                domain: "php-pinned.test".to_string(),
                root_path: php_pinned_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: Some("8.4.5".to_string()),
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap();

        let _node_site = commands::phase3::exec_sites_create(
            &state,
            CreateSiteRequest {
                domain: "node-app.test".to_string(),
                root_path: node_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "nextjs".to_string(),
                site_type: SiteType::Node,
                php_version: None,
                node_version: Some("22.14.0".to_string()),
                dev_executable: None,
                dev_args: vec![],
                dev_port: Some(3000),
                proxy_target: Some("http://127.0.0.1:3000".to_string()),
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap();

        let _static_site = commands::phase3::exec_sites_create(
            &state,
            CreateSiteRequest {
                domain: "static-app.test".to_string(),
                root_path: static_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "static".to_string(),
                site_type: SiteType::Static,
                php_version: None,
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap();

        // 1. OBS-P3-03: switch_global_php ONLY counts & regenerates PHP/Parked sites with php_version == None
        let switched =
            commands::phase3::exec_dashboard_switch_global_php(&state, "8.3.17".to_string())
                .unwrap();
        assert_eq!(
            switched.affected_sites, 1,
            "Only PHP/Parked sites using Global PHP should be counted/regenerated"
        );

        // 2. P1-3: sites_get_vhost preview renders fresh loopback-only VHost for preset + IPv6
        let preview = commands::phase3::exec_sites_get_vhost(
            &state,
            php_global.site.id.clone(),
            Some(VhostEngine::Nginx),
            Some(VhostRewritePreset::Wordpress),
            Some(true),
        )
        .unwrap();
        assert!(preview.ipv6_enabled);
        assert_eq!(preview.preset, VhostRewritePreset::Wordpress);
        assert!(preview.content.contains("listen [::1]:80;"));
        assert!(preview
            .content
            .contains("try_files $uri $uri/ /index.php?$args;"));

        // 3. P0-2: databases_create rejects <DataDir>\myenv.db
        let db_err = commands::phase3::exec_databases_create(
            &state,
            PortableDbEngineId::Sqlite,
            "pwn".to_string(),
            Some(
                state
                    .resolved_paths
                    .data_dir
                    .join("myenv.db")
                    .to_string_lossy()
                    .into_owned(),
            ),
        )
        .unwrap_err();
        assert_eq!(db_err.code, ErrorCode::ErrPathOutsideAllowlist);

        // 4. P2-6: dashboard_stop_all gracefully stops running PHP service & releases dynamic ports
        {
            let mut reg = state.port_registry.lock().unwrap();
            let _ = reg.allocate_php_fastcgi_port("8.4.5").unwrap();
            let _ = reg.allocate_php_xdebug_port("8.4.5").unwrap();
        }
        {
            let mut sup = state.process_supervisor.lock().unwrap();
            let benign = NonShellCommand::new(r"C:\Windows\System32\ping.exe")
                .unwrap()
                .args(["-n", "30", "127.0.0.1"])
                .unwrap();
            sup.spawn_managed("php:8.4.5:w0", &benign).unwrap();
        }
        let stopped = commands::phase3::exec_dashboard_stop_all(&state)
            .await
            .unwrap();
        assert_eq!(stopped.affected_services, 1);
        let remaining_php_845_ports = state
            .port_registry
            .lock()
            .unwrap()
            .list_allocations()
            .into_iter()
            .filter(|a| {
                matches!(
                    a.owner_kind,
                    PortOwnerKind::PhpFpmPool | PortOwnerKind::PhpXdebugPool
                ) && a.owner_id.starts_with("php:8.4.5")
            })
            .count();
        assert_eq!(
            remaining_php_845_ports, 0,
            "dashboard_stop_all must release dynamic PHP FastCGI/Xdebug ports via ServiceManager::stop_service"
        );
        state.shutdown_all();
    }

    #[tokio::test]
    async fn phase4_domain_a_bundled_tools_custom_modules_tray_and_embedded_http_ftp() {
        use myenv_services::custom_modules::{CustomModuleRunMode, UpsertCustomModuleRequest};

        let (_root_guard, state) = temp_app_state("myenv-p4-domain-a");

        // 1. Exact 9 bundled tools list cleanly
        let tools = commands::phase4::exec_services_list_bundled_tools(&state).unwrap();
        assert_eq!(tools.len(), 9);
        assert!(tools.iter().any(|t| t.id == "cloudflared"));
        assert!(tools.iter().any(|t| t.id == "dbgate"));

        // 2. Custom User Module rejects cmd.exe outright
        let bad_shell = commands::phase4::exec_services_upsert_custom_module(
            &state,
            UpsertCustomModuleRequest {
                id: None,
                label: "Bad Shell".to_string(),
                category: "other".to_string(),
                run_mode: CustomModuleRunMode::Oneshot,
                is_tray: true,
                executable: r"C:\Windows\System32\cmd.exe".to_string(),
                args: vec!["/c".into(), "echo nope".into()],
                working_dir: None,
                declared_port: None,
                healthcheck_url: None,
                sha256_expected: None,
                config_paths: vec![],
                log_paths: vec![],
            },
        )
        .unwrap_err();
        assert_eq!(bad_shell.code, ErrorCode::ErrShellInvocationForbidden);

        // 3. Valid non-shell Custom User Module saves, surfaces in tray_get_state (is_tray=true),
        //    executes oneshot under User SID, and deletes cleanly
        let saved = commands::phase4::exec_services_upsert_custom_module(
            &state,
            UpsertCustomModuleRequest {
                id: Some("tray-ping-worker".to_string()),
                label: "Tray Ping Worker".to_string(),
                category: "worker".to_string(),
                run_mode: CustomModuleRunMode::Oneshot,
                is_tray: true,
                executable: r"C:\Windows\System32\ping.exe".to_string(),
                args: vec!["-n".into(), "1".into(), "127.0.0.1".into()],
                working_dir: Some(
                    state
                        .resolved_paths
                        .projects_dir
                        .to_string_lossy()
                        .into_owned(),
                ),
                declared_port: Some(18421),
                healthcheck_url: Some("http://127.0.0.1:18421/health".to_string()),
                sha256_expected: None,
                config_paths: vec![],
                log_paths: vec![],
            },
        )
        .unwrap();
        assert_eq!(saved.id, "tray-ping-worker");
        assert!(saved.is_tray);

        let tray_snap = commands::phase3::exec_tray_get_state(&state).unwrap();
        assert!(
            tray_snap
                .services
                .iter()
                .any(|s| s.id == "custom:tray-ping-worker"
                    && s.name == "Tray Ping Worker"
                    && s.port_summary == ":18421"),
            "Expected is_tray=true custom module in TrayStateSnapshot, got {:?}",
            tray_snap.services
        );

        let ctrl = commands::phase4::exec_services_control_custom_module(
            &state,
            "tray-ping-worker".to_string(),
            "start".to_string(),
        )
        .await
        .unwrap();
        assert_eq!(ctrl.exit_code, Some(0));

        assert!(commands::phase4::exec_services_delete_custom_module(
            &state,
            "tray-ping-worker".to_string()
        )
        .unwrap());
        assert!(commands::phase4::exec_services_list_custom_modules(&state)
            .unwrap()
            .is_empty());

        // 4. Embedded HTTP & FTP start -> status -> stop on ephemeral port 0
        let static_root = state.resolved_paths.projects_dir.join("static-demo");
        fs::create_dir_all(&static_root).unwrap();
        fs::write(static_root.join("index.html"), b"<h1>MyEnv HTTP</h1>").unwrap();

        let http_started = commands::phase4::exec_services_embedded_http_control(
            &state,
            "start".to_string(),
            Some(static_root.to_string_lossy().into_owned()),
            Some(0),
            Some(true),
        )
        .await
        .unwrap();
        assert!(http_started.running);
        assert!(http_started.port > 0);
        assert!(
            commands::phase4::exec_services_embedded_http_status(&state)
                .unwrap()
                .running
        );

        let http_stopped = commands::phase4::exec_services_embedded_http_control(
            &state,
            "stop".to_string(),
            None,
            None,
            None,
        )
        .await
        .unwrap();
        assert!(!http_stopped.running);

        let ftp_started = commands::phase4::exec_services_embedded_ftp_control(
            &state,
            "start".to_string(),
            Some(static_root.to_string_lossy().into_owned()),
            Some(0),
            Some(true),
        )
        .await
        .unwrap();
        assert!(ftp_started.running);
        assert!(ftp_started.read_only);
        assert!(
            commands::phase4::exec_services_embedded_ftp_status(&state)
                .unwrap()
                .running
        );

        let ftp_stopped = commands::phase4::exec_services_embedded_ftp_control(
            &state,
            "stop".to_string(),
            None,
            None,
            None,
        )
        .await
        .unwrap();
        assert!(!ftp_stopped.running);

        state.shutdown_all();
    }

    #[tokio::test]
    async fn phase4_domain_b_tunnels_exposure_guard_qr_and_dpapi_tokens() {
        use myenv_core::proxy_secrets::tunnel_token_secret_path;
        use myenv_services::site_orchestrator::{CreateSiteRequest, SiteType};

        let (_root_guard, state) = temp_app_state("myenv-p4-domain-b");

        let site_dir = state.resolved_paths.projects_dir.join("debug-shop");
        fs::create_dir_all(&site_dir).unwrap();
        fs::write(site_dir.join(".env"), "APP_NAME=Shop\nAPP_DEBUG=true\n").unwrap();

        let created = commands::phase3::exec_sites_create(
            &state,
            CreateSiteRequest {
                domain: "debug-shop.test".to_string(),
                root_path: site_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: None,
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap();

        // 1. Exposure check detects APP_DEBUG=true from site .env
        let exposure = commands::phase4::exec_network_check_site_exposure(
            &state,
            Some(created.site.id.clone()),
            "http://127.0.0.1:8080".to_string(),
        )
        .unwrap();
        assert!(exposure.app_debug_enabled);
        assert!(!exposure.blocked_database_port);
        assert_eq!(exposure.site_domain.as_deref(), Some("debug-shop.test"));

        // 2. Exposure check hard-blocks database port :3306
        let db_exposure = commands::phase4::exec_network_check_site_exposure(
            &state,
            None,
            "http://127.0.0.1:3306".to_string(),
        )
        .unwrap();
        assert!(db_exposure.blocked_database_port);
        assert!(db_exposure.blocked_reason.is_some());

        // 3. QR SVG generation enforces #0F1729 on #FFFFFF with quiet zone >= 4
        let qr = commands::phase4::exec_network_generate_qr_svg(
            "https://amber-breeze.trycloudflare.com".to_string(),
        )
        .unwrap();
        assert!(qr.svg_markup.contains("#0F1729"));
        assert!(qr.svg_markup.contains("#FFFFFF"));
        assert!(qr.quiet_zone_modules >= 4);

        // 4. DPAPI tunnel token never leaks plaintext to disk
        let token_secret = "cf_named_secret_token_2026_xyz";
        let token_info = commands::phase4::exec_network_save_tunnel_token(
            &state,
            "staging-tunnel".to_string(),
            token_secret.to_string(),
        )
        .unwrap();
        assert_eq!(token_info.profile_name, "staging-tunnel");
        assert!(token_info.stored_via_dpapi);

        let disk_blob = fs::read(
            tunnel_token_secret_path(&state.resolved_paths.data_dir, "staging-tunnel").unwrap(),
        )
        .unwrap();
        assert!(
            !disk_blob
                .windows(token_secret.len())
                .any(|w| w == token_secret.as_bytes()),
            "Tunnel DPAPI blob on disk must never contain plaintext token"
        );

        // 5. List & stop_all_tunnels work cleanly with 0 active tunnels
        assert!(commands::phase4::exec_network_list_tunnels(&state)
            .unwrap()
            .is_empty());
        assert_eq!(
            commands::phase4::exec_network_stop_all_tunnels(&state)
                .await
                .unwrap(),
            0
        );

        state.shutdown_all();
    }

    #[tokio::test]
    async fn phase4_domain_c_hosts_profiles_dns_toggle_and_nic_snapshot_recovery() {
        use myenv_core::hosts::{ManagedHostEntry, SaveHostsProfileRequest, SaveHostsRequest};
        use myenv_core::nic_dns::{save_dns_snapshot, NicDnsAdapter, NicDnsSnapshot};

        let (_root_guard, state) = temp_app_state("myenv-p4-domain-c");

        // 1. Hosts preview + atomic save on isolated temp hosts file (zero host OS mutation)
        let temp_hosts = state.resolved_paths.data_dir.join("test-hosts-file");
        fs::write(&temp_hosts, "# Keep comment\r\n127.0.0.1 localhost\r\n").unwrap();

        let preview = commands::phase4::exec_network_save_hosts_entries_at(
            temp_hosts.clone(),
            SaveHostsRequest {
                managed_entries: vec![ManagedHostEntry::new("127.0.0.1", "shop.test")],
                custom_entries: None,
                include_ipv6_loopback: true,
                write_hosts_enabled: false,
            },
        )
        .await
        .unwrap();
        assert!(!preview.applied);
        assert!(!preview.pending_elevation);
        assert_eq!(preview.managed_count, 2);

        let applied = commands::phase4::exec_network_save_hosts_entries_at(
            temp_hosts.clone(),
            SaveHostsRequest {
                managed_entries: vec![ManagedHostEntry::new("127.0.0.1", "shop.test")],
                custom_entries: None,
                include_ipv6_loopback: true,
                write_hosts_enabled: true,
            },
        )
        .await
        .unwrap();
        assert!(applied.applied);
        assert_eq!(applied.managed_count, 2);

        // 2. Hosts profiles save / list / delete
        let profile = commands::phase4::exec_network_save_hosts_profile(
            &state,
            SaveHostsProfileRequest {
                id: Some("client-stack".to_string()),
                name: "Client Stack".to_string(),
                description: "Local dev hosts".to_string(),
                managed_entries: vec![ManagedHostEntry::new("127.0.0.1", "api.test")],
                custom_entries: vec![ManagedHostEntry::new("127.0.0.1", "localhost")],
            },
        )
        .unwrap();
        assert_eq!(profile.id, "client-stack");
        assert_eq!(
            commands::phase4::exec_network_list_hosts_profiles(&state)
                .unwrap()
                .len(),
            1
        );
        assert!(commands::phase4::exec_network_delete_hosts_profile(
            &state,
            "client-stack".to_string()
        )
        .unwrap());
        assert!(commands::phase4::exec_network_list_hosts_profiles(&state)
            .unwrap()
            .is_empty());

        // 3. Embedded Local DNS toggle on ephemeral port 0 -> status -> stop -> NIC snapshot cleared
        let initial_dns = commands::phase4::exec_network_dns_status(&state).unwrap();
        assert!(!initial_dns.running);

        let started_dns = commands::phase4::exec_network_toggle_local_dns(
            &state,
            true,
            Some("test".to_string()),
            Some(0),
        )
        .await
        .unwrap();
        assert!(started_dns.running);
        assert!(started_dns.port > 0);
        assert!(started_dns.nic_snapshot_armed);
        assert!(nic_dns_snapshot_path(&state.resolved_paths.data_dir).is_file());

        let stopped_dns =
            commands::phase4::exec_network_toggle_local_dns(&state, false, None, None)
                .await
                .unwrap();
        assert!(!stopped_dns.running);
        assert!(!stopped_dns.nic_snapshot_armed);
        assert!(!nic_dns_snapshot_path(&state.resolved_paths.data_dir).exists());

        // 4. Crash-recovery check on AppState::new() clears a stale NIC DNS snapshot automatically
        let stale_snap_path = nic_dns_snapshot_path(&state.resolved_paths.data_dir);
        save_dns_snapshot(
            &stale_snap_path,
            &NicDnsSnapshot {
                adapters: vec![NicDnsAdapter {
                    interface_alias: "Ethernet".to_string(),
                    ipv4_servers: vec!["1.1.1.1".to_string()],
                    dhcp_enabled: true,
                }],
                captured_at_utc: "2026-12-11T00:00:00Z".to_string(),
            },
        )
        .unwrap();
        assert!(stale_snap_path.is_file());

        let recovered_state = AppState::new(state.resolved_paths.clone()).unwrap();
        assert!(
            !stale_snap_path.exists(),
            "AppState::new must detect and restore stale NIC DNS snapshot from prior crash"
        );
        recovered_state.shutdown_all();
        state.shutdown_all();
    }

    #[tokio::test]
    async fn phase4_domain_d_dpapi_proxy_latency_site_certs_export_ca_and_retrust() {
        use myenv_core::proxy_secrets::{
            proxy_auth_secret_path, SaveProxyConfigRequest, PROXY_PASSWORD_PLACEHOLDER,
        };
        use myenv_core::ssl::{ROOT_CA_CERT_FILENAME, ROOT_CA_KEY_FILENAME};

        let (_root_guard, state) = temp_app_state("myenv-p4-domain-d");

        // 1. DPAPI proxy save & get (never plaintext on disk, PowerShell uses placeholder)
        let saved_proxy = commands::phase4::exec_network_save_proxy_config(
            &state,
            SaveProxyConfigRequest {
                http_proxy_url: "http://proxy.internal.local:8080".to_string(),
                socks5_proxy_url: "socks5://127.0.0.1:1080".to_string(),
                no_proxy: "localhost,127.0.0.1,.test".to_string(),
                proxy_auth_enabled: true,
                username: Some("devuser".to_string()),
                password: Some("SuperSecretProxyPass#99".to_string()),
                clear_credentials: Some(false),
            },
        )
        .unwrap();
        assert!(saved_proxy.has_stored_credentials);
        assert!(saved_proxy.stored_via_dpapi);
        assert!(saved_proxy
            .powershell_snippet
            .contains(PROXY_PASSWORD_PLACEHOLDER));
        assert!(!saved_proxy
            .powershell_snippet
            .contains("SuperSecretProxyPass#99"));

        let loaded_proxy = commands::phase4::exec_network_get_proxy_config(&state).unwrap();
        assert_eq!(
            loaded_proxy.http_proxy_url,
            "http://proxy.internal.local:8080"
        );
        assert!(!loaded_proxy
            .powershell_snippet
            .contains("SuperSecretProxyPass#99"));

        let settings_text =
            fs::read_to_string(state.resolved_paths.data_dir.join("settings.json")).unwrap();
        assert!(!settings_text.contains("SuperSecretProxyPass#99"));
        let dpapi_blob = fs::read(proxy_auth_secret_path(&state.resolved_paths.data_dir)).unwrap();
        assert!(!dpapi_blob
            .windows("SuperSecretProxyPass#99".len())
            .any(|w| w == b"SuperSecretProxyPass#99"));

        // Clear proxy so direct loopback latency probe hits local EmbeddedHttpServer cleanly
        commands::phase4::exec_network_save_proxy_config(
            &state,
            SaveProxyConfigRequest {
                http_proxy_url: String::new(),
                socks5_proxy_url: String::new(),
                no_proxy: "localhost,127.0.0.1".to_string(),
                proxy_auth_enabled: false,
                username: None,
                password: None,
                clear_credentials: Some(true),
            },
        )
        .unwrap();

        // Reject arbitrary non-loopback plain HTTP latency probes (anti-SSRF)
        let bad_target = commands::phase4::exec_network_test_proxy_latency(
            &state,
            Some("http://169.254.169.254/latest/meta-data".to_string()),
        )
        .await
        .unwrap_err();
        assert_eq!(bad_target.code, ErrorCode::ErrConfigSyntaxInvalid);

        // Probe local loopback EmbeddedHttpServer on ephemeral port 0
        let probe_root = state.resolved_paths.projects_dir.join("probe-www");
        fs::create_dir_all(&probe_root).unwrap();
        fs::write(probe_root.join("index.html"), b"ok").unwrap();
        let http_st = commands::phase4::exec_services_embedded_http_control(
            &state,
            "start".to_string(),
            Some(probe_root.to_string_lossy().into_owned()),
            Some(0),
            Some(false),
        )
        .await
        .unwrap();
        let latency = commands::phase4::exec_network_test_proxy_latency(
            &state,
            Some(format!("http://127.0.0.1:{}/", http_st.port)),
        )
        .await
        .unwrap();
        assert!(latency.reachable);
        assert_eq!(latency.status_code, Some(200));
        let _ = commands::phase4::exec_services_embedded_http_control(
            &state,
            "stop".to_string(),
            None,
            None,
            None,
        )
        .await
        .unwrap();

        // 2. Site cert reissue & inventory
        let renewed = commands::phase4::exec_network_reissue_site_certs(
            &state,
            Some(vec!["shop.test".to_string(), "api.test".to_string()]),
        )
        .await
        .unwrap();
        assert_eq!(renewed.renewed_count, 2);
        assert!(renewed.failed_domains.is_empty());
        assert_eq!(renewed.certs.len(), 2);

        let listed_certs = commands::phase4::exec_network_list_site_certs(&state).unwrap();
        assert_eq!(listed_certs.len(), 2);

        // 3. Root CA export copies ONLY MyEnv-Root-CA.crt and NEVER MyEnv-Root-CA.key
        let export_dir = state.resolved_paths.data_dir.join("ca-export-out");
        let export = commands::phase4::exec_network_export_root_ca(
            &state,
            Some(export_dir.to_string_lossy().into_owned()),
        )
        .unwrap();
        assert!(export_dir.join(ROOT_CA_CERT_FILENAME).is_file());
        assert!(
            !export_dir.join(ROOT_CA_KEY_FILENAME).exists(),
            "Root CA private key must NEVER be exported"
        );
        assert_eq!(export.sha256_thumbprint.len(), 64);

        // 4. Retrust all runtimes builds combined CA bundle and losslessly patches managed php.ini
        let php_dir = state
            .resolved_paths
            .data_dir
            .join("services")
            .join("php")
            .join("8.4.5");
        fs::create_dir_all(&php_dir).unwrap();
        fs::write(
            php_dir.join("php.ini"),
            "; Keep user comment\r\n[PHP]\r\nmemory_limit = 512M\r\n",
        )
        .unwrap();

        let retrust = commands::phase4::exec_network_retrust_all_runtimes(&state)
            .await
            .unwrap();
        assert!(std::path::Path::new(&retrust.combined_bundle_path).is_file());
        assert!(retrust.matrix.root_ca_exists);
        assert_eq!(retrust.matrix.runtimes.len(), 6);
        assert!(retrust
            .updated_runtimes
            .contains(&"php_openssl_cafile".to_string()));

        let patched_php_ini = fs::read_to_string(php_dir.join("php.ini")).unwrap();
        assert!(patched_php_ini.contains("; Keep user comment"));
        assert!(patched_php_ini.contains("myenv-combined-ca-bundle.pem"));

        state.shutdown_all();
    }
}
