# drop-4 (2026-12-05) — REST auth registrations moved onto their metadata carriers

Base at authoring time: `feature/auth-transport-2` tip `82935e98` (already folded into
`origin/main` `882ee302`). Reference probed read-only over its `/metadata` plane; no reference row was
written by any probe in this directory (every mutation probe either failed validation by construction or
was a query).

## What this batch drops, and the carrier each one moves to

| dropped REST registration | metadata carrier (dispatch arm in `rust/crates/server/src/metadata/api/handlers.rs`) | reference evidence |
| --- | --- | --- |
| `POST /auth/api-keys` | `"createApiKey" if !ctx.is_query => create_api_key_root(ctx).await` | `ref-roots-2026-12-05.txt` — `createApiKey` declared; the REST path 404s on the reference (`ref-drop-paths-2026-12-05.txt`) |
| `POST /auth/api-keys/token` | `"generateApiKeyToken" if !ctx.is_query => generate_api_key_token_root(ctx).await` | `generateApiKeyToken` declared, argument shape in `ref-carrier-signatures-2026-12-05.txt` |
| `POST /auth/api-keys/revoke` | `"revokeApiKey" if !ctx.is_query => revoke_api_key_root(ctx).await` | `revokeApiKey` declared; REST path 404 on the reference |
| `POST /auth/workspace-invitations/delete` | `"deleteWorkspaceInvitation" if !ctx.is_query => delete_workspace_invitation_root(ctx).await` | `deleteWorkspaceInvitation` declared with the `appTokenId: String!` argument (validation refusal, not introspection) |
| `GET /auth/otp/backup-codes/status` | `"twoFactorAuthenticationBackupCodeStatus" if ctx.is_query =>` | `twoFactorAuthenticationBackupCodeStatus` declared |
| `POST /auth/otp/method/delete` | `"deleteTwoFactorAuthenticationMethod" if !ctx.is_query =>` | `deleteTwoFactorAuthenticationMethod` declared, argument `twoFactorAuthenticationMethodId: UUID!` |
| `POST /auth/otp/provision-user` | `"initiateOTPProvisioningForAuthenticatedUser" if !ctx.is_query =>` (`handlers.rs:273`) | root declared with type `InitiateTwoFactorAuthenticationProvisioning!`, anonymous frame matched byte for byte — see the seventh-drop section below |

Dead code removed with the registrations: the three `routes.rs` handlers plus their `AuthContext`
import, `ApiKeyTokenInput` and `RevokeApiKeyInput` in `api_keys.rs`, `backup_codes_status` /
`method_delete` and `DeleteMethodInput` in `two_factor.rs`, the `delete_invitation` handler in
`account_tokens.rs` (the shared `delete_workspace_invitation` implementation stays — the metadata root
calls it), and `provision_for_user` in `two_factor.rs` (`authenticated_user_id` keeps three other
callers, `initiate_provisioning` is what the carrier arm calls).

## Suite legs carried with the registrations (same commit)

`rust/tools/**` edits are limited to the legs that call a path this branch drops:

- `rust/tools/auth-e2e.sh` — new `md_*` consts/helpers in the existing idiom (`CREATE_API_KEY_QUERY`,
  `API_KEY_TOKEN_QUERY`, `REVOKE_API_KEY_QUERY`, `DELETE_INVITATION_QUERY`, `BACKUP_CODE_STATUS_QUERY`,
  `DELETE_TFA_METHOD_QUERY`; `md_create_api_key`, `md_api_key_token`, `md_revoke_api_key`,
  `md_delete_invitation`, `md_backup_code_status`, `md_delete_tfa_method`), then the api-key family
  (create ×4, token ×3, revoke, unknown-role, no-auth), the invitation-delete legs and the backup-code
  status / method-delete legs. Metadata answers HTTP 200 for refusals, so those decisions read
  `graphql_error_code()` / payload greps instead of the status.
- `rust/tools/e2e/workspace-lifecycle.inc.sh:110`–`:116` — create api key + mint token on the carriers.
- `rust/tools/e2e/account-tokens.inc.sh:257`, `:261` — invitation delete on the carrier.
- `rust/tools/e2e/two-factor.inc.sh:78`, `:138`, `:151`, `:155` — backup-code status and method delete.

## Legs deliberately NOT moved (carrier is not equivalent, measured)

- `/auth/sign-out` (`auth-e2e.sh:384`) — the metadata `signOut` arm passes `None` as the session token
  (`handlers.rs:2657`) and `session.rs:980`–`:982` only revokes a session for `Some`, and the metadata
  plane emits no `Set-Cookie`, so a moved leg would assert a cookie clear that cannot happen. Route kept.
- `findWorkspaceInvitations` — bare stub root (`service.rs:13470`, no dispatch arm before the stub
  fallthrough at `handlers.rs:285`); the 9 POST + 3 GET `/auth/workspace-invitations` legs stay on REST.
- `generateTwoFactorAuthenticationBackupCodes` (`service.rs:14225`) and
  `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` (`service.rs:14250`) — no dispatch arm, so
  `/auth/otp/backup-codes` and `/auth/otp/recovery/tokens` (two-factor.inc.sh `:133`, `:144`, `:147`) stay.
- `account-tokens.inc.sh:252`, `:265` — same stubbed roots.

## The seventh drop: `/auth/otp/provision-user` (added 2026-12-05 after the first six)

The carrier arm is real on this merged tree (`handlers.rs:273`
`"initiateOTPProvisioningForAuthenticatedUser" if !ctx.is_query =>`) and its body is a faithful
equivalent of the REST handler: same `crate::auth::two_factor::initiate_provisioning`, the same
reservation check on both sides of the write, the same `Missing authentication token` /
`Token invalid.` / `User not found` refusals.

Reference side, read-only (`ref-provision-user-2026-12-05.txt`, `probe-ref-provision-user.py`):

| leg | reference answer |
| --- | --- |
| `mutation { initiateOTPProvisioningForAuthenticatedUser { uri } }`, anonymous | `http 200`, `code=UNAUTHENTICATED`, `subCode=UNAUTHENTICATED`, `message="Missing authentication token"` |
| same root, `{ zzzNotAField }` | `GRAPHQL_VALIDATION_FAILED` `Cannot query field "zzzNotAField" on type "InitiateTwoFactorAuthenticationProvisioning".` |
| same root, no selection | `Field "initiateOTPProvisioningForAuthenticatedUser" of type "InitiateTwoFactorAuthenticationProvisioning!" must have a selection of subfields.` |
| control: unknown root | `Cannot query field "zzzDefinitelyNotARootField" on type "Mutation".` |

The two validation refusals name the type, so the root is declared on the reference; the anonymous
leg passing validation while answering `UNAUTHENTICATED` proves `uri` is a selectable field of that
type, and matches the port's arm byte for byte on code, subCode and message. Nothing executed: every
leg is either anonymous (the arm's first statement refuses) or invalid by construction (unknown root,
unknown argument, unknown selection field), so no reference row can be written by this probe.

`rust/UI_PARITY.md:13080` still lists `rust/tools/e2e/two-factor.inc.sh:169` as a caller of the route;
that line is now the carrier call, and `rust/FEATURE-PARITY.md:765` still calls the root `stub`
(`metadata/api/service.rs:11000`) while the arm at `handlers.rs:273` supersedes it. Both are the
coordinator's files and both are instrument-owned, so they are flagged here rather than edited.

## Two assertions corrected against the writer, not guessed

The metadata frame is `{"message","extensions":{"code","subCode",…}}`, and
`graphql_error_code()` reads the first `"code":"`, which is `extensions.code`
(`rust/tools/auth-e2e.sh:60`).

- `mint refused the expired key` (`auth-e2e.sh:488`) asserted `code = API_KEY_EXPIRED`. Wrong:
  `auth/api_keys.rs:134-139` raises `AuthError::new(403, "API_KEY_EXPIRED", …)`, and
  `metadata/api.rs:82` `from_auth_error` matches only UNAUTHENTICATED / FORBIDDEN_EXCEPTION /
  USER_ALREADY_EXISTS / USER_NOT_FOUND / WORKSPACE_NOT_FOUND / INVALID_INPUT / the two TFA codes, so
  any other code falls to `_ => Self::internal(message)` → `extensions.code =
  INTERNAL_SERVER_ERROR`, with the reason in `subCode` (`errors.rs:62` `with_sub_code`). This is the
  same split already documented for the superseded-session leg at `auth-e2e.sh:397-400`. The leg now
  asserts both: `mint refusal frame` = INTERNAL_SERVER_ERROR and `mint refused the expired key` =
  `error_sub_code()` API_KEY_EXPIRED, plus the existing message grep.
- `unknown role code` (`auth-e2e.sh:517`) asserts `code = NOT_FOUND`, which is right for a different
  reason than the note claimed: `handlers.rs:1920-1952` intercepts `missing_role_failure` and returns
  `role_lookup_error()` (`handlers.rs:1971`), i.e. `GraphQlError::not_found("Could not find flat entity
  in maps").with_sub_code("ENTITY_NOT_FOUND")`, so the frame is NOT_FOUND + ENTITY_NOT_FOUND and the
  reference's own message is reproduced by the port. Kept, and the subCode is now named in this file.

The `revoked api key rejected` (`:476`) and `expired api key rejected` (`:511`) legs assert
`code = FORBIDDEN`; that holds because `AuthError::forbidden` sets `code = "FORBIDDEN_EXCEPTION"`
(`auth/error.rs:75-77`), which `from_auth_error` maps to `Self::forbidden` → FORBIDDEN.

## Block B, measured rather than asserted

The rebrief says "`/auth/me` without a token must answer 401, not 403". Both halves of that need a
correction, and the correction changes what the fix is:

- `/auth/me` is not a route on either side. The reference answers
  `404 {"message":"Cannot GET /auth/me","error":"Not Found","statusCode":404}` for GET and the POST
  variant for POST (`ref-missing-token-rebaseline-2026-12-05.txt`, 12 legs), and the port does not
  register it at all — `routes.rs:18-22` is the whole credential router and
  `the_current_user_flow_is_routed_on_the_metadata_plane_only` (`routes.rs:280`) pins its absence. So
  there is no 401-vs-403 question for that path; a 401 there would be a regression.
- The 401-vs-403 rule is real, but it is about a **registered** `/auth/*` route reached without a
  credential. That already holds and is pinned byte-exactly: `AuthError::missing_credential` branches
  on `AUTH_SURFACE_PREFIX` (`auth/error.rs:39-45`) and
  `a_credential_less_auth_surface_request_answers_the_unauthenticated_leg` (`auth/error.rs:168`)
  asserts `401` + `{"statusCode":401,"messages":["Missing authentication token"],"error":"UNAUTHENTICATED"}`,
  while the two sibling tests keep `403`/`FORBIDDEN_EXCEPTION` for the non-`/auth` planes
  (`/rest/people`, `/metadata`). The suite legs agree: `/auth/workspace`, `/auth/impersonate` and
  `/auth/stop-impersonation` without a token answer 401 (`workspace-lifecycle.inc.sh:33, :74, :97`).
  Nothing in this batch changes that behaviour, so nothing here weakens it either.
- Where the "401" actually lives: the reference's anonymous credential check is a **GraphQL extension
  code**, not a transport status. Measured on the live reference (`ref-metadata-anon-frames-2026-12-05.txt`):
  `POST /metadata { currentUser { id } }` with no bearer answers **HTTP 200** with
  `extensions.code = "UNAUTHENTICATED"`, `subCode = "UNAUTHENTICATED"`, message
  `"Missing authentication token"` and `userFriendlyMessage` as a plain **string**; the core `/graphql`
  plane answers the same 200 with message `"Authentication required"` and `userFriendlyMessage` as an
  **object** `{id:"z+7x/s", message}`; only the REST data plane (`GET /rest/companies?limit=1`) uses a
  real HTTP status — `403 FORBIDDEN_EXCEPTION`. The port matches all three: `metadata/api.rs:89-94` maps
  `AuthError::missing_authentication_token()` to that exact payload, reached from the product dispatch at
  `:532`/`:671` through `credential_rejection` (`:810`), and `metadata/api.rs:1615-1631` pins the bytes
  while `:1634-1648` pins the object shape. So Block B needs no code change from this lane: the frame the
  ledger is scoring is already the reference's, and the two routes that would have diverged (`/auth/me`)
  are gone on both sides. The remaining auth-plane work is the three family-A roots
  (`getAuthTokensFromOTP`, `getAuthTokensFromTwoFactorAuthenticationRecoveryCode`,
  `initiateOTPProvisioning`) that are not in `PUBLIC_AUTH_ROOT_FIELDS` yet
  (`metadata/api/handlers.rs:1415-1434`) — that is meta-converge's move, and this lane stays out of it.

## The reference's-answer pin for a dropped path (rebrief item c)

`routes/mod.rs` already produces the reference's frame for any unregistered or method-mismatched API
path: `cannot_route_response` writes
`{"message":"Cannot {METHOD} {path}","error":"Not Found","statusCode":404}` with
`application/json; charset=utf-8` and an ETag, `not_found_fallback` skips the SPA shell for
`owns_api_path` (`/app /application-registration-claim /auth /file /graphql /metadata /rest`), and
`method_mismatch_as_not_found` turns the bodyless 405 into the same 404 — which is why `POST /auth/me`
and `GET /auth/me` both read like Nest on the port too.

`a_dropped_auth_path_answers_the_reference_cannot_route_frame` (`auth/routes.rs`, new in this batch)
pins both halves: none of the seven dropped paths is registered anywhere under `auth/**` (it reads all
five router files, so a route revived in `sso.rs` or `workspace_lifecycle.rs` is caught too), and the
mount file still carries the `/auth` prefix, the `Cannot {} {}` message and the `error`/`statusCode`
keys. Its flip is `mount-flip-2026-12-05.sh`: remove `    "/auth",` from `API_PREFIXES` (anchor count
verified 1) and require this pin to go red, then restore byte-identically. `routes/mod.rs` is not this
lane's file, so it is edited only inside that run, exactly like `handlers.rs`.

The measured half needs a boot: the port side of the 404 pairs is still `Connection refused` in
`ref-missing-token-rebaseline-2026-12-05.txt` because nothing listens on 3000 while the gate holds the
window. That capture is owed, not skipped.

### Extended to eleven paths, and the flip that proves the list bites

The `dropped` array now also names `/auth/check-user`, `/auth/login-token`, `/auth/me` and `/auth/roles` —
the paths an earlier wave removed — because `ref-already-dropped-paths-2026-12-05.txt` measures the
reference's 404 for all of them (GET and POST), and a pin that only guards this batch's seven lets an
older drop be quietly re-registered. Each of the four reads zero `.route("…")` in the product region of
all five router files, and the single literal per path is the older absence pin's own string. A static
re-read of every assertion in the pin against the tree (11 paths × 5 files, 6 mount literals, 6
`include_str!` targets) returns 0 failures; `rustfmt --check` reads 0.

`mount-flip-2026-12-05.sh` proves the mount half, and neither it nor `carrier-flip-2026-12-05.sh` would
notice entries deleted from the array, so `paths-flip-2026-12-05.sh` covers that: it re-registers each of
the eleven paths in turn inside `sso.rs`'s router and requires the frame pin to fail. `sso.rs` is the
injection target because it is the only router file with no pin slicing its own `pub fn router()` —
`account_tokens.rs:2019` asserts a `.route(` count of 2, so injecting there would go red for the wrong
reason. The script distinguishes a compile failure from a bite: no `^test result:` line prints
`COMPILE_ERROR_<path>` instead of a pass, because a broken injection would otherwise masquerade as
evidence. Both `sso.rs` and `handlers.rs` are edited only inside their runs and restored from byte copies.

## Base and row-count expectation

Merged `origin/main` `9303c932` (batch BB publish + splice repair + audit refresh; the two commits past
the briefed `882ee302`) — clean, no `auth/**` overlap: the merge touched `rust/UI_PARITY.md`,
`rust/parity/objective-completion-audit.md` and `rust/tools/api-surface-diff.py` only.

The rebrief's 25-row inventory is measured at label `2026-12-05-31cf5e7f-seeded`, i.e. before this
branch's drops landed: its anchors `routes.rs:23-25` (api-keys), `account_tokens.rs:62`
(invitations/delete), `two_factor.rs:1851/1852` (backup-codes/status, method/delete) and `:1846`
(provision-user) name routes that are gone on this branch. Expectation stated **before** measuring:
`rest-route-extra` 25 → 18 and the ledger total 29 → 22, with the 18 survivors exactly the blocker
table above. If the re-measure lands elsewhere, the difference is the finding.

### Measured, after the batch-BE publish

The BE fold `d43dc97c` has `parents = 9303c932 + fc17c2a5`, so it carried the six-drop commit and not
this branch's later three: `7af9b5d9`, `d20c3fea` and `c5635c3e` are `NOT_IN_MAIN` under
`git merge-base --is-ancestor`, and the tip's `two_factor.rs` still registers
`.route("/auth/otp/provision-user", post(provision_for_user))`. The fold's own delta against
`fc17c2a5` is `rust/tools/api-surface-diff.py` (+12/−3) only, so nothing of the six was re-worded.

The published ledger (`433bf1ff`, label `2026-12-05-d43dc97c-seeded`, `rows=23 apiDivergences=23
dataDerived=0 gaps=0`, 23 groups) therefore already absorbs six of the seven: `rest-route-extra`
**25 → 19**, of which **19 name `/auth/`** — that is the eighteen survivors plus the still-charged
`/auth/otp/provision-user` (`grep 'rest-route-extra' rust/UI_PARITY.md | grep -c '/auth/otp/provision-user'`
= 1). Re-measured after this branch folds, expectation stated before measuring: **19 → 18
`rest-route-extra`, ledger total 23 → 22.** The `a_dropped_auth_path_answers_the_reference_cannot_route_frame`
pin and `mount-flip-2026-12-05.sh` are likewise still branch-only.


## Part C — the remaining `/auth/*` registrations and exactly what blocks each

Eighteen of the ledger's `rest-route-extra` rows survive this branch (the 25 minus the seven dropped
here). The `sso.rs:120-132` GET redirects and SAML/OIDC callbacks are not rows — the upstream
controllers declare them, so they are parity-retained and stay — and `/auth/apps/client-metadata.json`
is a public document route, not a credential flow. No frontend caller exists for any of the eighteen:
`grep -rn "/auth/<path>" front-app front-core front-design` returns 0 for all fifteen probed paths, so
the only consumers are `rust/tools/**` legs — which is why the routes are droppable at all once a
carrier answers.

| registration | carrier (state on this merged tree) | blocker class |
| --- | --- | --- |
| `routes.rs:18` `/auth/sign-up` | `signUp` REAL `handlers.rs:1465` | transport: metadata plane writes no `Set-Cookie` (0 files under `metadata/` mention `set_cookie`/`SET_COOKIE`); the leg asserts a session cookie |
| `routes.rs:19` `/auth/tokens` | `getAuthTokensFromLoginToken` REAL `handlers.rs:1449` | transport: same, the cookie-bridge legs at `auth-e2e.sh:410` need the `twenty-session` writer |
| `routes.rs:20` `/auth/token` | `renewToken` REAL `handlers.rs:1464` | transport: same |
| `routes.rs:21` `/auth/sign-out` | `signOut` REAL `handlers.rs:1463` | transport + behaviour: the arm passes `None` as the session token (`handlers.rs:2657`) and `session.rs:980-982` only revokes for `Some`; the leg asserts the `Expires=Thu, 01 Jan 1970…` clear from `routes.rs:145` |
| `account_tokens.rs:59` `/auth/workspace-invitations` (get,post) | POST `sendInvitations` REAL `handlers.rs:281`; GET `findWorkspaceInvitations` NO-ARM | arming (GET half) |
| `account_tokens.rs:63` `/auth/workspace-invitations/accept` | `signUpInWorkspace` NO-ARM | arming |
| `two_factor.rs:1808` `/auth/otp/provision` | `initiateOTPProvisioning` NO-ARM | arming; reference args measured: `loginToken: String!`, `origin: String!` |
| `two_factor.rs:1809` `/auth/otp/provision-user` | — | DROPPED by this batch |
| `two_factor.rs:1809` (post-drop) `/auth/otp/verify` | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` NO-ARM | arming |
| `two_factor.rs:1810` `/auth/otp/tokens` | `getAuthTokensFromOTP` NO-ARM | arming + transport |
| `two_factor.rs:1811` `/auth/otp/recovery/tokens` | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` NO-ARM | arming + transport |
| `two_factor.rs:1812` `/auth/otp/backup-codes` | `generateTwoFactorAuthenticationBackupCodes` NO-ARM | arming |
| `two_factor.rs:1813` `/auth/otp/recovery/generate` | `generateTwoFactorAuthenticationRecoveryCode` NO-ARM | arming |
| `sso.rs:135` `/auth/sso/exchange-token` | `getAuthTokensFromSSOExchangeToken` NO-ARM | arming |
| `workspace_lifecycle.rs:1577` `/auth/workspace` | no root on either side (absent from `build-rest-route-artifact.py` `OPS`) | no carrier exists — needs a design decision, not an arm |
| `workspace_lifecycle.rs:1578` `/auth/workspace/activate` | `activateWorkspace` NO-ARM | arming |
| `workspace_lifecycle.rs:1579` `/auth/impersonate` | `impersonate` NO-ARM | arming |
| `workspace_lifecycle.rs:1580` `/auth/impersonation/tokens` | `getAuthTokensFromLoginToken` REAL | transport (cookie) |
| `workspace_lifecycle.rs:1581` `/auth/stop-impersonation` | `stopImpersonation` NO-ARM | arming |

