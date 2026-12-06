# Field-renderer parity — measured ledger rows

Lane: `feature/field-renderers` (measurement census; this lane edits no `.rs`/`.css`).

The enumeration and the port renderer inventory live in
[`INVENTORY.md`](INVENTORY.md) — 25 declared field types, 22 instantiated in the reference, and which
types the port renders. This file only carries rows with two-sided measured numbers.

Instruments:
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

Phase 1 (source + enum inventory) and the NUMERIC/RATING/POSITION/TS_VECTOR two-sided census are done. The
captures for these rows are under `/tmp/fr2/` (`ref-rows.json`, `port-rows.json`, `addcol2/<side>/<route>/`,
`agent/<side>/<route>/`); the reference half was taken with the lane's own minted token
(`/tmp/ref-token-renderers.json`, minted 10:48:35Z and 10:56Z) and the reference DOM session signed in as the
pre-existing parity account from `/tmp/nudge-ref-creds.json` — no field, view, row or DDL was written to it, and
its row census is stamped below.

Two readings were withdrawn before becoming rows: the picker's 0-match on a typed term is not an absence until a
term that EXISTS on that object is shown to match (first control used `city`/`address`, which the reference's
`people` object does not have at all — 27 fields, none named city), and the port's `companies` grid rendering 0
rows is fixture state (`workspace_ajbkmkagmxj052jomi94lyp1p."company"` = 0 rows at 11:15:22Z, reference = 10 at
10:52:48Z), not a renderer divergence.

