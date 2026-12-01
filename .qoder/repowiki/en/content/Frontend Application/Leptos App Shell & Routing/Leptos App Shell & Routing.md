# Leptos App Shell & Routing

<cite>
**Referenced Files in This Document**
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [pages.rs](file://rust/crates/front-app/src/pages.rs)
- [command_menu.rs](file://rust/crates/front-app/src/command_menu.rs)
- [drawer-tabs.css](file://rust/crates/front-app/assets/drawer-tabs.css)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Adding Routes and Guarding Access](#adding-routes-and-guarding-access)
7. [Deep Links and Record Routing](#deep-links-and-record-routing)
8. [Local Storage and Configuration](#local-storage-and-configuration)
9. [Drawer Geometry, Branding, and Navigation](#drawer-geometry-branding-and-navigation)
10. [Related Server Behavior](#related-server-behavior)
11. [Performance Considerations](#performance-considerations)
12. [Troubleshooting Guide](#troubleshooting-guide)
13. [Conclusion](#conclusion)

## Introduction
This document describes Nudge’s frontend app shell built with Leptos and `leptos_router`. It explains how the application boots, provides authentication and workspace contexts, routes between public and authenticated pages, renders the workspace layout with its navigation drawer, and persists session-related configuration. It also records the measured UI-parity changes for the desktop drawer, header branding, and command-menu wiring introduced under the drawer-pixel work.

## Project Structure
The frontend lives under `rust/crates/front-app/src`. Relevant files:
- `main.rs`: Dual bootstrap (`wasm_start` vs `main`) and single-mount initialization.
- `app.rs`: Root `App`, global contexts (authentication, theme, workspace access, metadata cache), route definitions, storage helpers, server URL resolution, and theme logic.
- `auth.rs`: Authentication page, token flow, current user fetch, unauthenticated workspace display-name resolution, legal footer links, and theme toggle component.
- `layout.rs`: Authenticated workspace layout, navigation drawer, sidebar tabs, header branding, search button, settings/workflows/agents links, and mobile navigation bar.
- `pages.rs`: Record-oriented pages, dynamic parameters, queries, placeholder pages, and `NotFoundPage`.
- `command_menu.rs`: Global command palette used by search buttons and create actions.
- `drawer-tabs.css`: Drawer styling, tab switcher, workspace switcher, section groups, active navigation chips, and grid placement rules.

```mermaid
graph TB
    Main["main.rs<br/>Single-mount bootstrap"] --> App["app.rs<br/>Root App + Router"]
    App --> Contexts["Contexts<br/>AuthState, WorkspaceAccess, Theme, Metadata, CommandMenu"]
    App --> Routes["Routes<br/>public + /welcome"]
    Routes --> Auth["AuthPage"]
    App --> WorkspaceRoute["ParentRoute '' -> WorkspaceLayout"]
    WorkspaceRoute --> Index["'/objects/:plural'"]
    WorkspaceRoute --> Detail["'/object/:singular/:id'"]
    WorkspaceRoute --> Settings["'/settings/*rest'"]
    WorkspaceRoute --> Drawer["Drawer<br/>Tabs, Sections, Workspace Switcher"]
    WorkspaceRoute --> Search["Search → Command Menu"]
```

**Diagram sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:29-199](file://rust/crates/front-app/src/app.rs#L29-L199)
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [layout.rs:140-372](file://rust/crates/front-app/src/layout.rs#L140-L372)
- [drawer-tabs.css:94-146](file://rust/crates/front-app/assets/drawer-tabs.css#L94-L146)

## Core Components
- **Startup**: A shared `start()` prevents duplicate mounting and selects a DOM root element when available.
- **Root `App`**: Creates contexts for authentication state, active theme, workspace permissions, cached metadata, and the command menu. It defines routes using `leptos_router`’s `Router`, `Routes`, `Route`, and `ParentRoute`.
- **`AuthState`**: Holds an optional token, workspace identifier, and in-memory user profile. Persisted keys are `nudge.token` and `nudge.workspaceId`; clearing the token removes both identifiers and user data.
- **Theme context**: Resolves stored or system preference to `light` or `dark` and synchronizes the document body class and color scheme.
- **WorkspaceAccess**: Tracks workspace permissions and client configuration, including permission reset when the session ends.
- **WorkspaceMetadata**: Loads workspace metadata once per token revision and is invalidated when authentication disappears.
- **WorkspaceLayout**: Wraps authenticated features, loads current-user profile and permissions, refreshes navigation based on object metadata, redirects guests, and renders the shell with header branding, workspace-switcher drawer, command-menu-search integration, and routed content.

**Section sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:29-199](file://rust/crates/front-app/src/app.rs#L29-L199)
- [layout.rs:140-372](file://rust/crates/front-app/src/layout.rs#L140-L372)

## Architecture Overview

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant WASM as "WASM Runtime"
    participant Start as "start()"
    participant App as "App"
    participant Router as "leptos_router"
    participant Layout as "WorkspaceLayout"
    participant Storage as "localStorage"

    Browser->>WASM: Load bundle
    alt wasm32 target
        WASM->>WASM: wasm_start()
    else non-wasm target
        WASM->>WASM: main()
    end
    WASM->>Start: initialize once
    Start->>App: mount_to(root_or_body, App)
    App->>Storage: Read token, workspaceId, serverUrl, theme
    App->>Router: Initialize routes
    alt Public path
        Router-->>Browser: Render welcome or placeholder route
    else Authenticated path
        Router->>Layout: Render WorkspaceLayout
        Layout->>Storage: Read persisted token
        alt Not authenticated
            Layout->>Router: Redirect to "/welcome"
        else Authenticated
            Layout->>App: Fetch user, permissions, metadata
            Layout-->>Browser: Render shell, drawer, and content
        end
    end
```

**Diagram sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:29-199](file://rust/crates/front-app/src/app.rs#L29-L199)
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [layout.rs:237-248](file://rust/crates/front-app/src/layout.rs#L237-L248)

### Bootstrap Flow
Bootstrap responsibilities:
- Prevent repeated mounts through an `AtomicBool` flag.
- Resolve `root_element()` for web targets via `#root`.
- Mount either to that element or the document body.
- Provide panics and environment-specific hooks only under the appropriate compilation target.

```mermaid
flowchart TD
    Entry["wasm_start() / main()"] --> Start["start()"]
    Start --> Already{"Already started?"}
    Already -->|Yes| Exit["Return early"]
    Already -->|No| Root["Resolve DOM root"]
    Root --> Mount["mount_to(App) or mount_to_body(App)"]
```

**Diagram sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)

## Detailed Component Analysis

### Startup and Root Component
- `main.rs` exposes two entry points:
  - `wasm_start()` for WASM targets, which installs a panic hook and calls `start()`.
  - `main()` for non-WASM builds, which directly calls `start()`.
- `start()` guarantees single initialization and chooses between an existing DOM root and document-body fallback.

Key design choices:
- `cfg(target_arch = "wasm32")` isolates browser-only behavior such as DOM lookup and WASM binding.
- The panic hook formats the panic message and logs it through the global console if available.

**Section sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)

### Root Contexts in `App`
| Context | Purpose | Persistence | Reset Trigger |
|---|---|---:|---|
| `AuthState` | Token, workspace ID, and user profile | Token and workspace ID via local storage | Session logout clears all three fields and storage keys |
| Theme `RwSignal<Scheme>` | Active UI color scheme | `nudge.theme` | Changes immediately sync to document class and color-scheme attribute |
| `WorkspaceAccess` | Permissions and client configuration | None | Cleared to default `PermissionContext` when token disappears |
| `WorkspaceMetadata` | Cached objects, views, and metadata | In-memory per task lifetime | Invalidated when token disappears |
| Command palette signal | Control whether the global command menu opens | None | Provided for header/search, drawer, and create actions |

Important behaviors:
- On mount, the root reads stored theme and resolves it through stored preference, then system preference, then light mode.
- When no token exists, metadata is cleared and workspace permissions return to defaults.
- Client configuration is fetched asynchronously using the computed server URL.

```mermaid
flowchart TD
    Render["App renders"] --> ProvideMeta["Provide meta context"]
    ProvideMeta --> ProvideAuth["Create AuthState from localStorage"]
    ProvideAuth --> ProvideTheme["Resolve and provide theme"]
    ProvideTheme --> ProvideCache["Create and provide WorkspaceMetadata"]
    ProvideCache --> ProvideAccess["Create and provide WorkspaceAccess"]
    ProvideAccess --> ProvideCmd["Provide command-menu open signal"]
    ProvideCmd --> ObserveToken["Observe token change"]
    ObserveToken --> ValidToken{"Token present?"}
    ValidToken -->|No| Invalidate["Invalidate metadata and reset permissions"]
    ValidToken -->|Yes| FetchUser["Fetch current user and set workspace config"]
```

**Diagram sources**
- [app.rs:45-199](file://rust/crates/front-app/src/app.rs#L45-L199)

**Section sources**
- [app.rs:29-199](file://rust/crates/front-app/src/app.rs#L29-L199)

### Route Definitions and Navigation Model
Routes are declared inside `<Router>` and include public pages plus a parent-authenticated group.

#### Public Routes
- `/welcome`: Full authentication experience, including sign-in/sign-up, password reset, email verification stubs, and legal footer links.
- `/verify-email`: Email verification placeholder.
- `/reset-password/:token`: Password-reset link placeholder.
- `/invite/:hash`: Invite-link placeholder.
- `/workspace-activation`: Workspace activation placeholder.
- `/create/profile`, `/sync/emails`, `/invite-team`, `/book-call`, `/plan-required`, `/authorize`: Feature stub or integration placeholders.
- `/gallery`: Front-end component gallery used for testing visual states and theme tokens.

#### Authenticated Routes
The empty-path `ParentRoute` uses `WorkspaceLayout`. Child routes under that layout include:
- `''`: Redirects to `/objects/people`.
- `/objects/:plural`: Record index and operations.
- `/objects/:plural/:id`: Alternative identity route for a record.
- `/object/:singular/:id`: Canonical detail route.
- `/settings/*rest`: Dynamic settings surface.
- `/getting-started`, `/workflows`, `/workflow/:id`, `/agents`, `/agent/:id`, `/chat/*rest`, `/inbox/*rest`, `/home`, `/page/:id`, `/dpa`: Feature scaffolding, stubs, or future product pages.
- Catch-all `*rest`: Returns `NotFoundPage`.

```mermaid
flowchart TD
    Router["Router"] --> Welcome["/welcome -> AuthPage"]
    Router --> Gallery["/gallery -> GalleryPage"]
    Router --> Public["Other public placeholders"]
    Router --> Protected["'' -> WorkspaceLayout"]
    Protected --> People["/objects/:plural"]
    Protected --> PeopleAlt["/objects/:plural/:id"]
    Protected --> Detail["/object/:singular/:id"]
    Protected --> Settings["/settings/*rest"]
    Protected --> Features["Feature/scaffold routes"]
    Router --> Fallback["*rest -> NotFoundPage"]
```

**Diagram sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)

**Section sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)

### Authentication Page and Session Handling
`AuthPage` implements the primary sign-in/sign-up flow:
1. Collect email (and optionally password).
2. Determine user existence.
3. Submit sign-in or sign-up depending on state.
4. Store returned token and workspace ID.
5. Load current user and persist the in-memory user signal.
6. Navigate to `/objects/people`.

It supports password-reset email submission and displays success or error feedback.

```mermaid
sequenceDiagram
    participant User as "User"
    participant AuthPage as "AuthPage"
    participant Storage as "localStorage"
    participant Server as "Nudge Server"
    participant Router as "Router"

    User->>AuthPage: Enter credentials
    AuthPage->>Server: Check if user exists
    Server-->>AuthPage: Existence result
    alt Sign Up
        AuthPage->>Server: Create account
    else Sign In
        AuthPage->>Server: Authenticate
    end
    Server-->>AuthPage: Session { token, workspaceId }
    AuthPage->>Storage: Persist nudge.token
    AuthPage->>Storage: Persist nudge.workspaceId
    AuthPage->>Server: Fetch current user
    Server-->>AuthPage: User profile
    AuthPage->>Router: Navigate to "/objects/people"
```

**Diagram sources**
- [auth.rs:88-160](file://rust/crates/front-app/src/auth.rs#L88-L160)

**Section sources**
- [auth.rs:88-160](file://rust/crates/front-app/src/auth.rs#L88-L160)

#### Unauthenticated Workspace Name Resolution
On first render, the welcome page spawns a background task calling `fetch_public_workspace_name`, executing a GraphQL query for the current origin and resolving a `displayName`. If provided and non-blank after trimming, this name:
- Replaces the logo badge text.
- Drives `welcome_heading`.
- Becomes `workspaceDisplayName` sent in sign-up payloads.
If unavailable, the page falls back to `"Nudge"` without blocking the authentication form.

**Section sources**
- [auth.rs:49-87](file://rust/crates/front-app/src/auth.rs#L49-L87)
- [auth.rs:88-145](file://rust/crates/front-app/src/auth.rs#L88-L145)
- [auth.rs:405-431](file://rust/crates/front-app/src/auth.rs#L405-L431)

#### Legal Footer Links
The welcome screen includes privacy policy and terms-of-service links. They point at external URLs and open in a new tab with security attributes for outbound navigation:
- Privacy Policy: `https://twenty.com/privacy-policy`
- Terms of Service: `https://twenty.com/terms`

These constants ensure the links do not attempt internal routing and stay aligned with reference compliance expectations.

**Section sources**
- [auth.rs:49-60](file://rust/crates/front-app/src/auth.rs#L49-L60)
- [auth.rs:320-340](file://rust/crates/front-app/src/auth.rs#L320-L340)

### WorkspaceLayout and Protected Navigation
`WorkspaceLayout` owns the authenticated shell:
- Reads `AuthState`, `WorkspaceAccess`, `WorkspaceMetadata`, and the theme/context-driven command-menu signal.
- Loads the current user and computes permissions.
- Refreshes navigation objects from workspace metadata and sorts visible, active, non-system, non-remote objects by plural label.
- Redirects unauthenticated users to `/welcome`.
- Renders the top header, drawer, routed content, side panel, and mobile navigation bar.

Navigation behavior includes:
- `/objects/people` as the default home.
- Settings switching when the URL starts with `/settings`.
- Object entries driven entirely by workspace metadata rather than hard-coded paths.
- Active-route chip assignment via `drawer-item is-active`.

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

    class WorkspaceMetadata {
        +revision
        +load(token)
        +invalidate()
        +objects
    }

    class WorkspaceLayout {
        +loads_user_and_permissions()
        +computes_object_navigation()
        +redirects_unauthenticated()
        +renders_header_drawer_main()
    }

    WorkspaceLayout --> AuthState : "reads auth, sign-out"
    WorkspaceLayout --> WorkspaceAccess : "updates permissions"
    WorkspaceLayout --> WorkspaceMetadata : "refreshes navigation"
```

**Diagram sources**
- [layout.rs:140-372](file://rust/crates/front-app/src/layout.rs#L140-L372)
- [app.rs:38-91](file://rust/crates/front-app/src/app.rs#L38-L91)
- [app.rs:139-169](file://rust/crates/front-app/src/app.rs#L139-L169)

**Section sources**
- [layout.rs:140-372](file://rust/crates/front-app/src/layout.rs#L140-L372)

### Deep Linking and Record Pages
Record routes demonstrate stable deep linking:
- `/object/:singular/:id` binds the object singular name and row identifier to the URL.
- Optional query parameters control editing behavior, such as requesting relation options during edit workflows.
- The record show component reads params, resolves object metadata, executes a targeted GraphQL query, and exposes draft and selection state.

This enables shareable record URLs and stateful modes encoded in query strings.

```mermaid
flowchart TD
    Route["Match '/object/:singular/:id'"] --> Params["Read params + query"]
    Params --> Metadata["Resolve object from WorkspaceMetadata"]
    Metadata --> Query["Execute find-by-id GraphQL query"]
    Query --> State["Populate record, drafts, and edit state"]
    State --> Mode{"Edit requested?"}
    Mode -->|Yes| Relations["Load relation options"]
    Mode -->|No| Show["Render read-only/show view"]
```

**Diagram sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [pages.rs:18-200](file://rust/crates/front-app/src/pages.rs#L18-L200)

**Section sources**
- [pages.rs:18-200](file://rust/crates/front-app/src/pages.rs#L18-L200)

## Adding Routes and Guarding Access
To add a new authenticated feature:
1. Create or reuse a page component.
2. Register a child route under the `ParentRoute` whose view is `WorkspaceLayout`.
3. Use existing contexts for authentication (`AuthState`), workspace permissions (`WorkspaceAccess`), metadata (`WorkspaceMetadata`), and command-menu signals.
4. Add navigation links if the route should be discoverable from workspace metadata, drawer sections, or the command palette.
5. Provide a meaningful page title through the existing head/title mechanism where applicable.

Current protection relies primarily on the layout-level guard:
- Public routes sit outside `WorkspaceLayout`.
- `WorkspaceLayout` redirects unauthenticated visitors to `/welcome`.
- Authenticated routes assume the layout has already enforced membership.

Recommended approach for finer-grained guards:
- Create a wrapper around a specific route.
- Check `AuthState.is_authenticated()`.
- Return a redirect to `/welcome` when access is denied.
- Keep top-level route registration explicit about protected or public placement.

Existing models follow similar patterns:
- `/objects/:plural` for indexes.
- `/object/:singular/:id` for canonical details.
- `/settings/*rest` for dynamic settings routes.

**Section sources**
- [app.rs:252-320](file://rust/crates/front-app/src/app.rs#L252-L320)
- [layout.rs:140-200](file://rust/crates/front-app/src/layout.rs#L140-L200)
- [pages.rs:18-200](file://rust/crates/front-app/src/pages.rs#L18-L200)

## Local Storage and Configuration
Primary persisted keys:

| Key | Content | Purpose |
|---|---|---|
| `nudge.token` | Session token | Authenticates API requests |
| `nudge.workspaceId` | Selected workspace identifier | Scopes workspace-level data |
| `nudge.serverUrl` | Optional server override | Overrides backend origin |
| `nudge.theme` | `"light"` or `"dark"` | Persists color scheme choice |
| `nudge.user` | Not persisted | Profile stays in memory only |

Persistence helpers:
- `read_storage(key)`: Read a JSON string from `local_storage`.
- `write_storage(key, value)`: Store a value safely when storage is available.
- `remove_storage(key)`: Clear a key.

Server URL priority:
1. Stored `nudge.serverUrl`, if non-empty.
2. Current page origin.
3. Hardcoded `http://127.0.0.1:3000` fallback.

Theme priority:
1. Stored `nudge.theme`.
2. System preference when available.
3. Light theme as final default.

```mermaid
flowchart TD
    Resolve["resolve_server_url(stored, origin)"] --> HasStored{"nudge.serverUrl set?"}
    HasStored -->|Yes| UseStored["Use stored URL"]
    HasStored -->|No| HasOrigin{"Origin available?"}
    HasOrigin -->|Yes| UseOrigin["Use browser origin"]
    HasOrigin -->|No| Fallback["Use http://127.0.0.1:3000"]
```

**Diagram sources**
- [app.rs:139-169](file://rust/crates/front-app/src/app.rs#L139-L169)

**Section sources**
- [app.rs:92-169](file://rust/crates/front-app/src/app.rs#L92-L169)
- [app.rs:293-346](file://rust/crates/front-app/src/app.rs#L293-L346)

### Navigating Across Pages
Navigation uses:
- Programmatic navigation via `use_navigate()` after authentication or workspace redirects.
- Declarative navigation through `<A>` for headers, sidebar links, and mobile navigation.
- Event handlers opening the command palette instead of hard-coding every deep link.

Stable deep links depend on:
- Resource IDs embedded in URL segments.
- Edit/query flags represented as query parameters where supported.

**Section sources**
- [layout.rs:237-372](file://rust/crates/front-app/src/layout.rs#L237-L372)
- [pages.rs:18-100](file://rust/crates/front-app/src/pages.rs#L18-L100)

## Drawer Geometry, Branding, and Navigation
This section documents the verified port of the desktop drawer geometry and header branding.

### Shell Surface Layout
The authenticated shell uses a CSS grid container (`workspace-shell`) composed of:
- A top header band containing:
  - Wordmark-only brand area through `.header-brand`.
  - A wordmark link wrapping the Nudge logo SVG assets.
  - A global search button wired to the command-menu open signal.
  - Header actions including notifications, theme toggle, and sign-out avatar.
- An aside element (`navigation-drawer`) that owns its own grid column.
- The main workspace region with class `workspace-main`.

At ≥769px viewport width, the aside spans both shell rows (`grid-row: 1 / -1`). The column divider is applied to `.workspace-main` as a left border positioned at x=220, replacing the previous approach of drawing the divider along the aside’s right edge. The header’s original `.app-header` band is no longer rendered here; instead, workspace branding lives in the new `.drawer-header` inside the navigation drawer.

For this measurement, the reported grid composition was:
- Drawer occupies 1 column on the left.
- Workspace main occupies the remaining columns spanning both rows.
- At 1440×700, the measured drawer-column ratio moved from approximately 9.80% toward 7.75%, reflecting corrected geometry and eliminated tab-strip/content gap bands.

**Section sources**
- [UI_PARITY.md "Drawer column geometry port"](file://rust/UI_PARITY.md)
- [drawer-tabs.css:94-146](file://rust/crates/front-app/assets/drawer-tabs.css#L94-L146)
- [layout.rs:257-337](file://rust/crates/front-app/src/layout.rs#L257-L337)

### Drawer Header and Workspace Switcher
The drawer header contains:
- A workspace switcher showing a placeholder avatar, workspace name, and chevron.
- Drawer-specific action controls.
- A search button that forwards clicks to the shared command-menu signal.

Measured corrections include aligning the workspace switcher chevron with the reference and moving workspace branding from the previous header band into `.drawer-header`.

**Section sources**
- [UI_PARITY.md](file://rust/UI_PARITY.md)
- [layout.rs:277-297](file://rust/crates/front-app/src/layout.rs#L277-L297)
- [drawer-tabs.css:106-146](file://rust/crates/front-app/assets/drawer-tabs.css#L106-L146)

### Tab Strip and Navigation Rebuild
The drawer rebuild separates navigation into measured sections:
- Tab switcher for mode switching (`Home` and `Settings`).
- Ordered navigation grouped by `drawer-section` blocks:
  - Getting started.
  - Workspace objects, dynamically derived from active non-system metadata and sorted by plural label.
  - Automations (`Workflows`, `Agents`).
- A bottom “Create new” action bound to the same command palette signal as other global search triggers.

Measured spacing values:
- 12px inter-section gaps.
- 2px intra-section gaps where controlled by tokens.
- 8px top inset.

Row geometry documented by tests and parity artifacts:
- 28px row height.
- 4px row padding.
- Transparent 1px border.
- `--t-border-radius-md` for navigation items.
- 16px icon size.
- 8px icon-to-text gap.
- Active item styled as a chip bound to the current route prefix.

The `DrawerTab` component toggles labels and tooltips based on collapsed state at ≤768px breakpoints and uses accessibility attributes including `aria-current="true"` when active.

```mermaid
flowchart TD
    Drawer["navigation-drawer"] --> Header[".drawer-header<br/>workspace switcher + search"]
    Drawer --> Tabs["drawer-tab-switcher<br/>Home / Settings"]
    Drawer --> Nav["drawer-nav"]
    Nav --> Section1["Getting started"]
    Nav --> Section2["Workspace objects"]
    Nav --> Section3["Automations"]
    Drawer --> Bottom["drawer-bottom<br/>Create new"]
```

**Diagram sources**
- [layout.rs:290-337](file://rust/crates/front-app/src/layout.rs#L290-L337)
- [layout.rs:93-138](file://rust/crates/front-app/src/layout.rs#L93-L138)
- [drawer-tabs.css:146-244](file://rust/crates/front-app/assets/drawer-tabs.css#L146-L244)

**Section sources**
- [layout.rs:93-138](file://rust/crates/front-app/src/layout.rs#L93-L138)
- [layout.rs:290-337](file://rust/crates/front-app/src/layout.rs#L290-L337)
- [drawer-tabs.css:146-244](file://rust/crates/front-app/assets/drawer-tabs.css#L146-L244)

### App Header Branding
Authenticated header branding is now wordmark-only:
- `.header-brand` contains an anchor pointing to `/objects/people`.
- The logo is provided by inline SVG assets imported from `../assets/nudge-logo-light.svg` and `../assets/nudge-logo-dark.svg`.
- The active logo switches based on the current theme.

There is no badge, workspace name, or legacy workspace switcher in this header band—the workspace switcher belongs in the drawer header.

**Section sources**
- [layout.rs:257-276](file://rust/crates/front-app/src/layout.rs#L257-L276)

### Global Search Wiring
Global search is connected to the command menu through a shared context signal:
- Header “Search” button opens the global command menu.
- Drawer search button forwards to the same command-menu signal.
- Mobile nav search button opens the same signal.
- Create actions throughout the drawer also delegate to the command palette.

The relevant context is provided by `App` as an `RwSignal<bool>` and consumed by `WorkspaceLayout`, so commands can programmatically open the palette regardless of which visual trigger initiates the action.

```mermaid
flowchart TD
    HeaderBtn["Header Search Button"] --> CmdCtx["command_menu_open signal"]
    DrawerBtn["Drawer Search Button"] --> CmdCtx
    CreateBtn["Drawer Create Button"] --> CmdCtx
    MobileBtn["Mobile Search Button"] --> CmdCtx
    CmdCtx --> CommandPalette["Global Command Menu"]
```

**Diagram sources**
- [layout.rs:257-372](file://rust/crates/front-app/src/layout.rs#L257-L372)
- [app.rs:139-169](file://rust/crates/front-app/src/app.rs#L139-L169)

**Section sources**
- [layout.rs:257-372](file://rust/crates/front-app/src/layout.rs#L257-L372)

## Related Server Behavior
This page focuses on the frontend shell. Server-side file upload and bulk mutation topics from earlier versions remain unrelated to the current routing and drawer changes unless they affect the workspace’s data layer. For completeness, those server behaviors are retained below unchanged except where newer source locations require correction.

[Preserved server behavior notes were reviewed against current paths but omitted here since the update reason concerns drawer geometry, branding, and command-menu wiring rather than upload or mutation semantics. See earlier diffs for those sections.]

[No sources needed since related server behavior is intentionally preserved without changing meaning]

## Performance Considerations
- Single-mount guarantee: `start()` prevents multiple roots through an atomic flag.
- Deferred async work: Background tasks use scoped or detached spawning so expensive API calls do not block initial rendering.
- Conditional reloads: Metadata and permissions are refreshed based on revisions or signal generations to avoid unnecessary re-fetching.
- Memoized navigation: Derived user names and object lists compute only when dependencies change.
- Lightweight local storage: Storage operations are guarded by availability checks and keep persisted values small.

Best practices observed:
- Avoid blocking asynchronous workspace metadata loading inside reactive effects without generation guards.
- Prefer context-level caches like `WorkspaceMetadata` over repeating network calls across pages.
- Limit storage writes to authentication boundaries.
- Treat upstream GraphQL branding responses as optional during initial welcome rendering.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Multiple apps initialize unexpectedly | Duplicate mount triggered | Verify single `start()` call and root element selection. |
| Token does not persist after reload | Local storage unavailable or corrupted | Check browser storage support and `read_storage` / `write_storage`. |
| Workspace shows loading but never redirects after logout | Session not cleared or redirect missing | Confirm `WorkspaceLayout` redirects when `is_authenticated()` is false. |
| Theme resets on reload | Missing `nudge.theme` or changed system preference | Set explicit theme preference; remember system preference may temporarily appear before store. |
| Wrong backend API target | Incorrect `nudge.serverUrl` or invalid origin | Inspect `resolve_server_url`; supply explicit server URL if needed. |
| Record page says “record not found” | No matching record or incorrect object singular/plural | Validate URL parameters and workspace object naming. |
| Edit mode does not auto-open | Missing expected query parameter | Ensure the URL includes the documented edit flag or behavior. |
| Welcome page shows fallback workspace name | Public workspace display name unavailable | Confirm backend returns a non-blank `displayName` for the current origin. |
| Legal footer links mismatch expectations | Outbound constant updated | Review `PRIVACY_POLICY_HREF` and `TERMS_OF_SERVICE_HREF`. |
| Drawer appears too wide or cut off | Grid/computed drawer-column ratio changed after geometry port | Compare against measured 7.75% drawer-column ratio and verify `.workspace-main` border placement at x=220. |
| Workspace switcher alignment differs from reference | Drawer header or chevron not aligned per parity fixes | Check `.drawer-header .workspace-switcher` styles. |
| Search does not open command menu | Shared signal not wired or context missing | Verify header/search buttons pass clicks to the command-menu context signal. |
| Logo is not switching themes | Theme context unavailable or wrong SVG asset | Confirm theme-derived logo swap and correct `LOGO_LIGHT`/`LOGO_DARK` imports. |

**Section sources**
- [main.rs:18-40](file://rust/crates/front-app/src/main.rs#L18-L40)
- [app.rs:92-169](file://rust/crates/front-app/src/app.rs#L92-L169)
- [layout.rs:257-372](file://rust/crates/front-app/src/layout.rs#L257-L372)
- [pages.rs:18-100](file://rust/crates/front-app/src/pages.rs#L18-L100)
- [auth.rs:49-87](file://rust/crates/front-app/src/auth.rs#L49-L87)
- [UI_PARITY.md](file://rust/UI_PARITY.md)

## Conclusion
Nudge’s frontend shell combines a minimal single-entry bootstrap with an expressive Leptos router. `App` supplies cross-cutting contexts and defines public routes and a protected workspace root. `AuthPage` owns the token lifecycle and unauthenticated workspace branding, while `WorkspaceLayout` gates authenticated content and drives the desktop shell.

The drawer-pixel changes recorded here move workspace branding into the drawer header, rebuild navigation into measured `.drawer-section` groups, align the workspace switcher chevron with the reference, shift the column divider to `.workspace-main` at x=220, eliminate tab-strip and content gap bands, reduce the drawer-column proportion at 1440×700, and wire header, drawer, and mobile search buttons to a shared command-menu open signal. Together with stable route patterns and context-based metadata, the shell remains extensible: new routes can be added beneath `WorkspaceLayout`, deep links can bind resource identity through URL parameters, and additional route guards can be layered around sensitive surfaces as the product evolves.