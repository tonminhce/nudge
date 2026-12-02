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

1. The relay is not started: `install_relay` (`events/outbox.rs:659`) and `shutdown_relay`
   (`events/outbox.rs:697`) have no call site. Re-checked on `0ea4c830` (the worker-split
   merge), which moved the wiring out of `crates/server/src/main.rs`: that file is now a
   4-line `#[tokio::main]` over `lib.rs`, so the row no longer blocks on the coordinator's
   file. The live points are the worker boot block that spawns the other background loops
   (`consumers.rs:78-80`, beside `auth::session::cleanup_loop`, `file::upload::cleanup_loop`
   and `spawn_deferred_worker`) and the drain block in `consumers::shutdown`
   (`consumers.rs:89-104`, beside `email::worker::shutdown()` at `:101`).
   Where it is installed is a measured decision, not a free choice: `deliver` publishes
   through `state.event_streams` (`outbox.rs:589` and `outbox.rs:632`), which is the
   in-process registry, and `run_api` (`lib.rs:31`) only calls `consumers::register_producers`
   (`lib.rs:45`) while `run_worker` (`lib.rs:66`) calls `consumers::start` (`lib.rs:80`).
   So a relay inside `consumers::start` runs in the process that has no SSE subscribers: it
   would claim rows, mark them `DISPATCHED` and deliver them nowhere, which is worse than the
   present inert-`PENDING` state. Either install it on the API side (correct while one process
   serves both the subscription and the mutation) or land the per-node Redis bus in open row 3
   first and then put it in the worker.
   Until it is installed, `PENDING` rows are inert and only the synchronous publish path
   delivers.
2. `query/runner/merge.rs:212,232,389,416` capture snapshots, so they write batches that
   nothing marks. Mechanism, re-checked on `b8761cc9`: `run_mutation_in_transaction`
   hard-codes `emit_events = true` (`query/runner/mutation.rs:273`, while the `_quiet`
   variant passes `false` at `:306`), so each of those four calls inserts an
   `event_outbox_batch` row and returns it inside `MutationExecution.outbox`
   (`mutation.rs:95`), which `merge.rs` never reads — it has no reference to `outbox` at
   all. `merge.rs` belongs to another lane; either those sites mark after their own
   publish, or the relay owns them once installed.
3. No per-node Redis event bus. The reference channel is
   `EVENT_STREAM_CHANNEL:{workspaceId}:{eventStreamChannelId}`
   (`subscription.service.ts:24-31`) where the id is
   `v5(eventStreamId, '6ba7b810-9dad-11d1-80b4-00c04fd430c8')`
   (`get-channel-id-from-event-stream-id.ts:3-7`), subscribed with
   `subscribeToEventStream` (`subscription.service.ts:54-66`) and drained through
   `subscribeToChannel` (`utils/subscribe-to-channel.ts:4-60`). The port registry is
   in-process only, so two server processes cannot see each other's frames. Needs the `v5`
   feature in the workspace dependency: `rust/Cargo.toml:60`
   `uuid = { version = "1", features = ["v4", "v7", "serde"] }` gains `"v5"`.
4. `updatedCollectionHash` cannot reach the relay path: `rotate_updated_collection_hash`
   is private (`metadata/api/events.rs:94`), so `deliver_metadata`
   (`events/outbox.rs:601`) has no token to attach. The change needed there is to make that
   helper reachable and call it from the relay.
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

## Outbox rows the suite leaves behind

`SELECT status, count(*) FROM core."databaseEvent" GROUP BY status` on the suite database:

| status | rows |
| --- | --- |
| DISPATCHED | 741 |
| PENDING | 10 |

The PENDING breakdown is `person.destroyed` 3, `person.updated` 3, `company.updated` 2,
`person.deleted` 1, `item.updated` 1. Those are the merge plane: `query/runner/merge.rs:212,
232,389,416` capture snapshots through the emitting `run_mutation_in_transaction`, and
`merge.rs` belongs to another lane, so nothing marks those batches. Before the create-path
change the same suite left 14 PENDING rows, 6 of them `company.updated` written twice — once
by the nested upsert mutation and once by the create batch.

## Repro

```sh
cd .worktrees/event-outbox/rust
cargo test -j 2 -p nudge-server --bins -- --test-threads=1 events::outbox
cargo test -j 2 -p nudge-server --bins -- --test-threads=1 a_bulk_upsert_create_leaves_one_owned_event_row
```

`NUDGE_TEST_DATABASE_URL` must point at a database with the `uuid-ossp`, `unaccent` and
`citext` extensions installed; the suite applies `migrations/core` itself. Redis tests need
`TEST_REDIS_URL` and `TEST_METADATA_REDIS_URL` on database indexes that exist on the local
instance (0-15).
