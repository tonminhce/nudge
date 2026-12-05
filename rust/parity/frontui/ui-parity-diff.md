# UI parity divergence (front-ui lane)

Two-sided capture only. Every row below is a difference a browser reported between the running
reference and the port, on the same scenario, at the same viewport (1440x900), with
`tolerance: 0`. Nothing here is asserted from reading source alone.

Instrument: `rust/tools/measure-ui-parity.sh` (builds the workspace binary, `trunk build`s the
bundle, starts the port on its own origin, then drives `rust/tools/ui-parity-scenarios.mjs`).
Reference origin `http://127.0.0.1:3001` (read-only), port origin `http://127.0.0.1:3091`.
Scenarios: `welcome signin password toast objects welcome-common`. CDP legs captured per selector:
tag, text, attributes, `getBoundingClientRect`, a computed-style map, first-level children, nested
svg, and `document.getAnimations()`.

<!-- BEGIN GENERATED ui-parity-diff -->

> Splice **this file's** marked region into `rust/UI_PARITY.md`. Each capture dir also carries a raw
> instrument-written `ui-parity-block.md` with the same marker pair: the per-scenario table with the
> landed route, the DOM/screenshot fingerprints and the verdict the detector reached for that single run.
> That one is machine output; this region is the classified, ledger-shaped block.

## Per-scenario summary

Counted from each `<scenario>-diff.json` `differenceCount`. `baseline` is `2026-12-05-5acc3433-ui`,
`current` is `2026-12-05-80d2219b-r2-ui` (the last capture before the merge of `origin/main` `d4dcf37d`).
`png` is the first 8 hex of the screenshot's sha256 on the current capture, which is what exposes the
duplication: `signin` and `welcome-common` produced the *same bytes* as `welcome` on both sides, so those
two rows are the welcome page counted again and are not surfaces. These runs predate the fingerprint
field, so the proof here is the screenshot hash plus the `found` flag of each scenario's target selector.

| scenario | route landed | png reference / port | target state found | baseline | current | verdict |
| --- | --- | --- | --- | --- | --- | --- |
| welcome | `/welcome` | `2fb5dbe8` / `9a5835bf` | form, input | 42 | 0 | measured equal — the one row for this page |
| signin | `/welcome` | `2fb5dbe8` / `9a5835bf` | input | 41 | 0 | **NOT_MEASURED** — screenshot identical to `welcome` on both sides |
| welcome-common | `/welcome` | `2fb5dbe8` / `9a5835bf` | form, input | not run | 0 | **NOT_MEASURED** — the same page a third time |
| password | `/welcome` | `47024430` / `68478884` | `input[type=password]`, forgot | 120 | 4 | open, 3 families |
| toast | `/welcome` | `7c27bee0` / `60b79225` | `#toast-1`, countdown | 0 | 5 | open, 1 family, and not stable across captures |
| objects | `/objects/people` | `07c2fcd6` / `1130c379` | container, rowFirst | 116 | 68 | open, 7 families |

**Four distinct surfaces out of six rows.** `/welcome` is a multi-step form, so password and toast sharing
that route with welcome is correct — what makes them separate measurements is that their target nodes
(`input[type=password]`, the forgot control, `#toast-1`, the countdown) resolved on both sides and their
pixels differ, which the `signin` and `welcome-common` rows cannot claim. The two unmeasured rows both
counted 0, so the tier total of 77 legs is unaffected by dropping them.

Retracted claims: `signin | 41 → 0` was never the sign-in surface, so the auth-card work is *not* proven
by that row, and `welcome-common | 0` is not an independent visual pass. What survives is `welcome`
itself going 42 → 0, which is a real two-sided measurement of that page.

`toast` is not a parity pass and never was a fixed surface: it measured 0 in `5acc3433`, `d1d630e4` and
`865080b0` and 5 in the current capture. One scenario reading 0 proves that scenario equal on that run
only; the toast family is filed below with the sampling analysis, because the honest statement is "this
family alternates", not "the toast surface matches".

## Cross-run audit of the captures already tracked

