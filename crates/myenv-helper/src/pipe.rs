use crate::auth::{RequestAuthenticator, SharedSecret};
use crate::executor::{HelperExecutionConfig, HelperExecutor};
use crate::protocol::{RpcResponse, SignedRpcRequest};
use crate::win_security::{
    current_process_sid, pipe_name_for_sid, reject_reparse_points_in_ancestry, user_secret_dir,
    HELPER_SECRET_FILENAME,
};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Strict upper bound on a single length-prefixed Named Pipe JSON frame (1 MiB)
/// to prevent memory-exhaustion DoS.
pub const MAX_FRAME_BYTES: usize = 1_048_576;

/// Default Named Pipe kernel buffer size (64 KiB).
pub const PIPE_BUFFER_SIZE: u32 = 65_536;

/// Default client connection / busy wait timeout in milliseconds.
pub const DEFAULT_PIPE_TIMEOUT_MS: u32 = 5_000;

/// Non-blocking health snapshot of the local Per-SID Helper Daemon for UI / Tauri IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperStatus {
    pub daemon_running: bool,
    pub pipe_name: String,
    pub current_sid: String,
    pub secret_configured: bool,
    pub mode_summary: String,
}

/// Configuration for binding a [`NamedPipeServer`] instance.
#[derive(Debug)]
pub struct NamedPipeServerConfig {
    pub pipe_name: String,
    pub owner_sid: String,
    pub secret: SharedSecret,
    pub execution: HelperExecutionConfig,
    /// Optional canonical client binary path verified via `GetNamedPipeClientProcessId` +
    /// `QueryFullProcessImageNameW` on every accepted Named Pipe turn.
    pub expected_client_exe: Option<PathBuf>,
    pub max_requests: Option<usize>,
    pub shutdown: Arc<AtomicBool>,
}

fn validate_pipe_name(pipe_name: &str) -> MyEnvResult<()> {
    if !pipe_name.starts_with(r"\\.\pipe\") || pipe_name.len() <= r"\\.\pipe\".len() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Named Pipe path must start with '\\\\.\\pipe\\', got '{pipe_name}'"),
        ));
    }
    if pipe_name.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Named Pipe path must not contain NUL characters",
        ));
    }
    Ok(())
}

