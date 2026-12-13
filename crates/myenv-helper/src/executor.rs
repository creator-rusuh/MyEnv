use crate::acl::{validate_hosts_entries, validate_windows_service_name, AllowedRootsAcl};
use crate::process_guard::{kill_process_verified_live, verify_kill_target_live};
use crate::protocol::{HelperRpcCommand, RpcResponse, PROTOCOL_VERSION};
use crate::win_security::reject_reparse_points_in_ancestry;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::hosts::{apply_managed_hosts_atomic, ManagedHostEntry};
use myenv_core::ssl::verify_x509_ca_certificate_der;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

/// Strict upper bound on Root CA certificate file size (64 KiB) to prevent memory DoS.
pub const MAX_ROOT_CA_CERT_BYTES: usize = 65_536;

/// Runtime execution boundaries for [`HelperExecutor`].
///
/// Unit and integration tests construct this with a temp `hosts_path`, temp `allowed_roots`,
/// and `allow_live_os_mutations: false` so real validation runs without ever mutating the
/// host OS `hosts` file, Windows Root store, or Windows services.
#[derive(Debug, Clone)]
pub struct HelperExecutionConfig {
    pub hosts_path: PathBuf,
    pub allowed_roots: AllowedRootsAcl,
    pub expected_sid: String,
    pub allow_live_os_mutations: bool,
}

impl HelperExecutionConfig {
    pub fn new(
        hosts_path: PathBuf,
        allowed_roots: AllowedRootsAcl,
        expected_sid: impl Into<String>,
        allow_live_os_mutations: bool,
    ) -> Self {
        Self {
            hosts_path,
            allowed_roots,
            expected_sid: expected_sid.into(),
            allow_live_os_mutations,
        }
    }

    /// Convenience constructor for isolated tests (`allow_live_os_mutations = false`).
    pub fn for_test(
        hosts_path: PathBuf,
        allowed_roots: AllowedRootsAcl,
        expected_sid: impl Into<String>,
    ) -> Self {
        Self::new(hosts_path, allowed_roots, expected_sid, false)
    }
}

/// Strictly allowlisted RPC dispatcher for `myenv.exe --helper` (`ARCHITECTURE.md §3.3`).
/// Arbitrary command execution and arbitrary filesystem writes are structurally absent.
#[derive(Debug, Clone)]
pub struct HelperExecutor {
    config: HelperExecutionConfig,
}

impl HelperExecutor {
    pub fn new(config: HelperExecutionConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &HelperExecutionConfig {
        &self.config
    }

    /// Dispatches a verified [`HelperRpcCommand`] and wraps the result in an [`RpcResponse`].
    pub fn execute(&self, command: &HelperRpcCommand, peer_sid: &str) -> RpcResponse {
        match self.execute_result(command, peer_sid) {
            Ok(data) => RpcResponse::success(data),
            Err(err) => RpcResponse::failure(err),
        }
    }

    /// Dispatches a verified [`HelperRpcCommand`], enforcing peer SID, Allowed-Roots ACL,
    /// reparse-point checks, SHA-256 verification, and PID 4 protection.
    pub fn execute_result(&self, command: &HelperRpcCommand, peer_sid: &str) -> MyEnvResult<Value> {
        if peer_sid != self.config.expected_sid {
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "Helper executor rejected mismatched peer SID",
            ));
        }

        match command {
            HelperRpcCommand::Ping => Ok(json!({
                "pong": true,
                "protocolVersion": PROTOCOL_VERSION,
                "peerSid": peer_sid,
            })),

            HelperRpcCommand::WriteHostsBlock { entries } => {
                validate_hosts_entries(entries)?;
                self.config
                    .allowed_roots
                    .validate_hosts_file_path(&self.config.hosts_path)?;
                reject_reparse_points_in_ancestry(&self.config.hosts_path)?;

                if !self.config.allow_live_os_mutations
                    && is_system_windows_hosts_path(&self.config.hosts_path)
                {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrHelperRequired,
                        "Refusing to mutate system Windows hosts file while live OS mutations are disabled",
                    ));
                }

