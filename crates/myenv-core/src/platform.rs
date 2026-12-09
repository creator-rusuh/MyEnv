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

/// Shell wrappers explicitly prohibited by `ARCHITECTURE.md §2.3 & §9.2`.
const FORBIDDEN_SHELL_EXECUTABLES: &[&str] = &[
    "cmd",
    "cmd.exe",
    "command",
    "command.com",
    "powershell",
    "powershell.exe",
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
];

const FORBIDDEN_EXEC_METACHARS: &[char] = &['&', '|', ';', '`', '<', '>', '\n', '\r', '\0'];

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
    /// with `CREATE_NO_WINDOW` on Windows.
    pub fn build_std_command(&self) -> MyEnvResult<Command> {
        validate_non_shell_executable(&self.executable)?;
        let mut cmd = Command::new(&self.executable);
        cmd.args(&self.args);
        if let Some(dir) = &self.working_dir {
            cmd.current_dir(dir);
        }
        for (k, v) in &self.env {
            cmd.env(k, v);
        }

        #[cfg(windows)]
        if self.create_no_window {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(WIN32_CREATE_NO_WINDOW);
        }

        Ok(cmd)
    }
}

/// Validates that an executable path is not a forbidden shell wrapper or metacharacter payload.
pub fn validate_non_shell_executable(executable: &str) -> MyEnvResult<()> {
    let trimmed = executable.trim();
    if trimmed.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            "Executable path cannot be empty",
        ));
    }

    if trimmed.chars().any(|c| FORBIDDEN_EXEC_METACHARS.contains(&c)) {
        return Err(MyEnvError::new(
            ErrorCode::ErrShellInvocationForbidden,
            format!("Shell metacharacters are forbidden in executable path: '{trimmed}'"),
        )
        .with_hint("Pass a direct binary path and separate arguments via args[] array."));
    }

    let file_name = Path::new(trimmed)
        .file_name()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_else(|| trimmed.to_ascii_lowercase());

    let stem = file_name.strip_suffix(".exe").unwrap_or(&file_name);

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
}
