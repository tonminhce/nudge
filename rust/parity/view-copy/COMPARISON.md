# View duplication — client contract, port vs Twenty 2.61.0

Lane `feature/view-copy-parity`, base `main@5352a360`. Scope: the client-side view
duplication flow (`create_view_from_current` -> `create_view_input` + `view_copy_steps`)
in `rust/crates/front-app/src/records.rs`.

## Evidence files

| leg | file | how it was produced |
| --- | --- | --- |
| reference (schema) | `reference-contract.json` | `python3 rust/tools/capture-view-copy-reference-contract.py` against the live reference at `http://127.0.0.1:3001` — authenticated introspection on `/metadata`, read-only, no writes. Re-running reproduces the committed bytes exactly. |
| port (schema) | `port-emitted-operations.json` | the operations, arguments and argument order actually emitted by `view_copy_steps` / `create_view_input`; pinned by `records::tests::the_emitted_copy_contract_matches_the_pinned_port_artifact` (`rust/crates/front-app/src/records.rs:1821`) so the artifact cannot drift from the code. Regenerate: `cargo test -j 2 -p nudge-front-app --bins the_emitted_copy_contract` (non-vacuous — deleting a key from the artifact turns it red). |
| port (wire) | `port-wire-capture.json` | `NUDGE_PORT_CREDS=/tmp/vc-port-creds.json python3 rust/tools/capture-view-copy-port-contract.py` against the running port at `http://127.0.0.1:3000/metadata`: a rejected visibility value, then the emitted create/child shape round-tripped and destroyed again. |
| upstream logic | `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-front/src/modules/views/hooks/useCreateViewFromCurrentView.ts`, `views/utils/duplicateViewFiltersAndViewFilterGroups.ts`, `views/hooks/internal/usePerformViewFilterGroupApiPersist.ts`, `views/view-picker/hooks/useCreateViewFromCurrentState.ts`, `views/view-picker/components/ViewPickerContentEffect.tsx`, `object-record/record-field/utils/isRecordFieldSupportedByViewType.ts` | read, not executed |

## Divergence 1 — `isPrivate` does not exist on the reference input

Measured reference `CreateViewInput` (21 fields): no `isPrivate`; the visibility carrier is
`visibility: ViewVisibility`, enum values `WORKSPACE | UNLISTED`.

- before (`main@5352a360`, `records.rs:1426-1438`):
  `objectMetadataId, name, icon, type, isPrivate`
- after, in the reference's own declaration order:
  `id, name, icon, key, [gated source fields], [mainGroupByFieldMetadataId], type,
  objectMetadataId, anyFieldFilterValue, [calendar fields], visibility`

Mapping proof, not guesswork: `ViewPickerContentEffect.tsx:93-95` seeds the picker
visibility from `referenceView.visibility` and falls back to `ViewVisibility.UNLISTED` when
the actor lacks view permission; `useCreateViewFromCurrentState.ts:92` passes that state
through untouched. So a private (unlisted) source stays `UNLISTED`, a workspace source
stays `WORKSPACE`. The port's server already accepted both spellings
(`rust/crates/server/src/metadata/api/views.rs:560-569` maps `isPrivate` onto visibility and
`:915` reads `visibility` directly), which is why the old write appeared to work while
diverging from the reference argument set.

Wire confirmation on the port: sending `visibility: "PRIVATE"` is rejected with
`Value "PRIVATE" does not exist in "ViewVisibility" enum.` and no row appears
(view count unchanged), and `visibility: "UNLISTED"` is stored and echoed back
(`port-wire-capture.json:rejectedVisibility`, `acceptedCreateViewInput`).

## Divergence 2 — missing view-level arguments

Measured reference types: `key: ViewKey` (`INDEX`), `anyFieldFilterValue: String`,
`calendarLayout: ViewCalendarLayout` (`DAY | WEEK | MONTH`), `id: UUID`.

`useCreateViewFromCurrentView.ts` sends `id: id ?? v4()`, `key: null`,
`anyFieldFilterValue` (from `anyFieldFilterValueComponentState`) and, only when the target
type is CALENDAR, `calendarLayout: MONTH`, `calendarFieldMetadataId`,
`calendarEndFieldMetadataId`. All four are now emitted, plus the client-minted `id`
(`records.rs:1555`) — a fifth argument the brief did not list, added because upstream always
sends it. The wire capture shows the port honours a client-minted id:
`echoedIdEqualsClientMintedId` is true for `createView`, `createViewFilterGroup` and
`createViewFilter`.

