use crate::tray::{
    build_tray_state_snapshot, quit_app_gracefully, refresh_tray_ui, resolve_helper_status_code,
    show_main_window, TrayStateSnapshot,
};
use crate::AppState;
use myenv_core::config::{Settings, TrayStyle};
use myenv_core::env_file::{read_env_masked, save_env_entries, SaveEnvEntryInput, SiteEnvDocument};
use myenv_core::environment::{
    get_toolchains, inspect_shell_hooks, install_shell_hook, list_allowlist, list_path_entries,
    remove_allowlist_dir, save_user_path, trust_project_dir, uninstall_shell_hook,
    DevToolchainSummary, MyEnvAllowlistEntry, ShellHookStatus, ShellKind, WindowsPathSnapshot,
};
use myenv_core::error::{MyEnvError, MyEnvResult};
use myenv_core::myenv_project::{
    sync_project_config, MyEnvProjectConfig, SiteProjectConfigSyncResult,
};
use myenv_core::paths::{MyEnvPaths, ResolvedDataDir};
use myenv_core::ssl::SslManager;
use myenv_core::vhost::{
    render_vhost_for_site, write_vhost_atomic, SiteVhostDocument, VhostEngine, VhostRenderContext,
    VhostRewritePreset,
};
use myenv_core::{new_uuid_v4, utc_now_rfc3339};
use myenv_services::core_drivers::{config_path_for_service, validate_service_segment};
use myenv_services::database_manager::{
    AdminUiKind, AdminUiLaunchResult, DatabaseItem, DatabaseManager, DbEngineStatus,
    DbSnapshotRecord, DropDatabaseResult, PortableDbEngineId, RestoreSnapshotResult,
};
use myenv_services::driver::ServiceCategory;
use myenv_services::port_registry::{
    GlobalPortRegistry, PortOwnerKind, PHP_FASTCGI_BAND, PHP_XDEBUG_BAND,
};
use myenv_services::service_manager::ServiceManager;
use myenv_services::site_orchestrator::{
    CreateSiteRequest, GitStatusReport, ParkDirResult, SiteDbChoice, SiteOrchestrator,
    SiteProcessRecord, SiteProvisionResult, SiteRecord, SiteType, UpdateSiteRequest,
    UpsertSiteProcessRequest,
};
use myenv_services::startup_groups::{
    SaveStartupGroupRequest, StartupGroupConflictReport, StartupGroupExecutionResult,
    StartupGroupItemInput, StartupGroupManager, StartupGroupRecord, DEFAULT_STARTUP_GROUP_ID,
    DEFAULT_STARTUP_GROUP_NAME,
};
use myenv_services::supervisor::ProcessSupervisor;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, State};

/// Cloneable handle to shared `AppState` subsystems safe to move into `tokio::task::spawn_blocking`
/// without cloning `AppState` itself (which owns `Drop::shutdown_all`).
#[derive(Clone)]
struct BlockingPhase3Context {
    resolved_paths: ResolvedDataDir,
    db: Arc<Mutex<Connection>>,
    port_registry: Arc<Mutex<GlobalPortRegistry>>,
    process_supervisor: Arc<Mutex<ProcessSupervisor>>,
    service_manager: ServiceManager,
    ssl_manager: SslManager,
}

impl BlockingPhase3Context {
    fn from_state(state: &AppState) -> Self {
        Self {
            resolved_paths: state.resolved_paths.clone(),
            db: Arc::clone(&state.db),
            port_registry: Arc::clone(&state.port_registry),
            process_supervisor: Arc::clone(&state.process_supervisor),
            service_manager: state.service_manager.clone(),
            ssl_manager: state.ssl_manager.clone(),
        }
    }
}

fn resolve_site_root_path(db: &Mutex<Connection>, site_id: &str) -> MyEnvResult<(String, PathBuf)> {
    let conn = db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let site = SiteOrchestrator::get_site(&conn, site_id, None)?;
    Ok((site.id, PathBuf::from(site.root_path)))
}

fn parse_managed_service_id_and_version(supervised_id: &str) -> Option<(String, Option<String>)> {
    if supervised_id.starts_with("site:") || supervised_id.trim().is_empty() {
        return None;
    }
    let mut parts = supervised_id.split(':');
    let svc_id = parts.next()?.trim();
    if svc_id.is_empty() {
        return None;
    }
    let ver = parts
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Some((svc_id.to_string(), ver))
}

// ---------------------------------------------------------------------------
// Domain E — Live Dashboard Topology & Global Controls DTOs (`phase3_ipc_contract.md §5`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardServiceNode {
    pub id: String,
    pub name: String,
    pub category: String,
    pub version: String,
    pub installed_versions: Vec<String>,
    pub running: bool,
    pub pid: Option<u32>,
    pub ports: Vec<u16>,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
    pub config_path: String,
    pub data_dir_protected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecondaryRuntimeSummary {
    pub id: String,
    pub name: String,
    pub version: String,
    pub installed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardTopologySnapshot {
    pub active_web_server: String,
    pub active_web_server_version: String,
    pub web_server_running: bool,
    pub global_php_version: String,
    pub available_php_versions: Vec<String>,
    pub php_fastcgi_port: u16,
    pub php_xdebug_port: u16,
    pub active_node_version: String,
    pub active_group_id: String,
    pub active_group_name: String,
    pub master_power_on: bool,
    pub running_services_count: usize,
    pub total_services_count: usize,
    pub helper_status: String,
    pub framework_breakdown: BTreeMap<String, usize>,
    pub secondary_runtimes: Vec<SecondaryRuntimeSummary>,
    pub services: Vec<DashboardServiceNode>,
    pub sites: Vec<SiteRecord>,
    pub allocated_ports_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DashboardActionKind {
    SwitchGlobalPhp,
    ReapplyAll,
    ReloadAll,
    StopAll,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardActionResult {
    pub action: DashboardActionKind,
    pub affected_sites: usize,
    pub affected_services: usize,
    pub message: String,
    pub topology: DashboardTopologySnapshot,
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn default_vhost_engine_from_settings(settings: &Settings) -> VhostEngine {
    match settings
        .web
        .default_server
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "apache" => VhostEngine::Apache,
        "caddy" => VhostEngine::Caddy,
        _ => VhostEngine::Nginx,
    }
}

fn category_snake_case(cat: ServiceCategory) -> &'static str {
    match cat {
        ServiceCategory::WebServer => "web_server",
        ServiceCategory::Network => "network",
        ServiceCategory::LanguageRuntime => "language_runtime",
        ServiceCategory::Database => "database",
        ServiceCategory::CacheQueue => "cache_queue",
        ServiceCategory::SearchStorage => "search_storage",
        ServiceCategory::Mail => "mail",
        ServiceCategory::LocalAi => "local_ai",
        ServiceCategory::Custom => "custom",
    }
}

fn resolve_db_choice_to_engine(choice: SiteDbChoice) -> Option<PortableDbEngineId> {
    match choice {
        SiteDbChoice::Mysql => Some(PortableDbEngineId::Mysql),
        SiteDbChoice::Mariadb => Some(PortableDbEngineId::Mariadb),
        SiteDbChoice::Postgresql => Some(PortableDbEngineId::Postgresql),
        SiteDbChoice::Sqlite => Some(PortableDbEngineId::Sqlite),
        SiteDbChoice::None => None,
    }
}

fn query_global_php_version_db(conn: &rusqlite::Connection) -> Option<String> {
    conn.query_row(
        "SELECT version FROM installed_services WHERE service_id = 'php' AND is_default = 1 LIMIT 1",
        [],
        |row| row.get::<_, String>(0),
    )
    .optional()
    .ok()
    .flatten()
    .filter(|s| !s.trim().is_empty())
}

fn persist_global_php_version_db(
    conn: &rusqlite::Connection,
    data_dir: &Path,
    version: &str,
) -> MyEnvResult<()> {
    conn.execute(
        "UPDATE installed_services SET is_default = 0 WHERE service_id = 'php'",
        [],
    )
    .map_err(|e| MyEnvError::internal(format!("Failed clearing default PHP marker: {e}")))?;

    let updated = conn
        .execute(
            "UPDATE installed_services SET is_default = 1 WHERE service_id = 'php' AND version = ?1",
            params![version],
        )
        .map_err(|e| MyEnvError::internal(format!("Failed updating default PHP version: {e}")))?;

    if updated == 0 {
        let id = format!("svc-php-{}", &new_uuid_v4().to_string()[..12]);
        let install_dir = data_dir.join("services").join("php").join(version);
        let bin_path = install_dir.join("php.exe");
        let now = utc_now_rfc3339();
        conn.execute(
            "INSERT INTO installed_services (
                id, service_id, version, install_path, bin_path, port, cli_alias,
                in_path, is_default, note, sha256, installed_at
             ) VALUES (?1, 'php', ?2, ?3, ?4, NULL, 'php', 1, 1, 'Global default PHP', NULL, ?5)",
            params![
                &id,
                version,
                install_dir.to_string_lossy().as_ref(),
                bin_path.to_string_lossy().as_ref(),
                &now,
            ],
        )
        .map_err(|e| MyEnvError::internal(format!("Failed recording global PHP version: {e}")))?;
    }

    Ok(())
}

fn regenerate_site_vhost(
    data_dir: &Path,
    site: &SiteRecord,
    engine: VhostEngine,
    php_fastcgi_port: u16,
    php_xdebug_port: u16,
) -> MyEnvResult<PathBuf> {
    let certs_sites = data_dir.join("certs").join("sites");
    let logs_sites = data_dir.join("logs").join("sites");
    let preset =
        VhostRewritePreset::from_framework_and_type(&site.framework, site.site_type.as_str());
    let ctx = VhostRenderContext {
        site_id: site.id.clone(),
        domain: site.domain.clone(),
        root_path: PathBuf::from(&site.root_path),
        doc_root: PathBuf::from(&site.doc_root),
        http_port: site.http_port,
        https_port: site.https_port,
        ssl_enabled: site.ssl_enabled,
        cert_path: certs_sites.join(format!("{}.crt", site.domain)),
        key_path: certs_sites.join(format!("{}.key", site.domain)),
        php_fastcgi_upstream: format!("127.0.0.1:{php_fastcgi_port}"),
        php_xdebug_upstream: format!("127.0.0.1:{php_xdebug_port}"),
        proxy_target: site.proxy_target.clone(),
        access_log: logs_sites.join(format!("{}-access.log", site.domain)),
        error_log: logs_sites.join(format!("{}-error.log", site.domain)),
        preset,
        ipv6_enabled: false,
        php_enabled: matches!(site.site_type, SiteType::Php | SiteType::Parked),
    };
    let doc = render_vhost_for_site(data_dir, engine, &ctx)?;
    write_vhost_atomic(data_dir, engine, &site.id, &doc.content)
}

// ---------------------------------------------------------------------------
// Domain A — Sites, VHost, Folder Park, myenv.json, .env, Workers & Git (19)
// ---------------------------------------------------------------------------

pub(crate) fn exec_sites_list(state: &AppState) -> MyEnvResult<Vec<SiteRecord>> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    SiteOrchestrator::list_sites(&db, Some(&mut supervisor))
}

