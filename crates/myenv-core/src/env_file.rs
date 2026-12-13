use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::new_uuid_v4;
use crate::paths::validate_local_path_no_reparse;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// Canonical secret masking sentinel returned by `sites_read_env_masked` (`phase3_ipc_contract.md`).
pub const ENV_SECRET_MASK_SENTINEL: &str = "••••••••";

/// Frozen Phase 3 IPC DTO matching `MaskedEnvEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskedEnvEntry {
    pub key: String,
    pub display_value: String,
    pub is_secret: bool,
    pub is_masked: bool,
    pub line_number: usize,
    pub comment: Option<String>,
}

/// Frozen Phase 3 IPC DTO matching `SiteEnvDocument`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteEnvDocument {
    pub site_id: String,
    pub env_path: String,
    pub exists: bool,
    pub app_debug_enabled: bool,
    pub entries: Vec<MaskedEnvEntry>,
}

/// Frozen Phase 3 IPC DTO matching `SaveEnvEntryInput`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveEnvEntryInput {
    pub key: String,
    pub value: String,
    pub keep_existing_if_masked: bool,
    #[serde(default)]
    pub deleted: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvQuoteStyle {
    None,
    Double,
    Single,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EnvLine {
    Raw(String),
    Entry {
        raw_line: String,
        prefix: String,
        key: String,
        value: String,
        quote_style: EnvQuoteStyle,
        inline_comment: Option<String>,
        line_number: usize,
    },
}

#[derive(Debug, Clone)]
struct ParsedEnvFile {
    has_bom: bool,
    eol: &'static str,
    lines: Vec<EnvLine>,
}

/// Classifies whether an `.env` key likely holds a sensitive credential or secret.
pub fn is_secret_env_key(key: &str) -> bool {
    let upper = key.trim().to_ascii_uppercase();
    if upper.is_empty() {
        return false;
    }

    const SUBSTRING_PATTERNS: &[&str] = &[
        "PASSWORD",
        "PASSWD",
        "SECRET",
        "TOKEN",
        "API_KEY",
        "APIKEY",
        "DSN",
        "CREDENTIAL",
        "PRIVATE",
        "AUTH",
        "WEBHOOK",
        "APP_KEY",
        "ENCRYPTION_KEY",
        "SIGNING_KEY",
        "ACCESS_KEY",
        "JWT",
        "BEARER",
        "PASSPHRASE",
        "CLIENT_KEY",
        "SSH_KEY",
        "CERT_KEY",
    ];

    if SUBSTRING_PATTERNS.iter().any(|p| upper.contains(p)) {
        return true;
    }

    upper == "KEY"
        || upper.ends_with("_KEY")
        || upper.contains("_KEY_")
        || upper.ends_with("_PASS")
        || upper.ends_with("_PWD")
        || upper.ends_with("_SALT")
}

/// Validates an `.env` variable identifier (`^[A-Za-z_][A-Za-z0-9_]*$`).
pub fn validate_env_key(key: &str) -> MyEnvResult<()> {
    let bytes = key.as_bytes();
    if bytes.is_empty()
        || bytes.len() > 128
        || !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
        || !bytes[1..]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid .env variable name '{key}'"),
        ));
    }
    Ok(())
}

fn validate_env_value(value: &str) -> MyEnvResult<()> {
    if value.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Environment variable value cannot contain NUL control characters",
        ));
    }
    Ok(())
}

fn detect_eol(content: &str) -> &'static str {
    if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

fn parse_env_content(content: &str) -> ParsedEnvFile {
    let (has_bom, body) = match content.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, content),
    };
    let eol = detect_eol(body);
    let raw_lines: Vec<&str> = body.lines().collect();
    let mut lines = Vec::new();
    let mut idx = 0usize;

    while idx < raw_lines.len() {
        let line = raw_lines[idx];
        let line_number = idx + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            lines.push(EnvLine::Raw(line.to_string()));
            idx += 1;
            continue;
        }

        if let Some((parsed_entry, consumed)) =
            parse_env_assignment_span(&raw_lines, idx, line_number, eol)
        {
            lines.push(parsed_entry);
            idx += consumed;
        } else {
            lines.push(EnvLine::Raw(line.to_string()));
            idx += 1;
        }
    }

    ParsedEnvFile {
        has_bom,
        eol,
        lines,
    }
}

