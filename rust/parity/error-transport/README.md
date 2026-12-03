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

# the targeted parser battery: read-only shapes, /metadata, valid token only.
# parser-cases.json is the union of the five batteries that were run (36 cases);
# parser-ref.json / parser-before.json / parser-after.json hold the 30 rows that are
# parser shapes (parser-rows.md), and excluded-rows.json holds the other 6.
python3 probe-error-transport.py --target ref --planes /metadata --states valid \
  --extra-queries parser-cases.json \
  --token-file /tmp/et-ref-token-longlive.json --out parser-ref.json
python3 probe-error-transport.py --target port --planes /metadata --states valid \
  --extra-queries parser-cases.json --token-file /tmp/et-port-token-4.json \
  --out parser-after.json
# parser-before.json is the same leg against a server built from main@5d7ad215

# after merging main, everything above re-runs as one job: it rebuilds the lane
# binary, restarts :3022 on that binary, mints a fresh token, captures the three
# batteries and their tables, then the quality legs. Markers land in
# /tmp/et-postmerge-run.log, leg verdicts in /tmp/et-legs-merged.log.
LANE_PORT=3022 ./re-measure-post-merge.sh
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
replay the battery against it. Each capture JSON now records both deadlines:
`token_exp` is the `--token-file` token's expiry and `expired_token_exp` /
`expired_token_age_seconds` the aged one actually sent, and every row carries
`token_exp_used` plus `expired_by_seconds` so the branch that fired is readable per row.
That distinction matters: the pre-fix `port-expired.json` was captured with both files
already past `exp` (primary `iat` 07:30:50, `exp` 08:00:50, captured 08:05:01 +0700), while
the post-fix re-capture passed a live primary (`/tmp/et-port-token-4.json`, `exp`
09:52:03) and the aged `/tmp/et-port-token-2.json` (`exp` 08:01:43) as `--expired-token-file`
at 09:22:47 - so its `token_exp` alone reads as if the leg ran on an unexpired token, which
it did not. The branch evidence is the body: all 28 rows on both planes and both sides
answer `"Token has expired."` with `code: UNAUTHENTICATED`, `subCode: UNAUTHENTICATED` and
the object `userFriendlyMessage` `{"id":"z+7x/s", …}`, never the `"Token invalid."` text the
tampered and garbage states produce. `ref-expired.json` likewise: `iat` 07:27:20, `exp`
07:57:20, captured 08:05:00.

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

# after a server rebuild the same leg is re-run onto the new binary; the aged
# token is still /tmp/et-port-token-2.json, but the live token must be re-minted
# (30-minute TTL), which is /tmp/et-port-token-4.json for the final capture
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
document does not). That guard wording is exact on both sides, but only 3 of the 14
`/metadata` `none` rows are byte-identical (`read-baseline`, `typename`,
`unknown-root-field`): for the other 11 the reference emits its validation error
*after* the guard error and carries `locations` on it. Six are byte-identical after
the parser commit (`read-baseline`, `typename`, `unknown-root-field`, `syntax-error`,
`undeclared-variable`, `unused-variable`); the remaining 8 are the rows where the
reference attaches coordinates the port never emits (open rows 3 and 7). All 14
`/graphql` `none` rows are exact.

The `expired` leg is the sharpest form of that last clause: a token that parses,
carries a valid shape and is simply past its `exp` beats the parse/validation
error on **both** planes (all 28 rows of `ref-expired.json`), so the reference
guards on the credential whenever a credential is present, and only falls
through to the document checks when none is. All 28 `expired` rows on both planes
are content-identical between the sides and differ only in `extensions` key
order, so they are counted as `ORD` rather than content rows in `rows-before.md`.

