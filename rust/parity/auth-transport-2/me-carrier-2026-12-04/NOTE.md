# `/auth/me` (route-extra) closed — caller moved, registration and handler deleted, pinned (2026-12-04)

Lane: `feature/auth-transport-2`. Work acted on the tree at `6becd47c` (=
`origin/feature/auth-transport-2`, folded into main as `5b5095b0`). Ledger the coordinator carries on
`c8e55770`: **42 rows / 38 groups / gaps 0**, of which `rest | route-extra` = **29 rows** — `/auth/me`
is one of them.

## 1. The row

Generated block, `rust/UI_PARITY.md:6999`:

```
| rest | route-extra | rest-route-extra | reference cannot route /auth/me for any method the
  port regi | port registers /auth/me (get) | `rust/crates/server/src/auth/routes.rs:26` | 1 | … |
```

The differ harvests `route-extra` rows from `.route("<path>")` literals in the production region of
`crates/server/src/**` (`api-surface-diff.py:6882` `collect_port_routes`, row emitted at `:5860`), so
the row exists while the registration exists and cannot exist once it is deleted.

## 2. What was deleted and what carries the flow now

* `.route("/auth/me", get(me))` at `auth/routes.rs:26` — **deleted**.
* `async fn me(State<AppState>, AuthContext)` (`auth/routes.rs:285`-`:347`), the handler that re-ran
  its own SQL and synthesised the `authContext` node — **deleted**, with the two imports only it used:
  `uuid::Uuid` and `crate::permissions::user_workspace_permissions_for_auth`. `SocketAddr` and
  `AuthContext` stay (other handlers use them); the permissions helper itself stays with its three
  other callers (`ai/access.rs:61`, `workflow/core_list.rs:1009`, `query/entry/graphql.rs:3998`).
* Nothing in `metadata/api/**` was touched. `currentUser`, `currentWorkspace` and `currentUserSessions`
  were already real arms.

The REST node carried four things the harness actually asserted (identity fields, the workspace id,
the `authContext.isImpersonating` flag, and the refusal reason when a session died). Carriers:

| claim the REST handler served | metadata carrier | measured answer |
| --- | --- | --- |
| user id / email | `currentUser { id email }` | `200 data` over bearer and over `cookie + x-twenty-session-cookie + allowed origin` |
| the token's workspace id | `currentWorkspace { id }` | `200 data`; reads `core.workspace`, so it also resolves **before** activation, where `currentUser` cannot (its body needs the workspace schema) |
| `authContext.isImpersonating` | `currentUserSessions { id isImpersonating isCurrent }` | `200 data`, `isImpersonating:true` for the target session, absent/false after restore |
| dead session | same `currentUser` leg, decided by `errors[].extensions` | no-opt-in → code `UNAUTHENTICATED`; session-as-bearer → the verbatim "Session tokens are only accepted from the session cookie"; superseded → message + subCode `SESSION_SUPERSEDED`; signed-out/revoked → `UNAUTHENTICATED` |

## 3. Two-sided live capture (`capture-2026-12-04.txt`, replay `probe-carrier.sh`)

Boot: this lane's rebuilt binary on `:3074`, `nudge_ui_parity`, `SKIP_MIGRATIONS=true`,
`ENV_APP_SECRET_ADOPTED=/tmp/nudge-server-ui-parity.env`, `BOOT_READY=1`, token length and claims only
(`PORT_TOKEN_len=590 type=ACCESS workspaceId_claim=True`). Reference side is read-only: one `GET` and
three **unauthenticated** queries — no mutation, so no reference row is written.

