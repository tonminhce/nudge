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

## Status of root 1, `deleteTwoFactorAuthenticationMethod`

Arm and pin landed in `6b9c4738`. Measured on that tree: `FMT_RC=0`, `CLIPPY_RC=0` with
`CLIPPY_ERRORS=0`, and `DB_RC=0` / `test result: ok. 1 passed; 0 failed` with
`DB=nudge_ui_parity DB_STATE=reachable` (`logs-arm-legs.log`).

**The flip is NOT verified.** `logs-arm-flip.log` reads `APPLIED=arm_removed chars=146`,
`FLIP_RC=143`, `COMPILE_ERRORS=0`, `LEG_HIT_LINES=0`, `RESTORE_MATCH=1`, `RESTORE_RC=101`, and
neither `logs-arm-flip.log.flip` nor `logs-arm-flip.log.restore` contains a `test result:` line at
all — both cargo legs end in `(signal: 15, SIGTERM: termination signal)` while compiling. A leg that
never produced a `test result:` line is an environment event under this repo's gate rules, so no
non-vacuity claim is made for this pin yet. Re-run in the scheduled flip group.

What the pin asserts independently of the flip: a method row owned by the bearer answers
`{success: true}` **and** `count(*)` over `core."twoFactorAuthenticationMethod"` for that id drops
to 0 afterwards, and an id no row owns answers the reference's verbatim refusal triple
(`BAD_USER_INPUT` / `subCode INVALID_INPUT` / "Two-factor authentication method not found" with the
bare-string descriptor "Invalid input provided."). The `stub_root` fallthrough can produce neither
the row removal nor that message, since it never reads the table.

## Two numbers the fleet was carrying

`STUB_ROOTS` is **341** entries on every tree I can read: my tip (block at
`metadata/api/service.rs:13174`), `origin/main` (block at `:12361`) and the auth lane's tip
`12f724b7`, with identical name sets in all three (extra 0, missing 0). `StubRoot {` tokens and
in-block `name: "..."` literals agree at 341, 0 entries are const-named, and the split is
114 Query / 222 Mutation / 5 other. The file-wide `name: "` count is 367; the 26 outside the block
are test fixtures. A figure of 357 arrived in one of the dispatched briefs as
"357 entries starting `metadata/api/service.rs:12861`" — that line number is inside no STUB_ROOTS
block on these trees, and the coordinator has since counted 341 independently, so the number is
retired here rather than reconciled.

The dispatch-arm census that matters for this queue: `dispatch` has 126 arms at indent 8 covering
135 distinct name literals (66 of them guarded), and **none of the 19 carrier roots appears**; all
19 are nevertheless declared in `STUB_ROOTS` and arg-specified in `ARG_SPECS`, which is why the fix
is an arm and not a schema change.

## Ownership note

`feature/stub-root-arming` was released as a writer of `metadata/api/handlers.rs` and disbanded; its
read-only reference probes live in `/tmp/stub-roots-probes/` and
`.worktrees/stub-roots/rust/parity/stub-roots-2026-12-05/`. Its census `NOT_DECLARED_ON_REFERENCE:
[]` corroborates the finding above: the gap is the answer, not the declaration. Nothing in this
directory references a path inside another lane's worktree as evidence.

