use crate::core_drivers::{
    check_data_dir_init_guard, config_path_for_service, db_data_dir, db_named_pipe_path,
    generate_default_config_content, is_mongo_rs0_enabled, write_mongo_rs0_enabled,
};
use crate::port_registry::{
    PORT_MARIADB, PORT_MONGODB, PORT_MYSQL, PORT_POSTGRESQL, PORT_QDRANT_GRPC, PORT_QDRANT_HTTP,
};
use crate::service_manager::ServiceManager;
use crate::supervisor::ProcessSupervisor;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use myenv_core::config_patcher::{save_config_with_backup, ConfigFormat};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::paths::{
    guard_non_cloud_sync_dir, is_metadata_reparse_or_symlink, is_windows_reserved_device_name,
    validate_local_path_no_reparse,
};
use myenv_core::platform::NonShellCommand;
use myenv_core::{new_uuid_v4, utc_now, utc_now_rfc3339};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Component, Path, PathBuf, Prefix};
use std::time::Duration;

/// Maximum decompressed snapshot size accepted on restore (256 MiB) to defend against gzip bombs.
pub const MAX_SNAPSHOT_DECOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

/// Exact 6 v1.0 portable native database engines (`SERVICE_MANIFEST.md §2.3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortableDbEngineId {
    Mysql,
    Mariadb,
    Postgresql,
    Sqlite,
    Mongodb,
    Qdrant,
}

impl PortableDbEngineId {
    pub const ALL: [PortableDbEngineId; 6] = [
        Self::Mysql,
        Self::Mariadb,
        Self::Postgresql,
        Self::Sqlite,
        Self::Mongodb,
        Self::Qdrant,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Mysql => "mysql",
            Self::Mariadb => "mariadb",
            Self::Postgresql => "postgresql",
            Self::Sqlite => "sqlite",
            Self::Mongodb => "mongodb",
            Self::Qdrant => "qdrant",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Mysql => "MySQL",
            Self::Mariadb => "MariaDB",
            Self::Postgresql => "PostgreSQL",
            Self::Sqlite => "SQLite / LibSQL",
            Self::Mongodb => "MongoDB",
            Self::Qdrant => "Qdrant (Vector DB)",
        }
    }

    pub fn default_version(&self) -> &'static str {
        match self {
            Self::Mysql => "8.4",
            Self::Mariadb => "11.4",
            Self::Postgresql => "17",
            Self::Sqlite => "3.47",
            Self::Mongodb => "8.0",
            Self::Qdrant => "1.12",
        }
    }

    pub fn primary_port(&self) -> Option<u16> {
        match self {
            Self::Mysql => Some(PORT_MYSQL),
            Self::Mariadb => Some(PORT_MARIADB),
            Self::Postgresql => Some(PORT_POSTGRESQL),
            Self::Sqlite => None,
            Self::Mongodb => Some(PORT_MONGODB),
            Self::Qdrant => Some(PORT_QDRANT_HTTP),
        }
    }

    pub fn secondary_port(&self) -> Option<u16> {
        match self {
            Self::Qdrant => Some(PORT_QDRANT_GRPC),
            _ => None,
        }
    }

    pub fn snapshot_extension(&self) -> &'static str {
        match self {
            Self::Mysql | Self::Mariadb | Self::Postgresql => "sql.gz",
            Self::Sqlite => "sqlite.gz",
            Self::Mongodb | Self::Qdrant => "json.gz",
        }
    }

    pub fn from_db_str(raw: &str) -> MyEnvResult<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "mysql" => Ok(Self::Mysql),
            "mariadb" => Ok(Self::Mariadb),
            "postgresql" | "postgres" => Ok(Self::Postgresql),
            "sqlite" => Ok(Self::Sqlite),
            "mongodb" | "mongo" => Ok(Self::Mongodb),
            "qdrant" => Ok(Self::Qdrant),
            other => Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Unsupported portable database engine '{other}'"),
            )),
        }
    }
}

/// Frozen Phase 3 IPC DTO matching `DbEngineStatus`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbEngineStatus {
    pub engine: PortableDbEngineId,
    pub name: String,
    pub version: String,
    pub installed: bool,
    pub running: bool,
    pub port: Option<u16>,
    pub secondary_port: Option<u16>,
    pub named_pipe: Option<String>,
    pub data_dir: String,
    pub data_dir_locked: bool,
    pub data_dir_guard_reason: String,
    pub mongo_replica_set_rs0: bool,
    pub database_count: usize,
    pub dsn_example: String,
}

/// Frozen Phase 3 IPC DTO matching `DatabaseItem`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseItem {
    pub engine: PortableDbEngineId,
    pub name: String,
    pub size_bytes: u64,
    pub tables_or_collections: usize,
    pub file_path: Option<String>,
    pub charset: Option<String>,
    pub snapshot_count: usize,
    pub is_system_db: bool,
}

/// Frozen Phase 3 IPC DTO matching `DbSnapshotRecord`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DbSnapshotRecord {
    pub id: String,
    pub site_id: Option<String>,
    pub engine: PortableDbEngineId,
    pub database_name: String,
    pub label: String,
    pub file_path: String,
    pub is_pre_restore_safety: bool,
    pub size_bytes: u64,
    pub created_at: String,
}

/// Frozen Phase 3 IPC DTO matching `RestoreSnapshotResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreSnapshotResult {
    pub restored_snapshot_id: String,
    pub engine: PortableDbEngineId,
    pub database_name: String,
    pub safety_snapshot: Option<DbSnapshotRecord>,
    pub message: String,
}

/// Frozen Phase 3 IPC DTO matching `DropDatabaseResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DropDatabaseResult {
    pub engine: PortableDbEngineId,
    pub database_name: String,
    pub dropped: bool,
    pub preserved_snapshots_count: usize,
    pub backups_dir: String,
}

/// Frozen Phase 3 IPC enum matching `AdminUiKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminUiKind {
    Dbgate,
    Adminer,
    Phpmyadmin,
    QdrantDashboard,
    Tableplus,
    Dbeaver,
    Datagrip,
    CopyDsn,
}

/// Frozen Phase 3 IPC DTO matching `AdminUiLaunchResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUiLaunchResult {
    pub tool: AdminUiKind,
    pub engine: PortableDbEngineId,
    pub database_name: Option<String>,
    pub launched: bool,
    pub fallback_used: Option<AdminUiKind>,
    pub target_url_or_dsn: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalDbCatalogEntry {
    name: String,
    file_path: Option<String>,
    charset: Option<String>,
    created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LocalDbCatalogFile {
    databases: Vec<LocalDbCatalogEntry>,
}

/// Validates safe database/collection identifier (`^[A-Za-z0-9_-]{1,64}$`, no leading `-`,
/// no Windows reserved device names).
pub fn validate_database_name(name: &str) -> MyEnvResult<()> {
    if name.is_empty()
        || name.len() > 64
        || name != name.trim()
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        || is_windows_reserved_device_name(name)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Invalid database identifier '{name}': use 1..=64 ASCII letters, digits, '_' or '-' (cannot start with '-')"
            ),
        ));
    }
    Ok(())
}

/// Returns `true` for protected system databases that must never be created or dropped by users.
pub fn is_system_database(engine: PortableDbEngineId, name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    match engine {
        PortableDbEngineId::Mysql | PortableDbEngineId::Mariadb => matches!(
            lower.as_str(),
            "mysql" | "information_schema" | "performance_schema" | "sys"
        ),
        PortableDbEngineId::Postgresql => {
            matches!(lower.as_str(), "postgres" | "template0" | "template1")
        }
        PortableDbEngineId::Mongodb => matches!(lower.as_str(), "admin" | "local" | "config"),
        PortableDbEngineId::Sqlite => matches!(lower.as_str(), "myenv"),
        PortableDbEngineId::Qdrant => matches!(lower.as_str(), "_system" | "system"),
    }
}

/// Builds the canonical connection DSN/URI for any of the 6 v1.0 portable engines.
pub fn build_engine_dsn(
    data_dir: &Path,
    engine: PortableDbEngineId,
    database_name: Option<&str>,
) -> String {
    let db = database_name.filter(|s| !s.trim().is_empty());
    match engine {
        PortableDbEngineId::Mysql => format!(
            "mysql://root@127.0.0.1:{PORT_MYSQL}/{}",
            db.unwrap_or("app_local")
        ),
        PortableDbEngineId::Mariadb => format!(
            "mysql://root@127.0.0.1:{PORT_MARIADB}/{}",
            db.unwrap_or("app_local")
        ),
        PortableDbEngineId::Postgresql => format!(
            "postgresql://postgres@127.0.0.1:{PORT_POSTGRESQL}/{}",
            db.unwrap_or("app_local")
        ),
        PortableDbEngineId::Sqlite => {
            let file_name = format!("{}.sqlite", db.unwrap_or("app_local"));
            let path = data_dir
                .join("data")
                .join("sqlite")
                .join(file_name)
                .to_string_lossy()
                .replace('\\', "/");
            format!("sqlite:///{path}")
        }
        PortableDbEngineId::Mongodb => {
            let suffix = if is_mongo_rs0_enabled(data_dir) {
                "?replicaSet=rs0"
            } else {
                ""
            };
            format!(
                "mongodb://127.0.0.1:{PORT_MONGODB}/{}{suffix}",
                db.unwrap_or("app_local")
            )
        }
        PortableDbEngineId::Qdrant => {
            if let Some(col) = db {
                format!("http://127.0.0.1:{PORT_QDRANT_HTTP}/collections/{col}")
            } else {
                format!("http://127.0.0.1:{PORT_QDRANT_HTTP}/dashboard")
            }
        }
    }
}

/// Stateless orchestrator for all 6 v1.0 portable native databases (`12`, `42A`, `42B`).
#[derive(Debug, Default, Clone, Copy)]
pub struct DatabaseManager;

impl DatabaseManager {
    /// Lists live status, DataDir guard lock state, MongoDB `rs0` toggle, and DSNs for all 6 engines.
    pub fn list_engines(
        conn: &Connection,
        data_dir: &Path,
        service_manager: &ServiceManager,
        supervisor: Option<&mut ProcessSupervisor>,
    ) -> MyEnvResult<Vec<DbEngineStatus>> {
        let live_procs = supervisor
            .map(ProcessSupervisor::list_processes)
            .unwrap_or_default();

        let mut statuses = Vec::with_capacity(PortableDbEngineId::ALL.len());
        for engine in PortableDbEngineId::ALL {
            let engine_id = engine.as_str();
            let installed_versions = service_manager
                .list_installed(data_dir, Some(engine_id))
                .unwrap_or_default();
            let installed = engine == PortableDbEngineId::Sqlite || !installed_versions.is_empty();
            let version = installed_versions
                .first()
                .map(|v| v.version.clone())
                .unwrap_or_else(|| engine.default_version().to_string());

            let running = if engine == PortableDbEngineId::Sqlite {
                true
            } else {
                live_procs.iter().any(|p| {
                    p.running && (p.id == engine_id || p.id.starts_with(&format!("{engine_id}:")))
                })
            };

            let engine_data_dir = db_data_dir(data_dir, engine_id, &version)?;
            let (data_dir_locked, data_dir_guard_reason) =
                match check_data_dir_init_guard(engine_id, &engine_data_dir) {
                    Ok(()) => (
                        false,
                        format!(
                            "DataDir '{}' is ready for non-destructive initialization.",
                            engine_data_dir.display()
                        ),
                    ),
                    Err(err) => (true, err.message),
                };

            let named_pipe = match engine {
                PortableDbEngineId::Mysql | PortableDbEngineId::Mariadb => {
                    Some(db_named_pipe_path(engine_id, &version))
                }
                _ => None,
            };

            let mongo_rs0 = engine == PortableDbEngineId::Mongodb && is_mongo_rs0_enabled(data_dir);
            let dbs = Self::list_databases(conn, data_dir, engine).unwrap_or_default();
            let user_db_count = dbs.iter().filter(|d| !d.is_system_db).count();

            statuses.push(DbEngineStatus {
                engine,
                name: engine.display_name().to_string(),
                version,
                installed,
                running,
                port: engine.primary_port(),
                secondary_port: engine.secondary_port(),
                named_pipe,
                data_dir: engine_data_dir.to_string_lossy().into_owned(),
                data_dir_locked,
                data_dir_guard_reason,
                mongo_replica_set_rs0: mongo_rs0,
                database_count: user_db_count,
                dsn_example: build_engine_dsn(data_dir, engine, None),
            });
        }

        Ok(statuses)
    }

