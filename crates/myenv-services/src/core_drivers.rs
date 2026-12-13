use crate::driver::{
    AvailableVersion, DiagnoseContext, DiagnoseReport, HealthState, InstallRequest,
    InstalledVersion, LogFileRef, NonShellExecSpec, PlatformSupport, ProgressTx, RunningHandle,
    ServiceCategory, ServiceConfigContext, ServiceDriver, StartContext, VisualConfigField,
};
use crate::manifest::{ServiceManifest, ServiceManifestEntry};
use crate::port_registry::{
    GlobalPortRegistry, PORT_DNS, PORT_ELASTICSEARCH_HTTP, PORT_ELASTICSEARCH_TRANSPORT, PORT_FTP,
    PORT_HTTP, PORT_HTTPS, PORT_HTTP_SERVER, PORT_LLAMA_CPP, PORT_MAILPIT_SMTP, PORT_MAILPIT_UI,
    PORT_MARIADB, PORT_MEILISEARCH, PORT_MEMCACHED, PORT_MINIO_CONSOLE, PORT_MINIO_S3,
    PORT_MONGODB, PORT_MYSQL, PORT_N8N, PORT_OLLAMA, PORT_POSTGRESQL, PORT_QDRANT_GRPC,
    PORT_QDRANT_HTTP, PORT_RABBITMQ_AMQP, PORT_RABBITMQ_MANAGEMENT, PORT_REDIS,
};
use crate::supervisor::is_pid_running;
use async_trait::async_trait;
use myenv_core::config_patcher::{save_config_with_backup, ConfigFormat};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::paths::{
    guard_non_cloud_sync_dir, is_metadata_reparse_or_symlink, is_windows_reserved_device_name,
    to_forward_slash_quoted, to_postgres_single_quoted, validate_config_path_safe,
    validate_local_path_no_reparse, MyEnvPaths,
};
use myenv_core::ssl::ROOT_CA_CERT_FILENAME;
use myenv_core::{new_uuid_v4, utc_now_rfc3339};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Exact 12 Phase 2 core service IDs (`docs/IMPLEMENTATION_PLAN.md §Phase 2`).
pub const PHASE2_CORE_SERVICE_IDS: &[&str] = &[
    "nginx",
    "apache",
    "caddy",
    "php",
    "node",
    "bun",
    "deno",
    "mysql",
    "mariadb",
    "postgresql",
    "redis",
    "mailpit",
];

/// Complete catalog of all 33 v1.0 built-in service module IDs (`docs/SERVICE_MANIFEST.md` v1.3).
pub const ALL_BUILTIN_SERVICE_IDS: &[&str] = &[
    // Web servers & network (7)
    "nginx",
    "apache",
    "caddy",
    "frankenphp",
    "httpserver",
    "ftp-srv",
    "dns",
    // Languages & runtimes (10)
    "php",
    "node",
    "bun",
    "deno",
    "go",
    "python",
    "java",
    "rust",
    "dotnet",
    "flutter",
    // Databases (6)
    "mysql",
    "mariadb",
    "postgresql",
    "sqlite",
    "mongodb",
    "qdrant",
    // Cache, queue, search, storage & mail (7)
    "redis",
    "memcached",
    "rabbitmq",
    "elasticsearch",
    "meilisearch",
    "minio",
    "mailpit",
    // Local AI & automation (3)
    "ollama",
    "llama-cpp",
    "n8n",
];

/// Status DTO for each of the 9 bundled developer tools & DB admin launchers (`phase4_ipc_contract.md §1.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundledToolStatus {
    pub id: String,
    pub name: String,
    pub category: String,
    pub dependencies: Vec<String>,
    pub bin_rel_path: String,
    pub resolved_path: String,
    pub installed: bool,
    pub archive_type: String,
    pub windows_notes: String,
}

/// Lists all 9 bundled developer tools from `manifest`, resolving installation presence safely
/// without following symlinks or NTFS reparse points.
pub fn list_bundled_tools(manifest: &ServiceManifest, data_dir: &Path) -> Vec<BundledToolStatus> {
    manifest
        .bundled_tools
        .iter()
        .map(|tool| {
            let (resolved_path, installed) = if tool.bin_rel_path.starts_with("external://") {
                if let Some(found) = detect_external_db_client(&tool.id) {
                    (found.to_string_lossy().into_owned(), true)
                } else {
                    (tool.bin_rel_path.clone(), false)
                }
            } else {
                let candidate = data_dir.join(&tool.bin_rel_path);
                let ok = resolve_non_reparse_rel_file(data_dir, &tool.bin_rel_path).is_some();
                (candidate.to_string_lossy().into_owned(), ok)
            };

            BundledToolStatus {
                id: tool.id.clone(),
                name: tool.name.clone(),
                category: tool.category.clone(),
                dependencies: tool.dependencies.clone(),
                bin_rel_path: tool.bin_rel_path.clone(),
                resolved_path,
                installed,
                archive_type: tool.archive_type.clone(),
                windows_notes: tool.windows_notes.clone(),
            }
        })
        .collect()
}

fn detect_external_db_client(tool_id: &str) -> Option<PathBuf> {
    if tool_id != "tableplus" {
        return None;
    }
    let mut candidates = vec![
        PathBuf::from(r"C:\Program Files\TablePlus\TablePlus.exe"),
        PathBuf::from(r"C:\Program Files\DBeaver\dbeaver.exe"),
    ];
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local_app_data);
        candidates.push(
            base.join("Programs")
                .join("TablePlus")
                .join("TablePlus.exe"),
        );
        candidates.push(base.join("DBeaver").join("dbeaver.exe"));
    }
    candidates.into_iter().find(|p| {
        fs::symlink_metadata(p)
            .map(|m| m.is_file() && !is_metadata_reparse_or_symlink(&m))
            .unwrap_or(false)
    })
}

/// Resolves managed Erlang/OTP home under `<DataDir>\services\erlang\<latest>` or `ERLANG_HOME` env.
pub fn resolve_erlang_home(data_dir: &Path) -> Option<PathBuf> {
    let erlang_root = data_dir.join("services").join("erlang");
    if let Ok(entries) = fs::read_dir(&erlang_root) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                fs::symlink_metadata(p)
                    .map(|m| m.is_dir() && !is_metadata_reparse_or_symlink(&m))
                    .unwrap_or(false)
                    && resolve_non_reparse_rel_file(p, "bin/erl.exe").is_some()
            })
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }
    if let Ok(env_home) = std::env::var("ERLANG_HOME") {
        let trimmed = env_home.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if resolve_non_reparse_rel_file(&p, "bin/erl.exe").is_some() {
                return Some(p);
            }
        }
    }
    None
}

/// Resolves the newest managed `node.exe` binary under `<DataDir>\services\node\<ver>\node.exe`.
pub fn resolve_managed_node_exe(data_dir: &Path) -> Option<PathBuf> {
    let node_root = data_dir.join("services").join("node");
    if let Ok(entries) = fs::read_dir(&node_root) {
        let mut bins: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter_map(|p| {
                let meta = fs::symlink_metadata(&p).ok()?;
                if !meta.is_dir() || is_metadata_reparse_or_symlink(&meta) {
                    return None;
                }
                resolve_non_reparse_rel_file(&p, "node.exe")
            })
            .collect();
        bins.sort();
        if let Some(latest) = bins.pop() {
            return Some(latest);
        }
    }
    None
}

/// Default Windows PHP FastCGI worker count (`SERVICE_MANIFEST.md §3.2`: 4–8 workers).
pub const DEFAULT_PHP_FCGI_WORKERS: usize = 4;
pub const MIN_PHP_FCGI_WORKERS: usize = 4;
pub const MAX_PHP_FCGI_WORKERS: usize = 8;

/// Returns `true` if `service_id` is one of the 12 Phase 2 core drivers.
pub fn is_phase2_core_service(service_id: &str) -> bool {
    PHASE2_CORE_SERVICE_IDS.contains(&service_id)
}

/// Generated Windows PHP FastCGI (`9500–9599`) + optional Xdebug (`9600–9699`) worker pool specs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpPoolCommandSpec {
    pub version: String,
    pub fastcgi_ports: Vec<u16>,
    pub fastcgi_commands: Vec<NonShellExecSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xdebug_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xdebug_command: Option<NonShellExecSpec>,
}

/// Companion PHP CLI tooling detected alongside a managed PHP version (Composer & PIE).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpCompanionTools {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composer_phar: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pie_phar: Option<PathBuf>,
}

/// Validates a path segment (`service_id` or `version`) against traversal, leading/trailing
/// whitespace, ADS, NUL/newline control chars, trailing dot/space, and Windows reserved device names.
pub fn validate_service_segment(label: &str, value: &str) -> MyEnvResult<()> {
    if value.is_empty()
        || value != value.trim()
        || value.len() > 64
        || value == "."
        || value == ".."
        || value.contains("..")
        || value.starts_with('.')
        || value.contains('/')
        || value.contains('\\')
        || value.contains(':')
        || value.contains('\0')
        || value.contains('\r')
        || value.contains('\n')
        || value.ends_with('.')
        || value.ends_with(' ')
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        || is_windows_reserved_device_name(value)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Invalid {label} path segment '{value}'"),
        ));
    }
    Ok(())
}

/// Returns `<data_dir>\services\<service_id>\<version>` after validating both path segments.
pub fn service_install_dir(
    data_dir: &Path,
    service_id: &str,
    version: &str,
) -> MyEnvResult<PathBuf> {
    validate_config_path_safe(data_dir)?;
    validate_service_segment("service_id", service_id)?;
    validate_service_segment("version", version)?;
    Ok(data_dir.join("services").join(service_id).join(version))
}

/// Computes the isolated major release directory name for a database engine:
/// - `postgresql` -> major version (e.g. `"17"` from `"17.2"`)
/// - `mysql`, `mariadb`, `mongodb` -> `major.minor` series (e.g. `"8.4"`, `"11.4"`, `"8.0"`)
pub fn db_major_series(service_id: &str, version: &str) -> String {
    let clean = version.trim().trim_start_matches('v');
    let parts: Vec<&str> = clean.split('.').collect();
    match service_id.trim().to_ascii_lowercase().as_str() {
        "postgresql" => parts.first().copied().unwrap_or(clean).to_string(),
        "mysql" | "mariadb" | "mongodb" => {
            if parts.len() >= 2 {
                format!("{}.{}", parts[0], parts[1])
            } else {
                clean.to_string()
            }
        }
        _ => clean.to_string(),
    }
}

/// Filename persisting MongoDB 1-node `rs0` replica set toggle under `<DataDir>\data\mongodb\`.
pub const MONGO_RS0_CONFIG_FILENAME: &str = "rs0-enabled.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MongoRs0StateFile {
    enabled: bool,
    repl_set_name: String,
    updated_at: String,
}

/// Returns `<DataDir>\data\mongodb\rs0-enabled.json`.
pub fn mongo_rs0_config_path(data_dir: &Path) -> PathBuf {
    data_dir
        .join("data")
        .join("mongodb")
        .join(MONGO_RS0_CONFIG_FILENAME)
}

/// Returns `true` when the MongoDB 1-node `rs0` replica set toggle is enabled for `data_dir`.
pub fn is_mongo_rs0_enabled(data_dir: &Path) -> bool {
    let path = mongo_rs0_config_path(data_dir);
    let Ok(raw) = fs::read_to_string(&path) else {
        return false;
    };
    serde_json::from_str::<MongoRs0StateFile>(&raw)
        .map(|s| s.enabled)
        .unwrap_or(false)
}

/// Atomically persists the MongoDB 1-node `rs0` replica set toggle under `<DataDir>\data\mongodb\`.
pub fn write_mongo_rs0_enabled(data_dir: &Path, enabled: bool) -> MyEnvResult<()> {
    let mongo_root = data_dir.join("data").join("mongodb");
    validate_local_path_no_reparse(&mongo_root)?;
    guard_non_cloud_sync_dir(&mongo_root)?;
    fs::create_dir_all(&mongo_root)?;

    let path = mongo_rs0_config_path(data_dir);
    let state = MongoRs0StateFile {
        enabled,
        repl_set_name: "rs0".to_string(),
        updated_at: utc_now_rfc3339(),
    };
    let serialized = serde_json::to_string_pretty(&state)?;
    let tmp_path = mongo_root.join(format!(
        ".{MONGO_RS0_CONFIG_FILENAME}.{}.tmp",
        new_uuid_v4()
    ));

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
            format!(
                "Failed writing temp MongoDB rs0 state {}",
                tmp_path.display()
            ),
            err,
        ));
    }
    if let Err(err) = fs::rename(&tmp_path, &path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed replacing MongoDB rs0 state {}", path.display()),
            err,
        ));
    }
    Ok(())
}

/// Returns the isolated persistent DataDir for stateful services (`<DataDir>\data\<engine>\<major>`),
/// ensuring MySQL (`data\mysql\<major>`) and MariaDB (`data\mariadb\<major>`) never collide, while
/// SQLite (`data\sqlite`) and Qdrant (`data\qdrant`) use their canonical flat directories.
pub fn db_data_dir(data_dir: &Path, service_id: &str, version: &str) -> MyEnvResult<PathBuf> {
    validate_config_path_safe(data_dir)?;
    validate_service_segment("service_id", service_id)?;
    let normalized = service_id.trim().to_ascii_lowercase();
    if normalized == "sqlite" {
        return Ok(data_dir.join("data").join("sqlite"));
    }
    if normalized == "qdrant" {
        return Ok(data_dir.join("data").join("qdrant"));
    }
    validate_service_segment("version", version)?;
    let series = db_major_series(service_id, version);
    validate_service_segment("major", &series)?;
    Ok(data_dir.join("data").join(service_id).join(series))
}

