# Carrier arming for the eleven `rest-route-extra` rows (2026-12-05)

The auth lane scored all 18 surviving `rest-route-extra` ledger rows against the reference and named
eleven that are blocked on the metadata carrier. Measured against the current tip, **four of those
eleven were already armed**, so this directory carries the evidence for the **seven** that were not.

## Arm status as measured on `feature/meta-converge-2` before this change

| root | measured state | where |
| --- | --- | --- |
| `initiateOTPProvisioning` | **armed** | `handlers.rs` `dispatch_public`, `"initiateOTPProvisioning" =>` |
| `getAuthTokensFromOTP` | **armed** | `dispatch_public`, `"getAuthTokensFromOTP" => get_auth_tokens_from_otp_root(...)` |
| `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | **armed** | `dispatch_public` |
| `signUpInWorkspace` | **armed** | `dispatch_public` via `SIGN_UP_IN_WORKSPACE_FIELD => sign_up_in_workspace(...)` |
| `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | NO-ARM | answered `STUB_ROOTS` `success: false` |
| `generateTwoFactorAuthenticationBackupCodes` | NO-ARM | stub |
| `generateTwoFactorAuthenticationRecoveryCode` | NO-ARM | stub |
| `findWorkspaceInvitations` | NO-ARM | stub |
| `impersonate` | NO-ARM | stub |
| `stopImpersonation` | NO-ARM | stub |
| `activateWorkspace` | NO-ARM | stub |

The four already-armed rows are reported back rather than re-opened: the coordinator's table was scored
before those arms landed.

## What was measured on the reference (read-only)

Two captures, both re-runnable, both carrying a row census:

| file | legs |
| --- | --- |
| `ref-carrier-arm-frames.json` | per root: no-token frame, token+bogus-input frame, a bogus-**field** probe, a bogus-**argument** probe |
| `ref-carrier-arm-frames-2.json` | the two roots whose first-pass documents were refused at validation, re-sent with the corrected shape (`activateWorkspace(data: {displayName: …})`, `impersonate(userId:, workspaceId:)`), plus the required-argument refusals |
| `capture-carrier-arm-shapes.py` | the `__schema`/`__type` attempt - it returns **nothing**: introspection is disabled on the reference plane, which is why every shape above came from a validation probe instead |

The measured frames the carriers now have to answer:

| root | reference answer |
| --- | --- |
| `stopImpersonation` (access token, not impersonating) | `FORBIDDEN` / `subCode: FORBIDDEN_EXCEPTION` / uFM `You do not have permission to perform this action.` / msg `Not currently impersonating`, `data: null` |
| `impersonate(userId, workspaceId)` (unknown target) | `UNAUTHENTICATED` / `subCode: USER_WORKSPACE_NOT_FOUND` / uFM `User workspace not found.` / msg `User not found in workspace or impersonation not enabled`, `data: null` |
| `impersonate(input: …)` | `GRAPHQL_VALIDATION_FAILED` / `Unknown argument "input" on field "Mutation.impersonate".`, **no `data` key** |
| `activateWorkspace` (no `data`) | `GRAPHQL_VALIDATION_FAILED` / `Field "activateWorkspace" argument "data" of type "ActivateWorkspaceInput!" is required, but it was not provided.` |
| `activateWorkspace(data: {displayName: "zz-no-such-workspace"})` | `data: {activateWorkspace: {id: "146e25fe-…"}}` — the principal's own workspace; the bogus `displayName` is **absent** from `core."workspace"` afterwards (67 rows before and after) |
| `verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: "000000")` | `BAD_USER_INPUT` / `subCode: INVALID_OTP` / uFM `Invalid verification code. Please try again.` / msg `Invalid OTP`, `data: null` |
| `generateTwoFactorAuthenticationBackupCodes(otp: "000000")` | `BAD_USER_INPUT` / `subCode: STEP_UP_AUTHENTICATION_REQUIRED` / uFM `Set up two-factor authentication before generating backup codes.`, `data: null` |
| `generateTwoFactorAuthenticationRecoveryCode(userId:, otp: "000000")` | `BAD_USER_INPUT` / `subCode: STEP_UP_AUTHENTICATION_REQUIRED` / uFM `Set up two-factor authentication on your own account before generating a recovery code.`, `data: null` |
| `findWorkspaceInvitations { id email roleId expiresAt }` | **success frame**, one row (`b9968e56-…`), so the list shape is observable two-sided; `status` is refused: `Cannot query field "status" on type "WorkspaceInvitation".` |
| any of the bearer roots, no `Authorization` | `UNAUTHENTICATED` / `subCode: UNAUTHENTICATED` / uFM `You must be authenticated to perform this action.` / msg `Missing authentication token`, `data: null` |

