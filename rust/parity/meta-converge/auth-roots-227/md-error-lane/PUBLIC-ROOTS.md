# Anonymous auth roots on `/metadata` (task #227), measured 2026-12-03

Lane `feature/md-error-envelope`, base main `cc3329bd`. Port-side captures run against the lane
build on the port below; the reference half is `:3001` and was only ever sent read-shaped probes
with dead identifiers.

## Commands that produced this file

| what | command | output |
| --- | --- | --- |
| upstream guard census | `python3 rust/parity/auth-transport/parse-public.py` | `rust/parity/auth-transport/_upstream-public.txt` — `PUBLIC_COUNT 19` in `twenty-v2.61.0` and in `twenty-2610`, same 19 names, `NON_PUBLIC_METHODS_WITH_OTHER_GUARDS` empty |
| upstream signature/decorator dump | see `_upstream-auth-roots.txt` header | `rust/parity/auth-transport/_upstream-auth-roots.txt` |
| two-sided anonymous capture | `python3 rust/parity/auth-transport/probe-roots.py both` | `public-roots.txt`, `public-roots-reference.json`, `public-roots-port-before.json` |
| port half only | `python3 rust/parity/auth-transport/probe-roots.py port <port> after` | `public-roots-port-after.txt`, `public-roots-port-after.json` |
| agreement tally | `python3 rust/parity/auth-transport/compare-roots.py <port-capture.json>` | the totals quoted in the Agreement section below |

Reference rows are quoted from `public-roots-reference.json` (`payload.errors[0]` / `payload.data`),
not from the truncated summary in `public-roots.txt`.

## The guard split upstream

Upstream `auth.resolver.ts` puts 19 roots behind `PublicEndpointGuard` (all also behind
`NoPermissionGuard`, 11 additionally behind `CaptchaGuard`). Two sibling roots in the same resolver
are behind `AccessPolicyGuard(WORKSPACE_CREATION_ACCESS_POLICY)` instead —
`checkWorkspaceSubdomainAvailability` (`twenty-v2.61.0/.../auth.resolver.ts:724`) and
`getWorkspaceCreationDefaults` (`:732`). The reference agrees: both answered
`Missing authentication token` anonymously, the same envelope the port already produces, which is
why those two are **not** in the widened allowlist (`CONTROL` probes in `public-roots.txt`).

## Per-root contract

`before` = main's build served on `:3000` (`/tmp/nudge-target-envelope/debug/nudge-server`, pid
21317) at capture time. `after` = this lane's build. `stub default` means
`service::STUB_ROOTS`' declared `return_type` answered through
`handlers::anonymous_stub_answer` (`metadata/api/handlers.rs:1408`).

