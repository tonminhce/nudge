# KS tier - chord behaviour battery

`capture-chords.mjs` dispatches each chord as a real CDP `keyDown`/`keyUp` pair, reads whether the
page consumed it, and counts the DOM delta it produced. `score-chords.py` aligns the two sides on
`(chord, leg)` and prints one verdict per chord. `run-chord-pair.sh` boots this lane's server, mints
and probes the reference token, runs both sides for every screen and files the artifacts under
`<screen>/<date>/`.

## Capture 2026-12-06

| field | value |
| --- | --- |
| lane tip measured | `5ceea7ac` |
| served bundle | `nudge-front-app-ea700a046e8ecec6_bg.wasm`, `2026-12-06T12:31:43Z` |
| server binary | `/tmp/nudge-target-coverage-census/debug/nudge-server` (`2026-12-06 19:49`), reused because the lane's own `/tmp/nudge-target-front-ui` was reclaimed |
| database | `nudge_ui_parity` on `infra-db-1` |
| port side | `http://127.0.0.1:3095`, CDP `9581` |
| reference side | `http://127.0.0.1:3001`, CDP `9582`, token minted by `mint-reference-token.py` |
| settle | 1100 ms per leg, one ArrowDown prime before the navigation chords |

## Instrument hardening between the first and the filed capture

The pair scored at `13:2xZ` used the capture-phase keydown probe (that fix is described in `README.md`) but
had three holes, each of which produced a verdict that was not a product fact:

1. **a leg could start on leftover state.** The reset ladder pressed Escape and, if that did not clear it,
   reloaded the route - and never checked the reload had worked. A route reload restores a `?panel=` query,
   so the reference's record panel came back open. `Enter primed` was scored `UNBOUND-PORT` on such a start.
   The instrument now stores the baseline snapshot and stamps every leg with `cleanStart`, measured against
   the seven precondition fields, and prints `RESET_VERIFY <chord> clean=` after a reload. The scorer turns
   a `cleanStart=false` leg into `DIRTY-BASELINE`, which is neither a divergence nor a closure.
2. **consuming a key counted as acting on it.** `act()` was `consumed or deltaKeys`, so a handler that calls
   `preventDefault` with no visible change made the pair look like two surfaces answering with different
   changes (`WRONG-CHORD`) or like an unbound chord (`UNBOUND-PORT`). Verdicts now come from the counted
   change sets only; a swallowed key is its own class (`QUIET-CONSUME-PORT`, `REF-QUIET-CONSUME`,
   `SWALLOWED-BOTH`).
3. **a broken leg read as agreement.** A leg with no post-chord snapshot had no delta, so it scored
   `SILENT-BOTH`; and a reference leg skipped as `SKIPPED-READ-ONLY` was overridden by the port side's
   verdict because only the port's `verdict` field was honoured. Both are now explicit (`BROKEN`, and the
   skip verdict wins from either side).

Two attempts between the first pair and the filed capture are also not evidence: the `13:34Z`-`13:38Z` run
was started with the runner's default `CHORD_SETTLE=900` and stopped after the reference's `people-table`
leg so the whole tier shares one settle value (banked as
`/tmp/ks-bank/people-table-settle900-partial-1339`), and the earlier `13:2xZ` `command-menu` attempt died
before writing anything because the runner script was edited while `sh` still had it open - a shell reads
its script incrementally, so the loop skipped `mkdir` for the next screen and the legs failed on their own
redirects. The runner now proves the output directory exists before starting either side.

Killing a run mid-screen leaves the screen directory holding one side from the new attempt and the other
side from an earlier one, which scores as a pair and reads as evidence. Measured on `13:39Z`: the directory
held a `port.json` stamped `13:39:13Z` next to a `ref.json` stamped `13:26:09Z`. `score-chords.py` now
prints a `PAIR` line and `PAIR_MISMATCH=1` with the reason (`skew`, `settle_differs`,
`instrument_revision_differs`) before any verdict, so a mixed pair cannot be cited by a row.

## What the reference session is allowed to do

The write spy records every non-`GET` `fetch`/`XHR`/`sendBeacon` with its GraphQL **operation name** (never a
body, because the sign-in variables carry credentials). `POST /graphql` is the reference's transport for
queries too, so the count is not the claim - the labels are. Measured on the `people-table` reference leg:
`WRITES ref=5`, all `op=Search` or `op=FindOnePerson`. The same run's rows were cross-checked read-only in
`twenty_ref` afterwards (1 person row, 0 with `deletedAt`), and the DB census before and after matches.


