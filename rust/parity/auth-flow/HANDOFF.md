# Task #208 — auth / onboarding route pages: items outside this lane's ownership

Each row is an OPEN task: the change has not been made here, only located. File:line
point at the code as it stands on this branch (`feature/auth-flow-pages`, main merged
in). Reference paths are Twenty 2.61.0 at
`/Users/tonminh-mac/Documents/GitHub/twenty-2610`.

## Server

1. **Verify-email token error copy.** The port's page renders whatever the server
   returns for the failed verification, and the strings differ per code:
   `rust/crates/server/src/auth/account_tokens.rs:334` (`"Invalid email verification
   token"`), `:340` (`"Email verification token expired"`), `:348` (`"Email missing in
   email verification token context"`). The reference collapses three codes into one
   user-facing message —
   `packages/twenty-server/src/engine/core-modules/email-verification/email-verification.exception.ts:24-28`:
   `INVALID_TOKEN`, `INVALID_APP_TOKEN_TYPE`, `TOKEN_EXPIRED` →
   `There is an issue with your token. Please try again.`; the remaining codes map to
   `Email verification is not required.` / `Email is required.` /
   `Email is already verified.` / `Invalid email address.` /
   `Too many requests. Please try again later.` (same file, lines 22-37).
   Measured pair: `rust/parity/auth-flow/verify-email/reference-guest.json` vs
   `rust/parity/auth-flow/verify-email/port-guest.json` — one text node differs, every
   other node in the card matches.

2. **`findApplicationRegistrationByClientId` is a schema-only stub.**
   `rust/crates/server/src/metadata/api/service.rs:10946-10950` lists it in `STUB_ROOTS`
   with return type `PublicApplicationRegistration`, so the query answers with the right
   shape and a null payload, and `core."applicationRegistration"` holds 0 rows in the
   parity workspace. Consequence: the `/authorize` consent card cannot render on the
   port for any `client_id`, so the card is currently only one-sided (reference) —
   `rust/parity/auth-flow/authorize/reference.json`. The port branch that does render is
   the not-found/error card, pinned against the reference's own error rendering in
   `rust/parity/auth-flow/authorize/reference-guest.json`.
   Needed to close the row: a real resolver (or a seeded registration row) behind that
   root, plus the reference's fields for one client — `clientName`, `verifyClientStates`,
   `scopes`, `isAuthorized`, `redirectUris`.

## Frontend files this lane may not touch

2a. **`pages/utility.rs` now has dead onboarding-gate code.** This lane repointed
`/workspace-activation`, `/create/profile`, `/sync/emails`, `/invite-team`, `/book-call`
and `/plan-required` at `auth_pages`, so `GatedStep` (
`rust/crates/front-app/src/pages/utility.rs:26-42`), `step_gate_target` (`:44-49`),
`ONBOARDING_STATUS_DOCUMENT` (`:20-21`) and `OnboardingStepGate` (`:124-156`) have no
production caller left, and `cargo clippy -p nudge-front-app --all-targets -- -D warnings`
fails on them. Needed: delete those four items plus the `use` lines they alone require
(`:3` `use_navigate` stays — `HomePage`, `InboxRedirect` and `PageLayoutGate` still call it)
and the `step_gate_releases_only_users_past_the_step` test (`:257-283`), which pins the
deleted rule; `GatedStep::status_token` is still used by `auth_pages/steps.rs`, so keep the
enum or move only its token table. `onboarding_status_of` (`:67-72`) and `HOME_TARGET`
(`:16`) stay — `auth_pages` imports both.

2b. **The step pages cannot be verified two-sided yet.** `currentUser` answers
`onboardingStatus` (`rust/crates/server/src/metadata/api/handlers.rs:2274`) but the reference
fixture user is `COMPLETED`, so all four gated steps redirect to the landing route on the
reference side (see the redirect-only note at the end of this file) and the port's step
content has no counterpart to diff against. The rendering here comes from the upstream
sources named in each component; it needs a re-capture against a workspace whose user is
mid-onboarding, which the read-only reference cannot give.

