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

A second, transport-level divergence showed up in the saved two-sided capture
(`probe-invite-two-sided.json`, re-run of section 3 with the request bodies on disk): for the
**error** answers the two planes agree on the message and on `extensions.subCode`, but not on the
envelope. The reference returns `{"errors":[…]}` with no `data` key; the port returns
`{"data":null,"errors":[…]}`. Three error legs show it (`checkWorkspaceInviteHashIsValid` with a
short hash, `findWorkspaceFromInviteHash` with an unknown hash twice); the success legs are
identical. That is the error-envelope/framing family, which this lane cannot touch
(`metadata/api/**` is meta-converge's), so it is reported rather than fixed.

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

## 5. Rows closed by this lane

The `invite-hash` pair: `/auth/workspace-from-invite-hash` and `/auth/workspace-invite-hash-valid`.
Both roots are implemented (`handlers.rs:1829`, `handlers.rs:1850`), the reference answers for the
same arguments match the port's root on message and `subCode` (section 3), the only product caller
(`onboarding.rs:InvitePage`) moved onto `findWorkspaceFromInviteHash` over `/metadata`, and the
four `account-tokens.inc.sh` legs moved with it. The REST handlers and their `InviteHashInput`
fixture are deleted, and both paths join the `REMOVED` list at
`rust/tools/build-rest-route-artifact.py:32` — the same record the three previously deleted auth
routes use — so the next run of that builder reports `decision: removed` for them instead of an
open row.

Two-sided evidence for this family is `probe-invite-two-sided.json` (request and response verbatim
on both planes, secret-shaped strings masked by the capturing script): the reference on `:3001` and
this port on `:3067` answer the same three anonymous probes with the same messages and the same
`subCode`, and a fourth leg shows the port root resolving a real invite hash to
`{"id":"225e7928…","displayName":"My Workspace"}` — the selection `InvitePage` now sends. The same
file is what exposed the envelope difference described in section 3.

## 6. Three rows the census marked CLOSE-NOW are not closable without a root-side change

Measured, not assumed:

- `/auth/check-user` — the reference answers `checkUserExists(email: "not-a-email")` with
  `{"exists": false}`; the port's root (`handlers.rs:1909`) returns `INVALID_INPUT` "Email is not a
  valid email address". The onboarding form only gates on a non-empty field
  (`front-app/src/auth.rs:107`), so today's REST route (`auth/routes.rs:70-74`, which guards with
  `service::normalize_email`) is the only reference-faithful implementation of that step. Migrating
  the caller would turn "continue to the password step" into an error toast. Needs the guard moved
  into `check_user_exists` (metadata/api, not this lane).
- `/auth/sign-out` — `handlers.rs:1902` calls
  `crate::auth::session::sign_out(state, None, refresh_token)`, so the metadata root never sees the
  session token; `auth/routes.rs:174` extracts it with
  `session::extract_session_token(&headers, &state.config)` and clears the cookies at
  `auth/routes.rs:182-184`. A GraphQL retarget cannot reproduce the `signed out session rejected`
  leg, so the route stays until the root takes the session token.
- `/auth/impersonation/tokens` — `auth/workspace_lifecycle.rs:1378` verifies the login token came
  from `AuthProvider::Impersonation`, then issues the impersonated session *and* parks the
  founder's cookie (`twenty-impersonator-session`), which `e2e/impersonation-success.inc.sh:65`
  reads out of the response headers. `getAuthTokensFromLoginToken` on `/metadata` has no
  impersonator-parking behaviour, and the `impersonate` root itself is a stub (section 1).
- `/auth/me` — kept open on purpose: 9 of its 20 legs are already red at the baseline in section 4,
  so a retarget could not be shown green, and the route is the suite's only cookie-session read
  probe. Its reference counterpart is `currentUser`, which this lane verified answers on
  `/metadata` with a minted bearer (`probe-port-parity.json`).

## 7. Rows left for the coordinator

`/auth/roles` and `/auth/workspace` have no reference counterpart on any transport (no REST route,
no `/metadata` or `/graphql` root). They are genuine port-only surface, so they are removable, but
`/auth/workspace` is the port's only authenticated "create another workspace" flow and
`/auth/roles` is the api-key e2e suite's authenticated probe (`auth-e2e.sh:272-328`,
`e2e/workspace-lifecycle.inc.sh:44-104`), so this lane left both for an explicit decision rather
than deleting a working feature to move a number.

