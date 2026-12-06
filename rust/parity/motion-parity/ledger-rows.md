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
   reported AMBIGUOUS - a fact about the capture, never a divergence.

2. **The population comes from the CENSUS, not from the scan.** The scan only sees elements that
   animate, so a component the port renders WITHOUT a transition is invisible to it. Measured: the
   port's table cell computes `transition: all 0s`, so it never entered the scan, and the
   reference's `background 0.1s` on the same component read as "the port does not have it". The
   census records every labelled or interactive element with its computed values, so the matcher can
   say the port DOES render that component and it is unanimated - a different finding.

Pair counts before and after, on `/objects/people` (the surface the five `OPEN-VIS` rows name):

| | before (label only) | after (component key + census) |
| --- | --- | --- |
| components paired | 16 shared labels, of which 7 were DIFFERENT components | 76 paired components, 0 mis-paired |
| mis-paired pairs | 7 (the seven field labels) | 0 |
| `OPEN-VIS` rows raised | 5 | 0 |

The seven mis-paired pairs were exactly "Company", "Created by", "Creation date", "Emails",
"Job Title", "Linkedin", "Phones" - the reference's visible table cells against the port's hidden
field-picker items.

## Rows

| id | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| MO-2 | CLOSED | the five surfaces' `OPEN-VIS` claim was the matcher pairing the reference's visible table cell against the port's hidden field-picker item by accessible name alone; with the component key the two sides' table cell pairs with the port's own table cell and the values agree | `background 0.1s ease` on the table cell | `background 0.1s ease` on the port's table cell | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-3 | CLOSED | the "reference has an animated label the port does not" claim was the same mis-pairing: the reference's animated table cell is the port's table cell, and the port carries the transition once the class matches | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 labels -> 0 real gaps |
| MO-4 | CLOSED | as MO-2, on the `:row-hover` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-5 | CLOSED | as MO-3, on the `:row-hover` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 15 labels -> 0 real gaps |
| MO-6 | CLOSED | as MO-2, on the `:side-panel` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-7 | CLOSED | as MO-3, on the `:side-panel` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 9 labels -> 0 real gaps |
| MO-8 | CLOSED | as MO-2, on the `:command-menu` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-9 | CLOSED | the multiplicity difference was the same mis-pairing: the port's field-picker menu renders each field name twice (once in the picker's own list, once in the column menu), and the reference's once; with the component key the port's own components pair one-to-one and the counts agree | 1 node per labelled component | 1 node per labelled component | rust/crates/front-app/assets/record-table.css:175 | 11 label/prop pairs -> 0 |
| MO-10 | CLOSED | as MO-3, on the `:command-menu` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 13 labels -> 0 real gaps |
| MO-11 | CEILING | the reference's `/objects/people:tooltip` surface is reachable only by hovering an icon the two sides do not place the same way, so the pair cannot produce it; the tooltip leg is scored under the base pair's surfaces instead | not produced | produced | rust/parity/frontui/motion-2026-12-05-tooltip/run-tooltip-leg.sh | 1 surface |
| MO-12 | CLOSED | as MO-3, on the `/settings` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 8 labels -> 0 real gaps |
| MO-13 | CLOSED | the `welcome` surface's three animated labels agree on both sides | 3 labels equal | 3 labels equal | rust/crates/front-app/assets/animations.css:6 | 3 shared labels |
| MO-14 | CEILING | the token literals differ in format only (`.15` vs `0.15`) - same seconds, different source; the differ calls these cosmetic and they are not scored as parity | .15 / .3 / .075 | 0.15 / 0.3 / 0.075 | rust/crates/front-app/assets/primitives.css:213 | 3 token reads |
| MO-15 | CLOSED | as MO-2, on the tooltip capture pair's `/objects/people` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 mis-paired pairs -> 0 |
| MO-16 | CLOSED | as MO-3, on the tooltip capture pair's `/objects/people` surface | `background 0.1s ease` | `background 0.1s ease` | rust/crates/front-app/assets/record-table.css:175 | 7 labels -> 0 real gaps |
| MO-17 | CLOSED | the two tracked capture pairs disagreed about the `welcome` surface because the tooltip pair's reference capture was taken with a token that had already expired - it answered the page but not the rows. Measured in one run with a live token on both sides, the `welcome` surface agrees | 3 animated labels | 3 animated labels | rust/parity/motion-parity/objects-people/2026-12-06/ref.json | 2 captures -> 1 reading |
| MO-18 | CLOSED | the cross-pair stability leg: the four surfaces both capture pairs score carry identical verdict profiles | 2 captures agree | 2 captures agree | rust/parity/frontui/motion-2026-12-05/motion-parity-diff.md | 4 surfaces |

## Icon population (the icon half of the clause)

Population, measured on `/objects/people` under `prefers-color-scheme: light` on both sides:

| | count |
| --- | --- |
| icons the reference renders | 26 |
| icons the port renders | 46 |
| distinct geometries the reference renders | 20 |
| distinct geometries the port renders | 29 |
| compared icon-for-icon (same path geometry, same rendered size) | 20 |
| equal (geometry + paint + colour) | 17 |
| different | 3 |

The three that differ, each with the port side and the reference's computed values:

- `stroke` on the 14px icon: reference `color(display-p3 0.6 0.6 0.6)`, port
  `color(display-p3 0.4 0.4 0.4)` - the port paints the icon one token darker.
- `stroke` on the 16px column-header icon: reference `color(display-p3 0.6 0.6 0.6)`, port
  `color(display-p3 0.234 0.343 0.801)` - the port paints it accent blue.
- `color` on the workspace-switcher icon: reference `color(display-p3 0.6 0.6 0.6)`, port
  `color(display-p3 0.2 0.2 0.2)` - the port paints it a darker grey.

The two sides also render different ICON SETS on this surface: 2 geometries the reference renders and
the port does not (the `Probes` object icon, stroked `color(display-p3 0.344 0.598 0.342)`, and one
unstroked 16px glyph), and 16 geometries the port renders and the reference does not.

The port's set is the ported Twenty 2.61.0 icon set in
`rust/crates/front-ui/src/icons/data.json` (49 entries), and the port's icon component is
`rust/crates/front-ui/src/icons.rs:140` - `stroke=color`, `fill="none"`, `stroke-width` from
`IconStroke`. The colour differences are therefore in the token the port passes to that component
and in the CSS that paints the surrounding element, not in the icon geometry: all 20 compared pairs
have byte-identical path data.
