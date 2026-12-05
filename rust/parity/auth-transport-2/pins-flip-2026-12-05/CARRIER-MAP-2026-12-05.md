# Carrier map vs the coordinator's dispatch list (measured, 2026-12-05)

Source for every reference root name here: `../carrier-scan-2026-12-05/ref-roots-2026-12-05.txt` and
`../ready-six-2026-12-05/ref-six-2026-12-05.txt`, captured read-only against the running reference, plus
`../GATING.md` for the arm/stub state. Arm state on `feature/meta-converge-2` was re-read with
`git grep` against `origin/feature/meta-converge-2` (`e463d65c`). Against the announced tip `95464ebb` MC
has pushed again, and against current published main (`origin/main` = `3076acfd`) the tip is **25-ahead /
3-behind** — `adf718e4` is an ancestor of `3076acfd`, so MC still owes a merge of the AZ batch.

## The nine roots are still unarmed on MC's tip — that part holds

Final instrument (the only one whose verdicts I could audit line by line): `git grep -n '"<root>"'
<ref> -- rust/crates/server/src/metadata | grep '=>'`. On **both** `HEAD` (my tip) and `e463d65c` this
answers **NO-ARM** for eleven names: `initiateOTPProvisioning`, `signUpInWorkspace`, `impersonate`,
`stopImpersonation`, `getAuthTokensFromOTP`, `getAuthTokensFromSSOExchangeToken`,
`generateTwoFactorAuthenticationBackupCodes`, `generateTwoFactorAuthenticationRecoveryCode`,
`verifyTwoFactorAuthenticationMethodForAuthenticatedUser`,
`getAuthTokensFromTwoFactorAuthenticationRecoveryCode`, `findWorkspaceInvitations`. So the true
blocked-by-arming count is **11 names**, not the 9 in the brief.

MC has armed **8** roots that main does not have, all in `metadata/api/handlers.rs`:
`revokeApiKey` (`:271`), `generateApiKeyToken` (`:272`),
`initiateOTPProvisioningForAuthenticatedUser` (`:273`), `twoFactorAuthenticationBackupCodeStatus`
(`:276`), `deleteWorkspaceInvitation` (`:279`), `createApiKey` (`:280`), `sendInvitations` (`:281`),
`deleteTwoFactorAuthenticationMethod` (`:268`).

The strongest confirmation that the other seven are NOT armed comes from MC's own tree:
`git show e463d65c:rust/crates/server/src/metadata/api/handlers.rs` line **6118** declares
`fn the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them`, which asserts
`!is_public_metadata_root_field(root)` over `getAuthTokensFromOTP` (`:6120`),
`getAuthTokensFromTwoFactorAuthenticationRecoveryCode` (`:6121`) and then `getAuthTokensFromSSOExchangeToken`,
`getAuthorizationUrlForSSO`, `signUpInWorkspace` (`:6129`-`:6131`). A claim that those roots were armed is
therefore contradicted by an assertion on the branch it was attributed to, not only by my grep.

Two instrument lessons, both of which produced a wrong number here before they were fixed:

- An arm is **not** only in `handlers.rs`. `getRoles` is armed at `metadata/api/roles.rs:16`, so a
  census scoped to one file reports a live root as missing.
- A `STUB_ROOTS` list entry looks exactly like an arm to a cross-line regex
  (`    "getAuthTokensFromSSOExchangeToken",` followed somewhere later by an unrelated `=>`). Two
  earlier passes claimed `getAuthTokensFromSSOExchangeToken`, `revokeTwoFactorAuthenticationRecoveryCode`,
  `findWorkspaceInvitations` and `impersonate` were armed, and claimed `getRoles` was not. None of that
  is true. Line-anchored matching only.

## Six mappings in the coordinator's list are wrong

| route | coordinator says | reference actually declares | consequence for MC's queue |
| --- | --- | --- | --- |
| `/auth/otp/method/delete` | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | **`deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: UUID!) -> DeleteTwoFactorAuthenticationMethod!`** (`rust/parity/auth-transport-2/carrier-scan-2026-12-05/ref-roots-2026-12-05.txt:69`; the same root is re-declared nullable on the other plane at `:129`) — and MC already armed it (`e463d65c:…handlers.rs:268`) | arming `verify…` does not touch this row; this row is blocked on the **error contract** (`BAD_USER_INPUT`), not on arming |
| `/auth/otp/backup-codes` | `generateTwoFactorAuthenticationBackupCodes` | same — **correct** | — |
| `/auth/otp/recovery/tokens` | `generateTwoFactorAuthenticationRecoveryCode` | **`getAuthTokensFromTwoFactorAuthenticationRecoveryCode`**; `generate…` is the carrier for `/auth/otp/recovery/generate` | two different rows, one root each — arming `generate…` closes the *generate* row only |
| `/auth/sign-up` | `signUpInWorkspace` | **`signUp`**, already a real arm; the row is open on **`Set-Cookie`** only | arming `signUpInWorkspace` will not release this row |
| `/auth/workspace-invitations/accept` | not mentioned | `signUpInWorkspace(…workspaceInviteHash)` is the closest, `verifyEmailAndGetLoginToken` next | `signUpInWorkspace` unblocks the *accept* row, which is the less-frequented one |
| `getAuthTokensFromLoginToken` "blocks five rows" | api-keys/token, impersonation/tokens, login-token, token-as-issued-pair, +1 | the arm exists on **both** trees (`e463d65c:handlers.rs:1449`, `adf718e4:handlers.rs:1430`), so it blocks none of them. api-keys/token's carrier is `generateApiKeyToken` (armed on MC `:272`); login-token's is `getLoginTokenFromCredentials` (armed `:1453`, row closed on this branch) | a queue that treats this root as the blocker will not move any row |

## What actually gates each open family

- **`Set-Cookie`** (no metadata-side cookie surface anywhere: `git grep -l -e set_cookie
  origin/feature/meta-converge-2 -- rust/crates/server/src/metadata` → 0 files): `/auth/sign-up`,
  `/auth/tokens`, `/auth/token`, `/auth/sign-out`, `/auth/otp/tokens`, `/auth/otp/recovery/tokens`,
  `/auth/sso/exchange-token`, `/auth/impersonate`, `/auth/impersonation/tokens`,
  `/auth/stop-impersonation`. Four of those have real arms today, so the cookie capability — not
  arming — is the unlock.
- **Arming a declared stub**: `/auth/otp/provision`, `/auth/otp/verify`, `/auth/otp/backup-codes`,
  `/auth/otp/recovery/generate`, `/auth/workspace-invitations/accept`,
  `/auth/workspace-invitations` (GET half), `/auth/sso/exchange-token`, `/auth/impersonate`,
  `/auth/impersonation/tokens`, `/auth/stop-impersonation`.
- **Error contract only** (arms exist on MC, rows still open because the answers differ):
  `createApiKey`, `generateApiKeyToken`, `revokeApiKey`, `deleteWorkspaceInvitation` — see
  `../ready-six-2026-12-05/NOTE.md`. `twoFactorAuthenticationBackupCodeStatus` and
  `deleteTwoFactorAuthenticationMethod` … the former matches today, the latter needs `BAD_USER_INPUT`.
- **No carrier declared by the reference**: `/auth/workspace` only. `/auth/otp/provision-user` is **not**
  in this class — the reference declares `initiateOTPProvisioningForAuthenticatedUser`
  (`carrier-scan-2026-12-05/ref-roots-2026-12-05.txt:68` and again on the other plane at `:126`) and MC
  already arms it at `handlers.rs:273`, so that row drops into the error-contract class instead. My
  first pass put it here, which was wrong.
