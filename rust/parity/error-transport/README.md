# Error transport parity (tasks #188, #185)

Two-sided live capture of the error contract on both GraphQL planes, plus the
client-side classification the reference performs on those tokens.

Reference: `http://127.0.0.1:3001` (read-only, workspace `225e7928-607e-438c-b6c2-950a7b675206`).
Port: `http://127.0.0.1:3022` (lane server, parity DB `nudge_ui_parity`).

## Reproduce

```sh
# reference leg (needs a live reference + a token minted on that origin)
python3 probe-error-transport.py --base http://ws-17jjf9u2q9w7g26x29q9fwwq1k.localhost:3001 \
  --token-file /tmp/et-ref-token-longlive.json --out ref.json

# port leg (build first, then serve the lane on 3022)
CARGO_TARGET_DIR=/tmp/nudge-target-error-code-transport cargo build -j 2 -p nudge-server --bin nudge-server
LANE_PORT=3022 ./run-port-server.sh &
python3 probe-error-transport.py --base http://127.0.0.1:3022 \
  --token-file /tmp/et-port-token.json --out port-before.json
python3 probe-error-transport.py --base http://127.0.0.1:3022 \
  --token-file /tmp/et-port-token.json --out port-after.json

python3 diff-captures.py ref.json port-before.json          # console
python3 diff-captures.py ref.json port-after.json --md rows.md
```

14 read-only cases x 2 planes x 5 token states = 140 rows per capture. Every
query in `PROBES` reads; no mutation is replayed against the reference.

`probe-error-transport.py` writes mode 0640 output and redacts every captured
secret (bearer tokens, signing keys, the seed password) out of `raw` before the
file is written, so the JSON in this directory is safe to commit. The tokens
themselves live only in `/tmp/et-*.json` with mode 0600.

## Measured reference behaviour

Both planes answer **HTTP 200** for every GraphQL error. The status carries no
contract; the `errors[].extensions` tokens do.

Check order, measured with the same query under five credential states:

| query | no token | present-but-malformed | tampered signature | unparsable JWT | valid |
| --- | --- | --- | --- | --- | --- |
| `/graphql` unknown root field | `UNAUTHENTICATED` "Authentication required" | `UNAUTHENTICATED` "Token invalid." | `UNAUTHENTICATED` "Token invalid." | `INTERNAL_SERVER_ERROR` | `GRAPHQL_VALIDATION_FAILED` |
| `/graphql` syntax error | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `GRAPHQL_PARSE_FAILED` |
| `/metadata` unknown root field | `GRAPHQL_VALIDATION_FAILED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `GRAPHQL_VALIDATION_FAILED` |
| `/metadata` syntax error | `GRAPHQL_PARSE_FAILED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `GRAPHQL_PARSE_FAILED` |

So the guard order is **inverted between the planes**: `/graphql` authenticates
before it parses, `/metadata` parses and validates before it demands a
credential, and a *present but unusable* credential short-circuits both.
`/metadata read-baseline` with no token is the resolver-level exception:
`UNAUTHENTICATED` "Missing authentication token" (the root needs a session, the
document does not).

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
  `onUnauthenticatedError` -> `navigate(ae.SignInUp)`).

## Open rows

`rows-before.md` carries the per-row verdict for all 140 rows (21 exact,
28 key-order-only, 91 content). No server-side file changed in this lane, so the
server rows move only when the patches below land; the client rows are pinned by
`front-core/src/client.rs` unit tests against these captured bodies.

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
2. **28 rows - extensions key order on the `Token invalid.` path (every case,
   both planes, `garbage` and `bad-signature`).** Reference
   `{"userFriendlyMessage": …, "subCode": "UNAUTHENTICATED", "code":
   "UNAUTHENTICATED"}`, port emits the same three keys in
   `subCode, userFriendlyMessage, code` order. The reference's own
   `"Authentication required"` and `"Missing authentication token"` rows use
   `subCode` first, so the two construction sites differ. Site:
   `metadata/api.rs:76-105` (`from_auth_error`) and the core-plane auth error
   constructor - `metadata/api.rs` belongs to the core-workflows lane this
   batch.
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
6. **1 row - `/metadata read-baseline` with a valid token**: the port answers
   `INTERNAL_SERVER_ERROR` with
   `error occurred while decoding column "user_workspace_id": unexpected null;
   try decoding as an Option` for the parity fixture user, where the reference
   returns the row. Not an error-transport divergence - the reference stores
   `''` where the port's row decoder demands a UUID (see the Twenty contract
   conventions); the fixture row is
   `af0aa949-a253-4280-be73-20b9b655161c`.
7. **client residuals, in files this lane does not own**:
   `front-core/src/sse.rs:358-363` reads no body on a non-200 and invents
   `"event stream request failed"`, so the reference's
   `EVENT_STREAM_ALREADY_EXISTS` sub-code cannot reach a caller (this lane only
   added the now-required `code: None`); the reference swallows the codes in
   section "Reference client contract" instead of toasting them, and the port's
   error toasts are raised per call site (`front-app/src/pages/onboarding.rs`
   and `front-app/src/records.rs`) rather than from one classifier, so the
   swallow set has no single home yet. `fetch_current_user_for()` needs the same
   one-line swap at `front-app/src/app.rs:217`, `front-app/src/layout.rs:953`
   and `front-app/src/pages/onboarding.rs:350` to extend re-auth beyond the
   sign-in flow; all three already hold an `AuthState` in scope.
