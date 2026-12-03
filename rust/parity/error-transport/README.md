# Error transport parity (tasks #188, #185)

Two-sided live capture of the error contract on both GraphQL planes, plus the
client-side classification the reference performs on those tokens.

Reference: `http://127.0.0.1:3001` (read-only), probed as the app origin
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, workspace
`146e25fe-b7ca-4e0d-8e59-2c51e63d27e2`.
Port: `http://127.0.0.1:3022` (lane server, parity DB `nudge_ui_parity`,
workspace `225e7928-607e-438c-b6c2-950a7b675206`).

## Reproduce

```sh
# reference leg (needs a live reference + a token minted on that origin)
python3 probe-error-transport.py --target ref \
  --base http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 \
  --token-file /tmp/et-ref-token-longlive.json --out ref.json

# port leg (build first, then serve the lane on 3022)
cd ../.. && CARGO_TARGET_DIR=/tmp/nudge-target-error-code-transport \
  cargo build -j 2 -p nudge-server --bin nudge-server
LANE_PORT=3022 ./run-port-server.sh &
python3 mint-port-token.py --creds /tmp/nudge-parity-creds.json \
  --workspace-id 225e7928-607e-438c-b6c2-950a7b675206 --out /tmp/et-port-token.json
python3 probe-error-transport.py --target port --base http://127.0.0.1:3022 \
  --token-file /tmp/et-port-token.json --out port-before.json

python3 diff-captures.py ref.json port-before.json          # console
python3 diff-captures.py ref.json port-after.json --md rows-after.md
```

`mint-port-token.py` goes through the port's own exchange (`/auth/login-token`
then the `getAuthTokensFromLoginToken` metadata mutation, the same two calls as
`rust/tools/seed-parity-fixture.py:82-102`), so the token carries a real
`sub`/`workspaceId` claim set; it writes mode 0600 and prints only the decoded
claims. The port mints 30-minute access tokens, so the token in
`/tmp/et-port-token.json` is the one to keep for the `expired` leg and a second
file (`/tmp/et-port-token-2.json`) is minted for the post-fix re-capture.

The `expired` credential state cannot be minted on either side: the port signs
its own access tokens with a server-side lifetime, and the reference's signing
key is not available here, so both legs age a real token past its `exp` and then
replay the battery against it. `token_exp` in each capture JSON is the expiry
that was waited for.

```sh
# both sides issue 30 minute access tokens, so `expired` is reachable the same
# morning without touching either credential store
python3 probe-error-transport.py --target ref \
  --base http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 \
  --token-file /tmp/et-ref-token-longlive.json \
  --expired-token-file /tmp/et-ref-token-longlive.json \
  --states expired --out ref-expired.json
python3 probe-error-transport.py --target port --base http://127.0.0.1:3022 \
  --token-file /tmp/et-port-token-2.json \
  --expired-token-file /tmp/et-port-token.json \
  --states expired --out port-expired.json

# after the handlers.rs rebuild the same leg is re-run onto the new binary; the
# aged token is /tmp/et-port-token-2.json by then, so the live token rotates
python3 probe-error-transport.py --target port --base http://127.0.0.1:3022 \
  --token-file /tmp/et-fresh-token.json \
  --expired-token-file /tmp/et-port-token-2.json \
  --states expired --out port-after-expired.json

# browser leg: what the bundle does with a token the server rejects
node verify-reauth-browser.mjs --base http://127.0.0.1:3022 --route /objects/people \
  --token-file /tmp/et-port-token-2.json --label expired \
  --screenshot /tmp/et-app-expired-shipped.png
node verify-reauth-browser.mjs --base http://127.0.0.1:3022 --route /objects/people \
  --token-file /tmp/et-fresh-token.json --label valid \
  --screenshot /tmp/et-app-valid-shipped.png
```

14 read-only cases x 2 planes x 5 token states = 140 rows per capture, plus 28
rows per `expired` capture. Every query in `PROBES` reads; no mutation is
replayed against the reference.

