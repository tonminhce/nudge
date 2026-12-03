# Event outbox — measured state, 2026-12-03

Oracle: pinned source `/Users/tonminh-mac/Documents/GitHub/twenty-2610` (Twenty 2.61.0).
Numbers below come from lane databases on `127.0.0.1:5444`; nothing was written to the
reference container on `:3001`.

## What the port does differently

Upstream has no outbox. Its emitter calls `emitAsync` in-process after the metadata run
(`metadata-event-emitter.ts:55-85`) and the listener then pushes to the webhook queue and
publishes the SSE frame (`metadata-events-to-db.listener.ts:53-77`). A crash between the
row write and the emit loses the event.

The port writes one row per upstream event name inside the mutation transaction
(`crates/server/src/events/outbox.rs:168`), so the event survives that window, and the
entry funnels mark the batch when they hand the frame to the subscribers
(`crates/server/src/query/entry/record_events.rs:47,71,74-82`).

## Metadata raise from the workspace migration runner

`crates/server/src/workspace_migrations/runner.rs:318-343` builds the batches from the
migration's universal actions, inserts them on the migration transaction, commits, then
marks the batch. Measured on a fresh lane database while seeding one workspace
(`SELECT "eventName", action, status, jsonb_array_length(payload->'events') FROM core."databaseEvent" WHERE "eventName" LIKE 'metadata.%'`):

| eventName | action | events | status |
| --- | --- | --- | --- |
| metadata.objectMetadata.created | created | 37 | DISPATCHED |
| metadata.fieldMetadata.created | created | 153 | DISPATCHED |
| metadata.fieldMetadataOption.created | created | 65 | DISPATCHED |
| metadata.index.created | created | 123 | DISPATCHED |
| metadata.searchFieldMetadata.created | created | 34 | DISPATCHED |

Name format comes from `compute-metadata-event-name.util.ts:7`
(`metadata.${metadataName}.${type}`), grouping from `metadata-event-emitter.ts:125-161`
(first-seen order, one batch per `metadataName` + `type` pair), and the per-type properties
from `metadata-event.type.ts`: `created` carries `{after}`, `updated` carries
`{after, before, updatedFields, diff}`, `deleted` carries `{before}`.

The runner marks its batch instead of publishing a frame because the port already has a
token-carrying metadata publisher on the API path
(`crates/server/src/metadata/api/events.rs:183-203`); delivering twice from the runner made
a frame without `updatedCollectionHash` reach subscribers.

## Record names on the create path

`create_many_with_event_snapshots` reads its after-images inside the transaction and inserts
the batch before commit (`crates/server/src/query/runner/create.rs:383-423`), so a bulk
create is covered by the same commit as its rows. The nested upsert update runs through
`run_mutation_in_transaction_quiet` (`create.rs:722` → `query/runner/mutation.rs:281`, gate
at `mutation.rs:785`) so the create batch stays the single owner of its rows.

Measured for a two-record bulk upsert where one record matched an existing company:
one `batchId` for the workspace's company rows, and rows
`company.created` (1 event), `company.updated` (1 event), `company.upserted` (1 event), all
`PENDING` until the entry funnel marks them. Pinned by
`query::runner::create::db_tests::a_bulk_upsert_create_leaves_one_owned_event_row_per_upstream_name`.
Non-vacuity: pointing `create.rs:722` back at the loud `run_mutation_in_transaction` makes
that test fail on the owner assertion with two batch ids; no test data changed.

## Verb map, deliberate divergence

Upstream maps an update to both `UPDATED` and `UPSERTED`
(`workspace-repository.ts:99-107`), and its webhook listener registers `UPSERTED` as a
separate consumer (`entity-events-to-db.listener.ts:83`). The port keeps `upserted` on the
create path only, asserted inside `crates/server/src/events/outbox.rs` so a future change
has to argue with the assertion. Settling this needs a two-sided capture of a reference
update frame, which the read-only reference cannot give without a mutation.

## Open rows

