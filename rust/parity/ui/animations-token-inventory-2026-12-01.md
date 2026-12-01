# Transition and animation token inventory (2026-12-01)

Lane: `feature/animation-tokens`. Scope: the transition/animation token gap recorded in
`transition-keyframe-audit-2026-11-30.md`. Marketing keyframes from
`packages/twenty-website` are out of scope.

## Method

1. Source scan: `python3 rust/tools/scan-motion-tokens.py upstream` walks
   `/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/{twenty-front,twenty-ui,twenty-shared,twenty-front-component-renderer}/src`
   for `.ts/.tsx/.css/.scss`, drops `__tests__`, `__stories__`, `.test.`, `.stories.`,
   `testing/`, `mocks/`, `generated/`, then resolves every token form to milliseconds:
   `duration(x)`, `${theme.animation.duration.x}s`,
   `${themeCssVariables.animation.duration.x}`, `var(--t-animation-duration-x)` and
   `calc(<token> * N)`. 131 transition rows + 25 animation rows.
   Token values come from `twenty-ui/src/theme/constants/Animation.ts:3`
   (instant .075, fast .15, normal .3, slow 1.5).
2. Port scan: same walk over `rust/crates` (owned files reported separately below).
3. Live capture: `rust/tools/capture-motion-tokens.mjs` (CDP, `getComputedStyle` per element,
   plus a fixed selector probe) against the reference at
   `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` and against the port.
   Evidence: `animations-reference-2026-12-01.json`, `animations-port-3000-2026-12-01.json`,
   `animations-port-before-control-2026-12-01.json`, `animations-port-after-fixes-2026-12-01.json`.
4. Keyframe provenance: each of the 53 names in the audit's "Genuinely missing" block was
   searched as a *definition* (`@keyframes <name>`) rather than as a name substring. Result:
   **0 hits in `twenty-front/src`, `twenty-ui/src`, `twenty-shared/src`; 53 hits in
   `twenty-website/src`/`twenty-docs`.** Substring counts are misleading here - `rowIn`
   matches 67 app files (`overflowInline`, …) and `headerIn` matches 2, so only the
   definition search is admissible. That set is therefore out of scope for this port.

## The 2026-11-30 audit premise does not hold for app code

The audit says upstream interaction transitions cluster at "0.14s-0.2s with plain `ease`
(0.2s x14, 0.15s x14, 0.14s x11, 180ms x8, 120ms x5, 0.18s x5)". Counted over the app
packages only, `0.2s` and `0.14s` appear **zero** times; they come from
`packages/twenty-website` (12 and 6 occurrences of `0.2s`/`0.14s`). Actual upstream
interaction durations:

| duration | occurrences | note |
| --- | --- | --- |
| 150ms (`fast`) | 49 | most common |
| 300ms (`normal`) | 45 | |
| 100ms | 13 | `Button.module.scss:47` literal |
| 120ms | 8 | emotion-minified `.12s`, e.g. `.seaqonp` |
| 75ms (`instant`) | 5 | menu/list items |
| 160ms | 3 | `RecordCard.tsx:47` |
| 500ms | 3 | `Toaster.module.scss:26` |
| 180ms | 2 | |

Easings: `ease` 46, `ease-in-out` 28, unset (default `ease`) 27, `ease-out` 25,
`linear` 3, `cubic-bezier` 2. Upstream defines no easing token; the only named beziers in
app code are `(0.22, 1, 0.36, 1)`, `(0.2, 0, 0, 1)`, `(0.33, 1, 0.68, 1)`, `(0.2, 0.8, 0.2, 1)`.

Upstream also defines one transition token, `--t-clickable-element-background-transition:
background 0.1s ease` (`theme-light.css:76`, `theme-dark.css:76`), with **no component
consumer** — components write the literal. The port carries the same token
(`tokens-light.css:73`, `tokens-dark.css:73`) and likewise writes the literal, so no new
token is warranted.

## Upstream interaction rules on ported surfaces

