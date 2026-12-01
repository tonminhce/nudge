# State Management & Context

<cite>
**Referenced Files in This Document**   
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [access_context.rs](file://rust/crates/front-core/src/access_context.rs)
- [client_config.rs](file://rust/crates/front-core/src/client_config.rs)
- [lib.rs](file://rust/crates/front-core/src/lib.rs)
- [metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [query_cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [optimistic.rs](file://rust/crates/front-core/src/optimistic.rs)
- [front-app/Cargo.toml](file://rust/crates/front-app/Cargo.toml)
- [front-core/Cargo.toml](file://rust/crates/front-core/Cargo.toml)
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
Nudge’s frontend is built on Leptos with reactive signals, shared contexts, and a pluggable core library for client behavior. State management follows a clear separation:

- **App-layer state** lives in Leptos contexts such as authentication state, theme state, workspace access configuration, and permission context.
- **Core-layer state** lives in `front-core`, including the GraphQL query cache, record index, optimistic update engine, metadata store, client configuration, and access/permission model.
- **Persistent browser storage** is used for tokens, workspace identifiers, server URL hints, and user preferences like theme.
- **Optimistic updates** give immediate UI feedback by modifying local caches before waiting for server confirmation.
- **Permission-aware UI** uses a centralized permission context so feature visibility and routes can react to role-based capabilities.

This document explains how these pieces compose into a predictable, concurrent-safe state system suitable for complex workspaces with many records, views, settings, and permissions.

## Project Structure
The relevant frontend structure splits into two crates:

| Crate | Responsibility |
|---|---|
| `nudge-front-app` | Leptos application shell, app-level contexts (`AuthState`, `WorkspaceAccess`), routing, auth flows, pages, and integration with web APIs. |
| `nudge-front-core` | Transport-agnostic client logic, client configuration decoding, workspace access and permission model, query cache, record index, optimistic mutation engine, metadata cache, SSE support, field helpers, search utilities, projections, and query builders. |
| `nudge-front-ui` | Reusable UI primitives; not central to state shape, but provides components that consume signal values from contexts. |
| `server` and baseline schemas | Backend code and database schema definitions referenced indirectly through API responses; they do not hold frontend state. |

```mermaid
graph TB
    Browser["Browser Window<br/>LocalStorage"]
    FrontMain["Frontend Entry<br/>main.rs"]
    AppShell["Application Shell<br/>App component"]
    AuthContext["AuthState Context"]
    WorkspaceAccessContext["WorkspaceAccess Context"]
    ThemeSignal["Theme Signal Context"]
    MetadataStore["Metadata Store"]
    QueryCache["Query Cache"]
    RecordIndex["Record Index"]
    OptimisticEngine["Optimistic Engine"]
    PermissionContext["PermissionContext"]
    ClientConfig["Client Config Signal"]

    Browser --> AuthContext
    FrontMain --> AppShell
    AppShell --> AuthContext
    AppShell --> WorkspaceAccessContext
    AppShell --> ThemeSignal
    AppShell --> MetadataStore
    WorkspaceAccessContext --> PermissionContext
    WorkspaceAccessContext --> ClientConfig
    OptEng --> QueryCache
    OptEng --> RecordIndex
```

**Diagram sources** 
- [main.rs:10-43](file://rust/crates/front-app/src/main.rs#L10-L43)
- [app.rs:47-100](file://rust/crates/front-app/src/app.rs#L47-L100)
- [app.rs:111-175](file://rust/crates/front-app/src/app.rs#L111-L175)
- [optimistic.rs:1-27](file://rust/crates/front-core/src/optimistic.rs#L1-L27)
- [query_cache.rs:13-43](file://rust/crates/front-core/src/query_cache.rs#L13-L43)
- [query_cache.rs:154-182](file://rust/crates/front-core/src/query_cache.rs#L154-L182)

**Section sources**
- [main.rs:10-43](file://rust/crates/front-app/src/main.rs#L10-L43)
- [front-app/Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [front-core/Cargo.toml:1-31](file://rust/crates/front-core/Cargo.toml#L1-L31)

## Core Components

### AuthState: User Tokens, Workspace Identification, Profile, and Persistence
`AuthState` is the primary Leptos context representing whether a user is logged in, which workspace they are associated with, and their current profile payload. It exposes three main reactive signals:

| Field | Meaning | Behavior |
|---|---|---|
| `token` | Optional authentication token | Initialized from localStorage; cleared on sign out. |
| `workspace_id` | Optional workspace identifier | Loaded from localStorage alongside the token; cleared on sign out. |
| `user` | Optional JSON-like profile value | Fetched after successful login and set locally. |

It also provides helper operations:

| Operation | Description |
|---|---|
| `is_authenticated()` | Returns whether a token is present. |
| `sign_out()` | Clears token, workspace ID, user, and corresponding localStorage entries. |

During sign-in, the login flow updates `token`, `workspace_id`, and localStorage, then fetches the current user and updates `user`. It then navigates to a product page. On logout or missing token, the application invalidates metadata and resets permission context.

#### Auth flow sequence
```mermaid
sequenceDiagram
    participant UI as "AuthPage"
    participant LocalStorage as "Browser Storage"
    participant AuthCtx as "AuthState"
    participant API as "Backend API"
    participant Router as "Leptos Router"

    UI->>API: Authenticate or register request
    API-->>UI: Session { token, workspace_id }
    UI->>LocalStorage: Write token and workspaceId
    UI->>AuthCtx: Set token and workspace_id
    UI->>API: Fetch current user
    API-->>UI: Current user
    UI->>AuthCtx: Set user
    UI->>Router: Navigate to objects page
```

**Diagram sources** 
- [auth.rs:62-118](file://rust/crates/front-app/src/auth.rs#L62-L118)
- [app.rs:47-100](file://rust/crates/front-app/src/app.rs#L47-L100)
- [auth.rs:30-136](file://rust/crates/front-app/src/auth.rs#L30-L136)

**Section sources**
- [app.rs:47-100](file://rust/crates/front-app/src/app.rs#L47-L100)
- [auth.rs:62-136](file://rust/crates/front-app/src/auth.rs#L62-L136)

### WorkspaceAccess: Permissions and Client Configuration Context
`WorkspaceAccess` is a shared context wrapping two mutable Leptos signals:

| Property | Type | Purpose |
|---|---|---|
| `permissions` | `RwSignal<PermissionContext>` | Controls runtime permission flags, menu visibility, route guards, and settings sections. |
| `config` | `RwSignal<ClientConfig>` | Carries front-end feature toggles, authentication provider options, multi-workspace availability, billing hints, domain information, and feature flags. |

Its purpose is twofold:

1. Make permission decisions consistently available throughout the component tree.
2. Provide application features and configuration without tight coupling between routing, navigation, settings pages, command menu, and records views.

#### Permission context integration
```mermaid
classDiagram
    class WorkspaceAccess {
        +RwSignal permissions
        +RwSignal config
    }
    class PermissionContext {
        +flags : BTreeSet
        +allows(flag) bool
        +flag_map() map
        +from_permission_flags(flags) PermissionContext
        +from_current_user(user) PermissionContext
    }
    class ClientConfig {
        +public_feature_flags : Vec
        +feature_enabled(key) bool
        +is_multi_workspace_enabled : bool
        +is_cookie_session_enabled : bool
        +server_url : String
        +front_domain : String
    }
    WorkspaceAccess --> PermissionContext : "wraps"
    WorkspaceAccess --> ClientConfig : "wraps"
```

**Diagram sources** 
- [app.rs:21-43](file://rust/crates/front-app/src/app.rs#L21-L43)
- [access_context.rs:19-86](file://rust/crates/front-core/src/access_context.rs#L19-L86)
- [client_config.rs:6-35](file://rust/crates/front-core/src/client_config.rs#L6-L35)

**Section sources**
- [app.rs:21-43](file://rust/crates/front-app/src/app.rs#L21-L43)
- [access_context.rs:19-86](file://rust/crates/front-core/src/access_context.rs#L19-L86)
- [client_config.rs:6-35](file://rust/crates/front-core/src/client_config.rs#L6-L35)

### Metadata Store: Cached Schema and Object Definitions
The metadata store separates server-defined object schema, view definitions, fields, sorts, filters, page layouts, command menu items, roles, webhooks, applications, and related entities. Its responsibilities include:

- Enumerating all supported metadata entity keys.
- Tracking load status: idle, loading, current, stale.
- Holding both current and draft metadata collections along with collection hashes.
- Parsing normalized response shapes into minimal object/view structures.
- Exposing helpers for finding views, view fields, filters, sorts, label fields, and related metadata.

```mermaid
flowchart TD
    Start(["Metadata Load"]) --> StatusCheck["Check current and draft metadata"]
    StatusCheck --> LoadNeeded{"Metadata needed?"}
    LoadNeeded -->|No| UseExisting["Use cached current metadata"]
    LoadNeeded -->|Yes| FetchFromServer["Fetch metadata entities"]
    FetchFromServer --> ParseResponse["Parse connection-shaped responses"]
    ParseResponse --> UpdateCurrent["Update current collection"]
    UpdateCurrent --> UpdateStatus["Mark as current or stale"]
    UpdateStatus --> InvalidateCaches["Invalidate dependent caches"]
    UseExisting --> End(["Available to UI"])
    InvalidateCaches --> End
```

**Diagram sources** 
- [metadata_store.rs:1-71](file://rust/crates/front-core/src/metadata_store.rs#L1-L71)
- [metadata_store.rs:73-118](file://rust/crates/front-core/src/metadata_store.rs#L73-L118)

**Section sources**
- [metadata_store.rs:1-71](file://rust/crates/front-core/src/metadata_store.rs#L1-L71)
- [metadata_store.rs:73-118](file://rust/crates/front-core/src/metadata_store.rs#L73-L118)

## Architecture Overview
At runtime, Nudge’s frontend bootstraps once per browser session and mounts its root component. During initialization it:

1. Creates `AuthState` and shares it as a Leptos context.
2. Creates a theme signal and shares it.
3. Creates and provides the workspace metadata cache.
4. Creates `WorkspaceAccess`, initializing default permission context and empty client configuration.
5. Invalidates metadata and resets permissions when no authenticated token exists.
6. Fetches client configuration asynchronously from `/client-config`.
7. Synchronizes theme attributes to the document root.
8. Provides additional contexts for command menus, side panel state, and other page-scoped concerns.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Main as "main.rs"
    participant App as "App component"
    participant Storage as "localStorage"
    participant Server as "Backend /client-config"

    Browser->>Main: Load JS bundle
    Main->>App: Mount to DOM element
    App->>Storage: Read token, workspaceId, serverUrl, theme
    App->>Server: Fetch client config
    Server-->>App: ClientConfig
    App->>App: Provide contexts
    App->>App: Apply theme classes and color-scheme
    App->>App: Initialize router and pages
```

**Diagram sources** 
- [main.rs:24-43](file://rust/crates/front-app/src/main.rs#L24-L43)
- [app.rs:111-175](file://rust/crates/front-app/src/app.rs#L111-L175)
- [client_config.rs:37-70](file://rust/crates/front-core/src/client_config.rs#L37-L70)

**Section sources**
- [main.rs:24-43](file://rust/crates/front-app/src/main.rs#L24-L43)
- [app.rs:111-175](file://rust/crates/front-app/src/app.rs#L111-L175)
- [client_config.rs:37-70](file://rust/crates/front-core/src/client_config.rs#L37-L70)

## Detailed Component Analysis

### Optimistic Updates in Front-Core
The optimistic update pattern avoids making users wait for network round-trips during edits. The implementation centers around `OptimisticEngine`, backed by:

- `QueryCache`: Caches full GraphQL response payloads indexed by deterministic query keys.
- `RecordIndex`: Tracks individual record instances and which queries reference them.

When editing a field, detaching a relation, or attaching a relation:

1. The target record is loaded from `RecordIndex` or constructed with an identity placeholder.
2. The targeted field is mutated using nested path support.
3. `RecordIndex` stores the updated record.
4. All queries referencing that record are queried via the dependency graph.
5. Each matching cache entry is patched to reflect the new field value.
6. A snapshot preserving original data is returned.

When a mutation succeeds, callers should normally replace or merge the cache with authoritative server data. If the mutation fails, rollback restores both the record and every affected query cache entry.

#### Optimistic edit process
```mermaid
flowchart TD
    EditStart(["Edit field call"]) --> LoadRecord["Load or construct base record"]
    LoadRecord --> MutateField["Apply field mutation"]
    MutateField --> IndexRecord["Insert updated record into RecordIndex"]
    IndexRecord --> FindQueries["Find queries referencing this record"]
    FindQueries --> PatchQueryCache["Patch cache entries for those queries"]
    PatchQueryCache --> ReturnSnapshot["Return optimistic snapshot"]

    CancelMutation{"Mutation failed?"}
    ReturnSnapshot --> CommitMutation{"Mutation succeeded?"}
    CommitMutation -->|No| Rollback["Rollback records and queries"]
    CommitMutation -->|Yes| MergeServerData["Merge server response"]
    Rollback --> End(["Revert UI state"])
    MergeServerData --> End
```

**Diagram sources** 
- [optimistic.rs:9-73](file://rust/crates/front-core/src/optimistic.rs#L9-L73)
- [optimistic.rs:75-82](file://rust/crates/front-core/src/optimistic.rs#L75-L82)
- [optimistic.rs:84-123](file://rust/crates/front-core/src/optimistic.rs#L84-L123)
- [optimistic.rs:125-166](file://rust/crates/front-core/src/optimistic.rs#L125-L166)
- [query_cache.rs:154-182](file://rust/crates/front-core/src/query_cache.rs#L154-L182)

**Section sources**
- [optimistic.rs:9-166](file://rust/crates/front-core/src/optimistic.rs#L9-L166)
- [query_cache.rs:154-182](file://rust/crates/front-core/src/query_cache.rs#L154-L182)

### Query Key Normalization and Query Cache
`QueryKey` represents a deterministic cache key derived from:

- The operation name.
- Canonicalized variables.
- The transport endpoint.

Canonicalization sorts object properties and normalizes nested values so that equivalent variable objects produce identical keys. This prevents cache misses caused only by property ordering.

`QueryCache` manages:

- Reading entries.
- Setting loading/error/success states.
- Inserting fresh results.
- Managing subscriptions for real-time or incremental updates.
- Iterating over stored keys.

`RecordIndex` stores individual records and maps query keys back to the records they contain, enabling efficient optimistic invalidation.

#### Query key determinism
```mermaid
flowchart TD
    Input["Operation + Variables + Endpoint"] --> Serialize["Serialize and canonicalize variables"]
    Serialize --> NormalizeObjectProperties["Sort object keys recursively"]
    NormalizeObjectProperties --> BuildKey["Build QueryKey"]
    BuildKey --> Lookup["Lookup in QueryCache"]
    Lookup -->|Hit| UseCached["Return cached entry"]
    Lookup -->|Miss| Execute["Execute GraphQL request"]
    Execute --> Insert["Insert result with Success status"]
    Insert --> Return["Return cache entry"]
```

**Diagram sources** 
- [query_cache.rs:13-43](file://rust/crates/front-core/src/query_cache.rs#L13-L43)
- [query_cache.rs:47-100](file://rust/crates/front-core/src/query_cache.rs#L47-L100)

**Section sources**
- [query_cache.rs:13-100](file://rust/crates/front-core/src/query_cache.rs#L13-L100)
- [query_cache.rs:184-334](file://rust/crates/front-core/src/query_cache.rs#L184-L334)

### Settings Access Rules and Feature Flags
Settings pages are protected by `SettingsAccessRule`, which checks:

1. Whether the current `PermissionContext` includes the required permission flag.
2. Whether the requested feature is enabled according to `ClientConfig.public_feature_flags`.

This allows settings navigation and UI controls to be driven purely by reactive permission and configuration state.

**Section sources**
- [access_context.rs:143-187](file://rust/crates/front-core/src/access_context.rs#L143-L187)
- [client_config.rs:6-35](file://rust/crates/front-core/src/client_config.rs#L6-L35)

### Command Menu Context
Command menu filtering depends on the current page type, selected object, core object name, selected record IDs, page layout, and side-panel visibility. `CommandMenuContext` exposes these details and contains logic for deciding whether a given command menu item applies in the current screen context.

This ensures command menus can offer context-sensitive actions—such as creating records, jumping to views, or performing bulk operations—without duplicating navigation state across components.

**Section sources**
- [access_context.rs:189-245](file://rust/crates/front-core/src/access_context.rs#L189-L245)

### App Initialization and Context Lifecycle
The top-level `App` creates and wires up contexts:

- `AuthState` holds authentication credentials and profile data.
- Theme signal holds light/dark preference.
- Workspace metadata cache stores schema, views, fields, and related definitions.
- `WorkspaceAccess` owns permissions and client configuration.
- An effect invalidates metadata and resets permissions when there is no active token.
- An asynchronous task fetches client configuration and updates the workspace access signal.

```mermaid
sequenceDiagram
    participant App as "App"
    participant Auth as "AuthState"
    participant Meta as "WorkspaceMetadata"
    participant Access as "WorkspaceAccess"
    participant Config as "Client Config Service"

    App->>Auth: Construct and provide
    App->>Meta: Construct and provide
    App->>Access: Construct and provide
    App->>Meta: Invalidate when token is absent
    App->>Access.permissions: Reset permissions when token is absent
    App->>Config: Fetch /client-config
    Config-->>Access.config: Set decoded configuration
```

**Diagram sources** 
- [app.rs:111-175](file://rust/crates/front-app/src/app.rs#L111-L175)

**Section sources**
- [app.rs:111-175](file://rust/crates/front-app/src/app.rs#L111-L175)

## Dependency Analysis
The frontend dependencies form a layered relationship:

```mermaid
graph LR
    FrontApp["front-app"]
    FrontCore["front-core"]
    FrontUi["front-ui"]
    Backend["Backend API"]
    LocalStorage["Browser LocalStorage"]

    FrontApp --> FrontCore
    FrontApp --> FrontUi
    FrontCore --> Backend
    FrontApp --> LocalStorage
    FrontApp --> FrontCore
    FrontCore -. optional .-> LocalStorage
```

| Layer | Dependencies | Notes |
|---|---|---|
| `front-app` | `leptos`, `leptos_meta`, `leptos_router`, `front-core`, `front-ui`, `web-sys` | Handles application composition, routing, auth UI, and persistence helpers. |
| `front-core` | `serde`, `serde_json`, `thiserror`, `async-trait`, optional HTTP clients | Holds transport-independent client logic, state machines, caching, and metadata models. |
| `front-ui` | Token/theme/primitive components | Consumed by front-app; not involved in business state directly. |
| Browser | `localStorage`, `window`, `document`, routing, media queries | Used by app layer for persistence, theme synchronization, and origin discovery. |

**Section sources**
- [front-app/Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [front-core/Cargo.toml:1-31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [lib.rs:1-16](file://rust/crates/front-core/src/lib.rs#L1-L16)

## Performance Considerations

### Reactive Signal Granularity
- Prefer sharing focused signals rather than large monolithic signal trees. `AuthState`, `WorkspaceAccess`, and theme signals illustrate small, cohesive units.
- Avoid triggering unrelated updates by updating only the specific fields that changed, rather than replacing entire large objects when possible.

### Optimistic Update Overhead
- Optimistic edits scan dependency graphs to patch all matching queries. Large datasets can make this costly.
- Scope optimistic mutations to precise record IDs and narrowly targeted relations where feasible.
- Always implement rollback for failed mutations to prevent lingering inconsistent state.

### Cache Normalization
- Deterministic query keys eliminate accidental cache misses from object property ordering, reducing redundant requests.
- Use the existing `QueryCache` and `RecordIndex` interfaces instead of ad hoc memoization patterns.

### Metadata Caching
- Keep schema metadata in a single source of truth and mark it stale after writes.
- Avoid rebuilding large view and field lists repeatedly; reuse parsed minimal representations.

### Memory Management
- Clear authentication state and invalidate metadata on sign out to avoid leaking credentials and references.
- Unsubscribe from subscriptions in the query cache if subscribers outlive the relevant UI scope.
- Avoid retaining long-lived references to large GraphQL payloads outside the cache.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Authentication State Problems
| Symptom | Likely Cause | Resolution |
|---|---|---|
| Logged out after refresh | Token or workspace ID not persisted | Verify localStorage writes during login and reads during `AuthState::new`. |
| Redirects away from authenticated routes immediately | `is_authenticated` returns false | Ensure `token` is set before providing contexts or rendering protected routes. |
| No profile displayed after login | Current user fetch failed | Check backend profile endpoint and error handling around setting `user`. |
| Sign-out leaves tokens behind | `sign_out` did not remove storage | Confirm removal of both token and workspaceId storage keys. |

**Section sources**
- [app.rs:47-100](file://rust/crates/front-app/src/app.rs#L47-L100)
- [auth.rs:62-136](file://rust/crates/front-app/src/auth.rs#L62-L136)

### Permission Denials in Settings
| Symptom | Likely Cause | Resolution |
|---|---|---|
| Settings section hidden | Missing permission flag | Ensure `PermissionContext` includes required flags from the backend. |
| Section disabled by feature flag | Feature flag not enabled | Check `ClientConfig.public_feature_flags` and enable the feature on the server. |
| Settings open unexpectedly | Access rule does not require feature flag | Review `SettingsAccessRule` implementation for the intended section. |

**Section sources**
- [access_context.rs:143-187](file://rust/crates/front-core/src/access_context.rs#L143-L187)

### Stale or Conflicting Data After Editing
| Symptom | Likely Cause | Resolution |
|---|---|---|
| List still shows old value after save | Mutation failed or rollback not applied | Inspect optimistic snapshot rollback path and confirm error handling merges the failure. |
| Only one list is updated while another is stale | Relation mismatch or missing query binding | Verify optimistic patches cover all queries bound to the edited record. |
| Record index contains duplicate or conflicting records | Multiple edits overlap or incomplete server merge | Normalize server responses and reconcile indices by record ID. |

**Section sources**
- [optimistic.rs:29-73](file://rust/crates/front-core/src/optimistic.rs#L29-L73)
- [query_cache.rs:201-334](file://rust/crates/front-core/src/query_cache.rs#L201-L334)

### Client Configuration Not Applied
| Symptom | Likely Cause | Resolution |
|---|---|---|
| Multi-workspace toggle inactive | Config not fetched or default branch used | Check initial async fetch and `ClientConfig.is_multi_workspace_enabled`. |
| Feature flag not working | Flag missing from public list | Ensure server returns properly shaped public feature flags. |
| CORS or transport errors | Network layer differences between wasm and non-wasm builds | Inspect `fetch_client_config` transport error mapping. |

**Section sources**
- [client_config.rs:37-70](file://rust/crates/front-core/src/client_config.rs#L37-L70)
- [client_config.rs:71-110](file://rust/crates/front-core/src/client_config.rs#L71-L110)

## Conclusion
Nudge’s frontend state system is centered on small, composable Leptos contexts and durable, transport-agnostic core services:

- `AuthState` captures authentication identity and persists it securely but simply.
- `WorkspaceAccess` distributes permissions and feature configuration uniformly.
- `PermissionContext` enforces role-based decisions independently of UI implementation.
- The optimistic engine delivers fast perceived performance by updating query cache and record index before server confirmation.
- `QueryCache` and `RecordIndex` normalize, bind, invalidate, and synchronize reactive queries efficiently.
- The metadata store supplies a rich model of workspaces, objects, views, fields, and configuration.

For robust extensions, keep contexts focused, prefer deterministic caches, always provide rollback paths for optimistic changes, and let configuration-driven feature flags govern advanced UI surfaces. When building custom contexts, follow the patterns shown by `AuthState`, `WorkspaceAccess`, and `PermissionContext`: expose signals, derive defaults safely, and wire lifecycle effects in the application root so downstream components remain declarative and predictable.