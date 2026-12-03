# Workspace-shell cluster close-out (2026-12-03, `feature/shell-cluster`)

Lane-owned write-up. `rust/UI_PARITY.md` is left byte-identical to `main` (the integrator wires the
pointer during the batch merge), so everything that would have been ledger prose lives here.

## Wiring notes for the ledger (nothing edited by this lane)

- `rust/UI_PARITY.md:3032-3034` names the settings-route class `is-settings-view` at `layout.rs:258`
  with rules at `drawer-tabs.css:106`/`:110`. That class no longer exists: it is `is-bare-view`
  (memo `is_bare_view`, `rust/crates/front-app/src/layout.rs:896-899`) and the rules are now
  `rust/crates/front-app/assets/drawer-tabs.css:105-118`. A second class `is-record-band`
  (`layout.rs:900-904`) covers `/objects/<singular>`. The measurement in that section still holds.
- `rust/UI_PARITY.md:8650-8652` carries the open shell rows (48px band, unconditional `Filter` button,
  no `ToastContext` provider, the `/not-found` stub). All four closed here, except that the
  unconditional-`Filter` premise is wrong: the reference emits the same controls at the same boxes
  (table below), so nothing was gated.

## Workspace-shell cluster close-out (2026-12-03, `feature/shell-cluster`)

Frontend cluster 4, shell block. Two-sided evidence: `rust/parity/shell-cluster/before` (main build
`served from /tmp/nudge-target-shell-cluster`), `reference` (Twenty 2.61.0 on :3001), `after` (this
branch), plus the two regression routes in `after/`. `rust/parity/shell-cluster/measure.py` regenerates
`diff-cluster.txt`; the capture commands are in `rust/parity/shell-cluster/README.md`.

| row | measured on main | reference | this branch |
| --- | --- | --- | --- |
| `/not-found` art | `.stub-page` only, zero `<img>` | bg `(597.5, 266.7, 245, 220.4)`, moving `(627.5, 292, 185, 169.8)` | bg `(597.7, 267, 244.5, 220)`, moving `(627.5, 292, 185, 169.8)` |
| wordmark over the title | `header-logo (232, 11.5, 84, 24)` × `record-title (233, 16, 63.1, 16)` = 1009.6 px² | no `header-logo` node; brand row `(8, 9.5, 154, 28)` | `header-logo (0, 0, 0, 0)` → overlap 0; rail brand still `(8, 9.5, 154, 28)` |
| 48px band, `/workflows` + `/agents` | title y=63.5 / 64 | title y=15.5 / 15.5 | title y=15.5 / 15.5 |
| `CoreIndexFilterButton` unconditional | `Filter (1279.1, 59.5, 30.8, 16)`, `Sort (1329.9, 59.5, 25.5, 16)`, `Options (1375.4, 59.5, 47.6, 16)` | byte-identical boxes | identical (unchanged) |
| no toast viewport | absent | `_root_1q2cc_1 (1428, 888, 0, 0)` | `t-toast-viewport (1428, 888, 0, 0)` |

What changed:

- **Row 1** — `pages.rs:745-780` renders the reference card (`not-found-overlay` → `not-found-card` →
  `not-found-placeholder` → bg/`moving` `<img>`, then `not-found-text`, then `not-found-action`), with the
  four upstream PNGs vendored under
  `crates/front-app/assets/images/placeholders/{background,moving-image,dark-background,dark-moving-image}/`
  (bytes fetched from :3001, `/404` HTTP 200 both sides) and the rules at `style.css:502-510`. The
  48 px offset was an artefact of the shell band, so no vertical rule was needed.
- **Row 2** — resolved from the band enumeration in the reference capture (`after/reference-workflows-dom.json`
  / `after/reference-agents-dom.json`: topmost content-row nodes are the tab nav at y=15 and the rail
  brand at `(8, 9.5, 154, 28)`; no node in `header|logo|wordmark|brand` range paints at x≈232 y≈11).
  The wordmark belongs in the rail, which already has it at the reference geometry, so the duplicate
  `.app-header` is hidden by route class instead of being re-styled: `layout.rs:900-906` (`is_record_band`)
  and `drawer-tabs.css:105-118`. The record title now sits at `(233, 16, 63.1, 16)` exactly as the
  reference.
- **Row 3** — the same class drives `/workflows` and `/agents` (`is_bare_view` at `layout.rs:896-899`,
  bound at `:1008`), which is the settings-route mechanism from `365fa1b` extended rather than a second
  one. `.workspace-main` gets `grid-row: 1 / -1` on bare views and an explicit
  `grid-column: 2 / -1; grid-row: 2 / -1` on record routes, because hiding the header changes implicit
  placement — guarded by the `/objects/people` capture: main `(220, 48, 1220, 852)` and table head
  `(221, 88, 1340, 33)` are unchanged from before.
