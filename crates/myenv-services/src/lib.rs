pub mod core_drivers;
pub mod cron_output;
pub mod custom_modules;
pub mod database_manager;
pub mod downloader;
pub mod driver;
pub mod embedded_dns;
pub mod embedded_ftp;
pub mod embedded_http;
pub mod manifest;
pub mod php_extensions;
pub mod port_inspector;
pub mod port_registry;
pub mod service_manager;
pub mod site_orchestrator;
pub mod startup_groups;
pub mod supervisor;
pub mod tunnel_manager;

pub use core_drivers::{
    build_all_drivers, build_config_precheck_command, build_db_init_command, build_php_pool_specs,
    build_runtime_env, build_service_start_spec, build_service_stop_spec,
    check_data_dir_init_guard, config_format_for_service, config_path_for_service, db_data_dir,
    db_major_series, db_named_pipe_path, db_named_pipe_socket_name, detect_php_companion_tools,
    generate_default_config_content, is_mongo_rs0_enabled, is_phase2_core_service,
    list_bundled_tools, mongo_rs0_config_path, parse_node_version_file, resolve_erlang_home,
    resolve_managed_node_exe, service_install_dir, validate_service_segment,
    visual_config_schema_for_service, write_mongo_rs0_enabled, BundledToolStatus,
    CoreServiceDriver, PhpCompanionTools, PhpPoolCommandSpec, ALL_BUILTIN_SERVICE_IDS,
    DEFAULT_PHP_FCGI_WORKERS, MAX_PHP_FCGI_WORKERS, MIN_PHP_FCGI_WORKERS,
    MONGO_RS0_CONFIG_FILENAME, PHASE2_CORE_SERVICE_IDS,
};
pub use custom_modules::{
    control_custom_module, delete_custom_module, get_custom_module, list_custom_modules,
    upsert_custom_module, validate_custom_module_executable,
    validate_custom_module_healthcheck_url, validate_custom_module_id, CustomModuleAction,
    CustomModuleControlResult, CustomModuleRecord, CustomModuleRunMode, CustomModuleRuntimeState,
    UpsertCustomModuleRequest,
};
pub use database_manager::{
    build_engine_dsn, is_system_database, validate_database_name, AdminUiKind, AdminUiLaunchResult,
    DatabaseItem, DatabaseManager, DbEngineStatus, DbSnapshotRecord, DropDatabaseResult,
    PortableDbEngineId, RestoreSnapshotResult,
};
pub use downloader::{
    extract_zip_atomic_swap, extract_zip_atomic_swap_with_limits, sanitize_url_for_display,
    validate_sha256_hex, verify_file_sha256, ChecksumReport, DownloadControl, DownloadManager,
    DownloadProgress, DownloadProxyConfig, DownloadState, ZipExtractionLimits,
    DEFAULT_ZIP_MAX_ENTRIES, DEFAULT_ZIP_MAX_ENTRY_BYTES, DEFAULT_ZIP_MAX_TOTAL_BYTES,
};
pub use driver::{
    AvailableVersion, DiagnoseContext, DiagnoseReport, HealthState, InstallRequest,
    InstalledVersion, LogFileRef, NonShellExecSpec, PlatformSupport, ProgressTx, ProgressUpdate,
    RunningHandle, ServiceCategory, ServiceConfigContext, ServiceDriver, StartContext,
    VisualConfigField,
};
pub use embedded_dns::{
    arm_nic_dns_snapshot, matches_wildcard_tld, nic_dns_snapshot_path, restore_nic_dns_snapshot,
    validate_dns_tld, DnsQueryLogEntry, DnsQuerySource, EmbeddedDnsServer, EmbeddedDnsStatus,
    DEFAULT_DNS_TLD, MAX_EMBEDDED_DNS_LOGS, NIC_DNS_SNAPSHOT_FILENAME,
};
pub use embedded_ftp::{EmbeddedFtpServer, EmbeddedFtpStatus, MAX_EMBEDDED_FTP_LOGS};
pub use embedded_http::{
    EmbeddedHttpLogEntry, EmbeddedHttpServer, EmbeddedHttpStatus, MAX_EMBEDDED_HTTP_LOGS,
};
pub use manifest::{
    BundledToolEntry, ServiceManifest, ServiceManifestEntry, EMBEDDED_SERVICE_MANIFEST_JSON,
    EXPECTED_BUILTIN_MODULE_COUNT, EXPECTED_BUNDLED_TOOL_COUNT,
};
pub use php_extensions::{
    builtin_php_extension_catalog, detect_php_thread_safety, install_php_extension_dll_verified,
    list_php_extensions, parse_php_major_minor, required_compiler_for_php_minor,
    toggle_php_extension, validate_dll_artifact_match, validate_php_extension_compatibility,
    PhpCompiler, PhpDllBuildSpec, PhpExtensionCatalogResponse, PhpExtensionEntry,
    PhpExtensionToggleResult, PhpThreadSafety, BUILTIN_PHP_EXTENSION_COUNT, MAX_PHP_EXT_DLL_BYTES,
};
pub use port_inspector::{
    diagnose_port_conflicts, inspect_http_sys_suspects, inspect_live_tcp_ports, LivePortOwner,
    PortConflictDiagnosis,
};
pub use port_registry::{
    GlobalPortRegistry, PortAllocation, PortBandTag, PortOwnerKind, PortProtocol,
};
pub use service_manager::{
    check_live_ports_for_service_start, validate_port_override, ConfigPatchResult,
    ConfigRevertResult, ConfigSaveResult, ServiceActionResult, ServiceCatalogItem,
    ServiceConfigDocument, ServiceManager, ServiceRuntimeState, VisualConfigFieldValue,
};
pub use site_orchestrator::{
    validate_git_branch_name, validate_git_rel_path, CreateSiteRequest, GitFileStatus,
    GitStatusReport, ParkDirResult, RestartPolicy, SiteDbChoice, SiteOrchestrator, SiteProcessKind,
    SiteProcessRecord, SiteProcessStatus, SiteProvisionResult, SiteRecord, SiteType,
    UpdateSiteRequest, UpsertSiteProcessRequest,
};
pub use startup_groups::{
    SaveStartupGroupRequest, StartupFailurePolicy, StartupGroupAction, StartupGroupConflict,
    StartupGroupConflictReport, StartupGroupExecutionResult, StartupGroupItemInput,
    StartupGroupItemRecord, StartupGroupManager, StartupGroupRecord, StartupGroupStepResult,
    StartupItemRuntimeState, StartupItemType, DEFAULT_STARTUP_GROUP_ID, DEFAULT_STARTUP_GROUP_NAME,
};
pub use supervisor::{is_pid_running, ProcessSupervisor, SupervisedProcessInfo};
pub use tunnel_manager::{
    check_site_exposure, parse_and_validate_loopback_tunnel_url, parse_trycloudflare_url,
    redact_tunnel_secrets, resolve_cloudflared_binary, ShareProvider, StartTunnelRequest,
    TunnelExposureCheck, TunnelLogEvent, TunnelLogStream, TunnelManager, TunnelMode,
    TunnelSessionRecord, TunnelState, BLOCKED_TUNNEL_PORTS, DEFAULT_QUICK_TUNNEL_EXPIRY_MINUTES,
    MAX_TUNNEL_LOG_LINES, TUNNEL_BROADCAST_CAPACITY,
};
