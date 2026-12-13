use futures_util::StreamExt;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::new_uuid_v4;
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::redirect::Policy;
use reqwest::{Client, Proxy, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

const SHA256_CHUNK_BYTES: usize = 65_536;
const CONTROL_POLL_INTERVAL: Duration = Duration::from_millis(20);
const MAX_DOWNLOAD_REDIRECTS: usize = 10;

/// Default maximum number of entries permitted in a single MyEnv `.zip` archive.
pub const DEFAULT_ZIP_MAX_ENTRIES: usize = 10_000;
/// Default maximum uncompressed size of any single file entry (1 GiB).
pub const DEFAULT_ZIP_MAX_ENTRY_BYTES: u64 = 1024 * 1024 * 1024;
/// Default maximum cumulative uncompressed size across an entire archive (2 GiB).
pub const DEFAULT_ZIP_MAX_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Resource limits enforced while extracting `.zip` archives to mitigate zip bombs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZipExtractionLimits {
    pub max_entries: usize,
    pub max_entry_bytes: u64,
    pub max_total_bytes: u64,
}

impl Default for ZipExtractionLimits {
    fn default() -> Self {
        Self {
            max_entries: DEFAULT_ZIP_MAX_ENTRIES,
            max_entry_bytes: DEFAULT_ZIP_MAX_ENTRY_BYTES,
            max_total_bytes: DEFAULT_ZIP_MAX_TOTAL_BYTES,
        }
    }
}

/// Result of streaming SHA-256 verification against a manifest-locked expected digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecksumReport {
    pub verified: bool,
    pub actual_sha256: String,
    pub bytes_read: u64,
}

/// Optional HTTP/HTTPS/SOCKS5 proxy settings for [`DownloadManager`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProxyConfig {
    /// Supports `http://`, `https://`, `socks5://`, `socks5h://`.
    pub url: String,
    pub username: Option<String>,
    pub password: Option<String>,
}

impl fmt::Debug for DownloadProxyConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DownloadProxyConfig")
            .field("url", &sanitize_url_for_display(&self.url))
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[REDACTED]"))
            .finish()
    }
}

/// Strips embedded credentials (`user:pass@`), query strings (`?...`), and fragments (`#...`)
/// from a URL string before including it in logs, debug output, or structured error envelopes.
pub fn sanitize_url_for_display(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if let Ok(mut parsed) = Url::parse(trimmed) {
        if parsed.has_authority()
            && parsed.set_username("").is_ok()
            && parsed.set_password(None).is_ok()
        {
            parsed.set_query(None);
            parsed.set_fragment(None);
            return parsed.into();
        }
    }

    sanitize_raw_url_fallback(trimmed)
}

fn sanitize_raw_url_fallback(trimmed: &str) -> String {
    let without_fragment = trimmed.split('#').next().unwrap_or(trimmed);
    let without_query = without_fragment
        .split('?')
        .next()
        .unwrap_or(without_fragment);

    if let Some((scheme, rest)) = without_query.split_once("://") {
        let (authority, path_part) = match rest.find('/') {
            Some(slash_idx) => (&rest[..slash_idx], &rest[slash_idx..]),
            None => (rest, ""),
        };
        let sanitized_authority = authority
            .rsplit_once('@')
            .map(|(_, host)| host)
            .unwrap_or(authority);
        format!("{scheme}://{sanitized_authority}{path_part}")
    } else {
        let (head, tail) = match without_query.find('/') {
            Some(slash_idx) => (&without_query[..slash_idx], &without_query[slash_idx..]),
            None => (without_query, ""),
        };
        let sanitized_head = head.rsplit_once('@').map(|(_, host)| host).unwrap_or(head);
        format!("{sanitized_head}{tail}")
    }
}

fn scrub_urls_in_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;

    while let Some(rel_sep) = text[cursor..].find("://") {
        let sep_idx = cursor + rel_sep;
        let mut scheme_start = sep_idx;
        while scheme_start > cursor {
            let b = text.as_bytes()[scheme_start - 1];
            if b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.') {
                scheme_start -= 1;
            } else {
                break;
            }
        }

        if scheme_start == sep_idx {
            out.push_str(&text[cursor..sep_idx + 3]);
            cursor = sep_idx + 3;
            continue;
        }

        out.push_str(&text[cursor..scheme_start]);

        let mut url_end = sep_idx + 3;
        while url_end < text.len() {
            let ch = text[url_end..].chars().next().unwrap_or(' ');
            if ch.is_whitespace() || matches!(ch, ')' | '(' | '\'' | '"' | '<' | '>' | ',' | ';') {
                break;
            }
            url_end += ch.len_utf8();
        }

        out.push_str(&sanitize_url_for_display(&text[scheme_start..url_end]));
        cursor = url_end;
    }

    out.push_str(&text[cursor..]);
    out
}

fn format_reqwest_error(err: reqwest::Error) -> String {
    let stripped = err.without_url();
    scrub_urls_in_text(&stripped.to_string())
}

/// Validates that `expected_sha256` is strictly 64 ASCII hexadecimal characters BEFORE
/// performing any filesystem or network I/O, returning its normalized lowercase form.
pub fn validate_sha256_hex(expected_sha256: &str) -> MyEnvResult<String> {
    let normalized = expected_sha256.trim().to_ascii_lowercase();
    if normalized.len() != 64 || !normalized.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(MyEnvError::new(
            ErrorCode::ErrChecksumMismatch,
            "Invalid expected SHA-256 digest: must be exactly 64 ASCII hexadecimal characters",
        )
        .with_hint("Provide a valid 64-character hexadecimal SHA-256 checksum.")
        .with_detail("expectedLength", Value::from(normalized.len())));
    }
    Ok(normalized)
}

fn open_file_shared_read(path: &Path) -> io::Result<File> {
    let mut opts = fs::OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ (0x00000001): prevents concurrent writers/renamers from mutating the
        // verified file between SHA-256 streaming and ZIP extraction.
        const FILE_SHARE_READ: u32 = 0x0000_0001;
        opts.share_mode(FILE_SHARE_READ);
    }
    opts.open(path)
}

/// Lifecycle state emitted via [`DownloadProgress`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    Queued,
    Downloading,
    Paused,
    Verifying,
    Extracting,
    Completed,
    Cancelled,
    Failed,
}

/// Streaming progress update emitted during verified downloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgress {
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<f32>,
    pub state: DownloadState,
}

/// Thread-safe pause/resume/cancel control handle shared between UI and [`DownloadManager`].
#[derive(Debug, Clone, Default)]
pub struct DownloadControl {
    paused: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
}

impl DownloadControl {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::SeqCst);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// Verifies a file's SHA-256 digest by streaming 64 KiB chunks.
///
/// Validates `expected_sha256` is strictly 64 ASCII hexadecimal characters before touching disk.
/// Comparison is case-insensitive hex. Returns [`ErrorCode::ErrChecksumMismatch`] with
/// `expectedSha256`, `actualSha256`, and `bytesRead` details whenever the digest does not match.
pub fn verify_file_sha256(path: &Path, expected_sha256: &str) -> MyEnvResult<ChecksumReport> {
    let expected_norm = validate_sha256_hex(expected_sha256)?;
    let mut file = open_file_shared_read(path).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed opening '{}' for SHA-256 verification",
                path.display()
            ),
            e,
        )
    })?;

    verify_open_file_sha256(&mut file, path, &expected_norm)
}

