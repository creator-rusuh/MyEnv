use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::new_uuid_v4;
use crate::paths::{is_metadata_reparse_or_symlink, is_windows_reserved_device_name};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Hard cap for raw configuration payloads (2 MiB).
pub const MAX_CONFIG_RAW_BYTES: usize = 2 * 1024 * 1024;
/// Maximum allowed byte length for a single INI directive key in a patch.
pub const MAX_PATCH_KEY_BYTES: usize = 128;
/// Maximum allowed byte length for a single INI directive value in a patch.
pub const MAX_PATCH_VALUE_BYTES: usize = 4096;
/// Maximum allowed byte length for an INI section header name in a patch.
pub const MAX_SECTION_NAME_BYTES: usize = 64;

/// Severity classification for configuration file syntax/semantic diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

/// Supported configuration file formats for pre-save syntax validation and `.bak` persistence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigFormat {
    Ini,
    Nginx,
    Apache,
    Caddy,
    Conf,
}

/// Line/column diagnostic emitted by configuration validators (`ARCHITECTURE.md §7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigDiagnostic {
    pub line: usize,
    pub column: usize,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

/// Exact byte-offset span for a single INI directive line (active or commented default).
///
/// All byte offsets index directly into [`IniCstDocument::source`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IniSpan {
    pub line: usize,
    pub line_start: usize,
    pub line_end: usize,
    pub key_start: usize,
    pub key_end: usize,
    pub value_start: usize,
    pub value_end: usize,
    pub section: Option<String>,
    pub is_commented: bool,
    pub line_ending: String,
}

/// Lossless CST token representing a single physical line in an INI file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IniToken {
    Blank {
        line: usize,
        line_start: usize,
        line_end: usize,
        line_ending: String,
    },
    Comment {
        line: usize,
        line_start: usize,
        line_end: usize,
        line_ending: String,
    },
    Section {
        line: usize,
        name: String,
        line_start: usize,
        line_end: usize,
        line_ending: String,
    },
    Directive {
        key: String,
        value: String,
        span: IniSpan,
    },
    Invalid {
        line: usize,
        line_start: usize,
        line_end: usize,
        line_ending: String,
    },
}

/// Lossless Concrete Syntax Tree (CST) representation of an INI document (`php.ini`, `my.ini`).
///
/// Preserves every byte of comments (`;`, `#`), blank lines, inline comments (`; trailing`),
/// indentation, optional UTF-8 BOM, and exact CRLF vs LF line endings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IniCstDocument {
    pub source: String,
    pub detected_line_ending: String,
    pub has_utf8_bom: bool,
    pub tokens: Vec<IniToken>,
    pub diagnostics: Vec<ConfigDiagnostic>,
}

/// Outcome returned by [`patch_ini_directives`] and [`patch_ini_directives_with_section`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IniPatchOutcome {
    pub content: String,
    pub raw_only: bool,
    pub diagnostics: Vec<ConfigDiagnostic>,
    pub updated_keys: Vec<String>,
    pub inserted_keys: Vec<String>,
}

/// Result of an atomic configuration save with automatic `.bak` snapshot creation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedConfigBackup {
    pub config_path: PathBuf,
    pub backup_path: Option<PathBuf>,
    pub backup_created: bool,
    pub bytes_written: usize,
    pub diagnostics: Vec<ConfigDiagnostic>,
}

/// Result of restoring a `.bak` configuration snapshot via [`revert_last_valid_config`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevertedConfig {
    pub config_path: PathBuf,
    pub backup_path: PathBuf,
    pub content: String,
    pub lines_changed: usize,
}

#[derive(Debug, Clone, Copy)]
struct RawLineSlice<'a> {
    line_num: usize,
    content: &'a str,
    content_start: usize,
    content_end: usize,
    line_ending: &'static str,
}

impl IniCstDocument {
    /// Parses `source` losslessly into tokens and diagnostics without discarding any bytes.
    pub fn parse(source: &str) -> Self {
        let has_utf8_bom = source.starts_with('\u{feff}');
        let detected_line_ending = detect_line_ending(source).to_string();
        let mut tokens = Vec::new();
        let mut diagnostics = Vec::new();
        let mut current_section: Option<String> = None;

        for raw_line in iter_physical_lines(source) {
            let line = raw_line.content;
            let trimmed_start = line.trim_start_matches([' ', '\t']);
            let leading_ws_len = line.len() - trimmed_start.len();

            if trimmed_start.is_empty() {
                tokens.push(IniToken::Blank {
                    line: raw_line.line_num,
                    line_start: raw_line.content_start,
                    line_end: raw_line.content_end,
                    line_ending: raw_line.line_ending.to_string(),
                });
                continue;
            }

            // Full-line comments (`;` or `#`), also detecting commented default directives like `;upload_max_filesize = 2M`
            if let Some(after_marker) = trimmed_start
                .strip_prefix(';')
                .or_else(|| trimmed_start.strip_prefix('#'))
            {
                let marker_abs = raw_line.content_start + leading_ws_len;
                let after_marker_abs = marker_abs + 1;
                if let Some((key, value, span)) = try_parse_commented_directive(
                    after_marker,
                    after_marker_abs,
                    &raw_line,
                    &current_section,
                ) {
                    tokens.push(IniToken::Directive { key, value, span });
                } else {
                    tokens.push(IniToken::Comment {
                        line: raw_line.line_num,
                        line_start: raw_line.content_start,
                        line_end: raw_line.content_end,
                        line_ending: raw_line.line_ending.to_string(),
                    });
                }
                continue;
            }

            // Section header `[SectionName]`
            if trimmed_start.starts_with('[') {
                let section_col = leading_ws_len + 1;
                match parse_section_header(trimmed_start) {
                    Ok(name) => {
                        current_section = Some(name.clone());
                        tokens.push(IniToken::Section {
                            line: raw_line.line_num,
                            name,
                            line_start: raw_line.content_start,
                            line_end: raw_line.content_end,
                            line_ending: raw_line.line_ending.to_string(),
                        });
                    }
                    Err(msg) => {
                        diagnostics.push(ConfigDiagnostic {
                            line: raw_line.line_num,
                            column: section_col,
                            severity: DiagnosticSeverity::Error,
                            message: msg,
                        });
                        tokens.push(IniToken::Invalid {
                            line: raw_line.line_num,
                            line_start: raw_line.content_start,
                            line_end: raw_line.content_end,
                            line_ending: raw_line.line_ending.to_string(),
                        });
                    }
                }
                continue;
            }

            // Active directive `key = value [; inline comment]`
            let Some(eq_rel) = trimmed_start.find('=') else {
                diagnostics.push(ConfigDiagnostic {
                    line: raw_line.line_num,
                    column: leading_ws_len + 1,
                    severity: DiagnosticSeverity::Error,
                    message:
                        "Malformed INI line: expected 'key = value' directive or '[Section]' header"
                            .to_string(),
                });
                tokens.push(IniToken::Invalid {
                    line: raw_line.line_num,
                    line_start: raw_line.content_start,
                    line_end: raw_line.content_end,
                    line_ending: raw_line.line_ending.to_string(),
                });
                continue;
            };

            let key_raw = &trimmed_start[..eq_rel];
            let key_trimmed = key_raw.trim_end_matches([' ', '\t']);
            let key_start = raw_line.content_start + leading_ws_len;
            let key_end = key_start + key_trimmed.len();

            if key_trimmed.is_empty() {
                diagnostics.push(ConfigDiagnostic {
                    line: raw_line.line_num,
                    column: leading_ws_len + 1,
                    severity: DiagnosticSeverity::Error,
                    message: "Empty directive key before '='".to_string(),
                });
                tokens.push(IniToken::Invalid {
                    line: raw_line.line_num,
                    line_start: raw_line.content_start,
                    line_end: raw_line.content_end,
                    line_ending: raw_line.line_ending.to_string(),
                });
                continue;
            }

            if !is_valid_ini_key(key_trimmed) {
                diagnostics.push(ConfigDiagnostic {
                    line: raw_line.line_num,
                    column: leading_ws_len + 1,
                    severity: DiagnosticSeverity::Error,
                    message: format!("Invalid INI directive key '{key_trimmed}'"),
                });
                tokens.push(IniToken::Invalid {
                    line: raw_line.line_num,
                    line_start: raw_line.content_start,
                    line_end: raw_line.content_end,
                    line_ending: raw_line.line_ending.to_string(),
                });
                continue;
            }

            let after_eq_abs = raw_line.content_start + leading_ws_len + eq_rel + 1;
            let after_eq = &source[after_eq_abs..raw_line.content_end];

            match scan_ini_value_span(after_eq, after_eq_abs) {
                Ok((value_start, value_end)) => {
                    let value_str = source[value_start..value_end].to_string();
                    let val_col = (value_start - raw_line.content_start) + 1;

                    if let Some(diag) = validate_known_ini_directive_value(
                        key_trimmed,
                        &value_str,
                        raw_line.line_num,
                        val_col,
                    ) {
                        diagnostics.push(diag);
                    }

                    tokens.push(IniToken::Directive {
                        key: key_trimmed.to_string(),
                        value: value_str,
                        span: IniSpan {
                            line: raw_line.line_num,
                            line_start: raw_line.content_start,
                            line_end: raw_line.content_end,
                            key_start,
                            key_end,
                            value_start,
                            value_end,
                            section: current_section.clone(),
                            is_commented: false,
                            line_ending: raw_line.line_ending.to_string(),
                        },
                    });
                }
                Err((err_col_rel, msg)) => {
                    let col = (after_eq_abs - raw_line.content_start) + err_col_rel + 1;
                    diagnostics.push(ConfigDiagnostic {
                        line: raw_line.line_num,
                        column: col,
                        severity: DiagnosticSeverity::Error,
                        message: msg,
                    });
                    tokens.push(IniToken::Invalid {
                        line: raw_line.line_num,
                        line_start: raw_line.content_start,
                        line_end: raw_line.content_end,
                        line_ending: raw_line.line_ending.to_string(),
                    });
                }
            }
        }

        Self {
            source: source.to_string(),
            detected_line_ending,
            has_utf8_bom,
            tokens,
            diagnostics,
        }
    }

