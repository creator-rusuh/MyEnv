use crate::config_patcher::{
    validate_config_syntax, ConfigFormat, DiagnosticSeverity, MAX_CONFIG_RAW_BYTES,
};
use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::new_uuid_v4;
use crate::paths::{
    is_windows_reserved_device_name, to_forward_slash_quoted, validate_config_path_safe,
    validate_local_path_no_reparse,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Embedded default Nginx VHost template (`resources/templates/vhost/nginx.conf.tmpl`).
pub const DEFAULT_NGINX_VHOST_TEMPLATE: &str =
    include_str!("../../../resources/templates/vhost/nginx.conf.tmpl");

/// Embedded default Apache VHost template (`resources/templates/vhost/apache.conf.tmpl`).
pub const DEFAULT_APACHE_VHOST_TEMPLATE: &str =
    include_str!("../../../resources/templates/vhost/apache.conf.tmpl");

/// Embedded default Caddy VHost template (`resources/templates/vhost/caddyfile.tmpl`).
pub const DEFAULT_CADDY_VHOST_TEMPLATE: &str =
    include_str!("../../../resources/templates/vhost/caddyfile.tmpl");

/// All 14 canonical VHost template variables defined in `docs/SERVICE_MANIFEST.md §3.4`.
pub const VHOST_TEMPLATE_VARIABLES: [&str; 14] = [
    "site_id",
    "domain",
    "root_path",
    "doc_root",
    "http_port",
    "https_port",
    "ssl_enabled",
    "cert_path",
    "key_path",
    "php_fastcgi_upstream",
    "php_xdebug_upstream",
    "proxy_target",
    "access_log",
    "error_log",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VhostEngine {
    Nginx,
    Apache,
    Caddy,
}

impl VhostEngine {
    pub const ALL: [VhostEngine; 3] = [Self::Nginx, Self::Apache, Self::Caddy];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Nginx => "nginx",
            Self::Apache => "apache",
            Self::Caddy => "caddy",
        }
    }

    pub fn template_filename(&self) -> &'static str {
        match self {
            Self::Nginx => "nginx.conf.tmpl",
            Self::Apache => "apache.conf.tmpl",
            Self::Caddy => "caddyfile.tmpl",
        }
    }

    pub fn vhost_extension(&self) -> &'static str {
        match self {
            Self::Nginx | Self::Apache => "conf",
            Self::Caddy => "caddy",
        }
    }

    pub fn default_template(&self) -> &'static str {
        match self {
            Self::Nginx => DEFAULT_NGINX_VHOST_TEMPLATE,
            Self::Apache => DEFAULT_APACHE_VHOST_TEMPLATE,
            Self::Caddy => DEFAULT_CADDY_VHOST_TEMPLATE,
        }
    }

    pub fn config_format(&self) -> ConfigFormat {
        match self {
            Self::Nginx => ConfigFormat::Nginx,
            Self::Apache => ConfigFormat::Apache,
            Self::Caddy => ConfigFormat::Caddy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VhostRewritePreset {
    Laravel,
    Wordpress,
    Spa,
    Proxy,
    Custom,
}

impl VhostRewritePreset {
    pub fn from_framework_and_type(framework: &str, site_type: &str) -> Self {
        let st = site_type.trim().to_ascii_lowercase();
        if st == "proxy" || st == "node" {
            return Self::Proxy;
        }
        match framework.trim().to_ascii_lowercase().as_str() {
            "laravel" => Self::Laravel,
            "wordpress" => Self::Wordpress,
            "vite" | "nextjs" | "spa" | "react" | "vue" => Self::Spa,
            "proxy" => Self::Proxy,
            _ => Self::Laravel,
        }
    }
}

/// Complete rendering context supplying all 14 variables from `SERVICE_MANIFEST.md §3.4`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VhostRenderContext {
    pub site_id: String,
    pub domain: String,
    pub root_path: PathBuf,
    pub doc_root: PathBuf,
    pub http_port: u16,
    pub https_port: u16,
    pub ssl_enabled: bool,
    pub cert_path: PathBuf,
    pub key_path: PathBuf,
    pub php_fastcgi_upstream: String,
    pub php_xdebug_upstream: String,
    pub proxy_target: Option<String>,
    pub access_log: PathBuf,
    pub error_log: PathBuf,
    pub preset: VhostRewritePreset,
    pub ipv6_enabled: bool,
    pub php_enabled: bool,
}

/// Frozen Phase 3 IPC DTO matching `SiteVhostDocument`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteVhostDocument {
    pub site_id: String,
    pub domain: String,
    pub engine: VhostEngine,
    pub vhost_path: String,
    pub content: String,
    pub preset: VhostRewritePreset,
    pub ipv6_enabled: bool,
    pub syntax_valid: bool,
    pub syntax_message: String,
    pub variables_used: Vec<String>,
}

