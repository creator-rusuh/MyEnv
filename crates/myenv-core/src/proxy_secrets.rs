use crate::config::Settings;
use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::paths::{
    is_metadata_reparse_or_symlink, is_windows_reserved_device_name,
    validate_local_path_no_reparse, MyEnvPaths,
};
use crate::{new_uuid_v4, utc_now_rfc3339};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Subdirectory under `<DataDir>` storing DPAPI-protected secret blobs (`proxy-auth.dpapi`, `tunnel-*.dpapi`).
pub const SECRETS_DIR_NAME: &str = "secrets";

/// Filename storing DPAPI-encrypted proxy authentication credentials under `<DataDir>\secrets\`.
pub const PROXY_AUTH_SECRET_FILENAME: &str = "proxy-auth.dpapi";

/// Non-secret proxy metadata sidecar under `<DataDir>\secrets\` (never contains plaintext passwords).
pub const PROXY_CONFIG_FILENAME: &str = "proxy-config.json";

/// Purpose-bound DPAPI domain-separation entropy for proxy auth credentials.
pub const DPAPI_PROXY_AUTH_ENTROPY: &[u8] = b"MyEnv.Core.ProxyAuth.v1";

/// Purpose-bound DPAPI domain-separation entropy for Cloudflare Named Tunnel tokens.
pub const DPAPI_TUNNEL_TOKEN_ENTROPY: &[u8] = b"MyEnv.Core.CloudflaredTunnelToken.v1";

/// Placeholder rendered into PowerShell proxy export snippets (never the plaintext password).
pub const PROXY_PASSWORD_PLACEHOLDER: &str = "<YOUR_PROXY_PASSWORD>";

/// Default `NO_PROXY` bypass list for local `.test` development.
pub const DEFAULT_NO_PROXY: &str = "localhost,127.0.0.1,::1,.test";

/// Maximum permitted length of a tunnel profile name slug.
pub const MAX_TUNNEL_PROFILE_NAME_LEN: usize = 64;

/// Decrypted proxy credentials held transiently in memory; redacts `Debug` output and zeroizes on drop.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyCredentials {
    pub username: String,
    pub password: String,
}

impl fmt::Debug for ProxyCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyCredentials")
            .field("username", &self.username)
            .field("password", &"[REDACTED]")
            .finish()
    }
}

impl Drop for ProxyCredentials {
    fn drop(&mut self) {
        // SAFETY: Overwriting owned String bytes before deallocation to minimize secret lifetime in RAM.
        unsafe {
            zeroize_slice(self.password.as_bytes_mut());
        }
        self.password.clear();
    }
}

/// Safe UI/IPC proxy configuration snapshot (`phase4_ipc_contract.md §4.1`).
/// Never includes plaintext passwords.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyConfigView {
    pub http_proxy_url: String,
    pub socks5_proxy_url: String,
    pub no_proxy: String,
    pub proxy_auth_enabled: bool,
    pub username: String,
    pub has_stored_credentials: bool,
    pub stored_via_dpapi: bool,
    pub powershell_snippet: String,
}

/// Request payload for saving proxy configuration and optional DPAPI credentials (`phase4_ipc_contract.md §4.1`).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProxyConfigRequest {
    pub http_proxy_url: String,
    pub socks5_proxy_url: String,
    pub no_proxy: String,
    pub proxy_auth_enabled: bool,
    #[serde(default)]
    pub username: Option<String>,
    /// Optional new password; if omitted/empty and `clear_credentials` is false, preserves existing DPAPI secret.
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub clear_credentials: Option<bool>,
}

impl fmt::Debug for SaveProxyConfigRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SaveProxyConfigRequest")
            .field("http_proxy_url", &redact_proxy_url(&self.http_proxy_url))
            .field(
                "socks5_proxy_url",
                &redact_proxy_url(&self.socks5_proxy_url),
            )
            .field("no_proxy", &self.no_proxy)
            .field("proxy_auth_enabled", &self.proxy_auth_enabled)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[REDACTED]"))
            .field("clear_credentials", &self.clear_credentials)
            .finish()
    }
}

/// Proxy reachability and latency diagnostic payload (`phase4_ipc_contract.md §4.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyLatencyResult {
    pub reachable: bool,
    pub target_url: String,
    pub proxy_summary: String,
    pub latency_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_code: Option<u16>,
    pub message: String,
}