/// Queries helper daemon health using a non-blocking `WaitNamedPipeW(..., 50)` probe and
/// inspects whether `<program_data_root>\MyEnv\Helper\users\<sha256(SID)>\helper-secret.dpapi`
/// is provisioned. Never mutates disk or starts processes.
pub fn probe_helper_status(program_data_root: &Path) -> HelperStatus {
    let current_sid = current_process_sid().unwrap_or_default();
    let pipe_name = if current_sid.is_empty() {
        String::new()
    } else {
        pipe_name_for_sid(&current_sid)
    };

    let secret_configured = if current_sid.is_empty() {
        false
    } else {
        let secret_path =
            user_secret_dir(program_data_root, &current_sid).join(HELPER_SECRET_FILENAME);
        secret_path.is_file() && reject_reparse_points_in_ancestry(&secret_path).is_ok()
    };

    let daemon_running = !pipe_name.is_empty() && probe_named_pipe_available(&pipe_name, 50);

    let mode_summary = match (daemon_running, secret_configured) {
        (true, true) => "Persistent Per-SID Helper Daemon active".to_string(),
        (true, false) => "Helper Daemon pipe reachable (secret provisioning required)".to_string(),
        (false, true) => "On-Demand UAC (helper secret provisioned, daemon stopped)".to_string(),
        (false, false) => "On-Demand UAC (helper daemon not installed)".to_string(),
    };

    HelperStatus {
        daemon_running,
        pipe_name,
        current_sid,
        secret_configured,
        mode_summary,
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::win_security::{
        build_owner_only_sddl, to_wide_null, token_user_sid, HandleGuard, SecurityDescriptorGuard,
    };
    use myenv_core::utc_now;
    use serde_json::Value;
    use std::marker::PhantomData;
    use std::ptr;
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{
        GetLastError, ERROR_BROKEN_PIPE, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_DATA, ERROR_PIPE_BUSY,
        ERROR_PIPE_CONNECTED, ERROR_SEM_TIMEOUT, GENERIC_READ, GENERIC_WRITE, HANDLE,
        INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::{RevertToSelf, TOKEN_QUERY};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FlushFileBuffers, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL,
        FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION,
        SECURITY_SQOS_PRESENT,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
        ImpersonateNamedPipeClient, WaitNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
        PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, OpenProcess, OpenThreadToken, QueryFullProcessImageNameW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// Thread-bound RAII guard that guarantees `RevertToSelf()` after `ImpersonateNamedPipeClient`.
    struct PipeImpersonationGuard {
        active: bool,
        _not_send: PhantomData<*mut ()>,
    }

    impl PipeImpersonationGuard {
        fn impersonate(pipe: HANDLE) -> MyEnvResult<Self> {
            // SAFETY: Must only be called after reading at least one byte from `pipe`.
            let ok = unsafe { ImpersonateNamedPipeClient(pipe) };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    format!("ImpersonateNamedPipeClient failed (Win32 error {err})"),
                )
                .with_detail("win32_error", Value::from(err)));
            }
            Ok(Self {
                active: true,
                _not_send: PhantomData,
            })
        }
    }

    impl Drop for PipeImpersonationGuard {
        fn drop(&mut self) {
            if self.active {
                // SAFETY: Reverts current thread back to server security context unconditionally.
                // If Win32 fails to revert impersonation, fail closed immediately via abort()
                // rather than continuing with a poisoned thread token.
                if unsafe { RevertToSelf() } == 0 {
                    std::process::abort();
                }
                self.active = false;
            }
        }
    }

    /// RAII guard ensuring `DisconnectNamedPipe` always runs at the end of a client turn.
    struct PipeDisconnectGuard {
        pipe: HANDLE,
    }

    impl Drop for PipeDisconnectGuard {
        fn drop(&mut self) {
            // SAFETY: `self.pipe` is a valid server Named Pipe handle. Do NOT call blocking
            // `FlushFileBuffers` here (already flushed on valid responses in `write_frame`),
            // preventing a stalled peer from wedging the server on disconnect.
            unsafe {
                let _ = DisconnectNamedPipe(self.pipe);
            }
        }
    }

    /// Queries the full executable image path of the connected Named Pipe client process via
    /// `GetNamedPipeClientProcessId` + `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` +
    /// `QueryFullProcessImageNameW`.
    pub fn get_named_pipe_client_exe(pipe_handle: HANDLE) -> MyEnvResult<PathBuf> {
        let mut client_pid: u32 = 0;
        // SAFETY: `pipe_handle` is a connected server-side Named Pipe handle.
        let ok = unsafe { GetNamedPipeClientProcessId(pipe_handle, &mut client_pid) };
        if ok == 0 || client_pid == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("GetNamedPipeClientProcessId failed (Win32 error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }

        // SAFETY: Query-only open of client process to inspect its canonical executable image path.
        let raw_proc = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, client_pid) };
        if raw_proc.is_null() {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "OpenProcess(QUERY_LIMITED) failed for Named Pipe client PID {client_pid} (Win32 error {err})"
                ),
            )
            .with_detail("client_pid", Value::from(client_pid))
            .with_detail("win32_error", Value::from(err)));
        }
        let proc_guard = HandleGuard::new(raw_proc)?;

        let mut capacity: usize = 1024;
        loop {
            let mut buf: Vec<u16> = vec![0; capacity];
            let mut len = u32::try_from(buf.len())
                .map_err(|_| MyEnvError::internal("Client image path buffer overflowed u32"))?;
            // SAFETY: `proc_guard` holds `PROCESS_QUERY_LIMITED_INFORMATION` and `buf` has `len` slots.
            let q_ok = unsafe {
                QueryFullProcessImageNameW(proc_guard.raw(), 0, buf.as_mut_ptr(), &mut len)
            };
            if q_ok != 0 {
                let full_path = String::from_utf16_lossy(&buf[..len as usize]);
                if full_path.trim().is_empty() {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrHelperRequired,
                        format!(
                            "QueryFullProcessImageNameW returned empty image path for client PID {client_pid}"
                        ),
                    ));
                }
                return Ok(PathBuf::from(full_path));
            }
            let err = unsafe { GetLastError() };
            if err == ERROR_INSUFFICIENT_BUFFER && capacity < 32_768 {
                capacity *= 2;
                continue;
            }
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "QueryFullProcessImageNameW failed for Named Pipe client PID {client_pid} (Win32 error {err})"
                ),
            )
            .with_detail("client_pid", Value::from(client_pid))
            .with_detail("win32_error", Value::from(err)));
        }
    }

    fn verify_client_exe_matches(actual: &Path, expected: &Path) -> MyEnvResult<()> {
        let canon_actual = std::fs::canonicalize(actual).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "Failed canonicalizing Named Pipe client executable '{}': {e}",
                    actual.display()
                ),
            )
        })?;
        let canon_expected = std::fs::canonicalize(expected).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "Failed canonicalizing expected client executable '{}': {e}",
                    expected.display()
                ),
            )
        })?;

        if !canon_actual
            .to_string_lossy()
            .eq_ignore_ascii_case(&canon_expected.to_string_lossy())
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "Unauthorized Named Pipe client executable '{}': does not match expected helper client",
                    actual.display()
                ),
            ));
        }

        Ok(())
    }

    /// Reads the live Windows peer SID of the connected Named Pipe client via
    /// `ImpersonateNamedPipeClient` + `OpenThreadToken` + `GetTokenInformation(TokenUser)`
    /// with guaranteed `RevertToSelf` via [`PipeImpersonationGuard`].
    fn read_impersonated_peer_sid(pipe: HANDLE) -> MyEnvResult<String> {
        let _impersonation = PipeImpersonationGuard::impersonate(pipe)?;
        let mut token: HANDLE = ptr::null_mut();
        // `open_as_self = 1` uses the server process security context to open the impersonation token.
        // SAFETY: Current thread is impersonating the connected pipe client.
        let ok = unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("OpenThreadToken failed during peer SID verification (Win32 error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }
        let token_guard = HandleGuard::new(token)?;
        token_user_sid(token_guard.raw())
    }

    fn write_all_handle(handle: HANDLE, mut data: &[u8]) -> MyEnvResult<()> {
        while !data.is_empty() {
            let chunk_len = u32::try_from(data.len()).unwrap_or(u32::MAX);
            let mut written: u32 = 0;
            // SAFETY: `handle` is an open Win32 pipe handle and `data` is readable for `chunk_len`.
            let ok = unsafe {
                WriteFile(
                    handle,
                    data.as_ptr(),
                    chunk_len,
                    &mut written,
                    ptr::null_mut(),
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    format!("Named Pipe WriteFile failed (Win32 error {err})"),
                )
                .with_detail("win32_error", Value::from(err)));
            }
            if written == 0 {
                return Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    "Named Pipe WriteFile wrote 0 bytes",
                ));
            }
            data = &data[written as usize..];
        }
        Ok(())
    }

    fn read_exact_handle(handle: HANDLE, mut buf: &mut [u8]) -> MyEnvResult<()> {
        while !buf.is_empty() {
            let chunk_len = u32::try_from(buf.len()).unwrap_or(u32::MAX);
            let mut read_bytes: u32 = 0;
            // SAFETY: `handle` is an open Win32 pipe handle and `buf` is writable for `chunk_len`.
            let ok = unsafe {
                ReadFile(
                    handle,
                    buf.as_mut_ptr(),
                    chunk_len,
                    &mut read_bytes,
                    ptr::null_mut(),
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    format!("Named Pipe ReadFile failed (Win32 error {err})"),
                )
                .with_detail("win32_error", Value::from(err)));
            }
            if read_bytes == 0 {
                return Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    "Named Pipe peer closed connection prematurely",
                ));
            }
            buf = &mut buf[read_bytes as usize..];
        }
        Ok(())
    }

    fn write_frame(handle: HANDLE, payload: &[u8]) -> MyEnvResult<()> {
        if payload.is_empty() || payload.len() > MAX_FRAME_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Named Pipe frame size {} out of bounds (1..={MAX_FRAME_BYTES})",
                    payload.len()
                ),
            ));
        }
        let header = (payload.len() as u32).to_le_bytes();
        write_all_handle(handle, &header)?;
        write_all_handle(handle, payload)?;
        // SAFETY: Flush buffered bytes so peer observes full response before disconnect.
        let _ = unsafe { FlushFileBuffers(handle) };
        Ok(())
    }

    fn read_frame(handle: HANDLE) -> MyEnvResult<Vec<u8>> {
        let mut header = [0u8; 4];
        read_exact_handle(handle, &mut header)?;
        let len = u32::from_le_bytes(header) as usize;
        if len == 0 || len > MAX_FRAME_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Rejected Named Pipe frame length {len} (allowed 1..={MAX_FRAME_BYTES})"),
            ));
        }
        let mut payload = vec![0u8; len];
        read_exact_handle(handle, &mut payload)?;
        Ok(payload)
    }

    /// Win32 Per-SID Named Pipe RPC server enforcing:
    /// - Owner-only non-inherited DACL SDDL (`SY`, `BA`, target `owner_sid`)
    /// - `FILE_FLAG_FIRST_PIPE_INSTANCE` + `PIPE_REJECT_REMOTE_CLIENTS`
    /// - Length-prefixed JSON framing (`MAX_FRAME_BYTES = 1 MiB`)
    /// - Live Win32 `ImpersonateNamedPipeClient` peer SID check
    /// - `RequestAuthenticator` (5-min skew, HMAC-SHA256, 128-bit nonce replay cache)
    /// - Strictly allowlisted `HelperExecutor`
    pub struct NamedPipeServer {
        pipe_name: String,
        pipe: HandleGuard,
        authenticator: RequestAuthenticator,
        executor: HelperExecutor,
        expected_client_exe: Option<PathBuf>,
        max_requests: Option<usize>,
        shutdown: Arc<AtomicBool>,
    }

    impl NamedPipeServer {
        /// Creates and binds the first (and only) Win32 Named Pipe instance with owner-only SDDL.
        pub fn bind(config: NamedPipeServerConfig) -> MyEnvResult<Self> {
            validate_pipe_name(&config.pipe_name)?;
            let sddl = build_owner_only_sddl(&config.owner_sid)?;
            let sd_guard = SecurityDescriptorGuard::from_sddl(&sddl)?;
            let sa = sd_guard.as_security_attributes();
            let wide_name = to_wide_null(&config.pipe_name)?;

            let open_mode = PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE;
            let pipe_mode =
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;

            // SAFETY: `wide_name` is null-terminated UTF-16, `sd_guard` keeps `sa.lpSecurityDescriptor`
            // alive across `CreateNamedPipeW`, and `nMaxInstances = 1` prevents pipe squatting.
            let raw_pipe = unsafe {
                CreateNamedPipeW(
                    wide_name.as_ptr(),
                    open_mode,
                    pipe_mode,
                    1,
                    PIPE_BUFFER_SIZE,
                    PIPE_BUFFER_SIZE,
                    DEFAULT_PIPE_TIMEOUT_MS,
                    &sa,
                )
            };
            drop(sd_guard);

            if raw_pipe == INVALID_HANDLE_VALUE || raw_pipe.is_null() {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    format!(
                        "CreateNamedPipeW('{}') failed (Win32 error {err})",
                        config.pipe_name
                    ),
                )
                .with_detail("win32_error", Value::from(err)));
            }

            let pipe = HandleGuard::new(raw_pipe)?;
            let authenticator = RequestAuthenticator::new(config.secret, config.owner_sid.clone());
            let executor = HelperExecutor::new(config.execution);

            Ok(Self {
                pipe_name: config.pipe_name,
                pipe,
                authenticator,
                executor,
                expected_client_exe: config.expected_client_exe,
                max_requests: config.max_requests,
                shutdown: config.shutdown,
            })
        }

        pub fn pipe_name(&self) -> &str {
            &self.pipe_name
        }

        /// Runs the sequential Named Pipe accept-authenticate-execute loop until `shutdown`
        /// is signaled or `max_requests` is reached. Returns total requests handled.
        pub fn serve(&mut self) -> MyEnvResult<usize> {
            let mut handled = 0usize;

            loop {
                if self.shutdown.load(Ordering::Acquire) {
                    break;
                }
                if self.max_requests.is_some_and(|max| handled >= max) {
                    break;
                }

                // SAFETY: `self.pipe` is a valid blocking server Named Pipe handle.
                let connected = unsafe { ConnectNamedPipe(self.pipe.raw(), ptr::null_mut()) };
                if connected == 0 {
                    let err = unsafe { GetLastError() };
                    if err != ERROR_PIPE_CONNECTED {
                        if self.shutdown.load(Ordering::Acquire) {
                            break;
                        }
                        return Err(MyEnvError::new(
                            ErrorCode::ErrHelperRequired,
                            format!("ConnectNamedPipe failed (Win32 error {err})"),
                        )
                        .with_detail("win32_error", Value::from(err)));
                    }
                }

                let _disconnect = PipeDisconnectGuard {
                    pipe: self.pipe.raw(),
                };

                if self.shutdown.load(Ordering::Acquire) {
                    break;
                }

                self.handle_single_request();
                handled += 1;
            }

            Ok(handled)
        }

        fn handle_single_request(&mut self) {
            let response = match self.read_verify_and_execute() {
                Ok(resp) => resp,
                Err(err) => RpcResponse::failure(err),
            };

            if let Ok(resp_bytes) = serde_json::to_vec(&response) {
                let _ = write_frame(self.pipe.raw(), &resp_bytes);
            }
        }

        fn read_verify_and_execute(&mut self) -> MyEnvResult<RpcResponse> {
            // 1. Read framed request first (Win32 requires reading at least 1 byte before
            //    `ImpersonateNamedPipeClient` can capture the client security context).
            let req_bytes = read_frame(self.pipe.raw())?;

            // 2. Verify live OS peer SID via `ImpersonateNamedPipeClient` + `OpenThreadToken`
            //    + guaranteed `RevertToSelf` drop guard.
            let live_peer_sid = read_impersonated_peer_sid(self.pipe.raw())?;

            // 2b. Enforce canonical client executable identity when provisioned.
            if let Some(ref expected_exe) = self.expected_client_exe {
                let actual_exe = get_named_pipe_client_exe(self.pipe.raw())?;
                verify_client_exe_matches(&actual_exe, expected_exe)?;
            }

            // 3. Parse SignedRpcRequest envelope.
            let request: SignedRpcRequest = serde_json::from_slice(&req_bytes)?;

            // 4. Authenticate against live OS peer SID, UTC skew, HMAC-SHA256, and nonce cache.
            let now_utc = utc_now().timestamp();
            self.authenticator
                .authenticate(&request, &live_peer_sid, now_utc)?;

            // 5. Execute strictly allowlisted RPC command.
            Ok(self.executor.execute(&request.command, &live_peer_sid))
        }
    }

    /// Connects to a MyEnv Helper Named Pipe as a client, sends a framed [`SignedRpcRequest`],
    /// and returns the framed [`RpcResponse`].
    pub fn send_pipe_request(
        pipe_name: &str,
        request: &SignedRpcRequest,
    ) -> MyEnvResult<RpcResponse> {
        validate_pipe_name(pipe_name)?;
        let req_bytes = serde_json::to_vec(request)?;
        if req_bytes.len() > MAX_FRAME_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Serialized RPC request exceeds MAX_FRAME_BYTES ({MAX_FRAME_BYTES})"),
            ));
        }

        let wide_name = to_wide_null(pipe_name)?;
        let deadline = Instant::now() + Duration::from_millis(DEFAULT_PIPE_TIMEOUT_MS as u64);

        let client = loop {
            // SAFETY: `wide_name` is null-terminated UTF-16 referencing a local Named Pipe.
            // `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION` restricts server impersonation
            // strictly to identification level (peer SID verification only).
            let raw = unsafe {
                CreateFileW(
                    wide_name.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    ptr::null(),
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                    ptr::null_mut(),
                )
            };
            if raw != INVALID_HANDLE_VALUE && !raw.is_null() {
                break HandleGuard::new(raw)?;
            }

            let err = unsafe { GetLastError() };
            if err == ERROR_PIPE_BUSY {
                let now = Instant::now();
                if now >= deadline {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrHelperRequired,
                        format!("Timed out waiting for busy Named Pipe '{pipe_name}'"),
                    ));
                }
                let remaining_ms = deadline
                    .saturating_duration_since(now)
                    .as_millis()
                    .clamp(10, DEFAULT_PIPE_TIMEOUT_MS as u128)
                    as u32;
                // SAFETY: `wide_name` is null-terminated UTF-16.
                let _ = unsafe { WaitNamedPipeW(wide_name.as_ptr(), remaining_ms) };
                continue;
            }

            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("Failed connecting to helper Named Pipe '{pipe_name}' (Win32 error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        };

        write_frame(client.raw(), &req_bytes)?;
        let resp_bytes = read_frame(client.raw())?;
        let response: RpcResponse = serde_json::from_slice(&resp_bytes)?;
        Ok(response)
    }

    /// Signals `shutdown` and wakes up a blocking `ConnectNamedPipe` call cleanly.
    pub fn signal_pipe_shutdown(pipe_name: &str, shutdown: &AtomicBool) {
        shutdown.store(true, Ordering::Release);
        if validate_pipe_name(pipe_name).is_err() {
            return;
        }
        let Ok(wide_name) = to_wide_null(pipe_name) else {
            return;
        };
        // SAFETY: Best-effort non-fatal open+close wakeup probe to release blocking ConnectNamedPipe.
        let raw = unsafe {
            CreateFileW(
                wide_name.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                0,
                ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
                ptr::null_mut(),
            )
        };
        if raw != INVALID_HANDLE_VALUE && !raw.is_null() {
            let _ = HandleGuard::new(raw);
        }
    }

    /// Performs a fast, non-connecting `WaitNamedPipeW` probe to check whether a helper pipe exists.
    pub fn probe_named_pipe_available(pipe_name: &str, timeout_ms: u32) -> bool {
        if validate_pipe_name(pipe_name).is_err() {
            return false;
        }
        let Ok(wide_name) = to_wide_null(pipe_name) else {
            return false;
        };
        // SAFETY: `WaitNamedPipeW` inspects pipe readiness without establishing a client session.
        let ok = unsafe { WaitNamedPipeW(wide_name.as_ptr(), timeout_ms) };
        if ok != 0 {
            return true;
        }
        let err = unsafe { GetLastError() };
        // `ERROR_SEM_TIMEOUT` means the pipe exists on the system and is currently serving another turn.
        err == ERROR_SEM_TIMEOUT
            || err == ERROR_PIPE_BUSY
            || err == ERROR_BROKEN_PIPE
            || err == ERROR_NO_DATA
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub struct NamedPipeServer;

    impl NamedPipeServer {
        pub fn bind(_config: NamedPipeServerConfig) -> MyEnvResult<Self> {
            Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "Win32 Named Pipe server is only available on Windows",
            ))
        }

        pub fn pipe_name(&self) -> &str {
            ""
        }

        pub fn serve(&mut self) -> MyEnvResult<usize> {
            Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "Win32 Named Pipe server is only available on Windows",
            ))
        }
    }

    pub fn send_pipe_request(
        _pipe_name: &str,
        _request: &SignedRpcRequest,
    ) -> MyEnvResult<RpcResponse> {
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Win32 Named Pipe client is only available on Windows",
        ))
    }

    pub fn signal_pipe_shutdown(_pipe_name: &str, shutdown: &AtomicBool) {
        shutdown.store(true, Ordering::Release);
    }

    pub fn probe_named_pipe_available(_pipe_name: &str, _timeout_ms: u32) -> bool {
        false
    }
}

