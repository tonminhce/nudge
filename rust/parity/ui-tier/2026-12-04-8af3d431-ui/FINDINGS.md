# UI tier, first full two-sided measurement (2026-12-04, tip `8af3d431`)

Instrument: `sh rust/tools/measure-ui-parity.sh` (new in this batch). It boots the gated binary on
:3023 against `nudge_ui_parity`, proves `twenty-ref` answers `/healthz`, runs each scenario in its own
node process against `http://127.0.0.1:3001`, and writes a splicisable block between the
`ui-parity-diff` markers. Read the markers, not the wrapper exit code.

## The run was invalid until the app shell was rebuilt

The first trial (`RUN_LABEL=probe-bfd95672`, `/tmp/measure-ui-probe1.log`) reported
`SCENARIOS_RAN=3/5` and still stamped `SEEDED_UI_MEASURE_DONE=1`. Two independent causes, both
instrument-side:

1. `ui-parity-scenarios.mjs:335` runs its scenario list in a bare `for` loop with no `try`, so the
   `toast` throw (`MISSING_BUTTON Forgot your password`, from `ui-parity-cdp.mjs:246`, which only
   searches `document.querySelectorAll('button')`) killed `toast` **and** `objects`. The wrapper now
   launches one node process per scenario.
2. The browser renders `rust/crates/front-app/dist`, not the sources. `dist` was 19 h behind: 10
   front-app `.rs` files were newer than `dist/index.html`, and the shipped
   `nudge-front-app-f3ba6fbcfa6311fc_bg.wasm` still embedded the `auth/check-user` REST call that
   `rust/crates/server/src/auth/routes.rs:424`
   (`the_check_user_flow_is_routed_on_the_metadata_plane_only`) pins as removed. `password-nudge.json`
   from that run literally shows `HTTP 404: Cannot POST /auth/check-user` — a page the product no
   longer produces. So the earlier counts (password 274) measured an old frontend.

The wrapper now refuses to run on a stale shell: `DIST_STALE` → `sh rust/tools/build-frontend.sh` →
re-probe → `DIST_FRESH=1`, and exits 3 (an environment event, not a code verdict) if the rebuild does
not land or `trunk` is absent.

## Measured on the fresh bundle (`2026-12-04-8af3d431-ui`)

`UI_SCENARIO_FAILURES=0`, `SCENARIOS_RAN=6/6`, `UI_INCOMPLETE=0`, `UI_PARTIAL=0`, 12 screenshots.

| scenario | differences | what the row actually compares |
| --- | --- | --- |
| welcome | 55 | same page both sides |
| signin | 24 | **not the signed-in surface** — see below |
| password | 192 | **not the password screen** — same caveat |
| toast | 10 | the toast component on `/welcome` |
| objects | 327 | `/objects/people` on both sides |
| welcome-common | 0 | visual-only leg, equal |

`UI_URL` stamps in `runner.log` show `signin`, `password` and `toast` captured `/welcome` on **both**
surfaces: the sign-in flow never advanced, so those differenceCounts describe the sign-in page at the
stage it stopped at. The wrapper now stamps `UI_NOT_SIGNED_IN <scenario>` for exactly this case — a
same-path pair is not automatically the scenario's target surface.

## Two selector-map defects inflate the counts (not product gaps)

`signin` is dominated by a depth mismatch: `selectors.layout` resolves to a full-viewport container on
the reference (`DIV`, 1440×900, `padding: 40px`, `justify-content: center`) and to the inner card on
the port (`SECTION`, 440×363 at x=500 y=268). 15 of the 24 lines are that one mapping difference
(`rect.*`, `style.width/height/padding/justifyContent`), and 2 are the branding filter's own
(`children[0].text` "M" vs "A", the workspace name). `objects` opens the same way, with
`container.children[0].rect.width=0` on the port side.

Real, non-artifact divergences visible in these captures:
- `layout.tag`: reference `DIV` vs port `SECTION` (the port's auth card root is a `section`).
- `headingText` metrics: reference 253.016 px wide vs port 270.047 px — font family/size/weight on the
  welcome heading.
- toast `close` button carries no `data-color` / `data-size` / `data-variant` where the reference sets
  `neutral` / `sm` / `ghost`.
- toast `countdown` background `rgba(17,255,153,0.176)` vs `rgba(0,164,51,0.098)`;
  `icon.style.justifyContent` `normal` vs `center`.

## Open before any UI row is spliced into rust/UI_PARITY.md

1. Fix the scenario selector maps so `layout` / `container` resolve to the comparable node on each
   surface, then re-measure. Until then 24 and 327 are upper bounds, not row counts.
2. Make the signed-in scenarios actually sign in (creds files exist; the flow stops on `/welcome`).
3. Only then classify each remaining difference as port-side defect vs reference-side noise.
