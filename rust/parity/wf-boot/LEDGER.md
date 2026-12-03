# Ledger rows for #242 / #247 — staged, not applied

`rust/parity/RESUME-2026-12-03.md:140` puts ledger text in the lane directory and keeps
`rust/UI_PARITY.md` / `rust/FEATURE-PARITY.md` with the batch owner. The block below is what the batch
owner applies when the chain is not in flight.

### #242 / #247 — the workflow wake loops in a booted process

- Mount chain, code-true: `lib.rs:85` → `consumers.rs:73` (`consume = true`) →
  `workflow/dispatcher.rs:699` → the four `tokio::spawn`s at `:703-706`. The api process takes
  `consumers.rs:29` (`consume = false`) and only produces.
- Before `feature/wf-boot` nothing shipped ran the worker: `git grep -ln nudge-worker main` hit only
  `rust/crates/server/Cargo.toml` and parity prose — no launch site in `rust/infra/**`,
  `rust/tools/test-workspace.sh:163` or `.github/workflows/ci.yml:161`. OPEN as a deployment gap
  (#247).
- Fixed on `feature/wf-boot` (`78b9428a`): `rust/infra/Dockerfile:16` copies the worker binary and
  `rust/infra/docker-compose.prod.yml:41-62` runs it with `entrypoint: ["nudge-worker"]` (`:45`).
  `command:` would not work — docker appends it to the image `ENTRYPOINT`
  (`rust/infra/Dockerfile:21`), which is what `feature/wf-mount`'s
  `rust/parity/workflow-mount/HANDOFF.md` proposed untested.
- Pinned by four tests in the new `mod tests` of `rust/crates/server/src/consumers.rs`, flipped red by
  `rust/parity/wf-boot/flip-mount.sh` (FLIP1 mount boolean, FLIP2 spawn line, FLIP3 compose line).
- Already proven live by another lane, not re-run here:
  `rust/parity/backend/worker-topology-measured-proof-2026-12-03.json` captured
  `workflow trigger dispatcher installed` in a real `nudge-worker` log (email leg of the same install).
- Still OPEN: an engine-armed `core."pendingWakeUp"` row resumed by the spawned loop rather than a
  hand-call, across a running server + worker pair
  (`rust/parity/wf-boot/run-live-resume.sh`, legs unrun while cargo is gated); and any two-sided
  reference capture of a WAIT, impossible read-only — 0 `workflowRun` rows in all 63 reference schemas
  and 0 rows in `core."pendingWakeUp"`
  (`rust/parity/wf-boot/reference-workflow-run-census-2026-12-03.txt`).