/// Validates a safe site identifier used for VHost filenames and template metadata.
pub fn validate_site_id(site_id: &str) -> MyEnvResult<()> {
    if site_id.is_empty()
        || site_id.len() > 64
        || site_id != site_id.trim()
        || site_id.starts_with('.')
        || site_id.ends_with('.')
        || site_id.contains("..")
        || !site_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || is_windows_reserved_device_name(site_id)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Invalid site identifier '{site_id}'"),
        ));
    }
    Ok(())
}

/// Validates a VHost domain against CRLF injection, wildcards, whitespace, path separators,
/// and Windows reserved device names.
pub fn validate_vhost_domain(domain: &str) -> MyEnvResult<()> {
    if domain.is_empty() || domain.len() > 253 {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Invalid VHost domain '{domain}'"),
        ));
    }
    if domain.contains('\r')
        || domain.contains('\n')
        || domain.contains('\0')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
        || domain.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(
                    c,
                    '/' | '\\' | ';' | '{' | '}' | '$' | '"' | '\'' | '*' | '#'
                )
        })
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Domain '{domain}' contains forbidden syntax or control characters"),
        ));
    }
    for (idx, label) in domain.split('.').enumerate() {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Invalid DNS label '{label}' in domain '{domain}'"),
            ));
        }
        if idx == 0 && is_windows_reserved_device_name(label) {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Domain '{domain}' uses forbidden Windows reserved name '{label}'"),
            ));
        }
    }
    Ok(())
}

fn validate_upstream_token(label: &str, value: &str) -> MyEnvResult<()> {
    if value.is_empty() || value.len() > 128 {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("{label} must be 1..=128 characters"),
        ));
    }
    if !value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b':' | b'_' | b'-'))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("{label} contains forbidden characters: '{value}'"),
        ));
    }
    Ok(())
}

fn validate_vhost_context_path(label: &str, path: &Path) -> MyEnvResult<()> {
    validate_config_path_safe(path)?;
    let raw = path.to_string_lossy();
    if raw
        .chars()
        .any(|c| matches!(c, ';' | '{' | '}' | '$' | '"' | '\'' | '\r' | '\n' | '\0'))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!(
                "VHost {label} '{}' contains forbidden directive or interpolation characters",
                path.display()
            ),
        ));
    }
    Ok(())
}

/// Validates a VHost reverse-proxy upstream URL (`http://` or `https://`), requiring a valid
/// host/port authority and blocking directive-injection characters (`;`, `{`, `}`, `$`, quotes,
/// whitespace, and control chars).
pub fn validate_proxy_target(target: &str) -> MyEnvResult<()> {
    if target.is_empty() {
        return Ok(());
    }
    if target.len() > 256
        || target.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(
                    c,
                    ';' | '{' | '}' | '$' | '"' | '\'' | '<' | '>' | '#' | '\\'
                )
        })
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Invalid proxy_target URL '{target}'"),
        ));
    }

    let rest = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("https://"))
        .ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("proxy_target '{target}' must start with http:// or https://"),
            )
        })?;

    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Invalid proxy_target host authority in '{target}'"),
        ));
    }

    let (host, port_opt) = if let Some(after_open) = authority.strip_prefix('[') {
        let close_idx = after_open.find(']').ok_or_else(|| {
            MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Malformed IPv6 host in proxy_target '{target}'"),
            )
        })?;
        let ipv6 = &after_open[..close_idx];
        if ipv6.is_empty() || !ipv6.bytes().all(|b| b.is_ascii_hexdigit() || b == b':') {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Invalid IPv6 address in proxy_target '{target}'"),
            ));
        }
        let remainder = &after_open[close_idx + 1..];
        if remainder.is_empty() {
            (ipv6, None)
        } else if let Some(p) = remainder.strip_prefix(':') {
            (ipv6, Some(p))
        } else {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Invalid port suffix in proxy_target '{target}'"),
            ));
        }
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        if h.contains(':') {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Unbracketed IPv6 host in proxy_target '{target}'"),
            ));
        }
        (h, Some(p))
    } else {
        (authority, None)
    };

    if !authority.starts_with('[')
        && (host.is_empty()
            || host.starts_with('.')
            || host.ends_with('.')
            || host.contains("..")
            || !host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            format!("Invalid host '{host}' in proxy_target '{target}'"),
        ));
    }

    if let Some(port_str) = port_opt {
        let port: u16 = port_str.parse().map_err(|_| {
            MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Invalid port '{port_str}' in proxy_target '{target}'"),
            )
        })?;
        if port == 0 {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                format!("Port 0 is forbidden in proxy_target '{target}'"),
            ));
        }
    }

    Ok(())
}