```
PORT   GET  /auth/me (no token)     -> 404 application/json {"message":"Cannot GET /auth/me",…}
PORT   GET  /auth/me (parity token) -> 404 application/json (same body)
PORT   POST /auth/me (parity token) -> 404 {"message":"Cannot POST /auth/me",…}
PORT   control GET /auth/roles      -> 401   (still registered → guard, not router)
PORT   control GET /rest/people     -> 403   (still registered → guard, not router)
PORT   { currentUser { id email currentWorkspace { id } } } -> 200 data
PORT   { currentWorkspace { id } }                          -> 200 data
PORT   { currentUserSessions { id isImpersonating isCurrent } } -> 200 data (1 session, isCurrent:true)
PORT   cookie+opt-in { currentUser { id email } }           -> 200 data
REF    GET  /auth/me                -> 404 application/json {"message":"Cannot GET /auth/me",…}
REF    { currentUser { id } }         -> UNAUTHENTICATED "Missing authentication token"
REF    { currentWorkspace { id } }   -> UNAUTHENTICATED "Missing authentication token"
REF    { currentUserSessions { id } } -> UNAUTHENTICATED "Missing authentication token"
```

Why this is a close and not a two-sided 404: the 404 above is the **router** answer, not the port's
default for an `/auth` path — the two control paths still registered answer their guard codes (401 /
403) on the same boot, and a 404 with `content-type: application/json` is not the SPA shell the
extension-less GET fallback at `routes/mod.rs:49`-`:84` would produce. The reference half of the
carrier claim (the authenticated `200 data`, including the nested `currentUserWorkspace`) is the
coordinator's measurement on `4ce1ede3`, `rust/parity/batch-aw/auth-me-309/two-sided.md`; my unauthenticated
reference probe adds the root-existence leg without a mutation: a missing root would answer
`Cannot query field … on type "Query"`, and all three answer the auth guard instead.

## 4. Census

Registrations (`regcount-before-after.txt`, `regcount-census.py`: `.route(\s*"/auth…"` over the region
before `#[cfg(test)]`, per file, both sides from git objects / the worktree):

| file | before | after |
| --- | --- | --- |
| `account_tokens.rs` | 4 | 4 |
| `routes.rs` | **11** | **10** |
| `sso.rs` | 10 | 10 |
| `two_factor.rs` | 9 | 9 |
| `workspace_lifecycle.rs` | 5 | 5 |
| **total** | **39** | **38** |

Callers, same extension set the differ's caller walk uses (`.rs .py .mjs .js .ts .sh .html`;
`caller-census-summary.txt`, `caller-census-before.txt`, `caller-census-after.txt`): **36 → 17** lines.

* CI-invoked harness (`tools/auth-e2e.sh` + `tools/e2e/*.inc.sh`): **17 → 0** (16 live route calls +
  1 comment).
* product code (`auth/routes.rs` + `auth/error.rs`): **3 → 1** — the registration is gone, the two
  `missing_credential("/auth/me")` literals became `"/auth/unregistered"` (`missing_credential` only
  tests the `/auth/` prefix, so those assertions are unchanged), and the 1 remaining line is the new
  pin's own literal asserting the path is **not** in the router.
* instrument mapping kept as documentation: `tools/build-rest-route-artifact.py:47` maps the path to
  `currentUser`; the already-`REMOVED` routes keep their `OPS` entries, so this one stays too. That
  file's `REMOVED` list is **not** edited here: its artifact is generated from `/tmp` snapshots of a
  different branch base, and changing the list without re-running the instrument would desynchronise
  the script from the tracked JSON.
* one-off capture probes under `parity/auth-transport-2/` (`probe-*.py`, 16 lines): unchanged. None is
  invoked by CI (`grep -rn 'probe-missing-token\|probe-unauth-contract' .github rust/tools` → nothing)
  or by `measure-batch-ledger.sh`; they are dated evidence of the old behaviour.

## 5. Suite, before and after, on a CI-reproducing boot

Both runs: lane binary, `:3000`, `SERVER_URL=FRONTEND_URL=http://localhost:3000`, `NODE_ENV=development`,
`nudge_ui_parity`, short `SUFFIX` (`date +%H%M%S`), replay `sh /tmp/at-suite-run.sh <label>`.

