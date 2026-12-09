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
    "winlogon.exe",
    "svchost.exe",
    "dwm.exe",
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
        .with_hint("Use 'Stop IIS (W3SVC)' or 'Auto Port-Shift to 8080/8443' in Port Conflict Diagnosis.")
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

        let observed_lsass = ObservedProcess {
            pid: 5120,
            actual_start_time_ns: 999,
            actual_exe_name: "lsass.exe".to_string(),
        };
        assert_eq!(
            validate_kill_target(&target, Some(&observed_lsass))
                .unwrap_err()
                .code,
            ErrorCode::ErrPid4SystemProtected
        );
    }
}
