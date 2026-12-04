# Auth roots on the metadata plane (2026-12-04)

Reference: the 35 `route-extra` ledger rows are the port's REST `/auth/**` routes, which exist
because the metadata plane answers the matching root as a `STUB_ROOTS` shape rather than running it.
Deleting a route is the auth lane's edit; making the root real is this block's.

## What the reference actually declares

`reference-root-contracts.txt` and `reference-root-shapes.txt` are live introspections of
`http://127.0.0.1:3001/metadata` taken read-only on 2026-12-04 (`ref-roots-leg.sh`,
`capture-reference-contracts.py`, `capture-reference-shapes.py`; the minted token file is removed by
the runner and no token appears in any file here).

Two things the earlier source reading got wrong, and this block does not repeat:

- The reference's auth roots are on the **metadata plane**, not the core plane. The same probe
  against `/graphql` returns 4,797 fields, none of them named `renewToken`, `signUp`,
  `getAuthTokensFromSSOExchangeToken`, `createApiKey`, `apiKey` or `apiKeyTokens`. So the fix belongs
  in `metadata/api/handlers.rs`, and a core-plane answer would not close these rows.
- The `route-extra` case names are the **route** labels (`/auth/api-keys-generate-token`), not root
  names, so they cannot be looked up as `Query.<name>`.

The declared shapes that matter here:

| root | reference signature | return shape |
| --- | --- | --- |
| `renewToken` | `Mutation.renewToken(appToken: String!)` | `AuthTokens! { tokens: AuthTokenPair! { accessOrWorkspaceAgnosticToken: AuthToken!, refreshToken: AuthToken! } }`, `AuthToken { token: String!, expiresAt: DateTime! }` |
| `getAuthTokensFromSSOExchangeToken` | `Mutation(ssoExchangeToken: String!)` | `AuthTokens!` |
| `signUp` | `Mutation(email: String!, password: String!, captchaToken: String, locale: String, verifyEmailRedirectPath: String, affiliatePartnerName: String)` | `AvailableWorkspacesAndAccessTokens! { tokens, availableWorkspaces }` |
| `createApiKey` | `Mutation(input: CreateApiKeyInput!)` where the input is `{name: String!, expiresAt: String!, revokedAt: String, roleId: UUID!}` | `ApiKey! { id, name, expiresAt, revokedAt, createdAt, updatedAt, role: Role! }` |
| `generateApiKeyToken` | `Mutation(apiKeyId: UUID!, expiresAt: String!)` | `ApiKeyToken! { token: String! }` |
| `revokeApiKey` | `Mutation(input: RevokeApiKeyInput!)` (`{id: UUID!}`) | `ApiKey` |
| `apiKey` / `apiKeys` | `Query(input: GetApiKeyInput!)` / `Query()` | `ApiKey` / list |
| `verifyOtpAndGetAuthTokens` | absent from the reference | port-only |

The same `renewToken` signature is carried by the vendored client metadata at
`routes/rest_app/assets/twenty-client-sdk-metadata.mjs:3482`
(`renewToken: [101, { appToken: [4, "String!"] }]`), which is an independent copy of the contract
rather than a second reading of my own.

## Roots wired by this block

### `renewToken`

`auth/service.rs:517 renew_token(state, refresh_token) -> AuthResult<IssuedTokenPair>` is already
public, so the metadata plane only calls it:

- `metadata/api/operation_kind.rs:103` carries `("renewToken", OperationKind::Mutation)` in
  `ROOT_KINDS`, and the `STUB_ROOTS` entry that used to answer it is deleted, because
  `every_metadata_root_resolves_to_exactly_one_operation_kind`
  (`operation_kind.rs:240-247`) forbids a root in both tables except the Subscriptions, and
  `roots_of_kind` unions the two, so the declared set is unchanged.
