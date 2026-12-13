use myenv_core::db::{
    list_allocated_ports, remove_allocated_port, upsert_allocated_port, AllocatedPortRecord,
};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::utc_now_rfc3339;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

// Canonical v1.0 Port Allocations (`docs/SERVICE_MANIFEST.md §3.3`)
pub const PORT_DNS: u16 = 53;
pub const PORT_HTTP: u16 = 80;
pub const PORT_HTTPS: u16 = 443;
pub const PORT_MAILPIT_SMTP: u16 = 1025;
pub const PORT_FTP: u16 = 2121;
pub const PORT_MYSQL: u16 = 3306;
pub const PORT_MARIADB: u16 = 3307;
pub const PORT_POSTGRESQL: u16 = 5432;
pub const PORT_RABBITMQ_AMQP: u16 = 5672;
pub const PORT_N8N: u16 = 5678;
pub const PORT_QDRANT_HTTP: u16 = 6333;
pub const PORT_QDRANT_GRPC: u16 = 6334;
pub const PORT_REDIS: u16 = 6379;
pub const PORT_MCP_SERVER: u16 = 7685;
pub const PORT_MEILISEARCH: u16 = 7700;
pub const PORT_MAILPIT_UI: u16 = 8025;
pub const PORT_HTTP_SERVER: u16 = 8080;
pub const PORT_LLAMA_CPP: u16 = 8081;
pub const PORT_MINIO_S3: u16 = 9000;
pub const PORT_MINIO_CONSOLE: u16 = 9001;
pub const PORT_ELASTICSEARCH_HTTP: u16 = 9200;
pub const PORT_ELASTICSEARCH_TRANSPORT: u16 = 9300;
pub const PORT_DUMPS_TCP: u16 = 9912;
pub const PORT_DUMPS_HTTP: u16 = 9913;
pub const PORT_MEMCACHED: u16 = 11211;
pub const PORT_OLLAMA: u16 = 11434;
pub const PORT_RABBITMQ_MANAGEMENT: u16 = 15672;
pub const PORT_MONGODB: u16 = 27017;

/// Dedicated dynamic PHP worker bands (`SERVICE_MANIFEST.md §3.2 & §3.3`).
pub const PHP_FASTCGI_BAND: RangeInclusive<u16> = 9500..=9599;
pub const PHP_XDEBUG_BAND: RangeInclusive<u16> = 9600..=9699;

