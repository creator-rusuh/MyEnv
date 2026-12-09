use async_trait::async_trait;
use myenv_core::error::MyEnvResult;
use myenv_core::platform::NonShellCommand;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceCategory {
    WebServer,
    Network,
    LanguageRuntime,
    Database,
    CacheQueue,
    SearchStorage,
    Mail,
    LocalAi,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PlatformSupport {
    Supported,
    CommunityWindowsBuild { note: String },
    UnsupportedNative { reason: String },
    PlannedV2,
}

impl PlatformSupport {
    pub fn is_installable_on_host(&self) -> bool {
        matches!(self, Self::Supported | Self::CommunityWindowsBuild { .. })
    }
}

/// Declarative non-shell process specification for built-in services, custom user modules (`43`),
/// and cron jobs (`17`). Always converts through `NonShellCommand` to block shell wrappers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NonShellExecSpec {
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

impl NonShellExecSpec {
    pub fn new(executable: impl Into<String>, args: Vec<String>) -> Self {
        Self {
            executable: executable.into(),
            args,
            working_dir: None,
            env: BTreeMap::new(),
        }
    }

    pub fn to_non_shell_command(&self) -> MyEnvResult<NonShellCommand> {
        let mut cmd = NonShellCommand::new(&self.executable)?.args(self.args.iter().cloned())?;
        if let Some(dir) = &self.working_dir {
            cmd = cmd.current_dir(dir);
        }
        for (k, v) in &self.env {
            cmd = cmd.env(k, v)?;
        }
        Ok(cmd)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledVersion {
    pub service_id: String,
    pub version: String,
    pub install_path: PathBuf,
    pub bin_path: PathBuf,
    pub port: Option<u16>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableVersion {
    pub version: String,
    pub channel: String,
    pub archive_type: String,
    pub url: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRequest {
    pub service_id: String,
    pub version: String,
    pub data_dir: PathBuf,
    pub expected_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressUpdate {
    pub service_id: String,
    pub stage: String,
    pub bytes_downloaded: u64,
    pub bytes_total: Option<u64>,
}

pub type ProgressTx = Sender<ProgressUpdate>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceConfigContext {
    pub data_dir: PathBuf,
    pub version: InstalledVersion,
    pub ports: BTreeMap<String, u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartContext {
    pub data_dir: PathBuf,
    pub ports: BTreeMap<String, u16>,
    pub env_overrides: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningHandle {
    pub service_id: String,
    pub version: String,
    pub pid: u32,
    pub start_time_ns: u64,
    pub bound_ports: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthState {
    Healthy,
    Starting,
    Degraded(String),
    Unhealthy(String),
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnoseContext {
    pub data_dir: PathBuf,
    pub version: Option<InstalledVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnoseReport {
    pub service_id: String,
    pub healthy: bool,
    pub issues: Vec<String>,
    pub healed_actions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualConfigField {
    pub key: String,
    pub label: String,
    pub field_type: String,
    pub default_value: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFileRef {
    pub name: String,
    pub path: PathBuf,
}

/// Core lifecycle driver contract implemented by all 33 built-in modules (`ARCHITECTURE.md §4.2`).
#[async_trait]
pub trait ServiceDriver: Send + Sync {
    fn id(&self) -> &str;
    fn category(&self) -> ServiceCategory;
    fn platform_support(&self, os: &str) -> PlatformSupport;
    async fn discover_installed(&self, data_dir: &Path) -> MyEnvResult<Vec<InstalledVersion>>;
    async fn fetch_online_versions(&self) -> MyEnvResult<Vec<AvailableVersion>>;
    async fn install_version(
        &self,
        req: InstallRequest,
        progress: ProgressTx,
    ) -> MyEnvResult<InstalledVersion>;
    async fn generate_config(&self, ctx: &ServiceConfigContext) -> MyEnvResult<()>;
    async fn start(
        &self,
        version: &InstalledVersion,
        ctx: &StartContext,
    ) -> MyEnvResult<RunningHandle>;
    async fn stop(
        &self,
        handle: &RunningHandle,
        graceful_timeout: Duration,
    ) -> MyEnvResult<()>;
    async fn health_check(&self, handle: &RunningHandle) -> HealthState;
    async fn diagnose_and_heal(&self, ctx: &DiagnoseContext) -> MyEnvResult<DiagnoseReport>;
    fn config_schema(&self) -> Vec<VisualConfigField>;
    fn log_paths(&self, version: &InstalledVersion, data_dir: &Path) -> Vec<LogFileRef>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::ErrorCode;

    #[test]
    fn non_shell_exec_spec_blocks_cmd_and_allows_direct_binaries() {
        let bad = NonShellExecSpec::new("cmd.exe", vec!["/c".into(), "echo hi".into()]);
        let err = bad.to_non_shell_command().unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrShellInvocationForbidden);

        let good = NonShellExecSpec::new(
            r"C:\MyEnv\services\nginx\1.27.4\nginx.exe",
            vec!["-p".into(), r"C:\MyEnv\services\nginx\1.27.4".into()],
        );
        assert!(good.to_non_shell_command().is_ok());
    }
}
