# Backend parity

Reference: Twenty CRM `twenty/v2.61.0`. API success alone is not parity evidence;
compare normalized responses, database state, errors and side effects.

## Verified baselines

- Core schema: `tools/verify-core-schema.sh`.
- Standard-object physical order: `tools/prove-attnum-parity.sh` (39 tables).
- Metadata rows: `tools/metadata-parity.sh` (37 objects, 636 fields, 65 options,
  123 indexes, 34 search fields).
- Record differential: `tools/record-parity.py` (0 gaps / 0 diffs across 37 captures
  and 13 scenarios at the baseline).
- Access-group read set: `tools/access-group-parity.py` reports MATCH for the
  two-record visible-company fixture.
- Permission flags: synchronized to the upstream 12-flag set; the 37
  `objectRecordsPermissions` entries and `unreadableFields` match.

## Open backend units

### Permissions

- VERIFIED 2026-11-29 against the live `twenty-ref` container with
  `tools/access-group-parity.py`: a non-default role whose Company read is
  criteria-limited filters the collection read identically on both servers
  (`visible n=1`, same record id), and a rule without usable criteria denies the
  collection read on both servers with `FORBIDDEN` / `PERMISSION_DENIED` and the
  message "Entity performing the request does not have permission". The paired
  all-records role returns every row on both servers.
- The earlier "reference denies, Nudge returns every row" reading was a measurement
  artefact: the reference had just been flushed and the Nudge probe still held a
  pre-provisioning in-process permission cache. A Redis flush plus a fresh Nudge
  process is required for database-level role changes, exactly as the harness prints.
- Kernel behavior for limiting roles is already present and covered by
  `rules_without_predicates_are_omitted`,
  `a_criteria_rule_keeps_the_company_read_allowed_and_filtered` and
  `the_same_role_without_a_readable_rule_denies_the_company_read`. Branch
  `rls-criteria-deny` is production-equivalent to main and must not be merged
  wholesale because its tests and fixtures are stale.
- Still open: REST 403 parity for the denied collection read, findOne, aggregate/group-by
  and nested reads under a criteria-limited role.

### Transactional email queue

Upstream `email-queue` uses BullMQ with job `EmailSenderJob`, four total attempts,
5,000 ms exponential backoff with jitter 0.5, completed retention 14,400 s / 1,000,
failed retention 604,800 s / 1,000, concurrency 1 and a 30,000 ms lock.

Local `email/queue.rs` and `email/worker.rs` now implement the Redis-backed durable
queue: one SMTP attempt per claimed job, four total attempts, 5,000 ms exponential
backoff with jitter 0.5, completed retention 14,400 s / 1,000, failed retention
604,800 s / 1,000, concurrency 1 through a fenced worker lease, a 30,000 ms lease with
renewal, lease recovery, deduplication receipts and a bounded graceful drain.
`email/service.rs` awaits the durable enqueue and falls back to the in-process
delivery when Redis is unavailable; the queue payload never carries SMTP credentials.
The Lua scripts, the retry/release/ack paths, the worker lease and an end-to-end
delivery were verified against isolated Redis 7. Password-reset enqueue is detached
upstream; verification, password-changed and invitation enqueue are awaited. There is
no upstream transaction spanning token persistence and `Queue.add`.
Still open: live SMTP delivery parity with the reference container.

### Webhook delivery

Upstream enqueues after commit, fans out through `webhook-queue`, matches
`object.created/updated/deleted/destroyed/restored` plus wildcard operations, sends a
flat JSON POST with a 5,000 ms timeout, and signs
`${timestamp}:${JSON.stringify(payloadWithoutSecret)}` using HMAC-SHA256. Network and
non-2xx failures are caught and returned as `success:false`; they do not trigger HTTP
retry. The local record-event path now generates `eventId` once at event production,
preserves it through dispatch, uses a canonical fallback for producer-ID-less events,
and enqueues into a Redis-backed lease/retry queue with four workers, deduplication
receipts, bounded backoff and subscription revalidation. Receiver HTTP failures are
terminal; processing/subscription-reload failures retain bounded queue retries. Legacy
queued deliveries without `eventId` still deserialize and omit the ID outbound. Local
HTTP/queue tests and the Redis Lua scripts passed against isolated Redis 7; live failover,
receipt expiry and reference delivery parity remain open. Metadata events still use the
older in-process delivery path.

### Standard index views for existing workspaces