/// Non-secret metadata for a Cloudflare Named Tunnel DPAPI token profile (`phase4_ipc_contract.md §2.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedTunnelTokenInfo {
    pub profile_name: String,
    pub stored_via_dpapi: bool,
    pub updated_at_utc: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredProxyConfigMeta {
    http_proxy_url: String,
    socks5_proxy_url: String,
    no_proxy: String,
    proxy_auth_enabled: bool,
    username: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredTunnelTokenPayload {
    profile_name: String,
    token: String,
    updated_at_utc: String,
}

impl Drop for StoredTunnelTokenPayload {
    fn drop(&mut self) {
        // SAFETY: Zeroize transient decrypted tunnel token bytes before deallocation.
        unsafe {
            zeroize_slice(self.token.as_bytes_mut());
        }
        self.token.clear();
    }
}

#[cfg(windows)]
mod dpapi_imp {
    use super::*;
    use std::ptr;
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree, HLOCAL};
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    struct DpapiBlobGuard {
        blob: CRYPT_INTEGER_BLOB,
        zero_on_drop: bool,
    }

    impl DpapiBlobGuard {
        fn new(blob: CRYPT_INTEGER_BLOB, zero_on_drop: bool) -> Self {
            Self { blob, zero_on_drop }
        }

        fn as_slice(&self) -> &[u8] {
            if self.blob.pbData.is_null() || self.blob.cbData == 0 {
                &[]
            } else {
                // SAFETY: `pbData` was populated by Win32 DPAPI with `cbData` initialized bytes.
                unsafe { std::slice::from_raw_parts(self.blob.pbData, self.blob.cbData as usize) }
            }
        }
    }

    impl Drop for DpapiBlobGuard {
        fn drop(&mut self) {
            if !self.blob.pbData.is_null() {
                if self.zero_on_drop && self.blob.cbData > 0 {
                    // SAFETY: Volatile zeroization of owned Win32 LocalAlloc plaintext buffer.
                    for idx in 0..(self.blob.cbData as usize) {
                        unsafe {
                            ptr::write_volatile(self.blob.pbData.add(idx), 0);
                        }
                    }
                    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
                }
                // SAFETY: Win32 DPAPI output buffers must be released with `LocalFree`.
                unsafe {
                    LocalFree(self.blob.pbData as HLOCAL);
                }
                self.blob.pbData = ptr::null_mut();
                self.blob.cbData = 0;
            }
        }
    }

    fn slice_to_blob(data: &[u8]) -> MyEnvResult<CRYPT_INTEGER_BLOB> {
        let len = u32::try_from(data.len()).map_err(|_| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "DPAPI payload exceeds u32::MAX bytes",
            )
        })?;
        Ok(CRYPT_INTEGER_BLOB {
            cbData: len,
            pbData: if data.is_empty() {
                ptr::null_mut()
            } else {
                data.as_ptr().cast_mut()
            },
        })
    }

    pub fn protect_user_bytes(plaintext: &[u8], entropy: &[u8]) -> MyEnvResult<Vec<u8>> {
        let data_in = slice_to_blob(plaintext)?;
        let entropy_blob = slice_to_blob(entropy)?;
        let mut data_out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        // SAFETY: Input blobs stay valid for the synchronous Win32 DPAPI call, and the output
        // buffer is immediately wrapped in `DpapiBlobGuard`.
        let ok = unsafe {
            CryptProtectData(
                &data_in,
                ptr::null(),
                &entropy_blob,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrInternal,
                format!("Win32 CryptProtectData failed (error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }

        let guard = DpapiBlobGuard::new(data_out, false);
        Ok(guard.as_slice().to_vec())
    }

    pub fn unprotect_user_bytes(ciphertext: &[u8], entropy: &[u8]) -> MyEnvResult<Vec<u8>> {
        if ciphertext.is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "DPAPI ciphertext blob is empty",
            ));
        }

        let data_in = slice_to_blob(ciphertext)?;
        let entropy_blob = slice_to_blob(entropy)?;
        let mut data_out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };

        // SAFETY: Input blobs stay valid for the call; output buffer is wrapped in zeroizing guard.
        let ok = unsafe {
            CryptUnprotectData(
                &data_in,
                ptr::null_mut(),
                &entropy_blob,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut data_out,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Win32 CryptUnprotectData failed (error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }

        let guard = DpapiBlobGuard::new(data_out, true);
        Ok(guard.as_slice().to_vec())
    }
}

#[cfg(not(windows))]
mod dpapi_imp {
    use super::*;

    pub fn protect_user_bytes(_plaintext: &[u8], _entropy: &[u8]) -> MyEnvResult<Vec<u8>> {
        Err(MyEnvError::new(
            ErrorCode::ErrInternal,
            "Win32 DPAPI secret storage is only available on Windows",
        ))
    }

    pub fn unprotect_user_bytes(_ciphertext: &[u8], _entropy: &[u8]) -> MyEnvResult<Vec<u8>> {
        Err(MyEnvError::new(
            ErrorCode::ErrInternal,
            "Win32 DPAPI secret storage is only available on Windows",
        ))
    }
}

pub use dpapi_imp::{protect_user_bytes, unprotect_user_bytes};

/// Returns `<DataDir>\secrets`.
pub fn secrets_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(SECRETS_DIR_NAME)
}

/// Returns `<DataDir>\secrets\proxy-auth.dpapi`.
pub fn proxy_auth_secret_path(data_dir: &Path) -> PathBuf {
    secrets_dir(data_dir).join(PROXY_AUTH_SECRET_FILENAME)
}

/// Returns `<DataDir>\secrets\proxy-config.json`.
pub fn proxy_config_meta_path(data_dir: &Path) -> PathBuf {
    secrets_dir(data_dir).join(PROXY_CONFIG_FILENAME)
}

