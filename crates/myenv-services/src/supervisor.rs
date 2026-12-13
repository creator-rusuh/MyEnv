use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::platform::NonShellCommand;
use myenv_core::utc_now_rfc3339;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::process::{Child, Stdio};
use std::time::Instant;

/// Telemetry and status snapshot for a single supervised child process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupervisedProcessInfo {
    pub id: String,
    pub pid: u32,
    pub executable: String,
    pub running: bool,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub started_at_utc: String,
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::os::windows::io::AsRawHandle;
    use std::ptr;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, FILETIME, HANDLE, STILL_ACTIVE,
    };
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// RAII wrapper owning a Win32 Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
    #[derive(Debug)]
    pub struct JobObjectHandle(HANDLE);

    // SAFETY: Win32 Job Object kernel handles are process-global (not thread-affine) and are
    // strictly synchronized behind `&mut ProcessSupervisor` / `Mutex<ProcessSupervisor>`.
    unsafe impl Send for JobObjectHandle {}
    unsafe impl Sync for JobObjectHandle {}

    impl JobObjectHandle {
        pub fn create_kill_on_close() -> MyEnvResult<Self> {
            // SAFETY: Creates an unnamed Job Object with default security attributes.
            let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
            if raw.is_null() {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!("Win32 CreateJobObjectW failed (error {err})"),
                )
                .with_detail("win32_error", Value::from(err)));
            }

            let guard = Self(raw);

            // SAFETY: Zero-initialized POD Win32 struct with explicit `KILL_ON_JOB_CLOSE` limit flag.
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let ok = unsafe {
                SetInformationJobObject(
                    guard.0,
                    JobObjectExtendedLimitInformation,
                    (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast::<c_void>(),
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
            };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!(
                        "Win32 SetInformationJobObject(KILL_ON_JOB_CLOSE) failed (error {err})"
                    ),
                )
                .with_detail("win32_error", Value::from(err)));
            }

            Ok(guard)
        }

        pub fn assign_child(&self, child: &Child) -> MyEnvResult<()> {
            let child_handle = child.as_raw_handle() as HANDLE;
            // SAFETY: `self.0` is an open Job Object handle and `child_handle` is a live `Child` handle.
            let ok = unsafe { AssignProcessToJobObject(self.0, child_handle) };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!(
                        "Win32 AssignProcessToJobObject failed for PID {} (error {err})",
                        child.id()
                    ),
                )
                .with_detail("pid", Value::from(child.id()))
                .with_detail("win32_error", Value::from(err)));
            }
            Ok(())
        }
    }

    impl Drop for JobObjectHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Closing the Job Object triggers `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`,
                // ensuring zero orphan child or grandchild processes survive.
                unsafe {
                    CloseHandle(self.0);
                }
                self.0 = ptr::null_mut();
            }
        }
    }

    fn filetime_to_100ns(ft: FILETIME) -> u64 {
        (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime)
    }

    pub fn query_child_cpu_time_100ns(child: &Child) -> u64 {
        let handle = child.as_raw_handle() as HANDLE;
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
        // SAFETY: `handle` belongs to a live `Child` owned by `ProcessSupervisor`.
        let ok =
            unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
        if ok != 0 {
            filetime_to_100ns(kernel).saturating_add(filetime_to_100ns(user))
        } else {
            0
        }
    }

    pub fn query_child_memory_bytes(child: &Child) -> u64 {
        let handle = child.as_raw_handle() as HANDLE;
        // SAFETY: POD Win32 struct initialized with `cb` byte size.
        let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { zeroed() };
        counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = unsafe {
            K32GetProcessMemoryInfo(
                handle,
                &mut counters,
                size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            )
        };
        if ok != 0 {
            counters.WorkingSetSize as u64
        } else {
            0
        }
    }

    /// Returns `true` if `pid` is still active according to Win32 `OpenProcess` + `GetExitCodeProcess`.
    pub fn is_pid_running(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        // SAFETY: Read-only limited query open for exit status check.
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return false;
        }
        let mut exit_code: u32 = 0;
        let ok = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
        unsafe {
            CloseHandle(handle);
        }
        ok != 0 && exit_code == STILL_ACTIVE as u32
    }
}

