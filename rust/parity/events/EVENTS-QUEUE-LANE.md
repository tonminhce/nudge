# Events-queue lane — rows #151, #166, #152

Branch `feature/events-queue`, base `6027a0b7`. Everything here is measured on the port against the
read-only reference where a read-only capture is possible; where it is not, the reference contract is
taken from the compiled source shipped in the container and the row is marked as a one-sided
convergence. No reference row was written, no token value is stored in any artifact in this
directory, and `rust/research/metadata-events.md` / `rust/FEATURE-PARITY.md` / `rust/UI_PARITY.md`
are untouched by this lane — prose that belongs to them is handed back under
[Corrections for other files](#corrections-for-other-files).

## #151 — a claimed durable job reaches a subscriber

### Wiring (source, this branch)

| seam | file:line | content |
| --- | --- | --- |
| observer installed with the consumers | `crates/server/src/consumers.rs` (`start`) | `queue::worker::set_observer(Box::new(QueueJobEventObserver))` runs on the same path that starts the webhook/email/workflow consumers, i.e. in the worker process only |
| the only caller of `publish_queue_job` | `crates/server/src/events/queue_job.rs` | builds the batch envelope, filters by driver state and recipient scope, publishes on the `stream:<workspaceId>:events` channel |
| the hook the driver calls | `crates/server/src/queue/worker.rs` | `JobObserver` fires on claim (`active`), on completion and on the failure terminal state |
| frame shape | `crates/server/src/events/payload.rs` | `QueueJobEvent::to_json` |
| cross-process delivery | `crates/server/src/events/bus.rs`, attached at `state.rs:70` via `bus::attach` | the publisher sends on `EVENT_STREAM_CHANNEL:<workspaceId>:<uuidv5(eventStreamId)>` (`bus.rs:24`, `bus.rs:33-37`, pinned by `channel_ids_use_the_upstream_v5_namespace`); an `active_streams_key` member (`bus.rs:40-41`) is refreshed by the owning process's heartbeat and dropped on expiry, so a foreign claimer reaches only the stream an owner is still holding |

`run_api` (`lib.rs:46`) calls `consumers::register_producers` only; `run_worker` (`lib.rs:83`) calls
`consumers::start`. The durable queue is therefore claimed exclusively by the `nudge-worker` binary,
which is what makes the event "cross-process" by construction rather than by configuration.

### Live, two processes

`run-port-queue-job-capture.sh` starts `nudge-server` on `NUDGE_META_PORT` (3041) and `nudge-worker`
against the same lane database from `/tmp/nudge-meta-event.env`, waits for the worker's
`nudge worker consuming` line, then runs `capture-port-queue-job-frames.py`. The capture signs a
fresh workspace up over `POST /auth/sign-up`, decodes its own `userWorkspaceId` from the JWT, opens
`onEventSubscription` selecting all eight `JobStatus` fields, and inserts two rows into
`core."queueJob"` — one addressed (`broadcastTo = {"workspaceId":…,"userWorkspaceId":…}`) and one
control (`broadcastTo` NULL) — then deletes both in the trap.

Artifact: `port-queue-job-frames.json`, captured 2026-12-03 09:12 local against
`http://127.0.0.1:3041` with the two binaries built from this tree.

| observation | value |
| --- | --- |
| stream open | `[[200, "text/event-stream"]]` |
| addressed job `72159e8c…` | `finalRow` `{status: "completed", attempts: 1, failedReason: null}`; two frames, states `ACTIVE` then `COMPLETED` |
| `ACTIVE` frame as it left the server | `{"jobId":"72159e8c…","state":"ACTIVE","attemptsMade":1,"failedReason":null,"progress":null,"enqueuedAt":1796263947102,"startedAt":1796263947126,"finishedAt":null}` |
| `COMPLETED` frame | the same eight keys with `finishedAt: 1796263947132` |
| control job `4173bc65…` (`broadcastTo` NULL) | `finalRow` `{status: "completed", attempts: 1}` and `frames: []` |
| queue key layout under this run | `queue: "webhook-queue"`, `queueConsumerEnv: null` — the unset namespace keeps the released keys |

The control row is the recipient gate proven from the outside: a job the queue happily runs produces
no event unless something addressed it to a principal. The same rule is pinned in-process by
`events/bus.rs::a_queue_job_published_on_another_node_reaches_the_owner_stream_only` (an active stream
on another node receives it, an idle one and a foreign-workspace one do not) and by the observer
tests in `events/queue_job.rs`.

The eight-key frame above is the point of the shape change described next: it arrived over the wire as
`text/event-stream` from a second process, with the unset nullables present rather than absent.

### The frame carries every declared key

The reference declares `JobStatus` with 8 fields, 4 of them nullable
(`reference-properties-type-2026-12-02.json`, from the compiled `job-status.dto.ts`), and its
publisher sets `startedAt`/`finishedAt` only for the matching states
(`queue-job-event.listener.ts:74-93`). The open question was whether the reference *response* omits
an unset field or returns it as `null`. The reference cannot be enqueue-probed (read-only), so it was
settled from the executor it actually runs: `/app/node_modules/graphql/package.json` reports
`graphql@16.14.2`, and in that version `completeValue` (`/app/node_modules/graphql/execution/execute.js:828`)
takes the nullable branch `if (result == null) return null` (`:854-855`) — a missing source value
becomes `null`, not an absent field — and `executeFields` (`:646`) then writes the response key for
anything that is not `undefined` (`:661-662`). A reference `active` frame therefore carries
`failedReason: null, progress: null, finishedAt: null`.

The port omitted those keys. `QueueJobEvent::to_json` now emits all 8 in DTO order with explicit
nulls, and the three pins were re-pointed at that contract rather than loosened:
`events/registry.rs::queue_job_events_carry_every_declared_field_with_nulls_for_unset_ones` asserts
the exact key list and round-trips through `from_json`;
`events/queue_job.rs::the_frame_matches_the_reference_job_status_fields` asserts the same 8 keys on a
minimal event and asserts the reference's own conditional pattern (complete on `completed`,
`startedAt`/`finishedAt` null on `active`); `queue::job::job_event_uses_the_upstream_field_names_and_clamped_progress`
keeps the progress clamp at 100.