    /// Lists databases/collections for `engine` enriched with per-database snapshot counts.
    pub fn list_databases(
        conn: &Connection,
        data_dir: &Path,
        engine: PortableDbEngineId,
    ) -> MyEnvResult<Vec<DatabaseItem>> {
        let snap_counts = count_snapshots_by_db(conn, engine)?;
        let mut items: Vec<DatabaseItem> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();

        // Always surface canonical system databases as read-only protected entries
        let system_defaults: &[&str] = match engine {
            PortableDbEngineId::Mysql | PortableDbEngineId::Mariadb => {
                &["information_schema", "mysql", "performance_schema", "sys"]
            }
            PortableDbEngineId::Postgresql => &["postgres", "template0", "template1"],
            PortableDbEngineId::Mongodb => &["admin", "config", "local"],
            PortableDbEngineId::Sqlite | PortableDbEngineId::Qdrant => &[],
        };

        for &sys_name in system_defaults {
            seen.insert(sys_name.to_ascii_lowercase());
            items.push(DatabaseItem {
                engine,
                name: sys_name.to_string(),
                size_bytes: 0,
                tables_or_collections: 0,
                file_path: None,
                charset: default_charset(engine),
                snapshot_count: snap_counts.get(sys_name).copied().unwrap_or(0),
                is_system_db: true,
            });
        }

        if engine == PortableDbEngineId::Sqlite {
            let sqlite_dir = data_dir.join("data").join("sqlite");
            if sqlite_dir.is_dir() {
                for entry in fs::read_dir(&sqlite_dir)?.flatten() {
                    let path = entry.path();
                    let Ok(meta) = fs::symlink_metadata(&path) else {
                        continue;
                    };
                    if is_metadata_reparse_or_symlink(&meta) || !meta.is_file() {
                        continue;
                    }
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if !matches!(ext.as_str(), "sqlite" | "sqlite3" | "db") {
                        continue;
                    }
                    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    if seen.insert(stem.to_ascii_lowercase()) {
                        let tables = count_sqlite_tables(&path);
                        items.push(DatabaseItem {
                            engine,
                            name: stem.to_string(),
                            size_bytes: meta.len(),
                            tables_or_collections: tables,
                            file_path: Some(path.to_string_lossy().into_owned()),
                            charset: Some("UTF-8".to_string()),
                            snapshot_count: snap_counts.get(stem).copied().unwrap_or(0),
                            is_system_db: is_system_database(engine, stem),
                        });
                    }
                }
            }
        }

        // Include locally tracked user databases (works cleanly both offline and with live daemons)
        let catalog = load_local_catalog(data_dir, engine)?;
        for entry in catalog.databases {
            if !seen.insert(entry.name.to_ascii_lowercase()) {
                continue;
            }
            let (size_bytes, tables) = if let Some(ref fp) = entry.file_path {
                let p = Path::new(fp);
                let sz = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                let tbl = if engine == PortableDbEngineId::Sqlite {
                    count_sqlite_tables(p)
                } else {
                    0
                };
                (sz, tbl)
            } else {
                (0, 0)
            };
            items.push(DatabaseItem {
                engine,
                name: entry.name.clone(),
                size_bytes,
                tables_or_collections: tables,
                file_path: entry.file_path,
                charset: entry.charset.or_else(|| default_charset(engine)),
                snapshot_count: snap_counts.get(&entry.name).copied().unwrap_or(0),
                is_system_db: is_system_database(engine, &entry.name),
            });
        }

        // Also surface databases that have snapshots recorded in SQLite if not yet in catalog
        for (db_name, count) in &snap_counts {
            if seen.insert(db_name.to_ascii_lowercase()) {
                items.push(DatabaseItem {
                    engine,
                    name: db_name.clone(),
                    size_bytes: 0,
                    tables_or_collections: 0,
                    file_path: None,
                    charset: default_charset(engine),
                    snapshot_count: *count,
                    is_system_db: is_system_database(engine, db_name),
                });
            }
        }

        items.sort_by(|a, b| {
            a.is_system_db.cmp(&b.is_system_db).then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
        });
        Ok(items)
    }

    /// Creates a new database/collection for `engine`, validating the safe identifier regex,
    /// blocking protected system database names, and confining any SQLite path inside
    /// `<DataDir>\data\sqlite\` (or `projects_dir` when provided).
    pub fn create_database(
        conn: &Connection,
        data_dir: &Path,
        engine: PortableDbEngineId,
        database_name: &str,
        sqlite_path: Option<&Path>,
    ) -> MyEnvResult<DatabaseItem> {
        Self::create_database_in_scope(conn, data_dir, None, engine, database_name, sqlite_path)
    }

