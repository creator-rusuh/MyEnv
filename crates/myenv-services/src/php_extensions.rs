use crate::downloader::validate_sha256_hex;
use myenv_core::config_patcher::{
    is_php_extension_enabled_in_ini, normalize_php_ext_stem, save_config_with_backup,
    toggle_php_extension_in_ini, ConfigFormat, MAX_CONFIG_RAW_BYTES,
};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::new_uuid_v4;
use myenv_core::paths::{is_metadata_reparse_or_symlink, validate_local_path_no_reparse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Expected number of built-in Windows PHP extensions in the MyEnv Phase 2 (`22B`) catalog.
pub const BUILTIN_PHP_EXTENSION_COUNT: usize = 14;

/// Maximum allowed Windows PHP extension `.dll` size during verified installation (64 MiB).
pub const MAX_PHP_EXT_DLL_BYTES: u64 = 64 * 1024 * 1024;

/// Windows PHP thread safety build variant (`NTS` for Nginx FastCGI vs `TS` for Apache module).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhpThreadSafety {
    #[serde(alias = "NTS")]
    Nts,
    #[serde(alias = "TS")]
    Ts,
}

impl PhpThreadSafety {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Nts => "nts",
            Self::Ts => "ts",
        }
    }
}

/// Windows MSVC compiler ABI pairing (`VS16` for PHP 8.1–8.3, `VS17` for PHP 8.4+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhpCompiler {
    #[serde(alias = "VS16")]
    Vs16,
    #[serde(alias = "VS17")]
    Vs17,
}

impl PhpCompiler {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vs16 => "vs16",
            Self::Vs17 => "vs17",
        }
    }
}

/// Build metadata describing a specific downloadable or local `.dll` artifact for strict
/// ABI compatibility verification (`AC-SVC-01`, `AC-SVC-02`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpDllBuildSpec {
    pub php_major_minor: String,
    pub thread_safety: PhpThreadSafety,
    pub compiler: PhpCompiler,
    pub arch: String,
    pub sha256: String,
}

/// Single Windows PHP extension catalog entry matching the locked Phase 2 IPC contract (`22B`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpExtensionEntry {
    pub id: String,
    pub name: String,
    pub dll_name: String,
    pub directive: String,
    pub category: String,
    pub description: String,
    pub is_zend: bool,
    pub bundled: bool,
    pub supported_php_minors: Vec<String>,
    pub supported_thread_safety: Vec<PhpThreadSafety>,
    pub supported_compilers: Vec<PhpCompiler>,
    pub arch: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    pub installed: bool,
    pub enabled: bool,
    pub compatible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incompatibility_reason: Option<String>,
}

/// Complete Windows PHP `.dll` extension catalog response for a given PHP runtime installation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpExtensionCatalogResponse {
    pub php_version: String,
    pub php_major_minor: String,
    pub thread_safety: PhpThreadSafety,
    pub compiler: PhpCompiler,
    pub arch: String,
    pub php_dir: PathBuf,
    pub php_ini_path: PathBuf,
    pub extensions: Vec<PhpExtensionEntry>,
}

/// Result returned when toggling a Windows PHP extension in `php.ini`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpExtensionToggleResult {
    pub extension_id: String,
    pub dll_name: String,
    pub is_zend: bool,
    pub enabled: bool,
    pub php_ini_path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_path: Option<PathBuf>,
    pub patched_content: String,
    pub restart_required: bool,
}

struct BuiltinExtDef {
    id: &'static str,
    name: &'static str,
    dll_name: &'static str,
    category: &'static str,
    description: &'static str,
    is_zend: bool,
    bundled: bool,
    download_url: Option<&'static str>,
}

