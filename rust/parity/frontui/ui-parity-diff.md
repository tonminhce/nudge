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

The two cells read the same string at `tolerance: 0`, so the created-by contract was closed by a **renderer**
change in this lane's file, not by a seed: `record_index.rs:1698` computed `let label = name.trim().to_owned();`
and `:1722` renders `{label}` as the chip's text child. That trim was the wrong direction — the byte-for-byte
section below measures the reference's cell as `- ` and puts the raw name back. Before the wiring the chip child was `{name}`, so the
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

The *before* half of that sentence is **not** a browser measurement: re-scoring the trimmed renderer would
mean another `trunk build` for a state that is not the contract, so the trimmed behaviour is established by the
unit flip below rather than claimed from a capture (the build hold that originally caused this choice was
lifted by the user on 2026-12-05, and the bundle has since been rebuilt for the raw-text leg). `objects` held at 20 differences across the two runs — the
actor cell was already equal in the empty-string case, and the only actor-family legs left are the two
`headerActor` label-box legs inside the 6-leg `header-label-box-height` family above.

Those two `1`-length readings are equal **because the instrument normalises them to be**.
`rust/tools/ui-parity-harness.mjs:88` stores `node.textContent?.replace(/\s+/g, ' ').trim()` for every
selector, and `:97` does the same to each child, so a cell holding `- ` and one holding `-` both arrive as
`-`. The `objects` text legs therefore cannot carry an actor-whitespace verdict at all: the row was equal on
that run in the trimmed projection only. The codepoint probe below is what actually measures the cell, and the
harness now also carries an unnormalised `textRaw` field (off unless `UI_PARITY_RAW_TEXT=1`, so no existing leg
count moves) so the next capture can be read at byte level instead of being re-derived by hand.

### The created-by cell, byte for byte (front-ui lane, 2026-12-05, after the merge)

The two legs above read `.record-table-cell-display`, whose text is the **innerText** of the display node —
that reading drops the whitespace-only label, so it cannot see the reference's space. The byte contract needs
the cell's `textContent`, and it says the opposite of what the trimmed renderer produced:

| side | cell text (`textContent`) | codepoints | length |
| --- | --- | --- | --- |
| reference | `- ` (the dash plus the raw name) | `[45, 32]` | 2 |
| port, with the trimmed label | `-` | `[45]` | 1 |
| port, with the raw label | `- ` | `[45, 32]` | 2 |

Capture: `rust/parity/frontui/created-by/capture-created-by.mjs` (the same probe, the reference read-only at
`:3001`, the port on `:3093`), artifacts `created-by-{reference,port}.json` beside their PNGs.

**The renderer is wrong with the trim.** The reference renders the actor name **raw**; the dash in front of it
is the avatar's empty-initials fallback (`front-ui/src/components/avatar.rs:199`, `initial.is_empty()` renders
`"-"`), and the space is the chip's label. The port's renderer keeps the raw name again
(`record_index.rs`, the `CellContent::Chip` arm: `let label = name.clone();`), and the fixture half is the
published one (`rust/tools/seed-parity-fixture.py` writes `createdByName = ' '` and
`createdByWorkspaceMemberId` on both the insert and the `on conflict do update` branch).

Pins: `a_created_by_cell_renders_the_dash_and_the_raw_actor_name` asserts the cell's exact text
(`rendered_text(html) == "- "`), and `a_created_by_cell_keeps_a_whitespace_only_actor_name_raw` pins the raw
name for a whitespace-only actor. The SSR renders an empty label as nothing, so the trimmed label produces
`-` and the pin bites — that is the byte contract, not a "no trailing space" assertion. Flip proof:
`rust/parity/frontui/created-by/flip-created-by.sh` (C1 = the trim → `rc 101`; restore → `rc 0`).

The 68 → 20 headline is **not** a like-for-like leg count, and the set arithmetic is exact: every one of the
16 paths the current tree scores with the pre-actor map (`parity/ui-tier/2026-12-05-87b286d0-{before,after}`)
is also a path of the r2 artifact — **0 after-only, 52 r2-only** — and `headerName` is now at 0 paths where r2
had 16. The 52 that left are the `header-cell-menu-mount` legs (the always-mounted menu element, `Show`-gated
since), which the same tree no longer reproduces. The actor map then adds exactly four paths
(`headerActor.children[1].rect.{bottom,height}`, `container.children[1].text`, `rowFirst.text`), so
`16 + 4 = 20` is measured on both sides rather than derived.



Pin: `record_index::tests::a_created_by_cell_renders_the_dash_and_the_raw_actor_name` and
`record_index::tests::a_created_by_cell_keeps_a_whitespace_only_actor_name_raw` (the byte-for-byte section
above supersedes the earlier `a_whitespace_only_actor_name_falls_to_the_dash_like_an_absent_one`, whose
assertion was that a whitespace-only name falls to the dash — the reference renders the dash **and** the raw
name, so that expectation was wrong and the pin now asserts the raw rendering). Green leg —
`cargo test -j 2 -p nudge-front-app -- --test-threads=1 created_by_cell` printed `test result: ok. 2 passed;
0 failed; … 532 filtered out`. Flip leg — `rust/parity/frontui/created-by/flip-created-by.sh` replaces the
label with the trim (the anchor count proves the flip landed), prints `C1_RC=101` with
`record_index::tests::a_created_by_cell_renders_the_dash_and_the_raw_actor_name ... FAILED` on the exact-text
assertion, and restores byte-exact (`cmp`) to `C1_RESTORE_RC=0`. The pin renders a named actor
(`> Parity Probe <`) alongside the blank one so the blank-cell assertion cannot pass by the renderer emitting
no text at all.

### The caret colour (front-ui lane, 2026-12-05) — the Tier 3 census row, closed on a two-sided capture

The census (`rust/parity/coverage-census-2026-12-05/app-behavior/focus-cursor/`) measured the
reference's caret as `color(display-p3 0.2 0.2 0.2)` and the port's as `rgb(0, 0, 0)`: the port
shipped no `caret-colour` declaration at all, so the browser fell back to black. One declaration in
`rust/crates/front-app/assets/style.css` (`input, textarea { caret-color: var(--t-font-color-primary); }`)
puts the caret on the reference's token — `--t-font-color-primary` is `color(display-p3 0.2 0.2 0.2)` in
the light scheme and `color(display-p3 0.922 0.922 0.922)` in the dark one. The port's re-capture
reads `color(display-p3 0.2 0.2 0.2)` in light mode: the reference's value.

| side | element the probe picked | `color` | `caretColor` | scheme |
| --- | --- | --- | --- | --- |
| reference | its first text input | `rgb(255, 255, 255)` | `rgb(255, 255, 255)` | dark (the reference's own theme) |
| reference | its third input (a popover search) | `color(display-p3 0.922 0.922 0.922)` | `color(display-p3 0.922 0.922 0.922)` | dark |
| reference (census, light) | its first text input | — | `color(display-p3 0.2 0.2 0.2)` | light |
| port | its first input (a class-less checkbox) | `rgb(0, 0, 0)` | `color(display-p3 0.2 0.2 0.2)` | light (the capture sets `nudge.theme`) |

Two facts bound that row, and both belong in the ledger: the reference's caret follows **its own
input's colour** (`currentColor` — the fresh capture reads `caret == color` on all three of its
inputs), and the two census probes picked different elements (the reference's first input is a text
input, the port's first is a class-less checkbox). The port's `.t-input` inputs already carried the
primary colour (`style.css:53`), so their caret was already the primary before this change; the
declaration covers the port's caret-bearing text inputs (the add-column and sort popover searches),
which are not mounted while their popovers are closed and could therefore not be measured on the
closed page. What stays open after this row is the port's raw popover search **text** colour
(`rgb(0, 0, 0)` where the reference's equivalent reads the scheme's primary).

Evidence: `rust/parity/frontui/caret/caret-{reference,port}.json` (the input arrays of the same
two-sided capture). Pin `the_caret_draws_in_the_reference_primary_font_colour`
(`rust/crates/front-app/src/main.rs`); flip proof `rust/parity/frontui/caret/flip-caret.sh` — C1 drops
the declaration and the pin goes `rc 101` (`test result: FAILED. 0 passed; 1 failed`), the restore is
byte-exact (`cmp`) and green again.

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
`--t-animation-duration-*` custom properties) and `rust/parity/frontui/motion-diff.py`. The port capture is
`http://127.0.0.1:3093` (reference `http://127.0.0.1:3001`, page reads and UI sign-in only, no mutation),
taken on the bundle rebuilt after the `.t-menu-item` declaration changed: reference
`2026-12-05T11:59:43Z`, port `2026-12-05T12:02:09Z`.

One trap the port leg walks into, because it costs a whole capture when it bites: the tool takes the API
origin from the **seeded token file's** `origin` (`seeded.serverUrl ?? seeded.origin ?? origin`), not from
`--origin`. The ledger's token file carries `origin: http://localhost:3027`, so the port's app called a
server that was not there and the grid rendered its error state (`record-grid-empty`, "Something went
wrong") — a capture that looks like a port-side divergence but is a misdirected request. The token file
for this lane carries the lane's own origin (`http://127.0.0.1:3093`) and the port leg then measured all
seven surfaces.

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
- Retracted: this bullet claimed a second frontend lane existed on another session
  (`feature/front-ui-redo`, worktree `.worktrees/front-ui-redo`, animation-tier commit `85a68c56`). None of
  those three names resolve on this machine — `git worktree list` shows eight worktrees and no
  `front-ui-redo`, `git branch --list '*front-ui*'` answers only `feature/front-ui`,
  `git ls-remote --heads origin 'feature/front-ui*'` answers only `refs/heads/feature/front-ui`, and
  `git cat-file -t 85a68c56` fails with *Not a valid object name*. There is no second animation tier to
  choose between: the motion block above is the only measured one, so no canonical decision is pending.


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
4. Done for the created-by cell, and the answer was the renderer, not the seed — but the *direction* was
   wrong the first time: the reference renders the actor name **raw**, so the port's cell reads `- `
   (`[45, 32]`) exactly as the reference's does, pinned byte-for-byte and flip-proven (the byte-for-byte
   section above). The remaining standing deviations are `container-runtime-style-text`,
   `row-test-hooks`, `row-positioning`, `container-min-width`, `header-label-box-height`,
   `row-text-cell-separator`, `body-cell-column-class`, `input-value-reflection` and
   `submit-disabled-attribute`.