/// Returns the Windows Named Pipe path for MySQL or MariaDB (`\\.\pipe\myenv-<engine>-<ver>`).
pub fn db_named_pipe_path(service_id: &str, version: &str) -> String {
    let pipe_name = db_named_pipe_socket_name(service_id, version);
    format!(r"\\.\pipe\{pipe_name}")
}

/// Returns the bare pipe socket name configured in `my.ini` (`socket = myenv-mysql-<ver>`).
pub fn db_named_pipe_socket_name(service_id: &str, version: &str) -> String {
    let safe_ver: String = version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("myenv-{service_id}-{safe_ver}")
}

/// **Non-Destructive Database DataDir Guard (`ARCHITECTURE.md §9.8`, `SERVICE_MANIFEST.md §3.1`)**
///
/// Hard-blocks `--initialize-insecure`, `mariadb-install-db`, `initdb`, or MongoDB re-initialization
/// whenever existing database storage markers are detected inside `engine_data_dir` (case-insensitive
/// service ID matching, fail-closed `try_exists()`, and reparse-point checks):
/// - `mysql` / `mariadb`: `ibdata1` OR `mysql/` directory
/// - `postgresql`: `PG_VERSION`
/// - `mongodb`: `WiredTiger` OR `WiredTiger.wt`
pub fn check_data_dir_init_guard(service_id: &str, engine_data_dir: &Path) -> MyEnvResult<()> {
    validate_local_path_no_reparse(engine_data_dir)?;
    guard_non_cloud_sync_dir(engine_data_dir)?;

    let normalized_id = service_id.trim().to_ascii_lowercase();
    let marker_candidates: &[(&str, &str)] = match normalized_id.as_str() {
        "mysql" | "mariadb" => &[("ibdata1", "ibdata1"), ("mysql", "mysql/")],
        "postgresql" => &[("PG_VERSION", "PG_VERSION")],
        "mongodb" => &[
            ("WiredTiger", "WiredTiger"),
            ("WiredTiger.wt", "WiredTiger.wt"),
        ],
        "qdrant" => &[
            ("collections", "collections/"),
            ("raft_state.json", "raft_state.json"),
        ],
        _ => &[],
    };

    let mut detected_marker: Option<&'static str> = None;
    for &(rel_name, display_label) in marker_candidates {
        let marker_path = engine_data_dir.join(rel_name);
        match fs::symlink_metadata(&marker_path) {
            Ok(meta) => {
                if is_metadata_reparse_or_symlink(&meta) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Symlink or NTFS reparse point is forbidden inside database DataDir marker '{}'",
                            marker_path.display()
                        ),
                    ));
                }
                detected_marker = Some(display_label);
                break;
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(MyEnvError::from_io(
                    format!(
                        "Non-destructive DataDir guard failed inspecting '{}' (failing closed)",
                        marker_path.display()
                    ),
                    err,
                ));
            }
        }

        match marker_path.try_exists() {
            Ok(true) => {
                detected_marker = Some(display_label);
                break;
            }
            Ok(false) => {}
            Err(err) => {
                return Err(MyEnvError::from_io(
                    format!(
                        "Non-destructive DataDir guard failed probing '{}' (failing closed)",
                        marker_path.display()
                    ),
                    err,
                ));
            }
        }
    }

    if detected_marker.is_none() && normalized_id == "sqlite" {
        match fs::read_dir(engine_data_dir) {
            Ok(entries) => {
                for entry_res in entries {
                    let entry = entry_res.map_err(|err| {
                        MyEnvError::from_io(
                            format!(
                                "Non-destructive DataDir guard failed iterating SQLite DataDir '{}' (failing closed)",
                                engine_data_dir.display()
                            ),
                            err,
                        )
                    })?;
                    let path = entry.path();
                    let meta = match fs::symlink_metadata(&path) {
                        Ok(m) => m,
                        Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                        Err(err) => {
                            return Err(MyEnvError::from_io(
                                format!(
                                    "Non-destructive DataDir guard failed inspecting SQLite entry '{}' (failing closed)",
                                    path.display()
                                ),
                                err,
                            ));
                        }
                    };
                    if is_metadata_reparse_or_symlink(&meta) {
                        return Err(MyEnvError::new(
                            ErrorCode::ErrPathOutsideAllowlist,
                            format!(
                                "Symlink or NTFS reparse point is forbidden inside SQLite DataDir '{}'",
                                path.display()
                            ),
                        ));
                    }
                    if meta.is_file() {
                        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                            if matches!(
                                ext.to_ascii_lowercase().as_str(),
                                "sqlite" | "sqlite3" | "db"
                            ) {
                                detected_marker = Some("*.sqlite/*.db");
                                break;
                            }
                        }
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(MyEnvError::from_io(
                    format!(
                        "Non-destructive DataDir guard failed reading SQLite DataDir '{}' (failing closed)",
                        engine_data_dir.display()
                    ),
                    err,
                ));
            }
        }
    }

    if let Some(marker) = detected_marker {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Non-destructive DataDir guard blocked re-initialization for '{normalized_id}': existing database marker '{marker}' found in '{}'",
                engine_data_dir.display()
            ),
        )
        .with_hint(
            "Existing database data is protected. Start the database directly against this DataDir instead of re-initializing, or create a snapshot before manually archiving the folder.",
        )
        .with_detail("serviceId", Value::String(normalized_id))
        .with_detail("guardMarker", Value::String(marker.to_string()))
        .with_detail(
            "dataDir",
            Value::String(engine_data_dir.display().to_string()),
        ));
    }

    Ok(())
}

