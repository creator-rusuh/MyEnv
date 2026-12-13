use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::paths::{is_metadata_reparse_or_symlink, validate_local_path_no_reparse};
use crate::{new_uuid_v4, utc_now_rfc3339};
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose,
    Ia5String, IsCa, KeyIdMethod, KeyPair, KeyUsagePurpose, SanType, PKCS_ECDSA_P256_SHA256,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

/// Canonical Common Name for MyEnv's persistent local Root CA.
pub const ROOT_CA_COMMON_NAME: &str = "MyEnv Local Development Root CA";
pub const ROOT_CA_ORGANIZATION: &str = "MyEnv Local Development";
pub const ROOT_CA_CERT_FILENAME: &str = "MyEnv-Root-CA.crt";
pub const ROOT_CA_KEY_FILENAME: &str = "MyEnv-Root-CA.key";

const ROOT_CA_VALIDITY_DAYS: i64 = 3650; // 10 years
const LEAF_CERT_VALIDITY_DAYS: i64 = 397; // Modern browser-compliant leaf validity
/// Leaf certificates within this window are flagged `isExpiringSoon = true`.
pub const CERT_EXPIRING_SOON_DAYS: i64 = 30;

/// Metadata describing MyEnv's persistent local Root CA certificate and key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootCaInfo {
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
    pub sha256_thumbprint: String,
    pub subject_cn: String,
    pub not_after_utc: String,
}

/// Metadata describing an issued local HTTPS leaf certificate for a site domain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteCertInfo {
    pub domain: String,
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
    pub sans: Vec<String>,
    pub sha256_thumbprint: String,
    pub not_after_utc: String,
}

/// Inventory row returned by `list_site_certs` / `network_list_site_certs` (`phase4_ipc_contract.md §4.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteCertInventoryItem {
    pub domain: String,
    pub cert_path: String,
    pub key_path: String,
    pub sans: Vec<String>,
    pub sha256_thumbprint: String,
    pub not_after_utc: String,
    pub days_remaining: i64,
    pub is_expiring_soon: bool,
}

/// Batch certificate renewal summary (`phase4_ipc_contract.md §4.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewAllCertsResult {
    pub renewed_count: usize,
    pub failed_domains: Vec<String>,
    pub certs: Vec<SiteCertInventoryItem>,
    pub message: String,
}

/// Result returned when exporting ONLY the public `MyEnv-Root-CA.crt` certificate (`phase4_ipc_contract.md §4.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootCaExportResult {
    pub source_path: String,
    pub exported_path: String,
    pub sha256_thumbprint: String,
    pub message: String,
}

/// Summary returned when re-trusting all runtimes in the CA Trust Matrix (`phase4_ipc_contract.md §4.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetrustRuntimesResult {
    pub updated_runtimes: Vec<String>,
    pub pending_elevation_runtimes: Vec<String>,
    pub combined_bundle_path: String,
    pub matrix: CaTrustMatrix,
    pub message: String,
}

/// All 6 runtimes tracked by MyEnv's Multi-Runtime Local CA Trust Matrix (`PRD.md §4.5`, `35`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaRuntimeId {
    WindowsRoot,
    FirefoxEnterpriseRoots,
    NodeExtraCaCerts,
    PhpOpensslCafile,
    GitSslCainfo,
    PythonSslCertFile,
}

impl CaRuntimeId {
    pub const ALL: [CaRuntimeId; 6] = [
        CaRuntimeId::WindowsRoot,
        CaRuntimeId::FirefoxEnterpriseRoots,
        CaRuntimeId::NodeExtraCaCerts,
        CaRuntimeId::PhpOpensslCafile,
        CaRuntimeId::GitSslCainfo,
        CaRuntimeId::PythonSslCertFile,
    ];

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::WindowsRoot => "Windows Root Store (Chrome, Edge, WebView2)",
            Self::FirefoxEnterpriseRoots => "Firefox Enterprise Roots",
            Self::NodeExtraCaCerts => "Node.js (NODE_EXTRA_CA_CERTS)",
            Self::PhpOpensslCafile => "PHP (openssl.cafile / curl.cainfo)",
            Self::GitSslCainfo => "Git (http.sslCAInfo / schannel)",
            Self::PythonSslCertFile => "Python (SSL_CERT_FILE / REQUESTS_CA_BUNDLE)",
        }
    }
}

/// Trust state reported for each runtime row in [`CaTrustMatrix`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaTrustState {
    Trusted,
    NotTrusted,
    NotInstalled,
    Unknown,
}

/// Per-runtime CA trust diagnostic row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaRuntimeStatus {
    pub runtime: CaRuntimeId,
    pub display_name: String,
    pub state: CaTrustState,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation_hint: Option<String>,
}

/// Complete Multi-Runtime Local CA Trust Matrix snapshot across all 6 developer runtimes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaTrustMatrix {
    pub root_ca_exists: bool,
    pub root_ca_path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_ca_sha256: Option<String>,
    pub checked_at_utc: String,
    pub runtimes: Vec<CaRuntimeStatus>,
}

/// Serialized local PKI manager (`rcgen` ECDSA P-256) preventing concurrent CA/cert races
/// via an internal `ssl_queue` mutex (`IMPLEMENTATION_PLAN.md` Phase 1).
#[derive(Debug, Clone, Default)]
pub struct SslManager {
    ssl_queue: Arc<Mutex<()>>,
}

impl SslManager {
    pub fn new() -> Self {
        Self {
            ssl_queue: Arc::new(Mutex::new(())),
        }
    }

    /// Ensures a valid persistent 10-year `MyEnv Local Development Root CA` exists under
    /// `<certs_dir>/ca/MyEnv-Root-CA.{crt,key}`. Loads and reuses an existing valid CA idempotently.
    pub fn ensure_root_ca(&self, certs_dir: &Path) -> MyEnvResult<RootCaInfo> {
        let _guard = self.lock_queue();
        ensure_root_ca_locked(certs_dir)
    }

    /// Async-friendly wrapper around [`Self::ensure_root_ca`] running on Tokio's blocking pool.
    pub async fn ensure_root_ca_async(&self, certs_dir: PathBuf) -> MyEnvResult<RootCaInfo> {
        let mgr = self.clone();
        tokio::task::spawn_blocking(move || mgr.ensure_root_ca(&certs_dir))
            .await
            .map_err(|e| MyEnvError::internal(format!("SSL task join failure: {e}")))?
    }

    /// Issues (or reissues) a leaf TLS certificate signed by `MyEnv-Root-CA` under
    /// `<certs_dir>/sites/<domain>.{crt,key}` with SANs covering `domain`, `*.domain`, and `extra_sans`.
    pub fn issue_site_cert(
        &self,
        certs_dir: &Path,
        domain: &str,
        extra_sans: &[String],
    ) -> MyEnvResult<SiteCertInfo> {
        let _guard = self.lock_queue();
        issue_site_cert_locked(certs_dir, domain, extra_sans)
    }

    /// Async-friendly wrapper around [`Self::issue_site_cert`].
    pub async fn issue_site_cert_async(
        &self,
        certs_dir: PathBuf,
        domain: String,
        extra_sans: Vec<String>,
    ) -> MyEnvResult<SiteCertInfo> {
        let mgr = self.clone();
        tokio::task::spawn_blocking(move || mgr.issue_site_cert(&certs_dir, &domain, &extra_sans))
            .await
            .map_err(|e| MyEnvError::internal(format!("SSL task join failure: {e}")))?
    }

    /// Reissues leaf certificates for all provided `domains` sequentially under `ssl_queue`.
    pub fn renew_all_site_certs(
        &self,
        certs_dir: &Path,
        domains: &[String],
    ) -> MyEnvResult<Vec<SiteCertInfo>> {
        let _guard = self.lock_queue();
        let _root = ensure_root_ca_locked(certs_dir)?;
        let mut issued = Vec::with_capacity(domains.len());
        for domain in domains {
            issued.push(issue_site_cert_locked(certs_dir, domain, &[])?);
        }
        Ok(issued)
    }

    /// Async-friendly wrapper around [`Self::renew_all_site_certs`].
    pub async fn renew_all_site_certs_async(
        &self,
        certs_dir: PathBuf,
        domains: Vec<String>,
    ) -> MyEnvResult<Vec<SiteCertInfo>> {
        let mgr = self.clone();
        tokio::task::spawn_blocking(move || mgr.renew_all_site_certs(&certs_dir, &domains))
            .await
            .map_err(|e| MyEnvError::internal(format!("SSL task join failure: {e}")))?
    }

    /// Builds a deduplicated combined PEM CA bundle from `extra_pem_sources` plus `root_ca_path`
    /// and writes it atomically to `out_path`.
    pub fn build_combined_ca_bundle(
        &self,
        extra_pem_sources: &[PathBuf],
        root_ca_path: &Path,
        out_path: &Path,
    ) -> MyEnvResult<PathBuf> {
        let _guard = self.lock_queue();
        let (path, _count) =
            build_combined_ca_bundle_locked(extra_pem_sources, &[], root_ca_path, out_path, 1)?;
        Ok(path)
    }

    /// Builds a deduplicated combined PEM CA bundle from `extra_pem_sources`, raw `extra_pem_blobs`
    /// (e.g., Windows Trusted Root Store public CAs), and `root_ca_path`, enforcing that the
    /// resulting bundle contains at least `min_certificates` unique X.509 certificates BEFORE
    /// atomically replacing `out_path`.
    pub fn build_combined_ca_bundle_with_pem(
        &self,
        extra_pem_sources: &[PathBuf],
        extra_pem_blobs: &[&[u8]],
        root_ca_path: &Path,
        out_path: &Path,
        min_certificates: usize,
    ) -> MyEnvResult<(PathBuf, usize)> {
        let _guard = self.lock_queue();
        build_combined_ca_bundle_locked(
            extra_pem_sources,
            extra_pem_blobs,
            root_ca_path,
            out_path,
            min_certificates,
        )
    }

    /// Async-friendly wrapper around [`Self::build_combined_ca_bundle`].
    pub async fn build_combined_ca_bundle_async(
        &self,
        extra_pem_sources: Vec<PathBuf>,
        root_ca_path: PathBuf,
        out_path: PathBuf,
    ) -> MyEnvResult<PathBuf> {
        let mgr = self.clone();
        tokio::task::spawn_blocking(move || {
            mgr.build_combined_ca_bundle(&extra_pem_sources, &root_ca_path, &out_path)
        })
        .await
        .map_err(|e| MyEnvError::internal(format!("SSL task join failure: {e}")))?
    }

