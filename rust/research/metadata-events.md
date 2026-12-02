# Metadata event payload shape — upstream 2.61.0 vs the port

Measured 2026-12-02 against the pinned checkout `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0`
(tag `twenty/v2.61.0`). Paths abbreviated: `srv/` = `packages/twenty-server/src`.

This is the contract the `meta-event-shape` lane ports. It complements the handler census in
`rust/research/permissions.md` and the event row in `rust/FEATURE-PARITY.md`.

## 1. The event object

`srv/engine/workspace-manager/workspace-migration/workspace-migration-runner/types/metadata-event.type.ts`

| key | created | updated | deleted |
| --- | --- | --- | --- |
| `metadataName` | yes (`:9`) | yes | yes |
| `recordId` | yes (`:10`) | yes | yes |
| `properties` | yes (`:11`) | yes | yes |
| `type` | `'created'` (`:50`) | `'updated'` (`:43`) | `'deleted'` (`:18`) |

`properties` per type:

- `created` → `{ after }` (`:45-50`)
- `deleted` → `{ before }` (`:14-19`)
- `updated` → `{ updatedFields, diff, before, after }` in exactly that insertion order (`:31-43`,
  built at `derive-metadata-events-from-update-action.util.ts:50-58`)

`recordId` for an update is `before.id` (`derive-metadata-events-from-update-action.util.ts:49`).

## 2. How `updatedFields` and `diff` are computed

`derive-metadata-events-from-update-action.util.ts`

- `:161-166` — `fromFlatEntity` is the pre-image looked up in the caller-supplied
  `allFlatEntityMaps` by `flatAction.entityId` (throws when absent).
- `:168-171` — `toFlatEntity = { ...fromFlatEntity, ...flatAction.update }`. The after-image is the
  merge, not a re-read.
- `:173-177` — `updatedFields = Object.keys(flatAction.update)`. This is the **patch key list**, not
  a value comparison: a field written to the value it already held still appears in `updatedFields`
  and in `diff`, so an update that changes nothing still carries its requested keys.
- `:36-44` — `diff = Object.fromEntries(updatedFields.map(field => [field, { before: before[field], after: after[field] }]))`.
  Every key of `updatedFields` has a `diff` entry; the entry values come from the flat entities, so
  `diff[k].after === after[k]` for the merged keys.
- Key order of `diff` follows `updatedFields` order, i.e. `Object.keys(update)` insertion order.

`before`/`after` in `properties` are **scalar** flat entities, not the flat objects:
`flat-entity-to-scalar-flat-entity.util.ts:8-29` keeps the keys of
`ALL_ENTITY_PROPERTIES_CONFIGURATION_BY_METADATA_NAME[metadataName]` plus `id`, `workspaceId`,
`applicationId`, `universalIdentifier` (`:24-27`), which drops the relation arrays a flat entity
carries. `diff` however is read off the **flat** before/after (`:40-41`), so a property that is a
flat relation key can appear in `diff` while being absent from `properties.before`.

Special cases in the same file:

- `index` — an update is emitted as a `deleted` + `created` pair, never as `updated`
  (`:79-111`).
- `applicationVariable` — emits nothing (`:113-115`), also for create (`derive-...-create-action.util.ts:72-74`)
  and delete (`derive-...-delete-action.util.ts:34-36`).
- `fieldMetadata` create also emits `relatedFlatFieldMetadata` when present
  (`derive-metadata-events-from-create-action.util.ts:23-42`); `objectMetadata` create also emits one
  `created` event per `flatFieldMetadatas` (`:43-71`).

`derive-metadata-events-from-{create,update,delete}-action.util.ts` each end with
`.filter(event => METADATA_EVENTS_TO_EMIT[event.metadataName])` (`:16`, `:71`, `:26`).
`metadata-event-to-emit.constant.ts:3-47` lists 43 metadata names; only `webhook`, `mcpServer` and
`applicationVariable` are `false`.

## 3. Event name

Two separate name builders — do not conflate them:

- metadata plane: `srv/engine/subscriptions/metadata-event/utils/compute-metadata-event-name.util.ts:3-7`
  → `` `metadata.${metadataName}.${type}` ``. No action validation. Typed as
  `` `metadata.${AllMetadataName}.${MetadataEvent['type']}` `` at `metadata-event.type.ts:59-60`.
