use crate::core_drivers::{
    build_all_drivers, build_php_pool_specs, build_service_start_spec, config_format_for_service,
    config_path_for_service, db_data_dir, generate_default_config_content, is_phase2_core_service,
    service_install_dir, validate_service_segment, visual_config_schema_for_service,
    CoreServiceDriver, DEFAULT_PHP_FCGI_WORKERS,
};
use crate::driver::{
    InstalledVersion, PlatformSupport, ServiceCategory, ServiceDriver, VisualConfigField,
};
use crate::manifest::{ServiceManifest, ServiceManifestEntry};
use crate::port_inspector::{
    diagnose_port_conflicts, inspect_live_tcp_ports, LivePortOwner, PortConflictDiagnosis,
};
use crate::port_registry::{GlobalPortRegistry, PortBandTag, PortOwnerKind, PortProtocol};
use crate::supervisor::ProcessSupervisor;
use myenv_core::config_patcher::{
    backup_path_for, patch_ini_directives_with_section,
    revert_last_valid_config as revert_config_file, save_config_with_backup,
    validate_config_syntax, ConfigDiagnostic, ConfigFormat, DiagnosticSeverity, IniCstDocument,
    MAX_CONFIG_RAW_BYTES,
};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use myenv_core::paths::{is_metadata_reparse_or_symlink, validate_local_path_no_reparse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// High-level runtime status surfaced on catalog cards (`#11 Services`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceRuntimeState {
    Running,
    Stopped,
    Starting,
    Restarting,
    Error,
    Degraded,
    Unsupported,
}

/// Canonical catalog DTO returned by `services:list_catalog` (`#11 Services`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCatalogItem {
    pub id: String,
    pub name: String,
    pub category: ServiceCategory,
    pub phase2_core: bool,
    pub exclusive_single_instance: bool,
    pub platform_support: PlatformSupport,
    pub installable: bool,
    pub default_ports: BTreeMap<String, u16>,
    pub port_registry_group: String,
    pub dependencies: Vec<String>,
    pub windows_notes: String,
    pub installed_versions: Vec<InstalledVersion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_version: Option<String>,
    pub runtime_state: ServiceRuntimeState,
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub data_dir_protected: bool,
}

/// Visual form field paired with its live value extracted from the service configuration file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualConfigFieldValue {
    pub key: String,
    pub label: String,
    pub field_type: String,
    pub value: String,
    pub default_value: String,
    pub description: String,
}

/// Dual-Mode Config Editor (`22`, `44`) payload pairing raw CodeMirror 6 content with visual fields
/// and live syntax diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceConfigDocument {
    pub service_id: String,
    pub version: String,
    pub config_path: PathBuf,
    pub backup_path: PathBuf,
    pub has_backup: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_valid_backup_at: Option<String>,
    pub format: ConfigFormat,
    pub raw_content: String,
    pub raw_only: bool,
    pub diagnostics: Vec<ConfigDiagnostic>,
    pub visual_fields: Vec<VisualConfigFieldValue>,
}

/// Result returned when applying visual form edits via the lossless CST span-patcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigPatchResult {
    pub service_id: String,
    pub version: String,
    pub raw_content: String,
    pub raw_only: bool,
    pub diagnostics: Vec<ConfigDiagnostic>,
    pub updated_keys: Vec<String>,
    pub inserted_keys: Vec<String>,
    pub visual_fields: Vec<VisualConfigFieldValue>,
}

/// Result returned by [`ServiceManager::validate_and_save_config`], including automatic rollback
/// telemetry if `auto_restart` fails (`AC-SVC-03`, screen `44`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSaveResult {
    pub service_id: String,
    pub version: String,
    pub config_path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_path: Option<PathBuf>,
    pub saved: bool,
    pub restarted: bool,
    pub rolled_back: bool,
    pub diagnostics: Vec<ConfigDiagnostic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rollback_reason: Option<String>,
}

/// Result returned by [`ServiceManager::revert_last_valid_config`] (`44`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigRevertResult {
    pub service_id: String,
    pub version: String,
    pub config_path: PathBuf,
    pub backup_path: PathBuf,
    pub raw_content: String,
    pub lines_changed: usize,
    pub visual_fields: Vec<VisualConfigFieldValue>,
}

/// Lifecycle control summary returned by `start_service`, `stop_service`, and `restart_service`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceActionResult {
    pub service_id: String,
    pub version: String,
    pub running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub bound_ports: Vec<u16>,
    pub supervised_ids: Vec<String>,
    pub message: String,
}

/// Central Phase 2 backend orchestrator managing all 33 built-in catalog modules, 12 Phase 2 core
/// drivers, Dual-Mode config patching/rollback, non-destructive DB DataDir guards, and Job Object
/// process supervision.
#[derive(Clone)]
pub struct ServiceManager {
    manifest: ServiceManifest,
    drivers: BTreeMap<String, Arc<dyn ServiceDriver>>,
}

impl std::fmt::Debug for ServiceManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServiceManager")
            .field("service_count", &self.manifest.services.len())
            .field("bundled_tool_count", &self.manifest.bundled_tools.len())
            .finish()
    }
}

impl ServiceManager {
    /// Creates a `ServiceManager` from an already-validated [`ServiceManifest`].
    pub fn new(manifest: ServiceManifest) -> Self {
        let drivers = build_all_drivers(&manifest);
        Self { manifest, drivers }
    }

    /// Loads `<data_dir>\manifests\service-manifest.json` if present, falling back cleanly to
    /// the compiled-in offline manifest (`33` modules + `9` tools).
    pub fn for_data_dir(data_dir: &Path) -> MyEnvResult<Self> {
        let manifest = ServiceManifest::load_for_data_dir(data_dir)?;
        Ok(Self::new(manifest))
    }

    /// Creates a `ServiceManager` backed strictly by the compiled-in offline manifest.
    pub fn embedded() -> MyEnvResult<Self> {
        let manifest = ServiceManifest::load_embedded()?;
        Ok(Self::new(manifest))
    }

    pub fn manifest(&self) -> &ServiceManifest {
        &self.manifest
    }

    pub fn driver(&self, service_id: &str) -> Option<&dyn ServiceDriver> {
        self.drivers.get(service_id).map(|arc| arc.as_ref())
    }

    /// Lists all 33 built-in catalog modules enriched with live installed versions and
    /// `ProcessSupervisor` telemetry (`running`, `pid`, `cpu_percent`, `memory_bytes`).
    pub fn list_catalog(
        &self,
        data_dir: &Path,
        supervisor: &mut ProcessSupervisor,
    ) -> MyEnvResult<Vec<ServiceCatalogItem>> {
        let live_procs = supervisor.list_processes();
        let mut items = Vec::with_capacity(self.manifest.services.len());

        for entry in &self.manifest.services {
            let platform_support = entry
                .platform_support
                .get("windows-x64")
                .cloned()
                .unwrap_or(PlatformSupport::PlannedV2);
            let installable = platform_support.is_installable_on_host();
            let installed_versions = discover_installed_for_entry(entry, data_dir)?;
            let active_version = installed_versions.first().map(|v| v.version.clone());

            let matching_procs: Vec<_> = live_procs
                .iter()
                .filter(|p| p.id == entry.id || p.id.starts_with(&format!("{}:", entry.id)))
                .collect();

            let running_procs: Vec<_> = matching_procs.iter().filter(|p| p.running).collect();
            let running = !running_procs.is_empty();
            let runtime_state = if !installable {
                ServiceRuntimeState::Unsupported
            } else if running {
                ServiceRuntimeState::Running
            } else {
                ServiceRuntimeState::Stopped
            };
            let pid = running_procs.first().map(|p| p.pid);
            let cpu_percent: f32 = running_procs.iter().map(|p| p.cpu_percent).sum();
            let memory_bytes: u64 = running_procs.iter().map(|p| p.memory_bytes).sum();
            let data_dir_protected = active_version
                .as_deref()
                .and_then(|ver| db_data_dir(data_dir, &entry.id, ver).ok())
                .map(|dir| crate::core_drivers::check_data_dir_init_guard(&entry.id, &dir).is_err())
                .unwrap_or(false);

            items.push(ServiceCatalogItem {
                id: entry.id.clone(),
                name: entry.name.clone(),
                category: entry.category,
                phase2_core: is_phase2_core_service(&entry.id),
                exclusive_single_instance: entry.exclusive_single_instance,
                platform_support,
                installable,
                default_ports: entry.default_ports.clone(),
                port_registry_group: entry.port_registry_group.clone(),
                dependencies: entry.dependencies.clone(),
                windows_notes: entry.windows_notes.clone(),
                installed_versions,
                active_version,
                runtime_state,
                running,
                pid,
                cpu_percent,
                memory_bytes,
                data_dir_protected,
            });
        }

        Ok(items)
    }

    /// Scans `<data_dir>\services` for installed versions, optionally filtered to one `service_id`.
    pub fn list_installed(
        &self,
        data_dir: &Path,
        service_id_filter: Option<&str>,
    ) -> MyEnvResult<Vec<InstalledVersion>> {
        if let Some(filter_id) = service_id_filter {
            validate_service_segment("service_id", filter_id)?;
            let entry = self.manifest.find_service(filter_id).ok_or_else(|| {
                MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!("Unknown service ID '{filter_id}'"),
                )
            })?;
            return discover_installed_for_entry(entry, data_dir);
        }