/// Validates a Cloudflare Named Tunnel profile name slug (`^[A-Za-z0-9_-]{1,64}$`).
pub fn validate_tunnel_profile_name(profile_name: &str) -> MyEnvResult<String> {
    let trimmed = profile_name.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_TUNNEL_PROFILE_NAME_LEN {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Tunnel profile name must be 1..={MAX_TUNNEL_PROFILE_NAME_LEN} ASCII characters (letters, digits, '_', '-')"
            ),
        ));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Invalid tunnel profile name '{trimmed}': only ASCII letters, digits, '_' and '-' are permitted"
            ),
        ));
    }
    if is_windows_reserved_device_name(trimmed) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Tunnel profile name '{trimmed}' cannot use a Windows reserved device name"),
        ));
    }
    Ok(trimmed.to_string())
}

/// Returns `<DataDir>\secrets\tunnel-<validated_profile>.dpapi`.
pub fn tunnel_token_secret_path(data_dir: &Path, profile_name: &str) -> MyEnvResult<PathBuf> {
    let valid = validate_tunnel_profile_name(profile_name)?;
    Ok(secrets_dir(data_dir).join(format!("tunnel-{valid}.dpapi")))
}

/// Strips any embedded `user:pass@` userinfo, query string, or fragment from a proxy URL for safe display/logging.
pub fn redact_proxy_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let without_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let without_query = without_frag.split('?').next().unwrap_or(without_frag);
    if let Some((scheme, rest)) = without_query.split_once("://") {
        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, ""),
        };
        let host_only = authority
            .rsplit_once('@')
            .map(|(_, host)| host)
            .unwrap_or(authority);
        format!("{scheme}://{host_only}{path}")
    } else {
        without_query
            .rsplit_once('@')
            .map(|(_, host)| host.to_string())
            .unwrap_or_else(|| without_query.to_string())
    }
}

/// Validates a proxy URL (`http://`, `https://`, `socks5://`, `socks5h://`) and strictly blocks
/// embedded credentials (`user:pass@`), whitespace, quotes, and shell metacharacters.
pub fn validate_proxy_url(raw: &str, allow_http: bool, allow_socks5: bool) -> MyEnvResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.len() > 512 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Proxy URL exceeds maximum length (512 characters)",
        ));
    }
    if trimmed.chars().any(|c| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '"' | '\'' | '`' | '$' | ';' | '|' | '&' | '<' | '>')
    }) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Proxy URL contains forbidden whitespace, control, or shell characters",
        ));
    }

    let Some((scheme_raw, rest)) = trimmed.split_once("://") else {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Proxy URL '{}' must include an explicit scheme (http://, https://, or socks5://)",
                redact_proxy_url(trimmed)
            ),
        ));
    };

    let scheme = scheme_raw.to_ascii_lowercase();
    let scheme_ok = match scheme.as_str() {
        "http" | "https" => allow_http,
        "socks5" | "socks5h" => allow_socks5,
        _ => false,
    };
    if !scheme_ok {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Unsupported proxy URL scheme '{scheme}://' for this proxy field"),
        )
        .with_hint(if allow_socks5 && !allow_http {
            "Use socks5://host:port (or socks5h://host:port) for the SOCKS5 proxy field."
        } else {
            "Use http://host:port or https://host:port for the HTTP/HTTPS proxy field."
        }));
    }

    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Proxy URL is missing a host address",
        ));
    }
    if authority.contains('@') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Embedded credentials (user:pass@) are forbidden inside proxy URLs",
        )
        .with_hint(
            "Enable Proxy Authentication and save your username/password via Win32 DPAPI instead of embedding credentials in the URL.",
        ));
    }

    // Validate host[:port]
    let (host, port_opt) = parse_authority_host_port(authority)?;
    if host.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Proxy URL host cannot be empty",
        ));
    }
    if let Some(port) = port_opt {
        if port == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Proxy URL port must be in range 1..=65535",
            ));
        }
    }

    Ok(format!("{scheme}://{rest}"))
}

fn parse_authority_host_port(authority: &str) -> MyEnvResult<(&str, Option<u16>)> {
    if let Some(after_open) = authority.strip_prefix('[') {
        let Some((ipv6_host, tail)) = after_open.split_once(']') else {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Malformed IPv6 bracketed host in proxy URL",
            ));
        };
        if ipv6_host.parse::<std::net::Ipv6Addr>().is_err() {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Invalid IPv6 host literal in proxy URL",
            ));
        }
        if tail.is_empty() {
            return Ok((ipv6_host, None));
        }
        let Some(port_str) = tail.strip_prefix(':') else {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Unexpected trailing characters after IPv6 proxy host",
            ));
        };
        let port = port_str.parse::<u16>().map_err(|_| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid proxy port '{port_str}'"),
            )
        })?;
        return Ok((ipv6_host, Some(port)));
    }

    if let Some((host, port_str)) = authority.rsplit_once(':') {
        let port = port_str.parse::<u16>().map_err(|_| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid proxy port '{port_str}'"),
            )
        })?;
        validate_proxy_host_chars(host)?;
        Ok((host, Some(port)))
    } else {
        validate_proxy_host_chars(authority)?;
        Ok((authority, None))
    }
}

fn validate_proxy_host_chars(host: &str) -> MyEnvResult<()> {
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid host '{host}' in proxy URL"),
        ));
    }
    Ok(())
}

