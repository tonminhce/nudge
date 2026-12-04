# `/auth/me` (route-extra) closed — caller moved, registration and handler deleted, pinned (2026-12-04)

Lane: `feature/auth-transport-2`. Work acted on the tree at `6becd47c` (=
`origin/feature/auth-transport-2`, folded into main as `5b5095b0`). Ledger the coordinator carries on
`c8e55770`: **42 rows / 38 groups / gaps 0**, of which `rest | route-extra` = **29 rows** — `/auth/me`
is one of them.

## 1. The row

Generated block, `rust/UI_PARITY.md:6998` on the merged tip (it read `:6999` before the `c8e55770`
merge shifted the authored region by one line):

```
| rest | route-extra | rest-route-extra | reference cannot route /auth/me for any method the
  port regi | port registers /auth/me (get) | `rust/crates/server/src/auth/routes.rs:26` | 1 | … |
```

The differ harvests `route-extra` rows from `.route("<path>")` literals in the production region of
`crates/server/src/**` (`api-surface-diff.py:6882` `collect_port_routes`, row emitted at `:5860`), so
the row exists while the registration exists and cannot exist once it is deleted.

## 2. What was deleted and what carries the flow now

(`auth/routes.rs` line numbers in this section are on the **pre-deletion** tree `6becd47c`; on the tip
only the pin literals at `:368`/`:375` still mention the path.)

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
  `currentUser`; the already-`REMOVED` routes keep their `OPS` entries (`/auth/otp/recovery/revoke`
  is in both lists), so this one stays too. What is **missing** for the tooling owner is the path in
  that file's `REMOVED` list (`:32`-`:38`). Read the decision tree rather than guess the effect: the
  row loop at `:197` iterates `set(port_routes) | set(reported) | set(FALLBACK_PATHS)` and `reported`
  is built from the tracked snapshot `rust/parity/backend/api-surface-diff-2026-12-02.json` at `:173`,
  so the path is still visited after my deletion; without the `REMOVED` entry it falls past `:249`
  into the `OPS` branch at `:273` and — implemented carrier, zero callers — gets labelled
  `deletion-candidate` at `:281` instead of `removed`. That is a label in the REST artifact, not a
  ledger row: the differ harvests `route-extra` from `.route(` literals, so the row still closes
  either way.
* **I did not add the `REMOVED` entry and did not run that builder.** Beyond ownership
  (`rust/tools/**` belongs to the rest-dispatch lane), its inputs are Dec-2 `/tmp` snapshots
  (`/tmp/port-routes.json`, `/tmp/port-routes-after.json`, `/tmp/ref-rest-surface.json`) taken on a
  different branch base, and it writes JSON at `:392` — running it by hand would overwrite the tracked
  artifact with stale state. The `REMOVED` line and a re-run belong in the same batch as the owner's
  next measure.
* one-off capture probes under `parity/auth-transport-2/` (`probe-*.py`, 16 lines): unchanged. None is
  invoked by CI (`grep -rn 'probe-missing-token\|probe-unauth-contract' .github rust/tools` → nothing)
  or by `measure-batch-ledger.sh`; they are dated evidence of the old behaviour.

## 5. Suite, before and after, on a CI-reproducing boot

Both runs: lane binary, `:3000`, `SERVER_URL=FRONTEND_URL=http://localhost:3000`, `NODE_ENV=development`,
`nudge_ui_parity`, short `SUFFIX` (`date +%H%M%S`), replay
`sh rust/parity/auth-transport-2/me-carrier-2026-12-04/at-suite-run.sh <label>` (tracked; boots the
lane binary on `:3000`, runs `tools/auth-e2e.sh`, stops the server, writes
`/tmp/e2e-suite-<label>.log`). The runner's `rust/target/debug/nudge-server` is in-lane: this
worktree's `rust/target` is a symlink to `/tmp/nudge-target-auth-transport`, so no leg here touches
the canonical `rust/target` the gate compiles from.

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
Replay: `sh rust/parity/auth-transport-2/me-carrier-2026-12-04/me-flip.sh` (tracked beside this note;
it restores from a copy, never `git checkout --`, because the worktree holds this lane's uncommitted
work, and it rewrites `flip-2026-12-04.log` in place).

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

