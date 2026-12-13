use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Maximum protected Windows system PID (`0 = System Idle`, `4 = System / HTTP.sys`).
pub const MAX_PROTECTED_SYSTEM_PID: u32 = 4;

/// Critical Windows user/kernel session processes that must NEVER be terminated by MyEnv.
const PROTECTED_SYSTEM_EXECUTABLES: &[&str] = &[
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "winlogon.exe",
    "svchost.exe",
    "dwm.exe",
    "msmpeng.exe",
    "sihost.exe",
    "fontdrvhost.exe",
    "memory compression",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KillTarget {
    pub pid: u32,
    pub expected_start_time_ns: u64,
    pub expected_exe_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedProcess {
    pub pid: u32,
    pub actual_start_time_ns: u64,
    pub actual_exe_name: String,
}

/// Validates a process termination request against `ARCHITECTURE.md §3.2 & §9.3`:
/// 1. Absolutely blocks `pid <= 4` (`ERR_PID4_SYSTEM_PROTECTED` — protects `PID 4 HTTP.sys`).
/// 2. Blocks critical Windows OS executables.
/// 3. Verifies exact `(pid, GetProcessTimes start_time_ns, exe_name)` match to defeat PID recycling.
pub fn validate_kill_target(
    target: &KillTarget,
    observed: Option<&ObservedProcess>,
) -> MyEnvResult<()> {
    if target.pid <= MAX_PROTECTED_SYSTEM_PID {
        return Err(MyEnvError::new(
            ErrorCode::ErrPid4SystemProtected,
            format!(
                "Terminating PID {} is strictly forbidden (Windows System / HTTP.sys protected)",
                target.pid
            ),
        )
        .with_hint(
            "Use 'Stop IIS (W3SVC)' or 'Auto Port-Shift to 8080/8443' in Port Conflict Diagnosis.",
        )
        .with_detail("pid", Value::from(target.pid)));
    }

    if target.expected_start_time_ns == 0 || target.expected_exe_name.trim().is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Kill request must supply non-zero expected_start_time_ns and expected_exe_name",
        ));
    }

    if is_protected_system_exe(&target.expected_exe_name) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPid4SystemProtected,
            format!(
                "Terminating protected Windows system process '{}' is forbidden",
                target.expected_exe_name
            ),
        )
        .with_detail("pid", Value::from(target.pid))
        .with_detail("exe_name", Value::String(target.expected_exe_name.clone())));
    }

    let obs = observed.ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Cannot verify live OS process metadata for PID {} before termination",
                target.pid
            ),
        )
    })?;

    if obs.pid != target.pid {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!(
                "PID verification mismatch: requested {}, observed {}",
                target.pid, obs.pid
            ),
        ));
    }

    if is_protected_system_exe(&obs.actual_exe_name) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPid4SystemProtected,
            format!(
                "Observed process '{}' on PID {} is a protected Windows system process",
                obs.actual_exe_name, obs.pid
            ),
        ));
    }

    if obs.actual_start_time_ns != target.expected_start_time_ns {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!(
                "PID {} start_time_ns mismatch (expected {}, observed {}) — aborting due to PID recycling",
                target.pid, target.expected_start_time_ns, obs.actual_start_time_ns
            ),
        )
        .with_detail("pid", Value::from(target.pid)));
    }

    if !obs
        .actual_exe_name
        .eq_ignore_ascii_case(&target.expected_exe_name)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!(
                "PID {} executable name mismatch (expected '{}', observed '{}')",
                target.pid, target.expected_exe_name, obs.actual_exe_name
            ),
        )
        .with_detail("pid", Value::from(target.pid)));
    }

    Ok(())
}

fn is_protected_system_exe(exe_name: &str) -> bool {
    let lower = exe_name.trim().to_ascii_lowercase();
    PROTECTED_SYSTEM_EXECUTABLES.contains(&lower.as_str())
}

