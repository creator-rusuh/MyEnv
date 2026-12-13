use crate::core_drivers::validate_service_segment;
use crate::port_registry::{GlobalPortRegistry, PortProtocol};
use crate::service_manager::ServiceManager;
use crate::site_orchestrator::SiteOrchestrator;
use crate::supervisor::ProcessSupervisor;
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::{new_uuid_v4, utc_now_rfc3339};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

pub const DEFAULT_STARTUP_GROUP_ID: &str = "grp-laravel-core";
pub const DEFAULT_STARTUP_GROUP_NAME: &str = "Laravel Core";

/// Frozen Phase 3 IPC enum matching `StartupFailurePolicy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupFailurePolicy {
    #[default]
    Stop,
    Continue,
}

impl StartupFailurePolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Continue => "continue",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "continue" => Self::Continue,
            _ => Self::Stop,
        }
    }
}

/// Frozen Phase 3 IPC enum matching `StartupItemType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupItemType {
    ServiceVersion,
    SiteProject,
}

impl StartupItemType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ServiceVersion => "service_version",
            Self::SiteProject => "site_project",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "site_project" => Self::SiteProject,
            _ => Self::ServiceVersion,
        }
    }
}

/// Frozen Phase 3 IPC enum matching `StartupGroupItemRecord.runtimeState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupItemRuntimeState {
    Running,
    Stopped,
    Error,
}

/// Frozen Phase 3 IPC enum matching `StartupGroupExecutionResult.action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupGroupAction {
    Start,
    Stop,
}

/// Frozen Phase 3 IPC DTO matching `StartupGroupItemInput` (used by `save` & `validate_conflicts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupGroupItemInput {
    pub item_type: StartupItemType,
    pub target_id: String,
    #[serde(default)]
    pub version_tag: Option<String>,
}

/// Frozen Phase 3 IPC DTO matching `StartupGroupItemRecord`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupGroupItemRecord {
    pub id: String,
    pub group_id: String,
    pub item_type: StartupItemType,
    pub target_id: String,
    pub version_tag: Option<String>,
    pub sort_order: i64,
    pub resolved_ports: Vec<u16>,
    pub runtime_state: StartupItemRuntimeState,
}

/// Frozen Phase 3 IPC DTO matching `StartupGroupRecord`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupGroupRecord {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
    pub is_default: bool,
    pub failure_policy: StartupFailurePolicy,
    pub sort_order: i64,
    pub running_count: usize,
    pub total_count: usize,
    pub items: Vec<StartupGroupItemRecord>,
    pub created_at: String,
}

/// Frozen Phase 3 IPC DTO matching `SaveStartupGroupRequest`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveStartupGroupRequest {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub color: String,
    pub is_default: bool,
    pub failure_policy: StartupFailurePolicy,
    #[serde(default)]
    pub items: Vec<StartupGroupItemInput>,
}

/// Frozen Phase 3 IPC DTO matching `StartupGroupConflict`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupGroupConflict {
    pub port: u16,
    pub protocol: PortProtocol,
    pub left_item: String,
    pub right_item: String,
    pub reason: String,
}

/// Frozen Phase 3 IPC DTO matching `StartupGroupConflictReport`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupGroupConflictReport {
    pub has_conflicts: bool,
    pub conflicts: Vec<StartupGroupConflict>,
}

/// Frozen Phase 3 IPC DTO matching `StartupGroupStepResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupGroupStepResult {
    pub item_type: StartupItemType,
    pub target_id: String,
    pub version_tag: Option<String>,
    pub ok: bool,
    pub message: String,
}

/// Frozen Phase 3 IPC DTO matching `StartupGroupExecutionResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupGroupExecutionResult {
    pub group_id: String,
    pub group_name: String,
    pub action: StartupGroupAction,
    pub all_succeeded: bool,
    pub halted_early: bool,
    pub steps: Vec<StartupGroupStepResult>,
}

/// Stateless orchestrator for Startup Groups (`08`), pre-execution conflict detection,
/// ordered sequential start/stop honoring `failure_policy`, and operational delete guards.
#[derive(Debug, Default, Clone, Copy)]
pub struct StartupGroupManager;