`probe-error-transport.py` writes mode 0640 output and redacts every captured
secret (bearer tokens, signing keys, the seed password) out of `raw` before the
file is written, so the JSON in this directory is safe to commit. The tokens
themselves live only in `/tmp/et-*.json` with mode 0600.

## Measured reference behaviour

Both planes answer **HTTP 200** for every GraphQL error. The status carries no
contract; the `errors[].extensions` tokens do.

Check order, measured with the same query under six credential states:

| query | no token | present-but-malformed | tampered signature | unparsable JWT | expired | valid |
| --- | --- | --- | --- | --- | --- | --- |
| `/graphql` unknown root field | `UNAUTHENTICATED` "Authentication required" | `UNAUTHENTICATED` "Token invalid." | `UNAUTHENTICATED` "Token invalid." | `INTERNAL_SERVER_ERROR` | `UNAUTHENTICATED` "Token has expired." | `GRAPHQL_VALIDATION_FAILED` |
| `/graphql` syntax error | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `UNAUTHENTICATED` | `GRAPHQL_PARSE_FAILED` |
| `/metadata` unknown root field | `GRAPHQL_VALIDATION_FAILED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `UNAUTHENTICATED` | `GRAPHQL_VALIDATION_FAILED` |
| `/metadata` syntax error | `GRAPHQL_PARSE_FAILED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `UNAUTHENTICATED` | `GRAPHQL_PARSE_FAILED` |

So the guard order is **inverted between the planes**: `/graphql` authenticates
before it parses, `/metadata` parses and validates before it demands a
credential, and a *present but unusable* credential short-circuits both.
`/metadata read-baseline` with no token is the resolver-level exception:
`UNAUTHENTICATED` "Missing authentication token" (the root needs a session, the
document does not).

The `expired` leg is the sharpest form of that last clause: a token that parses,
carries a valid shape and is simply past its `exp` beats the parse/validation
error on **both** planes (all 28 rows of `ref-expired.json`), so the reference
guards on the credential whenever a credential is present, and only falls
through to the document checks when none is. All 28 `expired` rows on both planes
are content-identical between the sides and differ only in `extensions` key
order, so they are counted as `ORD` rather than content rows in `rows-before.md`.

`userFriendlyMessage` is polymorphic on the reference: an i18n descriptor
`{"id": "z+7x/s", "message": "..."}` on the auth middleware path, a bare string
on the metadata resolver path.

## Corrections to the task brief

1. **#185 asked for "validation before authentication" on `/graphql`.** The
   measurement inverts it: on `/graphql` authentication wins over parse and
   validation (rows above, and `probe-error-transport.py` captures 14 more).
   The port's `query/entry/graphql.rs` guard order is therefore already right
   and must not be changed; the port's `/metadata` order
   (`metadata/api.rs:222-227`) is also already right.
2. **#185 claimed `/metadata` emits no GraphQL `extensions` at all.** Every
   `/metadata` error row in `ref.json` carries `extensions`.
3. **#188 claimed a token-expiry restart happens by HTTP status.** There is no
   re-auth path in the port at all: no `location.reload`, no 401 check, no
   session-expiry handling anywhere in `front-app` or `front-core` (grep for
   `reload()` / `== 401` returns nothing). The only sign-out is user-initiated
   (`layout.rs:579-583`, `settings.rs:355`). `app.rs:217` sets
   `data-auth-result="err"` on a stale token and leaves the shell in place.

## Reference client contract

Recovered from the reference's own served bundle (`/assets/index-D_gRoLXE.js`,
error-link body, and the `is-graphql-error-of-type.util` chunk). Ported to
`front-core/src/client.rs` as `ErrorAction` + `ClientError::action()`:

```js
vQ = e => e.extensions?.subCode === "SESSION_SUPERSEDED"
bQ = e => e.extensions?.code === "UNAUTHENTICATED" || e.message === "Unauthorized"
isAuthenticationError(e) = ApolloHttpError.is(e) && e.statusCode === 401   // REST ops only
isPayloadTooLargeError(e) = ApolloHttpError.is(e) && e.statusCode === 413
```

