# CC-23 family (e) residual split (2026-12-05, this pass)

**Context:** the original family split (in `cc-23-family-census.md`) classifies 129
reference-only type NAMES. Family **(e)** = "OBJECT types with NO string reference
anywhere in the port's `metadata/api/selection.rs`". That was labeled "legitimate
ref-only; no port work required".

**That claim is wrong for 10 of the 83 rows.** The 10 include the coordinator's own
CC-19..CC-22 seed names. The reason the grep missed them: the port declares their
containing type with only FIELD NAMES, no return-type triples. The return-type
name string is never written, so a grep for `"MetadataEvent"` finds 0 hits —
but the port's `EventSubscription.metadataEvents` field's return type IS supposed
to be `[MetadataEvent!]!` on both planes, and the port cannot resolve it because
neither the field-triple nor the type entry exists.

## Verified: the 10 open cases in family (e)

For each: the port declares a containing OBJECT/INPUT with the field by NAME
(the tuple's second slot), but has no `(containingType, fieldName, returnType)`
triple and no `schema_type_specs()` entry for the referenced name. Grep of
`selection.rs` for the type name string returns **0 hits** — so my earlier
classification placed them in (e), not (a). But the reference resolves them, so
they are **real port gaps**.

**Capture:** `cc-field-shapes-port.json` — every entry below has the containing
type present on the port with the field NAME, but `type: null` (or a truncated
chain) on the field's return type. The reference side resolves the same field to
the type in the `reference type` column.

| # | type name (ref-only) | referenced by port field | selection.rs line for the field-name entry | reference return type |
| --- | --- | --- | --- | --- |
| CC-20a | `ObjectRecordEvent` | inner element of `objectRecordEventsWithQueryIds` | `:2011` (EventSubscription field-name list, no triple) | `ObjectRecordEvent` inside `[ObjectRecordEventWithQueryIds!]!` |
| CC-20b | `ObjectRecordEventProperties` | nested inside `ObjectRecordEvent.properties` | no port entry | field tuple on `ObjectRecordEvent` |
| CC-20c | `ObjectRecordEventWithQueryIds` | return of `EventSubscription.objectRecordEventsWithQueryIds` | `:2011` (name only) | `[ObjectRecordEventWithQueryIds!]!` |
| CC-20d | `MetadataEvent` | return of `EventSubscription.metadataEvents` | `:2010` (name only) | `[MetadataEvent!]!` |
| CC-20e | `EventLogPageInfo` | nested in `eventLogsLive` / `EventLogPage` connection | no port entry | page-info wrapper type |
| CC-21 | `EnqueuedJob` | return element of `EnqueueJobsResult.jobs` | field-name tuple exists, no return-type triple | `[EnqueuedJob!]!` |
| CC-22a | `PermissionFlag` | return of `permissionFlags` query / nested | `:550` references `"RolePermissionFlag"`, NOT `"PermissionFlag"` — different name | reference uses `PermissionFlag` (10 fields) |
| CC-22b | `MarketplaceAppRoleObjectPermission` | return of a marketplace-app mutation | no port entry | reference-only OBJECT |
| CC-22c | `MarketplaceAppRoleFieldPermission` | same family | no port entry | reference-only OBJECT |
| CC-22d | `UpsertRowLevelPermissionRulesResult` | return of `upsertRowLevelPermissionRules` | mutation registered `:7607`, no OBJECT entry for the return type | reference's mutation return OBJECT |

## The 73 legitimately ref-only rows

**Criteria:** the type name string is not in `selection.rs`, AND no port field of
any containing type has a null/truncated return type whose expected shape the
reference resolves to this name. These are the reference's own internal response
wrappers, admin-only views, nested feature shapes the port never claimed to serve.
Full list in `cc-23-family-e.txt`; the 10 above are the actionable subset — the
remaining 73 stay closed.

## Instrument note

`rust/tools/api-surface-diff.py` strips `__`-prefixed names (see `is_meta`/
`strip_meta`) and reads the `/metadata` port half from source registries. It does
emit `dto-field-missing` / `dto-field-type` rows for the metadata leg, and it does
score enum value lists (see the `metadata` 110/110 line in the ledger's
api-surface-diff block). What it does NOT do is cross-reference "port field X
exists with no return type" against "reference field X returns type Y". That gap
between (e-closed) and (e-open) is what this residual file names.

## Residual answer for the coordinator

The 129 reference-only names split as:

| bucket | count | status | who can close |
| --- | --- | --- | --- |
| (a-NULL) 4 mutation return types not registered | 4 | OPEN | meta-converge (MC owns `selection.rs`) |
| (a-UNLISTED) 34 types referenced in `selection.rs` but not in aggregate `__schema.types` | 34 | OPEN | meta-converge |
| (b) INPUT_OBJECTs | 0 | nothing to close | — |
| (c) spec-meta ENUMs (`__DirectiveLocation`, `__TypeKind`) | 2 | CLOSED (intentional absence, CC-26) | nobody |
| (d) custom SCALARs (`BigInt`, `ConnectionCursor`, `JSONObject`, `Upload`) | 4 | OPEN — `Mutation.uploadXxx(file: Upload!)` args and `CursorPaging.after/before` resolve to null because the scalar is unregistered | meta-converge (declare the 4 scalars in `schema_type_specs()`) |
| (e) **OPEN subset** — reference resolves, port field's return type is null | **10** (see table above) | **OPEN** | meta-converge (both field-type triple AND type entry required) |
| (e) **CLOSED subset** — reference-internal, no port field references it | **73** | CLOSED (intentional ref-internal) | nobody |
| (f) pagination wrappers (`FieldConnection`, `SSOConnection`) | 2 | CLOSED (port doesn't paginate those fields) | nobody |
| **TOTAL** | **129** | **residual OPEN after subtracting families already classified and closed: 4 + 34 + 4 + 10 = 52** | |

## Files

- Existing `cc-23-family-census.md` — the original 6-family split with (e) = 83.
- This file — the residual split of (e) and the total open-count arithmetic.
- `cc-field-shapes-port.json` — proves each of the 10 (e-open) rows: the port's
  containing type has the field NAME but null return type.
- `cc-23-family-e.txt` — 83 names, of which this file flags 10 as still open.