/// Returns the canonical rendered VHost output path `<DataDir>\vhosts\<engine>\<site_id>.{conf|caddy}`.
pub fn vhost_file_path(
    data_dir: &Path,
    engine: VhostEngine,
    site_id: &str,
) -> MyEnvResult<PathBuf> {
    validate_config_path_safe(data_dir)?;
    validate_site_id(site_id)?;
    Ok(data_dir
        .join("vhosts")
        .join(engine.as_str())
        .join(format!("{site_id}.{}", engine.vhost_extension())))
}

/// Loads a VHost template from `<DataDir>\templates\vhost\<engine>.tmpl` if an override exists
/// (validated free of symlinks/reparse points), falling back to the compiled-in default template.
pub fn load_vhost_template(data_dir: &Path, engine: VhostEngine) -> MyEnvResult<String> {
    let override_path = data_dir
        .join("templates")
        .join("vhost")
        .join(engine.template_filename());
    if override_path.exists() {
        validate_local_path_no_reparse(&override_path)?;
        let content = fs::read_to_string(&override_path).map_err(|e| {
            MyEnvError::from_io(
                format!("Failed reading VHost template {}", override_path.display()),
                e,
            )
        })?;
        if content.len() > MAX_CONFIG_RAW_BYTES {
            return Err(MyEnvError::new(
                ErrorCode::ErrVhostInvalid,
                "VHost template exceeds maximum allowed size",
            ));
        }
        return Ok(content);
    }
    Ok(engine.default_template().to_string())
}

/// Lists all canonical variable names from `VHOST_TEMPLATE_VARIABLES` referenced inside `template`.
pub fn detect_variables_used(template: &str) -> Vec<String> {
    VHOST_TEMPLATE_VARIABLES
        .iter()
        .filter(|var| template.contains(&format!("{{{{{var}}}}}")))
        .map(|var| (*var).to_string())
        .collect()
}

/// Builds engine-specific rewrite directives for the selected [`VhostRewritePreset`].
pub fn build_rewrite_rules(
    engine: VhostEngine,
    preset: VhostRewritePreset,
    proxy_target: &str,
) -> String {
    let effective_proxy = if proxy_target.trim().is_empty() {
        "http://127.0.0.1:5173"
    } else {
        proxy_target.trim()
    };

    match (engine, preset) {
        (VhostEngine::Nginx, VhostRewritePreset::Laravel) => {
            "location / {\n        try_files $uri $uri/ /index.php?$query_string;\n    }".to_string()
        }
        (VhostEngine::Nginx, VhostRewritePreset::Wordpress) => {
            "location / {\n        try_files $uri $uri/ /index.php?$args;\n    }".to_string()
        }
        (VhostEngine::Nginx, VhostRewritePreset::Spa) => {
            "location / {\n        try_files $uri $uri/ /index.html;\n    }".to_string()
        }
        (VhostEngine::Nginx, VhostRewritePreset::Proxy) => format!(
            "location / {{\n        proxy_pass {effective_proxy};\n        proxy_http_version 1.1;\n        proxy_set_header Host $host;\n        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n        proxy_set_header X-Forwarded-Proto $scheme;\n        proxy_set_header Upgrade $http_upgrade;\n        proxy_set_header Connection \"upgrade\";\n    }}"
        ),
        (VhostEngine::Nginx, VhostRewritePreset::Custom) => {
            "# Custom Nginx rewrite rules".to_string()
        }

        (VhostEngine::Apache, VhostRewritePreset::Laravel) => {
            "RewriteEngine On\n    RewriteCond %{REQUEST_FILENAME} !-f\n    RewriteCond %{REQUEST_FILENAME} !-d\n    RewriteRule ^ index.php [L]".to_string()
        }
        (VhostEngine::Apache, VhostRewritePreset::Wordpress) => {
            "RewriteEngine On\n    RewriteBase /\n    RewriteCond %{REQUEST_FILENAME} !-f\n    RewriteCond %{REQUEST_FILENAME} !-d\n    RewriteRule . /index.php [L]".to_string()
        }
        (VhostEngine::Apache, VhostRewritePreset::Spa) => {
            "RewriteEngine On\n    RewriteCond %{REQUEST_FILENAME} !-f\n    RewriteCond %{REQUEST_FILENAME} !-d\n    RewriteRule ^ /index.html [L]".to_string()
        }
        (VhostEngine::Apache, VhostRewritePreset::Proxy) => format!(
            "ProxyPreserveHost On\n    ProxyPass / {effective_proxy}/\n    ProxyPassReverse / {effective_proxy}/"
        ),
        (VhostEngine::Apache, VhostRewritePreset::Custom) => {
            "# Custom Apache rewrite rules".to_string()
        }

        (VhostEngine::Caddy, VhostRewritePreset::Laravel | VhostRewritePreset::Wordpress) => {
            "try_files {path} {path}/ /index.php?{query}".to_string()
        }
        (VhostEngine::Caddy, VhostRewritePreset::Spa) => {
            "try_files {path} /index.html".to_string()
        }
        (VhostEngine::Caddy, VhostRewritePreset::Proxy) => {
            format!("reverse_proxy {effective_proxy}")
        }
        (VhostEngine::Caddy, VhostRewritePreset::Custom) => {
            "# Custom Caddy rewrite rules".to_string()
        }
    }
}

