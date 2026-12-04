# Registration-drop census for the 35 `route-extra` auth rows (2026-12-04, lane tip after merging `origin/main` `2df4d1e5`)

Item 2 of the coordinator brief: "for each of the registrations, confirm no live caller remains, drop the
registration, or move the caller and say which root". This file is that measurement.

Method: `git ls-remote` → merge `origin/main` with the ref passed explicitly (`MERGE_RC=0`,
**0 CONFLICT**, **0 `.rs`** delta — the lane is evidence-only over main); route inventory parsed from
`crates/server/src/auth/*.rs` with a multi-line-aware parser (a same-line grep under-counts: it finds 35
of the 45 registrations, because 9 of them put the path on the line after `.route(`); caller census per
path over `crates/front-app|front-core|front-ui` and `tools`; the tool references split into
**harness legs** (anything executed by `tools/auth-e2e.sh`, which `source`s `tools/e2e/*.inc.sh` in a
glob at `auth-e2e.sh:266`) and **instrument inventory** (`build-rest-route-artifact.py`,
`api-surface-diff.py`, `rest-route-census.py`, `discovery-routes-capture.py`), comment lines dropped.
Port side measured on **3067** with a binary built from this tip
(`/tmp/nudge-target-auth-transport/debug/nudge-server`, mtime 19:08, `lsof` cwd/txt proven inside this
worktree); reference side `:3001` read-only, every mutation payload invalid by construction.

## Verdict

**0 of the 35 rows can be closed from this lane's write set.** Two independent blockers, both measured:

1. **Six of the seven frontend callers still map to stub roots.** On `origin/main` `2df4d1e5` the roots
   `signUp`, `emailPasswordResetLink`, `verifyEmailAndGetLoginToken`, `resendEmailVerificationToken`,
   `validatePasswordResetToken`, `updatePasswordViaResetToken` are all still members of
   `const STUB_ROOTS` (`metadata/api/service.rs:12361`) with **0** dispatch cases. Behavioural proof, not
   a grep: `mutation { signUp(email:"probe@nowhere.test", password:"x") { tokens { token } } }` answers
   `{"data":{"signUp":{"tokens":null}}}` on the port — a canned node, exactly the regression the order
   rule forbids moving a caller onto. `checkUserExists`, the one real root, is already moved (`9aa40e48`).
2. **Every one of the 35 registered paths is called by a harness leg.** **259 harness legs** across the 35
   rows (269 across all 45 registrations), and CI runs that harness twice:
   `.github/workflows/ci.yml:166` and `:179` (`EXPECT_ROTATED_REUSE=401 bash tools/auth-e2e.sh`).
   Dropping a registration therefore turns a green CI leg into `404 Not Found` unless the leg moves first,
   and `rust/tools/**` is outside this lane's write set.

## The 35 rows, per registration

`leg` = harness legs executing that path; `inv` = instrument-inventory mentions. Root status:
**real** = a `dispatch_public`/dispatch arm exists, **STUB** = in `STUB_ROOTS` with no arm.