`calendarFieldMetadataId` is carried from the source view — needed because the port's
`validate_view` rejects a CALENDAR view with no date field
(`rust/crates/server/src/metadata/api/views.rs:605-609`).

## Divergence 3 — filter groups were never duplicated

Measured reference `CreateViewFilterInput`: `id, fieldMetadataId, operand,
positionInViewFilterGroup, relationTargetFieldMetadataId, subFieldName, value,
viewFilterGroupId, viewId`. Measured `CreateViewFilterGroupInput`: `id, logicalOperator,
parentViewFilterGroupId, positionInViewFilterGroup, viewId`.

Before, the port copied filters with `viewId, fieldMetadataId, operand, value,
subFieldName` only — no group was ever created, so every copied filter landed detached and
group nesting plus `positionInViewFilterGroup` were lost. Upstream
(`duplicateViewFiltersAndViewFilterGroups.ts` + `usePerformViewFilterGroupApiPersist.ts`)
first creates the groups, minting a new id per group and remapping
`parentViewFilterGroupId`, then creates the filters pointing at the new group ids.

Port step order, from `records.rs:2421` / `records.rs:2530` against the pinned fixture:

1. `createManyViewFields` — one batch call (`inputs: [...]`), matching the measured root
   signature `createManyViewFields(inputs: [CreateViewFieldInput!]!)`
2. `createViewFilterGroup` x N — parents before children
   (`filter_groups_in_creation_order`, `records.rs:1378`). The FK
   `parentViewFilterGroupId` is `DEFERRABLE INITIALLY DEFERRED`
   (`rust/crates/server/migrations/core/20260101000100_core_baseline.sql:4361`), but each
   mutation is its own transaction, so topological order is still required. The fixture
   lists the child group first to prove the builder reorders it.
3. `createViewFilter` x N — with the remapped `viewFilterGroupId` and `positionInViewFilterGroup`
4. `createViewSort` x N

`CREATE_VIEW_FILTER_GROUP_MUTATION` (`records.rs:747`) selects
`id viewId parentViewFilterGroupId logicalOperator positionInViewFilterGroup`, which is
exactly the reference's `VIEW_FILTER_GROUP_FRAGMENT`. The model gained
`RecordViewFilterGroup` and `MinimalView.view_filter_groups`
(`rust/crates/front-core/src/metadata_store.rs:144` and the `RecordViewFilterGroup` model at `:209`); `VIEWS_SELECTION` already asked the
server for `viewFilterGroups { id parentViewFilterGroupId logicalOperator
positionInViewFilterGroup viewId }`, so no query or server change was needed.

Wire confirmation: the port accepts `createViewFilterGroup` with a client-minted id and
returns `parentViewFilterGroupId: null` for a root group, and `createViewFilter` echoes
`viewFilterGroupId` equal to the newly created group (`port-wire-capture.json`).

## Divergence 4 — field filtering, and the copy gate

`isRecordFieldSupportedByViewType` = `viewType === TABLE || isCanonical !== false`. Before,
`view_copy_steps` filtered on `is_active` only, so a copy into KANBAN or CALENDAR carried
non-canonical fields. `field_supported_by_view_type` (`records.rs:1371`) now applies the
rule, pinned by `records.rs:2563` (TABLE keeps 2 fields, KANBAN keeps 1).

The gate `shouldCopyFiltersAndSortsAndAggregate` is true for upstream's
`create-from-current` mode (`useCreateViewFromCurrentState.ts:77`), which is the only flow
the port's duplication path implements; when true the reference copies
`kanbanAggregateOperation`, `kanbanAggregateOperationFieldMetadataId`, `kanbanColumnWidth`,
`groupLoadLimit`, `shouldDisplayGroupsAsTabs` and `mainGroupByFieldMetadataId` from the
source view. Those five are now emitted from `MinimalView` (`records.rs:1568-1583`, fields
added at `metadata_store.rs:128-141` — `VIEWS_SELECTION` already selected them, so they were
being fetched and dropped), pinned by `a_kanban_copy_carries_the_source_aggregate_and_layout_settings`.
The port's server consumes all five on the create path
(`rust/crates/server/src/metadata/api/views.rs:903-922`), so a duplicated KANBAN view keeps
its aggregate, column width, load limit and tabs setting instead of losing them.