/// Reserved future v2.0 bands preventing `:13306` triple collision (`SERVICE_MANIFEST.md §3.3`).
pub const RESERVED_V2_LOCAL_CLUSTERS_BAND: RangeInclusive<u16> = 13300..=13999;
pub const RESERVED_V2_STAGING_TUNNELS_BAND: RangeInclusive<u16> = 23300..=23999;
pub const RESERVED_V2_PROD_TUNNELS_BAND: RangeInclusive<u16> = 33300..=33999;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum PortProtocol {
    #[default]
    Tcp,
    Udp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortOwnerKind {
    BuiltinService,
    PhpFpmPool,
    PhpXdebugPool,
    SiteDev,
    CustomModule,
    InternalDaemon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortBandTag {
    Core,
    PhpFpm,
    PhpXdebug,
    ReservedV2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortAllocation {
    pub port: u16,
    pub protocol: PortProtocol,
    pub owner_kind: PortOwnerKind,
    pub owner_id: String,
    pub band_tag: PortBandTag,
    pub is_locked: bool,
    pub updated_at: String,
}

/// Checks if a port falls inside any reserved v2.0 port band (`13300-13999`, `23300-23999`, `33300-33999`).
pub fn is_reserved_v2_port(port: u16) -> bool {
    RESERVED_V2_LOCAL_CLUSTERS_BAND.contains(&port)
        || RESERVED_V2_STAGING_TUNNELS_BAND.contains(&port)
        || RESERVED_V2_PROD_TUNNELS_BAND.contains(&port)
}

/// Centralized structural anti-collision port registry mirroring SQLite `allocated_ports`
/// (`ARCHITECTURE.md §4.2 & §5`, `SERVICE_MANIFEST.md §3.3`).
#[derive(Debug, Clone, Default)]
pub struct GlobalPortRegistry {
    allocations: BTreeMap<(u16, PortProtocol), PortAllocation>,
}

impl GlobalPortRegistry {
    pub fn new() -> Self {
        Self {
            allocations: BTreeMap::new(),
        }
    }

    /// Initializes the registry with canonical v1.0 core service and internal daemon reservations.
    pub fn with_v1_defaults() -> Self {
        let mut reg = Self::new();
        let seeds: &[(u16, PortProtocol, PortOwnerKind, &str, bool)] = &[
            (
                PORT_MAILPIT_SMTP,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "mailpit",
                true,
            ),
            (
                PORT_MAILPIT_UI,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "mailpit",
                true,
            ),
            (
                PORT_FTP,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "ftp-srv",
                false,
            ),
            (
                PORT_MYSQL,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "mysql",
                false,
            ),
            (
                PORT_MARIADB,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "mariadb",
                false,
            ),
            (
                PORT_POSTGRESQL,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "postgresql",
                false,
            ),
            (
                PORT_RABBITMQ_AMQP,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "rabbitmq",
                false,
            ),
            (
                PORT_RABBITMQ_MANAGEMENT,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "rabbitmq",
                false,
            ),
            (
                PORT_N8N,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "n8n",
                false,
            ),
            (
                PORT_QDRANT_HTTP,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "qdrant",
                false,
            ),
            (
                PORT_QDRANT_GRPC,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "qdrant",
                false,
            ),
            (
                PORT_REDIS,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "redis",
                false,
            ),
            (
                PORT_MCP_SERVER,
                PortProtocol::Tcp,
                PortOwnerKind::InternalDaemon,
                "mcp_server",
                true,
            ),
            (
                PORT_MEILISEARCH,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "meilisearch",
                false,
            ),
            (
                PORT_MINIO_S3,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "minio",
                false,
            ),
            (
                PORT_MINIO_CONSOLE,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "minio",
                false,
            ),
            (
                PORT_ELASTICSEARCH_HTTP,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "elasticsearch",
                false,
            ),
            (
                PORT_ELASTICSEARCH_TRANSPORT,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "elasticsearch",
                false,
            ),
            (
                PORT_DUMPS_TCP,
                PortProtocol::Tcp,
                PortOwnerKind::InternalDaemon,
                "dumps_tcp",
                true,
            ),
            (
                PORT_DUMPS_HTTP,
                PortProtocol::Tcp,
                PortOwnerKind::InternalDaemon,
                "dumps_http",
                true,
            ),
            (
                PORT_MEMCACHED,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "memcached",
                false,
            ),
            (
                PORT_OLLAMA,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "ollama",
                false,
            ),
            (
                PORT_MONGODB,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                "mongodb",
                false,
            ),
        ];

        for &(port, protocol, owner_kind, owner_id, is_locked) in seeds {
            reg.reserve(
                port,
                protocol,
                owner_kind,
                owner_id,
                PortBandTag::Core,
                is_locked,
            )
            .expect("canonical v1.0 default port seeds must never collide");
        }
        reg
    }

    /// Reserves a specific `(port, protocol)` for an owner, blocking v2.0 reserved bands and collisions.
    pub fn reserve(
        &mut self,
        port: u16,
        protocol: PortProtocol,
        owner_kind: PortOwnerKind,
        owner_id: impl Into<String>,
        band_tag: PortBandTag,
        is_locked: bool,
    ) -> MyEnvResult<PortAllocation> {
        if port == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                "Port 0 is not a valid fixed service allocation",
            ));
        }

        if is_reserved_v2_port(port) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                format!(
                    "Port {port} lies inside a reserved v2.0 port band (13300-13999, 23300-23999, or 33300-33999)"
                ),
            )
            .with_hint("Choose a port outside the reserved v2.0 cluster/tunnel bands.")
            .with_detail("port", Value::from(port))
            .with_detail("band", Value::String("reserved_v2".to_string())));
        }

        // Protect PHP FastCGI and Xdebug bands from non-PHP allocations
        if PHP_FASTCGI_BAND.contains(&port) && owner_kind != PortOwnerKind::PhpFpmPool {
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                format!(
                    "Port {port} is reserved exclusively for PHP FastCGI worker pools (9500-9599)"
                ),
            )
            .with_detail("port", Value::from(port)));
        }
        if PHP_XDEBUG_BAND.contains(&port) && owner_kind != PortOwnerKind::PhpXdebugPool {
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                format!("Port {port} is reserved exclusively for PHP Xdebug on-demand pools (9600-9699)"),
            )
            .with_detail("port", Value::from(port)));
        }

        let owner_id = owner_id.into();
        let key = (port, protocol);
        if let Some(existing) = self.allocations.get(&key) {
            if existing.owner_kind == owner_kind && existing.owner_id == owner_id {
                return Ok(existing.clone());
            }
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                format!(
                    "Port {port} ({protocol:?}) is already allocated to '{}:{}'",
                    serde_json::to_string(&existing.owner_kind)
                        .unwrap_or_default()
                        .trim_matches('"'),
                    existing.owner_id
                ),
            )
            .with_hint("Select a free port or use Auto Port-Shift in Port Conflict Diagnosis.")
            .with_detail("port", Value::from(port))
            .with_detail("existing_owner", Value::String(existing.owner_id.clone())));
        }

        let allocation = PortAllocation {
            port,
            protocol,
            owner_kind,
            owner_id,
            band_tag,
            is_locked,
            updated_at: utc_now_rfc3339(),
        };
        self.allocations.insert(key, allocation.clone());
        Ok(allocation)
    }

    /// Dynamically allocates (or returns existing) PHP FastCGI worker pool port in `9500..=9599`.
    pub fn allocate_php_fastcgi_port(&mut self, php_version: &str) -> MyEnvResult<u16> {
        let owner_id = format!("php:{php_version}");
        self.allocate_in_band(
            PHP_FASTCGI_BAND,
            PortOwnerKind::PhpFpmPool,
            &owner_id,
            PortBandTag::PhpFpm,
        )
    }

    /// Dynamically allocates (or returns existing) PHP Xdebug on-demand pool port in `9600..=9699`.
    pub fn allocate_php_xdebug_port(&mut self, php_version: &str) -> MyEnvResult<u16> {
        let owner_id = format!("php:{php_version}:xdebug");
        self.allocate_in_band(
            PHP_XDEBUG_BAND,
            PortOwnerKind::PhpXdebugPool,
            &owner_id,
            PortBandTag::PhpXdebug,
        )
    }

    fn allocate_in_band(
        &mut self,
        band: RangeInclusive<u16>,
        owner_kind: PortOwnerKind,
        owner_id: &str,
        band_tag: PortBandTag,
    ) -> MyEnvResult<u16> {
        // Idempotent lookup if this PHP version already has an allocated pool port
        if let Some(existing) = self
            .allocations
            .values()
            .find(|a| a.owner_kind == owner_kind && a.owner_id == owner_id)
        {
            return Ok(existing.port);
        }

        for candidate in band.clone() {
            if !self
                .allocations
                .contains_key(&(candidate, PortProtocol::Tcp))
            {
                self.reserve(
                    candidate,
                    PortProtocol::Tcp,
                    owner_kind,
                    owner_id,
                    band_tag,
                    false,
                )?;
                return Ok(candidate);
            }
        }

        Err(MyEnvError::new(
            ErrorCode::ErrPortInUse,
            format!(
                "No free ports remaining in band {}-{} for '{owner_id}'",
                band.start(),
                band.end()
            ),
        ))
    }

    /// Checks whether `(port, protocol)` is currently reserved.
    pub fn check_conflict(&self, port: u16, protocol: PortProtocol) -> Option<&PortAllocation> {
        self.allocations.get(&(port, protocol))
    }

    /// Releases all unlocked allocations belonging to a specific owner.
    pub fn release_owner(&mut self, owner_kind: PortOwnerKind, owner_id: &str) -> usize {
        let keys: Vec<(u16, PortProtocol)> = self
            .allocations
            .iter()
            .filter(|(_, a)| a.owner_kind == owner_kind && a.owner_id == owner_id && !a.is_locked)
            .map(|(k, _)| *k)
            .collect();
        let count = keys.len();
        for key in keys {
            self.allocations.remove(&key);
        }
        count
    }

    /// Suggests safe fallback HTTP/HTTPS web ports (`8080`/`8443` or next available pair)
    /// when `:80`/`:443` is held by `PID 4 (HTTP.sys)`.
    pub fn suggest_fallback_web_ports(&self) -> (u16, u16) {
        let candidates = [(8080u16, 8443u16), (8088, 8444), (8090, 8445)];
        for (http, https) in candidates {
            if !self.allocations.contains_key(&(http, PortProtocol::Tcp))
                && !self.allocations.contains_key(&(https, PortProtocol::Tcp))
            {
                return (http, https);
            }
        }
        (8091, 8446)
    }

    /// Returns a snapshot of all active allocations sorted by `(port, protocol)`.
    pub fn list_allocations(&self) -> Vec<PortAllocation> {
        self.allocations.values().cloned().collect()
    }

    /// Atomically persists the active registry snapshot into SQLite table `allocated_ports`
    /// using [`myenv_core::db::AllocatedPortRecord`] helpers inside a SQLite `SAVEPOINT`.
    ///
    /// Removes stale rows that are no longer reserved (or whose owner changed) and upserts
    /// all current allocations along with `band_tag` and `is_locked`.
    pub fn persist_to_sqlite(&self, conn: &Connection) -> MyEnvResult<usize> {
        conn.execute_batch("SAVEPOINT myenv_port_registry_sync;")
            .map_err(|e| {
                MyEnvError::internal(format!("Failed starting SQLite port sync savepoint: {e}"))
            })?;

        let sync_result = (|| -> MyEnvResult<usize> {
            let existing = list_allocated_ports(conn)?;

            // Remove rows no longer present or whose owner changed before upserting.
            for row in existing {
                let proto = parse_protocol_str(&row.protocol)?;
                let matches_current = self
                    .allocations
                    .get(&(row.port, proto))
                    .map(|alloc| {
                        owner_kind_to_str(alloc.owner_kind) == row.owner_kind
                            && alloc.owner_id == row.owner_id
                    })
                    .unwrap_or(false);
                if !matches_current {
                    remove_allocated_port(conn, row.port)?;
                }
            }

            let mut count = 0usize;
            for alloc in self.allocations.values() {
                let record = AllocatedPortRecord {
                    port: alloc.port,
                    protocol: protocol_to_str(alloc.protocol).to_string(),
                    owner_kind: owner_kind_to_str(alloc.owner_kind).to_string(),
                    owner_id: alloc.owner_id.clone(),
                    reserved_at_utc: alloc.updated_at.clone(),
                };
                upsert_allocated_port(conn, &record)?;
                conn.execute(
                    "UPDATE allocated_ports SET band_tag = ?1, is_locked = ?2 WHERE port = ?3",
                    rusqlite::params![
                        band_tag_to_str(alloc.band_tag),
                        i64::from(alloc.is_locked),
                        i64::from(alloc.port)
                    ],
                )
                .map_err(|e| {
                    MyEnvError::internal(format!(
                        "Failed persisting band_tag/is_locked for port {}: {e}",
                        alloc.port
                    ))
                })?;
                count += 1;
            }
            Ok(count)
        })();

        match sync_result {
            Ok(count) => {
                conn.execute_batch("RELEASE SAVEPOINT myenv_port_registry_sync;")
                    .map_err(|e| {
                        MyEnvError::internal(format!(
                            "Failed committing SQLite port sync savepoint: {e}"
                        ))
                    })?;
                Ok(count)
            }
            Err(err) => {
                let _ = conn.execute_batch(
                    "ROLLBACK TO SAVEPOINT myenv_port_registry_sync; \
                     RELEASE SAVEPOINT myenv_port_registry_sync;",
                );
                Err(err)
            }
        }
    }

    /// Loads a [`GlobalPortRegistry`] snapshot from SQLite table `allocated_ports`
    /// via [`myenv_core::db::list_allocated_ports`].
    pub fn load_from_sqlite(conn: &Connection) -> MyEnvResult<Self> {
        let records = list_allocated_ports(conn)?;

        // Also read band_tag & is_locked metadata so locked/band properties round-trip faithfully.
        let mut meta_by_port: BTreeMap<u16, (String, bool)> = BTreeMap::new();
        {
            let mut stmt = conn
                .prepare("SELECT port, band_tag, is_locked FROM allocated_ports")
                .map_err(|e| {
                    MyEnvError::internal(format!(
                        "Failed preparing allocated_ports metadata query: {e}"
                    ))
                })?;
            let rows = stmt
                .query_map([], |row| {
                    let port_i64: i64 = row.get(0)?;
                    let band: String = row.get(1)?;
                    let locked_i64: i64 = row.get(2)?;
                    Ok((port_i64, band, locked_i64 != 0))
                })
                .map_err(|e| {
                    MyEnvError::internal(format!("Failed querying allocated_ports metadata: {e}"))
                })?;
            for row in rows {
                let (port_i64, band, locked) = row.map_err(|e| {
                    MyEnvError::internal(format!("Failed decoding allocated_ports metadata: {e}"))
                })?;
                if let Ok(port) = u16::try_from(port_i64) {
                    meta_by_port.insert(port, (band, locked));
                }
            }
        }

        let mut registry = Self::new();
        for record in records {
            let protocol = parse_protocol_str(&record.protocol)?;
            let owner_kind = parse_owner_kind_str(&record.owner_kind)?;
            let (band_tag, is_locked) = match meta_by_port.get(&record.port) {
                Some((band_str, locked)) => (parse_band_tag_str(band_str)?, *locked),
                None => (
                    infer_band_tag(owner_kind, record.port),
                    owner_kind == PortOwnerKind::InternalDaemon,
                ),
            };

            let mut alloc = registry.reserve(
                record.port,
                protocol,
                owner_kind,
                record.owner_id,
                band_tag,
                is_locked,
            )?;
            alloc.updated_at = record.reserved_at_utc;
            registry
                .allocations
                .insert((alloc.port, alloc.protocol), alloc);
        }

        Ok(registry)
    }
}