fn verify_open_file_sha256(
    file: &mut File,
    path: &Path,
    expected_norm: &str,
) -> MyEnvResult<ChecksumReport> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; SHA256_CHUNK_BYTES];
    let mut bytes_read: u64 = 0;

    loop {
        let n = file.read(&mut buf).map_err(|e| {
            MyEnvError::from_io(
                format!(
                    "Failed reading '{}' during SHA-256 verification",
                    path.display()
                ),
                e,
            )
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        bytes_read = bytes_read.saturating_add(n as u64);
    }

    let actual_sha256 = hex::encode(hasher.finalize());
    if !actual_sha256.eq_ignore_ascii_case(expected_norm) {
        return Err(MyEnvError::new(
            ErrorCode::ErrChecksumMismatch,
            format!(
                "SHA-256 checksum mismatch for '{}': expected '{}', actual '{}'",
                path.display(),
                expected_norm,
                actual_sha256
            ),
        )
        .with_hint("Re-download the archive or verify the SHA-256 checksum before extracting.")
        .with_detail("expectedSha256", Value::String(expected_norm.to_string()))
        .with_detail("actualSha256", Value::String(actual_sha256))
        .with_detail("bytesRead", Value::from(bytes_read)));
    }

    Ok(ChecksumReport {
        verified: true,
        actual_sha256,
        bytes_read,
    })
}

struct StagingCleanupGuard {
    path: PathBuf,
    armed: bool,
}

impl StagingCleanupGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for StagingCleanupGuard {
    fn drop(&mut self) {
        if self.armed && self.path.exists() {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// Extracts a `.zip` archive into `target_dir` using default [`ZipExtractionLimits`],
/// single-handle zero-TOCTOU SHA-256 verification, strict zip-slip/symlink/reserved-name
/// rejection, sibling staging extraction, and atomic directory swap with rollback on failure.
///
/// Supports both downloaded archives and offline `.zip` fallback imports.
pub fn extract_zip_atomic_swap(
    zip_path: &Path,
    expected_sha256: &str,
    target_dir: &Path,
) -> MyEnvResult<ChecksumReport> {
    extract_zip_atomic_swap_with_limits(
        zip_path,
        expected_sha256,
        target_dir,
        ZipExtractionLimits::default(),
    )
}

/// Extracts a `.zip` archive into `target_dir` with explicit [`ZipExtractionLimits`],
/// opening `zip_path` once (with `FILE_SHARE_READ` on Windows), verifying SHA-256 on that exact
/// handle, rewinding it, and streaming entries into a sibling staging directory before atomic swap.
pub fn extract_zip_atomic_swap_with_limits(
    zip_path: &Path,
    expected_sha256: &str,
    target_dir: &Path,
    limits: ZipExtractionLimits,
) -> MyEnvResult<ChecksumReport> {
    // 1. Validate 64-hex SHA-256 BEFORE touching disk.
    let expected_norm = validate_sha256_hex(expected_sha256)?;

    // 2. Single-handle open + SHA-256 verification (zero verify-then-reopen TOCTOU).
    let mut zip_file = open_file_shared_read(zip_path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed opening zip archive '{}'", zip_path.display()),
            e,
        )
    })?;
    let report = verify_open_file_sha256(&mut zip_file, zip_path, &expected_norm)?;

    zip_file.seek(SeekFrom::Start(0)).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed rewinding verified zip archive '{}'",
                zip_path.display()
            ),
            e,
        )
    })?;
    let mut archive = zip::ZipArchive::new(zip_file).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrDownloadFailed,
            format!("Failed parsing zip archive '{}': {e}", zip_path.display()),
        )
    })?;

    if archive.len() > limits.max_entries {
        return Err(MyEnvError::new(
            ErrorCode::ErrDownloadFailed,
            format!(
                "Zip archive '{}' contains {} entries, exceeding safety limit of {}",
                zip_path.display(),
                archive.len(),
                limits.max_entries
            ),
        )
        .with_hint("Use only verified official MyEnv archives within safe extraction limits.")
        .with_detail("entryCount", Value::from(archive.len()))
        .with_detail("maxEntries", Value::from(limits.max_entries)));
    }

    let parent = target_dir.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Target extraction directory '{}' has no parent directory",
                target_dir.display()
            ),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed creating parent directory '{}'", parent.display()),
            e,
        )
    })?;

    // 3. Sibling staging directory cleaned up automatically on any error.
    let staging_dir = parent.join(format!(".staging-{}", new_uuid_v4()));
    fs::create_dir_all(&staging_dir).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed creating staging directory '{}'",
                staging_dir.display()
            ),
            e,
        )
    })?;
    let mut staging_guard = StagingCleanupGuard::new(staging_dir.clone());

    let mut total_extracted_bytes: u64 = 0;

    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrDownloadFailed,
                format!("Failed reading zip entry #{idx}: {e}"),
            )
        })?;

        let raw_name = entry.name().to_string();
        let rel_path = validate_zip_entry_path(
            &raw_name,
            entry.enclosed_name(),
            entry.is_symlink(),
            entry.unix_mode(),
        )?;
        if rel_path.as_os_str().is_empty() {
            continue;
        }

        let out_path = staging_dir.join(&rel_path);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| {
                MyEnvError::from_io(
                    format!(
                        "Failed creating extracted directory '{}'",
                        out_path.display()
                    ),
                    e,
                )
            })?;
        } else {
            if let Some(entry_parent) = out_path.parent() {
                fs::create_dir_all(entry_parent).map_err(|e| {
                    MyEnvError::from_io(
                        format!(
                            "Failed creating extracted file parent '{}'",
                            entry_parent.display()
                        ),
                        e,
                    )
                })?;
            }
            let mut out_file = File::create(&out_path).map_err(|e| {
                MyEnvError::from_io(
                    format!("Failed creating extracted file '{}'", out_path.display()),
                    e,
                )
            })?;

            let remaining_total = limits.max_total_bytes.saturating_sub(total_extracted_bytes);
            let allowed_for_entry = limits.max_entry_bytes.min(remaining_total);
            let read_cap = allowed_for_entry.saturating_add(1);
            let mut limited_reader = (&mut entry).take(read_cap);

            let copied = io::copy(&mut limited_reader, &mut out_file).map_err(|e| {
                MyEnvError::from_io(
                    format!("Failed extracting '{}' from zip archive", raw_name),
                    e,
                )
            })?;

            if copied > limits.max_entry_bytes {
                drop(out_file);
                return Err(MyEnvError::new(
                    ErrorCode::ErrDownloadFailed,
                    format!(
                        "Zip entry '{}' exceeded per-entry decompressed size limit ({} bytes)",
                        raw_name, limits.max_entry_bytes
                    ),
                )
                .with_hint(
                    "Use only verified official MyEnv archives within safe extraction limits.",
                )
                .with_detail("entry", Value::String(raw_name))
                .with_detail("maxEntryBytes", Value::from(limits.max_entry_bytes)));
            }

            if copied > remaining_total {
                drop(out_file);
                return Err(MyEnvError::new(
                    ErrorCode::ErrDownloadFailed,
                    format!(
                        "Zip archive exceeded total decompressed size limit ({} bytes) while extracting '{}'",
                        limits.max_total_bytes, raw_name
                    ),
                )
                .with_hint("Use only verified official MyEnv archives within safe extraction limits.")
                .with_detail("entry", Value::String(raw_name))
                .with_detail("maxTotalBytes", Value::from(limits.max_total_bytes)));
            }

            total_extracted_bytes = total_extracted_bytes.saturating_add(copied);

            out_file.sync_all().map_err(|e| {
                MyEnvError::from_io(
                    format!("Failed syncing extracted file '{}'", out_path.display()),
                    e,
                )
            })?;
        }
    }

    drop(archive);

    // 4. Safe atomic swap: target_dir -> backup_dir, staging_dir -> target_dir (rollback on error).
    let backup_dir = parent.join(format!(".backup-{}", new_uuid_v4()));
    let had_existing = target_dir.exists();
    if had_existing {
        fs::rename(target_dir, &backup_dir).map_err(|e| {
            MyEnvError::from_io(
                format!(
                    "Failed moving existing target '{}' to backup '{}'",
                    target_dir.display(),
                    backup_dir.display()
                ),
                e,
            )
        })?;
    }

    if let Err(swap_err) = fs::rename(&staging_dir, target_dir) {
        if had_existing && backup_dir.exists() {
            let _ = fs::rename(&backup_dir, target_dir);
        }
        return Err(MyEnvError::from_io(
            format!(
                "Failed atomically swapping staging '{}' into '{}'",
                staging_dir.display(),
                target_dir.display()
            ),
            swap_err,
        ));
    }

    staging_guard.disarm();
    if had_existing && backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }

    Ok(report)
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