| upstream rule | file:line | value | port rule | port file:line | live reference |
| --- | --- | --- | --- | --- | --- |
| Button background | `twenty-ui/.../Button/Button.module.scss:47` | `background 0.1s ease` | `.t-button` | `style.css:34` | `background 0.1s ease` |
| Switch track | `.../Switch/Switch.module.scss:17` | `background-color duration(normal) ease` | `.t-switch-control` | `style.css:82` | `background-color 0.3s ease` |
| Switch thumb | `.../Switch/Switch.module.scss:57` | `inset-inline-start duration(normal) ease` | `.t-switch-thumb` | `style.css:85` | `inset-inline-start 0.3s ease` |
| Collapsible panel | `.../Collapsible/Collapsible.module.scss:6,14,21` | normal `ease-in-out` | `.t-collapsible-content` | `style.css:133,135,136` | `height, opacity 0.3s, 0.3s ease-in-out, ease-in-out` |
| List item action | `.../List/ListItemAction*` | `background duration(instant) ease` | `.t-list-item-action` | `style.css:148` | `background 0.075s ease` |
| Toast entrance | `.../Toaster/Toaster.module.scss:26` | `500ms ease-in-out` | `.t-toast-item` | `style.css:156` | `grid-template-rows, opacity, transform 0.5s ease-in-out` |
| Navigation drawer item | `.../NavigationDrawerItem.tsx:207` + emotion `s1uu8zwp` | background/color fast, gap normal, `ease` | `.drawer-item` | `style.css:316` | `background, color, gap 0.15s, 0.15s, 0.3s ease` |
| Table row | `.../ui/layout/table/components/TableRow.tsx:38` | `background-color duration(normal)` | `.t-table-row` | `style.css:354` | `background-color 0.3s ease` |
| Side panel width | `.../SidePanelForDesktop.tsx:49` | `width duration(normal)` | `.record-side-panel-shell` | `style.css:586` | `width 0.3s ease` (`sobflnn`) |
| Dialog backdrop/popup | `.../Dialog/Dialog.module.scss:5,60` | `opacity duration(normal) ease-out` | `.t-dialog-backdrop`, `.t-dialog-popup` | `primitives.css:7,45` | `opacity 0.3s ease-out` |
| Popover / Menu / Select | `.../Popover.module.scss:21,28`, `.../Select.module.scss:68,76` | `opacity duration(fast) ease-out` + `ease-in` on exit | `.t-popover-content`, `.t-menu-root`, `.t-select-popup` | `primitives.css:144,153,162,176,202,220` | `opacity 0.15s ease-out` |
| Tooltip | `.../Tooltip/Tooltip.module.scss:27,42` | `opacity fast ease-out`, exit `+ transform fast cubic-bezier(0.2,0,0,1)` | `.t-tooltip-popup` | `primitives.css:252,274,280` | `opacity 0.15s ease-out` |
| Menu item | `.../MenuItem.module.scss` | `background duration(instant) ease` | `.t-menu-item` | `primitives.css:413` | `background 0.075s ease` |
| Empty state fade | `.../empty-state/components/EmptyState.tsx:6` | `emptyStateFadeIn duration(fast) ease` | `.record-loading [data-empty-state]` | `style.css:432` | `0.15s ease` |
| Skeleton shimmer | `.../Skeleton/Skeleton.module.scss:23` | `1.5s ease-in-out infinite` | `.skeleton[data-animated]::after` | `style.css:511` | `1.5s ease-in-out infinite` |
| Avatar pulse | `.../Avatar/Avatar.module.scss:87` | `0.8s ease-in-out infinite alternate` | `.t-avatar-root[data-pulsing]` | `style.css:515` | `0.8s ease-in-out infinite alternate` |
| Shimmering text | `.../ai/components/ShimmeringText.tsx:7` | `1s linear infinite` | alias `[data-animation="shimmer"]` | `animations.css:489` | not rendered |
| Step-bar checkmark | `.../AnimatedCheckmark.tsx:8` | `var(--animated-checkmark-duration, 0.5s) ease forwards` | alias `[data-animation="checkmark"]` | `animations.css:491` | not rendered |
| Getting-started float-in | `.../GettingStartedStepPreviewFloatingCard.tsx:7` | `900ms cubic-bezier(0.22, 1, 0.36, 1) both` | alias `[data-animation="float-in"]` | `animations.css:493` | not rendered |
| 2FA caret | `.../SignInUpTwoFactorAuthenticationVerification.tsx:97` | `1s steps(2, start) infinite` | alias `[data-animation="caret"]` | `animations.css:490` | not rendered |
| Log-console caret | `.../LogsSwitchLabel.tsx:23` | `1.06s steps(1) infinite` (`steps(1)` == `step-end`) | `.t-code-caret` | `style.css:518` | `1.06s step-end` |
| Reduced motion | `Switch.module.scss:63`, `Collapsible.module.scss:59`, `Skeleton.module.scss:48`, `Avatar.module.scss:99`, `Tooltip.module.scss:146`, `Button.module.scss:122` | `transition: none` / `animation: none` | `style.css:186-196`, `style.css:522-531`, `primitives.css:323-329` | matches, per component (upstream has no global guard) |