pub(crate) fn exec_sites_create(
    state: &AppState,
    request: CreateSiteRequest,
) -> MyEnvResult<SiteProvisionResult> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let settings = Settings::load_from_path(&paths.settings_file())?;
    let engine = default_vhost_engine_from_settings(&settings);

    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;

    let mut result =
        SiteOrchestrator::create_site(&db, &paths.data_dir, &state.ssl_manager, engine, &request)?;

    if let (Some(db_choice), Some(db_name)) = (
        request.db_engine,
        request
            .create_database_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    ) {
        if let Some(db_engine) = resolve_db_choice_to_engine(db_choice) {
            if let Err(err) = DatabaseManager::create_database_in_scope(
                &db,
                &paths.data_dir,
                Some(&paths.projects_dir),
                db_engine,
                db_name,
                None,
            ) {
                result.warnings.push(format!(
                    "Database '{db_name}' auto-provisioning skipped: {}",
                    err.message
                ));
            }
        }
    }

    Ok(result)
}

pub(crate) fn exec_sites_update(
    state: &AppState,
    request: UpdateSiteRequest,
) -> MyEnvResult<SiteProvisionResult> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let settings = Settings::load_from_path(&paths.settings_file())?;
    let engine = default_vhost_engine_from_settings(&settings);

    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    SiteOrchestrator::update_site(&db, &paths.data_dir, &state.ssl_manager, engine, &request)
}

pub(crate) fn exec_sites_delete(state: &AppState, site_id: String) -> MyEnvResult<bool> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    SiteOrchestrator::delete_site(
        &db,
        &state.resolved_paths.data_dir,
        &mut supervisor,
        &site_id,
    )
}

pub(crate) fn exec_sites_park_dir(
    state: &AppState,
    directory: String,
) -> MyEnvResult<ParkDirResult> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let mut settings = Settings::load_from_path(&paths.settings_file())?;
    let engine = default_vhost_engine_from_settings(&settings);
    let dir_path = PathBuf::from(directory.trim());

    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let result = SiteOrchestrator::park_dir(
        &db,
        &paths.data_dir,
        &state.ssl_manager,
        engine,
        &settings.web.tld,
        &dir_path,
    )?;

    let already_tracked = settings
        .parked_dirs
        .iter()
        .any(|d| d.eq_ignore_ascii_case(&result.directory));
    if !already_tracked {
        settings.parked_dirs.push(result.directory.clone());
        let _ = settings.save_atomic(&paths.settings_file());
    }

    Ok(result)
}

pub(crate) fn exec_sites_unpark_dir(state: &AppState, directory: String) -> MyEnvResult<usize> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let mut settings = Settings::load_from_path(&paths.settings_file())?;
    let dir_path = PathBuf::from(directory.trim());

    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

    let removed = SiteOrchestrator::unpark_dir(&db, &paths.data_dir, &mut supervisor, &dir_path)?;

    let norm_target = directory.trim().trim_end_matches(['\\', '/']);
    let before = settings.parked_dirs.len();
    settings.parked_dirs.retain(|d| {
        !d.trim_end_matches(['\\', '/'])
            .eq_ignore_ascii_case(norm_target)
    });
    if settings.parked_dirs.len() != before {
        let _ = settings.save_atomic(&paths.settings_file());
    }

    Ok(removed)
}

pub(crate) fn exec_sites_sync_myenv_json(
    state: &AppState,
    site_id: String,
    team_config: Option<MyEnvProjectConfig>,
) -> MyEnvResult<SiteProjectConfigSyncResult> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let site = SiteOrchestrator::get_site(&db, &site_id, None)?;
    drop(db);
    sync_project_config(&site.id, Path::new(&site.root_path), team_config)
}

pub(crate) fn exec_sites_read_env_masked(
    state: &AppState,
    site_id: String,
    reveal_keys: Option<Vec<String>>,
) -> MyEnvResult<SiteEnvDocument> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let site = SiteOrchestrator::get_site(&db, &site_id, None)?;
    drop(db);
    let env_path = Path::new(&site.root_path).join(".env");
    read_env_masked(&site.id, &env_path, reveal_keys.as_deref())
}

pub(crate) fn exec_sites_save_env_entries(
    state: &AppState,
    site_id: String,
    entries: Vec<SaveEnvEntryInput>,
) -> MyEnvResult<SiteEnvDocument> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let site = SiteOrchestrator::get_site(&db, &site_id, None)?;
    drop(db);
    let env_path = Path::new(&site.root_path).join(".env");
    save_env_entries(&site.id, &env_path, &entries)
}

pub(crate) fn exec_sites_list_processes(
    state: &AppState,
    site_id: String,
) -> MyEnvResult<Vec<SiteProcessRecord>> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    SiteOrchestrator::list_processes(&db, Some(&mut supervisor), &site_id)
}

pub(crate) fn exec_sites_upsert_process(
    state: &AppState,
    request: UpsertSiteProcessRequest,
) -> MyEnvResult<SiteProcessRecord> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    SiteOrchestrator::upsert_process(&db, &request)
}

pub(crate) fn exec_sites_control_process(
    state: &AppState,
    site_id: String,
    process_id: String,
    action: String,
) -> MyEnvResult<SiteProcessRecord> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    SiteOrchestrator::control_process(&db, &mut supervisor, &site_id, &process_id, &action)
}

