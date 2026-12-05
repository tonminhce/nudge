# Gating table for the `rest | route-extra` rows (re-measured 2026-12-05)

29 rows in the coordinator's checklist. **4 close on this branch** (`/auth/me` on `12f724b7`, plus
`/auth/login-token`, `/auth/roles`, `/auth/workspace-invitations/resend` here with the flip proof in
`flip-2026-12-05.log`), so **25 remain**. Three independent tests decide whether this lane may drop a
registration, in order:

1. **Does the metadata plane actually answer the carrier on MY tree?** A name appearing anywhere in
   `metadata/api/**` is not an arm. Dispatch order is: real arms first (`handlers.rs` authenticated
   table, then `dispatch_public`), then
   `name if super::service::stub_root(name).is_some() => stub_root(ctx).await`
   (`74614cfd:handlers.rs:285`) — that returns a placeholder `null`. `STUB_ROOTS` is the declaration
   table (`74614cfd:service.rs:13178`, 358 names) and `PUBLIC_AUTH_ROOT_FIELDS`
   (`74614cfd:handlers.rs:1415`-`:1434`) is only the anonymous allow-list; four names are allow-listed
   with **no** `dispatch_public` arm (`getAuthTokensFromSSOExchangeToken`,
   `getAuthorizationUrlForSSO`, `signUpInWorkspace`, `verifyEmailAndGetWorkspaceAgnosticToken`), so
   they answer `UNAUTHENTICATED` there.
2. **Is that arm in `origin/main` yet?** Measured: `grep -c '"createApiKey"' adf718e4:…/handlers.rs`
   = **0**, same for `generateApiKeyToken`, `revokeApiKey`, `deleteWorkspaceInvitation`,
   `sendInvitations`, `twoFactorAuthenticationBackupCodeStatus`, `deleteTwoFactorAuthenticationMethod`,
   `initiateOTPProvisioningForAuthenticatedUser` — all 0. Only `resendWorkspaceInvitation` = 1. `git
   merge-base --is-ancestor 74614cfd adf718e4` → **NO**. So the seven arms below exist only on the
   meta-converge branch and a drop pinned against them goes red in this lane's gate until that fold.
3. **Does the REST handler do something the root cannot?** `SET_COOKIE` exists only in
   `auth/routes.rs:41`, `auth/two_factor.rs:1575`, `auth/workspace_lifecycle.rs:902`, `auth/sso.rs:112`
   — and re-verified on the meta-converge tip: `git grep -l -e set_cookie -e SET_COOKIE 74614cfd --
   rust/crates/server/src/metadata` → **0 files**. The cookie-issuing handlers are `sign_up`,
   `auth_tokens`, `renew_token`, `sign_out` (routes.rs:71/97/125/152), `otp_tokens`, `recovery_tokens`
   (two_factor.rs:1714/1770) and the workspace-lifecycle/sso pair. The reference attaches and clears
   the session cookie from its GraphQL layer, so a cookie-bearing REST route has no equivalent until
   the metadata plane can answer `Set-Cookie` — a `metadata/api/**` change, i.e. meta-converge.

Reference premise re-measured (read-only, `../carrier-scan-2026-12-05/ref-roots-2026-12-05.txt`): all
25 paths checked answer **404** on the running reference, so every row's premise holds.

`carrier(main)` = state on `adf718e4` as this lane builds; `carrier(MC)` = state on
`feature/meta-converge-2` tip `74614cfd`.