fn parse_env_assignment_span(
    raw_lines: &[&str],
    start_idx: usize,
    line_number: usize,
    eol: &str,
) -> Option<(EnvLine, usize)> {
    let line = raw_lines[start_idx];
    let leading_ws_len = line.len() - line.trim_start().len();
    let after_ws = &line[leading_ws_len..];
    let (export_prefix, rest) = if let Some(stripped) = after_ws.strip_prefix("export ") {
        let ws = stripped.len() - stripped.trim_start().len();
        (
            &line[..leading_ws_len + "export ".len() + ws],
            stripped.trim_start(),
        )
    } else {
        (&line[..leading_ws_len], after_ws)
    };

    let eq_idx = rest.find('=')?;
    let key = rest[..eq_idx].trim();
    if validate_env_key(key).is_err() {
        return None;
    }

    let raw_rhs = rest[eq_idx + 1..].trim_start();
    if let Some(after_open) = raw_rhs.strip_prefix('"') {
        let mut value = String::new();
        let mut escaped = false;
        let mut cur_idx = start_idx;
        let mut segment = after_open;
        let mut inline_comment: Option<String> = None;

        'outer: loop {
            for (i, ch) in segment.char_indices() {
                if escaped {
                    match ch {
                        'n' => value.push('\n'),
                        'r' => value.push('\r'),
                        't' => value.push('\t'),
                        '"' => value.push('"'),
                        '\\' => value.push('\\'),
                        other => {
                            value.push('\\');
                            value.push(other);
                        }
                    }
                    escaped = false;
                    continue;
                }
                if ch == '\\' {
                    escaped = true;
                    continue;
                }
                if ch == '"' {
                    let tail = segment[i + 1..].trim();
                    inline_comment = tail.strip_prefix('#').map(|c| c.trim().to_string());
                    break 'outer;
                }
                value.push(ch);
            }

            if escaped {
                value.push('\\');
                escaped = false;
            }
            if cur_idx + 1 < raw_lines.len() {
                value.push('\n');
                cur_idx += 1;
                segment = raw_lines[cur_idx];
            } else {
                break;
            }
        }

        let consumed = cur_idx - start_idx + 1;
        let raw_span = raw_lines[start_idx..=cur_idx].join(eol);
        return Some((
            EnvLine::Entry {
                raw_line: raw_span,
                prefix: export_prefix.to_string(),
                key: key.to_string(),
                value,
                quote_style: EnvQuoteStyle::Double,
                inline_comment,
                line_number,
            },
            consumed,
        ));
    }

    let (value, quote_style, inline_comment) = parse_single_line_rhs_value(raw_rhs);
    Some((
        EnvLine::Entry {
            raw_line: line.to_string(),
            prefix: export_prefix.to_string(),
            key: key.to_string(),
            value,
            quote_style,
            inline_comment,
            line_number,
        },
        1,
    ))
}

fn parse_single_line_rhs_value(raw_rhs: &str) -> (String, EnvQuoteStyle, Option<String>) {
    if let Some(after_quote) = raw_rhs.strip_prefix('\'') {
        if let Some(end_idx) = after_quote.find('\'') {
            let value = after_quote[..end_idx].to_string();
            let tail = after_quote[end_idx + 1..].trim();
            let comment = tail.strip_prefix('#').map(|c| c.trim().to_string());
            return (value, EnvQuoteStyle::Single, comment);
        }
    }

    // Unquoted value: split inline comment preceded by whitespace + '#'
    let mut comment_pos = None;
    let bytes = raw_rhs.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            comment_pos = Some(i);
            break;
        }
    }

    if let Some(pos) = comment_pos {
        let val = raw_rhs[..pos].trim_end().to_string();
        let comment = raw_rhs[pos + 1..].trim().to_string();
        (val, EnvQuoteStyle::None, Some(comment))
    } else {
        (raw_rhs.trim_end().to_string(), EnvQuoteStyle::None, None)
    }
}

