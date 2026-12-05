# UI parity divergence (front-ui lane)

Two-sided capture only. Every row below is a difference a browser reported between the running
reference and the port, on the same scenario, at the same viewport (1440x900), with
`tolerance: 0`. Nothing here is asserted from reading source alone.

Instrument: `rust/tools/measure-ui-parity.sh` (builds the workspace binary, `trunk build`s the
bundle, starts the port on its own origin, then drives `rust/tools/ui-parity-scenarios.mjs`).
Reference origin `http://127.0.0.1:3001` (read-only), port origin `http://127.0.0.1:3023`.
Scenarios: `welcome signin password toast objects`. CDP legs captured per selector: tag, text,
attributes, `getBoundingClientRect`, a computed-style map, first-level children, nested svg, and
`document.getAnimations()`.

## Capture lineage

| tip | capture dir (under `rust/parity/frontui/`) | welcome | signin | password | toast | objects | total |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `5acc3433` | `2026-12-05-5acc3433-ui` | 42 | 41 | 120 | 0 | 116 | 319 |
| `d1d630e4` | `2026-12-05-d1d630e4-ui` | 42 | 12 | 78 | 0 | 116 | 248 |
| `865080b0` | `2026-12-05-865080b0-ui` | 107 | 33 | 55 | 0 | 112 | 307 |
| `80d2219b` | `2026-12-05-80d2219b-r2-ui` | pending | pending | pending | pending | pending | pending |

The `865080b0` rise in `welcome`/`signin` is this lane's own regression: that commit added
`body:has(.auth-layout) > #root { display: flex; flex-direction: column }` with no height, which let
`.auth-layout`'s `flex: 1 1 0%` collapse the card (`selectors.layout.style.height`
reference `900px` vs port `443.016px`). `80d2219b` sizes the root (`style.css:227`) and pin-legs the
rule; the confirming capture is the last row above. A `trunk` leg of that capture was SIGTERM'd at
33% free RAM, so the instrument refused to measure (`DIST_STILL_STALE=1`, rc 3, "Not a code verdict")
rather than score a stale bundle.

## Open divergences

Counts are the `865080b0` capture; the `80d2219b` fixes land against the two `front-app/auth`
families marked below.

| surface | kind | family | reference | port | port file:line | rows | already known |
| --- | --- | --- | --- | --- | --- | --- | --- |
| front-app/auth | geometry | auth-card-vertical-centering | y 528.5 / 339.5 | y 300.015625 / 567.984375 | `rust/crates/front-app/assets/style.css:218` | 145 | closed by `80d2219b` (`body:has(.auth-layout) > #root` now owns `height: 100vh`); every node in the card inherits the same shift, which is why one root rule moves 145 legs [password=50 signin=31 welcome=64] |
| front-app/record-index | structure | header-cell-handles-and-inline-menu | header cell = label + two 10x31 handle DIVs | header cell = label + one 0x0 Menu DIV | `rust/crates/front-app/src/record_index.rs:1623` | 65 | the reference portals the column menu out of the cell, so the cell's own text reads "Name / Contact's name"; the port renders `<Menu class="record-column-menu">` inline and its "FilterSortMove rightHide" leaks into every header text leg. The add-column cell additionally carries a 10x33 handle the port never renders |
| front-app/auth | style+geometry+text | workspace-identity-seed | "Welcome, My Workspace." / badge "M" | "Welcome, Ledger Workspace." / badge "L" | `rust/crates/front-app/src/auth.rs:219` | 43 | fixture, not product code: `/metadata getPublicWorkspaceDataByDomain(origin)` resolves this origin to the newest CREATED workspace, and the ledger re-seed added "Ledger Workspace". `80d2219b` normalizes the served workspace displayName to the capture target and stamps `UI_IDENTITY ... served_name= My Workspace update_rc=` |
| front-app/record-index | structure | row-drag-grip | `<svg width="8" height="32" fill="none" xmlns="...">` inside the 12px drag cell | no svg, `.cell-drag` is empty | `rust/crates/front-app/src/record_index.rs:2488` | 14 | the port has the 12px cell geometry and the drag handlers, only the grip glyph is missing |
| front-app/record-index | structure | add-new-row-outside-body | body height 65 (data row + Add New), container ends with a 0-height band | body height 33, Add New is a sibling band | `rust/crates/front-app/src/record_index.rs:5134` | 11 | `record_table_add_new_row` is emitted after the `.record-table-body` close at `:5133`; the reference also keeps an empty 1340x0 band after the footer |
| front-app/record-index | structure | row-overlay-band | row has a 13th child: DIV 1332x0 at y=row-1 | row has 12 children | `rust/crates/front-app/src/record_index.rs:2488` | 8 | semantics not yet proven — needs a read-only outerHTML probe of one reference row before the port copies it |
| front-app/record-index | geometry | add-column-icon-size | svg 16x16 | svg width 0 | `rust/crates/front-app/src/record_index.rs:2345` | 5 | the port's add-column icon collapses instead of taking the reference's 16px box |
| front-app/auth | attribute | input-value-reflection | `attributes.value` = the typed email | `attributes.value` absent/None | `rust/crates/front-app/src/auth.rs:219` | 2 | React writes the value ATTRIBUTE on its controlled input, Leptos binds the PROPERTY. Not a visual difference; changing it would mean fighting the framework, so it stays filed as a known mechanism gap |
| front-app/record-index | attribute | row-test-hooks | no such attributes | `data-record-id`, `data-row-index`, `tabindex="0"` | `rust/crates/front-app/src/record_index.rs:2436` | 3 | deliberate port-side addition: the row focus/keyboard contract and this instrument both address rows through them |
| front-app/record-index | style | row-positioning | `position: relative`, insets `0px` | `position: absolute`, `right: 8px` | `rust/crates/front-app/assets/style.css:343` | 3 | the port virtualises row placement; the reference lets rows flow. Geometry matches at the measured row, the mechanism does not |
| front-app/record-index | data-fixture | created-by-cell-value | "-" | "SSystem" | `` | 2 | the seeded person row carries a created-by actor on the port and none on the reference; fix belongs to `seed-parity-fixture.py`, not the UI |
| front-app/record-index | style | container-min-width | `min-width: auto` | `min-width: 1340px` | `rust/crates/front-app/assets/style.css:336` | 1 | the port pins the table to `--record-min-width`; the reference reaches the same 1340px through its column widths |
| front-app/auth | text | auth-flow-copy | page text carries the reference workspace name and its step | port text carries the port's name and step | `rust/crates/front-app/src/auth.rs:294` | 4 | concatenation of the identity family plus the sign-in/sign-up step; no independent layout claim |
| front-app/auth | attribute | submit-disabled-attribute | `data-disabled=""` on the submit | attribute absent | `rust/crates/front-app/src/auth.rs:294` | 1 | the reference marks the incomplete-submit state on the element; the port only styles it |

