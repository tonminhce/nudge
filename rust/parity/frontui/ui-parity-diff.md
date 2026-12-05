# UI parity divergence (front-ui lane)

Two-sided capture only. Every row below is a difference a browser reported between the running
reference and the port, on the same scenario, at the same viewport (1440x900), with
`tolerance: 0`. Nothing here is asserted from reading source alone.

Instrument: `rust/tools/measure-ui-parity.sh` (builds the workspace binary, `trunk build`s the
bundle, starts the port on its own origin, then drives `rust/tools/ui-parity-scenarios.mjs`).
Reference origin `http://127.0.0.1:3001` (read-only), port origin `http://127.0.0.1:3091`.
Scenarios: `welcome signin password toast objects` (+ `welcome-common` in the confirming run). CDP
legs captured per selector: tag, text, attributes, `getBoundingClientRect`, a computed-style map,
first-level children, nested svg, and `document.getAnimations()`.

## Splice table

One row per family. The `reference` and `port` cells state what each side actually renders; the
per-family evidence (which artifact leg produced it, and what was probed) is under **Family notes**
so a splicer can take just the table.

| surface | kind | family | reference | port | port file:line |
| --- | --- | --- | --- | --- | --- |
| front-app/auth | geometry | auth-card-vertical-centering | card block vertically centred in a `900px` layout: label at y 528.5, card rect 339.5 high | same nodes shifted: label at y 300.015625, card rect 567.984375 high, layout height `443.016px` | `rust/crates/front-app/assets/style.css:218` |
| front-app/auth | style+geometry+text | workspace-identity-seed | "Welcome, My Workspace.", badge glyph "M", badge colour `color(display-p3 0.975 0.866 0.904)` | "Welcome, Ledger Workspace.", badge glyph "L", badge colour `color(display-p3 0.987 0.869 0.885)` | `rust/crates/front-app/src/auth.rs:219` |
| front-app/auth | attribute | input-value-reflection | `attributes.value` carries the typed email on the controlled input | `attributes.value` absent (property bound, attribute not written) | `rust/crates/front-app/src/auth.rs:219` |
| front-app/auth | attribute | submit-disabled-attribute | submit carries `data-disabled=""` while the form is incomplete | attribute absent, the state is only styled | `rust/crates/front-app/src/auth.rs:273` |
| front-app/auth | text | auth-flow-copy | concatenated page text carries the reference workspace name and the step the reference is on | same shape, the port's name and step | `rust/crates/front-app/src/auth.rs:294` |
| front-app/record-index | structure | header-cell-handles-and-inline-menu | header cell = `div[role=separator][aria-orientation=vertical][data-dnd-drag-disable]` (absolute, `top:0;bottom:0`, 10x31, `cursor: col-resize`, z-index 1, `left:-1px`) + label + the same separator at `right:-1px`; the column menu is portalled out of the cell | header cell = label + one inline `0x0` Menu DIV whose text leaks into the cell; no separator rendered anywhere | `rust/crates/front-app/src/record_index.rs:1623` |
| front-app/record-index | structure | row-drag-grip | 12px drag cell (`position: sticky`, `z-index: 8`, `data-select-disable`) wraps `div[tabindex=0][role=button][aria-roledescription=draggable]` > `div.icon` > `<svg width="8" height="32" fill="none">` | `.cell-drag` carries `data-dnd-sortable-handle` and is empty — no focusable grip wrapper, no svg | `rust/crates/front-app/src/record_index.rs:2488` |
| front-app/record-index | structure | row-overlay-band | every row has a 13th child: DIV 1332x0 at y=row−1, `position: absolute`, `z-index: 9`, wrapping `<div data-orientation="horizontal" data-leading="true">` | row has 12 children, no seam layer | `rust/crates/front-app/src/record_index.rs:2488` |
| front-app/record-index | structure | add-new-row-outside-body | `.record-table-body` is 65px tall (data row + Add New) and the container ends with a 0-height band | body is 33px; Add New is emitted as a sibling band after the body close | `rust/crates/front-app/src/record_index.rs:5134` |
| front-app/record-index | geometry | add-column-icon-size | add-column icon svg box 16x16 | svg collapses to width 0 | `rust/crates/front-app/src/record_index.rs:2345` |
| front-app/record-index | attribute | row-test-hooks | row carries no such attributes | row carries `data-record-id`, `data-row-index`, `tabindex="0"` | `rust/crates/front-app/src/record_index.rs:2436` |
| front-app/record-index | style | row-positioning | `position: relative`, insets `0px` | `position: absolute`, `right: 8px` | `rust/crates/front-app/assets/style.css:343` |
| front-app/record-index | style | container-min-width | `min-width: auto` (reaches 1340px through column widths) | `min-width: 1340px` from `--record-min-width` | `rust/crates/front-app/assets/style.css:336` |
| front-app/record-index | data-fixture | created-by-cell-value | created-by cell reads "-" | created-by cell reads "SSystem" | `rust/crates/front-app/src/record_index.rs:1635` |

