use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::new_uuid_v4;
use myenv_core::paths::guard_non_cloud_sync_dir;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf, Prefix};

/// Canonical filename for the per-user DPAPI-protected 32-byte helper shared secret.
pub const HELPER_SECRET_FILENAME: &str = "helper-secret.dpapi";

/// Canonical filename for the helper-owned per-user provisioned config under `%ProgramData%`.
pub const HELPER_CONFIG_FILENAME: &str = "config.json";

/// Well-known Windows `LOCAL SYSTEM` security identifier.
pub const LOCAL_SYSTEM_SID: &str = "S-1-5-18";

/// Helper-owned per-user configuration provisioned under
/// `<ProgramData>\MyEnv\Helper\users\<sha256(target_sid)>\config.json`.
///
/// The elevated helper reads `managed_data_dir` and optional `expected_client_exe` strictly
/// from this protected root instead of untrusted environment variables or user-writable
/// `bootstrap.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperProvisionedConfig {
    pub target_sid: String,
    pub managed_data_dir: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_client_exe: Option<PathBuf>,
}

/// Validates strict Windows SID string syntax (`S-1-<authority>-<sub1>[-<subN>...]`)
/// to prevent SDDL injection before interpolating a SID into an SDDL string.
pub fn validate_sid_syntax(sid: &str) -> MyEnvResult<()> {
    let Some(rest) = sid.strip_prefix("S-1-") else {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid Windows SID syntax (must start with 'S-1-'): '{sid}'"),
        ));
    };

    let parts: Vec<&str> = rest.split('-').collect();
    if parts.len() < 2 || parts.len() > 16 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid Windows SID segment count in '{sid}'"),
        ));
    }

    // First segment is the 48-bit Identifier Authority (decimal).
    let authority = parts[0];
    if authority.is_empty() || !authority.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid Windows SID identifier authority in '{sid}'"),
        ));
    }
    let authority_val: u64 = authority.parse().map_err(|_| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Windows SID identifier authority overflow in '{sid}'"),
        )
    })?;
    if authority_val > 0x0000_FFFF_FFFF_FFFF {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Windows SID identifier authority exceeds 48-bit limit in '{sid}'"),
        ));
    }

    // Remaining segments are 32-bit SubAuthorities (decimal).
    for sub in &parts[1..] {
        if sub.is_empty() || !sub.bytes().all(|b| b.is_ascii_digit()) || sub.parse::<u32>().is_err()
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid Windows SID sub-authority '{sub}' in '{sid}'"),
            ));
        }
    }

    Ok(())
}

/// Computes the deterministic lowercase SHA-256 hex digest of a Windows SID string.
pub fn sha256_sid_slug(sid: &str) -> String {
    let digest = Sha256::digest(sid.as_bytes());
    hex::encode(digest)
}

/// Builds the per-SID protected helper directory path:
/// `<program_data_root>\MyEnv\Helper\users\<sha256(SID)>` (`ARCHITECTURE.md §3`).
pub fn user_secret_dir(program_data_root: &Path, sid: &str) -> PathBuf {
    program_data_root
        .join("MyEnv")
        .join("Helper")
        .join("users")
        .join(sha256_sid_slug(sid))
}

/// Builds the per-SID helper-owned configuration path:
/// `<program_data_root>\MyEnv\Helper\users\<sha256(SID)>\config.json`.
pub fn user_config_path(program_data_root: &Path, sid: &str) -> PathBuf {
    user_secret_dir(program_data_root, sid).join(HELPER_CONFIG_FILENAME)
}

/// Computes the canonical per-SID Named Pipe path:
/// `\\.\pipe\MyEnv.Helper.<first-16-hex-of-sha256(SID)>`.
pub fn pipe_name_for_sid(sid: &str) -> String {
    let slug = sha256_sid_slug(sid);
    format!(r"\\.\pipe\MyEnv.Helper.{}", &slug[..16])
}

