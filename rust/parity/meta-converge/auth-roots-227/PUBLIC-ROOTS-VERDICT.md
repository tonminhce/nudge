# Task #227 — the 19 public auth roots on `/metadata`: stub vs real, root by root

Scope: `rust/crates/server/src/metadata/api/handlers.rs` (owned by this lane).
Task: the salvaged slice made `/metadata` *answer* the 19 roots anonymously. This document
decides, per root, whether answering is the same thing the reference does.

## Evidence used

| input | what it is |
| --- | --- |
| `public-roots-two-sided.json` / `.txt` | BEFORE: reference `:3001` (Host `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`) vs the port `:3051` built from this worktree, both anonymous |
| `public-roots-after.json` / `.txt` | AFTER the first three real handlers, same battery (32 cases) |
| `public-roots-final.json` / `.txt` | AFTER the whole slice, including the friendly-message renderer, on the binary built at 08:45Z |
| `public-roots-postfix.json` / `.txt` | AFTER the empty-`inviteHash` join fix, on the binary built at 09:04Z — **this is the source of the `port AFTER` column** (34 cases: the 32 above plus `... without the argument` for both invite roots) |
| `missing-arg-two-sided.txt` | the two documents that omit the non-null `inviteHash`, captured raw on both sides — the artefact for the `locations` divergence row |
| `md-error-lane/` | the parked lane's reference-side capture and its upstream listings (`_upstream-auth-roots.txt`, `_upstream-public.txt`) |
| `probe-public-roots.py` | the battery (19 roots + argument/alias/positive/control variants), `{live_hash}` masked |
| `render-capture.py` | turns a capture json into the table below; its `same` compares kind/code/subCode/extensionKeys/message/node only, so `locations` and header-level fields are judged separately |

Reference side is read-only: every document either carries a dead identifier or reads the
workspace's own `inviteHash`, so no resolver can write a row.

## Job 2 — the stub mechanism (answered first, because it bounds job 1)

- `service::stub_root` (`service.rs:13646`) and `service::stub_root_value` (`service.rs:13650`)
  are both `pub`, so the salvaged slice compiles; nothing needed changing to make it build.
- `anonymous_stub_answer` (`handlers.rs:1420`) is the only caller on the public path, and it
  funnels through `STUB_ROOTS` (`service.rs:11898`). So #227 and #154 already share **one**
  mechanism — no second stub path was introduced here.
- The weakness is the same one #154 has: `stub_root_value` is driven by the declared return
  type only (`[` → `[]`, nullable scalar → `null`, `Boolean` → `false`, numeric → `0`, string-ish
  → `""`, object → `{"__typename": Named}`). It cannot see the root's arguments or its name, so
  it can only ever be right for a root whose answer does not depend on its input.

## Job 1 — per-root verdict

Upstream `auth.resolver.ts` was read for every root (method bodies quoted below where they
decide the verdict). **No public auth root is stubbed upstream**: each one either verifies a
signed token, reads a row, or writes one. The table's `verdict` column says what the port must
do, not what it currently does.

