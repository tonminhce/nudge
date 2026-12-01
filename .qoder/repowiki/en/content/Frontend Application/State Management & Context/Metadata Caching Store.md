# Metadata Caching Store

<cite>
**Referenced Files in This Document**
- [metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [projection.rs](file://rust/crates/front-core/src/projection.rs)
- [date_format.rs](file://rust/crates/front-core/src/date_format.rs)
- [record_fields.rs](file://rust/crates/front-core/src/record_fields.rs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
- [query_cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [sse.rs](file://rust/crates/front-core/src/sse.rs)
- [lib.rs](file://rust/crates/front-core/src/lib.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [head.rs](file://rust/crates/front-app/src/head.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [record_views.rs](file://rust/crates/front-app/src/record_views.rs)
- [verify-create-view-flow.mjs](file://rust/tools/verify-create-view-flow.mjs)
- [capture-view-mutation-shapes.mjs](file://rust/tools/capture-view-mutation-shapes.mjs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Timezone and Grid Formatting Layer](#timezone-and-grid-formatting-layer)
7. [WASM Stability and Lifecycle Safety](#wasm-stability-and-lifecycle-safety)
8. [Create View Picker Behavior](#create-view-picker-behavior)
9. [Dependency Analysis](#dependency-analysis)
10. [Performance Considerations](#performance-considerations)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Browser Verification Tools](#browser-verification-tools)
13. [Conclusion](#conclusion)

## Introduction
This document describes the client-side metadata caching system used by Nudge to load, cache, project, and reactively expose workspace schema definitions, object structures, field configurations, view layouts, command-menu items, and related UI metadata. It focuses on:

- The `MetadataStore` structure that tracks per-entity collection state and collection hashes.
- The Leptos-based `WorkspaceMetadata` facade that coordinates initial loading, invalidation, revision tracking, and reactive updates.
- The projection layer that turns raw server schema into typed `ObjectMetadata`, field layouts, and query projections.
- The `GridTimezone` viewer-timezone layer that formats date and datetime cells according to user preference, browser-detected timezone, or fixed UTC offset.
- Interaction with the query cache, record index, GraphQL client, and Server-Sent Events for delta metadata updates.
- Task-scoped execution boundaries that keep long-lived metadata tasks safe under router-driven route rebuilds.
- Practical guidance for subscribing to metadata changes, constructing queries dynamically from cached schemas, handling missing metadata, and debugging cache state.

This is a frontend-only implementation running in the browser. Persistence is memory-backed during the page lifetime; application-local persistence is not implemented by the store itself.

## Project Structure
The relevant code lives in two main areas:

| Area | File | Responsibility |
|---|---|---|
| Frontend core logic | `front-core` | GraphQL transport, metadata store model, projection helpers, date/grid formatting, query cache, SSE decoding |
| Frontend application | `front-app` | Leptos components, workspace lifecycle, metadata hydration, record rendering, view querying |
| Frontend UI overlays | `front-ui` | Shared UI components and a scoped task helper exported for overlay integration |

```mermaid
graph TB
    App["App component"]
    WorkspaceMetadata["WorkspaceMetadata<br/>Leptos signals + lifecycle"]
    BrowserGraphQL["BrowserGraphQLClient"]
    Endpoint["Endpoint:<br/>Metadata, Core"]
    RecordMetadataFetcher["fetch_record_metadata"]
    MetadataModel["MetadataStore<br/>entity states + collection hashes"]
    ProjectionLayer["Projection layer<br/>ObjectMetadata, FieldMetadata"]
    GridTimezone["GridTimezone<br/>viewer-zone formatter"]
    QueryCache["QueryCache"]
    RecordIndex["RecordIndex"]
    SseDecoder["SSE event decoder"]
    ViewQueryMapper["View filter/order mapper"]
    ScopedTasks["Scoped task boundary<br/>spawn_scoped"]

    App --> WorkspaceMetadata
    WorkspaceMetadata --> BrowserGraphQL
    WorkspaceMetadata --> MetadataModel
    WorkspaceMetadata --> ProjectionLayer
    WorkspaceMetadata --> RecordMetadataFetcher
    BrowserGraphQL --> Endpoint
    RecordMetadataFetcher --> BrowserGraphQL
    MetadataModel --> ProjectionLayer
    ProjectionLayer --> GridTimezone
    SseDecoder --> WorkspaceMetadata
    ViewQueryMapper --> ProjectionLayer
    QueryCache --> RecordIndex
    RecordIndex --> ScopedTasks
    ScopedTasks --> WorkspaceMetadata
```

**Diagram sources**
- [app.rs:100-200](file://rust/crates/front-app/src/app.rs#L100-L200)
- [records.rs:20-220](file://rust/crates/front-app/src/records.rs#L20-L220)
- [metadata_store.rs:310-480](file://rust/crates/front-core/src/metadata_store.rs#L310-L480)
- [projection.rs:10-170](file://rust/crates/front-core/src/projection.rs#L10-L170)
- [date_format.rs:20-260](file://rust/crates/front-core/src/date_format.rs#L20-L260)
- [client.rs:1-110](file://rust/crates/front-core/src/client.rs#L1-L110)
- [query_cache.rs:1-180](file://rust/crates/front-core/src/query_cache.rs#L1-L180)
- [sse.rs:1-120](file://rust/crates/front-core/src/sse.rs#L1-L120)
- [record_index.rs:1-60](file://rust/crates/front-app/src/record_index.rs#L1-L60)
- [record_views.rs:1-80](file://rust/crates/front-app/src/record_views.rs#L1-L80)
- [lib.rs:1-13](file://rust/crates/front-ui/src/lib.rs#L1-L13)

**Section sources**
- [lib.rs:1-16](file://rust/crates/front-core/src/lib.rs#L1-L16)
- [client.rs:1-110](file://rust/crates/front-core/src/client.rs#L1-L110)
- [metadata_store.rs:1-80](file://rust/crates/front-core/src/metadata_store.rs#L1-L80)

## Core Components

### Metadata Entity Model
The metadata store exposes a fixed set of entity kinds and maps upstream collection names to them. The current constants define 25 tracked entity kinds, including objects, fields, indexes, views, view fields, view filters, view sorts, page layout data, navigation, command menu items, front components, webhooks, roles, agents, skills, row-level permission predicates, and applications.

Each entity kind has an associated `MetadataEntityState` containing:
- `current`: persisted raw JSON values
- `draft`: temporary uncommitted values (available structurally)
- `status`: lifecycle status such as idle, loading, current, or stale
- Collection hashes for both current and draft collections

Key constants and entities include:
- `UPSTREAM_TAG`: the upstream compatibility tag
- `METADATA_ENTITY_KEY_COUNT`: expected number of tracked entity kinds
- `MetadataEntityKey`: enum plus `ALL` list and collection-name mapping
- `MetadataLoadStatus`: status enumeration
- `MetadataEntityState`: per-entity lifecycle container

Typed helpers read `current` entries as deserialized Rust types and skip rows that fail deserialization.

**Section sources**
- [metadata_store.rs:1-80](file://rust/crates/front-core/src/metadata_store.rs#L1-L80)
- [metadata_store.rs:310-520](file://rust/crates/front-core/src/metadata_store.rs#L310-L520)

### Workspace Metadata Facade
`WorkspaceMetadata` is the runtime wrapper around loaded schema. It holds Leptos signals for:
- `loaded_token`
- `loading_token`
- `error_token`
- `error`
- `data`
- `generation`
- `revision`

Its primary responsibilities are:
- Deducing whether another instance is already fetching for the same token
- Throttling redundant concurrent loads using a short polling loop
- Tracking generations and revisions so subscribers can observe changes
- Exposing `load` and `invalidate`
- Holding parsed `RecordMetadata`, which combines `ObjectMetadata` and parsed view-related metadata

The app initializes `WorkspaceMetadata` once and provides it through Leptos context. When authentication information disappears, metadata is invalidated so dependent UI does not retain stale workspace schema.

**Section sources**
- [records.rs:20-220](file://rust/crates/front-app/src/records.rs#L20-L220)
- [app.rs:100-180](file://rust/crates/front-app/src/app.rs#L100-L180)

### Object and Field Schema Models
The projection module defines:
- `ObjectMetadata`: top-level object definition, including identifiers, labels, icons, active/system/remote flags, UI-editable/createable flags, searchability, and a list of `FieldMetadata`.
- `FieldMetadata`: scalar/composite/relation field definition, including type, options, settings, defaults, nullability, UI hints, and relation metadata.
- `RelationMetadata`: target object and relation kind.
- `ProjectionOptions`: nested relation depth and system-field inclusion control.
- Helper functions for building GraphQL projection strings from object metadata.

Important derived behavior includes:
- Label identifier resolution via configured field ID, falling back to a conventional `name` field.
- Composite field expansion to stable subfields like `firstName`, `lastName`, email fields, phone fields, address fields, currency fields, actor fields, and rich text variants.
- Relation handling where one-to-many joins are represented by IDs at shallow projection depth, while many-to-one relations may be expanded under recursion control.
- System column filtering based on field name.

**Section sources**
- [projection.rs:1-170](file://rust/crates/front-core/src/projection.rs#L1-L170)
- [projection.rs:201-421](file://rust/crates/front-core/src/projection.rs#L201-L421)

### Query Cache and Record Index
The frontend also maintains a separate cache for record queries:
- `QueryKey` normalizes GraphQL operation names, variables, and endpoint selection.
- `QueryEntry` stores serialized response data, status, timestamp, and subscription IDs.
- `QueryCache` manages reads, loading state, success/error transitions, subscriptions, and key iteration.
- `RecordIndex` indexes records by object name and identifier, binds query keys to resulting record IDs, and can identify which queries reference a changed record.

These facilities support fast client-side access and local record deduplication but are conceptually distinct from metadata schema caching.

**Section sources**
- [query_cache.rs:1-180](file://rust/crates/front-core/src/query_cache.rs#L1-L180)
- [query_cache.rs:200-334](file://rust/crates/front-core/src/query_cache.rs#L200-L334)

## Architecture Overview

```mermaid
sequenceDiagram
    participant User as "User"
    participant App as "App / WorkspaceMetadata"
    participant Client as "BrowserGraphQLClient"
    participant Server as "Server GraphQL API"
    participant Cache as "WorkspaceMetadata data signal"
    participant Store as "MetadataStore"

    User->>App: Initialize workspace
    App->>App: Determine token and generation
    App->>Client: Execute metadata queries
    Client->>Server: POST /metadata
    Server-->>Client: Objects, views, view fields, filters, sorts
    Client-->>App: Parsed responses
    App->>App: Build RecordMetadata
    App->>Cache: Set data payload and loaded token
    App->>Store: Hydrate or update stored entity references
    Note over App,Store: UI subscribes to cache.generation/cache.revision
```

**Diagram sources**
- [records.rs:60-180](file://rust/crates/front-app/src/records.rs#L60-L180)
- [app.rs:120-170](file://rust/crates/front-app/src/app.rs#L120-L170)
- [client.rs:70-140](file://rust/crates/front-core/src/client.rs#L70-L140)

## Detailed Component Analysis

### Cache Lifecycle

#### Initial Load and Gate Logic
The frontend fetches:
1. Object metadata
2. View metadata
3. View field metadata
4. View filter metadata
5. View sort metadata

After successful requests, `fetch_record_metadata` constructs:
- A vector of `ObjectMetadata`
- A combined `RecordViewMetadata` aggregating views, fields, filters, and sorts

`WorkspaceMetadata.load` enforces:
- Token-coordinated deduplication
- Loading-token coordination for concurrent callers
- Error-token avoidance
- Generation counters that allow subscribers to ignore outdated results
- Final mutation of data, loaded token, and clearing of loading/error markers only if still current

`MetadataStore.hydrate_minimal` implements gate behavior for minimal metadata payloads by checking presence of non-empty object metadata and views, then assigning collection hashes and mark status.

```mermaid
flowchart TD
    Start(["Call WorkspaceMetadata.load"]) --> CheckLoaded{"Already loaded for token?"}
    CheckLoaded -->|Yes| ReturnExisting["Return existing data"]
    CheckLoaded -->|No| CheckLoading{"Another loader for token?"}
    CheckLoading -->|Yes| PollWait["Poll every 10 milliseconds up to timeout"]
    PollWait --> CheckError{"Cached error token?"}
    CheckError -->|Yes| ReturnError["Return cached error"]
    CheckError -->|No| PollWait
    CheckLoading -->|No| IncrementGeneration["Increment generation"]
    IncrementGeneration --> SetMarkers["Set loading + clear old error"]
    SetMarkers --> FetchMetadata["Execute metadata GraphQL calls"]
    FetchMetadata --> Success{"Success?"}
    Success -->|No| MarkError["Set error + error_token"]
    MarkError --> End(["Return error"])
    Success -->|Yes| BuildRecordMetadata["Build RecordMetadata"]
    BuildRecordMetadata --> UpdateCache["Update data + loaded_token"]
    UpdateCache --> ClearLoading["Clear loading marker"]
    ClearLoading --> End
```

**Diagram sources**
- [records.rs:60-180](file://rust/crates/front-app/src/records.rs#L60-L180)
- [metadata_store.rs:310-480](file://rust/crates/front-core/src/metadata_store.rs#L310-L480)

**Section sources**
- [records.rs:60-200](file://rust/crates/front-app/src/records.rs#L60-L200)
- [metadata_store.rs:310-480](file://rust/crates/front-core/src/metadata_store.rs#L310-L480)

#### Invalidations and Staleness Handling
Invalidation clears:
- Loaded token
- Loading token
- Error token
- Stored data
- Increments generation
- Increments revision

The store’s gate function returns false until essential object metadata and views exist.

Stale detection against the server uses stored collection hashes. If a new hash arrives for a mapped collection and differs from the stored hash, `is_stale` reports the entity kind as needing refresh.

**Section sources**
- [records.rs:180-220](file://rust/crates/front-app/src/records.rs#L180-L220)
- [metadata_store.rs:310-480](file://rust/crates/front-core/src/metadata_store.rs#L310-L480)

### SSE-Based Delta Updates

The SSE subsystem decodes events produced by a GraphQL subscription named `onEventSubscription`. It distinguishes:
- Object-record events, carrying record identity, action, source user identifiers, and property diffs
- Metadata events, carrying event type, metadata name, affected record id, updated collection hash, and property differences
- Queue-job events
- Ready and ping frames

For metadata, the relevant event fields include `type`, `metadataName`, `updatedCollectionHash`, and `properties`. The decoder parses frames by splitting on SSE boundaries, extracting unnamed or explicitly named event sections, joining data lines, and returning typed `SseEvent` variants.

```mermaid
sequenceDiagram
    participant WS as "SSE stream"
    participant Decoder as "decode_event / consume_event_frames"
    participant Handler as "Upstream handler"
    participant Store as "MetadataStore"

    WS->>Decoder: Event frame
    Decoder->>Decoder: Extract metadataEvents
    Decoder-->>Handler: Metadata(event_type, metadata_name, updated_collection_hash)
    Handler->>Store: Map collection_name → MetadataEntityKey
    Store->>Store: Compare stored_collection_hash vs updated_collection_hash
    alt Hash mismatch or no stored hash
        Store->>Store: Set status or mark stale
        Store->>Handler: Request refetch
    else Hash matches
        Store->>Store: Keep current as valid
    end
```

**Diagram sources**
- [sse.rs:1-200](file://rust/crates/front-core/src/sse.rs#L1-L200)
- [metadata_store.rs:310-480](file://rust/crates/front-core/src/metadata_store.rs#L310-L480)

Note: Within this repository snapshot, the SSE event stream is fully decoded and the `MetadataEvent` payload is modeled, but direct integration wiring that maps incoming `metadataName` into `MetadataEntityKey` and triggers store refresh is not present in the examined files. Integration should follow the pattern shown above.

**Section sources**
- [sse.rs:1-200](file://rust/crates/front-core/src/sse.rs#L1-L200)
- [metadata_store.rs:310-480](file://rust/crates/front-core/src/metadata_store.rs#L310-L480)

### Reactive Leptos Signals and Subscriptions
`WorkspaceMetadata` is intentionally structured around signals:
- Consumers subscribe to `generation` or `revision` to detect when metadata needs reloading or UI reconstruction.
- `data` holds the parsed result.
- Error-state signals communicate transient errors during lifecycle transitions.

Applications typically:
1. Provide `WorkspaceMetadata` once in the root component.
2. Subscribe to `metadata_cache.revision` or similar lifecycle signals.
3. Trigger a load or refresh whenever authentication context, workspace URL, or token changes.
4. Render pages after the metadata gate is open.

This avoids manual event buses and lets Leptos handle fine-grained reactivity.

**Section sources**
- [app.rs:100-180](file://rust/crates/front-app/src/app.rs#L100-L180)
- [records.rs:60-220](file://rust/crates/front-app/src/records.rs#L60-L220)

### Projection and Dynamic Query Construction
The projection system produces GraphQL-friendly output from validated `ObjectMetadata`. This supports:
- Building find-many query documents
- Respecting composite field shapes
- Avoiding unresolved relations
- Generating join identifiers for shallow depths
- Optionally excluding system columns

View filters and orderings defined in the server schema are transformed into normalized GraphQL filter and sort expressions by view query helpers. This allows users-defined views to generate efficient backend queries automatically.

```mermaid
classDiagram
    class ObjectMetadata {
        +id
        +name_singular
        +name_plural
        +label_identifier_field()
        +fields_list
    }
    class FieldMetadata {
        +id
        +name
        +label
        +field_type
        +options
        +settings
        +relation
        +is_system
    }
    class RelationMetadata {
        +relation_type
        +target_object_metadata
    }
    class ProjectionOptions {
        +depth
        +include_system_fields
    }
    ObjectMetadata --> FieldMetadata : "contains"
    FieldMetadata --> RelationMetadata : "optional"
```

**Diagram sources**
- [projection.rs:1-170](file://rust/crates/front-core/src/projection.rs#L1-L170)

**Section sources**
- [projection.rs:1-170](file://rust/crates/front-core/src/projection.rs#L1-L170)
- [view_query.rs:1-200](file://rust/crates/front-app/src/view_query.rs#L1-L200)

## Timezone and Grid Formatting Layer

### Viewer Timezone Priority
`GridTimezone::viewer()` resolves the active grid timezone in three ordered steps:

1. **User-set IANA zone** – retrieved from `user_timezone()`
2. **Browser-detected zone** – obtained from `Intl.DateTimeFormat().resolvedOptions().timeZone`
3. **Fixed UTC offset in minutes** – backed out of the current browser time when neither IANA zone is available

Only `set_user_timezone(timezone: Option<&str>)` mutates the persistent caller-controlled timezone value. Callers outside this change group own persistence; the function normalizes input by trimming whitespace, rejecting empty strings, and ignoring the literal value `system`.

```mermaid
flowchart TD
    Input["Caller sets timezone?"]
    HasUser{"User timezone set"}
    Iana["IANA timezone"]
    BrowserZone{"Intl.DateTimeFormat().resolvedOptions.timeZone"}
    FixedOffset["Browser offset_minutes()"]
    FallbackUTC["UTC fallback"]

    Input --> HasUser
    HasUser -->|yes| Iana
    HasUser -->|no| BrowserZone
    BrowserZone -->|present| Iana
    BrowserZone -->|absent| FixedOffset
    FixedOffset --> FallbackUTC
```

**Diagram sources**
- [date_format.rs:180-250](file://rust/crates/front-core/src/date_format.rs#L180-L250)
- [date_format.rs:250-310](file://rust/crates/front-core/src/date_format.rs#L250-L310)

**Section sources**
- [date_format.rs:180-310](file://rust/crates/front-core/src/date_format.rs#L180-L310)
- [date_format.rs:310-380](file://rust/crates/front-core/src/date_format.rs#L310-L380)

### Datetime Cells Shift With the Viewer
`format_date_time` parses the server-provided RFC 3339 or naive timestamp, computes wall-clock target and “now” values using the active `GridTimezone`, then either:

- Returns a relative display such as “5 minutes ago”, “about 1 hour ago”, or “2 days ago” when settings specify `displayFormat = "RELATIVE"`
- Returns an absolute display in the form `Mon DD, YYYY HH:mm`

Because the calculation uses the viewer’s wall clock rather than pure UTC, values may cross day boundaries. For example, a UTC timestamp near midnight may render on the next calendar day in a positive-offset timezone. Relative distances are also computed across viewer-day boundaries, so an event that appears on the previous local day can shift from “yesterday” to “the day before yesterday.”

For explicit testing through the projection helper, `format_date_time_at` accepts a `GridTimezone` parameter directly, while `format_date_time` delegates to `GridTimezone::viewer()`.

```mermaid
flowchart TD
    Value["DateTime cell value"]
    Parse["Parse RFC 3339 or %Y-%m-%dT%H:%M:%S"]
    Zone["GridTimezone::viewer()"]
    WallTarget["wall_clock(timestamp)"]
    WallNow["wall_clock(now)"]
    Relative{"Relative settings?"}
    RelativeDisplay["relative_distance_in_zone"]
    Absolute["Local month/day/year/hour/minute"]

    Value --> Parse
    Parse --> Zone
    Zone --> WallTarget
    Zone --> WallNow
    WallTarget --> Relative
    WallNow --> Relative
    Relative -->|yes| RelativeDisplay
    Relative -->|no| Absolute
```

**Diagram sources**
- [date_format.rs:200-250](file://rust/crates/front-core/src/date_format.rs#L200-L250)
- [record_fields.rs:340-370](file://rust/crates/front-core/src/record_fields.rs#L340-L370)

**Section sources**
- [date_format.rs:200-270](file://rust/crates/front-core/src/date_format.rs#L200-L270)
- [record_fields.rs:340-370](file://rust/crates/front-core/src/record_fields.rs#L340-L370)

### Date Cells Stay Pinned to Their Stored Day
Unlike datetime cells, `format_date` works with `NaiveDate`, not a timezone-aware timestamp. It formats the date in the normal way or renders a relative label such as “Today”, “Yesterday”, or “Tomorrow” when `displayFormat = "RELATIVE"`.

This means:

- `2026-11-30` remains November 30 regardless of the viewer timezone
- Relative date labels use the naïve current date without applying the viewer offset
- A datetime cell formatted at `2026-11-30T20:00:00Z` may show December 1 under a positive-offset timezone, while a pure date cell with value `2026-11-30` does not shift

Tests explicitly verify that date cells never move with the viewer timezone even when matching datetime values do.

**Section sources**
- [date_format.rs:230-270](file://rust/crates/front-core/src/date_format.rs#L230-L270)
- [date_format.rs:310-420](file://rust/crates/front-core/src/date_format.rs#L310-L420)

### Browser-Timezone Resolution Details
On wasm32 targets, timezone resolution relies on the browser’s `Intl.DateTimeFormat` API:

- `detected_timezone()` creates a default formatter, calls `resolvedOptions()`, and caches its reported `timeZone`.
- `timezone_offset(zone, millis)` builds an `Intl.DateTimeFormat` with `timeZone` and `timeZoneName = "longOffset"`, formats an instant into parts, parses the resulting `GMT±HH:MM` label through `gmt_offset_minutes`, and returns the minute offset.
- If the zone cannot be resolved, `offset_minutes()` falls back to reading the browser offset from the current JavaScript `Date`.
- On non-wasm targets, these helpers return `None` or zero.
- `cached_formatter` memoizes per-IANA-zone `Intl.DateTimeFormat` instances in a thread-local cache keyed by zone string.

Fallback rules are important:

- Empty, whitespace-only, or `"system"` inputs do not set a user timezone
- Non-parsable or unsupported `Intl.DateTimeFormat` labels fall back to the numeric browser offset
- `gmt_offset_minutes` accepts plain `GMT`, `GMT+0000`, and signed `GMT±HH:MM` forms, rejecting malformed cases such as `GMT+0530` or unknown strings

**Section sources**
- [date_format.rs:20-180](file://rust/crates/front-core/src/date_format.rs#L20-L180)
- [date_format.rs:480-520](file://rust/crates/front-core/src/date_format.rs#L480-L520)

### Integration With Field Rendering
Date/datetime cell rendering goes through `record_fields.rs`, which imports `format_date`, `format_date_time_at`, and `GridTimezone`. Datetime formatting is delegated to `format_date_time_at(field.settings.as_ref(), text, now_millis, timezone)`, while date formatting uses `format_date(field.settings.as_ref(), text, now_millis)`.

This separation gives the renderer control over the timezone passed to datetime calculations while preserving the simpler path for date-only values.

**Section sources**
- [record_fields.rs:1-3](file://rust/crates/front-core/src/record_fields.rs#L1-L3)
- [record_fields.rs:340-370](file://rust/crates/front-core/src/record_fields.rs#L340-L370)

## WASM Stability and Lifecycle Safety

### Background Task Scope Problem
The record index performs background metadata operations after the route is matched. With `leptos_router` 0.8.17, the router rebuilds the matched nested route after its loaders resolve, which disposes the first component instance while longer-running metadata tasks are still executing. Disposed Leptos signals accessed from those tasks cause panics in `panic = "abort"` builds, turning a recoverable async background operation into a dead page.

Two complementary changes stabilize this interaction:

1. All long-lived background work in the application now goes through a scoped spawning helper.
2. A browser panic hook prints the original Rust panic diagnostic instead of surfacing an opaque WASM trap message.

```mermaid
graph LR
    Router["leptos_router<br/>matched nested route"]
    Component["Component instance"]
    OldTask["spawn_local<br/>global background task"]
    NewTask["spawn_scoped<br/>owner-scoped task"]
    Dispose["Route disposal"]
    Abort["Owner-abort"]

    Router --> Component
    Component --> OldTask
    Component --> NewTask
    Router --> Dispose
    Dispose --> Abort
    dispose_old_task["Old global task survives disposal"] --> Crash["Signal access panic"]
```

**Diagram sources**
- [app.rs:114-120](file://rust/crates/front-app/src/app.rs#L114-L120)
- [lib.rs:11-13](file://rust/crates/front-ui/src/lib.rs#L11-L13)
- [HANDOFF-2026-11-29.md:11-27](file://rust/HANDOFF-2026-11-29.md#L11-L27)

### Scoped Spawning Boundary
The application exposes `spawn_scoped`, wrapping `leptos::task::spawn_local_scoped_with_cancellation`:

- Defined in [crates/front-app/src/app.rs:114-115](file://rust/crates/front-app/src/app.rs#L114-L115).
- Re-exported and reused by the record index for metadata refresh, query loading, SSE session cleanup, and other async side effects.
- Used by authentication handlers in [crates/front-app/src/auth.rs:76, 100, 128](file://rust/crates/front-app/src/auth.rs#L76-L128).
- Used by favicon and workspace logo loaders in [crates/front-app/src/head.rs:144](file://rust/crates/front-app/src/head.rs#L144).
- Also provided by `front_ui::lib::spawn_scoped` in [crates/front-ui/src/lib.rs:11-13](file://rust/crates/front-ui/src/lib.rs#L11-L13), allowing frontend overlays to use the same owner-scoped semantics.

This does not make routes mount twice; it makes background tasks survive the router’s route rebuild safely by being cancelled when their owning effect or component scope is dropped.

### Panic Hook Diagnostics
On `wasm32`, `wasm_start` installs a panic hook before calling the application start function. The hook:

- Captures `std::panic::Info`
- Formats the Rust diagnostic string
- Uses `js_sys` to access `global.console.error`
- Forwards the formatted panic message to the browser console

This replaces the previous symptom surface of a bare WASM trap with a readable panic diagnostic, helping developers distinguish real runtime errors from unrelated navigation failures.

**Section sources**
- [main.rs:57-84](file://rust/crates/front-app/src/main.rs#L57-L84)
- [app.rs:114-120](file://rust/crates/front-app/src/app.rs#L114-L120)
- [app.rs:188-192](file://rust/crates/front-app/src/app.rs#L188-L192)
- [auth.rs:70-140](file://rust/crates/front-app/src/auth.rs#L70-L140)
- [head.rs:140-150](file://rust/crates/front-app/src/head.rs#L140-L150)
- [lib.rs:11-13](file://rust/crates/front-ui/src/lib.rs#L11-L13)

## Create View Picker Behavior

### Picker Label Signal Fix
Before this change, the view picker trigger used a static value for `selected_view_label`, so the visible label remained `All` even after a workspace view was selected. The memo correctly computes the label from `selected_view_id` and named views starting at line 947, but the template must observe the memo rather than a static literal.

The trigger is currently rendered with a dynamic expression that observes the memo:

```rust
<span>{move || selected_view_label.get()}</span>
```

This keeps the displayed view name reactive to:
- URL parameters
- Stored preferences (`nudge.viewId.<objectName>`)
- Changes made by creating or switching views

If the label appears frozen at `All`, verify that the `view-picker-trigger` span is bound to `selected_view_label.get()` inside a move closure rather than evaluated outside the reactive scope.

**Section sources**
- [record_index.rs:940-980](file://rust/crates/front-app/src/record_index.rs#L940-L980)
- [record_index.rs:1237-1243](file://rust/crates/front-app/src/record_index.rs#L1237-L1243)

### View Type Serialization Fix
The metadata API requires uppercase view type values such as `TABLE`, `KANBAN`, `CALENDAR`, and `LIST`. Earlier implementation returned lowercase values in `RecordViewType::as_str`, causing `createView` mutations to be rejected with validation errors.

The corrected implementation returns:
- `TABLE` for `Table`
- `KANBAN` for `Kanban`
- `CALENDAR` for `Calendar`
- `LIST` for `List`

Parsing is case-insensitive because the server may return stored values in either form. Tests assert all four upper-case serializations in [crates/front-app/src/record_views.rs:585-588](file://rust/crates/front-app/src/record_views.rs#L585-L588).

**Section sources**
- [record_views.rs:18-46](file://rust/crates/front-app/src/record_views.rs#L18-L46)
- [record_views.rs:582-589](file://rust/crates/front-app/src/record_views.rs#L582-L589)

## Dependency Analysis

```mermaid
graph LR
    FrontApp["front-app"] --> CoreLib["front-core"]
    FrontApp --> FrontUi["front-ui"]
    FrontApp --> Leptos["Leptos signals"]
    FrontApp --> LeptosRouter["leptos_router"]
    CoreLib --> Serde["serde / serde_json"]
    CoreLib --> Sha2["sha2"]
    FrontApp --> WebSys["web-sys"]
    FrontApp --> JsSys["js-sys"]
    CoreLib --> Transport["reqwest or gloo-net"]
```

- `front-core` exports shared frontend logic without coupling directly to application components.
- `front-app` consumes `front-core` and `front-ui` to build GraphQL operations, parse responses, render record views, manage workspace metadata, and dispatch scoped background tasks.
- Transport selection is conditional: `reqwest` for non-wasm targets and `gloo-net` plus related streaming libraries for wasm32.
- JS interop is imported through `js_sys` for browser diagnostics and time/date values.

**Diagram sources**
- [Cargo.toml:1-31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [lib.rs:1-16](file://rust/crates/front-core/src/lib.rs#L1-L16)
- [main.rs:57-84](file://rust/crates/front-app/src/main.rs#L57-L84)
- [client.rs:1-110](file://rust/crates/front-core/src/client.rs#L1-L110)

**Section sources**
- [Cargo.toml:1-31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [client.rs:1-110](file://rust/crates/front-core/src/client.rs#L1-L110)

## Performance Considerations

### Data Retrieval Strategy
Current metadata fetching performs sequential GraphQL calls for:
- Objects
- Views
- View fields
- View filters
- View sorts

This approach favors simplicity and correctness but incurs multiple network round trips before the UI becomes fully usable. Batch alternatives could reduce latency by combining these requests.

### Memory Footprint
Metadata is stored as:
- Raw JSON `Vec<Value>` inside `MetadataStore`
- Typed structures in `WorkspaceMetadata.data`
- Leptos signals holding clones or references where applicable

The design trades some repeated allocations for straightforward serialization fidelity. For very large workspaces, consider bounding:
- The maximum number of fields returned per request
- The number of cached views
- The number of command menu entries
- The size of draft collections

### Query-Cache Coexistence
Record query caching is optimized for:
- Canonicalized variable ordering
- Stable lookup by operation name and variables
- Record indexing
- Query-key binding for later invalidation

While useful for record data, query cache keys are not directly driven by metadata schema changes in this snapshot. Metadata-driven invalidation should be applied at the `WorkspaceMetadata` level rather than purely through record query cache invalidation.

### SSE Throughput
SSE decoding buffers incoming byte chunks and splits on SSE frame boundaries. Batched events are processed incrementally, which avoids full-document parsing in memory. This design reduces allocation pressure during steady streams of small updates.

### Formatter Caching
Datetime formatting uses the browser’s `Intl.DateTimeFormat`. In wasm32 builds, `cached_formatter` caches one formatter per IANA zone, avoiding repeated construction when multiple records share the same timezone. Detected timezone results are also cached once per process. This reduces the cost of repeated grid rendering.

[No sources needed since this section summarizes general performance behavior documented elsewhere]

## Troubleshooting Guide

### Symptom: UI Loads Before Metadata Is Ready
Check:
- Whether object metadata and views are empty
- Whether `MetadataStore.gate_is_open()` would return true
- Whether the fetcher successfully assembled `RecordMetadata`

Recommended steps:
1. Verify the metadata gate relies on non-empty object metadata and views.
2. Inspect response assembly in `fetch_record_metadata`.
3. Ensure downstream consumers wait for the generation counter to stop changing or for data to be non-null.

**Section sources**
- [metadata_store.rs:310-480](file://rust/crates/front-core/src/metadata_store.rs#L310-L480)
- [records.rs:60-200](file://rust/crates/front-app/src/records.rs#L60-L200)

### Symptom: Page Crashes After Route Change
Likely causes include:
- Background tasks reading disposed Leptos signals
- Scoped task ownership not used through `spawn_scoped`
- Unhandled WASM panics surfacing as obscure browser traps

Recommended steps:
1. Replace any remaining global `leptos::task::spawn_local` call near route-owned state with `crate::app::spawn_scoped`.
2. Confirm the selector owns the future and that its cancellation is tied to the component or effect that created it.
3. Check the browser console for the formatted Rust panic emitted by `install_panic_hook`.
4. Look for double route mounts caused by `leptos_router` rebuilding the matched nested route after loaders finish.

**Section sources**
- [app.rs:114-120](file://rust/crates/front-app/src/app.rs#L114-L120)
- [auth.rs:70-140](file://rust/crates/front-app/src/auth.rs#L70-L140)
- [head.rs:140-150](file://rust/crates/front-app/src/head.rs#L140-L150)
- [main.rs:57-84](file://rust/crates/front-app/src/main.rs#L57-L84)
- [record_index.rs:440-850](file://rust/crates/front-app/src/record_index.rs#L440-L850)

### Symptom: Metadata Changes Do Not Re-render
Check:
- Whether subscribers observe `WorkspaceMetadata.generation` or `revision`
- Whether `invalidate()` increments both counters
- Whether stale token or loading-token races cause handlers to discard results
- Whether SSE metadata events map to known entity keys and trigger reloads

Recommended steps:
1. Force `metadata_cache.invalidate()` when the auth token or workspace changes.
2. Add logging around SSE `MetadataEvent` handling.
3. Ensure the event consumer compares `updated_collection_hash` against stored hashes.

**Section sources**
- [app.rs:120-170](file://rust/crates/front-app/src/app.rs#L120-L170)
- [records.rs:180-220](file://rust/crates/front-app/src/records.rs#L180-L220)
- [sse.rs:1-200](file://rust/crates/front-core/src/sse.rs#L1-L200)

### Symptom: Queries Fail for Custom Field Types
Check:
- Whether field metadata contains valid `type`
- Whether `LabelIdentifierFieldMetadataId` points to an actual field
- Whether relation metadata is present for nested projections
- Whether composite subfield mappings cover the selected subfield

Recommended steps:
1. Validate the field shape using the test cases in the projection tests as a reference.
2. Handle unknown relation or morph fields gracefully.
3. Fallback to safe scalar projections when relation metadata is absent.

**Section sources**
- [projection.rs:1-170](file://rust/crates/front-core/src/projection.rs#L1-L170)
- [projection.rs:201-421](file://rust/crates/front-core/src/projection.rs#L201-L421)

### Symptom: Missing Metadata
Handling strategy:
- Gracefully skip malformed or incomplete metadata rows in typed accessors.
- Treat empty object or view collections as not ready.
- Use optional relation targets and fallback label fields.
- Surface explicit error messages from the load helper rather than crashing the UI.

Examples of graceful handling appear throughout:
- Typed list extraction skips items that cannot deserialize
- Parser helpers accept both plain arrays and connection-shaped responses
- Label identifier resolution falls back to a conventional name field
- Load helpers convert transport errors into user-visible strings

**Section sources**
- [metadata_store.rs:200-350](file://rust/crates/front-core/src/metadata_store.rs#L200-L350)
- [records.rs:200-323](file://rust/crates/front-app/src/records.rs#L200-L323)

### Symptom: Create View Mutation Rejected for View Type
Check whether the frontend sends an uppercase view type to the metadata API. The required values are:
- `TABLE`
- `KANBAN`
- `CALENDAR`
- `LIST`

Use `RecordViewType::as_str()` for outbound mutations and `RecordViewType::parse()` for inbound values, since parsing is intentionally case-insensitive.

**Section sources**
- [record_views.rs:18-46](file://rust/crates/front-app/src/record_views.rs#L18-L46)
- [record_views.rs:582-589](file://rust/crates/front-app/src/record_views.rs#L582-L589)

### Symptom: Date Cells Display Unexpectedly or Differ From Datetime Cells
Expected behavior:

- Datetime cells are reformatted according to the active viewer timezone, so they can shift across day boundaries.
- Date-only cells stay pinned to their stored UTC date value and do not shift with the viewer timezone.
- Relative date labels use the naïve current date, not the viewer-adjusted date.

Common checks:

1. Confirm the cell is receiving a date string in `%Y-%m-%d` format versus an ISO datetime.
2. Verify whether `displayFormat = "RELATIVE"` is set, because relative labels depend on the current date.
3. Confirm `GridTimezone::viewer()` resolves the intended timezone.
4. Test with `format_date_time_at` and an explicit `GridTimezone::OffsetMinutes(...)` when browser `Intl.DateTimeFormat` is unavailable.
5. Inspect the browser console for the formatted panic hook output if renderer code accesses disposed Leptos signals during background formatting or data loading.

**Section sources**
- [date_format.rs:230-270](file://rust/crates/front-core/src/date_format.rs#L230-L270)
- [date_format.rs:310-420](file://rust/crates/front-core/src/date_format.rs#L310-L420)
- [date_format.rs:480-558](file://rust/crates/front-core/src/date_format.rs#L480-L558)
- [record_fields.rs:340-370](file://rust/crates/front-core/src/record_fields.rs#L340-L370)

## Browser Verification Tools

Three Node.js tools drive the create-view workflow in a real browser, capture mutation traffic, and validate the end-to-end behavior of the cached metadata flow.

### Tool Inventory

| Tool | Purpose | Main Outputs |
|---|---|---|
| `tools/verify-create-view-flow.mjs` | Exercises the create-view flow in a live browser and asserts structural outcomes | `parity/ui/create-view-flow-evidence.json` |
| `tools/capture-view-mutation-shapes.mjs` | Sends representative metadata mutations directly against the server and captures request/response shapes | `parity/ui/create-view-mutations.json` |
| `tools/ui-parity-cdp.mjs` | Starts headless Chrome, opens a CDP session, and exposes page automation plus network response inspection | reusable `openSession()` interface |

### Shared State Requirement
Both verification scripts expect a signed-in browser session in `/tmp/nudge-uiv-state.json` unless overridden by `NUDGE_UIV_STATE`. Each file reads `state.base` and `state.accessToken`, so stale credentials or an unrelated server base will produce authorization failures.

The file is intentionally excluded from version control because it contains short-lived secrets and workspace configuration.

**Section sources**
- [verify-create-view-flow.mjs:3-7](file://rust/tools/verify-create-view-flow.mjs#L3-L7)
- [capture-view-mutation-shapes.mjs:3-9](file://rust/tools/capture-view-mutation-shapes.mjs#L3-L9)
- [ui-parity-cdp.mjs:1-120](file://rust/tools/ui-parity-cdp.mjs#L1-L120)
- [HANDOFF-2026-11-29.md:59-71](file://rust/HANDOFF-2026-11-29.md#L59-L71)

### Create-Flow Verifier
`verify-create-view-flow.mjs` runs against the Nudge server and validates:

1. A `people` object exists and has a `name` field.
2. An `INDEX` view exists for that object.
3. Source filters and sorts are seeded only when missing.
4. The browser UI shows table columns, record counts, and the correct picker label.
5. Creating a new view emits exactly four metadata mutations:
   - `createView`
   - `createManyViewFields`
   - `createViewFilter`
   - `createViewSort`
6. Column headers match the newly created view fields.
7. The newly created view persists through a hard reload.

It inspects DOM elements through `.record-table-head`, `.view-picker-trigger`, `.record-table-row`, and `.record-count`, then compares captured mutation operation names against the expected set.

```mermaid
sequenceDiagram
    participant Runner as "verify-create-view-flow.mjs"
    participant Server as "Server /metadata"
    participant CDP as "ui-parity-cdp.mjs"
    participant Browser as "Headless Chrome"
    participant Target as "Record index page"

    Runner->>Server: Read objects, views, viewFields
    Runner->>CDP: openSession()
    CDP->>Browser: Headless launch + CDP
    Runner->>Target: Navigate to /objects/people
    Target->>Server: Render from cached workspace metadata
    Browser->>Runner: DOM and picker label snapshot
    Runner->>Target: Open view picker and create view
    Target->>Server: createView + three related mutations
    Runner->>Runner: Assert mutation count, labels, reload retention
    Runner->>Runner: Write create-view-flow-evidence.json
```

**Diagram sources**
- [verify-create-view-flow.mjs:154-205](file://rust/tools/verify-create-view-flow.mjs#L154-L205)
- [verify-create-view-flow.mjs:353-420](file://rust/tools/verify-create-view-flow.mjs#L353-L420)
- [ui-parity-cdp.mjs:12-120](file://rust/tools/ui-parity-cdp.mjs#L12-L120)

### Mutation Shape Recorder
`capture-view-mutation-shapes.mjs` is more prescriptive than the verifier. It:

1. Reads authenticated session state.
2. Finds the `people` object and `name` field.
3. Sends four representative mutations directly to `/metadata`.
4. Serializes the complete request payload and server response for each mutation.
5. Writes evidence to `parity/ui/create-view-mutations.json`.

The recorded mutations exercise the exact server contract consumed by the record index when creating a view from the current filtered/sorted view.

**Section sources**
- [capture-view-mutation-shapes.mjs:1-100](file://rust/tools/capture-view-mutation-shapes.mjs#L1-L100)

### CDP Session Interface
`ui-parity-cdp.mjs` launches Chrome with CDP and exposes:

- `goto(url)`
- `evaluate(expression)`
- `setCookie(name, value, url)`
- `responseBody(requestId)`
- `reload(ignoreCache)`
- `screenshot()`
- `tab.automation`
- `onMessage(listener)` for CDP protocol messages

The create-flow verifier passes `{ port: 9334 }` so it does not conflict with the default parity port, and it attaches `Network.enable` listeners to capture `/metadata` request bodies, response status, MIME type, and decoded body content.

**Section sources**
- [ui-parity-cdp.mjs:12-179](file://rust/tools/ui-parity-cdp.mjs#L12-L179)
- [verify-create-view-flow.mjs:154-205](file://rust/tools/verify-create-view-flow.mjs#L154-L205)

## Appendix

### Cache Warm-up Strategy
Given the current multi-request fetch pattern, recommended warm-up order is:
1. Minimal gateway metadata, if available
2. Object metadata
3. View metadata
4. Command menu and UI-enabling metadata
5. Remaining view configuration

This minimizes time-to-first-usable-screen while preserving incremental readiness.

### Cache Invalidation Policy
Proposed policies, adapted to the existing store:
- Invalidate everything when the authenticated user or workspace identity changes
- Selectively invalidate `ObjectMetadataItems` and `Views` when their collection hashes change
- Refresh only affected entity kinds when delta updates provide reliable `metadataName`
- Reject or log unexpected collection-name mappings

### Cache Size Limits and Eviction
The current `MetadataStore` does not implement:
- Explicit capacity limits
- LRU eviction
- TTL-based expiration
- Draft-vs-current conflict resolution beyond simple replacement

Operational recommendations:
- Apply hard caps on the number of cached views and command-menu items
- Drop draft data on successful full refresh unless a user-initiated pending edit is detected
- Persist metadata across sessions only when strongly supported by the upstream schema compatibility contract
- Export a debug snapshot containing entity counts, statuses, and stored hashes for diagnostics

### Debugging Tools
Useful diagnostics available today or easily added:

| Diagnostic | Current Access |
|---|---|
| List all metadata entity keys | `MetadataEntityKey::ALL` |
| Read raw entity slice | `state(key)` or `current(key)` |
| Read typed entity slice | `current_typed::<T>(key)` |
| Check readiness | `gate_is_open()` |
| Check collection staleness | `is_stale(key, hash)` |
| Observe workspace metadata changes | `WorkspaceMetadata.generation`, `.revision` |
| Observe loaded state | `WorkspaceMetadata.data` and loaded/error tokens |
| Inspect query cache keys | `QueryCache.keys()` iterator |
| Inspect record indices | `RecordIndex.get` and `queries_referencing` |
| Inspect SSE payload shape | `SseEvent` variants |
| Capture create-view mutation evidence | `verify-create-view-flow.mjs` |
| Record server mutation request/response shapes | `capture-view-mutation-shapes.mjs` |
| Inspect CDP network bodies | `ui-parity-cdp.mjs.responseBody` |
| Check grid timezone | `GridTimezone::viewer()` and `user_timezone()` |
| Mutate grid timezone temporarily | `set_user_timezone(Some("..."))` |

**Section sources**
- [metadata_store.rs:310-520](file://rust/crates/front-core/src/metadata_store.rs#L310-L520)
- [query_cache.rs:1-180](file://rust/crates/front-core/src/query_cache.rs#L1-L180)
- [sse.rs:1-200](file://rust/crates/front-core/src/sse.rs#L1-L200)
- [date_format.rs:250-520](file://rust/crates/front-core/src/date_format.rs#L250-L520)
- [verify-create-view-flow.mjs:353-399](file://rust/tools/verify-create-view-flow.mjs#L353-L399)
- [capture-view-mutation-shapes.mjs:1-100](file://rust/tools/capture-view-mutation-shapes.mjs#L1-L100)
- [ui-parity-cdp.mjs:12-179](file://rust/tools/ui-parity-cdp.mjs#L12-L179)

## Conclusion
The Nudge metadata caching store is a layered system:

- `MetadataStore` is the typed, enumerable model behind per-entity state and collection-hash tracking.
- `WorkspaceMetadata` coordinates loading, invalidation, and Leptos-reactive presentation.
- The projection layer converts upstream schema into usable object and field models and query projections.
- The `GridTimezone` layer ensures datetime formatting respects a user-preferred IANA timezone, browser-detected timezone, or numeric UTC offset, while keeping date-only values pinned to their stored date.
- Query caches and record indexes optimize record data access alongside schema availability.
- SSE infrastructure captures upstream metadata deltas and record mutations, providing the foundation for offline-aware delta updates.
- Scoped task boundaries keep background metadata tasks safe against router-driven route rebuilds.
- Panics surface through the browser console rather than failing silently as opaque WASM traps.
- View-type serialization and picker label observation ensure the create-view flow communicates with the metadata API in a compatible form.
- Browser verification tools validate both the UI state and the server-boundary mutation contracts.

To make this a fully offline-first, size-bounded, and highly responsive system, future work should focus on:
- Explicit cache capacity and eviction
- Session-persistent metadata with version reconciliation
- Full SSE-to-store integration and selective entity invalidation
- Optional batching of metadata requests
- Rich debugging endpoints for exportable cache snapshots
- Filter and sort persistence wired to the metadata mutations documented by `capture-view-mutation-shapes.mjs`
- A public API for changing `GridTimezone` outside of `set_user_timezone`, if the persistence strategy for viewer timezone preferences evolves independently of application settings