#[cfg(windows)]
mod live {
    use super::*;
    use crate::win_security::HandleGuard;
    use std::path::Path;
    use windows_sys::Win32::Foundation::{
        GetLastError, ERROR_INSUFFICIENT_BUFFER, FILETIME, HANDLE,
    };
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, TerminateProcess,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };

    fn filetime_to_ns(ft: FILETIME) -> u64 {
        let ticks_100ns = ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64);
        ticks_100ns.saturating_mul(100)
    }

    fn query_process_start_time_ns(handle: HANDLE, pid: u32) -> MyEnvResult<u64> {
        let mut creation = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut exit = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut kernel = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut user = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };

        // SAFETY: `handle` is a valid process handle with `PROCESS_QUERY_LIMITED_INFORMATION`.
        let ok =
            unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("GetProcessTimes failed for PID {pid} (Win32 error {err})"),
            )
            .with_detail("pid", Value::from(pid))
            .with_detail("win32_error", Value::from(err)));
        }

        let start_ns = filetime_to_ns(creation);
        if start_ns == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("GetProcessTimes returned zero creation timestamp for PID {pid}"),
            )
            .with_detail("pid", Value::from(pid)));
        }
        Ok(start_ns)
    }

    fn query_process_exe_name(handle: HANDLE, pid: u32) -> MyEnvResult<String> {
        let mut capacity: usize = 1024;
        loop {
            let mut buf: Vec<u16> = vec![0; capacity];
            let mut len = buf.len() as u32;
            // SAFETY: `handle` is a valid process handle with `PROCESS_QUERY_LIMITED_INFORMATION`,
            // and `buf` has space for `len` UTF-16 code units.
            let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
            if ok != 0 {
                let full_path = String::from_utf16_lossy(&buf[..len as usize]);
                let exe_name = Path::new(&full_path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or(full_path);
                if exe_name.trim().is_empty() {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrProcessStartFailed,
                        format!(
                            "QueryFullProcessImageNameW returned empty image name for PID {pid}"
                        ),
                    ));
                }
                return Ok(exe_name);
            }

            let err = unsafe { GetLastError() };
            if err == ERROR_INSUFFICIENT_BUFFER && capacity < 32_768 {
                capacity *= 2;
                continue;
            }
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("QueryFullProcessImageNameW failed for PID {pid} (Win32 error {err})"),
            )
            .with_detail("pid", Value::from(pid))
            .with_detail("win32_error", Value::from(err)));
        }
    }

    /// Inspects a live Windows process via `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)`,
    /// `GetProcessTimes`, and `QueryFullProcessImageNameW`.
    pub fn inspect_live_process(pid: u32) -> MyEnvResult<ObservedProcess> {
        if pid == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrPid4SystemProtected,
                "Cannot inspect PID 0 (System Idle Process)",
            )
            .with_detail("pid", Value::from(pid)));
        }

        // SAFETY: Opening process for limited metadata query only (no mutation rights).
        let raw_handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if raw_handle.is_null() {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("OpenProcess(QUERY_LIMITED) failed for PID {pid} (Win32 error {err})"),
            )
            .with_detail("pid", Value::from(pid))
            .with_detail("win32_error", Value::from(err)));
        }
        let guard = HandleGuard::new(raw_handle)?;

        let actual_start_time_ns = query_process_start_time_ns(guard.raw(), pid)?;
        let actual_exe_name = query_process_exe_name(guard.raw(), pid)?;

        Ok(ObservedProcess {
            pid,
            actual_start_time_ns,
            actual_exe_name,
        })
    }

    /// Inspects and verifies a live Windows process target against PID <= 4 protection,
    /// protected system executables, start time, and executable name WITHOUT terminating it.
    pub fn verify_kill_target_live(target: &KillTarget) -> MyEnvResult<ObservedProcess> {
        if target.pid <= MAX_PROTECTED_SYSTEM_PID {
            return Err(MyEnvError::new(
                ErrorCode::ErrPid4SystemProtected,
                format!(
                    "Terminating PID {} is strictly forbidden (Windows System / HTTP.sys protected)",
                    target.pid
                ),
            )
            .with_hint(
                "Use 'Stop IIS (W3SVC)' or 'Auto Port-Shift to 8080/8443' in Port Conflict Diagnosis.",
            )
            .with_detail("pid", Value::from(target.pid)));
        }

        if target.expected_start_time_ns == 0 || target.expected_exe_name.trim().is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Kill request must supply non-zero expected_start_time_ns and expected_exe_name",
            ));
        }

        if is_protected_system_exe(&target.expected_exe_name) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPid4SystemProtected,
                format!(
                    "Terminating protected Windows system process '{}' is forbidden",
                    target.expected_exe_name
                ),
            )
            .with_detail("pid", Value::from(target.pid))
            .with_detail("exe_name", Value::String(target.expected_exe_name.clone())));
        }

        let observed = inspect_live_process(target.pid)?;
        validate_kill_target(target, Some(&observed))?;
        Ok(observed)
    }

    /// Safely terminates a live process ONLY after:
    /// 1. Rejecting `pid <= 4` immediately with [`ErrorCode::ErrPid4SystemProtected`].
    /// 2. Inspecting the live process via [`verify_kill_target_live`].
    /// 3. Opening `PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION`, re-verifying BOTH
    ///    `GetProcessTimes` and `QueryFullProcessImageNameW` (+ protected exe check) on the
    ///    exact terminate handle to defeat TOCTOU PID recycling, and calling `TerminateProcess`.
    pub fn kill_process_verified_live(target: &KillTarget) -> MyEnvResult<ObservedProcess> {
        let observed = verify_kill_target_live(target)?;

        // Open terminate handle ONLY after full `(pid, start_time_ns, exe_name)` verification.
        // SAFETY: Access rights strictly limited to terminate + re-verify process metadata.
        let raw_term = unsafe {
            OpenProcess(
                PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                target.pid,
            )
        };
        if raw_term.is_null() {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "OpenProcess(PROCESS_TERMINATE) failed for PID {} (Win32 error {err})",
                    target.pid
                ),
            )
            .with_detail("pid", Value::from(target.pid))
            .with_detail("win32_error", Value::from(err)));
        }
        let term_guard = HandleGuard::new(raw_term)?;

        // Defense-in-depth TOCTOU check on the exact handle passed to TerminateProcess:
        // re-verify start_time_ns, executable name, and protected system exe allowlist.
        let confirmed_start_ns = query_process_start_time_ns(term_guard.raw(), target.pid)?;
        if confirmed_start_ns != target.expected_start_time_ns {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "PID {} start_time_ns changed before termination (expected {}, confirmed {}) — aborting due to PID recycling",
                    target.pid, target.expected_start_time_ns, confirmed_start_ns
                ),
            )
            .with_detail("pid", Value::from(target.pid)));
        }

        let confirmed_exe_name = query_process_exe_name(term_guard.raw(), target.pid)?;
        if is_protected_system_exe(&confirmed_exe_name) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPid4SystemProtected,
                format!(
                    "Confirmed process '{}' on PID {} is a protected Windows system process",
                    confirmed_exe_name, target.pid
                ),
            )
            .with_detail("pid", Value::from(target.pid)));
        }
        if !confirmed_exe_name.eq_ignore_ascii_case(&target.expected_exe_name) {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "PID {} executable name changed before termination (expected '{}', confirmed '{}') — aborting",
                    target.pid, target.expected_exe_name, confirmed_exe_name
                ),
            )
            .with_detail("pid", Value::from(target.pid)));
        }

        // SAFETY: `term_guard` owns a verified `PROCESS_TERMINATE` handle for the matched process.
        let term_ok = unsafe { TerminateProcess(term_guard.raw(), 1) };
        if term_ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "TerminateProcess failed for PID {} (Win32 error {err})",
                    target.pid
                ),
            )
            .with_detail("pid", Value::from(target.pid))
            .with_detail("win32_error", Value::from(err)));
        }

        Ok(observed)
    }
}

