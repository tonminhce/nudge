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

Counted from each `<scenario>-diff.json` `differenceCount`. `baseline` is
`rust/parity/frontui/2026-12-05-5acc3433-ui`, `current` is `rust/parity/frontui/2026-12-05-80d2219b-r2-ui`
(the last capture before the merge of `origin/main` `d4dcf37d`; both dirs are committed at this branch's tip,
so every count below resolves in-repo).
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
| `rust/parity/frontui/2026-12-05-5acc3433-ui` | 4 / 5 | `signin` = `welcome` | none |
| `rust/parity/frontui/2026-12-05-d1d630e4-ui` | 4 / 5 | `signin` = `welcome` | none |
| `rust/parity/frontui/2026-12-05-865080b0-ui` | 4 / 5 | `signin` = `welcome` | none |
| `rust/parity/frontui/2026-12-05-80d2219b-r2-ui` | 4 / 6 | `signin` = `welcome-common` = `welcome` | none |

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
it, and what was probed) is under **Family notes** so a splicer can take just the table. 17 of the 18 rows
resolve to a port file:line; the one exception is named `unlocated` and says what was ruled out.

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
| front-app/record-index | objects | data-fixture | created-by-cell-value **(retracted: misattributed)** | the two legs filed here in the r2 capture were `rowCreated` / `headerCreated` — the **Creation-date** column (`7 days ago`), not the actor column. The `objects` scenario had no actor selector on either side, so the created-by cell was never measured before `87b286d0-actor` | the "SSystem" reading quoted in the r2 row was written from the seeded-`System` census, not from an actor leg: `objects-diff.json` of that run pairs only `container`, `headerAddColumn`, `headerCreated`, `headerEmails`, `headerName` and `rowFirst` (0 actor legs), and its one `createdBy` occurrence in `objects-nudge.json` is the inline custom property `--record-field-width-createdBy: 150px` on the container, not a cell reading | `rust/tools/ui-parity-scenarios.mjs` (the `objects` map gained `headerActor`/`rowActor` on both sides in the actor re-measurement) |
| front-app/record-index | objects@87b286d0 | geometry | header-label-box-height | 3 field headers x 2 legs: the label box (`children[1]`) is `height 31`, `bottom 781`; the two 10px resize handles read `31`/`781` on **both** sides, so the handles are not what differs | label box `height 32`, `bottom 780` — `.record-header-title` pins `height: var(--t-spacing-8)` inside a header cell that is a 32px **border-box** carrying a 1px bottom border, so its content area is 31px | `rust/crates/front-app/assets/parity-cells.css:86` (rule at `:81`; the border is `rust/crates/front-app/assets/style.css:341`) |
| front-app/record-index | objects@87b286d0 | text | row-text-cell-separator | `rowFirst.text` `BBob Diaz- 7 days ago`, `container.children[1].text` `BBob Diaz- 7 days agoAdd New` — a space between the actor and date cells | both read without the space. Per-cell readings are identical on the two sides (`-` and `7 days ago`, same rects to the pixel), so the extra space is a whitespace text node between sibling cells, not a layout difference | unlocated (no per-cell attribute differs; the space lives between the cell elements) |
| front-app/record-index | objects@87b286d0 | geometry | add-column-icon-size | add-column svg 16x16 at `x 1529`, `right -105` | svg `width 0` at `x 1537`, `right -97`, while the element still carries `width="16" height="16"` | `rust/crates/front-app/src/record_index.rs:2043` |
| front-app/record-index | objects@87b286d0 | attribute | row-test-hooks | row carries no such attributes | row carries `data-record-id`, `data-row-index`, `tabindex="0"` | `rust/crates/front-app/src/record_index.rs:2460` |
| front-app/record-index | objects@87b286d0 | style | row-positioning | `position: relative`, insets `0px` (legs: `position`, `inset`, `bottom`, `right`) | `position: absolute`, insets `0px 8px 32px 0px` | `rust/crates/front-app/assets/style.css:343` |
| front-app/record-index | objects@87b286d0 | style | container-min-width | `min-width: auto` | `min-width: 1340px` from `--record-min-width` | `rust/crates/front-app/assets/style.css:336` |
| front-app/record-index | objects@87b286d0 | text | container-runtime-style-text | `container.text` starts with the CSS text of a `<style>` element the reference injects inside the table container | no style element inside the container | `rust/crates/front-app/src/record_index.rs:5165` |

