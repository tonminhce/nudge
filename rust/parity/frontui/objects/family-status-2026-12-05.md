# The live objects surface — per-family status (front-ui-2 lane, 2026-12-05)

Two-sided capture: `rust/parity/frontui/objects/objects-surface-{reference,port}.json` (+ PNG). The probe
reads the container's computed style, the rules that match it, the closed header's children and the first
row's box, on both sides, in the same run.

| family | reference | port after the fix | state |
|---|---|---|---|
| `header-label-box-height` (6) | label box `h 31`, `bottom 119` | label box `h 31`, `bottom 119` | **CLOSED** — `.record-header-title` no longer pins `height: var(--t-spacing-8)` (32px) inside a cell whose content area is 31px; it fills the cell instead (`height: 100%`). Pin `the_header_label_box_fills_the_reference_cell`; flip `objects-css-flip.sh` C1 = 101, restore = 0 |
| `row-text-cell-separator` (2) | row text `BBob Diaz- 7 days ago` | row text `BBob Diaz- 7 days ago` | **CLOSED** — the actor cell renders the raw name (`- ` = dash + space), so the space between the actor cell and the date cell matches the reference byte for byte |
| `container-min-width` (1) | `min-width: auto`, `width: 1340px` | `min-width: auto`, `width: 1219px` | **CLOSED on the scored leg** — the explicit `min-width: var(--record-min-width)` is gone from `.record-index .record-table` (`style.css`); the probe now lists **no** matching `min-width` rule and the container's inline style carries only the column custom properties. The earlier `1340px` reading came from a bundle built before the change. The container's **width** now
differs (the reference's table is as wide as its columns sum, 1340px; the port's table is 100% of its
shell, 1219px, and its row overflows to 1332px) — the width was never a scored leg, but it is the next
thing to match: sizing the port's table to its content (`width: fit-content`) would give the reference's
1340px without pinning a `min-width`. Pin `the_table_container_keeps_the_reference_min_width`; flip `objects-css-flip.sh` C2 = 101, restore = 0 |
| `row-test-hooks` (3) | no `data-record-id`, `data-row-index` or `tabindex` on the row | carries all three | **INTENTIONAL** — the port's row focus and keyboard contract addresses rows through those attributes, and the UI instrument reads the same attributes. Kept on purpose, documented here rather than left ambiguous |
| `row-positioning` (4) | `position: relative` | `position: absolute` | **OPEN — mechanism** — the port virtualises its rows and places them with an inline `top`; the reference lays its rows out in flow. The row boxes are the same on both sides, so this is a DOM-mechanism difference, not a geometry one |
| `container-runtime-style-text` (1) | the container's text carries a scoped `<style>` element with the per-column width rules (`[id="record-table-people-…"] div.record-table-column-field-N { width: var(--record-table-column-field-N); min-width: …; max-width: …; }`) | no style element inside the container | **OPEN — mechanism, and the computed contract is already met** — the reference's `<style>` node is only how it reaches its column widths; measured on both sides, field-0 reads `210px` and field-1/2/3 read `150px` (`min-width` and `max-width` the same) on the reference **and** on the port, which sets them per cell inline (`min-width: {width}; max-width: {width}; width: {width}`, `record_index.rs:1543`). The DOM shape differs, the computed result does not, so the row stays filed as a mechanism difference rather than a style divergence |

The motion tier's remaining families, with the decision on each:

- `token-format` (5 rows) — **a serializer difference, not a token divergence**: the reference's served
  stylesheet is minified without leading zeros (`.15`), the port's authored stylesheet writes `0.15`; both
  are the same seconds. The reference's own source of truth is the minified stylesheet it serves, so the
  differ must normalise the literal before comparing.
- `animated-node-tag` (4 rows) — the reference renders the column menu item as a `div`, the port as a
  `button` (the grip-focusability change): a DOM-shape difference.
- `animated-element-set` (4+1) — the port's shell renders animated nodes the reference does not
  (`All People`, `Attachments`, `Avatar`, …): a DOM-shape difference.
- `transitionProperty` (8 rows) — the documented `Probes` **label collision**: on the reference that text is
  the record-detail panel, on the port the drawer nav item. The label does not name the same element on the
  two sides, so the rows are a measurement artifact, already excluded from the count by the differ's
  `COLLISION_LABELS`.
- the duplicated `Options` rows (11) — the reference's `Options` element appears once and the port's twice,
  so each of its props is compared twice: a duplicated control, not a style delta.