        let mut all = Vec::new();
        for entry in &self.manifest.services {
            all.extend(discover_installed_for_entry(entry, data_dir)?);
        }
        Ok(all)
    }

    /// Runs the non-destructive database DataDir guard (`ibdata1`/`mysql/`/`PG_VERSION`/`WiredTiger`)
    /// on `<data_dir>\data\<service_id>\<major>`.
    pub fn check_data_dir_init_guard(
        &self,
        service_id: &str,
        version: &str,
        data_dir: &Path,
    ) -> MyEnvResult<()> {
        let engine_data_dir = db_data_dir(data_dir, service_id, version)?;
        crate::core_drivers::check_data_dir_init_guard(service_id, &engine_data_dir)
    }

    /// Generates a safe, space-quoted Windows default configuration string for `service_id`.
    pub fn generate_default_config(
        &self,
        service_id: &str,
        version: &str,
        data_dir: &Path,
        ports: &BTreeMap<String, u16>,
    ) -> MyEnvResult<String> {
        generate_default_config_content(service_id, version, data_dir, ports)
    }

    /// Reads (or synthesizes default) configuration content for Dual-Mode Config Editor (`22`),
    /// returning live syntax diagnostics, `raw_only` lock state, and extracted visual form fields.
    pub fn read_service_config(
        &self,
        data_dir: &Path,
        service_id: &str,
        version: &str,
    ) -> MyEnvResult<ServiceConfigDocument> {
        validate_service_segment("service_id", service_id)?;
        validate_service_segment("version", version)?;
        let entry = self.require_manifest_entry(service_id)?;

        let config_path = config_path_for_service(data_dir, service_id, version)?;
        let backup_path = backup_path_for(&config_path);
        validate_local_path_no_reparse(&config_path)?;
        validate_local_path_no_reparse(&backup_path)?;

        let has_backup = fs::symlink_metadata(&backup_path)
            .map(|m| m.is_file() && !is_metadata_reparse_or_symlink(&m))
            .unwrap_or(false);
        let last_valid_backup_at = if has_backup {
            fs::symlink_metadata(&backup_path)
                .ok()
                .and_then(|m| m.modified().ok())
                .map(|ts| chrono::DateTime::<chrono::Utc>::from(ts).to_rfc3339())
        } else {
            None
        };
        let format = config_format_for_service(service_id);

        let config_is_regular_file = fs::symlink_metadata(&config_path)
            .map(|m| m.is_file() && !is_metadata_reparse_or_symlink(&m))
            .unwrap_or(false);
        let raw_content = if config_is_regular_file {
            read_bounded_config_utf8(&config_path, MAX_CONFIG_RAW_BYTES)?
        } else {
            generate_default_config_content(service_id, version, data_dir, &entry.default_ports)?
        };

        let diagnostics = validate_config_syntax(format, &raw_content);
        let raw_only = diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error);
        let visual_fields = extract_visual_fields(service_id, format, &raw_content);

        Ok(ServiceConfigDocument {
            service_id: service_id.to_string(),
            version: version.to_string(),
            config_path,
            backup_path,
            has_backup,
            last_valid_backup_at,
            format,
            raw_content,
            raw_only,
            diagnostics,
            visual_fields,
        })
    }

    /// Applies visual form key/value edits using the lossless CST span-patcher without disturbing
    /// comments, inline notes, or line endings. Locks `raw_only = true` when syntax errors exist.
    pub fn patch_visual_config(
        &self,
        data_dir: &Path,
        service_id: &str,
        version: &str,
        current_raw: Option<&str>,
        patches: &BTreeMap<String, String>,
    ) -> MyEnvResult<ConfigPatchResult> {
        validate_service_segment("service_id", service_id)?;
        validate_service_segment("version", version)?;
        let entry = self.require_manifest_entry(service_id)?;
        let format = config_format_for_service(service_id);

        let base_raw = match current_raw {
            Some(raw) => {
                if raw.len() > MAX_CONFIG_RAW_BYTES {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        format!(
                            "Configuration content ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                            raw.len()
                        ),
                    ));
                }
                if raw.contains('\0') {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        "Configuration content must not contain interior NUL bytes",
                    ));
                }
                raw.to_string()
            }
            None => {
                let cfg_path = config_path_for_service(data_dir, service_id, version)?;
                validate_local_path_no_reparse(&cfg_path)?;
                let is_regular = fs::symlink_metadata(&cfg_path)
                    .map(|m| m.is_file() && !is_metadata_reparse_or_symlink(&m))
                    .unwrap_or(false);
                if is_regular {
                    read_bounded_config_utf8(&cfg_path, MAX_CONFIG_RAW_BYTES)?
                } else {
                    generate_default_config_content(
                        service_id,
                        version,
                        data_dir,
                        &entry.default_ports,
                    )?
                }
            }
        };

        if format == ConfigFormat::Ini {
            let default_sec = match service_id {
                "php" => Some("PHP"),
                "mysql" | "mariadb" => Some("mysqld"),
                _ => None,
            };
            let outcome = patch_ini_directives_with_section(&base_raw, patches, default_sec)?;
            let visual_fields = extract_visual_fields(service_id, format, &outcome.content);
            return Ok(ConfigPatchResult {
                service_id: service_id.to_string(),
                version: version.to_string(),
                raw_content: outcome.content,
                raw_only: outcome.raw_only,
                diagnostics: outcome.diagnostics,
                updated_keys: outcome.updated_keys,
                inserted_keys: outcome.inserted_keys,
                visual_fields,
            });
        }

        // Non-INI config formats (`nginx`, `apache`, `caddy`, `conf`)
        let pre_diags = validate_config_syntax(format, &base_raw);
        if pre_diags
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
        {
            let visual_fields = extract_visual_fields(service_id, format, &base_raw);
            return Ok(ConfigPatchResult {
                service_id: service_id.to_string(),
                version: version.to_string(),
                raw_content: base_raw,
                raw_only: true,
                diagnostics: pre_diags,
                updated_keys: Vec::new(),
                inserted_keys: Vec::new(),
                visual_fields,
            });
        }

        let (patched, updated_keys, inserted_keys) =
            patch_non_ini_directives(service_id, format, &base_raw, patches)?;
        if patched.len() > MAX_CONFIG_RAW_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Patched configuration ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                    patched.len()
                ),
            ));
        }
        let post_diags = validate_config_syntax(format, &patched);
        let raw_only = post_diags
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error);
        let visual_fields = extract_visual_fields(service_id, format, &patched);

        Ok(ConfigPatchResult {
            service_id: service_id.to_string(),
            version: version.to_string(),
            raw_content: patched,
            raw_only,
            diagnostics: post_diags,
            updated_keys,
            inserted_keys,
            visual_fields,
        })
    }

    /// Validates `raw_content` before saving, snapshots the previous valid config to `.bak`, writes
    /// atomically, and optionally restarts a running service with automatic rollback to `.bak` on
    /// restart failure (`AC-SVC-03`, `44`).
    #[allow(clippy::too_many_arguments)]
    pub fn validate_and_save_config(
        &self,
        data_dir: &Path,
        service_id: &str,
        version: &str,
        raw_content: &str,
        auto_restart: bool,
        registry: &mut GlobalPortRegistry,
        supervisor: &mut ProcessSupervisor,
    ) -> MyEnvResult<ConfigSaveResult> {
        validate_service_segment("service_id", service_id)?;
        validate_service_segment("version", version)?;
        let _ = self.require_manifest_entry(service_id)?;

        let config_path = config_path_for_service(data_dir, service_id, version)?;
        let format = config_format_for_service(service_id);
        let saved = save_config_with_backup(&config_path, raw_content, format)?;

        let was_running = is_service_running_in_supervisor(supervisor, service_id, Some(version));
        if auto_restart && was_running {
            match self.restart_service(data_dir, service_id, version, None, registry, supervisor) {
                Ok(_) => {
                    return Ok(ConfigSaveResult {
                        service_id: service_id.to_string(),
                        version: version.to_string(),
                        config_path: saved.config_path,
                        backup_path: saved.backup_path,
                        saved: true,
                        restarted: true,
                        rolled_back: false,
                        diagnostics: saved.diagnostics,
                        rollback_reason: None,
                    });
                }
                Err(restart_err) => {
                    let mut rolled_back = false;
                    if saved.backup_path.is_some() && revert_config_file(&config_path).is_ok() {
                        rolled_back = true;
                        let _ = self.restart_service(
                            data_dir, service_id, version, None, registry, supervisor,
                        );
                    }
                    return Ok(ConfigSaveResult {
                        service_id: service_id.to_string(),
                        version: version.to_string(),
                        config_path: saved.config_path,
                        backup_path: saved.backup_path,
                        saved: false,
                        restarted: false,
                        rolled_back,
                        diagnostics: saved.diagnostics,
                        rollback_reason: Some(restart_err.message),
                    });
                }
            }
        }

        Ok(ConfigSaveResult {
            service_id: service_id.to_string(),
            version: version.to_string(),
            config_path: saved.config_path,
            backup_path: saved.backup_path,
            saved: true,
            restarted: false,
            rolled_back: false,
            diagnostics: saved.diagnostics,
            rollback_reason: None,
        })
    }

    /// Atomically reverts `service_id@version` to its sibling `.bak` snapshot (`44`).
    pub fn revert_last_valid_config(
        &self,
        data_dir: &Path,
        service_id: &str,
        version: &str,
    ) -> MyEnvResult<ConfigRevertResult> {
        validate_service_segment("service_id", service_id)?;
        validate_service_segment("version", version)?;
        let _ = self.require_manifest_entry(service_id)?;

        let config_path = config_path_for_service(data_dir, service_id, version)?;
        let format = config_format_for_service(service_id);
        let reverted = revert_config_file(&config_path)?;
        let visual_fields = extract_visual_fields(service_id, format, &reverted.content);

        Ok(ConfigRevertResult {
            service_id: service_id.to_string(),
            version: version.to_string(),
            config_path: reverted.config_path,
            backup_path: reverted.backup_path,
            raw_content: reverted.content,
            lines_changed: reverted.lines_changed,
            visual_fields,
        })
    }

    /// Starts a service after verifying platform support, checking `GlobalPortRegistry` AND live
    /// Windows TCP sockets (`inspect_live_tcp_ports`, blocking `PID 4 HTTP.sys` conflicts cleanly),
    /// allocating PHP FastCGI (`9500–9599`) / Xdebug (`9600–9699`) bands, and spawning strictly
    /// via `ProcessSupervisor` (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) + `NonShellCommand`.
    #[allow(clippy::too_many_arguments)]
    pub fn start_service(
        &self,
        data_dir: &Path,
        service_id: &str,
        version: &str,
        ports_override: Option<&BTreeMap<String, u16>>,
        registry: &mut GlobalPortRegistry,
        supervisor: &mut ProcessSupervisor,
    ) -> MyEnvResult<ServiceActionResult> {
        validate_service_segment("service_id", service_id)?;
        validate_service_segment("version", version)?;
        let entry = self.require_manifest_entry(service_id)?;

        let support = entry
            .platform_support
            .get("windows-x64")
            .cloned()
            .unwrap_or(PlatformSupport::PlannedV2);
        if !support.is_installable_on_host() {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "Service '{}' cannot be started natively on windows-x64: {:?}",
                    entry.id, support
                ),
            )
            .with_hint(entry.windows_notes.clone()));
        }

        let install_dir = service_install_dir(data_dir, service_id, version)?;
        validate_local_path_no_reparse(&install_dir)?;
        let config_path = config_path_for_service(data_dir, service_id, version)?;
        validate_local_path_no_reparse(&config_path)?;

        let driver = CoreServiceDriver::new(entry.clone());
        let Some(bin_path) = driver.resolve_binary_path(&install_dir) else {
            return Err(MyEnvError::new(
                ErrorCode::ErrProcessStartFailed,
                format!(
                    "Service '{}@{}' is not installed at '{}'",
                    service_id,
                    version,
                    install_dir.display()
                ),
            )
            .with_hint("Install this service version before starting it."));
        };
        if !entry.bin_rel_path.starts_with("embedded://") {
            validate_local_path_no_reparse(&bin_path)?;
        }

        // Validate every requested port_override upfront before touching port registry or OS sockets.
        if let Some(overrides) = ports_override {
            for &port in overrides.values() {
                validate_port_override(entry, port)?;
            }
        }

        let live_ports = inspect_live_tcp_ports()?;

        // Special multi-worker pool lifecycle for Windows PHP FastCGI (`9500-9599`) & Xdebug (`9600-9699`)
        if service_id == "php" {
            let ext_dir = install_dir.join("ext");
            validate_local_path_no_reparse(&ext_dir)?;
            let xdebug_dll = ext_dir.join("php_xdebug.dll");
            let enable_xdebug = fs::symlink_metadata(&xdebug_dll)
                .map(|m| m.is_file() && !is_metadata_reparse_or_symlink(&m))
                .unwrap_or(false);

            let registry_snapshot = registry.clone();
            let pool = match build_php_pool_specs(
                &install_dir,
                version,
                DEFAULT_PHP_FCGI_WORKERS,
                enable_xdebug,
                registry,
            ) {
                Ok(pool) => pool,
                Err(err) => {
                    *registry = registry_snapshot;
                    return Err(err);
                }
            };

            let mut all_pool_ports = pool.fastcgi_ports.clone();
            if let Some(xd_port) = pool.xdebug_port {
                all_pool_ports.push(xd_port);
            }
            if let Err(err) = check_live_ports_for_service_start(
                service_id,
                &all_pool_ports,
                registry,
                &live_ports,
            ) {
                *registry = registry_snapshot;
                return Err(err);
            }

            let mut supervised_ids: Vec<String> = Vec::new();
            let mut primary_pid = None;

            for (idx, spec) in pool.fastcgi_commands.iter().enumerate() {
                let cmd = match spec.to_non_shell_command() {
                    Ok(c) => c,
                    Err(err) => {
                        for started_id in &supervised_ids {
                            let _ = supervisor.stop_managed(started_id);
                        }
                        *registry = registry_snapshot;
                        return Err(err);
                    }
                };
                let sup_id = format!("php:{version}:w{idx}");
                match supervisor.spawn_managed(&sup_id, &cmd) {
                    Ok(info) => {
                        if primary_pid.is_none() {
                            primary_pid = Some(info.pid);
                        }
                        supervised_ids.push(sup_id);
                    }
                    Err(err) => {
                        for started_id in &supervised_ids {
                            let _ = supervisor.stop_managed(started_id);
                        }
                        *registry = registry_snapshot;
                        return Err(err);
                    }
                }
            }

            if let Some(xd_spec) = &pool.xdebug_command {
                let cmd = match xd_spec.to_non_shell_command() {
                    Ok(c) => c,
                    Err(err) => {
                        for started_id in &supervised_ids {
                            let _ = supervisor.stop_managed(started_id);
                        }
                        *registry = registry_snapshot;
                        return Err(err);
                    }
                };
                let sup_id = format!("php:{version}:xdebug");
                match supervisor.spawn_managed(&sup_id, &cmd) {
                    Ok(_) => supervised_ids.push(sup_id),
                    Err(err) => {
                        for started_id in &supervised_ids {
                            let _ = supervisor.stop_managed(started_id);
                        }
                        *registry = registry_snapshot;
                        return Err(err);
                    }
                }
            }

            return Ok(ServiceActionResult {
                service_id: service_id.to_string(),
                version: version.to_string(),
                running: true,
                pid: primary_pid,
                bound_ports: all_pool_ports,
                supervised_ids,
                message: format!("Started PHP {version} FastCGI worker pool"),
            });
        }

        // Standard single-daemon services
        let mut effective_ports = entry.default_ports.clone();
        if let Some(overrides) = ports_override {
            for (k, &v) in overrides {
                effective_ports.insert(k.clone(), v);
            }
        }
        let port_list: Vec<u16> = effective_ports.values().copied().collect();

        check_live_ports_for_service_start(service_id, &port_list, registry, &live_ports)?;

        // Snapshot registry before reserving newly requested ports so ANY failure during
        // subsequent port reservations, start-spec generation, or process spawning rolls back
        // newly reserved ports cleanly without leaking them.
        let registry_snapshot = registry.clone();
        let mut newly_reserved_ports = Vec::new();
        for &port in &port_list {
            let was_already_reserved = registry.check_conflict(port, PortProtocol::Tcp).is_some();
            if let Err(err) = registry.reserve(
                port,
                PortProtocol::Tcp,
                PortOwnerKind::BuiltinService,
                service_id,
                PortBandTag::Core,
                false,
            ) {
                *registry = registry_snapshot;
                return Err(err);
            }
            if !was_already_reserved {
                newly_reserved_ports.push(port);
            }
        }

        let start_spec = match build_service_start_spec(
            service_id,
            version,
            &install_dir,
            data_dir,
            &effective_ports,
            &BTreeMap::new(),
        ) {
            Ok(spec) => spec,
            Err(err) => {
                if !newly_reserved_ports.is_empty() {
                    *registry = registry_snapshot;
                }
                return Err(err);
            }
        };
        let cmd = match start_spec.to_non_shell_command() {
            Ok(c) => c,
            Err(err) => {
                if !newly_reserved_ports.is_empty() {
                    *registry = registry_snapshot;
                }
                return Err(err);
            }
        };
        let sup_id = format!("{service_id}:{version}");
        let spawned = match supervisor.spawn_managed(&sup_id, &cmd) {
            Ok(info) => info,
            Err(err) => {
                if !newly_reserved_ports.is_empty() {
                    *registry = registry_snapshot;
                }
                return Err(err);
            }
        };

        Ok(ServiceActionResult {
            service_id: service_id.to_string(),
            version: version.to_string(),
            running: spawned.running,
            pid: Some(spawned.pid),
            bound_ports: port_list,
            supervised_ids: vec![sup_id],
            message: format!("Started {service_id} {version} (PID {})", spawned.pid),
        })
    }

    /// Stops all supervised processes belonging to `service_id` (and optional `version`) cleanly.
    pub fn stop_service(
        &self,
        service_id: &str,
        version: Option<&str>,
        registry: &mut GlobalPortRegistry,
        supervisor: &mut ProcessSupervisor,
    ) -> MyEnvResult<ServiceActionResult> {
        validate_service_segment("service_id", service_id)?;
        if let Some(ver) = version {
            validate_service_segment("version", ver)?;
        }

        let matching_ids: Vec<String> = supervisor
            .list_processes()
            .into_iter()
            .filter(|p| match version {
                Some(ver) => {
                    let prefix = format!("{service_id}:{ver}");
                    p.id == prefix || p.id.starts_with(&format!("{prefix}:"))
                }
                None => p.id == service_id || p.id.starts_with(&format!("{service_id}:")),
            })
            .map(|p| p.id)
            .collect();

        for id in &matching_ids {
            let _ = supervisor.stop_managed(id);
        }

        if service_id == "php" {
            if let Some(ver) = version {
                registry.release_owner(PortOwnerKind::PhpFpmPool, &format!("php:{ver}"));
                for idx in 1..=8 {
                    registry.release_owner(PortOwnerKind::PhpFpmPool, &format!("php:{ver}:w{idx}"));
                }
                registry.release_owner(PortOwnerKind::PhpXdebugPool, &format!("php:{ver}:xdebug"));
            }
        }

        Ok(ServiceActionResult {
            service_id: service_id.to_string(),
            version: version.unwrap_or_default().to_string(),
            running: false,
            pid: None,
            bound_ports: Vec::new(),
            supervised_ids: matching_ids,
            message: format!("Stopped {service_id}"),
        })
    }

    /// Stops and restarts `service_id@version` through `GlobalPortRegistry` and `ProcessSupervisor`.
    #[allow(clippy::too_many_arguments)]
    pub fn restart_service(
        &self,
        data_dir: &Path,
        service_id: &str,
        version: &str,
        ports_override: Option<&BTreeMap<String, u16>>,
        registry: &mut GlobalPortRegistry,
        supervisor: &mut ProcessSupervisor,
    ) -> MyEnvResult<ServiceActionResult> {
        let _ = self.stop_service(service_id, Some(version), registry, supervisor)?;
        self.start_service(
            data_dir,
            service_id,
            version,
            ports_override,
            registry,
            supervisor,
        )
    }

    /// Inspects live Windows listening sockets and returns structured conflict diagnoses
    /// (including `PID 4 HTTP.sys` safe hints with fallback `8080/8443`).
    pub fn diagnose_conflicts(
        &self,
        registry: &GlobalPortRegistry,
    ) -> MyEnvResult<Vec<PortConflictDiagnosis>> {
        let live = inspect_live_tcp_ports()?;
        Ok(diagnose_port_conflicts(registry, &live))
    }

    fn require_manifest_entry(
        &self,
        service_id: &str,
    ) -> MyEnvResult<&crate::manifest::ServiceManifestEntry> {
        self.manifest.find_service(service_id).ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Unknown service ID '{service_id}' in MyEnv service manifest"),
            )
        })
    }
}