    /// Returns `true` if any diagnostic has [`DiagnosticSeverity::Error`].
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error)
    }

    /// Reconstructs the document verbatim from its exact byte spans, verifying 100% losslessness.
    pub fn reconstruct(&self) -> String {
        let mut out = String::with_capacity(self.source.len());
        if self.has_utf8_bom {
            out.push('\u{feff}');
        }
        for token in &self.tokens {
            let (start, end, eol) = match token {
                IniToken::Blank {
                    line_start,
                    line_end,
                    line_ending,
                    ..
                }
                | IniToken::Comment {
                    line_start,
                    line_end,
                    line_ending,
                    ..
                }
                | IniToken::Section {
                    line_start,
                    line_end,
                    line_ending,
                    ..
                }
                | IniToken::Invalid {
                    line_start,
                    line_end,
                    line_ending,
                    ..
                } => (*line_start, *line_end, line_ending.as_str()),
                IniToken::Directive { span, .. } => {
                    (span.line_start, span.line_end, span.line_ending.as_str())
                }
            };
            out.push_str(&self.source[start..end]);
            out.push_str(eol);
        }
        out
    }

    /// Returns the effective active (uncommented) value for `key` (last active directive wins).
    pub fn get_active_value(&self, key: &str) -> Option<&str> {
        self.tokens.iter().rev().find_map(|tok| match tok {
            IniToken::Directive {
                key: k,
                value,
                span,
            } if !span.is_commented && k.eq_ignore_ascii_case(key) => {
                Some(unquote_ini_value(value))
            }
            _ => None,
        })
    }

    /// Returns all active (uncommented) directive values matching `key` (e.g. `extension`, `zend_extension`).
    pub fn get_all_active_values(&self, key: &str) -> Vec<&str> {
        self.tokens
            .iter()
            .filter_map(|tok| match tok {
                IniToken::Directive {
                    key: k,
                    value,
                    span,
                } if !span.is_commented && k.eq_ignore_ascii_case(key) => {
                    Some(unquote_ini_value(value))
                }
                _ => None,
            })
            .collect()
    }
}

/// Validates INI syntax and known PHP/DB directive values (`php.ini`, `my.ini`).
pub fn validate_ini_syntax(source: &str) -> Vec<ConfigDiagnostic> {
    IniCstDocument::parse(source).diagnostics
}

/// Validates configuration syntax across INI, Nginx, Apache, Caddy, and generic `.conf` files.
pub fn validate_config_syntax(format: ConfigFormat, source: &str) -> Vec<ConfigDiagnostic> {
    match format {
        ConfigFormat::Ini => validate_ini_syntax(source),
        ConfigFormat::Nginx => validate_nginx_syntax(source),
        ConfigFormat::Apache => validate_apache_syntax(source),
        ConfigFormat::Caddy => validate_caddy_syntax(source),
        ConfigFormat::Conf => validate_generic_conf_syntax(source),
    }
}

/// Losslessly patches INI directives by replacing ONLY exact value byte spans while preserving
/// 100% of comments, inline comments, whitespace, section order, and CRLF/LF line endings.
///
/// If `source` already contains syntax errors, returns `raw_only = true` with `source` unchanged.
pub fn patch_ini_directives(
    source: &str,
    patches: &BTreeMap<String, String>,
) -> MyEnvResult<IniPatchOutcome> {
    patch_ini_directives_with_section(source, patches, None)
}

/// Losslessly patches INI directives with an optional target section name for newly inserted keys.
pub fn patch_ini_directives_with_section(
    source: &str,
    patches: &BTreeMap<String, String>,
    default_section: Option<&str>,
) -> MyEnvResult<IniPatchOutcome> {
    if source.len() > MAX_CONFIG_RAW_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Configuration source ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                source.len()
            ),
        ));
    }
    if source.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Configuration source must not contain interior NUL bytes",
        ));
    }

    if let Some(sec) = default_section {
        validate_ini_section_name(sec)?;
    }

    for (key, value) in patches {
        if key.len() > MAX_PATCH_KEY_BYTES || !is_valid_ini_key(key) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid INI directive key in patch: '{key}'"),
            ));
        }
        validate_ini_patch_value(key, value)?;
    }

    // Deduplicate patch keys case-insensitively BEFORE computing byte spans so colliding
    // keys such as `memory_limit` and `MEMORY_LIMIT` never produce overlapping ByteReplacements.
    let mut deduped_patches: Vec<(String, String)> = Vec::with_capacity(patches.len());
    let mut seen_lower: BTreeMap<String, usize> = BTreeMap::new();
    for (key, value) in patches {
        let lower = key.to_ascii_lowercase();
        if let Some(&idx) = seen_lower.get(&lower) {
            deduped_patches[idx] = (key.clone(), value.clone());
        } else {
            seen_lower.insert(lower, deduped_patches.len());
            deduped_patches.push((key.clone(), value.clone()));
        }
    }

    let doc = IniCstDocument::parse(source);
    if doc.has_errors() {
        return Ok(IniPatchOutcome {
            content: source.to_string(),
            raw_only: true,
            diagnostics: doc.diagnostics,
            updated_keys: Vec::new(),
            inserted_keys: Vec::new(),
        });
    }

    #[derive(Debug, Clone)]
    struct ByteReplacement {
        start: usize,
        end: usize,
        is_insertion: bool,
        replacement: String,
    }

    let mut edits: Vec<ByteReplacement> = Vec::new();
    let mut updated_keys = Vec::new();
    let mut missing_entries: Vec<(String, String)> = Vec::new();

    for (key, new_value) in &deduped_patches {
        // Priority 1: Last active (uncommented) directive matching `key`
        let active_span = doc.tokens.iter().rev().find_map(|tok| match tok {
            IniToken::Directive { key: k, span, .. }
                if !span.is_commented && k.eq_ignore_ascii_case(key) =>
            {
                Some(span)
            }
            _ => None,
        });

        if let Some(span) = active_span {
            edits.push(ByteReplacement {
                start: span.value_start,
                end: span.value_end,
                is_insertion: false,
                replacement: new_value.clone(),
            });
            updated_keys.push(key.clone());
            continue;
        }

        // Priority 2: First commented default directive matching `key` (e.g. `;upload_max_filesize = 2M`)
        let commented_span = doc.tokens.iter().find_map(|tok| match tok {
            IniToken::Directive { key: k, span, .. }
                if span.is_commented && k.eq_ignore_ascii_case(key) =>
            {
                Some(span)
            }
            _ => None,
        });

        if let Some(span) = commented_span {
            // Remove leading `;` (or `#`) and at most one single space immediately after the marker,
            // plus replace the exact value span while preserving inline comments & EOL verbatim.
            let marker_end = uncomment_prefix_end(source, span);
            let marker_start = find_comment_marker_offset(source, span);
            let middle = &source[marker_end..span.value_start];
            edits.push(ByteReplacement {
                start: marker_start,
                end: span.value_end,
                is_insertion: false,
                replacement: format!("{middle}{new_value}"),
            });
            updated_keys.push(key.clone());
            continue;
        }

        // Priority 3: Insert missing directive under target section
        missing_entries.push((key.clone(), new_value.clone()));
    }

    let mut inserted_keys = Vec::new();
    if !missing_entries.is_empty() {
        let eol = &doc.detected_line_ending;
        let preferred_section = default_section.map(str::to_string).or_else(|| {
            if has_section(&doc, "PHP") {
                Some("PHP".to_string())
            } else if has_section(&doc, "mysqld") {
                Some("mysqld".to_string())
            } else {
                first_section_name(&doc).or_else(|| Some("PHP".to_string()))
            }
        });

        let mut insertion_block = String::new();
        for (k, v) in &missing_entries {
            inserted_keys.push(k.clone());
            insertion_block.push_str(k);
            insertion_block.push_str(" = ");
            insertion_block.push_str(v);
            insertion_block.push_str(eol);
        }

        if let Some(sec_name) = preferred_section {
            if let Some((insert_offset, needs_leading_eol)) =
                find_section_insert_offset(&doc, &sec_name)
            {
                let mut payload = String::new();
                if needs_leading_eol {
                    payload.push_str(eol);
                }
                payload.push_str(&insertion_block);
                edits.push(ByteReplacement {
                    start: insert_offset,
                    end: insert_offset,
                    is_insertion: true,
                    replacement: payload,
                });
            } else {
                let mut payload = String::new();
                if !source.is_empty() && !source.ends_with('\n') {
                    payload.push_str(eol);
                }
                if !source.is_empty() {
                    payload.push_str(eol);
                }
                payload.push('[');
                payload.push_str(&sec_name);
                payload.push(']');
                payload.push_str(eol);
                payload.push_str(&insertion_block);
                edits.push(ByteReplacement {
                    start: source.len(),
                    end: source.len(),
                    is_insertion: true,
                    replacement: payload,
                });
            }
        }
    }

    // Apply all edits from highest byte offset to lowest so earlier spans stay exact.
    // Insertions at the same offset apply before value replacements so appended blocks follow values.
    edits.sort_by(|a, b| {
        b.start
            .cmp(&a.start)
            .then_with(|| b.end.cmp(&a.end))
            .then_with(|| b.is_insertion.cmp(&a.is_insertion))
    });

    // Guard against any overlapping byte spans before mutating the buffer.
    let mut prev_start = usize::MAX;
    for edit in &edits {
        if edit.start > edit.end || edit.end > source.len() || edit.end > prev_start {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                "Overlapping or out-of-bounds INI patch span detected",
            ));
        }
        prev_start = edit.start;
    }

    let mut patched = source.to_string();
    for edit in edits {
        patched.replace_range(edit.start..edit.end, &edit.replacement);
    }

    if patched.len() > MAX_CONFIG_RAW_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Patched INI configuration ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                patched.len()
            ),
        ));
    }

    let post_diagnostics = validate_ini_syntax(&patched);
    let raw_only = post_diagnostics
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Error);

    Ok(IniPatchOutcome {
        content: patched,
        raw_only,
        diagnostics: post_diagnostics,
        updated_keys,
        inserted_keys,
    })
}