#[cfg(not(windows))]
mod win {
    use super::*;

    #[derive(Debug)]
    pub struct JobObjectHandle;

    impl JobObjectHandle {
        pub fn create_kill_on_close() -> MyEnvResult<Self> {
            Ok(Self)
        }

        pub fn assign_child(&self, _child: &Child) -> MyEnvResult<()> {
            Ok(())
        }
    }

    pub fn query_child_cpu_time_100ns(_child: &Child) -> u64 {
        0
    }

    pub fn query_child_memory_bytes(_child: &Child) -> u64 {
        0
    }

    pub fn is_pid_running(_pid: u32) -> bool {
        false
    }
}

pub use win::is_pid_running;

#[derive(Debug)]
struct ManagedProcess {
    id: String,
    pid: u32,
    executable: String,
    started_at_utc: String,
    child: Child,
    last_sample_at: Instant,
    last_cpu_time_100ns: u64,
    last_cpu_percent: f32,
    last_memory_bytes: u64,
}

/// Manages child service processes bound to a Win32 Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`)
/// with real-time Win32 CPU and working-set RAM sampling.
#[derive(Debug)]
pub struct ProcessSupervisor {
    job_object: Option<win::JobObjectHandle>,
    processes: BTreeMap<String, ManagedProcess>,
}

impl ProcessSupervisor {
    /// Creates a new supervisor backed by a dedicated Win32 `KILL_ON_JOB_CLOSE` Job Object.
    pub fn new() -> MyEnvResult<Self> {
        let job_object = win::JobObjectHandle::create_kill_on_close()?;
        Ok(Self {
            job_object: Some(job_object),
            processes: BTreeMap::new(),
        })
    }