                let managed: Vec<ManagedHostEntry> = entries
                    .iter()
                    .map(|e| ManagedHostEntry::new(e.ip.clone(), e.hostname.clone()))
                    .collect();
                let doc = apply_managed_hosts_atomic(&self.config.hosts_path, &managed)?;
                Ok(json!({
                    "hostsPath": self.config.hosts_path,
                    "managedCount": doc.managed_entries.len(),
                    "customCount": doc.custom_entries.len(),
                    "rawLineCount": doc.raw_line_count,
                }))
            }

            HelperRpcCommand::InstallRootCa {
                cert_path,
                expected_sha256,
            } => self.handle_install_root_ca(cert_path, expected_sha256),

            HelperRpcCommand::CheckRootCa { thumbprint_sha256 } => {
                let normalized = validate_sha256_hex(thumbprint_sha256)?;
                let (installed, store) = check_windows_root_store_readonly(&normalized);
                Ok(json!({
                    "installed": installed,
                    "store": store,
                    "thumbprintSha256": normalized.to_ascii_uppercase(),
                }))
            }

            HelperRpcCommand::RemoveRootCa { thumbprint_sha256 } => {
                let _ = validate_sha256_hex(thumbprint_sha256)?;
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    "RemoveRootCa live CryptoAPI store mutation is scheduled for Phase 2",
                ))
            }

            HelperRpcCommand::KillProcessVerified { target } => {
                if !self.config.allow_live_os_mutations {
                    let observed = verify_kill_target_live(target)?;
                    return Ok(json!({
                        "terminated": false,
                        "dryRun": true,
                        "process": observed,
                    }));
                }
                let observed = kill_process_verified_live(target)?;
                Ok(json!({
                    "terminated": true,
                    "process": observed,
                }))
            }

            HelperRpcCommand::StopWindowsServiceVerified { service_name } => {
                validate_windows_service_name(service_name)?;
                if !self.config.allow_live_os_mutations {
                    return Ok(json!({
                        "stopped": false,
                        "dryRun": true,
                        "serviceName": service_name,
                    }));
                }
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    format!(
                        "Live Windows SCM stop for allowlisted service '{service_name}' is scheduled for Phase 2"
                    ),
                ))
            }

            HelperRpcCommand::ConfigureNicDns {
                interface_alias,
                dns_server,
            } => {
                validate_interface_alias(interface_alias)?;
                validate_loopback_dns_server(dns_server)?;
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    "ConfigureNicDns live Windows NIC mutation is scheduled for Phase 2",
                ))
            }

            HelperRpcCommand::RestoreNicDns { interface_alias } => {
                validate_interface_alias(interface_alias)?;
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    "RestoreNicDns live Windows NIC restore is scheduled for Phase 2",
                ))
            }

            HelperRpcCommand::SyncPathEnv { env_dir } => {
                self.config
                    .allowed_roots
                    .validate_env_junction_dir(env_dir)?;
                reject_reparse_points_in_ancestry(env_dir)?;
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    "SyncPathEnv live Registry PATH broadcast is scheduled for Phase 2",
                ))
            }

            HelperRpcCommand::InstallShellHooks { scope } => {
                validate_shell_hook_scope(scope)?;
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    "InstallShellHooks live shell policy configuration is scheduled for Phase 2",
                ))
            }

            HelperRpcCommand::ListPortOwners => Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "ListPortOwners live TCP/UDP table inspection is scheduled for Phase 2",
            )),

            HelperRpcCommand::GetHttpSysOwners => Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                "GetHttpSysOwners live HTTP.sys URL ACL inspection is scheduled for Phase 2",
            )),

            HelperRpcCommand::FlushDns => {
                if !self.config.allow_live_os_mutations {
                    return Ok(json!({
                        "flushed": false,
                        "dryRun": true,
                    }));
                }
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    "FlushDns live DnsFlushResolverCache wiring is scheduled for Phase 2",
                ))
            }

            HelperRpcCommand::SetAutostart { enabled, exe_path } => {
                self.config.allowed_roots.validate_managed_path(exe_path)?;
                reject_reparse_points_in_ancestry(exe_path)?;
                let is_myenv_exe = exe_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case("myenv.exe"))
                    .unwrap_or(false);
                if !is_myenv_exe {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Autostart target '{}' must point strictly to myenv.exe",
                            exe_path.display()
                        ),
                    ));
                }
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    format!(
                        "SetAutostart (enabled={enabled}) live Task Scheduler wiring is scheduled for Phase 2"
                    ),
                ))
            }

            HelperRpcCommand::UninstallHelper { instance_id } => {
                validate_instance_id(instance_id)?;
                Err(MyEnvError::new(
                    ErrorCode::ErrHelperRequired,
                    format!(
                        "UninstallHelper ('{instance_id}') live Task Scheduler removal is scheduled for Phase 2"
                    ),
                ))
            }
        }
    }

    fn handle_install_root_ca(
        &self,
        cert_path: &Path,
        expected_sha256: &str,
    ) -> MyEnvResult<Value> {
        self.config.allowed_roots.validate_root_ca_path(cert_path)?;
        self.config.allowed_roots.validate_path(cert_path)?;
        reject_reparse_points_in_ancestry(cert_path)?;

        if !cert_path.is_file() {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Root CA certificate file not found: {}",
                    cert_path.display()
                ),
            ));
        }

        let meta = fs::metadata(cert_path).map_err(|e| {
            MyEnvError::from_io(
                format!(
                    "Failed inspecting Root CA certificate metadata {}",
                    cert_path.display()
                ),
                e,
            )
        })?;
        if meta.len() > MAX_ROOT_CA_CERT_BYTES as u64 {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Root CA certificate '{}' exceeds maximum allowed size of {} bytes",
                    cert_path.display(),
                    MAX_ROOT_CA_CERT_BYTES
                ),
            ));
        }

        let raw_bytes = fs::read(cert_path).map_err(|e| {
            MyEnvError::from_io(
                format!("Failed reading Root CA certificate {}", cert_path.display()),
                e,
            )
        })?;
        if raw_bytes.is_empty() || raw_bytes.len() > MAX_ROOT_CA_CERT_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Root CA certificate '{}' size ({} bytes) is out of allowed bounds (1..={})",
                    cert_path.display(),
                    raw_bytes.len(),
                    MAX_ROOT_CA_CERT_BYTES
                ),
            ));
        }

        // Parse & verify valid single X.509 CA certificate (`BasicConstraints CA=TRUE`) BEFORE
        // checksum comparison so invalid/unparsed blobs never act as a SHA-256 hash oracle.
        let pem_der = extract_single_pem_cert_der(&raw_bytes);
        let der_bytes: &[u8] = if let Some(ref der) = pem_der {
            der.as_slice()
        } else if raw_bytes.windows(10).any(|w| w == b"-----BEGIN") {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Root CA certificate '{}' is not a valid single PEM CERTIFICATE block",
                    cert_path.display()
                ),
            ));
        } else {
            raw_bytes.as_slice()
        };

        verify_x509_ca_certificate_der(der_bytes)?;

        let actual_file_sha256 = hex::encode(Sha256::digest(&raw_bytes));
        let actual_der_sha256 = hex::encode(Sha256::digest(der_bytes));

        let expected_trimmed = expected_sha256.trim();
        let expected_is_hex64 =
            expected_trimmed.len() == 64 && expected_trimmed.bytes().all(|b| b.is_ascii_hexdigit());
        let matches_file =
            expected_is_hex64 && expected_trimmed.eq_ignore_ascii_case(&actual_file_sha256);
        let matches_der =
            expected_is_hex64 && expected_trimmed.eq_ignore_ascii_case(&actual_der_sha256);

        if !matches_file && !matches_der {
            return Err(MyEnvError::new(
                ErrorCode::ErrChecksumMismatch,
                format!(
                    "Root CA SHA-256 mismatch for '{}': expected '{}', actual DER '{}'",
                    cert_path.display(),
                    expected_trimmed,
                    actual_der_sha256
                ),
            )
            .with_detail("expected", Value::String(expected_trimmed.to_string()))
            .with_detail("actual_der_sha256", Value::String(actual_der_sha256)));
        }

        let matched_sha256 = if matches_der {
            actual_der_sha256
        } else {
            actual_file_sha256
        };

        if !self.config.allow_live_os_mutations {
            return Ok(json!({
                "installed": false,
                "dryRun": true,
                "certPath": cert_path,
                "sha256": matched_sha256.to_ascii_uppercase(),
            }));
        }

        install_der_cert_into_windows_root(der_bytes)?;
        Ok(json!({
            "installed": true,
            "store": "LocalMachine\\Root",
            "certPath": cert_path,
            "sha256": matched_sha256.to_ascii_uppercase(),
        }))
    }
}