`userFriendlyMessage` is polymorphic on the reference, and the split is by *which layer
answered*, not by plane. Measured over `ref.json` + `ref-expired.json`: the credential-guard
rows carry the i18n descriptor `{"id": "z+7x/s", "message": "You must be authenticated to
perform this action."}` on **both** planes (42 `/graphql` rows - 14 cases x `none`/`garbage`/
`bad-signature` - plus 28 `/metadata` rows for `garbage`/`bad-signature`, and all 14 expired
rows on each plane), while a bare string appears in only two places: the 7 `/graphql` `valid`
`BAD_USER_INPUT` rows (`"An error occurred."`, or the filter-help sentence on
`unknown-input-field`) and the single `/metadata read-baseline none` row
(`"You must be authenticated to perform this action."`). Comparing the shapes row by row,
33 rows disagree: 28 are the `garbage-jwt` class, where the reference's
`INTERNAL_SERVER_ERROR` body carries **no** `userFriendlyMessage` and the port answers the
guard envelope with the descriptor; 4 are `/graphql valid` rows
(`bad-variable`, `bad-variable-value`, `missing-required-arg`, `unknown-arg`) where the
reference emits the string and the port emits no `extensions` at all; the last is
`/graphql unknown-input-field valid`, where both are strings but the port says
`"An error occurred."` for the reference's filter-help sentence.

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
   (`layout.rs:582-586`, `settings.rs:355`). `app.rs:218` sets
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
  `AuthState::sign_out()`, which `layout.rs:995-998` already turns into a
  navigation to the sign-in route (the reference's
  `onUnauthenticatedError` -> `navigate(ae.SignInUp)`). Measured in a browser
  against this lane's own bundle: an aged token leaves `/objects/people` at
  `/welcome` with `nudge.token` removed from local storage
  (`/tmp/et-bv-exp3.txt`: `tokenStored false`, `signOutVisible true`), and a
  fresh token renders the people grid with `data-auth-result="ok"`,
  `data-auth-user="loaded"` and one `.record-table-row`
  (`/tmp/et-bv-val3.txt`). That pair of legs was measured with a **temporary** swap of
  `app.rs:218` to `fetch_current_user_for(&auth, &token)`; the branch does not carry it
  (`app.rs`, `layout.rs` and `pages/onboarding.rs` belong to other lanes), so on this tip
  the action runs on the sign-in path only - see open row 9.
- `run-port-server.sh` forces `NUDGE_FRONTEND_DIST` to this worktree's bundle.
  `/tmp/nudge-server.env` exports the variable pointing at the main checkout, so
  the first browser legs silently tested main's wasm: the expired-token run
  showed the token still stored and no navigation, which was a wrong-bundle
  artefact rather than a client defect. The lane bundle now wins unless
  `FRONTEND_DIST_OVERRIDE` says otherwise, and
  `curl -s http://127.0.0.1:3022/objects/people | grep -o 'nudge-front-app-[0-9a-f]*_bg.wasm'`
  is the check that the served hash is the one in
  `rust/crates/front-app/dist`.
- `metadata/api/graphql.rs` (with `with_locations` added to
  `metadata/api/errors.rs:43`): the hand-written parser now answers the way
  graphql-js does, which is what the reference's `/metadata` plane is. Token-describing
  messages (`Syntax Error: Expected Name, found <EOF>.`,
  `Syntax Error: Unexpected Name "banana".`), 1-based line/column of the offending
  token instead of a byte offset, the `$`-sigil and `{` expectations worded from
  `expectToken`, and the two variable rules carrying the operation name
  (`Variable "$a" is never used in operation "Two".` - dropped for an anonymous
  operation) with the reference's coordinates: use-site then operation head for the
  undefined rule, the declaration for the unused rule, one row per use rather than one
  per name. The parser records the new positions (`VariableDefinition.line/column`,
  `ParsedOperation.line/column`, `ParsedDocument.unresolved_variables`) and the rules
  resolve the operation through `operationName` the way `matched_operation` already
  did. Because `query/entry/graphql.rs:33` imports this same parser, the core plane moved
  with it: `/graphql syntax-error valid` went from a content difference to byte-exact.
  26 of 30 targeted shapes are exact and 7 rows of the main battery moved
  (`parser-rows.md`); three existing tests were strengthened with location pins rather
  than replaced.
