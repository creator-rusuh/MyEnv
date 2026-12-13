use crate::port_registry::{PORT_HTTP, PORT_HTTPS};
use crate::supervisor::ProcessSupervisor;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::paths::{
    guard_non_cloud_sync_dir, is_metadata_reparse_or_symlink, is_windows_reserved_device_name,
    validate_local_path_no_reparse,
};
use myenv_core::platform::NonShellCommand;
use myenv_core::ssl::SslManager;
use myenv_core::vhost::{
    detect_variables_used, remove_vhost_files, render_vhost_for_site, validate_proxy_target,
    validate_vhost_domain, validate_vhost_syntax, vhost_file_path, write_vhost_atomic,
    SiteVhostDocument, VhostEngine, VhostRenderContext, VhostRewritePreset,
};
use myenv_core::{new_uuid_v4, utc_now_rfc3339};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf, Prefix};

/// Frozen Phase 3 IPC enum matching `SiteType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteType {
    Php,
    Node,
    Static,
    Proxy,
    Parked,
}

impl SiteType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Php => "php",
            Self::Node => "node",
            Self::Static => "static",
            Self::Proxy => "proxy",
            Self::Parked => "parked",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "node" => Self::Node,
            "static" => Self::Static,
            "proxy" => Self::Proxy,
            "parked" => Self::Parked,
            _ => Self::Php,
        }
    }
}

/// Frozen Phase 3 IPC enum matching `SiteProcessKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteProcessKind {
    DevServer,
    QueueWorker,
    Reverb,
    CustomScript,
}

impl SiteProcessKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::DevServer => "dev_server",
            Self::QueueWorker => "queue_worker",
            Self::Reverb => "reverb",
            Self::CustomScript => "custom_script",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "dev_server" => Self::DevServer,
            "queue_worker" => Self::QueueWorker,
            "reverb" => Self::Reverb,
            _ => Self::CustomScript,
        }
    }
}

/// Frozen Phase 3 IPC enum matching `SiteProcessStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteProcessStatus {
    Stopped,
    Running,
    Error,
}

impl SiteProcessStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Running => "running",
            Self::Error => "error",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "running" => Self::Running,
            "error" => Self::Error,
            _ => Self::Stopped,
        }
    }
}

/// Frozen Phase 3 IPC enum matching `SiteProcessRecord.restartPolicy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestartPolicy {
    #[default]
    Never,
    OnFailure,
    Always,
}

impl RestartPolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Never => "never",
            Self::OnFailure => "on_failure",
            Self::Always => "always",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "on_failure" => Self::OnFailure,
            "always" => Self::Always,
            _ => Self::Never,
        }
    }
}

/// Frozen Phase 3 IPC enum matching `SiteDbChoice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SiteDbChoice {
    Mysql,
    Mariadb,
    Postgresql,
    Sqlite,
    None,
}

/// Frozen Phase 3 IPC DTO matching `SiteRecord`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteRecord {
    pub id: String,
    pub domain: String,
    pub root_path: String,
    pub doc_root: String,
    pub framework: String,
    pub site_type: SiteType,
    pub php_version: Option<String>,
    pub node_version: Option<String>,
    pub dev_executable: Option<String>,
    pub dev_args: Vec<String>,
    pub dev_port: Option<u16>,
    pub proxy_target: Option<String>,
    pub http_port: u16,
    pub https_port: u16,
    pub ssl_enabled: bool,
    pub auto_prepend_dumps: bool,
    pub enabled: bool,
    pub is_favorite: bool,
    pub parked_from_dir: Option<String>,
    pub git_branch: Option<String>,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
    pub active_process_count: usize,
    pub created_at: String,
    pub updated_at: String,
}

/// Frozen Phase 3 IPC DTO matching `CreateSiteRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSiteRequest {
    pub domain: String,
    pub root_path: String,
    #[serde(default)]
    pub doc_root: Option<String>,
    pub framework: String,
    pub site_type: SiteType,
    #[serde(default)]
    pub php_version: Option<String>,
    #[serde(default)]
    pub node_version: Option<String>,
    #[serde(default)]
    pub dev_executable: Option<String>,
    #[serde(default)]
    pub dev_args: Vec<String>,
    #[serde(default)]
    pub dev_port: Option<u16>,
    #[serde(default)]
    pub proxy_target: Option<String>,
    pub ssl_enabled: bool,
    #[serde(default)]
    pub db_engine: Option<SiteDbChoice>,
    #[serde(default)]
    pub create_database_name: Option<String>,
    #[serde(default)]
    pub scaffold_files: Option<bool>,
}

/// Deserializes an explicit JSON field (including `null`) as `Some(value)` so omitted JSON fields
/// deserialize as `None` (leave unchanged) while explicit `null` deserializes as `Some(None)` (clear).
fn deserialize_some<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

/// Frozen Phase 3 IPC DTO matching `UpdateSiteRequest`.
///
/// Nullable fields (`php_version`, `node_version`, `dev_executable`, `dev_port`, `proxy_target`)
/// use `Option<Option<T>>` so omitted keys remain unchanged (`None`) while explicit JSON `null`
/// clears the persisted column back to SQL `NULL` (`Some(None)`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateSiteRequest {
    pub id: String,
    pub domain: Option<String>,
    pub doc_root: Option<String>,
    pub framework: Option<String>,
    pub site_type: Option<SiteType>,
    #[serde(
        default,
        deserialize_with = "deserialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub php_version: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub node_version: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub dev_executable: Option<Option<String>>,
    pub dev_args: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "deserialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub dev_port: Option<Option<u16>>,
    #[serde(
        default,
        deserialize_with = "deserialize_some",
        skip_serializing_if = "Option::is_none"
    )]
    pub proxy_target: Option<Option<String>>,
    pub ssl_enabled: Option<bool>,
    pub auto_prepend_dumps: Option<bool>,
    pub enabled: Option<bool>,
    pub is_favorite: Option<bool>,
}

/// Frozen Phase 3 IPC DTO matching `SiteProvisionResult`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteProvisionResult {
    pub site: SiteRecord,
    pub vhost_path: String,
    pub vhost_engine: VhostEngine,
    pub cert_issued: bool,
    pub hosts_pending_elevation: bool,
    pub warnings: Vec<String>,
}

/// Frozen Phase 3 IPC DTO matching `ParkDirResult`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParkDirResult {
    pub directory: String,
    pub discovered_count: usize,
    pub added_sites: Vec<SiteRecord>,
    pub skipped_existing_domains: Vec<String>,
}

/// Frozen Phase 3 IPC DTO matching `SiteProcessRecord`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteProcessRecord {
    pub id: String,
    pub site_id: String,
    pub kind: SiteProcessKind,
    pub name: String,
    pub executable: String,
    pub args: Vec<String>,
    pub auto_start: bool,
    pub restart_policy: RestartPolicy,
    pub pid: Option<u32>,
    pub status: SiteProcessStatus,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
    pub last_started_at: Option<String>,
}

/// Frozen Phase 3 IPC DTO matching `UpsertSiteProcessRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertSiteProcessRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub site_id: String,
    pub kind: SiteProcessKind,
    pub name: String,
    pub executable: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub auto_start: bool,
    pub restart_policy: RestartPolicy,
}

/// Frozen Phase 3 IPC DTO matching `GitFileStatus`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitFileStatus {
    pub path: String,
    pub index_status: String,
    pub worktree_status: String,
    pub staged: bool,
}

/// Frozen Phase 3 IPC DTO matching `GitStatusReport`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitStatusReport {
    pub site_id: String,
    pub is_git_repo: bool,
    pub git_binary_found: bool,
    pub branch: String,
    pub ahead: usize,
    pub behind: usize,
    pub clean: bool,
    pub files: Vec<GitFileStatus>,
    pub branches: Vec<String>,
    pub last_commit_summary: Option<String>,
}

/// Stateless backend orchestrator for Sites CRUD, Folder Park, VHost rendering, non-shell
/// per-site process supervision, and safe non-shell Git operations.
#[derive(Debug, Default, Clone, Copy)]
pub struct SiteOrchestrator;

impl SiteOrchestrator {
    pub fn supervised_process_id(site_id: &str, process_id: &str) -> String {
        format!("site:{site_id}:proc:{process_id}")
    }

    /// Lists all registered sites enriched with live supervisor telemetry and `.git/HEAD` branch.
    pub fn list_sites(
        conn: &Connection,
        supervisor: Option<&mut ProcessSupervisor>,
    ) -> MyEnvResult<Vec<SiteRecord>> {
        let live_procs = supervisor
            .map(ProcessSupervisor::list_processes)
            .unwrap_or_default();

        let mut stmt = conn
            .prepare(
                "SELECT id, domain, root_path, doc_root, framework, site_type,
                        php_version, node_version, dev_executable, dev_args_json,
                        dev_port, proxy_target, http_port, https_port, ssl_enabled,
                        auto_prepend_dumps, enabled, is_favorite, parked_from_dir,
                        created_at, updated_at
                 FROM sites
                 ORDER BY is_favorite DESC, domain ASC",
            )
            .map_err(|e| MyEnvError::internal(format!("Failed preparing list_sites query: {e}")))?;

        let rows = stmt
            .query_map([], map_site_row)
            .map_err(|e| MyEnvError::internal(format!("Failed querying sites: {e}")))?;

        let mut sites = Vec::new();
        for row in rows {
            let mut site =
                row.map_err(|e| MyEnvError::internal(format!("Failed decoding site row: {e}")))?;
            enrich_site_runtime(&mut site, &live_procs);
            sites.push(site);
        }
        Ok(sites)
    }

