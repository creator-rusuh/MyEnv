use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use serde::{Deserialize, Serialize};

/// Canonical SQLite v1.5 DDL migration bundled directly into `myenv-core`.
pub const MIGRATION_0001_INIT: &str = include_str!("../migrations/0001_init.sql");

pub const REQUIRED_TABLES: &[&str] = &[
    "allocated_ports",
    "sites",
    "site_processes",
    "startup_groups",
    "startup_group_items",
    "installed_services",
    "custom_modules",
    "db_snapshots",
    "cron_jobs",
    "cron_runs",
    "dump_events",
    "mcp_tool_policies",
    "mcp_audit_logs",
    "ai_memories",
    "ai_memory_revisions",
    "ai_memory_links",
];

pub const REQUIRED_VIRTUAL_TABLES: &[&str] = &["ai_memories_fts"];

pub const REQUIRED_TRIGGERS: &[&str] = &["ai_memories_ai", "ai_memories_ad", "ai_memories_au"];

pub const PORTABLE_DB_ENGINES: &[&str] = &[
    "mysql",
    "mariadb",
    "postgresql",
    "sqlite",
    "mongodb",
    "qdrant",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationReport {
    pub wal_pragma_present: bool,
    pub foreign_keys_pragma_present: bool,
    pub verified_tables: Vec<String>,
    pub verified_virtual_tables: Vec<String>,
    pub verified_triggers: Vec<String>,
}

/// Pure-Rust static DDL validator verifying that `0001_init.sql` satisfies 100% of
/// `ARCHITECTURE.md §5` invariants (WAL mode, all tables, FTS5 + triggers, 6 portable DB engines,
/// `is_pre_restore_safety`, `is_destructive`, `timeout_denied`, non-shell `executable` + `args_json`,
/// and ZERO legacy shell `command TEXT` columns).
pub fn verify_migration_sql(sql: &str) -> MyEnvResult<MigrationReport> {
    let lower = sql.to_ascii_lowercase();

    // 1. WAL & Foreign Keys pragmas
    let wal_pragma_present = lower.contains("pragma journal_mode = wal");
    if !wal_pragma_present {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "SQLite migration missing mandatory 'PRAGMA journal_mode = WAL;'",
        ));
    }

    let foreign_keys_pragma_present = lower.contains("pragma foreign_keys = on");
    if !foreign_keys_pragma_present {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "SQLite migration missing mandatory 'PRAGMA foreign_keys = ON;'",
        ));
    }

    // 2. Balanced parentheses sanity check (ignoring SQL comments & single-quoted strings)
    check_balanced_parens(sql)?;

    // 3. Required standard tables
    let mut verified_tables = Vec::with_capacity(REQUIRED_TABLES.len());
    for &table in REQUIRED_TABLES {
        let needle = format!("create table if not exists {table}");
        if !lower.contains(&needle) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("SQLite migration missing required table '{table}'"),
            ));
        }
        verified_tables.push(table.to_string());
    }

    // 4. Required FTS5 virtual table
    let mut verified_virtual_tables = Vec::with_capacity(REQUIRED_VIRTUAL_TABLES.len());
    for &vtable in REQUIRED_VIRTUAL_TABLES {
        let needle = format!("create virtual table if not exists {vtable} using fts5");
        if !lower.contains(&needle) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("SQLite migration missing required FTS5 virtual table '{vtable}'"),
            ));
        }
        verified_virtual_tables.push(vtable.to_string());
    }

    // 5. Required FTS5 sync triggers
    let mut verified_triggers = Vec::with_capacity(REQUIRED_TRIGGERS.len());
    for &trigger in REQUIRED_TRIGGERS {
        let needle = format!("create trigger if not exists {trigger}");
        if !lower.contains(&needle) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("SQLite migration missing required FTS5 trigger '{trigger}'"),
            ));
        }
        verified_triggers.push(trigger.to_string());
    }

    // 6. Non-shell enforcement on custom_modules, cron_jobs, and site_processes
    for table in ["custom_modules", "cron_jobs", "site_processes"] {
        let body = extract_table_body(sql, table)?;
        let body_lower = body.to_ascii_lowercase();
        if !body_lower.contains("executable text not null") {
            return Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                format!("Table '{table}' must define non-shell column 'executable TEXT NOT NULL'"),
            ));
        }
        if !body_lower.contains("args_json text not null") {
            return Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                format!("Table '{table}' must define non-shell column 'args_json TEXT NOT NULL'"),
            ));
        }
        if has_legacy_shell_command_column(&body_lower) {
            return Err(MyEnvError::new(
                ErrorCode::ErrShellInvocationForbidden,
                format!("Table '{table}' contains forbidden legacy shell column 'command TEXT'"),
            ));
        }
    }

    // 7. db_snapshots: all 6 portable engines + is_pre_restore_safety
    let db_snap_body = extract_table_body(sql, "db_snapshots")?.to_ascii_lowercase();
    if !db_snap_body.contains("is_pre_restore_safety integer not null") {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Table 'db_snapshots' must define 'is_pre_restore_safety INTEGER NOT NULL'",
        ));
    }
    for &engine in PORTABLE_DB_ENGINES {
        let token = format!("'{engine}'");
        if !db_snap_body.contains(&token) {
            return Err(MyEnvError::new(
                ErrorCode::ErrConfigSyntaxInvalid,
                format!("Table 'db_snapshots' missing portable DB engine '{engine}'"),
            ));
        }
    }

    // 8. MCP governance columns
    let mcp_policy_body = extract_table_body(sql, "mcp_tool_policies")?.to_ascii_lowercase();
    if !mcp_policy_body.contains("is_destructive integer not null") {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Table 'mcp_tool_policies' must define 'is_destructive INTEGER NOT NULL'",
        ));
    }

    let mcp_audit_body = extract_table_body(sql, "mcp_audit_logs")?.to_ascii_lowercase();
    if !mcp_audit_body.contains("'timeout_denied'") {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Table 'mcp_audit_logs' must support 'timeout_denied' outcome",
        ));
    }

    Ok(MigrationReport {
        wal_pragma_present,
        foreign_keys_pragma_present,
        verified_tables,
        verified_virtual_tables,
        verified_triggers,
    })
}