fn is_system_windows_hosts_path(path: &Path) -> bool {
    let normalized = path
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    normalized == r"c:\windows\system32\drivers\etc\hosts"
}

fn validate_sha256_hex(raw: &str) -> MyEnvResult<String> {
    let trimmed = raw.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Expected 64-character SHA-256 hex thumbprint, got '{trimmed}'"),
        ));
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn validate_interface_alias(alias: &str) -> MyEnvResult<()> {
    let trimmed = alias.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.chars().any(|c| {
            c.is_control() || matches!(c, '&' | '|' | ';' | '>' | '<' | '$' | '`' | '"' | '\'')
        })
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid Windows network interface alias: '{alias}'"),
        ));
    }
    Ok(())
}

fn validate_loopback_dns_server(dns_server: &str) -> MyEnvResult<()> {
    let ip: IpAddr = dns_server.trim().parse().map_err(|_| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid DNS server IP address: '{dns_server}'"),
        )
    })?;
    if !ip.is_loopback() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Local DNS server must be a loopback address (127.0.0.1 or ::1), got '{ip}'"),
        ));
    }
    Ok(())
}

fn validate_shell_hook_scope(scope: &str) -> MyEnvResult<()> {
    const ALLOWED_SCOPES: &[&str] = &["current_user", "powershell", "pwsh", "git_bash"];
    if ALLOWED_SCOPES.contains(&scope) {
        Ok(())
    } else {
        Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Unsupported shell hook scope '{scope}'"),
        ))
    }
}

