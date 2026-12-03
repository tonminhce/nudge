# Route-missing measurements — the four `/rest`-adjacent rows

Ledger source: the `rest-route-missing` group in
`rust/parity/backend/api-surface-diff-2026-12-03-batchM-ledger.md:33` (count 4). The differ also writes a
per-row JSON, but `api-surface-diff-2026-12-03-batchM.json` is committed on no ref
(`git log --all --diff-filter=A -- <path>` is empty), so the per-row detail lives in
`rust/parity/backend/rest-routes/LEDGER-ROWS.md`. Measured 2026-12-03 against the live reference
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (reached as `127.0.0.1:3001` with a `Host:` header, read-only)
and against `127.0.0.1:3000`, which is **not** this branch: `lsof` + `ps` resolve that listener to
`pid 21317 /tmp/nudge-target-envelope/debug/nudge-server`, a pre-change build from another lane. The port
legs below are therefore "the port before this change", and no row may be called closed from them. Raw
request/response pairs for both sides, unauthenticated and authenticated, are in `captures/ref/` and
`captures/port/`; the condensed comparison is `rust/parity/backend/rest-routes/SUMMARY.json`. Provenance of the
probe scripts: `capture.py` (drives both sides), `ref_probe.py`, `port_probe.py`, `openapi_probe.py`.

The differ's route-missing leg probes with an authed `GET`, so every verdict below is stated for
authed `GET` first and the unauthenticated leg second.

## 1. `/file` — phantom base path, intentional residual

| leg | status | content-type | body |
| --- | --- | --- | --- |
| reference, authed GET | 404 | `application/json; charset=utf-8` | `{"message":"Cannot GET /file","error":"Not Found","statusCode":404}` (67 B) |
| reference, unauth GET | 404 | same | same (67 B) |
| port, authed GET | 404 | same | same (67 B) |
| port, unauth GET | 404 | same | same (67 B) |

Key set both sides: `message`, `error`, `statusCode`. The pair is byte-identical, so the row is not a
behaviour gap: it is the differ's controller scan contributing a Nest `@Controller('file')` **base**
path that has no handler of its own. Upstream
`twenty-2610/packages/twenty-server/src/engine/core-modules/file/file/controllers/` registers the
parameterised download routes only, and the port mirrors that with
`rust/crates/server/src/file/mod.rs:156` (`/file/{folder}/{id}` plus the upload router). Adding a bare
`/file` handler to the port would turn a matching 404 into new divergence, so this row is recorded as
an intentional residual and left unimplemented.

Corroborating probe of a real child route, `/file/record-export/<uuid>`:

| leg | status | body |
| --- | --- | --- |
| reference, unauth | 403 | `{"message":"Forbidden resource","error":"Forbidden","statusCode":403}` (69 B) |
| reference, authed | 403 | `{"message":"Invalid or expired export download link.","error":"Forbidden","statusCode":403}` (91 B) |
| port, unauth | 403 | `{"statusCode":403,"message":"Invalid or expired export download link.","error":"Forbidden"}` (91 B) |
| port, authed | 403 | same as port unauth (91 B) |

Two residuals visible only on the child path, neither of them a ledger row today: the port answers the
unauthenticated leg with the authed message, and the port serialises the envelope keys in
`statusCode,message,error` order where the reference uses `message,error,statusCode`. Owner: files
plane. Status: OPEN, not attempted in this slice.

## 2. `/rest/ai/generate-text` — POST-only upstream, GET lands on the record plane

| leg | status | content-type | body |
| --- | --- | --- | --- |
| reference, authed GET | 400 | `application/json; charset=utf-8` | `{"statusCode":400,"error":"BadRequestException","messages":["'generate-text' is not a valid UUID"]}` (99 B) |
| reference, unauth GET | 403 | `application/json` | `{"statusCode":403,"messages":["Missing authentication token"],"error":"FORBIDDEN_EXCEPTION"}` |
| port, authed GET | 400 | `application/json; charset=utf-8` | `{"statusCode":400,"error":"BadRequestException","messages":["object 'ai' not found. eg: companies"]}` (100 B) |
| port, unauth GET | 403 | `application/json` | same refusal envelope as the reference |

The upstream route is not a `GET`:
`twenty-2610/packages/twenty-server/src/engine/core-modules/ai/services/…` exposes the text generation
entry as a `POST` (`@Post(...)` on the AI component controller, marked deprecated upstream), and the
path the differ harvested is reached only through the `/rest/{*path}` record catch-all when probed with
`GET`. Both sides therefore answer from the record dispatcher, both with
`BadRequestException`, and the unauthenticated refusal pair already matches exactly.