    fn lock_queue(&self) -> std::sync::MutexGuard<'_, ()> {
        self.ssl_queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn ensure_root_ca_locked(certs_dir: &Path) -> MyEnvResult<RootCaInfo> {
    validate_local_path_no_reparse(certs_dir)?;
    let ca_dir = certs_dir.join("ca");
    validate_local_path_no_reparse(&ca_dir)?;
    fs::create_dir_all(&ca_dir).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed creating Root CA directory {}", ca_dir.display()),
            e,
        )
    })?;
    validate_local_path_no_reparse(&ca_dir)?;

    let cert_path = ca_dir.join(ROOT_CA_CERT_FILENAME);
    let key_path = ca_dir.join(ROOT_CA_KEY_FILENAME);
    validate_local_path_no_reparse(&cert_path)?;
    validate_local_path_no_reparse(&key_path)?;

    if cert_path.is_file() && key_path.is_file() {
        if let Ok(existing) = try_load_valid_root_ca(&cert_path, &key_path) {
            apply_owner_only_ntfs_dacl(&ca_dir)?;
            apply_owner_only_ntfs_dacl(&key_path)?;
            return Ok(existing);
        }
    }

    apply_owner_only_ntfs_dacl(&ca_dir)?;

    let now = current_offset_datetime();
    let not_before = now - Duration::minutes(5);
    let not_after = now + Duration::days(ROOT_CA_VALIDITY_DAYS);

    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, ROOT_CA_COMMON_NAME);
    dn.push(DnType::OrganizationName, ROOT_CA_ORGANIZATION);

    let mut params = CertificateParams::default();
    params.distinguished_name = dn;
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params.key_identifier_method = KeyIdMethod::Sha256;
    params.not_before = not_before;
    params.not_after = not_after;

    let key_pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(|e| {
        MyEnvError::internal(format!(
            "Failed generating ECDSA P-256 Root CA keypair: {e}"
        ))
    })?;
    let cert = params.self_signed(&key_pair).map_err(|e| {
        MyEnvError::internal(format!(
            "Failed self-signing MyEnv Root CA certificate: {e}"
        ))
    })?;

    let cert_pem = cert.pem();
    let key_pem = key_pair.serialize_pem();
    let sha256_thumbprint = sha256_hex_upper(cert.der().as_ref());

    write_file_atomic(&cert_path, cert_pem.as_bytes())?;
    write_file_atomic(&key_path, key_pem.as_bytes())?;
    apply_owner_only_ntfs_dacl(&key_path)?;

    Ok(RootCaInfo {
        cert_path,
        key_path,
        sha256_thumbprint,
        subject_cn: ROOT_CA_COMMON_NAME.to_string(),
        not_after_utc: format_offset_datetime_rfc3339(not_after),
    })
}

fn try_load_valid_root_ca(cert_path: &Path, key_path: &Path) -> MyEnvResult<RootCaInfo> {
    let cert_pem = fs::read_to_string(cert_path)?;
    let key_pem = fs::read_to_string(key_path)?;

    // Validate private key and rcgen CA compatibility.
    let _key_pair = KeyPair::from_pem(&key_pem)
        .map_err(|e| MyEnvError::internal(format!("Invalid Root CA key PEM: {e}")))?;
    let _ca_params = CertificateParams::from_ca_cert_pem(&cert_pem)
        .map_err(|e| MyEnvError::internal(format!("Invalid Root CA cert PEM: {e}")))?;

    let parsed_pem = pem::parse(&cert_pem).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Malformed Root CA PEM: {e}"),
        )
    })?;
    let der = parsed_pem.contents();
    let (_, x509) = x509_parser::parse_x509_certificate(der).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Malformed Root CA X.509 DER: {e}"),
        )
    })?;

    if !x509.is_ca() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Existing Root CA certificate is missing CA BasicConstraints",
        ));
    }

    let now_ts = current_offset_datetime().unix_timestamp();
    let not_after_ts = x509.validity().not_after.timestamp();
    if not_after_ts <= now_ts {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Existing Root CA certificate has expired",
        ));
    }

    let subject_cn = x509
        .subject()
        .iter_common_name()
        .filter_map(|a| a.as_str().ok())
        .next()
        .unwrap_or(ROOT_CA_COMMON_NAME)
        .to_string();

    let not_after_dt = OffsetDateTime::from_unix_timestamp(not_after_ts)
        .unwrap_or_else(|_| current_offset_datetime());

    Ok(RootCaInfo {
        cert_path: cert_path.to_path_buf(),
        key_path: key_path.to_path_buf(),
        sha256_thumbprint: sha256_hex_upper(der),
        subject_cn,
        not_after_utc: format_offset_datetime_rfc3339(not_after_dt),
    })
}

fn issue_site_cert_locked(
    certs_dir: &Path,
    domain: &str,
    extra_sans: &[String],
) -> MyEnvResult<SiteCertInfo> {
    let clean_domain = domain.trim().to_ascii_lowercase();
    validate_domain_name(&clean_domain)?;

    let root_info = ensure_root_ca_locked(certs_dir)?;
    let ca_cert_pem = fs::read_to_string(&root_info.cert_path)?;
    let ca_key_pem = fs::read_to_string(&root_info.key_path)?;

    let ca_key = KeyPair::from_pem(&ca_key_pem)
        .map_err(|e| MyEnvError::internal(format!("Failed parsing Root CA private key: {e}")))?;
    let ca_params = CertificateParams::from_ca_cert_pem(&ca_cert_pem).map_err(|e| {
        MyEnvError::internal(format!(
            "Failed parsing Root CA certificate parameters: {e}"
        ))
    })?;
    let ca_cert = ca_params.self_signed(&ca_key).map_err(|e| {
        MyEnvError::internal(format!("Failed reconstructing Root CA issuer context: {e}"))
    })?;

    // Build deduplicated SAN list: domain + *.domain + extra_sans
    let mut san_strings: Vec<String> = Vec::new();
    let mut seen_sans: HashSet<String> = HashSet::new();

    let mut push_san = |candidate: String| {
        let key = candidate.to_ascii_lowercase();
        if seen_sans.insert(key) {
            san_strings.push(candidate);
        }
    };

    push_san(clean_domain.clone());
    if clean_domain.parse::<IpAddr>().is_err()
        && !clean_domain.starts_with("*.")
        && clean_domain.split('.').count() >= 2
    {
        push_san(format!("*.{clean_domain}"));
    }
    for extra in extra_sans {
        let trimmed = extra.trim().to_ascii_lowercase();
        if trimmed.is_empty() {
            continue;
        }
        validate_san_value(&trimmed)?;
        push_san(trimmed);
    }

    let mut san_types = Vec::with_capacity(san_strings.len());
    for san in &san_strings {
        if let Ok(ip) = san.parse::<IpAddr>() {
            san_types.push(SanType::IpAddress(ip));
        } else {
            let ia5 = Ia5String::try_from(san.clone()).map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrVhostInvalid,
                    format!("Invalid SAN DNS value '{san}': {e}"),
                )
            })?;
            san_types.push(SanType::DnsName(ia5));
        }
    }

    let now = current_offset_datetime();
    let not_before = now - Duration::minutes(5);
    let not_after = now + Duration::days(LEAF_CERT_VALIDITY_DAYS);

    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, clean_domain.clone());
    dn.push(DnType::OrganizationName, ROOT_CA_ORGANIZATION);

    let mut leaf_params = CertificateParams::default();
    leaf_params.distinguished_name = dn;
    leaf_params.is_ca = IsCa::NoCa;
    leaf_params.subject_alt_names = san_types;
    leaf_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    leaf_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    leaf_params.not_before = not_before;
    leaf_params.not_after = not_after;

    let leaf_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).map_err(|e| {
        MyEnvError::internal(format!(
            "Failed generating ECDSA P-256 keypair for '{clean_domain}': {e}"
        ))
    })?;
    let leaf_cert = leaf_params
        .signed_by(&leaf_key, &ca_cert, &ca_key)
        .map_err(|e| {
            MyEnvError::internal(format!(
                "Failed signing site certificate for '{clean_domain}': {e}"
            ))
        })?;

    let sites_dir = certs_dir.join("sites");
    fs::create_dir_all(&sites_dir).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed creating site certs directory {}",
                sites_dir.display()
            ),
            e,
        )
    })?;

    let cert_path = sites_dir.join(format!("{clean_domain}.crt"));
    let key_path = sites_dir.join(format!("{clean_domain}.key"));

    let leaf_pem = leaf_cert.pem();
    let leaf_key_pem = leaf_key.serialize_pem();
    let sha256_thumbprint = sha256_hex_upper(leaf_cert.der().as_ref());

    write_file_atomic(&cert_path, leaf_pem.as_bytes())?;
    write_file_atomic(&key_path, leaf_key_pem.as_bytes())?;

    Ok(SiteCertInfo {
        domain: clean_domain,
        cert_path,
        key_path,
        sans: san_strings,
        sha256_thumbprint,
        not_after_utc: format_offset_datetime_rfc3339(not_after),
    })
}

fn build_combined_ca_bundle_locked(
    extra_pem_sources: &[PathBuf],
    extra_pem_blobs: &[&[u8]],
    root_ca_path: &Path,
    out_path: &Path,
    min_certificates: usize,
) -> MyEnvResult<(PathBuf, usize)> {
    validate_local_path_no_reparse(root_ca_path)?;
    validate_local_path_no_reparse(out_path)?;

    if !root_ca_path.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Root CA file does not exist at '{}'",
                root_ca_path.display()
            ),
        ));
    }

    let mut seen_fingerprints: HashSet<String> = HashSet::new();
    let mut bundle_chunks: Vec<String> = Vec::new();

    // Include raw in-memory PEM blobs first (e.g. Windows System Root Store public CAs).
    for blob in extra_pem_blobs {
        if blob.is_empty() {
            continue;
        }
        let raw = std::str::from_utf8(blob).map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Extra PEM CA blob is not valid UTF-8: {e}"),
            )
        })?;
        append_unique_cert_pems(raw, &mut seen_fingerprints, &mut bundle_chunks)?;
    }

    // Include existing extra PEM file sources next (e.g. Mozilla cacert.pem).
    for source in extra_pem_sources {
        if !source.is_file() {
            continue;
        }
        validate_local_path_no_reparse(source)?;
        let raw = fs::read_to_string(source).map_err(|e| {
            MyEnvError::from_io(format!("Failed reading PEM source {}", source.display()), e)
        })?;
        append_unique_cert_pems(&raw, &mut seen_fingerprints, &mut bundle_chunks)?;
    }

    // Finally append MyEnv Root CA (deduplicated by SHA-256 thumbprint).
    let root_raw = fs::read_to_string(root_ca_path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed reading Root CA PEM {}", root_ca_path.display()),
            e,
        )
    })?;
    let root_added =
        append_unique_cert_pems(&root_raw, &mut seen_fingerprints, &mut bundle_chunks)?;
    if root_added == 0 && bundle_chunks.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "No valid CERTIFICATE PEM block found in '{}'",
                root_ca_path.display()
            ),
        ));
    }

    let cert_count = bundle_chunks.len();
    if cert_count < min_certificates {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Combined CA bundle invariant failed: expected at least {min_certificates} unique certificates (public root CAs + MyEnv Root CA), got {cert_count}; refusing to overwrite '{}'",
                out_path.display()
            ),
        )
        .with_hint("Ensure Windows System Root Store or an upstream cacert.pem is accessible before re-trusting runtimes."));
    }

    let mut combined = bundle_chunks.join("\n");
    if !combined.ends_with('\n') {
        combined.push('\n');
    }

    write_file_atomic(out_path, combined.as_bytes())?;
    Ok((out_path.to_path_buf(), cert_count))
}

