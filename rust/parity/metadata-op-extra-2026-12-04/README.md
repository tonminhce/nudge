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

## 5. The `introspection` row is bigger than one row (captured 15:58Z)

`capture-schema-introspection.py` → `legs-schema-introspection-probe.txt`: the
reference's `/metadata` answers `__schema` to an authenticated caller with **730 types**
(378 OBJECT, 225 INPUT_OBJECT, 112 ENUM, 12 SCALAR, 3 UNION), `queryType: Query`, `mutationType: Mutation`,
`description: null`, and the five spec directives
(`include, skip, deprecated, specifiedBy, oneOf`).

`count-port-metadata-types.py` → `legs-port-metadata-type-census.txt` counts what the port's registries
could serve today: 604 names (247 OBJECT, 225 INPUT_OBJECT, 110 ENUM, 10 SCALAR, 3 UNION, 6 META, 3 ROOT).

The machinery to answer already exists — `introspection_type_answer` walks `TYPE_REGISTRY`, `INPUT_TYPES`,
`ENUM_VALUES`, `UNION_REGISTRY`, and `member_answer` emits `args` and `type` references — so serving
`__schema` is a wiring change. Its ledger cost is not: doing it alone turns 1 `introspection` row into
~131 object names plus 2 enums and 2 scalars the port never declared, the same shape as the core-plane
`type-missing` family that batch AK/AL closed with a table. This block records the number rather than
picking the batch order.
