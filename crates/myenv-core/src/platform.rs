use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::paths::detect_cloud_sync_provider;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Win32 `CREATE_NO_WINDOW` creation flag (`0x0800_0000`) for unprivileged headless execution.
pub const WIN32_CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Shell wrappers and Windows LOLBINs explicitly prohibited by `ARCHITECTURE.md §2.3 & §9.2`.
const FORBIDDEN_SHELL_EXECUTABLES: &[&str] = &[
    "cmd",
    "cmd.exe",
    "command",
    "command.com",
    "powershell",
    "powershell.exe",
    "powershell_ise",
    "powershell_ise.exe",
    "pwsh",
    "pwsh.exe",
    "sh",
    "sh.exe",
    "bash",
    "bash.exe",
    "zsh",
    "fish",
    "wscript",
    "wscript.exe",
    "cscript",
    "cscript.exe",
    "mshta",
    "mshta.exe",
    "conhost",
    "conhost.exe",
    "wsl",
    "wsl.exe",
    "forfiles",
    "forfiles.exe",
    "wmic",
    "wmic.exe",
    "pcalua",
    "pcalua.exe",
    "scriptrunner",
    "scriptrunner.exe",
    "msiexec",
    "msiexec.exe",
    "wt",
    "wt.exe",
    "openconsole",
    "openconsole.exe",
    "hh",
    "hh.exe",
    "cmstp",
    "cmstp.exe",
    "odbcconf",
    "odbcconf.exe",
    "installutil",
    "installutil.exe",
    "msbuild",
    "msbuild.exe",
    "regasm",
    "regasm.exe",
    "regsvcs",
    "regsvcs.exe",
    "explorer",
    "explorer.exe",
];

/// Windows implicit-shell and script file extensions that must never be invoked via `NonShellCommand`.
const FORBIDDEN_SCRIPT_EXTENSIONS: &[&str] = &[
    "bat", "cmd", "com", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "scr", "pif",
];

const FORBIDDEN_EXEC_METACHARS: &[char] = &['&', '|', ';', '`', '<', '>', '\n', '\r', '\0'];