/// Extracts all currently valid public trusted root CA certificates from the Windows Trusted Root
/// Certification Authorities store (`ROOT`) as concatenated PEM blocks, filtering out any existing
/// MyEnv Local Development Root CA to avoid duplicates.
#[cfg(windows)]
pub fn export_windows_system_root_cas_pem() -> MyEnvResult<Vec<u8>> {
    use std::ffi::c_void;
    use std::ptr;
    use windows_sys::Win32::Security::Cryptography::{
        CertCloseStore, CertEnumCertificatesInStore, CertFreeCertificateContext, CertOpenStore,
        CertOpenSystemStoreW, CERT_CONTEXT, CERT_STORE_OPEN_EXISTING_FLAG,
        CERT_STORE_PROV_SYSTEM_W, CERT_STORE_READONLY_FLAG, CERT_SYSTEM_STORE_LOCAL_MACHINE,
        HCERTSTORE,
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
            // SAFETY: `CertEnumCertificatesInStore` frees `prev` and returns the next context.
            self.0 = unsafe { CertEnumCertificatesInStore(store, prev) };
            !self.0.is_null()
        }

        fn as_ref(&self) -> Option<&CERT_CONTEXT> {
            if self.0.is_null() {
                None
            } else {
                // SAFETY: `self.0` is a live `CERT_CONTEXT` returned by CryptoAPI.
                Some(unsafe { &*self.0 })
            }
        }
    }
    impl Drop for CertContextGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Frees an unconsumed certificate context on early exit.
                unsafe {
                    CertFreeCertificateContext(self.0);
                }
                self.0 = ptr::null();
            }
        }
    }

    let now_ts = current_offset_datetime().unix_timestamp();
    let store_name: Vec<u16> = "ROOT\0".encode_utf16().collect();
    let mut seen_fingerprints: HashSet<String> = HashSet::new();
    let mut pem_chunks: Vec<String> = Vec::new();

    let mut harvest_store = |raw_store: HCERTSTORE| {
        if raw_store.is_null() {
            return;
        }
        let store = CertStoreGuard(raw_store);
        let mut ctx = CertContextGuard(ptr::null());
        while ctx.advance(store.0) {
            let Some(cert_ref) = ctx.as_ref() else {
                continue;
            };
            if cert_ref.pbCertEncoded.is_null() || cert_ref.cbCertEncoded == 0 {
                continue;
            }
            // SAFETY: CryptoAPI guarantees `pbCertEncoded` points to `cbCertEncoded` DER bytes.
            let der = unsafe {
                std::slice::from_raw_parts(cert_ref.pbCertEncoded, cert_ref.cbCertEncoded as usize)
            };
            let Ok((_, parsed)) = x509_parser::parse_x509_certificate(der) else {
                continue;
            };
            // Skip expired certificates so combined bundle stays clean.
            if parsed.validity().not_after.timestamp() <= now_ts {
                continue;
            }
            // Filter out any existing MyEnv Local Development Root CA to avoid duplicates.
            let is_myenv_ca = parsed
                .subject()
                .iter_common_name()
                .filter_map(|attr| attr.as_str().ok())
                .any(|cn| cn == ROOT_CA_COMMON_NAME);
            if is_myenv_ca {
                continue;
            }
            let fp = sha256_hex_upper(der);
            if seen_fingerprints.insert(fp) {
                let block = pem::Pem::new("CERTIFICATE", der.to_vec());
                pem_chunks.push(pem::encode(&block).trim_end().to_string());
            }
        }
    };

    // Primary: Win32 CertOpenSystemStoreW(0, "ROOT") (CurrentUser + enterprise/machine inherited roots).
    // SAFETY: Read-only enumeration of the Windows ROOT certificate store.
    let system_store = unsafe { CertOpenSystemStoreW(0, store_name.as_ptr()) };
    harvest_store(system_store);

    // Supplement: LocalMachine\ROOT explicitly in read-only mode to ensure full machine root coverage.
    let lm_flags =
        CERT_SYSTEM_STORE_LOCAL_MACHINE | CERT_STORE_READONLY_FLAG | CERT_STORE_OPEN_EXISTING_FLAG;
    // SAFETY: Pure read-only CryptoAPI store open with null-terminated UTF-16 "ROOT".
    let lm_store = unsafe {
        CertOpenStore(
            CERT_STORE_PROV_SYSTEM_W,
            0,
            0,
            lm_flags,
            store_name.as_ptr().cast::<c_void>(),
        )
    };
    harvest_store(lm_store);

    if pem_chunks.is_empty() {
        return Err(MyEnvError::internal(
            "Windows Trusted Root Store yielded 0 valid public root CA certificates",
        ));
    }

    let mut out = pem_chunks.join("\n");
    out.push('\n');
    Ok(out.into_bytes())
}

/// Non-Windows fallback reading standard OS trust bundle paths.
#[cfg(not(windows))]
pub fn export_windows_system_root_cas_pem() -> MyEnvResult<Vec<u8>> {
    for candidate in [
        "/etc/ssl/certs/ca-certificates.crt",
        "/etc/pki/tls/certs/ca-bundle.crt",
        "/etc/ssl/cert.pem",
    ] {
        let p = Path::new(candidate);
        if p.is_file() {
            let bytes = fs::read(p).map_err(|e| {
                MyEnvError::from_io(
                    format!("Failed reading system CA bundle {}", p.display()),
                    e,
                )
            })?;
            if !bytes.is_empty() {
                return Ok(bytes);
            }
        }
    }
    Err(MyEnvError::internal(
        "No system root CA bundle found on this platform",
    ))
}

fn append_unique_cert_pems(
    raw_pem: &str,
    seen_fingerprints: &mut HashSet<String>,
    out_chunks: &mut Vec<String>,
) -> MyEnvResult<usize> {
    let blocks = pem::parse_many(raw_pem).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Failed parsing PEM certificate bundle: {e}"),
        )
    })?;
    let mut added = 0usize;
    for block in blocks {
        if !block.tag().eq_ignore_ascii_case("CERTIFICATE") {
            continue;
        }
        let fp = sha256_hex_upper(block.contents());
        if seen_fingerprints.insert(fp) {
            out_chunks.push(pem::encode(&block).trim_end().to_string());
            added += 1;
        }
    }
    Ok(added)
}

/// Verifies that `der` is a single syntactically valid X.509 certificate with
/// `BasicConstraints` `CA=TRUE` and no trailing bytes.
pub fn verify_x509_ca_certificate_der(der: &[u8]) -> MyEnvResult<()> {
    let (rem, x509) = x509_parser::parse_x509_certificate(der).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid X.509 certificate DER payload: {e}"),
        )
    })?;
    if !rem.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "X.509 certificate DER payload contains unexpected trailing bytes",
        ));
    }
    if !x509.is_ca() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Certificate is missing X.509 BasicConstraints CA=TRUE",
        ));
    }
    Ok(())
}

/// Scans `<certs_dir>\sites\` for issued leaf certificates and parses X.509 metadata (`sans`,
/// `sha256_thumbprint`, `not_after_utc`, `days_remaining`, `is_expiring_soon`) via `x509-parser`.
pub fn list_site_certs(certs_dir: &Path) -> MyEnvResult<Vec<SiteCertInventoryItem>> {
    let sites_dir = certs_dir.join("sites");
    validate_local_path_no_reparse(&sites_dir)?;

    if !sites_dir.is_dir() {
        return Ok(Vec::new());
    }

    let now_ts = current_offset_datetime().unix_timestamp();
    let entries = fs::read_dir(&sites_dir).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed reading site certificates directory {}",
                sites_dir.display()
            ),
            e,
        )
    })?;

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if is_metadata_reparse_or_symlink(&meta) {
            continue;
        }

        let (cert_path, key_path, fallback_domain) = if meta.is_file() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            if !matches!(ext.as_deref(), Some("crt" | "pem")) {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            (
                path.clone(),
                sites_dir.join(format!("{stem}.key")),
                stem.to_string(),
            )
        } else if meta.is_dir() {
            let Some(dir_name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let cert_pem = path.join("cert.pem");
            let cert_crt = path.join("cert.crt");
            let chosen_cert = if cert_pem.is_file() {
                cert_pem
            } else if cert_crt.is_file() {
                cert_crt
            } else {
                continue;
            };
            let Ok(cert_meta) = fs::symlink_metadata(&chosen_cert) else {
                continue;
            };
            if is_metadata_reparse_or_symlink(&cert_meta) {
                continue;
            }
            let chosen_key = if path.join("key.pem").is_file() {
                path.join("key.pem")
            } else {
                path.join("key.key")
            };
            (chosen_cert, chosen_key, dir_name.to_string())
        } else {
            continue;
        };

        if let Ok(item) =
            parse_site_cert_inventory_item(&cert_path, &key_path, &fallback_domain, now_ts)
        {
            items.push(item);
        }
    }

    items.sort_by(|a, b| a.domain.cmp(&b.domain));
    Ok(items)
}

fn parse_site_cert_inventory_item(
    cert_path: &Path,
    key_path: &Path,
    fallback_domain: &str,
    now_ts: i64,
) -> MyEnvResult<SiteCertInventoryItem> {
    use x509_parser::extensions::{GeneralName, ParsedExtension};

    let raw_pem = fs::read_to_string(cert_path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed reading site certificate {}", cert_path.display()),
            e,
        )
    })?;
    let parsed_pem = pem::parse(&raw_pem).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Malformed site certificate PEM '{}': {e}",
                cert_path.display()
            ),
        )
    })?;
    if !parsed_pem.tag().eq_ignore_ascii_case("CERTIFICATE") {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "File '{}' is not a CERTIFICATE PEM block",
                cert_path.display()
            ),
        ));
    }

    let der = parsed_pem.contents();
    let (_, x509) = x509_parser::parse_x509_certificate(der).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Failed parsing site X.509 certificate '{}': {e}",
                cert_path.display()
            ),
        )
    })?;

    let mut sans = Vec::new();
    let mut seen = HashSet::new();
    for ext in x509.iter_extensions() {
        if let ParsedExtension::SubjectAlternativeName(san) = ext.parsed_extension() {
            for name in &san.general_names {
                let candidate = match name {
                    GeneralName::DNSName(d) => Some((*d).to_string()),
                    GeneralName::IPAddress(bytes) if bytes.len() == 4 => Some(format!(
                        "{}.{}.{}.{}",
                        bytes[0], bytes[1], bytes[2], bytes[3]
                    )),
                    GeneralName::IPAddress(bytes) if bytes.len() == 16 => {
                        let arr: [u8; 16] = (*bytes).try_into().unwrap_or([0; 16]);
                        Some(std::net::Ipv6Addr::from(arr).to_string())
                    }
                    _ => None,
                };
                if let Some(val) = candidate {
                    if seen.insert(val.to_ascii_lowercase()) {
                        sans.push(val);
                    }
                }
            }
        }
    }

    let domain = x509
        .subject()
        .iter_common_name()
        .filter_map(|a| a.as_str().ok())
        .next()
        .filter(|cn| !cn.trim().is_empty())
        .unwrap_or(fallback_domain)
        .to_string();

    let not_after_ts = x509.validity().not_after.timestamp();
    let not_after_dt = OffsetDateTime::from_unix_timestamp(not_after_ts)
        .unwrap_or_else(|_| current_offset_datetime());
    let days_remaining = (not_after_ts - now_ts).div_euclid(86_400);

    Ok(SiteCertInventoryItem {
        domain,
        cert_path: cert_path.to_string_lossy().into_owned(),
        key_path: key_path.to_string_lossy().into_owned(),
        sans,
        sha256_thumbprint: sha256_hex_upper(der),
        not_after_utc: format_offset_datetime_rfc3339(not_after_dt),
        days_remaining,
        is_expiring_soon: days_remaining <= CERT_EXPIRING_SOON_DAYS,
    })
}