pub(crate) fn exec_sites_get_vhost(
    state: &AppState,
    site_id: String,
    engine: Option<VhostEngine>,
    preset: Option<VhostRewritePreset>,
    ipv6_enabled: Option<bool>,
) -> MyEnvResult<SiteVhostDocument> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let settings = Settings::load_from_path(&paths.settings_file())?;
    let target_engine = engine.unwrap_or_else(|| default_vhost_engine_from_settings(&settings));

    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    SiteOrchestrator::get_site_vhost(
        &db,
        &paths.data_dir,
        &site_id,
        target_engine,
        preset,
        ipv6_enabled,
    )
}

pub(crate) fn exec_sites_save_vhost_template(
    state: &AppState,
    site_id: String,
    engine: VhostEngine,
    content: String,
    preset: Option<VhostRewritePreset>,
    ipv6_enabled: Option<bool>,
) -> MyEnvResult<SiteVhostDocument> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    SiteOrchestrator::save_site_vhost_template(
        &db,
        &state.resolved_paths.data_dir,
        &site_id,
        engine,
        &content,
        preset,
        ipv6_enabled,
    )
}

fn run_git_status_unlocked(
    db: &Mutex<Connection>,
    data_dir: &Path,
    site_id: &str,
) -> MyEnvResult<GitStatusReport> {
    let (id, root) = resolve_site_root_path(db, site_id)?;
    SiteOrchestrator::git_status_for_root(data_dir, &id, &root)
}

fn run_git_stage_toggle_unlocked(
    db: &Mutex<Connection>,
    data_dir: &Path,
    site_id: &str,
    file_path: &str,
    stage: bool,
) -> MyEnvResult<GitStatusReport> {
    myenv_services::site_orchestrator::validate_git_rel_path(file_path)?;
    let (id, root) = resolve_site_root_path(db, site_id)?;
    SiteOrchestrator::git_stage_toggle_for_root(data_dir, &id, &root, file_path, stage)
}

fn run_git_commit_unlocked(
    db: &Mutex<Connection>,
    data_dir: &Path,
    site_id: &str,
    message: &str,
) -> MyEnvResult<GitStatusReport> {
    let (id, root) = resolve_site_root_path(db, site_id)?;
    SiteOrchestrator::git_commit_for_root(data_dir, &id, &root, message)
}

fn run_git_switch_branch_unlocked(
    db: &Mutex<Connection>,
    data_dir: &Path,
    site_id: &str,
    branch: &str,
    create: bool,
) -> MyEnvResult<GitStatusReport> {
    myenv_services::site_orchestrator::validate_git_branch_name(branch)?;
    let (id, root) = resolve_site_root_path(db, site_id)?;
    SiteOrchestrator::git_switch_branch_for_root(data_dir, &id, &root, branch, create)
}

fn run_git_pull_push_unlocked(
    db: &Mutex<Connection>,
    data_dir: &Path,
    site_id: &str,
    action: &str,
) -> MyEnvResult<GitStatusReport> {
    let (id, root) = resolve_site_root_path(db, site_id)?;
    SiteOrchestrator::git_pull_push_for_root(data_dir, &id, &root, action)
}

pub(crate) async fn exec_git_status(
    state: &AppState,
    site_id: String,
) -> MyEnvResult<GitStatusReport> {
    let db = Arc::clone(&state.db);
    let data_dir = state.resolved_paths.data_dir.clone();
    tokio::task::spawn_blocking(move || run_git_status_unlocked(&db, &data_dir, &site_id))
        .await
        .map_err(|e| MyEnvError::internal(format!("Git status task join failure: {e}")))?
}

pub(crate) async fn exec_git_stage_toggle(
    state: &AppState,
    site_id: String,
    file_path: String,
    stage: bool,
) -> MyEnvResult<GitStatusReport> {
    let db = Arc::clone(&state.db);
    let data_dir = state.resolved_paths.data_dir.clone();
    tokio::task::spawn_blocking(move || {
        run_git_stage_toggle_unlocked(&db, &data_dir, &site_id, &file_path, stage)
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Git stage toggle task join failure: {e}")))?
}

pub(crate) async fn exec_git_commit(
    state: &AppState,
    site_id: String,
    message: String,
) -> MyEnvResult<GitStatusReport> {
    let db = Arc::clone(&state.db);
    let data_dir = state.resolved_paths.data_dir.clone();
    tokio::task::spawn_blocking(move || run_git_commit_unlocked(&db, &data_dir, &site_id, &message))
        .await
        .map_err(|e| MyEnvError::internal(format!("Git commit task join failure: {e}")))?
}

pub(crate) async fn exec_git_switch_branch(
    state: &AppState,
    site_id: String,
    branch: String,
    create: bool,
) -> MyEnvResult<GitStatusReport> {
    let db = Arc::clone(&state.db);
    let data_dir = state.resolved_paths.data_dir.clone();
    tokio::task::spawn_blocking(move || {
        run_git_switch_branch_unlocked(&db, &data_dir, &site_id, &branch, create)
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Git switch branch task join failure: {e}")))?
}

pub(crate) async fn exec_git_pull_push(
    state: &AppState,
    site_id: String,
    action: String,
) -> MyEnvResult<GitStatusReport> {
    let db = Arc::clone(&state.db);
    let data_dir = state.resolved_paths.data_dir.clone();
    tokio::task::spawn_blocking(move || {
        run_git_pull_push_unlocked(&db, &data_dir, &site_id, &action)
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Git remote action task join failure: {e}")))?
}

// ---------------------------------------------------------------------------
// Domain B — Startup Groups & Hybrid System Tray (11)
// ---------------------------------------------------------------------------

pub(crate) fn exec_startup_groups_list(state: &AppState) -> MyEnvResult<Vec<StartupGroupRecord>> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    StartupGroupManager::list_groups(&db, &state.service_manager, Some(&mut supervisor))
}

pub(crate) fn exec_startup_groups_save(
    state: &AppState,
    request: SaveStartupGroupRequest,
) -> MyEnvResult<StartupGroupRecord> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    StartupGroupManager::save_group(&db, &state.service_manager, Some(&mut supervisor), &request)
}

pub(crate) fn exec_startup_groups_delete(
    state: &AppState,
    group_id: String,
    force_stop_if_running: Option<bool>,
) -> MyEnvResult<bool> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut registry = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    StartupGroupManager::delete_group(
        &db,
        &state.service_manager,
        &mut registry,
        &mut supervisor,
        &group_id,
        force_stop_if_running.unwrap_or(false),
    )
}

pub(crate) fn exec_startup_groups_validate_conflicts(
    state: &AppState,
    items: Vec<StartupGroupItemInput>,
) -> MyEnvResult<StartupGroupConflictReport> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let registry = state
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    StartupGroupManager::validate_conflicts(&db, &state.service_manager, &registry, &items)
}

fn run_startup_groups_start(
    ctx: &BlockingPhase3Context,
    group_id: &str,
) -> MyEnvResult<StartupGroupExecutionResult> {
    let db = ctx
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut registry = ctx
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = ctx
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    StartupGroupManager::start_group(
        &db,
        &ctx.resolved_paths.data_dir,
        &ctx.service_manager,
        &mut registry,
        &mut supervisor,
        group_id,
    )
}

fn run_startup_groups_stop(
    ctx: &BlockingPhase3Context,
    group_id: &str,
) -> MyEnvResult<StartupGroupExecutionResult> {
    let db = ctx
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut registry = ctx
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = ctx
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    StartupGroupManager::stop_group(
        &db,
        &ctx.service_manager,
        &mut registry,
        &mut supervisor,
        group_id,
    )
}

pub(crate) async fn exec_startup_groups_start(
    state: &AppState,
    group_id: String,
) -> MyEnvResult<StartupGroupExecutionResult> {
    let ctx = BlockingPhase3Context::from_state(state);
    tokio::task::spawn_blocking(move || run_startup_groups_start(&ctx, &group_id))
        .await
        .map_err(|e| MyEnvError::internal(format!("Startup group start task join failure: {e}")))?
}

pub(crate) async fn exec_startup_groups_stop(
    state: &AppState,
    group_id: String,
) -> MyEnvResult<StartupGroupExecutionResult> {
    let ctx = BlockingPhase3Context::from_state(state);
    tokio::task::spawn_blocking(move || run_startup_groups_stop(&ctx, &group_id))
        .await
        .map_err(|e| MyEnvError::internal(format!("Startup group stop task join failure: {e}")))?
}

pub(crate) fn exec_startup_groups_set_default(
    state: &AppState,
    group_id: String,
) -> MyEnvResult<StartupGroupRecord> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    StartupGroupManager::set_default_group(
        &db,
        &state.service_manager,
        Some(&mut supervisor),
        &group_id,
    )
}

pub(crate) fn exec_tray_get_state(state: &AppState) -> MyEnvResult<TrayStateSnapshot> {
    build_tray_state_snapshot(state)
}

pub(crate) fn exec_tray_set_style(
    state: &AppState,
    style: TrayStyle,
) -> MyEnvResult<TrayStateSnapshot> {
    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let mut settings = Settings::load_from_path(&paths.settings_file())?;
    settings.tray.style = style;
    settings.save_atomic(&paths.settings_file())?;
    build_tray_state_snapshot(state)
}

// ---------------------------------------------------------------------------
// Domain C — Environment (`.myenv` CLI Auto-Switch & Windows PATH) (9)
// ---------------------------------------------------------------------------

pub(crate) fn exec_environment_list_allowlist(
    state: &AppState,
) -> MyEnvResult<Vec<MyEnvAllowlistEntry>> {
    list_allowlist(&state.resolved_paths.data_dir)
}

pub(crate) fn exec_environment_trust_project_dir(
    state: &AppState,
    directory: String,
) -> MyEnvResult<MyEnvAllowlistEntry> {
    trust_project_dir(&state.resolved_paths.data_dir, Path::new(directory.trim()))
}

pub(crate) fn exec_environment_remove_allowlist_dir(
    state: &AppState,
    directory: String,
) -> MyEnvResult<bool> {
    remove_allowlist_dir(&state.resolved_paths.data_dir, Path::new(directory.trim()))
}

pub(crate) fn exec_environment_inspect_shell_hooks(
    state: &AppState,
) -> MyEnvResult<Vec<ShellHookStatus>> {
    inspect_shell_hooks(&state.resolved_paths.data_dir)
}

pub(crate) fn exec_environment_install_shell_hook(
    state: &AppState,
    shell: ShellKind,
    approve_execution_policy: Option<bool>,
) -> MyEnvResult<ShellHookStatus> {
    install_shell_hook(
        &state.resolved_paths.data_dir,
        shell,
        approve_execution_policy,
    )
}

pub(crate) fn exec_environment_uninstall_shell_hook(
    state: &AppState,
    shell: ShellKind,
) -> MyEnvResult<ShellHookStatus> {
    uninstall_shell_hook(&state.resolved_paths.data_dir, shell)
}

pub(crate) fn exec_environment_list_path_entries(
    state: &AppState,
) -> MyEnvResult<WindowsPathSnapshot> {
    list_path_entries(&state.resolved_paths.data_dir)
}

pub(crate) async fn exec_environment_save_user_path(
    state: &AppState,
    entries: Vec<String>,
) -> MyEnvResult<WindowsPathSnapshot> {
    let data_dir = state.resolved_paths.data_dir.clone();
    tokio::task::spawn_blocking(move || save_user_path(&data_dir, &entries))
        .await
        .map_err(|e| MyEnvError::internal(format!("Save user PATH task join failure: {e}")))?
}

pub(crate) fn exec_environment_get_toolchains(
    state: &AppState,
) -> MyEnvResult<Vec<DevToolchainSummary>> {
    Ok(get_toolchains(&state.resolved_paths.data_dir))
}

// ---------------------------------------------------------------------------
// Domain D — 6 Portable Native Databases (`12`, `42A`, `42B`) (9)
// ---------------------------------------------------------------------------

pub(crate) fn exec_databases_list_engines(state: &AppState) -> MyEnvResult<Vec<DbEngineStatus>> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    DatabaseManager::list_engines(
        &db,
        &state.resolved_paths.data_dir,
        &state.service_manager,
        Some(&mut supervisor),
    )
}

