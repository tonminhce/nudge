# Runtime proof — the loops run only in `nudge-worker`

Run 2026-12-03T10:45Z on branch `feature/wf-mount` (Cargo root `<worktree>/rust`), after
`/tmp/gate-batchN-done` appeared (the batch N harness had earlier been SIGTERM'd, so the marker was
late, not absent-by-design). Two real processes, one fresh DB, one dedicated redis index.

## rc markers

Each leg echoes its own marker; `out/rc.txt` holds the script's exit code. The verdicts below come
from `out/worker.log` and `out/server.log`, not from that exit code.

```
build_rc=0        cargo build -j 2 -p nudge-server --bin nudge-server --bin nudge-worker
legA_RC=0         LEG A PASS
legB_RC=CAPTURED  best-effort snapshot (see ceiling below)
SCRIPT_RC=0
```

Environment: `db=nudge_wf_mount_50812` on `127.0.0.1:5444`, `redis=redis://127.0.0.1:6379/14`,
`port=3071` (3040 untouched, chosen free via `/usr/sbin/lsof -nP -iTCP -sTCP:LISTEN`),
`CARGO_TARGET_DIR=/tmp/nudge-target-wf-mount`, `APP_SECRET` in a `0600` file and never printed.
Raw artifacts: `rc.txt`, `worker.log`, `server.log`, `worker-mount-lines.log`, `build.log`,
`commands.txt`, `summary.txt`, `legB-*.txt`.

## Leg A — consume matrix, observed in the running processes (authoritative)

`nudge-worker` (`run_worker` → `consumers::start` → `install(state, true)`), from `worker.log`:

```
nudge_server::consumers: email delivery worker installed
nudge_server::consumers: the durable email handler is registered
nudge_server::consumers: webhook dispatcher installed
nudge_server::consumers: the durable webhook batch handlers are registered
nudge_server::consumers: workflow trigger dispatcher installed        <- consumers.rs:74
nudge_server: nudge worker consuming queues=["webhook-queue", "email-queue"]   <- lib.rs:87
```

`nudge-server` (`run_api` → `register_producers` → `install(state, false)`), from `server.log` —
the whole log, minus sqlx notices:

```
nudge_server::email::service: email driver configured driver="LOGGER" ...
nudge_server: nudge server listening port=3071
```

`grep -c "workflow trigger dispatcher installed" server.log` → **0**, and the same count against
`worker.log` → **1**. That is the consume matrix proven in two live processes: the line at
`consumers.rs:74` prints only inside `if install(state, true)`, and that same call is what spawns
the four loops synchronously before returning (`dispatcher.rs:703-706`). The API process never
takes that branch, so it never spawns `run_workflow_wake_job_consumer` or
`run_overdue_wake_up_sweeper`.

Secondary detail from the same log: the worker's durable `QueueWorker` registers only
`["webhook-queue", "email-queue"]`. The workflow run and wake queues are not registered queues —
they are serviced by the four spawned loops, so a process that does not spawn them cannot advance a
workflow at all, not merely miss the wake leg. Consequence for the fix: adding a `worker` service is
sufficient for WAIT/wake, and there is no second queue-driven path to fall back on.

## Leg B — what it shows, and the ceiling

The server process signed up a workspace (`14ee3901-cdd8-4423-8a2b-6c357a6bb482`, kept in
`out/workspace-id.txt`) and the snapshots read `core."pendingWakeUp"` count = **0** and
`HKEYS nudge:workflow:wake:v1:jobs` = **empty** (`nudge:workflow:wake:v1:due` too), with the worker
idle-consuming. No real WAIT run was driven to completion, so this leg is a snapshot of the wire
shape — queue key names and row columns — not a resume proof.

Why the resume itself is not claimed here:

- The reference at `:3001` refuses introspection credential-less and holds 0 `workflowRun` /
  0 `pendingWakeUp` rows anywhere (recorded by the `workflow-wake` lane), so there is no two-sided
  live WAIT to capture read-only.
- The port's own behavioural resume is covered by the hand-call `db_tests` (`wake.rs:720`,
  `wake.rs:798`, `wake.rs:870`) — which is exactly the gap this lane set out to expose: those tests
  prove the pipeline logic without ever spawning a loop.
- Driving a full WAIT through the live engine (create object metadata, create+activate a workflow
  with a WAIT/TIME step, trigger it, then watch the worker claim the row) is the remaining work and
  is part of task #247's fix-and-prove scope, not a mount question. `HANDOFF.md` records the exact
  step payload and cadence for it.

Reproduce with `bash rust/parity/workflow-mount/run-mount-and-resume.sh` (the script now drops its
own scratch DB on exit).

## Verdict this supports

The WAIT-resume loops exist and demonstrably start, but only in `nudge-worker`. Nothing shipped
launches that binary — `rust/infra/Dockerfile:5,15,20` builds/copies/executes only `nudge-server`,
`docker-compose.prod.yml` declares only a `server` service, `rust/tools/test-workspace.sh:163` and
`.github/workflows/ci.yml:161,174` start only `nudge-server`. So in the app as deployed by this
repo, a WAIT step enqueues into `nudge:workflow:wake:v1` and is never drained. The fix is to launch
the worker; exact patch in `HANDOFF.md`.
