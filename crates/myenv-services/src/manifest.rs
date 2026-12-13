use crate::driver::{PlatformSupport, ServiceCategory};
use crate::port_registry::{is_reserved_v2_port, PORT_MARIADB, PORT_MYSQL};
use myenv_core::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

/// Exact v1.0 Scope Rescue module counts locked by `docs/SERVICE_MANIFEST.md` v1.3.
pub const EXPECTED_BUILTIN_MODULE_COUNT: usize = 33;
pub const EXPECTED_BUNDLED_TOOL_COUNT: usize = 9;

/// Built-in offline fallback copy of `resources/manifests/service-manifest.json`
/// guaranteeing all 33 built-in modules and 9 bundled tools are always available offline.
pub const EMBEDDED_SERVICE_MANIFEST_JSON: &str =
    include_str!("../../../resources/manifests/service-manifest.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShutdownSignalSpec {
    pub kind: String,
    #[serde(default)]
    pub args: Vec<String>,
    pub graceful_timeout_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckSpec {
    pub kind: String,
    #[serde(default)]
    pub port_key: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    pub interval_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigTemplateSpec {
    pub name: String,
    pub template_ref: String,
    pub target_rel_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSourceSpec {
    pub kind: String,
    #[serde(default)]
    pub index_url: Option<String>,
    #[serde(default)]
    pub allow_custom_version: bool,
    #[serde(default)]
    pub download_url_template: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestVersionEntry {
    pub version: String,
    pub channel: String,
    pub archive_type: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub strip_top_dir: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceManifestEntry {
    pub id: String,
    pub name: String,
    pub category: ServiceCategory,
    #[serde(default)]
    pub exclusive_single_instance: bool,
    pub platform_support: BTreeMap<String, PlatformSupport>,
    #[serde(default)]
    pub default_ports: BTreeMap<String, u16>,
    pub port_registry_group: String,
    pub bin_rel_path: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    pub shutdown_signal: ShutdownSignalSpec,
    pub health_check: HealthCheckSpec,
    #[serde(default)]
    pub config_templates: Vec<ConfigTemplateSpec>,
    #[serde(default)]
    pub log_paths: Vec<String>,
    pub version_sources: VersionSourceSpec,
    #[serde(default)]
    pub versions: Vec<ManifestVersionEntry>,
    pub windows_notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundledToolEntry {
    pub id: String,
    pub name: String,
    pub category: String,
    #[serde(default)]
    pub dependencies: Vec<String>,
    pub bin_rel_path: String,
    pub archive_type: String,
    pub windows_notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceManifest {
    #[serde(rename = "$schema", default)]
    pub schema_uri: Option<String>,
    pub schema_version: u32,
    pub generated_at: String,
    pub services: Vec<ServiceManifestEntry>,
    pub bundled_tools: Vec<BundledToolEntry>,
}

impl ServiceManifest {
    pub fn from_json_str(raw: &str) -> MyEnvResult<Self> {
        let manifest: Self = serde_json::from_str(raw)?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn load_from_file(path: &Path) -> MyEnvResult<Self> {
        let raw = fs::read_to_string(path).map_err(|e| {
            MyEnvError::from_io(
                format!("Failed reading service manifest {}", path.display()),
                e,
            )
        })?;
        Self::from_json_str(&raw)
    }

    /// Loads and validates the compiled-in offline service manifest (33 modules + 9 tools).
    pub fn load_embedded() -> MyEnvResult<Self> {
        Self::from_json_str(EMBEDDED_SERVICE_MANIFEST_JSON)
    }

    /// Loads `<data_dir>\manifests\service-manifest.json` when present on disk, falling back
    /// transparently to [`Self::load_embedded`] when offline or uninitialized.
    pub fn load_for_data_dir(data_dir: &Path) -> MyEnvResult<Self> {
        let override_path = data_dir.join("manifests").join("service-manifest.json");
        if override_path.is_file() {
            Self::load_from_file(&override_path)
        } else {
            Self::load_embedded()
        }
    }

    pub fn find_service(&self, id: &str) -> Option<&ServiceManifestEntry> {
        self.services.iter().find(|s| s.id == id)
    }

    pub fn find_tool(&self, id: &str) -> Option<&BundledToolEntry> {
        self.bundled_tools.iter().find(|t| t.id == id)
    }

    /// Validates all v1.3 `SERVICE_MANIFEST.md` structural and compatibility invariants.
    pub fn validate(&self) -> MyEnvResult<()> {
        if self.schema_version != 1 {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Unsupported service manifest schemaVersion {}",
                    self.schema_version
                ),
            ));
        }

        if self.services.len() != EXPECTED_BUILTIN_MODULE_COUNT {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Expected exactly {} built-in service modules, found {}",
                    EXPECTED_BUILTIN_MODULE_COUNT,
                    self.services.len()
                ),
            ));
        }

        if self.bundled_tools.len() != EXPECTED_BUNDLED_TOOL_COUNT {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Expected exactly {} bundled tools, found {}",
                    EXPECTED_BUNDLED_TOOL_COUNT,
                    self.bundled_tools.len()
                ),
            ));
        }

        // Check unique IDs across both services and bundled tools
        let mut seen_ids = HashSet::new();
        for svc in &self.services {
            if !seen_ids.insert(svc.id.as_str()) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!("Duplicate service manifest ID '{}'", svc.id),
                ));
            }
        }
        for tool in &self.bundled_tools {
            if !seen_ids.insert(tool.id.as_str()) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!("Duplicate bundled tool manifest ID '{}'", tool.id),
                ));
            }
        }

        // Verify FrankenPHP is marked unsupported_native on windows-x64
        let frankenphp = self.find_service("frankenphp").ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Service manifest missing required entry 'frankenphp'",
            )
        })?;
        match frankenphp.platform_support.get("windows-x64") {
            Some(PlatformSupport::UnsupportedNative { .. }) => {}
            other => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!(
                        "frankenphp must be marked unsupported_native on windows-x64, got {other:?}"
                    ),
                ));
            }
        }

        // Verify Redis and Memcached are explicitly marked community_windows_build
        for community_id in ["redis", "memcached"] {
            let svc = self.find_service(community_id).ok_or_else(|| {
                MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    format!("Service manifest missing required entry '{community_id}'"),
                )
            })?;
            match svc.platform_support.get("windows-x64") {
                Some(PlatformSupport::CommunityWindowsBuild { .. }) => {}
                other => {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        format!(
                            "{community_id} must be marked community_windows_build on windows-x64, got {other:?}"
                        ),
                    ));
                }
            }
        }

        // Verify RabbitMQ declares Erlang dependency
        let rabbitmq = self.find_service("rabbitmq").ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Service manifest missing required entry 'rabbitmq'",
            )
        })?;
        if !rabbitmq.dependencies.iter().any(|d| d == "erlang") {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "rabbitmq must declare 'erlang' in its dependencies array",
            ));
        }

        // Verify MySQL (:3306) and MariaDB (:3307) run cleanly in parallel
        let mysql_port = self
            .find_service("mysql")
            .and_then(|s| s.default_ports.get("tcp"))
            .copied();
        let mariadb_port = self
            .find_service("mariadb")
            .and_then(|s| s.default_ports.get("tcp"))
            .copied();
        if mysql_port != Some(PORT_MYSQL) || mariadb_port != Some(PORT_MARIADB) {
            return Err(MyEnvError::new(
                ErrorCode::ErrPortInUse,
                format!(
                    "Expected MySQL on :{PORT_MYSQL} and MariaDB on :{PORT_MARIADB}, got {mysql_port:?}/{mariadb_port:?}"
                ),
            ));
        }

        // Verify no port lands inside reserved v2.0 bands and no two distinct portRegistryGroups collide
        let mut claimed_ports: BTreeMap<u16, (&str, &str)> = BTreeMap::new();
        for svc in &self.services {
            for &port in svc.default_ports.values() {
                if is_reserved_v2_port(port) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPortInUse,
                        format!(
                            "Service '{}' default port {port} violates reserved v2.0 port bands",
                            svc.id
                        ),
                    ));
                }
                if let Some(&(existing_id, existing_group)) = claimed_ports.get(&port) {
                    // Exclusive single-instance groups (e.g. web_server_primary for nginx/apache/caddy/frankenphp) share 80/443 by design
                    if existing_group != svc.port_registry_group {
                        return Err(MyEnvError::new(
                            ErrorCode::ErrPortInUse,
                            format!(
                                "Manifest port collision on :{port} between '{existing_id}' ({existing_group}) and '{}' ({})",
                                svc.id, svc.port_registry_group
                            ),
                        ));
                    }
                } else {
                    claimed_ports.insert(port, (svc.id.as_str(), svc.port_registry_group.as_str()));
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn workspace_service_manifest_validates_exact_33_modules_and_9_tools() {
        let manifest_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("resources")
            .join("manifests")
            .join("service-manifest.json");

        let manifest = ServiceManifest::load_from_file(&manifest_path)
            .expect("resources/manifests/service-manifest.json must parse and validate cleanly");

        assert_eq!(manifest.services.len(), 33);
        assert_eq!(manifest.bundled_tools.len(), 9);

        // Category breakdown: 7 (4 web + 3 network) + 10 lang + 6 db + 7 cache/search/mail + 3 local_ai = 33
        let count_cat = |cat: ServiceCategory| {
            manifest
                .services
                .iter()
                .filter(|s| s.category == cat)
                .count()
        };
        assert_eq!(
            count_cat(ServiceCategory::WebServer) + count_cat(ServiceCategory::Network),
            7
        );
        assert_eq!(count_cat(ServiceCategory::LanguageRuntime), 10);
        assert_eq!(count_cat(ServiceCategory::Database), 6);
        assert_eq!(
            count_cat(ServiceCategory::CacheQueue)
                + count_cat(ServiceCategory::SearchStorage)
                + count_cat(ServiceCategory::Mail),
            7
        );
        assert_eq!(count_cat(ServiceCategory::LocalAi), 3);

        // Spot check Windows compatibility rules
        let frankenphp = manifest.find_service("frankenphp").unwrap();
        assert!(!frankenphp.platform_support["windows-x64"].is_installable_on_host());

        let redis = manifest.find_service("redis").unwrap();
        assert!(matches!(
            redis.platform_support["windows-x64"],
            PlatformSupport::CommunityWindowsBuild { .. }
        ));

        let rabbitmq = manifest.find_service("rabbitmq").unwrap();
        assert!(rabbitmq.dependencies.contains(&"erlang".to_string()));
    }
}
