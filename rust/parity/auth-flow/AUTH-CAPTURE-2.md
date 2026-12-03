# Auth capture 2 — state-controlled two-sided capture

Generated 2026-12-03T06:40:06.252Z. 24 rows: 0 match, 0 style-match, 20 routing-match, 2 delta, 2 unproven.

Port build: 12ebefb4942b02ec (sha256 of the served wasm, first 16).

A row is **match** only when both sides landed on the same path, both verdicts are `page`, and the
computed-style leg compared at least one element pair with zero deltas. **style-match** means the visible
text and every paired role/computed style agree, and the only leftovers are class-name or wrapper differences
from Emotion hashing vs the port's stable classes — a naming difference, not a rendered one. **routing-match**
means both sides redirect to the same target — the redirect is the contract, the target page is not diffed.
**unproven** means no like-for-like pair exists; it is never a pass.
The icon leg compares the `tabler-icon-*` glyph names present on each page: a swapped glyph is a visible
difference and is scored, while the wrapper class it hangs on is not a second finding.

| route | state/theme | reference landed | port landed | nodes ref→port | pairs | text deltas | icon deltas | role deltas | animation deltas | structural residuals | verdict |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| /verify-email | guest/light | /verify-email | /verify-email | 1198→91 | 18+3r | 0 | 2 | 0 | 0 | 19 | **DELTA** — visible difference in 2 visible text node + 2 icon glyph |
| /verify-email | guest/dark | /verify-email | /verify-email | 1198→91 | 18+3r | 0 | 2 | 0 | 0 | 19 | **DELTA** — visible difference in 2 visible text node + 2 icon glyph |
| /reset-password-token | guest/light | /welcome | /welcome | 1271→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /reset-password-token | guest/dark | /welcome | /welcome | 1271→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /invite-hash | guest/light | /invite/<redacted> | /welcome | 1237→76 | 0 | 0 | 0 | 0 | 0 | 0 | **UNPROVEN** — sides do not compare the same page (reference page /invite/<redacted> vs port redirect-contract /welcome) |
| /invite-hash | guest/dark | /invite/<redacted> | /welcome | 1237→76 | 0 | 0 | 0 | 0 | 0 | 0 | **UNPROVEN** — sides do not compare the same page (reference page /invite/<redacted> vs port redirect-contract /welcome) |
| /workspace-activation | guest/light | /welcome | /welcome | 1237→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /workspace-activation | guest/dark | /welcome | /welcome | 1237→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /create/profile | guest/light | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /create/profile | guest/dark | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /sync/emails | guest/light | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /sync/emails | guest/dark | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /invite-team | guest/light | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /invite-team | guest/dark | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /book-call | guest/light | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /book-call | guest/dark | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /plan-required | guest/light | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /plan-required | guest/dark | /welcome | /welcome | 1239→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /authorize | guest/light | /welcome | /welcome | 1243→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /authorize | guest/dark | /welcome | /welcome | 1243→76 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /getting-started | guest/light | /welcome | /welcome | 1270→75 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /getting-started | guest/dark | /welcome | /welcome | 1270→75 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /dpa | guest/light | /welcome | /welcome | 1250→75 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |
| /dpa | guest/dark | /welcome | /welcome | 1250→75 | 0 | 0 | 0 | 0 | 0 | 0 | **ROUTING-MATCH** — both sides redirect to the same target; content of that target is a different surface, not diffed here |

## Computed-style pairs (heading / primary CTA / card surface)

### /verify-email — guest/light
- heading: match — "Email Verification Failed"
  - font 20.02px/600 family=Inter, sans-serif color=color(display-p3 0.2 0.2 0.2)
  - port  20.02px/600 family=Inter, sans-serif color=color(display-p3 0.2 0.2 0.2)
  - radius=0px/0px padding=0px/0px
  - animation=animated-ease-in-animatedEaseInFadeIn-f5jqen4 0.3s:linear / port=animated-ease-in-animatedEaseInFadeIn-f5jqen4 0.3s:linear
- primaryCta: match — "Resend email"
  - font 13px/600 family=Inter, sans-serif color=color(display-p3 1 1 1)
  - port  13px/600 family=Inter, sans-serif color=color(display-p3 1 1 1)
  - radius=16px/16px padding=0px 12px/0px 12px
  - animation=none 0s:ease / port=none 0s:ease