    /// Fetches a single site by `site_id`, returning `ErrVhostInvalid` if not found.
    pub fn get_site(
        conn: &Connection,
        site_id: &str,
        supervisor: Option<&mut ProcessSupervisor>,
    ) -> MyEnvResult<SiteRecord> {
        let mut site = conn
            .query_row(
                "SELECT id, domain, root_path, doc_root, framework, site_type,
                        php_version, node_version, dev_executable, dev_args_json,
                        dev_port, proxy_target, http_port, https_port, ssl_enabled,
                        auto_prepend_dumps, enabled, is_favorite, parked_from_dir,
                        created_at, updated_at
                 FROM sites
                 WHERE id = ?1",
                params![site_id],
                map_site_row,
            )
            .optional()
            .map_err(|e| MyEnvError::internal(format!("Failed querying site '{site_id}': {e}")))?
            .ok_or_else(|| {
                MyEnvError::new(
                    ErrorCode::ErrVhostInvalid,
                    format!("Site '{site_id}' was not found"),
                )
            })?;

        let live_procs = supervisor
            .map(ProcessSupervisor::list_processes)
            .unwrap_or_default();
        enrich_site_runtime(&mut site, &live_procs);
        Ok(site)
    }

    /// Creates a new site, optionally scaffolds starter files, issues SAN TLS cert if enabled,
    /// renders and writes the VHost atomically, and persists the record in SQLite `sites`.
    pub fn create_site(
        conn: &Connection,
        data_dir: &Path,
        ssl_manager: &SslManager,
        vhost_engine: VhostEngine,
        req: &CreateSiteRequest,
    ) -> MyEnvResult<SiteProvisionResult> {
        let domain = req.domain.trim().to_ascii_lowercase();
        validate_vhost_domain(&domain)?;

        // Check domain uniqueness explicitly for a clean structured error
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sites WHERE LOWER(domain) = LOWER(?1)",
                params![&domain],
                |row| row.get(0),
            )
            .map_err(|e| MyEnvError::internal(format!("Failed checking domain uniqueness: {e}")))?;
        if exists > 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("A site with domain '{domain}' already exists"),
            ));
        }

        let root_path = PathBuf::from(req.root_path.trim());
        validate_local_path_no_reparse(&root_path)?;
        guard_non_cloud_sync_dir(&root_path)?;

        let doc_root = match req
            .doc_root
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(explicit) => PathBuf::from(explicit),
            None => detect_default_doc_root(&root_path, &req.framework),
        };
        validate_local_path_no_reparse(&doc_root)?;
        guard_non_cloud_sync_dir(&doc_root)?;
        ensure_doc_root_inside_root_path(&root_path, &doc_root)?;

        let normalized_php = req
            .php_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let normalized_node = req
            .node_version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let normalized_exe = req
            .dev_executable
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let normalized_proxy = req
            .proxy_target
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        if let Some(ref target) = normalized_proxy {
            validate_proxy_target(target)?;
        }

        if let Some(ref exe) = normalized_exe {
            let _ = NonShellCommand::new(exe)?.args(req.dev_args.iter().cloned())?;
        }

        if req.scaffold_files == Some(true) {
            fs::create_dir_all(&doc_root)?;
            if req.site_type == SiteType::Php || req.framework.eq_ignore_ascii_case("laravel") {
                let index_php = doc_root.join("index.php");
                if !index_php.exists() {
                    fs::write(
                        &index_php,
                        format!("<?php\necho 'MyEnv site ready: {domain}';\n"),
                    )?;
                }
            } else {
                let index_html = doc_root.join("index.html");
                if !index_html.exists() {
                    fs::write(
                        &index_html,
                        format!("<!doctype html><html><body><h1>{domain}</h1></body></html>\n"),
                    )?;
                }
            }
        }

        let site_id = format!("site-{}", &new_uuid_v4().to_string()[..12]);
        let now = utc_now_rfc3339();
        let dev_args_json = serde_json::to_string(&req.dev_args)?;
        let framework = if req.framework.trim().is_empty() {
            detect_framework(&root_path)
        } else {
            req.framework.trim().to_ascii_lowercase()
        };

        let sp = SqliteSavepointGuard::begin(conn, "create_site")?;
        conn.execute(
            "INSERT INTO sites (
                id, domain, root_path, doc_root, framework, site_type,
                php_version, node_version, dev_executable, dev_args_json,
                dev_port, proxy_target, http_port, https_port, ssl_enabled,
                auto_prepend_dumps, enabled, is_favorite, parked_from_dir,
                created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 0, 1, 0, NULL, ?16, ?17)",
            params![
                &site_id,
                &domain,
                root_path.to_string_lossy().as_ref(),
                doc_root.to_string_lossy().as_ref(),
                &framework,
                req.site_type.as_str(),
                normalized_php.as_deref(),
                normalized_node.as_deref(),
                normalized_exe.as_deref(),
                &dev_args_json,
                req.dev_port.map(i64::from),
                normalized_proxy.as_deref(),
                i64::from(PORT_HTTP),
                i64::from(PORT_HTTPS),
                i64::from(req.ssl_enabled),
                &now,
                &now,
            ],
        )
        .map_err(|e| MyEnvError::internal(format!("Failed inserting site '{domain}': {e}")))?;

        let site = Self::get_site(conn, &site_id, None)?;
        let prov = Self::provision_site_artifacts(data_dir, ssl_manager, vhost_engine, site)?;
        sp.commit()?;
        Ok(prov)
    }

    /// Updates an existing site's metadata, validates non-shell dev executables, regenerates
    /// TLS certificate / VHost when needed inside a SQLite `SAVEPOINT`, and returns the updated
    /// [`SiteProvisionResult`].
    pub fn update_site(
        conn: &Connection,
        data_dir: &Path,
        ssl_manager: &SslManager,
        vhost_engine: VhostEngine,
        req: &UpdateSiteRequest,
    ) -> MyEnvResult<SiteProvisionResult> {
        let mut current = Self::get_site(conn, &req.id, None)?;

        if let Some(new_domain) = &req.domain {
            let clean = new_domain.trim().to_ascii_lowercase();
            validate_vhost_domain(&clean)?;
            if clean != current.domain {
                let conflict: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM sites WHERE LOWER(domain) = LOWER(?1) AND id != ?2",
                        params![&clean, &current.id],
                        |row| row.get(0),
                    )
                    .map_err(|e| {
                        MyEnvError::internal(format!("Failed checking domain conflict: {e}"))
                    })?;
                if conflict > 0 {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrVhostInvalid,
                        format!("Domain '{clean}' is already used by another site"),
                    ));
                }
                current.domain = clean;
            }
        }

        if let Some(new_doc_root) = &req.doc_root {
            let path = PathBuf::from(new_doc_root.trim());
            validate_local_path_no_reparse(&path)?;
            guard_non_cloud_sync_dir(&path)?;
            ensure_doc_root_inside_root_path(Path::new(&current.root_path), &path)?;
            current.doc_root = path.to_string_lossy().into_owned();
        }
        if let Some(fw) = &req.framework {
            if !fw.trim().is_empty() {
                current.framework = fw.trim().to_ascii_lowercase();
            }
        }
        if let Some(st) = req.site_type {
            current.site_type = st;
        }
        if let Some(ref next_php) = req.php_version {
            current.php_version = next_php
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        if let Some(ref next_node) = req.node_version {
            current.node_version = next_node
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
        }
        if let Some(new_args) = &req.dev_args {
            current.dev_args = new_args.clone();
        }
        if let Some(ref next_exe_opt) = req.dev_executable {
            let next_exe = next_exe_opt
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            if let Some(ref exe) = next_exe {
                let _ = NonShellCommand::new(exe)?.args(current.dev_args.iter().cloned())?;
            }
            current.dev_executable = next_exe;
        } else if let Some(ref existing_exe) = current.dev_executable {
            if req.dev_args.is_some() {
                let _ =
                    NonShellCommand::new(existing_exe)?.args(current.dev_args.iter().cloned())?;
            }
        }
        if let Some(next_port) = req.dev_port {
            current.dev_port = next_port;
        }
        if let Some(ref next_proxy) = req.proxy_target {
            let cleaned = next_proxy
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            if let Some(ref target) = cleaned {
                validate_proxy_target(target)?;
            }
            current.proxy_target = cleaned;
        } else if let Some(ref existing_proxy) = current.proxy_target {
            validate_proxy_target(existing_proxy.trim())?;
        }
        if let Some(ssl) = req.ssl_enabled {
            current.ssl_enabled = ssl;
        }
        if let Some(dumps) = req.auto_prepend_dumps {
            current.auto_prepend_dumps = dumps;
        }
        if let Some(en) = req.enabled {
            current.enabled = en;
        }
        if let Some(fav) = req.is_favorite {
            current.is_favorite = fav;
        }

        let now = utc_now_rfc3339();
        let dev_args_json = serde_json::to_string(&current.dev_args)?;

        let sp = SqliteSavepointGuard::begin(conn, "update_site")?;
        conn.execute(
            "UPDATE sites
             SET domain = ?1, doc_root = ?2, framework = ?3, site_type = ?4,
                 php_version = ?5, node_version = ?6, dev_executable = ?7,
                 dev_args_json = ?8, dev_port = ?9, proxy_target = ?10,
                 ssl_enabled = ?11, auto_prepend_dumps = ?12, enabled = ?13,
                 is_favorite = ?14, updated_at = ?15
             WHERE id = ?16",
            params![
                &current.domain,
                &current.doc_root,
                &current.framework,
                current.site_type.as_str(),
                current.php_version.as_deref(),
                current.node_version.as_deref(),
                current.dev_executable.as_deref(),
                &dev_args_json,
                current.dev_port.map(i64::from),
                current.proxy_target.as_deref(),
                i64::from(current.ssl_enabled),
                i64::from(current.auto_prepend_dumps),
                i64::from(current.enabled),
                i64::from(current.is_favorite),
                &now,
                &current.id,
            ],
        )
        .map_err(|e| MyEnvError::internal(format!("Failed updating site '{}': {e}", current.id)))?;

        current.updated_at = now;
        let prov = Self::provision_site_artifacts(data_dir, ssl_manager, vhost_engine, current)?;
        sp.commit()?;
        Ok(prov)
    }

    /// Stops all supervised processes for `site_id`, removes rendered VHosts, and deletes the site.
    pub fn delete_site(
        conn: &Connection,
        data_dir: &Path,
        supervisor: &mut ProcessSupervisor,
        site_id: &str,
    ) -> MyEnvResult<bool> {
        let prefix = format!("site:{site_id}:");
        let running_ids: Vec<String> = supervisor
            .list_processes()
            .into_iter()
            .filter(|p| p.id.starts_with(&prefix))
            .map(|p| p.id)
            .collect();
        for sup_id in running_ids {
            let _ = supervisor.stop_managed(&sup_id);
        }

        let _ = remove_vhost_files(data_dir, site_id);

        let affected = conn
            .execute("DELETE FROM sites WHERE id = ?1", params![site_id])
            .map_err(|e| MyEnvError::internal(format!("Failed deleting site '{site_id}': {e}")))?;
        Ok(affected > 0)
    }

    /// Scans `directory` for immediate project subdirectories and registers them as `parked`
    /// `.<tld>` sites without duplicating existing domains. Rejects cloud-sync, reparse, and
    /// traversal paths upfront.
    pub fn park_dir(
        conn: &Connection,
        data_dir: &Path,
        ssl_manager: &SslManager,
        vhost_engine: VhostEngine,
        tld: &str,
        directory: &Path,
    ) -> MyEnvResult<ParkDirResult> {
        validate_local_path_no_reparse(directory)?;
        guard_non_cloud_sync_dir(directory)?;

        let dir_meta = fs::symlink_metadata(directory).map_err(|e| {
            MyEnvError::from_io(
                format!("Failed inspecting park directory '{}'", directory.display()),
                e,
            )
        })?;
        if is_metadata_reparse_or_symlink(&dir_meta) || !dir_meta.is_dir() {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Park target '{}' must be a direct non-reparse local directory",
                    directory.display()
                ),
            ));
        }

        let clean_tld = tld.trim().trim_start_matches('.').to_ascii_lowercase();
        let effective_tld = if clean_tld.is_empty() {
            "test"
        } else {
            &clean_tld
        };

        let mut existing_domains: HashSet<String> = HashSet::new();
        {
            let mut stmt = conn
                .prepare("SELECT LOWER(domain) FROM sites")
                .map_err(|e| MyEnvError::internal(format!("Failed listing domains: {e}")))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|e| MyEnvError::internal(format!("Failed querying domains: {e}")))?;
            for r in rows.flatten() {
                existing_domains.insert(r);
            }
        }

        let mut child_dirs: Vec<(String, PathBuf)> = Vec::new();
        for entry in fs::read_dir(directory)? {
            let Ok(entry) = entry else { continue };
            let path = entry.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            if is_metadata_reparse_or_symlink(&meta) || !meta.is_dir() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.')
                || name.eq_ignore_ascii_case("node_modules")
                || name.eq_ignore_ascii_case("vendor")
                || is_windows_reserved_device_name(name)
            {
                continue;
            }
            child_dirs.push((name.to_string(), path));
        }
        child_dirs.sort_by_key(|a| a.0.to_ascii_lowercase());

        let discovered_count = child_dirs.len();
        let mut added_sites = Vec::new();
        let mut skipped_existing_domains = Vec::new();
        let parked_dir_str = directory.to_string_lossy().into_owned();

        for (folder_name, folder_path) in child_dirs {
            let slug = slugify_folder_for_domain(&folder_name);
            if slug.is_empty() || is_windows_reserved_device_name(&slug) {
                continue;
            }
            let domain = format!("{slug}.{effective_tld}");
            if validate_vhost_domain(&domain).is_err() {
                continue;
            }

            if !existing_domains.insert(domain.clone()) {
                skipped_existing_domains.push(domain);
                continue;
            }

            guard_non_cloud_sync_dir(&folder_path)?;
            validate_local_path_no_reparse(&folder_path)?;
            let framework = detect_framework(&folder_path);
            let doc_root = detect_default_doc_root(&folder_path, &framework);
            guard_non_cloud_sync_dir(&doc_root)?;
            validate_local_path_no_reparse(&doc_root)?;
            ensure_doc_root_inside_root_path(&folder_path, &doc_root)?;

            let site_id = format!("site-{}", &new_uuid_v4().to_string()[..12]);
            let now = utc_now_rfc3339();

            let sp = SqliteSavepointGuard::begin(conn, "park_site")?;
            conn.execute(
                "INSERT INTO sites (
                    id, domain, root_path, doc_root, framework, site_type,
                    php_version, node_version, dev_executable, dev_args_json,
                    dev_port, proxy_target, http_port, https_port, ssl_enabled,
                    auto_prepend_dumps, enabled, is_favorite, parked_from_dir,
                    created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, 'parked', NULL, NULL, NULL, '[]', NULL, NULL, ?6, ?7, 1, 0, 1, 0, ?8, ?9, ?10)",
                params![
                    &site_id,
                    &domain,
                    folder_path.to_string_lossy().as_ref(),
                    doc_root.to_string_lossy().as_ref(),
                    &framework,
                    i64::from(PORT_HTTP),
                    i64::from(PORT_HTTPS),
                    &parked_dir_str,
                    &now,
                    &now,
                ],
            )
            .map_err(|e| MyEnvError::internal(format!("Failed inserting parked site '{domain}': {e}")))?;

            let site = Self::get_site(conn, &site_id, None)?;
            let prov = Self::provision_site_artifacts(data_dir, ssl_manager, vhost_engine, site)?;
            sp.commit()?;
            added_sites.push(prov.site);
        }

        Ok(ParkDirResult {
            directory: parked_dir_str,
            discovered_count,
            added_sites,
            skipped_existing_domains,
        })
    }

    /// Removes all parked sites previously registered from `directory`, returning removed count.
    pub fn unpark_dir(
        conn: &Connection,
        data_dir: &Path,
        supervisor: &mut ProcessSupervisor,
        directory: &Path,
    ) -> MyEnvResult<usize> {
        let target_norm = normalize_dir_key(directory);
        let mut site_ids = Vec::new();
        {
            let mut stmt = conn
                .prepare("SELECT id, parked_from_dir FROM sites WHERE parked_from_dir IS NOT NULL")
                .map_err(|e| MyEnvError::internal(format!("Failed querying parked sites: {e}")))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| MyEnvError::internal(format!("Failed scanning parked sites: {e}")))?;
            for row in rows.flatten() {
                if normalize_dir_key(Path::new(&row.1)) == target_norm {
                    site_ids.push(row.0);
                }
            }
        }

        let mut removed = 0usize;
        for id in site_ids {
            if Self::delete_site(conn, data_dir, supervisor, &id)? {
                removed += 1;
            }
        }
        Ok(removed)
    }

    // -----------------------------------------------------------------------
    // Per-Site Background Processes (`site_processes`) — Strictly Non-Shell
    // -----------------------------------------------------------------------

    /// Lists all configured background processes for `site_id` enriched with live metrics.
    pub fn list_processes(
        conn: &Connection,
        supervisor: Option<&mut ProcessSupervisor>,
        site_id: &str,
    ) -> MyEnvResult<Vec<SiteProcessRecord>> {
        let live_procs = supervisor
            .map(ProcessSupervisor::list_processes)
            .unwrap_or_default();

        let mut stmt = conn
            .prepare(
                "SELECT id, site_id, kind, name, executable, args_json,
                        auto_start, restart_policy, pid, status, last_started_at
                 FROM site_processes
                 WHERE site_id = ?1
                 ORDER BY name ASC",
            )
            .map_err(|e| MyEnvError::internal(format!("Failed preparing list_processes: {e}")))?;

        let rows = stmt
            .query_map(params![site_id], map_process_row)
            .map_err(|e| MyEnvError::internal(format!("Failed querying site_processes: {e}")))?;

        let mut records = Vec::new();
        for row in rows {
            let mut proc_rec = row
                .map_err(|e| MyEnvError::internal(format!("Failed decoding site_process: {e}")))?;
            let sup_id = Self::supervised_process_id(&proc_rec.site_id, &proc_rec.id);
            if let Some(live) = live_procs.iter().find(|p| p.id == sup_id && p.running) {
                proc_rec.pid = Some(live.pid);
                proc_rec.status = SiteProcessStatus::Running;
                proc_rec.memory_bytes = live.memory_bytes;
                proc_rec.cpu_percent = live.cpu_percent;
            } else if proc_rec.status == SiteProcessStatus::Running {
                proc_rec.status = SiteProcessStatus::Stopped;
                proc_rec.pid = None;
            }
            records.push(proc_rec);
        }
        Ok(records)
    }

    /// Creates or updates a per-site background worker after strictly enforcing `NonShellCommand`
    /// (blocking `cmd.exe`, `powershell`, `.bat`, and shell metacharacters with
    /// [`ErrorCode::ErrShellInvocationForbidden`]).
    pub fn upsert_process(
        conn: &Connection,
        req: &UpsertSiteProcessRequest,
    ) -> MyEnvResult<SiteProcessRecord> {
        if req.name.trim().is_empty() {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Site process name cannot be empty",
            ));
        }

        // Strict non-shell CreateProcessW validation upfront
        let _ = NonShellCommand::new(&req.executable)?.args(req.args.iter().cloned())?;

        // Ensure parent site exists
        let _ = Self::get_site(conn, &req.site_id, None)?;

        let id = req
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("proc-{}", &new_uuid_v4().to_string()[..12]));
        let args_json = serde_json::to_string(&req.args)?;

        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM site_processes WHERE id = ?1 AND site_id = ?2",
                params![&id, &req.site_id],
                |r| r.get(0),
            )
            .map_err(|e| MyEnvError::internal(format!("Failed checking site_process: {e}")))?;

        if exists > 0 {
            conn.execute(
                "UPDATE site_processes
                 SET kind = ?1, name = ?2, executable = ?3, args_json = ?4,
                     auto_start = ?5, restart_policy = ?6
                 WHERE id = ?7 AND site_id = ?8",
                params![
                    req.kind.as_str(),
                    req.name.trim(),
                    &req.executable,
                    &args_json,
                    i64::from(req.auto_start),
                    req.restart_policy.as_str(),
                    &id,
                    &req.site_id,
                ],
            )
            .map_err(|e| MyEnvError::internal(format!("Failed updating site_process: {e}")))?;
        } else {
            conn.execute(
                "INSERT INTO site_processes (
                    id, site_id, kind, name, executable, args_json,
                    auto_start, restart_policy, pid, status, last_started_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, 'stopped', NULL)",
                params![
                    &id,
                    &req.site_id,
                    req.kind.as_str(),
                    req.name.trim(),
                    &req.executable,
                    &args_json,
                    i64::from(req.auto_start),
                    req.restart_policy.as_str(),
                ],
            )
            .map_err(|e| MyEnvError::internal(format!("Failed inserting site_process: {e}")))?;
        }

        Self::get_process(conn, &req.site_id, &id)
    }

    /// Controls a per-site background worker (`"start" | "stop" | "restart" | "delete"`) strictly
    /// via `ProcessSupervisor` (Windows Job Object + `NonShellCommand`).
    pub fn control_process(
        conn: &Connection,
        supervisor: &mut ProcessSupervisor,
        site_id: &str,
        process_id: &str,
        action: &str,
    ) -> MyEnvResult<SiteProcessRecord> {
        let site = Self::get_site(conn, site_id, None)?;
        let mut proc_rec = Self::get_process(conn, site_id, process_id)?;
        let sup_id = Self::supervised_process_id(site_id, process_id);

        match action.trim().to_ascii_lowercase().as_str() {
            "start" => {
                let cmd = NonShellCommand::new(&proc_rec.executable)?
                    .args(proc_rec.args.iter().cloned())?
                    .current_dir(&site.root_path);
                let info = supervisor.spawn_managed(&sup_id, &cmd)?;
                let now = utc_now_rfc3339();
                conn.execute(
                    "UPDATE site_processes SET pid = ?1, status = 'running', last_started_at = ?2 WHERE id = ?3",
                    params![i64::from(info.pid), &now, process_id],
                )
                .map_err(|e| MyEnvError::internal(format!("Failed updating process state: {e}")))?;
                proc_rec.pid = Some(info.pid);
                proc_rec.status = SiteProcessStatus::Running;
                proc_rec.memory_bytes = info.memory_bytes;
                proc_rec.cpu_percent = info.cpu_percent;
                proc_rec.last_started_at = Some(now);
                Ok(proc_rec)
            }
            "stop" => {
                let _ = supervisor.stop_managed(&sup_id);
                conn.execute(
                    "UPDATE site_processes SET pid = NULL, status = 'stopped' WHERE id = ?1",
                    params![process_id],
                )
                .map_err(|e| MyEnvError::internal(format!("Failed updating process state: {e}")))?;
                proc_rec.pid = None;
                proc_rec.status = SiteProcessStatus::Stopped;
                proc_rec.memory_bytes = 0;
                proc_rec.cpu_percent = 0.0;
                Ok(proc_rec)
            }
            "restart" => {
                let _ = Self::control_process(conn, supervisor, site_id, process_id, "stop")?;
                Self::control_process(conn, supervisor, site_id, process_id, "start")
            }
            "delete" => {
                let _ = supervisor.stop_managed(&sup_id);
                conn.execute(
                    "DELETE FROM site_processes WHERE id = ?1 AND site_id = ?2",
                    params![process_id, site_id],
                )
                .map_err(|e| MyEnvError::internal(format!("Failed deleting site_process: {e}")))?;
                proc_rec.pid = None;
                proc_rec.status = SiteProcessStatus::Stopped;
                proc_rec.memory_bytes = 0;
                proc_rec.cpu_percent = 0.0;
                Ok(proc_rec)
            }
            other => Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Unsupported site process action '{other}'; expected start, stop, restart, or delete"),
            )),
        }
    }

    // -----------------------------------------------------------------------
    // VHost Document Retrieval & Custom Template Persistence
    // -----------------------------------------------------------------------

    /// Reads the active VHost file from disk or synthesizes a fresh hardened loopback-only VHost
    /// preview when `preset` or `ipv6_enabled` is explicitly provided (without writing to disk).
    pub fn get_site_vhost(
        conn: &Connection,
        data_dir: &Path,
        site_id: &str,
        engine: VhostEngine,
        preset: Option<VhostRewritePreset>,
        ipv6_enabled: Option<bool>,
    ) -> MyEnvResult<SiteVhostDocument> {
        let site = Self::get_site(conn, site_id, None)?;
        let path = vhost_file_path(data_dir, engine, &site.id)?;

        // When caller requests a preset or IPv6 preview override, render a fresh loopback-only
        // VHost directly from Rust's canonical template without mutating disk.
        if preset.is_some() || ipv6_enabled.is_some() {
            let effective_ipv6 = match ipv6_enabled {
                Some(flag) => flag,
                None => {
                    if path.is_file() && validate_local_path_no_reparse(&path).is_ok() {
                        fs::read_to_string(&path)
                            .map(|c| c.contains("::1"))
                            .unwrap_or(false)
                    } else {
                        false
                    }
                }
            };
            let ctx = build_vhost_context(data_dir, &site, preset, effective_ipv6);
            return render_vhost_for_site(data_dir, engine, &ctx);
        }

        let ctx = build_vhost_context(data_dir, &site, None, false);

        if path.is_file() {
            validate_local_path_no_reparse(&path)?;
            let content = fs::read_to_string(&path)?;
            let (syntax_valid, syntax_message) = validate_vhost_syntax(engine, &content);
            let disk_ipv6_enabled = content.contains("::1");
            return Ok(SiteVhostDocument {
                site_id: site.id,
                domain: site.domain,
                engine,
                vhost_path: path.to_string_lossy().into_owned(),
                content,
                preset: ctx.preset,
                ipv6_enabled: disk_ipv6_enabled,
                syntax_valid,
                syntax_message,
                variables_used: detect_variables_used(engine.default_template()),
            });
        }

        render_vhost_for_site(data_dir, engine, &ctx)
    }

    /// Validates and atomically saves custom VHost content (or regenerates from template when
    /// `content` is empty AND `preset`/`ipv6_enabled` is provided) for `site_id`.
    pub fn save_site_vhost_template(
        conn: &Connection,
        data_dir: &Path,
        site_id: &str,
        engine: VhostEngine,
        content: &str,
        preset: Option<VhostRewritePreset>,
        ipv6_enabled: Option<bool>,
    ) -> MyEnvResult<SiteVhostDocument> {
        let site = Self::get_site(conn, site_id, None)?;
        let effective_ipv6 = ipv6_enabled.unwrap_or_else(|| content.contains("::1"));
        let ctx = build_vhost_context(data_dir, &site, preset, effective_ipv6);

        let final_content = if content.trim().is_empty() {
            if preset.is_none() && ipv6_enabled.is_none() {
                return Err(MyEnvError::new(
                    ErrorCode::ErrVhostInvalid,
                    "VHost configuration content cannot be empty unless regenerating from a preset or IPv6 setting",
                ));
            }
            render_vhost_for_site(data_dir, engine, &ctx)?.content
        } else {
            content.to_string()
        };

        let (syntax_valid, syntax_message) = validate_vhost_syntax(engine, &final_content);
        if !syntax_valid {
            return Err(MyEnvError::new(ErrorCode::ErrVhostInvalid, syntax_message));
        }

        let written_path = write_vhost_atomic(data_dir, engine, &site.id, &final_content)?;
        Ok(SiteVhostDocument {
            site_id: site.id,
            domain: site.domain,
            engine,
            vhost_path: written_path.to_string_lossy().into_owned(),
            content: final_content,
            preset: ctx.preset,
            ipv6_enabled: effective_ipv6,
            syntax_valid,
            syntax_message,
            variables_used: detect_variables_used(engine.default_template()),
        })
    }

    // -----------------------------------------------------------------------
    // Per-Site Non-Shell Git Operations (`10B`)
    // -----------------------------------------------------------------------

    /// Locates `<DataDir>\tools\git-gh\cmd\git.exe` first, then falls back to `git.exe` on `PATH`,
    /// enforcing reparse-point validation on BOTH portable and PATH candidates.
    pub fn locate_git_binary(data_dir: &Path) -> Option<PathBuf> {
        let portable = data_dir
            .join("tools")
            .join("git-gh")
            .join("cmd")
            .join("git.exe");
        if portable.is_file() && validate_local_path_no_reparse(&portable).is_ok() {
            return Some(portable);
        }
        let path_var = std::env::var_os("PATH")?;
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("git.exe");
            if candidate.is_file() && validate_local_path_no_reparse(&candidate).is_ok() {
                return Some(candidate);
            }
        }
        None
    }

    /// Inspects Git working tree status for an already-resolved `(site_id, root)` without holding
    /// a SQLite connection lock.
    pub fn git_status_for_root(
        data_dir: &Path,
        site_id: &str,
        root: &Path,
    ) -> MyEnvResult<GitStatusReport> {
        validate_local_path_no_reparse(root)?;
        let git_dir = root.join(".git");
        validate_local_path_no_reparse(&git_dir)?;

        let git_bin = Self::locate_git_binary(data_dir);
        let is_git_repo = git_dir.exists();
        if !is_git_repo {
            return Ok(GitStatusReport {
                site_id: site_id.to_string(),
                is_git_repo: false,
                git_binary_found: git_bin.is_some(),
                branch: String::new(),
                ahead: 0,
                behind: 0,
                clean: true,
                files: Vec::new(),
                branches: Vec::new(),
                last_commit_summary: None,
            });
        }

        let Some(git_exe) = git_bin else {
            return Ok(GitStatusReport {
                site_id: site_id.to_string(),
                is_git_repo: true,
                git_binary_found: false,
                branch: read_git_head_branch(root).unwrap_or_default(),
                ahead: 0,
                behind: 0,
                clean: true,
                files: Vec::new(),
                branches: Vec::new(),
                last_commit_summary: None,
            });
        };

        let status_out = run_git_checked(&git_exe, root, &["status", "--porcelain=v1", "-b"])?;
        let (branch, ahead, behind, files) = parse_git_porcelain_status(&status_out);

        let branches_raw =
            run_git_allow_err(&git_exe, root, &["branch", "--format=%(refname:short)"]);
        let branches: Vec<String> = branches_raw
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();

        let last_commit_summary =
            run_git_allow_err(&git_exe, root, &["log", "-1", "--pretty=%h %s"])
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

        let clean = files.is_empty();
        Ok(GitStatusReport {
            site_id: site_id.to_string(),
            is_git_repo: true,
            git_binary_found: true,
            branch,
            ahead,
            behind,
            clean,
            files,
            branches,
            last_commit_summary,
        })
    }

    /// Inspects Git working tree status, branch list, ahead/behind counts, and last commit summary
    /// using direct non-shell `git -C <root>` argv invocation.
    pub fn git_status(
        conn: &Connection,
        data_dir: &Path,
        site_id: &str,
    ) -> MyEnvResult<GitStatusReport> {
        let site = Self::get_site(conn, site_id, None)?;
        Self::git_status_for_root(data_dir, &site.id, Path::new(&site.root_path))
    }

    /// Stages or unstages a single repository-relative path for an already-resolved `root` without
    /// holding a SQLite connection lock.
    pub fn git_stage_toggle_for_root(
        data_dir: &Path,
        site_id: &str,
        root: &Path,
        file_path: &str,
        stage: bool,
    ) -> MyEnvResult<GitStatusReport> {
        validate_git_rel_path(file_path)?;
        validate_local_path_no_reparse(root)?;
        validate_local_path_no_reparse(&root.join(".git"))?;
        let git_exe = require_git_binary(data_dir)?;

        if stage {
            let _ = run_git_checked(&git_exe, root, &["add", "--", file_path])?;
        } else if run_git_checked(&git_exe, root, &["reset", "HEAD", "--", file_path]).is_err() {
            // Unborn HEAD fallback (repo with 0 commits yet)
            let _ = run_git_checked(&git_exe, root, &["rm", "--cached", "--", file_path])?;
        }

        Self::git_status_for_root(data_dir, site_id, root)
    }

    /// Stages or unstages a single repository-relative path after blocking traversal & option injection.
    pub fn git_stage_toggle(
        conn: &Connection,
        data_dir: &Path,
        site_id: &str,
        file_path: &str,
        stage: bool,
    ) -> MyEnvResult<GitStatusReport> {
        validate_git_rel_path(file_path)?;
        let site = Self::get_site(conn, site_id, None)?;
        Self::git_stage_toggle_for_root(
            data_dir,
            &site.id,
            Path::new(&site.root_path),
            file_path,
            stage,
        )
    }

    /// Commits staged changes for an already-resolved `root` without holding a SQLite lock.
    pub fn git_commit_for_root(
        data_dir: &Path,
        site_id: &str,
        root: &Path,
        message: &str,
    ) -> MyEnvResult<GitStatusReport> {
        let trimmed = message.trim();
        if trimmed.is_empty() || trimmed.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Git commit message cannot be empty or contain NUL bytes",
            ));
        }
        validate_local_path_no_reparse(root)?;
        validate_local_path_no_reparse(&root.join(".git"))?;
        let git_exe = require_git_binary(data_dir)?;

        let _ = run_git_checked(&git_exe, root, &["commit", "-m", trimmed])?;
        Self::git_status_for_root(data_dir, site_id, root)
    }

    /// Commits staged changes with a non-empty message passed directly via argv (`-m`).
    pub fn git_commit(
        conn: &Connection,
        data_dir: &Path,
        site_id: &str,
        message: &str,
    ) -> MyEnvResult<GitStatusReport> {
        let trimmed = message.trim();
        if trimmed.is_empty() || trimmed.contains('\0') {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Git commit message cannot be empty or contain NUL bytes",
            ));
        }
        let site = Self::get_site(conn, site_id, None)?;
        Self::git_commit_for_root(data_dir, &site.id, Path::new(&site.root_path), trimmed)
    }

    /// Switches/creates a Git branch for an already-resolved `root` without holding a SQLite lock.
    pub fn git_switch_branch_for_root(
        data_dir: &Path,
        site_id: &str,
        root: &Path,
        branch: &str,
        create: bool,
    ) -> MyEnvResult<GitStatusReport> {
        validate_git_branch_name(branch)?;
        validate_local_path_no_reparse(root)?;
        validate_local_path_no_reparse(&root.join(".git"))?;
        let git_exe = require_git_binary(data_dir)?;

        if create {
            let _ = run_git_checked(&git_exe, root, &["checkout", "-b", branch])?;
        } else {
            let _ = run_git_checked(&git_exe, root, &["checkout", branch])?;
        }
        Self::git_status_for_root(data_dir, site_id, root)
    }

    /// Switches to or creates a Git branch after validating against option injection (`-`).
    pub fn git_switch_branch(
        conn: &Connection,
        data_dir: &Path,
        site_id: &str,
        branch: &str,
        create: bool,
    ) -> MyEnvResult<GitStatusReport> {
        validate_git_branch_name(branch)?;
        let site = Self::get_site(conn, site_id, None)?;
        Self::git_switch_branch_for_root(
            data_dir,
            &site.id,
            Path::new(&site.root_path),
            branch,
            create,
        )
    }

    /// Runs strictly allowlisted remote actions for an already-resolved `root` without holding a DB lock.
    pub fn git_pull_push_for_root(
        data_dir: &Path,
        site_id: &str,
        root: &Path,
        action: &str,
    ) -> MyEnvResult<GitStatusReport> {
        let args: &[&str] = match action.trim().to_ascii_lowercase().as_str() {
            "fetch" => &["fetch", "--prune"],
            "pull" => &["pull", "--ff-only"],
            "push" => &["push"],
            other => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!("Unsupported Git action '{other}'; expected fetch, pull, or push"),
                ));
            }
        };

        validate_local_path_no_reparse(root)?;
        validate_local_path_no_reparse(&root.join(".git"))?;
        let git_exe = require_git_binary(data_dir)?;

        let _ = run_git_checked(&git_exe, root, args)?;
        Self::git_status_for_root(data_dir, site_id, root)
    }

    /// Runs strictly allowlisted remote actions (`"fetch" | "pull" | "push"`).
    pub fn git_pull_push(
        conn: &Connection,
        data_dir: &Path,
        site_id: &str,
        action: &str,
    ) -> MyEnvResult<GitStatusReport> {
        let site = Self::get_site(conn, site_id, None)?;
        Self::git_pull_push_for_root(data_dir, &site.id, Path::new(&site.root_path), action)
    }

    // -----------------------------------------------------------------------
    // Private helpers
    // -----------------------------------------------------------------------

    fn get_process(
        conn: &Connection,
        site_id: &str,
        process_id: &str,
    ) -> MyEnvResult<SiteProcessRecord> {
        conn.query_row(
            "SELECT id, site_id, kind, name, executable, args_json,
                    auto_start, restart_policy, pid, status, last_started_at
             FROM site_processes
             WHERE id = ?1 AND site_id = ?2",
            params![process_id, site_id],
            map_process_row,
        )
        .optional()
        .map_err(|e| MyEnvError::internal(format!("Failed querying site_process: {e}")))?
        .ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!("Site process '{process_id}' not found for site '{site_id}'"),
            )
        })
    }

    fn provision_site_artifacts(
        data_dir: &Path,
        ssl_manager: &SslManager,
        vhost_engine: VhostEngine,
        site: SiteRecord,
    ) -> MyEnvResult<SiteProvisionResult> {
        let mut warnings = Vec::new();
        let mut cert_issued = false;

        if site.ssl_enabled {
            let certs_dir = data_dir.join("certs");
            match ssl_manager.issue_site_cert(&certs_dir, &site.domain, &[]) {
                Ok(_) => cert_issued = true,
                Err(err) => {
                    warnings.push(format!("TLS certificate issuance skipped: {}", err.message))
                }
            }
        }

        let ctx = build_vhost_context(data_dir, &site, None, false);
        let vhost_doc = render_vhost_for_site(data_dir, vhost_engine, &ctx)?;
        let vhost_path = write_vhost_atomic(data_dir, vhost_engine, &site.id, &vhost_doc.content)?;

        Ok(SiteProvisionResult {
            site,
            vhost_path: vhost_path.to_string_lossy().into_owned(),
            vhost_engine,
            cert_issued,
            hosts_pending_elevation: true,
            warnings,
        })
    }
}

