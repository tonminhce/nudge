# Ledger rows for the app-behavior re-capture (2026-12-03, lane #244, branch `feature/app-behavior-recapture`)

Splice target: `rust/UI_PARITY.md` on main, immediately after the section
`## Two-sided app-behavior captures, five scenarios (2026-12-03 ~07:15Z, branch feature/app-behavior-captures, artifacts on main via 758ed690)`.
The lane does not edit `UI_PARITY.md` while a batch chain is in flight: the gate chain appends its own
verdict block to that file and commits it, so a lane insert shifts the staged content.

Splice status: PENDING — the rows below are produced by the re-run on the merged instrument described in
the next section. Until that pass completes nothing here may be quoted as a parity verdict.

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
  `/tmp/nudge-ref-creds.json`, no mutation is posted to it, and its database is never written.
- A pair is concluded only when, on both sides, the landed route equals the requested route, the
  computed-style leg is non-empty, and the node count is greater than zero. Anything else is recorded
  `UNPROVEN` with the reason, never `PASS`. A leg exit code of 1 with a `ROUTE_MISMATCH side-panel` line
  is the assertion working, not a broken run.

## Verdict rows

FILLED BY THE POST-MERGE PASS.

## Ceilings on this evidence

- Reference class names are emotion hashes, so node pairing is by visible text and class-level style
  attribution is impossible by design.
- Millisecond columns are upper bounds: they include the harness poll interval, and the drag leg settles
  to a gate rather than to a paint event. `firstDetectedMs` is the honest lower bound where recorded.
- A row whose fix lives in a file another lane owns is stated as `HAND-OFF`, not as closed.
