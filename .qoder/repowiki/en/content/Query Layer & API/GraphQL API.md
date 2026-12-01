# GraphQL API

<cite>
**Referenced Files in This Document**
- [graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [schema.rs](file://rust/crates/server/src/query/entry/schema.rs)
- [rest_parser.rs](file://rust/crates/server/src/query/entry/rest_parser.rs)
- [query_builder.rs](file://rust/crates/front-core/src/query_builder.rs)
- [record_aggregates.rs](file://rust/crates/front-app/src/record_aggregates.rs)
- [selection.rs](file://rust/crates/server/src/metadata/api/selection.rs)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Route and Request Protocol](#route-and-request-protocol)
3. [Authentication](#authentication)
4. [Server-Side Validation for Metadata Roots](#server-side-validation-for-metadata-roots)
5. [Dynamic Schema Generation](#dynamic-schema-generation)
6. [Operation Classification](#operation-classification)
7. [Query Operations](#query-operations)
8. [Mutation Operations](#mutation-operations)
9. [Nested Relation Selection and Field Projections](#nested-relation-selection-and-field-projections)
10. [Special Behavior for Schemaless Objects](#special-behavior-for-schemaless-objects)
11. [Error Responses](#error-responses)
12. [Performance Considerations](#performance-considerations)
13. [Concrete Operation Examples](#concrete-operation-examples)
14. [Troubleshooting Guide](#troubleshooting-guide)
15. [Conclusion](#conclusion)

## Introduction

Nudge exposes a dynamic GraphQL endpoint over HTTP. Unlike a statically defined schema, the workspace query and mutation fields are generated at runtime from the metadata that users create through Nudge's metadata engine: objects, fields, relations, filters, indices, views, and related workspace metadata.

The HTTP layer accepts both JSON GraphQL payloads and plain `application/graphql` requests. It parses a subset of GraphQL syntax, resolves authentication and workspace identity, builds a runner-aware schema from the database model and permissions, dispatches to workspace resolvers or core resolvers, and projects the final result into the requested response fields.

Workspace data operations use connection-style pagination for lists, record objects for single entries, search results for full-text search, snapshot-backed optimistic mutations for write operations with before/after change tracking, and an explicit aggregate-only query shape used by client components such as the record grid when it needs totals without fetching all records.

Some metadata roots under `/graphql` now receive stronger server-side validation against a hand-written selection schema and argument specification before they reach their handlers. Unknown subfields, unknown or missing arguments, and invalid enum literals return an HTTP 200 response containing `GRAPHQL_VALIDATION_FAILED`, whereas variable-coercion failures return HTTP 400 `BAD_USER_INPUT`. The metadata root whitelist includes `currentUserSessions`, which supports an exposed field set on its `UserSession` type and rejects hidden fields such as `tokenHash`.

## Route and Request Protocol

### HTTP Route

The GraphQL route is mounted under `/graphql`:

```text
POST   /graphql
GET    /graphql
```

All errors return status code `200`, which is a common convention for server-driven GraphiQL and debugging tools; error details are carried inside the `errors` array of the JSON body rather than through non-200 HTTP status codes. The new server-side validation layer breaks this pattern for variable-coercion problems, which intentionally return HTTP 400 so that network-layer tooling can detect them without parsing the document.

### Request Formats

The GraphQL entry point supports two request formats.

| Format | Method | Body / Parameters | Description |
|---|---|---|---|
| JSON payload | POST | `{"query": "...", "variables": {...}}` | Standard GraphQL multipart-compatible payload |
| Plain query string | GET | `?query=...&operationName=...&variables="..."` | URL-based query execution |
| Raw GraphQL text | POST | Content-Type `application/graphql` | A plain GraphQL query without a JSON wrapper |

The parsed JSON input structure is:

| Field | Type | Required | Default | Meaning |
|---|---|---|---|---|
| `query` | `string \| null` | Optional | `null` | The GraphQL document |
| `operationName` | `string \| null` | Optional | `null` | Selects a named operation when the document contains multiple operations |
| `variables` | `object \| null` | Optional | `null` | Typed or arbitrary variables consumed by the document parser and resolver argument handling |
| `extensions` | `object \| null` | Optional | `null` | Accepted but not used by this endpoint |

The GET request uses an equivalent parameter set, where `variables` must be passed as a JSON-encoded string because it is a URL query value.

### Response Wrapper

Every successful call returns a top-level JSON object containing a `data` field. The response key is normally the root field name unless an alias is provided.

| Case | JSON shape |
|---|---|
| Successful query | `{"data": {"<field>": <value>"}` |
| Successful query with alias | `{"data": {"<alias>": <value>"}` |
| Error without a projectable root key | `{"errors": [...]}` |
| Error on a projectable root field | `{"data": {"<field>": null}, "errors": [...]}` |

### Operation Parsing Rules

The built-in parser supports:

- Query, mutation, and subscription keywords.
- Named operations and anonymous queries.
- Fragments and spread selections.
- Field arguments.
- Object selection sets.
- Fragment spreads.

However, subscriptions are listed as supported by the parser but are dispatched only as query-type or core/workspace operations by the executor. Clients should treat subscription-like documents carefully: only workspace resolvers explicitly classified as queries will succeed there.

Common parsing/validation responses include:

| Client mistake | Error behavior |
|---|---|
| Missing query string | Parse/validation failure requiring a query |
| No executable operation found | Validation failure requiring an operation |
| Multiple operations without `operationName` | Validation failure requiring the operation name |
| Unknown named operation | Validation failure naming the unknown operation |
| Operation has more than one root field | Validation failure indicating multiple root fields |

**Section sources**
- [graphql.rs:85-97](file://rust/crates/server/src/query/entry/graphql.rs#L85-L97)
- [graphql.rs:99-101](file://rust/crates/server/src/query/entry/graphql.rs#L99-L101)
- [graphql.rs:158-241](file://rust/crates/server/src/query/entry/graphql.rs#L158-L241)
- [graphql.rs:302-416](file://rust/crates/server/src/query/entry/graphql.rs#L302-L416)

## Authentication

### Required Identity Information

Every GraphQL request goes through the authentication middleware before reaching the GraphQL handler. The handler requires at minimum an authenticated context with a workspace identifier:

1. Auth extraction fails → unauthenticated/error response.
2. MCP agent context is rejected → forbidden with sub-code `INVALID_AUTH_CONTEXT`.
3. Workspace ID cannot be resolved → forbidden with sub-code `WORKSPACE_NOT_DEFINED`.

This means clients must send credentials accepted by Nudge's authentication system (session cookie or other configured mechanism). There is no separate per-endpoint token required simply by virtue of calling `/graphql`.

### Core Fields vs Workspace Fields

A single request may **not** mix workspace data roots such as object queries and the core identity roots such as `currentUser`. Mixing them produces an error with sub-code `CORE_WORKSPACE_MIX`, instructing the client to split the request into separate calls.

```mermaid
flowchart TD
    Start(["GraphQL Request"]) --> ExtractAuth["Extract authentication context"]
    ExtractAuth --> AuthOk{"Auth successful?"}
    AuthOk -->|No| ErrorAuth["Return unauthenticated error"]
    AuthOk --> CheckAgent{"Is MCP agent token?"}
    CheckAgent -->|Yes| ForbiddenMCP["Forbidden: invalid auth context"]
    CheckAgent -->|No| CheckWorkspace{"Workspace ID available?"}
    CheckWorkspace -->|No| ForbiddenMissingWorkspace["Forbidden: workspace not defined"]
    CheckWorkspace -->|Yes| BuildSchema["Load workspace metadata and build schema"]
    BuildSchema --> Classify["Classify selected root fields"]
    Classify --> CoreOnly["Core roots only"]
    Classify --> WorkspaceOnly["Workspace roots only"]
    Classify --> Mixed["Mixed core and workspace roots"]
    Mixed --> ErrorMix["Reject with CORE_WORKSPACE_MIX"]
    CoreOnly --> ExecuteCore["Execute core operation"]
    WorkspaceOnly --> ExecuteWorkspace["Execute workspace operation"]
```

**Diagram sources**
- [graphql.rs:158-172](file://rust/crates/server/src/query/entry/graphql.rs#L158-L172)
- [graphql.rs:222-301](file://rust/crates/server/src/query/entry/graphql.rs#L222-L301)

**Section sources**
- [graphql.rs:158-172](file://rust/crates/server/src/query/entry/graphql.rs#L158-172)
- [graphql.rs:417-459](file://rust/crates/server/src/query/entry/graphql.rs#L417-L459)

## Server-Side Validation for Metadata Roots

Before a metadata root reaches its executor, Nudge validates the requested operation against a small hand-written registry of allowed root names, arguments, and nested fields. This validation runs after parsing but early enough to avoid building expensive per-workspace workspace metadata unless the operation is actually going to execute.

The validation registry holds ten metadata roots:

| Root field | Output type | Arguments |
|---|---|---|
| `objects` | `ObjectConnection` | `paging` (`CursorPaging!`), `filter` (`ObjectFilter!`) |
| `getPageLayouts` | `PageLayout` | `objectMetadataId` (`String`), `pageLayoutType` (`PageLayoutType`) |
| `findManyApplications` | `Application` | None |
| `myConnectedAccounts` | `ConnectedAccountPublicDTO` | None |
| `frontComponents` | `FrontComponent` | None |
| `findManyLogicFunctions` | `LogicFunction` | None |
| `navigationMenuItems` | `NavigationMenuItem` | None |
| `minimalMetadata` | `MinimalMetadata` | None |
| `checkUserExists` | `CheckUserExist` | `email` (`String!`), `captchaToken` (`String`) |
| `currentUserSessions` | `UserSession` | None |

The special root `trackAnalytics` is also validated even though it is not part of the base `ROOT_FIELDS` table; validation applies to any field name equal to `trackAnalytics` in addition to the known registry keys.

For each selected metadata root, validation checks three layers:

1. **Root whitelisting** — the selected field must be listed as a validated root or exactly match `trackAnalytics`.
2. **Argument spec** — the root's `ArgSet` defines required and optional arguments, including whether each value comes from a literal or a variable.
3. **Nested selection** — the selected child fields must exist in a static `TYPE_REGISTRY` mapping rooted at the root field's output type. Enum values are checked against declared enum definitions.

Unknown metadata root fields are treated the same way as unknown GraphQL field names. So are unknown arguments and missing required arguments. Invalid enum literals are likewise reported as hard validation errors when written directly in the query text.

Variable coercion failures are different. If an argument expects a string but receives another scalar type, or if an enum variable supplies a value outside its declared enum list, the validation marks a coerce flag and reports `BAD_USER_INPUT` instead of `GRAPHQL_VALIDATION_FAILED`.

The resulting HTTP response code follows the coerce flag:

| Situation | HTTP status | Error category |
|---|---|---|
| Unknown metadata root field | 200 | `GRAPHQL_VALIDATION_FAILED` |
| Unknown metadata root argument | 200 | `GRAPHQL_VALIDATION_FAILED` |
| Missing required metadata root argument | 200 | `GRAPHQL_VALIDATION_FAILED` |
| Unknown nested subfield on a validated root | 200 | `GRAPHQL_VALIDATION_FAILED` |
| Invalid literal enum argument | 200 | `GRAPHQL_VALIDATION_FAILED` |
| Variable does not coerce to the expected type | 400 | `BAD_USER_INPUT` |
| Variable supplies an invalid enum literal | 400 | `BAD_USER_INPUT` |

This design keeps metadata inspection useful for tooling while still preventing accidental exposure of sensitive session details such as `tokenHash`. The `currentUserSessions` type exposes `id`, `isCurrent`, `authProvider`, and `lastActiveAt`, but rejecting hidden fields ensures that introspection of its nested fields alone does not become an indirect authorization bypass.

```mermaid
flowchart TD
    SelectedField["Selected root field"] --> Validated{"Whitelisted metadata root?"}
    Validated -->|No| RejectedMeta["HTTP 200: GRAPHQL_VALIDATION_FAILED"]
    Validated -->|Yes| Args["Validate arguments against ArgSpec"]
    Args --> MissingArg{"Required argument missing?"}
    MissingArg -->|Yes| RejectedArgs["HTTP 200: GRAPHQL_VALIDATION_FAILED"]
    MissingArg -->|No| EnumVar{"Invalid enum variable?"}
    EnumVar -->|Yes| CoerceInput["HTTP 400: BAD_USER_INPUT"]
    EnumVar -->|No| Subfields["Validate nested selection against TYPE_REGISTRY"]
    Subfields --> BadSubfield{"Unknown subfield?"}
    BadSubfield -->|Yes| RejectedFields["HTTP 200: GRAPHQL_VALIDATION_FAILED"]
    BadSubfield -->|No| Success["Operation proceeds to executor"]
```

**Diagram sources**
- [selection.rs:511-L556](file://rust/crates/server/src/metadata/api/selection.rs#L511-L556)
- [selection.rs:745-L785](file://rust/crates/server/src/metadata/api/selection.rs#L745-L785)
- [selection.rs:904-L922](file://rust/crates/server/src/metadata/api/selection.rs#L904-L922)

**Section sources**
- [selection.rs:511-L556](file://rust/crates/server/src/metadata/api/selection.rs#L511-L556)
- [selection.rs:680-L785](file://rust/crates/server/src/metadata/api/selection.rs#L680-L785)
- [selection.rs:904-L922](file://rust/crates/server/src/metadata/api/selection.rs#L904-L922)

## Dynamic Schema Generation

### Source of the Schema

The GraphQL schema is not hardcoded as a static SDL file per workspace. Instead, the server:

1. Loads flat workspace maps from the current workspace.
2. Builds a `WorkspaceSchema` from object metadata, field metadata, index metadata, and user permissions.
3. Generates runtime resolver names from each object's singular and plural names.
4. Produces an introspection-friendly SDL for tooling when needed.

### Resolver Name Conventions

Each workspace object generates these root resolvers:

| Object metadata | Generated resolver name | Handler | Notes |
|---|---|---|---|
| Plural name, camel-cased | `<plural>` | Find many | List connection |
| Singular name, camel-cased | `<singular>` | Find one | Single record |
| Plural name with duplicate criteria | `<singularDuplicates>` | Find duplicates | Extra root when configured |
| `create<Singular>` | Create one | Create one |
| `create<Plural>` | Create many | Create many |
| `update<Singular>` | Update one | Update one |
| `delete<Singular>` | Delete one | Soft delete |
| `destroy<Singular>` | Destroy one | Permanent deletion |
| `restore<Singular>` | Restore one | Restore a soft-deleted record |
| `<plural>GroupBy` | Group by | Group-by runner | Executed through a dedicated path |
| `merge<Plural>` | Merge many | Merge records with conflict resolution |

### Generated SDL Surface

The schema generator includes:

- Scalars: `DateTime`, `JSON`, `RawJson`, `UUID`.
- Enum `FilterIs` with values `NULL` and `NOT_NULL`.
- UUID filter and date/time filter inputs.
- Record lifecycle filters such as `createdAt`, `updatedAt`, and `deletedAt`.
- Per-object types, edges, and connections.
- Global `search` query.
- Per-object read, write, delete, destroy, restore, and merge endpoints.
- Page info for list pagination.

**Section sources**
- [schema.rs:11-97](file://rust/crates/server/src/query/entry/schema.rs#L11-L97)
- [schema.rs:98-142](file://rust/crates/server/src/query/entry/schema.rs#L98-L142)
- [schema.rs:200-508](file://rust/crates/server/src/query/entry/schema.rs#L200-L508)

## Operation Classification

At dispatch time, the GraphQL handler classifies each selected root field into one of three categories:

| Classification | Root fields included | Execution path |
|---|---|---|
| Introspection | `__schema`, `__type`, and `__typename` | Returns schema/type metadata |
| Workspace | `search`, object roots, object-specific query roots | Executes data access against the target workspace |
| Core | `currentUser`, `currentWorkspace`, `workspaceMember`, and other platform-level fields | Executes core service handlers |

If a single request mixes workspace and core fields, the handler rejects it with `CORE_WORKSPACE_MIX`.

```mermaid
flowchart TD
    Selected["Selected root field"] --> IsIntrospection{"Is introspection field?"}
    IsIntrospection -->|Yes| ReturnIntrospection["Return __schema or __type metadata"]
    IsIntrospection -->|No| IsWorkspace{"Is search or object resolver?"}
    IsWorkspace -->|Yes| WorkspacePath["Workspace execution"]
    IsWorkspace -->|No| CorePath["Core execution"]
```

**Diagram sources**
- [schema.rs:469-508](file://rust/crates/server/src/query/entry/schema.rs#L469-L508)
- [graphql.rs:222-301](file://rust/crates/server/src/query/entry/graphql.rs#L222-L301)

**Section sources**
- [schema.rs:469-508](file://rust/crates/server/src/query/entry/schema.rs#L469-L508)
- [graphql.rs:222-301](file://rust/crates/server/src/query/entry/graphql.rs#L222-L301)

## Query Operations

### Common Pagination and Ordering

List roots accept connection-style parameters:

| Argument | Type | Purpose |
|---|---|---|
| `first` | Integer | Cursor-forward page size |
| `last` | Integer | Cursor-backward page size |
| `offset` | Integer | Offset-based pagination |
| `before` | String | Cursor-based backward cursor |
| `after` | String | Cursor-based forward cursor |
| `filter` | JSON | Object-filter input |
| `orderBy` | JSON array | Ordering configuration |

When neither `first` nor `last` is provided, the runner applies a default page size.

### find_one

Root: `<singular>(filter: JSON!)`

Behavior:

- Requires a non-null filter.
- Enforces object-filter validation.
- Applies row-level security and record channel visibility.
- Excludes deleted records unless explicitly requested by the caller.
- Orders by internal ID ascending and limits to two rows so that returning more than one match becomes an error.
- Supports nested relation loading.

Response:

- A single record object if exactly one match exists.
- A not-found GraphQL error if no match exists.
- An invalid-query error if more than one match exists.

### find_many

Root: `<plural>(...)`

Behavior:

- Reads `filter` and `orderBy`.
- Accepts legacy pagination arguments `first`, `last`, `after`, `before`, and `offset`.
- Applies a default page size when neither `first` nor `last` is provided.
- Compiles filter, ordering, cursors, and offsets.
- Builds projected column sets from the requested node fields plus necessary IDs and composite field names.
- Resolves nested relations based on nested object selection.
- Wraps results in a connection containing `edges`, `pageInfo`, and optionally `totalCount`.

Client note:

The Nudge frontend no longer relies on `totalCount` from the find_many response for the record grid. Instead, it composes two operations:

1. `FindMany<ObjectPlural>` fetches the visible page of records using the variables `$filter`, `$orderBy`, `$lastCursor`, `$limit`, and `$offset`.
2. `Aggregate<ObjectPlural>` independently evaluates the same filter and reads `totalCount`.

This separation reduces the cost of counting large filtered datasets when the grid only needs to show a page of records.

Wire and variable conventions observed in the front-end query builder:

| Variable | Meaning |
|---|---|
| `$filter` | Structured filter passed to the selected object's filter type |
| `$orderBy` | Ordering configuration for the list |
| `$lastCursor` | Forward pagination cursor mapped to the GraphQL `after` argument |
| `$limit` | Page-size limit mapped to the GraphQL `first` argument |
| `$offset` | Offset position sent to the GraphQL `offset` argument |

The generated query sends `filter: $filter`, `orderBy: $orderBy`, `first: $limit`, `after: $lastCursor`, and `offset: $offset`. Every generated `find_many` query always includes a value for `$filter`, using an empty object when the caller provides no filter.

Request variables:

| Variable | Default shape | Usage |
|---|---|---|
| `$filter` | `{}` when absent | Always sent, even for an empty filter |
| `$orderBy` | `[]` when absent | Sort order |
| `$lastCursor` | `null` when absent | Forward pagination cursor |
| `$limit` | `DEFAULT_PAGE_SIZE`, currently 60 | Number of records |
| `$offset` | `null` when absent | Offset pagination |

Connection output:

- Each edge contains `node`, `cursor`, `_index`, and `__typename` before client projection.
- Page info contains `startCursor`, `endCursor`, `hasNextPage`, and `hasPreviousPage`.
- `totalCount` is available when requested, although clients should treat it as a separate concern and not assume it carries the global dataset size across complex paginated workflows.

**Section sources**
- [graphql.rs:738-741](file://rust/crates/server/src/query/entry/graphql.rs#L738-L741)
- [graphql.rs:1079-L1165](file://rust/crates/server/src/query/entry/graphql.rs#L1079-L1165)
- [query_builder.rs:25-27](file://rust/crates/front-core/src/query_builder.rs#L25-L27)
- [query_builder.rs:29-56](file://rust/crates/front-core/src/query_builder.rs#L29-L56)
- [query_builder.rs:60-119](file://rust/crates/front-core/src/query_builder.rs#L60-L119)
- [query_builder.rs:121-146](file://rust/crates/front-core/src/query_builder.rs#L121-L146)

### aggregate

Aggregate support exists in the runner architecture and is exposed as a focused client-side query shape.

The record-grid-facing aggregate document:

- Names the operation `Aggregate<ObjectPlural>`.
- Sends the `$filter` variable.
- Requests only `totalCount` from `<plural>(filter: $filter) { totalCount }`.

This is intentionally distinct from group-by aggregation. It is used by client logic such as the record aggregates module when the UI needs the size of the matching result set without materializing records.

Aggregate request variables:

| Variable | Default shape | Usage |
|---|---|---|
| `$filter` | `{}` when absent | Filter applied to the aggregate count |

Aggregate response expectation:

| Field | Meaning |
|---|---|
| `totalCount` | Matching record count determined by the aggregate query |

**Section sources**
- [graphql.rs:1073-L1077](file://rust/crates/server/src/query/entry/graphql.rs#L1073-L1077)
- [graphql.rs:1103-L1113](file://rust/crates/server/src/query/entry/graphql.rs#L1103-L1113)
- [graphql.rs:1156-L1164](file://rust/crates/server/src/query/entry/graphql.rs#L1156-L1164)
- [query_builder.rs:121-L146](file://rust/crates/front-core/src/query_builder.rs#L121-L146)
- [record_aggregates.rs:1-L70](file://rust/crates/front-app/src/record_aggregates.rs#L1-L70)

### group_by

Root: `<plural>GroupBy(...)`

The workspace resolver recognizes the `GroupBy` method but explicitly returns a user-input error indicating that group-by is executed by a separate group-by runner endpoint. Clients should use the documented group-by service when they require aggregated grouping rather than attempting to call this GraphQL root directly.

### search

Root: `search(searchInput: String!, limit: Int!, after: String?, includedObjectNameSingulars: [String!], filter: ObjectRecordRecordInput, excludedObjectNameSingulars: [String!])`

Parameters:

| Parameter | Type | Required | Constraint |
|---|---|---|---|
| `searchInput` | String | Yes | Full-text search query |
| `limit` | Integer | Yes | Must be greater than zero and no more than 100 |
| `after` | String | Optional | Cursor for next-page search results |
| `includedObjectNameSingulars` | String list | Optional | Limit search to named objects |
| `filter` | `ObjectRecordRecordInput` | Optional | Structured record filter |
| `excludedObjectNameSingulars` | String list | Optional | Exclude named objects from search |

Additional behavior:

- Locale is derived from the user's workspace setting or from the `x-locale` header.
- Application catalogs are loaded in the resolved locale.
- Search results are wrapped in `SearchResultConnection`.
- Image URLs in search results are signed through the file URL signer.

**Section sources**
- [graphql.rs:590-L665](file://rust/crates/server/src/query/entry/graphql.rs#L590-L665)
- [graphql.rs:1502-L1531](file://rust/crates/server/src/query/entry/graphql.rs#L1502-L1531)
- [graphql.rs:1616-L1705](file://rust/crates/server/src/query/entry/graphql.rs#L1616-L1705)
- [graphql.rs:1860-L1900](file://rust/crates/server/src/query/entry/graphql.rs#L1860-L1900)

## Mutation Operations

### Overview

For each workspace object, the schema generates:

| Mutation | Input pattern | Behavior |
|---|---|---|
| `create<Singular>` | `data: JSON`, optional `upsert: Boolean` | Create one record |
| `create<Plural>` | `data: [JSON!]!`, optional `upsert: Boolean` | Create many records, preserve creation order |
| `update<Singular>` | `data: JSON`, optional `id`, optional `upsert` | Update one record |
| `delete<Singular>` | `data: JSON`, optional `id`, optional `upsert` | Soft-delete one record |
| `destroy<Singular>` | `data: JSON`, optional `id`, optional `upsert` | Permanently remove one record |
| `restore<Singular>` | `data: JSON`, optional `id`, optional `upsert` | Restore a soft-deleted record |
| `merge<Plural>` | `ids`, `conflictPriorityIndex`, `dryRun` | Resolve duplicate/conflicting records |

### Create One

Root: `create<Singular>(data, upsert)`

Inputs:

| Field | Type | Requirement |
|---|---|---|
| `data` | Object | Required |
| `upsert` | Boolean | Optional, defaults to false |

Validation and execution:

1. Validate record data against the workspace object schema.
2. If `upsert` is true, perform upsert semantics.
3. Persist the created or upserted record.
4. Publish a `created` event through the event stream.
5. Reload and project the record using the requested selection.

### Update One

Root: `update<Singular>(data, id, upsert)`

Handler path:

1. Resolve `id`.
2. If present, validate update data against the object schema.
3. Run the mutation with snapshots.
4. Publish an `updated` event when before/after properties are available.
5. Reload and project the record.

Snapshots capture both the `before` state and, for updates, the `after` state.

### Delete One

Root: `delete<Singular>(data, id, upsert)`

Behavior:

- Identifies the record by the supplied filter.
- Runs a soft-delete mutation.
- Captures before and after snapshots.
- Publishes a `deleted` event.
- Returns the refreshed record projection.

### Destroy One

Root: `destroy<Singular>(data, id, upsert)`

Behavior:

1. Load the existing record before deletion.
2. Perform permanent deletion.
3. Return the pre-destruction record projection.

This allows callers who need the last known state to retain ownership of their local copy while the server permanently removes the row.

### Restore One

Root: `restore<Singular>(data, id, upsert)`

Behavior:

- Runs a filtered restore mutation.
- Publishes a `restored` event.
- Projects and returns the restored record.

### Snapshot-Based Optimistic Mutations

The mutation layer supports snapshot-based execution. The important distinction is:

- `run_mutation` returns updated rows.
- `run_mutation_with_snapshots` captures before/after states.
- `run_mutation_in_transaction` executes inside an existing transaction, optionally capturing snapshots.

Snapshot flow:

```mermaid
sequenceDiagram
    participant Client as "GraphQL Client"
    participant Handler as "GraphQL Endpoint"
    participant Runner as "Mutation Runner"
    participant DB as "PostgreSQL"

    Client->>Handler: UPDATE_ONE or DELETE_ONE with id and data
    Handler->>Runner: run_mutation_one_with_snapshot(...)
    Runner->>DB: Begin transaction if necessary
    Runner->>DB: Lock candidate rows and determine affected IDs
    Runner->>DB: Read stored columns for before snapshot
    Runner->>DB: Apply update/delete/restore SQL
    Runner-->>Handler: MutationSnapshot { before, after }
    Handler->>Handler: Project requested record fields
    Handler-->>Client: Success response with projected record
```

**Diagram sources**
- [graphql.rs:1533-L1570](file://rust/crates/server/src/query/entry/graphql.rs#L1533-L1570)

### Conflict Resolution in Merges

The merge operation is explicit about conflict handling through its `conflictPriorityIndex` argument:

- `ids` identifies all records involved.
- `conflictPriorityIndex` selects the winning record among candidates.
- `dryRun` allows validating merge logic without mutating the database.

Errors associated with merge conflicts are mapped to user-visible error codes such as `ARGS_CONFLICT` and `UPSERT_MULTIPLE_MATCHING_RECORDS_CONFLICT`. This lets clients show friendly messages like “multiple matching records” rather than exposing raw database or runner internals.

**Section sources**
- [graphql.rs:748-L781](file://rust/crates/server/src/query/entry/graphql.rs#L748-L781)
- [graphql.rs:1533-L1606](file://rust/crates/server/src/query/entry/graphql.rs#L1533-L1606)
- [graphql.rs:1616-L1668](file://rust/crates/server/src/query/entry/graphql.rs#L1616-L1668)

## Nested Relation Selection and Field Projections

### Relation Types

Relation fields are generated differently depending on their semantic direction:

| Relation type | GraphQL representation |
|---|---|
| Many-to-one target relation | Returns the target object |
| One-to-many target relation | Returns an array of target connections |
| Morph relation | Returns `JSON` |

### Nested Selection Extraction

The `nested_relations` function reads nested object selections in the request and converts them into `NestedRelationSelection` objects used by the runners.

Extraction rules:

- Only fields identified as `Relation` or `MorphRelation` are treated as nested relations.
- Nested object selection names become selected field names for the related model.
- Control fields such as `edges`, `node`, `totalCount`, and `pageInfo` are ignored when computing nested projections.
- An implicit `id` is always included when nested field names are present.
- Pagination hints such as `first` may be attached to nested relation selections.

### Projection Pipeline

After runners return raw results, the GraphQL endpoint projects them back into the graph requested by the client:

1. Top-level response uses the root field name or alias.
2. Connection projections map arrays to edges plus page info.
3. Node projections descend into nested objects.
4. Arrays with nested selections receive special handling for connection-like structures or specialized relation fields.
5. Unknown or unsupported nested arrays fall back to a null-shaped object per selected field.
6. `__typename` is injected for root records, edges, and connections.

```mermaid
flowchart TD
    Result["Runner result"] --> SelectRoot["Resolve root response key"]
    SelectRoot --> IsConnection{"Is connection selection?"}
    IsConnection -->|Yes| MapEdges["Map items to edges with cursor and _index"]
    MapEdges --> PageInfo["Build PageInfo"]
    IsConnection -->|No| ProjectRecord["Project record fields"]
    ProjectRecord --> DescendNode["Descend into node selection"]
    DescendNode --> NestedArray{"Is nested array selection?"}
    NestedArray -->|Connection-like| ProjectAsConnection["Project as connection"]
    NestedArray -->|Special relation| ProjectSpecial["Project per-special-array"]
    NestedArray -->|Unknown| NullProjection["Return null-projected object"]
    PageInfo --> Final["Final projected JSON"]
    ProjectAsConnection --> Final
    ProjectSpecial --> Final
    NullProjection --> Final
```

**Diagram sources**
- [graphql.rs:1240-L1397](file://rust/crates/server/src/query/entry/graphql.rs#L1240-L1397)
- [graphql.rs:1700-L1769](file://rust/crates/server/src/query/entry/graphql.rs#L1700-L1769)

**Section sources**
- [schema.rs:227-L309](file://rust/crates/server/src/query/entry/schema.rs#L227-L309)
- [graphql.rs:1240-L1397](file://rust/crates/server/src/query/entry/graphql.rs#L1240-L1397)
- [graphql.rs:1700-L1769](file://rust/crates/server/src/query/entry/graphql.rs#L1700-L1769)

## Special Behavior for Schemaless Objects

Some workspace objects are handled through schemaless read paths rather than the normal metadata-backed column projection pipeline. In those cases, the handler derives selected columns from the requested fields instead of consulting workspace metadata.

Two helper functions implement this behavior:

| Function | Path | Behavior |
|---|---|---|
| `root_record_fields` | Metadata-backed find_many | Filters `__typename` and `totalCount`, scans workspace metadata, expands composite subfields, and guarantees an implicit `id`. |
| `root_record_fields_schemaless` | Schemaless find_one/update/create/list/read-many paths | Filters `__typename` and `totalCount`, takes selected names directly, and also guarantees an implicit `id`. |

### Why `totalCount` Is Excluded

`totalCount` is a connection-level control field. It represents the size of the matching result set, not a stored column in a schemaless record. When selecting only `totalCount`, the schemaless path strips it out and adds only the implicit `id`. The surrounding connection construction then supplies a `totalCount` property through the runner's aggregate or connection logic rather than treating it as a missing column.

Without this exclusion, selecting `totalCount` on a schemaless object would attempt to project `totalCount` as a record field, trigger an `UNKNOWN_COLUMN` runner error, and cause the connection fallback behavior to fail. The fix ensures:

- A query requesting only `totalCount` from `<plural>(filter: ...)` is valid.
- The server does not pass `totalCount` as a schemaless record column.
- The connection path can still compute and return the aggregate total.
- Clients asking only for totals do not accidentally drive the full-row projection or metadata lookup that ordinary record fields would need.

### Affected Paths

The schemaless projection function is used by:

| Operation | Role of `root_record_fields_schemaless` |
|---|---|---|
| Multi-record mutations including create and update | Derives safe selected columns without consulting metadata. |
| Schemaless `find_one` | Requests the minimal columns needed to fulfill the requested selection. |
| Deleted-or-restored record listing paths | Avoids treating connection controls as stored columns. |

In contrast, the metadata-aware `find_many` path already skipped `totalCount` when building selected columns through `root_record_fields`, then separately detected whether the outer connection selection contained `totalCount` before calling the runner.

```mermaid
flowchart TD
    Request["Client selects totalCount"] --> Kind{"Metadata-backed or schemaless?"}
    Kind -->|Metadata-backed| MetaFields["root_record_fields skips totalCount"]
    Kind -->|Schemaless| SlessFields["root_record_fields_schemaless filters out totalCount"]
    MetaFields => RunnerMeta["runner receives filtered column names"]
    SlessFields => RunnerSless["runner receives filtered column names"]
    MetaFields => ConnMeta["Connection constructs totalCount"]
    RunnerMeta => RunnerDataMeta["Runner returns result set"]
    RunnerSless => RunnerDataSless["Runner returns result set"]
    RunnerDataMeta => ConnBoth["Connection path supplies totalCount"]
    RunnerDataSless => ConnBoth
    ConnBoth => Response["Response includes edges and totalCount"]
```

**Diagram sources**
- [graphql.rs:2592-L2607](file://rust/crates/server/src/query/entry/graphql.rs#L2592-L2607)
- [graphql.rs:2658-L2670](file://rust/crates/server/src/query/entry/graphql.rs#L2658-L2670)
- [graphql.rs:2700-L2708](file://rust/crates/server/src/query/entry/graphql.rs#L2700-L2708)
- [graphql.rs:2805-L2813](file://rust/crates/server/src/query/entry/graphql.rs#L2805-L2813)
- [graphql.rs:2960-L3020](file://rust/crates/server/src/query/entry/graphql.rs#L2960-L3020)

**Section sources**
- [graphql.rs:2592-L2607](file://rust/crates/server/src/query/entry/graphql.rs#L2592-L2607)
- [graphql.rs:2658-L2670](file://rust/crates/server/src/query/entry/graphql.rs#L2658-L2670)
- [graphql.rs:2700-L2708](file://rust/crates/server/src/query/entry/graphql.rs#L2700-L2708)
- [graphql.rs:2805-L2813](file://rust/crates/server/src/query/entry/graphql.rs#L2805-L2813)
- [graphql.rs:2960-L3020](file://rust/crates/server/src/query/entry/graphql.rs#L2960-L3020)

## Error Responses

### GraphQL Error Structure

All errors go through `GraphQlError` and share a consistent shape:

| Field | Meaning |
|---|---|
| `message` | Human-readable or machine-diagnostic message |
| `extensions.code` | High-level error category |
| `extensions.subCode` | Specific error code |
| Other extensions | Domain-specific details such as `userFriendlyMessage` |

### Common Error Categories

| Category | When it occurs |
|---|---|
| `GRAPHQL_VALIDATION_FAILED` | Missing or malformed GraphQL input |
| `GRAPHQL_PARSE_FAILED` | Query syntax could not be parsed |
| `BAD_USER_INPUT` | Invalid arguments, missing required fields, type mismatch, or variable-coercion failure |
| `NOT_FOUND` | Record not found |
| `FORBIDDEN` | Insufficient permissions or invalid operation kind |
| `CONFLICT` | Merge/upsert conflicts |
| `UNAUTHENTICATED` | Missing or rejected authentication |

### Important Sub-Codes

| Sub-code | Meaning |
|---|---|
| `UNAUTHENTICATED` | No valid authentication |
| `USER_NOT_FOUND` | Referenced user could not be found |
| `WORKSPACE_NOT_FOUND` | Workspace lookup failed |
| `INVALID_AUTH_CONTEXT` | Token not accepted by this endpoint |
| `WORKSPACE_NOT_DEFINED` | Authentication context lacks workspace identity |
| `CORE_WORKSPACE_MIX` | Query mixed core and workspace roots |
| `RECORD_NOT_FOUND` | Target record does not exist or was deleted |
| `RECORD_DOES_NOT_SATISFY_RLS` | Row-level security blocked access |
| `PERMISSION_DENIED` | User lacks permission to modify data |
| `RECORD_NOT_EDITABLE` | Record cannot be edited |
| `TOO_COMPLEX_QUERY` | Query complexity exceeded the configured limit |
| `UNKNOWN_OBJECT` | Target object is not known by the runner |
| `UNKNOWN_COLUMN` | Selected column is not understood by the runner |

### HTTP Status Behavior

Most GraphQL errors on `/graphql` return HTTP 200, because server-driven development tools expect diagnostic information inside the response rather than as transport-level failures. Newer server-side metadata validation retains that convention for hard schema violations, but deliberately returns HTTP 400 when the failure originates from variable coercion. That exception makes HTTP-layer monitoring simpler for clients and load balancers that must distinguish malformed variables from structural GraphQL mistakes.

| Failure origin | HTTP status | Error category |
|---|---|---|
| Parse or operation-name mistake | 200 | `GRAPHQL_VALIDATION_FAILED` |
| Unknown metadata root, argument, or subfield | 200 | `GRAPHQL_VALIDATION_FAILED` |
| Invalid enum literal in the query text | 200 | `GRAPHQL_VALIDATION_FAILED` |
| Non-string variable for a string argument | 400 | `BAD_USER_INPUT` |
| Enum variable value outside declared literals | 400 | `BAD_USER_INPUT` |
| Authentication or permission problem | 200 | `UNAUTHENTICATED` or `FORBIDDEN` |
| Runner-not-found and similar domain error | 200 | Relevant category such as `NOT_FOUND` |

### Error Handling Flow

```mermaid
flowchart TD
    Origin["Runner or validation error"] --> MapCategory["Map runner code to GraphQL error"]
    MapCategory --> NotFound{"Record not found?"}
    NotFound -->|Yes| FriendlyNotFound["Return not found with friendly extension"]
    NotFound -->|No| RLS{"RLS violation?"}
    RLS -->|Yes| FriendlyRLS["Return user input with security constraint message"]
    RLS -->|No| Permission{"Permission denied?"}
    Permission -->|Yes| FriendlyForbidden["Return forbidden with friendly message"]
    Permission -->|No| KnownUserError{"Known user-input error code?"}
    KnownUserError -->|Yes| FriendlyUserError["Return user input with subCode and friendly message"]
    KnownUserError -->|No| Internal["Return internal error with subCode"]
```

**Diagram sources**
- [graphql.rs:302-L416](file://rust/crates/server/src/query/entry/graphql.rs#L302-L416)

**Section sources**
- [graphql.rs:302-L416](file://rust/crates/server/src/query/entry/graphql.rs#L302-L416)
- [graphql.rs:417-L570](file://rust/crates/server/src/query/entry/graphql.rs#L417-L570)
- [selection.rs:745-L785](file://rust/crates/server/src/metadata/api/selection.rs#L745-L785)

## Performance Considerations

### Request Body Size

The HTTP body reader enforces `MAX_BODY_BYTES`, which equals 1 MiB. Requests exceeding this limit fail as validation errors.

### List Paging

List roots apply a default page size when neither `first` nor `last` is provided. Clients should prefer explicit paging rather than requesting very large result sets.

The standard page size used by the generated frontend query builder is 60 records per page. The generated variable mapping is:

| Variable | GraphQL argument |
|---|---|
| `$limit` | `first` |
| `$lastCursor` | `after` |
| `$offset` | `offset` |

### Separate Count Queries

When a record grid needs its total count, it should avoid asking every list page to carry the same expensive global count. Instead, it should evaluate the same filter through `Aggregate<ObjectPlural>` to read `totalCount`, then execute `FindMany<ObjectPlural>` for the visible records.

### Search Limits

The search resolver enforces a maximum limit of 100 items. Larger values produce a validation error.

### Query Complexity

The runner reports `TOO_COMPLEX_QUERY` as a user-input style error when the query exceeds complexity thresholds. The GraphQL entry handler maps this condition to a user-facing error with a friendly message, making it appropriate for client-side retry or truncation strategies.

### Safe Defaults

Good practices for performance:

- Always provide `first` or `last` for list queries.
- Use `after` or `before` cursors for reliable cursor pagination.
- Select only needed fields and avoid deep unrelated nested selections.
- Split mixed core/workspace queries.
- Avoid selecting `totalCount` from list pages unless necessary.
- Use offset pagination only when truly necessary; cursor-based navigation scales better for large datasets.
- Evaluate `totalCount` separately through an aggregate query when calculating grid-wide totals.
- For merge-heavy workflows, use `dryRun` first to detect conflicts.
- Respect search limits and use `includedObjectNameSingulars` or `excludedObjectNameSingulars` to narrow scopes.
- Treat variable-coercion failures as client configuration problems worth fixing quickly, because they surface as HTTP 400 and therefore skip the shared 200 GraphQL convention.

**Section sources**
- [graphql.rs:83-L86](file://rust/crates/server/src/query/entry/graphql.rs#L83-L86)
- [graphql.rs:1079-L1101](file://rust/crates/server/src/query/entry/graphql.rs#L1079-L1101)
- [graphql.rs:376-L416](file://rust/crates/server/src/query/entry/graphql.rs#L376-L416)
- [query_builder.rs:25-L27](file://rust/crates/front-core/src/query_builder.rs#L25-L27)
- [query_builder.rs:60-L119](file://rust/crates/front-core/src/query_builder.rs#L60-L119)
- [query_builder.rs:121-L146](file://rust/crates/front-core/src/query_builder.rs#L121-L146)

## Concrete Operation Examples

### Example 1: Find One Record

**Request idea**

```text
query GetPerson {
  person(filter: { id: { eq: "<uuid>" } }) {
    id
    email
    fullName {
      first
      last
    }
  }
}
```

**Expected response structure**

```json
{
  "data": {
    "person": {
      "id": "<uuid>",
      "email": "...",
      "fullName": { "first": "...", "last": "..." }
    }
  }
}
```

**Error patterns**

| Condition | Response indication |
|---|---|
| Missing filter | User input error |
| Zero matches | Not found error |
| Multiple matches | Invalid query error |

### Example 2: Find Many Records With the Frontend Variables

This example follows the Nudge frontend query builder: every `$filter` value is present, and pagination variables map directly to the GraphQL arguments.

**Variables**

```json
{
  "filter": {},
  "orderBy": [],
  "lastCursor": null,
  "limit": 60,
  "offset": null
}
```

**Document**

```text
query FindManyPeople(
  $filter: PersonFilterInput,
  $orderBy: [PersonOrderByInput],
  $lastCursor: String,
  $limit: Int,
  $offset: Int
) {
  people(
    filter: $filter
    orderBy: $orderBy
    first: $limit
    after: $lastCursor
    offset: $offset
  ) {
    edges {
      node {
        id
        email
      }
      cursor
    }
    pageInfo {
      hasNextPage
      hasPreviousPage
      startCursor
      endCursor
    }
  }
}
```

The server translates those arguments into cursor-forward pagination (`first`), optional forward cursor (`after`), and optional offset pagination (`offset`). When only `$offset` is advanced without `first`, the runner treats it through its supported `offset` path.

### Example 3: Aggregate Total Count Independently

Use this when the record grid needs its matching count but does not need the records themselves.

**Variables**

```json
{
  "filter": {}
}
```

**Document**

```text
query AggregatePeople($filter: PersonFilterInput) {
  people(filter: $filter) {
    totalCount
  }
}
```

### Example 4: Schemaless Object With Only totalCount

On schemaless workspace objects, selecting only `totalCount` is valid because the handler strips it from the schemaless record column set and leaves connection-level total computation to the runner/connection path.

**Request idea**

```text
query PeopleTotalCount {
  people(filter: { isActive: { eq: true } }) {
    totalCount
  }
}
```

**Expected response shape**

```json
{
  "data": {
    "people": {
      "totalCount": 0
    }
  }
}
```

This avoids triggering an `UNKNOWN_COLUMN` error by not projecting `totalCount` as if it were a stored column on a schemaless record.

### Example 5: Create One Record

**Request idea**

```text
mutation CreateDeal {
  createDeal(data: {
    title: "<deal-title>"
  }) {
    id
    title
  }
}
```

On success, the handler publishes a `created` event and returns the newly persisted record according to the selection.

### Example 6: Optimistic Update With Snapshot Backing

The update mutation itself does not necessarily return the old and new states directly in the immediate GraphQL response shape shown by the handler. It instead:

1. Captures snapshots during mutation execution.
2. Publishes `before`/`after` information into the event stream.
3. Returns the current persisted record projection.

Clients needing full before/after diffs should rely on events or design the client-side cache accordingly.

### Example 7: Complex Nested Query

**Request idea**

```text
query PersonWithCompanies {
  person(filter: { id: { eq: "<uuid>" } }) {
    id
    email
    companies(first: 10) {
      edges {
        node {
          id
          name
        }
        cursor
      }
      pageInfo {
        hasNextPage
      }
    }
  }
}
```

This requests a single record and eagerly loads a paginated one-to-many relation.

### Example 8: Merge Many Records

**Request idea**

```text
mutation MergePeople {
  mergePeople(ids: ["<id1>", "<id2>", "<id3>"], conflictPriorityIndex: 0, dryRun: true) {
    id
    fullName {
      first
      last
    }
  }
}
```

Use `dryRun: true` to validate conflict resolution without persisting changes.

### Example 9: Validated Metadata Root With Allowed Session Fields

The `currentUserSessions` root is protected by selection validation and permits only its documented session fields.

**Valid request idea**

```text
query CurrentUserSessions {
  currentUserSessions {
    id
    isCurrent
    authProvider
    lastActiveAt
  }
}
```

**Rejected request idea**

```text
query CurrentUserSessionsSecret {
  currentUserSessions {
    tokenHash
  }
}
```

The second form returns HTTP 200 with `GRAPHQL_VALIDATION_FAILED`, because `tokenHash` is not in the `UserSession` selection registry. The test suite verifies both the allowed-field acceptance and the rejection of `tokenHash`, ensuring that public sessions remain inspectable while secrets stay closed.

**Section sources**
- [graphql.rs:748-L781](file://rust/crates/server/src/query/entry/graphql.rs#L748-L781)
- [graphql.rs:1502-L1531](file://rust/crates/server/src/query/entry/graphql.rs#L1502-L1531)
- [graphql.rs:1616-L1668](file://rust/crates/server/src/query/entry/graphql.rs#L1616-L1668)
- [selection.rs:521-L556](file://rust/crates/server/src/metadata/api/selection.rs#L521-L556)
- [selection.rs:914-L922](file://rust/crates/server/src/metadata/api/selection.rs#L914-L922)

## Troubleshooting Guide

### Problem: Request Is Rejected With Core And Workspace Mix

**Cause:** The request contains both workspace roots and core roots.

**Fix:** Split the request into two GraphQL calls. Put workspace object queries in one call and core identity queries such as `currentUser` in another.

### Problem: Operation Kind Does Not Match Resolver

**Cause:** A mutation keyword was used for a query resolver, or vice versa.

**Fix:** Use `query` for `search`, `<plural>`, `<singular>`, and `<singularDuplicates>`. Use `mutation` for create, update, delete, destroy, restore, and merge roots.

### Problem: Search Limit Too Large

**Cause:** `limit` exceeds 100.

**Fix:** Reduce the limit to 100 or fewer and paginate further if needed.

### Problem: Record Not Found

**Cause:** The filter resolved no row.

**Fix:** Verify the filter, especially `id` equality. Soft-deleted records are not returned by default.

### Problem: Permissions Denied Or Record Not Editable

**Cause:** Row-level security, object permissions, or record editability constraints prevent the operation.

**Fix:** Confirm the authenticated user or application has sufficient permissions. Review workspace and object permissions if applicable.

### Problem: Unknown Object Or Unknown Column

**Cause:** The request references an object or field not understood by the runner schema.

**Fix:** Ensure the workspace metadata defines the object and field and that the GraphQL request matches the generated schema.

### Problem: totalCount Triggers UNKNOWN_COLUMN on a Schemaless Object

**Cause:** Before the schemaless projection fix, `totalCount` was passed as a record column when reading a schemaless object. Because it is not a stored column, the runner treated it as `UNKNOWN_COLUMN`.

**Fix:** Select only `totalCount` through the connection path on `<plural>(filter: ...)`. The server now filters it out of schemaless record columns, so the connection and runner-supplied total computation remain valid.

### Problem: Too Complex Query

**Cause:** The query exceeded the runner's complexity budget.

**Fix:** Narrow selections, reduce deeply nested relations, reduce list sizes, and avoid unnecessary counts.

### Problem: Record Grid Shows No Total Despite Finding Results

**Cause:** The frontend now reads totals from a separate `Aggregate` query rather than expecting every find_many page to carry a stable global count.

**Fix:** If writing custom consumer code, ensure the total-count source matches the active records and filter. Do not assume `totalCount` from one pagination page represents the whole dataset when different pages use different cursors. Prefer an aggregate call whose filter mirrors the actual grid filter used for the page.

### Problem: Metadata Root Returns GRAPHQL_VALIDATION_FAILED

**Cause:** The selected metadata root is not in the validation whitelist, an argument is missing or unknown, or a nested field is not part of the hand-written selection registry.

**Fix:** Confirm the exact root name, add only declared arguments, and restrict nested selections to fields documented for that root's output type. For metadata inspection tooling, review the registry rather than assuming every server-side metadata root is introspectable.

### Problem: Variable Coercion Returns HTTP 400

**Cause:** A variable supplied a value that could not be coerced into its declared argument type, such as a number instead of a string or an enum literal not recognized at variable-binding time.

**Fix:** Pass a properly typed variable. Unlike literal enum mistakes, variable-coercion problems map to HTTP 400 `BAD_USER_INPUT` so that network and observability layers can detect them without reading the JSON body.

### Problem: currentUserSessions Rejects Fields Expected to Be Public

**Cause:** The requested nested field is not declared for `UserSession`. The validator explicitly accepts `id`, `isCurrent`, `authProvider`, and `lastActiveAt`, and rejects hidden fields such as `tokenHash`.

**Fix:** Remove secret-looking session fields from client selections and handle session discovery through the exposed metadata-root interface instead.

**Section sources**
- [graphql.rs:243-L301](file://rust/crates/server/src/query/entry/graphql.rs#L243-L301)
- [graphql.rs:590-L665](file://rust/crates/server/src/query/entry/graphql.rs#L590-L665)
- [graphql.rs:1079-L1165](file://rust/crates/server/src/query/entry/graphql.rs#L1079-L1165)
- [graphql.rs:2960-L3020](file://rust/crates/server/src/query/entry/graphql.rs#L2960-L3020)
- [query_builder.rs:60-L146](file://rust/crates/front-core/src/query_builder.rs#L60-L146)
- [selection.rs:745-L785](file://rust/crates/server/src/metadata/api/selection.rs#L745-L785)
- [selection.rs:904-L922](file://rust/crates/server/src/metadata/api/selection.rs#L904-L922)

## Conclusion

Nudge's GraphQL endpoint combines a simple HTTP surface with a fully dynamic runtime schema. Developers do not hardcode object fields into the server; instead, they define workspace metadata, and the server translates those definitions into workspace root resolvers, typed record models, and relational connection outputs.

Key implementation patterns include:

- Workspace-only or core-only query classification.
- Metadata-driven resolver naming via object singular/plural conventions.
- Permission-aware runner schema construction.
- Connection-based list pagination with default page sizing.
- Nested relation resolution driven by nested object selections.
- Snapshot-backed write operations with event publishing.
- Explicit merge-conflict handling through priority indexes.
- Consistent error responses with sub-codes and user-friendly extensions.
- A modern client-side convention for `find_many` operations using `$filter`, `$orderBy`, `$lastCursor`, `$limit`, and `$offset`.
- Separating total-count evaluation from list pages through `Aggregate<ObjectPlural>`.
- Treating `totalCount` as a connection control, not a schemaless record column, to avoid `UNKNOWN_COLUMN` errors on schemaless objects.
- Hand-written server-side validation for metadata roots, distinguishing unknown fields and arguments from mutable variable-coercion problems.
- Protected metadata root fields such as `currentUserSessions`, where the selection registry accepts session metadata but denies secret identifiers.

For production use, clients should favor explicit cursor pagination, precise field selection, safe search limits, separate calls for core and workspace queries, independent aggregate calls for dataset totals, connection-oriented usage of `totalCount`, and careful adherence to the metadata root selection registry. This aligns with the server's routing, schema generation, runner behavior, schemaless projection rules, authentication checks, variable-coercion status mapping, and the frontend's current wire expectations.