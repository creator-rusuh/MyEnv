-- MyEnv v1.5 Initial SQLite Schema (WAL + FTS5 + Non-Shell + Global Port Registry)
-- SSOT: docs/ARCHITECTURE.md §5

PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL
);

-- 0. Global Port Registry (Structural Anti-Collision)
CREATE TABLE IF NOT EXISTS allocated_ports (
    port INTEGER PRIMARY KEY,
    protocol TEXT NOT NULL DEFAULT 'tcp',  -- tcp | udp
    owner_kind TEXT NOT NULL,              -- builtin_service | php_fpm_pool | php_xdebug_pool | site_dev | custom_module | internal_daemon
    owner_id TEXT NOT NULL,                -- e.g. 'mysql', 'php:8.4.5', 'site:shop.test', 'mcp_server'
    band_tag TEXT NOT NULL DEFAULT 'core', -- core | php_fpm | php_xdebug | reserved_v2
    is_locked INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_allocated_ports_owner ON allocated_ports(owner_kind, owner_id);

-- 1. Sites & per-site background processes
CREATE TABLE IF NOT EXISTS sites (
    id TEXT PRIMARY KEY,
    domain TEXT NOT NULL UNIQUE,
    root_path TEXT NOT NULL,
    doc_root TEXT NOT NULL,
    framework TEXT NOT NULL DEFAULT 'php',
    site_type TEXT NOT NULL DEFAULT 'php', -- php | node | static | proxy | parked
    php_version TEXT,                      -- NULL = global default PHP
    node_version TEXT,
    dev_executable TEXT,                   -- Non-shell executable (e.g. npm/php/bun)
    dev_args_json TEXT NOT NULL DEFAULT '[]',
    dev_port INTEGER,
    proxy_target TEXT,
    http_port INTEGER NOT NULL DEFAULT 80,
    https_port INTEGER NOT NULL DEFAULT 443,
    ssl_enabled INTEGER NOT NULL DEFAULT 1,
    auto_prepend_dumps INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1,
    is_favorite INTEGER NOT NULL DEFAULT 0,
    parked_from_dir TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS site_processes (
    id TEXT PRIMARY KEY,
    site_id TEXT NOT NULL REFERENCES sites(id) ON DELETE CASCADE,
    kind TEXT NOT NULL,                    -- dev_server | queue_worker | reverb | custom_script
    name TEXT NOT NULL,
    executable TEXT NOT NULL,              -- Non-shell CreateProcessW executable
    args_json TEXT NOT NULL DEFAULT '[]',  -- Explicit JSON argv array (zero cmd /c)
    auto_start INTEGER NOT NULL DEFAULT 0,
    restart_policy TEXT NOT NULL DEFAULT 'never',
    pid INTEGER,
    status TEXT NOT NULL DEFAULT 'stopped',
    last_started_at TEXT
);

-- 2. Startup Groups
CREATE TABLE IF NOT EXISTS startup_groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT DEFAULT '',
    color TEXT NOT NULL DEFAULT '#0284C7',
    is_default INTEGER NOT NULL DEFAULT 0,
    failure_policy TEXT NOT NULL DEFAULT 'stop', -- stop | continue
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS startup_group_items (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL REFERENCES startup_groups(id) ON DELETE CASCADE,
    item_type TEXT NOT NULL,               -- service_version | site_project
    target_id TEXT NOT NULL,               -- service_id (e.g. 'nginx') or site_id
    version_tag TEXT,                      -- e.g. '8.4.5' for service_version
    sort_order INTEGER NOT NULL DEFAULT 0
);

-- 3. Installed services & Non-Shell Custom User Modules (43)
CREATE TABLE IF NOT EXISTS installed_services (
    id TEXT PRIMARY KEY,
    service_id TEXT NOT NULL,
    version TEXT NOT NULL,
    install_path TEXT NOT NULL,
    bin_path TEXT NOT NULL,
    port INTEGER,
    cli_alias TEXT,
    in_path INTEGER NOT NULL DEFAULT 0,
    is_default INTEGER NOT NULL DEFAULT 0,
    note TEXT DEFAULT '',
    sha256 TEXT,
    installed_at TEXT NOT NULL,
    UNIQUE(service_id, version, install_path)
);

CREATE TABLE IF NOT EXISTS custom_modules (
    id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'other',
    run_mode TEXT NOT NULL DEFAULT 'daemon', -- daemon | oneshot
    is_tray INTEGER NOT NULL DEFAULT 1,
    executable TEXT NOT NULL,                -- Explicit binary path (never shell string)
    args_json TEXT NOT NULL DEFAULT '[]',    -- Explicit non-shell argv[] array
    working_dir TEXT,
    declared_port INTEGER,
    healthcheck_url TEXT,
    sha256_expected TEXT,
    pid_file_path TEXT,
    config_paths_json TEXT NOT NULL DEFAULT '[]',
    log_paths_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL
);

-- 4. Database Snapshots (6 Portable Native Engines + Restore Safety Guard 42A/42B)
CREATE TABLE IF NOT EXISTS db_snapshots (
    id TEXT PRIMARY KEY,
    site_id TEXT REFERENCES sites(id) ON DELETE SET NULL,
    engine TEXT NOT NULL CHECK (engine IN ('mysql', 'mariadb', 'postgresql', 'sqlite', 'mongodb', 'qdrant')),
    database_name TEXT NOT NULL,
    label TEXT NOT NULL,
    file_path TEXT NOT NULL,
    is_pre_restore_safety INTEGER NOT NULL DEFAULT 0,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

-- 5. Unprivileged Cron & Scheduled Tasks (17 — CREATE_NO_WINDOW under User SID)
CREATE TABLE IF NOT EXISTS cron_jobs (
    id TEXT PRIMARY KEY,
    site_id TEXT REFERENCES sites(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    executable TEXT NOT NULL,                -- Non-shell executable launched under User SID
    args_json TEXT NOT NULL DEFAULT '[]',    -- Explicit argv[] array (zero cmd /c, zero helper)
    working_dir TEXT NOT NULL,
    schedule_expr TEXT NOT NULL,             -- e.g. '* * * * *'
    template_kind TEXT,                      -- laravel | node | nestjs | custom
    enabled INTEGER NOT NULL DEFAULT 1,
    last_run_at TEXT,
    last_status TEXT,                        -- ok | failed | running
    next_run_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cron_runs (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL REFERENCES cron_jobs(id) ON DELETE CASCADE,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    exit_code INTEGER,
    duration_ms INTEGER,
    output_tail TEXT
);

-- 6. Live Dumps & SQL N+1 Inspector (15)
CREATE TABLE IF NOT EXISTS dump_events (
    id TEXT PRIMARY KEY,
    site_id TEXT REFERENCES sites(id) ON DELETE SET NULL,
    source_host TEXT,
    git_branch TEXT,
    event_type TEXT NOT NULL,                -- dump | sql | mail | view | event | job | http
    summary TEXT NOT NULL,
    file_path TEXT,
    line_number INTEGER,
    query_fingerprint TEXT,                  -- Normalized SQL untuk deteksi N+1
    request_trace_id TEXT,
    is_n_plus_one INTEGER NOT NULL DEFAULT 0,
    is_slow_query INTEGER NOT NULL DEFAULT 0,
    duration_ms REAL,
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_dump_events_site_branch ON dump_events(site_id, git_branch, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_dump_events_type ON dump_events(event_type, created_at DESC);

-- 7. Hardened MCP Governance & Audit Log (18, 26, 36)
CREATE TABLE IF NOT EXISTS mcp_tool_policies (
    tool_name TEXT PRIMARY KEY,
    is_destructive INTEGER NOT NULL DEFAULT 0, -- 1 = blocks 'always_allow' in 26 Modal
    enabled INTEGER NOT NULL DEFAULT 1,
    approval_mode TEXT NOT NULL DEFAULT 'confirm', -- auto | confirm | disabled
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mcp_audit_logs (
    id TEXT PRIMARY KEY,
    client_name TEXT,
    tool_name TEXT NOT NULL,
    arguments_redacted_json TEXT NOT NULL,
    approval_outcome TEXT NOT NULL CHECK (approval_outcome IN ('auto', 'allow_once', 'always_allow', 'denied', 'timeout_denied', 'disabled')),
    status TEXT NOT NULL,                    -- ok | error
    duration_ms INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_mcp_audit_created ON mcp_audit_logs(created_at DESC);

-- 8. Built-in AI Memory (FTS5 List, Revisions, Diff & Linked Memories — 24)
CREATE TABLE IF NOT EXISTS ai_memories (
    id TEXT PRIMARY KEY,
    scope TEXT NOT NULL DEFAULT 'project',   -- global | project
    project_path TEXT,                       -- NULL jika global
    category TEXT NOT NULL,                  -- preference | fact | decision | procedure | status | observation | note
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    tags_json TEXT NOT NULL DEFAULT '[]',
    source_agent TEXT,
    is_pinned INTEGER NOT NULL DEFAULT 0,
    revision INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS ai_memories_fts USING fts5(
    title,
    content,
    tags_json,
    category,
    content='ai_memories',
    content_rowid='rowid',
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS ai_memories_ai AFTER INSERT ON ai_memories BEGIN
    INSERT INTO ai_memories_fts(rowid, title, content, tags_json, category)
    VALUES (new.rowid, new.title, new.content, new.tags_json, new.category);
END;

CREATE TRIGGER IF NOT EXISTS ai_memories_ad AFTER DELETE ON ai_memories BEGIN
    INSERT INTO ai_memories_fts(ai_memories_fts, rowid, title, content, tags_json, category)
    VALUES ('delete', old.rowid, old.title, old.content, old.tags_json, old.category);
END;

CREATE TRIGGER IF NOT EXISTS ai_memories_au AFTER UPDATE ON ai_memories BEGIN
    INSERT INTO ai_memories_fts(ai_memories_fts, rowid, title, content, tags_json, category)
    VALUES ('delete', old.rowid, old.title, old.content, old.tags_json, old.category);
    INSERT INTO ai_memories_fts(rowid, title, content, tags_json, category)
    VALUES (new.rowid, new.title, new.content, new.tags_json, new.category);
END;

CREATE TABLE IF NOT EXISTS ai_memory_revisions (
    id TEXT PRIMARY KEY,
    memory_id TEXT NOT NULL REFERENCES ai_memories(id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    edited_by TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ai_memory_links (
    id TEXT PRIMARY KEY,
    source_memory_id TEXT NOT NULL REFERENCES ai_memories(id) ON DELETE CASCADE,
    target_memory_id TEXT NOT NULL REFERENCES ai_memories(id) ON DELETE CASCADE,
    relation_type TEXT NOT NULL DEFAULT 'related', -- related | supersedes | depends_on
    UNIQUE(source_memory_id, target_memory_id, relation_type)
);