Doc/ledger text that now needs a pass (files this lane must not edit):
`rust/UI_PARITY.md:6432-6433` inside the GENERATED markers, `rust/UI_PARITY.md:8447` (the
`/invite/<hash>` transport row still says `POST /auth/workspace-from-invite-hash`), and
`rust/FEATURE-PARITY.md:769` and `:773`, which list both paths as stub-backed REST rows. The
`build-rest-route-artifact.py` map entries stay as they are (that tool keeps every deleted route
in `OPS` and marks it in `REMOVED`, per section 5); the tracked artifact it writes needs a re-run,
but the tool reads `/tmp/ref-rest-surface.json`, `/tmp/port-routes.json` and
`/tmp/port-routes-after.json`, so that is a coordinator measurement step rather than a lane edit.


## 8. Method notes recorded while landing the fold

- Evidence lives under `rust/parity/auth-transport-2/` (renamed from the dated
  `auth-transport-2026-12-04` directory used by the census commit, so it matches the path the
  coordinator's addendum names). `build-census.py` writes `census.md` into the same directory.
- `the_redirect_targets_match_the_reference_routes` was red on its first run for a reason worth
  repeating: `include_str!("onboarding.rs")` reads the whole file, so
  `assert!(!source.contains("WORKSPACE_FROM_INVITE_REST_PATH"))` matched its own assertion text.
  The pin now slices the source up to the first `#[cfg(test)]` (`onboarding.rs:919`) and asserts on
  that product region, which is also exactly the boundary
  `rust/tools/api-surface-diff.py:6458-6475` uses when it harvests routes — so the negated string
  literals inside the test module cannot re-create a ledger row.
- Legs landed so far, from their own logs: `FMT_RC=0` (`/tmp/fmt-auth2.log`),
  front-app `onboarding` filter `11 passed; 0 failed` (`/tmp/auth-pin-front2.log`), server
  `auth::account_tokens` filter `21 passed; 0 failed` (`/tmp/auth-pin-server2.log`), and
  `CLIPPY_RC=0` with one `Checking nudge-server` line and no warnings (`/tmp/clippy-auth2.log`).
- `:3031` is held by a LISTEN socket that `lsof` cannot attribute to a pid, so this lane measures on
  `SEED_PORT=3037 MEAS_PORT=3057` instead of the briefed `3031`; the ports were test-bound before the
  run because `measure-batch-ledger.sh:71-80` only checks `lsof -t`, which is blind to that holder.

## 9. Re-measure on the AB tip, and the instrument default that had to be overridden

`NUDGE_BIN=<worktree>/rust/target/debug/nudge-server
NUDGE_FRONTEND_DIST=<worktree>/rust/crates/front-app/dist SEED_PORT=3037 MEAS_PORT=3057
RUN_LABEL=2026-12-04-e6fe9923-auth-transport sh rust/tools/measure-batch-ledger.sh` against tip
`e6fe9923`: `BUILD_RC=0`, `GUARD=depinfo sources=315 newer_than_bin=0`, `BIN_FRESH=1`, `SEED_RC=0`,
`MEASURE_RC=0` (`/tmp/ml-auth2.log`). Result **63 rows / 50 groups / 4 gaps**, `route-extra 35`.
Against the published AB ledger (65 / 52 / 4) this fold moved exactly the two predicted rows and no
others. Against the 69-row `e7ec2eb7` artifact the totals differ by six: `route-extra 37→35` (this
lane) plus `deprecation-unmeasurable 4→2` and `route-missing 3→1`, which are batch AB's own folds.
Both invite literals are absent from the new artifact, and every remaining `route-extra` row names
an `/auth/` path.

`measure-batch-ledger.sh` does not pass `NUDGE_BIN` or `NUDGE_FRONTEND_DIST` through to
`differ-fidelity-run.sh`, whose defaults are the **main checkout's** binary and dist
(`differ-fidelity-run.sh:12-13`). Without the override the live measure legs would run main's
pre-removal binary while the static route harvest reads this worktree, so the two halves of one run
would describe two different trees. The override is exported in the command above and has to be part
of any re-run of this measure.

## 10. Section 2's tooling block re-checked on the merged tip

The block is still real, and wider than first recorded: `/auth/login-token` is posted by
`rust/tools/api-surface-diff.py:5059` (the expired-token battery), `seed-parity-fixture.py:88`,
`mint-port-token.py:70` and `nudge-token.py:27`. `/auth/tokens` is no longer named in the differ, but
`differ-fidelity-run.sh:54` runs `mint-port-token.py`, which posts it at `mint-port-token.py:78`
(and `nudge-token.py:39`), so the route is still load-bearing for the measure pipeline itself.
`/auth/impersonation/tokens` is label-only in the differ (`api-surface-diff.py:5516`, `known_extra`)
but is posted by `e2e/impersonation-success.inc.sh:61` and `e2e/workspace-lifecycle.inc.sh:101`, so
deleting it breaks CI legs rather than a row. Net: those three rows stay open by measurement, not by
assumption; removing any of them makes the next run read `SEED_RC=1` or a red e2e job instead of
moving a number.

## 11. The credential-less leg, measured instead of assumed

`rust/tools/auth-e2e.sh` was red (50 failures) and the brief said the reference contract for a missing
token is `401/UNAUTHENTICATED`. It is not, on the plane where the reference has a REST route:
`GET /rest/people` and `GET /rest/objects` with no credential answer
`403 {"statusCode":403,"messages":["Missing authentication token"],"error":"FORBIDDEN_EXCEPTION"}` on
`127.0.0.1:3001`, byte-identical to the port (`capture-guarded-shapes-2026-12-04.json`), and
`twenty-v2.61.0/packages/twenty-server/test/integration/rest/suites/rest-api-core-authentication.integration-spec.ts:10`
pins the same number. The reference has no `/auth/**` REST route at all — every one of those 15 legs is
a `404 Cannot GET/POST …` (`capture-unauth-contract-2026-12-04.json`).

The fold therefore renames the leg only on the surface the lane owns (`auth/error.rs`
`missing_credential`, applied at `auth/middleware.rs:461` and
`auth/workspace_lifecycle.rs:1491`) and leaves the carrier that the `/metadata`, `/graphql` and
`/rest/**` writers translate into the reference's own envelopes. Full reasoning, the plane-by-plane
table, the run-configuration half of the 50 → 12 reduction, and the three harness-side legs that stay
red: `MISSING-TOKEN-CONTRACT.md`.

## 12. Route census, the origin cause, and one incident this lane caused

**The 43 `/auth/**` registrations, by file** (parsed from the production region before
`#[cfg(test)]`, which is the same boundary the differ uses):
`auth/routes.rs` 12, `auth/account_tokens.rs` 9, `auth/two_factor.rs` 9, `auth/workspace_lifecycle.rs` 5
— 35 inside this lane's ownership — plus `routes/connection_provider.rs` 8
(`/auth/apps/authorize|callback|custom/callback`, `/auth/google-apis`,
`/auth/google-apis/get-access-token`, `/auth/microsoft-apis`,
`/auth/microsoft-apis/get-access-token`, `/auth/oauth-propagator/callback`) which the coordinator
assigned elsewhere. So the route-extra family cannot reach zero from this lane alone: 8 paths are not
mine, and of the 35 that are, 26 `/auth/login-token` + 7 `/auth/tokens` sites plus the 7 front-app paths
still have live callers (table in `METADATA-ROOT-HANDOFF.md`).

**Origin allow-list is a second cause of suite red, separate from the credential contract.** Proven
A/B on the same binary: without `http://localhost:3000` in `AUTH_COOKIE_ALLOWED_ORIGINS` the
workspace-lifecycle cookie block answers
`403 {"messages":["Request origin is not allowed to receive a session cookie"]}` and 10 legs cascade
red; with it, all 10 go green (`origin-probe-2026-12-04.log`). CI gets this for free because it boots
with `SERVER_URL=http://localhost:3000` (`.github/workflows/ci.yml:159`, `:171`).

**Incident, disclosed:** while measuring the after-counts I launched my server on `:3081` without
checking the port first. Another lane's server (`pid 81264`, `PG_DATABASE_URL=…/nudge_ab_recapture`)
already owned that port, so my bind failed with `Address already in use`
(`/tmp/auth-3081.log`), the health poll answered 200 from *their* process, and
`bash rust/tools/auth-e2e.sh` ran against it — writing sign-ups, api keys, workspace schemas and
invitations into `nudge_ab_recapture`, and producing a meaningless `289 checks, 94 failures` against a
foreign binary (`/tmp/clean-run.log`).
Nothing from that run is used as evidence, including its plane probe. The corrected procedure is in
`/tmp/clean-run2.sh`: pick a port only after a `socket.bind` test, then assert the canary
`GET /auth/me → 401` (only my build answers 401) before running a single suite leg.
**Action needed from the owner of `nudge_ab_recapture`:** re-seed it
(`python3 rust/tools/seed-parity-fixture.py`) or filter my rows out; the emails the suite creates are
`*-<SUFFIX>@nudge.test` with `SUFFIX=$(date +%s)` around `09:01:20Z–09:02:38Z` 2026-12-04
(`founder-`, `cookies-`, `tokens-`, `inviter-`, `target-imp-`, `SSO-`, `2fa-`, `ws-`, `ws-other-`,
`ws-cookie-` prefixes; the `oc-` probe users went to my own database, not theirs). Full disclosure, the unusable artifacts from that
run, the read-only census query and the two-step procedure change: `PEER-DB-NOTE.md`.