Sign-up calls `seed_standard_objects`, which also seeds the 25 standard INDEX views
and their ordered visible fields. Workspaces created before that landed keep their
objects but have no views at all, so the record index falls back to the default
column set and the view picker only ever shows "All".

`standard_objects::backfill_missing_index_views` is the insert-only repair: it lists
active workspaces that own objects but have no `key = 'INDEX'` view and runs the same
idempotent seeding pass per workspace, preserving custom and soft-deleted rows. It is
opt-in (`NUDGE_STANDARD_VIEW_BACKFILL=true`) and spawned after the listener binds so a
deployment decides when to touch existing workspaces. Verified by
`the_index_view_sweep_recreates_views_missing_from_a_workspace` on an isolated
database: the sweep recreates deleted index views and view fields with the same counts
and is a no-op on the second pass.

View mutations (`createOneView`, `createOneViewFilter`, `createOneViewSort` and their
update/delete variants) are still absent from the metadata API, so a user cannot create
a named view through the API yet. That is the next open piece of this plane.

### File module

Local and S3 drivers, ranged reads, conditional rename, MIME sniffing and SVG
sanitization are implemented and compile cleanly. Existing file tests pass; broader
sanitizer/driver failure-mode coverage and live provider parity remain open.

### Wave 6/7

Search/import/export, timeline, favorites, notes/tasks, queues, workflows,
messaging/calendar sync, AI agents, MCP and billing remain in scope. Do not reduce the
backend scope to the daily-driver surface.

## Safety constraints

- Never print or commit credentials or auth logs.
- Never delete rows in `twenty_ref` or drop any of the 42 Postgres databases without
  explicit approval.
- Keep migrations append-only after they have run.
- DB-gated tests run through `bash tools/test-workspace.sh` on an isolated database.

## View metadata mutations (IMPLEMENTED, unit + DB tested)

`crates/server/src/metadata/api/views.rs` exposes the upstream mutation names on the metadata
endpoint: `createView`, `updateView`, `deleteView`/`destroyView`, `createManyViewFields`,
`createViewField`, `updateViewField`, `deleteViewField`/`destroyViewField`, the same create/update/
destroy triple for `viewFilter`, `viewFilterGroup` and `viewSort`. Names follow
`packages/twenty-server/src/engine/metadata-modules/{view,view-field,view-filter,view-filter-group,view-sort}/resolvers`
(there is no `createOneView` upstream).

Guards ported from `validate-flat-view-creation.util.ts`: reserved `key` unless
`isSystemSideEffect`, one view per object per reserved key, duplicate `universalIdentifier`,
`Object metadata not found`, `groupLoadLimit` in 8/25/50/100, calendar views need a layout plus a
date field, Kanban needs a `mainGroupByFieldMetadataId` that is SELECT or MANY_TO_ONE, and Kanban
creation seeds `viewGroup` rows per active option (`isVisible` for the first 40, plus the empty
group when the field is nullable). `destroyView` counts all views of the object and refuses the
last one; a view whose `applicationId` is not the workspace custom application is deactivated
instead of deleted, matching `view.service.ts:253`.

Read side: `views` now returns `type`, `icon`, `visibility` and the resolved name, because
`front-core::metadata_store::MinimalView` requires `type`; without it every view row failed to
deserialize and the picker silently listed no named views at all. Names stored as
`All {objectLabelPlural}` are interpolated by `resolve_view_name` from the owning object's labels,
the way upstream resolves `name` in the view DTO.

Open in this plane:
- `viewFieldGroup`, `viewGroup` and the `relationScope`/`label` view-field properties have no
  mutations; the 2.61 dump has no `relationScope`, `label`, `presetFilter` or `isPrivate` column,
  so `isPrivate` maps onto `visibility = UNLISTED`.
- Mutation responses carry the view scalars only; upstream resolves the nested
  `viewFields/viewFilters/viewSorts` arrays through dataloaders. The port's client refetches
  metadata after a mutation instead.
- No SSE metadata event is emitted by view mutations; the record index reloads on an explicit
  cache invalidation (`crates/front-app/src/record_index.rs:1036`).
- View filter group nesting is copied flat by `create_view_from_current`
  (`crates/front-app/src/records.rs:352`): one createViewFilter per source filter.

### Browser read of the same plane

