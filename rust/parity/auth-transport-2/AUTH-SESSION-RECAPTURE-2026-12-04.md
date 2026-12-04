# #243 — two-sided auth session re-capture (2026-12-04)

Lane `feature/auth-transport-2`, worktree `.worktrees/auth-transport`.

Two halves, both measured on this lane tip:

- **port re-run** — `sh rust/tools/auth-e2e.sh` against the lane server on `127.0.0.1:3067`
  (bind-tested before use, database `nudge_auth_invite` on `127.0.0.1:5444`, which this lane created).
- **reference session leg** — the same transport operations against the read-only reference on
  `127.0.0.1:3001`, using only its own login flow (`signIn` → `getAuthTokensFromLoginToken`) plus
  unauthenticated reads. No write operation was sent to the reference.

Nothing here carries a token value, cookie, password or email: the session legs store lengths and
sha256 prefixes (`session-leg-port-2026-12-04.json`, `session-leg-reference-2026-12-04.json`).

## 1. The session leg, side by side

Driver `/tmp/sess243.py`, seven read-only checks per side.

| check | port `:3067` | reference `:3001` | reading |
| --- | --- | --- | --- |
| `metadata_sign_in` | 200, data, 1 workspace, loginToken 467 chars | 200, data, 1 workspace, loginToken 471 chars | same shape, same transport; token length differs with payload claims |
| `metadata_exchange` | 200, accessToken 590 chars | 200, accessToken 668 chars | both mint through `getAuthTokensFromLoginToken` |
| `rest_me_with_token` | **200**, keys `authContext, permissions, user, workspace` | **404**, keys `error, message, statusCode` | `/auth/me` is a **port-only REST route** |
| `rest_me_without_token` | 401 | 404 | same cause as the row above |
| `rest_me_tampered_token` | 401 | 404 | same cause |
| `metadata_sign_in_bad_password` | 200, `data: null`, extensions `code, subCode, userFriendlyMessage` = `UNAUTHENTICATED` / `UNAUTHENTICATED` | 200, `data: null`, same extension keys = `FORBIDDEN` / `FORBIDDEN_EXCEPTION` | the envelope **keys match**, the **values do not** |
| `metadata_anonymous_typename` | 200, data | 200, data | public root answers without a token on both sides |

Two findings come out of this table and neither is in this lane's files:

1. **`GET /auth/me` has no reference counterpart.** The reference answers NestJS `404` with
   `{error, message, statusCode}` whether a token is present, tampered with, or absent, so all three
   port `/auth/me` rows are `rest/route-extra`, not a contract to match. The port's information is
   already available over the metadata plane, which is what `FRONTEND-MIGRATION-PLAN.md` moves the
   callers to. Until the frontend stops calling it the registration stays — deleting it first turns
   "reachable over the wrong transport" into "capability missing".
2. **The sign-in failure codes differ.** Same extension keys, different values: the port answers
   `code: UNAUTHENTICATED` / `subCode: UNAUTHENTICATED` where the reference answers
   `code: FORBIDDEN` / `subCode: FORBIDDEN_EXCEPTION`. One writer per plane, in `metadata/api/**`, so
   it belongs to the meta-converge lane; recorded here because the capture is what surfaced it.

## 2. Port e2e re-run

| run | driver env | checks | failures |
| --- | --- | --- | --- |
| 1 | `BASE=http://127.0.0.1:3067`, `E2E_DATABASE_URL=…/nudge_auth_invite` | 361 | 22 |
| 2 | same **plus** `SERVER_URL=http://localhost:3067` | 363 | 20 |

Run 1 `FAIL` lines are in `e2e-port-failures-run1.txt`, run 2 in `e2e-port-failures-run2.txt`. The
published note for the plane-scoped missing-token contract records 332 checks / 50 failures; this
harness has since gained legs, so 361/22 against 332/50 is directional, not a delta.

The 20 remaining failures resolve to four root causes, all measured rather than inferred:

- **16 checks — impersonation chain, lane database state.** The chain starts at
  `tools/e2e/impersonation-success.inc.sh:47` (`admin login token for session`, 401). The harness
  selects the admin as "the earliest `canImpersonate` user" (`:33`), and in this lane's database that
  is `invite-leg-…@nudge.test` (the only row with `canImpersonate`), created by an earlier invite leg
  with a password the harness does not know. Proof the transport is healthy: the same
  `POST /auth/login-token` answers **200 with a loginToken** (484-byte body) for a founder whose
  password is the harness default. Everything below it — session, cookie, impersonate, stop, restore,
  `me` before/after — inherits the 401.