/// Validates a comma-separated `NO_PROXY` bypass list against shell/control injection.
pub fn validate_no_proxy(raw: &str) -> MyEnvResult<String> {
    let trimmed = raw.trim();
    if trimmed.len() > 1024 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "NO_PROXY value exceeds maximum length (1024 characters)",
        ));
    }
    if trimmed.chars().any(|c| {
        c.is_control() || matches!(c, '"' | '\'' | '`' | '$' | ';' | '|' | '&' | '<' | '>')
    }) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "NO_PROXY contains forbidden control or shell characters",
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_proxy_username(username: &str) -> MyEnvResult<String> {
    let trimmed = username.trim();
    if trimmed.len() > 128 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Proxy username exceeds maximum length (128 characters)",
        ));
    }
    if trimmed.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                '@' | ':' | '/' | '\\' | '"' | '\'' | '`' | '$' | ';' | '|' | '&'
            )
    }) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Proxy username contains forbidden URL delimiter or control characters",
        ));
    }
    Ok(trimmed.to_string())
}

fn escape_powershell_single_quoted(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_control() {
            continue;
        }
        if ch == '\'' {
            out.push_str("''");
        } else {
            out.push(ch);
        }
    }
    out
}

/// Generates a safe copy-paste PowerShell snippet for terminal proxy exports.
/// When `proxy_auth_enabled` is `true`, ALWAYS uses `<YOUR_PROXY_PASSWORD>` placeholder and never
/// outputs a real password. Escapes single quotes (`'` -> `''`) and strips control/newline chars.
pub fn build_proxy_powershell_snippet(
    http_proxy_url: &str,
    socks5_proxy_url: &str,
    no_proxy: &str,
    proxy_auth_enabled: bool,
    username: &str,
) -> String {
    let clean_http = redact_proxy_url(http_proxy_url);
    let clean_socks = redact_proxy_url(socks5_proxy_url);
    let clean_no_proxy = escape_powershell_single_quoted(no_proxy.trim());

    if clean_http.is_empty() && clean_socks.is_empty() {
        return "# No proxy configured in MyEnv\n".to_string();
    }

    let user_token = if username.trim().is_empty() {
        "<YOUR_PROXY_USERNAME>"
    } else {
        username.trim()
    };

    let format_url_with_placeholder = |url: &str| -> String {
        let raw_rendered = if !proxy_auth_enabled {
            url.to_string()
        } else if let Some((scheme, rest)) = url.split_once("://") {
            format!("{scheme}://{user_token}:{PROXY_PASSWORD_PLACEHOLDER}@{rest}")
        } else {
            url.to_string()
        };
        escape_powershell_single_quoted(&raw_rendered)
    };

    let mut lines = Vec::new();
    if proxy_auth_enabled {
        lines.push(
            "# Replace <YOUR_PROXY_PASSWORD> before running (DPAPI secret is never echoed)"
                .to_string(),
        );
    }
    if !clean_http.is_empty() {
        let rendered = format_url_with_placeholder(&clean_http);
        lines.push(format!("$env:HTTP_PROXY = '{rendered}'"));
        lines.push(format!("$env:HTTPS_PROXY = '{rendered}'"));
    }
    if !clean_socks.is_empty() {
        let rendered = format_url_with_placeholder(&clean_socks);
        lines.push(format!("$env:ALL_PROXY = '{rendered}'"));
    }
    if !clean_no_proxy.is_empty() {
        lines.push(format!("$env:NO_PROXY = '{clean_no_proxy}'"));
    }
    lines.join("\n") + "\n"
}

/// Constructs a safe [`ProxyConfigView`] DTO (never containing plaintext passwords).
pub fn build_proxy_config_view(
    http_proxy_url: &str,
    socks5_proxy_url: &str,
    no_proxy: &str,
    proxy_auth_enabled: bool,
    username: &str,
    has_stored_credentials: bool,
) -> ProxyConfigView {
    let clean_http = redact_proxy_url(http_proxy_url);
    let clean_socks = redact_proxy_url(socks5_proxy_url);
    let clean_no_proxy = no_proxy.trim().to_string();
    let clean_user = username.trim().to_string();
    let powershell_snippet = build_proxy_powershell_snippet(
        &clean_http,
        &clean_socks,
        &clean_no_proxy,
        proxy_auth_enabled,
        &clean_user,
    );

    ProxyConfigView {
        http_proxy_url: clean_http,
        socks5_proxy_url: clean_socks,
        no_proxy: clean_no_proxy,
        proxy_auth_enabled,
        username: clean_user,
        has_stored_credentials,
        stored_via_dpapi: has_stored_credentials && cfg!(windows),
        powershell_snippet,
    }
}

/// Loads decrypted proxy auth credentials from `<DataDir>\secrets\proxy-auth.dpapi` (if present).
pub fn load_proxy_credentials(data_dir: &Path) -> MyEnvResult<Option<ProxyCredentials>> {
    let secret_path = proxy_auth_secret_path(data_dir);
    validate_local_path_no_reparse(&secret_path)?;

    if !secret_path.is_file() {
        return Ok(None);
    }

    let ciphertext = fs::read(&secret_path).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed reading DPAPI proxy secret {}",
                secret_path.display()
            ),
            e,
        )
    })?;
    let mut plaintext = unprotect_user_bytes(&ciphertext, DPAPI_PROXY_AUTH_ENTROPY)?;
    let parsed = serde_json::from_slice::<ProxyCredentials>(&plaintext);
    zeroize_slice(&mut plaintext);
    Ok(Some(parsed?))
}