The link iterates the GraphQL errors and **the first one decides**: unauthenticated
tokens clear the session and route to the sign-in page, `APP_VERSION_MISMATCH`
toasts `extensions.userFriendlyMessage`, the codes
`NOT_FOUND, BAD_USER_INPUT, FORBIDDEN, CONFLICT, METADATA_VALIDATION_FAILED,
RATE_LIMITED, QUOTA_EXHAUSTED, INTERNAL_SERVER_ERROR` are swallowed,
`USER_INPUT_ERROR` is swallowed only when `extensions.isExpected === true`,
anything else is reported.

## What changed here

- `front-core/src/client.rs`: `ClientError::Response` now carries the
  `extensions.code` (or the REST `error` field) as `code`; a GraphQL envelope
  arriving on a non-2xx status is decoded into `ClientError::GraphQl` with its
  extensions intact instead of being collapsed to `Transport("HTTP {status}")`
  (wasm) or dropped by `.error_for_status()` (reqwest); added
  `ErrorAction`/`error_action()` and the `ClientError` predicates above, with
  the measured reference bodies pinned as unit-test fixtures.
- `front-app/src/auth.rs`: `fetch_current_user_for()` applies the reference
  action at the session choke point - a `ReAuthenticate` classification calls
  `AuthState::sign_out()`, which `layout.rs:973-977` already turns into a
  navigation to the sign-in route (the reference's
  `onUnauthenticatedError` -> `navigate(ae.SignInUp)`). Measured in a browser
  against this lane's own bundle: an aged token leaves `/objects/people` at
  `/welcome` with `nudge.token` removed from local storage
  (`/tmp/et-bv-exp3.txt`: `tokenStored false`, `signOutVisible true`), and a
  fresh token renders the people grid with `data-auth-result="ok"`,
  `data-auth-user="loaded"` and one `.record-table-row`
  (`/tmp/et-bv-val3.txt`).
- `run-port-server.sh` forces `NUDGE_FRONTEND_DIST` to this worktree's bundle.
  `/tmp/nudge-server.env` exports the variable pointing at the main checkout, so
  the first browser legs silently tested main's wasm: the expired-token run
  showed the token still stored and no navigation, which was a wrong-bundle
  artefact rather than a client defect. The lane bundle now wins unless
  `FRONTEND_DIST_OVERRIDE` says otherwise, and
  `curl -s http://127.0.0.1:3022/objects/people | grep -o 'nudge-front-app-[0-9a-f]*_bg.wasm'`
  is the check that the served hash is the one in
  `rust/crates/front-app/dist`.
- `metadata/api/handlers.rs`: the batch member-role fetch moved to
  `MEMBER_ROLE_BATCH_SQL` and gained `AND rt."userWorkspaceId" IS NOT NULL`, so a
  workspace/application-targeted `roleTarget` row no longer fails the
  `MemberRoleOwnerRow` decode and takes `currentUser` down with it (the
  per-member fetch at `handlers.rs:2191-2204` already only reads owner-scoped
  grants). `/metadata read-baseline` with a valid token went from
  `INTERNAL_SERVER_ERROR` to `{"data":{"currentUser":{...}}}`, which is the one
  ledger row this lane moved on its own.
  `a_role_target_with_no_owner_leaves_the_member_role_batch_readable`
  (`handlers.rs:6136`) builds the same shape the parity DB holds -
  `31dbf99f-ee65-4b03-8653-a4d64270ec68` carries `targetApplicationId` and a NULL
  `userWorkspaceId`, which is legal because `CHK_role_target_single_entity` needs
  exactly one non-null entity column - and the guard's necessity is proven by
  deleting it: the test then fails at the decode with
  `ColumnDecode { index: "user_workspace_id", source: UnexpectedNullError }`, the
  same error the live server returned.

## Open rows

`rows-before.md` carries the per-row verdict for all 140 rows (21 exact,
28 key-order-only, 91 content). `rows-after.md` is the same battery re-run
against the rebuilt lane server: 22 exact, 28 key-order-only, 90 content. The row
that moved is `/metadata read-baseline` with a valid token, closed by the
`metadata/api/handlers.rs` fix above; the client rows are pinned by
`front-core/src/client.rs` unit tests against these captured bodies.