    /// Scoped variant of [`Self::create_database`] that also permits SQLite files located under
    /// `projects_dir` (while still explicitly blocking `<DataDir>\myenv.db`, `settings.json`,
    /// `data\mailpit\mailpit.db`, and non-SQLite extensions).
    pub fn create_database_in_scope(
        conn: &Connection,
        data_dir: &Path,
        projects_dir: Option<&Path>,
        engine: PortableDbEngineId,
        database_name: &str,
        sqlite_path: Option<&Path>,
    ) -> MyEnvResult<DatabaseItem> {
        validate_database_name(database_name)?;
        if is_system_database(engine, database_name) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Database name '{database_name}' is a protected system database for {}",
                    engine.display_name()
                ),
            ));
        }

        let engine_dir = data_dir.join("data").join(engine.as_str());
        validate_local_path_no_reparse(&engine_dir)?;
        guard_non_cloud_sync_dir(&engine_dir)?;
        fs::create_dir_all(&engine_dir)?;

        let mut file_path: Option<String> = None;
        let mut size_bytes = 0u64;
        let mut tables = 0usize;

        if engine == PortableDbEngineId::Sqlite {
            let candidate = match sqlite_path {
                Some(custom) => custom.to_path_buf(),
                None => engine_dir.join(format!("{database_name}.sqlite")),
            };
            let target = validate_confined_sqlite_path(data_dir, projects_dir, &candidate)?;
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let db_conn = Connection::open(&target).map_err(|e| {
                MyEnvError::internal(format!(
                    "Failed creating SQLite database '{}': {e}",
                    target.display()
                ))
            })?;
            db_conn
                .execute_batch(
                    "PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA user_version = 1;",
                )
                .map_err(|e| {
                    MyEnvError::internal(format!(
                        "Failed initializing SQLite WAL on '{}': {e}",
                        target.display()
                    ))
                })?;
            drop(db_conn);

            size_bytes = fs::metadata(&target).map(|m| m.len()).unwrap_or(0);
            tables = count_sqlite_tables(&target);
            file_path = Some(target.to_string_lossy().into_owned());
        } else {
            // If a local daemon is live on loopback, best-effort invoke its non-shell CLI client.
            let _ = try_create_live_daemon_db(data_dir, engine, database_name);
        }

        let mut catalog = load_local_catalog(data_dir, engine)?;
        if !catalog
            .databases
            .iter()
            .any(|d| d.name.eq_ignore_ascii_case(database_name))
        {
            catalog.databases.push(LocalDbCatalogEntry {
                name: database_name.to_string(),
                file_path: file_path.clone(),
                charset: default_charset(engine),
                created_at: utc_now_rfc3339(),
            });
            save_local_catalog(data_dir, engine, &catalog)?;
        }

        let snap_count = count_snapshots_by_db(conn, engine)?
            .get(database_name)
            .copied()
            .unwrap_or(0);

        Ok(DatabaseItem {
            engine,
            name: database_name.to_string(),
            size_bytes,
            tables_or_collections: tables,
            file_path,
            charset: default_charset(engine),
            snapshot_count: snap_count,
            is_system_db: false,
        })
    }

    /// Lists recorded snapshots from SQLite `db_snapshots`, optionally filtered by engine & DB name.
    pub fn list_snapshots(
        conn: &Connection,
        engine: Option<PortableDbEngineId>,
        database_name: Option<&str>,
    ) -> MyEnvResult<Vec<DbSnapshotRecord>> {
        let mut sql = String::from(
            "SELECT id, site_id, engine, database_name, label, file_path,
                    is_pre_restore_safety, size_bytes, created_at
             FROM db_snapshots
             WHERE 1 = 1",
        );
        let mut bind_vals: Vec<String> = Vec::new();
        if let Some(eng) = engine {
            bind_vals.push(eng.as_str().to_string());
            sql.push_str(&format!(" AND engine = ?{}", bind_vals.len()));
        }
        if let Some(db_name) = database_name.filter(|s| !s.trim().is_empty()) {
            bind_vals.push(db_name.trim().to_string());
            sql.push_str(&format!(" AND database_name = ?{}", bind_vals.len()));
        }
        sql.push_str(" ORDER BY created_at DESC");

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| MyEnvError::internal(format!("Failed preparing list_snapshots: {e}")))?;

        let param_refs: Vec<&dyn rusqlite::ToSql> = bind_vals
            .iter()
            .map(|v| v as &dyn rusqlite::ToSql)
            .collect();
        let rows = stmt
            .query_map(param_refs.as_slice(), map_snapshot_row)
            .map_err(|e| MyEnvError::internal(format!("Failed querying db_snapshots: {e}")))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(
                row.map_err(|e| MyEnvError::internal(format!("Failed decoding snapshot: {e}")))?,
            );
        }
        Ok(out)
    }

    /// Creates a real gzip-compressed snapshot archive under
    /// `<DataDir>\backups\<engine>\<database_name>\` using `flate2` and records it in `db_snapshots`.
    pub fn create_snapshot(
        conn: &Connection,
        data_dir: &Path,
        engine: PortableDbEngineId,
        database_name: &str,
        label: &str,
        site_id: Option<&str>,
    ) -> MyEnvResult<DbSnapshotRecord> {
        let (record, _used_offline_stub) = Self::create_snapshot_archive(
            data_dir,
            None,
            engine,
            database_name,
            label,
            site_id,
            false,
            false,
        )?;
        Self::insert_snapshot_record(conn, &record)?;
        Ok(record)
    }

    /// Creates a gzip-compressed snapshot archive on disk without requiring a SQLite DB lock,
    /// returning `(record, used_offline_stub)`. Callers must persist `record` via
    /// [`Self::insert_snapshot_record`].
    #[allow(clippy::too_many_arguments)]
    pub fn create_snapshot_archive(
        data_dir: &Path,
        projects_dir: Option<&Path>,
        engine: PortableDbEngineId,
        database_name: &str,
        label: &str,
        site_id: Option<&str>,
        is_pre_restore_safety: bool,
        require_live_dump: bool,
    ) -> MyEnvResult<(DbSnapshotRecord, bool)> {
        create_snapshot_archive_internal(
            data_dir,
            projects_dir,
            engine,
            database_name,
            label,
            site_id,
            is_pre_restore_safety,
            require_live_dump,
        )
    }

    /// Persists an already-written [`DbSnapshotRecord`] into SQLite `db_snapshots`.
    pub fn insert_snapshot_record(conn: &Connection, record: &DbSnapshotRecord) -> MyEnvResult<()> {
        conn.execute(
            "INSERT INTO db_snapshots (
                id, site_id, engine, database_name, label, file_path,
                is_pre_restore_safety, size_bytes, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                &record.id,
                record.site_id.as_deref(),
                record.engine.as_str(),
                &record.database_name,
                &record.label,
                &record.file_path,
                i64::from(record.is_pre_restore_safety),
                record.size_bytes as i64,
                &record.created_at,
            ],
        )
        .map_err(|e| {
            MyEnvError::new(
                ErrorCode::ErrDbSnapshotFailed,
                format!("Failed recording snapshot in SQLite db_snapshots: {e}"),
            )
        })?;
        Ok(())
    }

    /// Loads a [`DbSnapshotRecord`] by `snapshot_id` from SQLite `db_snapshots`.
    pub fn get_snapshot_record(
        conn: &Connection,
        snapshot_id: &str,
    ) -> MyEnvResult<DbSnapshotRecord> {
        get_snapshot_by_id(conn, snapshot_id)
    }

    /// Validates `target_snap` (name, non-system DB, backup-dir confinement) and decompresses its
    /// gzip stream under [`MAX_SNAPSHOT_DECOMPRESSED_BYTES`] without holding a SQLite lock.
    pub fn prepare_snapshot_restore_payload(
        data_dir: &Path,
        target_snap: &DbSnapshotRecord,
    ) -> MyEnvResult<(Vec<u8>, bool)> {
        validate_database_name(&target_snap.database_name)?;
        if is_system_database(target_snap.engine, &target_snap.database_name) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Cannot restore protected system database '{}' on {}",
                    target_snap.database_name,
                    target_snap.engine.display_name()
                ),
            ));
        }

        let snap_path = PathBuf::from(&target_snap.file_path);
        // Enforce strict confinement inside `<DataDir>\backups\` with zero reparse/traversal
        verify_snapshot_confined_in_backups(data_dir, &snap_path)?;

        // Bounded decompression & gzip integrity check BEFORE mutating anything
        let decompressed_bytes = read_gzip_bytes(&snap_path)?;

        let live_sql_daemon_running = matches!(
            target_snap.engine,
            PortableDbEngineId::Mysql
                | PortableDbEngineId::Mariadb
                | PortableDbEngineId::Postgresql
        ) && target_snap
            .engine
            .primary_port()
            .map(is_loopback_port_open)
            .unwrap_or(false);

        Ok((decompressed_bytes, live_sql_daemon_running))
    }

    /// Applies validated decompressed restore bytes to the target database without holding a
    /// SQLite `myenv.db` lock.
    pub fn apply_snapshot_restore_payload(
        data_dir: &Path,
        projects_dir: Option<&Path>,
        target_snap: &DbSnapshotRecord,
        decompressed_bytes: &[u8],
        auto_pre_restore_safety: bool,
        safety_used_offline_stub: bool,
    ) -> MyEnvResult<()> {
        match target_snap.engine {
            PortableDbEngineId::Sqlite => {
                let target_db_path =
                    resolve_sqlite_db_path(data_dir, projects_dir, &target_snap.database_name)?;
                let target_db_path =
                    validate_confined_sqlite_path(data_dir, projects_dir, &target_db_path)?;
                if let Some(parent) = target_db_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                // Remove stale WAL/SHM sidecars prior to atomic DB swap
                let wal_path = PathBuf::from(format!("{}-wal", target_db_path.display()));
                let shm_path = PathBuf::from(format!("{}-shm", target_db_path.display()));
                let _ = fs::remove_file(&wal_path);
                let _ = fs::remove_file(&shm_path);

                write_bytes_atomic(&target_db_path, decompressed_bytes)?;
            }
            PortableDbEngineId::Mysql
            | PortableDbEngineId::Mariadb
            | PortableDbEngineId::Postgresql => {
                if auto_pre_restore_safety
                    && safety_used_offline_stub
                    && target_snap
                        .engine
                        .primary_port()
                        .map(is_loopback_port_open)
                        .unwrap_or(false)
                {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrDbSnapshotFailed,
                        format!(
                            "Refusing to overwrite live {} database '{}' without a real live pre-restore safety dump",
                            target_snap.engine.display_name(),
                            target_snap.database_name
                        ),
                    ));
                }
                let _restored_live = try_restore_live_sql_daemon(
                    data_dir,
                    target_snap.engine,
                    &target_snap.database_name,
                    decompressed_bytes,
                )?;
            }
            PortableDbEngineId::Mongodb | PortableDbEngineId::Qdrant => {
                // Validate JSON payload structure cleanly
                let _: serde_json::Value =
                    serde_json::from_slice(decompressed_bytes).map_err(|e| {
                        MyEnvError::new(
                            ErrorCode::ErrDbSnapshotFailed,
                            format!("Corrupted JSON snapshot archive: {e}"),
                        )
                    })?;
            }
        }
        Ok(())
    }

    /// **42A Mandatory Safety Guard:** Restores `snapshot_id` after verifying target DB validity,
    /// archive path confinement inside `<DataDir>\backups\`, and bounded gzip integrity. Whenever
    /// `auto_pre_restore_safety == true`, ALWAYS creates an `auto-pre-restore-*.<ext>` safety
    /// snapshot (`is_pre_restore_safety = 1`) BEFORE mutating the target database!
    pub fn restore_snapshot_safe(
        conn: &Connection,
        data_dir: &Path,
        snapshot_id: &str,
        auto_pre_restore_safety: bool,
    ) -> MyEnvResult<RestoreSnapshotResult> {
        Self::restore_snapshot_safe_in_scope(
            conn,
            data_dir,
            None,
            snapshot_id,
            auto_pre_restore_safety,
        )
    }

    /// Scoped variant of [`Self::restore_snapshot_safe`] accepting optional `projects_dir`.
    pub fn restore_snapshot_safe_in_scope(
        conn: &Connection,
        data_dir: &Path,
        projects_dir: Option<&Path>,
        snapshot_id: &str,
        auto_pre_restore_safety: bool,
    ) -> MyEnvResult<RestoreSnapshotResult> {
        let target_snap = Self::get_snapshot_record(conn, snapshot_id)?;
        let (decompressed_bytes, live_sql_daemon_running) =
            Self::prepare_snapshot_restore_payload(data_dir, &target_snap)?;

        // MANDATORY 42A INVARIANT: Create auto-pre-restore safety snapshot first!
        let (safety_snapshot, safety_used_offline_stub) = if auto_pre_restore_safety {
            let (safety, used_offline_stub) = Self::create_snapshot_archive(
                data_dir,
                projects_dir,
                target_snap.engine,
                &target_snap.database_name,
                "Auto pre-restore safety snapshot",
                target_snap.site_id.as_deref(),
                true,
                live_sql_daemon_running,
            )?;
            Self::insert_snapshot_record(conn, &safety)?;
            (Some(safety), used_offline_stub)
        } else {
            (None, false)
        };

        Self::apply_snapshot_restore_payload(
            data_dir,
            projects_dir,
            &target_snap,
            &decompressed_bytes,
            auto_pre_restore_safety,
            safety_used_offline_stub,
        )?;

        let safety_note = safety_snapshot
            .as_ref()
            .map(|s| format!(" (pre-restore safety backup saved: {})", s.file_path))
            .unwrap_or_default();

        Ok(RestoreSnapshotResult {
            restored_snapshot_id: target_snap.id,
            engine: target_snap.engine,
            database_name: target_snap.database_name.clone(),
            safety_snapshot,
            message: format!(
                "Restored '{}' on {}{}",
                target_snap.database_name,
                target_snap.engine.display_name(),
                safety_note
            ),
        })
    }

    /// Drops the target database on disk/daemon and updates the local catalog without holding a
    /// SQLite `myenv.db` lock, enforcing exact typed confirmation, non-system DB guard, and
    /// SQLite path confinement. Returns the preserved backups directory path.
    pub fn drop_database_without_db_lock(
        data_dir: &Path,
        projects_dir: Option<&Path>,
        engine: PortableDbEngineId,
        database_name: &str,
        typed_confirm: &str,
    ) -> MyEnvResult<PathBuf> {
        validate_database_name(database_name)?;

        if is_system_database(engine, database_name) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Cannot drop protected system database '{}' on {}",
                    database_name,
                    engine.display_name()
                ),
            ));
        }

        // MANDATORY 42B INVARIANT: Exact case-sensitive typed confirmation match!
        if typed_confirm != database_name {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Typed confirmation mismatch: expected exact database name '{database_name}', received '{typed_confirm}'"
                ),
            )
            .with_hint("Type the exact database name (case-sensitive) to confirm deletion."));
        }

        if engine == PortableDbEngineId::Sqlite {
            let db_path = resolve_sqlite_db_path(data_dir, projects_dir, database_name)?;
            let db_path = validate_confined_sqlite_path(data_dir, projects_dir, &db_path)?;
            if db_path.is_file() {
                fs::remove_file(&db_path)?;
            }
            let _ = fs::remove_file(format!("{}-wal", db_path.display()));
            let _ = fs::remove_file(format!("{}-shm", db_path.display()));
        } else {
            let _dropped_live = try_drop_live_daemon_db(data_dir, engine, database_name)?;
        }

        // Remove from local tracked catalog ONLY — NEVER touch `<DataDir>\backups\` or `db_snapshots`!
        let mut catalog = load_local_catalog(data_dir, engine)?;
        catalog
            .databases
            .retain(|d| !d.name.eq_ignore_ascii_case(database_name));
        save_local_catalog(data_dir, engine, &catalog)?;

        Ok(data_dir
            .join("backups")
            .join(engine.as_str())
            .join(database_name))
    }

    /// Counts preserved `db_snapshots` rows for `(engine, database_name)`.
    pub fn count_preserved_snapshots(
        conn: &Connection,
        engine: PortableDbEngineId,
        database_name: &str,
    ) -> usize {
        conn.query_row(
            "SELECT COUNT(*) FROM db_snapshots WHERE engine = ?1 AND database_name = ?2",
            params![engine.as_str(), database_name],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        .max(0) as usize
    }

    /// **42B Mandatory Typed-Confirm Guard:** Refuses dropping `database_name` unless
    /// `typed_confirm == database_name` (exact case-sensitive match), blocks system databases,
    /// and preserves ALL backup archives in `<DataDir>\backups\` and ALL `db_snapshots` rows 100% intact.
    pub fn drop_database_typed_confirm(
        conn: &Connection,
        data_dir: &Path,
        engine: PortableDbEngineId,
        database_name: &str,
        typed_confirm: &str,
    ) -> MyEnvResult<DropDatabaseResult> {
        let backups_dir = Self::drop_database_without_db_lock(
            data_dir,
            None,
            engine,
            database_name,
            typed_confirm,
        )?;
        let preserved_snapshots_count =
            Self::count_preserved_snapshots(conn, engine, database_name);

        Ok(DropDatabaseResult {
            engine,
            database_name: database_name.to_string(),
            dropped: true,
            preserved_snapshots_count,
            backups_dir: backups_dir.to_string_lossy().into_owned(),
        })
    }

    /// Toggles MongoDB 1-node `rs0` replica set mode (`--replSet rs0`), persists state atomically
    /// under `<DataDir>\data\mongodb\rs0-enabled.json`, regenerates installed `mongod.conf` if
    /// present, and returns the updated [`DbEngineStatus`].
    pub fn toggle_mongo_rs0(
        conn: &Connection,
        data_dir: &Path,
        enabled: bool,
        service_manager: &ServiceManager,
        supervisor: Option<&mut ProcessSupervisor>,
    ) -> MyEnvResult<DbEngineStatus> {
        write_mongo_rs0_enabled(data_dir, enabled)?;

        // Keep any installed MongoDB version's `mongod.conf` synchronized cleanly
        if let Ok(installed) = service_manager.list_installed(data_dir, Some("mongodb")) {
            for ver in installed {
                if let Ok(cfg_path) = config_path_for_service(data_dir, "mongodb", &ver.version) {
                    if let Ok(content) = generate_default_config_content(
                        "mongodb",
                        &ver.version,
                        data_dir,
                        &BTreeMap::new(),
                    ) {
                        let _ = save_config_with_backup(&cfg_path, &content, ConfigFormat::Conf);
                    }
                }
            }
        }

        Self::list_engines(conn, data_dir, service_manager, supervisor)?
            .into_iter()
            .find(|s| s.engine == PortableDbEngineId::Mongodb)
            .ok_or_else(|| MyEnvError::internal("MongoDB engine status missing after rs0 toggle"))
    }

    /// Hybrid Smart Admin Launcher (`dbgate` with automatic `adminer` fallback when Node is absent,
    /// `phpmyadmin`, `qdrant_dashboard`, external clients `tableplus`/`dbeaver`/`datagrip`, and
    /// `copy_dsn`) — zero shell string invocation.
    pub fn open_admin_ui(
        data_dir: &Path,
        engine: PortableDbEngineId,
        tool: AdminUiKind,
        database_name: Option<&str>,
    ) -> MyEnvResult<AdminUiLaunchResult> {
        let db_opt = match database_name.map(str::trim).filter(|s| !s.is_empty()) {
            Some(name) => {
                validate_database_name(name)?;
                Some(name.to_string())
            }
            None => None,
        };
        let dsn = build_engine_dsn(data_dir, engine, db_opt.as_deref());

        match tool {
            AdminUiKind::CopyDsn => Ok(AdminUiLaunchResult {
                tool,
                engine,
                database_name: db_opt,
                launched: false,
                fallback_used: None,
                target_url_or_dsn: dsn,
                message: format!("Connection DSN ready for {}", engine.display_name()),
            }),
            AdminUiKind::QdrantDashboard => {
                let url = format!("http://127.0.0.1:{PORT_QDRANT_HTTP}/dashboard");
                Ok(AdminUiLaunchResult {
                    tool,
                    engine,
                    database_name: db_opt,
                    launched: true,
                    fallback_used: None,
                    target_url_or_dsn: url,
                    message: "Qdrant native Web UI dashboard URL ready".to_string(),
                })
            }
            AdminUiKind::Dbgate => {
                let node_available = has_managed_node(data_dir);
                let is_sql = matches!(
                    engine,
                    PortableDbEngineId::Mysql
                        | PortableDbEngineId::Mariadb
                        | PortableDbEngineId::Postgresql
                        | PortableDbEngineId::Sqlite
                );
                if !node_available && is_sql {
                    let adminer_url = build_adminer_url(engine, db_opt.as_deref());
                    return Ok(AdminUiLaunchResult {
                        tool: AdminUiKind::Dbgate,
                        engine,
                        database_name: db_opt,
                        launched: true,
                        fallback_used: Some(AdminUiKind::Adminer),
                        target_url_or_dsn: adminer_url,
                        message: "Managed Node.js unavailable; routed automatically to lightweight Adminer fallback".to_string(),
                    });
                }

                let dbgate_url = format!(
                    "http://127.0.0.1:3000/?engine={}{}",
                    engine.as_str(),
                    db_opt
                        .as_deref()
                        .map(|d| format!("&database={d}"))
                        .unwrap_or_default()
                );
                Ok(AdminUiLaunchResult {
                    tool: AdminUiKind::Dbgate,
                    engine,
                    database_name: db_opt,
                    launched: true,
                    fallback_used: None,
                    target_url_or_dsn: dbgate_url,
                    message: format!(
                        "DbGate universal client ready for {}",
                        engine.display_name()
                    ),
                })
            }
            AdminUiKind::Adminer => {
                let url = build_adminer_url(engine, db_opt.as_deref());
                Ok(AdminUiLaunchResult {
                    tool,
                    engine,
                    database_name: db_opt,
                    launched: true,
                    fallback_used: None,
                    target_url_or_dsn: url,
                    message: "Adminer lightweight web client URL ready".to_string(),
                })
            }
            AdminUiKind::Phpmyadmin => {
                let server_idx = if engine == PortableDbEngineId::Mariadb {
                    2
                } else {
                    1
                };
                let url = format!(
                    "http://127.0.0.1/phpmyadmin/index.php?server={server_idx}{}",
                    db_opt
                        .as_deref()
                        .map(|d| format!("&db={d}"))
                        .unwrap_or_default()
                );
                Ok(AdminUiLaunchResult {
                    tool,
                    engine,
                    database_name: db_opt,
                    launched: true,
                    fallback_used: None,
                    target_url_or_dsn: url,
                    message: format!("phpMyAdmin ready for {}", engine.display_name()),
                })
            }
            AdminUiKind::Tableplus | AdminUiKind::Dbeaver | AdminUiKind::Datagrip => {
                let detected = detect_external_db_client(tool);
                let client_name = match tool {
                    AdminUiKind::Tableplus => "TablePlus",
                    AdminUiKind::Dbeaver => "DBeaver",
                    AdminUiKind::Datagrip => "DataGrip",
                    _ => "External Client",
                };
                let message = match &detected {
                    Some(bin) => format!(
                        "{client_name} detected at '{}' — connection URI ready",
                        bin.display()
                    ),
                    None => format!(
                        "{client_name} not detected in standard Windows locations — copy DSN to connect manually"
                    ),
                };
                Ok(AdminUiLaunchResult {
                    tool,
                    engine,
                    database_name: db_opt,
                    launched: detected.is_some(),
                    fallback_used: None,
                    target_url_or_dsn: dsn,
                    message,
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Internal helpers (Snapshots, Gzip, Path Confinement, Local Catalog)
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn create_snapshot_archive_internal(
    data_dir: &Path,
    projects_dir: Option<&Path>,
    engine: PortableDbEngineId,
    database_name: &str,
    label: &str,
    site_id: Option<&str>,
    is_pre_restore_safety: bool,
    require_live_dump: bool,
) -> MyEnvResult<(DbSnapshotRecord, bool)> {
    validate_database_name(database_name)?;
    let backups_root = data_dir.join("backups");
    let db_backup_dir = backups_root.join(engine.as_str()).join(database_name);
    validate_local_path_no_reparse(&db_backup_dir)?;
    guard_non_cloud_sync_dir(&db_backup_dir)?;
    fs::create_dir_all(&db_backup_dir)?;

    let snap_id = format!("snap-{}", &new_uuid_v4().to_string()[..12]);
    let short_id = &snap_id[5..11];
    let ts = utc_now().format("%Y%m%d-%H%M%S").to_string();
    let ext = engine.snapshot_extension();

    let clean_label = if label.trim().is_empty() {
        if is_pre_restore_safety {
            "Auto pre-restore safety snapshot".to_string()
        } else {
            "Manual snapshot".to_string()
        }
    } else {
        label.trim().to_string()
    };

    let filename = if is_pre_restore_safety {
        format!("auto-pre-restore-{ts}-{short_id}.{ext}")
    } else {
        let slug = slugify_label(&clean_label);
        format!("{ts}-{slug}-{short_id}.{ext}")
    };
    let archive_path = db_backup_dir.join(filename);
    validate_local_path_no_reparse(&archive_path)?;

    let (payload, used_offline_stub) = collect_snapshot_payload(
        data_dir,
        projects_dir,
        engine,
        database_name,
        &clean_label,
        require_live_dump,
    )?;
    write_gzip_atomic(&archive_path, &payload)?;

    let size_bytes = fs::metadata(&archive_path).map(|m| m.len()).unwrap_or(0);
    let created_at = utc_now_rfc3339();
    let archive_path_str = archive_path.to_string_lossy().into_owned();

    Ok((
        DbSnapshotRecord {
            id: snap_id,
            site_id: site_id.map(str::to_string),
            engine,
            database_name: database_name.to_string(),
            label: clean_label,
            file_path: archive_path_str,
            is_pre_restore_safety,
            size_bytes,
            created_at,
        },
        used_offline_stub,
    ))
}

fn collect_snapshot_payload(
    data_dir: &Path,
    projects_dir: Option<&Path>,
    engine: PortableDbEngineId,
    database_name: &str,
    label: &str,
    require_live_dump: bool,
) -> MyEnvResult<(Vec<u8>, bool)> {
    match engine {
        PortableDbEngineId::Sqlite => {
            let db_path = resolve_sqlite_db_path(data_dir, projects_dir, database_name)?;
            let db_path = validate_confined_sqlite_path(data_dir, projects_dir, &db_path)?;
            if db_path.is_file() {
                // Best-effort WAL checkpoint so single-file copy captures latest committed frames
                if let Ok(db_conn) = Connection::open(&db_path) {
                    let _ = db_conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
                }
                let bytes = fs::read(&db_path).map_err(|e| {
                    MyEnvError::new(
                        ErrorCode::ErrDbSnapshotFailed,
                        format!(
                            "Failed reading SQLite database '{}': {e}",
                            db_path.display()
                        ),
                    )
                })?;
                return Ok((bytes, false));
            }
            // Empty/uninitialized SQLite database: create valid empty SQLite payload via temp file
            let tmp_db = data_dir
                .join("backups")
                .join(format!(".sqlite-seed-{}.sqlite", new_uuid_v4()));
            if let Some(p) = tmp_db.parent() {
                fs::create_dir_all(p)?;
            }
            let conn = Connection::open(&tmp_db).map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!("Failed initializing empty SQLite snapshot payload: {e}"),
                )
            })?;
            let _ = conn.execute_batch("PRAGMA user_version = 1;");
            drop(conn);
            let bytes = fs::read(&tmp_db)?;
            let _ = fs::remove_file(&tmp_db);
            Ok((bytes, false))
        }
        PortableDbEngineId::Mysql
        | PortableDbEngineId::Mariadb
        | PortableDbEngineId::Postgresql => {
            if let Some(live_dump) = try_dump_live_sql_daemon(data_dir, engine, database_name)? {
                return Ok((live_dump, false));
            }
            if require_live_dump {
                return Err(MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!(
                        "Live {} daemon required a real SQL dump for '{}' before restore, refusing offline stub fallback",
                        engine.display_name(),
                        database_name
                    ),
                ));
            }
            let header = format!(
                "-- MyEnv Portable Database Snapshot\n\
-- Engine: {}\n\
-- Database: {database_name}\n\
-- Label: {label}\n\
-- CreatedAt: {}\n\
-- Mode: offline_metadata_snapshot\n\
CREATE DATABASE IF NOT EXISTS `{database_name}`;\n",
                engine.as_str(),
                utc_now_rfc3339()
            );
            Ok((header.into_bytes(), true))
        }
        PortableDbEngineId::Mongodb | PortableDbEngineId::Qdrant => {
            let doc = serde_json::json!({
                "format": "myenv-portable-snapshot-v1",
                "engine": engine.as_str(),
                "database": database_name,
                "label": label,
                "mongoReplicaSetRs0": engine == PortableDbEngineId::Mongodb && is_mongo_rs0_enabled(data_dir),
                "createdAt": utc_now_rfc3339(),
                "documents": []
            });
            let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!("Failed serializing JSON snapshot payload: {e}"),
                )
            })?;
            Ok((bytes, false))
        }
    }
}