The remaining difference is which path segment the dispatcher validates as the object identifier: the
reference takes the **last** segment (`'generate-text' is not a valid UUID`), the port takes the
**first** (`object 'ai' not found`). Confirmed with a third path on the reference:
`GET /rest/open-api/nope` → `400 "'nope' is not a valid UUID"`, and `POST`/`PUT`/`DELETE` on
`/rest/open-api/core` → `400 "'core' is not a valid UUID"`. The ordering lives in
`rust/crates/server/src/query/entry/rest.rs`, which this lane does not own. Status: RESIDUAL here,
HAND-OFF for the segment-ordering fix.

## 3 and 4. `/rest/open-api/core` and `/rest/open-api/metadata` — dual alias, implemented

The reference registers each OpenAPI document under two paths: the public discovery path and a
`/rest`-prefixed alias bound to the same handler. Evidence that the alias is the same handler:

- reference authed `GET /rest/open-api/metadata` → 200, 76 935 B, authed `GET /open-api/metadata` →
  200, same 76 935 B, and the two bodies compare identical.
- reference authed `GET /rest/open-api/core` → 200, 894 909 B; the public path returns the same length
  (the two core documents differ byte-wise, and the generated document is not byte-stable across
  renders).
- unauthenticated, both aliases answer `403 {"statusCode":403,"messages":["Missing authentication
  token"],"error":"FORBIDDEN_EXCEPTION"}` with bare `application/json`, while the public path answers
  `200` with the 5 038 B / 5 058 B minimal document. The alias is gated, the public path is not.

Reference-measured shape for the two alias legs:

| leg | status | content-type | top-level keys |
| --- | --- | --- | --- |
| ref authed GET `/rest/open-api/core` | 200 | `application/json; charset=utf-8` | `openapi, info, servers, components, security, externalDocs, paths, webhooks, tags` (894 909 B) |
| ref unauth GET `/rest/open-api/core` | 403 | `application/json` | `statusCode, messages, error` |
| ref authed GET `/rest/open-api/metadata` | 200 | `application/json; charset=utf-8` | `openapi, info, servers, components, security, externalDocs, paths, tags` (76 935 B) |
| ref unauth GET `/rest/open-api/metadata` | 403 | `application/json` | `statusCode, messages, error` |
| port authed GET (before this change) | 400 | `application/json; charset=utf-8` | `statusCode, error, messages` — `object 'open-api' not found. eg: companies` |
| port unauth GET (before this change) | 403 | `application/json` | `statusCode, messages, error` — matches |

The port had only the public pair, registered at
`rust/crates/server/src/routes/discovery/mod.rs:37-38`, so the authed alias leg fell through to the
record dispatcher — while the port's own published API catalogue already points clients at the alias
(`rust/crates/server/src/routes/discovery/well_known.rs:121,131`, `service-desc` hrefs under the
`/rest` and `/rest/metadata` anchors). The change adds the alias in this lane's own registration file:

- `rust/crates/server/src/routes/rest_app/open_api.rs` — `core_route` and `metadata_route`, each gated
  by the `AuthContext` extractor and delegating a non-`GET` to `rest_plane`, then calling
  `crate::routes::discovery::open_api::core` / `::metadata`, the same functions the public paths use.
- `rust/crates/server/src/routes/rest_app/mod.rs:4,57-58` — module declared, static routes registered,
  which is how `/rest/sdk-client/...` and `/rest/front-components/...` already win against the `/rest`
  nest catch-all.

The alias inherits the port's existing minimal document (`base_schema`, ~5 KB) rather than a
Nest-generated 895 KB one. That size gap is the pre-existing `/open-api/core` residual, not a new one:
the reference's own public path answers the unauthenticated request with the same 5 038 B / 5 058 B
document the port serves, so the port's document is the reference's *public* shape and the residual is
one divergence shared by two paths instead of two separate ones.

Post-change capture on a rebuilt port is required before either row can move: authed `GET` on both
alias paths must return 200 with `openapi, info, servers, components, security, externalDocs, paths`
and `application/json; charset=utf-8`. The unit tests added in `open_api.rs` pin the alias document
equality and the unauthenticated bare-`application/json` refusal; the ledger rows themselves close only
with the re-measurement.

## Re-running the capture against a rebuilt port

The four scripts in this directory now take their port target from the environment so the post-change
capture needs no edit:

```
PORT_ORIGIN=http://127.0.0.1:3055 PORT_TOKEN_FILE=/tmp/nudge-token-rest-routes.json \
  python3 rust/parity/backend/rest-routes/openapi_probe.py
PORT_BASE=http://127.0.0.1:3055 PORT_TOKEN_FILE=/tmp/nudge-token-rest-routes.json \
  python3 rust/parity/backend/rest-routes/capture.py
```