fn validate_windows_safe_component(raw_name: &str, segment: &str) -> MyEnvResult<()> {
    if segment == "." || segment == ".." {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Zip-slip path traversal detected in archive entry '{raw_name}'"),
        )
        .with_hint("Use only verified official archives without parent-directory traversal.")
        .with_detail("entry", Value::String(raw_name.to_string())));
    }

    if segment.ends_with('.') || segment.ends_with(' ') {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Archive entry '{raw_name}' contains a Windows-unsafe trailing dot or space in component '{segment}'"
            ),
        )
        .with_detail("entry", Value::String(raw_name.to_string())));
    }

    if is_windows_reserved_device_name(segment) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Archive entry '{raw_name}' contains forbidden Windows reserved device name '{segment}'"
            ),
        )
        .with_detail("entry", Value::String(raw_name.to_string())));
    }

    Ok(())
}

fn validate_zip_entry_path(
    raw_name: &str,
    enclosed: Option<PathBuf>,
    is_symlink_flag: bool,
    unix_mode: Option<u32>,
) -> MyEnvResult<PathBuf> {
    let is_unix_symlink = unix_mode
        .map(|mode| (mode & 0o170000) == 0o120000)
        .unwrap_or(false);
    if is_symlink_flag || is_unix_symlink {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Symlink entry '{raw_name}' is forbidden inside MyEnv archives"),
        )
        .with_detail("entry", Value::String(raw_name.to_string())));
    }

    if raw_name.contains('\0')
        || raw_name.starts_with('/')
        || raw_name.starts_with('\\')
        || raw_name.contains(':')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Zip-slip path traversal detected in archive entry '{raw_name}'"),
        )
        .with_hint("Use only verified official archives without parent-directory traversal.")
        .with_detail("entry", Value::String(raw_name.to_string())));
    }

    for seg in raw_name.split(['/', '\\']) {
        if seg.is_empty() {
            continue;
        }
        validate_windows_safe_component(raw_name, seg)?;
    }

    let safe_rel = enclosed.ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Archive entry '{raw_name}' resolves outside target extraction root"),
        )
        .with_detail("entry", Value::String(raw_name.to_string()))
    })?;

    for comp in safe_rel.components() {
        match comp {
            Component::Normal(os_seg) => {
                let seg = os_seg.to_string_lossy();
                validate_windows_safe_component(raw_name, &seg)?;
            }
            _ => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!("Unsafe path component in archive entry '{raw_name}'"),
                )
                .with_detail("entry", Value::String(raw_name.to_string())));
            }
        }
    }

    Ok(safe_rel)
}

fn is_allowed_http_loopback(url: &Url) -> bool {
    matches!(
        url.host_str(),
        Some(host)
            if host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1" || host == "[::1]"
    )
}

fn check_redirect_allowed(previous: &[Url], target: &Url) -> Result<(), &'static str> {
    if previous.len() >= MAX_DOWNLOAD_REDIRECTS {
        return Err("too many HTTP redirects");
    }

    let came_from_https = previous
        .iter()
        .any(|prev| prev.scheme().eq_ignore_ascii_case("https"));

    if came_from_https && !target.scheme().eq_ignore_ascii_case("https") {
        return Err("HTTPS to HTTP redirect downgrade is forbidden");
    }

    match target.scheme() {
        "https" => Ok(()),
        "http" if is_allowed_http_loopback(target) => Ok(()),
        "http" => Err("redirect to non-loopback plain HTTP URL is forbidden"),
        _ => Err("redirect to unsupported URL scheme is forbidden"),
    }
}

fn validate_download_url(raw_url: &str) -> MyEnvResult<Url> {
    let display_url = sanitize_url_for_display(raw_url);
    let parsed = Url::parse(raw_url.trim()).map_err(|_| {
        MyEnvError::new(
            ErrorCode::ErrDownloadFailed,
            format!("Invalid download URL '{display_url}'"),
        )
    })?;

    match parsed.scheme() {
        "https" => {
            if parsed.host_str().is_none() {
                return Err(MyEnvError::new(
                    ErrorCode::ErrDownloadFailed,
                    format!("Download URL '{display_url}' is missing a host"),
                ));
            }
            Ok(parsed)
        }
        "http" => {
            if is_allowed_http_loopback(&parsed) {
                Ok(parsed)
            } else {
                Err(MyEnvError::new(
                    ErrorCode::ErrDownloadFailed,
                    format!(
                        "Plain HTTP download URL '{display_url}' is forbidden for non-loopback hosts; HTTPS is required"
                    ),
                )
                .with_hint(
                    "Use an https:// URL for remote downloads (plain http:// is allowed only for 127.0.0.1, [::1], or localhost).",
                ))
            }
        }
        scheme => Err(MyEnvError::new(
            ErrorCode::ErrDownloadFailed,
            format!(
                "Unsupported download URL scheme '{scheme}' in '{display_url}'; expected https://"
            ),
        )),
    }
}

/// Async resumable downloader enforcing mandatory SHA-256 checksum verification,
/// HTTPS-only remote transport, HTTP/SOCKS5 proxy support (`rustls` + `ring`, zero OpenSSL),
/// pause/cancel control, and atomic zip swap extraction.
#[derive(Debug, Default, Clone)]
pub struct DownloadManager;

impl DownloadManager {
    pub fn new() -> Self {
        Self
    }