/// Builds a guarded non-shell database initialization command (`--initialize-insecure`,
/// `mariadb-install-db`, or `initdb`) ONLY after [`check_data_dir_init_guard`] confirms the
/// isolated DataDir has no existing database markers.
pub fn build_db_init_command(
    service_id: &str,
    version: &str,
    install_dir: &Path,
    data_dir: &Path,
) -> MyEnvResult<NonShellExecSpec> {
    let engine_data_dir = db_data_dir(data_dir, service_id, version)?;
    check_data_dir_init_guard(service_id, &engine_data_dir)?;

    let spec = match service_id {
        "mysql" => {
            let my_ini = config_path_for_service(data_dir, "mysql", version)?;
            NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("mysqld.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    format!("--defaults-file={}", my_ini.display()),
                    "--initialize-insecure".to_string(),
                    format!("--basedir={}", install_dir.display()),
                    format!("--datadir={}", engine_data_dir.display()),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "mariadb" => NonShellExecSpec {
            executable: install_dir
                .join("bin")
                .join("mariadb-install-db.exe")
                .to_string_lossy()
                .into_owned(),
            args: vec![format!("--datadir={}", engine_data_dir.display())],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        },
        "postgresql" => NonShellExecSpec {
            executable: install_dir
                .join("bin")
                .join("initdb.exe")
                .to_string_lossy()
                .into_owned(),
            args: vec![
                "-D".to_string(),
                engine_data_dir.to_string_lossy().into_owned(),
                "-U".to_string(),
                "postgres".to_string(),
                "--encoding=UTF8".to_string(),
                "--auth=trust".to_string(),
            ],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        },
        "mongodb" => {
            let mut args = vec![
                "--dbpath".to_string(),
                engine_data_dir.to_string_lossy().into_owned(),
                "--bind_ip".to_string(),
                "127.0.0.1".to_string(),
                "--port".to_string(),
                PORT_MONGODB.to_string(),
            ];
            if is_mongo_rs0_enabled(data_dir) {
                args.push("--replSet".to_string());
                args.push("rs0".to_string());
            }
            NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("mongod.exe")
                    .to_string_lossy()
                    .into_owned(),
                args,
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        other => {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Service '{other}' does not have a database DataDir init command"),
            ));
        }
    };

    // Validate immediately against NonShellCommand rules.
    let _ = spec.to_non_shell_command()?;
    Ok(spec)
}

/// Allocates PHP FastCGI worker ports (`9500–9599`) and optional Xdebug on-demand pool port
/// (`9600–9699`) in [`GlobalPortRegistry`] and returns validated [`NonShellExecSpec`] descriptors
/// with `PHP_FCGI_MAX_REQUESTS=0` (`SERVICE_MANIFEST.md §3.2`).
pub fn build_php_pool_specs(
    install_dir: &Path,
    version: &str,
    worker_count: usize,
    enable_xdebug_pool: bool,
    registry: &mut GlobalPortRegistry,
) -> MyEnvResult<PhpPoolCommandSpec> {
    validate_service_segment("version", version)?;
    let clamped_workers = worker_count.clamp(MIN_PHP_FCGI_WORKERS, MAX_PHP_FCGI_WORKERS);
    let php_cgi_exe = install_dir
        .join("php-cgi.exe")
        .to_string_lossy()
        .into_owned();
    let php_ini = install_dir.join("php.ini").to_string_lossy().into_owned();

    let mut fastcgi_ports = Vec::with_capacity(clamped_workers);
    let mut fastcgi_commands = Vec::with_capacity(clamped_workers);

    for idx in 0..clamped_workers {
        let pool_key = if idx == 0 {
            version.to_string()
        } else {
            format!("{version}:w{idx}")
        };
        let port = registry.allocate_php_fastcgi_port(&pool_key)?;
        let mut env = BTreeMap::new();
        env.insert("PHP_FCGI_MAX_REQUESTS".to_string(), "0".to_string());
        env.insert("PHP_FCGI_CHILDREN".to_string(), "0".to_string());

        let spec = NonShellExecSpec {
            executable: php_cgi_exe.clone(),
            args: vec![
                "-b".to_string(),
                format!("127.0.0.1:{port}"),
                "-c".to_string(),
                php_ini.clone(),
            ],
            working_dir: Some(install_dir.to_path_buf()),
            env,
        };
        let _ = spec.to_non_shell_command()?;
        fastcgi_ports.push(port);
        fastcgi_commands.push(spec);
    }

    let (xdebug_port, xdebug_command) = if enable_xdebug_pool {
        let xd_port = registry.allocate_php_xdebug_port(version)?;
        let mut env = BTreeMap::new();
        env.insert("PHP_FCGI_MAX_REQUESTS".to_string(), "0".to_string());
        env.insert("PHP_FCGI_CHILDREN".to_string(), "0".to_string());

        let spec = NonShellExecSpec {
            executable: php_cgi_exe,
            args: vec![
                "-b".to_string(),
                format!("127.0.0.1:{xd_port}"),
                "-c".to_string(),
                php_ini,
                "-d".to_string(),
                "zend_extension=php_xdebug.dll".to_string(),
                "-d".to_string(),
                "xdebug.mode=debug,develop".to_string(),
                "-d".to_string(),
                "xdebug.start_with_request=trigger".to_string(),
            ],
            working_dir: Some(install_dir.to_path_buf()),
            env,
        };
        let _ = spec.to_non_shell_command()?;
        (Some(xd_port), Some(spec))
    } else {
        (None, None)
    };

    Ok(PhpPoolCommandSpec {
        version: version.to_string(),
        fastcgi_ports,
        fastcgi_commands,
        xdebug_port,
        xdebug_command,
    })
}

/// Detects Composer (`composer.phar`) and PIE (`pie.phar`) companion archives for a PHP version.
pub fn detect_php_companion_tools(data_dir: &Path, php_dir: &Path) -> PhpCompanionTools {
    let composer_candidates = [
        php_dir.join("composer.phar"),
        data_dir
            .join("tools")
            .join("composer")
            .join("composer.phar"),
    ];
    let pie_candidates = [
        php_dir.join("pie.phar"),
        data_dir.join("tools").join("pie").join("pie.phar"),
    ];

    PhpCompanionTools {
        composer_phar: composer_candidates.into_iter().find(|p| p.is_file()),
        pie_phar: pie_candidates.into_iter().find(|p| p.is_file()),
    }
}

/// Parses `.nvmrc` or `.node-version` inside `project_dir`, returning the normalized version token
/// (stripping leading `v`/`V`, comments, and whitespace).
pub fn parse_node_version_file(project_dir: &Path) -> Option<String> {
    for filename in [".nvmrc", ".node-version"] {
        let candidate = project_dir.join(filename);
        if let Ok(raw) = fs::read_to_string(candidate) {
            for line in raw.lines() {
                let code = line.split('#').next().unwrap_or("").trim();
                if code.is_empty() {
                    continue;
                }
                let normalized = code
                    .strip_prefix('v')
                    .or_else(|| code.strip_prefix('V'))
                    .unwrap_or(code)
                    .trim();
                if !normalized.is_empty() {
                    return Some(normalized.to_string());
                }
            }
        }
    }
    None
}

/// Builds runtime-specific environment injections across all 33 built-in modules (including
/// Local Root CA trust variables, isolated toolchain homes, `ERLANG_HOME`, `OLLAMA_HOST`, and `N8N_USER_FOLDER`).
pub fn build_runtime_env(
    service_id: &str,
    version: &str,
    data_dir: &Path,
) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    let paths = MyEnvPaths::new(data_dir.to_path_buf(), data_dir.join("Sites"));
    let root_ca = paths.certs_ca_dir().join(ROOT_CA_CERT_FILENAME);
    let root_ca_str = root_ca.to_string_lossy().into_owned();
    let install_dir = data_dir.join("services").join(service_id).join(version);

    match service_id {
        "php" => {
            env.insert("OPENSSL_CAFILE".to_string(), root_ca_str.clone());
            env.insert("CURL_CA_BUNDLE".to_string(), root_ca_str);
        }
        "node" => {
            env.insert("NODE_EXTRA_CA_CERTS".to_string(), root_ca_str);
        }
        "bun" => {
            env.insert("NODE_EXTRA_CA_CERTS".to_string(), root_ca_str.clone());
            env.insert("SSL_CERT_FILE".to_string(), root_ca_str);
        }
        "deno" => {
            env.insert("DENO_CERT".to_string(), root_ca_str);
            env.insert(
                "DENO_DIR".to_string(),
                data_dir
                    .join("data")
                    .join("deno")
                    .join(version)
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        "go" => {
            let gopath = data_dir.join("data").join("go");
            env.insert(
                "GOROOT".to_string(),
                install_dir.to_string_lossy().into_owned(),
            );
            env.insert("GOPATH".to_string(), gopath.to_string_lossy().into_owned());
            env.insert(
                "GOMODCACHE".to_string(),
                gopath
                    .join("pkg")
                    .join("mod")
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert("SSL_CERT_FILE".to_string(), root_ca_str);
        }
        "python" => {
            let py_data = data_dir.join("data").join("python");
            env.insert(
                "PYTHONHOME".to_string(),
                install_dir.to_string_lossy().into_owned(),
            );
            env.insert(
                "VIRTUAL_ENV".to_string(),
                py_data
                    .join(version)
                    .join("venv")
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert(
                "PIP_CACHE_DIR".to_string(),
                py_data.join("pip-cache").to_string_lossy().into_owned(),
            );
            env.insert("REQUESTS_CA_BUNDLE".to_string(), root_ca_str.clone());
            env.insert("SSL_CERT_FILE".to_string(), root_ca_str);
        }
        "java" => {
            env.insert(
                "JAVA_HOME".to_string(),
                install_dir.to_string_lossy().into_owned(),
            );
            env.insert(
                "MAVEN_HOME".to_string(),
                data_dir
                    .join("tools")
                    .join("maven")
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert(
                "GRADLE_HOME".to_string(),
                data_dir
                    .join("tools")
                    .join("gradle")
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert(
                "GRADLE_USER_HOME".to_string(),
                data_dir
                    .join("data")
                    .join("gradle")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        "rust" => {
            let rust_data = data_dir.join("data").join("rust");
            env.insert(
                "CARGO_HOME".to_string(),
                rust_data.join("cargo").to_string_lossy().into_owned(),
            );
            env.insert(
                "RUSTUP_HOME".to_string(),
                rust_data.join("rustup").to_string_lossy().into_owned(),
            );
        }
        "dotnet" => {
            env.insert(
                "DOTNET_ROOT".to_string(),
                install_dir.to_string_lossy().into_owned(),
            );
            env.insert("DOTNET_CLI_TELEMETRY_OPTOUT".to_string(), "1".to_string());
            env.insert(
                "NUGET_PACKAGES".to_string(),
                data_dir
                    .join("data")
                    .join("dotnet")
                    .join("nuget")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        "flutter" => {
            env.insert(
                "FLUTTER_ROOT".to_string(),
                install_dir.to_string_lossy().into_owned(),
            );
            env.insert(
                "PUB_CACHE".to_string(),
                data_dir
                    .join("data")
                    .join("flutter")
                    .join("pub-cache")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        "rabbitmq" => {
            let erlang_home = resolve_erlang_home(data_dir)
                .unwrap_or_else(|| data_dir.join("services").join("erlang").join("default"));
            env.insert(
                "ERLANG_HOME".to_string(),
                erlang_home.to_string_lossy().into_owned(),
            );
            env.insert(
                "RABBITMQ_BASE".to_string(),
                data_dir
                    .join("data")
                    .join("rabbitmq")
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert(
                "RABBITMQ_NODENAME".to_string(),
                "rabbit@localhost".to_string(),
            );
        }
        "elasticsearch" => {
            env.insert("ES_JAVA_OPTS".to_string(), "-Xms512m -Xmx512m".to_string());
            env.insert(
                "ES_PATH_CONF".to_string(),
                install_dir.join("config").to_string_lossy().into_owned(),
            );
        }
        "meilisearch" => {
            env.insert(
                "MEILI_HTTP_ADDR".to_string(),
                format!("127.0.0.1:{PORT_MEILISEARCH}"),
            );
            env.insert(
                "MEILI_DB_PATH".to_string(),
                data_dir
                    .join("data")
                    .join("meilisearch")
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert("MEILI_NO_ANALYTICS".to_string(), "true".to_string());
        }
        "minio" => {
            env.insert("MINIO_ROOT_USER".to_string(), "myenv".to_string());
            env.insert("MINIO_BROWSER".to_string(), "on".to_string());
        }
        "ollama" => {
            env.insert(
                "OLLAMA_HOST".to_string(),
                format!("127.0.0.1:{PORT_OLLAMA}"),
            );
            env.insert(
                "OLLAMA_MODELS".to_string(),
                data_dir
                    .join("models")
                    .join("ollama")
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        "llama-cpp" => {
            env.insert("LLAMA_ARG_HOST".to_string(), "127.0.0.1".to_string());
            env.insert("LLAMA_ARG_PORT".to_string(), PORT_LLAMA_CPP.to_string());
            env.insert(
                "LLAMA_MODELS_DIR".to_string(),
                paths.models_gguf_dir().to_string_lossy().into_owned(),
            );
        }
        "n8n" => {
            env.insert("N8N_HOST".to_string(), "127.0.0.1".to_string());
            env.insert("N8N_PORT".to_string(), PORT_N8N.to_string());
            env.insert(
                "N8N_USER_FOLDER".to_string(),
                data_dir
                    .join("data")
                    .join("n8n")
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert("N8N_TELEMETRY_DISABLED".to_string(), "true".to_string());
        }
        "httpserver" | "ftp-srv" | "dns" => {
            env.insert("MYENV_BIND_ADDR".to_string(), "127.0.0.1".to_string());
        }
        _ => {}
    }

    env
}

/// Returns the [`ConfigFormat`] used for syntax validation and Dual-Mode editing of `service_id`.
pub fn config_format_for_service(service_id: &str) -> ConfigFormat {
    match service_id {
        "php" | "mysql" | "mariadb" => ConfigFormat::Ini,
        "nginx" => ConfigFormat::Nginx,
        "apache" => ConfigFormat::Apache,
        "caddy" => ConfigFormat::Caddy,
        _ => ConfigFormat::Conf,
    }
}

/// Resolves the canonical primary configuration file path for a service version.
pub fn config_path_for_service(
    data_dir: &Path,
    service_id: &str,
    version: &str,
) -> MyEnvResult<PathBuf> {
    let install_dir = service_install_dir(data_dir, service_id, version)?;
    let path = match service_id {
        "nginx" => install_dir.join("conf").join("nginx.conf"),
        "apache" => install_dir.join("conf").join("httpd.conf"),
        "caddy" => install_dir.join("Caddyfile"),
        "frankenphp" => install_dir.join("Caddyfile"),
        "httpserver" => data_dir
            .join("data")
            .join("httpserver")
            .join("httpserver.conf"),
        "ftp-srv" => data_dir.join("data").join("ftp-srv").join("ftp-srv.conf"),
        "dns" => data_dir.join("data").join("dns").join("dns.conf"),
        "php" => install_dir.join("php.ini"),
        "mysql" | "mariadb" => install_dir.join("my.ini"),
        "postgresql" => db_data_dir(data_dir, "postgresql", version)?.join("postgresql.conf"),
        "mongodb" => install_dir.join("mongod.conf"),
        "qdrant" => install_dir.join("config").join("config.yaml"),
        "sqlite" => db_data_dir(data_dir, "sqlite", version)?.join("sqlite.conf"),
        "redis" => install_dir.join("redis.conf"),
        "memcached" => install_dir.join("memcached.conf"),
        "rabbitmq" => install_dir.join("etc").join("rabbitmq.conf"),
        "elasticsearch" => install_dir.join("config").join("elasticsearch.yml"),
        "meilisearch" => install_dir.join("meilisearch.toml"),
        "minio" => install_dir.join("minio.conf"),
        "mailpit" => install_dir.join("mailpit.conf"),
        "ollama" => install_dir.join("ollama.conf"),
        "llama-cpp" => install_dir.join("llama-server.conf"),
        "n8n" => install_dir.join("n8n.env"),
        "node" | "bun" | "deno" | "go" | "python" | "java" | "rust" | "dotnet" | "flutter" => {
            install_dir.join(format!("{service_id}.conf"))
        }
        other => install_dir.join(format!("{other}.conf")),
    };
    Ok(path)
}

/// Generates a syntactically valid, space-safe Windows default configuration for any of the
/// 12 Phase 2 core services (always using forward slashes + safe quoting for Windows paths).
pub fn generate_default_config_content(
    service_id: &str,
    version: &str,
    data_dir: &Path,
    ports: &BTreeMap<String, u16>,
) -> MyEnvResult<String> {
    validate_config_path_safe(data_dir)?;
    let install_dir = service_install_dir(data_dir, service_id, version)?;
    validate_config_path_safe(&install_dir)?;
    let paths = MyEnvPaths::new(data_dir.to_path_buf(), data_dir.join("Sites"));
    let logs_dir = paths.logs_dir();
    let vhosts_dir = paths.vhosts_dir();
    let root_ca = paths.certs_ca_dir().join(ROOT_CA_CERT_FILENAME);

    let rendered = match service_id {
        "nginx" => {
            let http_port = ports.get("http").copied().unwrap_or(PORT_HTTP);
            let https_port = ports.get("https").copied().unwrap_or(PORT_HTTPS);
            let error_log = to_forward_slash_quoted(&logs_dir.join("nginx-error.log"));
            let access_log = to_forward_slash_quoted(&logs_dir.join("nginx-access.log"));
            let pid_file = to_forward_slash_quoted(&logs_dir.join("nginx.pid"));
            let vhosts_glob = to_forward_slash_quoted(&vhosts_dir.join("nginx").join("*.conf"));
            let html_root = to_forward_slash_quoted(&install_dir.join("html"));
            format!(
                "# MyEnv Managed Nginx Configuration ({version})\n\
worker_processes auto;\n\
error_log {error_log} warn;\n\
pid {pid_file};\n\
\n\
events {{\n\
    worker_connections 1024;\n\
}}\n\
\n\
http {{\n\
    include mime.types;\n\
    default_type application/octet-stream;\n\
    sendfile on;\n\
    keepalive_timeout 65;\n\
    access_log {access_log};\n\
\n\
    # Default local health endpoint\n\
    server {{\n\
        listen 127.0.0.1:{http_port};\n\
        # https_port {https_port}\n\
        server_name localhost;\n\
        root {html_root};\n\
        index index.html index.php;\n\
    }}\n\
\n\
    include {vhosts_glob};\n\
}}\n"
            )
        }
        "apache" => {
            let http_port = ports.get("http").copied().unwrap_or(PORT_HTTP);
            let https_port = ports.get("https").copied().unwrap_or(PORT_HTTPS);
            let srvroot = to_forward_slash_quoted(&install_dir);
            let htdocs = to_forward_slash_quoted(&install_dir.join("htdocs"));
            let error_log = to_forward_slash_quoted(&logs_dir.join("apache-error.log"));
            let access_log = to_forward_slash_quoted(&logs_dir.join("apache-access.log"));
            let vhosts_glob = to_forward_slash_quoted(&vhosts_dir.join("apache").join("*.conf"));
            format!(
                "# MyEnv Managed Apache HTTP Server Configuration ({version})\n\
Define SRVROOT {srvroot}\n\
ServerRoot \"${{SRVROOT}}\"\n\
Listen 127.0.0.1:{http_port}\n\
# Listen 127.0.0.1:{https_port} https\n\
ServerName localhost:{http_port}\n\
ThreadsPerChild 64\n\
ErrorLog {error_log}\n\
CustomLog {access_log} common\n\
DocumentRoot {htdocs}\n\
<Directory {htdocs}>\n\
    Options Indexes FollowSymLinks\n\
    AllowOverride All\n\
    Require local\n\
</Directory>\n\
IncludeOptional {vhosts_glob}\n"
            )
        }
        "caddy" => {
            let http_port = ports.get("http").copied().unwrap_or(PORT_HTTP);
            let https_port = ports.get("https").copied().unwrap_or(PORT_HTTPS);
            let cert_quoted = to_forward_slash_quoted(&root_ca);
            let key_quoted =
                to_forward_slash_quoted(&paths.certs_ca_dir().join("MyEnv-Root-CA.key"));
            let vhosts_glob = to_forward_slash_quoted(&vhosts_dir.join("caddy").join("*.caddy"));
            format!(
                "# MyEnv Managed Caddyfile ({version})\n\
{{\n\
    admin 127.0.0.1:2019\n\
    http_port {http_port}\n\
    https_port {https_port}\n\
    auto_https disable_redirects\n\
}}\n\
\n\
http://localhost:{http_port} {{\n\
    respond \"MyEnv Caddy Ready\" 200\n\
}}\n\
\n\
# Local CA TLS snippet for .test sites\n\
(myenv_tls) {{\n\
    tls {cert_quoted} {key_quoted}\n\
}}\n\
\n\
import {vhosts_glob}\n"
            )
        }
        "php" => {
            let error_log = to_forward_slash_quoted(&logs_dir.join("php-error.log"));
            let ca_quoted = to_forward_slash_quoted(&root_ca);
            format!(
                "; MyEnv Managed PHP Configuration ({version})\r\n\
[PHP]\r\n\
engine = On\r\n\
display_errors = On\r\n\
error_reporting = E_ALL\r\n\
log_errors = On\r\n\
error_log = {error_log}\r\n\
memory_limit = 512M ; Local development memory cap\r\n\
upload_max_filesize = 64M ; Max single upload size\r\n\
post_max_size = 64M ; Max HTTP POST payload\r\n\
max_execution_time = 120 ; Max script execution seconds\r\n\
extension_dir = \"ext\"\r\n\
curl.cainfo = {ca_quoted}\r\n\
openssl.cafile = {ca_quoted}\r\n\
;extension=curl\r\n\
;extension=gd\r\n\
;extension=intl\r\n\
;extension=mbstring\r\n\
;extension=pdo_mysql\r\n\
;extension=pdo_pgsql\r\n\
;extension=sqlite3\r\n\
;extension=zip\r\n\
;zend_extension=php_opcache.dll\r\n\
;zend_extension=php_xdebug.dll\r\n"
            )
        }
        "mysql" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MYSQL);
            let engine_data = db_data_dir(data_dir, "mysql", version)?;
            let basedir_q = to_forward_slash_quoted(&install_dir);
            let datadir_q = to_forward_slash_quoted(&engine_data);
            let err_log_q = to_forward_slash_quoted(&logs_dir.join("mysql-error.log"));
            let socket_name = db_named_pipe_socket_name("mysql", version);
            format!(
                "# MyEnv Managed MySQL Configuration ({version})\r\n\
[mysqld]\r\n\
port = {port}\r\n\
bind-address = 127.0.0.1\r\n\
basedir = {basedir_q}\r\n\
datadir = {datadir_q}\r\n\
named_pipe = ON\r\n\
socket = {socket_name}\r\n\
max_connections = 151\r\n\
innodb_buffer_pool_size = 128M\r\n\
character-set-server = utf8mb4\r\n\
log-error = {err_log_q}\r\n"
            )
        }
        "mariadb" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MARIADB);
            let engine_data = db_data_dir(data_dir, "mariadb", version)?;
            let basedir_q = to_forward_slash_quoted(&install_dir);
            let datadir_q = to_forward_slash_quoted(&engine_data);
            let err_log_q = to_forward_slash_quoted(&logs_dir.join("mariadb-error.log"));
            let socket_name = db_named_pipe_socket_name("mariadb", version);
            format!(
                "# MyEnv Managed MariaDB Configuration ({version} — Parallel on :{port})\r\n\
[mysqld]\r\n\
port = {port}\r\n\
bind-address = 127.0.0.1\r\n\
basedir = {basedir_q}\r\n\
datadir = {datadir_q}\r\n\
enable-named-pipe = ON\r\n\
socket = {socket_name}\r\n\
max_connections = 151\r\n\
innodb_buffer_pool_size = 128M\r\n\
character-set-server = utf8mb4\r\n\
log-error = {err_log_q}\r\n"
            )
        }
        "postgresql" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_POSTGRESQL);
            let log_dir_q = to_postgres_single_quoted(&logs_dir);
            format!(
                "# MyEnv Managed PostgreSQL Configuration ({version})\n\
listen_addresses = '127.0.0.1'\n\
port = {port}\n\
max_connections = 100\n\
shared_buffers = '128MB'\n\
logging_collector = on\n\
log_directory = {log_dir_q}\n"
            )
        }
        "mongodb" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MONGODB);
            let engine_data = db_data_dir(data_dir, "mongodb", version)?;
            let dbpath_q = to_forward_slash_quoted(&engine_data);
            let log_q = to_forward_slash_quoted(&logs_dir.join("mongod.log"));
            let rs0_section = if is_mongo_rs0_enabled(data_dir) {
                "replication:\n  replSetName: rs0\n"
            } else {
                "# replication:\n#   replSetName: rs0\n"
            };
            format!(
                "# MyEnv Managed MongoDB Configuration ({version})\n\
storage:\n\
  dbPath: {dbpath_q}\n\
systemLog:\n\
  destination: file\n\
  path: {log_q}\n\
  logAppend: true\n\
net:\n\
  bindIp: 127.0.0.1\n\
  port: {port}\n\
{rs0_section}"
            )
        }
        "qdrant" => {
            let http_port = ports.get("http").copied().unwrap_or(PORT_QDRANT_HTTP);
            let grpc_port = ports.get("grpc").copied().unwrap_or(PORT_QDRANT_GRPC);
            let engine_data = db_data_dir(data_dir, "qdrant", version)?;
            let storage_q = to_forward_slash_quoted(&engine_data);
            let snapshots_q = to_forward_slash_quoted(&paths.backups_dir().join("qdrant"));
            format!(
                "# MyEnv Managed Qdrant Vector DB Configuration ({version})\n\
storage:\n\
  storage_path: {storage_q}\n\
  snapshots_path: {snapshots_q}\n\
service:\n\
  host: 127.0.0.1\n\
  http_port: {http_port}\n\
  grpc_port: {grpc_port}\n\
telemetry_disabled: true\n"
            )
        }
        "sqlite" => {
            let sqlite_dir = db_data_dir(data_dir, "sqlite", version)?;
            let dir_q = to_forward_slash_quoted(&sqlite_dir);
            format!(
                "# MyEnv Managed SQLite / LibSQL Tracker Configuration ({version})\n\
data_dir = {dir_q}\n\
journal_mode = WAL\n\
foreign_keys = ON\n"
            )
        }
        "redis" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_REDIS);
            let redis_data = db_data_dir(data_dir, "redis", version)?;
            let dir_q = to_forward_slash_quoted(&redis_data);
            format!(
                "# MyEnv Managed Redis Configuration ({version} — Community Windows Build)\n\
bind 127.0.0.1\n\
port {port}\n\
dir {dir_q}\n\
appendonly yes\n\
maxmemory 256mb\n\
maxmemory-policy allkeys-lru\n\
# requirepass changeme\n"
            )
        }
        "mailpit" => {
            let smtp_port = ports.get("smtp").copied().unwrap_or(PORT_MAILPIT_SMTP);
            let ui_port = ports.get("ui").copied().unwrap_or(PORT_MAILPIT_UI);
            let db_file =
                to_forward_slash_quoted(&data_dir.join("data").join("mailpit").join("mailpit.db"));
            format!(
                "# MyEnv Managed Mailpit Configuration ({version} — Loopback Only)\n\
smtp_host = 127.0.0.1\n\
smtp_port = {smtp_port}\n\
ui_host = 127.0.0.1\n\
ui_port = {ui_port}\n\
max_messages = 500\n\
database = {db_file}\n"
            )
        }
        "node" | "bun" | "deno" | "go" | "python" | "java" | "rust" | "dotnet" | "flutter" => {
            let env_map = build_runtime_env(service_id, version, data_dir);
            let mut lines = vec![format!("# MyEnv Managed {service_id} Runtime ({version})")];
            for (k, v) in env_map {
                let quoted = if v.contains('\\') || v.contains('/') || v.contains(':') {
                    to_forward_slash_quoted(Path::new(&v))
                } else {
                    format!("\"{v}\"")
                };
                lines.push(format!("{k} = {quoted}"));
            }
            lines.join("\n") + "\n"
        }
        "memcached" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MEMCACHED);
            format!(
                "# MyEnv Managed Memcached Configuration ({version} — Community Windows Build)\n\
listen = 127.0.0.1\n\
port = {port}\n\
memory_mb = 128\n\
max_connections = 1024\n"
            )
        }
        "rabbitmq" => {
            let amqp_port = ports.get("amqp").copied().unwrap_or(PORT_RABBITMQ_AMQP);
            let mgmt_port = ports
                .get("management")
                .copied()
                .unwrap_or(PORT_RABBITMQ_MANAGEMENT);
            format!(
                "# MyEnv Managed RabbitMQ Configuration ({version})\n\
listeners.tcp.default = 127.0.0.1:{amqp_port}\n\
management.tcp.ip = 127.0.0.1\n\
management.tcp.port = {mgmt_port}\n\
loopback_users.guest = false\n"
            )
        }
        "elasticsearch" => {
            let http_port = ports
                .get("http")
                .copied()
                .unwrap_or(PORT_ELASTICSEARCH_HTTP);
            let transport_port = ports
                .get("transport")
                .copied()
                .unwrap_or(PORT_ELASTICSEARCH_TRANSPORT);
            let es_data = to_forward_slash_quoted(&data_dir.join("data").join("elasticsearch"));
            let es_logs = to_forward_slash_quoted(&logs_dir.join("elasticsearch"));
            format!(
                "# MyEnv Managed Elasticsearch Configuration ({version} — Single-Node Local)\n\
cluster.name: myenv-local\n\
node.name: myenv-node-1\n\
discovery.type: single-node\n\
network.host: 127.0.0.1\n\
http.port: {http_port}\n\
transport.port: {transport_port}\n\
path.data: {es_data}\n\
path.logs: {es_logs}\n\
xpack.security.enabled: false\n\
# jvm_heap: -Xms512m -Xmx512m\n"
            )
        }
        "meilisearch" => {
            let port = ports.get("http").copied().unwrap_or(PORT_MEILISEARCH);
            let db_q = to_forward_slash_quoted(&data_dir.join("data").join("meilisearch"));
            format!(
                "# MyEnv Managed Meilisearch Configuration ({version})\n\
http_addr = \"127.0.0.1:{port}\"\n\
db_path = {db_q}\n\
env = \"development\"\n\
no_analytics = true\n"
            )
        }
        "minio" => {
            let s3_port = ports.get("s3").copied().unwrap_or(PORT_MINIO_S3);
            let console_port = ports.get("console").copied().unwrap_or(PORT_MINIO_CONSOLE);
            let minio_data = to_forward_slash_quoted(&data_dir.join("data").join("minio"));
            format!(
                "# MyEnv Managed MinIO Configuration ({version} — Loopback S3 Storage)\n\
address = 127.0.0.1:{s3_port}\n\
console_address = 127.0.0.1:{console_port}\n\
data_dir = {minio_data}\n\
root_user = myenv\n"
            )
        }
        "httpserver" => {
            let port = ports.get("http").copied().unwrap_or(PORT_HTTP_SERVER);
            let root_q = to_forward_slash_quoted(&paths.projects_dir);
            format!(
                "# MyEnv Managed Instant Static HTTP Server ({version})\n\
bind = 127.0.0.1\n\
port = {port}\n\
directory_listing = false\n\
root_dir = {root_q}\n"
            )
        }
        "ftp-srv" => {
            let port = ports.get("ftp").copied().unwrap_or(PORT_FTP);
            let root_q = to_forward_slash_quoted(&paths.projects_dir);
            format!(
                "# MyEnv Managed Embedded FTP Server ({version})\n\
bind = 127.0.0.1\n\
port = {port}\n\
read_only = true\n\
root_dir = {root_q}\n"
            )
        }
        "dns" => {
            let port = ports.get("dns").copied().unwrap_or(PORT_DNS);
            format!(
                "# MyEnv Managed Local Wildcard DNS ({version})\n\
bind = 127.0.0.1\n\
port = {port}\n\
tld = test\n"
            )
        }
        "frankenphp" => {
            format!(
                "# FrankenPHP ({version}) — Linux/macOS/WSL-only on Windows (unsupported_native)\n\
# Use Nginx, Apache, or Caddy natively on Windows, or run FrankenPHP inside WSL2.\n"
            )
        }
        "ollama" => {
            let port = ports.get("http").copied().unwrap_or(PORT_OLLAMA);
            let models_q = to_forward_slash_quoted(&data_dir.join("models").join("ollama"));
            format!(
                "# MyEnv Managed Ollama Configuration ({version})\n\
OLLAMA_HOST = \"127.0.0.1:{port}\"\n\
OLLAMA_MODELS = {models_q}\n"
            )
        }
        "llama-cpp" => {
            let port = ports.get("http").copied().unwrap_or(PORT_LLAMA_CPP);
            let models_q = to_forward_slash_quoted(&paths.models_gguf_dir());
            format!(
                "# MyEnv Managed llama.cpp Server Configuration ({version})\n\
host = 127.0.0.1\n\
port = {port}\n\
models_dir = {models_q}\n\
ctx_size = 4096\n"
            )
        }
        "n8n" => {
            let port = ports.get("http").copied().unwrap_or(PORT_N8N);
            let user_folder_q = to_forward_slash_quoted(&data_dir.join("data").join("n8n"));
            format!(
                "# MyEnv Managed n8n Local Automation Configuration ({version})\n\
N8N_HOST = \"127.0.0.1\"\n\
N8N_PORT = {port}\n\
N8N_USER_FOLDER = {user_folder_q}\n\
N8N_TELEMETRY_DISABLED = true\n"
            )
        }
        other => {
            format!("# MyEnv Managed {other} Configuration ({version})\n")
        }
    };

    Ok(rendered)
}

/// Returns the non-shell config syntax pre-check command (`nginx -t`, `httpd -t`, `caddy validate`)
/// when supported by the service.
pub fn build_config_precheck_command(
    service_id: &str,
    install_dir: &Path,
    config_path: &Path,
) -> Option<NonShellExecSpec> {
    match service_id {
        "nginx" => Some(NonShellExecSpec {
            executable: install_dir.join("nginx.exe").to_string_lossy().into_owned(),
            args: vec![
                "-t".to_string(),
                "-p".to_string(),
                install_dir.to_string_lossy().into_owned(),
                "-c".to_string(),
                config_path.to_string_lossy().into_owned(),
            ],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        }),
        "apache" => Some(NonShellExecSpec {
            executable: install_dir
                .join("bin")
                .join("httpd.exe")
                .to_string_lossy()
                .into_owned(),
            args: vec![
                "-t".to_string(),
                "-f".to_string(),
                config_path.to_string_lossy().into_owned(),
            ],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        }),
        "caddy" => Some(NonShellExecSpec {
            executable: install_dir.join("caddy.exe").to_string_lossy().into_owned(),
            args: vec![
                "validate".to_string(),
                "--config".to_string(),
                config_path.to_string_lossy().into_owned(),
                "--adapter".to_string(),
                "caddyfile".to_string(),
            ],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        }),
        _ => None,
    }
}

/// Builds the direct `NonShellExecSpec` used by [`crate::supervisor::ProcessSupervisor`] to launch
/// a core daemon service without any shell wrapper (`cmd.exe` / `powershell` / `pwsh`).
pub fn build_service_start_spec(
    service_id: &str,
    version: &str,
    install_dir: &Path,
    data_dir: &Path,
    ports: &BTreeMap<String, u16>,
    env_overrides: &BTreeMap<String, String>,
) -> MyEnvResult<NonShellExecSpec> {
    validate_config_path_safe(data_dir)?;
    validate_config_path_safe(install_dir)?;
    for (port_key, &port) in ports {
        if port == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                format!("Invalid port 0 for '{service_id}' ({port_key})"),
            ));
        }
    }

    let config_path = config_path_for_service(data_dir, service_id, version)?;
    let mut spec = match service_id {
        "nginx" => NonShellExecSpec {
            executable: install_dir.join("nginx.exe").to_string_lossy().into_owned(),
            args: vec![
                "-p".to_string(),
                install_dir.to_string_lossy().into_owned(),
                "-c".to_string(),
                config_path.to_string_lossy().into_owned(),
                "-g".to_string(),
                "daemon off;".to_string(),
            ],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        },
        "apache" => NonShellExecSpec {
            executable: install_dir
                .join("bin")
                .join("httpd.exe")
                .to_string_lossy()
                .into_owned(),
            args: vec!["-f".to_string(), config_path.to_string_lossy().into_owned()],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        },
        "caddy" => NonShellExecSpec {
            executable: install_dir.join("caddy.exe").to_string_lossy().into_owned(),
            args: vec![
                "run".to_string(),
                "--config".to_string(),
                config_path.to_string_lossy().into_owned(),
                "--adapter".to_string(),
                "caddyfile".to_string(),
            ],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        },
        "mysql" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MYSQL);
            NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("mysqld.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    format!("--defaults-file={}", config_path.display()),
                    format!("--port={port}"),
                    "--console".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "mariadb" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MARIADB);
            let mariadbd = install_dir.join("bin").join("mariadbd.exe");
            let exe = if mariadbd.is_file() {
                mariadbd
            } else {
                let legacy = install_dir.join("bin").join("mysqld.exe");
                if legacy.is_file() {
                    legacy
                } else {
                    mariadbd
                }
            };
            NonShellExecSpec {
                executable: exe.to_string_lossy().into_owned(),
                args: vec![
                    format!("--defaults-file={}", config_path.display()),
                    format!("--port={port}"),
                    "--console".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "postgresql" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_POSTGRESQL);
            let pg_data = db_data_dir(data_dir, "postgresql", version)?;
            NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("postgres.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "-D".to_string(),
                    pg_data.to_string_lossy().into_owned(),
                    "-p".to_string(),
                    port.to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "mongodb" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MONGODB);
            let mongo_data = db_data_dir(data_dir, "mongodb", version)?;
            let mut args = vec![
                "--config".to_string(),
                config_path.to_string_lossy().into_owned(),
                "--dbpath".to_string(),
                mongo_data.to_string_lossy().into_owned(),
                "--bind_ip".to_string(),
                "127.0.0.1".to_string(),
                "--port".to_string(),
                port.to_string(),
            ];
            let rs0_override = env_overrides
                .get("MYENV_MONGO_RS0")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false);
            if is_mongo_rs0_enabled(data_dir) || rs0_override {
                args.push("--replSet".to_string());
                args.push("rs0".to_string());
            }
            NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("mongod.exe")
                    .to_string_lossy()
                    .into_owned(),
                args,
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "qdrant" => {
            let http_port = ports.get("http").copied().unwrap_or(PORT_QDRANT_HTTP);
            let grpc_port = ports.get("grpc").copied().unwrap_or(PORT_QDRANT_GRPC);
            let qdrant_data = db_data_dir(data_dir, "qdrant", version)?;
            let mut env = BTreeMap::new();
            env.insert("QDRANT__SERVICE__HOST".to_string(), "127.0.0.1".to_string());
            env.insert(
                "QDRANT__SERVICE__HTTP_PORT".to_string(),
                http_port.to_string(),
            );
            env.insert(
                "QDRANT__SERVICE__GRPC_PORT".to_string(),
                grpc_port.to_string(),
            );
            env.insert(
                "QDRANT__STORAGE__STORAGE_PATH".to_string(),
                qdrant_data.to_string_lossy().into_owned(),
            );
            NonShellExecSpec {
                executable: install_dir
                    .join("qdrant.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "--config-path".to_string(),
                    config_path.to_string_lossy().into_owned(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env,
            }
        }
        "sqlite" => {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                "SQLite is a zero-daemon file-based database engine and does not run a background daemon",
            )
            .with_hint("Manage SQLite databases and snapshots directly from the Databases page."));
        }
        "redis" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_REDIS);
            NonShellExecSpec {
                executable: install_dir
                    .join("redis-server.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    config_path.to_string_lossy().into_owned(),
                    "--port".to_string(),
                    port.to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "mailpit" => {
            let smtp_port = ports.get("smtp").copied().unwrap_or(PORT_MAILPIT_SMTP);
            let ui_port = ports.get("ui").copied().unwrap_or(PORT_MAILPIT_UI);
            let db_path = data_dir.join("data").join("mailpit").join("mailpit.db");
            NonShellExecSpec {
                executable: install_dir
                    .join("mailpit.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "--smtp".to_string(),
                    format!("127.0.0.1:{smtp_port}"),
                    "--listen".to_string(),
                    format!("127.0.0.1:{ui_port}"),
                    "--database".to_string(),
                    db_path.to_string_lossy().into_owned(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "memcached" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MEMCACHED);
            NonShellExecSpec {
                executable: install_dir
                    .join("memcached.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "-l".to_string(),
                    "127.0.0.1".to_string(),
                    "-p".to_string(),
                    port.to_string(),
                    "-m".to_string(),
                    "128".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "rabbitmq" => {
            let amqp_port = ports.get("amqp").copied().unwrap_or(PORT_RABBITMQ_AMQP);
            let mgmt_port = ports
                .get("management")
                .copied()
                .unwrap_or(PORT_RABBITMQ_MANAGEMENT);
            let erlang_home = resolve_erlang_home(data_dir)
                .unwrap_or_else(|| data_dir.join("services").join("erlang").join("default"));
            let erl_exe = erlang_home.join("bin").join("erl.exe");
            let rabbit_base = data_dir.join("data").join("rabbitmq");
            let mut env = BTreeMap::new();
            env.insert(
                "ERLANG_HOME".to_string(),
                erlang_home.to_string_lossy().into_owned(),
            );
            env.insert(
                "RABBITMQ_BASE".to_string(),
                rabbit_base.to_string_lossy().into_owned(),
            );
            env.insert(
                "RABBITMQ_CONFIG_FILE".to_string(),
                config_path.to_string_lossy().into_owned(),
            );
            env.insert(
                "RABBITMQ_NODE_IP_ADDRESS".to_string(),
                "127.0.0.1".to_string(),
            );
            env.insert("RABBITMQ_NODE_PORT".to_string(), amqp_port.to_string());
            env.insert(
                "RABBITMQ_MANAGEMENT_PORT".to_string(),
                mgmt_port.to_string(),
            );
            env.insert(
                "RABBITMQ_NODENAME".to_string(),
                "rabbit@localhost".to_string(),
            );

            NonShellExecSpec {
                executable: erl_exe.to_string_lossy().into_owned(),
                args: vec![
                    "-pa".to_string(),
                    install_dir.join("ebin").to_string_lossy().into_owned(),
                    "-noinput".to_string(),
                    "-boot".to_string(),
                    "start_sasl".to_string(),
                    "-s".to_string(),
                    "rabbit".to_string(),
                    "boot".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env,
            }
        }
        "elasticsearch" => {
            let http_port = ports
                .get("http")
                .copied()
                .unwrap_or(PORT_ELASTICSEARCH_HTTP);
            let transport_port = ports
                .get("transport")
                .copied()
                .unwrap_or(PORT_ELASTICSEARCH_TRANSPORT);
            let mut env = BTreeMap::new();
            env.insert("ES_JAVA_OPTS".to_string(), "-Xms512m -Xmx512m".to_string());
            env.insert(
                "ES_PATH_CONF".to_string(),
                install_dir.join("config").to_string_lossy().into_owned(),
            );
            NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("elasticsearch.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "-E".to_string(),
                    "discovery.type=single-node".to_string(),
                    "-E".to_string(),
                    "network.host=127.0.0.1".to_string(),
                    "-E".to_string(),
                    format!("http.port={http_port}"),
                    "-E".to_string(),
                    format!("transport.port={transport_port}"),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env,
            }
        }
        "meilisearch" => {
            let port = ports.get("http").copied().unwrap_or(PORT_MEILISEARCH);
            let db_path = data_dir.join("data").join("meilisearch");
            NonShellExecSpec {
                executable: install_dir
                    .join("meilisearch.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "--http-addr".to_string(),
                    format!("127.0.0.1:{port}"),
                    "--db-path".to_string(),
                    db_path.to_string_lossy().into_owned(),
                    "--no-analytics".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "minio" => {
            let s3_port = ports.get("s3").copied().unwrap_or(PORT_MINIO_S3);
            let console_port = ports.get("console").copied().unwrap_or(PORT_MINIO_CONSOLE);
            let minio_data = data_dir.join("data").join("minio");
            let mut env = BTreeMap::new();
            env.insert("MINIO_ROOT_USER".to_string(), "myenv".to_string());
            env.insert("MINIO_BROWSER".to_string(), "on".to_string());
            NonShellExecSpec {
                executable: install_dir.join("minio.exe").to_string_lossy().into_owned(),
                args: vec![
                    "server".to_string(),
                    minio_data.to_string_lossy().into_owned(),
                    "--address".to_string(),
                    format!("127.0.0.1:{s3_port}"),
                    "--console-address".to_string(),
                    format!("127.0.0.1:{console_port}"),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env,
            }
        }
        "ollama" => {
            let port = ports.get("http").copied().unwrap_or(PORT_OLLAMA);
            let mut env = BTreeMap::new();
            env.insert("OLLAMA_HOST".to_string(), format!("127.0.0.1:{port}"));
            env.insert(
                "OLLAMA_MODELS".to_string(),
                data_dir
                    .join("models")
                    .join("ollama")
                    .to_string_lossy()
                    .into_owned(),
            );
            NonShellExecSpec {
                executable: install_dir
                    .join("ollama.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec!["serve".to_string()],
                working_dir: Some(install_dir.to_path_buf()),
                env,
            }
        }
        "llama-cpp" => {
            let port = ports.get("http").copied().unwrap_or(PORT_LLAMA_CPP);
            NonShellExecSpec {
                executable: install_dir
                    .join("llama-server.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "--host".to_string(),
                    "127.0.0.1".to_string(),
                    "--port".to_string(),
                    port.to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            }
        }
        "n8n" => {
            let port = ports.get("http").copied().unwrap_or(PORT_N8N);
            let node_exe = resolve_managed_node_exe(data_dir)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| "node.exe".to_string());
            let n8n_entry = install_dir
                .join("node_modules")
                .join("n8n")
                .join("bin")
                .join("n8n");
            let mut env = BTreeMap::new();
            env.insert("N8N_HOST".to_string(), "127.0.0.1".to_string());
            env.insert("N8N_PORT".to_string(), port.to_string());
            env.insert(
                "N8N_USER_FOLDER".to_string(),
                data_dir
                    .join("data")
                    .join("n8n")
                    .to_string_lossy()
                    .into_owned(),
            );
            env.insert("N8N_TELEMETRY_DISABLED".to_string(), "true".to_string());
            NonShellExecSpec {
                executable: node_exe,
                args: vec![
                    n8n_entry.to_string_lossy().into_owned(),
                    "start".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env,
            }
        }
        "frankenphp" => {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                "FrankenPHP is marked unsupported_native on Windows (Linux/macOS/WSL-only)",
            )
            .with_hint(
                "Use Nginx, Apache, or Caddy natively on Windows, or run FrankenPHP inside WSL2.",
            ));
        }
        "httpserver" | "ftp-srv" | "dns" => {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "'{service_id}' is a built-in embedded Rust server managed in-process by MyEnv"
                ),
            )
            .with_hint(
                "Control embedded HTTP, FTP, and DNS servers via their dedicated embedded server toggles.",
            ));
        }
        "php" => {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                "PHP FastCGI worker pools are launched via build_php_pool_specs on band 9500-9599",
            )
            .with_hint("Use ServiceManager::start_service for PHP FastCGI pool supervision."));
        }
        "node" | "bun" | "deno" | "go" | "python" | "java" | "rust" | "dotnet" | "flutter" => {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("'{service_id}' is a CLI language runtime rather than a background daemon"),
            )
            .with_hint("Use the Embedded PTY Terminal or .myenv switcher to run CLI runtimes."));
        }
        other => {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("Unknown built-in service '{other}'"),
            ));
        }
    };

    for (k, v) in env_overrides {
        spec.env.insert(k.clone(), v.clone());
    }

    let _ = spec.to_non_shell_command()?;
    Ok(spec)
}

/// Builds a graceful shutdown [`NonShellExecSpec`] (e.g. `nginx -s quit`, `mysqladmin shutdown`,
/// `pg_ctl stop -m fast`) when supported before falling back to Job Object termination.
pub fn build_service_stop_spec(
    service_id: &str,
    version: &str,
    install_dir: &Path,
    data_dir: &Path,
    ports: &BTreeMap<String, u16>,
) -> MyEnvResult<Option<NonShellExecSpec>> {
    let spec = match service_id {
        "nginx" => {
            let config_path = config_path_for_service(data_dir, "nginx", version)?;
            Some(NonShellExecSpec {
                executable: install_dir.join("nginx.exe").to_string_lossy().into_owned(),
                args: vec![
                    "-p".to_string(),
                    install_dir.to_string_lossy().into_owned(),
                    "-c".to_string(),
                    config_path.to_string_lossy().into_owned(),
                    "-s".to_string(),
                    "quit".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            })
        }
        "caddy" => Some(NonShellExecSpec {
            executable: install_dir.join("caddy.exe").to_string_lossy().into_owned(),
            args: vec!["stop".to_string()],
            working_dir: Some(install_dir.to_path_buf()),
            env: BTreeMap::new(),
        }),
        "mysql" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MYSQL);
            Some(NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("mysqladmin.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "--protocol=TCP".to_string(),
                    "-h".to_string(),
                    "127.0.0.1".to_string(),
                    "-P".to_string(),
                    port.to_string(),
                    "-u".to_string(),
                    "root".to_string(),
                    "shutdown".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            })
        }
        "mariadb" => {
            let port = ports.get("tcp").copied().unwrap_or(PORT_MARIADB);
            Some(NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("mariadb-admin.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "--protocol=TCP".to_string(),
                    "-h".to_string(),
                    "127.0.0.1".to_string(),
                    "-P".to_string(),
                    port.to_string(),
                    "-u".to_string(),
                    "root".to_string(),
                    "shutdown".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            })
        }
        "postgresql" => {
            let pg_data = db_data_dir(data_dir, "postgresql", version)?;
            Some(NonShellExecSpec {
                executable: install_dir
                    .join("bin")
                    .join("pg_ctl.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "-D".to_string(),
                    pg_data.to_string_lossy().into_owned(),
                    "-m".to_string(),
                    "fast".to_string(),
                    "stop".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env: BTreeMap::new(),
            })
        }
        "mongodb" => {
            let mongosh = install_dir.join("bin").join("mongosh.exe");
            if mongosh.is_file() {
                let port = ports.get("tcp").copied().unwrap_or(PORT_MONGODB);
                Some(NonShellExecSpec {
                    executable: mongosh.to_string_lossy().into_owned(),
                    args: vec![
                        "--quiet".to_string(),
                        "--host".to_string(),
                        "127.0.0.1".to_string(),
                        "--port".to_string(),
                        port.to_string(),
                        "--eval".to_string(),
                        "db.adminCommand({shutdown: 1})".to_string(),
                    ],
                    working_dir: Some(install_dir.to_path_buf()),
                    env: BTreeMap::new(),
                })
            } else {
                None
            }
        }
        "rabbitmq" => resolve_erlang_home(data_dir).map(|erlang_home| {
            let mut env = BTreeMap::new();
            env.insert(
                "ERLANG_HOME".to_string(),
                erlang_home.to_string_lossy().into_owned(),
            );
            env.insert(
                "RABBITMQ_NODENAME".to_string(),
                "rabbit@localhost".to_string(),
            );
            NonShellExecSpec {
                executable: erlang_home
                    .join("bin")
                    .join("erl.exe")
                    .to_string_lossy()
                    .into_owned(),
                args: vec![
                    "-pa".to_string(),
                    install_dir.join("ebin").to_string_lossy().into_owned(),
                    "-noinput".to_string(),
                    "-s".to_string(),
                    "rabbit_control_main".to_string(),
                    "start".to_string(),
                    "-extra".to_string(),
                    "stop".to_string(),
                ],
                working_dir: Some(install_dir.to_path_buf()),
                env,
            }
        }),
        "qdrant" | "sqlite" | "memcached" | "elasticsearch" | "meilisearch" | "minio"
        | "ollama" | "llama-cpp" | "n8n" => None,
        _ => None,
    };

    if let Some(ref s) = spec {
        let _ = s.to_non_shell_command()?;
    }
    Ok(spec)
}

/// Returns visual configuration field schemas for Dual-Mode Config Editor (`22`).
pub fn visual_config_schema_for_service(service_id: &str) -> Vec<VisualConfigField> {
    match service_id {
        "php" => vec![
            VisualConfigField {
                key: "memory_limit".into(),
                label: "Memory Limit".into(),
                field_type: "size".into(),
                default_value: "512M".into(),
                description: "Maximum amount of memory a PHP script may consume (e.g. 512M or -1).".into(),
            },
            VisualConfigField {
                key: "upload_max_filesize".into(),
                label: "Upload Max Filesize".into(),
                field_type: "size".into(),
                default_value: "64M".into(),
                description: "Maximum allowed size for uploaded files.".into(),
            },
            VisualConfigField {
                key: "post_max_size".into(),
                label: "POST Max Size".into(),
                field_type: "size".into(),
                default_value: "64M".into(),
                description: "Maximum size of HTTP POST payload accepted by PHP.".into(),
            },
            VisualConfigField {
                key: "max_execution_time".into(),
                label: "Max Execution Time (s)".into(),
                field_type: "number".into(),
                default_value: "120".into(),
                description: "Maximum execution time of each script in seconds.".into(),
            },
        ],
        "mysql" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "TCP Port".into(),
                field_type: "number".into(),
                default_value: PORT_MYSQL.to_string(),
                description: "Loopback TCP port for MySQL (default 3306, isolated from MariaDB 3307).".into(),
            },
            VisualConfigField {
                key: "max_connections".into(),
                label: "Max Connections".into(),
                field_type: "number".into(),
                default_value: "151".into(),
                description: "Maximum permitted simultaneous client connections.".into(),
            },
            VisualConfigField {
                key: "innodb_buffer_pool_size".into(),
                label: "InnoDB Buffer Pool Size".into(),
                field_type: "size".into(),
                default_value: "128M".into(),
                description: "Memory allocated to InnoDB data and index caching.".into(),
            },
        ],
        "mariadb" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "TCP Port".into(),
                field_type: "number".into(),
                default_value: PORT_MARIADB.to_string(),
                description: "Loopback TCP port for MariaDB (default 3307, parallel with MySQL 3306).".into(),
            },
            VisualConfigField {
                key: "max_connections".into(),
                label: "Max Connections".into(),
                field_type: "number".into(),
                default_value: "151".into(),
                description: "Maximum permitted simultaneous client connections.".into(),
            },
            VisualConfigField {
                key: "innodb_buffer_pool_size".into(),
                label: "InnoDB Buffer Pool Size".into(),
                field_type: "size".into(),
                default_value: "128M".into(),
                description: "Memory allocated to InnoDB data and index caching.".into(),
            },
        ],
        "postgresql" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "TCP Port".into(),
                field_type: "number".into(),
                default_value: PORT_POSTGRESQL.to_string(),
                description: "Loopback TCP port for PostgreSQL.".into(),
            },
            VisualConfigField {
                key: "max_connections".into(),
                label: "Max Connections".into(),
                field_type: "number".into(),
                default_value: "100".into(),
                description: "Maximum concurrent client connections.".into(),
            },
            VisualConfigField {
                key: "shared_buffers".into(),
                label: "Shared Buffers".into(),
                field_type: "size".into(),
                default_value: "128MB".into(),
                description: "Amount of shared memory dedicated to PostgreSQL buffer cache.".into(),
            },
        ],
        "mongodb" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "TCP Port".into(),
                field_type: "number".into(),
                default_value: PORT_MONGODB.to_string(),
                description: "Loopback TCP port for MongoDB (default 27017).".into(),
            },
            VisualConfigField {
                key: "replSetName".into(),
                label: "Replica Set Name".into(),
                field_type: "text".into(),
                default_value: "rs0".into(),
                description: "Optional 1-node replica set name ('rs0') enabling multi-document transactions.".into(),
            },
        ],
        "qdrant" => vec![
            VisualConfigField {
                key: "http_port".into(),
                label: "HTTP API & Dashboard Port".into(),
                field_type: "number".into(),
                default_value: PORT_QDRANT_HTTP.to_string(),
                description: "Loopback HTTP port for Qdrant REST API and /dashboard UI (default 6333).".into(),
            },
            VisualConfigField {
                key: "grpc_port".into(),
                label: "gRPC Port".into(),
                field_type: "number".into(),
                default_value: PORT_QDRANT_GRPC.to_string(),
                description: "Loopback gRPC port for Qdrant high-throughput vector clients (default 6334).".into(),
            },
        ],
        "nginx" => vec![
            VisualConfigField {
                key: "worker_processes".into(),
                label: "Worker Processes".into(),
                field_type: "text".into(),
                default_value: "auto".into(),
                description: "Number of Nginx worker processes ('auto' or integer).".into(),
            },
            VisualConfigField {
                key: "worker_connections".into(),
                label: "Worker Connections".into(),
                field_type: "number".into(),
                default_value: "1024".into(),
                description: "Maximum simultaneous connections per worker process.".into(),
            },
            VisualConfigField {
                key: "port".into(),
                label: "HTTP Listen Port".into(),
                field_type: "number".into(),
                default_value: PORT_HTTP.to_string(),
                description: "Primary HTTP listen port (shift to 8080 if PID 4 HTTP.sys holds :80).".into(),
            },
        ],
        "apache" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "HTTP Listen Port".into(),
                field_type: "number".into(),
                default_value: PORT_HTTP.to_string(),
                description: "Primary Apache HTTP listen port.".into(),
            },
            VisualConfigField {
                key: "ThreadsPerChild".into(),
                label: "Threads Per Child".into(),
                field_type: "number".into(),
                default_value: "64".into(),
                description: "Constant number of worker threads created by Apache WinNT MPM.".into(),
            },
        ],
        "caddy" => vec![
            VisualConfigField {
                key: "http_port".into(),
                label: "HTTP Port".into(),
                field_type: "number".into(),
                default_value: PORT_HTTP.to_string(),
                description: "Primary HTTP port configured in Caddyfile global options.".into(),
            },
            VisualConfigField {
                key: "https_port".into(),
                label: "HTTPS Port".into(),
                field_type: "number".into(),
                default_value: PORT_HTTPS.to_string(),
                description: "Primary HTTPS port configured in Caddyfile global options.".into(),
            },
        ],
        "redis" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "TCP Port".into(),
                field_type: "number".into(),
                default_value: PORT_REDIS.to_string(),
                description: "Loopback TCP port for Redis.".into(),
            },
            VisualConfigField {
                key: "maxmemory".into(),
                label: "Max Memory".into(),
                field_type: "size".into(),
                default_value: "256mb".into(),
                description: "Memory cap for Redis keys (e.g. 256mb).".into(),
            },
            VisualConfigField {
                key: "appendonly".into(),
                label: "Append-Only Persistence".into(),
                field_type: "boolean".into(),
                default_value: "yes".into(),
                description: "Enable Redis AOF durability ('yes' or 'no').".into(),
            },
            VisualConfigField {
                key: "requirepass".into(),
                label: "Local Password (Optional)".into(),
                field_type: "password".into(),
                default_value: "".into(),
                description: "Optional AUTH password for local Redis connections.".into(),
            },
        ],
        "mailpit" => vec![
            VisualConfigField {
                key: "smtp_port".into(),
                label: "SMTP Port".into(),
                field_type: "number".into(),
                default_value: PORT_MAILPIT_SMTP.to_string(),
                description: "Loopback 127.0.0.1 SMTP capture port (default 1025).".into(),
            },
            VisualConfigField {
                key: "ui_port".into(),
                label: "Web UI Port".into(),
                field_type: "number".into(),
                default_value: PORT_MAILPIT_UI.to_string(),
                description: "Loopback 127.0.0.1 Web UI port hosted inside sandboxed Debug Hub iframe (default 8025).".into(),
            },
            VisualConfigField {
                key: "max_messages".into(),
                label: "Max Retained Messages".into(),
                field_type: "number".into(),
                default_value: "500".into(),
                description: "Maximum number of captured emails kept in local Mailpit SQLite storage.".into(),
            },
        ],
        "memcached" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "TCP Port".into(),
                field_type: "number".into(),
                default_value: PORT_MEMCACHED.to_string(),
                description: "Loopback TCP port for Memcached (Community Windows build, default 11211).".into(),
            },
            VisualConfigField {
                key: "memory_mb".into(),
                label: "Memory Limit (MB)".into(),
                field_type: "number".into(),
                default_value: "128".into(),
                description: "Maximum memory allocated for object caching (-m flag).".into(),
            },
            VisualConfigField {
                key: "max_connections".into(),
                label: "Max Connections".into(),
                field_type: "number".into(),
                default_value: "1024".into(),
                description: "Maximum simultaneous client connections (-c flag).".into(),
            },
        ],
        "rabbitmq" => vec![
            VisualConfigField {
                key: "listeners.tcp.default".into(),
                label: "AMQP Bind Address".into(),
                field_type: "text".into(),
                default_value: format!("127.0.0.1:{PORT_RABBITMQ_AMQP}"),
                description: "Loopback AMQP listener address (default 127.0.0.1:5672).".into(),
            },
            VisualConfigField {
                key: "management.tcp.port".into(),
                label: "Management UI Port".into(),
                field_type: "number".into(),
                default_value: PORT_RABBITMQ_MANAGEMENT.to_string(),
                description: "Loopback HTTP port for rabbitmq_management UI (default 15672).".into(),
            },
        ],
        "elasticsearch" => vec![
            VisualConfigField {
                key: "http.port".into(),
                label: "HTTP Port".into(),
                field_type: "number".into(),
                default_value: PORT_ELASTICSEARCH_HTTP.to_string(),
                description: "Loopback REST API port (default 9200, isolated from PHP FastCGI 9500+).".into(),
            },
            VisualConfigField {
                key: "transport.port".into(),
                label: "Transport Port".into(),
                field_type: "number".into(),
                default_value: PORT_ELASTICSEARCH_TRANSPORT.to_string(),
                description: "Internal node transport port (default 9300).".into(),
            },
            VisualConfigField {
                key: "discovery.type".into(),
                label: "Discovery Type".into(),
                field_type: "text".into(),
                default_value: "single-node".into(),
                description: "Local development single-node discovery mode.".into(),
            },
        ],
        "meilisearch" => vec![
            VisualConfigField {
                key: "http_addr".into(),
                label: "HTTP Bind Address".into(),
                field_type: "text".into(),
                default_value: format!("127.0.0.1:{PORT_MEILISEARCH}"),
                description: "Loopback HTTP address for Meilisearch (default 127.0.0.1:7700).".into(),
            },
            VisualConfigField {
                key: "env".into(),
                label: "Environment Mode".into(),
                field_type: "text".into(),
                default_value: "development".into(),
                description: "Meilisearch runtime environment ('development' or 'production').".into(),
            },
        ],
        "minio" => vec![
            VisualConfigField {
                key: "address".into(),
                label: "S3 API Bind Address".into(),
                field_type: "text".into(),
                default_value: format!("127.0.0.1:{PORT_MINIO_S3}"),
                description: "Loopback S3 API bind address (default 127.0.0.1:9000).".into(),
            },
            VisualConfigField {
                key: "console_address".into(),
                label: "Console Bind Address".into(),
                field_type: "text".into(),
                default_value: format!("127.0.0.1:{PORT_MINIO_CONSOLE}"),
                description: "Loopback MinIO Web Console bind address (default 127.0.0.1:9001).".into(),
            },
        ],
        "httpserver" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "HTTP Port".into(),
                field_type: "number".into(),
                default_value: PORT_HTTP_SERVER.to_string(),
                description: "Loopback port for Instant Static HTTP Server (default 8080).".into(),
            },
            VisualConfigField {
                key: "directory_listing".into(),
                label: "Directory Listing".into(),
                field_type: "boolean".into(),
                default_value: "false".into(),
                description: "Render safe HTML-escaped directory listings when index.html is absent.".into(),
            },
        ],
        "ftp-srv" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "FTP Port".into(),
                field_type: "number".into(),
                default_value: PORT_FTP.to_string(),
                description: "Non-privileged loopback port for Embedded FTP Server (default 2121).".into(),
            },
            VisualConfigField {
                key: "read_only".into(),
                label: "Read-Only Mode".into(),
                field_type: "boolean".into(),
                default_value: "true".into(),
                description: "Block STOR/DELE write commands when enabled.".into(),
            },
        ],
        "dns" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "DNS Port".into(),
                field_type: "number".into(),
                default_value: PORT_DNS.to_string(),
                description: "Local Wildcard DNS UDP+TCP port (default 53).".into(),
            },
            VisualConfigField {
                key: "tld".into(),
                label: "Wildcard TLD".into(),
                field_type: "text".into(),
                default_value: "test".into(),
                description: "Top-level domain answered with 127.0.0.1 / ::1 (default 'test').".into(),
            },
        ],
        "ollama" => vec![
            VisualConfigField {
                key: "OLLAMA_HOST".into(),
                label: "Ollama Bind Host".into(),
                field_type: "text".into(),
                default_value: format!("127.0.0.1:{PORT_OLLAMA}"),
                description: "Loopback API endpoint for headless ollama serve (default 127.0.0.1:11434).".into(),
            },
        ],
        "llama-cpp" => vec![
            VisualConfigField {
                key: "port".into(),
                label: "HTTP Server Port".into(),
                field_type: "number".into(),
                default_value: PORT_LLAMA_CPP.to_string(),
                description: "Loopback HTTP port for llama-server.exe (default 8081).".into(),
            },
            VisualConfigField {
                key: "ctx_size".into(),
                label: "Context Window Size".into(),
                field_type: "number".into(),
                default_value: "4096".into(),
                description: "Default token context size passed to llama.cpp.".into(),
            },
        ],
        "n8n" => vec![
            VisualConfigField {
                key: "N8N_PORT".into(),
                label: "HTTP Port".into(),
                field_type: "number".into(),
                default_value: PORT_N8N.to_string(),
                description: "Loopback HTTP port for n8n workflow editor (default 5678).".into(),
            },
        ],
        "go" | "python" | "java" | "rust" | "dotnet" | "flutter" | "node" | "bun" | "deno" => vec![
            VisualConfigField {
                key: "runtime_version".into(),
                label: "Managed Runtime".into(),
                field_type: "text".into(),
                default_value: "auto".into(),
                description: "Isolated toolchain environment managed via .myenv and PATH junctions.".into(),
            },
        ],
        "sqlite" => vec![
            VisualConfigField {
                key: "journal_mode".into(),
                label: "Journal Mode".into(),
                field_type: "text".into(),
                default_value: "WAL".into(),
                description: "Default SQLite journaling mode for local projects.".into(),
            },
        ],
        _ => Vec::new(),
    }
}