### Still open

- `JobInput::with_broadcast_to` (`queue/job.rs:118`) has **zero** call sites in the workspace, so no
  production enqueue addresses a job for broadcast. Upstream sets `broadcastTo` from its workflow and
  campaign job call sites. The frame is reachable — the capture above proves it — but a real product
  flow only gets one once an enqueue site chooses an audience. That is a wiring row for the queue
  owner, not a shape row.
- The reference queue-job frame is uncaptured. Its `queueJobEvents` subscription root is
  entitlement-gated on the live instance and enqueueing a job there would mutate the reference.
- The restart-survival half of the row is **not** closed and is bigger than a producer flip. Measured on
  `main` `004c0d0e`: `spawn_record_event_delivery` (`crates/server/src/webhook/service.rs:614-645`) and
  `spawn_metadata_event_delivery` (`:647-676`) *do* hand the batch to the durable store
  (`enqueue_record_event_batch` / `enqueue_metadata_event_batch` → `queue::try_enqueue_job`,
  `:679-697`) and fall back to the in-process dispatcher only when that fails — but the whole thing runs
  inside a `tokio::spawn` fired by the synchronous `publish_record_batch`
  (`crates/server/src/events/registry.rs:394`) and by `metadata/api/events.rs:244`. A crash between the
  mutation committing and that spawned task enqueueing still loses the batch. Closing it means awaiting
  the existing async entry points inside the mutation's own transaction, which makes
  `publish_record_batch` async across every query/metadata call site — a cross-cutting refactor, and
  `metadata/**` is outside this lane.
- The port's own SSE client cannot deserialize the frame it is being handed.
  `QueueJobEvent.enqueued_at` / `started_at` / `finished_at` are declared `Option<String>`
  (`crates/front-core/src/sse.rs:130-134`), while both sides carry numbers: the reference declares
  `enqueuedAt: Float!`, `startedAt: Float`, `finishedAt: Float`
  (`reference-properties-type-2026-12-02.json`) and the port's server emits unix milliseconds
  (`events/payload.rs`, `QueueJobEvent::to_json`). serde_json rejects integer→String, `decode_event`
  propagates it with `?` (`sse.rs:210`) and `decode_frames` aborts the whole buffer (`sse.rs:198`) —
  so a batch containing one queue-job frame loses the record and metadata events beside it. The
  existing decoder test does not catch it because its frame carries no numeric timestamps
  (`sse.rs:470-477`). It is latent only because no production enqueue addresses a job today; the fix
  is three field types in `front-core`, a crate this lane may not edit, so it ships as
  `HANDOVER-sse-queue-job-frame-types.patch`.