- `metadata/api/handlers.rs` is **owned by the core-workflows lane** and this
  branch carries no change to it. One measured fix belongs there: the batch
  member-role fetch needs `AND rt."userWorkspaceId" IS NOT NULL` so a
  workspace/application-targeted `roleTarget` row stops failing the
  `MemberRoleOwnerRow` decode and taking `currentUser` down with it (open row 8).
  The patch, the sqlx `ColumnDecode` failure it prevents and its pinning test
  (`a_role_target_with_no_owner_leaves_the_member_role_batch_readable`) live in
  commit `94bd60c4` on this branch for that lane to take; until it lands,
  `/metadata read-baseline` with a valid token stays a content-differing row.

## Open rows

`rows-before.md` carries the per-row verdict for all 140 main-battery rows
against the pre-fix server, `rows-after.md` the same battery re-run against the
rebuilt lane server. `diff-captures.py` compares status + the error bodies with
keys sorted + `content-type`, and counts 49 of 140 matching before the parser
commit and 56 after (28 of those byte-identical) with 84 diverging; the
five-class table below is over all 168 rows, expired-token battery included.
Seven rows moved `content differs -> exact` on the parser commit alone:
`/graphql` `syntax-error` (valid) and, on `/metadata`, `syntax-error`,
`undeclared-variable` and `unused-variable` in both the `none` and `valid`
credential states (the `none`-state rows were already token-free and exact except
for the message/location text). `/metadata read-baseline` with a valid token did
**not** move on this branch - the handlers fix behind it is handed to
core-workflows (open row 8). The client rows are pinned by `front-core/src/client.rs`
unit tests against these captured bodies.

A second, targeted battery isolates the parser: 30 syntax and variable-definition
cases, both planes, `parser-ref.json` / `parser-before.json` / `parser-after.json`
with the per-row table in `parser-rows.md`. **26 of 30** are now exact on message,
locations and code; before the parser commit two of thirty even had the right error
list and none carried a location. The 4 that still differ are named there and share
one cause outside this lane's files.

### A row class the ledger does not carry yet: `content-type`

`diff-captures.py` folds `content-type` into body equality, so the exact /
key-order / content split it prints understates what differs. Reclassified straight
from the four captures (`ref.json` + `ref-expired.json` against `port-after.json` +
`port-after-expired.json`, 168 rows) by comparing status, the raw body, the
order-insensitive body, and `content-type`:

| class | rows | which |
| --- | --- | --- |
| exact | 28 | `/graphql` `none` (14), `/metadata` `none` (6: `read-baseline`, `typename`, `unknown-root-field`, `syntax-error`, `undeclared-variable`, `unused-variable`), `/graphql` `valid` (3: `syntax-error`, `typename`, `unknown-root-field`), `/metadata` `valid` (5) - the parser commit added the last seven |
| extensions key order only | 42 | `/graphql` `garbage`, `bad-signature`, `expired` - 14 each |
| extensions key order **and** `content-type` | 44 | `/metadata` `garbage`, `bad-signature`, `expired` - 14 each - plus `/graphql` `valid` `bad-enum-literal`, `bad-filter-operator` |
| `content-type` only | 1 | `/graphql` `valid` `read-baseline` |
| content differs | 53 | 28 of them are the `garbage-jwt` class (open row 1); `none`/`valid` validation rows that still miss `locations` or an entire rule (open rows 3, 5, 7) plus fixture identity - each side has its own workspace and user ids, so a `valid` data row can never be byte-equal across two databases |

