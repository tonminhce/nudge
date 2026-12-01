# Frontend Application

<cite>
**Referenced Files in This Document**
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [pages.rs](file://rust/crates/front-app/src/pages.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [Trunk.toml](file://rust/crates/front-app/Trunk.toml)
- [Cargo.toml (front-app)](file://rust/crates/front-app/Cargo.toml)
- [build-frontend.sh](file://rust/tools/build-frontend.sh)
- [lib.rs (front-core)](file://rust/crates/front-core/src/lib.rs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
- [query_cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [optimistic.rs](file://rust/crates/front-core/src/optimistic.rs)
- [metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [lib.rs (front-ui)](file://rust/crates/front-ui/src/lib.rs)
- [theme.rs](file://rust/crates/front-ui/src/components/theme.rs)
- [generated.rs](file://rust/crates/front-ui/src/tokens/generated.rs)
- [custom.rs](file://rust/crates/front-ui/src/icons/custom.rs)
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
9. [Guidelines for Extension and Integration](#guidelines-for-extension-and-integration)
10. [Conclusion](#conclusion)

## Introduction
This document describes Nudge’s frontend application built with Leptos, `leptos_router`, Tauri-capable WASM entry code, Trunk, and the reusable `front-ui` design system. The frontend is a client-side rendered app that manages authentication state, workspace metadata, reactive UI state using signals, optimistic UI updates, real-time updates through server-sent events, GraphQL over HTTP, and platform-aware CSS theming.

At a high level:
- `front-app` is the shipped application shell, router, pages, and workspace layout.
- `front-core` provides reusable transport, query caching, record indexing, metadata management, optimistic updates, SSE support, and query building.
- `front-ui` provides generated design tokens, icons, and a component library with light/dark theme support.

[No sources needed since this section summarizes without analyzing specific files]

## Project Structure
The frontend is organized into three Rust crates under `rust/crates`:

| Crate | Role |
|---|---|
| `nudge-front-app` | Leptos application binary; routes, pages, auth integration, workspace layout, navigation, side panels, settings, gallery, command menu, and head/metadata effects. |
| `nudge-front-core` | Shared frontend logic: GraphQL client abstraction, browser/non-browser implementations, endpoints, response/error models, query cache, record index, metadata store, optimistic mutation engine, SSE utilities, projection helpers, and query builders. |
| `nudge-front-ui` | Reusable design system: generated tokens, icon catalog, components, themes, and a gallery page for previewing components. |

```mermaid
graph TB
    App["nudge-front-app<br/>Application shell"] --> Core["nudge-front-core<br/>Transport + cache + optimistic"]
    App --> Ui["nudge-front-ui<br/>Design system"]
    Core --> Transport["HTTP / GraphQL client"]
    Core --> QueryCache["Query cache + Record index"]
    Core --> Optimistic["Optimistic mutation engine"]
    Core --> Metadata["Metadata store"]
    Ui --> Tokens["Generated tokens"]
    Ui --> Icons["Icon catalog"]
    App --> Tauri["wasm_bindgen entry<br/>Browser WASM start"]
    App --> Build["Trunk build + dev serve"]
```

**Diagram sources**
- [Cargo.toml (front-app):1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [lib.rs (front-core):1-16](file://rust/crates/front-core/src/lib.rs#L1-L16)
- [lib.rs (front-ui):1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)
- [main.rs:25-74](file://rust/crates/front-app/src/main.rs#L25-L74)
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)

**Section sources**
- [Cargo.toml (front-app):1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [lib.rs (front-core):1-16](file://rust/crates/front-core/src/lib.rs#L1-L16)
- [lib.rs (front-ui):1-9](file://rust/crates/front-ui/src/lib.rs#L1-L9)
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)

## Core Components
The frontend is composed around four core subsystems:

| Subsystem | Responsibility | Key implementation |
|---|---|---|
| Application shell | Entry point, root context providers, route table, global favicon/title effects, theme propagation, navigation guards | `[main.rs:25-74](file://rust/crates/front-app/src/main.rs#L25-L74)`, `[app.rs:1-347](file://rust/crates/front-app/src/app.rs#L1-L347)` |
| Workspace shell | Authentication check, navigation drawer, header, user controls, workspace object list, outlet rendering | `[layout.rs:1-238](file://rust/crates/front-app/src/layout.rs#L1-L238)` |
| Data layer | GraphQL request/response types, endpoint paths, browser vs non-browser transports, errors | `[client.rs:1-417](file://rust/crates/front-core/src/client.rs#L1-L417)` |
| State and persistence layer | Reactive signal state, local storage helpers, metadata refresh, configuration fetching, permissions context | `[app.rs:1-200](file://rust/crates/front-app/src/app.rs#L1-L200)`, `[metadata_store.rs:1-200](file://rust/crates/front-core/src/metadata_store.rs#L1-L200)` |

Key runtime responsibilities:
- The WASM entry binds to an HTML root element or falls back to `document.body`.
- Root contexts provide authentication state, theme, permission context, workspace metadata cache, and a shared boolean used by UI components.
- Theme propagation sets the document root class and color-scheme style attribute while watching system preference changes.
- Server URL resolution prefers stored override, then window origin, then a hardcoded fallback for development.

**Section sources**
- [main.rs:14-74](file://rust/crates/front-app/src/main.rs#L14-L74)
- [app.rs:24-120](file://rust/crates/front-app/src/app.rs#L24-L120)
- [layout.rs:72-238](file://rust/crates/front-app/src/layout.rs#L72-L238)

## Architecture Overview
Nudge uses a layered architecture rather than strict MVC:

1. **View layer:** Leptos components render reactive views from signals.
2. **Application layer:** Pages compute derived values and trigger background tasks for data operations.
3. **Domain layer:** `front-core` exposes reusable structures for queries, cache keys, records, metadata, and mutations.
4. **Infrastructure layer:** Browser-specific HTTP requests go through `gloo_net` in WASM or `reqwest` outside WASM.

```mermaid
flowchart TD
    UserInteraction["User interaction<br/>Button click, route change, form input"] --> PageComponent["Page component"]
    PageComponent --> Signals["Reactive signals"]
    PageComponent --> Task["Leptos task"]
    Task --> Optimistic["OptimisticEngine"]
    Optimistic --> Cache["QueryCache and RecordIndex"]
    Cache --> ViewUpdate["Rerender dependent views"]
    Task --> Client["GraphQLClient"]
    Client --> Endpoint["HTTP request<br/>/graphql or /metadata"]
    Endpoint --> Server["Remote server"]
    Server --> Response["JSON response"]
    Response --> Cache["Normalize, bind records, update status"]
```

**Diagram sources**
- [pages.rs:1-200](file://rust/crates/front-app/src/pages.rs#L1-L200)
- [optimistic.rs:1-120](file://rust/crates/front-core/src/optimistic.rs#L1-L120)
- [query_cache.rs:1-200](file://rust/crates/front-core/src/query_cache.rs#L1-L200)
- [client.rs:175-399](file://rust/crates/front-core/src/client.rs#L175-L399)

The routing model follows Leptos conventions:
- Auth-only routes are placed at the top level.
- Workspace-scoped routes live inside a parent route whose view is `WorkspaceLayout`.
- A nested wildcard route serves as a 404 path.

**Section sources**
- [app.rs:217-294](file://rust/crates/front-app/src/app.rs#L217-L294)
- [pages.rs:15-32](file://rust/crates/front-app/src/pages.rs#L15-L32)

## Detailed Component Analysis

### Application Shell and Routing
The application bootstraps the WASM bundle, renders the root context, configures page metadata, fetches client configuration, applies the theme globally, mounts the Leptos router, and wires up the command palette overlay.

Important routing behavior:
- `/welcome` renders the auth flow.
- Internal workspace routes include object indexes, object show views, settings, getting started, workflows, agents, chat, inbox, home, and a generic page pattern.
- Workspace layout protects authenticated navigation by redirecting unauthenticated users to `/welcome`.

```mermaid
sequenceDiagram
    participant Main as "WASM entry"
    participant App as "App component"
    participant Router as "leptos_router"
    participant Layout as "WorkspaceLayout"
    participant Server as "Remote server"

    Main->>App: Mount to DOM
    App->>App: Provide contexts and theme
    App->>Router: Render Routes
    Router->>Layout: Match workspace parent route
    Layout->>Server: Fetch current user
    Server-->>Layout: User and permissions
    Layout->>Router: Redirect to /welcome if unauthenticated
```

**Diagram sources**
- [main.rs:25-59](file://rust/crates/front-app/src/main.rs#L25-L59)
- [app.rs:217-294](file://rust/crates/front-app/src/app.rs#L217-L294)
- [layout.rs:107-154](file://rust/crates/front-app/src/layout.rs#L107-L154)

**Section sources**
- [main.rs:25-74](file://rust/crates/front-app/src/main.rs#L25-L74)
- [app.rs:200-347](file://rust/crates/front-app/src/app.rs#L200-L347)
- [layout.rs:85-168](file://rust/crates/front-app/src/layout.rs#L85-L168)

### Workspace Shell and Navigation
The workspace shell composes the header, global search trigger, navigation drawer, and main content area. It derives visible objects from loaded metadata, filters out inactive, remote, or system objects, sorts them by label, and renders links into their plural forms.

Key behaviors:
- Loads current user metadata to populate permission context and user display data.
- Refreshes object navigation when the metadata revision changes.
- Provides sign-out and navigation to the welcome route.

```mermaid
flowchart TD
    Start["Render WorkspaceLayout"] --> LoadMeta["Load metadata and user"]
    LoadMeta --> FilterObjects["Filter inactive/remote/system"]
    FilterObjects --> SortObjects["Sort by label_plural"]
    SortObjects --> NavLinks["Render navigation links"]
    LoadMeta --> UserData["Derive name and initials"]
    UserData --> Header["Update header user controls"]
    Header --> Outlet["Render child route"]
```

**Diagram sources**
- [layout.rs:12-70](file://rust/crates/front-app/src/layout.rs#L12-L70)
- [layout.rs:93-140](file://rust/crates/front-app/src/layout.rs#L93-L140)
- [layout.rs:170-212](file://rust/crates/front-app/src/layout.rs#L170-L212)

**Section sources**
- [layout.rs:1-238](file://rust/crates/front-app/src/layout.rs#L1-L238)

### Reactivity and Optimistic Updates
Most pages use `RwSignal` and `Memo` to derive reactive state such as records, loading flags, edit drafts, relation options, error messages, duplicate results, and side panel visibility. Background work is performed with `task::spawn_local`, often guarded by generation counters so stale asynchronous responses do not overwrite newer state.

Optimism strategy:
- When editing locally, the optimistic engine mutates the record index and patches every referenced query cache entry so lists and previews reflect edits immediately.
- On rollback, both the record index and cached queries restore their previous snapshots.
- The optimistic engine is intentionally low-level; application layers decide when to apply it and when to commit or revert after server confirmation.

```mermaid
flowchart TD
    Input["Local field change"] --> Snapshot["Create snapshot of affected records and queries"]
    Snapshot --> UpdateRecord["Update RecordIndex"]
    UpdateRecord --> PatchQueries["Patch QueryCache entries"]
    PatchQueries --> Rerender["Views rerender optimistically"]
    Rerender --> Commit{"Server mutation succeeds?"}
    Commit -->|Yes| Finish["Leave optimized cache state"]
    Commit -->|No| Rollback["Restore snapshot to records and queries"]
```

**Diagram sources**
- [optimistic.rs:20-80](file://rust/crates/front-core/src/optimistic.rs#L20-L80)
- [optimistic.rs:106-200](file://rust/crates/front-core/src/optimistic.rs#L106-L200)
- [pages.rs:33-150](file://rust/crates/front-app/src/pages.rs#L33-L150)

**Section sources**
- [pages.rs:15-150](file://rust/crates/front-app/src/pages.rs#L15-L150)
- [optimistic.rs:1-200](file://rust/crates/front-core/src/optimistic.rs#L1-L200)

### Client-Side Caching Strategy
The caching strategy combines two levels:

1. **Query cache:** Keys normalize operation name, canonical JSON variables, and endpoint. Entries track `Idle`, `Loading`, `Success`, or `Error` status plus timestamps and subscription IDs.
2. **Record index:** Extracts top-level records with IDs from GraphQL payloads including connections (`edges/node`), arrays, and singular result shapes. Queries can be bound to records so later mutations can invalidate all referencing queries.

Variable canonicalization sorts object keys before serialization, keeping different JavaScript object ordering equivalent. Subscription tracking supports real-time invalidation by associating subscriptions with cache entries.

Complexity highlights:
- Lookup by key is hash-based, normally constant time.
- Record lookup by object name and ID is hash-based, normally constant time.
- Listing all queries referencing a record depends on the index size but avoids full traversal by maintaining explicit references.

```mermaid
classDiagram
    class QueryKey {
        +operation
        +variables
        +endpoint
    }

    class QueryEntry {
        +data
        +status
        +updated_at_ms
        +subscription_ids
    }

    class QueryCache {
        -entries
        +read(key)
        +set_loading(key)
        +insert(key, data)
        +subscribe(key, id)
        +unsubscribe(key, id)
    }

    class RecordId {
        +object_name
        +id
    }

    class RecordIndex {
        -records
        -references
        +index_response(object, data)
        +bind_query(key, object, data)
        +get(object, id)
        +queries_referencing(object, id)
    }

    QueryCache --> QueryKey : "uses"
    QueryCache --> QueryEntry : "stores"
    RecordIndex --> RecordId : "indexes"
    RecordIndex --> QueryKey : "tracks references"
```

**Diagram sources**
- [query_cache.rs:1-200](file://rust/crates/front-core/src/query_cache.rs#L1-L200)
- [query_cache.rs:200-334](file://rust/crates/front-core/src/query_cache.rs#L200-L334)

**Section sources**
- [query_cache.rs:1-334](file://rust/crates/front-core/src/query_cache.rs#L1-L334)

### Real-Time Data Synchronization
The core module declares SSE-related APIs and integrates SSE failure modes into its primary transport error type. While the detailed SSE decoding lives in the core SSE module, the surrounding architecture supports:
- Associating subscriptions with cache entries.
- Using subscription IDs for unsubscribe semantics.
- Propagating SSE transport failures as first-class errors.

In practice, real-time synchronization typically works by:
1. Starting a subscription tied to a cache key or entity range.
2. Receiving incremental updates.
3. Applying updates to the optimistic engine or direct cache mutation.
4. Bounding lifecycle to components using cleanup callbacks or effect disposal where appropriate.

**Section sources**
- [client.rs:79-90](file://rust/crates/front-core/src/client.rs#L79-L90)
- [query_cache.rs:107-144](file://rust/crates/front-core/src/query_cache.rs#L107-L144)

### Error Handling Patterns
Error handling is consistent across layers:

| Layer | Pattern |
|---|---|
| Client | Centralized `ClientError` enum covering network, JSON, GraphQL, transport, SSE, HTTP status, and invalid base URL problems. |
| Response parsing | `GraphQlResponse::into_data` rejects responses containing GraphQL errors before callers see partial success. |
| Browser transport | Uses credentials based on authorization presence; maps non-successful HTTP status to transport or response errors. |
| Pages | Store readable message strings and set `loading` / `error` flags for user-facing presentation. |
| Metadata and configuration | Errors prevent stale data from appearing; authentication loss clears permissions and metadata caches. |

```mermaid
flowchart TD
    Request["GraphQL request"] --> Http["HTTP response"]
    Http --> Status{"Status 2xx?"}
    Status -->|No| MapError["Map to Response or Transport error"]
    Status -->|Yes| Parse["Parse JSON"]
    Parse --> GraphErrors{"GraphQL errors present?"}
    GraphErrors -->|Yes| GraphqlError["Return GraphQl error"]
    GraphErrors -->|No| Success["Return data"]
```

**Diagram sources**
- [client.rs:48-90](file://rust/crates/front-core/src/client.rs#L48-L90)
- [client.rs:312-399](file://rust/crates/front-core/src/client.rs#L312-L399)

**Section sources**
- [client.rs:48-90](file://rust/crates/front-core/src/client.rs#L48-L90)
- [client.rs:312-399](file://rust/crates/front-core/src/client.rs#L312-L399)
- [pages.rs:89-150](file://rust/crates/front-app/src/pages.rs#L89-L150)

### Design System and Theming
`front-ui` exposes:
- Generated token constants for light and dark palettes, spacing, colors, typography, animations, modal sizes, and other visual design primitives.
- Icon definitions ported from the upstream Twenty project, including custom brand and utility icons.
- A `ThemeScope` component that adds scheme classes and native `color-scheme` styles.
- Light and dark token CSS resources selected by theme mode.

Theme behavior in the application:
- `Scheme` is either `Light` or `Dark`.
- Stored preferences override system detection.
- System preference listening updates the theme only when no explicit choice is already stored.
- The document root receives the matching class and a `color-scheme` style attribute.

Accessibility characteristics:
- Token generation targets consistent focus and animation tokens.
- Application animations include reduced-motion checks.
- Components should provide proper labels, aria attributes, keyboard interaction patterns, and semantic HTML where applicable.

```mermaid
flowchart TD
    UserSelection["User selects theme"] --> Storage["Persist nudge.theme"]
    SystemPref["System prefers-color-scheme"] --> InitialResolve["Initial theme resolution"]
    Storage --> ResolveChoice{"Explicit choice exists?"}
    ResolveChoice -->|Yes| ApplyTheme["Apply chosen scheme"]
    ResolveChoice -->|No| SystemPref --> ApplyTheme
    ApplyTheme --> RootClass["Set document root class"]
    ApplyTheme --> ColorScheme["Set color-scheme attribute"]
```

**Diagram sources**
- [app.rs:102-174](file://rust/crates/front-app/src/app.rs#L102-L174)
- [theme.rs:23-76](file://rust/crates/front-ui/src/components/theme.rs#L23-L76)
- [generated.rs:1-60](file://rust/crates/front-ui/src/tokens/generated.rs#L1-L60)

**Section sources**
- [theme.rs:1-155](file://rust/crates/front-ui/src/components/theme.rs#L1-L155)
- [app.rs:102-174](file://rust/crates/front-app/src/app.rs#L102-L174)
- [generated.rs:1-60](file://rust/crates/front-ui/src/tokens/generated.rs#L1-L60)
- [main.rs:60-74](file://rust/crates/front-app/src/main.rs#L60-L74)

### Tauri Desktop Integration Notes
The repository compiles Leptos into WebAssembly via Trunk. The WASM entry:
- Exposes a `wasm_start` function using `wasm-bindgen(start)`.
- Looks for a DOM element with ID `root`.
- Falls back to mounting directly to the document body when the root element is absent.
- Guards startup against multiple invocations using an atomic flag.

For Tauri integration:
- Include the `index.html` target produced by Trunk in the Tauri window.
- Ensure the backend proxy or embedded server forwards `/graphql` and `/metadata` to the Nudge server.
- Set CORS and cookie policies appropriately; browser transport uses bearer tokens or session cookies depending on configuration.
- Persist tokens, workspace identifiers, and server URLs in Tauri state or secure storage instead of browser local storage when targeting desktop environments.

**Section sources**
- [main.rs:14-45](file://rust/crates/front-app/src/main.rs#L14-L45)
- [client.rs:275-337](file://rust/crates/front-core/src/client.rs#L275-L337)
- [app.rs:90-140](file://rust/crates/front-app/src/app.rs#L90-L140)

### Build System and Asset Management
Trunk is configured to:
- Use `index.html` as the target.
- Serve the development server on `127.0.0.1:8080`.
- Pin `wasm-bindgen` to version `0.2.130`.

The shared build script:
- Changes directory into the front-end crate.
- Runs `trunk build --release`.
- Copies required font assets into the distribution directory.
- Copies the Nudge mark SVG asset into the distribution output.

Frontend assets are located under `rust/crates/front-app/assets` and include:
- Fonts.
- Icons.
- Global stylesheet entries.
- Theme token CSS.
- Manifest file.

**Section sources**
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)
- [build-frontend.sh:1-7](file://rust/tools/build-frontend.sh#L1-L7)

## Dependency Analysis

```mermaid
graph LR
    FrontApp["front-app"] --> FrontCore["front-core"]
    FrontApp --> FrontUi["front-ui"]
    FrontCore --> GlooNet["gloo-net (WASM)"]
    FrontCore --> Reqwest["reqwest (non-WASM)"]
    FrontApp --> Leptos["leptos + router + meta"]
    FrontUi --> Leptos
    FrontApp --> JsSys["js-sys"]
    FrontApp --> WebSys["web-sys"]
    FrontUi --> WebSys
```

**Diagram sources**
- [Cargo.toml (front-app):9-23](file://rust/crates/front-app/Cargo.toml#L9-L23)
- [Cargo.toml (front-core):1-31](file://rust/crates/front-core/src/Cargo.toml)
- [Cargo.toml (front-ui):1-24](file://rust/crates/front-ui/Cargo.toml#L1-L24)

Observed coupling:
- `front-app` depends on `front-core` for server communication, metadata, projections, and optimistic state; it depends on `front-ui` for reusable visuals.
- `front-core` isolates platform differences behind the `GraphQLClient` trait and conditional compilation for `gloo-net` versus `reqwest`.
- `front-ui` exposes tokens, icons, and components without tightly coupling to business pages.

Potential risks:
- Business pages may grow tightly coupled to raw GraphQL fields if they do not consistently use the record projection and view metadata helpers.
- Reusing optimistic engine state requires coordinating ownership between components and services because `QueryCache` and `RecordIndex` are mutable.

**Section sources**
- [Cargo.toml (front-app):1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [Cargo.toml (front-core):1-31](file://rust/crates/front-core/src/Cargo.toml)
- [Cargo.toml (front-ui):1-24](file://rust/crates/front-ui/Cargo.toml#L1-L24)

## Performance Considerations
- Use memoization for derived values computed frequently during render.
- Avoid recomputation by anchoring async effects to stable keys such as metadata revisions or page parameters.
- Prefer record-level updates through the optimistic engine instead of refetching entire lists when only one field changed.
- Keep query variable objects small and normalized; the cache key canonicalizer helps avoid spurious cache misses, but large or dynamic variables still increase key size.
- Monitor WebSocket/SSE lifetime to prevent leaked subscriptions from holding onto old cache entries.
- Use the gallery and design tokens to verify performance-sensitive styles, animations, and responsive breakpoints.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide
| Symptom | Likely cause | Action |
|---|---|---|
| App does not mount in a Tauri window | Missing or incorrect `root` element in the injected HTML | Verify the Tauri window HTML includes the expected root element ID and imports the bundled JS. |
| Theme stays light or ignores system setting | Stored theme preference exists or CSS is missing | Check persisted theme key and ensure token CSS is included in the build. |
| Network errors in production | Base URL, CORS, headers, or cookie policy mismatch | Inspect resolved server URL, credential strategy, and server CORS rules. |
| List does not update after mutation | Missing invalidation, failed mutation, or stale optimistic snapshot | Confirm mutation success path updates cache or rolls back; inspect `ClientError`. |
| Navigation shows loading screen forever | Unauthenticated user cannot reach workspace routes | Verify login completes and `/welcome` or workspace route is reached. |
| Build artifacts missing fonts or icons | Post-build copy step did not run | Run the shared build script or ensure asset copies occur in the deployment pipeline. |

**Section sources**
- [main.rs:25-59](file://rust/crates/front-app/src/main.rs#L25-L59)
- [app.rs:90-174](file://rust/crates/front-app/src/app.rs#L90-L174)
- [client.rs:312-399](file://rust/crates/front-core/src/client.rs#L312-L399)
- [build-frontend.sh:3-7](file://rust/tools/build-frontend.sh#L3-L7)

## Guidelines for Extension and Integration

### Adding a New Page
Recommended steps:
1. Create a page component under the front-app crate, using Leptos component syntax.
2. Add a `Route` entry inside the correct parent route group.
3. If the page loads server data, use the same pattern as existing pages: derive params/query, access contexts for auth and metadata, update signals, and perform async work inside `task::spawn_local`.
4. Guard sensitive pages with authentication checks and redirects.
5. Test both navigation and 404 fallback behavior.

Reference files:
- Route definition example: `[app.rs:217-294](file://rust/crates/front-app/src/app.rs#L217-L294)`
- Typical page data-loading and error handling: `[pages.rs:15-150](file://rust/crates/front-app/src/pages.rs#L15-L150)`

### Extending the UI Component Library
Follow these principles when adding or modifying reusable components:
- Prefer pure props and children functions over global mutable state.
- Publish state changes through callbacks or signals consumed by parent components.
- Use `front-ui` tokens instead of hard-coded spacing, color, size, and radius values.
- Support both light and dark schemes by deriving styles from tokens.
- Maintain accessibility: include `aria-*` attributes, keyboard interactions, focus management, and descriptive labels.
- Add tests validating accessible markup and theme correctness where relevant.

Reference files:
- Theme API: `[theme.rs:23-76](file://rust/crates/front-ui/src/components/theme.rs#L23-L76)`
- Generated tokens structure: `[generated.rs:1-60](file://rust/crates/front-ui/src/tokens/generated.rs#L1-L60)`
- Icon catalog shape and metadata: `[custom.rs:1-40](file://rust/crates/front-ui/src/icons/custom.rs#L1-L40)`

### Integrating New Features Into the Shell
When introducing features that affect global state or navigation:
1. Determine whether the feature requires workspace metadata, authentication, permissions, or SSE subscriptions.
2. Share state through Leptos contexts only when needed; prefer passing necessary signals through component props when scoped narrowly.
3. If affecting navigation, add routes under `WorkspaceLayout` and ensure the drawer is updated through metadata-driven navigation where applicable.
4. If mutating data, decide whether optimistic updates are safe and useful, or whether immediate server round-trips are clearer.
5. Add error and loading states consistently with existing pages.

Reference files:
- Context initialization and theme propagation: `[app.rs:120-174](file://rust/crates/front-app/src/app.rs#L120-L174)`
- Workspace navigation derivation: `[layout.rs:12-140](file://rust/crates/front-app/src/layout.rs#L12-L140)`

### Developing Locally
Typical development workflow:
1. Install the Rust toolchain and Node dependencies compatible with the project’s setup.
2. Run the Trunk dev server from the front-app crate.
3. Connect the dev server to a running Nudge backend.
4. Adjust stored server URL if the backend does not respond at the default origin.
5. Regenerate tokens or icons only after changing the upstream design system generator inputs.

Operational defaults:
- Dev server address and port are defined in Trunk.
- Default WASM bindgen version is pinned.
- Assets are copied by the shared build script.

Reference files:
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)
- [build-frontend.sh:1-7](file://rust/tools/build-frontend.sh#L1-L7)
- [app.rs:42-58](file://rust/crates/front-app/src/app.rs#L42-L58)

## Conclusion
Nudge’s frontend is a Leptos-based application that separates concerns cleanly between page composition, shared transport and state infrastructure, and a portable design system. Its strengths include:
- Clear routing and workspace layout structure.
- Reactive signal state and guarded async lifecycles.
- A robust optimistic mutation engine layered on top of a normalized query and record index.
- Consistent error handling across transports.
- Generated design tokens and a reusable icon catalog.
- Trunk-driven builds suitable for embedding into Tauri or other browsers.

Extensions should preserve these boundaries: keep page logic focused, reuse `front-core` abstractions, consume `front-ui` tokens and components, and maintain accessibility and theme compatibility throughout.

[No sources needed since this section summarizes without analyzing specific files]