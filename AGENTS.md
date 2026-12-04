# Hard rules for this repository

## One Postgres, always

**There is exactly one Postgres server for all Nudge work: the Docker container `infra-db-1`
(postgres:16) on `127.0.0.1:5432`, superuser `postgres`/`postgres`.**

- The base maintenance URL is `postgres://postgres:postgres@127.0.0.1:5432/postgres`. It comes from
  `rust/tools/pg-shared.sh` — source that file, never retype the URL.
- **Never** `initdb`, never `pg_ctl start`, never spawn a cluster under `/tmp/nudge-pg-*`, and never
  use the Homebrew server on `127.0.0.1:5444` (`/opt/homebrew/var/postgresql@17`). That host is not
  part of this project's test infrastructure.
- **Never create a database name that is generated at runtime.** No `..._$PID`, no `..._$(date)`, no
  per-lane names (`ops_shape_lane`, `e2e_u7`, `nudge_gate_u3`, ...). A new name per run is how 100+
  databases accumulated. A database is only ever *reused*, and reuse means: drop it with `(force)`,
  create it again, seed it.

### The only writable database names

| name | owner | how to get it |
| --- | --- | --- |
| `nudge_workspace_test` | the canonical harness (`rust/tools/test-workspace.sh`) | `nudge_pg_recreate nudge_workspace_test` |
| `nudge_ui_parity` | the ledger instrument (`rust/tools/measure-batch-ledger.sh`, `rust/tools/seed-parity-fixture.py`) | `nudge_pg_recreate nudge_ui_parity`, then re-seed |

- `twenty_ref` belongs to the running reference (`twenty-ref` container). **Read-only: never drop,
  alter, or seed it.** `nudge_pg_recreate` refuses it and any name outside the table above.
- Lanes do not create databases. A lane that needs a live port server points at `nudge_ui_parity` on
  its own assigned port. A lane may not run the canonical harness — port `3040` is the gate mutex and
  `nudge_workspace_test` is the gate's database.

## Worktrees and lanes

- One lane = one worktree under `.worktrees/` + one branch, with exclusive file ownership.
- After a lane's work is folded into `main`, **remove its worktree and delete its branch** in the same
  batch (`git worktree remove <path>`, `git branch -d <name>`), and delete its `/tmp/nudge-target-*`
  build directory once no process references it.
- Fold with `git merge <lane-tip>` (always pass the ref), then verify with
  `git merge-tree --write-tree origin/main <tip>` before committing.

## Gates

- One canonical gate per batch: `bash rust/tools/gate-batch.sh <LETTER>` — `cargo fmt --all --check`,
  `cargo clippy -j 2 --workspace --all-targets -- -D warnings`, three wasm32 clippy legs,
  `bash rust/tools/test-workspace.sh`.
- Clippy runs with `-D warnings`. Never weaken, delete, or `#[ignore]` a failing test to make a gate
  pass; fix the product code or the fixture.
- Push only after the gate's `GATE_DONE` marker exists. Never force-push.
