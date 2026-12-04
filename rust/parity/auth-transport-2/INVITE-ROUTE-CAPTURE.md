# Invite route capture after the transport change (2026-12-04)

Server: this worktree's own build on `:3068` (`BIN_BUILD_RC=0` from `/tmp/dom2-auth.log`),
serving this worktree's `trunk` bundle (`TRUNK_RC=0`). Ports: `:3067` runs the pre-change build
with main's bundle and is used as the control.

## Wire legs on the new build

```
HEALTH={"status":"ok","info":{},"error":{},"details":{}}
SHELL_GET=200                                     GET /invite/x (app shell still served)
REMOVED /auth/workspace-from-invite-hash -> 404
REMOVED /auth/workspace-invite-hash-valid -> 404
KEPT    /auth/verify-email -> 403                 control: a retained /auth POST still routes
ROOT_HAS_DISPLAYNAME=1  ROOT_BYTES=115            findWorkspaceFromInviteHash with a real hash
```

The two `404`s are the route-removal proof the differ also sees statically. The `KEPT` leg matters:
without it a blanket `404` reading could hide a dead server, which is exactly what happened on the
first attempt at this capture (`/tmp/dom-auth.log` shows every leg returning `000` because the
process exited with `missing required environment variable: PG_DATABASE_URL` — sourcing
`/tmp/nudge-server.env` in `sh` without `set -a` never exported it).

## Browser legs

Loading `http://127.0.0.1:3068/invite/<hash>` with the migrated bundle produced:

- one recorded `POST /metadata -> 200`, and no request to any `/auth/*` path (28 requests total);
- the same request the component builds, replayed from the page context, answers
  `{"data":{"findWorkspaceFromInviteHash":{"id":"<uuid>","displayName":"My Workspace"}}}` at HTTP 200
  with `segLen=36`, i.e. the full hash reaches the root and the selection resolves;
- the built bundle contains `findWorkspaceFromInviteHash` and zero occurrences of
  `workspace-from-invite-hash` or `workspace-invite-hash-valid`, so the REST literals are gone from
  the shipped client, not merely from the source.

## What the DOM leg does NOT show, and why

After the lookup the route lands on `/welcome` (the `INVALID_LINK_TARGET` branch, which renders
"Welcome, <name>." and the email form). That is **not** attributable to this change: the control run
against `:3067`, which serves main's pre-change bundle against the same database and the same hash,
reaches `/welcome` as well. A `window.fetch` probe installed through the navigation's init script
captured no `/metadata` call on either build, so the redirect happens in the client before the
lookup resolves in this headless dev-server context (no workspace domain, no session, no cookie
scope). `localStorage` was empty on the target origin, so no stale bearer explains it either.

Because the two builds behave identically at the DOM level, this lane reports the invite route as
**wire-proven and DOM-neutral**: the transport change is proven by the `404`/`200` legs, the e2e legs
and the pins, and no DOM improvement or regression can be claimed from this environment. A DOM-grade
claim needs the app served behind a workspace domain, which is outside this lane's ports.
