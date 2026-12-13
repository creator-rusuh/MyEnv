use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::paths::{validate_config_path_safe, validate_local_path_no_reparse};
use crate::{new_uuid_v4, utc_now_rfc3339};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Embedded PowerShell 5.1 / 7+ CLI auto-switch hook template (`resources/templates/shell/myenv-hook.ps1`).
pub const DEFAULT_POWERSHELL_HOOK_TEMPLATE: &str =
    include_str!("../../../resources/templates/shell/myenv-hook.ps1");

/// Embedded Windows Git Bash CLI auto-switch hook template (`resources/templates/shell/myenv-hook.sh`).
pub const DEFAULT_GIT_BASH_HOOK_TEMPLATE: &str =
    include_str!("../../../resources/templates/shell/myenv-hook.sh");

pub const SHELL_HOOK_BEGIN_MARKER: &str = "# BEGIN MYENV CLI HOOK";
pub const SHELL_HOOK_END_MARKER: &str = "# END MYENV CLI HOOK";
pub const ALLOWLIST_FILENAME: &str = ".myenv-allowlist.json";
pub const PROJECT_MYENV_FILENAME: &str = ".myenv";
pub const PS_POLICY_PREVIEW_CMD: &str = "Set-ExecutionPolicy RemoteSigned -Scope CurrentUser";

/// Project-local `.myenv` JSON manifest (`ARCHITECTURE.md §6.3`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MyEnvProjectFile {
    pub allow: bool,
    pub env: BTreeMap<String, String>,
    pub vars: BTreeMap<String, String>,
}

/// Internal persisted record inside `<DataDir>\.myenv-allowlist.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedAllowlistRecord {
    path: String,
    added_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedAllowlistFile {
    schema_version: u32,
    entries: Vec<PersistedAllowlistRecord>,
}

impl Default for PersistedAllowlistFile {
    fn default() -> Self {
        Self {
            schema_version: 1,
            entries: Vec::new(),
        }
    }
}

/// Frozen Phase 3 IPC DTO matching `MyEnvAllowlistEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MyEnvAllowlistEntry {
    pub path: String,
    pub added_at: String,
    pub has_myenv_file: bool,
    pub detected_env: BTreeMap<String, String>,
}

/// Frozen Phase 3 IPC enum matching `ShellKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellKind {
    Powershell5,
    Powershell7,
    GitBash,
}

impl ShellKind {
    pub const ALL: [ShellKind; 3] = [Self::Powershell5, Self::Powershell7, Self::GitBash];

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Powershell5 => "Windows PowerShell 5.1",
            Self::Powershell7 => "PowerShell 7+",
            Self::GitBash => "Git Bash (MSYS2)",
        }
    }
}

/// Frozen Phase 3 IPC DTO matching `ShellHookStatus`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellHookStatus {
    pub shell: ShellKind,
    pub display_name: String,
    pub profile_path: String,
    pub installed: bool,
    pub available: bool,
    pub execution_policy: Option<String>,
    pub requires_policy_consent: bool,
    pub policy_preview_command: Option<String>,
    pub hook_snippet_preview: String,
}

/// Frozen Phase 3 IPC enum matching `WindowsPathEntry.scope`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathEntryScope {
    User,
    System,
}

/// Frozen Phase 3 IPC DTO matching `WindowsPathEntry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsPathEntry {
    pub index: usize,
    pub raw_path: String,
    pub scope: PathEntryScope,
    pub exists_on_disk: bool,
    pub is_duplicate: bool,
    pub is_myenv_managed: bool,
}

/// Frozen Phase 3 IPC DTO matching `WindowsPathSnapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowsPathSnapshot {
    pub user_entries: Vec<WindowsPathEntry>,
    pub system_entries: Vec<WindowsPathEntry>,
    pub previous_user_path_raw: String,
    pub stale_count: usize,
    pub duplicate_count: usize,
}

/// Frozen Phase 3 IPC enum matching `DevToolchainSummary.id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DevToolchainId {
    Composer,
    Pie,
    Xdebug,
    GitGh,
}

/// Frozen Phase 3 IPC DTO matching `DevToolchainSummary`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevToolchainSummary {
    pub id: DevToolchainId,
    pub name: String,
    pub installed: bool,
    pub version: Option<String>,
    pub binary_path: Option<String>,
    pub enabled: bool,
    pub note: String,
}

// ---------------------------------------------------------------------------
// 1. `.myenv` Parser & Allowlist Manager (`<DataDir>\.myenv-allowlist.json`)
// ---------------------------------------------------------------------------

/// Parses and validates a project `.myenv` JSON file inside `project_dir`.
/// Returns `Ok(None)` when `.myenv` does not exist.
pub fn parse_myenv_file(project_dir: &Path) -> MyEnvResult<Option<MyEnvProjectFile>> {
    validate_local_path_no_reparse(project_dir)?;
    let file_path = project_dir.join(PROJECT_MYENV_FILENAME);
    if !file_path.exists() {
        return Ok(None);
    }
    validate_local_path_no_reparse(&file_path)?;
    let raw = fs::read_to_string(&file_path)
        .map_err(|e| MyEnvError::from_io(format!("Failed reading {}", file_path.display()), e))?;
    let parsed: MyEnvProjectFile = serde_json::from_str(&raw)?;
    validate_myenv_project_file(&parsed)?;
    Ok(Some(parsed))
}

/// Security-sensitive environment variable names blocked from `.myenv` `vars` (case-insensitive).
pub const DENIED_MYENV_VAR_KEYS: &[&str] = &[
    "PATH",
    "PATHEXT",
    "COMSPEC",
    "PSMODULEPATH",
    "SYSTEMROOT",
    "WINDIR",
    "NODE_OPTIONS",
    "NODE_EXTRA_CA_CERTS",
    "GIT_SSH_COMMAND",
    "GIT_EDITOR",
    "GIT_EXTERNAL_DIFF",
    "GIT_CONFIG_PARAMETERS",
    "GIT_EXEC_PATH",
    "PHPRC",
    "PHP_INI_SCAN_DIR",
    "PYTHONSTARTUP",
    "PYTHONPATH",
    "RUSTC_WRAPPER",
    "CARGO_BUILD_RUSTC_WRAPPER",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "DYLD_INSERT_LIBRARIES",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "CURL_CA_BUNDLE",
];

/// Returns `true` when `key` matches any blocked security-sensitive environment variable name
/// (ASCII case-insensitive).
pub fn is_denied_myenv_var_key(key: &str) -> bool {
    DENIED_MYENV_VAR_KEYS
        .iter()
        .any(|denied| key.eq_ignore_ascii_case(denied))
}

