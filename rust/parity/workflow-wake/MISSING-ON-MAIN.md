# Missing on main — nothing. `feature/workflow-wake` is a content no-op against main.

Verification requested by the coordinator (2026-12-03), run from the primary checkout
`/Users/tonminh-mac/Documents/GitHub/nudge`:

```
$ git diff feature/workflow-wake main -- rust/crates/server/src/workflow | wc -l
0
```

**The output is empty.** There is no hunk — not one line — where `feature/workflow-wake` holds
content main lacks under `rust/crates/server/src/workflow`. Run in the other direction and with
`--stat` for the same answer:

```
$ git diff --stat main feature/workflow-wake -- rust/crates/server/src/workflow      ->  empty
$ git diff --stat feature/workflow-wake main -- rust/crates/server/src/workflow      ->  empty
```

Line counts agree per file, so the emptiness is not a path-filter artifact:

| file | main | feature/workflow-wake |
| --- | --- | --- |
| `workflow/pending_wake_up.rs` | 1,168 | 1,168 |
| `workflow/wake.rs` | 967 | 967 |

Ancestry differs from content, exactly as the coordinator warned:

```
$ git merge-base --is-ancestor feature/workflow-wake main   ->  NOT an ancestor
$ git merge-base --is-ancestor 450375f3 main                ->  IS on main
$ git merge-base --is-ancestor 3a53c302 main                ->  IS on main
$ git merge-base --is-ancestor 29a89653 main                ->  IS on main
```

So the branch never merged, yet its whole `workflow/` payload is already in main by value —
because commit `8938fa99` on this branch adopted the auth-flow version of all ten files, and
batch N (`450375f3`, carrying `3a53c302`) put that same version into main. **Nothing needs to
land from this branch, and merging it would be a content no-op whose only effect is to move
`workflow/**` history; the three-dot `git diff --stat main...feature/workflow-wake` still prints
`+2707 -46`, but that is measured against the `1441a87b` merge base, not against what main is
now.** Do not merge.

## What main carries that the raw carry commit did not

This is the shape of the fix set, and why `301041dd` alone could not build:

```
$ git diff --stat 301041dd main -- rust/crates/server/src/workflow
 actions/exec.rs     |  15 +-
 actions/live.rs     |   2 +-
 dispatcher.rs       |  21 +
 pending_wake_up.rs  | 190 +++-----
 queue.rs            |  33 +-
 repository.rs       |   3 +-
 wake.rs             | 493 +++++++++++++++---
 7 files changed, 538 insertions(+), 219 deletions(-)
```

Two kinds of change, from `git diff 301041dd main -- pending_wake_up.rs wake.rs dispatcher.rs`:

1. **Mount (additive, 21 lines in `dispatcher.rs`).** main adds
   `use super::wake::{run_overdue_wake_up_sweeper, run_workflow_wake_job_consumer,
   schedule_event_wake_ups, WORKFLOW_WAKE_JOB_EVENT}` and the calls that make the wake path
   reachable — `schedule_event_wake_ups` inside `dispatch_record_events`
   (`dispatcher.rs:278`) and the two `tokio::spawn`s in `install()` (`dispatcher.rs:705-706`).
   Without these the carry compiles nothing but a set of functions nobody calls.
2. **Dead-code and signature repair.** Removed from the carry version:
   `RESUME_PENDING_WAKE_UP_JOB_NAME`, `WAKE_OUTCOME_{TIME_ELAPSED,EVENT_RECEIVED,EXPIRED,ANSWERED}`,
   `iso_from_millis`, `wake_up_step_payload`, `find_answer_wake_up`, `update_wake_up_payload`,
   `resolve_answer_wake_up`, and the `find_answer_wake_up` import in `wake.rs`; reformatted/
   re-typed `restrict_event_to_readable_record`, `does_event_match`, `resolve_wake_job`; added
   `WORKFLOW_WAKE_SWEEP_INTERVAL_SECONDS = 300` and `run_overdue_wake_up_sweeper`. Also dropped
   the then-unused `STEP_STATUS_RUNNING` import, which is one of the break sites.

Consequence for the residuals already recorded in `LEDGER-ROWS.md`: the ANSWER condition is not
merely unreached, it is now **unrepresentable** — the resolver that could have closed such a row
(`resolve_answer_wake_up`) is gone from main, and ANSWER rows keep `resumeAt IS NULL`, so the
sweeper's `WHERE "resumeAt" < now() - $1::interval` cannot see them either.

## Files this lane owns and did not touch

No file under `rust/crates/server/src/workflow` was edited after `8938fa99`; every commit since
is inside `rust/parity/workflow-wake/`.
