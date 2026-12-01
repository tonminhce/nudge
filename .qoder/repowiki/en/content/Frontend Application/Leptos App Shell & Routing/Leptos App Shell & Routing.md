# Leptos App Shell & Routing

<cite>
**Referenced Files in This Document**
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [pages.rs](file://rust/crates/front-app/src/pages.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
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
This document explains Nudge’s frontend app shell built with Leptos and `leptos_router`. It covers:
- Application startup for both the browser bundle and a non-browser entry point.
- The root `App` component as the context provider for authentication state, workspace access, theme, and metadata caching.
- The routing architecture with public routes, authenticated layouts, nested object record routes, settings, and stub pages.
- The `AuthPage` workflow for sign-in, sign-up, password reset, and session storage.
- The `WorkspaceLayout` wrapper that guards authenticated areas, loads user permissions and workspace metadata, and provides navigation.
- Practical guidance for adding routes, implementing route guards, handling deep links, and working with local storage.

## Project Structure
The frontend app lives under `rust/crates/front-app/src`. The relevant files are:
- `main.rs`: Dual-mode bootstrap.
- `app.rs`: Root `App`, contexts, route definitions, persistence helpers, server URL resolution, and theme logic.
- `auth.rs`: Authentication UI, token flow, current user fetch, and theme toggle.
- `layout.rs`: Authenticated workspace layout and sidebar navigation.
- `pages.rs`: Record-oriented pages, parameters, queries, and GraphQL data loading.

```mermaid
graph TB
    Main["main.rs<br/>Dual entry-point bootstrap"] --> App["app.rs<br/>Root App + Router"]
    App --> Routes["app.rs<br/>Routes + ParentRoute"]
    Routes --> Public["auth.rs + pages.rs<br/>'/welcome', '/verify-email', etc."]
    Routes --> Workspace["layout.rs<br/>WorkspaceLayout"]
    Workspace --> ObjectIndex["pages.rs<br/>'/objects/:plural'"]
    Workspace --> ObjectShow["pages.rs<br/>'/object/:singular/:id'"]
    Workspace --> Settings["app.rs<br/>'/settings/*rest'"]
```

**Diagram sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [auth.rs:96-160](file://rust/crates/front-app/src/auth.rs#L96-L160)
- [layout.rs:62-238](file://rust/crates/front-app/src/layout.rs#L62-L238)
- [pages.rs:18-200](file://rust/crates/front-app/src/pages.rs#L18-L200)

**Section sources**
- [main.rs:11-40](file://rust/crates/front-app/src/main.rs#L11-L40)
- [app.rs:17-200](file://rust/crates/front-app/src/app.rs#L17-L200)

## Core Components
- **Startup bootstrap**: A shared `start()` function ensures single initialization and mounts the `App` component into the DOM.
- **Root `App`**: Provides application-wide contexts and defines all routes.
- **Authentication context**: Holds token, workspace ID, loaded user profile, and persisted tokens.
- **Workspace access context**: Tracks workspace permissions and client configuration.
- **Theme context**: Holds the active UI color scheme and persists it to local storage.
- **Metadata cache**: Loads workspace metadata once per revision, used by multiple components.
- **`WorkspaceLayout`**: Wraps authenticated routes, loads current user and permissions, updates sidebar based on workspace objects, and redirects unauthenticated users.
- **`AuthPage`**: Two-step email-and-password flow for signing in or signing up, with optional password reset.

**Section sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:29-199](file://rust/crates/front-app/src/app.rs#L29-L199)
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [layout.rs:62-238](file://rust/crates/front-app/src/layout.rs#L62-L238)
- [auth.rs:96-160](file://rust/crates/front-app/src/auth.rs#L96-L160)

## Architecture Overview

```mermaid
graph LR
    Browser["Browser Entry<br/>(WASM bindgen)"] --> WasmEntry["wasm_start()"]
    RustEntry["Non-WASM Entry<br/>main()"] --> Start["start()"]
    WasmEntry --> Start
    Start --> AppNode["App Context Providers<br/>+ Router"]
    AppNode --> Router["Router"]
    Router --> PublicRoutes["Public Routes"]
    Router --> AuthRoute["'/welcome' -> AuthPage"]
    AppNode --> Workspace["ParentRoute '' -> WorkspaceLayout"]
    Workspace --> NestedObjectIndex["'/objects/:plural'"]
    Workspace --> NestedRecordShow["'/object/:singular/:id'"]
    Workspace --> NestedSettings["'/settings/*rest'"]
```

**Diagram sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [layout.rs:62-238](file://rust/crates/front-app/src/layout.rs#L62-L238)
- [auth.rs:96-160](file://rust/crates/front-app/src/auth.rs#L96-L160)
- [pages.rs:18-200](file://rust/crates/front-app/src/pages.rs#L18-L200)

### Bootstrap Flow

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant WASM as "WASM Runtime"
    participant App as "App Root"
    participant Router as "leptos_router"
    participant Storage as "Local Storage"

    Browser->>WASM: Initialize bundle
    WASM-->>WASM: wasm_start() or main()
    WASM->>WASM: start()
    WASM->>App: mount_to(root) or mount_to_body(App)
    App->>App: Provide auth, theme, workspace access, metadata cache
    App->>Router: Initialize router and routes
    Router->>Storage: Read stored keys (token, workspaceId, theme, serverUrl)
    Router-->>Browser: Render matched route or fallback
```

**Diagram sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:29-199](file://rust/crates/front-app/src/app.rs#L29-L199)
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)

## Detailed Component Analysis

### Startup and Root Component
- `main.rs` exports two entry paths:
  - For web targets (`target_arch = "wasm32"`), `wasm_start()` is registered via `wasm_bindgen` and calls `start()`.
  - For other targets, `main()` also calls `start()` so the same bootstrap logic can be reused or tested outside the browser.
- `start()` prevents repeated mounting with an atomic flag and chooses either a specific root element from the page or falls back to mounting into the document body.

Key responsibilities:
- Prevent duplicate application initialization.
- Resolve DOM root element for mounted content.
- Keep environment-conditional behavior behind `cfg(target_arch = "wasm32")`.

**Section sources**
- [main.rs:11-40](file://rust/crates/front-app/src/main.rs#L11-L40)

### Root Contexts in `App`
The root `App` sets up these cross-cutting concerns:

| Context | Purpose | Persistence | Notes |
|---|---|---:|---|
| `AuthState` | Active session token, workspace identifier, and user profile | Token and workspace ID stored locally | Clearing token removes workspace ID and user profile |
| `RwSignal<Scheme>` | Active UI theme (`light` or `dark`) | Theme string stored locally | Falls back to system preference when no explicit choice exists |
| `WorkspaceAccess` | Workspace permissions and client configuration | None directly | Permissions cleared when the session ends; client config is fetched asynchronously |
| `WorkspaceMetadata` | Cached workspace metadata (objects, views, settings) | In-memory per task lifetime | Invalidated when the token is removed |
| Command menu signal | Controls whether the global command palette is open | None | Provided here for workspace-level components to open programmatically |

Important behaviors:
- On first render, the theme is resolved from stored preference or system setting.
- Document body class and `color-scheme` attribute are synchronized with the active theme.
- When the token disappears, metadata is invalidated and permissions are reset to a default context.
- Client configuration is fetched using the computed server URL.

```mermaid
flowchart TD
    Start(["App renders"]) --> ProvideMeta["Provide meta context"]
    ProvideMeta --> ProvideAuth["Create and provide AuthState"]
    ProvideAuth --> ProvideTheme["Resolve theme and provide RwSignal<Scheme>"]
    ProvideTheme --> ProvideMetadata["Create and provide WorkspaceMetadata"]
    ProvideMetadata --> ProvideAccess["Create and provide WorkspaceAccess"]
    ProvideAccess --> ObserveToken["Observe changes to token"]
    ObserveToken --> CleanCache{"Token present?"}
    CleanCache -->|No| Invalidate["Invalidate metadata and clear permissions"]
    CleanCache -->|Yes| FetchConfig["Fetch client configuration"]
    FetchConfig --> UpdateAccess["Set workspace config"]
    Invalidate --> SyncBody["Sync document body class and style"]
    UpdateAccess --> SyncBody
    SyncBody --> RouterInit["Initialize leptos_router and routes"]
```

**Diagram sources**
- [app.rs:45-199](file://rust/crates/front-app/src/app.rs#L45-L199)
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)

**Section sources**
- [app.rs:29-199](file://rust/crates/front-app/src/app.rs#L29-L199)
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)

### Route Definitions and Navigation Model
Routes are defined inside `<Router> <Routes>`.

#### Public Routes
- `/welcome`: Authentication page.
- `/verify-email`: Stub placeholder for email verification.
- `/reset-password/:token`: Placeholder for resetting a password using a link token.
- `/invite/:hash`: Placeholder for joining through an invite link hash.
- `/workspace-activation`: Placeholder for activating a workspace.
- `/create/profile`, `/sync/emails`, `/invite-team`, `/book-call`, `/plan-required`, `/authorize`: Feature-specific placeholder or integration routes.
- `/gallery`: Front-end UI gallery for testing theme and visual components.

#### Authenticated Section
Authenticated sections are wrapped by a parent route for the empty path `''`, whose view is `WorkspaceLayout`. Child routes under this parent include:
- `''`: Redirects to `/objects/people`.
- `/objects/:plural`: List and operations for pluralized record types.
- `/objects/:plural/:id`: Alternative identity route for records.
- `/object/:singular/:id`: Canonical detail route for a specific record of a singular-named object.
- `/settings/*rest`: Dynamic settings routes.
- `/getting-started`, `/workflows`, `/workflow/:id`, `/agents`, `/agent/:id`, `/chat/*rest`, `/inbox/*rest`, `/home`, `/page/:id`, `/dpa`: Feature and stub routes for future or scaffolding purposes.

A catch-all route returns the `NotFoundPage`.

```mermaid
flowchart TD
    Router["leptos Router"] --> Welcome["/welcome -> AuthPage"]
    Router --> Gallery["/gallery -> GalleryPage"]
    Router --> PublicStubs["Other public stub routes"]
    Router --> Workspace["'' -> WorkspaceLayout (parent)"]
    Workspace --> ObjectsPlural["/objects/:plural -> RecordIndexPage"]
    Workspace --> ObjectIdAlts["/objects/:plural/:id -> RecordIndexPage"]
    Workspace --> ObjectSingular["/object/:singular/:id -> RecordShowPage"]
    Workspace --> Settings["/settings/*rest -> SettingsPage"]
    Workspace --> Features["Feature stubs and navigation routes"]
    Router --> NotFound["*rest -> NotFoundPage"]
```

**Diagram sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)

**Section sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)

### Authentication Page and Session Handling
`AuthPage` implements a multi-step authentication experience:
1. Collect the email address.
2. Determine whether a user already exists.
3. Optionally collect a password.
4. Call a sign-in or sign-up API depending on presence.
5. Store the returned token and workspace ID.
6. Load the current user and persist the user profile in memory.
7. Navigate to `/objects/people`.

It also supports sending a password-reset email and displays feedback for success and error states. After successful authentication, navigation uses `use_navigate`, which integrates with `leptos_router`.

```mermaid
sequenceDiagram
    participant User as "User"
    participant AuthPage as "AuthPage"
    participant Storage as "Local Storage"
    participant Server as "Nudge Server"
    participant Router as "leptos_router"

    User->>AuthPage: Enter email and optionally password
    AuthPage->>Server: Check if user exists
    Server-->>AuthPage: Existence result
    alt Sign Up
        AuthPage->>Server: Create account
    else Sign In
        AuthPage->>Server: Authenticate credentials
    end
    Server-->>AuthPage: Session with token and workspaceId
    AuthPage->>Storage: Persist nudge.token
    AuthPage->>Storage: Persist nudge.workspaceId
    AuthPage->>Server: Fetch current user
    Server-->>AuthPage: User profile
    AuthPage->>Router: Navigate to "/objects/people"
```

**Diagram sources**
- [auth.rs:96-160](file://rust/crates/front-app/src/auth.rs#L96-L160)

**Section sources**
- [auth.rs:96-160](file://rust/crates/front-app/src/auth.rs#L96-L160)

### WorkspaceLayout and Protected Navigation
`WorkspaceLayout` wraps the authenticated portion of the application. Its responsibilities include:
- Reading `AuthState` to determine authentication status.
- Loading the current user and updating permissions through `WorkspaceAccess`.
- Loading workspace metadata and computing visible navigation items.
- Redirecting unauthenticated visitors to `/welcome`.
- Providing global search, workspace branding, settings access, and a sign-out action.
- Rendering child routes through `leptos_router::Outlet`.

Unauthenticated rendering intentionally shows a loading indicator before redirect, avoiding blank-screen behavior during session checks.

```mermaid
classDiagram
    class AuthState {
        +Option<String> token
        +Option<String> workspace_id
        +Option<Value> user
        +is_authenticated() bool
        +sign_out() void
    }

    class WorkspaceAccess {
        +PermissionContext permissions
        +ClientConfig config
    }

    class WorkspaceLayout {
        +loads_user_and_permissions()
        +loads_workspace_objects()
        +redirects_if_unauthenticated()
        +renders_sidebar_and_routes()
    }

    class AuthPage {
        +submits_credentials()
        +persists_token()
        +navigates_after_login()
    }

    WorkspaceLayout --> AuthState : "reads auth state"
    WorkspaceLayout --> WorkspaceAccess : "updates permissions"
    AuthPage --> AuthState : "writes token and workspaceId"
```

**Diagram sources**
- [app.rs:38-91](file://rust/crates/front-app/src/app.rs#L38-L91)
- [layout.rs:62-238](file://rust/crates/front-app/src/layout.rs#L62-L238)
- [auth.rs:96-160](file://rust/crates/front-app/src/auth.rs#L96-L160)

**Section sources**
- [layout.rs:62-238](file://rust/crates/front-app/src/layout.rs#L62-L238)

### Deep Linking and Record Pages
Record-focused routes demonstrate strong deep-link support:
- `RecordShowPage` reads dynamic URL parameters (`singular`, `id`) and query parameters (`edit=1`).
- It uses workspace metadata to resolve object definitions.
- It builds a GraphQL query and performs a network request to load the target record.
- An effect watches the `edit` query parameter and triggers a relation options load when editing is requested.

This pattern enables shareable URLs such as `/object/person/abc123` and `/objects/people?tab=...`-style query patterns.

```mermaid
sequenceDiagram
    participant Router as "Router"
    participant Show as "RecordShowPage"
    participant Metadata as "WorkspaceMetadata"
    participant GraphQl as "GraphQL Client"
    participant State as "Component Signals"

    Router->>Show: Match "/object/:singular/:id"
    Show->>Show: Read params and query
    Show->>Metadata: Load workspace metadata
    Metadata-->>Show: Object definition
    Show->>GraphQl: Execute find-by-id query
    GraphQl-->>Show: Record payload
    Show->>State: Populate record, draft, and metadata
    alt Query contains "edit=1"
        Show->>GraphQl: Load relation options
        GraphQl-->>Show: Relation options
        Show->>State: Open edit mode
    end
```

**Diagram sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [pages.rs:18-200](file://rust/crates/front-app/src/pages.rs#L18-L200)

**Section sources**
- [pages.rs:18-200](file://rust/crates/front-app/src/pages.rs#L18-L200)

### Adding New Routes
To add a new authenticated feature route:
1. Create or reuse a page component.
2. Register a child route under the `ParentRoute` that uses `WorkspaceLayout`.
3. Use the provided contexts (`AuthState`, `WorkspaceAccess`, `WorkspaceMetadata`) to access authentication and workspace data.
4. Add matching entries to workspace navigation or the command menu if appropriate.
5. Ensure your route has a unique path and includes a meaningful page title through the existing title mechanism.

Existing examples follow similar patterns:
- Record index: `/objects/:plural`.
- Record detail: `/object/:singular/:id`.
- Dynamic settings: `/settings/*rest`.

**Section sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [layout.rs:130-200](file://rust/crates/front-app/src/layout.rs#L130-L200)
- [pages.rs:18-200](file://rust/crates/front-app/src/pages.rs#L18-L200)

### Implementing Route Guards
Currently, authentication protection works primarily through the layout boundary:
- Public routes are rendered outside `WorkspaceLayout`.
- `WorkspaceLayout` redirects to `/welcome` when the user is not authenticated.
- Inside workspace views, code commonly assumes authentication because of this layout guard.

Recommended approach for additional route-specific guards:
1. Create a guard wrapper component.
2. Read `AuthState.is_authenticated()`.
3. Return a redirect or loader when access is denied.
4. Wrap the intended route view with that guard inside `leptos_router`.

Keep in mind:
- Existing workspace routes implicitly rely on `WorkspaceLayout` rather than individual guards.
- Any new top-level route should explicitly decide whether it belongs under the protected parent route.

**Section sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [layout.rs:118-135](file://rust/crates/front-app/src/layout.rs#L118-L135)

### Local Storage Patterns
The app stores four primary values under named keys:

| Key | Content | Usage |
|---|---|---|
| `nudge.token` | Authentication token | Identifies the logged-in session |
| `nudge.workspaceId` | Selected workspace identifier | Scopes workspace-level data |
| `nudge.serverUrl` | Optional server override | Overrides computed base origin for the backend |
| `nudge.theme` | `"light"` or `"dark"` | Persists user-selected color scheme |
| `nudge.user` | Not persisted | Profile is kept only in memory after login |

Persistence helpers:
- `read_storage(key)` returns a cached value from `local_storage`.
- `write_storage(key, value)` writes a string value.
- `remove_storage(key)` clears a persisted key.

Server URL resolution follows this priority:
1. Explicitly stored `nudge.serverUrl`, when non-empty.
2. Current page origin, when available.
3. Hardcoded fallback URL when neither is available.

Theme resolution follows this priority:
1. Stored theme preference.
2. System preference if the browser supports media queries.
3. Light theme as the final default.

```mermaid
flowchart TD
    GetServer["resolve_server_url(stored_origin, origin)"] --> HasStored{"nudge.serverUrl exists?"}
    HasStored -->|Yes| UseStored["Return stored server URL"]
    HasStored -->|No| HasOrigin{"Origin exists?"}
    HasOrigin -->|Yes| UseOrigin["Return current origin"]
    HasOrigin -->|No| Fallback["Return hardcoded fallback URL"]
```

**Diagram sources**
- [app.rs:139-169](file://rust/crates/front-app/src/app.rs#L139-L169)

**Section sources**
- [app.rs:92-169](file://rust/crates/front-app/src/app.rs#L92-L169)
- [app.rs:293-346](file://rust/crates/front-app/src/app.rs#L293-L346)

### Navigating Across Pages
Navigation occurs through `leptos_router` hooks and declarative elements:
- Programmatic navigation uses `use_navigate()` from `AuthPage` and `WorkspaceLayout`.
- Declarative navigation uses `leptos_router::components::A` in sidebar links and header controls.
- Initial routing may reprogram navigation, such as the initial redirect to `/objects/people`.

Deep-link behavior depends on stable route patterns:
- Resource identifiers appear in path segments.
- Optional modes or filters are represented by query parameters where applicable.

**Section sources**
- [auth.rs:96-160](file://rust/crates/front-app/src/auth.rs#L96-L160)
- [layout.rs:170-238](file://rust/crates/front-app/src/layout.rs#L170-L238)
- [pages.rs:18-60](file://rust/crates/front-app/src/pages.rs#L18-L60)

## Dependency Analysis
The following diagram illustrates how the frontend source modules relate to each other.

```mermaid
graph LR
    Main["main.rs"] --> App["app.rs"]
    App --> Auth["auth.rs"]
    App --> Layout["layout.rs"]
    App --> Pages["pages.rs"]
    Layout --> Auth
    Pages --> App
```

Coupling summary:
- `main.rs` depends only on the bootstrap and the root `App`.
- `app.rs` owns routing, contexts, server URL, theme resolution, and storage helpers.
- `auth.rs` consumes `App` contexts and navigation for authentication flows.
- `layout.rs` consumes `App` contexts and drives authenticated workspace behavior.
- `pages.rs` consumes `App` contexts and interacts with metadata, GraphQL clients, and record update utilities.

Potential improvements:
- Extract route-group wrappers into dedicated modules when route count increases further.
- Centralize navigation destinations for repeated paths (such as post-login redirect) to avoid duplication.
- Introduce a small guard utility module if more fine-grained route-level authorization is needed beyond layout-based protection.

**Diagram sources**
- [main.rs:1-20](file://rust/crates/front-app/src/main.rs#L1-L20)
- [app.rs:1-44](file://rust/crates/front-app/src/app.rs#L1-L44)
- [auth.rs:1-30](file://rust/crates/front-app/src/auth.rs#L1-L30)
- [layout.rs:1-30](file://rust/crates/front-app/src/layout.rs#L1-L30)
- [pages.rs:1-30](file://rust/crates/front-app/src/pages.rs#L1-L30)

**Section sources**
- [main.rs:1-20](file://rust/crates/front-app/src/main.rs#L1-L20)
- [app.rs:1-44](file://rust/crates/front-app/src/app.rs#L1-L44)
- [auth.rs:1-30](file://rust/crates/front-app/src/auth.rs#L1-L30)
- [layout.rs:1-30](file://rust/crates/front-app/src/layout.rs#L1-L30)
- [pages.rs:1-30](file://rust/crates/front-app/src/pages.rs#L1-L30)

## Performance Considerations
- Single-mount guarantee: The `AtomicBool` flag prevents multiple root mounts, which avoids unnecessary reinitialization and duplicate subscriptions.
- Deferred computation: Background tasks use `spawn_local` so expensive API calls do not block UI rendering.
- Conditional reloads: Workspace metadata and permissions are refreshed based on signal generations to avoid stale updates when inputs change rapidly.
- Memoization: Navigation object lists and derived user names compute only when dependencies change.
- Lightweight storage operations: Local storage interactions are guarded by availability checks and generally perform synchronous read/write ops for small configuration strings.

Best practices observed:
- Avoid blocking async work inside reactive effects without generation guards.
- Prefer context-level caches for workspace-wide data rather than repeating network calls across every page.
- Keep storage writes minimal and localized around authentication state mutations.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Multiple apps initialize unexpectedly | Duplicate mount triggered | Verify single `start()` call; confirm root element selection. |
| Token does not persist after reload | Local storage unavailable or corrupted | Check `read_storage` / `write_storage` behavior and browser storage permission. |
| Workspace shows loading but never redirects after logout | Unauthenticated handler missing or token signal unchanged | Confirm `WorkspaceLayout` redirects when `is_authenticated()` is false. |
| Theme resets on reload | Missing `nudge.theme` key or system preference changed | Set an explicit theme value; remember that system preference can override until explicitly stored. |
| Wrong backend API target | Incorrect `nudge.serverUrl` or origin resolution | Inspect `resolve_server_url`; ensure origin is valid or provide explicit server URL. |
| Record page shows “record not found” | No matching record for the supplied ID or object name | Validate URL parameters and workspace object naming. |
| Edit mode does not trigger automatically | Missing or incorrect query parameter | Ensure URL includes the expected query parameter, such as the edit flag documented in record show behavior. |

**Section sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:92-169](file://rust/crates/front-app/src/app.rs#L92-L169)
- [layout.rs:118-140](file://rust/crates/front-app/src/layout.rs#L118-L140)
- [pages.rs:18-100](file://rust/crates/front-app/src/pages.rs#L18-L100)

## Conclusion
Nudge’s frontend shell is centered on a clear separation between unauthenticated entry points and an authenticated workspace root. `App` acts as both context supplier and router coordinator. `AuthPage` manages the token lifecycle and persistent session state, while `WorkspaceLayout` gates authenticated features and synchronizes workspace metadata and permissions. Routes use conventional resource-like paths that enable strong deep-link support, especially for record display and editing. Local storage holds token, workspace scope, server URL overrides, and theme choices. The architecture is extensible: new pages can be added as routes, navigation can be centralized through workspace metadata, and route guards can be layered around sensitive areas as needs evolve.