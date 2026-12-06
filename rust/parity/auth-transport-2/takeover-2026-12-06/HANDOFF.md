# HANDOFF — rest-route-extra closure is gated on a /metadata session-cookie carrier

## Bottom line

All 10 remaining rest-route-extra paths are genuine extras (two-sided this run: the reference 404s
each path on GET and POST, and serves the operation only as a GraphQL root). But **closing them is not
a route deletion** — it requires re-homing the port's session-cookie issuance onto `/metadata` to match
the reference, and that code lives in `rust/crates/server/src/metadata/api.rs` + `metadata/api/handlers.rs`,
which this lane does not own. No route was deleted because deleting one while the auth-e2e session legs
still need a cookie-issuing `/metadata` carrier would red the battery (and the canonical gate is live, so
I cannot run the battery to verify a blind migration).

## The decisive measurement (the brief did not have this)

`rust/parity/coordinator/briefs-2026-12-06.md:41` maps each path to a GraphQL carrier root but says
nothing about the session cookie. Measured on the live reference this run
(`session-cookie-transport.md`): the reference issues/clears `twenty-session` **on `/metadata` when the
`x-twenty-session-cookie: 1` opt-in header is present** — `signIn` and `getAuthTokensFromLoginToken`
both return `Set-Cookie: twenty-session=...; Path=/; HttpOnly; SameSite=Lax`. The port issues that cookie
**only** from its REST routes (`auth/routes.rs`, `auth/workspace_lifecycle.rs:902,1459,1567,1572`);
the port `/metadata` never appends `Set-Cookie` (only origin-gates at `metadata/api.rs:1308`).

So the port and reference agree on the *token-in-body* part (both carriers return it) but the port has
no `/metadata` cookie path — the battery's session legs depend on the REST routes for that.

## Per-path decision + what unblocks it

| path | carrier (reference) | cookie on carrier? | closure needs |
| --- | --- | --- | --- |
| /auth/tokens | getAuthTokensFromLoginToken | YES (issues) | metadata cookie carrier + migrate auth-e2e.sh:462,499,521 + at_capture/imp_post callers |
| /auth/token | renewToken | YES (rotates) | same; migrate auth-e2e.sh:480,485,529 |
| /auth/sign-out | signOut | YES (clears) | same; migrate auth-e2e.sh:539 |
| /auth/workspace | signUpInNewWorkspace | YES (issues, wl:1459) | metadata cookie carrier + migrate bearer legs (wl 16-35) |
| /auth/workspace/activate | activateWorkspace | no | bearer-only: migrate wl 53,57 to `activateWorkspace` root (already dispatched, handlers.rs:296) |
| /auth/impersonate | impersonate | no | bearer-only: migrate wl 76-124 + imp 59 to `impersonate` root (handlers.rs:297) |
| /auth/impersonation/tokens | impersonate | YES (issues, wl ~1459 range) | metadata cookie carrier + migrate wl 106, imp 64 |
| /auth/stop-impersonation | stopImpersonation | YES (clears, wl 1567) | metadata cookie carrier + migrate wl 99,102,156 |
| /auth/workspace-invitations | sendInvitations (+findWorkspaceInvitations) | no | bearer-only: add md helper + migrate at 179-271; verify status→error-code mapping vs reference |
| /auth/workspace-invitations/accept | checkWorkspaceInviteHashIsValid (Query) | no | **semantic gap**: query validates only; REST accept performs the join. Find the reference's true accept root before swapping. |

Two rows (`/auth/workspace/activate`, `/auth/impersonate`) plus `/auth/workspace-invitations` are
bearer-only and could close with an owned-files leg migration + pin flip. I did not do them blind
because (a) their legs establish their bearer credential through `/auth/tokens`, which is not yet
re-homed, and (b) I cannot run the battery under the live gate to prove the status→GraphQL-error-code
remapping and the accept-flow equivalence two-sided.

## What to route

1. **Prerequisite (metadata lane / core-transport):** add the opt-in session-cookie carrier to the
   port `/metadata` for signIn/getAuthTokensFromLoginToken/renewToken/signOut/impersonate/workspace,
   matching the reference's cookie attributes (`Path=/; HttpOnly; SameSite=Lax`, 1970-epoch clear on
   sign-out). This is the key that turns 6 of the 10 rows from "blocked" into a route deletion.
2. **This lane then does:** delete the registrations + dead handlers + dead DTOs, flip the pins
   (`routes.rs::a_dropped_auth_path...` + a per-path `assert_cannot_route_frame` + a metadata-plane-only
   source pin) and migrate the battery legs + `measure-batch-ledger.sh` expectations.
3. **accept row:** confirm the reference's accept root two-sided before treating the Query mapping as a
   clean swap (likely a CEILING if the reference has no equivalent perform-accept mutation).

## Evidence in this run (all two-sided, live reference)

- `REFERENCE-WITNESS.md` — token minted + countable probe (`currentUser{id}` → real id), the 10-pair 404
  frame table, the introspected carrier roots (all present).
- `ref-frames.json` — the reference answering GET+POST for each of the 10 paths (20 entries, all 404).
- `session-cookie-transport.md` — reference opt-in cookie captures vs the port's static cookie sites.
- `rest-route-extra-inventory.md` — route table, methods, frontend/battery caller census per path.
- `carrier-root-map-2026-12-06.md` (inherited) — reference argument lists, re-confirmed this run.

Reference read-only throughout (no writes/seeds beyond the sanctioned auth-only mint/probe flow).