/// Validates a repository-relative Git file path against option injection (`-`), traversal (`..`),
/// absolute paths, and NUL/newline bytes.
pub fn validate_git_rel_path(file_path: &str) -> MyEnvResult<()> {
    if file_path.is_empty()
        || file_path.trim().is_empty()
        || file_path.starts_with('-')
        || file_path.contains('\0')
        || file_path.contains('\r')
        || file_path.contains('\n')
        || file_path.starts_with('/')
        || file_path.starts_with('\\')
        || file_path.contains(':')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!("Invalid or unsafe Git file path '{file_path}'"),
        ));
    }
    for comp in Path::new(file_path).components() {
        match comp {
            Component::ParentDir | Component::Prefix(_) | Component::RootDir => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!("Path traversal or absolute path forbidden in Git path '{file_path}'"),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Validates a Git branch name against option injection (leading `-`) and invalid Git ref syntax.
pub fn validate_git_branch_name(branch: &str) -> MyEnvResult<()> {
    if branch.is_empty()
        || branch.len() > 128
        || branch != branch.trim()
        || branch.starts_with('-')
        || branch.starts_with('.')
        || branch.ends_with('.')
        || branch.starts_with('/')
        || branch.ends_with('/')
        || branch.ends_with(".lock")
        || branch.contains("..")
        || branch.contains("//")
        || branch.contains("@{")
        || branch.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, '~' | '^' | ':' | '?' | '*' | '[' | '\\')
        })
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid or unsafe Git branch name '{branch}'"),
        ));
    }
    Ok(())
}

