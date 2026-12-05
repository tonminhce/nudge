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

## Splice table

One row per family. The `reference` and `port` cells state what each side actually renders; the
per-family evidence (which artifact leg produced it, and what was probed) is under **Family notes**
so a splicer can take just the table.

| surface | kind | family | reference | port | port file:line |
| --- | --- | --- | --- | --- | --- |
| front-app/auth | attribute | input-value-reflection | `attributes.value` carries the typed email on the controlled input | `attributes.value` is the empty string written at mount (property bound, attribute not updated) | `rust/crates/front-app/src/auth.rs:219` |
| front-app/auth | attribute | submit-disabled-attribute | submit carries `data-disabled=""` while the form is incomplete | attribute absent; the disabled state is carried by the DOM property only | `rust/crates/front-app/src/auth.rs:276` |
| front-app/auth | style | step-focus-transfer | the email input reads the neutral border `1px solid color(display-p3 0.922 0.922 0.922)` after the step advances | the same input still reads the brand focus border `1px solid color(display-p3 0.276 0.384 0.837)` | `rust/crates/front-app/src/auth.rs:184` |
| front-app/toast | style+geometry | countdown-width-subpixel | countdown `style.width: 221.172px` (`rect.width` 221.171875, `right` 86.828125) | `style.width: 222px` (`rect.width` 222, `right` 86) on identical viewport/item/content/toast/progress boxes | `rust/crates/front-app/assets/style.css:163` |
| front-app/record-index | structure+text | header-cell-menu-mount | a closed field header holds two children (label, trailing handle) and no menu element; the container text carries no menu labels | the menu element is always mounted, so each cell holds one more child than the reference and its item labels leak into the cell and container text legs | `rust/crates/front-app/src/record_index.rs:1647` |
| front-app/record-index | geometry | add-column-icon-size | add-column icon svg 16x16 at x 1529 | svg box collapses to width 0 at x 1537 although the element carries the same `width="16" height="16"` attributes | `rust/crates/front-app/src/record_index.rs:2043` |
| front-app/record-index | attribute | row-test-hooks | row carries no such attributes | row carries `data-record-id`, `data-row-index`, `tabindex="0"` | `rust/crates/front-app/src/record_index.rs:2460` |
| front-app/record-index | style | row-positioning | `position: relative`, insets `0px` | `position: absolute`, insets `0px 8px 32px 0px` | `rust/crates/front-app/assets/style.css:343` |
| front-app/record-index | style | container-min-width | `min-width: auto` (reaches 1340px through column widths) | `min-width: 1340px` from `--record-min-width` | `rust/crates/front-app/assets/style.css:336` |
| front-app/record-index | text | container-runtime-style-text | `container.text` includes the CSS text of a `<style>` element the reference injects inside the table container (`[id="record-table-people-..."] div.record-table-column-field-0 { width: ... }`) | no style element inside the container, so the text legs cannot line up | `rust/crates/front-app/src/record_index.rs:5165` |
| front-app/record-index | data-fixture | created-by-cell-value | created-by cell reads "-" | created-by cell reads "SSystem" (avatar fallback glyph plus the creator label) | `rust/crates/front-app/src/record_index.rs:1737` |

## Family notes

- **input-value-reflection** — a mechanism gap with no visual difference: React writes the value
  attribute on its controlled input where Leptos binds the property, and `auth.rs:219` ships `value=""`
  plus `bind:value`, so the attribute keeps the mount-time empty string. Aligning it means fighting the
  framework, so it stays filed rather than fixed.
- **submit-disabled-attribute** — unlike the value leg this one is alignable at the call site: the
  reference marks the incomplete submit on the element with `data-disabled`, the port drives the same
  state through the `disabled` property (`auth.rs:276`) so nothing lands in `attributes`. A data
  attribute costs nothing and changes no behaviour, so this is a fix candidate rather than a permanent
  deviation; it stays as a row until a capture shows it gone.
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
- **header-cell-menu-mount** — `77223a34` mounts the menu behind the open signal, which is what the
  read-only outerHTML probe of the reference shows (a closed field cell has no menu element). The row
  above describes the capture taken before that commit; the confirming capture decides whether it
  drops out. The menu items are now derived in the cell body (`record_index.rs:1591`) because the
  `Show` children closure cannot own a moved field. Mechanism note for whoever reads this next: the
  design-system `Menu` root is never unmounted, it is `hidden` while its own `mounted` signal is false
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
- **created-by-cell-value** — belongs to the fixture owner (`rust/tools/seed-parity-fixture.py`): the
  seeded person carried a created-by actor on the port and none on the reference. Batch BA (`d4dcf37d`)
  changed that seed to the reference's shape (`createdByName = ''` with an `on conflict do update`), so
  this row is expected to close on the merged tree; it stays listed until the post-merge capture shows
  what the port's cell actually reads (an empty creator may render as nothing rather than the
  reference's "-").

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
- `welcome`, `signin` and `welcome-common` measured equal on that capture, so the auth card centring,
  the workspace identity seed and the auth flow copy rows that were open in earlier captures are
  closed: `80d2219b` sizes `body:has(.auth-layout) > #root` (`style.css:227`) and normalizes the
  served workspace displayName.
- One earlier capture leg died when the coordinator's gate needed RAM: `trunk build` was SIGTERM'd at
  33% free, and the instrument refused to score it (`DIST_STILL_STALE=1`, rc 3, "Not a code verdict")
  rather than measure a stale bundle. Environment event, not a verdict.
- No leg counts appear in this file. They were measured on a tree behind `origin/main`, and the
  stale part is the backend the port serves. Per-coordinator quarantine: counts stay out until the
  merge lands and the instrument re-runs on the merged tree.
- What the pending merge does and does not change for these rows: `git diff <merge-base>..origin/main`
  over `rust/crates/front-app`, `rust/crates/front-ui`, `rust/crates/front-core`,
  `measure-ui-parity.sh`, `ui-parity-scenarios.mjs`, `ui-parity-harness.mjs` and `ui-parity-cdp.mjs`
  is empty, so the bundle these legs were captured from is the frontend `origin/main` ships. The 49
  commits behind are backend and fixture only: they change what the served metadata answers, not the
  markup or CSS the differ measured.
- `twenty-ref` was only ever read: page loads and sign-in, no mutation, no write to `twenty_ref`.

## Next block (ordered, contracts proven where stated)

1. Re-measure after merging `origin/main`: the menu-mount commit (`77223a34`) should remove the
   header-cell child-index and menu-text legs from the `objects` scenario. State the expected delta
   before running.
2. Live-probe the reference's password step `document.activeElement`, then move focus with the
   `auth.rs:184` idiom so `step-focus-transfer` closes on evidence rather than on a border colour.
   Add a `:focus` selector leg to the `password` scenario so the instrument reports the focused node
   instead of inferring it from its border.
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