/// Single-pass `{{key}}` scanner that substitutes known placeholders left-to-right without
/// ever re-scanning already-substituted values (eliminating second-order template injection).
pub(crate) fn substitute_placeholders_single_pass(
    input: &str,
    replacements: &BTreeMap<&str, String>,
) -> String {
    let mut out = String::with_capacity(input.len() + 256);
    let mut rest = input;
    while let Some(open_idx) = rest.find("{{") {
        out.push_str(&rest[..open_idx]);
        let after_open = &rest[open_idx + 2..];
        if let Some(close_idx) = after_open.find("}}") {
            let token = &after_open[..close_idx];
            if let Some(value) = replacements.get(token) {
                out.push_str(value);
            } else {
                out.push_str("{{");
                out.push_str(token);
                out.push_str("}}");
            }
            rest = &after_open[close_idx + 2..];
        } else {
            out.push_str("{{");
            rest = after_open;
        }
    }
    out.push_str(rest);
    out
}

/// Validates `ctx` and renders a VHost template substituting all 14 variables with space-safe
/// forward-slash double quoting (`to_forward_slash_quoted`) plus conditional blocks in a single pass.
pub fn render_vhost_template(
    engine: VhostEngine,
    template: &str,
    ctx: &VhostRenderContext,
) -> MyEnvResult<String> {
    validate_site_id(&ctx.site_id)?;
    validate_vhost_domain(&ctx.domain)?;
    validate_vhost_context_path("root_path", &ctx.root_path)?;
    validate_vhost_context_path("doc_root", &ctx.doc_root)?;
    validate_vhost_context_path("cert_path", &ctx.cert_path)?;
    validate_vhost_context_path("key_path", &ctx.key_path)?;
    validate_vhost_context_path("access_log", &ctx.access_log)?;
    validate_vhost_context_path("error_log", &ctx.error_log)?;
    validate_upstream_token("php_fastcgi_upstream", &ctx.php_fastcgi_upstream)?;
    validate_upstream_token("php_xdebug_upstream", &ctx.php_xdebug_upstream)?;

    if ctx.http_port == 0 || ctx.https_port == 0 {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            "VHost http_port and https_port must be greater than 0",
        ));
    }

    let proxy_target = ctx.proxy_target.as_deref().unwrap_or("").trim();
    validate_proxy_target(proxy_target)?;

    let mut flags = BTreeMap::new();
    flags.insert("ssl_enabled", ctx.ssl_enabled);
    flags.insert("ipv6_enabled", ctx.ipv6_enabled);
    flags.insert(
        "php_enabled",
        ctx.php_enabled && ctx.preset != VhostRewritePreset::Proxy,
    );
    flags.insert("proxy_mode", ctx.preset == VhostRewritePreset::Proxy);

    let expanded = evaluate_conditionals(template, &flags)?;

    let rewrite_rules = build_rewrite_rules(engine, ctx.preset, proxy_target);
    let mut replacements: BTreeMap<&str, String> = BTreeMap::new();
    replacements.insert("site_id", ctx.site_id.clone());
    replacements.insert("domain", ctx.domain.clone());
    replacements.insert("root_path", to_forward_slash_quoted(&ctx.root_path));
    replacements.insert("doc_root", to_forward_slash_quoted(&ctx.doc_root));
    replacements.insert("http_port", ctx.http_port.to_string());
    replacements.insert("https_port", ctx.https_port.to_string());
    replacements.insert("ssl_enabled", ctx.ssl_enabled.to_string());
    replacements.insert("cert_path", to_forward_slash_quoted(&ctx.cert_path));
    replacements.insert("key_path", to_forward_slash_quoted(&ctx.key_path));
    replacements.insert("php_fastcgi_upstream", ctx.php_fastcgi_upstream.clone());
    replacements.insert("php_xdebug_upstream", ctx.php_xdebug_upstream.clone());
    replacements.insert("proxy_target", proxy_target.to_string());
    replacements.insert("access_log", to_forward_slash_quoted(&ctx.access_log));
    replacements.insert("error_log", to_forward_slash_quoted(&ctx.error_log));
    replacements.insert("rewrite_rules", rewrite_rules);

    let rendered = substitute_placeholders_single_pass(&expanded, &replacements);

    // Collapse excessive consecutive blank lines generated by disabled conditional branches.
    let mut cleaned = String::with_capacity(rendered.len());
    let mut consecutive_blanks = 0usize;
    for line in rendered.lines() {
        if line.trim().is_empty() {
            consecutive_blanks += 1;
            if consecutive_blanks <= 1 {
                cleaned.push('\n');
            }
        } else {
            consecutive_blanks = 0;
            cleaned.push_str(line);
            cleaned.push('\n');
        }
    }

    Ok(cleaned)
}

