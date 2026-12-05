# `/auth/otp` x9 is blocked: all nine carriers are `STUB_ROOTS` entries, not implementations (2026-12-04)

Lane: `feature/auth-transport-2`, tip `0a9c8710` (`origin/feature/auth-transport-2`). Ledger on
`c8e55770`: 42 rows / 38 groups / gaps 0, of which `rest | route-extra` = 29 and my `/auth/otp` block
is **9** of them (contiguous at `UI_PARITY.md:7004`-`:7012`, registrations `auth/two_factor.rs:1845`-`:1853`).

This note is the "come to me instead of editing `metadata/api/**`" case. I am **not** dropping the nine
registrations and not touching `two_factor.rs`.

## 1. My previous census was wrong, and this is the correction

`me-carrier-2026-12-04/NOTE.md` §10 (pushed in `0a9c8710`) says none of the nine is in `STUB_ROOTS` and
describes the table as "12 entries". That is a truncated read: I ran `sed -n '12361,12420p'` over a
table that actually runs `metadata/api/service.rs:12361`-`:14067` and holds **288** `name:` entries. The
first 60 lines happen to contain only the agent/ai/apiKey cluster, which is what I transcribed. §10 of
that note is superseded by this file; corrected text is in §2 below.

## 2. Measured: the nine roots are stub-served

| REST route (`two_factor.rs`) | stub entry (`service.rs`) | `kind` | declared return |
| --- | --- | --- | --- |
| `/auth/otp/provision` `:1845` | `initiateOTPProvisioning` `:13468` | Mutation | `InitiateTwoFactorAuthenticationProvisioning!` |
| `/auth/otp/provision-user` `:1846` | `initiateOTPProvisioningForAuthenticatedUser` `:13473` | Mutation | `InitiateTwoFactorAuthenticationProvisioning!` |
| `/auth/otp/verify` `:1847` | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` `:14038` | Mutation | see entry |
| `/auth/otp/tokens` `:1848` | `getAuthTokensFromOTP` `:13423` | Mutation | see entry |
| `/auth/otp/recovery/tokens` `:1849` | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` `:13433` | Mutation | see entry |
| `/auth/otp/backup-codes` `:1850` | `generateTwoFactorAuthenticationBackupCodes` `:13408` | Mutation | see entry |
| `/auth/otp/backup-codes/status` `:1851` | `twoFactorAuthenticationBackupCodeStatus` `:12888` | **Query** | `TwoFactorAuthenticationBackupCodeStatus!` |
| `/auth/otp/method/delete` `:1852` | `deleteTwoFactorAuthenticationMethod` `:13303` | Mutation | see entry |
| `/auth/otp/recovery/generate` `:1853` | `generateTwoFactorAuthenticationRecoveryCode` `:13413` | Mutation | see entry |

The stub membership is not by itself proof of "unimplemented" — `getAuthTokensFromLoginToken` and
`getPublicWorkspaceDataByDomain` are in the same table *and* have real arms, because `dispatch_public`
matches its arms before the stub fallthrough (`handlers.rs:1427`-`:1467`, `anonymous_stub_answer` only at
`:1462`), and `dispatch` puts the stub arm at `handlers.rs:268` immediately before the unknown-root error
at `:269`. So the decisive check is arm absence, and that holds:

* `grep -in 'otp\|twofactor\|two_factor\|backup' metadata/api/handlers.rs` → 4 hits only: `:1395` and
  `:1397` inside `PUBLIC_AUTH_ROOT_FIELDS`, and two unrelated subCode strings at `:1639`/`:1642`. No arm.
* `grep 'two_factor::' rust/crates/server/src/metadata rust/crates/server/src/query` → **no hits**: the
  metadata plane never calls the auth subsystem, and the core plane declares none of these names
  (`grep 'OTPProvisioning\|AuthTokensFromOTP\|TwoFactorAuthentication' query/` → nothing).

So a client that hits `/metadata` for any of the nine gets `stub_root_outcome`
(`handlers.rs:296`-`:304` → `service.rs`), never the flow.

## 3. Live proof (two boots of the lane binary on `:3075`, `nudge_ui_parity`)

`probe.txt` (replay `sh probe-otp-roots.sh`) — anonymous, malformed on purpose: the parse stage knows
eight of the nine shapes (`argument "loginToken" … is required`), and
`twoFactorAuthenticationBackupCodeStatus` is a Query root (`mutation` → `Cannot query field … on type
"Mutation"`, `query` → guarded). This pass proves the schema is declared; it says nothing about arms.

`probe-access-token.txt` (replay `sh probe-otp-access.sh`) — the decisive pass. A **workspace-scoped
ACCESS** token minted entirely on the metadata plane (`signIn` →
`availableWorkspacesForSignIn.loginToken` → `getAuthTokensFromLoginToken`, `PORT_TOKEN_len=590
type=ACCESS workspaceId_claim=True`), then the nine roots with well-formed arguments and inert values:

```
initiateOTPProvisioningForAuthenticatedUser          DATA {"…": {"uri": null}}
initiateOTPProvisioning(loginToken:"bogus", …)       DATA {"…": {"uri": null}}
verifyTwoFactorAuthenticationMethodForAuthenticatedUser  DATA {"…": {"success": null}}
getAuthTokensFromOTP(otp,loginToken,origin)           DATA {"…": {"tokens": null}}
getAuthTokensFrom…RecoveryCode(recoveryCode,…)        DATA {"…": {"isTwoFactorAuth…": null}}
generateTwoFactorAuthenticationBackupCodes           DATA {"…": {"backupCodes": null}}
twoFactorAuthenticationBackupCodeStatus (query)      DATA {"…": {"remainingBackupCodeCount…": null}}
deleteTwoFactorAuthenticationMethod(…Id: 000…)        DATA {"…": {"success": null}}
generateTwoFactorAuthenticationRecoveryCode(userId)  DATA {"…": {"recoveryCode": null, …}}
control  query { currentUser { id email } }          DATA id=a3eaa482-… (real row)
control  query { currentWorkspace { id } }           DATA id=56dd297d-… (real row)
control  mutation { definitelyNotARoot261 { uri } }  Cannot query field … on type "Mutation".
row census  before users=423 ws=501 methods=25 appTokens=1536
            after  users=423 ws=501 methods=25 appTokens=1538
```

Every OTP answer is an object whose fields are all `null`, while `currentUser`/`currentWorkspace` on the
same boot and token return real rows. That is the signature of `stub_root_value(return_type)` (a non-null
object type projected with unknown/absent keys), not of a handler: an implemented `initiateOTPProvisioning`
with `loginToken: "bogus"` must fail (`INVALID_LOGIN_TOKEN`), not answer `{"uri": null}`.

Row census moved only `appTokens` 1536 → 1538, and that is the two login tokens the `signIn`/
`getAuthTokensFromLoginToken` pair legitimately created on my own parity database. No user, workspace or
`twoFactorAuthenticationMethod` row was written, and nothing was written on the reference.

## 4. Why a stub answer cannot carry the harness

`tools/e2e/two-factor.inc.sh` holds **56** assertions over 19 `/auth/otp` call sites, and the load-bearing
ones need real values the stub cannot produce: `otp provision → uri carries totp params`
(`grep -c 'algorithm=SHA1&issuer='`, `:56`), `secret extracted` (`${#TFA_SECRET} -eq 16`, `:57`),
`otp provision reuses pending secret` (`:61`). Migrating those legs onto the stub answers would mean
asserting `null`, which is exactly the "weaken the test to pass" move I am not allowed to make. So the
block is not a preference: **the group cannot be closed until MC replaces these nine stubs with
dispatch arms.**

## 5. What is NOT blocked (measured the same way), so MC can sequence

Arms confirmed present in `dispatch_public` (`handlers.rs:1427`-`:1461`): `signIn :1429`,
`getAuthTokensFromLoginToken :1430`, `getLoginTokenFromCredentials :1434`, `signOut :1444`,
`renewToken :1445`, `signUp :1446`, `verifyEmailAndGetLoginToken :1459`, plus `currentUser` /
`currentWorkspace` / `currentUserSessions` answering `DATA` with real rows.

That gives me **4 closable `route-extra` rows now**: `/auth/login-token`, `/auth/tokens`, `/auth/token`,
`/auth/sign-out` (`routes.rs:20`-`:23`). Product-code callers: 0 (the only `rust/crates` hits are the four
registrations themselves), `front-app`/`front-core`: 0. CI-invoked legs to migrate: `auth-e2e.sh:310,315,
333,338,297,356`, `e2e/impersonation-success.inc.sh:45,50`, `e2e/workspace-lifecycle.inc.sh:136` (the
`/auth/token` file list above is inflated by substring matching on `/auth/tokens`).

Stub-blocked for the same reason as OTP, for your queue — `routes.rs` api-keys trio
(`createApiKey`, `generateApiKeyToken`, `revokeApiKey`), `/auth/roles` (carrier `getApiKeyRoles`),
`workspace_lifecycle` (`impersonate`, `stopImpersonation`, `activateWorkspace`), the SSO pair
(`getAuthorizationUrlForSSO`, `getAuthTokensFromSSOExchangeToken`), and `deleteWorkspaceInvitation`.
`createWorkspaceInvitation`, `acceptWorkspaceInvitation`, `resendWorkspaceInvitation`,
`exchangeSSOCode`, `signUpInNewWorkspace` are **not** in the 288-name table, so those still need an
arm-existence check before I plan against them (`signUpInNewWorkspace` was in my earlier notes as a stub;
it is not in the table on this tip).
