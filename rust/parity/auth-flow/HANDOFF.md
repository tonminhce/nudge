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

2b. **`/settings/legal/dpa` has no section in the port's settings router.**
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

2c. **Where `/dpa`'s redirect reads the onboarding status.** Upstream's status rules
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

5. **Onboarding-step gate components.** `rust/crates/front-app/src/pages/utility.rs`
   holds `OnboardingStepGate` / `GatedStep`, which this lane repoints away from in
   `app.rs` but does not edit. If the step routes need a shared redirect table, it lives
   there.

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