const BUILTIN_EXT_DEFS: &[BuiltinExtDef] = &[
    BuiltinExtDef {
        id: "xdebug",
        name: "Xdebug",
        dll_name: "php_xdebug.dll",
        category: "debugging",
        description: "Step debugger, profiler, and stack-trace diagnostics (Zend extension; paired with on-demand pool 9600-9699).",
        is_zend: true,
        bundled: false,
        download_url: Some("https://xdebug.org/download"),
    },
    BuiltinExtDef {
        id: "redis",
        name: "PhpRedis",
        dll_name: "php_redis.dll",
        category: "cache",
        description: "Native C Redis client for high-throughput Laravel queues, cache, and sessions.",
        is_zend: false,
        bundled: false,
        download_url: Some("https://downloads.php.net/~windows/pecl/releases/redis/"),
    },
    BuiltinExtDef {
        id: "imagick",
        name: "Imagick",
        dll_name: "php_imagick.dll",
        category: "graphics",
        description: "ImageMagick wrapper for advanced image resizing, PDF thumbnails, and WebP/AVIF transforms.",
        is_zend: false,
        bundled: false,
        download_url: Some("https://downloads.php.net/~windows/pecl/releases/imagick/"),
    },
    BuiltinExtDef {
        id: "intl",
        name: "Intl (ICU)",
        dll_name: "php_intl.dll",
        category: "core",
        description: "Internationalization extension (ICU) required by Laravel, Symfony, and Filament.",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "gd",
        name: "GD Graphics",
        dll_name: "php_gd.dll",
        category: "graphics",
        description: "Built-in 2D image creation and manipulation library (PNG, JPEG, WebP, AVIF).",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "pdo_mysql",
        name: "PDO MySQL",
        dll_name: "php_pdo_mysql.dll",
        category: "database",
        description: "PHP Data Objects driver for MySQL (:3306) and MariaDB (:3307).",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "pdo_pgsql",
        name: "PDO PostgreSQL",
        dll_name: "php_pdo_pgsql.dll",
        category: "database",
        description: "PHP Data Objects driver for PostgreSQL (:5432).",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "sqlite3",
        name: "SQLite3",
        dll_name: "php_sqlite3.dll",
        category: "database",
        description: "Native SQLite3 database driver for local file-based databases and test suites.",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "mbstring",
        name: "Multibyte String",
        dll_name: "php_mbstring.dll",
        category: "core",
        description: "UTF-8 and multibyte string handling required by modern PHP frameworks.",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "opcache",
        name: "OPcache",
        dll_name: "php_opcache.dll",
        category: "performance",
        description: "Bytecode caching and JIT compiler engine (Zend extension).",
        is_zend: true,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "curl",
        name: "cURL",
        dll_name: "php_curl.dll",
        category: "network",
        description: "HTTP/HTTPS transfer client configured with MyEnv Local CA trust bundle.",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "zip",
        name: "Zip Archive",
        dll_name: "php_zip.dll",
        category: "core",
        description: "ZIP archive reader/writer required by Composer, Excel exports, and package installers.",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "bcmath",
        name: "BCMath",
        dll_name: "php_bcmath.dll",
        category: "core",
        description: "Arbitrary-precision decimal arithmetic for financial and invoice calculations.",
        is_zend: false,
        bundled: true,
        download_url: None,
    },
    BuiltinExtDef {
        id: "igbinary",
        name: "igbinary",
        dll_name: "php_igbinary.dll",
        category: "serialization",
        description: "Compact binary serializer accelerating PhpRedis cache and session payloads.",
        is_zend: false,
        bundled: false,
        download_url: Some("https://downloads.php.net/~windows/pecl/releases/igbinary/"),
    },
];

/// Returns the 14 built-in Windows PHP `.dll` catalog templates (`22B`).
pub fn builtin_php_extension_catalog() -> Vec<PhpExtensionEntry> {
    BUILTIN_EXT_DEFS
        .iter()
        .map(|def| PhpExtensionEntry {
            id: def.id.to_string(),
            name: def.name.to_string(),
            dll_name: def.dll_name.to_string(),
            directive: if def.is_zend {
                "zend_extension".to_string()
            } else {
                "extension".to_string()
            },
            category: def.category.to_string(),
            description: def.description.to_string(),
            is_zend: def.is_zend,
            bundled: def.bundled,
            supported_php_minors: vec![
                "8.1".to_string(),
                "8.2".to_string(),
                "8.3".to_string(),
                "8.4".to_string(),
            ],
            supported_thread_safety: vec![PhpThreadSafety::Nts, PhpThreadSafety::Ts],
            supported_compilers: vec![PhpCompiler::Vs16, PhpCompiler::Vs17],
            arch: "x64".to_string(),
            sha256: None,
            download_url: def.download_url.map(str::to_string),
            installed: false,
            enabled: false,
            compatible: true,
            incompatibility_reason: None,
        })
        .collect()
}

/// Extracts `major.minor` from a PHP version string (e.g. `"8.4.5"` -> `"8.4"`, `"8.3"` -> `"8.3"`).
pub fn parse_php_major_minor(version: &str) -> MyEnvResult<String> {
    let clean = version.trim().trim_start_matches('v');
    let mut parts = clean.split('.');
    let Some(major) = parts.next() else {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid PHP version '{version}'"),
        ));
    };
    let Some(minor) = parts.next() else {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("PHP version '{version}' must include major.minor (e.g. 8.4.5)"),
        ));
    };
    let minor_digits: String = minor.chars().take_while(|c| c.is_ascii_digit()).collect();
    if major.is_empty() || minor_digits.is_empty() || !major.bytes().all(|b| b.is_ascii_digit()) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid PHP major.minor version '{version}'"),
        ));
    }
    Ok(format!("{major}.{minor_digits}"))
}

/// Returns the required official Windows MSVC compiler ABI for a PHP major.minor release:
/// - PHP `8.1`, `8.2`, `8.3` -> `VS16`
/// - PHP `8.4`, `8.5` -> `VS17`
pub fn required_compiler_for_php_minor(php_major_minor: &str) -> MyEnvResult<PhpCompiler> {
    match php_major_minor.trim() {
        "8.1" | "8.2" | "8.3" => Ok(PhpCompiler::Vs16),
        "8.4" | "8.5" => Ok(PhpCompiler::Vs17),
        other => Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Unsupported Windows PHP ABI series '{other}'; MyEnv Windows catalog supports PHP 8.1-8.3 (VS16) and 8.4+ (VS17)"
            ),
        )
        .with_detail(
            "incompatibilityReason",
            Value::String(format!("Unsupported PHP major.minor '{other}'")),
        )),
    }
}

/// Detects PHP thread safety (`TS` vs `NTS`) from an installation directory on disk.
///
/// Checks for regular non-reparse `php8ts.dll` / `php7ts.dll` (or `-ts` folder hint) -> `Ts`;
/// otherwise `Nts`.
pub fn detect_php_thread_safety(php_dir: &Path) -> PhpThreadSafety {
    if let Some(detected) = detect_on_disk_php_thread_safety_marker(php_dir) {
        return detected;
    }
    let dir_lower = php_dir
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if dir_lower.contains("-ts") && !dir_lower.contains("-nts") {
        PhpThreadSafety::Ts
    } else {
        PhpThreadSafety::Nts
    }
}

