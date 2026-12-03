# REST auth census — the 37 port-only `/auth/*` route-extra rows

Ledger source: `rust/parity/backend/api-surface-diff-2026-12-03-batchM.json`, `kind == "route-extra"`
(37 rows, all under `/auth`). Measured 2026-12-03 against the live read-only reference
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` and the local port on `127.0.0.1:3000`.

This document is a census, not a change list: no route was removed, added, or reordered here.

## How each path was measured

1. **Reference REST**: authed `GET` and `HEAD` for every path (`GET`/`HEAD` only — a `POST` to an
   auth endpoint is mutation-shaped and the reference is read-only). Raw capture:
   `rust/parity/backend/rest-routes/captures/ref-auth-404-sample.txt`; machine-readable statuses:
   `rust/parity/backend/rest-routes/probes/auth-census-probe.json`. All 37 answer the Nest cannot-route envelope with 404 and no route
   under any method the differ tried, which is the `reference cannot route /auth/<path> for any method`
   note carried in each ledger row:

   ```json
   {"message":"Cannot GET /auth/me","error":"Not Found","statusCode":404}
   ```

   `Content-Type: application/json; charset=utf-8`, `Content-Length`, weak `ETag`, `Vary: Origin`,
   `X-Powered-By: Express` on the refusal.
2. **Upstream HTTP surface under `/auth`**: the pinned upstream
   `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/controllers/` declares
   `@Controller(ApiPath.Auth)` on `sso-auth.controller.ts:53` and prefixed children on
   `google-auth.controller.ts:23`, `microsoft-auth.controller.ts:22`,
   `google-apis-auth.controller.ts:36`, `microsoft-apis-auth.controller.ts:36`,
   `oauth-propagator.controller.ts:25`, plus `connection-provider-oauth.controller.ts:40`
   (`${ApiPath.Auth}/apps`) and `connection-provider-custom.controller.ts:36`. Every sub-route is an
   identity-provider redirect (`saml/…`, `oidc/…`, `redirect`, `callback`, `get-access-token`). None of
   the 37 census paths appears there.
3. **Where the capability really lives**: the auth resolvers are decorated `@MetadataResolver()`
   (`auth/auth.resolver.ts:153`, `user/user.resolver.ts:105`,
   `two-factor-authentication/two-factor-authentication.resolver.ts:86`,
   `role/role.resolver.ts:75`), so their roots are served by the reference's `/metadata` GraphQL
   endpoint, not by an HTTP route. Existence was probed live on `/metadata` with queries whose
   arguments are invalid by construction (`mutation{name(zzzInvalidArg:1)}`), which fail validation
   before any resolver runs, so no row can be written. Raw probe output:
   `rust/parity/backend/rest-routes/probes/auth-graphql-roots.txt`, `…/auth-mutation-roots.txt`, `…/auth-census-extra.txt`.
   The negative control in the same battery (`authRolesProbeThatDoesNotExist`,
   `authMutationProbeThatDoesNotExist`) correctly returns `Cannot query field`, so a present-root
   verdict in this table is not the probe failing open.
4. **Port consumer**: literal-path grep over `rust/crates`, `rust/tools`, `rust/parity`, excluding the
   registering module `rust/crates/server/src/auth/`.

## Classification key

- **(a)** the capability exists upstream, but as a `/metadata` GraphQL root rather than an HTTP route —
  the real root is named per row with its upstream `file:line`.
- **(b)** the capability does not exist upstream at all — the row then names the in-repo consumer that
  needs the port-only route.
- **(c)** unverifiable with a read-only reference.

Every one of the 37 rows lands in **(a)**: the reference answers `404` on the REST path and serves the
same operation as a GraphQL root on `/metadata`. No row is (b) or (c). Two rows carry a correction
against the earlier artifact — see the last section.

## The 37 paths

| # | port-only REST path | reference REST (authed GET, measured) | real upstream surface | upstream file:line | root evidence | port registration | port handler | in-repo consumer |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `/auth/check-user` | 404 Not Found | `Query checkUserExists` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:205` | reference `/metadata`: Query `checkUserExists` present | `rust/crates/server/src/auth/routes.rs:21` | `check_user` | front-app/src/auth.rs:359 · tools/build-rest-route-artifact.py:39 |
| 2 | `/auth/sign-up` | 404 Not Found | `Mutation signUp` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:547` | reference `/metadata`: Mutation `signUp` present | `rust/crates/server/src/auth/routes.rs:22` | `sign_up` | front-app/src/auth.rs:371 · tools/seed-parity-fixture.py:290 · tools/parity-compare.py:294,511 · tools/email-flow-e2e.py:100 · tools/access-group-parity.py:160 · tools/api-surface-diff.py:1798 |
| 3 | `/auth/login-token` | 404 Not Found | `Mutation getLoginTokenFromCredentials` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:248` | reference `/metadata`: Mutation `getLoginTokenFromCredentials` present | `rust/crates/server/src/auth/routes.rs:23` | `login_token` | tools/mint-port-token.py · tools/seed-parity-fixture.py:88 · tools/email-flow-e2e.py:130,149,196 · tools/user-shape-probe.py:56 · tools/access-group-parity.py:122 · tools/api-surface-diff.py:3578 |
| 4 | `/auth/tokens` | 404 Not Found | `Mutation getAuthTokensFromLoginToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:857` | reference `/metadata`: Mutation `getAuthTokensFromLoginToken` present | `rust/crates/server/src/auth/routes.rs:24` | `auth_tokens` | tools/mint-port-token.py · tools/nudge-token.py:39 · tools/email-flow-e2e.py:156,201 · tools/user-shape-probe.py:68 · tools/access-group-parity.py:146 |
| 5 | `/auth/token` | 404 Not Found | `Mutation renewToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:1138` | reference `/metadata`: Mutation `renewToken` present | `rust/crates/server/src/auth/routes.rs:25` | `renew_token` | tools/reference-command-menu-items-probe.py:81 |
| 6 | `/auth/sign-out` | 404 Not Found | `Mutation signOut` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:1158` | reference `/metadata`: Mutation `signOut` present | `rust/crates/server/src/auth/routes.rs:26` | `sign_out` | none found outside `crates/server/src/auth/` |
| 7 | `/auth/me` | 404 Not Found | `Query currentUser` | `twenty-2610/packages/twenty-server/src/engine/core-modules/user/user.resolver.ts:149` | reference `/metadata`: Query `currentUser` present | `rust/crates/server/src/auth/routes.rs:27` | `me` | none found outside `crates/server/src/auth/` |
| 8 | `/auth/roles` | 404 Not Found | `Query getRoles` | `twenty-2610/packages/twenty-server/src/engine/metadata-modules/role/role.resolver.ts:101` | reference `/metadata`: Query `getRoles` accepted — corrects the `no root roles operation` note in `rust/parity/backend/rest-route-surface-2026-12-02.json` | `rust/crates/server/src/auth/routes.rs:28` | `roles` | none found outside `crates/server/src/auth/` |
| 9 | `/auth/api-keys` | 404 Not Found | `Mutation createApiKey` | `twenty-2610/packages/twenty-server/src/engine/core-modules/api-key/api-key.resolver.ts:77` | reference `/metadata`: Mutation `createApiKey` present | `rust/crates/server/src/auth/routes.rs:29` | `create_api_key` | none found outside `crates/server/src/auth/` |
| 10 | `/auth/api-keys/token` | 404 Not Found | `Mutation generateApiKeyToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:1203` | reference `/metadata`: Mutation `generateApiKeyToken` present | `rust/crates/server/src/auth/routes.rs:30` | `api_key_token` | none found outside `crates/server/src/auth/` |
| 11 | `/auth/api-keys/revoke` | 404 Not Found | `Mutation revokeApiKey` | `twenty-2610/packages/twenty-server/src/engine/core-modules/api-key/api-key.resolver.ts:122` | reference `/metadata`: Mutation `revokeApiKey` present | `rust/crates/server/src/auth/routes.rs:31` | `revoke_api_key` | none found outside `crates/server/src/auth/` |
| 12 | `/auth/verify-email` | 404 Not Found | `Mutation verifyEmailAndGetLoginToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:333` | reference `/metadata`: Mutation `verifyEmailAndGetLoginToken` present | `rust/crates/server/src/auth/account_tokens.rs:58` | `verify_email_login_token` | front-app/src/pages/onboarding.rs:75,1071 · tools/email-flow-e2e.py:136 |
| 13 | `/auth/resend-email-verification-token` | 404 Not Found | `Mutation resendEmailVerificationToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/email-verification/email-verification.resolver.ts:33` | reference `/metadata`: Mutation `resendEmailVerificationToken` present | `rust/crates/server/src/auth/account_tokens.rs:59` | `resend_email_verification_token` | front-app/src/pages/onboarding.rs:76,1074 · tools/email-flow-e2e.py:143 |
| 14 | `/auth/email-password-reset-link` | 404 Not Found | `Mutation emailPasswordResetLink` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:1246` | reference `/metadata`: Mutation `emailPasswordResetLink` present | `rust/crates/server/src/auth/account_tokens.rs:63` | `email_password_reset_link` | front-app/src/auth.rs:399 · tools/email-flow-e2e.py:162 |
| 15 | `/auth/validate-password-reset-token` | 404 Not Found | `Query validatePasswordResetToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:1291` | reference `/metadata`: Query `validatePasswordResetToken` present | `rust/crates/server/src/auth/account_tokens.rs:67` | `validate_password_reset_token` | front-app/src/pages/onboarding.rs:77,1078 · tools/email-flow-e2e.py:189 |
| 16 | `/auth/update-password-via-reset-token` | 404 Not Found | `Mutation updatePasswordViaResetToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:1275` | reference `/metadata`: Mutation `updatePasswordViaResetToken` present | `rust/crates/server/src/auth/account_tokens.rs:71` | `update_password_via_reset_token` | front-app/src/pages/onboarding.rs:78,1082 · tools/email-flow-e2e.py:181,191 |
| 17 | `/auth/workspace-invitations` | 404 Not Found | `Mutation sendInvitations` | `twenty-2610/packages/twenty-server/src/engine/core-modules/workspace-invitation/workspace-invitation.resolver.ts:146` | reference `/metadata`: Mutation `sendInvitations` present | `rust/crates/server/src/auth/account_tokens.rs:75` | `send_invitations + find_workspace_invitations` | tools/email-flow-e2e.py:211 |
| 18 | `/auth/workspace-invitations/resend` | 404 Not Found | `Mutation resendWorkspaceInvitation` | `twenty-2610/packages/twenty-server/src/engine/core-modules/workspace-invitation/workspace-invitation.resolver.ts:94` | reference `/metadata`: Mutation `resendWorkspaceInvitation` present | `rust/crates/server/src/auth/account_tokens.rs:79` | `resend_workspace_invitation` | none found outside `crates/server/src/auth/` |
| 19 | `/auth/workspace-invitations/delete` | 404 Not Found | `Mutation deleteWorkspaceInvitation` | `twenty-2610/packages/twenty-server/src/engine/core-modules/workspace-invitation/workspace-invitation.resolver.ts:82` | reference `/metadata`: Mutation `deleteWorkspaceInvitation` present | `rust/crates/server/src/auth/account_tokens.rs:83` | `delete_workspace_invitation` | none found outside `crates/server/src/auth/` |
| 20 | `/auth/workspace-invitations/accept` | 404 Not Found | `Mutation signUpInWorkspace` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:612` | reference `/metadata`: `Cannot query field "acceptWorkspaceInvitation"` — the port handler mirrors `signUpInWorkspace`, which exists | `rust/crates/server/src/auth/account_tokens.rs:87` | `accept_workspace_invitation` | none found outside `crates/server/src/auth/` |
| 21 | `/auth/workspace-invite-hash-valid` | 404 Not Found | `Query checkWorkspaceInviteHashIsValid` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:227` | reference `/metadata`: Query `checkWorkspaceInviteHashIsValid` present | `rust/crates/server/src/auth/account_tokens.rs:91` | `workspace_invite_hash_valid` | none found outside `crates/server/src/auth/` |
| 22 | `/auth/workspace-from-invite-hash` | 404 Not Found | `Query findWorkspaceFromInviteHash` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:237` | reference `/metadata`: Query `findWorkspaceFromInviteHash` present | `rust/crates/server/src/auth/account_tokens.rs:95` | `workspace_from_invite_hash` | front-app/src/pages/onboarding.rs:79,1086 |
| 23 | `/auth/otp/provision` | 404 Not Found | `Mutation initiateOTPProvisioning` | `twenty-2610/packages/twenty-server/src/engine/core-modules/two-factor-authentication/two-factor-authentication.resolver.ts:110` | reference `/metadata`: Mutation `initiateOTPProvisioning` present | `rust/crates/server/src/auth/two_factor.rs:1845` | `provision` | none found outside `crates/server/src/auth/` |
| 24 | `/auth/otp/provision-user` | 404 Not Found | `Mutation initiateOTPProvisioningForAuthenticatedUser` | `twenty-2610/packages/twenty-server/src/engine/core-modules/two-factor-authentication/two-factor-authentication.resolver.ts:199` | reference `/metadata`: Mutation `initiateOTPProvisioningForAuthenticatedUser` present | `rust/crates/server/src/auth/two_factor.rs:1846` | `provision_for_user` | none found outside `crates/server/src/auth/` |
| 25 | `/auth/otp/verify` | 404 Not Found | `Mutation verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | `twenty-2610/packages/twenty-server/src/engine/core-modules/two-factor-authentication/two-factor-authentication.resolver.ts:282` | reference `/metadata`: Mutation `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` present | `rust/crates/server/src/auth/two_factor.rs:1847` | `verify_method` | none found outside `crates/server/src/auth/` |
| 26 | `/auth/otp/tokens` | 404 Not Found | `Mutation getAuthTokensFromOTP` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:444` | reference `/metadata`: Mutation `getAuthTokensFromOTP` present | `rust/crates/server/src/auth/two_factor.rs:1848` | `otp_tokens` | none found outside `crates/server/src/auth/` |
| 27 | `/auth/otp/recovery/tokens` | 404 Not Found | `Mutation getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:491` | reference `/metadata`: Mutation `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` present | `rust/crates/server/src/auth/two_factor.rs:1849` | `recovery_tokens` | none found outside `crates/server/src/auth/` |
| 28 | `/auth/otp/backup-codes` | 404 Not Found | `Mutation generateTwoFactorAuthenticationBackupCodes` | `twenty-2610/packages/twenty-server/src/engine/core-modules/two-factor-authentication/two-factor-authentication.resolver.ts:327` | reference `/metadata`: Mutation `generateTwoFactorAuthenticationBackupCodes` present | `rust/crates/server/src/auth/two_factor.rs:1850` | `backup_codes_generate` | none found outside `crates/server/src/auth/` |
| 29 | `/auth/otp/backup-codes/status` | 404 Not Found | `Query twoFactorAuthenticationBackupCodeStatus` | `twenty-2610/packages/twenty-server/src/engine/core-modules/two-factor-authentication/two-factor-authentication.resolver.ts:313` | reference `/metadata`: Query `twoFactorAuthenticationBackupCodeStatus` present | `rust/crates/server/src/auth/two_factor.rs:1851` | `backup_codes_status` | none found outside `crates/server/src/auth/` |
| 30 | `/auth/otp/method/delete` | 404 Not Found | `Mutation deleteTwoFactorAuthenticationMethod` | `twenty-2610/packages/twenty-server/src/engine/core-modules/two-factor-authentication/two-factor-authentication.resolver.ts:234` | reference `/metadata`: Mutation `deleteTwoFactorAuthenticationMethod` present | `rust/crates/server/src/auth/two_factor.rs:1852` | `method_delete` | none found outside `crates/server/src/auth/` |
| 31 | `/auth/otp/recovery/generate` | 404 Not Found | `Mutation generateTwoFactorAuthenticationRecoveryCode` | `twenty-2610/packages/twenty-server/src/engine/core-modules/two-factor-authentication/two-factor-authentication.resolver.ts:379` | reference `/metadata`: Mutation `generateTwoFactorAuthenticationRecoveryCode` present | `rust/crates/server/src/auth/two_factor.rs:1853` | `recovery_generate` | none found outside `crates/server/src/auth/` |
| 32 | `/auth/sso/exchange-token` | 404 Not Found | `Mutation getAuthTokensFromSSOExchangeToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:925` | reference `/metadata`: Mutation `getAuthTokensFromSSOExchangeToken` present | `rust/crates/server/src/auth/sso.rs:135` | `exchange_token` | none found outside `crates/server/src/auth/` |
| 33 | `/auth/workspace` | 404 Not Found | `Mutation signUpInNewWorkspace` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:709` | reference `/metadata` has no `createWorkspace` root; workspace creation is `signUpInNewWorkspace` (`auth.resolver.ts:709`, `@Mutation` at :703) | `rust/crates/server/src/auth/workspace_lifecycle.rs:1575` | `create_workspace` | none found outside `crates/server/src/auth/` |
| 34 | `/auth/workspace/activate` | 404 Not Found | `Mutation activateWorkspace` | `twenty-2610/packages/twenty-server/src/engine/core-modules/workspace/workspace.resolver.ts:159` | reference `/metadata`: Mutation `activateWorkspace` present | `rust/crates/server/src/auth/workspace_lifecycle.rs:1576` | `activate_workspace` | none found outside `crates/server/src/auth/` |
| 35 | `/auth/impersonate` | 404 Not Found | `Mutation impersonate` | `twenty-2610/packages/twenty-server/src/engine/core-modules/impersonation/impersonation.resolver.ts:58` | reference `/metadata`: Mutation `impersonate` present | `rust/crates/server/src/auth/workspace_lifecycle.rs:1577` | `impersonate` | tools/api-surface-diff.py:3885 known_extra |
| 36 | `/auth/impersonation/tokens` | 404 Not Found | `Mutation getAuthTokensFromLoginToken` | `twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:857` | reference `/metadata`: Mutation `getAuthTokensFromLoginToken` present | `rust/crates/server/src/auth/workspace_lifecycle.rs:1578` | `impersonation_tokens` | tools/api-surface-diff.py:3885 known_extra |
| 37 | `/auth/stop-impersonation` | 404 Not Found | `Mutation stopImpersonation` | `twenty-2610/packages/twenty-server/src/engine/core-modules/impersonation/impersonation.resolver.ts:94` | reference `/metadata`: Mutation `stopImpersonation` present | `rust/crates/server/src/auth/workspace_lifecycle.rs:1579` | `stop_impersonation` | tools/api-surface-diff.py:3885 known_extra |