fn validate_myenv_project_file(doc: &MyEnvProjectFile) -> MyEnvResult<()> {
    for (tool, ver) in &doc.env {
        if tool.is_empty()
            || tool.len() > 64
            || tool != tool.trim()
            || !tool
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid tool identifier '{tool}' in .myenv"),
            ));
        }
        let ver_bytes = ver.as_bytes();
        if ver_bytes.is_empty()
            || ver_bytes.len() > 64
            || ver != ver.trim()
            || !ver_bytes[0].is_ascii_alphanumeric()
            || ver.contains("..")
            || !ver_bytes
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid version '{ver}' for tool '{tool}' in .myenv"),
            ));
        }
    }

    for (k, v) in &doc.vars {
        let bytes = k.as_bytes();
        if bytes.is_empty()
            || bytes.len() > 128
            || !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
            || !bytes[1..]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Invalid environment variable name '{k}' in .myenv"),
            ));
        }
        if is_denied_myenv_var_key(k) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "Environment variable '{k}' is blocked from .myenv vars for security reasons"
                ),
            ));
        }
        if v.contains('\0') || v.contains('\r') || v.contains('\n') {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Environment variable '{k}' in .myenv contains forbidden control chars"),
            ));
        }
    }

    Ok(())
}

fn normalize_path_key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase()
}

fn load_allowlist_raw(data_dir: &Path) -> MyEnvResult<PersistedAllowlistFile> {
    let path = data_dir.join(ALLOWLIST_FILENAME);
    if !path.exists() {
        return Ok(PersistedAllowlistFile::default());
    }
    validate_local_path_no_reparse(&path)?;
    let raw = fs::read_to_string(&path)
        .map_err(|e| MyEnvError::from_io(format!("Failed reading {}", path.display()), e))?;
    let parsed: PersistedAllowlistFile = serde_json::from_str(&raw)?;
    Ok(parsed)
}

fn save_allowlist_atomic(data_dir: &Path, doc: &PersistedAllowlistFile) -> MyEnvResult<()> {
    let path = data_dir.join(ALLOWLIST_FILENAME);
    validate_local_path_no_reparse(&path)?;
    fs::create_dir_all(data_dir)?;

    let serialized = serde_json::to_string_pretty(doc)?;
    let tmp_path = data_dir.join(format!(".{ALLOWLIST_FILENAME}.{}.tmp", new_uuid_v4()));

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
            format!("Failed writing temp allowlist {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, &path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed replacing allowlist {}", path.display()),
            err,
        ));
    }
    Ok(())
}

fn enrich_allowlist_record(rec: &PersistedAllowlistRecord) -> MyEnvAllowlistEntry {
    let dir_path = Path::new(&rec.path);
    let parsed = parse_myenv_file(dir_path).ok().flatten();
    let has_myenv_file = parsed.is_some();
    let detected_env = parsed.map(|p| p.env).unwrap_or_default();

    MyEnvAllowlistEntry {
        path: rec.path.clone(),
        added_at: rec.added_at.clone(),
        has_myenv_file,
        detected_env,
    }
}

/// Lists all allowlisted project directories enriched with live `.myenv` runtime mappings.
pub fn list_allowlist(data_dir: &Path) -> MyEnvResult<Vec<MyEnvAllowlistEntry>> {
    let doc = load_allowlist_raw(data_dir)?;
    Ok(doc.entries.iter().map(enrich_allowlist_record).collect())
}

fn validate_trustable_project_dir(directory: &Path) -> MyEnvResult<()> {
    // Reject drive roots (e.g. `C:\`, `D:\`, `/`) so trusting a root never auto-trusts an entire volume.
    if directory.parent().is_none() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Drive or filesystem root '{}' cannot be added to the .myenv allowlist",
                directory.display()
            ),
        ));
    }

    let norm_target = normalize_path_key(directory);

    // Reject Windows system roots and any directory inside them.
    let mut blocked_subtrees: Vec<String> = vec![
        normalize_path_key(Path::new(r"C:\Windows")),
        normalize_path_key(Path::new(r"C:\Program Files")),
        normalize_path_key(Path::new(r"C:\Program Files (x86)")),
    ];
    for env_var in ["SystemRoot", "WINDIR", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(val) = std::env::var(env_var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                blocked_subtrees.push(normalize_path_key(Path::new(trimmed)));
            }
        }
    }

    for blocked in &blocked_subtrees {
        if !blocked.is_empty()
            && (norm_target == *blocked || norm_target.starts_with(&format!("{blocked}\\")))
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrPathOutsideAllowlist,
                format!(
                    "Windows system directory '{}' cannot be added to the .myenv allowlist",
                    directory.display()
                ),
            ));
        }
    }

    // Reject the exact user profile root (`%USERPROFILE%` / `%HOME%`), while still permitting
    // specific project subdirectories under it (e.g. `%USERPROFILE%\Sites\shop`).
    for profile_var in ["USERPROFILE", "HOME"] {
        if let Ok(val) = std::env::var(profile_var) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && norm_target == normalize_path_key(Path::new(trimmed)) {
                return Err(MyEnvError::new(
                    ErrorCode::ErrPathOutsideAllowlist,
                    format!(
                        "User profile root '{}' cannot be added to the .myenv allowlist; select a specific project directory instead",
                        directory.display()
                    ),
                ));
            }
        }
    }

    Ok(())
}

/// Adds `directory` to `<DataDir>\.myenv-allowlist.json` after verifying it is an existing
/// absolute local directory free of symlinks/reparse points and not a drive/system/profile root.
pub fn trust_project_dir(data_dir: &Path, directory: &Path) -> MyEnvResult<MyEnvAllowlistEntry> {
    validate_local_path_no_reparse(directory)?;
    validate_trustable_project_dir(directory)?;
    if !directory.is_dir() {
        return Err(MyEnvError::new(
            ErrorCode::ErrPathOutsideAllowlist,
            format!(
                "Project directory '{}' does not exist or is not a directory",
                directory.display()
            ),
        ));
    }

    let mut doc = load_allowlist_raw(data_dir)?;
    let target_key = normalize_path_key(directory);

    if let Some(existing) = doc
        .entries
        .iter()
        .find(|e| normalize_path_key(Path::new(&e.path)) == target_key)
    {
        return Ok(enrich_allowlist_record(existing));
    }

    let rec = PersistedAllowlistRecord {
        path: directory.to_string_lossy().into_owned(),
        added_at: utc_now_rfc3339(),
    };
    doc.entries.push(rec.clone());
    save_allowlist_atomic(data_dir, &doc)?;

    Ok(enrich_allowlist_record(&rec))
}

/// Removes `directory` from `<DataDir>\.myenv-allowlist.json`. Returns `true` if removed.
pub fn remove_allowlist_dir(data_dir: &Path, directory: &Path) -> MyEnvResult<bool> {
    let mut doc = load_allowlist_raw(data_dir)?;
    let target_key = normalize_path_key(directory);
    let before = doc.entries.len();
    doc.entries
        .retain(|e| normalize_path_key(Path::new(&e.path)) != target_key);
    let removed = doc.entries.len() < before;
    if removed {
        save_allowlist_atomic(data_dir, &doc)?;
    }
    Ok(removed)
}

