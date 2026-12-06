# Field-renderer inventory — phase 1 (no build, no server, HTTP + source only)

Lane `feature/field-renderers`. This file is the "what must be measured" ledger: it says what the
reference declares, what the reference actually instantiates, and what the port renders.
Phase 2 (two-sided DOM capture) fills the per-type verdicts in
[`ledger-rows.md`](ledger-rows.md). No `.rs`/`.css` file was touched by this lane.

- Phase 1 measured at: 2026-12-05T18:30:31Z (reference GraphQL), 2026-12-05T18:31:04Z (reference row census), source read at tip `f579f0e1`.
- Reference endpoint: `http://127.0.0.1:3001/metadata`, container `twenty-ref`, database `twenty_ref` (read-only).
- Port endpoint for phase 2: `http://127.0.0.1:3076` (not 3040), database `nudge_ui_parity`, shared Redis `infra-redis-1`.
- One root field per GraphQL request: the port's `/metadata` parser rejects multi-root selections, so the
  enum and the object list are separate queries (see `rust/tools/field-renderer-parity-refmeta.py`).
- Auth verdict rule: GraphQL answers HTTP 200 with an `errors[]` array when the reference token is dead,
  so every read below is judged from `data` being non-null plus `errors` absent, never from the status.

## 1. The enum, read from the reference

`{ __type(name:"FieldMetadataType") { kind enumValues { name } } }` → **25 values**:

| | | | | |
| --- | --- | --- | --- | --- |
| ACTOR | ADDRESS | ARRAY | BOOLEAN | CURRENCY |
| DATE | DATE_TIME | EMAILS | FILES | FULL_NAME |
| LINKS | MORPH_RELATION | MULTI_SELECT | NUMBER | NUMERIC |
| PHONES | POSITION | RATING | RAW_JSON | RELATION |
| RICH_TEXT | SELECT | TEXT | TS_VECTOR | UUID |

Token-free cross-checks: `FieldMetadataType.d.ts` shipped inside the `twenty-ref` image lists the same
25, and `select distinct type from core."fieldMetadata"` in `twenty_ref` returns 22 of them.

`{ objects(paging:{first:500}) { pageInfo { hasNextPage } edges { node { nameSingular namePlural
fieldsList { name label type isActive } } } } }` → 38 objects, `hasNextPage=false`,
**22 types actually instantiated**. Declared but never used by any field in this instance:
**`DATE`, `MULTI_SELECT`, `RATING`**.

Trap recorded: without `paging:{first:500}` the connection returns 10 objects and the count reads 16
types, which under-reports the surface.

### Where each type is reachable, and where rows exist

Objects carrying each type (from the same capture; `rust/tools/field-renderer-parity-typemap.py`):

| type | objects | reachable in the signed-in workspace |
| --- | --- | --- |
| ACTOR | 30 objects | people, companies |
| ADDRESS | companies only | companies |
| ARRAY | agentChatThreads only | object has 0 rows |
| BOOLEAN | 8 objects (calendarEvents, messages, …) | all 0 rows |
| CURRENCY | companies, opportunities | companies |
| DATE_TIME | 38 objects | people, companies |
| EMAILS | people, messageCampaigns | people |
| FILES | attachments, callRecordings, people | people |
| FULL_NAME | people, workspaceMembers | people |
| LINKS | calendarEvents, companies, people | people, companies |
| MORPH_RELATION | 7 `*Targets`/timeline objects | all 0 rows |
| NUMBER | agentChatThreads, agentMessageParts, agentTurns, messageCampaigns, workspaceMembers | workspaceMember has 3 rows |
| NUMERIC | agentChatThreads, agentTurns | all 0 rows |
| PHONES | people only | people |
| POSITION | 29 objects | people, companies |
| RAW_JSON | agentMessageParts, agentTurns, callRecordings, timelineActivities, workflowRuns | all 0 rows |
| RELATION | 34 objects | people, companies |
| RICH_TEXT | callRecordings, notes, tasks | all 0 rows |
| SELECT | 12 objects (tasks, opportunities, workspaceMembers, …) | workspaceMember has 3 rows |
| TEXT | 30 objects | people, companies |
| TS_VECTOR | 29 objects | people, companies |
| UUID | 38 objects | people, companies |

