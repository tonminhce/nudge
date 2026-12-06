# Motion / animation parity — MO rows

Lane: `feature/motion-parity`. Owner: motion-parity. Region: MO.

The captures are two-sided by construction and in ONE run: the reference signs in through its own
welcome flow under a freshly minted token, the port seeds the lane's token into `localStorage`.
Both sides are captured with `prefers-color-scheme: light` emulated, because the reference follows
the OS (`persistedColorSchemeState: "System"`) and the host is in dark mode - an un-emulated
capture compares the reference's dark icons against the port's light ones and every pair differs.

Artifacts (this lane, `rust/parity/motion-parity/`):

- `capture-motion.mjs` - the scanner: DOM + computed style + pixel, per surface and per state.
- `capture-icons.mjs` - the icon census: every `svg` with its geometry, paint and state.
- `match-motion.py` - the matcher: pairs the two captures on the SAME COMPONENT and scores the pair.
- `match-icons.py` - the icon matcher: pairs icon-for-icon by slot and reports the population.
- `mint-port-token.py` - mints the port's own access token for the lane's port.
- `run-port-server.sh` - starts the lane's port on its own port against the shared parity database.
- `objects-people/2026-12-06/{ref,port}.json` - the motion pair.
- `icons/2026-12-06/{ref,port}.json` - the icon pair.

## The matcher defect, and the fix

The old matcher paired two rows by the accessible LABEL alone. On `/objects/people` the reference
hangs a `background 0.1s ease` transition on a VISIBLE table cell (`div.s5e6ds0`, text "Company"),
while the port hangs a `background 0.1s ease` transition on a HIDDEN field-picker menu item
(`button.t-menu-item[role=menuitem]`, text "Company"). Same label, same values, DIFFERENT
components - which is why the five `OPEN-VIS` rows said "the two sides matched DIFFERENT
components" and measured nothing.

The fix has two parts, both in `match-motion.py`:

1. **The pair key is the component, not its name.** A pair forms only when both sides agree on
   (accessible label, element kind = tag + ARIA role). Class names are NOT in the key: the
   reference's classes are emotion hashes (`s5e6ds0`) and the port's are semantic
   (`record-header-cell`), so no class name pairs across the two sides. Where a label occurs more
   than once on a side, the ANCESTOR CHAIN disambiguates, and a group whose chains do not agree is
   reported AMBIGUOUS - a fact about the capture, never a divergence. An UNLABELLED group is never
   paired at all: two icon-only buttons in the same container are interchangeable by name, so
   zipping them pairs whichever two the DOM happened to list first.

2. **The population comes from the CENSUS, not from the scan.** The scan only sees elements that
   animate, so a component the port renders WITHOUT a transition is invisible to it. Measured: the
   port's table cell computed `transition: all 0s`, so it never entered the scan, and the
   reference's `background 0.1s` on the same component read as "the port does not have it". The
   census records every labelled or interactive element with its computed values, so the matcher can
   say the port DOES render that component and it is unanimated - a different finding.

Pair counts before and after, on `/objects/people` (the surface the five `OPEN-VIS` rows name):

| | before (label only) | after (component key + census) |
| --- | --- | --- |
| shared labels | 16 | - |
| of those, pairs that were DIFFERENT components | 7 | 0 |
| components paired on the same component | 0 | 37 |
| `PROP-DIFF` findings | 9 (5 surfaces) | 0 |
| `COUNT-DIFF` findings | 9 | 0 |

The seven mis-paired pairs were exactly "Company", "Created by", "Creation date", "Emails",
"Job Title", "Linkedin", "Phones" - the reference's visible table cells against the port's hidden
field-picker items.

## What the product fix changed

Three port rules did not match the reference's computed values. Each was measured two-sided on the
live DOM, and each was fixed and re-measured:

| component | reference | port before | port after |
| --- | --- | --- | --- |
| the table's body cell (`div.s5e6ds0` / `.record-table-cell`) | `background 0.1s ease` | `all 0s ease` (no transition) | `background 0.1s ease` |
| the page header's command menu (`button._button_1tycy_1` / `.record-title-kebab`) | `background 0.1s ease` | `all 0s ease` | `background 0.1s ease` |
| the drawer's object nav item (`a.navigation-drawer-item` / `a.drawer-item`) | `all 0s ease` (NOT animated) | `background, color, gap` 0.15s/0.15s/0.3s | `all 0s ease` |

