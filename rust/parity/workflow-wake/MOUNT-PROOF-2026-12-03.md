Mount proof — the wake consumer loops do start at boot, 2026-12-03

Question this answers (task #242's blocker): the wake loops are spawned only inside
`dispatcher::install(state, consume)` under `if consume`, so if nothing ever calls `install`
with `consume = true`, a WAIT step compiles, passes its tests, and still never resumes in the
running app.

Static chain, each hop measured in this worktree (identical on `main`, `450375f3`):

| hop | site |
| --- | --- |
| boot starts the consumers | `crates/server/src/lib.rs:85` `let running = consumers::start(&state, &email_config).await;` |
| producers-only pass (no consumers) | `crates/server/src/lib.rs:48` → `consumers.rs:29` `install_workflow_trigger_dispatcher(state.clone(), false)` |
| **consuming pass** | `crates/server/src/consumers.rs:73` `if crate::workflow::install_workflow_trigger_dispatcher(state.clone(), true)` |
| the consume branch | `crates/server/src/workflow/dispatcher.rs:685` `pub fn install(state: AppState, consume: bool)`, `:699` `if consume {` |
| the four spawns | `dispatcher.rs:703-706` — stale-run reconciler, `run_workflow_job_consumer`, `run_workflow_wake_job_consumer`, `run_overdue_wake_up_sweeper` |
| the log line it emits | `consumers.rs:74` `"workflow trigger dispatcher installed"` |

Runtime corroboration: the log line has been emitted by 162 distinct server logs written under
`/tmp` during this migration, e.g.

```
$ grep -c "workflow trigger dispatcher installed" /tmp/*.log | grep -v ':0$' | wc -l
162
$ grep -m1 -n "workflow trigger dispatcher installed" /tmp/acs-server.log
5:2026-12-02T11:29:16.387763Z  INFO nudge_server: workflow trigger dispatcher installed
```

Those are separate process starts of this server, and the line only exists on the
`consume = true` path, so the branch that spawns the wake consumer and the overdue sweeper
executes in the running binary — not just in tests.

What this does **not** prove: that a live run actually resumed from a real `pendingWakeUp`
row. The row→resume behaviour is proven by the three `workflow::wake::db_tests`
(`wake.rs:721`, `:799`, `:871`) against a seeded database, and those drive the functions
directly rather than through the spawned loop. A live end-to-end WAIT on a running port
server against a live reference is still OPEN, and the reference census says it cannot be
matched two-sided read-only (`reference-workflow-run-census-2026-12-03.txt`).