/// Returns `true` if `directory` (or any parent directory) is explicitly listed in
/// `<DataDir>\.myenv-allowlist.json` and passes reparse validation.
pub fn is_project_dir_allowed(data_dir: &Path, directory: &Path) -> MyEnvResult<bool> {
    validate_local_path_no_reparse(directory)?;
    let doc = load_allowlist_raw(data_dir)?;
    let cur_key = normalize_path_key(directory);
    Ok(doc.entries.iter().any(|entry| {
        let allowed_key = normalize_path_key(Path::new(&entry.path));
        !allowed_key.is_empty()
            && (cur_key == allowed_key || cur_key.starts_with(&format!("{allowed_key}\\")))
    }))
}

// ---------------------------------------------------------------------------
// 2. Shell Hook Templates & Marker-Guarded Profile Installer/Uninstaller
// ---------------------------------------------------------------------------

/// Pure-Rust RFC 4648 standard Base64 encoder (zero external crate dependency).
fn base64_encode_standard(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Renders the hook script body for `shell` with `data_dir` safely substituted and escaped.
/// For PowerShell, `data_dir` is Base64-encoded so neither ASCII nor Unicode curly quotes
/// (`\u{2018}`..`\u{201B}`) can break out of the string literal.
pub fn render_shell_hook_snippet(shell: ShellKind, data_dir: &Path) -> MyEnvResult<String> {
    validate_config_path_safe(data_dir)?;
    let raw_dir = data_dir.to_string_lossy();
    let snippet = match shell {
        ShellKind::Powershell5 | ShellKind::Powershell7 => {
            let encoded = base64_encode_standard(raw_dir.as_bytes());
            DEFAULT_POWERSHELL_HOOK_TEMPLATE.replace("{{MYENV_DATA_DIR_B64}}", &encoded)
        }
        ShellKind::GitBash => {
            let escaped = raw_dir.replace('\'', "'\\''");
            DEFAULT_GIT_BASH_HOOK_TEMPLATE.replace("{{MYENV_DATA_DIR}}", &escaped)
        }
    };
    Ok(snippet)
}

/// Checks whether a shell profile file contains a complete MyEnv CLI hook marker block.
pub fn has_shell_hook_installed(profile_content: &str) -> bool {
    let mut saw_begin = false;
    for line in profile_content.lines() {
        let trimmed = line.trim();
        if trimmed == SHELL_HOOK_BEGIN_MARKER {
            saw_begin = true;
        } else if trimmed == SHELL_HOOK_END_MARKER && saw_begin {
            return true;
        }
    }
    false
}

fn detect_profile_eol(content: &str, shell: ShellKind) -> &'static str {
    if content.contains("\r\n") {
        "\r\n"
    } else if content.contains('\n') || shell == ShellKind::GitBash || !cfg!(windows) {
        "\n"
    } else {
        "\r\n"
    }
}

/// Replaces or appends the `# BEGIN MYENV CLI HOOK` ... `# END MYENV CLI HOOK` block in a shell
/// profile while preserving every non-managed user line, comment, blank line, BOM, and EOL style.
pub fn render_profile_with_hook(
    existing_content: &str,
    shell: ShellKind,
    hook_body: &str,
) -> MyEnvResult<String> {
    let (has_bom, body) = match existing_content.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, existing_content),
    };
    let eol = detect_profile_eol(body, shell);

    let mut out_lines: Vec<String> = Vec::new();
    let mut in_hook = false;
    let mut replaced = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed == SHELL_HOOK_BEGIN_MARKER {
            if in_hook {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Nested '# BEGIN MYENV CLI HOOK' marker detected in shell profile",
                ));
            }
            in_hook = true;
            if !replaced {
                replaced = true;
                push_hook_block(&mut out_lines, hook_body);
            }
            continue;
        }
        if trimmed == SHELL_HOOK_END_MARKER {
            if !in_hook {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Unexpected '# END MYENV CLI HOOK' marker without matching begin marker",
                ));
            }
            in_hook = false;
            continue;
        }
        if !in_hook {
            out_lines.push(line.to_string());
        }
    }

    if in_hook {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Unclosed '# BEGIN MYENV CLI HOOK' marker detected in shell profile",
        ));
    }

    if !replaced {
        if !out_lines.is_empty() && !out_lines.last().map(|l| l.is_empty()).unwrap_or(false) {
            out_lines.push(String::new());
        }
        push_hook_block(&mut out_lines, hook_body);
    }

    let mut rendered = String::new();
    if has_bom {
        rendered.push('\u{feff}');
    }
    if !out_lines.is_empty() {
        rendered.push_str(&out_lines.join(eol));
        rendered.push_str(eol);
    }
    Ok(rendered)
}

/// Removes the `# BEGIN MYENV CLI HOOK` ... `# END MYENV CLI HOOK` block from a shell profile
/// while leaving every user line intact.
pub fn remove_hook_from_profile(existing_content: &str, shell: ShellKind) -> MyEnvResult<String> {
    let (has_bom, body) = match existing_content.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, existing_content),
    };
    let eol = detect_profile_eol(body, shell);

    let mut out_lines: Vec<String> = Vec::new();
    let mut in_hook = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed == SHELL_HOOK_BEGIN_MARKER {
            if in_hook {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Nested '# BEGIN MYENV CLI HOOK' marker detected in shell profile",
                ));
            }
            in_hook = true;
            continue;
        }
        if trimmed == SHELL_HOOK_END_MARKER {
            if !in_hook {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Unexpected '# END MYENV CLI HOOK' marker without matching begin marker",
                ));
            }
            in_hook = false;
            continue;
        }
        if !in_hook {
            out_lines.push(line.to_string());
        }
    }

    if in_hook {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Unclosed '# BEGIN MYENV CLI HOOK' marker detected in shell profile",
        ));
    }

    // Remove trailing empty line left behind only if we stripped a hook at EOF.
    while out_lines.last().map(|l| l.is_empty()).unwrap_or(false)
        && body.contains(SHELL_HOOK_BEGIN_MARKER)
    {
        out_lines.pop();
    }

    let mut rendered = String::new();
    if has_bom {
        rendered.push('\u{feff}');
    }
    if !out_lines.is_empty() {
        rendered.push_str(&out_lines.join(eol));
        rendered.push_str(eol);
    }
    Ok(rendered)
}

fn push_hook_block(out: &mut Vec<String>, hook_body: &str) {
    out.push(SHELL_HOOK_BEGIN_MARKER.to_string());
    for line in hook_body.lines() {
        out.push(line.to_string());
    }
    out.push(SHELL_HOOK_END_MARKER.to_string());
}