The class table is the direct split over 168 rows, so the guard rows appear once in
the main battery (`garbage`, `bad-signature`) and once in the expired battery
(`expired`), which is why the `key-order only` line reads 42 rather than 28.
Counting `content-type` differences on their own: 67 rows differ - 14 each for
`/metadata` `garbage`, `bad-signature`, `expired`, `garbage-jwt` and 11 `/graphql`
`valid` rows. Of those, 45 differ on nothing else (44 key order, 1 raw-identical
body), and the 22 that also differ on content are the 14 `/metadata` `garbage-jwt`
rows plus the 8 `/graphql` `valid` rows where the two sides make different decisions
(open row 4). Measured matrix:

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
answer left on `/metadata` at all - 56 of its rows differ on `content-type`, plus 11 on
`/graphql`: `metadata/api.rs:70` declares
`JSON_CONTENT_TYPE = "application/json"` and writes it at `:975`/`:1855`, then the
global `routes/mod.rs:77` `json_content_charset` layer
(`routes/json_charset.rs:20-37`) rewrites every bare JSON response to charset
because `keeps_bare_content_type` (`:11-18`) exempts only `/graphql` and
`/rest` 401/403. On `/graphql` the port stamps `SERIALISED_JSON`
(`query/entry/graphql.rs:92`) on every `valid` answer at `:424`, `:436`, `:472`
and `:615`. Neither file belongs to this lane, so this is handed to main as a
56-row class (`/metadata` guard + `expired` + `garbage-jwt` rows) and an 11-row class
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
     `userFriendlyMessage` is the **object** `{"id":"z+7x/s","message":"You must be
     authenticated to perform this action."}` on both planes, the shape note above
     measuring it as the guard layer's own decision rather than a per-plane one - port
     `subCode, userFriendlyMessage, code`. Sites:
     `metadata/api.rs:76-105` (`from_auth_error`, core-workflows) and the core-plane
     auth error constructor. The reference's own `"Authentication required"` and
     `"Missing authentication token"` rows use `subCode` first, so even inside the
     reference two guard sites differ; the `none`-state rows are the ones that match
     today.
   - *Executor* rows: reference `subCode, userFriendlyMessage, code`, port
     `userFriendlyMessage, subCode, code`, because `friendly_graphql_error`
     (`query/entry/graphql.rs:590-603`) inserts `userFriendlyMessage` into the
     extensions map before `with_sub_code` adds `subCode`. The patch for that lane:

     ```rust
     fn friendly_graphql_error(
         mut error: GraphQlError,
         sub_code: &str,
         user_friendly_message: &str,
     ) -> GraphQlError {
         error = error.with_sub_code(sub_code);

         if let Some(object) = error.extensions.as_object_mut() {
             object.insert(
                 String::from("userFriendlyMessage"),
                 Value::String(user_friendly_message.to_string()),
             );
         }

         error
     }
     ```
3. **14 rows - `/metadata` validation errors carry no `locations`.** Every one of
   them now matches the reference on message; only the coordinates are missing. The
   reference emits graphql-js locations, and for variable rows it emits two, use-site
   after declaration:
   `bad-variable` `[1:14, 1:39]`, `bad-variable-value` `[1:19, 1:46]`,
   `unknown-arg` `[1:17, 1:9]` (the argument, then the field), `unknown-input-field`
   `[1:27, 1:57]`, `bad-filter-operator` `[1:49, 1:76]`, `missing-required-arg`
   `[1:9]`, `bad-enum-literal` `[1:40]`. Sites:
   `metadata/api/selection.rs:12074` (enum value), `:12181` (input field), `:12224`
   (unknown argument), `:12238` (missing argument), `:12261` (variable type
   mismatch), `metadata/api/validation_rules.rs:101`, `:109`, `:125`, and
   `metadata/api/views.rs:321` - all core-workflows. What this lane made available
   for them: `with_locations(&[(line, column)])` at
   `metadata/api/errors.rs:43` (multi-coordinate, since the reference emits two), and
   the parser coordinates for the operation head (`graphql.rs:88-113`
   `VariableDefinition.line/column`, `ParsedOperation.line/column`) and every
   `$name` use the parser cannot resolve
   (`ParsedDocument.unresolved_variables`, `metadata/api/graphql.rs:127`). Three
   coordinate kinds the
   schema-typed rules need are still not recorded, because recording them changes a
   shared struct and every consumer of it lives outside this lane's files:
   argument-name positions and input-object field positions
   (`FieldSelection.arguments: Vec<(String, Value)>` at `metadata/api/graphql.rs:34`
   keeps no position, and the nested input object is flattened to a `Value`),
   literal positions (`Lit` is dropped during value parsing, so an enum-value error
   cannot say column 40), and the use-site of a *declared* variable
   (`Parser.used_variables: Vec<String>` at `metadata/api/graphql.rs:664` stores
   names only). `FieldSelection.line/column` (`:32-33`) is the one field coordinate
   already available, which is what the `[1:9]` rows need.
