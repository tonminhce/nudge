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
| RATING | `CellContent::Rating` → `record_table_rating` (a `role="slider"` 5-star control) | `rust/crates/front-core/src/record_fields.rs:475` → `rust/crates/front-app/src/record_index.rs:1688` |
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
`ArrowDown/j` and `ctrl+Enter/meta+Enter` in the grid (`record_index.rs:3401-3407`) plus
`x`, `shift+x`, `ctrl+a/meta+a`, `Escape` on the board (`record_views.rs:1036-1039`).

Two measured differences remain (both in this lane's files, both needing a design decision):

1. **The selection banner.** After `x` the reference shows `→ 1 selected`; the port shows
   `1 selected` **plus a `Clear selection` control**
   (`rust/crates/front-app/src/record_index.rs:4583` the banner, `:4597` the clear control).
2. **Where the focus sits.** After `x` the reference keeps `document.activeElement` on `BODY`
   (its row focus is a visual ring, not DOM focus); the port moves DOM focus onto the row
   (`rust/crates/front-app/src/record_index.rs:2262`, the row's `tabindex="0"`). Removing it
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

**Fix sites (NOT edited — the brief scopes #216 to report):**
- `rust/crates/front-app/src/record_index.rs:1792` (`add_column_picker`) and
  `:1771` (`add_column_option`) — the option buttons carry no `tabindex` and the popover has no
  `ArrowDown` / `ArrowUp` handler that moves the active option.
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
- `rust/crates/front-app/src/side_panel.rs:185` — `fn route(&self) -> String { format!("/objects/{}/{}", self.plural, self.id) }`
  is the route that replaces the list route.
- `rust/crates/front-app/src/side_panel.rs:977` — `class="record-side-panel-shell routed-record-side-panel-shell"`
  is the routed-mode marker; the overlay mode needs its own class and a `?panel=` route shape.
- `rust/crates/front-app/src/side_panel.rs:919` / `:928` — the two `navigate(entry.route())` calls.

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
token by `main.rs:252`; the reference's rail rows are a different node), #201-q/r/s and #201-v
(the drawer's glyph call sites in `layout.rs`), #201-t and #201-u (the icon wrapper's
`aria-hidden` and the pinned `stroke=` colour).

---

## #216(c) and #216(d) — the roving focus and the route-addressed panel

**#216(c) CLOSED.** The reference's add-column popover hands the focus from the search field to
its option list on ArrowDown, with a roving `tabindex` (`0` on the focused option, `-1` on the
rest). The port now does the same: the options carry the roving tabindex, the search field hands
the focus to the first/last option, and the options move the focus with the arrow keys. Pin
`the_add_column_popup_moves_the_focus_into_its_option_list`; flips U1/U2.

**#216(d) CLOSED per the coordinator's decision** (route addressing, the overlay form removed):
the panel's target comes from the route's `id`/`plural` again, the index's row activation
navigates to the record route, and the `?panel=` overlay form is gone. Pin
`the_side_panel_is_addressed_by_the_record_route`; flip U3.

**Measured caveat:** the reference's own deep link is
`/objects/people?panel=%2Fobject%2Fperson%2F<uuid>` (the list route survives, the record route
rides in a query parameter), so opening a record from the reference's index does not replace the
list route — the port now does replace it. The reference's record route is the singular
`/object/person/<uuid>`, the port's is the plural `/objects/people/<uuid>`.

**Still open on this row:** the reference's command-menu/side-panel trigger resolves from a record
page at `[1404, 11.5, 24x24]`; the port's equivalent trigger is mounted only inside the chat
view (`pages/chat.rs`, the chat lane's file), so the port's record view has no trigger at that
position — the surface exists in the title row instead.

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

## Gate

Run in this worktree, in the lane's own target dirs (`/tmp/nudge-target-ui-parity`,
`/tmp/nudge-target-ui-parity-native`):

- `cargo fmt --all --check` → 0
- `cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings` (host) → 0
- `cargo clippy -j 2 -p nudge-front-app --target wasm32-unknown-unknown --all-targets -- -D warnings` → 0
- `cargo test -j 2 -p nudge-front-app -- --test-threads=1` → see the verdict commit
- `sh rust/parity/ui-parity-2026-12-04/flip-filter-cta.sh` → 5 legs RED 101, 5 restores GREEN 0
- `sh rust/parity/ui-parity-2026-12-04/flip-cell-types.sh` → 4 legs RED 101, 4 restores GREEN 0

The canonical harness (`rust/tools/test-workspace.sh`) was NOT run: port 3040 is the
coordinator's gate mutex, and a batch AD gate was running during this lane.