Same test applied offline to every UI-tier dir in the repo: group each run's screenshots by sha256 per
side, and check each scenario's own target selectors resolved. No compiler involved, so this holds for
the runs nobody can re-measure cheaply.

| capture dir | distinct surfaces /side | duplicate group | target selectors that never resolved |
| --- | --- | --- | --- |
| `rust/parity/ui-tier/2026-12-04-8af3d431-ui` | 4 / 6 | `signin` = `welcome-common` = `welcome` | reference `password.forgot`, reference `objects.container`, reference `objects.rowFirst` |
| `rust/parity/ui-tier/2026-12-04-d129a46c-ui-r4` | 4 / 5 | `signin` = `welcome` | none |
| `2026-12-05-5acc3433-ui` | 4 / 5 | `signin` = `welcome` | none |
| `2026-12-05-d1d630e4-ui` | 4 / 5 | `signin` = `welcome` | none |
| `2026-12-05-865080b0-ui` | 4 / 5 | `signin` = `welcome` | none |
| `2026-12-05-80d2219b-r2-ui` | 4 / 6 | `signin` = `welcome-common` = `welcome` | none |

Three things follow, and they are not about my run only:

- `2026-12-04-8af3d431-ui/ui-parity-block.md` stamps `welcome-common | 0 | measured equal`. That run's
  `welcome-common` screenshots are byte-identical to its `welcome` screenshots on both sides
  (reference `5ead1c0b`, port `7b872b20`), so the row is the welcome page counted a third time. The same
  dir's `runner.log` also carries `SCENARIOS_RAN=6/6` and `UI_PARTIAL=6 of 6 scenarios produced no diff
  artifact` in the same run, which is why the fingerprint column exists here rather than a count column.
- In that same run the reference side of `objects` had its two target selectors unresolved
  (`[id^="record-table-people"]`, `div:has(> .table-cell-0-0)`) while the port side resolved, so its 327
  legs include `found:false` vs `found:true` structural noise rather than a two-sided table comparison.
  On every later capture listed here both sides resolve.
- A hash over the artifact's `document` field is not a DOM fingerprint. That field is exactly
  `{title, url, scrollWidth, scrollHeight, bodyBackground, bodyFont}`, so every scenario that lives on
  `/welcome` collapses to one value by construction: on `d1d630e4` all four auth scenarios hash to
  `652bc0eaf72bd0` (reference) and `732c881ce64a38` (port) while their `selectors` payloads hash apart
  (`a1a8c621` / `76515276` / `91f58a67` / `e67af326` on the reference side, 30535 / 10158 / 18037 / 27832
  bytes). `password` and `toast` were genuinely reached there — `input[type=password]`, the forgot
  control, `#toast-1` and the countdown all resolve on both sides, and their pixels differ. The
  duplicate class is `signin` and `welcome-common` only, which is what the detector above now stamps.

## Splice table

One row per family. Columns match the ledger shape with `scenario` added, so each row names the surface,
the run that measured it, and where in the port's source the difference is produced. The `reference` and
`port` cells state what each side actually renders; the per-family evidence (which artifact legs produced
it, and what was probed) is under **Family notes** so a splicer can take just the table. No row is
`unlocated`: all 11 resolve to a port file:line.

Totals, so a checker does not have to guess which number this file owns: the table above carries the
**77 legs** of the current capture (`2026-12-05-80d2219b-r2-ui`), broken out by family below and summing
exactly. The **307**-row figure belongs to the earlier lineage table (the reclassification of the 378 legs
counted on `b5eeadb8`) and is a different run set — the two totals must not be added, and no reader should
expect this file to state 307.