## Fixes in owned files

| file:line | before | after | reason |
| --- | --- | --- | --- |
| `style.css:278` | `.auth-input { … transition: all; }` | declaration removed | `transition: all` with no duration is a no-op (computed `all 0s`); upstream has no `transition: all` without a duration on any auth input. The nearest upstream text is the 2FA **slot** (`SignInUpTwoFactorAuthenticationVerification.tsx:74`, `all 0.3s`), which the port does not render. Reference live probe: `input[autocomplete=email]` computes `all 0s`. |
| `animations.css:489` | `shimmer-wave-s1mdoo3h 1.5s ease-in-out infinite` | `shimmer-wave-s1mdoo3h 1s linear infinite` | `ShimmeringText.tsx:7` and the captured `.s1mdoo3h` rule (`animations.css:264`). |
| `animations.css:490` | `caret-blink-s1cz26c7 1.06s step-end infinite` | `caret-blink-s1cz26c7 1s steps(2, start) infinite` | the aliased keyframe belongs to the 2FA caret (`…Verification.tsx:97`); `1.06s` belongs to `developer-mode-caret-blink`, which the alias does not reference. |
| `animations.css:491` | `animated-checkmark-draw-checkmark-adh6qgv .8s ease-out both` | `… var(--animated-checkmark-duration, 0.5s) ease forwards` | `AnimatedCheckmark.tsx:8`; keeps the upstream custom-property hook. |
| `animations.css:492` | `emptyStateFadeIn-s15il85r calc(var(--t-animation-duration-normal) * 1s) ease-out both` | `… calc(var(--t-animation-duration-fast) * 1s) ease both` | `EmptyState.tsx:6` is fast + `ease`. The alias is applied by `record_empty_state.rs:374`, where `style.css:432` already wins on specificity, so the measured value did not change. |
| `animations.css:493` | `gettingStartedStepPreviewFloatingCardIn-s159xoc4 calc(var(--t-animation-duration-normal) * 1s) cubic-bezier(.33, 1, .68, 1) both` | `… .9s cubic-bezier(.22, 1, .36, 1) both` | `GettingStartedStepPreviewFloatingCard.tsx:7`. |
| `animations.css:494` | `fadein-modal-b002945c calc(var(--t-animation-duration-normal) * 1s) ease-out both` | `fadein-modal-b002945c .3s ease-in-out forwards` | captured owner `animations.css:378`. |
| `animations.css:495` | `sidePanelShrinkFromFullWidth-sobflnn calc(var(--t-animation-duration-normal) * 1s) ease-out both` | `… calc(var(--t-animation-duration-normal) * 1s);` | `SidePanelForDesktop.tsx:49` declares no easing and no fill-mode. |

Nothing else in the owned files deviated: `.t-button`, `.t-switch-*`, `.t-collapsible-*`,
`.t-list-item-action`, `.t-toast-item`, `.drawer-item`, `.t-table-row`,
`.record-side-panel-shell`, all of `primitives.css` and the reduced-motion blocks already
carry the upstream duration/easing pairs above, in token form wherever upstream uses a
token. `style.css:168` (`.t-toast-dismiss`) and `style.css:287` (`.auth-submit`) keep
`transition: background .1s`, which is the form upstream's own emotion output uses
(`.s5e6ds0{transition:background .1s}` (`animations.css:362`)) and computes to the
same `background 0.1s ease` measured on the reference.

## Measured effect

A/B against two servers built from the same binary and database, differing only in the
owned CSS (`animations-port-before-control-2026-12-01.json` vs
`animations-port-after-fixes-2026-12-01.json`): 62 measured motion instances on each side,
**zero triple differences** (property, duration, easing). Every edited rule is either a
declaration the browser ignored (`transition: all` at 0s) or an alias no ported element
consumes yet. The port's live probe on the sign-in form now reads
`input.auth-input = all 0s` / `button.auth-submit = background 0.1s ease`, matching the
reference values in `animations-reference-2026-12-01.json`.

Reference-vs-port triples still open after this change (counted over the six reference
surfaces: welcome, people, people row-hover, people side-panel, command-menu, settings):

* reference-only: `background-color 0.12s ease-out` (40), `height, opacity 0.3s ease-in-out` (11),
  `opacity 0.15s ease` (11), `width 0.3s ease` (10), `opacity 0.1s ease` (4),
  `animated-container-animatedContainerFadeIn 0.15s ease` (2),
  `background-color 0.3s ease` (1), `inset-inline-start 0.3s ease` (1).
  The last two are the reference settings-page Switch, which the port's profile page does
  not render; the rules exist and match (`style.css:82,85`).