    /// Spawns a non-shell child process via [`NonShellCommand`], assigns it to the Win32 Job Object,
    /// and begins tracking its telemetry.
    pub fn spawn_managed(
        &mut self,
        id: impl Into<String>,
        cmd: &NonShellCommand,
    ) -> MyEnvResult<SupervisedProcessInfo> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Supervised process id must not be empty",
            ));
        }

        if let Some(existing) = self.processes.get_mut(&id) {
            let still_running = matches!(existing.child.try_wait(), Ok(None));
            if still_running {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!(
                        "Supervised process '{id}' is already running (PID {})",
                        existing.pid
                    ),
                )
                .with_detail("id", Value::String(id))
                .with_detail("pid", Value::from(existing.pid)));
            }
            self.processes.remove(&id);
        }

        let mut std_cmd = cmd.build_std_command()?;
        std_cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let mut child = std_cmd.spawn().map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("Failed spawning '{}': {e}", cmd.executable()),
            )
            .with_detail("executable", Value::String(cmd.executable().to_string()))
        })?;

        if let Some(job) = &self.job_object {
            if let Err(assign_err) = job.assign_child(&child) {
                // Prevent unmanaged orphan if Job Object assignment fails.
                let _ = child.kill();
                let _ = child.wait();
                return Err(assign_err);
            }
        }

        let pid = child.id();
        let started_at_utc = utc_now_rfc3339();
        let initial_cpu_100ns = win::query_child_cpu_time_100ns(&child);
        let initial_memory_bytes = win::query_child_memory_bytes(&child);
        let executable = cmd.executable().to_string();

        let info = SupervisedProcessInfo {
            id: id.clone(),
            pid,
            executable: executable.clone(),
            running: true,
            cpu_percent: 0.0,
            memory_bytes: initial_memory_bytes,
            started_at_utc: started_at_utc.clone(),
        };

        self.processes.insert(
            id.clone(),
            ManagedProcess {
                id,
                pid,
                executable,
                started_at_utc,
                child,
                last_sample_at: Instant::now(),
                last_cpu_time_100ns: initial_cpu_100ns,
                last_cpu_percent: 0.0,
                last_memory_bytes: initial_memory_bytes,
            },
        );

        Ok(info)
    }

    /// Samples live running state, Win32 working-set RAM (`GetProcessMemoryInfo`), and
    /// delta CPU usage (`GetProcessTimes`) for a managed process.
    pub fn sample_metrics(&mut self, id: &str) -> MyEnvResult<SupervisedProcessInfo> {
        let proc = self.processes.get_mut(id).ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("Supervised process '{id}' is not registered"),
            )
            .with_detail("id", Value::String(id.to_string()))
        })?;

        let running = matches!(proc.child.try_wait(), Ok(None));
        if running {
            let now = Instant::now();
            let current_cpu_100ns = win::query_child_cpu_time_100ns(&proc.child);
            let memory_bytes = win::query_child_memory_bytes(&proc.child);

            let wall_100ns = now
                .saturating_duration_since(proc.last_sample_at)
                .as_nanos()
                / 100;
            let cpu_delta_100ns = current_cpu_100ns.saturating_sub(proc.last_cpu_time_100ns);
            let logical_cpus = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1) as f64;

            let cpu_percent = if wall_100ns > 0 {
                let normalized =
                    (cpu_delta_100ns as f64 / (wall_100ns as f64 * logical_cpus)) * 100.0;
                normalized.clamp(0.0, 100.0) as f32
            } else {
                proc.last_cpu_percent
            };

            proc.last_sample_at = now;
            proc.last_cpu_time_100ns = current_cpu_100ns;
            proc.last_cpu_percent = cpu_percent;
            proc.last_memory_bytes = memory_bytes;
        } else {
            proc.last_cpu_percent = 0.0;
            proc.last_memory_bytes = 0;
        }

        Ok(SupervisedProcessInfo {
            id: proc.id.clone(),
            pid: proc.pid,
            executable: proc.executable.clone(),
            running,
            cpu_percent: proc.last_cpu_percent,
            memory_bytes: proc.last_memory_bytes,
            started_at_utc: proc.started_at_utc.clone(),
        })
    }

    /// Terminates and reaps a single managed process cleanly.
    pub fn stop_managed(&mut self, id: &str) -> MyEnvResult<()> {
        let mut proc = self.processes.remove(id).ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("Supervised process '{id}' is not registered"),
            )
            .with_detail("id", Value::String(id.to_string()))
        })?;

        if matches!(proc.child.try_wait(), Ok(None)) {
            if let Err(err) = proc.child.kill() {
                if err.kind() != std::io::ErrorKind::InvalidInput {
                    return Err(MyEnvError::from_io(
                        format!(
                            "Failed stopping supervised process '{id}' (PID {})",
                            proc.pid
                        ),
                        err,
                    ));
                }
            }
        }
        let _ = proc.child.wait();
        Ok(())
    }

    /// Terminates and reaps every currently managed child process while keeping the
    /// supervisor and its Job Object ready for future spawns.
    pub fn stop_all(&mut self) {
        let keys: Vec<String> = self.processes.keys().cloned().collect();
        for key in keys {
            if let Some(mut proc) = self.processes.remove(&key) {
                if matches!(proc.child.try_wait(), Ok(None)) {
                    let _ = proc.child.kill();
                }
                let _ = proc.child.wait();
            }
        }
    }

    /// Returns freshly sampled telemetry for every supervised process sorted by ID.
    pub fn list_processes(&mut self) -> Vec<SupervisedProcessInfo> {
        let keys: Vec<String> = self.processes.keys().cloned().collect();
        let mut out = Vec::with_capacity(keys.len());
        for key in keys {
            if let Ok(info) = self.sample_metrics(&key) {
                out.push(info);
            }
        }
        out
    }
}

