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

## The `nudge-server` build break was this branch's own wake slice, not main

The earlier note in this section blamed batch M. That attribution was wrong, and the correction
matters for the merge: `cargo fmt --all --check` measured against `main` at `fbb499cc` is clean
(0 diffs), and every one of the 39 diffs this branch carried sat in
`crates/server/src/workflow/{actions/exec,pending_wake_up,queue,repository,wake}.rs` — files this
branch edits. Nothing was inherited.

The stronger form of the same check, against `main` at `1441a87b`: `workflow/wake.rs` and
`workflow/pending_wake_up.rs` do not exist on main at all, main's `workflow/queue.rs` has no
`awaited_step_output` field, and main's `actions/exec.rs` has no `i64::try_from`. Every error the
merged tree reported therefore came from code that only this branch adds.

The RESUME plan described `feature/auth-flow-pages` as front-end only. It is not: the branch
carries the workflow wake/pending-wake-up server code (`crates/server/src/workflow/wake.rs`,
`crates/server/src/workflow/pending_wake_up.rs`, the wake half of
`crates/server/src/workflow/queue.rs`, and the `executor`/`dispatcher` wiring), so #208, #220 and
#222 all ride on this branch landing. The four compile errors were in that code:

- `crates/server/src/workflow/dispatcher.rs:495` and `:565` — `E0063 missing field
  awaited_step_output in initializer of WorkflowRunJobData`. Both initializers start a cold run,
  so `None` is the value that keeps `queue_job_id()` equal to `workflow_run_id`
  (`crates/server/src/workflow/queue.rs:133`), which is the invariant the dispatcher tests
  assert; the wake path is the one that must differ, and it is keyed `<runId>:wake:<wakeUpId>`.
- `crates/server/src/workflow/actions/exec.rs:1166` `js_date_to_epoch_ms` — `E0277 the trait
  bound i64: TryFrom<f64> is not satisfied`; float→int `TryFrom` is not stable. Twenty's own
  contract is the `Date` range: `delay.workflow-action.ts:127` produces
  `new Date(Date.now() + delayInMs).toISOString()`, and a `Date` past ±8.64e15 ms is `Invalid
  Date`. The port now filters to finite values within `JS_DATE_MAX_EPOCH_MS`
  (`crates/server/src/workflow/actions/exec.rs:1164`) and truncates the sub-millisecond part, so
  non-integral input keeps its `Math.trunc` answer and out-of-range, non-finite and unparseable
  input keeps answering `None`.
- The lib-test target then failed on three items in the same slice: a missing
  `RUN_STATUS_COMPLETED` import and an `Option<i64>`/`i64` mismatch in
  `crates/server/src/workflow/pending_wake_up.rs`, and the two `WorkflowRunJobData` initializers
  in `crates/server/src/workflow/queue.rs:740/751/805`.

Open, unchanged by all of the above: the `currentUser` status read still needs a
post-`e9de35a6` lane binary before the step rows can be re-captured two-sided.

For whoever integrates: `feature/workflow-wake` (tip `301041dd`) carries the same
`pending_wake_up.rs`, `wake.rs` and wake half of `queue.rs` from this branch, moved onto main
without these fixes. Its `workflow/queue.rs` declares `awaited_step_output` while its
`dispatcher.rs` initializers still omit it, its `actions/exec.rs` still uses the unstable
`i64::try_from(f64)`, and its `wake.rs` has no tests. That branch cannot build; this one is the
version that does, so the two must not both land.

## The wake pipeline on this branch, and what it does not yet cover

Wiring (all in files this lane owns):

- `crates/server/src/workflow/executor.rs:144` cancels a run's wake-ups when the run reaches a
  terminal status, and `:205` arms the wait of a step that returns a `wait`.
- `crates/server/src/workflow/dispatcher.rs:278` schedules the wake-ups that match a record
  event from inside `dispatch_record_events`, and `:705-706` spawns the wake-job consumer and the
  overdue sweeper when the dispatcher is installed with `consume = true`.
- `crates/server/src/workflow/wake.rs:455` `drain_workflow_wake_queue` claims up to
  `WORKFLOW_WAKE_CLAIMS_PER_TICK` (`:54`) wake jobs per tick, resolves each through
  `resolve_wake_job` (`:250`) and applies the outcome (`:490`); the sweeper
  (`crates/server/src/workflow/wake.rs:574`) requeues wake-ups whose `resumeAt` is more than
  `OVERDUE_GRACE_INTERVAL` in the past under the dedup id `overdue-pending-wake-up-<wakeUpId>`,
  every `WORKFLOW_WAKE_SWEEP_INTERVAL_SECONDS` (`:55`).
- The resume job is the run job with `awaited_step_output` set
  (`crates/server/src/workflow/wake.rs:407-415`), so a resumed run is keyed apart from a cold run
  of the same id.

