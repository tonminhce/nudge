# Carrier anchors moved out of `metadata/api/handlers.rs` (2026-12-06)

The project rule for Rust in this repo is no comments, so the per-carrier notes this branch first
wrote inline live here instead. Each row is the comment block and the declaration it documented, as
stripped from `crates/server/src/metadata/api/handlers.rs` at this commit.

### fn step_up_refusal(error: &AuthError, friendly: &'static str) -> GraphQlError

The reference stamps one `STEP_UP_AUTHENTICATION_REQUIRED` class with two different friendly texts, one
per calling root, so the code-keyed `auth_friendly_message` table cannot carry it.

### fn carrier_principal(

The principal a bearer-guarded auth carrier needs: the same `authenticated_user_id` +
`workspace_id_from` pair the REST route resolves from its `AuthContext`. A missing header is the
reference's `Missing authentication token` frame, and a token with no `sub` is its `Token invalid.`
frame - the two refusals `auth/two_factor.rs:1582` produces on the REST plane.

### async fn verify_two_factor_method_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError>

`verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: String!)`. Same `validate_strategy`
the REST `/auth/otp/verify` route runs, and the same conditional `issue_backup_codes` on a completed
enrollment (`auth/two_factor.rs:1640`). The reference's field set for this carrier is
`success` + `backupCodes`; the REST body's `twoFactorAuthenticationMethodId` has no metadata field,
so the carrier does not answer it.

### async fn generate_two_factor_backup_codes_root(

`generateTwoFactorAuthenticationBackupCodes(otp: String)`. Same `assert_fresh_step_up` +
`issue_backup_codes` pair as REST `/auth/otp/backup-codes`, so the reference's
`STEP_UP_AUTHENTICATION_REQUIRED` refusal is the service's own, not a copy.

### async fn generate_two_factor_recovery_code_root(

`generateTwoFactorAuthenticationRecoveryCode(userId: UUID!, otp: String)`. Same
`generate_recovery_code_for_target` as REST `/auth/otp/recovery/generate`, including the actor/target
split: the recovery code is minted for `userId` by the authenticated actor.

### async fn find_workspace_invitations_root(

`findWorkspaceInvitations`. Calls the REST `/auth/workspace-invitations` GET handler itself, so the
invitation projection is one implementation on both planes.

### Ok(body

    // The REST route wraps the list in `{"invitations": [...]}`; the GraphQL field IS the list, so the
    // envelope has to come off or every selected field projects to null.

### async fn activate_workspace_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError>

`activateWorkspace(data: ActivateWorkspaceInput!)`. The `data` argument is the reference's shape
(`ActivateWorkspaceInput { displayName: String }`) and the measured refusal for a document without it
is the validation frame below; the workspace to activate comes from the principal, exactly as the
REST `/auth/workspace/activate` route reads it.

### async fn impersonate_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError>

`impersonate(userId: UUID!, workspaceId: UUID!)`. Flat arguments, not an `input` object - the
reference's own validation message names that (`Unknown argument "input" on field
"Mutation.impersonate"`). Delegates to the REST `/auth/impersonate` handler, so the target lookup,
the permission guard and the `USER_WORKSPACE_NOT_FOUND` refusal are one implementation.

### async fn stop_impersonation_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError>

`stopImpersonation`. The reference's measured frame for an authenticated caller that is not
impersonating is `FORBIDDEN` / `FORBIDDEN_EXCEPTION` / "Not currently impersonating", and the
impersonating case answers `canRestoreImpersonatorSession: false` here because restoring the parked
session requires the impersonator's session cookie - which this plane never carries (the metadata
response sets no `Set-Cookie`). That leg is a labelled CEILING in
`rust/parity/meta-converge-2/carrier-arm-2026-12-05/README.md`.

### #[tokio::test]

    /// Every carrier the ledger scored NO-ARM must now reach the REST service behind it instead of
    /// answering the declared default. Each leg compares against the reference frame captured in
    /// `rust/parity/meta-converge-2/carrier-arm-2026-12-05/`; the write-path success frames stay
    /// ceilings, so this pins the refusals the reference answers read-only.