4. **8 rows - `/graphql` core-plane decisions on a valid token**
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
     unused/undeclared-variable or depth rules that the metadata plane does. Measured
     answers: `undeclared-variable` -> `{"data":{"people":{"id":null}}}`,
     `unused-variable` -> `{"data":{"people":{"id":null}}}`. The rows come from
     `core_validation_errors` calling the metadata parser's rules unconditionally at
     `query/entry/graphql.rs:359`. The reference tolerates both cases on the whole
     `/graphql` plane (a `Workspace`-classified root is the one probed here), so the
     patch for that lane is to drop the call - `let variable_errors = Vec::new();` at
     `:359`, with the `errors.extend(variable_errors)` at `:364` then carrying nothing -
     and re-capture, because the port has to answer with the `data` envelope rather than
     an empty error list. Two existing pins assert the current behaviour and would have
     to be re-pointed at the measured reference answer, not deleted:
     `a_served_core_root_reports_only_the_variable_rule`
     (`query/entry/graphql.rs:10400`) and
     `a_workspace_root_is_rejected_on_its_variables_before_it_runs` (`:10411`).
5. **2 rows left from the wording class - `deep-field` on both planes.** The
   syntax-wording and variable-rule rows this row used to describe are closed by the
   parser commit (`metadata/api/graphql.rs`): the port now says
   `Syntax Error: Expected Name, found <EOF>.` at the token rather than
   `Syntax Error: Unexpected <EOF>.`, names the blocking token
   (`Unexpected Name "banana".`), carries the operation name in the unused-variable
   rule (`Variable "$id" is never used in operation "Unused".`) and emits both
   coordinates for the undeclared-variable rule. What remains is the depth answer:
   the reference returns `Maximum introspection depth exceeded` at `[1:9]`, and on the
   `none` state leads with three
   `GraphQL introspection has been disabled, but the requested query contained the
   field "..."` rows; the port returns `Too many nested fragment spreads.` with no
   location. That message comes from the metadata selection layer, not the parser.
7. **1 row - the metadata plane never reports a field that does not exist.** On
   `bad-filter-operator`, `unknown-input-field` and the four multi-variable parser
   cases (`parser-rows.md`), the reference *leads* with
   `Cannot query field "id" on type "ObjectConnection".` at the selection's own
   coordinate; the port answers nothing. `unknown-root-field` shows the rule does
   exist for roots (`Cannot query field "thisRootFieldDoesNotExist" on type "Query".`
   at `[1:9]`, which the port matches exactly), so what is missing is the same rule
   applied inside a connection/list type. Emitter: `metadata/api/selection.rs`
   (core-workflows); the `[1:57]`/`[1:76]` coordinates it needs are already on
   `FieldSelection.line/column`.
8. **1 row - closed by this lane and handed back: `/metadata read-baseline` with a
   valid token.** The port had answered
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
   shared DB broke `currentUser` for every workspace - which is also why the app
   shell cannot render against `nudge_ui_parity` on this branch's tip. With the guard
   in place it does: `data-auth-result="ok"` and one grid row, captured while
   commit `94bd60c4` was live on :3022. The fix is
   `AND rt."userWorkspaceId" IS NOT NULL` on the batch
   (`MEMBER_ROLE_BATCH_SQL`), which is what the per-member fetch already does by
   binding an owner id (`metadata/api/handlers.rs:2191-2204`); the batch then skips
   owner-less grants instead of failing. `94bd60c4` carries that patch plus
   `a_role_target_with_no_owner_leaves_the_member_role_batch_readable`, which asserts
   the fetch decodes and that the orphan grant reaches no member; its necessity is
   proven by deleting the guard, after which the test fails at
   `ColumnDecode { index: "user_workspace_id", source: UnexpectedNullError }` - the
   same error the live server returned. `4341ad57` restores `handlers.rs` to base so
   this branch touches nothing core-workflows owns, so the row stays open until that
   lane takes the commit.
   Still open even with the guard: the batch scans `core.roleTarget` across every
   workspace with no `workspaceId` predicate (`metadata/api/handlers.rs:2024-2029`).
