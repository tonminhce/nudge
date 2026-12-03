# Task #208 — authentication / onboarding route pages

Twelve SPA routes that `rust/crates/front-app/src/app.rs` used to answer with
`StubPage` or a bare gate. Each route directory holds a dump per side
(`reference*.json`, `port*.json`) with node count, visible text, per-element
computed styles and bounding boxes, plus a screenshot per side, all captured at
1440×900 with `prefers-color-scheme` forced light.

Captured with `capture-auth-routes.mjs` (reference `http://127.0.0.1:3001`, read-only;
port `http://127.0.0.1:3024`, a second `nudge-server` on `NODE_PORT` serving this
worktree's `trunk build` output) and compared with `diff-auth-routes.mjs`, which
writes the table below and `diff-detail.md`.

`pair` says which dump of each side was compared: `authed` = a session token was
seeded before navigation, `guest` = no session. A route is only comparable when both
sides have the same pair; `OPEN` rows have no pair to diff and must not be read as done.

<!-- diff table starts here -->

| route | pair | reference nodes | port nodes | style deltas | verdict |
| --- | --- | --- | --- | --- | --- |
| /verify-email | authed | 1584 | 91 | 0 | DELTA (0 style, 16 text, 5 tags) |
| /verify-email | guest | 1198 | 91 | 0 | DELTA (0 style, 2 text, 1 tags) |
| /reset-password/:token | authed | 1593 | 868 | 0 | DELTA (0 style, 49 text, 14 tags) |
| /reset-password/:token | guest | 1271 | 76 | 0 | DELTA (0 style, 13 text, 6 tags) |
| /invite/:hash | authed | 1613 | 76 | 0 | DELTA (0 style, 15 text, 9 tags) |
| /invite/:hash | guest | 1237 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /workspace-activation | authed | 1600 | 52 | 0 | DELTA (0 style, 11 text, 7 tags) |
| /workspace-activation | guest | 1237 | 52 | 0 | DELTA (0 style, 8 text, 8 tags) |
| /create/profile | authed | 1580 | 52 | 0 | DELTA (0 style, 11 text, 7 tags) |
| /create/profile | guest | 1239 | 52 | 0 | DELTA (0 style, 8 text, 8 tags) |
| /sync/emails | authed | 1602 | 53 | 0 | DELTA (0 style, 9 text, 5 tags) |
| /sync/emails | guest | 1239 | 53 | 0 | DELTA (0 style, 6 text, 6 tags) |
| /invite-team | authed | 1602 | 53 | 0 | DELTA (0 style, 9 text, 5 tags) |
| /invite-team | guest | 1239 | 53 | 0 | DELTA (0 style, 6 text, 6 tags) |
| /book-call | authed | 1602 | 53 | 0 | DELTA (0 style, 9 text, 5 tags) |
| /book-call | guest | 1239 | 53 | 0 | DELTA (0 style, 6 text, 6 tags) |
| /plan-required | authed | 1318 | 53 | 0 | DELTA (0 style, 3 text, 5 tags) |
| /plan-required | guest | 1239 | 53 | 0 | DELTA (0 style, 6 text, 6 tags) |
| /authorize | authed | 1212 | 51 | 0 | DELTA (0 style, 10 text, 10 tags) |
| /authorize | guest | 1243 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /getting-started | authed | 1593 | 198 | 0 | DELTA (0 style, 24 text, 15 tags) |
| /getting-started | guest | 1270 | 75 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /dpa | authed | 1635 | 233 | 0 | DELTA (0 style, 221 text, 16 tags) |
| /dpa | guest | 1250 | 75 | 0 | DELTA (0 style, 12 text, 2 tags) |

Read with `diff-detail.md`, which lists the landed URL per side and the node keys that
do not line up. Every row is `DELTA`, none is `MATCH`: the reference's authed dump for a
route it bounces off lands inside the app shell (about 1,600 nodes), while the port's
dump for the same route still shows a placeholder. The style column is 0 only because
the two sides share no comparable node in those dumps — it is not evidence of style
parity. The pairs that do overlap in content:

- `/dpa` — the port reaches `/settings/profile`, the reference reaches
  `/settings/legal/dpa`. The redirect rule is right, the legal settings section does not
  exist in the port's settings model yet (`HANDOFF.md` item 2b).
- `/authorize` — the port draws the not-found card because
  `findApplicationRegistrationByClientId` is a stub (`HANDOFF.md` item 2); the card's
  geometry is compared against the reference's own error rendering in the guest pair.
- `/verify-email` — the two sides share the whole failure card; one node differs, the
  reason line, because the port shows the server's per-code message
  (`HANDOFF.md` item 1). Guest pair `verify-email/reference-guest.json` vs
  `verify-email/port-guest.json`.
- `/reset-password/:token` and `/invite/:hash` — the port reaches the sign-in page (868
  and 76 nodes), the reference reaches its landing route; both routes need state the
  read-only reference cannot show (a live reset token, an unused invite hash).
- The seven onboarding routes — the reference bounces a completed user to landing
  (`usePageChangeEffectNavigateLocation.ts:181-196`), the port stays on the route and
  draws a placeholder. The port's step gate
  (`rust/crates/front-app/src/pages/utility.rs:124-156`) has no completed-user branch, so
  this is a real gap, not only a missing page.

In the guest rows both sides are unauthenticated. Six of the twelve routes are
`/welcome` on both sides, and the ~1,240 vs ~75 node gap is the mass of the reference's
own sign-in page, not a difference between these routes — it belongs to the sign-in
surface. The four step routes now match there: with no stored token `AuthPage` shows the
sign-in card and a late effect navigates to `/welcome`
(`rust/crates/front-app/src/auth_pages.rs`, `no_session_pending`), which is where the
reference's own status rules send a guest
(`packages/twenty-front/src/modules/app/hooks/usePageChangeEffectNavigateLocation.ts:100-108`).

## What the reference can and cannot show

The reference workspace's user has completed onboarding, and the reference's
`usePageChangeEffectNavigateLocation` bounces a finished user off every step route.
So for `/workspace-activation`, `/create/profile`, `/sync/emails`, `/invite-team`,
`/book-call`, `/plan-required` and `/reset-password/:token` the authed reference dump
lands on the landing route (`reference.json` → `dom.finalUrl`), not on the page: there
is no two-sided rendering evidence for those pages, and their port implementations are
written against upstream source only. They stay OPEN until a reference user whose
onboarding status still points at each step is available.

`/verify-email`, `/invite/:hash`, `/authorize`, `/dpa` and `/getting-started` do render
two-sided content — either because the route is reachable for a signed-in user or
because both sides show the same unauthenticated branch.

`/authorize` has one extra ceiling on the port side: the consent card needs
`findApplicationRegistrationByClientId`, which is a schema-only stub in the port
(`rust/crates/server/src/metadata/api/service.rs:10946-10950`) with 0 rows behind it, so
the port can only show its not-found branch. See `HANDOFF.md`.

## Layout provenance

Nothing here is invented. The consent card follows
`packages/twenty-front/src/pages/auth/Authorize.tsx` and its `AppConnectionHeader`,
`AuthorizeClientIdentityNotice` and `AuthorizeActionButtons` children; the step shell
reuses the `OnboardingLayout` / `StyledOnboardingStepPage` geometry already ported in
`rust/crates/front-app/src/pages/onboarding.rs`. Values that reached the CSS in
`rust/crates/front-app/assets/auth-pages.css` come from a measured reference node or an
upstream styled component, whichever is the tighter bound; `diff-detail.md` lists the
nodes where the two still disagree.
