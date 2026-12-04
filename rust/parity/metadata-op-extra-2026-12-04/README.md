# The six `op-extra` rows live on the wrong plane, and one of them does not exist (2026-12-04)

Ledger rows: `op-extra` — "operations the port serves on `/metadata` that the reference does not have".
Baseline `50 rows / 46 groups / 2 gaps` on the AU tip `3888794a`, re-measured to `43 rows / 39 groups` on
the AV tip `20ec9439`. **The premise does not hold for five of the six rows**, and the captures here are
what shows it, not the reasoning.

Both sides were signed and read-only for every leg. The reference token was minted at 15:40Z
(`rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json`) and a `currentWorkspace { id }` root
returned a `data` object before the first probe. Every mutation leg omits its required arguments, so it
cannot write: graphql-js answers a missing-argument validation error, which proves the root exists without
executing it. `legs-root-existence.txt` carries the record census before and after the campaign.

## 1. Census: where each of the six roots actually is

`capture-root-planes.py`, `capture-root-shapes.py`, `capture-root-names.py` → `legs-root-shapes.txt`,
`ref-metadata-roots.txt`, `ref-core-roots.txt`, `port-core-roots.txt`.

| root | reference `/metadata` | reference `/graphql` | port `/graphql` | differ anchor |
| --- | --- | --- | --- | --- |
| `completeFileUpload` | `FileWithSignedUrl!` | absent | `FileWithSignedUrl!` | `metadata/api/selection.rs:4284` |
| `createFileUpload` | `FileUploadTarget!` | absent | `FileUploadTarget!` | `metadata/api/selection.rs:4313` |
| `currentWorkspace` | `Workspace!` | absent | `Workspace!` | `metadata/api/handlers.rs:251` |
| `recordPermissions` | `[RecordPermissions…!]!` | absent | `[RecordPermissionsResult!]!` | `metadata/api/selection.rs:4229` |
| `search` | absent | **resolves** (hidden from `__schema`) | `SearchResultConnection!` | `metadata/builders.rs:96` |
| `abortFileUpload` | absent | absent | `Boolean!` | `query/entry/graphql.rs:3833` |

Counts: reference 162 query / 299 mutation roots on the metadata plane, 116 / 418 on the core plane; port
119 / 421 on its core plane. "Absent" in the `/graphql` column means execution-time absence
(`Cannot query field "x" on type "Mutation"`), which is stronger than a `__schema` omission.

So four rows are not port-only roots: the port declares them **twice** (core and metadata) and the
reference declares them once (metadata only). The differ's anchor lands in `metadata/**` because it is
chosen by grepping the return-type name, not by finding the registration — which is why a core-plane
duplicate is reported as a metadata-plane extra.

`capture-root-existence.py` pairs the four on the reference metadata plane with the port's own metadata
plane by the message each answers for an argument-less call, e.g.

```
Field "completeFileUpload" argument "fileId" of type "String!" is required, but it was not provided.
```

byte-identical on both sides. The port's `/metadata` refuses `__schema`
(`metadata/api/selection.rs:12697`, the single `introspection` row), so this is the only way to pair
metadata roots; see §4.

## 2. `search` is an instrument false positive

`capture-search-ambiguity.py`, `capture-search-signature.py` → `legs-search-ambiguity.txt`,
`legs-search-signature.txt`. The reference's core plane omits `search` from its `__schema` query fields
(the 116 count) yet resolves it live:

- `searchInput: String!` and `limit: Int!` are required — the port's own coercion errors match,
- `after: "x"` answers `Invalid cursor: x`,
- `includedObjectNameSingulars` and `filter` execute,
- the connection has `edges.node → SearchRecord` and `pageInfo → SearchResultPageInfo`, and **no** `nodes` field.

An `op-extra` row derived from that dump cannot be read as absence. The same hiding is why the port's own
metadata roots are invisible to the instrument, already flagged twice in `rust/UI_PARITY.md`.

## 3. `abortFileUpload` is the one justified port-only extension