    /// Constructs a `reqwest::Client` (ring-backed `rustls`) optionally configured with an
    /// `http://`, `https://`, `socks5://`, or `socks5h://` proxy and basic credentials,
    /// enforcing a redirect policy that forbids HTTPS -> HTTP downgrades.
    pub fn build_client(proxy: Option<&DownloadProxyConfig>) -> MyEnvResult<Client> {
        let redirect_policy = Policy::custom(|attempt| {
            match check_redirect_allowed(attempt.previous(), attempt.url()) {
                Ok(()) => attempt.follow(),
                Err(reason) => attempt.error(reason),
            }
        });

        let mut builder = Client::builder()
            .user_agent(concat!("MyEnv/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(30))
            .redirect(redirect_policy);

        if let Some(cfg) = proxy {
            let trimmed_url = cfg.url.trim();
            let safe_proxy_url = sanitize_url_for_display(trimmed_url);
            let valid_scheme = trimmed_url.starts_with("http://")
                || trimmed_url.starts_with("https://")
                || trimmed_url.starts_with("socks5://")
                || trimmed_url.starts_with("socks5h://");
            if !valid_scheme {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Unsupported proxy URL scheme '{}'; expected http://, https://, socks5://, or socks5h://",
                        safe_proxy_url
                    ),
                )
                .with_detail("proxyUrl", Value::String(safe_proxy_url)));
            }

            let mut req_proxy = Proxy::all(trimmed_url).map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Invalid proxy URL '{safe_proxy_url}': {}",
                        format_reqwest_error(e)
                    ),
                )
                .with_detail("proxyUrl", Value::String(safe_proxy_url.clone()))
            })?;

            if let Some(username) = cfg.username.as_deref().filter(|u| !u.is_empty()) {
                req_proxy = req_proxy.basic_auth(username, cfg.password.as_deref().unwrap_or(""));
            }

            builder = builder.proxy(req_proxy);
        }

        builder.build().map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrDownloadFailed,
                format!(
                    "Failed building HTTP download client: {}",
                    format_reqwest_error(e)
                ),
            )
        })
    }

    /// Downloads `url` into `<dest_path>.part` with HTTP `Range` resume, pause/cancel support,
    /// mandatory SHA-256 verification before atomic rename to `dest_path`, and automatic `.part`
    /// cleanup on cancellation or checksum mismatch.
    pub async fn download_verified<F>(
        &self,
        url: &str,
        dest_path: &Path,
        expected_sha256: &str,
        proxy: Option<&DownloadProxyConfig>,
        control: &DownloadControl,
        mut on_progress: F,
    ) -> MyEnvResult<ChecksumReport>
    where
        F: FnMut(DownloadProgress),
    {
        if control.is_cancelled() {
            on_progress(make_progress(0, None, DownloadState::Cancelled));
            return Err(MyEnvError::new(
                ErrorCode::ErrDownloadFailed,
                "Download cancelled before start",
            ));
        }

        let validated_url = validate_download_url(url)?;
        let expected_norm = validate_sha256_hex(expected_sha256)?;
        let display_url = sanitize_url_for_display(validated_url.as_str());

        if let Some(parent) = dest_path.parent() {
            tokio::fs::create_dir_all(parent).await.map_err(|e| {
                MyEnvError::from_io(
                    format!("Failed creating download directory '{}'", parent.display()),
                    e,
                )
            })?;
        }

        let part_path = make_part_path(dest_path);
        on_progress(make_progress(0, None, DownloadState::Queued));

        let client = Self::build_client(proxy)?;
        let mut existing_len = match tokio::fs::metadata(&part_path).await {
            Ok(meta) => meta.len(),
            Err(_) => 0,
        };

        let mut response =
            send_download_request(&client, validated_url.as_str(), &display_url, existing_len)
                .await?;
        if existing_len > 0 && response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
            let _ = tokio::fs::remove_file(&part_path).await;
            existing_len = 0;
            response =
                send_download_request(&client, validated_url.as_str(), &display_url, 0).await?;
        }

        let status = response.status();
        let (mut part_file, mut bytes_downloaded, total_bytes) = if status
            == StatusCode::PARTIAL_CONTENT
        {
            let raw_cr = response
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| {
                        on_progress(make_progress(0, None, DownloadState::Failed));
                        MyEnvError::new(
                            ErrorCode::ErrDownloadFailed,
                            format!(
                                "HTTP 206 Partial Content response for '{display_url}' is missing a valid Content-Range header"
                            ),
                        )
                    })?;
            let parsed_cr = parse_strict_content_range(raw_cr).ok_or_else(|| {
                    on_progress(make_progress(0, None, DownloadState::Failed));
                    MyEnvError::new(
                        ErrorCode::ErrDownloadFailed,
                        format!(
                            "HTTP 206 Partial Content response for '{display_url}' returned malformed Content-Range header '{raw_cr}'"
                        ),
                    )
                })?;
            if parsed_cr.start != existing_len {
                on_progress(make_progress(0, None, DownloadState::Failed));
                return Err(MyEnvError::new(
                        ErrorCode::ErrDownloadFailed,
                        format!(
                            "HTTP 206 Content-Range start mismatch for '{display_url}': expected byte offset {existing_len}, server returned {}",
                            parsed_cr.start
                        ),
                    )
                    .with_detail("expectedStart", Value::from(existing_len))
                    .with_detail("actualStart", Value::from(parsed_cr.start)));
            }

            let total = parsed_cr.total.or_else(|| {
                response
                    .content_length()
                    .map(|rem| existing_len.saturating_add(rem))
            });
            let file = if existing_len > 0 {
                tokio::fs::OpenOptions::new()
                    .write(true)
                    .append(true)
                    .open(&part_path)
                    .await
                    .map_err(|e| {
                        MyEnvError::from_io(
                            format!(
                                "Failed opening partial file '{}' for resume",
                                part_path.display()
                            ),
                            e,
                        )
                    })?
            } else {
                tokio::fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .truncate(true)
                    .open(&part_path)
                    .await
                    .map_err(|e| {
                        MyEnvError::from_io(
                            format!(
                                "Failed creating partial download file '{}'",
                                part_path.display()
                            ),
                            e,
                        )
                    })?
            };
            (file, existing_len, total)
        } else if status.is_success() {
            let total = response.content_length();
            let file = tokio::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&part_path)
                .await
                .map_err(|e| {
                    MyEnvError::from_io(
                        format!(
                            "Failed creating partial download file '{}'",
                            part_path.display()
                        ),
                        e,
                    )
                })?;
            (file, 0u64, total)
        } else {
            on_progress(make_progress(0, None, DownloadState::Failed));
            return Err(MyEnvError::new(
                ErrorCode::ErrDownloadFailed,
                format!("HTTP download failed for '{display_url}' with status {status}"),
            )
            .with_detail("httpStatus", Value::from(status.as_u16())));
        };

        on_progress(make_progress(
            bytes_downloaded,
            total_bytes,
            DownloadState::Downloading,
        ));

        let mut stream = response.bytes_stream();
        let mut paused_notified = false;

        loop {
            if control.is_cancelled() {
                drop(part_file);
                let _ = tokio::fs::remove_file(&part_path).await;
                on_progress(make_progress(
                    bytes_downloaded,
                    total_bytes,
                    DownloadState::Cancelled,
                ));
                return Err(MyEnvError::new(
                    ErrorCode::ErrDownloadFailed,
                    "Download cancelled by user",
                ));
            }

            if control.is_paused() {
                if !paused_notified {
                    paused_notified = true;
                    on_progress(make_progress(
                        bytes_downloaded,
                        total_bytes,
                        DownloadState::Paused,
                    ));
                }
                tokio::time::sleep(CONTROL_POLL_INTERVAL).await;
                continue;
            }
            paused_notified = false;

            let next_item = tokio::select! {
                biased;
                _ = wait_for_cancel_or_pause(control) => {
                    continue;
                }
                item = stream.next() => item,
            };

            let Some(chunk_res) = next_item else {
                break;
            };

            let chunk = match chunk_res {
                Ok(bytes) => bytes,
                Err(err) => {
                    drop(part_file);
                    on_progress(make_progress(
                        bytes_downloaded,
                        total_bytes,
                        DownloadState::Failed,
                    ));
                    return Err(MyEnvError::new(
                        ErrorCode::ErrDownloadFailed,
                        format!(
                            "Stream error while downloading '{display_url}': {}",
                            format_reqwest_error(err)
                        ),
                    ));
                }
            };

            if let Err(io_err) = part_file.write_all(&chunk).await {
                drop(part_file);
                let _ = tokio::fs::remove_file(&part_path).await;
                on_progress(make_progress(
                    bytes_downloaded,
                    total_bytes,
                    DownloadState::Failed,
                ));
                return Err(MyEnvError::from_io(
                    format!("Failed writing chunk to '{}'", part_path.display()),
                    io_err,
                ));
            }

            bytes_downloaded = bytes_downloaded.saturating_add(chunk.len() as u64);
            on_progress(make_progress(
                bytes_downloaded,
                total_bytes,
                DownloadState::Downloading,
            ));
        }

        part_file.flush().await.map_err(|e| {
            MyEnvError::from_io(
                format!("Failed flushing partial file '{}'", part_path.display()),
                e,
            )
        })?;
        part_file.sync_all().await.map_err(|e| {
            MyEnvError::from_io(
                format!("Failed syncing partial file '{}'", part_path.display()),
                e,
            )
        })?;
        // Close handle explicitly before verifying & renaming on Windows.
        drop(part_file);

        if control.is_cancelled() {
            let _ = tokio::fs::remove_file(&part_path).await;
            on_progress(make_progress(
                bytes_downloaded,
                total_bytes,
                DownloadState::Cancelled,
            ));
            return Err(MyEnvError::new(
                ErrorCode::ErrDownloadFailed,
                "Download cancelled by user",
            ));
        }

        on_progress(make_progress(
            bytes_downloaded,
            total_bytes.or(Some(bytes_downloaded)),
            DownloadState::Verifying,
        ));

        let verify_part_path = part_path.clone();
        let verify_result = tokio::task::spawn_blocking(move || {
            verify_file_sha256(&verify_part_path, &expected_norm)
        })
        .await
        .map_err(|e| {
            MyEnvError::internal(format!("SHA-256 verification task join failure: {e}"))
        })?;

        let report = match verify_result {
            Ok(report) => report,
            Err(err) => {
                // Delete unverified/tampered `.part` file immediately.
                let _ = tokio::fs::remove_file(&part_path).await;
                on_progress(make_progress(
                    bytes_downloaded,
                    total_bytes,
                    DownloadState::Failed,
                ));
                return Err(err);
            }
        };

        if let Err(rename_err) = tokio::fs::rename(&part_path, dest_path).await {
            let _ = tokio::fs::remove_file(&part_path).await;
            on_progress(make_progress(
                bytes_downloaded,
                total_bytes,
                DownloadState::Failed,
            ));
            return Err(MyEnvError::from_io(
                format!(
                    "Failed atomically promoting '{}' to '{}'",
                    part_path.display(),
                    dest_path.display()
                ),
                rename_err,
            ));
        }

        on_progress(make_progress(
            report.bytes_read,
            Some(report.bytes_read),
            DownloadState::Completed,
        ));

        Ok(report)
    }

    /// Convenience method delegating to [`extract_zip_atomic_swap`].
    pub fn extract_zip_atomic_swap(
        &self,
        zip_path: &Path,
        expected_sha256: &str,
        target_dir: &Path,
    ) -> MyEnvResult<ChecksumReport> {
        extract_zip_atomic_swap(zip_path, expected_sha256, target_dir)
    }

    /// Convenience method delegating to [`extract_zip_atomic_swap_with_limits`].
    pub fn extract_zip_atomic_swap_with_limits(
        &self,
        zip_path: &Path,
        expected_sha256: &str,
        target_dir: &Path,
        limits: ZipExtractionLimits,
    ) -> MyEnvResult<ChecksumReport> {
        extract_zip_atomic_swap_with_limits(zip_path, expected_sha256, target_dir, limits)
    }
}

