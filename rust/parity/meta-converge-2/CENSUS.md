# Metadata-plane arm census — meta-converge-2 (2026-12-05)

Derived from code, not from a relay. Reproduce with:

```
python3 rust/parity/meta-converge-2/census-arms.py --watch <names>
REF_HOST=ws-17jjf9u2w16ju9hkk0noxopgi python3 rust/parity/meta-converge-2/capture-reference-frames.py
```

## Served vs armed (operation_kind.rs `roots_of_kind` = ROOT_KINDS ∪ STUB_ROOTS)

| set | count |
| --- | --- |
| served roots (ROOT_KINDS + STUB_ROOTS) | 479 |
| armed roots (a `dispatch(ctx)` or `dispatch_public` arm, both spellings) | 160 |
| public-listed roots (`PUBLIC_AUTH_ROOT_FIELDS`) | 18 |
| served **and** unarmed | 320 |

**320 is not a backlog.** STUB_ROOTS carries 341 rows that answer the stub node
on purpose (the differ scores those as `route-extra`/`op-extra` surface, not a
runtime refusal). "Unarmed" only means "no real arm yet", so the actionable set
is the auth carriers below, which the coordinator scoped to eleven.

## The eleven — proved served + unarmed on tip 9303c932

Census output (`--watch`) reports all eleven `served / unarmed`, and correctly
reports the previously-armed seven (`deleteTwoFactorAuthenticationMethod`,
`createApiKey`, `generateApiKeyToken`, `revokeApiKey`, `deleteWorkspaceInvitation`,
`twoFactorAuthenticationBackupCodeStatus`, `sendInvitations`,
`initiateOTPProvisioningForAuthenticatedUser`, `getAuthTokensFromLoginToken`,
`signIn`) as `armed` — so the parser sees BOTH the `CONST_FIELD =>` form and the
guarded `"name" if !ctx.is_query =>` form.

## Live reference frames (read-only, invalid-by-construction, :3001 up)

Introspection is disabled on the reference, so the frames are live-operation
answers, not `__type`. `setCookie=no` everywhere an anonymous caller is refused.

### Family A — loginToken resolver reached WITHOUT a bearer

| root | reference code | reference message |
| --- | --- | --- |
| getAuthTokensFromOTP | UNAUTHENTICATED | `Token invalid.` |
| getAuthTokensFromTwoFactorAuthenticationRecoveryCode | UNAUTHENTICATED | `Token invalid.` |
| initiateOTPProvisioning | UNAUTHENTICATED | `Token invalid.` |
| getAuthTokensFromSSOExchangeToken | BAD_USER_INPUT | `Invalid SSO exchange token` |
| signUpInWorkspace | BAD_USER_INPUT | `email must be an email` |

These refuse at the **resolver** (it reads the loginToken/email argument), not at
a bearer gate. They belong on `dispatch_public` (api.rs:662 routes a public root
to `dispatch_public` **before** the bearer resolution at :669). getAuthTokensFromSSOExchangeToken
is the pattern: it was already in `PUBLIC_AUTH_ROOT_FIELDS` but had no arm, so it
hit the `_ =>` fallthrough and answered `UNAUTHENTICATED "Missing authentication
token"` — the wrong frame. **Armed in commit `ee6fa577`** to match the reference's
BAD_USER_INPUT frame; delegates `consume_sso_exchange_token` →
`issue_workspace_agnostic_token` + `issue_refresh_token` → `token_pair_node`,
mirroring the existing `verifyEmailAndGetLoginToken` assembly.

### Family B — bearer required (reference guards with a session token)

| root | reference code | reference message |
| --- | --- | --- |
| generateTwoFactorAuthenticationRecoveryCode | UNAUTHENTICATED | `Missing authentication token` |
| generateTwoFactorAuthenticationBackupCodes | UNAUTHENTICATED | `Missing authentication token` |
| impersonate | UNAUTHENTICATED | `Missing authentication token` |
| stopImpersonation | UNAUTHENTICATED | `Missing authentication token` |
| activateWorkspace | UNAUTHENTICATED | `Missing authentication token` |
| findWorkspaceInvitations | GRAPHQL_VALIDATION_FAILED | `Cannot query field "edges" on type "WorkspaceInvitation"` |

The port already answers `Missing authentication token` for an anonymous caller
on these (bearer gate at api.rs:669 runs first), so the ANONYMOUS behaviour already
matches the reference. Arming changes only the authenticated path, whose success
would WRITE the reference (enrollment, impersonation, activation) — so the
reference side is evidence-limited to the refusal + the shape. findWorkspaceInvitations
returns a plain `[WorkspaceInvitation]` list (no relay `edges`): the port's
selection.rs shape for it must be checked against that in the window.

## Conflict with my own committed tests (must be resolved, flagged not silently shipped)

`handlers.rs::the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them`
and `a_root_the_reference_guards_is_refused_anonymously_not_answered_with_a_stub`
assert OTP + recovery-code are **not public** and that the port's anonymous
refusal is `Missing authentication token`. The live reference proves the frame is
`Token invalid.` — the resolver is reached without a bearer. A reference-matched
arm therefore makes those three Family-A roots public + `dispatch_public` arms
(mirroring `getAuthTokensFromLoginToken`) **and** corrects those two tests to the
measured frame. That is a reversal of last session's guarded design, and under the
active BUILD HOLD the corrected pins cannot be flip-proven. Banked decision
requested before rewriting committed tests blind.

## Per-root status

| root | status | blocker / plan |
| --- | --- | --- |
| getAuthTokensFromSSOExchangeToken | ARMED ee6fa577 | verify + flip-prove in window |
| getAuthTokensFromOTP | Family A | needs public conversion + test correction (decision) |
| getAuthTokensFromTwoFactorAuthenticationRecoveryCode | Family A | same |
| initiateOTPProvisioning | Family A | same (delegates `two_factor::initiate_provisioning`, but that is authenticated user_id — check reachability) |
| signUpInWorkspace | Family A | `join_workspace_if_invited` is PRIVATE in auth/account_tokens.rs (outside my ownership) → needs a pub wrapper or cross-owner ask |
| generateTwoFactorAuthenticationRecoveryCode | Family B | bearer arm; success writes reference; port-only pin |
| generateTwoFactorAuthenticationBackupCodes | Family B | same |
| impersonate | Family B | adapter over workspace_lifecycle::impersonate (pub(crate), returns Json<Value>) |
| stopImpersonation | Family B | REST handler returns a cookie-bearing Response → needs reimpl + cookie threading (overlaps BLOCK B) |
| activateWorkspace | Family B | happy frame needs a workspace-seed fixture |
| findWorkspaceInvitations | Family B | shape is a list, not a connection; check selection.rs then adapter over account_tokens::find_workspace_invitations (pub(crate)) |

## BLOCK B — session cookie (prep)

metadata/api has zero `Set-Cookie`; every Family-A/B anonymous refusal above came
back `setCookie=no` (a refused call sets none, as expected). The reference's cookie
attributes can only be read from a **successful** auth answer, which needs valid
credentials — deferred to the window / creds check. `session::issue_session_for_token_pair`
is the writer already used by the REST `exchange_token` (auth/sso.rs).