impl StartupGroupManager {
    /// Seeds the default `"Laravel Core"` group if `startup_groups` is currently empty.
    pub fn ensure_default_group(conn: &Connection) -> MyEnvResult<()> {
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM startup_groups", [], |row| row.get(0))
            .map_err(|e| MyEnvError::internal(format!("Failed counting startup_groups: {e}")))?;
        if count > 0 {
            return Ok(());
        }

        let now = utc_now_rfc3339();
        conn.execute(
            "INSERT INTO startup_groups (id, name, description, color, is_default, failure_policy, sort_order, created_at)
             VALUES (?1, ?2, ?3, '#0284C7', 1, 'stop', 0, ?4)",
            params![
                DEFAULT_STARTUP_GROUP_ID,
                DEFAULT_STARTUP_GROUP_NAME,
                "Default local web stack: Nginx, PHP, MySQL, Redis, Mailpit",
                &now,
            ],
        )
        .map_err(|e| MyEnvError::internal(format!("Failed seeding default startup group: {e}")))?;

        let default_services = ["nginx", "php", "mysql", "redis", "mailpit"];
        for (idx, svc_id) in default_services.iter().enumerate() {
            let item_id = format!("sgi-default-{idx}");
            conn.execute(
                "INSERT INTO startup_group_items (id, group_id, item_type, target_id, version_tag, sort_order)
                 VALUES (?1, ?2, 'service_version', ?3, NULL, ?4)",
                params![&item_id, DEFAULT_STARTUP_GROUP_ID, svc_id, idx as i64],
            )
            .map_err(|e| MyEnvError::internal(format!("Failed seeding default group item: {e}")))?;
        }
        Ok(())
    }

    /// Lists all startup groups with live `runningCount`, `totalCount`, `resolvedPorts`, and
    /// `runtimeState` per item.
    pub fn list_groups(
        conn: &Connection,
        service_manager: &ServiceManager,
        supervisor: Option<&mut ProcessSupervisor>,
    ) -> MyEnvResult<Vec<StartupGroupRecord>> {
        Self::ensure_default_group(conn)?;
        let live_procs = supervisor
            .map(ProcessSupervisor::list_processes)
            .unwrap_or_default();

        let mut stmt = conn
            .prepare(
                "SELECT id, name, description, color, is_default, failure_policy, sort_order, created_at
                 FROM startup_groups
                 ORDER BY is_default DESC, sort_order ASC, name ASC",
            )
            .map_err(|e| MyEnvError::internal(format!("Failed preparing list_groups: {e}")))?;

        let rows = stmt
            .query_map([], |row| {
                let is_def: i64 = row.get(4)?;
                let policy_raw: String = row.get(5)?;
                Ok(StartupGroupRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                    color: row.get(3)?,
                    is_default: is_def != 0,
                    failure_policy: StartupFailurePolicy::from_db_str(&policy_raw),
                    sort_order: row.get(6)?,
                    running_count: 0,
                    total_count: 0,
                    items: Vec::new(),
                    created_at: row.get(7)?,
                })
            })
            .map_err(|e| MyEnvError::internal(format!("Failed querying startup_groups: {e}")))?;