The Create view path was exercised in the Qoder in-app browser against the Nudge server on
`/objects/people`: the picker lists the workspace views, `Create view` opens the panel, and the
submit sends `createView`, `createManyViewFields`, `createViewFilter` and `createViewSort`. The
new view shows up in the picker marked selected, its eight `viewField` rows are exactly the eight
rendered column headers, and a hard reload restores it from `localStorage nudge.viewId.people`.
Evidence: `parity/ui/create-view-flow-evidence.json`, `parity/ui/create-view-mutations.json`
and the `2026-11-29 create view browser slice` section of `TEST_RESULTS.md`.

The exercise exposed three client defects that are fixed in the same slice: the frontend tasks
were not bound to their owner and aborted the WASM instance when the router rebuilt the matched
route, the picker trigger read its label statically, and the view type was sent to the metadata
API in lower case. The request/response shapes of the four mutations are recorded in
`parity/ui/create-view-mutations.json`.

## View metadata parity against the live reference (VERIFIED 2026-11-29)

The reference container `twenty-ref` (Twenty 2.61.0 on `http://127.0.0.1:3001`) was queried over
GraphQL introspection and live documents; the captured contract is in
`parity/reference/view-metadata-schema.json`.

Query roots. Upstream exposes `getViews(objectMetadataId, viewTypes)`, `getView(id)`,
`getViewFields(viewId)`, `getViewField(id)`, `getViewFilters(viewId)`, `getViewFilter(id)`,
`getViewFilterGroups(viewId)`, `getViewFilterGroup(id)`, `getViewSorts(viewId)`,
`getViewSort(id)`, `getViewGroups(viewId)`, `getViewGroup(id)`, `getViewFieldGroups(viewId)` and
`getViewFieldGroup(id)`. The port answers all of them with plain lists, like upstream, and keeps
its own `views`/`viewFields`/`viewFilters`/`viewSorts` connections for the Leptos client
(`crates/server/src/metadata/api/handlers.rs`).

Mutation payloads. Upstream updates a child entity with `{ id, update: {...} }`; the port accepts
that shape and still accepts the flat shape its own client sends
(`crates/server/src/metadata/api/views.rs`, `merged_update`).

Missing families. `viewGroup` (`createViewGroup`, `createManyViewGroups`, `updateViewGroup`,
`updateManyViewGroups`, `deleteViewGroup`, `destroyViewGroup`) and `viewFieldGroup`
(`createViewFieldGroup`, `createManyViewFieldGroups`, `updateViewFieldGroup`,
`deleteViewFieldGroup`, `destroyViewFieldGroup`) are now implemented. `upsertViewWidget` belongs
to the page-layout module and is still absent.

View permissions. Upstream refuses `createView` for a member without the `VIEWS` permission flag
("You do not have permission to create workspace-level views") and refuses modifications of a
workspace-level view without it ("You do not have permission to modify this view"), while a
member may always own and edit their own unlisted view. The port now applies the same rules
(`assert_can_create_view`, `assert_can_modify_view` in
`crates/server/src/metadata/api/views.rs`). Live check: the reference and the port answer the same
`createView` mutation with the same message and `FORBIDDEN` code for the fixture member.

## View sort persistence (VERIFIED 2026-11-29)

The record index sort select now writes to the selected view: `set_view_sort`
(`crates/front-app/src/records.rs`) destroys the view's existing sorts and calls
`createViewSort` with the label-identifier field for Name A-Z/Z-A or `createdAt` for
Newest/Oldest. The reload reads it back through `view_order_by`. Browser evidence:
`parity/ui/view-sort-evidence.json`.

## View permission gates in the UI (VERIFIED 2026-11-29)

The record index now hides `Create view` and disables `Columns` unless the
member has the `VIEWS` flag or the selected view is an `UNLISTED` view owned by
the current `userWorkspaceId`, matching upstream `useCanPersistViewChanges` and
`viewAccessService`. The view list returns `createdByUserWorkspaceId` and the
current-user query returns `currentUserWorkspace.id`. A stored token now
restores the current user on reload with `spawn_local`; a `spawn_scoped` task
inside the auth `Effect` was aborted before the fetch completed. Browser
evidence: `parity/ui/view-permission-gate-evidence.json`.

## View filter persistence (VERIFIED 2026-11-29)

