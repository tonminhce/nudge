# Core-plane verb allowance and the assigned core rows (lane `83964a70…`, 2026-12-05)

All legs were run against the running reference `http://127.0.0.1:3001` (container `twenty-ref`,
`Host` rewritten by the differ's `loopback()` rule). Nothing was written to the reference and
`twenty_ref` was never mutated: every leg is either a read document or a mutation the reference refuses
before it executes — on core the upload and One-style mutation names do not exist
(`Cannot query field …`), and on metadata they fail their own validation, as the captured messages show
(`Value "ATTACHMENTS" does not exist in "FileFolder" enum.`,
`Field "createFileUpload" of type "FileUploadTarget!" must have a selection of subfields`,
`Entity performing the request does not have permission` for `completeFileUpload`). The row counts in
the captured bodies confirm it: `people.totalCount` reads `1` and `companies.totalCount` reads `2` in
every one of the twelve artifacts, from the first capture to the last. The lane token in
`/tmp/ci-ref-token.json` was minted by this lane from `/tmp/ref-token-creds.json` so the ledger
instrument's aged token stayed untouched.

Instruments in this directory, each writing a `*.json` artifact of the same name (`python3 <script>.py`,
the verb probes take an optional port argument): `ci-method-matrix.py` (verb/frame matrix),
`ci-method-sweep.py` (two-pass determinism), `ci-engine-split.py` (the 12-document verb table),
`ci-method-threshold.py` (body-size discriminator), `ci-verb-extra.py` (empty/no/bad body,
HEAD/OPTIONS/TRACE/FROB), `ci-verb-order.py` (guard ordering against auth, media type, parse),
`ci-extras-verbs.py` (the seven port-only core roots across five verbs on both planes),
`ci-claim-probe.py` (which roots the reference engine claims), `ci-abort-probe.py` (upload-family root
existence per plane), `ci-probe-abort.py` (`ci-ref-census.json`, the two-plane root census),
`ci-288-probe.py`, `ci-290-probe.py`.

## The verb contract the reference actually implements

`query/entry/graphql.rs::graphql_any_endpoint` used to refuse any verb other than GET/POST before it
looked at the document. The reference does not do that: on the core plane the refusal lives in the
framework handler that answers schema-level refusals, so a document the core engine serves runs on
PUT, PATCH, DELETE and TRACE exactly as it does on POST, and only a framework-answered leg gets
`405 / 107 bytes / allow: GET, POST`.

```
### A. reference core /graphql - 12 documents x 4 verbs, signed
leg                        bytes  POST          PUT           PATCH         DELETE
core/record-root           43     200/36/e      200/36/e      200/36/e      200/36/e
core/record-root-other     46     200/39/e      200/39/e      200/39/e      200/39/e
core/record-root-args      51     200/36/e      200/36/e      200/36/e      200/36/e
core/typename-only         32     200/31/f      405/107/f     405/107/f     405/107/f
core/unknown-root          43     200/169/f     405/107/f     405/107/f     405/107/f
core/record-plus-typename  54     200/155/e     200/155/e     200/155/e     200/155/e
core/typename-then-record  54     200/155/e     200/155/e     200/155/e     200/155/e
core/record-bad-arg-type   55     200/208/e     200/208/e     200/208/e     200/208/e
core/record-missing-arg    46     200/172/f     405/107/f     405/107/f     405/107/f
core/mutation-missing-args 38     200/211/e     200/211/e     200/211/e     200/211/e
core/metadata-root-on-core 70     200/162/f     405/107/f     405/107/f     405/107/f
core/introspection-on-core 53     200/52/e      200/52/e      200/52/e      200/52/e
```

`/metadata` is the opposite: all twelve documents are framework-answered there (`…/f`), so every
non-GET/POST verb reads `405 / 107` unconditionally — the plane the port already matches.

The discriminator is not body size, not the media type, not the operation kind: `ci-method-threshold.py`
shows a 135-byte `__typename` body still answering `405` while a 38-byte `people` body executes, and
`ci-method-sweep.py` captured the whole 25-leg matrix twice in opposite order with
`passDisagreements: []`, so the split is deterministic. The split is which handler answers: the core
engine route (it ignores the HTTP method) versus the GraphQL framework handler (it enforces it).

`ci-claim-probe.py` pins down what the engine route claims, one root at a time:

```
destroy-person-noargs     POST 200/211 engine   Missing required argument: "id" (UUID)
destroy-person-noargs     PUT  200/211 engine
person-one                POST 200/188 engine   Argument not allowed: id
person-one                PUT  200/188 engine
alias-record              POST 200/31  engine   {"data": {"p": {"totalCount": 1}}}
alias-record              PUT  200/31  engine
type-introspection        POST 200/36  engine   {"data": {"__type": {"name": "Query"}}}
type-introspection        PUT  200/36  engine
schema-introspection      POST 200/58  engine   {"data": {"__schema": {"mutationType": {"name": "Mutation"}}}}
schema-introspection      PUT  200/58  engine
record-and-extra          POST 200/155 engine   This query cannot be executed as a single request…
record-and-extra          PUT  200/155 engine
record-and-unknown        POST 200/155 engine   This query cannot be executed as a single request…
record-and-unknown        PUT  200/155 engine
update-person-noargs      POST 200/174 framework Cannot query field "updateOnePerson" on type "Mutation".
update-person-noargs      PUT  405/107 framework allow=GET, POST
update-person-empty-data  POST 200/174 framework Cannot query field "updateOnePerson" on type "Mutation".
create-person-noargs      POST 200/174 framework Cannot query field "createOnePerson" on type "Mutation".
search-root               POST 200/566 framework Cannot query field "id" on type "SearchResultConnection".
search-root               PUT  405/107 framework allow=GET, POST
typename-in-alias         POST 200/22  framework {"data": {"t": "Query"}}
typename-in-alias         PUT  405/107 framework allow=GET, POST
```

So the engine claims a record resolver root (`people`, `person`, `destroyPerson`, aliased or not) and
the `__schema`/`__type` introspection roots, and it claims them even when it then raises an argument
error. `search` is a real root on the reference core plane but the framework serves it, so it carries
the allowance; so does the aliased `__typename`; so do the One-style mutation names, which the
reference does not declare at all (its record mutations are `destroyPerson`/`person`/`people`, matching
the port's own resolver names at `query/entry/schema.rs:1885`-`:1901`, where the One-style names are
already pinned as refused roots at `query/entry/graphql.rs:13725`).

`ci-extras-verbs.py` covers the seven roots the port serves on its core plane but the reference does
not declare there, all signed, on five verbs:

```
currentWorkspace    POST 200/171 f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
recordPermissions   POST 200/172 f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
coreWorkflows       POST 200/175 f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
answerToolCall      POST 200/803 f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
createFileUpload    POST 200/175 f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
completeFileUpload  POST 200/177 f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
abortFileUpload     POST 200/174 f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
typename-only       POST 200/31  f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
unknown-root        POST 200/169 f   PUT/PATCH/DELETE/TRACE 405/107 f allow=GET, POST
record-root         POST 200/36  e   PUT/PATCH/DELETE/TRACE 200/36  e (identical body)
```

The same roots on `/metadata`, where `currentWorkspace`, `createFileUpload`, `completeFileUpload`,
`coreWorkflows`-adjacent and `recordPermissions` do exist, are framework-answered too: every verb but
GET/POST reads `405 / 107 / allow: GET, POST` there. `ci-abort-probe.py` adds the root-existence
legs: on core every upload-family name answers `Cannot query field "…" on type "Mutation"`, while on
metadata `createFileUpload` and `completeFileUpload` exist (they answer `Field "…" of type
"FileUploadTarget!" must have a selection of subfields`) and `abortFileUpload` does not
(`Did you mean "createFileUpload" or "c…`).

```
### C. reference guard ordering, core first then metadata
core-PUT-empty-json        PUT     405  application/json; charset=utf-8    allow=GET, POST  GraphQL only supports GET and POST requests.
core-PUT-no-body           PUT     405  application/json; charset=utf-8    allow=GET, POST  GraphQL only supports GET and POST requests.
core-PUT-bad-json          PUT     400  application/json; charset=utf-8    allow=None       {"message":"Unexpected token 'n', \"not-json\" is not valid JSON"…}
core-PUT-typename          PUT     405  application/json; charset=utf-8    allow=GET, POST
core-PUT-record            PUT     200  application/json                   allow=None       {"data":{"people":{"totalCount":1}}}
core-PUT-search-string     PUT     405  application/json; charset=utf-8    allow=GET, POST
core-PUT-anon-record       PUT     200  application/json                   allow=None       {"errors":[{"message":"Authentication required"…
core-HEAD-record           HEAD    200  application/json                   allow=None       (body stripped)
core-TRACE-record          TRACE   200  application/json                   allow=None       {"data":{"people":{"totalCount":1}}}
core-OPTIONS-record        OPTIONS 204  -                                  allow=None       (no content type)
core-FROB-record           FROB    400  -                                  allow=None
core-PUT-variables-shape   PUT     200  application/json                   allow=None       {"data":{"people":{"totalCount":1}}}
core-PUT-subscription      PUT     405  application/json; charset=utf-8    allow=GET, POST
core-PUT-typename-anon     PUT     200  application/json                   allow=None       Authentication required
core-PUT-unknown-root-anon PUT     200  application/json                   allow=None       Authentication required
core-PUT-empty-json-anon   PUT     200  application/json                   allow=None       Authentication required
core-PUT-media-type        PUT     405  application/json; charset=utf-8    allow=GET, POST
core-PATCH-record          PATCH   200  application/json                   allow=None       {"data":{"people":{"totalCount":1}}}
core-PUT-mutation-shape    PUT     405  application/json; charset=utf-8    allow=GET, POST
meta-PUT-empty-json        PUT     405  application/json; charset=utf-8    allow=GET, POST
meta-HEAD-record           HEAD    405  application/json; charset=utf-8    allow=GET, POST
```

Ordering that follows from table C:

1. authentication runs first and answers with the engine writer — an anonymous `PUT` of a `__typename`
   or `{}` document gets `200 / Authentication required`, never `405`.
2. the JSON body parse runs next — `PUT` with malformed `application/json` gets the transport's `400`
   exception document, not the GraphQL `405`. An empty body passes the parse (it yields `{}`), which is
   why `core-PUT-no-body` and `core-PUT-empty-json` land in the framework leg.
3. the framework handler applies the verb allowance, which therefore beats its own media-type check
   (`PUT` + `text/plain` is `405`, while `POST` + `text/plain` is `415`) and beats document parsing
   (`PUT` with `{"query":"{"}` is `405`).
4. a document the core engine recognises is executed regardless of verb, including `TRACE`; `HEAD`
   reaches it too and the transport strips the body, and `OPTIONS` never reaches the plane at all
   (`204`, no content type — the CORS layer, owned by `routes/**`).
5. the reference parses an `application/x-www-form-urlencoded` body and executes it on any verb
   (`PUT form-media` → `200/36` engine, byte-identical to POST), but a form body that the framework
   refuses (`bogus=1`, empty, `query{__typename}`) is a framework leg → `405`.
   `application/graphql` is not supported by the reference at all: even on POST it answers
   `Cannot query field "people" on type "Query"`, so its non-POST legs are framework → `405`.

## Port change

`query/entry/graphql.rs` now decides the refusal per answering layer instead of per route.
`graphql_any_endpoint` stopped refusing verbs, and `execute_graphql` carries
`verb_guarded = method != POST && method != GET` into the framework-answer sites only — the
`application/graphql` leg, the empty-`application/json`-body leg, the form-parse refusal, the
unsupported media type, the query-less refusal, the string-parameter refusal, the document parse
failure, the operation-selection failure, the subscription leg, the `GRAPHQL_VALIDATION_FAILED` family
inside `core_validation_errors`, and the three dispatch arms:

- `RootClassification::Core` refuses after the multi-root `has_workspace_field` refusal, because the
  reference's framework answers every root in that class on its core plane — the seven extras of
  `CORE_ROOT_FIELDS` (`graphql.rs:3930`-`:3939`) included, each measured above.
- `RootClassification::Workspace` refuses unless `engine_served`, which keeps `search` on the
  framework side: the reference serves `search` from its framework handler, so the root carries the
  allowance even though the port routes it through `execute_workspace`.
- `RootClassification::Introspection` refuses unless `engine_served`, so a bare or aliased
  `__typename` leg keeps the allowance while `__schema`/`__type` execute.

`engine_root` (next to `has_workspace_field`) is the predicate behind `engine_served`: an engine root
is a `Workspace` root other than `search`, or `__schema`/`__type`; a `Core` root is never engine-served.
The engine sites themselves — `execute_workspace`, `core_operation`, the multi-root refusal — keep
answering on every verb, so PUT/PATCH/DELETE/TRACE return exactly what POST returns for the documents
of table A, and POST/GET behaviour is unchanged on every site except that an empty
`application/json` body on a non-POST verb now answers `405` instead of falling into the body-parse
refusal.

Pin: `the_core_plane_applies_the_verb_allowance_only_where_the_reference_framework_answers`
(`query/entry/graphql.rs:12597`). Its legs are the documents of table A, table C and the two probes
above verbatim: 14 engine legs assert that PUT/PATCH/DELETE/TRACE answer byte-for-byte what POST
answers and declare no allowance, and 25 framework legs assert
`(405, "GET, POST", the 107-byte allowance document)`; three more legs cover a record document served
from the URI query string with an empty body.

**Status of that pin at capture time: not yet executed.** `memory_pressure` read 43-44% free with
111 MiB unused and 3.9 GiB of swap already committed, and the brief says to defer the compile below
45%; `cargo fmt --all --check` is rc 0 (rustfmt parsed the file) and no `cargo`/gate process was
alive. Verification legs to run when the machine has headroom, in this order:

```sh
export CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection
cargo test -p nudge-server --lib -- query::entry::graphql::tests::the_core_plane_applies_the_verb_allowance_only_where_the_reference_framework_answers -- --exact
cargo test -p nudge-server --lib -- query::entry::graphql::tests::a_refused_core_request_keeps_the_reference_frame_for_its_leg -- --exact
cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings
```

Each leg is judged by its `running 1 test` / `test result:` line, never by the exit code.

## Assigned rows, measured today

**Target 1 — the `Boolean!` op-extra row the ledger anchors at `query/entry/graphql.rs:3870` on
`233d080c` (`abortFileUpload`, which sits at `:3936`/`:4012`/`:5419` after this lane's edit).**
The reference has no counterpart on either plane, measured directly rather than from a root list:
`abortFileUpload` answers `Cannot query field "abortFileUpload" on type "Mutation"` on core
(`200/174`, framework writer) and the same refusal with suggestions on metadata, and so do
`createFileUpload`, `completeFileUpload`, `deleteFileUpload` and `uploadFile` on core. Metadata is the
plane that declares the family — `createFileUpload` (`FileUploadTarget!`) and `completeFileUpload`
(`FileWithSignedUrl!`) exist there and answer `must have a selection of subfields`, alongside the other
seven upload names in `ci-ref-census.json`: `completeAppTarballUpload`,
`completeApplicationFileUploads`, `completeNewWorkspaceLogoUpload`, `completeWorkspaceLogoUpload`,
`completeWorkspaceMemberProfilePictureUpload`, `createApplicationFileUploads`,
`createNewWorkspaceLogoUpload`. No plane declares a root matching `abort`.
So the root is genuinely port-only and cannot be closed by matching a reference shape. Dropping it
breaks a shipped caller in another lane's file: `front-core/src/file_upload.rs:16` sends
`mutation AbortFileUpload($fileId: String!) { abortFileUpload(fileId: $fileId) }`, and the file already
carries three pins (`graphql.rs:7972`, `:9820`, plus `:6948`/`:7138` for the resolver semantics).
Not closable inside `query/entry/**`; needs either the front caller removed or the row kept as
port-only-by-decision.

Caveat for anyone reusing `ci-ref-census.json`: its `queryRootNames`/`mutationRootNames` lists
(core 116/418, metadata 163/309) under-count the reference's real roots, and the under-count is now
measured to the request rather than inferred from error text — see *The core plane publishes less than
it answers* below. Every absence claim in this document therefore rests on the live refusal legs of
`ci-abort-probe.py`, `ci-claim-probe.py` and `ci-ghost-roots.py`, not on the census.

**#288 — an Int argument position.** Two families, both already pinned on this tip, and both
re-measured against the live reference today:

```
### E. reference today
core-first-float       200 ['BAD_USER_INPUT']              invalid input syntax for type bigint: "2.5"
core-first-float-225   200 ['BAD_USER_INPUT']              invalid input syntax for type bigint: "3.25"
core-first-string      200 ['BAD_USER_INPUT']              Invalid argument: "first" must be a number
core-first-bool        200 ['BAD_USER_INPUT']              Invalid argument: "first" must be a number
core-first-neg         200 ['BAD_USER_INPUT']              First argument must be non-negative
core-first-float-10    200 ok
core-first-array       200 ['BAD_USER_INPUT']              Invalid argument: "first" must be a number
meta-schema-float      200 ['GRAPHQL_VALIDATION_FAILED']   Int cannot represent non-integer value: 1.5
```

The core plane does not coerce: `first: 1.5` reaches SQL as `first + 1` and the reference leaks
`invalid input syntax for type bigint: "2.5"`, which the port already models at
`graphql.rs:1848` with the `+1` rule pinned at `graphql.rs:9663`. The scalar-coercion message
`Int cannot represent non-integer value: 1.5` is the metadata-plane/`paging` contract, pinned for the
core argument positions at `graphql.rs:9747` over `non_integer_argument` at `graphql.rs:3813`.
Both families are therefore measured two-sided today; no code change is pending for #288.

**#289 — `createFileUpload` on core.** Same census: the reference declares it on `/metadata` returning
`FileUploadTarget!`, never on `/graphql` (measured above). The port declares it in `CORE_ROOT_FIELDS`
(`graphql.rs:3930`-`:3939`) and keeps it because `rust/crates/front-core/src/file_upload.rs:13/:14/:16`
send the three mutations and `:286/:302/:319` read the three response keys;
`the_file_upload_core_roots_stay_served_because_the_shipped_front_caller_reads_them`
(`graphql.rs:9899`) pins that decision. Closing the row means moving the three roots to the metadata
plane, which is `metadata/api/**` (meta-converge lane) plus the front caller — outside this lane.

**#290 — a scalar operand on a composite filter field.** Closed and pinned, but in
`query/filter/model.rs`, not in the entry file. The reference answers the composite sub-field message
today, and the port pins the identical literal:

```
### F. reference core, today
name-scalar                Sub field "0" not found for composite type: FULL_NAME. Available sub fields: firstName, lastName.
company-scalar             Cannot filter by relation field "company": use "companyId" instead
id-scalar                  Filter value for field "id" must be an object
createdAt-scalar           Filter value for field "createdAt" must be an object
bogus-scalar               Object person doesn't have any "bogusZz" field. Filter keys must be field names or and/or/not…
```

Port side: `query/filter/model.rs:275` builds the composite message, `:265` the unknown-field message,
`:285` the relation message, and `filter_tree_walk_reports_the_captured_errors` (`:1304`) pins
`composite_scalar_operand`, `composite_multi_char_scalar` and `composite_list_operand` against the
literal strings above. The fix the row describes is present; a lane that wants it re-attributed needs
`query/filter/**`, which is outside this lane's ownership.

**#283 — remaining core-schema shape divergences.** The published ledger on `233d080c` carries one
`introspection` row anchored at `metadata/api/selection.rs:12697`, i.e. the metadata plane
(meta-converge lane). Core coverage legs read 100%, and `feature/meta-converge-2` is at `74614cfd`
actively measuring `__schema`, so this lane stays out of those files.

## The core plane publishes less than it answers

Captured 2026-12-05 with `ci-mint-ref.py` (the reference access token lives thirty minutes, so every
capture here runs off a fresh mint; the script prints no token material). Artifacts:
`ci-schema-roots.json`, `ci-ghost-roots.json`, `ci-ghost-exec.json`, `ci-ghost-shape.json`,
`ci-ghost-roots-live.json`, `ci-hidden-roots.json`.

`__schema` on reference core enumerates **116 Query + 418 Mutation = 534** roots, which is exactly the
`core /graphql 534/534` operations denominator of the published ledger block
(`rust/UI_PARITY.md:6921`, `measured 2026-12-05-7ee834ef-seeded`); metadata enumerates 163/309. Asking
the same URL for the roots by document instead of by introspection shows the two are not the same
schema object:

| root | in core `__schema` | what reference core actually answers |
| --- | --- | --- |
| `search` | no | `{ search(searchInput: "zz-never-xyz", limit: 1) { edges { node { __typename } } } }` → 200 `{"search":{"edges":[]}}`; `pageInfo { hasNextPage }` → 200 `false`; missing arg → `Field "search" argument "searchInput" of type "String!" is required`; `__type(name: "SearchResultConnection")` → `data.__type = null` |
| `coreWorkflows` | no | `{ coreWorkflows(first: 1) { totalCount } }` → 200 `{"coreWorkflows":{"totalCount":0}}`, and `{ ... edges { node { __typename } } }` → 200 `{"edges":[]}`; `__type(name: "CoreWorkflowConnection")` → null |
| `answerToolCall` (mutation) | no | `mutation { answerToolCall { __typename } }` → `Field "answerToolCall" argument "input" of type "AnswerToolCallInput!" is required`; with `{toolCallId, answer}` → `Field "AnswerToolCallInput.threadId" of required type "UUID!" was not provided` (not executed — a real answer would write) |
| `createWorkspaceMember`, `restoreWorkspaceMember` under a **query** operation | not listed on Query | accepted as query fields: `Missing required argument: "data" (object)` and `: "id" (UUID)` — so an operation-class probe is not an existence test either |
| `currentUser`, `currentWorkspace`, `recordPermissions`, `createFileUpload`, `completeFileUpload`, `abortFileUpload`, `objects`, `workflows`, `getToolIndex`, `uploadAppTarball`, `gettingStartedWorkflowPreviews` | no | `Cannot query field "X" on type "Query"` — absent both ways, so these absences stand |

Read-only proof for the run: the same script re-read `people.totalCount = 1` and
`companies.totalCount = 2`, the constants carried by every other artifact in this directory.

Mechanism in the instrument: `fetch_live_surface` (`rust/tools/api-surface-diff.py:4103`) builds its
root inventory from `BULK_TYPES` (`:254`) into `roots` (`:439`), and `op-extra` is emitted whenever a
port root is missing from that set (`:4519`-`:4527`). A reference root that answers but is never
published can therefore only ever score as a port extra.

What that does to the six `core/*` `op-extra` rows on the published tip:

| row | measured status |
| --- | --- |
| `core/Query` … `port serves SearchResultConnection!` (`metadata/builders.rs:96`) | **false positive at root level.** Reference core answers `search` with required `searchInput: String!`, the same argument the port publishes (`query/entry/schema.rs:499`), on the same type name the port declares (`:497`). |
| `core/Query` … `Workspace!` (`metadata/api/handlers.rs:251`), `core/Query` … `[RecordPermissionsResult!]!` (`metadata/api/selection.rs:4229`), `core/Mutation` … `FileWithSignedUrl!` (`:4284`), `core/Mutation` … `FileUploadTarget!` (`:4313`) | not "no reference counterpart". Metadata `__schema` lists `currentWorkspace` and `recordPermissions` on Query and `createFileUpload`/`completeFileUpload` on Mutation, and core refuses all four. The divergence is plane placement — the port answers on core what the reference answers on metadata — so closing it means moving the caller in `front-core/**` (`front-core/src/file_upload.rs:13`/`:14`/`:16`), which is the front-ui lane, plus a metadata-plane change in meta-converge's files. |
| `core/Mutation` … `Boolean!` (`query/entry/graphql.rs:3870`, `abortFileUpload`) | the only one of the six that is genuinely absent from both reference planes, confirmed twice (`ci-abort-probe.py`, `ci-ghost-roots.py`). |

The port side could not be re-probed live: `http://127.0.0.1:3000` refused the connection at capture
time, so the port column above is read from source on this branch (`CORE_ROOT_FIELDS`,
`query/entry/graphql.rs:3939`, eight entries). Nothing in `rust/tools/api-surface-diff.py` or
`metadata/api/**` was edited by this lane — the requested instrument change is a behaviour leg (ask
`query { X }` for each name the port registry publishes, and treat an accepted-but-unpublished
reference root as parity rather than an extra). Until that leg exists, these six rows are
instrument-limited, and no verb-allowance work moves a row count either.

## `abortFileUpload` removed from the core plane (coordinator grant, 2026-12-05)

Row identity confirmed against the published table: the `core/Mutation | op-extra | root-op-extra`
line names `Boolean!`, and `Boolean!` is the return type of `abortFileUpload` — the array the ledger
anchored (`CORE_ROOT_FIELDS`, `query/entry/graphql.rs:3939` before this change, eight entries) held
`currentWorkspace, recordPermissions, coreWorkflows, createFileUpload, completeFileUpload,
abortFileUpload, answerToolCall, __typename`.

### Two-sided evidence that the reference has no abort root

Live, authenticated, read-only (`ci-schema-roots.json`, `ci-hidden-roots.json`, `ci-ghost-roots.json`,
`ci-cancel-roots.json`):

| plane | `createFileUpload` | `completeFileUpload` | `abortFileUpload` |
| --- | --- | --- | --- |
| core `__schema` (116 Query / 418 Mutation) | not listed | not listed | not listed |
| core, by document | `Cannot query field "createFileUpload" on type "Mutation"` | `Cannot query field "completeFileUpload" on type "Mutation"` | `Cannot query field "abortFileUpload" on type "Mutation"` |
| metadata `__schema` (163 / 309) | listed on Mutation | listed on Mutation | not listed |
| metadata, by document | accepted (`Unknown argument "input"` — its own arg shape) | accepted | `Cannot query field "abortFileUpload" on type "Mutation". Did you mean "createFileUpload" or "completeFileUpload"?` |

Shipped code, which settles whether the absence is a configuration artifact of this instance
(`ci-image-grep.sh` → `ci-image-grep.txt`, image `twentycrm/twenty:v2.61.0`,
`e657694ed25e4e82864b73c66d1779678aa620211929c1dda72bd2394a4d77ac`, read with `docker exec … grep`
only):

```
abortFileUpload            0     deleteFileUpload   0     abortSignedS3Upload  0
createFileUpload          84     completeFileUpload 79    uploadAppTarball    11
cancelUpload               0     abortUpload        0     unlinkFile           0
```

So the root is absent from every shipped package, not merely from the running schema — the port-only
status is real and the earlier "maybe it is S3-gated" reading is ruled out.

The capability the port's root served has no server-side counterpart either: `deleteApplicationFiles`,
`deleteFile`, `deleteOneFile`, `deleteManyFiles`, `createOneFile`, `updateOneFile`, `cancelUpload` all
answer `Cannot query field` on both planes (`ci-cancel-roots.json`). The reference cancels an upload by
aborting the browser request; nothing is asked of the server. That is what the port now does.

### Change

| file | what moved |
| --- | --- |
| `rust/crates/server/src/query/entry/graphql.rs:3939` | `CORE_ROOT_FIELDS` is `[&str; 7]` without `abortFileUpload` |
| `…/graphql.rs:4016` | the `"abortFileUpload"` dispatch arm is gone; `createFileUpload`/`completeFileUpload` arms unchanged |
| `…/graphql.rs:5415` | the `abortFileUpload` `field_entry` is no longer pushed into the published `Mutation` fields, so the port stops declaring `Boolean!` there |
| `…/graphql.rs:7625` | new pin `the_core_plane_publishes_no_abort_root_because_the_reference_ships_none`: absent from `schema_type_specs`, `!core_root_field("abortFileUpload")`, and a live core document answers `Cannot query field "abortFileUpload" on type "Mutation".` — the reference's measured string |
| `…/graphql.rs:9470` | `the_file_upload_core_roots_stay_served_because_the_shipped_front_caller_reads_them` now tabulates `createFileUpload` + `completeFileUpload` (the two roots the shipped caller still reads) instead of `createFileUpload` + `abortFileUpload` |
| `…/graphql.rs:12375` | the verb-allowance leg for this document is relabelled `unpublished-abort-root`; it still asserts `405 / GET, POST` because the root is now an unknown root, which is framework-answered either way |
| `…/graphql.rs:13462` | `the_core_root_catalog_matches_the_roots_the_handler_serves` carries the seven-entry literal plus `assert!(!core_root_field("abortFileUpload"))` |
| `…/graphql.rs` (old `7023`/`7213`/`6989`/`6602`/`8024`) | the two DB tests that drove the root through the entry (`the_abort_file_upload_graphql_mutation_cancels_unattached_files_only`, `…_denies_a_co_workers_upload`), their private `files_field_row` helper, the `abort` leg of the `UPLOAD_FILE` permission test, and the `field("abortFileUpload")` shape assertion are removed with the product path they covered. The cancel semantics themselves stay pinned at the storage layer in `file/upload.rs` (`:2229`, `:2281`, `:2320`, `:2363`, `:2407`, `:2412`, `:2422`, `:2429`, `:2483`, `:2521`), which is not this lane's file |
| `rust/crates/server/src/query/entry/schema.rs:531` | the `abortFileUpload(fileId: String!): Boolean!` SDL line is gone; the pin at `:1969` now asserts the two-root Mutation header and `!sdl.contains("abortFileUpload")` |
| `rust/crates/front-core/src/file_upload.rs` (granted) | `ABORT_FILE_UPLOAD_MUTATION`, `abort_upload_request_options`, `abort_file_upload`, and the three calls from the upload flow are removed; cancellation is now `signal.aborted() → Err(ClientError::Cancelled)`, which is the reference's behaviour. `cancellation_uses_a_dedicated_abort_mutation_payload`, `AbortRecorder`, `cancelling_an_upload_sends_the_abort_mutation_and_reports_the_server_answer` and `a_refused_abort_surfaces_the_graphql_error_instead_of_a_silent_success` went with the function; `create_upload_uses_the_existing_graphql_mutation_payload` and `completion_uses_the_existing_graphql_mutation_payload` still pin the two surviving operations |
| `rust/crates/front-app/src/file_field.rs:718` | `abort_file_uploads` keeps its local bookkeeping and no longer issues a request, so it lost its `token` parameter; `abort_all_uploads` (`:726`) and `abort_uploads_missing_from_draft` (`:735`) keep their signatures with `_token` so the six call sites in `record_index.rs`/`pages.rs`/`file_field.rs` (files this lane does not own) still compile. Dropping `_token` from those signatures is a follow-up for the front-ui lane |

`file/upload.rs::graphql_abort_file_upload` (`:1474`) is left in place — it is outside this lane's
ownership, and as a `pub` item of the lib crate it produces no dead-code warning.

### Row count

Expected on the folded tip: **36 → 35 rows / 36 → 35 groups, `op-extra` 6 → 5**, and no new
`op-missing` / `type-missing` row (the reference declares nothing named abort on either plane, and
`Boolean` is a scalar so no type is orphaned). That number is a **prediction from the instrument's
code path**, not a measurement: the differ builds the port's core inventory from the same
`schema_type_specs` `Mutation` fields this change edits (`api-surface-diff.py:4519`-`:4527`), so
exactly one row disappears. The measured figure comes from a port built off this branch with
`OUT_DIR`/`UI_PARITY_MD` redirected and `SYNC_UI_PARITY=0`, so the published ledger is untouched; if it
lands anywhere other than 35/35/5 the difference is the finding.

## Verification contract armed against `f25f92b2` (status: NOT YET RUN)

Nothing in the row-count section above has been compiled yet. The lane's build cache
`/tmp/nudge-target-core-introspection` was reclaimed mid-batch (`ls -d /tmp/nudge-target-*` shows only
auth-transport, front-ui, front-ui-trunk, meta-converge), so every leg below needs a cold build, and the
coordinator's `gate-batch.sh BA` harness (`test-workspace.sh`, pid 70340) owns `nudge_workspace_test` and
port 3040 while it runs. The job `/tmp/ci-pin-verify2.sh` (log `/tmp/ci-pin-verify2-2026-12-05.log`)
therefore waits for a real window (`free >= 48%`, `pgrep -x cargo` = 0, `pgrep -x rustc` = 0,
`pgrep -f 'gate-batch.sh|test-workspace.sh|measure-batch-ledger.sh|api-surface-diff.py'` = 0, two
consecutive samples) and re-checks the gate before **each** db_test leg, skipping rather than sharing the
database. It refuses to start at all if the worktree is dirty, and a job killed mid-flip restores
`graphql.rs` from an EXIT/TERM trap so the deliberate break cannot outlive the leg.

Legs, each run by full path with `-- --exact` and proven by its `running 1 test` / `test result:` line,
never by the exit code:

| tag | pin |
| --- | --- |
| `abort_pin` | `query::entry::graphql::tests::the_core_plane_publishes_no_abort_root_because_the_reference_ships_none` (`graphql.rs:7625`) |
| `catalog_pin` | `…::the_core_root_catalog_matches_the_roots_the_handler_serves` (`graphql.rs:13462`) |
| `blocker_pin` | `…::the_file_upload_core_roots_stay_served_because_the_shipped_front_caller_reads_them` (`graphql.rs:9470`) |
| `sdl_pin` | `query::entry::schema::tests::the_sdl_declares_the_upload_mutation_contract` (`schema.rs:1960`) |
| `verb_pin` | `…::the_core_plane_applies_the_verb_allowance_only_where_the_reference_framework_answers` (`graphql.rs:12182`) |
| `perm_pin` | `…::direct_file_upload_graphql_mutations_deny_without_permission_and_create_no_rows` (`graphql.rs:6477`) |

The last two are `#[tokio::test]` legs that `return` when `NUDGE_TEST_DATABASE_URL` is unset, so they
pass vacuously unless the variable is exported; the job exports the sanctioned
`nudge_workspace_test` URL (reuse only — it never creates or drops a database) plus `TEST_REDIS_URL` on a
private redis on 6497 and `NUDGE_REQUIRE_REDIS_TESTS=1`, and shuts its own redis down at the end.

Two non-vacuity flips, each restored with `git checkout -- <src>` and re-run green:

- **flip A** — `        RootClassification::Core => false,` (`graphql.rs:498`, anchor count 1) becomes
  `=> core_root_field(name),`. Expected RED on `verb_pin`: it proves the verb leg measures the claim
  rather than the wording.
- **flip B** — `const CORE_ROOT_FIELDS: [&str; 7] = [` (`graphql.rs:3939`) becomes `[&str; 8]` with
  `"abortFileUpload"` re-inserted. Expected RED on `abort_pin` (its `assert!(!core_root_field(…))`) and on
  `catalog_pin`. This is the half the removal could otherwise have faked: publishing is not the only place
  a port-only root can survive, and a pin that only reads `schema_type_specs` would stay green while the
  dispatch arm still answered.

Then `cargo test -j 2 -p nudge-front-core --lib`, the two wasm32 legs the canonical gate runs
(`cargo clippy -j 2 -p nudge-front-core --target wasm32-unknown-unknown --lib -- -D warnings` and
`-p nudge-front-app --bins`, both required to emit a `Checking` line so a warm-cache replay cannot read
as green), and `cargo fmt --all --check`.

### Ledger re-measure, redirected

The published block is untouched by this job: it calls `rust/tools/differ-fidelity-run.sh` with
`SYNC_UI_PARITY=0`, `OUT_DIR=/tmp/ci-ledger-out`, a unique `RUN_LABEL=core-abort-removal-2026-12-05`,
`NUDGE_PORT=3061` and `NUDGE_BIN=/tmp/nudge-target-core-introspection/debug/nudge-server`. The runner
already refuses a busy port, normalizes `PG_DATABASE_URL` to `nudge_ui_parity` (reused as seeded, never
dropped or re-seeded), refuses to boot under an `APP_SECRET` that does not match the database's
`core.signingKey`, and needs `redis://127.0.0.1:6379` alive. Totals are read out of
`api-surface-diff-core-abort-removal-2026-12-05.json` at `totals.rows` / `totals.groups` /
`totals.byKind`, so the numbers land comparable to the published 36/36 rather than to a hand count.
Expected, from the prediction above: **35 rows / 35 groups, `op-extra` 5, `core/*` op-extra 0, no new
`op-missing` or `type-missing` row.** Not yet measured.

## The framing rows: zero left in the published block

The coordinator's "if the framing rows are still open on your tip, take them" is answered by a census, not
a recollection. Counting the kind column of the generated block (`rust/UI_PARITY.md:6921`-`:7001`, measured
`2026-12-05-7ee834ef-seeded`) gives `route-extra` 29, `op-extra` 6, `introspection` 1 = 36 rows, and
**`framing` 0**. The `GET`/`POST /graphql` leg is what `0d62ca00` closed (verb allowance pinned by the
`verb_pin` leg above); the `POST /metadata` and `OPTIONS`/bad-JSON legs sit in `routes/**`, owned by the
auth-transport lane. Nothing left for this lane there.

## Next block: the `search` root is published by the port and only executed by the reference

Of the five `op-extra` rows that survive this removal, one is reachable from this lane's file and is the
cheapest remaining: `| core/Query | op-extra | root-op-extra | port serves SearchResultConnection! |
rust/crates/server/src/metadata/builders.rs:96 |`. Measured on the reference by `ci-ghost-roots.json` /
`ci-ghost-exec.json`: `search` is absent from core `__schema` (116 Query + 418 Mutation = 534, the exact
denominator the differ scores against) yet the same document executes there and returns a real connection.
The port does not match that split: it **publishes** the root at `graphql.rs:5193`
(`field_entry("search", non_null(named_type("SearchResultConnection")))`) and in the SDL at
`schema.rs:215`, while execution never depended on those lines — `classify_root` sends `search` to the
workspace plane at `schema.rs:1845`, the engine claims it at `graphql.rs:497`
(`RootClassification::Workspace => name != "search"`), and the resolver is entered at `graphql.rs:1038`.

So the row can close without touching the front end: drop the two published declarations, keep the
execution path, and the port's `__schema` matches the reference's 534 while `search` still answers. The
risk that must be measured rather than assumed is query validation — if the entry validates a root against
`schema_type_specs` before dispatch, removing the declaration turns an executing root into
`Cannot query field`, which is the opposite regression. The proof shape is therefore: a pin asserting
`search` is absent from the published core `Query` **and** a leg showing the same document still returns a
`SearchResultConnection` shape, plus a flip on the `classify_root`/`graphql.rs:1038` arm so the execution
half cannot be vacuous. That needs a compile window, so it is queued behind the verification job, and it
also depends on the coordinator's side of the instrument (a behaviour leg in `api-surface-diff.py` would make
every ghost root measurable instead of scoring it as a divergence).

## All six core `op-extra` rows mapped to a plane, an owner and a caller

Every cell below comes from `ci-schema-roots.json` (reference `__schema`: core 116 Query + 418
Mutation, metadata 163 + 309), `ci-hidden-roots.json` (what each root answers on each plane),
`ci-ghost-roots.json` (published vs executable), `ci-image-grep.txt` (the shipped image), and greps of
this tree. Nothing here is inferred from names.

| root | reference core | reference metadata | port duplicates it at | port metadata state | port caller | what closing the row needs |
| --- | --- | --- | --- | --- | --- | --- |
| `abortFileUpload` (Boolean!) | refuses, absent from `__schema`, 0 hits in the image | refuses | removed in `f25f92b2` (was `graphql.rs:3870`/`:5415`) | never declared | was `front-core/src/file_upload.rs` | **done by this lane** — no caller had to move because the reference has no cancel root at all |
| `currentWorkspace` (Workspace!) | refuses: `Cannot query field "currentWorkspace" on type "Query".` | **serves** it, returns data | `graphql.rs:5223` (published) + `:3989` (dispatch arm) + `schema.rs:1820` | **real arm** at `metadata/api/handlers.rs:251` (`current_workspace_dto`) | none: `grep -rn currentWorkspace rust/crates/front-*/src/` = 0 hits | **closable by this lane alone**: drop the core duplicate, pin the refusal. Caller-free, so no cross-lane grant |
| `search` (SearchResultConnection!) | **executable but unpublished** (ghost) | refuses | `graphql.rs:5193` + `schema.rs:215`; execution is independent: `schema.rs:1845`, `graphql.rs:497`, `graphql.rs:1038` | n/a | record search flows | instrument side: the differ scores the port against introspection only, so a root the reference executes without publishing reads as a divergence. Port side: the published declaration could go (the engine does not read it), but only with an executing leg proving it |
| `recordPermissions` ([RecordPermissionsResult!]!) | refuses | declared, **stubbed** | `graphql.rs:5212` + `:3990` | in `STUB_ROOTS` (`metadata/api/service.rs:12361`, 341 entries) | `front-app/src/record_merge.rs:249` with `RequestOptions::new(Endpoint::Core)` | chain: meta-converge arms the real root, then the caller moves to `Endpoint::Metadata`. Both files are outside this lane |
| `createFileUpload` (FileUploadTarget!) | absent from core `__schema` Mutation | field exists (probe failed on argument shape, not on the field) | `graphql.rs:5398` + `:3996` | in `STUB_ROOTS` | `front-core/src/file_upload.rs:244` (`Endpoint::Core`) | same chain; the caller file is front-core, which was granted for the abort call site only |
| `completeFileUpload` (FileWithSignedUrl!) | absent from core `__schema` Mutation | field exists | `graphql.rs:5409` | in `STUB_ROOTS` | `front-core/src/file_upload.rs:256` (`Endpoint::Core`) | same chain |

Two consequences worth stating plainly, because they change the queue:

1. `currentWorkspace` is the only remaining core row this lane can close **by itself, right now** — the
   reference refuses it on core, the port already serves it for real on metadata, and no shipped caller
   reads it off core. Expected effect if taken: **35 → 34 rows / 34 groups, `op-extra` 5 → 4**, with no
   `op-missing` row (the reference declares the root on metadata, where the port keeps it) and no
   `type-missing` row (the `Workspace` type stays published for the metadata plane). That is a prediction;
   it needs the same redirected measurement to be a number.
2. Three rows (`recordPermissions`, `createFileUpload`, `completeFileUpload`) are **blocked on
   meta-converge, not on this lane**: the port declares them on metadata but they sit in `STUB_ROOTS`, so
   moving a caller off `Endpoint::Core` today would send it to a stub. This lane deliberately kept the
   core duplicates for those three because removing them without a live metadata answer would break
   uploads and the record-permission check. Arming is `metadata/api/**` (meta-converge's file), then the
   two caller edits are front-core/front-app.

Not verified and deliberately not claimed: whether arming a stub reproduces the reference's argument
shape (`createFileUpload` on reference metadata rejected the probe's `input:` argument, so its real
signature still needs capturing before any caller moves).

## `currentWorkspace` dropped from the core plane (same method, one more row)

Row identity in the published block: `| core/Query | op-extra | root-op-extra | no reference counterpart |
port serves Workspace! | …/metadata/api/handlers.rs:251 | 1 |` — the differ maps the port's **core**
published root to the metadata handler that also implements it, which is the tell: the port answers the root
on two planes and the reference answers it on one.

Two-sided evidence, all from `ci-type-inventory.py` / `ci-type-inventory.json` (run with a freshly minted
reference token, `Host:` derived from `/tmp/nudge-ref-creds.json`, `GET`-free POSTs of `__schema` only —
nothing writes) plus the earlier `ci-hidden-roots.json` / `ci-ghost-roots.json`:

| fact | measurement |
| --- | --- |
| reference core publishes 116 Query + 418 Mutation roots over **664 types**; `currentWorkspace` is not among the roots and `Workspace` is not among the types | `ci-type-inventory.json` → `core.queryRootCount=116`, `core.mutationRootCount=418`, `core.typeCount=664`, `core.roots` = none of the six, `core.wanted.Workspace.published=false` |
| reference core **refuses** the document | `Cannot query field "currentWorkspace" on type "Query".` (`ci-hidden-roots.json`, `ci-ghost-roots.json` `executable:false`) |
| reference metadata **serves** it | metadata roots include `currentWorkspace` (query) and the metadata type list contains `Workspace` (`ci-type-inventory.json`); the document returns `data.currentWorkspace` (`ci-hidden-roots.json`) |
| the port serves it on **both** planes | metadata arm `metadata/api/handlers.rs:251` (`current_workspace_dto`, real, not in `STUB_ROOTS`) and the core plane at `graphql.rs` (published field + dispatch arm, both now removed) |
| no shipped caller reads it off core | `grep -rn currentWorkspace rust/crates/front-core/src/ rust/crates/front-app/src/ rust/crates/front-ui/src/` = **0 hits** |

### Change

| site | after |
| --- | --- |
| `rust/crates/server/src/query/entry/graphql.rs:3939` | `const CORE_ROOT_FIELDS: [&str; 6]` — `currentWorkspace` gone, so `core_validation_errors` (`:459`) now returns the field rejection for it |
| `…/graphql.rs:3988` | the `"currentWorkspace" => current_workspace(…)` arm is deleted; `recordPermissions` is now the first arm |
| `…/graphql.rs` (old `4343`-`4374`) | the private `async fn current_workspace` is deleted with the only arm that reached it (it used nothing that the removal orphaned: `project_record`, `RecordTypeNames`, `sqlx` all have other callers) |
| `…/graphql.rs:5187` | `let mut query_fields = vec![search_field, record_permissions_field];` — the published `Workspace!` root is gone, so `__schema` no longer counts it |
| `…/graphql.rs:7616` | new pin `the_core_plane_refuses_current_workspace_because_the_reference_declares_it_on_metadata`: absent from published `Query`, `!core_root_field(…)`, and `core_messages("query{ currentWorkspace { id } }", Core)` = the reference's refusal string |
| `…/graphql.rs:13410` | `a_served_core_root_reports_only_the_variable_rule` now drives `query($n:Int!){ coreWorkflows { id } }` — a root the core plane still serves, so the leg keeps testing the variable rule instead of accidentally testing the field rejection |
| `…/graphql.rs:13450` | catalog pin literal is the six-name list; `assert!(core_root_field("currentWorkspace"))` became `assert!(… == false)` |
| `…/query/entry/schema.rs:1818` | `pub const CORE_FIELDS: [&str; 11]` (workspace-scoped list no longer names a root the core plane serves) |

The verb-allowance pin (`:12345`, legs at `:12248` / `:12335`) needed no change: it asserts the **verb**
answer of each document class, never a data payload, and `currentWorkspace` was already labelled
`core-extra-*` — a root the engine does not claim, which is exactly what it now is on both sides.

### Expected ledger move, stated before measuring

The published block on `adf718e4` reads **36 rows / 36 groups**, `op-extra` 6. Two removals are in this
branch (`abortFileUpload` in `f25f92b2`, `currentWorkspace` here), so the expectation is **36 → 34 rows /
34 groups, `op-extra` 6 → 4**, with the surviving four being `SearchResultConnection!` (ghost-root
instrument artifact), `FileWithSignedUrl!`, `FileUploadTarget!`, `[RecordPermissionsResult!]!` (all three
blocked on meta-converge arming their metadata stub). No `op-missing` row may appear (the reference
declares neither root on core, and both remain declared/served where the reference declares them:
metadata for `currentWorkspace`, nowhere for `abortFileUpload`), and no `type-missing` row (`Boolean` and
`Workspace` stay in the published type lists; `Workspace` is still needed by the metadata plane). Any other
number is the finding.

## Correction: what the `search` row actually costs

The section above ("Next block: the `search` root …") said execution "never depended on those lines" and
listed `schema.rs:215` as a publication site. Reading the code closer: `schema.rs:215` is inside
`WorkspaceSchema::query_root_fields()`, whose only non-test consumer is `unused_schema_helpers`
(`graphql.rs:6082`) — it is not a publication site. And root-name gating is not the whole story: the
**argument contract** for `search` exists only on the published field entry (`graphql.rs:5193`-`5210`,
`searchInput` / `limit` / `after` / `includedObjectNameSingulars` / `filter` /
`excludedObjectNameSingulars`), which is what
`search_introspection_exposes_the_upstream_filter_contract` (`graphql.rs:8704`) pins. So unpublishing
`search` is not a free two-line deletion: it has to show that a real `search` document still validates its
arguments, otherwise the port trades one divergence for a broken search flow. That leg is what gates the
change, and it is why this batch ships `currentWorkspace` (no arguments, no caller, refused on both
reference planes' cores) and leaves `search` alone.

Also measured here for the first time, and worth an instrument note: the reference's core plane publishes
**664 types** and none of `Workspace`, `SearchResultConnection`, `RecordPermissionsResult`,
`FileUploadTarget`, `FileWithSignedUrl`, `CoreWorkflow(Connection)`, `ObjectRecordFilterInput` are among
them, while the port publishes all of them on core. The differ's core type leg is one-directional
(reference declares → port must declare), so this whole family of port-only core **types** is invisible in
the ledger — 0 rows for it today. That is a coverage statement, not a divergence claim: nothing in the
ledger depends on it, and the shipped instrument would need a second family to score it.

## The gate said what the removal actually cost: ten orphans in `file/upload.rs`

Batch BB's canonical gate stopped at the clippy leg on the folded tree (`2f1f62e6`, my component
`80a20586`): `clippy leg rc=101` with **zero lint tags** — a compile verdict. The message was
`could not compile nudge-server (lib) due to 10 previous errors`, and all ten were dead code in
`rust/crates/server/src/file/upload.rs`:

| item | pre-deletion line |
| --- | --- |
| `const UPLOAD_CANCELLATION_CLAIM` | `upload.rs:69` |
| `const UPLOAD_CANCELLATION_CANDIDATE` | `upload.rs:83` |
| `const UPLOAD_CANCELLATION_FINISH` | `upload.rs:89` |
| `pub async fn abort_file_upload` | `upload.rs:928` |
| `async fn abort_file_upload_inner` | `upload.rs:951` |
| `fn cancelled_file_not_found` | `upload.rs:1026` |
| `fn not_cancellable_upload` | `upload.rs:1034` |
| `fn recorded_uploader` | `upload.rs:1042` |
| `async fn finish_cancellation` | `upload.rs:1049` |
| `pub async fn graphql_abort_file_upload` | `upload.rs:1474` |

The mechanism is the module tree, not a lint setting: `lib.rs` declares `mod file;` (private) and
`file/mod.rs` declares `pub mod upload;`, so a `pub fn` in `file/upload.rs` is crate-visible only. Once the
core dispatch arm was gone, nothing outside the crate could reach `graphql_abort_file_upload`, and with it
the whole cancellation chain lost its only caller. Under `-D warnings` that is a hard error, which is the
correct verdict: the removal really did orphan a capability, not just a root name.

Option (b) — keep the root served — is not available, and the census is what proves it. A search of every
`.rs` file under `rust/crates` and every script under `rust/tools` for `abort_file_upload`,
`graphql_abort_file_upload` and `abortFileUpload` returned **only** `file/upload.rs` itself plus test/pin
literals: no REST route (`routes/**` has no cancel/delete-file handler; `file/upload.rs` owns the only
`DELETE FROM core.file` statements, at `:57`, `:61`, `:65` for expiry cleanup), no metadata-plane handler,
and no other crate. The remaining `abort*` hits are the front-end's own local bookkeeping
(`front-app/src/file_field.rs:718 abort_file_uploads`, a different function that never calls the server) and
pins that assert the refusal (`graphql.rs:7598`-`7607`, `:13464`, `schema.rs:1969`, and the meta-converge
lane's `metadata/api/service.rs:9372`). So the abort machinery was reachable exactly from the root that the
reference does not publish.

That makes option (a) the honest one: delete the chain. Applied as commit `00178cf5` (546 deletions, one
file), which removes the ten items above plus the six tests that drove them —
`aborting_a_pending_upload_removes_the_row_and_the_staged_object`,
`aborting_a_completed_but_unattached_upload_removes_the_row_and_both_objects`,
`aborting_a_file_already_attached_to_a_record_is_refused`,
`aborting_a_file_owned_by_another_workspace_is_refused`,
`aborting_an_upload_recorded_for_another_principal_is_refused`,
`a_storage_failure_keeps_the_cancellation_tombstone_for_a_retry` — and `forget_file_row`, the fixture those
tests alone called. No `#[allow(dead_code)]`, no `#[expect]`, no visibility widening, and no pin loosened:
the surviving `file::upload` suite is untouched and its legs run in the verification pass below.

Nothing else became unreferenced. Re-censused after the deletion: `StoredFileRow` (still read at
`upload.rs:825`, `:854`, `:1177`, `:1398`, with `deleted_at` read at `:1441`/`:1477`/`:1496`/`:1503`),
`temporary_file` (`:945`, `:1443`, `:1448`), `build_pending_upload_resource_path` (`:561`, `:736`),
`FileFolder::DIRECT_UPLOAD` (`:307`, `:928`), `file_location` (`:717`, `:956`), `file_storage` (12 sites),
`COMPLETE_FILE_UPLOAD_DEADLINE_SECS` (`:887`, `:897`) and `PENDING_UPLOAD_DELETE` all keep live callers, and
every `use` line still resolves to at least one reference (`IntoResponse` at `:661`+, `BodyExt` via
`body.frame()` at `:770`). `rustfmt --edition 2021 --check` on the edited file: clean.

The row's meaning stays two-sided, unchanged by the deletion: the reference publishes no abort root on
either plane (`ci-ghost-roots.json`, `ci-type-inventory.json`) and refuses the document with
`Cannot query field "abortFileUpload" on type "Mutation"` — that is the string the port now returns from the
same framework layer, pinned at `graphql.rs:7604`-`7607` — while the port no longer serves the root at all.
What the ledger moves to is measured, not asserted; the pending legs are the `nudge-server` clippy leg, the
ten pins with their flips, and the redirected differ run behind `WINDOW_STABLE` in
`/tmp/ci-pin-verify4-2026-12-05.log`.

## Re-measured on the folded tree: the leg is green for `nudge-server`, and `currentWorkspace` is now genuinely metadata-served

The coordinator re-folded with my fix and re-ran the canonical clippy leg on `ec51e3a2` (which contains
`83551dfa` — proven with `git merge-base --is-ancestor`). That log settles my leg with the compiler, not with
an argument: line 1 is `Checking nudge-server v0.1.0`, and the crate produces **no** error — the only failure
is `crates/front-app/src/record_index.rs:1595` `error[E0525]` (the front-ui lane's `view!` closure capturing
`select_field` by move), reported as `could not compile nudge-front-app (bin "nudge-front-app" test) due to 1
previous error`. The `could not compile nudge-server (lib) due to 10 previous errors` line from the first
batch-BB run is gone. `chain.log` stamps `clippy leg rc=101 (1 error tags, 1 nudge-server checking lines)`.

Two consequences recorded here so the ledger rows stay honest:

1. **The gate died before the harness leg**, so none of this batch's pins have executed yet — including the
   four pins this batch adds (`graphql.rs:7586`, `graphql.rs:7616`, `graphql.rs:13450`, `schema.rs:1960`).
   Compilation is proven; behaviour is not. The pin/flip pass runs in the lane job as soon as the memory
   window is real, and until it reports, those pins are unverified rather than green.
2. `currentWorkspace` is now a **real metadata arm**, not a stub, on the merged tip:
   `metadata/api/handlers.rs:251` routes `"currentWorkspace" if ctx.is_query` to
   `super::workspace::current_workspace_dto(ctx)`, and the same DTO is reached again through the
   user-record projection at `handlers.rs:2775`-`2777`. A count of the name inside
   `metadata/api/service.rs` reads **0** `STUB_ROOTS` entries, against 19 for `createFileUpload`, 12 for
   `completeFileUpload` and 1 for `recordPermissions` — the three that stay blocked-on-arming. So dropping
   `currentWorkspace` from the core plane removes a duplicate declaration without removing the capability,
   which is the condition the row needs. That also matches the auth lane's counter-evidence that the seven
   roots earlier listed as armed are not: the file itself says so for exactly those three.

## The harness caught the pin that this batch's own change broke

Batch BB's canonical gate reached the harness on the folded tree (`1b7bcd6c`, containing my `f63f3be5`) and
failed one test out of 3565, with the environment stamps clean (`HARNESS_DB_STATE=reachable`,
`HARNESS_DB_LOSS_LINES=0`, `HARNESS_REDIS_REFUSALS=0`, 7 `test result:` lines). The failure is mine and it is
a real behaviour verdict, not an ordering artifact:

```
query::entry::graphql::tests::a_served_core_root_reports_only_the_variable_rule
graphql.rs:13411  left:  ["Cannot query field \"currentWorkspace\" on type \"Query\".",
                           "Variable \"$n\" is never used."]
                  right: ["Variable \"$n\" is never used."]
```

Cause, stated plainly: this batch dropped `currentWorkspace` from the core plane, and that pin's query still
named it. The pin is supposed to prove the unused-variable rule is what a served core root reports; after the
removal the same document also draws the unknown-root rule, so the assertion stopped describing the rule it
targets. My earlier note in this file claimed the pin had been retargeted to `coreWorkflows` — it had not;
the edit never landed, and nothing had run it until this harness leg. That is exactly the gap flagged above
("compilation is proven; behaviour is not"), and the harness, not a cold lane build, is what closed it.

Fix, taking option (a) of the two the gate report offered. Reading the rule layer first so the new target is
proven rather than hoped for: `core_validation_errors` (`graphql.rs:459`-`475`) emits exactly two families —
the core-root gate when `!core_root_field(name)`, and `variable_validation_errors`. It never validates a
sub-selection. So any root listed in `CORE_ROOT_FIELDS` can only produce variable rules, and
`coreWorkflows` satisfies both conditions: it is in the gate list (`graphql.rs:3941`) and has a dispatch arm
(`graphql.rs:3991`). The pin now asserts each requirement on its own line instead of matching one exact list:

| assert | requirement |
| --- | --- |
| `core_root_field("coreWorkflows")` | the pin really is exercising a served core root |
| no message contains `Cannot query field` | the served root does not draw the unknown-root rule |
| a message equals `Variable "$n" is never used.` | the unused-variable rule still fires |
| `messages.len() == 1` | nothing else is reported |

The second pin the gate report asked for — that `currentWorkspace` is **not** a served core root — was already
in this batch and needs no duplicate: `graphql.rs:7616` asserts absence from the published `Query` fields
(`:7623`-`7630`), `!core_root_field("currentWorkspace")` (`:7631`), and the verbatim refusal
`Cannot query field "currentWorkspace" on type "Query".` (`:7632`-`7635`), while `graphql.rs:13476` repeats the
negative inside the root-catalog pin.

Two stale labels in the verb-allowance pin were renamed to match the change, because the documents they name
are no longer extra roots the core plane serves: `core-extra-current-workspace` → `refused-current-workspace-on-core`
(`graphql.rs:12333`) and `record-plus-core-extra` → `record-plus-refused-core-field` (`graphql.rs:12246`). These
strings only appear in assertion messages, so the rename moves no behaviour. Nothing was deleted, ignored, or
loosened: the pin still requires the variable rule to be the single report, and it now also requires the served
root to actually be served.

Status of the leg: `rustfmt --edition 2021 --check` on the edited file is clean, and the diff is 24 insertions /
8 deletions in `graphql.rs` only. The test itself has not been re-run by this lane — the lane's own target
directory is cold and the memory window has not held — so the rc for the rewritten pin comes from the next
canonical harness leg, which is warm.
