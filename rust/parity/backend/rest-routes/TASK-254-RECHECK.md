# Task #254 recheck — the `user_workspace_id` decode failure is already fixed on main

Measured 2026-12-03 from the rest-routes lane (branch tip `d9957c6c`). No cargo was run for this
finding; the evidence is one live request against the port and read-only `SELECT`s against
`nudge_ui_parity` on :5444.

## What was reproduced

Instrument: `curl -sS -X POST http://127.0.0.1:3000/metadata` with a freshly minted port token
(`rust/tools/mint-port-token.py http://127.0.0.1:3000 /tmp/nudge-token-3000-recheck.json`, workspace
`225e7928-607e-438c-b6c2-950a7b675206`, user `e0b86d82-abdf-41cb-81b5-e09f2cb30ed6` = `probe@local.test`).

| document | answer |
| --- | --- |
| `query{currentUser{id}}` | 200, `data: null`, `INTERNAL_SERVER_ERROR` — `error occurred while decoding column "user_workspace_id": unexpected null; try decoding as an \`Option\`` |
| `query{currentUser{id email}}` | same |
| `query{currentUser{firstName}}` | same |
| `query{currentUser{id name email}}` | different failure: `Cannot query field "name" on type "User"` (`GRAPHQL_VALIDATION_FAILED`) — the decode error is reached only once the selection is valid |

Raw body kept at `/tmp/254-currentuser.json` (error text only, no credential).

## The server that produced it predates the fix

`/bin/ps -o args= -p 21317` for the process listening on :3000 answers
`/tmp/nudge-target-envelope/debug/nudge-server`, started `Thu Dec 3 06:15:07 2026` local. The fix
commit is `e9de35a6` "Scope and harden the currentUser member role read", dated `2026-12-03
09:22:00 +0700`. So the binary that answered was built ~3 h before the fix existed, and the failure is
a stale-instrument artifact, not a defect of the current tree.

Proof the fix is in the tree this lane builds on:

- `git merge-base --is-ancestor e9de35a6 origin/main` → true; same against lane HEAD `d9957c6c` → true.
- `rust/crates/server/src/metadata/api/handlers.rs:1995` now reads `user_workspace_id: Option<Uuid>`
  inside `MemberRoleOwnerRow`.
- `rust/crates/server/src/metadata/api/handlers.rs:2038-2041` — the batch role read carries
  `WHERE rt."isSystemSideEffect" = false AND rt."workspaceId" = $1`, i.e. the cross-workspace scan that
  `rust/parity/error-transport/README.md:515-516` still lists as open is gone.
- The `MEMBER_ROLE_BATCH_SQL` constant named in that README no longer exists anywhere in
  `rust/crates/server/src`.
- Two tests were added with it: `the_current_user_answers_when_the_workspaces_role_target_has_no_owner`
  and `the_current_user_member_roles_are_scoped_to_the_callers_workspace`, plus the capture set under
  `rust/parity/current-user-fix/`.

## The DB condition is still live, which is why the fix had to be in code

```
select id, "workspaceId", "roleId", ("userWorkspaceId" is null)
from core."roleTarget" where "userWorkspaceId" is null;
```

against `postgres://postgres@127.0.0.1:5444/nudge_ui_parity` returns exactly one row:
`31dbf99f-ee65-4b03-8653-a4d64270ec68 | 7314bbe4-f513-487e-92d3-4f96202edb0d |
963921b8-fe81-49ee-be3c-30405549fec4 | t` — the same orphan grant recorded in
`rust/parity/error-transport/README.md:495-498`. Separately, `core."userWorkspace"` holds no NULL
`userId` (0 of 29 rows) and no soft-deleted rows, so the reported "row NULL thật không" answer is: the
NULL is in `roleTarget.userWorkspaceId`, not in the membership row, and it belongs to a *different*
workspace than the caller's.

## Consequence for the task graph

- #254 should not gate #228 on the current tree. Any block claim that cites the live decode error must
  first say which binary answered; a capture against `:3000` today is not evidence about `main`.
- Re-verifying "the app shell renders against `nudge_ui_parity`" still needs a server built from the
  current tree, which is the same rebuild the #250 capture needs (`/tmp/rest-routes-livecheck.sh`).

## Corroboration already in the tree

`rust/parity/current-user-fix/` carries the fix lane's own two-sided capture against a rebuilt port, so
the closing evidence does not depend on this recheck:

| file | origin | verdict field |
| --- | --- | --- |
| `2026-12-03-port-before.json` | `http://localhost:3051` | `data:null` with `['INTERNAL_SERVER_ERROR']` |
| `2026-12-03-port-after.json` | `http://localhost:3051`, rebuilt | `answered a currentUser object`, response keys `['data']` |
| `2026-12-03-reference.json` | `http://127.0.0.1:3001` | `answered a currentUser object`, response keys `['data']` |

`rust/parity/current-user-fix/README.md:24-26` states the same before/after pair, and `:78` records that
the fix also cured a test that was already failing on the shared harness database.
