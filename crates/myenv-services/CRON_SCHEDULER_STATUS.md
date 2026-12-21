# Phase 5 cron scheduler: integration blockers

This branch is based on persistence commit `778e1dd7791d29c5a767df7ed477ea5125904050` (itself based on the confirmed `prod@369847b`). It does **not** enable a scheduler, launch a process, or expose a Tauri command. `cron_output::CronOutputTail` is an independent, bounded in-memory building block only; it is not wired to persistence or process pipes. It retains unredacted, potentially sensitive bytes, provides no zeroization, and must not be logged, broadcast, or shown to frontend by default.

## Time and activation: not yet specified

The roadmap gives cron examples and UTC persisted timestamps, but does not define a schedule timezone, the accepted cron grammar/day-of-month versus day-of-week semantics, or DST behavior. No timezone or DST interpretation is implemented or selected here. Product must decide local vs explicit zone, DST gaps and repeated times, behavior after zone changes, missed ticks on startup/sleep and clock jumps, and whether previously enabled jobs require reactivation. Until these decisions and validation exist, the scheduler must remain disabled, including for existing `enabled=true` jobs. Persistence RFC3339 UTC timestamps describe instants, not the zone in which schedules are interpreted.

## Lifecycle and security: required, not implemented

- Claim with `start_run` and validate the returned snapshot for **each** execution, including older jobs. Only a successful claim plus all security checks can allow spawn; on validation/spawn failure, record a failed run, with sanitized errors. Persistence stores configuration and does not enforce security.
- Launch must be a verified direct executable plus argv under a non-elevated current-user token, with `CREATE_NO_WINDOW`, no shell or helper route, and process-tree ownership in a Windows Job Object. Validate the resolved executable identity, not just an input spelling, and make validation-to-spawn and Job Object assignment safe against races. Existing `ProcessSupervisor::spawn_managed` discards stdout/stderr and assigns the job after spawn; these gaps must be addressed before claiming full cron compliance.
- Drain stdout and stderr concurrently to avoid pipe deadlocks, enforce bounded retention, and define inter-stream ordering. Output is sensitive; no implicit redaction is provided. `CronOutputTail` is per-stream and does not choose ordering or a frontend disclosure policy.
- On quit, prevent new claims/launches, stop and reap process trees, persist outcomes, and handle failures fail-closed. Recovery must not mark runs finished until old processes are known stopped. Exact timeouts, cancellation, retries, overlapping jobs, and history semantics require agreement.
- `sites` deletion currently cascades through jobs and runs, bypassing the direct job-delete guard. A shared scheduler/site-delete lifecycle guard and an atomic database check are needed to prevent claim/launch/delete races. No such integration is provided here.

No Rust compile, formatter, Windows process, token, Job Object, scheduler, or integration test has been run in this environment. Final behavior is subject to product and platform agreement, then targeted and final verification.