/// Losslessly enables or disables a PHP extension (`extension=` or `zend_extension=`) inside
/// `php.ini` without disturbing comments, inline notes, unrelated directives, or CRLF/LF endings.
///
/// Handles bare stems (`mbstring`), Windows DLL names (`php_mbstring.dll`, `php_xdebug.dll`),
/// and `ext/` prefixes identically across repeated enable/disable toggles.
pub fn toggle_php_extension_in_ini(
    source: &str,
    dll_name: &str,
    is_zend: bool,
    enable: bool,
) -> MyEnvResult<String> {
    if source.len() > MAX_CONFIG_RAW_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "php.ini content ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                source.len()
            ),
        ));
    }
    if source.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "php.ini content must not contain interior NUL bytes",
        ));
    }

    let trimmed_dll = validate_php_ext_dll_name(dll_name)?;

    let doc = IniCstDocument::parse(source);
    if doc.has_errors() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Cannot toggle PHP extension because php.ini contains syntax errors",
        )
        .with_hint(
            "Fix syntax errors in raw editor mode or revert to the last valid .bak snapshot.",
        )
        .with_detail(
            "diagnostics",
            serde_json::to_value(&doc.diagnostics).unwrap_or(Value::Null),
        ));
    }

    let directive_key = if is_zend {
        "zend_extension"
    } else {
        "extension"
    };
    let target_stem = normalize_php_ext_stem(trimmed_dll);

    let matching_spans: Vec<&IniSpan> = doc
        .tokens
        .iter()
        .filter_map(|tok| match tok {
            IniToken::Directive { key, value, span }
                if key.eq_ignore_ascii_case(directive_key)
                    && php_ext_value_matches(value, trimmed_dll, &target_stem) =>
            {
                Some(span)
            }
            _ => None,
        })
        .collect();

    let out = if enable {
        // Already enabled? Idempotent no-op preserving every byte.
        if matching_spans.iter().any(|s| !s.is_commented) {
            return Ok(source.to_string());
        }

        // Uncomment first matching commented directive losslessly.
        if let Some(span) = matching_spans.iter().find(|s| s.is_commented) {
            let marker_start = find_comment_marker_offset(source, span);
            let marker_end = uncomment_prefix_end(source, span);
            let mut patched = source.to_string();
            patched.replace_range(marker_start..marker_end, "");
            patched
        } else {
            // Otherwise insert after the last extension/zend_extension line or end of [PHP] section.
            let eol = &doc.detected_line_ending;
            let new_line = format!("{directive_key}={trimmed_dll}{eol}");
            let mut patched = source.to_string();

            if let Some(last_ext_span) = doc.tokens.iter().rev().find_map(|tok| match tok {
                IniToken::Directive { key, span, .. }
                    if key.eq_ignore_ascii_case(directive_key)
                        || key.eq_ignore_ascii_case("extension")
                        || key.eq_ignore_ascii_case("zend_extension") =>
                {
                    Some(span)
                }
                _ => None,
            }) {
                let insert_at = last_ext_span.line_end + last_ext_span.line_ending.len();
                if last_ext_span.line_ending.is_empty() {
                    patched.insert_str(insert_at, &format!("{eol}{new_line}"));
                } else {
                    patched.insert_str(insert_at, &new_line);
                }
            } else if let Some((insert_at, needs_eol)) = find_section_insert_offset(&doc, "PHP") {
                let payload = if needs_eol {
                    format!("{eol}{new_line}")
                } else {
                    new_line
                };
                patched.insert_str(insert_at, &payload);
            } else {
                if !patched.is_empty() && !patched.ends_with('\n') {
                    patched.push_str(eol);
                }
                patched.push_str(&new_line);
            }
            patched
        }
    } else {
        // Comment out every active matching directive in reverse offset order.
        let active_spans: Vec<&IniSpan> = matching_spans
            .into_iter()
            .filter(|s| !s.is_commented)
            .collect();
        if active_spans.is_empty() {
            return Ok(source.to_string());
        }

        let mut patched = source.to_string();
        for span in active_spans.into_iter().rev() {
            patched.insert(span.key_start, ';');
        }
        patched
    };

    if out.len() > MAX_CONFIG_RAW_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Patched php.ini ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                out.len()
            ),
        ));
    }

    Ok(out)
}

/// Computes the canonical sibling `.bak` snapshot path for any configuration file
/// (e.g. `php.ini` -> `php.ini.bak`, `nginx.conf` -> `nginx.conf.bak`).
pub fn backup_path_for(config_path: &Path) -> PathBuf {
    let mut name = config_path
        .file_name()
        .map(|s| s.to_os_string())
        .unwrap_or_else(|| "config".into());
    name.push(".bak");
    match config_path.parent() {
        Some(parent) => parent.join(name),
        None => PathBuf::from(name),
    }
}

/// Validates `new_content` against `format`, snapshots the previous valid config atomically to
/// `<filename>.bak`, and writes `new_content` atomically to `config_path`.
///
/// Rejects syntax errors with [`ErrorCode::ErrConfigSyntaxInvalid`] without touching disk or `.bak`.
pub fn save_config_with_backup(
    config_path: &Path,
    new_content: &str,
    format: ConfigFormat,
) -> MyEnvResult<SavedConfigBackup> {
    if new_content.len() > MAX_CONFIG_RAW_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Configuration content ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                new_content.len()
            ),
        ));
    }
    if new_content.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Configuration content must not contain interior NUL bytes",
        ));
    }

    reject_reparse_points_in_path(config_path)?;
    let bak_path = backup_path_for(config_path);
    reject_reparse_points_in_path(&bak_path)?;

    let diagnostics = validate_config_syntax(format, new_content);
    let has_errors = diagnostics
        .iter()
        .any(|d| d.severity == DiagnosticSeverity::Error);
    if has_errors {
        let first_err = diagnostics
            .iter()
            .find(|d| d.severity == DiagnosticSeverity::Error)
            .map(|d| format!("line {}:{}: {}", d.line, d.column, d.message))
            .unwrap_or_else(|| "syntax error".to_string());
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Refusing to save '{}' because validation detected syntax errors ({first_err})",
                config_path.display()
            ),
        )
        .with_hint("Fix the highlighted syntax errors in raw mode or click Revert last valid.")
        .with_detail(
            "diagnostics",
            serde_json::to_value(&diagnostics).unwrap_or(Value::Null),
        ));
    }

    let mut backup_created = false;
    let mut returned_backup = None;

    if let Ok(existing_meta) = fs::symlink_metadata(config_path) {
        if existing_meta.is_file() && !is_metadata_reparse_or_symlink(&existing_meta) {
            if let Ok(existing_bytes) = read_bounded_bytes(config_path, MAX_CONFIG_RAW_BYTES) {
                // Only write `.bak` when the existing on-disk config is valid UTF-8 without NULs
                // and has zero syntax errors — never seed `.bak` with an invalid config.
                let existing_is_valid = !existing_bytes.contains(&0)
                    && std::str::from_utf8(&existing_bytes)
                        .map(|text| {
                            !validate_config_syntax(format, text)
                                .iter()
                                .any(|d| d.severity == DiagnosticSeverity::Error)
                        })
                        .unwrap_or(false);

                if existing_is_valid {
                    write_bytes_atomic(&bak_path, &existing_bytes)?;
                    backup_created = true;
                    returned_backup = Some(bak_path);
                } else if bak_path.is_file() {
                    returned_backup = Some(bak_path);
                }
            } else if bak_path.is_file() {
                returned_backup = Some(bak_path);
            }
        }
    }

    write_bytes_atomic(config_path, new_content.as_bytes())?;

    Ok(SavedConfigBackup {
        config_path: config_path.to_path_buf(),
        backup_path: returned_backup,
        backup_created,
        bytes_written: new_content.len(),
        diagnostics,
    })
}