| root | upstream kind / line | reference anonymous answer | port before | port after |
| --- | --- | --- | --- | --- |
| checkUserExists | Query `:232` | `{"checkUserExists":{"exists":false}}` | same | same |
| checkWorkspaceInviteHashIsValid | Query `:254` | `{"checkWorkspaceInviteHashIsValid":{"isValid":false}}` | `Missing authentication token` | DATA `{"checkWorkspaceInviteHashIsValid": {"isValid": null}}` |
| emailPasswordResetLink | Mutation `:1311` | `{"emailPasswordResetLink":{"__typename":"EmailPasswordResetLink"}}` | `Missing authentication token` | DATA `{"emailPasswordResetLink": {"__typename": "EmailPasswordResetLink"}}` |
| findWorkspaceFromInviteHash | Query `:264` | `Workspace does not exist` / `BAD_USER_INPUT`+`INVALID_INPUT`+`userFriendlyMessage:"Workspace does not exist."`; short hash → `inviteHash must be longer than or equal to 10 characters` / `BAD_USER_INPUT`+`userFriendlyMessage:"An error occurred."` (no `subCode`) | `Missing authentication token` for both payloads | DATA `{"findWorkspaceFromInviteHash": {"id": null}}` |
| getAuthTokensFromLoginToken | Mutation `:897` | `Token invalid.` / `UNAUTHENTICATED`+`UNAUTHENTICATED`+`You must be authenticated to perform this action.` | `Token invalid.` with the same codes but `userFriendlyMessage` as the descriptor object `{"id":"z+7x/s","message":"You must be authenticated…"}` | same as before |
| getAuthTokensFromOTP | Mutation `:484` | `Token invalid.` / `UNAUTHENTICATED`+`UNAUTHENTICATED`+`You must be authenticated…` | `Missing authentication token` | DATA `{"getAuthTokensFromOTP": {"__typename": "AuthTokens"}}` |
| getAuthTokensFromSSOExchangeToken | Mutation `:967` | `Invalid SSO exchange token` / `BAD_USER_INPUT`+`INVALID_INPUT`+`Authentication failed, please sign in again.` | `Missing authentication token` | DATA `{"getAuthTokensFromSSOExchangeToken": {"__typename": "AuthTokens"}}` |
| getAuthTokensFromTwoFactorAuthenticationRecoveryCode | Mutation `:531` | `Token invalid.` / `UNAUTHENTICATED`+`UNAUTHENTICATED`+`You must be authenticated…` | `Missing authentication token` | DATA `{"getAuthTokensFromTwoFactorAuthenticationRecoveryCode": {"__typename": "TwoFactorAuthenticationRecoveryCodeRedemption"}}` |
| getAuthorizationUrlForSSO | Mutation `:243` | `Identity Provider not found` / `NOT_FOUND`+`IDENTITY_PROVIDER_NOT_FOUND`+`Identity provider not found.` | `Missing authentication token` | DATA `{"getAuthorizationUrlForSSO": {"__typename": "GetAuthorizationUrlForSSO"}}` |
| getLoginTokenFromCredentials | Mutation `:288` | `User not found` / `UNAUTHENTICATED`+`USER_NOT_FOUND`+`User not found.` | `Workspace not found` / `UNAUTHENTICATED`+`WORKSPACE_NOT_FOUND`, no `userFriendlyMessage` — the port resolves the workspace from the probe origin before it reaches the credential check | same as before |
| renewToken | Mutation `:1203` | `Token invalid.` / `UNAUTHENTICATED`+`UNAUTHENTICATED`+`You must be authenticated…` | `Missing authentication token` | DATA `{"renewToken": {"__typename": "AuthTokens"}}` |
| signIn | Mutation `:325` | `User not found` / `UNAUTHENTICATED`+`USER_NOT_FOUND`+`User not found.` | same message, ext `code,subCode` | same |
| signOut | Mutation `:1223` | `{"signOut":true}` | `Missing authentication token` | DATA `{"signOut": false}` |
| signUp | Mutation `:587` | `New workspace setup is disabled` / `FORBIDDEN`+`SIGNUP_DISABLED`+`New workspace setup is disabled` | `Missing authentication token` | DATA `{"signUp": {"__typename": "AvailableWorkspacesAndAccessTokens"}}` |
| signUpInWorkspace | Mutation `:652` | `New workspace setup is disabled` / `FORBIDDEN`+`SIGNUP_DISABLED`+`New workspace setup is disabled` | `Missing authentication token` | DATA `{"signUpInWorkspace": {"__typename": "SignUp"}}` |
| updatePasswordViaResetToken | Mutation `:1340` | `Token is invalid` / `FORBIDDEN`+`FORBIDDEN_EXCEPTION`+`You do not have permission to perform this action.` | `Missing authentication token` | DATA `{"updatePasswordViaResetToken": {"__typename": "InvalidatePassword"}}` |
| validatePasswordResetToken | Query `:1356` | `Token is invalid` / `FORBIDDEN`+`FORBIDDEN_EXCEPTION`+`You do not have permission to perform this action.` | `Missing authentication token` | DATA `{"validatePasswordResetToken": {"email": null, "hasPassword": null, "id": null}}` |
| verifyEmailAndGetLoginToken | Mutation `:373` | `Invalid email verification token` / `FORBIDDEN`+`INVALID_TOKEN`+`There is an issue with your token. Please try again.` | `Missing authentication token` | DATA `{"verifyEmailAndGetLoginToken": {"__typename": "VerifyEmailAndGetLoginToken"}}` |
| verifyEmailAndGetWorkspaceAgnosticToken | Mutation `:420` | `Invalid email verification token` / `FORBIDDEN`+`INVALID_TOKEN`+`There is an issue with your token. Please try again.` | `Missing authentication token` | DATA `{"verifyEmailAndGetWorkspaceAgnosticToken": {"__typename": "AvailableWorkspacesAndAccessTokens"}}` |