/// Builds a protected (non-inherited) owner-only DACL SDDL granting Full Control to
/// `LOCAL SYSTEM` and `BUILTIN\Administrators`, and least-privilege Read/Write (`GRGW`) to
/// the validated `owner_sid`:
/// `D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;<owner_sid>)`.
pub fn build_owner_only_sddl(owner_sid: &str) -> MyEnvResult<String> {
    validate_sid_syntax(owner_sid)?;
    Ok(format!(
        "D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;{owner_sid})"
    ))
}

/// Rejects drive roots (`C:\`, `D:\`), Windows system directories (`C:\Windows*`,
/// `C:\Program Files*`, `C:\Program Files (x86)*`, `C:\ProgramData*`), relative paths,
/// traversal, UNC/device prefixes, and NTFS ADS from being used as a managed `DataDir`.
pub fn reject_system_or_root_data_dir(path: &Path) -> MyEnvResult<()> {
    reject_unsafe_path_syntax_upfront(path)?;

    let normal_segments: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_ascii_lowercase()),
            _ => None,
        })
        .collect();

    if normal_segments.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Drive or filesystem root '{}' is forbidden as MyEnv DataDir",
                path.display()
            ),
        ));
    }

    let first = normal_segments[0].as_str();
    let is_forbidden_system_root = matches!(
        first,
        "windows"
            | "program files"
            | "program files (x86)"
            | "programdata"
            | "system volume information"
            | "$recycle.bin"
    ) || (first == "users" && normal_segments.len() == 1);

    if is_forbidden_system_root {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Protected Windows system directory '{}' is forbidden as MyEnv DataDir",
                path.display()
            ),
        )
        .with_detail("path", Value::String(path.display().to_string())));
    }

    Ok(())
}

/// Loads and validates `<program_data_root>\MyEnv\Helper\users\<sha256(target_sid)>\config.json`.
/// Returns `Ok(None)` if the file has not been provisioned yet.
pub fn load_helper_provisioned_config(
    program_data_root: &Path,
    target_sid: &str,
) -> MyEnvResult<Option<HelperProvisionedConfig>> {
    validate_sid_syntax(target_sid)?;
    let config_path = user_config_path(program_data_root, target_sid);
    reject_reparse_points_in_ancestry(&config_path)?;

    if !config_path.is_file() {
        return Ok(None);
    }

    let raw = fs::read_to_string(&config_path).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed reading helper provisioned config {}",
                config_path.display()
            ),
            e,
        )
    })?;
    let cfg: HelperProvisionedConfig = serde_json::from_str(&raw)?;
    validate_sid_syntax(&cfg.target_sid)?;
    if cfg.target_sid != target_sid {
        return Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            format!(
                "Provisioned helper config target_sid '{}' does not match expected SID '{target_sid}'",
                cfg.target_sid
            ),
        ));
    }

    reject_system_or_root_data_dir(&cfg.managed_data_dir)?;
    reject_reparse_points_in_ancestry(&cfg.managed_data_dir)?;
    guard_non_cloud_sync_dir(&cfg.managed_data_dir)?;

    if let Some(ref exe) = cfg.expected_client_exe {
        reject_reparse_points_in_ancestry(exe)?;
    }

    Ok(Some(cfg))
}

/// Validates and atomically writes `<program_data_root>\MyEnv\Helper\users\<sha256(target_sid)>\config.json`.
pub fn save_helper_provisioned_config(
    program_data_root: &Path,
    config: &HelperProvisionedConfig,
) -> MyEnvResult<PathBuf> {
    validate_sid_syntax(&config.target_sid)?;
    reject_system_or_root_data_dir(&config.managed_data_dir)?;
    reject_reparse_points_in_ancestry(&config.managed_data_dir)?;
    guard_non_cloud_sync_dir(&config.managed_data_dir)?;
    if let Some(ref exe) = config.expected_client_exe {
        reject_reparse_points_in_ancestry(exe)?;
    }

    let config_path = user_config_path(program_data_root, &config.target_sid);
    reject_reparse_points_in_ancestry(&config_path)?;

    let parent = config_path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Provisioned config path has no parent directory: {}",
                config_path.display()
            ),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed creating helper config directory {}",
                parent.display()
            ),
            e,
        )
    })?;
    reject_reparse_points_in_ancestry(parent)?;

    let serialized = serde_json::to_string_pretty(config)?;
    let tmp_path = parent.join(format!(".{HELPER_CONFIG_FILENAME}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(serialized.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp helper config {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(rename_err) = fs::rename(&tmp_path, &config_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!(
                "Failed atomically replacing helper config {}",
                config_path.display()
            ),
            rename_err,
        ));
    }

    Ok(config_path)
}

