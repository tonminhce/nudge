# Metadata-root handoff for the auth transport block (2026-12-04)

Every REST path below is still the port's only working implementation of that step because the
matching root on `/metadata` is a `STUB_ROOTS` entry, not a dispatch arm. Verified from
`rust/parity/auth-transport-2/probe-root-class.json`, which resolves
`const STUB_ROOTS` at `rust/crates/server/src/metadata/api/service.rs:12361` against the arms in
`rust/crates/server/src/metadata/api/handlers.rs` (`:267` authenticated, `:1413-1447` public):

| root | port verdict | reference plane + signature | nested shape the frontend needs | REST caller that blocks the row |
| --- | --- | --- | --- | --- |
| `checkUserExists` | IMPLEMENTED, wrong behaviour | `Query(email: String!, captchaToken: String): CheckUserExist!` | `exists: Boolean!`, `availableWorkspacesCount: Float!`, `isEmailVerified: Boolean!` | `front-app/src/auth.rs:360` |
| `signUp` | STUB | `Mutation(email: String!, password: String!, captchaToken: String, locale: String, verifyEmailRedirectPath: String, affiliatePartnerName: String): AvailableWorkspacesAndAccessTokens!` | `tokens: AuthTokenPair!`, `availableWorkspaces: AvailableWorkspaces!` | `front-app/src/auth.rs:372` |
| `emailPasswordResetLink` | STUB | `Mutation(email: String!, workspaceId: UUID, captchaToken: String): EmailPasswordResetLink!` | `success: Boolean!` | `front-app/src/auth.rs:400` |
| `verifyEmailAndGetLoginToken` | STUB | `Mutation(emailVerificationToken: String!, email: String!, captchaToken: String, origin: String!): VerifyEmailAndGetLoginToken!` | `loginToken: AuthToken!`, `workspaceUrls: WorkspaceUrls!` | `front-app/src/pages/onboarding.rs:75` |
| `resendEmailVerificationToken` | STUB | `Mutation(email: String!, affiliatePartnerName: String, origin: String!): ResendEmailVerificationToken!` | `success: Boolean!` | `front-app/src/pages/onboarding.rs:76` |
| `validatePasswordResetToken` | STUB | **`Query`**`(passwordResetToken: String!): ValidatePasswordResetToken!` | `id: UUID!`, `email: String!`, `hasPassword: Boolean!` | `front-app/src/pages/onboarding.rs:77` |
| `updatePasswordViaResetToken` | STUB | `Mutation(passwordResetToken: String!, newPassword: String!): InvalidatePassword!` | `success: Boolean!` | `front-app/src/pages/onboarding.rs:78` |

`AuthToken` = `{token: String!, expiresAt: DateTime!}`, `WorkspaceUrls` =
`{customUrl: String, subdomainUrl: String!}`. Full machine-readable capture:
`ref-root-signatures.json` (Mutation plane), `ref-root-signatures-query.json` (Query plane),
`ref-root-shapes.json` (return types). Source: read-only `__type` introspection against
`http://127.0.0.1:3001/metadata`, no request carried a mutation.

Two rows are blocked on the reference having a **different plane** than the REST step implies:
`validatePasswordResetToken` and `checkUserExists` are Query fields, so a retarget must send them as
queries. The stub default answer also means a stubbed root cannot be told apart from a correct one
by shape alone — the differ's `op-extra`/`route-extra` legs only prove a name exists.

The only behaviour fix that does not need new wiring is `checkUserExists`: the reference answers
`{"exists": false}` for a malformed address, the port root errors `INVALID_INPUT`
("Email is not a valid email address") at `metadata/api/handlers.rs:1909`, while the REST route
matches the reference because `auth/routes.rs:70-74` guards with `service::normalize_email` before
querying. That guard has to move into the root before `front-app/src/auth.rs:360` can retarget —
otherwise the onboarding form (which gates only on a non-empty field, `front-app/src/auth.rs:107`)
turns "continue to password" into an error toast.

## What this lane cannot do

A real root needs two edits outside this lane's ownership: a dispatch arm in
`rust/crates/server/src/metadata/api/handlers.rs` and removal of the name from `const STUB_ROOTS` in
`rust/crates/server/src/metadata/api/service.rs:12361`. The handler bodies themselves already exist
on the REST side under `rust/crates/server/src/auth/**`, so the work is wiring plus the
`checkUserExists` guard, not new domain logic.