/// Atomically restores the sibling `.bak` snapshot back to `config_path`, rejecting symlinks/reparse
/// points, oversized files (`> 2 MiB`), and interior NUL bytes while reporting the exact
/// `lines_changed` count between the current file and restored snapshot.
pub fn revert_last_valid_config(config_path: &Path) -> MyEnvResult<RevertedConfig> {
    reject_reparse_points_in_path(config_path)?;
    let bak_path = backup_path_for(config_path);
    reject_reparse_points_in_path(&bak_path)?;

    let bak_meta = match fs::symlink_metadata(&bak_path) {
        Ok(m) if m.is_file() && !is_metadata_reparse_or_symlink(&m) => m,
        Ok(_) => {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Backup snapshot '{}' is not a regular local file",
                    bak_path.display()
                ),
            ));
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "No valid .bak snapshot exists at '{}' to revert '{}'",
                    bak_path.display(),
                    config_path.display()
                ),
            )
            .with_hint(
                "A backup snapshot is created automatically on your first valid config save.",
            ));
        }
        Err(err) => {
            return Err(MyEnvError::from_io(
                format!("Failed inspecting backup snapshot '{}'", bak_path.display()),
                err,
            ));
        }
    };

    if bak_meta.len() > MAX_CONFIG_RAW_BYTES as u64 {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Backup snapshot '{}' ({} bytes) exceeds maximum allowed size ({MAX_CONFIG_RAW_BYTES} bytes)",
                bak_path.display(),
                bak_meta.len()
            ),
        ));
    }

    let backup_bytes = read_bounded_bytes(&bak_path, MAX_CONFIG_RAW_BYTES)?;
    if backup_bytes.contains(&0) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Backup snapshot '{}' contains forbidden interior NUL bytes",
                bak_path.display()
            ),
        ));
    }
    let backup_content = String::from_utf8(backup_bytes).map_err(|_| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Backup snapshot '{}' is not valid UTF-8",
                bak_path.display()
            ),
        )
    })?;

    let current_content = read_bounded_bytes(config_path, MAX_CONFIG_RAW_BYTES)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default();

    let lines_changed = count_lines_changed(&current_content, &backup_content);
    write_bytes_atomic(config_path, backup_content.as_bytes())?;

    Ok(RevertedConfig {
        config_path: config_path.to_path_buf(),
        backup_path: bak_path,
        content: backup_content,
        lines_changed,
    })
}

/// Checks whether an extension directive is currently active (uncommented) in an INI file.
pub fn is_php_extension_enabled_in_ini(source: &str, dll_name: &str, is_zend: bool) -> bool {
    let doc = IniCstDocument::parse(source);
    let directive_key = if is_zend {
        "zend_extension"
    } else {
        "extension"
    };
    let stem = normalize_php_ext_stem(dll_name);
    doc.tokens.iter().any(|tok| match tok {
        IniToken::Directive { key, value, span } if !span.is_commented => {
            key.eq_ignore_ascii_case(directive_key) && php_ext_value_matches(value, dll_name, &stem)
        }
        _ => false,
    })
}

/// Normalizes a PHP extension reference (`php_xdebug.dll`, `ext/php_redis.dll`, `mbstring`)
/// to its canonical lowercase extension stem (`xdebug`, `redis`, `mbstring`).
pub fn normalize_php_ext_stem(raw: &str) -> String {
    let unquoted = unquote_ini_value(raw).trim();
    let base = unquoted
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(unquoted)
        .to_ascii_lowercase();
    let without_dll = base.strip_suffix(".dll").unwrap_or(&base);
    let without_so = without_dll.strip_suffix(".so").unwrap_or(without_dll);
    without_so
        .strip_prefix("php_")
        .unwrap_or(without_so)
        .to_string()
}

fn php_ext_value_matches(value: &str, dll_name: &str, target_stem: &str) -> bool {
    let clean_val = unquote_ini_value(value).trim();
    if clean_val.eq_ignore_ascii_case(dll_name) {
        return true;
    }
    normalize_php_ext_stem(clean_val) == target_stem
}

fn iter_physical_lines(source: &str) -> Vec<RawLineSlice<'_>> {
    let mut lines = Vec::new();
    let start_offset = if source.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };

    if start_offset >= source.len() {
        return lines;
    }

    let bytes = source.as_bytes();
    let mut pos = start_offset;
    let mut line_num = 1usize;

    while pos < bytes.len() {
        let line_start = pos;
        while pos < bytes.len() && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
            pos += 1;
        }
        let content_end = pos;
        let line_ending = if pos < bytes.len() {
            if bytes[pos] == b'\r' && pos + 1 < bytes.len() && bytes[pos + 1] == b'\n' {
                pos += 2;
                "\r\n"
            } else if bytes[pos] == b'\n' {
                pos += 1;
                "\n"
            } else {
                pos += 1;
                "\r"
            }
        } else {
            ""
        };

        lines.push(RawLineSlice {
            line_num,
            content: &source[line_start..content_end],
            content_start: line_start,
            content_end,
            line_ending,
        });
        line_num += 1;
    }

    lines
}

fn detect_line_ending(source: &str) -> &'static str {
    if source.contains("\r\n") {
        "\r\n"
    } else if source.contains('\n') {
        "\n"
    } else if cfg!(windows) {
        "\r\n"
    } else {
        "\n"
    }
}

fn parse_section_header(trimmed_start: &str) -> Result<String, String> {
    let rest = &trimmed_start[1..];
    let Some(close_idx) = rest.find(']') else {
        return Err("Unclosed INI section header — expected closing ']'".to_string());
    };
    let name = rest[..close_idx].trim();
    if name.is_empty() {
        return Err("Empty INI section header '[]'".to_string());
    }
    let trailing = rest[close_idx + 1..].trim();
    if !trailing.is_empty() && !trailing.starts_with(';') && !trailing.starts_with('#') {
        return Err(format!(
            "Unexpected trailing characters '{trailing}' after section header '[{name}]'"
        ));
    }
    Ok(name.to_string())
}

fn is_valid_ini_key(key: &str) -> bool {
    if key.is_empty() {
        return false;
    }
    let (base, subscript) = match key.find('[') {
        Some(idx) => (&key[..idx], Some(&key[idx..])),
        None => (key, None),
    };
    if base.is_empty() {
        return false;
    }
    let first = base.as_bytes()[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    if !base
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
    {
        return false;
    }
    if let Some(sub) = subscript {
        if !sub.starts_with('[') || !sub.ends_with(']') {
            return false;
        }
        let inner = &sub[1..sub.len() - 1];
        if !inner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        {
            return false;
        }
    }
    true
}

fn try_parse_commented_directive(
    after_marker: &str,
    after_marker_abs: usize,
    raw_line: &RawLineSlice<'_>,
    current_section: &Option<String>,
) -> Option<(String, String, IniSpan)> {
    let trimmed = after_marker.trim_start_matches([' ', '\t']);
    let leading_ws = after_marker.len() - trimmed.len();
    let eq_rel = trimmed.find('=')?;
    let key_trimmed = trimmed[..eq_rel].trim_end_matches([' ', '\t']);
    if !is_valid_ini_key(key_trimmed) {
        return None;
    }

    let key_start = after_marker_abs + leading_ws;
    let key_end = key_start + key_trimmed.len();
    let after_eq_abs = key_start + eq_rel + 1;
    let after_eq = &raw_line.content[(after_eq_abs - raw_line.content_start)..];

    let (value_start, value_end) = scan_ini_value_span(after_eq, after_eq_abs).ok()?;
    let value = raw_line.content
        [(value_start - raw_line.content_start)..(value_end - raw_line.content_start)]
        .to_string();

    Some((
        key_trimmed.to_string(),
        value,
        IniSpan {
            line: raw_line.line_num,
            line_start: raw_line.content_start,
            line_end: raw_line.content_end,
            key_start,
            key_end,
            value_start,
            value_end,
            section: current_section.clone(),
            is_commented: true,
            line_ending: raw_line.line_ending.to_string(),
        },
    ))
}

/// Scans an INI value slice right after `=` and returns `(value_start, value_end)` as absolute
/// byte offsets into the source string, stopping before any unquoted inline `;` comment and
/// stripping trailing horizontal whitespace.
fn scan_ini_value_span(
    after_eq: &str,
    after_eq_abs: usize,
) -> Result<(usize, usize), (usize, String)> {
    let bytes = after_eq.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() && (bytes[idx] == b' ' || bytes[idx] == b'\t') {
        idx += 1;
    }
    let val_start_rel = idx;
    let mut in_quote: Option<u8> = None;
    let mut quote_open_rel = 0usize;
    let mut escaped = false;
    let mut raw_end_rel = bytes.len();

    while idx < bytes.len() {
        let b = bytes[idx];
        if let Some(q) = in_quote {
            if escaped {
                escaped = false;
                idx += 1;
                continue;
            }
            if b == b'\\' && q == b'"' {
                escaped = true;
                idx += 1;
                continue;
            }
            if b == q {
                in_quote = None;
            }
            idx += 1;
        } else {
            match b {
                b'"' | b'\'' => {
                    in_quote = Some(b);
                    quote_open_rel = idx;
                    idx += 1;
                }
                b';' => {
                    raw_end_rel = idx;
                    break;
                }
                _ => {
                    idx += 1;
                }
            }
        }
    }

    if let Some(q) = in_quote {
        let quote_char = q as char;
        return Err((
            quote_open_rel,
            format!("Unclosed {quote_char} quoted string in INI directive value"),
        ));
    }

    let mut val_end_rel = raw_end_rel;
    while val_end_rel > val_start_rel
        && (bytes[val_end_rel - 1] == b' ' || bytes[val_end_rel - 1] == b'\t')
    {
        val_end_rel -= 1;
    }

    Ok((after_eq_abs + val_start_rel, after_eq_abs + val_end_rel))
}

fn unquote_ini_value(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    }
}