1. Relay placement. `install_relay` (`crates/server/src/events/outbox.rs:697`) runs from the
   API boot block `consumers::register_producers`
   (`crates/server/src/consumers.rs:31`); the drains are `consumers::shutdown`
   (`crates/server/src/consumers.rs:107`) and the post-serve path of `run_api`
   (`crates/server/src/lib.rs:64`). `crates/server/src/main.rs` is still the 4-line
   `#[tokio::main]` shell and was not touched. The choice is forced by `deliver` publishing
   through `state.event_streams` (`crates/server/src/events/outbox.rs:600`), which is the
   in-process registry: a relay installed in `consumers::start` runs in the process whose
   registry holds nobody's SSE stream, so it would claim rows, mark them `DISPATCHED` and
   deliver them nowhere. `run_worker` therefore does not install it. Landing the per-node bus
   in open row 3 removes that objection in principle, and moving the relay to the worker is
   now a separate call this lane did not take.
   `claim_with_grace` (`crates/server/src/events/outbox.rs:392`), used by `tick`
   (`:668`), skips rows younger than `RELAY_GRACE_SECONDS` = 5 (`:27`) so the relay cannot
   dispatch a batch whose synchronous funnel publish (`query/entry/record_events.rs:31,39,70`)
   has not finished marking it (`record_events.rs:82`). The loop is restartable through a
   global slot and `is_installed` (`:693`) reads it.
   Pinned by `events::outbox::tests::the_installed_relay_delivers_a_pending_batch_once_and_survives_a_restart`
   (`crates/server/src/events/outbox.rs:1365`): a `PENDING` batch reaches a registered
   subscriber, no second frame arrives over three ticks, the batch is fully `DISPATCHED`, and
   a batch committed while the relay is shut down is read back and delivered once after
   `install_relay` runs again. The `upserted` row of the same batch stays off the subscription
   plane while still being dispatched, which is the reference behaviour
   (`entity-events-to-db.listener.ts:83-93` handles `upserted` by enqueueing agent triggers
   only, never `objectRecordEventPublisher.publish`).
   That half of the claim is a source read of the reference plus the port's own
   `crates/server/src/events/record.rs:134-173`, not a captured reference frame: the reference
   frame for `upserted` only appears if something writes, and the reference at
   `http://127.0.0.1:3001` is read-only. On the port the split is a wire measurement: the
   two-process capture counts 2 `upserted` batches published on the event stream channel against
   0 `upserted` frames reaching the subscriber
   (`two-process-2026-12-03/summary.txt`, `two-process-2026-12-03/redis-monitor.txt`).
   Non-vacuity: removing both `install_relay` calls in that test, fixture untouched, makes it
   fail in the frame wait with `a frame reaches the subscriber: Elapsed(())`.

2. `query/runner/merge.rs:212,232,389,416` are unchanged and still never read
   `MutationExecution.outbox` (`query/runner/mutation.rs:95`): `run_mutation_in_transaction`
   keeps `emit_events = true` at `query/runner/mutation.rs:273` while the `_quiet` variant
   passes `false` at `:306`, so each of those four calls leaves a batch of its own.
   merge.rs belongs to another lane, so the relay now owns those batches: `tick` claims any
   row past the grace window whoever inserted it, `deliver` publishes from the stored payload,
   `mark_dispatched` clears it. Measured on the suite database in the table below: the run with
   the installed relay left `DISPATCHED` 781 and no `PENDING` row, the run before the relay
   existed left `DISPATCHED` 741 and `PENDING` 10. The same transition is visible live on the
   two-process database: `company.updated` from `mergeCompanies` reads `PENDING` in
   `two-process-2026-12-03/outbox-events-immediately-after-merge.txt` and `DISPATCHED` in
   `two-process-2026-12-03/outbox-events-after-relay-ticks.txt` eight seconds later. The
   behavioural difference the merge plane now has: merge never published while it held the
   transaction, so a merge frame reaches a subscriber up to `RELAY_TICK_MS` = 1000
   (`crates/server/src/events/outbox.rs:31`) after commit instead of never.