### A row class the ledger does not carry yet: `content-type`

`diff-captures.py` folds `content-type` into body equality, so the exact /
key-order / content split it prints understates what differs. Reclassified straight
from the four captures (`ref.json` + `ref-expired.json` against `port-after.json` +
`port-after-expired.json`, 168 rows) by comparing status, the raw body, the
order-insensitive body, and `content-type`:

| class | rows | which |
| --- | --- | --- |
| exact | 21 | `/graphql` `none` (14), `/metadata` `none` (`read-baseline`, `typename`, `unknown-root-field`), `/graphql` `valid` (2), `/metadata` `valid` (2) |
| extensions key order only | 42 | `/graphql` `garbage`, `bad-signature`, `expired` - 14 each |
| extensions key order **and** `content-type` | 44 | `/metadata` `garbage`, `bad-signature`, `expired` - 14 each - plus `/graphql` `valid` `bad-enum-literal`, `bad-filter-operator` |
| `content-type` only | 1 | `/graphql` `valid` `read-baseline` |
| content differs | 60 | 28 of them are the `garbage-jwt` class (open row 1); the rest are `none`/`valid` validation rows missing `locations` (open rows 3-5) plus fixture identity - each side has its own workspace and user ids, so a `valid` data row can never be byte-equal across two databases |

53 rows carry a `content-type` difference: 42 `/metadata` guard rows and 11
`/graphql` `valid` rows. Measured matrix:

| plane / state | reference | port |
| --- | --- | --- |
| `/metadata` guard answers: `garbage`, `bad-signature`, `expired` (42 rows) | `application/json` | `application/json; charset=utf-8` |
| `/metadata` `none`, `valid` (28 rows) | `application/json; charset=utf-8` | `application/json; charset=utf-8` |
| `/graphql` `valid`, the 11 rows whose envelope keeps `"data"` | `application/json` | `application/json; charset=utf-8` |
| `/graphql` `valid` `typename`, `unknown-root-field`, `syntax-error` | `application/json; charset=utf-8` | `application/json; charset=utf-8` |
| `/graphql` the four error states (56 rows) | `application/json` | `application/json` |