        let mut groups = Vec::new();
        for row in rows {
            let mut grp = row
                .map_err(|e| MyEnvError::internal(format!("Failed decoding startup_group: {e}")))?;
            grp.items = load_group_items(conn, &grp.id, service_manager, &live_procs)?;
            grp.total_count = grp.items.len();
            grp.running_count = grp
                .items
                .iter()
                .filter(|i| i.runtime_state == StartupItemRuntimeState::Running)
                .count();
            groups.push(grp);
        }
        Ok(groups)
    }

    /// Fetches a single startup group by ID.
    pub fn get_group(
        conn: &Connection,
        service_manager: &ServiceManager,
        supervisor: Option<&mut ProcessSupervisor>,
        group_id: &str,
    ) -> MyEnvResult<StartupGroupRecord> {
        Self::ensure_default_group(conn)?;
        let live_procs = supervisor
            .map(ProcessSupervisor::list_processes)
            .unwrap_or_default();

        let mut grp = conn
            .query_row(
                "SELECT id, name, description, color, is_default, failure_policy, sort_order, created_at
                 FROM startup_groups
                 WHERE id = ?1",
                params![group_id],
                |row| {
                    let is_def: i64 = row.get(4)?;
                    let policy_raw: String = row.get(5)?;
                    Ok(StartupGroupRecord {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        description: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                        color: row.get(3)?,
                        is_default: is_def != 0,
                        failure_policy: StartupFailurePolicy::from_db_str(&policy_raw),
                        sort_order: row.get(6)?,
                        running_count: 0,
                        total_count: 0,
                        items: Vec::new(),
                        created_at: row.get(7)?,
                    })
                },
            )
            .optional()
            .map_err(|e| MyEnvError::internal(format!("Failed querying startup group: {e}")))?
            .ok_or_else(|| {
                MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!("Startup group '{group_id}' was not found"),
                )
            })?;

        grp.items = load_group_items(conn, &grp.id, service_manager, &live_procs)?;
        grp.total_count = grp.items.len();
        grp.running_count = grp
            .items
            .iter()
            .filter(|i| i.runtime_state == StartupItemRuntimeState::Running)
            .count();
        Ok(grp)
    }

    /// Creates or updates a startup group and its ordered items atomically inside a SQLite SAVEPOINT.
    pub fn save_group(
        conn: &Connection,
        service_manager: &ServiceManager,
        supervisor: Option<&mut ProcessSupervisor>,
        req: &SaveStartupGroupRequest,
    ) -> MyEnvResult<StartupGroupRecord> {
        let name = req.name.trim();
        if name.is_empty() || name.len() > 80 {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Startup group name must be 1..=80 characters",
            ));
        }

        let color = if req.color.trim().is_empty() {
            "#0284C7".to_string()
        } else {
            req.color.trim().to_string()
        };

        for item in &req.items {
            if item.target_id.trim().is_empty() {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Startup group item targetId cannot be empty",
                ));
            }
            if item.item_type == StartupItemType::ServiceVersion {
                validate_service_segment("service_id", &item.target_id)?;
                if let Some(ver) = item.version_tag.as_deref().filter(|v| !v.trim().is_empty()) {
                    validate_service_segment("version", ver)?;
                }
            }
        }

        let group_id = req
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("grp-{}", &new_uuid_v4().to_string()[..12]));

        conn.execute_batch("SAVEPOINT myenv_save_startup_group;")
            .map_err(|e| MyEnvError::internal(format!("Failed starting savepoint: {e}")))?;

        let tx_res = (|| -> MyEnvResult<()> {
            if req.is_default {
                conn.execute("UPDATE startup_groups SET is_default = 0", [])
                    .map_err(|e| {
                        MyEnvError::internal(format!("Failed clearing default group: {e}"))
                    })?;
            }

            let exists: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM startup_groups WHERE id = ?1",
                    params![&group_id],
                    |r| r.get(0),
                )
                .map_err(|e| {
                    MyEnvError::internal(format!("Failed checking group existence: {e}"))
                })?;

            if exists > 0 {
                conn.execute(
                    "UPDATE startup_groups
                     SET name = ?1, description = ?2, color = ?3, is_default = ?4, failure_policy = ?5
                     WHERE id = ?6",
                    params![
                        name,
                        req.description.trim(),
                        &color,
                        i64::from(req.is_default),
                        req.failure_policy.as_str(),
                        &group_id,
                    ],
                )
                .map_err(|e| MyEnvError::internal(format!("Failed updating startup group: {e}")))?;
            } else {
                let next_order: i64 = conn
                    .query_row(
                        "SELECT COALESCE(MAX(sort_order) + 1, 0) FROM startup_groups",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                let now = utc_now_rfc3339();
                conn.execute(
                    "INSERT INTO startup_groups (id, name, description, color, is_default, failure_policy, sort_order, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        &group_id,
                        name,
                        req.description.trim(),
                        &color,
                        i64::from(req.is_default),
                        req.failure_policy.as_str(),
                        next_order,
                        &now,
                    ],
                )
                .map_err(|e| MyEnvError::internal(format!("Failed inserting startup group: {e}")))?;
            }

            conn.execute(
                "DELETE FROM startup_group_items WHERE group_id = ?1",
                params![&group_id],
            )
            .map_err(|e| MyEnvError::internal(format!("Failed clearing group items: {e}")))?;

            for (idx, item) in req.items.iter().enumerate() {
                let item_id = format!("sgi-{}", &new_uuid_v4().to_string()[..12]);
                let clean_ver = item
                    .version_tag
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                conn.execute(
                    "INSERT INTO startup_group_items (id, group_id, item_type, target_id, version_tag, sort_order)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        &item_id,
                        &group_id,
                        item.item_type.as_str(),
                        item.target_id.trim(),
                        clean_ver,
                        idx as i64,
                    ],
                )
                .map_err(|e| MyEnvError::internal(format!("Failed inserting group item: {e}")))?;
            }
            Ok(())
        })();

        match tx_res {
            Ok(()) => {
                conn.execute_batch("RELEASE SAVEPOINT myenv_save_startup_group;")
                    .map_err(|e| {
                        MyEnvError::internal(format!("Failed committing savepoint: {e}"))
                    })?;
            }
            Err(err) => {
                let _ = conn.execute_batch(
                    "ROLLBACK TO SAVEPOINT myenv_save_startup_group; \
                     RELEASE SAVEPOINT myenv_save_startup_group;",
                );
                return Err(err);
            }
        }

        Self::get_group(conn, service_manager, supervisor, &group_id)
    }

    /// Marks `group_id` as the unique default startup group.
    pub fn set_default_group(
        conn: &Connection,
        service_manager: &ServiceManager,
        supervisor: Option<&mut ProcessSupervisor>,
        group_id: &str,
    ) -> MyEnvResult<StartupGroupRecord> {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM startup_groups WHERE id = ?1",
                params![group_id],
                |r| r.get(0),
            )
            .map_err(|e| MyEnvError::internal(format!("Failed checking startup group: {e}")))?;
        if exists == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Startup group '{group_id}' was not found"),
            ));
        }

        conn.execute("UPDATE startup_groups SET is_default = 0", [])
            .map_err(|e| MyEnvError::internal(format!("Failed resetting default group: {e}")))?;
        conn.execute(
            "UPDATE startup_groups SET is_default = 1 WHERE id = ?1",
            params![group_id],
        )
        .map_err(|e| MyEnvError::internal(format!("Failed setting default group: {e}")))?;

        Self::get_group(conn, service_manager, supervisor, group_id)
    }

    /// Validates port collisions and exclusive single-instance web server conflicts (`nginx` +
    /// `apache` + `caddy`) across `items` and `GlobalPortRegistry` BEFORE execution.
    pub fn validate_conflicts(
        conn: &Connection,
        service_manager: &ServiceManager,
        registry: &GlobalPortRegistry,
        items: &[StartupGroupItemInput],
    ) -> MyEnvResult<StartupGroupConflictReport> {
        let mut conflicts = Vec::new();
        let mut seen_conflicts: HashSet<(u16, String, String)> = HashSet::new();

        // 1. Check exclusive single-instance group collisions (e.g., nginx + apache + caddy)
        let mut exclusive_groups: BTreeMap<String, Vec<(String, Vec<u16>)>> = BTreeMap::new();
        for item in items {
            if item.item_type != StartupItemType::ServiceVersion {
                continue;
            }
            if let Some(entry) = service_manager.manifest().find_service(&item.target_id) {
                if entry.exclusive_single_instance {
                    let ports: Vec<u16> = entry.default_ports.values().copied().collect();
                    exclusive_groups
                        .entry(entry.port_registry_group.clone())
                        .or_default()
                        .push((entry.id.clone(), ports));
                }
            }
        }

        for (group_name, members) in &exclusive_groups {
            if members.len() > 1 {
                for i in 0..members.len() {
                    for j in (i + 1)..members.len() {
                        let (left_id, left_ports) = &members[i];
                        let (right_id, _) = &members[j];
                        if left_id == right_id {
                            continue;
                        }
                        let port = left_ports.first().copied().unwrap_or(80);
                        let dedup_key = (port, left_id.clone(), right_id.clone());
                        if seen_conflicts.insert(dedup_key) {
                            conflicts.push(StartupGroupConflict {
                                port,
                                protocol: PortProtocol::Tcp,
                                left_item: left_id.clone(),
                                right_item: right_id.clone(),
                                reason: format!(
                                    "Exclusive single-instance conflict ({group_name}): '{left_id}' and '{right_id}' cannot run simultaneously"
                                ),
                            });
                        }
                    }
                }
            }
        }

        // 2. Check port-level collisions within items AND against GlobalPortRegistry
        let mut claimed_in_group: BTreeMap<(u16, PortProtocol), String> = BTreeMap::new();
        for item in items {
            let label = item_display_label(item);
            let ports = resolve_item_ports(conn, service_manager, item.item_type, &item.target_id);
            for port in ports {
                let proto = if item.target_id == "dns" && port == 53 {
                    PortProtocol::Udp
                } else {
                    PortProtocol::Tcp
                };

                // Check collision against another item inside this startup group
                if let Some(prev_label) = claimed_in_group.get(&(port, proto)) {
                    if prev_label != &label {
                        let dedup_key = (port, prev_label.clone(), label.clone());
                        if seen_conflicts.insert(dedup_key) {
                            conflicts.push(StartupGroupConflict {
                                port,
                                protocol: proto,
                                left_item: prev_label.clone(),
                                right_item: label.clone(),
                                reason: format!(
                                    "Port {port} collision between '{prev_label}' and '{label}' inside the same Startup Group"
                                ),
                            });
                        }
                    }
                } else {
                    claimed_in_group.insert((port, proto), label.clone());
                }

                // Check collision against GlobalPortRegistry owner (when owned by a DIFFERENT service/module)
                if let Some(alloc) = registry.check_conflict(port, proto) {
                    let owned_by_self = match item.item_type {
                        StartupItemType::ServiceVersion => {
                            alloc.owner_id == item.target_id
                                || alloc.owner_id.starts_with(&format!("{}:", item.target_id))
                        }
                        StartupItemType::SiteProject => {
                            alloc.owner_id == format!("site:{}", item.target_id)
                        }
                    };
                    if !owned_by_self {
                        let dedup_key = (port, label.clone(), alloc.owner_id.clone());
                        if seen_conflicts.insert(dedup_key) {
                            conflicts.push(StartupGroupConflict {
                                port,
                                protocol: proto,
                                left_item: label.clone(),
                                right_item: alloc.owner_id.clone(),
                                reason: format!(
                                    "Port {port} required by '{label}' is already reserved in GlobalPortRegistry by '{}'",
                                    alloc.owner_id
                                ),
                            });
                        }
                    }
                }
            }
        }

        Ok(StartupGroupConflictReport {
            has_conflicts: !conflicts.is_empty(),
            conflicts,
        })
    }

    /// Starts all items in `group_id` sequentially in `sort_order`, validating conflicts upfront
    /// and honoring `failure_policy` (`stop` halts on first error; `continue` proceeds).
    pub fn start_group(
        conn: &Connection,
        data_dir: &Path,
        service_manager: &ServiceManager,
        registry: &mut GlobalPortRegistry,
        supervisor: &mut ProcessSupervisor,
        group_id: &str,
    ) -> MyEnvResult<StartupGroupExecutionResult> {
        let group = Self::get_group(conn, service_manager, Some(supervisor), group_id)?;

        let inputs: Vec<StartupGroupItemInput> = group
            .items
            .iter()
            .map(|i| StartupGroupItemInput {
                item_type: i.item_type,
                target_id: i.target_id.clone(),
                version_tag: i.version_tag.clone(),
            })
            .collect();
        let report = Self::validate_conflicts(conn, service_manager, registry, &inputs)?;
        if report.has_conflicts {
            let summary = report
                .conflicts
                .iter()
                .map(|c| c.reason.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                format!(
                    "Startup Group '{}' has blocking conflicts: {summary}",
                    group.name
                ),
            )
            .with_hint(
                "Resolve port or exclusive web server conflicts before starting the group.",
            ));
        }

        let mut steps = Vec::with_capacity(group.items.len());
        let mut all_succeeded = true;
        let mut halted_early = false;

        for item in &group.items {
            let step_res = match item.item_type {
                StartupItemType::ServiceVersion => {
                    start_service_item(data_dir, service_manager, registry, supervisor, item)
                }
                StartupItemType::SiteProject => start_site_item(conn, supervisor, item),
            };

            match step_res {
                Ok(msg) => steps.push(StartupGroupStepResult {
                    item_type: item.item_type,
                    target_id: item.target_id.clone(),
                    version_tag: item.version_tag.clone(),
                    ok: true,
                    message: msg,
                }),
                Err(err) => {
                    all_succeeded = false;
                    steps.push(StartupGroupStepResult {
                        item_type: item.item_type,
                        target_id: item.target_id.clone(),
                        version_tag: item.version_tag.clone(),
                        ok: false,
                        message: err.message,
                    });
                    if group.failure_policy == StartupFailurePolicy::Stop {
                        halted_early = true;
                        break;
                    }
                }
            }
        }

        Ok(StartupGroupExecutionResult {
            group_id: group.id,
            group_name: group.name,
            action: StartupGroupAction::Start,
            all_succeeded,
            halted_early,
            steps,
        })
    }

    /// Stops all items in `group_id` sequentially in reverse `sort_order` (LIFO teardown).
    pub fn stop_group(
        conn: &Connection,
        service_manager: &ServiceManager,
        registry: &mut GlobalPortRegistry,
        supervisor: &mut ProcessSupervisor,
        group_id: &str,
    ) -> MyEnvResult<StartupGroupExecutionResult> {
        let group = Self::get_group(conn, service_manager, Some(supervisor), group_id)?;

        let mut steps = Vec::with_capacity(group.items.len());
        let mut all_succeeded = true;
        let mut halted_early = false;

        for item in group.items.iter().rev() {
            let step_res = match item.item_type {
                StartupItemType::ServiceVersion => service_manager
                    .stop_service(
                        &item.target_id,
                        item.version_tag.as_deref(),
                        registry,
                        supervisor,
                    )
                    .map(|r| r.message),
                StartupItemType::SiteProject => stop_site_item(conn, supervisor, item),
            };

            match step_res {
                Ok(msg) => steps.push(StartupGroupStepResult {
                    item_type: item.item_type,
                    target_id: item.target_id.clone(),
                    version_tag: item.version_tag.clone(),
                    ok: true,
                    message: msg,
                }),
                Err(err) => {
                    all_succeeded = false;
                    steps.push(StartupGroupStepResult {
                        item_type: item.item_type,
                        target_id: item.target_id.clone(),
                        version_tag: item.version_tag.clone(),
                        ok: false,
                        message: err.message,
                    });
                    if group.failure_policy == StartupFailurePolicy::Stop {
                        halted_early = true;
                        break;
                    }
                }
            }
        }

        Ok(StartupGroupExecutionResult {
            group_id: group.id,
            group_name: group.name,
            action: StartupGroupAction::Stop,
            all_succeeded,
            halted_early,
            steps,
        })
    }

    /// Deletes a startup group. Refuses deleting the Default group while it has running items
    /// unless `force_stop_if_running == true` (stopping it first cleanly).
    pub fn delete_group(
        conn: &Connection,
        service_manager: &ServiceManager,
        registry: &mut GlobalPortRegistry,
        supervisor: &mut ProcessSupervisor,
        group_id: &str,
        force_stop_if_running: bool,
    ) -> MyEnvResult<bool> {
        let group = Self::get_group(conn, service_manager, Some(supervisor), group_id)?;

        if group.is_default && group.running_count > 0 {
            if !force_stop_if_running {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Refused deleting running Default Startup Group '{}' ({} active item(s))",
                        group.name, group.running_count
                    ),
                )
                .with_hint(
                    "Stop the running Default Startup Group first, or confirm forceStopIfRunning.",
                ));
            }
            let _ = Self::stop_group(conn, service_manager, registry, supervisor, group_id)?;
        }

        let affected = conn
            .execute(
                "DELETE FROM startup_groups WHERE id = ?1",
                params![group_id],
            )
            .map_err(|e| MyEnvError::internal(format!("Failed deleting startup group: {e}")))?;

        if affected > 0 && group.is_default {
            // Promote another existing group to default if any remains
            let next_id: Option<String> = conn
                .query_row(
                    "SELECT id FROM startup_groups ORDER BY sort_order ASC, created_at ASC LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()
                .unwrap_or(None);
            if let Some(new_default_id) = next_id {
                let _ = conn.execute(
                    "UPDATE startup_groups SET is_default = 1 WHERE id = ?1",
                    params![new_default_id],
                );
            }
        }

        Ok(affected > 0)
    }
}