/// Loads the current [`ProxyConfigView`] from `<DataDir>\settings.json`,
/// `<DataDir>\secrets\proxy-config.json`, and the presence of `<DataDir>\secrets\proxy-auth.dpapi`.
pub fn load_proxy_config_view(data_dir: &Path) -> MyEnvResult<ProxyConfigView> {
    let paths = MyEnvPaths::new(data_dir.to_path_buf(), data_dir.join("Sites"));
    let settings = Settings::load_from_path(&paths.settings_file())?;

    let meta_path = proxy_config_meta_path(data_dir);
    let meta = if meta_path.is_file() {
        validate_local_path_no_reparse(&meta_path)?;
        let raw = fs::read_to_string(&meta_path).map_err(|e| {
            MyEnvError::from_io(
                format!(
                    "Failed reading proxy config metadata {}",
                    meta_path.display()
                ),
                e,
            )
        })?;
        serde_json::from_str::<StoredProxyConfigMeta>(&raw).ok()
    } else {
        None
    };

    let http_proxy_url = if !settings.network.http_proxy_url.is_empty() {
        settings.network.http_proxy_url.clone()
    } else {
        meta.as_ref()
            .map(|m| m.http_proxy_url.clone())
            .unwrap_or_default()
    };
    let socks5_proxy_url = if !settings.network.socks5_proxy_url.is_empty() {
        settings.network.socks5_proxy_url.clone()
    } else {
        meta.as_ref()
            .map(|m| m.socks5_proxy_url.clone())
            .unwrap_or_default()
    };
    let proxy_auth_enabled = settings.network.proxy_auth_enabled
        || meta.as_ref().map(|m| m.proxy_auth_enabled).unwrap_or(false);
    let no_proxy = meta
        .as_ref()
        .map(|m| m.no_proxy.clone())
        .unwrap_or_else(|| DEFAULT_NO_PROXY.to_string());

    let secret_path = proxy_auth_secret_path(data_dir);
    let has_stored_credentials = match fs::symlink_metadata(&secret_path) {
        Ok(m) => m.is_file() && !is_metadata_reparse_or_symlink(&m),
        Err(_) => false,
    };

    let username = meta
        .as_ref()
        .map(|m| m.username.clone())
        .filter(|u| !u.is_empty())
        .or_else(|| {
            if has_stored_credentials {
                load_proxy_credentials(data_dir)
                    .ok()
                    .flatten()
                    .map(|c| c.username.clone())
            } else {
                None
            }
        })
        .unwrap_or_default();

    Ok(build_proxy_config_view(
        &http_proxy_url,
        &socks5_proxy_url,
        &no_proxy,
        proxy_auth_enabled,
        &username,
        has_stored_credentials,
    ))
}