Counts: 11 rows blocked on an unarmed metadata root, 5 of the 19 also blocked on the missing
`Set-Cookie` writer, 1 (`/auth/workspace`) with no carrier on either plane. Every one of those arms is
in `metadata/api/handlers.rs`, which meta-converge owns; this lane touches none of it.

### What the reference actually answers for each of the eighteen

`probe-ref-all-auth-paths.py` → `ref-all-auth-paths-2026-12-05.txt`: 26 anonymous legs (GET and POST,
one per method the port registers) across every path in the rebrief's 25-row inventory, including
`/auth/otp/provision-user`, which the earlier `ref-drop-paths-2026-12-05.txt` did not cover. Result:
**25 of 26 answer `404` with `{"message":"Cannot {METHOD} {path}","error":"Not Found","statusCode":404}`
over `application/json; charset=utf-8`; the only 200 is `GET /auth/apps/client-metadata.json`.**

Two consequences for the remaining work. First, the target behaviour is the same for all eighteen: the
reference does not serve any of these paths, so each row closes the same way the seven did — and the
frame they must answer is already the one `routes/mod.rs:103` writes, so no per-path handler is needed.
Second, nothing here is droppable by this lane alone: every one of the eighteen has at least one
`rust/tools/**` leg riding on it, and the carrier that would take the leg is either unarmed or has no
cookie writer, which is the arming/transport column above. The 404 evidence is staged so the removal is
a one-line change per route once a carrier exists, not a fresh measurement.

The legs are anonymous and every body is either absent or invalid by construction (`{}` against a root
that needs a credential), and no POST was sent to a credential-free path, so no reference row can be
written; `/auth/me` and `/auth/roles` are included as controls and reconfirm the 404 that Block B rests
on.

### Driver legs left on `/auth/login-token` by an earlier drop

`leg-scan.sh` (comment lines filtered) finds six legs in five tools that still mint credentials over the
REST route this repo dropped in a previous wave — the port no longer registers it, only the absence pin
matches the literal (`routes.rs:307`), and the reference 404s it too
(`ref-already-dropped-paths-2026-12-05.txt`: GET and POST `/auth/login-token`, plus `/auth/check-user`,
`/auth/tokens`, `/auth/api-keys`, `/auth/roles`).

| tool | leg | what it does there |
| --- | --- | --- |
| `access-group-parity.py:122` | `nudge_login` | POSTs email+password, retries twice |
| `email-flow-e2e.py:130` | unverified-email refusal | asserts `status == 403 and "EMAIL_NOT_VERIFIED" in body` |
| `perf-mint-token.py:46,:48` | mint then exchange | feeds `wire-deprecation-capture.py`, the only tool with a real dependent |
| `record-validation-live.py:129,:140` | `login()` | then POSTs `/auth/tokens` (still registered, so this half still works) |
| `user-shape-probe.py:56` | `port_token()` | already tolerates a `{"data":{…}}` shape at `:65` |

Each of them now receives `{"message":"Cannot POST /auth/login-token","error":"Not Found","statusCode":404}`
from a booted port. Nothing runs them: `.github/workflows/ci.yml` names none of the five,
`rust/tools/test-workspace.sh` never invokes them, and the only textual references are generated repowiki
docs — which is why the suites stayed green through the drop. The carrier pair is
`getLoginTokenFromCredentials` → `getAuthTokensFromLoginToken` (REAL, `handlers.rs:1449`), and the
`email-flow-e2e.py:130` assertion moves to the `code`/`extensions.subCode` pair rather than losing its
strength, the way `auth-e2e.sh:495-496` already reads a refusal. Rewriting them needs a booted port to
validate against, so they are recorded as this lane's next block rather than changed unverified in a
window that is closed.


## Error-contract row (resend invitation, dead appToken)

Both sides measured, port from `rust/parity/auth-transport-2/resend-2026-12-05/port-resend-2026-12-05.txt`,
reference read-only (`/tmp/at-ref-apptoken-2026-12-05.txt`, rerun byte-identical):

| case | reference | port |
| --- | --- | --- |
| `resendWorkspaceInvitation` dead uuid | `http 200`, `code=INTERNAL_SERVER_ERROR`, **no `subCode`**, `message="Invalid appToken"`, `extensions.userFriendlyMessage` present (captured truncated at `Ther…`) | `http 200`, `code=INTERNAL_SERVER_ERROR`, `subCode=INVALID_INVITATION`, `message="Invalid appToken"` |
| `resendWorkspaceInvitation` non-uuid string | `http 200`, `code=INTERNAL_SERVER_ERROR`, no `subCode`, `message=invalid input syntax for type uuid: "not-a-uuid"` | `http 200`, same code, same raw Postgres message |
| anonymous | `http 200`, `code=UNAUTHENTICATED`, `subCode=UNAUTHENTICATED`, `message="Missing authentication token"` | same |

So the non-uuid and anonymous cases already agree; the only divergence is the port's extra
`extensions.subCode = "INVALID_INVITATION"`, written by the fallthrough `mapped.with_sub_code(error.code)`
at `rust/crates/server/src/metadata/api.rs:112` from `AuthError::new(403, "INVALID_INVITATION", …)` at
`rust/crates/server/src/auth/account_tokens.rs:1553` and `:1556`. The reference does **not** answer
`BAD_USER_INPUT` for any of these — its `BAD_USER_INPUT` only appears for a genuinely missing required
variable. The port's friendly-message text lives at
`rust/crates/server/src/metadata/api/handlers.rs:2079`.


## Derived from the writer, not guessed (re-checked on the merged tree)

The three reads this batch changed were re-derived from the code that writes them, which is the strongest
proof available while the build window is closed:

| leg | writer chain |
| --- | --- |
| `auth-e2e.sh:495` `mint refusal frame` = `INTERNAL_SERVER_ERROR` and `:496` `mint refused the expired key` = `API_KEY_EXPIRED` | `api_keys.rs:134-139` raises `AuthError::new(403, "API_KEY_EXPIRED", "This API Key has expired")`; `"API_KEY_EXPIRED"` appears in exactly one file repo-wide, so `metadata/api.rs:96-110` matches no arm and takes `_ => Self::internal(message)`, then `:112 mapped.with_sub_code(error.code)` puts the reason in `extensions.subCode`. The plane answers HTTP 200, so `check "minting for expired key rejected" 200` is the writer's status, not a relaxed one. |
| `two-factor.inc.sh:169` asserts the body carries `"uri":"otpauth://totp/` | the carrier `initiate_otp_provisioning_for_authenticated_user_root` returns `json!({"__typename": "InitiateTwoFactorAuthenticationProvisioning", "uri": uri})`, and `uri` comes from `crate::auth::two_factor::initiate_provisioning`, whose format string is `otpauth://totp/{issuer}:{email}?…` (`two_factor.rs:170-172`). |
| the same leg's `provisioning answered without error` | `graphql_error_code()` (`auth-e2e.sh:60`) reads the first `"code":"`, which in a refusal is `extensions.code`; a success payload has no `errors` array, so the field is empty. |

The provisioning root is also covered inside the metadata plane's own harness test
(`handlers.rs:8710`, `:8747`, `:8821` — anonymous refused, node carries an `otpauth` uri, a repeat call
answers a uri), so the carrier's response shape is already pinned by a leg the canonical gate runs.

## Carrier frames the ports must reach (coordinator's battery, cross-checked against the tree)

Read-only reference battery, families as reported. Cross-checked against `PUBLIC_AUTH_ROOT_FIELDS`
(`metadata/api/handlers.rs:1415-1434`) on the merged tree:

| family | roots | state on this tree |
| --- | --- | --- |
| A — resolver runs with no bearer | `getAuthTokensFromSSOExchangeToken`, `signUpInWorkspace` | already public → the arms answer the reference's argument refusals |
| A — same | `getAuthTokensFromOTP`, `getAuthTokensFromTwoFactorAuthenticationRecoveryCode`, `initiateOTPProvisioning` | **not public yet** — meta-converge owns that move, this lane does not duplicate it |
| B — a bearer is required | `generateTwoFactorAuthenticationRecoveryCode`, `generateTwoFactorAuthenticationBackupCodes`, `impersonate`, `stopImpersonation`, `activateWorkspace` | correctly absent from the public list, so a credential-less call reaches `credential_rejection` → "Missing authentication token" |

All family-A/B roots answer HTTP 200 with the reason in `extensions.code`/`.subCode` and `setCookie=null`,
which is the same plane contract `ref-metadata-anon-frames-2026-12-05.txt` records.

`findWorkspaceInvitations` is a **list**, not a connection: the reference rejects `edges` with
`GRAPHQL_VALIDATION_FAILED "Cannot query field edges on type WorkspaceInvitation"`. That is the GET half
of the `/auth/workspace-invitations` row (`account_tokens.rs:59`), so when that root is armed the port's
node must be a bare array and any port-side leg that reads `edges` would be arming the wrong shape — the
carrier must be pinned against a list selection, not a relay one.

## Pin note

Four new absence-plus-carrier pins (`routes.rs`, `two_factor.rs` ×2, `account_tokens.rs`) follow the
existing `include_str!` idiom. Two pre-existing positive assertions in
`the_resend_invitation_flow_is_routed_on_the_metadata_plane_only` and
`the_delete_invitation_flow_is_routed_on_the_metadata_plane_only` read the whole file (`source`), which
makes them true from their own literal; they now read the region before `#[cfg(test)]` (`product`).

## Status of the checks

`rustfmt --check` clean on the four edited `.rs`; all four shell files pass `sh -n`; a python re-run of
every assertion in the three pins against the tree reads 0 failures (that is a text check, not a cargo
run), and the same re-read after merging `origin/main` `882ee302` still reads 0 — the merge neither
re-registered a dropped route nor re-worded any carrier arm these pins match.

### The `carriers-full` suite run is an environment event, not a verdict

`drop4-suite-run.sh carriers-full` booted the 11:11 binary (built before this batch's drops) on the
shared `nudge_ui_parity` and reported **378 checks / 62 failures**
(`/tmp/drop4-suite-carriers-full.log`). Its boot log carries
**6 × `terminating connection due to administrator command`** plus
`workspace standard object seeding failed after activation` at 05:35:34Z: a peer recreated the database
under the run. That explains the shape of the red — `roles listed` passes on status while
`roles listed without error` and `admin role found` fail, so the api-key legs receive an empty `roleId`
and the whole family cascades (`create answered without error`, `key id present`, `token present`,
`revokedAt set`). The same labels pass on the 2026-12-04 tracked runs with an intact database, so this is
not evidence that the carriers are broken — and it is not evidence that they work either. The verdict
needs a rebuild from this tree plus a run whose schema stamps agree before and after.

Still pending after the rebuild: `cargo fmt --check`, `cargo clippy -j 2 -p nudge-server --all-targets
-- -D warnings`, `cargo test -p nudge-server --lib -- auth::`, the seven carrier-absence flips
(`carrier-flip-2026-12-05.sh`, anchors verified unique on this tree), the booted 404 capture for the
seven dropped paths and the port half of `ref-missing-token-rebaseline-2026-12-05.txt` (its
`GET /auth/me` leg reads `Connection refused` because nothing is listening on 3000 right now), plus a
clean `auth-e2e.sh` run with `DB_STATE`/`SCHEMA_*` stamps agreeing before and after.

`rustfmt --edition 2021 --check` is already clean on all four edited `.rs` files and `sh -n` passes on
all four edited shell files at this commit.

## Batch BF: the arming revision, and the arm census I had wrong

The coordinator armed `5bb8eba7` as this lane's BF half. That revision is three commits behind the
then-pushed tip `65c7c0ee`, and the difference cannot change a product verdict: the newer
`c1563f49` touches `auth/routes.rs` only at `:406` and `:414`, both after `#[cfg(test)]` at `:194`.
`5bb8eba7` already carries the drop that closes a row - its `two_factor.rs` registers `:1782`-`:1787`
and has no `provision-user` route.

A retraction first. I reported that only `createApiKey` and `currentUser` are armed in the metadata
dispatcher. That was a single-spelling grep. `arm2-census.sh` reads both spellings, which is what
`build-rest-route-artifact.py:101` `port_op_status` does - it resolves a `const X: &str = "root"`
alias before it looks for a fat arrow. At `origin main` the armed set is:

| root | arm site | spelling |
| --- | --- | --- |
| `initiateOTPProvisioningForAuthenticatedUser` | `handlers.rs:273` | guarded string, `if !ctx.is_query` |
| `sendInvitations` | `handlers.rs:281` | guarded string, `if !ctx.is_query` |
| `getAuthTokensFromLoginToken` | `handlers.rs:1449` | `GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD` in `dispatch_public` |
| `signOut` | `handlers.rs:1463` | `SIGN_OUT_FIELD` |
| `renewToken` | `handlers.rs:1464` | `RENEW_TOKEN_FIELD` |
| `signUp` | `handlers.rs:1465` | `SIGN_UP_FIELD` |

and the rest of the roots the open rows name are `StubRoot{ name: ... }` entries in
`metadata/api/service.rs` (341 of them), which is why `arm2-census.sh` prints `STUB` rather than
`NO_ARM` for `getAuthTokensFromOTP`, `getAuthTokensFromTwoFactorAuthenticationRecoveryCode`,
`initiateOTPProvisioning`, `getAuthTokensFromSSOExchangeToken`, `signUpInWorkspace`,
`generateTwoFactorAuthenticationRecoveryCode`, `generateTwoFactorAuthenticationBackupCodes`,
`verifyTwoFactorAuthenticationMethodForAuthenticatedUser`, `impersonate`, `stopImpersonation`,
`activateWorkspace`, `findWorkspaceInvitations`.

## The 19 rows, scored with the instrument's own two conditions

`readiness.sh` reproduces the differ's classifier at `build-rest-route-artifact.py:281` (carrier
implemented AND zero caller sites) and its output is tracked as
`readiness-HEAD-2026-12-05.txt`:

* closed by this branch, 1 row: `/auth/otp/provision-user` (`two_factor.rs:1809` on main) - arms=1,
  regs=0, tool_legs=0 at HEAD.
* carrier armed but callers remain, 6 rows: `/auth/workspace-invitations` (`account_tokens.rs:58`,
  19 legs, and only its POST half - the GET half needs `findWorkspaceInvitations`, a stub),
  `/auth/sign-up` (`routes.rs:18`, 17 legs), `/auth/tokens` (`:19`, 10), `/auth/token` (`:20`, 14),
  `/auth/sign-out` (`:21`, 1), `/auth/impersonation/tokens` (`workspace_lifecycle.rs:1580`, 3 legs -
  the differ maps it to `getAuthTokensFromLoginToken`, which I flag as a suspect mapping rather than
  trust).
* blocked on a stub root, 12 rows, including `/auth/workspace` (`workspace_lifecycle.rs:1577`) which
  has no root in the instrument's map at all.

## `/auth/me` re-probed live, and the cookie claim measured

`probe-auth-me-status.py` against the running reference: `GET /auth/me` and `POST /auth/me` answer
**404** `{"message":"Cannot GET /auth/me",...}` with no bearer and with an invalid bearer.
`/auth/roles` is 404 on the reference too. `/rest/people` answers **403**
`{"statusCode":403,"messages":["Missing authentication token"],"error":"FORBIDDEN_EXCEPTION"}`.
So the 401-vs-403 pair the brief carries is the metadata plane's `extensions.code` and the REST
guard's 403 on a different path, not the HTTP status of `/auth/me`. Output:
`ref-auth-me-status-2026-12-05.txt`.

`probe-ref-carrier-cookies.py` exercises the carriers with payloads invalid by construction, so
nothing can be written on the reference, and measures the cookie contract: `signOut` answers
`data {"signOut": true}` for an anonymous caller with **`set-cookie: None`** - a success path, which
proves no-cookie-on-the-carrier on that root. The other five probes stop at
`GRAPHQL_VALIDATION_FAILED` for a missing subfield selection, so their success-path cookie state is
unmeasured here, and I did not mint a real credential on the reference because `signUp` persists a
workspace and a user. One more shape correction from the same run: `initiateOTPProvisioning` is a
**Mutation** on the reference (`Cannot query field "initiateOTPProvisioning" on type "Query"`), and
the port's armed arm at `handlers.rs:273` is the differently-named
`initiateOTPProvisioningForAuthenticatedUser`, so the differ's `OPS` pair for
`/auth/otp/provision` names a root the port does not arm.

## Why the window stayed shut even with the fleet idle

At 07:00Z `cargo=0`, `rustc=0`, no `gate-batch.sh`/`test-workspace.sh` process - yet usable RAM is
3.52 GiB and swap used is 5.44 GiB, because the compressor and the reference VM hold the rest. The
first `window-wait2.sh` printed an empty swap value, and an empty value compared as `0 < 3`, which
would have opened the window on a vacuous truth; the measurement is now python and a non-numeric
field makes the loop skip instead of fire. `TEST=1 sh window-wait2.sh` prints the real numbers
before the monitor is armed.




## Batch BG: the 18 remaining rows, scored per verb against the carrier plane

The coordinator's block is 18 `rest-route-extra` rows on `origin/main` `4a5271da`
(`grep -c 'rest-route-extra.*/auth/' rust/UI_PARITY.md` = 18, lines 6960-6977). I refused to answer
that from memory, so `carrier-equivalence.py` now scores every path the five auth routers actually
mount (28 of them) against the metadata carrier: the mapped root, whether a dispatch arm exists and
on which line, which auth service each side calls, which arguments each side reads, whether the REST
handler touches the session-cookie surface, and the leg counts in `rust/tools`. Output is tracked as
`carrier-equivalence-HEAD-4a5271da.txt`. Verdicts: **DROP 0, CARRY-COOKIE 5, CARRY 23.**

Two structural facts decide all 18, and both are measurements, not opinions:

**1. The metadata dispatch plane has no request headers.** `grep -c HeaderMap
metadata/api/handlers.rs` = **0**. Every carrier arm is either `(state, selection, variables)` or
`(ctx)`, so a carrier can neither read a `twenty-session` cookie nor emit `Set-Cookie`. The port's
cookie surface therefore lives only in REST handlers: `auth/session.rs:1217`
`issue_session_for_token_pair` is reached from `auth/routes.rs:59` (`/auth/sign-up`), `:90`
(`/auth/tokens`), `:113` (`/auth/token`), `auth/two_factor.rs:1674` (`/auth/otp/tokens`),
`:1712` (`/auth/otp/recovery/tokens`), `auth/sso.rs:88` (`/auth/sso/exchange-token`) and
`auth/workspace_lifecycle.rs:1455` (`/auth/impersonation/tokens`); the clear half
(`session_cookie_clear_values`) from `auth/routes.rs:145` (`/auth/sign-out`) and
`auth/workspace_lifecycle.rs:1563`. Those four `routes.rs` rows are CARRY-COOKIE: their carriers
(`signUp` @ `handlers.rs:1465`, `getAuthTokensFromLoginToken` @ `:1449`, `renewToken` @ `:1464`,
`signOut` @ `:1463`) do reach the same service call - `service::sign_up`,
`service::get_auth_tokens_from_login_token`, `service::renew_token`, `session::sign_out` - so the
*token* contract is carried, but the cookie contract has no home until the dispatch plane takes
headers. Dropping the route today would delete the coverage, not move it, and the sign-out half is
worse: `handlers.rs:2657` calls `session::sign_out(state, None, refresh_token)`, i.e. it revokes only
the `appToken` row (`session.rs:1009`) and never the session row
(`revoke_session_by_token`, `session.rs:981`), so a carrier-only sign-out leaves a presented session
cookie usable. `auth-e2e.sh:440-442` is the leg that proves it, and it is exactly the kind of leg I
must not weaken.

**2. Thirteen roots are declared but unarmed.** `STUB_ROOTS` in `metadata/api/service.rs:13178` is a
schema-shape table (name / kind / return_type), not an implementation flag - `signOut` and
`getAuthTokensFromLoginToken` appear there and are armed. What matters is the arm:
`handlers.rs:267-282` carries `resendWorkspaceInvitation`,
`deleteTwoFactorAuthenticationMethod`, `revokeApiKey`, `generateApiKeyToken`,
`initiateOTPProvisioningForAuthenticatedUser`,
`twoFactorAuthenticationBackupCodeStatus`, `deleteWorkspaceInvitation`, `createApiKey`,
`sendInvitations`, and the upload gate, and `dispatch_public` (`:1441`) carries
the four token roots at `:1449`/`:1463`/`:1464`/`:1465`. Everything else falls to
`handlers.rs:285` `name if super::service::stub_root(name).is_some() => stub_root(ctx).await`, which answers the stub
refusal. Unarmed roots blocking my rows: `initiateOTPProvisioning`, `getAuthTokensFromOTP`,
`getAuthTokensFromTwoFactorAuthenticationRecoveryCode`,
`verifyTwoFactorAuthenticationMethodForAuthenticatedUser`,
`generateTwoFactorAuthenticationBackupCodes`, `generateTwoFactorAuthenticationRecoveryCode`,
`getAuthTokensFromSSOExchangeToken`, `signUpInWorkspace`, `findWorkspaceInvitations`, `impersonate`,
`stopImpersonation`, `activateWorkspace`, and `createWorkspace` (no arm and no `STUB_ROOTS` shape).
For each of those, arming is `metadata/api/**` work, which is the meta-converge lane's exclusive
file set and it is out of this batch.

One extra blocker names itself on `/auth/sign-up`: the REST DTO is
`SignUpInput{email, password, locale, workspace_display_name, subdomain}` (`auth/service.rs`) while
the carrier reads only `email, locale, password` and passes `workspace_display_name: None,
subdomain: None` at `handlers.rs:2524-2525`. 24 tool legs and the canonical ledger seeder
(`seed-parity-fixture.py:319`, which sends `workspaceDisplayName: "My Workspace"`) depend on the
named/subdomined workspace, and the differ's own selftest asserts the reference has no REST sign-up
controller (`api-surface-diff.py:2481-2483`), so that row legitimately stays until the carrier grows
the two arguments.

`/auth/workspace-invitations` needed a new instrument leg to catch: the row is one path with two
verbs, `post(send_invitations).get(find_workspace_invitations)` (`account_tokens.rs:58`), and
`sendInvitations` is armed while `findWorkspaceInvitations` has zero hits in `handlers.rs`. A
per-path check calls that droppable; a per-verb check (which is what the row means - the path must
stop answering for any method) says the GET half has no carrier, so the path stays.

## What unblocks each row, with the exact edit named

| row (ledger line) | anchor | unblocking edit | owner |
| --- | --- | --- | --- |
| /auth/sign-up (6962) | `routes.rs:18` | add `workspaceDisplayName` + `subdomain` to the `signUp` carrier (`handlers.rs:2524-2525`) and give the plane headers | metadata |
| /auth/tokens (6963) | `:19` | headers on the dispatch plane, then move the 11 legs to `getAuthTokensFromLoginToken` | metadata |
| /auth/token (6964) | `:20` | same; the `RenewalBridge` cookie reuse (`routes.rs:117`) has no other vehicle | metadata |
| /auth/sign-out (6965) | `:21` | `handlers.rs:2657` must pass the presented session token, which needs headers | metadata |
| /auth/sso/exchange-token (6966) | `sso.rs:135` | arm `getAuthTokensFromSSOExchangeToken` (declared `AuthTokens!`) | metadata |
| /auth/otp/provision (6967) | `two_factor.rs:1782` | arm `initiateOTPProvisioning` | metadata |
| /auth/otp/verify (6968) | `:1783` | arm `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | metadata |
| /auth/otp/tokens (6969) | `:1784` | arm `getAuthTokensFromOTP` + headers | metadata |
| /auth/otp/recovery/tokens (6970) | `:1785` | arm `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` + headers | metadata |
| /auth/otp/backup-codes (6971) | `:1786` | arm `generateTwoFactorAuthenticationBackupCodes` | metadata |
| /auth/otp/recovery/generate (6972) | `:1787` | arm `generateTwoFactorAuthenticationRecoveryCode` | metadata |
| /auth/workspace (6973) | `workspace_lifecycle.rs:1577` | no root at all, not even a `STUB_ROOTS` shape - the differ cannot score it | metadata |
| /auth/workspace/activate (6974) | `:1578` | arm `activateWorkspace` | metadata |
| /auth/impersonate (6975) | `:1579` | arm `impersonate` | metadata |
| /auth/impersonation/tokens (6976) | `:1580` | the differ maps it to `getAuthTokensFromLoginToken`, which IS armed, but the handler also parks the founder session through `issue_session_for_token_pair` (`workspace_lifecycle.rs:1455`, `session.rs:1236`) and `stop_impersonation` reads and clears it (`:1539`, `:1563`, `:1566`) - headers again | metadata |
| /auth/stop-impersonation (6977) | `:1581` | arm `stopImpersonation`; its revoke/restore path is 7 session calls deep | metadata |
| /auth/workspace-invitations (6960) | `account_tokens.rs:58` | arm `findWorkspaceInvitations` (the GET half) | metadata |
| /auth/workspace-invitations/accept (6961) | `:62` | arm `signUpInWorkspace` | metadata |

So the block is not 18 auth-lane edits; it is one plane change (headers on the metadata dispatch
context) plus 13 arms, all in `metadata/api/**`. Once those land, 15 of the 18 rows are a
registration delete plus a leg move each, and my pins already cover the pattern.


## The `/auth/me` credential leg, settled by measurement

The owed item was "`/auth/me` without a token must answer 401, not 403". Three measurements answer it,
and none of them supports a code change:

1. **The reference has no `/auth/me` controller.** `GET /auth/me` and `POST /auth/me` both answer
   `404 {"message":"Cannot GET /auth/me","error":"Not Found","statusCode":404}` with
   `application/json; charset=utf-8`, with no bearer and with an invalid bearer
   (`ref-missing-token-rebaseline-2026-12-05.txt`, `ref-auth-me-status-2026-12-05.txt`). The transport
   status for that path is 404 on both sides; 401 is not the reference's frame for it.
2. **The port already answers the same 404** because `routes.rs` never registers the path (it appears
   only in the negative assertion at `auth/routes.rs:288` and in the dropped array at `:411`), so the
   request reaches `cannot_route_response` (`routes/mod.rs:103`). This was previously pinned only as
   *source text*; `every_dropped_auth_path_answers_the_cannot_route_frame_over_the_wire`
   (`auth/routes.rs`, after the frame pin) now drives the real `crate::routes::router(...)` with
   `oneshot` and asserts status, content type and the exact frame body for all eleven dropped paths on
   both GET and POST (`Cannot GET /auth/me` is 70 bytes). That is the request-level half the batch was missing.
3. **Where a credential IS required on the auth surface, the port answers 401, and the reference does
   too on its unauthenticated plane.** `AuthError::missing_credential` (`auth/error.rs:39-45`) returns
   `unauthenticated` (401 `UNAUTHENTICATED`) for a path starting with `/auth/` (`AUTH_SURFACE_PREFIX`,
   `:13`) and keeps `forbidden` (403 `FORBIDDEN_EXCEPTION`) elsewhere; the single production caller is
   the request-parts guard at `auth/middleware.rs:461`, so every mounted auth route that takes the
   extractor gets 401. `GET /rest/people` without a token answers
   `{"statusCode":403,"messages":["Missing authentication token"],"error":"FORBIDDEN_EXCEPTION"}` on the
   reference (`ref-missing-token-rebaseline-2026-12-05.txt`) and the port matches that byte-for-byte
   (`a_credential_less_data_plane_request_keeps_the_reference_forbidden_leg`, `auth/error.rs:183-195`).
   The metadata plane answers HTTP **200** with `extensions.code/subCode = UNAUTHENTICATED` on the
   reference (`ref-metadata-anon-frames-2026-12-05.txt`), which is the "401" the ledger row names - it
   is the extension code, not the transport status - and the port already reproduces that frame
   (`metadata/api.rs:810-812` `credential_rejection`, pinned at `metadata/api.rs:1615-1631`).

So: no product edit was made for this item because the 403-vs-401 gap does not exist on this tip. The
only change is the new request-level pin, and its flip is recorded with the mount flip.


## Flip-instrument correction: v1 of the carrier flip under-reported

`carrier-flip-2026-12-05.sh` filtered on `flow_is_routed_on_the_metadata_plane_only`. Two carrier pins
have plural names and were therefore never in the run: `the_api_key_flows_are_routed_...`
(`auth/routes.rs:350`) and `the_backup_code_status_and_method_delete_flows_are_...`
(`auth/two_factor.rs:2117`). Its first three legs (`createApiKey`, `generateApiKeyToken`,
`revokeApiKey`) came back `rc=0 7 passed` - that is the filter missing the owning pin, **not** proof the
arms are unpinned. Its `super::roles::dispatch` flip also could not have compiled (a rename of a live
path), and the legs after it read `rc=101 result=<empty>`, which is a compile error and not a verdict
(my own new `auth/routes.rs` test was missing one import at that moment).

`carrier-flip-2-2026-12-05.py` is the corrected instrument: filter `routed_on_the_metadata_plane_only`
(9 pins), eleven flips that all keep the crate compiling (arm KEY renames, plus
`GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD if true =>` and the `"getRoles"` root string), and each leg
records which pin went red against the pin expected to go red, so `DOES_NOT_BITE` and
`RED_WITH_OTHER_PINS` are called out instead of being read as green. Its log is
`carrier-flip-2-2026-12-05.log`; the v1 log is kept unchanged as the record of the mis-targeting.


## Leg census for the 18 rows (from the carrier-equivalence artifact, not estimated)

Counted by `carrier-equivalence.py` over `rust/tools` at `4a5271da`: `suite_legs` are `check`/`check_value`
call sites in the auth e2e suite naming the path, `instrument_legs` are the differ/route-artifact legs
pairing the path with a carrier root.

| path | suite | instrument | why it carries |
| --- | --- | --- | --- |
| /auth/workspace-invitations | 22 | 4 | GET half has no carrier (`findWorkspaceInvitations` unarmed) |
| /auth/workspace-invitations/accept | 6 | 1 | `signUpInWorkspace` unarmed |
| /auth/sign-up | 24 | 5 | cookie issue + carrier ignores `workspaceDisplayName`/`subdomain` |
| /auth/tokens | 11 | 1 | cookie issue is the contract |
| /auth/token | 15 | 2 | cookie issue + the `RenewalBridge` origin |
| /auth/sign-out | 1 | 1 | cookie clear + carrier passes `None` for the session token |
| /auth/sso/exchange-token | 3 | 1 | `getAuthTokensFromSSOExchangeToken` unarmed |
| /auth/otp/provision | 3 | 2 | `initiateOTPProvisioning` unarmed |
| /auth/otp/verify | 2 | 1 | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` unarmed |
| /auth/otp/tokens | 4 | 1 | `getAuthTokensFromOTP` unarmed + cookie-bound |
| /auth/otp/recovery/tokens | 4 | 1 | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` unarmed + cookie-bound |
| /auth/otp/backup-codes | 3 | 2 | `generateTwoFactorAuthenticationBackupCodes` unarmed |
| /auth/otp/recovery/generate | 1 | 1 | `generateTwoFactorAuthenticationRecoveryCode` unarmed |
| /auth/workspace | 30 | 10 | no root and no `STUB_ROOTS` shape at all |
| /auth/workspace/activate | 2 | 1 | `activateWorkspace` unarmed |
| /auth/impersonate | 8 | 3 | `impersonate` unarmed |
| /auth/impersonation/tokens | 2 | 2 | maps to an armed root, but parks the founder session via cookies |
| /auth/stop-impersonation | 4 | 2 | `stopImpersonation` unarmed |
| **18 rows** | **145** | **41** | **DROP 0 / CARRY-COOKIE 5 / CARRY 23 across all 28 scored paths** |

The table above is the `4a5271da` measurement and is kept as the record of what blocked at that tip. It is
superseded on the merged tree by the next section.


## Re-measure on the merge of `4712b394`: one row opened, three changed class

`4712b394` folded meta-converge's carrier work, which touched
`metadata/api/handlers.rs` by +247/−17. Re-ran the same instrument on the merged tree
(`carrier-equivalence-HEAD-196883bd.txt`, `python3 carrier-equivalence.py --rev HEAD`): totals moved from
`DROP 0 / CARRY-COOKIE 5 / CARRY 23` to **`DROP 1 / CARRY-COOKIE 8 / CARRY 19`** over the same 28 scored
paths. Four roots gained an armed dispatch arm; the per-path deltas are:

| path | at `4a5271da` | at `196883bd` | measured reason |
| --- | --- | --- | --- |
| `/auth/otp/provision` | CARRY (arm=NONE) | **DROP** | `initiateOTPProvisioning` armed, `handlers.rs:1465`, public auth root; `carrier_fn=initiate_otp_provisioning_root`, `rest_cookie_surface=none`, `rest_only_service=NONE` |
| `/auth/otp/tokens` | CARRY (arm=NONE) | CARRY-COOKIE | armed, but the REST handler is the sole vehicle for `issue_session_for_token_pair` |
| `/auth/otp/recovery/tokens` | CARRY (arm=NONE) | CARRY-COOKIE | same cookie binding |
| `/auth/sso/exchange-token` | CARRY (arm=NONE, public) | CARRY-COOKIE | armed for the token contract; the REST handler still owns the session cookie |

`grep -c HeaderMap metadata/api/handlers.rs` is still **0** on the merged tree, so the metadata plane
cannot read a request header or emit `Set-Cookie`: the three CARRY-COOKIE rows and the five earlier ones
stay REST-only for the same measured reason as before, not for lack of an arm.

**The first candidate row was `/auth/otp/provision`** (`auth/two_factor.rs:1782`, one
`post(provision)` verb, `suite_legs=3` — two call sites in `rust/tools/e2e/two-factor.inc.sh:51` and
`:59` — `instrument_legs=2`, one of them the differ pairing at
`rust/tools/build-rest-route-artifact.py:51`). It is held out of this push because the drop needs a
compiled and flip-proven leg move and no cargo may start while a canonical gate's harness is alive, so it
lands as its own commit the moment the harness ends: delete the `.route("/auth/otp/provision", …)`
registration and the now-dead handler, move `two-factor.inc.sh:51/:59` onto
`POST /metadata {"query":"mutation($t:String!,$o:String){initiateOTPProvisioning(loginToken:$t,origin:$o){…}"}`
with the SAME assertions (the metadata plane answers HTTP 200 for a refusal, so those legs read
`graphql_error_code()` and payload greps instead of the status), add the carrier-arm assertion to the pin,
then flip the arm key at `handlers.rs:1465` and record the FAILED line naming the pin.

*(Superseded by the next section but one: the arm is there, the guards are not, so the route stays.)*


## Ledger rows scored for this family, measured per tip

`grep -c 'rest-route-extra' rust/UI_PARITY.md` reads **19** at `7f8e79fc`, `4a5271da` and `4712b394`; one
of those is the legend line, so the `GENERATED api-surface-diff` table carries **18** scored rows on the
merged tree and **all 18 name a `/auth` path** (block lines 40-57). `/auth/otp/provision` is block line 47.
The family therefore stands at 18, not the 21 named in the brief: three rows closed in earlier folds. The
three rows that moved `CARRY` -> `CARRY-COOKIE` under MC's fold (`/auth/otp/tokens`,
`/auth/otp/recovery/tokens`, `/auth/sso/exchange-token`) stay open for the cookie reason, not the
missing-arm reason. Dropping `/auth/otp/provision` moves the measured table 18 -> 17.


## The reference side of all 18 rows, captured in one run

`probe-ref-18-paths.py` -> `ref-18-paths-2026-12-05.txt` (2026-12-05, anonymous, `GET` + `POST {}` against
the read-only reference on `:3001`, bodies truncated at 200 bytes so nothing token-shaped is stored).
Result: **36 legs, 36 cannot-route, 0 served-by-a-handler, 0 transport errors.** Every one of the 18 paths
answers, on both verbs:

```
http=404  ct=application/json; charset=utf-8
{"message":"Cannot <METHOD> <path>","error":"Not Found","statusCode":404}
```

That is the closure rule in one line: the reference serves none of these paths, so the port must answer
the reference's frame, and a row closes only when the path is unmounted **and** the behaviour is still
reachable the way the reference reaches it (the metadata carrier). Dropping a registration without the
carrier moves the row from `rest-route-extra` to `route-missing`, which is why no row here closes on a
mount change alone.

Per-path state on the merged tree (`ddb95c2d`), port side from the ledger row's own evidence cell, reference
side from `ref-18-paths-2026-12-05.txt`, blocker from `carrier-equivalence-HEAD-196883bd.txt`:

| path | port answers now | reference answers | measured blocker | suite/instr |
| --- | --- | --- | --- | --- |
| /auth/otp/provision | its own `post(provision)` handler (`two_factor.rs:1782`) | 404 cannot-route, both verbs | **none** - `initiateOTPProvisioning` armed at `handlers.rs:1465`, no cookie binding | 3 / 2 |
| /auth/workspace-invitations | `post(send_invitations).get(find_workspace_invitations)` (`account_tokens.rs:58`) | 404 both verbs | GET half unarmed: `sendInvitations` arm at `handlers.rs:281`, `findWorkspaceInvitations` has no arm | 22 / 4 |
| /auth/workspace-invitations/accept | `post(accept_workspace_invitation)` (`account_tokens.rs:62`) | 404 both verbs | `signUpInWorkspace` has no dispatch arm | 6 / 1 |
| /auth/sign-up | `post(sign_up)` (`routes.rs:18`) | 404 both verbs | cookie issue + carrier ignores `workspaceDisplayName`/`subdomain` (`handlers.rs:1481`) | 24 / 5 |
| /auth/tokens | `post(auth_tokens)` (`routes.rs:19`) | 404 both verbs | `issue_session_for_token_pair` is the contract (`handlers.rs:1452`) | 11 / 1 |
| /auth/token | `post(renew_token)` (`routes.rs:20`) | 404 both verbs | cookie issue + the `RenewalBridge` origin (`handlers.rs:1480`) | 15 / 2 |
| /auth/sign-out | `post(sign_out)` (`routes.rs:21`) | 404 both verbs | cookie clear; carrier passes `None` for the session token (`handlers.rs:1479`) | 1 / 1 |
| /auth/sso/exchange-token | `post(exchange_token)` (`sso.rs:135`) | 404 both verbs | armed for the token contract only, cookie-bound (`handlers.rs:1455`) | 3 / 1 |
| /auth/otp/verify | `post(verify)` (`two_factor.rs:1783`) | 404 both verbs | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` has no arm | 2 / 1 |
| /auth/otp/tokens | `post(otp_tokens)` (`two_factor.rs:1784`) | 404 both verbs | armed (`handlers.rs:1458`) but cookie-bound | 4 / 1 |
| /auth/otp/recovery/tokens | `post(recovery_tokens)` (`two_factor.rs:1785`) | 404 both verbs | armed (`handlers.rs:1459`) but cookie-bound | 4 / 1 |
| /auth/otp/backup-codes | `post(generate_backup_codes)` (`two_factor.rs:1786`) | 404 both verbs | `generateTwoFactorAuthenticationBackupCodes` has no arm | 3 / 2 |
| /auth/otp/recovery/generate | `post(recovery_generate)` (`two_factor.rs:1787`) | 404 both verbs | `generateTwoFactorAuthenticationRecoveryCode` has no arm | 1 / 1 |
| /auth/workspace | `post(create_workspace)` (`workspace_lifecycle.rs:1577`) | 404 both verbs | no root and no `STUB_ROOTS` shape at all | 30 / 10 |
| /auth/workspace/activate | `post(activate)` (`workspace_lifecycle.rs:1578`) | 404 both verbs | `activateWorkspace` has no arm | 2 / 1 |
| /auth/impersonate | `post(impersonate)` (`workspace_lifecycle.rs:1579`) | 404 both verbs | `impersonate` has no arm | 8 / 3 |
| /auth/impersonation/tokens | `post(impersonation_tokens)` (`workspace_lifecycle.rs:1580`) | 404 both verbs | armed (`handlers.rs:1452`) but parks the founder session via cookies | 2 / 2 |
| /auth/stop-impersonation | `post(stop_impersonation)` (`workspace_lifecycle.rs:1581`) | 404 both verbs | `stopImpersonation` has no arm | 4 / 2 |

Totals: **1 droppable / 8 cookie-bound / 9 with no dispatch arm**, 145 suite legs and 41 instrument legs.
`grep -c HeaderMap metadata/api/handlers.rs` = 0 on `ddb95c2d` is the single measurement behind all 8
cookie-bound rows: the metadata plane cannot read a request header, so it cannot see the session cookie or
emit `Set-Cookie`.


## Correction: `/auth/otp/provision` is NOT droppable — the armed carrier enforces neither refusal

The section above reads the merged tree as one row opened, on the strength of `verdict=DROP`. That verdict
was gated only on (a) an armed dispatch arm and (b) no session-cookie binding, and it has no axis for the
refusals a handler enforces. Adding that axis to the instrument settles the row the other way.

`carrier-equivalence.py` now computes `guards()` per side: every `assert_*(` call plus an
`AuthProvider::Impersonation` branch, expanded one hop through the router module so a guard reached via a
shared service counts. Re-run on the merged tree
(`carrier-equivalence-guards-HEAD-8673c7ac.txt`): **DROP 0 / CARRY-COOKIE 8 / CARRY-GUARD 1 / CARRY 19**
over the same 28 paths, and the new class is exactly the one row:

```
/auth/otp/provision  :1782  verbs=post(provision)
  rest_guards=assert_enrollment_not_reserved_for_recovery,impersonation-login-token
  carrier_guards=assert_origin_serves_workspace
  verdict=CARRY-GUARD
```

The measurement behind each side, by call-site census rather than reading:

| guard | REST handler | metadata carrier | proof |
| --- | --- | --- | --- |
| recovery-reserved enrollment refused | `two_factor.rs:1631` and `:1635`, around the shared service call | never called | `grep -rn assert_enrollment_not_reserved_for_recovery rust/crates/server/src` returns the definition at `:561` and only those two call sites |
| impersonation login token refused | `two_factor.rs:1601` | never checked | `grep -rn 'AuthProvider::Impersonation' metadata/api/handlers.rs` = **0 hits**, so no root on the metadata plane refuses an impersonation login token |
| caller-named workspace matched to the token | `two_factor.rs:1612` | replaced by `assert_origin_serves_workspace`, which is a no-op unless the origin carries a `ws-` first host label (`handlers.rs:3050`) | the reference requires `origin: String!` while the port's carrier defaults it (`handlers.rs:2491`) |

Dropping the route today would delete the port's only enforcement of the first two refusals on the
provisioning capability, and `metadata/api/handlers.rs` is meta-converge's file, not this lane's. So the
route stays, the row stays open, and what unblocks it is a carrier-side change with an exact shape: add
the impersonation branch and the two `assert_enrollment_not_reserved_for_recovery` calls to
`initiate_otp_provisioning_root` (`handlers.rs:2480-2517`) so the guards live behind both planes, then the
instrument re-scores the path `DROP` and the leg move in the section above applies unchanged. The
guard axis changed no other verdict (`CARRY-COOKIE 8`, `CARRY 19` held), which is why it is trustworthy
as a blocker rather than a blanket refusal.

## Final verdict per row, on `ab81f91a`, with the owner of the remaining work

The published ledger is **18 rows, all `rest-route-extra`, all in `auth/**`** — counted on
`origin/main:rust/UI_PARITY.md`: 18 table rows whose kind cell is `rest-route-extra`, anchored at
`account_tokens.rs:58/:62`, `routes.rs:18/:19/:20/:21`, `sso.rs:135`, `two_factor.rs:1782-1787`,
`workspace_lifecycle.rs:1577-1581`. Every one of those anchors is a `.route("/auth…")` literal that my
carrier census also finds mounted on `ab81f91a`, so the row set and my scored set agree path for path.

### The column that decides the ledger is structural, and the instrument says so in its own code

Reading `rust/tools/api-surface-diff.py` rather than assuming: a `rest-route-extra` row is emitted from
`port_only` membership, and `port_routes` is `collect_port_routes()` (`:5976`, defined `:7066`) — a static
scan of `.route("…")` literals across `rust/crates/server/src/**/*.rs`, cut at the first `#[cfg(test)] mod`
of each file. Inside that branch the only live probe is reference-side: `http_probe(method, ref_origin +
path, …)` (`:6019`), and the row's port cell is built from the scan, not the wire — `"port registers %s
(%s)" % (path, sorted(entry["methods"]))` with `entry["line"]` (`:6040-6044`). `port_specific_handler()`
(the predicate that knows the cannot-route frame) is used for `route-missing` rows only.