`legs-root-existence.txt`: `/metadata` answers

```
Cannot query field "abortFileUpload" on type "Mutation". Did you mean "createFileUpload" or "completeFileUpload"?
```

and `/graphql` refuses it too; no root on either reference plane contains the fragment `abort` (nor
`search`). It is registered at `query/entry/graphql.rs:3833`, which is the core lane's file.

## 4. What closing each row costs, by file

Four rows close when the port's **core** registration is dropped and the caller moves to the metadata
transport in the same commit:

- `front-core/src/file_upload.rs:246/:258/:265` sends the upload trio on `Endpoint::Core`, pinned at
  `:647/:663/:674`; `Endpoint::path()` maps `Metadata → /metadata` at `front-core/src/client.rs:18`.
- `front-app/src/record_merge.rs:250` sends `recordPermissions` on the core plane; the root is declared at
  `metadata/api/selection.rs:4229`.
- `currentWorkspace` has **zero** frontend callers on this tip.
- The registrations themselves are in `query/entry/graphql.rs` (the core lane's file).

One arg-type divergence rides along: the reference declares `createFileUpload(fileFolder: FileFolder!)` as
an **enum**, the port's metadata plane already emits the enum
(`metadata/api/selection.rs:6265/:7333/:9684`), and the port's core plane declares it as `String!`
(`query/entry/graphql.rs:5302`).

`search` closes by deleting the false positive from the instrument's core-roots side (or by pairing it
through the executor rather than `__schema`). `abortFileUpload` closes with this directory as its evidence.

## 6. The upload trio is a permission-flag gate on the reference, a stub on our plane

`capture-record-permissions-raw.py`-style raw bodies for the upload roots are in `legs-file-upload-raw.txt`
(reference `/metadata`, port `/metadata`, port `/graphql`, reference `/graphql`). The reference refuses
**both** `completeFileUpload` with an unresolvable fileId **and** `createFileUpload` with a valid
`FileFolder` member, identically, at 212 bytes:

```
{"errors":[{"message":"Entity performing the request does not have permission","extensions":{"userFriendlyMessage":"User does not have permission.","subCode":"PERMISSION_DENIED","code":"FORBIDDEN"}}],"data":null}
```

Our metadata plane fabricates the DTO instead: 95 bytes `{"data":{"completeFileUpload":{"id":null,"path":null,"size":null,"createdAt":null,"url":null}}}`
and 98 bytes for `createFileUpload`. The reference's `/graphql` refuses the roots outright (175-177 bytes,
`Cannot query field "completeFileUpload" on type "Mutation".`), which is the row itself.

The refusal is not identity noise. The reference resolver is
`/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server/src/engine/core-modules/file/file-upload/resolvers/file-upload.resolver.ts`:

- `@MetadataResolver()` at `:29` - metadata plane, which is why `/graphql` has no such field.
- `completeFileUpload` guard at `:76-90`: `requiredPermissionFlags: [PermissionFlagType.UPLOAD_FILE]`.
- `createFileUpload` guards at `:35-50`: `requiredPermissionFlags: []` plus `CreateFileUploadPermissionGuard`.
  That guard (`guards/create-file-upload-permission.guard.ts`) denies `AppTarball` when a scoped calling
  application is present, returns early for a `PENDING_CREATION`/`ONGOING_CREATION` workspace, and otherwise
  accepts `CORE_PICTURE_UPLOAD_PERMISSION_FLAGS` for `fileFolder: CorePicture` and
  `[PermissionFlagType.UPLOAD_FILE]` for every other folder - then throws
  `buildPermissionFlagDeniedException()`, the 212-byte frame above.

The port already has every piece of this outside `query/entry/graphql.rs`: `ai/errors.rs:105
permission_flag_denied()` produces the same FORBIDDEN/PERMISSION_DENIED frame (asserted at
`metadata/api/service.rs:9169` and `ai/errors.rs:411`), and `permissions/settings.rs:25
has_permission_flag(role, key)` answers the flag for a role. The metadata plane already reads the flags
from SQL (`metadata/api/roles.rs:312`, `core."rolePermissionFlag"`), and `UPLOAD_FILE` is tabled in its own
enum (`metadata/api/selection.rs:8621`). So the gate is reachable from my files; the stub arm
(`metadata/api/handlers.rs:268`) is what has to stop answering these three roots.