fn validate_known_ini_directive_value(
    key: &str,
    raw_value: &str,
    line: usize,
    column: usize,
) -> Option<ConfigDiagnostic> {
    let val = unquote_ini_value(raw_value).trim();
    let lower_key = key.to_ascii_lowercase();

    match lower_key.as_str() {
        "memory_limit" => {
            if val != "-1" && !is_valid_php_byte_size(val, true) {
                return Some(ConfigDiagnostic {
                    line,
                    column,
                    severity: DiagnosticSeverity::Error,
                    message: format!(
                        "Invalid PHP memory_limit '{val}': expected '-1' or integer with optional K/M/G suffix (e.g. 512M)"
                    ),
                });
            }
        }
        "upload_max_filesize" => {
            if !is_valid_php_byte_size(val, false) {
                return Some(ConfigDiagnostic {
                    line,
                    column,
                    severity: DiagnosticSeverity::Error,
                    message: format!(
                        "Invalid PHP upload_max_filesize '{val}': expected positive integer with optional K/M/G suffix (e.g. 64M)"
                    ),
                });
            }
        }
        "post_max_size" => {
            if !is_valid_php_byte_size(val, true) {
                return Some(ConfigDiagnostic {
                    line,
                    column,
                    severity: DiagnosticSeverity::Error,
                    message: format!(
                        "Invalid PHP post_max_size '{val}': expected non-negative integer with optional K/M/G suffix (e.g. 64M)"
                    ),
                });
            }
        }
        "max_execution_time" | "max_input_time" | "max_input_vars" | "max_connections" => {
            let valid_int = if lower_key == "max_input_time" {
                val == "-1" || (!val.is_empty() && val.bytes().all(|b| b.is_ascii_digit()))
            } else {
                !val.is_empty() && val.bytes().all(|b| b.is_ascii_digit())
            };
            if !valid_int {
                return Some(ConfigDiagnostic {
                    line,
                    column,
                    severity: DiagnosticSeverity::Error,
                    message: format!("Invalid numeric value '{val}' for directive '{key}'"),
                });
            }
        }
        "port" => match val.parse::<u16>() {
            Ok(p) if p > 0 => {}
            _ => {
                return Some(ConfigDiagnostic {
                    line,
                    column,
                    severity: DiagnosticSeverity::Error,
                    message: format!(
                        "Invalid TCP port '{val}': expected integer in range 1..=65535"
                    ),
                });
            }
        },
        _ => {}
    }

    None
}

fn is_valid_php_byte_size(val: &str, allow_zero: bool) -> bool {
    if val.is_empty() {
        return false;
    }
    let last = val.as_bytes()[val.len() - 1];
    let digits = if matches!(last, b'K' | b'k' | b'M' | b'm' | b'G' | b'g') {
        &val[..val.len() - 1]
    } else {
        val
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    match digits.parse::<u64>() {
        Ok(0) => allow_zero,
        Ok(_) => true,
        Err(_) => false,
    }
}

fn find_comment_marker_offset(source: &str, span: &IniSpan) -> usize {
    let line_slice = &source[span.line_start..span.key_start];
    if let Some(rel) = line_slice.find([';', '#']) {
        span.line_start + rel
    } else {
        span.line_start
    }
}

fn uncomment_prefix_end(source: &str, span: &IniSpan) -> usize {
    let marker = find_comment_marker_offset(source, span);
    let after_marker = marker + 1;
    if after_marker < span.key_start && source.as_bytes()[after_marker] == b' ' {
        after_marker + 1
    } else {
        after_marker
    }
}

fn has_section(doc: &IniCstDocument, target: &str) -> bool {
    doc.tokens
        .iter()
        .any(|t| matches!(t, IniToken::Section { name, .. } if name.eq_ignore_ascii_case(target)))
}

fn first_section_name(doc: &IniCstDocument) -> Option<String> {
    doc.tokens.iter().find_map(|t| match t {
        IniToken::Section { name, .. } => Some(name.clone()),
        _ => None,
    })
}

/// Finds the byte offset immediately after the last non-blank line inside `section_name`,
/// plus a boolean indicating whether a leading line ending is needed before inserting.
fn find_section_insert_offset(doc: &IniCstDocument, section_name: &str) -> Option<(usize, bool)> {
    let mut in_target = false;
    let mut last_content_end: Option<(usize, bool)> = None;

    for tok in &doc.tokens {
        match tok {
            IniToken::Section {
                name,
                line_end,
                line_ending,
                ..
            } => {
                if in_target {
                    break;
                }
                if name.eq_ignore_ascii_case(section_name) {
                    in_target = true;
                    last_content_end =
                        Some((*line_end + line_ending.len(), line_ending.is_empty()));
                }
            }
            IniToken::Directive { span, .. } if in_target => {
                last_content_end = Some((
                    span.line_end + span.line_ending.len(),
                    span.line_ending.is_empty(),
                ));
            }
            IniToken::Comment {
                line_end,
                line_ending,
                ..
            } if in_target => {
                last_content_end = Some((*line_end + line_ending.len(), line_ending.is_empty()));
            }
            _ => {}
        }
    }

    last_content_end
}

fn validate_nginx_syntax(source: &str) -> Vec<ConfigDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut brace_stack: Vec<(usize, usize)> = Vec::new();
    let mut pending_statement: Option<(usize, usize)> = None;

    for raw_line in iter_physical_lines(source) {
        let mut in_quote: Option<char> = None;
        let mut quote_col = 1usize;
        let mut escaped = false;
        let mut code_chars: Vec<(usize, char)> = Vec::new();

        for (col_idx, ch) in raw_line.content.chars().enumerate() {
            let col = col_idx + 1;
            if let Some(q) = in_quote {
                if escaped {
                    escaped = false;
                    continue;
                }
                if ch == '\\' && q == '"' {
                    escaped = true;
                    continue;
                }
                if ch == q {
                    in_quote = None;
                }
                code_chars.push((col, ch));
            } else {
                match ch {
                    '#' => break,
                    '"' | '\'' => {
                        in_quote = Some(ch);
                        quote_col = col;
                        code_chars.push((col, ch));
                    }
                    _ => code_chars.push((col, ch)),
                }
            }
        }

        if let Some(q) = in_quote {
            diagnostics.push(ConfigDiagnostic {
                line: raw_line.line_num,
                column: quote_col,
                severity: DiagnosticSeverity::Error,
                message: format!("Unclosed {q} quote in Nginx configuration"),
            });
            continue;
        }

        let trimmed: String = code_chars.iter().map(|(_, c)| *c).collect();
        let trimmed = trimmed.trim();
        if trimmed.is_empty() {
            continue;
        }

        // If a previous directive statement didn't end with `;` or `{`, flag it when a new
        // closing brace or clearly distinct directive begins.
        if let Some((prev_line, prev_col)) = pending_statement.take() {
            let first_char = trimmed.chars().next().unwrap_or(' ');
            if first_char == '}' || trimmed.ends_with(';') || trimmed.ends_with('{') {
                diagnostics.push(ConfigDiagnostic {
                    line: prev_line,
                    column: prev_col,
                    severity: DiagnosticSeverity::Error,
                    message: "Missing terminating ';' on Nginx directive".to_string(),
                });
            }
        }

        let mut in_q: Option<char> = None;
        let mut esc = false;
        let mut last_sig: Option<(usize, char)> = None;
        for &(col, ch) in &code_chars {
            if let Some(q) = in_q {
                if esc {
                    esc = false;
                    continue;
                }
                if ch == '\\' && q == '"' {
                    esc = true;
                    continue;
                }
                if ch == q {
                    in_q = None;
                }
                last_sig = Some((col, ch));
                continue;
            }
            if ch == '"' || ch == '\'' {
                in_q = Some(ch);
                last_sig = Some((col, ch));
                continue;
            }
            if ch == '{' {
                brace_stack.push((raw_line.line_num, col));
                last_sig = Some((col, ch));
            } else if ch == '}' {
                if brace_stack.pop().is_none() {
                    diagnostics.push(ConfigDiagnostic {
                        line: raw_line.line_num,
                        column: col,
                        severity: DiagnosticSeverity::Error,
                        message: "Unexpected closing '}' without matching '{' in Nginx config"
                            .to_string(),
                    });
                }
                last_sig = Some((col, ch));
            } else if !ch.is_whitespace() {
                last_sig = Some((col, ch));
            }
        }

        if let Some((last_col, last_ch)) = last_sig {
            if !matches!(last_ch, ';' | '{' | '}') {
                pending_statement = Some((raw_line.line_num, last_col));
            }
        }
    }

    if let Some((line, col)) = pending_statement {
        diagnostics.push(ConfigDiagnostic {
            line,
            column: col,
            severity: DiagnosticSeverity::Error,
            message: "Missing terminating ';' on Nginx directive".to_string(),
        });
    }

    for (line, col) in brace_stack {
        diagnostics.push(ConfigDiagnostic {
            line,
            column: col,
            severity: DiagnosticSeverity::Error,
            message: "Unclosed '{' block in Nginx configuration".to_string(),
        });
    }

    diagnostics
}

