# #228 — repoint the frontend auth transport from REST `/auth/*` to the GraphQL roots

Plan only. No product code in `front-app` was changed for this row; the transport stays on REST
until the metadata-plane half lands. Shapes come from the live reference, not from the port.

## What blocked the edit, and what now blocks it

`rust/parity/auth-transport/verb-matrix.txt` (repro `python3 rust/parity/auth-transport/probe.py`)
records the port's own refusals on the core plane:

```
== PORT /metadata
  query{findWorkspaceFromInviteHash(inviteHash:"0123456789abcdef"){id}}      -> ERR  Missing authentication token
  mutation{signUp(email:"nobody@example.com",password:"x"){__typename}}      -> ERR  Missing authentication token
```

**That block is stale deployment evidence, re-measured 2026-12-03.** `def539ff` ("Answer the public
auth roots and validate the command-menu root on /metadata") is an ancestor of `origin/main`, and the
guard `is_public_metadata_root_field` at
`rust/crates/server/src/metadata/api/handlers.rs:1415` already lists `signUp`, `signUpInWorkspace`,
`findWorkspaceFromInviteHash`, `emailPasswordResetLink`, `validatePasswordResetToken`,
`updatePasswordViaResetToken`, `verifyEmailAndGetLoginToken`. Re-running the same three documents
against three live servers: a binary started 06:15 local (`:3000`) and one built 13:27 (`:3026`),
both before `def539ff`, reproduce the refusals; a binary built 15:49 from the shipped tree (`:3142`)
answers all three anonymously. So the plane gate is not the blocker.

The blocker is now resolver depth, captured both sides in
`rust/parity/auth-transport/public-root-anonymous-pair.json` (11 roots, anonymous,
invalid-by-construction arguments, reference read-only): 7 of 11 roots answer on the port as an
all-null shell where the reference answers with its domain error or a real value —

| root | reference | port `:3142` |
| --- | --- | --- |
| `validatePasswordResetToken` | `FORBIDDEN` / `Token is invalid` | `{id: null, email: null, hasPassword: null}` |
| `findWorkspaceFromInviteHash` | `BAD_USER_INPUT` / `Workspace does not exist` | all-null shell |
| `signUpInWorkspace` | `BAD_USER_INPUT` / `Password too weak` | `{loginToken: null, workspace: null}` |
| `verifyEmailAndGetLoginToken` | `FORBIDDEN` / `INVALID_TOKEN` | `{loginToken: null, workspaceUrls: null}` |
| `updatePasswordViaResetToken` | `FORBIDDEN` / `Token is invalid` | `{success: null}` |
| `emailPasswordResetLink` | `{success: true}` | `{success: null}` |
| `checkWorkspaceInviteHashIsValid` | `{isValid: false}` | `{isValid: null}` |

and one root is still behind the gate: `resendEmailVerificationToken` answers `UNAUTHENTICATED` on
the port where the reference answers `BAD_USER_INPUT` / `EMAIL_VERIFICATION_NOT_REQUIRED` (its name
is absent from `PUBLIC_AUTH_ROOT_FIELDS`). `signIn` and `getAuthTokensFromLoginToken` already match
the reference's `UNAUTHENTICATED` refusals for invalid credentials, and `checkUserExists` matches on
shape, so those three need no stub work here — the repoint must not paper over them either.

## Reference shapes actually captured

`rust/parity/auth-transport/reference-graphql-auth-shapes.json` — `__type(name:"Query")` (162
fields) and `__type(name:"Mutation")` (299 fields) over `POST /metadata` on the running reference,
plus `__type(name:<returnType>)` for every payload object. Capture commands and the read bounds are
in the artifact's own `captureCommand` / `readBounds` keys. The reference's client documents, which
fix the selection sets, are in the upstream checkout:

| port call site | today | reference root (captured) | client document that selects it |
| --- | --- | --- | --- |
| `front-app/src/auth.rs:358-366` | `POST /auth/check-user`, reads `exists` | `Query.checkUserExists(email: String!, captchaToken: String) -> CheckUserExist!` | `auth/graphql/queries/checkUserExists.ts:3-11` (`exists`, `availableWorkspacesCount`, `isEmailVerified`) |
| `auth.rs:368-396` | `POST /auth/sign-up`, reads `accessToken`, `workspaceId` | `Mutation.signUpInWorkspace(email!, password!, workspaceInviteHash, workspacePersonalInviteToken, captchaToken, workspaceId, locale, verifyEmailRedirectPath) -> SignUp!` | `auth/graphql/mutations/signUpInWorkspace.ts:3-34` (`loginToken { ...AuthTokenFragment }`, `workspace { id workspaceUrls { subdomainUrl customUrl } }`) |
| `auth.rs:397-406` | `POST /auth/email-password-reset-link` | `Mutation.emailPasswordResetLink(email!, workspaceId: UUID, captchaToken) -> EmailPasswordResetLink! {success}` | `auth/graphql/mutations/emailPasswordResetLink.ts:3-17` |
| `pages/onboarding.rs:505-510` | `POST /auth/resend-email-verification-token` | `Mutation.resendEmailVerificationToken(email!, affiliatePartnerName, origin) -> ResendEmailVerificationToken! {success}` | `auth/graphql/mutations/resendEmailVerificationToken.ts:3-17` |
| `onboarding.rs:597-615` | `POST /auth/verify-email`, reads `loginToken.token`, `workspace.id` | `Mutation.verifyEmailAndGetLoginToken(emailVerificationToken!, email!, captchaToken, origin!) -> VerifyEmailAndGetLoginToken!` | `auth/graphql/mutations/verifyEmailAndGetLoginToken.ts:3-24` (`loginToken { ...AuthTokenFragment }`, `workspaceUrls { ...WorkspaceUrlsFragment }`) |
| `onboarding.rs:680-695` | `POST /auth/validate-password-reset-token`, reads `email`, `hasPassword` | `Query.validatePasswordResetToken(passwordResetToken!) -> ValidatePasswordResetToken! {id, email, hasPassword}` | `auth/graphql/queries/validatePasswordResetToken.ts:3-11` |
| `onboarding.rs:735-752` | `POST /auth/update-password-via-reset-token`, reads a success flag | `Mutation.updatePasswordViaResetToken(passwordResetToken!, newPassword!) -> InvalidatePassword! {success}` | `auth/graphql/mutations/updatePasswordViaResetToken.ts:3-12` |
| `onboarding.rs:870-890` | `POST /auth/workspace-from-invite-hash`, reads `workspace_exists` | `Query.findWorkspaceFromInviteHash(inviteHash!) -> WorkspaceFromInviteHash! {id, displayName, logo, allowImpersonation}` | `workspace/graphql/queries/getWorkspaceFromInviteHash.ts:3-12` |

Fragments: `auth/graphql/fragments/authFragments.ts:4` (`AuthTokenFragment on AuthToken`),
`users/graphql/fragments/workspaceUrlsFragment.ts:4` (`WorkspaceUrlsFragment on WorkspaceUrls`).

Two mapping traps the captured shapes settle:

1. The reference has no `accessToken` field. `AuthTokenPair` is
   `{accessOrWorkspaceAgnosticToken: AuthToken!, refreshToken: AuthToken!}` and `AuthToken` is
   `{token: String!, expiresAt: DateTime!}`, so the session token is
   `tokens.accessOrWorkspaceAgnosticToken.token` (or `loginToken.token` on the `SignUp` /
   `VerifyEmailAndGetLoginToken` paths). `Mutation.signUp` returns
   `AvailableWorkspacesAndAccessTokens`, which is the sign-in-after-reset shape; the sign-up page's
   own root is `signUpInWorkspace`, which returns `SignUp {loginToken, workspace { id }}` — that is
   the one carrying a workspace id, so `auth.rs:368-396` maps to `signUpInWorkspace`, not `signUp`.
2. Three roots take a non-null `origin` (`verifyEmailAndGetLoginToken`, and `origin!` on
   `getLoginTokenFromCredentials` / `getAuthTokensFromOTP` /
   `verifyEmailAndGetWorkspaceAgnosticToken` when those are reached). The app already computes it:
   `crate::app::current_origin()` is passed to `getPublicWorkspaceDataByDomain` at
   `auth.rs:350`.

## Change list, gated on the server-side depth fix

1. `auth.rs:358-366` — replace `post_json(&server_url(), "/auth/check-user", …)` with
   `execute_metadata("CheckUserExists", CHECK_USER_EXISTS_DOCUMENT, json!({"email": email}), …)`;
   the read of `response["exists"]` is unchanged, and the document adds
   `availableWorkspacesCount` and `isEmailVerified` because the reference client selects them.
2. `auth.rs:368-396` — same swap for `signUpInWorkspace`; `Session.token` comes from
   `loginToken.token`, `Session.workspace_id` from `workspace.id`. Keep the two `ok_or_else`
   messages, they are the user-visible failure text.
3. `auth.rs:397-406` — `emailPasswordResetLink`, select `{ success }`, keep the current
   `map(|_| ())` behaviour.
4. `pages/onboarding.rs:75-79` — the five `*_REST_PATH` constants become operation names plus
   documents, mirroring how `SIGN_IN_MUTATION` is declared at `onboarding.rs:54`. The five exec
   sites (`onboarding.rs:505-510`, `597-615`, `680-695`, `735-752`, `870-890`) then go through
   `execute_metadata`, which is what `sign_in_after_reset` (`onboarding.rs:402-412`) already uses.
5. `onboarding.rs:1151-1166` — these five assertions pin the REST path literals. They move to the
   operation names/documents in the same commit; they are not deleted and not loosened, and the
   replacement keeps the same strictness (full literal, not a substring).
6. `verify-email` reads `data["workspace"]["id"]` at `onboarding.rs:613-618` while the reference
   document nests the id under `workspaceUrls` (`WorkspaceUrlsAndId { workspaceUrls, id }`): the
   selection must include `workspaceUrls { subdomainUrl customUrl }` to keep that read valid, or the
   read moves to `workspaceUrls.id`. Pick by what the acceptance leg measures after the swap; do not
   change both blind.

Not in scope here: the 50 `/auth/*` paths that have consumers only in `rust/tools` (they are the
instrument's own traffic), the SSO redirect routes (`auth/sso.rs:120-135`), and the OTP routes
(`auth/two_factor.rs:1845-1853`). Plane and verbs are already correct per
`verb-matrix.txt`, so this row does not re-open endpoint placement, and `signIn` /
`getAuthTokensFromLoginToken` run real upstream logic — no stub may answer them.

## What has to be measured after the edit

- Re-run `python3 rust/parity/auth-transport/probe.py` and diff the `== REFERENCE` / `== PORT`
  blocks; the 37 `route-extra` rows in `rust/UI_PARITY.md` are the denominator to move.
- A live sign-in/sign-up round trip against the port on a non-UTC `TZ` so the `#285` timezone
  resolution is exercised on the same path, and a `verifyEmailAndGetLoginToken` capture for the
  `workspaceUrls` decision in item 6.
