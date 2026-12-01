# Authentication State

<cite>
**Referenced Files in This Document **
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [settings.rs](file://rust/crates/front-app/src/settings.rs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
- [access_context.rs](file://rust/crates/front-core/src/access_context.rs)
- [lib.rs](file://rust/crates/front-core/src/lib.rs)
- [Cargo.toml (front-app)](file://rust/crates/front-app/Cargo.toml)
- [Cargo.toml (front-core)](file://rust/crates/front-core/Cargo.toml)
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
This document explains how Nudge’s Leptos-based frontend manages authentication state, persists user sessions, and makes session information available to components through Reactivity and context providers. It focuses on:

- The `AuthState` structure that holds the bearer token, workspace ID, and serialized user profile data.
- Local storage persistence for tokens, workspace identifiers, and optional server URL configuration.
- Signing in and out flows, including how successful logins populate context state.
- Providing authenticated state through a Leptos context so descendant components can access it.
- Current limitations around token refresh, logout cleanup, cross-tab synchronization, and multi-workspace support.
- Practical guidance for extending the implementation with protected routes, graceful expiration handling, secure cleanup, and proper error management.

## Project Structure
The authentication-related frontend code is split across two Rust/Leptos crates:

| Crate | Responsibility |
| --- | --- |
| `nudge-front-app` | Application shell, routing, authentication UI, `AuthState`, localStorage helpers, and provider wiring. |
| `nudge-front-core` | Shared frontend utilities such as GraphQL client abstractions, request options, error models, and permission contexts. |

```mermaid
graph TB
    subgraph "Application"
        FrontAppMain["front-app<br/>main.rs"]
        FrontAppApp["front-app<br/>app.rs"]
        FrontAppAuth["front-app<br/>auth.rs"]
        FrontAppSettings["front-app<br/>settings.rs"]
    end

    subgraph "Shared Frontend Core"
        FrontCoreClient["front-core<br/>client.rs"]
        FrontCoreAccess["front-core<br/>access_context.rs"]
        FrontCoreLib["front-core<br/>lib.rs"]
    end

    FrontAppMain --> FrontAppApp
    FrontAppAuth --> FrontAppApp
    FrontAppSettings --> FrontAppApp
    FrontAppApp --> FrontCoreClient
    FrontAppApp --> FrontCoreAccess
    FrontCoreClient --> FrontCoreLib
    FrontCoreAccess --> FrontCoreLib
```

**Diagram sources**
- [main.rs:1-40](file://rust/crates/front-app/src/main.rs#L1-L40)
- [app.rs:1-120](file://rust/crates/front-app/src/app.rs#L1-L120)
- [auth.rs:1-L60](file://rust/crates/front-app/src/auth.rs#L1-L60)
- [settings.rs:1-L60](file://rust/crates/front-app/src/settings.rs#L1-L60)
- [client.rs:1-L60](file://rust/crates/front-core/src/client.rs#L1-L60)
- [access_context.rs:1-L40](file://rust/crates/front-core/src/access_context.rs#L1-L40)
- [lib.rs:1-L16](file://rust/crates/front-core/src/lib.rs#L1-L16)

**Section sources**
- [main.rs:1-40](file://rust/crates/front-app/src/main.rs#L1-L40)
- [Cargo.toml (front-app):1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [Cargo.toml (front-core):1-31](file://rust/crates/front-core/Cargo.toml#L1-L31)

## Core Components
Nudge’s frontend authentication surface is centered around a small number of focused primitives:

- `AuthState`: A Clonable reactive holder for the active authentication session. It includes a bearer token, an identifier for the active workspace, and a generic JSON user object.
- Storage helpers: Functions for reading, writing, and removing browser local storage entries used by the application.
- Provider wiring: The app creates one `AuthState` instance, injects it through Leptos context, and clears derived workspace permissions when no token is present.
- Auth UI and settings layer: These components consume `AuthState` directly rather than invoking it exclusively through a dedicated service.

```mermaid
classDiagram
    class AuthState {
        +token : Option~String~
        +workspace_id : Option~String~
        +user : Option~Value~
        +new()
        +is_authenticated() bool
        +sign_out() void
    }

    class StorageHelpers {
        +read_storage(key) Option~String~
        +write_storage(key, value) void
        +remove_storage(key) void
        +server_url() String
        +current_origin() String
    }

    class SettingsPage {
        +consumes AuthState for current user load
    }

    class BrowserGraphQLClient {
        +execute(base_url, query, options) GraphQlResponse
    }

    AuthState --> StorageHelpers : "initializes from and clears to"
    SettingsPage --> AuthState : "reads token via context"
    SettingsPage --> BrowserGraphQLClient : "calls current user API"
```

**Diagram sources**
- [app.rs:40-L120](file://rust/crates/front-app/src/app.rs#L40-L120)
- [settings.rs:1-L60](file://rust/crates/front-app/src/settings.rs#L1-L60)
- [client.rs:110-L160](file://rust/crates/front-core/src/client.rs#L110-L160)

### AuthState Lifecycle

| Phase | Behavior |
| --- | --- |
| Initialization | Reads `nudge.token` and `nudge.workspaceId` from localStorage into reactive signals. |
| Successful authentication | Updates token, workspace ID, and optionally fetches and caches the current user profile. |
| Sign-out | Clears all three fields and removes persisted token and workspace keys. |
| Unauthenticated state | Invalidates metadata and resets workspace permissions through effects attached to the main application component. |

**Section sources**
- [app.rs:40-L120](file://rust/crates/front-app/src/app.rs#L40-L120)

## Architecture Overview
The runtime authentication flow uses Leptos reactive signals together with browser local storage. Context acts as the shared delivery mechanism, but there is no separate auth service wrapper; components read or update `AuthState` fields directly.

```mermaid
flowchart TD
    Start(["App startup"]) --> InitAuth["Create AuthState<br/>Read nudge.token and nudge.workspaceId"]
    InitAuth --> ProvideContext["Provide AuthState through Leptos context"]
    ProvideContext --> LoadConfig["Load client config from server"]
    LoadConfig --> HasToken{"Has token?"}
    HasToken -->|No| ResetPermissions["Clear metadata cache<br/>Reset workspace permissions"]
    HasToken -->|Yes| RenderRoutes["Render routed pages"]
    RenderRoutes --> UserInteraction["User interacts with auth or settings pages"]
    UserInteraction --> SigninFlow["Attempt sign-in"]
    SigninFlow --> Success{"Login success?"}
    Success -->|Yes| UpdateState["Set token, workspace, and user signals"]
    Success -->|No| ShowError["Show login error"]
    UpdateState --> PersistState["Write token and workspaceId to localStorage"]
    PersistState --> Navigate["Navigate to application route"]
    ResetPermissions --> RenderRoutes
    ShowError --> End(["Idle state"])
    Navigate --> End
```

**Diagram sources**
- [main.rs:18-L40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:105-L170](file://rust/crates/front-app/src/app.rs#L105-L170)
- [auth.rs:40-L130](file://rust/crates/front-app/src/auth.rs#L40-L130)

## Detailed Component Analysis

### Authentication State Definition and Persistence
`AuthState` is the primary source of truth for the logged-in session:

- `token`: The current bearer token; stored in localStorage under the key `nudge.token`.
- `workspace_id`: The selected workspace identifier; stored in localStorage under `nudge.workspaceId`.
- `user`: A JSON representation of the current user, fetched after a successful login.

Local storage operations are intentionally simple:

| Operation | Key Behavior |
| --- | --- |
| Read storage | Uses the browser `localStorage` API wrapped in `Option` propagation for missing windows or storage. |
| Write storage | Silently ignores failures when local storage is unavailable. |
| Remove storage | Used during sign-out to delete persisted credentials. |
| Server URL resolution | Derives the backend origin from either a stored value or the current page origin. |

```mermaid
flowchart TD
    CreateAuth["AuthState::new()"] --> ReadToken["Read 'nudge.token'"]
    CreateAuth --> ReadWorkspace["Read 'nudge.workspaceId'"]
    ReadToken --> StoredToken{"Token exists?"}
    ReadWorkspace --> StoredWorkspace{"Workspace exists?"}
    StoredToken -->|Yes| SetReactiveToken["Set reactive token signal"]
    StoredToken -->|No| NullToken["Token is None"]
    StoredWorkspace -->|Yes| SetReactiveWorkspace["Set reactive workspace signal"]
    StoredWorkspace -->|No| NullWorkspace["Workspace is None"]
    NullToken --> Ready["AuthState ready"]
    NullWorkspace --> Ready
    SetReactiveToken --> Ready
    SetReactiveWorkspace --> Ready
```

**Diagram sources**
- [app.rs:60-L120](file://rust/crates/front-app/src/app.rs#L60-L120)

**Section sources**
- [app.rs:40-L120](file://rust/crates/front-app/src/app.rs#L40-L120)

### Sign-In Flow
The authentication UI composes the workflow through a few steps:

1. Validate the email field.
2. Optionally check whether the user already exists.
3. Perform sign-in or sign-up depending on existence.
4. On success, write the token and workspace identifier to both reactive signals and localStorage.
5. Attempt to fetch and cache the current user profile in the reactive `user` field.
6. Redirect to an application route.

```mermaid
sequenceDiagram
    participant UI as "Auth UI component"
    participant API as "Remote GraphQL endpoint"
    participant Auth as "AuthState"
    participant LS as "localStorage"
    participant Router as "Navigation"

    UI->>UI: "Validate email/password"
    UI->>API: "Sign in or sign up"
    API-->>UI: "Session with token and workspace identifier"
    UI->>Auth: "Set token signal"
    UI->>Auth: "Set workspace_id signal"
    UI->>LS: "Persist 'nudge.token'"
    UI->>LS: "Persist 'nudge.workspaceId'"
    UI->>API: "Fetch current user with token"
    API-->>UI: "Current user profile"
    UI->>Auth: "Set user signal"
    UI->>Router: "Navigate to application route"
```

**Diagram sources**
- [auth.rs:40-L160](file://rust/crates/front-app/src/auth.rs#L40-L160)
- [app.rs:60-L120](file://rust/crates/front-app/src/app.rs#L60-L120)

**Section sources**
- [auth.rs:1-L160](file://rust/crates/front-app/src/auth.rs#L1-L160)

### Sign-Out and Cleanup
Sign-out is implemented as a simple synchronous operation on `AuthState`. It:

- Sets the token, workspace ID, and user fields to empty values.
- Removes `nudge.token` and `nudge.workspaceId` from localStorage.

Important gaps in the current implementation include:

- No explicit network call to invalidate the server-side session.
- No cancellation of active requests or SSE streams.
- No removal of other application state, such as metadata caches, permission contexts, or UI-specific flags.
- No guarantee that other tabs or iframes observing the same local storage are notified, because there is no `storage` event listener here.

```mermaid
flowchart TD
    CallSignOut["Call AuthState.sign_out()"] --> ClearToken["Clear token signal"]
    ClearToken --> ClearWorkspace["Clear workspace_id signal"]
    ClearWorkspace --> ClearUser["Clear user signal"]
    ClearUser --> RemoveTokenStorage["Remove 'nudge.token'"]
    RemoveTokenStorage --> RemoveWorkspaceStorage["Remove 'nudge.workspaceId'"]
    RemoveWorkspaceStorage --> EffectCheck["App effect checks token is None"]
    EffectCheck --> ClearMetadata["Invalidate metadata cache"]
    ClearMetadata --> ClearPermissions["Reset workspace permissions"]
    ClearPermissions --> Ready["Unauthenticated state"]
```

**Diagram sources**
- [app.rs:40-L120](file://rust/crates/front-app/src/app.rs#L40-L120)

**Section sources**
- [app.rs:60-L120](file://rust/crates/front-app/src/app.rs#L60-L120)

### Accessing Authenticated State in Components
Components consume `AuthState` directly using Leptos context functions rather than a higher-level authorization helper. The settings page demonstrates this pattern:

- It retrieves `AuthState` with `expect_context::<AuthState>()`.
- It inspects `auth.token.get()` before attempting to call the current-user API.
- If no token exists, it surfaces an “authentication required” message and stops loading user or permission data.

This approach is straightforward but leaves navigation and protection logic scattered across pages rather than centralized in a router guard.

```mermaid
flowchart TD
    Component["Component requiring authentication"] --> GetContext["Get AuthState from context"]
    GetContext --> CheckToken{"auth.token.present()?"}
    CheckToken -->|No| ShowAuthRequired["Show authentication required or redirect"]
    CheckToken -->|Yes| LoadData["Call server with token"]
    LoadData --> Success{"Server response valid?"}
    Success -->|Yes| UseData["Render protected content"]
    Success -->|No| HandleError["Handle expired or invalid token"]
```

**Diagram sources**
- [settings.rs:60-L120](file://rust/crates/front-app/src/settings.rs#L60-L120)

**Section sources**
- [settings.rs:1-L130](file://rust/crates/front-app/src/settings.rs#L1-L130)

### GraphQL Requests and Authorization Headers
Frontend requests carry authorization through `RequestOptions`. Bearer tokens are provided through `bearer_token(...)`, while session cookies are supported through `session_cookie(...)`. For settings-related endpoints, the current-sign-in path sends bearer tokens directly from `AuthState.token`.

```mermaid
classDiagram
    class RequestOptions {
        +endpoint
        +operation_name
        +variables
        +bearer_token : Option~String~
        +session_cookie : Option~String~
        +new(endpoint)
        +bearer_token(token) Self
        +session_cookie(cookie) Self
    }

    class GraphQLClient {
        <<trait>>
        +execute(base_url, query, options) Result
        +execute_data(base_url, query, options) Result
    }

    GraphQLClient <|.. BrowserGraphQLClient : "implementation"
    SettingsPage --> RequestOptions : "construct bearer-token options"
```

**Diagram sources**
- [client.rs:110-L160](file://rust/crates/front-core/src/client.rs#L110-L160)
- [settings.rs:80-L130](file://rust/crates/front-app/src/settings.rs#L80-L130)

**Section sources**
- [client.rs:110-L160](file://rust/crates/front-core/src/client.rs#L110-L160)
- [settings.rs:60-L130](file://rust/crates/front-app/src/settings.rs#L60-L130)

## Dependency Analysis
The authentication subsystem depends on:

- Leptos core for reactive signals, contexts, and effects.
- `leptos_router` for navigation hooks and route infrastructure.
- Browser APIs exposed through `web-sys`, specifically local storage and window location.
- `front-core` for GraphQL transport, request options, and workspace permissions.
- UI primitives for toast notifications and icon rendering within the authentication UI.

```mermaid
graph LR
    Leptos["Leptos<br/>signals &amp; contexts"] --> AuthState["AuthState"]
    Router["leptos_router"] --> Navigation["Use navigate in auth UI"]
    WebSys["web-sys<br/>localStorage/window"] --> Storage["read/write/remove storage"]
    FrontCore["front-core"] --> Client["GraphQL client &amp; request options"]
    FrontUi["front-ui"] --> Toast["Toast feedback"]

    AuthState --> Storage
    AuthState --> Client
    Settings["Settings page"] --> AuthState
    AuthUI["Auth UI"] --> AuthState
```

**Diagram sources**
- [Cargo.toml (front-app):1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [Cargo.toml (front-core):1-31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [client.rs:1-L60](file://rust/crates/front-core/src/client.rs#L1-L60)
- [app.rs:60-L170](file://rust/crates/front-app/src/app.rs#L60-L170)

**Section sources**
- [Cargo.toml (front-app):1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [Cargo.toml (front-core):1-31](file://rust/crates/front-core/Cargo.toml#L1-L31)
- [lib.rs:1-L16](file://rust/crates/front-core/src/lib.rs#L1-L16)

## Performance Considerations
The current authentication implementation is lightweight and does not contain complex algorithms:

| Area | Complexity and Impact |
| --- | --- |
| `AuthState` initialization | O(1) localStorage reads on app startup. |
| Sign-in updates | O(1) signal writes and string persistence calls; additional work comes only from fetching the current user profile. |
| Sign-out | O(1) signal assignments and two localStorage removals. |
| Settings load | Performs a backend call for each token change unless the caller deduplicates work. |
| Permission context construction | Linear in the number of permission strings returned by the server. |

Optimization opportunities include:

- Avoid unnecessary re-fetches when the same token remains unchanged.
- Cache the current-user profile until logout or explicit refresh.
- Debounce repeated settings reloads where safe.
- Centralize request cancellation and stream cleanup around logout rather than leaving it implicit.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Symptom: Token Is Lost After Page Reload
**Likely cause:** The token was not written to localStorage before navigation, or localStorage is unavailable or blocked.

**Where to investigate:**

- Confirm the token is set on both the reactive `AuthState` and localStorage during sign-in.
- Check the storage helper functions and the browser environment used for local storage access.

**Section sources**
- [auth.rs:100-L160](file://rust/crates/front-app/src/auth.rs#L100-L160)
- [app.rs:80-L120](file://rust/crates/front-app/src/app.rs#L80-L120)

### Symptom: Settings Shows “Authentication Required”
**Likely cause:** `auth.token` is `None`, so the settings page loads without calling the current-user endpoint.

**Where to investigate:**

- Verify that a successful sign-in sets the token.
- Check whether sign-out cleared the token unexpectedly.
- Confirm that the token has not expired and the server is rejecting further requests.

**Section sources**
- [settings.rs:60-L130](file://rust/crates/front-app/src/settings.rs#L60-L130)

### Symptom: Logout Does Not Stop Active Work
**Likely cause:** Logout currently clears local state but does not cancel pending tasks, close active connections, or invalidate server-side session.

**Recommended cleanup additions:**

- Close any SSE connections used by the application.
- Cancel pending GraphQL or HTTP requests.
- Invalidate metadata caches and reset global flags explicitly at logout.
- Consider logging out of the backend session instead of only removing local fields.

**Section sources**
- [app.rs:60-L120](file://rust/crates/front-app/src/app.rs#L60-L120)

### Symptom: Multiple Tabs Do Not Sync Login State
**Likely cause:** There is no registered `storage` event listener for synchronization across tabs.

**Recommended improvement:**

- Listen for `storage` events when the application initializes.
- Sync token, workspace, and related UI state when `nudge.token` or `nudge.workspaceId` changes in another tab.
- Guard against redundant reloads and stale events after user actions in the same tab.

[No sources needed since this section provides general guidance]

### Symptom: Workspace Data Remains After Switching Users
**Likely cause:** Logout clears token and workspace but may not reset cached metadata or permissions.

**Where to look:**

- Review workspace metadata, permission context, and client configuration cleanup in the app effect that observes authentication state.
- Ensure that switching users also resets workspace-scoped state before loading new profiles.

**Section sources**
- [app.rs:105-L170](file://rust/crates/front-app/src/app.rs#L105-L170)

## Conclusion
Nudge’s frontend authentication is intentionally minimal. It centers on a reactive `AuthState` with simple localStorage persistence, direct integration between the auth UI and the reactive store, and contextual access from pages like settings. This design is easy to understand and fast to implement.

Its trade-offs are clear:

- There is no dedicated auth service layer around the signals.
- Protected routes rely on per-page checks rather than centralized guards.
- Token refresh and server-side session invalidation are not present.
- Cross-tab synchronization is absent.
- Logout cleanup is limited to clearing local signals and two storage entries.

For production-grade security and reliability, consider:

- Adding a central auth service that owns lifecycle events and request orchestration.
- Implementing protected route wrappers that inspect `AuthState.is_authenticated()`.
- Supporting short-lived tokens with automatic refresh strategies, including retry-on-expiration handling.
- Registering a storage event listener to synchronize tabs.
- Extending sign-out to cancel active operations and clear backend sessions.
- Evaluating whether storing long-lived bearer tokens in localStorage is appropriate for the threat model, and considering more secure alternatives where feasible.