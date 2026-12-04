# UI parity lane — #202 Filter CTA, #209/#210 cell renderers, record-index motion, #216(c)/(d) report

Lane: `feature/ui-parity` (worktree `.worktrees/ui-parity`), base `44edebe4`.
Date: 2026-12-04. Reference: `http://127.0.0.1:3001` (read-only, never written to).
Port: the lane's own Trunk bundle served by `rust/tools/serve-lane-bundle.sh 3043 <dist>`
against the shared parity database `nudge_ui_parity`, workspace `225e7928-607e-438c-b6c2-950a7b675206`.

Tools (all in this directory):

| script | what it captures |
|---|---|
| `capture-filter-cta.mjs` | the Filter (or Sort) CTA: trigger rect + computed style, popover rect + surface style, `getAnimations()` during the open, focus entry, Escape behaviour, header icon set |
| `capture-record-index-motion.mjs` | the record-index motion surfaces (toolbar buttons, header cell, row, cell, skeleton) + the animation tokens + the hover state |
| `capture-216-focus-and-side-panel.mjs` | the add-column popover focus trail (open → ArrowDown) and the side-panel open mode (URL + panel box) |
| `flip-filter-cta.sh` | the four flip legs for the #202 pins |

Artifacts: `filter-cta-{reference,port}.json` (+ `-open.png`), `filter-cta-port-before.json`
(the port BEFORE the change), `sort-cta-reference.json`, `record-index-motion-{reference,port}.json`,
`216-focus-side-panel-{reference,port}.json`, `cell-type-census-reference-2026-12-04.txt`,
`cell-renderer-port-dump-2026-12-04.txt`, `filters-sort-reference.json`, and the flip logs.

---

## #202 — the Filter CTA is a floating popover (CLOSED, two-sided)

The reference opens the record-index **Filter** button as a floating dropdown anchored to the
button's bottom-end; the port rendered an inline filter bar above the toolbar. The port now
renders the same floating popover.

### Trigger — measured on both sides, `filter-cta-{reference,port}.json`

`closed.triggerButton` is the reference's inner `<button>` and the port's
`<button class="t-popover-trigger">`.

| property | reference | port | verdict |
|---|---|---|---|
| rect | `x 1270.09, y 55.5, w 48.77, h 24` | `x 1270.09, y 55.5, w 48.77, h 24` | MATCH |
| padding | `0px 8px` | `0px 8px` | MATCH |
| height / border-radius | `24px` / `16px` | `24px` / `16px` | MATCH |
| color | `color(display-p3 0.4 0.4 0.4)` | same | MATCH |
| background | `rgba(0, 0, 0, 0)` | same | MATCH |
| font-size / weight | `13px` / `400` | `13px` / `400` | MATCH |
| white-space / text-align | `nowrap` / `center` | `nowrap` / `center` | MATCH |
| cursor | `pointer` | `pointer` | MATCH |
| transition | `background` / `0.1s` / `ease` | `background` / `0.1s` / `ease` | MATCH |
| open background | `color(display-p3 0 0 0 / 0.078)` | same | MATCH |
| display | `inline-flex` | `flex` | divergence — the port's button is a flex item, so `inline-flex` is blockified; the rect is identical |

### Popover — measured on both sides