fn validate_instance_id(instance_id: &str) -> MyEnvResult<()> {
    if instance_id.is_empty()
        || instance_id.len() > 64
        || !instance_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid helper instance ID '{instance_id}'"),
        ));
    }
    Ok(())
}

/// Extracts DER bytes from a single `-----BEGIN CERTIFICATE-----` PEM block without extra crates.
fn extract_single_pem_cert_der(raw: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(raw).ok()?;
    let begin = "-----BEGIN CERTIFICATE-----";
    let end = "-----END CERTIFICATE-----";
    let start_idx = text.find(begin)?;
    let after_begin = &text[start_idx + begin.len()..];
    let end_idx = after_begin.find(end)?;
    // Reject multi-cert bundles for Root CA installation.
    if after_begin[end_idx + end.len()..].contains(begin) {
        return None;
    }
    let b64_body = &after_begin[..end_idx];
    decode_base64_standard(b64_body)
}

fn decode_base64_standard(input: &str) -> Option<Vec<u8>> {
    let mut vals: Vec<u8> = Vec::with_capacity(input.len());
    let mut pad = 0usize;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            pad += 1;
            vals.push(0);
            continue;
        }
        if pad > 0 {
            return None;
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        vals.push(v);
    }
    if vals.is_empty() || !vals.len().is_multiple_of(4) || pad > 2 {
        return None;
    }

    let mut out = Vec::with_capacity((vals.len() / 4) * 3);
    for chunk in vals.as_chunks::<4>().0 {
        let triple = ((chunk[0] as u32) << 18)
            | ((chunk[1] as u32) << 12)
            | ((chunk[2] as u32) << 6)
            | (chunk[3] as u32);
        out.push(((triple >> 16) & 0xFF) as u8);
        out.push(((triple >> 8) & 0xFF) as u8);
        out.push((triple & 0xFF) as u8);
    }
    for _ in 0..pad {
        out.pop();
    }
    Some(out)
}

