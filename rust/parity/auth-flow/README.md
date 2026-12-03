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

Scope note: this branch is not front-end only. Alongside the twelve routes it carries the
workflow wake / `pendingWakeUp` server slice under `rust/crates/server/src/workflow/`
(`wake.rs`, `pending_wake_up.rs`, the wake half of `queue.rs`, plus the `executor` and
`dispatcher` wiring), so tasks #208, #220 and #222 all land or fail with this branch. That
slice and the ceiling on what it can prove are written up in `HANDOFF.md`.

<!-- diff table starts here -->

| route | pair | reference nodes | port nodes | style deltas | verdict |
| --- | --- | --- | --- | --- | --- |
| /verify-email | authed | 1584 | 91 | 0 | DELTA (0 style, 16 text, 5 tags) |
| /verify-email | guest | 1198 | 91 | 0 | DELTA (0 style, 2 text, 1 tags) |
| /reset-password/:token | authed | 1593 | 869 | 0 | DELTA (0 style, 47 text, 11 tags) |
| /reset-password/:token | guest | 1271 | 76 | 0 | DELTA (0 style, 13 text, 6 tags) |
| /invite/:hash | authed | 1613 | 76 | 0 | DELTA (0 style, 15 text, 9 tags) |
| /invite/:hash | guest | 1237 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /workspace-activation | authed | 1600 | 64 | 0 | DELTA (0 style, 18 text, 6 tags) |
| /workspace-activation | guest | 1237 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /create/profile | authed | 1580 | 86 | 0 | DELTA (0 style, 15 text, 9 tags) |
| /create/profile | guest | 1239 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /sync/emails | authed | 1602 | 126 | 0 | DELTA (0 style, 29 text, 7 tags) |
| /sync/emails | guest | 1239 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /invite-team | authed | 1602 | 80 | 0 | DELTA (0 style, 13 text, 8 tags) |
| /invite-team | guest | 1239 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /book-call | authed | 1602 | 68 | 0 | DELTA (0 style, 12 text, 8 tags) |
| /book-call | guest | 1239 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /plan-required | authed | 1318 | 83 | 0 | DELTA (0 style, 11 text, 7 tags) |
| /plan-required | guest | 1239 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /authorize | authed | 1212 | 51 | 0 | DELTA (0 style, 10 text, 10 tags) |
| /authorize | guest | 1243 | 76 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /getting-started | authed | 1593 | 203 | 0 | DELTA (0 style, 23 text, 14 tags) |
| /getting-started | guest | 1270 | 75 | 0 | DELTA (0 style, 12 text, 2 tags) |
| /dpa | authed | 1635 | 234 | 0 | DELTA (0 style, 221 text, 16 tags) |
| /dpa | guest | 1250 | 75 | 0 | DELTA (0 style, 12 text, 2 tags) |

Read with `diff-detail.md`, which lists the landed URL per side and the node keys that
do not line up. Every row is `DELTA`, none is `MATCH`. Two things drive that, and they are
different in kind:

- **The sides do not land on the same page.** In ten of the twelve authed pairs the reference
  sits inside its app shell (`/objects/probes`, ~1,600 nodes) while the port sits on the
  captured route (51–203 nodes). In the guest rows both sides usually leave the route for
  `/welcome`, but the reference draws its full sign-in page (~1,240 nodes) and the port draws
  its compact card (75–76 nodes). The style column is 0 wherever the two dumps share no
  comparable node — it is not evidence of style parity.
- **The port cannot read a signed-in status at all.** `currentUser` over `/metadata` answered
  500 for every selection on every port server whose binary predates `e9de35a6`, so the
  `COMPLETED` branch of `rust/crates/front-app/src/auth_pages/steps.rs:179-190` never
  fired here. A signed-in capture therefore shows step content where the
  reference shows its landing route. The rule is ported and unit-pinned; it is not
  live-verifiable on this branch yet, because the lane server binary has not been rebuilt
  from a post-`e9de35a6` tree. The build break that used to block that rebuild was this
  branch's own workflow wake code, not main: main compiles and measures fmt-clean at
  `fbb499cc`. See `HANDOFF.md`, "The `nudge-server` build break was this branch's own wake
  slice, not main".