- card: match — "Email Verification FailedWe encountered an issue verifying parity@refhq.invalidTry with another emailResend email"
  - font 13px/400 family=Inter, sans-serif color=color(display-p3 0.2 0.2 0.2)
  - port  13px/400 family=Inter, sans-serif color=color(display-p3 0.2 0.2 0.2)
  - radius=0px/0px padding=0px/0px
  - animation=none 0s:ease / port=none 0s:ease

### /verify-email — guest/dark
- heading: match — "Email Verification Failed"
  - font 20.02px/600 family=Inter, sans-serif color=color(display-p3 0.922 0.922 0.922)
  - port  20.02px/600 family=Inter, sans-serif color=color(display-p3 0.922 0.922 0.922)
  - radius=0px/0px padding=0px/0px
  - animation=animated-ease-in-animatedEaseInFadeIn-f5jqen4 0.3s:linear / port=animated-ease-in-animatedEaseInFadeIn-f5jqen4 0.3s:linear
- primaryCta: match — "Resend email"
  - font 13px/600 family=Inter, sans-serif color=color(display-p3 0.09 0.09 0.09)
  - port  13px/600 family=Inter, sans-serif color=color(display-p3 0.09 0.09 0.09)
  - radius=16px/16px padding=0px 12px/0px 12px
  - animation=none 0s:ease / port=none 0s:ease
- card: match — "Email Verification FailedWe encountered an issue verifying parity@refhq.invalidTry with another emailResend email"
  - font 13px/400 family=Inter, sans-serif color=color(display-p3 0.922 0.922 0.922)
  - port  13px/400 family=Inter, sans-serif color=color(display-p3 0.922 0.922 0.922)
  - radius=0px/0px padding=0px/0px
  - animation=none 0s:ease / port=none 0s:ease

## Per-row detail

### /verify-email — guest/light — delta
- reason: visible difference in 2 visible text node + 2 icon glyph
- landed: reference `/verify-email` · port `/verify-email`
- node delta: -1107 (1198 → 91)
- reference-only text node: div#there is an issue with your token. please try again.
- port-only text node: div#invalid email verification token
- icon glyph difference (scored as visible): reference `alert-triangle` vs port `circle-x`
- icon glyphs paired and style-compared: `mail-x`, `x`
- reference-only class-keyed wrappers (not scored): div.f5jqen4, div.s137lsmv, div.progress, div.countdown, div.icon, div.actions, button.button closeButton, span.content, span.icon
- port-only class-keyed wrappers (not scored): div.onboarding-fade-in, div.onboarding-circular-icon, div.t-toast-progress, div.t-toast-countdown, div.t-toast-icon, div.t-toast-actions, button.t-toast-dismiss, span.t-toast-dismiss-content, span.t-toast-dismiss-icon
- text-less/class-less nodes counted but not paired: {"path":{"reference":7,"port":8}}

### /verify-email — guest/dark — delta
- reason: visible difference in 2 visible text node + 2 icon glyph
- landed: reference `/verify-email` · port `/verify-email`
- node delta: -1107 (1198 → 91)
- reference-only text node: div#there is an issue with your token. please try again.
- port-only text node: div#invalid email verification token
- icon glyph difference (scored as visible): reference `alert-triangle` vs port `circle-x`
- icon glyphs paired and style-compared: `mail-x`, `x`
- reference-only class-keyed wrappers (not scored): div.f5jqen4, div.s137lsmv, div.progress, div.countdown, div.icon, div.actions, button.button closeButton, span.content, span.icon
- port-only class-keyed wrappers (not scored): div.onboarding-fade-in, div.onboarding-circular-icon, div.t-toast-progress, div.t-toast-countdown, div.t-toast-icon, div.t-toast-actions, button.t-toast-dismiss, span.t-toast-dismiss-content, span.t-toast-dismiss-icon
- text-less/class-less nodes counted but not paired: {"path":{"reference":7,"port":8}}

### /invite-hash — guest/light — unproven
- reason: sides do not compare the same page (reference page /invite/<redacted> vs port redirect-contract /welcome)
- landed: reference `/invite/<redacted>` · port `/welcome`

### /invite-hash — guest/dark — unproven
- reason: sides do not compare the same page (reference page /invite/<redacted> vs port redirect-contract /welcome)
- landed: reference `/invite/<redacted>` · port `/welcome`
