use crate::protocol::HostsEntry;
use crate::win_security::reject_reparse_points_in_ancestry;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde_json::Value;
use std::path::{Component, Path, PathBuf};

/// Strict allowlist of Windows HTTP.sys services permitted for `stop_windows_service_verified`
/// (`ARCHITECTURE.md §3.3`).
pub const ALLOWED_HTTP_SYS_SERVICES: &[&str] = &["W3SVC", "MsDepSvc", "ReportServer", "WinRM"];

/// Enforces Allowed-Roots ACL on every filesystem path accepted by `myenv.exe --helper`
/// (`ARCHITECTURE.md §3.2 & §9.1`). Rejects `..` traversal, symlinks/reparse points,
/// NTFS Alternate Data Streams, and paths outside MyEnv managed roots.
#[derive(Debug, Clone)]
pub struct AllowedRootsAcl {
    pub hosts_file: PathBuf,
    pub managed_data_dir: PathBuf,
    pub helper_install_root: PathBuf,
}

impl AllowedRootsAcl {
    pub fn new(
        hosts_file: PathBuf,
        managed_data_dir: PathBuf,
        helper_install_root: PathBuf,
    ) -> Self {
        Self {
            hosts_file,
            managed_data_dir,
            helper_install_root,
        }
    }

    /// Validates that a certificate path resides strictly inside `<DataDir>\certs\ca`.
    pub fn validate_root_ca_path(&self, candidate: &Path) -> MyEnvResult<PathBuf> {
        let ca_root = self.managed_data_dir.join("certs").join("ca");
        self.validate_under_root(candidate, &ca_root, "Root CA directory")
    }

    /// Validates that a PATH junction folder resides strictly inside `<DataDir>\env`.
    pub fn validate_env_junction_dir(&self, candidate: &Path) -> MyEnvResult<PathBuf> {
        let env_root = self.managed_data_dir.join("env");
        self.validate_under_root(candidate, &env_root, "Managed PATH env directory")
    }

    /// Validates that an executable path for autostart/helper resides strictly under
    /// `<helper_install_root>` or `<managed_data_dir>`.
    pub fn validate_managed_path(&self, candidate: &Path) -> MyEnvResult<PathBuf> {
        if let Ok(p) = self.validate_under_root(candidate, &self.managed_data_dir, "MyEnv DataDir")
        {
            return Ok(p);
        }
        self.validate_under_root(
            candidate,
            &self.helper_install_root,
            "MyEnv Protected Helper Root",
        )
    }

    /// Validates that a path falls within any MyEnv allowlisted root (`managed_data_dir`,
    /// `helper_install_root`, or exact `hosts_file`).
    pub fn validate_path(&self, candidate: &Path) -> MyEnvResult<PathBuf> {
        if let Ok(p) = self.validate_managed_path(candidate) {
            return Ok(p);
        }
        self.validate_hosts_file_path(candidate)
    }

    /// Validates that a target matches the canonical Windows `hosts` file exactly.
    pub fn validate_hosts_file_path(&self, candidate: &Path) -> MyEnvResult<PathBuf> {
        reject_unsafe_path_syntax(candidate)?;
        let norm_candidate = normalize_path_ci(candidate);
        let norm_hosts = normalize_path_ci(&self.hosts_file);
        if norm_candidate != norm_hosts {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Path '{}' is not the allowed Windows hosts file '{}'",
                    candidate.display(),
                    self.hosts_file.display()
                ),
            ));
        }
        reject_reparse_points_along_existing_path(candidate)?;
        Ok(candidate.to_path_buf())
    }

    fn validate_under_root(
        &self,
        candidate: &Path,
        allowed_root: &Path,
        root_label: &str,
    ) -> MyEnvResult<PathBuf> {
        reject_unsafe_path_syntax(candidate)?;
        reject_unsafe_path_syntax(allowed_root)?;

        let norm_candidate = normalize_path_ci(candidate);
        let norm_root = normalize_path_ci(allowed_root);

        let is_exact = norm_candidate == norm_root;
        let is_child = norm_candidate.starts_with(&format!("{norm_root}/"));

        if !is_exact && !is_child {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Path '{}' is outside allowed {root_label} '{}'",
                    candidate.display(),
                    allowed_root.display()
                ),
            )
            .with_detail("candidate", Value::String(candidate.display().to_string()))
            .with_detail(
                "allowed_root",
                Value::String(allowed_root.display().to_string()),
            ));
        }

        reject_reparse_points_along_existing_path(candidate)?;
        Ok(candidate.to_path_buf())
    }
}

/// Rejects `..` parent traversal, relative paths, NUL bytes, UNC prefix escapes, and NTFS ADS (`:`).
fn reject_unsafe_path_syntax(path: &Path) -> MyEnvResult<()> {
    let raw = path.to_string_lossy();
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            "Path is empty or contains NUL bytes",
        ));
    }

    // Reject extended-length / UNC escapes (`\\?\`, `\\.\`, `\\server\share`)
    if raw.starts_with(r"\\") || raw.starts_with("//") {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("UNC or device namespace path is forbidden: '{raw}'"),
        ));
    }

    // Reject NTFS Alternate Data Streams (any colon outside the drive prefix `X:`)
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

    // Reject any `..` traversal component or relative path
    let mut has_root = false;
    for comp in path.components() {
        match comp {
            Component::ParentDir => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!("Path traversal ('..') is strictly forbidden: '{raw}'"),
                ));
            }
            Component::RootDir | Component::Prefix(_) => {
                has_root = true;
            }
            _ => {}
        }
    }

    if !has_root {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Helper ACL requires an absolute path, got relative path '{raw}'"),
        ));
    }

    Ok(())
}

