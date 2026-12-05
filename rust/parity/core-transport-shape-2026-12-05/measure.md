# Core-plane transport shape — before/after measurement (lane `83964a70…`, 2026-12-04)

Instrument: `rust/tools/measure-content-type-dispatch.py --writer-battery` (48 legs against
`POST|GET /graphql` on the reference `http://127.0.0.1:3001` and the lane port
`http://127.0.0.1:3093`). Artifacts: `before-writer-battery.{json,txt}`,
`before-legs.md`, `after-writer-battery.{json,txt}`, `after-legs.md`,
`final-writer-battery.{json,txt}`, `readonly-check.md`, `row-cleanup.txt`, `flip-pins.md`.

## Totals

| dimension | before | after |
| --- | --- | --- |
| legs | 48 | 48 |
| fully matching | 23 | 38 |
| diverging | 25 | 10 |
| diverging on framing only (`ct`/`te`/`cl`) | 12 | **0** |
| `content-type` agreement | 29 | 41 |
| `transfer-encoding` agreement | 30 | 42 |
| `content-length` agreement | 23 | 39 |
| `etag` presence agreement | 47 | 47 |
| `data` key presence agreement | 42 | 42 |
| `data` key-name agreement | 42 | 42 |
| body agreement | 35 | 38 |

15 legs went to full agreement. No leg that agreed on every dimension before diverges now. Four legs
(`get-people-success`, `get-missing-argument`, `graphql-media-people`,
`graphql-media-missing-argument`) now diverge on `ct`/`te` in addition to their earlier payload
divergence; each of them is a case where the reference answers a refusal with no `data` root and the
port serves the root, so the framework writer is the right answer for the reference's own payload.
They are not counter-examples to the rule, and they are recorded as open rows below.

## The writer rule that fits all 48 legs

`query/entry/graphql.rs::writer_for` stamps bare `application/json` (which the existing
`routes/json_framing.rs::written_by_raw_transport` turns into `transfer-encoding: chunked` with no
declared length) when the answer carries an engine-supplied `data` root, or when there is no `data`
and the error code is one the engine raises (`UNAUTHENTICATED`, `BAD_USER_INPUT`). Everything else —
the pre-execution parse/validation refusals and the meta-field-only answers — keeps
`application/json; charset=utf-8` with a declared length and an entity tag.

Three candidate rules were fitted against the capture and rejected by named legs:

- **"the request phase decides" (parse/validation ⇒ charset, execution ⇒ bare)**. Fails on
  `unknown-field-under-connection-node`, where the reference serves the document with the unknown
  field as null (`{"data":{"people":{"edges":[{"node":{"bogusZzz":null,…`) and answers bare, and on
  `typename-alongside-root-field`, where there is no `data` at all and the reference still answers
  bare with `BAD_USER_INPUT`.
- **"execution reached ⇒ bare"**. Fails on the four legs that execute and answer with `data` yet
  carry the framework writer on both sides: `post-json-typename`, `get-typename`,
  `graphql-media-typename`, `form-body-document` — all `{"data":{"__typename":"Query"}}` with
  charset. This is why `writer_for` keeps `__typename` on the charset writer.
- **"a `data` key ⇒ bare"**. Same four legs; `introspection-schema` and `introspection-type` answer
  bare with a `data` key (`__schema`, `__type`), so the carve-out is the `__typename` root itself, not
  meta fields in general.

## Brief item 2 — the `data` rule needed no change

`data` key agreement is 42/48 before and 42/48 after: the split moves the writer, not the payload.
The six legs that disagree on the `data` key are payload divergences (the reference tolerates an
undeclared variable, executes `PUT`, and resolves record roots only for the JSON and form encodings).
The suppression rule already in `error_response_with` (`request_error` = every code is
`GRAPHQL_VALIDATION_FAILED` or `GRAPHQL_PARSE_FAILED`) is what drops `data`, and it agrees with the
reference on every leg the battery scores. Both directions are pinned anyway so neither half can
satisfy the pin alone — see `flip-pins.md`.