## Family notes

- **auth-card-vertical-centering** — one root rule moves the whole card: every node inside inherits
  the same vertical shift, so this is a single layout claim rather than a per-node defect. Fixed in
  `80d2219b` (`body:has(.auth-layout) > #root` now owns `height: 100vh`, `style.css:227`) with a pin
  on the literal block; awaiting the confirming capture.
- **workspace-identity-seed** — fixture, not product code. `/metadata getPublicWorkspaceDataByDomain
  (origin:)` is origin-keyed and resolves to the newest CREATED workspace, so the ledger re-seed's
  "Ledger Workspace" wins on the port's origin. `80d2219b` normalizes the served workspace
  displayName to the capture target and stamps `UI_IDENTITY ... served_name= update_rc=`; read the
  stamp, not the flag.
- **input-value-reflection** / **submit-disabled-attribute** — mechanism gaps. React writes the value
  attribute on its controlled input where Leptos binds the property, and marks the incomplete submit
  on the element. No visual difference; aligning them means fighting the framework, so they stay
  filed rather than fixed.
- **header-cell-handles-and-inline-menu** — two separate defects share a row because they show up in
  the same legs: the missing resize separators, and the inline `<Menu class="record-column-menu">`
  whose "FilterSortMove rightHide" text leaks into every header text leg. The reference portals the
  menu out of the cell, so its own cell text reads "Name / Contact's name". The add-column cell
  additionally carries a 10x33 handle whose absolute origin resolves against the table container
  (x=220 = container left − 1).
- **row-overlay-band** / **row-drag-grip** / **add-new-row-outside-body** / **add-column-icon-size** —
  contracts come from two read-only outerHTML probes of the running reference plus the capture
  artifacts; no mutation was sent to it. The band is 0-height and transparent while idle, so it is
  invisible but structurally present.
- **row-test-hooks** — deliberate port-side addition: the row focus/keyboard contract and this
  instrument both address rows through `data-record-id` / `data-row-index`.
- **row-positioning** — the port virtualises row placement, the reference lets rows flow. Geometry
  matches at the measured row; the mechanism does not.
- **container-min-width** — both sides reach the same 1340px, by different means.
- **created-by-cell-value** — belongs to the fixture owner (`seed-parity-fixture.py`): the seeded
  person carries a created-by actor on the port and none on the reference. Not UI code.

## Provenance and what is NOT claimed

- This branch is 8 ahead / 22 behind `origin/main` (`3076acfd`, batch AY). `git diff --stat
  <merge-base>..origin/main` over `rust/crates/front-app`, `rust/crates/front-ui`,
  `rust/tools/measure-ui-parity.sh` and `rust/tools/ui-parity-scenarios.mjs` is **empty**, so the
  bundle compared here is the same frontend code main ships. What is stale on my tree is the
  **backend** the port binary serves, which is why the ledger instrument must not be run until after
  the merge, and why no leg count in this file is publishable yet.
- Capture lineage: `2026-12-05-5acc3433-ui`, `2026-12-05-d1d630e4-ui`, `2026-12-05-865080b0-ui`, and
  the confirming `2026-12-05-80d2219b-r2-ui` (port 3091, `SCENARIOS="welcome signin password toast
  objects welcome-common"`).