The pairs that do overlap:

- `/verify-email` guest — both sides stay on the route and share the whole failure card;
  one node differs, the reason line, because the port shows the server's per-code message
  (`HANDOFF.md` item 1). `verify-email/reference-guest.json` vs `verify-email/port-guest.json`.
- `/authorize` authed — both sides stay on `/authorize`. The port draws its not-found card
  because `findApplicationRegistrationByClientId` is a stub (`HANDOFF.md` item 2); the
  reference draws the real consent card, so the 10 text / 10 tag keys are the missing
  registration, not layout.
- `/reset-password/:token` authed — the port answers the invalid token by navigating to the
  workspace (`pages/onboarding.rs:652-656`, 869 nodes of app shell) while the reference
  bounced its completed user first. Different reasons for leaving the route.
- `/dpa` authed — the port reaches `/settings/profile`, the reference reaches
  `/settings/legal/dpa`. The redirect rule is right, the legal settings section does not
  exist in the port's settings model yet (`HANDOFF.md` item 2c); the 221 text keys are two
  different settings tabs.
- `/invite/:hash` guest — the reference renders the invite card in place
  (`invite-hash/reference-guest.json`, finalUrl `/invite/<hash>`) while the port sends the
  visitor to `/welcome`: `InvitePage` falls back to sign-in when
  `/auth/workspace-from-invite-hash` fails (`pages/onboarding.rs:806`, `HANDOFF.md` item 6).
- The ten `/welcome`-vs-`/welcome` guest rows — with no stored token `AuthPage` shows the
  sign-in card and a late effect navigates to `/welcome`
  (`auth_pages.rs:359`, `steps.rs:185`, target `SIGN_IN_TARGET` = `/welcome` at `auth_pages.rs:36`), which is where the
  reference's own status rules send a guest
  (`packages/twenty-front/src/modules/app/hooks/usePageChangeEffectNavigateLocation.ts:100-108`).
  The ~1,240 vs ~75 node gap there is the mass of the reference's sign-in page, a surface
  this lane does not own.

## What the reference can and cannot show

The reference workspace's user has completed onboarding, and the reference's
`usePageChangeEffectNavigateLocation` bounces a finished user off every step route.
So for `/workspace-activation`, `/create/profile`, `/sync/emails`, `/invite-team`,
`/book-call`, `/plan-required` and `/reset-password/:token` the authed reference dump
lands on the landing route (`reference.json` → `dom.finalUrl`), not on the page: there
is no two-sided rendering evidence for those pages, and their port implementations are
written against upstream source only. They stay OPEN until a reference user whose
onboarding status still points at each step is available.

Every one of those step routes reads `currentUser { onboardingStatus }` before rendering, so
the port side of the authed pair is also affected by the server blocker above: with a status
it cannot decode, `steps.rs` falls through to the step content instead of following the
completed-user rule. Once the resolver is fixed, the expected port behaviour is the
reference's — leave the route for the landing page — and this row becomes a URL comparison
rather than a content diff.

`/getting-started` and `/authorize` are two-sided against a ceiling of a different kind: the
port answers both operations from `STUB_ROOTS` (`rust/crates/server/src/metadata/api/service.rs:11385`,
`:11590`) so `gettingStartedProgress` yields an empty step list and
`findApplicationRegistrationByClientId` yields a null registration. The port's
`/getting-started` therefore draws the static stack shell (203 nodes) with no step rows; the
reference's dump for the same route is its landing page because that user is completed, so
the stack has never had a two-sided capture on either ground.

`/verify-email` (guest), `/authorize` (authed) and `/dpa` are the three routes where both
sides render something of their own; everything else is either a redirect on one side or the
shared `/welcome` sign-in surface.

`/authorize` has one extra ceiling on the port side: the consent card needs
`findApplicationRegistrationByClientId`, which is a schema-only stub in the port
(`rust/crates/server/src/metadata/api/service.rs:11385`) with 0 rows behind it, so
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
