# Workflow WAIT-step runtime-mount verdict — lane `wf-mount`

Branch `feature/wf-mount` off `main` (`2c2d3354`). Date 2026-12-03.
Scope of evidence: workflow dispatcher mount path, worker/server binary topology, deployment launch configs, existing wake tests.

## Headline

The workflow trigger dispatcher **is** mounted outside `src/workflow/`. The planning premise
("no caller of `install_workflow_trigger_dispatcher` outside `src/workflow/`") is **wrong** — the
only two callers live in `src/consumers.rs`.

But the four background loops that RESUME a WAIT step spawn **only** when `install` is called with
`consume = true`, and that path is reached **only** by the `nudge-worker` binary. The `nudge-server`
(API) binary mounts with `consume = false`, so it can enqueue wake jobs but never drains them.

As shipped, nothing in this repo's deployment or canonical harness starts `nudge-worker`, so a WAIT
step's resume loops do not run in the "running app" — they run only in unit tests, which call the
drain/sweep functions by hand and therefore never exercise the spawn path.

## STEP 1 — mount evidence (file:line)

Re-export:
- `rust/crates/server/src/workflow/mod.rs:20` — `pub use dispatcher::install as install_workflow_trigger_dispatcher;`

Install definition and the ONLY spawn site:
- `rust/crates/server/src/workflow/dispatcher.rs:685` — `pub fn install(state: AppState, consume: bool) -> bool`
- `rust/crates/server/src/workflow/dispatcher.rs:686` — bails with `false` when no tokio runtime handle.
- `rust/crates/server/src/workflow/dispatcher.rs:692` — `WORKFLOW_DISPATCHER.set(...)` (process-wide `OnceLock`, `dispatcher.rs:683`); second call returns `false`.
- `rust/crates/server/src/workflow/dispatcher.rs:699-708` — the `if consume { ... }` guard wrapping the four spawns.
- `rust/crates/server/src/workflow/dispatcher.rs:703` — `tokio::spawn(run_stale_run_reconciler(...))`
- `rust/crates/server/src/workflow/dispatcher.rs:704` — `tokio::spawn(run_workflow_job_consumer(consumer_state))`
- `rust/crates/server/src/workflow/dispatcher.rs:705` — `tokio::spawn(run_workflow_wake_job_consumer(wake_state.clone()))`
- `rust/crates/server/src/workflow/dispatcher.rs:706` — `tokio::spawn(run_overdue_wake_up_sweeper(wake_state))`
- `rust/crates/server/src/workflow/dispatcher.rs:717` — `is_installed()` = `WORKFLOW_DISPATCHER.get().is_some()`.

Callers (repo-wide, excluding `target/` and other `.worktrees/`):
- `rust/crates/server/src/consumers.rs:29` — inside `register_producers`, `install(state.clone(), false)` → **no loops spawn**.
- `rust/crates/server/src/consumers.rs:73` — inside `start`, `install(state.clone(), true)` → **loops spawn**, then logs at `consumers.rs:74`.

No other `install` call exists anywhere (no test, no `main`, no integration harness invokes it).

Loop bodies:
- `rust/crates/server/src/workflow/dispatcher.rs:626` — `run_stale_run_reconciler`
- `rust/crates/server/src/workflow/executor.rs:380` — `run_workflow_job_consumer`
- `rust/crates/server/src/workflow/wake.rs:540` — `run_workflow_wake_job_consumer` (drains every `WORKFLOW_RUN_POLL_INTERVAL_MS` = 200ms, `executor.rs:29`)
- `rust/crates/server/src/workflow/wake.rs:557` — `run_overdue_wake_up_sweeper` (every `WORKFLOW_WAKE_SWEEP_INTERVAL_SECONDS` = 300s, `wake.rs:55`)

## Which process spawns the loops (binary topology)

- `nudge-server` (API): `main.rs:3` → `lib.rs:34 run_api()` → `lib.rs:48 consumers::register_producers()` → `consumers.rs:29 install(state, false)`. Dispatcher object installed (`is_installed()` true, `spawn_record_event_batch` can enqueue), loops NOT spawned.
- `nudge-worker`: `worker.rs:3` → `lib.rs:71 run_worker()` → `lib.rs:85 consumers::start()` → `consumers.rs:73 install(state, true)`. THIS is the only process that spawns the four loops.
- `Cargo.toml:13-15` bin `nudge-server` (src/main.rs); `Cargo.toml:17-19` bin `nudge-worker` (src/worker.rs).

