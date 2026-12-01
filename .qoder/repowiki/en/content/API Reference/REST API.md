# REST API

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [routes/mod.rs](file://rust/crates/server/src/routes/mod.rs)
- [health.rs](file://rust/crates/server/src/routes/health.rs)
- [auth/routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [api_keys.rs](file://rust/crates/server/src/auth/api_keys.rs)
- [metadata/api/handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [metadata/api/service.rs](file://rust/crates/server/src/metadata/api/service.rs)
- [metadata/api/input.rs](file://rust/crates/server/src/metadata/api/input.rs)
- [metadata/api/errors.rs](file://rust/crates/server/src/metadata/api/errors.rs)
- [query/entry/rest.rs](file://rust/crates/server/src/query/entry/rest.rs)
- [query/entry/rest_parser.rs](file://rust/crates/server/src/query/entry/rest_parser.rs)
- [tools/e2e/rest.inc.sh](file://rust/tools/e2e/rest.inc.sh)
- [tools/e2e/workspace-lifecycle.inc.sh](file://rust/tools/e2e/workspace-lifecycle.inc.sh)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Authentication](#authentication)
4. [REST Record Endpoints](#rest-record-endpoints)
5. [Metadata Management Endpoints](#metadata-management-endpoints)
6. [Workspace Lifecycle and User Administration](#workspace-lifecycle-and-user-administration)
7. [System Health](#system-health)
8. [Error Response Format](#error-response-format)
9. [Caching and Compression](#caching-and-compression)
10. [Rate Limiting Notes](#rate-limiting-notes)
11. [Practical Workflows](#practical-workflows)
12. [Troubleshooting Guide](#troubleshooting-guide)
13. [Conclusion](#conclusion)

## Introduction
Nudge is a Rust-backed, self-hosted customer relationship management system that exposes multiple API surfaces. The top-level router mounts the following API namespaces:

| Base path | Purpose |
|---|---|
| `/healthz` | Basic server health probe |
| `/auth/*` | Authentication, sessions, API keys, workspaces, impersonation, two-factor, account tokens |
| `/metadata/*` | Dynamic metadata operations exposed through a GraphQL-like handler that manages objects, fields, views, webhooks, indices, and application metadata |
| `/graphql/*` | Dynamic GraphQL schema generated from the current workspace model |
| `/rest/*` | Clean REST surface for record CRUD, grouping, bulk create, search, filtering, ordering, and partial updates |
| File routes | Serves front-end assets and file storage under the same root |

The public README presents the server as an Axum/Tokio service with Postgres and Redis as primary dependencies.

**Section sources**
- [README.md:116-175](file://README.md#L116-L175)
- [routes/mod.rs:17-40](file://rust/crates/server/src/routes/mod.rs#L17-L40)

## Project Structure
The HTTP entry points are organized by feature rather than by protocol layer:

```mermaid
graph TB
    Root["HTTP Router"] --> Health["GET /healthz"]
    Root --> Auth["POST /auth/*"]
    Root --> Metadata["/metadata/*"]
    Root --> GraphQL["/graphql/*"]
    Root --> Rest["/rest/*"]
    Root --> Files["Static files and uploads"]
    Metadata --> Handlers["Metadata operation dispatcher"]
    Handlers --> Service["Metadata business logic"]
    Rest --> Parser["Query-string parser"]
    Rest --> Runner["Record query runner"]
```

**Diagram sources**
- [routes/mod.rs:17-40](file://rust/crates/server/src/routes/mod.rs#L17-L40)
- [metadata/api/handlers.rs:77-155](file://rust/crates/server/src/metadata/api/handlers.rs#L77-L155)
- [query/entry/rest.rs:37-65](file://rust/crates/server/src/query/entry/rest.rs#L37-L65)

**Section sources**
- [routes/mod.rs:17-40](file://rust/crates/server/src/routes/mod.rs#L17-L40)

## Authentication
Nudge supports authenticated requests through several mechanisms depending on the endpoint.

### Supported Mechanisms

| Mechanism | Where used | How it works | Important behavior |
|---|---|---|---|
| Session cookie + CSRF | Sign-in/sign-up/token flows | Sets a `twenty-session` cookie after authentication; request paths are protected by a CSRF session middleware | Cookies may include origin checks during sign-in and workspace creation |
| Bearer access token | GraphQL, REST, roles, me | `Authorization: Bearer <JWT>` header | The token identifies the user, workspace, and optional member context |
| Temporary login token | Token exchange flow | Returned by initial sign-in or workspace activation; exchanged for long-lived access and refresh tokens | Used when redirecting back to an application after SSO or workspace setup |
| Refresh token | `/auth/token` renewal | Exchanged for new access and refresh tokens | Issues a refreshed session cookie |
| Workspace-scoped API key | Public API calls | Client receives an API key, then calls `/auth/api-keys/token` to mint a per-request or short-lived token | API keys cannot be used for impersonation |
| Two-factor authentication | Account and session establishment | Adds second-factor requirements where configured | Two-factor state affects sign-in, token issuance, and some admin flows |
| Impersonation | Admin workflows | A session temporarily assumes another user’s identity within a permitted workspace | Rejected for API-key-only contexts |

The default REST test helpers use `Authorization: Bearer <ACCESS_TOKEN>`. Cookie-based tests verify that workspace creation and later calls accept the `twenty-session` cookie, along with origin headers when expected.

### Request Examples

Create a user account and receive JWTs plus cookies:

| Field | Type | Required | Notes |
|---|---|---|---|
| `email` | String | Yes | Validated; empty invalid emails are treated as non-existent |
| `password` | String | Yes | See the sign-up handler input type for exact rules |
| `workspaceDisplayName` | String | Yes | Human-readable workspace name |
| `subdomain` | String | Yes | Used for multi-workspace isolation; must not conflict with reserved names |

Successful response includes:

| Field | Type | Meaning |
|---|---|---|
| `user.id` | UUID | New user identifier |
| `workspace.id` | UUID | Created workspace identifier |
| `workspaceId` | UUID | Duplicate alias for convenience |
| `accessToken` | String | Short-lived JWT |
| `refreshToken` | String | Can be exchanged for renewed tokens |
| `Cookie` | Header | Session cookie containing the signed session identifier |

Exchange a login token for access and refresh tokens:

| Field | Type | Required | Notes |
|---|---|---|---|
| `loginToken` | String | Yes | Obtained from sign-in or workspace activation |
| `workspaceId` | String | Usually yes | Selects the active workspace |

Response shape:

| Field | Type | Meaning |
|---|---|---|
| `accessToken` | String | Authorization header value |
| `refreshToken` | String | Token renewal credential |
| `user` | Object | Contains `id` and `email` |

Renew tokens:

| Field | Type | Required | Notes |
|---|---|---|---|
| `refreshToken` | String | Yes | Provided by the original authentication response |

Sign out clears the session cookie and optionally accepts a refresh token reference for revocation depending on implementation.

### Authorization Requirements

| Endpoint group | Required credentials |
|---|---|
| `/healthz` | None |
| `/auth/check-user` | None |
| `/auth/sign-up` | None |
| `/auth/login-token`, `/auth/tokens` | Credentials or login token |
| `/auth/token` | Refresh token |
| `/auth/me`, `/auth/roles` | Valid Bearer access token for the workspace |
| `/auth/api-keys*` | Bearer token with workspace role permissions |
| `/auth/workspace*` | Bearer token with workspace lifecycle permissions |
| `/metadata/*` | Context determined by metadata auth handling |
| `/graphql/*` | Context determined by the GraphQL execution layer |
| `/rest/*` | Bearer access token carrying a workspace identifier |

The REST endpoint explicitly rejects agent-only tokens issued for MCP and returns an unauthorized error when no usable workspace context exists.

**Section sources**
- [auth/routes.rs:18-58](file://rust/crates/server/src/auth/routes.rs#L18-L58)
- [auth/routes.rs:66-192](file://rust/crates/server/src/auth/routes.rs#L66-L192)
- [tools/e2e/rest.inc.sh:1-26](file://rust/tools/e2e/rest.inc.sh#L1-L26)
- [tools/e2e/workspace-lifecycle.inc.sh:1-145](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L1-L145)
- [query/entry/rest.rs:209-256](file://rust/crates/server/src/query/entry/rest.rs#L209-L256)

## REST Record Endpoints
All record endpoints live under `/rest/<object>/<action?>`. Objects are dynamic: the actual list of available objects comes from the currently resolved workspace metadata.

### Common URL Pattern

| Path segment | Meaning |
|---|---|
| `/rest/<pluralObjectName>` | List records |
| `/rest/<pluralObjectName>/<uuid>` | Find one record by ID |
| `/rest/<pluralObjectName>/<uuid>/restore` | Restore a soft-deleted record (PATCH only) |
| `/rest/batch/<pluralObjectName>` | Bulk create records |

Supported methods:

| Object path | Method | Behavior | Default status code |
|---|---|---|---|
| `/rest/<object>` | GET | List results with pagination envelope | 200 |
| `/rest/<object>` | POST | Create one or many records wrapped in a mutation body | 201 |
| `/rest/<object>/<id>` | GET | Return a single record | 200 |
| `/rest/<object>/<id>` | PATCH | Partial update | 200 |
| `/rest/<object>/<id>` | DELETE | Soft delete unless `soft_delete=false` is specified | 200 |
| `/rest/<object>/<id>/restore` | PATCH | Restore previously soft-deleted record | 200 |
| `/rest/batch/<object>` | POST | Upsert or create many records | 201 |

### Pagination and Limits

| Query parameter | Type | Validation | Default/Notes |
|---|---|---|---|
| `limit` | Integer | Must parse as a positive integer; values are clamped internally by runner configuration | Server defines a default page size of 60 and maximum page size of 200 |
| `cursor` | Cursor string | Base64-encoded cursor produced by the previous response | Used for cursor-based pagination |
| `depth` | Integer | Only `0` or `1` are accepted | Controls nested relation loading depth |
| `fields` | Comma-separated string | Non-empty field list | Returns only named fields plus `id` |
| `filter` | Filter expression | Parsed into a structured condition tree | See filter grammar below |
| `order_by` | Comma-separated ordered fields | Direction suffix must be one of `AscNullsFirst`, `AscNullsLast`, `DescNullsFirst`, `DescNullsLast` | Supports nested relation paths such as `company.name[AscNullsFirst]` |
| `timeZone` | Time zone string | Passed through to aggregation/grouping logic | Relevant for date-based grouping |

The REST response envelopes follow these conventions:

| Operation | Envelope key | Content |
|---|---|---|
| List | `<object>` | Array of records |
| Find one | `<record>` | Singular object shape |
| Create | `<Operation><Object>` | For example `createPerson` |
| Update | `<Operation><Object>` | For example `updatePerson` |
| Delete/Restore | `<Operation><Object>` | Depending on mutation kind |
| GroupBy | Array | Each item includes `groupByDimensionValues` followed by aggregate fields |

### Filter Grammar

Nudge exposes a custom query-string filter DSL. Its supported comparator operators are:

| Comparator | Meaning |
|---|---|
| `eq` | Equal |
| `neq` | Not equal |
| `in` | Set membership |
| `containsAny` | Matches any element in a collection-like field |
| `is` | Null-aware equality check |
| `gt` | Greater than |
| `gte` | Greater than or equal |
| `lt` | Less than |
| `lte` | Less than or equal |
| `startsWith` | Case-sensitive prefix match |
| `endsWith` | Case-sensitive suffix match |
| `like` | SQL-style pattern match |
| `ilike` | Case-insensitive pattern match |

Complex expressions support logical conjunctions:

| Syntax | Example meaning |
|---|---|
| `and(...)` | Combine conditions with AND |
| `or(...)` | Combine conditions with OR |
| `not(...)` | Negate exactly one condition |

Examples:

| Expression | Parsed meaning |
|---|---|
| `name.firstName[ilike]:%a%` | First name contains lowercase `a` |
| `and(price[gte]:10,name[eq]:Acme)` | Price at least 10 AND name equals Acme |
| `not(name[eq]:Acme)` | Name is not Acme |
| `id[in]:["a","b"]` | ID belongs to array `a` or `b` |
| `company.name[eq]:Acme` | Nested relation field |

Filter values can be strings, numbers, booleans, null, or JSON arrays.

### Sorting and Ordering
Order expressions identify a field path and one of four directions:

| Direction | Behavior |
|---|---|
| `AscNullsFirst` | Ascending with nulls first |
| `AscNullsLast` | Ascending with nulls last |
| `DescNullsFirst` | Descending with nulls first |
| `DescNullsLast` | Descending with nulls last |

Nested sorting uses dotted field paths, for example `company.name[DescNullsFirst]`.

### Listing Records
Request:

```text
GET /rest/people?filter=name.firstName[ilike]:%a%&order_by=name.firstName[AscNullsLast]&depth=1&limit=2&fields=id,name
```

Typical response:

```json
{
  "people": [
    {
      "id": "person-uuid",
      "name": {
        "firstName": "Rest",
        "lastName": "E2E"
      }
    }
  ],
  "totalCount": 1,
  "pageInfo": {}
}
```

Validation errors return 400 with messages indicating which query parameter failed validation.

### Finding One Record
Request:

```text
GET /rest/people/{id}
```

Successful responses wrap the record:

```json
{
  "person": {
    "id": "person-uuid",
    "name": {
      "firstName": "Rest",
      "lastName": "E22"
    },
    "jobTitle": "Rest Lead"
  }
}
```

A deleted record is hidden by default; deleting a person also makes subsequent GET requests return not found.

### Creating Records
Request body shape:

| Field | Type | Meaning |
|---|---|---|
| `data` | Object | Record payload conforming to the target object’s field schema |

Example:

```json
{
  "data": {
    "name": {
      "firstName": "Rest",
      "lastName": "E2E"
    },
    "jobTitle": "Rest Engineer"
  }
}
```

Response wraps the created entity in an operation envelope:

```json
{
  "createPerson": {
    "id": "new-person-id",
    "name": {
      "firstName": "Rest",
      "lastName": "E2E"
    },
    "jobTitle": "Rest Engineer"
  }
}
```

Bulk create uses:

```text
POST /rest/batch/people
```

With body:

```json
{
  "data": [
    {
      "name": {"firstName": "Batch", "lastName": "One"},
      "jobTitle": "Engineer"
    }
  ]
}
```

The upsert option is controlled by the `upsert` query boolean.

### Updating Records
Updates are partial and require only changed fields:

```text
PATCH /rest/people/{id}
Content-Type: application/json

{
  "data": {
    "jobTitle": "Rest Lead"
  }
}
```

Response:

```json
{
  "updatePerson": {
    "id": "person-uuid",
    "jobTitle": "Rest Lead"
  }
}
```

### Deleting and Restoring Records
Default deletion is soft delete:

```text
DELETE /rest/people/{id}
Content-Type: application/json

{}
```

Response envelope:

```json
{
  "deletePerson": {
    "id": "person-uuid"
  }
}
```

To permanently destroy a record, pass `soft_delete=false`:

```text
DELETE /rest/people/{id}?soft_delete=false
```

Restore a soft-deleted record:

```text
PATCH /rest/people/{id}/restore
Content-Type: application/json

{}
```

Response:

```json
{
  "restorePerson": {
    "id": "person-uuid"
  }
}
```

### Grouping and Aggregations
Grouping is a specialized GET endpoint:

```text
GET /rest/people/groupBy?group_by=[{"jobTitle":true}]&aggregate=["countNotEmptyId"]&limit=10
```

Response items include:

| Field | Meaning |
|---|---|
| `groupByDimensionValues` | Group key values |
| Aggregate field names | Values returned by requested aggregates |

The group-by parameter is parsed as a JSON array describing field-to-granularity mappings. Aggregate names are passed as a JSON array.

### Path and Method Rules
Invalid combinations return 400 or 405:

| Situation | Status | Error message concept |
|---|---|---|
| Missing object path | 400 | REST object path required |
| More than three path parts, or unsupported action method | 400 | Invalid REST path |
| Unknown object name | 400 | Object not found |
| Unsupported HTTP method | 405 | Method not supported |
| Invalid limit | 400 | Invalid limit query parameter |
| Malformed filter | 400 | Invalid filter query parameter |
| Body too large or invalid JSON | 400 | Request body was too large or unreadable, or body must be valid JSON |
| Unauthenticated or invalid token | 401 or 403 | Unauthorized exception with context-specific code |
| Permission denied | 403 | Forbidden exception |
| Record not found | 404 | Record not found |
| Bulk delete without filter for destructive operations | 400 | Filters are mandatory for bulk destroy operations |

**Section sources**
- [query/entry/rest.rs:37-65](file://rust/crates/server/src/query/entry/rest.rs#L37-L65)
- [query/entry/rest.rs:186-283](file://rust/crates/server/src/query/entry/rest.rs#L186-L283)
- [query/entry/rest.rs:285-420](file://rust/crates/server/src/query/entry/rest.rs#L285-L420)
- [query/entry/rest_parser.rs:8-56](file://rust/crates/server/src/query/entry/rest_parser.rs#L8-L56)
- [query/entry/rest_parser.rs:58-143](file://rust/crates/server/src/query/entry/rest_parser.rs#L58-L143)
- [query/entry/rest_parser.rs:145-247](file://rust/crates/server/src/query/entry/rest_parser.rs#L145-L247)
- [query/entry/rest_parser.rs:249-392](file://rust/crates/server/src/query/entry/rest_parser.rs#L249-L392)
- [query/entry/rest_parser.rs:394-576](file://rust/crates/server/src/query/entry/rest_parser.rs#L394-L576)
- [tools/e2e/rest.inc.sh:27-132](file://rust/tools/e2e/rest.inc.sh#L27-L132)

## Metadata Management Endpoints
The metadata namespace is mounted at `/metadata` and routed through a unified handler. Although this section documents its conceptual interface, the internal dispatch treats each operation like a typed GraphQL operation, projecting requested fields into a structured JSON payload.

### Core Operations

| Operation family | Mutation name examples | Purpose | Input requirement |
|---|---|---|---|
| Object management | `createOneObject`, `updateOneObject`, `updateManyObjects`, `deleteOneObject` | Create, modify, batch-update, or remove dynamic objects | Typed variable object |
| Field management | `createOneField`, `createFieldMetadata`, `updateOneField`, `updateFieldMetadata`, `deleteOneField`, `deleteFieldMetadata` | Add, change, or remove fields for an object | Field definition |
| Index management | `createOneIndex`, `deleteOneIndex` | Manage searchable or query indexes | Index configuration |
| Webhook management | `createWebhook`, `updateWebhook`, `deleteWebhook`, `webhooks`, `webhook` | Configure outgoing webhooks | Secret generation is handled by the server |
| Object/field/view listing | `objects`, `fields`, `views`, `viewFields`, `viewFilters`, `viewSorts`, `commandMenuItems` | Inspect current workspace schema | Query inputs |
| View management | `createView`, `updateView`, `deleteView`/`destroyView`, field/filter/sort mutators | Modify saved user-facing views | View definition mutations |
| Current user | `currentUser` | Resolve the acting user | Requires authentication |
| Event stream management | `addQueryToEventStream`, `removeQueryFromEventStream` | Subscribe queries to real-time record events | Stream and operation signature |

### General Response Shape
Metadata payloads have two top-level keys:

| Key | Type | Meaning |
|---|---|---|
| `data` | Value | Result of successful operations; may be omitted when errors exist |
| `errors` | Array | List of error entries, each including message and extensions with a code |

Errors use standard error codes such as validation failure, bad user input, not found, forbidden, conflict, unauthenticated, method not allowed, and metadata validation failures. Many builders can attach subcodes and per-entity summaries when metadata migration fails.

### Object Creation and Schema Evolution
Object and field mutations are driven by strongly shaped input structures. The metadata service performs transpilation and build orchestration, so client-facing schemas evolve together with backend builders.

Key constraints visible in the metadata input utilities:

| Concept | Rule |
|---|---|
| Deterministic IDs | Some identifiers are computed deterministically from a namespace and value |
| String sanitization | Selected fields are trimmed and whitespace is collapsed |
| UUID fields | UUID fields are validated by parsing |
| Rating options | Accepted rating option values are prefixed with `RATING_` and limited to five levels |
| Select options | Labels, values, IDs, colors, and descriptions are sanitized; missing color defaults to gray |
| Composite fields | Types such as address, currency, emails, full name, links, and phones are treated specially |

### Practical Metadata Requests

#### List Fields
Purpose: Discover available dynamic fields in the current workspace.

Request:

```text
GET /metadata/graphql
Content-Type: application/json

{
  "operationName": "list_fields",
  "variables": {}
}
```

Because the dispatcher projects only selected response keys, clients should request the fields they need from the underlying GraphQL-compatible layer. The REST-equivalent view would usually go through `/metadata/graphql`.

#### Update an Object
Purpose: Change an existing dynamic object, such as renaming it or updating its identifier fields.

General body:

```json
{
  "data": {
    "updateOneObject": {
      "input": {
        "id": "<existing-object-id>",
        "nameSingular": "Company",
        "labelIdentifierFieldMetadataId": "<identifier-field-id>"
      }
    }
  }
}
```

The server enforces special cases: singular and plural names, certain identifier relationships, and other properties may be excluded from batch updates.

#### Add or Change a Field
Purpose: Extend the workspace data model at runtime.

Input model includes a field descriptor matching the metadata engine’s transpiler, with support for:

| Field shape | Typical use |
|---|---|
| Scalar text, number, numeric, boolean, date, timestamp | Simple column data |
| Select or multi-select | Finite option lists |
| Rating | Five-star rating selection |
| Relation | References between objects |
| Composite fields | Full name, emails, phones, addresses, currencies, links |
| Custom raw JSON | Free-form data when explicit structure is unnecessary |

Field creation returns metadata results that may include validation extensions, especially when schema migrations are involved.

### Errors for Metadata Mutations
Metadata mutation failures commonly use:

| Code | Meaning |
|---|---|
| `GRAPHQL_VALIDATION_FAILED` | Invalid input against the current schema |
| `BAD_USER_INPUT` | Malformed request shape or missing required field |
| `NOT_FOUND` | Referenced object or field missing |
| `FORBIDDEN` | Permissions denied |
| `CONFLICT` | Operation conflicts with current state |
| `UNAUTHENTICATED` | Authentication required |
| `METHOD_NOT_ALLOWED` | Incorrect operation verb |
| `METADATA_VALIDATION_FAILED` | Build/migration orchestration reported failures |

Builder failures can include a summary of affected metadata types and a detailed errors map for troubleshooting migration steps.

**Section sources**
- [metadata/api/handlers.rs:42-181](file://rust/crates/server/src/metadata/api/handlers.rs#L42-L181)
- [metadata/api/errors.rs:12-109](file://rust/crates/server/src/metadata/api/errors.rs#L12-L109)
- [metadata/api/errors.rs:110-179](file://rust/crates/server/src/metadata/api/errors.rs#L110-L179)
- [metadata/api/service.rs:38-65](file://rust/crates/server/src/metadata/api/service.rs#L38-L65)
- [metadata/api/input.rs:7-109](file://rust/crates/server/src/metadata/api/input.rs#L7-L109)
- [metadata/api/input.rs:111-317](file://rust/crates/server/src/metadata/api/input.rs#L111-L317)

## Workspace Lifecycle and User Administration
The workspace lifecycle endpoints live under `/auth/workspace*`. They manage multi-tenant isolation, subdomains, activation, roles, signing, invitations, impersonation, and related administration flows.

### Create a Workspace
This endpoint creates a second workspace for the authenticated user.

Request fields:

| Field | Type | Required | Validation |
|---|---|---|---|
| `displayName` | String | Yes | Cannot be empty |
| `subdomain` | String | Yes | Must be valid and unique; reserved names are rejected |

Status codes:

| Status | Meaning |
|---|---|
| 201 | Workspace created |
| 400 | Subdomain already taken or invalid |
| 401 | Authentication required |

The test suite confirms:

- Second workspace creation succeeds and returns a login token plus workspace ID.
- Duplicate subdomain returns `SUBDOMAIN_ALREADY_TAKEN`.
- Reserved subdomain returns `SUBDOMAIN_NOT_VALID`.
- Missing display name returns 400.
- Unauthenticated request returns 401.

### Activate a Workspace
Activation seeds default roles and marks the workspace as ready.

Endpoint:

```text
POST /auth/workspace/activate
Content-Type: application/json

{}
```

Response includes an activation status. Activation is idempotent according to end-to-end tests.

After activation, calling roles shows:

| Role label | Meaning |
|---|---|
| `Admin` | Administrator role |
| `Member` | Regular member role |
| `Workspace Custom Application` | Application role associated with the workspace |

### Impersonation
Impersonation allows an authorized user to act as another user inside a permitted workspace.

Common behaviors verified by tests:

| Scenario | Status | Outcome |
|---|---|---|
| No authentication | 401 | Impersonation requires login |
| Non-admin context | 403 | Forbidden |
| Target user not in workspace | 500 | Target workspace lookup error |
| Self-impersonation attempt | 403 | Self check blocked |
| Cross-workspace server-level impersonation | 403 | Disallowed |
| Non-admin cross-user impersonation | 403 | Forbidden |
| Stop impersonating without active impersonation | 403 | Not impersonating |
| API key used for impersonation | 403 | Explicitly rejected |

The workspace lifecycle module centralizes all impersonation error messages and policy constants, including two-factor requirements where configured.

### Roles and API Keys

#### Get Roles
Purpose: Enumerate available workspace roles for assigning permissions to users and API keys.

```text
GET /auth/roles
Authorization: Bearer <token>
```

Before activation, the response has an empty roles array. After activation, standard roles appear.

#### Create API Key
Purpose: Register a workspace-scoped key whose usage is bound to a role.

Request fields:

| Field | Type | Required | Notes |
|---|---|---|---|
| `name` | String | Yes | Cannot be blank |
| `expiresAt` | ISO 8601 datetime | Yes | Used to determine token lifetime |
| `revokedAt` | ISO 8601 datetime | No | Optional server-side field returned on read |
| `roleId` | UUID | Yes | Determines permission scope |

Successful response contains an API key identifier and expiry information.

#### Mint API Key Token
Purpose: Exchange an API key for a bearer token usable against workspace APIs.

Request:

```json
{
  "apiKeyId": "<uuid>",
  "expiresAt": "<optional-expiry>"
}
```

If the key is revoked or expired, the server returns a 403 with specific codes:

| Condition | Code | Message |
|---|---|---|
| Revoked | `API_KEY_REVOKED` | This API Key is revoked |
| Expired | `API_KEY_EXPIRED` | This API Key has expired |

Revoke an API key:

```json
{
  "id": "<uuid>"
}
```

### Workspace Lifecycle Flow

```mermaid
sequenceDiagram
    participant Client as "Admin Client"
    participant Auth as "/auth/workspace*"
    participant Tokens as "/auth/tokens"
    participant Me as "/auth/me"
    participant Roles as "/auth/roles"
    
    Client->>Auth: POST create workspace
    Auth-->>Client: 201 with login token and workspace id
    Client->>Tokens: POST exchange login token for tokens
    Tokens-->>Client: 200 access token and refresh token
    Client->>Me: GET profile
    Me-->>Client: Active workspace info
    Client->>Roles: GET roles
    Roles-->>Client: Empty roles
    Client->>Auth: POST activate workspace
    Auth-->>Client: CREATED activation status
    Client->>Roles: GET roles again
    Roles-->>Client: Admin, Member, Application roles
```

**Diagram sources**
- [tools/e2e/workspace-lifecycle.inc.sh:12-88](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L12-L88)

**Section sources**
- [auth/routes.rs:18-30](file://rust/crates/server/src/auth/routes.rs#L18-L30)
- [workspace_lifecycle.rs:23-48](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L23-L48)
- [tools/e2e/workspace-lifecycle.inc.sh:1-145](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L1-L145)
- [api_keys.rs:13-26](file://rust/crates/server/src/auth/api_keys.rs#L13-L26)
- [api_keys.rs:28-132](file://rust/crates/server/src/auth/api_keys.rs#L28-L132)
- [api_keys.rs:134-200](file://rust/crates/server/src/auth/api_keys.rs#L134-L200)

## System Health
The health endpoint provides a lightweight liveness probe. It performs non-fatal checks against Postgres and Redis but always returns `200 OK` with a status of `ok`. Database or Redis failures are logged rather than propagated as HTTP errors.

### Health Response
| Field | Type | Meaning |
|---|---|---|
| `status` | String | Operational readiness indicator |
| `info` | Object | Additional server info |
| `error` | Object | Top-level error container |
| `details` | Object | Detailed diagnostics container |

### Request Example

```text
GET /healthz
```

### Response Example

```json
{
  "status": "ok",
  "info": {},
  "error": {},
  "details": {}
}
```

The handler intentionally logs connection and PING errors instead of failing the request.

**Section sources**
- [routes/mod.rs:22-26](file://rust/crates/server/src/routes/mod.rs#L22-L26)
- [health.rs:11-47](file://rust/crates/server/src/routes/health.rs#L11-L47)
- [health.rs:49-61](file://rust/crates/server/src/routes/health.rs#L49-L61)

## Error Response Format
Different subsystems expose different error shapes.

### REST Error Format
The REST subsystem uses a consistent JSON envelope:

| Field | Type | Meaning |
|---|---|---|
| `statusCode` | Integer | HTTP status code |
| `error` | String | Exception name derived from the status code |
| `messages` | Array | One or more human-readable messages |
| `code` | String | Optional machine-readable error code |

The code field is included when the error builder explicitly enables it. Common codes include:

| Error type | Status | Example code |
|---|---|---|
| Bad request | 400 | `BAD_REQUEST` |
| Invalid limit | 400 | `INVALID_LIMIT_QUERY_PARAM` |
| Invalid depth | 400 | `INVALID_DEPTH_QUERY_PARAM` |
| Invalid fields | 400 | `INVALID_FIELDS_QUERY_PARAM` |
| Invalid filter | 400 | `INVALID_FILTER_QUERY_PARAM` |
| Invalid order by | 400 | `INVALID_ORDER_BY_QUERY_PARAM` |
| Invalid group by | 400 | `INVALID_GROUP_BY_QUERY_PARAM` |
| Invalid aggregates | 400 | `INVALID_AGGREGATE_FIELDS_QUERY_PARAM` |
| Invalid cursor | 400 | `INVALID_CURSOR` |
| Unauthorized | 401 | Varies by context |
| Forbidden | 403 | Varies by context |
| Not found | 404 | `RECORD_NOT_FOUND` |
| Method not allowed | 405 | `METHOD_NOT_ALLOWED` |
| Conflict | 409 | `CONFLICT_EXCEPTION` |
| Internal error | 500 | `INTERNAL_SERVER_ERROR` |

### Metadata Error Format
Metadata mutations return a unified payload with `data` and `errors`. Each error includes:

| Field | Type | Meaning |
|---|---|---|
| `message` | String | Human-readable detail |
| `extensions.code` | String | Domain error code |
| `extensions.subCode` | String | Optional subclass of the main code |
| Other extension fields | Object | Context-dependent details, such as metadata validation summaries |

### Auth Error Format
Authentication handlers return domain-specific errors with codes such as:

| Code | Meaning |
|---|---|
| `SUBDOMAIN_ALREADY_TAKEN` | Duplicate workspace subdomain |
| `SUBDOMAIN_NOT_VALID` | Invalid or reserved subdomain |
| `API_KEY_NOT_FOUND` | API key identifier not found |
| `API_KEY_REVOKED` | Key is revoked |
| `API_KEY_EXPIRED` | Key has expired |
| `USER_WORKSPACE_NOT_FOUND` | Target user is not present in the referenced workspace |

**Section sources**
- [query/entry/rest.rs:67-177](file://rust/crates/server/src/query/entry/rest.rs#L67-L177)
- [metadata/api/errors.rs:12-109](file://rust/crates/server/src/metadata/api/errors.rs#L12-L109)
- [metadata/api/errors.rs:110-179](file://rust/crates/server/src/metadata/api/errors.rs#L110-L179)
- [api_keys.rs:58-132](file://rust/crates/server/src/auth/api_keys.rs#L58-L132)
- [tools/e2e/workspace-lifecycle.inc.sh:31-57](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L31-L57)

## Caching and Compression
### Static Asset Caching
Frontend assets served directly by the server router are cached aggressively:

| Asset category | Cache policy |
|---|---|
| Static files under the frontend distribution | `public, max-age=31536000, immutable` |
| Route fallback HTML | `no-cache` |

Content types are inferred from path extensions, covering HTML, JavaScript, CSS, WebAssembly, SVG, PNG, favicon icons, JSON, and WOFF2 fonts.

### API Responses
The root router applies compression with both Brotli and gzip enabled. There is no explicit cache-control strategy for `/rest`, `/metadata`, or `/graphql` JSON responses in the router shown here, so callers should rely on standard HTTP semantics rather than assuming long-lived caching.

**Section sources**
- [routes/mod.rs:41-131](file://rust/crates/server/src/routes/mod.rs#L41-L131)

## Rate Limiting Notes
No rate limiting is visible in the core router, REST endpoint, metadata handler, auth routes, or workspace lifecycle handlers examined for this document. Therefore, this guide does not prescribe rate limit headers or status codes for the base Nudge server. If a reverse proxy such as a load balancer or ingress controller enforces limits, those responses will originate upstream rather than from the application code reviewed here.

**Section sources**
- [routes/mod.rs:17-40](file://rust/crates/server/src/routes/mod.rs#L17-L40)
- [query/entry/rest.rs:37-283](file://rust/crates/server/src/query/entry/rest.rs#L37-L283)
- [metadata/api/handlers.rs:42-181](file://rust/crates/server/src/metadata/api/handlers.rs#L42-L181)
- [auth/routes.rs:18-30](file://rust/crates/server/src/auth/routes.rs#L18-L30)

## Practical Workflows

### Workflow 1: Search and Paginate People
Goal: Find people whose first name begins with a given substring, sort them, and load related company data.

Steps:

1. Authenticate through `/auth/sign-up` or `/auth/login-token` and exchange for a Bearer token.
2. Call the list endpoint with:
   - `filter=name.firstName[ilike]:A%`
   - `order_by=name.firstName[AscNullsLast]`
   - `depth=1`
   - `limit=60`
3. Use the response’s page info and cursor for pagination if the total exceeds the limit.
4. Apply `fields=id,name,company` to reduce payload size when all fields are not needed.

Response envelope contains an array of people plus count and pagination metadata.

**Section sources**
- [tools/e2e/rest.inc.sh:27-40](file://rust/tools/e2e/rest.inc.sh#L27-L40)
- [query/entry/rest.rs:326-370](file://rust/crates/server/src/query/entry/rest.rs#L326-L370)

### Workflow 2: Create and Update a Person
Goal: Insert a record, confirm creation, then perform a targeted partial update.

Steps:

1. POST `/rest/people` with `data` holding the desired name composite and job title.
2. Receive `createPerson` wrapping the new record.
3. Patch the same record ID with a small `data` object containing only changed fields.
4. Confirm the server responds with `updatePerson` and reflected changes.

**Section sources**
- [tools/e2e/rest.inc.sh:41-74](file://rust/tools/e2e/rest.inc.sh#L41-L74)

### Workflow 3: Delete and Restore Records
Goal: Soft-delete a person, hide it from normal queries, permanently destroy another, and restore one earlier deleted record.

Key rules:

| Action | Method | Query parameters | Response envelope |
|---|---|---|---|
| Soft delete | DELETE | Default | `deletePerson` |
| Destroy permanently | DELETE | `soft_delete=false` | `deletePerson` |
| Restore | PATCH | Path suffix `/restore` | `restorePerson` |

Soft-deleted records do not appear in normal lookups; hard deletion removes them.

**Section sources**
- [tools/e2e/rest.inc.sh:75-113](file://rust/tools/e2e/rest.inc.sh#L75-L113)
- [query/entry/rest.rs:306-365](file://rust/crates/server/src/query/entry/rest.rs#L306-L365)

### Workflow 4: Manage a Workspace
Goal: Create a second workspace, activate it, obtain roles, and issue API keys for programmatic access.

Steps:

1. POST `/auth/workspace` with `displayName` and `subdomain`.
2. Exchange the returned login token for access tokens through `/auth/tokens`.
3. GET `/auth/me` to confirm the workspace is active.
4. GET `/auth/roles` to enumerate available roles.
5. POST `/auth/workspace/activate` if roles are not seeded.
6. Create an API key with a valid `roleId` and expiration time.
7. Mint an API key token and use it for restricted or external integrations.

**Section sources**
- [tools/e2e/workspace-lifecycle.inc.sh:12-145](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L12-L145)
- [api_keys.rs:202-264](file://rust/crates/server/src/auth/api_keys.rs#L202-L264)

## Troubleshooting Guide

### Common REST Failures

| Symptom | Likely cause | Recommended fix |
|---|---|---|
| 400 with invalid filter | Malformed DSL or missing brackets | Use documented syntax such as `field[op]:value`; avoid unsupported comparators |
| 400 with invalid limit | Non-integer or missing value | Pass a positive integer |
| 400 with unknown object | Wrong plural object name | Check current workspace metadata through GraphQL or metadata endpoints |
| 404 for a record | Deleted, destroyed, or nonexistent ID | Verify existence and remember default soft delete behavior |
| 405 | Wrong HTTP method | List and create use POST, patch is partial update, delete is removal |
| 401 | Missing, expired, or MCP-only token | Ensure Bearer token has a workspace context |
| 403 | Insufficient workspace or object permissions | Check role assignment and workspace lifecycle state |
| 500 | Internal server error or unexpected dependency failure | Retry with backoff and inspect server logs |

### Metadata Mutations Troubleshooting
When metadata creation or evolution fails:

1. Check whether the error is a GraphQL validation error or a user-input shape error.
2. Look for `METADATA_VALIDATION_FAILED` when build or migration logic reports problems.
3. Inspect the `extensions` object for subcodes, per-metadata failure summaries, and total error counts.
4. Validate that referenced objects, fields, indices, and selectors refer to existing entities in the current workspace schema.

### Authentication Troubleshooting
- Unauthenticated REST calls fail with 401.
- Agent/MCP tokens are rejected by the general REST endpoint.
- API keys cannot impersonate users.
- Signed-out session flows clear the `twenty-session` cookie and expect appropriate Origin headers during cookie-based workspace creation.

**Section sources**
- [tools/e2e/rest.inc.sh:114-132](file://rust/tools/e2e/rest.inc.sh#L114-L132)
- [tools/e2e/workspace-lifecycle.inc.sh:89-145](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L89-L145)
- [metadata/api/errors.rs:12-179](file://rust/crates/server/src/metadata/api/errors.rs#L12-L179)
- [query/entry/rest.rs:209-283](file://rust/crates/server/src/query/entry/rest.rs#L209-L283)

## Conclusion
Nudge’s HTTP surface separates concerns across four main namespaces:

- `/healthz` provides infrastructure readiness.
- `/auth/*` manages identities, sessions, workspaces, roles, API keys, impersonation, and SSO integration.
- `/metadata/*` evolves the dynamic CRM schema through a structured, projection-capable handler.
- `/rest/*` exposes pragmatic record CRUD with a strict filter DSL, directional sorting, depth-controlled relations, cursor pagination, grouping, and safe destruction controls.

Clients should authenticate using Bearer access tokens for automation and workspace-scoped API keys where session cookies are unavailable, treat object names as dynamic, validate filters and order expressions against the documented grammar, and handle the distinct error formats used by REST and metadata endpoints. The system emphasizes deterministic schema evolution, workspace isolation, and readable error codes rather than opaque generic failures.