- `metadata/api/handlers.rs:1379` declares `RENEW_TOKEN_FIELD`, `:1437` adds the `dispatch_public`
  arm, and the resolver sits above `invite_hash_argument`: it reads `appToken` with
  `public_argument_text`, calls the public `renew_token`, and renders the reference's pair through
  the existing `token_pair_node`.
- Pin: `metadata::api::handlers::tests::the_renew_token_root_rotates_the_pair_and_refuses_a_bogus_app_token`
  asserts the reference's refusal for an unverifiable token (`UNAUTHENTICATED` / `Token invalid.`,
  which is `reference-auth-roots.txt:1`), the pair's two non-empty tokens, both `expiresAt` values
  parsing as RFC 3339, that the refresh token is rotated rather than echoed, and that the rotated
  access token verifies as `TokenType::Access` carrying the fixture workspace.
- Flip: group `auth-renew` in `../metadata-errors-aa-2026-12-04/flip-pins.sh`, four mutants —
  `renew-arm-removed`, `renew-argument-renamed`, `renew-error-mapped-to-internal`,
  `renew-token-echoed-not-rotated`.

## Two-sided battery, measured on this build

`auth-roots-leg.sh` boots this worktree's own binary on a private port (`PORT`, default 3051), refuses
to probe when the binary is older than `handlers.rs` (`BIN_STALE`), mints a port token and a reference
token, sends the same 13 documents to this build's `/metadata` and to the read-only reference, and
removes the token files on exit. `compare-auth-roots.py` then prints one `MATCH`/`DIFF` line per case.
The run on the fresh binary (`BIN_MTIME=2026-12-04T18:05:32Z` newer than `SRC_MTIME=18:03:47Z`,
`SERVER_READY=1`, `MINT_PORT_RC=0`, `MINT_REF_RC=0`, `REF_HEALTH=http=200`, `TOKENS_REMOVED=1`) reads:

    CASES=13 MATCHES=5 MISMATCHES=8 PORT_ONLY=0

| case | this build | reference |
| --- | --- | --- |
| `renewToken` | `code=UNAUTHENTICATED message=Token invalid.` | same — **match, this block's wire** |
| `revokeApiKey` | `data=revokeApiKey` | same |
| `apiKey`, `apiKeys`, `currentWorkspace` | `data` | same |
| `getAuthTokensFromSSOExchangeToken` | `data[…tokens]` | refuses `BAD_USER_INPUT` / `Invalid SSO exchange token` |
| `generateApiKeyToken` | `data[…token]` | refuses `INTERNAL_SERVER_ERROR` / `API Key with id 0000… not found` |
| `createApiKey` | `data[…id]` | refuses `NOT_FOUND` / `Could not find flat entity in maps` |
| `signUp` | `data[…availableWorkspaces]` | refuses `BAD_USER_INPUT` / `email must be an email` |
| `emailPasswordResetLink` | `data[…success]` | refuses `BAD_USER_INPUT` / `email must be an email` |
| `validatePasswordResetToken` | `data[…id]` | refuses `FORBIDDEN` / `Token is invalid` |
| `impersonate` | `data[…loginToken]` | refuses `UNAUTHENTICATED` / `User not found in workspace or impersonation not enabled` |
| `stopImpersonation` | `data[…canRestoreImpersonatorSession]` | refuses `FORBIDDEN` / `Not currently impersonating` |

Every mismatch has the same cause: a `STUB_ROOTS` entry answers the declared *shape* unconditionally,
so garbage input produces a plausible success instead of the reference's refusal. Two consequences worth
recording, because they change how the remaining work should be read:

- The `route-extra` rows understate the gap. A stub root is not parity: `/metadata { signUp(email:
  "not-an-email") { availableWorkspaces { … } } }` answers data on the port today, so the row is not
  "the port exposes an extra route", it is "the port answers a success shape where the reference refuses".
- Three of these refusals are the port granting something it should not (`signUp` for an invalid
  address, `impersonate` handing back a `loginToken` for a user the workspace does not know,
  `stopImpersonation` answering success when nothing is being impersonated). Those are the reason to
  move a root out of `STUB_ROOTS` even before its REST route is deleted.