fn verify_snapshot_confined_in_backups(data_dir: &Path, snap_path: &Path) -> MyEnvResult<()> {
    validate_local_path_no_reparse(snap_path)?;
    let backups_dir = data_dir.join("backups");
    validate_local_path_no_reparse(&backups_dir)?;

    if !snap_path.is_file() {
        return Err(MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Snapshot archive file does not exist at '{}'",
                snap_path.display()
            ),
        ));
    }

    let canon_backups = fs::canonicalize(&backups_dir).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Failed resolving backups root '{}': {e}",
                backups_dir.display()
            ),
        )
    })?;
    let canon_snap = fs::canonicalize(snap_path).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Failed resolving snapshot path '{}': {e}",
                snap_path.display()
            ),
        )
    })?;

    if !canon_snap.starts_with(&canon_backups) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Snapshot path '{}' escapes confined backups directory '{}'",
                snap_path.display(),
                backups_dir.display()
            ),
        ));
    }

    Ok(())
}

fn write_gzip_atomic(path: &Path, raw_bytes: &[u8]) -> MyEnvResult<()> {
    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            "Snapshot archive path has no parent directory",
        )
    })?;
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("snapshot.gz");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let file = File::create(&tmp_path)?;
        let mut encoder = GzEncoder::new(file, Compression::default());
        encoder.write_all(raw_bytes)?;
        let finished_file = encoder.finish()?;
        finished_file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Failed writing compressed snapshot '{}': {err}",
                tmp_path.display()
            ),
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Failed finalizing compressed snapshot '{}': {err}",
                path.display()
            ),
        ));
    }

    Ok(())
}