/// Validates ALL path components up front before touching the filesystem:
/// rejects empty strings, interior NULs, UNC/device prefixes (`\\`, `//`, `\\?\`, `\\.\`),
/// NTFS Alternate Data Streams (`:` outside drive prefix), `.` / `..` components,
/// trailing dot/space path segments, and relative / non-canonical-drive paths.
fn reject_unsafe_path_syntax_upfront(path: &Path) -> MyEnvResult<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        if path.as_os_str().encode_wide().any(|unit| unit == 0) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                "Path contains forbidden interior NUL code unit",
            ));
        }
    }

    let raw = path.to_string_lossy();
    if raw.trim().is_empty() || raw.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            "Path is empty or contains NUL bytes",
        ));
    }

    // Reject UNC and Win32 device / extended-length namespace prefixes (`\\`, `//`, `\\?\`, `\\.\`).
    if raw.starts_with(r"\\") || raw.starts_with("//") {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("UNC or device namespace path is forbidden: '{raw}'"),
        ));
    }

    // Reject NTFS Alternate Data Streams (any colon outside standard drive prefix `X:`).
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

    // Inspect raw segments first because `Path::components()` silently normalizes away interior `.`.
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
            Component::Normal(_) => {}
        }
    }

    #[cfg(windows)]
    {
        if !has_prefix || !has_root_dir {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Helper security check requires an absolute drive-letter path, got '{raw}'"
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
                format!("Helper security check requires an absolute path, got '{raw}'"),
            ));
        }
    }

    Ok(())
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::{c_void, OsStr};
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER,
        ERROR_PATH_NOT_FOUND, HANDLE, HLOCAL, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenUser, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY,
        TOKEN_USER,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileAttributesW, FILE_ATTRIBUTE_REPARSE_POINT, INVALID_FILE_ATTRIBUTES,
    };
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_LocalAppData, FOLDERID_ProgramData, SHGetKnownFolderPath,
    };

    /// RAII guard for an owned Win32 kernel `HANDLE` that always calls `CloseHandle` on drop.
    #[derive(Debug)]
    pub(crate) struct HandleGuard(HANDLE);

    // SAFETY: Win32 kernel handles are process-wide object table indices and can safely be moved
    // between threads when uniquely owned.
    unsafe impl Send for HandleGuard {}

    impl HandleGuard {
        pub(crate) fn new(handle: HANDLE) -> MyEnvResult<Self> {
            if handle.is_null() || handle == INVALID_HANDLE_VALUE {
                return Err(MyEnvError::internal(
                    "Attempted to wrap invalid Win32 HANDLE",
                ));
            }
            Ok(Self(handle))
        }

        pub(crate) fn raw(&self) -> HANDLE {
            self.0
        }
    }

    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: `self.0` is an exclusively owned valid Win32 handle.
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    /// RAII guard for Win32 `LocalAlloc`-backed pointers freed with `LocalFree`.
    pub(crate) struct LocalMemGuard(HLOCAL);

    impl LocalMemGuard {
        pub(crate) fn new(ptr: HLOCAL) -> Self {
            Self(ptr)
        }
    }

    impl Drop for LocalMemGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` was allocated by a Win32 API requiring `LocalFree`.
                unsafe {
                    LocalFree(self.0);
                }
                self.0 = ptr::null_mut();
            }
        }
    }

    /// RAII guard for COM task allocator memory (`SHGetKnownFolderPath`) freed via `CoTaskMemFree`.
    struct CoTaskMemGuard(*mut u16);

    impl Drop for CoTaskMemGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` was allocated by `SHGetKnownFolderPath` and must be freed via `CoTaskMemFree`.
                unsafe {
                    CoTaskMemFree(self.0.cast::<c_void>());
                }
                self.0 = ptr::null_mut();
            }
        }
    }

    fn resolve_known_folder(folder_id: &GUID, label: &str) -> MyEnvResult<PathBuf> {
        let mut wide_path: *mut u16 = ptr::null_mut();
        // SAFETY: `folder_id` is a valid Win32 KNOWNFOLDERID GUID and `wide_path` is immediately
        // wrapped in `CoTaskMemGuard` so `CoTaskMemFree` always runs (even on error if non-null).
        let hr = unsafe { SHGetKnownFolderPath(folder_id, 0, ptr::null_mut(), &mut wide_path) };
        let _guard = CoTaskMemGuard(wide_path);
        if hr < 0 || wide_path.is_null() {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!(
                    "SHGetKnownFolderPath({label}) failed (HRESULT 0x{:08X})",
                    hr as u32
                ),
            ));
        }

        let resolved = unsafe { wide_ptr_to_string(wide_path) };
        if resolved.trim().is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("SHGetKnownFolderPath({label}) returned an empty path"),
            ));
        }
        Ok(PathBuf::from(resolved))
    }

    /// Resolves the Windows `ProgramData` directory via Win32 `SHGetKnownFolderPath(&FOLDERID_ProgramData)`
    /// without trusting mutable environment variables (`%ProgramData%`).
    pub fn default_program_data_root() -> MyEnvResult<PathBuf> {
        resolve_known_folder(&FOLDERID_ProgramData, "FOLDERID_ProgramData")
    }

    /// Resolves the active Windows user's `LocalAppData` directory via Win32
    /// `SHGetKnownFolderPath(&FOLDERID_LocalAppData)` without trusting `%LOCALAPPDATA%`.
    pub fn default_local_appdata_root() -> MyEnvResult<PathBuf> {
        resolve_known_folder(&FOLDERID_LocalAppData, "FOLDERID_LocalAppData")
    }

    /// RAII guard wrapping a Win32 `PSECURITY_DESCRIPTOR` allocated by
    /// `ConvertStringSecurityDescriptorToSecurityDescriptorW` and freed via `LocalFree`.
    pub struct SecurityDescriptorGuard {
        sd: PSECURITY_DESCRIPTOR,
    }

    // SAFETY: The self-relative security descriptor buffer is immutable after creation and freed
    // exclusively on drop.
    unsafe impl Send for SecurityDescriptorGuard {}
    unsafe impl Sync for SecurityDescriptorGuard {}

    impl SecurityDescriptorGuard {
        /// Parses an SDDL string into an owned Win32 `SECURITY_DESCRIPTOR`.
        pub fn from_sddl(sddl: &str) -> MyEnvResult<Self> {
            let wide = to_wide_null(sddl)?;
            let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
            // SAFETY: `wide` is null-terminated UTF-16 and `sd` is a valid out pointer.
            let ok = unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    wide.as_ptr(),
                    SDDL_REVISION_1,
                    &mut sd,
                    ptr::null_mut(),
                )
            };
            if ok == 0 || sd.is_null() {
                let err = unsafe { GetLastError() };
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "ConvertStringSecurityDescriptorToSecurityDescriptorW failed (Win32 error {err})"
                    ),
                )
                .with_detail("win32_error", Value::from(err)));
            }
            Ok(Self { sd })
        }

        /// Builds a Win32 `SECURITY_ATTRIBUTES` referencing this descriptor.
        /// Caller MUST keep `self` alive while the returned `SECURITY_ATTRIBUTES` is used.
        pub fn as_security_attributes(&self) -> SECURITY_ATTRIBUTES {
            SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: self.sd,
                bInheritHandle: 0,
            }
        }

        /// Returns the raw non-null `PSECURITY_DESCRIPTOR` pointer.
        pub fn as_ptr(&self) -> PSECURITY_DESCRIPTOR {
            self.sd
        }
    }

    impl Drop for SecurityDescriptorGuard {
        fn drop(&mut self) {
            if !self.sd.is_null() {
                // SAFETY: `self.sd` was allocated by `ConvertStringSecurityDescriptorToSecurityDescriptorW`.
                unsafe {
                    LocalFree(self.sd as HLOCAL);
                }
                self.sd = ptr::null_mut();
            }
        }
    }

    pub(crate) fn to_wide_null(value: &str) -> MyEnvResult<Vec<u16>> {
        if value.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                "String contains forbidden interior NUL byte",
            ));
        }
        Ok(value.encode_utf16().chain(std::iter::once(0)).collect())
    }

    pub(crate) fn os_str_to_wide_null(value: &OsStr) -> MyEnvResult<Vec<u16>> {
        let mut wide = Vec::new();
        for unit in value.encode_wide() {
            if unit == 0 {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    "OsStr path contains forbidden interior NUL code unit",
                ));
            }
            wide.push(unit);
        }
        wide.push(0);
        Ok(wide)
    }

    /// Reads the `TokenUser` SID string from an already-opened Win32 access token handle.
    pub(crate) fn token_user_sid(token: HANDLE) -> MyEnvResult<String> {
        let mut required_bytes: u32 = 0;
        // SAFETY: First probe call passes null buffer to obtain required byte size.
        let first_ok = unsafe {
            GetTokenInformation(token, TokenUser, ptr::null_mut(), 0, &mut required_bytes)
        };
        if first_ok == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_INSUFFICIENT_BUFFER || required_bytes == 0 {
                return Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    format!("GetTokenInformation(TokenUser) size probe failed (Win32 error {err})"),
                )
                .with_detail("win32_error", Value::from(err)));
            }
        }

        let word_count = (required_bytes as usize).div_ceil(size_of::<usize>());
        let mut aligned_buf: Vec<usize> = vec![0; word_count.max(1)];
        let buf_len = u32::try_from(aligned_buf.len().saturating_mul(size_of::<usize>()))
            .map_err(|_| MyEnvError::internal("TokenUser buffer length overflowed u32"))?;

        // SAFETY: `aligned_buf` is pointer-aligned and at least `required_bytes` bytes long.
        let second_ok = unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                aligned_buf.as_mut_ptr().cast::<c_void>(),
                buf_len,
                &mut required_bytes,
            )
        };
        if second_ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("GetTokenInformation(TokenUser) failed (Win32 error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }

        if (required_bytes as usize) < size_of::<TOKEN_USER>() {
            return Err(MyEnvError::internal(format!(
                "GetTokenInformation(TokenUser) returned {required_bytes} bytes, fewer than TOKEN_USER ({})",
                size_of::<TOKEN_USER>()
            )));
        }

        // SAFETY: `aligned_buf` is pointer-aligned and contains at least `size_of::<TOKEN_USER>()`
        // initialized bytes populated by Windows.
        let token_user = unsafe { &*(aligned_buf.as_ptr().cast::<TOKEN_USER>()) };
        if token_user.User.Sid.is_null() {
            return Err(MyEnvError::internal(
                "TokenUser returned a null SID pointer",
            ));
        }

        let mut wide_sid_ptr: *mut u16 = ptr::null_mut();
        // SAFETY: `token_user.User.Sid` is valid for the lifetime of `aligned_buf`.
        let conv_ok = unsafe { ConvertSidToStringSidW(token_user.User.Sid, &mut wide_sid_ptr) };
        if conv_ok == 0 || wide_sid_ptr.is_null() {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("ConvertSidToStringSidW failed (Win32 error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }
        let _wide_guard = LocalMemGuard::new(wide_sid_ptr as HLOCAL);

        let sid_string = unsafe { wide_ptr_to_string(wide_sid_ptr) };
        validate_sid_syntax(&sid_string)?;
        Ok(sid_string)
    }

    unsafe fn wide_ptr_to_string(ptr: *const u16) -> String {
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        String::from_utf16_lossy(slice)
    }

    /// Queries the current process token and returns the active Windows user SID string
    /// (e.g. `S-1-5-21-...`).
    pub fn current_process_sid() -> MyEnvResult<String> {
        let mut token: HANDLE = ptr::null_mut();
        // SAFETY: `GetCurrentProcess()` returns a pseudo-handle that requires no closing.
        let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("OpenProcessToken failed (Win32 error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }
        let token_guard = HandleGuard::new(token)?;
        token_user_sid(token_guard.raw())
    }

    /// Validates all path components up front (rejecting NULs, UNC/device prefixes, ADS,
    /// `..`, `.`, and relative paths), then inspects every existing prefix component via Win32
    /// `GetFileAttributesW` and rejects any NTFS symlink, directory junction, or reparse point
    /// (`FILE_ATTRIBUTE_REPARSE_POINT`) with [`ErrorCode::ErrPathOutsideAllowlist`].
    pub fn reject_reparse_points_in_ancestry(path: &Path) -> MyEnvResult<()> {
        reject_unsafe_path_syntax_upfront(path)?;

        let mut current = PathBuf::new();
        for comp in path.components() {
            match comp {
                Component::Prefix(_) | Component::RootDir => {
                    current.push(comp);
                    continue;
                }
                Component::Normal(_) => {
                    current.push(comp);
                }
                Component::CurDir | Component::ParentDir => {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Traversal or curdir component rejected: '{}'",
                            path.display()
                        ),
                    ));
                }
            }

            let wide = os_str_to_wide_null(current.as_os_str())?;
            // SAFETY: `wide` is null-terminated UTF-16 with no interior NULs.
            let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
            if attrs == INVALID_FILE_ATTRIBUTES {
                let err = unsafe { GetLastError() };
                if err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
                    // Safe to break here because all remaining components were already validated
                    // to be strictly `Component::Normal` with zero `..` / `.` / ADS / UNC escapes.
                    break;
                }
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!(
                        "Failed to inspect Win32 file attributes for '{}': error {err}",
                        current.display()
                    ),
                )
                .with_detail("path", Value::String(current.display().to_string()))
                .with_detail("win32_error", Value::from(err)));
            }

            if (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!(
                        "Reparse point / junction / symlink rejected along path segment: '{}'",
                        current.display()
                    ),
                )
                .with_detail("path", Value::String(current.display().to_string())));
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use std::fs;

    pub fn default_program_data_root() -> MyEnvResult<PathBuf> {
        Ok(PathBuf::from(r"C:\ProgramData"))
    }

    pub fn default_local_appdata_root() -> MyEnvResult<PathBuf> {
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Win32 FOLDERID_LocalAppData resolution is only available on Windows",
        ))
    }

    pub struct SecurityDescriptorGuard;

    impl SecurityDescriptorGuard {
        pub fn from_sddl(_sddl: &str) -> MyEnvResult<Self> {
            Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "Win32 SDDL security descriptors are only available on Windows",
            ))
        }
    }

    pub fn current_process_sid() -> MyEnvResult<String> {
        Err(MyEnvError::new(
            ErrorCode::ErrHelperRequired,
            "Win32 process SID resolution is only available on Windows",
        ))
    }

    pub fn reject_reparse_points_in_ancestry(path: &Path) -> MyEnvResult<()> {
        reject_unsafe_path_syntax_upfront(path)?;
        let mut current = PathBuf::new();
        for comp in path.components() {
            current.push(comp);
            if let Ok(meta) = fs::symlink_metadata(&current) {
                if meta.file_type().is_symlink() {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Symlink detected along helper path segment: '{}'",
                            current.display()
                        ),
                    ));
                }
            }
        }
        Ok(())
    }
}

