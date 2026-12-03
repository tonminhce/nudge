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
