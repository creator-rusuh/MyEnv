pub mod acl;
pub mod auth;
pub mod dpapi;
pub mod executor;
pub mod lease;
pub mod pipe;
pub mod process_guard;
pub mod protocol;
pub mod win_security;

pub use acl::{validate_hosts_entries, validate_windows_service_name, AllowedRootsAcl};
pub use auth::{
    generate_nonce_128, sign_request, verify_signature, NonceReplayCache, RequestAuthenticator,
    SharedSecret, MAX_TIMESTAMP_SKEW_SECS,
};
pub use dpapi::{
    load_dpapi_secret, load_dpapi_secret_with_scope, protect_bytes, protect_bytes_with_scope,
    read_dpapi_oneshot_request, save_dpapi_secret, save_dpapi_secret_with_scope, unprotect_bytes,
    unprotect_bytes_with_scope, write_dpapi_oneshot_request, DpapiScope, DPAPI_ONESHOT_ENTROPY,
    DPAPI_SECRET_ENTROPY,
};
pub use executor::{HelperExecutionConfig, HelperExecutor, MAX_ROOT_CA_CERT_BYTES};
pub use lease::{
    ElevationLease, ElevationLeaseQueue, ElevationLeaseStatus, LeaseAcquireOutcome,
    QueuedLeaseTicket, DEFAULT_LEASE_TTL_SECS, MAX_CONCURRENT_LEASES,
};
pub use pipe::{
    probe_helper_status, probe_named_pipe_available, send_pipe_request, signal_pipe_shutdown,
    HelperStatus, NamedPipeServer, NamedPipeServerConfig, DEFAULT_PIPE_TIMEOUT_MS, MAX_FRAME_BYTES,
};
pub use process_guard::{
    inspect_live_process, kill_process_verified_live, validate_kill_target,
    verify_kill_target_live, KillTarget, ObservedProcess,
};
pub use protocol::{HelperRpcCommand, HostsEntry, RpcResponse, SignedRpcRequest, PROTOCOL_VERSION};
pub use win_security::{
    build_owner_only_sddl, current_process_sid, default_local_appdata_root,
    default_program_data_root, load_helper_provisioned_config, pipe_name_for_sid,
    reject_reparse_points_in_ancestry, reject_system_or_root_data_dir,
    save_helper_provisioned_config, sha256_sid_slug, user_config_path, user_secret_dir,
    validate_sid_syntax, HelperProvisionedConfig, SecurityDescriptorGuard, HELPER_CONFIG_FILENAME,
    HELPER_SECRET_FILENAME, LOCAL_SYSTEM_SID,
};

use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::paths::{guard_non_cloud_sync_dir, MyEnvPaths};
use myenv_core::{new_uuid_v4, utc_now};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const DEFAULT_WINDOWS_HOSTS_PATH: &str = r"C:\Windows\System32\drivers\etc\hosts";
const ONESHOT_NONCE_JOURNAL_FILENAME: &str = "oneshot-nonces.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConsumedOneshotNonce {
    nonce_hex: String,
    expires_at_utc: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OneshotNonceJournal {
    entries: Vec<ConsumedOneshotNonce>,
}

/// Resolves the validated target user SID for `--helper --daemon`.
///
/// - When `--target-sid <SID>` is explicitly provided, validates its syntax and rejects
///   `S-1-5-18` (LOCAL SYSTEM).
/// - When omitted and running under `S-1-5-18` (LOCAL SYSTEM), FAILS CLOSED with
///   [`ErrorCode::ErrConfigSyntaxInvalid`] so the elevated service never binds its Named Pipe
///   or secret directory to SYSTEM itself.
pub fn resolve_daemon_target_sid(
    process_sid: &str,
    target_sid: Option<&str>,
) -> MyEnvResult<String> {
    validate_sid_syntax(process_sid)?;
    match target_sid {
        Some(raw) => {
            let trimmed = raw.trim();
            validate_sid_syntax(trimmed)?;
            if trimmed == LOCAL_SYSTEM_SID {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Helper daemon --target-sid cannot be LOCAL SYSTEM (S-1-5-18); specify an interactive user SID",
                ));
            }
            Ok(trimmed.to_string())
        }
        None => {
            if process_sid == LOCAL_SYSTEM_SID {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Helper daemon running under LOCAL SYSTEM (S-1-5-18) requires explicit --target-sid <SID>",
                )
                .with_hint(
                    "Invoke myenv.exe --helper --daemon --target-sid <USER_SID> from the scheduled task.",
                ));
            }
            Ok(process_sid.to_string())
        }
    }
}

