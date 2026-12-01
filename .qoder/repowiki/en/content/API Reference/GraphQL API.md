# GraphQL API

<cite>
**Referenced Files in This Document**
- [routes/mod.rs](file://rust/crates/server/src/routes/mod.rs)
- [query/graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [graphql.rs](file://rust/crates/server/src/metadata/api/graphql.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [errors.rs](file://rust/crates/server/src/metadata/api/errors.rs)
- [auth/middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [definitions.rs](file://rust/crates/server/src/standard_objects/definitions.rs)
- [capture-reference-wire.mjs](file://rust/tools/capture-reference-wire.mjs)
- [nudge-people-wire-2026-11-30.json](file://rust/parity/ui/nudge-people-wire-2026-11-30.json)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Endpoint and Protocol](#endpoint-and-protocol)
3. [Authentication](#authentication)
4. [Public Unauthenticated Mutations](#public-unauthenticated-mutations)
5. [Query, Mutation, and Subscription Syntax](#query-mutation-and-subscription-syntax)
6. [Dynamic Object Schema Discovery](#dynamic-object-schema-discovery)
7. [Standard Object Operations](#standard-object-operations)
8. [Filtering, Ordering, Pagination, and Aggregation](#filtering-ordering-pagination-and-aggregation)
9. [Request and Response Formats](#request-and-response-formats)
10. [Error Handling](#error-handling)
11. [Performance and Optimization](#performance-and-optimization)
12. [Troubleshooting](#troubleshooting)
13. [Conclusion](#conclusion)

## Introduction
This document describes Nudge’s dynamically generated GraphQL API. The schema is not a fixed hand-written contract for record data; it is derived from workspace metadata such as people, companies, deals, views, fields, indexes, webhooks, event streams, page layouts, validation rules, commands, and standard object definitions. Clients query dynamic records through workspace-rooted operations while still receiving an introspection-compatible shape that can be used to discover available types and operations at runtime.

At a high level:
- Workspace record mutations and queries go through the `/graphql` endpoint.
- Public identity-related workspaces and login flows are exposed by unauthenticated root fields under `/metadata`, specifically `signIn` and `getAuthTokensFromLoginToken`.
- Authentication of normal requests is performed with either `Session-Cookie` or `Authorization: Bearer`.
- Dynamic records are accessed through generic object queries and mutations.
- Introspection is supported so clients can discover available object metadata.
- Subscription operations are parsed and recognized for the event-stream model implemented elsewhere in this codebase.

The parity wire capture harness was extended so that UI-driven captures include `/graphql` requests alongside `/metadata` and `/rest/`; this matters because the measured sign-in flow performs FindManyPeople calls against the core GraphQL endpoint before completing authentication.

**Section sources**
- [capture-reference-wire.mjs:95-110](file://rust/tools/capture-reference-wire.mjs#L95-L110)
- [nudge-people-wire-2026-11-30.json:31-46](file://rust/parity/ui/nudge-people-wire-2026-11-30.json#L31-L46)

## Endpoint and Protocol
Nudge exposes two primary entry points relevant to client interactions:

| Route | Method | Purpose |
|---|---|---|
| `/graphql` | POST | Executes JSON or plain GraphQL requests subject to authentication and request size limits |
| `/graphql` | GET | Executes a query using URL parameters; variables must be valid JSON when provided |
| `/metadata` (selected roots) | POST / GET | Exposes public identity operations such as workspace discovery and login-token exchange without requiring a prior session |

The HTTP router registers GraphQL under `/graphql`, where the handler itself serves route `/` on that nested scope. Public mutation roots `signIn`, `getAuthTokensFromLoginToken`, and workspace data discovery are handled separately through `dispatch_public` and classified as public workspace root fields.

```mermaid
graph TB
  Client["Client Application"] --> Router["HTTP Router"]
  Router --> GraphqlEndpoint["GraphQL Endpoint<br/>POST /graphql, GET /graphql"]
  Router --> MetadataEndpoint["Metadata Endpoint<br/>Public Roots Only"]
  GraphqlEndpoint --> Auth["Authenticated Request Context"]
  GraphqlEndpoint --> Parser["GraphQL Request Parser"]
  GraphqlEndpoint --> Dispatcher["Operation Dispatcher"]
  Dispatcher --> Data["Metadata and Query Execution Layer"]
  MetadataEndpoint --> PublicDispatch["Public Dispatch<br/>signIn, getAuthTokensFromLoginToken,<br/>getPublicWorkspaceDataByDomain"]
  PublicDispatch --> WorkspaceDiscovery["Workspace Label Resolution"]
  PublicDispatch --> LoginFlow["Login Token Exchange"]
```

**Diagram sources**
- [routes/mod.rs:31-31](file://rust/crates/server/src/routes/mod.rs#L31-L31)
- [query/graphql.rs:63-81](file://rust/crates/server/src/query/entry/graphql.rs#L63-L81)
- [handlers.rs:1280-1326](file://rust/crates/server/src/metadata/api/handlers.rs#L1280-L1326)

Key behaviors enforced by the GraphQL endpoint:
- Maximum request body size is `MAX_BODY_BYTES`.
- POST accepts either `application/json` or `application/graphql`.
- GET reads `query`, `operationName`, and `variables` from query parameters.
- Anonymous MCP agent tokens are rejected.
- A request without a usable workspace identifier returns a forbidden response.
- Mixing core and workspace root queries in the same request is rejected.

Public roots bypass ordinary authentication but validate their own inputs. For example, wrong passwords and missing email accounts use unauthenticated semantics rather than leaking user existence, while token exchange validates both the JWT payload and the request origin.

**Section sources**
- [query/graphql.rs:63-151](file://rust/crates/server/src/query/entry/graphql.rs#L63-L151)
- [handlers.rs:1280-1326](file://rust/crates/server/src/metadata/api/handlers.rs#L1280-L1326)

## Authentication
Normal workspace GraphQL requests depend on an authenticated application context established before parsing proceeds. Public identity routes do not require a session; instead, they perform their own validation.

### Supported Headers and Cookies for Normal Requests
| Header or mechanism | Purpose | Notes |
|---|---|---|
| `Session-Cookie` | Identifies a logged-in user session | Used when running in normal browser-like flows |
| `Authorization: Bearer <token>` | Authenticates programmatic access | Requires the bearer scheme; unsupported token types return a forbidden error |

### How Authentication Is Applied
1. The GraphQL handler converts the incoming HTTP request into parts and asks the authentication layer to produce an auth context.
2. Authentication failures are translated into GraphQL errors with appropriate sub-codes and user-friendly messages.
3. A successful request must resolve to a `workspace_id`; otherwise, the operation is treated as forbidden because the workspace scope cannot be determined.
4. Agent-token-based requests intended only for MCP are explicitly rejected.

### Authenticated Error Responses
When the underlying authentication system fails, the GraphQL endpoint translates some well-known codes:

| Source auth code | GraphQL behavior |
|---|---|
| `UNAUTHENTICATED` | Returns an unauthenticated GraphQL error with a friendly message |
| `USER_NOT_FOUND` | Returns an unauthenticated GraphQL error |
| `WORKSPACE_NOT_FOUND` | Returns an unauthenticated GraphQL error |
| `FORBIDDEN_EXCEPTION` | Returns a forbidden GraphQL error |
| `INVALID_JWT_TOKEN_TYPE` | Returns a forbidden GraphQL error |
| `USER_ALREADY_EXISTS` | Returns a forbidden GraphQL error |
| `INVALID_INPUT` | Returns a user-input error |
| Other codes | Usually mapped to internal error responses with sub-code metadata |

**Section sources**
- [auth/middleware.rs:136-136](file://rust/crates/server/src/auth/middleware.rs#L136-L136)
- [query/graphql.rs:118-147](file://rust/crates/server/src/query/entry/graphql.rs#L118-L147)
- [query/graphql.rs:284-331](file://rust/crates/server/src/query/entry/graphql.rs#L284-L331)

## Public Unauthenticated Mutations
Nudge adds two new public GraphQL mutation roots on `/metadata`. These operations do not require a normal authenticated session and are dispatched through `dispatch_public`, which recognizes them together with the existing `getPublicWorkspaceDataByDomain` root.

### Root Identification
| Root field name | Public? | Authentication requirement |
|---|---:|---|
| `getPublicWorkspaceDataByDomain` | Yes | None |
| `signIn` | Yes | None |
| `getAuthTokensFromLoginToken` | Yes | None, but validates token and origin |
| All other metadata roots | No | Normal workspace authentication applies |

### signIn(email, password)
`signIn` accepts:

| Argument | Type | Required | Behavior |
|---|---:|---:|---|
| `email` | string | Yes | Non-whitespace-normalized email used to look up the active user and their memberships |
| `password` | string | Yes | Cleartext password compared against stored hash |

It resolves the email, verifies whether the user exists, finds all associated workspaces, and issues per-workspace login tokens where enabled. It also returns a workspace-agnostic access token pair.

For each workspace membership:
- If password authentication is enabled for the workspace, a login token is issued through the existing authentication service.
- If the workspace forbids credential-based login, no per-workspace token is returned.
- Workspaces are ordered by creation time and ID.

The mutation returns:

| Field | Meaning |
|---|---|
| `tokens.accessOrWorkspaceAgnosticToken.token` | Workspace-agnostic access token |
| `tokens.accessOrWorkspaceAgnosticToken.expiresAt` | Access token expiration |
| `tokens.refreshToken.token` | Workspace-agnostic refresh token |
| `tokens.refreshToken.expiresAt` | Refresh token expiration |
| `availableWorkspaces.availableWorkspacesForSignIn` | List of matched workspaces, including optional `loginToken` |
| `availableWorkspaces.availableWorkspacesForSignUp` | Empty list |

Invalid or empty emails and passwords produce a user-input error. Wrong passwords for users without any workspace membership return unauthenticated semantics through the shared password validator, including email verification constraints when required.

```mermaid
flowchart TD
  Input["signIn(email, password)"] --> Normalize["Normalize Email"]
  Normalize --> LookupUser["Lookup Active User"]
  LookupUser --> Memberships["Find Associated Workspaces"]
  Memberships --> ForEach{"Password Auth Enabled?"}
  ForEach -->|Yes| IssueToken["Issue Per-Workspace Login Token"]
  ForEach -->|No| SkipToken["Skip Per-Workspace Token"]
  IssueToken --> BuildResponse["Build Available Workspaces"]
  SkipToken --> BuildResponse
  BuildResponse --> IssueTokens["Issue Workspace-Agnostic Access + Refresh Tokens"]
  IssueTokens --> Return["Return tokens + availableWorkspaces"]
```

**Diagram sources**
- [handlers.rs:1454-1579](file://rust/crates/server/src/metadata/api/handlers.rs#L1454-L1579)
- [handlers.rs:1581-1619](file://rust/crates/server/src/metadata/api/handlers.rs#L1581-L1619)

### getAuthTokensFromLoginToken(loginToken, origin)
`getAuthTokensFromLoginToken` exchanges a per-workspace login token for the same kind of access-or-refresh token pair produced after normal successful login.

| Argument | Type | Required | Behavior |
|---|---:|---:|---|
| `loginToken` | string | Yes | Must be non-whitespace and decode as a typed login JWT containing a `workspaceId` claim |
| `origin` | string | Optional | Request origin extracted from the calling environment; bare hosts such as local addresses are accepted, foreign subdomains are rejected |

The operation:
1. Validates that `loginToken` is present.
2. Verifies the JWT and extracts the workspace identifier from its payload.
3. Extracts a hostname from `origin` before validating the request against the workspace's subdomain or custom domain.
4. Calls the existing authentication service to convert the login token into access and refresh tokens.

Origin handling follows these rules:
- Localhost, IPv4/IPv6 addresses, and bare hosts are considered safe and always pass.
- A hostname whose first label starts with `ws-` is treated as a workspace subdomain match.
- Any other hostname is treated as a potential custom domain match.
- A foreign subdomain or mismatched custom domain returns `UNAUTHENTICATED` via the auth translation path rather than exposing private workspace details.

```mermaid
sequenceDiagram
  participant C as "Client"
  participant M as "/metadata dispatch_public"
  participant V as "JWT Validator"
  participant W as "Workspace Database Lookup"
  participant A as "Auth Service"

  C->>M: "getAuthTokensFromLoginToken(loginToken, origin)"
  M->>V: "Verify login JWT and extract workspaceId"
  V-->>M: "Workspace UUID"
  M->>W: "Validate origin against workspace.subdomain or customDomain"
  W-->>M: "Allow if localhost/ip/bare host or matching label"
  M->>A: "Exchange login token for access + refresh tokens"
  A-->>M: "Token pair"
  M-->>C: "tokens.accessOrWorkspaceAgnosticToken + refreshToken"
```

**Diagram sources**
- [handlers.rs:1581-1619](file://rust/crates/server/src/metadata/api/handlers.rs#L1581-L1619)
- [handlers.rs:1620-1666](file://rust/crates/server/src/metadata/api/handlers.rs#L1620-L1666)

### Example: Complete Sign-In Through Public Routes

```graphql
mutation signIn {
  signIn(email: "probe@local.test", password: "Probe12345!") {
    tokens {
      accessOrWorkspaceAgnosticToken {
        token
        expiresAt
      }
      refreshToken {
        token
        expiresAt
      }
    }
    availableWorkspaces {
      availableWorkspacesForSignIn {
        id
        displayName
        loginToken
      }
    }
  }
}
```

A successful response includes workspace-agnostic tokens and one workspace entry with an optional `loginToken` depending on whether password authentication is enabled for that workspace. The parity wire capture records a representative call from a headless UI flow:

```json
{
  "url": ".../metadata/signIn",
  "method": "POST",
  "postData": "{\"query\":\"mutation signIn { signIn(email: \\\"probe@local.test\\\", password: \\\"Probe12345!\\\") { availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }\",\"variables\":{},\"operationName\":\"signIn\"}",
  "operationName": "signIn"
}
```

After obtaining a valid login token and a compatible origin, the second step exchanges it for access tokens:

```graphql
mutation getAuthTokensFromLoginToken {
  getAuthTokensFromLoginToken(loginToken: "<issued-login-token>", origin: "http://127.0.0.1:3040") {
    tokens {
      accessOrWorkspaceAgnosticToken {
        token
        expiresAt
      }
      refreshToken {
        token
        expiresAt
      }
    }
  }
}
```

Foreign subdomains such as `http://ws-foreign.nudge.example:3040` intentionally fail. Bare localhost-style origins are accepted.

**Section sources**
- [handlers.rs:1288-1326](file://rust/crates/server/src/metadata/api/handlers.rs#L1288-L1326)
- [handlers.rs:1280-1326](file://rust/crates/server/src/metadata/api/handlers.rs#L1280-L1326)
- [handlers.rs:1328-1353](file://rust/crates/server/src/metadata/api/handlers.rs#L1328-L1353)
- [handlers.rs:1454-1579](file://rust/crates/server/src/metadata/api/handlers.rs#L1454-L1579)
- [handlers.rs:1581-1666](file://rust/crates/server/src/metadata/api/handlers.rs#L1581-L1666)
- [nudge-people-wire-2026-11-30.json:31-46](file://rust/parity/ui/nudge-people-wire-2026-11-30.json#L31-L46)

## Query, Mutation, and Subscription Syntax
Nudge includes its own lightweight GraphQL parser rather than relying exclusively on a full external execution engine. It recognizes three operation kinds:

| Operation kind | Use case | Example shape |
|---|---|---|
| `query` | Read-only workspace or core operations | `{ objects { edges { node { id } } } }` |
| `mutation` | Create, update, delete, index, webhook, view, event stream, metadata, and identity operations | `mutation { createOneObject(input: {...}) { id } }` |
| `subscription` | Real-time event subscriptions for streaming updates | `subscription OnEventSubscription($eventStreamId: String!) { onEventSubscription(eventStreamId: $eventStreamId) { eventStreamId } }` |

### Parsed Document Model
Internally, the parser produces:
- `ParsedDocument`: top-level container containing operations and fragments.
- `ParsedOperation`: operation kind, optional name, and root field selection.
- `FieldSelection`: aliased names, arguments, nested selections, fragment spreads, and source location information.
- `ExecutionRequest`: parsed document plus optional operation name and variables.

### Fragment and Variable Support
- Named fragments are expanded.
- Inline fragment spreads are supported.
- Variables support default values.
- Unknown variable references produce validation errors.
- Too-nested fragment spreads are rejected.

```mermaid
flowchart TD
  Body["GraphQL Request Body"] --> Parse["Parse Request and Variables"]
  Parse --> Select["Select Operation"]
  Select --> Validate["Validate Field Count and Names"]
  Validate --> Classify["Classify Root Field<br/>Core / Workspace / Public Metadata / Introspection"]
  Classify --> Core["Core Operations"]
  Classify --> Workspace["Workspace Operations"]
  Classify --> PublicMetadata["Public Metadata Operations"]
  Classify --> Introspection["Introspection Value"]
  Workspace --> Project["Project Selected Fields"]
  Core --> Project
  PublicMetadata --> Project
  Introspection --> Response["JSON Response"]
  Project --> Response
```

**Diagram sources**
- [graphql.rs:17-66](file://rust/crates/server/src/metadata/api/graphql.rs#L17-L66)
- [graphql.rs:79-172](file://rust/crates/server/src/metadata/api/graphql.rs#L79-L172)
- [handlers.rs:1280-1326](file://rust/crates/server/src/metadata/api/handlers.rs#L1280-L1326)

**Section sources**
- [graphql.rs:17-66](file://rust/crates/server/src/metadata/api/graphql.rs#L17-L66)
- [graphql.rs:68-180](file://rust/crates/server/src/metadata/api/graphql.rs#L68-L180)
- [graphql.rs:364-466](file://rust/crates/server/src/metadata/api/graphql.rs#L364-L466)
- [graphql.rs:519-776](file://rust/crates/server/src/metadata/api/graphql.rs#L519-L776)
- [graphql.rs:778-889](file://rust/crates/server/src/metadata/api/graphql.rs#L778-L889)

## Dynamic Object Schema Discovery
Nudge does not ship a static GraphQL schema definition file for record data. Instead, it builds a workspace schema dynamically from metadata.

### What Can Be Discovered
Through introspection:
- Available root operations.
- Object metadata definitions.
- Field metadata.
- Index metadata.
- Views and view components (fields, filters, sorts).
- Command menu items.
- Webhook definitions and lifecycle mutations.
- Event-stream registration mutations.
- Page layouts and command metadata.
- Validation rule operations.

### How Discovery Works
1. The request is authenticated and the workspace ID is resolved.
2. Flat metadata maps are loaded for the workspace.
3. A workspace schema builder constructs the dynamic representation.
4. Root fields classified as introspection operations are evaluated directly.
5. Workspace operations are delegated to the workspace execution pipeline.
6. Results are projected against selected fields.

### Standard Object Definitions
Standard objects such as company-related records exist as structured definitions in the standard objects module. Test coverage shows generic mutations like `createOneObject`, `updateOneObject`, `deleteOneObject`, and `updateManyObjects`. Generic record collection queries use patterns such as `objects` returning paginated structures like `edges` and `node`.

Because the schema is constructed from metadata, exact object names depend on how the workspace defines or ships standard objects. For example, the standard object definitions include company-related structure; other standard domain objects may follow a similar pattern but should be discovered at runtime if their GraphQL exposure varies across versions or deployments.

```mermaid
sequenceDiagram
  participant C as "Client"
  participant G as "GraphQL Handler"
  participant F as "Flat Metadata Maps"
  participant S as "Workspace Schema"
  participant D as "Dispatcher"

  C->>G: "Introspection or metadata query"
  G->>F: "Load flat workspace metadata"
  F-->>G: "Maps of objects, fields, indexes, views"
  G->>S: "Build workspace schema"
  S-->>G: "Dynamic type information"
  G->>D: "Dispatch discovery operation"
  D-->>G: "Schema projection value"
  G-->>C: "Introspection response"
```

**Diagram sources**
- [query/graphql.rs:169-242](file://rust/crates/server/src/query/entry/graphql.rs#L169-L242)
- [handlers.rs:69-156](file://rust/crates/server/src/metadata/api/handlers.rs#L69-L156)

**Section sources**
- [query/graphql.rs:169-242](file://rust/crates/server/src/query/entry/graphql.rs#L169-L242)
- [handlers.rs:69-156](file://rust/crates/server/src/metadata/api/handlers.rs#L69-L156)
- [definitions.rs:15137-15520](file://rust/crates/server/src/standard_objects/definitions.rs#L15137-L15520)

## Standard Object Operations
Nudge uses a consistent generic operation set for working with object records. This allows the API to scale to dynamically defined objects instead of requiring hard-coded operations per domain entity.

### Generic Record Operations
| Operation family | Purpose | Typical input argument |
|---|---|---|
| Find many records | List records with filtering, ordering, pagination | Commonly named filter-like argument for querying collections |
| Find one record | Get a single matching record | Usually identifies object metadata or record key |
| Create one record | Insert a new object | `input` describing the object payload |
| Update one record | Modify an existing object | `input` including an identifier and changed fields |
| Update many records | Bulk update matched records | `input` plus filtering criteria and change payload |
| Delete one record | Remove a record | `input` identifying the record |
| Search | Run search-oriented queries | Search-specific input arguments |
| Merge many | Perform bulk merge operations | Merge-specific input and configuration |

### Mutation Handlers Exposed Through the Metadata Dispatcher
The metadata dispatcher recognizes these root mutation names:
- `createOneObject`
- `updateOneObject`
- `updateManyObjects`
- `deleteOneObject`
- `createOneField` / `createFieldMetadata`
- `updateOneField` / `updateFieldMetadata`
- `deleteOneField` / `deleteFieldMetadata`
- `createOneIndex`
- `deleteOneIndex`
- `validationRules`, `validationRulesReadingField`, `createValidationRule`, `updateValidationRule`, `deleteValidationRule`
- `createWebhook`, `updateWebhook`, `deleteWebhook`
- `createView`, `updateView`, `destroyView`
- View field, filter, group, sort, and field group mutations
- Command menu item listing
- `addQueryToEventStream`, `removeQueryFromEventStream`
- Page layout discovery and record form page layout queries

This means client code typically sends typed-looking inputs such as `{ input: { ... } }` to these mutations, where the inner object varies by operation.

### Query Handlers Exposed Through the Metadata Dispatcher
The metadata dispatcher supports these read operations:
- `objects`
- `fields`
- `views`, `getViews`, `getView`
- `viewFields`, `getViewFields`, `getViewField`
- `viewFilters`, `getViewFilters`, `getViewFilter`
- `viewSorts`, `getViewSorts`, `getViewSort`
- `viewGroups`, `getViewGroups`, `viewGroup`
- `commandMenuItems`
- `object`
- `field`
- `currentUser`
- `getPageLayouts`
- `findAllRecordPageLayouts`
- `findAllRecordFormPageLayouts`

Because these are dispatched through a central handler, their exact output shape is produced by the service and then projected according to the GraphQL selection tree.

```mermaid
classDiagram
  class GraphqlParser {
    +parse_request()
    +select_operation()
    +supported_operations
  }

  class Dispatcher {
    +dispatch()
    +supports_core_queries()
    +supports_workspace_queries()
    +is_public_metadata_root_field()
  }

  class RecordMutations {
    +create_one_object()
    +update_one_object()
    +update_many_objects()
    +delete_one_object()
  }

  class RecordQueries {
    +list_objects()
    +list_fields()
    +get_object()
    +list_views()
    +list_view_components()
  }

  GraphqlParser --> Dispatcher : "Selected operation"
  Dispatcher --> RecordMutations : "Mutation handlers"
  Dispatcher --> RecordQueries : "Query handlers"
```

**Diagram sources**
- [graphql.rs:17-66](file://rust/crates/server/src/metadata/api/graphql.rs#L17-L66)
- [handlers.rs:69-156](file://rust/crates/server/src/metadata/api/handlers.rs#L69-L156)

**Section sources**
- [handlers.rs:69-156](file://rust/crates/server/src/metadata/api/handlers.rs#L69-L156)
- [handlers.rs:1288-1353](file://rust/crates/server/src/metadata/api/handlers.rs#L1288-L1353)
- [query/graphql.rs:200-242](file://rust/crates/server/src/query/entry/graphql.rs#L200-L242)

## Filtering, Ordering, Pagination, and Aggregation
While the schema is dynamic, the runner layer provides consistent primitives for finding records and shaping results.

### Filtering
Filtering is modeled around structured input passed into generic find operations. Evidence covers cases such as filtering by active status and operator-based conditions. Typical usage appears as a filter object, possibly inside an `input` argument.

Common characteristics inferred from the implementation:
- Filter values can contain operators such as equality checks.
- Boolean filters, string comparisons, relation filters, and composite filters are represented through structured metadata-driven arguments.
- Validation errors distinguish invalid filter input from missing permissions or missing records.

### Ordering
Records can be ordered using ordering arguments. Evidence includes tests for null-safe ordering and order-by pagination.

### Pagination
Pagination commonly uses cursors:
- Cursor encoding is present in the GraphQL layer.
- Pagination helpers reference first/last cursor arguments.
- Invalid cursors map to specific error codes.

```mermaid
flowchart TD
  Start["Find Many Records"] --> BuildArgs["Build Filter, Order, Cursor Arguments"]
  BuildArgs --> Runner["Query Runner"]
  Runner --> Database["Database and Metadata Layer"]
  Database --> Results["Matched Records"]
  Results --> Paginate{"Has Next Page?"}
  Paginate -->|Yes| ReturnEdge["Return Edge + Cursor"]
  Paginate -->|No| ReturnData["Return Final Page"]
```

**Diagram sources**
- [query/graphql.rs:174-186](file://rust/crates/server/src/query/entry/graphql.rs#L174-L186)

**Section sources**
- [graphql.rs:1094-1104](file://rust/crates/server/src/metadata/api/graphql.rs#L1094-L1104)
- [graphql.rs:1114-1120](file://rust/crates/server/src/metadata/api/graphql.rs#L1114-L1120)
- [query/graphql.rs:67-71](file://rust/crates/server/src/query/entry/graphql.rs#L67-L71)

### Aggregation Capabilities
The runner layer contains aggregation and group-by support. This indicates the backend is capable of aggregating record data through query operations. The exact GraphQL shape for aggregate queries would be exposed by the dynamically built schema and metadata dispatchers.

In practice:
- Clients should request aggregate nodes returned by the dynamic schema.
- Aggregation inputs commonly rely on grouping, metrics, and optionally timezone-aware date fields.
- Missing timezone or invalid aggregation input is mapped to user-friendly errors.

**Section sources**
- [handlers.rs:69-156](file://rust/crates/server/src/metadata/api/handlers.rs#L69-L156)

## Request and Response Formats

### POST Requests
Two POST content types are accepted:

| Content type | Expected payload |
|---|---|
| `application/graphql` | Raw GraphQL query string |
| `application/json` | GraphQL request body object |

#### GraphQL JSON Request Body
| Property | Type | Required | Description |
|---|---:|---:|---|
| `query` | string | No | GraphQL query, mutation, or subscription |
| `operationName` | string | Conditional | Required only when multiple operations are present |
| `variables` | object | Optional | Typed variables referenced by `$name` |
| `extensions` | object | Optional | Reserved extension payload |

A non-object `variables` value is rejected during parsing.

### GET Requests
| Parameter | Type | Description |
|---|---|---|
| `query` | string | GraphQL query string |
| `operationName` | string | Target operation name |
| `variables` | JSON string | JSON-encoded variable map |

GET mode automatically wraps query parameters into a GraphQL JSON request and executes them through the same handler.

### Response Format
Successful or partially successful responses follow the conventional GraphQL JSON format:

| Field | Description |
|---|---|
| `data` | Top-level operation result when successful |
| `errors` | Array of error objects when errors occur |

When a field-level error is attached to a known operation root, the response includes both `data` with a `null` target field and `errors`.

### Subscription Messages
Subscriptions are parsed and recognized. The handler recognizes `onEventSubscription` with an `eventStreamId` argument. Subscription implementations beyond parsing are part of the surrounding event/stream infrastructure, so integration notes should be reviewed carefully:

- The GraphQL parser understands subscription operations.
- The handler extracts operation name, arguments, and variable values.
- Production streaming behavior may depend on event stream services rather than only the GraphQL transport layer.

For clients implementing real-time updates:
- Subscribe using the `subscription` keyword.
- Provide an `eventStreamId`.
- Handle partial success and errors according to standard GraphQL semantics.
- Reconnect on failure using an exponential backoff if your client expects persistent connections.

```mermaid
sequenceDiagram
  participant C as "GraphQL Client"
  participant H as "GraphQL Handler"
  participant P as "Parser"
  participant E as "Event Stream Service"

  C->>H: "subscription OnEventSubscription(...) { onEventSubscription(...) }"
  H->>P: "Parse request and select operation"
  P-->>H: "Subscription operation selected"
  H->>E: "Register subscription listener"
  E-->>H: "Event stream events"
  H-->>C: "Subscription payloads"
```

**Diagram sources**
- [graphql.rs:394-394](file://rust/crates/server/src/metadata/api/graphql.rs#L394-L394)
- [graphql.rs:1138-1154](file://rust/crates/server/src/metadata/api/graphql.rs#L1138-L1154)

**Section sources**
- [query/graphql.rs:82-187](file://rust/crates/server/src/query/entry/graphql.rs#L82-L187)
- [graphql.rs:68-180](file://rust/crates/server/src/metadata/api/graphql.rs#L68-L180)
- [graphql.rs:1138-1154](file://rust/crates/server/src/metadata/api/graphql.rs#L1138-L1154)

## Error Handling
Errors are represented as GraphQL error objects and enriched with useful metadata.

### Error Object Shape
| Field | Meaning |
|---|---|
| `message` | Human-readable description |
| `code` | Stable error category code |
| `subCode` | More specific code for callers |
| `extensions` | Optional extra fields, including user-friendly messages |

### Common Error Categories
| Category | Example codes or conditions | Client action |
|---|---|---|
| Parse failure | Empty query string or malformed syntax | Fix GraphQL syntax |
| Validation failure | Missing variables, too-many fragment spreads, multiple unnamed operations | Correct request validation |
| User input error | Invalid arguments, invalid filter, unsupported operator, invalid cursor, required missing field | Repair form input |
| Not found | `RECORD_NOT_FOUND`, workspace/user not found in discovery paths | Verify record identity or workspace visibility |
| Forbidden | Permission denied, editability constraints, email not verified | Check workspace permission model |
| Internal error | Backend problems, unexpected state | Retry with caution and report to administrator |

### Translation of Runner Errors
Runner-layer errors are mapped into user-friendly GraphQL errors:
- Record-not-found errors include a friendly message saying the record does not exist or has been deleted.
- Row-level-security violations indicate a record does not satisfy security constraints.
- Permission-related errors show a friendly “user does not have permission” message.
- Query-input and argument errors identify issues such as invalid cursors, complexity limits, unknown columns, unknown relations, or invalid date-group timezones.

### Public Identity Error Semantics
The public identity route deliberately avoids leaking sensitive user information:
- Wrong passwords and missing email accounts for `signIn` use unauthenticated semantics.
- Some authentication failures map to `EMAIL_NOT_VERIFIED` with a forbidden classification.
- Origin mismatches in `getAuthTokensFromLoginToken` return unauthenticated-style workspace-not-found semantics, protecting workspace identification from unknown callers.

```mermaid
flowchart TD
  Operation["GraphQL Operation"] --> Runner["Query Runner"]
  Operation --> Public["Public Identity Route"]
  Runner --> Code{"Runner Error Code"}
  Code --> NotFound["RECORD_NOT_FOUND"]
  Code --> Security["RLS Violation"]
  Code --> Permission["Permission Denied"]
  Code --> Input["Invalid Input"]
  Code --> Internal["Internal Failure"]
  NotFound --> FriendlyNotFound["User-friendly 'not found' error"]
  Security --> SecurityMessage["User-friendly security message"]
  Permission --> Forbidden["Forbidden error"]
  Input --> UserInput["User-input error"]
  Internal --> ServerError["Internal error"]
  Public --> PublicErrors["Unauthenticated/forbidden semantics"]
```

**Diagram sources**
- [query/graphql.rs:333-461](file://rust/crates/server/src/query/entry/graphql.rs#L333-L461)
- [handlers.rs:1454-1579](file://rust/crates/server/src/metadata/api/handlers.rs#L1454-L1579)
- [handlers.rs:1581-1666](file://rust/crates/server/src/metadata/api/handlers.rs#L1581-L1666)

**Section sources**
- [query/graphql.rs:284-461](file://rust/crates/server/src/query/entry/graphql.rs#L284-L461)
- [graphql.rs:68-101](file://rust/crates/server/src/metadata/api/graphql.rs#L68-L101)
- [graphql.rs:901-967](file://rust/crates/server/src/metadata/api/graphql.rs#L901-L967)

## Performance and Optimization

### Query Complexity Limits
The error mapper treats complexity-related runner codes as user-input or internal errors, indicating that the system enforces query complexity or resource limits rather than accepting unrestricted deep queries.

### Pagination Over Full Scans
Use pagination arguments such as cursors or first/last page controls when scanning large collections. Avoid requesting entire datasets through broad wildcard matches.

### Projection Discipline
Request only the fields you need. The GraphQL layer projects returned values based on the operation’s selection tree, reducing over-fetching while preserving the dynamic schema.

### Separate Core and Workspace Queries
A single request cannot mix core-rooted and workspace-rooted operations. Splitting related work into multiple requests avoids server-side rejection.

### Batch Mutations When Possible
Use bulk mutation endpoints where available:
- `updateManyObjects` for mass updates.
- Merge operations through merge pathways when performing deduplication or reconciliation.

### Cache Strategy Recommendation
Clients should cache immutable metadata such as object definitions, fields, views, indexes, command menu items, and page layouts, and revalidate after write operations. Record data should be refreshed or updated through optimistic updates only when appropriate.

### Reduced Capture Scope
The parity wire capture tool avoids recording arbitrary traffic by filtering URLs. It currently captures:
- `/metadata`
- `/rest/`
- `/graphql`

This keeps captured fixtures focused on API calls relevant to integration testing and parity analysis.

```mermaid
flowchart TD
  Start["Client Request"] --> Size["Check Body Size Limit"]
  Size --> Valid{"Body Valid?"}
  Valid -->|No| Reject["Reject with validation error"]
  Valid -->|Yes| Select["Select Operation"]
  Select --> Mixed{"Mixes Core and Workspace?"}
  Mixed -->|Yes| RejectMix["Reject mixed core/workspace request"]
  Mixed -->|No| Execute["Execute and Project"]
  Execute --> Result["Optimized Response"]
```

**Diagram sources**
- [query/graphql.rs:120-205](file://rust/crates/server/src/query/entry/graphql.rs#L120-L205)

**Section sources**
- [query/graphql.rs:118-205](file://rust/crates/server/src/query/entry/graphql.rs#L118-L205)
- [query/graphql.rs:333-461](file://rust/crates/server/src/query/entry/graphql.rs#L333-L461)
- [capture-reference-wire.mjs:95-110](file://rust/tools/capture-reference-wire.mjs#L95-L110)

## Troubleshooting

### Problem: Authentication Errors
**Symptoms:** Unauthenticated or forbidden GraphQL errors.  
**Likely causes:**
- Missing `Session-Cookie`.
- Missing or malformed `Authorization: Bearer` header.
- Unsupported token type.
- Token restricted to MCP.
- Missing workspace association.

**Resolution:**
- Confirm cookies are sent in browser contexts.
- Confirm bearer tokens are valid and not MCP-only agent tokens.
- Ensure the caller has access to the targeted workspace.

### Problem: Public Identity Routes Return Unauthenticated
**Symptoms:** `signIn` or `getAuthTokensFromLoginToken` returns unauthenticated semantics.  
**Likely causes:**
- Wrong password or missing email account.
- Malformed or expired login JWT.
- Foreign subdomain rejected by `getAuthTokensFromLoginToken`.
- Missing required argument or whitespace-only email.

**Resolution:**
- Use a verified, active account and correct password.
- Validate the login JWT independently when troubleshooting.
- Pass the origin served by a workspace’s actual subdomain, custom domain, `localhost`, a bare IP address, or another bare host acceptable to `origin_hostname`.
- Do not rely on a wrong-password response to enumerate users.

### Problem: “Multiple operations require operation name”
**Cause:** The request contains more than one named or anonymous operation without specifying `operationName`.  
**Resolution:** Either send a single operation or add `operationName`.

### Problem: “Unknown fragment”
**Cause:** Fragment spread refers to a fragment that was never defined.  
**Resolution:** Define the fragment before spreading it, or remove the spread.

### Problem: “Too many nested fragment spreads”
**Cause:** Fragments expand beyond the allowed depth.  
**Resolution:** Reduce nesting or flatten reusable field groups.

### Problem: Invalid or Missing Variables
**Cause:** A variable reference is undefined or variables are supplied as a non-object.  
**Resolution:** Ensure `variables` is a JSON object and all referenced variables are provided.

### Problem: Cannot Find Standard Records
**Cause:** Dynamic schema exposure differs from expectations, or object metadata is inactive or renamed.  
**Resolution:** Run introspection against your workspace to discover available object metadata and current field definitions.

### Problem: Subscription Does Not Deliver Events
**Cause:** Subscription recognition in the parser does not guarantee a long-lived stream implementation in every environment.  
**Resolution:** Verify the surrounding event-stream implementation, event-stream identifiers, and whether the server supports the chosen transport. Inspect subscription operation names and argument shapes from schema discovery.

**Section sources**
- [graphql.rs:182-340](file://rust/crates/server/src/metadata/api/graphql.rs#L182-L340)
- [graphql.rs:901-967](file://rust/crates/server/src/metadata/api/graphql.rs#L901-L967)
- [query/graphql.rs:118-242](file://rust/crates/server/src/query/entry/graphql.rs#L118-L242)
- [handlers.rs:1454-1666](file://rust/crates/server/src/metadata/api/handlers.rs#L1454-L1666)

## Conclusion
Nudge’s GraphQL API is designed around a dynamically generated schema derived from workspace metadata. Clients interact with a stable operational surface—queries, mutations, and subscriptions—while exact object shapes evolve through fields, views, indexes, and standard object definitions. Authentication relies on session cookies or bearer tokens for normal requests, while identity workspaces can discover workspace labels and obtain credentials through the public `signIn` and `getAuthTokensFromLoginToken` roots.

For production use:
- Discover schema at runtime.
- Keep queries minimal and project only required fields.
- Use pagination, filters, and bulk mutations.
- Treat authentication, validation, input, permission, and internal errors distinctly.
- Treat public identity routes as unauthenticated endpoints with strong error-semantics discipline.
- Respect the workspace-label origin check when exchanging login tokens.
- Verify subscription behavior against your deployment’s event-stream implementation.