The two sides also agree on operation kinds without any adjustment here. Upstream's `@Query` subset
of the 19 is exactly `checkUserExists`, `checkWorkspaceInviteHashIsValid`,
`findWorkspaceFromInviteHash`, `validatePasswordResetToken`; the remaining 15 are `@Mutation`
(per-root `@Query`/`@Mutation` decorators and upstream line numbers are in
`_upstream-auth-roots.txt`). `operation_kind::root_kind` (`metadata/api/operation_kind.rs:157`)
resolves the same 4/15 split for the port: `checkUserExists` comes from `ROOT_KINDS`
(`operation_kind.rs:7`, Query) and `signIn` from `operation_kind.rs:104` (Mutation), the other 17
take their kind from their `STUB_ROOTS` entry. Pinned by
`the_anonymous_metadata_roots_are_the_upstream_public_endpoint_guard_set`
(`metadata/api/handlers.rs:5164`), which compares the allowlist against the measured name set and
each name's `root_kind` against the upstream keyword.

## Agreement totals

`python3 rust/parity/auth-transport/compare-roots.py <port-capture.json>` prints a per-root verdict
plus the totals; it compares message, `code`, `subCode` and `userFriendlyMessage` as serialized JSON.

| capture | identical | still credential-gated | divergent |
| --- | --- | --- | --- |
| `public-roots-port-before.json` (main's build on `:3000`) | 3 | 16 | 3 |
| `public-roots-port-after.json` (this lane's build on `:3112`, pid printed by the boot command) | 4 | 0 | 18 |

The four `after` identical rows are the two `CONTROL` probes (so the `AccessPolicyGuard` split survived
the widening), `checkUserExists`, and `emailPasswordResetLink` — the last one closes because the
declared `STUB_ROOTS` return type for that root projects to exactly the reference's
anti-fingerprinting object `{"emailPasswordResetLink":{"__typename":"EmailPasswordResetLink"}}`.

The three `before` divergences are the roots that were already anonymous:
`getAuthTokensFromLoginToken` (descriptor object vs resolved string), `signIn` and
`getLoginTokenFromCredentials` (no `userFriendlyMessage`, the latter also answering
`WORKSPACE_NOT_FOUND` from the probe origin). None of them is produced by the widening.

The 18 `after` divergences are those same three plus the fifteen roots whose reference answer comes
from a real resolver; each now projects a stub default (`{"__typename": …}`, `{"isValid": null}`,
`{"id": null}`, `{"signOut": false}`) instead of the reference's error envelope. They are listed
root-by-root in the per-root table above and tracked in the open-rows section below.

## What the widening does and does not change

`handlers::is_public_metadata_root_field` (`metadata/api/handlers.rs:1403`) now accepts the 19
upstream names plus the two metadata-plane public roots it already had
(`getPublicWorkspaceDataByDomain`, `trackAnalytics`). `dispatch_public`
(`metadata/api/handlers.rs:1413`) answers a newly allowed root through the same
`service::STUB_ROOTS` default the authenticated path already gives it
(`handlers.rs:266` → `stub_root`), so no anonymous request can reach the
`Cannot query field "x" on type.` fallback for a root upstream serves publicly.

This is a guard-parity change only. Before, an anonymous caller got
`Missing authentication token` on those roots — an answer the reference never produces. After, the
caller gets the same canned node the port already gives an authenticated caller for the same root.
The credential difference is gone; the resolver difference is now visible as a body-shape
difference (stub object versus the reference's specific error code), which is what the open rows
below track. If the batch prefers no visible stub body at all, the alternative is landing the
resolvers first (#154/#196) and widening the allowlist in the same commit; that ordering decision
belongs to the merge owner, not to this file.

The gate order in the router is untouched, and that is the part task #227 asks to keep:
`api.rs:272` operation-kind gate → `api.rs:308` `selection::validate` → `api.rs:349` public
dispatch → `api.rs:354` credential rejection. Pinned by
`an_anonymous_auth_root_meets_the_operation_and_argument_gates_before_dispatch`
(`metadata/api.rs:1219`), which asserts the reference's own validation strings for
`validatePasswordResetToken(token:)`, an incomplete `signUp`, and
`checkWorkspaceInviteHashIsValid(bogus:)` all still win over the now-public dispatch.

## Rows that stay open, with the work they wait on

Seventeen of the 19 roots are `STUB_ROOTS` entries (`metadata/api/service.rs:11649` onward), so
un-gating them replaces an auth error with a canned default; it does not reproduce the reference
answer. Each row below closes with the resolver work tracked as #154/#196, not with this change:

| root | STUB_ROOTS line | reference answer the implementation must reach |
| --- | --- | --- |
| checkWorkspaceInviteHashIsValid | `service.rs:11801` | `{"isValid":<lookup on core.workspace."inviteHash">}` |
| findWorkspaceFromInviteHash | `service.rs:11936` | min-length check first (`inviteHash must be longer than or equal to 10 characters`, no `subCode`), then `Workspace does not exist` + `INVALID_INPUT` |
| validatePasswordResetToken | `service.rs:12211` | `Token is invalid` + `FORBIDDEN_EXCEPTION` |
| getAuthorizationUrlForSSO | `service.rs:12736` | `Identity Provider not found` + `IDENTITY_PROVIDER_NOT_FOUND` |
| renewToken | `service.rs:12841` | `Token invalid.` + `UNAUTHENTICATED` |
| signOut | `service.rs:13016` | `{"signOut":true}` |
| signUp | `service.rs:13021` | `New workspace setup is disabled` + `SIGNUP_DISABLED` |
| signUpInWorkspace | `service.rs:13031` | `New workspace setup is disabled` + `SIGNUP_DISABLED` |
| emailPasswordResetLink | `service.rs:12651` | anti-fingerprinting success object |
| getAuthTokensFromOTP | `service.rs:12721` | `Token invalid.` + `UNAUTHENTICATED` |
| getAuthTokensFromSSOExchangeToken | `service.rs:12726` | `Invalid SSO exchange token` + `INVALID_INPUT` |
| getAuthTokensFromTwoFactorAuthenticationRecoveryCode | `service.rs:12731` | `Token invalid.` + `UNAUTHENTICATED` |
| getLoginTokenFromCredentials | `service.rs:12741` | has a real resolver (`handlers.rs:1786`) that answers `Workspace not found`/`WORKSPACE_NOT_FOUND` for the probe origin before the credential check, so it neither reaches the reference's `User not found` nor carries `userFriendlyMessage` |
| updatePasswordViaResetToken | `service.rs:13251` | `Token is invalid` + `FORBIDDEN_EXCEPTION` |
| verifyEmailAndGetLoginToken | `service.rs:13351` | `Invalid email verification token` + `INVALID_TOKEN` |
| verifyEmailAndGetWorkspaceAgnosticToken | `service.rs:13356` | `Invalid email verification token` + `INVALID_TOKEN` |
| getAuthTokensFromLoginToken | `service.rs:12716` | has a real resolver (`handlers.rs:1707`); message and both codes already match, `userFriendlyMessage` serializes as the descriptor object instead of the reference's resolved string |

Two implemented auth resolvers on this plane (`signIn` `handlers.rs:1577`,
`getLoginTokenFromCredentials` `handlers.rs:1786`) answer `User not found` with extensions
`code,subCode` while the reference carries `code,subCode,userFriendlyMessage`
(`User not found.`). That is an envelope gap on the *implemented* half, independent of the
allowlist, and it reproduces on an authenticated request too — it is recorded here rather than
changed here because the friendly-message descriptor lives in `auth/` (`auth/error.rs`), outside
this lane's files.

## Verification legs

All cargo legs run from the Cargo root `rust/` with `CARGO_TARGET_DIR=/tmp/nudge-target-md-error`.

| leg | command | measured output |
| --- | --- | --- |
| unit | `cargo test -j 2 -p nudge-server --lib -- metadata::api` with `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15` | `test result: ok. 327 passed; 0 failed; 0 ignored; 0 measured; 2048 filtered out` and `TEST_RC=0` (`/tmp/mderr-test2.log`) |
| format | `cargo fmt --all` then `cargo fmt --all --check` | `FMT_WRITE_RC=0`, `FMT_RC=0` (`/tmp/mderr-fmt.log`) |
| binary | `cargo build -j 2 -p nudge-server --bins` | `BUILD_RC=0` (`/tmp/mderr-test2.log`) |

The same unit leg run **without** the Redis env reported `TEST_RC=101` with exactly one red, an
environment failure rather than a regression:
`metadata::api::events::tests::redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation`
panicked with `test-workspace.sh configures metadata token Redis: NotPresent`
(`metadata/api/events.rs:825`); the four tests below were `ok` in that run too.

Tests pinning this task, all in `metadata::api`:
`handlers::tests::the_anonymous_metadata_roots_are_the_upstream_public_endpoint_guard_set`
(`handlers.rs:5164`), `handlers::tests::an_anonymous_auth_root_without_a_resolver_answers_its_declared_stub_default`
(`handlers.rs:5216`), `tests::an_anonymous_auth_root_meets_the_operation_and_argument_gates_before_dispatch`
(`api.rs:1219`), and the pre-existing
`handlers::tests::the_public_workspace_and_sign_in_roots_are_the_unauthenticated_ones`
(`handlers.rs:5153`), which was left untouched.

Port half of the capture:

```
bash rust/parity/meta-converge/run-port-server.sh /tmp/nudge-target-md-error 3112 /tmp/mderr-server.log
PID=32817 PORT=3112 LOG=/tmp/mderr-server.log
python3 rust/parity/auth-transport/probe-roots.py port 3112 after
/bin/kill 32817
```

`/tmp/mderr-server.log` ends with `nudge server listening port=3112`, and the reference half was
re-read from the existing `public-roots-reference.json` only — the reference was not probed again.

## Handoffs created by this change

- The `userFriendlyMessage` transport belongs to the error-transport lane. The three already-public
  roots show three different states on the port: the authentication-guard path emits the descriptor
  object `{"id":"z+7x/s","message":…}` (pinned by
  `a_rejected_bearer_token_keeps_the_descriptor_shaped_friendly_message`, `metadata/api.rs:1156`),
  `signIn` (`handlers.rs:1577`) and `getLoginTokenFromCredentials` (`handlers.rs:1786`) emit the key
  not at all, and the reference emits a resolved string in all three places. Whichever direction the
  contract should take is decided in `auth/error.rs`, outside this lane.
- `rust/parity/core-workflows/stub-roots-2026-12-03.md:51-58` cites this mechanism with pre-widening
  line numbers (`dispatch_public` `:1393`, its routing `:1399`, `public_workspace_data` `:1461`, the
  `__typename` discriminator `:1508`). Measured on this branch those are now `:1413`, `:1419`,
  `:1483` and `:1530`; the core-workflows lane owns that document, so it is recorded here instead of
  edited.

## Same-rule follow-ups this lane did not take

- `rust/FEATURE-PARITY.md:3975-3978` (row 2) calls
  `checkWorkspaceSubdomainAvailability` and `getWorkspaceCreationDefaults` two of "those roots",
  i.e. part of the public set. Upstream gates both with
  `AccessPolicyGuard(WORKSPACE_CREATION_ACCESS_POLICY)`
  (`auth.resolver.ts:724` and `:732`), the reference confirms the gate anonymously, and the
  `public-roots-port-after.json` capture shows the port still answering them with
  `Missing authentication token` — so they are outside the 19 and row 1 records the correction
  rather than row 2 being rewritten here.