/// Exports ONLY the public `MyEnv-Root-CA.crt` certificate (NEVER `MyEnv-Root-CA.key`) into a
/// validated non-reparse `dest_dir`.
pub fn export_root_ca_cert(certs_dir: &Path, dest_dir: &Path) -> MyEnvResult<RootCaExportResult> {
    validate_local_path_no_reparse(certs_dir)?;
    validate_local_path_no_reparse(dest_dir)?;

    let source_path = certs_dir.join("ca").join(ROOT_CA_CERT_FILENAME);
    validate_local_path_no_reparse(&source_path)?;

    let source_meta = fs::symlink_metadata(&source_path).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "MyEnv Root CA public certificate not found at '{}': {e}",
                source_path.display()
            ),
        )
        .with_hint("Generate or ensure the MyEnv Local Root CA first before exporting.")
    })?;
    if !source_meta.is_file() || is_metadata_reparse_or_symlink(&source_meta) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Root CA certificate path '{}' is not a regular non-reparse file",
                source_path.display()
            ),
        ));
    }

    let raw_pem = fs::read_to_string(&source_path).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed reading Root CA certificate {}",
                source_path.display()
            ),
            e,
        )
    })?;

    // Defense-in-depth: refuse to ever export anything containing private key PEM headers.
    if raw_pem.to_ascii_uppercase().contains("PRIVATE KEY") {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Refusing to export file containing private key material; only public certificates may be exported",
        ));
    }

    let blocks = pem::parse_many(&raw_pem).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Malformed Root CA PEM certificate: {e}"),
        )
    })?;
    if blocks.len() != 1 || !blocks[0].tag().eq_ignore_ascii_case("CERTIFICATE") {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Root CA export source must contain exactly one public CERTIFICATE PEM block",
        ));
    }

    let der = blocks[0].contents();
    verify_x509_ca_certificate_der(der)?;
    let sha256_thumbprint = sha256_hex_upper(der);

    fs::create_dir_all(dest_dir).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed creating Root CA export destination {}",
                dest_dir.display()
            ),
            e,
        )
    })?;
    validate_local_path_no_reparse(dest_dir)?;

    let exported_path = dest_dir.join(ROOT_CA_CERT_FILENAME);
    validate_local_path_no_reparse(&exported_path)?;
    write_file_atomic(&exported_path, raw_pem.as_bytes())?;

    Ok(RootCaExportResult {
        source_path: source_path.to_string_lossy().into_owned(),
        exported_path: exported_path.to_string_lossy().into_owned(),
        sha256_thumbprint,
        message: format!(
            "Exported public Root CA certificate '{}' (private key remained protected in DataDir).",
            exported_path.display()
        ),
    })
}

fn is_windows_reserved_device_name(label: &str) -> bool {
    matches!(
        label.to_ascii_uppercase().as_str(),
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

fn validate_domain_name(domain: &str) -> MyEnvResult<()> {
    if domain.is_empty() || domain.len() > 253 {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Invalid certificate domain '{domain}'"),
        ));
    }
    if domain.contains('/')
        || domain.contains('\\')
        || domain.contains("..")
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '*')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Domain '{domain}' contains forbidden path or wildcard characters"),
        ));
    }
    let mut labels = domain.split('.');
    let first_label = labels.next().unwrap_or("");
    if is_windows_reserved_device_name(first_label) {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Domain '{domain}' uses a Windows reserved device name '{first_label}'"),
        ));
    }
    for label in std::iter::once(first_label).chain(labels) {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Invalid DNS label '{label}' in domain '{domain}'"),
            ));
        }
    }
    Ok(())
}

fn validate_san_value(san: &str) -> MyEnvResult<()> {
    if san.parse::<IpAddr>().is_ok() {
        return Ok(());
    }
    if let Some(rest) = san.strip_prefix("*.") {
        validate_domain_name(rest)?;
        if rest.split('.').count() < 2 {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!(
                    "Wildcard SAN '{san}' must scope at least two DNS labels (e.g. '*.shop.test')"
                ),
            ));
        }
        return Ok(());
    }
    validate_domain_name(san)
}

#[cfg(windows)]
pub(crate) fn apply_owner_only_ntfs_dacl(path: &Path) -> MyEnvResult<()> {
    validate_local_path_no_reparse(path)?;
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, LocalFree, ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HANDLE,
        HLOCAL, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::{
        GetSecurityDescriptorDacl, GetTokenInformation, TokenUser, ACL, DACL_SECURITY_INFORMATION,
        PROTECTED_DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    struct HandleGuard(HANDLE);
    impl Drop for HandleGuard {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: `self.0` is an owned Win32 token handle.
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    struct LocalMemGuard(HLOCAL);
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

    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: `GetCurrentProcess()` returns a pseudo-handle requiring no closing.
    let open_ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if open_ok == 0 || token.is_null() || token == INVALID_HANDLE_VALUE {
        let err = unsafe { GetLastError() };
        return Err(MyEnvError::internal(format!(
            "OpenProcessToken failed while securing CA key DACL (Win32 error {err})"
        )));
    }
    let token_guard = HandleGuard(token);

    let mut required_bytes: u32 = 0;
    // SAFETY: Probe call with null buffer to retrieve required byte size.
    let first_ok = unsafe {
        GetTokenInformation(
            token_guard.0,
            TokenUser,
            ptr::null_mut(),
            0,
            &mut required_bytes,
        )
    };
    if first_ok == 0 {
        let err = unsafe { GetLastError() };
        if err != ERROR_INSUFFICIENT_BUFFER || required_bytes == 0 {
            return Err(MyEnvError::internal(format!(
                "GetTokenInformation(TokenUser) probe failed while securing CA key DACL (Win32 error {err})"
            )));
        }
    }

    let word_count = (required_bytes as usize)
        .div_ceil(size_of::<usize>())
        .max(1);
    let mut aligned_buf: Vec<usize> = vec![0; word_count];
    let buf_len = u32::try_from(aligned_buf.len().saturating_mul(size_of::<usize>()))
        .map_err(|_| MyEnvError::internal("TokenUser buffer size overflowed u32"))?;

    // SAFETY: `aligned_buf` is pointer-aligned and at least `required_bytes` bytes long.
    let second_ok = unsafe {
        GetTokenInformation(
            token_guard.0,
            TokenUser,
            aligned_buf.as_mut_ptr().cast::<c_void>(),
            buf_len,
            &mut required_bytes,
        )
    };
    if second_ok == 0 {
        let err = unsafe { GetLastError() };
        return Err(MyEnvError::internal(format!(
            "GetTokenInformation(TokenUser) failed while securing CA key DACL (Win32 error {err})"
        )));
    }
    if (required_bytes as usize) < size_of::<TOKEN_USER>() {
        return Err(MyEnvError::internal(
            "GetTokenInformation(TokenUser) returned fewer bytes than TOKEN_USER",
        ));
    }

    // SAFETY: `aligned_buf` holds at least `size_of::<TOKEN_USER>()` valid bytes populated by Windows.
    let token_user = unsafe { &*(aligned_buf.as_ptr().cast::<TOKEN_USER>()) };
    if token_user.User.Sid.is_null() {
        return Err(MyEnvError::internal(
            "TokenUser returned null SID pointer while securing CA key DACL",
        ));
    }

    let mut wide_sid_ptr: *mut u16 = ptr::null_mut();
    // SAFETY: `token_user.User.Sid` remains valid for the lifetime of `aligned_buf`.
    let conv_ok = unsafe { ConvertSidToStringSidW(token_user.User.Sid, &mut wide_sid_ptr) };
    if conv_ok == 0 || wide_sid_ptr.is_null() {
        let err = unsafe { GetLastError() };
        return Err(MyEnvError::internal(format!(
            "ConvertSidToStringSidW failed while securing CA key DACL (Win32 error {err})"
        )));
    }
    let _sid_guard = LocalMemGuard(wide_sid_ptr as HLOCAL);

    let mut sid_len = 0usize;
    // SAFETY: `wide_sid_ptr` is null-terminated UTF-16 allocated by `ConvertSidToStringSidW`.
    while unsafe { *wide_sid_ptr.add(sid_len) } != 0 {
        sid_len += 1;
    }
    let sid_str =
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(wide_sid_ptr, sid_len) });
    if !sid_str.starts_with("S-1-")
        || !sid_str[4..]
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'-')
    {
        return Err(MyEnvError::internal(format!(
            "Unexpected current user SID format while securing CA key DACL: '{sid_str}'"
        )));
    }

    let sddl = format!("D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;{sid_str})");
    let wide_sddl: Vec<u16> = sddl.encode_utf16().chain(std::iter::once(0)).collect();
    let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
    // SAFETY: `wide_sddl` is null-terminated UTF-16 and `sd` is freed via `LocalMemGuard`.
    let sd_ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wide_sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            ptr::null_mut(),
        )
    };
    if sd_ok == 0 || sd.is_null() {
        let err = unsafe { GetLastError() };
        return Err(MyEnvError::internal(format!(
            "ConvertStringSecurityDescriptorToSecurityDescriptorW failed (Win32 error {err})"
        )));
    }
    let _sd_guard = LocalMemGuard(sd as HLOCAL);

    let mut dacl_present: i32 = 0;
    let mut dacl_defaulted: i32 = 0;
    let mut dacl_ptr: *mut ACL = ptr::null_mut();
    // SAFETY: `sd` is a valid Win32 security descriptor alive for the duration of this call.
    let dacl_ok = unsafe {
        GetSecurityDescriptorDacl(sd, &mut dacl_present, &mut dacl_ptr, &mut dacl_defaulted)
    };
    if dacl_ok == 0 || dacl_present == 0 || dacl_ptr.is_null() {
        let err = unsafe { GetLastError() };
        return Err(MyEnvError::internal(format!(
            "GetSecurityDescriptorDacl failed while securing CA key DACL (Win32 error {err})"
        )));
    }

    let mut wide_path: Vec<u16> = Vec::new();
    for unit in path.as_os_str().encode_wide() {
        if unit == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Path contains interior NUL byte",
            ));
        }
        wide_path.push(unit);
    }
    wide_path.push(0);

    // SAFETY: `wide_path` is null-terminated UTF-16 and `dacl_ptr` points inside `_sd_guard`.
    let status = unsafe {
        SetNamedSecurityInfoW(
            wide_path.as_mut_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            ptr::null_mut(),
            ptr::null_mut(),
            dacl_ptr,
            ptr::null_mut(),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(MyEnvError::internal(format!(
            "SetNamedSecurityInfoW failed on '{}' (Win32 error {status})",
            path.display()
        )));
    }

    Ok(())
}

