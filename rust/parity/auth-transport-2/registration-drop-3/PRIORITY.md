# My 29 remaining rows, classified by instrument rather than by guess (2026-12-04)

Tree: `36ff0c56` (my drop + merge of AV tip `20ec9439`). Row set read from the newest tracked artifact
`parity/backend/api-surface-diff-2026-12-04-2b9afed7-seeded.json` (`totals.apiDivergences=43`,
`route-extra` = **30** rows, all `/auth`, one per path, including the `/auth/verify-email` row my
`26f8b749` deletes → **29** after this fold).

Method (`carrier-census.py`, output `carrier-census.txt`) — three independent measurements per path:
1. does the mapped metadata root have a real dispatch arm? Arms parsed from
   `metadata/api/handlers.rs`: `dispatch_public` = **16** named arms, authenticated dispatcher = **42**.
2. is the root in the declaration table? STUB_ROOTS names parsed from `metadata/api/service.rs` = **357**.
3. who still calls it? product (`front-app`/`front-core`/`front-ui` literals) and CI-invoked harness
   request lines (`tools/e2e/*.inc.sh` sourced by `auth-e2e.sh:358` + `tools/auth-e2e.sh`).
   Route→root mapping taken from the instrument's own table: `tools/build-rest-route-artifact.py`
   `OPS` (38 entries) and `NO_EQUIVALENT` (2).

**Result: `CLOSEABLE_NOW(0)`.** The 29 split as 20 + 7 + 2 and the arithmetic closes exactly.

## 20 rows blocked because the metadata root answers the stub value

No dispatch arm anywhere; `dispatch_public`'s fallthrough at `handlers.rs:1462` returns
`anonymous_stub_answer` → `stub_root_value(return_type)`. Root + stub site + the CI legs that would
have to move afterwards:

| path | root | stub site | ci_legs |
| --- | --- | --- | --- |
| `/auth/otp/provision` | `initiateOTPProvisioning` | `service.rs:13468` | 2 |
| `/auth/otp/provision-user` | `initiateOTPProvisioningForAuthenticatedUser` | `service.rs:13473` | 1 |
| `/auth/otp/verify` | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | `service.rs:14038` | 2 |
| `/auth/otp/tokens` | `getAuthTokensFromOTP` | `service.rs:13423` | 4 |
| `/auth/otp/recovery/tokens` | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | `service.rs:13433` | 4 |
| `/auth/otp/backup-codes` | `generateTwoFactorAuthenticationBackupCodes` | `service.rs:13408` | 1 |
| `/auth/otp/backup-codes/status` | `twoFactorAuthenticationBackupCodeStatus` | `service.rs:12888` | 3 |
| `/auth/otp/method/delete` | `deleteTwoFactorAuthenticationMethod` | `service.rs:13303` | 1 |
| `/auth/otp/recovery/generate` | `generateTwoFactorAuthenticationRecoveryCode` | `service.rs:13413` | 1 |
| `/auth/api-keys` | `createApiKey` | `service.rs:13068` | 6 |
| `/auth/api-keys/token` | `generateApiKeyToken` | `service.rs:13388` | 4 |
| `/auth/api-keys/revoke` | `revokeApiKey` | `service.rs:13588` | 1 |
| `/auth/impersonate` | `impersonate` | `service.rs:13458` | 8 |
| `/auth/stop-impersonation` | `stopImpersonation` | `service.rs:13748` | 3 |
| `/auth/sso/exchange-token` | `getAuthTokensFromSSOExchangeToken` | `service.rs:13428` | 3 |
| `/auth/workspace-invitations` | `sendInvitations` | `service.rs:13658` | 12 |
| `/auth/workspace-invitations/resend` | `resendWorkspaceInvitation` | not in stub table | 1 |
| `/auth/workspace-invitations/delete` | `deleteWorkspaceInvitation` | `service.rs:13328` | 2 |
| `/auth/workspace-invitations/accept` | `signUpInWorkspace` | `service.rs:13713` | 6 |
| `/auth/workspace/activate` | `activateWorkspace` | `service.rs:12938` | 2 |

**This contradicts the "cheapest group first" ordering you sent.** `/auth/otp/*` is the *most* blocked
group: 9 rows, 9 roots, **0** dispatch arms, and **19** live legs in `tools/e2e/two-factor.inc.sh`
(`51`, `59`, `69`, `78`, `93`, `98`, `102`, `106`, `113`, `122`, `127`, `133`, `138`, `144`, `147`,
`151`, `155`, `165`, `169` — measured by `grep -cE "(post|get) /auth/otp"`, `otp-legs.txt`). Product callers for all nine: **0** — the frontend never used these routes, so there is no
caller move I can perform here; the entire cost is a metadata-lane arm-per-root plus a harness move.
Note `/auth/sso/exchange-token` is also `transport=COOKIE`: its handler writes response headers, so
even with a root it needs the `Set-Cookie` decision you already parked on `/auth/token`.

## 7 rows blocked on a caller, with the carrier real

| path | root | arm | what still calls it |
| --- | --- | --- | --- |
| `/auth/sign-out` | `signOut` | `handlers.rs:1444` | `tools/auth-e2e.sh:348` `post_cookie_flow` — asserts the `Expires=Thu, 01 Jan 1970` cookie clear, which a JSON root cannot reproduce |
| `/auth/me` | `currentUser` | `handlers.rs:250` | 13 harness legs; plus the workspace-claim gate in `CURRENTUSER-BLOCKER.md` |
| `/auth/token` | `renewToken` | arm present | 3 legs; your parked metadata `Set-Cookie` requirement |
| `/auth/tokens` | `getAuthTokensFromLoginToken` | `handlers.rs:1430` | 3 legs |
| `/auth/login-token` | `getLoginTokenFromCredentials` | `handlers.rs:1434` | 2 legs |
| `/auth/impersonation/tokens` | `getAuthTokensFromLoginToken` | `handlers.rs:1430` | 1 leg (and `api-surface-diff.py:5641` `known_extra` names this trio) |
| `/auth/sign-up` | `signUp` | `handlers.rs:1446` | 1 product literal + 9 legs; see `SIGNUP-BLOCKER.md` |

Two instrument bugs were caught and fixed before publishing these counts: anchoring the request-helper
pattern to line start reported `ci_legs=0` for every path (which would have made six rows look
closeable), and plain substring matching inflated prefix-sharing paths — `/auth/otp/provision` counted
`/auth/otp/provision-user`, `/auth/api-keys` counted `/auth/api-keys/token`, `/auth/token` counted
`/auth/tokens`. The published run requires a path boundary `(?![\w/-])` after the path, and the 19
OTP legs then sum exactly to the independent `grep -cE "(post|get) /auth/otp"` count
(`otp-legs.txt`), so the column is cross-checked rather than asserted.

## 2 rows with no root on either side

`/auth/roles` and `/auth/workspace` — `tools/build-rest-route-artifact.py` `NO_EQUIVALENT` already
carries the reason strings ("the reference has no REST roles route and no root roles operation for this
payload", "the reference creates a workspace through signUp, not a standalone workspace route"). Per
your instruction these get a keep-decision capture, not a drop. Not done yet.

## What I can actually do next from my side

1. The `roles` / `workspace` keep-decision captures (2 rows, no code).
2. One product-literal move if you rule on `SIGNUP-BLOCKER.md` §"What I need from you" — the frontend
   half of `/auth/sign-up` is mechanical once the name survives; the registration stays until the
   harness legs move.
3. Nothing in the OTP/api-keys/invitations/impersonation groups until the metadata lane adds the arms;
   I have not edited `metadata/api/**` and will not.