fn start_service_item(
    data_dir: &Path,
    service_manager: &ServiceManager,
    registry: &mut GlobalPortRegistry,
    supervisor: &mut ProcessSupervisor,
    item: &StartupGroupItemRecord,
) -> MyEnvResult<String> {
    let already_running = is_item_running_in_supervisor(
        &supervisor.list_processes(),
        StartupItemType::ServiceVersion,
        &item.target_id,
        item.version_tag.as_deref(),
    );
    if already_running {
        return Ok(format!("{} is already running", item.target_id));
    }

    let version = match item.version_tag.as_deref().filter(|v| !v.trim().is_empty()) {
        Some(v) => v.to_string(),
        None => {
            let installed = service_manager.list_installed(data_dir, Some(&item.target_id))?;
            installed
                .first()
                .map(|v| v.version.clone())
                .ok_or_else(|| {
                    MyEnvError::new(
                        ErrorCode::ErrProcessStartFailed,
                        format!(
                            "No installed version found for service '{}'",
                            item.target_id
                        ),
                    )
                })?
        }
    };

    let res = service_manager.start_service(
        data_dir,
        &item.target_id,
        &version,
        None,
        registry,
        supervisor,
    )?;
    Ok(res.message)
}

fn start_site_item(
    conn: &Connection,
    supervisor: &mut ProcessSupervisor,
    item: &StartupGroupItemRecord,
) -> MyEnvResult<String> {
    let site = SiteOrchestrator::get_site(conn, &item.target_id, None)?;
    let procs = SiteOrchestrator::list_processes(conn, Some(supervisor), &site.id)?;
    let mut started = 0usize;
    for proc_rec in procs {
        if proc_rec.auto_start {
            let _ = SiteOrchestrator::control_process(
                conn,
                supervisor,
                &site.id,
                &proc_rec.id,
                "start",
            )?;
            started += 1;
        }
    }
    Ok(format!(
        "Activated site '{}' ({started} auto-start worker(s) started)",
        site.domain
    ))
}