fn default_create_no_window() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortOwner {
    pub port: u16,
    pub protocol: String,
    pub pid: u32,
    pub process_name: String,
    pub start_time_ns: u64,
    pub exe_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessMetrics {
    pub pid: u32,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpuBackendKind {
    Cpu,
    Cuda,
    Vulkan,
    Metal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuBackend {
    pub kind: GpuBackendKind,
    pub device_name: String,
    pub vram_total_mb: Option<u64>,
    pub vram_used_mb: Option<u64>,
    pub temperature_celsius: Option<f32>,
}

/// Cross-platform OS abstraction (`ARCHITECTURE.md §4.1`) ready for Windows v1.0 & macOS/Linux v2.0.
#[async_trait]
pub trait OsPlatform: Send + Sync {
    fn os_name(&self) -> &'static str;
    fn default_data_dir(&self) -> PathBuf;
    fn default_projects_dir(&self) -> PathBuf;
    fn hosts_file_path(&self) -> PathBuf;
    fn is_cloud_sync_path(&self, path: &Path) -> Option<String>;
    async fn inspect_ports(&self) -> MyEnvResult<Vec<PortOwner>>;
    async fn get_process_metrics(&self, pid: u32) -> MyEnvResult<ProcessMetrics>;
    async fn detect_gpu_backends(&self) -> Vec<GpuBackend>;
}

/// Phase 0 Windows platform implementation (Win32 IP Helper / GPU FFI hooks added in Phase 1).
#[derive(Debug, Default, Clone)]
pub struct WindowsPlatform;

impl WindowsPlatform {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl OsPlatform for WindowsPlatform {
    fn os_name(&self) -> &'static str {
        "windows-x64"
    }

    fn default_data_dir(&self) -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
            .join("MyEnv")
    }

    fn default_projects_dir(&self) -> PathBuf {
        std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"))
            .join("Sites")
    }

    fn hosts_file_path(&self) -> PathBuf {
        PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts")
    }

    fn is_cloud_sync_path(&self, path: &Path) -> Option<String> {
        detect_cloud_sync_provider(path).map(str::to_string)
    }

    async fn inspect_ports(&self) -> MyEnvResult<Vec<PortOwner>> {
        // Phase 1 replaces this stub with Win32 GetExtendedTcpTable + HTTP.sys service query.
        Ok(Vec::new())
    }

    async fn get_process_metrics(&self, pid: u32) -> MyEnvResult<ProcessMetrics> {
        Ok(ProcessMetrics {
            pid,
            cpu_percent: 0.0,
            memory_bytes: 0,
        })
    }

    async fn detect_gpu_backends(&self) -> Vec<GpuBackend> {
        vec![GpuBackend {
            kind: GpuBackendKind::Cpu,
            device_name: "CPU Fallback (Phase 0)".to_string(),
            vram_total_mb: None,
            vram_used_mb: None,
            temperature_celsius: None,
        }]
    }
}

/// Non-shell process command builder enforcing direct `CreateProcessW` argv[] invocation
/// without `cmd.exe`, `powershell`, or `pwsh` wrappers (`ARCHITECTURE.md §2.3 & §9.2`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NonShellCommand {
    executable: String,
    args: Vec<String>,
    working_dir: Option<PathBuf>,
    env: BTreeMap<String, String>,
    #[serde(default = "default_create_no_window")]
    create_no_window: bool,
}

impl NonShellCommand {
    pub fn new(executable: impl Into<String>) -> MyEnvResult<Self> {
        let exe = executable.into();
        validate_non_shell_executable(&exe)?;
        Ok(Self {
            executable: exe,
            args: Vec::new(),
            working_dir: None,
            env: BTreeMap::new(),
            create_no_window: true,
        })
    }

    pub fn arg(mut self, arg: impl Into<String>) -> MyEnvResult<Self> {
        let value = arg.into();
        validate_arg(&value)?;
        self.args.push(value);
        Ok(self)
    }

    pub fn args<I, S>(mut self, args: I) -> MyEnvResult<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        for a in args {
            let value = a.into();
            validate_arg(&value)?;
            self.args.push(value);
        }
        Ok(self)
    }

    pub fn current_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.working_dir = Some(dir.into());
        self
    }

    pub fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> MyEnvResult<Self> {
        let k = key.into();
        let v = value.into();
        validate_arg(&k)?;
        validate_arg(&v)?;
        self.env.insert(k, v);
        Ok(self)
    }

    pub fn executable(&self) -> &str {
        &self.executable
    }

    pub fn args_slice(&self) -> &[String] {
        &self.args
    }

    pub fn working_dir(&self) -> Option<&Path> {
        self.working_dir.as_deref()
    }

    /// Converts into a standard `std::process::Command` configured for direct `CreateProcessW`
    /// with `CREATE_NO_WINDOW` unconditionally enforced on Windows.
    pub fn build_std_command(&self) -> MyEnvResult<Command> {
        validate_non_shell_executable(&self.executable)?;
        for arg in &self.args {
            validate_arg(arg)?;
        }
        for (k, v) in &self.env {
            validate_arg(k)?;
            validate_arg(v)?;
        }
        if let Some(dir) = &self.working_dir {
            if dir.to_string_lossy().contains('\0') {
                return Err(MyEnvError::new(
                    ErrorCode::ErrShellInvocationForbidden,
                    "NUL bytes are forbidden in working directory path",
                ));
            }
        }

        let exe_path = Path::new(&self.executable);
        let program_path = if exe_path.is_file() {
            let verified = open_and_verify_executable(exe_path)?;
            verified.canonical_path().to_path_buf()
        } else {
            PathBuf::from(&self.executable)
        };

        let mut cmd = Command::new(&program_path);
        cmd.args(&self.args);
        if let Some(dir) = &self.working_dir {
            cmd.current_dir(dir);
        }
        for (k, v) in &self.env {
            cmd.env(k, v);
        }

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = self.create_no_window;
            cmd.creation_flags(WIN32_CREATE_NO_WINDOW);
        }

        Ok(cmd)
    }
}

