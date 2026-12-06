# Field-renderer parity — measured ledger rows

Lane: `feature/field-renderers` (measurement census; this lane edits no `.rs`/`.css`).

The enumeration and the port renderer inventory live in
[`INVENTORY.md`](INVENTORY.md) — 25 declared field types, 22 instantiated in the reference, and which
types the port renders. This file only carries rows with two-sided measured numbers.

Instruments:
- [`emit-fr-rows.py`](emit-fr-rows.py) — the writer of record for the region below. Every figure comes from a
  tracked half under [`capture-2026-12-06/`](capture-2026-12-06/), and every `file:line` anchor is resolved by
  `git grep` on a revision (`--rev`, default `origin/main`), so a fold that moves a literal changes the row instead
  of leaving a confident stale citation. Refuses to write unless the region holds exactly one marker pair; exits 3
  when a half is missing so a row is never judged blind in silence.
- [`flip-fr-legs.py`](flip-fr-legs.py) — 12 checks against a copy of this directory: each CLOSED row must fall
  open when the artifact that justified it is broken, each CEILING must leave CEILING when the reference becomes
  observable, the write guard must refuse a broken marker pair, an anchor must print `ANCHOR_MISSING` on the
  commit before the literal existed, and a deleted half must give rc 3. `FR_FLIP_SUITE checks=12 soft=0`.
- [`rust/tools/field-renderer-parity.mjs`](../../tools/field-renderer-parity.mjs) — two-sided browser capture
  (cell render, inline editor, record detail) writing `grid.json`, `edit/cells.json`, `panel.json`, PNGs.
- [`rust/tools/field-renderer-parity-addcol.mjs`](../../tools/field-renderer-parity-addcol.mjs) — the
  add-column picker census (offerable label inventory, search filter, row/header geometry, drag handles).
  Opening the picker and typing in its search box are the only interactions; no option is clicked, so no
  `viewField` is written on either side. The `rows` measured after the pass equal the rows before it.
- [`rust/tools/field-renderer-parity-render4.py`](../../tools/field-renderer-parity-render4.py) — per-type
  field census on a `/metadata` plane (enum + `objects(paging:{first:500})`), payload-verified, stamped.
- [`rust/tools/field-renderer-parity-refmeta.py`](../../tools/field-renderer-parity-refmeta.py) — reference
  `/metadata` enum + per-object field list, one root per request, payload-verified.
- [`rust/tools/field-renderer-parity-typemap.py`](../../tools/field-renderer-parity-typemap.py) — type → object map.
- [`rust/tools/field-renderer-parity-digest.py`](../../tools/field-renderer-parity-digest.py) — artifact reader used
  to quote the numbers below.

Row format is the ledger grammar: `| id | state | divergence | reference | port | file:line | rows |`, one bare
state token per state cell. All timestamps are UTC from the capture's own `measuredAt`.

## Status

Phase 1 (source + enum inventory) and the NUMERIC/RATING/POSITION/TS_VECTOR two-sided census are done, and the
halves these rows quote are TRACKED under [`capture-2026-12-06/`](capture-2026-12-06/)
(`ref-rows.json`, `port-rows.json`, `addcol2/<side>/<route>/addcol.json`, `agent/<side>/<route>/addcol.json`,
`ref-enum.json`, `port-enum.json`, `ref-fieldsettings.json`) — 618 field rows per side, 8 stamped captures. The
reference half was taken with the lane's own minted token (`/tmp/ref-token-renderers.json`, minted 10:48:35Z and
10:56Z) against a DOM session signed in as the pre-existing parity account from `/tmp/nudge-ref-creds.json`; no
field, view, row or DDL was written to it, and its row census is stamped in the artifacts.

Two readings were withdrawn before becoming rows: the picker's 0-match on a typed term is not an absence until a
term that EXISTS on that object is shown to match (first control used `city`/`address`, which the reference's
`people` object does not have at all — 27 fields, none named city), and the port's `companies` grid rendering 0
rows is fixture state (`workspace_ajbkmkagmxj052jomi94lyp1p."company"` = 0 rows at 11:15:22Z, reference = 10 at
10:52:48Z), not a renderer divergence.