Open, and not mine: the port's core plane declares `createFileUpload(fileFolder: String!)`, so the frontend
sends the wire value `"files-field"` (`front-core/src/file_upload.rs:251`), while the reference declares the
`FileFolder!` enum whose member is `FilesField`. A `createFileUpload(fileFolder: FilesField)` leg against
the port's core plane fails coercion (`Argument "fileFolder" got invalid value "FilesField"`,
`legs-file-upload-raw.txt`), so any caller move to `/metadata` also changes that argument's wire form.
`query/entry/graphql.rs:3991/:3996` is the core lane's half of that decision.

## 7. `recordPermissions` is a real resolver on the reference and a `[]` stub on our plane

`capture-record-permissions-nesting.py` → `legs-record-permissions-nesting.txt`,
`capture-record-permissions-raw.py` → `legs-record-permissions-raw.txt`,
`capture-record-permissions-contract.py` → `legs-record-permissions-contract.txt`,
`capture-record-permissions-shape.py` → `legs-record-permissions-typerefs.txt` and
`legs-record-permissions-leaf-selection.txt`.

The reference's resolver is
`twenty-2610/packages/twenty-server/src/engine/permissions/record-permissions/record-permissions.resolver.ts`:
`@MetadataResolver()` at `:23`, `MAX_PERMISSION_TARGETS = 100` at `:21`, `[]` for an empty list at `:64`,
grouping through a `Map<string, Set<string>>` at `:70-78`, an unknown object mapping to
`DENIED_RECORD_PERMISSIONS` (`constants/denied-record-permissions.constant.ts`, all four booleans false),
and the per-record values coming from `record-permissions-read.service.ts:111-142` - `canRead` from the
`read` grant, `canUpdate`/`canDelete`/`canSoftDelete` each additionally requiring the `read` grant.

Measured on both sides with random, unresolvable UUIDs:

| leg | reference `/metadata` | port `/metadata` | port `/graphql` |
| --- | --- | --- | --- |
| `targets: []` | `{"data":{"recordPermissions":[]}}` 33 B | same 33 B | same 33 B |
| one unknown target | 1 row, `permissions` 4 booleans false, 232 B | `[]`, 33 B | 232 B, byte-identical to the reference |
| two unknown targets | 432 B | 33 B | 432 B |
| duplicate target sent twice | 232 B (the `Set` collapses it) | 33 B | - |
| 101 targets | `Too many permission targets` 148 B, http 200, `data:null` | 33 B | - |
| `targets: [{}]` | 400, two `required type "UUID!" was not provided` | 400, same two messages, no `http` extension | - |
| `objectMetadataId: "not-a-uuid"` | 400 `Invalid UUID: 'not-a-uuid'` with `extensions.value` | 33 B, no error | 200 `recordId must be a UUID` |

So the answer half already exists in this repo, on the wrong plane: `query/entry/graphql.rs:4017
record_permissions`, `:4144 denied_record_permissions`, `:4191 effective_record_permissions`, with the type
entries at `:5037/:5047/:5051`. It is a private function of the core lane's file, so the fold needs either
that function exposed to `metadata::api` or a deliberate decision to re-implement it there. Re-implementing
it would duplicate the row-level-rules and access-group paths that `findRecordsActions` walks, which is the
kind of divergence the ledger scores; this block records that rather than choosing for the batch.

The validation half is in `metadata/api/selection.rs` and landed with this directory: `RecordPermissionsDTO`
is now tabled in `TYPE_REGISTRY` with `RecordPermissionsResult.permissions` as its child, `OBJECT_FIELD_TYPES`
carries the `RecordPermissionsDTO!` reference, and `SCALAR_FIELD_TYPES` carries the two `UUID!` leaves plus the
four `Boolean!` leaves. Without those rows the plane emitted none of the four messages the reference does:

```
Field "permissions" of type "RecordPermissionsDTO!" must have a selection of subfields. Did you mean "permissions { ... }"?
Cannot query field "canRed" on type "RecordPermissionsDTO". Did you mean "canRead"?
Field "objectMetadataId" must not have a selection since type "UUID!" has no subfields.
Field "canRead" must not have a selection since type "Boolean!" has no subfields.
```

(the strings are quoted from `legs-record-permissions-leaf-selection.txt`; `Cannot query field "notAFlag" on
type "RecordPermissionsDTO".` - the same message without the suggestion - is in
`legs-record-permissions-nesting.txt`.)

What the rows still need before they can close: the resolver move, the 100-target cap, UUID coercion for
`RecordTargetInput`, and the `extensions.http.status` member that the reference puts on pre-execution
refusals and our plane does not. The `metadata/api/selection.rs` typing changes nothing about the answer, so
`recordPermissions` on `/metadata` remains a `[]` stub.


## 5. The `introspection` row is bigger than one row (captured 15:58Z, re-measured authenticated 2026-12-05)

`capture-schema-introspection.py` → `legs-schema-introspection-probe.txt`: the
reference's `/metadata` answers `__schema` to an authenticated caller with **730 types**
(378 OBJECT, 225 INPUT_OBJECT, 112 ENUM, 12 SCALAR, 3 UNION), `queryType: Query`, `mutationType: Mutation`,
`description: null`, and the five spec directives
(`include, skip, deprecated, specifiedBy, oneOf`).

`capture-schema-premise-once.py` → `legs-introspection-premise-corrected.txt` is the authenticated
two-sided capture of the row's premise, with the reference's row census printed before and after and
found unchanged. What the auth state decides:

| leg | reference | port |
| --- | --- | --- |
| `__schema` on `/metadata`, signed | 730 types, 200 | refused, 200, `GRAPHQL_VALIDATION_FAILED`, "GraphQL introspection has been disabled, but the requested query contained the field `__schema`." |
| `__schema` on `/metadata`, anonymous | refused with that same sentence | refused with that same sentence |
| `__type(name:"Workspace")` on `/metadata`, signed | 61 fields, 200 | **61 fields, 200** |
| `__schema` on `/graphql`, signed | 664 types | 680 types |
| `__schema` on `/graphql`, anonymous | `Authentication required` | `Authentication required` |

Two claims in the row's note are therefore wrong in opposite directions. The port does serve an
introspection result — `__type` on the metadata plane and `__schema` on the core plane — and the
reference's metadata plane refuses `__schema` for an anonymous caller, so the row is only decidable
with a token. The seam is already in the code for half of it: `selection.rs:12890
introspection_errors_signed` lets a signed caller through for `kind == Query && field.name == TYPE_FIELD`
only, which is exactly why `__type` answers and `__schema` does not. Widening that one condition to
`SCHEMA_FIELD` is the whole validation change; the answer half is `introspection_type_answer`.

`count-port-metadata-types.py` → `legs-port-metadata-type-census.txt` counts what the port's registries
could serve today: 604 names (247 OBJECT, 225 INPUT_OBJECT, 110 ENUM, 10 SCALAR, 3 UNION, 6 META, 3 ROOT).

The machinery to answer already exists — `introspection_type_answer` walks `TYPE_REGISTRY`, `INPUT_TYPES`,
`ENUM_VALUES`, `UNION_REGISTRY`, and `member_answer` emits `args` and `type` references — so serving
`__schema` is a wiring change. Its ledger cost is not: doing it alone turns 1 `introspection` row into
~131 object names plus 2 enums and 2 scalars the port never declared, the same shape as the core-plane
`type-missing` family that batch AK/AL closed with a table. This block records the number rather than
picking the batch order.

