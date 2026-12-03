# People-index re-capture lane — handoff notes (2026-12-03)

Branch `feature/people-index-recapture2`, base main `973536e4`. This file lists rows this lane did NOT
change because the owning code is outside the lane's exclusive ownership
(`record_index.rs`, the grid CSS under `crates/front-app/assets/`, `rust/parity/people-index/**`,
`rust/tools/capture-record-index.mjs`). Each hunk is the exact change, with the measured reference
value it has to match.

## 1. `nameChip` root element is a `div`, the reference root is an `a`

Owner: `rust/crates/front-ui/src/components/chip.rs:96-141` (design-system crate, not touched here).

Measured reference root, from `reference-people-after-2026-12-03.json` → `dump.nameChip.html`:

```html
<a href="/object/person/bc41a498-9c3b-44b7-a7b4-29d3b31af2ed?viewId=538996b0-c9a9-5aa3-984b-d089e618e53e"
   data-click-outside-id="link-chip-click-outside-id" data-size="sm" data-variant="soft"
   data-color="primary" data-shape="square" data-weight="regular" data-clickable=""
   data-truncate="" class="_chip_i928o_1" style="--tw-chip-max-width: 210px;">
```

Port root: `<div class="t-chip" data-variant data-shape data-size data-color data-weight>` — no
`href`, no `data-click-outside-id`, no `data-clickable`, no `data-truncate`, no `--tw-chip-max-width`.
Upstream source for the same node:
`packages/twenty-front/src/modules/object-record/record-table/record-table-cell/components/RecordChip.tsx`
renders `LinkChip` (`getLinkToShowPage`) for the label identifier, and `ui/chip/components/Chip.tsx`
switches the root element through its `render` prop.

`Chip` has no link support today (`chip.rs:96-108` props), so the app crate cannot ask for an anchor.
Required change, additive and default-off:

```rust
#[prop(optional)] href: Option<String>,
#[prop(optional)] click_outside_id: Option<String>,
) -> impl IntoView {
    let body: AnyView = view! {
        <>
            {start}
            <span class=CHIP_LABEL_CLASS>{children()}</span>
            {if end_element_divider { Some(view! { <span class=CHIP_END_DIVIDER_CLASS></span> }) } else { None }}
            {end}
        </>
    }.into_any();
    match href {
        Some(link) => view! {
            <a class=root_class href=link data-click-outside-id=click_outside_id
               data-variant=variant.as_str() data-shape=shape.as_str() data-size=size.as_str()
               data-color=color.as_str() data-weight=weight.as_str()
               data-truncate=truncate.then_some("") data-clickable=is_clickable.then_some("")
            >{body}</a>
        }.into_any(),
        None => view! { <div class=root_class /* unchanged attributes */ >{body}</div> }.into_any(),
    }
}
```

The `--tw-chip-max-width: 210px` inline value is the reference cell width minus the record-chip
inset; it belongs with the caller, not in the design system.

Call-site work this lane can do once `href` exists, in files it owns:
- `crates/front-app/src/record_index.rs:1381` `record_table_cell(field, record, is_label_identifier)`
  has neither the object singular name nor the active view id, so it needs a fourth argument
  (`record_link: Option<&str>`) built by the row renderer from
  `crate::record_merge::merged_record_path(&object.name_singular, &record_id)`
  (already used at `record_index.rs:3127`) plus `?viewId={activeViewId}`.
- Callers to update: `record_index.rs:1969` (row), `crates/front-app/src/dashboard_widget_body.rs:263`
  (dashboard mini-table; upstream renders a link chip there too but without `viewId`), and the
  in-file fixtures at `record_index.rs:5564`, `:5567`, `:5609`, `:5616`, `:5674`, `:5681`, `:5688`,
  `:5729`.
- Note the port's row-click target is `/objects/{plural}/{id}` (`record_index.rs:1930`, route
  declared at `crates/front-app/src/app.rs:317`), while the reference chip links to
  `/object/{singular}/{id}` (`app.rs:319` → `RecordShowPage`). A link chip inside the row therefore
  needs the singular form; the row's own activation path is a separate question this lane did not
  re-open because it is app behaviour, not a DOM pair.

## 2. `row0` is absolutely positioned by the port's virtualization

Owner: `crates/front-app/src/record_index.rs:1928` (and the skeleton row at `:1985`), plus
`.record-table-row { position: absolute }` in `crates/front-app/assets/style.css`.