#[cfg(windows)]
mod win_cert {
    use super::*;
    use std::ffi::c_void;
    use std::ptr;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::Security::Cryptography::{
        CertAddEncodedCertificateToStore, CertCloseStore, CertEnumCertificatesInStore,
        CertFreeCertificateContext, CertOpenStore, CERT_CONTEXT, CERT_STORE_ADD_REPLACE_EXISTING,
        CERT_STORE_OPEN_EXISTING_FLAG, CERT_STORE_PROV_SYSTEM_W, CERT_STORE_READONLY_FLAG,
        CERT_SYSTEM_STORE_CURRENT_USER, CERT_SYSTEM_STORE_LOCAL_MACHINE, HCERTSTORE,
        PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
    };

    struct CertStoreGuard(HCERTSTORE);

    impl Drop for CertStoreGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is an exclusively owned `HCERTSTORE`.
                unsafe {
                    CertCloseStore(self.0, 0);
                }
                self.0 = ptr::null_mut();
            }
        }
    }

    struct CertContextGuard(*const CERT_CONTEXT);

    impl CertContextGuard {
        fn advance(&mut self, store: HCERTSTORE) -> bool {
            let prev = std::mem::replace(&mut self.0, ptr::null());
            // SAFETY: `CertEnumCertificatesInStore` frees `prev` when advancing.
            self.0 = unsafe { CertEnumCertificatesInStore(store, prev) };
            !self.0.is_null()
        }

        fn as_ref(&self) -> Option<&CERT_CONTEXT> {
            if self.0.is_null() {
                None
            } else {
                // SAFETY: `self.0` is a valid non-null certificate context owned by this guard.
                Some(unsafe { &*self.0 })
            }
        }
    }

    impl Drop for CertContextGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is an unconsumed certificate context requiring free.
                unsafe {
                    CertFreeCertificateContext(self.0);
                }
                self.0 = ptr::null();
            }
        }
    }

    pub(super) fn check_windows_root_store_readonly(
        expected_sha256: &str,
    ) -> (bool, Option<&'static str>) {
        let store_name: Vec<u16> = "ROOT\0".encode_utf16().collect();
        let stores = [
            ("LocalMachine\\Root", CERT_SYSTEM_STORE_LOCAL_MACHINE),
            ("CurrentUser\\Root", CERT_SYSTEM_STORE_CURRENT_USER),
        ];

        for (label, location_flag) in stores {
            let flags = location_flag | CERT_STORE_READONLY_FLAG | CERT_STORE_OPEN_EXISTING_FLAG;
            // SAFETY: Strictly read-only CryptoAPI store open with null-terminated UTF-16 "ROOT".
            let raw_store = unsafe {
                CertOpenStore(
                    CERT_STORE_PROV_SYSTEM_W,
                    0,
                    0,
                    flags,
                    store_name.as_ptr().cast::<c_void>(),
                )
            };
            if raw_store.is_null() {
                continue;
            }
            let store = CertStoreGuard(raw_store);
            let mut ctx = CertContextGuard(ptr::null());

            while ctx.advance(store.0) {
                let Some(cert_ref) = ctx.as_ref() else {
                    continue;
                };
                if !cert_ref.pbCertEncoded.is_null() && cert_ref.cbCertEncoded > 0 {
                    let der = unsafe {
                        std::slice::from_raw_parts(
                            cert_ref.pbCertEncoded,
                            cert_ref.cbCertEncoded as usize,
                        )
                    };
                    let fp = hex::encode(Sha256::digest(der));
                    if fp.eq_ignore_ascii_case(expected_sha256) {
                        return (true, Some(label));
                    }
                }
            }
        }

        (false, None)
    }

    pub(super) fn install_der_cert_into_windows_root(der_bytes: &[u8]) -> MyEnvResult<()> {
        let len = u32::try_from(der_bytes.len()).map_err(|_| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Certificate DER payload exceeds u32::MAX bytes",
            )
        })?;

        let store_name: Vec<u16> = "ROOT\0".encode_utf16().collect();
        let flags = CERT_SYSTEM_STORE_LOCAL_MACHINE | CERT_STORE_OPEN_EXISTING_FLAG;
        // SAFETY: Opens LocalMachine\Root store for certificate installation (requires elevation).
        let raw_store = unsafe {
            CertOpenStore(
                CERT_STORE_PROV_SYSTEM_W,
                0,
                0,
                flags,
                store_name.as_ptr().cast::<c_void>(),
            )
        };
        if raw_store.is_null() {
            let err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("CertOpenStore(LocalMachine\\Root) failed (Win32 error {err})"),
            )
            .with_detail("win32_error", Value::from(err)));
        }
        let store = CertStoreGuard(raw_store);

        // SAFETY: `der_bytes` is a valid byte slice of length `len`, `store` is open and RAII-guarded.
        let ok = unsafe {
            CertAddEncodedCertificateToStore(
                store.0,
                X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
                der_bytes.as_ptr(),
                len,
                CERT_STORE_ADD_REPLACE_EXISTING,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            let add_err = unsafe { GetLastError() };
            return Err(MyEnvError::new(
                ErrorCode::ErrHelperRequired,
                format!("CertAddEncodedCertificateToStore failed (Win32 error {add_err})"),
            )
            .with_detail("win32_error", Value::from(add_err)));
        }
        Ok(())
    }
}