/// Validates and atomically saves non-secret proxy settings to `<DataDir>\settings.json` +
/// `<DataDir>\secrets\proxy-config.json`, while encrypting proxy auth credentials exclusively via
/// Win32 DPAPI into `<DataDir>\secrets\proxy-auth.dpapi` (never plaintext on disk).
pub fn save_proxy_config(
    data_dir: &Path,
    request: &SaveProxyConfigRequest,
) -> MyEnvResult<ProxyConfigView> {
    let http_proxy_url = validate_proxy_url(&request.http_proxy_url, true, false)?;
    let socks5_proxy_url = validate_proxy_url(&request.socks5_proxy_url, false, true)?;
    let no_proxy = validate_no_proxy(&request.no_proxy)?;
    let requested_username = match request.username.as_deref() {
        Some(raw) if !raw.trim().is_empty() => validate_proxy_username(raw)?,
        _ => String::new(),
    };

    let secret_path = proxy_auth_secret_path(data_dir);
    let meta_path = proxy_config_meta_path(data_dir);
    validate_local_path_no_reparse(&secret_path)?;
    validate_local_path_no_reparse(&meta_path)?;

    let clear_creds = request.clear_credentials.unwrap_or(false);
    let new_password = request.password.as_deref().filter(|p| !p.is_empty());

    let (effective_username, has_stored_credentials) = if clear_creds {
        if secret_path.is_file() {
            fs::remove_file(&secret_path).map_err(|e| {
                MyEnvError::from_io(
                    format!(
                        "Failed clearing DPAPI proxy secret {}",
                        secret_path.display()
                    ),
                    e,
                )
            })?;
        }
        (requested_username, false)
    } else if let Some(password_plain) = new_password {
        if password_plain.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Proxy password must not contain NUL bytes",
            ));
        }
        let existing_user = load_proxy_credentials(data_dir)
            .ok()
            .flatten()
            .map(|c| c.username.clone())
            .unwrap_or_default();
        let final_user = if !requested_username.is_empty() {
            requested_username
        } else {
            existing_user
        };
        let creds = ProxyCredentials {
            username: final_user.clone(),
            password: password_plain.to_string(),
        };
        let mut serialized = serde_json::to_vec(&creds)?;
        let protected = protect_user_bytes(&serialized, DPAPI_PROXY_AUTH_ENTROPY);
        zeroize_slice(&mut serialized);
        let ciphertext = protected?;
        write_bytes_atomic(&secret_path, &ciphertext)?;
        (final_user, true)
    } else if secret_path.is_file() {
        // Preserve existing DPAPI password; if username was updated, re-encrypt under DPAPI.
        let existing = load_proxy_credentials(data_dir)?;
        if let Some(mut creds) = existing {
            let final_user =
                if !requested_username.is_empty() && requested_username != creds.username {
                    creds.username = requested_username.clone();
                    let mut serialized = serde_json::to_vec(&creds)?;
                    let protected = protect_user_bytes(&serialized, DPAPI_PROXY_AUTH_ENTROPY);
                    zeroize_slice(&mut serialized);
                    let ciphertext = protected?;
                    write_bytes_atomic(&secret_path, &ciphertext)?;
                    requested_username
                } else if !requested_username.is_empty() {
                    requested_username
                } else {
                    creds.username.clone()
                };
            (final_user, true)
        } else {
            (requested_username, false)
        }
    } else {
        (requested_username, false)
    };

    // Persist non-secret proxy settings in settings.json (NEVER any password!)
    let paths = MyEnvPaths::new(data_dir.to_path_buf(), data_dir.join("Sites"));
    let mut settings = Settings::load_from_path(&paths.settings_file())?;
    settings.network.http_proxy_url = http_proxy_url.clone();
    settings.network.socks5_proxy_url = socks5_proxy_url.clone();
    settings.network.proxy_auth_enabled = request.proxy_auth_enabled && !clear_creds;
    settings.save_atomic(&paths.settings_file())?;

    // Persist non-secret metadata sidecar (noProxy + username; NEVER any password!)
    let meta = StoredProxyConfigMeta {
        http_proxy_url: http_proxy_url.clone(),
        socks5_proxy_url: socks5_proxy_url.clone(),
        no_proxy: no_proxy.clone(),
        proxy_auth_enabled: settings.network.proxy_auth_enabled,
        username: effective_username.clone(),
    };
    let meta_json = serde_json::to_string_pretty(&meta)? + "\n";
    write_bytes_atomic(&meta_path, meta_json.as_bytes())?;

    Ok(build_proxy_config_view(
        &http_proxy_url,
        &socks5_proxy_url,
        &no_proxy,
        settings.network.proxy_auth_enabled,
        &effective_username,
        has_stored_credentials,
    ))
}

/// Atomically encrypts and saves a Cloudflare Named Tunnel token under
/// `<DataDir>\secrets\tunnel-<profile_name>.dpapi` via Win32 DPAPI.
/// Never returns the plaintext token.
pub fn save_tunnel_token(
    data_dir: &Path,
    profile_name: &str,
    token: &str,
) -> MyEnvResult<SavedTunnelTokenInfo> {
    let valid_profile = validate_tunnel_profile_name(profile_name)?;
    let trimmed_token = token.trim();
    if trimmed_token.is_empty()
        || trimmed_token.contains('\0')
        || trimmed_token.contains('\r')
        || trimmed_token.contains('\n')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Cloudflare Tunnel token must be non-empty and must not contain newline or NUL characters",
        ));
    }
    if trimmed_token.len() > 8192 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Cloudflare Tunnel token exceeds maximum allowed size (8192 bytes)",
        ));
    }

    let path = tunnel_token_secret_path(data_dir, &valid_profile)?;
    validate_local_path_no_reparse(&path)?;

    let updated_at_utc = utc_now_rfc3339();
    let payload = StoredTunnelTokenPayload {
        profile_name: valid_profile.clone(),
        token: trimmed_token.to_string(),
        updated_at_utc: updated_at_utc.clone(),
    };
    let mut json_bytes = serde_json::to_vec(&payload)?;
    let protected = protect_user_bytes(&json_bytes, DPAPI_TUNNEL_TOKEN_ENTROPY);
    zeroize_slice(&mut json_bytes);
    let ciphertext = protected?;
    write_bytes_atomic(&path, &ciphertext)?;

    Ok(SavedTunnelTokenInfo {
        profile_name: valid_profile,
        stored_via_dpapi: cfg!(windows),
        updated_at_utc,
    })
}

/// Loads and decrypts a saved Cloudflare Named Tunnel token from `<DataDir>\secrets\tunnel-<profile_name>.dpapi`.
/// Intended exclusively for internal `TUNNEL_TOKEN` child-process environment injection.
pub fn load_tunnel_token(data_dir: &Path, profile_name: &str) -> MyEnvResult<String> {
    let valid_profile = validate_tunnel_profile_name(profile_name)?;
    let path = tunnel_token_secret_path(data_dir, &valid_profile)?;
    validate_local_path_no_reparse(&path)?;

    if !path.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Saved tunnel token profile '{valid_profile}' was not found"),
        )
        .with_hint("Save a Cloudflare Zero Trust tunnel token profile first before starting a named tunnel."));
    }

    let ciphertext = fs::read(&path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed reading DPAPI tunnel token {}", path.display()),
            e,
        )
    })?;
    let mut plaintext = unprotect_user_bytes(&ciphertext, DPAPI_TUNNEL_TOKEN_ENTROPY)?;
    let parsed = serde_json::from_slice::<StoredTunnelTokenPayload>(&plaintext);
    zeroize_slice(&mut plaintext);
    let payload = parsed?;
    Ok(payload.token.clone())
}