/// Evaluates nested `{{#if flag}}...{{else}}...{{/if}}` template blocks deterministically.
fn evaluate_conditionals(input: &str, flags: &BTreeMap<&str, bool>) -> MyEnvResult<String> {
    let lines: Vec<&str> = input.lines().collect();
    let (out, next_idx) = eval_conditional_slice(&lines, 0, flags, false)?;
    if next_idx != lines.len() {
        return Err(MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            "Unexpected unmatched {{/if}} or {{else}} in VHost template",
        ));
    }
    Ok(out.join("\n") + "\n")
}

fn eval_conditional_slice<'a>(
    lines: &[&'a str],
    mut idx: usize,
    flags: &BTreeMap<&str, bool>,
    inside_block: bool,
) -> MyEnvResult<(Vec<&'a str>, usize)> {
    let mut out = Vec::new();
    while idx < lines.len() {
        let trimmed = lines[idx].trim();
        if let Some(rest) = trimmed.strip_prefix("{{#if ") {
            let cond_name = rest.strip_suffix("}}").ok_or_else(|| {
                MyEnvError::new(
                    ErrorCode::ErrVhostInvalid,
                    format!("Malformed conditional directive on line {}", idx + 1),
                )
            })?;
            let cond_val = flags.get(cond_name.trim()).copied().unwrap_or(false);
            let (then_lines, after_then) = eval_conditional_slice(lines, idx + 1, flags, true)?;
            if after_then >= lines.len() {
                return Err(MyEnvError::new(
                    ErrorCode::ErrVhostInvalid,
                    format!("Unclosed '{{{{#if {cond_name}}}}}' block in VHost template"),
                ));
            }
            let marker = lines[after_then].trim();
            if marker == "{{else}}" {
                let (else_lines, after_else) =
                    eval_conditional_slice(lines, after_then + 1, flags, true)?;
                if after_else >= lines.len() || lines[after_else].trim() != "{{/if}}" {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrVhostInvalid,
                        format!("Missing '{{{{/if}}}}' closing '{{{{else}}}}' for '{cond_name}'"),
                    ));
                }
                if cond_val {
                    out.extend(then_lines);
                } else {
                    out.extend(else_lines);
                }
                idx = after_else + 1;
            } else if marker == "{{/if}}" {
                if cond_val {
                    out.extend(then_lines);
                }
                idx = after_then + 1;
            } else {
                return Err(MyEnvError::new(
                    ErrorCode::ErrVhostInvalid,
                    format!("Unexpected conditional terminator '{marker}'"),
                ));
            }
        } else if trimmed == "{{else}}" || trimmed == "{{/if}}" {
            if !inside_block {
                return Err(MyEnvError::new(
                    ErrorCode::ErrVhostInvalid,
                    format!("Unexpected '{trimmed}' outside conditional block"),
                ));
            }
            return Ok((out, idx));
        } else {
            out.push(lines[idx]);
            idx += 1;
        }
    }
    Ok((out, idx))
}