Two ordering facts the captures pin, both reproduced by the port:

- **validation outranks the auth guard** - the unauthenticated probes that carried a wrong argument or
  field name got `GRAPHQL_VALIDATION_FAILED` with no `data` key, not the token refusal;
- **a resolver refusal on a non-null carrier root is `data: null`**, while a validation failure carries no
  `data` key at all. That distinction is what `guard_denial_carries_null_data` now encodes for exactly
  these seven roots.

## The arms

`rust/crates/server/src/metadata/api/handlers.rs`, all seven in `dispatch` before the `stub_root`
fallthrough. Each one calls the **same service the REST route calls**, so the refusal chain is one
implementation on both planes:

| carrier root | delegates to |
| --- | --- |
| `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | `auth::two_factor::validate_strategy` + `issue_backup_codes` (as `POST /auth/otp/verify`) |
| `generateTwoFactorAuthenticationBackupCodes` | `auth::two_factor::assert_fresh_step_up` + `issue_backup_codes` (as `POST /auth/otp/backup-codes`) |
| `generateTwoFactorAuthenticationRecoveryCode` | `auth::two_factor::generate_recovery_code_for_target` (as `POST /auth/otp/recovery/generate`) |
| `findWorkspaceInvitations` | `auth::account_tokens::find_workspace_invitations` itself |
| `activateWorkspace` | `auth::workspace_lifecycle::activate_workspace` itself |
| `impersonate` | `auth::workspace_lifecycle::impersonate` itself, with `ImpersonateInput` built from the flat arguments |
| `stopImpersonation` | the `AuthContext.is_impersonating` guard, then `canRestoreImpersonatorSession: false` |

`assert_fresh_step_up` was widened from private to `pub(crate)` in `auth/two_factor.rs` - the only
change outside `metadata/api/**`, and the same kind of visibility grant the auth lane made for
`find_workspace_invitations`, `activate_workspace`, `impersonate` and `stop_impersonation`.

## What stays a CEILING, and why

The five write-path success frames cannot be measured on the reference read-only: `enroll` (verify),
`backup-codes`, `recovery-code`, `impersonate` and `activate` each mutate `twenty_ref`, and that
database is read-only by the repo rule. `parity/meta-converge-2/carrier-arm-2026-12-05/` contains no
`reference-success-*.json` for them because the reference has **no dry-run root** - the capture list in
`parity/coverage-census-2026-12-05/` is the proof: the census searched for a test/dry-run/execute step
render and found none (the `workflow/no-dryrun-proof.json` ceiling).

So for those five the pin asserts the **measured refusal frame** and the framing, and the success frame
is labelled:

- `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` success (`success: true` + issued codes) -
  needs a live TOTP enrollment on the reference.
- `generateTwoFactorAuthenticationBackupCodes` / `generateTwoFactorAuthenticationRecoveryCode` success -
  same, plus a fresh step-up.
- `impersonate` success (the login token + workspace node) - mints a reference session.
- `stopImpersonation` success - the parked-session restore needs the impersonator's **cookie**; the
  metadata plane emits no `Set-Cookie` (the auth lane's
  `parity/auth-transport-2/session-cookie/reference-cookie-behaviour.json`), so the carrier answers
  `canRestoreImpersonatorSession: false`, which is the correct answer for a plane that cannot carry a
  parked session.

`findWorkspaceInvitations` is a query, so its success shape is **not** a ceiling - the pin asserts the
list shape two-sided.
