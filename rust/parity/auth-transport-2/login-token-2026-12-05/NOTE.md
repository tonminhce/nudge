# `/auth/login-token` closed — carrier measured on both sides, REST route and handler deleted (2026-12-05)

Lane: `feature/auth-transport-2`, branch tip before this slice `12f724b7`. Ledger the coordinator
tracks on that tip: `/auth/login-token` row at `rust/UI_PARITY.md:6994`, anchored
`rust/crates/server/src/auth/routes.rs:22`.

## 0. STEP 0 — what the interrupted lane left and what I did with it

Four files were dirty and `/tmp/at-dirty-slice.patch` held the mid-flip slice. `routes.rs` carried
`.route("/auth/login-token", post(sign_out))` — a semantically broken registration. It was **not** a
product edit: `login-token-2026-12-04/lt-flip.sh` inserts exactly that line as FLIP A, and
`login-token-2026-12-04/flip-2026-12-04.log` ends before its own `== FLIP_A rc=` marker, so the run
died inside the flip and left its mutation in the tree.

I restored the pre-flip file (`cp /tmp/routes.rs.lt-orig`, verified `RESTORE_OK byte_identical`) and
**finished the flip** rather than reverting the drop. The new flip script is
`../pins-flip-2026-12-05/flip.sh`; it covers this pin plus the two closes in this batch. Its FLIP B
leg (which edited `metadata/api/handlers.rs`, a file this lane does not own) is **not** replayed —
see §6.

## 1. The row

```
| rest | route-extra | rest-route-extra | reference cannot route /auth/login-token for any method the
  port registers | port registers /auth/login-token (post) | `rust/crates/server/src/auth/routes.rs:22` | 1 |
```

The differ harvests `route-extra` from `.route("<path>")` literals in the production region of
`crates/server/src/**`, so the row exists while the registration exists.

## 2. What was deleted, what carries it

* `.route("/auth/login-token", post(login_token))` — deleted.
* `async fn login_token(State<AppState>, Json<CredentialsInput>)` (returned `{"loginToken": …}`) —
  deleted, plus the `CredentialsInput` import that only it used. No session-cookie code lived in this
  handler, which is what makes it droppable today (see the gating table in
  `../pins-flip-2026-12-05/GATING.md`).
* Carrier, already implemented on the metadata plane (meta-converge's file, untouched here):
  `GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD => get_login_token_from_credentials(...)` at
  `rust/crates/server/src/metadata/api/handlers.rs:1434`.

## 3. Reference contract (`ref-introspect-and-get-2026-12-05.txt`, `ref-logintoken-type-2026-12-05.txt`)

Read-only against `http://127.0.0.1:3001`: introspection plus one anonymous mutation with an
email/password that cannot match a row. No write, no mutation accepted, so no reference row changed.

```
REF  mutation getLoginTokenFromCredentials(email: String!, password: String!, origin: String!) -> LoginTokenFromCredentials!
REF  LoginToken = { token: String, expiresAt: DateTime }
REF  anonymous unknown-email -> code UNAUTHENTICATED, subCode USER_NOT_FOUND, message "User not found"
REF  GET  /auth/login-token -> 404 (the reference routes nothing here)
```

## 4. Two-sided capture (port) — `port-before-2026-12-05.txt`, replay `probe-port-pair.py`

Boot: this lane's binary (`/tmp/nudge-target-auth-transport`, built 2026-12-04T22:54:50, i.e. **the
tree that still registers the route** — that is what makes it the before-half), `nudge_ui_parity`,
`SKIP_MIGRATIONS=true`, secret adopted from `/tmp/nudge-server-ui-parity.env`. Token minted on the
metadata plane only (`signIn` → `getAuthTokensFromLoginToken`, 590 chars, `type=ACCESS`,
`workspaceId` claim present).

```
PORT POST /auth/login-token (parity token)   -> 200 keys=['loginToken']
PORT { getLoginTokenFromCredentials }        -> 200 keys=['loginToken'] loginToken=['expiresAt','token']
PORT { getLoginTokenFromCredentials } loopback origin -> UNAUTHENTICATED / WORKSPACE_NOT_FOUND
PORT root-issued loginToken consumed by getAuthTokensFromLoginToken -> 200, token len 590
PAIR wrong-password: REST 401 "Wrong password." | GRAPHQL FORBIDDEN / FORBIDDEN_EXCEPTION "Wrong password."
PAIR unknown-email   : GRAPHQL UNAUTHENTICATED / USER_NOT_FOUND "User not found"
PAIR anonymous       : REST 200 | GRAPHQL 200 (no error code — the root reaches the same lookup)
CONTROL registered-guard GET /auth/roles -> 200 (router-vs-guard distinction)
```