fn read_gzip_bytes(path: &Path) -> MyEnvResult<Vec<u8>> {
    read_gzip_bytes_with_limit(path, MAX_SNAPSHOT_DECOMPRESSED_BYTES)
}

fn read_gzip_bytes_with_limit(path: &Path, max_bytes: u64) -> MyEnvResult<Vec<u8>> {
    let file = File::open(path).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!("Failed opening snapshot archive '{}': {e}", path.display()),
        )
    })?;
    let decoder = GzDecoder::new(file);
    let mut limited = decoder.take(max_bytes.saturating_add(1));
    let mut out = Vec::new();
    limited.read_to_end(&mut out).map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Failed decompressing gzip snapshot '{}': {e}",
                path.display()
            ),
        )
    })?;
    if (out.len() as u64) > max_bytes {
        return Err(MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Snapshot archive '{}' exceeds maximum allowed decompressed size ({max_bytes} bytes)",
                path.display()
            ),
        ));
    }
    Ok(out)
}

fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> MyEnvResult<()> {
    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(ErrorCode::ErrDbSnapshotFailed, "Target path has no parent")
    })?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("db.sqlite");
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
            format!("Failed writing temp restore file {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed replacing restored database {}", path.display()),
            err,
        ));
    }
    Ok(())
}

fn normalize_disk_path_ci(path: &Path) -> MyEnvResult<PathBuf> {
    let mut drive_letter: Option<char> = None;
    let mut has_root_dir = false;
    let mut segments: Vec<String> = Vec::new();

    for comp in path.components() {
        match comp {
            Component::ParentDir | Component::CurDir => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!(
                        "Relative segment forbidden in SQLite path '{}'",
                        path.display()
                    ),
                ));
            }
            Component::Prefix(prefix_comp) => match prefix_comp.kind() {
                Prefix::Disk(d) => drive_letter = Some((d as char).to_ascii_lowercase()),
                _ => {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Non-disk prefix forbidden in SQLite path '{}'",
                            path.display()
                        ),
                    ));
                }
            },
            Component::RootDir => has_root_dir = true,
            Component::Normal(seg) => segments.push(seg.to_string_lossy().to_ascii_lowercase()),
        }
    }

    #[cfg(windows)]
    let mut norm = {
        let Some(drive) = drive_letter else {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "SQLite path must be an absolute drive path: '{}'",
                    path.display()
                ),
            ));
        };
        if !has_root_dir {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "SQLite path must be an absolute drive path: '{}'",
                    path.display()
                ),
            ));
        }
        PathBuf::from(format!("{drive}:\\"))
    };

    #[cfg(not(windows))]
    let mut norm = {
        let _ = drive_letter;
        if !has_root_dir {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!("SQLite path must be an absolute path: '{}'", path.display()),
            ));
        }
        PathBuf::from("/")
    };

    for seg in segments {
        norm.push(seg);
    }
    Ok(norm)
}

/// Strictly confines a SQLite database file path to `<DataDir>\data\sqlite\` (or `projects_dir`
/// when supplied), explicitly blocking `<DataDir>\myenv.db`, `<DataDir>\settings.json`,
/// `<DataDir>\data\mailpit\mailpit.db`, any other internal `<DataDir>` file outside
/// `data\sqlite\`, symlinks/reparse points, cloud-sync folders, and extensions outside
/// `.sqlite` | `.sqlite3` | `.db` (case-insensitive).
pub fn validate_confined_sqlite_path(
    data_dir: &Path,
    projects_dir: Option<&Path>,
    candidate: &Path,
) -> MyEnvResult<PathBuf> {
    validate_local_path_no_reparse(candidate)?;
    guard_non_cloud_sync_dir(candidate)?;

    let ext = candidate
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "sqlite" | "sqlite3" | "db") {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "SQLite path '{}' must use a .sqlite, .sqlite3, or .db file extension",
                candidate.display()
            ),
        ));
    }

    let norm_candidate = normalize_disk_path_ci(candidate)?;
    let norm_data_dir = normalize_disk_path_ci(data_dir)?;
    let sqlite_root = data_dir.join("data").join("sqlite");
    let norm_sqlite_root = normalize_disk_path_ci(&sqlite_root)?;

    // Explicitly block MyEnv internal state & companion DBs even if a caller misconfigures projects_dir
    let explicitly_blocked = [
        normalize_disk_path_ci(&data_dir.join("myenv.db"))?,
        normalize_disk_path_ci(&data_dir.join("settings.json"))?,
        normalize_disk_path_ci(&data_dir.join("data").join("mailpit").join("mailpit.db"))?,
    ];
    if explicitly_blocked.iter().any(|b| b == &norm_candidate) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "SQLite path '{}' targets a protected MyEnv internal file",
                candidate.display()
            ),
        ));
    }

    let inside_sqlite_root =
        norm_candidate.starts_with(&norm_sqlite_root) && norm_candidate != norm_sqlite_root;

    // Anything inside <DataDir> MUST reside strictly inside <DataDir>\data\sqlite\
    if norm_candidate.starts_with(&norm_data_dir) && !inside_sqlite_root {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "SQLite path '{}' inside DataDir must reside under '{}'",
                candidate.display(),
                sqlite_root.display()
            ),
        ));
    }

    let mut matched_root: Option<&Path> = if inside_sqlite_root {
        Some(sqlite_root.as_path())
    } else {
        None
    };

    if matched_root.is_none() {
        if let Some(proj) = projects_dir {
            validate_local_path_no_reparse(proj)?;
            let norm_proj = normalize_disk_path_ci(proj)?;
            if norm_candidate.starts_with(&norm_proj) && norm_candidate != norm_proj {
                matched_root = Some(proj);
            }
        }
    }

    let Some(allowed_root) = matched_root else {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "SQLite path '{}' is outside confined SQLite root '{}'",
                candidate.display(),
                sqlite_root.display()
            ),
        ));
    };

    // Defense-in-depth canonical prefix check when both allowed_root and an ancestor exist on disk
    if let Ok(canon_root) = fs::canonicalize(allowed_root) {
        let mut cursor = Some(candidate);
        while let Some(p) = cursor {
            if p.exists() {
                let canon_p = fs::canonicalize(p).map_err(|e| {
                    MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!("Failed resolving SQLite path '{}': {e}", p.display()),
                    )
                })?;
                if !canon_p.starts_with(&canon_root) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Canonical SQLite path '{}' escapes confined root '{}'",
                            candidate.display(),
                            allowed_root.display()
                        ),
                    ));
                }
                break;
            }
            cursor = p.parent();
        }
    }

    Ok(candidate.to_path_buf())
}

fn resolve_sqlite_db_path(
    data_dir: &Path,
    projects_dir: Option<&Path>,
    database_name: &str,
) -> MyEnvResult<PathBuf> {
    validate_database_name(database_name)?;
    let catalog = load_local_catalog(data_dir, PortableDbEngineId::Sqlite)?;
    let candidate = if let Some(entry) = catalog
        .databases
        .iter()
        .find(|d| d.name.eq_ignore_ascii_case(database_name))
    {
        if let Some(ref fp) = entry.file_path {
            PathBuf::from(fp)
        } else {
            data_dir
                .join("data")
                .join("sqlite")
                .join(format!("{database_name}.sqlite"))
        }
    } else {
        data_dir
            .join("data")
            .join("sqlite")
            .join(format!("{database_name}.sqlite"))
    };
    validate_confined_sqlite_path(data_dir, projects_dir, &candidate)
}

fn count_sqlite_tables(path: &Path) -> usize {
    let Ok(conn) = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
    else {
        return 0;
    };
    conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        [],
        |r| r.get::<_, i64>(0),
    )
    .map(|c| c.max(0) as usize)
    .unwrap_or(0)
}

fn local_catalog_path(data_dir: &Path, engine: PortableDbEngineId) -> PathBuf {
    data_dir
        .join("data")
        .join(engine.as_str())
        .join("databases.json")
}

fn load_local_catalog(
    data_dir: &Path,
    engine: PortableDbEngineId,
) -> MyEnvResult<LocalDbCatalogFile> {
    let path = local_catalog_path(data_dir, engine);
    if !path.is_file() {
        return Ok(LocalDbCatalogFile::default());
    }
    validate_local_path_no_reparse(&path)?;
    let raw = fs::read_to_string(&path)?;
    let parsed: LocalDbCatalogFile = serde_json::from_str(&raw)?;
    Ok(parsed)
}

fn save_local_catalog(
    data_dir: &Path,
    engine: PortableDbEngineId,
    catalog: &LocalDbCatalogFile,
) -> MyEnvResult<()> {
    let path = local_catalog_path(data_dir, engine);
    validate_local_path_no_reparse(&path)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let serialized = serde_json::to_string_pretty(catalog)? + "\n";
    write_bytes_atomic(&path, serialized.as_bytes())
}

fn is_loopback_port_open(port: u16) -> bool {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(80)).is_ok()
}

fn find_installed_engine_bin(
    data_dir: &Path,
    engine: PortableDbEngineId,
    rel_bin: &str,
) -> Option<PathBuf> {
    let svc_root = data_dir.join("services").join(engine.as_str());
    let entries = fs::read_dir(svc_root).ok()?;
    let mut versions: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    versions.reverse();
    for ver_dir in versions {
        let candidate = ver_dir.join(rel_bin);
        if candidate.is_file() && validate_local_path_no_reparse(&candidate).is_ok() {
            return Some(candidate);
        }
    }
    None
}

fn try_create_live_daemon_db(
    data_dir: &Path,
    engine: PortableDbEngineId,
    db_name: &str,
) -> Option<()> {
    let port = engine.primary_port()?;
    if !is_loopback_port_open(port) {
        return None;
    }
    match engine {
        PortableDbEngineId::Mysql | PortableDbEngineId::Mariadb => {
            let bin = find_installed_engine_bin(data_dir, engine, "bin/mysql.exe")
                .or_else(|| find_installed_engine_bin(data_dir, engine, "bin/mariadb.exe"))?;
            let sql = format!("CREATE DATABASE IF NOT EXISTS `{db_name}` CHARACTER SET utf8mb4;");
            let cmd = NonShellCommand::new(bin.to_string_lossy().as_ref())
                .ok()?
                .args([
                    "--protocol=TCP",
                    "-h",
                    "127.0.0.1",
                    "-P",
                    &port.to_string(),
                    "-u",
                    "root",
                    "-e",
                    &sql,
                ])
                .ok()?;
            let _ = cmd.build_std_command().ok()?.output();
            Some(())
        }
        PortableDbEngineId::Postgresql => {
            let bin = find_installed_engine_bin(data_dir, engine, "bin/psql.exe")?;
            let sql = format!("CREATE DATABASE \"{db_name}\";");
            let cmd = NonShellCommand::new(bin.to_string_lossy().as_ref())
                .ok()?
                .args([
                    "-h",
                    "127.0.0.1",
                    "-p",
                    &port.to_string(),
                    "-U",
                    "postgres",
                    "-c",
                    &sql,
                ])
                .ok()?;
            let _ = cmd.build_std_command().ok()?.output();
            Some(())
        }
        _ => None,
    }
}