## 9. Merge of `c8e55770` and the post-merge re-verification

Merge base was exactly this lane's previous tip `6becd47c`, so the merge (`88b836e4`, `--no-ff`, ref
passed explicitly) brought main's 65 files and nothing else. Scope check first: of those 65, only
**one** Rust file intersects anything I compile — `crates/server/src/routes/rest_clusters/emailing.rs`
— and **none** touches `crates/server/src/auth/**`, `tools/auth-e2e.sh` or `tools/e2e/**`
(`git diff --name-only 6becd47c 88b836e4` for those paths returns nothing). The single `UI_PARITY.md`
collision is in the authored region only:

| check on the merged tip | value |
| --- | --- |
| generated block extracted from `HEAD` vs from `c8e55770` | `cmp` equal, both 112 lines |
| `^&#124; ` lines inside the block | 44 = header + separator + **42** data rows |
| `rest / route-extra` rows in the block | **29**, one of them `/auth/me` at `:6998` |
| GENERATED marker lines in the file | 5 (one real pair at `6945`/`7030`, three prose mentions at `6919`, `11749`, `12086`) |
| my authored subsection occurrences | 1 |

Code legs after the merge, all with `CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport`:

```
FMT_RC=0                 cargo fmt --all --check
CHECK_RC=0               cargo check -p nudge-server --all-targets   (Finished in 45.66s, 0 ^error lines)
AUTH_LIB_RC=0            cargo test -p nudge-server --lib -- auth::
  test result: ok. 190 passed; 0 failed; 0 ignored; 0 measured; 2482 filtered out
```

The suite was **not** re-run after the merge: the merge moved no file the harness boots or asserts, and
the two pre-merge runs (`me2`, `me3`) were byte-identical at 427 checks / 4 failures. Gate AX
(`test-workspace.sh` pid 47219) was live throughout, so no canonical harness leg and no ledger
re-measure happened here (§7).

## 10. Next group, census only (no work done) — **SUPERSEDED, read `../otp-roots-2026-12-04/NOTE.md`**

The claim below that none of the nine OTP roots is a stub is **wrong**: I read 60 lines of a table that
runs 1,706 (`service.rs:12361`-`:14067`, 288 names). All nine are `STUB_ROOTS` entries with no dispatch
arm, so the group is blocked on the metadata lane. The corrected measurement, including the live
ACCESS-token probe that shows the stub answers, is in `otp-roots-2026-12-04/NOTE.md`. Kept here rather
than deleted so the error and its correction are both visible.

`/auth/otp` x9 (`two_factor.rs:1845`-`:1853`) is the next block in the agreed order, and nothing in it
is stub-blocked: the nine carriers named at `build-rest-route-artifact.py:51`-`:59` each appear as a
root-name literal inside `metadata/api/**` (4-6 hits apiece; `:60`/`:61` are the two already-`REMOVED`
recovery paths), and — the false part, see the banner — I asserted "**none** of the nine is in
`STUB_ROOTS` (`service.rs:12361`, 12 entries)". A literal being present is not proof of a live arm; the
`otp-roots` note carries the live probe.
Callers: 19 legs in `tools/e2e/two-factor.inc.sh`, 6 mapping lines in the artifact builder, 0 in
`front-app`/`front-core`. The 9 hits under `rust/crates` are the registrations themselves, not callers.

Two groups further down the order do have a name mismatch I should resolve before dispatching: no
`metadata/api` literal declares `createWorkspaceInvitation`, `acceptWorkspaceInvitation`,
`twoFactorAuthMethods` or `exchangeSSOCode` — those paths likely travel under different root names, so
each needs its carrier located (or escalated as a stub) rather than assumed.