The carrier's token **completes the flow**: the loginToken the root issues is accepted by
`getAuthTokensFromLoginToken` and yields a 590-char ACCESS token, so the route was replaced, not
merely duplicated. The unknown-email leg reproduces the reference verbatim (code + subCode + message).
The wrong-password pair differs only in transport (REST 401 JSON body vs metadata
`FORBIDDEN`/`FORBIDDEN_EXCEPTION` inside a 200 envelope) and the message string is identical.

Origin caveat measured, not assumed: the root resolves a workspace only from a first host label
starting with `ws-` (`handlers.rs::workspace_labels_from_origin`), so the carrier leg needs
`http://ws-arolhryth7zrh8shtzk5jhv0w.localhost:3000`; the loopback origin answers
`WORKSPACE_NOT_FOUND`. The harness handles this by passing the workspace subdomain origin
(`tools/auth-e2e.sh` `COOKIE_WS_ORIGIN`, `tools/e2e/impersonation-success.inc.sh`).

## 5. Census

`../pins-flip-2026-12-05/census-2026-12-05.txt`: router registrations **39 → 36** across the five
auth files for this batch (routes.rs 10→8, account_tokens.rs 5→4). Lines naming the three dropped
paths in `rust/crates` + `rust/tools`: login-token 13→12, roles 10→3, resend 3→3 — the remaining
hits are the pins' own assertion literals, comments, and five manual probe tools listed in
`GATING.md` (none invoked by CI; `/auth/verify-email` already left them stale in an earlier close).

## 6. Flip — status

`../pins-flip-2026-12-05/flip.sh` runs BASELINE → FLIP A/B/C → RESTORE → RESTORED over the filter
`flow_is_routed_on_the_metadata_plane_only` (5 legs: check-user, current-user, credentials, roles,
resend). Each flip re-registers one dropped path with a surviving handler, so exactly the matching
pin should go `rc=101` while the other four stay green. Anchors dry-run-verified against the current
tree (both inserted routers printed correct).

**Measured 2026-12-05 02:46Z** in `../pins-flip-2026-12-05/flip-2026-12-05.log` (built with
`CARGO_TARGET_DIR=/tmp/nudge-target-auth-transport`, `-j 2`, after `MEM_ok free=53%`):

| leg | rc | `test result:` | the one FAILED |
| --- | --- | --- | --- |
| BASELINE | 0 | `ok. 5 passed; 0 failed; 2670 filtered out` | — |
| FLIP A (re-register `/auth/login-token`) | 101 | `FAILED. 4 passed; 1 failed` | `the_credentials_to_login_token_flow_is_routed_on_the_metadata_plane_only` |
| FLIP B (re-register `/auth/roles`) | 101 | `FAILED. 4 passed; 1 failed` | `the_roles_flow_is_routed_on_the_metadata_plane_only` |
| FLIP C (re-register `…/resend`) | 101 | `FAILED. 4 passed; 1 failed` | `the_resend_invitation_flow_is_routed_on_the_metadata_plane_only` |
| RESTORED | 0 | `ok. 5 passed; 0 failed` | — |

Every leg carries a `test result:` line, so none of them is a compile-error fake-red. Each flip
turned exactly one pin red with the other four green, and the three files restored
`cmp=byte_identical` with the path literals back to `1` each.

The old script's FLIP B (deleting the metadata dispatch arm) is deliberately **not** replayed: it
wrote into `metadata/api/handlers.rs`, owned by the meta-converge lane. The carrier-absence legs of
these pins are bound structurally instead — each pin `include_str!`s the tracked
`../metadata/api/handlers.rs`, so removing the arm turns the pin red in the gate with no edit needed.

## 7. Ledger effect — DERIVED, not measured

One dropped registration = one `route-extra` row. Together with the two closes in this batch:
29 → **26** `rest | route-extra` rows on my block. `sh rust/tools/measure-batch-ledger.sh` was not
run here; treat any difference from that arithmetic as the finding.
