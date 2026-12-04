# `/auth/me` (route-extra) — the metadata `currentUser` replacement is reachable on BOTH planes

Measured 2026-12-04T14:37Z. Port side = the batch-AV-gated binary `rust/target/debug/nudge-server`
(tip `20ec9439`) booted against `nudge_ui_parity` on `:3071` with `SKIP_MIGRATIONS=true`; reference side
= the live `twenty-ref` on `:3001`, read-only (two queries + one GET, no mutation). No token value is
recorded here — see `probe-currentuser.sh` for how each half was replayed.

## Reference (the contract)

```
POST http://127.0.0.1:3001/metadata   Authorization: Bearer <ref access token>   Origin: <ws subdomain>
  { currentUser { id email currentUserWorkspace { id } } }
    -> 200 {"data":{"currentUser":{"id":"af0aa949-…","email":"parity-probe-…@refhq.test",
             "currentUserWorkspace":{"id":"8da28b93-…"}}}}
  same query + "x-headers-workspaceid: <ws>"  -> identical body
  same query + "x-workspace-id: <ws>"         -> identical body
```

The reference needs no workspace header and no per-workspace `workspaceMember` relation for this
selection: the token alone resolves the workspace, and `currentUserWorkspace` is answered from the core
plane. Header shape is therefore not part of the contract.

```
GET http://ws-…localhost:3001/auth/me   Authorization: Bearer <ref access token>
  -> 404 application/json; charset=utf-8  {"message":"Cannot GET /auth/me","error":"Not Found","statusCode":404}
```

So the row is real: the reference has no `/auth/me`, the port answers 200 (measured below).

## Port (the gated binary, parity token)

```
POST http://127.0.0.1:3071/metadata   Authorization: Bearer <parity access token>
  { currentUser { id } }                                        -> 200 data, id=ff08cabf-…
  { currentUser { id email } }                                  -> 200 data, email=ledger@local.test
  { currentUser { id email currentUserWorkspace { id } } }      -> 200 data, ws=4414471e-…
GET  http://127.0.0.1:3071/auth/me                              -> 200
```

Decoded claim sets (keys only, values not recorded):

```
reference ACCESS token: authProvider exp iat isImpersonating sub type userId userWorkspaceId workspaceId workspaceMemberId
port      ACCESS token: authProvider exp iat isImpersonating sub type userId userWorkspaceId workspaceId
```

## What this decides

`metadata/api.rs:406` ("Could not retrieve workspace ID", FORBIDDEN) is **not** a metadata-plane defect
and needs no `dispatch_public`-style branch, so the row does not belong to the metadata lane:

1. The port's own workspace-scoped ACCESS token satisfies `currentUser` on all three selection shapes —
   including the nested `currentUserWorkspace` the auth capture reported as
   `relation "workspace_8wnd…​.workspaceMember" does not exist`. That failure came from the *throwaway*
   user it provisioned through `verifyEmailAndGetLoginToken`, whose workspace has no per-workspace
   schema; it is a fixture-shape artifact, not a product behaviour. The carrier move only needs a caller
   holding a workspace-bearing token, which is what `signUp`/`signIn` already return.
2. The token the lane probed with is the one named in `token_pair_node` —
   `accessOrWorkspaceAgnosticToken`. `auth/middleware.rs:78`/`:98` read only `workspaceId`/`sub`, so a
   workspace-agnostic token legitimately has no claim to read. Passing the workspace-scoped access token
   (or the `accessTokenForCurrentWorkspace` equivalent the pair already mints) is the caller-side fix,
   inside `auth/**` + the harness legs, with no `metadata/api/**` edit.

Frontend stake is already nil per the lane's own census (`front-app` keeps one `/auth/**` literal,
`auth.rs:387 /auth/sign-up`); the remaining callers are `auth-e2e.sh` legs and the differ fixtures, both
in the auth lane's write set.
