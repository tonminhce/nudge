# Arming the auth carriers in the authenticated metadata dispatcher

Lane `feature/meta-converge-2`, 2026-12-05. Owner of `metadata/api/**`.

## What is actually missing

The 19 roots listed in `rust/parity/batch-aw/auth-me-309/carrier-map-v2.txt` are all **declared**
(`STUB_ROOTS` in `metadata/api/service.rs`, first row `agentChatChannelRoles`, last `onEventSubscription`)
and all **arg-specified** (`ARG_SPECS` in `metadata/api/selection.rs`, which agrees with the
reference's own argument names, types and requiredness for all 19). What is missing is an arm in
`dispatch(ctx)` (`metadata/api/handlers.rs`), so every one of them reaches the fallthrough

```rust
name if super::service::stub_root(name).is_some() => stub_root(ctx).await,
```

and answers the stub value instead of doing the work.

Two arm censuses were measured on this tip, because the numbers quoted in the lane briefs come from
parsers that stop early on this file:

| what | count | how |
| --- | --- | --- |
| STUB_ROOTS entries | 341 | `StubRoot {` tokens inside the `pub const STUB_ROOTS: &[StubRoot] = &[` block, `service.rs:13174`; 341 unique names, 0 const-named, 114 Query + 222 Mutation + 5 other |
| `name: "..."` literals in the whole file | 367 | the 26 outside the block are test fixtures (`transpile_create_object`, `normalize_create_action_entities`) |
| dispatch arms at indent 8 | 126 (66 guarded) covering 135 distinct name literals | line scan from `match operation_name {` to the closing `};` |

The same 341 / identical name set is on `origin/main` and on the auth lane's tip `12f724b7`, so a
count of 357 comes from a boundary the parser chose, not from a tree difference.

Arming keeps the row: `roots_of_kind()` unions `ROOT_KINDS` with `STUB_ROOTS` names
(`metadata/api/operation_kind.rs`), so deleting a declaration would file new op-missing and
type-missing rows while changing no answer.

## Protocol per root

1. `capture-reference-shapes.py` → `legs-reference-shapes.txt`: the reference's args, return type and
   return-type field shape, from live `__schema` introspection (the port's `return_type` in
   `STUB_ROOTS` agrees with it for all 19).
2. `capture-reference-answers.py` → `legs-reference-answers.txt`: the reference's actual answer to the
   documented call, bearer in both `Authorization` and the `token` cookie, body limited to
   `query`/`variables`. Every mutation argument is invalid by construction and the row census is
   captured before and after (`2435` unchanged in all three runs).
3. One arm in `dispatch(ctx)`, guarded `if !ctx.is_query` for mutations, delegating to the
   `crate::auth::*` code the REST route already uses, so the metadata answer and the REST answer
   cannot drift.
4. One db pin per root: the port-side answer for the reference's own call, plus an independent
   counter (a row census, or the reference's exact error identity for the refusal leg). The stub
   cannot produce either, so the pin is non-vacuous by construction.
5. Flip = delete the arm, leaving the declaration. The root must return to answering the stub value.

## Queue, ordered by the auth lane's `ci_legs`

| ci_legs | root | reference answer to the probe | arm delegates to |
| --- | --- | --- | --- |
| 1 | `deleteTwoFactorAuthenticationMethod` | `BAD_USER_INPUT`/`INVALID_INPUT` "Two-factor authentication method not found" | `auth::two_factor::delete_method` |
| 1 | `revokeApiKey` | `{"data":{"revokeApiKey":null}}` for an id with no row | `auth::api_keys::revoke_api_key` |
| 1 | `generateApiKeyToken` | `INTERNAL_SERVER_ERROR` "API Key with id \<uuid\> not found", friendly "API key not found." | `auth::api_keys::generate_api_key_token` |
| 1 | `generateTwoFactorAuthenticationRecoveryCode` | `BAD_USER_INPUT`/`STEP_UP_AUTHENTICATION_REQUIRED` | `auth::two_factor::generate_recovery_code_for_target` |
| 1 | `initiateOTPProvisioningForAuthenticatedUser` | real data: `{uri: "otpauth://totp/…"}` | `auth::two_factor::initiate_provisioning` |
| 2 | `initiateOTPProvisioning` | `UNAUTHENTICATED` "Token invalid." | login-token verify + `initiate_provisioning` |
| 2 | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | `BAD_USER_INPUT`/`INVALID_OTP` "Invalid OTP" | `auth::two_factor::validate_strategy` |
| 2 | `deleteWorkspaceInvitation` | `{"data":{"deleteWorkspaceInvitation":"error"}}` | `auth::account_tokens::delete_workspace_invitation` |
| 2 | `activateWorkspace` | real data: the `Workspace` node with `activationStatus: ACTIVE` | `auth::workspace_lifecycle::activate_workspace` |
| 3 | `twoFactorAuthenticationBackupCodeStatus` | real data: `{remainingBackupCodeCount: 0}` | `auth::two_factor::remaining_backup_code_count` |
| 3 | `stopImpersonation` | `FORBIDDEN`/`FORBIDDEN_EXCEPTION` "Not currently impersonating" | needs a cookie-free core fn (the REST handler takes `HeaderMap`) |
| 3 | `getAuthTokensFromSSOExchangeToken` | `BAD_USER_INPUT`/`INVALID_INPUT` "Invalid SSO exchange token" | `sso::flow::consume_sso_exchange_token` + `auth::tokens::*` |
| 4 | `getAuthTokensFromOTP` | `UNAUTHENTICATED` "Token invalid." | `auth::two_factor::get_auth_tokens_from_otp` |
| 4 | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | `UNAUTHENTICATED` "Token invalid." | `auth::two_factor::redeem_recovery_code` |
| 4 | `generateApiKeyToken` | (above) | (above) |
| 6 | `createApiKey` | `NOT_FOUND`/`ENTITY_NOT_FOUND` "Could not find flat entity in maps" | `auth::api_keys::create_api_key` |
| 6 | `signUpInWorkspace` | `FORBIDDEN`/`SIGNUP_DISABLED` "New workspace setup is disabled" (that instance's config) | no port function signs into an existing workspace; the body has to be written |
| 8 | `impersonate` | `UNAUTHENTICATED`/`USER_WORKSPACE_NOT_FOUND` | `auth::workspace_lifecycle::impersonate` |
| 12 | `sendInvitations` | real data: `{success: true, errors: []}` | `auth::account_tokens::send_invitations` |

`signUpInWorkspace` and `stopImpersonation` are the two that cannot be a pure delegation: the first
has no equivalent product code, the second consumes `HeaderMap` and returns an axum `Response`. They
get their arms last and their shape from the reference, not from the REST route.