pub use imp::{
    probe_named_pipe_available, send_pipe_request, signal_pipe_shutdown, NamedPipeServer,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acl::AllowedRootsAcl;
    use crate::auth::{generate_nonce_128, sign_request};
    use crate::dpapi::save_dpapi_secret;
    use crate::process_guard::KillTarget;
    use crate::protocol::{HelperRpcCommand, HostsEntry, PROTOCOL_VERSION};
    use myenv_core::{new_uuid_v4, utc_now};
    use std::fs;
    use std::path::PathBuf;
    use std::thread;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn named_pipe_end_to_end_auth_replay_pid4_and_hosts_atomic_write() {
        let live_sid = current_process_sid().expect("current_process_sid should succeed");
        let secret = SharedSecret::generate();
        let pipe_name = format!(r"\\.\pipe\MyEnv.Test.{}", new_uuid_v4());

        let temp_root =
            TempDirGuard(std::env::temp_dir().join(format!("myenv-pipe-e2e-{}", new_uuid_v4())));
        let data_dir = temp_root.0.join("DataDir");
        let helper_dir = temp_root.0.join("Helper");
        let hosts_path = temp_root.0.join("hosts");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&helper_dir).unwrap();
        fs::write(
            &hosts_path,
            "# Custom header\r\n127.0.0.1 localhost\r\n192.168.1.10 nas.local\r\n",
        )
        .unwrap();

        let acl = AllowedRootsAcl::new(hosts_path.clone(), data_dir, helper_dir);
        let execution = HelperExecutionConfig::for_test(hosts_path.clone(), acl, live_sid.clone());
        let shutdown = Arc::new(AtomicBool::new(false));

        let mut server = NamedPipeServer::bind(NamedPipeServerConfig {
            pipe_name: pipe_name.clone(),
            owner_sid: live_sid.clone(),
            secret: secret.clone(),
            execution,
            expected_client_exe: None,
            max_requests: Some(6),
            shutdown: Arc::clone(&shutdown),
        })
        .expect("NamedPipeServer::bind should succeed on Windows");

        let server_thread = thread::spawn(move || server.serve());

        // Probe sees the live test pipe without connecting
        assert!(probe_named_pipe_available(&pipe_name, 50));

        let now = utc_now().timestamp();

        // 1. Signed Ping succeeds with real ImpersonateNamedPipeClient peer SID check!
        let ping_req = sign_request(
            &secret,
            now,
            generate_nonce_128(),
            live_sid.clone(),
            HelperRpcCommand::Ping,
        )
        .unwrap();
        let ping_resp = send_pipe_request(&pipe_name, &ping_req).expect("Ping IPC should succeed");
        assert!(ping_resp.ok, "Expected Ping ok=true, got {ping_resp:?}");
        let ping_data = ping_resp.data.as_ref().unwrap();
        assert_eq!(ping_data["pong"], true);
        assert_eq!(ping_data["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(ping_data["peerSid"], live_sid);

        // 2. Forged HMAC signature rejected!
        let mut forged_req = sign_request(
            &secret,
            now,
            generate_nonce_128(),
            live_sid.clone(),
            HelperRpcCommand::Ping,
        )
        .unwrap();
        forged_req.signature_hex = "0".repeat(64);
        let forged_resp =
            send_pipe_request(&pipe_name, &forged_req).expect("Forged request returns RpcResponse");
        assert!(!forged_resp.ok);
        assert_eq!(
            forged_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrHelperRequired
        );
        assert!(forged_resp.error.as_ref().unwrap().message.contains("HMAC"));

        // 3. Replayed nonce (re-sending ping_req verbatim) rejected!
        let replay_resp =
            send_pipe_request(&pipe_name, &ping_req).expect("Replay request returns RpcResponse");
        assert!(!replay_resp.ok);
        assert_eq!(
            replay_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrHelperRequired
        );
        assert!(replay_resp
            .error
            .as_ref()
            .unwrap()
            .message
            .contains("replay"));

        // 4. KillProcessVerified with PID 4 returns ERR_PID4_SYSTEM_PROTECTED over the real pipe!
        let pid4_req = sign_request(
            &secret,
            now,
            generate_nonce_128(),
            live_sid.clone(),
            HelperRpcCommand::KillProcessVerified {
                target: KillTarget {
                    pid: 4,
                    expected_start_time_ns: 1_000_000,
                    expected_exe_name: "httpd.exe".to_string(),
                },
            },
        )
        .unwrap();
        let pid4_resp =
            send_pipe_request(&pipe_name, &pid4_req).expect("PID 4 kill returns RpcResponse");
        assert!(!pid4_resp.ok);
        assert_eq!(
            pid4_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrPid4SystemProtected
        );

        // 5. WriteHostsBlock updates temp hosts atomically while preserving custom entries!
        let hosts_req = sign_request(
            &secret,
            now,
            generate_nonce_128(),
            live_sid.clone(),
            HelperRpcCommand::WriteHostsBlock {
                entries: vec![
                    HostsEntry {
                        ip: "127.0.0.1".to_string(),
                        hostname: "alpha.test".to_string(),
                    },
                    HostsEntry {
                        ip: "::1".to_string(),
                        hostname: "alpha.test".to_string(),
                    },
                ],
            },
        )
        .unwrap();
        let hosts_resp =
            send_pipe_request(&pipe_name, &hosts_req).expect("WriteHostsBlock returns RpcResponse");
        assert!(
            hosts_resp.ok,
            "Expected WriteHostsBlock ok=true, got {hosts_resp:?}"
        );
        let hosts_after = fs::read_to_string(&hosts_path).unwrap();
        assert!(hosts_after.contains("# Custom header\r\n"));
        assert!(hosts_after.contains("127.0.0.1 localhost\r\n"));
        assert!(hosts_after.contains("192.168.1.10 nas.local\r\n"));
        assert!(hosts_after.contains("127.0.0.1 alpha.test\r\n"));
        assert!(hosts_after.contains("::1 alpha.test\r\n"));

        // 6. WriteHostsBlock with CRLF injection rejected with ERR_CONFIG_SYNTAX_INVALID!
        let crlf_req = sign_request(
            &secret,
            now,
            generate_nonce_128(),
            live_sid,
            HelperRpcCommand::WriteHostsBlock {
                entries: vec![HostsEntry {
                    ip: "127.0.0.1".to_string(),
                    hostname: "bad.test\r\n127.0.0.1 injected.example".to_string(),
                }],
            },
        )
        .unwrap();
        let crlf_resp = send_pipe_request(&pipe_name, &crlf_req)
            .expect("CRLF WriteHostsBlock returns response");
        assert!(!crlf_resp.ok);
        assert_eq!(
            crlf_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        // Verify hosts file was NOT modified by rejected injection payload
        let hosts_final = fs::read_to_string(&hosts_path).unwrap();
        assert_eq!(hosts_final, hosts_after);

        let handled_count = server_thread
            .join()
            .expect("Server thread should not panic")
            .expect("Server serve() should complete cleanly");
        assert_eq!(handled_count, 6);
    }

    #[test]
    fn probe_helper_status_reports_secret_and_non_existent_pipe_cleanly() {
        let temp_prog_data =
            TempDirGuard(std::env::temp_dir().join(format!("myenv-probe-test-{}", new_uuid_v4())));
        fs::create_dir_all(&temp_prog_data.0).unwrap();

        let status_before = probe_helper_status(&temp_prog_data.0);
        assert!(status_before.current_sid.starts_with("S-1-5-"));
        assert!(status_before
            .pipe_name
            .starts_with(r"\\.\pipe\MyEnv.Helper."));
        assert!(!status_before.secret_configured);

        // Save DPAPI secret in isolated temp ProgramData root (never real %ProgramData%)
        let secret_path = user_secret_dir(&temp_prog_data.0, &status_before.current_sid)
            .join(HELPER_SECRET_FILENAME);
        save_dpapi_secret(&secret_path, &SharedSecret::generate()).unwrap();

        let status_after = probe_helper_status(&temp_prog_data.0);
        assert!(status_after.secret_configured);
        assert_eq!(status_after.current_sid, status_before.current_sid);
        assert_eq!(status_after.pipe_name, status_before.pipe_name);
    }

    #[test]
    fn signal_pipe_shutdown_stops_unbounded_server_cleanly() {
        let live_sid = current_process_sid().expect("current_process_sid should succeed");
        let pipe_name = format!(r"\\.\pipe\MyEnv.Test.Shutdown.{}", new_uuid_v4());
        let temp_root = TempDirGuard(
            std::env::temp_dir().join(format!("myenv-pipe-shutdown-{}", new_uuid_v4())),
        );
        let data_dir = temp_root.0.join("DataDir");
        let helper_dir = temp_root.0.join("Helper");
        let hosts_path = temp_root.0.join("hosts");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&helper_dir).unwrap();
        fs::write(&hosts_path, "127.0.0.1 localhost\r\n").unwrap();

        let acl = AllowedRootsAcl::new(hosts_path.clone(), data_dir, helper_dir);
        let execution = HelperExecutionConfig::for_test(hosts_path, acl, live_sid.clone());
        let shutdown = Arc::new(AtomicBool::new(false));

        let mut server = NamedPipeServer::bind(NamedPipeServerConfig {
            pipe_name: pipe_name.clone(),
            owner_sid: live_sid,
            secret: SharedSecret::generate(),
            execution,
            expected_client_exe: None,
            max_requests: None,
            shutdown: Arc::clone(&shutdown),
        })
        .expect("NamedPipeServer::bind should succeed");

        let handle = thread::spawn(move || server.serve());
        signal_pipe_shutdown(&pipe_name, &shutdown);

        let handled = handle
            .join()
            .expect("Server thread should not panic")
            .expect("Server should exit cleanly on shutdown");
        assert_eq!(handled, 0);
    }

    #[test]
    fn named_pipe_enforces_expected_client_exe_match_and_rejects_mismatch() {
        let live_sid = current_process_sid().expect("current_process_sid should succeed");
        let current_exe = std::env::current_exe().expect("current_exe should succeed");
        let temp_root = TempDirGuard(
            std::env::temp_dir().join(format!("myenv-pipe-exe-check-{}", new_uuid_v4())),
        );
        let data_dir = temp_root.0.join("DataDir");
        let helper_dir = temp_root.0.join("Helper");
        let hosts_path = temp_root.0.join("hosts");
        let other_exe = temp_root.0.join("other-client.exe");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&helper_dir).unwrap();
        fs::write(&hosts_path, "127.0.0.1 localhost\r\n").unwrap();
        fs::write(&other_exe, b"not-the-current-binary").unwrap();

        // 1. Matching expected_client_exe (current test runner binary) MUST succeed
        let pipe_ok = format!(r"\\.\pipe\MyEnv.Test.ExeOk.{}", new_uuid_v4());
        let secret_ok = SharedSecret::generate();
        let acl_ok = AllowedRootsAcl::new(hosts_path.clone(), data_dir.clone(), helper_dir.clone());
        let exec_ok = HelperExecutionConfig::for_test(hosts_path.clone(), acl_ok, live_sid.clone());
        let mut srv_ok = NamedPipeServer::bind(NamedPipeServerConfig {
            pipe_name: pipe_ok.clone(),
            owner_sid: live_sid.clone(),
            secret: secret_ok.clone(),
            execution: exec_ok,
            expected_client_exe: Some(current_exe),
            max_requests: Some(1),
            shutdown: Arc::new(AtomicBool::new(false)),
        })
        .unwrap();
        let t_ok = thread::spawn(move || srv_ok.serve());

        let req_ok = sign_request(
            &secret_ok,
            utc_now().timestamp(),
            generate_nonce_128(),
            live_sid.clone(),
            HelperRpcCommand::Ping,
        )
        .unwrap();
        let resp_ok = send_pipe_request(&pipe_ok, &req_ok).unwrap();
        assert!(
            resp_ok.ok,
            "Expected matching client exe to succeed: {resp_ok:?}"
        );
        assert_eq!(t_ok.join().unwrap().unwrap(), 1);

        // 2. Mismatched expected_client_exe MUST be rejected over the real Named Pipe
        let pipe_bad = format!(r"\\.\pipe\MyEnv.Test.ExeBad.{}", new_uuid_v4());
        let secret_bad = SharedSecret::generate();
        let acl_bad = AllowedRootsAcl::new(hosts_path.clone(), data_dir, helper_dir);
        let exec_bad = HelperExecutionConfig::for_test(hosts_path, acl_bad, live_sid.clone());
        let mut srv_bad = NamedPipeServer::bind(NamedPipeServerConfig {
            pipe_name: pipe_bad.clone(),
            owner_sid: live_sid.clone(),
            secret: secret_bad.clone(),
            execution: exec_bad,
            expected_client_exe: Some(other_exe),
            max_requests: Some(1),
            shutdown: Arc::new(AtomicBool::new(false)),
        })
        .unwrap();
        let t_bad = thread::spawn(move || srv_bad.serve());

        let req_bad = sign_request(
            &secret_bad,
            utc_now().timestamp(),
            generate_nonce_128(),
            live_sid,
            HelperRpcCommand::Ping,
        )
        .unwrap();
        let resp_bad = send_pipe_request(&pipe_bad, &req_bad).unwrap();
        assert!(
            !resp_bad.ok,
            "Expected mismatched client exe to be rejected"
        );
        let err = resp_bad.error.as_ref().unwrap();
        assert_eq!(err.code, ErrorCode::ErrHelperRequired);
        assert!(
            err.message.contains("client executable"),
            "Unexpected error message: {}",
            err.message
        );
        assert_eq!(t_bad.join().unwrap().unwrap(), 1);
    }
}