async fn send_download_request(
    client: &Client,
    url: &str,
    display_url: &str,
    resume_from: u64,
) -> MyEnvResult<reqwest::Response> {
    let mut req = client.get(url);
    if resume_from > 0 {
        req = req.header(RANGE, format!("bytes={resume_from}-"));
    }
    req.send().await.map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrDownloadFailed,
            format!(
                "HTTP request failed for '{display_url}': {}",
                format_reqwest_error(e)
            ),
        )
    })
}

async fn wait_for_cancel_or_pause(control: &DownloadControl) {
    loop {
        if control.is_cancelled() || control.is_paused() {
            return;
        }
        tokio::time::sleep(CONTROL_POLL_INTERVAL).await;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ParsedContentRange {
    start: u64,
    end: u64,
    total: Option<u64>,
}

fn parse_strict_content_range(header_value: &str) -> Option<ParsedContentRange> {
    let trimmed = header_value.trim();
    let (unit, rest) = trimmed.split_once(' ')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }

    let (range_part, total_part) = rest.trim().split_once('/')?;
    let (start_str, end_str) = range_part.trim().split_once('-')?;

    if start_str.is_empty()
        || end_str.is_empty()
        || !start_str.bytes().all(|b| b.is_ascii_digit())
        || !end_str.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }

    let start = start_str.parse::<u64>().ok()?;
    let end = end_str.parse::<u64>().ok()?;
    if end < start {
        return None;
    }

    let total_trimmed = total_part.trim();
    let total = if total_trimmed == "*" {
        None
    } else {
        if total_trimmed.is_empty() || !total_trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let parsed_total = total_trimmed.parse::<u64>().ok()?;
        if end >= parsed_total {
            return None;
        }
        Some(parsed_total)
    };

    Some(ParsedContentRange { start, end, total })
}

fn make_part_path(dest_path: &Path) -> PathBuf {
    let mut os = dest_path.as_os_str().to_os_string();
    os.push(".part");
    PathBuf::from(os)
}

