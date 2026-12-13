use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::new_uuid_v4;
use crate::paths::validate_local_path_no_reparse;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub const MYENV_PROJECT_FILENAME: &str = "myenv.json";
pub const MYENV_LOCAL_OVERRIDE_FILENAME: &str = "myenv.local.json";
pub const MYENV_PROJECT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MyEnvProjectPhpConfig {
    pub version: Option<String>,
    pub extensions: Vec<String>,
    pub ini: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MyEnvProjectNodeConfig {
    pub version: Option<String>,
    pub package_manager: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MyEnvProjectConfig {
    pub schema_version: u32,
    pub php: Option<MyEnvProjectPhpConfig>,
    pub node: Option<MyEnvProjectNodeConfig>,
    pub services: Vec<String>,
    pub scripts: BTreeMap<String, String>,
}

impl Default for MyEnvProjectConfig {
    fn default() -> Self {
        Self {
            schema_version: MYENV_PROJECT_SCHEMA_VERSION,
            php: None,
            node: None,
            services: Vec::new(),
            scripts: BTreeMap::new(),
        }
    }
}

/// Frozen Phase 3 IPC DTO matching `SiteProjectConfigSyncResult`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteProjectConfigSyncResult {
    pub site_id: String,
    pub myenv_json_path: String,
    pub local_override_path: String,
    pub has_local_override: bool,
    pub team_config: MyEnvProjectConfig,
    pub effective_config: MyEnvProjectConfig,
    pub local_overridden_keys: Vec<String>,
    pub validation_warnings: Vec<String>,
}

/// Validates a [`MyEnvProjectConfig`] and returns non-fatal warnings for UI display.
pub fn validate_project_config(cfg: &MyEnvProjectConfig) -> Vec<String> {
    let mut warnings = Vec::new();
    if cfg.schema_version != MYENV_PROJECT_SCHEMA_VERSION {
        warnings.push(format!(
            "Unsupported myenv.json schemaVersion {} (expected {})",
            cfg.schema_version, MYENV_PROJECT_SCHEMA_VERSION
        ));
    }

    if let Some(php) = &cfg.php {
        let mut seen = HashSet::new();
        for ext in &php.extensions {
            let trimmed = ext.trim();
            if trimmed.is_empty() {
                warnings.push("Empty PHP extension entry in php.extensions".to_string());
            } else if !seen.insert(trimmed.to_ascii_lowercase()) {
                warnings.push(format!(
                    "Duplicate PHP extension '{trimmed}' in php.extensions"
                ));
            }
        }
    }

    if let Some(node) = &cfg.node {
        if let Some(pm) = &node.package_manager {
            let norm = pm.trim().to_ascii_lowercase();
            if !norm.is_empty() && !matches!(norm.as_str(), "npm" | "pnpm" | "yarn" | "bun") {
                warnings.push(format!(
                    "Unrecognized node.packageManager '{pm}' (expected npm, pnpm, yarn, or bun)"
                ));
            }
        }
    }

    let mut seen_services = HashSet::new();
    for svc in &cfg.services {
        let trimmed = svc.trim();
        if trimmed.is_empty() {
            warnings.push("Empty service name in services list".to_string());
        } else if !seen_services.insert(trimmed.to_ascii_lowercase()) {
            warnings.push(format!("Duplicate service '{trimmed}' in services list"));
        }
    }

    for (name, cmd) in &cfg.scripts {
        if name.trim().is_empty() {
            warnings.push("Empty script name in scripts map".to_string());
        }
        if cmd.trim().is_empty() {
            warnings.push(format!("Script '{name}' has an empty command value"));
        }
    }

    warnings
}

/// Non-destructively deep-merges `team_config` (`myenv.json`) with raw `local_override_json`
/// (`myenv.local.json`), tracking every key overridden by the local file.
pub fn merge_project_configs(
    team_config: &MyEnvProjectConfig,
    local_override_json: Option<&Value>,
) -> MyEnvResult<(MyEnvProjectConfig, Vec<String>)> {
    let mut effective = team_config.clone();
    let mut overridden_keys = Vec::new();

    let Some(local_val) = local_override_json else {
        return Ok((effective, overridden_keys));
    };

    let Some(obj) = local_val.as_object() else {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "myenv.local.json must contain a top-level JSON object",
        ));
    };

    if let Some(sv) = obj.get("schemaVersion").and_then(Value::as_u64) {
        effective.schema_version = sv as u32;
        overridden_keys.push("schemaVersion".to_string());
    }

    if let Some(php_val) = obj.get("php") {
        if php_val.is_null() {
            effective.php = None;
            overridden_keys.push("php".to_string());
        } else if let Some(php_obj) = php_val.as_object() {
            let eff_php = effective
                .php
                .get_or_insert_with(MyEnvProjectPhpConfig::default);

            if let Some(ver) = php_obj.get("version") {
                eff_php.version = ver.as_str().map(str::to_string);
                overridden_keys.push("php.version".to_string());
            }
            if let Some(exts) = php_obj.get("extensions").and_then(Value::as_array) {
                eff_php.extensions = exts
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                overridden_keys.push("php.extensions".to_string());
            }
            if let Some(ini_obj) = php_obj.get("ini").and_then(Value::as_object) {
                for (k, v) in ini_obj {
                    let str_val = match v {
                        Value::String(s) => s.clone(),
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => continue,
                    };
                    eff_php.ini.insert(k.clone(), str_val);
                    overridden_keys.push(format!("php.ini.{k}"));
                }
            }
        }
    }

    if let Some(node_val) = obj.get("node") {
        if node_val.is_null() {
            effective.node = None;
            overridden_keys.push("node".to_string());
        } else if let Some(node_obj) = node_val.as_object() {
            let eff_node = effective
                .node
                .get_or_insert_with(MyEnvProjectNodeConfig::default);
            if let Some(ver) = node_obj.get("version") {
                eff_node.version = ver.as_str().map(str::to_string);
                overridden_keys.push("node.version".to_string());
            }
            if let Some(pm) = node_obj.get("packageManager") {
                eff_node.package_manager = pm.as_str().map(str::to_string);
                overridden_keys.push("node.packageManager".to_string());
            }
        }
    }

    if let Some(services) = obj.get("services").and_then(Value::as_array) {
        effective.services = services
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        overridden_keys.push("services".to_string());
    }

    if let Some(scripts_obj) = obj.get("scripts").and_then(Value::as_object) {
        for (k, v) in scripts_obj {
            if let Some(s) = v.as_str() {
                effective.scripts.insert(k.clone(), s.to_string());
                overridden_keys.push(format!("scripts.{k}"));
            }
        }
    }

    overridden_keys.sort();
    overridden_keys.dedup();
    Ok((effective, overridden_keys))
}

