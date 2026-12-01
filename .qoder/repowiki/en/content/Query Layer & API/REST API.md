# REST API

<cite>
**Referenced Files in This Document**
- [rest.rs](file://rust/crates/server/src/query/entry/rest.rs)
- [rest_parser.rs](file://rust/crates/server/src/query/entry/rest_parser.rs)
- [schema.rs](file://rust/crates/server/src/query/entry/schema.rs)
- [mod.rs](file://rust/crates/server/src/routes/mod.rs)
- [group_by.rs](file://rust/crates/server/src/query/runner/group_by.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [aggregate.rs](file://rust/crates/server/src/query/runner/aggregate.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Troubleshooting Guide](#troubleshooting-guide)
9. [Conclusion](#conclusion)
10. [Appendices](#appendices)

## Introduction
This document defines Nudge’s public REST API for records. All client calls use a single prefix: `/rest/{path}`. Requests are routed through an unified endpoint that reads the HTTP method and URL path to determine the operation:

| HTTP method | Meaning | Typical usage |
|---|---|---|
| GET | Read operations | List, find one, group by, pagination |
| POST | Mutations | Create one or many, batch create, duplicates |
| PATCH / PUT | Update mutation | Update one, update many, restore, merge |
| DELETE | Destruction | Bulk delete or destroy soft-deletable records |

The router attaches under the `/rest` namespace at application startup. Clients should construct URLs such as `/rest/companies`, `/rest/companies/<uuid>`, `/rest/companies/groupBy`, or `/rest/batch/companies`.

**Section sources**
- [mod.rs:12-31](file://rust/crates/server/src/routes/mod.rs#L12-L31)
- [rest.rs:78-93](file://rust/crates/server/src/query/entry/rest.rs#L78-L93)

## Project Structure
The REST subsystem is implemented primarily in Rust server code:

- **Route registration**: The server creates a nested `/rest` route using Axum. Other routes include health checks, authentication, GraphQL, metadata, file uploads, and frontend assets.
- **Request handler**: `rest_endpoint` parses credentials, workspace identity, request body, path segments, and query parameters. It then dispatches to business logic.
- **Routing dispatcher**: `dispatch_rest` interprets the object, identifier, action segment (`groupBy`, `duplicates`, `merge`, `restore`, `batch`), HTTP method, and payload.
- **Parser utilities**: `rest_parser.rs` converts raw HTTP parameters into structured values for filters, ordering, fields, cursors, depth limits, grouping, and aggregates.
- **Runners**: The handler delegates data access to internal runners such as `find_one`, `find_many`, `create_one`, `merge_many`, `group_by`, and `aggregate`.

```mermaid
graph TB
    Client["Client"] --> Router["Axum Route /rest"]
    Router --> Handler["rest_endpoint"]
    Handler --> Dispatcher["dispatch_rest"]
    Dispatcher --> FindMany["find_many runner"]
    Dispatcher --> FindOne["find_one runner"]
    Dispatcher --> CreateOne["create_one runner"]
    Dispatcher --> MergeMany["merge_many runner"]
    Dispatcher --> GroupBy["group_by runner"]
    Dispatcher --> Aggregate["aggregate runner"]
    Handler --> Parser["rest_parser utilities"]
```

**Diagram sources**
- [mod.rs:12-31](file://rust/crates/server/src/routes/mod.rs#L12-L31)
- [rest.rs:78-121](file://rust/crates/server/src/query/entry/rest.rs#L78-L121)
- [rest.rs:256-374](file://rust/crates/server/src/query/entry/rest.rs#L256-L374)
- [find_many.rs:71-140](file://rust/crates/server/src/query/runner/find_many.rs#L71-L140)
- [aggregate.rs:97-108](file://rust/crates/server/src/query/runner/aggregate.rs#L97-L108)

**Section sources**
- [mod.rs:12-31](file://rust/crates/server/src/routes/mod.rs#L12-L31)
- [rest.rs:78-93](file://rust/crates/server/src/query/entry/rest.rs#L78-L93)

## Core Components
### Unified Entry Point
- **URL pattern**: `/rest/{*path}` uses a wildcard path capture.
- **HTTP methods handled**: `GET`, `POST`, `PATCH`, `PUT`, `DELETE`. Any other method returns method-not-allowed.
- **Authentication context**: Required. Unauthenticated, invalid, or MCP-only contexts return authorization errors.
- **Workspace resolution**: The request must identify a workspace; missing workspace context causes an unauthorized error.
- **Body size limit**: Non-GET/PATCH/PUT/DELETE bodies are ignored. Request bodies for mutations are limited to 1 MiB before parsing JSON.

### REST Error Model
All failures from this layer produce a consistent JSON structure:

```json
{
  "statusCode": 400,
  "error": "BadRequestException",
  "messages": ["Human-readable message"]
}
```

A small number of errors also include a `code` field when configured. Built-in constructors provide standard status mappings:

| Error constructor | Status | Error name | Code | When used |
|---|---:|---|---|---|
| `RestError::bad_request(message)` | 400 | BadRequestException | BAD_REQUEST | Client validation failure |
| `RestError::invalid_limit(...)` | 400 | BadRequestException | INVALID_LIMIT_QUERY_PARAM | Invalid or out-of-range `limit` |
| `RestError::invalid_depth(...)` | 400 | BadRequestException | INVALID_DEPTH_QUERY_PARAM | Invalid `depth` |
| `RestError::invalid_fields(...)` | 400 | BadRequestException | INVALID_FIELDS_QUERY_PARAM | Empty or malformed `fields` |
| `RestError::invalid_filter(...)` | 400 | BadRequestException | INVALID_FILTER_QUERY_PARAM | Malformed filter expression |
| `RestError::invalid_order_by(...)` | 400 | BadRequestException | INVALID_ORDER_BY_QUERY_PARAM | Unsupported order field or direction |
| `RestError::invalid_group_by(...)` | 400 | BadRequestException | INVALID_GROUP_BY_QUERY_PARAM | Malformed group-by definition |
| `RestError::invalid_aggregates(...)` | 400 | BadRequestException | INVALID_AGGREGATE_FIELDS_QUERY_PARAM | Malformed aggregate parameter |
| `RestError::invalid_cursor(...)` | 400 | BadRequestException | INVALID_CURSOR | Malformed or conflicting cursor |
| `RestError::record_not_found()` | 404 | NotFoundException | RECORD_NOT_FOUND | Single record not found |
| `RestError::method_not_allowed()` | 405 | MethodNotAllowedException | METHOD_NOT_ALLOWED | Unsupported HTTP method or action |
| `RestError::internal(message)` | 500 | InternalServerErrorException | INTERNAL_SERVER_ERROR | Unexpected backend failure |

The response payload always contains `statusCode`, `error`, and `messages`; the optional `code` appears on explicitly coded errors.

**Section sources**
- [rest.rs:96-199](file://rust/crates/server/src/query/entry/rest.rs#L96-L199)
- [rest.rs:201-243](file://rust/crates/server/src/query/entry/rest.rs#L201-L243)
- [rest.rs:244-255](file://rust/crates/server/src/query/entry/rest.rs#L244-L255)

## Architecture Overview
The request lifecycle has five major phases:

1. **Routing**: The server mounts the REST entry under `/rest`.
2. **Context setup**: Authentication, workspace loading, schema loading, and permission computation occur.
3. **Parsing**: Path parts become object and id/action segments. Query parameters become structured query arguments. JSON bodies are validated as objects.
4. **Dispatch**: The dispatcher selects list, get, create, update, delete, group-by, batch, duplicates, merge, or restore behavior.
5. **Response shaping**: Results are formatted with standardized wrapper keys and normalized relation columns.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Router as "Axum Router"
    participant Handler as "rest_endpoint"
    participant Dispatcher as "dispatch_rest"
    participant Runner as "Query Runner"

    Client->>Router: "GET /rest/{object}[/{id}|/{action}]"
    Router->>Handler: "Path + Query + Body"
    Handler->>Handler: "Validate auth and workspace"
    Handler->>Handler: "Load schema and permissions"
    Handler->>Dispatcher: "Method, path_parts, parameters, body"
    Dispatcher->>Runner: "find_one / find_many / create / update / delete"
    Runner-->>Dispatcher: "Records or mutation result"
    Dispatcher-->>Handler: "Normalized response"
    Handler-->>Client: "JSON with data, totalCount, pageInfo"
```

**Diagram sources**
- [mod.rs:12-31](file://rust/crates/server/src/routes/mod.rs#L12-L31)
- [rest.rs:78-121](file://rust/crates/server/src/query/entry/rest.rs#L78-L121)
- [rest.rs:201-374](file://rust/crates/server/src/query/entry/rest.rs#L201-L374)

## Detailed Component Analysis

### URL Patterns and Object Resolution

#### Standard Objects
Use the plural lowercase object name from the workspace schema:

| Operation | URL pattern | HTTP method | Description |
|---|---|---|---|
| List records | `/rest/{object}` | GET | Returns multiple records |
| Find one record | `/rest/{object}/{uuid}` | GET | Returns a single record or 404 |
| Create one record | `/rest/{object}` | POST | Creates one record |
| Update one record | `/rest/{object}/{uuid}` | PATCH / PUT | Updates a single record by ID |
| Delete or destroy records | `/rest/{object}` | DELETE | Requires a filter |
| Group by | `/rest/{object}/groupBy` | GET | Returns grouped rows |
| Duplicates | `/rest/{object}/duplicates` | POST | Finds duplicate relationships |
| Merge | `/rest/{object}/merge` | PATCH | Merges multiple records |
| Batch create | `/rest/batch/{object}` | POST | Creates many records |
| Restore | `/rest/{object}/{uuid}/restore` or `/rest/{object}/restore` | PATCH | Restores soft-deleted records |

Reserved actions are checked after extracting the first path part as the object and the second path part as an action or identifier. Unknown paths, unsupported action/method combinations, or extra path segments return a bad-request or method-not-allowed error.

#### Custom Objects
Custom objects exposed by the workspace are accessed with the same pattern, using their configured object names. If an object name is not recognized, the handler returns a bad-request error indicating that the object was not found.

#### Path Rules
- The path cannot be empty.
- A plain object listing allows only zero or one additional segment.
- An ID path allows exactly two segments: object and UUID.
- Actions such as `groupBy`, `duplicates`, `merge`, and `restore` may follow a fixed rule set.

```mermaid
flowchart TD
    Start(["REST request"]) --> SplitPath["Split /rest/{path} into segments"]
    SplitPath --> HasObject{"Has at least one segment?"}
    HasObject -->|No| MissingObject["Bad request: object required"]
    HasObject -->|Yes| CheckBatch{"Is first segment 'batch'?"}
    CheckBatch -->|Yes| BatchRoute["POST /rest/batch/{object}"]
    CheckBatch -->|No| ResolveObject["Resolve {object}"]
    ResolveObject --> ValidObject{"Object known?"}
    ValidObject -->|No| UnknownObject["Bad request: object not found"]
    ValidObject -->|Yes| CheckAction{"Has second segment?"}
    CheckAction -->|No| ListOrCreateDelete["List GET / Create POST / Update PATCH/PUT / Delete DELETE"]
    CheckAction -->|Yes| ActionRoute{"Known action or UUID?"}
    ActionRoute -->|groupBy GET| GroupBy["Group-by aggregation"]
    ActionRoute -->|duplicates POST| Duplicates["Find duplicates"]
    ActionRoute -->|merge PATCH| Merge["Merge records"]
    ActionRoute -->|restore PATCH| Restore["Restore records"]
    ActionRoute -->|UUID| SingleRecord["GET / PATCH / PUT single record"]
    ActionRoute -->|Unknown| InvalidPath["Bad request or method not allowed"]
```

**Diagram sources**
- [rest.rs:256-374](file://rust/crates/server/src/query/entry/rest.rs#L256-L374)

**Section sources**
- [rest.rs:256-374](file://rust/crates/server/src/query/entry/rest.rs#L256-L374)

### Query Parameter Conventions

| Parameter | Type | Supported values | Behavior |
|---|---|---|---|
| `filter` | String | Filter DSL | Parses to internal filter structure |
| `order_by` | String | Comma-separated entries or JSON (for group-by sorting) | Supports direct fields and nested composite sorting |
| `fields` | String | Comma-separated field names | Projects returned fields; `id` is always retained |
| `depth` | String | `0` or `1` | Limits nested relation expansion |
| `aggregate` | String | JSON array | Selects aggregate computations such as `totalCount`, `countNotEmpty`, `min`, `max`, `avg`, `sum` |
| `limit` | Integer | `1..=200` | Defaults to 60 if absent |
| `starting_after` | String | Cursor | Paginate forward |
| `ending_before` | String | Cursor | Paginate backward |
| `soft_delete` | Boolean string | `true` or `false` | Controls soft-delete or destroy behavior for bulk deletes and restores |
| `upsert` | Boolean string | `true` or `false` | Enables upsert semantics for create-one and batch-create |
| `group_by` | JSON string | Array of single-key group definitions | Dimension groups for group-by aggregation |
| `timeZone` | String | IANA time-zone identifier | Optional per-group timestamp grouping adjustment |
| `include_records_sample` | Boolean string | `true` or `false` | Includes selected child records per group row |
| `order_by_for_records` | JSON string | Grouped record order specification | Ordering applied inside each sampled record array |
| `offset_for_records` | Integer | Non-negative integer | Skips sampled records before returning the sampled array |

#### Limit Rules
- Default page size: **60**.
- Maximum page size: **200**.
- Any specified value greater than 200 is clamped to 200.
- Non-integer `limit` produces an `INVALID_LIMIT_QUERY_PARAM` error.

For group-by queries, the overall result `limit` must be positive and is further bounded by the runner’s maximum record constant. Negative values passed through `offset_for_records` or malformed group-record order specifications can also produce bad-request responses during REST-level parsing.

#### Depth Rule
Only `0` and `1` are valid. Values outside this set produce an `INVALID_DEPTH_QUERY_PARAM` error. There is no separate global maximum-depth configuration for the REST parser; the allowed values are fixed by the depth parser.

**Section sources**
- [rest.rs:68-76](file://rust/crates/server/src/query/entry/rest.rs#L68-L76)
- [rest_parser.rs:138-149](file://rust/crates/server/src/query/entry/rest_parser.rs#L138-L149)
- [rest_parser.rs:151-168](file://rust/crates/server/src/query/entry/rest_parser.rs#L151-L168)
- [rest_parser.rs:170-188](file://rust/crates/server/src/query/entry/rest_parser.rs#L170-L188)

### Filter System and REST Parser
The filter language is parsed from a compact query-string format into a nested JSON structure understood by the query runner.

#### Supported Comparators
| Comparator | Meaning | Example syntax pattern |
|---|---|---|
| `eq` | Equals | `field[eq]:value` |
| `neq` | Not equal | `field[neq]:value` |
| `in` | Set membership | `field[in]:["a","b"]` |
| `containsAny` | Contains any of a collection | `field[containsAny]:["..."]` |
| `is` | Null or value identity depending on field kind | `field[is]:null` |
| `gt` | Greater than | `field[gt]:10` |
| `gte` | Greater than or equal | `field[gte]:10` |
| `lt` | Less than | `field[lt]:10` |
| `lte` | Less than or equal | `field[lte]:10` |
| `startsWith` | Prefix match | `field[startsWith]:Acme` |
| `endsWith` | Suffix match | `field[endsWith]:Inc` |
| `like` | Case-sensitive pattern match | `field[like]:%term%` |
| `ilike` | Case-insensitive pattern match | `field[ilike]:%term%` |

#### Logical Operators
- `and(...)`: Combines multiple conditions.
- `or(...)`: Chooses among multiple conditions.
- `not(...)`: Negates exactly one condition.

#### Value Parsing
Values can be:
- Unquoted strings
- Double-quoted strings
- Single-quoted strings
- Numeric integers or floats
- `true`, `false`
- `null`
- JSON arrays (for operators like `in`)

#### Nested Paths
Dot notation supports nested references, such as `company.name[eq]:Acme`. The parser transforms these into nested filter objects.

```mermaid
flowchart TD
    Input["Raw filter string"] --> Balance["Check bracket balance"]
    Balance --> InvalidBalance{"Balanced?"}
    InvalidBalance -->|No| FilterError["INVALID_FILTER_QUERY_PARAM"]
    InvalidBalance -->|Yes| ParseCondition["Parse logical or leaf condition"]
    ParseCondition --> AndOrNot{"Logical operator?"}
    AndOrNot -->|Yes| GroupConditions["Parse comma-separated nested conditions"]
    AndOrNot -->|No| Leaf["Extract field path, comparator, and value"]
    Leaf --> ValidateComparator{"Comparator supported?"}
    ValidateComparator -->|No| FilterError
    ValidateComparator -->|Yes| BuildValue["Build nested filter object"]
    GroupConditions --> BuildValue
    BuildValue --> CoerceTypes["Coerce string-like values to numbers/booleans"]
    CoerceTypes --> Output["Internal filter value"]
```

**Diagram sources**
- [rest_parser.rs:22-60](file://rust/crates/server/src/query/entry/rest_parser.rs#L22-L60)
- [rest_parser.rs:367-473](file://rust/crates/server/src/query/entry/rest_parser.rs#L367-L473)
- [rest_parser.rs:475-500](file://rust/crates/server/src/query/entry/rest_parser.rs#L475-L500)

#### Group-By Definition Parameter
The `group_by` query parameter for the group-by endpoint accepts a JSON array where every element is a single-key object identifying the field used for grouping. The REST parser enforces:

- A blank or absent `group_by` is accepted as an empty array for the general parser, but the REST group-by request requires `group_by` and reports `group_by is mandatory for the groupBy endpoint` when missing.
- Non-array JSON (for example a string, object, number, null, or boolean) returns `INVALID_GROUP_BY_QUERY_PARAM`.
- Every array element must be a JSON object.
- Every element object must contain exactly one key; zero-key objects and multi-key objects are rejected with `INVALID_GROUP_BY_QUERY_PARAM`.
- Individual group-by field validation is delegated to GraphQL-layer schema and runner validation after the REST parser produces a JSON array.

This parameter is primarily consumed by the `/rest/{object}/groupBy` route, which passes it through `parse_group_by` before transforming definitions into typed group-by structures.

**Section sources**
- [rest_parser.rs:172-208](file://rust/crates/server/src/query/entry/rest_parser.rs#L172-L208)
- [rest.rs:1158-1171](file://rust/crates/server/src/query/entry/rest.rs#L1158-L1171)

### Ordering and Field Selection

#### Ordering
- Multiple fields can be ordered by separating entries with commas.
- Direct orders use `name[id]` when no explicit direction is provided, defaulting to ascending null-first semantics where applicable.
- Explicit direction options include:
  - `AscNullsFirst`
  - `AscNullsLast`
  - `DescNullsFirst`
  - `DescNullsLast`
- Composite fields can be ordered by nesting property directions inside the same sort specification.
- Sorting against non-sortable types raises `INVALID_ORDER_BY_QUERY_PARAM`.

For group-by requests, the `order_by` parameter is expected as a JSON array or object and is parsed through the group-by order pipeline. If the JSON is neither an array nor an object, it is rejected as an invalid order-by parameter. Group-by ordering candidates are derived from the definitions and selected aggregates.

#### Field Selection
- Use `fields=id,name,sales.revenue` to restrict output fields.
- `id` is always preserved even when selecting other fields.
- The remaining selected fields are inserted after normalization and projection.

**Section sources**
- [rest_parser.rs:62-136](file://rust/crates/server/src/query/entry/rest_parser.rs#L62-L136)
- [rest_parser.rs:170-188](file://rust/crates/server/src/query/entry/rest_parser.rs#L170-L188)
- [rest_parser.rs:210-233](file://rust/crates/server/src/query/entry/rest_parser.rs#L210-L233)
- [rest.rs:1173-1185](file://rust/crates/server/src/query/entry/rest.rs#L1173-L1185)
- [rest.rs:1203-1326](file://rust/crates/server/src/query/entry/rest.rs#L1203-L1326)

### CRUD Operations

#### List Records
- **URL**: `GET /rest/{object}?...`
- **Status**: 200 on success.
- **Response shape**:
  ```json
  {
    "data": {
      "<pluralizedObjectName>": [record, ...]
    },
    "totalCount": 0,
    "pageInfo": {
      "startCursor": "cursor...",
      "endCursor": "cursor...",
      "hasNextPage": false,
      "hasPreviousPage": false
    }
  }
  ```
- Supports `filter`, `order_by`, `fields`, `depth`, `limit`, `starting_after`, `ending_before`, `aggregate`, and `soft_delete`.
- Cursor parameters must not be provided together.

#### Get One Record
- **URL**: `GET /rest/{object}/{uuid}`
- **Status**: 200 on success, 404 when no record matches.
- **Response shape**:
  ```json
  {
    "data": {
      "<camelCaseSingularObject>": record
    }
  }
  ```

#### Create One Record
- **URL**: `POST /rest/{object}`
- **Body**: Can accept either a record object directly or `{"data": {...}}`.
- **Status**: 201 Created on success.
- **Optional parameter**: `upsert=true` enables creation when matching state allows it.
- **Response shape**:
  ```json
  {
    "data": {
      "create<ObjectName>": record
    }
  }
  ```

#### Update One Record
- **URL**: `PATCH /rest/{object}/{uuid}` or `PUT /rest/{object}/{uuid}`
- **Body**: `{"data": {...}}`.
- **Behavior**: Updates the single record identified by the URL path.
- **Response shape**:
  ```json
  {
    "data": {
      "update<ObjectName>": updated_record
    }
  }
  ```

#### Update Many Records
- **URL**: `PATCH /rest/{object}` or `PUT /rest/{object}`
- **Requirements**:
  - Body must contain `"data"`.
  - Query parameter `filter` must be present and resolve to a non-empty filter.
- **Behavior**: Validates the update safely using filtered-mutation semantics before applying it.
- **Response shape**:
  ```json
  {
    "data": {
      "update<ObjectNames>": [updated_record, ...]
    }
  }
  ```

#### Delete Records
- **URL**: `DELETE /rest/{object}`
- **Requirements**:
  - Must supply a non-empty `filter`.
  - `soft_delete=false` performs a full destroy.
  - `soft_delete=true` performs a soft-delete mutation.
- **Response shape**:
  ```json
  {
    "data": {
      "delete<ObjectName>": ["id", ...]
    }
  }
  ```

#### Group By Aggregation
- **URL**: `GET /rest/{object}/groupBy`
- **Required parameter**:
  - `group_by`: JSON array defining dimension groups. Each entry must be a JSON object containing exactly one key identifying a grouper field.
- **Optional parameters**:
  - `aggregate`: JSON array selecting aggregate functions; `totalCount` is added automatically as a default aggregate.
  - `timeZone`: IANA time-zone value used for date/time grouping granularity.
  - `include_records_sample`: Whether the response includes sampled child records per group.
  - `order_by_for_records`: JSON record-order definition applied within each sample array.
  - `offset_for_records`: Non-negative offset before sampling records per group.
  - `limit`: Positive result-limit value bounded by the runner’s record-cap constant.
  - `soft_delete`: Whether deleted records participate in the group-by.
- **Validation behaviors**:
  - Omitting `group_by` returns a bad request: `group_by is mandatory for the groupBy endpoint`.
  - Non-array `group_by` values return `INVALID_GROUP_BY_QUERY_PARAM`.
  - Any `group_by` element that is not a JSON object, has zero keys, or has more than one key returns `INVALID_GROUP_BY_QUERY_PARAM`.
  - Passing `viewId` is explicitly rejected because view-based group-by filters are not supported by this REST endpoint.
  - Group-definition semantics, groupable field compatibility, granularity restrictions, and named-read permission checks are performed after REST parsing.
- **Default sampled-record limit**: Sampled records attached to each group row are capped by the shared `DEFAULT_RECORDS_PER_GROUP_LIMIT` constant of 10.
- **Response**: Array of group row objects containing group dimension values and computed aggregates. When enabled, sample record arrays carry the configured child fields up to the per-group cap.

#### Batch Create
- **URL**: `POST /rest/batch/{object}`
- **Body shape**:
  ```json
  {
    "data": [record, ...]
  }
  ```
- **Status**: 201 Created.
- **Response shape**:
  ```json
  {
    "data": {
      "create<ObjectNames>": [created_record, ...]
    }
  }
  ```

#### Duplicates Detection
- **URL**: `POST /rest/{object}/duplicates`
- **Body options** (mutually exclusive):
  - `"ids"`: Array of record IDs to analyze.
  - `"data"`: Array of record conditions describing duplicates.
- **Response shape**:
  ```json
  {
    "data": [
      {
        "<singularObjectDuplicates>": [record, ...],
        "totalCount": 0,
        "pageInfo": {}
      }
    ]
  }
  ```

#### Merge
- **URL**: `PATCH /rest/{object}/merge`
- **Body requirements**:
  - `"ids"`: Array of UUIDs.
  - `"conflictPriorityIndex"`: Numerical conflict priority index.
  - `"dryRun"`: Optional boolean controlling dry-run behavior.
- **Response shape**:
  ```json
  {
    "data": {
      "merge<ObjectName>": merged_record
    }
  }
  ```

#### Restore
- **URL**: `PATCH /rest/{object}/restore` or `PATCH /rest/{object}/{uuid}/restore`
- **Behavior**: Invokes restore logic on either all affected records or a specific record.
- **Response**: Returns restored results through the normal REST formatter.

**Section sources**
- [rest.rs:375-548](file://rust/crates/server/src/query/entry/rest.rs#L375-L548)
- [rest.rs:650-863](file://rust/crates/server/src/query/entry/rest.rs#L650-L863)
- [rest.rs:900-1129](file://rust/crates/server/src/query/entry/rest.rs#L900-L1129)
- [rest.rs:1158-1248](file://rust/crates/server/src/query/entry/rest.rs#L1158-L1248)
- [group_by.rs:33-36](file://rust/crates/server/src/query/runner/group_by.rs#L33-L36)

### Pagination
Pagination uses bidirectional cursors.

| Parameter | Direction |
|---|---|
| `starting_after` | Page forward |
| `ending_before` | Page backward |
| `limit` | Number of records, default 60, maximum 200 |

Clients should treat `startCursor` and `endCursor` as opaque tokens. Do not decode them manually unless you understand the cursor format. Both cursors must never appear in the same request.

```mermaid
flowchart TD
    ListStart["GET /rest/{object}"] --> CheckCursors["Both cursors present?"]
    CheckCursors -->|Yes| CursorError["INVALID_CURSOR"]
    CheckCursors -->|No| ApplyLimit["Apply limit<br/>Default 60, max 200"]
    ApplyLimit --> RunQuery["Run find_many"]
    RunQuery --> Shape["Shape records and pageInfo"]
    Shape --> Response["data.records, totalCount, pageInfo"]
```

**Diagram sources**
- [rest.rs:548-649](file://rust/crates/server/src/query/entry/rest.rs#L548-L649)

**Section sources**
- [rest.rs:548-649](file://rust/crates/server/src/query/entry/rest.rs#L548-L649)

### Error Responses

#### Bad Request Errors
Common client-side input errors return 400 responses with detailed messages:
- Malformed filter grammar.
- Unsupported comparator or field order.
- Invalid limit, depth, fields, group-by, or aggregate parameters.
- Invalid UUID path segments.
- Missing or malformed request body content.
- Conflicting cursor parameters.
- Group-by definitions with zero or multiple keys per element.
- `viewId` passed to the group-by endpoint.

#### Unauthorized and Forbidden
Authentication and authorization failures are mapped through the shared auth middleware. Unauthorized context, missing workspace, or MCP-only token usage produce appropriate 401-style failures. Permission-related errors are transformed by the REST layer with a corresponding error name and code.

#### Not Found
A GET for a single record returns 404 when no record matches the supplied identifier.

#### Method Not Allowed
Unsupported HTTP methods or reserved actions paired with wrong methods return 405.

#### Internal Server Error
Schema construction, database-level failures, or unexpected runner failures map to 500 responses with `INTERNAL_SERVER_ERROR`.

#### Error Payload Examples
- Successful record lookup:
  ```json
  {
    "data": {"person": {"id": "...", "name": "..."}},
    "totalCount": 1,
    "pageInfo": {
      "startCursor": "...",
      "endCursor": "...",
      "hasNextPage": false,
      "hasPreviousPage": false
    }
  }
  ```
- Validation failure:
  ```json
  {
    "statusCode": 400,
    "error": "BadRequestException",
    "messages": ["Your filter expression is invalid."],
    "code": "INVALID_FILTER_QUERY_PARAM"
  }
  ```
- Group-by definition failure:
  ```json
  {
    "statusCode": 400,
    "error": "BadRequestException",
    "messages": ["The group_by query param is invalid"],
    "code": "INVALID_GROUP_BY_QUERY_PARAM"
  }
  ```
- Not found:
  ```json
  {
    "statusCode": 404,
    "error": "NotFoundException",
    "messages": ["Record not found"],
    "code": "RECORD_NOT_FOUND"
  }
  ```

**Section sources**
- [rest.rs:96-199](file://rust/crates/server/src/query/entry/rest.rs#L96-L199)
- [rest.rs:201-243](file://rust/crates/server/src/query/entry/rest.rs#L201-L243)
- [rest.rs:244-255](file://rust/crates/server/src/query/entry/rest.rs#L244-L255)
- [rest.rs:548-590](file://rust/crates/server/src/query/entry/rest.rs#L548-L590)
- [rest.rs:930-1047](file://rust/crates/server/src/query/entry/rest.rs#L930-L1047)
- [rest.rs:1173-1185](file://rust/crates/server/src/query/entry/rest.rs#L1173-L1185)
- [rest_parser.rs:172-208](file://rust/crates/server/src/query/entry/rest_parser.rs#L172-L208)
- [rest_parser.rs:367-473](file://rust/crates/server/src/query/entry/rest_parser.rs#L367-L473)

### Security and Access Control
The REST handler does not implement its own authorization policy. Instead, it relies on:
- Authenticated `AuthContext`.
- Workspace-scoped flat metadata maps.
- Record-level permission evaluation.
- A `RunnerSchema` constructed with access restrictions.

If permission calculation fails or a resource is inaccessible, the call fails early through the REST error channel or through the underlying runner.

**Section sources**
- [rest.rs:201-243](file://rust/crates/server/src/query/entry/rest.rs#L201-L243)

### Rate Limiting and Throttling
Based on the examined REST implementation:
- There is **no built-in per-client rate-limiting middleware** attached specifically to the `/rest` route.
- No configurable rate-limit policy constants or headers were found in the REST handler, REST parser, or top-level router.
- Rate limiting would need to be added by wrapping the application router or registering dedicated routing middleware.

Operational controls such as reverse-proxy throttling, load-balancer limits, or a tower-based rate limiter can be applied around the Axum app, but those are not enforced within the documented REST module itself.

**Section sources**
- [mod.rs:12-48](file://rust/crates/server/src/routes/mod.rs#L12-L48)
- [rest.rs:78-93](file://rust/crates/server/src/query/entry/rest.rs#L78-L93)

## Dependency Analysis

```mermaid
classDiagram
    class RestEndpoint {
        +router()
        +rest_endpoint(state, path, query, request)
    }
    class RestParser {
        +parse_filter(raw)
        +parse_order_by(raw)
        +parse_fields(raw)
        +parse_limit(raw)
        +parse_depth(raw)
        +parse_bool(raw)
        +parse_group_by(raw)
        +parse_aggregates(raw)
        +coerce_filter_values(filter)
    }
    class FinderRunner {
        +find_many(args)
        +find_one(args)
    }
    class CreatorRunner {
        +create_one(args)
    }
    class MergerRunner {
        +merge_many(args)
    }
    class GroupByRunner {
        +group_by(...)
    }
    class AggregateRunner {
        +aggregate(...)
    }
    class RoutesModule {
        +router(state)
    }

    RoutesModule --> RestEndpoint : "mounts /rest"
    RestEndpoint --> RestParser : "parses parameters"
    RestEndpoint --> FinderRunner : "read operations"
    RestEndpoint --> CreatorRunner : "create operations"
    RestEndpoint --> MergerRunner : "update/merge"
    RestEndpoint --> GroupByRunner : "grouped aggregation"
    RestEndpoint --> AggregateRunner : "computed aggregates"
```

**Diagram sources**
- [mod.rs:12-31](file://rust/crates/server/src/routes/mod.rs#L12-L31)
- [rest.rs:78-121](file://rust/crates/server/src/query/entry/rest.rs#L78-L121)
- [rest_parser.rs:22-188](file://rust/crates/server/src/query/entry/rest_parser.rs#L22-L188)
- [find_many.rs:71-140](file://rust/crates/server/src/query/runner/find_many.rs#L71-L140)
- [aggregate.rs:97-108](file://rust/crates/server/src/query/runner/aggregate.rs#L97-L108)

**Section sources**
- [rest.rs:78-121](file://rust/crates/server/src/query/entry/rest.rs#L78-L121)
- [rest_parser.rs:22-233](file://rust/crates/server/src/query/entry/rest_parser.rs#L22-L233)

## Performance Considerations
- **Default page size**: 60 records per request. Clients needing more can set `limit`, up to 200.
- **Pagination**: Prefer cursor-based pagination over offset queries.
- **Field selection**: Use `fields` to reduce serialization and network size.
- **Depth control**: Restrict nested relations using `depth=0` or `depth=1`.
- **Filter efficiency**: Narrow filters reduce the dataset sent to the query runner.
- **Aggregates**: Use `aggregate` parameters instead of retrieving full record payloads when only counts or summaries are needed.
- **Group-by sampling**: Each group’s sampled record array is capped by `DEFAULT_RECORDS_PER_GROUP_LIMIT = 10`. Increase payload size or adjust downstream handling when enabling `include_records_sample`.

These constraints are defined in the REST handler and parser; enforcement occurs during request processing.

**Section sources**
- [rest.rs:68-76](file://rust/crates/server/src/query/entry/rest.rs#L68-L76)
- [rest.rs:1238-1238](file://rust/crates/server/src/query/entry/rest.rs#L1238-L1238)
- [group_by.rs:33-36](file://rust/crates/server/src/query/runner/group_by.rs#L33-L36)
- [rest_parser.rs:151-168](file://rust/crates/server/src/query/entry/rest_parser.rs#L151-L168)

## Troubleshooting Guide
| Symptom | Likely Cause | Fix |
|---|---|---|
| `INVALID_LIMIT_QUERY_PARAM` | `limit` is not an integer or exceeds limits | Ensure `limit` is an integer between 1 and 200 |
| `INVALID_DEPTH_QUERY_PARAM` | `depth` is not `0` or `1` | Set `depth=0` or `depth=1` |
| `INVALID_FIELDS_QUERY_PARAM` | `fields` is empty or omitted incorrectly | Provide at least one field name |
| `INVALID_FILTER_QUERY_PARAM` | Filter grammar is broken, comparator unknown, or brackets mismatched | Inspect bracket pairs and comparator spelling |
| `INVALID_ORDER_BY_QUERY_PARAM` | Sort field missing, direction invalid, or JSON type invalid | Use only sortable fields and allowed directions; pass a JSON array/object for group-by order |
| `INVALID_GROUP_BY_QUERY_PARAM` | `group_by` is not an array, or an element is not a single-key object | Pass a JSON array whose elements are JSON objects with exactly one key |
| `INVALID_CURSOR` | Both `starting_after` and `ending_before` provided | Use only one cursor parameter |
| `RECORD_NOT_FOUND` | Single-record GET did not match | Verify object name and UUID |
| `METHOD_NOT_ALLOWED` | Wrong HTTP method or unsupported action | Use GET for reads, POST/PUT/PATCH/DELETE according to the table above |
| `BAD_REQUEST` for updates/deletes without filter | Bulk mutations require filters | Supply a non-empty `filter` parameter |
| `BAD_REQUEST` reporting mandatory `group_by` | Group-by endpoint called without `group_by` | Add a valid JSON array of single-key group definitions |
| `BAD_REQUEST` rejecting `viewId` | Attempting to use view-based group-by filtering over REST | Do not send `viewId`; use supported REST parameters |
| Body rejected as not JSON | Request body is not an object or exceeds size | Send valid JSON and keep payloads under 1 MiB |

**Section sources**
- [rest.rs:96-199](file://rust/crates/server/src/query/entry/rest.rs#L96-L199)
- [rest.rs:548-590](file://rust/crates/server/src/query/entry/rest.rs#L548-L590)
- [rest.rs:864-1047](file://rust/crates/server/src/query/entry/rest.rs#L864-L1047)
- [rest.rs:1173-1185](file://rust/crates/server/src/query/entry/rest.rs#L1173-L1185)
- [rest.rs:1209-1248](file://rust/crates/server/src/query/entry/rest.rs#L1209-L1248)
- [rest_parser.rs:22-60](file://rust/crates/server/src/query/entry/rest_parser.rs#L22-L60)
- [rest_parser.rs:172-233](file://rust/crates/server/src/query/entry/rest_parser.rs#L172-L233)

## Conclusion
Nudge’s REST API centers on one flexible `/rest/{path}` endpoint. Routing decisions come from the HTTP method and URL segments, while query parameters become structured internal filters, projections, and aggregations. Standard behaviors include paginated lists, single-record retrieval, create/update/delete mutations, group-by analytics, batch creation, duplicates detection, merging, and restore operations. Consistent error responses make failures predictable. Clients should favor exact IDs for single-record operations, use filters for safe bulk changes, constrain output with `fields`, paginate with cursors, and use the `group_by` endpoint with properly shaped JSON arrays of single-key group definitions.

## Appendices

### Complete Operation Reference

| Route | Method | Key parameters | Response summary |
|---|---|---|---|
| `/rest/{object}` | GET | `filter`, `order_by`, `fields`, `depth`, `aggregate`, `limit`, `starting_after`, `ending_before`, `soft_delete` | Paginated list with `data.<plural>`, `totalCount`, `pageInfo` |
| `/rest/{object}/{uuid}` | GET | `fields`, `depth` | Single record under `data.<singular>` |
| `/rest/{object}` | POST | `upsert` | Created record under `data.create<ObjectName>` |
| `/rest/{object}` | PATCH / PUT | `filter`, `data` | Updated records under `data.update<ObjectNames>` |
| `/rest/{object}` | DELETE | `filter`, `soft_delete` | Deleted IDs under `data.delete<ObjectName>` |
| `/rest/{object}/groupBy` | GET | `group_by`, `aggregate`, `timeZone`, `include_records_sample`, `order_by_for_records`, `offset_for_records`, `limit`, `soft_delete` | Array of group row objects with totals and optional per-group sample records |
| `/rest/{object}/duplicates` | POST | `ids` or `data` | Duplicates and paging info |
| `/rest/{object}/merge` | PATCH | `ids`, `conflictPriorityIndex`, `dryRun` | Merged record |
| `/rest/batch/{object}` | POST | `upsert`, `data[]` | Batch-created records |
| `/rest/{object}/restore` | PATCH | Depends on scope | Restored records |
| `/rest/{object}/{uuid}/restore` | PATCH | Scope by UUID | Restored single record result |

### Group-By Parameter Quick Reference

| Parameter | Type | Required | Notes |
|---|---|---|---|
| `group_by` | JSON array of single-key objects | Yes for `/groupBy` | Each object must define exactly one grouper field |
| `aggregate` | JSON array | No | Adds to automatic `totalCount` |
| `timeZone` | String | No | Time-zone for temporal grouping |
| `include_records_sample` | Boolean string | No | Attaches child records per group, capped by `DEFAULT_RECORDS_PER_GROUP_LIMIT = 10` |
| `order_by_for_records` | JSON | No | Orders sampled records per group |
| `offset_for_records` | Integer | No | Skips records before sampling per group |
| `limit` | Positive integer | No | Bounded by runner record cap |
| `soft_delete` | Boolean string | No | Controls deletion participation |

**Section sources**
- [rest.rs:1158-1248](file://rust/crates/server/src/query/entry/rest.rs#L1158-L1248)
- [rest_parser.rs:172-208](file://rust/crates/server/src/query/entry/rest_parser.rs#L172-L208)
- [group_by.rs:33-36](file://rust/crates/server/src/query/runner/group_by.rs#L33-L36)
- [rest.rs:256-1047](file://rust/crates/server/src/query/entry/rest.rs#L256-L1047)