/// Entrypoint invoked by `myenv.exe --helper --daemon [--target-sid <SID>]` before Tauri/WebView2
/// initializes.
///
/// Loads `HelperProvisionedConfig` and the DPAPI shared secret strictly from the Win32 Known
/// Folder `<FOLDERID_ProgramData>\MyEnv\Helper\users\<sha256(target_sid)>` (never trusting
/// mutable environment variables or user-writable `bootstrap.json`), returning
/// [`ErrorCode::ErrHelperRequired`] cleanly if not yet provisioned without mutating disk.
pub fn run_daemon(target_sid: Option<String>) -> MyEnvResult<i32> {
    let process_sid = current_process_sid()?;
    let effective_sid = resolve_daemon_target_sid(&process_sid, target_sid.as_deref())?;
    let program_data_root = default_program_data_root()?;

    let provisioned = load_helper_provisioned_config(&program_data_root, &effective_sid)?
        .ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "Helper daemon provisioned config not found at '{}'",
                    user_config_path(&program_data_root, &effective_sid).display()
                ),
            )
            .with_hint(
                "Install or provision the Persistent Per-SID Helper Daemon before starting --daemon mode.",
            )
        })?;

    let hosts_path = PathBuf::from(DEFAULT_WINDOWS_HOSTS_PATH);
    let shutdown = Arc::new(AtomicBool::new(false));
    let _ = run_daemon_with_roots(
        &program_data_root,
        &provisioned.managed_data_dir,
        hosts_path,
        Some(&effective_sid),
        provisioned.expected_client_exe,
        true,
        None,
        shutdown,
    )?;
    Ok(0)
}

/// Testable helper daemon runner accepting explicit root paths, optional target user SID,
/// optional expected client executable, and shutdown controls.
#[allow(clippy::too_many_arguments)]
pub fn run_daemon_with_roots(
    program_data_root: &Path,
    data_dir: &Path,
    hosts_path: PathBuf,
    target_sid: Option<&str>,
    expected_client_exe: Option<PathBuf>,
    allow_live_os_mutations: bool,
    max_requests: Option<usize>,
    shutdown: Arc<AtomicBool>,
) -> MyEnvResult<usize> {
    reject_system_or_root_data_dir(data_dir)?;
    reject_reparse_points_in_ancestry(data_dir)?;
    guard_non_cloud_sync_dir(data_dir)?;

    let process_sid = current_process_sid()?;
    let effective_sid = resolve_daemon_target_sid(&process_sid, target_sid)?;
    let secret_dir = user_secret_dir(program_data_root, &effective_sid);
    let secret_path = secret_dir.join(HELPER_SECRET_FILENAME);

    if !secret_path.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!(
                "Helper daemon DPAPI secret is not provisioned at '{}'",
                secret_path.display()
            ),
        )
        .with_hint(
            "Install or provision the Persistent Per-SID Helper Daemon before starting --daemon mode.",
        ));
    }

    reject_reparse_points_in_ancestry(&secret_path)?;
    let secret = load_dpapi_secret(&secret_path)?;
    let pipe_name = pipe_name_for_sid(&effective_sid);
    let allowed_roots = AllowedRootsAcl::new(
        hosts_path.clone(),
        data_dir.to_path_buf(),
        secret_dir,
    );
    let execution = HelperExecutionConfig::new(
        hosts_path,
        allowed_roots,
        effective_sid.clone(),
        allow_live_os_mutations,
    );

    let mut server = NamedPipeServer::bind(NamedPipeServerConfig {
        pipe_name,
        owner_sid: effective_sid,
        secret,
        execution,
        expected_client_exe,
        max_requests,
        shutdown,
    })?;
    server.serve()
}