/// Reads and optionally updates `myenv.json` atomically while preserving `myenv.local.json`
/// completely untouched and computing the deep-merged `effectiveConfig`.
pub fn sync_project_config(
    site_id: &str,
    project_root: &Path,
    new_team_config: Option<MyEnvProjectConfig>,
) -> MyEnvResult<SiteProjectConfigSyncResult> {
    validate_local_path_no_reparse(project_root)?;

    let team_path = project_root.join(MYENV_PROJECT_FILENAME);
    let local_path = project_root.join(MYENV_LOCAL_OVERRIDE_FILENAME);
    validate_local_path_no_reparse(&team_path)?;
    validate_local_path_no_reparse(&local_path)?;

    let team_config = if let Some(cfg) = new_team_config {
        write_json_atomic(&team_path, &cfg)?;
        cfg
    } else if team_path.is_file() {
        let raw = fs::read_to_string(&team_path).map_err(|e| {
            MyEnvError::from_io(format!("Failed reading {}", team_path.display()), e)
        })?;
        serde_json::from_str::<MyEnvProjectConfig>(&raw)?
    } else {
        MyEnvProjectConfig::default()
    };

    let (has_local_override, local_val) = if local_path.is_file() {
        let raw_local = fs::read_to_string(&local_path).map_err(|e| {
            MyEnvError::from_io(format!("Failed reading {}", local_path.display()), e)
        })?;
        let parsed: Value = serde_json::from_str(&raw_local)?;
        (true, Some(parsed))
    } else {
        (false, None)
    };

    let (effective_config, local_overridden_keys) =
        merge_project_configs(&team_config, local_val.as_ref())?;
    let mut validation_warnings = validate_project_config(&team_config);
    for w in validate_project_config(&effective_config) {
        if !validation_warnings.contains(&w) {
            validation_warnings.push(w);
        }
    }

    Ok(SiteProjectConfigSyncResult {
        site_id: site_id.to_string(),
        myenv_json_path: team_path.to_string_lossy().into_owned(),
        local_override_path: local_path.to_string_lossy().into_owned(),
        has_local_override,
        team_config,
        effective_config,
        local_overridden_keys,
        validation_warnings,
    })
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> MyEnvResult<()> {
    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Path has no parent directory: {}", path.display()),
        )
    })?;
    fs::create_dir_all(parent)?;

    let serialized = serde_json::to_string_pretty(value)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("myenv.json");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(serialized.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp file {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed replacing {}", path.display()),
            err,
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::path::PathBuf;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn merges_myenv_json_and_local_override_without_touching_local_file() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-proj-test-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();

        let local_raw = r#"{
  "php": {
    "version": "8.3",
    "ini": {
      "memory_limit": "1024M"
    }
  },
  "scripts": {
    "dev": "npm run dev -- --port 5175"
  }
}
"#;
        let local_path = dir.0.join(MYENV_LOCAL_OVERRIDE_FILENAME);
        fs::write(&local_path, local_raw).unwrap();

        let mut team_ini = BTreeMap::new();
        team_ini.insert("memory_limit".to_string(), "512M".to_string());
        team_ini.insert("upload_max_filesize".to_string(), "64M".to_string());

        let mut team_scripts = BTreeMap::new();
        team_scripts.insert("dev".to_string(), "composer run dev".to_string());
        team_scripts.insert("test".to_string(), "php artisan test".to_string());

        let team_cfg = MyEnvProjectConfig {
            schema_version: 1,
            php: Some(MyEnvProjectPhpConfig {
                version: Some("8.4".to_string()),
                extensions: vec!["pdo_mysql".to_string(), "redis".to_string()],
                ini: team_ini,
            }),
            node: Some(MyEnvProjectNodeConfig {
                version: Some("22".to_string()),
                package_manager: Some("pnpm".to_string()),
            }),
            services: vec![
                "nginx".to_string(),
                "mysql".to_string(),
                "redis".to_string(),
            ],
            scripts: team_scripts,
        };

        let result = sync_project_config("site-1", &dir.0, Some(team_cfg)).unwrap();
        assert!(result.has_local_override);
        assert!(result.validation_warnings.is_empty());

        // Team config preserves original values
        assert_eq!(
            result.team_config.php.as_ref().unwrap().version.as_deref(),
            Some("8.4")
        );

        // Effective config applies local overrides while keeping non-overridden team keys
        let eff_php = result.effective_config.php.as_ref().unwrap();
        assert_eq!(eff_php.version.as_deref(), Some("8.3"));
        assert_eq!(
            eff_php.ini.get("memory_limit").map(String::as_str),
            Some("1024M")
        );
        assert_eq!(
            eff_php.ini.get("upload_max_filesize").map(String::as_str),
            Some("64M")
        );
        assert_eq!(eff_php.extensions, vec!["pdo_mysql", "redis"]);
        assert_eq!(
            result
                .effective_config
                .scripts
                .get("dev")
                .map(String::as_str),
            Some("npm run dev -- --port 5175")
        );
        assert_eq!(
            result
                .effective_config
                .scripts
                .get("test")
                .map(String::as_str),
            Some("php artisan test")
        );

        assert!(result
            .local_overridden_keys
            .contains(&"php.version".to_string()));
        assert!(result
            .local_overridden_keys
            .contains(&"php.ini.memory_limit".to_string()));
        assert!(result
            .local_overridden_keys
            .contains(&"scripts.dev".to_string()));

        // Local file MUST remain byte-for-byte untouched!
        let local_after = fs::read_to_string(&local_path).unwrap();
        assert_eq!(local_after, local_raw);
    }
}