fn stop_site_item(
    conn: &Connection,
    supervisor: &mut ProcessSupervisor,
    item: &StartupGroupItemRecord,
) -> MyEnvResult<String> {
    let procs = SiteOrchestrator::list_processes(conn, Some(supervisor), &item.target_id)?;
    let mut stopped = 0usize;
    for proc_rec in procs {
        if proc_rec.pid.is_some() {
            let _ = SiteOrchestrator::control_process(
                conn,
                supervisor,
                &item.target_id,
                &proc_rec.id,
                "stop",
            )?;
            stopped += 1;
        }
    }
    Ok(format!(
        "Stopped {stopped} worker(s) for site '{}'",
        item.target_id
    ))
}

fn load_group_items(
    conn: &Connection,
    group_id: &str,
    service_manager: &ServiceManager,
    live_procs: &[crate::supervisor::SupervisedProcessInfo],
) -> MyEnvResult<Vec<StartupGroupItemRecord>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, group_id, item_type, target_id, version_tag, sort_order
             FROM startup_group_items
             WHERE group_id = ?1
             ORDER BY sort_order ASC, id ASC",
        )
        .map_err(|e| MyEnvError::internal(format!("Failed preparing group items query: {e}")))?;

    let rows = stmt
        .query_map(params![group_id], |row| {
            let item_type_raw: String = row.get(2)?;
            let item_type = StartupItemType::from_db_str(&item_type_raw);
            let target_id: String = row.get(3)?;
            let version_tag: Option<String> = row.get(4)?;
            Ok(StartupGroupItemRecord {
                id: row.get(0)?,
                group_id: row.get(1)?,
                item_type,
                target_id,
                version_tag,
                sort_order: row.get(5)?,
                resolved_ports: Vec::new(),
                runtime_state: StartupItemRuntimeState::Stopped,
            })
        })
        .map_err(|e| MyEnvError::internal(format!("Failed querying group items: {e}")))?;

    let mut out = Vec::new();
    for row in rows {
        let mut item =
            row.map_err(|e| MyEnvError::internal(format!("Failed decoding group item: {e}")))?;
        item.resolved_ports =
            resolve_item_ports(conn, service_manager, item.item_type, &item.target_id);
        let running = is_item_running_in_supervisor(
            live_procs,
            item.item_type,
            &item.target_id,
            item.version_tag.as_deref(),
        );
        item.runtime_state = if running {
            StartupItemRuntimeState::Running
        } else {
            StartupItemRuntimeState::Stopped
        };
        out.push(item);
    }
    Ok(out)
}

