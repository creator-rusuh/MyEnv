pub mod config;
pub mod config_patcher;
#[cfg(feature = "sqlite-bundled")]
pub mod cron_repository;
pub mod db;
pub mod dispatch;
pub mod env_file;
pub mod environment;
pub mod error;
pub mod hosts;
pub mod myenv_project;
pub mod nic_dns;
pub mod paths;
pub mod platform;
pub mod proxy_secrets;
pub mod qr;
pub mod ssl;
pub mod vhost;

pub use config::Settings;
pub use config_patcher::{
    backup_path_for, count_lines_changed, is_php_extension_enabled_in_ini, normalize_php_ext_stem,
    patch_ini_directives, patch_ini_directives_with_section, revert_last_valid_config,
    save_config_with_backup, toggle_php_extension_in_ini, validate_config_syntax,
    validate_ini_syntax, ConfigDiagnostic, ConfigFormat, DiagnosticSeverity, IniCstDocument,
    IniPatchOutcome, IniSpan, IniToken, RevertedConfig, SavedConfigBackup, MAX_CONFIG_RAW_BYTES,
    MAX_PATCH_KEY_BYTES, MAX_PATCH_VALUE_BYTES, MAX_SECTION_NAME_BYTES,
};
pub use db::AllocatedPortRecord;
pub use dispatch::{dispatch_cli_mode, parse_cli_mode, CliMode};
pub use env_file::{
    is_app_debug_enabled_in_content, is_secret_env_key, read_env_masked, save_env_entries,
    validate_env_key, MaskedEnvEntry, SaveEnvEntryInput, SiteEnvDocument, ENV_SECRET_MASK_SENTINEL,
};
pub use environment::{
    default_shell_profile_path, execution_policy_requires_consent, expand_windows_env_vars,
    get_toolchains, has_shell_hook_installed, inspect_powershell_execution_policy,
    inspect_shell_hooks, install_shell_hook, install_shell_hook_at, is_project_dir_allowed,
    list_allowlist, list_path_entries, parse_myenv_file, parse_windows_path_entries,
    remove_allowlist_dir, remove_hook_from_profile, render_profile_with_hook,
    render_shell_hook_snippet, save_user_path, trust_project_dir, uninstall_shell_hook,
    uninstall_shell_hook_at, validate_and_join_user_path, DevToolchainId, DevToolchainSummary,
    MyEnvAllowlistEntry, MyEnvProjectFile, PathEntryScope, ShellHookStatus, ShellKind,
    WindowsPathEntry, WindowsPathSnapshot, ALLOWLIST_FILENAME, DEFAULT_GIT_BASH_HOOK_TEMPLATE,
    DEFAULT_POWERSHELL_HOOK_TEMPLATE, PROJECT_MYENV_FILENAME, PS_POLICY_PREVIEW_CMD,
    SHELL_HOOK_BEGIN_MARKER, SHELL_HOOK_END_MARKER,
};
pub use error::{ErrorCode, MyEnvError, MyEnvResult};
pub use hosts::{
    apply_hosts_atomic, apply_managed_hosts_atomic, delete_hosts_profile, get_hosts_profile,
    hosts_profiles_dir, list_hosts_profiles, parse_hosts_content, read_hosts_file,
    render_hosts_with_custom_and_managed, render_hosts_with_managed_block, save_hosts_profile,
    validate_host_entry, validate_hosts_profile_id, FlushDnsResult, HostsDocument,
    HostsProfileRecord, HostsSaveResult, ManagedHostEntry, SaveHostsProfileRequest,
    SaveHostsRequest, HOSTS_BEGIN_MARKER, HOSTS_END_MARKER, HOSTS_PROFILES_DIR_NAME,
};
pub use myenv_project::{
    merge_project_configs, sync_project_config, validate_project_config, MyEnvProjectConfig,
    MyEnvProjectNodeConfig, MyEnvProjectPhpConfig, SiteProjectConfigSyncResult,
    MYENV_LOCAL_OVERRIDE_FILENAME, MYENV_PROJECT_FILENAME, MYENV_PROJECT_SCHEMA_VERSION,
};
pub use nic_dns::{
    clear_dns_snapshot, list_windows_nic_dns, load_dns_snapshot, save_dns_snapshot, NicDnsAdapter,
    NicDnsSnapshot,
};
pub use paths::{
    detect_cloud_sync_provider, guard_non_cloud_sync_dir, is_metadata_reparse_or_symlink,
    is_windows_reserved_device_name, resolve_data_dir, to_forward_slash_quoted,
    to_postgres_single_quoted, validate_config_path_safe, validate_local_path_no_reparse,
    DataDirSource, MyEnvPaths, ResolvedDataDir,
};
pub use platform::{NonShellCommand, OsPlatform, WindowsPlatform};
pub use proxy_secrets::{
    build_proxy_config_view, build_proxy_powershell_snippet, delete_tunnel_token,
    list_saved_tunnel_profiles, load_proxy_config_view, load_proxy_credentials, load_tunnel_token,
    protect_user_bytes, proxy_auth_secret_path, proxy_config_meta_path, redact_proxy_url,
    save_proxy_config, save_tunnel_token, secrets_dir, tunnel_token_secret_path,
    unprotect_user_bytes, validate_no_proxy, validate_proxy_url, validate_tunnel_profile_name,
    ProxyConfigView, ProxyCredentials, ProxyLatencyResult, SaveProxyConfigRequest,
    SavedTunnelTokenInfo, DEFAULT_NO_PROXY, DPAPI_PROXY_AUTH_ENTROPY, DPAPI_TUNNEL_TOKEN_ENTROPY,
    MAX_TUNNEL_PROFILE_NAME_LEN, PROXY_AUTH_SECRET_FILENAME, PROXY_CONFIG_FILENAME,
    PROXY_PASSWORD_PLACEHOLDER, SECRETS_DIR_NAME,
};
pub use qr::{
    generate_qr_svg, generate_qr_svg_with_quiet_zone, QrSvgResult, DEFAULT_QR_QUIET_ZONE_MODULES,
    MAX_QR_CONTENT_BYTES, MIN_QR_QUIET_ZONE_MODULES, QR_DARK_COLOR, QR_LIGHT_COLOR,
};
pub use ssl::{
    export_root_ca_cert, inspect_ca_trust_matrix, list_site_certs, CaRuntimeId, CaRuntimeStatus,
    CaTrustMatrix, CaTrustState, RenewAllCertsResult, RetrustRuntimesResult, RootCaExportResult,
    RootCaInfo, SiteCertInfo, SiteCertInventoryItem, SslManager, CERT_EXPIRING_SOON_DAYS,
    ROOT_CA_CERT_FILENAME, ROOT_CA_COMMON_NAME, ROOT_CA_KEY_FILENAME,
};
pub use vhost::{
    build_rewrite_rules, detect_variables_used, load_vhost_template, remove_vhost_files,
    render_vhost_for_site, render_vhost_template, validate_site_id, validate_vhost_domain,
    validate_vhost_syntax, vhost_file_path, write_vhost_atomic, SiteVhostDocument, VhostEngine,
    VhostRenderContext, VhostRewritePreset, DEFAULT_APACHE_VHOST_TEMPLATE,
    DEFAULT_CADDY_VHOST_TEMPLATE, DEFAULT_NGINX_VHOST_TEMPLATE, VHOST_TEMPLATE_VARIABLES,
};

use chrono::{DateTime, Utc};
use rand::RngCore;
use std::time::SystemTime;
use uuid::{Builder, Uuid};

/// Returns the current UTC timestamp using `std::time::SystemTime` (pure Rust, no `raw-dylib`).
pub fn utc_now() -> DateTime<Utc> {
    DateTime::<Utc>::from(SystemTime::now())
}

/// Returns the current UTC timestamp formatted as RFC 3339.
pub fn utc_now_rfc3339() -> String {
    utc_now().to_rfc3339()
}

/// Generates an RFC 4122 random UUID v4 using `rand` OS CSPRNG without `getrandom 0.4` `raw-dylib`.
pub fn new_uuid_v4() -> Uuid {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    Builder::from_random_bytes(bytes).into_uuid()
}