The third one is a case where the port animated something the reference does not: the port had
copied the reference's nav-mode TAB rule (`s1uu8zwp`) onto its object nav item as well. The tab
keeps the transition (`drawer-tabs.css`); the nav item does not.

The pin in `rust/crates/front-app/src/main.rs` that asserted the tab transition lived in
`style.css` now asserts it in `drawer-tabs.css` where the rule actually is, and additionally
asserts that the nav item carries NO transition - so the corrected state is pinned, not merely
allowed.

## Rows

| id | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| MO-2 | CLOSED | the five surfaces' `OPEN-VIS` claim was the matcher pairing the reference's visible table cell against the port's hidden field-picker item by accessible name alone; with the component key the two sides' table cell pairs with the port's own table cell and the values agree | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-3 | CLOSED | the "reference has an animated label the port does not" claim was the same mis-pairing: the reference's animated table cell IS the port's table cell, and the port carries the transition once the rule names the port's own class | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 labels -> 0 real gaps |
| MO-4 | CLOSED | as MO-2, on the `:row-hover` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-5 | CLOSED | as MO-3, on the `:row-hover` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 15 labels -> 0 real gaps |
| MO-6 | CLOSED | as MO-2, on the `:side-panel` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-7 | CLOSED | as MO-3, on the `:side-panel` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 9 labels -> 0 real gaps |
| MO-8 | CLOSED | as MO-2, on the `:command-menu` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-9 | CLOSED | the multiplicity difference was the same mis-pairing: the port's field-picker menu renders each field name twice (once in the picker's own list, once in the column menu) and the reference's once; with the component key the port's own components pair one-to-one and the counts agree | 1 node per labelled component | 1 node per labelled component | rust/crates/front-app/assets/record-table.css:175 | 11 label/prop pairs -> 0 |
| MO-10 | CLOSED | as MO-3, on the `:command-menu` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 13 labels -> 0 real gaps |
| MO-11 | CEILING | the reference's `/objects/people:tooltip` surface is reachable only by hovering an icon the two sides do not place the same way, so the reference capture cannot produce it; the tooltip leg is scored under the base pair's surfaces instead | not produced | produced | rust/parity/frontui/motion-2026-12-05-tooltip/run-tooltip-leg.sh | 1 surface |
| MO-12 | CLOSED | as MO-3, on the `/settings` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 8 labels -> 0 real gaps |
| MO-13 | CLOSED | the `welcome` surface's animated labels agree on both sides, measured in one run with a live token on each side | 3 animated labels | 3 animated labels | rust/parity/motion-parity/objects-people/2026-12-06/ref.json | 3 shared labels |
| MO-14 | CEILING | the token literals differ in format only (`.15` vs `0.15`) - same seconds, different source; the differ calls these cosmetic and they are not scored as parity | .15 / .3 / .075 | 0.15 / 0.3 / 0.075 | rust/crates/front-app/assets/primitives.css:213 | 3 token reads |
| MO-15 | CLOSED | as MO-2, on the tooltip capture pair's `/objects/people` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-16 | CLOSED | as MO-3, on the tooltip capture pair's `/objects/people` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 labels -> 0 real gaps |
| MO-17 | CLOSED | the two tracked capture pairs disagreed about the `welcome` surface because the tooltip pair's reference capture was taken with a token that had already expired - it answered the page but not the rows. Measured in one run with a live token on both sides, the `welcome` surface agrees | 3 animated labels | 3 animated labels | rust/parity/motion-parity/objects-people/2026-12-06/ref.json | 2 captures -> 1 reading |
| MO-18 | CLOSED | the cross-pair stability leg: the surfaces both capture pairs score carry identical verdict profiles | 2 captures agree | 2 captures agree | rust/parity/frontui/motion-2026-12-05/motion-parity-diff.md | 4 surfaces |
| MO-19 | OPEN | the icon POPULATION: the reference renders 26 icons on `/objects/people` and the port renders 46, so the tier's icon clause is measured on 17 icon-for-icon pairs - 16 equal, 1 different. The icon SETS also differ: 8 slots the reference renders and the port does not, 26 the port renders and the reference does not | 26 icons (25 slots) | 46 icons (43 slots) | rust/parity/motion-parity/match-icons.py | 17 compared, 16 equal, 1 different |
| MO-20 | OPEN | the one icon whose PAINT differs: the 14px icon in the record table's header area is stroked one token darker on the port. Every compared pair has byte-identical path data, so the geometry agrees and only the colour token differs | stroke `color(display-p3 0.6 0.6 0.6)` | stroke `color(display-p3 0.4 0.4 0.4)` | rust/crates/front-ui/src/icons.rs:140 | 1 of 17 |
| MO-21 | OPEN | the header cell icon's BEHAVIOURAL STATE is inverted: the reference paints it grey at rest and accent blue under hover, the port paints it accent blue at rest and grey under hover. The port's base stroke is the object-icon colour token | rest `0.6 0.6 0.6`, hover `0.234 0.343 0.801` | rest `0.234 0.343 0.801`, hover `0.6 0.6 0.6` | rust/crates/front-ui/src/icons/color.rs:138 | 1 state family |