struct SqliteSavepointGuard<'a> {
    conn: &'a Connection,
    name: String,
    committed: bool,
}

impl<'a> SqliteSavepointGuard<'a> {
    fn begin(conn: &'a Connection, prefix: &str) -> MyEnvResult<Self> {
        let suffix: String = new_uuid_v4()
            .to_string()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(12)
            .collect();
        let name = format!("sp_{prefix}_{suffix}");
        conn.execute_batch(&format!("SAVEPOINT {name};"))
            .map_err(|e| {
                MyEnvError::internal(format!("Failed starting SQLite savepoint {name}: {e}"))
            })?;
        Ok(Self {
            conn,
            name,
            committed: false,
        })
    }

    fn commit(mut self) -> MyEnvResult<()> {
        self.conn
            .execute_batch(&format!("RELEASE SAVEPOINT {};", self.name))
            .map_err(|e| {
                MyEnvError::internal(format!(
                    "Failed releasing SQLite savepoint {}: {e}",
                    self.name
                ))
            })?;
        self.committed = true;
        Ok(())
    }
}

impl Drop for SqliteSavepointGuard<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let _ = self.conn.execute_batch(&format!(
                "ROLLBACK TO SAVEPOINT {0}; RELEASE SAVEPOINT {0};",
                self.name
            ));
        }
    }
}