| surface | scenario | kind | family | reference | port | port file:line |
| --- | --- | --- | --- | --- | --- | --- |
| front-app/auth | password | attribute | input-value-reflection | `attributes.value` carries the typed email on the controlled input | `attributes.value` is the empty string written at mount (property bound, attribute not updated) | `rust/crates/front-app/src/auth.rs:219` |
| front-app/auth | password | attribute | submit-disabled-attribute | submit carries `data-disabled=""` while the form is incomplete | attribute absent; the disabled state is carried by the DOM property only | `rust/crates/front-app/src/auth.rs:276` |
| front-app/auth | password | style | step-focus-transfer | the email input reads the neutral border `1px solid color(display-p3 0.922 0.922 0.922)` after the step advances | the same input still reads the brand focus border `1px solid color(display-p3 0.276 0.384 0.837)` | `rust/crates/front-app/src/auth.rs:184` |
| front-app/toast | toast | style+geometry | countdown-width-subpixel | countdown `style.width: 221.172px` (`rect.width` 221.171875, `right` 86.828125) | `style.width: 222px` (`rect.width` 222, `right` 86) on identical viewport/item/content/toast/progress boxes | `rust/crates/front-app/assets/style.css:163` |
| front-app/record-index | objects | structure+geometry+text | header-cell-menu-mount | a closed field header holds two children (label, trailing handle) and no menu element; the container text carries no menu labels | the menu element is always mounted, so index 1 is a zero-box node at the origin, the handle lands at index 2 where the reference has no child, and the item labels leak into the cell and container text legs | `rust/crates/front-app/src/record_index.rs:1647` |
| front-app/record-index | objects | geometry | add-column-icon-size | add-column icon svg 16x16 at x 1529 | svg box collapses to width 0 at x 1537 although the element carries the same `width="16" height="16"` attributes | `rust/crates/front-app/src/record_index.rs:2043` |
| front-app/record-index | objects | attribute | row-test-hooks | row carries no such attributes | row carries `data-record-id`, `data-row-index`, `tabindex="0"` | `rust/crates/front-app/src/record_index.rs:2460` |
| front-app/record-index | objects | style | row-positioning | `position: relative`, insets `0px` | `position: absolute`, insets `0px 8px 32px 0px` | `rust/crates/front-app/assets/style.css:343` |
| front-app/record-index | objects | style | container-min-width | `min-width: auto` (reaches 1340px through column widths) | `min-width: 1340px` from `--record-min-width` | `rust/crates/front-app/assets/style.css:336` |
| front-app/record-index | objects | text | container-runtime-style-text | `container.text` includes the CSS text of a `<style>` element the reference injects inside the table container (`[id="record-table-people-..."] div.record-table-column-field-0 { width: ... }`) | no style element inside the container, so the text legs cannot line up | `rust/crates/front-app/src/record_index.rs:5165` |
| front-app/record-index | objects | data-fixture | created-by-cell-value | created-by cell reads "-" — that row stores `createdByName` as a **single space** with a member-backed actor (`6e5b7f0a-8832-4b66-8452-e7f3309ba7d1`) | created-by cell reads "SSystem" (avatar initial `S` plus the creator label) because the port's row still carries the column DEFAULT `'System'` with a NULL member — a SEED difference, not a cell difference; `seed-parity-fixture.py:369`-`:372` now writes `''` with `on conflict do update`, and the empty name reaches the dash through `record_fields.rs:448` then `avatar.rs:199`. If the cell still reads "SSystem" after the seeded re-run, the renderer is the divergence and it is this lane's file | `rust/crates/front-app/src/record_index.rs:1696` |

## What the 77 legs are made of

Every difference in the current capture is assigned to exactly one family — the rollup below is the
classification applied to the same `<scenario>-diff.json` files the summary counts come from, so the
counted headline and the per-divergence table are the same data, not two claims.

| scenario | family | legs |
| --- | --- | --- |
| objects | header-cell-menu-mount | 54 |
| objects | row-positioning | 4 |
| objects | add-column-icon-size | 3 |
| objects | row-test-hooks | 3 |
| objects | created-by-cell-value | 2 |
| objects | container-min-width | 1 |
| objects | container-runtime-style-text | 1 |
| password | input-value-reflection | 2 |
| password | step-focus-transfer | 1 |
| password | submit-disabled-attribute | 1 |
| toast | countdown-width-subpixel | 5 |

