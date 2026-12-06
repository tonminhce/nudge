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
- Fold with `git merge <lane-tip>` (always pass the ref), then verify with
  `git merge-tree --write-tree origin/main <tip>` before committing.
- After a lane's work is folded into `main`, **remove its worktree, delete its branch, and delete its
  build cache** in the same batch:
  1. `git worktree remove <path>` then `git branch -d <name>` (only after `git merge-base
     --is-ancestor <lane-tip> HEAD` proves the fold).
  2. Delete the lane's build cache: `rm -rf /tmp/nudge-target-<lane>` and any
     `.worktrees/<lane>/**/target`.
  3. Probe first: a target dir is safe to delete only when `lsof +D <dir> | wc -l` is 0 **and**
     `find <dir> -type f -mmin -180` is empty. An idle-looking lane can restart a build; deleting a
     live target forces a full cold rebuild.
- A lane builds into its own `CARGO_TARGET_DIR=/tmp/nudge-target-<lane>` and removes it when its own
  work lands. Never point a lane at the canonical `rust/target`: the gate compiles from it, and a
  lane building there while a gate runs corrupts the gate's fingerprint.
- `rust/target` belongs to the gate. Never `cargo clean`, never delete `rust/target/debug/incremental`
  while any `cargo` process from this workspace is alive (`pgrep -fl 'gate-batch|test-workspace|cargo'`).
- Scratch dirs a session made for itself (`/tmp/*probe*/target`, one-off fixtures) get removed in the
  same turn the measurement is captured, not left for the next batch.

## Gates

### Running a batch

The batch orchestration lives in the repo at `rust/tools/batch/` - `fold.sh` (merge the lane tips,
splice the generated ledger blocks, run the canonical gate, then publish) and `publish.sh` (measure
with the tracked instrument, splice the api-surface block, commit the verdict plus the gate logs, push).
Read `rust/tools/batch/README.md` before running one: it records the rules the scripts encode (one gate
per batch judged by its MARKERS, a red harness leg is a code verdict only when the environment stamps
hold, every generated ledger block carries exactly one whole-line marker pair, the measurement is the
only verdict, and an instrument asserts a property rather than a snapshot of the tree).


- One canonical gate per batch: `bash rust/tools/gate-batch.sh <LETTER>` — `cargo fmt --all --check`,
  `cargo clippy -j 2 --workspace --all-targets -- -D warnings`, three wasm32 clippy legs,
  `bash rust/tools/test-workspace.sh`.
- Clippy runs with `-D warnings`. Never weaken, delete, or `#[ignore]` a failing test to make a gate
  pass; fix the product code or the fixture.
- **The docker stack is part of the gate.** `infra-db-1`, `infra-redis-1` and `twenty-ref` stay running
  for the whole batch: `twenty_ref` (the read-only reference database) and `nudge_workspace_test` both
  live on `infra-db-1`. Never `docker stop`, `docker compose stop`, or `docker compose down` on them —
  the reference then answers `getaddrinfo ENOTFOUND infra-db-1` and the harness loses its database
  mid-run.
- `nudge_workspace_test` is the **gate harness's** database. Before a lane runs any
  `cargo test -p nudge-server` db_test, `pgrep -f test-workspace.sh` must return nothing: a flip script
  that seeds or drops that database while a harness leg is running produces a red leg that is not a
  code verdict.
- **The harness recreates `nudge_workspace_test` itself, at the START of every run**
  (`test-workspace.sh:32` calls `nudge_pg_recreate`; the line "recreated by the next run" at
  `test-workspace.sh:131` is a note to the reader, not a promise that nothing drops it). So **no
  row survives a leg** and a red db_test leg is NEVER stale-row residue. The two mechanisms that
  actually produce it:
  1. **A lane running `cargo test -p nudge-server` db_tests while a canonical harness leg is live.**
     Every `nudge-server` test binary targets the SAME shared `nudge_workspace_test`, and the
     lane's own run recreates it under the gate. Live witness: four legs panicking at
     `query/runner/test_support.rs:96` with `code "3D000", database "nudge_workspace_test" does not
     exist ... It seems to have just been dropped or renamed`. While a gate runs, a lane may build
     and run NON-db tests only.
  2. **An unbounded `DROP SCHEMA … CASCADE` in a leg's cleanup.** The schema drop needs ACCESS
     EXCLUSIVE while the process-wide `WORKFLOW_DISPATCHER`/`RELAY` pools leak `idle in transaction`
     claim connections holding ACCESS SHARE, so the leg waits with no verdict line. Fixed at
     `workflow/test_support.rs:627-710` (`drop_workflow_workspace` at :646; 3s `lock_timeout` :627,
     3 attempts :628, 8s deadline :629 used at :649, a WARN naming the blockers at :700), watched by
     `test-workspace.sh:199-227`. **The watcher is NOT silent on a green leg and must not be read as a
     red signal**: it prints one `HARNESS_LOCK_WAIT|` line per poll that sees a blocked waiter, and the
     recovery pin `a_schema_held_by_another_session_answers_instead_of_blocking_the_leg` creates such a
     pair deliberately. Read `HARNESS_LOCK_WAIT_PAIRS=<n>` (`test-workspace.sh:243`, distinct waiter
     pids, counted in-script because the log also carries the script's own heredoc text and inflates any
     grep by one): `n=1` is the expected green reading, `n>1` is blocker traffic the pin did not
     authorise. `HARNESS_LOCK_WAIT_POLLS` (`:244`) is the line count, so `polls > pairs` means one pair
     persisted across polls.
  Before blaming the product, check which of these two the log shows.