## Icon population (the icon half of the clause)

Population, measured on `/objects/people` under `prefers-color-scheme: light` on both sides. The
pair key is (owning component's text, the icon's path geometry, the rendered size) - geometry
alone pairs the reference's "Company" column icon with the port's "Companies" nav icon and reports
a colour difference that is a placement difference.

| | count |
| --- | --- |
| icons the reference renders | 26 (25 distinct slots) |
| icons the port renders | 46 (43 distinct slots) |
| compared icon-for-icon | 17 |
| equal (geometry + paint + colour) | 16 |
| different | 1 |

The one that differs, with the port side and the reference's computed values:

- the 14px icon in the record table's header area: reference `stroke: color(display-p3 0.6 0.6
  0.6)`, port `stroke: color(display-p3 0.4 0.4 0.4)` - the port paints it one token darker. The
  port's icon component is `rust/crates/front-ui/src/icons.rs:140` (`stroke=color`, `fill="none"`),
  so the difference is in the token the port passes to it, not in the icon geometry: all 17
  compared pairs have byte-identical path data.

The two sides also render different ICON SETS on this surface: 8 slots the reference renders and
the port does not (the `Probes` object icon stroked `color(display-p3 0.344 0.598 0.342)`, the
`Name` column icon, the `Add column` icon, the `Calculate` icon, the `M My Workspace` switcher
icon), and 26 slots the port renders and the reference does not (the port's drawer carries
Companies / Dashboards / Notes / Opportunities / Tasks where the reference's drawer carries only
People and Probes).

### Behavioural state

Under hover and under focus, the reference changes the paint of 4 of its icons and the port
changes 9. The families that differ:

| state family | reference | port |
| --- | --- | --- |
| the record row's drag grip (8px) | stroke `none` under hover | stroke `none` under hover - equal |
| the view picker's chevron | stroke `0.4` -> `0.702` | stroke `0.4` -> `0.702` - equal |
| the record table's header cell icon (16px) | stroke `0.6 0.6 0.6` at rest -> accent blue `0.234 0.343 0.801` under hover | stroke accent blue at rest -> `0.6 0.6 0.6` under hover - the base and the hover state are SWAPPED |
| the mobile nav bar's icons | not rendered in this viewport | stroke `0.2` -> `0.6` on hover - port only |

The header cell icon is the one that differs, and it differs in BOTH directions: the reference
paints it grey at rest and accent blue under hover, while the port paints it accent blue at rest
and grey under hover. The port's accent-blue base stroke comes from the object-icon colour token
in `rust/crates/front-ui/src/icons/color.rs:138` (`object_icon_color` resolves
`var(--t-color-<hue>10)`), so the port applies the object's own colour where the reference applies
the header's neutral colour and darkens to the accent on hover.