fn try_drop_live_daemon_db(
    data_dir: &Path,
    engine: PortableDbEngineId,
    db_name: &str,
) -> MyEnvResult<bool> {
    let Some(port) = engine.primary_port() else {
        return Ok(false);
    };
    try_drop_live_daemon_db_on_port(data_dir, engine, port, db_name)
}

fn try_drop_live_daemon_db_on_port(
    data_dir: &Path,
    engine: PortableDbEngineId,
    port: u16,
    db_name: &str,
) -> MyEnvResult<bool> {
    if !is_loopback_port_open(port) {
        return Ok(false);
    }
    match engine {
        PortableDbEngineId::Mysql | PortableDbEngineId::Mariadb => {
            let bin = find_installed_engine_bin(data_dir, engine, "bin/mysql.exe")
                .or_else(|| find_installed_engine_bin(data_dir, engine, "bin/mariadb.exe"))
                .ok_or_else(|| {
                    MyEnvError::internal(format!(
                        "Live {} daemon is listening on 127.0.0.1:{port}, but mysql/mariadb CLI binary was not found to drop '{db_name}'",
                        engine.display_name()
                    ))
                })?;
            let sql = format!("DROP DATABASE IF EXISTS `{db_name}`;");
            let cmd = NonShellCommand::new(bin.to_string_lossy().as_ref())?.args([
                "--protocol=TCP",
                "-h",
                "127.0.0.1",
                "-P",
                &port.to_string(),
                "-u",
                "root",
                "-e",
                &sql,
            ])?;
            let output = cmd.build_std_command()?.output().map_err(|e| {
                MyEnvError::internal(format!(
                    "Failed executing {} drop client for '{db_name}': {e}",
                    engine.display_name()
                ))
            })?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(MyEnvError::internal(format!(
                    "Live {} DROP DATABASE '{db_name}' failed ({}): {}",
                    engine.display_name(),
                    output.status,
                    if stderr.is_empty() {
                        "no stderr output"
                    } else {
                        &stderr
                    }
                )));
            }
            Ok(true)
        }
        PortableDbEngineId::Postgresql => {
            let bin = find_installed_engine_bin(data_dir, engine, "bin/psql.exe").ok_or_else(
                || {
                    MyEnvError::internal(format!(
                        "Live PostgreSQL daemon is listening on 127.0.0.1:{port}, but psql.exe was not found to drop '{db_name}'"
                    ))
                },
            )?;
            let sql = format!("DROP DATABASE IF EXISTS \"{db_name}\";");
            let cmd = NonShellCommand::new(bin.to_string_lossy().as_ref())?.args([
                "-h",
                "127.0.0.1",
                "-p",
                &port.to_string(),
                "-U",
                "postgres",
                "-c",
                &sql,
            ])?;
            let output = cmd.build_std_command()?.output().map_err(|e| {
                MyEnvError::internal(format!(
                    "Failed executing psql drop client for '{db_name}': {e}"
                ))
            })?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(MyEnvError::internal(format!(
                    "Live PostgreSQL DROP DATABASE '{db_name}' failed ({}): {}",
                    output.status,
                    if stderr.is_empty() {
                        "no stderr output"
                    } else {
                        &stderr
                    }
                )));
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn try_dump_live_sql_daemon(
    data_dir: &Path,
    engine: PortableDbEngineId,
    db_name: &str,
) -> MyEnvResult<Option<Vec<u8>>> {
    let Some(port) = engine.primary_port() else {
        return Ok(None);
    };
    try_dump_live_sql_daemon_on_port(data_dir, engine, port, db_name)
}

fn try_dump_live_sql_daemon_on_port(
    data_dir: &Path,
    engine: PortableDbEngineId,
    port: u16,
    db_name: &str,
) -> MyEnvResult<Option<Vec<u8>>> {
    if !is_loopback_port_open(port) {
        return Ok(None);
    }
    match engine {
        PortableDbEngineId::Mysql | PortableDbEngineId::Mariadb => {
            let bin = find_installed_engine_bin(data_dir, engine, "bin/mysqldump.exe")
                .or_else(|| find_installed_engine_bin(data_dir, engine, "bin/mariadb-dump.exe"))
                .ok_or_else(|| {
                    MyEnvError::new(
                        ErrorCode::ErrDbSnapshotFailed,
                        format!(
                            "Live {} daemon is listening on 127.0.0.1:{port}, but mysqldump/mariadb-dump binary was not found (refusing offline stub fallback)",
                            engine.display_name()
                        ),
                    )
                })?;
            let cmd = NonShellCommand::new(bin.to_string_lossy().as_ref())?.args([
                "--protocol=TCP",
                "-h",
                "127.0.0.1",
                "-P",
                &port.to_string(),
                "-u",
                "root",
                "--single-transaction",
                db_name,
            ])?;
            let out = cmd.build_std_command()?.output().map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!(
                        "Failed executing {} dump binary for '{db_name}': {e}",
                        engine.display_name()
                    ),
                )
            })?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!(
                        "Live {} dump for '{db_name}' failed ({}): {}",
                        engine.display_name(),
                        out.status,
                        if stderr.is_empty() {
                            "no stderr output"
                        } else {
                            &stderr
                        }
                    ),
                ));
            }
            if out.stdout.is_empty() {
                return Err(MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!(
                        "Live {} dump for '{db_name}' produced empty output",
                        engine.display_name()
                    ),
                ));
            }
            Ok(Some(out.stdout))
        }
        PortableDbEngineId::Postgresql => {
            let bin = find_installed_engine_bin(data_dir, engine, "bin/pg_dump.exe").ok_or_else(
                || {
                    MyEnvError::new(
                        ErrorCode::ErrDbSnapshotFailed,
                        format!(
                            "Live PostgreSQL daemon is listening on 127.0.0.1:{port}, but pg_dump.exe was not found (refusing offline stub fallback)"
                        ),
                    )
                },
            )?;
            let cmd = NonShellCommand::new(bin.to_string_lossy().as_ref())?.args([
                "-h",
                "127.0.0.1",
                "-p",
                &port.to_string(),
                "-U",
                "postgres",
                db_name,
            ])?;
            let out = cmd.build_std_command()?.output().map_err(|e| {
                MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!("Failed executing pg_dump for '{db_name}': {e}"),
                )
            })?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!(
                        "Live PostgreSQL dump for '{db_name}' failed ({}): {}",
                        out.status,
                        if stderr.is_empty() {
                            "no stderr output"
                        } else {
                            &stderr
                        }
                    ),
                ));
            }
            if out.stdout.is_empty() {
                return Err(MyEnvError::new(
                    ErrorCode::ErrDbSnapshotFailed,
                    format!("Live PostgreSQL dump for '{db_name}' produced empty output"),
                ));
            }
            Ok(Some(out.stdout))
        }
        _ => Ok(None),
    }
}

fn try_restore_live_sql_daemon(
    data_dir: &Path,
    engine: PortableDbEngineId,
    db_name: &str,
    sql_bytes: &[u8],
) -> MyEnvResult<bool> {
    let Some(port) = engine.primary_port() else {
        return Ok(false);
    };
    try_restore_live_sql_daemon_on_port(data_dir, engine, port, db_name, sql_bytes)
}

fn try_restore_live_sql_daemon_on_port(
    data_dir: &Path,
    engine: PortableDbEngineId,
    port: u16,
    db_name: &str,
    sql_bytes: &[u8],
) -> MyEnvResult<bool> {
    if !is_loopback_port_open(port) {
        return Ok(false);
    }
    let (bin, args): (PathBuf, Vec<String>) = match engine {
        PortableDbEngineId::Mysql | PortableDbEngineId::Mariadb => {
            let bin = find_installed_engine_bin(data_dir, engine, "bin/mysql.exe")
                .or_else(|| find_installed_engine_bin(data_dir, engine, "bin/mariadb.exe"))
                .ok_or_else(|| {
                    MyEnvError::new(
                        ErrorCode::ErrDbSnapshotFailed,
                        format!(
                            "Live {} daemon is listening on 127.0.0.1:{port}, but mysql/mariadb CLI binary was not found to restore '{db_name}'",
                            engine.display_name()
                        ),
                    )
                })?;
            (
                bin,
                vec![
                    "--protocol=TCP".into(),
                    "-h".into(),
                    "127.0.0.1".into(),
                    "-P".into(),
                    port.to_string(),
                    "-u".into(),
                    "root".into(),
                    db_name.to_string(),
                ],
            )
        }
        PortableDbEngineId::Postgresql => {
            let bin = find_installed_engine_bin(data_dir, engine, "bin/psql.exe").ok_or_else(
                || {
                    MyEnvError::new(
                        ErrorCode::ErrDbSnapshotFailed,
                        format!(
                            "Live PostgreSQL daemon is listening on 127.0.0.1:{port}, but psql.exe was not found to restore '{db_name}'"
                        ),
                    )
                },
            )?;
            (
                bin,
                vec![
                    "-h".into(),
                    "127.0.0.1".into(),
                    "-p".into(),
                    port.to_string(),
                    "-U".into(),
                    "postgres".into(),
                    "-v".into(),
                    "ON_ERROR_STOP=1".into(),
                    "-d".into(),
                    db_name.to_string(),
                ],
            )
        }
        _ => return Ok(false),
    };

    let cmd = NonShellCommand::new(bin.to_string_lossy().as_ref())?.args(args)?;
    let mut std_cmd = cmd.build_std_command()?;
    std_cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = std_cmd.spawn().map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Failed spawning {} restore client for '{db_name}': {e}",
                engine.display_name()
            ),
        )
    })?;

    let write_res = if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(sql_bytes).and_then(|()| stdin.flush())
    } else {
        Err(std::io::Error::other("child stdin pipe unavailable"))
    };

    let output = child.wait_with_output().map_err(|e| {
        MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Failed waiting on {} restore client for '{db_name}': {e}",
                engine.display_name()
            ),
        )
    })?;

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if let Err(write_err) = write_res {
        return Err(MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Failed streaming SQL snapshot to {} for '{db_name}': {write_err}{}",
                engine.display_name(),
                if stderr.is_empty() {
                    String::new()
                } else {
                    format!(" ({stderr})")
                }
            ),
        ));
    }

    if !output.status.success() {
        return Err(MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!(
                "Live {} restore for '{db_name}' failed ({}): {}",
                engine.display_name(),
                output.status,
                if stderr.is_empty() {
                    "no stderr output"
                } else {
                    &stderr
                }
            ),
        ));
    }

    Ok(true)
}

fn has_managed_node(data_dir: &Path) -> bool {
    let node_root = data_dir.join("services").join("node");
    let Ok(entries) = fs::read_dir(node_root) else {
        return false;
    };
    entries
        .flatten()
        .any(|e| e.path().join("node.exe").is_file())
}