## #166 — per-consumer namespacing of the delivery-queue keys

`FEATURE-PARITY.md:1385-1391` states as an open behaviour row that "there is no per-consumer
namespacing of the queue keys" and that "this port has one binary and no worker app (`main.rs:47`
installs the workers)". The second half is stale on this tip: `crates/server/Cargo.toml:17-19`
declares a `nudge-worker` binary, `crates/server/src/worker.rs:3` calls `nudge_server::run_worker`,
and `lib.rs:83` inside `run_worker` is what calls `consumers::start` — which is also exactly why the
capture in #151 needs two processes. The first half is now closed for the webhook delivery queue.

`crates/server/src/queue/consumer.rs` reads one logical-consumer name from `NUDGE_QUEUE_CONSUMER`
(`QUEUE_CONSUMER_ENV`, `consumer.rs:5`), validates it — 1–`MAX_NAMESPACE_LEN` (32) bytes of
alphanumerics, `-` and `_` only (`consumer.rs:10-15`) — and caches it in a `OnceLock`
(`consumer.rs:8`); `namespaced(base)` (`consumer.rs:49`) joins it to a base prefix with a colon.
Unset, it returns the base prefix unchanged, so a single-consumer deployment stays byte-for-byte on the
released key layout. `webhook/queue.rs:228` feeds the released prefix through that seam once per
instance, and the five builders — `jobs_key`, `due_key`, `attempts_key`, `leases_key`, `receipt_key`
(`webhook/queue.rs:240-257`) — derive from it instead of the module constant; the Lua scripts were
already positional over `KEYS`, so no script text changed.

The prefix is deliberately **not** per-process: the API and the worker must share the queue, they
differ in role, and the knob exists so an operator who runs a second, unrelated consumer against the
same Redis can keep it out of the first one's keyspace.

| test | what it pins |
| --- | --- |
| `queue::consumer::an_absent_namespace_leaves_the_key_layout_untouched` | `join(prefix, None)` returns the base prefix byte-for-byte |
| `queue::consumer::a_namespace_lands_between_the_prefix_and_the_suffix` | the namespace goes after the base prefix (`nudge:webhook:delivery:v1:worker-a`), so a version bump still re-keys both consumers together |
| `queue::consumer::only_a_key_safe_namespace_is_accepted` | the validation matrix: alphanumerics plus `-` and `_` up to 32 bytes accepted (`worker-a`, `Stage_2`); empty, over-long, space, colon, `*`, non-ASCII rejected — an invalid value cannot silently produce a second namespace |
| `queue::consumer::the_deployed_namespace_is_the_shared_default_until_the_env_names_one` | `namespaced()` equals the env-derived join for the real `NUDGE_QUEUE_CONSUMER` value of the process under test |
| `webhook::queue::every_key_of_the_default_consumer_stays_under_the_released_prefix` | the five keys are `nudge:webhook:delivery:v1[:<consumer>]:jobs` / `:due` / `:attempts` / `:leases` / `:receipt:<id>`, derived from one prefix (`webhook/queue.rs:1051-1064`) |
| `webhook::queue::two_consumer_namespaces_never_collide_on_a_key` | all five keys differ between two namespaces |
| `webhook::queue::a_second_consumer_on_the_same_redis_never_claims_the_firsts_jobs` | against a real Redis (`TEST_REDIS_URL`): consumer B sees zero jobs of consumer A, and A's job still round-trips |