/// Validates a caller-supplied `port_override` against `entry`'s declared manifest defaults.
///
/// Rejects port `0` as well as privileged ports (`< 1024`) unless that exact privileged port
/// is explicitly declared in `entry.default_ports.values()` (e.g. `:80`/`:443` for web servers,
/// `:53` for DNS).
pub fn validate_port_override(entry: &ServiceManifestEntry, port: u16) -> MyEnvResult<()> {
    if port == 0 {
        return Err(MyEnvError::new(
            ErrorCode::ErrPortInUse,
            format!(
                "Port override 0 is not a valid fixed TCP port for service '{}'",
                entry.id
            ),
        )
        .with_detail("serviceId", Value::String(entry.id.clone()))
        .with_detail("port", Value::from(port)));
    }

    if port < 1024 && !entry.default_ports.values().any(|&p| p == port) {
        return Err(MyEnvError::new(
            ErrorCode::ErrPortInUse,
            format!(
                "Privileged port override {port} (< 1024) is forbidden for service '{}'; only ports declared in default_ports are permitted below 1024",
                entry.id
            ),
        )
        .with_hint(
            "Choose an unprivileged port in range 1024..=65535 or use one of the service's declared default ports.",
        )
        .with_detail("serviceId", Value::String(entry.id.clone()))
        .with_detail("port", Value::from(port)));
    }

    Ok(())
}