fn protocol_to_str(protocol: PortProtocol) -> &'static str {
    match protocol {
        PortProtocol::Tcp => "tcp",
        PortProtocol::Udp => "udp",
    }
}

fn parse_protocol_str(raw: &str) -> MyEnvResult<PortProtocol> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "tcp" => Ok(PortProtocol::Tcp),
        "udp" => Ok(PortProtocol::Udp),
        other => Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Unknown port protocol '{other}' in SQLite allocated_ports"),
        )),
    }
}

fn owner_kind_to_str(kind: PortOwnerKind) -> &'static str {
    match kind {
        PortOwnerKind::BuiltinService => "builtin_service",
        PortOwnerKind::PhpFpmPool => "php_fpm_pool",
        PortOwnerKind::PhpXdebugPool => "php_xdebug_pool",
        PortOwnerKind::SiteDev => "site_dev",
        PortOwnerKind::CustomModule => "custom_module",
        PortOwnerKind::InternalDaemon => "internal_daemon",
    }
}

fn parse_owner_kind_str(raw: &str) -> MyEnvResult<PortOwnerKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "builtin_service" => Ok(PortOwnerKind::BuiltinService),
        "php_fpm_pool" => Ok(PortOwnerKind::PhpFpmPool),
        "php_xdebug_pool" => Ok(PortOwnerKind::PhpXdebugPool),
        "site_dev" => Ok(PortOwnerKind::SiteDev),
        "custom_module" => Ok(PortOwnerKind::CustomModule),
        "internal_daemon" => Ok(PortOwnerKind::InternalDaemon),
        other => Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Unknown owner_kind '{other}' in SQLite allocated_ports"),
        )),
    }
}