/// Performs static VHost syntax validation checking balanced braces/quotes/tags, control chars,
/// and engine-specific directives from `config_patcher::validate_config_syntax`.
pub fn validate_vhost_syntax(engine: VhostEngine, content: &str) -> (bool, String) {
    if content.trim().is_empty() {
        return (false, "VHost configuration cannot be empty".to_string());
    }
    if content.len() > MAX_CONFIG_RAW_BYTES {
        return (
            false,
            format!("VHost configuration exceeds {MAX_CONFIG_RAW_BYTES} byte limit"),
        );
    }
    if content.contains('\0') {
        return (
            false,
            "VHost configuration contains forbidden NUL control character".to_string(),
        );
    }

    // Check balanced quotes per non-comment line and balanced braces for Nginx/Caddy.
    let mut brace_depth: i32 = 0;
    let mut open_tags: Vec<(String, usize)> = Vec::new();
    for (idx, raw_line) in content.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let mut in_double = false;
        let mut escaped = false;
        for ch in trimmed.chars() {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' && in_double {
                escaped = true;
                continue;
            }
            if ch == '"' {
                in_double = !in_double;
                continue;
            }
            if !in_double {
                if ch == '#' {
                    break;
                }
                if matches!(engine, VhostEngine::Nginx | VhostEngine::Caddy) {
                    if ch == '{' {
                        brace_depth += 1;
                    } else if ch == '}' {
                        brace_depth -= 1;
                        if brace_depth < 0 {
                            return (false, format!("Unmatched closing '}}' on line {line_no}"));
                        }
                    }
                }
            }
        }
        if in_double {
            return (false, format!("Unclosed double quote on line {line_no}"));
        }

        if engine == VhostEngine::Apache && trimmed.starts_with('<') && trimmed.ends_with('>') {
            let inner = &trimmed[1..trimmed.len() - 1].trim();
            if let Some(close_name) = inner.strip_prefix('/') {
                let tag = close_name.trim().to_ascii_lowercase();
                match open_tags.pop() {
                    Some((expected, _)) if expected == tag => {}
                    Some((expected, open_line)) => {
                        return (
                            false,
                            format!(
                                "Mismatched Apache closing tag '</{tag}>' on line {line_no} (expected '</{expected}>' opened at line {open_line})"
                            ),
                        );
                    }
                    None => {
                        return (
                            false,
                            format!("Unexpected Apache closing tag '</{tag}>' on line {line_no}"),
                        );
                    }
                }
            } else if !inner.ends_with('/') {
                if let Some(tag) = inner.split_whitespace().next() {
                    open_tags.push((tag.to_ascii_lowercase(), line_no));
                }
            }
        }
    }

    if brace_depth != 0 {
        return (
            false,
            format!("Unclosed '{{' block ({brace_depth} missing closing braces)"),
        );
    }
    if let Some((tag, open_line)) = open_tags.last() {
        return (
            false,
            format!("Unclosed Apache '<{tag}>' section opened on line {open_line}"),
        );
    }

    let diagnostics = validate_config_syntax(engine.config_format(), content);
    if let Some(first_err) = diagnostics
        .iter()
        .find(|d| d.severity == DiagnosticSeverity::Error)
    {
        return (
            false,
            format!("Line {}: {}", first_err.line, first_err.message),
        );
    }

    (true, format!("Valid {} VHost syntax", engine.as_str()))
}

/// Atomically writes validated VHost content to `<DataDir>\vhosts\<engine>\<site_id>.{conf|caddy}`.
pub fn write_vhost_atomic(
    data_dir: &Path,
    engine: VhostEngine,
    site_id: &str,
    content: &str,
) -> MyEnvResult<PathBuf> {
    let (valid, msg) = validate_vhost_syntax(engine, content);
    if !valid {
        return Err(MyEnvError::new(ErrorCode::ErrVhostInvalid, msg));
    }

    let target_path = vhost_file_path(data_dir, engine, site_id)?;
    validate_local_path_no_reparse(&target_path)?;

    let parent = target_path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrVhostInvalid,
            "VHost path has no parent directory",
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed creating VHost directory {}", parent.display()),
            e,
        )
    })?;

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("site.conf");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp VHost file {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, &target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!(
                "Failed atomically replacing VHost {}",
                target_path.display()
            ),
            err,
        ));
    }

    Ok(target_path)
}