impl Drop for ProcessSupervisor {
    fn drop(&mut self) {
        // Close the Win32 Job Object handle FIRST so `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`
        // terminates every assigned process tree immediately at the kernel level.
        let had_job = self.job_object.take().is_some();

        for (_, mut proc) in std::mem::take(&mut self.processes) {
            if !had_job || !cfg!(windows) {
                let _ = proc.child.kill();
            }
            // Wait for OS process teardown to guarantee 0 zombies/orphans before drop returns.
            let _ = proc.child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    fn benign_ping_command() -> NonShellCommand {
        NonShellCommand::new(r"C:\Windows\System32\ping.exe")
            .unwrap()
            .args(["-n", "30", "127.0.0.1"])
            .unwrap()
    }

    #[test]
    fn job_object_supervisor_samples_metrics_and_kills_children_on_drop_with_zero_orphans() {
        let mut supervisor = ProcessSupervisor::new().expect("Job Object creation must succeed");
        let cmd = benign_ping_command();

        let spawned = supervisor
            .spawn_managed("ping-drop-test", &cmd)
            .expect("Spawning benign ping.exe via NonShellCommand must succeed");
        assert_eq!(spawned.id, "ping-drop-test");
        assert!(spawned.pid > 0);
        assert!(spawned.running);
        assert!(!spawned.started_at_utc.is_empty());

        // Give the child process a moment to initialize memory and execute a ping tick.
        thread::sleep(Duration::from_millis(120));

        let sampled = supervisor
            .sample_metrics("ping-drop-test")
            .expect("sample_metrics must succeed");
        assert!(sampled.running, "Expected ping.exe to still be running");
        assert!(
            sampled.memory_bytes > 0,
            "Expected non-zero WorkingSetSize from GetProcessMemoryInfo"
        );
        assert!(sampled.cpu_percent >= 0.0 && sampled.cpu_percent <= 100.0);

        let listed = supervisor.list_processes();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].pid, spawned.pid);

        let pid = spawned.pid;
        assert!(
            is_pid_running(pid),
            "PID {pid} should be active before drop"
        );

        // Drop supervisor WITHOUT calling stop_managed -> Win32 KILL_ON_JOB_CLOSE must terminate child!
        drop(supervisor);

        assert!(
            !is_pid_running(pid),
            "Orphan process detected! PID {pid} survived ProcessSupervisor drop"
        );
    }

    #[test]
    fn stop_managed_and_stop_all_terminate_cleanly_without_orphans() {
        let mut supervisor = ProcessSupervisor::new().expect("Job Object creation must succeed");
        let cmd = benign_ping_command();

        let proc_a = supervisor.spawn_managed("ping-a", &cmd).unwrap();
        let proc_b = supervisor.spawn_managed("ping-b", &cmd).unwrap();

        // Duplicate running ID must be rejected cleanly
        let dup_err = supervisor.spawn_managed("ping-a", &cmd).unwrap_err();
        assert_eq!(dup_err.code, ErrorCode::ErrProcessStartFailed);

        // Stop ping-a individually; ping-b must stay running
        supervisor.stop_managed("ping-a").unwrap();
        assert!(
            !is_pid_running(proc_a.pid),
            "ping-a PID {} should have exited after stop_managed",
            proc_a.pid
        );
        assert!(
            is_pid_running(proc_b.pid),
            "ping-b PID {} should still be running",
            proc_b.pid
        );

        // Stop all remaining processes
        supervisor.stop_all();
        assert!(
            !is_pid_running(proc_b.pid),
            "ping-b PID {} should have exited after stop_all",
            proc_b.pid
        );
        assert!(supervisor.list_processes().is_empty());

        // Stopping a nonexistent ID returns structured error
        let missing_err = supervisor.stop_managed("nonexistent").unwrap_err();
        assert_eq!(missing_err.code, ErrorCode::ErrProcessStartFailed);
    }
}
