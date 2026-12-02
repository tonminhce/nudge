# Overlay motion — two-sided capture, 2026-12-02

Lane: `feature/overlay-motion`. Branch base: main `aa4ef14d`.

Tool: `rust/tools/overlay-auth-parity.mjs` (authenticated, two-sided; drives
`rust/tools/ui-parity-cdp.mjs` against Chrome for Testing 158). Port leg captured
live against current-main `http://127.0.0.1:3000` (CSS hash identical to
`crates/front-app/assets/primitives.css` on this branch; `git diff` clean). Reference
leg is the stored `rust/parity/overlays/u1auth-reference.json` (captured
2026-12-01T17:55:29Z) — the reference app is read-only and its session token had
expired, so the reference side is not re-captured here.

Artifacts:
- `rust/parity/overlays/u1auth-motion-before-port.json` — authoritative port capture (current main).
- `rust/parity/overlays/overlay-motion-transition-diff.json` — per-surface, per-layer port-vs-reference transition table.
- `rust/parity/overlays/u1auth-motion-before-*-port.png` — one screenshot per surface.

## What the capture shows

Every overlay the port actually renders already animates on Twenty's tokens. The
remaining table deltas are either capture node mis-grabs or controls that live in
files owned by another lane. **No legitimate in-scope change to
`crates/front-app/assets/primitives.css` or `crates/front-ui/src/components/**` is
warranted**, and none was made.

Reference animated surface = base-ui shared `_content` popup at `opacity 0.15s
ease-out` (the U1 close-out ground truth, `rust/UI_PARITY.md:95-189`). Port animated
surface = `.t-menu-root` / `.t-popover-content` / `.t-select-popup` at
`opacity calc(var(--t-animation-duration-fast) * 1s) ease-out` = `0.15s ease-out`
(`primitives.css:144`, `:162`, `:202`).

| surface | port animated layer | reference animated layer | verdict |
| --- | --- | --- | --- |
| menu-workspace | `.t-popover-content` 0.15s ease-out | `_content` 0.15s ease-out | MATCHED |
| menu-options | `.t-menu-root` 0.15s ease-out | `_content` 0.15s ease-out (ref row in diff is a listbox mis-grab) | MATCHED |
| dialog-aggregate | `.t-menu-root` 0.15s ease-out | `_content` 0.15s ease-out | MATCHED (was "missing" — it renders) |
| panel-side-panel | `.record-side-panel-shell` width 0.3s ease | width 0.3s ease | MATCHED |
| popover-filter | `.record-filter-bar` all 0s (inline form) | all 0s (inline) | MATCHED — see note |
| popover-sort | `.record-sort-bar` all 0s (inline `<select>`) | `_content` 0.15s ease-out (popup) | STRUCTURAL — off-limits |
| menu-column-header | not found (no control) | `_content` 0.15s ease-out | FEATURE GAP — off-limits |
| dialog-add-column | not found (no control) | `_content` 0.15s ease-out | FEATURE GAP — off-limits |

## The three mission-flagged deltas, resolved

1. **menu-options / popover-sort "still 0s ease on the port".**
   - `menu-options`: measured `0.15s ease-out` on `.t-menu-root` in the fresh capture
     (`u1auth-motion-before-port.json`), identical to the stored capture. The port was
     never at 0s; the `all 0s ease` reference row in the diff is the tool grabbing the
     reference listbox instead of the animated `_content`. Nothing to change.
   - `popover-sort`: the port renders sort as an **inline bar**, not a popup —
     `record_index.rs:3314` `<div class="record-sort-bar">` with a native
     `<select class="record-sort">` at `:3315`. There is no `.t-popover-content`/
     `.t-menu-root` node to give a 0.15s transition. The reference opens sort as a
     base-ui popup. This is a structural UI difference in the record grid, which belongs
     to the record-visual-diff lane (`record_index.rs` is off-limits here), not a motion
     declaration. Handed off below.

2. **popover-filter.surface 0.1s ease vs reference 0s ease.**
   The port filter is likewise an **inline form** (`record_index.rs:3378`
   `<form class="record-filter-bar">`, "Add filter" at `:3442`), so its leaf/container/
   positioner are `all 0s ease` — and the reference filter resolves to `all 0s ease` too.
   The only `0.1s` value is the tool grabbing the toolbar **Filter** `.t-button` as the
   "surface", whose `background 0.1s ease` is the legitimate
   `--t-clickable-element-background-transition` hover transition, not an overlay motion.
   Changing it would alter button hover, not popup motion. Left as-is (mis-grab).

3. **Three "missing" surfaces.**
   - `dialog-aggregate`: **found and animated** — the "Calculate" footer cell opens a
     `.t-menu-root` (Count/Percent/None) at 0.15s ease-out, matching the reference
     (`record_aggregates.rs:6` uses `Menu`, `CALCULATE_LABEL` at `:14`). Screenshot
     `u1auth-motion-before-dialog-aggregate-port.png` shows the open popup.
   - `menu-column-header`: **no such control on the port** — the column `<th>` cells have
     no `aria-haspopup="menu"` (the only `aria-haspopup="menu"` in the file,
     `record_index.rs:3817`, is the create-row "Options" button). The reference opens a
     column-header menu. Feature gap in the record grid, off-limits.
   - `dialog-add-column`: **no such control on the port** — there is no "Add column"
     trigger; the capture tool fell back to focusing the Filter button
     (`u1auth-motion-before-dialog-add-column-port.png`). Feature gap, off-limits.

## Open rows (owners outside this lane)

- **popover-sort popup** — render sort as a base-ui-style popup (`.t-select-popup` /
  `.t-menu-root`, 0.15s ease-out) instead of the inline `record-sort-bar` native select.
  Owner: record-visual-diff lane, `rust/crates/front-app/src/record_index.rs:3314-3315`.
  Once it renders a primitive overlay, the motion is already correct via `primitives.css`.
- **menu-column-header** — add the column-header menu trigger; the popup motion is free
  once it uses `.t-menu-root`. Owner: record-visual-diff lane, `record_index.rs` (the
  `<th>` header row).
- **dialog-add-column** — add the "Add column" control; reference opens it as a picker
  (0.15s ease-out). Owner: record-visual-diff lane, `record_index.rs`.
- **panel-command-menu / panel-record-search property choice** — the port animates the
  command-menu panel on `transform 0.3s ease`; the reference animates on `width 0.3s ease`
  (diff `overlay-motion-transition-diff.json`, `panel-command-menu` leaf/container). Both
  use the `--t-animation-duration-normal` (0.3s) token, so duration matches; the
  transform-vs-width difference is a command-menu surface decision, not a token drift, and
  was not in this mission's named scope. Recorded for the command-menu area, not changed.

## Pre-existing repo defect (not touched)

`rust/UI_PARITY.md` carries committed merge-conflict markers from the record-visual-diff
merge (`aa4ef14d`): `<<<<<<< HEAD` at line 4793, `=======` at 5761,
`>>>>>>> origin/feature/record-visual-diff` at 5831. Present in the committed blob on both
`origin/main` and this branch (`git status` clean). Out of lane scope — not resolved here;
flagged for whoever owns that merge.

## Net

Before == after: the port's rendered overlay motion already equals the reference on every
surface that exists on both sides. This lane changed no motion declaration because every
measured delta was a capture mis-grab or an off-limits structural/feature gap.