So, precisely:

1. **Does the port answer the reference's 404 frame on the registered verb today? No, for all 18, and not
   as an empirical accident.** `cannot_route_response` (`routes/mod.rs:103-125`) runs from
   `not_found_fallback` (`:161-172`), which only fires when no route matched. A path whose literal is in
   the scan has a matched route on its registered verb, so its answer is a handler answer.
2. The direction is nonetheless **measured**, not asserted: the `FLIP_PATHS` leg of
   `gate-hold-2026-12-05.log` re-registered one dropped path (`/auth/me`) on the REST plane and both frame
   pins went red — `FLIP_PATHS rc=101 … test result: FAILED. 0 passed; 2 failed; 2709 filtered out`, with
   both `FAILED_PIN` lines naming `a_dropped_auth_path_answers_the_reference_cannot_route_frame` and
   `every_dropped_auth_path_answers_the_cannot_route_frame_over_the_wire`. Matched count 2 of 2, and the
   restore came back `mount=byte_identical routes=byte_identical`, `RESTORED_AFTER_PATHS rc=0`.
3. The positive control on the same tree is the 11 already-dropped paths: 22 wire legs (11 paths × GET and
   POST) assert `404` + `application/json; charset=utf-8` + the exact reference body inside
   `every_dropped_auth_path_answers_the_cannot_route_frame_over_the_wire`, and the filtered run reports
   `test result: ok. 2 passed; 0 failed; 2709 filtered out`.