- record plane: `srv/engine/workspace-event-emitter/utils/compute-event-name.ts:3-9`
  → `` `${objectName}.${action}` `` after `checkStringIsDatabaseEventAction(action)` throws on
  anything outside `DatabaseEventAction` (`enums/database-event-action.ts:3-10`: created, updated,
  deleted, destroyed, restored, upserted). The metadata enum is only created/updated/deleted.

## 4. The emitters

`srv/engine/subscriptions/metadata-event/metadata-event-emitter.ts:33-86` (`emitMetadataEvents`):

1. returns without touching the bus when the array is empty (`:38-40`);
2. resolves the initiator from the argument or the request-scoped auth storage (`:111-123`);
   `userId` only for `type: 'user' | 'pendingActivationUser'`, `apiKeyId` only for `'apiKey'` (`:45-53`);
3. groups the events by `metadataName` + `type` (`:125-161`);
4. emits **one batch per group**, so a run that updates three roles produces one
   `metadata.role.updated` delivery carrying three events, not three deliveries (`:57-85`);
5. the batch shape is `{ name, workspaceId, metadataName, type, events, userId, apiKeyId }`
   (`types/metadata-event-batch.type.ts:8-21`, filled at `:62-70`); `updatedCollectionHash` is an
   optional member of the same type (`:19`) and is added later by the listener, not by the emitter;
6. `emitAsync` is fire-and-forget: a listener rejection is logged, never propagated (`:72-79`), and
   shutdown drains for at most 30 s (`:18`, `:88-109`).

The single production call site is
`srv/engine/workspace-manager/workspace-migration/services/workspace-migration-validate-build-and-run-service.ts:236`,
after `workspaceMigrationRunnerService.run(...)` returns the events it derived.

`srv/engine/workspace-event-emitter/workspace-event-emitter.ts:48-84` (`emitDatabaseBatchEvent`) is
the **record** plane and is what the sibling `event-outbox` lane ports: it returns on an undefined
input or an empty array (`:51-65`), computes `${objectName}.${action}`, stamps each event with
`eventId ?? v4()` (`:74-81`) and emits a `WorkspaceEventBatch` of
`{ name, workspaceId, objectMetadata, events }` synchronously (`:83`). It carries no metadata events.

## 5. What the listener does with a batch

`srv/engine/subscriptions/metadata-event/metadata-events-to-db.listener.ts` registers the three
wildcard handlers `metadata.*.created` / `.updated` / `.deleted` (`:26`, `:33`, `:40`), all funnelled
into `handleEvent` (`:47-78`): it enqueues the whole batch onto the webhook queue with
`retryLimit: 3` (`:53-59`), then — only for a non-empty batch — reads the workspace cache hash for
that metadata collection (`:61-71`) and publishes with `updatedCollectionHash` injected (`:73-76`).

`srv/engine/subscriptions/metadata-event/metadata-event-publisher.ts:163-229`:

- enrichment first: `fieldMetadata` after-images gain relation data (`:267-314`) and
  `navigationMenuItem` gains `targetRecordIdentifier` (`:316-363`); morph-relation duplicate field
  events are dropped here too (`:286-290`);
- per event: `pickBroadcastEventProperties`, `getRequiredPermissionFlagForBroadcastEntityName`,
  `resolveRecipientUserWorkspaceIds` (`:178-188`);
- the broadcast event is `{ type, entityName, recordId, properties, recipientUserWorkspaceIds,
  requiredPermissionFlag }` (`:190-197`);
- for `type === 'updated'` only, a second synthetic `deleted` event is broadcast to the recipients
  who lost access, with `properties: { before: properties.before }` (`:199-226`).

`srv/engine/subscriptions/utils/pick-broadcast-event-properties.util.ts:18-35` — an entity that is
not in the gated table gets `properties` **unchanged**, which is how `diff` reaches the browser for
`role`; a gated entity (`workflow`, `workflowVersion`) is narrowed to
`{ updatedFields, before, after }` with the record keys whitelisted, and **`diff` is dropped** for it.
`srv/engine/subscriptions/workspace-event-broadcaster/types/workspace-broadcast-event.type.ts:7-12`
declares the SSE properties as `updatedFields?`, `before?`, `after?`, `diff?`.