fn band_tag_to_str(tag: PortBandTag) -> &'static str {
    match tag {
        PortBandTag::Core => "core",
        PortBandTag::PhpFpm => "php_fpm",
        PortBandTag::PhpXdebug => "php_xdebug",
        PortBandTag::ReservedV2 => "reserved_v2",
    }
}

fn parse_band_tag_str(raw: &str) -> MyEnvResult<PortBandTag> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "core" => Ok(PortBandTag::Core),
        "php_fpm" => Ok(PortBandTag::PhpFpm),
        "php_xdebug" => Ok(PortBandTag::PhpXdebug),
        "reserved_v2" => Ok(PortBandTag::ReservedV2),
        other => Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Unknown band_tag '{other}' in SQLite allocated_ports"),
        )),
    }
}

fn infer_band_tag(owner_kind: PortOwnerKind, port: u16) -> PortBandTag {
    match owner_kind {
        PortOwnerKind::PhpFpmPool => PortBandTag::PhpFpm,
        PortOwnerKind::PhpXdebugPool => PortBandTag::PhpXdebug,
        _ if is_reserved_v2_port(port) => PortBandTag::ReservedV2,
        _ => PortBandTag::Core,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_defaults_allow_mysql_3306_and_mariadb_3307_in_parallel() {
        let reg = GlobalPortRegistry::with_v1_defaults();
        let mysql = reg.check_conflict(PORT_MYSQL, PortProtocol::Tcp).unwrap();
        let mariadb = reg.check_conflict(PORT_MARIADB, PortProtocol::Tcp).unwrap();
        assert_eq!(mysql.owner_id, "mysql");
        assert_eq!(mariadb.owner_id, "mariadb");
        assert_eq!(
            reg.check_conflict(PORT_POSTGRESQL, PortProtocol::Tcp)
                .unwrap()
                .owner_id,
            "postgresql"
        );
        assert_eq!(
            reg.check_conflict(PORT_MONGODB, PortProtocol::Tcp)
                .unwrap()
                .owner_id,
            "mongodb"
        );
        assert_eq!(
            reg.check_conflict(PORT_QDRANT_HTTP, PortProtocol::Tcp)
                .unwrap()
                .owner_id,
            "qdrant"
        );
        assert_eq!(
            reg.check_conflict(PORT_MCP_SERVER, PortProtocol::Tcp)
                .unwrap()
                .owner_id,
            "mcp_server"
        );
        assert_eq!(
            reg.check_conflict(PORT_MAILPIT_SMTP, PortProtocol::Tcp)
                .unwrap()
                .owner_id,
            "mailpit"
        );
        assert_eq!(
            reg.check_conflict(PORT_MAILPIT_UI, PortProtocol::Tcp)
                .unwrap()
                .owner_id,
            "mailpit"
        );
        assert_eq!(
            reg.check_conflict(PORT_DUMPS_TCP, PortProtocol::Tcp)
                .unwrap()
                .owner_id,
            "dumps_tcp"
        );
        assert_eq!(
            reg.check_conflict(PORT_DUMPS_HTTP, PortProtocol::Tcp)
                .unwrap()
                .owner_id,
            "dumps_http"
        );
    }

    #[test]
    fn rejects_conflicts_and_reserved_v2_bands() {
        let mut reg = GlobalPortRegistry::with_v1_defaults();

        // Conflict with existing MySQL :3306
        let conflict = reg
            .reserve(
                3306,
                PortProtocol::Tcp,
                PortOwnerKind::CustomModule,
                "my-custom-db",
                PortBandTag::Core,
                false,
            )
            .unwrap_err();
        assert_eq!(conflict.code, ErrorCode::ErrPortInUse);

        // Reserved v2.0 bands: 13300-13999, 23300-23999, 33300-33999
        for port in [
            13300, 13306, 13999, 23300, 23306, 23999, 33300, 33306, 33999,
        ] {
            assert!(is_reserved_v2_port(port));
            let err = reg
                .reserve(
                    port,
                    PortProtocol::Tcp,
                    PortOwnerKind::CustomModule,
                    "v2-collision-attempt",
                    PortBandTag::Core,
                    false,
                )
                .unwrap_err();
            assert_eq!(err.code, ErrorCode::ErrPortInUse);
        }
    }

    #[test]
    fn php_fastcgi_and_xdebug_dynamic_pool_allocator_is_idempotent_and_isolated() {
        let mut reg = GlobalPortRegistry::with_v1_defaults();

        let p84 = reg.allocate_php_fastcgi_port("8.4.5").unwrap();
        let p83 = reg.allocate_php_fastcgi_port("8.3.17").unwrap();
        let p84_again = reg.allocate_php_fastcgi_port("8.4.5").unwrap();
        assert_eq!(p84, 9500);
        assert_eq!(p83, 9501);
        assert_eq!(p84_again, 9500);

        let x84 = reg.allocate_php_xdebug_port("8.4.5").unwrap();
        let x83 = reg.allocate_php_xdebug_port("8.3.17").unwrap();
        assert_eq!(x84, 9600);
        assert_eq!(x83, 9601);

        // Non-PHP service cannot steal a port in 9500-9599 or 9600-9699
        let err_fpm = reg
            .reserve(
                9550,
                PortProtocol::Tcp,
                PortOwnerKind::CustomModule,
                "rogue-service",
                PortBandTag::Core,
                false,
            )
            .unwrap_err();
        assert_eq!(err_fpm.code, ErrorCode::ErrPortInUse);

        let err_xdebug = reg
            .reserve(
                9650,
                PortProtocol::Tcp,
                PortOwnerKind::SiteDev,
                "rogue-site",
                PortBandTag::Core,
                false,
            )
            .unwrap_err();
        assert_eq!(err_xdebug.code, ErrorCode::ErrPortInUse);
    }
}
