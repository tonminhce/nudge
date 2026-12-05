# Field-renderer parity census — ledger rows

Lane: `feature/field-renderers` (measurement census; this lane edits no `.rs`/`.css`).
Instrument: [`rust/tools/field-renderer-parity.mjs`](../../tools/field-renderer-parity.mjs) (browser, two-sided),
[`rust/tools/field-renderer-parity-refmeta.py`](../../tools/field-renderer-parity-refmeta.py) (reference GraphQL metadata),
[`rust/tools/field-renderer-parity-typemap.py`](../../tools/field-renderer-parity-typemap.py) (type → object map),
[`rust/tools/field-renderer-parity-digest.py`](../../tools/field-renderer-parity-digest.py) (artifact reader).
Raw captures: `rust/parity/field-renderers/<TYPE>/` and `<route>/`.

## A. Field type enum, measured from the reference

Source: `POST http://127.0.0.1:3001/metadata`, query `{ __type(name:"FieldMetadataType") { kind enumValues { name } } }`.
`referenceMeasuredAt = 2026-12-05T18:30:31Z`. Verdict read from the payload, not the status: `http 200`,
`data.__type.enumValues` non-null, `errors` absent.

**25 declared names** (alphabetical, exactly as the reference returns them):

```
ACTOR  ADDRESS  ARRAY  BOOLEAN  CURRENCY  DATE  DATE_TIME  EMAILS  FILES  FULL_NAME
LINKS  MORPH_RELATION  MULTI_SELECT  NUMBER  NUMERIC  PHONES  POSITION  RATING
RAW_JSON  RELATION  RICH_TEXT  SELECT  TEXT  TS_VECTOR  UUID
```

Corroboration without a token: the shipped bundle's `FieldMetadataType.d.ts` inside the `twenty-ref`
container lists the same 25, and `select distinct type from core."fieldMetadata"` in `twenty_ref`
returns 22 of them.

**Instantiated surface** (same script, `objects(paging:{first:500})`, measuredAt 2026-12-05T18:30:31Z):
38 objects, `pageInfo.hasNextPage = false`, **22 distinct types** on active fields.
Declared but never instantiated anywhere in this reference instance: **`DATE`, `MULTI_SELECT`, `RATING`**.

Reference field-type counts in `core."fieldMetadata"` (all workspaces, measuredAt 2026-12-05T18:30Z):
ACTOR 3707, ADDRESS 65, ARRAY 65, BOOLEAN 715, CURRENCY 130, DATE_TIME 9428, EMAILS 130, FILES 260,
FULL_NAME 130, LINKS 260, MORPH_RELATION 2540, NUMBER 1170, NUMERIC 520, PHONES 65, POSITION 1821,
RAW_JSON 650, RELATION 7415, RICH_TEXT 195, SELECT 975, TEXT 5201, TS_VECTOR 1821, UUID 4096.

Where each type is reachable in the browser session (`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`):

| type | objects carrying it | on people/companies |
| --- | --- | --- |
| ACTOR | 30 objects | yes |
| ADDRESS | companies only | yes (companies) |
| ARRAY | agentChatThreads only | no |
| BOOLEAN | 8 objects (calendarEvents, messages, …) | no |
| CURRENCY | companies, opportunities | yes (companies) |
| DATE_TIME | 38 objects | yes |
| EMAILS | people, messageCampaigns | yes (people) |
| FILES | attachments, callRecordings, people | yes (people) |
| FULL_NAME | people, workspaceMembers | yes (people) |
| LINKS | calendarEvents, companies, people | yes |
| MORPH_RELATION | 7 `*Targets`/timeline objects | no |
| NUMBER | agentChatThreads, agentMessageParts, agentTurns, messageCampaigns, workspaceMembers | no |
| NUMERIC | agentChatThreads, agentTurns | no |
| PHONES | people only | yes |
| POSITION | 29 objects | yes |
| RAW_JSON | agentMessageParts, agentTurns, callRecordings, timelineActivities, workflowRuns | no |
| RELATION | 34 objects | yes |
| RICH_TEXT | callRecordings, notes, tasks | no |
| SELECT | 12 objects (tasks, opportunities, workspaceMembers, …) | no |
| TEXT | 30 objects | yes |
| TS_VECTOR | 29 objects | yes |
| UUID | 38 objects | yes |

Row census of the reference session workspace (`twenty_ref`, schema `workspace_17jjf9u2w16ju9hkk0noxopgi`,
censusAt 2026-12-05T18:31:04Z, 41 tables): only `company` = 10 rows, `person` = 1 row,
`workspaceMember` = 3 rows; every other table has 0 rows. So the reference renders cells for the
14 types above ("on people/companies = yes") and nothing else without a write to the read-only
reference.

## B. What the port has a renderer for