- **2 checks — SAML metadata base URL, driver environment.** `tools/e2e/sso.inc.sh:3` reads
  `SSO_SERVER_BASE="${SERVER_URL:-http://localhost:3000}"`; run 1 did not export `SERVER_URL`, while
  the lane server emits `http://localhost:3067/auth/saml/login/<id>` for `entityID` and
  `…/auth/saml/callback/<id>` for the ACS location (both read from the live
  `GET /auth/saml/metadata/<id>` document). Exporting `SERVER_URL` flipped both to PASS in run 2 — the
  two extra checks in run 2 are the legs that only run once the pair is reached.
- **2 checks — the harness queries a field neither side declares.** `tools/e2e/metadata-api.inc.sh:11`
  and `:16` post `objects(paging: { first: N }) { edges { node { … } } totalCount }`. Both sides reject
  that document with `GRAPHQL_VALIDATION_FAILED` — `Cannot query field "totalCount" on type
  "ObjectConnection"` — the port at 177 bytes and the reference at 177 bytes, so the checks never reach
  the layer they claim to test. Measured around the stale query instead:
  - unauthenticated `query { currentUser { id } }` → **200 with `code: UNAUTHENTICATED` on both sides,
    209 bytes on both sides**;
  - the same `objects` query without `totalCount` and with a token → 200, 37 object names, including
    `person`.
- **1 check — guarded REST status.** `tools/e2e/rest.inc.sh:44` expects 401 for an unauthenticated
  `GET /rest/people?limit=2`. Both sides answer **403 with `FORBIDDEN_EXCEPTION` and identical 92-byte
  bodies**, so the port is at parity with the reference and the expectation is what is stale.
- **1 check — `mix subCode`.** `tools/e2e/graphql.inc.sh:57` greps `"subCode":"CORE_WORKSPACE_MIX"`.
  The string no longer exists anywhere in `crates/**`; the port now answers the reference message
  `Operation "query" has more than one root field.` at `metadata/api/graphql.rs:411`.
  `FEATURE-PARITY.md:1453` and `:3037` record that subCode as a **port-only** extension key that the
  ledger wants removed, so this check asserts the pre-parity behaviour.

No check was edited, disabled or deleted to get these numbers; `tools/**` is not this lane's ownership.

## 3. Bundle identity

The release bundle was rebuilt after the toast fix was restored (`trunk build --release`, TRUNK_RC=0)
and produced the **same content hash** `nudge-front-app-90c01e0818d36115_bg.wasm`. A rebuilt artifact
with an identical hash means the three DOM legs recorded in `INVITE-PAGE-PORT-CAPTURE.md` were measured
against the exact tree being committed, so they did not need re-running.

## 4. Open legs

- Reference **core-plane** (`/graphql`) session leg: needs a reference API key, which
  `/tmp/nudge-ref-creds.json` does not carry. The only core-plane probe made here was
  `POST /graphql { __typename }` with a reference front token — the reference answers 200 (31 bytes, no
  error) where the port answers 200 with `code: UNAUTHENTICATED` (218 bytes, "Authentication required").
  A `{ __typename }`-only document is not a fair comparison (it needs no resolver); the two-sided core
  token-mix leg stays open until a reference API key is minted through its own flow.
- The impersonation chain has not been re-measured against a database whose earliest
  `canImpersonate` user carries the harness default password. That is a fixture choice, not a port fix.

## Post-merge verification legs (lane tip `47c9d011`, main `1a06c960`)

| leg | command | result |
| --- | --- | --- |
| format | `cargo fmt --all --check` | rc 0 |
| server lint | `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` | rc 0, 0 `^error`, 0 warnings |
| server auth module | `cargo test -j 2 -p nudge-server --lib auth::` | rc 0, **187 passed / 0 failed**, 2469 filtered out |
| frontend | `cargo test -p nudge-front-app --bin nudge-front-app` | rc 0, **505 passed / 0 failed**, 1 ignored |

The 187 is the same count the module carried before the merge, so the visibility widening neither added
nor removed an auth test, and the merge from main (which brought the frontend count from 503 to 505) did
not disturb the server module. The merge conflicted in one file, `auth/account_tokens.rs`, where both
sides add `pub(crate)`; the resolution took this lane's superset, so the fn-level widening from main
`1a06c960` (14 roots in `account_tokens.rs`, 3 in `workspace_lifecycle.rs`) is kept and the field-level
widening (12 structs, 19 fields, plus `AppTokenRow`) sits on top of it.