| case | reference | port BEFORE the lane's handlers | port AFTER |
| --- | --- | --- | --- |
| `ALIAS findWorkspaceFromInviteHash` | ERR BAD_USER_INPUT/INVALID_INPUT "Workspace does not exist" fr="Workspace does not exist." | not captured | ERR BAD_USER_INPUT/INVALID_INPUT "Workspace does not exist" fr="Workspace does not exist." |
| `ALIAS signIn` | ERR UNAUTHENTICATED/USER_NOT_FOUND "User not found" fr="User not found." | ERR UNAUTHENTICATED/USER_NOT_FOUND "User not found" fr=null | ERR UNAUTHENTICATED/USER_NOT_FOUND "User not found" fr="User not found." |
| `CONTROL checkWorkspaceSubdomainAvailability` | ERR UNAUTHENTICATED/UNAUTHENTICATED "Missing authentication token" fr="You must be authenticated to perform this action." | ERR UNAUTHENTICATED/UNAUTHENTICATED "Missing authentication token" fr="You must be authenticated to perform this action." | ERR UNAUTHENTICATED/UNAUTHENTICATED "Missing authentication token" fr="You must be authenticated to perform this action." |
| `CONTROL getWorkspaceCreationDefaults` | ERR UNAUTHENTICATED/UNAUTHENTICATED "Missing authentication token" fr="You must be authenticated to perform this action." | ERR UNAUTHENTICATED/UNAUTHENTICATED "Missing authentication token" fr="You must be authenticated to perform this action." | ERR UNAUTHENTICATED/UNAUTHENTICATED "Missing authentication token" fr="You must be authenticated to perform this action." |
| `FIELD checkWorkspaceInviteHashIsValid` | DATA {"__typename": "WorkspaceInviteHashValid", "isValid": false} | DATA {"__typename": "WorkspaceInviteHashValid", "isValid": null} | DATA {"__typename": "WorkspaceInviteHashValid", "isValid": false} |
| `FIELD findWorkspaceFromInviteHash` | ERR GRAPHQL_VALIDATION_FAILED/None "Cannot query field "name" on type "WorkspaceFromInviteHash"." fr=null | ERR GRAPHQL_VALIDATION_FAILED/None "Cannot query field "name" on type "WorkspaceFromInviteHash"." fr=null | ERR GRAPHQL_VALIDATION_FAILED/None "Cannot query field "name" on type "WorkspaceFromInviteHash"." fr=null |
| `FIELD validatePasswordResetToken` | ERR FORBIDDEN/FORBIDDEN_EXCEPTION "Token is invalid" fr="You do not have permission to perform this action." | DATA {"email": null, "hasPassword": null, "id": null} | DATA {"email": null, "hasPassword": null, "id": null} |
| `POSITIVE checkWorkspaceInviteHashIsValid` | DATA {"isValid": true} | not captured | DATA {"isValid": true} |
| `POSITIVE findWorkspaceFromInviteHash` | DATA {"allowImpersonation": true, "displayName": "My Workspace", "id": "146e25fe-b7ca-4e0d-8e59-2c51e63d27e2", "logo": ""} | not captured | DATA {"allowImpersonation": true, "displayName": "My Workspace", "id": "225e7928-607e-438c-b6c2-950a7b675206", "logo": ""} |
| `checkUserExists` | DATA {"exists": false} | DATA {"exists": false} | DATA {"exists": false} |
| `checkWorkspaceInviteHashIsValid` | DATA {"isValid": false} | DATA {"isValid": null} | DATA {"isValid": false} |
| `checkWorkspaceInviteHashIsValid empty hash` | ERR BAD_USER_INPUT/None "inviteHash must be longer than or equal to 10 characters, inviteHash should not be empty" fr="An error occurred." | not captured | ERR BAD_USER_INPUT/None "inviteHash must be longer than or equal to 10 characters, inviteHash should not be empty" fr="An error occurred." |
| `checkWorkspaceInviteHashIsValid short hash` | ERR BAD_USER_INPUT/None "inviteHash must be longer than or equal to 10 characters" fr="An error occurred." | not captured | ERR BAD_USER_INPUT/None "inviteHash must be longer than or equal to 10 characters" fr="An error occurred." |
| `checkWorkspaceInviteHashIsValid without the argument` | ERR GRAPHQL_VALIDATION_FAILED/None "Field "checkWorkspaceInviteHashIsValid" argument "inviteHash" of type "String!" is required, but it was not provided." fr=null | not captured | ERR GRAPHQL_VALIDATION_FAILED/None "Field "checkWorkspaceInviteHashIsValid" argument "inviteHash" of type "String!" is required, but it was not provided." fr=null |
| `emailPasswordResetLink` | DATA {"__typename": "EmailPasswordResetLink"} | DATA {"__typename": "EmailPasswordResetLink"} | DATA {"__typename": "EmailPasswordResetLink"} |
| `findWorkspaceFromInviteHash` | ERR BAD_USER_INPUT/INVALID_INPUT "Workspace does not exist" fr="Workspace does not exist." | DATA {"id": null} | ERR BAD_USER_INPUT/INVALID_INPUT "Workspace does not exist" fr="Workspace does not exist." |
| `findWorkspaceFromInviteHash empty hash` | ERR BAD_USER_INPUT/None "inviteHash must be longer than or equal to 10 characters, inviteHash should not be empty" fr="An error occurred." | not captured | ERR BAD_USER_INPUT/None "inviteHash must be longer than or equal to 10 characters, inviteHash should not be empty" fr="An error occurred." |
| `findWorkspaceFromInviteHash short hash` | ERR BAD_USER_INPUT/None "inviteHash must be longer than or equal to 10 characters" fr="An error occurred." | DATA {"id": null} | ERR BAD_USER_INPUT/None "inviteHash must be longer than or equal to 10 characters" fr="An error occurred." |
| `findWorkspaceFromInviteHash without the argument` | ERR GRAPHQL_VALIDATION_FAILED/None "Field "findWorkspaceFromInviteHash" argument "inviteHash" of type "String!" is required, but it was not provided." fr=null | not captured | ERR GRAPHQL_VALIDATION_FAILED/None "Field "findWorkspaceFromInviteHash" argument "inviteHash" of type "String!" is required, but it was not provided." fr=null |
| `getAuthTokensFromLoginToken` | ERR UNAUTHENTICATED/UNAUTHENTICATED "Token invalid." fr="You must be authenticated to perform this action." | ERR UNAUTHENTICATED/UNAUTHENTICATED "Token invalid." fr={"id": "z+7x/s", "message": "You must be authenticated to perform this action."} | ERR UNAUTHENTICATED/UNAUTHENTICATED "Token invalid." fr="You must be authenticated to perform this action." |
| `getAuthTokensFromOTP` | ERR UNAUTHENTICATED/UNAUTHENTICATED "Token invalid." fr="You must be authenticated to perform this action." | DATA {"__typename": "AuthTokens"} | DATA {"__typename": "AuthTokens"} |
| `getAuthTokensFromSSOExchangeToken` | ERR BAD_USER_INPUT/INVALID_INPUT "Invalid SSO exchange token" fr="Authentication failed, please sign in again." | DATA {"__typename": "AuthTokens"} | DATA {"__typename": "AuthTokens"} |
| `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | ERR UNAUTHENTICATED/UNAUTHENTICATED "Token invalid." fr="You must be authenticated to perform this action." | DATA {"__typename": "TwoFactorAuthenticationRecoveryCodeRedemption"} | DATA {"__typename": "TwoFactorAuthenticationRecoveryCodeRedemption"} |
| `getAuthorizationUrlForSSO` | ERR NOT_FOUND/IDENTITY_PROVIDER_NOT_FOUND "Identity Provider not found" fr="Identity provider not found." | DATA {"__typename": "GetAuthorizationUrlForSSO"} | DATA {"__typename": "GetAuthorizationUrlForSSO"} |
| `getLoginTokenFromCredentials` | ERR UNAUTHENTICATED/USER_NOT_FOUND "User not found" fr="User not found." | ERR UNAUTHENTICATED/WORKSPACE_NOT_FOUND "Workspace not found" fr=null | ERR UNAUTHENTICATED/WORKSPACE_NOT_FOUND "Workspace not found" fr=null |
| `renewToken` | ERR UNAUTHENTICATED/UNAUTHENTICATED "Token invalid." fr="You must be authenticated to perform this action." | DATA {"__typename": "AuthTokens"} | DATA {"__typename": "AuthTokens"} |
| `signIn` | ERR UNAUTHENTICATED/USER_NOT_FOUND "User not found" fr="User not found." | ERR UNAUTHENTICATED/USER_NOT_FOUND "User not found" fr=null | ERR UNAUTHENTICATED/USER_NOT_FOUND "User not found" fr="User not found." |
| `signOut` | DATA {"signOut": true} | DATA {"signOut": false} | DATA {"signOut": true} |
| `signUp` | ERR FORBIDDEN/SIGNUP_DISABLED "New workspace setup is disabled" fr="New workspace setup is disabled" | DATA {"__typename": "AvailableWorkspacesAndAccessTokens"} | DATA {"__typename": "AvailableWorkspacesAndAccessTokens"} |
| `signUpInWorkspace` | ERR FORBIDDEN/SIGNUP_DISABLED "New workspace setup is disabled" fr="New workspace setup is disabled" | DATA {"__typename": "SignUp"} | DATA {"__typename": "SignUp"} |
| `updatePasswordViaResetToken` | ERR FORBIDDEN/FORBIDDEN_EXCEPTION "Token is invalid" fr="You do not have permission to perform this action." | DATA {"__typename": "InvalidatePassword"} | DATA {"__typename": "InvalidatePassword"} |
| `validatePasswordResetToken` | ERR FORBIDDEN/FORBIDDEN_EXCEPTION "Token is invalid" fr="You do not have permission to perform this action." | DATA {"email": null, "hasPassword": null, "id": null} | DATA {"email": null, "hasPassword": null, "id": null} |
| `verifyEmailAndGetLoginToken` | ERR FORBIDDEN/INVALID_TOKEN "Invalid email verification token" fr="There is an issue with your token. Please try again." | DATA {"__typename": "VerifyEmailAndGetLoginToken"} | DATA {"__typename": "VerifyEmailAndGetLoginToken"} |
| `verifyEmailAndGetWorkspaceAgnosticToken` | ERR FORBIDDEN/INVALID_TOKEN "Invalid email verification token" fr="There is an issue with your token. Please try again." | DATA {"__typename": "AvailableWorkspacesAndAccessTokens"} | DATA {"__typename": "AvailableWorkspacesAndAccessTokens"} |

Matched cases under the probe's own comparator: 5 of 26 before the lane's handlers → 17 of 32
after the slice (`public-roots-final`) → **21 of 34 after the empty-hash join fix**
(`public-roots-postfix`; the two added `without the argument` rows match on message and code, and
the reference's top-level `locations` on those rows is the one residual, filed below). Under the
strict full-row field compare the remaining 13 DIFF rows are exactly the resolver-logic groups in
the "Still open" table.

## What this lane changed

1. `checkWorkspaceInviteHashIsValid` — real (`handlers.rs:1841`): the shared argument gate
   (`handlers.rs:1814`) plus `SELECT EXISTS(... "inviteHash" = $1 AND "deletedAt" IS NULL)`.
2. `findWorkspaceFromInviteHash` — real (`handlers.rs:1862`): reads
   `id, "displayName", "logoFileId", "allowImpersonation"`, signs `logo` with the
   `FileUrlSigner` idiom, and answers the reference's
   `FORBIDDEN/INVALID_INPUT "Workspace does not exist."` envelope on a miss.
3. `signOut` — real (`handlers.rs:1906`): calls `auth::session::sign_out(state, None, refresh)`
   and answers `true`, which is what upstream's try/finally path returns even with nothing to
   revoke.
4. Argument gate for both invite roots: `< 10` chars and empty (`MIN_INVITE_HASH_LENGTH`,
   `handlers.rs:1391`, gate at `handlers.rs:1824`) reproduce `BAD_USER_INPUT` with
   class-validator's exact wording and no `subCode`; an EMPTY value publishes BOTH failures
   joined (`... 10 characters, inviteHash should not be empty`, the fix in `83f93e21`) while a
   non-empty short value publishes only the length message — exactly the reference's split.
5. The metadata plane renders the i18n message descriptor instead of publishing it:
   `auth_graphql_error` (`handlers.rs:1605`) flattens the `{id, message}` object that
   `metadata/api.rs:93-96` puts in `userFriendlyMessage`, and
   `auth_friendly_message` (`handlers.rs:1568`) supplies the per-code string from upstream
   `auth.exception.ts:44-100` when the mapping produced none. Nine public-path call sites that
   used `GraphQlError::from_auth_error` directly now go through `auth_graphql_error`
   (`sign_in`, `check_user_exists`, `public_workspace_data`, `get_login_token_from_credentials`
   and the three new handlers). The core plane keeps the object — that is what the reference
   publishes there, so `query/entry/graphql.rs` is untouched.

## Still open (reported as open-with-reason)

The remaining diffs are not framing bugs; each needs resolver logic the `/metadata` plane does
not have yet.

| roots | why a stub cannot be made correct | what is needed |
| --- | --- | --- |
| `renewToken`, `getAuthTokensFromOTP`, `getAuthTokensFromTwoFactorAuthenticationRecoveryCode`, `getAuthTokensFromSSOExchangeToken` | upstream's first statement is `loginTokenService.verifyLoginToken` / `renewTokenService.generateTokensFromRefreshToken` / `ssoExchangeTokenService.validateAndConsumeSsoExchangeTokenOrThrow`; the answer is a token pair derived from that verification | mount the existing token services on the public path |
| `validatePasswordResetToken`, `updatePasswordViaResetToken`, `emailPasswordResetLink` | the logic **is already ported** but only mounted on the REST plane: `auth/account_tokens.rs:949` (validate), `:982` (update), `:859` (email link, routed at `:64`), with `find_live_password_reset_token` `:929` and `invalid_password_reset_token_error` `:945` = `AuthError::forbidden("Token is invalid")`, which is exactly the reference's `FORBIDDEN/FORBIDDEN_EXCEPTION "Token is invalid"` | make those helpers reachable (`hash_token` `account_tokens.rs:101` and the two `fn`s are private) and call them from `dispatch_public` |
| `signUp`, `signUpInWorkspace` | the reference answers `FORBIDDEN/SIGNUP_DISABLED "New workspace setup is disabled"` because that deployment has sign-up off — the friendly is a throw-site override, not the table's `"Sign up is disabled."` | a config-derived answer; only pinnable for the tested config |
| `getAuthorizationUrlForSSO`, `verifyEmailAndGetLoginToken`, `verifyEmailAndGetWorkspaceAgnosticToken` | each runs a provider/email verification first | same as the token group |
| `getLoginTokenFromCredentials` origin fallback | the port answers `WORKSPACE_NOT_FOUND` where the reference answers `USER_NOT_FOUND` for the same document: upstream resolves the workspace with `getWorkspaceByOriginOrDefaultWorkspace(origin)` (`auth.resolver.ts:292-294`) so an unknown `*.localhost` origin still lands on the default workspace and reaches the credential check, and the port has no such fallback | decide whether that resolution is ported (the parked lane recorded the same row at `md-error-lane/PUBLIC-ROOTS.md:48`) |
| `emailPasswordResetLink` side effect | the stub's `{"__typename":"EmailPasswordResetLink"}` matches this probe only because the document selects no payload field; the reference sends a reset email | real service (row above) |
| `signOut` session cookie | `metadata/api.rs:351` calls `dispatch_public` without the request parts, so no `Authorization`/cookie reaches the handler; the port revokes nothing | plumb the request headers into `dispatch_public` |
| `locations` on `/metadata` validation errors | both `without the argument` rows answer the same message and `GRAPHQL_VALIDATION_FAILED`, but the reference adds a top-level `locations` array and the port does not (`missing-arg-two-sided.txt`); the error-contract lane added `locations` to the core plane only | port `locations` for the metadata plane's argument-validation errors |
| the probe's `locations`/header fields | the probe comparator (and `render-capture.py`'s `same`) does not compare `locations` or HTTP-level fields, so a matched row there is not byte-identity | judged separately; recorded here so nobody reads "same" as byte-identical |
| `from_auth_error` in `metadata/api.rs:76-105` | not this lane's file: its arm list has no `SIGNUP_DISABLED` case, so a sign-up rejection would serialise as `INTERNAL_SERVER_ERROR`, while upstream's status table (`auth.exception.ts:104-125`) gives it 403 → `FORBIDDEN` | handoff row |

## Non-vacuity

`bash rust/parity/meta-converge/flip-227-auth-roots.sh` removes one production arm at a time, runs
the test that is supposed to notice, restores the file from the pre-run backup, and runs the test
again; the failing assertion is logged next to each rc (`/tmp/mc-flip-227.log`, run completed
09:03:36Z, `RESTORED_DIFF_LINES=0`, final all-green leg 5 passed, `FINAL_GREEN_RC=0`):

| flip | production arm removed | red | the assertion it named |
| --- | --- | --- | --- |
| f1-invite-hash-length-gate | the whole `MIN_INVITE_HASH_LENGTH` gate (`handlers.rs:1824`) | `FLIP_RED_RC=101` | `handlers.rs:6536` short-hash message `left: "Workspace does not exist"` |
| f2-check-invite-hash-arm | the `CHECK_WORKSPACE_INVITE_HASH_IS_VALID_FIELD` dispatch arm | `FLIP_RED_RC=101` | `handlers.rs:6479` `left: Null right: Bool(false)` — "the reference answers a decided boolean for a hash with no workspace" |
| f3-find-workspace-arm | the `FIND_WORKSPACE_FROM_INVITE_HASH_FIELD` dispatch arm | `FLIP_RED_RC=101` | `handlers.rs:6506` stub-null node vs the fixture workspace's real fields |
| f4-sign-out-arm | the `SIGN_OUT_FIELD` dispatch arm | `FLIP_RED_RC=101` | `handlers.rs:6606` `left: Bool(false) right: Bool(true)` — the upstream try/finally constant |
| f5-friendly-renderer | the `auth_graphql_error` renderer body | `FLIP_RED_RC=101` | `handlers.rs:6630` `left: Null right: "User not found."` — "the metadata plane renders the message descriptor rather than publishing the object" |
| f6-empty-hash-message-join | the empty-value join arm inside the gate | `FLIP_RED_RC=101` | `handlers.rs:6568` `left: "…10 characters" right: "…10 characters, inviteHash should not be empty"` |

Every flip's green leg and the final leg report rc 0, and the file restores byte-identical, so
each red is caused by the removed arm and nothing else.

## Verdict

**#227 is open-with-reason, with three roots real and every framing row the plane owns closed.**
The salvaged slice is compiled, formatted and clippy-clean; `checkWorkspaceInviteHashIsValid`,
`findWorkspaceFromInviteHash` and `signOut` are answered by real logic with two-sided captures and
six non-vacuity flips (f1–f6, all red 101 naming their assertion, all green 0); the empty
`inviteHash` join closes the last gate-level divergence the probes can reach; the
friendly-message renderer closes the `userFriendlyMessage` rows across the public handlers.

Probe score: 5/26 → 17/32 → 21/34 (`public-roots-two-sided` → `-final` → `-postfix`). The 13
remaining DIFF rows are exactly the resolver-logic groups above — 12 distinct roots behind the
return-type-only stub (token verification, the already-ported-but-private password-reset helpers,
config-gated sign-up, SSO/email verification) plus `emailPasswordResetLink`'s unprovable side
effect, none of which a stub can make correct. `emailPasswordResetLink` stays matched under this
probe only because its document selects no payload field.