Source anchors, all read in this worktree at tip `f579f0e1`:

- cell text: [`record_fields.rs:326-346`](../../crates/front-core/src/record_fields.rs#L326-L346)
  — 13 named arms + `MORPH_RELATION => ""` + a default that returns the raw string or `value.to_string()`.
- cell shape: [`record_fields.rs:464-490`](../../crates/front-core/src/record_fields.rs#L464-L490)
  — ACTOR chip, label-identifier chip, RATING stars (`RATING_MAX = 5`), `NUMERIC|POSITION|TS_VECTOR` → empty.
- cell dispatch: [`record_index.rs:1685-1738`](../../crates/front-app/src/record_index.rs#L1685-L1738),
  empty cell at [`:1690`](../../crates/front-app/src/record_index.rs#L1690), reactive DATE_TIME at
  [`:1695-1702`](../../crates/front-app/src/record_index.rs#L1695-L1702).
- editor dispatch: [`record_field_editor.rs:31-105`](../../crates/front-app/src/record_field_editor.rs#L31-L105)
  — everything unmatched lands in `JsonFieldInput` (a `<textarea rows=4>`) at
  [`:102-104`](../../crates/front-app/src/record_field_editor.rs#L102-L104).
- form gate: [`record_fields.rs:646-671`](../../crates/front-core/src/record_fields.rs#L646-L671) —
  21 types; the 4 excluded are `NUMERIC`, `POSITION`, `RATING`, `TS_VECTOR`.

| # | type | port cell renderer | port editor control | verdict |
| --- | --- | --- | --- | --- |
| 1 | ACTOR | name-only text + chip/avatar | text input on `name` | has renderer |
| 2 | ADDRESS | `display_address` | 8 inputs (street1/2, city, state, country, postcode, lat, lng) | has renderer |
| 3 | ARRAY | default raw JSON | **none** → JSON textarea | no renderer |
| 4 | BOOLEAN | default `"true"`/`"false"` literal | checkbox in `label.record-field-checkbox` | partial (cell literal) |
| 5 | CURRENCY | `display_currency` | number input on `amountMicros`, label "Amount (micros)" | partial (micros exposed) |
| 6 | DATE | `display_date` | `<input type=date>` | has renderer, reference never instantiates it |
| 7 | DATE_TIME | `display_date_time`, re-renders on user change | `<input type=datetime-local>` | has renderer |
| 8 | EMAILS | `display_emails` | **one** email input (`primaryEmail`) | partial (no additional emails) |
| 9 | FILES | `display_files` | `FileFieldEditor` (wasm-gated) | has renderer |
| 10 | FULL_NAME | `display_full_name` | 2 inputs (firstName, lastName) | partial (no middle/prefix/suffix) |
| 11 | LINKS | `display_links` | 2 inputs (label, url) | partial (no secondary links) |
| 12 | MORPH_RELATION | `String::new()` — always blank | **none** → JSON textarea | no renderer |
| 13 | MULTI_SELECT | default raw JSON array | **none** → JSON textarea | no renderer, reference never instantiates it |
| 14 | NUMBER | default raw | number input, `step=any` | partial (cell raw) |
| 15 | NUMERIC | empty cell | **none** → JSON textarea; outside the form gate | no renderer |
| 16 | PHONES | `display_phones` | **one** tel input (`primaryPhoneNumber`) | partial |
| 17 | POSITION | empty cell | **none** → JSON textarea; outside the form gate | no renderer |
| 18 | RATING | star row | **none** → JSON textarea; outside the form gate | cell only, reference never instantiates it |
| 19 | RAW_JSON | default `value.to_string()` | JSON textarea | by-design fallback |
| 20 | RELATION | `display_many_to_one` | `<select>` **only when** `relationType == MANY_TO_ONE` | partial (ONE_TO_MANY → JSON textarea) |
| 21 | RICH_TEXT | default raw string | **none** → JSON textarea | no renderer |
| 22 | SELECT | `display_select` | `<select class="record-sort">` + "None" | has renderer |
| 23 | TEXT | default raw string | text input | has renderer |
| 24 | TS_VECTOR | empty cell | **none** → JSON textarea; outside the form gate | no renderer |
| 25 | UUID | default raw string | text input | has renderer |

Counts: 7 types with a complete renderer (ACTOR, ADDRESS, DATE, DATE_TIME, FILES, SELECT, TEXT, UUID = 8
counting DATE), 7 partial, 8 with no dedicated renderer (ARRAY, MORPH_RELATION, MULTI_SELECT, NUMERIC,
POSITION, RATING, RICH_TEXT, TS_VECTOR).

## C. Ledger rows

<!-- rows are appended below from the two-sided captures; each row states the port file:line and the
     measured numbers on both sides -->