`signUp` also shows why the wire cannot simply forward `auth/service.rs:95`: the port's own validator
says `Email is not a valid email address` (`auth/service.rs:78`) while the reference says
`email must be an email`, so the metadata resolver has to map the message, and the pin should name the
reference string rather than the port's.

## Roots this block does NOT wire, and why

- `createApiKey`, `apiKey`, `apiKeys`: the reference returns the full `ApiKey` including
  `role: Role!`, while the port's `ApiKeyRow` (`auth/api_keys.rs:38`) is filled by a four-column select
  (`:77`) and `api_key_json` (`:291`) answers those four. `create_api_key` (`:193`) is public, so that
  root is shape-blocked rather than visibility-blocked; `fetch_api_key` (`:71`) is private and no list
  function exists at all, so `apiKey`/`apiKeys` are both. Wiring these before the `role` join exists
  would publish a shape the reference does not have.
- `generateApiKeyToken`: `auth/api_keys.rs:166 generate_api_key_token` is public and writes an
  `appToken` row, but the reference's return type is `ApiKeyToken! { token: String! }` against the port's
  `{accessToken, refreshToken}` pair, so the root needs the reference's single-field shape; the
  `route-extra` row itself closes when `/auth/api-keys/token` (`auth/routes.rs:30`) goes.
- `verifyOtpAndGetAuthTokens`: absent from the reference, so it is an `op-extra` row, not a
  `route-extra` row.
- `activateWorkspace`, `impersonate`, `stopImpersonation`, `emailPasswordResetLink`,
  `validatePasswordResetToken`, `updatePasswordViaResetToken`, `resendEmailVerificationToken`,
  `verifyEmailAndGetLoginToken`, `findWorkspaceInvitations`: BLOCKED-ON-VISIBILITY — recorded in
  `rust/UI_PARITY.md` outside the generated markers with the private function and its `file:line`.

## The full declaration census

`enumerate-reference-roots.py` dumps every root field of `Query`, `Mutation` and `Subscription` on both
reference planes (read-only `__type`, `includeDeprecated: true`) into
`reference-metadata-all-roots.txt` and `reference-core-all-roots.txt`; the minted token file is removed
by the runner and no token text is written here. `root-table-census.py <ledger.json>` then compares
those names with the port's two tables:

    REFERENCE_METADATA_ROOTS=477
    PORT_ROOT_KINDS=137        # 3 of these are the ROOT_TYPE_NAMES rows, so 134 real roots
    PORT_STUB_ROOTS=348
    IN_BOTH_TABLES=['eventLogsLive', 'exportRecords', 'logicFunctionLogs', 'onAgentChatEvent', 'onEventSubscription']
    REF_ONLY_MISSING_FROM_PORT=0
    STUB_ROOTS_NOT_DECLARED_BY_REFERENCE=0
    LEDGER_ROUTE_EXTRA=35

`134 + 348 - 5 = 477`, so the port already declares exactly the root names the reference declares, and
every one of them is a name the reference really has. That is why no `route-extra` row can be closed by
adding a root: the rows measure the port's REST surface, and each one needs (a) its root moved from
`STUB_ROOTS` to a real resolver and (b) the route deleted in `auth/**`. Step (b) belongs to the
auth-transport lane.

`IN_BOTH_TABLES` is the five Subscriptions, which is the state the
`every_metadata_root_resolves_to_exactly_one_operation_kind` pin requires, so converting a stub into a
real root is always a move, never an addition, when the pin's `declared.len() == 477` must hold.

## Route to root map for the 35 rows