`git log -S install_workflow_trigger_dispatcher -- consumers.rs` → `ba855b92 Split queue and webhook consumers into a dedicated nudge-worker binary`. The consume=true mount was deliberately moved into a dedicated worker process (matches Twenty's separate gateway/worker topology).

## The runtime gap (why WAIT stalls as deployed)

- `rust/infra/Dockerfile:5` builds only `-p nudge-server` default (does not `--bin nudge-worker`), `:15` copies only the `nudge-server` binary, `:20` `ENTRYPOINT ["nudge-server"]`.
- `rust/infra/docker-compose.prod.yml` defines a single `server` service (`:17`) — **no worker service**. The `server` runs `run_api` → `install(false)` → no loops.
- Canonical harness `rust/tools/test-workspace.sh:163` launches only `./target/debug/nudge-server`; line 130 `cargo build -p nudge-server` builds the package (so the worker binary exists) but nothing runs it.
- CI `.github/workflows/ci.yml:161,174` run only `./target/debug/nudge-server`.
- The wake `db_tests` (`wake.rs:720`, `:798`, `:870`) call `arm_step_wait` + `drain_workflow_wake_queue` + `sweep_overdue_wake_ups` **directly**; they never call `install`/`run_*`, and they early-return when `NUDGE_TEST_DATABASE_URL` is unset. CI `ci.yml:30` also `--skip ::db_tests::`.

Net: the resume pipeline logic is unit-tested, the spawn path is code-correct, but no deployed process here runs the loops. A WAIT step enqueues its wake job into `nudge:workflow:wake:v1` (`queue.rs:466`) and nothing drains it → the run stays in WAIT.

## Constants the port uses (port-side, code-true)

- Stream/event name: `WORKFLOW_WAKE_JOB_EVENT = "Workflow Wake Job"` — `wake.rs:53`.
- Wake queue key prefix: `WORKFLOW_WAKE_QUEUE_PREFIX = "nudge:workflow:wake:v1"` with `:jobs`/`:due`/`:attempts`/`:leases`/`:receipt:{id}` — `queue.rs:466,544-560`.
- Run queue key prefix: `WORKFLOW_RUN_QUEUE_PREFIX = "nudge:workflow:run:v1"` — `queue.rs:11`.
- Claims per drain tick: `WORKFLOW_WAKE_CLAIMS_PER_TICK = 4` — `wake.rs:54` (loop `wake.rs:461`). There is no separate `..._PER_JOB` constant.
- Consumer poll interval: 200ms — `executor.rs:29`. Overdue sweeper interval: 300s — `wake.rs:55`.
- Wake table: `core."pendingWakeUp"` (id, workspaceId, ownerType, ownerId, condition, resumeAt) — `pending_wake_up.rs:550,588,610,629,708`.

## Corroboration + what this lane adds

The `workflow-wake` lane's `HANDOFF.md` already proved the mount CODE is correct and inside
`workflow/**` ownership ("consumers.rs:29 and :73 already call `install_workflow_trigger_dispatcher`;
the four spawns happen inside `dispatcher::install` — identical on main"). Its `README.md` documents
the wake lifecycle and its `reference-pending-wake-up-ddl-2026-12-03.txt` proves the `pendingWakeUp`
row matches the reference two-sided (see `REFERENCE-CAPTURE.md`).

This lane's ADDITIVE finding — which the wake lane did not examine — is the runtime topology: the
consume=true spawn path is reached ONLY by the `nudge-worker` binary, and NOTHING this repo ships or
runs launches that binary. So the wake lane's "is mounted" is true in code yet inert in the deployed
single-server topology. That is precisely the "works only in unit tests, not the running app" question.

## Gate status measured 2026-12-03 (runtime legs still pending)

- `/tmp/gate-batchN-done` does not exist. `/tmp/batchN-harness.log` ends with
  `tools/test-workspace.sh: line 15: 38091 Terminated: 15 ... cargo test --workspace` — the
  canonical batch N harness leg was SIGTERM'd, which is why the marker was never written.
- No `cargo`/`rustc`/`test-workspace` process was alive at the check, and the batch chain has moved
  on (`/tmp/batchO.sh`, `batchO2.sh`, `batchO3.sh`, `/tmp/gate-batchM-done` present). The lane
  therefore keeps Leg A cargo-gated on the marker rather than building into a possibly-live chain.
- Leg B ceiling, corroborating the `workflow-wake` lane's census: the reference holds **0
  workflowRun and 0 pendingWakeUp rows anywhere**, so a live WAIT resume is uncapturable read-only
  on either side; the behavioural resume proof remains the hand-call `db_tests`
  (`wake.rs:720,798,870`) plus Leg A's process-level spawn proof when cargo frees.
- Leg A specificity validated without cargo: the string `workflow trigger dispatcher installed`
  exists only at `consumers.rs:74` (inside the `if install(state,true)` block) and
  `nudge worker consuming` only at `lib.rs:87`; the capture script passes `bash -n`.

## Runtime legs — outcome

- **Leg A green** (`legA_RC=0`, `build_rc=0`): the live `nudge-worker` process logs
  `workflow trigger dispatcher installed` (`consumers.rs:74`) while the live `nudge-server` process
  logs it **zero** times. Full evidence + rc markers in `RUNTIME-PROOF.md` and `out/`.
- Leg B recorded as a snapshot (`legB_RC=CAPTURED`): 0 `pendingWakeUp` rows, empty wake queue. An
  engine-driven WAIT resume is not claimed here — see the ceiling section in `RUNTIME-PROOF.md`.

## Open items

- Runtime leg A (worker startup log "workflow trigger dispatcher installed" from the real
  `nudge-worker` binary) — `run-mount-and-resume.sh`, blocked on the batch N canonical gate marker
  `/tmp/gate-batchN-done` (cargo held). This is the sanctioned "prove the loops run" evidence.
- Runtime leg B (best-effort engine-driven resume) captured to `out/` regardless of outcome.
- Deployment fix to launch `nudge-worker` — outside this lane's ownership (`rust/infra/**`); exact
  patch in `HANDOFF.md`.
