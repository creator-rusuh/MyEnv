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

/// Real SQLite migration runner (enabled by default via `sqlite-bundled`).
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

    pub fn apply_init_migration(conn: &Connection) -> MyEnvResult<()> {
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

    #[cfg(feature = "sqlite-bundled")]
    mod sqlite_integration_tests {
        use super::*;
        use rusqlite::params;
        use std::env;
        use std::fs;
        use std::path::PathBuf;

        struct TempDirGuard(PathBuf);

        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        #[test]
        fn sqlite_file_backed_wal_mode_and_idempotent_migrations() {
            let dir = TempDirGuard(
                env::temp_dir().join(format!("myenv-sqlite-wal-{}", crate::new_uuid_v4())),
            );
            let db_path = dir.0.join("myenv.db");

            let conn = sqlite_runner::run_migrations(&db_path).unwrap();

            let journal_mode: String = conn
                .pragma_query_value(None, "journal_mode", |row| row.get(0))
                .unwrap();
            assert_eq!(journal_mode.to_ascii_lowercase(), "wal");

            let foreign_keys: i64 = conn
                .pragma_query_value(None, "foreign_keys", |row| row.get(0))
                .unwrap();
            assert_eq!(foreign_keys, 1);

            for &table in REQUIRED_TABLES {
                let count: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                        params![table],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(count, 1, "Expected table '{table}' to exist");
            }

            for &vtable in REQUIRED_VIRTUAL_TABLES {
                let count: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                        params![vtable],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(count, 1, "Expected FTS5 table '{vtable}' to exist");
            }

            for &trigger in REQUIRED_TRIGGERS {
                let count: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger' AND name = ?1",
                        params![trigger],
                        |row| row.get(0),
                    )
                    .unwrap();
                assert_eq!(count, 1, "Expected FTS5 trigger '{trigger}' to exist");
            }

            // Re-applying on an open connection must be idempotent.
            sqlite_runner::apply_init_migration(&conn).unwrap();
            drop(conn);

            // Re-opening and migrating a second time on disk must also be idempotent.
            let conn2 = sqlite_runner::run_migrations(&db_path).unwrap();
            let journal_mode2: String = conn2
                .pragma_query_value(None, "journal_mode", |row| row.get(0))
                .unwrap();
            assert_eq!(journal_mode2.to_ascii_lowercase(), "wal");

            let migration_count: i64 = conn2
                .query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = 1 AND name = '0001_init'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(migration_count, 1);

            drop(conn2);
        }

        #[test]
        fn sqlite_enforces_foreign_keys_and_cascades() {
            let conn = sqlite_runner::run_migrations_in_memory().unwrap();
            let now = crate::utc_now_rfc3339();

            let fk_enabled: i64 = conn
                .pragma_query_value(None, "foreign_keys", |row| row.get(0))
                .unwrap();
            assert_eq!(fk_enabled, 1);

            // Inserting a child site_process for a nonexistent site must fail FK check.
            let fk_err = conn
                .execute(
                    "INSERT INTO site_processes (id, site_id, kind, name, executable, args_json)
                     VALUES (?1, ?2, 'queue_worker', 'horizon', 'php.exe', '[\"artisan\",\"horizon\"]')",
                    params!["proc-orphan", "missing-site"],
                )
                .unwrap_err();
            assert!(
                fk_err.to_string().contains("FOREIGN KEY"),
                "Expected FOREIGN KEY constraint error, got: {fk_err}"
            );

            // Insert valid parent site + child process, then verify ON DELETE CASCADE.
            conn.execute(
                "INSERT INTO sites (id, domain, root_path, doc_root, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    "site-1",
                    "shop.test",
                    r"C:\Sites\shop",
                    r"C:\Sites\shop\public",
                    &now,
                    &now
                ],
            )
            .unwrap();

            conn.execute(
                "INSERT INTO site_processes (id, site_id, kind, name, executable, args_json)
                 VALUES (?1, ?2, 'queue_worker', 'horizon', 'php.exe', '[\"artisan\",\"horizon\"]')",
                params!["proc-1", "site-1"],
            )
            .unwrap();

            conn.execute("DELETE FROM sites WHERE id = ?1", params!["site-1"])
                .unwrap();

            let remaining: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM site_processes WHERE site_id = ?1",
                    params!["site-1"],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(remaining, 0);
        }

        #[test]
        fn sqlite_fts5_ai_memories_triggers_sync_insert_update_delete() {
            let conn = sqlite_runner::run_migrations_in_memory().unwrap();
            let now = crate::utc_now_rfc3339();

            // INSERT -> ai_memories_ai trigger populates ai_memories_fts
            conn.execute(
                "INSERT INTO ai_memories (id, scope, project_path, category, title, content, tags_json, created_at, updated_at)
                 VALUES (?1, 'project', ?2, 'procedure', ?3, ?4, ?5, ?6, ?7)",
                params![
                    "mem-1",
                    r"D:\Projects\MyEnv",
                    "PostgreSQL WAL Tuning",
                    "Configure checkpoint timeout and shared buffers for local Laravel workflows",
                    r#"["postgresql","wal"]"#,
                    &now,
                    &now
                ],
            )
            .unwrap();

            // Porter stemmer matches "checkpoints" -> "checkpoint"
            let matched_ids: Vec<String> = conn
                .prepare(
                    "SELECT m.id FROM ai_memories m
                     JOIN ai_memories_fts f ON m.rowid = f.rowid
                     WHERE ai_memories_fts MATCH ?1",
                )
                .unwrap()
                .query_map(params!["checkpoints"], |row| row.get(0))
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap();
            assert_eq!(matched_ids, vec!["mem-1"]);

            // UPDATE -> ai_memories_au trigger replaces indexed content
            conn.execute(
                "UPDATE ai_memories SET content = ?1, updated_at = ?2 WHERE id = ?3",
                params![
                    "Configure InnoDB buffer pool size for MariaDB local snapshots",
                    &now,
                    "mem-1"
                ],
            )
            .unwrap();

            let old_match_count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM ai_memories_fts WHERE ai_memories_fts MATCH 'checkpoints'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(old_match_count, 0);

            let new_match_count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM ai_memories_fts WHERE ai_memories_fts MATCH 'innodb'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(new_match_count, 1);

            // DELETE -> ai_memories_ad trigger removes entry from FTS5 index
            conn.execute("DELETE FROM ai_memories WHERE id = ?1", params!["mem-1"])
                .unwrap();

            let after_delete_count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM ai_memories_fts WHERE ai_memories_fts MATCH 'innodb'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(after_delete_count, 0);
        }

        #[test]
        fn sqlite_db_snapshots_check_constraint_accepts_all_six_engines_and_rejects_invalid() {
            let conn = sqlite_runner::run_migrations_in_memory().unwrap();
            let now = crate::utc_now_rfc3339();

            for (idx, &engine) in PORTABLE_DB_ENGINES.iter().enumerate() {
                conn.execute(
                    "INSERT INTO db_snapshots (id, site_id, engine, database_name, label, file_path, is_pre_restore_safety, size_bytes, created_at)
                     VALUES (?1, NULL, ?2, 'app_db', 'pre-migration', ?3, 1, 4096, ?4)",
                    params![
                        format!("snap-{idx}"),
                        engine,
                        format!(r"C:\MyEnv\snapshots\{engine}.bak"),
                        &now
                    ],
                )
                .unwrap_or_else(|e| panic!("Expected engine '{engine}' to be accepted: {e}"));
            }

            let count: i64 = conn
                .query_row("SELECT COUNT(*) FROM db_snapshots", [], |row| row.get(0))
                .unwrap();
            assert_eq!(count, PORTABLE_DB_ENGINES.len() as i64);

            for invalid_engine in ["oracle", "mssql", "clickhouse"] {
                let err = conn
                    .execute(
                        "INSERT INTO db_snapshots (id, site_id, engine, database_name, label, file_path, is_pre_restore_safety, size_bytes, created_at)
                         VALUES (?1, NULL, ?2, 'app_db', 'bad', 'bad.bak', 0, 0, ?3)",
                        params![format!("snap-bad-{invalid_engine}"), invalid_engine, &now],
                    )
                    .unwrap_err();
                assert!(
                    err.to_string().contains("CHECK"),
                    "Expected CHECK constraint error for engine '{invalid_engine}', got: {err}"
                );
            }
        }

        #[test]
        fn sqlite_mcp_audit_logs_check_constraint_accepts_timeout_denied_and_rejects_invalid() {
            let conn = sqlite_runner::run_migrations_in_memory().unwrap();
            let now = crate::utc_now_rfc3339();

            let valid_outcomes = [
                "auto",
                "allow_once",
                "always_allow",
                "denied",
                "timeout_denied",
                "disabled",
            ];
            for (idx, outcome) in valid_outcomes.iter().enumerate() {
                conn.execute(
                    "INSERT INTO mcp_audit_logs (id, client_name, tool_name, arguments_redacted_json, approval_outcome, status, duration_ms, created_at)
                     VALUES (?1, 'claude-code', 'db_restore_snapshot', '{}', ?2, 'ok', 15, ?3)",
                    params![format!("audit-{idx}"), outcome, &now],
                )
                .unwrap_or_else(|e| panic!("Expected outcome '{outcome}' to be accepted: {e}"));
            }

            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM mcp_audit_logs WHERE approval_outcome = 'timeout_denied'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1);

            for invalid_outcome in ["bypassed", "approved", "timeout"] {
                let err = conn
                    .execute(
                        "INSERT INTO mcp_audit_logs (id, client_name, tool_name, arguments_redacted_json, approval_outcome, status, duration_ms, created_at)
                         VALUES (?1, 'claude-code', 'db_restore_snapshot', '{}', ?2, 'error', 0, ?3)",
                        params![format!("audit-bad-{invalid_outcome}"), invalid_outcome, &now],
                    )
                    .unwrap_err();
                assert!(
                    err.to_string().contains("CHECK"),
                    "Expected CHECK constraint error for outcome '{invalid_outcome}', got: {err}"
                );
            }
        }
    }
}