Reference measures `position: relative` with the rows in normal flow; the port stacks rows with
`style="top: {index * ROW_HEIGHT}px"` inside a spacer track driven by `virtual_range`
(`record_index.rs:338`). Closing this pair means replacing the absolute-offset window with flow
layout plus top/bottom spacers (the reference keeps full row flow and virtualises by rendering only
the visible slice), which changes scroll behaviour for every index page. Left open deliberately:
it is a redesign, not a style value, and it is the only remaining geometry family that is not a
column-width consequence.

## 3. Instrument rows that are NOT port divergence

Owner: `rust/tools/capture-record-index.mjs` (fixed here) and `rust/tools/diff-record-index.mjs`
(not changed — row contract is shared with other parity lanes).

- `recordCount`, `emptyState`: the reference side passes literal `null`
  (`capture-record-index.mjs:309-310`), so any row on those keys is one-sided by construction.
  Verdict in the ledger is UNPROVEN, not a delta.
- `titleHeading`: upstream `RecordIndexPageHeaderTitle.tsx:35` returns a bare fragment `<>{label}</>`,
  so the reference has no title element for the port's `<h1>` to pair with. The resolver on the
  reference side walks up to a wrapper `div`, which is why 8 rows appeared. UNPROVEN.
- `diff-record-index.mjs:81` prints `structure.tag` as `${tag}.${cls}`. Linaria hashed classes
  (`_chip_i928o_1`) can never equal the port's `t-chip`, so the display string looks unfixable even
  though the pushed condition is `a.tag !== b.tag` only. Anyone reading these rows should compare the
  tag, not the printed suffix.

## 4. Round 6/7 closures (measured on `reference-people-r6.json` / `nudge-people-r6.json`)

`filterButton.display` and `optionsButton.display` (`inline-flex` -> `flex`) were not a cascade
override. The port rendered both buttons as direct children of the flex row, and a flex item's outer
display type is blockified (`inline-flex` -> `flex`). The reference reaches `x=1270`/`x=1366` through
an extra container per button (`Dropdown.tsx:45-50` `StyledClickableComponent`,
`height: fit-content; width: auto`), so its buttons are not flex items. The reference's Sort trigger
*is* a direct flex child, which is why its computed `display` is `flex` on both sides and never showed
as a row. Fix: `.record-index-toolbar-action` wrappers around the Filter and Options buttons only
(`record_index.rs`, rule in `assets/parity-cells.css`), pinned in
`the_frozen_column_rules_are_live_and_carry_the_measured_ladder`.

`row0` was 32px short of the reference (1300 vs 1332) because the trailing `add-column` cell had no
width rule. Upstream sizes it with one class rule shared by head, body and footer rows
(`RecordTableStyleWrapper.tsx:163-166`), so the port now carries the same three declarations.

`viewChip.margin` was `0 0 0 4px` on the reference and `0px` on the port at an identical box
(`x=257 w=61.94` both sides): the reference puts 4px on the child
(`ViewPickerDropdown.tsx:38-39` `StyledViewName { margin-left: spacing[1] }`) and no gap on the host,
while the port used `.view-picker-trigger { gap: 4px }`. Switched to the reference's model
(`gap: 0` plus `margin-left: var(--t-spacing-1)` on the name and the count) so the declared model and
the measured geometry move together.

Correction to section 3 above: pointing the title resolver at the flex wrapper on both sides did NOT
leave `titleHeading` UNPROVEN. Round 6 measures one surviving row on that key,
`text.ownText ref="People" port=""`, caused by the port's `<h1>` inside `.record-title`
(`record_index.rs:1492`, pinned by the test at `:5808`) while upstream renders the label as a bare
fragment child. Seven of the eight rows that key claimed are closed.

## 5. `gridShell.minWidth` — the mechanism, for whoever picks up the scroll container

The last style row on the shell is not a declaration someone forgot to delete; it is the port's
substitute for a container the port does not have. Measured in
`rust/parity/people-index/reference-people-2026-12-03-r7.json` and
`nudge-people-2026-12-03-r7.json` (`dump.gridShell.ancestors`, innermost first):

