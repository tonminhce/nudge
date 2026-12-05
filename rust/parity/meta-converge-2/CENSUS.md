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

**Decision 5 (confirmed):** the successful path of the five Family-B roots WRITES to
the reference (enroll / generate-codes / impersonate / activate), so no success frame
is capturable read-only. A Family-B pin may therefore assert ONLY the refusal frame
(`UNAUTHENTICATED "Missing authentication token"` + `subCode` + friendly text), and
those ports already answer it via the bearer gate at api.rs:669, so they stay guarded
and their existing pins are already correct — no rewrite.

## Pin rewrites (per coordinator decision 1–2) — flip-prove pending window

Resolved by public-listing + arming the three Family-A roots on `dispatch_public`
(mirroring `getAuthTokensFromLoginToken`) and rewriting BOTH committed tests to the
MEASURED reference frame. Not deleted, not weakened to a substring, no root dropped.
Old → new pin names (for the ledger's pin-list re-anchor):

- `the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them`
  → `the_login_token_auth_roots_are_public_listed_so_the_reference_resolver_runs_for_an_anonymous_caller`
  (handlers.rs:6296) — now asserts all seven auth roots are `is_public_metadata_root_field`,
  with the OTP/recovery/provisioning group justified by the live `Token invalid.` frame.
- `a_root_the_reference_guards_is_refused_anonymously_not_answered_with_a_stub`
  → `the_anonymous_otp_and_recovery_and_provisioning_roots_answer_the_reference_token_invalid_frame`
  (handlers.rs:7311) — probes the three Family-A roots through `dispatch_public` and
  asserts the port reaches `UNAUTHENTICATED "Token invalid."` (not the header guard's
  `Missing authentication token`), plus the captured `subCode`/`userFriendlyMessage`.

Arming lives in `handlers.rs`: `PUBLIC_AUTH_ROOT_FIELDS` (+getAuthTokensFromOTP,
+getAuthTokensFromTwoFactorAuthenticationRecoveryCode, +initiateOTPProvisioning), three
`dispatch_public` arms, and three resolvers that delegate `two_factor::get_auth_tokens_from_otp`,
`two_factor::redeem_recovery_code`, and `two_factor::initiate_provisioning` — the login-token
verify in every one is `workspace_id_from_login_token`, which yields `Token invalid.` for a
bogus token, so the anonymous probe refuses at the resolver exactly like the reference.

Under the active BUILD HOLD these pins are committed but NOT yet compiled/flip-proven;
the flip (temporarily re-guard one root → see the FAILED line name the pin → restore, record
its rc) runs in the window before the batch folds.


## Per-root status

| root | status | blocker / plan |
| --- | --- | --- |
| getAuthTokensFromSSOExchangeToken | ARMED ee6fa577 | verify + flip-prove in window |
| getAuthTokensFromOTP | ARMED (public + dispatch arm, this session) | delegates `two_factor::get_auth_tokens_from_otp`; flip-prove in window |
| getAuthTokensFromTwoFactorAuthenticationRecoveryCode | ARMED (public + dispatch arm, this session) | delegates `two_factor::redeem_recovery_code`; flip-prove in window |
| initiateOTPProvisioning | ARMED (public + dispatch arm, this session) | login-token verify → decode `sub` → `two_factor::initiate_provisioning`; flip-prove in window |
| signUpInWorkspace | NOT armed — reported blocker | wrapper insufficient: `auth/service::sign_up` always CREATES a new workspace (service.rs:115/145), there is no path that signs a new user into an EXISTING invited workspace, so a `pub(crate)` wrapper on `join_workspace_if_invited` cannot complete it. Stopped per decision 3 rather than widening into the auth lane's sign-up ownership. Still public-listed. |
| generateTwoFactorAuthenticationRecoveryCode | Family B | bearer arm; success writes reference; port-only pin |
| generateTwoFactorAuthenticationBackupCodes | Family B | same |
| impersonate | Family B | adapter over workspace_lifecycle::impersonate (pub(crate), returns Json<Value>) |
| stopImpersonation | Family B | REST handler returns a cookie-bearing Response → needs reimpl + cookie threading (overlaps BLOCK B) |
| activateWorkspace | Family B | happy frame needs a workspace-seed fixture |
| findWorkspaceInvitations | PINNED (list shape) | selection.rs:4774 already declares `[WorkspaceInvitation!]!`; added `find_workspace_invitations_publishes_the_measured_list_shape_not_a_relay_connection` (selection.rs) asserting NON_NULL→LIST→NON_NULL→OBJECT `WorkspaceInvitation` on `__type("Query")`, matching the reference's `edges`-rejection. Flip-prove in window. |

## BLOCK B — session cookie: RESOLVED as two pins + an origin gate (2026-12-05)

The reference's GraphQL carriers on `/metadata` emit ZERO `Set-Cookie`: `signIn`,
`getAuthTokensFromLoginToken`, `signOut` each answer 200 with the token in the body
and `setCookieCount=0` (`session-cookie/reference-cookie-behaviour.json`). The cookie
writer is therefore DROPPED — the port already never sets a cookie on this plane.

Two-sided evidence + the two pins:

- **(a) no-cookie-on-success** — `the_metadata_sign_in_success_response_carries_the_token_in_the_body_and_no_session_cookie`
  (metadata/api.rs tests). The carrier path builds every frame through
  `graphql_json_response`, which sets only CONTENT_TYPE, so a success answer can never
  carry a Set-Cookie. Matches reference-cookie-behaviour.json `setCookieCount=0`.
- **(b) disallowed-Origin refusal** — `the_sign_in_carrier_refuses_a_disallowed_origin_with_the_reference_forbidden_frame`
  (metadata/api.rs tests), backed by the new
  `carrier_origin_rejection` helper wired into the public-root branch
  (metadata/api.rs:662) for the `signIn` carrier only (the one measured carrier).
  Reference frame (`session-cookie/reference-origin-refusal-frame.json`):
  `data:null`, `code:FORBIDDEN`, `subCode:FORBIDDEN_EXCEPTION`,
  `userFriendlyMessage:"You do not have permission to perform this action."`,
  `message:"Request origin is not allowed to receive a session cookie"`
  (`auth/session.rs:23 SESSION_COOKIE_ISSUE_FORBIDDEN_MESSAGE`). The gate calls the
  auth-lane `is_request_allowed_to_receive_session_cookie` (pub) — no auth/** file is
  written. Re-probe with `python3 session-cookie/probe-origin-frame.py`.

Only `signIn` is gated: the disallowed-Origin frame was measured for that carrier;
the exchange carriers (`getAuthTokensFromLoginToken`, the family-A roots) take origin
as a GraphQL ARGUMENT (`assert_origin_serves_workspace` → "Workspace not found") — a
different check, not the session-cookie gate, so they are untouched. Flip-prove both
pins in-window (drop the gate → the refusal pin goes red).

## DIFFER op-extra fix — behaviour probe + anchor de-mis-anchoring (2026-12-05)

Scoped carve-out on `rust/tools/api-surface-diff.py`, ONLY the core op-extra/op-missing
scoring and its anchor derivation (coordinator decision 3, condition ii).

**Behaviour probe** — `reference_serves_core_root` (read-only `post`, never a write):
a port-only core root is scored op-extra only when the reference is PROVEN not to serve
it (a live `Cannot query field "<op>"`). A root hidden from `__schema` but actually served
(the `search` publication gap) is dropped. `core_op_extra_decision(derived, serves)` is the
pure gate (derived stays; served→drop; None/inconclusive stays). Live premise
(`op-extra-placement/reference-core-behaviour.json`, read-only :3001 sign-in then /graphql):

| root | reference /graphql answer | served? |
| --- | --- | --- |
| search | `Field "search" argument "limit" ... required` (no "Cannot query field") | YES → suppressed |
| recordPermissions | `Cannot query field "recordPermissions" on type "Query"` | no → stays |
| createFileUpload | `Cannot query field "createFileUpload" on type "Query"` | no → stays |
| completeFileUpload | `Cannot query field "completeFileUpload" on type "Query"` | no → stays |

→ op-extra family **4 → 3** (search removed), exactly one row. The other 19 rows + the
family counts are unchanged by design (the probe only suppresses a root the reference
serves); a full `measure-batch-ledger.sh` confirms the identical-inventory in-window.

**Anchor fix** — `line_for` returned the FIRST arbitrary literal hit for the op token
before the surface fallback, so a core op-extra row landed on an unrelated file (the
ledger showed `metadata/builders.rs:96`; on this tree the token `search` first hits my
own `selection.rs:18244`). Now a `core` op-missing/op-extra row short-circuits to
`ANCHORS["core_sdl"]` = `query/entry/schema.rs:254` (the core SDL declaration the port
builds), attributed by surface/family, never a stray literal. This is an ANCHOR-column
correction, not a row-count change.

**Selftest rc=0 (offline, Python-only, no build):** `--introspection-selftest` now also
asserts `core_op_extra_decision` suppresses a served-but-hidden root / keeps absent +
inconclusive + derived, and that `line_for(None,"search","op-extra","core") == core_sdl`
with no `builders.rs`. `--route-selftest --enum-selftest --dispatch-clear-selftest
--differ-fidelity-selftest` all still rc=0. (`--deprecation-selftest` is rc=1 on this
tip for a pre-existing registry-count drift — untouched by this change, condition ii.)

## BLOCK B — session cookie (prep)

metadata/api has zero `Set-Cookie`; every Family-A/B anonymous refusal above came
back `setCookie=no` (a refused call sets none, as expected). The reference's cookie
attributes can only be read from a **successful** auth answer, which needs valid
credentials — deferred to the window / creds check. `session::issue_session_for_token_pair`
is the writer already used by the REST `exchange_token` (auth/sso.rs).
