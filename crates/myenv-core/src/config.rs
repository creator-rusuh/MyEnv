use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::new_uuid_v4;
use crate::paths::guard_non_cloud_sync_dir;
use crate::proxy_secrets::validate_proxy_url;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub const SETTINGS_SCHEMA_VERSION: u32 = 2;
pub const MIN_UNDO_TOAST_DURATION_MS: u32 = 8000;
pub const DEFAULT_MCP_PORT: u16 = 7685;
pub const DEFAULT_MCP_APPROVAL_TIMEOUT_SEC: u32 = 30;
pub const DEFAULT_DUMPS_TCP_PORT: u16 = 9912;
pub const DEFAULT_DUMPS_HTTP_PORT: u16 = 9913;
pub const DEFAULT_MODERN_POPOVER_SIZE: [u32; 2] = [320, 480];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivilegeMode {
    #[default]
    HelperDaemon,
    OnDemandUac,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayStyle {
    #[default]
    Classic,
    ModernPopover,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PrivilegeSettings {
    pub mode: PrivilegeMode,
    pub helper_installed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WebSettings {
    pub default_server: String,
    pub tld: String,
    pub dns_mode: String,
    pub embedded_dns_port: u16,
    pub auto_shift_busy_ports: bool,
}

impl Default for WebSettings {
    fn default() -> Self {
        Self {
            default_server: "nginx".to_string(),
            tld: "test".to_string(),
            dns_mode: "hosts".to_string(),
            embedded_dns_port: 53,
            auto_shift_busy_ports: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TraySettings {
    pub style: TrayStyle,
    pub modern_popover_size: [u32; 2],
    pub close_to_tray: bool,
    pub launch_at_login: bool,
}

impl Default for TraySettings {
    fn default() -> Self {
        Self {
            style: TrayStyle::Classic,
            modern_popover_size: DEFAULT_MODERN_POPOVER_SIZE,
            close_to_tray: true,
            launch_at_login: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EditorSettings {
    pub engine: String,
    pub font_size: u16,
    pub tab_size: u8,
    pub word_wrap: bool,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            engine: "codemirror6".to_string(),
            font_size: 13,
            tab_size: 2,
            word_wrap: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct McpSettings {
    pub enabled: bool,
    pub port: u16,
    pub allow_remote: bool,
    pub mask_secrets: bool,
    pub approval_timeout_sec: u32,
    pub destructive_always_allow_forbidden: bool,
    pub allowed_origins: Vec<String>,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_MCP_PORT,
            allow_remote: false,
            mask_secrets: true,
            approval_timeout_sec: DEFAULT_MCP_APPROVAL_TIMEOUT_SEC,
            destructive_always_allow_forbidden: true,
            allowed_origins: vec![
                "http://localhost".to_string(),
                "http://127.0.0.1".to_string(),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DumpsSettings {
    pub tcp_port: u16,
    pub http_port: u16,
    pub slow_query_threshold_ms: u32,
    pub n_plus_one_threshold: u32,
    pub max_retention_events: u32,
}

impl Default for DumpsSettings {
    fn default() -> Self {
        Self {
            tcp_port: DEFAULT_DUMPS_TCP_PORT,
            http_port: DEFAULT_DUMPS_HTTP_PORT,
            slow_query_threshold_ms: 100,
            n_plus_one_threshold: 5,
            max_retention_events: 5000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NetworkSettings {
    pub http_proxy_url: String,
    pub socks5_proxy_url: String,
    pub proxy_auth_enabled: bool,
    pub tunnel_quick_expiry_minutes: u32,
    pub tunnel_cleanup_on_quit: bool,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            http_proxy_url: String::new(),
            socks5_proxy_url: String::new(),
            proxy_auth_enabled: false,
            tunnel_quick_expiry_minutes: 120,
            tunnel_cleanup_on_quit: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SidebarSettings {
    pub collapsed: bool,
    pub hidden_modules: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ToastSettings {
    pub undo_duration_ms: u32,
    pub pause_on_hover_or_focus: bool,
}

impl Default for ToastSettings {
    fn default() -> Self {
        Self {
            undo_duration_ms: MIN_UNDO_TOAST_DURATION_MS,
            pause_on_hover_or_focus: true,
        }
    }
}

/// Global application settings stored in `<DataDir>\settings.json` (`ARCHITECTURE.md §6.1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub schema_version: u32,
    pub language: String,
    pub theme: ThemeMode,
    pub accent_color: String,
    pub data_dir: String,
    pub projects_dir: String,
    pub parked_dirs: Vec<String>,
    pub privilege: PrivilegeSettings,
    pub web: WebSettings,
    pub tray: TraySettings,
    pub editor: EditorSettings,
    pub mcp: McpSettings,
    pub dumps: DumpsSettings,
    pub network: NetworkSettings,
    pub sidebar: SidebarSettings,
    pub toast: ToastSettings,
    pub onboarding_completed: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            language: "en".to_string(),
            theme: ThemeMode::Light,
            accent_color: "cyan".to_string(),
            data_dir: "%LOCALAPPDATA%\\MyEnv".to_string(),
            projects_dir: "%USERPROFILE%\\Sites".to_string(),
            parked_dirs: Vec::new(),
            privilege: PrivilegeSettings::default(),
            web: WebSettings::default(),
            tray: TraySettings::default(),
            editor: EditorSettings::default(),
            mcp: McpSettings::default(),
            dumps: DumpsSettings::default(),
            network: NetworkSettings::default(),
            sidebar: SidebarSettings::default(),
            toast: ToastSettings::default(),
            onboarding_completed: false,
        }
    }
}

impl Settings {
    /// Validates binding v1.5 security, NFR, and WCAG invariants before persisting.
    pub fn validate(&self) -> MyEnvResult<()> {
        if self.schema_version < SETTINGS_SCHEMA_VERSION {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Unsupported settings schemaVersion {} (expected >= {})",
                    self.schema_version, SETTINGS_SCHEMA_VERSION
                ),
            ));
        }

        if !self.data_dir.trim().is_empty() {
            guard_non_cloud_sync_dir(Path::new(self.data_dir.trim()))?;
        }

        if !self.mcp.destructive_always_allow_forbidden {
            return Err(MyEnvError::new(
                ErrorCode::ErrMcpDenied,
                "mcp.destructiveAlwaysAllowForbidden cannot be disabled in MyEnv v1.0",
            )
            .with_hint(
                "Keep destructiveAlwaysAllowForbidden set to true (fail-closed contract).",
            ));
        }

        for origin in &self.mcp.allowed_origins {
            let trimmed = origin.trim();
            if trimmed == "*" || trimmed.contains('*') {
                return Err(MyEnvError::new(
                    ErrorCode::ErrMcpDenied,
                    format!(
                        "Wildcard origin '{origin}' is strictly forbidden in mcp.allowedOrigins"
                    ),
                )
                .with_hint(
                    "Specify explicit loopback origins such as http://localhost or http://127.0.0.1.",
                ));
            }
        }

        if self.mcp.approval_timeout_sec == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "mcp.approvalTimeoutSec must be greater than 0 for fail-closed approval",
            ));
        }

        if self.toast.undo_duration_ms < MIN_UNDO_TOAST_DURATION_MS {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "toast.undoDurationMs ({}) must be >= {}ms for WCAG 2.2 SC 2.2.1 compliance",
                    self.toast.undo_duration_ms, MIN_UNDO_TOAST_DURATION_MS
                ),
            ));
        }

        if self.dumps.tcp_port == self.dumps.http_port {
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                "dumps.tcpPort and dumps.httpPort cannot use the same port",
            ));
        }

        if !self.network.http_proxy_url.trim().is_empty() {
            validate_proxy_url(&self.network.http_proxy_url, true, false)?;
        }
        if !self.network.socks5_proxy_url.trim().is_empty() {
            validate_proxy_url(&self.network.socks5_proxy_url, false, true)?;
        }

        Ok(())
    }

    /// Loads `settings.json` from `path`. Returns v1.5 defaults if the file does not exist yet.
    pub fn load_from_path(path: &Path) -> MyEnvResult<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)
            .map_err(|e| MyEnvError::from_io(format!("Failed to read {}", path.display()), e))?;
        let parsed: Self = serde_json::from_str(&raw)?;
        parsed.validate()?;
        Ok(parsed)
    }

    /// Atomically persists `settings.json` by writing a sibling temp file, fsyncing, and renaming.
    pub fn save_atomic(&self, path: &Path) -> MyEnvResult<()> {
        self.validate()?;

        let parent = path.parent().ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Settings path has no parent directory: {}", path.display()),
            )
        })?;
        fs::create_dir_all(parent).map_err(|e| {
            MyEnvError::from_io(
                format!("Failed to create settings directory {}", parent.display()),
                e,
            )
        })?;

        let serialized = serde_json::to_string_pretty(self)?;
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("settings.json");
        let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

        let write_result = (|| -> std::io::Result<()> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(serialized.as_bytes())?;
            file.write_all(b"\n")?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(err) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(MyEnvError::from_io(
                format!("Failed writing temp settings file {}", tmp_path.display()),
                err,
            ));
        }

        if let Err(rename_err) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(MyEnvError::from_io(
                format!("Failed atomically replacing {}", path.display()),
                rename_err,
            ));
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn default_settings_match_architecture_v15_contract() {
        let s = Settings::default();
        assert_eq!(s.schema_version, 2);
        assert_eq!(s.theme, ThemeMode::Light);
        assert_eq!(s.tray.style, TrayStyle::Classic);
        assert_eq!(s.tray.modern_popover_size, [320, 480]);
        assert_eq!(s.editor.engine, "codemirror6");
        assert_eq!(s.mcp.port, 7685);
        assert_eq!(s.mcp.approval_timeout_sec, 30);
        assert!(s.mcp.destructive_always_allow_forbidden);
        assert_eq!(s.dumps.tcp_port, 9912);
        assert_eq!(s.dumps.http_port, 9913);
        assert_eq!(s.toast.undo_duration_ms, 8000);
        assert!(s.toast.pause_on_hover_or_focus);
        assert!(s.validate().is_ok());

        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["schemaVersion"], 2);
        assert_eq!(json["theme"], "light");
        assert_eq!(json["tray"]["style"], "classic");
        assert_eq!(
            json["tray"]["modernPopoverSize"],
            serde_json::json!([320, 480])
        );
        assert_eq!(json["editor"]["engine"], "codemirror6");
        assert_eq!(json["mcp"]["port"], 7685);
        assert_eq!(json["mcp"]["approvalTimeoutSec"], 30);
        assert_eq!(json["mcp"]["destructiveAlwaysAllowForbidden"], true);
        assert_eq!(json["dumps"]["tcpPort"], 9912);
        assert_eq!(json["dumps"]["httpPort"], 9913);
        assert_eq!(json["toast"]["undoDurationMs"], 8000);
        assert_eq!(json["toast"]["pauseOnHoverOrFocus"], true);
    }

    #[test]
    fn settings_reject_weakening_mcp_or_wcag_invariants() {
        let mut s = Settings::default();
        s.mcp.destructive_always_allow_forbidden = false;
        assert_eq!(s.validate().unwrap_err().code, ErrorCode::ErrMcpDenied);

        let mut s2 = Settings::default();
        s2.toast.undo_duration_ms = 3000;
        assert_eq!(
            s2.validate().unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        let s3 = Settings {
            data_dir: r"C:\Users\Dev\OneDrive\MyEnv".to_string(),
            ..Settings::default()
        };
        assert_eq!(
            s3.validate().unwrap_err().code,
            ErrorCode::ErrCloudSyncDatadir
        );

        let mut s4 = Settings::default();
        s4.mcp.allowed_origins.push("*".to_string());
        assert_eq!(s4.validate().unwrap_err().code, ErrorCode::ErrMcpDenied);

        let mut s5 = Settings::default();
        s5.mcp.allowed_origins = vec!["http://*.localhost".to_string()];
        assert_eq!(s5.validate().unwrap_err().code, ErrorCode::ErrMcpDenied);
    }

    #[test]
    fn atomic_save_and_reload_replaces_existing_file_cleanly() {
        let dir = env::temp_dir().join(format!("myenv-settings-test-{}", new_uuid_v4()));
        let path = dir.join("settings.json");

        // Missing file returns defaults
        let initial = Settings::load_from_path(&path).unwrap();
        assert_eq!(initial, Settings::default());

        // First write
        let mut updated = Settings {
            language: "id".to_string(),
            theme: ThemeMode::Dark,
            ..Settings::default()
        };
        updated.save_atomic(&path).unwrap();

        let loaded = Settings::load_from_path(&path).unwrap();
        assert_eq!(loaded.language, "id");
        assert_eq!(loaded.theme, ThemeMode::Dark);

        // Second overwrite verifies Windows replace-existing behavior
        updated.language = "en".to_string();
        updated.onboarding_completed = true;
        updated.save_atomic(&path).unwrap();

        let reloaded = Settings::load_from_path(&path).unwrap();
        assert_eq!(reloaded.language, "en");
        assert!(reloaded.onboarding_completed);

        let _ = fs::remove_dir_all(&dir);
    }
}