## Roll-up by consumer

| consumer shape | rows | paths |
| --- | --- | --- |
| front-app runtime call | 8 | `/auth/check-user`, `/auth/sign-up`, `/auth/email-password-reset-link`, `/auth/verify-email`, `/auth/resend-email-verification-token`, `/auth/validate-password-reset-token`, `/auth/update-password-via-reset-token`, `/auth/workspace-from-invite-hash` |
| parity tool only | 7 | `/auth/login-token`, `/auth/tokens`, `/auth/token`, `/auth/workspace-invitations`, `/auth/impersonate`, `/auth/impersonation/tokens`, `/auth/stop-impersonation` |
| no consumer outside the registering module | 22 | the `/auth/otp/*` block (9), `/auth/api-keys*` (3), `/auth/me`, `/auth/roles`, `/auth/sign-out`, `/auth/sso/exchange-token`, `/auth/workspace`, `/auth/workspace/activate`, `/auth/workspace-invitations/{accept,delete,resend}`, `/auth/workspace-invite-hash-valid` |

`rust/tools/mint-port-token.py` reaches the port through `POST /auth/login-token` then
`POST /auth/tokens`, and `rust/tools/seed-parity-fixture.py` creates the parity workspace through
`POST /auth/sign-up` (`:290`) before the same exchange (`:88`). The differ's own seed-token path is
`rust/tools/api-surface-diff.py:3578`. So the token-minting chain that every two-sided capture in this
repo depends on sits on three of these rows.