/// Concrete [`ServiceDriver`] implementation backed by a manifest entry plus full Windows
/// lifecycle behavior for all 12 Phase 2 core services (and transparent catalog metadata for the
/// remaining 21 built-in modules).
#[derive(Debug, Clone)]
pub struct CoreServiceDriver {
    entry: ServiceManifestEntry,
}

impl CoreServiceDriver {
    pub fn new(entry: ServiceManifestEntry) -> Self {
        Self { entry }
    }

    pub fn entry(&self) -> &ServiceManifestEntry {
        &self.entry
    }

    /// Resolves the executable path inside `install_dir` for this service's manifest `bin_rel_path`,
    /// rejecting any symlinks or NTFS reparse points along the relative path.
    pub fn resolve_binary_path(&self, install_dir: &Path) -> Option<PathBuf> {
        if self.entry.bin_rel_path.starts_with("embedded://") {
            return Some(PathBuf::from(&self.entry.bin_rel_path));
        }
        if let Some(primary) = resolve_non_reparse_rel_file(install_dir, &self.entry.bin_rel_path) {
            return Some(primary);
        }
        if self.entry.id == "mariadb" {
            if let Some(legacy) = resolve_non_reparse_rel_file(install_dir, "bin/mysqld.exe") {
                return Some(legacy);
            }
        }
        None
    }
}