- **`nudge_pg_recreate` refuses to drop the harness database while a canonical leg is live.** A lane that
  recreates `nudge_workspace_test` during a gate takes the database away from that leg, and the leg dies
  with `database "nudge_workspace_test" does not exist ... It seems to have just been dropped or renamed` -
  an environment event that reads as a red. `rust/tools/pg-shared.sh` now refuses that call (the harness
  itself passes `NUDGE_HARNESS_OWNS_DB=1`), so the lane gets the refusal message instead of killing the
  gate. Measured: BM9 lost `workflow::wake::db_tests` to exactly this, and the check that proves the guard
  is in `/tmp/guard-test.sh` (three cases: refuse, allow-the-harness, allow-when-idle).

- Never hardcode a redis port in a test. The harness exports `TEST_REDIS_URL` for the port it
  actually started and `query/runner/test_support.rs::test_config` honours it. An ambient
  `redis-server` left on some other port is not part of the environment contract - that is how 16
  redis legs went red on a healthy gate. `Connection refused (os error 61)` in a harness log is the
  test redis, not the code; `HARNESS_REDIS_REFUSALS=` stamps it, and it reads `0` on every green run.
- **One Postgres AND one shared Redis for the whole fleet.** The shared Redis is the docker
  `infra-redis-1` on `127.0.0.1:6379`; the shared Postgres is `infra-db-1` on `127.0.0.1:5432`.
  The canonical harness may start a PRIVATE redis for the duration of a run and exports
  `TEST_REDIS_URL` / `TEST_METADATA_REDIS_URL` for the ports it actually started - and it MUST reap
  those containers when the run ends, because a leftover container gets adopted by the next run and
  the fleet silently accumulates redis instances. A LANE must never start a redis of its own and
  must never hardcode a port: read the exported names, or use the shared one through
  `rust/tools/pg-shared.sh`'s `nudge_redis_url_live`. Measured 2026-12-05: four stray native
  redis-servers (6377, 6389, 6400, 6411) plus two three-hour-old harness containers were running at
  once; the strays are stopped and the rule is recorded here.
- Reading a variable the harness never exports is the same bug as hardcoding the port. The harness
  exports exactly `TEST_REDIS_URL`, `TEST_METADATA_REDIS_URL`, `NUDGE_TEST_DATABASE_URL` and
  `NUDGE_REQUIRE_REDIS_TESTS` (`rust/tools/test-workspace.sh`); `NUDGE_TEST_REDIS_URL` is not one of them,
  and a fixture that reads it always falls through to its literal — which stayed green for whole published
  gates only while some unrelated `redis-server` happened to own that literal port. When a test fixture
  needs a service, read the exported name, and when a red harness leg cites `(os error 61)` check
  `lsof -nP -iTCP -sTCP:LISTEN` for the literal before blaming the code under test.
- A red harness leg is only a code verdict when the stamps say the environment held: `db_state=reachable`
  at the precheck, no `DB_TRANSITION=down@` line, `HARNESS_DB_STATE=reachable` at the end, and a `0` in
  `HARNESS_DB_LOSS_LINES`. Any of those wrong is an environment event — `docker start infra-db-1
  infra-redis-1`, keep the logs as `/tmp/gate-<X>-runN-*.log`, and re-run. Never publish on a red leg
  with a dead stamp. `rust/tools/pg-shared.sh` decides this state by probing the port, not by trusting
  `docker ps`, so a daemon hiccup cannot fake a failure either.