/// Atomically installs the MyEnv CLI hook block into an explicit `profile_path` (used directly
/// by tests and by [`install_shell_hook`]).
pub fn install_shell_hook_at(
    profile_path: &Path,
    shell: ShellKind,
    data_dir: &Path,
) -> MyEnvResult<()> {
    validate_local_path_no_reparse(profile_path)?;
    let hook_body = render_shell_hook_snippet(shell, data_dir)?;
    let existing = if profile_path.is_file() {
        fs::read_to_string(profile_path).map_err(|e| {
            MyEnvError::from_io(
                format!("Failed reading shell profile {}", profile_path.display()),
                e,
            )
        })?
    } else {
        String::new()
    };
    let updated = render_profile_with_hook(&existing, shell, &hook_body)?;
    write_text_atomic(profile_path, &updated)
}

/// Atomically removes the MyEnv CLI hook block from an explicit `profile_path` while preserving
/// every user line intact.
pub fn uninstall_shell_hook_at(profile_path: &Path, shell: ShellKind) -> MyEnvResult<()> {
    validate_local_path_no_reparse(profile_path)?;
    if !profile_path.is_file() {
        return Ok(());
    }
    let existing = fs::read_to_string(profile_path).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed reading shell profile {}", profile_path.display()),
            e,
        )
    })?;
    let updated = remove_hook_from_profile(&existing, shell)?;
    write_text_atomic(profile_path, &updated)
}

fn write_text_atomic(path: &Path, content: &str) -> MyEnvResult<()> {
    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Profile path has no parent directory: {}", path.display()),
        )
    })?;
    fs::create_dir_all(parent)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("profile");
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
            format!("Failed writing temp profile {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed replacing profile {}", path.display()),
            err,
        ));
    }
    Ok(())
}

/// Resolves default Windows profile file path for `shell` under `%USERPROFILE%`.
pub fn default_shell_profile_path(shell: ShellKind) -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"));

    match shell {
        ShellKind::Powershell5 => home
            .join("Documents")
            .join("WindowsPowerShell")
            .join("Microsoft.PowerShell_profile.ps1"),
        ShellKind::Powershell7 => home
            .join("Documents")
            .join("PowerShell")
            .join("Microsoft.PowerShell_profile.ps1"),
        ShellKind::GitBash => home.join(".bashrc"),
    }
}

fn is_shell_binary_available(shell: ShellKind) -> bool {
    match shell {
        ShellKind::Powershell5 => {
            Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe").is_file()
                || find_on_path("powershell.exe").is_some()
        }
        ShellKind::Powershell7 => {
            Path::new(r"C:\Program Files\PowerShell\7\pwsh.exe").is_file()
                || find_on_path("pwsh.exe").is_some()
        }
        ShellKind::GitBash => {
            Path::new(r"C:\Program Files\Git\bin\bash.exe").is_file()
                || Path::new(r"C:\Program Files (x86)\Git\bin\bash.exe").is_file()
                || find_on_path("bash.exe").is_some()
        }
    }
}

fn find_on_path(binary_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Evaluates whether a PowerShell execution policy requires user consent before profile scripts run.
pub fn execution_policy_requires_consent(policy: &str) -> bool {
    matches!(
        policy.trim().to_ascii_lowercase().as_str(),
        "" | "restricted" | "allsigned" | "undefined" | "default"
    )
}

/// Inspects effective PowerShell execution policy via read-only Windows Registry lookup
/// (zero shell invocation, zero mutation).
pub fn inspect_powershell_execution_policy(shell: ShellKind) -> Option<String> {
    if shell == ShellKind::GitBash {
        return None;
    }
    win_reg::read_effective_ps_execution_policy()
}

/// Inspects status of PowerShell 5.1, PowerShell 7+, and Git Bash profile hooks.
pub fn inspect_shell_hooks(data_dir: &Path) -> MyEnvResult<Vec<ShellHookStatus>> {
    let mut statuses = Vec::with_capacity(ShellKind::ALL.len());
    for shell in ShellKind::ALL {
        let profile_path = default_shell_profile_path(shell);
        let installed = profile_path
            .is_file()
            .then(|| fs::read_to_string(&profile_path).ok())
            .flatten()
            .map(|c| has_shell_hook_installed(&c))
            .unwrap_or(false);
        let available = is_shell_binary_available(shell);
        let execution_policy = inspect_powershell_execution_policy(shell);
        let requires_policy_consent = execution_policy
            .as_deref()
            .map(execution_policy_requires_consent)
            .unwrap_or(false);
        let policy_preview_command = if requires_policy_consent {
            Some(PS_POLICY_PREVIEW_CMD.to_string())
        } else {
            None
        };
        let hook_snippet_preview = render_shell_hook_snippet(shell, data_dir)?;

        statuses.push(ShellHookStatus {
            shell,
            display_name: shell.display_name().to_string(),
            profile_path: profile_path.to_string_lossy().into_owned(),
            installed,
            available,
            execution_policy,
            requires_policy_consent,
            policy_preview_command,
            hook_snippet_preview,
        });
    }
    Ok(statuses)
}

/// Installs the marker-guarded CLI hook for `shell`.
/// Never mutates PowerShell `ExecutionPolicy` unless `approve_execution_policy == Some(true)`.
pub fn install_shell_hook(
    data_dir: &Path,
    shell: ShellKind,
    approve_execution_policy: Option<bool>,
) -> MyEnvResult<ShellHookStatus> {
    if matches!(shell, ShellKind::Powershell5 | ShellKind::Powershell7)
        && approve_execution_policy == Some(true)
    {
        if let Some(policy) = inspect_powershell_execution_policy(shell) {
            if execution_policy_requires_consent(&policy) {
                win_reg::set_current_user_ps_execution_policy("RemoteSigned")?;
            }
        }
    }

    let profile_path = default_shell_profile_path(shell);
    install_shell_hook_at(&profile_path, shell, data_dir)?;

    inspect_shell_hooks(data_dir)?
        .into_iter()
        .find(|s| s.shell == shell)
        .ok_or_else(|| MyEnvError::internal("Failed refreshing shell hook status after install"))
}

/// Uninstalls the marker-guarded CLI hook for `shell`, preserving all user lines.
pub fn uninstall_shell_hook(data_dir: &Path, shell: ShellKind) -> MyEnvResult<ShellHookStatus> {
    let profile_path = default_shell_profile_path(shell);
    uninstall_shell_hook_at(&profile_path, shell)?;

    inspect_shell_hooks(data_dir)?
        .into_iter()
        .find(|s| s.shell == shell)
        .ok_or_else(|| MyEnvError::internal("Failed refreshing shell hook status after uninstall"))
}

// ---------------------------------------------------------------------------
// 3. Windows Visual PATH Editor (`HKCU\Environment\Path` + `HKLM` read-only)
// ---------------------------------------------------------------------------

/// Expands `%VAR%` environment placeholders in a Windows PATH entry for disk-existence checks.
pub fn expand_windows_env_vars(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if !var_name.is_empty() {
                if let Ok(val) = std::env::var(var_name) {
                    out.push_str(&val);
                } else {
                    out.push('%');
                    out.push_str(var_name);
                    out.push('%');
                }
            } else {
                out.push_str("%%");
            }
            rest = &after_start[end + 1..];
        } else {
            out.push('%');
            rest = after_start;
            break;
        }
    }
    out.push_str(rest);
    out
}