| route | reference `/metadata` root | port state |
| --- | --- | --- |
| `/auth/check-user` | `checkUserExists` | real |
| `/auth/sign-up` | `signUp` | stub, impl `pub` at `auth/service.rs:95` |
| `/auth/login-token` | `getLoginTokenFromCredentials` | real |
| `/auth/tokens` | `getAuthTokensFromLoginToken` | real |
| `/auth/token` | `renewToken` | real on this branch |
| `/auth/sign-out` | `signOut` | real |
| `/auth/me` | `currentUser` | real; the route re-runs its own SQL at `auth/routes.rs:313` |
| `/auth/roles` | `getRoles` | real; the route calls `api_keys::roles_json` at `auth/routes.rs:199` |
| `/auth/api-keys` | `createApiKey` | stub, shape-blocked |
| `/auth/api-keys/token` | `generateApiKeyToken` | stub, shape-blocked |
| `/auth/api-keys/revoke` | `revokeApiKey` | stub, impl `pub` at `auth/api_keys.rs:272` |
| `/auth/sso/exchange-token` | `getAuthTokensFromSSOExchangeToken` | stub, impl `pub` at `auth/sso/flow.rs:146` |
| `/auth/verify-email` | `verifyEmailAndGetLoginToken` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/email-password-reset-link` | `emailPasswordResetLink` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/validate-password-reset-token` | `validatePasswordResetToken` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/update-password-via-reset-token` | `updatePasswordViaResetToken` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/resend-email-verification-token` | `resendEmailVerificationToken` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/workspace-invitations` | `findWorkspaceInvitations` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/workspace-invitations/resend` | `resendWorkspaceInvitation` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/workspace-invitations/delete` | `deleteWorkspaceInvitation` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/workspace-invitations/accept` | none (0 hits in the census) | no root to wire; the reference accepts through `signUpInWorkspace` |
| `/auth/workspace` | none (0 hits) | no root to wire |
| `/auth/workspace/activate` | `activateWorkspace` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/impersonate` | `impersonate` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/impersonation/tokens` | none (0 hits) | no root to wire; `impersonate` returns `Impersonate! { loginToken, workspace }` |
| `/auth/stop-impersonation` | `stopImpersonation` | stub, BLOCKED-ON-VISIBILITY |
| `/auth/otp/provision` | `initiateOTPProvisioning` | stub, impl `pub` at `auth/two_factor.rs:638` |
| `/auth/otp/provision-user` | `initiateOTPProvisioningForAuthenticatedUser` | stub, same impl |
| `/auth/otp/verify` | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | stub, impl `pub` at `:769` |
| `/auth/otp/tokens` | `getAuthTokensFromOTP` | stub, impl `pub` at `:1248` |
| `/auth/otp/recovery/tokens` | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | stub, impl `pub` at `:1279` |
| `/auth/otp/backup-codes` | `generateTwoFactorAuthenticationBackupCodes` | stub, impl `pub` at `:898` |
| `/auth/otp/backup-codes/status` | `twoFactorAuthenticationBackupCodeStatus` | stub, impl `pub` at `:939` |
| `/auth/otp/method/delete` | `deleteTwoFactorAuthenticationMethod` | stub, impl `pub` at `:969` |
| `/auth/otp/recovery/generate` | `generateTwoFactorAuthenticationRecoveryCode` | stub, impl `pub` at `:1472` |

That is 35 rows. Three of them (`/auth/workspace`, `/auth/workspace-invitations/accept`,
`/auth/impersonation/tokens`) have no reference root of the matching name and need a decision rather
than a wire; two are shape-blocked; eight are blocked on `auth/**` visibility; the rest are either
already real on the metadata plane or reachable through a `pub` function.

## Probe safety

`probe-auth-roots.py` sends only documents that the reference refuses by construction. An
`activateWorkspace(data: {displayName: "x"})` case was removed from the battery when the reference
answered it with `data` instead of an error; a follow-up read-only `currentWorkspace` query showed
`displayName` still `My Workspace` and `activationStatus` still `ACTIVE`, so nothing was renamed, but
a probe that relies on a mutation being idempotent is not a probe.