pub use imp::{
    current_process_sid, default_local_appdata_root, default_program_data_root,
    reject_reparse_points_in_ancestry, SecurityDescriptorGuard,
};
#[cfg(windows)]
pub(crate) use imp::{to_wide_null, token_user_sid, HandleGuard};

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::new_uuid_v4;
    use std::fs;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn current_sid_and_per_sid_paths_and_sddl_work_on_windows() {
        let sid = current_process_sid().expect("current_process_sid should succeed on Windows");
        assert!(
            sid.starts_with("S-1-5-"),
            "Expected standard Windows user SID S-1-5-..., got '{sid}'"
        );
        assert!(validate_sid_syntax(&sid).is_ok());

        // Win32 SHGetKnownFolderPath resolves real ProgramData and LocalAppData
        let prog_data =
            default_program_data_root().expect("SHGetKnownFolderPath(ProgramData) should succeed");
        assert!(prog_data.is_absolute());
        assert!(prog_data.is_dir());

        let local_app = default_local_appdata_root()
            .expect("SHGetKnownFolderPath(LocalAppData) should succeed");
        assert!(local_app.is_absolute());
        assert!(local_app.is_dir());

        // user_secret_dir hashes SID (never exposes raw SID in path)
        let slug = sha256_sid_slug(&sid);
        assert_eq!(slug.len(), 64);
        let dir = user_secret_dir(Path::new(r"C:\ProgramData"), &sid);
        assert_eq!(
            dir,
            PathBuf::from(r"C:\ProgramData")
                .join("MyEnv")
                .join("Helper")
                .join("users")
                .join(&slug)
        );
        assert!(!dir.to_string_lossy().contains(&sid));

        // pipe_name_for_sid uses first 16 hex chars of sha256(SID)
        let pipe = pipe_name_for_sid(&sid);
        assert_eq!(pipe, format!(r"\\.\pipe\MyEnv.Helper.{}", &slug[..16]));

        // Owner-only SDDL grants least-privilege GRGW to owner_sid and parses cleanly via Win32
        let sddl = build_owner_only_sddl(&sid).expect("valid SID should build SDDL");
        assert_eq!(
            sddl,
            format!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;{sid})")
        );
        let guard = SecurityDescriptorGuard::from_sddl(&sddl)
            .expect("ConvertStringSecurityDescriptorToSecurityDescriptorW should succeed");
        let sa = guard.as_security_attributes();
        assert!(!sa.lpSecurityDescriptor.is_null());
        assert_eq!(sa.bInheritHandle, 0);
        drop(guard); // verifies clean LocalFree
    }

    #[test]
    fn build_owner_only_sddl_rejects_malformed_or_injection_sids() {
        let bad_sids = [
            "",
            "S-2-5-18",
            "S-1-5",
            "S-1-5-21-1001)(A;;GA;;;WD",
            "S-1-5-21-abc-1001",
            "S-1-5-21-1001 ",
            "WD",
            "S-1-99999999999999999999-1",
            "S-1-5-99999999999999",
        ];
        for bad in bad_sids {
            let err = build_owner_only_sddl(bad).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for '{bad}'"
            );
        }
    }

    #[test]
    fn reject_reparse_points_in_ancestry_passes_for_real_temp_file_and_blocks_bypasses() {
        let dir = TempDirGuard(
            std::env::temp_dir().join(format!("myenv-reparse-test-{}", new_uuid_v4())),
        );
        fs::create_dir_all(&dir.0).unwrap();
        let file = dir.0.join("sample.txt");
        fs::write(&file, b"hello").unwrap();

        let res = reject_reparse_points_in_ancestry(&file);
        assert!(res.is_ok(), "Expected Ok on real temp file, got {res:?}");

        // Non-existent child under real temp dir should also pass cleanly
        let future_file = dir.0.join("not-yet-created.dpapi");
        assert!(reject_reparse_points_in_ancestry(&future_file).is_ok());

        // Regression tests for H-1 upfront traversal, relative, UNC/device, curdir, NUL, and ADS bypasses
        let bad_paths = [
            r"C:\Temp\nonexistent\..\evil\req.dpapi",
            r"C:\Temp\.\req.dpapi",
            r"relative\req.dpapi",
            r".\req.dpapi",
            r"C:relative\req.dpapi",
            r"\Temp\req.dpapi",
            r"\\server\share\file",
            r"\\?\C:\Temp\req.dpapi",
            r"\\.\C:\Temp\req.dpapi",
            r"//server/share/file",
            r"C:\Temp\file.txt:ads",
            "C:\\Temp\\null\0byte.dpapi",
        ];
        for bad in bad_paths {
            let err = reject_reparse_points_in_ancestry(Path::new(bad)).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for '{bad}'"
            );
        }
    }

    #[test]
    fn reject_system_or_root_data_dir_and_provisioned_config_roundtrip() {
        for forbidden in [
            r"C:\",
            r"D:\",
            r"C:\Windows",
            r"C:\Windows\System32\MyEnv",
            r"C:\Program Files",
            r"C:\Program Files\MyEnv",
            r"C:\Program Files (x86)\MyEnv",
            r"C:\ProgramData",
            r"C:\ProgramData\MyEnv",
            r"C:\Users",
            r"relative\MyEnv",
            r"C:\Temp\..\MyEnv",
        ] {
            let err = reject_system_or_root_data_dir(Path::new(forbidden)).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for DataDir '{forbidden}'"
            );
        }

        let dir =
            TempDirGuard(std::env::temp_dir().join(format!("myenv-prov-cfg-{}", new_uuid_v4())));
        let prog_data = dir.0.join("ProgramData");
        let data_dir = dir.0.join("UserDataDir");
        fs::create_dir_all(&prog_data).unwrap();
        fs::create_dir_all(&data_dir).unwrap();

        let sid = "S-1-5-21-1001-2002-3003-1001";
        assert!(load_helper_provisioned_config(&prog_data, sid)
            .unwrap()
            .is_none());

        let cfg = HelperProvisionedConfig {
            target_sid: sid.to_string(),
            managed_data_dir: data_dir.clone(),
            expected_client_exe: std::env::current_exe().ok(),
        };
        save_helper_provisioned_config(&prog_data, &cfg).unwrap();
        let loaded = load_helper_provisioned_config(&prog_data, sid)
            .unwrap()
            .expect("provisioned config should load");
        assert_eq!(loaded, cfg);

        // Tampering target_sid in config file must fail closed on load
        let cfg_path = user_config_path(&prog_data, sid);
        let wrong_sid_cfg = HelperProvisionedConfig {
            target_sid: "S-1-5-21-9999-9999-9999-1002".to_string(),
            managed_data_dir: data_dir,
            expected_client_exe: None,
        };
        fs::write(&cfg_path, serde_json::to_string(&wrong_sid_cfg).unwrap()).unwrap();
        assert_eq!(
            load_helper_provisioned_config(&prog_data, sid)
                .unwrap_err()
                .code,
            ErrorCode::ErrHelperRequired
        );
    }

    #[test]
    fn reject_trailing_dot_and_space_segments_in_reparse_and_data_dir_guards() {
        for bad in [
            r"C:\Windows.\MyEnv",
            r"C:\Windows \MyEnv",
            r"C:\ProgramData.\MyEnv",
        ] {
            let reparse_err = reject_reparse_points_in_ancestry(Path::new(bad)).unwrap_err();
            assert_eq!(
                reparse_err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist from reject_reparse_points_in_ancestry for '{bad}'"
            );

            let data_dir_err = reject_system_or_root_data_dir(Path::new(bad)).unwrap_err();
            assert_eq!(
                data_dir_err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist from reject_system_or_root_data_dir for '{bad}'"
            );
        }
    }
}
