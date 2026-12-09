use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const PORTABLE_DATA_DIR_NAME: &str = "MyEnv-Data";
pub const BOOTSTRAP_CONFIG_FILE: &str = "bootstrap.json";
pub const DEFAULT_APP_DIR_NAME: &str = "MyEnv";
pub const DEFAULT_PROJECTS_DIR_NAME: &str = "Sites";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataDirSource {
    PortableFlag,
    PortableFolder,
    BootstrapConfig,
    DefaultLocalAppData,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapConfig {
    pub data_dir: PathBuf,
    #[serde(default)]
    pub projects_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedDataDir {
    pub data_dir: PathBuf,
    pub projects_dir: PathBuf,
    pub is_portable: bool,
    pub source: DataDirSource,
}

/// Detects whether a filesystem path resides inside a cloud-synced folder
/// (`OneDrive`, `Dropbox`, `Google Drive`, `iCloudDrive`) that risks InnoDB / SQLite WAL corruption.
pub fn detect_cloud_sync_provider(path: &Path) -> Option<&'static str> {
    // Check active Windows OneDrive environment variables first when present
    for env_key in ["OneDrive", "OneDriveCommercial", "OneDriveConsumer"] {
        if let Ok(val) = std::env::var(env_key) {
            if !val.trim().is_empty() && path_starts_with_ci(path, Path::new(&val)) {
                return Some("OneDrive");
            }
        }
    }

    for component in path.components() {
        if let Component::Normal(seg) = component {
            let lower = seg.to_string_lossy().to_ascii_lowercase();
            let trimmed = lower.trim();

            if trimmed == "onedrive"
                || trimmed.starts_with("onedrive -")
                || trimmed.starts_with("onedrive_")
                || trimmed.starts_with("onedrive ")
            {
                return Some("OneDrive");
            }

            if trimmed == "dropbox"
                || trimmed.starts_with("dropbox (")
                || trimmed.starts_with("dropbox ")
            {
                return Some("Dropbox");
            }

            if trimmed == "google drive"
                || trimmed == "googledrive"
                || trimmed == "google-drive"
                || trimmed == "my drive"
            {
                return Some("Google Drive");
            }

            if trimmed == "iclouddrive" || trimmed == "icloud drive" {
                return Some("iCloudDrive");
            }
        }
    }

    None
}

fn path_starts_with_ci(path: &Path, prefix: &Path) -> bool {
    let p_norm = normalize_slashes_lower(path);
    let pre_norm = normalize_slashes_lower(prefix);
    if pre_norm.is_empty() {
        return false;
    }
    if p_norm == pre_norm {
        return true;
    }
    let prefix_with_sep = if pre_norm.ends_with('/') {
        pre_norm
    } else {
        format!("{pre_norm}/")
    };
    p_norm.starts_with(&prefix_with_sep)
}

fn normalize_slashes_lower(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

/// Enforces the Anti Cloud-Sync DataDir Guard (`ARCHITECTURE.md §2.2`, `SERVICE_MANIFEST.md §3.1`).
pub fn guard_non_cloud_sync_dir(path: &Path) -> MyEnvResult<()> {
    if let Some(provider) = detect_cloud_sync_provider(path) {
        return Err(MyEnvError::new(
            ErrorCode::ErrCloudSyncDatadir,
            format!(
                "DataDir '{}' is inside a {} cloud-sync folder, which can corrupt InnoDB, PostgreSQL, and SQLite WAL files.",
                path.display(),
                provider
            ),
        )
        .with_hint("Move MyEnv DataDir to a local non-synced directory such as %LOCALAPPDATA%\\MyEnv or C:\\MyEnv-Data.")
        .with_detail("provider", Value::String(provider.to_string()))
        .with_detail("path", Value::String(path.display().to_string())));
    }
    Ok(())
}

/// Resolves MyEnv `DataDir` & default `ProjectsDir` according to `ARCHITECTURE.md §2.2`:
/// 1. `--portable` CLI flag OR existing `<exe_dir>\MyEnv-Data` directory -> Portable Windows Mode.
/// 2. `<local_app_data>\MyEnv\bootstrap.json` custom `dataDir`.
/// 3. Standard Windows default `<local_app_data>\MyEnv` + `<user_profile>\Sites`.
/// 4. Anti Cloud-Sync DataDir Guard blocks `OneDrive` / `Dropbox` / `Google Drive` / `iCloudDrive`.
pub fn resolve_data_dir(
    exe_dir: &Path,
    portable_flag: bool,
    local_app_data: &Path,
    user_profile: &Path,
) -> MyEnvResult<ResolvedDataDir> {
    let default_projects_dir = user_profile.join(DEFAULT_PROJECTS_DIR_NAME);
    let portable_candidate = exe_dir.join(PORTABLE_DATA_DIR_NAME);

    let resolved = if portable_flag {
        ResolvedDataDir {
            data_dir: portable_candidate,
            projects_dir: default_projects_dir,
            is_portable: true,
            source: DataDirSource::PortableFlag,
        }
    } else if portable_candidate.is_dir() {
        ResolvedDataDir {
            data_dir: portable_candidate,
            projects_dir: default_projects_dir,
            is_portable: true,
            source: DataDirSource::PortableFolder,
        }
    } else {
        let default_app_dir = local_app_data.join(DEFAULT_APP_DIR_NAME);
        let bootstrap_path = default_app_dir.join(BOOTSTRAP_CONFIG_FILE);
        if bootstrap_path.is_file() {
            let raw = fs::read_to_string(&bootstrap_path).map_err(|e| {
                MyEnvError::from_io(
                    format!("Failed reading {}", bootstrap_path.display()),
                    e,
                )
            })?;
            let bootstrap: BootstrapConfig = serde_json::from_str(&raw)?;
            ResolvedDataDir {
                data_dir: bootstrap.data_dir,
                projects_dir: bootstrap.projects_dir.unwrap_or(default_projects_dir),
                is_portable: false,
                source: DataDirSource::BootstrapConfig,
            }
        } else {
            ResolvedDataDir {
                data_dir: default_app_dir,
                projects_dir: default_projects_dir,
                is_portable: false,
                source: DataDirSource::DefaultLocalAppData,
            }
        }
    };

    guard_non_cloud_sync_dir(&resolved.data_dir)?;
    Ok(resolved)
}

/// Resolves DataDir using current process OS environment variables (`LOCALAPPDATA`, `USERPROFILE`).
pub fn resolve_current_data_dir(portable_flag: bool) -> MyEnvResult<ResolvedDataDir> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| exe_dir.clone());
    let user_profile = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| exe_dir.clone());

    resolve_data_dir(&exe_dir, portable_flag, &local_app_data, &user_profile)
}