fn is_regular_non_reparse_file(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| m.is_file() && !is_metadata_reparse_or_symlink(&m))
        .unwrap_or(false)
}

/// Returns `Some(Ts)` or `Some(Nts)` whenever concrete on-disk `php8ts.dll`/`php7ts.dll` or
/// `php8.dll`/`php7.dll` binaries exist inside `php_dir`.
fn detect_on_disk_php_thread_safety_marker(php_dir: &Path) -> Option<PhpThreadSafety> {
    if is_regular_non_reparse_file(&php_dir.join("php8ts.dll"))
        || is_regular_non_reparse_file(&php_dir.join("php7ts.dll"))
    {
        return Some(PhpThreadSafety::Ts);
    }
    if is_regular_non_reparse_file(&php_dir.join("php8.dll"))
        || is_regular_non_reparse_file(&php_dir.join("php7.dll"))
    {
        return Some(PhpThreadSafety::Nts);
    }
    None
}

/// Cross-checks a requested/overridden `PhpThreadSafety` against on-disk `php8.dll` / `php8ts.dll`
/// binaries whenever present in `php_dir`, rejecting mismatched overrides with `ErrConfigSyntaxInvalid`.
fn enforce_on_disk_thread_safety(php_dir: &Path, requested_ts: PhpThreadSafety) -> MyEnvResult<()> {
    if let Some(on_disk_ts) = detect_on_disk_php_thread_safety_marker(php_dir) {
        if on_disk_ts != requested_ts {
            let reason = format!(
                "Thread Safety override mismatch against on-disk PHP runtime in '{}': detected {}, requested {}",
                php_dir.display(),
                on_disk_ts.as_str().to_ascii_uppercase(),
                requested_ts.as_str().to_ascii_uppercase()
            );
            return Err(
                MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                    .with_hint(
                        "Match the installed PHP runtime binary (php8.dll = NTS, php8ts.dll = TS) or omit the TS/NTS override.",
                    )
                    .with_detail("incompatibilityReason", Value::String(reason)),
            );
        }
    }
    Ok(())
}