/// Entrypoint invoked by `myenv.exe --helper --oneshot --request-file <path>` under UAC elevation.
/// Rejects missing files, unsafe syntax, or reparse points with [`ErrorCode::ErrPathOutsideAllowlist`],
/// resolves `managed_data_dir` strictly from `HelperProvisionedConfig` or Win32
/// `SHGetKnownFolderPath(&FOLDERID_LocalAppData)\MyEnv` (never `bootstrap.json` or `%LOCALAPPDATA%`),
/// decrypts and consumes the DPAPI [`SignedRpcRequest`], verifies live SID + HMAC-SHA256 +
/// timestamp + persistent cross-invocation nonce journal, and dispatches through [`HelperExecutor`].
pub fn run_oneshot(request_file: &Path) -> MyEnvResult<i32> {
    reject_reparse_points_in_ancestry(request_file)?;
    if !request_file.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Helper oneshot request file not found: {}",
                request_file.display()
            ),
        ));
    }

    let program_data_root = default_program_data_root()?;
    let live_sid = current_process_sid()?;

    let data_dir = match load_helper_provisioned_config(&program_data_root, &live_sid)? {
        Some(cfg) => cfg.managed_data_dir,
        None => {
            let fallback = default_local_appdata_root()?.join("MyEnv");
            reject_system_or_root_data_dir(&fallback)?;
            reject_reparse_points_in_ancestry(&fallback)?;
            guard_non_cloud_sync_dir(&fallback)?;
            fallback
        }
    };
    let hosts_path = PathBuf::from(DEFAULT_WINDOWS_HOSTS_PATH);

    let response = run_oneshot_with_roots(
        request_file,
        &program_data_root,
        &data_dir,
        hosts_path,
        true,
    )?;

    if response.ok {
        Ok(0)
    } else {
        Err(response.error.unwrap_or_else(|| {
            MyEnvError::internal("Helper oneshot command failed without structured error")
        }))
    }
}

/// Executes a DPAPI-protected one-shot request using explicit root directories (used by both
/// [`run_oneshot`] and isolated tests that never touch real `%ProgramData%` or Windows `hosts`).
pub fn run_oneshot_with_roots(
    request_file: &Path,
    program_data_root: &Path,
    data_dir: &Path,
    hosts_path: PathBuf,
    allow_live_os_mutations: bool,
) -> MyEnvResult<RpcResponse> {
    reject_reparse_points_in_ancestry(request_file)?;
    if !request_file.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Helper oneshot request file not found: {}",
                request_file.display()
            ),
        ));
    }
    reject_system_or_root_data_dir(data_dir)?;
    reject_reparse_points_in_ancestry(data_dir)?;
    guard_non_cloud_sync_dir(data_dir)?;

    let current_sid = current_process_sid()?;
    let secret_dir = user_secret_dir(program_data_root, &current_sid);
    let secret_path = locate_provisioned_secret(&secret_dir, data_dir)?;
    let secret = load_dpapi_secret(&secret_path)?;

    let allowed_roots = AllowedRootsAcl::new(
        hosts_path.clone(),
        data_dir.to_path_buf(),
        secret_dir,
    );
    let execution = HelperExecutionConfig::new(
        hosts_path,
        allowed_roots,
        current_sid,
        allow_live_os_mutations,
    );

    run_oneshot_with_secret(request_file, &secret, execution)
}