fn escape_double_quoted_env_value(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn format_env_value(value: &str, preferred_quote: EnvQuoteStyle) -> String {
    let requires_double_escape =
        value.contains('\n') || value.contains('\r') || value.contains('\t');
    if requires_double_escape {
        return format!("\"{}\"", escape_double_quoted_env_value(value));
    }

    let needs_quotes = value.contains(' ')
        || value.contains('#')
        || value.contains('"')
        || value.contains('\'')
        || value.contains('=');

    match preferred_quote {
        EnvQuoteStyle::Single if !value.contains('\'') => format!("'{value}'"),
        EnvQuoteStyle::Double => format!("\"{}\"", escape_double_quoted_env_value(value)),
        _ if needs_quotes => format!("\"{}\"", escape_double_quoted_env_value(value)),
        _ => value.to_string(),
    }
}

/// Evaluates whether an `.env` document has `APP_DEBUG` enabled (`true` / `1` / `yes` / `on`).
pub fn is_app_debug_enabled_in_content(content: &str) -> bool {
    let parsed = parse_env_content(content);
    let mut debug_val: Option<String> = None;
    for line in &parsed.lines {
        if let EnvLine::Entry { key, value, .. } = line {
            if key.eq_ignore_ascii_case("APP_DEBUG") {
                debug_val = Some(value.clone());
            }
        }
    }
    debug_val
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

/// Reads an `.env` file and masks secret values with `••••••••` unless explicitly listed in
/// `reveal_keys`.
pub fn read_env_masked(
    site_id: &str,
    env_path: &Path,
    reveal_keys: Option<&[String]>,
) -> MyEnvResult<SiteEnvDocument> {
    validate_local_path_no_reparse(env_path)?;

    if !env_path.is_file() {
        return Ok(SiteEnvDocument {
            site_id: site_id.to_string(),
            env_path: env_path.to_string_lossy().into_owned(),
            exists: false,
            app_debug_enabled: false,
            entries: Vec::new(),
        });
    }

    let raw = fs::read_to_string(env_path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed reading .env file {}", env_path.display()),
            e,
        )
    })?;
    let parsed = parse_env_content(&raw);
    let reveal_set: HashSet<&str> = reveal_keys
        .map(|slice| slice.iter().map(String::as_str).collect())
        .unwrap_or_default();

    let mut entries = Vec::new();
    let mut app_debug_val: Option<String> = None;

    for line in &parsed.lines {
        if let EnvLine::Entry {
            key,
            value,
            inline_comment,
            line_number,
            ..
        } = line
        {
            if key.eq_ignore_ascii_case("APP_DEBUG") {
                app_debug_val = Some(value.clone());
            }
            let is_secret = is_secret_env_key(key);
            let revealed = reveal_set.contains(key.as_str());
            let should_mask = is_secret && !revealed && !value.is_empty();

            entries.push(MaskedEnvEntry {
                key: key.clone(),
                display_value: if should_mask {
                    ENV_SECRET_MASK_SENTINEL.to_string()
                } else {
                    value.clone()
                },
                is_secret,
                is_masked: should_mask,
                line_number: *line_number,
                comment: inline_comment.clone(),
            });
        }
    }

    let app_debug_enabled = app_debug_val
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes" | "on"
            )
        })
        .unwrap_or(false);

    Ok(SiteEnvDocument {
        site_id: site_id.to_string(),
        env_path: env_path.to_string_lossy().into_owned(),
        exists: true,
        app_debug_enabled,
        entries,
    })
}