#[cfg(not(windows))]
pub(crate) fn apply_owner_only_ntfs_dacl(_path: &Path) -> MyEnvResult<()> {
    Ok(())
}

/// Inspects all 6 local developer runtimes in read-only mode to produce the
/// Multi-Runtime Local CA Trust Matrix (`IMPLEMENTATION_PLAN.md` Phase 1 / Screen `35`).
pub fn inspect_ca_trust_matrix(root_ca_path: &Path, data_dir: &Path) -> CaTrustMatrix {
    let root_ca_sha256 = read_first_cert_sha256(root_ca_path);
    let root_ca_exists = root_ca_sha256.is_some();

    let windows_status = inspect_windows_root(root_ca_sha256.as_deref());
    let windows_trusted = windows_status.state == CaTrustState::Trusted;

    let firefox_status = inspect_firefox_enterprise_roots(root_ca_path, windows_trusted);
    let node_status = inspect_node_extra_ca_certs(
        std::env::var("NODE_EXTRA_CA_CERTS").ok().as_deref(),
        root_ca_path,
        root_ca_sha256.as_deref(),
    );
    let php_status = inspect_php_openssl_cafile(data_dir, root_ca_path, root_ca_sha256.as_deref());

    let gitconfig_path = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|home| PathBuf::from(home).join(".gitconfig"));
    let git_status = inspect_git_ssl_cainfo(
        gitconfig_path.as_deref(),
        root_ca_path,
        root_ca_sha256.as_deref(),
        windows_trusted,
    );

    let python_status = inspect_python_ssl_cert_file(
        std::env::var("SSL_CERT_FILE").ok().as_deref(),
        std::env::var("REQUESTS_CA_BUNDLE").ok().as_deref(),
        root_ca_path,
        root_ca_sha256.as_deref(),
    );

    CaTrustMatrix {
        root_ca_exists,
        root_ca_path: root_ca_path.to_path_buf(),
        root_ca_sha256,
        checked_at_utc: utc_now_rfc3339(),
        runtimes: vec![
            windows_status,
            firefox_status,
            node_status,
            php_status,
            git_status,
            python_status,
        ],
    }
}

fn inspect_windows_root(expected_sha256: Option<&str>) -> CaRuntimeStatus {
    #[cfg(windows)]
    {
        let (matched, store_label) = check_windows_root_store(expected_sha256, ROOT_CA_COMMON_NAME);
        if matched && expected_sha256.is_some() {
            CaRuntimeStatus {
                runtime: CaRuntimeId::WindowsRoot,
                display_name: CaRuntimeId::WindowsRoot.display_name().to_string(),
                state: CaTrustState::Trusted,
                detail: format!(
                    "Root CA thumbprint verified in Windows {}",
                    store_label.unwrap_or("ROOT")
                ),
                remediation_hint: None,
            }
        } else if matched {
            CaRuntimeStatus {
                runtime: CaRuntimeId::WindowsRoot,
                display_name: CaRuntimeId::WindowsRoot.display_name().to_string(),
                state: CaTrustState::NotTrusted,
                detail: format!(
                    "Found '{}' in Windows {}, but local MyEnv-Root-CA.crt is missing",
                    ROOT_CA_COMMON_NAME,
                    store_label.unwrap_or("ROOT")
                ),
                remediation_hint: Some(
                    "Generate MyEnv Root CA and re-trust it in Windows Trusted Root Store."
                        .to_string(),
                ),
            }
        } else {
            CaRuntimeStatus {
                runtime: CaRuntimeId::WindowsRoot,
                display_name: CaRuntimeId::WindowsRoot.display_name().to_string(),
                state: CaTrustState::NotTrusted,
                detail: "MyEnv Local Development Root CA is not installed in Windows ROOT store"
                    .to_string(),
                remediation_hint: Some(
                    "Install MyEnv-Root-CA.crt into Windows Trusted Root Certification Authorities via MyEnv Helper."
                        .to_string(),
                ),
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = expected_sha256;
        CaRuntimeStatus {
            runtime: CaRuntimeId::WindowsRoot,
            display_name: CaRuntimeId::WindowsRoot.display_name().to_string(),
            state: CaTrustState::NotInstalled,
            detail: "Windows Certificate Store check is only available on Windows".to_string(),
            remediation_hint: None,
        }
    }
}

#[cfg(windows)]
fn check_windows_root_store(
    expected_sha256: Option<&str>,
    expected_cn: &str,
) -> (bool, Option<&'static str>) {
    use std::ffi::c_void;
    use std::ptr;
    use windows_sys::Win32::Security::Cryptography::{
        CertCloseStore, CertEnumCertificatesInStore, CertFreeCertificateContext, CertOpenStore,
        CERT_CONTEXT, CERT_STORE_OPEN_EXISTING_FLAG, CERT_STORE_PROV_SYSTEM_W,
        CERT_STORE_READONLY_FLAG, CERT_SYSTEM_STORE_CURRENT_USER, CERT_SYSTEM_STORE_LOCAL_MACHINE,
        HCERTSTORE,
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
            // SAFETY: `CertEnumCertificatesInStore` consumes/frees `prev` and returns the next context.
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
                // SAFETY: `self.0` is an unconsumed certificate context requiring `CertFreeCertificateContext`.
                unsafe {
                    CertFreeCertificateContext(self.0);
                }
                self.0 = ptr::null();
            }
        }
    }

    let store_name: Vec<u16> = "ROOT\0".encode_utf16().collect();
    let stores = [
        ("LocalMachine\\Root", CERT_SYSTEM_STORE_LOCAL_MACHINE),
        ("CurrentUser\\Root", CERT_SYSTEM_STORE_CURRENT_USER),
    ];

    for (label, location_flag) in stores {
        let flags = location_flag | CERT_STORE_READONLY_FLAG | CERT_STORE_OPEN_EXISTING_FLAG;
        // SAFETY: Pure read-only CryptoAPI store open with null-terminated UTF-16 "ROOT".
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
                if let Some(target_fp) = expected_sha256 {
                    if sha256_hex_upper(der).eq_ignore_ascii_case(target_fp) {
                        return (true, Some(label));
                    }
                } else if let Ok((_, parsed)) = x509_parser::parse_x509_certificate(der) {
                    let cn_matches = parsed
                        .subject()
                        .iter_common_name()
                        .filter_map(|attr| attr.as_str().ok())
                        .any(|cn| cn == expected_cn);
                    if cn_matches {
                        return (true, Some(label));
                    }
                }
            }
        }
    }

    (false, None)
}

fn inspect_firefox_enterprise_roots(root_ca_path: &Path, windows_trusted: bool) -> CaRuntimeStatus {
    let reg_enabled = read_firefox_registry_enterprise_roots();
    let (policy_enabled, firefox_detected) = inspect_firefox_installations(root_ca_path);

    let enterprise_enabled = reg_enabled == Some(true) || policy_enabled;

    if enterprise_enabled && windows_trusted {
        let source = if reg_enabled == Some(true) {
            "HKLM\\SOFTWARE\\Policies\\Mozilla\\Firefox\\Certificates"
        } else {
            "Firefox distribution\\policies.json"
        };
        CaRuntimeStatus {
            runtime: CaRuntimeId::FirefoxEnterpriseRoots,
            display_name: CaRuntimeId::FirefoxEnterpriseRoots
                .display_name()
                .to_string(),
            state: CaTrustState::Trusted,
            detail: format!("ImportEnterpriseRoots enabled via {source}"),
            remediation_hint: None,
        }
    } else if enterprise_enabled {
        CaRuntimeStatus {
            runtime: CaRuntimeId::FirefoxEnterpriseRoots,
            display_name: CaRuntimeId::FirefoxEnterpriseRoots
                .display_name()
                .to_string(),
            state: CaTrustState::NotTrusted,
            detail:
                "Firefox ImportEnterpriseRoots policy is enabled, awaiting Windows Root CA trust"
                    .to_string(),
            remediation_hint: Some(
                "Trust MyEnv Root CA in Windows Root Store so Firefox inherits it automatically."
                    .to_string(),
            ),
        }
    } else if !firefox_detected {
        CaRuntimeStatus {
            runtime: CaRuntimeId::FirefoxEnterpriseRoots,
            display_name: CaRuntimeId::FirefoxEnterpriseRoots
                .display_name()
                .to_string(),
            state: CaTrustState::NotInstalled,
            detail: "Mozilla Firefox installation and Enterprise Roots policy were not detected"
                .to_string(),
            remediation_hint: None,
        }
    } else {
        CaRuntimeStatus {
            runtime: CaRuntimeId::FirefoxEnterpriseRoots,
            display_name: CaRuntimeId::FirefoxEnterpriseRoots.display_name().to_string(),
            state: CaTrustState::NotTrusted,
            detail: "Firefox detected without ImportEnterpriseRoots policy enabled".to_string(),
            remediation_hint: Some(
                "Enable ImportEnterpriseRoots=1 in HKLM\\SOFTWARE\\Policies\\Mozilla\\Firefox\\Certificates or distribution\\policies.json."
                    .to_string(),
            ),
        }
    }
}

#[cfg(windows)]
fn read_firefox_registry_enterprise_roots() -> Option<bool> {
    use std::ptr;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
        REG_DWORD, REG_VALUE_TYPE,
    };

    let subkey: Vec<u16> = "SOFTWARE\\Policies\\Mozilla\\Firefox\\Certificates\0"
        .encode_utf16()
        .collect();
    let value_name: Vec<u16> = "ImportEnterpriseRoots\0".encode_utf16().collect();

    struct RegKeyGuard(HKEY);
    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is an exclusively owned opened registry key handle.
                unsafe {
                    RegCloseKey(self.0);
                }
                self.0 = ptr::null_mut();
            }
        }
    }

    let mut hkey: HKEY = ptr::null_mut();
    // SAFETY: Read-only HKLM registry open with KEY_READ.
    let open_status =
        unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if open_status != ERROR_SUCCESS || hkey.is_null() {
        return None;
    }
    let key_guard = RegKeyGuard(hkey);

    let mut value_type: REG_VALUE_TYPE = 0;
    let mut data: u32 = 0;
    let mut data_len: u32 = std::mem::size_of::<u32>() as u32;

    let query_status = unsafe {
        RegQueryValueExW(
            key_guard.0,
            value_name.as_ptr(),
            ptr::null(),
            &mut value_type,
            (&mut data as *mut u32).cast::<u8>(),
            &mut data_len,
        )
    };

    if query_status == ERROR_SUCCESS
        && value_type == REG_DWORD
        && data_len == std::mem::size_of::<u32>() as u32
    {
        Some(data == 1)
    } else {
        None
    }
}