`port.json` / `ref.json` each carry `tokenProbe`, `census`, `initial`, one entry per leg and a `writes`
array (non-GET fetch/XHR/sendBeacon seen during the run). A leg whose artifact has `writes` longer
than zero is not usable against the reference.

Two earlier attempts of this capture are NOT evidence and are not stored here: the `12:41Z` port-only
smoke run, and the `13:17Z`-`13:19Z` pair whose reference half used the window-bubble keydown probe
(28 of its 46 legs recorded no keydown while their own DOM deltas proved the chord fired - see
`README.md`, "The probe phase is a measured choice"). Both are banked in `/tmp/ks-bank/` for the
session that needs them; the run filed in this directory uses the capture-phase probe.

## Fixture asymmetry (state this in any row that depends on it)

Counted read-only over the shared Postgres at `13:2xZ`, not inferred from a page:

| side | workspace | people | companies |
| --- | --- | --- | --- |
| port | the parity workspace in `nudge_ui_parity` | 2 | 1 |
| reference | `workspace_17jjf9u2w16ju9hkk0noxopgi` in `twenty_ref` | 1 (0 soft-deleted) | 10 |

The reference does have an 8-person workspace (`workspace_2due2zykkufaavi2n0dlr0jgj`, 2 rows with
`deletedAt`), but signing into it can provision membership on a read-only host, so the battery signs into
the parity workspace it is credentialed for and stays at 1 person. Consequences:

- a `primed` navigation leg on either side has at most one row to move between, so a focus-moving chord
  reads `delta=none` for a fixture reason, not a parity reason - those legs are a ceiling, not a row;
- row-count-derived fields (`rows`, `selectedLabel` totals) are not comparable across the two artifacts -
  only the delta *family* is.

## Baseline correction recorded on this date

The published KS block was scored against a reference registry committed about 16 h before the last
commit touching the port's front-end sources (that gap is the instrument's own `stale_artifact=1` and
`KS-38 CEILING`). Re-scored read-only on `5ceea7ac` with
`python3 rust/parity/coverage-census-2026-12-05/hotkeys/emit-hotkey-rows.py --check`:

```
KS_TALLY rows=39 combos=30 CLOSED=26 OPEN=9 OPEN-PORT=1 OPEN-SCOPE=1 CEILING=2 raw_listener_files=3 ref_registry_combos=29 aria_tokens=11
KS_XCHECK dialog_groups=3 dialog_tokens=10 modal_groups=3 modal_rows=8 dialog_only=1 aria_unbound=2 stale_artifact=1 legs_broken=0
KS_MOVEMENT closed_to_open=0 open_to_closed=18 untracked_new=1 tracked_absent=1 tracked_rows=39 measured_rows=39
```

`open_to_closed=18` is not a regression fix - it is `674a87e6` (front-ui-2) registering chords that
previously had no `HotkeySpec::parse` site, which the old baseline could not count.

## Instrument hardening for the filed pair (the `13:50Z` run)

Three more holes, each of which changed a verdict:

4. **the reset ladder ran between screens, not between legs.** A chord that left the record panel open made
   the next chord's baseline that panel, and four `primed` legs (`x`, `shift+x`, `ctrl+a`, `meta+a`) scored
   as divergences on a dirty start. The reset now runs after every leg - Escape, then a route reload, then
   `RESET_VERIFY <chord> clean=` - and the scorer maps any unclean leg to `DIRTY-BASELINE`. Measured effect:
   the `13:39Z` pair's `Enter raw` verdict `UNBOUND-PORT` became `SILENT-BOTH` on the clean run, so the
   divergence it described was an artifact.
5. **a chord could pass only because no row was ever focused by the mouse.** `primed` sets `focused_row`
   through the keyboard, which is the same state the grid handler reads, so a chord gated on that state looks
   bound. A third leg, `gridfocus`, clicks the row's first cell (pointerdown/up/click, no double-click) and
   presses the chord from a mouse-selected grid. It is what turned one apparent divergence into two real ones
   (`FU-70`, `FU-71`) and one into the reverse (`x gridfocus` PORT-ONLY).
6. **the command-menu screen's readiness predicate named a class the port does not use**, so every leg on that
   screen waited out a 20 s timeout with an unverified precondition. Readiness is now measured as the input
   count growing after the open chord (`screen_open meta+k inputs=3->4 appeared=true`), and a targeted run is
   possible without replaying the tier (`CHORDS=…` in the runner, `chord_filter=` in the capture log).