/// Pure, testable parser producing a [`WindowsPathSnapshot`] with stale-directory detection,
/// case-insensitive duplicate detection, MyEnv-managed tagging, and `previousUserPathRaw` snapshot.
pub fn parse_windows_path_entries(
    user_raw: &str,
    system_raw: &str,
    data_dir: &Path,
) -> WindowsPathSnapshot {
    let data_dir_norm = normalize_path_key(data_dir);
    let mut seen_norm: HashSet<String> = HashSet::new();
    let mut stale_count = 0usize;
    let mut duplicate_count = 0usize;

    let mut parse_scope = |raw: &str, scope: PathEntryScope| -> Vec<WindowsPathEntry> {
        let mut entries = Vec::new();
        for segment in raw.split(';') {
            let trimmed = segment.trim();
            if trimmed.is_empty() {
                continue;
            }
            let expanded = expand_windows_env_vars(trimmed);
            let norm_key = normalize_path_key(Path::new(&expanded));
            let exists_on_disk = Path::new(&expanded).is_dir();
            let is_duplicate = !seen_norm.insert(norm_key.clone());
            let is_myenv_managed = !data_dir_norm.is_empty()
                && (norm_key == data_dir_norm
                    || norm_key.starts_with(&format!("{data_dir_norm}\\")));

            if !exists_on_disk {
                stale_count += 1;
            }
            if is_duplicate {
                duplicate_count += 1;
            }

            let idx = entries.len();
            entries.push(WindowsPathEntry {
                index: idx,
                raw_path: trimmed.to_string(),
                scope,
                exists_on_disk,
                is_duplicate,
                is_myenv_managed,
            });
        }
        entries
    };

    let user_entries = parse_scope(user_raw, PathEntryScope::User);
    let system_entries = parse_scope(system_raw, PathEntryScope::System);

    WindowsPathSnapshot {
        user_entries,
        system_entries,
        previous_user_path_raw: user_raw.to_string(),
        stale_count,
        duplicate_count,
    }
}

/// Validates and joins user PATH segments into a Windows `;`-delimited registry string.
pub fn validate_and_join_user_path(entries: &[String]) -> MyEnvResult<String> {
    let mut cleaned = Vec::with_capacity(entries.len());
    for entry in entries {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.contains('\0')
            || trimmed.contains('\r')
            || trimmed.contains('\n')
            || trimmed.contains(';')
        {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!(
                    "PATH entry '{trimmed}' contains forbidden separator or control characters"
                ),
            ));
        }
        cleaned.push(trimmed.to_string());
    }
    Ok(cleaned.join(";"))
}

/// Reads current Windows User (`HKCU\Environment\Path`) and System (`HKLM\...\Path`) PATH entries.
pub fn list_path_entries(data_dir: &Path) -> MyEnvResult<WindowsPathSnapshot> {
    let user_raw = win_reg::read_user_path()?;
    let system_raw = win_reg::read_system_path()?;
    Ok(parse_windows_path_entries(&user_raw, &system_raw, data_dir))
}

/// Atomically updates `HKCU\Environment\Path` via Win32 Registry API, broadcasts
/// `WM_SETTINGCHANGE` (`"Environment"`), and returns the updated snapshot carrying the
/// `previousUserPathRaw` value for 8-second Undo.
pub fn save_user_path(data_dir: &Path, entries: &[String]) -> MyEnvResult<WindowsPathSnapshot> {
    let previous_user_raw = win_reg::read_user_path()?;
    let joined = validate_and_join_user_path(entries)?;
    win_reg::write_user_path_and_broadcast(&joined)?;

    let system_raw = win_reg::read_system_path()?;
    let mut snapshot = parse_windows_path_entries(&joined, &system_raw, data_dir);
    snapshot.previous_user_path_raw = previous_user_raw;
    Ok(snapshot)
}

// ---------------------------------------------------------------------------
// 4. Developer Toolchains Summary (`composer`, `pie`, `xdebug`, `git_gh`)
// ---------------------------------------------------------------------------

/// Inspects managed developer companion toolchains under `<DataDir>`.
pub fn get_toolchains(data_dir: &Path) -> Vec<DevToolchainSummary> {
    let composer_path = find_first_existing_file(&[data_dir
        .join("tools")
        .join("composer")
        .join("composer.phar")])
    .or_else(|| find_file_in_php_versions(data_dir, "composer.phar"));

    let pie_path = find_first_existing_file(&[data_dir.join("tools").join("pie").join("pie.phar")])
        .or_else(|| find_file_in_php_versions(data_dir, "pie.phar"));

    let xdebug_dll = find_file_in_php_ext(data_dir, "php_xdebug.dll");
    let xdebug_enabled = xdebug_dll
        .as_ref()
        .and_then(|p| p.parent()?.parent())
        .map(|php_dir| {
            let ini = php_dir.join("php.ini");
            fs::read_to_string(ini)
                .map(|raw| {
                    raw.lines().any(|l| {
                        let t = l.trim();
                        !t.starts_with(';')
                            && !t.starts_with('#')
                            && t.to_ascii_lowercase().contains("xdebug")
                    })
                })
                .unwrap_or(false)
        })
        .unwrap_or(false);

    let portable_git = data_dir
        .join("tools")
        .join("git-gh")
        .join("cmd")
        .join("git.exe");
    let git_path = if portable_git.is_file() {
        Some(portable_git)
    } else {
        find_on_path("git.exe")
    };
    let is_portable_git = git_path
        .as_ref()
        .map(|p| normalize_path_key(p).starts_with(&normalize_path_key(data_dir)))
        .unwrap_or(false);

    vec![
        DevToolchainSummary {
            id: DevToolchainId::Composer,
            name: "Composer (PHP Package Manager)".to_string(),
            installed: composer_path.is_some(),
            version: composer_path.as_ref().map(|_| "2.x".to_string()),
            binary_path: composer_path.map(|p| p.to_string_lossy().into_owned()),
            enabled: true,
            note: "Managed composer.phar invoked directly via active PHP binary.".to_string(),
        },
        DevToolchainSummary {
            id: DevToolchainId::Pie,
            name: "PIE (PHP Installer for Extensions)".to_string(),
            installed: pie_path.is_some(),
            version: pie_path.as_ref().map(|_| "1.x".to_string()),
            binary_path: pie_path.map(|p| p.to_string_lossy().into_owned()),
            enabled: true,
            note: "Companion tool for installing Windows PHP extension DLLs.".to_string(),
        },
        DevToolchainSummary {
            id: DevToolchainId::Xdebug,
            name: "Xdebug On-Demand Pool (9600–9699)".to_string(),
            installed: xdebug_dll.is_some(),
            version: xdebug_dll.as_ref().map(|_| "3.x".to_string()),
            binary_path: xdebug_dll.map(|p| p.to_string_lossy().into_owned()),
            enabled: xdebug_enabled,
            note: "Trigger-activated debugging pool on dedicated ports 9600–9699.".to_string(),
        },
        DevToolchainSummary {
            id: DevToolchainId::GitGh,
            name: "Git & GitHub CLI (gh)".to_string(),
            installed: git_path.is_some(),
            version: None,
            binary_path: git_path.map(|p| p.to_string_lossy().into_owned()),
            enabled: true,
            note: if is_portable_git {
                "Using MyEnv portable Git under <DataDir>\\tools\\git-gh.".to_string()
            } else {
                "Falls back to system git.exe when portable MinGit is not installed.".to_string()
            },
        },
    ]
}

