use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use crate::new_uuid_v4;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::net::IpAddr;
use std::path::Path;

/// Canonical opening marker for MyEnv's managed hosts section (`ARCHITECTURE.md §3.2`).
pub const HOSTS_BEGIN_MARKER: &str = "# BEGIN MYENV MANAGED";

/// Canonical closing marker for MyEnv's managed hosts section (`ARCHITECTURE.md §3.2`).
pub const HOSTS_END_MARKER: &str = "# END MYENV MANAGED";

/// Single IP-to-hostname mapping inside a hosts file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManagedHostEntry {
    pub ip: String,
    pub hostname: String,
}

impl ManagedHostEntry {
    pub fn new(ip: impl Into<String>, hostname: impl Into<String>) -> Self {
        Self {
            ip: ip.into(),
            hostname: hostname.into(),
        }
    }
}

/// Structured view of a Windows/POSIX `hosts` file separating MyEnv-managed entries
/// from user-maintained custom entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostsDocument {
    pub managed_entries: Vec<ManagedHostEntry>,
    pub custom_entries: Vec<ManagedHostEntry>,
    pub raw_line_count: usize,
}

/// Validates a single managed host entry against injection payloads and syntax errors.
///
/// Rejects newlines, `#`, whitespace, control characters, invalid IP addresses, and invalid
/// RFC 1123 hostnames with [`ErrorCode::ErrConfigSyntaxInvalid`].
pub fn validate_host_entry(entry: &ManagedHostEntry) -> MyEnvResult<()> {
    let ip = &entry.ip;
    let hostname = &entry.hostname;

    if ip.is_empty() || hostname.is_empty() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Host entry IP and hostname must not be empty",
        ));
    }

    if contains_forbidden_hosts_chars(ip) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid characters detected in host IP '{ip}'"),
        )
        .with_detail("field", Value::String("ip".to_string())));
    }

    if contains_forbidden_hosts_chars(hostname) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid characters detected in hostname '{hostname}'"),
        )
        .with_detail("field", Value::String("hostname".to_string())));
    }

    if ip.parse::<IpAddr>().is_err() {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid IP address in host entry: '{ip}'"),
        )
        .with_detail("ip", Value::String(ip.clone())));
    }

    if !is_valid_hostname(hostname) {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Invalid hostname in host entry: '{hostname}'"),
        )
        .with_detail("hostname", Value::String(hostname.clone())));
    }

    Ok(())
}

fn contains_forbidden_hosts_chars(value: &str) -> bool {
    value
        .chars()
        .any(|c| c == '\n' || c == '\r' || c == '#' || c.is_whitespace() || c.is_control())
}

fn is_valid_hostname(hostname: &str) -> bool {
    if hostname.is_empty() || hostname.len() > 253 {
        return false;
    }
    if hostname.starts_with('.') || hostname.ends_with('.') || hostname.contains("..") {
        return false;
    }
    for label in hostname.split('.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        if label.starts_with('-') || label.ends_with('-') {
            return false;
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return false;
        }
    }
    true
}

/// Parses raw `hosts` file text into managed entries (inside `# BEGIN MYENV MANAGED` /
/// `# END MYENV MANAGED`) and custom user entries (outside the managed markers).
pub fn parse_hosts_content(content: &str) -> HostsDocument {
    let stripped = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut managed_entries = Vec::new();
    let mut custom_entries = Vec::new();
    let mut raw_line_count = 0usize;
    let mut in_managed = false;

    for line in stripped.lines() {
        raw_line_count += 1;
        let trimmed = line.trim();
        if trimmed == HOSTS_BEGIN_MARKER {
            in_managed = true;
            continue;
        }
        if trimmed == HOSTS_END_MARKER {
            in_managed = false;
            continue;
        }

        let code = line.split('#').next().unwrap_or("").trim();
        if code.is_empty() {
            continue;
        }

        let mut tokens = code.split_whitespace();
        let Some(ip_tok) = tokens.next() else {
            continue;
        };
        if ip_tok.parse::<IpAddr>().is_err() {
            continue;
        }

        let target = if in_managed {
            &mut managed_entries
        } else {
            &mut custom_entries
        };

        for host_tok in tokens {
            target.push(ManagedHostEntry {
                ip: ip_tok.to_string(),
                hostname: host_tok.to_string(),
            });
        }
    }

    HostsDocument {
        managed_entries,
        custom_entries,
        raw_line_count,
    }
}