fn resolve_non_reparse_rel_file(base: &Path, rel: &str) -> Option<PathBuf> {
    let mut cur = base.to_path_buf();
    let mut saw_segment = false;
    for comp in Path::new(rel).components() {
        let std::path::Component::Normal(part) = comp else {
            return None;
        };
        saw_segment = true;
        cur.push(part);
        let meta = fs::symlink_metadata(&cur).ok()?;
        if is_metadata_reparse_or_symlink(&meta) {
            return None;
        }
    }
    if !saw_segment {
        return None;
    }
    let meta = fs::symlink_metadata(&cur).ok()?;
    if meta.is_file() && !is_metadata_reparse_or_symlink(&meta) {
        Some(cur)
    } else {
        None
    }
}

/// Constructs [`ServiceDriver`] instances for all 33 built-in modules declared in `manifest`.
pub fn build_all_drivers(manifest: &ServiceManifest) -> BTreeMap<String, Arc<dyn ServiceDriver>> {
    let mut map: BTreeMap<String, Arc<dyn ServiceDriver>> = BTreeMap::new();
    for entry in &manifest.services {
        map.insert(
            entry.id.clone(),
            Arc::new(CoreServiceDriver::new(entry.clone())),
        );
    }
    map
}

#[async_trait]
impl ServiceDriver for CoreServiceDriver {
    fn id(&self) -> &str {
        &self.entry.id
    }

