# Capture provenance stamping (ledger #262)

Recorded 2026-12-03 by the coordinator, main tip `6d5a0136`.

## Why this exists

Two command-menu pairs produced different numbers for the same scenario on the same day, and nothing in the
artifacts said which build each leg hit:

| set | where | `meta.sha` | port origin | ref `meta.at` | port `meta.at` | style compared/same/differing (per theme) |
| --- | --- | --- | --- | --- | --- | --- |
| landed on main | `rust/parity/app-behavior-2/command-menu/` | `8e3c7de9` | `http://127.0.0.1:3081` | 08:46:56Z (light) / 08:55:32Z (dark) | 08:41:13Z / 08:49:42Z | 42 / 27 / 15 (`_compare.json` 92 differing over 12 pairs) |
| pending branch | `29a57cf9:rust/parity/app-behavior-2/command-menu/` | `None` | `http://127.0.0.1:3041` | 08:47:xxZ | 08:46:25Z - 08:48:02Z | 42 / 34 / 8 |

The branch set looks like an improvement (8 differing properties instead of 15) but carries no port sha and
was taken against a different port server (`:3041`) inside the same UTC window as the set already on main.
That is exactly the case where a stale or different-build capture is indistinguishable from progress, so the
branch was **held, not merged**, and the instrument got fixed first.

## What the instrument now records

`rust/tools/capture-app-behavior-2.mjs`
- `resolvePortSha()` at `:24`, resolved once at `:34`: `git rev-parse --short=8 HEAD` run from the tool's own
  checkout, with `LANE_SHA` still winning as an explicit override.
- `metaBlock()` at `:1805` now emits `sha` plus `shaSource` (`git:rev-parse` | `env:LANE_SHA` |
  `unresolved` | `git-error:...`), so a null sha in an artifact means the leg was taken by the old tool, not
  that git happened to be unreachable.

`rust/tools/capture-app-behavior-2-diff.mjs`
- `provOf()` `:59`, `portTipSha()` `:65`, `provVerdict()` `:79`, `provLine()` `:94`,
  `SKEW_LIMIT_S = 6h` `:57`.
- Every leg block carries `prov` (`:198`, `:323`) and every pair json carries `provenance` (`:396`, `:559`),
  in all three shapes: no-data, blocked, and full. Each `<scenario>-<theme>-summary.txt` gains a
  `provenance: ref{...} port{...} tip=... skew=...s verdict=...` line.
- `main()` writes `<root>/_PROVENANCE.txt` (`:624`) with the tip at measure time, the verdict glossary, one
  line per pair, and a counts roll-up.
- Verdict priority: `PROVENANCE_MISSING` (a leg has no `at`, or the port leg has no `sha`) >
  `STALE_PORT_SHA` (port sha != the checkout being measured) > `LEG_SHA_DISAGREE` (the two legs were taken
  from different checkouts) > `PAIR_SKEW` (legs more than 6 h apart) > `FRESH`; `UNVERIFIED` when the tip
  sha itself could not be resolved.

## Verification legs (browser-free, against copies of the capture tree)

Log: `/tmp/prov-legs.log` (script `/tmp/prov-legs.sh`), TIP printed as `6d5a0136`.

| leg | command | rc marker | result |
| --- | --- | --- | --- |
| 1 | diff over a copy of main's `app-behavior-2` | `LEG1_RC=0` | tally unchanged at `compared=420 same=328 differing=92 pairs=12`; `counts: STALE_PORT_SHA=12` - every landed pair is stamped `8e3c7de9` while the tree being measured is `6d5a0136` |
| 2 | diff over `29a57cf9`'s command-menu (`EXTRACT_RC=0`) | `LEG2_RC=0` | `counts: PROVENANCE_MISSING=2`, lines show `ref.sha=- port.sha=- port.origin=http://127.0.0.1:3041 skew=62s/88s` |
| 3 control | same copy, both legs' `meta.sha` rewritten to the tip (`FABRICATE_RC=0`) | `LEG3_RC=0` | `counts: FRESH=12` and `LEG3_TALLY compared=420 same=328 differing=92` - the FRESH arm is reachable, so leg 1's STALE verdict is a measurement and not a default |

Leg 1 vs leg 3 is the non-vacuity pair: the same artifacts flip STALE_PORT_SHA -> FRESH only by changing the
stamped sha, and the style deltas do not move, so the provenance field is additive to the existing report.

## What this changes for the held branch

`29a57cf9` (branch `feature/app-behavior-recapture` follow-on, 42/34/8) is not mergeable evidence as it
stands: its port leg cannot be attributed to a build. The claim it would make - "command-menu went from 15 to
8 differing properties" - is unprovable from its own artifacts. Re-capture on the batch T tip with this tool
and require, before any merge:

1. `port.origin` is the port server under test and matches what the lane's own boot log says it started;
2. `_PROVENANCE.txt` reports `FRESH` (or `STALE_PORT_SHA` against a tip that has since moved on - never
   `PROVENANCE_MISSING`);
3. both legs of each pair report the same `sha`, i.e. no `LEG_SHA_DISAGREE`.

Until that re-capture exists, main keeps the 42/27/15 command-menu pair and the #216(c)/(d) rows stay open.