* port-only: `background 0.15s ease` (15), `width 0.3s ease-in-out` (10),
  `transform 0.3s ease-out` (4), `transform 0.3s cubic-bezier(0.42, 0, 0.58, 1)` (1),
  `emptyStateFadeIn 0.15s ease` (4, empty-state surface present only in the port fixture).

## Residuals (files owned by other lanes)

| file:line | current | reference | source |
| --- | --- | --- | --- |
| `rust/crates/front-app/assets/drawer-tabs.css:179` | `.drawer-header-button { transition: background 0.15s ease }` | `background 0.1s ease` | `Button.module.scss:47` |
| `rust/crates/front-app/assets/drawer-tabs.css:240` | `.drawer-section-action { background 0.15s ease }` | `background 0.1s ease` | `Button.module.scss:47` |
| `rust/crates/front-app/assets/drawer-tabs.css:79` | `.drawer-tab-label { transition: width 0.3s ease-in-out }` | the reference label has no width transition; the tab itself animates `background, color, gap 0.15s/0.15s/0.3s ease` (`animations-reference-2026-12-01.json`, `/objects/people:command-menu`, `s1uu8zwp`) | `NavigationDrawerItem.tsx:207` |
| `rust/crates/front-app/assets/record-table.css` / `parity-cells.css` | no `background-color 0.12s ease-out` on cells | `.seaqonp{transition:background-color .12s ease-out}`, 40 live elements | `animations.css:360` |
| `rust/crates/front-app/assets/icon-states.css` | no `opacity .1s` on the hover-revealed icon | `div.icon.s19ruk3m{transition:opacity .1s}`, 4 live elements; `RecordTableCellDragAndDrop.tsx:30` | `animations.css:474` |
| `rust/crates/front-app/assets/empty-states.css:38` | `.record-grid-empty-placeholder-moving { transform 0.3s ease-out }` | no counterpart measured on the reference (2.61 empty-state shows only `emptyStateFadeIn fast ease`) | `EmptyState.tsx:6` |
| `rust/crates/front-app/assets/style.css:605` | `.command-menu-panel { transition: transform … cubic-bezier(0.42, 0, 0.58, 1) }` | the drawer slides with `animated-container … 0.15s ease` (`animations.css` `.c1xchbee`); this bezier appears nowhere in upstream app code | pinned by `rust/crates/front-app/src/main.rs:170`; needs a test edit, out of this lane's write scope |
| `rust/crates/front-app/assets/style.css:419` | `.merge-progress-spinner { merge-spin .8s linear infinite }` | bespoke; upstream merge progress uses `ProgressRing` (`duration(normal) * 5s`) | keep or retarget to `.t-progress-ring` |
| `rust/crates/front-app/assets/style.css:592` | `.side-panel-resizer` has no transition | `ResizeHandle.module.scss:90,106` animate `background-color`/`transform` at `duration(fast)`; upstream renders a visible bar, the port renders an 8px hit area and the reference exposes no such element on the record side panel | add only if the port gains the grabber bar |

## Harness notes

* `dist/index.html` pins `integrity="sha384-…"` per CSS file. Patching a built stylesheet in
  place makes Chrome drop the sheet silently (`document.styleSheets` loses it, computed
  styles fall back to defaults). Recompute the hash, or rebuild with Trunk.
* The reference login is GraphQL `signIn` over `/metadata`; the port is REST
  `POST /auth/login-token` + `POST /auth/tokens`. A release binary built before the current
  core migrations cannot boot against the parity database
  (`migration 20260101000200 … missing in the resolved migrations`); use `target/debug/nudge-server`.
* A second server on a non-`:3000` port renders the shell and drawer but not the profile
  body buttons, so before/after runs must use the same port to be comparable.

## Gate

`cd rust && cargo fmt --all && cargo test -j 2 -p nudge-front-app -p nudge-front-ui`
on `4d9a095`: fmt clean, **0 compiler warnings**, `nudge-front-app` 241 passed / 0 failed,
`nudge-front-ui` 168 passed / 0 failed, `gen-tokens` 0 tests, process exit 0.
The first run was piped through `tail -40`, so its reported exit code belonged to `tail`
rather than `cargo`; the verdict above comes from a re-run that redirected the full log to a
file and echoed `$?` - capture gates this way, a truncated pipe cannot distinguish a green
suite from one that failed to compile.
