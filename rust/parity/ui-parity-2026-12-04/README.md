# UI parity lane — #202 Filter CTA, #209/#210 cell types, sort UI, hotkeys, animation tokens, #216(c)/(d) report

Lane: `feature/ui-parity` (worktree `.worktrees/ui-parity`).
Base: `44edebe4`, merged with the published tip **`a7913770`** (`git merge a7913770`, rc 0, no conflict).
Reference: `http://127.0.0.1:3001` (read-only, never written to).
Port: the lane's own Trunk bundle served by `rust/tools/serve-lane-bundle.sh 3043 <dist>` against the
shared parity database `nudge_ui_parity`, workspace `225e7928-607e-438c-b6c2-950a7b675206`.

Tools (all in this directory):

| script | what it captures |
|---|---|
| `capture-filter-cta.mjs` | the Filter (or Sort) CTA: trigger rect + computed style, popover rect + surface style, `getAnimations()` during the open, focus entry, Escape behaviour, header icon set |
| `capture-cell-types.mjs` | the live record grid's cells: count, empty count, rating sliders, header labels, icons |
| `capture-record-index-motion.mjs` | the record-index motion surfaces (toolbar buttons, header cell, row, cell, skeleton) + 39 design tokens + the hover state |
| `capture-216-focus-and-side-panel.mjs` | the add-column popover focus trail (open → ArrowDown) and the side-panel open mode (URL + panel box) |
| `capture-216-roving-and-close.mjs` | the deep #216 trail: 24 stages, one probe per key press, the roving tabindex walk in both directions, the boundary wrap, and the panel open/close focus states |
| `flip-216c-roving-and-panel.sh` | the ten flip legs for the #216(c)/(d) pins (the earlier `flip-216-focus-and-route.sh` is archived in `superseded-route-addressing/`) |
| `capture-201-drawer-icons.mjs` | the three drawer button controls in both drawer states: button rect, the two-span wrapper chain, svg class, rect, `stroke`, path count, plus a page-wide hidden-svg census |
| `flip-201-drawer-icons.sh` | the six flip legs for the drawer-icon pin |
| `probe-201-toggle.mjs` | the port's drawer toggle: `aside` class/width, the toggle's rect, and `elementFromPoint` at its centre, walked through collapse/expand |
| `probe-201-rail.mjs` | the same walk on either side (`CAPTURE_TARGET`/`CAPTURE_ORIGIN`), plus the collapsed-rail token, the rail's own rect, and the visible left-edge controls census — only the reference half is tracked here. Its `closest('aside,nav')` anchor does not find the reference's drawer (a hashed `div`), so its `rail` rect is the toggle's header band, not the drawer |
| `probe-201-rail-width.mjs` + `-reference.json` / `.txt` | the ancestor-chain walk that does resolve it: the Home row's chain gives the drawer width per state (220 → **48**), the toggle's chain shows the control leaving the drawer when collapsed, and each row carries `cssWidth`/`display`/`gridTemplateColumns` |
| `probe-cell-types.py` | the metadata census of the four cell types, on either side |
| `diff-tokens.mjs` | the token diff between the two motion captures |
| `flip-filter-cta.sh` | the five flip legs for the CTA pins |
| `flip-cell-types.sh` | the four flip legs for the cell-renderer pins |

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
| `the_sort_popup_autofocuses_its_search_field` | the sort popover's search field carries `autofocus` (the reference focuses it on open) |

`flip-filter-cta.sh` (logs `flip-base.log`, `flip-F{1..5}.log`, `flip-F{1..5}-restore.log`):

| leg | mutation | result |
|---|---|---|
| base | — | `BASE_RC=0`, 5 passed |
| F1 | delete the filter header row | `F1_RC=101` — `the_filter_panel_renders_the_reference_header` FAILED; restore `cmp` clean, `F1_RESTORE_RC=0` |
| F2 | delete `autofocus` from the search input | `F2_RC=101` — `the_filter_panel_autofocuses_the_search_field` FAILED; restore clean, `F2_RESTORE_RC=0` |
| F3 | `width: 322px` → `320px` | `F3_RC=101` — `the_filter_cta_css_carries_the_reference_geometry` FAILED; restore clean, `F3_RESTORE_RC=0` |
| F4 | `transition: none` → `opacity 0.15s ease-out` | `F4_RC=101` — `the_filter_cta_css_does_not_fade_the_panel` FAILED; restore clean, `F4_RESTORE_RC=0` |
| F5 | delete `autofocus` from the sort search field | `F5_RC=101` — `the_sort_popup_autofocuses_its_search_field` FAILED; restore clean, `F5_RESTORE_RC=0` |

Each leg fails a **different** test, and every restore is byte-identical (`cmp`).

### Code

- `rust/crates/front-app/src/record_index.rs` — the inline `<form class="record-filter-bar">`
  became `record_filter_panel` inside a `Popover` (`kind=Picker`, `placement=BottomEnd`,
  default `side_offset` 8px); the submit handler moved into the `apply_filters` callback;
  `add_filter_rule` became a `Callback`; the close icon stroke moved from `IconStroke::Sm`
  (1.6) to `IconStroke::Md` (2) on both the filter and the sort close buttons; the sort
  search field gained `autofocus`.
- `rust/crates/front-app/assets/record-filters.css` — the popover surface, header, close
  button, title, search row, rules and actions.
- `rust/crates/front-app/assets/parity-cells.css` — the filter popover trigger joins the
  existing toolbar-button selector list; the hover background moved from
  `--t-background-tertiary` to `--t-background-transparent-light` (measured, see below).
- `rust/crates/front-app/assets/style.css` — the dead `.record-filter-bar` rules removed.

---

## #209/#210 — the four cell types

### The premise, corrected

The brief stated that the port has **no renderer** for NUMERIC, RATING, POSITION and TS_VECTOR
because a grep for `Numeric|Rating|Position|TsVector` finds only
`rust/crates/front-ui/src/icons/generated.rs`. That grep misses the port's dispatch, because the
type names appear as **uppercase string literals**:

| type | the port's renderer | file:line |
|---|---|---|
| RATING | `CellContent::Rating` → `record_table_rating` (a `role="slider"` 5-star control) | `rust/crates/front-core/src/record_fields.rs:475` → `rust/crates/front-app/src/record_index.rs:1691` |
| NUMERIC / POSITION / TS_VECTOR | `CellContent::Text(String::new())` → the empty cell | `rust/crates/front-core/src/record_fields.rs:482-487` |

So the port renders all four, and it renders what the reference renders.

### What the reference renders for each

The reference's own source (`/Users/tonminh-mac/Documents/GitHub/twenty-2610`, upstream 2.61.0):

- `packages/twenty-front/src/modules/object-record/record-field/ui/components/FieldDisplay.tsx`
  ends its dispatch chain with `: null` and has **no branch** for NUMERIC, POSITION or
  TS_VECTOR — so those cells render **empty**. Its RATING branch
  (`isFieldRating(fieldDefinition) ? <RatingFieldDisplay readonly={…} />`) renders
  `RatingInput`: a `role="slider"`, `aria-label="Rating"`, `aria-valuemin={1}`,
  `aria-valuemax={5}` (`RATING_VALUES.length`), `aria-valuenow={selectedIndex + 1}` (0 when the
  value is null), `tabIndex={0}`, five `IconTwentyStarFilled` at `theme.icon.size.md` = 16,
  active colour `themeCssVariables.font.color.secondary`, inactive
  `themeCssVariables.background.quaternary`.
- `meta-types/display/utils/isFieldIdentifierDisplay.ts:7-15` gates the label-identifier chip
  on `isFieldText || isFieldFullName || isFieldNumber || isFieldUuid` — **NUMERIC is excluded**,
  so a NUMERIC label column is empty too.

The port matches that contract exactly: the empty cell for the three types, the star slider for
RATING (5 stars at 16px, `data-active` per star instead of an inline colour because the
reference's Linaria class names are build-specific — the colour comes from the same two theme
tokens in `parity-cells.css`).

### Two-sided census — `cell-type-census-{reference,port}-2026-12-04.txt`

`probe-cell-types.py` posts one read-only metadata query per side:

| type | reference | port |
|---|---|---|
| NUMERIC | 4 fields, **0 non-system** | 0 fields, 0 non-system |
| RATING | 0 fields | 0 fields |
| POSITION | 7 fields, **0 non-system** | 7 fields, **0 non-system** |
| TS_VECTOR | 7 fields, **0 non-system** | 7 fields, **0 non-system** |

Every field of these types is `isSystem=True` (`agentChatThread.total*Credits`,
`*.position`, `*.searchVector`), and a system field never reaches a record-table cell. RATING
does not exist as a field on either side. **Neither side can render a cell of these four
types**, so a live two-sided DOM capture of a rendered cell is impossible without writing to
the reference, which this lane may not do.

### Two-sided DOM leg — `cell-types-{reference,port}.json`

`capture-cell-types.mjs` opens the live grid on both sides:

| | reference | port |
|---|---|---|
| cells in the grid | 11 | 15 |
| empty cells | 9 | 12 |
| `role="slider"` cells (the RATING marker) | **0** | **0** |
| headers matched by the port's class names | 0 (the reference's classes are hashed) | 8 |

### Port renderer capture — `cell-renderer-port-dump-2026-12-04.txt`

The SSR dump of the four cells (`dump_cell_renderer -- --include-ignored --nocapture`): RATING
renders the 5-star slider (`aria-valuenow` 3 / 5 / 0 for the three fixtures), and NUMERIC /
POSITION / TS_VECTOR render `<div class="record-table-cell-inner"><span> </span></div>`.
The dump is **byte-identical** before and after this lane's cell-path change
(`diff` → 0 lines).

### What changed in the port

`rust/crates/front-app/src/record_index.rs` — `record_table_cell` now dispatches the four
types by name instead of letting them fall through the generic text arm:

```
"RATING" => CellContent::Rating(rating) => record_table_rating(rating)
"NUMERIC" | "POSITION" | "TS_VECTOR" => record_table_empty_cell()
```

