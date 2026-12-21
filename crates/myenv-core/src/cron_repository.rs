//! Persistence only for Phase 5 cron jobs and run history. This module never executes jobs.

use crate::error::{ErrorCode, MyEnvError, MyEnvResult};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

pub const MAX_RUN_HISTORY_LIMIT: u32 = 500;
pub const MAX_OUTPUT_TAIL_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CronJobInput {
    pub site_id: Option<String>,
    pub name: String,
    pub executable: String,
    pub args: Vec<String>,
    pub working_dir: String,
    pub schedule_expr: String,
    pub template_kind: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CronJob {
    pub id: String,
    pub site_id: Option<String>,
    pub name: String,
    pub executable: String,
    pub args: Vec<String>,
    pub working_dir: String,
    pub schedule_expr: String,
    pub template_kind: Option<String>,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub last_status: Option<String>,
    pub next_run_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CronRun {
    pub id: String,
    pub job_id: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub exit_code: Option<i64>,
    pub duration_ms: Option<i64>,
    pub output_tail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedCronRun {
    pub job: CronJob,
    pub run: CronRun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    Ok,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishRunInput {
    pub outcome: RunOutcome,
    pub exit_code: Option<i64>,
    pub duration_ms: i64,
    pub output_tail: Option<String>,
}

fn invalid(message: impl Into<String>) -> MyEnvError {
    MyEnvError::new(ErrorCode::ErrConfigSyntaxInvalid, message)
}

fn sql_error(context: &str, error: rusqlite::Error) -> MyEnvError {
    MyEnvError::internal(format!("{context}: {error}"))
}

fn ensure_foreign_keys(conn: &Connection) -> MyEnvResult<()> {
    let enabled: i64 = conn
        .pragma_query_value(None, "foreign_keys", |row| row.get(0))
        .map_err(|e| sql_error("Reading SQLite foreign_keys pragma", e))?;
    if enabled != 1 {
        return Err(MyEnvError::internal("Cron persistence requires SQLite foreign_keys=ON"));
    }
    Ok(())
}

fn now() -> String {
    crate::utc_now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn validate_input(input: &CronJobInput) -> MyEnvResult<()> {
    for (name, value) in [
        ("name", input.name.as_str()),
        ("executable", input.executable.as_str()),
        ("working_dir", input.working_dir.as_str()),
        ("schedule_expr", input.schedule_expr.as_str()),
    ] {
        if value.trim().is_empty() || value.contains('\0') {
            return Err(invalid(format!("{name} must be nonempty and contain no NUL")));
        }
    }
    if input.args.iter().any(|arg| arg.contains('\0'))
        || input.site_id.as_ref().is_some_and(|v| v.trim().is_empty() || v.contains('\0'))
        || input.template_kind.as_ref().is_some_and(|v| v.contains('\0'))
    {
        return Err(invalid("Cron arguments and optional fields cannot contain NUL; site_id cannot be empty"));
    }
    Ok(())
}

fn map_job(row: &rusqlite::Row<'_>) -> rusqlite::Result<CronJob> {
    let args_json: String = row.get(4)?;
    let args = serde_json::from_str(&args_json).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(4, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(CronJob {
        id: row.get(0)?, site_id: row.get(1)?, name: row.get(2)?,
        executable: row.get(3)?, args, working_dir: row.get(5)?,
        schedule_expr: row.get(6)?, template_kind: row.get(7)?,
        enabled: row.get::<_, i64>(8)? != 0, last_run_at: row.get(9)?,
        last_status: row.get(10)?, next_run_at: row.get(11)?, created_at: row.get(12)?,
    })
}

fn map_run(row: &rusqlite::Row<'_>) -> rusqlite::Result<CronRun> {
    Ok(CronRun {
        id: row.get(0)?, job_id: row.get(1)?, started_at: row.get(2)?,
        finished_at: row.get(3)?, exit_code: row.get(4)?, duration_ms: row.get(5)?,
        output_tail: row.get(6)?,
    })
}

const JOB_COLUMNS: &str = "id, site_id, name, executable, args_json, working_dir, schedule_expr, template_kind, enabled, last_run_at, last_status, next_run_at, created_at";
const RUN_COLUMNS: &str = "id, job_id, started_at, finished_at, exit_code, duration_ms, output_tail";

/// Creates a job. Schedule syntax, executable safety and launch policy belong to the caller.
pub fn create_job(conn: &Connection, input: &CronJobInput) -> MyEnvResult<CronJob> {
    ensure_foreign_keys(conn)?;
    validate_input(input)?;
    let id = crate::new_uuid_v4().to_string();
    let args_json = serde_json::to_string(&input.args)?;
    conn.execute(
        "INSERT INTO cron_jobs (id, site_id, name, executable, args_json, working_dir, schedule_expr, template_kind, enabled, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![id, input.site_id, input.name, input.executable, args_json, input.working_dir, input.schedule_expr, input.template_kind, input.enabled as i64, now()],
    ).map_err(|e| sql_error("Creating cron job", e))?;
    get_job(conn, &id)?.ok_or_else(|| MyEnvError::internal("Created cron job disappeared"))
}

/// Replaces editable fields only; existing run metadata is preserved. Returns false if absent.
pub fn update_job(conn: &Connection, id: &str, input: &CronJobInput) -> MyEnvResult<bool> {
    ensure_foreign_keys(conn)?;
    validate_input(input)?;
    let args_json = serde_json::to_string(&input.args)?;
    let changed = conn.execute(
        "UPDATE cron_jobs SET site_id=?1, name=?2, executable=?3, args_json=?4, working_dir=?5, schedule_expr=?6, template_kind=?7, enabled=?8, next_run_at=NULL WHERE id=?9",
        params![input.site_id, input.name, input.executable, args_json, input.working_dir, input.schedule_expr, input.template_kind, input.enabled as i64, id],
    ).map_err(|e| sql_error("Updating cron job", e))?;
    Ok(changed == 1)
}

pub fn get_job(conn: &Connection, id: &str) -> MyEnvResult<Option<CronJob>> {
    conn.query_row(&format!("SELECT {JOB_COLUMNS} FROM cron_jobs WHERE id=?1"), [id], map_job)
        .optional().map_err(|e| sql_error("Reading cron job", e))
}

pub fn list_jobs(conn: &Connection) -> MyEnvResult<Vec<CronJob>> {
    let mut stmt = conn.prepare(&format!("SELECT {JOB_COLUMNS} FROM cron_jobs ORDER BY created_at, id"))
        .map_err(|e| sql_error("Preparing cron jobs query", e))?;
    let rows = stmt.query_map([], map_job).map_err(|e| sql_error("Querying cron jobs", e))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| sql_error("Decoding cron jobs", e))
}

/// Deletes a stopped job and its history. Running jobs must be finished first.
pub fn delete_job(conn: &Connection, id: &str) -> MyEnvResult<bool> {
    ensure_foreign_keys(conn)?;
    let changed = conn.execute("DELETE FROM cron_jobs WHERE id=?1 AND (last_status IS NULL OR last_status != 'running')", [id])
        .map_err(|e| sql_error("Deleting cron job", e))?;
    if changed == 0 && get_job(conn, id)?.is_some() {
        return Err(invalid("Cannot delete a running cron job"));
    }
    Ok(changed == 1)
}

/// The scheduler supplies the next occurrence; None clears it. Times are stored as UTC RFC3339.
pub fn set_next_run_at(conn: &Connection, id: &str, value: Option<&str>) -> MyEnvResult<bool> {
    ensure_foreign_keys(conn)?;
    let normalized = value.map(|v| {
        chrono::DateTime::parse_from_rfc3339(v)
            .map(|dt| dt.with_timezone(&chrono::Utc).to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
            .map_err(|_| invalid("next_run_at must be RFC3339"))
    }).transpose()?;
    let changed = conn.execute("UPDATE cron_jobs SET next_run_at=?1 WHERE id=?2", params![normalized, id])
        .map_err(|e| sql_error("Setting next cron run", e))?;
    Ok(changed == 1)
}

/// Atomically claims an enabled, idle job and inserts an unfinished run.
pub fn start_run(conn: &mut Connection, job_id: &str) -> MyEnvResult<StartedCronRun> {
    ensure_foreign_keys(conn)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| sql_error("Starting cron transaction", e))?;
    let started_at = now();
    let changed = tx.execute(
        "UPDATE cron_jobs SET last_status='running', last_run_at=?1 WHERE id=?2 AND enabled=1 AND (last_status IS NULL OR last_status != 'running')",
        params![started_at, job_id],
    ).map_err(|e| sql_error("Claiming cron job", e))?;
    if changed != 1 {
        return Err(invalid("Cron job does not exist, is disabled, or is already running"));
    }
    let id = crate::new_uuid_v4().to_string();
    tx.execute("INSERT INTO cron_runs (id, job_id, started_at) VALUES (?1, ?2, ?3)", params![id, job_id, started_at])
        .map_err(|e| sql_error("Creating cron run", e))?;
    let run = CronRun { id, job_id: job_id.to_owned(), started_at, finished_at: None, exit_code: None, duration_ms: None, output_tail: None };
    let job = get_job(&tx, job_id)?.ok_or_else(|| MyEnvError::internal("Claimed cron job disappeared"))?;
    tx.commit().map_err(|e| sql_error("Committing cron run", e))?;
    Ok(StartedCronRun { job, run })
}

/// Reconciles stale running jobs after an unclean shutdown. The caller must first
/// ensure the scheduler is stopped and no previous execution can still be active.
pub fn recover_interrupted_runs(conn: &mut Connection) -> MyEnvResult<(usize, usize)> {
    ensure_foreign_keys(conn)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| sql_error("Starting cron recovery transaction", e))?;
    let runs = tx.execute(
        "UPDATE cron_runs SET finished_at=?1, exit_code=NULL, duration_ms=NULL WHERE finished_at IS NULL AND job_id IN (SELECT id FROM cron_jobs WHERE last_status='running')",
        [now()],
    ).map_err(|e| sql_error("Recovering interrupted cron runs", e))?;
    let jobs = tx.execute("UPDATE cron_jobs SET last_status='failed' WHERE last_status='running'", [])
        .map_err(|e| sql_error("Recovering interrupted cron jobs", e))?;
    tx.commit().map_err(|e| sql_error("Committing cron recovery", e))?;
    Ok((jobs, runs))
}

fn bounded_tail(value: &str) -> String {
    let mut start = value.len().saturating_sub(MAX_OUTPUT_TAIL_BYTES);
    while !value.is_char_boundary(start) { start += 1; }
    value[start..].to_owned()
}

/// Atomically finishes exactly one open run and updates the job's last status.
pub fn finish_run(conn: &mut Connection, run_id: &str, input: &FinishRunInput) -> MyEnvResult<CronRun> {
    ensure_foreign_keys(conn)?;
    if input.duration_ms < 0 { return Err(invalid("duration_ms cannot be negative")); }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| sql_error("Starting finish-run transaction", e))?;
    let run = get_run(&tx, run_id)?.ok_or_else(|| invalid("Cron run does not exist"))?;
    if run.finished_at.is_some() { return Err(invalid("Cron run is already finished")); }
    let status = match input.outcome { RunOutcome::Ok => "ok", RunOutcome::Failed => "failed" };
    let changed = tx.execute(
        "UPDATE cron_jobs SET last_status=?1 WHERE id=?2 AND last_status='running' AND last_run_at=?3",
        params![status, run.job_id, run.started_at],
    ).map_err(|e| sql_error("Finishing cron job", e))?;
    if changed != 1 { return Err(invalid("Cron job is not running this run")); }
    let output = input.output_tail.as_deref().map(bounded_tail);
    tx.execute("UPDATE cron_runs SET finished_at=?1, exit_code=?2, duration_ms=?3, output_tail=?4 WHERE id=?5 AND finished_at IS NULL",
        params![now(), input.exit_code, input.duration_ms, output, run_id])
        .map_err(|e| sql_error("Finishing cron run", e))?;
    let result = get_run(&tx, run_id)?.ok_or_else(|| MyEnvError::internal("Finished cron run disappeared"))?;
    tx.commit().map_err(|e| sql_error("Committing finished cron run", e))?;
    Ok(result)
}

pub fn get_run(conn: &Connection, id: &str) -> MyEnvResult<Option<CronRun>> {
    conn.query_row(&format!("SELECT {RUN_COLUMNS} FROM cron_runs WHERE id=?1"), [id], map_run)
        .optional().map_err(|e| sql_error("Reading cron run", e))
}

/// Returns the most recent runs for one job, capped to prevent unbounded history reads.
pub fn list_runs(conn: &Connection, job_id: &str, limit: u32) -> MyEnvResult<Vec<CronRun>> {
    if limit == 0 || limit > MAX_RUN_HISTORY_LIMIT { return Err(invalid("Run history limit must be between 1 and 500")); }
    let mut stmt = conn.prepare(&format!("SELECT {RUN_COLUMNS} FROM cron_runs WHERE job_id=?1 ORDER BY started_at DESC, rowid DESC LIMIT ?2"))
        .map_err(|e| sql_error("Preparing cron history", e))?;
    let rows = stmt.query_map(params![job_id, i64::from(limit)], map_run)
        .map_err(|e| sql_error("Querying cron history", e))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| sql_error("Decoding cron history", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::sqlite_runner::run_migrations_in_memory;

    fn sample_job() -> CronJobInput {
        CronJobInput { site_id: None, name: "Example".into(), executable: r"C:\Program Files\PHP\php.exe".into(),
            args: vec!["artisan".into(), "queue:work".into(), "two words".into()], working_dir: r"C:\Sites\app".into(),
            schedule_expr: "* * * * *".into(), template_kind: Some("laravel".into()), enabled: true }
    }

    #[test]
    fn crud_and_run_history_are_atomic() {
        let mut conn = run_migrations_in_memory().unwrap();
        let input = sample_job();
        let job = create_job(&conn, &input).unwrap();
        assert_eq!(job.args, input.args);
        assert_eq!(list_jobs(&conn).unwrap().len(), 1);
        let run = start_run(&mut conn, &job.id).unwrap().run;
        assert!(start_run(&mut conn, &job.id).is_err());
        assert!(delete_job(&conn, &job.id).is_err());
        let done = FinishRunInput { outcome: RunOutcome::Ok, exit_code: Some(0), duration_ms: 12, output_tail: Some("done".into()) };
        assert!(finish_run(&mut conn, &run.id, &done).unwrap().finished_at.is_some());
        assert!(finish_run(&mut conn, &run.id, &done).is_err());
        assert_eq!(get_job(&conn, &job.id).unwrap().unwrap().last_status.as_deref(), Some("ok"));
        assert_eq!(list_runs(&conn, &job.id, 10).unwrap().len(), 1);
        assert!(delete_job(&conn, &job.id).unwrap());
        assert!(get_run(&conn, &run.id).unwrap().is_none());
    }

    #[test]
    fn recovers_interrupted_runs_and_allows_a_new_run() {
        let mut conn = run_migrations_in_memory().unwrap();
        let job = create_job(&conn, &sample_job()).unwrap();
        let old = start_run(&mut conn, &job.id).unwrap().run;
        assert_eq!(recover_interrupted_runs(&mut conn).unwrap(), (1, 1));
        assert_eq!(recover_interrupted_runs(&mut conn).unwrap(), (0, 0));
        let recovered = get_run(&conn, &old.id).unwrap().unwrap();
        assert!(recovered.finished_at.is_some());
        assert_eq!(recovered.exit_code, None);
        assert_eq!(get_job(&conn, &job.id).unwrap().unwrap().last_status.as_deref(), Some("failed"));
        assert!(start_run(&mut conn, &job.id).is_ok());
    }

    #[test]
    fn validates_limits_foreign_keys_and_utf8_tail() {
        let mut conn = run_migrations_in_memory().unwrap();
        let mut input = sample_job();
        input.site_id = Some("missing".into());
        assert!(create_job(&conn, &input).is_err());
        input.site_id = None;
        let job = create_job(&conn, &input).unwrap();
        assert!(list_runs(&conn, &job.id, 0).is_err());
        let run = start_run(&mut conn, &job.id).unwrap().run;
        let done = FinishRunInput { outcome: RunOutcome::Failed, exit_code: None, duration_ms: 1, output_tail: Some("é".repeat(MAX_OUTPUT_TAIL_BYTES)) };
        let saved = finish_run(&mut conn, &run.id, &done).unwrap();
        assert!(saved.output_tail.unwrap().len() <= MAX_OUTPUT_TAIL_BYTES);
        assert_eq!(get_job(&conn, &job.id).unwrap().unwrap().last_status.as_deref(), Some("failed"));
    }
}