/// Validates that an executable path is not a forbidden shell wrapper, script extension,
/// trailing-dot/space Win32 normalization bypass, NTFS Alternate Data Stream, or metacharacter payload.
pub fn validate_non_shell_executable(executable: &str) -> MyEnvResult<()> {
    if executable.is_empty() || executable.trim().is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            "Executable path cannot be empty",
        ));
    }

    if executable
        .chars()
        .any(|c| FORBIDDEN_EXEC_METACHARS.contains(&c))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            format!("Shell metacharacters are forbidden in executable path: '{executable}'"),
        )
        .with_hint("Pass a direct binary path and separate arguments via args[] array."));
    }

    // Reject NTFS Alternate Data Streams / default stream syntax (any colon outside index 1
    // preceded by an ASCII alphabetic drive letter), blocking `cmd.exe::$DATA` / `evil.bat::$DATA`.
    let mut colon_indices = executable.match_indices(':').map(|(i, _)| i);
    if let Some(first) = colon_indices.next() {
        let valid_drive_colon = first == 1
            && executable
                .as_bytes()
                .first()
                .map(|b| b.is_ascii_alphabetic())
                .unwrap_or(false);
        if !valid_drive_colon || colon_indices.next().is_some() {
            return Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                format!(
                    "NTFS Alternate Data Stream or malformed colon is forbidden in executable path: '{executable}'"
                ),
            )
            .with_hint("Supply a canonical binary path without NTFS stream suffixes (':').")
            .with_detail("executable", Value::String(executable.to_string())));
        }
    }

    // Reject any path component ending with `.` or whitespace (Win32 strips trailing dots/spaces
    // during CreateProcessW lookup, which would otherwise bypass `cmd.exe.` / `powershell.exe `),
    // and reject Windows 8.3 short filename (SFN) patterns (`~<digits>`) which could alias
    // forbidden binaries such as `POWERS~1.EXE`.
    for segment in executable.split(['\\', '/']) {
        if segment.is_empty() || segment == "." || segment == ".." {
            continue;
        }
        if segment.ends_with('.') || segment.ends_with(|c: char| c.is_whitespace()) {
            return Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                format!(
                    "Executable path component ending with '.' or whitespace is forbidden: '{executable}'"
                ),
            )
            .with_hint("Supply a canonical binary path without trailing dots or spaces.")
            .with_detail("executable", Value::String(executable.to_string())));
        }
        if has_windows_83_short_name_pattern(segment) {
            return Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                format!(
                    "Windows 8.3 short filename segment ('{segment}') is forbidden in executable path: '{executable}'"
                ),
            )
            .with_hint("Supply the full canonical long path to the target binary instead of an 8.3 short name.")
            .with_detail("executable", Value::String(executable.to_string())));
        }
    }

    let trimmed = executable.trim();
    let raw_file_name = Path::new(trimmed)
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| trimmed.to_ascii_lowercase());

    // Defense-in-depth normalization of trailing dots/spaces before filename and extension checks.
    let file_name = raw_file_name.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if file_name.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            format!("Executable path resolves to empty filename: '{executable}'"),
        ));
    }

    // Block all Windows implicit-shell / script extensions (case-insensitive).
    if let Some((_, ext)) = file_name.rsplit_once('.') {
        if FORBIDDEN_SCRIPT_EXTENSIONS
            .iter()
            .any(|&blocked| ext.eq_ignore_ascii_case(blocked))
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                format!(
                    "Script/implicit-shell executable extension '.{ext}' ('{trimmed}') is strictly forbidden by MyEnv security policy"
                ),
            )
            .with_hint(
                "Invoke the target runtime binary directly (e.g. php.exe, node.exe, nginx.exe) with an explicit args[] array.",
            )
            .with_detail("executable", Value::String(trimmed.to_string())));
        }
    }

    let stem = file_name.strip_suffix(".exe").unwrap_or(file_name);

    if FORBIDDEN_SHELL_EXECUTABLES
        .iter()
        .any(|&blocked| file_name == blocked || stem == blocked)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            format!(
                "Direct shell invocation ('{trimmed}') is strictly forbidden by MyEnv security policy"
            ),
        )
        .with_hint(
            "Invoke the target binary directly (e.g. php.exe, node.exe, nginx.exe) with an explicit args[] array.",
        )
        .with_detail("executable", Value::String(trimmed.to_string())));
    }

    Ok(())
}