3. Per-node event bus. `crates/server/src/events/bus.rs` builds the reference channel name:
   `EVENT_STREAM_CHANNEL:{workspaceId}:{eventStreamChannelId}` (`:32`) where the id is the
   uuid v5 of the event stream id in namespace `6ba7b810-9dad-11d1-80b4-00c04fd430c8` (`:26`,
   `:24`), subscribed per stream and registered in the same active-set key
   `workspace:{workspaceId}:activeStreams` (`:39`) that `subscription.service.ts:24-31,54-66`
   and `get-channel-id-from-event-stream-id.ts:3-7` use. `"v5"` is in the workspace
   dependency (`rust/Cargo.toml:60`). The pinned ids
   (`channel_ids_use_the_upstream_v5_namespace`, `crates/server/src/events/bus.rs:515`) are the
   ones python's `uuid.uuid5` produces for `stream-1` and `stream-2`.
   One node per `AppState`: `AppState::connect` attaches the bus (`state.rs:70`), the SSE
   handler holds a subscription for the life of its response
   (`metadata/api.rs:795`, kept alive inside the stream at `:803`), the drain task publishes
   to every member of the active set (`bus.rs:175`, member list cached 250 ms, `:43`), and the
   reader drops a frame whose `nodeId` is its own (`bus.rs:352`) so a local subscriber is not
   fed twice. Inbound frames land on the targeted methods `deliver_record_batch_from_bus`
   (`events/registry.rs:523`) and `deliver_metadata_from_bus` (`:602`), which do per-stream
   delivery only — the webhook and workflow spawns stay in `publish_record_batch`
   (`events/registry.rs:387-414`) so a frame arriving over redis cannot start them twice — and
   they rebuild the record schema from the cached workspace as the subscriber
   (`events/bus.rs:435-446`).
   Pinned by `events::bus::tests::a_record_batch_published_on_another_node_reaches_this_nodes_stream`
   (`crates/server/src/events/bus.rs:587`): two `AppState` instances, two registries, two node
   ids, one Postgres and one Redis — a batch published on the publisher node reaches the
   stream registered on the subscriber node, and dropping the subscription removes the
   channel id from the shared active set. And by
   `a_batch_published_on_this_node_does_not_echo_back_from_the_bus` (`:732`): the local
   registry still delivers its own batch once and no echo returns from redis. Non-vacuity:
   `attach` without the `run_drain` spawn, both tests otherwise untouched, makes `:587` fail in
   its frame wait while `:732` and the channel-name test stay green.
   The second node in both tests is built from the same `test_config` as the seeded state so the
   active set is one shared instance; pointing it at `TEST_REDIS_URL` instead made the two nodes
   read different redis servers and the shared-set assertion measured an empty set.
   Captured across two real OS processes on 2026-12-03 by `rust/tools/capture-event-bus-two-process.sh`
   (`BINARY=/tmp/nudge-event-delivery-bin/nudge-server`, kept out of the tree's build): node A
   pid 36756 on port 3061 with migrations, node B pid 36776 on port 3062 with
   `SKIP_MIGRATIONS=true`, one database `nudge_bus_two_proc_36735` on `127.0.0.1:5444` and one
   redis `redis://127.0.0.1:6397/7`. `subscriber-node-a.sse.txt` holds 4 frames (1 empty, 3 with
   record events): two `created` companies and one `updated` company whose `diff` moves
   `domainName.secondaryLinks`, all created or merged by node B, every one matched to
   `queryIds: ["bus-query"]` registered on node A. `redis-monitor.txt` holds 6 `MONITOR` lines
   naming `EVENT_STREAM_CHANNEL:71960fdf-1334-4ba1-8163-23fa1496a092:5ea9fba3-473c-580b-ba4d-06563e6ecae2`,
   where the trailing id is python's `uuid.uuid5` of the event stream id in the upstream namespace
   (`channel.txt`), and `bus-before.txt`/`bus-after.txt` show `PUBSUB NUMSUB` 1 and that same id
   as the only member of `workspace:<id>:activeStreams`. `summary.txt` also counts the
   `upserted` batches published on the channel (2) against the `upserted` frames reaching the
   subscriber (0), the open row 1 split, measured on the wire. Producing commands are in
   `commands.txt`, the node pids in `pids.txt`. The relay's rotation arm of open row 4 did not
   fire in this capture: both node logs carry 0 relay warnings, so that leg stays measured by the
   unit instrument only.

4. `rotate_updated_collection_hash` is `pub` (`crates/server/src/metadata/api/events.rs:94`)
   and the relay calls it when the row carries no token
   (`crates/server/src/events/outbox.rs:642`, inside `deliver_metadata` at `:612`), so a
   relayed metadata frame reaches the subscriber with `updatedCollectionHash` set to the token
   the collection key `flat{Capitalized}Maps:{workspaceId}:hash` now holds. Pinned by
   `events::outbox::tests::a_relayed_metadata_batch_carries_a_rotated_collection_hash`
   (`crates/server/src/events/outbox.rs:1492`), which reads that redis key and compares it with
   the frame token across two consecutive relayed batches. Non-vacuity: making that arm return
   `None` instead of rotating, fixture untouched, fails the test at its token `expect`
   (`crates/server/src/events/outbox.rs:1566`).

5. `publish_queue_job` (`events/registry.rs:500`) still has no production caller. The
   queue-job state the lane said was missing now exists: `queueJob` appears in seven files
   under `crates/server/src` (`queue/store.rs`, `queue/tests.rs`, `events/payload.rs`,
   `events/registry.rs`, `metadata/api.rs`, `metadata/api/selection.rs`,
   `metadata/api/service.rs`), the `broadcastTo` column is mapped in `queue/job.rs:185` and
   the builder `with_broadcast_to` exists at `queue/job.rs:118`. What is still missing is
   any use of it: `with_broadcast_to` has zero callers outside `queue/job.rs`, and the
   state constants (`ACTIVE`/`COMPLETED`/`FAILED`, `queue/job.rs:16-20`) are not hooked to
   the event registry. Upstream writes it in the driver — worker hooks `active`,
   `progress`, `completed`, `failed` at `bullmq.driver.ts:472-484` call `emitJobChange`
   (`bullmq.driver.ts:590-613`), which drops the event unless `job.opts.broadcastTo` is set
   (`bullmq.driver.ts:616-621`, stored at `:645`, re-attached at `:1220`), the event name is
   `queue.job-changed` (`queue-job-changed-event.constant.ts:1`), and the listener builds
   `{jobId, state, attemptsMade, failedReason, progress, enqueuedAt, startedAt, finishedAt}`
   (`queue-job-event.listener.ts:25-66`). One producer in the whole server sets
   `broadcastTo`: `modules/emailing/services/add-people-to-message-list-job.service.ts:139`.
6. Workflow database-event trigger matching
   (`computeTriggerEventNamesMatchingEvent`, `filterEventsMatchingDatabaseEventTrigger`) is
   unported, so an outbox row cannot start a workflow.

## Gate record, 2026-12-03, tree `c50fbc74`

| instrument | result |
| --- | --- |
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test -j 2 -p nudge-server --bins` | 1634 passed / 1 failed |

The single failure is `query::visibility::db_tests::channel_visibility_masks_database_queries_and_injects_find_one_relation_columns`
at `crates/server/src/query/visibility.rs:3218`, where `attachment.targetMessage` projects
NULL. Measured identically at main's tip `401ffddb` on its own fresh database (checkout
verified: `git rev-parse --short HEAD` = `401ffddb`), so it is a row the batch carries, not
one this lane changed.

## Gate record, 2026-12-03, tree `7a1b3430`

| instrument | measured |
| --- | --- |
| `cargo fmt --all --check` | exit 0 |
| `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` | exit 0 |
| `bash tools/test-workspace.sh` | exit 0 |

The harness run booted against database `nudge_workspace_test_36544` on `127.0.0.1:5444`,
isolated redis on port 6386 and metadata redis `redis://127.0.0.1:6380/15`. Its `nudge-server`
library suite reported `test result: ok. 1937 passed; 0 failed; 0 ignored; 0 measured;
0 filtered out; finished in 181.97s`, and inside the same run each of
`events::bus::tests::channel_ids_use_the_upstream_v5_namespace`,
`events::bus::tests::a_record_batch_published_on_another_node_reaches_this_nodes_stream`,
`events::bus::tests::a_batch_published_on_this_node_does_not_echo_back_from_the_bus`,
`events::outbox::tests::the_installed_relay_delivers_a_pending_batch_once_and_survives_a_restart`
and `events::outbox::tests::a_relayed_metadata_batch_carries_a_rotated_collection_hash`
reported `ok`. The other crates in the same run reported 5, 381 and 171 passed and one ignored.
The `query/visibility.rs:3218` row that failed at `c50fbc74` reported `ok` here; it arrived with
the `origin/main` merge `ab006d62`, not from this lane.

The harness run before `11ba3b43` (tree `8c702574`) reported `1935 passed; 2 failed` and exit
101. Both failures were `events::bus` assertions on the shared active set (`left: []`, right the
channel id). Cause: the second node took its redis from `TEST_REDIS_URL` (the harness's port
6386) while `seeded_workspace` builds `AppState` from `test_config`, whose `redis_url` is
hardcoded to `redis://127.0.0.1:6397` (`crates/server/src/query/runner/test_support.rs:22`), so
the two nodes registered on different redis servers. `11ba3b43` builds both nodes from
`test_config`; no assertion changed. A filter-only recheck with
`TEST_REDIS_URL=redis://127.0.0.1:6399`, an instance neither node touches, reported
`test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 1934 filtered out; finished in 4.74s`.

## Outbox rows the suite leaves behind

`SELECT status, count(*) FROM core."databaseEvent" GROUP BY status` on the suite database, same
harness, same tree, before and after the relay was installed in `consumers::register_producers`:

| status | rows, suite `nudge_workspace_test_11846` (no installed relay) | rows, suite `nudge_workspace_test_4058` (relay installed, tree `ab006d62`) |
| --- | --- | --- |
| DISPATCHED | 741 | 781 |
| PENDING | 10 | 0 |

The PENDING breakdown of the first column is `person.destroyed` 3, `person.updated` 3,
`company.updated` 2, `person.deleted` 1, `item.updated` 1. Those are the merge plane:
`query/runner/merge.rs:212, 232,389,416` capture snapshots through the emitting
`run_mutation_in_transaction`, and `merge.rs` belongs to another lane, so nothing in that path
marks those batches; with the relay installed the same query returns no `PENDING` row and the
breakdown query returns nothing. The same five names in the second column count `company.updated`
7, `person.updated` 3, `person.destroyed` 3, `person.deleted` 1, `item.updated` 1, every one
`DISPATCHED`. Before the create-path change the same suite left 14 PENDING
rows, 6 of them `company.updated` written twice — once by the nested upsert mutation and once by
the create batch.

## The relay's metadata audience and the process-wide queue slot, 2026-12-03

Two harness lines blocked batch M; both are in `crates/server/src/events/outbox.rs` and the
durable-queue fixture. The pre-fix failure list is `/tmp/bm-harness3.txt:3584-3601`, the lane's
own reproduction of both on one tree is `/tmp/qr-repro-baseline.txt`
(`test result: FAILED. 0 passed; 2 failed; ... finished in 25.78s`), and the isolation
reproduction is `/tmp/qr-outbox-alone.txt`
(`events::outbox::tests::the_relay_hands_a_recovered_metadata_batch_to_the_durable_webhook_queue`
panicking at `crates/server/src/events/outbox.rs:1351:14: a frame reaches the subscriber:
Elapsed(())`).

### Half (a) was the fixture's missing audience state, not the relay

`events::outbox.rs:1665` asserts both halves of a recovered metadata batch: the frame reaches the
open event stream, and one `core."queueJob"` row named
`crate::webhook::service::DURABLE_METADATA_BATCH_JOB` exists. Half (b) was already satisfied while
half (a) timed out — an instrumented `deliver_metadata` on the scratch database printed the
resolved audience as `QRPROBE resolved=[("view", <recordId>, Some([]), None)]`
(`/tmp/qr-probe1.txt`), and the same run's queue rows read
`webhook-metadata-event-batch | waiting | webhook-queue`.

`Some([])` is the reason no frame arrived. The fixture's stored `after` image carried only
`id` and `name`, so `view_recipient_user_workspace_ids`
(`crates/server/src/events/gate.rs:448`) took the non-`WORKSPACE` branch and answered an empty
recipient list; `MetadataBroadcastContext::may_reach` (`gate.rs:202-228`) then rejects the stream
opened by `lane_auth(workspace_id)`, whose `user_workspace_id` is `None`. That is the port behaving
as upstream does: `getViewRecipientUserWorkspaceIds` returns `undefined` only for
`ViewVisibility.WORKSPACE`, otherwise the creator's `userWorkspaceId` for an `UNLISTED` view with a
creator and `[]` for anything else
(`packages/twenty-server/src/engine/subscriptions/metadata-event/metadata-event-publisher.ts:50-71`),
the `view` case of `resolveRecipients` calls it at `:140-190`, and
`workspace-event-broadcaster.service.ts:69-79` delivers a frame only when
`authContext.userWorkspaceId` is in a present recipient list. A real view create therefore carries
`visibility` in its `after` image, which the port's own live publisher already models
(`crates/server/src/metadata/api/events.rs:413-425` emits `"visibility": "WORKSPACE"`, and the
sibling fixture at `events/outbox.rs:1564` of
`a_relayed_metadata_batch_carries_a_rotated_collection_hash` does the same).

The change is therefore in the scenario's state, at `events/outbox.rs:1708`, and every assertion in
the test is untouched. Non-vacuity: without the `visibility` key the test fails at `:1351` with
`Elapsed(())` on the same tree (`/tmp/qr-outbox-alone.txt` pre-fix capture), and with it the test
passes alone in 3.05 s.

### Half (b) of the other test: the queue slot was pinned for the whole process

`query::entry::graphql::tests::bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`
passed alone and failed only inside the lib target
(`graphql.rs:8468:9: waiting for bulk webhook delivery: Elapsed(())`,
`:8684: webhook receiver signal: RecvError(())`). `static SHARED_WORKER: OnceLock<Arc<QueueWorker>>`
(`crates/server/src/queue/mod.rs:24`, pre-fix) made the first `queue::install` call in the process
permanent, and two tests called it: `events/outbox.rs:1688` and `metadata/api/events.rs:441`. The
worker they got had no handlers registered and never ran `start` — registration and `start` live only
in `consumers::register_producers`/`consumers::start` (`crates/server/src/consumers.rs:17,35`), which
tests never call — so the slot stayed occupied by a queue that only drains. Later in the same binary,
the bulk test's record batches reached
`webhook::service::spawn_record_event_delivery` (`crates/server/src/webhook/service.rs:613-643`),
whose first branch is `if enqueue_record_event_batch(&batch).await { return; }`; with the slot
occupied the enqueue succeeded against the test database's `core."queueJob"` and the direct dispatch
never ran, so no POST reached the test's listener. Measured: after a filtered run of the pair, the
scratch database held `webhook-record-event-batch | waiting | 6` rows whose `workspaceId` was the
bulk test's workspace `2a376d73-1e86-46e8-899c-b01a9686cb82`.

Ruled out with the same runs: a `WEBHOOK_DISPATCHER` `OnceLock` collision — the bulk test asserts its
own install succeeds (`query/entry/graphql.rs:8522`), so no earlier test had taken that slot; the
shared `DB_TEST_LOCK` — both tests hold it, and each passes alone; and `queue::consumer::namespaced`
pinning a namespace — nothing in the tree sets `NUDGE_QUEUE_CONSUMER`
(`crates/server/src/queue/consumer.rs:5` is the only reference) and the webhook/email tests build
their queues with explicit `with_prefix`.

The fix replaces the `OnceLock` with a replaceable slot plus a scoped guard
(`queue/mod.rs:25-77`): `install_scoped` swaps in a worker and returns a `QueueInstallGuard` whose
`Drop` stops that worker and restores the previous occupant only if the slot still points at it
(`Arc::ptr_eq`). The test leak sites take the guard (`events/outbox.rs:1688`, and
`metadata::api::events::tests::lane_state` now returns it at `:427-447` so the two callers at
`:493`/`:606` hold it for the life of the test); production keeps `install`, which still pins the
process-wide worker at `consumers.rs:17,35`. `crates/server/src/query/entry/graphql.rs` was not
touched — the cause is the queue layer, and the test's assertions stand.

`crates/server/src/email/queue.rs:385-389` also carries the `email/queue.rs` hunk of
`rust/parity/events/HANDOVER-queue-consumer-namespace.patch` (task #166), so `RedisEmailQueue::new`
now routes through `queue::consumer::namespaced(EMAIL_QUEUE_PREFIX)`. It has one production caller
(`email/worker.rs:64`); tests build with `with_prefix`, so the change is key-prefix only. The patch's
`workflow/queue.rs` hunk was not applied — that file belongs to another lane and still has the
pre-image (`crates/server/src/workflow/queue.rs:195-210` has no `prefix` field).

### Relay-vs-live metadata webhook audience, still open

The live publisher filters the webhook leg by workspace visibility
(`metadata/api/events.rs:296`, helper at `:21-43`: only events whose resolved
`recipient_user_workspace_ids` is `None` may produce webhook events for `view` and the
`VIEW_CHILD_METADATA_NAMES`), while the relay builds `webhook_events` from the whole batch without
that filter (`events/outbox.rs:664-675`, enqueued at `:688`). A recovered `UNLISTED` view batch
therefore reaches webhooks on the relay path and not on the live path. Not changed in this lane: it
needs a two-sided webhook capture, and the reference at `http://127.0.0.1:3001` is read-only, so no
capture of a reference view-webhook delivery exists here.

### Gate record, 2026-12-03, lane `feature/queue-relay`

Harness: scratch database `nudge_probe_qr` on `127.0.0.1:5444` (created for this lane with
`uuid-ossp`, `unaccent`, `citext`; the shared parity database was not used), redis
`127.0.0.1:6379` db 0 and `127.0.0.1:6380` db 15, `NUDGE_REQUIRE_REDIS_TESTS=1`,
`CARGO_TARGET_DIR=/tmp/nudge-target-queue-relay`, every cargo call with `-j 2`, run from
`.worktrees/queue-relay/rust`. Environment exported from `/tmp/qr-env.sh` (values never printed).

| command (`cargo test -j 2 -p nudge-server --lib -- …` unless noted) | result line | log |
| --- | --- | --- |
| `-- --test-threads=1 events::outbox::tests::the_relay_hands query::entry::graphql::tests::bulk_graphql`, tree before the guard and before the `visibility` key | `FAILED. 0 passed; 2 failed` (25.78 s) | `/tmp/qr-repro-baseline.txt` |
| `-- --test-threads=1 events::outbox::tests::the_relay_hands`, tree before the fix | `1 failed`, `outbox.rs:1351: a frame reaches the subscriber: Elapsed(())` | `/tmp/qr-outbox-alone.txt` |
| same pair, final tree | `ok. 2 passed; 0 failed; 0 ignored; 0 measured; 2303 filtered out; finished in 6.03s`, `RC=0` | `/tmp/qr-final-combined.txt` |
| `-- --test-threads=1 events::outbox::tests::the_relay_hands`, final tree | `ok. 1 passed; … 2304 filtered out; finished in 3.05s`, `RC=0` | `/tmp/qr-final-outbox-alone.txt` |
| `-- --test-threads=1 query::entry::graphql::tests::bulk_graphql`, final tree | `ok. 1 passed; … 2304 filtered out; finished in 2.74s`, `RC=0` | `/tmp/qr-final-bulk-alone.txt` |
| `-- --test-threads=1 queue webhook:: events::outbox` | `ok. 175 passed; 0 failed; … 2130 filtered out; finished in 26.69s`, `RC=0` | `/tmp/qr-final-legs.txt` |
| `-- --nocapture --test-threads=1 metadata::api::events` | `ok. 8 passed; 0 failed; … 2297 filtered out; finished in 0.05s`, `RC=0` | `/tmp/qr-final-meta-leg.txt` |
| whole lib target, `-- --test-threads=1`, tree before the reflow | `ok. 2305 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 184.81s`, `RC=0` | `/tmp/qr-full-lib.txt` |
| whole lib target, `-- --test-threads=1`, committed tree `3b39b328` after `truncate core."queueJob", core."databaseEvent"` | `ok. 2305 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 218.19s`, `RC=0` — the two lane tests appear by name at `/tmp/qr-final-full-lib.txt:542,1118` | `/tmp/qr-final-full-lib.txt` |
| `cargo fmt --all --check` | `FMT_RC=0`, no diff | `/tmp/qr-fmt.txt` |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | `CLIPPY_RC=0`, `Finished` in 48.76 s, no `warning:`/`error:` line | `/tmp/qr-clippy.txt` |

`events::outbox::tests::the_relay_hands_…` half (b) is visible in the database after the run: the
last eight `core."queueJob"` rows read
`webhook-metadata-event-batch|waiting|webhook-queue` (`/tmp/qr-outbox-db-final.txt`), and the frame
wait at `events/outbox.rs:1351` returns in the same tick.

The `metadata::api::events` leg is fast because `lane_state` reuses an already migrated schema; it
is not vacuous — the same test binary, same filter, with `NUDGE_TEST_DATABASE_URL` pointed at a
nonexistent database panics at `crates/server/src/metadata/api/events.rs:438` with
`applying the core migrations: "… database \"qr_no_such_db\" does not exist"`
(`/tmp/qr-meta-nonvacuous-bad.txt`, exit 101) while it passes in 0.13 s against `nudge_probe_qr`
(`/tmp/qr-meta-nonvacuous-real.txt`).

## Repro

```sh
cd .worktrees/event-delivery/rust
CARGO_TARGET_DIR=/tmp/nudge-event-delivery-target cargo test -j 2 -p nudge-server --lib events::outbox -- --test-threads=1
CARGO_TARGET_DIR=/tmp/nudge-event-delivery-target cargo test -j 2 -p nudge-server --lib events::bus -- --test-threads=1
CARGO_TARGET_DIR=/tmp/nudge-event-delivery-target cargo test -j 2 -p nudge-server --lib -- --test-threads=1 a_bulk_upsert_create_leaves_one_owned_event_row
bash tools/test-workspace.sh   # canonical harness, creates its own database and redis
BINARY=/tmp/nudge-event-delivery-bin/nudge-server bash tools/capture-event-bus-two-process.sh
```

The last line boots two `nudge-server` processes against one fresh database and one redis and
writes `parity/events/outbox/two-process-<date>/`; it needs a built binary at that path and a
redis database index that exists on the local instance. The two `events::bus` tests read the
redis of `test_config` (`crates/server/src/query/runner/test_support.rs:22`), not
`TEST_REDIS_URL`, because the active set they assert on is the one both nodes share.

`NUDGE_TEST_DATABASE_URL` must point at a database with the `uuid-ossp`, `unaccent` and
`citext` extensions installed; the suite applies `migrations/core` itself. Redis tests need
`TEST_REDIS_URL` and `TEST_METADATA_REDIS_URL` on database indexes that exist on the local
instance (0-15).