## Corrections against `rust/parity/backend/rest-route-surface-2026-12-02.json`

- `NO_EQUIVALENT["/auth/roles"]` claimed "no root roles operation". Upstream declares
  `@Query(() => [RoleDTO]) async getRoles` at
  `twenty-2610/packages/twenty-server/src/engine/metadata-modules/role/role.resolver.ts:101`, and the
  live reference accepts `query{getRoles{id}}` on `/metadata`. The row is (a), not an orphan.
- `OPS["/auth/workspace-invitations/accept"] = "signUpInWorkspace"` is right about the target but the
  port handler is named `accept_workspace_invitation` and the reference has no
  `acceptWorkspaceInvitation` root — the live probe returns
  `Cannot query field "acceptWorkspaceInvitation" on type "Mutation"`, so the mapping is by behaviour,
  not by name.
- `NO_EQUIVALENT["/auth/workspace"]` stands: no `createWorkspace` root exists on `/metadata`; upstream
  creates the workspace inside `signUpInNewWorkspace`
  (`twenty-2610/packages/twenty-server/src/engine/core-modules/auth/auth.resolver.ts:709`). The port
  handler `create_workspace` (`auth/workspace_lifecycle.rs:915`) is a standalone step upstream does not
  expose.

## What this census does not do

- It does not close any ledger row. A route-extra row needs the port to stop serving the path (or the
  differ to accept a documented transport difference) before it can move.
- It does not delete a route. The 22 no-consumer rows are the only candidates for a future removal, and
  they are also the paths whose reference-side behaviour is least constrained by any port caller.
- It does not resolve the transport divergence. The measured cause is on the metadata plane:
  `is_public_metadata_root_field` (`rust/crates/server/src/metadata/api/handlers.rs:1381`) lists fewer
  public roots than the upstream `PublicEndpointGuard` set, so the port's `/metadata` refuses the
  anonymous `signUp` / `findWorkspaceFromInviteHash` calls the reference answers, and the front-app
  authenticates over REST instead. The port-side evidence for that step is in the probe above:
  `query{currentUser{id}}` against the port `/metadata` returns
  `error occurred while decoding column "user_workspace_id": unexpected null` on the current fixture
  workspace, which is a separate open defect.