Two things stay un-namespaced on purpose: `webhook/rate_limit.rs:16-19` (the speed bucket is keyed
`CounterScope::PerWorkspace`, so a second namespace would double the allowance upstream gives one
workspace) and the two event-stream keys `events/bus.rs:33-37` and `events/bus.rs:40-41` (the channel
and the active-stream set *are* the cross-node hand-off between the process holding the SSE and the
worker claiming the job — splitting them removes #151).

The sibling queues with the same collision shape are outside this lane's ownership, so they ship as
`HANDOVER-queue-consumer-namespace.patch`.

## #152 — how wide the metadata broadcast surface actually is

`metadata-name-census.py` measures both sides without writing anything; the artifact is
`metadata-name-census.json`. Reference side: `docker exec cat` of
`/app/node_modules/twenty-shared/dist/metadata/constants/all-metadata-name.constant.mjs` (43 names)
plus the presence of the five compiled subscription sources. Port side: every
`publish_metadata_event(s)` call in `crates/server/src` outside a `#[cfg(test)]` region, with its
second argument resolved when it is a string literal, plus a word-boundary probe for whether the port
has any mutation entry point for that entity at all.

| bucket | count | names |
| --- | --- | --- |
| reference names the port publishes | 10 | `objectMetadata`, `fieldMetadata`, `index`, `view`, `pageLayout`, `pageLayoutWidget`, `pageLayoutTab`, `commandMenuItem`, `navigationMenuItem`, `validationRule` |
| reference names with the standard `createOne`/`updateOne`/`deleteOne` trio in the port | 3 | `role`, `agent`, `logicFunction` |
| reference names reached only through a differently-named root | 13 | `webhook`, `skill`, `mcpServer`, `frontComponent`, `timelineActivityType`, `relatedRecordPath`, `applicationVariable`, `agentChatChannel`, `viewField`, `viewFieldGroup`, `viewGroup`, `viewSort`, `viewFilter`, `viewFilterGroup` |
| reference names with no mutation literal in the port at all | 17 | `workflow`, `workflowVersion`, `permissionFlag`, `rolePermissionFlag`, `objectPermission`, `fieldPermission`, `roleTarget`, `fieldMetadataOption`, `searchFieldMetadata`, `settingsMenuItem`, `connectionProvider`, `messagingProvider`, the three `rowLevelPermission*` names, `agentChatChannelRole` |
| port names outside the reference set | 0 | — |

Two things follow. First, "33 metadata names are not broadcast" is not one gap but two: **3** names
need a publish call added to code that already exists (`role` is delivered as
`HANDOVER-metadata-roles-publish.patch`), and the other **30** need the entity's metadata mutation
surface before a publish call would have anything to fire on — those belong to the entity-coverage
ledger, not the event ledger. Three port sites pass a non-literal name
(`metadata/api/events.rs:160`, `metadata/api/views.rs:766`, `:801`), so the census counts them as
dynamic rather than attributing a name.

Second, the gating tables the reference applies to these frames are already ported and pinned on
this branch, so no lane should re-do them: `compute-metadata-event-name.util.ts:3-7` →
`metadata.<metadataName>.<created|updated|deleted>`;
`required-permission-flag-by-broadcast-entity-name.constant.ts` and
`broadcast-property-keys-by-gated-entity-name.constant.ts` → `events/constants.rs:9-20`, asserted
against the upstream literals by `the_gated_entity_tables_match_the_upstream_constants`; the recipient
scoping → `events/gate.rs:401-469` (`resolve_recipient_user_workspace_ids` and its per-entity helpers);
the "an `updated` event whose principal lost access gets a synthesised `deleted` frame" rule →
`events/gate.rs:250-301` (`resolve_broadcast_events_with_access_evictions`). The reference publisher applies **no** metadata-name allowlist
(`metadata-event-publisher.ts:159-232`), which is why an unpublished name is invisible to a subscriber
rather than rejected — a pure metadata-frame capture cannot see the difference, only the census can.

### The properties null-key flip is a two-leg change

`reference-properties-type-2026-12-02.json` (introspection **with** an access token) gives the
declared shape the frame must satisfy: `ObjectRecordEventProperties` = `updatedFields: [String!]`,
`before: JSON`, `after: JSON`, `diff: JSON` — all four nullable, and the same DTO backs both the
metadata frames and the record events (`metadata-event.dto.ts:17-18`). The live port capture in
`port-metadata-event-frames.json` (`propertyKeyOrder`) shows what it emits today:

| event type | keys on the wire today |
| --- | --- |
| `created` | `after` |
| `updated` | `updatedFields`, `diff`, `before`, `after` |
| `deleted` | `before` |

So a `created`/`deleted` frame omits three of the four declared keys, which the reference answers with
`null`. Making that change is **two legs, not one**, and the second leg is a landmine:

- **Leg A — `metadata/api/events.rs:151-158`** (core-workflows owns this file). Insert the four
  declared keys unconditionally, null in the unset slots, in the port's existing order. Handed over as
  `HANDOVER-metadata-properties-null-keys.patch`; `git apply --check` rc 0 (verified while main was
  `ef2dcd36`, and every patch target file is byte-identical between this tip and main, so the check does
  not age with the batch).
- **Leg B — `events/gate.rs:100`** (this lane owns it, landed on this branch). The enrichment guard was
  `properties.contains_key("diff")`, which a placeholder `diff: null` satisfies — applied alone, leg A
  would have silently stopped computing `updatedFields`/`diff` for **every** `*.updated` metadata frame.
  The guard now tests for a *non-null* diff, pinned by
  `a_null_diff_placeholder_does_not_block_the_computed_diff`. Behaviour-preserving on main: no producer
  emits an explicit null diff today (`grep` for `"diff": null` / `diff: Value::Null` across
  `crates/server/src` returns nothing), so leg B changes nothing until leg A lands.

What leg A then produces: on **ungated** entities all four keys arrive, null where unset. On the two
**gated** entities (`workflow`, `workflowVersion` — `events/constants.rs:17-20`) `updatedFields: null`
comes through `events/gate.rs:375-377` but a null `before`/`after` is still skipped at
`events/gate.rs:378-381`, so gated frames stay incomplete. That half belongs to the selection-aware
projection row, not to this flip: the reference's key set and order follow the client's *selection*,
which the port approximates with the static picker-key table.

One more unset-vs-empty case the flip does not decide: `metadata_update_diff` (`events/gate.rs:66-94`)
returns an empty vec when only bookkeeping keys changed, so the port emits `updatedFields: []` where the
reference's resolver — which never received an `updatedFields` at all for that payload — would emit
`null`. Untested either way; a reference frame needs a mutation on the read-only instance.

## Batch boundary — `main.rs` and `metadata/api/**`

Checked against main `ef2dcd36` (each `git rev-parse --short main` in this section is a timestamp, not a
merge instruction) because this lane shares the tree with two live lanes:

- `git diff --name-only 6027a0b7..HEAD | grep -E "main\.rs|metadata/api/(handlers|service|selection)\.rs|metadata/api\.rs"`
  → empty. Neither the unlanded range nor the landed range of this branch touches a file the
  core-workflows lane owns, so there is no hunk to shrink and no reformat to revert.
- `rust/crates/server/src/main.rs` is a 4-line shim on both sides; the queue bootstrap the batch is
  protecting lives in `crates/server/src/consumers.rs:17-91` (`queue::install` at `:17`/`:35`,
  `register_durable` at `:47`/`:61`, `start()` at `:65`) and `crates/server/src/lib.rs:46`/`:83`. Both
  files are byte-identical between this tip and main, so the #166/#151 wiring needs no registration
  edit anywhere. The only registration this branch adds is one line in its own module file:
  `pub mod queue_job;` in `crates/server/src/events.rs`.
- `git diff main..HEAD -- rust/crates/server/src/metadata/api/selection.rs` shows 75 deletions, which is
  main-side growth after this branch's base, not a revert: this branch never modified that file, so a
  normal merge keeps main's version. Verified with
  `git log --oneline 6027a0b7..HEAD -- rust/crates/server/src/metadata` → empty.
- The `fmt` leg here is `cargo fmt --all --check` (read-only) rather than a bare `cargo fmt`, so no
  unrelated line in anyone else's file gets rewritten by this lane.

## Handover patches

| patch | content | verification (throwaway worktree at this branch tip) |
| --- | --- | --- |
| `HANDOVER-metadata-roles-publish.patch` | `metadata/api/roles.rs`: `createOneRole`/`updateOneRole`/`deleteOneRole` publish `role` metadata events — created, updated with the `updatedFields`/`diff`/`before`/`after` shape, deleted — closing the `role` row of the census | `cargo fmt --all --check` 0, `cargo check -j 2 -p nudge-server --lib` 0, `cargo clippy -j 2 --all-targets -- -D warnings` 0, `cargo test -j 2 -p nudge-server --lib -- metadata::api::roles --test-threads=1` 0 (8 passed, 0 failed) |
| `HANDOVER-queue-consumer-namespace.patch` | `email/queue.rs` (whose `with_prefix` existed but whose `new()` hardcoded the prefix) and `workflow/queue.rs` (five key builders over a constant prefix) take their prefix from `queue::consumer::namespaced`, the seam `webhook/queue.rs` uses | fmt 0, clippy 0, `cargo test -j 2 -p nudge-server --lib -- email::queue workflow::queue --test-threads=1` 0 (17 passed, 0 failed) |
| `HANDOVER-sse-queue-job-frame-types.patch` | `crates/front-core/src/sse.rs:130-134`: `QueueJobEvent.enqueued_at`/`started_at`/`finished_at` become `Option<i64>` (the struct derives `Eq`, so `Option<f64>` is not available and both sides emit whole milliseconds) and two decoder tests are added. Caveat for the owner: the reference declares `enqueuedAt: Float!`, `startedAt: Float`, `finishedAt: Float` (`reference-properties-type-2026-12-02.json`), so an integer field is *stricter* than the contract — a fractional value would fail to decode. If they want the declared type, `Eq` has to go or the timestamps need a millis newtype. | verified on a throwaway worktree at `main` `004c0d0e`. Pre-fix runtime probe, unmodified code: `decode_frames` on the server-shaped frame returns `Err(Json("invalid type: integer \`1764748800000\`, expected a string at line 1 column 163"))`, and on a frame carrying an `objectRecordEventsWithQueryIds` entry **plus** the queue-job entry it returns the same `Err` — the record event is lost with it. Post-fix: `cargo test -j 2 -p nudge-front-core --lib -- sse --test-threads=1` 0 (10 passed, 0 failed), `cargo clippy -j 2 -p nudge-front-core --all-targets -- -D warnings` 0, `cargo fmt -p nudge-front-core` clean, `git apply --check` in this lane rc 0 |
| `HANDOVER-metadata-properties-null-keys.patch` | `metadata/api/events.rs:151-158`: the four declared `ObjectRecordEventProperties` keys are inserted unconditionally, null in the unset slots, so a `created` frame stops omitting `updatedFields`/`diff`/`before` | `git apply --check` rc 0, and every handover target (`metadata/api/roles.rs`, `metadata/api/events.rs`, `email/queue.rs`, `workflow/queue.rs`, `queue/consumer.rs`) is identical between this tip and main, so all four checks are main-independent; `--3way` reports "repository lacks the necessary blob … Falling back to direct application" for the prose-prefixed header, then applies. **No compile leg run here on purpose** — the file belongs to the core-workflows lane and two lanes are compiling right now, so the batch's merge gate is the verification. Depends on leg B (`events/gate.rs:100`), which is on this branch; the hunk also states the gated-entity residual |

`git apply --check` for both server-side patches was re-run against the current tree after main advanced
29 commits to `004c0d0e`: each returned exit 0 with no diagnostic, and
`git diff --stat main HEAD -- metadata/api/roles.rs email/queue.rs workflow/queue.rs queue/consumer.rs`
is empty, so the patched files are main's content.

## Corrections for other files

This lane does not edit `rust/research/metadata-events.md` or `rust/FEATURE-PARITY.md`. Two
corrections to the first are mine to report, not to land:

1. **§11 "Live reference capture", last paragraph.** It says the four `MetadataEvent` property keys are
   nullable "so a `created` frame simply omits `before` and `diff`". That is the port's behaviour, not
   the reference's. The reference runs `graphql@16.14.2`: `completeValue`
   (`/app/node_modules/graphql/execution/execute.js:828`) returns `null` for a nullable field whose
   source value is null or undefined (`:854-855`), and `executeFields` (`:646`) writes the key unless
   the value is `undefined` (`:661-662`). A reference `created` frame carries `updatedFields`, `before`,
   `after`, `diff` with `null` in the unset slots. The queue-job family is converged on this branch
   (`events/payload.rs`); the metadata-properties family is delivered as
   `HANDOVER-metadata-properties-null-keys.patch` for `metadata/api/events.rs` (their file), and it only
   works because this branch lands the guard change at `events/gate.rs:100` first.
2. **§10 evidence ledger.** Four rows are now measurable on this branch: "a claimed durable job reaches
   a subscriber in another process" → closed for the port side (`port-queue-job-frames.json`);
   "reference frame of a queue-job event" → **open, no two-sided capture**, shape from
   `job-status.dto.ts` + `queue-job-event.listener.ts`; "width of the metadata broadcast surface" →
   measured, 10 of 43 (`metadata-name-census.json`); "reference writes null for an unset nullable
   subscription field" → queue-job family closed; metadata-properties family = leg B landed here, leg A
   handed over.

## Open rows

- A reference metadata frame whose `properties.diff` is non-empty needs a mutation on the read-only
  instance, so the reference's emitted key *order* is unmeasured. The port order
  (`updatedFields`, `diff`, `before`, `after`) is confirmed live (`port-metadata-event-frames.json`).
- `MetadataEvent.properties` null keys — leg A (`metadata/api/events.rs`) is a handover patch, leg B
  (`events/gate.rs:100`) is on this branch. Neither leg is compiled here; the batch merge gate covers it.
- After leg A, `updatedFields: []` vs `null` for an update whose only changes are bookkeeping keys
  (`events/gate.rs:66-94` returns an empty vec) is still undecided — needs a reference mutation.
- The reference projects the subscription payload to the fields the client selected; the port wraps
  the batch payload verbatim (`crates/server/src/metadata/api.rs:854-856`), and only its initial frame
  is the fixed four-key object (`crates/server/src/metadata/api.rs:834-843`). A selection-aware
  projection seam already exists in the same file — `projected_subscription_payload`
  (`crates/server/src/metadata/api.rs:872`), used by the AI chat subscription at `:903-933` — so the
  metadata path has an in-repo precedent to reuse rather than a new mechanism to invent.
- `JobInput::with_broadcast_to` has zero production call sites (see #151).
- The durable-enqueue hop still sits behind a `tokio::spawn` in both webhook producers, so a crash
  between commit and enqueue still loses a batch (see #151); the async entry points already exist.
- `QueueJobEvent`'s three timestamp fields are `Option<String>` in the port's own SSE decoder, which
  cannot parse the frame this lane captured (see #151); shipped as
  `HANDOVER-sse-queue-job-frame-types.patch`.
- The port's `/metadata` endpoint answers introspection with "GraphQL introspection has been
  disabled", the reference's does not — recorded in `port-queue-job-frames.json` under `portTypes`
  (`JobStatus` → `exists: false`, `GRAPHQL_VALIDATION_FAILED`), and a row for the API-surface differ
  rather than this lane.
- 30 metadata names are unreachable for broadcast until their entity's mutation surface exists (the
  census tables above).

## Gate record

Measured on this tree (`feature/events-queue`, tip `9a0db232` plus the shape flip, `main` `004c0d0e`),
`CARGO_TARGET_DIR=/tmp/nudge-target-events-queue`, every cargo call at `-j 2`:

| leg | command | result |
| --- | --- | --- |
| format | `cargo fmt --all --check` | rc 0, no output (`/tmp/evq-fmt.log`) |
| targeted tests, post-flip | `cargo test -j 2 -p nudge-server --lib -- events queue::job --test-threads=1` with `TEST_REDIS_URL=redis://127.0.0.1:6380/7`, `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15` | rc 0 — 119 passed, 0 failed, 2,074 filtered out (`/tmp/evq-flip2.log`) |
| lint, all targets | `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` | rc 0 (`/tmp/evq-clippy-final.log`) |
| live two-process capture | `bash parity/events/run-port-queue-job-capture.sh` (builds both bins, starts server + worker, deletes the fixture rows in its exit path) | rc 0, artifact above |
| handover patches | `git apply --check` for the three patches in this directory | rc 0 each, no diagnostic |
| branch drift | `git merge-base --is-ancestor 761b6914 main`, `… 9a0db232 main`, `git diff --stat main HEAD -- src/events src/queue src/consumers.rs` | both lane commits are already in `main`; the diff is empty, so the only unlanded source change is the flip |
| leg B, format | `cargo fmt --all --check` (read-only, run from the `rust/` cargo root) | rc 0 (`/tmp/evq-legB3.log`) |
| leg B, guard | `cargo test -j 2 -p nudge-server --lib -- events::gate --test-threads=1` | rc 0 — **19 passed, 0 failed**, 2,175 filtered, including `a_null_diff_placeholder_does_not_block_the_computed_diff` |
| leg B, non-vacuity | same guard reverted to `properties.contains_key("diff")` in the working tree, one-test run, then restored from a copy | rc 101, `assertion left == right failed`, `left: {updatedFields: Null, diff: Null, …}` — the old guard swallows the enrichment, which is the regression leg A would have caused silently; restored tree is rc 0 at 19 passed (`/tmp/evq-neg.log`, `/tmp/evq-restore.log`) |
| leg B, whole events suite | `cargo test -j 2 -p nudge-server --lib -- events queue::job --test-threads=1` | rc 0 — **120 passed, 0 failed** (119 before the new test) |
| leg B, lint | `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` | rc 0 |
| leg B, handover | `git apply --check` for all four patches | rc 0 each; every patch target file is byte-identical between this tip and main `ef2dcd36`, so the checks do not age with the batch |

**A gate run in this window was killed from outside the lane.** While the leg-B run was compiling, the
supervising session reclaimed build caches with an over-broad filter and SIGTERM'd compiler processes,
including this lane's. That run's output was discarded rather than read: it had `FMT_RC=0` and then a
bare `Compiling nudge-server` line with no test marker, and a killed compile leaves a misleading red (or
a stale fingerprint) behind. The numbers above come from a fresh run after the wrappers under this
worktree were stopped and swept; the worktree, the commits and `/tmp/nudge-target-events-queue` were
untouched by the reclaim.

The whole-workspace harness (≈2,950 tests) was not run here — the batch runs one gate per merged
batch, and a filtered lane run does not cover `db_tests`.

**Merge note.** The unlanded work is every commit after `9a0db232` — `git rev-list --count 9a0db232
feature/events-queue` is the live number (9 at writing, 15 files): 4 under
`crates/server/src/events/**` (`payload.rs`, `queue_job.rs`, `registry.rs`, and the leg-B guard in
`gate.rs`) and the rest under `parity/events/**`. The branch base predates main's later commits, so a
whole-tree `git diff main HEAD` renders that content as deletions;
`git diff --stat 9a0db232 HEAD` is the lane delta. The branch touches no file the core-workflows lane
owns (see "Batch boundary" above), so the merge needs no ordering constraint against it.

## Proposed `FEATURE-PARITY.md` pointer

Not applied by this lane (the batch owns that file). Suggested heading and one-liner:

```markdown
### Events plane (rows #151/#152/#166) — queue-job frame live, per-consumer queue keys, metadata-name census

See `rust/parity/events/EVENTS-QUEUE-LANE.md`. A claimed durable job now reaches a subscriber in
another process and is captured over `text/event-stream` from a second binary
(`port-queue-job-frames.json`); the `JobStatus` frame carries all eight declared keys with explicit
nulls (`events/payload.rs`); the webhook delivery queue keys take a per-consumer namespace from
`NUDGE_QUEUE_CONSUMER` (`queue/consumer.rs`); and the metadata broadcast surface is measured at 10 of
43 names published, with 30 of the remaining 33 blocked on their entity's mutation surface rather than
on a missing publish call (`metadata-name-census.json`). Four changes sit in files this lane does not
own and are handed over as verified patches in `rust/parity/events/`: roles publish (`metadata/api/
roles.rs`), the queue-key seam for `email`/`workflow`, the SSE decoder that dropped whole batches on a
queue-job frame (`front-core/src/sse.rs`), and leg A of the metadata-properties null-key flip
(`metadata/api/events.rs`) whose leg B — the guard that would otherwise swallow the computed diff — is
on this branch.
```
