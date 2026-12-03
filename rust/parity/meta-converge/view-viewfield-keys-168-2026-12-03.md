# Task #168 — the view / viewField key sets on the `/metadata` plane

Measured 2026-12-03 on `feature/meta-converge-2` (base main `1441a87b`). Reference leg:
`http://127.0.0.1:3001/metadata` with the app origin `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`
in the `Host` header, workspace `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2`, strictly read-only.
Captures live in `reference-captures-2026-12-03/` in this directory.

## What the brief claimed, and what the wire says

The handoff said "17 port-only-null keys on views, 10 on viewFields". Those are **REST-plane** ledger
rows produced by `rust/tools/diff-rest-metadata-captures.py`, which compares the two sides'
`/rest/metadata/*` payloads. They are not a GraphQL-plane field list, and the counts have not been
re-measured since batch K — the re-run is still owed (see "Still open").

On the GraphQL plane the gap is the opposite direction and much smaller. A key is only observable
there if the resolver emits it *and* it is named in the selection, so the measurement is: ask the
reference for each candidate key, and read the port's node builders.

## Reference leg (measured, this directory)

| probe | result |
| --- | --- |
| `mc-ref-view-graphql-keys.json` | 7 keys accepted on `View`, 16 rejected |
| `mc-ref-viewfield-graphql-keys.json` | 19 keys accepted on `ViewField`, 6 rejected |
| `mc-ref-isoverridden-sweep.json` | 29 views, 168 viewFields, `isOverridden` tally `{'False': 168}` |
| `mc-ref-overridden-rule.json` | 29 rows, every `(isOverridden, overrides)` pair `(None, None)` |
| `mc-ref-overrides-probe.json` | `View.overrides` → `Cannot query field "overrides" on type "View".`; `ViewField.overrides` → `Cannot query field "overrides" on type "ViewField". Did you mean "isOverridden"?` |
| `mc-ref-viewfield-subselection.json` | 12 "must not have a selection" errors, one per probed leaf, giving the reference's own type names |

Accepted on `View`: `id workspaceId isSystemSideEffect objectMetadataId universalIdentifier createdAt updatedAt`.
Rejected on `View` included every `*Ids` / `*UniversalIdentifiers` child-list sugar **and `overrides`**.

Accepted on `ViewField`: `id workspaceId applicationId universalIdentifier isSystemSideEffect
isCanonical isVisible size position aggregateOperation viewFieldGroupId relationTargetFieldMetadataId
fieldMetadataId viewId isActive isOverridden createdAt updatedAt deletedAt` (19). Rejected: the five
`*UniversalIdentifier` siblings and `universalOverrides`.

The sub-selection probe is what gives the types without introspection. For the keys this task needed:

```
isOverridden     -> Boolean             (nullable)
aggregateOperation -> AggregateOperations (nullable)
workspaceId      -> UUID!
isSystemSideEffect -> Boolean!
deletedAt        -> DateTime            (nullable)
universalIdentifier -> UUID!
createdAt / updatedAt -> DateTime!
```

## Port matrix before the change (`/tmp/mc-168-matrix.txt`)

```
View      ref-accepted 7 | TYPE_REGISTRY 37 | SCALAR_FIELD_TYPES 24 | view_node_dto 29
  ref-accepted, DTO missing : isSystemSideEffect, workspaceId
  ref-rejected, in port DTO : overrides
ViewField ref-accepted 19 | TYPE_REGISTRY 19 | SCALAR_FIELD_TYPES 17 | view_field_dto 11
  ref-accepted, DTO missing : applicationId createdAt deletedAt isOverridden
                             isSystemSideEffect universalIdentifier updatedAt workspaceId
  ref-accepted, SCALAR_FIELD_TYPES missing: aggregateOperation, isOverridden
```

So the real GraphQL-plane divergence was **2 keys on `View` and 8 keys on `ViewField`**, plus two
keys the reference declares nullable (`isOverridden`, `aggregateOperation`) that the validation table
did not carry at all — meaning the port would have accepted a sub-selection on them where the
reference reports `must not have a selection … has no subfields`.

## What changed

* `metadata/api/views.rs:75` `VIEW_NODE_COLUMNS` — added `"workspaceId"`, `"isSystemSideEffect"`,
  `"deletedAt"`; `:105` `VIEW_FIELD_NODE_COLUMNS` — added `universalIdentifier`, `applicationId`,
  `workspaceId`, `isSystemSideEffect`, `overrides`, `createdAt`, `updatedAt`, `deletedAt`. Both
  constants feed every `view`/`viewField` node site (load, create, update, destroy), so one edit
  covers the plane.
