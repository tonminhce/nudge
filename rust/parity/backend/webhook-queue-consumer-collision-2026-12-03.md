# Webhook queue consumer collision — 2026-12-03

Measured on `feature/gate-leg-e` at `fbb335b4` (branch point main `539c954b`), worktree
`/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/gate-leg-e`. Read-only reference
`http://127.0.0.1:3001` was not needed: the expectation under test is satisfiable, and the
red is not in the assertion.

## The row

`webhook::service::tests::process_claimed_retries_subscription_reload_failures_only_to_the_queue_limit`
(`crates/server/src/webhook/service.rs:915`) panics at `crates/server/src/webhook/service.rs:949`:

    reading bounded retry attempt count: Response was of incompatible type -
    TypeError: "Response type not convertible to numeric." (response was nil)

The fixture enqueues with `now_ms = 0` (`service.rs:924`), claims with `now_ms = 0`
(`service.rs:931`), calls `process_claimed`, then reads
`HGET nudge:webhook:delivery:v1:attempts <claimed.job.id>` and expects `attempt + 1`.

## Commands

Each case ran with `NUDGE_REQUIRE_REDIS_TESTS=1`,
`NUDGE_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/nudge_lane_gate_leg_e_full`,
`TEST_REDIS_URL=redis://127.0.0.1:6391` (a `redis:7` container restarted before every case),
`TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15`, `CARGO_TARGET_DIR=/private/tmp/nudge-gate-leg-e-target`, and

    cargo test -j 2 -p nudge-server --bin nudge-server -- --test-threads=1 --exact <test>

Cases 2 and 3 additionally had a `./target/debug/nudge-server` process of this same build
listening on 3143 / 3144, logging "webhook dispatcher installed" once. Kept output:
`/tmp/gate-leg-e-ab.log` (cases 1-4), `/tmp/t-wh-retry.log`, `/tmp/t-bin-full2.log`,
`/tmp/gate-leg-e-harness.log`. Reference legs showing the same panic: `/tmp/gate-probe3.log`
(`test result: FAILED. 1638 passed; 2 failed`), `/tmp/gate-e-harness.log:2403`.

| case | background `nudge-server` | its `REDIS_URL` | result |
|---|---|---|---|
| 1 | none | — | `test result: ok. 1 passed; 0 failed` |
| 2 | yes | `redis://127.0.0.1:6391` (database 0, what `tools/test-workspace.sh` did before this fix) | `test result: FAILED. 0 passed; 1 failed`, panic at `service.rs:949:22` with `(response was nil)` |
| 3 | yes | `redis://127.0.0.1:6391/1` (database 1) | `test result: ok. 1 passed; 0 failed` |
| 4 | key census after case 3 | | `nudge:webhook:delivery:v1:*` in database 0: 202 keys; in database 1: 0 keys |

Case 1 also holds for the whole binary: with no second consumer, the serial `nudge-server` bin
suite is `test result: ok. 1631 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;
finished in 100.32s` (`/tmp/t-bin-full2.log`), and the canonical leg
(`bash rust/tools/test-workspace.sh` with the database-1 server) is
`test result: ok. 1631 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 98.26s`
(`/tmp/gate-leg-e-harness.log`).

## Mechanism

The counter is written before the retry branch reads it, and it is written under the claimed
job id: `ENQUEUE_SCRIPT` `HSET {prefix}:attempts <id> 0` (`crates/server/src/webhook/queue.rs:25`),
`CLAIM_SCRIPT` `HSET {prefix}:attempts <id> <attempts>` (`queue.rs:33`, `:47`),
`RELEASE_SCRIPT` `HINCRBY {prefix}:attempts <id> 1` on the `retry` argument (`queue.rs:55`, `:63`).
The only `HDEL {prefix}:attempts <id>` is in `FINISH_SCRIPT` (`queue.rs:66`) and `DISCARD_SCRIPT`,
so a nil read means another consumer finished the job.