Proven by `crates/server/src/workflow/wake.rs:608` `mod db_tests` (three tests, gated on
`NUDGE_TEST_DATABASE_URL` and the isolated redis, so they are skipped — not passed — without the
harness env): a TIME wait enqueues a wake job that the consumer resolves into a run job carrying
`{"success": true}`; the overdue sweeper requeues a wake job the consumer then resolves; and a
`person.updated` record event schedules the matching EVENT wake-up, whose resolved wait result
carries the readable record.

Not covered, and deliberately removed rather than left as uncalled code, because every upstream
caller lives outside this lane's files:

- the ANSWER condition's payload seam. Upstream writes it from the agent runner
  (`packages/twenty-server/src/modules/ai-agent-execution/services/agent-runner.service.ts:694`,
  `:910`, `:1271`) and reads the matching wake-up in
  `packages/twenty-server/src/modules/ai-agent-execution/pending-wake-up/services/pending-wake-up.service.ts:233-246`;
  the port has neither caller. Removed names, in case the AI lane wants them:
  `RESUME_PENDING_WAKE_UP_JOB_NAME`, `find_answer_wake_up`, `update_wake_up_payload`,
  `wake_up_step_payload`, `iso_from_millis` and the four `WAKE_OUTCOME_*` constants
  (all from `crates/server/src/workflow/pending_wake_up.rs`). `reschedule_answer_wait`
  (`crates/server/src/workflow/wake.rs:420`) is the ANSWER leg that does have a caller — it
  rearms an unanswered wait until its expiry — and it is the only reason
  `WakeDispatch::Rescheduled` exists.
- the message-queue side of `ResumePendingWakeUpJob`. Upstream routes it in
  `packages/twenty-server/src/modules/message-queue/distribution/...` and
  `queue/**`, which two other lanes own now; the port's wake queue is Redis-only and self-contained.
- the `pendingWakeUp` rows written by the AI plane. Those owners are entitlement-gated on the
  reference (`aiAgentsCount`), so no wake-up of a non-`WORKFLOW_STEP` owner can be captured
  two-sided here; `sweep_overdue_wake_ups` skips any row whose `ownerType` is not
  `WORKFLOW_STEP` (`crates/server/src/workflow/wake.rs:581`).


## Frontend residuals and hand-offs

2a. **`pages/utility.rs` no longer carries the onboarding gate this lane replaced.** The earlier
note in this section said the lane could not edit the file; batch M assigned `front-app/**` to
this lane, so the deletion landed here. `OnboardingStepGate`, its rule `step_gate_target`, the
document it queried (`ONBOARDING_STATUS_DOCUMENT`), the pending view it rendered (`UtilityPending`)
and the `step_gate_releases_only_users_past_the_step` test are gone from
`rust/crates/front-app/src/pages/utility.rs`. Nothing was lost: that component was never mounted
by any route, and its release rule was wrong — it sent a user to `HOME_TARGET` on *any* status
mismatch, while the live gate is
`rust/crates/front-app/src/auth_pages/steps.rs:179-192` `onboarding_route_target`, which sends a
user past the current step through `step_status_target` and only a `COMPLETED` user home. That
rule is pinned by the tests at `steps.rs:1335-1347`. `GatedStep` (`utility.rs:22-38`) stays —
`steps.rs:11` imports it and `:149-152` reads its `status_token` table, which is where the step
pages get their tokens. `onboarding_status_of` (`:56`) and `HOME_TARGET` (`:14`) also stay;
`auth_pages` imports both. The `use_navigate` import stays for `HomePage`, `InboxRedirect` and
`PageLayoutGate`.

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

## Capture round 2 (2026-12-03, this branch)

The batch N audit (`1fcbfcce`) invalidated 22 of the 24 DOM pairs above. `capture-auth-routes.mjs` and
`diff-auth-routes.mjs` were rebuilt to assert the landed URL, wait on a content predicate, classify a
mismatched pair as `unproven`, compare computed style and animations per role, and stamp the port
captures with the sha256 of the served wasm plus three batch N strings. Diagnosis, provenance and the
open rows are in `AUTH-FINDINGS-2.md`; the machine numbers are `AUTH-CAPTURE-2.md` / `diff.json`.

Measured guest matrix, 24 rows: 20 `routing-match` (every guest redirect to `/welcome` now proven on
both sides), 2 `delta` (`/verify-email`, the two content differences of item 4 above), 2 `unproven`
(`/invite-hash`, see item 6 — the port has no `INVITATION` row). Items 1, 2b, 2c, 3, 5 and the server
root table above are unaffected by this round; the authed legs still need a real reference session,
which is a credential-entry step for the user:
`node rust/parity/auth-flow/capture-auth-routes.mjs --side=reference --state=session --headed --login
--profile=<persistent dir> --cdp=9471`.