fn build_adminer_url(engine: PortableDbEngineId, db_name: Option<&str>) -> String {
    let (driver, server) = match engine {
        PortableDbEngineId::Mysql => ("server", format!("127.0.0.1:{PORT_MYSQL}")),
        PortableDbEngineId::Mariadb => ("server", format!("127.0.0.1:{PORT_MARIADB}")),
        PortableDbEngineId::Postgresql => ("pgsql", format!("127.0.0.1:{PORT_POSTGRESQL}")),
        PortableDbEngineId::Sqlite => ("sqlite", "local".to_string()),
        PortableDbEngineId::Mongodb => ("mongo", format!("127.0.0.1:{PORT_MONGODB}")),
        PortableDbEngineId::Qdrant => {
            return format!("http://127.0.0.1:{PORT_QDRANT_HTTP}/dashboard")
        }
    };
    let db_q = db_name.map(|d| format!("&db={d}")).unwrap_or_default();
    format!("http://127.0.0.1/adminer.php?{driver}={server}{db_q}")
}

fn detect_external_db_client(tool: AdminUiKind) -> Option<PathBuf> {
    let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let local_app_data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);

    let mut candidates = Vec::new();
    match tool {
        AdminUiKind::Tableplus => {
            if let Some(pf) = &program_files {
                candidates.push(pf.join("TablePlus").join("TablePlus.exe"));
            }
            if let Some(la) = &local_app_data {
                candidates.push(la.join("Programs").join("TablePlus").join("TablePlus.exe"));
            }
        }
        AdminUiKind::Dbeaver => {
            if let Some(pf) = &program_files {
                candidates.push(pf.join("DBeaver").join("dbeaver.exe"));
            }
            if let Some(la) = &local_app_data {
                candidates.push(la.join("DBeaver").join("dbeaver.exe"));
            }
        }
        AdminUiKind::Datagrip => {
            if let Some(la) = &local_app_data {
                candidates.push(
                    la.join("Programs")
                        .join("DataGrip")
                        .join("bin")
                        .join("datagrip64.exe"),
                );
            }
        }
        _ => {}
    }

    candidates.into_iter().find(|p| p.is_file())
}

fn default_charset(engine: PortableDbEngineId) -> Option<String> {
    match engine {
        PortableDbEngineId::Mysql | PortableDbEngineId::Mariadb => Some("utf8mb4".to_string()),
        PortableDbEngineId::Postgresql | PortableDbEngineId::Sqlite => Some("UTF8".to_string()),
        PortableDbEngineId::Mongodb | PortableDbEngineId::Qdrant => None,
    }
}

fn slugify_label(label: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in label.to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let clean = out.trim_matches('-');
    if clean.is_empty() {
        "snapshot".to_string()
    } else {
        clean.to_string()
    }
}

fn count_snapshots_by_db(
    conn: &Connection,
    engine: PortableDbEngineId,
) -> MyEnvResult<BTreeMap<String, usize>> {
    let mut stmt = conn
        .prepare(
            "SELECT database_name, COUNT(*) FROM db_snapshots WHERE engine = ?1 GROUP BY database_name",
        )
        .map_err(|e| MyEnvError::internal(format!("Failed counting snapshots: {e}")))?;
    let rows = stmt
        .query_map(params![engine.as_str()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })
        .map_err(|e| MyEnvError::internal(format!("Failed querying snapshot counts: {e}")))?;
    let mut map = BTreeMap::new();
    for row in rows.flatten() {
        map.insert(row.0, row.1.max(0) as usize);
    }
    Ok(map)
}

fn get_snapshot_by_id(conn: &Connection, snapshot_id: &str) -> MyEnvResult<DbSnapshotRecord> {
    conn.query_row(
        "SELECT id, site_id, engine, database_name, label, file_path,
                is_pre_restore_safety, size_bytes, created_at
         FROM db_snapshots
         WHERE id = ?1",
        params![snapshot_id],
        map_snapshot_row,
    )
    .optional()
    .map_err(|e| MyEnvError::internal(format!("Failed querying db_snapshots: {e}")))?
    .ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrDbSnapshotFailed,
            format!("Database snapshot '{snapshot_id}' was not found"),
        )
    })
}