- Push only after the gate's `GATE_DONE` marker exists. Never force-push.

## The ledger is a counted instrument, not a narrative

`rust/UI_PARITY.md` carries machine-written rows inside `<!-- BEGIN GENERATED ... -->` spans. The
published tally keys on the STATE CELL, so three rules decide whether a row counts at all:

- the state cell holds ONE bare token from the vocabulary (`OPEN`, `CLOSED`, `CEILING`, optionally with
  a suffix such as `OPEN-DOC` or `OPEN-PLANE`); the prose belongs in the row's own description cell. A
  prose state cell counts as NEITHER open NOR closed - the row prints but disappears from the tally,
  which is how a tier can look clean while it is not;
- one id, one owner, one region. Two lanes filing the same id makes the copies disagree and the count
  wrong in both directions;
- every row is a `| id | state | divergence | reference | port | file:line | rows |` line, and the
  region's rows must agree on their column count (`check-ledger-grammar.py` reports the mismatches).

Two read-only instruments: `python3 rust/tools/check-ledger-grammar.py <rows-file> rust/UI_PARITY.md`
reports the mis-shaped rows, and `python3 rust/tools/ledger-open-rows.py` lists the open rows per row
- that list, not a tally, is what the completion audit is judged on. Lanes write their rows in their
OWN file under `rust/parity/`; the coordinator splices the generated spans, and a fold must splice from
the MERGED tree, never from a lane worktree (a worktree copy can be older than the pushed tip, and the
ledger then publishes stale rows).

## A token that expires silently is worse than a missing capture

The reference bearer token lives about 30 minutes. A capture taken with a dead token is well formed and
exits 0 while every selector matches nothing (`elCount` positive, all row counts 0, a
`div.record-error[role=alert]` in the page). So: mint your OWN token per lane
(`python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-<lane>.json`), probe
it with a request that returns countable data before writing anything, and never let a dead token
overwrite an intact reference half - `git show HEAD:<path>` is the way back.

## A measurement is never evidence until it is two-sided

A source grep, an introspection snapshot, or a port-side probe is not a contract. The contract is the
reference answering the same question. Where the reference cannot be observed under the read-only rule,
that is a CEILING with the reason named - not a row left quietly open.

## The harness database is guarded by a live marker, not by a polite variable

On 2026-12-06 a harness leg died mid-run with `DB_TRANSITION=down@…` fourteen minutes into the run, and
its own legs failed in a burst. The cause was a lane recreating the harness database while the leg
was live — the leg was an ENVIRONMENT EVENT, not a code verdict, and the batch had to be re-run.

The guard that should have stopped it had a hole: `nudge_harness_db` came from the environment, so a
lane that set `NUDGE_TEST_DATABASE_NAME` made the guard compare against its own name and the drop
went through with no refusal. Three things now close it:

- the harness database name is a CONSTANT (`nudge_harness_db_name`) and `nudge_pg_assert_writable`
  accepts only the two literal writable names, so an environment override cannot disarm either;
- ownership is proved by a LIVE PID whose own argv names the harness (`NUDGE_HARNESS_OWNS_DB=$$`),
  not by a bare `1` that any caller can type;
- the harness writes a live marker (`/tmp/nudge-harness-live`) for the whole leg, and the marker
  refuses a recreate on its own — a `pgrep -f` pattern can match a lane's OWN command line, a
  marker file cannot.

`bash rust/tools/test-harness-db-guard.sh` proves all of it bites, and it is safe to run while a gate
is live: a stub `docker` on PATH refuses every container call, so no database can be dropped even if
the guard were broken, and the stub's call log proves the refusal happened BEFORE the drop.

## The published ledger is COORDINATOR-owned: never merge a lane's copy of it

`rust/UI_PARITY.md` holds GENERATED blocks that the batch's splice owns: it rewrites them from the
MERGED TREE every cycle. A lane's branch can therefore carry an ANCIENT copy of that file, and
folding such a branch silently replaces the published ledger with that lane's stale snapshot — on
2026-12-06 a fold of a finished lane's measurement artifacts took `rust/UI_PARITY.md` from a tree
that had three generated regions instead of twelve, and the whole tally read ZERO rows.

The rule: when folding a finished lane, take its EVIDENCE (its parity artifacts, its flip pins, its
measurement scripts) and NEVER its copy of `rust/UI_PARITY.md` — that file is the coordinator's, and
the next splice rewrites its blocks from the merged tree anyway. If a lane's delta touches
`rust/UI_PARITY.md`, drop that path from the fold and say so in the commit message.