Rows whose `scenario` ends in `@87b286d0` are the live capture
(`rust/parity/ui-tier/2026-12-05-87b286d0-space`, `objects`, 20 legs, `tolerance: 0`); the untagged `objects`
rows above them are the r2 capture kept as history, and `header-cell-menu-mount` is one of those — it scores
**0** legs on the live tree.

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

The live capture's 20 `objects` legs, same rule applied to `2026-12-05-87b286d0-space/objects-diff.json`:

| scenario | family | legs |
| --- | --- | --- |
| objects@87b286d0 | header-label-box-height | 6 |
| objects@87b286d0 | row-positioning | 4 |
| objects@87b286d0 | add-column-icon-size | 3 |
| objects@87b286d0 | row-test-hooks | 3 |
| objects@87b286d0 | row-text-cell-separator | 2 |
| objects@87b286d0 | container-min-width | 1 |
| objects@87b286d0 | container-runtime-style-text | 1 |

That sums to 20, which is the artifact's `differenceCount`, and the `password` (4) / `toast` (5) / `welcome`
(0) families carry no live re-measurement — the `87b286d0` runs executed one scenario
(`SCENARIOS_RAN=1/1`), so those three counts above are still r2's.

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

## Actor re-measurement on `87b286d0` (`parity/ui-tier/2026-12-05-87b286d0-actor`)

Same instrument, one scenario (`objects`), plus the two actor legs the r2 capture never had. Stamps from
`rust/parity/ui-tier/2026-12-05-87b286d0-actor/runner.log`: `BUILD_RC=0`, `BIN_FRESH=1`,
`DIST_STALE=1 crates/front-app/src/record_index.rs`, `FRONTEND_BUILD_RC=0`,
`DIST_FRESH=1 anchor=index.html`, `UI_IDENTITY target=My Workspace served_id=f3fae904-72e1-44b2-bc38-755f698b0eb0
served_name=My Workspace normalized=0 update_rc=0`, `SCENARIOS_RAN=1/1`. `normalized=0` means the workspace
row already read `My Workspace` and the runner wrote nothing, so the identity-normalisation caveat under
*Provenance* does not apply to this run.

**`objects` measured 20 differences, not the 68 of r2.** The 48-leg `header-cell-menu-mount` family is gone
(the `Show` gate reached the served bundle), and the 20 that remain are:

| family | legs | what the two sides actually read |
| --- | --- | --- |
| header-label-box-height | 6 | each field header's **label box** (`children[1]`): reference `rect.height 31` / `bottom 781`, port `32` / `780` — on `headerActor`, `headerCreated`, `headerEmails`. The two 10px resize handles (`children[0]`/`[2]`) read `31`/`781` on *both* sides, so this is not the handle: `.record-header-title` pins `height: var(--t-spacing-8)` (32px) at `parity-cells.css:86` while its header cell is a 32px **border-box** carrying the 1px bottom border of `style.css:341`, leaving a 31px content area |
| row-positioning | 4 | `position: relative` + insets `0px` (reference) vs `absolute` + `0px 8px 32px 0px` (port) |
| add-column-icon-size | 3 | add-column svg `width 16` at `x 1529` (reference) vs `width 0` at `x 1537`, svg `right -105` vs `-97` |
| row-test-hooks | 3 | port carries `data-record-id`, `data-row-index`, `tabindex="0"`; the reference carries none |
| row-text-cell-separator | 2 | row innerText `BBob Diaz- 7 days ago` (reference) vs `BBob Diaz-7 days ago` (port): the reference has a space between the actor cell and the date cell |
| container-min-width | 1 | `min-width: auto` vs `1340px` |
| container-runtime-style-text | 1 | the reference injects a `<style>` element inside the table container, the port does not |

### The created-by cell, both sides live

| side | leg selector | cell text | cell class |
| --- | --- | --- | --- |
| reference | `.record-table-column-field-2 .record-table-cell-display` | `-` | `record-table-cell-display s1efidhj` |
| port | `.record-table-row > .record-table-cell:nth-child(5) .record-table-cell-display` | `-` | `record-table-cell-display` |

The two cells read the same string at `tolerance: 0`, so the created-by contract is closed by a **renderer**
change in this lane's file, not by a seed: `record_index.rs:1698` computes `let label = name.trim().to_owned();`
and `:1722` renders `{label}` as the chip's text child. Before the wiring the chip child was `{name}`, so the
seeded `createdByName = ' '` (one space) survived into the DOM as a whitespace text node next to the avatar's
own dash. `non_empty_string` (`front-core/src/record_fields.rs:673`) filters `!text.is_empty()`, so `' '` is
*not* filtered and reaches `CellChip.name` intact — that is why the fix had to be in the renderer and not in
the pass-through.