/// Loads template, renders all 14 variables, validates syntax, and returns a [`SiteVhostDocument`].
pub fn render_vhost_for_site(
    data_dir: &Path,
    engine: VhostEngine,
    ctx: &VhostRenderContext,
) -> MyEnvResult<SiteVhostDocument> {
    let template = load_vhost_template(data_dir, engine)?;
    let variables_used = detect_variables_used(&template);
    let content = render_vhost_template(engine, &template, ctx)?;
    let (syntax_valid, syntax_message) = validate_vhost_syntax(engine, &content);
    let vhost_path = vhost_file_path(data_dir, engine, &ctx.site_id)?;

    Ok(SiteVhostDocument {
        site_id: ctx.site_id.clone(),
        domain: ctx.domain.clone(),
        engine,
        vhost_path: vhost_path.to_string_lossy().into_owned(),
        content,
        preset: ctx.preset,
        ipv6_enabled: ctx.ipv6_enabled,
        syntax_valid,
        syntax_message,
        variables_used,
    })
}

/// Removes rendered VHost files for `site_id` across Nginx, Apache, and Caddy if present.
pub fn remove_vhost_files(data_dir: &Path, site_id: &str) -> MyEnvResult<usize> {
    validate_site_id(site_id)?;
    let mut removed = 0usize;
    for engine in VhostEngine::ALL {
        let path = vhost_file_path(data_dir, engine, site_id)?;
        if path.exists() {
            validate_local_path_no_reparse(&path)?;
            fs::remove_file(&path)?;
            removed += 1;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    struct TempDirGuard(PathBuf);
    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_context(base: &Path) -> VhostRenderContext {
        VhostRenderContext {
            site_id: "site-shop-01".to_string(),
            domain: "shop.test".to_string(),
            root_path: base.join("Budi Santoso").join("My Shop"),
            doc_root: base.join("Budi Santoso").join("My Shop").join("public"),
            http_port: 80,
            https_port: 443,
            ssl_enabled: true,
            cert_path: base
                .join("MyEnv Data")
                .join("certs")
                .join("sites")
                .join("shop.test.crt"),
            key_path: base
                .join("MyEnv Data")
                .join("certs")
                .join("sites")
                .join("shop.test.key"),
            php_fastcgi_upstream: "127.0.0.1:9500".to_string(),
            php_xdebug_upstream: "127.0.0.1:9600".to_string(),
            proxy_target: Some("http://127.0.0.1:5173".to_string()),
            access_log: base.join("MyEnv Data").join("logs").join("shop-access.log"),
            error_log: base.join("MyEnv Data").join("logs").join("shop-error.log"),
            preset: VhostRewritePreset::Laravel,
            ipv6_enabled: true,
            php_enabled: true,
        }
    }

    #[test]
    fn all_three_default_templates_reference_all_14_canonical_variables() {
        for engine in VhostEngine::ALL {
            let vars = detect_variables_used(engine.default_template());
            for expected in VHOST_TEMPLATE_VARIABLES {
                assert!(
                    vars.iter().any(|v| v == expected),
                    "Template for {} missing canonical variable '{{{{{expected}}}}}'",
                    engine.as_str()
                );
            }
        }
    }

    #[test]
    fn renders_and_validates_space_quoted_paths_across_nginx_apache_and_caddy() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-vhost-test-{}", new_uuid_v4())));
        let data_dir = dir.0.join("MyEnv Data");
        fs::create_dir_all(&data_dir).unwrap();
        let ctx = sample_context(&dir.0);

        for engine in VhostEngine::ALL {
            let doc = render_vhost_for_site(&data_dir, engine, &ctx).unwrap();
            assert!(
                doc.syntax_valid,
                "Expected valid syntax for {}, got: {}\n{}",
                engine.as_str(),
                doc.syntax_message,
                doc.content
            );
            assert_eq!(doc.variables_used.len(), 14);
            assert!(
                !doc.content.contains("{{"),
                "Unreplaced placeholder in {}",
                engine.as_str()
            );
            assert!(doc.content.contains("Budi Santoso/My Shop/public\""));
            assert!(doc.content.contains("127.0.0.1:9500"));
            assert!(doc.content.contains("127.0.0.1:9600"));
            assert!(doc.content.contains("::1"));

            // Persist atomically and verify file exists
            let written =
                write_vhost_atomic(&data_dir, engine, &ctx.site_id, &doc.content).unwrap();
            assert!(written.is_file());
        }

        // Proxy preset renders reverse proxy rules across all 3 engines
        let mut proxy_ctx = ctx.clone();
        proxy_ctx.preset = VhostRewritePreset::Proxy;
        proxy_ctx.ssl_enabled = false;
        for engine in VhostEngine::ALL {
            let doc = render_vhost_for_site(&data_dir, engine, &proxy_ctx).unwrap();
            assert!(
                doc.syntax_valid,
                "Proxy preset invalid for {}: {}",
                engine.as_str(),
                doc.syntax_message
            );
            assert!(doc.content.contains("http://127.0.0.1:5173"));
        }

        // Cleanup removes all 3 VHost files
        let removed = remove_vhost_files(&data_dir, &ctx.site_id).unwrap();
        assert_eq!(removed, 3);
    }

    #[test]
    fn rejects_crlf_injection_and_unbalanced_syntax() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-vhost-sec-{}", new_uuid_v4())));
        let mut bad_ctx = sample_context(&dir.0);
        bad_ctx.domain = "shop.test\nserver { listen 80; }".to_string();
        let err = render_vhost_template(VhostEngine::Nginx, DEFAULT_NGINX_VHOST_TEMPLATE, &bad_ctx)
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrVhostInvalid);

        let (valid_brace, _) = validate_vhost_syntax(VhostEngine::Nginx, "server { listen 80;");
        assert!(!valid_brace);

        let (valid_quote, _) =
            validate_vhost_syntax(VhostEngine::Nginx, "server { root \"C:/unclosed; }");
        assert!(!valid_quote);

        let (valid_apache, _) = validate_vhost_syntax(
            VhostEngine::Apache,
            "<VirtualHost *:80>\nServerName a.test\n",
        );
        assert!(!valid_apache);
    }

    #[test]
    fn loads_custom_override_template_from_data_dir() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-vhost-ovr-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        let ovr_dir = data_dir.join("templates").join("vhost");
        fs::create_dir_all(&ovr_dir).unwrap();
        fs::write(
            ovr_dir.join("nginx.conf.tmpl"),
            "# Custom Override {{site_id}}\nserver {\n    listen 127.0.0.1:{{http_port}};\n    server_name {{domain}};\n    root {{doc_root}};\n}\n",
        )
        .unwrap();

        let ctx = sample_context(&dir.0);
        let doc = render_vhost_for_site(&data_dir, VhostEngine::Nginx, &ctx).unwrap();
        assert!(doc.syntax_valid);
        assert!(doc.content.starts_with("# Custom Override site-shop-01"));
    }

    #[test]
    fn p1_4_single_pass_renderer_prevents_placeholder_reexpansion_and_blocks_bad_chars() {
        // 1. Direct single-pass scanner test: `{{cert_path}}` inside `doc_root` MUST NOT re-expand!
        let mut values = BTreeMap::new();
        values.insert("doc_root", "\"C:/Sites/{{cert_path}}/public\"".to_string());
        values.insert("cert_path", "\"C:/Secrets/private.crt\"".to_string());
        let rendered = substitute_placeholders_single_pass(
            "root {{doc_root}};\nssl_certificate {{cert_path}};\n",
            &values,
        );
        assert_eq!(
            rendered,
            "root \"C:/Sites/{{cert_path}}/public\";\nssl_certificate \"C:/Secrets/private.crt\";\n"
        );

        // 2. render_vhost_template upfront rejects `{`, `}`, `;`, `$`, `"`, `'` in paths & proxy_target
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-vhost-p14-{}", new_uuid_v4())));
        for bad_segment in ["{{cert_path}}", "a;evil", "a$var", "a\"b", "a'b"] {
            let mut ctx = sample_context(&dir.0);
            ctx.doc_root = dir.0.join(bad_segment);
            let err = render_vhost_template(VhostEngine::Nginx, DEFAULT_NGINX_VHOST_TEMPLATE, &ctx)
                .unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrVhostInvalid,
                "Expected ErrVhostInvalid for doc_root segment '{bad_segment}'"
            );
        }

        for bad_proxy in [
            "ftp://127.0.0.1:21",
            "http://",
            "http://127.0.0.1:0",
            "http://127.0.0.1:99999",
            "http://127.0.0.1:5173; return 200;",
            "http://127.0.0.1:5173/$host",
            "http://user@127.0.0.1:5173",
        ] {
            let err = validate_proxy_target(bad_proxy).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrVhostInvalid,
                "Expected ErrVhostInvalid for proxy_target '{bad_proxy}'"
            );
        }

        assert!(validate_proxy_target("http://127.0.0.1:5173").is_ok());
        assert!(validate_proxy_target("https://localhost:3000/api").is_ok());
        assert!(validate_proxy_target("http://[::1]:5173").is_ok());
    }
}
