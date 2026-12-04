# #311 core-plane request framing (batch AB queue item 1)

Ledger rows: the three `framing` rows in
`rust/parity/backend/api-surface-diff-2026-12-04-e7ec2eb7-seeded.json`, anchored in the ledger at
`rust/crates/server/src/routes/mod.rs:45`. The framing writer is not there: the refusals are built in
`rust/crates/server/src/query/entry/graphql.rs` and ride the raw-writer path that keeps
`application/json; charset=utf-8` with a declared length.

## Two-sided capture (see `framing-two-sided.json`)

Differ probe shape: `Origin` + `Authorization: Bearer`, no `Content-Type`, body `None` for GET/HEAD,
`b"{}"` for POST/PUT. Reference origin rewritten to loopback with the virtual host kept in `Host`
(`*.localhost:3001` -> `http://127.0.0.1:3001`).

| leg | reference | port |
| --- | --- | --- |
| GET /graphql | 200, `application/json; charset=utf-8`, allow `GET, POST`, 89 B | 200, same content-type, allow `GET, POST`, 89 B |
| POST /graphql | 400, 111 B, no `allow` | 400, 111 B, no `allow` |
| PUT /graphql | 405, allow, 107 B | 405, allow, 107 B |
| HEAD /graphql | 405, allow, declared 107, 0-byte body | 405, allow, declared 107, 0-byte body |
| GET /metadata | 200, allow, 89 B | 200, allow, 89 B |
| POST /metadata | 400, 111 B | 200, 103 B |

`POST /metadata` is the leg this batch does not close: its refusal body is written in
`rust/crates/server/src/metadata/api.rs:148`, which batch AB assigns to the meta-converge lane.
Recorded in `residual-legs.json` with the reference answer and the port answer side by side.

## Production legs measured

- `MUST_PROVIDE_QUERY_STRING` / `ONLY_GET_POST_MESSAGE`: graphql.rs:102-103
- method guard -> `method_refusal_response`: graphql.rs:114, builder :512
- query-less refusal -> `query_less_refusal_response`: graphql.rs:275, builder :528
- unsupported media type -> `unsupported_media_response`: graphql.rs:266, builder :544
- unknown form parameter -> `form_parameter_refusal_response`: builder :550, message :556
- typed form parameter -> `form_parameter_type_refusal_response`: builder :567, message :576
- `form_body_parameters`: :587

## Pin

`query::entry::graphql::tests::a_refused_core_request_keeps_the_reference_frame_for_its_leg`
drives `router().with_state(..).oneshot(..)` through `core_frame_leg` (graphql.rs:12042) over a
15-leg table and asserts `(status, allow, body)` per leg. DB-gated on `NUDGE_TEST_DATABASE_URL`
and takes `DB_TEST_LOCK`; no test was added, changed, or deleted to make it answer.

## Flip suite (`flip-suite.log`, `pin-green.log`)

Each flip is a one-line break of the production writer. Measured: every leg answered
`FLIPn_RC=101` with `FLIPn_COMPILE_ERRORS=0` and `FLIPn_FAILED=1`, restore byte-exact
(`RESTORE_EXACT True`), green after restore (`GREEN_RC=0`), `FMT_CHECK_RC=0`, `CHECK_RC=0`.

The assert site is one line (`graphql.rs:12240`) because the pin loops over the leg table, so the
per-flip proof is the assertion MESSAGE, which names the leg that changed. Captured in
`FLIPn_FAILDETAIL` in `flip-suite.log`:

| flip | line | break | leg the message names |
| --- | --- | --- | --- |
| f1 | graphql.rs:102 | `Must provide query string.` -> `Provide a query string.` | `get without a document` |
| f2 | graphql.rs:103 | `GraphQL only supports GET and POST requests.` -> `GraphQL supports GET or POST only.` | `put` |
| f3 | graphql.rs:556 | `in the request body.` -> `in request body.` | `post without a content type` |
| f4 | graphql.rs:576 | `but given string.` -> `but given a string.` | `post urlencoded variables` |
| f5 | graphql.rs:545 | `StatusCode::UNSUPPORTED_MEDIA_TYPE` -> `StatusCode::BAD_REQUEST` | `post a media type neither plane parses` |
| f6 | graphql.rs:533 | allow value `GET, POST` -> `POST` | `get without a document` (allow field, body unchanged) |

Five of six flips move a distinct leg; f1 and f6 both land on the `get without a document` leg but
break different fields of it - f1 the message inside the body, f6 the `allow` header.
