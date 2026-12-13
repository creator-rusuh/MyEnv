use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};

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
                MyEnvError::from_io(format!("Failed reading {}", bootstrap_path.display()), e)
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

    validate_config_path_safe(&resolved.data_dir)?;
    validate_config_path_safe(&resolved.projects_dir)?;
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

/// Returns `true` if `segment` matches a Windows reserved DOS device name
/// (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`), ignoring extensions and trailing spaces.
pub fn is_windows_reserved_device_name(segment: &str) -> bool {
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

/// Returns `true` if `meta` represents a symlink or Windows NTFS reparse point (junction/mount point).
#[cfg(windows)]
pub fn is_metadata_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    meta.file_type().is_symlink() || (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

/// Returns `true` if `meta` represents a symlink.
#[cfg(not(windows))]
pub fn is_metadata_reparse_or_symlink(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

/// Rejects `\r`, `\n`, and `\0` control characters in filesystem paths used for DataDir resolution
/// or rendered into service configuration templates (`[FINDING-M4]`).
pub fn validate_config_path_safe(path: &Path) -> MyEnvResult<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        if path
            .as_os_str()
            .encode_wide()
            .any(|unit| unit == 0 || unit == u16::from(b'\r') || unit == u16::from(b'\n'))
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Path contains forbidden newline (CR/LF) or NUL control characters",
            ));
        }
    }

    let raw = path.to_string_lossy();
    if raw.contains('\r') || raw.contains('\n') || raw.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Path contains forbidden newline (CR/LF) or NUL control characters",
        ));
    }
    Ok(())
}

/// Validates a local filesystem path upfront (rejecting UNC, Win32 device prefixes, NTFS ADS,
/// `..`/`.`, NUL/CR/LF, trailing `.`/space, Windows reserved device names, and non-absolute paths)
/// and walks all existing ancestors via `symlink_metadata`, failing closed on any symlink/reparse
/// point or unexpected I/O error other than `NotFound`.
pub fn validate_local_path_no_reparse(path: &Path) -> MyEnvResult<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        if path
            .as_os_str()
            .encode_wide()
            .any(|unit| unit == 0 || unit == u16::from(b'\r') || unit == u16::from(b'\n'))
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                "Path contains forbidden interior NUL or newline code unit",
            ));
        }
    }

    let raw = path.to_string_lossy();
    if raw.trim().is_empty() || raw.contains('\0') || raw.contains('\r') || raw.contains('\n') {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            "Path is empty or contains forbidden NUL/newline bytes",
        ));
    }

    if raw.starts_with(r"\\") || raw.starts_with("//") {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("UNC or device namespace path is forbidden: '{raw}'"),
        ));
    }

    let mut colon_indices = raw.match_indices(':').map(|(i, _)| i);
    if let Some(first) = colon_indices.next() {
        let valid_drive_colon = first == 1
            && raw
                .as_bytes()
                .first()
                .map(|b| b.is_ascii_alphabetic())
                .unwrap_or(false);
        if !valid_drive_colon || colon_indices.next().is_some() {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!("NTFS Alternate Data Stream or malformed colon forbidden in path: '{raw}'"),
            ));
        }
    }

    for segment in raw.split(['\\', '/']) {
        if segment == "." || segment == ".." {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Relative dot segment ('{segment}') is strictly forbidden in path: '{raw}'"
                ),
            ));
        }
        if !segment.is_empty() && (segment.ends_with('.') || segment.ends_with(' ')) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!("Windows-unsafe trailing dot or space in path segment '{segment}'"),
            ));
        }
    }

    let mut has_prefix = false;
    let mut has_root_dir = false;
    for comp in path.components() {
        match comp {
            Component::ParentDir | Component::CurDir => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!("Path traversal or curdir component is strictly forbidden: '{raw}'"),
                ));
            }
            Component::Prefix(prefix_comp) => {
                if !matches!(prefix_comp.kind(), Prefix::Disk(_)) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!("Non-disk path prefix is forbidden: '{raw}'"),
                    ));
                }
                has_prefix = true;
            }
            Component::RootDir => {
                has_root_dir = true;
            }
            Component::Normal(seg) => {
                let seg_str = seg.to_string_lossy();
                if is_windows_reserved_device_name(&seg_str) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Windows reserved device name '{seg_str}' is forbidden in path: '{raw}'"
                        ),
                    ));
                }
            }
        }
    }

    #[cfg(windows)]
    {
        if !has_prefix || !has_root_dir {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Local path security check requires an absolute drive-letter path, got '{raw}'"
                ),
            ));
        }
    }

    #[cfg(not(windows))]
    {
        let _ = has_prefix;
        if !has_root_dir {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!("Local path security check requires an absolute path, got '{raw}'"),
            ));
        }
    }

    let mut current = Some(path);
    while let Some(p) = current {
        if p.as_os_str().is_empty() {
            break;
        }
        match fs::symlink_metadata(p) {
            Ok(meta) => {
                if is_metadata_reparse_or_symlink(&meta) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Symlink or NTFS reparse point is forbidden along path '{}'",
                            p.display()
                        ),
                    )
                    .with_hint(
                        "Store MyEnv files on a direct local path without symlinks or junctions.",
                    ));
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!(
                        "Failed inspecting metadata along path '{}' (failing closed): {err}",
                        p.display()
                    ),
                ));
            }
        }
        current = p.parent();
    }

    Ok(())
}