`mainGroupByFieldMetadataId` keeps caller-first, source-as-fallback ordering
(`records.rs:1585-1588`). Upstream is source-first, but the port's own call site derives a
group-by field for the *new* type (`record_index.rs:3680-3693`), and a TABLE source has no
group-by to inherit; source-first would break `kanban_create_payload_rejects_missing_group_field_metadata_id`.
This is a deliberate, recorded deviation.

## Assertion changed (not weakened)

`records.rs:1579` on `main@5352a360` pinned the divergent behaviour:
`assert_eq!(input["isPrivate"], false);`

In `kanban_create_payload_includes_the_required_group_field_metadata_id`
(`records.rs:1720`) it is now `assert_eq!(input["visibility"], "WORKSPACE");`, plus
`input["key"] == Value::Null` and `input["anyFieldFilterValue"] == ""`. Same strictness —
an exact literal against the measured contract — re-pointed at the argument the reference
actually declares; `isPrivate` no longer exists to assert. Other assertions touched:

- `a_view_copy_leaves_every_child_to_the_destroy_of_its_parent` (`records.rs:2421`) went
  from 3 steps to 6 and now pins the exact document sequence and the ordered input keys of
  every step — strictly more assertions than before.
- `a_copied_filter_keeps_the_group_it_was_recreated_with` (`records.rs:2530`),
  `a_copy_into_another_layout_drops_the_fields_only_a_table_renders` (`records.rs:2563`),
  `a_kanban_copy_carries_the_source_aggregate_and_layout_settings` (`records.rs:1794`),
  `a_private_copy_sends_the_visibility_the_reference_declares` (`records.rs:1739`),
  `a_calendar_copy_sends_the_month_layout_and_the_source_date_field` (`records.rs:1777`)
  and the artifact pin (`records.rs:1821`) are new.
- position assertions use `json!(0.0)` rather than `json!(0)` because
  `positionInViewFilterGroup` and `position` are measured `Float` on the reference.

Gates on this branch: `cargo fmt --all --check` clean; `cargo clippy -j 2 -p nudge-front-app
-p nudge-front-core --all-targets -- -D warnings` clean (one clippy hit in my own
`filter_groups_in_creation_order` fixed by using `append`); `cargo test -j 2
-p nudge-front-app --bins` 387 passed / 0 failed; `cargo test -j 2 -p nudge-front-core`
143 passed / 0 failed. `cargo clippy -j 2 --workspace --all-targets -- -D warnings` was
launched and stopped at the crate-level failure above; it did not reach `nudge-server`, so
the workspace leg is unmeasured on this branch.

## Open rows

- Selection sets of the pre-existing child documents are narrower than the reference
  fragments: the port's `CREATE_VIEW_FILTER_MUTATION` (`records.rs:745`) selects 5 of the
  reference `ViewFilterFragment`'s 12 fields and `CREATE_VIEW_SORT_MUTATION`
  (`records.rs:748`) selects 4 of `ViewSortFragment`'s 9. The wire capture proves the port's
  server can already return `viewFilterGroupId`, `positionInViewFilterGroup`,
  `subFieldName` and `relationTargetFieldMetadataId` on that root (the probe selected them
  successfully; `createdAt`/`updatedAt` come back null), so closing this is a client document
  change — but those documents are shared with the save-view flows and their optimistic
  merge, which is a wider blast radius than this lane, so they were left untouched.
- Live-state vs persisted-source filters: upstream duplicates the *live record-state atoms*
  (`currentRecordFilters` / `currentRecordFilterGroups` / `currentRecordSorts`), so unsaved
  filter edits ride along. The port duplicates the persisted view rows in the metadata
  store. Matching upstream needs the caller's live state, which `create_view_from_current`
  does not receive.
- Argument *order* is not contractual for GraphQL input coercion (name-based), and explicit
  `null` is equivalent to an absent nullable argument. The port emits nulls where upstream
  emits `undefined` for `calendarEndFieldMetadataId` and for absent optionals; the wire
  capture shows the port stores the same values, but the JSON bodies are not byte-identical.
- `openRecordIn`, `isCompact`, `position`, `shouldHideEmptyGroups` are declared on the
  reference `CreateViewInput` but not sent by upstream's duplication flow either, so the
  port does not send them.
- The port's UI still surfaces duplication through `record_index.rs:3700`; the browser-level
  duplicate-and-compare (two screenshots of the copied view in both apps) was not performed.
- Files outside lane ownership that a fuller close would touch, and were not:
  `rust/crates/server/src/metadata/api/views.rs`, `rust/crates/front-app/src/record_index.rs`.