The port mirrors the gated table at `rust/crates/server/src/events/constants.rs:17-20` and the picker
at `rust/crates/server/src/events/gate.rs:294-314`, which already passes `updatedFields` through and
never carried `diff` — consistent with upstream because the picker only rebuilds the gated case.

## 6. Handlers that read the shape

`srv/engine/metadata-modules/ai/ai-chat/listeners/agent-chat-channel-role-access.listener.ts`
(AGPL portion — no `@license Enterprise` header on line 1):

- `ALL_CHANNELS_ACCESS_PROPERTY = 'canAccessAllAgentChatChannels'` (`:8`);
- `hasAllChannelsAccess(role)` = property present **and** strictly `=== true` (`:10-12`);
- `isAllChannelsAccessChanged(event)` (`:14-23`): `created` → `hasAllChannelsAccess(properties.after)`;
  `updated` → `'canAccessAllAgentChatChannels' in properties.diff`; `deleted` → `hasAllChannelsAccess(properties.before)`.
  The `updated` branch reads `diff` membership, **not** the value, so it fires on a write of the same
  boolean and never fires on an event without `diff`;
- three handlers `metadata.role.created` / `.updated` / `.deleted` (`:32`, `:37`, `:42`) all call
  `rewriteGrantsIfAccessChanged` (`:47-56`), which returns early unless *some* event in the batch
  matches, then calls `channelGrantService.enqueueChannelGrantsRewrite({ workspaceId })` once per
  batch (`agent-chat-channel-grant.service.ts:50-62` — a workspaceQueue add, so one enqueue covers
  the whole batch regardless of how many roles changed).

`srv/modules/connected-account/webhook-subscription-manager/listeners/webhook-subscription-workspace-activation.listener.ts`
handles the three workspace lifecycle events (`:27`, `:34`, `:41`); all three call `enqueueSync`
(`:48-67`) with action `REVOKE` for suspended and soft-deleted and `CREATE` for reactivated, onto
`MessageQueue.webhookQueue` with `retryLimit: WEBHOOK_SUBSCRIPTION_JOB_RETRY_LIMIT`,
`isWorkspaceJob: true`, and a `.catch` into the exception handler. Payload type for all three is
`{ workspaceId: string }` (`engine/core-modules/workspace/types/workspace-*-event.type.ts:1-3`).
Event names: `engine/core-modules/workspace/constants/workspace-suspended-event.constant.ts:1`
`workspace.suspended`, `...-soft-deleted-event.constant.ts:1` `workspace.softDeleted`,
`...-reactivated-event.constant.ts:1` `workspace.reactivated`.

Emission sites (`engine/core-modules/workspace/services/workspace.service.ts`):

- `suspendWorkspace` (`:839`) updates only rows that are not already `SUSPENDED` and not deleted,
  then emits `workspace.suspended` **only when `affected > 0`** (`:854-860`) and invalidates the
  workspace entity cache;
- `reactivateWorkspace` (`:866`) matches `SUSPENDED | CREATED` with `deletedAt IS NULL`, sets
  `ACTIVE` + `suspendedAt = null`, emits `workspace.reactivated` on `affected > 0` (`:883-889`);
- `deleteWorkspace(id, softDelete = true)` (`:895`) cancels billing, removes members, soft-deletes
  rows matching `{ id, deletedAt: IsNull() }` (`:906`), invalidates the cache, then emits
  `workspace.softDeleted` unconditionally after the soft delete (`:928-930`). A hard delete takes a
  different branch (`:884` region, `hardDeleteWorkspaceWithApplicationUninstallLock`) and emits nothing.

So the events are conditional on the row actually changing (suspended/reactivated) or on reaching the
soft-delete branch — an already-suspended workspace produces no event.

## 7. Port state before this lane

- `rust/crates/server/src/events/gate.rs:43-62` — `MetadataBroadcastEvent { event_type, record_id, properties }`
  with `properties` supplied verbatim by the caller.