That consumer is the harness's own background server. `service.rs:539` `install()` is called from
`crates/server/src/main.rs:47` and spawns `WEBHOOK_DELIVERY_WORKER_COUNT = 4` workers
(`service.rs:36`, `service.rs:560`), each claiming with a real clock
(`service.rs:315`, `unix_millis()`), polling every `WEBHOOK_QUEUE_POLL_INTERVAL_MS = 250` ms.
The fixture claims with `now_ms = 0`, so the lease it takes puts the job back in `due` at
`0 + WEBHOOK_QUEUE_LEASE_MS = 30000` (`queue.rs:49`), i.e. 1970-01-01T00:00:30Z. Any real-clock
worker therefore finds it due, re-claims it (`queue.rs:42` `HINCRBY`, so the counter goes to 1
under the server's lease token) and finishes it — `load_workspace_webhooks` on the server's own
database returns no subscription for the fixture's random workspace id, so `process_claimed`
takes the `discarded` branch (`service.rs:383`) and `FINISH_SCRIPT` deletes the attempts field
the fixture is about to read. The fixture's own `release_with_connection` is then fenced off by
`RELEASE_SCRIPT`'s lease-token guard (`queue.rs:58`), which is the queue behaving correctly.

`tools/test-workspace.sh` gained that background server in `d93687ef`, and it took
`REDIS_URL="redis://127.0.0.1:${redis_port}"` — database 0, the same database the fixtures use
through `crate::test_support::test_redis_url()` (`crates/server/src/test_support.rs:1`). No test,
assertion, or product-code path changed here: the fix gives the harness server its own database
index, which is the isolation rule already recorded for redis-using families in
`rust/DECISIONS.md:16` ("the two families never share a database") and the same device the
neighbouring webhook fixtures use for themselves (`isolated_queue_client`, `service.rs:673`,
databases 7/8/9).

## Second A/B, on the row the host review named (2026-12-03)

Same private redis (a `redis-server` on 127.0.0.1:6392 started for this probe) and the same
isolated database, one case per server start, `/private/tmp/nudge-gate-leg-e-target/debug/nudge-server`
on `NODE_PORT=3144`, `SKIP_MIGRATIONS=true`:

- shared keyspace, the old harness config (`REDIS_URL=redis://127.0.0.1:6392`, database 0),
  `/tmp/gl2-case-a.log`, server log `/tmp/gl2-server-a.log`:
  `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1630 filtered out; finished in 0.84s`
- isolated keyspace, the shipped change (`REDIS_URL=redis://127.0.0.1:6392/1`, database 1),
  `/tmp/gl2-case-b.log`, server log `/tmp/gl2-server-b.log`:
  `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1630 filtered out; finished in 0.57s`

Both servers logged `webhook dispatcher installed`, so the four competing workers were live and
polling in the first case; after the second case the census was 60 `nudge:webhook:delivery:v1:*`
keys on database 0 (the test's own) and 0 on database 1, which is the isolation working.

So the exhausted-bucket row is **not** the discriminating pair: it is green with the shared keyspaces
too. That is a race, not an absence of interference — the test claims in a tight loop right after
`dispatch_record_events`, while the server workers poll every 250 ms, so on an idle machine the test
usually wins all 60 claims. `service.rs:1448` asserts on `delivered_jobs`, the count of jobs *the test
itself* claimed, so a `left: 2, right: 60` reading still means another consumer took 58 of them; the
parent's complete serial leg recorded exactly that and passed the same row on the next leg. Under the
loaded leg the race goes the other way, and the database-1 isolation removes the competing consumer for
it. This row stays open as timing-dependent; it was not made deterministic by either configuration here.

The deterministic pair remains the one in the Commands section above: with the harness server on the
tests' database the fixture goes red at `service.rs:949` (a foreign consumer finished the job and
deleted the counter), and the same fixture on a server holding its own database goes green.

## Still open

- Two live consumers on one redis keyspace do claim each other's entries — measured, not inferred:
  the harness server re-claimed a job the `process_claimed_retries` fixture had enqueued and leased,
  and its finish path deleted that job's attempts field under the fixture's feet (`queue.rs:66` is the
  only writer of that deletion). The lease-token fence (`queue.rs:58`) correctly stops the fixture from
  clobbering the foreign lease, so nothing in the queue misbehaves per entry; what is missing is any
  namespacing of the queue per consumer. The harness change only removes the *test harness's* second
  consumer; it does not address the behaviour itself.
- The port runs its queue consumers inside the API server process: `rust/crates/` declares one
  server binary and no worker binary, so two server replicas sharing one redis already share
  these queues, which is the production shape of the row above. Upstream 2.61.0 runs the
  message-queue consumers in the worker app. Splitting that topology is a design row, not part
  of this leg.