/// Verifies that no existing segment along `path` is a symlink, NTFS junction, or reparse point.
fn reject_reparse_points_along_existing_path(path: &Path) -> MyEnvResult<()> {
    reject_reparse_points_in_ancestry(path)
}

fn normalize_path_ci(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

/// Validates Windows `hosts` entries before writing `# BEGIN MYENV MANAGED` (`ARCHITECTURE.md §3.3`).
pub fn validate_hosts_entries(entries: &[HostsEntry]) -> MyEnvResult<()> {
    for entry in entries {
        if entry.ip != "127.0.0.1" && entry.ip != "::1" {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Hosts entry IP '{}' must be loopback (127.0.0.1 or ::1)",
                    entry.ip
                ),
            ));
        }
        if !is_valid_hostname(&entry.hostname) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Invalid or unsafe hostname in hosts entry: '{}'",
                    entry.hostname
                ),
            ));
        }
    }
    Ok(())
}

fn is_valid_hostname(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

/// Validates service name against the explicit HTTP.sys allowlist (`ARCHITECTURE.md §3.3`).
pub fn validate_windows_service_name(service_name: &str) -> MyEnvResult<()> {
    if ALLOWED_HTTP_SYS_SERVICES
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(service_name))
    {
        Ok(())
    } else {
        Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Windows service '{service_name}' is not in the helper HTTP.sys allowlist"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_acl() -> AllowedRootsAcl {
        AllowedRootsAcl::new(
            PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts"),
            PathBuf::from(r"C:\Users\Dev\AppData\Local\MyEnv"),
            PathBuf::from(r"C:\ProgramData\MyEnv\Helper"),
        )
    }

    #[test]
    fn allows_managed_paths_and_rejects_traversal_or_outside_roots() {
        let acl = test_acl();

        // Valid managed paths
        assert!(acl
            .validate_root_ca_path(Path::new(
                r"C:\Users\Dev\AppData\Local\MyEnv\certs\ca\MyEnv-Root-CA.crt"
            ))
            .is_ok());
        assert!(acl
            .validate_env_junction_dir(Path::new(r"C:\Users\Dev\AppData\Local\MyEnv\env\php"))
            .is_ok());
        assert!(acl
            .validate_hosts_file_path(Path::new(r"C:\Windows\System32\drivers\etc\hosts"))
            .is_ok());

        // Traversal attacks rejected
        let traversal = acl
            .validate_root_ca_path(Path::new(
                r"C:\Users\Dev\AppData\Local\MyEnv\certs\ca\..\..\..\..\Windows\System32\cmd.exe",
            ))
            .unwrap_err();
        assert_eq!(traversal.code, ErrorCode::ErrPathOutsideAllowlist);

        // Non-managed system path rejected
        let outside = acl
            .validate_managed_path(Path::new(r"C:\Windows\System32\drivers\etc\hosts"))
            .unwrap_err();
        assert_eq!(outside.code, ErrorCode::ErrPathOutsideAllowlist);

        // Prefix confusion attack (`MyEnvEvil` vs `MyEnv`) rejected
        let prefix_spoof = acl
            .validate_managed_path(Path::new(r"C:\Users\Dev\AppData\Local\MyEnvEvil\evil.exe"))
            .unwrap_err();
        assert_eq!(prefix_spoof.code, ErrorCode::ErrPathOutsideAllowlist);

        // NTFS ADS rejected
        let ads = acl
            .validate_root_ca_path(Path::new(
                r"C:\Users\Dev\AppData\Local\MyEnv\certs\ca\MyEnv-Root-CA.crt:hidden",
            ))
            .unwrap_err();
        assert_eq!(ads.code, ErrorCode::ErrPathOutsideAllowlist);
    }

    #[test]
    fn validates_hosts_entries_and_windows_service_allowlist() {
        assert!(validate_hosts_entries(&[HostsEntry {
            ip: "127.0.0.1".into(),
            hostname: "shop.test".into(),
        }])
        .is_ok());

        // Non-loopback IP rejected
        assert!(validate_hosts_entries(&[HostsEntry {
            ip: "8.8.8.8".into(),
            hostname: "shop.test".into(),
        }])
        .is_err());

        // Newline injection in hostname rejected
        assert!(validate_hosts_entries(&[HostsEntry {
            ip: "127.0.0.1".into(),
            hostname: "shop.test\n1.2.3.4 evil.com".into(),
        }])
        .is_err());

        assert!(validate_windows_service_name("W3SVC").is_ok());
        assert!(validate_windows_service_name("WinDefend").is_err());
    }
}
