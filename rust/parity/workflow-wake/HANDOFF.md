# Handoff — workflow-wake (#220, #222)

**Nothing to apply. The block is already on `main`.**

Measured on 2026-12-03 against local `main` = `1fcbfcce`:

```
git diff --stat main HEAD -- rust/crates/server/src/workflow/     →  empty
git show main:rust/crates/server/src/workflow/wake.rs            |  wc -l  →  967
git show main:rust/crates/server/src/workflow/pending_wake_up.rs |  wc -l  →  1168
```

Batch N's merge commit `450375f3` ("Merge the auth/onboarding front-app block and the
compiled WAIT/wake pipeline") carried the same ten files that this branch carries, through
`feature/auth-flow-pages`. `git merge-base main HEAD` is `1441a87b`, so the
`main...HEAD` three-dot stat (`+2707 -46`, ten files) describes the **carry**, not a
contribution: relative to the current main tip this branch adds no source line.

## The mount is inside `workflow/**`, so no other owner is involved

`crates/server/src/consumers.rs:29` and `:73` already call
`crate::workflow::install_workflow_trigger_dispatcher(state, consume)`, and the four
consumer spawns happen inside `dispatcher::install`
([rust/crates/server/src/workflow/dispatcher.rs:685-707](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/workflow/dispatcher.rs#L685-L707))
— identical on main and here:

```rust
tokio::spawn(run_stale_run_reconciler(dispatcher.clone()));
tokio::spawn(run_workflow_job_consumer(consumer_state));
tokio::spawn(run_workflow_wake_job_consumer(wake_state.clone()));
tokio::spawn(run_overdue_wake_up_sweeper(wake_state));
```

`git diff --stat main...HEAD -- rust/crates/server/src/consumers.rs
rust/crates/server/src/events rust/crates/server/src/queue` → empty. The events-queue owner
has nothing to do.

## For task #242 / lane `845557c3` (wf-mount): the mount already exists

`MOUNT-PROOF-2026-12-03.md` gives the measured chain: `lib.rs:85` → `consumers::start` →
`consumers.rs:73` `install_workflow_trigger_dispatcher(state, true)` → `dispatcher.rs:699`
`if consume` → the four `tokio::spawn`s at `:703-706`. No new registration hunk is needed, and
the `"workflow trigger dispatcher installed"` line has been emitted by 162 server starts
captured under `/tmp`, so that branch executes in the running binary. What remains unproven is
a live `pendingWakeUp` row resuming a live run end to end.

## What this lane therefore contributes

1. The evidence directory `rust/parity/workflow-wake/` (captures, scripts, README,
   LEDGER-ROWS, flip script) — untracked until this lane's last commit.
2. A measured confirmation that the wake pipeline compiles, is mounted, and its three
   `workflow::wake::db_tests` pins pass and are non-vacuous — numbers in
   `LANE-REPORT-2026-12-03.md`.
3. Two residuals main's ledger does not yet carry: the ANSWER condition is a dead path, and
   the caller counts in main's `feature/wf-actions` section are stale (`LEDGER-ROWS.md`).

## If a merge is still attempted

`feature/workflow-wake` has no source delta versus main for `workflow/**`, so merging it is
a no-op for code and would only move the branch pointer backwards in history terms (its base
is `1441a87b`). Recommendation: land the evidence directory as a docs commit onto current
main; do not merge the branch.