| run | checks | failures | failure identities |
| --- | --- | --- | --- |
| `auth-e2e-before-2026-12-04.log` | 413 | 4 | `mix subCode`, `UNAUTHENTICATED code`, `returns person`, `rest: unauthenticated list` |
| `auth-e2e-after-2026-12-04.log` | 427 | 4 | the same four |

The after-log is a second independent run on the final tree (`me3`), not the first: it replayed
byte-identical to the run that was captured mid-edit (`cmp` against `/tmp/e2e-suite-me3.log` reports
equal, both 19,858 bytes, failures again at lines 190/217/219/231). So 427/4 is stable across two
boots of the committed binary.

+14 checks are the assertions this migration added (each moved leg now names the carrier it asserts
instead of only a status). The four survivors are unrelated to this row: the metadata `mix` subCode
leg, two core-plane data legs, and `rest: unauthenticated list` expecting 401 where the guarded data
plane answers 403 — the last is the reference's own `403 FORBIDDEN_EXCEPTION` leg pinned in
`auth/error.rs`, i.e. the harness expectation is the open item, not the product.

## 6. Pins

`auth/routes.rs:368`, next to the existing check-user pin:
`the_current_user_flow_is_routed_on_the_metadata_plane_only` asserts the router region carries no
`/auth/me` literal and the product region no `async fn me(`.

Flip cycle (`flip-2026-12-04.log`, filter `flow_is_routed_on_the_metadata_plane_only`, 2 legs):

```
BASELINE rc=0 failed_lines=0 result_lines=1     (2 passed)
FLIP_A   rc=101 failed_lines=1 result_lines=1   (1 passed, 1 failed)
   failures: auth::routes::tests::the_current_user_flow_is_routed_on_the_metadata_plane_only
RESTORE_A cmp=byte_identical
RESTORED rc=0 failed_lines=0 result_lines=1     (2 passed)
me_literals_left_in_routes_rs=1                 (the pin's own assertion literal)
```

The flip re-registers the path inside the router using a surviving handler
(`.route("/auth/me", get(roles))`), so it compiles and only the registration literal changes. Exactly
the new leg goes red and the check-user pin stays green, which is what makes the pin non-vacuous.
Replay: `sh /tmp/me-flip.sh` (it restores from a copy, never `git checkout --`, because the worktree
holds this lane's uncommitted work).

`auth/error.rs` carried exactly two literals naming the dropped path (`:169` and `:200`, both
arguments to `AuthError::missing_credential`). Both were repointed to
`missing_credential("/auth/unregistered")`; `missing_credential` branches only on
`AUTH_SURFACE_PREFIX`, so every asserted status and body is unchanged. The module's other five legs
already named a different path and needed no edit. Measured after the repoint:

```
running 7 tests
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 2665 filtered out
```

Replay: `cargo test -p nudge-server --lib -- auth::error` with
`CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport` (log kept as `/tmp/at-error-tests.log`).

## 7. Ledger effect — DERIVED, not measured

Deleting one `route-extra` registration moves the differ's harvest by one row: my block 29 → **28**,
total 42 → **41**, groups 38 → **37**, gaps 0. This is arithmetic on the instrument's harvest rule
(§1), not a measurement — `measure-batch-ledger.sh` was not run while gate AW's canonical harness was
live (`:3040` mutex, `nudge_workspace_test`). Please re-measure on the pushed tip and treat any
difference from 41/37 as the finding. Precedent for the arithmetic holding: the AW re-measure moved
43 → 42 rows and 39 → 38 groups for exactly the one registration this branch had already dropped.

## 8. One open mapping question for the metadata plane owner

A superseded session refuses on both planes, but the metadata plane files it under
`extensions.code = INTERNAL_SERVER_ERROR` with `subCode = SESSION_SUPERSEDED`, while REST answered
`401 error SESSION_SUPERSEDED`. The harness leg now asserts the message and the subCode
(`superseded-probe.txt`), which preserves the decision without blessing the code. Whether the
reference maps a revoked/superseded session to `UNAUTHENTICATED` on its metadata plane is a
`metadata/api/**` question and I did not edit it.