fn make_progress(
    bytes_downloaded: u64,
    total_bytes: Option<u64>,
    state: DownloadState,
) -> DownloadProgress {
    let percent = total_bytes.map(|total| {
        if total == 0 {
            100.0
        } else {
            ((bytes_downloaded as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
        }
    });
    DownloadProgress {
        bytes_downloaded,
        total_bytes,
        percent,
        state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn temp_test_dir(prefix: &str) -> TempDirGuard {
        let dir = std::env::temp_dir().join(format!("{prefix}-{}", new_uuid_v4()));
        fs::create_dir_all(&dir).unwrap();
        TempDirGuard(dir)
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(bytes);
        hex::encode(h.finalize())
    }

    fn build_zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let cursor = std::io::Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, content) in entries {
            writer.start_file(*name, opts).unwrap();
            writer.write_all(content).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    /// Spawns an isolated loopback HTTP/1.1 server on `127.0.0.1:0` (zero internet access).
    async fn spawn_loopback_file_server(
        payload: Vec<u8>,
        chunk_delay: Option<Duration>,
        chunk_size: usize,
    ) -> (String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let url = format!("http://{addr}/artifact.zip");

        let handle = tokio::spawn(async move {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            let mut req_buf = vec![0u8; 4096];
            let Ok(n) = socket.read(&mut req_buf).await else {
                return;
            };
            let req_text = String::from_utf8_lossy(&req_buf[..n]);

            // Parse optional `Range: bytes=<start>-` header for resume support.
            let range_start = req_text.lines().find_map(|line| {
                let lower = line.to_ascii_lowercase();
                let rest = lower.strip_prefix("range:")?.trim();
                let bytes_part = rest.strip_prefix("bytes=")?;
                let start_str = bytes_part.split('-').next()?;
                start_str.parse::<usize>().ok()
            });

            let (status_line, slice, extra_headers) = match range_start {
                Some(start) if start < payload.len() => {
                    let end = payload.len() - 1;
                    let cr = format!("Content-Range: bytes {start}-{end}/{}\r\n", payload.len());
                    ("HTTP/1.1 206 Partial Content", &payload[start..], cr)
                }
                _ => ("HTTP/1.1 200 OK", &payload[..], String::new()),
            };

            let header = format!(
                "{status_line}\r\nContent-Length: {}\r\n{extra_headers}Connection: close\r\n\r\n",
                slice.len()
            );
            if socket.write_all(header.as_bytes()).await.is_err() {
                return;
            }

            let step = chunk_size.max(1);
            for piece in slice.chunks(step) {
                if socket.write_all(piece).await.is_err() {
                    return;
                }
                let _ = socket.flush().await;
                if let Some(delay) = chunk_delay {
                    tokio::time::sleep(delay).await;
                }
            }
        });

        (url, handle)
    }

    #[tokio::test]
    async fn end_to_end_loopback_download_sha256_verify_and_atomic_zip_swap() {
        let root = temp_test_dir("myenv-dl-e2e");
        let zip_bytes = build_zip_bytes(&[
            ("bin/service.txt", b"myenv-binary-v1"),
            ("conf/default.ini", b"port=8080\n"),
        ]);
        let expected_hash = sha256_hex(&zip_bytes);

        let (url, server) = spawn_loopback_file_server(zip_bytes.clone(), None, 1024).await;
        let dest_zip = root.0.join("downloads").join("service.zip");
        let target_dir = root.0.join("installed").join("service");

        // Pre-populate target_dir to verify atomic swap replaces old version cleanly
        fs::create_dir_all(&target_dir).unwrap();
        fs::write(target_dir.join("stale.txt"), b"old-version").unwrap();

        let downloader = DownloadManager::new();
        let control = DownloadControl::new();
        let mut states = Vec::new();

        let dl_report = downloader
            .download_verified(&url, &dest_zip, &expected_hash, None, &control, |p| {
                states.push(p.state);
            })
            .await
            .expect("loopback verified download must succeed");
        server.await.unwrap();

        assert!(dl_report.verified);
        assert_eq!(dl_report.actual_sha256, expected_hash);
        assert_eq!(dl_report.bytes_read, zip_bytes.len() as u64);
        assert!(dest_zip.is_file());
        assert!(!make_part_path(&dest_zip).exists());
        assert!(states.contains(&DownloadState::Downloading));
        assert!(states.contains(&DownloadState::Verifying));
        assert_eq!(states.last().copied(), Some(DownloadState::Completed));

        // Extract via atomic swap
        let extract_report = downloader
            .extract_zip_atomic_swap(&dest_zip, &expected_hash, &target_dir)
            .expect("atomic zip swap must succeed");
        assert!(extract_report.verified);
        assert_eq!(
            fs::read_to_string(target_dir.join("bin").join("service.txt")).unwrap(),
            "myenv-binary-v1"
        );
        assert_eq!(
            fs::read_to_string(target_dir.join("conf").join("default.ini")).unwrap(),
            "port=8080\n"
        );
        assert!(
            !target_dir.join("stale.txt").exists(),
            "Stale files must be replaced cleanly by atomic swap"
        );

        // Verify resume via 206 Partial Content works when a partial .part file exists
        let dest_resume = root.0.join("downloads").join("resumed.zip");
        let part_resume = make_part_path(&dest_resume);
        fs::write(&part_resume, &zip_bytes[..zip_bytes.len() / 2]).unwrap();
        let (resume_url, resume_server) =
            spawn_loopback_file_server(zip_bytes.clone(), None, 512).await;
        let resumed_report = downloader
            .download_verified(
                &resume_url,
                &dest_resume,
                &expected_hash,
                None,
                &control,
                |_| {},
            )
            .await
            .expect("resumed 206 download must verify cleanly");
        resume_server.await.unwrap();
        assert_eq!(resumed_report.actual_sha256, expected_hash);
    }

    #[tokio::test]
    async fn tampered_sha256_aborts_without_extracting_and_preserves_target_dir() {
        let root = temp_test_dir("myenv-dl-tampered");
        let zip_bytes = build_zip_bytes(&[("payload.txt", b"authentic-content")]);
        let tampered_hash = "0".repeat(64);

        let (url, server) = spawn_loopback_file_server(zip_bytes.clone(), None, 1024).await;
        let dest_zip = root.0.join("tampered.zip");
        let target_dir = root.0.join("service-dir");
        fs::create_dir_all(&target_dir).unwrap();
        fs::write(target_dir.join("keep.txt"), b"intact-existing-data").unwrap();

        let downloader = DownloadManager::new();
        let control = DownloadControl::new();

        // 1. Download with wrong SHA-256 fails and deletes .part file
        let err = downloader
            .download_verified(&url, &dest_zip, &tampered_hash, None, &control, |_| {})
            .await
            .unwrap_err();
        server.await.unwrap();
        assert_eq!(err.code, ErrorCode::ErrChecksumMismatch);
        assert!(!dest_zip.exists());
        assert!(!make_part_path(&dest_zip).exists());

        // 2. Direct extract_zip_atomic_swap with wrong SHA-256 leaves target_dir 100% intact
        let local_zip = root.0.join("local.zip");
        fs::write(&local_zip, &zip_bytes).unwrap();
        let extract_err = downloader
            .extract_zip_atomic_swap(&local_zip, &tampered_hash, &target_dir)
            .unwrap_err();
        assert_eq!(extract_err.code, ErrorCode::ErrChecksumMismatch);
        assert_eq!(
            fs::read_to_string(target_dir.join("keep.txt")).unwrap(),
            "intact-existing-data"
        );
        assert!(!target_dir.join("payload.txt").exists());
    }

    #[tokio::test]
    async fn cancel_mid_stream_aborts_cleanly_and_removes_part_file() {
        let root = temp_test_dir("myenv-dl-cancel");
        let payload = vec![b'A'; 64 * 1024];
        let expected_hash = sha256_hex(&payload);

        // Stream slowly in 4 KiB pieces so cancellation definitely triggers mid-stream.
        let (url, server) =
            spawn_loopback_file_server(payload, Some(Duration::from_millis(30)), 4096).await;
        let dest_path = root.0.join("cancelled.zip");
        let part_path = make_part_path(&dest_path);

        let downloader = DownloadManager::new();
        let control = DownloadControl::new();
        let cancel_handle = control.clone();
        let mut saw_cancelled = false;

        let err = downloader
            .download_verified(&url, &dest_path, &expected_hash, None, &control, |p| {
                if p.state == DownloadState::Downloading && p.bytes_downloaded > 0 {
                    cancel_handle.cancel();
                }
                if p.state == DownloadState::Cancelled {
                    saw_cancelled = true;
                }
            })
            .await
            .unwrap_err();
        let _ = server.await;

        assert_eq!(err.code, ErrorCode::ErrDownloadFailed);
        assert!(
            saw_cancelled,
            "Expected DownloadState::Cancelled progress event"
        );
        assert!(!part_path.exists(), ".part file must be removed on cancel");
        assert!(!dest_path.exists(), "Final file must not exist on cancel");
    }

    #[tokio::test]
    async fn pause_and_resume_mid_stream_completes_verified_download() {
        let root = temp_test_dir("myenv-dl-pause");
        let payload = vec![b'P'; 32 * 1024];
        let expected_hash = sha256_hex(&payload);

        let (url, server) =
            spawn_loopback_file_server(payload.clone(), Some(Duration::from_millis(15)), 4096)
                .await;
        let dest_path = root.0.join("paused.bin");

        let downloader = DownloadManager::new();
        let control = DownloadControl::new();
        let pause_handle = control.clone();
        let mut triggered_pause = false;
        let mut saw_paused = false;

        let report = downloader
            .download_verified(&url, &dest_path, &expected_hash, None, &control, |p| {
                if !triggered_pause
                    && p.state == DownloadState::Downloading
                    && p.bytes_downloaded > 0
                {
                    triggered_pause = true;
                    pause_handle.pause();
                    let resume_handle = pause_handle.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_millis(60)).await;
                        resume_handle.resume();
                    });
                }
                if p.state == DownloadState::Paused {
                    saw_paused = true;
                }
            })
            .await
            .expect("paused and resumed download must complete and verify");
        server.await.unwrap();

        assert!(saw_paused, "Expected DownloadState::Paused progress event");
        assert!(report.verified);
        assert_eq!(report.actual_sha256, expected_hash);
        assert_eq!(report.bytes_read, payload.len() as u64);
    }

    #[test]
    fn offline_zip_fallback_succeeds_and_rejects_zip_slip_traversal() {
        let root = temp_test_dir("myenv-dl-offline");
        let target_dir = root.0.join("service-root");
        fs::create_dir_all(&target_dir).unwrap();
        fs::write(target_dir.join("sentinel.txt"), b"original-sentinel").unwrap();

        // 1. Valid offline zip succeeds
        let good_zip_bytes = build_zip_bytes(&[("php/php.ini", b"memory_limit=512M\n")]);
        let good_hash = sha256_hex(&good_zip_bytes);
        let good_zip_path = root.0.join("offline-good.zip");
        fs::write(&good_zip_path, &good_zip_bytes).unwrap();

        let report = extract_zip_atomic_swap(&good_zip_path, &good_hash, &target_dir)
            .expect("valid offline zip fallback must succeed");
        assert!(report.verified);
        assert_eq!(
            fs::read_to_string(target_dir.join("php").join("php.ini")).unwrap(),
            "memory_limit=512M\n"
        );

        // 2. Crafted zip-slip (`../escape.txt`) archive with valid SHA-256 MUST be blocked
        let evil_zip_bytes =
            build_zip_bytes(&[("ok.txt", b"benign"), ("../escape.txt", b"escaped-payload")]);
        let evil_hash = sha256_hex(&evil_zip_bytes);
        let evil_zip_path = root.0.join("offline-zipslip.zip");
        fs::write(&evil_zip_path, &evil_zip_bytes).unwrap();

        let err = extract_zip_atomic_swap(&evil_zip_path, &evil_hash, &target_dir).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrPathOutsideAllowlist);
        assert!(
            !root.0.join("escape.txt").exists(),
            "Zip-slip target file must NEVER be written outside target_dir"
        );
        // Previously installed target_dir remains 100% intact
        assert_eq!(
            fs::read_to_string(target_dir.join("php").join("php.ini")).unwrap(),
            "memory_limit=512M\n"
        );
        // No leftover `.staging-*` directories remain
        let leftover_staging = fs::read_dir(&root.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().starts_with(".staging-"));
        assert!(
            !leftover_staging,
            "Staging directory must be cleaned up on zip-slip error"
        );
    }

    #[test]
    fn proxy_builder_supports_http_https_and_socks5h_and_rejects_bad_scheme() {
        assert!(DownloadManager::build_client(None).is_ok());

        for url in [
            "http://127.0.0.1:8080",
            "https://proxy.internal:8443",
            "socks5://127.0.0.1:1080",
            "socks5h://127.0.0.1:1080",
        ] {
            let cfg = DownloadProxyConfig {
                url: url.to_string(),
                username: Some("dev".to_string()),
                password: Some("secret".to_string()),
            };
            assert!(
                DownloadManager::build_client(Some(&cfg)).is_ok(),
                "Expected proxy URL '{url}' to build reqwest::Client cleanly"
            );
        }

        let bad_cfg = DownloadProxyConfig {
            url: "ftp://127.0.0.1:21".to_string(),
            username: None,
            password: None,
        };
        let err = DownloadManager::build_client(Some(&bad_cfg)).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);
    }

    #[tokio::test]
    async fn proxy_debug_and_errors_redact_url_credentials_and_query_tokens() {
        let secret_url = "http://alice:supersecret@127.0.0.1:9/?token=topsecret";
        let proxy_cfg = DownloadProxyConfig {
            url: secret_url.to_string(),
            username: Some("alice".to_string()),
            password: Some("supersecret".to_string()),
        };

        // 1. Manual Debug formatting must redact both URL credentials/query and password field.
        let debug_text = format!("{proxy_cfg:?}");
        assert!(
            !debug_text.contains("supersecret"),
            "Debug output leaked password: {debug_text}"
        );
        assert!(
            !debug_text.contains("topsecret"),
            "Debug output leaked query token: {debug_text}"
        );
        assert!(
            debug_text.contains("[REDACTED]"),
            "Debug output must mask password with [REDACTED]: {debug_text}"
        );

        // 2. Unsupported proxy scheme & malformed proxy URL must never leak secrets.
        for bad_proxy_url in [
            "ftp://alice:supersecret@127.0.0.1:9/?token=topsecret",
            "http://alice:supersecret@127.0.0.1:99999/?token=topsecret",
        ] {
            let bad_cfg = DownloadProxyConfig {
                url: bad_proxy_url.to_string(),
                username: Some("alice".to_string()),
                password: Some("supersecret".to_string()),
            };
            let err = DownloadManager::build_client(Some(&bad_cfg)).unwrap_err();
            let err_dump = format!("{err:?} {err}");
            assert!(
                !err_dump.contains("supersecret"),
                "Proxy error leaked password for '{bad_proxy_url}': {err_dump}"
            );
            assert!(
                !err_dump.contains("topsecret"),
                "Proxy error leaked query token for '{bad_proxy_url}': {err_dump}"
            );
        }

        // 3. Failed download request with credentials + query string must never leak secrets.
        let root = temp_test_dir("myenv-dl-redact");
        let dest = root.0.join("secret-test.zip");
        let downloader = DownloadManager::new();
        let control = DownloadControl::new();
        let valid_hash = "a".repeat(64);

        // 3a. Loopback HTTP 404 error path
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut req_buf = vec![0u8; 1024];
                let _ = sock.read(&mut req_buf).await;
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
            }
        });
        let http_err = downloader
            .download_verified(
                &format!("http://alice:supersecret@{addr}/?token=topsecret"),
                &dest,
                &valid_hash,
                None,
                &control,
                |_| {},
            )
            .await
            .unwrap_err();
        server.await.unwrap();
        let http_err_dump = format!("{http_err:?} {http_err}");
        assert!(!http_err_dump.contains("supersecret"));
        assert!(!http_err_dump.contains("topsecret"));

        // 3b. Connection-refused reqwest::Error path using exact port 9 loopback URL
        let conn_err = downloader
            .download_verified(secret_url, &dest, &valid_hash, None, &control, |_| {})
            .await
            .unwrap_err();
        let conn_err_dump = format!("{conn_err:?} {conn_err}");
        assert!(
            !conn_err_dump.contains("supersecret"),
            "Download connection error leaked password: {conn_err_dump}"
        );
        assert!(
            !conn_err_dump.contains("topsecret"),
            "Download connection error leaked query token: {conn_err_dump}"
        );
    }

    #[test]
    fn zip_bomb_caps_reject_oversized_or_many_entry_archives_and_preserve_target_dir() {
        let root = temp_test_dir("myenv-dl-zipbomb");
        let target_dir = root.0.join("installed-service");
        fs::create_dir_all(&target_dir).unwrap();
        fs::write(target_dir.join("sentinel.txt"), b"keep-existing-service").unwrap();

        // 1. Archive exceeding max_total_bytes (two 4 KiB compressible entries = 8 KiB total)
        let chunk = vec![b'Z'; 4096];
        let bomb_bytes = build_zip_bytes(&[("a.bin", &chunk), ("b.bin", &chunk)]);
        let bomb_hash = sha256_hex(&bomb_bytes);
        let bomb_path = root.0.join("bomb-total.zip");
        fs::write(&bomb_path, &bomb_bytes).unwrap();

        let tight_total_limits = ZipExtractionLimits {
            max_entries: 100,
            max_entry_bytes: 5000,
            max_total_bytes: 6000,
        };
        let total_err = extract_zip_atomic_swap_with_limits(
            &bomb_path,
            &bomb_hash,
            &target_dir,
            tight_total_limits,
        )
        .unwrap_err();
        assert_eq!(total_err.code, ErrorCode::ErrDownloadFailed);
        assert_eq!(
            fs::read_to_string(target_dir.join("sentinel.txt")).unwrap(),
            "keep-existing-service"
        );
        assert!(!target_dir.join("a.bin").exists());

        // 2. Archive exceeding max_entry_bytes
        let tight_entry_limits = ZipExtractionLimits {
            max_entries: 100,
            max_entry_bytes: 1024,
            max_total_bytes: 65_536,
        };
        let entry_err = extract_zip_atomic_swap_with_limits(
            &bomb_path,
            &bomb_hash,
            &target_dir,
            tight_entry_limits,
        )
        .unwrap_err();
        assert_eq!(entry_err.code, ErrorCode::ErrDownloadFailed);
        assert_eq!(
            fs::read_to_string(target_dir.join("sentinel.txt")).unwrap(),
            "keep-existing-service"
        );

        // 3. Archive exceeding max_entries
        let many_bytes = build_zip_bytes(&[("f1.txt", b"1"), ("f2.txt", b"2"), ("f3.txt", b"3")]);
        let many_hash = sha256_hex(&many_bytes);
        let many_path = root.0.join("bomb-entries.zip");
        fs::write(&many_path, &many_bytes).unwrap();

        let tight_count_limits = ZipExtractionLimits {
            max_entries: 2,
            max_entry_bytes: 1024,
            max_total_bytes: 4096,
        };
        let count_err = extract_zip_atomic_swap_with_limits(
            &many_path,
            &many_hash,
            &target_dir,
            tight_count_limits,
        )
        .unwrap_err();
        assert_eq!(count_err.code, ErrorCode::ErrDownloadFailed);
        assert_eq!(
            fs::read_to_string(target_dir.join("sentinel.txt")).unwrap(),
            "keep-existing-service"
        );

        let leftover_staging = fs::read_dir(&root.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().starts_with(".staging-"));
        assert!(
            !leftover_staging,
            "Staging directories must be cleaned up after zip-bomb rejection"
        );
    }

    #[test]
    fn zip_extraction_rejects_windows_reserved_device_names_and_trailing_dots_or_spaces() {
        let root = temp_test_dir("myenv-dl-reserved");
        let target_dir = root.0.join("service-root");
        fs::create_dir_all(&target_dir).unwrap();
        fs::write(target_dir.join("keep.txt"), b"intact").unwrap();

        let malicious_entries = [
            "subdir/CON.txt",
            "NUL",
            "nested/aux.ini",
            "drivers/com1.log",
            "print/LPT9.dat",
            "foo./bar.txt",
            "bar /baz.txt",
            "subdir/trailing.",
            "subdir/trailing ",
        ];

        for (idx, bad_entry) in malicious_entries.iter().enumerate() {
            let zip_bytes = build_zip_bytes(&[(bad_entry, b"payload")]);
            let zip_hash = sha256_hex(&zip_bytes);
            let zip_path = root.0.join(format!("bad-{idx}.zip"));
            fs::write(&zip_path, &zip_bytes).unwrap();

            let err = extract_zip_atomic_swap(&zip_path, &zip_hash, &target_dir).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for archive entry '{bad_entry}', got {err:?}"
            );
            assert_eq!(
                fs::read_to_string(target_dir.join("keep.txt")).unwrap(),
                "intact"
            );
        }

        // Malformed expected_sha256 must fail BEFORE touching disk (even on non-existent file).
        let missing = root.0.join("does-not-exist.zip");
        let bad_hex_err = verify_file_sha256(&missing, "not-a-64-char-hex-digest").unwrap_err();
        assert_eq!(bad_hex_err.code, ErrorCode::ErrChecksumMismatch);
    }

    #[tokio::test]
    async fn download_verified_rejects_non_loopback_http_before_network_request() {
        let root = temp_test_dir("myenv-dl-https-only");
        let dest = root.0.join("remote.zip");
        let downloader = DownloadManager::new();
        let control = DownloadControl::new();
        let valid_hash = "b".repeat(64);

        for blocked_url in [
            "http://example.com/file.zip",
            "http://alice:supersecret@example.com/file.zip?token=topsecret",
            "http://127.0.0.1.evil.com/file.zip",
            "http://localhost.evil.com/file.zip",
            "ftp://127.0.0.1/file.zip",
        ] {
            let err = downloader
                .download_verified(blocked_url, &dest, &valid_hash, None, &control, |_| {})
                .await
                .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrDownloadFailed,
                "Expected ErrDownloadFailed for '{blocked_url}', got {err:?}"
            );
            let err_dump = format!("{err:?} {err}");
            assert!(!err_dump.contains("supersecret"));
            assert!(!err_dump.contains("topsecret"));
            assert!(!dest.exists());
            assert!(!make_part_path(&dest).exists());
        }
    }

    #[tokio::test]
    async fn download_verified_rejects_mismatched_or_missing_content_range_on_206_resume() {
        let root = temp_test_dir("myenv-dl-bad-range");
        let downloader = DownloadManager::new();
        let control = DownloadControl::new();
        let valid_hash = "c".repeat(64);

        for (case_name, response_headers) in [
            (
                "mismatched-start",
                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-31/32\r\nContent-Length: 16\r\nConnection: close\r\n\r\n",
            ),
            (
                "missing-header",
                "HTTP/1.1 206 Partial Content\r\nContent-Length: 16\r\nConnection: close\r\n\r\n",
            ),
            (
                "malformed-header",
                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes */32\r\nContent-Length: 16\r\nConnection: close\r\n\r\n",
            ),
        ] {
            let dest = root.0.join(format!("{case_name}.zip"));
            let part = make_part_path(&dest);
            let initial_bytes = b"0123456789abcdef";
            fs::write(&part, initial_bytes).unwrap();

            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            let headers_owned = response_headers.to_string();
            let server = tokio::spawn(async move {
                if let Ok((mut sock, _)) = listener.accept().await {
                    let mut req_buf = vec![0u8; 2048];
                    let _ = sock.read(&mut req_buf).await;
                    let _ = sock.write_all(headers_owned.as_bytes()).await;
                    let _ = sock.write_all(b"CORRUPT_APPEND!!").await;
                }
            });

            let url = format!("http://{addr}/artifact.zip");
            let err = downloader
                .download_verified(&url, &dest, &valid_hash, None, &control, |_| {})
                .await
                .unwrap_err();
            server.await.unwrap();

            assert_eq!(
                err.code,
                ErrorCode::ErrDownloadFailed,
                "Expected ErrDownloadFailed for 206 case '{case_name}', got {err:?}"
            );
            assert_eq!(
                fs::read(&part).unwrap(),
                initial_bytes,
                ".part file must NOT have corrupt bytes appended on bad 206 case '{case_name}'"
            );
            assert!(!dest.exists());
        }
    }

    #[tokio::test]
    async fn redirect_policy_blocks_https_downgrades_and_non_loopback_http_redirects() {
        let https_origin = Url::parse("https://releases.example.com/pkg.zip").unwrap();
        let http_downgrade = Url::parse("http://releases.example.com/pkg.zip").unwrap();
        let http_loopback = Url::parse("http://127.0.0.1:8080/pkg.zip").unwrap();
        let https_mirror = Url::parse("https://mirror.example.com/pkg.zip").unwrap();

        assert!(
            check_redirect_allowed(std::slice::from_ref(&https_origin), &http_downgrade).is_err()
        );
        assert!(
            check_redirect_allowed(std::slice::from_ref(&https_origin), &http_loopback).is_err()
        );
        assert!(check_redirect_allowed(std::slice::from_ref(&https_origin), &https_mirror).is_ok());
        assert!(
            check_redirect_allowed(std::slice::from_ref(&http_loopback), &http_downgrade).is_err()
        );

        // End-to-end loopback redirect to non-loopback plain HTTP MUST fail without contacting example.com
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut req_buf = vec![0u8; 1024];
                let _ = sock.read(&mut req_buf).await;
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 302 Found\r\nLocation: http://example.com/downgraded.zip\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
            }
        });

        let root = temp_test_dir("myenv-dl-redirect");
        let dest = root.0.join("redirected.zip");
        let downloader = DownloadManager::new();
        let control = DownloadControl::new();
        let err = downloader
            .download_verified(
                &format!("http://{addr}/start"),
                &dest,
                &"d".repeat(64),
                None,
                &control,
                |_| {},
            )
            .await
            .unwrap_err();
        server.await.unwrap();
        assert_eq!(err.code, ErrorCode::ErrDownloadFailed);
        assert!(!dest.exists());
    }
}