fn find_first_existing_file(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

fn find_file_in_php_versions(data_dir: &Path, filename: &str) -> Option<PathBuf> {
    let php_root = data_dir.join("services").join("php");
    let entries = fs::read_dir(php_root).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.path().join(filename);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn find_file_in_php_ext(data_dir: &Path, filename: &str) -> Option<PathBuf> {
    let php_root = data_dir.join("services").join("php");
    let entries = fs::read_dir(php_root).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.path().join("ext").join(filename);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// 5. Win32 Registry & WM_SETTINGCHANGE Broadcast Implementation
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win_reg {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, LPARAM, WPARAM};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_EXPAND_SZ,
        REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
    };

    struct RegKeyGuard(HKEY);
    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is an open HKEY owned by this guard.
                unsafe {
                    RegCloseKey(self.0);
                }
            }
        }
    }

    fn to_wide_nul(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn read_reg_string(root: HKEY, subkey: &str, value_name: &str) -> MyEnvResult<Option<String>> {
        let subkey_w = to_wide_nul(subkey);
        let value_w = to_wide_nul(value_name);
        let mut hkey: HKEY = ptr::null_mut();

        // SAFETY: Read-only registry open with valid NUL-terminated UTF-16 subkey.
        let open_rc = unsafe { RegOpenKeyExW(root, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
        if open_rc == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if open_rc != ERROR_SUCCESS {
            return Err(MyEnvError::internal(format!(
                "RegOpenKeyExW failed for '{subkey}' (Win32 error {open_rc})"
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let mut value_type: REG_VALUE_TYPE = 0;
        let mut byte_len: u32 = 0;
        // SAFETY: Size probe call with null data buffer.
        let probe_rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_w.as_ptr(),
                ptr::null(),
                &mut value_type,
                ptr::null_mut(),
                &mut byte_len,
            )
        };
        if probe_rc == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if probe_rc != ERROR_SUCCESS {
            return Err(MyEnvError::internal(format!(
                "RegQueryValueExW probe failed for '{subkey}\\{value_name}' (Win32 error {probe_rc})"
            )));
        }
        if byte_len == 0 {
            return Ok(Some(String::new()));
        }

        let u16_len = (byte_len as usize).div_ceil(2);
        let mut buf = vec![0u16; u16_len];
        let mut actual_bytes = (buf.len() * 2) as u32;
        // SAFETY: `buf` is sized to hold at least `byte_len` bytes.
        let read_rc = unsafe {
            RegQueryValueExW(
                hkey,
                value_w.as_ptr(),
                ptr::null(),
                &mut value_type,
                buf.as_mut_ptr().cast::<u8>(),
                &mut actual_bytes,
            )
        };
        if read_rc != ERROR_SUCCESS {
            return Err(MyEnvError::internal(format!(
                "RegQueryValueExW read failed for '{subkey}\\{value_name}' (Win32 error {read_rc})"
            )));
        }
        if value_type != REG_SZ && value_type != REG_EXPAND_SZ {
            return Ok(None);
        }

        let valid_units = (actual_bytes as usize) / 2;
        let slice = &buf[..valid_units.min(buf.len())];
        let nul_pos = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        Ok(Some(String::from_utf16_lossy(&slice[..nul_pos])))
    }

    pub fn read_user_path() -> MyEnvResult<String> {
        Ok(read_reg_string(HKEY_CURRENT_USER, "Environment", "Path")?.unwrap_or_default())
    }

    pub fn read_system_path() -> MyEnvResult<String> {
        Ok(read_reg_string(
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            "Path",
        )?
        .unwrap_or_default())
    }

    pub fn write_user_path_and_broadcast(new_path: &str) -> MyEnvResult<()> {
        let subkey_w = to_wide_nul("Environment");
        let value_w = to_wide_nul("Path");
        let data_w = to_wide_nul(new_path);

        let mut hkey: HKEY = ptr::null_mut();
        // SAFETY: Opens `HKCU\Environment` with write value permission.
        let open_rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            )
        };
        if open_rc != ERROR_SUCCESS {
            return Err(MyEnvError::internal(format!(
                "RegCreateKeyExW(HKCU\\Environment) failed (Win32 error {open_rc})"
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let byte_len = u32::try_from(data_w.len() * 2)
            .map_err(|_| MyEnvError::internal("PATH string exceeds Win32 u32 byte length"))?;

        // SAFETY: Writes NUL-terminated UTF-16 `REG_EXPAND_SZ` string to HKCU\Environment\Path.
        let set_rc = unsafe {
            RegSetValueExW(
                hkey,
                value_w.as_ptr(),
                0,
                REG_EXPAND_SZ,
                data_w.as_ptr().cast::<u8>(),
                byte_len,
            )
        };
        if set_rc != ERROR_SUCCESS {
            return Err(MyEnvError::internal(format!(
                "RegSetValueExW(HKCU\\Environment\\Path) failed (Win32 error {set_rc})"
            )));
        }

        // Notify Explorer & newly launched terminals of environment change.
        let env_wide = to_wide_nul("Environment");
        let mut msg_result: usize = 0;
        // SAFETY: Valid NUL-terminated UTF-16 `"Environment"` pointer with SMTO_ABORTIFHUNG timeout.
        unsafe {
            let _ = SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0 as WPARAM,
                env_wide.as_ptr() as LPARAM,
                SMTO_ABORTIFHUNG,
                5000,
                &mut msg_result,
            );
        }

        Ok(())
    }

    pub fn read_effective_ps_execution_policy() -> Option<String> {
        let probes: &[(HKEY, &str, &str)] = &[
            (
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\Policies\Microsoft\Windows\PowerShell",
                "ExecutionPolicy",
            ),
            (
                HKEY_CURRENT_USER,
                r"SOFTWARE\Policies\Microsoft\Windows\PowerShell",
                "ExecutionPolicy",
            ),
            (
                HKEY_CURRENT_USER,
                r"SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell",
                "ExecutionPolicy",
            ),
            (
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell",
                "ExecutionPolicy",
            ),
        ];

        for &(root, subkey, val_name) in probes {
            if let Ok(Some(val)) = read_reg_string(root, subkey, val_name) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
        Some("Restricted".to_string())
    }

    pub fn set_current_user_ps_execution_policy(policy: &str) -> MyEnvResult<()> {
        let subkey_w =
            to_wide_nul(r"SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell");
        let value_w = to_wide_nul("ExecutionPolicy");
        let data_w = to_wide_nul(policy);

        let mut hkey: HKEY = ptr::null_mut();
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                ptr::null(),
                &mut hkey,
                ptr::null_mut(),
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(MyEnvError::internal(format!(
                "Failed opening PowerShell ExecutionPolicy registry key (Win32 error {rc})"
            )));
        }
        let _guard = RegKeyGuard(hkey);

        let byte_len = u32::try_from(data_w.len() * 2)
            .map_err(|_| MyEnvError::internal("ExecutionPolicy string overflow"))?;
        let set_rc = unsafe {
            RegSetValueExW(
                hkey,
                value_w.as_ptr(),
                0,
                REG_SZ,
                data_w.as_ptr().cast::<u8>(),
                byte_len,
            )
        };
        if set_rc != ERROR_SUCCESS {
            return Err(MyEnvError::internal(format!(
                "Failed setting PowerShell ExecutionPolicy (Win32 error {set_rc})"
            )));
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod win_reg {
    use super::*;

    pub fn read_user_path() -> MyEnvResult<String> {
        Ok(std::env::var("PATH").unwrap_or_default())
    }

    pub fn read_system_path() -> MyEnvResult<String> {
        Ok(String::new())
    }

    pub fn write_user_path_and_broadcast(_new_path: &str) -> MyEnvResult<()> {
        Ok(())
    }

    pub fn read_effective_ps_execution_policy() -> Option<String> {
        Some("RemoteSigned".to_string())
    }

    pub fn set_current_user_ps_execution_policy(_policy: &str) -> MyEnvResult<()> {
        Ok(())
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
    fn myenv_allowlist_enforces_trust_and_parses_project_file() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-allowlist-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        let project_a = dir.0.join("Sites").join("shop");
        let project_b = dir.0.join("Sites").join("untrusted");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&project_a).unwrap();
        fs::create_dir_all(&project_b).unwrap();

        fs::write(
            project_a.join(".myenv"),
            r#"{"allow":true,"env":{"php":"8.4.5","node":"22.14.0"},"vars":{"APP_ENV":"local"}}"#,
        )
        .unwrap();

        assert!(!is_project_dir_allowed(&data_dir, &project_a).unwrap());
        assert!(!is_project_dir_allowed(&data_dir, &project_b).unwrap());

        let trusted = trust_project_dir(&data_dir, &project_a).unwrap();
        assert!(trusted.has_myenv_file);
        assert_eq!(
            trusted.detected_env.get("php").map(String::as_str),
            Some("8.4.5")
        );
        assert_eq!(
            trusted.detected_env.get("node").map(String::as_str),
            Some("22.14.0")
        );

        assert!(is_project_dir_allowed(&data_dir, &project_a).unwrap());
        assert!(is_project_dir_allowed(&data_dir, &project_a.join("subdir")).unwrap());
        assert!(!is_project_dir_allowed(&data_dir, &project_b).unwrap());

        // Reject relative / traversal path
        let bad_err = trust_project_dir(&data_dir, Path::new(r"..\escape")).unwrap_err();
        assert_eq!(bad_err.code, ErrorCode::ErrPathOutsideAllowlist);

        // Remove from allowlist
        assert!(remove_allowlist_dir(&data_dir, &project_a).unwrap());
        assert!(!is_project_dir_allowed(&data_dir, &project_a).unwrap());
        assert!(list_allowlist(&data_dir).unwrap().is_empty());
    }

    #[test]
    fn ps_and_git_bash_hook_install_and_uninstall_preserve_all_user_lines() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-hooks-{}", new_uuid_v4())));
        let data_dir = dir.0.join("MyEnv Data");
        fs::create_dir_all(&data_dir).unwrap();

        // 1. PowerShell profile
        let ps_profile = dir.0.join("Microsoft.PowerShell_profile.ps1");
        let ps_user = "# User PowerShell config\r\nSet-Alias ll Get-ChildItem\r\n";
        fs::write(&ps_profile, ps_user).unwrap();

        install_shell_hook_at(&ps_profile, ShellKind::Powershell7, &data_dir).unwrap();
        let installed_ps = fs::read_to_string(&ps_profile).unwrap();
        assert!(has_shell_hook_installed(&installed_ps));
        assert!(installed_ps.contains("Set-Alias ll Get-ChildItem"));
        assert!(installed_ps.contains("Invoke-MyEnvAutoSwitch"));
        assert!(installed_ps.contains(".myenv-allowlist.json"));

        // Re-install is idempotent (exactly one BEGIN marker)
        install_shell_hook_at(&ps_profile, ShellKind::Powershell7, &data_dir).unwrap();
        let reinstalled_ps = fs::read_to_string(&ps_profile).unwrap();
        assert_eq!(reinstalled_ps.matches(SHELL_HOOK_BEGIN_MARKER).count(), 1);

        uninstall_shell_hook_at(&ps_profile, ShellKind::Powershell7).unwrap();
        let uninstalled_ps = fs::read_to_string(&ps_profile).unwrap();
        assert!(!has_shell_hook_installed(&uninstalled_ps));
        assert!(uninstalled_ps.contains("# User PowerShell config"));
        assert!(uninstalled_ps.contains("Set-Alias ll Get-ChildItem"));

        // 2. Git Bash ~/.bashrc
        let bashrc = dir.0.join(".bashrc");
        let bash_user = "# User aliases\nalias gs='git status'\n";
        fs::write(&bashrc, bash_user).unwrap();

        install_shell_hook_at(&bashrc, ShellKind::GitBash, &data_dir).unwrap();
        let installed_bash = fs::read_to_string(&bashrc).unwrap();
        assert!(has_shell_hook_installed(&installed_bash));
        assert!(installed_bash.contains("alias gs='git status'"));
        assert!(installed_bash.contains("cygpath -u"));
        assert!(installed_bash.contains("_MYENV_ORIG_PATH"));
        assert!(installed_bash.contains("PROMPT_COMMAND"));

        uninstall_shell_hook_at(&bashrc, ShellKind::GitBash).unwrap();
        let uninstalled_bash = fs::read_to_string(&bashrc).unwrap();
        assert!(!has_shell_hook_installed(&uninstalled_bash));
        assert_eq!(uninstalled_bash, bash_user);
    }

    #[test]
    fn windows_path_parser_detects_stale_duplicates_and_myenv_managed_entries() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-path-{}", new_uuid_v4())));
        let data_dir = dir.0.join("MyEnv");
        let managed_env = data_dir.join("env");
        let existing_sys = dir.0.join("SystemBin");
        let missing_dir = dir.0.join("DoesNotExistAnymore");
        fs::create_dir_all(&managed_env).unwrap();
        fs::create_dir_all(&existing_sys).unwrap();

        let user_raw = format!(
            "{};{};{}\\;",
            managed_env.display(),
            missing_dir.display(),
            managed_env.display().to_string().to_ascii_uppercase()
        );
        let sys_raw = format!("{};{}", existing_sys.display(), existing_sys.display());

        let snapshot = parse_windows_path_entries(&user_raw, &sys_raw, &data_dir);
        assert_eq!(snapshot.previous_user_path_raw, user_raw);
        assert_eq!(snapshot.user_entries.len(), 3);
        assert_eq!(snapshot.system_entries.len(), 2);
        assert!(snapshot.user_entries[0].is_myenv_managed);
        assert!(snapshot.user_entries[0].exists_on_disk);
        assert!(!snapshot.user_entries[0].is_duplicate);

        assert!(!snapshot.user_entries[1].exists_on_disk); // stale
        assert!(snapshot.user_entries[2].is_duplicate); // case-insensitive trailing-slash dup
        assert!(snapshot.system_entries[1].is_duplicate);
        assert_eq!(snapshot.stale_count, 1);
        assert_eq!(snapshot.duplicate_count, 2);

        // Policy consent preview rule
        assert!(execution_policy_requires_consent("Restricted"));
        assert!(!execution_policy_requires_consent("RemoteSigned"));
        assert!(!execution_policy_requires_consent("Bypass"));
    }

    #[test]
    fn p0_1_p1_2_p3_1_blocks_dangerous_vars_encodes_curly_quotes_base64_and_rejects_roots() {
        let dir = TempDirGuard(env::temp_dir().join(format!("myenv-env-sec-{}", new_uuid_v4())));
        let data_dir = dir.0.join("DataDir");
        let project = dir.0.join("Sites").join("secure-app");
        fs::create_dir_all(&data_dir).unwrap();
        fs::create_dir_all(&project).unwrap();

        // 1. P0-1: Dangerous vars keys MUST be blocked case-insensitively in validate_myenv_project_file
        for bad_key in [
            "PATH",
            "path",
            "NODE_OPTIONS",
            "node_options",
            "GIT_SSH_COMMAND",
            "PHPRC",
            "COMSPEC",
            "LD_PRELOAD",
            "HTTPS_PROXY",
            "RUSTC_WRAPPER",
        ] {
            let content = format!(
                r#"{{"allow":true,"env":{{"php":"8.4.5"}},"vars":{{"{bad_key}":"evil"}}}}"#
            );
            fs::write(project.join(".myenv"), content).unwrap();
            let err = parse_myenv_file(&project).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected dangerous .myenv var '{bad_key}' to be blocked"
            );
        }

        // Invalid tool / traversal version rejected
        fs::write(
            project.join(".myenv"),
            r#"{"allow":true,"env":{"php":"../evil"},"vars":{"APP_ENV":"local"}}"#,
        )
        .unwrap();
        assert_eq!(
            parse_myenv_file(&project).unwrap_err().code,
            ErrorCode::ErrConfigSyntaxInvalid
        );

        // Safe vars succeed
        fs::write(
            project.join(".myenv"),
            r#"{"allow":true,"env":{"php":"8.4.5"},"vars":{"APP_ENV":"local","MY_FLAG":"1"}}"#,
        )
        .unwrap();
        let ok = parse_myenv_file(&project).unwrap().unwrap();
        assert_eq!(ok.vars.get("APP_ENV").map(String::as_str), Some("local"));

        // 2. P1-2: Unicode curly quotes in DataDir encoded cleanly via Base64 in PowerShell hook
        let tricky_dir = dir.0.join("O\u{2019}Connor\u{2018}s Data");
        let ps_snippet = render_shell_hook_snippet(ShellKind::Powershell7, &tricky_dir).unwrap();
        assert!(ps_snippet.contains("FromBase64String('"));
        assert!(!ps_snippet.contains('\u{2019}'));
        assert!(!ps_snippet.contains('\u{2018}'));
        assert!(!ps_snippet.contains("{{MYENV_DATA_DIR_B64}}"));
        let expected_b64 = base64_encode_standard(tricky_dir.to_string_lossy().as_bytes());
        assert!(ps_snippet.contains(&format!("FromBase64String('{expected_b64}')")));
        // P0-1 hardened PS hook checks present
        assert!(ps_snippet.contains("-LiteralPath"));
        assert!(ps_snippet.contains("ReparsePoint"));
        assert!(ps_snippet.contains("NODE_OPTIONS"));
        assert!(ps_snippet.contains("GIT_SSH_COMMAND"));
        assert!(ps_snippet.contains("PHPRC"));

        // P2-2 hardened Git Bash hook checks present
        let bash_snippet = render_shell_hook_snippet(ShellKind::GitBash, &data_dir).unwrap();
        assert!(bash_snippet.contains("_myenv_resolve_safe_dir"));
        assert!(bash_snippet.contains("_myenv_parse_project_env"));
        assert!(bash_snippet.contains("cd -P"));

        // 3. P3-1: Drive root, Windows system dirs, and %USERPROFILE% rejected by trust_project_dir
        #[cfg(windows)]
        {
            for forbidden in [
                r"C:\",
                r"C:\Windows",
                r"C:\Windows\System32",
                r"C:\Program Files",
                r"C:\Program Files (x86)",
            ] {
                let err = trust_project_dir(&data_dir, Path::new(forbidden)).unwrap_err();
                assert_eq!(
                    err.code,
                    ErrorCode::ErrPathOutsideAllowlist,
                    "Expected '{forbidden}' to be rejected by trust_project_dir"
                );
            }
            if let Ok(profile) = std::env::var("USERPROFILE") {
                if !profile.trim().is_empty() {
                    let err = trust_project_dir(&data_dir, Path::new(&profile)).unwrap_err();
                    assert_eq!(err.code, ErrorCode::ErrPathOutsideAllowlist);
                }
            }
        }
    }
}
