# currentUser over /metadata — decode + scoping fix

Two-sided evidence for the `currentUser` root returning HTTP 200 with `data: null` on the port
while the reference returns a User object for the same token and the same selection.

## Why this needed a live capture

Nothing about the defect is visible in introspection. `currentUser` and its `workspaceMembers`
subselection have identical field names, order and nullability on both planes; the port's failure
is a row-decode error raised while building the answer, not a schema difference. The API-surface
differ therefore reports zero rows for it in both directions, and only a request against a running
server distinguishes the sides.

`capture-current-user.py` sends one query with the full `workspaceMembers { ... roles { id label } }`
selection, which both planes accept, and records `httpStatus`, the response, and a verdict of
either `answered a currentUser object` or `data:null with ['INTERNAL_SERVER_ERROR']`. Tokens are
never written out: long strings are shortened and any `token`/`passwordHash`/`secret` key is
replaced, with `message` left whole because the constraint text is the evidence.

## Artifacts

| file | side | state |
| --- | --- | --- |
| `2026-12-03-port-before.json` | port on `http://localhost:3051` | `data: null` + `error occurred while decoding column "user_workspace_id": unexpected null; try decoding as an \`Option\`` |
| `2026-12-03-reference.json` | reference on `http://127.0.0.1:3001` (read-only) | answered `currentUser` with three `workspaceMembers`, each carrying its `roles` |
| `2026-12-03-port-after.json` | port on `http://localhost:3051`, rebuilt | answered `currentUser`, member rows and role labels present |
| `2026-12-03-db-evidence.json` | `nudge_ui_parity`, read-only SELECT | column nullability, the row census, the poison row's identity |

## Cause

`metadata/api/handlers.rs::workspace_member_rows` fetched `core.roleTarget` with no `workspaceId`
bind, and decoded `rt."userWorkspaceId"` into a non-`Option` `Uuid` on `MemberRoleOwnerRow`. The
column is nullable (`YES` in `information_schema.columns`), so any tenant's ownerless role target
made `fetch_all` fail for every caller in every workspace: the error surfaced before the per-member
filter could discard the row.

Two independent defects, therefore two parts to the fix:

1. **Scoping** — the unscoped fetch reads all 14 tenants' role targets to answer one workspace's
   member list. The sibling `userWorkspace` join in the same function already binds
   `uw."workspaceId" = $1`, and `events/acl.rs:110-118` binds `rt."workspaceId" = $1` for the same
   table, so the scoped form is the existing idiom rather than a new one.
2. **Decoding** — scoping alone does not fix it. `insert_webhook_role_target` (called by
   `create_webhook` and `update_webhook`) writes a role target into the caller's *own* workspace with
   `userWorkspaceId` omitted and `isSystemSideEffect` copied from the bound role, so a workspace that
   has a plain webhook role also holds an ownerless row. `user_workspace_id` becomes
   `Option<Uuid>`, matching the nullable column and the `WorkspaceMemberListRow.user_workspace_id`
   field the predicate compares against, and the predicate keeps requiring the role to have an owner
   so an ownerless row cannot attach to a member whose `userWorkspace` row is missing.

## Regression tests

`metadata/api/service.rs::db_tests` already exercises this exact path
(`the_current_user_lists_carry_the_workspace_members`), so the two new tests live beside it and
reuse its `create_workspace` / `add_user_to_workspace` / `run_query_with_auth` helpers. Each names
the constraint that must fire, and each seeds the state the assertion is about rather than asserting
on an absent row:

- `the_current_user_answers_when_the_workspaces_role_target_has_no_owner` — an ownerless role target
  in the caller's own workspace, which is what `create_webhook` writes;
- `the_current_user_member_roles_are_scoped_to_the_callers_workspace` — a role target in a foreign
  workspace that points at the caller's `userWorkspace` id, which only the `workspaceId` bind can
  exclude (it decodes cleanly, so this test stays meaningful even after the `Option` half lands).

Both were measured red against the pre-fix build (`RED_RC=101`, 2 failed) and green after it. Each leg
was then isolated so neither test is carried by the other:

| build | no-owner test | scoping test |
| --- | --- | --- |
| pre-fix | red — the member query answers `data: null` with the decode message | red — same message |
| `Option` only, `workspaceId` bind removed | green | red — the caller's member comes back as `[{label: "Member"}, {label: "Foreign admin"}]` |
| both parts | green | green |

The middle row is the reason both halves are needed. Without the bind the leak is not only a crash: a
role target owned by another workspace, pointing at a `userWorkspace` id in this one, attaches its role
to this workspace's member row.

The fix also cures a test that was already failing on the shared harness database before this lane
touched it. `the_current_user_lists_carry_the_workspace_members` (main's own test) is red against the
pre-fix binary in a database holding 17 ownerless non-system-side-effect role targets left by other
suites' fixtures — the same cross-tenant coupling, reached from a test that never inserts one. It is
green against the fixed build with no change to its assertions.