fn resolve_item_ports(
    conn: &Connection,
    service_manager: &ServiceManager,
    item_type: StartupItemType,
    target_id: &str,
) -> Vec<u16> {
    match item_type {
        StartupItemType::ServiceVersion => service_manager
            .manifest()
            .find_service(target_id)
            .map(|e| e.default_ports.values().copied().collect())
            .unwrap_or_default(),
        StartupItemType::SiteProject => conn
            .query_row(
                "SELECT dev_port FROM sites WHERE id = ?1",
                params![target_id],
                |r| r.get::<_, Option<i64>>(0),
            )
            .optional()
            .ok()
            .flatten()
            .flatten()
            .and_then(|p| u16::try_from(p).ok())
            .map(|p| vec![p])
            .unwrap_or_default(),
    }
}

fn is_item_running_in_supervisor(
    live_procs: &[crate::supervisor::SupervisedProcessInfo],
    item_type: StartupItemType,
    target_id: &str,
    version_tag: Option<&str>,
) -> bool {
    live_procs.iter().any(|p| {
        if !p.running {
            return false;
        }
        match item_type {
            StartupItemType::ServiceVersion => match version_tag {
                Some(ver) => {
                    let prefix = format!("{target_id}:{ver}");
                    p.id == prefix || p.id.starts_with(&format!("{prefix}:"))
                }
                None => p.id == target_id || p.id.starts_with(&format!("{target_id}:")),
            },
            StartupItemType::SiteProject => p.id.starts_with(&format!("site:{target_id}:")),
        }
    })
}