/// Losslessly updates `.env` entries while preserving comments, blank lines, key ordering,
/// and original plaintext secrets whenever `keep_existing_if_masked == true` and value equals
/// `••••••••`.
pub fn save_env_entries(
    site_id: &str,
    env_path: &Path,
    inputs: &[SaveEnvEntryInput],
) -> MyEnvResult<SiteEnvDocument> {
    validate_local_path_no_reparse(env_path)?;

    let mut input_map: BTreeMap<String, &SaveEnvEntryInput> = BTreeMap::new();
    let mut ordered_input_keys: Vec<String> = Vec::with_capacity(inputs.len());
    for entry in inputs {
        validate_env_key(&entry.key)?;
        if entry.deleted != Some(true) {
            validate_env_value(&entry.value)?;
        }
        if !input_map.contains_key(&entry.key) {
            ordered_input_keys.push(entry.key.clone());
        }
        input_map.insert(entry.key.clone(), entry);
    }

    let existing_raw = if env_path.is_file() {
        fs::read_to_string(env_path).map_err(|e| {
            MyEnvError::from_io(
                format!("Failed reading .env file {}", env_path.display()),
                e,
            )
        })?
    } else {
        String::new()
    };

    let parsed = parse_env_content(&existing_raw);
    let mut handled_keys: HashSet<String> = HashSet::new();
    let mut out_lines: Vec<String> = Vec::with_capacity(parsed.lines.len() + inputs.len());

    for line in parsed.lines {
        match line {
            EnvLine::Raw(raw) => out_lines.push(raw),
            EnvLine::Entry {
                raw_line,
                prefix,
                key,
                quote_style,
                inline_comment,
                ..
            } => {
                if let Some(update) = input_map.get(&key) {
                    handled_keys.insert(key.clone());
                    if update.deleted == Some(true) {
                        continue;
                    }
                    // CRITICAL INVARIANT: unconditionally refuse to overwrite an existing key with
                    // the mask sentinel `••••••••`, even when `keep_existing_if_masked == false`.
                    if update.value == ENV_SECRET_MASK_SENTINEL {
                        out_lines.push(raw_line);
                        continue;
                    }
                    let formatted_val = format_env_value(&update.value, quote_style);
                    let rendered = match inline_comment {
                        Some(comment) => format!("{prefix}{key}={formatted_val} # {comment}"),
                        None => format!("{prefix}{key}={formatted_val}"),
                    };
                    out_lines.push(rendered);
                } else {
                    out_lines.push(raw_line);
                }
            }
        }
    }

    // Append newly added entries in input order
    for key in ordered_input_keys {
        if handled_keys.contains(&key) {
            continue;
        }
        let update = input_map[&key];
        if update.deleted == Some(true) {
            continue;
        }
        if update.value == ENV_SECRET_MASK_SENTINEL {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Cannot create new .env key '{key}' with masked sentinel value '{ENV_SECRET_MASK_SENTINEL}'"
                ),
            ));
        }
        let formatted_val = format_env_value(&update.value, EnvQuoteStyle::None);
        out_lines.push(format!("{key}={formatted_val}"));
    }

    let mut rendered = String::new();
    if parsed.has_bom {
        rendered.push('\u{feff}');
    }
    if !out_lines.is_empty() {
        rendered.push_str(&out_lines.join(parsed.eol));
        rendered.push_str(parsed.eol);
    }

    let parent = env_path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(".env path has no parent directory: {}", env_path.display()),
        )
    })?;
    fs::create_dir_all(parent)?;

    let file_name = env_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(".env");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = File::create(&tmp_path)?;
        f.write_all(rendered.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp .env file {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, env_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed atomically replacing .env {}", env_path.display()),
            err,
        ));
    }

    read_env_masked(site_id, env_path, None)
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
    fn detects_secret_env_keys_accurately_without_false_positives() {
        for secret in [
            "DB_PASSWORD",
            "APP_KEY",
            "JWT_SECRET",
            "GITHUB_TOKEN",
            "OPENAI_API_KEY",
            "SENTRY_DSN",
            "AWS_SECRET_ACCESS_KEY",
            "DISCORD_WEBHOOK_URL",
            "STRIPE_PRIVATE_KEY",
            "OAUTH_CREDENTIAL",
            "BASIC_AUTH_PASS",
        ] {
            assert!(
                is_secret_env_key(secret),
                "Expected '{secret}' to be secret"
            );
        }

        for public_key in [
            "APP_NAME",
            "APP_ENV",
            "APP_DEBUG",
            "APP_URL",
            "DB_CONNECTION",
            "DB_HOST",
            "DB_PORT",
            "DB_DATABASE",
            "DB_USERNAME",
            "LOG_LEVEL",
        ] {
            assert!(
                !is_secret_env_key(public_key),
                "Did not expect '{public_key}' to be secret"
            );
        }
    }

    #[test]
    fn masks_secrets_detects_app_debug_and_never_overwrites_masked_sentinel_on_save() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-env-test-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();
        let env_path = dir.0.join(".env");

        let initial = "\
# Application settings
APP_NAME=\"My Shop\"
APP_DEBUG=true

