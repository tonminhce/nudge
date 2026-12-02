# View duplication — client contract, port vs Twenty 2.61.0

Lane `feature/view-copy-parity`, base `main@5352a360`. Scope: the client-side view
duplication flow (`create_view_from_current` -> `create_view_input` + `view_copy_steps`)
in `rust/crates/front-app/src/records.rs`.

## Evidence files

| leg | file | how it was produced |
| --- | --- | --- |
| reference | `reference-contract.json` | `python3 rust/tools/capture-view-copy-reference-contract.py` against the live reference at `http://127.0.0.1:3001` (authenticated introspection on `/metadata`, read-only, no writes) |
| port | `port-emitted-operations.json` | the step list and argument shapes actually emitted by `view_copy_steps` / `create_view_input`; pinned by `records::tests::the_emitted_copy_contract_matches_the_pinned_port_artifact` (`rust/crates/front-app/src/records.rs:1781`) so the artifact cannot drift from the code |
| upstream logic | `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-front/src/modules/views/hooks/useCreateViewFromCurrentView.ts`, `views/utils/duplicateViewFiltersAndViewFilterGroups.ts`, `views/hooks/internal/usePerformViewFilterGroupApiPersist.ts`, `views/view-picker/hooks/useCreateViewFromCurrentState.ts`, `object-record/record-field/utils/isRecordFieldSupportedByViewType.ts` | read, not executed |

Regenerate the port leg:
`cargo test -j 2 -p nudge-front-app --bins the_emitted_copy_contract` (a non-vacuous
comparison — removing a key from the artifact turns it red).

## Divergence 1 — `isPrivate` does not exist on the reference input

Reference `CreateViewInput` (measured): no `isPrivate` key; the visibility carrier is
`visibility: ViewVisibility` with values `WORKSPACE | UNLISTED`.

- before: `objectMetadataId, name, icon, type, isPrivate`
- after: `id, objectMetadataId, name, icon, type, key, anyFieldFilterValue, visibility`
  (`+ mainGroupByFieldMetadataId` for KANBAN, `+ calendarLayout, calendarFieldMetadataId,
  calendarEndFieldMetadataId` for CALENDAR)

Mapping proof, not guesswork: `ViewPickerContentEffect.tsx:93-95` seeds the picker
visibility from `referenceView.visibility` and falls back to `ViewVisibility.UNLISTED`
when the actor lacks view permission; `useCreateViewFromCurrentState.ts:92` passes that
state through untouched, so a private (unlisted) source stays `UNLISTED` and a workspace
view stays `WORKSPACE`. The port's own server maps `isPrivate -> visibility`
(`rust/crates/server/src/metadata/api/views.rs:560-569`), which is why the write appeared
to work while diverging from the reference argument set.

## Divergence 2 — missing view-level arguments

`useCreateViewFromCurrentView.ts` sends `key: null`, `anyFieldFilterValue` (from
`anyFieldFilterValueComponentState`) and `calendarLayout: ViewCalendarLayout.MONTH` when
the type is CALENDAR, plus `calendarEndFieldMetadataId: null`. Measured reference types:
`key: ViewKey` (values `INDEX`), `anyFieldFilterValue: String`,
`calendarLayout: ViewCalendarLayout` (`DAY | WEEK | MONTH`).

Port now sends `key: null`, the source view's `anyFieldFilterValue` (empty string when the
source has none, matching the reference storing `''`), `calendarLayout: "MONTH"` and a
null `calendarEndFieldMetadataId` for CALENDAR. `calendarFieldMetadataId` is carried from
the source view — an addition beyond the four briefed items, needed because the port's
`validate_view` rejects a CALENDAR view without a date field
(`rust/crates/server/src/metadata/api/views.rs:605-609`).

## Divergence 3 — filter groups were never duplicated

Reference `CreateViewFilterInput` (measured): `id, fieldMetadataId, operand,
positionInViewFilterGroup, relationTargetFieldMetadataId, subFieldName, value,
viewFilterGroupId, viewId`. Reference `CreateViewFilterGroupInput`: `id, logicalOperator,
parentViewFilterGroupId, positionInViewFilterGroup, viewId`.

Before, the port copied filters with `viewId, fieldMetadataId, operand, value,
subFieldName` only, so every copied filter landed detached from its group (and
`positionInViewFilterGroup`/group nesting were lost). `duplicateViewFiltersAndViewFilter
Groups.ts` + `usePerformViewFilterGroupApiPersist.ts` first create the groups (minting a
new id per group, remapping `parentViewFilterGroupId`), then create the filters pointing
at the new group ids.

Port now emits, in order, per the fixture in
`records.rs:2530`/`records.rs:2421`:

1. `createManyViewFields` (one batch call, `inputs: [...]`)
2. `createViewFilterGroup` x N — parents before children
   (`filter_groups_in_creation_order`, `records.rs:1378`; the FK
   `parentViewFilterGroupId` is `DEFERRABLE INITIALLY DEFERRED` in
   `rust/crates/server/migrations/core/20260101000100_core_baseline.sql:4361`, but each
   mutation is its own transaction, so topological order is still required)
3. `createViewFilter` x N — with the remapped `viewFilterGroupId` and
   `positionInViewFilterGroup`
4. `createViewSort` x N

`CREATE_VIEW_FILTER_GROUP_MUTATION` exists in the port at `records.rs:747`; its selection
set matches the reference fragment (`id viewId parentViewFilterGroupId logicalOperator
positionInViewFilterGroup`). The model gained `RecordViewFilterGroup` plus
`MinimalView.view_filter_groups` in `rust/crates/front-core/src/metadata_store.rs:133`;
`VIEWS_SELECTION` already asked the server for those fields, so no query or server change
was needed.

## Divergence 4 — field filtering and the batch operation

`isRecordFieldSupportedByViewType` = `viewType === TABLE || isCanonicalRecordField(field)`.
Before, `view_copy_steps` filtered on `is_active` only, so a copy into KANBAN or CALENDAR
carried non-canonical fields. The port now applies
`field_supported_by_view_type` (`records.rs:1371`) — pinned by
`records.rs:2563` (TABLE keeps 2 fields, KANBAN keeps 1).

The batch document was already `createManyViewFields(inputs: $inputs)`, which matches the
measured root (`createManyViewFields` takes `inputs: [CreateViewFieldInput!]!`).

## Assertion changed (not weakened)

`records.rs:1579` on `main@5352a360` pinned the divergent behaviour:

- was: `assert_eq!(input["isPrivate"], false);`
- now: `assert_eq!(input["visibility"], "WORKSPACE");` in
  `kanban_create_payload_includes_the_required_group_field_metadata_id`
  (`records.rs:1720`), plus `input["key"] == Value::Null` and
  `input["anyFieldFilterValue"] == ""`

Same strictness (an exact literal against the measured contract), re-pointed at the
argument the reference actually declares; `isPrivate` no longer exists to assert. Other
assertions touched, each for the same reason:

- `a_view_copy_leaves_every_child_to_the_destroy_of_its_parent` (`records.rs:2421`) went
  from 3 steps to 6 and now pins the exact document sequence and the ordered input keys of
  every step — strictly more assertions than before.
- `a_copied_filter_keeps_the_group_it_was_recreated_with` (`records.rs:2530`) and
  `a_copy_into_another_layout_drops_the_fields_only_a_table_renders` (`records.rs:2563`)
  are new.
- the fixture positions assert `json!(0.0)` rather than `json!(0)` because
  `positionInViewFilterGroup` / `position` are measured `Float` on the reference.

## Not proven / open

- Live two-sided *execution*: the port leg is the emitted step list from unit tests, not a
  captured HTTP exchange against a running server. A duplicate-and-compare over the wire
  (reference `createView*` responses vs port rows) was not performed; no writes were made
  to the reference workspace.
- `shouldCopyFiltersAndSortsAndAggregate` is not parameterised. The port has one duplicate
  flow equivalent to upstream's `create-from-current`, so the gate is always true there and
  a constant parameter would be dead scaffolding. Consequence: the gated view-level fields
  the reference copies from the source — `kanbanAggregateOperation`,
  `kanbanAggregateOperationFieldMetadataId`, `kanbanColumnWidth`, `groupLoadLimit`,
  `shouldDisplayGroupsAsTabs` — are still absent from the port's `CreateViewInput`
  (all measured optional on the reference). Closing them needs `MinimalView` to carry those
  columns **and** `VIEWS_SELECTION` to ask for them, i.e. a data-model change beyond this
  lane's files.
- Filters/sorts are read from the persisted view in the metadata store, whereas upstream
  duplicates the *live record-state atoms* (unsaved filter edits ride along). Matching that
  needs the caller's live state, which `create_view_from_current` does not receive.
- `position`, `size` are emitted as integers where the reference declares `Float`;
  GraphQL coerces both, and the port already sends integer sizes on the save path
  (`records.rs:855`), so behaviour is unchanged. A wire capture would be needed to call the
  on-the-wire JSON literal identical.
- Conditional vs absent optionals: the port omits a key when the source has no value
  (`size`, `aggregateOperation`, `logicalOperator`, `positionInViewFilterGroup`,
  `viewFilterGroupId`), while upstream sends `undefined` for the same cases — equivalent
  after JSON serialisation, not provable as byte-identical payloads.
- Files outside lane ownership that a fuller close would touch, and were not touched:
  `rust/crates/server/src/metadata/api/views.rs` (create-view arg handling),
  `rust/crates/front-app/src/record_index.rs` (the duplicate call site, `:3700`),
  `rust/crates/front-core/src/metadata_store.rs` beyond the filter-group model.