fn check_balanced_parens(sql: &str) -> MyEnvResult<()> {
    let mut depth: i32 = 0;
    let mut in_single_quote = false;
    let mut chars = sql.chars().peekable();

    while let Some(c) = chars.next() {
        if in_single_quote {
            if c == '\'' {
                if chars.peek() == Some(&'\'') {
                    chars.next();
                } else {
                    in_single_quote = false;
                }
            }
            continue;
        }
        if c == '-' && chars.peek() == Some(&'-') {
            for nc in chars.by_ref() {
                if nc == '\n' {
                    break;
                }
            }
            continue;
        }
        match c {
            '\'' => in_single_quote = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return Err(MyEnvError::new(
                        ErrorCode::ErrConfigSyntaxInvalid,
                        "Unbalanced closing parenthesis in SQLite migration DDL",
                    ));
                }
            }
            _ => {}
        }
    }

    if depth != 0 || in_single_quote {
        return Err(MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            "Unclosed parenthesis or string literal in SQLite migration DDL",
        ));
    }

    Ok(())
}

fn extract_table_body<'a>(sql: &'a str, table_name: &str) -> MyEnvResult<&'a str> {
    let lower = sql.to_ascii_lowercase();
    let header = format!("create table if not exists {table_name}");
    let start = lower.find(&header).ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Table '{table_name}' not found in SQL"),
        )
    })?;
    let open_rel = sql[start..].find('(').ok_or_else(|| {
        MyEnvError::new(
            ErrorCode::ErrConfigSyntaxInvalid,
            format!("Malformed CREATE TABLE for '{table_name}'"),
        )
    })?;
    let body_start = start + open_rel + 1;

    let mut depth = 1usize;
    let mut in_quote = false;
    let mut chars = sql[body_start..].char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if in_quote {
            if ch == '\'' {
                in_quote = false;
            }
            continue;
        }
        if ch == '-' && matches!(chars.peek(), Some((_, '-'))) {
            for (_, nc) in chars.by_ref() {
                if nc == '\n' {
                    break;
                }
            }
            continue;
        }
        match ch {
            '\'' => in_quote = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(&sql[body_start..body_start + idx]);
                }
            }
            _ => {}
        }
    }

    Err(MyEnvError::new(
        ErrorCode::ErrConfigSyntaxInvalid,
        format!("Unclosed CREATE TABLE block for '{table_name}'"),
    ))
}