| REST route | carrier root (reference-verified) | carrier(main) | carrier(MC) | cookie | verdict / gate |
| --- | --- | --- | --- | --- | --- |
| `/auth/login-token` | `getLoginTokenFromCredentials` | **arm** | arm | none | **closed here** |
| `/auth/roles` | `getRoles` | **arm** `:226` | arm | none | **closed here** |
| `/auth/workspace-invitations/resend` | `resendWorkspaceInvitation` | **arm** `:267` | arm | none | **closed here** |
| `/auth/me` | `currentUser` | **arm** `:250` | arm | none | closed on `12f724b7` |
| `/auth/api-keys` | `createApiKey(input: CreateApiKeyInput!) → ApiKey!` | stub | **arm** `:280` | none | drop ready after the MC fold, **plus** the `createApiKey` error contract (reference: `NOT_FOUND` / "Could not find flat entity in maps") |
| `/auth/api-keys/token` | `generateApiKeyToken(apiKeyId: UUID!, expiresAt: String!) → ApiKeyToken!` | stub | **arm** `:272` | none | drop ready after the MC fold, **plus** `generateApiKeyToken` must answer `INTERNAL_SERVER_ERROR` |
| `/auth/api-keys/revoke` | `revokeApiKey(input: RevokeApiKeyInput!) → ApiKey` | stub | **arm** `:271` | none | drop ready after the MC fold, **plus** the reference answers `null` with **no** `errors` entry for a dead id |
| `/auth/workspace-invitations/delete` | `deleteWorkspaceInvitation(appTokenId: String!) → String!` | stub | **arm** `:279` | none | drop ready after the MC fold, **plus** `appTokenId` must stay a `String` to the query (the reference fails in Postgres, not in serde) |
| `/auth/otp/backup-codes/status` | `twoFactorAuthenticationBackupCodeStatus → TwoFactorAuthenticationBackupCodeStatus!` | stub | **arm** `:276` | none | **clean** — field name and shape agree with the reference; drops with the MC fold |
| `/auth/otp/method/delete` | `deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: UUID!)` | stub | **arm** `:268` | none | drop ready after the MC fold, **plus** `BAD_USER_INPUT` is the reference code for a dead method |
| `/auth/sign-up` | `signUp` | arm | arm | **issues** | metadata `Set-Cookie`; `front-app/src/auth.rs:387` also posts the REST path (front-ui lane) |
| `/auth/tokens` | `getAuthTokensFromLoginToken` | arm | arm | **issues** | metadata `Set-Cookie` |
| `/auth/token` | `renewToken` | arm | arm | **issues** | metadata `Set-Cookie` |
| `/auth/sign-out` | `signOut` | arm | arm | **clears** | metadata `Set-Cookie` clearing |
| `/auth/otp/provision` | `initiateOTPProvisioning(loginToken: String!, origin: String!)` | stub | **stub** | none | MC must arm the login-token variant (its new arm is the *authenticated-user* root, a different capability) |
| `/auth/otp/provision-user` | **no reference root** — the reference declares only `initiateOTPProvisioning` and `…ForAuthenticatedUser` | — | — | none | needs a coordinator decision: the port has a capability the reference does not expose on any plane |
| `/auth/otp/verify` | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: String!)` | stub | **stub** | none | MC arming |
| `/auth/otp/backup-codes` | `generateTwoFactorAuthenticationBackupCodes(otp: String)` | stub | **stub** | none | MC arming |
| `/auth/otp/recovery/generate` | `generateTwoFactorAuthenticationRecoveryCode(userId: UUID!, otp: String)` | stub | **stub** | none | MC arming |
| `/auth/otp/tokens` | `getAuthTokensFromOTP(otp, loginToken, captchaToken, origin)` | stub | **stub** | **issues** | MC arming **and** `Set-Cookie` |
| `/auth/otp/recovery/tokens` | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode(recoveryCode, loginToken, origin)` | stub | **stub** | **issues** | MC arming **and** `Set-Cookie` |
| `/auth/workspace-invitations` | POST `sendInvitations(emails, roleId)` **arm** `:281`; GET `findWorkspaceInvitations` **stub** | stub/stub | arm/**stub** | none | blocked on the GET half only — one registration carries both verbs, so dropping it loses the list |
| `/auth/workspace-invitations/accept` | no single root: closest are `signUpInWorkspace(…workspaceInviteHash)` and `verifyEmailAndGetLoginToken`, both stub/allow-list-only | stub | stub | none | MC arming, and the carrier shape must be settled first |
| `/auth/sso/exchange-token` | `getAuthTokensFromSSOExchangeToken(ssoExchangeToken: String!) → AuthTokens!` | allow-list only | **stub** `service.rs:13178` | issues | MC arming **and** `Set-Cookie` |
| `/auth/workspace` | closest `signUpInNewWorkspace(input: SignUpInNewWorkspaceInput)`; no `createWorkspace` root | absent | absent | none | needs a root decision before any drop |
| `/auth/workspace/activate` | `activateWorkspace(data: ActivateWorkspaceInput!) → Workspace!` | stub | **stub** | none | MC arming |
| `/auth/impersonate` | `impersonate(userId: UUID!, workspaceId: UUID!) → Impersonate!` | stub | **stub** | issues | MC arming **and** `Set-Cookie` |
| `/auth/impersonation/tokens` | same `impersonate` root returns the pair; the port splits issue/exchange | stub | **stub** | issues | MC arming **and** `Set-Cookie`, plus collapsing the two-step |
| `/auth/stop-impersonation` | `stopImpersonation() → StopImpersonation!` | stub | **stub** | clears | MC arming **and** `Set-Cookie` |

Counts from the two states above: **4 closed**, **1 of the 6 ready rows is contract-clean and 5 need
an error-contract fix on top of the fold** (measured in `../ready-six-2026-12-05/NOTE.md`), **9 blocked on metadata `Set-Cookie` alone or on cookie + arming**, **9 blocked on arming a
declared stub root**, **1 blocked on one verb of a shared registration**
(`/auth/workspace-invitations` GET `findWorkspaceInvitations`), and **2 with no carrier to match**
(`/auth/otp/provision-user`, `/auth/workspace`).

## Frontend callers of the four dropped paths (measured on the merged tip)

`grep -rn '/auth/roles|/auth/login-token|/auth/workspace-invitations/resend|/auth/me' rust/crates/front-app
rust/crates/front-core rust/crates/front-ui` → **0 hits**, and the settings screen already reads the
carrier root directly (`front-app/src/settings.rs:41` declares `query GetRoles { getRoles { … } }`,
consumed at `:221`). So none of the four closes needs the front-ui lane. The only front-app REST auth
caller in the table is `/auth/sign-up` (`front-app/src/auth.rs:387`), which stays open on the cookie
gate anyway.

* The six ready drops are staged: each needs its `.route(...)` line plus the dead axum wrapper
  deleted (the inner `pub` fns stay — MC's roots call `crate::auth::api_keys::create_api_key`,
  `…::generate_api_key_token`, `…::revoke_api_key`, `account_tokens::delete_workspace_invitation`,
  `two_factor::remaining_backup_code_count`, `two_factor::delete_method`), and a pin in the
  `…_flow_is_routed_on_the_metadata_plane_only` idiom. They cannot be committed green before the MC
  fold because each pin `include_str!`s the tracked `../metadata/api/handlers.rs` and asserts the arm
  is present.
* meta-converge: a `Set-Cookie` / cookie-clear answer from the metadata plane for `signUp`,
  `getAuthTokensFromLoginToken`, `renewToken`, `signOut` releases 4 rows whose arms are real today.
* rest-dispatch/tooling owner: `tools/build-rest-route-artifact.py:82` claims the reference has "no
  root roles operation" — measured `getRoles: [Role!]!`; and the paths dropped by this branch should
  join the `REMOVED` list at `:32`-`:38`.
* five manual probe tools still call the dropped `/auth/login-token` and will now 404:
  `user-shape-probe.py:56`, `record-validation-live.py:129`, `email-flow-e2e.py:130`/`:149`/`:196`,
  `access-group-parity.py:122`, `perf-mint-token.py:46`. None is CI-invoked.