The row cannot be closed by product code alone: `api-surface-diff.py:4175-4181` emits it from an
unconditional `add()` with both sides written as literals, so no measured answer moves it. Either the
instrument gains a real metadata-introspection leg (compare the served type-name sets on one endpoint,
as the core-plane type-name leg does) or the row stays a permanent fixture of the table.


The refusal is pinned on purpose, not left implicit: `selection.rs:16523` asserts
`signed_type_answer("query T { __schema { queryType { name } } }") == [disabled("__schema"),
disabled("queryType")]`, and `a_signed_type_root_validates_without_the_disabled_refusal` pins the four
`__type` legs the live capture agrees with (an admitted root validates, `bogusZzz` is a
`Cannot query field` on `__Type`, a missing `name` is the required-argument message, a bare `__type` is the
subfields-and-argument pair). So the metadata-plane `__schema` answer is a deliberate divergence with a
pin that has to be flipped with it, not an oversight, and the flip suite must be re-anchored in the same
batch.

## 8. Two JSON writers on the reference, split by execution phase (captured 16:33Z)

The `error-envelope` pair is not scorable from a body comparison alone, because the reference answers
with a different writer depending on whether execution started. Read off our own capture
(`../metadata-parse-framing-2026-12-04/legs-decode-envelope-two-sided.txt:3-11`, nine invalid-body legs
against `/metadata`):

| leg | ref http | ref ct | ref body_bytes | ref etag |
| --- | --- | --- | --- | --- |
| empty-body | 400 | `application/json; charset=utf-8` | 195 | `-` |
| open-brace | 400 | `application/json; charset=utf-8` | 122 | `W/"7a-/N2fvW…"` |
| truncated-key | 400 | `application/json; charset=utf-8` | 114 | `W/"72-dIyHr…"` |
| binary-body | 400 | `application/json; charset=utf-8` | 126 | `W/"7e-ZEA5h…"` |
| unterminated-escape | 400 | `application/json; charset=utf-8` | 114 | `W/"72-b0uh4…"` |

The empty-body leg is the only one whose payload is GraphQL-shaped (`{"errors":[{…"POST body sent invalid
JSON."…"code":"BAD_REQUEST","originalError"…}]}`), and the only one with no etag. Every body that reached
the JSON parser answers with the framework's HTTP frame - `{"message":…,"error":"Bad Request","statusCode":400}`
- with a weak etag over its own length. The port emits the GraphQL-shaped frame on all nine legs (195 bytes
every time, `legs-decode-envelope-two-sided.txt:12-20`). So the divergence this family scores is *which
writer answered*, not which code is in `extensions`.

The coordinator's independent core-plane capture (`../core-transport-shape-2026-12-04/reference-core-writer-raw.txt`,
tracked on `main`) is the same split at the other boundary: the two pre-execution legs (`unknown-field`, both
planes) print `Content-Type: application/json; charset=utf-8` with a declared `content-length`, while the four
legs where execution started print bare `content-type: application/json` with `Transfer-Encoding: chunked` -
including `:26`/`:31`, which answer `http=200` with a payload holding only `errors`, and `:36`, which answers
200 with `data:{createPerson:null}` plus `errors`. A pin that compares one pre-execution leg against one
post-execution leg measures the phase, not the envelope, so each pin here names its phase in its own name.

The size wall is now two-sided and agrees at the byte: `run-size-wall-legs.sh` against `:3095`
(`legs-size-wall-two-sided.txt`, `CAPTURE_RC=0`) - both sides accept 1,048,577 / 2,097,152 / 2,097,153 /
24,000,000 / 25,000,000 with the same 31-byte `{"data":{"__typename":"Query"}}`, and both refuse 25,000,001
and 26,000,000 with `http=413`, 98 bytes, `REQUEST_ENTITY_TOO_LARGE`, no `allow`, same content type. The
port-side row census in that file reads `unparsable … Missing authentication token` because the capture
sends no token (the wall answers before auth, which is the leg being measured); the legs themselves are
`query{ __typename }` bodies, read-only by construction, and the reference census held at objects=38
records=11 before and after.