* `metadata/api/views.rs:135` `ViewNodeRow` + `:178` `view_node_dto` — carry and emit the three
  view keys.
* `metadata/api/service.rs:1420` `ViewFieldRow` + `:1534` `view_field_dto` — carry and emit the eight
  viewField keys. `isOverridden` is derived as `overrides.is_some()`; `deletedAt` uses the existing
  `format_timestamp` so the wire format matches the `createdAt`/`updatedAt` already on that DTO.
* `metadata/api/handlers.rs:2432` `VIEW_FIELD_COLUMNS` — the same column list, because this constant
  feeds the identical `ViewFieldRow` through `view_child_rows::<ViewFieldRow>` (`handlers.rs:2833`)
  and `upstream_view_single` (`:3026`, `:3037`). Leaving it un-extended would make those two paths
  fail `FromRow` at runtime, not at compile time.
* `metadata/api/selection.rs` `SCALAR_FIELD_TYPES` — two new `ViewField` rows with the types the
  reference itself reported.
* `metadata/api/page_layout_position.rs` — `configuration_typename`, the union-member resolver for the
  #207 half. Unrelated to this task; listed here only because it shares the commits.

All eight viewField columns and all three view columns were checked against the live fixture
database before being added to a `SELECT` (`/tmp/mc-168-cols.txt`, `/tmp/mc-168-cols2.txt`): every
one exists, none is nullable in a way that breaks the struct's declared type.

## Pins

* `service.rs` db_test `the_view_and_view_field_nodes_answer_the_reference_workspace_keys` —
  creates a workspace, one `View` (`key: "INDEX"`), one `ViewField`, then runs the 13-key nested
  selection and asserts the reference's **values**, not just key presence: `workspaceId` equals the
  fixture workspace, `applicationId`/`universalIdentifier` equal the seeded uuids,
  `isSystemSideEffect` is `false`, `isOverridden` is `false`, `deletedAt` is JSON `null` (the
  reference answers null there, not absent), `aggregateOperation` is `null`, and the timestamps are
  rfc3339.
* `selection.rs` test `the_view_field_keys_the_reference_answers_report_their_measured_types` —
  asserts the two "must not have a selection" messages byte-for-byte against the captured reference
  strings, and that the full 9-key selection validates clean.

## Still open (do not close this row on this document)

1. **No port-side capture yet.** The brief requires a two-sided artefact; the port leg needs a
   `nudge-server` binary built from this worktree, and the canonical batch N gate is running in the
   primary checkout (`/tmp/batchN-gate.log` shows `FMT_RC=0`, `CLIPPY_RC=0`, harness leg in flight).
   Until the gate lands, no cargo runs here.
2. **`isOverridden` is only proven for the `false` case.** 168/168 reference rows answer `false`, and
   the reference refuses to expose `overrides` on either type, so the derivation is not observable on
   the wire. Nothing in this repo writes `viewField.overrides` (`grep -rn 'overrides' metadata/api`
   finds reads and the passthrough emit only), so `overrides.is_some()` is the only hypothesis that
   fits the evidence — it is **not** a confirmed rule. If a future lane produces an overridden field,
   the assertion must be re-checked.
3. **The REST-plane rows (the "17 / 10" claim) are un-re-measured.** `rust/tools/diff-rest-metadata-captures.py`
   must be run against both sides after this change; the `Source::Metadata` `workspaceId:null` half of
   the task is in `rest_metadata/**`, which this lane does not own — handed off in `HANDOFF.md`.
4. **`overrides` and `applicationUniversalIdentifier` stay port-only on `View`.** The reference
   rejects `View.overrides` outright, so the key should probably stop being emitted on the GraphQL
   node; that is a behaviour change to the REST passthrough as well, so it is ledgered rather than
   silently fixed here.

## The reference's wire contract, measured with a live token (2026-12-03 ~14:05 local)

Token re-minted through the documented path (`rust/tools/mint-reference-token.py`, which walks
`signIn` → `getAuthTokensFromLoginToken` and reads
`tokens.accessOrWorkspaceAgnosticToken.token`); all documents below are queries, nothing was written.
Probe: `rust/parity/meta-converge/probe-168-view-viewfield-keys.py`, capture
`reference-captures-2026-12-03/mc-168-ref-keys.json`.