- The `865080b0` rise in `welcome`/`signin` was this lane's own regression: that commit added
  `body:has(.auth-layout) > #root { display: flex; flex-direction: column }` with no height, which
  let `.auth-layout`'s `flex: 1 1 0%` collapse the card (`selectors.layout.style.height` reference
  `900px` vs port `443.016px`). `80d2219b` sizes the root and pin-legs the rule.
- One capture leg died when the coordinator's gate needed RAM: `trunk build` was SIGTERM'd at 33%
  free, and the instrument refused to score it (`DIST_STILL_STALE=1`, rc 3, "Not a code verdict")
  rather than measure a stale bundle. Environment event, not a verdict.

## Provisional leg counts — DO NOT SPLICE

Counts below come from the `865080b0` capture on a tree that is 22 commits behind `origin/main`, and
two of the families above are fixed but not yet confirmed by `80d2219b-r2`. They are kept here as
prioritisation signal for this lane only, until the post-merge re-measure replaces them.

| family | provisional legs |
| --- | --- |
| auth-card-vertical-centering | 145 |
| header-cell-handles-and-inline-menu | 65 |
| workspace-identity-seed | 43 |
| row-drag-grip | 14 |
| add-new-row-outside-body | 11 |
| row-overlay-band | 8 |
| add-column-icon-size | 5 |
| auth-flow-copy | 4 |
| row-test-hooks | 3 |
| row-positioning | 3 |
| input-value-reflection | 2 |
| created-by-cell-value | 2 |
| container-min-width | 1 |
| submit-disabled-attribute | 1 |

Closed by this lane (same caveat — before/after from the `5acc3433` → `865080b0` lineage):

| family | before | after | evidence |
| --- | --- | --- | --- |
| toast countdown/animation legs | 15 | 0 | `2026-12-05-5acc3433-ui/toast-diff.json` vs `2026-12-05-d1d630e4-ui/toast-diff.json` (`matched: true`): the port's toast now pins its clock the way the reference does, so geometry legs compare at the same progress |
| signin card wrapper + forgot-link placement | 41 | 12 | `2026-12-05-5acc3433-ui` vs `2026-12-05-d1d630e4-ui` |
| password step (port took the SIGN-UP branch) | 120 | 55 | `ui-parity-scenarios.mjs` now reads a per-side email from each surface's credential file (`PREPARE_EMAIL ... source=creds`) instead of one hardcoded literal, so both sides walk the same step |
| head-column sticky contract | 116 | 112 | `2026-12-05-865080b0-ui/objects-diff.json`: `headerName.style.inset`, `headerName.style.right`, `headerEmails.style.minHeight`, `headerCreated.style.minHeight` closed, none opened |

## Next block (exact targets, contracts proven)

1. Column-resize separators: one `<div role="separator" aria-orientation="vertical"
   data-dnd-drag-disable="">` per cell edge — absolute, `top: 0; bottom: 0`, 10px wide,
   `cursor: col-resize`, `z-index: 1`, transparent, `left: -1px` on the leading edge and
   `right: -1px` on the trailing edge. The frozen first field gets only the trailing one; the
   add-column cell gets a leading one that resolves against the table container. Then portal the
   column menu out of the cell (`record_index.rs:1623`; `leptos::portal::Portal` is already the
   idiom at `command_menu.rs:1075`).
2. Move `record_table_add_new_row` (`record_index.rs:5134`) inside the `.record-table-body` that
   closes at `:5133` and add the trailing 1340x0 band.
3. Row grip: inside `.cell-drag` (`:2488`) render the focusable wrapper
   (`tabindex="0" role="button" aria-roledescription="draggable"`) and its `<svg width="8"
   height="32" fill="none" xmlns="http://www.w3.org/2000/svg">`; plus the row's seam layer as a 13th
   child (absolute, `top: -1px`, full width, 0 height, `z-index: 9`, containing
   `div[data-orientation="horizontal"][data-leading="true"]`).
4. Size the add-column icon svg to the measured 16x16 box (the reference renders the 24-viewBox plus
   icon at 16px, `record_index.rs:2345`).
5. Decide the three standing deviations (`row-test-hooks`, `row-positioning`,
   `input-value-reflection`) — keep with the note above, or align and delete the row.
6. Hand to the fixture owner: `created-by-cell-value` — the seeded person carries a created-by actor
   on the port and none on the reference.