/// Returns `true` if `segment` matches a Windows 8.3 short filename pattern (`<stem>~<digits>`
/// before an extension or end of segment), such as `POWERS~1.EXE` or `PROGRA~1`.
pub fn has_windows_83_short_name_pattern(segment: &str) -> bool {
    let check_stem = |stem: &str| -> bool {
        if let Some((prefix, digits)) = stem.rsplit_once('~') {
            !prefix.is_empty() && !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
        } else {
            false
        }
    };

    if check_stem(segment) {
        return true;
    }
    if let Some((before_last_dot, _)) = segment.rsplit_once('.') {
        if check_stem(before_last_dot) {
            return true;
        }
    }
    if let Some(before_first_dot) = segment.split('.').next() {
        if check_stem(before_first_dot) {
            return true;
        }
    }
    false
}

/// Open `FILE_SHARE_READ`-only handle to a validated executable binary together with its
/// kernel-resolved canonical final path (`GetFinalPathNameByHandleW` on Windows).
///
/// Holding this guard across SHA-256 verification and `spawn()` prevents binary-swap TOCTOU races
/// on Windows because concurrent writers/renamers/deleters are blocked by `FILE_SHARE_READ`.
#[derive(Debug)]
pub struct VerifiedExecutableHandle {
    file: std::fs::File,
    canonical_path: PathBuf,
}

impl VerifiedExecutableHandle {
    /// Returns the kernel-resolved canonical filesystem path (without `\\?\` prefix).
    pub fn canonical_path(&self) -> &Path {
        &self.canonical_path
    }

    /// Mutable access to the open `FILE_SHARE_READ`-only handle for single-handle SHA-256 hashing.
    pub fn file_mut(&mut self) -> &mut std::fs::File {
        &mut self.file
    }
}

/// Opens an existing executable file with `FILE_SHARE_READ`-only sharing on Windows, resolves its
/// canonical final path via `GetFinalPathNameByHandleW` (falling back to `fs::canonicalize`), and
/// re-runs [`validate_non_shell_executable`] against the resolved canonical path.
pub fn open_and_verify_executable(path: &Path) -> MyEnvResult<VerifiedExecutableHandle> {
    let raw_str = path.to_string_lossy();
    validate_non_shell_executable(&raw_str)?;

    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x0000_0001;
        opts.share_mode(FILE_SHARE_READ);
    }

    let file = opts.open(path).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Failed opening executable '{}' for verification: {e}",
                path.display()
            ),
        )
        .with_detail("executable", Value::String(path.display().to_string()))
    })?;

    let meta = file.metadata().map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Failed inspecting executable metadata '{}': {e}",
                path.display()
            ),
        )
    })?;
    if !meta.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!("Executable path '{}' is not a regular file", path.display()),
        ));
    }

    let canonical_path = resolve_final_path_from_open_file(&file, path)?;
    let canonical_str = canonical_path.to_string_lossy();
    validate_non_shell_executable(&canonical_str)?;

    Ok(VerifiedExecutableHandle {
        file,
        canonical_path,
    })
}

