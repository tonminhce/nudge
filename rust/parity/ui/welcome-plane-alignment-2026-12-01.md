# Welcome plane alignment (2026-12-01)

Branch `feature/animation-tokens`. Measured with the parity harness
(`rust/tools/ui-parity-scenarios.mjs` welcome selectors) via
`rust/tools/capture-nudge-welcome.mjs`, which captures the Nudge side with
`ui-parity-harness.mjs` and diffs against the stored
`welcome-reference.json` reference capture, so the reference capture is not
rewritten. Nudge served at http://127.0.0.1:3023 with
`NUDGE_FRONTEND_DIST` pointing at the trunk build, dark theme forced through
the app's own `nudge.theme` storage key so both captures share a scheme.

Reference DOM and style evidence: `parity/ui/reference-welcome-dom-2026-12-01.json`
(live `twenty-ref` welcome markup and computed styles, Chrome for Testing
158.0.8127.88, read-only).

## Differences: 136 → 57

Closed by these port changes:

| reference value | port change | file:line |
| --- | --- | --- |
| badge root is a `SPAN` | `Avatar` renders `<span>` like upstream Base UI instead of `<div>` | `front-ui/src/components/avatar.rs:198` |
| brand container `position: static`, inset `auto`, one child | brand markup gains the inner container; `.auth-brand` static | `front-app/src/auth.rs:152`, `front-app/assets/style.css:242` |
| brand inner `position: relative`, `margin: 16px 0` | new `.auth-brand-inner` rule | `style.css:243` |
| badge wrap anchored `right/bottom: -12px` | restored from the explicit `inset` form | `style.css:246` |
| badge wrap and brand `text-align: start` | added to the wrap and the brand | `style.css:242,246` |
| heading wrap `display: block`, no min-height, `margin: 40px 0 0` | `.auth-heading` rewritten, text spacing moved to `.auth-heading-inner` | `style.css:265,266` |
| heading text `margin: 0`, `text-align: center` | `.auth-heading-text` updated | `style.css:267` |
| form `margin: 0`, `min-width: 0`, `min-height: 0` | spacing moved to `.auth-form-wrap` (`24px 0`) and `.auth-form-inner` (`16px 0 32px`) | `style.css:268,269,270` |
| footer `margin: 0` | dropped the `56px` top margin | `style.css:296` |
| submit row `position: relative` | added to `.auth-submit-row` | `style.css:272` |
| field's first child is a `DIV`, input is a flex item | email input wrapped in `.auth-input-wrap` (`display: flex`) | `auth.rs:174`, `style.css:274` |
| card `padding-top: 0`, no transform, `text-align: start`; layout centers like the reference | `.auth-card` and `.auth-layout` aligned to the reference container | `style.css:216,240` |
| email input focused, no `autofocus` attribute | focus moved to an effect with a `NodeRef` (the port's existing idiom) | `auth.rs:142,175` |
| card carries no `aria-label` | removed | `auth.rs:148` |
| logo link uses the UA link color | `.auth-logo` no longer hardcodes `rgb(0, 0, 238)` | `style.css:245` |

After these changes the two captures line up to within 0.0156px on every
rectangle (brand `y=268.484375`, heading `y=388.484375`, form `y=484.5`,
footer `y=616.5`).

## Remaining 57, by group

1. Badge letter and its color, 23 items. The reference badge shows `M`
   (the initial of `My Workspace`), the port shows `N` (`Nudge`). The width
   difference (11.875px vs 9.84375px) is the glyph advance: the same span in
   the reference's own font measures `M=11.875px` and `N=9.84375px`. The
   color difference (crimson vs tomato) is the avatar hue: upstream hashes
   the workspace initial (`stringToThemeColor`), so `M → crimson` and
   `N → tomato`. The token values themselves are not off — a full diff of the
   port token sheets against `twenty-ui` `theme-light.css`/`theme-dark.css`
   shows all 996 upstream tokens byte-identical, with 13 port-only layout
   tokens.
2. Heading text, 12 items. `Welcome, My Workspace.` vs `Welcome, Nudge.`
   drives the width and x of the heading wrap and text.
3. Layout element mapping, 14 items. The harness maps the reference page
   container (`.swdi819`, a 1440x900 `DIV` holding brand, heading, form and
   footer) against the port's `.auth-card` (a 440px `SECTION`). The port
   keeps an extra card level inside `.auth-layout`, which now carries the
   reference container's geometry (100vh, padding 40, centered column).
4. Footer link targets, 2 items. The reference points at twenty.com legal
   pages; the port routes to its own `/privacy-policy` and `/terms`.

Gates: `cargo fmt --check`, `cargo check`, `cargo clippy -- -D warnings`
clean; `cargo test` 187 + 158 passed. New assertions:
`front-app/src/main.rs:193` (welcome plane rules) and
`front-ui/src/components/avatar.rs:271-272` (span root, no div).

## Re-measurement and seed rule (2026-12-01, welcome-plane-2 lane)

Re-captured both sides from a fresh trunk build served on :3023 against the read-only
`twenty-ref` on :3001. Baseline `parity/ui/welcome-baseline-*` and final
`parity/ui/welcome-after-2026-12-01-*` both report 57 differences, and the final capture matches
the working-copy `parity/ui/welcome-*` set byte for byte, so the group breakdown above still holds.

Container chain measured in `parity/ui/welcome-shell-probe-2026-12-01.json`:

| element | reference | port |
| --- | --- | --- |
| page container | `.swdi819` DIV 1440x900, static, pad 40, flex 1 1 0%, min-h auto | `.auth-layout` DIV 1440x900, relative, pad 40, flex 0 1 auto, min-h 0 |
| content column | `.swdi819 > div` | `.auth-card` SECTION 440x363 at x=500 y=268.484375 |
| brand outer | `.f5jqen4` 48x80, static, mar 0 | `.auth-brand` 48x80, static, mar 0 (x=696 y=268.484375 both) |
| brand inner | `.si03ohs` 48x48, relative, mar 16px 0, min-h 0 | `.auth-brand-inner` identical |
| badge wrap | `.sztoge` 28x28, absolute (x=728 y=316.484375) | `.auth-workspace-badge-wrap` identical |

The `position`/`min-height` delta therefore sits on the page container, not the brand, and the
footer margin is `0px` on both sides.

Port change in this lane: the badge now passes the workspace display name and a separate colour
seed, mirroring upstream `getWorkspaceAvatarColorSeed` = `getAvatarInitial`
(`front-app/src/auth.rs:58`, `:166-167`), instead of handing the initial to `name`. The visible
hue is unchanged (`N` hashes to tomato either way); the rule is what tracks a real workspace name.
Locked by `front-app/src/auth.rs:480` and `front-app/src/main.rs:193`. This lane's gates:
`cargo fmt --check`, `cargo check -p nudge-front-app` and `cargo clippy -p nudge-front-app
--all-targets` clean, `cargo test -p nudge-front-app --bin nudge-front-app` 190 passed.

Open items with file:line are recorded in `rust/UI_PARITY.md`, section "Welcome plane difference
profile (2026-12-01)": hardcoded workspace name (`auth.rs:174`, `auth.rs:330`), harness `layout`
mapping versus `.auth-layout`, and the two footer links (`auth.rs:287`, `auth.rs:289`) that hit the
wildcard route (`app.rs:310`) and render `NotFoundPage` (`pages.rs:736`).
