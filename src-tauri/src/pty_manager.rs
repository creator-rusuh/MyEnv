use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::new_uuid_v4;
use myenv_helper::reject_reparse_points_in_ancestry;
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Maximum concurrent embedded ConPTY sessions permitted per MyEnv desktop instance.
pub const MAX_PTY_SESSIONS: usize = 8;

/// Maximum UTF-8 byte payload accepted in a single `pty_write` IPC call (64 KiB).
pub const MAX_PTY_WRITE_BYTES: usize = 65_536;

/// Clamped terminal geometry bounds matching the Phase 2 architecture spec.
pub const MIN_PTY_COLS: u16 = 20;
pub const MAX_PTY_COLS: u16 = 400;
pub const MIN_PTY_ROWS: u16 = 5;
pub const MAX_PTY_ROWS: u16 = 150;

/// Output batching flush interval (`38ms`, strictly inside the `32–50ms` IPC batching budget).
pub const PTY_BATCH_FLUSH_INTERVAL: Duration = Duration::from_millis(38);

/// Maximum UTF-8 bytes accumulated and emitted per paced ConPTY IPC batch (64 KiB).
pub const MAX_PTY_BATCH_BYTES: usize = 65_536;

/// Bounded reader-to-flusher channel capacity (64 chunks of up to 4 KiB each) so stdout floods
/// stall `reader.read()` and propagate OS-level ConPTY pipe backpressure cleanly.
pub const PTY_CHANNEL_CAPACITY: usize = 64;

/// Maximum wait duration while reaping a terminated ConPTY child during `kill()` / `Drop`.
const PTY_REAP_TIMEOUT: Duration = Duration::from_secs(3);

/// Sleep slice used while pacing a full batch so `active.terminated` wakes quickly on `kill()`.
const PTY_PACE_POLL_SLICE: Duration = Duration::from_millis(10);

