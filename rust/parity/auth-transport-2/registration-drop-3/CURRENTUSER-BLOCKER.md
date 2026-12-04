# `/auth/me` → metadata `currentUser`: why this row is not closeable from my side (2026-12-04)

Same tree as `NOTE.md` (`61a50e2b`). Root name you asked for: **`currentUser`**. It is not a
`STUB_ROOTS` fall-through — `metadata/api/handlers.rs:250` dispatches it (`"currentUser" if
ctx.is_query => current_user(ctx)`), so no metadata edit is needed to make the root exist. What
blocks the caller move is the workspace claim, measured on a lane boot (`:3067`, `nudge_ui_parity`):

```
metadata-currentuser-seeded.txt
  signIn (metadata)  accessToken_len=427
  POST /metadata  currentUser { id email currentUserWorkspace { id } }
    -> FORBIDDEN "Could not retrieve workspace ID"     # metadata/api.rs:406
  REST GET /auth/me (still registered) with the same token -> 200, body has "user"

metadata-currentuser-probe.txt   (throwaway user, workspace linked via core.userWorkspace)
  verifyEmailAndGetLoginToken -> loginToken 468, getAuthTokensFromLoginToken -> access 590
  POST /metadata currentUser { id } / { id email } / { id currentUserWorkspace { id } } / { id firstName }
    -> all INTERNAL_SERVER_ERROR: relation
       "workspace_8wnd06vatuaidggg8qmih0d4n.workspaceMember" does not exist
  REST GET /auth/me with the same token -> 200
```

Two independent reasons, neither of them in my write set:

1. `AuthContext.workspace_id` is `None` for the token the metadata plane mints
   (`auth/middleware.rs:78`/`:98` read `workspaceId`/`sub` claims only for the branches at `:84`, and
   `token_pair_node` hands the caller `accessOrWorkspaceAgnosticToken`, whose name is the claim
   problem). So the parity caller cannot reach `current_user` without a workspace-bearing token.
2. Even with a workspace-bearing token (my seeded verify-email path), the metadata `currentUser` body
   queries the per-workspace schema for `workspaceMember`, and the parity DB's workspace
   `workspace_8wnd06vatuaidggg8qmih0d4n` has no such relation. `SKIP_MIGRATIONS=true` boots inherit
   whatever the fixture seeded, so this is a fixture/DDL scope question.

The REST route itself is live and answers 200, and the reference 404s `/auth/me` — so the row is real
but its close needs a decision from you: either the harness/metadata caller passes a
workspace-scoped token (then `metadata/api.rs:406` stops firing), or `currentUser` grows a
`dispatch_public`-style branch that takes the workspace from the selection, which is the
`metadata/api/**` edit your coordination rule keeps with the metadata lane.

Frontend has no stake in this row: `front-app` has exactly one `/auth/**` literal left
(`auth.rs:387 "/auth/sign-up"`), and `/auth/me` is not among them. Its remaining callers are
harness legs (`auth-e2e.sh` 21 refs per the migration plan) and the differ's own fixtures.
