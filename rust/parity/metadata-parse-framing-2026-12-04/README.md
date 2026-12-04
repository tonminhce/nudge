# `POST /metadata` payload framing — the layer that answers, measured both sides (2026-12-04)

Ledger row: `framing` — `POST /metadata` with the differ's shape answered **400 / 111 bytes** on the
reference and **200 / 103 bytes** on the port, with identical header sets and no `transfer-encoding`
on either side. Filed at `routes/mod.rs:45` (router assembly) by the differ's mount convention; the
answer turns out to live in `crates/server/src/metadata/api.rs`.

Both sides were authenticated for every capture in this directory: `http://127.0.0.1:3001/healthz`
returned 200 and a signed root (`currentWorkspace { id }`) returned a `data` object on each side
before the first probe. The reference token used here was minted at 14:42Z
(`rust/tools/mint-reference-token.py`); the legs captured at 14:19Z–14:34Z under a token that aged
out mid-campaign are marked as such below and re-captured. Every document is `__typename` or a pair
of unnamed `__typename` operations, so nothing here can write a row on the read-only reference.

## 1. The reference's 400 is a parse-time refusal, not a validation refusal

Three shapes, both sides, in `legs-three-shapes-two-sided.txt`:

| body | media | reference `/metadata` | layer |
| --- | --- | --- | --- |
| `{}` | `application/json` | **400 / 195** `POST body sent invalid JSON.` + `originalError{name:SyntaxError}` | body parser |
| *(zero-length)* | `application/json` | **400 / 195**, same frame | body parser |
| `{}` | *(none — urllib's urlencoded default)* | **400 / 111** `Unexpected parameter "{}" in the request body.` | body parser |
| `{"query":"query{ __typename }"}` | *(none)* | **400 / 111**, the same unexpected-parameter frame | body parser |
| `{"query":"query{ __typename }"}` | `application/json` | **200 / 31** `{"data":{"__typename":"Query"}}` | executed |
| two operations, no `operationName` | `application/json` | **400 / 126** `Could not determine what operation to execute.` / `OPERATION_RESOLUTION_FAILURE` | document |

The refusal is from the layer *before* the document parser, on four independent counts:

1. **No `allow` header.** Every parser-layer 400 answers without `allow`; every handler-layer refusal
   (`Expected "query" param to be a string…`, `Expected "variables" param to be empty or an object…`,
   `Must provide query string.`) carries `allow: GET, POST`. Header sets are in
   `reference-layer-headers.txt`.
2. **The message names a request body parameter, not a GraphQL construct** — `Unexpected parameter
   "{}" in the request body.` There is no document to validate at that point.
3. **A syntactically valid document is refused by the same frame** when the media type makes the body
   an opaque urlencoded blob (row 4 above) — validation of a well-formed `query{ __typename }` cannot
   produce `Unexpected parameter`, and the identical body with `application/json` executes (row 5).
4. **The `{}` object-without-`query` case is refused as invalid JSON** (`originalError: SyntaxError`),
   which only a JSON-body parser can raise; the handler's own refusal for a missing document is the
   200 `Must provide query string.` frame, and the reference reserves that for a body where `query`
   is present but `null` (`legs-document-shapes-initial.txt`).

The reference's two layers, as captured:

- **body parser** (400, no `allow`): a non-object JSON body or an object with no `query` key →
  `POST body sent invalid JSON.`; an unrecognized key → `Unexpected parameter "<key>" in the request
  body.`; an undeclared media type is read as `application/x-www-form-urlencoded`.
- **handler** (400 or 200, with `allow: GET, POST`): `query` not a string → `Expected "query" param to
  be a string, but given <word>.`; `query` absent-or-null → 200 `Must provide query string.`;
  `variables`/`extensions` other than absent/null/object → `Expected "<name>" param to be empty or an
  object, but given <word>.`, `variables` checked before `extensions` regardless of key order
  (`legs-parameter-order-final.txt`, 4/4 legs byte-identical).
- **media types**: `application/json`, `application/graphql` (raw document),
  `application/x-www-form-urlencoded` and an undeclared type (read as urlencoded) are parsed; anything
  else → **415 with an empty streamed frame** — no `content-type`, no `content-length`
  (`legs-media-types-initial.txt`).

The type words the reference prints are `string` / `number` / `boolean` / `array` / `object`, i.e.
JavaScript's `typeof` with an explicit `array` case — an array is **not** reported as `object`
(`legs-type-words-final.txt`).

## 2. What the port did before, and the code that carries the rule now

`crates/server/src/metadata/api.rs`, on `feature/meta-converge-2`:

- `request_payload` (`:350`) dispatches on the request's media type, which the endpoint had ignored
  entirely: everything was `serde_json`-parsed, so an undeclared-content-type body of `{}` reached the
  document parser and answered **200 / 103** `Must provide query string.`
- `json_payload` (`:323`) keeps the parser layer: `payload_parser_refusal` (`:190`) for a non-object or
  a query-less object, `unexpected_parameter_refusal` (`:209`) for a key outside
  `REQUEST_PARAMETERS`, and the handler-layer `query_parameter_refusal` (`:312`) for a non-string
  document.
- `form_payload` (`:258`) reads `+` as a space, percent-decodes, refuses an unknown field name, and
  models the reference's `qs` multiplicity: a repeated field name, or a `name[]` suffix, becomes an
  array value, which the same type checks then refuse with the word `array`.
- `framing_gate` (`:366`) holds the handler's two refusals (`query` absent → 200, `variables`/
  `extensions` not absent/null/object → 400) and is the only site that declares `allow`.