| REST path | anchor | leg | inv | frontend caller | replacement root | root |
| --- | --- | --- | --- | --- | --- | --- |
| `/auth/check-user` | `routes.rs:21` | 2 | 3 | none (moved) | `checkUserExists` | **real** `handlers.rs:1425` |
| `/auth/sign-up` | `routes.rs:22` | 21 | 5 | `front-app/src/auth.rs:387` | `signUp` | STUB |
| `/auth/login-token` | `routes.rs:23` | 23 | 1 | none | `getLoginTokenFromCredentials` | **real** `:1426` |
| `/auth/tokens` | `routes.rs:24` | 18 | 1 | none | `getAuthTokensFromLoginToken` | **real** `:1422` |
| `/auth/token` | `routes.rs:25` | 26 | 2 | none | `renewToken` | **real** `:1437` |
| `/auth/sign-out` | `routes.rs:26` | 2 | 1 | none | `signOut` | **real** `:1436` |
| `/auth/me` | `routes.rs:27` | 20 | 1 | none | `currentUser` (metadata Query) | **real** |
| `/auth/roles` | `routes.rs:28` | 8 | 1 | none | **no metadata root on either side** — `roles` is a core `/graphql` Query and `/rest/roles` exists on both | n/a |
| `/auth/api-keys` | `routes.rs:29` | 11 | 3 | none | `createApiKey` | STUB |
| `/auth/api-keys/token` | `routes.rs:30` | 4 | 1 | none | `generateApiKeyToken` | STUB |
| `/auth/api-keys/revoke` | `routes.rs:31` | 1 | 1 | none | `revokeApiKey` | STUB |
| `/auth/verify-email` | `account_tokens.rs:58` | 5 | 3 | `pages/onboarding.rs:75` (used `:631`) | `verifyEmailAndGetLoginToken` | STUB |
| `/auth/resend-email-verification-token` | `account_tokens.rs:59` | 2 | 1 | `:76` (used `:539`) | `resendEmailVerificationToken` | STUB, and absent from `PUBLIC_AUTH_ROOT_FIELDS` |
| `/auth/email-password-reset-link` | `account_tokens.rs:63` | 5 | 1 | `auth.rs:415` | `emailPasswordResetLink` | STUB |
| `/auth/validate-password-reset-token` | `account_tokens.rs:67` | 4 | 1 | `:77` (used `:713`) | `validatePasswordResetToken` | STUB (a **Query** on the reference plane) |
| `/auth/update-password-via-reset-token` | `account_tokens.rs:71` | 4 | 1 | `:78` (used `:769`) | `updatePasswordViaResetToken` | STUB |
| `/auth/workspace-invitations` | `account_tokens.rs:75` | 22 | 4 | none | `sendInvitations` | STUB |
| `/auth/workspace-invitations/resend` | `account_tokens.rs:79` | 1 | 1 | none | `resendWorkspaceInvitation` | STUB |
| `/auth/workspace-invitations/delete` | `account_tokens.rs:83` | 2 | 1 | none | `deleteWorkspaceInvitation` | STUB |
| `/auth/workspace-invitations/accept` | `account_tokens.rs:87` | 6 | 1 | none | `signUpInWorkspace` | STUB |
| `/auth/otp/provision` | `two_factor.rs:1845` | 3 | 2 | none | `initiateOTPProvisioning` | STUB |
| `/auth/otp/provision-user` | `two_factor.rs:1846` | 1 | 1 | none | `initiateOTPProvisioningForAuthenticatedUser` | STUB |
| `/auth/otp/verify` | `two_factor.rs:1847` | 2 | 1 | none | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | STUB |
| `/auth/otp/tokens` | `two_factor.rs:1848` | 4 | 1 | none | `getAuthTokensFromOTP` | STUB |
| `/auth/otp/recovery/tokens` | `two_factor.rs:1849` | 4 | 1 | none | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | STUB |
| `/auth/otp/backup-codes` | `two_factor.rs:1850` | 4 | 2 | none | `generateTwoFactorAuthenticationBackupCodes` | STUB |
| `/auth/otp/backup-codes/status` | `two_factor.rs:1851` | 3 | 1 | none | `twoFactorAuthenticationBackupCodeStatus` | STUB |
| `/auth/otp/method/delete` | `two_factor.rs:1852` | 1 | 1 | none | `deleteTwoFactorAuthenticationMethod` | STUB |
| `/auth/otp/recovery/generate` | `two_factor.rs:1853` | 1 | 1 | none | `generateTwoFactorAuthenticationRecoveryCode` | STUB |
| `/auth/workspace` | `workspace_lifecycle.rs:1577` | 30 | 10 | none | **no `createWorkspace` on either plane** — `/rest/workspaces` exists on both | n/a |
| `/auth/workspace/activate` | `workspace_lifecycle.rs:1578` | 2 | 1 | none | `activateWorkspace` (present on the reference, different arg name) | STUB |
| `/auth/impersonate` | `workspace_lifecycle.rs:1579` | 8 | 3 | none | `impersonate` | STUB |
| `/auth/impersonation/tokens` | `workspace_lifecycle.rs:1580` | 2 | 2 | none | `getAuthTokensFromLoginToken` | **real** `:1422` |
| `/auth/stop-impersonation` | `workspace_lifecycle.rs:1581` | 4 | 2 | none | `stopImpersonation` | STUB |
| `/auth/sso/exchange-token` | `sso.rs:135` | 3 | 1 | none | `getAuthTokensFromSSOExchangeToken` | STUB |

## The other 10 registrations must NOT be dropped

The ledger scores 35 of the 45 registrations. The 10 that are **not** rows are parity surface, measured on
both sides in this capture: `/auth/apps/client-metadata.json` (`routes.rs:32`, both sides `200` on GET and
the same 94-byte 404 on POST) and the nine browser-redirect routes `sso.rs:120-126,130,131`, where the
**reference itself answers `302`** on GET and the port matches it for seven of them
(`/auth/google`, `/auth/google/redirect`, `/auth/microsoft`, `/auth/microsoft/redirect`,
`/auth/oidc/callback`, `/auth/oidc/login/{identityProviderId}`, `/auth/saml/login/{identityProviderId}`).
The reference has no REST *JSON* auth surface but it does have the SSO browser flow, so the row set is
"the JSON credential endpoints", not "everything under `/auth/`", and a sweep that deletes the SSO mounts
would create nine `route-missing` rows.

Two of the ten are divergent in a way no row currently scores, and neither is this lane's to fix:
`/auth/saml/metadata/{identityProviderId}` answers `200` on the port where the reference answers `302`, and
`/auth/saml/callback/{identityProviderId}` answers `415 text/plain` to a JSON POST where the reference
redirects `302` (both agree on `404` for GET). Recorded here so the SSO owner can decide whether the differ
should be sampling POST on the redirect mounts.

