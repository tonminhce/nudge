# Application Pages & Features

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [pages.rs](file://rust/crates/front-app/src/pages.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [record_filters.rs](file://rust/crates/front-app/src/record_filters.rs)
- [record_order.rs](file://rust/crates/front-app/src/record_order.rs)
- [view_query.rs](file://rust/crates/front-app/src/view_query.rs)
- [settings.rs](file://rust/crates/front-app/src/settings.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [side_panel.rs](file://rust/crates/front-app/src/side_panel.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [head.rs](file://rust/crates/front-app/src/head.rs)
- [command_menu.rs](file://rust/crates/front-app/src/command_menu.rs)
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
This document explains the frontend application built into the Nudge repository: how workspace pages are organized, how records for People, Companies, Deals, and other standard objects are created and edited, how filters and sorting work, where Settings pages live, and how authentication flows including sign-in, password reset, two-factor integration through server-provided login tokens, and session persistence. It also documents the side navigation, command palette, global search, and provides practical guidance for adding new pages, implementing business workflows, and integrating with backend GraphQL and REST APIs.

The frontend is a Leptos web application compiled to WebAssembly. It mounts an `App` component, resolves authentication and workspace configuration, and renders the `WorkspaceLayout` together with authenticated route pages for record indexes, record details, and settings.

## Project Structure
At the top level, the frontend entry point is located at `rust/crates/front-app/src/main.rs`. It declares the feature modules for the app shell, authentication, command menu, layout, pages, record table, filtering, ordering, view queries, record field editing, record index rendering, settings, and the side panel. The Rust modules map directly to user-facing features:

| Module | Primary responsibility |
|---|---|
| `main.rs` | Bootstraps the Leptos app, attaches it to the DOM, and exposes the Wasm entry point. |
| `app.rs` | Global state, theme, workspace access, authentication signals, storage helpers, and the root routing shell. |
| `layout.rs` | Workspace layout, header, navigation drawer, profile dropdown, global search trigger, and authenticated redirect logic. |
| `pages.rs` | Record show page, duplicate detection, edit flow, and record title/breadcrumb rendering. |
| `records.rs` | Workspace metadata cache, metadata and command menu queries, record query construction, cursor pagination helpers, and relation options loading. |
| `record_index.rs` | Record index page with table, search, saved views, filters, sorts, create modal, pagination, and optional server-sent events integration. |
| `record_filters.rs` | User-built filter rules mapped to backend filter predicates. |
| `view_query.rs` | Mapping from saved view filters and sorts into backend-compatible query fragments. |
| `record_order.rs` | Sort field mapping for composite fields, address subfields, relations, and default sort strategies. |
| `settings.rs` | Settings navigation, current-user context, experience and profile settings, data model object listing, and section authorization. |
| `auth.rs` | Authentication form, sign-in, sign-up, email check, password reset, token exchange, and current-user resolution. |
| `side_panel.rs` | Record-side panel overlay, history, keyboard accessibility, and event-driven content switching. |
| `command_menu.rs` | Command palette, contextual items, metadata-driven navigation commands, and search record results. |
| `head.rs` | Title stack, favicon lifecycle, workspace logo fetching, and document head setup. |

```mermaid
graph TB
    Main["main.rs<br/>Bootstrap"] --> App["app.rs<br/>Root app, auth state, theme, routing"]
    App --> Layout["layout.rs<br/>WorkspaceLayout"]
    Layout --> Sidebar["layout.rs<br/>Navigation drawer"]
    Layout --> Outlet["layout.rs<br/>Main outlet"]
    Outlet --> RecordsPage["pages.rs<br/>Record show/edit"]
    Outlet --> IndexPage["record_index.rs<br/>Record index list"]
    Outlet --> SettingsPage["settings.rs<br/>Settings sections"]
    RecordsPage --> RecordsLibrary["records.rs<br/>Metadata & record requests"]
    IndexPage --> Filters["record_filters.rs<br/>User filter builder"]
    IndexPage --> Orders["record_order.rs<br/>Sort builders"]
    IndexPage --> ViewQuery["view_query.rs<br/>Saved views mapper"]
    SettingsPage --> SettingsLibrary["records.rs<br/>WorkspaceMetadata"]
    Sidebar --> CommandPalette["command_menu.rs<br/>Command palette"]
    Auth["auth.rs<br/>Sign-in/sign-up/reset"] --> App
    SidePanel["side_panel.rs<br/>Record side panel"] --> RecordsPage
```

**Diagram sources**
- [main.rs:1-74](file://rust/crates/front-app/src/main.rs#L1-L74)
- [app.rs:1-200](file://rust/crates/front-app/src/app.rs#L1-L200)
- [layout.rs:1-200](file://rust/crates/front-app/src/layout.rs#L1-L200)
- [pages.rs:1-200](file://rust/crates/front-app/src/pages.rs#L1-L200)
- [records.rs:1-200](file://rust/crates/front-app/src/records.rs#L1-L200)
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_filters.rs:1-100](file://rust/crates/front-app/src/record_filters.rs#L1-L100)
- [record_order.rs:1-120](file://rust/crates/front-app/src/record_order.rs#L1-L120)
- [view_query.rs:1-120](file://rust/crates/front-app/src/view_query.rs#L1-L120)
- [settings.rs:1-120](file://rust/crates/front-app/src/settings.rs#L1-L120)
- [auth.rs:1-120](file://rust/crates/front-app/src/auth.rs#L1-L120)
- [side_panel.rs:1-120](file://rust/crates/front-app/src/side_panel.rs#L1-L120)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)

**Section sources**
- [main.rs:1-74](file://rust/crates/front-app/src/main.rs#L1-L74)
- [README.md:1-140](file://README.md#L1-L140)

## Core Components
The core application primitives include:

- **Application bootstrap**: Mounts the Leptos application under the `root` element or body and guards against double initialization with an atomic flag.
- **Authentication state**: Holds JWT-like token, workspace identifier, user data, and helper methods for signing out. Persistent values are read from and written to browser local storage.
- **Theme and workspace access**: Provides the active color scheme signal and permissions/configuration context across the workspace.
- **Metadata cache**: Fetches objects, views, view fields, view filters, view sorts, and command menu items once per workspace token and reuses them across pages.
- **Record query client**: Builds a `find_many` GraphQL query from object metadata and arguments such as pagination, filters, ordering, depth, and total count.
- **Session endpoints**: Exposes REST endpoints for account verification and registration, plus GraphQL operations for sign-in and token exchange.

These components are not isolated as separate classes; instead they use Leptos signals, async tasks, shared contexts, and static module functions to form the frontend’s runtime contracts with the backend.

Key responsibilities by file:

| Component | File location | Behavior |
|---|---|---|
| Root mount and Wasm start | `main.rs` | Ensures single mount and calls `wasm_start` for WebAssembly builds. |
| Auth state, theme, storage | `app.rs` | Provides `AuthState`, `WorkspaceAccess`, browser storage wrappers, origin/server URL helpers, and theme detection. |
| Metadata loader and queries | `records.rs` | Loads `objects`, `views`, `viewFields`, `viewFilters`, `viewSorts`, and command menu items; caches per token; deduplicates concurrent loads. |
| Record request construction | `records.rs` | Wraps `find_many_query` with cursor pagination parameters. |
| Index filtering | `record_filters.rs` | Builds predicate trees supporting equality, text matching, comparison, empty checks, and specialized handling for composite fields. |
| Index sorting | `record_order.rs` | Maps sort directions, composite name/address fields, currency/actor/link/email/phone sorts, and relation sorts. |
| Saved view mapping | `view_query.rs` | Converts backend view filter entries into normalized predicates for scalars, arrays, multi-select, full names, emails, links, phones, addresses, currency, actors, and boolean/number types. |
| Record show and edit | `pages.rs` | Loads one record, opens its editor, updates via `update_record`, merges optimistic updates, and supports duplicate discovery. |
| Record index UI | `record_index.rs` | Renders the list, manages selected view, search, filter dialog, create modal, paging, and optional server-sent events. |
| Settings pages | `settings.rs` | Resolves routes, fetches current user, gates sections by permissions/config, renders Experience, Profile, Data Model, and placeholder unavailable sections. |
| Authentication forms | `auth.rs` | Multi-step email/password sign-in, optional sign-up, password reset link, localStorage token persistence, and navigation after sign-in. |
| Command palette | `command_menu.rs` | Builds contextual command items from metadata, objects, availability rules, and global navigation shortcuts. |

**Section sources**
- [main.rs:15-74](file://rust/crates/front-app/src/main.rs#L15-L74)
- [app.rs:1-180](file://rust/crates/front-app/src/app.rs#L1-L180)
- [records.rs:1-200](file://rust/crates/front-app/src/records.rs#L1-L200)
- [record_filters.rs:100-200](file://rust/crates/front-app/src/record_filters.rs#L100-L200)
- [record_order.rs:100-220](file://rust/crates/front-app/src/record_order.rs#L100-L220)
- [view_query.rs:120-260](file://rust/crates/front-app/src/view_query.rs#L120-L260)
- [pages.rs:1-200](file://rust/crates/front-app/src/pages.rs#L1-L200)
- [record_index.rs:1-120](file://rust/crates/front-app/src/record_index.rs#L1-L120)
- [settings.rs:1-120](file://rust/crates/front-app/src/settings.rs#L1-L120)
- [auth.rs:1-120](file://rust/crates/front-app/src/auth.rs#L1-L120)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)

## Architecture Overview
The frontend communicates with the backend through:

1. GraphQL over HTTP for record data, metadata, authentication mutations, and current-user queries.
2. REST endpoints for lightweight checks like account existence and password reset links.
3. Browser local storage for persistent credentials and workspace identifiers.
4. Optional Server-Sent Events and real-time update hooks, primarily in the record index and side panels.

The root flow is:

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Frontend as "Leptos Frontend"
    participant Auth as "Auth Layer"
    participant API as "Backend GraphQL/REST"
    participant Store as "Local Storage"

    Browser->>Frontend: Open /welcome or /objects/people
    Frontend->>Store: Read nudge.token / nudge.workspaceId
    Frontend->>API: Fetch current user + metadata
    API-->>Frontend: {user, permissionFlags, objects, views}
    Frontend->>Auth: Update auth state and permissions
    Frontend->>Frontend: Render WorkspaceLayout or AuthPage
    Browser->>Auth: Submit sign-in credentials
    Auth->>API: Sign-in mutation
    API-->>Auth: Available workspaces with login token
    Auth->>API: Exchange login token for access token
    API-->>Auth: Access token
    Auth->>Store: Persist token and workspace ID
    Auth->>Frontend: Redirect to default workspace route
```

**Diagram sources**
- [auth.rs:250-447](file://rust/crates/front-app/src/auth.rs#L250-L447)
- [app.rs:100-180](file://rust/crates/front-app/src/app.rs#L100-L180)
- [layout.rs:120-238](file://rust/crates/front-app/src/layout.rs#L120-L238)
- [records.rs:1-140](file://rust/crates/front-app/src/records.rs#L1-L140)

The `WorkspaceLayout` guards unauthenticated visitors by navigating them to `/welcome`. When authenticated, it loads the current user into `AuthState.user` and `WorkspaceAccess.permissions`, then loads workspace metadata and renders dynamic navigation links based on active objects.

**Section sources**
- [layout.rs:1-238](file://rust/crates/front-app/src/layout.rs#L1-L238)
- [auth.rs:120-300](file://rust/crates/front-app/src/auth.rs#L120-L300)
- [records.rs:1-140](file://rust/crates/front-app/src/records.rs#L1-L140)

## Detailed Component Analysis

### Records Page for Standard Objects (People, Companies, Deals)
The record index lives in `record_index.rs`. It is the primary CRUD surface for standard and custom objects. The key capabilities are:

- **Listing**: Queries records through the workspace metadata cache and the shared `load_records` function.
- **Creating**: Opens a modal driven by `RecordFieldEditor`, builds a default draft, and submits through `create_record`.
- **Reading**: Shows each row using indexed field metadata; titles come from the object’s label identifier field.
- **Updating**: Uses the inline editor to mutate selected editable fields and sends an update operation.
- **Filtering**: Combines free-text search, saved view filters from the metadata store, and interactive filter rules from `record_filters.rs`.
- **Sorting**: Applies either built-in index sort presets or explicit sorts derived from view definitions in `record_order.rs`.
- **Pagination**: Uses cursor-based pagination through the `after` parameter exposed by `records.rs` helpers, showing a limited window of rows while maintaining scroll performance.

#### Filtering and Sorting Logic
The index builds a combined filter tree:

```mermaid
flowchart TD
    Start["Build index filter"] --> TextSearch["Apply free-text search"]
    TextSearch --> SavedView["Add saved view filters"]
    SavedView --> UserRules["Apply interactive filter rules"]
    UserRules --> Combine{"Multiple parts?"}
    Combine -->|No| Single["Return single filter value"]
    Combine -->|Yes| AndTree["Return 'and' tree"]
    Single --> End["Send to backend"]
    AndTree --> End
```

**Diagram sources**
- [record_index.rs:120-200](file://rust/crates/front-app/src/record_index.rs#L120-L200)
- [record_filters.rs:160-240](file://rust/crates/front-app/src/record_filters.rs#L160-L240)
- [view_query.rs:240-380](file://rust/crates/front-app/src/view_query.rs#L240-L380)

Filter operators are chosen based on field type. Relation filters target foreign IDs, full-name filters may split into first and last names, and special fields like address, emails, links, phones, currency, and actor use subfield normalization. The saved-view layer mirrors this mapping so that saved configurations remain faithful to the backend schema.

Sorting similarly normalizes composite fields:

- Full-name sorts order by first name, then last name.
- Address sorts pick an allowed and enabled address subfield.
- Currency, actor, links, emails, and phones sort through their primary scalar subfields.
- Relation sorts resolve the related object’s label identifier field.

**Section sources**
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_filters.rs:100-300](file://rust/crates/front-app/src/record_filters.rs#L100-L300)
- [record_order.rs:120-300](file://rust/crates/front-app/src/record_order.rs#L120-L300)
- [view_query.rs:120-360](file://rust/crates/front-app/src/view_query.rs#L120-L360)

#### Pagination
The record loader uses a fixed page size for the initial index and passes the cursor forward through the `after` argument. This approach avoids offset pagination pitfalls and pairs well with the backend’s generated GraphQL schema.

```mermaid
flowchart TD
    LoadRecords["Load records"] --> BuildQuery["Build find_many query"]
    BuildQuery --> HasAfter{"Has cursor?"}
    HasAfter -->|No| FirstPage["first=60, no after"]
    HasAfter -->|Yes| NextPage["after=<cursor>"]
    FirstPage --> Execute["Execute GraphQL query"]
    NextPage --> Execute
    Execute --> Response{"Response edges available?"}
    Response -->|Yes| ReturnData["Parse record nodes"]
    Response -->|No| End["End or error state"]
    ReturnData --> MorePages{"More pages?"}
    MorePages -->|Yes| NextPage
    MorePages -->|No| End
```

**Diagram sources**
- [records.rs:120-200](file://rust/crates/front-app/src/records.rs#L120-L200)

**Section sources**
- [records.rs:1-200](file://rust/crates/front-app/src/records.rs#L1-L200)

#### Record Show, Edit, and Duplicates
The record show page (`pages.rs`) performs these operations:

1. Extracts the object’s singular name and record ID from route parameters.
2. Loads workspace metadata using the cached metadata loader.
3. Requests one record through `find_many_query` with a filter on the record ID.
4. Displays read-only fields according to the view metadata.
5. Opens an editable draft when the user clicks Edit or navigates with the `edit=1` query parameter.
6. Loads relation options lazily during edit mode.
7. Submits updates via `update_record`, then merges response changes back into the optimistic draft.
8. Supports duplicate discovery through a dedicated duplicate query when the object defines duplicate criteria.

```mermaid
sequenceDiagram
    participant UI as "RecordShowPage"
    participant Cache as "WorkspaceMetadata"
    participant Backend as "GraphQL Client"

    UI->>Cache: load(token)
    Cache-->>UI: {objects, view_metadata}
    UI->>Backend: find_many(first=1, filter={id})
    Backend-->>UI: One record node
    UI->>UI: Render fields
    UI->>UI: If edit=1 or Edit clicked -> open editor
    UI->>Backend: update_record(id, payload)
    Backend-->>UI: Updated record
    UI->>UI: Merge optimistic update
```

**Diagram sources**
- [pages.rs:1-200](file://rust/crates/front-app/src/pages.rs#L1-L200)
- [records.rs:1-140](file://rust/crates/front-app/src/records.rs#L1-L140)

**Section sources**
- [pages.rs:1-399](file://rust/crates/front-app/src/pages.rs#L1-L399)

### Settings Pages
The Settings page (`settings.rs`) has three primary responsibilities:

1. **Route resolution**: Parses the path segment after `/settings` into a `SettingsSection`. If invalid, it redirects to the first allowed section.
2. **Authorization**: Determines which settings sections are visible using `PermissionContext` and `ClientConfig`.
3. **Content rendering**: Renders Experience, Profile, Data Model, and stub sections like Members, Roles, API Keys, and General until they are implemented.

Available sections explicitly handled include:

| Section | Purpose | Current status |
|---|---|---|
| `Experience` | Theme selection persisted locally | Fully supported. |
| `Profile` | Shows current user identity and email verification flag | Fully supported. |
| `DataModel` | Lists active workspace objects with navigation | Fully supported. |
| `Members` | Not yet implemented | Placeholder shown. |
| `Roles` | Not yet implemented | Placeholder shown. |
| `ApiKeys` | Not yet implemented | placeholder shown. |
| `General` | Not yet implemented | placeholder shown. |

The settings route guard compares the requested section with the resolved section using `navigate`; this prevents users from accessing disabled paths even if manually typed.

```mermaid
flowchart TD
    Enter["Open /settings/rest"] --> Resolve["Parse settings section"]
    Resolve --> Allowed{"Is section allowed by permissions/config?"}
    Allowed -->|No| Redirect["Redirect to first allowed section"]
    Allowed -->|Yes| Render["Render section component"]
    Render --> Experience{"Experience?"}
    Experience -->|Yes| Theme["Theme selector"]
    Experience -->|No| Profile{"Profile?"}
    Profile -->|Yes| UserInfo["Display current user details"]
    Profile -->|No| DataModel{"Data model?"}
    DataModel -->|Yes| Objects["List active workspace objects"]
    DataModel -->|No| Unavailable["Show unavailable message"]
```

**Diagram sources**
- [settings.rs:1-220](file://rust/crates/front-app/src/settings.rs#L1-L220)

**Section sources**
- [settings.rs:1-240](file://rust/crates/front-app/src/settings.rs#L1-L240)

### Authentication Flow
The frontend implements an adaptive authentication experience:

- **Account discovery**: Calls `/auth/check-user` with an email before deciding whether the next step is sign-in or sign-up.
- **Sign-up**: Submits email, password, workspace display name, and locale to `/auth/sign-up`. On success, it stores the access token and workspace identifier.
- **Sign-in**: Uses GraphQL for a `signIn` mutation that returns available workspaces with login tokens. It then exchanges the login token for a long-lived access token and persists it.
- **Password reset**: Sends a reset-link request to `/auth/email-password-reset-link` and shows a toast notice.
- **Session management**: Stores `nudge.token` and `nudge.workspaceId` in local storage. On refresh, `AuthState::new` loads them before starting the application.
- **Two-factor integration**: Two-factor authentication is supported at the backend layer as part of the authentication stack. The frontend participates in the complete workflow by exchanging server-provided login tokens for access tokens, receiving an unavailable-workspace error when the current user cannot log in to the targeted workspace, and displaying user-facing errors.

```mermaid
sequenceDiagram
    participant User as "User"
    participant AuthUI as "AuthPage"
    participant REST as "REST Auth Endpoints"
    participant GraphQL as "GraphQL Auth Mutations"
    participant Storage as "Local Storage"
    participant Router as "Leptos Router"

    User->>AuthUI: Enter email
    AuthUI->>REST: POST /auth/check-user
    REST-->>AuthUI: exists=true/false
    AuthUI->>AuthUI: Switch to sign-in or sign-up flow
    User->>AuthUI: Submit credentials
    alt Sign-up
      AuthUI->>REST: POST /auth/sign-up
      REST-->>AuthUI: accessToken, workspaceId
    else Sign-in
      AuthUI->>GraphQL: signIn mutation
      GraphQL-->>AuthUI: availableWorkspacesForSignIn
      AuthUI->>GraphQL: getAuthTokensFromLoginToken
      GraphQL-->>AuthUI: accessOrWorkspaceAgnosticToken
    end
    AuthUI->>Storage: Save token and workspaceId
    AuthUI->>Router: Navigate to /objects/people
```

**Diagram sources**
- [auth.rs:1-250](file://rust/crates/front-app/src/auth.rs#L1-L250)
- [auth.rs:300-447](file://rust/crates/front-app/src/auth.rs#L300-L447)
- [app.rs:60-120](file://rust/crates/front-app/src/app.rs#L60-L120)

**Section sources**
- [auth.rs:1-447](file://rust/crates/front-app/src/auth.rs#L1-L447)
- [app.rs:40-140](file://rust/crates/front-app/src/app.rs#L40-L140)
- [README.md:80-120](file://README.md#L80-L120)

### Side Panel Navigation and Record Side Panel
The workspace layout includes a left navigation drawer and a right-side record detail panel:

- **Left drawer**: Shows “Getting started”, the workspace label, dynamic object links sorted by plural label, automation and agent links, Settings, and a Create action that opens the command palette.
- **Right side panel**: Manages history of opened records, tab-style navigation between record panes, keyboard focus trapping, body overflow control, and aria attributes to isolate focus when open.

The record index triggers the panel by opening record details alongside the main table. The panel can show a different record than the currently displayed page, acting as a multi-record inspection space.

```mermaid
graph LR
    Drawer["Navigation drawer"] --> Objects["Dynamic object links"]
    Drawer --> Workflows["Automation links"]
    Drawer --> Settings["Settings link"]
    Drawer --> CreateNew["Create command"]
    Panel["Record side panel"] --> History["History of records"]
    Panel --> Tabs["Per-record tabs"]
    Panel --> Keyboard["Focus trap and esc/close"]
```

**Diagram sources**
- [layout.rs:120-238](file://rust/crates/front-app/src/layout.rs#L120-L238)
- [side_panel.rs:1-200](file://rust/crates/front-app/src/side_panel.rs#L1-L200)

**Section sources**
- [layout.rs:1-238](file://rust/crates/front-app/src/layout.rs#L1-L238)
- [side_panel.rs:1-200](file://rust/crates/front-app/src/side_panel.rs#L1-L200)

### Command Palette and Global Search
The command palette centralizes navigation and actions. It builds three major item categories:

1. **Metadata commands**: Dynamic actions from `commandMenuItems`, filtered by conditional availability, pinned priority, and hotkeys. These include direct navigation, record creation, predefined routes, and engine-provided intents.
2. **Object navigation**: All active non-system non-remote objects.
3. **Creation shortcuts**: Creatable objects exposed in `isUICreatable`.
4. **Workspace shortcuts**: Hardcoded links to workflows, AI chat, and settings.

Global search integrates with the search service to return searchable records. The palette tracks current page context and computes availability data including permissions, feature flags, selected record IDs, page type, and whether the current screen is inside the record side panel.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Layout as "WorkspaceLayout"
    participant Palette as "CommandMenu"
    participant Metadata as "WorkspaceMetadata"
    participant Search as "Search Service"

    User->>Layout: Click search icon or press shortcut
    Layout->>Palette: Set command menu open
    Palette->>Metadata: load(command menu items)
    Metadata-->>Palette: {pinned, availability, payloads}
    User->>Palette: Type query
    Palette->>Palette: Filter metadata + objects + workspace items
    alt Record search
      Palette->>Search: load_search_records(query)
      Search-->>Palette: Ranked records
    end
    Palette-->>User: Navigate or execute command
```

**Diagram sources**
- [layout.rs:120-180](file://rust/crates/front-app/src/layout.rs#L120-L180)
- [command_menu.rs:1-200](file://rust/crates/front-app/src/command_menu.rs#L1-L200)
- [command_menu.rs:200-400](file://rust/crates/front-app/src/command_menu.rs#L200-L400)

**Section sources**
- [layout.rs:120-200](file://rust/crates/front-app/src/layout.rs#L120-L200)
- [command_menu.rs:1-400](file://rust/crates/front-app/src/command_menu.rs#L1-L400)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)

### Example: Adding a New Page
To add a new authenticated workspace page:

1. Decide the route pattern. Existing examples include:
   - Object index: `/objects/{plural}`
   - Record detail/edit: `/object/{singular}/{id}`
   - Settings: `/settings/{section}`
   - Standalone workspace links such as workflows or settings used by the command palette.

2. Create a new Leptos component that reads shared contexts:
   - `AuthState` for token, workspace ID, and user.
   - `WorkspaceAccess` for permissions and client configuration.
   - `WorkspaceMetadata` for loaded objects and views.

3. Load data only after checking that the token exists. Use `leptos::task::spawn_local` for asynchronous operations, and guard against race conditions with generation counters similar to the existing components.

4. Route the page either:
   - From a static drawer item in `layout.rs`.
   - From the command palette’s hardcoded or metadata-driven items in `command_menu.rs`.
   - From an object-based route if it represents data for a standard or custom object.

5. Protect the page with either:
   - A pre-route check in the layout component.
   - A section-access rule similar to Settings.
   - Permissions evaluated from `PermissionContext`.

There is no centralized router declaration visible in the analyzed files, but navigation is consistently performed through the Leptos router via `use_navigate` and relative routes.

```mermaid
flowchart TD
    Decide["Decide route and visibility"] --> Component["Create page component"]
    Component --> Contexts["Read auth, access, metadata contexts"]
    Contexts --> Guard{"Authenticated and authorized?"}
    Guard -->|No| Redirect["Navigate to welcome or first allowed page"]
    Guard -->|Yes| Data["Fetch data with token"]
    Data --> Render["Render page"]
    Render --> Integrate["Link from drawer, settings, or command palette"]
```

[No sources needed since this diagram shows conceptual integration steps rather than code structure]

### Example: Implementing a Business Workflow
Business workflows typically involve:

- Selecting records through the index.
- Building filter rules that constrain data.
- Performing mutations through the shared record helpers.
- Updating local state optimistically.
- Reflecting result state in the UI.

A safe example is duplicating the record-edit pattern:

1. Load workspace metadata.
2. Find the target object.
3. Construct a GraphQL document using the query builder.
4. Execute the request with bearer token and endpoint options.
5. Validate and merge the response into UI state.
6. Surface errors through a dedicated error signal.

Because mutations must align with backend expectations, prefer existing patterns from `pages.rs` and `records.rs` rather than building raw payloads from scratch.

```mermaid
flowchart TD
    Start["Start workflow"] --> Prepare["Prepare object and metadata"]
    Prepare --> Query["Construct GraphQL document"]
    Query --> Execute["Execute with token and endpoint"]
    Execute --> Success{"Success?"}
    Success -->|Yes| Merge["Merge optimistic UI update"]
    Success -->|No| HandleError["Handle error state"]
    Merge --> Complete["Complete and notify user"]
    HandleError --> Complete
```

[No sources needed since this diagram shows conceptual workflow steps]

### Integrating with Backend APIs
The frontend integrates with both REST and GraphQL:

| API surface | Usage | File evidence |
|---|---|---|
| REST: `/auth/check-user` | Detect whether an email is already registered. | `auth.rs` |
| REST: `/auth/sign-up` | Register a new account with email, password, workspace display name, and locale. | `auth.rs` |
| REST: `/auth/email-password-reset-link` | Send a password reset email link. | `auth.rs` |
| GraphQL: `signIn` | Authenticate and retrieve available workspaces with login tokens. | `auth.rs` |
| GraphQL: `getAuthTokensFromLoginToken` | Exchange a login token for an access token using the current browser origin. | `auth.rs` |
| GraphQL: `currentUser` | Get current user and permission flags. Used by settings and layout. | `auth.rs`, `settings.rs` |
| GraphQL metadata endpoints | Load objects, views, view fields, view filters, view sorts, and command menu items. | `records.rs` |
| GraphQL core endpoint | Execute record queries, duplicates queries, and other object-specific requests. | `pages.rs`, `records.rs` |

When adding a new backend integration:

- For small payloads, consider REST with `post_json` and explicit JSON parsing/validation.
- For structured, strongly typed queries, reuse the query builder and `BrowserGraphQLClient`.
- Always attach bearer tokens through `RequestOptions` when working with protected endpoints.
- Prefer using endpoints defined in `front_core::client::Endpoint` and the server URL helper so frontend requests share the same base origin or configured server URL.

**Section sources**
- [auth.rs:250-447](file://rust/crates/front-app/src/auth.rs#L250-L447)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [pages.rs:60-160](file://rust/crates/front-app/src/pages.rs#L60-L160)

## Dependency Analysis
The most important internal dependencies are:

- `main.rs` → all frontend modules.
- `app.rs` → storage helpers, auth state, theme context, and serves as the provider of global contexts.
- `layout.rs` → depends on `auth`, `records`, `command_menu`, `side_panel`, and `head`.
- `pages.rs` → depends on `records`, `record_views`, `record_field_editor`, `side_panel`, and `head`.
- `record_index.rs` → depends on `records`, `record_filters`, `record_order`, `view_query`, `record_field_editor`, `record_views`, and SSE utilities.
- `settings.rs` → depends on access context, GraphQL client, client config, record metadata, and routing utilities.
- `auth.rs` → depends on GraphQL client, UI toast components, icons, and app-level storage helpers.
- `side_panel.rs` → depends on browser APIs, record metadata, GraphQL client, and routing hooks.
- `command_menu.rs` → depends on metadata store, access context, search library, conditional availability evaluator, and Leptos routing.

```mermaid
graph LR
    App["app.rs"] --> Layout["layout.rs"]
    App --> Pages["pages.rs"]
    App --> Settings["settings.rs"]
    Layout --> Command["command_menu.rs"]
    Layout --> Panel["side_panel.rs"]
    Pages --> RecordsLib["records.rs"]
    Layout --> Head["head.rs"]
    RecordIndex["record_index.rs"] --> RecordsLib
    RecordIndex --> Filters["record_filters.rs"]
    RecordIndex --> Orders["record_order.rs"]
    RecordIndex --> ViewQ["view_query.rs"]
    Settings --> RecordsLib
    Auth["auth.rs"] --> App
    Command --> RecordsLib
```

**Diagram sources**
- [app.rs:1-120](file://rust/crates/front-app/src/app.rs#L1-L120)
- [layout.rs:1-120](file://rust/crates/front-app/src/layout.rs#L1-L120)
- [pages.rs:1-120](file://rust/crates/front-app/src/pages.rs#L1-L120)
- [settings.rs:1-120](file://rust/crates/front-app/src/settings.rs#L1-L120)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [record_index.rs:1-120](file://rust/crates/front-app/src/record_index.rs#L1-L120)
- [auth.rs:1-120](file://rust/crates/front-app/src/auth.rs#L1-L120)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)

**Section sources**
- [layout.rs:1-120](file://rust/crates/front-app/src/layout.rs#L1-L120)
- [pages.rs:1-120](file://rust/crates/front-app/src/pages.rs#L1-L120)
- [record_index.rs:1-120](file://rust/crates/front-app/src/record_index.rs#L1-L120)
- [settings.rs:1-120](file://rust/crates/front-app/src/settings.rs#L1-L120)
- [auth.rs:1-120](file://rust/crates/front-app/src/auth.rs#L1-L120)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)

## Performance Considerations
The frontend emphasizes responsive UI behavior without heavy bundling overhead. Key characteristics include:

- **Lazy and scoped async operations**: Data loading occurs within Leptos effects and task spawn functions, avoiding blocking render cycles.
- **Metadata caching**: Workspace metadata is cached per token and invalidated when credentials change or when explicitly refreshed.
- **Optimistic updates**: Edit pages set a saving state, suppress unrelated state changes with generation counters, and merge updated record data back into the current view.
- **Efficient list rendering**: The index uses constants such as row height and slot counts and exposes overscan parameters for virtualization-friendly scrolling.
- **Conditional rendering**: Large structures like duplicate searches, relation option loads, and sidebar panels are initialized only when needed.
- **Minimal storage keys**: The UI persists only necessary values like token, workspace ID, server URL, and theme.

Recommendations for extension points:

- Reuse `WorkspaceMetadata` to avoid repeated metadata fetches when launching many related pages.
- Use generation counters when composing multiple async requests that might race, as seen in the record show and duplicate lookup implementations.
- Avoid loading relation options until edit mode starts.
- Keep saved filters and orders stable so query rebuilds are predictable.
- Prefer the shared record loaders rather than constructing GraphQL strings manually.

[No sources needed since this section provides general guidance grounded in existing implementation patterns]

## Troubleshooting Guide

### Login Fails with “Unable to sign in to this workspace”
**Cause**: The sign-in mutation returned a workspace ID or login token, but the subsequent token exchange did not produce a valid access token.  
**What to check**:
- Whether the server returns a valid `accessOrWorkspaceAgnosticToken`.
- Whether the current browser origin is being included correctly.
- Whether the logged-in user has access to the selected workspace.

**Relevant source**:  
[auth.rs:300-420](file://rust/crates/front-app/src/auth.rs#L300-L420)

### Password Reset Notice Does Not Appear
**Cause**: Either the email request failed or the frontend cleared/not showed the notice.  
**What to check**:
- Whether the email input was trimmed and non-empty.
- Whether the toast viewport rendered the notice.
- Whether the reset endpoint returned success without throwing.

**Relevant source**:  
[auth.rs:150-250](file://rust/crates/front-app/src/auth.rs#L150-L250)

### Settings Page Redirects Unexpectedly
**Cause**: The requested settings section is blocked by permissions or configuration, so the page resolves to another allowed section.  
**What to check**:
- Whether the path matches a known `SettingsSection`.
- Whether the current permissions allow that section.
- Whether `ClientConfig` grants access.

**Relevant source**:  
[settings.rs:60-160](file://rust/crates/front-app/src/settings.rs#L60-L160)

### Duplicate Records Do Not Show Results
**Cause**: The object does not define duplicate criteria, the duplicate query returned no edges, or the UI state was reset by a newer generation counter.  
**What to check**:
- Whether the current object has duplicate criteria.
- Whether the duplicate query was executed asynchronously.
- Whether a newer load invalidated the previous attempt.

**Relevant source**:  
[pages.rs:200-360](file://rust/crates/front-app/src/pages.rs#L200-L360)

### Side Panel Is Not Accessible by Keyboard
**Cause**: Focus trapping depends on computed focusable elements and DOM interaction markers.  
**What to check**:
- Whether the panel DOM contains focusable controls.
- Whether other elements were marked inert during panel display.
- Whether body scroll behavior was locked when expected.

**Relevant source**:  
[side_panel.rs:60-200](file://rust/crates/front-app/src/side_panel.rs#L60-L200)

### Command Palette Items Are Missing
**Cause**: Conditional availability evaluation, metadata loading, or path-based context did not include the expected item.  
**What to check**:
- Whether metadata command items were loaded.
- Whether conditional expressions evaluate to true in the current context.
- Whether the current page type and object metadata match what the item requires.

**Relevant source**:  
[command_menu.rs:120-260](file://rust/crates/front-app/src/command_menu.rs#L120-L260)

**Section sources**
- [auth.rs:150-420](file://rust/crates/front-app/src/auth.rs#L150-L420)
- [settings.rs:60-160](file://rust/crates/front-app/src/settings.rs#L60-L160)
- [pages.rs:200-360](file://rust/crates/front-app/src/pages.rs#L200-L360)
- [side_panel.rs:60-200](file://rust/crates/front-app/src/side_panel.rs#L60-L200)
- [command_menu.rs:120-260](file://rust/crates/front-app/src/command_menu.rs#L120-L260)

## Conclusion
The Nudge frontend is a cohesive workspace application built around a small set of shared contracts: authenticated state, workspace metadata, GraphQL-based records, and reusable view logic. Records for People, Companies, Deals, and additional standard objects are managed through a unified index and detail interface. Settings provide workspace-level and user-level configuration, and the command palette consolidates navigation, creation, and workspace actions.

For extending the application:

- Add pages through Leptos components and navigate consistently.
- Use `WorkspaceMetadata` for dynamic objects and saved views.
- Express filters and sorts through the existing field-type-aware builders.
- Follow the authentication sequence: check user, sign-in/sign-up, exchange token, persist credential, then navigate to the workspace.
- Keep complex mutations optimistic and defensive against racing async requests.
- Restrict sensitive settings behind permission and configuration checks.
- Rely on the command palette as the primary cross-page launchpad for both built-in and custom workspace actions.