- **Row 4** — the premise is wrong and is corrected here: the reference **does** emit
  `Filter`/`Sort`/`Options` over an empty People card at the same boxes, so the button stays unconditional
  and is now pinned by `pages/core_index.rs` test `the_index_filter_control_is_emitted_as_a_header_action_not_gated_by_state`.
  What actually differed was the 48px band (row 3), which moved the whole action row by 48px.
- **Row 5** — only the mount is this lane's: `ToastEntry` (`layout.rs:57`) is
  `(u32, String, ToastTone)` so callers outside this lane can build entries, the signal is provided at
  `:887`, and `front_ui::components::ToastViewport` is rendered at `:1122-1144`. The component itself is
  untouched (`git diff --name-only HEAD -- rust/crates/front-ui rust/crates/front-core` is empty).

Gates, all run from `rust/` with `CARGO_TARGET_DIR=/tmp/nudge-target-shell-cluster`:
`cargo fmt --all --check` (rc 0), `cargo clippy --workspace --all-targets -j 2 -- -D warnings` (rc 0),
`cargo test -p nudge-front-app --bins -j 2` (420 passed / 0 failed), `trunk build --release` (rc 0), and
`cargo clippy --target wasm32-unknown-unknown -p nudge-front-app --all-targets -j 2 -- -D warnings` which
is red on **three pre-existing lints in files this lane does not own** —
`front-ui/src/components/toast.rs:196-197` (`redundant_locals` × 2),
`front-ui/src/components/overlay_support.rs:21` (`type_complexity` on `MODAL_BACKGROUND`, 108 chars) and
`front-core/src/file_upload.rs:369` (`too_many_arguments`, 8/7) — all present on main; the exact patches
are in `rust/parity/shell-cluster/REPORT-wasm-clippy-handoff.md`. Without `-D warnings` the same leg
finishes with 2 `nudge-front-app` warnings (`file_field.rs:619` `manual_checked_division`,
`side_panel.rs:759` `clone_on_copy`), both also outside the files this lane touched.

Still open (this cluster):

- Record **show** pages keep the app-header: `is_record_band` (`layout.rs:900-906`) matches only
  `/objects/<singular>`; `/objects/people/<uuid>` and `/record/…` still get the 0..48 band while the
  reference shows its record-layout bar. Needs a capture pair per show-page layout family before the
  class can be widened.
- `/agents` (and the other AI-section landing routes) are entitlement-gated on the reference, so the
  empty state is not two-sided capturable — only the band/title geometry was verified.
- The `404_bg.png` moving-image `animation` (upstream `MovingImageAnimation`) is not ported:
  `crates/front-ui` is owned by error-code-transport, and the reference's own animation-name is an
  emotion hash that cannot be compared by string. The static geometry matches.
- No caller pushes into the new toast signal yet — `front-app/src/records.rs`, `pages/onboarding.rs`
  and `pages/utility.rs` belong to other live lanes.
- Cluster 4's remaining row-2 items (mobile `/` content, the active-tab persistent circle at
  `record-table.css:50-51`, the home button pointing at the stub `/getting-started`) were not started.

## Scope boundary with #202 (toolbar Filter as a floating popover)

Row 4 of this cluster is **presence, styling and copy only**. The measured claim is that both sides
render the `Filter`/`Sort`/`Options` CTA row over an empty People card at identical boxes
(`after/wordmark/*-interactive.json`), and that nothing gates those buttons on load state. What the
reference does *after* a click is a different row: it opens a floating popup
(`x=997 y=87.5 w=322 h=674.28`, `rust/parity/popover/popover-anchor-filter-reference.json` on `main`)
while the port renders an inline bar (`rust/crates/front-app/src/record_index.rs:4087`). That
restructure belongs to #202; this lane moved no Filter markup into the floating layer and touched no
`popover.rs` symbol. The new `Popover` (`front-app/src/pages.rs`, `front-app/src/layout.rs` imports are
context lines only) and `position_popup`/`settle_popup` seam is untouched here.

## Base check against the moved `main` (`62f73541` → `a1b8da44`)

`git diff --name-only 62f73541..a1b8da44` = 37 files (`server/src/ai/**`, `metadata/api.rs`,
`front-ui/src/components/popover.rs`, `parity/{ai,popover}/**`, `tools/probe-sort-after-chip.mjs`,
`FEATURE-PARITY.md`). Intersection with the paths this lane owns (`front-app/src/layout.rs`,
`front-app/src/pages.rs`, `front-app/src/pages/core_index.rs`, `front-app/assets/style.css`,
`front-app/assets/drawer-tabs.css`, `front-app/assets/images/placeholders/**`,
`parity/shell-cluster/**`, `UI_PARITY.md`) is **empty**, so the branch carries no reverted AI or
popover work and merges without a conflict surface. No merge commit was added to keep the pushed tip
fast-forwardable onto whatever `main` is at batch time.