# Database credentials
DB_DATABASE=shop_local
DB_PASSWORD=super_secret_pw_999 # keep safe
STRIPE_SECRET=sk_live_abc123
";
        fs::write(&env_path, initial).unwrap();

        // 1. Read masked by default
        let masked_doc = read_env_masked("site-1", &env_path, None).unwrap();
        assert!(masked_doc.exists);
        assert!(masked_doc.app_debug_enabled);
        let db_pw = masked_doc
            .entries
            .iter()
            .find(|e| e.key == "DB_PASSWORD")
            .unwrap();
        assert!(db_pw.is_secret);
        assert!(db_pw.is_masked);
        assert_eq!(db_pw.display_value, ENV_SECRET_MASK_SENTINEL);
        assert_eq!(db_pw.comment.as_deref(), Some("keep safe"));

        // 2. Selective reveal returns plaintext for requested key only
        let revealed_doc =
            read_env_masked("site-1", &env_path, Some(&["DB_PASSWORD".to_string()])).unwrap();
        let db_pw_rev = revealed_doc
            .entries
            .iter()
            .find(|e| e.key == "DB_PASSWORD")
            .unwrap();
        assert!(!db_pw_rev.is_masked);
        assert_eq!(db_pw_rev.display_value, "super_secret_pw_999");
        let stripe_still_masked = revealed_doc
            .entries
            .iter()
            .find(|e| e.key == "STRIPE_SECRET")
            .unwrap();
        assert!(stripe_still_masked.is_masked);
        assert_eq!(stripe_still_masked.display_value, ENV_SECRET_MASK_SENTINEL);

        // 3. Save with masked sentinel + keepExistingIfMasked=true MUST preserve original plaintext!
        let saved = save_env_entries(
            "site-1",
            &env_path,
            &[
                SaveEnvEntryInput {
                    key: "APP_DEBUG".to_string(),
                    value: "false".to_string(),
                    keep_existing_if_masked: false,
                    deleted: None,
                },
                SaveEnvEntryInput {
                    key: "DB_PASSWORD".to_string(),
                    value: ENV_SECRET_MASK_SENTINEL.to_string(),
                    keep_existing_if_masked: true,
                    deleted: None,
                },
                SaveEnvEntryInput {
                    key: "STRIPE_SECRET".to_string(),
                    value: ENV_SECRET_MASK_SENTINEL.to_string(),
                    keep_existing_if_masked: true,
                    deleted: None,
                },
                SaveEnvEntryInput {
                    key: "CACHE_DRIVER".to_string(),
                    value: "redis".to_string(),
                    keep_existing_if_masked: false,
                    deleted: None,
                },
            ],
        )
        .unwrap();

        assert!(!saved.app_debug_enabled);

        let disk_after = fs::read_to_string(&env_path).unwrap();
        // Comments & blank lines preserved losslessly
        assert!(disk_after.contains("# Application settings\n"));
        assert!(disk_after.contains("\n# Database credentials\n"));
        assert!(disk_after.contains("APP_DEBUG=false\n"));
        // Original plaintext secrets preserved 100% intact (NEVER overwritten with ••••••••)
        assert!(disk_after.contains("DB_PASSWORD=super_secret_pw_999 # keep safe\n"));
        assert!(disk_after.contains("STRIPE_SECRET=sk_live_abc123\n"));
        assert!(!disk_after.contains(ENV_SECRET_MASK_SENTINEL));
        assert!(disk_after.contains("CACHE_DRIVER=redis\n"));
    }

    #[test]
    fn p2_1_sentinel_never_overwrites_even_with_keep_existing_false_and_handles_multiline_pem() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-env-p21-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();
        let env_path = dir.0.join(".env");

        let initial = "\
APP_NAME=\"My Shop\"
JWT_PRIVATE_KEY=\"-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSj
-----END PRIVATE KEY-----\" # signing pem
DB_PASSWORD=original_plaintext_secret
APP_DEBUG=true
";
        fs::write(&env_path, initial).unwrap();

        // 1. Read masked parses multiline PEM as a single secret entry without orphaned lines
        let doc = read_env_masked("site-1", &env_path, None).unwrap();
        assert_eq!(doc.entries.len(), 4);
        let pem_entry = doc
            .entries
            .iter()
            .find(|e| e.key == "JWT_PRIVATE_KEY")
            .unwrap();
        assert!(pem_entry.is_secret);
        assert!(pem_entry.is_masked);
        assert_eq!(pem_entry.display_value, ENV_SECRET_MASK_SENTINEL);
        assert_eq!(pem_entry.comment.as_deref(), Some("signing pem"));

        // Revealed PEM contains exact newlines
        let revealed =
            read_env_masked("site-1", &env_path, Some(&["JWT_PRIVATE_KEY".to_string()])).unwrap();
        let pem_rev = revealed
            .entries
            .iter()
            .find(|e| e.key == "JWT_PRIVATE_KEY")
            .unwrap();
        assert_eq!(
            pem_rev.display_value,
            "-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSj\n-----END PRIVATE KEY-----"
        );

        // 2. Saving with sentinel + keep_existing_if_masked == FALSE MUST STILL preserve original
        //    plaintext secrets AND preserve multiline PEM block verbatim!
        save_env_entries(
            "site-1",
            &env_path,
            &[
                SaveEnvEntryInput {
                    key: "DB_PASSWORD".to_string(),
                    value: ENV_SECRET_MASK_SENTINEL.to_string(),
                    keep_existing_if_masked: false,
                    deleted: None,
                },
                SaveEnvEntryInput {
                    key: "JWT_PRIVATE_KEY".to_string(),
                    value: ENV_SECRET_MASK_SENTINEL.to_string(),
                    keep_existing_if_masked: false,
                    deleted: None,
                },
                SaveEnvEntryInput {
                    key: "APP_DEBUG".to_string(),
                    value: "false".to_string(),
                    keep_existing_if_masked: false,
                    deleted: None,
                },
            ],
        )
        .unwrap();

        let disk_after_mask = fs::read_to_string(&env_path).unwrap();
        assert!(disk_after_mask.contains("DB_PASSWORD=original_plaintext_secret\n"));
        assert!(disk_after_mask.contains("-----BEGIN PRIVATE KEY-----\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSj\n-----END PRIVATE KEY-----\" # signing pem\n"));
        assert!(!disk_after_mask.contains(ENV_SECRET_MASK_SENTINEL));

        // 3. Attempting to create a NEW key with literal sentinel (even with keep_existing_if_masked=false) fails
        let new_sentinel_err = save_env_entries(
            "site-1",
            &env_path,
            &[SaveEnvEntryInput {
                key: "BRAND_NEW_SECRET".to_string(),
                value: ENV_SECRET_MASK_SENTINEL.to_string(),
                keep_existing_if_masked: false,
                deleted: None,
            }],
        )
        .unwrap_err();
        assert_eq!(new_sentinel_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // 4. Updating multiline PEM escapes \n cleanly and round-trips; deleting leaves 0 orphaned lines
        let updated_pem =
            "-----BEGIN FIXTURE BLOCK-----\nROTATED_KEY_BODY\n-----END FIXTURE BLOCK-----";
        save_env_entries(
            "site-1",
            &env_path,
            &[SaveEnvEntryInput {
                key: "JWT_PRIVATE_KEY".to_string(),
                value: updated_pem.to_string(),
                keep_existing_if_masked: false,
                deleted: None,
            }],
        )
        .unwrap();
        let disk_updated = fs::read_to_string(&env_path).unwrap();
        assert!(!disk_updated.contains("MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSj"));
        assert!(disk_updated.contains("\\nROTATED_KEY_BODY\\n"));
        let revealed2 =
            read_env_masked("site-1", &env_path, Some(&["JWT_PRIVATE_KEY".to_string()])).unwrap();
        assert_eq!(
            revealed2
                .entries
                .iter()
                .find(|e| e.key == "JWT_PRIVATE_KEY")
                .unwrap()
                .display_value,
            updated_pem
        );

        // Restore raw multiline block and verify deletion removes ALL spanned lines
        fs::write(&env_path, initial).unwrap();
        save_env_entries(
            "site-1",
            &env_path,
            &[SaveEnvEntryInput {
                key: "JWT_PRIVATE_KEY".to_string(),
                value: String::new(),
                keep_existing_if_masked: false,
                deleted: Some(true),
            }],
        )
        .unwrap();
        let disk_deleted = fs::read_to_string(&env_path).unwrap();
        assert!(!disk_deleted.contains("JWT_PRIVATE_KEY"));
        assert!(!disk_deleted.contains("MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSj"));
        assert!(!disk_deleted.contains("END PRIVATE KEY"));
        assert!(disk_deleted.contains("DB_PASSWORD=original_plaintext_secret"));
    }
}
