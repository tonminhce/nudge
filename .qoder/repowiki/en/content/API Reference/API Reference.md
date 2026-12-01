# API Reference

<cite>
**Referenced Files in This Document **
- [README.md](file://README.md)
- [graphql-rest-api.md](file://rust/research/graphql-rest-api.md)
- [query-layer.md](file://rust/research/query-layer.md)
- [data-model.md](file://rust/research/data-model.md)
- [graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [service.rs](file://rust/crates/server/src/metadata/api/service.rs)
- [metadata_graphql.rs](file://rust/crates/server/src/metadata/api/graphql.rs)
- [error.rs](file://rust/crates/core/src/error.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure and API Surface](#project-structure-and-api-surface)
3. [Authentication and Security](#authentication-and-security)
4. [GraphQL API](#graphql-api)
5. [REST API](#rest-api)
6. [WebSocket, SSE, and Real-Time Notifications](#websocket-sse-and-real-time-notifications)
7. [Schema Versioning and Compatibility](#schema-versioning-and-compatibility)
8. [Error Handling](#error-handling)
9. [Client Integration Guidelines](#client-integration-guidelines)
10. [Troubleshooting and Debugging](#troubleshooting-and-debugging)
11. [Conclusion](#conclusion)

## Introduction
Nudge exposes its public interfaces through a single Rust server process backed by Postgres and optional Redis. The documented surface includes:

- A **dynamic GraphQL record API** under `/graphql` that generates per-workspace query and mutation roots from object/field/index metadata.
- A **metadata management API** under the same `/graphql` endpoint for workspace schema changes such as objects, fields, indexes, views, filters, sorts, and webhooks.
- A **clean REST surface** derived from the same dynamic model.
- An instance-level **health endpoint**.
- Authentication flows for passwords, API keys, OIDC/SAML providers, two-factor authentication, sessions, JWTs, and application tokens.

The README states that Nudge provides GraphQL and REST APIs with a dynamically generated schema and cursor pagination, filtering, ordering, grouping, and aggregates. It also describes multi-workspace isolation, roles, permissions down to object/field/row levels, and SSO-backed authentication.

**Section sources**
- [README.md:1-120](file://README.md#L1-L120)

## Project Structure and API Surface
The repository separates shared primitives, a front-end, UI components, and the server crate. The server is where all API routes are implemented:

| Area | Responsibility |
|---|---|
| `rust/crates/core` | Configuration, error types, identifiers consumed across crates |
| `rust/crates/server` | Database migration bootstrap, metadata engine, GraphQL entry points, REST handlers, authentication, events, files, permissions, webhooks |
| `rust/crates/front-core`, `front-app`, `front-ui` | Frontend client runtime and Leptos UI |
| `rust/baseline` | Core Postgres schema baselines |
| `rust/tools/e2e` | Example scripts and assertions for GraphQL, REST, metadata, SSO, auth, and workspace lifecycle |

```mermaid
graph TB
  Client["External Client"]
  Axum["Axum Server"]
  Auth["Authentication Layer"]
  MetadataApi["Metadata GraphQL API"]
  RecordGraphQl["Record GraphQL Endpoint"]
  RestApi["REST Endpoint"]
  Cache["Flat Metadata Cache"]
  Pg["Postgres"]

  Client --> Axum
  Axum --> Auth
  Auth --> MetadataApi
  Auth --> RecordGraphQl
  Auth --> RestApi
  MetadataApi --> Cache
  RecordGraphQl --> Cache
  Cache --> Pg
  RestApi --> Pg
```

**Diagram sources**
- [graphql.rs:25-50](file://rust/crates/server/src/query/entry/graphql.rs#L25-L50)
- [handlers.rs:124-174](file://rust/crates/server/src/metadata/api/handlers.rs#L124-L174)
- [README.md:147-196](file://README.md#L147-L196)

### Entry Points
| Endpoint | Method(s) | Contract |
|---|---:|---|
| `/graphql` | POST, GET | Unified GraphQL entry; classifies each root field as introspection, workspace data, or core metadata, then dispatches accordingly. GET accepts URL-encoded `query`, `operationName`, and JSON-encoded `variables`. |
| `/healthz` | GET | Instance health probe configured during wave 1 of the roadmap. |

**Section sources**
- [graphql.rs:52-75](file://rust/crates/server/src/query/entry/graphql.rs#L52-L75)
- [README.md:89-112](file://README.md#L89-L112)

## Authentication and Security
Authentication determines which workspace, principal, and permission context a request carries into the metadata and record layers.

### Supported Methods
- Session-based browser authentication using cookies.
- Bearer tokens from JWT access tokens.
- API keys scoped to a workspace.
- Application tokens for server-to-server or automation integrations.
- OIDC-compatible identity providers including Google and Microsoft, plus generic OIDC and SAML.
- Two-factor authentication and password reset.
- Impersonation contexts where permitted.

### How Tokens Are Accepted
The record GraphQL handler rejects agent-scoped tokens on the normal GraphQL data path because agent tokens are intended for MCP usage. Workspace resolution comes from the authenticated token payload rather than from host or origin headers. If no workspace can be resolved, the endpoint returns an unauthenticated-like response carrying a sub-code indicating the workspace was not defined.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Server as "Axum Server"
  participant Auth as "Auth Context"
  participant Cache as "Flat Maps Cache"
  participant Runner as "Query Runner"

  Client->>Server: "POST /graphql"
  Server->>Auth: "Extract bearer/session token"
  Auth-->>Server: "workspace_id, user id, permissions"
  Server->>Cache: "Load flat object/field/index maps"
  Cache-->>Server: "FlatWorkspaceMaps"
  Server->>Runner: "Classify root field and execute"
  Runner-->>Server: "Projected GraphQL result or error"
  Server-->>Client: "200 JSON{data...errors}"
```

**Diagram sources**
- [graphql.rs:77-140](file://rust/crates/server/src/query/entry/graphql.rs#L77-L140)
- [graphql.rs:374-428](file://rust/crates/server/src/query/entry/graphql.rs#L374-L428)

### HTTP Headers and Clients
- Use a bearer authorization header when authenticating automated clients.
- Browser-based flows use cookie sessions with CSRF checks against unsafe methods.
- Locale negotiation uses the request locale, the `x-locale` header for search-specific operations, and the authenticated user’s workspace locale preference when available.

### Rate Limiting and Quotas
The upstream research documents concepts such as API request speed limits, usage limits, and quota exhaustion codes. These mechanisms are present in the referenced product design and should be considered when integrating clients, although their exact deployment knobs are configuration- and environment-driven.

**Section sources**
- [graphql.rs:97-136](file://rust/crates/server/src/query/entry/graphql.rs#L97-L136)
- [graphql.rs:374-414](file://rust/crates/server/src/query/entry/graphql.rs#L374-L414)
- [graphql.rs:574-657](file://rust/crates/server/src/query/entry/graphql.rs#L574-L657)
- [graphql-rest-api.md:120-194](file://rust/research/graphql-rest-api.md#L120-L194)
- [README.md:61-86](file://README.md#L61-L86)

## GraphQL API
The `/graphql` endpoint serves three kinds of roots:

1. **Introspection roots**: standard GraphQL introspection fields such as `__schema` and `__type`.
2. **Workspace roots**: dynamic query and mutation roots derived from the workspace’s object/field/index metadata.
3. **Core metadata roots**: static operations for managing objects, fields, indexes, views, filters, sorts, webhooks, and event-stream subscriptions.

A query may contain only workspace roots, only core/introspection roots, or only the relevant subset. Mixing workspace data roots with unrelated core roots in one request returns a validation error asking the caller to split the request.

```mermaid
flowchart TD
  Parse["Parse GraphQL document"] --> Classify["Classify root fields"]
  Classify --> Introspection{"Only introspection?"}
  Classify --> Mixed{"Mixed core and workspace roots?"}
  Classify --> CoreOnly{"Only core/introspection?"}
  Mixed -->|Yes| Error["Reject with CORE_WORKSPACE_MIX"]
  Introspection --> BuildSDL["Build and return SDL"]
  CoreOnly --> DispatchCore["Dispatch core metadata resolver"]
  CoreOnly --> Result
  Introspection --> Result["Return data envelope"]
  DispatchCore --> Result
```

**Diagram sources**
- [graphql.rs:392-458](file://rust/crates/server/src/query/entry/graphql.rs#L392-L458)
- [graphql.rs:511-629](file://rust/crates/server/src/query/entry/graphql.rs#L511-L629)

### Request Format
#### JSON body (recommended)
| Field | Type | Required | Description |
|---|---|---:|---|
| `query` | string | No | Serialized GraphQL operation. When absent, parsing still occurs but some validation messages reference a missing query. |
| `operationName` | string | Conditional | Required when the query defines more than one operation. |
| `variables` | object | No | A JSON object or omitted null. Other kinds are rejected as invalid variables. |
| `extensions` | object | No | Reserved space for future extensions. |

#### URL parameters (GET)
| Parameter | Type | Description |
|---|---|---|
| `query` | string | GraphQL query fragment. |
| `operationName` | string | Name of the selected operation. |
| `variables` | string | JSON-encoded variables value. |

#### Response envelope
| Field | Type | Description |
|---|---|---|
| `data` | object or null | Present for successful results; for errors with a known root key it contains `{ key: null }`; otherwise the entire response may be the `errors` object. |
| `errors` | array | One error object per failure. Each error contains at least a message and a code, often augmented by `subCode` and `userFriendlyMessage`. |

**Section sources**
- [metadata_graphql.rs:65-97](file://rust/crates/server/src/metadata/api/graphql.rs#L65-L97)
- [graphql.rs:77-118](file://rust/crates/server/src/query/entry/graphql.rs#L77-L118)
- [graphql.rs:629-657](file://rust/crates/server/src/query/entry/graphql.rs#L629-L657)

### Dynamic Workspace Schema
For every workspace, Nudge builds a workspace data schema from the metadata stored in Postgres. Object names appear in both singular form (`nameSingular`) and pluralized forms used by list operations. Operation names follow deterministic conventions:

| Workspace intent | Generated root name convention | Return shape |
|---|---|---|
| Read many records | `camelCase(namePlural)` | Connection type with edges, cursors, page info, and aggregation values |
| Read one record | `camelCase(nameSingular)` | Plain object |
| Read duplicates | `camelCase(nameSingular) + "Duplicates"` | Connection array of duplicate sets |
| Group results | `camelCase(namePlural) + "GroupBy"` | Grouped connection result |
| Create one record | `create` + `PascalCase(nameSingular)` | Created plain object |
| Create multiple records | `create` + `PascalCase(namePlural)` | Array of created objects |
| Update one record | `update` + `PascalCase(nameSingular)` | Updated plain object |
| Update filtered records | `update` + `PascalCase(namePlural)` | Array of updated objects |
| Soft-delete one record | `delete` + `PascalCase(nameSingular)` | Deleted plain object |
| Soft-delete multiple records | `delete` + `PascalCase(namePlural)` | Array of deleted objects |
| Hard-destroy one record | `destroy` + `PascalCase(nameSingular)` | Destroyed plain object |
| Hard-destroy multiple records | `destroy` + `PascalCase(namePlural)` | Array of destroyed objects |
| Restore soft-deleted one record | `restore` + `PascalCase(nameSingular)` | Restored plain object |
| Restore soft-deleted records | `restore` + `PascalCase(namePlural)` | Array of restored objects |
| Merge records | `merge` + `PascalCase(namePlural)` | Single merged object |
| Search records | `search` | Ranked connection with optional signed avatar URLs |

Connection output types include `edges`, `pageInfo`, aggregate fields, and `totalCount`. Pagination uses base64url-encoded JSON cursurs carrying the ordered leaf values plus the record id.

#### Cursor pagination parameters
| Parameter | Valid combination | Meaning |
|---|---|---|
| `first` | With or without `after` | Forward slice size |
| `last` | With or without `before` | Backward slice size |
| `offset` | Optional numeric offset | Page-offset alternative |
| `after` | With `first` | Start after encoded cursor |
| `before` | With `last` | Stop before encoded cursor |

#### Filter input
Every dynamic object exposes a filter input whose operators depend on field type. Common operator groups include:

| Category | Example operators |
|---|---|
| Equality/negation | `eq`, `neq` |
| Comparison | `gt`, `gte`, `lt`, `lte` |
| Containment | `in`, `containsAny`, `like`, `ilike`, `startsWith`, `endsWith` |
| Null state | `is NULL`, `is NOT_NULL` |
| Text search | `regex`, `iregex`, or the special `search` operator where supported |
| Null-equivalence behavior | Values such as empty strings or empty arrays are treated as equivalent to SQL nulls where the physical column stores those defaults instead of literal nulls |

The allowed operators per field type are narrower at runtime than the schema-wide type definitions; unknown runtime operators return `UNSUPPORTED_OPERATOR` or another explicit code.

#### Ordering
Objects support multi-key ordering with direction variants such as ascending/descending and null-first/null-last variants. Date/time group-by orderings may include granularity.

#### Aggregates
Connection responses expose common aggregation helpers such as counts, emptiness percentages, numeric min/max/avg/sum, boolean true/false counts, currency micro-amount aggregation, and a global total count.

#### Relations and nested selection
Relation fields are exposed through relation join columns, nested relation inputs, and target connections. One-to-many relations are not joined inline; related targets are loaded efficiently and grouped by parent keys, capped by a configured limit per relation.

```mermaid
classDiagram
  class FindManyArgs {
    +object_name_singular
    +filter
    +order_by
    +selected_fields
    +limit
    +cursor_args
    +relation_selection
  }
  class CreateOneArgs {
    +object_name_singular
    +data
    +upsert
    +actor_context
  }
  class FilterInput {
    +logical_groups
    +field_conditions
  }
  class OrderByInput {
    +fields
    +directions
    +null_handling
  }
  FindManyArgs --> FilterInput : "uses"
  FindManyArgs --> OrderByInput : "uses"
```

**Diagram sources**
- [query-layer.md:320-431](file://rust/research/query-layer.md#L320-L431)
- [graphql.rs:201-286](file://rust/crates/server/src/query/entry/graphql.rs#L201-L286)

**Section sources**
- [graphql-rest-api.md:201-346](file://rust/research/graphql-rest-api.md#L201-L346)
- [graphql.rs:142-199](file://rust/crates/server/src/query/entry/graphql.rs#L142-L199)
- [graphql.rs:201-286](file://rust/crates/server/src/query/entry/graphql.rs#L201-L286)
- [graphql.rs:660-682](file://rust/crates/server/src/query/entry/graphql.rs#L660-L682)
- [query-layer.md:347-431](file://rust/research/query-layer.md#L347-L431)

### Core Metadata Operations
The core metadata GraphQL dispatcher resolves static field names such as:

| Operation | Direction | Purpose |
|---|---:|---|
| `objects` | Query | List workspace objects |
| `object` | Query | Get one object by identifier |
| `fields` | Query | List workspace fields |
| `field` | Query | Get one field by identifier |
| `views`, `viewFields`, `viewFilters`, `viewSorts` | Query | List view-related metadata |
| `commandMenuItems` | Query | Command menu item definitions |
| `currentUser` | Query | Current authenticated principal |
| `createOneObject`, `updateOneObject`, `updateManyObjects`, `deleteOneObject` | Mutation | Lifecycle of objects |
| `createOneField`, `updateOneField`, `deleteOneField` | Mutation | Lifecycle of fields |
| `createOneIndex`, `deleteOneIndex` | Mutation | Index lifecycle |
| Webhook mutations and queries | Both | Webhook registration updates |
| View CRUD operations | Both | Views, view fields, filters, and sorts |
| Event-stream subscription mutations | Mutation | Add/remove query identities to a named stream |

All metadata mutations construct a migration matrix from the requested change, resolve applications and flat maps, transpile normalized inputs, build a workspace migration, execute it through the migration runner, then reload and project the updated flat metadata DTOs.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Dispatcher as "metadata/dispatch"
  participant Service as "metadata service"
  participant Runner as "Migration runner"
  participant Cache as "Flat maps cache"

  Client->>Dispatcher: "Mutate object/field/view/webhook"
  Dispatcher->>Service: "Validate and normalize input"
  Service->>Runner: "Build and run workspace migration"
  Runner-->>Service: "Success or runner error"
  Service->>Cache: "Recompute flat maps"
  Cache-->>Service: "Updated metadata DTOs"
  Service-->>Dispatcher: "Projected result"
  Dispatcher-->>Client: "{ data { operation }: projection }"
```

**Diagram sources**
- [handlers.rs:124-174](file://rust/crates/server/src/metadata/api/handlers.rs#L124-L174)
- [handlers.rs:200-252](file://rust/crates/server/src/metadata/api/handlers.rs#L200-L252)
- [handlers.rs:273-500](file://rust/crates/server/src/metadata/api/handlers.rs#L273-L500)
- [service.rs:168-210](file://rust/crates/server/src/metadata/api/service.rs#L168-L210)

**Section sources**
- [handlers.rs:124-174](file://rust/crates/server/src/metadata/api/handlers.rs#L124-L174)
- [handlers.rs:273-500](file://rust/crates/server/src/metadata/api/handlers.rs#L273-L500)
- [service.rs:33-115](file://rust/crates/server/src/metadata/api/service.rs#L33-L115)

### Subscription Operations
At the GraphQL layer, the Rust implementation parses an `OperationKind` that includes `Query`, `Mutation`, and `Subscription`. However, the current workspace execution path validates operation kind against the resolver’s expected kind and treats subscriptions differently from queries and mutations. The metadata event stream subscriptions are accessed through mutation operations that register and remove query signatures from a named event stream.

Clients should prefer calling these metadata mutation endpoints to establish live updates rather than expecting a separate GraphQL subscription transport to execute workspace record queries.

**Section sources**
- [metadata_graphql.rs:23-46](file://rust/crates/server/src/metadata/api/graphql.rs#L23-L46)
- [handlers.rs:124-174](file://rust/crates/server/src/metadata/api/handlers.rs#L124-L174)
- [graphql-rest-api.md:82-102](file://rust/research/graphql-rest-api.md#L82-L102)

## REST API
The REST surface provides a programmatic mirror of the dynamic workspace model. Its primary characteristics are:

- Resource paths use the plural object name.
- Single-record and many-record operations are distinguished by the presence of an identifier segment.
- Reserved second segments such as `batch`, `duplicates`, `groupBy`, and `merge` control special behaviors.
- Soft-delete versus hard destroy is controlled by the `soft_delete` parameter for delete operations.
- Bulk create/update requires specific paths or reserved segments.
- The OpenAPI document is described as being generated from metadata at request time in the upstream research.

### Core REST Routes
| Method | Path pattern | Behavior | Response key(s) |
|---|---|---|---|
| POST | `/rest/<plural>` | Create one record | `data.create<Singular>` |
| POST | `/rest/<plural>/<id>` | Create one record with explicit target | `data.create<Singular>` |
| POST | `/rest/batch/<plural>` | Batch create | `data.create<Plural>` |
| POST | `/rest/<plural>/duplicates` | Find duplicates | `data.<singular>Duplicates` |
| GET | `/rest/<plural>/<id>` | Read one record | `data.<singular>` |
| GET | `/rest/<plural>` | Read many records | `data.<plural>` |
| GET | `/rest/<plural>/groupBy` | Grouped aggregation | Raw group items array |
| PATCH | `/rest/<plural>/<id>` | Update one record | `data.update<Singular>` |
| PATCH | `/rest/<plural>` | Update many records | `data.update<Plural>` |
| PUT | `/rest/<plural>/<id>` | Legacy alias of update-one | Same as PATCH |
| PATCH | `/rest/<plural>/<id>/restore` | Restore one | `data.restore<Singular>` |
| PATCH | `/rest/<plural>/restore` | Restore many | `data.restore<Plural>` |
| PATCH | `/rest/<plural>/merge` | Merge records | `data.merge<Singular>` |
| DELETE | `/rest/<plural>/<id>` | Delete or destroy one | `data.delete<Singular>` or `data.delete<Plural>` |
| DELETE | `/rest/<plural>` | Delete or destroy many | `data.delete<Plural>` |

Reserved segments must appear exactly as documented; they are parsed separately from ordinary identifier segments.

### Query Parameters
| Parameter | Type | Default/Cap | Meaning |
|---|---|---:|---|
| `limit` | integer | 60 default, 200 maximum | Page size |
| `starting_after` | string | — | Encoded cursor for forward pagination |
| `ending_before` | string | — | Encoded cursor for backward pagination |
| `depth` | integer | 0 or 1 | Relation expansion depth |
| `fields` | comma-separated string | All readable fields | Whitelist projected fields |
| `order_by` | list expression | Appends stable id tiebreak | Column ordering |
| `filter` | DSL string | — | Filter tree with logical operators and typed comparators |
| `soft_delete` | boolean | false | true selects soft-delete semantics |
| `upsert` | boolean | false | Create-or-update on insert |
| `viewId` | UUID | — | View-scoped group-by |
| `group_by` | JSON array | — | Group-by dimension configuration |
| `aggregate` | JSON array | — | Selected aggregation keys |
| `include_records_sample` | boolean | — | Include representative records in group-by |

### Filter DSL
The REST filter grammar supports logical conjunctions:

| Construct | Syntax meaning |
|---|---|
| `and(...)` | Combine conditions with AND |
| `or(...)` | Combine conditions with OR |
| `not(...)` | Negate exactly one condition |
| `field[comparator]:value` | Leaf condition |

Supported comparators include equality, inequality, range comparisons, containment tests, null checks, prefix/suffix matching, and case-insensitive matching. Arrays and composite fields have specialized rules for quoted bracketed values and nested property paths.

**Section sources**
- [graphql-rest-api.md:701-757](file://rust/research/graphql-rest-api.md#L701-L757)
- [graphql-rest-api.md:760-832](file://rust/research/graphql-rest-api.md#L760-L832)

### Metadata REST Endpoints
The upstream research lists metadata controllers under `/rest/metadata/*` for objects, fields, views, webhook entities, API keys, dashboards, front components, AI tools, and SDK clients. In the Rust port, most of this surface lives through the GraphQL metadata dispatcher, while other metadata resources remain REST controllers in the referenced upstream layout. Consumers integrating directly with Nudge today should confirm whether a given `/rest/metadata` resource is served by the REST controller or by the metadata GraphQL resolver depending on the deployed feature set.

## WebSocket, SSE, and Real-Time Notifications
There is no direct GraphQL subscription operation used for workspace record queries in the active runtime. Instead, live updates are driven by a server-side event pipeline and event streams managed through metadata GraphQL mutations.

- Clients add a named query to an event stream by calling the metadata mutation that registers the event stream id, query id, and operation signature.
- Clients remove entries from the same stream with the corresponding removal mutation.
- The frontend and referenced product use server-sent events for the real-time transport over the event emitter.
- The Rust metadata dispatcher preserves the `addQueryToEventStream` and `removeQueryFromEventStream` mutations and validates that an authenticated caller owns the stream.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant MetaGql as "Metadata GraphQL"
  participant Streams as "Event Streams"
  participant EventBus as "Workspace Event Bus"

  Client->>MetaGql: "addQueryToEventStream{eventStreamId, queryId, signature}"
  MetaGql->>Streams: "Register query"
  Note over Streams: "Named stream now matches the operation signature"
  EventBus-->>Streams: "Matched record/metadata events"
  Streams-->>Client: "Server-sent event stream delivery"
```

**Diagram sources**
- [handlers.rs:124-174](file://rust/crates/server/src/metadata/api/handlers.rs#L124-L174)
- [handlers.rs:176-202](file://rust/crates/server/src/metadata/api/handlers.rs#L176-L202)
- [graphql-rest-api.md:82-102](file://rust/research/graphql-rest-api.md#L82-L102)
- [graphql-rest-api.md:701-718](file://rust/research/graphql-rest-api.md#L701-L718)

**Section sources**
- [graphql-rest-api.md:82-102](file://rust/research/graphql-rest-api.md#L82-L102)
- [graphql-rest-api.md:701-718](file://rust/research/graphql-rest-api.md#L701-L718)
- [handlers.rs:176-202](file://rust/crates/server/src/metadata/api/handlers.rs#L176-L202)

## Schema Versioning and Compatibility

### Data Model Versions
Database compatibility is pinned to a server release version rather than the repository root package placeholder. Nudge inherits a design where core and per-workspace schemas evolve through deterministic migrations verified against baseline dumps. Wave 3 adds live schema management; waves 4 and later add the record query plane.

### Runtime Schema Strategy
The GraphQL record API builds its workspace schema at request time from flat metadata maps cached by workspace. Clients should not assume a fixed root or field graph at compile time; consumers should treat introspection responses as the contract surface.

### Naming and Shape Stability
- Workspace GraphQL operation names derive deterministically from singular/plural object names and method categories.
- Table names for standard objects are lowercase singular; custom objects are prefixed with underscore.
- Composite fields are flattened to physically distinct columns named `<fieldName><CapitalizedSubProperty>`.
- Enum columns become named Postgres enum types under the workspace schema, so client integrations should map enum labels rather than assuming integer ordinals.
- Date-only fields preserve `'YYYY-MM-DD'` string semantics on read.

### Backward Compatibility Considerations
- Do not rely on undocumented internal exception class names in production unless the project explicitly stabilizes them.
- Prefer stable logical codes such as `RECORD_NOT_FOUND`, `OBJECT_METADATA_NOT_FOUND`, `INVALID_CURSOR`, and `TOO_MANY_RECORDS_TO_UPDATE` over raw message text.
- Treat dynamic object names as opaque identifiers returned by the metadata API.
- Avoid assuming a GraphQL subscription transport for workspace record operations until Nudge’s published interface explicitly supports it.
- Changes to metadata are applied through migration operations, giving the system a chance to keep database schema state consistent with metadata.

**Section sources**
- [data-model.md:1-25](file://rust/research/data-model.md#L1-L25)
- [data-model.md:431-515](file://rust/research/data-model.md#L431-L515)
- [graphql.rs:354-458](file://rust/crates/server/src/query/entry/graphql.rs#L354-L458)

## Error Handling
Nudge surfaces errors consistently through structured error envelopes rather than free-form HTML.

### GraphQL Errors
The unified GraphQL endpoint wraps successful mutations and queries in a `data` object keyed by the root field name. On failures, it responds with HTTP `200 OK` and places one or more error objects in `errors`. Each error object includes:

| Field | Meaning |
|---|---|
| `message` | Human-readable error |
| `code` | Stable category code |
| `subCode` | Domain-specific subcategory where available |
| `userFriendlyMessage` | Friendly localized hint when present |

Domain codes handled by the record GraphQL handler include:

| Code | Typical meaning |
|---|---|
| `UNAUTHENTICATED` | Missing or invalid authentication |
| `FORBIDDEN_EXCEPTION` | Insufficient permissions or policy violation |
| `INVALID_AUTH_CONTEXT` | Misapplied token type, such as agent token on normal GraphQL path |
| `WORKSPACE_NOT_DEFINED` | Token does not identify a usable workspace |
| `RECORD_NOT_FOUND` | Target record does not exist or has been removed |
| `RECORD_DOES_NOT_SATISFY_RLS` | Record fails row-level security constraints |
| `PERMISSION_DENIED` | Permission decision denied the operation |
| `ARGS_CONFLICT` | Mutually exclusive pagination/filter arguments |
| `INVALID_QUERY_INPUT` | Invalid arguments or unsupported request shape |
| `INVALID_ARGS_FILTER` | Invalid filter argument structure |
| `INVALID_CURSOR` | Malformed or unknown cursor |
| `UNKNOWN_OBJECT` | Referenced object is not visible in the workspace schema |
| `UNSUPPORTED_OPERATOR` | Runtime does not accept a specified filter operator |
| `TOO_MANY_RECORDS_TO_UPDATE` | Write batch exceeds configured limits |
| `CORE_WORKSPACE_MIX` | Mixed core and workspace roots in one request |

#### Authentication error mapping
Authentication errors are mapped to GraphQL categories based on the underlying auth code: unauthorized and missing-user scenarios map to `unauthenticated`; forbidden-policy or invalid-token scenarios map to `forbidden`; malformed input maps to `user_input`; unexpected cases map to an internal error.

### REST Errors
The upstream REST surface uses a consistent JSON structure containing status code, exception class name or derived label, localized messages array, and an optional custom code. Domain runner exceptions are mapped to appropriate HTTP statuses: client-input failures to 400, not-found to 404, authentication issues to 401, and infrastructure/internal errors to 500.

### Error Envelope Diagram
```mermaid
flowchart TD
  Failure["Domain or transport failure"] --> Category["Map to code/subCode"]
  Category --> Kind{"GraphQL or REST?"}
  Kind -->|GraphQL| GQLResp["200 { data:..., errors:[...] }"]
  Kind -->|REST| HttpStatus["Structured { statusCode, error, messages, code }"]
  GQLResp --> ClientResp["Client retry/display"]
  HttpStatus --> ClientResp
```

**Diagram sources**
- [graphql.rs:416-604](file://rust/crates/server/src/query/entry/graphql.rs#L416-L604)
- [graphql-rest-api.md:832-901](file://rust/research/graphql-rest-api.md#L832-L901)

**Section sources**
- [graphql.rs:416-604](file://rust/crates/server/src/query/entry/graphql.rs#L416-L604)
- [graphql.rs:753-829](file://rust/crates/server/src/query/entry/graphql.rs#L753-L829)
- [handlers.rs:43-86](file://rust/crates/server/src/metadata/api/handlers.rs#L43-L86)
- [metadata_graphql.rs:613-627](file://rust/crates/server/src/metadata/api/graphql.rs#L613-L627)
- [graphql-rest-api.md:832-901](file://rust/research/graphql-rest-api.md#L832-L901)

## Client Integration Guidelines

### Recommended Integration Layers
1. **Authenticate once** using the provided auth flow and retain either a bearer token or session cookie for subsequent calls.
2. **Discover objects** through the metadata GraphQL query for `objects` and `fields`, then derive operation names from the returned metadata.
3. **Execute workspace data operations** against `/graphql` using the dynamic operation names.
4. **Manage schema** through the metadata GraphQL resolvers for objects, fields, indexes, views, and webhooks.
5. **Handle pagination** with cursor-based parameters on `findMany` roots and the `limit`/`starting_after`/`ending_before` REST parameters.
6. **Project minimal fields** using `fields` on REST and GraphQL field selections to reduce payload size.
7. **Respect rate limits and retries** with bounded retry backoff for transient server errors.

### Minimal Client Flow
```mermaid
sequenceDiagram
  participant App as "Application Client"
  participant AuthFlow as "Auth Endpoint"
  participant GraphQl as "/graphql"
  participant Meta as "metadata/resolvers"
  participant Pg as "Postgres"

  App->>AuthFlow: "Login, exchange token"
  AuthFlow-->>App: "Bearer token"
  App->>GraphQl: "Query metadata.objects"
  GraphQl->>Meta: "List objects via metadata handler"
  Meta->>Pg: "Read flat object metadata"
  Pg-->>Meta: "Object metadata rows"
  Meta-->>App: "{ data: { objects: [...] } }"
  App->>GraphQl: "Dynamic findMany mutation/query"
  GraphQl-->>App: "{ data: { edge/connection/result } }"
```

**Diagram sources**
- [handlers.rs:124-174](file://rust/crates/server/src/metadata/api/handlers.rs#L124-L174)
- [graphql.rs:511-629](file://rust/crates/server/src/query/entry/graphql.rs#L511-L629)

### Practical Examples

#### Authenticate and call a dynamic workspace query
- Obtain a bearer token from the configured authentication flow.
- Call POST `/graphql` with JSON body containing:
  - `query`: a workspace query root such as `findMany`/`findOne`/`createOne` etc., selected according to the object’s dynamic schema.
  - `variables`: a JSON object matching the operation’s expected input types.
- Read the response `data.<rootKey>` for success and `errors` for failures.

#### Manage an object lifecycle through metadata
- Call the metadata GraphQL dispatcher with operations such as `createOneObject`, `updateOneObject`, `updateManyObjects`, or `deleteOneObject`.
- For batch updates, respect the configured maximum number of objects and avoid non-batchable identifier properties in multi-object payloads.
- After success, re-read metadata from the server before relying on the new object’s fields.

#### Register a live event stream
- Call `addQueryToEventStream` with a stable `eventStreamId`, `queryId`, and a serialized operation signature.
- Connect to the SSE transport configured by your environment.
- Remove subscriptions using `removeQueryFromEventStream` when the client closes or refreshes.

#### Handle pagination safely
- Always store the end cursor from `pageInfo`.
- Never concatenate or manually construct cursor values from partial response slices.
- Respect server-configured limits even if the client allows larger pages locally.

**Section sources**
- [graphql.rs:511-629](file://rust/crates/server/src/query/entry/graphql.rs#L511-L629)
- [handlers.rs:372-438](file://rust/crates/server/src/metadata/api/handlers.rs#L372-L438)
- [handlers.rs:176-202](file://rust/crates/server/src/metadata/api/handlers.rs#L176-L202)

## Troubleshooting and Debugging

### Common Symptoms and Causes
| Symptom | Likely cause |
|---|---|
| Empty workspace or object field appears unknown | Token lacks workspace identity or the object is inactive/hidden |
| Mixed core and workspace roots error | Query mixes workspace data roots with core metadata roots in one operation |
| Record not found | ID refers to a deleted record or record is inaccessible by permissions |
| Unsupported operator error | Runtime filter layer does not accept the requested operator for the field type |
| Cursor pagination breaks | Incorrectly decoded or mutated cursor, or inconsistent ordering between requests |
| Too many records to update | Batch write exceeds configured limits |
| Agent token forbidden | Normal GraphQL record path does not accept agent tokens |
| User-friendly message differs from code/message | Localized UI hints are attached alongside stable machine-readable sub-codes |

### Debug Checklist
1. Confirm the request reaches the correct endpoint: `/graphql` for both record and metadata GraphQL, `/healthz` for basic liveness.
2. Verify the content type and body structure for POST requests.
3. Check authentication: ensure a bearer token or valid session cookie is present and identifies the intended workspace.
4. Isolate a failing query by splitting mixed core/workspace roots into separate requests.
5. Reduce the filter DSL to the simplest failing condition.
6. Narrow the response projection to only the necessary fields.
7. Inspect `errors[].code` and `errors[].subCode` before parsing user-facing messages.
8. Re-fetch workspace metadata after any schema mutation to refresh the dynamic schema snapshot.
9. For record operations, inspect whether the operation kind matches the resolver’s expected kind.
10. For file or signed avatar URLs in search results, validate URL expiration and signing configuration.

### Logging and Observability Tips
- Capture the request hash of the GraphQL query, operation name, workspace identifier, and top-level error code.
- Exclude sensitive bearer tokens, passwords, and secrets from logs.
- Map domain sub-codes to telemetry dimensions.
- Track latency for metadata mutation batches, since applying large matrices involves build, migration execution, and flat-map recomputation.

**Section sources**
- [graphql.rs:392-458](file://rust/crates/server/src/query/entry/graphql.rs#L392-L458)
- [graphql.rs:574-604](file://rust/crates/server/src/query/entry/graphql.rs#L574-L604)
- [graphql.rs:831-858](file://rust/crates/server/src/query/entry/graphql.rs#L831-L858)
- [handlers.rs:200-370](file://rust/crates/server/src/metadata/api/handlers.rs#L200-L370)

## Conclusion
Nudge’s public API contracts are primarily GraphQL-driven and dynamically derived from workspace metadata. Clients should treat `/graphql` as the discovery and execution surface: discover objects and fields through metadata resolvers, invoke dynamic workspace operations by the generated names, paginate with cursors, filter with the documented DSL, and manage schema changes through the metadata mutators. Authentication, workspace scoping, error codes, and real-time event stream registration should be treated as stable integration boundaries even while the dynamic schema continues to evolve. Where the upstream REST surface remains useful, it mirrors the same object model, route conventions, parameter semantics, and error strategy documented here.