<!-- BEGIN census-fr-rows -->
| id | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| FR-1 | CLOSED | No measurable divergence on the surfaced grid: neither UI offers a `position` column, so the port's empty-cell branch and its name-based hide list produce the same DOM. Mechanisms differ — the port hides by `is_system` + field name, the reference simply never surfaces the field — and that only diverges if a non-POSITION field is named `position`. The record-form gate excludes POSITION too, so no editor row can open for it on either side | `people` 27 fields = 8 shown + 16 picker-offered + exactly {id, position, searchVector} unsurfaced (11:04:31Z); `companies` 23 = 7 + 13 + same three (11:04:57Z); 0 `viewField` rows of type POSITION anywhere in the reference DB (11:09:06Z); 1821 POSITION fields exist, 0 displayed | identical sets: `people` 8 + 16 + {id, position, searchVector} (11:05:23Z), `companies` 7 + 13 + same three (11:05:48Z); 0 viewFields of type POSITION in `nudge_ui_parity` (11:09:06Z); row drag handles present on both (4 on people, both sides) | `rust/crates/front-app/src/record_index.rs:1389` (HIDDEN_SYSTEM_FIELD_NAMES) and `:1690` (empty cell); form gate `rust/crates/front-core/src/record_fields.rs:646-671` | offerable labels 16==16 and 13==13; unsurfaced 3==3 |
| FR-2 | CLOSED | No measurable divergence: `searchVector` is absent from both the displayed headers and the picker on both sides, so the port's TS_VECTOR empty-cell branch is unreachable in the grid exactly as the reference's is. The port hides it by name (a `searchVector` custom field would be hidden on the port and not on the reference) — unobservable on the reference because creating a field writes to it | `people` picker 16 rows contain no vector label (11:04:31Z); `companies` 13 rows likewise (11:04:57Z); 0 viewFields of type TS_VECTOR across all 67 workspaces, control-probed by re-running the same join for RELATION/TEXT/FULL_NAME which returned 2013/1731/129 (11:09:06Z); 1821 TS_VECTOR fields, 0 displayed | same absences (11:05:23Z, 11:05:48Z); `side_panel.rs:317-325` additionally hides TS_VECTOR from the record panel, which the reference half cannot confirm because the panel never populated (`[data-side-panel]` text length 0, 11:04:31Z) | `rust/crates/front-app/src/record_index.rs:1389` and `:1690`; `rust/crates/front-app/src/side_panel.rs:317-325` | 29 TS_VECTOR fields each side, 0 surfaced; picker sets equal |
| FR-3 | CEILING | The reference's NUMERIC cell contract cannot be read under the read-only rule: the reference serves no object page containing a NUMERIC field, and putting one on screen means creating a viewField (a write). Meanwhile the port renders NUMERIC as an empty text cell unconditionally, so the moment a NUMERIC column exists on either side the port shows nothing — a divergence by construction that no current instrument can score | `/objects/agentChatThreads` and `/objects/agentTurns` render 0 labelled headers, 0 grid rows and no add-column trigger (11:10:57Z, 11:12:02Z); 8 NUMERIC fields (4 on agentChatThreads, 4 on agentTurns) all `isSystem=true isUIEditable=false nullable=false defaultValue='0'` (10:48:35Z); 0 viewFields of type NUMERIC in the whole reference DB; the 10 NUMBER viewFields that do exist belong to workspace 00162a10 (11:09:13Z), not the session's | same 8 NUMERIC fields with identical attributes (0 set-diff, 0 attribute-diff at 10:50:35Z); `/objects/agentTurns` DOES serve a grid (5 header cells, 1 labelled header) and its picker offers `Input Credits` + `Output Credits` (11:13:26Z), so the port surfaces NUMERIC where the reference has no route to surface it; 0 agentTurn rows in DOM so no value renders | `rust/crates/front-core/src/record_fields.rs:482-487` (`CellContent::Text(String::new())`) and `rust/crates/front-app/src/record_index.rs:1690` | 8 NUMERIC fields == 8; 0 viewFields == 0; port picker 2 NUMERIC labels vs reference 0 (no route) |
| FR-4 | CEILING | The reference has no RATING field to render, so its star track — scale, order, clamping, empty value — is unobservable without writing to the read-only host. The port hardcodes a 5-star track and clamps to it, and `Field.settings` is an opaque JSON scalar on both planes, so a reference scale other than 5 would be invisible to every instrument in the fleet | `FieldMetadataType` declares RATING (25 enum values, 10:48:35Z) but `core."fieldMetadata"` holds **0** rows of type RATING across all 67 workspaces (11:03:22Z); no `FieldSettings` GraphQL type exists — `Field.settings` is `JSON` (11:03:30Z); no view of any object registers a RATING viewField (11:09:06Z) | same 25 enum values (10:50:35Z), same 0 RATING fields in `nudge_ui_parity`; the port has a dedicated renderer: star track with `filled` clamped by `min(RATING_MAX)` and `total: RATING_MAX` | `rust/crates/front-app/src/record_index.rs:1686`; `rust/crates/front-core/src/record_fields.rs:475-480`; `RATING_MAX: usize = 5` at `rust/crates/front-core/src/record_fields.rs:414` | 0 RATING fields, 0 viewFields on both sides |
| FR-5 | OPEN | This tier is scored by nothing, so the four rows above print and vanish from the tally - the failure mode the ledger-grammar rule exists to catch. Measured with the instrument itself: main's `check-ledger-grammar.py` run against this file at 11:33:12Z reports `regions=1` with `inside_rows=0`, `bad_state=0`, `bad_cells=0`, `dups=0`, `LEDGER_GRAMMAR_DETAIL=clean` and `violations=0` for five rows it never examined, because a row whose first cell fails the id alternation is skipped in the region body and lines inside a region are excluded from the outside counter too. So a region of unrecognized ids reads **clean**, which is worse than reading bad. Three separate wirings are missing: (a) `FR` is absent from BOTH id alternations - the checker's and `ledger-open-rows.py`'s, which is the per-row list the completion audit is judged on; (b) no splice spec, so `fold.sh` never copies my region into the ledger; (c) the batch grammar-checks exactly one rows file (`ROW_DIR` default is the coverage-census dir) and mine is not it | n/a - a repo instrument fact, not a UI plane | n/a - a repo instrument fact, not a UI plane | `rust/tools/check-ledger-grammar.py:35` on origin/main (the id alternation, which lists FU, CC, UI, MO, PR, KS, FO, DB, AI, AB, A, WF but not FR; this branch tip's older copy is :30), `rust/tools/ledger-open-rows.py:18` (present on origin/main, absent at this tip), `rust/tools/batch/fold.sh:96-97` (the two splice specs), `rust/tools/measure-batch-ledger.sh:90` (`ROW_DIR`) and `:268` (the grammar call) | 5 rows in this region, 0 counted by either instrument, 0 spliced into `rust/UI_PARITY.md` |
<!-- END census-fr-rows -->

## Not filed (leads for the coordinator)

- `companies` header widths: the port renders 150/32/32/210/150/32/32 px against its own stored
  `viewField.size` of 180/150/150/150/150/150/150 (measured 11:06:43Z, no picker interaction, 12 s settle),
  while the reference renders 180/104/150/150/150/170/170 from stored 180/100/150/150/150/170/170. That is a
  column-width/`size`-honouring question owned by the UI-parity/column-drag tier, not a cell renderer, so it is
  reported rather than filed as an FR row. Capture: `/tmp/fr2/geo-only/port/companies/addcol.json`.
- People header geometry matched exactly (210/150 for all 8 labelled columns, both sides), so the width
  question is specific to the companies view — it may be a per-view fixture difference; nobody has proven it.