5. Breadth, corrected against the artifacts: `settings` is **already measured on both sides** —
   `rust/parity/frontui/motion-2026-12-05/{frontui-motion-ref,frontui-motion-port}-2026-12-05.json` both
   carry a `/settings` surface, classified at `motion-parity-diff.md:40`-`:41` — so what remains is
   `record-detail`, which no capture has navigated (the only record ids in any `href` are percent-encoded
   inside the port's `panel=` query parameter; see the *`/settings` surface* section). Add it to
   `rust/tools/ui-parity-scenarios.mjs`
   through the existing `prepare(tab, context)` hook, with the reference contract probed from the live
   reference first, never guessed from the port's markup.
6. Motion tier, in the order the first block makes them decidable:
   (a) make the port's four people surfaces actually distinct — drive the palette with the port's own
   control instead of ⌘K, and re-hover a row whose `background` transition the port does carry, or
   downgrade those surfaces to `NOT_MEASURED` permanently;
   (b) **done** — the eight `0.1s` vs `0.075s` column-header durations were one writer
   (`--t-animation-duration-instant` applied where the reference applies `background 0.1s ease`); the
   declaration is changed, the bundle rebuilt, the port leg re-captured and the family is at 0 rows
   across the four people surfaces. One `motion-transitionDuration` row survives at `:side-panel`
   (`Options [background]` reads `0.1s (x1)` against `0.1s (x2)`): the same duration, a different number of
   animated nodes, so it belongs to the element-count family rather than to the duration fix;
   (c) capture the filter popover on both sides — it is absent from both artifacts today;
   (d) the `animated-element-set` row (reference 23 labels, port 48) needs a per-element audit before it
   is treated as 25 divergences: some of those labels are the same control at a different nesting depth.
7. Fold state, re-measured on the pushed tip `5c7789ad`: `git ls-remote origin refs/heads/main` answers
   `40f29c76` (batch BJ; BH was `69a836f7`) and `git merge-base --is-ancestor origin/main HEAD` succeeds, so
   the lane carries the published ledger whole rather than a copy of it — `git diff origin/main HEAD --
   rust/UI_PARITY.md` is **empty** (0 lines), so the lane ships no ledger content for the splice to keep or
   reject. Earlier on this branch the lane copy had a joined marker line (the opening marker comment sharing
   a line with the `# UI parity divergence` heading), which is the shape the differ's splice guard refuses,
   so the merge took `origin/main`'s file and the lane-side ledger delta is preserved as
   `rust/parity/frontui/ui-parity-ledger-delta-fe0f1b8f.patch` for the coordinator to splice.
   The published ledger's *The created-by cell … the actor name is trimmed* section is contradicted by its own
   table (reference `[45, 32]`, port "after this change" `[45]`) and is replaced from
   `rust/parity/frontui/2026-12-05-ledger-rows.md`.
8. Fold state re-measured after batch BH: `origin/main` is `69a836f7` (its gate's chain log ends
   `harness leg rc=0 passed=3581 failed=0 db_state=reachable db_loss_lines=0 redis_refusals=0
   transitions=0` at 13:09:24Z with `GATE_DONE`), this lane merged it as `c41bc811`, and on that tip
   `git merge-base --is-ancestor origin/main HEAD` is true, `git merge-tree --write-tree origin/main HEAD`
   returns rc 0 with **0** `CONFLICT` lines, and `git diff origin/main HEAD -- rust/UI_PARITY.md` is empty
   — the lane carries the published ledger byte-for-byte. The upstream delta since `7f8e79fc` is 44 files
   with 3 `.rs`, all under `rust/crates/server/src/metadata/`, so no lane-owned source moved under the
   pins.

   **Re-measured on `cac6b5e3` (the publish that carried this lane's rows): the stale claim survived the
   splice and the retraction landed beside it.** `git grep -c 'front-ui-redo' cac6b5e3 -- rust/UI_PARITY.md`
   now answers **5** and `85a68c56` answers **5** (on `40f29c76` they were 2 and 1). The five-line false
   bullet is still in place at `rust/UI_PARITY.md:7559`-`:7562`, inside the `ui-parity-diff` region
   (`:6988`-`:7662`), while the retraction text went into a separate new `front-ui-rows` region
   (`:8039`-`:8373`, my `2026-12-05-ledger-rows.md` wrapped in one pair). So the ledger currently asserts
   both that a second animation tier exists and that it never did. `rust/parity/frontui/2026-12-05-ledger-rows.md`
   stays the splice source; the replacement block for `:7559`-`:7562` is unchanged and the line numbers
   I gave for `40f29c76` still point at the same bullet on `cac6b5e3`.
9. Fold state re-measured on the current pushed tip `cca43e5e`. `git ls-remote origin refs/heads/main`
   answers `cac6b5e3`, so `git merge-base --is-ancestor origin/main HEAD` is now **false** (the lane is
   **1** commit behind) and `git diff origin/main HEAD -- rust/UI_PARITY.md` reads `0 337` — that is the
   two-dot artifact of an ahead main, not a lane-side ledger deletion: the lane never writes
   `rust/UI_PARITY.md`, and the fold's 3-way merge keeps main's newer lines. The fold proof is
   `git merge-tree --write-tree origin/main HEAD` → rc **0** with **0** `CONFLICT` lines. Lane delta from
   the merge base is 128 files with **5** `.rs`. Batch BJ's harness ended green (`HARNESS_RC=0`,
   `passed=3588 failed=0`, `db_state=reachable`, `db_loss_lines=0`, `redis_refusals=0`, `transitions=0`,
   `GATE_DONE` at 13:43:11Z), and the lane's own gate-facing legs on this tip are fmt 0 / 0 diffs, host
   clippy 0, and the three wasm legs 0/0/0 (see the wasm-legs section). The `ui-parity-diff` marker pair
   was widened to the whole file — before that the closing marker sat above *Actor re-measurement*,
   *Motion tier*, *Provenance*, *Next block* and the created-by sections, which main's published block
   already carries, so a re-splice from the narrow region would have deleted them.

### The motion tier, classified per family (front-ui lane, 2026-12-05)

The two-sided capture (`rust/parity/frontui/motion-2026-12-05/frontui-motion-{ref,port}-2026-12-05.json`
— reference `2026-12-05T11:59:43Z`, port `2026-12-05T12:02:09Z`, both after the bundle rebuild) and the
differ's motion-parity block in `rust/UI_PARITY.md` give **27 divergence rows across 13 captures**, down
from 45: the `motion-transitionDuration` family (28 rows) is closed by one declaration and the
re-captured port leg. Each family, with what it actually is:

| family | rows | what it is | port site |
|---|---|---|---|
| `motion-transitionDuration` | 0 (was 28) | **closed**: the menu item's **background** transition is the reference's `0.1s` on both sides. The port's shared `.t-menu-item` rule used `--t-animation-duration-instant` (0.075s) where the port's own `--t-clickable-element-background-transition` (`background 0.1s ease`) already carried the reference's value — one declaration, one writer | `crates/front-app/assets/primitives.css:394` (`.t-menu-item`) — now `transition: var(--t-clickable-element-background-transition)`; the re-captured port rows read `0.1s` on the `Company`, `Created by`, `Creation date`, `Emails`, `Job Title`, `Linkedin` and `Phones` menu items |
| `motion-animated-node-tag` | 4 | the reference renders the column menu item as a `div`, the port as a `button` (the grip-focusability change) — a DOM-shape difference, not a style one | `crates/crates/front-app/assets/primitives.css:394` (the same `.t-menu-item` button) |
| `motion-animated-element-set` | 4 + 1 | the port renders animated nodes the reference does not (`All People`, `All PeoplePerson Record Page`, `Attachments`, `Avatar`, …; `Change Password`, `Companies`, `Dashboards`, `Delete account`, …) — the port's shell carries more animated surfaces than the reference's | the port's own node set |
| `motion-transitionProperty` | 8 | the documented `Probes` **label collision** (the reference's record-detail panel `transition: height, opacity 0.3s` vs the port's drawer nav item `background, color, gap`) — excluded from the count by the differ's `COLLISION_LABELS` | unlocated by design |
| `motion-token-format` | 5 | **cosmetic**: `.15` against `0.15`, the same seconds — the reference's stylesheet is minified without leading zeros | `crates/front-app/assets/drawer-tabs.css:213` (`.drawer-header-button`) |
| transitionProperty/timingFunction/delay, animationName/duration/timingFunction/iterationCount, tokenFast/Normal/Instant | 1 each | the **same** `Options` element appears once on the reference and twice on the port, so every one of its props is compared twice — a DOM-shape difference (a duplicated control), not a style delta | unlocated |
| `motion-surface-missing` | 1 | **NOT_MEASURED**: only the port capture produced the surface (the tooltip) — the reference never showed one, so no parity may be claimed for it | unmeasured |

The `:side-panel` surface's 14 rows decompose as: 8 duplicate-`Options` rows, 2 collision rows, 1
node-tag row, 1 element-set row, 1 cosmetic row and the 1 remaining `motion-transitionDuration` row
(the reference's `Options` element appears once and the port's twice, so its props are compared
twice).

### The objects family, split (front-ui lane, 2026-12-05)

`rust/parity/ui-tier/2026-12-05-87b286d0-before/objects-diff.json` — `differenceCount` = 16,
`matched` = false, `tolerance` = 0, 49 ignored properties. Every difference is a computed-style
delta on a named selector, so the family is scoreable as style rows; no node-shape delta is
scored by this instrument.

- `selectors.container.style.minWidth: reference='auto' port='1340px'`
- `selectors.container.text: reference='[id="record-table-people-538996b0-c9a9-5aa3-984b-d089e618e53e"] div.record-table-column-field-0 { width: var(--record-table-column-field-0); min-width: var(--record-table-column-field-0); max-width: var(--record-table-column-field-0); } [id="record-table-people-538996b0-c9a9-5aa3-984b-d089e618e53e"] div.record-table-column-field-1 { width: var(--record-table-column-field-1); min-width: var(--record-table-column-field-1); max-width: var(--record-table-column-field-1); } [id="record-table-people-538996b0-c9a9-5aa3-984b-d089e618e53e"] div.record-table-column-field-2 { width: var(--record-table-column-field-2); min-width: var(--record-table-column-field-2); max-width: var(--record-table-column-field-2); } [id="record-table-people-538996b0-c9a9-5aa3-984b-d089e618e53e"] div.record-table-column-field-3 { width: var(--record-table-column-field-3); min-width: var(--record-table-column-field-3); max-width: var(--record-table-column-field-3); } [id="record-table-people-538996b0-c9a9-5aa3-984b-d089e618e53e"] div.record-table-column-field-4 { width: var(--record-table-column-field-4); min-width: var(--record-table-column-field-4); max-width: var(--record-table-column-field-4); } [id="record-table-people-538996b0-c9a9-5aa3-984b-d089e618e53e"] div.record-table-column-field-5 { width: var(--record-table-column-field-5); min-width: var(--record-table-column-field-5); max-width: var(--record-table-column-field-5); } [id="record-table-people-538996b0-c9a9-5aa3-984b-d089e618e53e"] div.record-table-column-field-6 { width: var(--record-table-column-field-6); min-width: var(--record-table-column-field-6); max-width: var(--record-table-column-field-6); } [id="record-table-people-538996b0-c9a9-5aa3-984b-d089e618e53e"] div.record-table-column-field-7 { width: var(--record-table-column-field-7); min-width: var(--record-table-column-field-7); max-width: var(--record-table-column-field-7); }NameContact\'s nameEmailsContact\'s EmailsCreated byThe creator of the recordCompanyContact\'s companyPhonesContact\'s phone numbersCreation dateCreation dateJob TitleContact\'s job titleLinkedinContact\'s Linkedin accountBBob Diaz- 7 days agoAdd NewCalculateUnique of Emails0Empty of Phones100%Earliest of Creation date7 days ago' port="NameContact's nameEmailsContact's EmailsCreated byThe creator of the recordCompanyContact's companyPhonesContact's phone numbersCreation dateCreation dateJob TitleContact's job titleLinkedinContact's Linkedin accountTo pick up a draggable item, press the space bar. While dragging, use the arrow keys to move the item in a given direction. Press space again to drop the item in its new position, or press escape to cancel.BBob Diaz- 7 days agoAdd NewCalculateUnique of Emails0Empty of Phones100%Earliest of Creation date7 days ago"`
- `selectors.headerAddColumn.svg.rect.right: reference=-105 port=-97`
- `selectors.headerAddColumn.svg.rect.width: reference=16 port=0`
- `selectors.headerAddColumn.svg.rect.x: reference=1529 port=1537`
- `selectors.headerCreated.children[1].rect.bottom: reference=781 port=780`
- `selectors.headerCreated.children[1].rect.height: reference=31 port=32`
- `selectors.headerEmails.children[1].rect.bottom: reference=781 port=780`
- `selectors.headerEmails.children[1].rect.height: reference=31 port=32`
- `selectors.rowFirst.attributes.data-record-id: reference=None port='bc41a498-9c3b-44b7-a7b4-29d3b31af2ed'`
- `selectors.rowFirst.attributes.data-row-index: reference=None port='0'`
- `selectors.rowFirst.attributes.tabindex: reference=None port='0'`
- `selectors.rowFirst.style.bottom: reference='0px' port='32px'`
- `selectors.rowFirst.style.inset: reference='0px' port='0px 8px 32px 0px'`
- `selectors.rowFirst.style.position: reference='relative' port='absolute'`
- `selectors.rowFirst.style.right: reference='0px' port='8px'`

Each difference needs its own two-sided capture before it can close a row: the instrument's grid
map still points at different nodes on the two sides (the port renders `th.record-table-cell` with
no `role=columnheader` / `role=cell`), so a difference on the port's side can be the port's node
and the reference's the other one.

## 2026-12-05 (late) — flips proven, tooltip measured, tip pushed

Fold and push state, measured:

- merged `origin/main` `40f29c76` (batch BJ; BH was `69a836f7`) as `ee7ce549` — `git merge-base
  --is-ancestor origin/main HEAD` true, `git merge-tree --write-tree origin/main HEAD` rc **0** with
  **0** CONFLICT lines, `git diff origin/main HEAD -- rust/UI_PARITY.md` **empty** (the lane never
  writes the coordinator's ledger file).
- pushed `feature/front-ui`: `711e9e3a..77751e0e`, a plain fast-forward (the old remote tip is an
  ancestor of the pushed one), no amend, no force. `cargo fmt --all --check` from `rust/` is **0** with
  **0** `Diff in` lines both before and after the merge, so the gate's fmt leg is pre-locked.
- no build ran into `rust/target`: both suites used `CARGO_TARGET_DIR=/tmp/nudge-target-front-ui` and
  `FLIP_JOBS=1`, because three other lanes were compiling `nudge-server` at the time (usable RAM 2.7
  GiB by the `vm_stat` free+speculative+inactive reading).

Flip verdicts (all legs carry their own log, all stamps are the leg's own `test result:` line):

| suite | base | flip | restore |
|---|---|---|---|
| `census-flip.sh` | `BASE_RC=0` | `C1_RC=101` (2 upload pins + the record-permissions pin), `C2_RC=101` (`the_command_menu_carries_no_listbox_or_option_roles`), `C3_RC=101` (`the_name_cell_opens_the_full_record_page_like_the_reference`) | `C1_RESTORE_RC=0`, `C2_RESTORE_RC=0`, `C3_RESTORE_RC=0`, `FLIP_DONE`, exit 0 |
| `created-by/flip-created-by.sh` | `BASE_RC=0` (2 passed) | `C1_RC=101` — both `a_created_by_cell_keeps_a_whitespace_only_actor_name_raw` and `a_created_by_cell_renders_the_dash_and_the_raw_actor_name` FAILED | `C1_RESTORE_RC=0`, `FLIP_DONE`, exit 0 |

The census flips are cross-leg clean: in the C1 leg the menu and show pins still read `1 passed; 0
failed`, in C2 the core/merge/show pins read green, in C3 the core/menu/merge pins read green. So each
red names exactly the constraint its own edit broke.

**Created-by: the tree keeps the raw renderer, on the measured bytes.** The two-sided codepoint read
against the live reference is `- ` = `[45, 32]` on both sides and both people and companies rows, and
the reference's chip is initial + raw name on every row it renders (`BBob Diaz`, `IInitech`, `AAcme
Corp`). A non-blank creator therefore renders `SSystem` on the reference too, so the `- - - System`
table the row was written against is unsupported by any capture on this host, and trimming the name
would move a currently-equal leg. The literal non-blank reference cell is unobservable here — every
parity row carries `createdByName = ' '` and the fixture cannot be written on a read-only reference —
so the named case is recorded as derived, not measured.

**Motion tier: `:tooltip` is now measured on both sides** (`rust/parity/frontui/motion-2026-12-05-tooltip/`,
`CAPTURE_TOTALS reference_surfaces=6 port_surfaces=6 shared=6`, `TOOLTIP_PORT_RC=0`, `TOOLTIP_REF_RC=0`,
`TOOLTIP_DIFF_RC=0`). The finding is that the hover adds zero animated nodes on either side — both
`:tooltip` captures are fingerprint repeats of their own `/objects/people` base — so the leg cannot be
read as a tooltip's motion being compared. The first attempt at this leg is kept and is not evidence:
it rode a 74-minute-old token, the port's index rendered `div#record-grid-empty`, and `:row-hover` plus
`:side-panel` disappeared (`port_surfaces=4`). `run-tooltip-leg.sh` now mints its own token, stamps
`PORT_INDEX_HEALTH`, and exits 3 on the error page; that guard is what turned a silent contamination into
a named cause. `nudge_ui_parity` itself was ruled out as the cause by a direct census (`workspace_*`
schemas present).

**Caveat measured after the fact: that tooltip leg rode a stale bundle.** `dist/index.html` and
`dist/nudge-front-app-b165e01f2eadc026_bg.wasm` are stamped `19:54:52`, while the last commit touching
lane front sources is `6d7612e6` at `20:33:38` — the bundle is ~39 minutes older than the tree it was
supposed to represent. `run-tooltip-leg.sh` deliberately starts no cargo and no trunk build (its header
says so), so it serves whatever `dist` is on disk and, unlike `measure-ui-parity.sh`, that path emits no
`DIST_STALE` stamp. The `shared=6 / zero animated nodes` finding is unaffected — the tooltip leg reads
`document.getAnimations()` on hover, and nothing between `19:54` and `6d7612e6` changed a transition
declaration — but any leg that reads the name cell's `href` on that bundle describes the **pre-route-fix**
markup, so the `record_index.rs` changes in `a3beba77`/`78da9fe0`/`6d7612e6` are not represented there.
Re-capturing after a trunk rebuild is the next thing this lane runs when the build window is safe, and the
`motion-surface-missing` row at *The motion tier, classified per family* stays `NOT_MEASURED` until then.
The window is not safe right now: `usable_GiB` reads **4.0** and a `cargo test -j 1 -p nudge-server --lib`
belonging to another session was live when measured, so a full trunk rebuild would be the third heavy job
on the box. The lane ships no measurement taken from a bundle it cannot date.
### Re-measured after the reference was re-seeded (same day)

The cell probe was run again on both sides (`/tmp/fui-cell2/cell2-{reference,port}.json`,
`CELL_PROBE_PORT_RC=0`) because the reference's parity data had changed since the first read. It
reproduces: reference created-by `'- '` = `[45, 32]` on people (`n=8`) and companies (`n=14`), port
identical, label chips initial + raw (`'BBob Diaz'`, `'IInitech'`). The port's `<Avatar name>` plus
`{label}` (`record_index.rs:1706`-`:1733`, `label = name.clone()`) is the writer, so NULL → `-`,
whitespace → `- `, and a literal name would double its initial on **both** planes.

The named leg is unobservable here, now by census: the reference's parity workspace has no non-blank
creator (`person` 1 row of length 1; `company` 8 NULL + 2 of length 1; `task`/`note`/`opportunity` 0
rows), and the four other reference workspaces that do carry non-blank creators (5, 3, 11, 3 rows) give
**0 member rows** for this account — visiting them means signing in there, which can provision a
membership on a read-only host. Also measured on this tip: `cargo clippy -j 1 -p nudge-front-core
-p nudge-front-app -p nudge-front-ui --all-targets -- -D warnings` was **101** on `5c7789ad` (two
`clone_on_copy` lints in the name-cell wiring, `record_index.rs:1752` and `:2616`) and **0** after the
fix on `6d7612e6`, with all five pin legs re-run green (`CORE_RC=0`, `CB_RC=0` 2 passed, `MENU_RC=0`,
`MERGE_RC=0`, `SHOW_RC=0`) and `cargo fmt --all --check` 0 with 0 `Diff in` lines. The lane's deliverable
now carries exactly one generated marker pair in `ui-parity-diff.md` and **zero** marker literals in
`2026-12-05-ledger-rows.md`, so the splice cannot read a nested or unbalanced pair from either file.

### The three wasm clippy legs, measured with the gate's own command

A first pass at the wasm legs used `cargo clippy -p <crate> --target wasm32-unknown-unknown
--all-targets` and reported `nudge-front-core` **101** with 49 error lines ending
`error: could not compile mio (lib) due to 48 previous errors`, the first of them being `error: This
wasm target is unsupported by mio (only the WASI and Emscripten wasm targets are supported). If using
Tokio, disable the net feature.` — a dependency-target complaint, not a lint on lane source. That
verdict was an artifact of the invocation, not of
lane code: `rust/tools/gate-batch.sh:53` runs the legs as `-p nudge-front-core … --lib`,
`-p nudge-front-ui … --lib`, `-p nudge-front-app … --bins`, and `--all-targets` is what pulls the
native-only dev-dependencies (tokio → mio) that have no `wasm32-unknown-unknown` build. Re-running
the gate's command verbatim on the pushed tip (`/tmp/fui-gate-wasm-legs.sh`, target dir
`/tmp/nudge-target-front-ui`, the same `touch` of `lib.rs`/`main.rs` so a warm cache cannot replay a
pass) gives:

| leg | rc | `^error` lines | `Checking` lines |
| --- | --- | --- | --- |
| `nudge-front-core --lib` | 0 | 0 | 1 |
| `nudge-front-ui --lib` | 0 | 0 | 1 |
| `nudge-front-app --bins` | 0 | 0 | 1 |

Each leg reports one `Checking` line, which is the gate's own guard against a leg that "passed" by
rebuilding nothing (`gate-batch.sh:65`-`:68` turns that into rc 99). So the lane's gate-facing picture
on `14850b8a` is: fmt 0 with 0 diffs, host clippy 0, all three wasm legs 0, five pin legs green.


### The `/settings` surface was already captured — and the two scans are not the same page

Item 5 used to say the tier "has no coverage past auth and the people index". That is wrong on the
artifacts this lane already ships: `rust/parity/frontui/motion-2026-12-05/frontui-motion-ref-2026-12-05.json`
and `…-port-…json` both carry a `/settings` surface, and `motion-parity-diff.md:40`-`:41` already classify
it (`motion-animated-element-set` 12 labels/8 unmatched vs 19/15, and a cosmetic `motion-token-format`
row — `tokenFast .15` vs `0.15`, `tokenInstant .075` vs `0.075`, `tokenNormal .3` vs `0.3`, same seconds,
different literal). The surface verdict is `DIFF` with 1 divergence.

Reading the two row lists side by side explains why that element-set row must not be booked as a motion
parity: **the port scanned a different URL than the reference.** Reference `href=http://127.0.0.1:3001/settings`
(12 rows); port `href=http://127.0.0.1:3093/settings/profile` (19 rows). The rewrite is the port's own:
the route table declares `/settings/*rest` (`app.rs:319`) and the settings page's effect resolves the
section and navigates when the requested one differs from the resolved one
(`settings.rs:321`-`:331`, `if requested != Some(resolved) { navigate_for_effect(resolved.route(), …) }`)
— a bare `/settings` has `rest=""`, so it lands on the profile route. The reference answered `/settings`
without touching the path.

The label sets differ by more than the tab: the port's settings surface carries eight `a#drawer-item`
rows (Companies, Dashboards, Notes, Opportunities, People, Probes, Tasks), plus `drawer-header-button`
Search/Collapse, `app-icon-button` Notifications/theme-toggle and the profile `t-button`s (Upload, Remove,
Change Password, Delete account). The reference's settings surface carries **no `drawer-item` at all** and
instead shows its own panels: three `div#_panel…` rows on `height, opacity` at `0.3s`, a `span#_thumb…`
on `inset-inline-start` at `0.3s` (a switch thumb), a `span…#sw…` on `background-color`, and two width
transitions. So part of the 19-vs-12 gap is which drawer is expanded and which panel set is mounted, not
a duration or easing difference. The cause stays open until a controlled re-capture — both sides, one
bundle, same landing path — decides whether the reference simply renders its objects drawer collapsed on
its settings route. Until then this row is **NOT a claimed parity divergence**; it is located and
re-checkable at `app.rs:319` and `settings.rs:321`.

What the tier genuinely still lacks is the **record-detail route**, not settings. A scan of all 83 JSON
artifacts under `rust/parity/frontui/` finds a record id in exactly **2** surface `href`s, and both are
the port's own `:side-panel`, where the id sits percent-encoded inside a query parameter
(`/objects/people?panel=%2Fobjects%2Fpeople%2Fbc41a498-…`) rather than in the pathname; the reference's
`:side-panel` `href` stays `/objects/people`. No capture has ever navigated a record route. `/objects/:plural/:id`
and `/object/:singular/:id` both exist as routes (`app.rs:316`, `:318`), so the full-record page
`RecordShowPage` renders is unmeasured on both sides.

### The reference's record surface, probed from the live reference (no lane build)

Item 5 said the reference contract has to be probed from the reference rather than guessed from the
port's markup, so that half was banked while the build window was closed. Runners and artifacts live in
`rust/parity/frontui/show-page/` (`run-ref-click.sh`, `ref-workspace-people.sh`, `ref-person.sh`).

Which workspace the browser lands in was measured, not assumed: `ref-workspace-people.sh` censused every
`workspace_*` schema read-only, and the record id the reference itself links is the one in
`workspace_17jjf9u2w16ju9hkk0noxopgi` — the host named by `creds.origin` — not the 8-person
`workspace_bs1q9gshl7viwnh7q29z7gi5q`. A first capture used the latter's id and is kept as
`reference-record-foreign-id-404.json` precisely because it is a control: a foreign-workspace id answers
the not-found shell.

Measured, all reference-side:

| leg | artifact | result |
| --- | --- | --- |
| click the row on `/objects/people` | `reference-panel-click.json` | the reference navigates to `/objects/people?panel=%2Fobject%2Fperson%2Fbc41a498-9c3b-44b7-a7b4-29d3b31af2ed` — the panel parameter carries a **singular** `/object/<singular>/<id>` path |
| deep-link `/objects/people/bc41a498-…` (plural, index-style) | `reference-record-plural-id-404.json` | the not-found shell: `The page you're seeking is either gone or never was`, body innerText 2130 chars. Not a code verdict on the port — this route is simply not the reference's |
| deep-link `/object/person/bc41a498-…` (singular) | `reference-singular-route.json`, `reference-singular-body.json` | the route is served: no 404, breadcrumb `People / Bob Diaz`, pager `(1/1)`. But `[data-record-show-page-body]` is an empty container (`<div data-record-show-page-body><div class="s1n20cjt"></div></div>`, 85 chars) and body innerText is 83 chars — the field rows are not in the DOM at ~16 s of settle |
| the opened panel's own root | `reference-panel-aside.json` | `aside.s1kdkk32` sized by `--side-panel-width`, carrying `data-record-show-page-body`, `data-side-panel-page-info`, `data-page-surface`, a 48px header row, and innerText `B \| Bob Diaz` (10 chars) — the record's field labels (`Email`, `Job title`, `Company`) are absent from its 4153-char markup |

So the reference's record surface is the **panel over the index with a singular-path parameter**, and on a
cold deep-link its field area renders empty inside the documented body marker. Two consequences, both
stated as open rather than as parity: the port's full-record page (`app.rs:318`
`/object/:singular/:id` → `RecordShowPage`, the route my name-cell pin targets) has no reference-side
page counterpart to diff against at the same settle budget, and any record-detail row this lane files has
to say which surface it compared — panel or page — because the reference answers those two URLs with
different amounts of DOM. No divergence row is claimed from this half; the port legs run after the trunk
rebuild, against the same record id (`bc41a498-…` is the id **both** sides carry, which the port's
`?panel=%2Fobjects%2Fpeople%2Fbc41a498-…` in the motion artifact already showed).

The wire capture `reference-panel-click-wire.json` was scanned before committing: 2 JWT-shaped strings
were replaced with `<redacted-jwt>`, and the post-redaction scan reads 0 bearer, 0 `password`/`accessToken`
/`refreshToken` values and 0 `Cookie:` strings. `rust/tools/redact-capture.py` does not cover this file's
shape — it rewrites `requests[].postData` / `selectionSet` / `variables`, while this tool writes
`url`/`method`/`query`/`summary` — so the redaction was done against the JWT pattern directly.

### The coordinator's five CC items, re-checked against this tip (`ae9096b4`) — three are already closed

The CC-4..CC-9 rows were quoted to me as open. Each was re-verified against the source on this branch
before writing anything, because a ledger row naming a line that does not contain the claimed code sends
the next reader after a phantom. Measured with `grep -n` on `ae9096b4`, no build:

| item | quoted anchor | what the tip actually has | verdict |
| --- | --- | --- | --- |
| CC-4 command-menu ARIA | `front-app/src/command_menu.rs:1243` carries `role=listbox`/`role=option` + "Commands and records" | `:1243` is `<div id="command-menu-results">`; `role="listbox"`, `role="option"` and `"Commands and records"` each grep **0** times in `command_menu.rs` | **CLOSED** — the port emits neither, which is the stated reference contract |
| CC-6 create-record button | `record_index.rs:1812`, `:5236`, `record-create-panel[role=dialog]` | `:1812` is `.collect::<Vec<_>>();` and `:5236` is a `record_table_row(...)` call. The real surface is `record_index.rs:1831`/`:1833`/`:1836`/`:1837` (`<button type="button" class="record-table-add-new" on:click=move |_| on_add.run(())>`) | anchor **WRONG**, surface **REAL** — stays a divergence row, but the fix is a product decision (delete a user-facing button), not a parity slip |
| CC-7 caret colour | port computed `rgb(0, 0, 0)` vs reference `color(display-p3 0.2 0.2 0.2)` | `front-app/assets/style.css:58` `input, textarea { caret-color: var(--t-font-color-primary); }` and `front-app/assets/tokens-light.css:164` `--t-font-color-primary: color(display-p3 0.2 0.2 0.2)` — the reference's stated value. Pinned at `front-app/src/main.rs:202` and `:209` | source **MATCHES**; the `rgb(0, 0, 0)` reading is not reproducible from the shipped token, so it needs a fresh two-sided capture before it can be filed |
| CC-8 `/home` empty title | `/home` document title empty | `front-app/src/head.rs:28` seeds `route_title` to `page_title::APP_NAME`, `:40` `document_title()` = `resolve_document_title(route_title, page_titles)`, and `front-core/src/page_title.rs:60-65` falls back to `route_title` when the stack is empty — so an empty title is only reachable if a route writes an empty string | **NOT SUPPORTED** as stated; needs the capture that shows which of the two signals is empty |
| CC-9 `/settings/communications` → Profile | slug/permission resolution `settings.rs:110-115` | `communications` **is** a registered slug: `front-core/src/access_context.rs:214` (`as_str`) and `:248` (`route()`), so `parse_settings_section` (`settings.rs:48-53`) resolves it. `:110-115` is the *permission* fallback: `allowed_settings_sections(...).first()` | mechanism **REASSIGNED** — the fall-through is `section_allowed` (`settings.rs:55-65`) rejecting the account, not an unknown route. The separate real divergence is the slug name: the port says `communications` where the reference says `emails` |

CC-4's pin is non-vacuous, proven by its flip pair rather than by the grep alone:
`rust/parity/frontui/C1-menu.log` ends `test result: ok. 1 passed; 0 failed` and
`rust/parity/frontui/C2-menu.log` ends `test tests::the_command_menu_carries_no_listbox_or_option_roles ... FAILED`
with `0 passed; 1 failed` after the roles were re-added — pin at `front-app/src/main.rs:214`, restored
afterwards. The core pair shows the inverse: the flipped leg (`C1-core.log`) fails two `file_upload::tests`
and the unflipped leg (`C2-core.log`) reads `10 passed; 0 failed`.

### Created-by, settled by row census: the named case is unobservable on the reference, so no pin may assert it

The ask was "the renderer must render the NAME ALONE for a non-blank actor, with the pin asserting exactly
that". `rust/parity/frontui/created-by/census-ref-creator.sh` (read-only, `twenty_ref` only) answers whether
the reference even has a row to test that against:

| schema | table | rows | NULL | len 1 | blank after btrim | non-blank |
| --- | --- | --- | --- | --- | --- | --- |
| `workspace_17jjf9u2w16ju9hkk0noxopgi` (the capture origin's) | person | 1 | 0 | 1 | 1 | **0** |
| | company | 10 | 8 | 2 | 10 | **0** |
| | task / note / opportunity | 0 | — | — | — | **0** |
| `workspace_bs1q9gshl7viwnh7q29z7gi5q` (8 people) | person | 8 | 0 | 8 | 8 | **0** |
| | company | 9 | 1 | 8 | 9 | **0** |

Distinct non-null names across both schemas: `[ ]` — one space, nothing else. So there is **no non-blank
creator row anywhere the parity account can read**, and the "name alone, no leading dash" half of the
contract has no comparator on the reference side. The measured half stays the measured half: with the
corrected fixture (`db4cd007` seeds one space plus this workspace's member) both sides render the created-by
cell as `'- '` = codepoints [45, 32] and the chip as initial + RAW name (`'BBob Diaz'`, `'IInitech'`) — byte
identical. Writing a brief's contradicted contract into a pin would pin an unmeasured claim; if the named
case must be closed, the cheap route is a **port-side** seeded row with a non-blank `createdByName` in
`nudge_ui_parity` (a permitted name), which needs no reference sign-in and no mutation of the read-only host.

### What is blocked, and why nothing was pushed to answer it

Two of the remaining asks need a served bundle, not a source edit: the re-captured column-header duration leg
and the `/home` + caret captures. The machine says otherwise right now — a canonical harness is live
(`pgrep` finds `test-workspace.sh` pid 51147 and `gate-batch.sh` pid 50991, holding port 3040), usable RAM is
**3.0 GiB** by the `vm_stat` rule ((free+inactive+speculative)×16384), and `cargo` is already running. A
`trunk build` under those conditions is the exact failure recorded for batch BI: the harness gets OOM-killed
mid-leg, its chain log stops at `harness leg start` with no `HARNESS_RC=`, and the batch publishes nothing.
So this tip carries the verification and the census only, and the two capture legs stay open with their
anchors named.

### CC-11..CC-15 from the coverage census — two are stale-bundle artifacts, one has a wrong anchor set

The census block (`rust/parity/coverage-census-2026-12-05/ledger-rows.md`, committed on the census lane's
`d93cee68`, which my branch does not carry) raised five more frontend rows. Each was checked against this
tip and against the census's own saved captures before touching anything.

**CC-12 and CC-7 are the same instrument failure, and it is measurable.** The census read the port's toast
viewport at `z = "2147483647"` and its input caret at `caret: rgb(0, 0, 0)`
(`app-behavior/toast/port.json`, `app-behavior/focus-cursor/port.json`). Both source rules exist on this
branch: `front-app/assets/style.css:158` is
`.t-toast-viewport { --toaster-offset: 40px; position: fixed; z-index: 10002; …}`, which is the reference's
own measured value, and `:58` is `input, textarea { caret-color: var(--t-font-color-primary); }`. The
explanation is the served bundle, not the code:

| tree | `assets/style.css` | served `dist/style-*.css` | toast z in the served bundle | `caret-color` in the served bundle |
| --- | --- | --- | --- | --- |
| main checkout (`bd22c09e`) | 2026-12-05 20:34:35 | **2026-12-04 21:47:34** | `z-index: var(--t-last-layer-z-index)` | **0 occurrences** |
| this branch | 2026-12-05 18:58 | 2026-12-05 19:53:19 | `z-index: 10002` | 1 occurrence |

`--t-last-layer-z-index` resolves to `2147483647` (`front-ui/src/tokens/generated.rs:80`), so a page served
from the main checkout's bundle reports exactly the two numbers the census recorded. The census lane's own
worktree has no `dist/style-*.css` at all, so its port could not have served its own CSS — the numbers came
from a bundle built before the rules landed. This is the failure class my UI tier already refuses
(`d129a46c` "Make the UI tier refuse a diff measured on an unrendered page", and the
`UI_SKIP_FRONTEND_BUILD` / `dist_scan` guard at `rust/tools/measure-ui-parity.sh:132-152`): **the census
must rebuild the port bundle from the tree it is measuring, or point at this branch's `dist`.** Neither row
needs a product change, and both are pinned here: `main.rs:394` asserts the `10002` declaration and
`main.rs:397` asserts the last-layer variant is ABSENT; `main.rs:202` asserts the caret rule and `:209` the
`color(display-p3 ` token value.

**CC-13 cannot be closed from the artifact because the two sides matched different elements.** The saved
pair is `out.button = {cursor, outline, tabindex}` on both sides but
`out.row = {cursor: 'auto', tabindex: '0'}` appears **only** in `focus-cursor/port.json` — the reference
capture has no `row` key at all. The row text itself says as much ("a row node takes the port's
`tabindex=0` instead"), so `tabindex=null` vs `tabindex=0` compares the port's row handle against the
reference's button. The runner that produced these objects is not in the repo (grepping `negativeTabindex`
finds only `ledger-rows.md` and the two JSON files), so the selector is unrecoverable and the comparison is
not like-for-like. The counts (121/61 vs 35/5) are a DOM-state difference, not a tabindex policy: this
branch's own record of the same surface is `record_index.rs:1983` and `:2046`, which implement roving
`tabindex` (`"0"` for the focused index, `"-1"` for the rest) — that is the source of a large
`negativeTabindex` and it is the correct ARIA grid pattern. What the port has **no** explicit
`tabindex` for is the command-menu `<button>` at `command_menu.rs:1124-1131`; whether the reference's
`tabindex=0` button is that same control is exactly what the missing selector would have told us.

**CC-11 is real, but the proposed fix breaks row dragging as measured.** Anchor set on this tip: the four
column handles are `record_index.rs:1832` (`add-new` row), `:2380` (head), `:2554` (row), `:2641`
(skeleton) — not `:1808/:2356/:2524/:2610` (`:1808` is inside the rating-star view). The reference's
`record-index-container-gater-for-drag-scroll` node greps 0 times in this file, so that half of the row
stands. But `cell-drag` is not decoration on this branch: `begin_pointer` gates the whole row-drag flow on
`target.closest(".cell-drag")` (`record_index.rs:1226`), `record-table.css` styles
`.record-table-head > .cell-drag` as the sticky handle (pinned at `:6699`), and two pins name the class
(`:6107`, `:7568`). Dropping it as the row suggests would disable row reorder. And the census sample cannot
say what the reference's replacement handle class is, because `handleSample` truncates every `cls` to 40
characters (`'record-index-container-gater-for-drag-se'`, `'header-cell record-table-column-drag-and'`).
The count delta is also partly a different cause: 6 of the port's 14 nodes are `t-menu-separator`
`role=separator` at 0×0, against the reference's single `_separator_wvat8_43` — menu DOM state, not column
handles. **CC-11 needs one more reference probe with untruncated class lists and the row-drag handle named
before any class is removed.**

Reproduced with `sh rust/parity/frontui/check-served-bundle.sh` (added this block, run from each tree root):
main checkout prints `SERVED_BUNDLE_STALE=1`, `skew_min=1367`, `PROBE[caret-color] sources=1 served=0
DIVERGED`, `PROBE[toast-z-10002] sources=1 served=0 DIVERGED`, `PROBE[toast-z-lastlayer] sources=0 served=1
DIVERGED`; this branch prints `SERVED_BUNDLE_STALE=0`, `skew_min=0` and `MATCH` on all three probes. Any
future UI row measured on a port whose served bundle is stale is now stampable in one command.


### The two pins that close CC-7 and CC-12 are proven by flipping the asset rules, on this tip

The stale-bundle diagnosis says the census measured a build that predates these rules. The matching claim —
that this branch carries them and a pin defends each — is now proven rather than cited, with the gate's own
target shape for this crate. `rust/tools/gate-batch.sh:52` runs `nudge-front-app` with `--bins` (the crate
has no lib target; its tests live in `src/main.rs`), and my first attempt used `--lib` and died with
`error: no library targets found in package 'nudge-front-app'` — `rc=101` with **no `test result:` line**,
which is an invocation error, not a code verdict. `rust/parity/frontui/run-css-flips.sh` reruns it correctly
and flips each CSS rule the pin reads, restoring between legs:

| leg | stamp | meaning |
| --- | --- | --- |
| baseline | `rc=0 running=1 results=1 passed=537` | the whole `nudge-front-app` binary suite is green on `9b0c5ca1` |
| flip 1 — delete `input, textarea { caret-color: … }` | `caret_color_now=0`, `rc=101`, `test tests::the_caret_draws_in_the_reference_primary_font_colour ... FAILED`, `0 passed; 1 failed; 537 filtered out` | the caret pin bites; CC-7 is guarded by a test, not by a comment |
| restore 1 | `RESTORE1_BYTE_IDENTICAL=1` | `cmp -s` against the pre-flip copy |
| flip 2 — `z-index: 10002` → `var(--t-last-layer-z-index)` | `toast_10002_now=0`, `rc=101`, `test tests::the_toast_layer_carries_the_reference_stack_and_icon_layout ... FAILED` | the toast tier pin bites; the flipped value is exactly what the census measured |
| restore 2 | `RESTORE1/2_BYTE_IDENTICAL=1`, `restored rc=0 passed=537` | the tree is byte-identical to the tip and green again |

Flip 2 is the useful one to read against the census row: the value the census reported for the port
(`2147483647`) is precisely what this branch produces **only** when the rule is broken. A pin that goes red on
that edit is the proof that the served bundle the census used did not contain the rule at all.

Same run, same tip, the other legs (`rust/parity/frontui/tip-2026-12-05/fui-tip-prove.txt`):
`FMT_RC=0`, `TEST[front-core] rc=0 passed=160`, `TEST[front-ui] rc=0 passed=173`. And the pin census found
`the_command_menu_carries_no_listbox_or_option_roles`, `the_caret_draws_in_the_reference_primary_font_colour`
and `the_toast_layer_carries_the_reference_stack_and_icon_layout` in `crates/front-app/src/main.rs`,
`a_created_by_cell_keeps_a_whitespace_only_actor_name_raw` in `crates/front-app/src/record_index.rs:7028`,
and **`a_whitespace_only_actor_name_falls_to_the_dash_like_an_absent_one` decl=NONE** — the pin name in the
brief is not on this branch, because it names a contract nobody measured. What the branch actually pins is
stronger and covers both cases: `record_index.rs:7028-7053` renders a non-blank actor `"Ada Byron"` and
asserts `>Ada Byron<` (the name alone, no dash prefix — the half the brief asked for) and renders a
whitespace-only actor `"  "` asserting `>  <` (the raw value, which is what produces the reference's measured
`'- '` = [45,32]). So the two readings were never in conflict: the port renders the name alone for a non-blank
actor and keeps the raw whitespace for a blank one, and the census section above shows the reference has no
non-blank creator row to observe directly — that half is pinned on the port's renderer, labelled as such.

### CC-14 and CC-15 are contradicted by the reference itself, and a control proves it

`rust/parity/frontui/settings-sections/run-ref-settings-sections.sh` (new, read-only, live reference at
:3001, origin keyed to the capture workspace) captured four reference routes with `document.body` as the root.
The discriminator is the reference's own not-found copy plus the presence of section headings:

| captured route | `<` in html | body innerText | `<h*>` headings found | not-found copy present |
| --- | --- | --- | --- | --- |
| `/settings/profile` (**control**) | 1197 | 4000 | `Picture, Name, Email, Two Factor Authentication, Change Password, Devices` | no |
| `/settings/workflows` | 1142 | 2256 | none | **yes** |
| `/settings/ai-templates` | 1142 | 2256 | none | **yes** |
| `/settings/emails` | 1142 | 2256 | none | **yes** |

The control is what makes the three identical rows readable: a working section renders a different node count
and real headings, and the three questioned routes render byte-for-byte the same shell containing *"The page
you're seeking is either gone or never was. Let's get you back on track"*. So the reference does **not** serve
`/settings/workflows` or `/settings/ai-templates`; the census's `{nodes: 2277, nf: false}` counted the SPA
shell plus the not-found message and its own not-found detector missed text that is plainly in `innerText`.
Two consequences pointing in opposite directions:

1. **CC-14/CC-15 must not be closed by adding a section.** Adding Workflows/AiTemplates to `SettingsSection`
   (`front-core/src/access_context.rs:172-201`, whose `as_str`/`label`/`route` tables are at `:203`/`:220`/
   `:237`) would create a screen the reference does not have — that opens a divergence instead of closing
   one. As stated, both rows are **NOT_DIVERGENT**.
2. **The same capture kills CC-9's naming half.** The reference nav rendered on all four routes lists
   `profile, experience, general, objects, layout, members, developers, applications, ai, communications,
   community` — it carries **`/settings/communications`**, which is exactly the port's slug
   (`access_context.rs:214`, `:248`). `/settings/emails` was the census's invented test URL, and the reference
   404s it. There is no slug-name divergence to fix.
3. **A real row takes their place, in the opposite direction.** For a slug it does not know, the port
   redirects and the reference 404s. The port has the not-found surface with the reference's exact copy
   (`front-app/src/pages.rs:739-767`, wired as the router fallback at `app.rs:301`, `:331`, `:333`) but a
   `/settings/*rest` URL never reaches it: `parse_settings_section` (`settings.rs:48-53`) returns `None`, so
   `resolve_settings_section` (`:103-116`) picks the first allowed section and the effect at `:326-331`
   navigates there. Closing this means separating *unparseable* (→ not found) from *parseable but
   unpermitted* (→ today's redirect), and `settings.rs:3767` is the pin that currently asserts the redirect
   for `"missing"` — it would have to change, deliberately, on a two-sided capture rather than to match a
   brief. `run-ref-unknown-slugs.sh` captures `/settings/roles` (a section absent from this account's nav)
   beside `/settings/zz-not-a-section` to separate those two cases; the port half needs a served bundle.

Note the census's own ledger already retracted two invented slugs the same way (`ledger-rows.md:27-29`:
`/settings/data-model` and `/settings/apps` were wrong test slugs, not divergences). CC-14, CC-15 and the
`emails` half of CC-9 are the same class that the retraction caught, one row later.

#### The unknown-slug follow-up: the reference cannot tell an unlisted section from garbage, and it shows the port's own not-found copy in place

`sh rust/parity/frontui/settings-sections/run-ref-unknown-slugs.sh`, scored with
`sh rust/parity/frontui/settings-sections/score-unknown.sh`, asked one question: is `/settings/roles`
(a section name the reference's own nav does not list for this account) rendered differently from
`/settings/zz-not-a-section` (a slug that exists nowhere)? If they differed, the port would need to split
"unparseable" from "unpermitted" in `resolve_settings_section` (`front-app/src/settings.rs:103`). They do not.
All six captures, with one consistent metric applied to every file:

| route | `<` in outerHTML | tags | innerText | reference not-found copy? | `<h1>`/`<h2>` |
| --- | --- | --- | --- | --- | --- |
| `/settings/profile` | 1197 | 613 | 4000 (harness cap) | no | 6 |
| `/settings/workflows` | 1142 | 589 | 2256 | yes | 0 |
| `/settings/ai-templates` | 1142 | 589 | 2256 | yes | 0 |
| `/settings/emails` | 1142 | 589 | 2256 | yes | 0 |
| `/settings/roles` | 1142 | 589 | 2256 | yes | 0 |
| `/settings/zz-not-a-section` | 1142 | 589 | 2256 | yes | 0 |

The five non-rendering routes are indistinguishable: same tag count, same 2256 characters, the same sentence —
"Off the beaten path / The page you're seeking is either gone or never was. Let's get you back on track / Back
to content" — and no section heading. `roles` behaves exactly like garbage, so there is no observable
"unpermitted" page for the port to reconcile. Two notes on the numbers, because both bit me while reading
them: the first table's `1197` is a `html.count("<")` metric while the follow-up's scorer counted `<[a-z]`
tags, which reads `613` on the same file — the table states both so no row is compared across metrics; and the
`4000` on profile is the harness's own `innerText.slice(0, 4000)` cap
(`rust/tools/capture-show-page.mjs:244`), not the page's real length.

The sentence the reference shows is **the port's own string**, character for character:
`front-app/src/pages.rs:765-770` renders "Off the beaten path", "The page you're seeking is either gone or
never was. Let's get you back on track" and "Back to content", pinned at `pages.rs:976` and `pages.rs:978`, and
`app.rs:331`/`app.rs:333` wire `NotFoundPage` as the `*rest` fallback. So the surface already exists. What
differs is that the port never lets it show on the settings path: the effect at `settings.rs:321-331` compares
the requested slug with `resolve_settings_section` and calls `navigate_for_effect(resolved.route(), …)` the
moment they differ, and the unit test `invalid_and_denied_leaves_fall_back_to_the_first_allowed_section`
(`settings.rs:3762`) pins that outcome — `resolve_settings_section("missing", …)` is asserted to be
`SettingsSection::Profile` at `settings.rs:3766-3768`. The reference leaves the URL where it is (every
capture's `href` still ends in the requested slug) and renders the not-found copy in place.

So the surviving row is not "the port lacks two settings screens" — it has neither because the reference ships
neither — but "for an unlisted `/settings/<slug>` the port moves the URL to the first permitted section where
the reference stays and shows the not-found page". Closing it means editing the effect at
`settings.rs:329-330` to leave an unparseable slug alone so `NotFoundPage` renders, and changing the assert at
`settings.rs:3766-3768` accordingly. That is a deliberate contract change to a pinned behavior, and it needs a
two-sided capture of the port's own served route before the pin moves, so it is reported rather than
implemented here. `grep -c not-found rust/crates/front-app/src/settings.rs` reads 0 on this branch — there is no
settings-specific not-found view to fall back to, only the routed `NotFoundPage`.

### CC-11 follow-up: the untruncated reference probe names one attribute, and CC-13 gets a like-for-like instrument

The previous block ended with "**CC-11 needs one more reference probe with untruncated class lists and the
row-drag handle named before any class is removed**". That probe now exists and ran against both live
origins in one pass: `rust/parity/frontui/drag-handle/probe-drag-and-focus.mjs`, selector
`[class*="drag"], [class*="handle"], [data-dnd-sortable-handle], [aria-roledescription]`, class strings
kept to 160 characters instead of the census's 40. Captures
`rust/parity/frontui/drag-handle/dragfocus-port.json` (origin `http://127.0.0.1:3093`, 16:09:36Z) and
`dragfocus-reference.json` (origin `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, 16:09:54Z); the
reference-only markup reads are `run-ref-drag-handle.sh` → `ref-row.json`, `ref-header.json`,
`ref-rowparent.json` and `run-ref-gater.sh` → `ref-gater.json`.

**The gater is not a handle.** Untruncated, the node the census calls
`record-index-container-gater-for-drag-scroll` is `record-index-container-gater-for-drag-select` — and
`grep -c gater-for-drag rust/crates/front-app/src` is 0 on this branch, so neither spelling exists in port
source. `ref-gater.json` shows what it wraps:

```
<div class="record-index-container-gater-for-drag-select s6ifxqw">   ← depth 14, 1 child
  <div class="s14zn93j"><div class="s7x11bk"></div><div class="ss0phka">
    <div id="scroll-wrapper-record-table-scroll-people-…" class="s1e6bfi3 scroll-wrapper-x-enabled …">
```

It is the outermost record-index container, not a per-row or per-cell handle. The port has no wrapper at
that level either: `grep -rn scroll-wrapper rust/crates/` outside `dist/` is three hits, all of them the
dashboard's `page-layout-scroll-wrapper` (`dashboard.rs:3754`, `:4024`, styled at `dashboard.css:7`), and
the record-index hierarchy stops at `<div class="record-table" style=table_style>` (`record_index.rs:5213`).
Its styles come from the hashed class `s6ifxqw`, so what it changes is not readable from the markup — the
armed follow-up is `gater-styles.mjs` driven by `run-gater-styles.sh`, which walks the row's ancestor chain on both
sides and prints `userSelect`, `cursor`, `position`, `overflow` per level. **Not run yet**: both CDP
sessions (9551/9552) refuse connections as of this write, so that leg is unmeasured, not settled.

**Handles are equal; one attribute is not.** The two samples align node for node:

| node | reference | port |
| --- | --- | --- |
| `record-table-column-drag-and-drop` cells | 3 | 3 |
| header drag cell children | 0 (`ref-header.json`: `<div class="header-cell record-table-column-drag-and-drop s107y1s8" style=…></div>`) | 0 (`record_index.rs:2380`) |
| `aria-roledescription="draggable"` grips | 8 | 8 |
| grips carrying `data-dnd-sortable-handle` | 7, all header titles (`s15hjodz`) | 7 header titles (`record-header-title`) **+ 1 row cell** |
| row drag cell `data-dnd-sortable-handle` | absent | `"true"` — `record_index.rs:2555` |
| `react-dnd-handle` (the census's reference class) | 0 | 0 |
| `cell-drag` | 0 | 3 (the same 3 cells, and the pointerdown gate at `:1226` needs it) |

So the real, instrument-visible CC-11 delta is one attribute on the row's drag cell, not a missing handle:
the reference marks only its header titles as sortable handles and leaves the row cell bare. Nothing in the
port reads the row-level marker — the only CSS selectors for it are `record-table.css:323`, `:331`, `:337`,
all scoped to `.record-header-title[data-dnd-sortable-handle]` — but one pin asserts it:
`the_record_row_handle_carries_the_sortable_marker` (`record_index.rs:6100`, attribute test at `:6107-6112`).
Dropping the attribute is therefore a two-part change in my files (`:2555` plus that pin rewritten to the
reference's shape), it needs a `trunk build` before any browser leg can see it, and it is **not applied in
this commit**: no build was started while `bash rust/tools/gate-batch.sh BM` held the canonical harness
with 3.7 GiB usable RAM and a sibling lane's `trunk build --release` running.

**CC-13, measured like-for-like for the first time.** Same capture, `/objects/people`, both sides:

| metric | port | reference |
| --- | --- | --- |
| focusable nodes | 71 | 52 |
| explicit `tabindex="0"` | 15 | 44 |
| explicit `tabindex="-1"` | 30 | 3 |
| no explicit tabindex (natively focusable) | 26 | 5 |
| **tabbable total** (0-explicit + native) | **41** | **49** |

Composition, from `tabindexTally` in the two files: the reference's tabbables are
`div[tabindex=0][role=button]` ×26 (its editable cells), `span[tabindex=0]` ×8, `button[tabindex=0]` ×7,
`span[tabindex=0][role=checkbox]` ×2, `div[tabindex=0][role=separator]` ×1; the port's are
`div[tabindex=0][role=button]` ×9, `button[tabindex=0]` ×3, `button[tabindex=0][role=menuitemradio]` ×1,
`button[tabindex=0][role=menuitem]` ×1, `div[tabindex=0]` ×1. The port's 30 negatives are 24
`button[tabindex=-1][role=menuitem]` + 6 `button[tabindex=-1][role=menuitemradio]` — menu DOM that stays
mounted while closed. **The direction the census reported is inverted**: the port is not the side with more
tabbables (41 vs 49), and the census's "5 vs 19 tabbables in the open menu" is not reproducible — with
trusted input, neither side opens a menu at all (`cell-port.json`/`cell-reference.json`, 13:07/13:08Z:
⌘K and a trusted mouse click at the `[aria-label="Search"]` button centre give `listbox=0 option=0 dialog=0`
on both, `steps=[trusted-cmd-k opened=false, trusted-mouse opened=false]`). What that pair does reproduce is
the mounted-menu difference: the port carries `menu=2 menuitem=25` on a people table with no menu open, the
reference carries `menu=0 menuitem=0`. Two caveats that keep this row open: the two sides did not hold the
same number of data rows at capture time (11:57Z both `rowCount=1`; 13:08Z the reference read `rows=0`,
16:09Z `tableCells` 39 vs 44), so every count that scales with rows is composition-only; and on the settings
leg the port is at `/settings/profile` after the redirect while the reference is at `/settings`, so its 43 vs
22 is two different pages, not a divergence.

**The created-by cell class filter finds nothing on either side, which is consistent with the closed row.**
The 13:07/13:08Z probe filtered on a `createdby` substring of `class` and returned `0` cells on both sides
(`cell-port.json`, `cell-reference.json` — the reference's cells are hashed: `table-cell
record-table-column-field-2 s1e51d2w`). The published byte evidence does not depend on a class name:
`created-by-port.json`/`created-by-reference.json` (11:57Z, origins `127.0.0.1:3093` and `127.0.0.1:3001`,
both `rowCount=1`, `createdIndex=4`) record `createdCell.text="- "` with `codepoints [45,32]` at
`rect x=621 y=121 w=150 h=33` on each side, and `nameCell.text="BBob Diaz"` = `[66,66,111,98,32,68,105,97,
122]` on each side. That row stays closed; nothing here reopens it.

**Flip status on the pushed tip.** `rust/parity/frontui/run-css-flips.sh` (`-j 1`,
`CARGO_TARGET_DIR=/tmp/nudge-target-front-ui`) recorded on `9b0c5ca1`: baseline
`rc=0 running=1 results=1 passed=537`; caret flip `rc=101` with
`tests::the_caret_draws_in_the_reference_primary_font_colour ... FAILED`; toast flip `rc=101` with
`tests::the_toast_layer_carries_the_reference_stack_and_icon_layout ... FAILED`; both restores
`BYTE_IDENTICAL=1`; restored `rc=0 passed=537`. Those logs are tracked at
`rust/parity/frontui/tip-2026-12-05/fui-flip2.txt`. `HEAD` has since moved to `7b1867da`, and four of the
five commits after `9b0c5ca1` are evidence-only (`7b1867da` adds captures, `b7129a47` the unknown-slug
capture, `a3beba77` the created-by/command-menu capture, `6d7612e6` a two-line clippy fix that removes two
`Copy` callback clones with no markup change); the suite has **not** been re-run on `7b1867da`, so the
recorded rc belongs to `9b0c5ca1` and is labelled as such.
### CC-14/CC-15 closed on the port side: an unlisted `/settings/<slug>` now renders the not-found card instead of rewriting the URL

The two blocks above settle the reference half (the reference ships no workflows / ai-templates / roles
screen — every one of those slugs answers the same 1142-node / 589-tag / 2256-character not-found page, no
headings, and keeps the requested URL) and name the surviving row (the port rewrote the URL to the first
permitted section instead). This block is that row being closed, with the port measured on the same probe in
the same round.

`settings-sections/run-port-settings-slugs.sh` boots the lane's own server on :3093, mints a token with
`rust/tools/mint-port-token.py`, and captures every slug on **both** sides inside one round — the reference
re-captured rather than reused, because the fallback shape embeds a record index and a row-count drift
between two capture times would show up as a fake divergence. `score-slugs.py` then prints one aligned table.
Probe identical to the reference half: `CAPTURE_MODE=html`, `CAPTURE_ROOT_EXPR=document.body`,
`CAPTURE_SKIP_CLICK=1`, `/settings/profile` kept as the working control.

| route | side | href after settle | `<` | `<[a-z]` | innerText | not-found copy | h1/h2/h3 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `/settings/workflows` | reference | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `/settings/ai-templates` | reference | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `/settings/emails` | reference | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `/settings/roles` | reference | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `/settings/zz-not-a-section` | reference | unchanged | 1142 | 589 | 2256 | yes | 0 |
| `/settings` | reference | unchanged | 518 | 260 | 171 | no | 0 |
| `/settings/profile` (**control**) | reference | unchanged | 1197 | 613 | 4000 (cap) | no | 6 |
| `/settings/workflows` | port, **before** the fix | **`/settings/profile`** | 738 | 337 | 825 | no | 8 |
| `/settings/workflows` | port, after | unchanged | 539 | 245 | 335 | yes | 0 |
| `/settings/ai-templates` | port, after | unchanged | 539 | 245 | 335 | yes | 0 |
| `/settings/emails` | port, after | unchanged | 539 | 245 | 335 | yes | 0 |
| `/settings/zz-not-a-section` | port, after | unchanged | 539 | 245 | 344 | yes | 0 |
| `/settings/roles` | port, after | unchanged | 716 | 325 | 380 | no | 2 (`Roles`, `All roles`) |
| `/settings` | port, after | **`/settings/profile`** | 738 | 337 | 825 | no | 8 |
| `/settings/profile` (**control**) | port, after | unchanged | 738 | 337 | 825 | no | 8 |

Served-bundle stamps for that round: `DIST=rust/crates/front-app/dist/style-bd62a87801a1bff9.css
skew_min=0 src=2026-12-05 23:30:40 dist=2026-12-05 23:43:10`, `SERVED_BUNDLE_STALE=0`.

What changed in the product, and where:

- `resolve_settings_section` (`front-app/src/settings.rs:104`) returns `Option<SettingsSection>`: an empty
  rest still yields the first permitted section, a non-empty rest yields `parse_settings_section(rest)`
  filtered by `section_allowed` with **no substitute**.
- the redirect effect (`settings.rs:326-331`) navigates only when a section actually resolved, so a cold
  visit to `/settings/workflows` keeps its URL.
- `current_section` is the resolver (`settings.rs:344-348`); the new `unresolvable_leaf` closure sits at
  `settings.rs:350`; the content branch `} else if unresolvable_leaf() { NotFoundPage().into_any() }` is at
  `settings.rs:504-505`, between the permitted-section render and the `Opening settings...` loading state, so
  the nav stays and only the content area becomes the card. `use crate::pages::NotFoundPage;` is the import.

Two pins, one contract and one shape:
`a_denied_or_unknown_leaf_resolves_to_no_section_and_bare_settings_to_the_first_allowed` replaces
`invalid_and_denied_leaves_fall_back_to_the_first_allowed_section` (which asserted `missing` → `Profile`) with
seven legs — `missing` → `None`, denied `members` → `None`, permitted `developers` → `Some(Developers)`,
`permissions=None` + `members` → `None`, `""` → `Some(Profile)`, `"/"` → `Some(Profile)`, permitted `roles` →
`Some(Roles)`. `an_unresolved_settings_leaf_renders_the_not_found_card` is a source-shape pin over the product
half of the file (`include_str!` sliced at `#[cfg(test)]`): the branch appears once, `NotFoundPage().into_any()`
once, the closure definition once, and the old `unwrap_or(SettingsSection::Experience)` substitution is gone.

```
TIP=4c3fda93 SRC_MTIME=2026-12-05 23:43:04
baseline  rc=0   running=1 results=1 passed=35 failed=0
FLIP1_LANDED   or_else_now=1
flip1     rc=101 running=1 results=1 passed=0  failed=1
   settings::tests::a_denied_or_unknown_leaf_resolves_to_no_section_and_bare_settings_to_the_first_allowed ... FAILED
RESTORE1_BYTE_IDENTICAL=1
FLIP2_LANDED   branch_now=1
flip2     rc=101 running=1 results=1 passed=0  failed=1
   settings::tests::an_unresolved_settings_leaf_renders_the_not_found_card ... FAILED
RESTORE2_BYTE_IDENTICAL=1
restored  rc=0   running=1 results=1 passed=35 failed=0
```

`cargo fmt --all --check` and `cargo clippy -j 1 -p nudge-front-app --all-targets -- -D warnings` both read 0
on the tip with these edits in the tree
(`/tmp/fui-bm2-clippy.log`).

The first flip run of `flip-settings-leaf.sh` recorded `flip2 rc=0` and that leg was **not** a proof: the
flip asserted `s.count(old) == 1` on a literal that occurs twice in the file (once in the branch, once inside
the pin that reads it), the assert threw before writing, and the leg went green on an untouched file. The
driver now partitions at `#[cfg(test)]` and asserts on the product half only. A non-landing edit is an
instrument event, not a result.

The wording matters for the ledger: the 2256-character page is **not** a 404 status page and **not** the
people table. It is the reference's in-app not-found card (`Off the beaten path` / `The page you're seeking is
either gone or never was. Let's get you back on track` / `Back to content`) mounted over a second
`<div data-page-surface="main">` holding the **Companies** index (`All Companies · 599`). `[role=row]` reads 0
on every route on both sides, so that index is not expressed in the row-role markup the record-index pins use.

`/settings/roles` is a separate row, and it is data rather than routing. Both sides were queried read-only on
`infra-db-1`: the reference's capture account resolves to the **Admin** role with **zero** rows in
`core."rolePermissionFlag"` across the whole database (its `core."permissionFlag"` has 27 distinct keys
including one `ROLES`), while the port's `nudge_ui_parity` carries 148 role-grant rows and 131 `ROLES` flag
rows, so the port's parity-workspace role is granted `ROLES` and `SettingsSection::Roles =>
Some(PermissionFlag::Roles)` (`front-core/src/access_context.rs:315`) lets the leaf resolve. That is why the
port renders `Roles` / `All roles` where the reference falls back. The port's *code* path for a denied leaf is
now the reference's (the `denied members → None` leg of the contract test), so nothing here needs a
`SettingsSection` variant; closing the roles row itself needs the two `currentUser.permissions` payloads
compared, which is a metadata read, not a DOM measurement.

Caveats: `html` is sliced at 60000 characters by the capture harness and `innerText` capped at 4000
(`rust/tools/capture-show-page.mjs:243-244`), so `nodes<` / `nodes<[a-z]` are counts within the slice and the
reference's profile row is capped while the port's is not. The two sides' settings screens are not
node-for-node comparable — the port's Profile renders 738 nodes where the reference renders 1197 — and that
profile-shape gap is its own open item, not something this row closes.

The scored artifacts for that round are the `port-settings-<slug>.json` / `.log` files and the `ref2-` pair for
each slug. Seven screenshots in that directory were byte-identical duplicates of another slug's capture and
were removed rather than committed — four of the five `ref2-` shots all hashed to `23b3f6d9` (the reference
renders one page for every slug, which is the finding), and the port's `ai-templates` / `emails` shots hashed to
the `workflows` one while `root` hashed to `profile` (the bare route renders the section it redirects to). The
four retained port shots and the three retained `ref2-` shots are those distinct bytes.
### CC-13's command-menu/search tabindex leg, closed on the attribute the instrument reads (front-ui lane, 2026-12-05)

`drag-handle/run-dragfocus2.sh` ran twice: once on the 23:43 bundle (the round that found the delta) and once
after the source fix and `sh rust/tools/build-frontend.sh` (bundle `style-bd62a87801a1bff9.css`,
`skew_min=0 src=2026-12-05 23:30:40 dist=2026-12-05 23:58:34`, `SERVED_BUNDLE_STALE=0`). One navigation per
side, the same selectors, `/objects/people`.

| round | side | drag hits | grips | focusables | `[tabindex]` | `tabindex=-1` | `button[tabindex=0]` | header cells' computed transition |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| before the fix | port | 11 | 8 | 71 | 45 | 30 | **3** | `duration 0s`, `property all` |
| before the fix | reference | 12 | 8 | 52 | 47 | 3 | 7 | `duration 0s`, `property all` |
| after the fix | port | 11 | 8 | 71 | 49 | 30 | **7** | `duration 0s`, `property all` |
| after the fix | reference | 12 | 8 | 52 | 47 | 3 | 7 | `duration 0s`, `property all` |

Three things come out of that row set, and none of them is the census's claim.

**The motion column-header duration is not a divergence.** Both sides report `transition-duration: 0s` /
`transition-property: all` on every header cell, in both rounds, and `grep -c 0.075s
rust/crates/front-app/dist/*.css` is 0 across the whole served bundle (the only `0.075` left is the unitless
`--t-animation-duration-instant` token). The census's `0.075s vs 0.1s` pair was a stale-bundle read, the same
class as the CC-12 and caret rows.

**The gater wrapper exists and is inert.** The reference carries
`record-index-container-gater-for-drag-select` with computed `userSelect: auto`, `cursor: auto`,
`position: static`, `overflow: visible`, `touchAction: auto`; the port has no node with either `gater`
spelling. Every one of those values is the initial value for a `<div>`, so the wrapper changes nothing the
instrument can observe — the port's chain computes the same thing without it. CC-11 therefore stays what the
earlier untruncated probe made it: one attribute delta (`data-dnd-sortable-handle` on the row cell, now
removed in source and proven by the row pin's flip), not a missing container.

**`tabindex` on the search and command controls was a real attribute delta, and the after-round bytes close
it.** Before the fix the port rendered the same controls with no attribute at all:

```
reference: {"tag":"button","aria":"Search","tabindex":"0"}
reference: {"tag":"button","aria":"Command Menu","tabindex":"0"}
port     : {"tag":"button","aria":"Search","cls":"drawer-header-button","tabindex":null}
port     : {"tag":"button","aria":"Command Menu","cls":"record-title-kebab","tabindex":null}
```

After it, the port's own capture returns the attribute on every trigger it exposes, and the tally column
matches the reference exactly (`button[tabindex=0]` 7 vs 7):

```
port: {"cls":"global-search","tabindex":"0","cursor":"pointer"}
port: {"aria":"Search","cls":"drawer-header-button","tabindex":"0","cursor":"pointer"}
port: {"aria":"Command Menu","cls":"record-title-kebab","tabindex":"0","cursor":"pointer"}
port: {"aria":"Search","cls":"mobile-nav-button","tabindex":"0","cursor":"pointer"}   (settings round)
ref : {"aria":"Search","cls":"_button_1tycy_1 …","tabindex":"0","cursor":"pointer"}
ref : {"aria":"Command Menu","cls":"_button_1tycy_1 …","tabindex":"0","cursor":"pointer"}
```

Both are `<button>` elements, so the tab order did not change either way — this closes the attribute the
capture compares, nothing more, and the ledger wording should say that. `layout.rs` now carries `tabindex="0"`
on all three search triggers (`:1050` header band, `:1065` drawer, `:1185` mobile nav — the port renders one
control in three responsive shapes, so all three are made tab stops the way the reference's is) and
`record_index.rs:1857` on the row's `record-title-kebab`. The port exposes a third search trigger the
reference does not (`global-search` in the header band, plus the mobile copy); that is the responsive-shape
count, not a tabindex question, and it is listed below as still open.

Two pins, both proven to bite with `drag-handle/flip-tabindex.sh`:

- `layout::tests::every_search_trigger_is_an_explicit_tab_stop` walks the product half of `layout.rs`,
  collects every `<button>` opening tag that mentions `global-search` or `aria-label="Search"`, requires
  three of them, and requires `tabindex="0"` inside each. It asserts the property per element rather than a
  literal attribute sequence, so rustfmt re-wrapping the tag cannot redden it.
- `record_index::tests::the_command_menu_kebab_is_an_explicit_tab_stop` renders `record_index_title` through
  the lane's `rendered_dom` reader and asserts the kebab node's `tabindex` and `aria-label`.

```
TIP=4c3fda93  2026-12-05T17:03:01Z   CARGO_TARGET_DIR=/tmp/nudge-target-front-ui, -j 1
baseline  rc=0    running=1 results=1 failed=0   1 passed; 0 failed; 541 filtered out
FLIP1_LANDED      search_tabindex_now=0
flip1     rc=101  running=1 results=1 failed=1
   layout::tests::every_search_trigger_is_an_explicit_tab_stop ... FAILED
RESTORE1_BYTE_IDENTICAL=1
FLIP2_LANDED      value_flip_only
flip2     rc=101  running=1 results=1 failed=1
   record_index::tests::the_command_menu_kebab_is_an_explicit_tab_stop ... FAILED
   test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 541 filtered out
RESTORE2_BYTE_IDENTICAL=1
restored  rc=0    running=1 results=1 failed=0   541 passed; 0 failed
```

`541 filtered out` on both flipped legs is the point: the flipped binary has the same module census as the
baseline, so each red can only have come from the named pin.

The first flip run's `flip2 rc=0` was **not** a proof, and the reason is an instrument lesson worth keeping:
that flip deleted the `tabindex="0"` line, and the flipped build then emitted three dead-code warnings for
`record_index.rs` items the tests use and compiled 456 tests where the unflipped binary has 542. The leg
printed `ok. 0 passed; 0 failed; 455 filtered out` — the pin was not in the binary, so no assertion ran. The
driver now flips the **value** (`"0"` → `"-1"`, line count unchanged) and `leg()` stamps the test census and
the selected pass/fail pair next to the rc, so a shrunken census is visible in the same line as the verdict.

**What did not close.** The focusable counts (`71` vs `52`) and the `tabindex=-1` counts (`30` vs `3`) are
still open, unchanged by the fix. The port's 30 negatives are menu DOM mounted closed (24
`button[tabindex=-1][role=menuitem]` plus 6 `[role=menuitemradio]`) while the reference's menu DOM is not in
the document at all — the divergence is that the port mounts its menus eagerly, not that it sets tabindex.
The `/settings/profile` leg from the same round is **not usable as evidence**: the port reads 43 focusables
where the reference reads 1298 (1273 of them `button[tabindex=0]`), which is the people table still mounted in
that browser session rather than a settings page — the cold per-route captures in `settings-sections/`
(reference 1197 nodes / 6 headings, port 738 / 8) are the like-for-like numbers, and that profile-shape gap
stays open on its own terms.

Served-bundle side effects proven in the same round: `.t-toast-viewport` resolves to `zIndex: 10002` in the
live port page (`position: fixed`, `bottom: 12px`, `right: 12px`, `pointerEvents: none`), so CC-12 is measured
on the served bundle rather than only in source. The reference's toast viewport is not in the DOM at all
(`toast=null` on every reference leg), which is why CC-12 was always a port-side token-value row and not a
two-sided comparison.
### CC-11 / CC-12 / CC-13 re-measured with one un-cut selector; the toast row's real divergence was the token (front-ui lane, 2026-12-06)

The coordinator's brief ordered all three census rows re-probed before anything was edited, "the same class as
CC-11's `5 vs 14 handles` that was really 3==3". `drag-handle/probe-drag-and-focus.mjs` was extended to do
exactly that: a 23-entry named selector map, every count taken over the whole document with the matched nodes'
FULL class strings (`selectorCounts` + `selectorClasses`), plus the live `:root` token read and a served-sheet
fetch (`css-token-probe.py`). `drag-handle/run-recount-cc11.sh` drives one navigation per side. Artifacts:
`drag-handle/recount-cc11-{port,reference}.json` (+ `.log`, `.png`), `recount-cc11-css-port.json`,
`recount-cc11-css-reference.json`, `recount-cc11-score.log`. Both captures are 17:47:05Z / 17:47:16Z on bundle
`style-bd62a87801a1bff9.css` (`SERVED_BUNDLE_STALE=0`).

**Every relayed number that did not reproduce.**

| row | what the census said | what one un-cut selector says on this tip |
| --- | --- | --- |
| CC-11 handles | port attaches `cell-drag` to **4** column handles, reference has none | **3** `.cell-drag` on the port, **0** on the reference — but the reference has **3** `.record-table-column-drag-and-drop` and the port has **3** too (`columnDragDropClass 3 == 3`). The handle population is equal; the class *hook* is the delta |
| CC-11 gater | reference has `record-index-container-gater-for-drag-scroll`, port lacks it | the spelling is **`-for-drag-select`** (`gaterDragSelect 0 vs 1`, `gaterDragScroll 0 vs 0`), and the node is inert — computed `userSelect: auto`, `cursor: auto`, `position: static`, `overflow: visible`, `touchAction: auto`, `pointerEvents: auto`, `zIndex: auto`. Every one of those is the initial value of a plain `<div>`, so the wrapper is not observable by this instrument |
| CC-13 magnitudes | port `focusableCount 121 / negativeTabindex 61`, reference `35 / 5` | **71 / 30** on the port and **52 / 3** on the reference (`focusables`, `negativeTabindex`). The direction is right, the magnitudes were not: the relayed pair came from a sampled read — the probe now tallies `tabindex` over *every* `[tabindex]` node, not the 60-node name sample |
| CC-12 pair | port toast `z-index 2147483647` vs reference `10002` | the **toaster already matches** (both compute `10002`); the divergent artifact is the **token** `--t-last-layer-z-index`, port `2147483647` vs reference `2147480000` |

Two more rows the same round settles as equal: `[aria-roledescription="draggable"]` grips **8 == 8**, and
`[data-dnd-sortable-handle]` **7 == 7** — the latter is the CC-11 fix already landed in this bundle, confirmed on
the served page rather than only in source.

**Why the reference's `10002` was real but for a different reason than the census thought.** The string
`10002` occurs exactly once in the reference's shipped sheet, and it is a colour
(`--t-color-transparent-brown1:#91110002`). A source grep for `10002` therefore lands on the wrong thing. The
live capture is the authority: `2026-12-05-5acc3433-ui/toast-reference.json` (same-day, committed `d1d630e4`;
the original 2026-11-28 pair is `rust/parity/ui/toast-reference.json`) records the reference's toast region as
`class="_root_1q2cc_1"` with **`style="z-index: 10002;"`** (computed `zIndex: "10002"`,
`position: fixed`, `inset: 834px 12px 12px 1132px`). The same component's *sheet* rule says otherwise —
`._root_1q2cc_1{--toaster-offset:40px;pointer-events:none;z-index:var(--t-last-layer-z-index);…}` — so the
reference sets the toaster layer with an inline override at mount time, and `10002` is what actually paints.
The port reaches the same computed value from a sheet rule (`.t-toast-viewport { … z-index: 10002; …}`,
`style.css:158`), which `main.rs:391-399` pins. **Equal on the attribute the instrument reads, different in
mechanism, and the mechanism is not a divergence a browser can see.**

**The token is the row worth closing, and it is not cosmetic.** The port defines `--t-last-layer-z-index:
2147483647` (int32 max) where the reference ships `2147480000` — measured live on `:root` on both sides and in
the served sheets: `css[port] tokens-light-0ab56bd2c4605c93.css last_layer=['2147483647']` against
`css[ref] index-CU0Df6zP.css last_layer=['2147480000', '2147480000']` (light + dark). Eight port rules consume
the token — `primitives.css:195` `.t-select-popup`, `:207` `.t-select-positioner`, `:229` `.t-tooltip-positioner`,
`:251` `.t-tooltip-popup`, `:333` `.view-picker .t-menu-root`, `record-table.css:459`
`.record-header-cell .record-column-menu`, `record-aggregate.css:65` `.record-aggregate-menu`, `style.css:511`
`.not-found-overlay` — and the reference has the same idiom (`._positioner_1d0uo_1{z-index:var(--t-last-layer-z-index)}`,
`._positioner_zlrze_1`, `._positioner_hijh9_42`). At `2147483647` the token **ties** the port's own
`.record-column-drag-clone` literal (`record-table.css:395`, `z-index: 2147483647`), so a column being dragged
and a tooltip/select/menu share one stacking level and paint order decides which covers which. The reference
carries `2147483647` exactly once and it belongs to a third-party portal
(`.react-datepicker__portal{z-index:2147483647;…}`), never to the last-layer token.

Fix: the token table and every sheet derived from it move to the reference's value.

- `front-ui/src/tokens/generated.rs` — both `LIGHT_TOKENS` (`:80`) and `DARK_TOKENS` (`:1086`) entries now
  `" 2147480000"`.
- `front-ui/theme/generated/tokens-{light,dark}.css:74`, `front-ui/fixtures/theme-{light,dark}.css:77`
  (the byte-equality fixtures), `front-app/assets/tokens-{light,dark}.css:74` — all `--t-last-layer-z-index:
  2147480000;`. The generated sheets were regenerated with
  `cargo run -j 1 -q -p nudge-front-ui --bin gen-tokens` (`GEN_RC=0`; the tables carry 1003 light and 1028 dark
  entries), not hand-edited.
- `front-ui/src/tokens/tests.rs` — `the_last_layer_token_matches_the_value_the_reference_serves` asserts the
  token per scheme in the table AND that each served asset sheet carries the new declaration exactly once AND
  that it no longer carries the ceiling. Three requirements, no ordering assumption.

`flip-last-layer-token.sh` proves the pin bites on both of its independent arms
(`CARGO_TARGET_DIR=/tmp/nudge-target-front-ui`, `-j 1`):

```
TIP=aa8b0ceb  2026-12-05T19:10:06Z
baseline rc=0  running=2 results=2 census=176 failed=0
   test result: ok. 174 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
asset_ceiling_now=1                    (flip1: the served asset sheet back to 2147483647)
flip1 rc=101 running=1 results=1 census=2 failed=1
   test tokens::tests::the_last_layer_token_matches_the_value_the_reference_serves ... FAILED
   test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 173 filtered out
RESTORE1_BYTE_IDENTICAL=1
table_ceiling_now=1                    (flip2: the LIGHT table entry only, value flip)
flip2 rc=101 running=1 results=1 census=2 failed=1
   test tokens::tests::the_last_layer_token_matches_the_value_the_reference_serves ... FAILED
   test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 173 filtered out
RESTORE2_BYTE_IDENTICAL=1
restored rc=0 running=2 results=2 census=176 failed=0
   test result: ok. 174 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`173 filtered out` on both flipped legs is the census stamp: the binary still contains the same 174 tests, so
each red can only be the named pin. flip1 reddens the sheet arm, flip2 the table arm, and because the asset was
restored before flip2 that red cannot have come from the file.

The first attempt at this driver was stopped between flip1 and its restore. The flipped asset then read as
**clean** in `git status`, because the flipped value *is* HEAD's value — a flip can hide inside the baseline.
The driver now traps `INT`/`TERM` and restores both files, and the post-fix values are re-stamped by the
measurement rather than by `git status`.

Gate legs on the same tree (`-j 1`, lane target dir): `cargo fmt --all --check` `FMT_RC=0`;
`cargo clippy -p nudge-front-ui --all-targets -- -D warnings` `CLIPPY_UI_RC=0`;
`cargo clippy -p nudge-front-app --all-targets -- -D warnings` `CLIPPY_APP_RC=0`;
`cargo test -p nudge-front-ui` 174 passed / 0 failed; `cargo test -p nudge-front-app --bins` 541 passed /
0 failed / 1 ignored.

**Post-fix, measured on the served page rather than in the tree.** `sh rust/tools/build-frontend.sh` succeeded
and the token sheets changed hash: `tokens-light-0ab56bd2c4605c93.css` → `tokens-light-b12147e953177bfe.css`,
`tokens-dark-181bf8dd5d6dcb26.css` → `tokens-dark-6e61fe0023f7bf69.css`, each carrying
`--t-last-layer-z-index: 2147480000`. `run-recount-cc11.sh` with `SKIP_REFERENCE=1` (the reference token ships
in a static bundle, so its half stays the 17:47 capture; and two browser sessions at once is what the OOM
killer took the earlier round down on) re-ran the port leg at 19:16:23Z:

| side | live `:root` `--t-last-layer-z-index` | focusables | `[tabindex]` | `tabindex=-1` | drag hits | grips |
| --- | --- | --- | --- | --- | --- | --- |
| port, pre-fix bundle | 2147483647 | 71 | 49 | 30 | 11 | 8 |
| port, post-fix bundle | **2147480000** | 71 | 49 | 30 | 11 | 8 |
| reference | 2147480000 | 52 | 47 | 3 | 12 | 8 |

The token row therefore closes on the value the reference serves, and the DOM columns prove the change moved
nothing else: the same counts on the same bundle shape, only the token differs. After the rebuild the only
`2147483647` left anywhere in `dist/*.css` is the single `.record-column-drag-clone` rule.

**What CC-12 closes and what it does not.** The token row closes two-sided. Still open, with this round's
numbers: the `.cell-drag` class hook (3 port / 0 reference) and the inert `gater-for-drag-select` wrapper
(0 / 1) as CC-11 residue; `draggableAttr` 0 port / 2 reference — and those two reference nodes are both
`navigation-drawer-item  ssah544`, so that is **nav-drawer reordering**, not the table (the reference's column
handles carry no `draggable` attribute either); the port's eagerly-mounted
menu DOM behind `focusables 71 / 52`, `negativeTabindex 30 / 3`, `zeroTabindex 19 / 44`; and a new sub-row this
measurement created — the port's `.record-column-drag-clone` at the int32 ceiling has **no measured reference
counterpart** (the reference's only ceiling is its datepicker portal), so the clone's stack level is an
unverified port choice rather than parity.
## 2026-12-06 — CC-4..CC-9 re-measured two-sided on the current tip (front-ui lane)

The six rows came from the coverage census, where each was stated as one scalar captured on one side
("port title empty", "reference has no Add New button", "port caret `rgb(0,0,0)`"). Four of those six
scalars do not reproduce on the current bundle. Everything below is one instrument run serially against
both surfaces (`sh parity/frontui/cc4-9/probe-semantic-legs.sh`, log `/tmp/fui-sem.log`), with a direct selector per measurement and
no string truncation in the artifact — the truncation is only in the printed summary.

### Instruments and captures

| instrument | what it reads | artifacts |
| --- | --- | --- |
| `parity/frontui/cc4-9/probe-semantics.mjs` | one browser session per side: `/objects/people` toolbar census, three named clicks each from a fresh load (before/after body census + URL + hit node), Cmd+K menu (input attributes, ancestor levels, candidate roots incl. the menu `aside`), then `/settings/communications`, `/settings/profile`, `/home` | `cc4-9/sem1-{port,reference}.json` = pre-fix bundle (20:20:34Z / 20:21:44Z), `cc4-9/sem2-{port,reference}.json` = intermediate (the **port half of this pair is void**, expired token — see "Measurement integrity"), `cc4-9/sem-{port,reference}.json` = the final post-fix pair used for every "after" number below (20:46:02Z / 20:47:13Z) |
| `parity/frontui/cc4-9/probe-pair.mjs` → `paird-*.json` | the create-affordance text/class census on `/objects/people` | `cc4-9/paird-port.json`, `cc4-9/paird-reference.json` |
| `parity/frontui/cc4-9/perm-flags-compare.py` | the reference account's `permissionFlags` vs the port fixture, which is what CC-9 actually turned on | `cc4-9/perm-flags-compare.py` |
| `parity/frontui/cc4-9/score-semantics.py` | prints the same named fields from both artifacts side by side | `/tmp/fui-cc49-score1.txt` |
| `parity/frontui/cc4-9/flip-cc4-9-pins.py` | one-requirement flip per pin (13 legs), with a `recompiled=` stamp so a cached binary cannot fake a verdict | `/tmp/fui-flips.log`, `/tmp/fui-flips2.log`, per-leg logs under `/tmp/fui-flip-out`, `/tmp/fui-flip2-out` |

Base legs for all eight pins: green, one `test result: ok. 1 passed; 0 failed` line each
(`flip-cc4-9-pins.py`, `BASE_LEGS_DONE|non_green=0`). After the CC-4 section-role change the whole native
front-app suite was replayed on the same tree — `test result: ok. 546 passed; 0 failed; 1 ignored` — and
the lane's code gate re-run gives `cargo fmt --all --check` `FMT_RC=0 files=0`,
`cargo clippy -j 1 -p nudge-front-app --all-targets -- -D warnings` `CLIPPY_RC=0 errs=0 warns=0`,
`sh tools/build-frontend.sh` `TRUNK_RC=0` (bundle `nudge-front-app-5a918314cdcb0e31_bg.wasm`, replacing
`…f9432b600ef598ce…`), which is the bundle the final capture pair was taken against.

### Measurement integrity: one port leg is void, and it failed silently

The intermediate pair (`sem2-*`, 20:38Z) has a **reference half that is good and a port half that measures
nothing**. Every port selector in it reads `matches=0`, `elCount=250`, the view picker count renders `· 0`,
and the menu subtree carries a `div.record-error[role=alert]` — yet `node probe-semantics.mjs` exited `0`
and wrote a well-formed artifact. The cause was not the code and not the database: the port's parity token
is minted for about half an hour, and that leg ran 31 minutes after minting, so every record query came
back `{"errors":[{"message":"Token has expired.", … "code":"UNAUTHENTICATED"}]}` and the app rendered an
empty shell. Confirmed by reading the payload of `GET /rest/people?limit=1` with the same token, and
contradicted by nothing in the artifact's exit status.

`parity/frontui/cc4-9/probe-semantic-legs.sh` now refuses to open a browser until that same request returns
a row (`PREFLIGHT|port|rows=<n>`, abort rc 8), and the final pair was taken with `PREFLIGHT|port|rows=1`.
The row is intact throughout — workspace `24b38e00-7cb8-4c6b-95d8-59bb8f29bf98`, schema
`workspace_267ynv75amhlr15gh2jv3wqzc`, fixture person `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed`, which is the
same id the reference side opens. **No "before/after" number in this section comes from the void leg.**

### CC-4 — command-menu semantics: CLOSED, both deltas removed and re-measured rendered

The reference's search input carries
`aria-label class data-focus-ring data-testid data-variant id placeholder value`; the port carried
`aria-activedescendant aria-autocomplete aria-controls aria-label class data-testid placeholder type`.
The three combobox-relationship attributes are the divergence and none of them is in the reference, so
they were dropped in `command_menu.rs` rather than "aligned". Flip evidence: re-adding each one
individually turns `the_command_menu_carries_no_listbox_or_option_roles` red —
`f5-aria-autocomplete`, `f6-aria-controls`, `f7-aria-activedescendant` all `bite=yes rc=101`.

Two measured residuals came out of the first capture, and they are **not** the same row:

- The port wrapped each result section in `div.command-menu-section[role=group][aria-label=<section>]`,
  which puts four named group nodes into the accessibility tree. The post-fix capture added the `aside`
  root to the instrument and settled it from both sides: the reference's `aside.s1kdkk32` subtree
  (`sem2-reference.json`, n=113) exposes `{"button": 7, "div": 34, "input": 1, "path": 21, "span": 41,
  "svg": 9}` — **no group role at all**; its ten aria children are 6 plain result buttons
  (`button._root_fylp5_2[aria-disabled=false]`), the close button, the search input, the resize separator
  and the `div[role=button]` filter trigger. So the group roles were dropped (`command_menu.rs`), the
  section label stays visible text, and the pin gained a fifth arm
  (`!source.contains("command-menu-section\" role=\"group\"")`) which leg
  `g5-section-group-role-back` turns red.
  The reference's per-button `aria-disabled=false` was **not** copied over: absent and `false` are the
  same state to AT, so adding it would chase the capture without changing the tree. Recorded as measured,
  not actioned.
- The record-index toolbar, not the menu, is where the port invents a menu widget: `34`
  `menu`/`menuitem`/`menuitemradio` role nodes under `div.t-menu-root` (owners
  `div.record-index-toolbar-actions`, `div.view-picker`), against **zero** in the reference, whose toolbar
  triggers are `div[role=button]` + `aria-haspopup=true` + `aria-controls=view-picker-people-…`. Filed as
  its own row (`CC-26`) because closing CC-4 must not silently claim the toolbar. The same trigger-shape
  class recurs inside the menu: the port's filter trigger is
  `button.command-menu-filter[aria-haspopup=dialog][aria-label="Filter by object type"]` where the
  reference has an **unnamed** `div[role=button][aria-haspopup=dialog][aria-expanded=false]`, so CC-26
  covers both sites.

Deliberately **not** touched: `command-menu.rs:1142` keeps `div.command-menu-filter-section[role=group]`.
It lives inside the filter dialog, which this instrument never opens on either side, so there is no
two-sided capture behind a change there — it belongs to CC-26's dialog family, not to this row.

Rendered confirmation on the rebuilt bundle (`sem-port.json` 20:46:02Z vs `sem-reference.json` 20:47:13Z,
one instrument run, both halves behind the new preflight):

| measure | port pre-fix (`sem1-port.json`) | port post-fix (`sem-port.json`) | reference (`sem-reference.json`) |
| --- | --- | --- | --- |
| `role=group` nodes inside the menu subtree | 4 (`Results`, `Create`, `Objects`, `Workspace`) | **0** | **0** |
| search input attribute set | `aria-activedescendant aria-autocomplete aria-controls aria-label class data-testid placeholder type` | `aria-label class data-testid placeholder type` | `aria-label class data-focus-ring data-testid data-variant id placeholder value` |
| aria-named nodes under the menu `aside` | 8 | 4 | 10 |

That last row is now fully accounted instead of "unexplained". The port's four are
`input[aria-label=Search]`, `button.command-menu-filter[aria-haspopup=dialog][aria-label="Filter by object
type"]`, `button.command-menu-close[aria-label="Close side panel"]` and `span.t-avatar-fallback[aria-hidden]`.
The reference's ten are its input (with `data-focus-ring=false`), its close button, two `aria-hidden` spans
and **six result buttons whose only aria attribute is `aria-disabled=false`** — the default state, so the
count gap is inert and was left alone on purpose. What really differs is the trigger element type (filed as
CC-26) and the design-system attributes on the input (`data-focus-ring`, `data-variant`, `id`, `value`),
none of which expresses an accessibility relationship. `aria-activedescendant` and `aria-autocomplete` are
0 hits in the shipped wasm, so no stale bundle can re-introduce them.

### CC-5 — record surface: the panel protocol matches, the *trigger* does not

| click on `/objects/people` | port pre-fix (`sem1-port.json`) | **port post-fix (`sem-port.json`)** | reference (`sem-reference.json`) |
| --- | --- | --- | --- |
| `.record-table-cell-display[0]` (name cell) | url `…/objects/people?panel=%2Fobject%2Fperson%2Fbc41a498-…`, els `658→782`, dialogs `0→1` | **same url `?panel=%2Fobject%2Fperson%2Fbc41a498-…`, els `658→782`, dialogs `0→1`** | **identical encoding**: url `…/objects?panel=%2Fobject%2Fperson%2Fbc41a498-…`, els `1667→1732`, dialogs `0→0` |
| `[data-testid^="row-id-"][0]` (row centre) | same panel url, els `+124`, dialogs `0→1` | **url unchanged `/objects/people`, `panel=no`, els `658→658`, dialogs `0→0`** | url unchanged, els `+54`, dialogs `0→0`, `recordAria=[]` |
| `[data-testid="editable-cell-display-mode"][2]` | same panel url, els `+124`, dialogs `0→1` | **url unchanged, `panel=no`, els `658→658`, dialogs `0→0`** | url unchanged, els `+0`, nothing mounted |

Post-fix the port opens the record from the name cell only, which is exactly the reference's behaviour; the
two non-name legs went from `dialogs 0→1` + a panel URL to **no URL change and nothing mounted** on the
same selector. The remaining differences in those rows are shape, not behaviour: the reference mounts `+54`
nodes on a row-centre click (hover/menu DOM) and its hit node is `div.sx4wx53` where the port hits
`div.record-table-cell-inner`; and `recordAria` after the click still lists
`Select record bc41a498-…` on the port and `[]` on the reference, which is CC-27's label surface.

So the URL protocol is already byte-identical and was never the divergence — the port opened the record
from **any** cell. Fixed by removing the activation from the row's click handler
(`record_index.rs:2548`); keyboard activation still runs through `on_activate.run(keyboard_show_path…)`
because the reference's row is reachable by keyboard too. Pin
`a_row_click_does_not_open_the_record_panel` slices the row builder and asserts three separate
requirements — no activation in the click, the drag-suppression read still present, keyboard activation
still wired — and each flips red on its own (`g2`, `g3`, `g4` all `bite=yes rc=101`).

The second half of the row is real and stays open: the port's record surface is
`aside[role=dialog][aria-modal=true][aria-label="Record details"]` (`dialogs=1`) where the reference
renders `dialogs=0` and only three labels (`Resize side panel`, `Expand record`, `Close side panel`).
That is a semantics change to the panel component, not to the trigger, so it is filed as `CC-27`.

Third: the reference's name cell is a real anchor —
`<a href="/object/person/<id>?viewId=<uuid>" class="_chip_i928o_1">` — and the port renders
`div.record-table-cell-inner` with a click handler and no anchor at all. Filed as `CC-28` because
"make the name a link" changes routing, focus order and the row's own click semantics.

### CC-6 — create-record affordance: premise refuted, behavioural half is a CEILING

The census said the reference has no Add-New affordance. It does, in the same place, at the same y:

- port `cc4-9/paird-port.json`: `button.record-table-add-new` "Add New" `y=154`,
  `div.record-table-add-new-cell` `y=154`, `span.record-table-add-new-label` `y=162` (4 text hits)
- reference `cc4-9/paird-reference.json`: `div.sr6iurn` / `div.s1q977n` "Add New" `y=154`,
  `span.s1heixcv` `y=162` (4 text hits)

Measured delta that survives: the port's affordance is a `<button>`; the reference's is a `div` chain
(no `button`, no `role`), and the reference's "Add column" is `div[role=button][aria-haspopup=dialog]`
where the port's is `span[role=img][aria-label="Add column"]`. What cannot be measured: what the
reference's Add New *does*, because clicking it persists an empty person row and `twenty-ref` is
read-only — the api-surface battery already wrote 4 people that way. **CC-6 = CEILING for the behaviour
half** (`cc4-9/` has no click-result artifact for the reference side, by design, not by omission), OPEN
for the element-type half.

### CC-7 — caret colour: premise refuted twice, row CLOSED

The census said port `rgb(0,0,0)` vs reference `color(display-p3 0.2 0.2 0.2)`. Those two numbers were
never the same element, and on the current bundle the reference's rule is simply *caret follows the
element's own text colour* — `caret == color` holds for every field on both sides:

| field | port | reference |
| --- | --- | --- |
| command-menu input | `color(display-p3 0.922 0.922 0.922)` == text | same value == text |
| `/settings/profile` text inputs | `color(display-p3 0.506 0.506 0.506)` == text | `0.506` == text |
| `/settings/profile` file input | — | `0.922` == text |
| switch checkboxes (both pages) | `rgb(255, 255, 255)` == text | `rgb(255, 255, 255)` == text |

The port now expresses that rule instead of a token: `input, textarea { caret-color: currentColor }`
(`front-app/assets/style.css:58`, was `var(--t-font-color-primary)`, which is why an input whose text
colour came from a different rule resolved a caret the reference never shows). CLOSED — no residual
number left to reconcile. The existing caret instrument is
`parity/frontui/caret/flip-caret.sh`; the stale `rgb(0,0,0)` expectation at
`2026-12-05-ledger-rows.md` is corrected below rather than deleted.

### CC-8 — document title: premise refuted, real divergence found and fixed

The port's `/home` title is not empty — it is `'People'`, the bare object label. The reference's rule,
measured on two different indexes, is `{view name} - {object plural}` with the collapse case
(`'All Probes' - 'Probes'` → shown in full, a view named exactly like the object → the bare label):
port `'People'` vs reference `'All Probes - Probes'`. `record_index_document_title`
(`record_index.rs:1780`) now implements that and the page pushes it
(`record_index.rs:4879`). Pin `the_record_index_title_names_the_view_and_the_object` asserts the four
contract cases plus the wiring — and the wiring arm is sliced to the `fn RecordIndexPage(` region,
because the first version of it grepped the whole file and could never go red: the needle appeared twice,
one of them inside the test's own `assert!` string (`f2` `bite=NO`), and after region-scoping the same
flip bites (`g1 bite=yes rc=101`).

Rendered: after the rebuild the port's `/home` document title is `'All People - People'`
(`sem-port.json`, `pages['/home'].body.documentTitle`), the reference's is `'All Probes - Probes'` —
same `{view} - {object}` rule, different default view data (CC-30). Before the fix the same field read
`'People'` (`sem1-port.json`).

Filed separately (`CC-29`): the port renders an `H1.settings-page-title` on every settings page and an
`H1` on the record index where the reference renders **no `h1` at all** on the same routes
(`/settings/profile`: port `['H1.settings-page-title Profile', …]` vs reference `h1=[]`, headings start
at `H2._heading_t1hsp_1 Picture`; `/home` → record index: port `['H1. People']` vs reference `[]`).
It is not a CC-8 sub-item because a heading element is a different contract than a document title, and
closing CC-8 must not imply the heading census matches.

### CC-9 — `/settings/communications`: CLOSED, and the census had the route wrong

Two claims were in the row. Both are wrong as stated, one in a way that mattered:

1. The reference does **not** serve this surface at `/settings/emails`. That path answers the reference's
   own not-found card. The route the reference actually serves is `/settings/communications`, which is
   what the port already had in its enum.
2. The port fell through to Profile not because the slug was unknown but because the section was gated
   behind `PermissionFlag::ConnectedAccounts`, which the reference account does **not** hold
   (`cc4-9/perm-flags-compare.py`: the reference's `currentUserWorkspace.permissionFlags` carries no
   `CONNECTED_ACCOUNTS` entry and every messaging client-config boolean is false on both surfaces).
   Upstream gates this section on nothing at all, so the gate is gone
   (`access_context.rs:311-316`) and the pin set now asserts the ungated shape: slug resolves,
   no-permission-payload still renders, a `DATA_MODEL`-only account still renders, and the nav's
   `Workspace` group carries the entry (`the_communication_section_needs_no_connected_accounts_flag`,
   `section_gating_keeps_profile_experience_communication_and_community_open`,
   `settings_nav_groups_render_in_reference_order`). Both flips bite: `f8-comm-flag`, `f9-comm-slug`
   `rc=101`.

Post-fix measurement (same selector, both sides, `sem-port.json` vs `sem-reference.json`): the port serves
the route and renders the reference's five sections **in the reference's order** —
`Channels, Sync, Blocklist, Tracking, Unsubscribe` on both sides. The title also matches as a *rule*, not
as a string: both sides fall back to their brand title on this route (`'Nudge'` vs `'Twenty'`) while both
set `'Profile - Settings'` on `/settings/profile`, which is the pair that proves the gate was the only
problem. Surviving deltas that are not this row: the page `h1` (port has one, reference has none → CC-29)
and `els 412` vs `1662` (the reference mounts its full settings shell plus its own DOM, so node count is
not the contract). The row closes: the fall-through is gone and the section list matches two-sided.

### Row operations

| row | census claim | measured this round | state |
| --- | --- | --- | --- |
| CC-4 | port emits listbox/option roles | roles were already gone; the live delta was three combobox attributes on the input, plus an unexplained `aria 8 vs 10` at the aside level | **CLOSED for menu semantics**: input attributes dropped and the section `role=group` removed, both re-measured rendered (`sem-port.json`: 0 combobox attrs, 0 group nodes, reference 0) and flip-proven (`f5`/`f6`/`f7`/`g5` `rc=101`); the aside-level `aria 8 vs 10` is now accounted (6 default-state `aria-disabled` buttons); toolbar menu roles split out to CC-26 |
| CC-5 | port opens an in-page dialog, reference navigates | the URL protocol is identical on both sides; the port opened from any cell; the reference's surface is not a dialog; the reference's name cell is an anchor | **CLOSED for the trigger → split**: row-centre and third-cell clicks no longer change the URL or mount a dialog (post-fix `els 658→658`, `dialogs 0→0`), flip-proven; panel semantics → CC-27; name anchor → CC-28 |
| CC-6 | reference has no Add-New affordance | both render 4 "Add New" nodes at y 154/162; port is a `<button>`, reference a `div` chain | **CEILING (behaviour) + OPEN (element type)** — clicking the reference's affordance writes a row to a read-only host |
| CC-7 | port caret `rgb(0,0,0)` vs reference `display-p3 0.2` | `caret == color` on every measured field on both sides; port rule was a token where the reference uses the element colour | **CLOSED** |
| CC-8 | port `/home` title empty | port title was `'People'`; reference rule is `{view} - {object}` with a collapse case | **CLOSED** (fixed, flip-proven); heading element delta → CC-29 |
| CC-9 | reference serves `/settings/emails`; port falls through | reference serves `/settings/communications`; port's fall-through was a permission gate the reference does not apply | **CLOSED** |

### New rows opened by this measurement

- **CC-26** — record-index toolbar menu roles: port emits 34 `menu`/`menuitem`/`menuitemradio` nodes under
  `div.t-menu-root` (`front-ui/src/components/menu.rs:424`, `:469`); the reference emits `div[role=button]`
  with `aria-haspopup=true` + `aria-controls`. Anchors `record_index.rs` toolbar, `view_picker`.
- **CC-27** — record surface semantics: port `aside[role=dialog][aria-modal=true][aria-label="Record
  details"]` (`side_panel.rs:704`, `:1058-1060`), `dialogs=1`; reference `dialogs=0`, labels
  `Resize side panel` / `Expand record` / `Close side panel` only.
- **CC-28** — record-name anchor: reference `<a href="/object/person/<id>?viewId=<uuid>">`; port has no
  anchor for a record anywhere in the index.
- **CC-29** — settings/index page heading structure: port renders `H1.settings-page-title` (and an `H1` on
  the record index) where the reference renders no `h1` on the same routes.
- **CC-30** — `/home` default view: the port resolves `/home` to `/objects/people`, the reference to
  `/objects/probes?viewId=a95ab180-…`. Recorded, not scored: the default view is workspace data, and the
  parity fixture's default differs from the reference workspace's, so a DOM-level fix here would be a
  fixture change dressed as parity.
<!-- END GENERATED ui-parity-diff -->