#[cfg(windows)]
fn resolve_final_path_from_open_file(
    file: &std::fs::File,
    original: &Path,
) -> MyEnvResult<PathBuf> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetFinalPathNameByHandleW(
            hfile: *mut c_void,
            lpszfilepath: *mut u16,
            cchfilepath: u32,
            dwflags: u32,
        ) -> u32;
    }

    const VOLUME_NAME_DOS: u32 = 0x0;
    const FILE_NAME_NORMALIZED: u32 = 0x0;
    let flags = VOLUME_NAME_DOS | FILE_NAME_NORMALIZED;
    let raw_handle = file.as_raw_handle();

    // SAFETY: Query required UTF-16 buffer length from an open valid file handle.
    let required = unsafe { GetFinalPathNameByHandleW(raw_handle, std::ptr::null_mut(), 0, flags) };
    let resolved_path = if required > 0 {
        let mut buf = vec![0u16; required as usize + 1];
        // SAFETY: `buf` has capacity `required + 1` wide characters for `GetFinalPathNameByHandleW`.
        let written = unsafe {
            GetFinalPathNameByHandleW(raw_handle, buf.as_mut_ptr(), buf.len() as u32, flags)
        };
        if written > 0 && (written as usize) < buf.len() {
            PathBuf::from(std::ffi::OsString::from_wide(&buf[..written as usize]))
        } else {
            std::fs::canonicalize(original).map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrProcessStartFailed,
                    format!(
                        "Failed canonicalizing executable '{}': {e}",
                        original.display()
                    ),
                )
            })?
        }
    } else {
        std::fs::canonicalize(original).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "Failed canonicalizing executable '{}': {e}",
                    original.display()
                ),
            )
        })?
    };

    normalize_windows_verbatim_path(resolved_path)
}

#[cfg(windows)]
fn normalize_windows_verbatim_path(path: PathBuf) -> MyEnvResult<PathBuf> {
    let text = path.to_string_lossy();
    if text.starts_with(r"\\?\UNC\") || text.starts_with(r"\\?\unc\") {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            format!("UNC network executable path is forbidden: '{text}'"),
        ));
    }
    if let Some(stripped) = text.strip_prefix(r"\\?\") {
        Ok(PathBuf::from(stripped))
    } else {
        Ok(path)
    }
}

#[cfg(not(windows))]
fn resolve_final_path_from_open_file(
    _file: &std::fs::File,
    original: &Path,
) -> MyEnvResult<PathBuf> {
    std::fs::canonicalize(original).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Failed canonicalizing executable '{}': {e}",
                original.display()
            ),
        )
    })
}