## Premise corrections from the measurement

1. The reassigned `framing` row `empty-body-acceptance` is **not** on the core plane. Reproducing the
   differ's exact request shape (`POST` with urllib's default
   `content-type: application/x-www-form-urlencoded`, `Origin`, bearer, body `{}`):
   `POST /graphql` answers 400 with the same 111-byte body on both sides
   (`Unexpected parameter "{}" in the request body.` / `BAD_REQUEST`), while `POST /metadata` answers
   reference 400/111 versus port 200/103
   (`{"errors":[{"message":"Must provide query string.","extensions":{"code":"GRAPHQL_VALIDATION_FAILED"}}]}`).
   The 103-byte emitter is `metadata/api/graphql.rs:278` (`select_operation`, reached through
   `metadata/api.rs:111-131`), which belongs to the meta-converge lane. Nothing to change in the file
   I own; the row should go back to that lane.
2. The ledger anchor for that row (`routes/mod.rs:45`) points at the router builder, which resolves to
   no writer — consistent with the row not being mine.
3. `PUT /graphql`: the reference executes it as a POST (`200`, bare, `{"data":{"people":…}}`) where
   the port answers 405 with `GraphQL only supports GET and POST requests.` That contradicts the
   existing pin `a_refused_core_request_keeps_the_reference_frame_for_its_leg`. The pin was left
   intact and unweakened; the divergence is recorded as an open row for whoever decides which side is
   the contract.

## Instrument gap

The differ's framing battery only covers `POST /metadata`, so `Transfer-Encoding: chunked` versus a
declared `content-length` on the core plane is not a row of its own today. The `content-type` half of
this split is scored by the ledger's `error-contentType` rows; the chunked half is unmeasured by the
instrument and is only covered by the pins added here and by `--writer-battery`.

## Open rows (10, none of them a writer choice)

| leg | dims | reference | port |
| --- | --- | --- | --- |
| `bad-json-body` | status, cl, etag, body | 400 framework JSON error, `Expected ',' or '}' after property value in JSON at position 11` | 200 GraphQL frame, `POST body missing, invalid, or not JSON.` |
| `empty-json-body` | status, cl, body | 400 `BAD_REQUEST` with `originalError` `Unexpected end of JSON input` | 200 `BAD_REQUEST` `Must provide query string.` |
| `multi-operation-no-name` | status, ct, cl, body | 500 `text/plain;charset=UTF-8` stack trace | 200 `GRAPHQL_VALIDATION_FAILED` |
| `put-method` | status + payload | 200 bare, executes the document | 405 `BAD_REQUEST` (pinned) |
| `existing-root-undeclared-variable` | payload | 200 bare, serves `people` | 200 charset, `Variable "$undeclaredN" is not defined.` |
| `existing-root-unknown-argument` | body only (framing agrees) | 200 bare, `{"data":{"people":null}}` + `BAD_USER_INPUT` | 200 bare, serves `totalCount` |
| `get-people-success` | payload | 200 charset, `Cannot query field "people" on type "Query".` | 200 bare, serves the root |
| `graphql-media-people` | payload | 200 charset, same refusal | 200 bare, serves the root |
| `graphql-media-missing-argument` | payload | 200 charset, `Cannot query field "destroyPerson" on type "Mutation".` | 200 bare, `data` + `BAD_USER_INPUT` |
| `get-missing-argument` | status + payload | 405 charset, `Can only perform a mutation operation from a POST request.` | 200 bare, `data` + `BAD_USER_INPUT` |

The last four share one cause worth its own task: the reference resolves record roots only when the
document arrives as `application/json` or `application/x-www-form-urlencoded`, and it refuses
mutations on `GET`. Measured with three `GET` encodings (strict percent-encoding, partial encoding,
bare document) so it is not a URL-encoding artifact — all three answer the same
`Cannot query field "people" on type "Query".` refusal on the reference while the port serves the
root.
