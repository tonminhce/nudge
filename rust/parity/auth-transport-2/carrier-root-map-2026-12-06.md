# The reference carrier roots behind the fifteen port-only REST paths

Measured live against the running reference `/metadata` on 2026-12-06, read-only introspection
with a bearer token, one `__type` per query. The reference publishes `Mutation` with 309 fields
and `Query` with 163; the names below are the reference's own, with each root's arguments.

The port registers a REST path for each of these concepts, and the reference cannot route any of
them - so each row is the carrier root the reference uses instead. The mapping judgement belongs
to the auth lane; what is measured here is the reference's name and argument list.

| port-only REST path | reference carrier root | reference arguments |
| --- | --- | --- |
| `/auth/sign-up` | `Mutation.signUp` | email:String, password:String, captchaToken:String, locale:String, verifyEmailRedirectPath:String, affiliatePartnerName:String |
| `/auth/tokens` | `Mutation.getAuthTokensFromLoginToken` | loginToken:String, origin:String |
| `/auth/token` | `Mutation.renewToken` | appToken:String |
| `/auth/sign-out` | `Mutation.signOut` | refreshToken:String |
| `/auth/otp/provision` | `Mutation.initiateOTPProvisioning` | loginToken:String, origin:String |
| `/auth/otp/verify` | `Mutation.verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | otp:String |
| `/auth/otp/backup-codes` | `Mutation.generateTwoFactorAuthenticationBackupCodes` | otp:String |
| `/auth/otp/recovery/generate` | `Mutation.getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | recoveryCode:String, loginToken:String, captchaToken:String, origin:String |
| `/auth/workspace` | `Mutation.signUpInNewWorkspace` | input:SignUpInNewWorkspaceInput |
| `/auth/workspace/activate` | `Mutation.activateWorkspace` | data:ActivateWorkspaceInput |
| `/auth/workspace-invitations` | `Mutation.sendInvitations` | emails:[?], roleId:UUID |
| `/auth/workspace-invitations/accept` | `Query.checkWorkspaceInviteHashIsValid` | inviteHash:String |
| `/auth/impersonate` | `Mutation.impersonate` | userId:UUID, workspaceId:UUID |
| `/auth/impersonation/tokens` | `Mutation.impersonate` | userId:UUID, workspaceId:UUID |
| `/auth/stop-impersonation` | `Mutation.stopImpersonation` | (none) |

## What the reference does NOT expose under these names

- `createWorkspace`: absent from both roots
- `acceptInvite`: absent from both roots
- `getWorkspaceInvitations`: absent from both roots
- `inviteWorkspaceMember`: absent from both roots
- `renewToken`: Mutation
- `deleteAuthTokens`: absent from both roots
- `generateTwoFactorAuthenticationRecoveryCodes`: absent from both roots