fn map_snapshot_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<DbSnapshotRecord> {
    let engine_raw: String = row.get(2)?;
    let engine = PortableDbEngineId::from_db_str(&engine_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(
            2,
            rusqlite::types::Type::Text,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e.message,
            )),
        )
    })?;
    let is_safety: i64 = row.get(6)?;
    let size_i64: i64 = row.get(7)?;

    Ok(DbSnapshotRecord {
        id: row.get(0)?,
        site_id: row.get(1)?,
        engine,
        database_name: row.get(3)?,
        label: row.get(4)?,
        file_path: row.get(5)?,
        is_pre_restore_safety: is_safety != 0,
        size_bytes: size_i64.max(0) as u64,
        created_at: row.get(8)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_drivers::build_service_start_spec;
    use myenv_core::db::sqlite_runner::run_migrations_in_memory;
    use std::env;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn all_6_portable_db_engines_enforce_datadir_guards_and_status_discovery() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-db-guards-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        fs::create_dir_all(&data_dir).unwrap();

        let mysql_dir = db_data_dir(&data_dir, "mysql", "8.4.5").unwrap();
        let maria_dir = db_data_dir(&data_dir, "mariadb", "11.4.4").unwrap();
        let pg_dir = db_data_dir(&data_dir, "postgresql", "17.2").unwrap();
        let sqlite_dir = db_data_dir(&data_dir, "sqlite", "3.47").unwrap();
        let mongo_dir = db_data_dir(&data_dir, "mongodb", "8.0.4").unwrap();
        let qdrant_dir = db_data_dir(&data_dir, "qdrant", "1.12.0").unwrap();

        for d in [
            &mysql_dir,
            &maria_dir,
            &pg_dir,
            &sqlite_dir,
            &mongo_dir,
            &qdrant_dir,
        ] {
            fs::create_dir_all(d).unwrap();
        }

        // Plant non-destructive storage markers for all 6 engines
        fs::write(mysql_dir.join("ibdata1"), b"innodb").unwrap();
        fs::create_dir_all(maria_dir.join("mysql")).unwrap();
        fs::write(pg_dir.join("PG_VERSION"), b"17\n").unwrap();
        fs::write(sqlite_dir.join("app.sqlite"), b"SQLite format 3\0").unwrap();
        fs::write(mongo_dir.join("WiredTiger"), b"wt").unwrap();
        fs::create_dir_all(qdrant_dir.join("collections")).unwrap();

        for (engine_id, d) in [
            ("mysql", &mysql_dir),
            ("mariadb", &maria_dir),
            ("postgresql", &pg_dir),
            ("sqlite", &sqlite_dir),
            ("mongodb", &mongo_dir),
            ("qdrant", &qdrant_dir),
        ] {
            let err = check_data_dir_init_guard(engine_id, d).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected DataDir guard lock for {engine_id}"
            );
        }

        let conn = run_migrations_in_memory().unwrap();
        let mgr = ServiceManager::embedded().unwrap();
        let mut sup = ProcessSupervisor::new().unwrap();

        let engines =
            DatabaseManager::list_engines(&conn, &data_dir, &mgr, Some(&mut sup)).unwrap();
        assert_eq!(engines.len(), 6);
        assert!(engines.iter().all(|e| e.data_dir_locked));
        assert_eq!(
            engines
                .iter()
                .find(|e| e.engine == PortableDbEngineId::Mysql)
                .unwrap()
                .port,
            Some(3306)
        );
        assert_eq!(
            engines
                .iter()
                .find(|e| e.engine == PortableDbEngineId::Mariadb)
                .unwrap()
                .port,
            Some(3307)
        );
        let qdrant_status = engines
            .iter()
            .find(|e| e.engine == PortableDbEngineId::Qdrant)
            .unwrap();
        assert_eq!(qdrant_status.port, Some(6333));
        assert_eq!(qdrant_status.secondary_port, Some(6334));
    }

    #[test]
    fn guard_42a_auto_pre_restore_creates_safety_snapshot_and_restores_sqlite_data() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-db-42a-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        fs::create_dir_all(&data_dir).unwrap();

        let conn = run_migrations_in_memory().unwrap();

        // 1. Create real SQLite database and seed v1 data
        let item = DatabaseManager::create_database(
            &conn,
            &data_dir,
            PortableDbEngineId::Sqlite,
            "shop_local",
            None,
        )
        .unwrap();
        let db_file = PathBuf::from(item.file_path.unwrap());
        {
            let db_conn = Connection::open(&db_file).unwrap();
            db_conn
                .execute_batch(
                    "CREATE TABLE products (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
                     INSERT INTO products (name) VALUES ('Original Widget');",
                )
                .unwrap();
        }

        // 2. Create manual snapshot v1
        let snap_v1 = DatabaseManager::create_snapshot(
            &conn,
            &data_dir,
            PortableDbEngineId::Sqlite,
            "shop_local",
            "Before migration",
            None,
        )
        .unwrap();
        assert!(!snap_v1.is_pre_restore_safety);
        assert!(snap_v1.file_path.ends_with(".sqlite.gz"));
        assert!(Path::new(&snap_v1.file_path).is_file());
        assert!(snap_v1.size_bytes > 0);

        // 3. Mutate live SQLite database to v2
        {
            let db_conn = Connection::open(&db_file).unwrap();
            db_conn
                .execute("UPDATE products SET name = 'Corrupted V2'", [])
                .unwrap();
        }

        // 4. Restore v1 with auto_pre_restore_safety = true (42A)
        let restored =
            DatabaseManager::restore_snapshot_safe(&conn, &data_dir, &snap_v1.id, true).unwrap();

        let safety = restored
            .safety_snapshot
            .expect("42A guard MUST create auto pre-restore safety snapshot");
        assert!(safety.is_pre_restore_safety);
        assert!(safety.file_path.contains("auto-pre-restore-"));
        assert!(Path::new(&safety.file_path).is_file());

        // Verify live SQLite DB rolled back cleanly to 'Original Widget'
        {
            let db_conn = Connection::open(&db_file).unwrap();
            let product_name: String = db_conn
                .query_row("SELECT name FROM products LIMIT 1", [], |r| r.get(0))
                .unwrap();
            assert_eq!(product_name, "Original Widget");
        }

        // Verify SQLite `db_snapshots` recorded `is_pre_restore_safety = 1`
        let all_snaps = DatabaseManager::list_snapshots(
            &conn,
            Some(PortableDbEngineId::Sqlite),
            Some("shop_local"),
        )
        .unwrap();
        assert_eq!(all_snaps.len(), 2);
        assert!(all_snaps.iter().any(|s| s.is_pre_restore_safety));

        // Also test MySQL `.sql.gz` 42A auto-pre-restore safety snapshot creation
        let mysql_snap = DatabaseManager::create_snapshot(
            &conn,
            &data_dir,
            PortableDbEngineId::Mysql,
            "orders_db",
            "Pre release",
            None,
        )
        .unwrap();
        assert!(mysql_snap.file_path.ends_with(".sql.gz"));
        let mysql_restore =
            DatabaseManager::restore_snapshot_safe(&conn, &data_dir, &mysql_snap.id, true).unwrap();
        let mysql_safety = mysql_restore.safety_snapshot.unwrap();
        assert!(mysql_safety.is_pre_restore_safety);
        assert!(mysql_safety.file_path.contains("auto-pre-restore-"));
        assert!(mysql_safety.file_path.ends_with(".sql.gz"));
    }

    #[test]
    fn guard_42b_typed_confirm_rejects_mismatch_blocks_system_dbs_and_preserves_backups() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-db-42b-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        fs::create_dir_all(&data_dir).unwrap();
        let conn = run_migrations_in_memory().unwrap();

        let item = DatabaseManager::create_database(
            &conn,
            &data_dir,
            PortableDbEngineId::Sqlite,
            "shop_local",
            None,
        )
        .unwrap();
        let db_file = PathBuf::from(item.file_path.unwrap());
        assert!(db_file.is_file());

        let snap = DatabaseManager::create_snapshot(
            &conn,
            &data_dir,
            PortableDbEngineId::Sqlite,
            "shop_local",
            "Keep me safe",
            None,
        )
        .unwrap();
        assert!(Path::new(&snap.file_path).is_file());

        // 1. Mismatch (wrong case or wrong name) MUST fail cleanly without dropping DB
        for wrong in ["SHOP_LOCAL", "shop_local ", "wrong_db", ""] {
            let err = DatabaseManager::drop_database_typed_confirm(
                &conn,
                &data_dir,
                PortableDbEngineId::Sqlite,
                "shop_local",
                wrong,
            )
            .unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);
            assert!(db_file.is_file());
        }

        // 2. Protected system databases cannot be dropped even with exact typed confirm
        for (eng, sys_db) in [
            (PortableDbEngineId::Mysql, "mysql"),
            (PortableDbEngineId::Postgresql, "postgres"),
            (PortableDbEngineId::Mongodb, "admin"),
        ] {
            let err =
                DatabaseManager::drop_database_typed_confirm(&conn, &data_dir, eng, sys_db, sys_db)
                    .unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);
        }

        // 3. Exact match drops DB file while preserving ALL snapshots under `<DataDir>\backups\`
        let dropped = DatabaseManager::drop_database_typed_confirm(
            &conn,
            &data_dir,
            PortableDbEngineId::Sqlite,
            "shop_local",
            "shop_local",
        )
        .unwrap();
        assert!(dropped.dropped);
        assert_eq!(dropped.preserved_snapshots_count, 1);
        assert!(!db_file.is_file());
        assert!(Path::new(&snap.file_path).is_file());

        // `db_snapshots` row remains intact
        let remaining_snaps = DatabaseManager::list_snapshots(
            &conn,
            Some(PortableDbEngineId::Sqlite),
            Some("shop_local"),
        )
        .unwrap();
        assert_eq!(remaining_snaps.len(), 1);
    }

    #[test]
    fn mongodb_1node_rs0_toggle_updates_status_dsn_and_start_spec_flags() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-mongo-rs0-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        fs::create_dir_all(&data_dir).unwrap();
        let conn = run_migrations_in_memory().unwrap();
        let mgr = ServiceManager::embedded().unwrap();
        let mut sup = ProcessSupervisor::new().unwrap();

        let install_dir = data_dir.join("services").join("mongodb").join("8.0.4");

        // Initially disabled
        let spec_off = build_service_start_spec(
            "mongodb",
            "8.0.4",
            &install_dir,
            &data_dir,
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(!spec_off.args.contains(&"--replSet".to_string()));

        // Toggle ON
        let status_on =
            DatabaseManager::toggle_mongo_rs0(&conn, &data_dir, true, &mgr, Some(&mut sup))
                .unwrap();
        assert!(status_on.mongo_replica_set_rs0);
        assert!(status_on.dsn_example.contains("?replicaSet=rs0"));

        let spec_on = build_service_start_spec(
            "mongodb",
            "8.0.4",
            &install_dir,
            &data_dir,
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(spec_on.args.windows(2).any(|w| w == ["--replSet", "rs0"]));

        // Toggle OFF
        let status_off =
            DatabaseManager::toggle_mongo_rs0(&conn, &data_dir, false, &mgr, Some(&mut sup))
                .unwrap();
        assert!(!status_off.mongo_replica_set_rs0);
        assert!(!status_off.dsn_example.contains("replicaSet=rs0"));
    }

    #[test]
    fn hybrid_admin_launcher_handles_dbgate_fallback_qdrant_and_copy_dsn() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-admin-ui-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        fs::create_dir_all(&data_dir).unwrap();

        // Without Node installed, DbGate on MySQL falls back cleanly to Adminer
        let fallback_res = DatabaseManager::open_admin_ui(
            &data_dir,
            PortableDbEngineId::Mysql,
            AdminUiKind::Dbgate,
            Some("shop_local"),
        )
        .unwrap();
        assert_eq!(fallback_res.fallback_used, Some(AdminUiKind::Adminer));
        assert!(fallback_res.target_url_or_dsn.contains("adminer.php"));

        // Qdrant Dashboard points to :6333/dashboard
        let qdrant_res = DatabaseManager::open_admin_ui(
            &data_dir,
            PortableDbEngineId::Qdrant,
            AdminUiKind::QdrantDashboard,
            None,
        )
        .unwrap();
        assert_eq!(
            qdrant_res.target_url_or_dsn,
            "http://127.0.0.1:6333/dashboard"
        );

        // Copy DSN returns proper URI
        let pg_dsn = DatabaseManager::open_admin_ui(
            &data_dir,
            PortableDbEngineId::Postgresql,
            AdminUiKind::CopyDsn,
            Some("analytics"),
        )
        .unwrap();
        assert_eq!(
            pg_dsn.target_url_or_dsn,
            "postgresql://postgres@127.0.0.1:5432/analytics"
        );
    }

    #[test]
    fn p0_2_confines_sqlite_path_and_blocks_internal_files_and_bad_extensions() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-db-p02-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        let projects_dir = dir.0.join("Sites");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&projects_dir).unwrap();
        let conn = run_migrations_in_memory().unwrap();

        let myenv_db = data_dir.join("myenv.db");
        fs::write(&myenv_db, b"myenv-internal-db").unwrap();
        let settings_json = data_dir.join("settings.json");
        fs::write(&settings_json, b"{}").unwrap();
        let mailpit_db = data_dir.join("data").join("mailpit").join("mailpit.db");
        fs::create_dir_all(mailpit_db.parent().unwrap()).unwrap();
        fs::write(&mailpit_db, b"mailpit").unwrap();

        let bad_targets = [
            myenv_db.clone(),
            settings_json.clone(),
            mailpit_db.clone(),
            data_dir.join("data").join("sqlite").join("evil.exe"),
            data_dir.join("data").join("sqlite").join("evil.txt"),
            dir.0.join("outside.sqlite"),
        ];
        for bad in &bad_targets {
            let err = DatabaseManager::create_database_in_scope(
                &conn,
                &data_dir,
                Some(&projects_dir),
                PortableDbEngineId::Sqlite,
                "test_db",
                Some(bad),
            )
            .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for sqlite_path '{}'",
                bad.display()
            );
        }

        // Verify internal files were never modified
        assert_eq!(fs::read(&myenv_db).unwrap(), b"myenv-internal-db");
        assert_eq!(fs::read(&settings_json).unwrap(), b"{}");
        assert_eq!(fs::read(&mailpit_db).unwrap(), b"mailpit");

        // Valid path under <ProjectsDir> with .sqlite extension succeeds
        let proj_sqlite = projects_dir
            .join("shop")
            .join("database")
            .join("local.sqlite");
        let created = DatabaseManager::create_database_in_scope(
            &conn,
            &data_dir,
            Some(&projects_dir),
            PortableDbEngineId::Sqlite,
            "proj_shop",
            Some(&proj_sqlite),
        )
        .unwrap();
        assert_eq!(
            created.file_path.as_deref(),
            Some(proj_sqlite.to_string_lossy().as_ref())
        );
        assert!(proj_sqlite.is_file());

        // Tampered databases.json pointing at <DataDir>\myenv.db MUST be blocked during drop & snapshot
        let tampered_catalog = LocalDbCatalogFile {
            databases: vec![LocalDbCatalogEntry {
                name: "tampered_db".to_string(),
                file_path: Some(myenv_db.to_string_lossy().into_owned()),
                charset: Some("UTF8".to_string()),
                created_at: utc_now_rfc3339(),
            }],
        };
        save_local_catalog(&data_dir, PortableDbEngineId::Sqlite, &tampered_catalog).unwrap();

        let drop_err = DatabaseManager::drop_database_typed_confirm(
            &conn,
            &data_dir,
            PortableDbEngineId::Sqlite,
            "tampered_db",
            "tampered_db",
        )
        .unwrap_err();
        assert_eq!(drop_err.code, ErrorCode::ErrPathOutsideAllowlist);
        assert!(myenv_db.is_file());
        assert_eq!(fs::read(&myenv_db).unwrap(), b"myenv-internal-db");
    }

    #[test]
    fn p1_1_live_sql_daemon_fails_closed_without_stub_fallback_and_propagates_errors() {
        use std::net::TcpListener;

        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-db-p11-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        fs::create_dir_all(&data_dir).unwrap();

        // Bind ephemeral TCP listener on loopback to simulate a live SQL daemon port
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        // Missing dump binary MUST fail closed with ErrDbSnapshotFailed (never Ok(None) stub!)
        let dump_err =
            try_dump_live_sql_daemon_on_port(&data_dir, PortableDbEngineId::Mysql, port, "app_db")
                .unwrap_err();
        assert_eq!(dump_err.code, ErrorCode::ErrDbSnapshotFailed);

        let pg_dump_err = try_dump_live_sql_daemon_on_port(
            &data_dir,
            PortableDbEngineId::Postgresql,
            port,
            "app_db",
        )
        .unwrap_err();
        assert_eq!(pg_dump_err.code, ErrorCode::ErrDbSnapshotFailed);

        // Missing restore binary MUST propagate ErrDbSnapshotFailed
        let restore_err = try_restore_live_sql_daemon_on_port(
            &data_dir,
            PortableDbEngineId::Mysql,
            port,
            "app_db",
            b"SELECT 1;",
        )
        .unwrap_err();
        assert_eq!(restore_err.code, ErrorCode::ErrDbSnapshotFailed);

        // Missing drop binary MUST propagate ErrInternal
        let drop_err =
            try_drop_live_daemon_db_on_port(&data_dir, PortableDbEngineId::Mysql, port, "app_db")
                .unwrap_err();
        assert_eq!(drop_err.code, ErrorCode::ErrInternal);

        drop(listener);
    }

    #[test]
    fn p2_3_and_p3_3_bounds_gzip_decompression_validates_restore_target_and_admin_ui_db_name() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-db-p23-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        fs::create_dir_all(&data_dir).unwrap();
        let conn = run_migrations_in_memory().unwrap();

        // 1. P2-3: Bounded gzip reader rejects archives exceeding decompressed size cap
        let gz_path = data_dir.join("oversized.sql.gz");
        let payload = vec![b'A'; 4096];
        write_gzip_atomic(&gz_path, &payload).unwrap();
        assert_eq!(
            read_gzip_bytes_with_limit(&gz_path, 4096).unwrap().len(),
            4096
        );
        let bomb_err = read_gzip_bytes_with_limit(&gz_path, 1024).unwrap_err();
        assert_eq!(bomb_err.code, ErrorCode::ErrDbSnapshotFailed);

        // 2. P2-3: System database snapshot row rejected upfront even when auto_pre_restore_safety == false
        let backup_file = data_dir
            .join("backups")
            .join("mysql")
            .join("mysql")
            .join("snap.sql.gz");
        write_gzip_atomic(&backup_file, b"SELECT 1;").unwrap();
        conn.execute(
            "INSERT INTO db_snapshots (id, site_id, engine, database_name, label, file_path, is_pre_restore_safety, size_bytes, created_at)
             VALUES ('snap-sys-01', NULL, 'mysql', 'mysql', 'sys', ?1, 0, 10, '2026-01-01T00:00:00Z')",
            params![backup_file.to_string_lossy().as_ref()],
        )
        .unwrap();
        let sys_err =
            DatabaseManager::restore_snapshot_safe(&conn, &data_dir, "snap-sys-01", false)
                .unwrap_err();
        assert_eq!(sys_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 3. P3-3: open_admin_ui validates optional database_name against query/path injection
        for bad_db in ["shop&host=attacker.com", "../secret", "-flag", "bad name"] {
            let err = DatabaseManager::open_admin_ui(
                &data_dir,
                PortableDbEngineId::Mysql,
                AdminUiKind::Adminer,
                Some(bad_db),
            )
            .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for open_admin_ui database_name '{bad_db}'"
            );
        }
    }
}