`/auth/saml/callback/{idp}` and `/auth/saml/metadata/{idp}` are also caller-less by literal grep only
because the harness builds those paths from variables (`sso.inc.sh:58/:76/:80` hit the `login` variants
with concrete UUIDs) — the same reason `/auth/oidc/login/{identityProviderId}` and
`/auth/saml/login/{identityProviderId}` looked droppable in the earlier census and are not. Literal-path
greps are a floor, never a ceiling.

## Item 3, the 404 pair — measured, and it says the drop is safe

Nothing had to be deleted to answer this: the tree already contains two auth routes that a previous fold
dropped, so their post-drop answer is on the wire.

| path | reference `:3001` POST `{}` | port `:3067` POST `{}` |
| --- | --- | --- |
| `/auth/workspace-from-invite-hash` (dropped) | `404 application/json; charset=utf-8`, 95 bytes | `404 application/json; charset=utf-8`, **95 bytes** |
| `/auth/workspace-invite-hash-valid` (dropped) | `404 …`, 96 bytes | `404 …`, **96 bytes** |
| `/auth/does-not-exist-xyz` (never registered) | `404 …`, 87 bytes | `404 …`, **87 bytes** |

The port's fallback is the reference's Nest-shaped 404, not the SPA shell:
`{"message":"Cannot POST /auth/does-not-exist-xyz","error":"Not Found","statusCode":404}` with
`application/json; charset=utf-8`. Byte counts agree because the body is the same template and the path
length is the only variable. So when a registration goes away the port answers `404` on that path, and the
plane-scoped `401` contract from `auth/error.rs` stops applying there (it is a handler-level answer, and
the handler is gone) — the coordinator's premise in item 3 is confirmed by measurement rather than argued.
For contrast, while still registered the port answers `422 text/plain; charset=utf-8` on the
body-deserialising routes and `401 application/json` on the credentialed ones — both non-404, which is what
keeps the row open.

## Legs that ran

* `cargo test -j 2 -p nudge-server --lib auth::` on the merged tip: **187 passed / 0 failed / 0 ignored**
  (`AUTH_LIB_RC=0`). The module's own pins therefore still hold with MC's auth roots wired against the
  grant — no test was edited and no registration was removed.
* `cargo fmt --all --check` **0**, `cargo test -p nudge-front-app --bin nudge-front-app` **506/0**,
  wasm clippy `-D warnings` **0** (measured on the previous merge of the same code; this merge brought
  0 `.rs` from main).
* Item 4 checked: `account_tokens.rs` registers 9 routes, all 9 have harness legs and 5 have frontend
  callers, so it leaves **no caller-less registration behind**. The two invite routes this lane already
  removed are gone from `router()` and the server pin `the_invite_hash_flows_are_routed_on_the_metadata_plane_only`
  keeps the count honest (it asserts exactly 9 `.route(` calls and the absence of both literals).

## What unblocks the 35 rows, in order

1. **meta-converge**: dispatch arms for the 22 STUB roots above (the 6 account/password ones first, since
   those are the only ones a frontend caller is waiting on), then removal from `STUB_ROOTS`.
2. **this lane**: move the 6 remaining frontend callers to the metadata plane, one flip-proven pin each,
   same idiom as `9aa40e48`.
3. **`rust/tools/**` owner** (or this lane, if the write set is extended for one step): retarget the 259
   harness legs to the roots named in the table — the token trio already has real arms, so
   `auth-e2e.sh:129-159` and the `e2e/*.inc.sh` token minters can move today; retire each path from
   `build-rest-route-artifact.py` `OPS` and add it to `REMOVED` (that file already lists the 5 retired
   paths, which is how the differ stops counting them); replace the `GET /auth/me` 401 canary with a
   metadata-plane guard leg, since `/auth/me` is port-only.
4. **then** the registrations drop, in one commit per plane-migration group, and the rows close.

Step 3 is on the critical path and is not blocked on meta-converge for 6 of the paths
(`/auth/check-user`, `/auth/login-token`, `/auth/tokens`, `/auth/token`, `/auth/sign-out`,
`/auth/impersonation/tokens`) — their replacement roots already have real arms.

## Trap worth carrying

`python3 -c "socket … bind(('127.0.0.1', 3067))"` with `SO_REUSEADDR` **succeeds while another process is
listening on `0.0.0.0:3067`**, so a bind test written that way reports a free port and the new server then
dies with `Address already in use` in its log while the old binary keeps answering requests — the first
capture this file ran was against a stale process until `lsof -a -p <pid> -d txt` caught it. Bind-test the
wildcard address, or probe `GET /healthz` first and require the listener's cwd/executable to be proven
before reusing the port.
