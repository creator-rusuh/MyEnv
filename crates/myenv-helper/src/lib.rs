pub mod acl;
pub mod auth;
pub mod process_guard;
pub mod protocol;

pub use acl::{validate_hosts_entries, validate_windows_service_name, AllowedRootsAcl};
pub use auth::{
    generate_nonce_128, sign_request, verify_signature, NonceReplayCache, RequestAuthenticator,
    SharedSecret, MAX_TIMESTAMP_SKEW_SECS,
};
pub use process_guard::{validate_kill_target, KillTarget, ObservedProcess};
pub use protocol::{HelperRpcCommand, HostsEntry, RpcResponse, SignedRpcRequest, PROTOCOL_VERSION};

use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use std::path::Path;

/// Entrypoint invoked by `myenv.exe --helper --daemon` before Tauri/WebView2 initializes.
/// Phase 1 binds the Win32 Per-SID Named Pipe server (`\\.\pipe\MyEnv.Helper.<id>`).
pub fn run_daemon() -> MyEnvResult<i32> {
    Err(MyEnvError::new(
        ErrorCode::ErrHelperRequired,
        "Helper Named Pipe daemon transport is scheduled for Phase 1; security contracts are active.",
    ))
}

/// Entrypoint invoked by `myenv.exe --helper --oneshot --request-file <path>` under UAC elevation.
pub fn run_oneshot(request_file: &Path) -> MyEnvResult<i32> {
    if !request_file.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Helper oneshot request file not found: {}", request_file.display()),
        ));
    }
    Err(MyEnvError::new(
        ErrorCode::ErrHelperRequired,
        "Helper oneshot DPAPI request executor is scheduled for Phase 1; security contracts are active.",
    ))
}
