# Cross-platform subprocess isolation and pipe draining

`ProcessBudget` contains timed-out subprocesses (such as shell custom widgets or `git`) and prevents pipe deadlocks across Unix and Windows:

- **Unix process-group containment**: Commands spawn with `process_group(0)`, making the child's PID its PGID so `kill(-pgid, SIGKILL)` terminates processes that remain in that group (descendants that explicitly call `setsid`/`setpgid` can leave the group).
- **Windows Job Object containment**: Commands spawn via `std::process::Command` with `CREATE_SUSPENDED`, are assigned to a `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` Job Object before executing (so immediate children inherit the job), and then have the first thread reported for that PID resumed via `CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)` (assumed to be the sole initial thread of a newly spawned suspended process).
- **Drain stdout past capture cap**: The stdout reader thread keeps draining until EOF even after retaining `output_limit` bytes so verbose children do not block on a full pipe buffer and can exit cleanly.

## Considered Options

Calling `CreateProcessW` directly with `PROC_THREAD_ATTRIBUTE_JOB_LIST` or reading `PROCESS_INFORMATION.hThread` avoids the thread snapshot, but would require reimplementing `std::process::Command`'s Windows argv quoting, `PATH` resolution, environment encoding, and stdio handle inheritance.

Verified by `tests/custom_widgets.rs` and `tests/mcp_codex.rs`.