#[cfg(not(windows))]
fn read_firefox_registry_enterprise_roots() -> Option<bool> {
    None
}

fn inspect_firefox_installations(root_ca_path: &Path) -> (bool, bool) {
    let mut candidate_dirs = Vec::new();
    for env_key in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(env_key) {
            candidate_dirs.push(PathBuf::from(base).join("Mozilla Firefox"));
        }
    }

    let mut firefox_detected = false;
    for dir in candidate_dirs {
        if dir.join("firefox.exe").is_file() {
            firefox_detected = true;
        }
        let policy_path = dir.join("distribution").join("policies.json");
        if policy_path.is_file() {
            firefox_detected = true;
            if let Ok(raw) = fs::read_to_string(&policy_path) {
                if firefox_policies_json_enables_trust(&raw, root_ca_path) {
                    return (true, true);
                }
            }
        }
    }

    (false, firefox_detected)
}

fn firefox_policies_json_enables_trust(raw_json: &str, root_ca_path: &Path) -> bool {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json) else {
        return false;
    };
    let Some(certs) = val.get("policies").and_then(|p| p.get("Certificates")) else {
        return false;
    };
    if certs.get("ImportEnterpriseRoots").and_then(|v| v.as_bool()) == Some(true) {
        return true;
    }
    if let Some(install_list) = certs.get("Install").and_then(|v| v.as_array()) {
        for item in install_list {
            if let Some(s) = item.as_str() {
                if paths_equal_normalized(Path::new(s), root_ca_path) {
                    return true;
                }
            }
        }
    }
    false
}

fn inspect_node_extra_ca_certs(
    env_val: Option<&str>,
    root_ca_path: &Path,
    expected_sha256: Option<&str>,
) -> CaRuntimeStatus {
    let display_name = CaRuntimeId::NodeExtraCaCerts.display_name().to_string();
    let Some(val) = env_val.map(str::trim).filter(|s| !s.is_empty()) else {
        return CaRuntimeStatus {
            runtime: CaRuntimeId::NodeExtraCaCerts,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: "NODE_EXTRA_CA_CERTS environment variable is not set".to_string(),
            remediation_hint: Some(format!(
                "Set NODE_EXTRA_CA_CERTS={}",
                root_ca_path.display()
            )),
        };
    };

    if ca_path_matches_root(Path::new(val), root_ca_path, expected_sha256) {
        CaRuntimeStatus {
            runtime: CaRuntimeId::NodeExtraCaCerts,
            display_name,
            state: CaTrustState::Trusted,
            detail: format!("NODE_EXTRA_CA_CERTS references MyEnv Root CA ({val})"),
            remediation_hint: None,
        }
    } else {
        CaRuntimeStatus {
            runtime: CaRuntimeId::NodeExtraCaCerts,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: format!(
                "NODE_EXTRA_CA_CERTS points to '{val}', which does not include MyEnv Root CA"
            ),
            remediation_hint: Some(format!(
                "Point NODE_EXTRA_CA_CERTS to '{}' or a combined CA bundle containing it.",
                root_ca_path.display()
            )),
        }
    }
}

fn inspect_php_openssl_cafile(
    data_dir: &Path,
    root_ca_path: &Path,
    expected_sha256: Option<&str>,
) -> CaRuntimeStatus {
    let display_name = CaRuntimeId::PhpOpensslCafile.display_name().to_string();
    let php_root = data_dir.join("services").join("php");

    let mut php_inis = Vec::new();
    collect_php_ini_files(&php_root, 0, &mut php_inis);
    php_inis.sort();

    if php_inis.is_empty() {
        return CaRuntimeStatus {
            runtime: CaRuntimeId::PhpOpensslCafile,
            display_name,
            state: CaTrustState::NotInstalled,
            detail: format!(
                "No managed PHP php.ini files found under '{}'",
                php_root.display()
            ),
            remediation_hint: None,
        };
    }

    let mut trusted_count = 0usize;
    let mut missing_files = Vec::new();

    for ini_path in &php_inis {
        let Ok(raw) = fs::read_to_string(ini_path) else {
            missing_files.push(ini_path.display().to_string());
            continue;
        };
        let (openssl_cafile, curl_cainfo) = parse_php_ini_ca_directives(&raw);
        let openssl_ok = openssl_cafile
            .as_deref()
            .is_some_and(|p| ca_path_matches_root(Path::new(p), root_ca_path, expected_sha256));
        let curl_ok = curl_cainfo
            .as_deref()
            .is_some_and(|p| ca_path_matches_root(Path::new(p), root_ca_path, expected_sha256));

        if openssl_ok && curl_ok {
            trusted_count += 1;
        } else {
            missing_files.push(ini_path.display().to_string());
        }
    }

    if trusted_count == php_inis.len() {
        CaRuntimeStatus {
            runtime: CaRuntimeId::PhpOpensslCafile,
            display_name,
            state: CaTrustState::Trusted,
            detail: format!(
                "All {trusted_count}/{} managed php.ini files configure openssl.cafile and curl.cainfo",
                php_inis.len()
            ),
            remediation_hint: None,
        }
    } else {
        CaRuntimeStatus {
            runtime: CaRuntimeId::PhpOpensslCafile,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: format!(
                "{trusted_count}/{} managed php.ini files trust MyEnv CA (needs update: {})",
                php_inis.len(),
                missing_files.join(", ")
            ),
            remediation_hint: Some(
                "Configure openssl.cafile and curl.cainfo in each managed php.ini to point to MyEnv's combined CA bundle."
                    .to_string(),
            ),
        }
    }
}

fn collect_php_ini_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_php_ini_files(&path, depth + 1, out);
        } else if file_type.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.eq_ignore_ascii_case("php.ini") {
                    out.push(path);
                }
            }
        }
    }
}

fn parse_php_ini_ca_directives(content: &str) -> (Option<String>, Option<String>) {
    let mut openssl_cafile = None;
    let mut curl_cainfo = None;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value_part)) = trimmed.split_once('=') else {
            continue;
        };
        let key_norm = key.trim().to_ascii_lowercase();
        let val = strip_ini_quotes_and_comments(value_part);
        if val.is_empty() {
            continue;
        }
        if key_norm == "openssl.cafile" {
            openssl_cafile = Some(val);
        } else if key_norm == "curl.cainfo" {
            curl_cainfo = Some(val);
        }
    }

    (openssl_cafile, curl_cainfo)
}

fn strip_ini_quotes_and_comments(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return rest[..end].trim().to_string();
        }
    }
    if let Some(rest) = trimmed.strip_prefix('\'') {
        if let Some(end) = rest.find('\'') {
            return rest[..end].trim().to_string();
        }
    }
    trimmed.split(';').next().unwrap_or("").trim().to_string()
}

fn inspect_git_ssl_cainfo(
    gitconfig_path: Option<&Path>,
    root_ca_path: &Path,
    expected_sha256: Option<&str>,
    windows_trusted: bool,
) -> CaRuntimeStatus {
    let display_name = CaRuntimeId::GitSslCainfo.display_name().to_string();
    let Some(path) = gitconfig_path else {
        return CaRuntimeStatus {
            runtime: CaRuntimeId::GitSslCainfo,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: "Unable to resolve USERPROFILE/.gitconfig path".to_string(),
            remediation_hint: Some(
                "Configure git config --global http.sslBackend schannel or http.sslCAInfo."
                    .to_string(),
            ),
        };
    };

    if !path.is_file() {
        return CaRuntimeStatus {
            runtime: CaRuntimeId::GitSslCainfo,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: format!("Git config '{}' not found", path.display()),
            remediation_hint: Some(
                "Configure http.sslBackend = schannel or http.sslCAInfo in ~/.gitconfig."
                    .to_string(),
            ),
        };
    }

    let Ok(raw) = fs::read_to_string(path) else {
        return CaRuntimeStatus {
            runtime: CaRuntimeId::GitSslCainfo,
            display_name,
            state: CaTrustState::Unknown,
            detail: format!("Failed reading Git config '{}'", path.display()),
            remediation_hint: None,
        };
    };

    let (ssl_backend, ssl_cainfo) = parse_gitconfig_http_ssl(&raw);

    if ssl_backend
        .as_deref()
        .is_some_and(|b| b.eq_ignore_ascii_case("schannel"))
    {
        if windows_trusted {
            return CaRuntimeStatus {
                runtime: CaRuntimeId::GitSslCainfo,
                display_name,
                state: CaTrustState::Trusted,
                detail: "Git uses http.sslBackend = schannel and Windows Root CA is trusted"
                    .to_string(),
                remediation_hint: None,
            };
        }
        return CaRuntimeStatus {
            runtime: CaRuntimeId::GitSslCainfo,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: "Git uses http.sslBackend = schannel, awaiting Windows Root CA trust"
                .to_string(),
            remediation_hint: Some(
                "Trust MyEnv Root CA in Windows Trusted Root Store.".to_string(),
            ),
        };
    }

    if let Some(cainfo) = ssl_cainfo {
        if ca_path_matches_root(Path::new(&cainfo), root_ca_path, expected_sha256) {
            return CaRuntimeStatus {
                runtime: CaRuntimeId::GitSslCainfo,
                display_name,
                state: CaTrustState::Trusted,
                detail: format!("Git http.sslCAInfo trusts MyEnv Root CA ({cainfo})"),
                remediation_hint: None,
            };
        }
        return CaRuntimeStatus {
            runtime: CaRuntimeId::GitSslCainfo,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: format!("Git http.sslCAInfo points to '{cainfo}', missing MyEnv Root CA"),
            remediation_hint: Some(
                "Set http.sslBackend = schannel or point http.sslCAInfo to MyEnv's combined CA bundle."
                    .to_string(),
            ),
        };
    }

    CaRuntimeStatus {
        runtime: CaRuntimeId::GitSslCainfo,
        display_name,
        state: CaTrustState::NotTrusted,
        detail: "Git .gitconfig has neither http.sslBackend=schannel nor http.sslCAInfo"
            .to_string(),
        remediation_hint: Some(
            "Configure http.sslBackend = schannel or http.sslCAInfo in ~/.gitconfig.".to_string(),
        ),
    }
}

fn parse_gitconfig_http_ssl(content: &str) -> (Option<String>, Option<String>) {
    let mut in_http_section = false;
    let mut ssl_backend = None;
    let mut ssl_cainfo = None;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let section = trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase();
            in_http_section = section == "http";
            continue;
        }
        if !in_http_section {
            continue;
        }
        let Some((key, value_part)) = trimmed.split_once('=') else {
            continue;
        };
        let key_norm = key.trim().to_ascii_lowercase();
        let val = strip_ini_quotes_and_comments(value_part);
        if val.is_empty() {
            continue;
        }
        if key_norm == "sslbackend" {
            ssl_backend = Some(val);
        } else if key_norm == "sslcainfo" {
            ssl_cainfo = Some(val);
        }
    }

    (ssl_backend, ssl_cainfo)
}

