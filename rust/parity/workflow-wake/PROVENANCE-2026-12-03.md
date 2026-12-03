# Provenance of the WAIT block, 2026-12-03

commit 301041dd carried the per-directory 3-way diff of workflow/ from feature/auth-flow-pages.
commit 8938fa99 adopted that lane's later working-tree refinements (read-only source).
The table below compares the lane branch tip f80aa9e5 with this branch after the adoption.

file                     carried-lines-vs-tip branch-tip-difflines
mod.rs                   +2 -0          0
pending_wake_up.rs       +1244 -0       0
wake.rs                  +614 -0        0
queue.rs                 +298 -2        0
executor.rs              +93 -2         0
actions/exec.rs          +110 -8        0
actions/live.rs          +2 -28         0
repository.rs            +9 -5          0
runner/execute.rs        +15 -0         0
dispatcher.rs            n/a            0
core_list.rs             n/a            0
test_support.rs          n/a            0

carried-lines = the diff the carry commit recorded against main 1441a87b.
branch-tip-difflines = changed lines between feature/auth-flow-pages and this branch, same path (0 = identical).

## Correction, later the same day

`feature/auth-flow-pages` no longer exists: batch N merged it as `450375f3` ("Merge the
auth/onboarding front-app block and the compiled WAIT/wake pipeline") and the branch was
deleted. The comparison above was valid when it ran, but the row that matters now is measured
against current `main`:

    git -C <worktree> diff --stat main HEAD -- rust/crates/server/src/workflow/     ->  empty
    git show main:rust/crates/server/src/workflow/wake.rs | wc -l                   ->  967
    git show main:rust/crates/server/src/workflow/pending_wake_up.rs | wc -l         ->  1168

So the ten files on main are byte-identical to the ones this lane adopted. The carry and the
adoption commits are both already represented in main's content, and this branch's only
contribution past `1441a87b` is this evidence directory. See `HANDOFF.md`.