fn normalize_site_path_ci(path: &Path) -> MyEnvResult<PathBuf> {
    let mut drive_letter: Option<char> = None;
    let mut has_root_dir = false;
    let mut segments: Vec<String> = Vec::new();

    for comp in path.components() {
        match comp {
            Component::ParentDir | Component::CurDir => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!(
                        "Relative segment forbidden in site path '{}'",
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
                            "Non-disk prefix forbidden in site path '{}'",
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
                    "Site path must be an absolute drive path: '{}'",
                    path.display()
                ),
            ));
        };
        if !has_root_dir {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Site path must be an absolute drive path: '{}'",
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
                format!("Site path must be an absolute path: '{}'", path.display()),
            ));
        }
        PathBuf::from("/")
    };

    for seg in segments {
        norm.push(seg);
    }
    Ok(norm)
}

/// Enforces that `doc_root` is strictly equal to or nested inside `root_path` (normalized
/// component prefix containment plus canonical check when paths exist on disk).
pub fn ensure_doc_root_inside_root_path(root_path: &Path, doc_root: &Path) -> MyEnvResult<()> {
    validate_local_path_no_reparse(root_path)?;
    validate_local_path_no_reparse(doc_root)?;

    let norm_root = normalize_site_path_ci(root_path)?;
    let norm_doc = normalize_site_path_ci(doc_root)?;
    if !norm_doc.starts_with(&norm_root) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Document root '{}' must reside inside site root '{}'",
                doc_root.display(),
                root_path.display()
            ),
        ));
    }

    if let Ok(canon_root) = fs::canonicalize(root_path) {
        let mut cursor = Some(doc_root);
        while let Some(p) = cursor {
            if p.exists() {
                let canon_p = fs::canonicalize(p).map_err(|e| {
                    MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!("Failed resolving document root '{}': {e}", p.display()),
                    )
                })?;
                if !canon_p.starts_with(&canon_root) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Document root '{}' resolves outside site root '{}'",
                            doc_root.display(),
                            root_path.display()
                        ),
                    ));
                }
                break;
            }
            cursor = p.parent();
        }
    }

    Ok(())
}