fn validate_arg(arg: &str) -> MyEnvResult<()> {
    if arg.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            "NUL bytes are forbidden in process arguments",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_shell_command_blocks_all_windows_shell_wrappers() {
        let forbidden = [
            "cmd",
            "cmd.exe",
            "CMD.EXE",
            r"C:\Windows\System32\cmd.exe",
            "powershell",
            "powershell.exe",
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            "pwsh",
            "pwsh.exe",
            r"C:\Program Files\PowerShell\7\pwsh.exe",
            "bash.exe",
            "php.exe && calc.exe",
            "nginx.exe | whoami",
        ];

        for candidate in forbidden {
            let err = NonShellCommand::new(candidate).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrShellInvocationForbidden,
                "Expected shell invocation rejection for '{candidate}'"
            );
        }
    }

    #[test]
    fn non_shell_command_allows_direct_binaries_with_args() {
        let cmd = NonShellCommand::new(r"C:\Users\Budi Santoso\MyEnv\services\php\8.4.5\php.exe")
            .unwrap()
            .args(["artisan", "schedule:run"])
            .unwrap()
            .current_dir(r"C:\Users\Budi Santoso\Sites\shop");

        assert_eq!(cmd.args_slice(), &["artisan", "schedule:run"]);
        let std_cmd = cmd.build_std_command().unwrap();
        assert_eq!(
            std_cmd.get_program(),
            r"C:\Users\Budi Santoso\MyEnv\services\php\8.4.5\php.exe"
        );
    }

    #[test]
    fn windows_platform_exposes_expected_os_defaults() {
        let platform = WindowsPlatform::new();
        assert_eq!(platform.os_name(), "windows-x64");
        assert_eq!(
            platform.hosts_file_path(),
            PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts")
        );
        assert_eq!(
            platform.is_cloud_sync_path(Path::new(r"C:\Users\Dev\Dropbox\MyEnv")),
            Some("Dropbox".to_string())
        );
    }

    #[test]
    fn non_shell_command_blocks_trailing_dot_space_script_extensions_and_expanded_shells() {
        let forbidden = [
            r"C:\Windows\System32\cmd.exe.",
            "cmd.exe.",
            "powershell.exe ",
            r"C:\Tools \php.exe",
            r"C:\Tools.\php.exe",
            "deploy.bat",
            r"C:\Scripts\DEPLOY.BAT",
            "run.cmd",
            "evil.ps1",
            "runner.com",
            "hook.vbs",
            "hook.vbe",
            "payload.js",
            "payload.jse",
            "job.wsf",
            "job.wsh",
            "dropper.hta",
            "saver.scr",
            "legacy.pif",
            "mshta",
            "mshta.exe",
            r"C:\Windows\System32\mshta.exe",
            "conhost",
            "conhost.exe",
            "wsl",
            "wsl.exe",
            r"C:\Windows\System32\wsl.exe",
        ];

        for candidate in forbidden {
            let err = NonShellCommand::new(candidate).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrShellInvocationForbidden,
                "Expected shell/script rejection for '{candidate}'"
            );
        }
    }

    #[test]
    fn deserialized_non_shell_command_revalidates_args_env_and_executable() {
        // JSON-deserialized struct bypassing NonShellCommand::new/arg with NUL byte in args
        let bad_args_json = serde_json::json!({
            "executable": r"C:\MyEnv\php.exe",
            "args": ["artisan", "bad\u{0000}arg"],
            "workingDir": null,
            "env": {},
            "createNoWindow": false
        });
        let deserialized: NonShellCommand = serde_json::from_value(bad_args_json).unwrap();
        let err = deserialized.build_std_command().unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrShellInvocationForbidden);

        // JSON-deserialized struct with NUL byte in env value
        let bad_env_json = serde_json::json!({
            "executable": r"C:\MyEnv\php.exe",
            "args": ["-v"],
            "workingDir": null,
            "env": { "APP_KEY": "ok\u{0000}bad" },
            "createNoWindow": false
        });
        let deserialized_env: NonShellCommand = serde_json::from_value(bad_env_json).unwrap();
        let err_env = deserialized_env.build_std_command().unwrap_err();
        assert_eq!(err_env.code, ErrorCode::ErrShellInvocationForbidden);

        // JSON-deserialized struct with shell executable
        let bad_exe_json = serde_json::json!({
            "executable": "deploy.bat",
            "args": [],
            "workingDir": null,
            "env": {},
            "createNoWindow": false
        });
        let deserialized_exe: NonShellCommand = serde_json::from_value(bad_exe_json).unwrap();
        let err_exe = deserialized_exe.build_std_command().unwrap_err();
        assert_eq!(err_exe.code, ErrorCode::ErrShellInvocationForbidden);
    }

    #[test]
    fn non_shell_command_blocks_ntfs_ads_and_malformed_colons_while_allowing_drive_paths() {
        let forbidden = [
            r"C:\Windows\System32\cmd.exe::$DATA",
            r"C:\Scripts\evil.bat::$DATA",
            "php.exe:evil",
            ":evil.exe",
            r"1:\Tools\php.exe",
            r"C:\Users\Dev\php.exe:stream",
        ];

        for candidate in forbidden {
            let err = NonShellCommand::new(candidate).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrShellInvocationForbidden,
                "Expected ErrShellInvocationForbidden for '{candidate}'"
            );
        }

        // Valid drive-letter executable paths and bare binary names remain permitted
        for allowed in [r"C:\Users\Dev\php.exe", r"d:\Tools\node.exe", "php.exe"] {
            assert!(
                NonShellCommand::new(allowed).is_ok(),
                "Expected valid executable path '{allowed}' to pass"
            );
        }
    }
}
