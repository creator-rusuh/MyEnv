pub mod commands;

use myenv_core::dispatch::has_portable_flag;
use myenv_core::error::MyEnvResult;
use myenv_core::paths::{resolve_current_data_dir, ResolvedDataDir};
use myenv_core::ssl::SslManager;
use myenv_services::port_registry::GlobalPortRegistry;
use myenv_services::supervisor::ProcessSupervisor;
use std::sync::Mutex;

/// Shared Phase 1 application state registered in Tauri v2 managed state.
pub struct AppState {
    pub resolved_paths: ResolvedDataDir,
    pub port_registry: Mutex<GlobalPortRegistry>,
    pub process_supervisor: Mutex<ProcessSupervisor>,
    pub ssl_manager: SslManager,
}

impl AppState {
    pub fn new(resolved_paths: ResolvedDataDir) -> MyEnvResult<Self> {
        let supervisor = ProcessSupervisor::new()?;
        Ok(Self {
            resolved_paths,
            port_registry: Mutex::new(GlobalPortRegistry::with_v1_defaults()),
            process_supervisor: Mutex::new(supervisor),
            ssl_manager: SslManager::new(),
        })
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let portable_flag = has_portable_flag(std::env::args());
    let resolved_paths = resolve_current_data_dir(portable_flag)
        .expect("Failed to resolve MyEnv DataDir (ensure it is not inside a cloud-sync folder)");

    let app_state = AppState::new(resolved_paths)
        .expect("Failed to initialize MyEnv ProcessSupervisor and application state");

    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running MyEnv Tauri application");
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
}