/// Canonical subdirectory layout derived from a resolved `<DataDir>` (`ARCHITECTURE.md §2.2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MyEnvPaths {
    pub data_dir: PathBuf,
    pub projects_dir: PathBuf,
}

impl MyEnvPaths {
    pub fn new(data_dir: PathBuf, projects_dir: PathBuf) -> Self {
        Self {
            data_dir,
            projects_dir,
        }
    }

    pub fn from_resolved(resolved: &ResolvedDataDir) -> Self {
        Self {
            data_dir: resolved.data_dir.clone(),
            projects_dir: resolved.projects_dir.clone(),
        }
    }

    pub fn db_file(&self) -> PathBuf {
        self.data_dir.join("myenv.db")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }

    pub fn helper_secret_file(&self) -> PathBuf {
        self.data_dir.join("helper-secret.dpapi")
    }

    pub fn allowlist_file(&self) -> PathBuf {
        self.data_dir.join(".myenv-allowlist.json")
    }

    pub fn manifests_dir(&self) -> PathBuf {
        self.data_dir.join("manifests")
    }

    pub fn env_dir(&self) -> PathBuf {
        self.data_dir.join("env")
    }

    pub fn services_dir(&self) -> PathBuf {
        self.data_dir.join("services")
    }

    pub fn tools_dir(&self) -> PathBuf {
        self.data_dir.join("tools")
    }