/// Safe path quoting for Nginx / Apache / Caddy / runtime configs containing Windows spaces
/// (`ARCHITECTURE.md §2.3`), stripping any CR/LF/NUL control characters and escaping `"`.
pub fn to_forward_slash_quoted(path: &Path) -> String {
    let normalized = path
        .to_string_lossy()
        .replace(['\r', '\n', '\0'], "")
        .replace('\\', "/")
        .replace('"', "\\\"");
    format!("\"{normalized}\"")
}

/// Safe single-quoted path literal for PostgreSQL `postgresql.conf`, converting `\` to `/`,
/// stripping CR/LF/NUL control characters, and escaping literal single quotes (`'` -> `''`).
pub fn to_postgres_single_quoted(path: &Path) -> String {
    let normalized = path
        .to_string_lossy()
        .replace(['\r', '\n', '\0'], "")
        .replace('\\', "/")
        .replace('\'', "''");
    format!("'{normalized}'")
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

    #[test]
    fn postgres_single_quoting_escapes_apostrophes_and_strips_control_chars() {
        let p = Path::new("C:\\Users\\O'Connor\\MyEnv Data\r\n\\logs");
        assert_eq!(
            to_postgres_single_quoted(p),
            "'C:/Users/O''Connor/MyEnv Data/logs'"
        );

        let bad_nl = Path::new("C:\\Users\\Dev\nInjected\\MyEnv");
        assert_eq!(
            validate_config_path_safe(bad_nl).unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        let bad_nul = Path::new("C:\\Users\\Dev\0Injected\\MyEnv");
        assert_eq!(
            validate_config_path_safe(bad_nul).unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
    }

    #[test]
    fn local_path_validator_blocks_unc_ads_traversal_and_reserved_names() {
        let bad_paths = [
            r"\\attacker\share\evil.dll",
            "//attacker/share/evil.dll",
            r"C:\Temp\file.dll:ads",
            r"C:\Temp\..\Windows\evil.dll",
            r"C:\Temp\CON.dll",
            r"C:\Temp\NUL",
            r"C:\Temp\trailing.",
            r"C:\Temp\trailing ",
            "relative\\path.dll",
        ];
        for raw in bad_paths {
            let err = validate_local_path_no_reparse(Path::new(raw)).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for '{raw}', got {err:?}"
            );
        }

        assert!(is_windows_reserved_device_name("CON"));
        assert!(is_windows_reserved_device_name("con.dll"));
        assert!(is_windows_reserved_device_name("COM9.txt"));
        assert!(is_windows_reserved_device_name("LPT1 "));
        assert!(!is_windows_reserved_device_name("config.ini"));
    }
}
