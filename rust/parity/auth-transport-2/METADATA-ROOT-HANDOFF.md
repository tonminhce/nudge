# Metadata-root handoff for the auth transport block (2026-12-04)

Every REST path below is still the port's only working implementation of that step because the
matching root on `/metadata` is a `STUB_ROOTS` entry, not a dispatch arm. Verified from
`rust/parity/auth-transport-2/probe-root-class.json`, which resolves
`const STUB_ROOTS` at `rust/crates/server/src/metadata/api/service.rs:12361` against the arms in
`rust/crates/server/src/metadata/api/handlers.rs` (`:267` authenticated, `:1413-1447` public):

| root | port verdict | reference plane + signature | nested shape the frontend needs | REST caller that blocks the row |
| --- | --- | --- | --- | --- |
| `checkUserExists` | IMPLEMENTED, wrong behaviour | `Query(email: String!, captchaToken: String): CheckUserExist!` | `exists: Boolean!`, `availableWorkspacesCount: Float!`, `isEmailVerified: Boolean!` | `front-app/src/auth.rs:360` |
| `signUp` | STUB | `Mutation(email: String!, password: String!, captchaToken: String, locale: String, verifyEmailRedirectPath: String, affiliatePartnerName: String): AvailableWorkspacesAndAccessTokens!` | `tokens: AuthTokenPair!`, `availableWorkspaces: AvailableWorkspaces!` | `front-app/src/auth.rs:372` |
| `emailPasswordResetLink` | STUB | `Mutation(email: String!, workspaceId: UUID, captchaToken: String): EmailPasswordResetLink!` | `success: Boolean!` | `front-app/src/auth.rs:400` |
| `verifyEmailAndGetLoginToken` | STUB | `Mutation(emailVerificationToken: String!, email: String!, captchaToken: String, origin: String!): VerifyEmailAndGetLoginToken!` | `loginToken: AuthToken!`, `workspaceUrls: WorkspaceUrls!` | `front-app/src/pages/onboarding.rs:75` |
| `resendEmailVerificationToken` | STUB | `Mutation(email: String!, affiliatePartnerName: String, origin: String!): ResendEmailVerificationToken!` | `success: Boolean!` | `front-app/src/pages/onboarding.rs:76` |
| `validatePasswordResetToken` | STUB | **`Query`**`(passwordResetToken: String!): ValidatePasswordResetToken!` | `id: UUID!`, `email: String!`, `hasPassword: Boolean!` | `front-app/src/pages/onboarding.rs:77` |
| `updatePasswordViaResetToken` | STUB | `Mutation(passwordResetToken: String!, newPassword: String!): InvalidatePassword!` | `success: Boolean!` | `front-app/src/pages/onboarding.rs:78` |

`AuthToken` = `{token: String!, expiresAt: DateTime!}`, `WorkspaceUrls` =
`{customUrl: String, subdomainUrl: String!}`. Full machine-readable capture:
`ref-root-signatures.json` (Mutation plane), `ref-root-signatures-query.json` (Query plane),
`ref-root-shapes.json` (return types). Source: read-only `__type` introspection against
`http://127.0.0.1:3001/metadata`, no request carried a mutation.

Two rows are blocked on the reference having a **different plane** than the REST step implies:
`validatePasswordResetToken` and `checkUserExists` are Query fields, so a retarget must send them as
queries. The stub default answer also means a stubbed root cannot be told apart from a correct one
by shape alone — the differ's `op-extra`/`route-extra` legs only prove a name exists.

The only behaviour fix that does not need new wiring is `checkUserExists`: the reference answers
`{"exists": false}` for a malformed address, the port root errors `INVALID_INPUT`
("Email is not a valid email address") at `metadata/api/handlers.rs:1909`, while the REST route
matches the reference because `auth/routes.rs:70-74` guards with `service::normalize_email` before
querying. That guard has to move into the root before `front-app/src/auth.rs:360` can retarget —
otherwise the onboarding form (which gates only on a non-empty field, `front-app/src/auth.rs:107`)
turns "continue to password" into an error toast.

## What this lane cannot do

A real root needs two edits outside this lane's ownership: a dispatch arm in
`rust/crates/server/src/metadata/api/handlers.rs` and removal of the name from `const STUB_ROOTS` in
`rust/crates/server/src/metadata/api/service.rs:12361`. The handler bodies themselves already exist
on the REST side under `rust/crates/server/src/auth/**`, so the work is wiring plus the
`checkUserExists` guard, not new domain logic.

## The request shapes the parity tools read today, per caller

Answering the coordinator's question so the next move lands in one pass. Read from `origin/main`
(`43ef3131`), after `cdce8697` already moved the token minters:

| tool site | REST call it makes today | fields it reads | GraphQL shape that replaces it (proved live by `cdce8697`) |
| --- | --- | --- | --- |
| `rust/tools/mint-port-token.py:71`, `rust/tools/nudge-token.py` | already moved | — | `mutation signIn { signIn(email, password) { availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }` then `mutation ex { getAuthTokensFromLoginToken(loginToken, origin) { tokens { accessOrWorkspaceAgnosticToken { token } } } }` |
| `rust/tools/seed-parity-fixture.py:85-100` | already moved | — | same two mutations as row 1; no REST auth call left in this file |
| `rust/tools/access-group-parity.py:122/146/160` | `POST /auth/login-token`, `POST /auth/tokens`, `POST /auth/sign-up` | `loginToken`, `accessToken`, `201` + sign-up payload | `signIn` + `getAuthTokensFromLoginToken` for the pair; `signUp` is still a `STUB_ROOTS` entry, so this tool breaks if `/auth/sign-up` goes |
| `rust/tools/auth-e2e.sh` (48 `/auth` calls) + `e2e/account-tokens.inc.sh` (44), `e2e/two-factor.inc.sh` (29), `e2e/workspace-lifecycle.inc.sh` (31), `e2e/sso.inc.sh` (19), `e2e/impersonation-success.inc.sh` (9) | the whole suite drives the REST transport | `accessToken`, `refreshToken`, `loginToken`, `workspaceId`, `user.id`, `inviteHash` bodies | not portable until the roots exist; these are the legs the 27 blocked rows prove |
| `rust/tools/api-surface-diff.py:5524`, `:6519` | label only (`known_extra`, group description) | — | no request, so no shape needed |

Two things this table makes decidable: the differ no longer mints over REST for the token pair, but
`access-group-parity.py` and the entire e2e suite still do — so `/auth/login-token`, `/auth/tokens`,
`/auth/sign-up` and the four onboarding paths cannot be deleted without turning a green CI job red,
which is the measurement behind reporting those rows blocked rather than closed.

The reference's own credential root for that first step is
`getLoginTokenFromCredentials(email: String!, password: String!, captchaToken: String, locale: String,
verifyEmailRedirectPath: String, origin: String!): LoginToken!` (`ref-root-signatures.json`), while the
port exposes `signIn` returning the `AvailableWorkspaces` family. Both yield a login token; the port's
shape is the one the tools now depend on, so keep `signIn` and add `getLoginTokenFromCredentials`
alongside it if the ledger needs the reference name.

## Census of who still calls the two freed routes (measured on `origin/main` `43ef3131`)

`git grep -n` over `rust/tools` — 26 `/auth/login-token` sites in 10 files and 7 `/auth/tokens` sites in
6 files remain after `cdce8697` moved the seeder, the two minters and the differ:

| caller | `/auth/login-token` | `/auth/tokens` | what it reads back |
| --- | --- | --- | --- |
| `rust/tools/auth-e2e.sh` | `:129` `:132` `:216` `:234` | `:137` `:142` `:221` `:239` | `loginToken`, `accessToken`, `refreshToken`; `:129` is the wrong-password leg, `:216`/`:234` are the cookie-flow legs |
| `rust/tools/e2e/account-tokens.inc.sh` | `:70` `:73` `:204` `:228` | `:110` | `loginToken` for the verify-email and invite-acceptance legs |
| `rust/tools/e2e/two-factor.inc.sh` | `:46` `:81` `:107` `:115` `:136` `:152` | — | `loginToken` before each OTP leg |
| `rust/tools/e2e/impersonation-success.inc.sh` | `:45` | — | `loginToken` for the admin context |
| `rust/tools/access-group-parity.py` | `:122` | `:146` | `loginToken`, `accessToken` (and `:160` still posts `/auth/sign-up`) |
| `rust/tools/email-flow-e2e.py` | `:130` `:149` `:196` | `:156` `:201` | the token pair per mailbox scenario |
| `rust/tools/perf-mint-token.py` | `:46` | `:48` | the measured mint latency |
| `rust/tools/record-validation-live.py` | `:129` | `:140` | `accessToken` for the validation-rule legs |
| `rust/tools/user-shape-probe.py` | `:56` | `:68` | `accessToken` for the User-shape capture |
| `rust/tools/ui-parity-titles.mjs` | `:70` | — | the session used for the DOM title capture |
| `rust/tools/build-rest-route-artifact.py` | `:43` | `:44` | the REST→root mapping table itself (a label, not a request) |

So the coordinator's "the ports are free for you to drop" holds only for the four tools `cdce8697`
migrated. Deleting `.route("/auth/login-token", …)` / `.route("/auth/tokens", …)`
(`rust/crates/server/src/auth/routes.rs:23-24`) would break nine live instruments and 12 suite legs,
which is why both registrations stay on this tip and the two ledger rows are reported as
**blocked-with-caller**, not closed. The unblock list for the next round is the nine files above (the
`e2e/*.inc.sh` legs are the bulk: 11 of the 26 login-token sites).