    fn category(&self) -> ServiceCategory {
        self.entry.category
    }

    fn platform_support(&self, os: &str) -> PlatformSupport {
        self.entry
            .platform_support
            .get(os)
            .cloned()
            .unwrap_or(PlatformSupport::PlannedV2)
    }

    async fn discover_installed(&self, data_dir: &Path) -> MyEnvResult<Vec<InstalledVersion>> {
        let mut versions = Vec::new();
        let service_root = data_dir.join("services").join(&self.entry.id);
        let root_meta = match fs::symlink_metadata(&service_root) {
            Ok(meta) => meta,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(versions),
            Err(err) => {
                return Err(MyEnvError::from_io(
                    format!(
                        "Failed inspecting service root '{}' for '{}'",
                        service_root.display(),
                        self.entry.id
                    ),
                    err,
                ));
            }
        };
        if is_metadata_reparse_or_symlink(&root_meta) || !root_meta.is_dir() {
            return Ok(versions);
        }

        let primary_port = self.entry.default_ports.values().next().copied();
        let entries = fs::read_dir(&service_root).map_err(|e| {
            MyEnvError::from_io(
                format!(
                    "Failed scanning installed versions for '{}' at '{}'",
                    self.entry.id,
                    service_root.display()
                ),
                e,
            )
        })?;

        for dir_entry in entries.flatten() {
            let path = dir_entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_metadata_reparse_or_symlink(&meta) || !meta.is_dir() {
                continue;
            }
            let Some(ver_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if ver_name.starts_with('.') || validate_service_segment("version", ver_name).is_err() {
                continue;
            }
            if let Some(bin_path) = self.resolve_binary_path(&path) {
                versions.push(InstalledVersion {
                    service_id: self.entry.id.clone(),
                    version: ver_name.to_string(),
                    install_path: path,
                    bin_path,
                    port: primary_port,
                    sha256: None,
                });
            }
        }

        versions.sort_by(|a, b| b.version.cmp(&a.version));
        Ok(versions)
    }

    async fn fetch_online_versions(&self) -> MyEnvResult<Vec<AvailableVersion>> {
        Ok(self
            .entry
            .versions
            .iter()
            .map(|v| AvailableVersion {
                version: v.version.clone(),
                channel: v.channel.clone(),
                archive_type: v.archive_type.clone(),
                url: v.url.clone(),
                sha256: v.sha256.clone(),
            })
            .collect())
    }

    async fn install_version(
        &self,
        req: InstallRequest,
        _progress: ProgressTx,
    ) -> MyEnvResult<InstalledVersion> {
        let support = self.platform_support("windows-x64");
        if !support.is_installable_on_host() {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "Service '{}' is not installable natively on windows-x64 ({support:?})",
                    self.entry.id
                ),
            ));
        }

        Err(MyEnvError::new(
            ErrorCode::ErrDownloadFailed,
            format!(
                "Use DownloadManager with a manifest-verified SHA-256 archive to install '{}@{}'",
                req.service_id, req.version
            ),
        ))
    }

    async fn generate_config(&self, ctx: &ServiceConfigContext) -> MyEnvResult<()> {
        let content = generate_default_config_content(
            &self.entry.id,
            &ctx.version.version,
            &ctx.data_dir,
            &ctx.ports,
        )?;
        let cfg_path =
            config_path_for_service(&ctx.data_dir, &self.entry.id, &ctx.version.version)?;
        let format = config_format_for_service(&self.entry.id);
        save_config_with_backup(&cfg_path, &content, format)?;
        Ok(())
    }

    async fn start(
        &self,
        version: &InstalledVersion,
        ctx: &StartContext,
    ) -> MyEnvResult<RunningHandle> {
        let support = self.platform_support("windows-x64");
        if !support.is_installable_on_host() {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "Cannot start '{}' on windows-x64: {:?}",
                    self.entry.id, support
                ),
            ));
        }

        // Validate that a direct non-shell command can be constructed before delegating to ServiceManager.
        let _spec = build_service_start_spec(
            &self.entry.id,
            &version.version,
            &version.install_path,
            &ctx.data_dir,
            &ctx.ports,
            &ctx.env_overrides,
        )?;

        Err(MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Start '{}' through ServiceManager::start_service so GlobalPortRegistry and ProcessSupervisor Job Object supervise the child process",
                self.entry.id
            ),
        ))
    }

    async fn stop(&self, handle: &RunningHandle, _graceful_timeout: Duration) -> MyEnvResult<()> {
        if !is_pid_running(handle.pid) {
            return Ok(());
        }
        Err(MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            format!(
                "Stop '{}' (PID {}) through ServiceManager::stop_service so ProcessSupervisor reaps the Job Object cleanly",
                handle.service_id, handle.pid
            ),
        ))
    }

    async fn health_check(&self, handle: &RunningHandle) -> HealthState {
        if handle.pid == 0 || !is_pid_running(handle.pid) {
            return HealthState::Stopped;
        }
        if let Some(&port) = handle.bound_ports.first() {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            match TcpStream::connect_timeout(&addr, Duration::from_millis(250)) {
                Ok(_) => HealthState::Healthy,
                Err(_) => HealthState::Starting,
            }
        } else {
            HealthState::Healthy
        }
    }

    async fn diagnose_and_heal(&self, ctx: &DiagnoseContext) -> MyEnvResult<DiagnoseReport> {
        let mut issues = Vec::new();
        let mut healed_actions = Vec::new();

        if let Err(err) = guard_non_cloud_sync_dir(&ctx.data_dir) {
            issues.push(err.message);
        }

        if self.entry.id == "frankenphp" {
            issues.push(
                "FrankenPHP is Linux/macOS/WSL-only on Windows (unsupported_native). Use Nginx, Apache, or Caddy natively.".to_string(),
            );
            return Ok(DiagnoseReport {
                service_id: self.entry.id.clone(),
                healthy: false,
                issues,
                healed_actions,
            });
        }

        if self.entry.id == "rabbitmq" && resolve_erlang_home(&ctx.data_dir).is_none() {
            issues.push(
                "Erlang/OTP runtime (ERLANG_HOME) not found under <DataDir>/services/erlang or system environment.".to_string(),
            );
        }

        if self.entry.id == "n8n" && resolve_managed_node_exe(&ctx.data_dir).is_none() {
            issues.push(
                "Managed Node.js runtime not found under <DataDir>/services/node; install Node.js before running n8n.".to_string(),
            );
        }

        let is_embedded = self.entry.bin_rel_path.starts_with("embedded://");
        if let Some(ver) = &ctx.version {
            if !ver.bin_path.is_file() && !is_embedded {
                issues.push(format!(
                    "Expected binary missing at '{}'",
                    ver.bin_path.display()
                ));
            }
            if let Ok(cfg_path) =
                config_path_for_service(&ctx.data_dir, &self.entry.id, &ver.version)
            {
                if !cfg_path.is_file() {
                    if let Ok(content) = generate_default_config_content(
                        &self.entry.id,
                        &ver.version,
                        &ctx.data_dir,
                        &self.entry.default_ports,
                    ) {
                        let fmt = config_format_for_service(&self.entry.id);
                        if save_config_with_backup(&cfg_path, &content, fmt).is_ok() {
                            healed_actions.push(format!(
                                "Generated missing default configuration at '{}'",
                                cfg_path.display()
                            ));
                        }
                    }
                }
            }
        } else if is_embedded {
            if let Ok(cfg_path) = config_path_for_service(&ctx.data_dir, &self.entry.id, "embedded")
            {
                if !cfg_path.is_file() {
                    if let Ok(content) = generate_default_config_content(
                        &self.entry.id,
                        "embedded",
                        &ctx.data_dir,
                        &self.entry.default_ports,
                    ) {
                        let fmt = config_format_for_service(&self.entry.id);
                        if save_config_with_backup(&cfg_path, &content, fmt).is_ok() {
                            healed_actions.push(format!(
                                "Generated missing embedded configuration at '{}'",
                                cfg_path.display()
                            ));
                        }
                    }
                }
            }
        }

        Ok(DiagnoseReport {
            service_id: self.entry.id.clone(),
            healthy: issues.is_empty(),
            issues,
            healed_actions,
        })
    }

    fn config_schema(&self) -> Vec<VisualConfigField> {
        visual_config_schema_for_service(&self.entry.id)
    }

    fn log_paths(&self, _version: &InstalledVersion, data_dir: &Path) -> Vec<LogFileRef> {
        self.entry
            .log_paths
            .iter()
            .map(|rel| {
                let name = Path::new(rel)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| rel.clone());
                LogFileRef {
                    name,
                    path: data_dir.join(rel),
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::config_patcher::validate_config_syntax;
    use myenv_core::new_uuid_v4;
    use std::env;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn m4_postgres_apostrophe_apache_quoted_srvroot_node_quoting_and_newline_rejection() {
        let apostrophe_dir = PathBuf::from(r"C:\Users\O'Connor\MyEnv Data");

        // PostgreSQL escapes single quotes (`'` -> `''`) cleanly
        let pg_cfg = generate_default_config_content(
            "postgresql",
            "17.2",
            &apostrophe_dir,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(
            pg_cfg.contains("log_directory = 'C:/Users/O''Connor/MyEnv Data/logs'"),
            "Expected escaped single quotes in PostgreSQL config:\n{pg_cfg}"
        );
        assert!(validate_config_syntax(ConfigFormat::Conf, &pg_cfg).is_empty());

        // Apache quotes ServerRoot "${SRVROOT}" so spaces work cleanly
        let apache_cfg =
            generate_default_config_content("apache", "2.4.62", &apostrophe_dir, &BTreeMap::new())
                .unwrap();
        assert!(
            apache_cfg.contains("ServerRoot \"${SRVROOT}\""),
            "Expected quoted ServerRoot in Apache config:\n{apache_cfg}"
        );
        assert!(validate_config_syntax(ConfigFormat::Apache, &apache_cfg).is_empty());

        // Node / Bun / Deno config paths use to_forward_slash_quoted
        for runtime in ["node", "bun", "deno"] {
            let rt_cfg = generate_default_config_content(
                runtime,
                "22.14.0",
                &apostrophe_dir,
                &BTreeMap::new(),
            )
            .unwrap();
            assert!(rt_cfg.contains("\"C:/Users/O'Connor/MyEnv Data/"));
            assert!(!rt_cfg.contains('\\'));
        }

        // CR / LF / NUL in DataDir rejected upfront
        for bad_dir in [
            PathBuf::from("C:\\Users\\Dev\nInjected\\MyEnv"),
            PathBuf::from("C:\\Users\\Dev\rInjected\\MyEnv"),
            PathBuf::from("C:\\Users\\Dev\0Injected\\MyEnv"),
        ] {
            let err =
                generate_default_config_content("nginx", "1.27.4", &bad_dir, &BTreeMap::new())
                    .unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);
        }
    }

    #[test]
    fn m5_daemon_start_specs_propagate_overridden_ports_to_cli_flags() {
        let base = PathBuf::from(r"C:\MyEnvTestData");

        let mut redis_ports = BTreeMap::new();
        redis_ports.insert("tcp".to_string(), 6389);
        let redis_spec = build_service_start_spec(
            "redis",
            "7.4.2",
            &base.join("services").join("redis").join("7.4.2"),
            &base,
            &redis_ports,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(redis_spec.args.windows(2).any(|w| w == ["--port", "6389"]));

        let mut pg_ports = BTreeMap::new();
        pg_ports.insert("tcp".to_string(), 5439);
        let pg_spec = build_service_start_spec(
            "postgresql",
            "17.2",
            &base.join("services").join("postgresql").join("17.2"),
            &base,
            &pg_ports,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(pg_spec.args.windows(2).any(|w| w == ["-p", "5439"]));

        let mut mysql_ports = BTreeMap::new();
        mysql_ports.insert("tcp".to_string(), 3316);
        let mysql_spec = build_service_start_spec(
            "mysql",
            "8.4.5",
            &base.join("services").join("mysql").join("8.4.5"),
            &base,
            &mysql_ports,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(mysql_spec.args.contains(&"--port=3316".to_string()));

        let mut maria_ports = BTreeMap::new();
        maria_ports.insert("tcp".to_string(), 3317);
        let maria_spec = build_service_start_spec(
            "mariadb",
            "11.4.4",
            &base.join("services").join("mariadb").join("11.4.4"),
            &base,
            &maria_ports,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(maria_spec.args.contains(&"--port=3317".to_string()));

        let mut mailpit_ports = BTreeMap::new();
        mailpit_ports.insert("smtp".to_string(), 2025);
        mailpit_ports.insert("ui".to_string(), 9025);
        let mp_spec = build_service_start_spec(
            "mailpit",
            "1.22.3",
            &base.join("services").join("mailpit").join("1.22.3"),
            &base,
            &mailpit_ports,
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(mp_spec
            .args
            .windows(2)
            .any(|w| w == ["--smtp", "127.0.0.1:2025"]));
        assert!(mp_spec
            .args
            .windows(2)
            .any(|w| w == ["--listen", "127.0.0.1:9025"]));
    }

    #[test]
    fn l3_case_insensitive_db_init_guard_and_strict_segment_validation() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-l3-guard-{}", new_uuid_v4())));
        let mysql_dir = dir.0.join("mysql-8.4");
        let pg_dir = dir.0.join("pg-17");
        fs::create_dir_all(&mysql_dir).unwrap();
        fs::create_dir_all(&pg_dir).unwrap();

        fs::write(mysql_dir.join("ibdata1"), b"innodb").unwrap();
        fs::write(pg_dir.join("PG_VERSION"), b"17\n").unwrap();

        for mixed_mysql in ["MySQL", "MYSQL", "MySql", " MariaDB "] {
            let err = check_data_dir_init_guard(mixed_mysql, &mysql_dir).unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);
            assert!(err.message.contains("ibdata1"));
        }
        let pg_err = check_data_dir_init_guard("PostgreSQL", &pg_dir).unwrap_err();
        assert_eq!(pg_err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(pg_err.message.contains("PG_VERSION"));

        // `validate_service_segment` rejects whitespace padding, dots, and Windows reserved names
        let bad_segments = [
            "",
            " ",
            " mysql",
            "mysql ",
            "8.4.5\n",
            ".",
            "..",
            "a..b",
            ".hidden",
            "8.4.",
            "8.4 ",
            "CON",
            "con.txt",
            "PRN",
            "AUX",
            "NUL",
            "COM1",
            "LPT9",
            "php/evil",
            r"php\evil",
            "php:ads",
            "bad\0seg",
        ];
        for seg in bad_segments {
            let err = validate_service_segment("service_id", seg).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for segment '{seg}'"
            );
        }
    }

    #[test]
    fn p3_5_sqlite_data_dir_guard_propagates_non_not_found_read_dir_errors() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-p35-guard-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        // Missing SQLite DataDir returns Ok(())
        let missing_dir = dir.0.join("sqlite-missing");
        assert!(check_data_dir_init_guard("sqlite", &missing_dir).is_ok());

        // Non-directory file at SQLite DataDir triggers a non-NotFound `read_dir` error -> MUST fail closed!
        let file_instead_of_dir = dir.0.join("sqlite-file");
        fs::write(&file_instead_of_dir, b"not a directory").unwrap();
        let err = check_data_dir_init_guard("sqlite", &file_instead_of_dir).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrInternal);
        assert!(err.message.contains("failing closed"));
    }

    #[tokio::test]
    async fn phase4_all_33_builtin_drivers_and_9_bundled_tools_have_complete_coverage() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-33-drivers-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        let manifest = ServiceManifest::load_embedded().unwrap();
        assert_eq!(manifest.services.len(), 33);
        assert_eq!(ALL_BUILTIN_SERVICE_IDS.len(), 33);
        let drivers = build_all_drivers(&manifest);
        assert_eq!(drivers.len(), 33);

        // Every single one of the 33 services has valid config path, generated default config, and runtime env
        for svc in &manifest.services {
            assert!(
                ALL_BUILTIN_SERVICE_IDS.contains(&svc.id.as_str()),
                "Missing service '{}' in ALL_BUILTIN_SERVICE_IDS",
                svc.id
            );
            let cfg_path = config_path_for_service(&dir.0, &svc.id, "1.0.0").unwrap();
            assert!(!cfg_path.as_os_str().is_empty());

            let generated =
                generate_default_config_content(&svc.id, "1.0.0", &dir.0, &svc.default_ports)
                    .unwrap();
            assert!(
                !generated.trim().is_empty(),
                "Generated config for '{}' must not be empty",
                svc.id
            );

            let env_map = build_runtime_env(&svc.id, "1.0.0", &dir.0);
            if matches!(
                svc.id.as_str(),
                "go" | "python"
                    | "java"
                    | "rust"
                    | "dotnet"
                    | "flutter"
                    | "ollama"
                    | "n8n"
                    | "rabbitmq"
                    | "elasticsearch"
                    | "meilisearch"
            ) {
                assert!(
                    !env_map.is_empty(),
                    "Expected runtime env injections for '{}'",
                    svc.id
                );
            }
        }

        // Verify new Phase 4 daemon start specs produce valid NonShellExecSpec without shell wrappers
        for (svc_id, expected_arg) in [
            ("memcached", "11211"),
            ("rabbitmq", "rabbit"),
            ("elasticsearch", "discovery.type=single-node"),
            ("meilisearch", "127.0.0.1:7700"),
            ("minio", "127.0.0.1:9000"),
            ("ollama", "serve"),
            ("llama-cpp", "127.0.0.1"),
            ("n8n", "start"),
        ] {
            let install_dir = dir.0.join("services").join(svc_id).join("1.0.0");
            let spec = build_service_start_spec(
                svc_id,
                "1.0.0",
                &install_dir,
                &dir.0,
                &BTreeMap::new(),
                &BTreeMap::new(),
            )
            .unwrap_or_else(|e| panic!("Expected start spec for '{svc_id}', got error: {e}"));
            assert!(
                spec.args.iter().any(|a| a.contains(expected_arg)),
                "Expected arg containing '{expected_arg}' for '{svc_id}', got {:?}",
                spec.args
            );
            assert!(spec.to_non_shell_command().is_ok());
        }

        // FrankenPHP must be cleanly blocked on Windows as unsupported_native
        let franken_err = build_service_start_spec(
            "frankenphp",
            "1.0.0",
            &dir.0.join("services").join("frankenphp").join("1.0.0"),
            &dir.0,
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap_err();
        assert_eq!(franken_err.code, ErrorCode::ErrProcessStartFailed);
        assert!(franken_err.message.contains("unsupported_native"));

        let franken_diag = drivers["frankenphp"]
            .diagnose_and_heal(&DiagnoseContext {
                data_dir: dir.0.clone(),
                version: None,
            })
            .await
            .unwrap();
        assert!(!franken_diag.healthy);

        // Verify all 9 bundled tools list cleanly and detect installation accurately
        let cf_path = dir
            .0
            .join("tools")
            .join("cloudflared")
            .join("cloudflared.exe");
        fs::create_dir_all(cf_path.parent().unwrap()).unwrap();
        fs::write(&cf_path, b"stub").unwrap();

        let tools = list_bundled_tools(&manifest, &dir.0);
        assert_eq!(tools.len(), 9);
        let cf_tool = tools.iter().find(|t| t.id == "cloudflared").unwrap();
        assert!(cf_tool.installed);
        let mkcert_tool = tools.iter().find(|t| t.id == "mkcert").unwrap();
        assert!(!mkcert_tool.installed);
    }
}