<!-- BEGIN census-fr-rows -->
| id | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| FR-1 | CLOSED | POSITION on neither card, by two different rules. Port hides it by name (`is_hidden_system_field` over `HIDDEN_SYSTEM_FIELD_NAMES`, honoured by filterable + sortable); the reference omits it from every view. Card columns equal in content and order (people 8==8, companies 7==7). Live: 29==29 carriers, 0 set-divergent; fieldsList order differs on 38/38 objects (person idx 25 vs 4) - aggregate order, not a cell. | live :3001 - 38 objects / 618 field rows / 29 position carriers (person idx 25, company 17); headers 8/7, 0 POSITION | live :3097 - 38 objects / 618 field rows / 29 position carriers (person idx 4, company 4); headers 8/7, 0 POSITION | record_index.rs:1412 (is_hidden_system_field); record_index.rs:1423 (field_is_filterable); record_index.rs:1431 (field_is_sortable); side_panel.rs:348 (panel hide list) | src rust/parity/field-renderers/capture-2026-12-06 tree c7eceae9 (39f) + live-projection-2026-12-06.json sha 2601d118f5d6; unit 618/618 field-definition rows over 38/38 objects (ref then port) - metadata rows, not DOM rows; measured 2026-12-06T15:26:15Z |
| FR-2 | CLOSED | TS_VECTOR: 29==29 objects carry `searchVector` and it appears in no header and no picker on either plane, so the port's blank-cell branch is unreachable exactly as the reference's is - the same name test as FR-1. Direction: neither side ahead. | live :3001 - 29 TS_VECTOR fields; headers 8/7, 0 vector labels; picker 16/13 | live :3097 - 29 TS_VECTOR fields; headers 8/7, 0 vector labels; picker 16/13 (port chrome Customize fields) | record_index.rs:1412 (is_hidden_system_field); record_fields.rs:484 (blank-cell branch); side_panel.rs:348 (panel hide list) | src rust/parity/field-renderers/capture-2026-12-06 tree c7eceae9 (39f) + live-projection-2026-12-06.json sha 2601d118f5d6; unit 618/618 field-definition rows over 38/38 objects (ref then port) - metadata rows, not DOM rows; measured 2026-12-06T15:26:15Z |
| FR-3 | CEILING | The reference serves no object page that renders a NUMERIC cell: every NUMERIC-carrying object answers with 0 labelled headers and no add-column trigger, so its numeric cell contract (format, alignment, empty value) cannot be read without writing a viewField to the read-only host. The port does surface those columns - a renderer whose reference counterpart has never been observed - so the row is a CEILING with a DIRECTION, not a clean pass: port ahead by one unprovable surface. Measured on the tracked halves: NUMERIC fields ref agentChatThreads=4/agentTurns=4 port agentChatThreads=4/agentTurns=4 (field-list set-diff 0); reference /objects/agentTurns headerCells=0 triggerCount=0 menu={"skipped": "no-trigger"}; port headerCells=5 picker offers 4 NUMERIC rows: Cache Creation Tokens, Cache Read Tokens, Input Credits, Output Credits | NUMERIC fields 8 (agentChatThreads 4, agentTurns 4); grid headers 0, add-column trigger 0 | NUMERIC fields 8; grid headers 5, picker rows 18 of which 4 NUMERIC (Cache Creation Tokens, Cache Read Tokens, Input Credits, Output Credits) | record_fields.rs:484 (blank-cell branch) | NUMERIC 8==8; picker NUMERIC offers ref=0 port=4 |
| FR-4 | CEILING | Neither plane holds a single RATING field, so the reference's star track - scale, order, clamping, empty value - is unobservable under the read-only rule. The port hardcodes the scale: `RATING_MAX = 5` with `filled` clamped by `min(RATING_MAX)`, and `Field.settings` is an opaque JSON scalar with no `FieldSettings` GraphQL type on either plane (reference introspection answers `__type: None`), so a reference scale other than 5 would be invisible to every instrument in the fleet. Direction: neither side is ahead - the row is blocked on a fixture the reference cannot be asked for. | enum 25 FieldMetadataType values incl. RATING; 0 RATING fields in the field census; FieldSettings type None | enum 25 values incl. RATING (set-diff ([], [])); 0 RATING fields; dedicated renderer | record_fields.rs:476 (star track); record_fields.rs:414 (RATING_MAX) | 0==0 RATING fields; enum 25==25 |
| FR-5 | OPEN | Carriage of this tier, measured on the revision the fold publishes into. The recognition side landed: FR is in the checker id pattern (yes), in `ledger-open-rows.py` (yes), in `objective-audit.py` (yes), and the supervisor declares the splice spec that copies this whole file into the published block [    "field-renderers-rows": "rust/parity/field-renderers/ledger-rows.md",]. 2 clauses are unmet. (1) the batch's family loop has no FR emit-rows spec, so these rows are not re-derived per batch (10 specs: KS,MO,PR,FO,UI,DB,WF,AI,AB,CC); (2) the batch grammar-checks one rows file only [ROW_DIR=rust/parity/coverage-census-2026-12-05], which is not rust/parity/field-renderers; So the 5 rows are recognised by the tools but unscored by the published ledger until the next batch splices them, and nothing re-measures them in the meantime. The row closes when the published file carries exactly this region's rows, counted from the published file, not on a claim that the wiring exists. | 5 FR lines in the published ledger on origin/main; batch family loop carries 10 specs at lines [206, 207, 208, 209, 210] with FR absent | 6 FR rows in this region; emitter present; 2 unmet carriage clauses | check-ledger-grammar.py:37 (checker id pattern); supervisor-v11.sh:38 (fr splice spec); measure-batch-ledger.sh:89 (batch ROW_DIR) | published=5 region=6 clauses=2 |
| FR-6 | CEILING | The port's hide is a NAME test over 3 literals (id, searchVector, position); the reference reaches the same empty column by omitting the field per view. For a custom field taking one of those names the rules disagree - the port hides it, the reference offers it. Creating a field writes to the read-only reference, so this row names the mechanism and stops at a ceiling rather than claiming FR-1/FR-2 covered it. | live :3001 - id/searchVector/position carried by 38/29/29 of 38 objects; none of the three appears as a card header | live :3097 - id/searchVector/position carried by 38/29/29 of 38 objects; all three removed before the type check | record_index.rs:1410 (HIDDEN_SYSTEM_FIELD_NAMES); record_index.rs:1412 (is_hidden_system_field) | src rust/parity/field-renderers/capture-2026-12-06 tree c7eceae9 (39f) + live-projection-2026-12-06.json sha 2601d118f5d6; unit 618/618 field-definition rows over 38/38 objects (ref then port) - metadata rows, not DOM rows; measured 2026-12-06T15:26:15Z |
<!-- END census-fr-rows -->