- reference: shell `div.s16b0281` @221,88 1340x130 computed `min-width: auto` `width: 1340px`, parent
  `div._17c9glx` @221,88 1340x797 `overflow: visible` `width: 1340px`, grandparent
  `div._1e6bfi3.scroll-wrapper-x-enabled` @221,88 1219x812 `overflow: auto/auto`.
  `probe-reference-2026-12-03-r7.json` shows the shell matches only `div` (user-agent) and
  `.s16b0281 { width: 100%; display: flex }` — no `min-width` declaration anywhere on the shell.
- port: shell `div.record-table` @221,88 1340x130 computed `min-width: 1340px` `width: 1340px`, parent
  `div.record-index` @221,48 1219x837 `overflow: visible`, grandparent `main.workspace-main`
  @220,48 1220x852 `overflow: auto/auto`. The 1340 comes from
  `assets/style.css:335` `.record-index .record-table { width: 100%; min-width: var(--record-min-width) }`.

So the reference reaches 1340 because a content div between the scroller and the shell is already
1340 wide; the shell is a plain `width: 100%` child of it. The port has no such pair, so it pins the
floor on the shell itself. Upstream sources: `RecordTableWithWrappers.tsx:63-73`
(`StyledRecordTablePrintBoundary { display: contents }` wrapping `ScrollWrapper`),
`ui/utilities/scroll/components/ScrollWrapper.tsx:11-21` (base `overflow-x: hidden`,
`&.scroll-wrapper-x-enabled { overflow-x: overlay }`), `RecordTableWidthEffect.tsx:19-40`
(ResizeObserver reading the scroller's `clientWidth`).

Shape of the fix, NOT applied in this batch: insert a scroller plus a content div between
`record_index.rs`'s `.record-index` host and the `.record-table` shell, give the content div
`min-width: var(--record-min-width)`, and drop the `min-width` from `style.css:335` so the shell keeps
only `width: 100%`. Why it waits: `overflow-x: auto` on a new block makes `overflow-y` compute to
`auto` as well (`visible` is not preservable when the other axis scrolls), which moves vertical
scrolling out of `main.workspace-main` into the new box. The virtualized rows
(`record_index.rs:1928`, `:1985`, `virtual_range` at `:338`), the sticky head band and the frozen
column `left` ladder are all measured against the current scroller, so the change needs its own batch
with a scroll-position re-capture rather than riding in on a width row.

## 6. The `recordCount` leg was blind, not clean

Section 3 listed `recordCount` as one-sided by construction. It was worse than unproven: the reference
leg was hardcoded to null, so the key could never report anything but `reference-missing`, and the
adornments span carried five measured deltas that nobody saw. Round 8 resolves the span through the
view chip's parent on both sides (`capture-record-index.mjs:315-320`) and dumps it
(`dump.recordCount`), which shows the cause in the reference's own HTML:

```html
<span class="s1oavrdv">· 1 <svg class="tabler-icon tabler-icon-chevron-down" width="14" height="14"></svg></span>
```

Upstream `ViewPickerDropdown.tsx:100-103` renders `· {count}` and `IconChevronDown` as siblings inside
one `StyledDropdownLabelAdornments` span (`:29-35`: `align-items:center`, `display:flex`,
`flex-shrink:0`, `gap:spacing[1]`, `margin-left:spacing[1]`). The port had the chevron as a sibling of
the count span, so its span measured `display:block`, `align-items:normal`, `gap:normal` and 12.81px
instead of 30.83px. Both moved in `record_index.rs:4221-4225` plus the rule at
`parity-cells.css:374`; round 9 measures `w=30.83` reference against `w=30.81` port with the same kid
list and no row on the key.

One field the pair cannot report: the round-8 style maps differ on `textAlign`
(reference `start`, port `center`). The port value comes from the user-agent `button` rule because
`.view-picker-trigger` is a real `<button>` while upstream uses a div
(`ViewPickerDropdown.tsx:88`). `STYLE_KEYS` in `rust/tools/diff-record-index.mjs:15-22` does not list
`textAlign`, so the row never appears; whoever adds it to the compared set should expect this and the
other button-derived properties to surface at the same time.

Determinism for these rounds, from the retained diffs: `diff-2026-12-03-r7.json` and
`diff-2026-12-03-r7b.json` carry the same 5 rows field by field, and
`diff-2026-12-03-r8.json` and `diff-2026-12-03-r8b.json` the same 9. In round 9 the keys answering
`found:false` are `["footerDrag","emptyState"]` on both sides, so no surviving row rests on a node
only one side can see.
