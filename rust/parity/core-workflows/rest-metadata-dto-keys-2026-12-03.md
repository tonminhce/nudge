# #168 — metadata REST DTO keys the port's resolvers never emit (2026-12-03)

Handed back, not landed. This file is the measured decomposition, so the next pass starts from
numbers rather than from the ledger's prose. Nothing here is a parity claim about the port being
closer or further than the ledger says; the captures cited are the committed ones in
`rust/parity/backend/rest-metadata-crud-2026-12-03/`.

## Why the keys answer `null`

`rest_metadata/entities.rs` transcribes the reference's key order, so the REST row carries every
reference key. The value comes from the GraphQL node, and `project()`
(`rust/crates/server/src/metadata/api/service.rs:2178`) emits **only** the keys the DTO builder
actually produces and maps every other selected key to `null`. So the key sets compare identical
(`dto-diff.txt`: surfaces compared 20, key-order deltas 0) while the values differ. The fix is at
the DTO builders in `metadata/api`, which is why `rest_metadata/**` needs no change.

Measured on the committed captures (port row vs reference row, per family):

| family | port keys | port-only-null keys | reference-only-null keys |
| --- | --- | --- | --- |
| `views` | 58 | 17 | 0 (reference nulls 16 of its own keys) |
| `viewFields` | 25 | 10 | 0 |
| `objects`, `fields` | — | 0 (both sides populate `workspaceId`) | — |
| `viewFilters`, `viewFilterGroups`, `viewGroups`, `viewSorts`, `webhooks`, `apiKeys` | — | not comparable, 0 rows on both sides | — |
| `pageLayouts`, `pageLayoutTabs`, `pageLayoutWidgets` | — | not comparable in this artifact: the reference leg has 2/5/1 rows, the port leg has 0 | — |

Reproduce with:

    python3 - <<'PY'
    import json
    base = "rust/parity/backend/rest-metadata-crud-2026-12-03"
    for ent in ("views", "viewFields"):
        p = json.load(open(f"{base}/port/{ent}.collection.json"))["data"][0]
        r = json.load(open(f"{base}/reference/{ent}.collection.json"))["data"][0]
        pn = [k for k, v in p.items() if v is None]
        rn = [k for k, v in r.items() if v is None]
        print(ent, [k for k in pn if k not in rn])
    PY

## `views` — the 17 keys, each with its source

The live node builder is `metadata/api/views.rs:169-204`, fed by `VIEW_NODE_COLUMNS`
(`metadata/api/views.rs:75`) into `ViewNodeRow` (`metadata/api/views.rs:127-159`); the nested
children come from `load_view_children` (`metadata/api/handlers.rs:2796`), which already fetches
viewFields, viewFieldGroups, viewFilters, viewFilterGroups, viewGroups and viewSorts per view.
`view_dto` (`metadata/api/service.rs:1484`) is a narrower sibling with a single caller — the
handlers test at `metadata/api/handlers.rs:4995` — so changing the REST answer means touching
`views.rs`, not that function.

Fourteen of the seventeen are derivations over rows the port already has, and two of them are empty
on every captured reference view. Verified against the reference capture (28 rows, 8 key families
checked pair-by-pair, **168 agreements, 0 mismatches**):

- `viewFieldIds` = `viewFields[].id`; `viewSortIds` = `viewSorts[].id`;
  `viewFilterIds` = `viewFilters[].id`; `viewGroupIds` = `viewGroups[].id`;
  `viewFieldGroupIds` = `viewFieldGroups[].id`; `viewFilterGroupIds` = `viewFilterGroups[].id`
- the six `…UniversalIdentifiers` are the same lists read through `universalIdentifier`
- `navigationMenuItemIds` and `navigationMenuItemUniversalIdentifiers` are `[]` on all 28 reference
  views, so no `navigationMenuItem` join is needed to match the captured state — but that is the
  shape of a workspace whose views have no menu items, so a populated capture is still owed before
  hardcoding `[]`.