/// Strictly validates Windows PHP `.dll` compatibility across all 4 ABI axes:
/// 1. Architecture (`x64`)
/// 2. PHP `major.minor` series
/// 3. Thread Safety (`NTS` vs `TS`)
/// 4. Compiler (`VS16` for PHP 8.1–8.3 vs `VS17` for PHP 8.4+)
///
/// Returns [`ErrorCode::ErrConfigSyntaxInvalid`] with `incompatibilityReason` detail on mismatch.
pub fn validate_php_extension_compatibility(
    ext: &PhpExtensionEntry,
    php_major_minor: &str,
    ts: PhpThreadSafety,
    compiler: PhpCompiler,
    arch: &str,
) -> MyEnvResult<()> {
    let clean_arch = arch.trim().to_ascii_lowercase();
    if clean_arch != "x64" || !ext.arch.eq_ignore_ascii_case("x64") {
        let reason = format!(
            "Architecture mismatch for '{}': extension requires '{}', host runtime is '{}'",
            ext.dll_name, ext.arch, arch
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_hint("Use a 64-bit (x64) Windows PHP runtime and matching x64 extension DLL.")
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    if !ext
        .supported_php_minors
        .iter()
        .any(|m| m.eq_ignore_ascii_case(php_major_minor))
    {
        let reason = format!(
            "PHP version mismatch for '{}': PHP {} is not in supported series [{}]",
            ext.dll_name,
            php_major_minor,
            ext.supported_php_minors.join(", ")
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_hint(
                    "Select a matching PHP major.minor release or compatible extension build.",
                )
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    let expected_compiler = required_compiler_for_php_minor(php_major_minor)?;
    if compiler != expected_compiler {
        let reason = format!(
            "Compiler ABI mismatch for '{}' on PHP {}: expected {}, got {}",
            ext.dll_name,
            php_major_minor,
            expected_compiler.as_str().to_ascii_uppercase(),
            compiler.as_str().to_ascii_uppercase()
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_hint(format!(
                    "PHP {} requires {} binaries on Windows x64.",
                    php_major_minor,
                    expected_compiler.as_str().to_ascii_uppercase()
                ))
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    if !ext.supported_compilers.contains(&compiler) {
        let reason = format!(
            "Compiler mismatch for '{}': {} build is unavailable for this extension",
            ext.dll_name,
            compiler.as_str().to_ascii_uppercase()
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_hint("Choose an extension build compiled with the same MSVC toolset as PHP.")
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    if !ext.supported_thread_safety.contains(&ts) {
        let supported: Vec<&str> = ext
            .supported_thread_safety
            .iter()
            .map(|t| t.as_str())
            .collect();
        let reason = format!(
            "Thread Safety mismatch for '{}': PHP runtime is {} but extension only supports [{}]",
            ext.dll_name,
            ts.as_str().to_ascii_uppercase(),
            supported.join(", ").to_ascii_uppercase()
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_hint(
                    "Match NTS builds for Nginx FastCGI and TS builds for Apache module mode.",
                )
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    Ok(())
}

/// Validates that a concrete `.dll` artifact's build metadata matches the target PHP runtime ABI
/// AND has a syntactically valid 64-hex SHA-256 checksum (`AC-SVC-01`, `AC-SVC-02`).
pub fn validate_dll_artifact_match(
    artifact: &PhpDllBuildSpec,
    target_php_minor: &str,
    target_ts: PhpThreadSafety,
    target_compiler: PhpCompiler,
    target_arch: &str,
) -> MyEnvResult<()> {
    validate_sha256_hex(&artifact.sha256)?;

    if !artifact.arch.eq_ignore_ascii_case(target_arch) || !target_arch.eq_ignore_ascii_case("x64")
    {
        let reason = format!(
            "DLL architecture mismatch: artifact is '{}', PHP runtime is '{}'",
            artifact.arch, target_arch
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    if artifact.php_major_minor != target_php_minor {
        let reason = format!(
            "DLL PHP version mismatch: artifact is for PHP {}, target runtime is PHP {}",
            artifact.php_major_minor, target_php_minor
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    if artifact.thread_safety != target_ts {
        let reason = format!(
            "DLL Thread Safety mismatch: artifact is {}, target PHP runtime is {}",
            artifact.thread_safety.as_str().to_ascii_uppercase(),
            target_ts.as_str().to_ascii_uppercase()
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    let required_comp = required_compiler_for_php_minor(target_php_minor)?;
    if artifact.compiler != target_compiler || target_compiler != required_comp {
        let reason = format!(
            "DLL Compiler ABI mismatch: artifact is {}, target PHP {} requires {}",
            artifact.compiler.as_str().to_ascii_uppercase(),
            target_php_minor,
            required_comp.as_str().to_ascii_uppercase()
        );
        return Err(
            MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, reason.clone())
                .with_detail("incompatibilityReason", Value::String(reason)),
        );
    }

    Ok(())
}

/// Inspects `<php_dir>\ext\*.dll` and `<php_dir>\php.ini` to produce the live Windows PHP
/// extension catalog (`22B`) with real `installed`, `enabled`, and compatibility status.
pub fn list_php_extensions(
    php_dir: &Path,
    php_version: &str,
    ts_override: Option<PhpThreadSafety>,
    compiler_override: Option<PhpCompiler>,
    arch: &str,
) -> MyEnvResult<PhpExtensionCatalogResponse> {
    validate_local_path_no_reparse(php_dir)?;
    let php_ini_path = php_dir.join("php.ini");
    validate_local_path_no_reparse(&php_ini_path)?;
    validate_local_path_no_reparse(&php_dir.join("ext"))?;

    let php_major_minor = parse_php_major_minor(php_version)?;
    let thread_safety = match ts_override {
        Some(requested) => {
            enforce_on_disk_thread_safety(php_dir, requested)?;
            requested
        }
        None => detect_php_thread_safety(php_dir),
    };
    let compiler = match compiler_override {
        Some(c) => c,
        None => required_compiler_for_php_minor(&php_major_minor).unwrap_or(PhpCompiler::Vs17),
    };

    let ini_content = if is_regular_non_reparse_file(&php_ini_path) {
        read_bounded_utf8(&php_ini_path, MAX_CONFIG_RAW_BYTES).unwrap_or_default()
    } else {
        String::new()
    };

    let installed_dlls = scan_installed_ext_dlls(php_dir);
    let php_exe_present = is_regular_non_reparse_file(&php_dir.join("php.exe"));

    let mut extensions = builtin_php_extension_catalog();
    for ext in &mut extensions {
        let dll_lower = ext.dll_name.to_ascii_lowercase();
        // On Windows PHP 8.x, bcmath is statically linked in php8.dll when no separate DLL exists.
        ext.installed =
            installed_dlls.contains(&dll_lower) || (ext.id == "bcmath" && php_exe_present);
        ext.enabled = is_php_extension_enabled_in_ini(&ini_content, &ext.dll_name, ext.is_zend);

        match validate_php_extension_compatibility(
            ext,
            &php_major_minor,
            thread_safety,
            compiler,
            arch,
        ) {
            Ok(()) => {
                ext.compatible = true;
                ext.incompatibility_reason = None;
            }
            Err(err) => {
                ext.compatible = false;
                ext.incompatibility_reason = Some(err.message);
            }
        }
    }

    Ok(PhpExtensionCatalogResponse {
        php_version: php_version.to_string(),
        php_major_minor,
        thread_safety,
        compiler,
        arch: arch.to_string(),
        php_dir: php_dir.to_path_buf(),
        php_ini_path,
        extensions,
    })
}

/// Installs a non-bundled Windows PHP `.dll` into `<php_dir>\ext\<dll_name>` after enforcing
/// zero-TOCTOU single-handle SHA-256 verification, strict path/reparse checks, and full ABI
/// compatibility (`TS/NTS` cross-checked on disk, `VS16/VS17`, `PHP minor`, `x64`)
/// (`AC-SVC-01`, `AC-SVC-02`).
#[allow(clippy::too_many_arguments)]
pub fn install_php_extension_dll_verified(
    dll_source_path: &Path,
    artifact: &PhpDllBuildSpec,
    php_dir: &Path,
    php_version: &str,
    extension_id: &str,
    target_ts: PhpThreadSafety,
    target_compiler: PhpCompiler,
    target_arch: &str,
) -> MyEnvResult<PathBuf> {
    let php_major_minor = parse_php_major_minor(php_version)?;
    let ext = find_builtin_extension(extension_id)?;

    // Validate all local paths against UNC, ADS, `..`, NULs, reserved names, and reparse points
    // BEFORE any disk I/O.
    validate_local_path_no_reparse(dll_source_path)?;
    validate_local_path_no_reparse(php_dir)?;
    let ext_dir = php_dir.join("ext");
    validate_local_path_no_reparse(&ext_dir)?;
    let target_dll = ext_dir.join(&ext.dll_name);
    validate_local_path_no_reparse(&target_dll)?;

    // Cross-check target_ts against concrete on-disk php8.dll / php8ts.dll whenever present.
    enforce_on_disk_thread_safety(php_dir, target_ts)?;

    validate_php_extension_compatibility(
        &ext,
        &php_major_minor,
        target_ts,
        target_compiler,
        target_arch,
    )?;
    validate_dll_artifact_match(
        artifact,
        &php_major_minor,
        target_ts,
        target_compiler,
        target_arch,
    )?;

    // Open `dll_source_path` ONCE (locking out concurrent writers via FILE_SHARE_READ on Windows)
    // and stream-hash the exact bytes written into a sibling exclusive temp file.
    let mut src_opts = OpenOptions::new();
    src_opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 0x0000_0001;
        src_opts.share_mode(FILE_SHARE_READ);
    }

    let mut src_file = src_opts.open(dll_source_path).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed opening PHP extension DLL source '{}'",
                dll_source_path.display()
            ),
            e,
        )
    })?;

    let src_meta = src_file.metadata().map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed inspecting PHP extension DLL handle '{}'",
                dll_source_path.display()
            ),
            e,
        )
    })?;
    if !src_meta.is_file() || is_metadata_reparse_or_symlink(&src_meta) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "PHP extension DLL source '{}' is not a regular non-reparse file",
                dll_source_path.display()
            ),
        ));
    }
    if src_meta.len() > MAX_PHP_EXT_DLL_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "PHP extension DLL '{}' ({} bytes) exceeds maximum allowed size ({MAX_PHP_EXT_DLL_BYTES} bytes)",
                dll_source_path.display(),
                src_meta.len()
            ),
        ));
    }

    fs::create_dir_all(&ext_dir).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed creating PHP ext directory '{}'", ext_dir.display()),
            e,
        )
    })?;
    // Re-verify ext_dir and target_dll after create_dir_all to prevent race swaps.
    validate_local_path_no_reparse(&ext_dir)?;
    validate_local_path_no_reparse(&target_dll)?;

    let tmp_path = ext_dir.join(format!(".{}.{}.tmp", ext.dll_name, new_uuid_v4()));
    let mut tmp_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .map_err(|e| {
            MyEnvError::from_io(
                format!(
                    "Failed creating staged PHP extension DLL '{}'",
                    tmp_path.display()
                ),
                e,
            )
        })?;

    let stream_res: MyEnvResult<String> = (|| {
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 16_384];
        let mut total_bytes: u64 = 0;

        loop {
            let n = src_file.read(&mut buf).map_err(|e| {
                MyEnvError::from_io(
                    format!(
                        "Failed reading PHP extension DLL source '{}'",
                        dll_source_path.display()
                    ),
                    e,
                )
            })?;
            if n == 0 {
                break;
            }
            total_bytes = total_bytes.saturating_add(n as u64);
            if total_bytes > MAX_PHP_EXT_DLL_BYTES {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "PHP extension DLL '{}' exceeds maximum allowed size ({MAX_PHP_EXT_DLL_BYTES} bytes)",
                        dll_source_path.display()
                    ),
                ));
            }
            let chunk = &buf[..n];
            hasher.update(chunk);
            tmp_file.write_all(chunk).map_err(|e| {
                MyEnvError::from_io(
                    format!("Failed staging PHP extension DLL '{}'", tmp_path.display()),
                    e,
                )
            })?;
        }

        tmp_file.sync_all().map_err(|e| {
            MyEnvError::from_io(
                format!(
                    "Failed flushing staged PHP extension DLL '{}'",
                    tmp_path.display()
                ),
                e,
            )
        })?;
        Ok(hex::encode(hasher.finalize()))
    })();

    // Explicitly close both handles before rename or cleanup on Windows.
    drop(tmp_file);
    drop(src_file);

    let actual_sha = match stream_res {
        Ok(sha) => sha,
        Err(err) => {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }
    };

    let expected_sha = artifact.sha256.trim().to_ascii_lowercase();
    if actual_sha != expected_sha {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::new(
            ErrorCode::ErrChecksumMismatch,
            format!(
                "SHA-256 verification failed for '{}': expected {expected_sha}, got {actual_sha}",
                dll_source_path.display()
            ),
        )
        .with_hint(
            "Re-download the verified Windows PHP extension DLL from the official release catalog.",
        )
        .with_detail("expected", Value::String(expected_sha))
        .with_detail("actual", Value::String(actual_sha)));
    }

    if let Err(reparse_err) = validate_local_path_no_reparse(&target_dll) {
        let _ = fs::remove_file(&tmp_path);
        return Err(reparse_err);
    }

    if let Err(rename_err) = fs::rename(&tmp_path, &target_dll) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!(
                "Failed atomically activating PHP extension DLL '{}'",
                target_dll.display()
            ),
            rename_err,
        ));
    }

    Ok(target_dll)
}

