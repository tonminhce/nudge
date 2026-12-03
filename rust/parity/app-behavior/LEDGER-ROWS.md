# Ledger rows for the app-behavior re-capture (2026-12-03, lane #244, branch `feature/app-behavior-recapture`)

Splice target: `rust/UI_PARITY.md` on main, immediately after the section
`## Two-sided app-behavior captures, five scenarios (2026-12-03 ~07:15Z, branch feature/app-behavior-captures, artifacts on main via 758ed690)`.
The lane does not edit `UI_PARITY.md` while a batch chain is in flight: the gate chain appends its own
verdict block to that file and commits it, so a lane insert shifts the staged content.

Splice status: READY. The rows below come from one serialized pass on the merged instrument at
`tool=8e3c7de9` (four legs, `rc=0` each, `reps=5`, `end 08:55:33` in `/tmp/recap-master.log`). The four
causes that rejected the previous pass are recorded on main at `1f4d78d8` and are not restated here; this
file carries the scenario rows and the reject counts, plus the port anchors for what is still OPEN.

All six scenarios are now two-sided and route-proved: 120 reps, 0 off-set landings, `found=5/5` on every
leg of every side. Of them, three close as full pairs (modal, toast, and the side-panel's behavior), two
keep a stated ceiling (the reference's command-menu open latency and the reference's drag settle), and
focus has no timing path in this instrument at all.

## Instrument lineage

`git merge-tree --write-tree main feature/app-behavior-recapture` answers rc=1 with add/add conflicts on
both tools plus two `_recon/*.json` files, because this branch's base (`9be12a93`) predates batch O's
`758ed690`, which carried the captures lane's copies onto main. Per the ownership ruling the landing path
is main's file as base with only this lane's increments re-applied:

| file | main | branch tip before the merge | merged instrument |
| --- | --- | --- | --- |
| `rust/tools/capture-app-behavior-2.mjs` | 88,841 B | 99,738 B | main's body + the increments below |
| `rust/tools/capture-app-behavior-2-diff.mjs` | 30,462 B | 26,193 B | main's body + route columns (30 changed lines) |

Increments kept (the guard main's copy lacks, which is what `UI_PARITY.md` still lists as OPEN for #216):

- per-rep `landedUrl`, `landedRoute`, `urlBeforeTrigger`, `landedUrlAfterClose`;
- per-scenario `landedUrls`, `landedRoutes`, `landedPathnames`, `routesAtRest`, `routeOk`, `offRoute`;
- route-shape matching (`pathnameOf`, `shapeOf` collapses a UUID segment to `:id`, `expectedRoute`) and a
  `ROUTE_MISMATCH` report that sets `process.exitCode = 1`, so a rep that silently measured a redirected
  page is rejected by the instrument instead of being reported as `presentCount: 0`;
- `resolveOverlayFallback`: when the pinned selector misses, the overlay is resolved structurally (the
  portal root of the focused input, else `[role=dialog]`/`[role=listbox]`/panel classes) and the leg is
  labelled `capSource=fallback:<how>`. The reference's command palette is neither `position: fixed` nor
  `absolute`, so without this the command-menu leg reads as absent on that side;
- a command-menu chord is credited when it moves focus into a text field (`how=meta+k:focus-signal`);
- `capSources` and the landed-url columns in the differ output;
- the toast wait window raised from 9000 ms to 12000 ms, measured: the port's reset-link leg reached
  10,432 ms in one rep of the pre-merge pass, which the 9 s window would have scored as absent.

Increments dropped rather than merged, because main's copy already solves them better:

- `window.__Q.snapPre` — main carries an equivalent (it also snapshots `pos`/`h`) and its `tagNew` scores
  new-node and in-place-restyle candidates in one tiered pass (tiers 0-6), so the reference's dnd-kit
  restyle is detected without a second scan;
- `window.__Q.tagDelta`, `DRAG_CLASS_SCAN`, `syntheticDragStep` and the `dragTransport` label — dead code
  once main's tiered loop is the primary, and the `isNew`/`styleChanged`/`moved` fields main records per
  node are stronger provenance than a transport string;
- the per-rep unique reset-link address — main already builds the address inside `triggerToastPath`, so it
  is fresh on every rep there too; the `password-reset-email:{email}` bucket at three per fifteen minutes
  (`rust/crates/server/src/auth/account_tokens.rs:32-33`) is therefore not a variable on either instrument.

The two `_recon/*.json` conflicts resolve in main's favour: those captures are already merged and cited.

Four follow-up commits after that diagnosis, each named here so a row can be traced to the code that
produced it:

- `9e553a06` — the `waitDiag` probe serializes in-page like every other probe and `serialize`'s walk is
  null-guarded, so a selector-miss leg completes, records its landed URL, and reaches the structural
  fallback instead of dying mid-rep. Both legs of a pair record `capSource`, so a row resolved through the
  fallback stays distinguishable from one matched by the pinned selector.
- `5b7948aa` — the expectation is a per-scenario SET of legal shapes with a per-shape tally (`routes`,
  `landedShapeCounts`, `offRoute`) rather than one frozen route, so a legitimate deep link stays as
  evidence instead of costing the leg. `ROUTE_MISMATCH` prints `legal=… rejected=n/5` and only an off-set
  landing sets `process.exitCode = 1`. Same commit: `meta.recordMode` lifted from each side's own
  `openRecordIn` wire answer, plus a per-rep `behindList` (rows / grid /
  `[aria-roledescription="draggable"]` handles / `location.search`) for the `side-panel` leg — both sides
  answer `SIDE_PANEL` and the index stays mounted behind the panel on both.
- `b16635a2` — the cross-side handle count and the corrected differ wording, because `rows`/`grid` are
  port spellings that read 0 on the reference even at rest.

## Capture protocol for this pass

- One serialized pass, four legs (`port light`, `ref light`, `port dark`, `ref dark`), six scenarios,
  `reps=5`. Chain `/tmp/recap-chain.sh`, per-leg logs `/tmp/recap-<side>-<theme>.log`, master
  `/tmp/recap-master.log`; every leg header carries `tool=<sha>` so each number is traceable to the
  instrument that produced it.
- Before a leg starts the chain waits until `pgrep -f capture-app-behavior-2.mjs` returns nothing, then
  re-checks after a settle window. Two earlier passes were discarded under this rule: one contaminated by
  a sibling lane's chain and one by this lane's own overlapping `reps=5`/`reps=2` chains
  (pids 37872/47043/57456). Their artifacts are not evidence and are not cited.
- The port is served from the isolated database `nudge_ab_recapture` on 127.0.0.1:5444 behind
  `NODE_PORT=3081`, seeded by `rust/tools/seed-parity-fixture.py` in pinned-workspace mode
  (`74c40ba5-2023-4fa7-af13-10d237bcdbac`); the token is re-minted on the port origin immediately before
  each port leg. The reference at `:3001` is used read-only: its own legs log in through
  `/tmp/nudge-ref-creds.json`, no mutation is posted to it, and its database is never written. Measured on
  this pass: every scenario summary reports `non-read ops seen: ref=[] port=[]`, so no scenario committed a
  write on either side.
- A pair is concluded only when, on both sides, the landed shape is inside the scenario's legal set, the
  computed-style leg is non-empty, and the node count is greater than zero. Anything else is recorded
  `UNPROVEN` with the reason, never `PASS`. Off-set landings are counted per shape and reported as the
  reject count; this pass recorded zero of them.

## Verdict rows

`found` is reps where the overlay was resolved and serialized, out of 5, per theme. `rejects` is off-set
landings out of the 10 reps of that scenario on that side. Light numbers first, dark after `|`.

| scenario | ref found | port found | rejects ref/port | landed shapes ref vs port | verdict |
| --- | --- | --- | --- | --- | --- |
| command-menu | 5/5 \| 5/5 | 5/5 \| 5/5 | 0 \| 0 | `{"/objects/people":5}` both sides | two-sided AND route-proved for existence, route, close; node-level style leg OPEN |
| modal | 5/5 \| 5/5 | 5/5 \| 5/5 | 0 \| 0 | `{"/objects/people":5}` both sides | two-sided AND route-proved AND timed in both themes; label-box style row OPEN |
| side-panel | 5/5 \| 5/5 | 5/5 \| 5/5 | 0 \| 0 | ref `{"/objects/people":5}`, port `{"/objects/people/:id":5}` | behavior CLOSED as equivalent, URL encoding OPEN, focus-on-open OPEN |
| drag | 5/5 \| 5/5 | 5/5 \| 5/5 | 0 \| 0 | `{"/objects/people":5}` both sides | two-sided AND route-proved for the gesture; the reference's drop/settle leg is unmeasured |
| toast | 5/5 \| 5/5 | 5/5 \| 5/5 | 0 \| 0 | `{"/welcome":5}` both sides | two-sided AND route-proved AND timed, one paired node agrees on all 42 props |
| focus | 5/5 \| 5/5 | 5/5 \| 5/5 | 0 \| 0 | `{"/objects/people"}` both sides, 15 hops both sides | order and ring widths two-sided; **no timing path exists in this tool for this scenario** |

Total off-set landings across the pass: 0 of 120 reps (6 scenarios x 5 reps x 2 themes x 2 sides). No leg
was discarded, and the guard never fired.

### command-menu

- Route-proved on both sides on `/objects/people`. Port panel root `[1040,0 400x900]`, transition
  `transform / 0.3s / ease`, enter 300.9 / 317.3 ms, exit 308.1 / 312 ms, node gone at 70 ms.
- The reference's palette is matched only through the structural fallback
  (`cap=fallback:portal-root-of-focused-input`), and the node it resolves to is the portal container
  `[0,0 1440x900]` with `all / 0s` — no `position: fixed` or `absolute` node exists anywhere in that
  subtree in either theme (measured: 0 of 578 nodes on both `ref-light` and `ref-dark`). So the reference's
  own panel box is one level deeper than the leg currently pins, and its `enter` is unrecorded. Root
  geometry and open latency for this pair are source-derived
  (`rust/crates/front-app/src/command_menu.rs:1078`, `rust/crates/front-app/assets/style.css:616-617`),
  not compared. Instrument row, not a port finding: pin the palette box inside the portal, then this pair
  closes on style too.
- 6 text-paired nodes out of ref 578 / port 358, 0 fully agreeing — unusable while the origins differ,
  listed rather than counted as a delta.

### modal

- Same page on both sides, identical transition `opacity / 0.15s / ease-out`, both unmount at 0 ms, and the
  port also carries the reference's `150ms / ease-out` animation on the same node.
- enter 164.3 / 151.9 ms port vs 181.6 / 188.8 ms ref; exit 162.6 / 162.5 vs 171.5 / 166.4. Root rect
  agrees on x and size (`200x256` both) and differs only in y by 7 px (port 127, ref 120).
- 17 text-paired nodes, every one paired across a different tag (`div` vs `span`), 2-3 of 42 props differ
  per node and they are the same three: the port's option label is `flex: 1` with no cap so it measures a
  constant 143 px where the reference is content-width with `max-width: 100%`
  (`rust/crates/front-app/src/record_index.rs:1518`, `rust/crates/front-app/assets/record-table.css:554-559`
  — no `max-width`, `min-width: 0` against the reference's `auto`). OPEN, one-line CSS fix, no other
  property moved.

### side-panel

- The question main's table left open is settled as behavior-equivalent, not as a port divergence. Both
  sides were driven in the same mode: the reference's own `openRecordIn` answers appear in its wire as
  `SIDE_PANEL` (union `SIDE_PANEL,USER_CHOICE|SIDE_PANEL|RECORD_PAGE` across its responses) and the port's
  as `SIDE_PANEL`. Both keep the index mounted behind the panel: handles 7 (port) vs 8 (reference);
  `rows`/`grid` are port spellings and read 0/0 on the reference even at rest, so only the handle count is
  comparable. Root rect `[1040,0 400x900]` and transition `width / 0.3s / ease` on both sides; exit
  293.8 / 293.1 vs 299 / 296.3 ms, unmount 110 vs 106 ms.
- What actually differs is the URL encoding: the port writes `/objects/people/<uuid>`
  (`rust/crates/front-app/src/record_index.rs:1913` -> `rust/crates/front-app/src/side_panel.rs:185`,
  mounted by the router at `rust/crates/front-app/src/layout.rs:1121`), the reference stays on
  `/objects/people` and encodes the panel in `?panel=%2Fobject%2Fperson%2F<uuid>`. Both shapes are inside
  the scenario's legal set, so neither side is rejected — this is a real, stated divergence for shareable
  URLs and back-navigation, not a failed pair. enter is 37 / 38 ms later on the port at the same declared
  duration, which is the follow-up to measure if the width transition is touched.
- Focus on open differs: the reference leaves `body` focused, the port lands on
  `button.side-panel-icon-button` (`rust/crates/front-app/src/side_panel.rs:481`). OPEN.
- The 2 paired nodes show `cursor: pointer` on the reference against `auto` on the port's title
  (`rust/crates/front-app/src/side_panel.rs:461`) — the port's title is not a hit target.

### drag

- Route-proved on both sides, the node moved identically (150x33 box, same y, 12 px apart in x — the
  column offset after the reorder), detection latency 9-12 ms on both, `enter` 0 ms on both.
- The reference records no `exit` for the drop (`-ms`), so its settle is not measured; the port's is
  13.2 / 6.2 ms. That leg stays source-derived, not compared.
- 2 text-paired nodes, 0 across a different tag: `pointer-events` is `none` on the port because the captured
  subtree is the drag clone (`rust/crates/front-app/assets/record-table.css:362-366`), which is deliberate
  — a clone must not intercept the pointer — and `overflow: hidden` vs the reference's `visible`
  (`rust/crates/front-app/assets/parity-cells.css:86-91`). Recorded as measured deltas; neither is claimed
  as a defect.
- `capSource` is empty on both sides for this scenario: the drag leg tracks the moved node rather than an
  overlay root, so the pinned-selector-vs-fallback distinction does not apply here.

### toast

- Identical rect `[1132,834 296x54]` in both themes, identical transition, appeared 106 vs 111 ms, enter
  517.9 / 491.8 vs 523.5 / 514.7 ms, exit 524.4 / 503.6 vs 509.1 / 493 ms, node gone at 359 / 344 vs
  347 / 341 ms. The one paired node (the message) agrees on all 42 compared properties, and the reference's
  style events match the port's list exactly, including the countdown animation name.
- The reset-link e-mail throttle (`rust/crates/server/src/auth/account_tokens.rs:32-33`, three per fifteen
  minutes per address) is not a variable: each rep addresses a freshly built recipient on both instruments.

### focus

- 15 hops on both sides in 5/5 reps, same route, and the same ring widths recorded across the trail
  (`1px`, `2px`, `3px`); the first hop is `a.header-logo` on the port and `div.s1jucczu` on the reference,
  which is a class-spelling difference, not necessarily an ordering one — the trail is compared by index,
  and the tag/kind at each index is in the artifacts.
- Stated plainly, as requested: `enter`, `exit`, `nodes` and `sampleMs` are `null` on BOTH sides for this
  scenario. The focus leg samples hop destinations after a 200 ms settle per keypress, so it has no open/
  exit timing path in this tool at all. The keyboard-trail timing claim therefore cannot be made from this
  evidence; only order and coverage can. Instrument row, OPEN.

## Reject counts

| scenario | legal set | ref rejected | port rejected |
| --- | --- | --- | --- |
| command-menu | `/objects/people` | 0/10 | 0/10 |
| modal | `/objects/people` | 0/10 | 0/10 |
| side-panel | `/objects/people`, `/objects/people/:id` | 0/10 | 0/10 |
| drag | `/objects/people` | 0/10 | 0/10 |
| toast | `/welcome` | 0/10 | 0/10 |
| focus | `/objects/people` | 0/10 | 0/10 |

The side-panel row is the one where the widened set matters: with the single-route expectation the port leg
would have been discarded (5/5 of its reps land on `/objects/people/:id`), which is exactly the failure main
recorded at `1f4d78d8`. Reject counts of 0 mean no rep landed off-set, not that the two sides agree on the
URL — they do not, and that is the side-panel OPEN row above.

## Ceilings on this evidence

- Reference class names are emotion hashes, so node pairing is by visible text and class-level style
  attribution is impossible by design.
- Millisecond columns are upper bounds: they include the harness poll interval, and the drag leg settles
  to a gate rather than to a paint event. `firstDetectedMs` is the honest lower bound where recorded.
- The focus scenario has no open/exit timing path in this instrument at all; its row is order and coverage,
  never latency.
- `recordMode` on the reference is the union of the `openRecordIn` values seen across that leg's requests,
  which is why it reads `SIDE_PANEL,USER_CHOICE|SIDE_PANEL|RECORD_PAGE` while the port reads `SIDE_PANEL`.
  The comparable fact is that `SIDE_PANEL` is present on both, not that the strings are equal.
- A row whose fix lives in a file another lane owns is stated as `HAND-OFF`, not as closed.
