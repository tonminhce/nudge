# Auth transport findings (lane feature/auth-transport-2, 2026-12-04)

Measured against main tip `485c92c0` in this worktree. Server built here (`cargo build -p
nudge-server`, `rust/target/debug/nudge-server`) and run on `:3067`; the live reference on
`http://127.0.0.1:3001` was queried read-only (queries plus rejected-by-construction
arguments; no mutation was ever sent to it).

## 1. The port's GraphQL auth plane is mostly a typed stub, so route removal is not parity

`rust/crates/server/src/metadata/api/service.rs:12361` declares `const STUB_ROOTS` with 349
entries. `rust/crates/server/src/metadata/api/handlers.rs:1413-1447` (`dispatch_public`)
implements nine roots and falls through to `anonymous_stub_answer` for every other name; the
authenticated path does the same at `handlers.rs:267`
(`name if super::service::stub_root(name).is_some() => stub_root(ctx).await`).

Resolved against the constants, the only auth roots with a real implementation are:
`signIn`, `checkUserExists`, `currentUser`, `getLoginTokenFromCredentials`,
`getAuthTokensFromLoginToken`, `signOut`, `checkWorkspaceInviteHashIsValid`,
`findWorkspaceFromInviteHash`.

33 of the 35 auth operations named by `rust/tools/build-rest-route-artifact.py` are in
`STUB_ROOTS` — including `signUp`, `renewToken`, the three api-key roots, the five account-token
roots, the five invitation roots, all nine OTP roots, `activateWorkspace`, `impersonate`,
`stopImpersonation` and `getAuthTokensFromSSOExchangeToken`. A stub answers the declared
defaults and proves shape only, so for those 27 rows the REST route is the port's **only**
working implementation. Removing it would move the ledger by 27 rows and turn "reachable over
the wrong transport" into "capability missing", and it would force deleting the `auth-e2e.sh`
legs that prove the behaviour. That is why those rows are reported blocked rather than closed:
closing them needs the roots implemented in `metadata/api/**`, which this lane must not edit.

## 2. Three rows are blocked on the measuring instrument itself

- `/auth/login-token`: called by `rust/tools/api-surface-diff.py:4939` (the `wrong-token-type`
  error battery) and `rust/tools/seed-parity-fixture.py:88`.
- `/auth/tokens`: called by `rust/tools/mint-port-token.py:78` and `rust/tools/nudge-token.py:39`.
- `/auth/impersonation/tokens`: named at `rust/tools/api-surface-diff.py:5389` in
  `known_extra`, which only labels the row (`:5455`) and issues no request — so this row is
  closable once the e2e legs move.

The first two need the coordinator to move the differ and the seeder onto
`getLoginTokenFromCredentials` / `getAuthTokensFromLoginToken` before the routes can go.

## 3. Reference answers for the roots the closed rows migrate onto

| probe (anonymous unless noted) | reference `:3001` | this port `:3067` |
| --- | --- | --- |
| `checkUserExists(email:"not-a-email")` | `{"data":{"checkUserExists":{"exists":false}}}` | errors `INVALID_INPUT` "Email is not a valid email address" |
| `checkWorkspaceInviteHashIsValid(inviteHash:"nope-nope")` | errors "inviteHash must be longer than or equal to 10 characters" `BAD_USER_INPUT` | same message, same code |
| `checkWorkspaceInviteHashIsValid(inviteHash:"doesnotexist123")` | `{"isValid":false}` | (root implemented, same path) |
| `findWorkspaceFromInviteHash(inviteHash:"doesnotexist123")` | errors "Workspace does not exist" subCode `INVALID_INPUT` | same message, same subCode |
| `signOut` (mutation) | `{"data":{"signOut":true}}` | `{"data":{"signOut":true}}` |
| `currentUser` with a minted bearer | `UNAUTHENTICATED` without one | returns the seeded user id |
| `getLoginTokenFromCredentials` as a **query** | `Cannot query field ... on type "Query"` — it is a mutation | implemented on `/metadata` as a mutation |

The only new divergence this lane found is row 1: the port's `checkUserExists` root rejects a
malformed address with `INVALID_INPUT` where the reference answers `exists: false`. The REST
route this lane deletes *does* match the reference (`auth/routes.rs:70-74` guards with
`service::normalize_email` before querying), so the guard has to survive the migration in the
caller. A root-side fix belongs in `handlers.rs:1909` (`check_user_exists`).

## 4. `rust/tools/auth-e2e.sh` is already red on this tip

`E2E_DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:5444/nudge_ui_parity
BASE=http://127.0.0.1:3067 bash rust/tools/auth-e2e.sh` on an unmodified build of
`485c92c0`: **332 checks, 50 failures** (`/tmp/auth-e2e-baseline.log`). The dominant shape is a
403 where the suite expects 401/200/201 — e.g. `me without token` expects 401 and the server
answers `{"statusCode":403,"error":"FORBIDDEN_EXCEPTION","messages":["Missing authentication
token"]}`. `GET :3000/auth/me` without a token on the long-running main server answers the same
403, so the mismatch is not a worktree-env artifact. The `ci.yml` `auth end to end` job runs the
same script twice, so this is worth a look independent of this lane's rows.

Because the suite is not green, no claim in this lane rests on its totals: every closed family
carries its own `cargo test` flip-pin plus the differ row count.