/// Renders updated `hosts` content with the `# BEGIN MYENV MANAGED` ... `# END MYENV MANAGED`
/// block replaced in-place (or appended if absent), preserving all non-managed user lines,
/// comments, blank lines, optional UTF-8 BOM, and existing CRLF/LF line endings.
pub fn render_hosts_with_managed_block(
    existing_content: &str,
    entries: &[ManagedHostEntry],
) -> MyEnvResult<String> {
    let mut deduped = Vec::with_capacity(entries.len());
    let mut seen = HashSet::with_capacity(entries.len());
    for entry in entries {
        validate_host_entry(entry)?;
        let key = (entry.ip.clone(), entry.hostname.to_ascii_lowercase());
        if seen.insert(key) {
            deduped.push(entry);
        }
    }

    let (has_bom, body) = match existing_content.strip_prefix('\u{feff}') {
        Some(rest) => (true, rest),
        None => (false, existing_content),
    };

    let eol = detect_line_ending(body);

    let mut output_lines: Vec<String> = Vec::new();
    let mut in_managed = false;
    let mut inserted_managed = false;

    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed == HOSTS_BEGIN_MARKER {
            if in_managed {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Nested '# BEGIN MYENV MANAGED' marker found in hosts file",
                ));
            }
            in_managed = true;
            if !inserted_managed {
                inserted_managed = true;
                if !deduped.is_empty() {
                    push_managed_block_lines(&mut output_lines, &deduped);
                }
            }
            continue;
        }
        if trimmed == HOSTS_END_MARKER {
            if !in_managed {
                return Err(MyEnvError::new(
                    ErrorCode::ErrConfigSyntaxInvalid,
                    "Unexpected '# END MYENV MANAGED' marker without matching begin marker",
                ));
            }
            in_managed = false;
            continue;
        }
        if !in_managed {
            output_lines.push(line.to_string());
        }
    }

    if in_managed {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Unclosed '# BEGIN MYENV MANAGED' marker in hosts file",
        ));
    }

    if !inserted_managed && !deduped.is_empty() {
        push_managed_block_lines(&mut output_lines, &deduped);
    }

    let mut rendered = String::new();
    if has_bom {
        rendered.push('\u{feff}');
    }
    if !output_lines.is_empty() {
        rendered.push_str(&output_lines.join(eol));
        rendered.push_str(eol);
    }

    Ok(rendered)
}

fn push_managed_block_lines(out: &mut Vec<String>, entries: &[&ManagedHostEntry]) {
    out.push(HOSTS_BEGIN_MARKER.to_string());
    for entry in entries {
        out.push(format!("{} {}", entry.ip, entry.hostname));
    }
    out.push(HOSTS_END_MARKER.to_string());
}

fn detect_line_ending(content: &str) -> &'static str {
    if content.contains("\r\n") {
        "\r\n"
    } else if content.contains('\n') {
        "\n"
    } else if cfg!(windows) {
        "\r\n"
    } else {
        "\n"
    }
}

/// Reads and parses a hosts file from disk.
pub fn read_hosts_file(path: &Path) -> MyEnvResult<HostsDocument> {
    let raw = fs::read_to_string(path)
        .map_err(|e| MyEnvError::from_io(format!("Failed reading hosts file {}", path.display()), e))?;
    Ok(parse_hosts_content(&raw))
}