fn inspect_python_ssl_cert_file(
    ssl_cert_file: Option<&str>,
    requests_ca_bundle: Option<&str>,
    root_ca_path: &Path,
    expected_sha256: Option<&str>,
) -> CaRuntimeStatus {
    let display_name = CaRuntimeId::PythonSslCertFile.display_name().to_string();

    let ssl_cert_clean = ssl_cert_file.map(str::trim).filter(|s| !s.is_empty());
    let req_bundle_clean = requests_ca_bundle.map(str::trim).filter(|s| !s.is_empty());

    if ssl_cert_clean.is_none() && req_bundle_clean.is_none() {
        return CaRuntimeStatus {
            runtime: CaRuntimeId::PythonSslCertFile,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: "Neither SSL_CERT_FILE nor REQUESTS_CA_BUNDLE is configured".to_string(),
            remediation_hint: Some(format!(
                "Set SSL_CERT_FILE and REQUESTS_CA_BUNDLE to '{}' or MyEnv's combined CA bundle.",
                root_ca_path.display()
            )),
        };
    }

    let ssl_ok =
        ssl_cert_clean.map(|p| ca_path_matches_root(Path::new(p), root_ca_path, expected_sha256));
    let req_ok =
        req_bundle_clean.map(|p| ca_path_matches_root(Path::new(p), root_ca_path, expected_sha256));

    let any_trusted = ssl_ok == Some(true) || req_ok == Some(true);
    let any_mismatch = ssl_ok == Some(false) || req_ok == Some(false);

    if any_trusted && !any_mismatch {
        let active = match (ssl_cert_clean, req_bundle_clean) {
            (Some(a), Some(b)) => format!("SSL_CERT_FILE={a}, REQUESTS_CA_BUNDLE={b}"),
            (Some(a), None) => format!("SSL_CERT_FILE={a}"),
            (None, Some(b)) => format!("REQUESTS_CA_BUNDLE={b}"),
            (None, None) => unreachable!(),
        };
        CaRuntimeStatus {
            runtime: CaRuntimeId::PythonSslCertFile,
            display_name,
            state: CaTrustState::Trusted,
            detail: format!("Python CA env trusts MyEnv Root CA ({active})"),
            remediation_hint: None,
        }
    } else {
        CaRuntimeStatus {
            runtime: CaRuntimeId::PythonSslCertFile,
            display_name,
            state: CaTrustState::NotTrusted,
            detail: format!(
                "Python CA env does not include MyEnv Root CA (SSL_CERT_FILE={:?}, REQUESTS_CA_BUNDLE={:?})",
                ssl_cert_clean, req_bundle_clean
            ),
            remediation_hint: Some(
                "Point SSL_CERT_FILE and REQUESTS_CA_BUNDLE to MyEnv's combined CA bundle."
                    .to_string(),
            ),
        }
    }
}

fn ca_path_matches_root(
    configured_path: &Path,
    root_ca_path: &Path,
    expected_sha256: Option<&str>,
) -> bool {
    if paths_equal_normalized(configured_path, root_ca_path) {
        return true;
    }
    if let Some(target_fp) = expected_sha256 {
        if configured_path.is_file() {
            if let Ok(raw) = fs::read_to_string(configured_path) {
                if pem_bundle_contains_sha256(&raw, target_fp) {
                    return true;
                }
            }
        }
    }
    false
}

fn pem_bundle_contains_sha256(raw_pem: &str, expected_sha256: &str) -> bool {
    let Ok(blocks) = pem::parse_many(raw_pem) else {
        return false;
    };
    blocks.iter().any(|block| {
        block.tag().eq_ignore_ascii_case("CERTIFICATE")
            && sha256_hex_upper(block.contents()).eq_ignore_ascii_case(expected_sha256)
    })
}

fn read_first_cert_sha256(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    let block = pem::parse(&raw).ok()?;
    if !block.tag().eq_ignore_ascii_case("CERTIFICATE") {
        return None;
    }
    Some(sha256_hex_upper(block.contents()))
}

fn paths_equal_normalized(a: &Path, b: &Path) -> bool {
    normalize_path_str(a) == normalize_path_str(b)
}

fn normalize_path_str(path: &Path) -> String {
    let norm = path.to_string_lossy().replace('\\', "/");
    let trimmed = norm.trim().trim_end_matches('/');
    if cfg!(windows) {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed.to_string()
    }
}

fn sha256_hex_upper(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode_upper(digest)
}

fn current_offset_datetime() -> OffsetDateTime {
    let dt = OffsetDateTime::from(SystemTime::now());
    dt.replace_nanosecond(0).unwrap_or(dt)
}

fn format_offset_datetime_rfc3339(dt: OffsetDateTime) -> String {
    dt.format(&Rfc3339).unwrap_or_else(|_| utc_now_rfc3339())
}

