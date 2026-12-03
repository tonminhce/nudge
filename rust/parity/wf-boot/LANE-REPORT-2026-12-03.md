# wf-boot lane report — 2026-12-03

Session `e76d64d4-7dfc-5dc1-af77-d7b5eb13438d`, branch `feature/wf-boot`, merge-base with main
`9faa4920` (main has since moved to `758ed690` by the batch O merges; this branch has not been rebased).

## Task #242, answered

Is the workflow wake consumer mounted at boot? Yes in code, and — until this branch — in no shipped
artifact. Both halves are now measured.

| leg | how it was measured | result |
| --- | --- | --- |
| mount chain | `git grep` of `install_workflow_trigger_dispatcher` (3 hits) + reading each caller | `consumers.rs:29` `consume=false` (api), `consumers.rs:73` `consume=true` (worker), spawn block `dispatcher.rs:699-706` |
| launch sites | `git grep -ln nudge-worker main` | only `Cargo.toml` + parity prose; no image, compose, CI or harness launch site |
| worker mounts live | booted `./target/debug/nudge-worker`, read its stdout | `workflow trigger dispatcher installed` + `nudge worker consuming queues=["email-queue", "webhook-queue"]`, `legA_RC=0` |
| resume live | server:3091 + worker, fresh DB, real `createCompany`, polled `core."pendingWakeUp"` + `"$schema"."workflowRun"` | `runs_created=1 jobs_enqueued=1`, `wake_row_armed_by_the_engine=1`, `run_resumed_to_completion=1`, `final_run_status=COMPLETED`, `legB_RC=0` |
| pins | four tests appended to `rust/crates/server/src/consumers.rs` (`mod tests`) | written, not yet executed — cargo is gate-frozen |

## Files this branch touches

- `rust/infra/Dockerfile` — copy `nudge-worker` into the image (`:16`).
- `rust/infra/docker-compose.prod.yml` — a `worker:` service on the same image, `entrypoint: ["nudge-worker"]` (`:45`).
- `rust/crates/server/src/consumers.rs` — a `#[cfg(test)] mod tests` only, no behaviour change.
- `rust/parity/wf-boot/**` — `MOUNT-242.md`, `LEDGER.md`, `HANDOFF.md`, this report,
  `run-live-resume.sh`, `flip-mount.sh`, the reference census, and the committed `out/` captures.

`git diff --name-only main...HEAD` shows nothing under `rust/crates/server/src/workflow`, and nothing
under `rust/UI_PARITY.md` / `rust/FEATURE-PARITY.md` was edited — ledger text stays staged in `LEDGER.md`
per `rust/parity/RESUME-2026-12-03.md:140`.

## Corrections carried out of this lane

1. `feature/wf-mount`'s `HANDOFF.md` Fix 2 proposed `command: ["nudge-worker"]`. Docker appends `command`
   to the image `ENTRYPOINT`, so that would exec `nudge-server nudge-worker`. `entrypoint:` is used here.
2. The #242 brief claimed "grep found NO caller outside `src/workflow/`". Wrong on main: `consumers.rs:29`
   and `consumers.rs:73` both call the install. The real gap was the launch site, not the wiring.
3. `rust/FEATURE-PARITY.md:1604-1610` cites `consumers.rs:57/:65` for the workflow install; the file is
   now 114 lines and the calls sit at `:29` and `:73`. Historical, not fixed here (that file is the batch
   owner's).
4. My own earlier wording "#242 closed on the mount proof" was too broad: a mount line proves the
   consumer process started, not that a wake row gets claimed. The second run closes that with the DB
   state after the resume.

## What is still not proven

- The four pins have no rc markers yet (cargo frozen while the batch N gate runs). `flip-mount.sh` prints
  `BASELINE_RC`, `FLIP1_RC`, `FLIP2_RC`, `FLIP3_RC`, `RESTORED_DIFF_LINES`, `FLIP_RC` when it can run.
- The live proof is port-side only. The reference has 0 `workflowRun` rows in all 63 workspace schemas and
  0 rows in `core."pendingWakeUp"`, and its introspection is disabled, so a WAIT cannot be captured
  two-sided read-only.
- The canonical harness and CI still boot only `nudge-server`, so the loops run in no automated test;
  those hunks are in `HANDOFF.md` for the harness owner.