- `unaccepted_type_word` (`:242`) is the word list, with `null` and a non-array object accepted.

The port's `/metadata` answers for the differ's shape are now byte-identical to the reference on both
planes for that leg: `legs-differ-framing-before.txt` (port 200 / 103) against
`legs-differ-framing-after.txt` (port 400 / 111, identical header set and body).

## 3. Pin and flip suite

- Pin: `a_metadata_payload_is_refused_by_the_layer_that_reads_it` (`crates/server/src/metadata/api.rs`),
  28 legs, each either a pre-execution refusal (compared as a whole JSON body, plus status and the
  presence or absence of `allow`) or the exact document text reaching the parser (so the percent /
  `+` decoding has a discriminating leg). Pure — no database, no redis, no port.
- `flip-pins.sh` + `flip_mutate.py`: 27 mutants, one per mechanism above. `NUDGE_TEST_DATABASE_URL` is
  deliberately emptied so the suite cannot touch the ledger instrument's database. Markers per mutant:
  `FLIP_<name>_RC`, `COMPILE_ERRORS`, `FAILED_LEGS`, `LEG_HIT_LINES` (the assertion carries the leg
  name), `FLIP_<name>_FAILED_NAMES`, `RESTORE_MATCH`; group stamps `BASE_RC`, `ANCHOR_CENSUS_RC`,
  `RESTORED_PATCH_LINES` vs `BASELINE_PATCH_LINES`, `FLIP_GREEN_RC`. Result log: `flip-log.txt`.
- One site is deliberately **not** flipped: the `serde_json::from_slice` error arm of `json_payload`
  (a syntactically invalid JSON body). The reference answers that shape with its framework's HTTP
  error document — `{"message":"Unexpected token '\"', \"\"\"\" is not valid JSON","error":"Bad
  Request","statusCode":400}` (400 / 102) and `{"message":"Unexpected end of JSON input",…}` (400 /
  81), see `legs-body-shapes-initial.txt` — a V8-worded body that is not the GraphQL envelope and not
  reproducible from a `serde_json` message. Status matches (400); the body does not, so no leg asserts
  that arm.

## 4. Open

1. **Operation-name resolution, metadata plane** — `metadata/api/graphql.rs`. The reference answers
   400 `Could not determine what operation to execute.` / `OPERATION_RESOLUTION_FAILURE` with no
   `allow`; the port answers 200 with `GRAPHQL_VALIDATION_FAILED`. Measured pairs (4 legs) in
   `legs-parameter-order-final.txt`, `legs-type-words-final.txt`,
   `legs-three-shapes-two-sided.txt` (`two-operations-no-name`, `json-string-operation-name`,
   `form-empty-operation-name`, `repeated-form-operation`, `json-number-operation-name`). Not the
   mechanism behind the `framing` row: the row's body never reaches a document.
2. **Nested `qs` bracket syntax, metadata plane** — `variables[a][b]=1` produces a nested object in the
   reference's urlencoded parser; the port only models a repeated name and a trailing `[]`.
3. **`GET /metadata` with an unparseable `variables` value, metadata plane** — the reference answers
   **500** with `{"errors":[{"message":"Expected property name or '}' in JSON at position 1 (line 1
   column 2)"}]}` (`reference-layer-refusals.txt`, leg `get-variables-bad`): its JSON.parse throws
   inside the handler and nothing catches it. The port answers 200 with a validation envelope
   (`crates/server/src/metadata/api.rs`, `graphql_get_response`). A 500 is not a contract worth
   copying, so the leg is recorded rather than matched.