2c. **`/settings/legal/dpa` has no section in the port's settings router.**
`/dpa` resolves the right path (upstream
`packages/twenty-front/src/modules/app/hooks/usePageChangeEffectNavigateLocation.ts:211-212`
maps `AppPath.Dpa` → `getSettingsPath(SettingsPath.LegalDpa)`), but
`SettingsSection::ALL` (`rust/crates/front-core/src/access_context.rs:188-200`) has 12
entries and no legal/DPA one, so `parse_settings_section`
(`rust/crates/front-app/src/settings.rs:47`) fails and the settings page falls back to
its default tab. Measured: the port's authed `/dpa` capture lands on
`/settings/profile` while the reference lands on `/settings/legal/dpa`
(`rust/parity/auth-flow/dpa/port.json` vs `dpa/reference.json`). Needed: a legal section
in the settings model plus the DPA page body.

2d. **Where `/dpa`'s redirect reads the onboarding status.** Upstream's status rules
(`usePageChangeEffectNavigateLocation.ts:144-176`) run before the `/dpa` rule and use the
already-loaded current user, so an in-progress user who opens `/dpa` goes to their step,
not to the legal page. The port's `fetch_current_user` query
(`rust/crates/front-app/src/auth.rs:461`) does not select `onboardingStatus`, so
`rust/crates/front-app/src/auth_pages.rs` issues one extra
`query CurrentUserOnboardingStatus { currentUser { onboardingStatus } }` to reproduce the
same ordering. Adding `onboardingStatus` to the `fetch_current_user` selection would drop
that round-trip; the behaviour is equivalent as written.

3. **`/invite/:hash` heading.** `rust/crates/front-app/src/pages/onboarding.rs:843-847`
   renders a plain `<AuthPage />` after the invite lookup succeeds, so the page shows the
   generic welcome line built at `rust/crates/front-app/src/auth.rs:67`
   (`"Welcome, {display_name}."`). The reference renders a distinct invite heading —
   text node `Join My Workspace team` at depth 9 in
   `rust/parity/auth-flow/invite-hash/reference-guest.json`. Upstream source:
   `packages/twenty-front/src/pages/auth/SignInUp.tsx` and the
   `isInvitedToWorkspace` branch of its `AuthLayout` content.

4. **`/verify-email` error branch surfaces the server message verbatim.**
   `rust/crates/front-app/src/pages/onboarding.rs:576-578` sets the toast to
   `Err(message)` from the REST call. Once item 1 lands this is correct; if the server
   copy is meant to stay internal, the mapping belongs here instead. Note this page also
   calls the port's REST `/auth/verify-email`, while the reference issues the GraphQL
   mutation `VerifyEmailAndGetLoginToken` — the reference document bodies are in
   `rust/parity/frontend/reference-graphql-documents.json`.

5. **Onboarding-step gate components.** See item 2a — the shared redirect table now lives
   in `rust/crates/front-app/src/auth_pages/steps.rs` (`OnboardingRoute`, `next_status`,
   `onboarding_route_target`); the `pages/utility.rs` copies are unreferenced.

## Server roots behind the step pages (all in the forbidden `crates/server/**`)

Every op the step pages call resolves on the port, but most are shape-only. The table below
is the `STUB_ROOTS` list (`rust/crates/server/src/metadata/api/service.rs:10755`) with the
dispatch that answers them (`rust/crates/server/src/metadata/api/handlers.rs:254`
`name if stub_root(name).is_some() => stub_root(ctx)`), so each call returns the reference's
envelope with a null or empty payload and no row is written:

| root | stub entry | reference document |
| --- | --- | --- |
| `gettingStartedProgress` | `service.rs:11152` | `getting-started/graphql/queries/gettingStartedProgress.ts` |
| `updateGettingStarted` | `service.rs:12302` | `getting-started/graphql/mutations/updateGettingStarted.ts` |
| `listPlans` | `service.rs:11172` | `settings/billing/graphql/queries/listPlans.ts` |
| `activateWorkspace` | `service.rs:11337` | `workspace/graphql/mutations/activateWorkspace.ts` (`data: $input`) |
| `completeBookCallOnboardingStep` | `service.rs:11432` | `onboarding/graphql/mutations/completeBookCallOnboardingStep.ts` |
| `sendInvitations` | `service.rs:12077` | `workspace-invitation/graphql/mutations/sendInvitations.ts` (`emails`, `roleId`, not an input object) |
| `skipSyncEmailOnboardingStep` | `service.rs:12142` | `onboarding/graphql/mutations/skipSyncEmailOnboardingStep.ts` |

`gettingStartedProgress` returning an empty step list is what makes `/getting-started` render
an empty stack: the reference fills it from the AI-workspace-onboarding service
(`modules/getting-started/hooks/useGettingStartedProgress.ts`), which has no port counterpart.

Two roots the step pages deliberately do NOT call, because Twenty 2.61.0 has no such operation
(`grep -rl upgradeFreeTrial packages/twenty-server/src` and the equivalent for
`completeInviteTeamOnboardingStep` both return nothing): the invite and plan CTAs advance the
status client-side (`onboarding/hooks/useSetNextOnboardingStatus.ts` writes
`currentUserState` and navigates), and the trial upgrade goes through a Stripe checkout session
(`pages/onboarding/UpgradeFreeTrial.tsx:328-336`). `/plan-required`'s checkout leg therefore
needs the billing REST transport (`/billing/auth/checkout-session`), which the port does not
mount — the port has no billing settings section at all
(`rust/crates/front-core/src/access_context.rs:188-200` lists 12 sections, none for billing).

`/getting-started` also hides two upstream legs that are not ported: the trial countdown digits
(`components/GettingStartedPageContent.tsx:124-137`, driven by
`currentWorkspace.currentBillingSubscription` plus `useSubscriptionStatus`) and the animated
step stack with its prev/next ticks (`components/GettingStartedStepStack.tsx`,
`utils/getGettingStartedAdjacentSteps.ts`). This lane renders the static stack geometry only
(44px rows, 6px overlap, 720px content width, `spacing 20/10/12` page padding).

## Environment / recipe notes for whoever re-runs this lane's captures

- The port bundle is built with `trunk build` into
  `rust/crates/front-app/dist` and served by a second `nudge-server` on `NODE_PORT=3024`
  with `NUDGE_FRONTEND_DIST` pointed at that directory (not `PORT`). The server reads
  files from disk per request, so a rebuild needs no restart.
- Two upstream assets are vendored because the SPA fallback would otherwise answer a
  route request with HTML:
  `rust/crates/front-app/assets/images/integrations/oauth-modal-header.png` and
  `twenty-logo.svg`.
- The consent card's hover tooltip on the verified-app line is carried by a `title`
  attribute (`rust/crates/front-app/src/auth_pages.rs`, `verified_notice_hint`); the
  reference uses a rendered tooltip portal, which the DOM dump does not capture until
  hover.
- `rust/crates/front-app/src/main.rs` carries the module declaration — `nudge-front-app`
  is a binary-only crate, so the test leg is `cargo test -p nudge-front-app --bins`, not
  `--lib`, and there is no `lib.rs` line to add.
- Redirect-only rows: for the reference's completed user, `/workspace-activation`,
  `/create/profile`, `/sync/emails`, `/invite-team`, `/book-call`,
  `/plan-required` and `/reset-password/:token` all bounce to the landing route, so
  their rendered content has no two-sided capture and stays OPEN regardless of what the
  port draws. Reference evidence:
  `rust/parity/auth-flow/<route>/reference.json` (`dom.finalUrl`).