- `rust/crates/server/src/metadata/api/events.rs:150-157` — `publish_metadata_event` builds
  `properties` as `{ before?, after? }` only. No call site supplies `diff` or `updatedFields`, so
  every `metadata.<name>.updated` frame the port emits is missing the two keys upstream defines.
- `rust/crates/server/src/events/payload.rs:85-98` — `metadata_event_json` forwards `properties` as
  built, so the gap reaches both the SSE frame and the webhook body.
- The `canAccessAllAgentChatChannels` column exists in the port (`metadata/api/roles.rs:148`,
  `:401`, `:588`, `:651`) and `core."agentChatChannel"` / `core."agentChatChannelRole"` exist in the
  schema (`migrations/core/20260101000100_core_baseline.sql:606`, `:621`), but the port has no
  in-process metadata-event bus: the `metadata.*.created|updated|deleted` decisions are inlined at
  `metadata/api/events.rs:204-250`.
- Workspace lifecycle: the port never writes `"suspendedAt"` outside a test fixture
  (`file/mod.rs:1026`, `:1049`), never sets `"activationStatus" = 'SUSPENDED'`, and has no
  `deleteWorkspace`/`suspendWorkspace`/`reactivateWorkspace` mutation. There is therefore no raise
  site to port into; only the event contract can land.
- `metadata.role.*` never fires at all: `create_one_role`, `update_one_role` and `delete_one_role`
  (`metadata/api/roles.rs:22-24`, bodies at `:541`, `:612`, and the delete handler) write
  `core."role"` but contain no `publish_metadata_event` call — measured by grepping the file for
  `publish`, which returns nothing. So the role-access handlers had two blockers, not one: the
  missing `diff` (this lane) and the missing raise (needs `roles.rs`, owned by another lane).
  Upstream's `updatedFields` source is available there though: `update_one_role` reads
  `input.update` (`metadata/api/roles.rs:613-616`), the direct analogue of `flatAction.update`.

## 8. What this lane changes

1. `events/gate.rs` gains `metadata_update_diff(before, after)` — the port's `buildUpdateMetadataEvent`
   minus the flat-entity layer — and `with_metadata_update_diff(event)`, which prepends
   `updatedFields` then `diff` to an `updated` event's properties in upstream key order and leaves
   every other event alone.
2. `metadata/api/events.rs::metadata_event_batch` maps each event through
   `with_metadata_update_diff`, so all existing call sites in `handlers.rs`, `views.rs`, `menus.rs`,
   `page_layouts.rs`, `validation_rules.rs` get the shape without being edited, and the SSE path, the
   webhook body and the outbox copy all see the same object.
3. `events/role_access.rs` ports `hasAllChannelsAccess` + `isAllChannelsAccessChanged` + the
   once-per-batch rule of the three `metadata.role.*` handlers.
4. `events/workspace_lifecycle.rs` ports the three event names, the `{workspaceId}` payload and the
   REVOKE/CREATE decision of `webhook-subscription-workspace-activation.listener.ts`.

Overlap with the lanes that own the other files in this path: the job-queue lane has an open hop at
`metadata/api/events.rs:244` (`spawn_metadata_event_delivery`), which this lane leaves alone, and
`events/outbox.rs` is untouched here.

Measured while writing this: no metadata event row is written today. `events/outbox.rs:168 insert`
has exactly one caller, `query/runner/mutation.rs:667`, which is the record plane, so
`events/outbox.rs:500 deliver_metadata` — which rebuilds each event from the persisted
`properties` (`:514`) — is currently unreachable. When a metadata leg does start writing rows it
must persist the enriched properties, i.e. go through `metadata_event_batch` or call
`with_metadata_update_diff` itself; `events/registry.rs:466 publish_metadata` only fans out to the
in-process SSE streams and never touches the table.

## 9. Measured divergence, deliberately kept

- The port has no flat-entity layer, so `updatedFields` cannot be `Object.keys(flatAction.update)`.
  It is derived by comparing `properties.before` with `properties.after` key-by-key, which is the
  rule the port already uses on the record plane (`events/record.rs:204-245`,
  `record_mutation_properties`) with the `updatedAt`/`searchVector` suppression removed for metadata.
  Consequence: a write of an unchanged value produces no `diff` entry here but does upstream. The
  `metadata.role.updated` handler that reads `diff` membership therefore under-fires relative to the
  reference in the no-op case only; it cannot false-fire, and the upstream action is an idempotent
  per-workspace rewrite.