fn require_git_binary(data_dir: &Path) -> MyEnvResult<PathBuf> {
    SiteOrchestrator::locate_git_binary(data_dir).ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            "Git executable was not found in <DataDir>\\tools\\git-gh or system PATH",
        )
        .with_hint("Install Portable Git & GitHub CLI from MyEnv bundled tools.")
    })
}

fn run_git_checked(git_exe: &Path, repo_root: &Path, args: &[&str]) -> MyEnvResult<String> {
    validate_local_path_no_reparse(git_exe)?;
    validate_local_path_no_reparse(repo_root)?;
    validate_local_path_no_reparse(&repo_root.join(".git"))?;

    let mut cmd_builder = NonShellCommand::new(git_exe.to_string_lossy().as_ref())?
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "protocol.ext.allow=never",
            "-C",
        ])?
        .arg(repo_root.to_string_lossy().as_ref())?;
    cmd_builder = cmd_builder.args(args.iter().copied())?;
    let mut std_cmd = cmd_builder.build_std_command()?;
    let output = std_cmd.output().map_err(|e| {
        MyEnvError::from_io(
            format!("Failed running git in '{}'", repo_root.display()),
            e,
        )
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(MyEnvError::new(
            ErrorCode::ErrProcessStartFailed,
            if stderr.is_empty() {
                format!("Git command exited with status {}", output.status)
            } else {
                format!("Git error: {stderr}")
            },
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn run_git_allow_err(git_exe: &Path, repo_root: &Path, args: &[&str]) -> Option<String> {
    run_git_checked(git_exe, repo_root, args).ok()
}

fn parse_git_porcelain_status(output: &str) -> (String, usize, usize, Vec<GitFileStatus>) {
    let mut branch = String::new();
    let mut ahead = 0usize;
    let mut behind = 0usize;
    let mut files = Vec::new();

    for line in output.lines() {
        if let Some(header) = line.strip_prefix("## ") {
            // Examples:
            //   "main...origin/main [ahead 2, behind 1]"
            //   "No commits yet on main"
            //   "HEAD (no branch)"
            if let Some(rest) = header.strip_prefix("No commits yet on ") {
                branch = rest.trim().to_string();
            } else {
                let before_bracket = header.split(" [").next().unwrap_or(header);
                branch = before_bracket
                    .split("...")
                    .next()
                    .unwrap_or(before_bracket)
                    .trim()
                    .to_string();

                if let Some(bracket_part) = header.split('[').nth(1) {
                    let inside = bracket_part.trim_end_matches(']');
                    for token in inside.split(',') {
                        let t = token.trim();
                        if let Some(n) = t.strip_prefix("ahead ") {
                            ahead = n.trim().parse().unwrap_or(0);
                        } else if let Some(n) = t.strip_prefix("behind ") {
                            behind = n.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
            continue;
        }

        if line.len() >= 4 {
            let mut chars = line.chars();
            let idx_ch = chars.next().unwrap_or(' ');
            let wt_ch = chars.next().unwrap_or(' ');
            let path = line[3..].trim().trim_matches('"').to_string();
            let staged = idx_ch != ' ' && idx_ch != '?';
            files.push(GitFileStatus {
                path,
                index_status: idx_ch.to_string(),
                worktree_status: wt_ch.to_string(),
                staged,
            });
        }
    }

    (branch, ahead, behind, files)
}

fn read_git_head_branch(root: &Path) -> Option<String> {
    let head_path = root.join(".git").join("HEAD");
    validate_local_path_no_reparse(&head_path).ok()?;
    let head = fs::read_to_string(&head_path).ok()?;
    let trimmed = head.trim();
    if let Some(rest) = trimmed.strip_prefix("ref: refs/heads/") {
        Some(rest.to_string())
    } else if !trimmed.is_empty() {
        Some(trimmed.chars().take(8).collect())
    } else {
        None
    }
}

fn build_vhost_context(
    data_dir: &Path,
    site: &SiteRecord,
    preset_override: Option<VhostRewritePreset>,
    ipv6_enabled: bool,
) -> VhostRenderContext {
    let preset = preset_override.unwrap_or_else(|| {
        VhostRewritePreset::from_framework_and_type(&site.framework, site.site_type.as_str())
    });
    let certs_sites = data_dir.join("certs").join("sites");
    let logs_sites = data_dir.join("logs").join("sites");
    let php_enabled = matches!(site.site_type, SiteType::Php | SiteType::Parked);

    VhostRenderContext {
        site_id: site.id.clone(),
        domain: site.domain.clone(),
        root_path: PathBuf::from(&site.root_path),
        doc_root: PathBuf::from(&site.doc_root),
        http_port: site.http_port,
        https_port: site.https_port,
        ssl_enabled: site.ssl_enabled,
        cert_path: certs_sites.join(format!("{}.crt", site.domain)),
        key_path: certs_sites.join(format!("{}.key", site.domain)),
        php_fastcgi_upstream: "127.0.0.1:9500".to_string(),
        php_xdebug_upstream: "127.0.0.1:9600".to_string(),
        proxy_target: site.proxy_target.clone(),
        access_log: logs_sites.join(format!("{}-access.log", site.domain)),
        error_log: logs_sites.join(format!("{}-error.log", site.domain)),
        preset,
        ipv6_enabled,
        php_enabled,
    }
}

fn detect_default_doc_root(root_path: &Path, framework: &str) -> PathBuf {
    let fw = framework.trim().to_ascii_lowercase();
    if fw == "laravel" || root_path.join("public").is_dir() {
        return root_path.join("public");
    }
    if matches!(fw.as_str(), "vite" | "spa") && root_path.join("dist").is_dir() {
        return root_path.join("dist");
    }
    root_path.to_path_buf()
}

fn detect_framework(root_path: &Path) -> String {
    if root_path.join("artisan").is_file() && root_path.join("composer.json").is_file() {
        return "laravel".to_string();
    }
    if root_path.join("wp-config.php").is_file() || root_path.join("wp-includes").is_dir() {
        return "wordpress".to_string();
    }
    if root_path.join("next.config.js").is_file()
        || root_path.join("next.config.mjs").is_file()
        || root_path.join("next.config.ts").is_file()
    {
        return "nextjs".to_string();
    }
    if root_path.join("vite.config.ts").is_file() || root_path.join("vite.config.js").is_file() {
        return "vite".to_string();
    }
    if root_path.join("package.json").is_file() {
        return "node".to_string();
    }
    if root_path.join("index.php").is_file() || root_path.join("composer.json").is_file() {
        return "php".to_string();
    }
    "static".to_string()
}

fn slugify_folder_for_domain(name: &str) -> String {
    let mut out = String::new();
    let mut last_hyphen = false;
    for ch in name.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_hyphen = false;
        } else if !last_hyphen && !out.is_empty() {
            out.push('-');
            last_hyphen = true;
        }
    }
    out.trim_matches('-').to_string()
}

fn normalize_dir_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn map_site_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SiteRecord> {
    let site_type_raw: String = row.get(5)?;
    let dev_args_raw: String = row.get(9)?;
    let dev_args: Vec<String> = serde_json::from_str(&dev_args_raw).unwrap_or_default();
    let dev_port: Option<i64> = row.get(10)?;
    let http_port: i64 = row.get(12)?;
    let https_port: i64 = row.get(13)?;
    let ssl_enabled: i64 = row.get(14)?;
    let auto_prepend_dumps: i64 = row.get(15)?;
    let enabled: i64 = row.get(16)?;
    let is_favorite: i64 = row.get(17)?;

    Ok(SiteRecord {
        id: row.get(0)?,
        domain: row.get(1)?,
        root_path: row.get(2)?,
        doc_root: row.get(3)?,
        framework: row.get(4)?,
        site_type: SiteType::from_db_str(&site_type_raw),
        php_version: row.get(6)?,
        node_version: row.get(7)?,
        dev_executable: row.get(8)?,
        dev_args,
        dev_port: dev_port.and_then(|p| u16::try_from(p).ok()),
        proxy_target: row.get(11)?,
        http_port: u16::try_from(http_port).unwrap_or(PORT_HTTP),
        https_port: u16::try_from(https_port).unwrap_or(PORT_HTTPS),
        ssl_enabled: ssl_enabled != 0,
        auto_prepend_dumps: auto_prepend_dumps != 0,
        enabled: enabled != 0,
        is_favorite: is_favorite != 0,
        parked_from_dir: row.get(18)?,
        git_branch: None,
        memory_bytes: 0,
        cpu_percent: 0.0,
        active_process_count: 0,
        created_at: row.get(19)?,
        updated_at: row.get(20)?,
    })
}

fn enrich_site_runtime(
    site: &mut SiteRecord,
    live_procs: &[crate::supervisor::SupervisedProcessInfo],
) {
    site.git_branch = read_git_head_branch(Path::new(&site.root_path));
    let prefix = format!("site:{}:", site.id);
    let mut active = 0usize;
    let mut mem = 0u64;
    let mut cpu = 0.0f32;
    for p in live_procs {
        if p.running && p.id.starts_with(&prefix) {
            active += 1;
            mem = mem.saturating_add(p.memory_bytes);
            cpu += p.cpu_percent;
        }
    }
    site.active_process_count = active;
    site.memory_bytes = mem;
    site.cpu_percent = cpu;
}

fn map_process_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SiteProcessRecord> {
    let kind_raw: String = row.get(2)?;
    let args_raw: String = row.get(5)?;
    let args: Vec<String> = serde_json::from_str(&args_raw).unwrap_or_default();
    let auto_start: i64 = row.get(6)?;
    let restart_raw: String = row.get(7)?;
    let pid: Option<i64> = row.get(8)?;
    let status_raw: String = row.get(9)?;

    Ok(SiteProcessRecord {
        id: row.get(0)?,
        site_id: row.get(1)?,
        kind: SiteProcessKind::from_db_str(&kind_raw),
        name: row.get(3)?,
        executable: row.get(4)?,
        args,
        auto_start: auto_start != 0,
        restart_policy: RestartPolicy::from_db_str(&restart_raw),
        pid: pid.and_then(|p| u32::try_from(p).ok()),
        status: SiteProcessStatus::from_db_str(&status_raw),
        memory_bytes: 0,
        cpu_percent: 0.0,
        last_started_at: row.get(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use myenv_core::db::sqlite_runner::run_migrations_in_memory;
    use std::env;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn folder_park_registers_unique_sites_without_duplication_and_rejects_cloud_sync() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-park-test-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        let sites_dir = dir.0.join("Sites");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(sites_dir.join("shop").join("public")).unwrap();
        fs::write(sites_dir.join("shop").join("artisan"), "#!/usr/bin/env php").unwrap();
        fs::write(sites_dir.join("shop").join("composer.json"), "{}").unwrap();
        fs::create_dir_all(sites_dir.join("blog")).unwrap();
        fs::write(sites_dir.join("blog").join("wp-config.php"), "<?php").unwrap();
        fs::create_dir_all(sites_dir.join(".hidden")).unwrap();

        let conn = run_migrations_in_memory().unwrap();
        let ssl = SslManager::new();
        let mut sup = ProcessSupervisor::new().unwrap();

        // First park discovers 2 valid folders
        let res1 = SiteOrchestrator::park_dir(
            &conn,
            &data_dir,
            &ssl,
            VhostEngine::Nginx,
            "test",
            &sites_dir,
        )
        .unwrap();
        assert_eq!(res1.discovered_count, 2);
        assert_eq!(res1.added_sites.len(), 2);
        assert!(res1.skipped_existing_domains.is_empty());

        let shop = res1
            .added_sites
            .iter()
            .find(|s| s.domain == "shop.test")
            .unwrap();
        assert_eq!(shop.framework, "laravel");
        assert_eq!(shop.site_type, SiteType::Parked);
        assert!(shop.doc_root.ends_with("public"));

        // Second park on same dir skips both without duplicating
        let res2 = SiteOrchestrator::park_dir(
            &conn,
            &data_dir,
            &ssl,
            VhostEngine::Nginx,
            "test",
            &sites_dir,
        )
        .unwrap();
        assert_eq!(res2.added_sites.len(), 0);
        assert_eq!(res2.skipped_existing_domains.len(), 2);

        // Cloud-sync directory is blocked
        let onedrive_err = SiteOrchestrator::park_dir(
            &conn,
            &data_dir,
            &ssl,
            VhostEngine::Nginx,
            "test",
            Path::new(r"C:\Users\Dev\OneDrive\Sites"),
        )
        .unwrap_err();
        assert_eq!(onedrive_err.code, ErrorCode::ErrCloudSyncDatadir);

        // Unpark removes exactly the 2 parked sites
        let unparked =
            SiteOrchestrator::unpark_dir(&conn, &data_dir, &mut sup, &sites_dir).unwrap();
        assert_eq!(unparked, 2);
        assert!(SiteOrchestrator::list_sites(&conn, Some(&mut sup))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn non_shell_process_guard_blocks_cmd_and_powershell_while_allowing_direct_binary() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-proc-test-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        let app_dir = dir.0.join("Sites").join("api");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&app_dir).unwrap();

        let conn = run_migrations_in_memory().unwrap();
        let ssl = SslManager::new();
        let prov = SiteOrchestrator::create_site(
            &conn,
            &data_dir,
            &ssl,
            VhostEngine::Nginx,
            &CreateSiteRequest {
                domain: "api.test".to_string(),
                root_path: app_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: Some("8.4.5".to_string()),
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: true,
                db_engine: None,
                create_database_name: None,
                scaffold_files: Some(true),
            },
        )
        .unwrap();
        assert!(prov.cert_issued);
        assert!(Path::new(&prov.vhost_path).is_file());

        for bad_exe in [
            "cmd.exe",
            "cmd",
            "powershell.exe",
            "php.exe && calc.exe",
            "run.bat",
        ] {
            let err = SiteOrchestrator::upsert_process(
                &conn,
                &UpsertSiteProcessRequest {
                    id: None,
                    site_id: prov.site.id.clone(),
                    kind: SiteProcessKind::QueueWorker,
                    name: "Bad Worker".to_string(),
                    executable: bad_exe.to_string(),
                    args: vec!["/c".to_string(), "whoami".to_string()],
                    auto_start: false,
                    restart_policy: RestartPolicy::Never,
                },
            )
            .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrShellInvocationForbidden,
                "Expected ErrShellInvocationForbidden for '{bad_exe}'"
            );
        }

        // Valid direct binary succeeds
        let ok_proc = SiteOrchestrator::upsert_process(
            &conn,
            &UpsertSiteProcessRequest {
                id: None,
                site_id: prov.site.id.clone(),
                kind: SiteProcessKind::QueueWorker,
                name: "Queue Worker".to_string(),
                executable: r"C:\MyEnv\services\php\8.4.5\php.exe".to_string(),
                args: vec!["artisan".to_string(), "queue:work".to_string()],
                auto_start: true,
                restart_policy: RestartPolicy::OnFailure,
            },
        )
        .unwrap();
        assert_eq!(ok_proc.status, SiteProcessStatus::Stopped);
        assert_eq!(ok_proc.args, vec!["artisan", "queue:work"]);
    }

    #[test]
    fn git_validators_block_option_and_traversal_injection() {
        for bad_path in [
            "--upload-pack=calc.exe",
            "-f",
            "../secret.env",
            r"src\..\..\Windows\win.ini",
            r"C:\Windows\System32\cmd.exe",
            "/etc/passwd",
            "",
        ] {
            let err = validate_git_rel_path(bad_path).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrPathOutsideAllowlist,
                "Expected ErrPathOutsideAllowlist for '{bad_path}'"
            );
        }

        assert!(validate_git_rel_path("src/app/Http/Controller.php").is_ok());

        for bad_branch in [
            "--orphan",
            "-b",
            "feat..bad",
            "feat//bad",
            "main.lock",
            "bad branch",
            "a~1",
            ".hidden",
        ] {
            let err = validate_git_branch_name(bad_branch).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for branch '{bad_branch}'"
            );
        }

        assert!(validate_git_branch_name("feature/phase-3_sites").is_ok());
    }

    #[test]
    fn p1_3_p1_4_p2_7_savepoint_rollback_doc_root_confinement_vhost_preview_and_clearable_fields() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-site-sec-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        let app_dir = dir.0.join("Sites").join("shop");
        let sibling_dir = dir.0.join("Sites").join("shop2");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(app_dir.join("public")).unwrap();
        fs::create_dir_all(&sibling_dir).unwrap();

        let conn = run_migrations_in_memory().unwrap();
        let ssl = SslManager::new();

        // 1. P1-4: doc_root outside root_path (including sibling prefix spoofing) rejected with 0 rows
        let doc_err = SiteOrchestrator::create_site(
            &conn,
            &data_dir,
            &ssl,
            VhostEngine::Nginx,
            &CreateSiteRequest {
                domain: "escape.test".to_string(),
                root_path: app_dir.to_string_lossy().into_owned(),
                doc_root: Some(sibling_dir.to_string_lossy().into_owned()),
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: None,
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap_err();
        assert_eq!(doc_err.code, ErrorCode::ErrPathOutsideAllowlist);
        assert!(SiteOrchestrator::list_sites(&conn, None)
            .unwrap()
            .is_empty());

        // 2. P1-4: Invalid proxy_target rejected BEFORE DB write -> 0 orphaned rows
        let proxy_err = SiteOrchestrator::create_site(
            &conn,
            &data_dir,
            &ssl,
            VhostEngine::Nginx,
            &CreateSiteRequest {
                domain: "proxybad.test".to_string(),
                root_path: app_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "proxy".to_string(),
                site_type: SiteType::Proxy,
                php_version: None,
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: Some("http://127.0.0.1:5173; evil".to_string()),
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap_err();
        assert_eq!(proxy_err.code, ErrorCode::ErrVhostInvalid);
        assert!(SiteOrchestrator::list_sites(&conn, None)
            .unwrap()
            .is_empty());

        // 3. P1-4: SAVEPOINT rollback when VHost provisioning fails leaves 0 orphaned rows in SQLite
        let bad_tmpl_dir = data_dir.join("templates").join("vhost");
        fs::create_dir_all(&bad_tmpl_dir).unwrap();
        let bad_tmpl_path = bad_tmpl_dir.join("nginx.conf.tmpl");
        fs::write(&bad_tmpl_path, "{{#if ssl_enabled}}\nunclosed block").unwrap();

        let sp_err = SiteOrchestrator::create_site(
            &conn,
            &data_dir,
            &ssl,
            VhostEngine::Nginx,
            &CreateSiteRequest {
                domain: "rollback.test".to_string(),
                root_path: app_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: Some("8.4.5".to_string()),
                node_version: None,
                dev_executable: None,
                dev_args: vec![],
                dev_port: None,
                proxy_target: None,
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap_err();
        assert_eq!(sp_err.code, ErrorCode::ErrVhostInvalid);
        assert!(
            SiteOrchestrator::list_sites(&conn, None)
                .unwrap()
                .is_empty(),
            "SQLite SAVEPOINT must roll back INSERT when VHost provisioning fails"
        );
        fs::remove_file(&bad_tmpl_path).unwrap();

        // 4. Create valid site with pinned PHP + Node + proxyTarget
        let prov = SiteOrchestrator::create_site(
            &conn,
            &data_dir,
            &ssl,
            VhostEngine::Nginx,
            &CreateSiteRequest {
                domain: "shop.test".to_string(),
                root_path: app_dir.to_string_lossy().into_owned(),
                doc_root: None,
                framework: "laravel".to_string(),
                site_type: SiteType::Php,
                php_version: Some("8.4.5".to_string()),
                node_version: Some("22.14.0".to_string()),
                dev_executable: None,
                dev_args: vec![],
                dev_port: Some(5173),
                proxy_target: Some("http://127.0.0.1:5173".to_string()),
                ssl_enabled: false,
                db_engine: None,
                create_database_name: None,
                scaffold_files: None,
            },
        )
        .unwrap();
        assert_eq!(prov.site.php_version.as_deref(), Some("8.4.5"));
        assert_eq!(prov.site.node_version.as_deref(), Some("22.14.0"));

        // 5. P2-7: JSON `{"id": ..., "phpVersion": null, "proxyTarget": null}` clears php_version
        //    & proxy_target back to None while leaving omitted nodeVersion intact!
        let clear_json = serde_json::json!({
            "id": prov.site.id,
            "phpVersion": null,
            "proxyTarget": null
        });
        let clear_req: UpdateSiteRequest = serde_json::from_value(clear_json).unwrap();
        assert_eq!(clear_req.php_version, Some(None));
        assert_eq!(clear_req.proxy_target, Some(None));
        assert_eq!(clear_req.node_version, None);

        let updated =
            SiteOrchestrator::update_site(&conn, &data_dir, &ssl, VhostEngine::Nginx, &clear_req)
                .unwrap();
        assert_eq!(updated.site.php_version, None);
        assert_eq!(updated.site.proxy_target, None);
        assert_eq!(updated.site.node_version.as_deref(), Some("22.14.0"));

        // 6. P1-3: get_site_vhost with preset/ipv6 override renders fresh loopback-only preview
        //    without mutating the on-disk VHost file!
        let disk_before = fs::read_to_string(&updated.vhost_path).unwrap();
        let preview = SiteOrchestrator::get_site_vhost(
            &conn,
            &data_dir,
            &updated.site.id,
            VhostEngine::Nginx,
            Some(VhostRewritePreset::Spa),
            Some(true),
        )
        .unwrap();
        assert!(preview.syntax_valid);
        assert!(preview.ipv6_enabled);
        assert_eq!(preview.preset, VhostRewritePreset::Spa);
        assert!(preview.content.contains("listen 127.0.0.1:80;"));
        assert!(preview.content.contains("listen [::1]:80;"));
        assert!(preview.content.contains("/index.html;"));
        assert_eq!(
            fs::read_to_string(&updated.vhost_path).unwrap(),
            disk_before
        );

        // Reject empty VHost save when neither preset nor ipv6_enabled was requested
        let empty_save_err = SiteOrchestrator::save_site_vhost_template(
            &conn,
            &data_dir,
            &updated.site.id,
            VhostEngine::Nginx,
            "   ",
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(empty_save_err.code, ErrorCode::ErrVhostInvalid);
    }
}