That first `objects` run did **not** prove the fix, and the reason is worth recording: the parity database
read `createdByName = ''` (0-length) at that moment, which renders the dash with or without the trim, so the
equality above was a vacuous pass for this family. The decisive leg is
`parity/ui-tier/2026-12-05-87b286d0-space`, where the row was written to the reference's own value first
(`update "workspace_efzp8282ocg11sdzk8b05r06o".person set "createdByName" = ' '`, `UPDATE 1`, census
`PORT_STATE=1[ ]` before the run and `PORT_STATE_AFTER=1[ ]` after it). Stamps: `BUILD_SKIPPED=1`,
`BIN_FRESH=1`, `DIST_FRESH=1 anchor=index.html`, `UI_IDENTITY … normalized=0 update_rc=0`, `SCENARIOS_RAN=1/1`
— no compiler ran, so the bundle scored is the one the actor leg rebuilt. Result:

| side | `selectors.rowActor.text` | `len(text)` |
| --- | --- | --- |
| reference | `'-'` | 1 |
| port | `'-'` | 1 |

The *before* half of that sentence is **not** a browser measurement: re-scoring the untrimmed renderer would
mean two `trunk build`s, and a BUILD HOLD is out on the lanes, so the untrimmed behaviour is established by the
unit flip below rather than claimed from a capture. `objects` held at 20 differences across the two runs — the
actor cell was already equal in the empty-string case, and the only actor-family legs left are the two
`headerActor` label-box legs inside the 6-leg `header-label-box-height` family above.

The 68 → 20 headline is **not** a like-for-like leg count, and the set arithmetic is exact: every one of the
16 paths the current tree scores with the pre-actor map (`parity/ui-tier/2026-12-05-87b286d0-{before,after}`)
is also a path of the r2 artifact — **0 after-only, 52 r2-only** — and `headerName` is now at 0 paths where r2
had 16. The 52 that left are the `header-cell-menu-mount` legs (the always-mounted menu element, `Show`-gated
since), which the same tree no longer reproduces. The actor map then adds exactly four paths
(`headerActor.children[1].rect.{bottom,height}`, `container.children[1].text`, `rowFirst.text`), so
`16 + 4 = 20` is measured on both sides rather than derived.



Pin: `record_index::tests::a_whitespace_only_actor_name_falls_to_the_dash_like_an_absent_one`
(`record_index.rs:6921`). Green leg — `cargo test -j 2 -p nudge-front-app --bins actor` printed
`running 5 tests` and `test result: ok. 5 passed; 0 failed; … 528 filtered out`. Flip leg — the same command
after replacing the view's `{label}` with `{name}` (`FLIP_label_in_view=1`, the anchor count proves the flip
landed) printed `FLIP_RC=101` with
`record_index::tests::a_whitespace_only_actor_name_falls_to_the_dash_like_an_absent_one ... FAILED` at
`record_index.rs:6941`, and the panic dump contains the `>  <` text node, i.e. the whitespace assertion is what
bites, not an ordering pin. Restored leg — `RESTORE_label_in_view=2` and the whole bin suite
`test result: ok. 532 passed; 0 failed; 1 ignored`. The test renders a named actor (`>Ada Byron<`) alongside
the blank one so the blank-cell assertion cannot pass by the renderer emitting no text at all.

What this run did **not** close, and what it newly measures:

- `body-cell-column-class` — the reference's actor body cell carries `record-table-column-field-2`; the port
  emits that class only on the label-identifier cell (`record_index.rs:1730`-`:1734`), so the actor cell has no
  column index and this scenario has to address it positionally (`:nth-child(5)`). The port-side selector is a
  workaround, not a parity claim.
- `row-text-cell-separator` is new: the dash matches, the space after it does not.
- Instrument fix landed with this run: `measure-ui-parity.sh` assigned `identity_rc` only in the rewrite
  branch while the stamp line always reads it, so under `set -u` every capture died after the identity check
  (`identity_rc: unbound variable`, all legs `NO_ARTIFACT`). Initialising it to 0 is why `SCENARIOS_RAN=1/1`
  is now reachable on an already-normalised database.

## Motion tier (animation / transition / duration / easing)