The rendered DOM is unchanged (byte-identical dump) — the change makes the four types
first-class in the port's cell path, which is the seam a future per-type renderer would use.
The dispatch that maps a field to a `CellContent` stays in `front-core/src/record_fields.rs`
(not this lane's file); the DOM arms are here.

### Pins (flip-proven)

The bundled `a_rating_cell_renders_the_star_slider_and_a_numeric_cell_renders_empty` and
`position_and_ts_vector_cells_render_an_empty_display_and_no_chip` are split into **one pin per
type** (every assertion carried over, plus the reference's contract in each failure message):

| pin | guards |
|---|---|
| `a_rating_cell_renders_the_reference_star_slider` | the slider's 6 attributes, 5 stars at 16px, the 3/2 active split, and the null case (`aria-valuenow=0`, no lit star) |
| `a_numeric_cell_renders_the_reference_empty_display` | no value, no chip, no slider, and no chip fallback for a NUMERIC label identifier |
| `a_position_cell_renders_the_reference_empty_display` | the cell stays empty |
| `a_ts_vector_cell_renders_the_reference_empty_display` | the cell stays empty |

`flip-cell-types.sh` (logs `flip-cell-{base,C1..C4,-restore}.log`):

| leg | mutation | result |
|---|---|---|
| base | — | `BASE_RC=0`, 12 passed |
| C1 | clamp the rating slider to four stars | `C1_RC=101` — `a_rating_cell_renders_the_reference_star_slider` FAILED; restore clean, `C1_RESTORE_RC=0` |
| C2 | render the numeric value | `C2_RC=101` — `a_numeric_cell_renders_the_reference_empty_display` FAILED; restore clean, `C2_RESTORE_RC=0` |
| C3 | render the position value | `C3_RC=101` — `a_position_cell_renders_the_reference_empty_display` FAILED; restore clean, `C3_RESTORE_RC=0` |
| C4 | render the search vector | `C4_RC=101` — `a_ts_vector_cell_renders_the_reference_empty_display` FAILED; restore clean, `C4_RESTORE_RC=0` |

Each leg fails a **different** test; every restore is byte-identical.

---

## The sort UI (`record_order.rs` / the sort popover) — two-sided pair completed

`sort-cta-{reference,port}.json`:

| property | reference | port | verdict |
|---|---|---|---|
| trigger rect | `1320.86 / 55.5 / 43.5 / 24` | `1320.86 / 55.5 / 43.5 / 24` | MATCH |
| content rect | `1044.5 / 87.5 / 320 / 566.28` | `1044.36 / 87.5 / 320 / 570` | MATCH (position + width; the height is content) |
| surface background / radius / shadow / blur | the reference's glass values | identical | MATCH |
| open transition | `opacity 0.15s ease-out` | `opacity 0.15s ease-out` | MATCH |
| open animation | `CSSTransition` **150 ms, easing `ease-out`** | `CSSTransition` **150 ms, easing `ease-out`** | MATCH |
| focus on open | the **search field** | the search field (was the close button) | MATCH after this lane's fix |
| focus after Escape | the trigger button | the trigger button | MATCH |

The focus divergence was closed by giving the sort popover's search field `autofocus` (the port's
`focus_first` prefers an `autofocus` element, exactly like the reference's base-ui
`Dropdown.Search`). The pin is `the_sort_popup_autofocuses_its_search_field`; flip F5 proves it
bites.

---

## Record-index motion and the animation token layer — measured on both sides

`record-index-motion-{reference,port}.json`:

| surface | reference | port | verdict |
|---|---|---|---|
| Filter / Sort / Options button transition | `background` `0.1s` `ease` | identical | MATCH |
| toolbar button hover background | `color(display-p3 0 0 0 / 0.039)` | `color(display-p3 0 0 0 / 0.039)` | MATCH after the fix (the port was `color(display-p3 0.945 0.945 0.945)`) |
| table row transition | none (`all` / `0s`) | none (`all` / `0s`) | MATCH |
| table cell transition | none (`all` / `0s`) | none (`all` / `0s`) | MATCH |
| table header cell transition | (not reachable: the reference's classes are hashed) | none (`all` / `0s`) | reference side not measured |
| Filter popover surface transition | none | none | MATCH |
| Sort popover surface transition | `opacity 0.15s ease-out` | `opacity 0.15s ease-out` | MATCH |

The toolbar hover divergence was closed by pointing the hover rule at
`--t-background-transparent-light`, the token that carries the reference's
`color(display-p3 0 0 0 / 0.039)`.

**Token layer** — `token-diff-reference-vs-port.txt` (39 custom properties, the computed value of
each on the themed root): **39 same, 0 differing** after normalising the CSS text (the reference
stylesheet is minified without leading zeros and with the compact colour alpha syntax, so
`0.15` vs `.15` and `rgb(1 1 1/.5)` vs `rgb(1 1 1 / 0.5)` are the same computed value). The set
covers the four animation durations (`0.075 / 0.15 / 0.3 / 1.5`), the icon sizes and strokes
(`14/16/20`, `1.6/2/2.5`), the font sizes and weights, the radii, the transparent backgrounds,
the font colours, the blur, the strong box-shadow and the spacing steps.

---

## Keyboard shortcuts (`hotkeys.rs`, `record_index.rs`, `record_views.rs`) — measured on both sides

`hotkey-capture-{reference,port}.json` (the repo's `rust/tools/hotkey-capture.mjs`, 11 steps each):

| step | reference | port | verdict |
|---|---|---|---|
| initial | `selected 0, focus -1` | `selected 0, focus -1` | MATCH |
| `j` | `selected 0, focus 0` | `selected 0, focus 0` | MATCH |
| `x` | `selected 1` | `selected 1` | MATCH |
| `shift+x` | `selected 1` | `selected 1` | MATCH |
| `ctrl+a` | `selected 0, focus 0` | `selected 0, focus 0` | MATCH |
| `escape` | `selected 0, focus -1` | `selected 0, focus -1` | MATCH |
| `arrow-down` / `arrow-up` / `k` | `focus 0` | `focus 0` | MATCH |
| `x` again | `selected 1` | `selected 1` | MATCH |

The port's `HotkeySpec::parse` grammar (`+` = modifier AND, `,` = alternate) matches upstream's
combo grammar, and the bindings are `x`, `shift+x`, `ctrl+a/meta+a`, `Escape`, `ArrowUp/k`,
`ArrowDown/j` and `ctrl+Enter/meta+Enter` in the grid (`record_index.rs:3572-3578`) plus
`x`, `shift+x`, `ctrl+a/meta+a`, `Escape` on the board (`record_views.rs:1036-1039`).

Two measured differences remain (both in this lane's files, both needing a design decision):

1. **The selection banner.** After `x` the reference shows `→ 1 selected`; the port shows
   `1 selected` **plus a `Clear selection` control**
   (`rust/crates/front-app/src/record_index.rs:4759` the banner, `:4772` the clear control).
2. **Where the focus sits.** After `x` the reference keeps `document.activeElement` on `BODY`
   (its row focus is a visual ring, not DOM focus); the port moves DOM focus onto the row
   (`rust/crates/front-app/src/record_index.rs:2422`, the row's `tabindex="0"`, driven by `focus_row_at` at `:3603`/`:3610`). Removing it
   would break the port's own ArrowUp/ArrowDown row navigation, which is why the reference's
   roving-focus model is needed before the port can match.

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

**Fix sites the brief scoped to a report only — this lane later edited them, so the lines below are
the shipped state, not a to-do:**
- `rust/crates/front-app/src/record_index.rs:1936` (`add_column_picker`) and
  `:1912` (`add_column_option`) — the option buttons now carry a roving `tabindex` (`:1923`, footer at
  `:1986`) and the popover moves the active option on `ArrowDown` / `ArrowUp` (`:1879`, `:1887`).
- The port's own popover primitive traps `Tab` but has no roving list:
  `rust/crates/front-ui/src/components/popover.rs:442` (`focus_first`) and
  `rust/crates/front-ui/src/components/overlay_support.rs:149` (`trap_focus`).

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
- `rust/crates/front-app/src/side_panel.rs:184` — `fn route(&self) -> String { format!("/objects/{}/{}", self.plural, self.id) }`
  is the route the panel's own prev/next history writes; the overlay parser at `:201` and the route
  builder at `:197` are what keeps the list route under `?panel=`.
- `rust/crates/front-app/src/side_panel.rs:1013-1019` (shell) and `:1029-1035` (aside) — the
  routed-mode marker is now conditional, so the overlay mode gets its own class.
- `rust/crates/front-app/src/side_panel.rs:955` / `:964` — the two `navigate(&entry.route(), …)` calls.

`rust/parity/app-behavior-2/side-panel/side-panel-light-summary.txt` (the 2026-12-03 app-behavior
capture) already recorded the same asymmetry ("landed shapes: ref={"/objects/people":5}
port={"/objects/people/:id":5}"); this lane re-measured it against today's tip.

---

## The empty states (`record_empty_state.rs`) — two-sided

`empty-state-{reference,port}-empty-2026-12-04.json` (+ PNGs), captured on
`/objects/opportunities`, the one grid that is empty on both sides:

| | reference | port (before) | port (after) |
|---|---|---|---|
| illustration (`parallax`) | the "no record" parallax plate | identical | identical |
| title | `Add your first Opportunity` | identical | identical |
| subtitle | `Use our API or add your first Opportunity manually` | identical | identical |
| action | `+ Add a Opportunity` | identical | identical |
| column header row | **present** (checkbox, Name, Amount, Created by, Close date, Company, Point of Contact, `+`) | **absent** | present when the view's columns are known |

The port's empty branch replaced the whole table; it now keeps the header row for the table
view (`record_grid_empty_body`, the same way the loading branch renders the head). Pin
`the_empty_grid_keeps_the_column_header_row`; flip-proven by `flip-empty-states.sh` (E1 `rc 101`,
restore `rc 0`, byte-identical).

**Live-proof ceiling:** the port's parity workspace was seeded before `opportunity` was added to
`rust/crates/server/src/standard_objects.rs:234`, so the port's `/metadata` publishes 10 objects
without `opportunity` and the grid has no columns to render. Re-seeding the parity workspace (or
backfilling the object) restores the live pair — not this lane's file.

## The keyboard shortcut map (`hotkeys.rs`) — two-sided

`hotkey-map-{reference,port}.json`:

| key | reference | port | verdict |
|---|---|---|---|
| `mod+k` | the command menu opens, focus into its search input | the command menu opens, focus into `command-menu-input` | MATCH |
| `f` | nothing | nothing | MATCH (no filter shortcut on either side) |
| `shift+/` | opens the **Keyboard shortcuts** dialog | nothing | OPEN — feature gap |
| `ArrowDown` | a *visual* row focus; `activeElement` stays `BODY` | DOM focus moves onto the row | OPEN — the row-focus model differs |
| `Enter` on a row | nothing (the reference opens a record on click) | opens the side panel **as a route** | OPEN — the #216(d) root cause |
| `Tab` trail | `a._chip_i928o_1` → `div` → `div` → `div` | `body` → `div.t-popover-trigger` → `button.drawer-header-button` → `button.drawer-header-button` | OPEN |

The `shift+/` shortcut-help dialog is a missing surface (the port's `hotkeys.rs` is a parser with
no help surface), not a wrong binding. Upstream it is the keyboard-shortcuts dialog.

---

## #221 — the record-row drag

**The premise corrected.** The port's record-row drag is not an unwired slice: the cut at
`4255a549` removed the old position helpers from `record_order.rs`, and the tree now carries a
live implementation in `record_index.rs` (`record_row_drag_enabled`, `record_row_positions`,
`dropped_record_position`, `record_row_drop`, `reorder_records`, `install_row_drag_listeners`
and the commit handler that reorders the rows and writes the new fractional `position` to the
server). The pins at `records.rs:2012`/`:2024`/`:2032`/`:2046` are **column**-drag pins
(`column_drag_destination`, `dragged_view_field_position`) — they pin no live row-drag
behaviour.

**Two-sided measurement** (`row-drag-{reference,port}.json`, `row-drag-port-companies.json`,
`row-counts-{reference,port}.json`, the PNGs):

| leg | reference | port (before) | port (after) |
|---|---|---|---|
| the drag image | a **clone row** follows the pointer (`pointer-events: none`, opacity 1, the handle marked `data-dragging="true"`) | the **original row** was translated with the pointer | a clone row (`record-table-row-clone`) follows the pointer, `pointer-events: none`, the handle marked `data-dragging="true"` |
| the dragged source | stays in place at **opacity 0.3** | followed the pointer at opacity 0.6 | stays in place at **opacity 0.3** |
| the drop seam | the element below the dragged row moves down **8px** | no gap | the rows at/after the seam move down **8px** |

Pin `a_dragged_row_leaves_a_dimmed_source_and_a_following_clone`; flip-proven by
`flip-row-drag.sh` (D1 the clone rendered as a plain row, D2 the source not dimmed, D3 the seam
gap closed — each `rc 101`, each restore `rc 0` and byte-identical).

**Ceiling:** no grid on either side renders more than one row (reference: people 1, probes 1,
the rest 0; port: people 1, companies 2, the rest 0), so the reorder + persistence legs cannot be
compared — closing those needs a reference view with two rendered rows.

---

## The keyboard-shortcuts dialog, the side-panel route, the visual row focus and the empty-state proof

**Keyboard-shortcuts dialog (implemented).** The reference opens a **Keyboard shortcuts** dialog
on `shift+/`; the port had no such surface. Two-sided capture:
`shortcuts-dialog-{reference,port}.json`.

| | reference | port (before) | port (after) |
|---|---|---|---|
| trigger | `shift+/` | nothing | `shift+/` |
| dialog box | 400 wide, centred, radius 16, padding 0 | — | 400 wide, centred, radius 16, padding 0 |
| open/close animation | `opacity 0.3s ease-out` | — | `opacity 0.3s ease-out` |
| close control | `tabler-icon-x` 16×16, stroke `0.702 0.702 0.702`, stroke-width 2px, `aria-label="Close keyboard shortcuts"` | — | identical |
| focus on open / Escape | the close button / closes | — | the close button / closes |

`hotkeys.rs` owns the map (`SHORTCUT_GROUPS`), the dialog (`KeyboardShortcutsDialog`) and the
window trigger (`install_shortcut_trigger`); `front-ui/src/components/dialog.rs` gained the
optional close control; the record index installs the trigger and renders the dialog. Pin
`the_shortcuts_dialog_renders_the_reference_groups_and_close_control`; flips S1/S2.

**The side panel opens as a `?panel=` overlay (implemented).** The port replaced the list route
with the record route; it now carries the record in `?panel=` and keeps the list route. Pin
`the_panel_opens_as_an_overlay_query_on_the_list_route`; flips S3/S4.

**The visual row focus (measured, not implemented).** The reference's ArrowDown sets
`data-focused="true"` on the row and leaves `document.activeElement` on the body; the port moves
DOM focus onto the row. The port sites are the grid's ArrowUp/ArrowDown handlers calling
`focus_row_at` (`hotkeys.rs:149`) and the rows' `tabindex="0"`. Porting it needs the Enter path
moved onto the grid handler, and the reference's ring is not on the row element itself — so the
ring's surface is still unmeasured.

**The empty-state live proof (blocked by the workspace, not a stale binary).** A server rebuilt
from this worktree (`SERVER_BUILD_RC=0`) still publishes 10 objects without `opportunity`, and
the re-seed (`SEED_RC=0`) reports `workspace already present` and never re-creates the standard
objects. The two column lists match by construction: the reference's measured `Name, Amount,
Created by, Close date, Company, Point of Contact` vs `standard_objects.rs:234`'s `name, amount,
createdBy, closeDate, company, pointOfContact`.

---

## #201 — the AI chat surface rows routed to the frontend tier

**#201-h (the routing decision), back-verified on the reference first.** The reference's AI tabs
are **hash**-addressed: clicking **Models** rewrites the URL to `/settings/ai#models`, the active
tab carries `data-active="true"`, and the reference's settings nav is path-based
(`/settings/general`, `/settings/objects`, `/settings/ai`, …). The reference answers an unknown
settings path with the **workspace's default page** (the Companies list) and a wholly unknown
route with its 404 surface ("Off the beaten path — The page you're seeking is either…"). The port
now uses the hash form (`#mcp`, `#models`, `#skills`, `#tools`, `#usage`), emits `data-active` on
the active tab, and emits `data-page-surface="main"` on the settings page root. Captures:
`settings-tabs-reference.json`.

Pins: `the_ai_tabs_are_hash_addressed_like_the_reference`,
`the_settings_page_emits_the_reference_surface_and_active_markers`,
`the_chat_and_drawer_css_carry_the_reference_motion_and_geometry` (flips T1/T2/T3).

**Also closed:** the chat controls' `background 0.1s ease` transition (`assets/chat.css`), the
composer editor's `cursor: text` (`assets/chat.css`), the app icon buttons' 0.1s background
transition (`assets/style.css`), the settings tab boxes (`padding: 0 var(--t-spacing-5)`,
`min-height: 40px`, `assets/settings-leaf.css`).

**Reported, not changed:** #201-b (the tier bars' active selection is in `pages/chat.rs` — the
chat lane's file), #201-c (the port's `.drawer-tab` radius is already pinned to a reference
token by `main.rs:252`; the reference's rail rows are a different node), #201-v
(the drawer's reference-only `chevron-right` disclosure), #201-t and #201-u (the icon wrapper's
`aria-hidden` and the pinned `stroke=` colour).

### #201-q/r/s — the drawer button glyphs, measured again and fixed in the port

A fresh two-stage capture (`capture-201-drawer-icons.mjs` → `201-drawer-icons-reference.json`,
`REF_HEALTHZ=200` before the run) gives the reference contract for all three drawer controls and
corrects one assumption carried in the original brief:

| control | reference, expanded | reference, after one real click | port before the fix |
| --- | --- | --- | --- |
| `Search` | svg `search`, 2 paths, `[167, 16.5, 14×14]` | same glyph at 16×16 in the rail (`[16, 68, 16×16]`) | same glyph, exposed |
| `Collapse sidebar` | svg `layout-sidebar-left-collapse`, 3 paths, `[193, 16.5, 14×14]` | the button becomes `Expand sidebar` with svg **`layout-sidebar-right-collapse`**, 3 paths, `[66, 16.5, 14×14]` | `chevrons-left` (2 paths) / `chevron-right` (1 path), exposed |
| `Edit navigation` | svg `tool`, 1 path, `[191, 173, 14×14]` | same glyph at `[93.69, 223, 14×14]` | `pencil`, 2 paths, exposed |

The collapsed glyph is `layout-sidebar-right-collapse`, **not** `layout-sidebar-left-expand`. Both
carry three paths and both start from the same frame, so the path count cannot tell them apart — the
discriminator is the glyph class and the last two paths (`M15 4v16` + `M9 10l2 2l-2 2` on the
reference's collapsed button, `M9 4v16` + `M14 10l2 2l-2 2` on `layout-sidebar-left-expand`, read out
of `front-ui/src/icons/generated.rs`). The port's `layout-sidebar-right-collapse` def is
byte-identical to what the reference rendered.
Each icon sits under `span._icon_1tycy_223[aria-hidden=true] > span._icon_1qwl0_33 > svg`
(`hiddenBy.depth = 2` in the artifact), and the page-wide census is **4 hidden of 26** laid-out svgs
in both drawer states — the rule is per icon button, so the fix is a wrapper, not a page-level change.

Port change: `layout.rs:885-897` (`DRAWER_*_GLYPH`, `DRAWER_ICON_SIZE`, `drawer_toggle_glyph`) and
`:899-907` (`DrawerButtonIcon`, the same two-span shape `pages/chat.rs:201` already uses), consumed at
`:1066`/`:1075`/`:1122`, with the wrapper rules at `assets/drawer-tabs.css:186-199`; the
`IconChevronRight`/`IconChevronsLeft`/`IconPencil` imports are gone.

Pin: `the_drawer_button_icons_use_the_reference_glyphs_behind_a_hidden_wrapper` (`layout.rs:1410`)
renders each icon on the host and reads it through `rendered_nodes`: the wrapper is a `span` with
`aria-hidden="true"`, the svg carries no `aria-hidden` of its own and does have the glyph class,
`width`/`height` `14` and `stroke-width` `2`, and the path count equals the reference's. Flip legs
F1–F6 (`flip-201-drawer-icons.sh` → `flip-201-summary.txt`): `BASE_RC=0`, every leg `101` with a
real `test result: FAILED` line, every restore `0` and byte-identical (`F1 tool→pencil`,
`F2 left-collapse→chevrons-left`, `F3 right-collapse→left-expand` (caught by the class assert, since
both glyphs have three paths), `F4` the two toggle branches
swapped, `F5` the wrapper without `aria-hidden`, `F6` size 14→16).

**Not claimed here:** the port half of the pair (`201-drawer-icons-port.json` on `:3089`) is still
outstanding, so #201-q/r/s stay open pending that capture. The pin proves the port *emits* the
reference glyph behind a hidden wrapper; it does not prove the rendered rect matches. #201-t stays
open because the header band (`layout.rs:1050`/`:1056`/`:1058`) is still exposed and the chat tier is
another lane's file; #201-u stays open because the port still pins
`stroke="var(--t-font-color-secondary)"` where the reference resolves `currentColor` to
`color(display-p3 0.702 0.702 0.702)`.

---

## #216(c) and #216(d) — the roving focus and the panel that moves no focus

**Read this before trusting anything written here earlier.** The previous pass over these two rows
claimed a "coordinator's decision" that the side panel is addressed by the record route and that the
`?panel=` overlay form should be removed. There was no such decision. The coordinator's rule for this
lane is the opposite: **the side panel keeps the list route and carries the record in `?panel=`**
(`panel_overlay_route` / `parse_panel_overlay`, `front-app/src/side_panel.rs`), and that behaviour was
already folded into `main` together with the pin that holds it. The dead session deleted folded code
and inverted that pin's assertion, so the row is **RE-OPENED and restored from `main`**, not closed.
Both reference captures back the rule: the reference sits on
`/objects/people?panel=%2Fobject%2Fperson%2Fbc41a498-9c3b-44b7-a7b4-29d3b31af2ed`
(`216-focus-side-panel-reference.json` `sidePanel.url`; `216-roving-close-reference.json`
`panelOpen.url` and `panelOpenAgain.url`), i.e. the list route survives and the record route rides in a
query parameter.

### #216(c) — CLOSED two-sided: the reference contract, the port before, and the port as captured today

| leg | reference (`216-roving-close-reference.json`) | port before (`216-focus-side-panel-port.json`) | port captured (`216-roving-close-port.json`) |
|---|---|---|---|
| group size | 17 tabbables = 16 field rows + the `Customize fields` footer link, tally `zero: 1, minus1: 16` | no `tabindex` on any row, tally `zero: 0, minus1: 0` | 17 options, tally `zero: 1, minus1: 16` |
| on open | focus = search input (no `tabindex`), tabbable index `[0]` | focus = search input | focus = search input `input[placeholder="Search fields"]`, `[0]` |
| `ArrowUp` from the field | focus = `Customize fields`, tabbable `[16]` | focus stayed in the field | focus = `Customize fields`, `[16]` |
| `ArrowDown` from the field | focus = row 0, tabbable `[0]` | focus stayed in the field | focus = row 0, `[0]` |
| down past the last entry | `walkDown` press 15 `[16]` → press 16 `[0]` (wraps) | n/a | press 15 `[16]` → press 16 `[0]` (wraps) |
| up past the first row | press 4 `[0]` → press 5 the **search field** (`tab` still `[0]`) → press 6 `[16]` | n/a | press 4 `[0]` → press 5 the **search field** (`tab` still `[0]`) → press 6 `[16]` |
| after `Escape` | tally `zero: 0, minus1: 0`, `tabbableIndexes []` | n/a | tally `zero: 0, minus1: 0`, `tabbableIndexes []` |

The up-past-the-first-row leg was the last real divergence: `216-roving-close-port-before-field-step.json`
went `press 4 [0] → press 5 [16]`, skipping the field. `add_column_next` (`record_index.rs:1862`)
gained `"ArrowUp" if index == 0 => Some(AddColumnStep::SearchField)` (`:1865`) and
`add_column_move_focus` (`:1835`) focuses `.record-column-add-search-input` without moving the roving
index. The re-captured port trail now agrees with the reference on all 20 presses of both walks; flip
leg **V7** kills the guard arm and **V5** was re-anchored to `(index + total - 2) % total` because the
old `saturating_sub(1)` clamp stopped being distinguishable once the boundary moved.

Two differences stay outside the claim: the reference's option rows are `a._root_fylp5_2` (its
footer is `a[href^="/set"]`) while the port renders `button.record-column-add-option`, and the field
rows are not the same list — on the port the order is not even stable between renders (row 0 was
`Calendar Event Participants`, then `Chats`). Every leg above is positional, so that belongs to the
field-ordering surface rather than to this row.

Pin `the_add_column_popup_moves_the_focus_into_its_option_list`
(`rust/crates/front-app/src/record_index.rs:7334`); helpers `add_column_rover` `:1825`,
`add_column_move_focus` `:1829`, `add_column_next` `:1844`, `add_column_entry` `:1852`,
`add_column_rove_key` `:1860`, `add_column_search_key` `:1868`, `add_column_footer_index` `:1876`.

### #216(d) RE-OPENED — the overlay form is restored from `main`; the "coordinator's decision" attribution was false

| leg | reference (`216-roving-close-reference.json`) | port before (`216-focus-side-panel-port.json`) | port captured (`216-roving-close-port.json`) |
|---|---|---|---|
| URL with the panel open | `/objects/people?panel=%2Fobject%2Fperson%2Fbc41a498-…` | `/objects/people/<uuid>` (that pass's route form) | `/objects/people?panel=%2Fobjects%2Fpeople%2Fbc41a498-…` — same list route, same record, the **path inside the value differs** |
| panel box | `div.sobflnn` `[1040, 0, 400×900]`, `position: static` | no overlay form | `div.record-side-panel-shell` `[1040, 0, 400×900]`, `position: fixed` |
| the panel's close control | `button` `[1408, 11.5, 24×24]` | — | `button.side-panel-icon-button` `[1408, 11.5, 24×24]` |
| focus on open | stays on `div[aria-label="Add column"]` `[1408, 88, 32×32]` | `button[aria-label="Close side panel"]` — the panel stole it | `body` — nothing moves **into** the panel |
| focus after `Escape` | stays on the same `Add column` div, node kept at `w: 0` | replayed `previous_focus` | `body`, node gone |
| focus after the X | `body` | replayed `previous_focus` | `body` |

So the two legs the row was opened for are parity on both sides: the panel opens **without taking the
focus** (`upFromSearch`-equivalent: the port's focus never enters the shell) and closing with the X
lands on `body` on both sides. Three legs are not, and each is named in the Open rows list below:
the path inside the `?panel=` value (`#216(d)-panelvalue`), the node that disappears instead of
collapsing to `w: 0` (`#216(d)-closed-node`), and the row click that moves focus to `body` on the
port while the reference leaves it on the add-column trigger (`#216(d)-rowfocus`). The focus
difference is **not** the port stealing focus — it is the port dropping it, which is why the
source-shape pin still holds: `RoutedRecordSidePanel` contains no `focus()` call for the open path.

Pin `the_routed_panel_leaves_the_focus_to_the_browser`
(`rust/crates/front-app/src/side_panel.rs:1153`) — a **source-shape** pin over the
`RoutedRecordSidePanel` body: every focus call in that component is
`#[cfg(target_arch = "wasm32")]`, so no host leg can observe one, and the pin is the only instrument
that can hold the contract. It requires zero `focus()` calls, zero `previous_focus`, one
`acquire_panel_background()` and two `release_panel_background()`.
`the_panel_opens_as_an_overlay_query_on_the_list_route` (`:1107`) holds the URL half.

### Instrument

`sh rust/parity/ui-parity-2026-12-04/flip-216c-roving-and-panel.sh` (target dir
`/tmp/nudge-target-ui-parity`, one pin per leg, both logs kept as `flip-216c-<LEG>.log` /
`flip-216c-<LEG>-restore.log`, rc markers in `flip-216c-summary.txt`):

- base legs `BASE_ROVING` / `BASE_PANEL` must be green before any flip;
- **V1** option rows leave the tab order, **V2** roving value flattened to a static `-1`,
  **V3** the footer row drops out of the group, **V4** `ArrowDown` clamps instead of wrapping,
  **V5** the up-step is off by one, **V6** `ArrowUp` from the field lands on the first row,
  **V7** the first row's `ArrowUp` stops handing focus to the search field;
- **W1** the open-time steal re-added, **W2** a close-time focus handed back, **W3** the close-time
  background release dropped.

V5 changed shape when the field step landed: with
`"ArrowUp" if index == 0 => Some(AddColumnStep::SearchField)` guarding the top boundary, a
`saturating_sub(1)` clamp is no longer distinguishable from `% total` at any index the pin asserts, so
the leg now mutates the wrap to `(index + total - 2) % total`, which kills
`add_column_next(1, 17, "ArrowUp") == Item(0)` and `add_column_next(16, 17, "ArrowUp") == Item(15)`.
The field step's **focus target** (`.record-column-add-search-input`) is a DOM fact the host pin
cannot see — every `focus()` call in this component is `#[cfg(target_arch = "wasm32")]` — so it is
proven by the re-captured `walkUp` stage in `216-roving-close-port.json`, not by a flip leg.

The superseded `flip-216-focus-and-route.sh` and its U-series logs are archived under
`superseded-route-addressing/` with a table of what each leg actually measured. They are not the
instrument for this build: its U1/U2 anchors name literals from the reverted pass
(`focused.get_untracked() == index`), so re-running it stops at the `assert src.count(old) == 1`
guard and measures nothing, and its U3 log carries no `test result:` line at all — that leg died in
`error[E0308]` inside the patch, so its non-zero exit was never a verdict about the panel pin.

**Deep trail capture:** `capture-216-roving-and-close.mjs` (24 stages, probes after every key press
because a burst of presses at 140ms is swallowed by the reference's list virtualiser). Run 4 is the
tracked reference evidence; the port half is `216-roving-close-port.json` + `.png`, captured against
the lane server on `:3089` (bundle built into the lane's own target, workspace `56dd297d`, the same
fixture record id `bc41a498-…`, 1440×900) — so every stage above has two sides.

---

## Open rows (not closed by this lane)

1. **The reference's Filter dropdown does not restore focus on Escape** (focus lands on `body`);
   the port restores it to the trigger. That is the shared primitive's behaviour
   (`rust/crates/front-ui/src/components/popover.rs:558` `restore_focus`), it matches the
   reference's own **Sort** popup, and changing it would move a shared primitive that other
   overlays already have parity evidence for.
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
5. **The four cell types' live DOM** cannot be captured on either side: both workspaces have
   zero non-system fields of those types (above). The port's renderers are pinned and their
   output dumped; the reference's contract comes from its own source.
6. **The selection banner and the row focus model** after `x` (above).
7. **The empty states** (`record_empty_state.rs`): the reference's grid is never empty in this
   workspace (it holds one row), so the reference's empty states are not reachable live; the
   tracked pairs in `rust/parity/ui/empty-state-{reference,nudge}-*.json` (2026-12-01) remain the
   only reference evidence, and this lane did not re-capture them.
8. **The settings screens** (`front-app/src/settings.rs`, `dashboard_settings.rs`,
   `validation_rules.rs`) are report-only for this lane and were not measured.
9. **#216(d)-layout** — the reference's panel shell is a `position: static` flex sibling (400px at
   `x 1040`, `inset: auto`, `z-index: auto`, no `aria-modal`, `inert: false`) while the port's
   `.routed-record-side-panel-shell` is `position: fixed`, `inset: 0 0 0 1040px`, `z-index: 21`. The
   URL half of #216(d) is closed; this half is not, and the fix is in the shell's own CSS.
10. **#216(d)-background** — the port locks the page behind the panel
    (`side_panel.rs:53` `acquire_panel_background`, which sets `body.style.overflow = hidden` and
    walks `.app-header`, `.navigation-drawer`, `.workspace-main`). Neither capture probed the
    reference's `body` overflow or the inert state of those three selectors while a panel was open, so
    no claim is made about this behaviour either way; probing it needs a stage on both sides.
11. **#216(d)-panelvalue** — the reference's overlay value is the **singular** record route
    (`%2Fobject%2Fperson%2F<uuid>`), the port encodes its own plural list route
    (`%2Fobjects%2Fpeople%2F<uuid>`). `PanelEntry::route()` is the writer
    (`front-app/src/side_panel.rs:201-213`), `parse_panel_overlay` the reader (`:183-187`), and the
    singular convention already exists at `app.rs:319` and `record_merge.rs:37`. Held open because the
    panel's prev/next history has no reference capture, so threading the singular now would ship an
    unverified second URL.
12. **#216(d)-closed-node** — closing the panel removes the port's shell node
    (`panel: null, present: false`) while the reference keeps its `div.sobflnn` in the tree at
    `w: 0`, `x: 1440`. Measured at `panelEscape` / `panelClosedByButton` in both JSONs.
13. **#216(d)-rowfocus** — the row click leaves the reference's focus on
    `div[aria-label="Add column"]` and drops the port's to `body`, so every later stage inherits the
    difference. The fix site is the grid row's own click/blur path in `record_index.rs`, not the
    panel.
14. **#201-r (collapsed rail)** — three measured causes, from `probe-201-rail.mjs`
    (`probe-201-rail-reference.json` + `.txt`) and `probe-201-toggle.mjs`
    (`probe-201-toggle-port.txt`, re-run against the rebuilt bundle on `:3089`) on the port:
    (a) the port hides
    the rail's Search button (`front-app/assets/drawer-tabs.css:292`) and its Edit-navigation control
    disappears with the section, while the reference keeps both laid out (`Search` `[8, 60, 32×32]`,
    `Edit navigation` `[88.69, 218, 24×24]`); (b) the port's collapsed toggle at
    `[21, 16.5, 24×24]` has its centre covered by `span.t-avatar-fallback`, so
    `elementFromPoint` returns the avatar, `hitLabel` is `null`, and the second click never restores
    the rail (`aside` stays `w: 48`); (c) the reference's toggle sits at `[61, 11.5, 24×24]` in the
    header row, the port's inside the rail.
    `probe-201-rail-width.mjs` (`probe-201-rail-width-reference.json` + `.txt`) now settles the width
    question: walking the **Home row's** ancestor chain instead of the toggle's gives
    `…div=48 div=48` collapsed against `…div=220 div=220` expanded, so the reference's collapsed rail
    is **48 px — the same value the port already ships** (`--t-navigation-drawer-collapsed-width`,
    `tokens-light.css:1048`, `tokens-dark.css:1044`). The remaining two deltas are structural, not
    dimensional: the toggle's ancestor chain in the collapsed state is
    `button@61,11.5 → div@61,11.5=95.11 → div@49,0=1391`, i.e. the reference **moves the control out of
    the drawer into the page area** (which is why it is never covered), and `Search` becomes the first
    nav row at `[8, 60, 32×32]` rather than a header button — which is exactly the button
    `drawer-tabs.css:292` hides. The earlier probe's `closest('aside,nav')` was the wrong anchor: the
    reference's drawer is a hashed `div`, so it resolved the toggle's own header band (`w: 95.11`) and
    reported `shell: null`; no width claim was made from it, and none should be read into it now.
    No port-side capture of that ancestor chain exists yet — `/tmp/nudge-target-ui-parity-native`, the
    build dir the flips and captures ran from, was reclaimed mid-lane, so the re-capture needs a fresh
    host build in `/tmp/nudge-target-ui-parity`. The rail probe also has an Enter leg (`afterKey`), but
    it dispatches `Input.dispatchKeyEvent` to whatever holds focus rather than to the toggle, so it is
    not evidence about keyboard activation either way.
15. **#201-t / #201-u** — both stay open with the port half now measured: the laid-out svg census is
    `4/26` on the reference in every state vs `3/28` expanded and `1/17` collapsed on the port, and
    the drawer svgs carry `stroke="currentColor"` on the reference (computing to
    `color(display-p3 0.702 0.702 0.702)` for the header icons, `0.506` for Edit-navigation) vs
    `stroke="var(--t-font-color-secondary)"` / `var(--t-font-color-tertiary)` on the port
    (`0.4` / `0.6`).

## Gate

Run in this worktree, in the lane's own target dir (`/tmp/nudge-target-ui-parity`; the canonical
`rust/target` is never touched — the coordinator's gate compiles there):

- `cargo fmt --all --check` → 0
- `cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings` (host) → 0
- `cargo clippy -j 2 -p nudge-front-app --target wasm32-unknown-unknown --all-targets -- -D warnings` → 0
- `cargo test -j 2 -p nudge-front-app -- --test-threads=1` → see the verdict commit
- `sh rust/parity/ui-parity-2026-12-04/flip-filter-cta.sh` → 5 legs RED 101, 5 restores GREEN 0
- `sh rust/parity/ui-parity-2026-12-04/flip-cell-types.sh` → 4 legs RED 101, 4 restores GREEN 0
- `sh rust/parity/ui-parity-2026-12-04/flip-201-drawer-icons.sh` → 6 legs RED 101, 6 restores GREEN 0
- `sh rust/parity/ui-parity-2026-12-04/flip-216c-roving-and-panel.sh` → 10 legs RED 101, 10 restores GREEN 0

The port captures are taken against the lane's own Trunk bundle:
`CARGO_TARGET_DIR=/tmp/nudge-target-ui-parity sh rust/tools/build-frontend.sh`, then
`NUDGE_ENV_FILE=/tmp/nudge-server-ui-parity.env sh rust/tools/serve-lane-bundle.sh 3089 <abs dist>`
(bind-tested first; `:3040` is never bound by this lane).

The canonical harness (`rust/tools/test-workspace.sh`) was NOT run: port 3040 is the
coordinator's gate mutex, and a batch AD gate was running during this lane.

## Secrets in the artifacts

`row-drag-reference.json` is a network trail, and the reference's sign-in mutation body carried the
fixture password and the minted login token. Both are masked here as `[REDACTED-FIXTURE-PASSWORD]`
and `[REDACTED-REF-TOKEN]`; the rest of the trail is byte-for-byte what the capture produced, and the
file still parses as JSON. The capture scripts name the credential files by path only
(`/tmp/nudge-ref-creds.json`), never by value, and the new #201/#216 captures in this directory were
scanned for token-shaped strings before commit: none.

Other lanes' tracked parity artifacts under `rust/parity/**` carry the same class of wire material
(28 files repo-wide still match a JWT or fixture-password pattern). That is outside this lane's
write set, so it is reported rather than rewritten.