fn validate_apache_syntax(source: &str) -> Vec<ConfigDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut tag_stack: Vec<(String, usize, usize)> = Vec::new();

    for raw_line in iter_physical_lines(source) {
        let trimmed = raw_line.content.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let col = (raw_line.content.len() - raw_line.content.trim_start().len()) + 1;

        if let Some((q, q_col)) = find_unclosed_quote_on_line(raw_line.content, '#') {
            diagnostics.push(ConfigDiagnostic {
                line: raw_line.line_num,
                column: q_col,
                severity: DiagnosticSeverity::Error,
                message: format!("Unclosed {q} quote in Apache configuration"),
            });
            continue;
        }

        if let Some(after_open) = trimmed.strip_prefix("</") {
            let Some(close_idx) = after_open.find('>') else {
                diagnostics.push(ConfigDiagnostic {
                    line: raw_line.line_num,
                    column: col,
                    severity: DiagnosticSeverity::Error,
                    message: "Unclosed Apache closing tag — expected '>'".to_string(),
                });
                continue;
            };
            let close_name = after_open[..close_idx].trim();
            match tag_stack.pop() {
                Some((open_name, _, _)) if open_name.eq_ignore_ascii_case(close_name) => {}
                Some((open_name, open_line, _)) => {
                    diagnostics.push(ConfigDiagnostic {
                        line: raw_line.line_num,
                        column: col,
                        severity: DiagnosticSeverity::Error,
                        message: format!(
                            "Mismatched Apache closing tag '</{close_name}>'; expected '</{open_name}>' opened at line {open_line}"
                        ),
                    });
                }
                None => {
                    diagnostics.push(ConfigDiagnostic {
                        line: raw_line.line_num,
                        column: col,
                        severity: DiagnosticSeverity::Error,
                        message: format!(
                            "Unexpected Apache closing tag '</{close_name}>' without matching opening tag"
                        ),
                    });
                }
            }
        } else if let Some(after_open) = trimmed.strip_prefix('<') {
            let Some(close_idx) = after_open.find('>') else {
                diagnostics.push(ConfigDiagnostic {
                    line: raw_line.line_num,
                    column: col,
                    severity: DiagnosticSeverity::Error,
                    message: "Unclosed Apache opening tag — expected '>'".to_string(),
                });
                continue;
            };
            let inside = after_open[..close_idx].trim();
            let tag_name = inside.split_whitespace().next().unwrap_or("");
            if tag_name.is_empty() {
                diagnostics.push(ConfigDiagnostic {
                    line: raw_line.line_num,
                    column: col,
                    severity: DiagnosticSeverity::Error,
                    message: "Empty Apache directive tag '<>'".to_string(),
                });
            } else if !inside.ends_with('/') {
                tag_stack.push((tag_name.to_string(), raw_line.line_num, col));
            }
        }
    }

    for (tag, line, col) in tag_stack {
        diagnostics.push(ConfigDiagnostic {
            line,
            column: col,
            severity: DiagnosticSeverity::Error,
            message: format!("Unclosed Apache block '<{tag}>' — missing '</{tag}>'"),
        });
    }

    diagnostics
}

fn validate_caddy_syntax(source: &str) -> Vec<ConfigDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut brace_stack: Vec<(usize, usize)> = Vec::new();

    for raw_line in iter_physical_lines(source) {
        let mut in_quote: Option<char> = None;
        let mut quote_col = 1usize;
        let mut escaped = false;

        for (col_idx, ch) in raw_line.content.chars().enumerate() {
            let col = col_idx + 1;
            if let Some(q) = in_quote {
                if escaped {
                    escaped = false;
                    continue;
                }
                if ch == '\\' && q == '"' {
                    escaped = true;
                    continue;
                }
                if ch == q {
                    in_quote = None;
                }
                continue;
            }
            match ch {
                '#' => break,
                '"' | '`' => {
                    in_quote = Some(ch);
                    quote_col = col;
                }
                '{' => brace_stack.push((raw_line.line_num, col)),
                '}' if brace_stack.pop().is_none() => {
                    diagnostics.push(ConfigDiagnostic {
                        line: raw_line.line_num,
                        column: col,
                        severity: DiagnosticSeverity::Error,
                        message: "Unexpected closing '}' without matching '{' in Caddyfile"
                            .to_string(),
                    });
                }
                _ => {}
            }
        }

        if let Some(q) = in_quote {
            diagnostics.push(ConfigDiagnostic {
                line: raw_line.line_num,
                column: quote_col,
                severity: DiagnosticSeverity::Error,
                message: format!("Unclosed {q} quote in Caddyfile"),
            });
        }
    }

    for (line, col) in brace_stack {
        diagnostics.push(ConfigDiagnostic {
            line,
            column: col,
            severity: DiagnosticSeverity::Error,
            message: "Unclosed '{' block in Caddyfile".to_string(),
        });
    }

    diagnostics
}

fn validate_generic_conf_syntax(source: &str) -> Vec<ConfigDiagnostic> {
    let mut diagnostics = Vec::new();

    for raw_line in iter_physical_lines(source) {
        let trimmed = raw_line.content.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let col = (raw_line.content.len() - raw_line.content.trim_start().len()) + 1;

        if let Some((q, q_col)) = find_unclosed_quote_on_line(raw_line.content, '#') {
            diagnostics.push(ConfigDiagnostic {
                line: raw_line.line_num,
                column: q_col,
                severity: DiagnosticSeverity::Error,
                message: format!("Unclosed {q} quote in configuration file"),
            });
            continue;
        }

        if trimmed.starts_with('=') {
            diagnostics.push(ConfigDiagnostic {
                line: raw_line.line_num,
                column: col,
                severity: DiagnosticSeverity::Error,
                message: "Empty directive key before '='".to_string(),
            });
            continue;
        }

        // Validate `port = <N>` or `port <N>` sanity if present
        let port_val = if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim().eq_ignore_ascii_case("port") {
                Some(v.split('#').next().unwrap_or(v).trim())
            } else {
                None
            }
        } else {
            let mut parts = trimmed.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some(k), Some(v)) if k.eq_ignore_ascii_case("port") => Some(v),
                _ => None,
            }
        };

        if let Some(raw_port) = port_val {
            let clean = unquote_ini_value(raw_port);
            if !matches!(clean.parse::<u16>(), Ok(p) if p > 0) {
                diagnostics.push(ConfigDiagnostic {
                    line: raw_line.line_num,
                    column: col,
                    severity: DiagnosticSeverity::Error,
                    message: format!("Invalid port value '{clean}': expected 1..=65535"),
                });
            }
        }
    }

    diagnostics
}

fn find_unclosed_quote_on_line(line: &str, comment_char: char) -> Option<(char, usize)> {
    let mut in_quote: Option<char> = None;
    let mut quote_col = 1usize;
    let mut escaped = false;

    for (idx, ch) in line.chars().enumerate() {
        let col = idx + 1;
        if let Some(q) = in_quote {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' && q == '"' {
                escaped = true;
                continue;
            }
            if ch == q {
                in_quote = None;
            }
        } else if ch == comment_char {
            break;
        } else if ch == '"' || ch == '\'' {
            in_quote = Some(ch);
            quote_col = col;
        }
    }

    in_quote.map(|q| (q, quote_col))
}

fn validate_ini_section_name(section: &str) -> MyEnvResult<()> {
    if section.is_empty()
        || section.len() > MAX_SECTION_NAME_BYTES
        || section.trim().is_empty()
        || !section
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b' '))
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Invalid INI section name '{section}': must be 1..={MAX_SECTION_NAME_BYTES} ASCII characters in [A-Za-z0-9_.- ]"
            ),
        ));
    }
    Ok(())
}

fn validate_ini_patch_value(key: &str, value: &str) -> MyEnvResult<()> {
    if value.len() > MAX_PATCH_VALUE_BYTES {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!(
                "Patch value for '{key}' ({} bytes) exceeds maximum allowed length ({MAX_PATCH_VALUE_BYTES} bytes)",
                value.len()
            ),
        ));
    }
    if value.contains('\n') || value.contains('\r') || value.contains('\0') {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Patch value for '{key}' contains forbidden newline or NUL control characters"),
        ));
    }

    let mut in_quote: Option<u8> = None;
    let mut escaped = false;
    for &b in value.as_bytes() {
        if let Some(q) = in_quote {
            if escaped {
                escaped = false;
                continue;
            }
            if b == b'\\' && q == b'"' {
                escaped = true;
                continue;
            }
            if b == q {
                in_quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => in_quote = Some(b),
                b';' => {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        format!(
                            "Patch value for '{key}' contains forbidden unquoted ';' comment delimiter"
                        ),
                    ));
                }
                _ => {}
            }
        }
    }
    if in_quote.is_some() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Patch value for '{key}' contains an unclosed quote"),
        ));
    }

    Ok(())
}

fn validate_php_ext_dll_name(dll_name: &str) -> MyEnvResult<&str> {
    let trimmed = dll_name.trim();
    if dll_name.is_empty()
        || dll_name != trimmed
        || trimmed.len() > 64
        || trimmed.starts_with('.')
        || trimmed.ends_with('.')
        || trimmed.contains("..")
        || !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        || is_windows_reserved_device_name(trimmed)
    {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid PHP extension DLL name: '{dll_name}'"),
        ));
    }
    Ok(trimmed)
}

