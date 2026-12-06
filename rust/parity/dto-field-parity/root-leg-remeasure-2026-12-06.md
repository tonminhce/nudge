# Re-measured on the folded tree: the charge is gone, and the "406" is a per-line count of a 469-entry table

Tree I measured on: my tip **`06b9ba2c`** = merge of local main **`c128280e`** (which contains
**`f3491290`** and my own folded `40bffd89`). Merge was clean, 0 conflicts. `rust/UI_PARITY.md` untouched
by me; `origin/main` was still `316c2363` when I fetched, so `f3491290`/`c128280e` are folded locally and
not yet pushed — every number below is dated **2026-12-06 ~21:4x local** against that tree.

No build, no server, no db_test, no `test-workspace.sh`, no token mint. Inputs: the differ's own
`parse_port_metadata()` loaded from the new file, plus my two tracked halves. Your verification artifact
came in with the merge and I read it (`rust/parity/coordinator/root-type-edges-verified-2026-12-06.json`).

## 1. The new cells my instrument measures

```
python3 rust/tools/dto-field-parity-rootleg.py --expect-types 409/409 --expect-fields 4562/4562
REPLAY richRoots=409 paired=409 unpaired=0 fieldUnits=4562 nameHits=4562 chargedUnits=0
RC=0  TIE_OUT_OK=true
```

So on the folded tree the `/metadata` plane reads **`DTO types 409/409 (100.0%)`** and
**`DTO fields 4562/4562 (100.0%)`** — the denominator did not move (409 roots, 4,562 reference field
units, exactly the old numerator + old gap), the **numerator did**: +52 roots and +760 field units. Run
with the still-published expectations (`357/409`, `3802/4562`) the leg exits 3 and prints the four broken
identities, which is the delta expressed as a property rather than as arithmetic:

```
TIE_OUT_FAIL paired=409 != published dtoTypes numerator 357
TIE_OUT_FAIL unpaired=0 != 52
TIE_OUT_FAIL chargedUnits=0 != published dtoFields gap 760
TIE_OUT_FAIL fieldUnits=4562 nameHits=4562 != published dtoFields numerator 3802
```

Artifact: `root-return-type-leg-406-2026-12-06.json` (52 rows are now absent — `rows: []`, `byCause: {}`)
and `root-leg-remeasure-2026-12-06.json` (coverage replay + row-leg replay + the table-size audit).

These are **my instrument's** numbers, replayed offline. The cells the ledger publishes must still come
from a canonical `measure-batch-ledger.sh` run; my leg reproduced the pre-fold published cells
bit-for-bit (`409 / 357 / 3802 / 4562`), which is why I expect the canonical run to agree, but I did not
run it and I am not claiming it. One input is genuinely stale: the **membership** half comes from
`dto-port-live-metadata-2026-12-06.json`, probed against binary `sha=69f8c4e54427cc46` before this batch.
It only decides which roots are in the denominator, and the denominator did not move, but a served-plane
re-probe on the new binary is what turns "100.0%" from a source-side replay into a certified contract.

## 2. Which case it is — the edges ARE what the differ reads, and they all landed

Not the instrument finding: the miss branch at `:5268-5274` is now taken by **0 roots**, so the 703-unit
charge did not survive the edges. Measured cause of that, from the parser:

| input to the pairing | pre-fold | on `c128280e` |
| --- | --- | --- |
| ops with a resolved `returnNamedType` | 423 / 477 | **469 / 477** |
| `TYPE_REGISTRY` keys | 248 | **263** |
| roots taking the empty-`port_fields` charge | 52 | **0** |

`registryKeys` went up by 15, and every type my DT-3 listed as undeclared is now declared with the
expected field count: `Webhook` 10, `ValidationRule` 9, `PermissionFlag` 10, `FieldConnection` 2,
`AccessGroupPropagationProgress` 3, `UpsertRowLevelPermissionRulesResult` 3. So DT-2's 6 roots resolved
in **both** steps (edge present *and* type declared) and DT-1's 46 got their edges.