`capture.py` writes the raw pairs into `captures/ref/` and `captures/port/` and rewrites
`SUMMARY.json`; `PORT_BASE` falls back to `PORT_ORIGIN` so one variable drives both. Defaults stay
`http://127.0.0.1:3000` and `/tmp/nudge-token-differ.json`, the values used for the pre-change
measurements above. The reference side is unchanged: it reads `/tmp/ref-token-creds.json` and sends
`GET` only.

The token redaction applied to the committed captures also blanked the `Authorization: Bearer {token}`
interpolation in all four scripts, leaving an f-string that does not parse; the header lines are
restored and the scripts verified with `ast.parse`. The captures themselves remain redacted — the
token only ever comes from the `/tmp` credential files, never from a committed file.

## Correction — the document size follows authentication, not the path

Re-reading `SUMMARY.json` leg by leg against `git show bd04b621:rust/parity/backend/rest-routes/SUMMARY.json`
shows the framing in section 3/4 is incomplete. Measured top-level key sets are identical in all four
rows (`openapi, info, servers, components, security, externalDocs, paths`); only the sizes differ:

| path | reference unauth | reference authed | port unauth | port authed (pre-change) |
| --- | --- | --- | --- | --- |
| `/open-api/core` | 200, 5 038 B | 200, 894 909 B | 200, 5 038 B | 200, 5 038 B |
| `/rest/open-api/core` | 403, 92 B (chunked) | 200, 894 909 B | 403, 92 B (chunked) | 400, 106 B (record plane) |
| `/open-api/metadata` | 200, 5 058 B | 200, 76 935 B | 200, 5 058 B | 200, 5 058 B |
| `/rest/open-api/metadata` | 403, 92 B (chunked) | 200, 76 935 B | 403, 92 B (chunked) | 400, 106 B (record plane) |

Sizes are the wire bytes the reference declared in `Content-Length`. The `body_bytes` column committed in
`SUMMARY.json` is 10 lower on every JSON row (5 028 / 894 899 / 76 925 / 5 048) and equal on the 106-byte
error row: `parse()` measured `len(body)` over a decoded `str`, so it counted characters, and the document
carries five 3-byte characters (`—`, `…`, `→`) in its shared description text. `capture.py` now reports
`len(body.encode("utf8"))` as `body_bytes` and keeps the character count as `body_chars`, so the two are
no longer confusable. This was not the token sweep — verified against the live public document on
`:3000/open-api/core`, which downloads as 5 038 bytes and contains `Authorization: Bearer <token>` as
literal example text.

So the reference does not serve a small document on the public path and a large one on the alias. It
serves the Nest-generated document (894 909 B / 76 935 B) to any *authenticated* request on either path,
and the minimal generated shell (5 038 B / 5 058 B) to an anonymous one on the public path. Before this
branch the port served the minimal document on the public path in both legs and no document at all on the
alias (403 anonymous, 400 record plane when authenticated); after it the alias answers with the same
minimal document the public path serves, so the port still lacks the reference's authenticated upgrade.

Consequences, stated precisely:

- The alias work in this lane closes the *routing* divergence only: after the rebuild, authed `GET` on
  `/rest/open-api/{core,metadata}` must answer 200 with the seven top-level keys instead of the record
  plane's 400. That is the whole claim the two ledger rows can carry.
- The size gap is a separate, pre-existing divergence on the public path too (`/open-api/core` is
  5 038 B on the port against 894 909 B on the reference for the same authenticated request). It is not
  created or worsened by the alias, and closing it means emitting a Nest-scale document from
  `routes/discovery/open_api.rs::base_schema`, which is outside this slice.
- Reading the table needs the wire byte count, not `SUMMARY.json`'s old `body_bytes` and not a redacted
  `.txt` length: `SUMMARY.json` predates the byte fix described above, and the committed `.txt` captures
  additionally had their `Set-Cookie` values and bearer strings replaced after the run, so neither is a
  byte-faithful source. A re-capture with the current `capture.py` produces rows whose `body_bytes`
  equals the declared `Content-Length`.

## Provenance stamping

`capture.py` now writes a `_provenance` block into `SUMMARY.json` (tool path, UTC capture time, branch,
HEAD sha, reference base + `Host:` header, port base, token file, and the binary actually listening on
the port, resolved through `lsof` + `ps`) and prints the same lines before probing. `openapi_probe.py`
and `port_probe.py` print an equivalent one-line header. This is what records that the pre-change table
above was produced by `pid 21317 /tmp/nudge-target-envelope/debug/nudge-server`, i.e. a build that is not
this branch.