- Union of keys is taken from `before` and `after`, sorted, deduplicated, so `updatedFields` order is
  deterministic where upstream order follows the patch insertion order.
- `__typename`, `createdAt`, `updatedAt`, `deletedAt` are skipped
  (`events/gate.rs::METADATA_BOOKKEEPING_KEYS`). The port's metadata DTOs carry them and the update
  statement bumps `updatedAt`, while upstream's `updatedFields` is the patch key list, which never
  contains a column the server writes itself. Same suppression family as the record plane
  (`events/record.rs:218`, which skips `updatedAt` and `searchVector`).
- `diff` values are the JSON values from the two DTOs; upstream reads them off the flat entity, which
  can carry relation keys the scalar `before`/`after` do not (`flat-entity-to-scalar-flat-entity.util.ts:20-27`).
  A port call site that passes a partial `before` therefore yields a `diff` entry whose `before` side
  is absent rather than the previous value; no port call site is known to do this for `role`.
- Gated entities still lose `diff` in the broadcast copy because the port reuses the upstream picker
  (`events/gate.rs:294-314`).

## 10. Evidence ledger

| claim | evidence | status |
| --- | --- | --- |
| upstream `updated` carries `updatedFields`, `diff`, `before`, `after` | source, §1/§2 (`metadata-event.type.ts:31-43`, `derive-...-update-action.util.ts:36-58`) | closed |
| port emits the same keys on `metadata.<name>.updated` | Rust tests in `events/gate.rs`, `metadata/api/events.rs`, plus the live port-side SSE frames in `rust/parity/events/port-metadata-event-frames.json` (§12) | closed for the port side |
| reference-side declared shape of the metadata frame | live introspection + SSE envelope, §11 | closed |
| reference-side SSE frame for a real role update | would require a write to the read-only reference instance | **open — no two-sided capture** |
| `metadata.role.*` handler decision logic | `events/role_access.rs` unit tests | closed for the predicate |
| `enqueueChannelGrantsRewrite` target | the rewrite job and its consumer are unported (`src/ai/` is empty) | open |
| workspace lifecycle events raised from a production path | no suspend/soft-delete/reactivate call site exists in the port | open — contract + tests only |

## 11. Live reference capture, read-only, 2026-12-02

`rust/parity/events/reference-metadata-subscription-shape.py` and
`rust/parity/events/reference-properties-type.py` against the reference's `/metadata`, with the
token from `/tmp/sub-ref-token.json`; artifacts
`rust/parity/events/reference-metadata-subscription-shape-2026-12-02.json` and
`rust/parity/events/reference-properties-type-2026-12-02.json`. No mutation was sent, so no row of
the reference database changed; the tokens are not stored in the artifacts (the writer refuses the
dump if it finds them).

Declared contract, straight off the running server:

| type | fields |
| --- | --- |
| `EventSubscription` | `eventStreamId: String!`, `objectRecordEventsWithQueryIds: [ObjectRecordEventWithQueryIds!]!`, `metadataEvents: [MetadataEvent!]!`, `queueJobEvents: [JobStatus!]!` |
| `MetadataEvent` | `type: MetadataEventAction!`, `metadataName: String!`, `recordId: String!`, `properties: ObjectRecordEventProperties!`, `updatedCollectionHash: String` |
| `ObjectRecordEventProperties` | `updatedFields: [String!]`, `before: JSON`, `after: JSON`, `diff: JSON` |
| `MetadataEventAction` | `CREATED`, `UPDATED`, `DELETED` |
| subscription root | `onEventSubscription(eventStreamId: String!): EventSubscription` |

`MetadataEvent` is an object here, not the `MetadataEventCreated | Updated | Deleted` union of
§1 — the union is the TypeScript wire model, one flattened type reaches the client, and all four
property keys are nullable so a `created` frame simply omits `before` and `diff`. This is the
shape the port's `metadata_event_json` produces, and `diff: JSON` on the shared properties type is
what lets the three `metadata.role.*` handlers read `properties.diff`.