| document | result |
| --- | --- |
| `query{ getViews(viewTypes:[TABLE]){ <11 keys> } }` | 200, **11/11 keys answered, 0 errors** |
| `query{ getViews(viewTypes:[TABLE]){ id viewFields{ <19 keys> } } }` | 200, **19/19 ViewField keys answered, 0 errors** |
| `query{ getViews(viewTypes:[TABLE]){ isModified defaultViewType overrideLayout viewType totalItems } }` | 200, **0/5 answered, 5× `Cannot query field "X" on type "View".`** |

Three contract facts this corrects or confirms:

- **`getViews` answers a plain list, not a connection.** `query{ getViews{ edges{ node{ id } } } }`
  gives `Cannot query field "edges" on type "View".` on the reference, and the port declares the same
  shape (`selection.rs:4633` `("getViews", "[View!]!")`, pinned at `selection.rs:14303`), so the
  connection wrapper is *not* a divergence. `View.viewFields` is list-shaped the same way.
- **`WORKSPACE` is not a `ViewType`.** It is a `ViewVisibility` value
  (`selection.rs:7957`), which is why an earlier draft of this probe failed on both sides. The
  reference accepts all nine values the port declares — `TABLE`, `KANBAN`, `CALENDAR`, `LIST`,
  `FIELDS_WIDGET`, `TABLE_WIDGET`, `KANBAN_WIDGET`, `LIST_WIDGET`, `CALENDAR_WIDGET` — and rejects the
  eight candidates tried against it (`DASHBOARD`, `CHART_WIDGET`, `RECORD_FILTER`, `TODO`, `GALLERY`,
  `MAP`, `TIMELINE`, `WORKSPACE`), so the enum has no measured gap.
- **`isModified` and `defaultViewType` are not reference `View` fields.** They were carried in the
  first draft of the probe's key list; the reference rejects both by name, joining `overrides` and
  `applicationUniversalIdentifier` in the port-only column (row 168-d).

The 19 ViewField keys the reference answers are exactly the set this branch emits: the 11 the port
already had, plus the 8 row 168-b adds (`universalIdentifier`, `applicationId`, `workspaceId`,
`isSystemSideEffect`, `isOverridden`, `createdAt`, `updatedAt`, `deletedAt`).

## Both sides, at the HTTP response level

The section above is the reference side only. With this branch's binary served read-only on `:3051`
(`serve-port.sh`, `PORT_READY=1 HTTP=200`) the same three documents were replayed against the port with
its own token, and both sides landed in one capture:
`reference-captures-2026-12-03/mc-168-keysets-two-sided.json`, console
`measures-2026-12-03/mc-168-twosided.log`.

| case | reference | port | delta |
| --- | --- | --- | --- |
| `view-flat` | 200, 11/11 answered, 0 errors | 200, 11/11 answered, 0 errors | `ref-only=- port-only=-` |
| `viewfield-nested` | 200, 19/19 answered, 0 errors | 200, 19/19 answered, 0 errors | `ref-only=- port-only=-` |
| `view-port-only` | 200, 0/5, 5× `Cannot query field "X" on type "View".` | 200, 0/5, the same 5 messages | `ref-only=- port-only=-` |

So rows 168-a and 168-b close on measurement: the eight ViewField keys and two View keys this branch adds
are exactly the keys the reference answers, and the branch adds no key the reference rejects.

A caveat about how these numbers were produced. The first run of this probe printed `missing=['id']` on
*both* sides for `viewfield-nested`. That was `first_node()` stripping `id` from the nested node, not a
contract fact — the helper was written before the list shape was known and kept the exclusion. Removing
it and re-running is what produced the 19/19 above; the committed capture is the corrected one.

## REST plane, re-measured rather than quoted

`rust/tools/capture-rest-metadata-port.py` (GET-only) was run against the same `:3051` server into
`rest-captures-2026-12-03/port`, then `rust/tools/diff-rest-metadata-captures.py` compared it with the
reference artifacts main already stores
(`rust/parity/backend/rest-metadata-crud-2026-12-03/reference`). Result
`rest-captures-2026-12-03/dto-diff-vs-batchN-reference.txt`: **20 surfaces compared, 0 key-order
deltas**. `views` row keys identical at 58 keys, `viewFields` row keys identical at 25 keys with the row
counts matching too (60/60). `views` row counts differ, ref=28 against port=25, because the two captures
are from different workspaces — a fixture difference, not a shape one.

This is the expected result and it is worth stating plainly: the `View`/`ViewField` REST rows come out of
`rest_metadata/**`, which this lane does not own and did not edit, so the GraphQL-plane change cannot
move them. What the run buys is that "no REST delta" is now a measured line from this branch's binary
instead of a re-quoted batch-K number.
