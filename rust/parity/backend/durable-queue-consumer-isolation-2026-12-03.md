# Durable queue consumer isolation — 2026-12-03

Measured on `feature/job-queue`, merge of main `86590ba8`, worktree
`/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/job-queue`. The question is the one
`parity/backend/webhook-queue-consumer-collision-2026-12-03.md` left open for the redis queues: this
port still runs every consumer inside the one server binary (`rust/crates/` declares a server binary
and no worker binary), so does the new Postgres-backed durable queue lose fixture work to a second
consumer the way `nudge:webhook:delivery:v1:*` did?

Answer, measured: **yes for the job names a consumer registers, no for the names it does not**. The
second half is what this branch changes; the first half is the queue working as a queue.

## The mechanism

`store::claim` (`crates/server/src/queue/store.rs:124`) takes the oldest claimable row of a queue with
`FOR UPDATE SKIP LOCKED` and stamps it with the caller's `workerId` and a fresh `leaseToken`. Before
this branch the predicate was `queue + status + runAt <= now()` only, so any consumer polling a queue
could take a row written for a different handler of the same queue. `QueueWorker::handle_job`
(`crates/server/src/queue/worker.rs:262`) then finds no handler for the name and settles the row with
`store::fail(... "No worker registered for the <name> job")` (`worker.rs:276`). Nothing is double-run —
the row has exactly one owner — but the row is destroyed, which is the same failure a test fixture sees
when a background consumer eats its work.

The claim now filters on the names that consumer registered: `QueueWorker::claim` reads its own handler
registry (`worker.rs:216`, `registered_job_names` at `worker.rs:135`) and passes them to
`store::claim`, which adds `AND name = ANY($5)` (`store.rs:139`). A consumer with no handler for a name
cannot see that row at all.

## Row census, two binaries, one shared database

Both cases: the same `nudge_lane_job_queue_v2` database the tests use, the server on its own redis
database (`redis://127.0.0.1:6400/5`) and `SKIP_MIGRATIONS=true`, the server started first, then two
rows inserted straight into `core."queueJob"` on `queue = 'email-queue'` (`registry.rs:92` is what
`Queue::Email` serialises to) — one name nothing registers (`ab-<case>-foreign`), one name the wired
server does register (`EmailSenderJob`, `crates/server/src/email/worker.rs:31`) — then a 10 s wait and
a census. Reproduce with `/tmp/jq-ab.sh <binary> <label>`.

| case | background `nudge-server` | its `store::claim` | `ab-<case>-foreign` | `EmailSenderJob` |
|---|---|---|---|---|
| 1 | `/tmp/nudge-server-nameblind` (the tree with `AND name = ANY($5)` removed, control) | name-blind | `failed`, `worker=15dd20695c45457b87fecf16b91cb7e2`, `attempts=1`, reason `No worker registered for the ab-nameblind-foreign job` | `completed`, same worker, `attempts=1` |
| 2 | `/tmp/nudge-server-fixed` (this branch) | name-scoped | `waiting`, `worker=-`, `attempts=0` — untouched | `completed`, `worker=0e0689f01a8046bc8a7ed3a1bf197404`, `attempts=1` |

