# HANDOFF — launch `nudge-worker` so the WAIT-resume loops run in deployment

Lane `wf-mount` owns `workflow/**`, `lib.rs`, `parity/workflow-mount/**`. It does **not** own
`rust/infra/**`, so the deployment fix is handed off here with exact patches. Do not change the
consume=false mount in `lib.rs`/`consumers.rs` — that would make the API drain queues and diverge
from Twenty's separate gateway/worker topology, and double-process jobs if both processes ever run.

The code mount is correct: `consumers::start` → `install(state, true)` spawns the loops
(`consumers.rs:73`, `dispatcher.rs:703-706`). The gap is that no deployed process runs that path.

## Fix 1 — Dockerfile: build and ship both binaries

`rust/infra/Dockerfile:5` currently: `RUN cargo build --release -p nudge-server`
`cargo build -p nudge-server` already builds every `[[bin]]` in the package, so `nudge-worker` is
produced in the build stage; only the copy step omits it. Add one COPY line after
`rust/infra/Dockerfile:15`:

```dockerfile
COPY --from=build /build/target/release/nudge-worker /usr/local/bin/nudge-worker
```

(The `nudge-server` ENTRYPOINT line stays; the worker is launched as its own service, not by
overriding the entrypoint.)

## Fix 2 — prod compose: add a `worker` service

In `rust/infra/docker-compose.prod.yml`, under `services:` (alongside `server:` at `:17`), add a
service that runs the same image with the worker binary. It needs the DB + redis env but NOT the
public port (it is a consumer, not a listener):

```yaml
  worker:
    build:
      context: ../..
      dockerfile: rust/infra/Dockerfile
    command: ["nudge-worker"]
    volumes: [file-storage:/var/lib/nudge-storage]
    depends_on:
      db:
        condition: service_healthy
      redis:
        condition: service_started
    environment:
      NODE_ENV: production
      SERVER_URL: ${SERVER_URL:?set SERVER_URL}
      FRONTEND_URL: ${FRONTEND_URL:?set FRONTEND_URL}
      PG_DATABASE_URL: postgres://postgres:${POSTGRES_PASSWORD}@db:5432/default
      REDIS_URL: redis://redis:6379
      APP_SECRET: ${APP_SECRET:?set APP_SECRET}
      ENCRYPTION_KEY: ${ENCRYPTION_KEY:-}
      FILE_TOKEN_EXPIRES_IN: ${FILE_TOKEN_EXPIRES_IN:-1d}
      STORAGE_LOCAL_PATH: /var/lib/nudge-storage
```

`command: ["nudge-worker"]` overrides the `ENTRYPOINT ["nudge-server"]`
(`Dockerfile:20`) so the container execs `nudge-worker` → `run_worker()` (`lib.rs:71`) →
`consumers::start` (`lib.rs:85`) → `install(state, true)` (`consumers.rs:73`) → the four loops
spawn (`dispatcher.rs:703-706`).

## Fix 3 — canonical harness + a real resume assertion (this lane can do)

`rust/tools/test-workspace.sh:163` boots only `./target/debug/nudge-server`. To exercise the loops
in the harness, the events lane's two-process pattern already exists
(`rust/parity/events/run-port-queue-job-capture.sh:22,26` builds and launches `nudge-worker`). This
lane ships an equivalent two-process proof under
`rust/parity/workflow-mount/run-mount-and-resume.sh` (startup-log leg + live WAIT resume). Keep it a
parity capture, not a change to the canonical harness, unless the batch owner wants the worker added
to the default server boot leg.

## Decision needed from the batch owner

- Confirm the intended prod topology is two-process (server + worker), matching Twenty. If so,
  apply Fix 1 + Fix 2.
- If a single-process deploy is intended instead, the loops must be spawned from `run_api` — but
  that diverges from the reference and risks double-consumption; prefer the worker service.

## What #247 inherits

- Proven (Leg A, `legA_RC=0`, see `RUNTIME-PROOF.md`): launching `nudge-worker` takes the
  consume=true branch, so applying Fix 1 + Fix 2 is sufficient to make the loops run in
  deployment. No code change in `workflow/**` or `lib.rs` is needed for the mount.
- Not yet proven: an engine-driven WAIT resumed across the two processes. `run-mount-and-resume.sh`
  currently snapshots the wake queue instead of driving a run. To close it, create and activate a
  workflow whose step is the **verified engine shape** (checked, not recalled):
  `{"type":"DELAY","input":{"delayType":"SCHEDULED_DATE","scheduledDateTime":<future ISO8601>}}`
  (`WorkflowActionType::Delay` gate at `actions/exec.rs:1188`, literals at `:1159-1160`), then trigger
  a run against the server and poll for the `core."pendingWakeUp"` row appearing (server side) and
  disappearing (worker side).
  - A past date is rejected on this path: `delay_in_ms < 0` returns
    `DELAY_SCHEDULED_DATE_IN_PAST_MESSAGE` (`actions/exec.rs:1155`, `:1234-1238`). So the brief's
    "use a past due timestamp to avoid the 300s wait" works only at unit level, where
    `arm_step_wait` is called directly with `{"type":"TIME","resumeAt":"2020-01-01T00:00:00.000Z"}`
    (`wake.rs:739`). Through the engine, use a near-future date (now + a few seconds) instead — no
    constant change needed.
- Cadence to expect: both the run consumer and the wake consumer tick every 200 ms
  (`WORKFLOW_RUN_POLL_INTERVAL_MS = 200` at `executor.rs:29`, used at `wake.rs:542`), and the wake
  drain claims `WORKFLOW_WAKE_CLAIMS_PER_TICK = 4` per tick (`wake.rs:54`, `wake.rs:461`). The 300 s
  sweeper is only the safety net for rows whose queue job was lost. Do not shorten those constants
  to make a test faster.
- The capture script (`run-mount-and-resume.sh`) now drops its own scratch database on exit, so
  repeated runs stop inflating the workspace counts other lanes read on the shared parity host.
