# Hand-off notes for tasks #251, #252, #253 — measured wording, not implementations

These three tasks came out of the `/file` and `/rest/ai/generate-text` measurements in
`MEASUREMENTS.md`. None of the files they touch belongs to this lane (`query/entry/rest.rs`, the
files plane, and `tools/api-surface-diff.py`), so nothing here is implemented on `feature/rest-routes`.
The point of this file is that each task description carries the number an instrument produced and the
path of the artifact that produced it, so the owning lane does not have to re-derive the premise.

Reproducible source: `rust/parity/backend/rest-routes/probes/segment-order.py` (reference leg, GET/POST/
PUT/DELETE on paths that cannot resolve to a writable record target), output
`rust/parity/backend/rest-routes/probes/segment-order-2026-12-03.json`. Provenance lines
(`tool=`, `branch=`, `head=`, `ref=`, `port=`, `binary=`) are printed by the script and stored in the
JSON's `_provenance`. Captured 2026-12-03T06:59Z against `127.0.0.1:3001` with
`Host: ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` and a token minted by
`rust/tools/mint-reference-token.py` into `/tmp/rest-routes-ref-token.json`.

## #251 — the record dispatcher checks arity, then a *version-4* id, then the object name

The task as stated says the port validates the **first** path segment while the reference validates the
**last**. That is true but incomplete: the reference's ordering is a three-stage pipeline, and the middle
stage is a UUID **version** check, not an RFC-4122 shape check. Measured on the reference:

| probe (authed) | reference answer | what it pins |
| --- | --- | --- |
| `GET /rest/nope/deep/path` | 400 `Query path '/rest/nope/deep/path' invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies` | arity is checked before either segment (3 segments ⇒ path-shape error, no segment inspected) |
| `GET /rest/open-api/nope` | 400 `'nope' is not a valid UUID` | trailing segment validated before the object name — `open-api` is not a record object, yet the message is about the id |
| `GET /rest/people/nope` | 400 `'nope' is not a valid UUID` | same, with a *valid* object name in position 1 |
| `GET /rest/people/11111111-1111-1111-1111-111111111111` | 400 `'11111111-1111-1111-1111-111111111111' is not a valid UUID` | **the check is version 4** — this string is a syntactically valid UUID whose version nibble is `1` |
| `GET /rest/people/11111111-1111-4111-8111-111111111111` | 404 `Record not found` | same first group, version nibble `4`, variant `8` ⇒ passes and reaches record lookup |
| `GET /rest/people/a2d3a72a-ef7e-4bd4-948d-66bab379e0cc` | 404 `Record not found` | a valid v4 id resolves the object, then misses |
| `GET /rest/nope/a2d3a72a-ef7e-4bd4-948d-66bab379e0cc` | 400 `object 'nope' not found. eg: companies` | object-name resolution happens **last** — this is the exact message the port emits early |
| `POST`/`PUT`/`DELETE` `/rest/open-api/core` | 400 `'core' is not a valid UUID` | the OpenAPI alias is `GET`-only; other methods fall through to the dispatcher |

So the port's failure mode on `/rest/ai/generate-text` (400 `object 'ai' not found. eg: companies`) is not
merely "wrong segment": it is stage 3 answering when stage 2 should have rejected. A fix that only flips
which segment is read will still diverge on two of the seven rows above — the arity message and the
version-4 rejection. Suggested task text: *"reorder `query/entry/rest.rs` dispatch validation to
arity → trailing-segment-is-UUIDv4 → object-name lookup, and emit the reference's three distinct bodies:
the `Query path '<path>' invalid. Valid examples: …` 400, the `'<id>' is not a valid UUID` 400, and the
`object '<name>' not found. eg: companies` 400."* The row-count guard around the battery was
people 1 → 1, companies 2 → 2, so the reference leg stayed read-only.

## #252 — `/file/record-export/<id>`: two separable defects, and the second one is not what it looks like

From `MEASUREMENTS.md` §1 (captured against the pre-change port, so re-verify on a branch build):

1. The port answers the **unauthenticated** leg with the *authenticated* body
   (`Invalid or expired export download link.`) while the reference answers
   `Forbidden resource`. This is a guard-ordering defect: the reference's auth guard rejects before the
   handler inspects the token payload.
2. Key order: port `statusCode,message,error` vs reference `message,error,statusCode`.

Correction to the framing in the task list: (2) is not a general envelope bug for this route family. The
lane's own `nest_error` helper in `rust/crates/server/src/routes/rest_app/mod.rs:73-80` already serialises
`message,error,statusCode`, and `MEASUREMENTS.md` §1 shows the bare-`/file` 404 pair byte-identical on both
sides. So the defect is scoped to whatever writer the files plane uses for that 403, not to the REST error
envelope as a whole. Owner: files plane.

## #253 — the differ must not harvest handler-less controller base paths

`/file` is the evidence: the reference answers `404 {"message":"Cannot GET /file","error":"Not Found","statusCode":404}`
(67 B) and the port answers the same bytes, yet the row is emitted as `route-missing` because the
controller scan contributed the Nest `@Controller('file')` base path, which has no handler of its own
(upstream registers only `/file/{folder}/{id}`-shaped download routes; the port mirrors that at
`rust/crates/server/src/file/mod.rs:156`). A row whose two legs are byte-identical is not a divergence.
The suggested check for `tools/api-surface-diff.py`: before emitting a `route-missing` row for a path,
compare the two bodies; when status, content-type and body all match, classify the path as
`base-path-no-handler` and exclude it from the ledger count instead of opening a row. Owner: differ lane
(`2ab8fdba`). Not implementable here — `rust/tools/**` is outside this lane's ownership.