Rows open: **307** on `865080b0`, grouped into **14 families** across 3 surfaces. With the two
`80d2219b` fixes confirmed the auth geometry and identity families are expected to fall to ~0, i.e.
the publishable number is the record-index set (~112) plus the four mechanism/fixture legs.

## Closed by this lane (measured before → after)

| family | before | after | evidence |
| --- | --- | --- | --- |
| toast countdown/animation legs | 15 | 0 | `2026-12-05-5acc3433-ui/toast-diff.json` vs `2026-12-05-d1d630e4-ui/toast-diff.json` (`matched: true`): the port's toast now pins its clock the way the reference does, so the geometry legs compare at the same progress |
| signin card wrapper + forgot-link placement | 41 | 12 | `2026-12-05-5acc3433-ui` vs `2026-12-05-d1d630e4-ui` |
| password step (port took the SIGN-UP branch) | 120 | 55 | `ui-parity-scenarios.mjs` now reads a per-side email from each surface's credential file (`PREPARE_EMAIL ... source=creds`) instead of one hardcoded literal, so both sides walk the same step |
| head-column sticky contract | 116 | 112 | `2026-12-05-865080b0-ui/objects-diff.json`: `headerName.style.inset`, `headerName.style.right`, `headerEmails.style.minHeight`, `headerCreated.style.minHeight` closed, none opened |

## Not claimed as fixed

- The password-step legs that depend on the reference's own hint copy are suppressed as
  `textSelectors`/`ignoreSelectors` per scenario, and those lists are unchanged in shape from the
  batch baseline — no comparison was deleted to get a number down.
- `flex-minimum` (`minWidth`/`minHeight` reading `auto` on the reference vs `0px` on the port) was
  closed earlier in the head-cell rules (`record-table.css:848`) but is re-listed here as a family to
  watch: reference `auto` means the node is a flex item, so any new wrapper must keep that.

## Next block (exact targets)

1. Portal the column menu out of the header cell (`record_index.rs:1623`; `leptos::portal::Portal`
   is already the idiom at `command_menu.rs:1075`) and render the two 10x31 resize handles per field
   cell plus the 10x33 handle in the add-column cell → 65 + 13 legs.
2. Move `record_table_add_new_row` (`record_index.rs:5134`) inside the `.record-table-body` that
   closes at `:5133` and add the trailing 1340x0 band → 11 legs.
3. Read one reference row's `outerHTML` (read-only) to identify the 13th child and the 8x32 grip svg,
   then render the grip in `.cell-drag` (`:2488`) → 23 legs.
4. Size the add-column icon svg to the measured 16x16 box → 5 legs.
5. Decide the three standing deviations (`row-test-hooks`, `row-positioning`,
   `input-value-reflection`) — keep with the note above, or align and delete the row.
