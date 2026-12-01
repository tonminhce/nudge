# Page Layout Metadata API

<cite>
**Referenced Files in This Document**
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [service.rs](file://rust/crates/server/src/metadata/api/service.rs)
- [api.rs](file://rust/crates/server/src/metadata/api.rs)
- [reference-vs-nudge-page-layouts-2026-11-30.json](file://rust/parity/reference/reference-vs-nudge-page-layouts-2026-11-30.json)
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

## Introduction
This page documents the live page-layout metadata endpoints added to the Nudge metadata GraphQL layer. The feature exposes workspace-scoped page layouts, their tabs, and widgets through a single GraphQL query with two aliases that mirror the parity-reference queries used by the reference application.

The endpoints:
- `getPageLayouts(pageLayoutType, objectMetadataId)`
- `findAllRecordPageLayouts` (alias for record page layouts)
- `findAllRecordFormPageLayouts` (alias for record form layouts)

They return rows from `core.pageLayout`, join nested rows from `core.pageLayoutTab`, and further join nested rows from `core.pageLayoutWidget`. All results are filtered to the current workspace and exclude soft-deleted rows.

## Project Structure
The implementation is concentrated in the server’s metadata API package:

```mermaid
graph TB
    Router["GraphQL router<br/>rust/crates/server/src/metadata/api.rs"] --> Dispatcher["Field dispatcher<br/>rust/crates/server/src/metadata/api/handlers.rs"]
    Dispatcher --> GetPageLayouts["get_page_layouts()<br/>rust/crates/server/src/metadata/api/handlers.rs"]
    Dispatcher --> FindAliases["find_page_layouts_with_implied_type()<br/>rust/crates/server/src/metadata/api/handlers.rs"]
    GetPageLayouts --> PageLayoutNodes["page_layout_nodes()<br/>rust/crates/server/src/metadata/api/handlers.rs"]
    FindAliases --> PageLayoutNodes
    PageLayoutNodes --> RowModels["Row DTOs<br/>rust/crates/server/src/metadata/api/service.rs"]
    RowModels --> Database["PostgreSQL<br/>core.pageLayout, core.pageLayoutTab, core.pageLayoutWidget"]
```

**Diagram sources**
- [api.rs:113-126](file://rust/crates/server/src/metadata/api.rs#L113-L126)
- [handlers.rs:190-200](file://rust/crates/server/src/metadata/api/handlers.rs#L190-L200)
- [handlers.rs:2214-2327](file://rust/crates/server/src/metadata/api/handlers.rs#L2214-L2327)
- [service.rs:1560-1647](file://rust/crates/server/src/metadata/api/service.rs#L1560-L1647)

**Section sources**
- [api.rs:113-126](file://rust/crates/server/src/metadata/api.rs#L113-L126)
- [handlers.rs:190-200](file://rust/crates/server/src/metadata/api/handlers.rs#L190-L200)
- [handlers.rs:2214-2327](file://rust/crates/server/src/metadata/api/handlers.rs#L2214-L2327)
- [service.rs:1560-1647](file://rust/crates/server/src/metadata/api/service.rs#L1560-L1647)

## Core Components

### GraphQL Endpoints
All three operations are exposed under the metadata GraphQL root:

| Operation | Query behavior | Accepts `pageLayoutType`? | Accepts `objectMetadataId`? |
|---|---|---:|---:|
| `getPageLayouts` | Filters by the explicitly provided type | Required through validation when present; must match one of the accepted enum values | Optional UUID filter |
| `findAllRecordPageLayouts` | Returns only `RECORD_PAGE` layouts | Implicitly fixed to `RECORD_PAGE`; an explicit argument can optionally override it but must still be valid | Optional UUID filter |
| `findAllRecordFormPageLayouts` | Returns only `RECORD_FORM` layouts | Implicitly fixed to `RECORD_FORM`; an explicit argument can optionally override it but must still be valid | Optional UUID filter |

Only these three fields are gated as metadata root fields in the request router. The handler accepts requests whose selected field name matches one of them before execution continues.

**Section sources**
- [api.rs:449-451](file://rust/crates/server/src/metadata/api.rs#L449-L451)
- [handlers.rs:190-200](file://rust/crates/server/src/metadata/api/handlers.rs#L190-L200)

### Accepted Page Layout Types
The implementation accepts exactly five string values for `pageLayoutType`:

| Value | Meaning |
|---|---|
| `RECORD_PAGE` | Layout for opening a record in its own page view |
| `RECORD_FORM` | Layout for editing or creating a record using a form |
| `RECORD_INDEX` | Layout type recognized by the API (tests verify acceptance), although no layouts were seeded there during parity testing |
| `DASHBOARD` | Dashboard layout type |
| `STANDALONE_PAGE` | Standalone page layout type |

An unknown value such as `SPREADSHEET` is rejected immediately by the type validator. Missing `pageLayoutType` behaves differently depending on the endpoint: `getPageLayouts` accepts the absence because it uses `parse_page_layout_type`, which returns `None` and therefore does not constrain by type, while the alias endpoints always resolve to their implied type unless an explicit known type overrides it.

**Section sources**
- [handlers.rs:2168-2191](file://rust/crates/server/src/metadata/api/handlers.rs#L2168-L2191)
- [handlers.rs:2330-2343](file://rust/crates/server/src/metadata/api/handlers.rs#L2330-L2343)
- [handlers.rs:2346-2362](file://rust/crates/server/src/metadata/api/handlers.rs#L2346-L2362)
- [handlers.rs:4341-4363](file://rust/crates/server/src/metadata/api/handlers.rs#L4341-L4363)
- [handlers.rs:4366-4385](file://rust/crates/server/src/metadata/api/handlers.rs#L4366-L4385)
- [handlers.rs:4680-4684](file://rust/crates/server/src/metadata/api/handlers.rs#L4680-L4684)

### Data Model and Ordering

#### Page Layout Row
`PageLayoutRow` is the row model read from `core.pageLayout`. It includes identifiers, display metadata, ownership information (`applicationId`, `objectMetadataId`), system-side-effect flags, tab focus settings, and timestamps. The `id` is returned as a string in the response payload.

#### Page Layout Tab Row
`PageLayoutTabRow` represents a tab inside a layout. It includes tab display properties, layout mode, link back to its parent layout, ownership and system flags, timestamps, and ordering-related columns such as `position`.

#### Page Layout Widget Row
`PageLayoutWidgetRow` represents a widget inside a tab. It includes widget identity, optional association to a related object, ownership, grid and positional configuration, conditional display rules, conditional availability expressions, and timestamps. Like the layout row, it also carries `deletedAt` in the model even though the query filters out deleted rows at read time.

| Model | Source table | Nested relationship |
|---|---|---|
| `PageLayoutRow` | `core.pageLayout` | Has many tabs |
| `PageLayoutTabRow` | `core.pageLayoutTab` | Belongs to a layout; has many widgets |
| `PageLayoutWidgetRow` | `core.pageLayoutWidget` | Belongs to a tab |

#### Ordering Rules
Ordering is applied at each database level and preserved into the response tree:

| Level | Order |
|---|---|
| Layouts | `createdAt`, then `id` |
| Tabs within a layout | `position`, then `id` |
| Widgets within a tab | Conditional sorting based on `position.layoutMode`: when `VERTICAL_LIST`, widgets are ordered first by numeric `position.index`, then `gridPosition.row`, then `gridPosition.column`, and finally `id`; otherwise they are ordered by `gridPosition.row`, `gridPosition.column`, then `id` |

These rules produce stable presentation order for UI consumers.

**Section sources**
- [service.rs:1560-1573](file://rust/crates/server/src/metadata/api/service.rs#L1560-L1573)
- [service.rs:1575-1593](file://rust/crates/server/src/metadata/api/service.rs#L1575-L1593)
- [service.rs:1596-1609](file://rust/crates/server/src/metadata/api/service.rs#L1596-L1609)
- [service.rs:1611-1628](file://rust/crates/server/src/metadata/api/service.rs#L1611-L1628)
- [service.rs:1630-1647](file://rust/crates/server/src/metadata/api/service.rs#L1630-L1647)
- [service.rs:1649-1699](file://rust/crates/server/src/metadata/api/service.rs#L1649-L1699)
- [handlers.rs:2214-2239](file://rust/crates/server/src/metadata/api/handlers.rs#L2214-L2239)
- [handlers.rs:2261-2289](file://rust/crates/server/src/metadata/api/handlers.rs#L2261-L2289)

### Workspace Scoping and Soft-Delete Filtering
Every query binds `workspaceId` from the authenticated request context, ensuring callers never see other workspaces’ layouts. All three tables also include a `deletedAt` column in their filters:

- `core.pageLayout`: `workspaceId = $1 AND deletedAt IS NULL`
- `core.pageLayoutTab`: `workspaceId = $1 AND pageLayoutId IN (...) AND deletedAt IS NULL`
- `core.pageLayoutWidget`: `workspaceId = $1 AND pageLayoutTabId IN (...) AND deletedAt IS NULL`

Deleted rows are excluded from response trees, so frontends can treat absence from the response as evidence that the entity is not currently active in the requested scope.

**Section sources**
- [handlers.rs:2220-2237](file://rust/crates/server/src/metadata/api/handlers.rs#L2220-L2237)
- [handlers.rs:2261-2268](file://rust/crates/server/src/metadata/api/handlers.rs#L2261-L2268)
- [handlers.rs:2274-2289](file://rust/crates/server/src/metadata/api/handlers.rs#L2274-L2289)

### Nested Composition
After loading layouts, the function loads associated tabs, then loads associated widgets. It groups widgets by tab, tabs by layout, and reconstructs nested arrays:

```mermaid
flowchart TD
    Start["Load workspace-scoped layouts"] --> BuildIds["Collect layout IDs"]
    BuildIds --> LoadTabs["Load non-deleted tabs for layouts"]
    LoadTabs --> HasTabs{"Tabs exist?"}
    HasTabs -->|No| BuildLayouts["Build layout DTOs without tabs"]
    HasTabs -->|Yes| BuildTabIds["Collect tab IDs"]
    BuildTabIds --> LoadWidgets["Load non-deleted widgets for tabs"]
    LoadWidgets --> GroupWidgets["Group widgets by tab ID"]
    GroupWidgets --> BuildTabs["Build tab DTOs with widget arrays"]
    BuildTabs --> GroupTabs["Group tabs by layout ID"]
    GroupTabs --> BuildLayouts
    BuildLayouts --> End["Return layout array"]
```

**Diagram sources**
- [handlers.rs:2256-2327](file://rust/crates/server/src/metadata/api/handlers.rs#L2256-L2327)

**Section sources**
- [handlers.rs:2256-2327](file://rust/crates/server/src/metadata/api/handlers.rs#L2256-L2327)

## Architecture Overview

```mermaid
sequenceDiagram
    participant Client as "GraphQL client"
    participant Router as "Metadata router"
    participant Handler as "Field dispatcher"
    participant Query as "Handler operation"
    participant Db as "PostgreSQL"
    participant Response as "Client response"

    Client->>Router: POST /metadata GraphQL request
    Router->>Router: Parse and validate request
    Router->>Handler: Resolve selected root field
    Handler->>Query: getPageLayouts, findAllRecordPageLayouts, or findAllRecordFormPageLayouts
    Query->>Query: Validate pageLayoutType<br/>Validate objectMetadataId
    Query->>Db: SELECT pageLayout<br/>FILTER workspaceId, type, objectMetadataId
    Db-->>Query: Layout rows
    Query->>Db: SELECT pageLayoutTab<br/>FILTER workspaceId, layout IDs
    Db-->>Query: Tab rows
    Query->>Db: SELECT pageLayoutWidget<br/>FILTER workspaceId, tab IDs
    Db-->>Query: Widget rows
    Query->>Query: Group and build nested DTO tree
    Query-->>Handler: Array of layout nodes
    Handler-->>Response: JSON data envelope
```

**Diagram sources**
- [api.rs:113-126](file://rust/crates/server/src/metadata/api.rs#L113-L126)
- [handlers.rs:190-200](file://rust/crates/server/src/metadata/api/handlers.rs#L190-L200)
- [handlers.rs:2330-2362](file://rust/crates/server/src/metadata/api/handlers.rs#L2330-L2362)
- [handlers.rs:2214-2327](file://rust/crates/server/src/metadata/api/handlers.rs#L2214-L2327)

## Detailed Component Analysis

### GET Page Layouts Flow
The flow differs slightly between the explicit query and the alias queries because of how `pageLayoutType` resolution works.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Handlers as "handlers.rs"
    participant Service as "service.rs DTOs"
    participant Db as "PostgreSQL"

    Client->>Handlers: Query getPageLayouts
    Handlers->>Handlers: parse_page_layout_type()
    Handlers->>Handlers: parse_page_layout_object_metadata_id()
    Handlers->>Handlers: page_layout_nodes()
    Handlers->>Db: SELECT core.pageLayout
    Db-->>Handlers: Layout rows
    Handlers->>Db: SELECT core.pageLayoutTab
    Db-->>Handlers: Tab rows
    Handlers->>Db: SELECT core.pageLayoutWidget
    Db-->>Handlers: Widget rows
    Handlers->>Service: Convert rows to Value DTOs
    Handlers-->>Client: Array of page layout objects
```

**Diagram sources**
- [handlers.rs:2330-2343](file://rust/crates/server/src/metadata/api/handlers.rs#L2330-L2343)
- [handlers.rs:2346-2362](file://rust/crates/server/src/metadata/api/handlers.rs#L2346-L2362)
- [handlers.rs:2214-2327](file://rust/crates/server/src/metadata/api/handlers.rs#L2214-L2327)
- [service.rs:1560-1699](file://rust/crates/server/src/metadata/api/service.rs#L1560-L1699)

**Section sources**
- [handlers.rs:2330-2362](file://rust/crates/server/src/metadata/api/handlers.rs#L2330-L2362)

### Type Validation Behavior
- Unknown `pageLayoutType` produces a user-input error with code `BAD_USER_INPUT`.
- Invalid `objectMetadataId` produces a validation error stating that it must be a UUID.
- Missing `pageLayoutType` is allowed for `getPageLayouts`; the alias endpoints instead substitute their default type.

```mermaid
flowchart TD
    Start["Receive arguments"] --> CheckType{"Has pageLayoutType?"}
    CheckType -->|No| Alias{"Alias endpoint?"}
    Alias -->|Yes| UseDefault["Use RECORD_PAGE or RECORD_FORM"]
    Alias -->|No| SkipFilter["Skip type filter"]
    CheckType -->|Yes| Validate["Check against accepted types"]
    Validate --> Valid{"Known type?"}
    Valid -->|No| ErrorUnknown["Return BAD_USER_INPUT error"]
    Valid -->|Yes| ObjectId["Validate objectMetadataId"]
    SkipFilter --> ObjectId
    UseDefault --> ObjectId
    ObjectId --> ValidUuid{"Valid UUID?"}
    ValidUuid -->|No| ErrorUuid["Return validation error"]
    ValidUuid -->|Yes| Execute["Run query"]
```

**Diagram sources**
- [handlers.rs:2176-2212](file://rust/crates/server/src/metadata/api/handlers.rs#L2176-L2212)
- [handlers.rs:2330-2362](file://rust/crates/server/src/metadata/api/handlers.rs#L2330-L2362)
- [handlers.rs:4351-4358](file://rust/crates/server/src/metadata/api/handlers.rs#L4351-L4358)
- [handlers.rs:4382-4385](file://rust/crates/server/src/metadata/api/handlers.rs#L4382-L4385)

### Reference Parity Alignment
The parity artifacts show what Nudge serves compared to the reference:

| Source | Recorded information |
|---|---|
| `reference-page-layouts-response-2026-11-30.json` | Capture wrapper containing reference version, timestamp, action label, and per-workspace result counts |
| `reference-vs-nudge-page-layouts-2026-11-30.json` | Count-per-type comparison between the reference source and Nudge, plus the list of queries exercised |

Nudge supports all three reference-oriented queries in the recorded artifact:
- `getPageLayouts(pageLayoutType: RECORD_FORM)`
- `findAllRecordFormPageLayouts`
- `findAllRecordPageLayouts`

The note asserts that the reference frontend calls `RECORD_PAGE` and `RECORD_FORM` via `getPageLayouts`; Nudge implements `getPageLayouts` directly and adds the two aliases with matching counts. Per parity measurement, the reference records include `RECORD_PAGE`, `DASHBOARD`, and `RECORD_FORM` counts, while Nudge reports `RECORD_FORM` and `RECORD_PAGE`; this confirms the implementation intentionally provides both explicit and alias-based reads aligned with parity expectations.

**Section sources**
- [reference-vs-nudge-page-layouts-2026-11-30.json:1-24](file://rust/parity/reference/reference-vs-nudge-page-layouts-2026-11-30.json#L1-L24)
- [reference-page-layouts-response-2026-11-30.json:1-11](file://rust/parity/reference/reference-page-layouts-response-2026-11-30.json#L1-L11)

## Dependency Analysis
The following diagram maps the runtime dependency chain from the HTTP entry point to the database tables.

```mermaid
graph LR
    ApiModule["metadata/api.rs<br/>GraphQL router"] --> HandlersModule["metadata/api/handlers.rs<br/>Field handlers"]
    HandlersModule --> ServiceModule["metadata/api/service.rs<br/>DTO row models"]
    HandlersModule --> PgPool["sqlx PostgreSQL pool"]
    PgPool --> PageLayout["core.pageLayout"]
    PgPool --> PageLayoutTab["core.pageLayoutTab"]
    PgPool --> PageLayoutWidget["core.pageLayoutWidget"]
```

**Diagram sources**
- [api.rs:113-126](file://rust/crates/server/src/metadata/api.rs#L113-L126)
- [handlers.rs:2214-2289](file://rust/crates/server/src/metadata/api/handlers.rs#L2214-L2289)
- [service.rs:1560-1699](file://rust/crates/server/src/metadata/api/service.rs#L1560-L1699)

**Section sources**
- [api.rs:113-126](file://rust/crates/server/src/metadata/api.rs#L113-L126)
- [handlers.rs:2214-2289](file://rust/crates/server/src/metadata/api/handlers.rs#L2214-L2289)
- [service.rs:1560-1699](file://rust/crates/server/src/metadata/api/service.rs#L1560-L1699)

## Performance Considerations
- Each response performs three database reads: layouts, then tabs, then widgets.
- Tabs and widgets are loaded in bulk using `ANY($2)` lists, so the number of statements grows linearly with the number of layouts and tabs, not with individual rows.
- Sorting is performed entirely in SQL, including complex conditional widget ordering by layout mode and grid position.
- No client-side caching is implemented by this layer; consumers should use their own cache if repeated reads are expensive.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely cause | Expected behavior |
|---|---|---|
| Error with message mentioning `pageLayoutType must be one of RECORD_PAGE, RECORD_FORM, RECORD_INDEX, DASHBOARD, STANDALONE_PAGE` | A string was passed that is not one of the five accepted types | The handler rejects it as a user-input error |
| Error mentioning that `objectMetadataId` must be a UUID | A non-empty `objectMetadataId` argument is not a valid UUID string | The handler returns a validation error |
| Empty array returned | Valid filters matched no live workspace layouts, or only deleted rows remain | Normal empty result set |
| Tabs or widgets missing from the response | Related entities were soft-deleted or do not exist for the queried IDs | Deleted rows are filtered out at query time |
| `findAllRecordPageLayouts` returns fewer types than expected | The alias is constrained to `RECORD_PAGE`; use `DASHBOARD` or `RECORD_INDEX` via `getPageLayouts` | Aliases map to specific built-in types |
| Counts differ from parity reference | Different workspace state between captured reference and running instance | Compare workspace-scoped counts after aligning test fixtures |

**Section sources**
- [handlers.rs:2176-2212](file://rust/crates/server/src/metadata/api/handlers.rs#L2176-L2212)
- [handlers.rs:4341-4363](file://rust/crates/server/src/metadata/api/handlers.rs#L4341-L4363)
- [handlers.rs:4366-4385](file://rust/crates/server/src/metadata/api/handlers.rs#L4366-L4385)

## Conclusion
The Page Layout Metadata API adds a focused, workspace-isolated reading surface for layout metadata. It exposes a flexible primary query plus two aliases that simplify typical access patterns. Data is returned as a hierarchical structure of layouts, tabs, and widgets with strict ordering and soft-delete filtering. Validation keeps unknown types and malformed identifiers close to the boundary, while the rest of the layer converts row models into typed JSON payloads suitable for frontend consumption. The parity files confirm that Nudge’s responses align with reference expectations across the covered query shapes.