#[cfg(not(windows))]
mod live {
    use super::*;

    pub fn inspect_live_process(_pid: u32) -> MyEnvResult<ObservedProcess> {
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Live Win32 process inspection is only available on Windows",
        ))
    }

    pub fn verify_kill_target_live(target: &KillTarget) -> MyEnvResult<ObservedProcess> {
        if target.pid <= MAX_PROTECTED_SYSTEM_PID {
            return Err(MyEnvError::new(
                ErrorCode::ErrPid4SystemProtected,
                format!(
                    "Terminating PID {} is strictly forbidden (Windows System / HTTP.sys protected)",
                    target.pid
                ),
            ));
        }
        if target.expected_start_time_ns == 0 || target.expected_exe_name.trim().is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Kill request must supply non-zero expected_start_time_ns and expected_exe_name",
            ));
        }
        if is_protected_system_exe(&target.expected_exe_name) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPid4SystemProtected,
                format!(
                    "Terminating protected Windows system process '{}' is forbidden",
                    target.expected_exe_name
                ),
            ));
        }
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Live Win32 process verification is only available on Windows",
        ))
    }

    pub fn kill_process_verified_live(target: &KillTarget) -> MyEnvResult<ObservedProcess> {
        let _ = verify_kill_target_live(target)?;
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Live Win32 verified process termination is only available on Windows",
        ))
    }
}