fn write_file_atomic(path: &Path, bytes: &[u8]) -> MyEnvResult<()> {
    validate_local_path_no_reparse(path)?;
    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Output path has no parent directory: {}", path.display()),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(format!("Failed creating directory {}", parent.display()), e)
    })?;
    validate_local_path_no_reparse(parent)?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("cert.pem");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temporary file {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed atomically replacing {}", path.display()),
            rename_err,
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use x509_parser::extensions::{GeneralName, ParsedExtension};

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn ensure_root_ca_creates_valid_10_year_ca_and_is_idempotent() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ssl-ca-{}", new_uuid_v4())));
        let mgr = SslManager::new();

        let first = mgr.ensure_root_ca(&dir.0).unwrap();
        assert!(first.cert_path.is_file());
        assert!(first.key_path.is_file());
        assert_eq!(first.subject_cn, ROOT_CA_COMMON_NAME);
        assert_eq!(first.sha256_thumbprint.len(), 64);

        // Verify X.509 properties of generated Root CA
        let pem_raw = fs::read_to_string(&first.cert_path).unwrap();
        let parsed_pem = pem::parse(&pem_raw).unwrap();
        let (_, x509) = x509_parser::parse_x509_certificate(parsed_pem.contents()).unwrap();
        assert!(x509.is_ca());
        let has_pathlen_zero = x509.iter_extensions().any(|ext| {
            matches!(
                ext.parsed_extension(),
                ParsedExtension::BasicConstraints(bc) if bc.ca && bc.path_len_constraint == Some(0)
            )
        });
        assert!(
            has_pathlen_zero,
            "Root CA must enforce BasicConstraints pathLenConstraint=0"
        );
        assert!(verify_x509_ca_certificate_der(parsed_pem.contents()).is_ok());

        let has_key_cert_sign_and_crl = x509.iter_extensions().any(|ext| {
            matches!(
                ext.parsed_extension(),
                ParsedExtension::KeyUsage(ku) if ku.key_cert_sign() && ku.crl_sign()
            )
        });
        assert!(has_key_cert_sign_and_crl);

        let validity_days = (x509.validity().not_after.timestamp()
            - x509.validity().not_before.timestamp())
            / 86_400;
        assert!(
            (3649..=3652).contains(&validity_days),
            "Expected ~10-year Root CA validity, got {validity_days} days"
        );

        // Second call must reuse the exact same CA without regenerating
        let second = mgr.ensure_root_ca(&dir.0).unwrap();
        assert_eq!(first, second);
    }

    #[test]
    fn issue_site_cert_generates_valid_san_leaf_signed_by_root_ca() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ssl-site-{}", new_uuid_v4())));
        let mgr = SslManager::new();

        let root = mgr.ensure_root_ca(&dir.0).unwrap();
        let leaf = mgr
            .issue_site_cert(
                &dir.0,
                "shop.test",
                &["api.shop.test".to_string(), "127.0.0.1".to_string()],
            )
            .unwrap();

        assert!(leaf.cert_path.is_file());
        assert!(leaf.key_path.is_file());
        assert_eq!(
            leaf.sans,
            vec!["shop.test", "*.shop.test", "api.shop.test", "127.0.0.1"]
        );

        let leaf_pem = fs::read_to_string(&leaf.cert_path).unwrap();
        let leaf_key_pem = fs::read_to_string(&leaf.key_path).unwrap();
        assert!(leaf_pem.contains("BEGIN CERTIFICATE"));
        assert!(leaf_key_pem.contains("BEGIN PRIVATE KEY"));

        let parsed_pem = pem::parse(&leaf_pem).unwrap();
        let (_, x509) = x509_parser::parse_x509_certificate(parsed_pem.contents()).unwrap();
        assert!(!x509.is_ca());

        // Issuer CN matches Root CA
        let issuer_cn = x509
            .issuer()
            .iter_common_name()
            .filter_map(|a| a.as_str().ok())
            .next()
            .unwrap();
        assert_eq!(issuer_cn, root.subject_cn);

        // EKU includes ServerAuth
        let has_server_auth = x509.iter_extensions().any(|ext| {
            matches!(
                ext.parsed_extension(),
                ParsedExtension::ExtendedKeyUsage(eku) if eku.server_auth
            )
        });
        assert!(has_server_auth);

        // SAN extension contains domain, wildcard, extra DNS, and IP
        let mut dns_sans = Vec::new();
        let mut ip_sans = Vec::new();
        for ext in x509.iter_extensions() {
            if let ParsedExtension::SubjectAlternativeName(san) = ext.parsed_extension() {
                for name in &san.general_names {
                    match name {
                        GeneralName::DNSName(d) => dns_sans.push((*d).to_string()),
                        GeneralName::IPAddress(bytes) if bytes.len() == 4 => {
                            ip_sans.push(format!(
                                "{}.{}.{}.{}",
                                bytes[0], bytes[1], bytes[2], bytes[3]
                            ));
                        }
                        _ => {}
                    }
                }
            }
        }
        assert!(dns_sans.contains(&"shop.test".to_string()));
        assert!(dns_sans.contains(&"*.shop.test".to_string()));
        assert!(dns_sans.contains(&"api.shop.test".to_string()));
        assert!(ip_sans.contains(&"127.0.0.1".to_string()));

        // Reject invalid/traversal domains
        let bad = mgr
            .issue_site_cert(&dir.0, "../evil.test", &[])
            .unwrap_err();
        assert_eq!(bad.code, ErrorCode::ErrVhostInvalid);
    }

    #[test]
    fn renew_all_site_certs_and_build_combined_ca_bundle() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ssl-renew-{}", new_uuid_v4())));
        let mgr = SslManager::new();

        let root = mgr.ensure_root_ca(&dir.0).unwrap();
        let initial_a = mgr.issue_site_cert(&dir.0, "alpha.test", &[]).unwrap();

        let renewed = mgr
            .renew_all_site_certs(&dir.0, &["alpha.test".to_string(), "beta.test".to_string()])
            .unwrap();
        assert_eq!(renewed.len(), 2);
        assert_eq!(renewed[0].domain, "alpha.test");
        assert_eq!(renewed[1].domain, "beta.test");
        assert_ne!(renewed[0].sha256_thumbprint, initial_a.sha256_thumbprint);

        // Build combined CA bundle merging an extra PEM cert + Root CA (with dedup)
        let bundle_path = dir.0.join("ca").join("MyEnv-CA-Bundle.pem");
        let built = mgr
            .build_combined_ca_bundle(
                &[renewed[0].cert_path.clone(), root.cert_path.clone()],
                &root.cert_path,
                &bundle_path,
            )
            .unwrap();
        assert_eq!(built, bundle_path);

        let bundle_raw = fs::read_to_string(&bundle_path).unwrap();
        let parsed_blocks = pem::parse_many(&bundle_raw).unwrap();
        // Should contain exactly 2 unique certs (alpha.test + MyEnv Root CA), not 3
        assert_eq!(parsed_blocks.len(), 2);
        assert!(pem_bundle_contains_sha256(
            &bundle_raw,
            &root.sha256_thumbprint
        ));
    }

    #[tokio::test]
    async fn async_ssl_wrappers_serialize_mutations_cleanly() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ssl-async-{}", new_uuid_v4())));
        let mgr = SslManager::new();

        let root = mgr.ensure_root_ca_async(dir.0.clone()).await.unwrap();
        let site = mgr
            .issue_site_cert_async(dir.0.clone(), "async.test".to_string(), vec![])
            .await
            .unwrap();
        assert!(root.cert_path.is_file());
        assert!(site.cert_path.is_file());
    }

    #[test]
    fn live_ca_trust_matrix_returns_all_six_runtimes_and_runtime_detectors_match() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ssl-matrix-{}", new_uuid_v4())));
        let certs_dir = dir.0.join("certs");
        let mgr = SslManager::new();
        let root = mgr.ensure_root_ca(&certs_dir).unwrap();
        let bundle_path = certs_dir.join("ca").join("MyEnv-CA-Bundle.pem");
        mgr.build_combined_ca_bundle(&[], &root.cert_path, &bundle_path)
            .unwrap();

        // Populate a managed php.ini under temp data_dir/services/php/8.4.5/php.ini
        let php_dir = dir.0.join("services").join("php").join("8.4.5");
        fs::create_dir_all(&php_dir).unwrap();
        let php_ini = format!(
            "; Managed PHP config\r\nopenssl.cafile = \"{}\"\r\ncurl.cainfo = \"{}\"\r\n",
            bundle_path.display(),
            bundle_path.display()
        );
        fs::write(php_dir.join("php.ini"), php_ini).unwrap();

        // Live inspection across all 6 runtimes must succeed without panicking
        let matrix = inspect_ca_trust_matrix(&root.cert_path, &dir.0);
        assert!(matrix.root_ca_exists);
        assert_eq!(
            matrix.root_ca_sha256.as_deref(),
            Some(root.sha256_thumbprint.as_str())
        );
        assert_eq!(matrix.runtimes.len(), 6);

        let ids: Vec<CaRuntimeId> = matrix.runtimes.iter().map(|r| r.runtime).collect();
        assert_eq!(ids, CaRuntimeId::ALL);

        // Managed PHP php.ini created above must report Trusted
        let php_row = matrix
            .runtimes
            .iter()
            .find(|r| r.runtime == CaRuntimeId::PhpOpensslCafile)
            .unwrap();
        assert_eq!(php_row.state, CaTrustState::Trusted);

        // Deterministic unit checks for Node, Git, Python, and Firefox policies.json
        let node_ok = inspect_node_extra_ca_certs(
            Some(&bundle_path.to_string_lossy()),
            &root.cert_path,
            Some(&root.sha256_thumbprint),
        );
        assert_eq!(node_ok.state, CaTrustState::Trusted);

        let gitconfig_path = dir.0.join(".gitconfig");
        fs::write(
            &gitconfig_path,
            format!("[http]\n\tsslCAInfo = \"{}\"\n", bundle_path.display()),
        )
        .unwrap();
        let git_ok = inspect_git_ssl_cainfo(
            Some(&gitconfig_path),
            &root.cert_path,
            Some(&root.sha256_thumbprint),
            false,
        );
        assert_eq!(git_ok.state, CaTrustState::Trusted);

        fs::write(&gitconfig_path, "[http]\n\tsslBackend = schannel\n").unwrap();
        let git_schannel_trusted = inspect_git_ssl_cainfo(
            Some(&gitconfig_path),
            &root.cert_path,
            Some(&root.sha256_thumbprint),
            true,
        );
        assert_eq!(git_schannel_trusted.state, CaTrustState::Trusted);

        let py_ok = inspect_python_ssl_cert_file(
            Some(&bundle_path.to_string_lossy()),
            Some(&root.cert_path.to_string_lossy()),
            &root.cert_path,
            Some(&root.sha256_thumbprint),
        );
        assert_eq!(py_ok.state, CaTrustState::Trusted);

        assert!(firefox_policies_json_enables_trust(
            r#"{"policies":{"Certificates":{"ImportEnterpriseRoots":true}}}"#,
            &root.cert_path
        ));
    }

    #[test]
    fn ssl_validation_rejects_broad_wildcards_and_windows_reserved_device_names() {
        // Broad TLD wildcards MUST be rejected
        for bad_san in ["*.com", "*.test", "*.", "*", "*.local"] {
            let err = validate_san_value(bad_san).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrVhostInvalid,
                "Expected ErrVhostInvalid for broad wildcard SAN '{bad_san}'"
            );
        }

        // Scoped multi-label wildcards and loopback IPs MUST succeed
        for good_san in ["*.shop.test", "*.api.shop.test", "127.0.0.1", "::1"] {
            assert!(
                validate_san_value(good_san).is_ok(),
                "Expected valid SAN '{good_san}'"
            );
        }

        // Windows reserved DOS device names MUST be rejected both bare and prefixed
        for reserved in [
            "con",
            "CON",
            "con.test",
            "nul",
            "nul.test",
            "aux",
            "aux.test",
            "prn",
            "prn.test",
            "com1",
            "com9",
            "com1.test",
            "lpt1",
            "lpt9",
            "lpt9.test",
        ] {
            let err = validate_domain_name(reserved).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrVhostInvalid,
                "Expected ErrVhostInvalid for reserved device name '{reserved}'"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn ensure_root_ca_applies_protected_owner_only_ntfs_dacl_to_ca_dir_and_key() {
        use std::os::windows::ffi::OsStrExt;
        use std::ptr;
        use windows_sys::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
        use windows_sys::Win32::Security::Authorization::{
            ConvertSecurityDescriptorToStringSecurityDescriptorW, GetNamedSecurityInfoW,
            SDDL_REVISION_1, SE_FILE_OBJECT,
        };
        use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR};

        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ssl-dacl-{}", new_uuid_v4())));
        let mgr = SslManager::new();
        let root = mgr.ensure_root_ca(&dir.0).unwrap();

        for target in [dir.0.join("ca"), root.key_path.clone()] {
            let wide_path: Vec<u16> = target
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let mut sd: PSECURITY_DESCRIPTOR = ptr::null_mut();
            let status = unsafe {
                GetNamedSecurityInfoW(
                    wide_path.as_ptr(),
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    &mut sd,
                )
            };
            assert_eq!(status, ERROR_SUCCESS, "GetNamedSecurityInfoW failed");
            assert!(!sd.is_null());

            let mut sddl_ptr: *mut u16 = ptr::null_mut();
            let ok = unsafe {
                ConvertSecurityDescriptorToStringSecurityDescriptorW(
                    sd,
                    SDDL_REVISION_1,
                    DACL_SECURITY_INFORMATION,
                    &mut sddl_ptr,
                    ptr::null_mut(),
                )
            };
            unsafe {
                LocalFree(sd as HLOCAL);
            }
            assert_ne!(ok, 0);
            assert!(!sddl_ptr.is_null());

            let mut len = 0usize;
            while unsafe { *sddl_ptr.add(len) } != 0 {
                len += 1;
            }
            let sddl =
                String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(sddl_ptr, len) });
            unsafe {
                LocalFree(sddl_ptr as HLOCAL);
            }

            assert!(
                sddl.starts_with("D:P"),
                "Expected protected non-inherited DACL (D:P) on '{}', got '{sddl}'",
                target.display()
            );
            assert!(sddl.contains(";;;SY)"), "Expected SY ACE in '{sddl}'");
            assert!(sddl.contains(";;;BA)"), "Expected BA ACE in '{sddl}'");
            assert!(
                !sddl.contains(";;;WD)") && !sddl.contains(";;;BU)"),
                "Protected CA DACL must not grant Everyone/Users access: '{sddl}'"
            );
        }
    }

    #[test]
    fn list_site_certs_and_export_root_ca_cert_exports_only_public_crt() {
        let dir =
            TempDirGuard(env::temp_dir().join(format!("myenv-ssl-inventory-{}", new_uuid_v4())));
        let certs_dir = dir.0.join("certs");
        let export_dir = dir.0.join("exported");
        let mgr = SslManager::new();

        let root = mgr.ensure_root_ca(&certs_dir).unwrap();
        let shop = mgr
            .issue_site_cert(&certs_dir, "shop.test", &["api.shop.test".to_string()])
            .unwrap();
        let blog = mgr.issue_site_cert(&certs_dir, "blog.test", &[]).unwrap();

        let inventory = list_site_certs(&certs_dir).unwrap();
        assert_eq!(inventory.len(), 2);
        assert_eq!(inventory[0].domain, "blog.test");
        assert_eq!(inventory[0].sha256_thumbprint, blog.sha256_thumbprint);
        assert!(inventory[0].days_remaining >= 390);
        assert!(!inventory[0].is_expiring_soon);

        assert_eq!(inventory[1].domain, "shop.test");
        assert_eq!(inventory[1].sha256_thumbprint, shop.sha256_thumbprint);
        assert!(inventory[1].sans.contains(&"shop.test".to_string()));
        assert!(inventory[1].sans.contains(&"*.shop.test".to_string()));
        assert!(inventory[1].sans.contains(&"api.shop.test".to_string()));

        // Export Root CA certificate: MUST copy ONLY MyEnv-Root-CA.crt and NEVER MyEnv-Root-CA.key!
        let export = export_root_ca_cert(&certs_dir, &export_dir).unwrap();
        assert_eq!(export.sha256_thumbprint, root.sha256_thumbprint);
        assert!(export_dir.join(ROOT_CA_CERT_FILENAME).is_file());
        assert!(
            !export_dir.join(ROOT_CA_KEY_FILENAME).exists(),
            "Root CA private key MUST NEVER be exported"
        );
        let exported_pem = fs::read_to_string(&export.exported_path).unwrap();
        assert!(exported_pem.contains("BEGIN CERTIFICATE"));
        assert!(!exported_pem.contains("PRIVATE KEY"));
    }
}