4. **Core plane, `query/entry/graphql.rs`** — for another lane. The port answers 200 where the
   reference answers 400 / 195 for a JSON `{}` (`port 200 / 89 Must provide query string.`), for a
   zero-length body and for a two-quote body (`port 200 / 117 POST body missing, invalid, or not
   JSON.`). Same file, the reference's two-operations leg answers **500 / 1079** with a raw
   `GraphQLError:` stack (`/app/packages/twenty-server/dist/engine/api/graphql/direct-exe…`), so the
   core plane's contract for that shape is a 500, not a 400 — recorded rather than matched.
   The core plane's unexpected-parameter wording also escapes inner quotes
   (`format!("{name:?}")` → 152 bytes against the reference's 111/144), measured in
   `legs-media-types-initial.txt` and `legs-media-types-after-fix.txt`.

## 5. The six `op-extra` rows are a plane mismatch (captured 15:02Z, `legs-op-extra-plane-census.txt`, `legs-op-extra-name-census.txt`)

Both sides were introspected on both planes, read-only, signed. The port's `/metadata` plane refuses
`__schema`, so its metadata root set cannot be enumerated by any instrument; `/graphql` answers it on
both sides.

| root | reference `/metadata` | reference `/graphql` | port `/graphql` | differ anchor |
| --- | --- | --- | --- | --- |
| `completeFileUpload` | `FileWithSignedUrl!` | absent | `FileWithSignedUrl!` | `metadata/api/selection.rs:4284` |
| `createFileUpload` | `FileUploadTarget!` | absent | `FileUploadTarget!` | `metadata/api/selection.rs:4313` |
| `currentWorkspace` | `Workspace!` | absent | `Workspace!` | `metadata/api/handlers.rs:251` |
| `recordPermissions` | `[RecordPermissions…!]!` | absent | `[RecordPermissionsResult!]!` | `metadata/api/selection.rs:4229` |
| `search` | absent | absent | `SearchResultConnection!` | `metadata/builders.rs:96` |
| `abortFileUpload` | absent | absent | `Boolean!` | `query/entry/graphql.rs:3833` |

Counts: reference 162 query / 299 mutation metadata roots, 116 / 418 core; port 119 / 421 core. The six
rows are exactly the six roots the port adds to its **core** plane, and the reference's core plane
declares none of them — the `workspaceMember*` family is the only `workspace`-ish core material on
either side. Four of the six exist on the reference's **metadata** plane under the same names and return
types, and the differ's anchors for those four land in `metadata/**` because the anchor is chosen by
grepping the return-type name, not by finding the registration.

So four rows are not "port-only roots": they are roots the port declares twice, once on each plane, and
the reference declares once. Closing them means removing the core-plane registration, which needs the
callers moved first — `front-core/src/file_upload.rs:246/:258/:265` sends the three upload mutations on
`Endpoint::Core` (`/graphql`) and pins that at `:647/:663/:674`; `Endpoint::path()` maps
`Metadata → /metadata` at `front-core/src/client.rs:18`. The reference's metadata plane also carries the
logo/application upload family (`completeNewWorkspaceLogoUpload`, `createNewWorkspaceLogoUpload`,
`completeApplicationFileUploads`, `createApplicationFileUploads`,
`completeWorkspaceMemberProfilePictureUpload`) which the name census here confirms the port does not add
on its core plane.

`search` and `abortFileUpload` stay port-only: no reference root on either plane contains the fragment
`search`, and `abortFileUpload` is absent from both.

## 6. The request-size wall is 25,000,000 bytes and the port answers 200 (`legs-size-*.txt`)

Measured on the reference metadata plane, signed, `application/json` with a valid document inside so an
accepting side answers data:

| sent bytes | result |
| --- | --- |
| 2,097,206 … 24,117,248 | `200` `{"data":{"__typename":"Query"}}` (31 bytes) |
| **25,000,000** | `200` data |
| **25,000,001**, 25,000,002, 25,165,824, 26,000,000, 32,505,864 | `413` `{"errors":[{"message":"Request body too large","extensions":{"code":"REQUEST_ENTITY_TOO_LARGE"}}]}` — 98 bytes, `content-type: application/json; charset=utf-8`, **no `allow` header** |

The core plane (`/graphql`) moved identically at every size (`legs-size-limit.txt`), so one constant covers
both. The boundary is decimal 25 MB with the equality case accepted (`> limit`, not `>= limit`).

The port compares against `MAX_BODY_BYTES = 1024 * 1024` (`crates/server/src/metadata/api.rs:74`, used at
`:385`) and answers **`200`** with
`{"errors":[{"message":"Request body was too large or could not be read.","extensions":{"code":"GRAPHQL_VALIDATION_FAILED"}}]}`
(125 bytes) — legs `big-json-2m`, `big-form-2m`, `big-nomedia-2m` in `legs-body-limit.txt`. So a
1–25 MB metadata request that the reference executes is refused by the port, and refused with a success
status and a validation code.

Two consequences recorded, not yet acted on: the constant is 24× below the reference's, and the refusal
is the wrong status. The oversized `application/x-www-form-urlencoded` leg shows the reference parses the
body before the limit matters for its own reason (`Unexpected parameter "pad"`, 400 / 112), and the
no-media-type oversized leg echoes the parsed key back at 400 / 1,048,749 — both are consistent with the
layer model in §1 and neither is a size refusal.

Separately, `legs-body-limit.txt` shows the malformed-JSON frame is **not** one shape on the reference: an
empty body gives the GraphQL envelope (`POST body sent invalid JSON.` + `originalError`, 400 / 195) while a
truncated body (`{"query":"…","var`) and a binary body give the framework's own exception body —
`{"message":"Unterminated string in JSON at position 35 (line 1 column 36)","error":"Bad Request",
"statusCode":400}` (400 / 114) and `{"message":"Unexpected token '\u0000', …","error":"Bad Request",
"statusCode":400}` (400 / 123). The port answers the GraphQL envelope for all three. That is the
`from_slice` arm §3 leaves unflipped, stated here with the bytes.

## 7. Flip suite result (`flip-log.txt`, 14:55:37Z–15:11:07Z, 27 mutants)

Group stamps: `BASE_RC=0` (`test result: ok. 1 passed; 0 failed; … 2671 filtered out`),
`ANCHOR_CENSUS_RC=0` with every anchor `hits=1` forward, `RESTORED_PATCH_LINES=657` equals
`BASELINE_PATCH_LINES=657`, `FLIP_GREEN_RC=0` on the restored tree, and `RESTORE_MATCH=1` on 27/27.
26 mutants answer `RC=101` with `COMPILE_ERRORS=0` and exactly one failed leg; none of them leaves a
panic outside the pin.

Three rows in that log need reading, not smoothing:

- 23 of the 26 fail on the leg the mutant names (`FLIP_<name>_EXPECT_HITS=1`).
- `array-word-is-object` and `number-word-is-string` also fail, but the reported leg is an earlier one in
  the table — `leg form document with a bracketed variables value` and `leg document parameter that is
  not a string`, both at `api.rs:2692`. The pin is a single `#[test]` looping over the leg table, so the
  first mismatched assertion aborts the loop and later legs never run. `EXPECT_HITS=0` on those two rows
  therefore means "caught, but reported on an earlier leg", not "caught by accident". Splitting the loop
  into one `#[test]` per leg is the only way to see all mismatches a mutant causes; recorded as a limit of
  this instrument.
- `null-parameter-refused` is **green** (`RC=0`, nothing failed) and it is an equivalent mutant, not an
  unpinned behaviour. The mutation turns the `Value::Null` arm of `unaccepted_type_word`
  (`crates/server/src/metadata/api.rs`, `fn unaccepted_type_word`) from "accept" into "refuse with
  `object`". That arm cannot be reached: `GraphqlRequestBody.variables` and `.extensions` are
  `Option<Value>`, so serde maps a JSON `null` to `None`, not to `Some(Value::Null)` — the absent case and
  the null case are the same value by the time the gate runs. The behaviour the mutant *would* change is
  still pinned: leg `body with a null variables value` asserts `{"query":"query{ __typename
  }","variables":null}` is accepted and reaches the parser, and the reachable sibling of the null case (a
  variables value that arrives as a **string**, which only a urlencoded body can produce) is now captured
  byte-identical on both sides in `legs-string-variables.txt`:

  | leg | reference | port |
  | --- | --- | --- |
  | form `variables={"a":1}` | 400 / 135 `Expected "variables" param to be empty or an object, but given string.` + `allow` | identical |
  | form `variables=null` | 400 / 135 same | identical |
  | form `variables=notjson` | 400 / 135 same | identical |
  | form `variables=` (empty) | 400 / 135 same | identical |
  | form `variables=[1]` | 400 / 135 same | identical |
  | form `extensions={"a":1}` | 400 / 136 `Expected "extensions" param … given string.` | identical |

  So the reference does **not** JSON-parse a string `variables` in a POST body; it refuses the type before
  looking at the contents, which is what the port does. All 12 POST legs match byte for byte.
  The same three values through the GET query-parameter path behave differently and are recorded, not
  matched: `variables={"a":1}` and `variables=null` give 200 `{"data":{"__typename":"Query"}}` on both
  sides, but `variables=notjson` gives the reference **500 / 78**
  `{"errors":[{"message":"Unexpected token 'o', \"notjson\" is not valid JSON"}]}` against the port's
  200 / 117 — open item 3, unchanged by this work.
