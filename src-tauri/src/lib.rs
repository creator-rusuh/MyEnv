pub mod commands;
pub mod pty_manager;

use crate::pty_manager::PtyManager;
use myenv_core::dispatch::has_portable_flag;
use myenv_core::error::MyEnvResult;
use myenv_core::paths::{resolve_current_data_dir, ResolvedDataDir};
use myenv_core::ssl::SslManager;
use myenv_services::port_registry::GlobalPortRegistry;
use myenv_services::service_manager::ServiceManager;
use myenv_services::supervisor::ProcessSupervisor;
use std::sync::Mutex;
use tauri::Manager;

/// Shared Phase 1 & Phase 2 application state registered in Tauri v2 managed state.
pub struct AppState {
    pub resolved_paths: ResolvedDataDir,
    pub port_registry: Mutex<GlobalPortRegistry>,
    pub process_supervisor: Mutex<ProcessSupervisor>,
    pub service_manager: ServiceManager,
    pub pty_manager: PtyManager,
    pub ssl_manager: SslManager,
}

impl AppState {
    pub fn new(resolved_paths: ResolvedDataDir) -> MyEnvResult<Self> {
        let supervisor = ProcessSupervisor::new()?;
        let service_manager = ServiceManager::for_data_dir(&resolved_paths.data_dir)?;
        let pty_manager = PtyManager::new(
            resolved_paths.projects_dir.clone(),
            resolved_paths.data_dir.clone(),
        );
        Ok(Self {
            resolved_paths,
            port_registry: Mutex::new(GlobalPortRegistry::with_v1_defaults()),
            process_supervisor: Mutex::new(supervisor),
            service_manager,
            pty_manager,
            ssl_manager: SslManager::new(),
        })
    }

    /// Cleanly terminates all active ConPTY sessions and supervised service child processes
    /// so zero orphan processes survive desktop app exit.
    pub fn shutdown_all(&self) {
        self.pty_manager.kill_all();
        if let Ok(mut supervisor) = self.process_supervisor.lock() {
            supervisor.stop_all();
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
            // Phase 2 commands (16 — total 30 registered IPC commands)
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
        let conflicts =
            commands::phase2::exec_services_diagnose_conflicts(&state, None)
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
        assert_eq!(patch_json["changedKeys"], serde_json::json!(["memory_limit"]));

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
        assert_eq!(uninstalled_apache_err.code, ErrorCode::ErrProcessStartFailed);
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
        let nginx_base = "worker_processes auto;\r\nevents {\r\n    worker_connections 1024;\r\n}\r\n";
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
        let near_cap = format!("{prefix}{}", "x".repeat(MAX_CONFIG_RAW_BYTES - prefix.len()));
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
}
