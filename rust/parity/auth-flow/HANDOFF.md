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
   `rust/crates/server/src/metadata/api/service.rs:11385` lists it in `STUB_ROOTS`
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

## Server defect found while re-checking the authed captures (fixed on main, not yet in the lane's binary)

Measured 2026-12-03 against the three then-running port servers (`:3000`, `:3022`, `:3024` —
this branch changes no server file) with a freshly minted parity token; `:3040` refused:

```
POST /metadata {"query":"{ currentUser { id } }"}  →
errors[0].message = "error occurred while decoding column \"user_workspace_id\":
unexpected null; try decoding as an option"
```

Every selection failed, including a bare `id`, so this was not a field-level gap: the root is
`rust/crates/server/src/metadata/api/handlers.rs:2248` `current_user`, which builds the member
list through `workspace_member_rows` (`handlers.rs:2012`), whose second query decoded a
nullable column into a required `Uuid`:

```sql
SELECT rt."userWorkspaceId" AS user_workspace_id, r.id, r.label FROM core."roleTarget" rt …
WHERE rt."isSystemSideEffect" = false      -- no workspace filter, non-Option decode
```

`core."roleTarget"` is the reference's polymorphic target table: a row can point at a
userWorkspace, a workspace, an apiKey, a webhook or an application, and only the first sets
`"userWorkspaceId"`. The parity database holds one such row (`Bulk Event Webhook Role`, with
`workspaceId`, `webhookId` and `applicationId` set and `userWorkspaceId` NULL), and with no
workspace restriction in the query that single row 500s `currentUser` for every workspace.

main already carries the fix: `e9de35a6 Scope and harden the currentUser member role read`
makes `MemberRoleOwnerRow.user_workspace_id` an `Option<Uuid>` (`handlers.rs:1995`) and adds
`AND rt."workspaceId" = $1` to the query. What is still open is the consequence for this
lane's evidence: the captures under `port*.json` here were taken with a `nudge-server`
binary built before `e9de35a6`, so the port could not read any status and drew step content
where the reference drew its landing page. Rebuild the lane server from a post-`e9de35a6`
tree and re-run `capture-auth-routes.mjs --side=port` before treating the step rows as
port-side gaps — with the fix the expected port behaviour is the reference's (leave the
route for the landing page), because `onboarding_status`
(`rust/crates/server/src/auth/onboarding.rs:153`, deciding through
`resolve_onboarding_status` at `:86-109`) derives `COMPLETED` for this fixture
from `core."workspace"."activationStatus" = 'CREATED'` with no pending step variable.

## main's `nudge-server` does not compile, so the re-capture above is blocked

With `e54e3d83` (batch M) merged into this branch, `cargo build -j 2 -p nudge-server` fails in
the lib with four errors, none in a file this lane touches:

- `crates/server/src/workflow/dispatcher.rs:480` and `:549` — `E0063 missing field
  awaited_step_output in initializer of WorkflowRunJobData`. The field exists at
  `crates/server/src/workflow/queue.rs:125` (`Option<AwaitedStepOutput>`, serde-defaulted), and
  `wake.rs:433` sets it, so the two dispatcher initializers simply need `awaited_step_output: None,`.
- `crates/server/src/workflow/actions/exec.rs:1173` — `E0277 the trait bound i64:
  TryFrom<f64> is not satisfied` inside
  `number.as_f64().map(f64::trunc).and_then(|value| i64::try_from(value).ok())`. Float→int
  `TryFrom` is not stable, so the truncation needs an explicit finite check, e.g.
  `number.as_f64().and_then(|value| (value.is_finite() && value.abs() < 9.223_372_036_854_775_807.0).then(|| value.trunc() as i64))`.

Until those land, no lane can build a post-`e9de35a6` server, so the `currentUser` status read
stays unavailable to every capture on this branch and the step rows keep the port-side
"renders content" evidence described above.

Attribution: the broken lines come from two commits that say they were not gated —
`f24b860d WIP snapshot 2026-12-03: preserve lane work at the 5-session cap reduction (not
gate-verified, not for direct merge)` (dispatcher initializers, also the source of the 47
`cargo fmt --all --check` diffs in `crates/server/**` that every lane now inherits) and
`78d15d23 WIP snapshot 2026-12-03: preserve uncommitted lane work before worktree reclaim
(not gate-verified, not for direct merge)` (the `exec.rs` conversion). Both are ancestors of
`main` at `e54e3d83`.

## Frontend files this lane may not touch

2a. **`pages/utility.rs` still carries the onboarding gate this lane replaced.** This lane
repointed `/workspace-activation`, `/create/profile`, `/sync/emails`, `/invite-team`,
`/book-call` and `/plan-required` at `auth_pages`, so the gate component `OnboardingStepGate`
(`rust/crates/front-app/src/pages/utility.rs:124-156`), its rule `step_gate_target`
(`:44-49`) and the document it queries, `ONBOARDING_STATUS_DOCUMENT` (`:20-21`), have no
production caller — a wasm `cargo build -p nudge-front-app` prints three `never used`
warnings for them (`utility.rs:20`, `:44`, and the component's unread `step` field at
`:124`), and with the package's `--all-targets -- -D warnings` leg they are ERRORS: on a
bin-only crate an unused `pub` item is dead code for the non-test targets, so
`cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings` fails on exactly these
three (the `step_gate_releases_only_users_past_the_step` test at `:257-283` keeps the rule
alive for the TEST target only). **This lane's clippy leg is therefore red until someone
lands the deletion below**, because this lane cannot edit the file. `GatedStep` (`:26-42`) must stay:
`rust/crates/front-app/src/auth_pages/steps.rs:11` imports it and `:145-153` reads its
`status_token` table, which is where the step pages get their status tokens.
`onboarding_status_of` (`:67-72`) and `HOME_TARGET` (`:16`) also stay — `auth_pages` imports
both. Needed: delete `OnboardingStepGate`, `step_gate_target`, `ONBOARDING_STATUS_DOCUMENT`
and that test, plus whichever `use` lines they alone require (`:3` `use_navigate` stays —
`HomePage`, `InboxRedirect` and `PageLayoutGate` still call it).