/// Checks both `GlobalPortRegistry` ownership and live OS TCP listeners BEFORE spawning a service.
///
/// - Returns [`ErrorCode::ErrPid4SystemProtected`] when any target port is held by Windows Kernel
///   `HTTP.sys` (PID 4), including detected SCM suspects and fallback port pair hints (`8080/8443`).
/// - Returns [`ErrorCode::ErrPortInUse`] when held by another live process or another registry owner.
pub fn check_live_ports_for_service_start(
    service_id: &str,
    ports: &[u16],
    registry: &GlobalPortRegistry,
    live_owners: &[LivePortOwner],
) -> MyEnvResult<()> {
    let (fallback_http, fallback_https) = registry.suggest_fallback_web_ports();

    for &port in ports {
        if let Some(alloc) = registry.check_conflict(port, PortProtocol::Tcp) {
            let owned_by_self = alloc.owner_id == service_id
                || alloc.owner_id.starts_with(&format!("{service_id}:"));
            if !owned_by_self {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPortInUse,
                    format!(
                        "Port {port} is already reserved in GlobalPortRegistry by '{}'",
                        alloc.owner_id
                    ),
                )
                .with_hint("Stop the conflicting MyEnv service or reassign the port in Settings.")
                .with_detail("port", Value::from(port))
                .with_detail("existingOwner", Value::String(alloc.owner_id.clone())));
            }
        }

        if let Some(live) = live_owners
            .iter()
            .find(|o| o.port == port && o.protocol == PortProtocol::Tcp)
        {
            if live.is_pid4_http_sys || live.pid == 4 {
                let suspects_note = if live.http_sys_suspects.is_empty() {
                    "Stop IIS/W3SVC or other HTTP.sys consumers".to_string()
                } else {
                    format!(
                        "Stop running HTTP.sys service(s) ({})",
                        live.http_sys_suspects.join(", ")
                    )
                };
                return Err(MyEnvError::new(
                    ErrorCode::ErrPid4SystemProtected,
                    format!(
                        "Port {port} is held by Windows Kernel HTTP.sys (PID 4 — protected system process, never terminate PID 4)"
                    ),
                )
                .with_hint(format!(
                    "{suspects_note} or Auto Port-Shift '{service_id}' to {fallback_http}/{fallback_https}."
                ))
                .with_detail("port", Value::from(port))
                .with_detail("pid", Value::from(4))
                .with_detail(
                    "httpSysSuspects",
                    serde_json::to_value(&live.http_sys_suspects).unwrap_or(Value::Null),
                )
                .with_detail("fallbackHttpPort", Value::from(fallback_http))
                .with_detail("fallbackHttpsPort", Value::from(fallback_https)));
            }

            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                format!(
                    "Port {port} is currently occupied by '{}' (PID {})",
                    live.process_name, live.pid
                ),
            )
            .with_hint(format!(
                "Stop '{}' (PID {}) via start-time verified kill or shift '{}' to another free port.",
                live.process_name, live.pid, service_id
            ))
            .with_detail("port", Value::from(port))
            .with_detail("pid", Value::from(live.pid))
            .with_detail("processName", Value::String(live.process_name.clone()))
            .with_detail(
                "exePath",
                live.exe_path
                    .clone()
                    .map(Value::String)
                    .unwrap_or(Value::Null),
            ));
        }
    }

    Ok(())
}

