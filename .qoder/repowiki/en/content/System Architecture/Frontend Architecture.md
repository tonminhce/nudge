# Frontend Architecture

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [front-app/Cargo.toml](file://rust/crates/front-app/Cargo.toml)
- [front-core/Cargo.toml](file://rust/crates/front-core/Cargo.toml)
- [front-ui/Cargo.toml](file://rust/crates/front-ui/Cargo.toml)
- [front-app/index.html](file://rust/crates/front-app/index.html)
- [front-app/src/main.rs](file://rust/crates/front-app/src/main.rs)
- [front-app/src/app.rs](file://rust/crates/front-app/src/app.rs)
- [front-app/src/auth.rs](file://rust/crates/front-app/src/auth.rs)
- [front-app/src/layout.rs](file://rust/crates/front-app/src/layout.rs)
- [front-app/src/records.rs](file://rust/crates/front-app/src/records.rs)
- [front-app/src/record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [front-app/src/record_views.rs](file://rust/crates/front-app/src/record_views.rs)
- [front-core/src/lib.rs](file://rust/crates/front-core/src/lib.rs)
- [front-core/src/client.rs](file://rust/crates/front-core/src/client.rs)
- [front-core/src/query_cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [front-core/src/optimistic.rs](file://rust/crates/front-core/src/optimistic.rs)
- [front-core/src/projection.rs](file://rust/crates/front-core/src/projection.rs)
- [front-core/src/metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [front-core/src/sse.rs](file://rust/crates/front-core/src/sse.rs)
- [front-ui/src/lib.rs](file://rust/crates/front-ui/src/lib.rs)
- [front-ui/src/components.rs](file://rust/crates/front-ui/src/components.rs)
- [front-ui/src/components/menu.rs](file://rust/crates/front-ui/src/components/menu.rs)
- [front-ui/src/components/theme.rs](file://rust/crates/front-ui/src/components/theme.rs)
- [front-ui/src/tokens.rs](file://rust/crates/front-ui/src/tokens.rs)
- [front-ui/src/icons.rs](file://rust/crates/front-ui/src/icons.rs)
- [front-ui/src/components/table.rs](file://rust/crates/front-ui/src/components/table.rs)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Conclusion

## Introduction
This document describes Nudge’s frontend architecture. The application is a Leptos client-side-rendered (CSR) web app built in Rust and compiled to WebAssembly. It ships as static assets served through Trunk, communicates with the Rust server over HTTP GraphQL, and can be embedded in a Tauri desktop shell. The design separates three front-end crates:

- `nudge-front-app`: routes, authentication state, workspace layout, and feature pages.
- `nudge-front-core`: GraphQL transport, query cache, optimistic mutation engine, metadata store, event streaming, and projection helpers.
- `nudge-front-ui`: shared Leptos component primitives, generated icon set, and theme token API.

The UI is reactive. Changes to Leptos signals immediately update components, while the core layer manages network state, cached GraphQL payloads, optimistic updates, and real-time events. Task execution inside both `front-app` and `front-ui` uses scoped cancellation so long-running background work aborts when its owner view unmounts rather than trapping the WASM instance after route transitions.

**Section sources**
- [README.md:1-80](file://README.md#L1-L80)
- [front-app/Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [front-core/Cargo.toml:1-31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [front-ui/Cargo.toml:1-24](file://rust/crates/front-ui/Cargo.toml#L1-L24)

## Project Structure
At build time, `index.html` declares CSS layers, loads light/dark tokens, fonts, animations, and registers the wasm entry point. On the web, the browser runs `wasm_start`, which installs a panic hook that prints Rust panics to the browser console and then mounts the Leptos `App` into a root element or the body depending on availability.

```mermaid
flowchart TD
    HTML["index.html<br/>Trunk entry"] --> Entry["main.rs<br/>wasm_start()"]
    Entry --> PanicHook["Install panic hook"]
    PanicHook --> Start["start()<br/>mount App"]
    Start --> Router["app.rs<br/>Leptos Router + Routes"]
    Router --> Layout["layout.rs<br/>WorkspaceLayout"]
    Router --> Pages["Feature pages<br/>Auth, records, settings"]
```

Key responsibilities by file:

| Layer | Responsibility | Primary files |
|---|---|---|
| Runtime entry | Installs a browser-console panic hook, guards against double mounting, mounts Leptos `App` | `main.rs` |
| Shell | Router, route tree, auth signal context, theme context, favicon/title setup | `app.rs` |
| Workspace shell | Auth-gated sidebar, header, user display, navigation to record indexes | `layout.rs` |
| Authentication | Two-step sign-in/sign-up flow, persisted token/workspace/user, password reset | `auth.rs` |
| Records layer | Metadata fetching, record querying, relation options, mutations, optimistic snapshots, view picker labels, column visibility menu items | `records.rs`, `record_index.rs` |
| View models | Parsed and serialized `RecordViewType` values matching the server contract | `record_views.rs` |
| Core transport | Endpoint URLs, GraphQL request/response envelope, browser vs reqwest clients | `client.rs` |
| Data caching | Query cache keyed by operation and variables; per-record index and subscription tracking | `query_cache.rs` |
| Optimistic updates | Record-index-patched snapshots that rollback when mutations fail | `optimistic.rs` |
| Schema projection | Object/field metadata models, recursive field projection for GraphQL queries | `projection.rs` |
| Metadata model | Parsed object, view, filter, sort, field, permission-related metadata structures | `metadata_store.rs` |
| Real-time events | SSE decoding for record events, metadata events, queue job events | `sse.rs` |
| UI library | Reusable components, icons, color/space/radius tokens, theme scope | `components.rs`, `icons.rs`, `tokens.rs`, `theme.rs` |
| Menu model | Menu definitions carrying separate stable `value`s and display `label`s | `menu.rs` |

**Section sources**
- [front-app/index.html:1-89](file://rust/crates/front-app/index.html#L1-L89)
- [front-app/src/main.rs:1-L97](file://rust/crates/front-app/src/main.rs#L1-L97)

## Core Components

### Leptos Application Shell
`App` is the top-level Leptos component. It provides:

- Global contexts for authentication state, workspace access, metadata cache, command-menu open state, and theme.
- A `Router` wrapping `WorkspaceLayout` for authenticated routes and separate public routes such as `/welcome`, verification, reset, gallery, and stubbed feature placeholders.
- Theme application via class names and `color-scheme` attributes applied to the document element.
- Automatic system preference detection and listener changes for `prefers-color-scheme`.
- Initial loading of client configuration into the workspace access context.
- A `spawn_scoped` helper backed by `leptos::task::spawn_local_scoped_with_cancellation`, intended for page-level background futures that must not outlive the owner view.

Routes include:

| Route pattern | Purpose |
|---|---|
| `/welcome` | Public authentication page |
| `/verify-email`, `/reset-password/:token`, `/invite/:hash` | Flow placeholders |
| `/gallery` | UI component gallery |
| `/objects/:plural`, `/objects/:plural/:id` | Record list views |
| `/object/:singular/:id` | Single record show/edit |
| `/settings/*rest` | Settings surface |
| Remaining paths | Not found or stub pages |

**Section sources**
- [front-app/src/app.rs:1-L353](file://rust/crates/front-app/src/app.rs#L1-L353)
- [front-app/src/app.rs:110-L117](file://rust/crates/front-app/src/app.rs#L110-L117)

### Browser Task Cancellation
When the router rebuilds matched nested routes, downstream loaders may resolve while an earlier component instance has already been disposed. Without scoped cancellation, in-flight tasks created by those earlier instances still run after the owner disappears. A later read of a disposed signal triggers a WASM trap, and because Rust panics default to aborting the runtime, this surfaces as a dead page.

To fix this:

- `front-app::app::spawn_scoped` wraps `leptos::task::spawn_local_scoped_with_cancellation`.
- `front-ui::lib` exposes the same helper for background operations in the UI crate.
- Background metadata and rendering tasks owned by each component must use the scoped variant instead of plain `spawn_local`.

```mermaid
sequenceDiagram
    participant Router as "Leptos Router"
    participant PageA as "Route page A"
    participant PageB as "Route page B"
    participant Task as "Background task"

    Router->>PageA: Mount first match
    PageA->>Task: spawn_local_scoped_with_cancellation(...)
    Router->>PageA: Dispose previous match after loader resolves
    Note over PageA,Task: Owner gone before Task completes
    Task-->>Router: Aborted with owner
    Router->>PageB: Mount second match
```

**Diagram sources**
- [front-app/src/app.rs:110-L117](file://rust/crates/front-app/src/app.rs#L110-L117)
- [front-ui/src/lib.rs:10-L15](file://rust/crates/front-ui/src/lib.rs#L10-L15)

**Section sources**
- [front-app/src/app.rs:105-L120](file://rust/crates/front-app/src/app.rs#L105-L120)
- [front-ui/src/lib.rs:1-L16](file://rust/crates/front-ui/src/lib.rs#L1-L16)

### WASM Panic Hook
On WebAssembly builds, `wasm_start` calls `install_panic_hook` before mounting the app. If any Rust code panics, the hook formats the diagnostic and writes it to `console.error`. Without it, WASM traps appeared as opaque JavaScript failures such as `RuntimeError: unreachable`.

This hook does not recover from panics; it makes them visible in the browser developer tools so debugging a failing component, metadata task, or serialization step no longer requires inspecting raw WASM logs.

**Section sources**
- [front-app/src/main.rs:52-L82](file://rust/crates/front-app/src/main.rs#L52-L82)

### Tauri Desktop Wrapper
The repository README states that Nudge exposes a desktop app using Tauri 2, sharing the same UI across Windows, macOS, and Linux. While the current crate structure emphasizes the web application bundle, the architectural contract is straightforward:

- The server runs independently.
- The same Leptos Wasm/static asset bundle renders inside either a browser or a Tauri WebView.
- Tauri provides the native shell; the app still uses its stored server URL, bearer token, and routing.

There is no dedicated desktop Rust source shown in this snapshot; the frontend remains a self-contained Leptos CSR bundle launched by Tauri.

```mermaid
graph TB
    OS["Operating System<br/>Windows · macOS · Linux"] --> Tauri["Tauri 2 shell"]
    Tauri --> Wasm["Nudge front-app Wasm bundle"]
    Wasm --> Server["Nudge Rust server"]
    Wasm --> Postgres["Postgres database"]
```

**Diagram sources**
- [README.md:80-L170](file://README.md#L80-L170)

**Section sources**
- [README.md:80-L170](file://README.md#L80-L170)

### Reactive State Model
The application uses Leptos `RwSignal`, `Memo`, and `Effect` for reactive state, along with `web-sys` storage APIs for persistence.

| State | Type | Persistence | Lifecycle |
|---|---|---|---|
| Authentication token, workspace ID, current user | `RwSignal<Option<T>>` | Local storage under `nudge.*` | Set during sign-in; cleared on sign-out |
| Permissions | `RwSignal<PermissionContext>` | None at startup | Derived from current user |
| Client configuration | `RwSignal<ClientConfig>` | None | Loaded once on app start |
| Workspace metadata | `WorkspaceMetadata` context | In-process cache | Invalidated when auth clears; reloaded per token |
| Theme scheme | `RwSignal<Scheme>` | Local storage | Toggled by `ThemeToggle`; defaults to system preference |

Reactivity rules:

- Clearing the auth token invalidates metadata and resets permissions.
- Changing the theme sets root class and style attributes.
- Navigating to authenticated routes guards against missing tokens.
- Page effects respond to parameter and query changes without recomputing unrelated logic through memoization.

**Section sources**
- [front-app/src/app.rs:1-L200](file://rust/crates/front-app/src/app.rs#L1-L200)
- [front-app/src/auth.rs:1-L120](file://rust/crates/front-app/src/auth.rs#L1-L120)
- [front-app/src/layout.rs:1-L120](file://rust/crates/front-app/src/layout.rs#L1-L120)

## Architecture Overview
The frontend follows a layered client architecture:

1. **Component layer**: Leptos components consume contextual React-like signals and memoized values.
2. **Domain layer (`front-app`)**: Feature code such as record index/show, side panels, settings, and command menu orchestrate actions.
3. **Core layer (`front-core`)**: Encapsulates transport abstraction, query cache, optimistic mutation snapshots, metadata parsing, GraphQL projections, and SSE event decoding.
4. **Server boundary**: REST metadata endpoints and GraphQL cores.
5. **UI primitive layer (`front-ui`)**: Presentational components, icons, and generated design tokens.

```mermaid
sequenceDiagram
    participant User as "User"
    participant App as "Leptos App"
    participant Records as "Front-app records"
    participant Core as "front-core client"
    participant Cache as "QueryCache"
    participant Server as "GraphQL /metadata and /graphql"
    participant Store as "Local storage"

    User->>App: Navigate to object route
    App->>Records: Load object and record
    Records->>Core: Build query + execute
    Core->>Server: POST JSON GraphQL request
    Server-->>Core: Response value
    Core-->>Records: Value from data payload
    Records->>Cache: Index record and mark success
    Records->>Store: Persist token if authenticating
    Records-->>App: Reactive signals updated
    App-->>User: Optimistically rendered UI
```

**Diagram sources**
- [front-app/src/records.rs:120-L200](file://rust/crates/front-app/src/records.rs#L120-L200)
- [front-core/src/client.rs:1-L140](file://rust/crates/front-core/src/client.rs#L1-L140)
- [front-core/src/query_cache.rs:1-L120](file://rust/crates/front-core/src/query_cache.rs#L1-L120)

**Section sources**
- [front-app/Cargo.toml:1-L23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [front-core/Cargo.toml:1-L31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [front-ui/Cargo.toml:1-L24](file://rust/crates/front-ui/Cargo.toml#L1-L24)

## Detailed Component Analysis

### Client-Side API Communication
The GraphQL client abstraction supports two implementations behind `GraphQLClient`:

| Platform | Client type | Transport | Authorization |
|---|---|---|---|
| Browser (`wasm32`) | `BrowserGraphQLClient` | `gloo-net` request API | Bearer token header or credentials-based session cookie behavior |
| Non-browser builds | `ReqwestGraphQLClient` | `reqwest` | Bearer token header or explicit cookie header |

Request construction details:

- Endpoints are fixed: `/metadata` and `/graphql`.
- Requests carry `query`, optional `variables`, and optional `operationName`.
- Successful responses are decoded through `GraphQlResponse`; non-empty `errors` raise a GraphQL error variant.
- Non-JSON or unsuccessful status codes map to typed client errors.
- The browser implementation validates an absolute base URL and selects browser credentials based on whether a bearer token is used.

```mermaid
flowchart TD
    Start["Client.execute(base_url, query, options)"] --> Validate{"Absolute HTTP(S) URL?"}
    Validate -->|No| ErrorBase["InvalidBaseUrl error"]
    Validate -->|Yes| BuildUrl["Build endpoint URL"]
    BuildUrl --> BuildBody["Build {query, variables, operationName}"]
    BuildBody --> AttachAuth{"Has bearer token?"}
    AttachAuth -->|Yes| UseHeader["Attach authorization header"]
    AttachAuth -->|No| UseCookies["Use credentials cookies"]
    UseHeader --> Send["Send HTTP POST"]
    UseCookies --> Send
    Send --> Decode["Decode JSON response"]
    Decode --> CheckErrors{"GraphQL errors?"}
    CheckErrors -->|Yes| GraphQLError["ClientError::GraphQl"]
    CheckErrors -->|No| Success["Return data"]
```

**Diagram sources**
- [front-core/src/client.rs:90-L210](file://rust/crates/front-core/src/client.rs#L90-L210)
- [front-core/src/client.rs:210-L350](file://rust/crates/front-core/src/client.rs#L210-L350)

**Section sources**
- [front-core/src/client.rs:1-L200](file://rust/crates/front-core/src/client.rs#L1-L200)
- [front-core/src/client.rs:200-L417](file://rust/crates/front-core/src/client.rs#L200-L417)

### Metadata and Record Fetching
Record metadata is fetched by parallel GraphQL operations against the metadata endpoint:

- Objects
- Views
- View fields
- View filters
- View sorts

These responses are combined into `RecordMetadata`, whose `view_metadata` carries the parsed runtime view shape. Feature pages then use the `find_many_query` builder and record field helpers to generate data requests based on the loaded schema.

```mermaid
sequenceDiagram
    participant Component as "RecordShowPage"
    participant Context as "WorkspaceMetadata"
    participant Builder as "query_builder"
    participant FieldHelpers as "record_fields"
    participant Transport as "GraphQLClient"
    participant Cache as "QueryCache / RecordIndex"

    Component->>Context: load(token)
    Context->>Transport: objects/views/view* queries
    Transport-->>Context: Raw GraphQL values
    Context-->>Component: Parsed metadata
    Component->>Builder: find_many_query(object, args)
    Component->>FieldHelpers: editable/show fields
    Component->>Transport: Execute data query
    Transport-->>Component: Response value
    Component->>Cache: Bind query, index record
    Component-->>Component: Signals update and render
```

**Diagram sources**
- [front-app/src/records.rs:1-L120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [front-app/src/pages.rs:1-L80](file://rust/crates/front-app/src/pages.rs#L1-L80)

**Section sources**
- [front-app/src/records.rs:1-L120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [front-core/src/projection.rs:1-L120](file://rust/crates/front-core/src/projection.rs#L1-L120)
- [front-core/src/metadata_store.rs:1-L120](file://rust/crates/front-core/src/metadata_store.rs#L1-L120)

### Optimistic UI Updates
The optimistic engine centers around a local record index and query cache rather than ad-hoc in-component state:

1. Edit, attach, or detach a relation on a record.
2. Update the record index.
3. Find every query referencing that record.
4. Patch cached query results for those queries immediately.
5. Mark affected entries as successful so the UI stays responsive.
6. Return a snapshot containing before-states for rollback.
7. Rollback restores previous query payloads and the original indexed record.

```mermaid
flowchart TD
    Edit["edit_field(object, id, field, value)"] --> Clone["Read before record"]
    Clone --> Update["Set field on clone and index"]
    Update --> FindKeys["Find queries referencing record"]
    FindKeys --> PatchCache["Patch each cached query result"]
    PatchCache --> Snapshot["Create OptimisticSnapshot"]
    Snapshot --> MutationCommit{"Mutation succeeded?"}
    MutationCommit -->|Yes| Invalidate["Invalidate optimistic state after server data arrives"]
    MutationCommit -->|No| Rollback["rollback(snapshot)"]
    Rollback --> RestoreCache["Restore cached query data"]
    RestoreCache --> RestoreRecord["Restore before record"]
```

**Diagram sources**
- [front-core/src/optimistic.rs:1-L120](file://rust/crates/front-core/src/optimistic.rs#L1-L120)
- [front-core/src/query_cache.rs:120-L220](file://rust/crates/front-core/src/query_cache.rs#L120-L220)

**Section sources**
- [front-core/src/optimistic.rs:1-L200](file://rust/crates/front-core/src/optimistic.rs#L1-L200)
- [front-core/src/query_cache.rs:1-L120](file://rust/crates/front-core/src/query_cache.rs#L1-L120)

### Real-Time Synchronization
Real-time updates flow through Server-Sent Events. The client defines subscription payloads, including an `OnEventSubscription` GraphQL subscription. Decoded frames contain:

- Object record events with associated query IDs.
- Metadata events.
- Queue job progress events.
- Ready and ping signals.

The subscription identifies records, operations, and collections so consumers can invalidate caches or trigger targeted refetches instead of reloading the whole app.

```mermaid
sequenceDiagram
    participant App as "Frontend"
    participant SSE as "SSE decoder"
    participant Cache as "QueryCache"
    participant Optimistic as "OptimisticEngine"
    participant Components as "Leptos components"

    App->>SSE: Subscribe to stream
    SSE-->>App: Ready with event stream ID
    SSE-->>App: ObjectRecord/Metadata/QueueJob event
    App->>Cache: Invalidate or mark keys referenced by queryIds
    App->>Optimistic: Discard pending snapshots for affected records
    Cache-->>Components: Reactive signals propagate change
    Components-->>App: Re-render only affected views
```

**Diagram sources**
- [front-core/src/sse.rs:1-L120](file://rust/crates/front-core/src/sse.rs#L1-L120)
- [front-core/src/query_cache.rs:80-L120](file://rust/crates/front-core/src/query_cache.rs#L80-L120)

**Section sources**
- [front-core/src/sse.rs:1-L200](file://rust/crates/front-core/src/sse.rs#L1-L200)

### Routing Control Flow
`WorkspaceLayout` performs several integration points between routing, authentication, metadata, and navigation:

- Reads the current auth state and navigates to `/welcome` when unauthenticated.
- Loads the current user and derives permission context.
- Loads workspace metadata and builds visible navigation items.
- Renders the header, sidebar drawer, `Outlet`, command menu invocation, and routed side panel.

The router itself composes `ParentRoute` for authenticated areas, child routes for object indexes and records, and stubbed feature routes for workflows, agents, chat, inbox, home, and pages.

```mermaid
flowchart TD
    Route["/objects/:plural or /object/:singular/:id"] --> Layout["WorkspaceLayout"]
    Layout --> Guard{"Has auth token?"}
    Guard -->|No| Welcome["Redirect to /welcome"]
    Guard -->|Yes| LoadUser["Load current user"]
    LoadUser --> LoadMeta["Load workspace metadata"]
    LoadMeta --> Render["Render Outlet"]
    Render --> RecordIndex["RecordIndexPage"]
    Render --> RecordShow["RecordShowPage"]
    Render --> Settings["SettingsPage"]
```

**Diagram sources**
- [front-app/src/layout.rs:1-L120](file://rust/crates/front-app/src/layout.rs#L1-L120)
- [front-app/src/app.rs:230-L347](file://rust/crates/front-app/src/app.rs#L230-L347)

**Section sources**
- [front-app/src/app.rs:200-L353](file://rust/crates/front-app/src/app.rs#L200-L353)
- [front-app/src/layout.rs:1-L200](file://rust/crates/front-app/src/layout.rs#L1-L200)

### Create View Workflow and Record View Types
The Create View workflow exercises a multi-step path: opening a Columns visibility menu, creating a new named view, selecting it from the view picker, persisting the selection locally, and sending mutations for initial view fields, filters, and sorts.

#### RecordViewType Serialization
The server's `type` argument accepts canonical uppercase enum variants such as `TABLE`, `KANBAN`, `CALENDAR`, and `LIST`. `RecordViewType` now serializes these forms through its `as_str` method, ensuring that `createView` requests match the API contract. Parsing normalizes input to lowercase, so incoming metadata like `"table"` still maps to `RecordViewType::Table`.

| Enum variant | Canonical API string | Notes |
|---|---:|---|
| `Table` | `TABLE` | Default view type |
| `Kanban` | `KANBAN` | Board-style view |
| `Calendar` | `CALENDAR` | Calendar-based view |
| `List` | `LIST` | Compact list view |

Tests verify both the lowercase input mapping and the uppercase output encoding.

```mermaid
flowchart LR
    Parse["Incoming metadata value<br/>e.g. 'table'"] --> Normalize["to_lowercase()"]
    Normalize --> Variant["RecordViewType"]
    Variant --> Serialize["as_str() → uppercase"]
    Serialize --> CreateView["Server contract<br/>'TABLE', 'KANBAN', ..."]
```

**Diagram sources**
- [front-app/src/record_views.rs:20-L50](file://rust/crates/front-app/src/record_views.rs#L20-L50)
- [front-app/src/record_views.rs:572-L588](file://rust/crates/front-app/src/record_views.rs#L572-L588)

**Section sources**
- [front-app/src/record_views.rs:20-L50](file://rust/crates/front-app/src/record_views.rs#L20-L50)
- [front-app/src/record_views.rs:572-L588](file://rust/crates/front-app/src/record_views.rs#L572-L588)

#### View Picker Label Fix
The selected view label displayed by the picker trigger was previously read statically, causing it to remain stale—such as `All`—after another view was selected. The corrected implementation reads the memoized `selected_view_label` reactively during render, so switching a different active view updates the trigger label.

```mermaid
sequenceDiagram
    participant Picker as "View Picker UI"
    participant Memo as "selected_view_label"
    participant ViewSignal as "active view selection"

    ViewSignal->>Memo: Recompute memo
    Picker->>Memo: Read label reactively
    Memo-->>Picker: Current view name
    Picker-->>User: Updated trigger label
```

**Diagram sources**
- [front-app/src/record_index.rs:948-L948](file://rust/crates/front-app/src/record_index.rs#L948-L948)
- [front-app/src/record_index.rs:1248-L1248](file://rust/crates/front-app/src/record_index.rs#L1248-L1248)

**Section sources**
- [front-app/src/record_index.rs:940-L960](file://rust/crates/front-app/src/record_index.rs#L940-L960)
- [front-app/src/record_index.rs:1240-L1255](file://rust/crates/front-app/src/record_index.rs#L1240-L1255)

#### MenuItemDef Stable Value for Duplicate Labels
Some standard objects contain multiple fields with the same label—for example, two fields labelled `Emails`. Addressing a menu item by its display label alone cannot distinguish them. `MenuItemDef` now carries a distinct `value` field alongside `label`. For ordinary items, `MenuItemDef::new(label)` initializes `value` from the label, preserving previous behavior. For addressable fields, consumers call `MenuItemDef::with_value(&label, &id)` so hidden and visible field toggles resolve by field identifier.

```mermaid
classDiagram
    class MenuItemDef {
        +label : String
        +value : String
        +selected : bool
        +disabled : bool
        +accent : str
        +icon : Option<str>
        +new(label)
        +with_value(label, value)
        +selected(label)
    }

    MenuItemDef --> MenuItemDef : "with_value overrides value"
```

**Diagram sources**
- [front-ui/src/components/menu.rs:45-L80](file://rust/crates/front-ui/src/components/menu.rs#L45-L80)
- [front-app/src/record_index.rs:1267-L1287](file://rust/crates/front-app/src/record_index.rs#L1267-L1287)
- [front-app/src/record_index.rs:1330-L1332](file://rust/crates/front-app/src/record_index.rs#L1330-L1332)

**Section sources**
- [front-ui/src/components/menu.rs:45-L80](file://rust/crates/front-ui/src/components/menu.rs#L45-L80)
- [front-app/src/record_index.rs:1260-L1340](file://rust/crates/front-app/src/record_index.rs#L1260-L1340)

### UI Component Library Architecture
`front-ui` organizes reusable presentation concerns:

| Area | Responsibility |
|---|---|
| `components` | Button, input, table, dialog, toast, popover, side panel, checkbox, switch, tabs, badges, chips, menus, tooltips, and related overlay support utilities |
| `icons` | Generated Tabler icon definitions, custom icon mapping, stroke scaling, and SVG rendering helpers |
| `tokens` | Color, spacing, radius, typography, shadow, and layout tokens; CSS generation and scheme-aware selectors |
| `theme` | `ThemeScope` component, active theme sheet name, root class, and computed style helpers |

Generated CSS applies tokens within a `twenty-ui` CSS layer and distinguishes `.light` and `.dark` roots. Squircle corner shapes are applied where supported.

```mermaid
classDiagram
    class TokenAPI {
        +Scheme Light, Dark
        +color(scheme, hue, step)
        +spacing(scheme, step)
        +radius(scheme, size)
        +font(name)
        +generate_css(scheme)
    }

    class ThemeScope {
        +scheme: Scheme
        +root_class()
        +active_sheet()
    }

    class Icon {
        +name: string
        +size: number
        +stroke: Sm, Md, Lg
        +render()
    }

    class Table {
        +ROW_SLOT_COUNT
        +RECORDS_PER_PAGE
        +OVERSCAN_PAGES
        +row_offset_y(index)
        +total_content_height(rows)
    }

    TokenAPI --> ThemeScope : "drives theme classes"
    Table --> TokenAPI : "reads tokens for layout"
    Icon --> TokenAPI : "consumes currentColor"
```

**Diagram sources**
- [front-ui/src/tokens.rs:1-L120](file://rust/crates/front-ui/src/tokens.rs#L1-L120)
- [front-ui/src/components/theme.rs:1-L90](file://rust/crates/front-ui/src/components/theme.rs#L1-L90)
- [front-ui/src/icons.rs:1-L120](file://rust/crates/front-ui/src/icons.rs#L1-L120)
- [front-ui/src/components/table.rs:1-L60](file://rust/crates/front-ui/src/components/table.rs#L1-L60)

**Section sources**
- [front-ui/src/components.rs:1-L60](file://rust/crates/front-ui/src/components.rs#L1-L60)
- [front-ui/src/icons.rs:1-L120](file://rust/crates/front-ui/src/icons.rs#L1-L120)
- [front-ui/src/tokens.rs:1-L120](file://rust/crates/front-ui/src/tokens.rs#L1-L120)
- [front-ui/src/components/theme.rs:1-L90](file://rust/crates/front-ui/src/components/theme.rs#L1-L90)

### Theming and Responsive Design
Theming is driven by `Scheme`:

- Stored in local storage as `"light"` or `"dark"`.
- Defaults to system preference when not explicitly chosen.
- Applied both as DOM class names and as `color-scheme` CSS declarations.
- Tokens are exposed as generated constants and CSS variables.
- CSS layers (`@layer rdg, twenty-ui`) control precedence.

Responsive patterns include:

- System `prefers-color-scheme` listeners updating theme automatically.
- Root-level fallback styles in `index.html`.
- CSS variable-driven design tokens instead of hardcoded sizes.
- Table overscan and row-height heuristics for performance-sensitive large lists.

```mermaid
flowchart TD
    Init["App initialize"] --> ReadStored["Read stored theme"]
    ReadStored --> HasStored{"Explicit choice stored?"}
    HasStored -->|Yes| UseStored["Use stored light/dark"]
    HasStored -->|No| DetectSystem["Detect prefers-color-scheme"]
    DetectSystem --> ApplyClass["Apply .light/.dark class"]
    ApplyClass --> ApplyColorScheme["Apply color-scheme style"]
    ApplyColorScheme --> ListenChanges["Listen for system theme changes"]
```

**Diagram sources**
- [front-app/src/app.rs:80-L149](file://rust/crates/front-app/src/app.rs#L80-L149)
- [front-app/index.html:30-L89](file://rust/crates/front-app/index.html#L30-L89)
- [front-ui/src/tokens.rs:90-L160](file://rust/crates/front-ui/src/tokens.rs#L90-L160)

**Section sources**
- [front-app/src/auth.rs:1-L60](file://rust/crates/front-app/src/auth.rs#L1-L60)
- [front-app/index.html:1-L89](file://rust/crates/front-app/index.html#L1-L89)
- [front-ui/src/components/theme.rs:1-L80](file://rust/crates/front-ui/src/components/theme.rs#L1-L80)

### Data Flow Diagram: From API Response to Rendering
A complete data pipeline spans request construction, transport, indexing, optimistic mutation, and reactive rendering:

```mermaid
sequenceDiagram
    participant Page as "React-like Leptos page"
    participant App as "Front-app state"
    participant Core as "front-core"
    participant Transport as "BrowserGraphQLClient"
    participant Cache as "QueryCache"
    participant Index as "RecordIndex"
    participant UI as "UI components"

    Page->>App: Create draft, set editing state
    App->>Core: edit_field(...)
    Core->>Index: Update record index
    Core->>Cache: Patch all referencing queries
    Note over Core: Return OptimisticSnapshot
    UI-->>Page: Immediate optimistic render
    Page->>Transport: Send mutation
    Transport-->>Page: Commit or error
    alt Success
      Page->>Cache: Replace with server response
    else Failure
      Page->>Core: Rollback snapshot
    end
```

**Diagram sources**
- [front-core/src/optimistic.rs:1-L120](file://rust/crates/front-core/src/optimistic.rs#L1-L120)
- [front-core/src/query_cache.rs:1-L200](file://rust/crates/front-core/src/query_cache.rs#L1-L200)
- [front-app/src/pages.rs:1-L160](file://rust/crates/front-app/src/pages.rs#L1-L160)

**Section sources**
- [front-core/src/optimistic.rs:1-L200](file://rust/crates/front-core/src/optimistic.rs#L1-L200)
- [front-core/src/query_cache.rs:1-L200](file://rust/crates/front-core/src/query_cache.rs#L1-L200)

## Dependency Analysis
Dependency direction is intentionally one-way:

```mermaid
graph LR
    FrontApp["nudge-front-app"] --> FrontCore["nudge-front-core"]
    FrontApp --> FrontUI["nudge-front-ui"]
    FrontCore --> LibDep1["serde / serde_json"]
    FrontCore --> LibDep2["thiserror"]
    FrontCore --> LibDep3["async-trait"]
    FrontCore --> TransWasm["gloo-net (wasm)"]
    FrontCore --> TransHost["reqwest (non-wasm)"]
    FrontUI --> UIDep["leptos web-sys js-sys"]
```

### Crates and Responsibilities

| Crate | Dependencies | Core responsibility |
|---|---|---|
| `nudge-front-app` | Leptos CSR, Leptos Meta, Leptos Router, `front-core`, `front-ui`, `web-sys`, `js-sys`, `gloo-timers` | App shell, routing, auth, feature pages, workspace layout, create view workflow |
| `nudge-front-core` | Serde, thiserror, async-trait, platform-specific transports | Network abstraction, query cache, optimistic engine, metadata, SSE, projections |
| `nudge-front-ui` | Leptos, `web-sys`, `js-sys`, `gloo-timers` | Shared components, icons, theme tokens, menu model with stable values |
| `front-core` tests | tokio in dev dependencies for host-side test utilities | Verification without embedding the full UI |

There are no circular dependencies between the three frontend crates. Cross-cutting concerns such as token tags, upstream version strings, and component registration live in the crate roots.

**Diagram sources**
- [front-app/Cargo.toml:1-L23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [front-core/Cargo.toml:1-L31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [front-ui/Cargo.toml:1-L24](file://rust/crates/front-ui/Cargo.toml#L1-L24)

**Section sources**
- [front-app/Cargo.toml:1-L23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [front-core/Cargo.toml:1-L31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [front-ui/Cargo.toml:1-L24](file://rust/crates/front-ui/Cargo.toml#L1-L24)

## Performance Considerations
The frontend targets perceived instant responsiveness:

- **Lazy network work:** Queries and mutations run asynchronously using Leptos task scheduling rather than blocking the main thread.
- **Scoped task cancellation:** Route rebuilds dispose earlier page instances, so their background tasks abort with the owner instead of leaving stray work running.
- **Query normalization:** Variables are canonicalized by sorting object entries before hashing the query key, preventing cache misses caused by property ordering differences.
- **Cached responses:** `QueryStatus` keeps previous data available during loading or transient errors.
- **Optimistic mutation:** Users see updates immediately; failures roll back cached queries and indexed records.
- **SSE batching:** The decoder splits SSE frames by blank lines and accumulates data segments, reducing round trips for batches of events.
- **Large lists:** The table component defines constants for row height, slot window count, overscan pages, and per-page record counts, implying virtualized or paginated rendering strategies.
- **Reduced motion:** Tests assert animation keyframes including reduced-motion handling.
- **Token-driven styling:** CSS variables avoid heavy per-element inline styles for color, spacing, and typography.
- **Stable menu addresses:** Using `MenuItemDef::value` avoids ambiguity when multiple menu entries have the same label.

Recommended additional optimizations:

- Debounce or cancel in-flight queries when navigating away from a page.
- Coalesce rapid field edits through request batching before finalizing optimistic snapshots.
- Evict stale query entries by age or size.
- Add retry/backoff around SSE connections.
- Measure component update costs using memory profiling for large object graphs.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Authentication Issues
Symptoms:

- Application redirects to welcome despite prior sign-in.
- Network requests fail authorization.
- User object is missing after login.

Checklist:

1. Verify local storage contains `nudge.token` and `nudge.workspaceId`.
2. Confirm the resolved server URL is absolute `http://` or `https://`.
3. Ensure bearer tokens are passed through request headers or credentials depending on the transport.
4. Inspect `ClientError::GraphQl` payloads for server-side validation messages.
5. Check that the workspace metadata loading completes successfully.

**Section sources**
- [front-app/src/app.rs:80-L149](file://rust/crates/front-app/src/app.rs#L80-L149)
- [front-app/src/auth.rs:1-L160](file://rust/crates/front-app/src/auth.rs#L1-L160)
- [front-core/src/client.rs:1-L120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [front-app/src/records.rs:80-L160](file://rust/crates/front-app/src/records.rs#L80-L160)

### WASM Traps and Panics
Symptoms:

- Navigating routes sometimes leaves a blank or dead page.
- Console shows generic runtime errors instead of a useful Rust stack trace.

Resolution path:

- Check the browser console for the panic message printed by the WASM panic hook.
- Identify the view whose owner was disposed while a task was still in flight.
- Replace `spawn_local` with `spawn_local_scoped_with_cancellation` wherever future work belongs to that view.
- Review `front-app::spawn_scoped` and the `front-ui` lib helper as reference implementations.
- Validate that view picker labels and menu value/address pairs are derived reactively rather than read from stale closures.

**Section sources**
- [front-app/src/main.rs:52-L82](file://rust/crates/front-app/src/main.rs#L52-L82)
- [front-app/src/app.rs:110-L117](file://rust/crates/front-app/src/app.rs#L110-L117)
- [front-ui/src/lib.rs:10-L15](file://rust/crates/front-ui/src/lib.rs#L10-L15)

### Network and GraphQL Errors
Symptoms:

- Blank tables after valid authentication.
- “Missing data” or GraphQL error envelopes.
- Non-2xx responses produce opaque messages.
- Creating a view fails with a validation message about `type`.

Resolution path:

- Inspect `decode_json_response` error extraction; it reads `messages`, `message`, or defaults to a request failure message.
- For host builds, verify `reqwest` timeouts and response bytes.
- For browser builds, check credentials mode and CORS policy relative to the configured server URL.
- Validate that operation name and variables match the expected schema.
- Verify that view types sent to `createView` use the canonical uppercase form produced by `RecordViewType::as_str`.

**Section sources**
- [front-core/src/client.rs:280-L417](file://rust/crates/front-core/src/client.rs#L280-L417)
- [front-app/src/record_views.rs:31-L50](file://rust/crates/front-app/src/record_views.rs#L31-L50)

### Optimistic Mutation Failures
Symptoms:

- UI shows an edit but later reverts unexpectedly.
- List entries briefly change then revert.
- Server error masks the failure visually.

Troubleshooting:

- Capture the returned `OptimisticSnapshot`.
- On mutation failure, call `rollback` to restore cached query data and the pre-edit record.
- Ensure failing mutations clear saving state and surface localized error messages.
- Validate that the record identifier matches cached query edges before patches take effect.

**Section sources**
- [front-core/src/optimistic.rs:1-L140](file://rust/crates/front-core/src/optimistic.rs#L1-L140)
- [front-app/src/pages.rs:120-L200](file://rust/crates/front-app/src/pages.rs#L120-L200)

### Real-Time Event Drift
Symptoms:

- New events do not refresh a specific view.
- Expired subscriptions keep triggering updates.
- SSE connection disconnects silently.

Actions:

- Map incoming `ObjectRecordEvent.query_ids` back to active cached query keys.
- Unsubscribe from dead SSE streams.
- Validate frame boundaries using `decode_frames`; malformed frames raise `SseError`.
- Refetch invalidated ranges using cursor-aware queries after event application.

**Section sources**
- [front-core/src/sse.rs:1-L200](file://rust/crates/front-core/src/sse.rs#L1-L200)
- [front-core/src/query_cache.rs:60-L120](file://rust/crates/front-core/src/query_cache.rs#L60-L120)

### Theme Resolution Problems
Symptoms:

- App starts in unexpected theme.
- Theme toggle does not persist.
- Dynamic system theme changes do not apply.

Resolution:

- Check local storage under `nudge.theme`.
- Confirm the document root class switches between `light` and `dark`.
- Verify system media query listener does not override an explicit stored choice.
- Ensure CSS layers load both light and dark token sheets.

**Section sources**
- [front-app/src/app.rs:120-L180](file://rust/crates/front-app/src/app.rs#L120-L180)
- [front-ui/src/components/theme.rs:60-L120](file://rust/crates/front-ui/src/components/theme.rs#L60-L120)

## Conclusion
Nudge’s frontend is a well-segmented Leptos application:

- The app layer owns routing, authentication context, workspace layout, and feature coordination. It also centralizes scoped task execution and includes a WASM panic hook so failures become visible during development.
- The core layer encapsulates GraphQL transport, normalized query caching, optimistic mutation snapshots, metadata parsing, event-stream decoding, and GraphQL projection helpers.
- The UI library supplies reusable primitives, deterministic design tokens, and a menu definition model with stable identifiers for items with duplicate labels.

Its architecture favors immediate user feedback: optimistic edits, cached queries, scoped task cancellation, and event-driven invalidation reduce perceived latency while preserving consistency with server state. The Create View workflow relies on correct view-type encoding, reactively selected view labels, stable menu value addressing, and robust task lifetime handling. The Tauri wrapper contracts allow running the same WASM bundle natively without duplicating UI logic. Future development should continue to prioritize cache coherence, cancellation semantics for out-of-order responses, scalable virtualized rendering, stable domain identifiers for ambiguous UI items, and robust recovery from failed mutations or disconnected event streams.

[No sources needed since this section summarizes without analyzing specific files]