/// Executes a DPAPI-protected one-shot request file with an explicit [`SharedSecret`] and
/// [`HelperExecutionConfig`], enforcing immediate single-use deletion of `request_file` and
/// cross-invocation replay protection via `<secret_dir>\oneshot-nonces.json`.
pub fn run_oneshot_with_secret(
    request_file: &Path,
    secret: &SharedSecret,
    execution: HelperExecutionConfig,
) -> MyEnvResult<RpcResponse> {
    reject_reparse_points_in_ancestry(request_file)?;
    if !request_file.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Helper oneshot request file not found: {}",
                request_file.display()
            ),
        ));
    }

    // Read & decrypt request, then immediately delete the single-use `.dpapi` request file.
    let read_res = read_dpapi_oneshot_request(request_file);
    let _ = fs::remove_file(request_file);
    let request = read_res?;

    let live_sid = current_process_sid()?;
    let now_utc = utc_now().timestamp();

    let mut authenticator =
        RequestAuthenticator::new(secret.clone(), execution.expected_sid.clone());
    authenticator.authenticate(&request, &live_sid, now_utc)?;

    // Record consumed nonce in persistent helper-owned journal ONLY after HMAC/SID/skew pass
    // (defeats cache-poisoning DoS while preventing replaying copied `.dpapi` files across calls).
    check_and_record_oneshot_nonce(
        &execution.allowed_roots.helper_install_root,
        &request.nonce_hex,
        now_utc,
    )?;

    let executor = HelperExecutor::new(execution);
    Ok(executor.execute(&request.command, &live_sid))
}

fn check_and_record_oneshot_nonce(
    secret_dir: &Path,
    nonce_hex: &str,
    now_utc: i64,
) -> MyEnvResult<()> {
    let journal_path = secret_dir.join(ONESHOT_NONCE_JOURNAL_FILENAME);
    reject_reparse_points_in_ancestry(&journal_path)?;

    let mut journal = if journal_path.is_file() {
        let raw = fs::read_to_string(&journal_path).map_err(|e| {
            MyEnvError::from_io(
                format!(
                    "Failed reading oneshot nonce replay journal {}",
                    journal_path.display()
                ),
                e,
            )
        })?;
        serde_json::from_str::<OneshotNonceJournal>(&raw).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "Corrupted oneshot nonce replay journal '{}': {e}",
                    journal_path.display()
                ),
            )
        })?
    } else {
        OneshotNonceJournal::default()
    };

    // Prune expired entries past the 2 * MAX_TIMESTAMP_SKEW_SECS retention window.
    journal.entries.retain(|entry| entry.expires_at_utc > now_utc);

    let normalized = nonce_hex.to_ascii_lowercase();
    if journal
        .entries
        .iter()
        .any(|entry| entry.nonce_hex.eq_ignore_ascii_case(&normalized))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Helper oneshot replay detected: nonce has already been consumed across invocations",
        ));
    }

    let retention_secs = MAX_TIMESTAMP_SKEW_SECS.saturating_mul(2);
    journal.entries.push(ConsumedOneshotNonce {
        nonce_hex: normalized,
        expires_at_utc: now_utc.saturating_add(retention_secs),
    });

    fs::create_dir_all(secret_dir).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed creating helper nonce journal directory {}",
                secret_dir.display()
            ),
            e,
        )
    })?;
    reject_reparse_points_in_ancestry(secret_dir)?;

    let serialized = serde_json::to_string_pretty(&journal)?;
    let tmp_path = secret_dir.join(format!(
        ".{ONESHOT_NONCE_JOURNAL_FILENAME}.{}.tmp",
        new_uuid_v4()
    ));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(serialized.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!(
                "Failed writing temp oneshot nonce journal {}",
                tmp_path.display()
            ),
            err,
        ));
    }

    if let Err(rename_err) = fs::rename(&tmp_path, &journal_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!(
                "Failed atomically replacing oneshot nonce journal {}",
                journal_path.display()
            ),
            rename_err,
        ));
    }

    Ok(())
}