The record index filter builder now writes to the selected view: `set_view_filters`
(`crates/front-app/src/records.rs`) destroys the view's filters and calls `createViewFilter`
with the upstream operand for each rule, and the view's filters then drive the query through
`view_filter`. The port's operators map to upstream operands as `eq` to `IS`, `neq` to `IS_NOT`,
`contains` to `CONTAINS`, `isEmpty` to `IS_EMPTY`, `isNotEmpty` to `IS_NOT_EMPTY`, `lte` to
`LESS_THAN_OR_EQUAL`, `gte` to `GREATER_THAN_OR_EQUAL` and `lt` to `IS_BEFORE`. `gt`,
`startsWith` and `endsWith` have no upstream operand that means the same thing, so those rules
stay local for the session and the interface says so. Browser evidence:
`parity/ui/view-filter-evidence.json`.

## File upload plane (VERIFIED 2026-11-30)

`createFileUpload` returns the upstream `FileUploadTarget` (`fileId`, `uploadUrl`, `contentType`,
`expiresAt`), the signed `PUT /file-upload/{id}` accepts the bytes and `completeFileUpload` returns
the `FileWithSignedUrl` with the path, size and a signed download URL. The live check found that
the upload could never finish: `StoredFileRow` mapped the core columns by their snake_case field
names while the queries select `"workspaceId"`, `"mimeType"`, `"applicationId"` and `"createdAt"`,
so every read failed with `no column found for name: workspace_id`. The row now carries the
matching `sqlx` renames and `file::upload::db_tests::the_stored_file_row_reads_the_camel_case_core_columns`
guards it.

## Metadata events for the metadata mutations (VERIFIED 2026-11-30)

The server had the upstream metadata broadcast machinery (`events/registry.rs::publish_metadata`,
`events/gate.rs::resolve_broadcast_events`, the private view recipient rule and the
`metadata.{name}.{type}` event names) but nothing called it. The metadata API now publishes the
events for the mutations it owns: `view`, `viewField`, `viewFilter`, `viewFilterGroup`,
`viewSort`, `viewGroup`, `viewFieldGroup`, `objectMetadata` and `fieldMetadata`, each with the
upstream `before`/`after` records and the parent view context so a private view only reaches its
creator (`crates/server/src/metadata/api/events.rs`). Verified live: creating a view from the page
published the event, the open tab refetched its metadata and the new view appeared in the picker
without a reload. Evidence: `parity/ui/metadata-event-evidence.json`.

The index mutations publish the same way (`indexMetadata` created and deleted), and the metadata
events reach a subscriber with the upstream names. The `rls-criteria-deny-37` and
`channel-visibility-36` branches are ancestors of main, so their work is already merged.

## Database user-input errors (IMPLEMENTED, unit verified 2026-11-30)

`RunnerError::database` classifies the same PostgreSQL failures as
`workspace-query-executor/error-handling/compute-workspace-query-executor-exception.util.ts`:
23505 becomes `A duplicate entry was detected: unique constraint <table>.<constraint> was violated`
with "This record already exists. Please check your data and try again."; 22P02, 23502, 23503 and
23001 become BAD_USER_INPUT with the upstream invalid-input, missing-field, missing-related-record
and restrict guidance. Unknown failures stay INTERNAL_SERVER_ERROR. The GraphQL adapter returns
code BAD_USER_INPUT and the userFriendlyMessage without an extra subCode, matching the upstream
`UserInputError` path.

### The FILES field limit carries two upstream checks

Twenty 2.61.0 checks the `maxNumberOfValues` of a FILES field twice, and the API check runs
first:

- `engine/api/common/common-args-processors/data-arg-processor/validator-utils/validate-files-field-or-throw.util.ts`
  raises `CommonQueryRunnerException` with code `INVALID_ARGS_DATA` and the message
  `Max number of files is <n> for field "<field>"`. The create-many runner calls the argument
  processor before the ORM (`common-create-many-query-runner.service.ts`), so this is the error a
  write over the limit returns.
- `engine/twenty-orm/field-operations/files-field-sync/files-field-sync.ts` raises
  `TwentyOrmException` with code `INVALID_INPUT` and the message `Max number of files is <n>`. It
  is the ORM safety net for the flows that do not pass through the argument processor.

Nudge mirrors both: `validation/composites.rs` answers `INVALID_ARGS_DATA` with the field name
in the message, `query/runner/files_field_sync.rs` answers `INVALID_INPUT` without it, and the
GraphQL adapter maps the legacy code to `UserInputError`, so the client sees code BAD_USER_INPUT
with subCode INVALID_ARGS_DATA, the message and the userFriendlyMessage of the argument
processor (`query/entry/graphql.rs`). A write over the limit therefore reports the argument
processor error, and the ORM error is reachable only from the flows that skip that validation.