/// Enables or disables a PHP extension in `<php_dir>\php.ini` using lossless CST span-patching
/// and atomic `.bak` save after verifying full TS/NTS, compiler, and PHP version compatibility.
pub fn toggle_php_extension(
    php_dir: &Path,
    php_version: &str,
    extension_id: &str,
    enable: bool,
    ts_override: Option<PhpThreadSafety>,
    compiler_override: Option<PhpCompiler>,
    arch: &str,
) -> MyEnvResult<PhpExtensionToggleResult> {
    validate_local_path_no_reparse(php_dir)?;
    let php_ini_path = php_dir.join("php.ini");
    validate_local_path_no_reparse(&php_ini_path)?;
    validate_local_path_no_reparse(&php_dir.join("ext"))?;

    let php_major_minor = parse_php_major_minor(php_version)?;
    let thread_safety = match ts_override {
        Some(requested) => {
            enforce_on_disk_thread_safety(php_dir, requested)?;
            requested
        }
        None => detect_php_thread_safety(php_dir),
    };
    let compiler = match compiler_override {
        Some(c) => c,
        None => required_compiler_for_php_minor(&php_major_minor)?,
    };

    let ext = find_builtin_extension(extension_id)?;
    validate_php_extension_compatibility(&ext, &php_major_minor, thread_safety, compiler, arch)?;

    let installed_dlls = scan_installed_ext_dlls(php_dir);
    let dll_present = installed_dlls.contains(&ext.dll_name.to_ascii_lowercase());
    if enable && !ext.bundled && !dll_present {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Extension '{}' ({}) is not installed in '{}'",
                ext.id,
                ext.dll_name,
                php_dir.join("ext").display()
            ),
        )
        .with_hint(format!(
            "Download and verify SHA-256 for {} ({}/{}/x64) before enabling it in php.ini.",
            ext.dll_name,
            thread_safety.as_str().to_ascii_uppercase(),
            compiler.as_str().to_ascii_uppercase()
        )));
    }

    let current_ini = if is_regular_non_reparse_file(&php_ini_path) {
        read_bounded_utf8(&php_ini_path, MAX_CONFIG_RAW_BYTES)?
    } else {
        "[PHP]\r\nextension_dir = \"ext\"\r\n".to_string()
    };

    let updated_ini =
        toggle_php_extension_in_ini(&current_ini, &ext.dll_name, ext.is_zend, enable)?;
    let saved = save_config_with_backup(&php_ini_path, &updated_ini, ConfigFormat::Ini)?;

    Ok(PhpExtensionToggleResult {
        extension_id: ext.id,
        dll_name: ext.dll_name,
        is_zend: ext.is_zend,
        enabled: enable,
        php_ini_path,
        backup_path: saved.backup_path,
        patched_content: updated_ini,
        restart_required: true,
    })
}