pub use live::{inspect_live_process, kill_process_verified_live, verify_kill_target_live};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_4_and_lower_always_return_err_pid4_system_protected() {
        for pid in 0..=4 {
            let target = KillTarget {
                pid,
                expected_start_time_ns: 1_000_000,
                expected_exe_name: "httpd.exe".to_string(),
            };
            let err = validate_kill_target(&target, None).unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrPid4SystemProtected);
        }
    }

    #[test]
    fn matching_pid_start_time_and_exe_name_succeeds() {
        let target = KillTarget {
            pid: 4820,
            expected_start_time_ns: 133_789_000_123_456,
            expected_exe_name: "httpd.exe".to_string(),
        };
        let observed = ObservedProcess {
            pid: 4820,
            actual_start_time_ns: 133_789_000_123_456,
            actual_exe_name: "HTTPD.EXE".to_string(),
        };
        assert!(validate_kill_target(&target, Some(&observed)).is_ok());
    }

    #[test]
    fn recycled_pid_start_time_mismatch_aborts_kill() {
        let target = KillTarget {
            pid: 4820,
            expected_start_time_ns: 133_789_000_123_456,
            expected_exe_name: "mysqld.exe".to_string(),
        };
        let observed = ObservedProcess {
            pid: 4820,
            actual_start_time_ns: 133_789_999_999_999,
            actual_exe_name: "mysqld.exe".to_string(),
        };
        let err = validate_kill_target(&target, Some(&observed)).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrHelperRequired);
        assert!(err.message.contains("recycling"));
    }

    #[test]
    fn exe_name_mismatch_or_system_exe_aborts_kill() {
        let target = KillTarget {
            pid: 5120,
            expected_start_time_ns: 999,
            expected_exe_name: "mysqld.exe".to_string(),
        };
        let observed_other = ObservedProcess {
            pid: 5120,
            actual_start_time_ns: 999,
            actual_exe_name: "code.exe".to_string(),
        };
        assert!(validate_kill_target(&target, Some(&observed_other)).is_err());

        for protected in [
            "lsass.exe",
            "MsMpEng.exe",
            "lsaiso.exe",
            "sihost.exe",
            "fontdrvhost.exe",
            "Memory Compression",
        ] {
            let observed_sys = ObservedProcess {
                pid: 5120,
                actual_start_time_ns: 999,
                actual_exe_name: protected.to_string(),
            };
            assert_eq!(
                validate_kill_target(&target, Some(&observed_sys))
                    .unwrap_err()
                    .code,
                ErrorCode::ErrPid4SystemProtected,
                "Expected ErrPid4SystemProtected for '{protected}'"
            );
        }
    }

    #[test]
    fn live_inspect_current_process_and_reject_pid4_or_mismatched_start_time() {
        let self_pid = std::process::id();
        let observed = inspect_live_process(self_pid)
            .expect("inspect_live_process(current_pid) should succeed on Windows");
        assert_eq!(observed.pid, self_pid);
        assert!(observed.actual_start_time_ns > 0);
        assert!(
            observed
                .actual_exe_name
                .to_ascii_lowercase()
                .ends_with(".exe"),
            "Expected .exe basename, got '{}'",
            observed.actual_exe_name
        );

        // 1. Live kill of PID 4 MUST immediately return ERR_PID4_SYSTEM_PROTECTED
        let pid4_target = KillTarget {
            pid: 4,
            expected_start_time_ns: observed.actual_start_time_ns,
            expected_exe_name: "httpd.exe".to_string(),
        };
        let pid4_err = kill_process_verified_live(&pid4_target).unwrap_err();
        assert_eq!(pid4_err.code, ErrorCode::ErrPid4SystemProtected);

        // 2. Live kill of self with mismatched start_time_ns MUST abort cleanly without killing self
        let wrong_time_target = KillTarget {
            pid: self_pid,
            expected_start_time_ns: observed.actual_start_time_ns.saturating_sub(100),
            expected_exe_name: observed.actual_exe_name.clone(),
        };
        let time_err = kill_process_verified_live(&wrong_time_target).unwrap_err();
        assert_eq!(time_err.code, ErrorCode::ErrHelperRequired);
        assert!(time_err.message.contains("recycling"));

        // 3. Live kill of self with mismatched exe_name MUST abort cleanly without killing self
        let wrong_exe_target = KillTarget {
            pid: self_pid,
            expected_start_time_ns: observed.actual_start_time_ns,
            expected_exe_name: "definitely_other_process.exe".to_string(),
        };
        let exe_err = kill_process_verified_live(&wrong_exe_target).unwrap_err();
        assert_eq!(exe_err.code, ErrorCode::ErrHelperRequired);
        assert!(exe_err.message.contains("mismatch"));
    }
}
