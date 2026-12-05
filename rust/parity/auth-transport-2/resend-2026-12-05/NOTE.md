# `/auth/workspace-invitations/resend` closed — the carrier calls the same handler (2026-12-05)

Lane: `feature/auth-transport-2`. Row: `rust/UI_PARITY.md:6990`, anchored
`rust/crates/server/src/auth/account_tokens.rs:62` on the pre-drop tree.

## 1. Reference contract — `ref-resend-2026-12-05.txt`

Read-only against `http://127.0.0.1:3001`: introspection plus `resendWorkspaceInvitation` called with
a freshly generated uuid that cannot match any `core.appToken` row, so the invitation is never found
and nothing is written or emailed.

```
REF mutation resendWorkspaceInvitation(appTokenId: String!) -> SendInvitations
REF SendInvitations = { success: Boolean!, errors: [String!]!, result: [WorkspaceInvitation!]! }
REF WorkspaceInvitation = { id: UUID, email: String, roleId: UUID, expiresAt: DateTime }
REF dead-appTokenId (authed) -> code INTERNAL_SERVER_ERROR, message "Invalid appToken"
REF dead-appTokenId (anon)   -> code UNAUTHENTICATED / subCode UNAUTHENTICATED "Missing authentication token"
```

Siblings measured in the same pass, because they gate the other three rows of this file:
`sendInvitations(emails: [String!]!, roleId: UUID)`, `findWorkspaceInvitations`,
`deleteWorkspaceInvitation(appTokenId: String) -> String`, `getApiKeyRoles`, `createApiKey(input:
CreateApiKeyInput)`, `generateApiKeyToken(apiKeyId: UUID!, expiresAt: String)`, `revokeApiKey(input)`
are all **declared** on the reference; on the port, `sendInvitations`, `findWorkspaceInvitations`,
`deleteWorkspaceInvitation`, `createApiKey`, `generateApiKeyToken`, `revokeApiKey` and
`getApiKeyRoles` exist only as `STUB_ROOTS` entries
(`metadata/api/service.rs:12361`, 341 rows) with **no dispatch arm** before the stub fallthrough at
`metadata/api/handlers.rs:268`. `acceptWorkspaceInvitation` is not even declared.

## 2. Port pair — `port-resend-2026-12-05.txt`, replay `probe-port-resend.py`

One boot, one ACCESS token, both surfaces asked the same inputs.

```
PORT POST /auth/workspace-invitations/resend {dead-uuid}  -> 403 {"statusCode":403,"messages":["Invalid appToken"],"error":"INVALID_INVITATION"}
PORT { resendWorkspaceInvitation(dead-uuid) }             -> code INTERNAL_SERVER_ERROR / subCode INVALID_INVITATION / "Invalid appToken"
PORT POST … {non-uuid}                                    -> 422 text/plain "Failed to deserialize the JSON body … UUID parsing failed"
PORT { resendWorkspaceInvitation("not-a-uuid") }          -> code INTERNAL_SERVER_ERROR, message invalid input syntax for type uuid: "not-a-uuid"
PORT { resendWorkspaceInvitation(dead-uuid) } anonymous   -> UNAUTHENTICATED / UNAUTHENTICATED "Missing authentication token"
PORT POST … anonymous                                     -> 401 {"statusCode":401,"messages":["Missing authentication token"],"error":"UNAUTHENTICATED"}
```

Against the reference: message and code agree on the authed dead-token leg
(`INTERNAL_SERVER_ERROR` + "Invalid appToken") and the anonymous leg agrees exactly
(UNAUTHENTICATED). Two transport differences are recorded rather than fixed here because they live in
the carrier, which the meta-converge lane owns: the port adds `subCode: INVALID_INVITATION` where the
reference sends no subCode, and the un-parseable-uuid case reaches the metadata root as a Postgres
message while REST answers a 422 deserialization body.

## 3. Why the drop loses nothing

`metadata/api/handlers.rs:1582` `resend_workspace_invitation_root` is a **wrapper around the REST
handler itself**:

```rust
let axum::Json(payload) = crate::auth::account_tokens::resend_workspace_invitation(
    axum::extract::State(ctx.state.clone()),
    auth.clone(),
    axum::Json(crate::auth::account_tokens::AppTokenIdInput { app_token_id }),
)
```

so the implementation stays `pub(crate)` and stays compiled; only the registration goes. The handler
also issues no session cookie (`SET_COOKIE` appears in `auth/routes.rs`, `two_factor.rs`,
`sso.rs`, `workspace_lifecycle.rs` — never in `account_tokens.rs`), which is what makes this row
droppable while the token-issuing rows are not.

## 4. Edits

* `auth/account_tokens.rs`: the `.route("/auth/workspace-invitations/resend", post(resend_workspace_invitation))`
  registration deleted; the other three invitation registrations untouched.
* Pin `the_resend_invitation_flow_is_routed_on_the_metadata_plane_only` (`account_tokens.rs:2027`):
  no `/auth/workspace-invitations/resend` literal in the router region, the dispatch arm still present
  verbatim in the tracked `../metadata/api/handlers.rs` (`"resendWorkspaceInvitation" if !ctx.is_query
  => resend_workspace_invitation_root`), and the shared implementation still declared.
* `the_invite_hash_flows_are_routed_on_the_metadata_plane_only` (`:2023`): its registration census now
  reads `3`. That pin counts `.route(` literals, so re-adding the path turns it red **in addition to**
  the new pin; it is outside the flip filter `flow_is_routed_on_the_metadata_plane_only` only because
  its name is plural (`flows_are_routed`), which keeps the flip's red set to one leg.
* `tools/e2e/account-tokens.inc.sh:235` migrated to `md_resend_invitation "$AT_SECOND_ID"` with the
  same two decisions kept — `"success":true` and the DB-side proof that the invitation token rotated
  (`core.appToken.value` changes, and the old token is then rejected by `/auth/workspace-invitations/accept`).
  It is the only caller of the dropped path anywhere in `rust/crates` or `rust/tools`.

## 5. Flip

FLIP C in `../pins-flip-2026-12-05/flip.sh` re-adds the registration on its own surviving handler.
**Measured**: `FLIP_C rc=101 failed_lines=1 result_lines=1`, the single FAILED leg is
`auth::account_tokens::tests::the_resend_invitation_flow_is_routed_on_the_metadata_plane_only`,
`test result: FAILED. 4 passed; 1 failed; 2670 filtered out`, RESTORE_C `cmp=byte_identical` and
`resend_literals_in_account_tokens_router=1` (`flip-2026-12-05.log:45`, `:58`). The plural
`the_invite_hash_flows_are_routed_on_the_metadata_plane_only` census pin does not match the flip
filter (`flows_are_routed` ≠ `flow_is_routed`), so its `3`-literal assertion is covered by the wider
`cargo test -p nudge-server --lib -- auth::` module run instead.
