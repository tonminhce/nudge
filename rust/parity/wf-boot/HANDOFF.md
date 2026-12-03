# HANDOFF — the parts of #242 this lane cannot own

`feature/wf-boot` owns `rust/infra/**`, `rust/crates/server/src/consumers.rs` (append-only test module)
and `rust/parity/wf-boot/**`. Everything below touches a file some other lane or the batch owner holds.

## 1. The canonical harness boots only the API

`rust/tools/test-workspace.sh:163` starts `./target/debug/nudge-server`; `:130` already builds the whole
package, so `./target/debug/nudge-worker` exists in the same target directory and is simply never run.
Consequence: no automated test ever spawns the workflow wake loops, and the `db_tests` in
`workflow/wake.rs` pass by calling `drain_workflow_wake_queue` / `sweep_overdue_wake_ups` directly.

Boot the worker next to the server for the harness leg, mirroring
`rust/parity/events/run-port-queue-job-capture.sh:22,26`:

```bash
NODE_PORT="$port" SERVER_URL="$server_url" FRONTEND_URL="$server_url" \
  PG_DATABASE_URL="$database_url" REDIS_URL="$server_redis_url" \
  ./target/debug/nudge-worker >"$worker_log" 2>&1 &
worker_pid="$!"
```

with `worker_pid` added to the existing `cleanup()` trap and the mount line asserted before any test
target runs:

```bash
wait_for_log "$worker_log" "workflow trigger dispatcher installed" || {
  printf 'The worker never mounted the workflow consumer as a consumer\n' >&2; exit 1; }
```

Same for `.github/workflows/ci.yml:161` if a job is meant to exercise the loops.

## 2. Ledger text

Staged in `rust/parity/wf-boot/LEDGER.md` — `rust/parity/RESUME-2026-12-03.md:140` keeps
`UI_PARITY.md`/`FEATURE-PARITY.md` with the batch owner, so this lane appended nothing there.

## 3. Decision the batch owner owes

Two-process prod topology (server + worker), matching the reference's queue-worker split, is what this
branch assumes. If a single-process deploy is intended instead, the loops have to spawn from
`run_api` (`lib.rs:34`), which diverges from the reference and double-processes every queue when both
processes do run — `feature/wf-mount` reached the same conclusion in its `HANDOFF.md`.