## Not filed (leads for the coordinator)

- `companies` header widths: the port renders 150/32/32/210/150/32/32 px against its own stored
  `viewField.size` of 180/150/150/150/150/150/150 (measured 11:06:43Z, no picker interaction, 12 s settle),
  while the reference renders 180/104/150/150/150/170/170 from stored 180/100/150/150/150/170/170. That is a
  column-width/`size`-honouring question owned by the UI-parity/column-drag tier, not a cell renderer, so it is
  reported rather than filed as an FR row. Capture:
  [`capture-2026-12-06/geo-only/port/companies/addcol.json`](capture-2026-12-06/geo-only/port/companies/addcol.json).
- People header geometry matched exactly (210/150 for all 8 labelled columns, both sides), so the width
  question is specific to the companies view — it may be a per-view fixture difference; nobody has proven it.
- Add-column picker grouping, measured but not filed here because it is a menu-shape question rather than a cell
  renderer: the reference groups its field list into `groupCount=2` and the port into `groupCount=1`, on both
  routes (people 16 offers, companies 13, equal counts). The port also renders `Customize fields` as a menu ROW
  while the reference carries it only as footer text — so raw `menu.rowCount` is 17/14 vs 16/13. Stamps:
  reference 11:04:31Z and 11:04:57Z, port 11:05:23Z and 11:05:48Z. Owner ruling needed: FR (this file) or the
  record-grid/UI tier.