fn locate_provisioned_secret(secret_dir: &Path, data_dir: &Path) -> MyEnvResult<PathBuf> {
    let per_sid_path = secret_dir.join(HELPER_SECRET_FILENAME);
    if per_sid_path.is_file() {
        return Ok(per_sid_path);
    }

    let data_dir_secret = MyEnvPaths::new(data_dir.to_path_buf(), data_dir.to_path_buf())
        .helper_secret_file();
    if data_dir_secret.is_file() {
        return Ok(data_dir_secret);
    }

    Err(MyEnvError::new(
        ErrorCode::ErrHelperRequired,
        format!(
            "Helper DPAPI shared secret not found at '{}' or '{}'",
            per_sid_path.display(),
            data_dir_secret.display()
        ),
    )
    .with_hint("Provision helper-secret.dpapi before invoking --helper --oneshot."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::new_uuid_v4;
    use std::fs;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolve_daemon_target_sid_fails_closed_for_system_without_target_sid() {
        // LOCAL SYSTEM (S-1-5-18) without --target-sid MUST fail closed with ErrConfigSyntaxInvalid
        let err = resolve_daemon_target_sid(LOCAL_SYSTEM_SID, None).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // Explicit --target-sid S-1-5-18 MUST also be rejected
        let err_sys =
            resolve_daemon_target_sid(LOCAL_SYSTEM_SID, Some(LOCAL_SYSTEM_SID)).unwrap_err();
        assert_eq!(err_sys.code, ErrorCode::ErrConfigSyntaxInvalid);

        // LOCAL SYSTEM with valid user --target-sid binds to the target user SID (not SYSTEM)
        let user_sid = "S-1-5-21-1001-2002-3003-1001";
        let resolved = resolve_daemon_target_sid(LOCAL_SYSTEM_SID, Some(user_sid)).unwrap();
        assert_eq!(resolved, user_sid);

        // Interactive user without --target-sid binds to own SID
        assert_eq!(resolve_daemon_target_sid(user_sid, None).unwrap(), user_sid);

        // Malformed --target-sid rejected
        let bad = resolve_daemon_target_sid(user_sid, Some("S-1-5-21-bad)(A;;GA;;;WD"))
            .unwrap_err();
        assert_eq!(bad.code, ErrorCode::ErrConfigSyntaxInvalid);
    }

    #[test]
    fn run_oneshot_executes_dpapi_signed_ping_deletes_file_and_rejects_cross_invocation_replay() {
        // 1. Missing file rejected directly by public `run_oneshot` with ERR_PATH_OUTSIDE_ALLOWLIST
        let missing = std::env::temp_dir().join(format!("myenv-missing-{}.dpapi", new_uuid_v4()));
        let missing_err = run_oneshot(&missing).unwrap_err();
        assert_eq!(missing_err.code, ErrorCode::ErrPathOutsideAllowlist);

        // 2. Real DPAPI-protected signed Ping executes cleanly in isolated temp roots
        let temp_root = TempDirGuard(
            std::env::temp_dir().join(format!("myenv-oneshot-test-{}", new_uuid_v4())),
        );
        let prog_data = temp_root.0.join("ProgramData");
        let data_dir = temp_root.0.join("DataDir");
        let hosts_path = temp_root.0.join("hosts");
        fs::create_dir_all(&prog_data).unwrap();
        fs::create_dir_all(&data_dir).unwrap();
        fs::write(&hosts_path, "127.0.0.1 localhost\r\n").unwrap();

        let live_sid = current_process_sid().expect("current_process_sid should succeed");
        let secret = SharedSecret::generate();
        let secret_path = user_secret_dir(&prog_data, &live_sid).join(HELPER_SECRET_FILENAME);
        save_dpapi_secret(&secret_path, &secret).unwrap();

        let ping_req = sign_request(
            &secret,
            utc_now().timestamp(),
            generate_nonce_128(),
            live_sid.clone(),
            HelperRpcCommand::Ping,
        )
        .unwrap();
        let req_path = temp_root.0.join("ping-request.dpapi");
        let req_copy_path = temp_root.0.join("ping-request-copy.dpapi");
        write_dpapi_oneshot_request(&req_path, &ping_req).unwrap();
        // Copy the exact DPAPI blob to simulate an attacker saving & replaying across invocations
        fs::copy(&req_path, &req_copy_path).unwrap();

        let resp =
            run_oneshot_with_roots(&req_path, &prog_data, &data_dir, hosts_path.clone(), false)
                .expect("DPAPI signed Ping oneshot should succeed");
        assert!(resp.ok, "Expected Ping ok=true, got {resp:?}");
        let data = resp.data.as_ref().unwrap();
        assert_eq!(data["pong"], true);
        assert_eq!(data["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(data["peerSid"], live_sid);

        // Request file MUST be deleted immediately after reading
        assert!(
            !req_path.exists(),
            "Oneshot request file should be deleted immediately after reading"
        );

        // Cross-invocation replay of the copied `.dpapi` request MUST be rejected by persistent journal
        let replay_err = run_oneshot_with_roots(
            &req_copy_path,
            &prog_data,
            &data_dir,
            hosts_path.clone(),
            false,
        )
        .unwrap_err();
        assert_eq!(replay_err.code, ErrorCode::ErrHelperRequired);
        assert!(
            replay_err.message.contains("replay"),
            "Expected replay error, got '{}'",
            replay_err.message
        );
        assert!(
            !req_copy_path.exists(),
            "Replayed oneshot request file must also be deleted after reading"
        );

        // 3. Tampered signature inside a valid DPAPI envelope is rejected
        let mut forged = ping_req;
        forged.nonce_hex = generate_nonce_128();
        forged.signature_hex = "a".repeat(64);
        let forged_path = temp_root.0.join("forged-request.dpapi");
        write_dpapi_oneshot_request(&forged_path, &forged).unwrap();
        let forged_err =
            run_oneshot_with_roots(&forged_path, &prog_data, &data_dir, hosts_path, false)
                .unwrap_err();
        assert_eq!(forged_err.code, ErrorCode::ErrHelperRequired);
        assert!(!forged_path.exists());
    }

    #[test]
    fn run_daemon_with_unprovisioned_root_fails_cleanly_without_creating_dirs() {
        let temp_root = TempDirGuard(
            std::env::temp_dir().join(format!("myenv-daemon-unprov-{}", new_uuid_v4())),
        );
        let prog_data = temp_root.0.join("ProgramData");
        let data_dir = temp_root.0.join("DataDir");
        let hosts_path = temp_root.0.join("hosts");
        fs::create_dir_all(&prog_data).unwrap();
        fs::create_dir_all(&data_dir).unwrap();

        let err = run_daemon_with_roots(
            &prog_data,
            &data_dir,
            hosts_path,
            None,
            None,
            false,
            Some(1),
            Arc::new(AtomicBool::new(false)),
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrHelperRequired);
        // Must NOT have mutated or created `%ProgramData%\MyEnv`
        assert!(!prog_data.join("MyEnv").exists());
    }

    #[test]
    fn run_daemon_rejects_system_or_root_data_dir() {
        let temp_root = TempDirGuard(
            std::env::temp_dir().join(format!("myenv-daemon-sysdir-{}", new_uuid_v4())),
        );
        let prog_data = temp_root.0.join("ProgramData");
        let hosts_path = temp_root.0.join("hosts");
        fs::create_dir_all(&prog_data).unwrap();

        for forbidden_dir in [Path::new(r"C:\"), Path::new(r"C:\Windows\System32")] {
            let err = run_daemon_with_roots(
                &prog_data,
                forbidden_dir,
                hosts_path.clone(),
                None,
                None,
                false,
                Some(1),
                Arc::new(AtomicBool::new(false)),
            )
            .unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrPathOutsideAllowlist);
        }
    }
}