Row-leg replay on the same tree: **203** distinct `(refType, portType)` pairs are now reachable (was
193), over 1,443 same-named field pairs, and it still files **0** `dto-field-missing`, **0**
`dto-field-extra`, **0** `dto-field-type`. So the whole DTO layer is not merely un-charged — it is
compared and clean. The residual blindness is unchanged in kind: only 114 of 1,443 same-named pairs
resolve a type name on both sides, so 1,329 still cannot produce a `dto-field-type` row (DT-15).

## 3. The two edges you report as still missing do exist — the count is method-dependent

`grep`-style per-line counting of the table gives **406**, and that is a real number: 406 entries are
written as a single-line `("name", "Type!")` tuple. The differ's parser gives **469**, and the difference
is **63 entries written across multiple lines**, e.g. `selection.rs:5513`:

```
(
    "accessGroupPropagationProgress",
    "AccessGroupPropagationProgress!",
```

Both roots you named are inside that 63:

| root | differ-resolved name | in ROOT_TYPE_TEXTS? | `TYPE_REGISTRY` has the type? |
| --- | --- | --- | --- |
| `accessGroupPropagationProgress` | `AccessGroupPropagationProgress` | yes (multi-line, `:5513`) | yes, 3 fields |
| `upsertRowLevelPermissionRules` | `UpsertRowLevelPermissionRulesResult` | yes (multi-line) | yes, 3 fields |

and `ROOT_FIELDS` (`:5260`'s sibling table, 411 entries) is not what rescued them — both have
`inROOT_FIELDS=False`, so `:863` took the `root_types` branch. Your instinct that "neither is a
type-does-not-exist case" is right, and the consequence is stronger than expected: they are not even a
missing-edge case, which is why my replay shows `unpaired=0` instead of `unpaired=2` with 6 units. The
practical warning for the next census: **count `ROOT_TYPE_TEXTS` with the differ's own parser, not by
line** — a line-based audit under-counted by 59 pre-fold and 63 now, and it will keep disagreeing as
long as both formattings exist in the same table.

## 4. Anchors re-derived on the 7,617-line differ (item 3)

The batch moved the differ +259 lines. My tool pins by **dict key name**, so it needed no change and its
`REPLAY` line is byte-comparable across the batch; every **line-number** citation in this lane's docs was
re-derived by grepping the literal, not by trusting the old file:

| what it is | old anchor | on `c128280e` |
| --- | --- | --- |
| `BULK_TYPES` | `:266` | `:266` (unchanged) |
| `ROOT_TYPE_TEXTS` parsed | `:635` / assign `:638` | `:635` / `:638` (unchanged) |
| op return-type fallback | `:863-864` | `:863` (unchanged) |
| row leg root list | `:4444` | `:4574` |
| row leg no-link skip | `:4452-4453` | `:4582-4583` |
| row leg registry lookup | `:4455-4457` | `:4585-4587` |
| row leg pair dedup | `:4458` | `:4588` |
| `dto-field-type` guard | `:4465-4466` | `:4595-4596` |
| coverage per-root loop | `:5093-5094` | `:5224` |
| coverage `ref_named` | `:5121` | `:5251` |
| coverage scalar guard | `:5125` | `:5255` |
| coverage `port_type_name` | `:5127` | `:5257` |
| coverage registry lookup | `:5130` | `:5260` |
| coverage `dtoTypes` denominator | `:5134` | `:5267` |
| coverage charge branch | `:5135-5144` | `:5268-5274` |
| coverage `dtoTypes` numerator | `:5142` | `:5275` |
| `compute_coverage` header | `:5087` | `:5217` |
| membership filter | `:4870` | `:5000` |
| `kindsLive` stamp | `:5182` | `:5312` |
| "port serves no introspection" prose | `:4430-4432` | `:4560-4562` (also `:6`, `:1362`, `:1720`, `:1811`, `:1857`) |

`ledger-rows.md` and `instrument-verdict-2026-12-06.md` are updated to these anchors in the same commit;
`row-leg-replay-2026-12-06.json`'s `skipConditions` string still carries the old numbers because that
artifact records what was replayed at 19:04Z, and the remap table above is the bridge.