Instrument: `rust/tools/capture-motion-tokens.mjs` (CDP, `getComputedStyle` over every element, plus the three
`--t-animation-duration-*` custom properties) and `rust/parity/frontui/motion-diff.py`. The port capture ran
inside the same boot as the actor re-measurement through `UI_PRE_RUN_CMD` (`MOTION_PORT_RC=0`), against
`http://127.0.0.1:3091`; the reference capture is `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, page
reads and UI sign-in only, no mutation.

Integrity rule, the same one the UI tier uses: a surface with zero measured differences is a pass **only** when
its fingerprint is unique among its own side's captures, and a surface one side never produced is written as
`NOT_MEASURED`, never as equal. The self-test for that rule: running the differ with the reference artifact on
both inputs returns `NOT_DISTINCT` for all six surfaces (every fingerprint collides with its own twin), so the
verdict column is produced by the fingerprint check, not by the absence of rows.

Three things the block below cannot claim, stated before the rows rather than after them:

- The **port's four people surfaces share one fingerprint** (`/objects/people`, `:row-hover`,
  `:command-menu`, `:tooltip`, 51 rows each), so the hover and the palette legs are not independently measured
  on the port: ⌘K and the row hover changed nothing in the animated set. The reference's same four surfaces are
  distinct (23 / 25 / 31 / and no tooltip). Whether the port's command palette genuinely has no animated nodes
  or the capture never opened it is not decided by this artifact — the `:side-panel` leg (55 rows, distinct)
  shows the click path itself works.
- The **filter popover was captured on neither side** (no `:popover` surface in either artifact), so the
  popover/drawer motion family is unmeasured, and `:tooltip` exists only on the port.
- `Probes` is a documented **label collision**, excluded from the divergence count by
  `COLLISION_LABELS` in the differ: on the reference that text is the record-detail panel
  (`div._panel_*`, `transition: height, opacity 0.3s`), on the port it is the drawer nav item
  (`a.drawer-item`, `background, color, gap`). Its two prop rows are emitted with kind `collision`.

<!-- BEGIN GENERATED motion-parity-diff -->

Reference capture: `frontui-motion-ref-2026-12-05.json` mode=reference origin=http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 at=2026-12-05T05:22:00.010Z
Port capture: `frontui-motion-port-2026-12-05.json` mode=nudge origin=http://127.0.0.1:3091 at=2026-12-05T05:39:02.332Z
Surface fingerprints: 13 captures, intra-side repeats=['port:/objects/people,/objects/people:row-hover,/objects/people:command-menu,/objects/people:tooltip'] (a zero-difference surface only PASSes when its fingerprint is unique among its own side's captures)

| surface | scenario | kind | family | reference | port | port file:line |
| --- | --- | --- | --- | --- | --- | --- |
| /objects/people | animated-element set (label-paired) | measured | motion-animated-element-set | 23 labels, 7 unmatched | 48 labels, 32 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Company [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Created by [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Creation date [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Emails [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Job Title [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Linkedin [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Phones [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people | 45 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| /objects/people:command-menu | animated-element set (label-paired) | measured | motion-animated-element-set | 31 labels, 15 unmatched | 48 labels, 32 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people:command-menu | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Company [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Created by [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Creation date [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Emails [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Job Title [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Linkedin [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Phones [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:command-menu | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people:command-menu | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people:command-menu | 45 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| /objects/people:row-hover | animated-element set (label-paired) | measured | motion-animated-element-set | 25 labels, 9 unmatched | 48 labels, 32 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people:row-hover | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Company [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Created by [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Creation date [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Emails [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Job Title [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Linkedin [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Phones [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:row-hover | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people:row-hover | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people:row-hover | 45 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| /objects/people:side-panel | animated-element set (label-paired) | measured | motion-animated-element-set | 29 labels, 13 unmatched | 51 labels, 35 unmatched | port-only: All People, All PeoplePerson Record Page, Attachments, Avatar, ... |
| /objects/people:side-panel | 8 animated nodes change tag | measured | motion-animated-node-tag | Company: div; Created by: div; Creation date: div | Company: button; Created by: button; Creation date: button | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Company [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Created by [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Creation date [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Emails [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Job Title [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Linkedin [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Options [background] | measured | motion-transitionDuration | 0.1s (x1) | 0.1s (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-transitionTimingFunction | ease (x1) | ease (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-transitionDelay | 0s (x1) | 0s (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-animationName | none (x1) | none (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-animationDuration | 0s (x1) | 0s (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-animationTimingFunction | ease (x1) | ease (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-animationIterationCount | 1 (x1) | 1 (x2) | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-tokenFast | .15 | 0.15, 0.15 | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-tokenNormal | .3 | 0.3, 0.3 | unlocated |
| /objects/people:side-panel | Options [background] | measured | motion-tokenInstant | .075 | 0.075, 0.075 | unlocated |
| /objects/people:side-panel | Phones [background] | measured | motion-transitionDuration | 0.1s | 0.075s | crates/front-app/assets/primitives.css:394 (.t-menu-item) |
| /objects/people:side-panel | Probes | collision | motion-transitionProperty | height, opacity | absent | unlocated |
| /objects/people:side-panel | Probes [background, color, gap] | collision | motion-transitionProperty | absent | background, color, gap (x1) | unlocated |
| /objects/people:side-panel | 42 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| /objects/people:tooltip | motion-scan | NOT_MEASURED | motion-surface-missing | — | present | unmeasured: only the port capture produced this surface |
| /settings | animated-element set (label-paired) | measured | motion-animated-element-set | 12 labels, 8 unmatched | 19 labels, 15 unmatched | port-only: Change Password, Companies, Dashboards, Delete account, ... |
| /settings | 12 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/drawer-tabs.css:213 (.drawer-header-button) |
| welcome | 9 token reads | cosmetic | motion-token-format | tokenFast: .15 vs 0.15, tokenInstant: .075 vs 0.075, tokenNormal: .3 vs 0.3 | same seconds, different literal | crates/front-app/assets/create-form.css:212 (.record-create-actions .t-button) |
| welcome | motion-scan | PASS_DISTINCT | motion-all-props | 3 shared elements x 11 props equal | same | ref fingerprint faccdf25b841, port fingerprint faccdf25b841, unique within each side |

| surface | verdict | divergences |
| --- | --- | --- |
| /objects/people | DIFF | 11 |
| /objects/people:command-menu | DIFF | 11 |
| /objects/people:row-hover | DIFF | 11 |
| /objects/people:side-panel | DIFF | 21 |
| /objects/people:tooltip | NOT_MEASURED | 0 |
| /settings | DIFF | 1 |
| welcome | PASS | 0 |

CAPTURE_TOTALS reference_surfaces=6 port_surfaces=7 shared=6
<!-- END GENERATED motion-parity-diff -->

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
- Created-by census, read-only (`select char_length(...) || '[' || value || ']'`, never `.strip()` — a Python
  strip erases the single space and makes `' '` read as `''`), both databases on `infra-db-1`. Reference
  `twenty_ref` / `workspace_17jjf9u2w16ju9hkk0noxopgi`: 1 person, `"createdByName" = ' '` (`1[ ]`), member SET.
  Port `nudge_ui_parity`: the workspace schema is **not stable across runs** (`workspace_arolhryth7zrh8shtzk5jhv0w`
  in the r2 note, `workspace_efzp8282ocg11sdzk8b05r06o` today, matching `served_id=f3fae904-…`), so any census
  has to discover it from `information_schema.tables where table_name='person'` rather than reuse a literal.
  Values seen today: `0[]` with member 0 before the space write, `1[ ]` after it; the reference has never been
  written to. The old bullet in this file claimed the port carried `'System'` and the reference `IS NULL` —
  both wrong for the current fixture, and the `"SSystem"` cell text quoted in the r2 splice table was written
  from that census rather than from an actor leg (see the retraction above).
  `createdByWorkspaceMemberId` is still not seeded by `seed-parity-fixture.py` (0 hits for `WorkspaceMember`),
  so the port keeps no member where the reference has one; no leg in either capture reads the member, which is
  why that asymmetry has never shown up as a row.

- Instrument state relative to `origin/main` `d4dcf37d`: mine is a strict superset — `UI_ROUTE_DRIFT`,
  `UI_NOT_SIGNED_IN`, `DIST_STALE`/`DIST_FRESH` are on both, while `UI_DUPLICATE_SURFACE`,
  `UI_TARGET_MISSING` and `UI_PRE_RUN_CMD` exist only on `feature/front-ui` (+155/−9 on
  `measure-ui-parity.sh`, +50/−3 on `ui-parity-harness.mjs`, +40/−5 on `ui-parity-scenarios.mjs` against
  the merge-base, and the two-dot numbers are the same, so main has not touched those three files since).
  A lane that
  captures from main without folding my instrument loses the vacuity rules and the seeding hook.
- `twenty-ref` was only ever read: page loads and sign-in, no mutation, no write to `twenty_ref`.
- Motion-tier files, all in this lane's scope: `rust/tools/capture-motion-tokens.mjs` (the scanner),
  `rust/parity/frontui/motion-diff.py` (the differ, with the `COLLISION_LABELS` and per-side fingerprint
  rules described above), and the two artifacts under `rust/parity/frontui/motion-2026-12-05/`. The port
  capture was taken through `UI_PRE_RUN_CMD` in the same boot as `2026-12-05-87b286d0-actor`
  (`MOTION_PORT_RC=0`), so both artifacts describe one served bundle.
- A second frontend lane exists on another session (`feature/front-ui-redo`, worktree
  `.worktrees/front-ui-redo`, and its branch already carries an animation-tier commit at `85a68c56`). It is
  not this ledger: nothing here was measured against that tree, and the motion block above is the
  `feature/front-ui` measurement. Any fold has to decide which animation tier is canonical before merging.


## Next block (ordered, contracts proven where stated)

1. Done by `2026-12-05-87b286d0-actor` / `-space` — see the *Actor re-measurement* section for the stamps and
   the 68 → 20 breakdown. The stated expectation (`objects` 68 → about 12) was not the measurement: the live
   tree scores **16** with the pre-actor selector map and **20** with the actor map, and the actor map's four
   added paths are 2 `headerActor` label-box legs plus the two row/container text legs. All 16 are a subset of
   r2's 68 paths (0 after-only, 52 r2-only), and `headerName` goes 16 → 0.
   `header-cell-menu-mount` (54 legs) did go to 0, and `created-by-cell-value` changed meaning rather than
   closing — the r2 row is retracted as misattributed.
   `signin` still fingerprints as `welcome`, so it stays `NOT_MEASURED` rather than becoming a row.
2. Read the `focused` leg the next capture now produces (the `:focus` selector is added to the
   `password` scenario on both sides) to learn where the reference actually moves focus when the step
   advances, then apply the `auth.rs:184` idiom to that target — a password-input ref focus, or focus
   leaving the form, whichever the leg shows. `step-focus-transfer` closes on that evidence, not on the
   border colour.
3. Live-probe the add-column icon chain on the port (`popover` -> `trigger` -> `span` -> `svg`) to
   find what shrinks the svg to 0, then either a `flex: none`-class rule on the icon or a re-filed row.
   Still open: the r2 legs (`width 0` at `x 1537`, svg `right -105` vs `-97`) reproduce on the current tree.
4. Done for the created-by cell, and the answer was the renderer, not the seed: the port's cell now reads
   `-` exactly as the reference's does, pinned and flip-proven. The remaining standing deviations are
   `container-runtime-style-text`, `row-test-hooks`, `row-positioning`, `container-min-width`,
   `header-label-box-height`, `row-text-cell-separator`, `body-cell-column-class`,
   `input-value-reflection` and `submit-disabled-attribute`.
5. Breadth (the tier has no coverage past auth and the people index): add `settings` and
   `record-detail` scenarios to `rust/tools/ui-parity-scenarios.mjs`, using the existing
   `prepare(tab, context)` hook. Reference contracts get probed from the live reference first, never
   guessed from the port's markup.
6. Motion tier, in the order the first block makes them decidable:
   (a) make the port's four people surfaces actually distinct — drive the palette with the port's own
   control instead of ⌘K, and re-hover a row whose `background` transition the port does carry, or
   downgrade those surfaces to `NOT_MEASURED` permanently;
   (b) the eight `0.1s` vs `0.075s` column-header durations are one writer (`--t-animation-duration-instant`
   applied where the reference applies `fast`), so one token choice moves 8 rows across 4 surfaces;
   (c) capture the filter popover on both sides — it is absent from both artifacts today;
   (d) the `animated-element-set` row (reference 23 labels, port 48) needs a per-element audit before it
   is treated as 25 divergences: some of those labels are the same control at a different nesting depth.
7. Not scheduled by this lane: `origin/main` is at `7cf81b36` (batch BE published by `433bf1ff`) and my tip
   `87b286d0` is proven an ancestor of it (`git merge-base --is-ancestor`, 42 commits behind), so the branch is
   fully folded and the next thing this lane owes is a merge of that tip plus a re-measure. The BUILD HOLD that
   went out for the BE window is why the wasm clippy legs have not run over this evidence; nothing here has
   been gated past `cargo fmt --all --check` and the native `--bins` suite.