`header-cell-menu-mount` is 54 of the 77 legs and one cause, so one committed change is expected to move
the `objects` count by roughly that amount; the remaining 14 legs are the mechanism/fixture families
below. The 54 are spread across the three field headers (18 + 18 + 16: each header contributes six
`children[1].rect.*` legs against the zero-box menu node, six `children[2].*` legs the reference does not
have, one `children[].tag`, two `children[].text` label leaks and one cell `text`) plus the container's
two child-text legs. That is why the family is worth fixing before anything else in this tier.

## Family notes

- **input-value-reflection** — a mechanism gap with no visual difference: React writes the value
  attribute on its controlled input where Leptos binds the property, and `auth.rs:219` ships `value=""`
  plus `bind:value`, so the attribute keeps the mount-time empty string. Aligning it means fighting the
  framework, so it stays filed rather than fixed.
- **submit-disabled-attribute** — unlike the value leg this one is alignable at the call site: the
  reference marks the incomplete submit on the element with `data-disabled`, the port drove the same
  state through the `disabled` property (`auth.rs:276`) so nothing landed in `attributes`. The condition
  is now hoisted to one derived signal (`auth.rs:183`) and the button writes
  `data-disabled=""` while blocked and removes it once the form is complete; pinned by
  `the_blocked_submit_marks_its_state_on_the_element` and flipped as `f3`. The row above still describes
  the last measured capture — the attribute is a code change awaiting its two-sided leg, so it stays
  listed until a run shows the leg gone.
- **step-focus-transfer** — the only auth divergence left that is behavioural. `auth.rs:184` focuses
  the email input when the step mounts, and nothing moves focus when the form advances to the
  password step, so the port's completed-email field keeps the focus ring. The reference's border leg
  proves focus left; it does not prove where focus went. Closing this needs a live
  `document.activeElement` probe of the reference's password step, then the same idiom as `:184` on a
  password input ref.
- **countdown-width-subpixel** — not a layout difference. Both sides report the same containing boxes
  (viewport/item/content 296x54, toast/progress 296x46, header 280x30, message 224x30, actions 24x24),
  the same `--toast-countdown-width: 100%` / `6000ms` custom properties, and the same paused animation
  (`state: paused`, `duration: 6000`, `easing: linear`, keyframes `100% -> 0px`). The port's width is
  exactly `0.75 x 296`; the reference's is `0.75 x 294.895833`, so the percentage base differs by
  1.104px while every measured ancestor is 296. `221.171875` is a 1/64-px quantised value, which is
  what an animated geometry leg looks like when it is sampled rather than laid out. The scenario
  already pins the clock (`currentTime = 1500` then `pause()`), so this row is the residue of sampling
  an in-flight animation, not a box the port gets wrong. This family measured 0 legs in the three
  previous captures (`5acc3433`, `d1d630e4`, `865080b0`), so the next run decides whether it is stable
  sampling noise or a real difference in the percentage base.
- **header-cell-menu-mount** — the biggest family in the tier: 54 of the 77 legs on the current capture,
  from one mounted node. The mechanism is directly readable in `objects-diff.json`: for `headerName` the
  reference's `children[1]` is the trailing handle (`x 461, y 88, width 10, height 31`) and there is no
  `children[2]` at all, while the port's `children[1]` is a zero-box node at the origin
  (`x 0, y 0, width 0, height 0`) and the same handle appears at `children[2]`. That is the hidden
  `<Menu>` root occupying a child slot, and the labels leak alongside it: `headerName.text` reads
  `NameContact's nameFilterSort` where the reference reads `NameContact's name`. `77223a34` mounts the
  menu behind the open signal, which is what the read-only outerHTML probe of the reference shows (a
  closed field cell has no menu element). The row above describes the capture taken before that commit
  took effect in the bundle; the confirming capture decides whether the 54 legs drop out. The menu items
  are now derived in the cell body (`record_index.rs:1591`) because the `Show` children closure cannot own
  a moved field. Mechanism note for whoever reads this next: the design-system `Menu` root is never
  unmounted, it is `hidden` while its own `mounted` signal is false
  (`rust/crates/front-ui/src/components/menu.rs:476`), because that is how the 150ms exit transition
  gets played (`menu.rs:258`-`:265`). Gating at the call site therefore trades the close animation for
  DOM shape, which is what the reference shows while closed. No scenario in this instrument opens and
  then closes a column menu, so the trade is invisible to the capture; if a future scenario measures the
  closing frames, the fix belongs in the component (unmount after the transition) rather than here.