Three need columns the row struct does not carry — `core.view` has all of them (measured against the
port's own schema):

- `workspaceId` → add to `VIEW_NODE_COLUMNS` (`metadata/api/views.rs:75`), `ViewNodeRow`
  (`:127`) and the builder (`:169`);
- `isSystemSideEffect` → same three sites;
- `objectMetadataUniversalIdentifier` → joinable from `object_metadata_id`
  (`20202020-0408-4f38-b8a8-4d5e3e26e24d` on the captured workspace's own object, i.e. the
  standard-application deterministic identifier, so it is available from the flat object maps
  without a new query).

## `viewFields` — the 10 keys

`view_field_dto` is `metadata/api/service.rs:1525`, live from three call sites
(`metadata/api/handlers.rs:2820`, `:3015` and `metadata/api/views.rs:1404`), and
`VIEW_FIELD_COLUMNS` (`metadata/api/handlers.rs:2410-2417`) selects only
`id, fieldMetadataId, viewId, isVisible, position, size, isActive, isCanonical, aggregateOperation,
viewFieldGroupId, relationTargetFieldMetadataId`. Every remaining key except one is a column the
port already has in `core.viewField` — measured over the port's own schema:
`universalIdentifier, workspaceId, applicationId, isSystemSideEffect, createdAt, updatedAt` (plus
`overrides`) are all present and simply not selected.

- `workspaceId`, `applicationId`, `universalIdentifier`, `isSystemSideEffect`, `createdAt`,
  `updatedAt` → add to `VIEW_FIELD_COLUMNS`, `ViewFieldRow` (`metadata/api/service.rs:1425`-ish)
  and the DTO. The reference's `viewField.universalIdentifier` is a v5 value
  (`b1ae1446-834a-54bb-…`), consistent with the port's deterministic field/row identifiers.
- `viewUniversalIdentifier` → the parent view's `universalIdentifier`, already in scope inside
  `load_view_children` (the child rows are grouped by `view_id`).
- `fieldMetadataUniversalIdentifier` → join `core.fieldMetadata.universalIdentifier` on
  `fieldMetadataId`; `applicationUniversalIdentifier` → join the view's application.
- `isOverridden` → not a column. The captured reference answers `False` while its `overrides` is
  `None`, so the hypothesis `isOverridden = overrides.is_some()` is consistent with the capture but
  has **not** been observed against a view that has overrides. That needs one reference-side
  capture of an overridden field before it is ported.

## What closing #168 requires

1. The column/DTO work above, in `metadata/api` (owners: this family's lane —
   `metadata/api/service.rs`, `metadata/api/handlers.rs`).
2. A second nudge-server for the port leg (the settings-plane recipe: `NODE_PORT` plus
   `NUDGE_FRONTEND_DIST`, a token re-minted on that origin) and a read-only reference leg on
   `:3001`, then `python3 rust/parity/backend/rest-metadata-crud-2026-12-03/diff-rest-metadata-captures.py`
   re-run against both captures. The tracker is explicit that no closure claim is valid without
   that re-measured diff, and the `views` row-count difference in the current artifact
   (ref=28, port=25) has to be explained by fixture rows before the key values are compared —
   otherwise a `null` that disappears on one side is read as a win.
3. `pageLayouts`/`pageLayoutTabs`/`pageLayoutWidgets` and the six 0-row families need rows on both
   sides; the ledger's own note is that those legs prove envelopes only.

## Related residuals the same resolvers carry

`objects` and `fields` answer `workspaceId` from their DTO builders
(`metadata/api/service.rs:1743`, `:1991`) and index rows at `:2145`, so those families are not part
of this gap. `view_filter_dto` (`metadata/api/service.rs:1457`), `view_sort_dto` (`:1472`),
`view_filter_group_dto` (`:1514`) and `view_field_dto` (`:1525`) do not emit `workspaceId`,
`universalIdentifier`, `applicationId`, `createdAt` or `updatedAt`; the ledger cannot show it for
the first three because no rows were captured on either side.