/// Atomically updates the `# BEGIN MYENV MANAGED` block of `path` by writing a sibling
/// temporary file in the same directory, syncing it to disk, and replacing the target path.
pub fn apply_managed_hosts_atomic(
    path: &Path,
    entries: &[ManagedHostEntry],
) -> MyEnvResult<HostsDocument> {
    for entry in entries {
        validate_host_entry(entry)?;
    }

    let existing = if path.exists() {
        fs::read_to_string(path).map_err(|e| {
            MyEnvError::from_io(format!("Failed reading hosts file {}", path.display()), e)
        })?
    } else {
        String::new()
    };

    let rendered = render_hosts_with_managed_block(&existing, entries)?;

    let parent = path.parent().ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Hosts path has no parent directory: {}", path.display()),
        )
    })?;
    fs::create_dir_all(parent).map_err(|e| {
        MyEnvError::from_io(
            format!("Failed creating parent directory {}", parent.display()),
            e,
        )
    })?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("hosts");
    let tmp_path = parent.join(format!(".{file_name}.{}.tmp", new_uuid_v4()));

    let write_res = (|| -> std::io::Result<()> {
        let mut file = File::create(&tmp_path)?;
        file.write_all(rendered.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed writing temp hosts file {}", tmp_path.display()),
            err,
        ));
    }

    if let Err(rename_err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(MyEnvError::from_io(
            format!("Failed atomically replacing hosts file {}", path.display()),
            rename_err,
        ));
    }

    Ok(parse_hosts_content(&rendered))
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
    fn preserves_user_comments_custom_entries_and_crlf_line_endings() {
        let initial = "# Copyright (c) Microsoft Corp.\r\n\
                       # User custom mapping\r\n\
                       127.0.0.1 localhost dev.local # inline note\r\n\
                       ::1 localhost\r\n\
                       # BEGIN MYENV MANAGED\r\n\
                       127.0.0.1 legacy.test\r\n\
                       # END MYENV MANAGED\r\n\
                       # Trailing user comment\r\n\
                       192.168.1.50 nas.lan\r\n";

        let updated = render_hosts_with_managed_block(
            initial,
            &[
                ManagedHostEntry::new("127.0.0.1", "shop.test"),
                ManagedHostEntry::new("::1", "shop.test"),
                ManagedHostEntry::new("127.0.0.1", "api.shop.test"),
            ],
        )
        .unwrap();

        // CRLF strictly preserved throughout (zero bare LF)
        assert!(updated.contains("\r\n"));
        assert!(!updated.replace("\r\n", "").contains('\n'));

        // User comments and custom lines preserved verbatim
        assert!(updated.contains("# Copyright (c) Microsoft Corp.\r\n"));
        assert!(updated.contains("127.0.0.1 localhost dev.local # inline note\r\n"));
        assert!(updated.contains("# Trailing user comment\r\n"));
        assert!(updated.contains("192.168.1.50 nas.lan\r\n"));

        // Managed block replaced cleanly
        assert!(!updated.contains("legacy.test"));
        assert!(updated.contains("127.0.0.1 shop.test\r\n"));
        assert!(updated.contains("::1 shop.test\r\n"));
        assert!(updated.contains("127.0.0.1 api.shop.test\r\n"));

        let parsed = parse_hosts_content(&updated);
        assert_eq!(parsed.managed_entries.len(), 3);
        assert_eq!(parsed.custom_entries.len(), 4); // localhost, dev.local, ::1 localhost, nas.lan
        assert_eq!(parsed.raw_line_count, 11);
    }

    #[test]
    fn preserves_lf_line_endings_when_existing_file_uses_lf() {
        let initial = "# Unix style hosts\n127.0.0.1 localhost\n";
        let rendered = render_hosts_with_managed_block(
            initial,
            &[ManagedHostEntry::new("127.0.0.1", "blog.test")],
        )
        .unwrap();

        assert!(!rendered.contains("\r\n"));
        assert_eq!(
            rendered,
            "# Unix style hosts\n127.0.0.1 localhost\n# BEGIN MYENV MANAGED\n127.0.0.1 blog.test\n# END MYENV MANAGED\n"
        );
    }

    #[test]
    fn rejects_injection_payloads_and_invalid_ips() {
        let bad_entries = [
            ManagedHostEntry::new("127.0.0.1", "shop.test\n127.0.0.1 evil.com"),
            ManagedHostEntry::new("127.0.0.1", "shop.test\r\n127.0.0.1 evil.com"),
            ManagedHostEntry::new("127.0.0.1", "shop.test # comment"),
            ManagedHostEntry::new("127.0.0.1", "shop.test evil.com"),
            ManagedHostEntry::new("127.0.0.1", "shop\x00.test"),
            ManagedHostEntry::new("127.0.0.1", "shop\t.test"),
            ManagedHostEntry::new("127.0.0.1", "*.shop.test"),
            ManagedHostEntry::new("127.0.0.1", "-bad.test"),
            ManagedHostEntry::new("999.0.0.1", "shop.test"),
            ManagedHostEntry::new("127.0.0.1\n", "shop.test"),
            ManagedHostEntry::new("", "shop.test"),
            ManagedHostEntry::new("127.0.0.1", ""),
        ];

        for entry in bad_entries {
            let err = validate_host_entry(&entry).unwrap_err();
            assert_eq!(
                err.code,
                ErrorCode::ErrConfigSyntaxInvalid,
                "Expected ErrConfigSyntaxInvalid for entry {:?}",
                entry
            );
        }

        // Unclosed managed marker must also be rejected to avoid eating user lines
        let corrupted = "127.0.0.1 localhost\r\n# BEGIN MYENV MANAGED\r\n127.0.0.1 a.test\r\n";
        let err = render_hosts_with_managed_block(corrupted, &[]).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);
    }

    #[test]
    fn atomic_apply_writes_and_replaces_temp_hosts_file_cleanly() {
        let dir = TempDirGuard(
            env::temp_dir().join(format!("myenv-hosts-test-{}", new_uuid_v4())),
        );
        fs::create_dir_all(&dir.0).unwrap();
        let hosts_path = dir.0.join("hosts");

        let initial = "# Local hosts fixture\r\n127.0.0.1 localhost\r\n";
        fs::write(&hosts_path, initial).unwrap();

        let doc1 = apply_managed_hosts_atomic(
            &hosts_path,
            &[
                ManagedHostEntry::new("127.0.0.1", "app.test"),
                ManagedHostEntry::new("127.0.0.1", "admin.test"),
            ],
        )
        .unwrap();
        assert_eq!(doc1.managed_entries.len(), 2);
        assert_eq!(doc1.custom_entries.len(), 1);

        let disk_doc = read_hosts_file(&hosts_path).unwrap();
        assert_eq!(disk_doc, doc1);

        // Clearing managed entries removes the block while keeping user lines intact
        let doc2 = apply_managed_hosts_atomic(&hosts_path, &[]).unwrap();
        assert!(doc2.managed_entries.is_empty());
        assert_eq!(doc2.custom_entries.len(), 1);

        let raw_after = fs::read_to_string(&hosts_path).unwrap();
        assert!(!raw_after.contains(HOSTS_BEGIN_MARKER));
        assert!(raw_after.contains("127.0.0.1 localhost\r\n"));

        // Verify no leftover .tmp files exist in the directory
        let remaining_files: Vec<String> = fs::read_dir(&dir.0)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(remaining_files, vec!["hosts"]);
    }
}