#[cfg(windows)]
mod win_platform {
    use super::*;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE,
    };
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_LocalAppData, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_Windows,
        SHGetKnownFolderPath,
    };

    /// RAII guard for a Win32 process kernel handle opened via `OpenProcess`.
    struct ProcessHandleGuard(HANDLE);

    impl Drop for ProcessHandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is an exclusively owned handle returned by `OpenProcess`.
                unsafe {
                    CloseHandle(self.0);
                }
                self.0 = ptr::null_mut();
            }
        }
    }

    /// RAII guard owning a Win32 Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
    /// Closing this handle (or terminating `myenv.exe`, even under `panic = "abort"`) immediately
    /// terminates every assigned ConPTY shell and all of its descendant processes.
    #[derive(Debug)]
    pub(super) struct JobObjectGuard(HANDLE);

    // SAFETY: Win32 Job Object kernel handles are process-global (not thread-affine) and are
    // synchronized behind `Mutex<Option<JobObjectGuard>>` in `PtyManager`.
    unsafe impl Send for JobObjectGuard {}
    unsafe impl Sync for JobObjectGuard {}

    impl JobObjectGuard {
        pub(super) fn create_kill_on_close() -> MyEnvResult<Self> {
            // SAFETY: Creates an unnamed Job Object with default security attributes.
            let raw = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
            if raw.is_null() {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!("Win32 CreateJobObjectW for PTY manager failed (error {err})"),
                )
                .with_detail("win32_error", Value::from(err)));
            }

            let guard = Self(raw);

            // SAFETY: Zero-initialized POD Win32 struct with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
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
                        "Win32 SetInformationJobObject(KILL_ON_JOB_CLOSE) for PTY manager failed (error {err})"
                    ),
                )
                .with_detail("win32_error", Value::from(err)));
            }

            Ok(guard)
        }

        pub(super) fn assign_pid(&self, pid: u32) -> MyEnvResult<()> {
            if pid == 0 {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    "Cannot assign invalid PID 0 to PTY Win32 Job Object",
                ));
            }

            // SAFETY: Requests strictly the minimal rights required by `AssignProcessToJobObject`.
            let proc_handle = unsafe { OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid) };
            if proc_handle.is_null() {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!(
                        "Win32 OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE) failed for PTY PID {pid} (error {err})"
                    ),
                )
                .with_detail("pid", Value::from(pid))
                .with_detail("win32_error", Value::from(err)));
            }
            let proc_guard = ProcessHandleGuard(proc_handle);

            // SAFETY: Both `self.0` and `proc_guard.0` are live valid Win32 kernel handles.
            let ok = unsafe { AssignProcessToJobObject(self.0, proc_guard.0) };
            if ok == 0 {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!(
                        "Win32 AssignProcessToJobObject failed for PTY PID {pid} (error {err})"
                    ),
                )
                .with_detail("pid", Value::from(pid))
                .with_detail("win32_error", Value::from(err)));
            }

            Ok(())
        }
    }

    impl Drop for JobObjectGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Closing the Job Object triggers `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
                unsafe {
                    CloseHandle(self.0);
                }
                self.0 = ptr::null_mut();
            }
        }
    }

    struct CoTaskMemGuard(*mut u16);

    impl Drop for CoTaskMemGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Pointer was allocated by `SHGetKnownFolderPath`.
                unsafe {
                    CoTaskMemFree(self.0.cast::<c_void>());
                }
                self.0 = ptr::null_mut();
            }
        }
    }

    fn resolve_known_folder(folder_id: &GUID) -> Option<PathBuf> {
        let mut wide_path: *mut u16 = ptr::null_mut();
        // SAFETY: `folder_id` is a valid Win32 KNOWNFOLDERID GUID and `wide_path` is freed via RAII.
        let hr = unsafe { SHGetKnownFolderPath(folder_id, 0, ptr::null_mut(), &mut wide_path) };
        let _guard = CoTaskMemGuard(wide_path);
        if hr < 0 || wide_path.is_null() {
            return None;
        }

        // SAFETY: `SHGetKnownFolderPath` returns a null-terminated UTF-16 string on success.
        let mut len = 0usize;
        unsafe {
            while *wide_path.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(wide_path, len);
            let path = String::from_utf16_lossy(slice);
            if path.trim().is_empty() {
                None
            } else {
                Some(PathBuf::from(path))
            }
        }
    }

    pub(super) fn known_windows_dir() -> Option<PathBuf> {
        resolve_known_folder(&FOLDERID_Windows)
    }

    pub(super) fn known_program_files_dir() -> Option<PathBuf> {
        resolve_known_folder(&FOLDERID_ProgramFiles)
    }

    pub(super) fn known_program_files_x86_dir() -> Option<PathBuf> {
        resolve_known_folder(&FOLDERID_ProgramFilesX86)
    }

    pub(super) fn known_local_app_data_dir() -> Option<PathBuf> {
        resolve_known_folder(&FOLDERID_LocalAppData)
    }
}

#[cfg(not(windows))]
mod win_platform {
    use super::*;

    #[derive(Debug)]
    pub(super) struct JobObjectGuard;

    impl JobObjectGuard {
        pub(super) fn create_kill_on_close() -> MyEnvResult<Self> {
            Ok(Self)
        }

        pub(super) fn assign_pid(&self, _pid: u32) -> MyEnvResult<()> {
            Ok(())
        }
    }

    pub(super) fn known_windows_dir() -> Option<PathBuf> {
        None
    }

    pub(super) fn known_program_files_dir() -> Option<PathBuf> {
        None
    }

    pub(super) fn known_program_files_x86_dir() -> Option<PathBuf> {
        None
    }

    pub(super) fn known_local_app_data_dir() -> Option<PathBuf> {
        None
    }
}

/// Strictly allowlisted embedded terminal shell kinds (never arbitrary user executable paths).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PtyShellKind {
    #[serde(rename = "pwsh")]
    Pwsh,
    #[serde(rename = "powershell")]
    Powershell,
    #[serde(rename = "git_bash", alias = "git-bash")]
    GitBash,
}

impl PtyShellKind {
    /// Parses a strictly allowlisted shell identifier (`pwsh`, `powershell`, `git_bash`, or `git-bash`).
    /// Rejects arbitrary executable paths or shell wrappers with [`ErrorCode::ErrShellInvocationForbidden`].
    pub fn parse(raw: &str) -> MyEnvResult<Self> {
        match raw.trim() {
            "pwsh" => Ok(Self::Pwsh),
            "powershell" => Ok(Self::Powershell),
            "git_bash" | "git-bash" => Ok(Self::GitBash),
            other => Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                format!(
                    "Unsupported PTY shell '{other}'. Allowed shells: pwsh, powershell, git_bash"
                ),
            )
            .with_hint("Select PowerShell 7 (pwsh), Windows PowerShell (powershell), or Git Bash (git_bash).")
            .with_detail("shell", Value::String(other.to_string()))),
        }
    }
}

/// Streaming PTY output & exit event pushed over a Tauri v2 `Channel<PtyOutputEvent>`.
///
/// Exact JSON contract (`src/lib/phase2Ipc.ts`):
/// - `{ "event": "output", "data": "..." }`
/// - `{ "event": "exit", "exitCode": 0 | null }`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum PtyOutputEvent {
    Output {
        data: String,
    },
    #[serde(rename_all = "camelCase")]
    Exit {
        exit_code: Option<i32>,
    },
}

/// Metadata returned immediately when a real Windows ConPTY session is spawned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PtySessionInfo {
    pub session_id: String,
    pub shell_label: String,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
}

struct ResolvedShell {
    executable: PathBuf,
    args: Vec<String>,
    label: &'static str,
}

struct ActivePtySession {
    master: Mutex<Option<Box<dyn MasterPty + Send>>>,
    writer: Mutex<Option<Box<dyn Write + Send>>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
    pid: Option<u32>,
    initial_dsr_answered: AtomicBool,
    terminated: AtomicBool,
    exited: Arc<(Mutex<bool>, Condvar)>,
}

impl ActivePtySession {
    fn write_bytes(&self, bytes: &[u8]) -> MyEnvResult<()> {
        if self.terminated.load(Ordering::Acquire) {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                "Cannot write to a terminated PTY session",
            ));
        }

        let mut guard = self
            .writer
            .lock()
            .map_err(|_| MyEnvError::internal("PTY writer mutex poisoned"))?;
        let Some(writer) = guard.as_mut() else {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                "PTY session input pipe is already closed",
            ));
        };

        writer
            .write_all(bytes)
            .map_err(|e| MyEnvError::from_io("Failed writing to ConPTY stdin", e))?;
        writer
            .flush()
            .map_err(|e| MyEnvError::from_io("Failed flushing ConPTY stdin", e))?;
        Ok(())
    }

    /// Replies once to ConPTY's `PSEUDOCONSOLE_INHERIT_CURSOR` startup DSR query (`\x1b[6n`)
    /// so `conhost.exe` never stalls waiting for a cursor report before streaming or closing.
    #[cfg(windows)]
    fn answer_initial_dsr_if_needed(&self) {
        if self
            .initial_dsr_answered
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            if let Ok(mut guard) = self.writer.lock() {
                if let Some(writer) = guard.as_mut() {
                    let _ = writer.write_all(b"\x1b[1;1R");
                    let _ = writer.flush();
                }
            }
        }
    }

    fn resize(&self, cols: u16, rows: u16) -> MyEnvResult<()> {
        if self.terminated.load(Ordering::Acquire) {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                "Cannot resize a terminated PTY session",
            ));
        }

        let guard = self
            .master
            .lock()
            .map_err(|_| MyEnvError::internal("PTY master mutex poisoned"))?;
        let Some(master) = guard.as_ref() else {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                "PTY master handle is already closed",
            ));
        };

        master
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| MyEnvError::internal(format!("Failed resizing ConPTY: {e}")))?;
        Ok(())
    }

    fn terminate_handles_and_kill(&self) {
        self.terminated.store(true, Ordering::Release);

        // 0. If ConPTY is still waiting on its initial `INHERIT_CURSOR` DSR handshake,
        //    answer it before closing handles so `ClosePseudoConsole` never blocks.
        #[cfg(windows)]
        self.answer_initial_dsr_if_needed();

        // 1. Terminate child process first.
        if let Ok(mut killer) = self.killer.lock() {
            let _ = killer.kill();
        }

        // 2. Close writer and master pseudo-console handle (`ClosePseudoConsole`) so reader unblocks.
        if let Ok(mut writer) = self.writer.lock() {
            *writer = None;
        }
        if let Ok(mut master) = self.master.lock() {
            *master = None;
        }
    }

    fn terminate_and_reap(&self) {
        self.terminate_handles_and_kill();

        // 3. Wait cleanly for the background reaper thread to complete `child.wait()`.
        let (lock, cvar) = &*self.exited;
        if let Ok(mut done) = lock.lock() {
            let deadline = Instant::now() + PTY_REAP_TIMEOUT;
            while !*done {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                match cvar.wait_timeout(done, remaining) {
                    Ok((guard, timeout_res)) => {
                        done = guard;
                        if timeout_res.timed_out() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    }
}

fn signal_exited(exited: &Arc<(Mutex<bool>, Condvar)>) {
    let (lock, cvar) = &**exited;
    if let Ok(mut done) = lock.lock() {
        *done = true;
        cvar.notify_all();
    }
}

/// RAII cleanup guard ensuring any spawned ConPTY child is killed and reaped if post-spawn setup
/// fails or if `PtyManager` enters shutdown mid-spawn.
struct PartialSpawnGuard {
    child: Option<Box<dyn portable_pty::Child + Send + Sync>>,
    master: Option<Box<dyn MasterPty + Send>>,
    writer: Option<Box<dyn Write + Send>>,
}

impl Drop for PartialSpawnGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            self.writer = None;
            self.master = None;
            let _ = child.wait();
        } else {
            self.writer = None;
            self.master = None;
        }
    }
}

/// RAII reaper guard moved into the background flusher thread so even thread-spawn failure or
/// unexpected unwind kills/reaps the child and unblocks any `terminate_and_reap()` waiter.
struct ChildReapGuard {
    child: Option<Box<dyn portable_pty::Child + Send + Sync>>,
    exited: Arc<(Mutex<bool>, Condvar)>,
}

impl ChildReapGuard {
    fn wait_and_disarm(&mut self) -> Option<i32> {
        let code = self
            .child
            .take()
            .and_then(|mut c| c.wait().ok().map(|s| s.exit_code() as i32));
        signal_exited(&self.exited);
        code
    }
}

impl Drop for ChildReapGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        signal_exited(&self.exited);
    }
}

struct SessionTable {
    sessions: HashMap<String, Arc<ActivePtySession>>,
    in_flight_spawns: usize,
}

/// Manages real Windows ConPTY terminal sessions backed by `portable-pty` with bounded
/// backpressure, strict `38ms` channel batching, Win32 `KILL_ON_JOB_CLOSE` Job Object isolation,
/// strict shell/CWD hardening, session/payload limits, and zero-orphan cleanup on drop.
pub struct PtyManager {
    default_projects_dir: PathBuf,
    default_data_dir: PathBuf,
    table: Arc<Mutex<SessionTable>>,
    shutting_down: AtomicBool,
    job_object: Mutex<Option<win_platform::JobObjectGuard>>,
    job_init_error: Option<String>,
}

impl PtyManager {
    pub fn new(default_projects_dir: PathBuf, default_data_dir: PathBuf) -> Self {
        let (job_object, job_init_error) =
            match win_platform::JobObjectGuard::create_kill_on_close() {
                Ok(guard) => (Some(guard), None),
                Err(err) => (None, Some(err.message)),
            };

        Self {
            default_projects_dir,
            default_data_dir,
            table: Arc::new(Mutex::new(SessionTable {
                sessions: HashMap::new(),
                in_flight_spawns: 0,
            })),
            shutting_down: AtomicBool::new(false),
            job_object: Mutex::new(job_object),
            job_init_error,
        }
    }

    /// Returns `true` once `kill_all()` has started shutting down this PTY manager.
    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down.load(Ordering::SeqCst)
    }

    fn assign_child_to_job(&self, pid: Option<u32>) -> MyEnvResult<()> {
        #[cfg(windows)]
        {
            if let Some(ref err_msg) = self.job_init_error {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!("PTY Win32 Job Object unavailable: {err_msg}"),
                ));
            }

            let Some(child_pid) = pid else {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    "Spawned ConPTY child process did not expose a valid Windows PID",
                ));
            };

            let guard = self
                .job_object
                .lock()
                .map_err(|_| MyEnvError::internal("PTY Job Object mutex poisoned"))?;
            if self.shutting_down.load(Ordering::SeqCst) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    "Cannot attach PTY child process while MyEnv is shutting down",
                ));
            }
            let Some(job) = guard.as_ref() else {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    "PTY Win32 Job Object is closed because MyEnv is shutting down",
                ));
            };
            job.assign_pid(child_pid)?;
        }
        #[cfg(not(windows))]
        {
            let _ = (&self.job_init_error, &self.job_object, pid);
        }
        Ok(())
    }

    /// Clamps requested terminal geometry into safe bounds (`cols: 20..=400`, `rows: 5..=150`).
    pub fn clamp_dimensions(cols: u16, rows: u16) -> (u16, u16) {
        (
            cols.clamp(MIN_PTY_COLS, MAX_PTY_COLS),
            rows.clamp(MIN_PTY_ROWS, MAX_PTY_ROWS),
        )
    }

    /// Spawns a real Windows ConPTY shell session and streams `38ms`-batched UTF-8 output + exit
    /// events through `on_event`.
    pub fn spawn_with_callback(
        &self,
        cols: u16,
        rows: u16,
        cwd: Option<&str>,
        shell: Option<PtyShellKind>,
        on_event: Arc<dyn Fn(PtyOutputEvent) + Send + Sync>,
    ) -> MyEnvResult<PtySessionInfo> {
        if self.shutting_down.load(Ordering::SeqCst) {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                "Cannot spawn PTY session while MyEnv is shutting down",
            ));
        }

        let (clamped_cols, clamped_rows) = Self::clamp_dimensions(cols, rows);
        let resolved_cwd = self.resolve_and_validate_cwd(cwd)?;
        let resolved_shell = resolve_shell_executable(shell.unwrap_or(PtyShellKind::Pwsh))?;

        // Reserve a slot atomically BEFORE spawning OS processes to enforce `MAX_PTY_SESSIONS = 8`
        // and reject spawns once shutdown has begun.
        {
            let mut guard = self
                .table
                .lock()
                .map_err(|_| MyEnvError::internal("PTY session table mutex poisoned"))?;
            if self.shutting_down.load(Ordering::SeqCst) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    "Cannot spawn PTY session while MyEnv is shutting down",
                ));
            }
            if guard.sessions.len() + guard.in_flight_spawns >= MAX_PTY_SESSIONS {
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!("Maximum concurrent PTY session limit ({MAX_PTY_SESSIONS}) reached"),
                )
                .with_hint("Close an existing terminal tab before opening a new shell session.")
                .with_detail("maxSessions", Value::from(MAX_PTY_SESSIONS)));
            }
            guard.in_flight_spawns += 1;
        }

        // RAII guard ensures `in_flight_spawns` is always decremented if spawning fails.
        struct InFlightGuard {
            table: Arc<Mutex<SessionTable>>,
            committed: bool,
        }
        impl Drop for InFlightGuard {
            fn drop(&mut self) {
                if !self.committed {
                    if let Ok(mut guard) = self.table.lock() {
                        guard.in_flight_spawns = guard.in_flight_spawns.saturating_sub(1);
                    }
                }
            }
        }
        let mut reservation = InFlightGuard {
            table: Arc::clone(&self.table),
            committed: false,
        };

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: clamped_rows,
                cols: clamped_cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!("Failed opening Windows ConPTY pair: {e}"),
                )
            })?;

        let mut cmd = CommandBuilder::new(&resolved_shell.executable);
        cmd.args(&resolved_shell.args);
        cmd.cwd(&resolved_cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let child = pair.slave.spawn_command(cmd).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "Failed spawning PTY shell '{}': {e}",
                    resolved_shell.executable.display()
                ),
            )
        })?;
        // CRITICAL: Drop slave handle immediately so ConPTY reader observes clean EOF on exit.
        drop(pair.slave);

        let mut partial = PartialSpawnGuard {
            child: Some(child),
            master: Some(pair.master),
            writer: None,
        };

        let pid = partial.child.as_ref().and_then(|c| c.process_id());
        let killer = partial
            .child
            .as_ref()
            .ok_or_else(|| MyEnvError::internal("Spawned PTY child missing from guard"))?
            .clone_killer();

        // Bind every spawned ConPTY shell PID to our `KILL_ON_JOB_CLOSE` Win32 Job Object so even
        // `panic = "abort"` or grandchild trees leave 0 orphan processes.
        self.assign_child_to_job(pid)?;

        let reader = partial
            .master
            .as_ref()
            .ok_or_else(|| MyEnvError::internal("PTY master handle missing from guard"))?
            .try_clone_reader()
            .map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!("Failed cloning ConPTY reader stream: {e}"),
                )
            })?;
        let writer = partial
            .master
            .as_mut()
            .ok_or_else(|| MyEnvError::internal("PTY master handle missing from guard"))?
            .take_writer()
            .map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!("Failed acquiring ConPTY writer stream: {e}"),
                )
            })?;
        partial.writer = Some(writer);

        let session_id = format!("pty-{}", new_uuid_v4());
        let exited = Arc::new((Mutex::new(false), Condvar::new()));

        let active = Arc::new(ActivePtySession {
            master: Mutex::new(partial.master.take()),
            writer: Mutex::new(partial.writer.take()),
            killer: Mutex::new(killer),
            pid,
            initial_dsr_answered: AtomicBool::new(false),
            terminated: AtomicBool::new(false),
            exited: Arc::clone(&exited),
        });

        // Satisfy `portable-pty` ConPTY `PSEUDOCONSOLE_INHERIT_CURSOR` DSR handshake immediately
        // before returning, so neither initial `pty_write` nor rapid `pty_kill` can race it.
        #[cfg(windows)]
        active.answer_initial_dsr_if_needed();

        {
            let mut guard = self
                .table
                .lock()
                .map_err(|_| MyEnvError::internal("PTY session table mutex poisoned"))?;
            if self.shutting_down.load(Ordering::SeqCst) {
                drop(guard);
                active.terminate_handles_and_kill();
                drop(partial);
                signal_exited(&exited);
                return Err(MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    "Cannot register PTY session while MyEnv is shutting down",
                ));
            }
            guard.in_flight_spawns = guard.in_flight_spawns.saturating_sub(1);
            guard
                .sessions
                .insert(session_id.clone(), Arc::clone(&active));
            reservation.committed = true;
        }

        // Start bounded reader -> paced 38ms batch flusher pipeline with OS backpressure.
        let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(PTY_CHANNEL_CAPACITY);
        let short_id = session_id.chars().take(12).collect::<String>();

        let reader_active = Arc::clone(&active);
        let reader_thread_name = format!("myenv-pty-rd-{short_id}");
        if let Err(err) = thread::Builder::new()
            .name(reader_thread_name)
            .spawn(move || {
                run_pty_reader_loop(reader, tx, reader_active);
            })
        {
            if let Ok(mut guard) = self.table.lock() {
                guard.sessions.remove(&session_id);
            }
            active.terminate_handles_and_kill();
            drop(partial);
            signal_exited(&exited);
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("Failed spawning PTY reader thread: {err}"),
            ));
        }

        let child_reap_guard = ChildReapGuard {
            child: partial.child.take(),
            exited: Arc::clone(&exited),
        };
        let flusher_table = Arc::clone(&self.table);
        let flusher_session_id = session_id.clone();
        let flusher_active = Arc::clone(&active);
        let flusher_thread_name = format!("myenv-pty-fl-{short_id}");
        if let Err(err) = thread::Builder::new()
            .name(flusher_thread_name)
            .spawn(move || {
                run_pty_flusher_and_reaper(
                    rx,
                    child_reap_guard,
                    on_event,
                    flusher_table,
                    flusher_session_id,
                    flusher_active,
                );
            })
        {
            if let Ok(mut guard) = self.table.lock() {
                guard.sessions.remove(&session_id);
            }
            active.terminate_handles_and_kill();
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("Failed spawning PTY flusher thread: {err}"),
            ));
        }

        Ok(PtySessionInfo {
            session_id,
            shell_label: resolved_shell.label.to_string(),
            cwd: resolved_cwd.to_string_lossy().into_owned(),
            cols: clamped_cols,
            rows: clamped_rows,
        })
    }

    /// Writes raw UTF-8 bytes (preserving `\x1b` Escape sequences for Vim/Neovim) to an active PTY.
    /// Enforces `MAX_PTY_WRITE_BYTES` (`65_536` bytes per call).
    pub fn write(&self, session_id: &str, data: &str) -> MyEnvResult<()> {
        if data.len() > MAX_PTY_WRITE_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "PTY write payload ({} bytes) exceeds maximum allowed chunk size ({MAX_PTY_WRITE_BYTES} bytes)",
                    data.len()
                ),
            )
            .with_detail("bytes", Value::from(data.len()))
            .with_detail("maxBytes", Value::from(MAX_PTY_WRITE_BYTES)));
        }

        let session = self.get_session(session_id)?;
        session.write_bytes(data.as_bytes())
    }

    /// Resizes an active ConPTY session after clamping `cols` (`20..=400`) and `rows` (`5..=150`).
    pub fn resize(&self, session_id: &str, cols: u16, rows: u16) -> MyEnvResult<()> {
        let (clamped_cols, clamped_rows) = Self::clamp_dimensions(cols, rows);
        let session = self.get_session(session_id)?;
        session.resize(clamped_cols, clamped_rows)
    }

    /// Terminates and reaps a single PTY session cleanly (idempotent if already exited).
    pub fn kill(&self, session_id: &str) -> MyEnvResult<()> {
        let removed = {
            let mut guard = self
                .table
                .lock()
                .map_err(|_| MyEnvError::internal("PTY session table mutex poisoned"))?;
            guard.sessions.remove(session_id)
        };

        if let Some(session) = removed {
            session.terminate_and_reap();
        }
        Ok(())
    }

    /// Terminates and reaps ALL active PTY sessions and closes the Win32 Job Object so zero
    /// orphan shell or grandchild processes survive app exit.
    pub fn kill_all(&self) {
        // Set `shutting_down` BEFORE draining sessions so any concurrent `spawn_with_callback`
        // aborts cleanly rather than inserting a post-shutdown orphan.
        self.shutting_down.store(true, Ordering::SeqCst);

        let drained: Vec<Arc<ActivePtySession>> = {
            match self.table.lock() {
                Ok(mut guard) => guard.sessions.drain().map(|(_, s)| s).collect(),
                Err(poisoned) => poisoned
                    .into_inner()
                    .sessions
                    .drain()
                    .map(|(_, s)| s)
                    .collect(),
            }
        };

        for session in &drained {
            session.terminated.store(true, Ordering::Release);
            #[cfg(windows)]
            session.answer_initial_dsr_if_needed();
        }

        // Close the Win32 `KILL_ON_JOB_CLOSE` Job Object so the kernel immediately terminates
        // every assigned ConPTY shell and any grandchild process trees.
        match self.job_object.lock() {
            Ok(mut job) => {
                *job = None;
            }
            Err(poisoned) => {
                *poisoned.into_inner() = None;
            }
        }

        for session in drained {
            session.terminate_and_reap();
        }
    }

    /// Returns the number of currently active PTY sessions.
    pub fn active_session_count(&self) -> usize {
        self.table
            .lock()
            .map(|guard| guard.sessions.len())
            .unwrap_or(0)
    }

    /// Returns the OS process ID of an active session when exposed by the platform PTY backend.
    pub fn session_pid(&self, session_id: &str) -> Option<u32> {
        let guard = self.table.lock().ok()?;
        guard.sessions.get(session_id).and_then(|s| s.pid)
    }

    fn get_session(&self, session_id: &str) -> MyEnvResult<Arc<ActivePtySession>> {
        if session_id.trim().is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "PTY sessionId must not be empty",
            ));
        }

        let guard = self
            .table
            .lock()
            .map_err(|_| MyEnvError::internal("PTY session table mutex poisoned"))?;
        guard.sessions.get(session_id).cloned().ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("PTY session '{session_id}' not found or already exited"),
            )
            .with_detail("sessionId", Value::String(session_id.to_string()))
        })
    }

    fn resolve_and_validate_cwd(&self, requested_cwd: Option<&str>) -> MyEnvResult<PathBuf> {
        if let Some(raw) = requested_cwd {
            return validate_explicit_pty_cwd(raw);
        }

        // Default to Projects dir -> DataDir -> current_dir (each verified safe).
        for candidate in [&self.default_projects_dir, &self.default_data_dir] {
            if candidate.is_dir() && validate_existing_dir_safe(candidate).is_ok() {
                return Ok(candidate.clone());
            }
        }

        let current = std::env::current_dir().map_err(|e| {
            MyEnvError::from_io("Failed resolving fallback PTY working directory", e)
        })?;
        validate_existing_dir_safe(&current)?;
        Ok(current)
    }
}

impl Drop for PtyManager {
    fn drop(&mut self) {
        self.kill_all();
    }
}

/// Validates an explicit user-supplied PTY working directory strictly before spawning any shell:
/// rejects empty/NUL, UNC (`\\`), ADS (`:`), `..`/`.`, trailing `.`/space, Windows reserved
/// device names, NTFS symlinks/junctions/reparse points, and non-existent/non-directory paths.
pub fn validate_explicit_pty_cwd(raw: &str) -> MyEnvResult<PathBuf> {
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            "PTY working directory must not be empty or contain NUL bytes",
        ));
    }

    let path = PathBuf::from(raw);
    validate_existing_dir_safe(&path)?;
    Ok(path)
}

fn validate_existing_dir_safe(path: &Path) -> MyEnvResult<()> {
    // 1. Reject UNC, device namespace, ADS, `..`/`.`, trailing `.`/space, relative paths,
    //    and any NTFS symlink/junction/reparse point along ancestry.
    reject_reparse_points_in_ancestry(path)?;

    // 2. Reject Windows reserved DOS device names in any normal component.
    for comp in path.components() {
        if let Component::Normal(seg) = comp {
            let seg_str = seg.to_string_lossy();
            if is_windows_reserved_device_name(&seg_str) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!(
                        "Windows reserved device name '{seg_str}' is forbidden in PTY cwd '{}'",
                        path.display()
                    ),
                ));
            }
        }
    }

    // 3. Must be an existing directory on disk.
    if !path.is_dir() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "PTY working directory '{}' does not exist or is not a directory",
                path.display()
            ),
        )
        .with_detail("cwd", Value::String(path.display().to_string())));
    }

    Ok(())
}

fn is_windows_reserved_device_name(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or(segment)
        .trim_end_matches(' ');
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn is_safe_shell_binary(path: &Path) -> bool {
    if reject_reparse_points_in_ancestry(path).is_err() {
        return false;
    }
    std::fs::symlink_metadata(path)
        .map(|meta| meta.is_file())
        .unwrap_or(false)
}

fn resolve_windows_powershell_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(win_dir) = win_platform::known_windows_dir() {
        candidates.push(
            win_dir
                .join("System32")
                .join("WindowsPowerShell")
                .join("v1.0")
                .join("powershell.exe"),
        );
    }
    candidates.push(PathBuf::from(
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
    ));
    candidates.into_iter().find(|p| is_safe_shell_binary(p))
}

fn resolve_pwsh_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(pf) = win_platform::known_program_files_dir() {
        let base = pf.join("PowerShell");
        candidates.push(base.join("7").join("pwsh.exe"));
        candidates.push(base.join("7-preview").join("pwsh.exe"));
        candidates.push(base.join("6").join("pwsh.exe"));
    }
    candidates.push(PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe"));
    if let Some(local_app_data) = win_platform::known_local_app_data_dir() {
        candidates.push(
            local_app_data
                .join("Microsoft")
                .join("PowerShell")
                .join("pwsh.exe"),
        );
    }
    candidates.into_iter().find(|p| is_safe_shell_binary(p))
}

fn resolve_git_bash_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for root in [
        win_platform::known_program_files_dir(),
        win_platform::known_program_files_x86_dir(),
    ]
    .into_iter()
    .flatten()
    {
        let git_root = root.join("Git");
        candidates.push(git_root.join("bin").join("bash.exe"));
        candidates.push(git_root.join("usr").join("bin").join("bash.exe"));
    }
    if let Some(local_app_data) = win_platform::known_local_app_data_dir() {
        let git_root = local_app_data.join("Programs").join("Git");
        candidates.push(git_root.join("bin").join("bash.exe"));
        candidates.push(git_root.join("usr").join("bin").join("bash.exe"));
    }
    candidates.push(PathBuf::from(r"C:\Program Files\Git\bin\bash.exe"));
    candidates.push(PathBuf::from(r"C:\Program Files\Git\usr\bin\bash.exe"));
    candidates.into_iter().find(|p| is_safe_shell_binary(p))
}

fn resolve_shell_executable(kind: PtyShellKind) -> MyEnvResult<ResolvedShell> {
    #[cfg(windows)]
    {
        let resolved = match kind {
            PtyShellKind::Pwsh => {
                if let Some(pwsh) = resolve_pwsh_path() {
                    ResolvedShell {
                        executable: pwsh,
                        args: vec!["-NoLogo".to_string()],
                        label: "PowerShell 7",
                    }
                } else if let Some(ps) = resolve_windows_powershell_path() {
                    ResolvedShell {
                        executable: ps,
                        args: vec!["-NoLogo".to_string()],
                        label: "Windows PowerShell",
                    }
                } else {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrProcessStartFailed,
                        "Neither PowerShell 7 (pwsh.exe) nor Windows PowerShell (powershell.exe) could be found",
                    ));
                }
            }
            PtyShellKind::Powershell => {
                if let Some(ps) = resolve_windows_powershell_path() {
                    ResolvedShell {
                        executable: ps,
                        args: vec!["-NoLogo".to_string()],
                        label: "Windows PowerShell",
                    }
                } else {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrProcessStartFailed,
                        "Windows PowerShell (powershell.exe) could not be found in System32",
                    ));
                }
            }
            PtyShellKind::GitBash => {
                if let Some(bash) = resolve_git_bash_path() {
                    ResolvedShell {
                        executable: bash,
                        args: vec!["--login".to_string(), "-i".to_string()],
                        label: "Git Bash",
                    }
                } else {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrProcessStartFailed,
                        "Git Bash (bash.exe) is not installed on this machine",
                    )
                    .with_hint(
                        "Install Git for Windows or switch the embedded terminal to PowerShell.",
                    ));
                }
            }
        };

        // Re-verify resolved executable ancestry has zero NTFS symlinks/junctions before spawn.
        reject_reparse_points_in_ancestry(&resolved.executable)?;
        Ok(resolved)
    }

    #[cfg(not(windows))]
    {
        let label = match kind {
            PtyShellKind::Pwsh => "PowerShell 7",
            PtyShellKind::Powershell => "Windows PowerShell",
            PtyShellKind::GitBash => "Git Bash",
        };
        Ok(ResolvedShell {
            executable: PathBuf::from("/bin/sh"),
            args: Vec::new(),
            label,
        })
    }
}

fn run_pty_reader_loop(
    mut reader: Box<dyn Read + Send>,
    tx: mpsc::SyncSender<Vec<u8>>,
    active: Arc<ActivePtySession>,
) {
    const DSR_CURSOR_QUERY: &[u8] = b"\x1b[6n";
    let mut buf = [0u8; 4096];
    let mut startup_dsr_handled = false;

    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let mut chunk = buf[..n].to_vec();

                #[cfg(windows)]
                if !startup_dsr_handled {
                    if let Some(pos) = chunk
                        .windows(DSR_CURSOR_QUERY.len())
                        .position(|w| w == DSR_CURSOR_QUERY)
                    {
                        startup_dsr_handled = true;
                        active.answer_initial_dsr_if_needed();
                        chunk.drain(pos..pos + DSR_CURSOR_QUERY.len());
                    }
                }
                #[cfg(not(windows))]
                {
                    let _ = (&active, &mut startup_dsr_handled, DSR_CURSOR_QUERY);
                }

                if chunk.is_empty() {
                    continue;
                }
                if tx.send(chunk).is_err() {
                    break;
                }
            }
            Err(_) => break,
        }
    }
}

/// Decodes up to `max_bytes` of complete UTF-8 from `pending`, retaining up to 3 trailing
/// incomplete multi-byte UTF-8 continuation bytes unless `final_flush` is true and all remaining
/// bytes fit inside `max_bytes`.
fn drain_utf8_batch(pending: &mut Vec<u8>, max_bytes: usize, final_flush: bool) -> String {
    if pending.is_empty() {
        return String::new();
    }

    let limit = pending.len().min(max_bytes.max(4));
    let is_tail_final = final_flush && limit == pending.len();

    if is_tail_final {
        let out = String::from_utf8_lossy(pending).into_owned();
        pending.clear();
        return out;
    }

    let mut out = String::new();
    let mut cursor = 0usize;
    while cursor < limit {
        match std::str::from_utf8(&pending[cursor..limit]) {
            Ok(valid) => {
                out.push_str(valid);
                cursor = limit;
                break;
            }
            Err(err) => {
                let valid_len = err.valid_up_to();
                if valid_len > 0 {
                    let valid = std::str::from_utf8(&pending[cursor..cursor + valid_len])
                        .unwrap_or_default();
                    out.push_str(valid);
                    cursor += valid_len;
                }
                match err.error_len() {
                    Some(invalid_len) => {
                        out.push('\u{FFFD}');
                        cursor += invalid_len;
                    }
                    None => {
                        // Incomplete multi-byte UTF-8 sequence at the boundary/tail; retain for next chunk.
                        break;
                    }
                }
            }
        }
    }

    if cursor > 0 {
        pending.drain(..cursor);
    }
    out
}

fn emit_batch(
    pending: &mut Vec<u8>,
    final_flush: bool,
    on_event: &Arc<dyn Fn(PtyOutputEvent) + Send + Sync>,
) {
    if final_flush {
        while !pending.is_empty() {
            let before = pending.len();
            let text = drain_utf8_batch(pending, MAX_PTY_BATCH_BYTES, true);
            if !text.is_empty() {
                on_event(PtyOutputEvent::Output { data: text });
            }
            if pending.len() == before {
                break;
            }
        }
        return;
    }

    let text = drain_utf8_batch(pending, MAX_PTY_BATCH_BYTES, false);
    if !text.is_empty() {
        on_event(PtyOutputEvent::Output { data: text });
    }
}

fn run_pty_flusher_and_reaper(
    rx: mpsc::Receiver<Vec<u8>>,
    mut child_guard: ChildReapGuard,
    on_event: Arc<dyn Fn(PtyOutputEvent) + Send + Sync>,
    table: Arc<Mutex<SessionTable>>,
    session_id: String,
    active: Arc<ActivePtySession>,
) {
    let mut pending: Vec<u8> = Vec::with_capacity(MAX_PTY_BATCH_BYTES);
    let mut batch_started: Option<Instant> = None;

    loop {
        if active.terminated.load(Ordering::Acquire) {
            break;
        }

        if pending.is_empty() {
            match rx.recv() {
                Ok(chunk) => {
                    pending.extend_from_slice(&chunk);
                    batch_started = Some(Instant::now());
                }
                Err(_) => break,
            }
        } else {
            let started = batch_started.unwrap_or_else(Instant::now);
            let remaining = PTY_BATCH_FLUSH_INTERVAL.saturating_sub(started.elapsed());
            if remaining.is_zero() {
                emit_batch(&mut pending, false, &on_event);
                batch_started = if pending.is_empty() {
                    None
                } else {
                    Some(Instant::now())
                };
                continue;
            }

            if pending.len() >= MAX_PTY_BATCH_BYTES {
                // Batch buffer is full: honor the 38ms pacing interval and stop draining `rx` so
                // bounded `sync_channel(64)` backpressure propagates cleanly to ConPTY `reader.read()`.
                thread::sleep(remaining.min(PTY_PACE_POLL_SLICE));
                continue;
            }

            match rx.recv_timeout(remaining) {
                Ok(chunk) => {
                    pending.extend_from_slice(&chunk);
                }
                Err(RecvTimeoutError::Timeout) => {
                    emit_batch(&mut pending, false, &on_event);
                    batch_started = if pending.is_empty() {
                        None
                    } else {
                        Some(Instant::now())
                    };
                }
                Err(RecvTimeoutError::Disconnected) => {
                    break;
                }
            }
        }
    }

    // Drop `rx` immediately before reaping so any reader blocked in `sync_channel::send()` exits.
    drop(rx);

    // Flush any remaining trailing bytes on natural exit before emitting `Exit`.
    if !active.terminated.load(Ordering::Acquire) {
        emit_batch(&mut pending, true, &on_event);
    }

    active.terminated.store(true, Ordering::Release);

    if let Ok(mut guard) = table.lock() {
        guard.sessions.remove(&session_id);
    }

    let exit_code = child_guard.wait_and_disarm();
    on_event(PtyOutputEvent::Exit { exit_code });
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_services::supervisor::is_pid_running;
    use std::fs;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_temp_dir(prefix: &str) -> TempDirGuard {
        let dir = std::env::temp_dir().join(format!("{prefix}-{}", new_uuid_v4()));
        fs::create_dir_all(&dir).unwrap();
        TempDirGuard(dir)
    }

    #[test]
    fn pty_output_event_and_shell_kind_serialize_exact_phase2_contract() {
        let out_json = serde_json::to_value(PtyOutputEvent::Output {
            data: "PHP 8.4.5\r\n".to_string(),
        })
        .unwrap();
        assert_eq!(
            out_json,
            serde_json::json!({
                "event": "output",
                "data": "PHP 8.4.5\r\n"
            })
        );

        let exit_zero = serde_json::to_value(PtyOutputEvent::Exit { exit_code: Some(0) }).unwrap();
        assert_eq!(
            exit_zero,
            serde_json::json!({
                "event": "exit",
                "exitCode": 0
            })
        );

        let exit_none = serde_json::to_value(PtyOutputEvent::Exit { exit_code: None }).unwrap();
        assert_eq!(
            exit_none,
            serde_json::json!({
                "event": "exit",
                "exitCode": null
            })
        );

        // Allowlisted shells succeed; arbitrary executables are rejected.
        assert_eq!(PtyShellKind::parse("pwsh").unwrap(), PtyShellKind::Pwsh);
        assert_eq!(
            PtyShellKind::parse("powershell").unwrap(),
            PtyShellKind::Powershell
        );
        assert_eq!(
            PtyShellKind::parse("git_bash").unwrap(),
            PtyShellKind::GitBash
        );
        assert_eq!(
            PtyShellKind::parse("git-bash").unwrap(),
            PtyShellKind::GitBash
        );

        for bad in ["cmd.exe", r"C:\Windows\System32\cmd.exe", "bash -c id", ""] {
            let err = PtyShellKind::parse(bad).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrShellInvocationForbidden,
                "Expected ErrShellInvocationForbidden for '{bad}', got {err:?}"
            );
        }
    }

    #[test]
    fn pty_rejects_unc_traversal_ads_reserved_and_nonexistent_cwd_before_spawning() {
        let temp = make_temp_dir("myenv-pty-cwd");
        let mgr = PtyManager::new(temp.0.clone(), temp.0.clone());
        let noop: Arc<dyn Fn(PtyOutputEvent) + Send + Sync> = Arc::new(|_| {});

        let blocked = [
            r"\\attacker.invalid\share",
            r"\\.\CON",
            r"C:\Temp\..\Windows",
            r"C:\Temp\.\sub",
            r"relative\path",
            r"C:\Windows\CON",
            r"C:\Windows\System32:hidden",
            r"C:\Temp\trailing.",
            r"C:\Temp\trailing ",
            "",
        ];

        for bad_cwd in blocked {
            let err = mgr
                .spawn_with_callback(
                    80,
                    24,
                    Some(bad_cwd),
                    Some(PtyShellKind::Powershell),
                    Arc::clone(&noop),
                )
                .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for cwd '{bad_cwd}', got {err:?}"
            );
        }

        // Non-existent directory under valid disk path is also rejected cleanly.
        let missing = temp.0.join("does-not-exist");
        let missing_err = mgr
            .spawn_with_callback(
                80,
                24,
                Some(&missing.to_string_lossy()),
                Some(PtyShellKind::Powershell),
                noop,
            )
            .unwrap_err();
        assert_eq!(missing_err.code, ErrorCode::ErrPathOutsideAllowlist);
        assert_eq!(mgr.active_session_count(), 0);
    }

    #[test]
    fn real_windows_conpty_roundtrip_output_resize_escape_and_zero_orphan_kill() {
        let temp = make_temp_dir("myenv-conpty-rt");
        let mgr = PtyManager::new(temp.0.clone(), temp.0.clone());

        let collected = Arc::new(Mutex::new(String::new()));
        let exit_seen = Arc::new(Mutex::new(false));
        let collected_cb = Arc::clone(&collected);
        let exit_cb = Arc::clone(&exit_seen);

        let info = mgr
            .spawn_with_callback(
                100,
                28,
                Some(&temp.0.to_string_lossy()),
                Some(PtyShellKind::Powershell),
                Arc::new(move |evt| match evt {
                    PtyOutputEvent::Output { data } => {
                        if let Ok(mut buf) = collected_cb.lock() {
                            buf.push_str(&data);
                        }
                    }
                    PtyOutputEvent::Exit { .. } => {
                        if let Ok(mut exited) = exit_cb.lock() {
                            *exited = true;
                        }
                    }
                }),
            )
            .expect("Spawning real Windows ConPTY powershell session must succeed");

        assert_eq!(info.cols, 100);
        assert_eq!(info.rows, 28);
        assert_eq!(mgr.active_session_count(), 1);
        let pid = mgr.session_pid(&info.session_id);

        // Resize live ConPTY session cleanly
        mgr.resize(&info.session_id, 120, 36)
            .expect("Resizing ConPTY must succeed");

        // Send raw Escape byte (\x1b) — Vim/Neovim passthrough must work without error
        mgr.write(&info.session_id, "\x1b")
            .expect("Raw Escape byte write must succeed");

        // Execute a deterministic PowerShell output command
        mgr.write(&info.session_id, "Write-Output MYENV_CONPTY_OK\r\n")
            .expect("Writing command to ConPTY must succeed");

        let deadline = Instant::now() + Duration::from_secs(12);
        let mut matched = false;
        while Instant::now() < deadline {
            if let Ok(buf) = collected.lock() {
                if buf.contains("MYENV_CONPTY_OK") {
                    matched = true;
                    break;
                }
            }
            thread::sleep(Duration::from_millis(50));
        }

        let captured = collected.lock().map(|b| b.clone()).unwrap_or_default();
        assert!(
            matched,
            "Expected ConPTY batched output to contain 'MYENV_CONPTY_OK', captured: {captured:?}"
        );

        // Kill session cleanly and confirm 0 active sessions and 0 orphan PIDs
        mgr.kill(&info.session_id)
            .expect("Killing ConPTY session must succeed");
        assert_eq!(mgr.active_session_count(), 0);

        if let Some(child_pid) = pid {
            // Allow OS brief window to finalize process exit after ClosePseudoConsole
            let pid_deadline = Instant::now() + Duration::from_secs(3);
            while is_pid_running(child_pid) && Instant::now() < pid_deadline {
                thread::sleep(Duration::from_millis(40));
            }
            assert!(
                !is_pid_running(child_pid),
                "Orphan shell PID {child_pid} survived PtyManager::kill"
            );
        }
    }

    #[test]
    fn pty_enforces_max_sessions_cap_and_64kib_write_limit_with_clean_drop() {
        let temp = make_temp_dir("myenv-pty-caps");
        let mgr = PtyManager::new(temp.0.clone(), temp.0.clone());
        let noop: Arc<dyn Fn(PtyOutputEvent) + Send + Sync> = Arc::new(|_| {});

        let mut spawned_ids = Vec::with_capacity(MAX_PTY_SESSIONS);
        let mut spawned_pids = Vec::new();
        for _ in 0..MAX_PTY_SESSIONS {
            let info = mgr
                .spawn_with_callback(
                    80,
                    24,
                    Some(&temp.0.to_string_lossy()),
                    Some(PtyShellKind::Powershell),
                    Arc::clone(&noop),
                )
                .expect("Spawning session within MAX_PTY_SESSIONS cap must succeed");
            if let Some(pid) = mgr.session_pid(&info.session_id) {
                spawned_pids.push(pid);
            }
            spawned_ids.push(info.session_id);
        }

        assert_eq!(mgr.active_session_count(), MAX_PTY_SESSIONS);

        // 9th concurrent PTY session must be blocked cleanly.
        let overflow_err = mgr
            .spawn_with_callback(
                80,
                24,
                Some(&temp.0.to_string_lossy()),
                Some(PtyShellKind::Powershell),
                Arc::clone(&noop),
            )
            .unwrap_err();
        assert_eq!(overflow_err.code, ErrorCode::ErrProcessStartFailed);

        // Payload exceeding 64 KiB must be rejected before touching writer.
        let oversized = "a".repeat(MAX_PTY_WRITE_BYTES + 1);
        let write_err = mgr.write(&spawned_ids[0], &oversized).unwrap_err();
        assert_eq!(write_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // Drop PtyManager -> kills & reaps all 8 sessions with 0 orphans!
        drop(mgr);

        for pid in spawned_pids {
            let deadline = Instant::now() + Duration::from_secs(3);
            while is_pid_running(pid) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(40));
            }
            assert!(
                !is_pid_running(pid),
                "Orphan ConPTY shell PID {pid} survived PtyManager drop"
            );
        }
    }

    #[test]
    fn real_windows_conpty_job_object_kill_all_sets_shutting_down_and_rejects_new_spawns() {
        let temp = make_temp_dir("myenv-pty-job-shutdown");
        let mgr = PtyManager::new(temp.0.clone(), temp.0.clone());
        let noop: Arc<dyn Fn(PtyOutputEvent) + Send + Sync> = Arc::new(|_| {});

        assert!(!mgr.is_shutting_down());
        #[cfg(windows)]
        {
            let ps_path = resolve_windows_powershell_path()
                .expect("Validated Windows PowerShell path must resolve via Known Folders");
            reject_reparse_points_in_ancestry(&ps_path)
                .expect("Resolved shell path must have zero reparse points");
        }

        let info = mgr
            .spawn_with_callback(
                80,
                24,
                Some(&temp.0.to_string_lossy()),
                Some(PtyShellKind::Powershell),
                Arc::clone(&noop),
            )
            .expect("Spawning ConPTY session inside Win32 Job Object must succeed");
        assert_eq!(mgr.active_session_count(), 1);
        let child_pid = mgr.session_pid(&info.session_id);

        #[cfg(windows)]
        {
            let pid = child_pid.expect("Windows ConPTY child must report a valid OS PID");
            assert!(
                is_pid_running(pid),
                "Spawned ConPTY shell PID {pid} should be alive before kill_all"
            );
        }

        // kill_all() sets shutting_down, closes the KILL_ON_JOB_CLOSE Job Object, and reaps all sessions.
        mgr.kill_all();
        assert!(mgr.is_shutting_down());
        assert_eq!(mgr.active_session_count(), 0);

        if let Some(pid) = child_pid {
            let deadline = Instant::now() + Duration::from_secs(3);
            while is_pid_running(pid) && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(40));
            }
            assert!(
                !is_pid_running(pid),
                "Orphan ConPTY shell PID {pid} survived Job Object kill_all"
            );
        }

        // Subsequent spawns MUST be rejected cleanly once shutting_down is set.
        let post_shutdown_err = mgr
            .spawn_with_callback(
                80,
                24,
                Some(&temp.0.to_string_lossy()),
                Some(PtyShellKind::Powershell),
                noop,
            )
            .unwrap_err();
        assert_eq!(post_shutdown_err.code, ErrorCode::ErrProcessStartFailed);
        assert_eq!(mgr.active_session_count(), 0);
    }

    #[test]
    fn pty_batch_drainer_caps_chunks_at_max_pty_batch_bytes_without_splitting_utf8() {
        assert_eq!(PTY_BATCH_FLUSH_INTERVAL, Duration::from_millis(38));
        assert_eq!(MAX_PTY_BATCH_BYTES, 65_536);
        assert_eq!(PTY_CHANNEL_CAPACITY, 64);

        // Place a 4-byte UTF-8 emoji straddling the exact 65_536-byte boundary.
        let mut pending = vec![b'A'; MAX_PTY_BATCH_BYTES - 2];
        pending.extend_from_slice("😀tail".as_bytes());

        let first = drain_utf8_batch(&mut pending, MAX_PTY_BATCH_BYTES, false);
        assert_eq!(first.len(), MAX_PTY_BATCH_BYTES - 2);
        assert!(!first.contains('\u{FFFD}'));

        let second = drain_utf8_batch(&mut pending, MAX_PTY_BATCH_BYTES, true);
        assert_eq!(second, "😀tail");
        assert!(pending.is_empty());
    }
}