Row census of the workspace the reference browser session signs into
(`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, schema `workspace_17jjf9u2w16ju9hkk0noxopgi`,
41 tables, censusAt 2026-12-05T18:31:04Z): `company` 10, `person` 1, `workspaceMember` 3,
`accessGroupState` 1, `_probe` 1, **every other table 0 rows**.

Consequence, and it is a measurement ceiling rather than a divergence: the reference cell facet is
live-measurable for the 14 types present on people/companies
(ACTOR, ADDRESS, CURRENCY, DATE_TIME, EMAILS, FILES, FULL_NAME, LINKS, PHONES, POSITION, RELATION,
TEXT, TS_VECTOR, UUID) plus NUMBER/SELECT through `workspaceMember`;
ARRAY, BOOLEAN, MORPH_RELATION, NUMERIC, RAW_JSON, RICH_TEXT need a write to the read-only reference,
and DATE, MULTI_SELECT, RATING exist on no object at all. Edge cases that need a specific stored value
(long truncated text, negative number, invalid date, multi-value select, unloaded relation) are only
reachable on the port side, because seeding them on the reference is a mutation.

## 2. Port renderer inventory (source, with file:line)

Three independent layers decide what a field type looks like, and they do not agree with each other:

| layer | site | types named |
| --- | --- | --- |
| cell text | [`record_fields.rs:326-346`](../../crates/front-core/src/record_fields.rs#L326-L346) | 13 arms (FULL_NAME, EMAILS, LINKS, PHONES, ADDRESS, CURRENCY, ACTOR, FILES, SELECT, RELATION, MORPH_RELATION→`""`, DATE_TIME, DATE) + default raw |
| cell shape | [`record_fields.rs:445-490`](../../crates/front-core/src/record_fields.rs#L445-L490) | ACTOR chip `:445`, RATING stars `:478` (`RATING_MAX = 5` at `:414`), NUMERIC/POSITION/TS_VECTOR → empty `:484` |
| cell dispatch | [`record_index.rs:1685-1738`](../../crates/front-app/src/record_index.rs#L1685-L1738) | RATING `:1686`, NUMERIC/POSITION/TS_VECTOR `:1690`, DATE_TIME timezone-reactive `:1695-1702` |
| editor control | [`record_field_editor.rs:31-105`](../../crates/front-app/src/record_field_editor.rs#L31-L105) | 15 arms covering 16 types; everything else → `JsonFieldInput` textarea `:102-104` |
| form gate | [`record_fields.rs:647-671`](../../crates/front-core/src/record_fields.rs#L647-L671) | 21 types; excludes NUMERIC, POSITION, RATING, TS_VECTOR |
| edit gate | [`record_fields.rs:508-521`](../../crates/front-core/src/record_fields.rs#L508-L521) | `editable_fields` also drops system fields, `id`, and any relation that is not MANY_TO_ONE |
| default value | [`record_fields.rs:523-590`](../../crates/front-core/src/record_fields.rs#L523-L590) | per-type create-defaults (BOOLEAN→`true` at `:534`) |
| query projection | [`projection.rs:197-217`](../../crates/front-core/src/projection.rs#L197-L217) | subfield lists for FULL_NAME, LINKS, EMAILS, PHONES, ADDRESS, CURRENCY, ACTOR |
| filter ops | [`record_filters.rs:104-109`](../../crates/front-app/src/record_filters.rs#L104-L109) + [`record_index.rs:1348-1370`](../../crates/front-app/src/record_index.rs#L1348-L1370) | `FILTERABLE_FIELD_TYPES: [&str; 21]` includes `VARCHAR`, which the reference enum does not declare |
| sort | [`record_index.rs:1372-1387`](../../crates/front-app/src/record_index.rs#L1372-L1387) | `SORTABLE_FIELD_TYPES: [&str; 14]` |
| record-merge | [`record_merge.rs:360-364`](../../crates/front-app/src/record_merge.rs#L360-L364) | only RELATION/MORPH_RELATION treated specially |
| fields widget | [`side_panel.rs:317-325`](../../crates/front-app/src/side_panel.rs#L317-L325) | hides `AVATAR`, TS_VECTOR, POSITION — `AVATAR` is not a reference enum member |

Per type, what the port does:

| type | cell | editor | state |
| --- | --- | --- | --- |
| ACTOR | name text, chip + avatar | text input on `name` | dedicated |
| ADDRESS | joined address | 8 inputs | dedicated |
| ARRAY | raw JSON text | JSON textarea | **no renderer** |
| BOOLEAN | `"true"`/`"false"` literal | checkbox | dedicated editor, raw cell |
| CURRENCY | `display_currency` | number input on `amountMicros`, label "Amount (micros)" | dedicated editor, micros surfaced to the user |
| DATE | `display_date` | `<input type=date>` | dedicated, reference never instantiates |
| DATE_TIME | `display_date_time` | `<input type=datetime-local>` | dedicated |
| EMAILS | `display_emails` | one email input (`primaryEmail`) | partial: no additional-emails control |
| FILES | `display_files` | `FileFieldEditor`, wasm-gated only | dedicated |
| FULL_NAME | `display_full_name` | 2 inputs (firstName, lastName) | partial: no middle/prefix/suffix |
| LINKS | `display_links` | 2 inputs (label, url) | partial: no secondary links |
| MORPH_RELATION | always `""` | JSON textarea | **no renderer** |
| MULTI_SELECT | raw JSON array | JSON textarea | **no renderer**, reference never instantiates |
| NUMBER | raw value | number input, `step=any` | dedicated editor, raw cell |
| NUMERIC | empty cell | JSON textarea, outside form gate | **no renderer** |
| PHONES | `display_phones` | one tel input | partial: no additional phones |
| POSITION | empty cell | JSON textarea, outside form gate | **no renderer** |
| RATING | star row | JSON textarea, outside form gate | cell only, reference never instantiates |
| RAW_JSON | raw JSON text | JSON textarea | intended fallback |
| RELATION | `display_many_to_one` | `<select>` only when `relationType == MANY_TO_ONE` | partial: ONE_TO_MANY → JSON textarea |
| RICH_TEXT | raw string | JSON textarea | **no renderer** |
| SELECT | option label | `<select class="record-sort">` + "None" | dedicated, no MULTI_SELECT equivalent |
| TEXT | raw string | text input | dedicated |
| TS_VECTOR | empty cell | JSON textarea, outside form gate | **no renderer** |
| UUID | raw string | text input | dedicated |

Headline counts for the ledger gap: **25** enum values, **22** instantiated in the reference,
**16** types with a dedicated editor control, **13** types with a dedicated cell formatter,
**9** types that fall through to the JSON textarea (ARRAY, MORPH_RELATION, MULTI_SELECT, NUMERIC,
POSITION, RATING, RAW_JSON, RICH_TEXT, TS_VECTOR), **3** of which the reference never instantiates
(DATE, MULTI_SELECT, RATING) and **4** of which are deliberately not editable (NUMERIC, POSITION,
RATING, TS_VECTOR). The published ledger carries one `SELECT` row and one `RATING` row, so 23 of the 25
declared types have no reconciliation entry at all.

## 3. Phase 2 capture plan (what each row needs)

For each of the 25 types, three facets, both sides, one uncut selector per facet:

1. **Cell in list**: element under the resolved cell selector, rendered text, computed style for the 19
   props in `STYLE_PROPS`, truncation (`scrollWidth > clientWidth + 1`).
2. **Editor**: what mounts after a trusted click on the cell — control tag/type, placeholder, option
   count for selects, and the container that hosts it (the reference mounts its editor outside the
   display cell, so the instrument walks up from `document.activeElement`).
3. **Edge cases**: empty/null, long value, negative number, invalid date, multi-value select, unloaded
   relation. On the reference these are only measurable where the seeded row already holds the value
   (1 person, 10 companies, 3 workspace members); on the port they are seedable in `nudge_ui_parity`.

Instrument state at the end of phase 1:
- header↔cell alignment is now label-based (the drag and checkbox columns carry no text, so a positional
  join shifted every cell by two columns and mislabelled every type).
- the click pass records `openedVia: click|dblclick|none` plus a bounded settle wait, so a read-only cell
  and an unmounted editor are different verdicts.
- panel capture no longer trusts `[data-side-panel]`: the reference keeps that container mounted with only
  the record label inside, so the record-detail host is found structurally (tightest ancestor holding the
  record text plus ≥4 editable controls) across three routes — row click, `?panel=/object/<singular>/<id>`,
  `/object/<singular>/<id>`.
- captures are stamped per half (`measuredAt` in every artifact) because the reference token TTL is ~30 min
  and the two halves of a pair are not atomic.

## 4. Proposal: make this layer a scored number

No self-fix — this is the shape the coordinator asked for. The census above is 25 rows of prose; the
instrument can score it instead.

1. The enum is the denominator: `{ __type(name:"FieldMetadataType") { enumValues { name } } }` on the
   reference `/metadata` (25 today). The differ already speaks GraphQL, so add a `field-types` probe that
   stores both sides' enum sets and emits `fieldTypeEnum: 25==25` as one row per name rather than one row
   per type-family mention.
2. Each field type then contributes scored facets, not paragraphs: `cellText`, `editorControl`,
   `edgeCases`. A type is reconciled only when all three have a capture with a two-sided `measuredAt`.
   Today's equivalent state: 25 types, 2 facet rows in the ledger, so the coverage number would be 2/75.
3. Store the inventory in the same generated-block form as `api-surface-diff`, i.e. one marker pair per
   block in `rust/UI_PARITY.md` fed by `rust/tools/field-renderer-parity.mjs --format ledger`, so a type
   that gains a renderer changes the number without anyone editing prose.
4. Separate `DIVERGENCE` from `UNREACHABLE` in the instrument output. The reference cannot render a type
   it has no field for and cannot hold an edge-case value without a write; those rows are ceilings with a
   reason string (row census above), not open items. Without that split the coverage score can never
   reach 100% and a red number stops meaning anything.
5. Anchor the assertions on rendered text and control identity, never on attribute order (the port's
   `to_html()` emits `class` last) and never on the presence of an attribute (an empty `attr=""` is dropped
   by the DOM serializer on one side only).

## 5. Phase 2 measured (2026-12-06, two-sided DOM)

Raw artifacts are committed under [`capture-2026-12-06/`](capture-2026-12-06) (39 files, 2.7 MB, JSON +
PNG, each with its own `measuredAt`). The verdicts are the FR rows in
[`ledger-rows.md`](ledger-rows.md): FR-1 POSITION CLOSED, FR-2 TS_VECTOR CLOSED, FR-3 NUMERIC CEILING,
FR-4 RATING CEILING, FR-5 OPEN (the tier is unscored).

What the browser pass actually established, beyond the source inventory:

- **Surfacing arithmetic, not cell bytes, is what closes these rows.** On the reference `people` grid at
  11:04:31Z the union of displayed headers and add-column picker offers accounts for 24 of 27 fields, and
  the residual is exactly `id`, `position`, `searchVector`; the port at 11:05:23Z produces the same 8 shown
  + 16 offered + same three unsurfaced. `companies`: 7 + 13 + the same three on both sides. That identity is
  the measurement — the `position`/TS_VECTOR cell branches are dead code on both sides because nothing
  surfaces those types.
- **Two independent confirmations that no `viewField` of these types exists anywhere**: the DB join across
  all 67 reference workspaces returns 0 POSITION and 0 TS_VECTOR viewFields (11:09:06Z), control-probed by
  re-running the same join for RELATION/TEXT/FULL_NAME → 2013/1731/129; and the metadata census says 1821
  POSITION and 29 TS_VECTOR fields exist with 0 displayed. A 0 with no control is not a measurement.
- **The reference serves no route that renders NUMERIC** (11:10:57Z, 11:12:02Z: `/objects/agentChatThreads`
  and `/objects/agentTurns` return 0 labelled headers, 0 grid rows, no add-column trigger), while the port
  does serve `/objects/agentTurns` with `Input Credits`/`Output Credits` in its picker (11:13:26Z). So the
  port surfaces a type the reference has no route to surface — recorded as a ceiling, because the reference
  half would take a `viewField` write.
- **Row drag geometry is two-sided and equal**: 4 row drag handles on `people`, both sides. Header geometry
  on `people` matched column-for-column (210/150 px for all 8 labelled columns).

Traps found while doing it, in the order they cost me a reading:

1. `core."objectMetadata".namePlural` values are lowercase-first (`people`, `companies`,
   `agentChatThreads`). A `WHERE "namePlural" = 'People'` filter returns 0 rows and looks like absence.
2. A dead token yields HTTP 200 with `errors:[{message:"Token invalid.",code:"UNAUTHENTICATED"}]` and a
   well-formed artifact over an empty read. The port plane hit this mid-pass (the server had restarted with
   a new signing key); verdicts come from `data` plus the absence of `errors`.
3. A picker 0-match is not an absence. `city`/`address` returned 0 matches on the reference `people` object
   because that object has no such field (27 fields, none named city) — the instrument was right and the
   control was wrong. Fixed by set arithmetic instead of term matching.
4. `optionCount=0` with non-empty `rootText` was instrument blindness: the reference rows are
   `button._root_*` inside `[role="group"]`, which the generic row selector missed. A scroller height of
   550 against a 176 client height, then no new rows after a scroll-merge, is how the 16-row list was shown
   complete rather than clipped.
5. Two readings were withdrawn before they became rows: the ref-vs-port picker 16-vs-17 delta (a
   `Customize fields` footer scoping artifact) and the port `companies` grid rendering 0 rows (fixture state:
   the port workspace has 0 company rows, the reference has 10).
6. The reference DOM session signed in as the pre-existing parity account from `/tmp/nudge-ref-creds.json`;
   no field, view, row or DDL was written. The row census is stamped in the status section of
   `ledger-rows.md`, and the picker was opened and typed in but never clicked, so `labelledAfter` stayed 8/7.
7. Creating a NUMERIC or RATING column on the port to make its half observable would be a DDL write into
   `nudge_ui_parity`, which other lanes and a canonical gate are using. That is why FR-3/FR-4 are ceilings
   with a named reason rather than rows closed against a fixture only one side can see.