fn read_bounded_utf8(path: &Path, max_bytes: usize) -> MyEnvResult<String> {
    let file = File::open(path)
        .map_err(|e| MyEnvError::from_io(format!("Failed opening '{}'", path.display()), e))?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| MyEnvError::from_io(format!("Failed reading '{}'", path.display()), e))?;
    if buf.len() > max_bytes {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Configuration file '{}' exceeds maximum allowed size ({max_bytes} bytes)",
                path.display()
            ),
        ));
    }
    if buf.contains(&0) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Configuration file '{}' contains forbidden interior NUL bytes",
                path.display()
            ),
        ));
    }
    String::from_utf8(buf).map_err(|_| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Configuration file '{}' is not valid UTF-8", path.display()),
        )
    })
}

fn find_builtin_extension(extension_id: &str) -> MyEnvResult<PhpExtensionEntry> {
    let target = normalize_php_ext_stem(extension_id);
    builtin_php_extension_catalog()
        .into_iter()
        .find(|ext| {
            ext.id.eq_ignore_ascii_case(&target) || ext.dll_name.eq_ignore_ascii_case(extension_id)
        })
        .ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Unknown PHP extension '{extension_id}' in MyEnv Windows catalog"),
            )
        })
}

fn scan_installed_ext_dlls(php_dir: &Path) -> HashSet<String> {
    let mut set = HashSet::new();
    let ext_dir = php_dir.join("ext");
    let Ok(ext_meta) = fs::symlink_metadata(&ext_dir) else {
        return set;
    };
    if is_metadata_reparse_or_symlink(&ext_meta) || !ext_meta.is_dir() {
        return set;
    }

    if let Ok(entries) = fs::read_dir(&ext_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_metadata_reparse_or_symlink(&meta) || !meta.is_file() {
                continue;
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase().ends_with(".dll") {
                    set.insert(name.to_ascii_lowercase());
                }
            }
        }
    }
    set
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
    fn catalog_contains_exact_14_extensions_and_rejects_ts_nts_and_vs16_vs17_mismatches() {
        let catalog = builtin_php_extension_catalog();
        assert_eq!(catalog.len(), BUILTIN_PHP_EXTENSION_COUNT);

        // Valid PHP 8.4 + NTS + VS17 + x64 passes
        let xdebug = catalog.iter().find(|e| e.id == "xdebug").unwrap().clone();
        assert!(xdebug.is_zend);
        assert!(validate_php_extension_compatibility(
            &xdebug,
            "8.4",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x64"
        )
        .is_ok());

        // VS16 mismatch on PHP 8.4 must fail with ErrConfigSyntaxInvalid
        let vs16_on_84 = validate_php_extension_compatibility(
            &xdebug,
            "8.4",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs16,
            "x64",
        )
        .unwrap_err();
        assert_eq!(vs16_on_84.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(vs16_on_84.message.contains("VS17"));

        // VS17 mismatch on PHP 8.3 must fail with ErrConfigSyntaxInvalid
        let vs17_on_83 = validate_php_extension_compatibility(
            &xdebug,
            "8.3",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap_err();
        assert_eq!(vs17_on_83.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(vs17_on_83.message.contains("VS16"));

        // NTS-only extension entry rejects TS runtime
        let mut nts_only = xdebug.clone();
        nts_only.supported_thread_safety = vec![PhpThreadSafety::Nts];
        let ts_mismatch = validate_php_extension_compatibility(
            &nts_only,
            "8.4",
            PhpThreadSafety::Ts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap_err();
        assert_eq!(ts_mismatch.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(ts_mismatch.message.contains("Thread Safety mismatch"));

        // Non-x64 architecture rejected
        let x86_err = validate_php_extension_compatibility(
            &xdebug,
            "8.4",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x86",
        )
        .unwrap_err();
        assert_eq!(x86_err.code, ErrorCode::ErrConfigSyntaxInvalid);
    }

    #[test]
    fn verified_dll_install_enforces_sha256_and_abi_match_and_toggles_php_ini_losslessly() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-phpext-{}", new_uuid_v4())));
        let php_dir = dir.0.join("php-8.4.5");
        let ext_dir = php_dir.join("ext");
        fs::create_dir_all(&ext_dir).unwrap();
        fs::write(php_dir.join("php.exe"), b"stub").unwrap();
        fs::write(php_dir.join("php8.dll"), b"stub-nts").unwrap();
        fs::write(ext_dir.join("php_mbstring.dll"), b"stub-mb").unwrap();

        let ini_original = "; MyEnv managed PHP 8.4 configuration\r\n\
[PHP]\r\n\
extension_dir = \"ext\"\r\n\
;extension=mbstring ; required by Laravel\r\n\
;zend_extension=php_xdebug.dll ; enable for step debugging\r\n\
; Keep this trailing note untouched\r\n";
        fs::write(php_dir.join("php.ini"), ini_original).unwrap();

        // Prepare candidate xdebug DLL payload
        let staging_dll = dir.0.join("download_php_xdebug.dll");
        let payload = b"MZ-fake-xdebug-8.4-nts-vs17-x64-binary";
        fs::write(&staging_dll, payload).unwrap();
        let valid_sha = hex::encode(Sha256::digest(payload));

        // 1. Tampered SHA-256 must fail with ErrChecksumMismatch before touching ext/
        let bad_sha_spec = PhpDllBuildSpec {
            php_major_minor: "8.4".into(),
            thread_safety: PhpThreadSafety::Nts,
            compiler: PhpCompiler::Vs17,
            arch: "x64".into(),
            sha256: "0".repeat(64),
        };
        let sha_err = install_php_extension_dll_verified(
            &staging_dll,
            &bad_sha_spec,
            &php_dir,
            "8.4.5",
            "xdebug",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap_err();
        assert_eq!(sha_err.code, ErrorCode::ErrChecksumMismatch);
        assert!(!ext_dir.join("php_xdebug.dll").exists());

        // 2. TS artifact for NTS runtime must fail with ErrConfigSyntaxInvalid
        let ts_spec = PhpDllBuildSpec {
            php_major_minor: "8.4".into(),
            thread_safety: PhpThreadSafety::Ts,
            compiler: PhpCompiler::Vs17,
            arch: "x64".into(),
            sha256: valid_sha.clone(),
        };
        let ts_err = install_php_extension_dll_verified(
            &staging_dll,
            &ts_spec,
            &php_dir,
            "8.4.5",
            "xdebug",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap_err();
        assert_eq!(ts_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 3. Valid NTS VS17 x64 + matching SHA-256 installs cleanly
        let ok_spec = PhpDllBuildSpec {
            php_major_minor: "8.4".into(),
            thread_safety: PhpThreadSafety::Nts,
            compiler: PhpCompiler::Vs17,
            arch: "x64".into(),
            sha256: valid_sha,
        };
        let installed_path = install_php_extension_dll_verified(
            &staging_dll,
            &ok_spec,
            &php_dir,
            "8.4.5",
            "xdebug",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap();
        assert!(installed_path.is_file());

        // 4. Toggle xdebug & mbstring ON -> lossless php.ini update + .bak created
        let res_xd =
            toggle_php_extension(&php_dir, "8.4.5", "xdebug", true, None, None, "x64").unwrap();
        assert!(res_xd.enabled);
        assert!(res_xd.is_zend);
        assert!(res_xd.backup_path.is_some());

        let res_mb =
            toggle_php_extension(&php_dir, "8.4.5", "mbstring", true, None, None, "x64").unwrap();
        assert!(res_mb.enabled);

        let catalog_after = list_php_extensions(&php_dir, "8.4.5", None, None, "x64").unwrap();
        assert_eq!(catalog_after.thread_safety, PhpThreadSafety::Nts);
        assert_eq!(catalog_after.compiler, PhpCompiler::Vs17);
        let xd_entry = catalog_after
            .extensions
            .iter()
            .find(|e| e.id == "xdebug")
            .unwrap();
        assert!(xd_entry.installed);
        assert!(xd_entry.enabled);
        assert!(xd_entry.compatible);

        let ini_after = fs::read_to_string(php_dir.join("php.ini")).unwrap();
        assert!(ini_after.contains("; MyEnv managed PHP 8.4 configuration\r\n"));
        assert!(ini_after.contains("extension=mbstring ; required by Laravel\r\n"));
        assert!(ini_after.contains("zend_extension=php_xdebug.dll ; enable for step debugging\r\n"));
        assert!(ini_after.contains("; Keep this trailing note untouched\r\n"));
    }

    #[test]
    fn h3_enforces_single_handle_sha256_on_disk_ts_nts_check_and_path_traversal_rejection() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-h3-phpext-{}", new_uuid_v4())));
        let php_ts_dir = dir.0.join("php-8.4.5-ts");
        let php_nts_dir = dir.0.join("php-8.4.5-nts");
        fs::create_dir_all(php_ts_dir.join("ext")).unwrap();
        fs::create_dir_all(php_nts_dir.join("ext")).unwrap();
        fs::write(php_ts_dir.join("php8ts.dll"), b"ts-core").unwrap();
        fs::write(php_nts_dir.join("php8.dll"), b"nts-core").unwrap();

        let staging_dll = dir.0.join("candidate_redis.dll");
        let payload = b"MZ-verified-single-handle-redis-dll";
        fs::write(&staging_dll, payload).unwrap();
        let valid_sha = hex::encode(Sha256::digest(payload));

        // 1. On-disk php8ts.dll (TS) rejects requesting NTS override across install/list/toggle
        let nts_artifact = PhpDllBuildSpec {
            php_major_minor: "8.4".into(),
            thread_safety: PhpThreadSafety::Nts,
            compiler: PhpCompiler::Vs17,
            arch: "x64".into(),
            sha256: valid_sha.clone(),
        };
        let err_ts_vs_nts = install_php_extension_dll_verified(
            &staging_dll,
            &nts_artifact,
            &php_ts_dir,
            "8.4.5",
            "redis",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap_err();
        assert_eq!(err_ts_vs_nts.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(err_ts_vs_nts
            .message
            .contains("Thread Safety override mismatch"));
        assert!(!php_ts_dir.join("ext").join("php_redis.dll").exists());

        assert_eq!(
            list_php_extensions(
                &php_ts_dir,
                "8.4.5",
                Some(PhpThreadSafety::Nts),
                None,
                "x64"
            )
            .unwrap_err()
            .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );
        assert_eq!(
            toggle_php_extension(
                &php_ts_dir,
                "8.4.5",
                "mbstring",
                true,
                Some(PhpThreadSafety::Nts),
                None,
                "x64",
            )
            .unwrap_err()
            .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        // 2. On-disk php8.dll (NTS) rejects requesting TS override
        let ts_artifact = PhpDllBuildSpec {
            php_major_minor: "8.4".into(),
            thread_safety: PhpThreadSafety::Ts,
            compiler: PhpCompiler::Vs17,
            arch: "x64".into(),
            sha256: valid_sha.clone(),
        };
        let err_nts_vs_ts = install_php_extension_dll_verified(
            &staging_dll,
            &ts_artifact,
            &php_nts_dir,
            "8.4.5",
            "redis",
            PhpThreadSafety::Ts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap_err();
        assert_eq!(err_nts_vs_ts.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 3. Reject UNC, ADS, traversal, and reserved device names BEFORE any disk I/O
        let bad_sources = [
            PathBuf::from(r"\\attacker\share\php_redis.dll"),
            dir.0.join("..").join("evil.dll"),
            PathBuf::from(format!("{}:ads", staging_dll.display())),
            dir.0.join("CON.dll"),
        ];
        for bad_src in bad_sources {
            let err = install_php_extension_dll_verified(
                &bad_src,
                &nts_artifact,
                &php_nts_dir,
                "8.4.5",
                "redis",
                PhpThreadSafety::Nts,
                PhpCompiler::Vs17,
                "x64",
            )
            .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for source '{}'",
                bad_src.display()
            );
        }

        // 4. Checksum mismatch cleans up temporary staging file and leaves ext/ empty
        let wrong_sha_artifact = PhpDllBuildSpec {
            php_major_minor: "8.4".into(),
            thread_safety: PhpThreadSafety::Nts,
            compiler: PhpCompiler::Vs17,
            arch: "x64".into(),
            sha256: "f".repeat(64),
        };
        let mismatch_err = install_php_extension_dll_verified(
            &staging_dll,
            &wrong_sha_artifact,
            &php_nts_dir,
            "8.4.5",
            "redis",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap_err();
        assert_eq!(mismatch_err.code, ErrorCode::ErrChecksumMismatch);
        assert_eq!(fs::read_dir(php_nts_dir.join("ext")).unwrap().count(), 0);

        // 5. Exact single-handle SHA-256 verification installs exact bytes cleanly
        let installed = install_php_extension_dll_verified(
            &staging_dll,
            &nts_artifact,
            &php_nts_dir,
            "8.4.5",
            "redis",
            PhpThreadSafety::Nts,
            PhpCompiler::Vs17,
            "x64",
        )
        .unwrap();
        assert_eq!(fs::read(&installed).unwrap(), payload);
    }
}