**A row therefore closes when its `.route("/auth…")` literal leaves the product region, and only when the
behaviour it carried is still reachable the way the reference reaches it.** The wire frame is what makes
that drop safe (it is the fallback's answer, and the pins prove it), not what the instrument scores — so
`rest-route-extra` count == still-mounted count for the 18, and the ledger stays at 18 until a carrier
lands in `metadata/api/**`.

### The table

Verdict classes are the ones the coordinator named. `CARRY-COOKIE` and `CARRY` keep the row open with the
reason recorded; `CARRIER-GAP` names the exact refusal and line for meta-converge. Owners: **MC** = the
meta-converge lane (`metadata/api/**`, not this lane's file), **AUTH** = this lane (drop the literal, move
the legs, re-score).

| # | path (registration) | verdict | why, measured | owner | port answers the ref 404 frame on the registered verb? | what it answers instead |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `/auth/otp/provision` `two_factor.rs:1782` post | **CARRIER-GAP** | arm exists (`handlers.rs:1465`) and the carrier is reachable, but `rest_guards=assert_enrollment_not_reserved_for_recovery,impersonation-login-token` vs `carrier_guards=assert_origin_serves_workspace` — the carrier enforces neither (`carrier-equivalence-guards-HEAD-8673c7ac.txt`) | MC adds the two refusals to `initiate_otp_provisioning_root` (`handlers.rs:2480-2517`); AUTH then drops | no | `Json<ProvisionInput>` rejection at `:1590` (axum 400 decode frame) before any credential check |
| 2 | `/auth/sign-up` `routes.rs:18` post | CARRY-COOKIE | `issue_session_for_token_pair` is only in the REST handler; `grep -c HeaderMap metadata/api/handlers.rs` = 0 | MC (needs plane header/cookie access), then AUTH | no | headers read at `:53`, credential refusal → 401 UNAUTHENTICATED (`error.rs:39-45`) |
| 3 | `/auth/tokens` `routes.rs:19` post | CARRY-COOKIE | same, `handlers.rs:1452` armed for the token contract only | MC, then AUTH | no | `headers` read at `:83`, credential refusal → 401 UNAUTHENTICATED (`error.rs:39-45`) |
| 4 | `/auth/token` `routes.rs:20` post | CARRY-COOKIE | same, plus the `RenewalBridge` origin at `handlers.rs:1480` | MC, then AUTH | no | 401 via `error.rs:39-45` (`headers:107`) |
| 5 | `/auth/sign-out` `routes.rs:21` post | CARRY-COOKIE | `session_cookie_clear_values,extract_session_token` are REST-only; the carrier passes `None` for the session token (`handlers.rs:1479`) | MC, then AUTH | no | `Option<Json<SignOutInput>>` at `:134` → cookie-clear path, never a 404 |
| 6 | `/auth/otp/tokens` `two_factor.rs:1784` post | CARRY-COOKIE | armed (`handlers.rs:1458`), cookie-bound (`headers:1666`) | MC, then AUTH | no | 401 via `error.rs:39-45` |
| 7 | `/auth/otp/recovery/tokens` `two_factor.rs:1785` post | CARRY-COOKIE | armed (`handlers.rs:1459`), cookie-bound (`headers:1696`) | MC, then AUTH | no | 401 via `error.rs:39-45` |
| 8 | `/auth/sso/exchange-token` `sso.rs:135` post | CARRY-COOKIE | armed (`handlers.rs:1455`), cookie-bound (`headers:51`) | MC, then AUTH | no | 401 via `error.rs:39-45` |
| 9 | `/auth/impersonation/tokens` `workspace_lifecycle.rs:1580` post | CARRY-COOKIE | armed (`handlers.rs:1452`) but parks the founder session through cookies (`headers:1381`) | MC, then AUTH | no | 401 via `error.rs:39-45` |
| 10 | `/auth/workspace-invitations` `account_tokens.rs:58` post+get | CARRY | post half has an arm (`handlers.rs:281`), the **get half has no armed root**: `1 of 2 mounted verbs have no armed root: get find_workspace_invitations->findWorkspaceInvitations` | MC (arm `findWorkspaceInvitations`), then AUTH | no (both verbs) | `AuthContext` on both handlers (`account_tokens.rs:1474`, `:1505`) → 401 UNAUTHENTICATED `Missing authentication token` |
| 11 | `/auth/workspace-invitations/accept` `account_tokens.rs:62` post | CARRY | `signUpInWorkspace` has no dispatch arm, only the declared `SignUp!` shape; carrier also never calls `normalize_email` | MC, then AUTH | no | `Json<AcceptInvitationInput>` at `:1600` → 400 rejection |
| 12 | `/auth/otp/verify` `two_factor.rs:1783` post | CARRY | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` has no arm (private block ends `:282`); carrier reads no `otp` argument | MC, then AUTH | no | `AuthContext` at `:1642` → 401 |
| 13 | `/auth/otp/backup-codes` `two_factor.rs:1786` post | CARRY | `generateTwoFactorAuthenticationBackupCodes` has no arm; carrier reads no `otp` | MC, then AUTH | no | `AuthContext` at `:1743` → 401 |
| 14 | `/auth/otp/recovery/generate` `two_factor.rs:1787` post | CARRY | `generateTwoFactorAuthenticationRecoveryCode` has no arm; carrier reads no `otp,user_id` | MC, then AUTH | no | `AuthContext` at `:1759` → 401 |
| 15 | `/auth/workspace` `workspace_lifecycle.rs:1577` post | CARRY | no root in the OPS map at all (`build-rest-route-artifact.py:40-63`) and no `STUB_ROOTS` shape | MC (root first), then AUTH | no | `AuthContext` at `:917` → 401 |
| 16 | `/auth/workspace/activate` `workspace_lifecycle.rs:1578` post | CARRY | `activateWorkspace` declared `Workspace!` but no dispatch arm | MC, then AUTH | no | `AuthContext` at `:1017` → 401 |
| 17 | `/auth/impersonate` `workspace_lifecycle.rs:1579` post | CARRY | `impersonate` no arm; carrier reads no `user_id,workspace_id`. Already annotated in the differ as known port-only surface (`api-surface-diff.py:5980`), which adds a note and **does not** remove the row | MC, then AUTH | no | `AuthContext` at `:1240` → 401 |
| 18 | `/auth/stop-impersonation` `workspace_lifecycle.rs:1581` post | CARRY | `stopImpersonation` no arm, and the REST handler alone reaches `revoke_session_by_token`, `impersonator_cookie_clear_values`, `resolve_session` | MC, then AUTH | no | `headers:1498` → 401 / session-revoke path |

Totals on `ab81f91a`: **DROP 0 / CARRIER-GAP 1 / CARRY-COOKIE 8 / CARRY 9** (the census scores 28 mounted
`/auth` paths; 10 of them — the SSO browser-redirect family and `/auth/apps/client-metadata.json` — are not
rows because the reference declares them, so they never entered this set).

The `what it answers instead` column is stated at the mechanism level from the handler signatures
(greps above, `ab81f91a`): the 401 class is `AuthContext` → `auth/middleware.rs:461` →
`error::missing_credential`, which is 401 `UNAUTHENTICATED` for any path starting `/auth/` and 403
`FORBIDDEN_EXCEPTION` elsewhere, with the four behaviours pinned at `auth/error.rs:153/:168/:183/:198`. The
exact body per path still needs a live boot on a fresh binary (the cached
`/tmp/nudge-target-auth-transport/debug/nudge-server` predates the drops and 6,487 lines of merged server
code, so it cannot stand for `ab81f91a`), and a live boot is a build — held while a harness is alive.
The in-process wire pin already gives me the router without a build, so the port-side frame census for
these 18 belongs in the next build window as a leg of that pin.

### Rows expected to close on this push

**Zero.** This tip changes no registration and no product code, so the ledger stays 18 rows / 18 groups.
For the next batch the prediction, stated before measuring: MC's carrier-side guard edit on row 1 makes
`carrier-equivalence.py` re-score `/auth/otp/provision` as `DROP`, this lane then removes the literal and
the row falls 18 → 17 with the 3 e2e legs and 2 instrument legs of `two-factor.inc.sh:51/:59` moved onto
`initiateOTPProvisioning` / `initiateOTPProvisioningForAuthenticatedUser`. Rows 10-18 need an arm each;
rows 2-9 need the metadata plane to carry headers, which `grep -c HeaderMap metadata/api/handlers.rs` = 0
says is not true today. No row here is closed by evidence alone — unlike batch AD, where two rows closed
because the port had already dropped the routes; every path in this table is still mounted.

## Shared-infra rule: the two frame pins no longer name a redis port

`AGENTS.md` (published `6d3138ef`) forbids a lane starting its own redis and forbids a port literal in a
test. Both frame pins in `auth/routes.rs` built their state with `"redis://127.0.0.1:6399"`, which is a
literal of exactly that class - the fleet's 6377/6389/6400/6411 census is how that was measured. On this
tip they read the exported name instead:

```rust
let redis_url = crate::app_billing::test_support::test_redis_url()
    .unwrap_or_else(|| "redis://auth-frame-pins.invalid".to_string());
let app = crate::routes::router(crate::app_billing::test_support::redis_only_state(&redis_url));
```

`test_redis_url()` (`app_billing/test_support.rs:36`) reads `TEST_REDIS_URL` then `TEST_METADATA_REDIS_URL`,
so a harness-run pins itself to the port the harness actually started. The fallback is not a port at all:
`redis://auth-frame-pins.invalid` is an RFC 2606 reserved host, so it cannot be adopted by an ambient
`redis-server` the way a literal port was, and `redis_only_state` only builds a lazy
`Client::open` (`app_billing/test_support.rs:61`) - every leg of both pins is answered by the router before
any redis or pool access, which is what the 22 green dropped-path legs and the 19 mounted legs demonstrate.
The driver stamps which of the two the run used (`ENV redis_leg_used_by_the_pins=`).

Nothing delivered in this directory depended on the stopped strays: `gate-hold-2026-12-05.log` and
`mounted-frame-*.log` are in-process router legs, `merged-tree-legs-2026-12-05.log` stamps
`NUDGE_TEST_DATABASE_URL=UNSET TEST_REDIS_URL=UNSET`, and `ref-18-paths-2026-12-05.txt` is HTTP against the
reference only. `6411` is not assumed by any of them.

## Carrier readiness per row, measured — what actually blocks each of the 18 drops

`carrier-readiness.py` (this directory) scores each published row against the three conditions a drop
has to satisfy in the shape the fleet already uses (`auth/routes.rs:268-388`: the registration is gone,
the handler is gone, **and the metadata dispatch arm exists**). It reads only tracked files; the arm test
is scoped to the product region of `metadata/api/handlers.rs`, so a root named inside a test's assertion
string does not count as armed. Output: `carrier-readiness-HEAD-0f630e3a.txt`.

```
armed carrier root (10): impersonation/tokens, otp/provision, otp/recovery/tokens, otp/tokens,
                         sign-out, sign-up, sso/exchange-token, token, tokens, workspace-invitations
unarmed carrier root (8): impersonate, otp/backup-codes, otp/recovery/generate, otp/verify,
                          stop-impersonation, workspace, workspace-invitations/accept, workspace/activate
cookie-emitting (9): impersonation/tokens, otp/recovery/tokens, otp/tokens, sign-out, sign-up,
                     sso/exchange-token, stop-impersonation, token, tokens
```

| path | carrier root | arm | primary blocker | owner |
| --- | --- | --- | --- | --- |
| `/auth/sign-up` | `signUp` | `handlers.rs:1481` | Set-Cookie, and the carrier passes `workspace_display_name: None`/`subdomain: None` (`handlers.rs:2711-2712`) so a caller that names its workspace has no carrier home | meta-converge |
| `/auth/tokens` | `getAuthTokensFromLoginToken` | `:1452` | Set-Cookie (`routes.rs:90` `CreationOrigin::SignIn`) | meta-converge |
| `/auth/token` | `renewToken` | `:1480` | Set-Cookie (`routes.rs:113` `CreationOrigin::RenewalBridge` — that origin has no other caller) | meta-converge |
| `/auth/sign-out` | `signOut` | `:1479` | Set-Cookie clear (`routes.rs:145`, gated on `has_session_cookie` at `:144`) | meta-converge |
| `/auth/impersonation/tokens` | `getAuthTokensFromLoginToken` | `:1452` | Set-Cookie (parks the founder session as `twenty-impersonator-session`), and its precondition `impersonate` is unarmed | meta-converge |
| `/auth/otp/tokens` | `getAuthTokensFromOTP` | `:1458` | Set-Cookie (`two_factor.rs:1674`) | meta-converge |
| `/auth/otp/recovery/tokens` | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | `:1459` | Set-Cookie (`two_factor.rs:1712`) | meta-converge |
| `/auth/sso/exchange-token` | `getAuthTokensFromSSOExchangeToken` | `:1455` | Set-Cookie (`sso.rs:88`) | meta-converge |
| `/auth/stop-impersonation` | `stopImpersonation` | none | unarmed root **and** Set-Cookie (`workspace_lifecycle.rs:1553/1563/1566`) | meta-converge |
| `/auth/impersonate` | `impersonate` | none | unarmed root (the REST handler is the only issuer of the parked impersonator cookie, `workspace_lifecycle.rs:1455`) | meta-converge |
| `/auth/otp/provision` | `initiateOTPProvisioning` | `:1465` | guard gap, not an arm gap: the REST handler enforces three refusals the carrier arm does not — impersonation login token (`two_factor.rs:1602`), token-workspace vs argument (`:1611`), recovery-held enrollment before **and** after provisioning (`:1631`, `:1635`) | meta-converge |
| `/auth/otp/verify` | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | none | unarmed root | meta-converge |
| `/auth/otp/backup-codes` | `generateTwoFactorAuthenticationBackupCodes` | none | unarmed root | meta-converge |
| `/auth/otp/recovery/generate` | `generateTwoFactorAuthenticationRecoveryCode` | none | unarmed root | meta-converge |
| `/auth/workspace` | see the correction below | none | unarmed root | meta-converge |
| `/auth/workspace/activate` | `activateWorkspace` | none | unarmed root | meta-converge |
| `/auth/workspace-invitations` | `sendInvitations` | `:281` | only the POST half is carried: the route mounts `post(send_invitations).get(find_workspace_invitations)` (`account_tokens.rs:58-61`) and the GET's `appToken` read (`:1503-1520`) has no root on either plane | needs a root decision |
| `/auth/workspace-invitations/accept` | `signUpInWorkspace` | none | public-listed (`handlers.rs:1432`) but absent from `dispatch_public` (`:1449-1505`), so an anonymous call falls to the `_` arm at `:1497` and answers `Missing authentication token` instead of reaching a resolver | meta-converge |

**Zero of the 18 can drop in this lane today.** Nine lose their only session-cookie surface, eight have
no carrier arm to point the drop pin at (`/auth/stop-impersonation` is in both sets, which is why the two
lists sum to 17 rows), one (`/auth/otp/provision`) is armed but carries strictly fewer guards than the
route, and one (`/auth/workspace-invitations`) is half-carried. The nine cookie rows
close as a single package the moment the plane can answer with headers; the eight unarmed rows close as a
single package when their arms land.

## Two premises in the brief that the measurement contradicts

**(1) "the legs should read the session token from the response body, the way the reference's clients
do."** The access/refresh pair does come in the body on both planes, and the suite already reads it from
there (`extract accessToken`, `md_token_field accessOrWorkspaceAgnosticToken`) — no leg of mine carries a
token in a cookie for authentication. The **session token** is a different object and it is never in a
body, on either side:

- port: `generate_session_token()` (`auth/session.rs:164`, prefix `sess_` at `:15`) → `create_session`
  returns `(session_token, expires_at)` (`:1143`, `:1180`) and the only delivery is
  `session_cookie_value` (`:329`) appended as `SET_COOKIE` (`routes.rs:36-38`). No response body of the
  four REST handlers (`routes.rs:69-75`, `:95-99`, `:123-126`, `:149-151`) carries it.
- reference: `auth.resolver.ts:1202-1218` (`renewToken`) returns `{ tokens }` and issues the session only
  through `issueSessionForTokenPair({tokenPair, request: context.req, origin: 'renewal_bridge'})`;
  `auth.resolver.ts:1221-1243` (`signOut`) reads the session back **from the request cookie**
  (`extractSessionTokenFromRequest`) and clears it. A `sessionToken` field appears in upstream bodies
  only in unrelated subsystems (AWS/SES/lambda/geo-map credentials, `web-push.resolver.ts:61` as an
  argument).

So rewriting those legs to a body read would not move them to the reference's transport — it would delete
the only pins of `auth/session.rs`'s issue/opt-in/supersede/clear contract
(`auth-e2e.sh:358-442`, `impersonation-success.inc.sh:52-105`). The census `session-cookie/reference-cookie-behaviour.json`
showing `setCookieCount: 0` is a property of the probe, not of the reference: `probe-reference-cookie.py`
sends no opt-in header and no `sec-fetch-mode: navigate`, and
`resolve-session-cookie-access.util.ts:9-21` denies the cookie in exactly that case
(`user-session-cookie.service.ts:94-108` early-returns). With the opt-in header sent the reference does
set `twenty-session` — which the coordinator has since confirmed.

**(2) "`/auth/workspace` has no root on either side."** `build-rest-route-artifact.py:83` records that, and
the ledger row repeats it, but the reference does have the root:
`auth.resolver.ts:749-790` `signUpInNewWorkspace(@AuthUser, @AuthProvider, @Args('input') {displayName,
subdomain, affiliatePartnerName})` returns `{loginToken, workspace {id, workspaceUrls}}` — the same shape
the port's `/auth/workspace` 201 body carries. The port also already declares the root
(`metadata/api/service.rs:14525`, `selection.rs:4487`/`:5093`/`:6922`) and simply never dispatches it. So
`/auth/workspace` is an **unarmed-root row like the other seven**, not a rootless one, and its drop still
owes the five pins that `workspace-lifecycle.inc.sh:13-33` hold today
(`SUBDOMAIN_ALREADY_TAKEN`, `SUBDOMAIN_NOT_VALID`, name-required, 401-without-credential, 201 + loginToken
+ distinct workspace id).

## Instrument fix: the leg counts on this family were inflated by a substring match

`carrier-equivalence.py`'s `legs()` ran a bare `git grep -n <path>`, so the shortest name in a family
inherited its siblings: `/auth/workspace` reported **30** suite legs, all of them `/auth/workspace-*` and
`/auth/workspace/activate` lines. It now requires the path to appear as a complete token
(`whole_token()` in the same file) and that also catches the shell legs that write
`post /auth/otp/provision "…"` without quoting the path. Re-measured on `0f630e3a`
(`carrier-equivalence-HEAD-0f630e3a.txt`, `leg-census-HEAD-0f630e3a.txt`):

```
/auth/workspace              30 → 6      (/auth/sign-up 24, /auth/tokens 11, /auth/impersonate 8,
/auth/workspace/activate     → 2         /auth/workspace-invitations 13, /auth/otp/tokens 4,
/auth/otp/provision          → 2         /auth/impersonation/tokens 2, /auth/sign-out 1)
```

## Live re-probe of the three paths the brief quoted numbers for

The quoted frames (`/auth/sign-up` 400, `/auth/impersonation/tokens` 403, `/auth/workspace` 400) do not
reproduce here. The reference is healthy — `twenty-ref` up 33 h, `GET /` 200, `POST /metadata` 200 with
`{"data":{"__typename":"Query"}}`, `GET /rest/v2/` 403 `FORBIDDEN_EXCEPTION` (`ref-health-2026-12-05.txt`)
— so the refusals below are the app's behaviour, not a dead container. Anonymous `POST {}` with the parity
origin, on three hosts and two prefix families:

```
POST /auth/sign-up         http=404 ct=application/json; charset=utf-8  {"message":"Cannot POST /auth/sign-up","error":"Not Found","statusCode":404}
POST /auth/workspace       http=404  same frame   (on 127.0.0.1:3001, localhost:3001 and the creds .localhost subdomain alike)
POST /auth/otp/provision   http=404  same frame
POST /api/auth/*           http=404  same frame        POST /rest/v2/auth/sign-up -> http=403 "Missing authentication token"
```

Captures: `ref-reprobe-3paths-2026-12-05.txt`, `ref-reprobe-two-hosts-2026-12-05.txt`,
`ref-reprobe-api-and-rest-prefixes-2026-12-05.txt`. So the ledger's `reference cannot route` wording is the
live behaviour for all three, the drop condition is satisfiable on the reference side today, and everything
that blocks a row is port-side — which is what the readiness table scores.

## Reference carrier roots, existence measured

Introspection is disabled on the reference (`GraphQL introspection has been disabled`), so each root was
probed by name and classified with the differ's own rule — a root is absent only when the body says
`Cannot query field "<op>" on type "Mutation"`; a guard or argument refusal means the root resolved.
`ref-carrier-root-existence.py` → `ref-carrier-root-existence-2026-12-05.txt`:

| verdict | roots |
| --- | --- |
| present | `signUp`, `signUpInNewWorkspace`, `getAuthTokensFromLoginToken`, `initiateOTPProvisioning`, `sendInvitations` |
| absent | `renewAuthenticationTokensFromLoginToken`, `renewAuthenticationToken`, `revokeAuthenticationToken`, `revokeSession`, `verifyOTP`, `disableOTPGenerateBackupCodes`, `generateRecoveryCodes`, `disableOTPMethod`, `createApiToken`, `revokeApiToken` |

`signUpInNewWorkspace` is therefore a real reference root (it answers `Missing authentication token`), so
`/auth/workspace` does have a carrier home in principle. It has none in this port: `build-rest-route-artifact.py`'s
`OPS` map has no entry for the path at all, and grepping the name across `rust/crates/**/*.rs` gives four
declaration sites and no dispatch:

```
metadata/api/selection.rs:4487  ("signUpInNewWorkspace", "SignUp")     root -> type table
metadata/api/selection.rs:5093  ("signUpInNewWorkspace", "SignUp!")    mutation return table
metadata/api/selection.rs:6922  "signUpInNewWorkspace",                argument table
metadata/api/service.rs:14529   name: "signUpInNewWorkspace",           SDL field
```

No `=>` arm in `dispatch_public`, no handler, no test — versus `initiateOTPProvisioning`, which is armed at
`handlers.rs:1465` (and `:273`). Declaring a field in the SDL tables is not dispatching it, which is why
`carrier-readiness.py` matches only arms inside the product region.

## Flip proofs carried by the pushed tip

`mounted-frame-2026-12-05.log` (HEAD `79c4a468`, `CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport`, `-j 1`,
`NUDGE_TEST_DATABASE_URL=UNSET`, `TEST_REDIS_URL=UNSET` — the legs are anonymous refusals answered before any
pool is touched):

```
BASELINE      rc=0   matched=3 failed=0   LEGS_CAPTURED=19
FLIP_UNMOUNT  rc=101 0 passed; 1 failed — auth::routes::tests::every_still_mounted_auth_path_answers_a_handler_frame_not_the_cannot_route_one
FLIP_VERDICT  BITES_EXPECTED_PIN
RESTORE       two_factor=byte_identical   RESTORED rc=0 (3 passed)   0 .rs dirty after the run
```

Together with the captures already on this tree: `paths-flip-2026-12-05.log` (six per-path flips, each rc=101
naming `a_dropped_auth_path_answers_the_reference_cannot_route_frame`, every restore byte-identical,
`RESTORED_AFTER_ALL rc=0`), `wire-flip-2026-12-05.log` and `gate-hold-2026-12-05.log` (`FLIP_MOUNT`,
`FLIP_FRAME`, `FLIP_PATHS` rc=101 with two failed pins — the text pin and
`every_dropped_auth_path_answers_the_cannot_route_frame_over_the_wire`), `mount-flip-2026-12-05.log` (rc=101),
`carrier-flip-2-2026-12-05.log` (five carrier flips rc=101, `RESTORED_AFTER_ALL rc=0`).

## The six-path drop, answered as a decision rather than a blocker list

For `/auth/sign-up`, `/auth/tokens`, `/auth/token`, `/auth/impersonation/tokens` and `/auth/sign-out` the
carrier root is armed (`handlers.rs:1481`, `:1452`, `:1480`, `:1452`, `:1479`), so each row closes the moment
its `.route()` literal leaves the product region. They are not dropped in this tip because all five are
`COOKIE` rows: those REST handlers are the only place in the port that issues, opts into, supersedes and
clears the session cookie (`auth/session.rs`), and `metadata/api/handlers.rs` has no `HeaderMap` anywhere in
its dispatch surface, so the carrier cannot take the assertions over. Dropping the five registrations today
removes the exercise path for pinned contracts instead of moving them, which the no-weakening rule forbids.
`/auth/workspace` has no port-side root at all (grep above), and the five validation legs at
`workspace-lifecycle.inc.sh:13-33` have no destination either.

# 2026-12-05 (batch BN): three more routes onto the metadata plane, and the coordinator's 404 capture cross-checked

Tree: lane tip `66c93b19` (pushed), `origin/main` = `7994ad3b`. `git merge-base --is-ancestor origin/main HEAD`
is NO and `git rev-list --count HEAD..origin/main` = 105, so this branch is 105 commits behind main; the
coordinator's "rebase before you push" cannot be done without a force-push of an already-published tip, so the
movement is a merge of `origin/main` into the lane (main touched no file under `auth/**` or `routes/mod.rs` in
those 105: `git diff --stat $(git merge-base HEAD origin/main)...origin/main -- rust/crates/server/src/auth
rust/crates/server/src/routes/mod.rs` lists only `rust/tools/**`).

## The coordinator's capture, read from the object store

`437912f1 Capture the reference's 404 frame for the eighteen unrouted auth routes` exists as a commit object on
the LOCAL `main` branch only (`git branch -a --contains 437912f1` -> `+ main`; `git merge-base --is-ancestor
437912f1 origin/main` -> NO), and `git ls-tree -r --name-only origin/main | grep -c reference-404-frames` -> 0.
So the file is not reachable from the pushed main yet; it was read with `git show 437912f1:rust/parity/...` and
cross-checked by `../sso-drop-2026-12-05/crosscheck-coordinator-capture.py`, output
`../sso-drop-2026-12-05/coordinator-capture-crosscheck-2026-12-05.txt`.

Measured from that capture: 19 route entries, `FRAMES_MATCHING_THE_THREE_FIELD_CONTRACT=19/19` — every one
status 404, `Content-Type: application/json; charset=utf-8`, keys exactly `error,message,statusCode`,
`message` = `Cannot <METHOD> <path>`, and no `extensions`/`subCode`. Controls as the coordinator described:
`GET /definitely-not-a-route-xyz` -> 200 `text/html` body_len 103235; `POST /metadata` -> 400 json.

## Rows closed in this tip (3)

| route dropped | carrier arm (`metadata/api/handlers.rs`) | service fn the arm calls |
| --- | --- | --- |
| `POST /auth/sso/exchange-token` | `dispatch_public:1455` | `crate::auth::sso::flow::consume_sso_exchange_token` |
| `POST /auth/otp/tokens` | `dispatch_public:1458` | `crate::auth::two_factor::get_auth_tokens_from_otp` |
| `POST /auth/otp/recovery/tokens` | `dispatch_public:1459` | `crate::auth::two_factor::redeem_recovery_code` |

Removed from the product region, not commented out: the three `.route()` literals, `async fn exchange_token`
(`auth/sso.rs`, whose `pub fn router()` is now `sso.rs:45` and ends at the saml callback), `async fn otp_tokens`
and `async fn recovery_tokens` (`auth/two_factor.rs`, `pub fn router()` now `two_factor.rs:1653` with four
routes), the body DTOs that existed only to deserialize them (`OtpTokenInput`, `RecoveryTokenInput`), the
cookie helpers that only those two handlers called (`response_with_cookies`, `session_context`) and their
imports, and `OtpExchangeResult`'s `email`/`user_id` fields — the carrier root reads only `.tokens`
(`handlers.rs:2428`), so those two fields had no reader left once the REST handlers went (dead-code warning
observed in `/tmp/sso-drop-leg-BASELINE_ROUTES.log`).

The arms were verified as arms, not declarations: `../sso-drop-2026-12-05/carrier-arm-census.py` prints, per
route, which dispatch function holds the `"<Op>" =>` literal and whether a `*_FIELD` const exists
(`carrier-arm-census-2026-12-05.txt`).

## Pins, and the proof that each bites

`auth/routes.rs` — the single looping wire pin was replaced by one test per route so a red names the route:
`auth_api_keys` (:627), `auth_api_keys_token` (:635), `auth_api_keys_revoke` (:643),
`auth_workspace_invitations_delete` (:651), `auth_otp_backup_codes_status` (:659), `auth_otp_method_delete`
(:667), `auth_otp_provision_user` (:675), `auth_check_user` (:683), `auth_login_token` (:691), `auth_me` (:699),
`auth_roles` (:707), `auth_sso_exchange_token` (:715), `auth_otp_tokens` (:723), `auth_otp_recovery_tokens`
(:731) — all `*_answers_the_reference_frame`, each looping GET and POST through
`assert_cannot_route_frame` (:552). That helper asserts, separately and on the parsed body: status 404,
`message` == `Cannot <METHOD> <path>`, `error` == `Not Found`, `statusCode` == 404, the sorted key set equals
`{error, message, statusCode}`, and `extensions`/`subCode` are absent. No assertion is made on serialized key
order, per the coordinator's correction.

Plane pins added: `the_sso_exchange_token_flow_is_routed_on_the_metadata_plane_only` (:322),
`the_otp_token_flow_...` (:349), `the_recovery_code_token_flow_...` (:375) — each slices the owning file's
product region at `pub fn router()` and asserts both that the REST literal and handler are gone and that the
dispatcher calls the shared service fn. The text pin
`a_dropped_auth_path_answers_the_reference_cannot_route_frame` (:471) now lists 14 paths, and
`every_still_mounted_auth_path_answers_a_handler_frame_not_the_cannot_route_one` (:739) lost the three dropped
legs and keeps 16.

Flip proof (`../sso-drop-2026-12-05/three-route-drop-flip-2026-12-05.log`, `-j 1`,
`CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport`, `NUDGE_TEST_DATABASE_URL`/`TEST_REDIS_URL` both UNSET and
stamped, no database touched):

    BASELINE_ROUTES   rc=0  26 passed      BASELINE_TWO_FACTOR rc=0  19 passed      BASELINE_SSO rc=0  65 passed
    FLIP_A  restore HEAD's sso.rs            rc=101  3 FAILED  -> RESTORE sso=byte_identical
    FLIP_B  fallback frame error="NotFound"  rc=101 14 FAILED  -> RESTORE routes_mod=byte_identical
    FLIP_C  fallback frame gains subCode     rc=101 14 FAILED  -> RESTORE routes_mod_after_C=byte_identical
    RESTORED_ROUTES rc=0 26 passed          RESTORED_FRAME rc=0 14 passed

FLIP_A's three reds are exactly the sso family (text pin, plane pin, wire pin). FLIP_B and FLIP_C each turn all
fourteen per-route pins red, which is the point of splitting them: a frame change names every affected route.
`git status --porcelain` after the run lists the seven intended files plus three new `rust/parity/` dirs and no
`routes/mod.rs`, and `grep -c '"error": "NotFound"\|subCode": "ROUTE_NOT_FOUND"' rust/crates/server/src/routes/mod.rs`
is 0, so both flips were fully reverted.

## The coordinator's `/auth/me` 401 claim is not the reference's contract

`../auth-me-2026-12-05/ref-auth-route-table-from-source-2026-12-05.txt` lists every controller the reference
mounts under `ApiPath.Auth` (`= 'auth'`, `twenty-shared/src/types/ApiPath.ts:8`) straight from the 2.61.0
checkout: google, microsoft, sso (saml/oidc), google-apis, microsoft-apis, oauth-propagator,
`/auth/apps/custom`, `/auth/apps`. None declares a `me` handler, which matches the live probe
(`../drop-4-2026-12-05/ref-auth-me-status-2026-12-05.txt`: GET and POST, no bearer and invalid bearer, all four
-> `{"message":"Cannot <METHOD> /auth/me","error":"Not Found","statusCode":404}`). Nest decides routing from the
path table before any guard runs, so a valid credential cannot turn that 404 into a 401 — which is why the
skipped valid-token leg was never the missing piece and no token was minted against the read-only reference.
`auth_me_answers_the_reference_frame` therefore pins the measured 404 frame.

The port's own side of that comparison is measured too, and it already agrees: with no session presented,
`GET /auth/me` and `POST /auth/me` both answer
`{"message":"Cannot <METHOD> /auth/me","error":"Not Found","statusCode":404}`
(`../rest-surface-2026-12-05/header-frame-compare.txt:42-49`). The status and the body's three keys match; the
only header-name delta the capture records is `connection` and `keep-alive` present on the reference side and
absent from the header list the probe read on the port side (`only_in_port=-`). So a 401-on-`/auth/me`
requirement would move *both* planes away from the reference, not align the port with it.

## The fifteen rows that stay open, with the measurement that would close each

From the same arm census, split by what is actually missing on the carrier:

- No dispatch arm at all (8): `verifyTwoFactorAuthenticationMethodForAuthenticatedUser`
  (`/auth/otp/verify`), `generateTwoFactorAuthenticationBackupCodes` (`/auth/otp/backup-codes`),
  `generateTwoFactorAuthenticationRecoveryCode` (`/auth/otp/recovery/generate`), `signUpInNewWorkspace`
  (`/auth/workspace`, declared public at `handlers.rs:1432` and in the SDL but unarmed), `activateWorkspace`,
  `impersonate`, `stopImpersonation`, `signUpInWorkspace` (`/auth/workspace-invitations/accept`). These need
  arms in `metadata/api/handlers.rs`, which is not this lane's file.
- Armed but cookie-bound (5): `signUp` (`dispatch_public:1481`), `getAuthTokensFromLoginToken` (`:1452`),
  `renewToken` (`:1480`), `signOut` (`:1479`), and `/auth/impersonation/tokens` (shares `:1452`). The carrier
  has no `HeaderMap` anywhere in its dispatch surface, and these REST handlers are the port's only callers of
  `session::issue_session_for_token_pair` (`auth/session.rs:1217`, still used from `auth/routes.rs:59/:90/:113`
  and `auth/workspace_lifecycle.rs:1455`); the reference sets no cookie on the carrier
  (`../drop-4-2026-12-05/ref-carrier-cookies-2026-12-05.txt`), so the e2e legs must be re-homed to a
  body-carried credential before the registrations can go.
- Armed with a guard gap (1): `initiateOTPProvisioning` (`dispatch_public:1465`) for `/auth/otp/provision`.
  The REST `provision` handler is the only caller of `assert_enrollment_not_reserved_for_recovery`
  (`two_factor.rs:537`, called at `:1582` and `:1586`); dropping the route removes that assertion unless the
  carrier root takes it on.
- GET-leg gap (1): `sendInvitations` (`/auth/workspace-invitations`, arm lives in `dispatch` at `:281`, so it
  is authenticated-plane only) — the REST GET leg has no carrier counterpart.

## Runner scripts kept with the evidence

`three-route-drop-flip.sh` (the proof above), `carrier-arm-census.py`, `crosscheck-coordinator-capture.py`,
`port-vs-reference-frames.py` (the port's own per-route frame next to the capture's, against a server booted on
the lane's own port 3043 with the parity database), `e2e-carrier-legs.sh` (boot + the two rewritten sections),
`carrier-live.sh`, `sso-carrier-frame.py`.

Ledger prediction once the carrier-side work lands (cookie header surface + a `signUpInNewWorkspace` arm, both
in `metadata/api/**`): 18 → 12 rows in one batch, with the nine `COOKIE`-classified legs re-homed on the
carrier. Until then the instrument's `DROPPABLE TODAY` set stays at `/auth/otp/provision` and
`/auth/workspace-invitations`, and neither is droppable in this lane without breaking its own suite
(`two_factor.rs:1602`/`:1611` guards, and the `/auth/workspace-invitations` GET leg).

---

# 2026-12-06 — the carrier battery taken to green, and three boot defects that were not code verdicts

The sections `rust/tools/e2e/sso.inc.sh` and `rust/tools/e2e/two-factor.inc.sh` are the e2e legs that the
three-route drop moved onto the metadata carrier. Run through `../sso-drop-2026-12-05/e2e-carrier-legs.sh`,
they went 104 failures → 33 → 2 → **0** across four causes, three of which were my harness environment, not
the product:

**1. The boot signed the parity database with the wrong key.** Every token-minting leg answered
`no encryption key matches the envelope key id` (`auth/crypto.rs:108`), because
`core."signingKey"."privateKey"` in `nudge_ui_parity` is wrapped under key id `c4bba86f` while
`/tmp/nudge-server-ui-parity.env` carries an `APP_SECRET` whose fingerprint is `82e2b213`
(`envelope-key-census.py` prints ids only, never key material). Fixed by adopting the secret the same way the
ledger instrument does — source `rust/tools/pg-shared.sh` and call `nudge_app_secret_env` (:131), then
override `APP_SECRET` *after* sourcing the parity env so the adopted value wins. The run stamps it as
`APP_SECRET_ENV_ADOPTED=acs-lane.env adopted_len=44`; the value is never printed.

**2. The carrier requires `origin: String!` on both redeem ops, and my rewritten queries omitted it.**
`getAuthTokensFromOTP` and `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` answered
`GRAPHQL_VALIDATION_FAILED` naming the missing argument — on the port *and* on the reference, with the same
message, which is how the requirement was proven: introspection is disabled on both planes, so the argument
shape had to be read from validation frames (`../sso-drop-2026-12-05/otp-recovery-shape-probe.sh`, output
`../sso-drop-2026-12-05/otp-recovery-shape-2026-12-05.log`). `schema-family-cmp.py` also named the wrong ops
(it pinned `getAuthTokensFromOtp`); corrected to the shipped spellings. Fixed in the queries and the helpers
(`md_otp_tokens` / `md_recovery_tokens` now pass `${3:-$BASE}`), not in the assertions.

**3. The cookie legs were 403 before reaching the code under test.** `auth/session.rs:587` accepts an origin
only when it equals the request's own base origin or appears in `allowed_credentialed_origins` (:545 =
derived `[server_url, frontend_url]` plus `AUTH_COOKIE_ALLOWED_ORIGINS`), and :572 **drops every derived
loopback origin when `node_env` is production** — which is the default when `NODE_ENV` is unset
(`crates/core/src/config.rs:71-73`). The battery sends the literal `origin: http://127.0.0.1:3000`, so any
other port or an unset `NODE_ENV` fails the whole cookie cascade. Fixed by mirroring CI exactly
(`.github/workflows/ci.yml:154-168`): boot on :3000 with `NODE_ENV=development
SERVER_URL=http://localhost:3000`, and pass `SERVER_URL` to the battery next to `BASE`. A
`lsof -nP -iTCP:3000 -sTCP:LISTEN` guard makes the runner refuse to boot rather than kill a peer's listener.
That took failures 33 → 2.

**4. The last two legs were a fixture, not an assertion.** `expired api key rejected` / `expired message`
want `FORBIDDEN` + the exact product string `"This API Key is expired"` (`auth/api_keys.rs:111`, distinct
from the mint-path `"This API Key has expired"` at :138). The fixture minted the short-lived token with the
key's own two-second expiry, so the JWT's `exp` claim rejected the request first and the DB expiry check —
the constraint under test — never ran. `rust/tools/auth-e2e.sh:522` now mints with `$plus_one_year`; the
assertions are untouched.

Final verdict, `../sso-drop-2026-12-05/e2e-carrier-legs-2026-12-05.log`:

    RUN_STARTED=2026-12-05T17:10:00Z HEAD=66c93b19 port=3000
    APP_SECRET_ENV_ADOPTED=acs-lane.env adopted_len=44
    PORT_FREE=3000 / HEALTHZ=1 after 1 probes
    E2E_RC=0   FAIL_LINES=0   204 checks, 0 failures
    FRAME_CAPTURE_RC=0   DROPPED_ROUTE_LEGS=3 EQUAL=3
    RUN_DONE=2026-12-05T17:11:05Z

The run before it is kept as a negative control: `shutdown signal received` in the boot log at
2026-12-05T17:07:04Z, an external SIGTERM to a server this lane started and whose PID it killed only at the
end. Twenty legs then answered `HTTP 000` and the failure count read 50. Nothing in the tree caused it, no
gate or harness was alive (`pgrep -x cargo` = 0), and the immediate re-run on the same binary and same tree
returned `E2E_RC=0` — so that 50 is an environment event, and the 0 is the measurement.

Correction to the `port-vs-reference-frames.py` note above: the runner now boots on the CI-contract port
(3000), not the carrier witness's 3043, and the capture header records
`port=http://127.0.0.1:3000   reference capture=437912f1 (19 routes + 2 controls)`. The three dropped routes
re-measured against that live boot are byte-equal to the reference frame on status, content-type, key set,
`message`, `error`, `statusCode`, and the absence of `extensions`/`subCode`.

**A divergence the 18 rows do not cover, for the coordinator to decide on.** On the carrier, the same refusal
serialises its top-level keys in the opposite order: reference
`{"errors":[…],"data":null}` vs port `{"data":null,"errors":[…]}`
(`../sso-drop-2026-12-05/sso-carrier-frame-2026-12-05.txt`, lines 9-13). Both sides carry `data: null` — my
earlier reading that the reference omits the key was wrong, the capture shows it last. So this is a key-order
difference on `POST /metadata`, the same class of constraint the `/auth/**` 404 pins deliberately do not
assert; no pin in this tip depends on it.

**Git state, verified rather than assumed (2026-12-06, after `git fetch origin`).** `origin/main` is still
`7994ad3b`; `git merge-base --is-ancestor 437912f1 origin/main` returns rc 1 and
`git cat-file -e origin/main:rust/parity/auth-transport-2/reference-404-frames/reference-404-frames.json`
returns "does not exist", so the reference-404 capture and the batch BM2/BM3 work exist only on the
coordinator's **local** main `e0db563e` — 37 commits ahead of the pushed ref, which is why the brief's
"committed on main as `437912f1`" and my "not in the pushed main" are both true of different refs. On
content, local main and this lane's `HEAD` are identical across `rust/crates/server/src/auth/**`
(`git diff --stat HEAD refs/heads/main -- rust/crates/server/src/auth` is empty), and against the pushed
`origin/main` the difference is 87 lines of pins this lane already published. Both merges are conflict-free:
`git merge-tree --write-tree HEAD refs/remotes/origin/main` → tree `7cb0974d`, and
`git merge-tree --write-tree HEAD refs/heads/main` → tree `f66fa373`, zero CONFLICT lines each. `origin/main` lands the **pushed** tip rather than local main, so no unpushed batch commit is published through
the lane branch; when the coordinator pushes main, one more merge closes the gap.

## The same proofs re-run on the merged tree (`post-merge-verify-2026-12-06.log`)

`origin/main` `7994ad3b` was merged as `d769f946` (rc 0, zero conflicts, tree `7cb0974d`), and the merge changed
nothing in this block: `git diff --stat 7c753778 HEAD -- rust/crates/server/src/auth` and the same compare on
`rust/crates/server/src/routes/mod.rs` are both empty, so the fallback frame and the fourteen pins came through
untouched. The whole verification leg was then re-run against the merged tree
(`../sso-drop-2026-12-05/post-merge-verify.sh`), fleet stamped idle
(`cargo=0 rustc=0 harness=0 gate=0`):

    FMT_RC=0
    BASELINE_ROUTES   rc=0 failed=0  26 passed  (auth::routes::tests)
    BASELINE_TWO_FACTOR rc=0 failed=0 19 passed
    BASELINE_SSO      rc=0 failed=0  65 passed
    FLIP_A rc=101 failed=3   -> RESTORE sso=byte_identical
    FLIP_B rc=101 failed=14  -> RESTORE routes_mod=byte_identical
    FLIP_C rc=101 failed=14  -> RESTORE routes_mod_after_C=byte_identical
    RESTORED_ROUTES rc=0 failed=0 26 passed
    RESTORED_FRAME  rc=0 failed=0 14 passed
    CLIPPY_RC=0 (0 error lines, -D warnings, -j 1, own target dir)

The flip anchors are identical to the pre-merge run (`FLIP_A 3`, `FLIP_B 14`, `FLIP_C 14`), and the drop-side
anchor in the driver was corrected before re-running: it read `git show HEAD:…sso.rs`, which after the drop
lands is the *dropped* file, so FLIP A would have restored nothing and reported DID_NOT_BIT. It now reads the
pushed `refs/remotes/origin/main` copy, which still carries the registration (verified: 1 hit at
`origin/main`, 0 at this tip).

One stamp in that log must not be over-read: `LEGS_CAPTURED=0`. The driver greps `^MOUNTED_LEG` in the baseline
leg's own log, but `cargo test` runs without `--nocapture`, so a passing test's stdout is swallowed — the count
is an artifact of capture, not evidence that the still-mounted legs did not run. `RESTORED_FRAME 14 passed` is
the line that proves those fourteen pins executed.

## Closure counted the way the differ counts it

`registration-census-2026-12-06.txt` reads each auth file's blob at the named ref and counts
`.route("/auth/…")` literals up to the first `#[cfg(test)]` line: `66c93b19` = 24, pushed `origin/main` = 24,
this tip = 21, removed exactly the three paths, added none. Since `origin/main` still reads 24, the three rows
close with the fold of this branch rather than before it; fifteen stay open with their port answers recorded in
`port-vs-reference-frames-2026-12-05.txt`.

## The merge changed one of those fifteen: `signUpInWorkspace` is armed now

Re-running the same instrument against the merged tree (`../sso-drop-2026-12-05/carrier-arm-census-2026-12-06-merged.txt`)
gives a different arm table, because `metadata/api/handlers.rs` gained 352 lines in `origin/main`:

- `signUpInWorkspace` had **no arm at all** at `66c93b19` (verified: `grep -c 'signUpInWorkspace" =>\|SIGN_UP_IN_WORKSPACE_FIELD =>' = 0`),
  and now dispatches at `handlers.rs:1483` to the root `sign_up_in_workspace` (`:2755`). **Correction, measured after
  I first wrote this bullet:** reading the root shows the arm is a refusal ladder only — it validates `email`
  and `password` against the reference's DTO rules and then returns
  `forbidden("New workspace setup is disabled", SIGNUP_DISABLED)` for every input; its own doc comment
  (`handlers.rs:2746-2753`) says the join exists only in the auth plane. The evidence that it does not carry the
  accept capability: `grep -c invitationToken rust/crates/server/src/metadata/api/handlers.rs` = **0**, and
  `join_workspace_if_invited` (`auth/account_tokens.rs:474`) has exactly one caller — `auth/account_tokens.rs:535`,
  inside the REST `accept_workspace_invitation` path registered at `auth/account_tokens.rs:62-65`. So dropping that
  route today deletes the port's only invitation-join implementation. The row stays **open**: fifteen, not fourteen.
  What closes it is a carrier root that performs the join from an `invitationToken`, which needs
  `join_workspace_if_invited` exposed out of the auth module — a `metadata/api/handlers.rs` change, not this lane's file.
  (The six e2e legs on the REST path are at `rust/tools/e2e/account-tokens.inc.sh:210`, `:213`, `:217`, `:221`, `:242`,
  `:245`, and the mount pin `auth/account_tokens.rs:2019` asserts two registrations, so those move with the drop.)
- `initiateOTPProvisioning` is still the guard gap it was: `handlers.rs` carries zero hits for
  `assert_enrollment_not_reserved_for_recovery` and zero for `AuthProvider::Impersonation`, so `/auth/otp/provision`
  stays open for the same reason, unchanged.
- Every `dispatch_public` anchor quoted earlier in this file drifted by one line (`dispatch_public` :1444 → :1445),
  so `:1452/:1465/:1479/:1480/:1481` are now `:1453/:1466/:1480/:1481/:1482`. The arms themselves are unchanged.
- Worth stating plainly, because the drop's justification depends on it: the three paths this tip removes all had
  live carrier arms **at the tree the binary was built from** (`getAuthTokensFromSSOExchangeToken` at `66c93b19:1455`,
  `getAuthTokensFromOTP` at `:1458`, `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` at `:1459`), and the
  re-homed legs that exercise them are the ones that went green at `E2E_RC=0`. The `NO-ARM` labels quoted in
  the row table further up this file came from an earlier probe; the same instrument run on `66c93b19`
  (`../sso-drop-2026-12-05/carrier-arm-census-2026-12-05.txt`, lines 5/8/9) already read those three as armed, and
  it is that file's `signUpInWorkspace arm=none` (line 18) that the merge changed.

## The `/auth/me` valid-credential leg is now measured, and it is still a 404

The brief repeated the requirement, and the earlier capture could not answer it:
`/tmp/nudge-ref-creds.json` holds only `email`/`origin`/`password`, so
`ref-auth-me-status-2026-12-05.txt` printed `skipped, no stored token` for the row that mattered. With a live
reference token available again, `../auth-me-2026-12-05/probe-ref-auth-me-live-token.py` walks every
`/tmp/*ref-token*` file, keeps the one the reference actually authenticates (`currentUser { id }` returns a row;
one of 44 files qualifies, length 668), and probes read-only. Full output kept in
`../auth-me-2026-12-05/ref-auth-me-live-token-2026-12-06.txt`; the tokens themselves are never printed:

    REF GET  /auth/me                    valid-token -> 404 application/json ['error','message','statusCode']
    REF POST /auth/me                    valid-token -> 404 application/json ['error','message','statusCode']
    REF GET  /definitely-not-a-route-xyz valid-token -> 200 text/html  (the SPA shell control)
    REF POST /auth/sso/exchange-token    valid-token -> 404 application/json
    REF POST /auth/otp/tokens            valid-token -> 404 application/json
    REF GET  /auth/roles                 valid-token -> 404 application/json

So the 401 requirement is now refuted by measurement rather than by argument: an authenticated caller gets the
same three-key JSON frame as an unauthenticated one, which is what Nest's path table implies — routing is decided
before any guard runs. The control in the same run rules out the alternative reading that the reference just
returns 404 for everything: a non-`/auth` unknown path still answers `200 text/html`. `auth_me_answers_the_reference_frame`
(`auth/routes.rs:694`) pins the measured frame; a pin asserting 401 would describe an endpoint the reference does
not have, and the port does not have it either — its own `GET`/`POST /auth/me` bytes are already equal to the
reference's (`../rest-surface-2026-12-05/header-frame-compare.txt:42-49`).

## Second instrument on the fifteen: none of them is free to drop

The row blocker is always stated as "the carrier has no counterpart yet", which is only the real blocker if the
port itself depends on the route. `../sso-drop-2026-12-05/consumer-census.py` (output
`consumer-census-2026-12-06.txt`) counts, per path, the callers in the shipped front-end sources
(`rust/crates/front-app|front-ui|front-core/src`), the legs in `rust/tools/**/*.sh`, and `rust/crates` references
outside the defining file, next to the carrier arm line:

    /auth/sign-up                  client 1 (front-app/src/auth.rs:389)  e2e 15  arm handlers.rs:1482
    /auth/tokens                   client 0  e2e 4   arm handlers.rs:1453
    /auth/token                    client 0  e2e 7   arm handlers.rs:1481
    /auth/sign-out                 client 0  e2e 1   arm handlers.rs:1480
    /auth/otp/provision            client 0  e2e 3   arm handlers.rs:1466
    /auth/otp/verify               client 0  e2e 2   no arm
    /auth/otp/backup-codes         client 0  e2e 3   no arm
    /auth/otp/recovery/generate    client 0  e2e 1   no arm
    /auth/workspace                client 0  e2e 29  no arm
    /auth/workspace/activate       client 0  e2e 2   no arm
    /auth/impersonate              client 0  e2e 8   no arm
    /auth/impersonation/tokens     client 0  e2e 2   arm handlers.rs:1453
    /auth/stop-impersonation       client 0  e2e 4   no arm
    /auth/workspace-invitations    client 0  e2e 21  no arm
    /auth/workspace-invitations/accept client 0 e2e 6 arm handlers.rs:1483

Two conclusions, both against a shortcut. First: **every one of the fifteen has at least one battery leg**
(the minimum is one, on `/auth/sign-out` and `/auth/otp/recovery/generate`), so there is no row that closes by
deleting a dead route — each drop has to re-home its legs, which is the work the blocker list describes.
Second: the six routes that already have a carrier arm are not six closable rows either; the arm exists, but for
the sign-in pair it is the cookie the REST plane provides, and for `signUpInWorkspace` it is a refusal ladder.
`/auth/sign-up` is additionally the only one of the fifteen the shipped front-end calls
(`front-app/src/auth.rs:389`), so its drop needs a client-side change as well, which is the front-ui lane's file.






## 2026-12-06 second pass: the three cheapest paths were registered, dropped, and proven to reach the frame

Attempted (c)+(d) for `/auth/tokens`, `/auth/token`, `/auth/sign-out` (the three whose carrier twins the census
reported as real arms: `handlers.rs:2352`, `:2556`, `:1480`). Registrations removed from `auth/routes.rs:18-21`,
handlers `auth_tokens`/`renew_token`/`sign_out` deleted, and `service.rs:46-57` (`RenewTokenInput`, `SignOutInput`)
deleted because nothing constructs them once the REST bodies go - clippy runs `-D warnings`, so a never-constructed
DTO fails the gate. `grep -rn "RenewTokenInput|SignOutInput" --include=*.rs rust/crates rust/tests` = the two
declarations only, so the delete is total. The whole change (+97/-97 across the two files) is kept as
`drop-3-patch-2026-12-06.diff` next to this file, ready to re-apply.

Measured verdict while the BM harness held the port-3040 mutex (`cargo test -j 1 -p nudge-server --lib
auth::routes::tests`, own target dir): `TEST_RC=0`, `test result: ok. 32 passed; 0 failed; 2716 filtered out`.
New pins that ran green: `auth_tokens_answers_the_reference_frame`, `auth_token_answers_the_reference_frame`,
`auth_sign_out_answers_the_reference_frame` (each GET+POST through `assert_cannot_route_frame`), plus
`the_login_token_exchange_flow_is_routed_on_the_metadata_plane_only`,
`the_token_renewal_flow_is_routed_on_the_metadata_plane_only`,
`the_sign_out_flow_is_routed_on_the_metadata_plane_only`. The dropped-path loop and the still-mounted list were
both updated, and `every_still_mounted_auth_path_answers_a_handler_frame_not_the_cannot_route_one` stayed green,
so the other thirteen paths still answer a handler frame.

Flip proofs from the same tree (`/tmp/at-flips.log`, three legs, each restoring the file afterwards):

- **FLIP_A** re-registered `.route("/auth/tokens", get(...))`: `rc=101`, `28 passed; 4 failed`, failing
  `a_dropped_auth_path_answers_the_reference_cannot_route_frame`,
  `the_login_token_exchange_flow_is_routed_on_the_metadata_plane_only`,
  `the_token_renewal_flow_is_routed_on_the_metadata_plane_only`, `auth_tokens_answers_the_reference_frame`.
- **FLIP_B** deleted the `SIGN_OUT_FIELD => sign_out(state, selection, variables).await,` dispatch arm:
  `rc=101`, `31 passed; 1 failed` - `the_sign_out_flow_is_routed_on_the_metadata_plane_only`.
- `auth_token_answers_the_reference_frame` stayed green under FLIP_A, which is the correct reading: Axum matches
  the exact path, so `/auth/token` and `/auth/tokens` are separately pinned despite the shared prefix.

So the routing machinery is NOT the blocker: once a registration leaves the product region, `routes/mod.rs`'s
`cannot_route_response` reproduces the reference's three-key 404 for these paths with no other change, and both
pin families bite when the contract moves.

## Why the three drops were reverted anyway: the consumers carry the capability, not the ledger

Two measured facts, both new today:

1. `/auth/tokens` is the only password-credential route that issues a `twenty-session` cookie. The carrier
   cannot replace it: every reference auth root answers `set-cookie=None` - `signUp`, `signOut`, `renewToken`,
   `getAuthTokensFromLoginToken`, `getAuthTokensFromOTP`, `initiateOTPProvisioning` and the query form are all
   recorded that way in `rust/parity/auth-transport-2/drop-4-2026-12-05/ref-carrier-cookies-2026-12-05.txt`.
   Three suites take their session cookie from that route: `auth-e2e.sh:410,432` (and the supersession, bridge
   and renewal legs `:417-448` that consume `NEW_SESSION_COOKIE`), `e2e/workspace-lifecycle.inc.sh:139`
   (`WL_COOKIE_NEW_SESSION` feeding `:141-148`), and `e2e/impersonation-success.inc.sh:52`
   (`IMP_FOUNDER_SESSION`/`IMP_ADMIN_TOKEN` feeding the whole impersonation tier). Re-homing those to the carrier
   deletes the opt-in session-cookie plane's coverage rather than moving it.
2. The carrier `sign_out` root at `metadata/api/handlers.rs:2903` calls
   `crate::auth::session::sign_out(state, None, refresh_token.as_deref())` - the session-token argument is a
   literal `None`, so a carrier sign-out cannot revoke a session established by cookie. Dropping `/auth/sign-out`
   therefore removes the port's only cookie-revocation path, and `auth-e2e.sh:450-457` is the leg that proves it.

Six local capture tools also mint through `/auth/tokens` (not in CI, not in the gate):
`rust/tools/user-shape-probe.py:68`, `record-validation-live.py:140`, `email-flow-e2e.py:156,201`,
`access-group-parity.py:146`, `perf-mint-token.py:48`, and `reference-command-menu-items-probe.py:81` uses
`/auth/token`. `rust/tools/build-rest-route-artifact.py:47-49` maps all three paths to their carrier ops, so the
instrument already names the twins.

`auth-e2e.sh` is not a harness leg: `grep -c e2e rust/tools/test-workspace.sh` = 0. It runs in GitHub Actions
(`.github/workflows/ci.yml:168,181`), so a broken re-home is invisible to the batch gate and lands as a CI red.

## What (c) needs before any of the fifteen can close

- A carrier-side session-cookie story, or an explicit product decision to delete the `x-twenty-session-cookie`
  plane (the reference has none). Until then `/auth/tokens`, `/auth/sign-out`, `/auth/impersonation/tokens` and
  the otp exchange paths are the plane's only entry points.
- Real (non-stub) carrier arms for the seven `STUB_ROOTS` twins named in the census table above:
  `verifyTwoFactorAuthenticationMethodForAuthenticatedUser`, `generateTwoFactorAuthenticationBackupCodes`,
  `generateTwoFactorAuthenticationRecoveryCode`, `impersonate`, `stopImpersonation`, `signUpInNewWorkspace`,
  `activateWorkspace`.
- The front-app caller is already off `/auth/sign-up` (commit `d58c2e99`, carrier `signUp` root), so that row is
  one registration away once the display-name/subdomain question is answered: the reference's `signUp` takes no
  workspace name (arg-contract capture `ref-arg-contract-2026-12-06.txt`), and the port's battery passes
  `workspaceDisplayName`+`subdomain` in eleven legs, so `/auth/sign-up` cannot drop until the battery's fixture
  naming moves to `signUpInNewWorkspace`/`updateWorkspace`, both of which are stubs today.

Because the three blockers above are product decisions rather than this lane's edits, the working tree was
restored after the measurement (`git checkout -- rust/crates/server/src/auth/routes.rs
rust/crates/server/src/auth/service.rs`; verified: five `/auth` registrations, fourteen frame pins and both DTOs
back, `git status --porcelain` clean apart from this patch file). Nothing shipped from this pass changes routing;
the patch and the verdicts above are the deliverable.

## 2026-12-06 reference input-field oracle (read-only, no row written)

`rust/parity/auth-transport-2/fifteen-2026-12-06/ref-input-fields-2026-12-06.txt` (rc=0, 34 lines, no token sent,
so every accepted field stopped at the auth guard). Measured accepted sets:

- `Mutation.signUpInNewWorkspace(input: SignUpInNewWorkspaceInput!)`: `displayName`, `captchaToken`,
  `affiliatePartnerName`.
- `Mutation.updateWorkspace(data: UpdateWorkspaceInput!)`: `displayName`, `inviteHash`, `customDomain`.
- `Mutation.signUpInWorkspace` has **no `input` argument at all** - every candidate answered
  `Unknown argument "input" on field "Mutation.signUpInWorkspace"`, so its signature is flat arguments. This
  corrects the assumption that the invite-signup root mirrors the input-object shape.

Limitation, stated so the next reader does not over-read it: the script stamps the fields a type accepts; for the
two input types above it emitted no row for the candidates a type rejects (the `ABSENT` branch produced only its
legend line), so "not listed" is not a measured absence. `subdomain` was never in the candidate list, so the
port-only `subdomain` field on `SignUpInput` remains unmeasured against the reference.

Consequence for the blocker plan: the carrier can express workspace naming through `signUpInNewWorkspace(input:
{displayName})` or `updateWorkspace(data: {displayName})`, both of which the reference defines - but on the port
both roots are `STUB_ROOTS` entries (`metadata/api/service.rs:14529` and `:14784`), so the battery's eleven
`workspaceDisplayName` fixtures can only move after one of those two roots is implemented for real.

Re-run of the census with the globs quoted and placed before the pattern; the first pass put
them after --, so grep read them as file operands and inflated the shell/tools columns. The
tracked table is dependent-leg-census-2026-12-06.txt. Battery legs per path: sign-up 15,
workspace 29, workspace-invitations 21, token 7, impersonate 8, tokens 4, stop-impersonation 4,
accept 6, otp/provision 3, otp/backup-codes 3, workspace/activate 2, otp/verify 2,
impersonation/tokens 2, sign-out 1, otp/recovery/generate 1. Every one of the fifteen has at
least one battery leg, so no row closes by deleting a dead route.

## 2026-12-06 (d) - carrier-parity map for the fifteen, measured on the lane tip

The brief assumed a removed REST route is replaced by its metadata twin. Measured, that holds for the
routes whose twin has a real dispatch arm and fails for six of them. Three discriminators were checked
per route, all from source:

* **armed** - the twin has an explicit dispatch arm before the stub fallback
  (`metadata/api/handlers.rs:285`, `name if service::stub_root(name).is_some() => stub_root(ctx)`).
  Arms by `*_FIELD` const live at `handlers.rs:1398-1407` and `:1466-1483`; arms by literal name in
  the match at `handlers.rs:267-281` (104 literal arms total, `/tmp/arms-literal.txt`).
* **stub-declared** - the name appears in `service::STUB_ROOTS`
  (`metadata/api/service.rs:13182-14888`, 341 entries). A stub that is *also* armed is served for real
  (arm wins, it precedes the fallback); a stub with no arm answers `stub_root_value`
  (`service.rs:14894-14914`) - `{"__typename": T}` / `""` / `false` / `0` - which is a shape, not a
  capability.
* **cookie plane** - whether the handler is the only place the flow grants a `twenty-session` cookie.

| route | twin | armed | stub-declared | cookie | verdict if the route is deleted today |
|---|---|---|---|---|---|
| POST /auth/sign-up | signUp | yes | no | issues (`routes.rs:59`) | works, but `signUp` ignores `workspaceDisplayName`/`subdomain` (`ref-input-fields-2026-12-06.txt`) and `updateWorkspace`/`activateWorkspace` have no arm |
| POST /auth/login/password | signIn | yes | no | - | closes |
| POST /auth/tokens | getAuthTokensFromLoginToken | yes | yes | **issues** (`:90`) | closes on the carrier; the cookie grant disappears because the carrier body issues no `set-cookie` |
| POST /auth/token | renewToken | yes | no | **issues** (`:113`) | same split: pair returns, cookie does not |
| POST /auth/sign-out | signOut | yes | yes | clears (`:140`) | **regression** - the carrier body is `session::sign_out(state, None, refresh_token)` (`handlers.rs:2911`) and `session.rs:975-989` revokes a session only `if let Some(session_token)`, so a cookie session survives carrier logout |
| POST /auth/workspace-invitations | sendInvitations | yes (`:281`) | yes | - | closes |
| GET /auth/workspace-invitations | findWorkspaceInvitations | **no arm** | yes | - | listing lost - the twin answers a synthetic node |
| POST /auth/workspace-invitations/accept | acceptWorkspaceInvitation | **no arm** | no | - | **no carrier root at all** (`Cannot query field`) |
| POST /auth/otp/provision | initiateOTPProvisioning | yes (`handlers.rs` arm) | yes | - | closes |
| POST /auth/otp/verify | verifyTwoFactorAuthenticationMethodForAuthenticatedUser | **no arm** | yes | - | verification lost |
| POST /auth/otp/backup-codes | generateTwoFactorAuthenticationBackupCodes | **no arm** | yes | - | backup codes lost |
| POST /auth/otp/recovery/generate | generateTwoFactorAuthenticationRecoveryCode | **no arm** | yes | - | recovery codes lost |
| POST /auth/workspace | createWorkspace | **no arm** | no | - | **no carrier root at all** |
| POST /auth/impersonation/tokens | getAuthTokensFromLoginToken | yes | yes | **issues** (`workspace_lifecycle.rs:1455`) | pair returns, cookie does not |
| POST /auth/impersonate / stop-impersonation / workspace/activate | impersonate / stopImpersonation / activateWorkspace | **no arm** | yes | issues/clears | all three lost |

Six routes have no working carrier twin: `/auth/workspace-invitations` (GET),
`/auth/workspace-invitations/accept`, `/auth/otp/verify`, `/auth/otp/backup-codes`,
`/auth/otp/recovery/generate`, plus `/auth/workspace`. For those, deleting the REST registration makes
the flow unservable while the ledger row reads closed. `/auth/sign-out` is worse than unservable: it
silently stops revoking.

### Battery surface (why a drop is not a one-line retarget)

`rust/tools/auth-e2e.sh` plus `rust/tools/e2e/*.inc.sh` make 103 auth calls, of which 38 capture
`set-cookie`, spread over 22 routes; the routes in this table carry these legs:
`/auth/otp/verify` 2 (`e2e/two-factor.inc.sh:69,:169`), `/auth/otp/recovery/generate` 1 (`:130`),
`/auth/otp/backup-codes` 1 (`:136`), `/auth/otp/provision` 3, `/auth/workspace-invitations` 21
(POST+GET, the invitation suite is the setup primitive for the acceptance flows),
`/auth/sign-up` 7, `/auth/tokens` 8, `/auth/token` 2, `/auth/sign-out` 2, `/auth/impersonation/tokens` 4.
There is no cookie-minting helper on the metadata plane in the harness, so every cookie row also needs
a battery change, not only a route change.

### What would actually close the rows, in order of cost

1. Arm `acceptWorkspaceInvitation` and `createWorkspace` in `metadata/api/handlers.rs` (two roots, no
   stub involved) - owned by meta-converge right now, so this is a coordination item, not a lane edit.
2. One-line carrier fix for revocation: pass the presented session token instead of the literal `None`
   at `handlers.rs:2911`; `session.rs:975-989` already handles it.
3. Real roots for the four OTP/invitation stubs (`findWorkspaceInvitations`,
   `verifyTwoFactorAuthenticationMethodForAuthenticatedUser`,
   `generateTwoFactorAuthenticationBackupCodes`, `generateTwoFactorAuthenticationRecoveryCode`).
4. Only then delete the registrations and move the paths from the still-mounted list at
   `auth/routes.rs:749-764` into `a_dropped_auth_path_answers_the_reference_cannot_route_frame`
   (`auth/routes.rs:471-508`).

### Delivered this cycle (nothing was deleted)

* `d58c2e99` - step (b): the one real frontend caller, `front-app/src/auth.rs:396`, now posts
  `mutation SignUp` to `/metadata`; `cargo test -p nudge-front-app auth` -> 50 passed / 0 failed.
* `65ac9cc4` - step (c) run for real on `/auth/tokens` + `/auth/token` + `/auth/sign-out`: with the
  three registrations removed, `cannot_route_response` (`routes/mod.rs:103-140`) reproduces the exact
  reference frame - 32 passed / 0 failed, and both pin families bite (FLIP_A `rc=101` with four named
  failures, FLIP_B `rc=101` on the sign-out survival pin). The change was reverted on measurement, not
  on doubt: `routes.rs:90` and `:113` are the port's only password-login cookie issuers and the carrier
  cannot revoke a session (`handlers.rs:2911`). The patch is preserved at
  `../fifteen-2026-12-06/drop-3-patch-2026-12-06.diff` for the batch that also moves the cookie suites.
* `91bc1450` - the read-only reference input-field oracle and its output (`ref-input-fields-2026-12-06.txt`).
* `1b4f5e2e` - the caller census: one frontend caller in the fleet, fifteen paths all live in the battery.

`rust/UI_PARITY.md` untouched; no ledger file written from this lane; the reference was only read.

## 2026-12-06 (e) - step (b) corrected to the reference's six-argument signUp

The coordinator's live introspection gives `Mutation.signUp(email!, password!, captchaToken!,
locale!, verifyEmailRedirectPath!, affiliatePartnerName!)`, recorded in
`rust/parity/auth-transport-2/reference-auth-mutation-contracts.md` at `4375f1f8` (on the coordinator's
local `main`; `origin/main` is still `316c2363`, so this lane tip does not yet carry that file - the
pin message cites the path, which resolves once that commit lands). `d58c2e99` had shipped a
three-argument document (`email`, `password`, `locale`), which the port accepts because it declares the
other three optional - so the leg stayed green while the shape was not the reference's. Corrected in
`crates/front-app/src/auth.rs:395-405`: the document now declares all six variables as `String!` and
supplies `captchaToken: ""`, `verifyEmailRedirectPath: "/verify"`, `affiliatePartnerName: ""`.

Pin `the_sign_up_call_requests_the_metadata_root_with_its_own_label` (`auth.rs:692`) now asserts
each of the six arguments individually, the non-null declaration, and that each of the three new
variables is present in the `variables` object. Proven: `cargo test -j 1 -p nudge-front-app auth` ->
`50 passed; 0 failed`; FLIP_1 (drop `affiliatePartnerName: $affiliatePartnerName` from the root call)
-> `rc=101`, that pin FAILED; FLIP_2 (drop `"verifyEmailRedirectPath": "/verify"` from the variables)
-> `rc=101`, same pin; RESTORE -> `rc=0`.

### Two answers to the coordinator's findings

* **`authenticate` is not a metadata root anywhere in the port.** `grep -rn '"authenticate"'
  rust/crates/server/src --include='*.rs'` returns no line, and the metadata dispatcher has no arm or
  const for it, so there is nothing to reconcile against the core plane.
* **One real shape divergence in the reference contract, in the file meta-converge owns.** The port
  declares the four non-credential `signUp` arguments as nullable optional
  (`metadata/api/selection.rs:6911-6919`: `("captchaToken", "String", false, "")` and the same for
  `locale`, `verifyEmailRedirectPath`, `affiliatePartnerName`), where the reference types them
  `String!`. The argument NAMES match, so a six-argument document validates on both planes; the
  nullability differs, which is visible to introspection and therefore to the parity instrument.
  Noted here rather than edited.

The carrier's `sign_up` root still reads only `email`, `password`, `locale`
(`metadata/api/handlers.rs:2718-2726`) and hardcodes `workspace_display_name: None, subdomain: None`,
so a signed-up account gets the generated workspace name on both planes only if that root is extended -
also a `metadata/api/*` item.

## 2026-12-06 (f) - /auth/otp/provision removed from the REST plane

The coordinator's carrier-root map made the argument list for every one of the fifteen measurable, and
the port-side arm check settles which removals preserve capability. Arms were counted by resolving each
twin name to either a literal dispatch arm or a `*_FIELD` const in `metadata/api/handlers.rs`:

* **armed on the port carrier**: `signUp`, `signIn`, `getAuthTokensFromLoginToken` (`:1453`),
  `renewToken` (`:1481`), `signOut` (`:1480`), `signUpInNewWorkspace`, `initiateOTPProvisioning`
  (`:1466`), `getAuthTokensFromOTP` (`:1459`),
  `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` (`:1460`), `sendInvitations` (`:281`),
  `checkWorkspaceInviteHashIsValid` (`:1474`), `findWorkspaceFromInviteHash` (`:1477`).
* **no arm, so only the `STUB_ROOTS` fallback answers** (`handlers.rs:285` ->
  `service.rs:14894-14914`): `verifyTwoFactorAuthenticationMethodForAuthenticatedUser`,
  `generateTwoFactorAuthenticationBackupCodes`, `impersonate`, `stopImpersonation`, `activateWorkspace`.

`/auth/otp/provision` sits in the armed list, so the removal landed:

* `auth/two_factor.rs` - the `.route("/auth/otp/provision", post(provision))` registration, the
  `provision` handler, `ProvisionInput`, and the two items that only it used
  (`assert_enrollment_not_reserved_for_recovery` and `RECOVERY_ENROLLMENT_RESTRICTED_MESSAGE`) are gone.
  The shared `pub async fn initiate_provisioning(` stays: it is what the carrier root `:2488` calls, and
  the carrier derives the workspace from the login token
  (`workspace_id_from_login_token`) instead of taking a `workspaceId` field.
* `auth/routes.rs` - `(Method::POST, "/auth/otp/provision")` moved out of the still-mounted list into the
  `dropped` array of `a_dropped_auth_path_answers_the_reference_cannot_route_frame`, plus
  `auth_otp_provision_answers_the_reference_frame` (`assert_cannot_route_frame` over GET and POST) and
  `the_login_token_provisioning_flow_is_routed_on_the_metadata_plane_only` in `two_factor.rs`, which
  asserts the region before `#[cfg(test)]` so the test module's own needle cannot satisfy it.
* `rust/tools/auth-e2e.sh` - `PROVISION_QUERY` (the root's two measured arguments, `loginToken` and
  `origin`, selecting `uri`) and the `md_provision` wrapper beside `md_exchange`;
  `rust/tools/e2e/two-factor.inc.sh:51,:59` now call `md_provision "$TFA_LOGIN_TOKEN"` instead of the
  REST route, keeping the `check ... 200` plus the existing data assertions
  (`uri present`, `secret extracted`, `same uri`), which is the house idiom for a plane that always
  answers 200.

Verdicts: `cargo test -j 1 -p nudge-server --lib auth::routes::tests` -> `27 passed; 0 failed`;
`--lib auth::two_factor::tests` -> `20 passed; 0 failed`; `cargo check -j 1 -p nudge-server --all-targets`
-> no warning, so nothing dead was left behind for the `-D warnings` leg; `cargo fmt -p nudge-server
--check` rc 0; `sh -n` clean on both battery files. Flip proofs (`/tmp/at-provision-flips.log`):
FLIP_1 restores `.route("/auth/otp/provision", post(verify_method))` -> `rc=101` with
`auth_otp_provision_answers_the_reference_frame` and
`the_login_token_provisioning_flow_is_routed_on_the_metadata_plane_only` FAILED; FLIP_2 revives
`struct ProvisionInput` and `async fn provision(` -> `rc=101` with the metadata-plane pin FAILED;
RESTORE -> `rc=0`, `8 passed; 0 failed`.

UNMEASURED: the two re-homed battery legs were not executed - `auth-e2e.sh` needs a booted server and
the canonical harness leg was live throughout, so only the shell syntax and the port-side arm were
verified. The next CI run of the two-factor suite is the first live read of those legs.

Still open in the thirteen: `/auth/otp/verify`, `/auth/otp/backup-codes`, `/auth/impersonate`,
`/auth/stop-impersonation`, `/auth/workspace/activate` have no carrier arm, so removing them makes the
flow unservable rather than migrated; `/auth/tokens`, `/auth/token`, `/auth/sign-out`,
`/auth/impersonation/tokens` are armed but are the port's only cookie grant/revoke sites, and the
carrier `signOut` body passes `None` as the session token (`handlers.rs:2911`).

## 2026-12-06 (g) - per-row blocker for the twelve that remain after /auth/otp/provision

The coordinator's `carrier-root-map-2026-12-06.md` (`1032101b`) lists the REFERENCE's root for all
fifteen and states that the mapping judgement belongs to this lane. So each remaining row was scored
against three port-side measurements: does the port carrier arm the root at all; does the reference's
argument list match what the port root reads; and how many tool sites consume the REST path.

Counts are `grep -rn <path> rust/tools --include='*.sh' --include='*.py'` (all tool sites) and the same
pattern restricted to `api-surface-diff.py`, `seed-parity-fixture.py`, `measure-batch-ledger.sh`
(instrument + fixture). Arm status is the resolved dispatch check: literal arm, or the root's
`*_FIELD` const, in `metadata/api/handlers.rs`; the negative cases were re-checked repo-wide and each of
those eight names occurs ONLY in the `STUB_ROOTS` table in `metadata/api/service.rs` - no arm, no root
function anywhere in `rust/crates/server/src`.

| row | port carrier | args match | tool sites (instr/fixture) | what actually blocks the deletion |
|---|---|---|---|---|
| POST /auth/tokens | `GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD` armed `handlers.rs:1453` | yes (`loginToken`, `origin`) | 11 / 0 | it is a `set-cookie` issuer (`routes.rs:90`); the carrier body issues none, and the reference sets no cookie on any auth root |
| POST /auth/token | `RENEW_TOKEN_FIELD` armed `:1481` | yes (`appToken`) | 16 / 0 | same: cookie renewal lives only on this route (`routes.rs:113`) |
| POST /auth/sign-out | `SIGN_OUT_FIELD` armed `:1480` | yes (`refreshToken`) | 2 / 0 | `handlers.rs:2911` calls `session::sign_out(state, None, refresh_token)`, and `session.rs:975-989` revokes a session only when a session token is present - so the carrier cannot express the revocation leg at `auth-e2e.sh:455-457` without changing what that leg asserts |
| POST /auth/sign-up | `SIGN_UP_FIELD` armed `:1482` | six args now sent by the caller | 25 / **6** | `/auth/sign-up` is the fixture and instrument primitive: `seed-parity-fixture.py:319` provisions the parity workspace through it, `api-surface-diff.py:2253` and `:2484` read its routing state, `parity-compare.py:294`/`:511`, `email-flow-e2e.py:100`, `access-group-parity.py:160`, `capture-event-bus-two-process.sh:95` create accounts through it, and six e2e includes sign users up with `workspaceDisplayName`/`subdomain` that `signUp` ignores |
| POST /auth/otp/verify | none - `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` is stub-only | - | 3 / 0 | the carrier answers only the stub shape (`service.rs:14894-14914`); the flow has no implementation off the REST plane |
| POST /auth/otp/backup-codes | none - `generateTwoFactorAuthenticationBackupCodes` stub-only | - | 5 / 0 | same |
| POST /auth/otp/recovery/generate | none - `generateTwoFactorAuthenticationRecoveryCode` stub-only; the armed `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` (`:1460`) exchanges a code for tokens, it does not mint one | no | 2 / 0 | the map's root is the next step in the flow, not this one |
| POST /auth/workspace | none named `signUpInNewWorkspace` (stub-only `service.rs:14529`); the port arms `signUpInWorkspace` (`:1408`, `:1483`) | no - different root name | 40 / 0 | largest battery surface of the set, and the root the coordinator maps is not the root the port serves |
| POST /auth/workspace/activate | none - `activateWorkspace` stub-only `service.rs:13759` | - | 3 / 0 | activation would have no implementation |
| POST+GET /auth/workspace-invitations | `sendInvitations` armed `:281`, but `findWorkspaceInvitations` stub-only `service.rs:13474` | POST yes | 26 / 0 | one registration serves both methods (`account_tokens.rs:57-60`), so the path cannot leave the router while the GET has no carrier implementation |
| POST /auth/workspace-invitations/accept | no root at all: `acceptWorkspaceInvitation` appears nowhere in `rust/crates/server/src`; the armed `checkWorkspaceInviteHashIsValid` `:1474` / `findWorkspaceFromInviteHash` `:1477` only validate a hash | no | (path shares the invitation registration) | accepting an invitation has no carrier equivalent |
| POST /auth/impersonate, POST /auth/stop-impersonation | none - both stub-only (`service.rs:14279`, `:14569`) | - | 11 / 2 and 6 / 1 | the instrument itself probes these paths, so they move as a pair with the instrument's expectation |
| POST /auth/impersonation/tokens | `getAuthTokensFromLoginToken` armed, but the map names `impersonate` (stub-only) | no | 4 / 1 | cookie issuer (`workspace_lifecycle.rs:1455`) plus the name mismatch |

### The two edits that would unlock eight of these rows, both in the file meta-converge owns

1. `handlers.rs:2911` - pass the presented session token instead of the literal `None` so carrier logout
   revokes a session. Unblocks `/auth/sign-out`.
2. Real roots (arm + implementation) for `signUpInNewWorkspace`, `activateWorkspace`, `impersonate`,
   `stopImpersonation`, `findWorkspaceInvitations`, `acceptWorkspaceInvitation`,
   `verifyTwoFactorAuthenticationMethodForAuthenticatedUser`,
   `generateTwoFactorAuthenticationBackupCodes`, `generateTwoFactorAuthenticationRecoveryCode`. That is
   product capability, not routing.

And one this lane can do with a grant over the tool files: move `seed-parity-fixture.py:319`,
`parity-compare.py:294`, `email-flow-e2e.py:100`, `access-group-parity.py:160` and
`capture-event-bus-two-process.sh:95` onto the carrier `signUp`, then re-anchor the differ's own
`/auth/sign-up` probes at `api-surface-diff.py:2253`/`:2484`. Until that happens, deleting the sign-up
route leaves the parity fixture unable to provision a workspace - the failure mode already documented at
`measure-batch-ledger.sh:109` and `differ-fidelity-run.sh:51` (the fixture has no workspace, the
instrument then has nothing to measure).

Nothing was deleted in this section. The lane keeps `/auth/otp/provision` as the one closed row: armed
twin, matching arguments, no cookie plane, two battery legs moved onto `md_provision`.

## 2026-12-06 (h) - step (1) done: `/auth/sign-up` is off the REST plane, `b0548fe4`

The coordinator's order starts with sign-up ("the frontend caller already moved to the carrier root …
this one is a registration removal plus the pin move"), and the front-app side was already true when
measured: `front-app/src/auth.rs:396` posts the `signUp` root with the reference's six arguments and no
frontend file mentions `/auth/sign-up` any more. So the removal was unblocked, and section (g)'s blocker
was the tool surface - which this commit moves with the route.

### What left the product

`auth/routes.rs` lost `.route("/auth/sign-up", post(sign_up))` and the `sign_up` handler; `service::SignedUp`
lost its `user_id` field because its only reader was that handler (the carrier arm uses
`signed_up.workspace_id` and `signed_up.tokens`, `metadata/api/handlers.rs:2743`, `:2751-2752`, `:2759`) and
clippy runs `-D warnings`. The path joined the `dropped` array of
`a_dropped_auth_path_answers_the_reference_cannot_route_frame` (`auth/routes.rs:440`, entry at `:466`), which
is where the pin for a removed route lives in this file's idiom, and its `(Method::POST, "/auth/sign-up")`
entry was taken out of `every_still_mounted_auth_path_answers_a_handler_frame_not_the_cannot_route_one`
(pre-drop `:761`; the list now runs `:786-799` with sign-up absent). That move is the whole pin transfer: the
path went from "asserted to answer a handler" to "asserted to answer the reference's 404 frame", which is what
the differ keys on.

### Pins moved, not deleted

Sign-up had no dedicated pin before this commit - `git grep '"/auth/sign-up"' 29b3dbff -- rust/crates` returns
the registration and the still-mounted entry and nothing else - so the two pins below are new coverage on top
of the moved aggregate leg, not a rewrite of a named test:

- `auth_sign_up_answers_the_reference_frame` (`auth/routes.rs:657`) - both verbs through
  `assert_cannot_route_frame` (`:518`), which pins status 404, `application/json; charset=utf-8`, the sorted
  key set, and the three cells of Nest's frame;
- `the_sign_up_flow_is_routed_on_the_metadata_plane_only` (`:665`) - slices the source at
  `source.split("#[cfg(test)]")` and asserts inside the PRODUCT region only, because a whole-file `contains`
  is satisfied by this test module's own needle. Four legs: the path is not registered (`:674`), no `async fn
  sign_up(` exists in the REST module (`:680`), the dispatcher still arms `SIGN_UP_FIELD => sign_up(` (`:684`),
  and `metadata/api/selection.rs` still declares all six reference arguments plus `availableWorkspacesForSignUp`.

`front-app/src/auth.rs:695` (`the_sign_up_call_requests_the_metadata_root_with_its_own_label`, asserting
`!product.contains("\"/auth/sign-up\"")` at `:701`) already pins the other consumer, so both sides of the flow
are covered on their own plane.

### Consumers carried onto the metadata root

`SIGN_UP_QUERY` in `tools/auth-e2e.sh:87` is the primitive now, with `md_sign_up` (`:160`),
`md_signup_workspace` (`:165`), `md_signup_login_token` (`:173`) and `md_current_user_id` beside it. Moved:
`tools/auth-e2e.sh` (cookie block), `tools/e2e/two-factor.inc.sh:38-46`,
`tools/e2e/impersonation-success.inc.sh:25-32`, `tools/e2e/account-tokens.inc.sh:24-31` and `:157-164`,
`tools/e2e/workspace-lifecycle.inc.sh:5-13`, `:68-74`, `:131-136`, `tools/seed-parity-fixture.py` (the parity
workspace is provisioned through the carrier and parsed from JSON rather than grep), `tools/parity-compare.py:24-31`,
`tools/email-flow-e2e.py`, `tools/access-group-parity.py`, `tools/kanban-hotkey-capture.mjs:59-67`,
`tools/verify-kanban-pagination.mjs`, `tools/seed-show-page-port.mjs`, `tools/capture-event-bus-two-process.sh:97-104`.
All twelve parse (`/tmp/at-syntax.log`). `parity-compare.py` signs up on `RUST_BASE` only - the reference is
never sent a credential mutation, per the read-only rule.

### Measurements

Full table in `signup-drop-two-sided-2026-12-06.txt`; the short form:

- reference (no token, read-only, `2026-12-06T18:37`): `GET` and `POST /auth/sign-up` both answer
  `{"message":"Cannot <METHOD> /auth/sign-up","error":"Not Found","statusCode":404}`, 76 bytes,
  `X-Powered-By: Express` - matching `/routes/3` of `reference-404-frames.json` and `signup-POST-new` of
  `differ-fidelity-probe-2026-12-03.json`;
- port, this binary live on a socket: the same two frames byte-identical, and `POST /metadata` with the
  carrier `signUp` and a deliberately short password answers 200 with
  `errors[0].extensions.subCode = INVALID_INPUT`, which is the transport the row migrates onto;
- `FMT_RC=0`, `CLIPPY_RC=0`, `auth::routes::tests` `29 passed; 0 failed`, battery 447 checks / 18 failures
  against 419 / 18 on the pre-drop capture with an identical FAIL label set (`comm` empty both ways), so the
  drop added 28 legs and broke none;
- four flips, each `rc=101` with a named panic: re-registering the route trips
  `auth_sign_up_answers_the_reference_frame` at `:538` and the registration leg at `:674`; renaming the
  carrier arm trips the dispatch leg at `:683`; and a zero-line-shift flip (rename `auth_tokens` -> `sign_up`
  in both places, 845 lines before and after) trips the revive leg at `:679` with its own message. Every flip
  restored to `RESTORED=same`.

### Two extraction bugs this surfaced in tracked tools

Both predate the drop and were latent because nothing exercised them on a live database.
`md_signup_workspace` cut the wrong quoted field (`-f4` returned the literal `id`), which produced
`422 workspaceId: UUID parsing failed: invalid character: found \`i\`` and 119 battery failures; the same
`cut -d'"' -f4` bug sat in `capture-event-bus-two-process.sh:103-104`. And in the cookie block the login
token was read after `md_current_user` had replaced `$BODY`, so the exchange got an empty credential - now
read off the sign-up frame first, with a `carrier named a login token` check so the next time it breaks it
names itself instead of failing twelve legs downstream. `drop4-suite-run.sh` had two fixes too: re-assert
`PG_DATABASE_URL`/`REDIS_URL` after sourcing an adopted peer env file, and treat only a SHRINKING schema
shape as an environment event, since every sign-up legitimately adds a workspace schema.

### Fallout to carry, none of it blocking

1. `front-ui`'s `tools/capture-welcome-signup-payload.mjs:10` intercepts `*/auth/sign-up*` to capture the
   welcome payload. The route is gone, so the capture now throws `EXPECTED_ONE_SIGN_UP request, captured 0`
   and the page sends the carrier `signUp` document instead. Its evidence contract changed; it is their file.
2. `tools/email-flow-e2e.py` and `tools/access-group-parity.py` still carry legs against `/auth/login-token`
   and `/auth/tokens`, and a direct `INSERT INTO core.workspace "isImpersonationEnabled"` write that a fresh
   sign-up no longer populates. Untouched here; both fail identically before and after this commit.
3. `tools/build-rest-route-artifact.py:45` still maps `/auth/sign-up -> signUp`. It is a one-off generator
   with no caller, so the map is dead rather than wrong.
4. Eleven older artifacts under `rust/parity/` captured sign-up over REST (e.g.
   `welcome-flow-2026-11-29/sign-up.response.json` = `POST http://localhost:3000/auth/sign-up`). They are
   history; a later re-capture will take the carrier form.