fn discover_installed_for_entry(
    entry: &ServiceManifestEntry,
    data_dir: &Path,
) -> MyEnvResult<Vec<InstalledVersion>> {
    let mut versions = Vec::new();
    let service_root = data_dir.join("services").join(&entry.id);
    let root_meta = match fs::symlink_metadata(&service_root) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(versions),
        Err(err) => {
            return Err(MyEnvError::from_io(
                format!(
                    "Failed inspecting service root '{}' for '{}'",
                    service_root.display(),
                    entry.id
                ),
                err,
            ));
        }
    };
    if is_metadata_reparse_or_symlink(&root_meta) || !root_meta.is_dir() {
        return Ok(versions);
    }

    let driver = CoreServiceDriver::new(entry.clone());
    let primary_port = entry.default_ports.values().next().copied();

    let entries = fs::read_dir(&service_root).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed scanning installed versions for '{}' at '{}'",
                entry.id,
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
        if let Some(bin_path) = driver.resolve_binary_path(&path) {
            versions.push(InstalledVersion {
                service_id: entry.id.clone(),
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

fn read_bounded_config_utf8(path: &Path, max_bytes: usize) -> MyEnvResult<String> {
    let file = File::open(path).map_err(|e| {
        MyEnvError::from_io(format!("Failed opening config '{}'", path.display()), e)
    })?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| {
            MyEnvError::from_io(format!("Failed reading config '{}'", path.display()), e)
        })?;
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

fn is_service_running_in_supervisor(
    supervisor: &mut ProcessSupervisor,
    service_id: &str,
    version: Option<&str>,
) -> bool {
    supervisor.list_processes().into_iter().any(|p| {
        if !p.running {
            return false;
        }
        match version {
            Some(ver) => {
                let prefix = format!("{service_id}:{ver}");
                p.id == prefix || p.id.starts_with(&format!("{prefix}:"))
            }
            None => p.id == service_id || p.id.starts_with(&format!("{service_id}:")),
        }
    })
}

fn extract_visual_fields(
    service_id: &str,
    format: ConfigFormat,
    raw_content: &str,
) -> Vec<VisualConfigFieldValue> {
    let schema = visual_config_schema_for_service(service_id);
    if schema.is_empty() {
        return Vec::new();
    }

    if format == ConfigFormat::Ini {
        let doc = IniCstDocument::parse(raw_content);
        return schema
            .into_iter()
            .map(|field| {
                let value = doc
                    .get_active_value(&field.key)
                    .map(str::to_string)
                    .unwrap_or_else(|| field.default_value.clone());
                VisualConfigFieldValue {
                    key: field.key,
                    label: field.label,
                    field_type: field.field_type,
                    value,
                    default_value: field.default_value,
                    description: field.description,
                }
            })
            .collect();
    }

    schema
        .into_iter()
        .map(|field| {
            let value = extract_non_ini_field_value(service_id, format, raw_content, &field.key)
                .unwrap_or_else(|| field.default_value.clone());
            VisualConfigFieldValue {
                key: field.key,
                label: field.label,
                field_type: field.field_type,
                value,
                default_value: field.default_value,
                description: field.description,
            }
        })
        .collect()
}

fn extract_non_ini_field_value(
    service_id: &str,
    format: ConfigFormat,
    raw: &str,
    key: &str,
) -> Option<String> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let code = trimmed.split('#').next().unwrap_or(trimmed).trim();

        match format {
            ConfigFormat::Nginx => {
                let clean = code.trim_end_matches(';').trim();
                let mut parts = clean.split_whitespace();
                let dir = parts.next()?;
                let val = parts.next()?;
                if key == "port" && dir.eq_ignore_ascii_case("listen") {
                    let port_part = val.rsplit(':').next().unwrap_or(val);
                    return Some(port_part.to_string());
                }
                if dir.eq_ignore_ascii_case(key) {
                    return Some(val.to_string());
                }
            }
            ConfigFormat::Apache => {
                let mut parts = code.split_whitespace();
                let dir = parts.next()?;
                let val = parts.next()?;
                if key == "port" && dir.eq_ignore_ascii_case("Listen") {
                    let port_part = val.rsplit(':').next().unwrap_or(val);
                    return Some(port_part.to_string());
                }
                if dir.eq_ignore_ascii_case(key) {
                    return Some(val.to_string());
                }
            }
            ConfigFormat::Caddy => {
                let mut parts = code.split_whitespace();
                let dir = parts.next()?;
                let val = parts.next()?;
                if dir.eq_ignore_ascii_case(key) {
                    return Some(val.to_string());
                }
            }
            ConfigFormat::Conf => {
                if let Some((k, v)) = code.split_once('=') {
                    if k.trim().eq_ignore_ascii_case(key) {
                        let clean = v.trim().trim_matches('\'').trim_matches('"');
                        return Some(clean.to_string());
                    }
                } else {
                    let mut parts = code.split_whitespace();
                    let dir = parts.next()?;
                    let val = parts.next().unwrap_or("");
                    if dir.eq_ignore_ascii_case(key) {
                        return Some(val.trim_matches('"').trim_matches('\'').to_string());
                    }
                }
                let _ = service_id;
            }
            ConfigFormat::Ini => {}
        }
    }
    None
}

fn is_valid_non_ini_directive_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes[0].is_ascii_alphabetic()
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

fn is_valid_non_ini_byte_size(val: &str, allow_zero: bool) -> bool {
    if val.is_empty() || val.len() > 32 {
        return false;
    }
    let split_idx = val
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(val.len());
    let (digits, unit) = val.split_at(split_idx);
    if digits.is_empty() {
        return false;
    }
    let unit_lower = unit.to_ascii_lowercase();
    if !matches!(
        unit_lower.as_str(),
        "" | "b" | "k" | "kb" | "m" | "mb" | "g" | "gb" | "t" | "tb"
    ) {
        return false;
    }
    match digits.parse::<u64>() {
        Ok(0) => allow_zero,
        Ok(_) => true,
        Err(_) => false,
    }
}

fn validate_non_ini_patch_value(
    service_id: &str,
    field: &VisualConfigField,
    value: &str,
) -> MyEnvResult<()> {
    if value.len() > 256 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Visual config value for '{service_id}.{}' exceeds maximum allowed length (256 bytes)",
                field.key
            ),
        ));
    }

    if value
        .chars()
        .any(|ch| ch.is_control() || matches!(ch, ';' | '{' | '}' | '#' | '<' | '>' | '"' | '\''))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Visual config value for '{service_id}.{}' contains forbidden syntax or control characters",
                field.key
            ),
        ));
    }

    let key_lower = field.key.to_ascii_lowercase();
    let is_port_field = key_lower == "port" || key_lower.ends_with("_port");

    if is_port_field {
        if value.is_empty()
            || !value.bytes().all(|b| b.is_ascii_digit())
            || !matches!(value.parse::<u16>(), Ok(p) if p >= 1)
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Invalid TCP port '{value}' for '{service_id}.{}': expected integer in range 1..=65535",
                    field.key
                ),
            ));
        }
        return Ok(());
    }

    match field.field_type.as_str() {
        "number" => {
            let valid_pos = !value.is_empty()
                && value.bytes().all(|b| b.is_ascii_digit())
                && matches!(value.parse::<u64>(), Ok(n) if n > 0);
            if !valid_pos {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Invalid numeric value '{value}' for '{service_id}.{}': expected positive integer",
                        field.key
                    ),
                ));
            }
        }
        "boolean" => {
            let lower = value.to_ascii_lowercase();
            if !matches!(
                lower.as_str(),
                "yes" | "no" | "on" | "off" | "true" | "false"
            ) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Invalid boolean value '{value}' for '{service_id}.{}': expected yes|no, on|off, or true|false",
                        field.key
                    ),
                ));
            }
        }
        "size" => {
            let allow_zero = key_lower == "maxmemory";
            if !is_valid_non_ini_byte_size(value, allow_zero) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Invalid byte size '{value}' for '{service_id}.{}'",
                        field.key
                    ),
                ));
            }
        }
        "password" => {
            if value.chars().any(char::is_whitespace) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Password value for '{service_id}.{}' must not contain whitespace",
                        field.key
                    ),
                ));
            }
        }
        "text" => {
            if key_lower == "worker_processes" {
                let is_auto = value.eq_ignore_ascii_case("auto");
                let is_pos_int = !value.is_empty()
                    && value.bytes().all(|b| b.is_ascii_digit())
                    && matches!(value.parse::<u32>(), Ok(n) if n > 0);
                if !is_auto && !is_pos_int {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        format!(
                            "Invalid worker_processes value '{value}': expected 'auto' or positive integer"
                        ),
                    ));
                }
            } else if value.is_empty()
                || !value.bytes().all(|b| {
                    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'/' | b':')
                })
            {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "Invalid text value '{value}' for '{service_id}.{}'",
                        field.key
                    ),
                ));
            }
        }
        _ => {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Unsupported visual field type '{}' for '{service_id}.{}'",
                    field.field_type, field.key
                ),
            ));
        }
    }

    Ok(())
}

