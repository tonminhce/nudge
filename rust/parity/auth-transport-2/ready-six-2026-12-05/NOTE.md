# The six "ready to drop" rows — reference contract measured 2026-12-05

`probe-ref-six.py` → `ref-six-2026-12-05.txt` against the running reference (read-only: introspection,
queries, and mutations built to fail before any write). Row census taken before and after each family:
`apiKeys` `[]` → `[]`, `findWorkspaceInvitations` the same single pre-existing row → nothing persisted.

The six registrations are cookie-free and their carrier roots have real dispatch arms on
`feature/meta-converge-2` `74614cfd` (`handlers.rs:268`-`:281`). That is not enough to close a row:
the port's answer has to equal the reference's answer for the same request. Measured, four of the six
do not.

| capability | reference answer (measured) | what this port's handler raises today | gap |
| --- | --- | --- | --- |
| `createApiKey(input:{name,expiresAt,roleId})` with a dead roleId | `code=NOT_FOUND`, message `Could not find flat entity in maps` | `AuthError::invalid_input` → 400 `INVALID_INPUT`, "Role not found in this workspace" (`auth/api_keys.rs:216`) | code + message |
| `revokeApiKey(input:{id})` with a dead id | `data.revokeApiKey = null`, **no errors array** | 404 `API_KEY_NOT_FOUND`, "API Key with id … not found" (`auth/api_keys.rs:61`) | the reference answers a null node, not an error |
| `generateApiKeyToken(apiKeyId, expiresAt)` with a dead id | `code=INTERNAL_SERVER_ERROR`, message `API Key with id … not found` | 404 `API_KEY_NOT_FOUND`, same message text | code only |
| `deleteWorkspaceInvitation(appTokenId: String!)` with a non-uuid token | `code=INTERNAL_SERVER_ERROR`, message `invalid input syntax for type uuid: "dead-token-value"` | serde rejects the body first → 400-ish deserialization error (`AppTokenIdInput { app_token_id: Uuid }`, `auth/account_tokens.rs:1085`) | the reference accepts the string and fails in Postgres |
| `twoFactorAuthenticationBackupCodeStatus` | `{ remainingBackupCodeCount: 0 }` | `{ "remainingBackupCodeCount": n }` (`auth/two_factor.rs:1798`) | none — field name and shape agree |
| `deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId)` with a dead uuid | `code=BAD_USER_INPUT`, message `Two-factor authentication method not found` | to be measured on the boot (`auth/two_factor.rs:969` `delete_method`) | probably code only |

Two of these are fixable inside my own files, four are not: the GraphQL `extensions.code` is produced by
`auth_graphql_error` in `metadata/api/handlers.rs`, which belongs to meta-converge. So the ask is
concretely:

1. meta-converge: when `revokeApiKey` finds nothing, answer the null node (the reference emits no
   `errors` entry at all) instead of mapping my `API_KEY_NOT_FOUND`.
2. meta-converge: map the not-found family so `generateApiKeyToken` reads `INTERNAL_SERVER_ERROR` and
   `deleteTwoFactorAuthenticationMethod` reads `BAD_USER_INPUT` — the reference's own codes are
   inconsistent here, and exact-match parity means copying the inconsistency, not tidying it.
3. meta-converge or me: `deleteWorkspaceInvitation`/`resendWorkspaceInvitation` take `appTokenId:
   String!` in the reference and validate it as a uuid **in the database**, so a malformed token must
   reach Postgres. This lane can do that part: change the carrier-facing input from `Uuid` to `String`
   and let the existing query produce the syntax error — the REST handlers keep their `Uuid` input
   because the REST path is a 400 there. That is a real edit to `auth/account_tokens.rs`, so it needs
   the MC fold first to see which input type `handlers.rs:1876` passes.
4. me: switch the dead-roleId case to the not-found variant so the message matches the reference's
   generic one once the code mapping is settled.

Reference type shapes captured for the same request (so the port's selection can be compared field by
field): `ApiKey{id,name,expiresAt,revokedAt,createdAt,updatedAt,role}`, `ApiKeyToken{token}`,
`SendInvitations{success,errors,result}`, `WorkspaceInvitation{id,email,roleId,expiresAt}`,
`TwoFactorAuthenticationBackupCodeStatus{remainingBackupCodeCount}`,
`DeleteTwoFactorAuthenticationMethod{success}`,
`TwoFactorAuthenticationRecoveryStatus{hasVerifiedTwoFactorAuthenticationMethod,
isAwaitingRecoveryEnrollment,pendingRecoveryCodeExpiresAt}`.

`sendInvitations(emails: [])` answers `{success:true, errors:[], result:[]}` — a safe probe that
confirms the empty-batch contract without creating rows.
