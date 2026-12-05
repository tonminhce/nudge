# Two-sided /metadata enum-label census (2026-12-05)

## Headline (instrument output, not derived)

- reference `/metadata` enum names: **112**
- port `/metadata` enum names: **110**
- shared names: **110**
- ref-only names: **2** (`__DirectiveLocation`, `__TypeKind`) — GraphQL spec meta, never user-authored
- port-only names: **0**
- shared enums whose label list differs (either content or order): **0 / 110**
- sum of labels across the 112 reference enums: **770**
- sum of labels across the 110 port enums: **742**
- the 28-label gap is entirely the 2 spec-meta enums (`__DirectiveLocation` = 20, `__TypeKind` = 8)
- ref 0-label enums: 0; port 0-label enums: 0
- ref `__type()` returned null for 0 enum names; port returned null for 0 enum names

## Instrument

- `python3 /tmp/cc-enum-census.py` (this census pass; the script mirrors
  `rust/tools/capture-missing-type-shapes.py` but walks the whole `__schema.types` list
  instead of a fixed `TYPES = [...]`)
- Endpoint pair: reference `http://127.0.0.1:3001/metadata` (twenty-ref, read-only),
  port `http://127.0.0.1:3061/metadata` (boots against `nudge_ui_parity` on the shared
  Postgres `infra-db-1` and the shared Redis `infra-redis-1`, `SKIP_MIGRATIONS=true`)
- Query per type: `__type(name:$n){ name kind enumValues(includeDeprecated:true){ name deprecationReason } }`
  — one request per type per side, because the port's `/metadata` parser rejects
  multi-root documents.
- Enum-name universe came from re-walking the earlier
  `cc-23-{ref,port}-types-kinds.json` captures (single-root `__schema.types`), not
  hard-coded, so the classification matches the CC-23 name gap exactly.

## Files produced

- `cc-enum-labels-ref.json` — 112 entries: `present`, `kind`, `labels[]`, `deprecations{}`
- `cc-enum-labels-port.json` — 110 entries: same shape
- `cc-enum-divergences.json` — machine diff (`shared=110, divergent=0, ref_only=[…], port_only=[]`)
- `cc-enum-divergences.md` — this narrative

## Sanity controls

1. **The queries returned data, not nothing.** Zero-label entries: 0 ref, 0 port.
   Null `__type()` responses: 0. Enum-size histogram on the shared 110 spans 1..87
   labels, so this is not a truncated dump:

   `[(1, 1), (2, 30), (3, 26), (4, 11), (5, 12), (6, 2), (7, 5), (8, 5), (9, 2), (10, 1), (12, 3), (16, 4), (23, 1), (24, 1), (25, 1), (26, 1), (27, 1), (29, 1), (43, 1), (87, 1)]`

   The 87-label entry is `AllMetadataName` and it resolves identically on both sides.

2. **Order-diff would have been reported.** `ref_labels != port_labels` compares
   Python lists (order-sensitive). A reordering divergence would have appeared in
   `cc-enum-divergences.json.entries[]` with `order_only_diff=true`; there are no entries.

3. **The two ref-only spec-meta enums are explained.** `__DirectiveLocation` and
   `__TypeKind` are the GraphQL introspection meta-enum names mandated by the spec.
   The port's `/metadata` plane does not register spec meta types; this is the same
   finding already recorded in the CC-23 family-(c) bucket of 2 in
   `cc-23-family-census.md`. It is not a parity gap on the product contract.

## Cross-check with the coordinator's 11-type seed

The seed 11 object types that MC owns (per CC-19..CC-22) still fail the per-type
`__type(name:…){ fields { … } }` probe on the port — the missing object-shape problem
is unaffected by this enum pass. But the enum-typed FIELDS on those objects (and on the
4 element types `Role`, `RowLevelPermissionRule`, `RowLevelPermissionPredicate`,
`RowLevelPermissionPredicateGroup`) resolve on the port and their label lists are byte-
equal to the reference:

| seed type / element type | enum-typed field | enum | ref labels | port labels | equal |
| --- | --- | --- | --- | --- | --- |
| `ObjectRecordEvent` | `action` | `DatabaseEventAction` | 6 | 6 | yes |
| `MetadataEvent` | `type` | `MetadataEventAction` | 3 | 3 | yes |
| `RowLevelPermissionPredicate` | `operand` | `RowLevelPermissionPredicateOperand` | 16 | 16 | yes |
| `RowLevelPermissionPredicateGroup` | `logicalOperator` | `RowLevelPermissionPredicateGroupLogicalOperator` | 2 | 2 | yes |

The other three element types (`Role`, `RowLevelPermissionRule`, `UpsertRowLevelPermissionRulesResult`)
either carry no enum-typed fields in the reference `/metadata` capture or only reference
enums already covered above. Their OBJECT presence status on the port is unchanged from
CC-23 (`Role`/`RowLevelPermissionRule`/`RowLevelPermissionPredicate`/`RowLevelPermissionPredicateGroup`
are all in family (a-UNLISTED), meaning `__type(name:X){ kind }` resolves on the port
even though the aggregate `__schema.types` walk returns them without their fields).

## Verdict for the ledger

The GraphQL enum LABEL layer over the `/metadata` plane is measured-equal on the shared
110 names. There are **0 real enum divergences**. The 2-name gap in the ref-only bucket
is GraphQL spec meta and closes as intentional absence, not as a port bug. No CC row is
opened for this tier beyond the one closure row.