pub(crate) fn exec_databases_list(
    state: &AppState,
    engine: PortableDbEngineId,
) -> MyEnvResult<Vec<DatabaseItem>> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    DatabaseManager::list_databases(&db, &state.resolved_paths.data_dir, engine)
}

pub(crate) fn exec_databases_create(
    state: &AppState,
    engine: PortableDbEngineId,
    database_name: String,
    sqlite_path: Option<String>,
) -> MyEnvResult<DatabaseItem> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let custom_path = sqlite_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    DatabaseManager::create_database_in_scope(
        &db,
        &state.resolved_paths.data_dir,
        Some(&state.resolved_paths.projects_dir),
        engine,
        &database_name,
        custom_path.as_deref(),
    )
}

fn run_databases_drop_typed_confirm_unlocked(
    db: &Mutex<Connection>,
    data_dir: &Path,
    projects_dir: &Path,
    engine: PortableDbEngineId,
    database_name: &str,
    typed_confirm: &str,
) -> MyEnvResult<DropDatabaseResult> {
    let backups_dir = DatabaseManager::drop_database_without_db_lock(
        data_dir,
        Some(projects_dir),
        engine,
        database_name,
        typed_confirm,
    )?;
    let preserved_snapshots_count = {
        let conn = db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        DatabaseManager::count_preserved_snapshots(&conn, engine, database_name)
    };
    Ok(DropDatabaseResult {
        engine,
        database_name: database_name.to_string(),
        dropped: true,
        preserved_snapshots_count,
        backups_dir: backups_dir.to_string_lossy().into_owned(),
    })
}