fn item_display_label(item: &StartupGroupItemInput) -> String {
    match (&item.item_type, &item.version_tag) {
        (StartupItemType::ServiceVersion, Some(ver)) if !ver.trim().is_empty() => {
            format!("{}@{ver}", item.target_id)
        }
        (StartupItemType::ServiceVersion, _) => item.target_id.clone(),
        (StartupItemType::SiteProject, _) => format!("site:{}", item.target_id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port_registry::{PortBandTag, PortOwnerKind};
    use crate::supervisor::is_pid_running;
    use myenv_core::db::sqlite_runner::run_migrations_in_memory;
    use myenv_core::platform::NonShellCommand;
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn seeds_laravel_core_and_detects_exclusive_webserver_and_registry_conflicts() {
        let conn = run_migrations_in_memory().unwrap();
        let mgr = ServiceManager::embedded().unwrap();
        let mut sup = ProcessSupervisor::new().unwrap();

        let groups = StartupGroupManager::list_groups(&conn, &mgr, Some(&mut sup)).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, DEFAULT_STARTUP_GROUP_NAME);
        assert!(groups[0].is_default);
        assert_eq!(groups[0].total_count, 5);

        // 1. Exclusive web servers conflict (`nginx` + `apache`)
        let registry = GlobalPortRegistry::with_v1_defaults();
        let web_conflict = StartupGroupManager::validate_conflicts(
            &conn,
            &mgr,
            &registry,
            &[
                StartupGroupItemInput {
                    item_type: StartupItemType::ServiceVersion,
                    target_id: "nginx".to_string(),
                    version_tag: None,
                },
                StartupGroupItemInput {
                    item_type: StartupItemType::ServiceVersion,
                    target_id: "apache".to_string(),
                    version_tag: None,
                },
            ],
        )
        .unwrap();
        assert!(web_conflict.has_conflicts);
        assert!(web_conflict
            .conflicts
            .iter()
            .any(|c| c.reason.contains("Exclusive single-instance")));

        // 2. GlobalPortRegistry conflict (custom module holds :8080 vs httpserver)
        let mut reg2 = GlobalPortRegistry::with_v1_defaults();
        reg2.reserve(
            8080,
            PortProtocol::Tcp,
            PortOwnerKind::CustomModule,
            "my-custom-api",
            PortBandTag::Core,
            false,
        )
        .unwrap();
        let reg_conflict = StartupGroupManager::validate_conflicts(
            &conn,
            &mgr,
            &reg2,
            &[StartupGroupItemInput {
                item_type: StartupItemType::ServiceVersion,
                target_id: "httpserver".to_string(),
                version_tag: None,
            }],
        )
        .unwrap();
        assert!(reg_conflict.has_conflicts);
        assert!(reg_conflict
            .conflicts
            .iter()
            .any(|c| c.port == 8080 && c.right_item == "my-custom-api"));
    }

    #[test]
    fn start_group_honors_stop_vs_continue_failure_policy() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-sg-pol-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        let conn = run_migrations_in_memory().unwrap();
        let mgr = ServiceManager::embedded().unwrap();
        let mut reg = GlobalPortRegistry::with_v1_defaults();
        let mut sup = ProcessSupervisor::new().unwrap();

        // Save group with failure_policy = Stop (neither mysql nor redis installed -> both fail)
        let stop_grp = StartupGroupManager::save_group(
            &conn,
            &mgr,
            Some(&mut sup),
            &SaveStartupGroupRequest {
                id: None,
                name: "Stop Policy Group".to_string(),
                description: "Halts on first failure".to_string(),
                color: "#EF4444".to_string(),
                is_default: false,
                failure_policy: StartupFailurePolicy::Stop,
                items: vec![
                    StartupGroupItemInput {
                        item_type: StartupItemType::ServiceVersion,
                        target_id: "mysql".to_string(),
                        version_tag: Some("8.4.5".to_string()),
                    },
                    StartupGroupItemInput {
                        item_type: StartupItemType::ServiceVersion,
                        target_id: "redis".to_string(),
                        version_tag: Some("7.4.2".to_string()),
                    },
                ],
            },
        )
        .unwrap();

        let res_stop =
            StartupGroupManager::start_group(&conn, &dir.0, &mgr, &mut reg, &mut sup, &stop_grp.id)
                .unwrap();
        assert!(!res_stop.all_succeeded);
        assert!(res_stop.halted_early);
        assert_eq!(res_stop.steps.len(), 1);
        assert!(!res_stop.steps[0].ok);

        // Save group with failure_policy = Continue -> runs BOTH items despite first failure
        let cont_grp = StartupGroupManager::save_group(
            &conn,
            &mgr,
            Some(&mut sup),
            &SaveStartupGroupRequest {
                id: None,
                name: "Continue Policy Group".to_string(),
                description: "Continues past failures".to_string(),
                color: "#10B981".to_string(),
                is_default: false,
                failure_policy: StartupFailurePolicy::Continue,
                items: vec![
                    StartupGroupItemInput {
                        item_type: StartupItemType::ServiceVersion,
                        target_id: "mysql".to_string(),
                        version_tag: Some("8.4.5".to_string()),
                    },
                    StartupGroupItemInput {
                        item_type: StartupItemType::ServiceVersion,
                        target_id: "redis".to_string(),
                        version_tag: Some("7.4.2".to_string()),
                    },
                ],
            },
        )
        .unwrap();

        let res_cont =
            StartupGroupManager::start_group(&conn, &dir.0, &mgr, &mut reg, &mut sup, &cont_grp.id)
                .unwrap();
        assert!(!res_cont.all_succeeded);
        assert!(!res_cont.halted_early);
        assert_eq!(res_cont.steps.len(), 2);
        assert!(!res_cont.steps[0].ok);
        assert!(!res_cont.steps[1].ok);
    }

    #[test]
    fn running_default_group_delete_guard_blocks_unless_force_stop() {
        let conn = run_migrations_in_memory().unwrap();
        let mgr = ServiceManager::embedded().unwrap();
        let mut reg = GlobalPortRegistry::with_v1_defaults();
        let mut sup = ProcessSupervisor::new().unwrap();

        StartupGroupManager::ensure_default_group(&conn).unwrap();

        // Spawn a benign supervised process tagged as `nginx:1.27.4` so Default group is Running
        let ping = NonShellCommand::new(r"C:\Windows\System32\ping.exe")
            .unwrap()
            .args(["-n", "30", "127.0.0.1"])
            .unwrap();
        let spawned = sup.spawn_managed("nginx:1.27.4", &ping).unwrap();
        assert!(is_pid_running(spawned.pid));

        // Refused without force_stop_if_running
        let err = StartupGroupManager::delete_group(
            &conn,
            &mgr,
            &mut reg,
            &mut sup,
            DEFAULT_STARTUP_GROUP_ID,
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(is_pid_running(spawned.pid));

        // Succeeds with force_stop_if_running = true and stops the running process first
        let deleted = StartupGroupManager::delete_group(
            &conn,
            &mgr,
            &mut reg,
            &mut sup,
            DEFAULT_STARTUP_GROUP_ID,
            true,
        )
        .unwrap();
        assert!(deleted);
        assert!(!is_pid_running(spawned.pid));
    }
}