2b. **The step pages cannot be verified two-sided yet.** `currentUser` answers
`onboardingStatus` (`rust/crates/server/src/metadata/api/handlers.rs:2248`, root at `:2291`)
but the reference
fixture user is `COMPLETED`, so all four gated steps redirect to the landing route on the
reference side (see the redirect-only note at the end of this file) and the port's step
content has no counterpart to diff against. The rendering here comes from the upstream
sources named in each component; it needs a re-capture against a workspace whose user is
mid-onboarding, which the read-only reference cannot give.

   The two fixtures are not in the same state, which is why the authed step rows differ by
   more than geometry: the port's parity user never gets a status read at all — `currentUser`
   over `/metadata` answers 500 for every selection, see the blocker section below, so
   `steps.rs` sees no status and renders the step. Neither upstream nor
   `rust/crates/front-app/src/auth_pages/steps.rs:179-190` bounces a user whose status is
   missing — only `COMPLETED` bounces. So the port renders the step and the reference renders
   the landing page, and the rule is nevertheless ported. Do not "fix" this by writing
   `COMPLETED` into the fixture: `postgres://…@127.0.0.1:5444/nudge_ui_parity` is shared by
   every parity server running right now (`:3000`, `:3015`, `:3022`, `:3024`, `:3060`,
   `:3077`), and flipping a user's status there changes what the other lanes capture.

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
(`rust/crates/front-app/src/auth.rs:459`) does not select `onboardingStatus`, so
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

5. **`/verify-email` does not bounce a signed-in, finished user.** Upstream's status rules
   send a `COMPLETED` user who opens `/verify-email` to the workspace landing route
   (`packages/twenty-front/src/modules/app/hooks/usePageChangeEffectNavigateLocation.ts:110-120`),
   and the measured reference does exactly that:
   `rust/parity/auth-flow/verify-email/reference.json` ends on the landing page while the
   port's authed capture stays on the failure card
   (`rust/parity/auth-flow/verify-email/port.json`, 91 nodes). The page is
   `rust/crates/front-app/src/pages/onboarding.rs:523`, outside this lane's ownership; the
   status read it needs is the same `currentUser { onboardingStatus }` used in item 2d.

6. **`/invite/:hash` with a signed-in user lands on sign-in, not on the workspace.** The
   port's `InvitePage` (`rust/crates/front-app/src/pages/onboarding.rs:806`) resolves the
   workspace through `/auth/workspace-from-invite-hash` and, when that fails, drops the
   visitor on the sign-in card — the measured authed pair is 76 nodes on `/welcome` against
   the reference's 1,613-node landing page
   (`rust/parity/auth-flow/invite-hash/port.json` vs `invite-hash/reference.json`). Two
   possible causes, neither answerable from this lane: the fixture hash in the capture URL is
   not a row in the parity database, or `getWorkspaceFromInviteHash` has no live resolver.
   Needs an invited user row in the parity fixture plus a re-capture with that hash.

   The guest pair diverges for the same reason and is not a fixture problem: the reference
   renders the invite card in place (`invite-hash/reference-guest.json`, `dom.finalUrl`
   `/invite/2cd863e7-a152-442a-b94d-aec2930bc819`, 1,237 nodes) while the port navigates the
   visitor to `/welcome` (`invite-hash/port-guest.json`, 76 nodes). Upstream keeps a guest on
   the route — `SignInUp` is the invite page when `isInvitedToWorkspace` holds — so the
   fallback at `pages/onboarding.rs:806` fires too eagerly: a failed
   `/auth/workspace-from-invite-hash` should still render the sign-in card with the invite
   heading (item 3), not redirect.

## Server roots behind the step pages (all in the forbidden `crates/server/**`)

Every op the step pages call resolves on the port, but most are shape-only. The table below
is the `STUB_ROOTS` list (`rust/crates/server/src/metadata/api/service.rs:11193`) with the
dispatch that answers them (`rust/crates/server/src/metadata/api/handlers.rs:266`
`name if stub_root(name).is_some() => stub_root(ctx)`), so each call returns the reference's
envelope with a null or empty payload and no row is written:

| root | stub entry | reference document |
| --- | --- | --- |
| `gettingStartedProgress` | `service.rs:11590` | `getting-started/graphql/queries/gettingStartedProgress.ts` |
| `updateGettingStarted` | `service.rs:12740` | `getting-started/graphql/mutations/updateGettingStarted.ts` |
| `listPlans` | `service.rs:11610` | `settings/billing/graphql/queries/listPlans.ts` |
| `activateWorkspace` | `service.rs:11775` | `workspace/graphql/mutations/activateWorkspace.ts` (`data: $input`) |
| `completeBookCallOnboardingStep` | `service.rs:11870` | `onboarding/graphql/mutations/completeBookCallOnboardingStep.ts` |
| `sendInvitations` | `service.rs:12515` | `workspace-invitation/graphql/mutations/sendInvitations.ts` (`emails`, `roleId`, not an input object) |
| `skipSyncEmailOnboardingStep` | `service.rs:12580` | `onboarding/graphql/mutations/skipSyncEmailOnboardingStep.ts` |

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