9. **client residuals, in files this lane does not own**:
   `front-core/src/sse.rs:358-363` reads no body on a non-200 and invents
   `"event stream request failed"`, so the reference's
   `EVENT_STREAM_ALREADY_EXISTS` sub-code cannot reach a caller (this lane only
   added the now-required `code: None`); the reference swallows the codes in
   section "Reference client contract" instead of toasting them, and the port's
   error toasts are raised per call site (`front-app/src/pages/onboarding.rs`
   and `front-app/src/records.rs`) rather than from one classifier, so the
   swallow set has no single home yet. `fetch_current_user_for()` needs the same
   swap at three sites, each of which already holds an `AuthState` in scope:
   `front-app/src/app.rs:218` (`fetch_current_user(&token)` ->
   `fetch_current_user_for(&auth, &token)`, the clone declared at `app.rs:216`),
   `front-app/src/layout.rs:967` (`fetch_current_user(&user_token)` ->
   `fetch_current_user_for(&auth_for_user, &user_token)`, the clone at
   `layout.rs:965`) and `front-app/src/pages/onboarding.rs:350`
   (`fetch_current_user_for(&auth, &token)` inside `apply_session`). Without
   those three the re-auth action only runs during sign-in.
10. **2 rows - the multi-root contract** (`excluded-rows.json`, `parser-rows.md`):
    the reference runs a document with two distinct roots (`query { currentUser { id }
    getView(id: "nope") { id } }`) and answers `data.currentUser` **plus** a per-root
    resolver error `View (id: nope) not found` / `NOT_FOUND` / string
    `userFriendlyMessage`; for a repeated resolver
    (`getView` … `getView2: getView`) it answers
    `Duplicate root resolver: "getView"` / `BAD_USER_INPUT` with the **object**
    `userFriendlyMessage`
    `{"id":"UrzTjS","message":"Duplicate root resolver found. Each root resolver can
    only be called once per document."}`. The port refuses either document up front
    with `Operation "Twice" has more than one root field.` /
    `GRAPHQL_VALIDATION_FAILED` and no `locations`
    (`metadata/api/graphql.rs:379-390`, the parser, owned here - but closing the row
    means executing roots individually, which is
    `metadata/api/service.rs`/`handlers.rs` territory and belongs to core-workflows).
    The `id` in the reference's `userFriendlyMessage` is a translation-catalog key, so a
    port fix has to carry that key, not just the English text. Shorthand documents
    (`{ currentUser { id } }` with no operation keyword) already behave the same on both
    sides - `unused-anon-brace` differs only by fixture identity.

## Quality legs