The SSE envelope of the reference, first lines of the response to
`POST /metadata` with `accept: text/event-stream`:

```
content-type: text/event-stream, transfer-encoding: chunked, cache-control: no-cache
:
event: next
data: {"data":{"onEventSubscription":{"eventStreamId":"lane-meta-event-shape-read-only","metadataEvents":[]}}
```

The initial frame carries only the fields the document selected, which means the reference projects
the payload through the selection set; the port emits its fixed four-key payload
(`metadata/api.rs:687-696`) whatever was selected. A metadata event frame with a real `diff` cannot
be observed this way — that needs a mutation on the read-only instance — so the two-sided frame
comparison stays open and the row below is not closed by this section.

## 12. Live port capture, 2026-12-03

`rust/parity/events/run-port-capture.sh` starts this branch's `nudge-server` on `127.0.0.1:3041`
against the lane database, then `rust/parity/events/capture-port-metadata-events.py` signs a fresh
workspace up over `POST /auth/sign-up`, opens `onEventSubscription` on `/metadata` in a thread and
drives four real mutations on one `view`: `createView` (`isPrivate: true`), `updateView` (rename +
icon), `updateView` (same `name` again), `destroyView`. Artifact:
`rust/parity/events/port-metadata-event-frames.json` (the writer refuses the dump if the access token
appears in it).

4 metadata frames reached the stream, all `metadataName: view` with `updatedCollectionHash` present:

| event | `properties` key order | `updatedFields` | `diff` |
| --- | --- | --- | --- |
| `view.created` | `after` | absent | absent |
| `view.updated` (rename) | `updatedFields`, `diff`, `before`, `after` | `["icon","name"]` | `{"icon":{"before":"IconList","after":"IconTable"},"name":{"before":"Shape view","after":"Renamed view"}}` |
| `view.updated` (same name) | `updatedFields`, `diff`, `before`, `after` | `[]` | `{}` |
| `view.deleted` | `before` | absent | absent |

This is the §2 key order on the wire, produced by the publish funnel rather than by a unit test, and
it shows the §9 bookkeeping suppression working on live data: the UPDATE statement bumped
`updatedAt` between the two DTOs and `updatedAt` is still absent from both `updatedFields` and `diff`.
The no-op row is the §9 under-fire case measured: the event is broadcast, with an empty `diff`, so a
handler that keys off `diff` membership does not fire.

The reference leg of this comparison is still the declared shape only (§11) — a non-empty reference
`diff` frame needs a write to the read-only instance.

## 13. Gate record, this branch, 2026-12-03

Base `73d376da` (merged from `main`), branch tip before this section `947539b2`. `main` has since
advanced 17 commits; none of them touch `events/gate.rs`, `events.rs`, or
`metadata/api/events.rs`, so no integration re-run of these commands was needed for those paths.

| command | exit | output |
| --- | --- | --- |
| `cargo fmt --all --check` | 0 | no diff |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | 0 | finished in 1m 48s, zero `error` lines |
| `cargo test -j 2 -p nudge-server --bins -- events` | 0 | 97 passed, 0 failed, 1513 filtered, 9.04s |

The 15 tests this branch adds: `the_metadata_update_diff_lists_every_changed_property_once`,
`an_unchanged_metadata_update_diffs_to_empty_lists`,
`update_events_gain_the_upstream_property_keys_and_order`,
`events_that_already_carry_a_diff_or_are_not_updates_are_left_alone`,
`the_metadata_diff_skips_the_columns_the_server_writes_itself` (all `events::gate::tests`);
`a_role_update_publishes_the_upstream_diff_for_the_sse_and_webhook_copies`,
`a_gated_workflow_update_broadcast_keeps_the_picker_keys_without_the_diff`
(`metadata::api::events::tests`); the four `events::role_access::tests` and the four
`events::workspace_lifecycle::tests`.

Lane environment: database on the shared PostgreSQL at `127.0.0.1:5444`, its own workspace schema,
Redis DB index reserved for this lane, server on `127.0.0.1:3041`; no reference row was written.