fn patch_non_ini_directives(
    service_id: &str,
    format: ConfigFormat,
    source: &str,
    patches: &BTreeMap<String, String>,
) -> MyEnvResult<(String, Vec<String>, Vec<String>)> {
    let schema = visual_config_schema_for_service(service_id);

    // Strictly allowlist every key against `visual_config_schema_for_service(service_id)`,
    // enforce `^[A-Za-z][A-Za-z0-9_.-]{0,63}$`, validate typed values, and deduplicate case-insensitively.
    let mut validated_patches: Vec<(String, String)> = Vec::with_capacity(patches.len());
    let mut seen_lower: BTreeMap<String, usize> = BTreeMap::new();

    for (k, v) in patches {
        if !is_valid_non_ini_directive_key(k) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid non-INI directive key '{k}'"),
            ));
        }
        let Some(schema_field) = schema.iter().find(|f| f.key.eq_ignore_ascii_case(k)) else {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Visual config key '{k}' is not allowlisted for service '{service_id}'"),
            ));
        };
        validate_non_ini_patch_value(service_id, schema_field, v)?;

        let canonical_key = schema_field.key.clone();
        let lower = canonical_key.to_ascii_lowercase();
        if let Some(&idx) = seen_lower.get(&lower) {
            validated_patches[idx] = (canonical_key, v.clone());
        } else {
            seen_lower.insert(lower, validated_patches.len());
            validated_patches.push((canonical_key, v.clone()));
        }
    }

    let eol = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let had_trailing_eol = source.ends_with('\n');
    let mut lines: Vec<String> = source.lines().map(str::to_string).collect();
    let mut updated_keys = Vec::new();
    let mut inserted_keys = Vec::new();

    for (key, new_val) in &validated_patches {
        let mut matched = false;
        for line in &mut lines {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            let leading_ws = &line[..line.len() - line.trim_start().len()];

            match format {
                ConfigFormat::Nginx => {
                    if key == "port" && trimmed.to_ascii_lowercase().starts_with("listen ") {
                        *line = format!("{leading_ws}listen 127.0.0.1:{new_val};");
                        matched = true;
                        break;
                    }
                    let mut parts = trimmed.split_whitespace();
                    if let Some(dir) = parts.next() {
                        if dir.eq_ignore_ascii_case(key) {
                            *line = format!("{leading_ws}{dir} {new_val};");
                            matched = true;
                            break;
                        }
                    }
                }
                ConfigFormat::Apache => {
                    if key == "port" && trimmed.to_ascii_lowercase().starts_with("listen ") {
                        *line = format!("{leading_ws}Listen 127.0.0.1:{new_val}");
                        matched = true;
                        break;
                    }
                    let mut parts = trimmed.split_whitespace();
                    if let Some(dir) = parts.next() {
                        if dir.eq_ignore_ascii_case(key) {
                            *line = format!("{leading_ws}{dir} {new_val}");
                            matched = true;
                            break;
                        }
                    }
                }
                ConfigFormat::Caddy => {
                    let mut parts = trimmed.split_whitespace();
                    if let Some(dir) = parts.next() {
                        if dir.eq_ignore_ascii_case(key) {
                            *line = format!("{leading_ws}{dir} {new_val}");
                            matched = true;
                            break;
                        }
                    }
                }
                ConfigFormat::Conf => {
                    if let Some((k_part, _)) = trimmed.split_once('=') {
                        if k_part.trim().eq_ignore_ascii_case(key) {
                            let formatted_val = if new_val.contains(' ') {
                                format!("'{new_val}'")
                            } else {
                                new_val.clone()
                            };
                            *line = format!("{leading_ws}{} = {formatted_val}", k_part.trim());
                            matched = true;
                            break;
                        }
                    } else {
                        let mut parts = trimmed.split_whitespace();
                        if let Some(dir) = parts.next() {
                            if dir.eq_ignore_ascii_case(key) {
                                if new_val.is_empty() && key.eq_ignore_ascii_case("requirepass") {
                                    *line = format!("{leading_ws}# requirepass changeme");
                                } else {
                                    *line = format!("{leading_ws}{dir} {new_val}");
                                }
                                matched = true;
                                break;
                            }
                        }
                    }
                }
                ConfigFormat::Ini => {}
            }
        }

        if matched {
            updated_keys.push(key.clone());
        } else if format == ConfigFormat::Conf && !new_val.is_empty() {
            if source.contains(" = ") {
                lines.push(format!("{key} = {new_val}"));
            } else {
                lines.push(format!("{key} {new_val}"));
            }
            inserted_keys.push(key.clone());
        }
    }

    let mut out = lines.join(eol);
    if had_trailing_eol && !out.is_empty() {
        out.push_str(eol);
    }

    Ok((out, updated_keys, inserted_keys))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core_drivers::{
        build_db_init_command, check_data_dir_init_guard, db_named_pipe_path,
        detect_php_companion_tools, parse_node_version_file,
    };
    use crate::php_extensions::{
        list_php_extensions, toggle_php_extension, PhpCompiler, PhpThreadSafety,
    };
    use crate::port_registry::{
        PHP_FASTCGI_BAND, PHP_XDEBUG_BAND, PORT_ELASTICSEARCH_HTTP, PORT_MARIADB, PORT_MINIO_S3,
        PORT_MYSQL,
    };
    use myenv_core::new_uuid_v4;
    use std::env;

    struct TempDirGuard(PathBuf);

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn catalog_loads_all_33_modules_with_12_phase2_core_frankenphp_unsupported_and_community_builds(
    ) {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-cat-test-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        let mgr = ServiceManager::for_data_dir(&dir.0).unwrap();
        let mut supervisor = ProcessSupervisor::new().unwrap();
        let catalog = mgr.list_catalog(&dir.0, &mut supervisor).unwrap();

        assert_eq!(catalog.len(), 33);
        let phase2_count = catalog.iter().filter(|c| c.phase2_core).count();
        assert_eq!(phase2_count, 12);

        // Verify FrankenPHP is transparently marked UnsupportedNative and non-installable
        let frankenphp = catalog.iter().find(|c| c.id == "frankenphp").unwrap();
        assert!(!frankenphp.installable);
        assert!(matches!(
            frankenphp.platform_support,
            PlatformSupport::UnsupportedNative { .. }
        ));

        // Verify Redis and Memcached are marked CommunityWindowsBuild
        for community_id in ["redis", "memcached"] {
            let item = catalog.iter().find(|c| c.id == community_id).unwrap();
            assert!(item.installable);
            assert!(matches!(
                item.platform_support,
                PlatformSupport::CommunityWindowsBuild { .. }
            ));
        }
    }

    #[test]
    fn mysql_3306_and_mariadb_3307_isolate_datadirs_pipes_and_enforce_non_destructive_guards() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-db-guard-{}", new_uuid_v4())));
        let data_dir = dir.0.join("MyEnv-Data");
        let mysql_install = service_install_dir(&data_dir, "mysql", "8.4.5").unwrap();
        let mariadb_install = service_install_dir(&data_dir, "mariadb", "11.4.4").unwrap();
        let pg_install = service_install_dir(&data_dir, "postgresql", "17.2").unwrap();
        fs::create_dir_all(&mysql_install).unwrap();
        fs::create_dir_all(&mariadb_install).unwrap();
        fs::create_dir_all(&pg_install).unwrap();

        let mgr = ServiceManager::embedded().unwrap();
        let mysql_cfg = mgr
            .generate_default_config("mysql", "8.4.5", &data_dir, &BTreeMap::new())
            .unwrap();
        let mariadb_cfg = mgr
            .generate_default_config("mariadb", "11.4.4", &data_dir, &BTreeMap::new())
            .unwrap();

        // Parallel ports 3306 vs 3307 and distinct Named Pipes & DataDirs
        assert!(mysql_cfg.contains(&format!("port = {PORT_MYSQL}")));
        assert!(mariadb_cfg.contains(&format!("port = {PORT_MARIADB}")));
        assert!(mysql_cfg.contains("data/mysql/8.4"));
        assert!(mariadb_cfg.contains("data/mariadb/11.4"));
        assert_ne!(
            db_named_pipe_path("mysql", "8.4.5"),
            db_named_pipe_path("mariadb", "11.4.4")
        );
        assert!(mysql_cfg.contains("socket = myenv-mysql-8.4.5"));
        assert!(mariadb_cfg.contains("socket = myenv-mariadb-11.4.4"));

        // Empty DataDirs pass guard and produce valid non-shell init commands
        let mysql_data = db_data_dir(&data_dir, "mysql", "8.4.5").unwrap();
        let mariadb_data = db_data_dir(&data_dir, "mariadb", "11.4.4").unwrap();
        let pg_data = db_data_dir(&data_dir, "postgresql", "17.2").unwrap();
        let mongo_data = db_data_dir(&data_dir, "mongodb", "8.0.4").unwrap();
        fs::create_dir_all(&mysql_data).unwrap();
        fs::create_dir_all(&mariadb_data).unwrap();
        fs::create_dir_all(&pg_data).unwrap();
        fs::create_dir_all(&mongo_data).unwrap();

        assert!(build_db_init_command("mysql", "8.4.5", &mysql_install, &data_dir).is_ok());
        assert!(build_db_init_command("mariadb", "11.4.4", &mariadb_install, &data_dir).is_ok());
        assert!(build_db_init_command("postgresql", "17.2", &pg_install, &data_dir).is_ok());

        // MySQL hard-blocks when ibdata1 exists
        fs::write(mysql_data.join("ibdata1"), b"innodb-system-tablespace").unwrap();
        let mysql_err =
            build_db_init_command("mysql", "8.4.5", &mysql_install, &data_dir).unwrap_err();
        assert_eq!(mysql_err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(mysql_err.message.contains("ibdata1"));

        // MariaDB hard-blocks when mysql/ system directory exists
        fs::create_dir_all(mariadb_data.join("mysql")).unwrap();
        let mariadb_err =
            build_db_init_command("mariadb", "11.4.4", &mariadb_install, &data_dir).unwrap_err();
        assert_eq!(mariadb_err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(mariadb_err.message.contains("mysql/"));

        // PostgreSQL hard-blocks when PG_VERSION exists
        fs::write(pg_data.join("PG_VERSION"), b"17\n").unwrap();
        let pg_err =
            build_db_init_command("postgresql", "17.2", &pg_install, &data_dir).unwrap_err();
        assert_eq!(pg_err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(pg_err.message.contains("PG_VERSION"));

        // MongoDB guard hard-blocks when WiredTiger exists
        fs::write(mongo_data.join("WiredTiger"), b"WiredTiger").unwrap();
        let mongo_err = check_data_dir_init_guard("mongodb", &mongo_data).unwrap_err();
        assert_eq!(mongo_err.code, ErrorCode::ErrConfigSyntaxInvalid);
        assert!(mongo_err.message.contains("WiredTiger"));
    }

    #[test]
    fn php_fastcgi_and_xdebug_pools_use_dedicated_bands_non_shell_and_zero_overlap() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-php-pool-{}", new_uuid_v4())));
        let php_dir = dir.0.join("services").join("php").join("8.4.5");
        fs::create_dir_all(&php_dir).unwrap();
        fs::write(php_dir.join("composer.phar"), b"phar").unwrap();
        fs::write(php_dir.join("pie.phar"), b"phar").unwrap();

        let tools = detect_php_companion_tools(&dir.0, &php_dir);
        assert!(tools.composer_phar.is_some());
        assert!(tools.pie_phar.is_some());

        let mut registry = GlobalPortRegistry::with_v1_defaults();
        let pool = build_php_pool_specs(&php_dir, "8.4.5", 6, true, &mut registry).unwrap();
        assert_eq!(pool.fastcgi_ports.len(), 6);
        assert_eq!(pool.fastcgi_commands.len(), 6);

        for (&port, spec) in pool.fastcgi_ports.iter().zip(pool.fastcgi_commands.iter()) {
            assert!(PHP_FASTCGI_BAND.contains(&port));
            assert_ne!(port, PORT_MINIO_S3);
            assert_ne!(port, PORT_ELASTICSEARCH_HTTP);
            assert_eq!(
                spec.env.get("PHP_FCGI_MAX_REQUESTS").map(String::as_str),
                Some("0")
            );
            assert!(spec.to_non_shell_command().is_ok());
        }

        let xd_port = pool.xdebug_port.unwrap();
        assert!(PHP_XDEBUG_BAND.contains(&xd_port));
        let xd_spec = pool.xdebug_command.unwrap();
        assert!(xd_spec
            .args
            .iter()
            .any(|a| a.contains("zend_extension=php_xdebug.dll")));
        assert_eq!(
            xd_spec.env.get("PHP_FCGI_MAX_REQUESTS").map(String::as_str),
            Some("0")
        );
        assert!(xd_spec.to_non_shell_command().is_ok());
    }

    #[test]
    fn windows_paths_with_spaces_generate_forward_slashed_double_quoted_nginx_and_apache_configs() {
        let spaced_data_dir = PathBuf::from(r"C:\Users\Budi Santoso\MyEnv Data");
        let mgr = ServiceManager::embedded().unwrap();

        let nginx_cfg = mgr
            .generate_default_config("nginx", "1.27.4", &spaced_data_dir, &BTreeMap::new())
            .unwrap();
        assert!(nginx_cfg.contains("\"C:/Users/Budi Santoso/MyEnv Data/vhosts/nginx/*.conf\""));
        assert!(nginx_cfg.contains("\"C:/Users/Budi Santoso/MyEnv Data/logs/nginx-error.log\""));
        assert!(
            !nginx_cfg.contains('\\'),
            "Nginx config must never contain raw Windows backslashes:\n{nginx_cfg}"
        );
        assert!(validate_config_syntax(ConfigFormat::Nginx, &nginx_cfg).is_empty());

        let apache_cfg = mgr
            .generate_default_config("apache", "2.4.62", &spaced_data_dir, &BTreeMap::new())
            .unwrap();
        assert!(apache_cfg.contains(
            "Define SRVROOT \"C:/Users/Budi Santoso/MyEnv Data/services/apache/2.4.62\""
        ));
        assert!(apache_cfg.contains("\"C:/Users/Budi Santoso/MyEnv Data/vhosts/apache/*.conf\""));
        assert!(!apache_cfg.contains('\\'));
        assert!(validate_config_syntax(ConfigFormat::Apache, &apache_cfg).is_empty());
    }

    #[test]
    fn service_config_read_lossless_patch_bak_save_syntax_lock_and_revert_roundtrip() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-cfg-rt-{}", new_uuid_v4())));
        let data_dir = dir.0.join("data-root");
        let php_dir = service_install_dir(&data_dir, "php", "8.4.5").unwrap();
        fs::create_dir_all(&php_dir).unwrap();

        let mgr = ServiceManager::embedded().unwrap();
        let mut registry = GlobalPortRegistry::with_v1_defaults();
        let mut supervisor = ProcessSupervisor::new().unwrap();

        // 1. Read default config -> extract visual fields
        let doc1 = mgr.read_service_config(&data_dir, "php", "8.4.5").unwrap();
        assert!(!doc1.raw_only);
        assert!(doc1.diagnostics.is_empty());
        assert_eq!(
            doc1.visual_fields
                .iter()
                .find(|f| f.key == "memory_limit")
                .unwrap()
                .value,
            "512M"
        );

        // Save initial baseline to disk
        let save1 = mgr
            .validate_and_save_config(
                &data_dir,
                "php",
                "8.4.5",
                &doc1.raw_content,
                false,
                &mut registry,
                &mut supervisor,
            )
            .unwrap();
        assert!(save1.saved);

        // 2. Patch visually via lossless CST -> comments preserved verbatim
        let mut patches = BTreeMap::new();
        patches.insert("memory_limit".into(), "1024M".into());
        patches.insert("max_execution_time".into(), "300".into());

        let patched = mgr
            .patch_visual_config(&data_dir, "php", "8.4.5", None, &patches)
            .unwrap();
        assert!(!patched.raw_only);
        assert!(patched
            .raw_content
            .contains("memory_limit = 1024M ; Local development memory cap\r\n"));
        assert!(patched
            .raw_content
            .contains("max_execution_time = 300 ; Max script execution seconds\r\n"));

        // Save v2 -> creates .bak snapshot of v1
        let save2 = mgr
            .validate_and_save_config(
                &data_dir,
                "php",
                "8.4.5",
                &patched.raw_content,
                false,
                &mut registry,
                &mut supervisor,
            )
            .unwrap();
        assert!(save2.saved);
        assert!(save2.backup_path.is_some());

        // 3. Broken syntax locks visual mode (rawOnly = true) and blocks save
        let broken = "[PHP\r\nmemory_limit = 1024M\r\n";
        let locked = mgr
            .patch_visual_config(&data_dir, "php", "8.4.5", Some(broken), &patches)
            .unwrap();
        assert!(locked.raw_only);
        assert!(!locked.diagnostics.is_empty());

        let save_err = mgr
            .validate_and_save_config(
                &data_dir,
                "php",
                "8.4.5",
                broken,
                false,
                &mut registry,
                &mut supervisor,
            )
            .unwrap_err();
        assert_eq!(save_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 4. Revert restores exact v1 snapshot and reports exact 2 lines changed
        let reverted = mgr
            .revert_last_valid_config(&data_dir, "php", "8.4.5")
            .unwrap();
        assert_eq!(reverted.raw_content, doc1.raw_content);
        assert_eq!(reverted.lines_changed, 2);
        assert_eq!(
            reverted
                .visual_fields
                .iter()
                .find(|f| f.key == "memory_limit")
                .unwrap()
                .value,
            "512M"
        );
    }

    #[test]
    fn start_port_guard_blocks_pid4_http_sys_and_busy_user_ports_cleanly() {
        let registry = GlobalPortRegistry::with_v1_defaults();
        let live = vec![
            LivePortOwner {
                port: 80,
                protocol: PortProtocol::Tcp,
                local_addr: "0.0.0.0".into(),
                pid: 4,
                process_name: "System (HTTP.sys)".into(),
                start_time_ns: 0,
                exe_path: None,
                is_pid4_http_sys: true,
                http_sys_suspects: vec!["W3SVC (IIS)".into()],
            },
            LivePortOwner {
                port: 3306,
                protocol: PortProtocol::Tcp,
                local_addr: "127.0.0.1".into(),
                pid: 8888,
                process_name: "mysqld.exe".into(),
                start_time_ns: 1000,
                exe_path: Some(r"C:\xampp\mysql\bin\mysqld.exe".into()),
                is_pid4_http_sys: false,
                http_sys_suspects: Vec::new(),
            },
        ];

        let pid4_err =
            check_live_ports_for_service_start("nginx", &[80, 443], &registry, &live).unwrap_err();
        assert_eq!(pid4_err.code, ErrorCode::ErrPid4SystemProtected);
        assert!(pid4_err
            .remediation_hint
            .as_deref()
            .unwrap()
            .contains("8080/8443"));

        let busy_err =
            check_live_ports_for_service_start("mysql", &[3306], &registry, &live).unwrap_err();
        assert_eq!(busy_err.code, ErrorCode::ErrPortInUse);
        assert!(busy_err.message.contains("8888"));
    }

    #[test]
    fn node_version_parser_and_php_extension_catalog_integration() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-rt-ext-{}", new_uuid_v4())));
        let project_dir = dir.0.join("app");
        fs::create_dir_all(&project_dir).unwrap();
        fs::write(project_dir.join(".nvmrc"), "# project pin\nv22.14.0\n").unwrap();
        assert_eq!(
            parse_node_version_file(&project_dir),
            Some("22.14.0".to_string())
        );

        let php_dir = dir.0.join("services").join("php").join("8.3.17");
        fs::create_dir_all(php_dir.join("ext")).unwrap();
        fs::write(php_dir.join("php8ts.dll"), b"ts-dll").unwrap();
        fs::write(php_dir.join("ext").join("php_gd.dll"), b"gd-dll").unwrap();
        fs::write(
            php_dir.join("php.ini"),
            "[PHP]\r\n;extension=gd ; image lib\r\n",
        )
        .unwrap();

        // Auto-detects TS and VS16 for PHP 8.3
        let cat = list_php_extensions(&php_dir, "8.3.17", None, None, "x64").unwrap();
        assert_eq!(cat.thread_safety, PhpThreadSafety::Ts);
        assert_eq!(cat.compiler, PhpCompiler::Vs16);
        assert!(
            cat.extensions
                .iter()
                .find(|e| e.id == "gd")
                .unwrap()
                .installed
        );

        // Rejects incompatible VS17 compiler override for PHP 8.3
        let bad_toggle = toggle_php_extension(
            &php_dir,
            "8.3.17",
            "gd",
            true,
            Some(PhpThreadSafety::Ts),
            Some(PhpCompiler::Vs17),
            "x64",
        )
        .unwrap_err();
        assert_eq!(bad_toggle.code, ErrorCode::ErrConfigSyntaxInvalid);

        // Succeeds with valid TS + VS16 and preserves inline comment
        let ok_toggle =
            toggle_php_extension(&php_dir, "8.3.17", "gd", true, None, None, "x64").unwrap();
        assert!(ok_toggle.enabled);
        let updated_ini = fs::read_to_string(php_dir.join("php.ini")).unwrap();
        assert!(updated_ini.contains("extension=gd ; image lib\r\n"));
    }

    #[test]
    fn all_12_core_services_generate_valid_configs_and_mailpit_binds_loopback_only() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-12core-{}", new_uuid_v4())));
        let data_dir = dir.0.join("MyEnv Data");
        fs::create_dir_all(&data_dir).unwrap();

        let mgr = ServiceManager::embedded().unwrap();
        let versions = [
            ("nginx", "1.27.4"),
            ("apache", "2.4.62"),
            ("caddy", "2.9.1"),
            ("php", "8.4.5"),
            ("node", "22.14.0"),
            ("bun", "1.2.4"),
            ("deno", "2.2.2"),
            ("mysql", "8.4.5"),
            ("mariadb", "11.4.4"),
            ("postgresql", "17.2"),
            ("redis", "7.4.2"),
            ("mailpit", "1.22.3"),
        ];

        for (service_id, ver) in versions {
            let entry = mgr.manifest().find_service(service_id).unwrap();
            let cfg = mgr
                .generate_default_config(service_id, ver, &data_dir, &entry.default_ports)
                .unwrap();
            let fmt = config_format_for_service(service_id);
            let diags = validate_config_syntax(fmt, &cfg);
            assert!(
                diags.is_empty(),
                "Default config for {service_id} had diagnostics: {diags:?}\n{cfg}"
            );
        }

        // Mailpit start spec must bind strictly to 127.0.0.1
        let mailpit_install = service_install_dir(&data_dir, "mailpit", "1.22.3").unwrap();
        let mailpit_spec = build_service_start_spec(
            "mailpit",
            "1.22.3",
            &mailpit_install,
            &data_dir,
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap();
        assert!(mailpit_spec.args.contains(&"127.0.0.1:1025".to_string()));
        assert!(mailpit_spec.args.contains(&"127.0.0.1:8025".to_string()));
        assert!(mailpit_spec.to_non_shell_command().is_ok());

        // Redis visual config patching preserves comments and updates port + maxmemory + appendonly
        let mut redis_patches = BTreeMap::new();
        redis_patches.insert("port".into(), "6380".into());
        redis_patches.insert("maxmemory".into(), "512mb".into());
        redis_patches.insert("appendonly".into(), "no".into());
        let redis_patched = mgr
            .patch_visual_config(&data_dir, "redis", "7.4.2", None, &redis_patches)
            .unwrap();
        assert!(!redis_patched.raw_only);
        assert!(redis_patched.raw_content.contains("port 6380"));
        assert!(redis_patched.raw_content.contains("maxmemory 512mb"));
        assert!(redis_patched.raw_content.contains("appendonly no"));
        assert!(redis_patched
            .raw_content
            .contains("# MyEnv Managed Redis Configuration"));
    }

    #[test]
    fn validate_and_save_auto_rolls_back_to_bak_when_auto_restart_fails() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-rb-test-{}", new_uuid_v4())));
        let data_dir = dir.0.join("MyEnv");
        let redis_install = service_install_dir(&data_dir, "redis", "7.4.2").unwrap();
        fs::create_dir_all(&redis_install).unwrap();

        let mgr = ServiceManager::embedded().unwrap();
        let mut registry = GlobalPortRegistry::with_v1_defaults();
        let mut supervisor = ProcessSupervisor::new().unwrap();

        // Seed valid initial config on disk
        let cfg_v1 = mgr
            .generate_default_config("redis", "7.4.2", &data_dir, &BTreeMap::new())
            .unwrap();
        let cfg_path = config_path_for_service(&data_dir, "redis", "7.4.2").unwrap();
        save_config_with_backup(&cfg_path, &cfg_v1, ConfigFormat::Conf).unwrap();

        // Simulate a currently running supervised process under "redis:7.4.2" while the real
        // redis-server.exe binary is intentionally absent so restart_service fails cleanly.
        let benign_cmd =
            myenv_core::platform::NonShellCommand::new(r"C:\Windows\System32\ping.exe")
                .unwrap()
                .args(["-n", "30", "127.0.0.1"])
                .unwrap();
        supervisor
            .spawn_managed("redis:7.4.2", &benign_cmd)
            .unwrap();

        let cfg_v2 = cfg_v1.replace("maxmemory 256mb", "maxmemory 512mb");
        let save_res = mgr
            .validate_and_save_config(
                &data_dir,
                "redis",
                "7.4.2",
                &cfg_v2,
                true,
                &mut registry,
                &mut supervisor,
            )
            .unwrap();

        assert!(!save_res.saved);
        assert!(!save_res.restarted);
        assert!(save_res.rolled_back);
        assert!(save_res.rollback_reason.is_some());
        assert_eq!(fs::read_to_string(&cfg_path).unwrap(), cfg_v1);

        supervisor.stop_all();
    }

    #[test]
    fn h2_non_ini_visual_patching_blocks_directive_injection_unallowlisted_keys_and_bad_types() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-h2-nonini-{}", new_uuid_v4())));
        let data_dir = dir.0.join("MyEnv");
        fs::create_dir_all(&data_dir).unwrap();
        let mgr = ServiceManager::embedded().unwrap();

        // 1. Nginx single-line directive injection `; load_module evil.so;` rejected
        let mut nginx_inject = BTreeMap::new();
        nginx_inject.insert(
            "worker_processes".into(),
            "auto; load_module evil.so;".into(),
        );
        assert_eq!(
            mgr.patch_visual_config(&data_dir, "nginx", "1.27.4", None, &nginx_inject)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        // 2. Unallowlisted key rejected across nginx / redis / apache
        let mut nginx_unallowlisted = BTreeMap::new();
        nginx_unallowlisted.insert("load_module".into(), "evil.so".into());
        assert_eq!(
            mgr.patch_visual_config(&data_dir, "nginx", "1.27.4", None, &nginx_unallowlisted)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        let mut redis_unallowlisted = BTreeMap::new();
        redis_unallowlisted.insert("save".into(), "900".into());
        assert_eq!(
            mgr.patch_visual_config(&data_dir, "redis", "7.4.2", None, &redis_unallowlisted)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        // 3. Conf multi-line key/value injection and forbidden punctuation rejected
        let mut conf_bad_key = BTreeMap::new();
        conf_bad_key.insert("port\nrequirepass pwned".into(), "6380".into());
        assert_eq!(
            mgr.patch_visual_config(&data_dir, "redis", "7.4.2", None, &conf_bad_key)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        for bad_val in [
            "6380\nrequirepass pwned",
            "6380; eval evil",
            "6380 { evil }",
            "6380 # comment",
            "0",
            "70000",
            "abc",
        ] {
            let mut p = BTreeMap::new();
            p.insert("port".into(), bad_val.into());
            assert_eq!(
                mgr.patch_visual_config(&data_dir, "redis", "7.4.2", None, &p)
                    .unwrap_err()
                    .code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for redis port '{bad_val}'"
            );
        }

        // 4. Schema-typed boolean & count checks
        let mut bad_bool = BTreeMap::new();
        bad_bool.insert("appendonly".into(), "maybe".into());
        assert_eq!(
            mgr.patch_visual_config(&data_dir, "redis", "7.4.2", None, &bad_bool)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        let mut bad_workers = BTreeMap::new();
        bad_workers.insert("worker_connections".into(), "0".into());
        assert_eq!(
            mgr.patch_visual_config(&data_dir, "nginx", "1.27.4", None, &bad_workers)
                .unwrap_err()
                .code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        // 5. Valid schema-typed nginx edits succeed cleanly
        let mut good_nginx = BTreeMap::new();
        good_nginx.insert("worker_processes".into(), "4".into());
        good_nginx.insert("worker_connections".into(), "2048".into());
        good_nginx.insert("port".into(), "8080".into());
        let res = mgr
            .patch_visual_config(&data_dir, "nginx", "1.27.4", None, &good_nginx)
            .unwrap();
        assert!(!res.raw_only);
        assert!(res.diagnostics.is_empty());
        assert!(res.raw_content.contains("worker_processes 4;"));
        assert!(res.raw_content.contains("worker_connections 2048;"));
        assert!(res.raw_content.contains("listen 127.0.0.1:8080;"));
    }

    #[test]
    fn m5_port_override_validation_and_reservation_rollback_on_spawn_failure() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-m5-port-{}", new_uuid_v4())));
        let data_dir = dir.0.join("MyEnv");
        let mgr = ServiceManager::embedded().unwrap();

        let redis_entry = mgr.manifest().find_service("redis").unwrap();
        let mysql_entry = mgr.manifest().find_service("mysql").unwrap();
        let nginx_entry = mgr.manifest().find_service("nginx").unwrap();

        // Rejects privileged port 80 for redis & mysql, rejects 0 and 22 for nginx, allows 80/443 for nginx
        assert_eq!(
            validate_port_override(redis_entry, 80).unwrap_err().code,
            ErrorCode::ErrPortInUse
        );
        assert_eq!(
            validate_port_override(mysql_entry, 80).unwrap_err().code,
            ErrorCode::ErrPortInUse
        );
        assert_eq!(
            validate_port_override(nginx_entry, 0).unwrap_err().code,
            ErrorCode::ErrPortInUse
        );
        assert_eq!(
            validate_port_override(nginx_entry, 22).unwrap_err().code,
            ErrorCode::ErrPortInUse
        );
        assert!(validate_port_override(nginx_entry, 80).is_ok());
        assert!(validate_port_override(nginx_entry, 443).is_ok());
        assert!(validate_port_override(redis_entry, 6399).is_ok());

        // Set up an installed non-runnable nginx stub binary so start_service reserves ports
        // and then fails at supervisor.spawn_managed, proving newly reserved ports are rolled back!
        let nginx_install = service_install_dir(&data_dir, "nginx", "1.27.4").unwrap();
        fs::create_dir_all(&nginx_install).unwrap();
        fs::write(
            nginx_install.join("nginx.exe"),
            b"not-a-valid-pe-executable",
        )
        .unwrap();

        let mut registry = GlobalPortRegistry::with_v1_defaults();
        let mut supervisor = ProcessSupervisor::new().unwrap();

        let mut overrides = BTreeMap::new();
        overrides.insert("http".to_string(), 18080);
        overrides.insert("https".to_string(), 18443);

        assert!(registry.check_conflict(18080, PortProtocol::Tcp).is_none());
        assert!(registry.check_conflict(18443, PortProtocol::Tcp).is_none());

        let spawn_err = mgr
            .start_service(
                &data_dir,
                "nginx",
                "1.27.4",
                Some(&overrides),
                &mut registry,
                &mut supervisor,
            )
            .unwrap_err();
        assert_eq!(spawn_err.code, ErrorCode::ErrProcessStartFailed);

        // Both newly reserved ports MUST be rolled back cleanly after spawn failure!
        assert!(
            registry.check_conflict(18080, PortProtocol::Tcp).is_none(),
            "Port 18080 must be rolled back when spawn_managed fails"
        );
        assert!(
            registry.check_conflict(18443, PortProtocol::Tcp).is_none(),
            "Port 18443 must be rolled back when spawn_managed fails"
        );
        // Pre-existing v1 default ports (e.g. MySQL :3306) must remain intact
        assert!(registry
            .check_conflict(PORT_MYSQL, PortProtocol::Tcp)
            .is_some());

        // Privileged port override for redis is blocked inside start_service too
        let redis_install = service_install_dir(&data_dir, "redis", "7.4.2").unwrap();
        fs::create_dir_all(&redis_install).unwrap();
        fs::write(redis_install.join("redis-server.exe"), b"stub").unwrap();
        let mut bad_redis_port = BTreeMap::new();
        bad_redis_port.insert("tcp".to_string(), 80);
        let priv_err = mgr
            .start_service(
                &data_dir,
                "redis",
                "7.4.2",
                Some(&bad_redis_port),
                &mut registry,
                &mut supervisor,
            )
            .unwrap_err();
        assert_eq!(priv_err.code, ErrorCode::ErrPortInUse);
    }
}