    pub fn persistent_data_dir(&self) -> PathBuf {
        self.data_dir.join("data")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    pub fn certs_ca_dir(&self) -> PathBuf {
        self.data_dir.join("certs").join("ca")
    }

    pub fn certs_sites_dir(&self) -> PathBuf {
        self.data_dir.join("certs").join("sites")
    }

    pub fn vhosts_dir(&self) -> PathBuf {
        self.data_dir.join("vhosts")
    }

    pub fn templates_dir(&self) -> PathBuf {
        self.data_dir.join("templates")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    pub fn models_gguf_dir(&self) -> PathBuf {
        self.data_dir.join("models").join("gguf")
    }

    pub fn lang_dir(&self) -> PathBuf {
        self.data_dir.join("lang")
    }
}

/// Safe path quoting for Nginx / Apache / Caddy configs containing Windows spaces (`ARCHITECTURE.md §2.3`).
pub fn to_forward_slash_quoted(path: &Path) -> String {
    let normalized = path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('"', "\\\"");
    format!("\"{normalized}\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::new_uuid_v4;
    use std::env;

    #[test]
    fn detects_all_cloud_sync_providers() {
        assert_eq!(
            detect_cloud_sync_provider(Path::new(r"C:\Users\Budi\OneDrive\MyEnv")),
            Some("OneDrive")
        );
        assert_eq!(
            detect_cloud_sync_provider(Path::new(r"C:\Users\Budi\OneDrive - Acme Corp\MyEnv")),
            Some("OneDrive")
        );
        assert_eq!(
            detect_cloud_sync_provider(Path::new(r"D:\Sync\Dropbox\MyEnv-Data")),
            Some("Dropbox")
        );
        assert_eq!(
            detect_cloud_sync_provider(Path::new(r"C:\Users\Budi\Google Drive\MyEnv")),
            Some("Google Drive")
        );
        assert_eq!(
            detect_cloud_sync_provider(Path::new(r"C:\Users\Budi\iCloudDrive\MyEnv")),
            Some("iCloudDrive")
        );
        assert_eq!(
            detect_cloud_sync_provider(Path::new(r"C:\Users\Budi Santoso\AppData\Local\MyEnv")),
            None
        );
    }

    #[test]
    fn resolves_portable_bootstrap_and_default_priority_order() {
        let base = env::temp_dir().join(format!("myenv-paths-test-{}", new_uuid_v4()));
        let exe_dir = base.join("bin");
        let local_app = base.join("LocalAppData");
        let user_profile = base.join("UserProfile");
        fs::create_dir_all(&exe_dir).unwrap();
        fs::create_dir_all(&local_app).unwrap();
        fs::create_dir_all(&user_profile).unwrap();

        // 1. Default %LOCALAPPDATA%\MyEnv + %USERPROFILE%\Sites
        let default_res = resolve_data_dir(&exe_dir, false, &local_app, &user_profile).unwrap();
        assert_eq!(default_res.source, DataDirSource::DefaultLocalAppData);
        assert!(!default_res.is_portable);
        assert_eq!(default_res.data_dir, local_app.join("MyEnv"));
        assert_eq!(default_res.projects_dir, user_profile.join("Sites"));

        // 2. bootstrap.json overrides default
        let bootstrap_dir = local_app.join("MyEnv");
        fs::create_dir_all(&bootstrap_dir).unwrap();
        let custom_dir = base.join("CustomMyEnvData");
        fs::write(
            bootstrap_dir.join("bootstrap.json"),
            serde_json::to_string(&BootstrapConfig {
                data_dir: custom_dir.clone(),
                projects_dir: None,
            })
            .unwrap(),
        )
        .unwrap();
        let boot_res = resolve_data_dir(&exe_dir, false, &local_app, &user_profile).unwrap();
        assert_eq!(boot_res.source, DataDirSource::BootstrapConfig);
        assert_eq!(boot_res.data_dir, custom_dir);

        // 3. Portable folder <exe_dir>\MyEnv-Data takes priority over bootstrap.json
        let portable_dir = exe_dir.join("MyEnv-Data");
        fs::create_dir_all(&portable_dir).unwrap();
        let folder_res = resolve_data_dir(&exe_dir, false, &local_app, &user_profile).unwrap();
        assert_eq!(folder_res.source, DataDirSource::PortableFolder);
        assert!(folder_res.is_portable);
        assert_eq!(folder_res.data_dir, portable_dir);

        // 4. --portable flag takes highest priority
        let flag_res = resolve_data_dir(&exe_dir, true, &local_app, &user_profile).unwrap();
        assert_eq!(flag_res.source, DataDirSource::PortableFlag);
        assert!(flag_res.is_portable);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cloud_sync_guard_blocks_onedrive_bootstrap_datadir() {
        let base = env::temp_dir().join(format!("myenv-cloud-test-{}", new_uuid_v4()));
        let exe_dir = base.join("bin");
        let local_app = base.join("LocalAppData");
        let user_profile = base.join("UserProfile");
        fs::create_dir_all(&exe_dir).unwrap();
        fs::create_dir_all(local_app.join("MyEnv")).unwrap();
        fs::write(
            local_app.join("MyEnv").join("bootstrap.json"),
            r#"{"dataDir":"C:\\Users\\Dev\\OneDrive\\MyEnvData"}"#,
        )
        .unwrap();

        let err = resolve_data_dir(&exe_dir, false, &local_app, &user_profile).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrCloudSyncDatadir);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn forward_slash_quoting_handles_windows_spaces() {
        let p = Path::new(r"C:\Users\Budi Santoso\Sites\my shop\public");
        assert_eq!(
            to_forward_slash_quoted(p),
            "\"C:/Users/Budi Santoso/Sites/my shop/public\""
        );
    }
}
