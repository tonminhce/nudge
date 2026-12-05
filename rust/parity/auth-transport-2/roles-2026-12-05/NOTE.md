# `/auth/roles` closed — the metadata root carries the payload **and** the API-key guard (2026-12-05)

Lane: `feature/auth-transport-2`. Row: `rust/UI_PARITY.md:6999`, anchored
`rust/crates/server/src/auth/routes.rs:27` on the pre-drop tree.

## 1. Why this one looked blocked and is not

`tools/build-rest-route-artifact.py:82` records the rationale "the reference has no REST roles route
**and no root roles operation for this payload**", and the old carrier map filed `/auth/roles` as
`NO_EQUIVALENT` (`rust/parity/batch-aw/auth-me-309/carrier-map-v2.txt:42`) while an earlier map said
`getRoles(query)=METADATA_REAL` (`carrier-map.txt:25`). The live reference decides it, and the second
claim holds — tooling owner should repoint that rationale line:

```
REF { __schema { queryType { fields } } } -> getRoles args=[] -> [Role!]!   (also getApiKeyRoles, getRole(id: UUID), agentChatChannelRoles)
REF Role = 27 fields: id universalIdentifier applicationId label description icon isEditable
     canBeAssignedToUsers canBeAssignedToAgents canBeAssignedToApiKeys workspaceMembers agents apiKeys
     canUpdateAllSettings canAccessAllTools canAccessAllAgentChatChannels canReadAllObjectRecords
     canUpdateAllObjectRecords canSoftDeleteAllObjectRecords canDestroyAllObjectRecords permissionFlags
     objectPermissions fieldPermissions rowLevelPermissionFieldPermissions rowLevelPermissionPredicates
     rowLevelPermissionPredicateGroups rowLevelPermissionRules
REF { getRoles { id label description icon isEditable canBeAssignedToUsers canAccessAllTools canUpdateAllSettings } }
     -> 200, 2 rows: Admin{canAccessAllTools:false, canUpdateAllSettings:true} Member{…:false}
REF anonymous { getRoles } -> UNAUTHENTICATED / UNAUTHENTICATED "Missing authentication token"
REF GET /auth/roles -> 404 application/json "Cannot GET /auth/roles"
```

Capture: `ref-roles-2026-12-05.txt`, replay `probe-ref-roles.py` (introspection + authenticated
Query only — a Query writes nothing).

## 2. Port pair on one boot — `port-roles-2026-12-05.txt`, replay `probe-port-roles.py`

Boot of this lane's binary on `:3000` against `nudge_ui_parity`, ACCESS token minted on the metadata
plane (590 chars).

```
PORT GET /auth/roles (ACCESS)      -> 200 {"roles":[{"id":"60e37be9…","label":"Admin"},{"id":"a2f9d57d…","label":"Member"}]}
PORT { getRoles { 8 scalars } }    -> 200 2 rows, Admin{canAccessAllTools:false, canUpdateAllSettings:true} — field-for-field the reference's shape
PORT { getRoles { id label } }     -> 200 same ids/labels as the REST payload
PORT anonymous { getRoles }        -> UNAUTHENTICATED / UNAUTHENTICATED   (matches the reference)
```

The REST payload is a strict subset (`id`, `label`) of what the root answers, so nothing the route
served is lost. The rows themselves agree with the reference on every field measured.

## 3. The decisive leg: the API-key guard does not need the REST route

`/auth/roles` was not only a roles read — `tools/auth-e2e.sh` used it as the probe for the api-key
guard (valid → 200, revoked → 403 `This API Key is revoked`, expired → 403 `This API Key is expired`).
Those assertions are the reason a naive drop would weaken the suite, so they were measured before the
edit, on a live key created and revoked on the port's own database:

```
PORT POST /auth/api-keys            -> 201 (id present)
PORT POST /auth/api-keys/token      -> 200 token_len=444
KEY  REST /auth/roles (valid)       -> 200 rows
KEY  { getRoles } (valid)           -> 200 rows=2, no error
KEY  { currentUser } (valid key)    -> 200 UNAUTHENTICATED   (a separate, already-pinned behaviour)
PORT POST /auth/api-keys/revoke     -> 200
KEY  REST /auth/roles (revoked)     -> 403 {"statusCode":403,"messages":["This API Key is revoked"],"error":"FORBIDDEN_EXCEPTION"}
KEY  { getRoles } (revoked)         -> code FORBIDDEN / sub FORBIDDEN_EXCEPTION / message "This API Key is revoked"
KEY  { currentWorkspace } (revoked) -> code FORBIDDEN / message "This API Key is revoked"
```

The reference raises the same two strings from its JWT **strategy**
(`twenty-server/src/engine/core-modules/auth/strategies/jwt.auth.strategy.ts:95` and `:102`), i.e. from
the auth layer that guards every surface, not from a controller — so the guard belongs on the
metadata plane, and the port already answers it there. Dropping the REST route therefore moves the
assertions, it does not lose them.

## 4. Edits

* `auth/routes.rs`: `.route("/auth/roles", get(roles))` and `async fn roles(…)` deleted.
* `auth/api_keys.rs`: `pub async fn roles_json(…)` deleted — it had exactly one caller, the handler
  above (`grep -rn roles_json rust/crates` before the edit: `api_keys.rs:300` + `routes.rs:166`).
* Pin `the_roles_flow_is_routed_on_the_metadata_plane_only` (`auth/routes.rs:388`): the router region
  carries no `/auth/roles` literal, the product region no `async fn roles(`, `api_keys.rs` no longer
  declares `fn roles_json(`, and the carrier survives — `"getRoles"` and `super::roles::dispatch`
  still present in the tracked `../metadata/api/handlers.rs` (arms at `:226`-`:237`).
* Harness legs moved to the carrier and made **stronger**, not weaker: `tools/auth-e2e.sh` gains
  `md_get_roles` (`:146`) and the five former `get /auth/roles` legs now also name the error code
  where the REST status used to carry the decision (`graphql_error_code` = FORBIDDEN for revoked and
  expired keys, plus a "reads role rows" value check for the valid-key legs), and
  `tools/e2e/workspace-lifecycle.inc.sh` carries "roles empty before activation" (`"getRoles":[]`),
  "roles after activation" and the `WL_ADMIN_ROLE_ID` extraction on the same root.

## 5. Open risk the suite must answer

`assert_permission_flag(ctx, "ROLES")` guards the root, so the "roles empty before activation" leg
could answer a permission error instead of `[]` for a token whose workspace has no roles yet. That
was not measurable outside the full lifecycle, so the leg keeps its status check plus the `[]` value
check and the pre/post suite run decides. If that leg goes red the answer is **not** to relax it: the
carrier is wrong for that one claim and the row gets re-opened with the guard requirement recorded.

## 6. Flip

Covered by FLIP B in `../pins-flip-2026-12-05/flip.sh` — re-registers `.route("/auth/roles",
get(apps_client_metadata))` (a surviving GET handler, so only the literal changes). **Measured**:
`FLIP_B rc=101 failed_lines=1 result_lines=1`, the single FAILED leg is
`auth::routes::tests::the_roles_flow_is_routed_on_the_metadata_plane_only`, the other four legs
`ok`, `test result: FAILED. 4 passed; 1 failed; 2670 filtered out`, and RESTORE_B `cmp=byte_identical`
with `roles_literals_in_routes_rs=1`. BASELINE and RESTORED both read
`ok. 5 passed; 0 failed` (`flip-2026-12-05.log:3`, `:30`, `:58`).