`run-quality-legs.sh` runs from the lane worktree with `CARGO_TARGET_DIR` pinned to
`/tmp/nudge-target-error-code-transport` (never the main gate's `rust/target`),
`-j 2` on every Cargo call, and the harness env the `db_tests` need
(`NUDGE_TEST_DATABASE_URL` on `nudge_err_transport_lane` at 5444,
`TEST_REDIS_URL` 6379, `TEST_METADATA_REDIS_URL` redis://127.0.0.1:6380/15 - without the
last one two collection-token tests fail as env noise). Each verdict is echoed into
`/tmp/et-legs.log` as an `rc=` marker; the log is the record, and the totals below are the
`test result:` lines from it against the final tree.

```
fmt_rc=0                cargo fmt --all --check
front_core_test_rc=0    156 passed, 0 failed
graphql_test_rc=0       68 passed, 0 failed, 1965 filtered out (metadata::api::graphql)
errors_test_rc=0        8 passed, 0 failed, 2025 filtered out (metadata::api::errors)
entry_test_rc=0         56 passed, 0 failed, 1977 filtered out (query::entry::graphql)
clippy_host_rc=0        cargo clippy -p nudge-server -p nudge-front-core -p nudge-front-app --all-targets -- -D warnings
clippy_wasm_rc=101      cargo clippy -p nudge-front-core -p nudge-front-app --target wasm32-unknown-unknown -- -D warnings
```

The same legs re-ran against the merged tree (`91d772b1`) into
`/tmp/et-legs-merged.log`; nothing moved except the filtered-out counts, which grow because
main added tests around them:

```
fmt_rc=0                cargo fmt --all --check
front_core_test_rc=0    159 passed, 0 failed
graphql_test_rc=0       68 passed, 0 failed, 2185 filtered out
errors_test_rc=0        8 passed, 0 failed, 2245 filtered out
entry_test_rc=0         56 passed, 0 failed, 2197 filtered out
clippy_host_rc=0        no warning emitted
clippy_wasm_rc=101      the same single file_upload.rs report, same empty diff
```

The `query::entry::graphql` leg is the one that could not be skipped: the parser at
`metadata/api/graphql.rs` is shared with the core plane (`query/entry/graphql.rs:33`
imports `parse_request_lenient`, `:359` calls `variable_validation_errors`), and those 56
tests include the credential-envelope pins for the core root. All 56 pass with the parser
rewrite in place, no assertion in that file was edited by this lane, and no warning was
emitted in any leg.

`clippy_wasm_rc=101` is not this branch. It stops at one report -
`crates/front-core/src/file_upload.rs:369`, `upload_file_with_progress` takes 8 arguments
against clippy's 7 - in a file with an empty diff against the lane base
(`git diff --name-only refs/heads/main..HEAD -- rust/crates/front-core/src/file_upload.rs` prints
nothing). The host leg cannot see it because the function is wasm-only, which is why it
surfaced here rather than in the file's own lane. `file_upload.rs` is outside this lane's
owned set, so the remedy is handed back: `#[allow(clippy::too_many_arguments)]` above
`file_upload.rs:369`, or fold `base_url` and the two progress callbacks into one options
argument.

### Base note

The branch was cut from `5d7ad215`. Two main merges landed afterwards: first
`origin/main` at `56da1ffe`, then this lane's local `main` at `91d772b1` (merge commit
`3b6bb0be`), which contains the `a1b8da44` the batch owner named and sits 57 commits ahead
of `origin/main`. `git diff --numstat refs/heads/main..HEAD` is exactly the six files this
lane owns plus this directory, so the branch contributes nothing else to that tree.

The re-measure ran against the merged tree (`re-measure-post-merge.sh`, log
`/tmp/et-postmerge-run.log`): `build_rc=0`, `server_boot=ok after 1s`, `mint_rc=0`,
`port_battery_rc=0`, `port_expired_rc=0`, `port_parser_rc=0`, `diff_rc=0`. Main touched
none of the files this lane edits, and the captures prove the tree is behaviour-identical:
comparing `port-after.json` with `port-after-merge.json` row by row - status, body and
`content-type` - gives **0 changed rows out of 140**, and the classes are the same on both
trees: 28 exact / 28 extensions-key-order-only / 30 key-order + content-type / 1
content-type-only / 53 content-differs. The expired leg is 14 + 14
(`rows-after-merge-expired.md`) and the parser battery is 26 exact / 4 content-differs
(`parser-rows-after-merge.md`), unchanged.

Coordinates handed off were re-read against `91d772b1` and refreshed once more:
`metadata/api/selection.rs` enum-value block `:12074` (message at `:12088`), input-field
`:12181`, unknown-argument `:12224`, missing-argument `:12238`, variable-type `:12261`
(was `:12273` on `56da1ffe`); `metadata/api/validation_rules.rs:101`, `:109`, `:125` and
`metadata/api/views.rs:321` unchanged; `metadata/api.rs` `JSON_CONTENT_TYPE` `:70`,
`from_auth_error` `:76-105`, writers `:975`/`:1855` unchanged; the two core-plane pins at
`query/entry/graphql.rs:10400`/`:10411` unchanged; `metadata/api/handlers.rs`
member-role batch `:2024-2032` and the scoped sibling `:2191-2203`.
`rust/UI_PARITY.md` is **byte-equal to main** on this branch: the batch owner took back
both ledger files, so the ledger block that used to sit at the end of that file moved here
to `LEDGER-DRAFT.md` and the row flips are listed in the lane report instead.

`query/entry/schema.rs` - the file holding the HARD pin - has an empty diff against
`refs/heads/main`, and the block reads as expected: the
`CoreRelationFieldKind::RelationColumn | CoreRelationFieldKind::MorphHead` skip at
`:1231-1236` and the connection-shape assertions around `:1713`.
