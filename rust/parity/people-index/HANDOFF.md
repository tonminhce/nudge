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