- **add-column-icon-size** — the shipped bundle carries `.record-column-add-icon svg { display: block;
  height: 16px; width: 16px }` (`record-table.css`) and no rule in any built stylesheet zeroes or
  shrinks an svg, yet the captured box is 0 wide and centred inside the 16x16 span. Height came
  through, width did not, which points at the svg behaving as a shrinking flex item; the fix needs a
  live chain probe (`getComputedStyle` on the popover, trigger, and span) rather than another
  speculative rule.
- **row-test-hooks** — deliberate port-side addition: the row focus/keyboard contract and this
  instrument both address rows through `data-record-id` / `data-row-index`.
- **row-positioning** — the port virtualises row placement: `record_index.rs:2480` writes an inline
  `top: index * ROW_HEIGHT` plus the drag gap, so the row drag/seam model depends on absolute
  positioning. Geometry matches at the measured row, the mechanism does not. Closing it means
  re-implementing row drag against flowing rows.
- **container-min-width** — both sides reach the same 1340px, by different means.
- **container-runtime-style-text** — styled-components injects a scoped `<style>` tag inside the
  reference's table container, so its text leg contains CSS source. A port without runtime style
  injection cannot match that text, and matching it would mean shipping a fake stylesheet element.
  Filed as a mechanism divergence.
- **created-by-cell-value** — belongs to the fixture owner (`rust/tools/seed-parity-fixture.py`). The two
  legs that produce this family are `selectors.rowFirst.children[4].text` (reference `"-"`, port
  `"SSystem"`) and the whole-row text leg
  `selectors.rowFirst.text` (`"BBob Diaz- 7 days ago"` vs `"BBob DiazSSystem7 days ago"`) — the leading
  `B`/`S` is the avatar fallback glyph, so the port's cell renders the creator label where the reference
  renders a dash. Read-only census on the two live databases, stated per column so a reader can check it
  (`psql -tA`, one person row each; port `nudge_ui_parity` / `workspace_arolhryth7zrh8shtzk5jhv0w`,
  reference `twenty_ref` / `workspace_17jjf9u2w16ju9hkk0noxopgi`):

  | side | `createdBySource` | `createdByName` | member | column default |
  | --- | --- | --- | --- | --- |
  | port | `MANUAL` | `'System'` (len 6) | NULL | `'System'::text` |
  | reference | `MANUAL` | `' '` — **one space**, `is null` false, len 1 | `6e5b7f0a-8832-4b66-8452-e7f3309ba7d1` | `'System'::text` |

  That corrects both earlier readings of the reference row: it is not `''` and it is not NULL, it is a
  single space, which is what a `-tA` dump shows as a blank field. Both schemas carry the same
  `'System'` column default, so a seed that omits the column reproduces the port's value regardless of
  the insert path, and `do nothing` on conflict kept the stale default through every earlier re-seed.
  `nudge_ui_parity` has still not been seeded by the patched fixture, so the value this family measures is
  data, and the port's row is the pre-patch one.
  Mechanism, read from source and testable before the run: the port's ACTOR cell takes
  `non_empty_string(value["name"])` (`rust/crates/front-core/src/record_fields.rs:448`, and
  `non_empty_string` at `:673` filters `""` to `None` — note it tests `is_empty()`, not `trim()`, so the
  reference's own `' '` would NOT be filtered here while the reference still renders a dash), so an empty
  name and a NULL name are the same input to the renderer. The dash itself is produced by the avatar
  fallback at `rust/crates/front-ui/src/components/avatar.rs:199`-`:201` (`initial.is_empty()` renders
  `"-"`) and the arm that feeds it is the `CellContent::Chip` view at
  `rust/crates/front-app/src/record_index.rs:1696`-`:1722`; the behaviour is pinned by the assertion at
  `rust/crates/front-app/src/record_index.rs:6915` (`>-</span>`). Anchor history worth knowing:
  `ab016c2f` put `record_index.rs:1635` on this row, which is the column-menu toggle inside the
  `header-cell-menu-mount` family, not this cell — corrected to `:1696` here. Prediction, stated before
  measuring: a re-seed with the patched fixture closes this family to 0 legs, because the patch writes
  `''` (not the reference's `' '`) and `''` is exactly what the port filters. If the post-seed capture
  still shows anything but the dash, the renderer is the divergence and it moves into this lane's file, not
  the fixture. One follow-on to watch rather than assume: the fixture never sets
  `createdByWorkspaceMemberId`, so after the re-seed the port's shape/color seed still comes from the
  `None` arm (`record_fields.rs:452`-`:456`) while the reference's row is member-backed; no
  `children[4].attributes.*` leg appears in the current diff, so that difference is invisible to the keys
  this instrument compares today.
  The instrument could not have measured this on its own: `measure-ui-parity.sh` never seeded
  `nudge_ui_parity` (only `measure-batch-ledger.sh:199` did), so the run now carries a
  `UI_PRE_RUN_CMD` hook that executes between the port boot and the first scenario with
  `NUDGE_PORT_ORIGIN` pointed at this lane's port.

<!-- END GENERATED ui-parity-diff -->

## Provenance and what is NOT claimed

- Capture lineage in `rust/parity/frontui/`: `2026-12-05-5acc3433-ui`, `2026-12-05-d1d630e4-ui`,
  `2026-12-05-865080b0-ui`, and the current `2026-12-05-80d2219b-r2-ui` (port 3091, six scenarios,
  stamps `SCENARIOS_RAN=6/6 UI_RC=0 UI_PARTIAL=0 SEEDED_UI_MEASURE_DONE=1`).
- Scenario selector maps for that run: `welcome` (layout, brand, logo, badge wrap/glyph/fallback,
  heading, form, field, input, submit row, footer, privacy, terms), `signin` (a five-selector subset
  plus an email focus prepare), `password` (layout, heading, form, email, passwordWrap, password,
  submit, forgot), `toast` (viewport, item, content, toast, progress, countdown, header, icon, message,
  actions, close), `welcome-common` (visualOnly: body, form, input, button, privacy, terms) and
  `objects` (container, three field headers, the add-column header, the first row and three of its
  cells). No scenario opens a column menu, and no scenario visits settings or a record detail page, so
  those surfaces are unmeasured, not equal.
- The current capture's directory is labelled `80d2219b-r2` and its internal run label reads
  `2026-12-05-02a8133f-ui` because an armed waiter of mine fired before the objects batch was
  committed. The bundle it served was this worktree's `record_index.rs`/`record-table.css` working
  tree on port 3091 against `nudge_ui_parity`, so the rows above describe committed code; the label
  is stale, not the measurement. Recorded here instead of rewritten, so the artifact stays as run.
- What the centring work is actually proven by: `welcome` measured 42 → 0 two-sided, because `80d2219b`
  sizes `body:has(.auth-layout) > #root` (`style.css:227`) and normalizes the served workspace
  displayName. Do not read that as the sign-in or the visual-common surface being closed — those rows
  are duplicates of this one, which is why they are marked NOT_MEASURED above.
- The duplicate rows were found by checksum, not by the instrument: `0430f9dc` added the fingerprint
  fields (`capture.fingerprint` = landed url, in-page DOM hash, node count, screenshot sha256) and the
  collision rule that turns a repeated page into `NOT_MEASURED — same page as x`. Applied offline to
  the four existing dirs, `5acc3433` had 4 distinct surfaces of 5 (`signin` = `welcome`) and
  `80d2219b-r2` has 4 of 6 (`signin` = `welcome-common` = `welcome`). `d1d630e4` and `865080b0` predate
  the redesign and are not re-litigated here; their tables are superseded by this one.
- One earlier capture leg died when the coordinator's gate needed RAM: `trunk build` was SIGTERM'd at
  33% free, and the instrument refused to score it (`DIST_STILL_STALE=1`, rc 3, "Not a code verdict")
  rather than measure a stale bundle. Environment event, not a verdict.
- Counts appear in this file at the coordinator's request (per-scenario headline plus the leg rollup).
  Both come from `differenceCount` and the `differences` arrays of the artifact dirs named above, so they
  are measured, not derived from what a diff adds. They were measured on a tree 49 commits behind
  `origin/main`, which is why the post-merge re-run is listed as the first next-block item rather than
  treated as a formality.
- What the pending merge does and does not change for these rows: `git diff d1d630e4..origin/main` (the
  merge-base, 355 files) is **empty** over `rust/crates/front-app`, `rust/crates/front-ui`,
  `rust/crates/front-core`, `measure-ui-parity.sh`, `ui-parity-scenarios.mjs`, `ui-parity-harness.mjs`
  and `ui-parity-cdp.mjs` — so the markup and CSS the differ measured are exactly what `origin/main`
  ships. The merge is *not* inert for these legs though: `metadata/api/**` and `query/entry/graphql.rs`
  changed, and the `objects` legs are metadata-derived (which columns exist, in what order, and who the
  created-by actor is), as is `seed-parity-fixture.py` (batch BA `d4dcf37d` seeds `createdByName = ''` at
  `:369`-`:372`). The confirmation therefore has to come from a re-run against the merged backend, not
  from the empty frontend diff.
- Instrument change after that capture: the `password` scenario gained a `focused: ':focus'` selector on
  both sides, so the focused node is reported instead of inferred from its border. The next run's
  `password` count is therefore not leg-for-leg comparable with the 4 recorded above — expect the new
  selector's legs in addition. Nothing about the port's behaviour changed between the two runs.
- The `welcome` row of the current capture is trustworthy for one reason that has to be stated: its
  runner log `/tmp/measure-ui-80d2219b-r2.log` carries `BIN_FRESH=1`, then `DIST_STALE=1` over
  `record-table.css`, `style.css`, `record_index.rs`, then `FRONTEND_BUILD_RC=0` and `DIST_FRESH=1
  anchor=index.html`. The instrument rebuilt the bundle before scoring instead of measuring an old one.
  It also carries `UI_IDENTITY target=My Workspace served_id=2fa2200d-b39d-4e7e-886a-c38295317691
  served_name=My Workspace normalized=1 update_rc=0` — `normalized=1` means the port's own workspace row
  did *not* read `My Workspace` at boot and the runner updated `core.workspace."displayName"` in
  `nudge_ui_parity` to the reference's demo name before the first scenario. That write is what removes the
  heading/badge class (the 43-row `workspace-identity-seed` family in the published ledger) from this
  tier's counts; it is a fixture normalization, not a port improvement.
- Three things the current capture could NOT have measured, because of what its tip contains:
  `0430f9dc` (the fingerprint fields and the collision rule), `4eb93c1c` (`data-disabled` on the blocked
  submit) and `ef4fb55b` (`UI_PRE_RUN_CMD`, the seeding hook) are all *after* `80d2219b`
  (`git merge-base --is-ancestor` returns false for each). So the two duplicate rows above were classified
  by hand from screenshot checksums, the `submit-disabled-attribute` leg was scored against a bundle that
  never carried the attribute, and the `created-by-cell-value` legs were scored against the un-patched
  row. None of those three families may be closed from this capture.
- Created-by census, read-only, both databases on `infra-db-1`, at the time of writing. Port
  `workspace_arolhryth7zrh8shtzk5jhv0w`: 1 person, `"createdByName" = 'System'`, member NULL. Reference
  `workspace_17jjf9u2w16ju9hkk0noxopgi`: 1 person, `"createdByName" IS NULL` (not the empty string the
  batch note describes), member SET. `nudge_ui_parity` therefore has not been re-seeded since `d4dcf37d`
  aligned the fixture. The patched fixture writes `''` on insert and `on conflict (id) do update set
  "createdByName" = ''` (`seed-parity-fixture.py:369`-`:372`) and never touches
  `createdByWorkspaceMemberId` (0 hits for `WorkspaceMember` in that file), so the port keeps a NULL member
  after the re-seed while the reference has one. That is only visible if a leg reads the member; every
  created-by leg in the current artifact reads the name, which `record_fields.rs:448` passes through
  `non_empty_string` (`:673`), making `''` and NULL the same input and the dash at `record_index.rs:6915`
  the same output. Prediction stated before measuring: after the seeded re-run the family closes as a
  fixture change; if the cell still renders the creator label, the renderer is the divergence.
- Instrument state relative to `origin/main` `d4dcf37d`: mine is a strict superset — `UI_ROUTE_DRIFT`,
  `UI_NOT_SIGNED_IN`, `DIST_STALE`/`DIST_FRESH` are on both, while `UI_DUPLICATE_SURFACE`,
  `UI_TARGET_MISSING` and `UI_PRE_RUN_CMD` exist only on `feature/front-ui` (+155/−9 on
  `measure-ui-parity.sh`, +50/−3 on `ui-parity-harness.mjs`, +40/−5 on `ui-parity-scenarios.mjs` against
  the merge-base, and the two-dot numbers are the same, so main has not touched those three files since).
  A lane that
  captures from main without folding my instrument loses the vacuity rules and the seeding hook.
- `twenty-ref` was only ever read: page loads and sign-in, no mutation, no write to `twenty_ref`.

## Next block (ordered, contracts proven where stated)

1. Re-measure on the merged tree (`d4dcf37d`), into a new dated dir, leaving `2026-12-05-5acc3433-ui` as
   the baseline. The run now also settles the vacuity question: each capture records the landed url, an
   in-page DOM hash, node count and the screenshot sha256, and the generator refuses to score a scenario
   whose fingerprint repeats another's, so the table either shows six distinct surfaces or the repeated
   rows are stamped `NOT_MEASURED`. `signin` was re-driven for that reason — its prepare now types the
   address into the email field (a value, not a submit) so the form reaches its filled state on both sides
   without creating account state on the read-only reference; if that still fingerprints as `welcome`, the
   reference genuinely renders one page for both and `signin` is dropped as a scenario rather than counted.
   Expectation stated before running: `header-cell-menu-mount` (54 legs) should go to 0 and
   `created-by-cell-value` (2 legs) should change meaning or close against BA's seed, so `objects` should
   fall 68 → about 12 and the tier total 77 → about 21 (4 password + 5 toast + 12 objects) with the same
   eleven-family minus-two shape. If `objects` lands near 68 instead, the `Show` gate did not reach the
   served bundle and the fix is not in the tier yet; if it lands below 12, the merge removed more than the
   menu and the difference needs attributing before any row is closed.
2. Read the `focused` leg the next capture now produces (the `:focus` selector is added to the
   `password` scenario on both sides) to learn where the reference actually moves focus when the step
   advances, then apply the `auth.rs:184` idiom to that target — a password-input ref focus, or focus
   leaving the form, whichever the leg shows. `step-focus-transfer` closes on that evidence, not on the
   border colour.
3. Live-probe the add-column icon chain on the port (`popover` -> `trigger` -> `span` -> `svg`) to
   find what shrinks the svg to 0, then either a `flex: none`-class rule on the icon or a re-filed row.
4. Re-measure `created-by-cell-value` on the merged tree instead of handing it over: batch BA already
   aligned the seed. Keep `container-runtime-style-text`, `row-test-hooks`, `row-positioning`,
   `container-min-width`, `input-value-reflection` and `submit-disabled-attribute` as standing
   mechanism deviations with the notes above.
5. Breadth (the tier has no coverage past auth and the people index): add `settings` and
   `record-detail` scenarios to `rust/tools/ui-parity-scenarios.mjs`, using the existing
   `prepare(tab, context)` hook. Reference contracts get probed from the live reference first, never
   guessed from the port's markup.