| property | reference | port | verdict |
|---|---|---|---|
| content rect | `x 997, y 87.5, w 322` | `x 996.86, y 87.5, w 322` | MATCH (bottom-end, 8px below the trigger) |
| surface background | `color(display-p3 1 1 1 / 0.5)` | same | MATCH |
| surface border-radius | `16px` | `16px` | MATCH |
| surface box-shadow | `color(display-p3 0 0 0 / 0.161) 2px 4px 16px 0px, color(display-p3 0 0 0 / 0.078) 0px 2px 4px 0px` | same | MATCH |
| surface backdrop-filter | `blur(12px) saturate(2) contrast(0.5) brightness(1.3)` | same | MATCH |
| open animation | none (no transition, no `getAnimations()` on the panel) | none (`transition: none`) | MATCH |
| focus on open | `input` (the search field) | `input` (the search field, `autofocus`) | MATCH |
| Escape | closes the dropdown | closes the popover | MATCH |
| focus after Escape | `body` | the trigger button | divergence, see "open rows" |
| header row | `X` icon + `Filter` title, 320×33 | `X` icon + `Filter` title | MATCH |
| header icon | `tabler-icon-x` 14×14, stroke `color(display-p3 0.6 0.6 0.6)`, stroke-width `2px` | same | MATCH |
| content height | 674.28 (a field list) | 167 (the port's rule builder) | divergence, see "open rows" |

The 8px offset and the `bottom-end` placement are the reference's own values: upstream
`ViewBarFilterDropdown.tsx` passes `dropdownOffset={{ y: 8 }}` and `Dropdown` defaults to
`dropdownPlacement = 'bottom-end'`.

### Before / after (the port leg)

`filter-cta-port-before.json` is the port at the base commit:

| | before | after |
|---|---|---|
| `openState.content` | `undefined` (no popup at all) | `x 996.86, y 87.5, w 322` |
| trigger rect while open | `y 192.5` (the inline bar pushed the toolbar down 137px) | `y 55.5` (unchanged) |
| focus on open | the trigger button | the search field |
| Escape | the inline bar stayed open | the popover closes |

### Pins (flip-proven)

`rust/crates/front-app/src/record_index.rs`, `mod tests`:

| pin | guards |
|---|---|
| `the_filter_panel_renders_the_reference_header` | the header row, the close control's accessible name, the `Filter` title, the 2px close-icon stroke |
| `the_filter_panel_autofocuses_the_search_field` | `autofocus` on the search input, the label-identifier placeholder, `Add filter`, `Apply` |
| `the_filter_cta_css_carries_the_reference_geometry` | `width: 322px`, `min-width: 322px`, `border-radius: 16px`, the open-state background, the tertiary close-icon colour |
| `the_filter_cta_css_does_not_fade_the_panel` | `transition: none` on the filter panel |
| `the_filter_cta_capture_matches_the_reference` | the two capture artifacts agree on the trigger rect, 13 trigger style properties, the open background, the content rect (322 × 87.5), 4 surface properties, the transition, the focus entry and the header icon set |

`flip-filter-cta.sh` (logs `flip-base.log`, `flip-F{1..4}.log`, `flip-F{1..4}-restore.log`):

| leg | mutation | result |
|---|---|---|
| base | — | `BASE_RC=0`, 5 passed |
| F1 | delete the filter header row | `F1_RC=101` — `the_filter_panel_renders_the_reference_header` FAILED; restore `cmp` clean, `F1_RESTORE_RC=0` |
| F2 | delete `autofocus` from the search input | `F2_RC=101` — `the_filter_panel_autofocuses_the_search_field` FAILED; restore clean, `F2_RESTORE_RC=0` |
| F3 | `width: 322px` → `320px` | `F3_RC=101` — `the_filter_cta_css_carries_the_reference_geometry` FAILED; restore clean, `F3_RESTORE_RC=0` |
| F4 | `transition: none` → `opacity 0.15s ease-out` | `F4_RC=101` — `the_filter_cta_css_does_not_fade_the_panel` FAILED; restore clean, `F4_RESTORE_RC=0` |

Each leg fails a **different** test, and every restore is byte-identical (`cmp`).

### Code

- `rust/crates/front-app/src/record_index.rs` — the inline `<form class="record-filter-bar">`
  became `record_filter_panel` inside a `Popover` (`kind=Picker`, `placement=BottomEnd`,
  default `side_offset` 8px); the submit handler moved into the `apply_filters` callback;
  `add_filter_rule` became a `Callback`; the close icon stroke moved from `IconStroke::Sm`
  (1.6) to `IconStroke::Md` (2) on both the filter and the sort close buttons.
- `rust/crates/front-app/assets/record-filters.css` — the popover surface, header, close
  button, title, search row, rules and actions.
- `rust/crates/front-app/assets/parity-cells.css` — the filter popover trigger joins the
  existing toolbar-button selector list; the hover background moved from
  `--t-background-tertiary` to `--t-background-transparent-light` (measured, see below).
- `rust/crates/front-app/assets/style.css` — the dead `.record-filter-bar` rules removed.

---

## Record-index motion (item 3) — measured on both sides

`record-index-motion-{reference,port}.json`:

| surface | reference | port | verdict |
|---|---|---|---|
| animation tokens | `0.075 / 0.15 / 0.3 / 1.5`, `--t-font-size-sm .92rem`, `--t-font-size-md 1rem` | identical | MATCH |
| Filter button transition | `background` `0.1s` `ease` | identical | MATCH |
| Sort button transition | `background` `0.1s` `ease` | identical | MATCH |
| Options button transition | `background` `0.1s` `ease` | identical | MATCH |
| toolbar button hover background | `color(display-p3 0 0 0 / 0.039)` | `color(display-p3 0 0 0 / 0.039)` | MATCH after the fix (the port was `color(display-p3 0.945 0.945 0.945)`) |
| table row transition | none (`all` / `0s`) | none (`all` / `0s`) | MATCH |
| table cell transition | none (`all` / `0s`) | none (`all` / `0s`) | MATCH |
| table header cell transition | (not reachable with the reference's hashed classes) | none (`all` / `0s`) | not measured on the reference |
| Sort popover surface transition | `opacity 0.15s ease-out` | `opacity 0.15s ease-out` | MATCH (`sort-cta-reference.json` vs the port's `.record-sort-popover`) |
| Filter popover surface transition | none | none | MATCH |

The one measured divergence (the toolbar hover background) was closed by pointing the hover rule
at `--t-background-transparent-light`, the token that carries the reference's
`color(display-p3 0 0 0 / 0.039)`.

---

## #209/#210 — the four cell-renderer types (ONE-SIDED BY ENVIRONMENT, re-verified)

`cell-type-census-reference-2026-12-04.txt` is the census re-run today against the live
reference (`rust/parity/cell-renderers/probe-ref-fieldtypes.py`, read-only):

| type | fields | non-system fields |
|---|---|---|
| NUMERIC | 4 | **0** |
| POSITION | 7 | **0** |
| TS_VECTOR | 7 | **0** |
| RATING | 0 | **0** |

The census is byte-identical to the one tracked in `rust/parity/cell-renderers/ref-fieldtype-census.txt`
(2026-12-03). Every NUMERIC/POSITION/TS_VECTOR field is `isSystem=True` (agent-chat token
counters, `attachment.position`, `*.searchVector`, …) and system fields never reach a record
table cell; RATING does not exist as a field at all. **The reference therefore renders no cell
for any of the four types**, so a two-sided DOM capture is impossible without writing to the
reference, which this lane is forbidden to do.

The port side is captured today: `cell-renderer-port-dump-2026-12-04.txt` is the SSR dump of
the four cells (`dump_cell_renderer -- --include-ignored --nocapture`): RATING renders the
5-star `role="slider"` (aria-valuenow 3 / 5 / 0 for the three fixtures), and NUMERIC /
POSITION / TS_VECTOR render the empty `<div class="record-table-cell-inner"><span> </span>`.
This matches the tracked `rust/parity/cell-renderers/port-ssr-dump.txt` byte for byte.

**Ceiling (unchanged and re-proven):** the four rows stay ONE-SIDED. The port's own contract
for them is pinned by the existing front-app tests
(`a_rating_cell_renders_the_star_slider_and_a_numeric_cell_renders_empty`,
`position_and_ts_vector_cells_render_empty`) and by the upstream contract recorded in
`rust/parity/cell-renderers/ref-contract.md`.

---

## #216(c)/(d) — REPORT (the fixes are outside this lane's files)

Measured today with `capture-216-focus-and-side-panel.mjs`
(`216-focus-side-panel-{reference,port}.json`).

### #216(c) — the add-column popover's focus trail

| step | reference | port |
|---|---|---|
| focus after the popover opens | `input` "Search fields" | `input` "Search fields" |
| focus after `ArrowDown` | `button` (a list item, `tabindex="0"`) | **still the search input** |
| list item `tabindex` tally | `tabindex=0`: 1, `tabindex=-1`: 16 (roving) | `tabindex=0`: 0, `tabindex=-1`: 0 (no roving) |

The reference roves focus into the list; the port keeps it in the search box.

**Fix site (NOT edited — the brief scopes #216 to report):**
`rust/crates/front-app/src/record_index.rs:1792` (`add_column_picker`) and
`rust/crates/front-app/src/record_index.rs:1771` (`add_column_option`) — the option buttons
carry no `tabindex` and the popover has no `ArrowDown` / `ArrowUp` handler that moves the active
option. The port's own popover primitive traps `Tab`
(`rust/crates/front-ui/src/components/popover.rs:442` `focus_first`, and the `trap_focus` helper
in `rust/crates/front-ui/src/components/overlay_support.rs:149`) but has no roving list.

### #216(d) — the side-panel open mode

| property | reference | port |
|---|---|---|
| URL after opening a record | `/objects/people?panel=%2Fobject%2Fperson%2Fbc41a498-…` | `/objects/people/bc41a498-…` |
| route | the list route is preserved, the record rides in a `?panel=` query param | the list route is REPLACED by the record route |
| panel box | `x 1040, y 0, w 400, h 900` | `x 1040, y 0, w 400, h 900` (same geometry) |
| panel position | `static` (the wrapper) | `fixed`, `inset 0px 0px 0px 1040px`, `z-index 21` |

The panel's geometry already matches; the MODE does not: the port opens a *routed* side panel
where the reference opens an *overlay* on the list route.

**Fix sites (NOT edited):**
- `rust/crates/front-app/src/side_panel.rs:185` — `fn route(&self) -> String { format!("/objects/{}/{}", self.plural, self.id) }`
  is the route that replaces the list route.
- `rust/crates/front-app/src/side_panel.rs:977` — `class="record-side-panel-shell routed-record-side-panel-shell"`
  is the routed-mode marker; the overlay mode needs its own class and a `?panel=` route shape.
- `rust/crates/front-app/src/side_panel.rs:919` / `:928` — the two `navigate(entry.route())` calls.

`rust/parity/app-behavior-2/side-panel/side-panel-light-summary.txt` (the 2026-12-03 app-behavior
capture) already recorded the same asymmetry ("landed shapes: ref={"/objects/people":5}
port={"/objects/people/:id":5}"); this lane re-measured it against today's tip.

---

## Open rows (not closed by this lane)

1. **The reference's Filter dropdown does not restore focus on Escape** (focus lands on `body`);
   the port restores it to the trigger. The port's behaviour is the shared primitive's
   (`rust/crates/front-ui/src/components/popover.rs:558` `restore_focus`), it matches the
   reference's own **Sort** popup (which restores focus), and changing it would move a shared
   primitive that other overlays already have parity evidence for. Left as is.
2. **The Filter popover's ARIA role.** The reference's dropdown is `role="listbox"` (its content
   is a field list); the port's panel is `role="dialog"` because the port's panel is a
   search + rule builder form, and `role="listbox"` over a form would be wrong. The port's
   `PopoverKind::Picker` (`role="dialog"`) is exactly the reference's **Sort** popup contract
   (`sort-cta-reference.json`: `role="dialog"`, `data-type="picker"`).
3. **The Filter panel's content** is the port's rule builder, not the reference's field list
   (167px vs 674px tall). Porting the reference's field-list filter model is a filter-model
   change, not a CTA change.
4. **The reference's table header cell** could not be measured (its classes are hashed and no
   `[role="columnheader"]` / `th` element exists), so the header-cell transition is measured on
   the port only.
5. **The four cell-renderer types** stay ONE-SIDED (above).
6. **#216(c)/(d)** stay open (above).

## Gate

Run in this worktree, in the lane's own target dirs (`/tmp/nudge-target-ui-parity`,
`/tmp/nudge-target-ui-parity-native`):

- `cargo fmt --all --check` → 0
- `cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings` (host) → 0
- `cargo clippy -j 2 -p nudge-front-app --target wasm32-unknown-unknown --all-targets -- -D warnings` → 0
- `cargo test -j 2 -p nudge-front-app -- --test-threads=1` → 493 passed, 0 failed, 1 ignored
- `sh rust/parity/ui-parity-2026-12-04/flip-filter-cta.sh` → 4 legs RED 101, 4 restores GREEN 0

The canonical harness (`rust/tools/test-workspace.sh`) was NOT run: port 3040 is the
coordinator's gate mutex.