Both servers logged the two durable registrations ("the durable email handler is registered", "the
durable webhook batch handlers are registered"), so the poll loop was live in both cases, and case 2's
`EmailSenderJob` row proves it: a consumer that owns a name still claims it across processes. The
difference is only the unowned name.

The control binary was a throwaway build of the same tree with the predicate and its bind removed;
`store.rs` was restored byte-identically afterwards (`cmp` clean, `git status` empty).

Two traps this leg hit and how they showed up, because both produce a silent wrong answer:

- The first "fixed" run measured nothing. The binary had been copied out of
  `/private/tmp/nudge-job-queue-target/debug` before that target dir rebuilt, so it predated the wiring:
  the census came back `waiting` for both rows, which reads exactly like isolation working. It was
  caught by grepping the binary for the registration strings (`the durable email handler is registered`
  absent, `email delivery worker installed` present) and by the server log not carrying either durable
  registration line. Rebuilt, the same case behaves as the table above.
- The queue column is not the enum name. `Queue::Email.as_str()` is `email-queue`
  (`crates/server/src/queue/registry.rs:92`), so rows inserted with `queue = 'email'` are invisible to
  every consumer and the first census looked like a dead worker.

Both probe binaries and the live servers are gone after the run: `core."queueJob"` holds 0 rows and
nothing listens on the probe ports.

## Legs on the merged tree

After the second merge (`fd2759f5`, main `86590ba8`) and the reconciliation merge (`30a6d6dd`, main
`50b00833`, which brought the differ-fidelity tooling and this lane's own code back through
`b821d500`):

- `cargo fmt --all --check` → exit 0.
- `cargo clippy -j 2 -p nudge-server --bins --tests -- -D warnings` → exit 0, 0 warning/error lines,
  `Finished dev profile … in 24.08s`.
- `cargo test -j 2 -p nudge-server --bins -- --test-threads=1 queue` → `test result: ok. 85 passed;
  0 failed; 0 ignored; 0 measured; 1680 filtered out; finished in 13.75s`.

## Test leg against a live consumer

Same pair of binaries, this time with the queue test leg running while the server is up, so the second
consumer is the production shape rather than a hand-inserted row. `/tmp/jq-ab-tests.sh <binary> <label>`:
server on `NODE_PORT=3162` and `redis://127.0.0.1:6400/5` against
`NUDGE_TEST_DATABASE_URL=postgres://…/nudge_lane_job_queue_v2`, then
`cargo test -j 2 -p nudge-server --bins -- --test-threads=1 queue` with
`NUDGE_REQUIRE_REDIS_TESTS=1`, `TEST_REDIS_URL=redis://127.0.0.1:6400/1`,
`TEST_METADATA_REDIS_URL=redis://127.0.0.1:6400/2`, while a one-second psql sampler counts rows whose
`"failedReason"` starts with `No worker registered`.

| case | background `nudge-server` | queue leg | sampled stolen rows |
|---|---|---|---|
| A | `/tmp/nudge-server-nameblind` | `test result: FAILED. 84 passed; 1 failed; 0 ignored; 0 measured; 1680 filtered out; finished in 11.91s` | `stolen=2` |
| B | `/tmp/nudge-server-fixed` | `test result: ok. 85 passed; 0 failed; 0 ignored; 0 measured; 1680 filtered out; finished in 17.55s` | `stolen=0` |
| C | none | `test result: ok. 85 passed; 0 failed; 0 ignored; 0 measured; 1680 filtered out; finished in 11.35s` | — |

The red row in case A is not one of this branch's new rows. It is
`queue::tests::per_queue_concurrency_holds_the_second_job_until_the_first_finishes`
(`crates/server/src/queue/tests.rs:792`), which panics at `tests.rs:860`:

    assertion `left == right` failed: the jobs beyond the concurrency limit stay waiting
      left: 1
     right: 2

The fixture deliberately parks two rows in `waiting` while one runs, which is the shape a foreign poller
can eat: the name-blind server claimed one of them (`store::claim` had no name filter), found no handler
for `queue-test-concurrency`, and settled it with `No worker registered …`. The sampler counted two such
rows in the table during the leg. The assertion is unchanged — the interference is the cause, and the
name filter removes it.

Case B is the same leg, same database, same live server, with only the server's claim predicate
different: 85/0 and the sampler never saw a `No worker registered` row. Case C, the leg this branch
ships with, is the same 85/0 without a second consumer, so the pair is not a load artefact. The case-A
failure is still timing-dependent in the same way the redis pair is — the server polls every 250 ms and
the fixtures claim in a tight loop, so a fixture that does not leave a row parked can win the race. The
row census at the top of this file is the deterministic form of the same measurement.

## Where the Postgres queue differs from the redis one

The redis collision needed a keyspace split to disappear because the two consumers shared one set of
`nudge:webhook:delivery:v1:*` hashes: whichever consumer finished an entry deleted the attempts field
the other was about to read
(`parity/backend/webhook-queue-consumer-collision-2026-12-03.md`). The durable queue keeps its state in
`core."queueJob"` rows, one owner per row via `FOR UPDATE SKIP LOCKED` plus the `(id, status='active',
"leaseToken", attempts)` fence, so two consumers on one table do not corrupt each other's entries — the
`two_replicas_drain_a_shared_queue_without_repeating_a_job` row (`crates/server/src/queue/tests.rs:1656`)
measures 8 rows over 2 replicas as 8 ledger entries, 8 distinct ids, `attempts = 1` on every completed
row. What name-filtering fixes is the *ownership* half: a consumer must not take work it cannot run.

## Still open

- Topology is unchanged and unmeasured against a real deployment: one server binary, no worker binary,
  so every replica installs these handlers (`crates/server/src/main.rs:45-68`). The row census shows two
  live consumers splitting a shared job name correctly (`EmailSenderJob` completed once per server in
  both cases), but that also means a fixture, or a test harness server, that enqueues a name a running
  server owns will have its work taken. Upstream 2.61.0 runs these consumers in the worker app; the
  worker-binary split is tracked separately from this lane.
- This leg measured the queue with a harness-shaped server (same database, own redis database,
  `SKIP_MIGRATIONS=true`). It did not measure the email or webhook delivery effect of the durable handlers
  under a real SMTP endpoint, and the durable retry ceiling for a webhook batch that also passes through
  the redis queue's own `WEBHOOK_MAX_ATTEMPTS` has not been counted end to end.
- These probes ran against `nudge_lane_job_queue_v2`, a database created for the lane. The older
  `nudge_lane_job_queue` still records version `20260101000400` as `core queue job`, the version main
  gives `core database event`, so it cannot migrate forward; it was left in place rather than rewritten.
- The branch merged into main as `b821d500` while these legs were being measured; `git diff main HEAD`
  over `queue/`, `email/`, `webhook/`, `main.rs` and `migrations/core` is empty, so the legs describe the
  code that landed.