/// Deletes a saved Cloudflare Named Tunnel DPAPI token profile if present.
pub fn delete_tunnel_token(data_dir: &Path, profile_name: &str) -> MyEnvResult<bool> {
    let valid_profile = validate_tunnel_profile_name(profile_name)?;
    let path = tunnel_token_secret_path(data_dir, &valid_profile)?;
    validate_local_path_no_reparse(&path)?;
    if !path.is_file() {
        return Ok(false);
    }
    fs::remove_file(&path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed deleting DPAPI tunnel token {}", path.display()),
            e,
        )
    })?;
    Ok(true)
}

/// Lists all saved Cloudflare Named Tunnel DPAPI profile descriptors under `<DataDir>\secrets\`.
/// Never decrypts or exposes token material.
pub fn list_saved_tunnel_profiles(data_dir: &Path) -> MyEnvResult<Vec<SavedTunnelTokenInfo>> {
    let dir = secrets_dir(data_dir);
    validate_local_path_no_reparse(&dir)?;

    if !dir.is_dir() {
        return Ok(Vec::new());
    }

    let mut profiles = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed listing secrets directory {}", dir.display()),
            e,
        )
    })?;

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_file() || is_metadata_reparse_or_symlink(&meta) {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(slug) = file_name
            .strip_prefix("tunnel-")
            .and_then(|rest| rest.strip_suffix(".dpapi"))
        else {
            continue;
        };
        if validate_tunnel_profile_name(slug).is_err() {
            continue;
        }
        let updated_at_utc = meta
            .modified()
            .ok()
            .map(|st| DateTime::<Utc>::from(st).to_rfc3339())
            .unwrap_or_else(utc_now_rfc3339);

        profiles.push(SavedTunnelTokenInfo {
            profile_name: slug.to_string(),
            stored_via_dpapi: cfg!(windows),
            updated_at_utc,
        });
    }

    profiles.sort_by(|a, b| a.profile_name.cmp(&b.profile_name));
    Ok(profiles)
}