fn has_legacy_shell_command_column(table_body_lower: &str) -> bool {
    for line in table_body_lower.lines() {
        let code_part = line.split("--").next().unwrap_or("").trim();
        if code_part.starts_with("command ") || code_part.starts_with("command\t") {
            return true;
        }
    }
    false
}

/// Real SQLite migration runner compiled when `--features sqlite-bundled` is enabled.
#[cfg(feature = "sqlite-bundled")]
pub mod sqlite_runner {
    use super::*;
    use rusqlite::Connection;
    use std::path::Path;

    pub fn run_migrations(db_path: &Path) -> MyEnvResult<Connection> {
        verify_migration_sql(MIGRATION_0001_INIT)?;
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)
            .map_err(|e| MyEnvError::internal(format!("Failed opening SQLite DB: {e}")))?;
        apply_init_migration(&conn)?;
        Ok(conn)
    }

    pub fn run_migrations_in_memory() -> MyEnvResult<Connection> {
        verify_migration_sql(MIGRATION_0001_INIT)?;
        let conn = Connection::open_in_memory()
            .map_err(|e| MyEnvError::internal(format!("Failed opening in-memory SQLite DB: {e}")))?;
        apply_init_migration(&conn)?;
        Ok(conn)
    }

    fn apply_init_migration(conn: &Connection) -> MyEnvResult<()> {
        conn.execute_batch(MIGRATION_0001_INIT)
            .map_err(|e| MyEnvError::internal(format!("Failed executing 0001_init.sql: {e}")))?;
        let now = crate::utc_now_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
            rusqlite::params![1i64, "0001_init", now],
        )
        .map_err(|e| MyEnvError::internal(format!("Failed recording migration 0001_init: {e}")))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_v15_migration_passes_full_contract_validation() {
        let report = verify_migration_sql(MIGRATION_0001_INIT).unwrap();
        assert!(report.wal_pragma_present);
        assert!(report.foreign_keys_pragma_present);
        assert_eq!(report.verified_tables.len(), REQUIRED_TABLES.len());
        assert_eq!(report.verified_virtual_tables, vec!["ai_memories_fts"]);
        assert_eq!(report.verified_triggers.len(), 3);
    }

    #[test]
    fn validator_rejects_legacy_shell_command_column_in_cron_jobs() {
        let poisoned = MIGRATION_0001_INIT.replace(
            "executable TEXT NOT NULL,                -- Non-shell executable launched under User SID",
            "command TEXT NOT NULL,\n    executable TEXT NOT NULL,",
        );
        let err = verify_migration_sql(&poisoned).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrShellInvocationForbidden);
    }

    #[test]
    fn validator_rejects_missing_wal_pragma() {
        let no_wal = MIGRATION_0001_INIT.replace("PRAGMA journal_mode = WAL;", "");
        let err = verify_migration_sql(&no_wal).unwrap_err();
        assert_eq!(err.code, ErrorCode::ErrConfigSyntaxInvalid);
    }
}
