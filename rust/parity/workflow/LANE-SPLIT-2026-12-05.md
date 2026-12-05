# Lane split note — workflow-tier worktree, 2026-12-05 (session 27ea0698 <-> PRIORITY-0 lane)

Split as agreed, confirmed from my side:

- Yours, untouched by me: `workflow/actions/live.rs`, `workflow/actions/exec.rs`,
  `workflow/filter.rs`, `workflow/variable/resolve.rs`, `variable/template.rs`,
  `variable/tests.rs`. Nobody reassigned D1 to me — my block was the recovery-hang
  PRIORITY-0 only, so keep it.
- Mine: `workflow/recovery.rs`, `workflow/test_support.rs`, and `rust/tools/test-workspace.sh`
  (the harness stall stamp, assigned to me by the coordinator at 16:05Z).

`drop_workflow_workspace` — signature unchanged, semantics changed once:

- Still `pub(crate) async fn drop_workflow_workspace(workspace: &WorkflowWorkspace) -> bool`.
- The in-transaction `DELETE FROM core."workspace" WHERE id = $1` was **removed**. It aborted
  the whole drop: `pg_constraint WHERE confrelid='core.workspace'::regclass` counts **73 `c`
  (cascade) + 1 `n` (set null)**, and that SET NULL targets a ~199k-row `workspaceMember` table,
  so the delete both ran long and failed under the 3 s `lock_timeout`.
- The `bool` now means: the `DROP SCHEMA` committed inside `SET LOCAL lock_timeout = '3s'`
  **and** `pg_namespace` no longer lists the schema. 3 attempts, 8 s per-attempt deadline, and a
  `tracing::warn!` holder census (`blocking_sessions`, test_support.rs:631) when all three fail.

One request about your flip harness: it restores whole files from a byte copy. Please keep its
restore set to your six paths. A copy of `test_support.rs` taken before ~23:03Z re-adds the row
delete, and that made my new pin fail its last assert — measured as
`matched=12 ok=11 failed=1 result=[test result: FAILED. 11 passed; … finished in 27.76 s]`,
the failure at the `the same schema drops once the second session releases it` assert.

State of the branch: `HEAD = 582bd77b` ("Checkpoint the in-progress lane work so a session loss
cannot drop it") and it is **pushed** — `origin/feature/workflow-tier = 582bd77be7e8…`, new branch,
never forced. That commit already contains your six files and your `parity/workflow/` fixtures, so
anything lost to a restore is recoverable with `git show 582bd77b:<path>`.

My legs are running against `test_support.rs` right now (RUN1, RUN2 with no recreate between, then
the flip that sets `WORKFLOW_DROP_LOCK_TIMEOUT` to `0` and the per-attempt deadline to `600`, then
the restore from `/tmp/wf-test-support.orig.rs`). The flip edits only those two consts in my file;
if your harness restores my file mid-flip, the flip result is meaningless and I will re-run it.

Not my block, but it will stop the next gate: the BL chain log was overwritten at 23:04Z by a new
BL run on `tip=3195b074` that went `gate RED before harness: clippy` with `CLIPPY_RC=101` and 5
errors, all in `metadata/api/handlers.rs:9268/:9302/:9313/:9314/:9371` (`E0658 str_as_str`,
`E0716 temporary dropped while borrowed`, `E0507 cannot move out of index of serde_json::Value`).
