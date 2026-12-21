# Phase 5 cron lifecycle and non-shell review

This is a design and verification note, **not an implemented lifecycle guard, scheduler, launch policy, or IPC contract**. Branch base: `47de4700f764b9eb7c8a7772134daedf4651a492` (scheduler output building block), whose parent is persistence `778e1dd7791d29c5a767df7ed477ea5125904050`. The scheduler remains disabled; existing enabled jobs must not be executed until product and security prerequisites are resolved.

## Verified risk: site deletion cascades past the job guard

- `SiteOrchestrator::delete_site` currently stops matching supervised site processes, ignores stop errors, removes VHosts, and then executes `DELETE FROM sites`. It does not coordinate with cron runs.
- The initial SQLite schema declares `cron_jobs.site_id REFERENCES sites(id) ON DELETE CASCADE` and `cron_runs.job_id REFERENCES cron_jobs(id) ON DELETE CASCADE`. The persistence `delete_job` guard does not intercept a parent site delete.
- A local Python/SQLite schema-only experiment inserted a site, a cron job marked `running`, and its unfinished run. `DELETE FROM sites` succeeded and cascaded both rows. It did **not** execute Rust or launch a process.
- A late `BEFORE DELETE` database guard alone is insufficient: the current site deletion code has already stopped processes and removed VHost files before reaching SQL. A rejection there can leave the site record intact but its artifacts already modified. A pre-check alone is also insufficient because a new claim/launch can race after the check.

## Guard contract to design jointly with platform/site owners

1. Coordinate site deletion with every claim-to-spawn path. Before irreversible filesystem/process effects, prevent new claims and launches for the site, including a claim already committed but not yet spawned. The design must state whether multiple MyEnv instances/connections are supported and how exclusion works across them; a process-local mutex alone is not a cross-process guarantee.
2. Under that exclusion, stop and reap any relevant active process **trees** and verify termination. On unknown status, stop failure, database failure, or inability to establish exclusivity, fail closed. Never infer termination merely from a persisted `last_status`.
3. Make the final running/unfinished-run check and site deletion transactionally consistent with claim operations. Decide rollback/compensation or reordering for VHost and other filesystem changes; SQLite rollback does not restore files or restart processes.
4. Preserve run history or explicitly agree to its deletion via cascade. Deletion, shutdown, crash recovery, edits/disable during execution, and repeat-run behavior require one coherent lifecycle and user-facing contract. The current schema cannot independently encode the outcome/recovery reason of every historical run.
5. Recovery may finish stale rows only after old process trees are known stopped. Persisted job `enabled` does not prove the job is safe to launch. All existing and new snapshots must be revalidated before execution.

These are acceptance requirements, not a selected locking design. Implement only after the platform/site ownership and scheduler/process ownership are coordinated and tested together.

## Non-shell execution: known gaps and boundaries

The roadmap requires direct executable plus explicit argv, no shell/helper, a standard unprivileged user token, `CREATE_NO_WINDOW`, and Windows Job Object lifecycle. Existing `NonShellCommand` is a useful syntactic check, **not complete authorization**: the command builder falls back to the provided path when `is_file()` is false (including executable lookup), and its verified-file handle is not held through the later spawn. It also does not by itself prove the process token, block all routes to helper mode, or prevent behavior of arbitrary child programs. Resolved identity/aliases, runtime interpreters and permitted arguments need an explicit threat model compatible with required PHP/Node use cases. Errors, arguments, executable paths, and output may all contain secrets.

Existing `ProcessSupervisor::spawn_managed` discards stdout/stderr and assigns the Job Object after spawning. Before declaring cron launch safe, design bounded concurrent draining, sanitized error reporting, verifiable token and executable identity, a safe create/assign/start sequence, complete process-tree cleanup, and behavior on each failure. Do not route user jobs through `--helper` or treat truncation as redaction.

## Product decisions remain pending

Frontend suggested, **without approval**, five-field cron, computer-local timezone, skipping DST gaps, running a repeated local time once, not replaying missed runs after shutdown/sleep, and reactivation of older enabled jobs. No such behavior is implemented or adopted here. If approved, the repeated-time occurrence (first or second), schedule grammar details including day-of-month/day-of-week, behavior when system timezone changes, and user notification/activation flow still require clarification.

## Verification required before activation

- Unit/contract tests for parsing, secure command construction, redacted errors, and claim/start/finish transitions, plus per-connection SQLite foreign keys.
- Concurrent and crash/failure tests covering site delete versus claim, claim-before-spawn, running process trees, failed stop, rollback/compensation, duplicate triggers, restart recovery and existing enabled jobs.
- Real Windows tests for normal-user token, executable/path aliases and swap resistance, Job Object assignment/cleanup, bounded stdout/stderr drain, and `CREATE_NO_WINDOW`; verify no helper path or inherited elevated token.
- Obtain the final timezone/DST/missed-run decisions before implementing or enabling scheduling. Keep scheduler and UI claims fail-closed until integration and security review pass.

Local environment lacked `cargo`, `rustc`, and `rustfmt`; no Rust code was built or executed for this review. Comprehensive tests remain deferred to the final phase.