#[cfg(windows)]
use win_cert::{check_windows_root_store_readonly, install_der_cert_into_windows_root};

#[cfg(not(windows))]
fn check_windows_root_store_readonly(_expected_sha256: &str) -> (bool, Option<&'static str>) {
    (false, None)
}

#[cfg(not(windows))]
fn install_der_cert_into_windows_root(_der_bytes: &[u8]) -> MyEnvResult<()> {
    Err(MyEnvError::new(
        ErrorCode::ErrHelperRequired,
        "Windows Root CA store installation is only available on Windows",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::HostsEntry;
    use myenv_core::new_uuid_v4;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn make_test_executor() -> (TempDirGuard, HelperExecutor, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("myenv-exec-test-{}", new_uuid_v4()));
        let data_dir = root.join("DataDir");
        let helper_dir = root.join("Helper");
        let hosts_path = root.join("hosts");
        fs::create_dir_all(data_dir.join("certs").join("ca")).unwrap();
        fs::create_dir_all(&helper_dir).unwrap();
        fs::write(&hosts_path, "# custom\r\n127.0.0.1 localhost\r\n").unwrap();

        let acl = AllowedRootsAcl::new(hosts_path.clone(), data_dir.clone(), helper_dir);
        let cfg = HelperExecutionConfig::for_test(
            hosts_path.clone(),
            acl,
            "S-1-5-21-1001-2002-3003-1001",
        );
        (
            TempDirGuard(root),
            HelperExecutor::new(cfg),
            hosts_path,
            data_dir,
        )
    }

    #[test]
    fn install_root_ca_enforces_acl_x509_ca_size_cap_and_rejects_sha256_mismatch() {
        let (_dir, exec, _hosts, data_dir) = make_test_executor();
        let sid = "S-1-5-21-1001-2002-3003-1001";
        let certs_dir = data_dir.join("certs");
        let ssl_mgr = myenv_core::ssl::SslManager::new();

        // Generate a real ECDSA P-256 Root CA with BasicConstraints CA=TRUE
        let root_ca = ssl_mgr.ensure_root_ca(&certs_dir).unwrap();
        let ca_file = root_ca.cert_path.clone();
        let good_sha = root_ca.sha256_thumbprint.clone();

        // 1. Mismatched SHA-256 on valid CA rejected with ERR_CHECKSUM_MISMATCH
        let bad_resp = exec.execute(
            &HelperRpcCommand::InstallRootCa {
                cert_path: ca_file.clone(),
                expected_sha256: "0".repeat(64),
            },
            sid,
        );
        assert!(!bad_resp.ok);
        assert_eq!(
            bad_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrChecksumMismatch
        );

        // 2. Outside Allowed-Roots rejected with ERR_PATH_OUTSIDE_ALLOWLIST
        let outside_resp = exec.execute(
            &HelperRpcCommand::InstallRootCa {
                cert_path: PathBuf::from(r"C:\Windows\System32\evil.crt"),
                expected_sha256: good_sha.clone(),
            },
            sid,
        );
        assert!(!outside_resp.ok);
        assert_eq!(
            outside_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrPathOutsideAllowlist
        );

        // 3. Valid CA cert + exact SHA-256 succeeds in dry-run test mode (never touches Windows Root store)
        let ok_resp = exec.execute(
            &HelperRpcCommand::InstallRootCa {
                cert_path: ca_file,
                expected_sha256: good_sha,
            },
            sid,
        );
        assert!(
            ok_resp.ok,
            "Expected dry-run InstallRootCa success: {ok_resp:?}"
        );
        assert_eq!(ok_resp.data.as_ref().unwrap()["dryRun"], true);

        // 4. Arbitrary unparsed blob rejected with ErrConfigSyntaxInvalid and NO actual_file_sha256 echo
        let bogus_file = data_dir.join("certs").join("ca").join("bogus.crt");
        fs::write(&bogus_file, b"TEST-ROOT-CA-BYTES").unwrap();
        let bogus_resp = exec.execute(
            &HelperRpcCommand::InstallRootCa {
                cert_path: bogus_file,
                expected_sha256: "0".repeat(64),
            },
            sid,
        );
        assert!(!bogus_resp.ok);
        let bogus_err = bogus_resp.error.as_ref().unwrap();
        assert_eq!(bogus_err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(
            bogus_err
                .details
                .as_ref()
                .is_none_or(|d| !d.contains_key("actual_file_sha256")),
            "Invalid blob must not echo actual_file_sha256"
        );

        // 5. Non-CA leaf certificate copied into ca dir MUST be rejected (BasicConstraints CA=TRUE required)
        let leaf = ssl_mgr
            .issue_site_cert(&certs_dir, "leaf.test", &[])
            .unwrap();
        let fake_ca = data_dir.join("certs").join("ca").join("leaf-as-ca.crt");
        fs::copy(&leaf.cert_path, &fake_ca).unwrap();
        let leaf_resp = exec.execute(
            &HelperRpcCommand::InstallRootCa {
                cert_path: fake_ca,
                expected_sha256: leaf.sha256_thumbprint,
            },
            sid,
        );
        assert!(!leaf_resp.ok);
        assert_eq!(
            leaf_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        // 6. Oversized file (> 65_536 bytes) rejected before parsing
        let huge_file = data_dir.join("certs").join("ca").join("huge.crt");
        fs::write(&huge_file, vec![b'A'; MAX_ROOT_CA_CERT_BYTES + 1]).unwrap();
        let huge_resp = exec.execute(
            &HelperRpcCommand::InstallRootCa {
                cert_path: huge_file,
                expected_sha256: "0".repeat(64),
            },
            sid,
        );
        assert!(!huge_resp.ok);
        assert_eq!(
            huge_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
    }

    #[test]
    fn kill_process_verified_respects_dry_run_mode_while_enforcing_validation() {
        let (_dir, exec, _hosts, _data_dir) = make_test_executor();
        let sid = "S-1-5-21-1001-2002-3003-1001";
        let self_pid = std::process::id();
        let observed = crate::process_guard::inspect_live_process(self_pid).unwrap();

        // Dry-run mode (`allow_live_os_mutations == false`) validates self without terminating
        let dry_resp = exec.execute(
            &HelperRpcCommand::KillProcessVerified {
                target: crate::process_guard::KillTarget {
                    pid: self_pid,
                    expected_start_time_ns: observed.actual_start_time_ns,
                    expected_exe_name: observed.actual_exe_name,
                },
            },
            sid,
        );
        assert!(
            dry_resp.ok,
            "Expected dry-run kill validation to pass: {dry_resp:?}"
        );
        assert_eq!(dry_resp.data.as_ref().unwrap()["dryRun"], true);
        assert_eq!(dry_resp.data.as_ref().unwrap()["terminated"], false);

        // PID 4 is STILL rejected in dry-run mode
        let pid4_resp = exec.execute(
            &HelperRpcCommand::KillProcessVerified {
                target: crate::process_guard::KillTarget {
                    pid: 4,
                    expected_start_time_ns: 1_000_000,
                    expected_exe_name: "httpd.exe".to_string(),
                },
            },
            sid,
        );
        assert!(!pid4_resp.ok);
        assert_eq!(
            pid4_resp.error.as_ref().unwrap().code,
            ErrorCode::ErrPid4SystemProtected
        );
    }

    #[test]
    fn check_root_ca_runs_readonly_and_stop_service_validates_allowlist() {
        let (_dir, exec, _hosts, _data_dir) = make_test_executor();
        let sid = "S-1-5-21-1001-2002-3003-1001";

        // Read-only CheckRootCa with bogus thumbprint returns installed=false cleanly
        let check = exec.execute(
            &HelperRpcCommand::CheckRootCa {
                thumbprint_sha256: "f".repeat(64),
            },
            sid,
        );
        assert!(check.ok);
        assert_eq!(check.data.as_ref().unwrap()["installed"], false);

        // StopWindowsServiceVerified blocks non-allowlisted service
        let blocked = exec.execute(
            &HelperRpcCommand::StopWindowsServiceVerified {
                service_name: "WinDefend".to_string(),
            },
            sid,
        );
        assert!(!blocked.ok);
        assert_eq!(
            blocked.error.as_ref().unwrap().code,
            ErrorCode::ErrPathOutsideAllowlist
        );

        // StopWindowsServiceVerified allows allowlisted W3SVC in dry-run mode
        let allowed = exec.execute(
            &HelperRpcCommand::StopWindowsServiceVerified {
                service_name: "W3SVC".to_string(),
            },
            sid,
        );
        assert!(allowed.ok);
        assert_eq!(allowed.data.as_ref().unwrap()["dryRun"], true);
    }

    #[test]
    fn write_hosts_block_updates_temp_hosts_and_rejects_crlf() {
        let (_dir, exec, hosts_path, _data_dir) = make_test_executor();
        let sid = "S-1-5-21-1001-2002-3003-1001";

        let ok = exec.execute(
            &HelperRpcCommand::WriteHostsBlock {
                entries: vec![HostsEntry {
                    ip: "127.0.0.1".to_string(),
                    hostname: "shop.test".to_string(),
                }],
            },
            sid,
        );
        assert!(ok.ok);
        let written = fs::read_to_string(&hosts_path).unwrap();
        assert!(written.contains("127.0.0.1 localhost"));
        assert!(written.contains("127.0.0.1 shop.test"));

        let bad = exec.execute(
            &HelperRpcCommand::WriteHostsBlock {
                entries: vec![HostsEntry {
                    ip: "127.0.0.1".to_string(),
                    hostname: "evil.test\r\n127.0.0.1 injected.com".to_string(),
                }],
            },
            sid,
        );
        assert!(!bad.ok);
        assert_eq!(
            bad.error.as_ref().unwrap().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
    }
}