fn read_bounded_bytes(path: &Path, max_bytes: usize) -> MyEnvResult<Vec<u8>> {
    let file = File::open(path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed opening config file '{}'", path.display()),
            e,
        )
    })?;
    let mut buf = Vec::new();
    file.take((max_bytes as u64).saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| {
            MyEnvError::from_io(
                format!("Failed reading config file '{}'", path.display()),
                e,
            )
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
    Ok(buf)
}

fn write_bytes_atomic(target_path: &Path, bytes: &[u8]) -> MyEnvResult<()> {
    reject_reparse_points_in_path(target_path)?;
    let parent = target_path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Config path has no parent directory: {}",
                target_path.display()
            ),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(
            format!(
                "Failed creating config parent directory '{}'",
                parent.display()
            ),
            e,
        )
    })?;
    // Re-verify parent and target reparse points after create_dir_all to close race window.
    reject_reparse_points_in_path(parent)?;
    reject_reparse_points_in_path(target_path)?;

    let file_name = target_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp config file '{}'", tmp_path.display()),
            err,
        ));
    }

    if let Err(reparse_err) = reject_reparse_points_in_path(target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(reparse_err);
    }

    if let Err(rename_err) = fs::rename(&tmp_path, target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!(
                "Failed atomically replacing config file '{}'",
                target_path.display()
            ),
            rename_err,
        ));
    }

    Ok(())
}

/// Rejects symlinks, NTFS junctions, and reparse points on `path` and any existing ancestor,
/// failing closed on any `symlink_metadata` error other than `ErrorKind::NotFound`.
fn reject_reparse_points_in_path(path: &Path) -> MyEnvResult<()> {
    let mut current = Some(path);
    while let Some(p) = current {
        if p.as_os_str().is_empty() {
            break;
        }
        match fs::symlink_metadata(p) {
            Ok(meta) => {
                if is_metadata_reparse_or_symlink(&meta) {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrPathOutsideAllowlist,
                        format!(
                            "Symlink or NTFS reparse point is forbidden along config path '{}'",
                            p.display()
                        ),
                    )
                    .with_hint(
                        "Store configuration files on a direct local path without symlinks or junctions.",
                    ));
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!(
                        "Failed inspecting metadata along config path '{}' (failing closed): {err}",
                        p.display()
                    ),
                ));
            }
        }
        current = p.parent();
    }
    Ok(())
}