pub(crate) async fn exec_databases_drop_typed_confirm(
    state: &AppState,
    engine: PortableDbEngineId,
    database_name: String,
    typed_confirm: String,
) -> MyEnvResult<DropDatabaseResult> {
    let db = Arc::clone(&state.db);
    let data_dir = state.resolved_paths.data_dir.clone();
    let projects_dir = state.resolved_paths.projects_dir.clone();
    tokio::task::spawn_blocking(move || {
        run_databases_drop_typed_confirm_unlocked(
            &db,
            &data_dir,
            &projects_dir,
            engine,
            &database_name,
            &typed_confirm,
        )
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Drop database task join failure: {e}")))?
}

pub(crate) fn exec_databases_list_snapshots(
    state: &AppState,
    engine: Option<PortableDbEngineId>,
    database_name: Option<String>,
) -> MyEnvResult<Vec<DbSnapshotRecord>> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    DatabaseManager::list_snapshots(&db, engine, database_name.as_deref())
}

fn run_databases_create_snapshot_unlocked(
    db: &Mutex<Connection>,
    data_dir: &Path,
    projects_dir: &Path,
    engine: PortableDbEngineId,
    database_name: &str,
    label: &str,
    site_id: Option<&str>,
) -> MyEnvResult<DbSnapshotRecord> {
    let (record, _used_offline_stub) = DatabaseManager::create_snapshot_archive(
        data_dir,
        Some(projects_dir),
        engine,
        database_name,
        label,
        site_id,
        false,
        false,
    )?;
    {
        let conn = db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        DatabaseManager::insert_snapshot_record(&conn, &record)?;
    }
    Ok(record)
}

pub(crate) async fn exec_databases_create_snapshot(
    state: &AppState,
    engine: PortableDbEngineId,
    database_name: String,
    label: String,
    site_id: Option<String>,
) -> MyEnvResult<DbSnapshotRecord> {
    let db = Arc::clone(&state.db);
    let data_dir = state.resolved_paths.data_dir.clone();
    let projects_dir = state.resolved_paths.projects_dir.clone();
    tokio::task::spawn_blocking(move || {
        run_databases_create_snapshot_unlocked(
            &db,
            &data_dir,
            &projects_dir,
            engine,
            &database_name,
            &label,
            site_id.as_deref(),
        )
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Create snapshot task join failure: {e}")))?
}

fn run_databases_restore_snapshot_safe_unlocked(
    db: &Mutex<Connection>,
    data_dir: &Path,
    projects_dir: &Path,
    snapshot_id: &str,
    auto_pre_restore_safety: bool,
) -> MyEnvResult<RestoreSnapshotResult> {
    let target_snap = {
        let conn = db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        DatabaseManager::get_snapshot_record(&conn, snapshot_id)?
    };

    let (decompressed_bytes, live_sql_daemon_running) =
        DatabaseManager::prepare_snapshot_restore_payload(data_dir, &target_snap)?;

    let (safety_snapshot, safety_used_offline_stub) = if auto_pre_restore_safety {
        let (safety, used_offline_stub) = DatabaseManager::create_snapshot_archive(
            data_dir,
            Some(projects_dir),
            target_snap.engine,
            &target_snap.database_name,
            "Auto pre-restore safety snapshot",
            target_snap.site_id.as_deref(),
            true,
            live_sql_daemon_running,
        )?;
        {
            let conn = db
                .lock()
                .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
            DatabaseManager::insert_snapshot_record(&conn, &safety)?;
        }
        (Some(safety), used_offline_stub)
    } else {
        (None, false)
    };

    DatabaseManager::apply_snapshot_restore_payload(
        data_dir,
        Some(projects_dir),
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

pub(crate) async fn exec_databases_restore_snapshot_safe(
    state: &AppState,
    snapshot_id: String,
    auto_pre_restore_safety: bool,
) -> MyEnvResult<RestoreSnapshotResult> {
    let db = Arc::clone(&state.db);
    let data_dir = state.resolved_paths.data_dir.clone();
    let projects_dir = state.resolved_paths.projects_dir.clone();
    tokio::task::spawn_blocking(move || {
        run_databases_restore_snapshot_safe_unlocked(
            &db,
            &data_dir,
            &projects_dir,
            &snapshot_id,
            auto_pre_restore_safety,
        )
    })
    .await
    .map_err(|e| MyEnvError::internal(format!("Restore snapshot task join failure: {e}")))?
}

pub(crate) fn exec_databases_toggle_mongo_rs0(
    state: &AppState,
    enabled: bool,
) -> MyEnvResult<DbEngineStatus> {
    let db = state
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let mut supervisor = state
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;
    DatabaseManager::toggle_mongo_rs0(
        &db,
        &state.resolved_paths.data_dir,
        enabled,
        &state.service_manager,
        Some(&mut supervisor),
    )
}

pub(crate) fn exec_databases_open_admin_ui(
    state: &AppState,
    engine: PortableDbEngineId,
    tool: AdminUiKind,
    database_name: Option<String>,
) -> MyEnvResult<AdminUiLaunchResult> {
    DatabaseManager::open_admin_ui(
        &state.resolved_paths.data_dir,
        engine,
        tool,
        database_name.as_deref(),
    )
}

// ---------------------------------------------------------------------------
// Domain E — Live Dashboard Topology & Global Controls (`01`–`04`, `46`) (5)
// ---------------------------------------------------------------------------

fn build_dashboard_topology_snapshot(
    ctx: &BlockingPhase3Context,
) -> MyEnvResult<DashboardTopologySnapshot> {
    let paths = MyEnvPaths::from_resolved(&ctx.resolved_paths);
    let settings = Settings::load_from_path(&paths.settings_file())?;
    let helper_status = resolve_helper_status_code(&settings);

    let db = ctx
        .db
        .lock()
        .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
    let registry = ctx
        .port_registry
        .lock()
        .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
    let mut supervisor = ctx
        .process_supervisor
        .lock()
        .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

    let catalog = ctx
        .service_manager
        .list_catalog(&paths.data_dir, &mut supervisor)?;
    let sites = SiteOrchestrator::list_sites(&db, Some(&mut supervisor))?;
    let groups =
        StartupGroupManager::list_groups(&db, &ctx.service_manager, Some(&mut supervisor))?;

    let default_group = groups
        .iter()
        .find(|g| g.is_default)
        .or_else(|| groups.first());
    let (active_group_id, active_group_name) = match default_group {
        Some(g) => (g.id.clone(), g.name.clone()),
        None => (
            DEFAULT_STARTUP_GROUP_ID.to_string(),
            DEFAULT_STARTUP_GROUP_NAME.to_string(),
        ),
    };

    let active_web_server = settings.web.default_server.clone();
    let web_cat = catalog.iter().find(|c| c.id == active_web_server);
    let active_web_server_version = web_cat
        .and_then(|c| c.active_version.clone())
        .unwrap_or_else(|| "not installed".to_string());
    let web_server_running = web_cat.map(|c| c.running).unwrap_or(false);

    let php_cat = catalog.iter().find(|c| c.id == "php");
    let installed_php_versions: Vec<String> = php_cat
        .map(|c| {
            c.installed_versions
                .iter()
                .map(|v| v.version.clone())
                .collect()
        })
        .unwrap_or_default();

    let persisted_php = query_global_php_version_db(&db);
    let global_php_version = persisted_php
        .or_else(|| installed_php_versions.first().cloned())
        .unwrap_or_else(|| "8.4".to_string());

    let mut available_php_versions = installed_php_versions;
    if !available_php_versions.contains(&global_php_version) {
        available_php_versions.insert(0, global_php_version.clone());
    }

    let allocations = registry.list_allocations();
    let php_owner_prefix = format!("php:{global_php_version}");
    let php_fastcgi_port = allocations
        .iter()
        .find(|a| a.owner_kind == PortOwnerKind::PhpFpmPool && a.owner_id == php_owner_prefix)
        .or_else(|| {
            allocations
                .iter()
                .find(|a| a.owner_kind == PortOwnerKind::PhpFpmPool)
        })
        .map(|a| a.port)
        .unwrap_or(*PHP_FASTCGI_BAND.start());

    let php_xdebug_owner = format!("php:{global_php_version}:xdebug");
    let php_xdebug_port = allocations
        .iter()
        .find(|a| a.owner_kind == PortOwnerKind::PhpXdebugPool && a.owner_id == php_xdebug_owner)
        .or_else(|| {
            allocations
                .iter()
                .find(|a| a.owner_kind == PortOwnerKind::PhpXdebugPool)
        })
        .map(|a| a.port)
        .unwrap_or(*PHP_XDEBUG_BAND.start());

    let active_node_version = catalog
        .iter()
        .find(|c| c.id == "node")
        .and_then(|c| c.active_version.clone())
        .unwrap_or_else(|| "not installed".to_string());

    let mut framework_breakdown: BTreeMap<String, usize> = BTreeMap::new();
    for site in &sites {
        *framework_breakdown
            .entry(site.framework.clone())
            .or_insert(0) += 1;
    }

    const SECONDARY_RUNTIME_IDS: &[&str] = &[
        "bun", "deno", "go", "python", "java", "rust", "dotnet", "flutter",
    ];
    let secondary_runtimes: Vec<SecondaryRuntimeSummary> = SECONDARY_RUNTIME_IDS
        .iter()
        .filter_map(|&rt_id| {
            let cat = catalog.iter().find(|c| c.id == rt_id)?;
            Some(SecondaryRuntimeSummary {
                id: cat.id.clone(),
                name: cat.name.clone(),
                version: cat
                    .active_version
                    .clone()
                    .unwrap_or_else(|| "not installed".to_string()),
                installed: !cat.installed_versions.is_empty(),
            })
        })
        .collect();

    let services: Vec<DashboardServiceNode> = catalog
        .iter()
        .map(|cat| {
            let ver = cat
                .active_version
                .clone()
                .unwrap_or_else(|| "default".to_string());
            let cfg_path = config_path_for_service(&paths.data_dir, &cat.id, &ver)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut ports: Vec<u16> = cat.default_ports.values().copied().collect();
            ports.sort_unstable();
            ports.dedup();
            DashboardServiceNode {
                id: cat.id.clone(),
                name: cat.name.clone(),
                category: category_snake_case(cat.category).to_string(),
                version: cat
                    .active_version
                    .clone()
                    .unwrap_or_else(|| "not installed".to_string()),
                installed_versions: cat
                    .installed_versions
                    .iter()
                    .map(|v| v.version.clone())
                    .collect(),
                running: cat.running,
                pid: cat.pid,
                ports,
                memory_bytes: cat.memory_bytes,
                cpu_percent: cat.cpu_percent,
                config_path: cfg_path,
                data_dir_protected: cat.data_dir_protected,
            }
        })
        .collect();

    let running_services_count = services.iter().filter(|s| s.running).count();
    let total_services_count = services.len();

    Ok(DashboardTopologySnapshot {
        active_web_server,
        active_web_server_version,
        web_server_running,
        global_php_version,
        available_php_versions,
        php_fastcgi_port,
        php_xdebug_port,
        active_node_version,
        active_group_id,
        active_group_name,
        master_power_on: running_services_count > 0,
        running_services_count,
        total_services_count,
        helper_status,
        framework_breakdown,
        secondary_runtimes,
        services,
        sites,
        allocated_ports_count: allocations.len(),
    })
}

pub(crate) fn exec_dashboard_get_topology(
    state: &AppState,
) -> MyEnvResult<DashboardTopologySnapshot> {
    let ctx = BlockingPhase3Context::from_state(state);
    build_dashboard_topology_snapshot(&ctx)
}

pub(crate) fn exec_dashboard_switch_global_php(
    state: &AppState,
    version: String,
) -> MyEnvResult<DashboardActionResult> {
    let clean_ver = version.trim();
    validate_service_segment("version", clean_ver)?;

    let paths = MyEnvPaths::from_resolved(&state.resolved_paths);
    let settings = Settings::load_from_path(&paths.settings_file())?;
    let engine = default_vhost_engine_from_settings(&settings);

    let (affected_sites, affected_services) = {
        let db = state
            .db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        let mut registry = state
            .port_registry
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        let mut supervisor = state
            .process_supervisor
            .lock()
            .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

        persist_global_php_version_db(&db, &paths.data_dir, clean_ver)?;
        let fcgi_port = registry.allocate_php_fastcgi_port(clean_ver)?;
        let xdebug_port = registry.allocate_php_xdebug_port(clean_ver)?;

        let sites = SiteOrchestrator::list_sites(&db, Some(&mut supervisor))?;
        let mut regen_count = 0usize;
        for site in &sites {
            if matches!(site.site_type, SiteType::Php | SiteType::Parked)
                && site.php_version.is_none()
                && site.enabled
            {
                regenerate_site_vhost(&paths.data_dir, site, engine, fcgi_port, xdebug_port)?;
                regen_count += 1;
            }
        }

        // Reload active web server if currently supervised & running
        let mut svc_reloaded = 0usize;
        let web_id = settings.web.default_server.clone();
        let running_web = supervisor
            .list_processes()
            .into_iter()
            .find(|p| p.running && (p.id == web_id || p.id.starts_with(&format!("{web_id}:"))));
        if let Some(proc_info) = running_web {
            if let Some(web_ver) = proc_info.id.split(':').nth(1) {
                if state
                    .service_manager
                    .restart_service(
                        &paths.data_dir,
                        &web_id,
                        web_ver,
                        None,
                        &mut registry,
                        &mut supervisor,
                    )
                    .is_ok()
                {
                    svc_reloaded += 1;
                }
            }
        }

        (regen_count, svc_reloaded)
    };

    let topology = exec_dashboard_get_topology(state)?;
    Ok(DashboardActionResult {
        action: DashboardActionKind::SwitchGlobalPhp,
        affected_sites,
        affected_services,
        message: format!(
            "Switched Global PHP to {clean_ver} (regenerated {affected_sites} VHost(s))"
        ),
        topology,
    })
}

fn run_dashboard_reapply_all(ctx: &BlockingPhase3Context) -> MyEnvResult<DashboardActionResult> {
    let paths = MyEnvPaths::from_resolved(&ctx.resolved_paths);
    let settings = Settings::load_from_path(&paths.settings_file())?;
    let engine = default_vhost_engine_from_settings(&settings);

    let affected_sites = {
        let db = ctx
            .db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        let registry = ctx
            .port_registry
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        let mut supervisor = ctx
            .process_supervisor
            .lock()
            .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

        let allocations = registry.list_allocations();
        let fcgi_port = allocations
            .iter()
            .find(|a| a.owner_kind == PortOwnerKind::PhpFpmPool)
            .map(|a| a.port)
            .unwrap_or(*PHP_FASTCGI_BAND.start());
        let xdebug_port = allocations
            .iter()
            .find(|a| a.owner_kind == PortOwnerKind::PhpXdebugPool)
            .map(|a| a.port)
            .unwrap_or(*PHP_XDEBUG_BAND.start());

        let sites = SiteOrchestrator::list_sites(&db, Some(&mut supervisor))?;
        let mut count = 0usize;
        for site in &sites {
            if !site.enabled {
                continue;
            }
            if site.ssl_enabled {
                let certs_dir = paths.data_dir.join("certs");
                let cert_file = certs_dir.join("sites").join(format!("{}.crt", site.domain));
                if !cert_file.is_file() {
                    let _ = ctx
                        .ssl_manager
                        .issue_site_cert(&certs_dir, &site.domain, &[]);
                }
            }
            regenerate_site_vhost(&paths.data_dir, site, engine, fcgi_port, xdebug_port)?;
            count += 1;
        }
        count
    };

    let topology = build_dashboard_topology_snapshot(ctx)?;
    Ok(DashboardActionResult {
        action: DashboardActionKind::ReapplyAll,
        affected_sites,
        affected_services: 0,
        message: format!(
            "Reapplied VHost & SSL configurations for {affected_sites} active site(s)"
        ),
        topology,
    })
}

pub(crate) async fn exec_dashboard_reapply_all(
    state: &AppState,
) -> MyEnvResult<DashboardActionResult> {
    let ctx = BlockingPhase3Context::from_state(state);
    tokio::task::spawn_blocking(move || run_dashboard_reapply_all(&ctx))
        .await
        .map_err(|e| MyEnvError::internal(format!("Dashboard reapply task join failure: {e}")))?
}

fn run_dashboard_reload_all(ctx: &BlockingPhase3Context) -> MyEnvResult<DashboardActionResult> {
    let paths = MyEnvPaths::from_resolved(&ctx.resolved_paths);

    let affected_services = {
        let mut registry = ctx
            .port_registry
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        let mut supervisor = ctx
            .process_supervisor
            .lock()
            .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

        let running_pairs: Vec<(String, String)> = supervisor
            .list_processes()
            .into_iter()
            .filter(|p| p.running && !p.id.starts_with("site:"))
            .filter_map(|p| {
                let mut parts = p.id.split(':');
                let svc = parts.next()?.to_string();
                let ver = parts.next()?.to_string();
                Some((svc, ver))
            })
            .collect();

        let mut seen = HashSet::new();
        let mut reloaded = 0usize;
        for (svc_id, ver) in running_pairs {
            if !seen.insert((svc_id.clone(), ver.clone())) {
                continue;
            }
            if ctx
                .service_manager
                .restart_service(
                    &paths.data_dir,
                    &svc_id,
                    &ver,
                    None,
                    &mut registry,
                    &mut supervisor,
                )
                .is_ok()
            {
                reloaded += 1;
            }
        }
        reloaded
    };

    let topology = build_dashboard_topology_snapshot(ctx)?;
    Ok(DashboardActionResult {
        action: DashboardActionKind::ReloadAll,
        affected_sites: 0,
        affected_services,
        message: format!("Reloaded {affected_services} running service(s)"),
        topology,
    })
}

pub(crate) async fn exec_dashboard_reload_all(
    state: &AppState,
) -> MyEnvResult<DashboardActionResult> {
    let ctx = BlockingPhase3Context::from_state(state);
    tokio::task::spawn_blocking(move || run_dashboard_reload_all(&ctx))
        .await
        .map_err(|e| MyEnvError::internal(format!("Dashboard reload task join failure: {e}")))?
}

fn run_dashboard_stop_all(ctx: &BlockingPhase3Context) -> MyEnvResult<DashboardActionResult> {
    let (affected_services, affected_sites) = {
        let db = ctx
            .db
            .lock()
            .map_err(|_| MyEnvError::internal("SQLite database mutex poisoned"))?;
        let mut registry = ctx
            .port_registry
            .lock()
            .map_err(|_| MyEnvError::internal("Port registry mutex poisoned"))?;
        let mut supervisor = ctx
            .process_supervisor
            .lock()
            .map_err(|_| MyEnvError::internal("Process supervisor mutex poisoned"))?;

        let active = supervisor.list_processes();
        let svc_count = active
            .iter()
            .filter(|p| p.running && !p.id.starts_with("site:"))
            .count();
        let site_proc_ids: Vec<String> = active
            .iter()
            .filter(|p| p.running && p.id.starts_with("site:"))
            .map(|p| p.id.clone())
            .collect();
        let site_proc_count = site_proc_ids.len();

        // 1. Gracefully stop each running managed service via ServiceManager so dynamic
        //    GlobalPortRegistry allocations (e.g. PHP FastCGI/Xdebug pools) are cleanly released.
        let mut seen_services: HashSet<(String, Option<String>)> = HashSet::new();
        for proc_info in active
            .iter()
            .filter(|p| p.running && !p.id.starts_with("site:"))
        {
            if let Some((svc_id, ver_opt)) = parse_managed_service_id_and_version(&proc_info.id) {
                if seen_services.insert((svc_id.clone(), ver_opt.clone())) {
                    let _ = ctx.service_manager.stop_service(
                        &svc_id,
                        ver_opt.as_deref(),
                        &mut registry,
                        &mut supervisor,
                    );
                }
            }
        }

        // 2. Gracefully stop active per-site background processes.
        for sup_id in &site_proc_ids {
            let _ = supervisor.stop_managed(sup_id);
        }

        // 3. Sweep any remaining supervised processes cleanly.
        supervisor.stop_all();
        let _ = db.execute(
            "UPDATE site_processes SET pid = NULL, status = 'stopped' WHERE status != 'stopped'",
            [],
        );

        (svc_count, site_proc_count)
    };

    let topology = build_dashboard_topology_snapshot(ctx)?;
    Ok(DashboardActionResult {
        action: DashboardActionKind::StopAll,
        affected_sites,
        affected_services,
        message: format!(
            "Stopped {affected_services} service(s) and {affected_sites} site process(es)"
        ),
        topology,
    })
}

pub(crate) async fn exec_dashboard_stop_all(
    state: &AppState,
) -> MyEnvResult<DashboardActionResult> {
    let ctx = BlockingPhase3Context::from_state(state);
    tokio::task::spawn_blocking(move || run_dashboard_stop_all(&ctx))
        .await
        .map_err(|e| MyEnvError::internal(format!("Dashboard stop-all task join failure: {e}")))?
}

// ---------------------------------------------------------------------------
// Registered #[tauri::command] Handlers (All 53 Frozen Phase 3 Commands)
// ---------------------------------------------------------------------------

// --- Sites & Git (19) ---

#[tauri::command]
pub fn sites_list(state: State<'_, AppState>) -> MyEnvResult<Vec<SiteRecord>> {
    exec_sites_list(&state)
}

#[tauri::command]
pub fn sites_create(
    state: State<'_, AppState>,
    request: CreateSiteRequest,
) -> MyEnvResult<SiteProvisionResult> {
    exec_sites_create(&state, request)
}

#[tauri::command]
pub fn sites_update(
    state: State<'_, AppState>,
    request: UpdateSiteRequest,
) -> MyEnvResult<SiteProvisionResult> {
    exec_sites_update(&state, request)
}

#[tauri::command]
pub fn sites_delete(state: State<'_, AppState>, site_id: String) -> MyEnvResult<bool> {
    exec_sites_delete(&state, site_id)
}

#[tauri::command]
pub fn sites_park_dir(state: State<'_, AppState>, directory: String) -> MyEnvResult<ParkDirResult> {
    exec_sites_park_dir(&state, directory)
}

#[tauri::command]
pub fn sites_unpark_dir(state: State<'_, AppState>, directory: String) -> MyEnvResult<usize> {
    exec_sites_unpark_dir(&state, directory)
}

#[tauri::command]
pub fn sites_sync_myenv_json(
    state: State<'_, AppState>,
    site_id: String,
    team_config: Option<MyEnvProjectConfig>,
) -> MyEnvResult<SiteProjectConfigSyncResult> {
    exec_sites_sync_myenv_json(&state, site_id, team_config)
}

#[tauri::command]
pub fn sites_read_env_masked(
    state: State<'_, AppState>,
    site_id: String,
    reveal_keys: Option<Vec<String>>,
) -> MyEnvResult<SiteEnvDocument> {
    exec_sites_read_env_masked(&state, site_id, reveal_keys)
}

#[tauri::command]
pub fn sites_save_env_entries(
    state: State<'_, AppState>,
    site_id: String,
    entries: Vec<SaveEnvEntryInput>,
) -> MyEnvResult<SiteEnvDocument> {
    exec_sites_save_env_entries(&state, site_id, entries)
}

#[tauri::command]
pub fn sites_list_processes(
    state: State<'_, AppState>,
    site_id: String,
) -> MyEnvResult<Vec<SiteProcessRecord>> {
    exec_sites_list_processes(&state, site_id)
}

#[tauri::command]
pub fn sites_upsert_process(
    state: State<'_, AppState>,
    request: UpsertSiteProcessRequest,
) -> MyEnvResult<SiteProcessRecord> {
    exec_sites_upsert_process(&state, request)
}

#[tauri::command]
pub fn sites_control_process(
    state: State<'_, AppState>,
    site_id: String,
    process_id: String,
    action: String,
) -> MyEnvResult<SiteProcessRecord> {
    exec_sites_control_process(&state, site_id, process_id, action)
}

#[tauri::command]
pub fn sites_get_vhost(
    state: State<'_, AppState>,
    site_id: String,
    engine: Option<VhostEngine>,
    preset: Option<VhostRewritePreset>,
    ipv6_enabled: Option<bool>,
) -> MyEnvResult<SiteVhostDocument> {
    exec_sites_get_vhost(&state, site_id, engine, preset, ipv6_enabled)
}

#[tauri::command]
pub fn sites_save_vhost_template(
    state: State<'_, AppState>,
    site_id: String,
    engine: VhostEngine,
    content: String,
    preset: Option<VhostRewritePreset>,
    ipv6_enabled: Option<bool>,
) -> MyEnvResult<SiteVhostDocument> {
    exec_sites_save_vhost_template(&state, site_id, engine, content, preset, ipv6_enabled)
}

#[tauri::command]
pub async fn git_status(
    state: State<'_, AppState>,
    site_id: String,
) -> MyEnvResult<GitStatusReport> {
    exec_git_status(&state, site_id).await
}

#[tauri::command]
pub async fn git_stage_toggle(
    state: State<'_, AppState>,
    site_id: String,
    file_path: String,
    stage: bool,
) -> MyEnvResult<GitStatusReport> {
    exec_git_stage_toggle(&state, site_id, file_path, stage).await
}

#[tauri::command]
pub async fn git_commit(
    state: State<'_, AppState>,
    site_id: String,
    message: String,
) -> MyEnvResult<GitStatusReport> {
    exec_git_commit(&state, site_id, message).await
}

#[tauri::command]
pub async fn git_switch_branch(
    state: State<'_, AppState>,
    site_id: String,
    branch: String,
    create: bool,
) -> MyEnvResult<GitStatusReport> {
    exec_git_switch_branch(&state, site_id, branch, create).await
}

#[tauri::command]
pub async fn git_pull_push(
    state: State<'_, AppState>,
    site_id: String,
    action: String,
) -> MyEnvResult<GitStatusReport> {
    exec_git_pull_push(&state, site_id, action).await
}

// --- Startup Groups & Tray (11) ---

#[tauri::command]
pub fn startup_groups_list(state: State<'_, AppState>) -> MyEnvResult<Vec<StartupGroupRecord>> {
    exec_startup_groups_list(&state)
}

#[tauri::command]
pub fn startup_groups_save(
    state: State<'_, AppState>,
    request: SaveStartupGroupRequest,
) -> MyEnvResult<StartupGroupRecord> {
    exec_startup_groups_save(&state, request)
}

#[tauri::command]
pub fn startup_groups_delete(
    state: State<'_, AppState>,
    group_id: String,
    force_stop_if_running: Option<bool>,
) -> MyEnvResult<bool> {
    exec_startup_groups_delete(&state, group_id, force_stop_if_running)
}

#[tauri::command]
pub fn startup_groups_validate_conflicts(
    state: State<'_, AppState>,
    items: Vec<StartupGroupItemInput>,
) -> MyEnvResult<StartupGroupConflictReport> {
    exec_startup_groups_validate_conflicts(&state, items)
}

#[tauri::command]
pub async fn startup_groups_start(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: String,
) -> MyEnvResult<StartupGroupExecutionResult> {
    let res = exec_startup_groups_start(&state, group_id).await?;
    if let Ok(snap) = build_tray_state_snapshot(&state) {
        refresh_tray_ui(&app, &snap);
    }
    Ok(res)
}

#[tauri::command]
pub async fn startup_groups_stop(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: String,
) -> MyEnvResult<StartupGroupExecutionResult> {
    let res = exec_startup_groups_stop(&state, group_id).await?;
    if let Ok(snap) = build_tray_state_snapshot(&state) {
        refresh_tray_ui(&app, &snap);
    }
    Ok(res)
}

#[tauri::command]
pub fn startup_groups_set_default(
    app: AppHandle,
    state: State<'_, AppState>,
    group_id: String,
) -> MyEnvResult<StartupGroupRecord> {
    let res = exec_startup_groups_set_default(&state, group_id)?;
    if let Ok(snap) = build_tray_state_snapshot(&state) {
        refresh_tray_ui(&app, &snap);
    }
    Ok(res)
}

#[tauri::command]
pub fn tray_get_state(state: State<'_, AppState>) -> MyEnvResult<TrayStateSnapshot> {
    exec_tray_get_state(&state)
}

#[tauri::command]
pub fn tray_set_style(
    app: AppHandle,
    state: State<'_, AppState>,
    style: TrayStyle,
) -> MyEnvResult<TrayStateSnapshot> {
    let snap = exec_tray_set_style(&state, style)?;
    refresh_tray_ui(&app, &snap);
    Ok(snap)
}

#[tauri::command]
pub fn tray_show_main_window(app: AppHandle) -> MyEnvResult<()> {
    show_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn tray_quit_app(app: AppHandle) -> MyEnvResult<()> {
    quit_app_gracefully(&app);
    Ok(())
}

// --- Environment (9) ---

#[tauri::command]
pub fn environment_list_allowlist(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<MyEnvAllowlistEntry>> {
    exec_environment_list_allowlist(&state)
}

#[tauri::command]
pub fn environment_trust_project_dir(
    state: State<'_, AppState>,
    directory: String,
) -> MyEnvResult<MyEnvAllowlistEntry> {
    exec_environment_trust_project_dir(&state, directory)
}

#[tauri::command]
pub fn environment_remove_allowlist_dir(
    state: State<'_, AppState>,
    directory: String,
) -> MyEnvResult<bool> {
    exec_environment_remove_allowlist_dir(&state, directory)
}

#[tauri::command]
pub fn environment_inspect_shell_hooks(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<ShellHookStatus>> {
    exec_environment_inspect_shell_hooks(&state)
}

#[tauri::command]
pub fn environment_install_shell_hook(
    state: State<'_, AppState>,
    shell: ShellKind,
    approve_execution_policy: Option<bool>,
) -> MyEnvResult<ShellHookStatus> {
    exec_environment_install_shell_hook(&state, shell, approve_execution_policy)
}

#[tauri::command]
pub fn environment_uninstall_shell_hook(
    state: State<'_, AppState>,
    shell: ShellKind,
) -> MyEnvResult<ShellHookStatus> {
    exec_environment_uninstall_shell_hook(&state, shell)
}

#[tauri::command]
pub fn environment_list_path_entries(
    state: State<'_, AppState>,
) -> MyEnvResult<WindowsPathSnapshot> {
    exec_environment_list_path_entries(&state)
}

#[tauri::command]
pub async fn environment_save_user_path(
    state: State<'_, AppState>,
    entries: Vec<String>,
) -> MyEnvResult<WindowsPathSnapshot> {
    exec_environment_save_user_path(&state, entries).await
}

#[tauri::command]
pub fn environment_get_toolchains(
    state: State<'_, AppState>,
) -> MyEnvResult<Vec<DevToolchainSummary>> {
    exec_environment_get_toolchains(&state)
}

// --- Databases (9) ---

#[tauri::command]
pub fn databases_list_engines(state: State<'_, AppState>) -> MyEnvResult<Vec<DbEngineStatus>> {
    exec_databases_list_engines(&state)
}

#[tauri::command]
pub fn databases_list(
    state: State<'_, AppState>,
    engine: PortableDbEngineId,
) -> MyEnvResult<Vec<DatabaseItem>> {
    exec_databases_list(&state, engine)
}

#[tauri::command]
pub fn databases_create(
    state: State<'_, AppState>,
    engine: PortableDbEngineId,
    database_name: String,
    sqlite_path: Option<String>,
) -> MyEnvResult<DatabaseItem> {
    exec_databases_create(&state, engine, database_name, sqlite_path)
}

#[tauri::command]
pub async fn databases_drop_typed_confirm(
    state: State<'_, AppState>,
    engine: PortableDbEngineId,
    database_name: String,
    typed_confirm: String,
) -> MyEnvResult<DropDatabaseResult> {
    exec_databases_drop_typed_confirm(&state, engine, database_name, typed_confirm).await
}

#[tauri::command]
pub fn databases_list_snapshots(
    state: State<'_, AppState>,
    engine: Option<PortableDbEngineId>,
    database_name: Option<String>,
) -> MyEnvResult<Vec<DbSnapshotRecord>> {
    exec_databases_list_snapshots(&state, engine, database_name)
}

#[tauri::command]
pub async fn databases_create_snapshot(
    state: State<'_, AppState>,
    engine: PortableDbEngineId,
    database_name: String,
    label: String,
    site_id: Option<String>,
) -> MyEnvResult<DbSnapshotRecord> {
    exec_databases_create_snapshot(&state, engine, database_name, label, site_id).await
}

#[tauri::command]
pub async fn databases_restore_snapshot_safe(
    state: State<'_, AppState>,
    snapshot_id: String,
    auto_pre_restore_safety: bool,
) -> MyEnvResult<RestoreSnapshotResult> {
    exec_databases_restore_snapshot_safe(&state, snapshot_id, auto_pre_restore_safety).await
}

#[tauri::command]
pub fn databases_toggle_mongo_rs0(
    state: State<'_, AppState>,
    enabled: bool,
) -> MyEnvResult<DbEngineStatus> {
    exec_databases_toggle_mongo_rs0(&state, enabled)
}

#[tauri::command]
pub fn databases_open_admin_ui(
    state: State<'_, AppState>,
    engine: PortableDbEngineId,
    tool: AdminUiKind,
    database_name: Option<String>,
) -> MyEnvResult<AdminUiLaunchResult> {
    exec_databases_open_admin_ui(&state, engine, tool, database_name)
}

// --- Dashboard (5) ---

#[tauri::command]
pub fn dashboard_get_topology(
    state: State<'_, AppState>,
) -> MyEnvResult<DashboardTopologySnapshot> {
    exec_dashboard_get_topology(&state)
}

#[tauri::command]
pub fn dashboard_switch_global_php(
    state: State<'_, AppState>,
    version: String,
) -> MyEnvResult<DashboardActionResult> {
    exec_dashboard_switch_global_php(&state, version)
}

#[tauri::command]
pub async fn dashboard_reapply_all(
    state: State<'_, AppState>,
) -> MyEnvResult<DashboardActionResult> {
    exec_dashboard_reapply_all(&state).await
}

#[tauri::command]
pub async fn dashboard_reload_all(
    app: AppHandle,
    state: State<'_, AppState>,
) -> MyEnvResult<DashboardActionResult> {
    let res = exec_dashboard_reload_all(&state).await?;
    if let Ok(snap) = build_tray_state_snapshot(&state) {
        refresh_tray_ui(&app, &snap);
    }
    Ok(res)
}

#[tauri::command]
pub async fn dashboard_stop_all(
    app: AppHandle,
    state: State<'_, AppState>,
) -> MyEnvResult<DashboardActionResult> {
    let res = exec_dashboard_stop_all(&state).await?;
    if let Ok(snap) = build_tray_state_snapshot(&state) {
        refresh_tray_ui(&app, &snap);
    }
    Ok(res)
}