## Second environment event during this capture (`14:01Z`)

While the Fix-A edit was being built, the re-run's port side failed at its first census:
`CAPTURE_FAILED NO_ROWS on nudge /objects/people bodyLen=335 alerts=[]` on people-table, and
`sign_in attempt=1 emailSet=false click1=none … path=/` on command-menu. Counted cause: `nudge_ui_parity`
was recreated by the batch's own ledger instrument between the reference leg (`13:52:16Z`) and this attempt
(`14:01:12Z`) - the database answered with 2802 workspace schemas and 74 workspaces and the parity fixture
was not in the state the reference half had been measured against. `pgrep` at the same moment showed
`gate-batch.sh BM072` (pids 3924, 4873) with two `test-workspace.sh` legs live (4878, 5891). So this is an
environment event, not a product verdict, and nothing from that attempt is filed here.

Filing decision for the pair this table cites: the attempt's two stubs (`people-table/2026-12-06/port.json`
+ `port.log`, `command-menu/2026-12-06/{port,ref}.log`) left the repository for
`/tmp/ks-bank/run7-db-recreate-stub-2026-12-06/`, because a screen directory holding a live `ref.json` next
to a failure stub scores as a pair. The `13:5xZ` pair is filed as `people-table/2026-12-06/ref.json`
(intact, 196 KB), `score.txt` (both sides' per-leg delta families and the tally) and `run6-pair.log` (the
runner's own leg stamps). Its raw `port.json` is gone, so `FU-83` carries the re-capture: no row in that
table claims a closure that the missing artifact would have to support.

## Label rule corrected after the pair was filed

`MODAL` lines in a `score.txt` written before this change used a suffix strip: the row's inner text had to
end with the chord's glyphs for the chord to be removed from the label. The port renders each glyph as its
own flex item inside `.t-shortcuts-chord`, so its text is `Open search ⌘ K` and the strip did not match - the
artifact then showed a row labelled "Open search ⌘ K" beside the reference's "Open search", which reads as an
application difference and is a snapshot difference. The rule now removes each chip's own rendered text
(`capture-chords.mjs:156-176`), tried against four row shapes, so a `MODAL` line from before this change and
one from after are not the same measurement. `FU-79` keeps the half that is still a product fact: the spacing
between the modifier and the key glyph.

## How to re-measure

```sh
BIN=/tmp/nudge-target-coverage-census/debug/nudge-server CHORD_SETTLE=1100 DATE_TAG=2026-12-06 \
  sh rust/parity/hotkeys/run-chord-pair.sh
```

Preconditions, all of them learned the hard way on this date: `pgrep -f 'measure-batch-ledge[r]'` returns
nothing (the batch owns `nudge_ui_parity` while it measures), the reference token mints and probes with a
countable field (`TOKEN_PROBE http=200 fields=162 errors=False`), and the served bundle is newer than the
last `front-app` commit (`stat -f '%Sm %N' rust/crates/front-app/dist/*.wasm`) - a fix committed and not
`trunk`-built measures as the old behaviour, which is how `FU-70` would silently stay open.

## Environment event during this capture

Between roughly `12:25Z` and `13:05Z` the Docker daemon stopped answering (`docker version` -> "Docker
Desktop is unable to start", API 500 over `~/.docker/run/docker.sock`) and `5432`/`6379`/`3001` all
closed while `com.docker.backend` stayed alive. Batch BM040's chain log stops immediately after
`harness precheck ... db_state=reachable`, with no `HARNESS_RC=` line, so that harness leg is an
environment event and no verdict may be published from it. The coordinator re-ran the batch as BM042,
whose precheck at `13:15:34Z` reads `db_state=reachable` with the harness leg live. The first battery
attempt of this lane died at the same preflight with `REDIS_UNREACHABLE`; the run in this directory is
the one started after the ports answered.

## What the static instrument cannot see

`emit-hotkey-rows.py` reads declarations: parse sites, raw keydown listeners, `SHORTCUT_GROUPS`,
`aria-keyshortcuts`, the reference registry JSON and the rendered dialog glyphs. It cannot tell a
chord that is declared but fires nowhere from one that works, nor a chord that fires on a different
surface than the one its help row names. Those are the questions this battery answers, and the reason
a KS row that depends on behaviour cites `<screen>/<date>/port.json` and `ref.json` rather than a
grep.