fn zeroize_slice(buf: &mut [u8]) {
    for byte in buf.iter_mut() {
        // SAFETY: `byte` is a valid mutable reference within `buf`.
        unsafe {
            std::ptr::write_volatile(byte, 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> MyEnvResult<()> {
    validate_local_path_no_reparse(path)?;
    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Secret target path has no parent directory: {}",
                path.display()
            ),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed creating secrets directory {}", parent.display()),
            e,
        )
    })?;
    validate_local_path_no_reparse(parent)?;
    crate::ssl::apply_owner_only_ntfs_dacl(parent)?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("secret.dpapi");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp secret file {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed atomically replacing secret file {}", path.display()),
            rename_err,
        ));
    }

    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("dpapi"))
    {
        crate::ssl::apply_owner_only_ntfs_dacl(path)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn dpapi_proxy_credentials_roundtrip_preserves_password_and_never_leaks_plaintext() {
        let dir =
            TempDirGuard(env::temp_dir().join(format!("myenv-proxy-dpapi-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        let req = SaveProxyConfigRequest {
            http_proxy_url: "http://proxy.corp.local:8080".to_string(),
            socks5_proxy_url: "socks5://127.0.0.1:1080".to_string(),
            no_proxy: "localhost,127.0.0.1,.test".to_string(),
            proxy_auth_enabled: true,
            username: Some("corp-dev".to_string()),
            password: Some("UltraSecretProxyPass!2026".to_string()),
            clear_credentials: Some(false),
        };

        let view = save_proxy_config(&dir.0, &req).expect("save_proxy_config should succeed");
        assert_eq!(view.http_proxy_url, "http://proxy.corp.local:8080");
        assert_eq!(view.socks5_proxy_url, "socks5://127.0.0.1:1080");
        assert_eq!(view.no_proxy, "localhost,127.0.0.1,.test");
        assert!(view.proxy_auth_enabled);
        assert_eq!(view.username, "corp-dev");
        assert!(view.has_stored_credentials);
        assert!(view.stored_via_dpapi);

        // PowerShell snippet MUST use <YOUR_PROXY_PASSWORD> placeholder and NEVER plaintext password
        assert!(view.powershell_snippet.contains(PROXY_PASSWORD_PLACEHOLDER));
        assert!(!view
            .powershell_snippet
            .contains("UltraSecretProxyPass!2026"));
        assert!(view
            .powershell_snippet
            .contains("http://corp-dev:<YOUR_PROXY_PASSWORD>@proxy.corp.local:8080"));

        // Neither settings.json, proxy-config.json, nor proxy-auth.dpapi may contain plaintext password!
        let settings_raw = fs::read_to_string(dir.0.join("settings.json")).unwrap();
        let meta_raw = fs::read_to_string(proxy_config_meta_path(&dir.0)).unwrap();
        let dpapi_raw = fs::read(proxy_auth_secret_path(&dir.0)).unwrap();
        assert!(!settings_raw.contains("UltraSecretProxyPass!2026"));
        assert!(!meta_raw.contains("UltraSecretProxyPass!2026"));
        assert!(
            !dpapi_raw
                .windows("UltraSecretProxyPass!2026".len())
                .any(|w| w == b"UltraSecretProxyPass!2026"),
            "DPAPI blob on disk must never contain plaintext password"
        );

        // Decrypt roundtrip verifies credentials
        let loaded_creds = load_proxy_credentials(&dir.0)
            .unwrap()
            .expect("DPAPI credentials should exist");
        assert_eq!(loaded_creds.username, "corp-dev");
        assert_eq!(loaded_creds.password, "UltraSecretProxyPass!2026");
        assert!(!format!("{loaded_creds:?}").contains("UltraSecretProxyPass!2026"));

        // Updating config with password=None and clearCredentials=false MUST preserve DPAPI password
        let req2 = SaveProxyConfigRequest {
            http_proxy_url: "https://proxy.corp.local:8443".to_string(),
            socks5_proxy_url: String::new(),
            no_proxy: "localhost,.test".to_string(),
            proxy_auth_enabled: true,
            username: Some("corp-dev-2".to_string()),
            password: None,
            clear_credentials: Some(false),
        };
        let view2 = save_proxy_config(&dir.0, &req2).unwrap();
        assert!(view2.has_stored_credentials);
        assert_eq!(view2.username, "corp-dev-2");
        let preserved = load_proxy_credentials(&dir.0).unwrap().unwrap();
        assert_eq!(preserved.username, "corp-dev-2");
        assert_eq!(preserved.password, "UltraSecretProxyPass!2026");

        // Clearing credentials removes the DPAPI blob cleanly
        let req_clear = SaveProxyConfigRequest {
            http_proxy_url: "https://proxy.corp.local:8443".to_string(),
            socks5_proxy_url: String::new(),
            no_proxy: "localhost,.test".to_string(),
            proxy_auth_enabled: false,
            username: None,
            password: None,
            clear_credentials: Some(true),
        };
        let view_clear = save_proxy_config(&dir.0, &req_clear).unwrap();
        assert!(!view_clear.has_stored_credentials);
        assert!(!proxy_auth_secret_path(&dir.0).exists());
        assert!(load_proxy_credentials(&dir.0).unwrap().is_none());
    }

    #[test]
    fn proxy_url_validator_blocks_embedded_credentials_and_bad_schemes() {
        assert_eq!(
            validate_proxy_url("http://user:pass@proxy.local:8080", true, false)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            validate_proxy_url("socks5://127.0.0.1:1080", true, false)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            validate_proxy_url("http://127.0.0.1:8080", false, true)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            validate_proxy_url("http://proxy.local:8080;whoami", true, false)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        assert_eq!(
            validate_proxy_url("https://proxy.local:8443", true, false).unwrap(),
            "https://proxy.local:8443"
        );
        assert_eq!(
            validate_proxy_url("socks5://127.0.0.1:1080", false, true).unwrap(),
            "socks5://127.0.0.1:1080"
        );
    }

    #[test]
    fn dpapi_tunnel_token_roundtrip_domain_separation_and_slug_validation() {
        let dir =
            TempDirGuard(env::temp_dir().join(format!("myenv-tunnel-dpapi-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        let token = "eyJhIjoiMTIzNDU2Nzg5MCIsInQiOiJhYmNkZWYtMTIzNCIsInMiOiJzZWNyZXQtdG9rZW4ifQ==";
        let info = save_tunnel_token(&dir.0, "staging_api-1", token).unwrap();
        assert_eq!(info.profile_name, "staging_api-1");
        assert!(info.stored_via_dpapi);

        let disk_bytes =
            fs::read(tunnel_token_secret_path(&dir.0, "staging_api-1").unwrap()).unwrap();
        assert!(
            !disk_bytes
                .windows(token.len())
                .any(|w| w == token.as_bytes()),
            "DPAPI tunnel blob must not contain plaintext token"
        );

        // Domain separation: tunnel token blob cannot be decrypted with proxy auth entropy
        assert!(unprotect_user_bytes(&disk_bytes, DPAPI_PROXY_AUTH_ENTROPY).is_err());

        let loaded = load_tunnel_token(&dir.0, "staging_api-1").unwrap();
        assert_eq!(loaded, token);

        let profiles = list_saved_tunnel_profiles(&dir.0).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].profile_name, "staging_api-1");

        // Invalid profile slugs rejected
        for bad_slug in [
            "",
            "../evil",
            "a/b",
            "my profile",
            "CON",
            "a.b",
            &"x".repeat(65),
        ] {
            assert_eq!(
                validate_tunnel_profile_name(bad_slug).unwrap_err().code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected rejection for slug '{bad_slug}'"
            );
        }

        assert!(delete_tunnel_token(&dir.0, "staging_api-1").unwrap());
        assert!(list_saved_tunnel_profiles(&dir.0).unwrap().is_empty());
    }
}
