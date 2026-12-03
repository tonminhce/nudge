# Task #242 — is the workflow wake consumer mounted at boot?

Branch `feature/wf-boot` off main `9faa4920`, 2026-12-03. Follows `feature/wf-mount` (docs-only) and
the `workflow-wake` lane, both of which left the runtime leg unrun because cargo was gated.

## Verdict, in three parts

1. **The mount code is correct and reachable.** The four loops that resume a WAIT step spawn inside
   `install(state, consume)` and only when `consume` is true — nothing else spawns them.
2. **Until this branch, no artifact the repo ships ever ran that code path in production.** The
   consume=true install is reached only from the `nudge-worker` binary, and neither image, compose
   file, CI job nor the canonical harness launches `nudge-worker`. As deployed, a WAIT step queues
   its wake job into redis and nothing drains it.
3. **Part 2 is fixed on this branch** (image carries the worker, prod topology runs it), pinned by
   four tests that name each link of the chain, plus the two-process live proof script that re-runs
   the runtime legs.

## 1. The chain, with file:line

- `rust/crates/server/src/workflow/mod.rs:20` — `pub use dispatcher::install as install_workflow_trigger_dispatcher;`
- `rust/crates/server/src/workflow/dispatcher.rs:685` — `pub fn install(state: AppState, consume: bool) -> bool`
- `rust/crates/server/src/workflow/dispatcher.rs:692` — `WORKFLOW_DISPATCHER.set(...)` (process-wide `OnceLock`, `:683`); a second call returns false.
- `rust/crates/server/src/workflow/dispatcher.rs:699` — `if consume {`
- `rust/crates/server/src/workflow/dispatcher.rs:703-706` — the four `tokio::spawn`s: `run_stale_run_reconciler`, `run_workflow_job_consumer`, `run_workflow_wake_job_consumer`, `run_overdue_wake_up_sweeper`.
- `rust/crates/server/src/workflow/wake.rs:540` — `run_workflow_wake_job_consumer` (200 ms tick, 4 claims per tick: `wake.rs:54`, `executor.rs:29`).
- `rust/crates/server/src/workflow/wake.rs:557` — `run_overdue_wake_up_sweeper` (300 s, `wake.rs:55`).

Callers of the install, repo-wide (`git grep -n install_workflow_trigger_dispatcher`, 3 hits):

- `rust/crates/server/src/consumers.rs:29` — inside `register_producers`, `consume = false`.
- `rust/crates/server/src/consumers.rs:73` — inside `start`, `consume = true`, then the log line at `:74`.
- `rust/crates/server/src/workflow/mod.rs:20` — the re-export itself.

Which binary reaches which caller:

- `nudge-server` — `main.rs:3` → `lib.rs:34 run_api()` → `lib.rs:48 consumers::register_producers` → `consumers.rs:29` → **no loops**.
- `nudge-worker` — `worker.rs:3` → `lib.rs:71 run_worker()` → `lib.rs:85 consumers::start` → `consumers.rs:73` → **loops spawn**; `run_worker` never binds a port.

## 2. What was already proven live by another lane (do not re-prove)

`rust/parity/backend/worker-topology-measured-proof-2026-12-03.json` (ledger item 128, on main) started
both binaries and recorded, in the worker's own startup log,
`nudge_server::consumers: workflow trigger dispatcher installed` followed by
`nudge worker consuming queues=["email-queue","webhook-queue"]`, and showed the same redis entry
undelivered while only the API ran. So **the consume=true mount firing inside a real process is already
captured evidence**, for the email leg of the same install. `rust/FEATURE-PARITY.md:1597-1620` documents
the split. Its table cites `consumers.rs:57/:65` for the loops; those lines have moved (the file is now
114 lines, the workflow install sits at `:73`), so read the table as historical.

What no lane had captured is the *workflow* leg of that same mount: an engine-armed `pendingWakeUp`
row resumed by a loop that nobody hand-called.

## 3. The deployment gap, measured

`git grep -ln nudge-worker main` returns only:

```
main:rust/FEATURE-PARITY.md
main:rust/crates/server/Cargo.toml
main:rust/parity/backend/worker-topology-measured-proof-2026-12-03.json
main:rust/parity/backend/worker-topology-port-inventory-2026-12-03.json
main:rust/parity/events/EVENTS-QUEUE-LANE.md
main:rust/parity/events/README.md
main:rust/parity/events/run-port-queue-job-capture.sh
```

Two binaries declared, no launch site. Concretely, before this branch:

- `rust/infra/Dockerfile:15` copied `nudge-server` only, and `:20` set `ENTRYPOINT ["nudge-server"]`.
- `rust/infra/docker-compose.prod.yml` had one app service (`server:`), no worker.
- `rust/tools/test-workspace.sh:163` boots `./target/debug/nudge-server` only.
- `.github/workflows/ci.yml:161` boots `./target/debug/nudge-server` only.

## 4. The fix on this branch

- `rust/infra/Dockerfile:16` — `COPY --from=build /build/target/release/nudge-worker /usr/local/bin/nudge-worker`.
  `cargo build --release -p nudge-server` (`:5`) already produces every `[[bin]]` of the package, so this
  is a copy step, not a new build.
- `rust/infra/docker-compose.prod.yml:41-62` — a `worker:` service on the same image, `depends_on` db +
  redis, the server's environment minus the published port (the worker binds nothing), sharing
  `file-storage`.
- `rust/infra/docker-compose.prod.yml:45` uses `entrypoint: ["nudge-worker"]`, **not** `command:`. A
  `command:` value is appended to the image's `ENTRYPOINT`, so the handoff in
  `feature/wf-mount`'s `rust/parity/workflow-mount/HANDOFF.md` ("`command: ["nudge-worker"]` overrides the
  ENTRYPOINT", its Fix 2) would have exec'd `nudge-server nudge-worker`. That claim was not run anywhere;
  corrected here.

The dev `rust/infra/docker-compose.yml` defines only `db` and `redis` (no app service at all), so it gets
no worker either — adding one would mean introducing a server service first.

## 5. Pins

`rust/crates/server/src/consumers.rs` gained a `#[cfg(test)] mod tests` (no behaviour change, no comments,
no new public API) with four tests that read the wiring from the files that own it:

- `the_api_process_mounts_the_dispatcher_without_consuming` — the `register_producers` body must contain
  `install_workflow_trigger_dispatcher(state.clone(), false)` and must not contain the true form.
- `the_worker_process_mounts_the_dispatcher_as_a_consumer` — the `start` body must contain the true form.
- `the_consumer_mount_spawns_the_run_and_wake_loops` — the brace-matched `if consume {` block of
  `workflow/dispatcher.rs` must spawn all four loops by name.
- `a_shipped_process_launches_the_worker_binary` — the Dockerfile must copy the worker and the prod
  compose must launch it.

`flip-mount.sh` runs each removal and requires a 101 with `running 4 tests` in the log (a filtered
`cargo test --lib` exits 0 when nothing matched): FLIP1 replaces the true with false in `consumers.rs`,
FLIP2 deletes the wake-consumer spawn line, FLIP3 deletes the compose entrypoint line, then restores and
asserts `RESTORED_DIFF_LINES=0`.

## 6. Open

- Runtime leg A on this branch (build both bins, boot `nudge-worker`, capture the mount line) and
  runtime leg B (live `createOneCompany` → run opened → DELAY step suspends → the engine writes
  `core."pendingWakeUp"` → the worker's own wake loop claims it and the run reaches COMPLETED) are
  scripted in `run-live-resume.sh` and **not yet executed**: the batch N canonical gate owns cargo and
  port 3040, and `/tmp/gate-batchN-done` had not appeared. Until those legs print their rc markers,
  #242 is answered for the code path and the deployment topology, and the engine-driven resume stays
  unproven-live.
- The canonical harness (`rust/tools/test-workspace.sh:163`) and CI (`.github/workflows/ci.yml:161`)
  still boot only `nudge-server`; the loops therefore run in no automated test either. Adding a worker
  process there belongs to the harness owner, not to this lane — a two-process precedent already exists
  in `rust/parity/events/run-port-queue-job-capture.sh`.
- A two-sided behavioural capture of a WAIT against the reference stays impossible read-only: the
  reference has 0 `workflowRun` rows across all 63 workspace schemas and 0 rows in
  `core."pendingWakeUp"` (`reference-workflow-run-census-2026-12-03.txt`, copied from the
  `workflow-wake` lane's `dad6b8bf`, which batch O excludes).
- The reference's own topology keeps cron/timer, chat and ai-search folded into the one queue-worker
  process (`rust/FEATURE-PARITY.md:1628-1630`), so this worker service matches the port's declared
  split, not a per-loop process map.

## 7. Ownership

`feature/wf-mount` was briefed onto `workflow/**` + `lib.rs` for the same task and is docs-only at
`43741284`. This branch touches `consumers.rs`, `rust/infra/**` and its own `rust/parity/wf-boot/**`
only, and measures zero source overlap with it:

    git -C <repo> diff --name-only main feature/wf-mount -- rust/crates/server rust/infra   -> empty

To find any other lane planning the same wiring, every unmerged branch was diffed against its own
merge-base for `consumers.rs` and `lib.rs`; the output is empty, i.e. no branch edits either file.