So the reference picks the writer per response. On `/metadata` the credential
guard answers bare `application/json` and the GraphQL layer answers with charset.
On `/graphql` the split is by answerer: the bare rows are the ones whose envelope
carries `"data"` (Twenty's own executor), the charset rows are
`{"errors":[...]}`-only parse/validation answers plus `query { __typename }`, which
the GraphQL library answers before the custom executor runs. The port has no bare
answer left on `/metadata` at all: `metadata/api.rs:70` declares
`JSON_CONTENT_TYPE = "application/json"` and writes it at `:894`/`:1774`, then the
global `routes/mod.rs:77` `json_content_charset` layer
(`routes/json_charset.rs:20-37`) rewrites every bare JSON response to charset
because `keeps_bare_content_type` (`:11-18`) exempts only `/graphql` and
`/rest` 401/403. On `/graphql` the port stamps `SERIALISED_JSON`
(`query/entry/graphql.rs:92`) on every `valid` answer at `:424`, `:436`, `:472`
and `:615`. Neither file belongs to this lane, so this is handed to main as a
42-row class (`/metadata` guard + `expired` rows) and an 11-row class
(`/graphql valid`): in `json_charset.rs`, exempt the `/metadata` guard answers
from the rewrite; in `graphql.rs`, pass bare `application/json` into
`error_response_with` whenever the payload keeps its `"data"` key (the existing
`request_error`/`root_key` branch at `:448-460` already knows which envelope is
being written) and leave the library-shaped answers on `SERIALISED_JSON`.

Ranked by rows closed, with the file each patch belongs in:

1. **28 rows - `garbage-jwt` (every case, both planes).** A structurally
   well-formed JWT whose payload is not JSON answers
   `{"errors":[{"message":"Internal Server Error","extensions":{"code":"INTERNAL_SERVER_ERROR"}}]}`
   on the reference, and `UNAUTHENTICATED`/`"Token invalid."` on the port.
   `jsonwebtoken::verify` deserialises the payload before checking the
   signature, so an unparsable payload escapes the guard as an unhandled error,
   while a tampered signature (the `bad-signature` state) is a clean
   `UNAUTHENTICATED`. The port collapses both into one error at
   `auth/jwt_service.rs:265` (the HS256 branch decodes the payload JSON before
   the MAC check, same order as the reference) and
   `auth/jwt_service.rs:229-234`. Patch: when base64url decodes but JSON does
   not, return an internal error (reference message `"Internal Server Error"`,
   no `subCode`, no `userFriendlyMessage`); keep `"Token invalid."` for
   signature/format failures. Pin in `auth/jwt_service.rs` tests: the
   `node_signed_legacy_hs256_token_verifies` fixture with a non-JSON payload
   must classify as internal, not unauthenticated.
2. **86 rows - extensions key order, mirrored at both construction sites.** On the
   credential path (14 cases x 3 unusable-token states x 2 planes = 84 rows, plus
   `/graphql valid` `bad-enum-literal` and `bad-filter-operator`) the two sides
   order the same three keys in opposite ways:
   - *Guard* rows: reference `userFriendlyMessage, subCode, code` - where
     `userFriendlyMessage` is an **object** `{"id":"z+7x/s","message":"You must be
     authenticated to perform this action."}` on `/metadata` and a plain string on
     `/graphql` - port `subCode, userFriendlyMessage, code`. Sites:
     `metadata/api.rs:76-105` (`from_auth_error`, core-workflows) and the core-plane
     auth error constructor. The reference's own `"Authentication required"` and
     `"Missing authentication token"` rows use `subCode` first, so even inside the
     reference two guard sites differ; the `none`-state rows are the ones that match
     today.
   - *Executor* rows: reference `subCode, userFriendlyMessage, code`, port
     `userFriendlyMessage, subCode, code`, because `friendly_graphql_error`
     (`query/entry/graphql.rs:590-603`) inserts `userFriendlyMessage` into the
     extensions map before `with_sub_code` adds `subCode`. One-line fix (build the
     map in the reference's order) in a file this lane must not edit.
3. **16 rows - `/metadata` validation errors carry no `locations`.** The
   reference emits graphql-js locations, and for variable rows it emits two, in
   this order: use-site then declaration
   (`bad-variable` `[1:14, 1:39]`, `bad-variable-value` `[1:19, 1:46]`,
   `undeclared-variable` `[1:21, 1:1]`). Sites: `metadata/api/selection.rs:12167`,
   `:12224`, `:12247` and `metadata/api/validation_rules.rs:109`, `:125` (all
   core-workflows). Note `metadata/api/errors.rs:39` (`with_location`, owned
   here) only stores one location, so it needs
   `with_locations(&[(line, column)])` for those rows to be reachable; that is
   deliberately not added while every caller is in another lane.
4. **9 rows - `/graphql` core-plane decisions on a valid token**
   (`query/entry/graphql.rs`, off-limits to this lane):
   - `bad-variable`, `bad-variable-value`, `unknown-arg`: the reference rejects
     with `{"subCode":"INVALID_QUERY_INPUT","userFriendlyMessage":"An error
     occurred.","code":"BAD_USER_INPUT"}` and `data.people: null`; the port
     coerces and answers `{"data":{"people":{"id":null}}}` with no error.
     Messages: `Invalid argument: "first" must be a number` and
     `Argument not allowed: notAnArg`.
   - `missing-required-arg`: same message (`Missing filter argument`) but the
     port omits `subCode`/`userFriendlyMessage`.
   - `unknown-input-field`: message must be the reference's filter-help
     sentence (`Object person doesn't have any "notAField" field. Filter keys
     must be field names or and/or/not, with operators nested under a field:
     { <fieldName>: { <operator>: <value> } }.`) with
     `userFriendlyMessage: "Invalid filter : person object doesn't have any
     \"notAField\" field."`; the port answers
     `Field metadata not found for field: notAField`.
   - `deep-field`, `undeclared-variable`, `unused-variable`: the reference
     returns data, the port errors. The core plane does not run the
     unused/undeclared-variable or depth rules that the metadata plane does.
5. **4 rows - wording and depth messages on both planes**: reference
   `Syntax Error: Expected Name, found <EOF>.` + locations vs the port's
   `Syntax Error: Unexpected <EOF>.` (`metadata/api/graphql.rs:969`, `:1115`);
   `Variable "$id" is never used in operation "Unused".` + locations vs
   `Variable "$id" is never used.` (`metadata/api/graphql.rs:451`);
   `Maximum introspection depth exceeded` + `[1:9]` vs
   `Too many nested fragment spreads.` (`metadata/api/graphql.rs:1399`), which
   the reference never returns for this query at any depth.
6. **1 row - closed by this lane: `/metadata read-baseline` with a valid token.**
   The port had answered
   `INTERNAL_SERVER_ERROR` with
   `error occurred while decoding column "user_workspace_id": unexpected null;
   try decoding as an Option` where the reference returns the row. The cause is
   not the credential and not the user: `workspace_member_rows` loads every
   member's roles in one batch (`metadata/api/handlers.rs:2024`) into
   `MemberRoleOwnerRow { user_workspace_id: Uuid }`
   (`metadata/api/handlers.rs:1981-1985`), while `core.roleTarget.userWorkspaceId`
   is nullable and the parity fixture has exactly one such row -
   `31dbf99f-ee65-4b03-8653-a4d64270ec68` ("Bulk Event Webhook Role", workspace
   `7314bbe4-f513-487e-92d3-4f96202edb0d`, `userWorkspaceId IS NULL`). Because the
   batch carries no workspace predicate, one orphan row in any workspace on the
   shared DB broke `currentUser` for every workspace, which was also why the app
   shell could not render against `nudge_ui_parity` - it does now, with
   `data-auth-result="ok"` and one grid row. This lane's
   `metadata/api/handlers.rs` adds `AND rt."userWorkspaceId" IS NOT NULL` to the
   batch (`MEMBER_ROLE_BATCH_SQL`), which is what the per-member fetch already
   does by binding an owner id (`metadata/api/handlers.rs:2191-2204`); the batch
   now skips owner-less grants instead of failing. Pinned by
   `a_role_target_with_no_owner_leaves_the_member_role_batch_readable`, which
   asserts the fetch decodes and that the orphan grant reaches no member.
   Still open: the batch scans `core.roleTarget` across every workspace with no
   `workspaceId` predicate (`metadata/api/handlers.rs:2024-2029`).
7. **client residuals, in files this lane does not own**:
   `front-core/src/sse.rs:358-363` reads no body on a non-200 and invents
   `"event stream request failed"`, so the reference's
   `EVENT_STREAM_ALREADY_EXISTS` sub-code cannot reach a caller (this lane only
   added the now-required `code: None`); the reference swallows the codes in
   section "Reference client contract" instead of toasting them, and the port's
   error toasts are raised per call site (`front-app/src/pages/onboarding.rs`
   and `front-app/src/records.rs`) rather than from one classifier, so the
   swallow set has no single home yet. `fetch_current_user_for()` needs the same
   swap at three sites, each of which already holds an `AuthState` in scope:
   `front-app/src/app.rs:217` (`fetch_current_user(&token)` ->
   `fetch_current_user_for(&auth, &token)`, the clone declared at `app.rs:215`),
   `front-app/src/layout.rs:953` (`fetch_current_user(&user_token)` ->
   `fetch_current_user_for(&auth_for_user, &user_token)`, the clone at
   `layout.rs:949`) and `front-app/src/pages/onboarding.rs:350`
   (`fetch_current_user_for(&auth, &token)` inside `apply_session`). Without
   those three the re-auth action only runs during sign-in.