5. Ledger anchor drift: `/auth/tokens`, `/auth/token`, `/auth/sign-out` move from `routes.rs:19/20/21` to
   `:18/19/20`. The api-surface rows regenerate on the next measure, so nothing needs hand-editing - and
   the sign-up row disappears on its own because the port stops answering the path.


## 2026-12-06 (i) - step (2) done: the /auth/otp trio is off the REST plane (`a7921c83`)

Full measurement: `otp-trio-two-sided-2026-12-06.md` in this directory.

**What left the product.** `two_factor.rs:1545-1547` registrations, the three handlers
(`verify_method`, `backup_codes_generate`, `recovery_generate`), the two body DTOs
(`VerifyMethodInput`, `RecoveryTargetInput`), `authenticated_user_id`, and the five imports they alone
needed (`axum::extract::State`, `axum::routing::post`, `axum::Json`, `serde::Deserialize`,
`super::middleware::AuthContext`). `router()` now returns `Router::new()` and stays merged at
`routes.rs:22` - the three earlier plane-only pins slice `pub fn router()`, so the function must survive.

**Pins moved, not deleted.** The three paths left the still-mounted list (`routes.rs:792-794`) and
joined the `dropped` array of `a_dropped_auth_path_answers_the_reference_cannot_route_frame`; three new
live `assert_cannot_route_frame` legs over GET and POST; one new source pin
`the_otp_verify_backup_code_and_recovery_flows_are_routed_on_the_metadata_plane_only` (`two_factor.rs:1888`).