/// Counts line differences between two config snapshots using LCS for small/medium files.
pub fn count_lines_changed(before: &str, after: &str) -> usize {
    if before == after {
        return 0;
    }
    let a: Vec<&str> = before.lines().collect();
    let b: Vec<&str> = after.lines().collect();
    let m = a.len();
    let n = b.len();

    if m == 0 || n == 0 {
        return m.max(n);
    }

    if m.saturating_mul(n) <= 400_000 {
        let mut prev = vec![0usize; n + 1];
        let mut curr = vec![0usize; n + 1];
        for i in 1..=m {
            for j in 1..=n {
                if a[i - 1] == b[j - 1] {
                    curr[j] = prev[j - 1] + 1;
                } else {
                    curr[j] = prev[j].max(curr[j - 1]);
                }
            }
            std::mem::swap(&mut prev, &mut curr);
            curr.fill(0);
        }
        let lcs = prev[n];
        m.max(n).saturating_sub(lcs)
    } else {
        let shared = a.iter().zip(b.iter()).filter(|(la, lb)| la == lb).count();
        m.max(n).saturating_sub(shared)
    }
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

    #[test]
    fn lossless_ini_cst_patch_preserves_comments_inline_notes_sections_and_crlf() {
        let original = "; Leading PHP documentation comment\r\n\
# Hash style note preserved verbatim\r\n\
\r\n\
[PHP]\r\n\
engine = On\r\n\
; Memory budget for local Laravel apps\r\n\
memory_limit = 128M   ; inline memory note\r\n\
;upload_max_filesize = 2M ; default commented upload cap\r\n\
post_max_size = 8M ; keep this inline comment\r\n\
max_execution_time = 30\r\n\
\r\n\
[Date]\r\n\
; Untouched section must stay byte-for-byte identical\r\n\
date.timezone = UTC\r\n";

        let parsed = IniCstDocument::parse(original);
        assert!(!parsed.has_errors());
        assert_eq!(parsed.reconstruct(), original);
        assert_eq!(parsed.detected_line_ending, "\r\n");

        let mut patches = BTreeMap::new();
        patches.insert("memory_limit".into(), "512M".into());
        patches.insert("upload_max_filesize".into(), "64M".into());
        patches.insert("post_max_size".into(), "64M".into());
        patches.insert("max_execution_time".into(), "120".into());

        let outcome = patch_ini_directives(original, &patches).unwrap();
        assert!(!outcome.raw_only);
        assert!(outcome.diagnostics.is_empty());
        assert_eq!(outcome.updated_keys.len(), 4);
        assert!(outcome.inserted_keys.is_empty());

        let expected = "; Leading PHP documentation comment\r\n\
# Hash style note preserved verbatim\r\n\
\r\n\
[PHP]\r\n\
engine = On\r\n\
; Memory budget for local Laravel apps\r\n\
memory_limit = 512M   ; inline memory note\r\n\
upload_max_filesize = 64M ; default commented upload cap\r\n\
post_max_size = 64M ; keep this inline comment\r\n\
max_execution_time = 120\r\n\
\r\n\
[Date]\r\n\
; Untouched section must stay byte-for-byte identical\r\n\
date.timezone = UTC\r\n";

        assert_eq!(outcome.content, expected);
        // Zero bare LF introduced
        assert!(!outcome.content.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn syntax_errors_set_raw_only_and_block_save_without_mutating_file_or_bak() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ini-err-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();
        let ini_path = dir.0.join("php.ini");
        let valid_initial = "[PHP]\r\nmemory_limit = 256M\r\n";
        fs::write(&ini_path, valid_initial).unwrap();

        let broken_cases = [
            "[PHP\r\nmemory_limit = 256M\r\n",
            "[PHP]\r\nerror_log = \"C:\\unclosed\\path\r\n",
            "[PHP]\r\nthis_directive_has_no_equals\r\n",
            "[PHP]\r\n= 128M\r\n",
            "[PHP]\r\nmemory_limit = not_a_valid_size\r\n",
            "[PHP]\r\nmax_execution_time = abc\r\n",
        ];

        for broken in broken_cases {
            let mut patches = BTreeMap::new();
            patches.insert("memory_limit".into(), "512M".into());

            let outcome = patch_ini_directives(broken, &patches).unwrap();
            assert!(
                outcome.raw_only,
                "Expected raw_only=true for broken INI:\n{broken}"
            );
            assert!(
                outcome
                    .diagnostics
                    .iter()
                    .any(|d| d.severity == DiagnosticSeverity::Error),
                "Expected error diagnostic for broken INI:\n{broken}"
            );
            assert_eq!(
                outcome.content, broken,
                "Broken INI must never be corrupted by patch_ini_directives"
            );

            let save_err =
                save_config_with_backup(&ini_path, broken, ConfigFormat::Ini).unwrap_err();
            assert_eq!(save_err.code, ErrorCode::ErrConfigSyntaxInvalid);
            assert_eq!(fs::read_to_string(&ini_path).unwrap(), valid_initial);
            assert!(!backup_path_for(&ini_path).exists());
        }
    }

    #[test]
    fn toggle_php_extension_in_ini_is_lossless_across_repeated_toggles() {
        let initial = "; PHP Extensions\r\n\
[PHP]\r\n\
;extension=mbstring ; multibyte support\r\n\
extension=curl\r\n\
;zend_extension=php_xdebug.dll ; on-demand debugger\r\n\
; Untouched footer comment\r\n";

        // Enable standard extension (bare stem matched via DLL name)
        let enabled_mb =
            toggle_php_extension_in_ini(initial, "php_mbstring.dll", false, true).unwrap();
        assert!(enabled_mb.contains("extension=mbstring ; multibyte support\r\n"));
        assert!(is_php_extension_enabled_in_ini(
            &enabled_mb,
            "php_mbstring.dll",
            false
        ));

        // Enable zend_extension
        let enabled_both =
            toggle_php_extension_in_ini(&enabled_mb, "php_xdebug.dll", true, true).unwrap();
        assert!(enabled_both.contains("zend_extension=php_xdebug.dll ; on-demand debugger\r\n"));
        assert!(is_php_extension_enabled_in_ini(
            &enabled_both,
            "php_xdebug.dll",
            true
        ));

        // Disable both again -> exact byte-for-byte match with initial!
        let disabled_xd =
            toggle_php_extension_in_ini(&enabled_both, "xdebug", true, false).unwrap();
        let disabled_both =
            toggle_php_extension_in_ini(&disabled_xd, "mbstring", false, false).unwrap();
        assert_eq!(disabled_both, initial);

        // Enabling a brand-new extension inserts cleanly with CRLF
        let with_redis =
            toggle_php_extension_in_ini(initial, "php_redis.dll", false, true).unwrap();
        assert!(with_redis.contains("extension=php_redis.dll\r\n"));
        assert!(with_redis.contains("; Untouched footer comment\r\n"));
        assert!(!with_redis.replace("\r\n", "").contains('\n'));
    }

    #[test]
    fn save_config_with_backup_and_revert_restores_exact_snapshot_and_line_diff() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-bak-test-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();
        let cfg = dir.0.join("php.ini");

        let v1 = "[PHP]\r\nmemory_limit = 256M\r\nmax_execution_time = 60\r\n";
        let v2 = "[PHP]\r\nmemory_limit = 512M\r\nmax_execution_time = 120\r\n";
        fs::write(&cfg, v1).unwrap();

        let saved = save_config_with_backup(&cfg, v2, ConfigFormat::Ini).unwrap();
        assert!(saved.backup_created);
        let bak = saved.backup_path.unwrap();
        assert_eq!(bak, backup_path_for(&cfg));
        assert_eq!(fs::read_to_string(&bak).unwrap(), v1);
        assert_eq!(fs::read_to_string(&cfg).unwrap(), v2);

        let reverted = revert_last_valid_config(&cfg).unwrap();
        assert_eq!(reverted.content, v1);
        assert_eq!(reverted.lines_changed, 2);
        assert_eq!(fs::read_to_string(&cfg).unwrap(), v1);
    }

    #[test]
    fn validates_nginx_apache_caddy_and_conf_syntax() {
        let valid_nginx =
            "worker_processes auto;\nhttp {\n    include \"C:/Sites/vhosts/*.conf\";\n}\n";
        assert!(validate_config_syntax(ConfigFormat::Nginx, valid_nginx).is_empty());

        let bad_nginx = "worker_processes auto\nhttp {\n    include \"C:/Sites/vhosts/*.conf\";\n";
        let nginx_diags = validate_config_syntax(ConfigFormat::Nginx, bad_nginx);
        assert!(nginx_diags.len() >= 2);

        let valid_apache = "Define SRVROOT \"C:/MyEnv/apache\"\n<VirtualHost *:80>\n    ServerName localhost\n</VirtualHost>\n";
        assert!(validate_config_syntax(ConfigFormat::Apache, valid_apache).is_empty());

        let bad_apache = "<VirtualHost *:80>\n    ServerName localhost\n</Directory>\n";
        assert!(!validate_config_syntax(ConfigFormat::Apache, bad_apache).is_empty());

        let valid_caddy = "{\n    http_port 80\n}\nlocalhost {\n    respond \"ok\"\n}\n";
        assert!(validate_config_syntax(ConfigFormat::Caddy, valid_caddy).is_empty());

        let bad_caddy = "{\n    http_port 80\n";
        assert!(!validate_config_syntax(ConfigFormat::Caddy, bad_caddy).is_empty());

        let valid_conf = "port 6379\nappendonly yes\n";
        assert!(validate_config_syntax(ConfigFormat::Conf, valid_conf).is_empty());

        let bad_conf = "port 99999\nrequirepass \"unclosed\n";
        assert_eq!(
            validate_config_syntax(ConfigFormat::Conf, bad_conf).len(),
            2
        );
    }

    #[test]
    fn missing_ini_keys_insert_under_section_preserving_line_endings_and_revert_requires_bak() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-ins-test-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();
        let cfg = dir.0.join("missing.ini");
        fs::write(&cfg, "[PHP]\nengine = On\n").unwrap();

        // Reverting without a .bak must fail with ErrConfigSyntaxInvalid
        let revert_err = revert_last_valid_config(&cfg).unwrap_err();
        assert_eq!(revert_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // Patching missing directives inserts under [PHP] using LF (not CRLF)
        let mut patches = BTreeMap::new();
        patches.insert("memory_limit".into(), "512M".into());
        patches.insert("upload_max_filesize".into(), "64M".into());
        let outcome = patch_ini_directives("[PHP]\nengine = On\n", &patches).unwrap();
        assert!(!outcome.raw_only);
        assert_eq!(outcome.inserted_keys.len(), 2);
        assert!(!outcome.content.contains("\r\n"));
        assert!(outcome.content.contains("memory_limit = 512M\n"));
        assert!(outcome.content.contains("upload_max_filesize = 64M\n"));
    }

    #[test]
    fn h1_rejects_section_injection_handles_case_colliding_keys_and_enforces_size_caps() {
        let ini = "[PHP]\r\nmemory_limit = 128M ; keep note\r\n";

        // 1. Section injection payloads rejected upfront even if no key needs insertion
        let mut simple_patch = BTreeMap::new();
        simple_patch.insert("memory_limit".into(), "256M".into());
        for bad_sec in [
            "PHP]\r\nauto_prepend_file=evil.php",
            "PHP]",
            "[PHP]",
            "PHP;evil",
            "PHP#evil",
            "PHP=evil",
            "",
            "   ",
            &"A".repeat(MAX_SECTION_NAME_BYTES + 1),
        ] {
            let err =
                patch_ini_directives_with_section(ini, &simple_patch, Some(bad_sec)).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for section '{bad_sec}'"
            );
        }

        // 2. Unquoted `;` and oversized keys/values rejected
        let mut semi_patch = BTreeMap::new();
        semi_patch.insert("memory_limit".into(), "512M ; injected".into());
        assert_eq!(
            patch_ini_directives(ini, &semi_patch).unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        let mut quoted_semi = BTreeMap::new();
        quoted_semi.insert("include_path".into(), "\".;C:/php/pear\"".into());
        assert!(patch_ini_directives(ini, &quoted_semi).is_ok());

        let mut long_key = BTreeMap::new();
        long_key.insert("a".repeat(MAX_PATCH_KEY_BYTES + 1), "1".into());
        assert_eq!(
            patch_ini_directives(ini, &long_key).unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        let mut long_val = BTreeMap::new();
        long_val.insert("custom_key".into(), "x".repeat(MAX_PATCH_VALUE_BYTES + 1));
        assert_eq!(
            patch_ini_directives(ini, &long_val).unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        // 3. Case-colliding duplicate keys (`memory_limit` + `MEMORY_LIMIT`) must NEVER panic
        let mut colliding = BTreeMap::new();
        colliding.insert("MEMORY_LIMIT".into(), "256M".into());
        colliding.insert("memory_limit".into(), "512M".into());
        let outcome = patch_ini_directives(ini, &colliding).unwrap();
        assert!(!outcome.raw_only);
        assert!(outcome.diagnostics.is_empty());
        assert_eq!(outcome.updated_keys.len(), 1);
        assert!(outcome
            .content
            .contains("memory_limit = 512M ; keep note\r\n"));

        // 4. `raw_only` reflects post_diagnostics (not hardcoded false)
        let mut bad_val_patch = BTreeMap::new();
        bad_val_patch.insert("memory_limit".into(), "definitely_not_a_size".into());
        let bad_outcome = patch_ini_directives(ini, &bad_val_patch).unwrap();
        assert!(bad_outcome.raw_only);
        assert!(bad_outcome
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Error));

        // 5. Post-patch size cap (> 2 MiB) rejected cleanly
        let pad_len = MAX_CONFIG_RAW_BYTES - 32;
        let near_cap_ini = format!("[PHP]\n; {}\nmemory_limit = 1M\n", "x".repeat(pad_len));
        assert!(near_cap_ini.len() <= MAX_CONFIG_RAW_BYTES);
        let mut overflow_patch = BTreeMap::new();
        overflow_patch.insert("extra_directive".into(), "y".repeat(256));
        let cap_err = patch_ini_directives(&near_cap_ini, &overflow_patch).unwrap_err();
        assert_eq!(cap_err.code, ErrorCode::ErrConfigSyntaxInvalid);
    }

    #[test]
    fn m3_toggle_php_extension_rejects_traversal_unc_reserved_and_injection_dll_names() {
        let ini = "[PHP]\r\nextension=curl\r\n";
        let too_long = format!("php_{}.dll", "a".repeat(60));
        let malicious_names = [
            r"\\attacker\share\evil.dll",
            "../evil.dll",
            r"..\evil.dll",
            "ext/php_x.dll",
            "CON.dll",
            "PRN",
            "AUX.dll",
            "NUL.dll",
            "COM1.dll",
            "LPT9.dll",
            "php_x.dll;evil",
            "php_x.dll#evil",
            "php_x.dll:ads",
            "\"php_x.dll\"",
            "php_x.dll\r\nauto_prepend_file=pwn.php",
            ".hidden.dll",
            "php_x.dll.",
            "php_x.dll ",
            " php_x.dll",
            "php x.dll",
            "",
            &too_long,
        ];

        for bad in malicious_names {
            let err = toggle_php_extension_in_ini(ini, bad, false, true).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for malicious dll_name '{bad}'"
            );
        }
    }

    #[test]
    fn l2_save_never_seeds_invalid_bak_and_revert_enforces_size_and_nul_guards() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-l2-bak-{}", new_uuid_v4())));
        fs::create_dir_all(&dir.0).unwrap();
        let cfg = dir.0.join("php.ini");
        let bak = backup_path_for(&cfg);

        // Seed broken existing config with NO pre-existing `.bak`
        fs::write(&cfg, "[PHP\r\nmemory_limit = broken\r\n").unwrap();
        let valid_v2 = "[PHP]\r\nmemory_limit = 512M\r\n";
        let saved = save_config_with_backup(&cfg, valid_v2, ConfigFormat::Ini).unwrap();
        assert!(!saved.backup_created);
        assert!(saved.backup_path.is_none());
        assert!(
            !bak.exists(),
            "save_config_with_backup must never seed .bak with an invalid existing config"
        );

        // Interior NUL byte in `.bak` rejected by revert_last_valid_config
        fs::write(&bak, b"[PHP]\nmemory_limit = 256M\0\n").unwrap();
        let nul_err = revert_last_valid_config(&cfg).unwrap_err();
        assert_eq!(nul_err.code, ErrorCode::ErrConfigSyntaxInvalid);

        // Oversized `.bak` (> 2 MiB) rejected by revert_last_valid_config
        let huge = vec![b'a'; MAX_CONFIG_RAW_BYTES + 1];
        fs::write(&bak, huge).unwrap();
        let size_err = revert_last_valid_config(&cfg).unwrap_err();
        assert_eq!(size_err.code, ErrorCode::ErrConfigSyntaxInvalid);
    }
}