**Battery, and why the extra failures are not this step's.** Drop run 441/26, control run on the merged
tree without the drop 439/26, identical FAIL label sets, `ENV_EVENT=0` on both. The pre-merge 447/18
baseline predates `origin/main` (18:36 vs a 18:42 merge), so seven `error_sub_code()` labels
(`invalid recovery code` x2, `revoked code refusal`, `limit reached code`,
`replay reports already verified`, `already verified code`, `supersede reason named`,
`mint refused the expired key`) arrived with main and are reported, not fixed here - `metadata/api/*`
is meta-converge's region.

**Steps 3-5, re-censused on the merged tree.** Carrier arms now live for `findWorkspaceInvitations`,
`activateWorkspace`, `impersonate`, `stopImpersonation` (`handlers.rs:294-297`) and
`signUpInWorkspace` (`handlers.rs:1512`), which is the reference's own accept flow
(`legs-reference-shapes.txt:41`), so `/auth/workspace-invitations` (GET+POST),
`/auth/workspace-invitations/accept`, `/auth/workspace/activate`, `/auth/impersonate` and
`/auth/stop-impersonation` are all closable. `handlers.rs` still contains zero `SET_COOKIE`, so the
three cookie-issuing paths (`/auth/tokens`, `/auth/impersonation/tokens`, plus `/auth/token` renewal)
and `signOut`'s `None` session token stay blocked. `/auth/workspace` has no reference route and no root
(`build-rest-route-artifact.py:86`), so its closure is a plain deletion with no migration target.
Battery callers to move: `account-tokens.inc.sh:179-216` carries the invitation pair (~16 legs),
`/auth/impersonate` 8, `/auth/stop-impersonation` 4, `/auth/impersonation/tokens` 2, `/auth/tokens` 11,
`/auth/sign-out` 1.
