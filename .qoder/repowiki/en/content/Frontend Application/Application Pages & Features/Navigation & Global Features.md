# Navigation & Global Features

<cite>
**Referenced Files in This Document**
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [side_panel.rs](file://rust/crates/front-app/src/side_panel.rs)
- [command_menu.rs](file://rust/crates/front-app/src/command_menu.rs)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [head.rs](file://rust/crates/front-app/src/head.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [search.rs](file://rust/crates/front-core/src/search.rs)
- [access_context.rs](file://rust/crates/front-core/src/access_context.rs)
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
This document describes the navigation and global user interface features in the Nudge front-end application. It explains:
- The workspace-side panel used for navigation across CRM objects.
- How navigation items are generated from available objects and configuration.
- The command palette implementation, including dynamic menu generation, keyboard shortcuts, context-sensitive commands, and record search results.
- Global search capabilities over records with server-driven ranking and result limits.
- The layout system that composes the workspace shell, responsive navigation drawer, split side panels, modal dialogs, and browser title/favicon handling.
- Practical guidance for registering new navigation items, defining keyboard actions, and optimizing search-related UI behavior for large datasets.

## Project Structure
The relevant front-end code lives under `rust/crates/front-app/src`. The top-level Leptos app mounts in `main.rs`, wires shared state and routing in `app.rs`, renders the workspace shell in `layout.rs`, manages the command palette in `command_menu.rs`, handles detail panes and navigation history in `side_panel.rs`, controls document metadata in `head.rs`, loads data models and queries through `records.rs`, performs server-backed search requests through `front-core/search.rs`, and implements permission-aware contexts in `front-core/access_context.rs`. Record index pages provide additional examples of how views, filters, and lists integrate with this system.

```mermaid
graph TB
    Main["Application Entry<br/>main.rs"] --> AppShell["App Bootstrapping<br/>app.rs"]
    AppShell --> Layout["Workspace Shell & Navigation<br/>layout.rs"]
    Layout --> CommandPalette["Command Palette<br/>command_menu.rs"]
    Layout --> SidePanel["Side Panel & History<br/>side_panel.rs"]
    Layout --> RecordsList["Record Index Pages<br/>record_index.rs"]
    RecordsList --> MetadataLoader["Metadata Cache & Queries<br/>records.rs"]
    CommandPalette --> ServerSearch["Global Search Client<br/>front-core/search.rs"]
    CommandPalette --> Permissions["Permission Context<br/>front-core/access_context.rs"]
    Layout --> PageHead["Page Title & Favicon<br/>head.rs"]
```

**Diagram sources**
- [main.rs:1-74](file://rust/crates/front-app/src/main.rs#L1-L74)
- [app.rs:1-120](file://rust/crates/front-app/src/app.rs#L1-L120)
- [layout.rs:1-120](file://rust/crates/front-app/src/layout.rs#L1-L120)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)
- [side_panel.rs:1-120](file://rust/crates/front-app/src/side_panel.rs#L1-L120)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [search.rs:1-60](file://rust/crates/front-core/src/search.rs#L1-L60)
- [head.rs:1-60](file://rust/crates/front-app/src/head.rs#L1-L60)

**Section sources**
- [main.rs:1-74](file://rust/crates/front-app/src/main.rs#L1-L74)
- [README.md:1-100](file://README.md#L1-L100)

## Core Components
The primary navigation and global interaction components are:
- Workspace navigation drawer built around active, non-system objects.
- Command palette driven by server-provided command items and contextual evaluation.
- Global search invoked from the header and the command palette, using a cursor-based result set with a fixed upper bound.
- Routed record side panel that can navigate through related records with back/forward history.
- Shared metadata cache that supplies object definitions, views, and command-menu entries.
- Page head component for updating document titles and workspace favicon dynamically.

These pieces share common Leptos signals, router hooks, and background asynchronous tasks. Navigation, search, and settings updates often trigger re-renders or signal updates rather than full page reloads.

**Section sources**
- [layout.rs:1-120](file://rust/crates/front-app/src/layout.rs#L1-L120)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)
- [side_panel.rs:1-120](file://rust/crates/front-app/src/side_panel.rs#L1-L120)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [head.rs:1-80](file://rust/crates/front-app/src/head.rs#L1-L80)

## Architecture Overview
At runtime:
1. `main.rs` mounts the root Leptos component.
2. `app.rs` provides authentication state, theme state, workspace access, permission context, and metadata cache.
3. `layout.rs` constructs the workspace shell: logo, workspace switcher, global-search button, user menu, and a navigation drawer populated from loaded objects.
4. `command_menu.rs` exposes the command palette overlay, builds menu sections, evaluates server-defined commands, searches records when required, and dispatches navigation or actions.
5. `side_panel.rs` hosts either an independent record details dialog or the routed record side panel with resize support, focus trapping, escape handling, and panel history.
6. `records.rs` caches per-workspace object and view metadata, runs command-menu item queries, and generates GraphQL queries for record lists.
7. `front-core/search.rs` converts a search argument into a GraphQL query and deserializes the paginated result.
8. `front-core/access_context.rs` encodes server permission flags and determines which command menu items apply to the current page context.
9. `head.rs` synchronizes the browser title stack and workspace favicon with the current route and workspace branding.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Layout as "WorkspaceLayout"
    participant Command as "CommandMenu"
    participant Meta as "WorkspaceMetadata"
    participant Search as "SearchClient"
    participant Router as "Router"

    User->>Layout: Open command palette
    Layout->>Command: Set open state
    Command->>Meta: Get available objects
    Command->>Command: Build command sections
    Command->>Search: Execute record search if applicable
    Search-->>Command: Ranked record results
    Command->>Router: Navigate or perform action
    Command->>Layout: Close or keep open based on behavior
```

**Diagram sources**
- [layout.rs:120-220](file://rust/crates/front-app/src/layout.rs#L120-L220)
- [command_menu.rs:300-500](file://rust/crates/front-app/src/command_menu.rs#L300-L500)
- [records.rs:120-200](file://rust/crates/front-app/src/records.rs#L120-L200)
- [search.rs:40-80](file://rust/crates/front-core/src/search.rs#L40-L80)

**Section sources**
- [main.rs:30-74](file://rust/crates/front-app/src/main.rs#L30-L74)
- [app.rs:120-220](file://rust/crates/front-app/src/app.rs#L120-L220)

## Detailed Component Analysis

### Workspace Navigation Drawer
The navigation drawer renders:
- A “Getting started” entry.
- A “Workspace” section listing each object returned from workspace metadata.
- Fixed automation-related links for workflows, agents, and settings.
- A bottom “Create new” action that opens the command palette.

Visibility is computed from loaded object metadata:
- Only active objects are included.
- System objects are hidden.
- Remote-only objects are not shown directly.
- The final list is sorted alphabetically by plural label.

Icons are derived from the object icon field or fallback object icon generators. The drawer does not implement object-level permissions itself; instead, it follows visibility rules embedded in the object metadata.

```mermaid
flowchart TD
    Start([Workspace Loaded]) --> LoadMetadata["Load object metadata"]
    LoadMetadata --> FilterObjects{"Active,<br/>non-system,<br/>non-remote?"}
    FilterObjects -->|No| SkipObject["Exclude from navigation"]
    FilterObjects -->|Yes| SortObjects["Sort by plural label"]
    SortObjects --> RenderDrawer["Render navigation items"]
    SkipObject --> End([Drawer Ready])
    RenderDrawer --> End
```

**Diagram sources**
- [layout.rs:1-120](file://rust/crates/front-app/src/layout.rs#L1-L120)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)

#### Example: Registering New Navigation Items
In the current architecture, adding a navigable object involves:
1. Creating or activating the corresponding object through the data model.
2. Ensuring the object appears in workspace metadata.
3. Confirming it is active, not remote-only, and not marked as a system-only object.
4. Verifying the plural name and icon resolve correctly in the generated drawer.

If you need a custom top-level link beyond automatic object rows, add it directly to the navigation drawer in the workspace layout next to the existing automation entries.

**Section sources**
- [layout.rs:10-120](file://rust/crates/front-app/src/layout.rs#L10-L120)
- [layout.rs:200-238](file://rust/crates/front-app/src/layout.rs#L200-L238)
- [records.rs:1-60](file://rust/crates/front-app/src/records.rs#L1-L60)

### Command Palette and Menus
The command palette is the global action center. Its responsibilities include:
- Rendering sections for pinned commands, general commands, creation entries, navigable objects, and workspace tools.
- Filtering items by user input across title, subtitle, href, and hotkeys.
- Deriving routes from server-provided command item payloads.
- Including “New <object>” entries for creatable objects.
- Providing context-sensitive availability based on page type, current object, selected records, permission flags, and conditional expressions.
- Searching for matching records and displaying them alongside static and dynamic commands.
- Handling keyboard interactions, including opening via shortcut, filtering input, and dismissing with Escape.

#### Context Evaluation
Context includes:
- Page type: index, record, standalone, or settings.
- Current object identifier and core object name.
- Selected record identifiers when multiple records are involved.
- Whether the current operation is running inside the side panel.
- Feature flags obtained from client configuration.
- Permission flag map provided by the active workspace access context.

Conditional availability expressions are evaluated against this context before a command item is included in the filtered list.

```mermaid
sequenceDiagram
    participant Header as "Header Search Button"
    participant Command as "CommandMenu"
    participant Metadata as "WorkspaceMetadata"
    participant Access as "PermissionContext"
    participant Search as "SearchClient"
    participant Router as "Router"

    Header->>Command: Open
    Command->>Metadata: Fetch command items and objects
    Command->>Access: Read permission flags
    Command->>Command: Evaluate conditional availability
    Command->>Search: Query records when text matches search scope
    Search-->>Command: Ranked search results
    Command-->>Header: Display filtered menu items
    Header->>Router: Navigate when selecting an item
```

**Diagram sources**
- [layout.rs:120-220](file://rust/crates/front-app/src/layout.rs#L120-L220)
- [command_menu.rs:120-300](file://rust/crates/front-app/src/command_menu.rs#L120-L300)
- [records.rs:120-200](file://rust/crates/front-app/src/records.rs#L120-L200)
- [access_context.rs:1-120](file://rust/crates/front-core/src/access_context.rs#L1-L120)
- [search.rs:40-80](file://rust/crates/front-core/src/search.rs#L40-L80)

#### Keyboard Shortcuts
The header exposes a global-search control showing a keyboard hint. The command palette is intended as the primary keyboard-driven surface. Escape closes modals and side panels unless another overlay is taking precedence, keeping focus management predictable. The current implementation attaches window key listeners in specific overlays to prevent default behavior and close panels appropriately.

For future expansion:
- Register command shortcuts at registration time rather than scattered conditionals.
- Normalize modifier keys (Cmd/Ctrl) consistently before matching.
- Avoid conflicting shortcuts between overlay systems.

**Section sources**
- [layout.rs:120-220](file://rust/crates/front-app/src/layout.rs#L120-L220)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)
- [command_menu.rs:300-500](file://rust/crates/front-app/src/command_menu.rs#L300-L500)
- [side_panel.rs:120-260](file://rust/crates/front-app/src/side_panel.rs#L120-L260)

#### Command Item Registration Pattern
Commands come from a dedicated metadata query and are represented as strongly typed entries with fields such as identifier, labels, icon, pinning, payload, positioning, availability filters, hotkeys, activation behavior, workflow binding, navigation target, page layout association, and conditional expression. The command menu then maps engine-specific component keys like navigation and standard object routes onto actual URLs.

To extend this system:
1. Add or activate a command item definition in the workspace metadata layer.
2. Use `engineComponentKey` to select the renderer and mapping strategy.
3. Supply conditional availability and object-targeting constraints.
4. Bind one or more hotkeys where appropriate.
5. Ensure the route resolver recognizes the new command family.

**Section sources**
- [records.rs:140-200](file://rust/crates/front-app/src/records.rs#L140-L200)
- [command_menu.rs:200-399](file://rust/crates/front-app/src/command_menu.rs#L200-L399)
- [metadata_store.rs:1-80](file://rust/crates/front-core/src/metadata_store.rs#L1-L80)

### Global Search Across Records
Global search is implemented as a server-backed operation:
- Search arguments are converted into a query.
- Results are deserialized into search records containing object identity, label, image URL, and ranking scores.
- The maximum number of search results returned by the search loader is defined centrally.
- The command palette integrates these records into its own item list after de-duplication and filtering.

```mermaid
flowchart TD
    Input["Search Query"] --> BuildQuery["Build Search Query"]
    BuildQuery --> Request["Execute GraphQL Search"]
    Request --> Parse["Deserialize Connection"]
    Parse --> Limit["Apply Result Limit"]
    Limit --> Integrate["Integrate Into Command Menu or View"]
```

**Diagram sources**
- [search.rs:1-80](file://rust/crates/front-core/src/search.rs#L1-L80)
- [command_menu.rs:500-700](file://rust/crates/front-app/src/command_menu.rs#L500-L700)

#### Optimizing Search Performance for Large Datasets
Current design characteristics:
- Server-side ranked search.
- Cursor pagination and a documented maximum result size.
- Client-side filtering of already fetched command items and search results.
- Asynchronous network calls behind Leptos signals.

Recommended optimizations:
- Debounce user input before issuing search requests, particularly during fast typing.
- Reuse previously fetched metadata and cached objects; avoid rebuilding all command sections on every keystroke.
- Defer loading distant result pages until the user explicitly asks for more.
- Cancel in-flight searches when the component is dismounted or the query changes.
- Keep UI filtering lightweight by pre-computed lowercase tokens and avoiding nested allocations for large menus.
- Prefer server-side filtering and sorting where possible so clients only render visible items.
- Reduce duplicate work by caching normalized command IDs and href/title combinations.

**Section sources**
- [search.rs:40-100](file://rust/crates/front-core/src/search.rs#L40-L100)
- [command_menu.rs:500-700](file://rust/crates/front-app/src/command_menu.rs#L500-L700)

### Side Panel Navigation for Records
The side panel supports two main patterns:
- A simple record details dialog with close-on-click-outside, Escape handling, focus movement on open, and a readable display of fields using the current object’s view metadata.
- A routed record side panel with:
  - Resizeable width constrained by minimum, maximum, and viewport margins.
  - Background inerting and accessibility attributes while open.
  - Tab focus trapping within the panel.
  - Browser-history-like back/forward navigation among opened record entries.
  - Opening, closing, and switching tied to URL parameters for plural object and record id.

Navigation history stores parsed panel entries and supports restoring previous positions, truncating forward history on new navigation, and limiting backward navigation at the first entry.

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open : "Navigate to /objects/{plural}/{id}"
    Open --> Loading : "Load record"
    Loading --> Open : "Record ready"
    Loading --> Error : "Failure"
    Open --> Back : "Back"
    Open --> Forward : "Forward"
    Back --> Open
    Forward --> Open
    Open --> Closed : "Close, click backdrop, or Escape"
```

**Diagram sources**
- [side_panel.rs:200-400](file://rust/crates/front-app/src/side_panel.rs#L200-L400)
- [side_panel.rs:400-600](file://rust/crates/front-app/src/side_panel.rs#L400-L600)

**Section sources**
- [side_panel.rs:1-200](file://rust/crates/front-app/src/side_panel.rs#L1-L200)
- [side_panel.rs:200-400](file://rust/crates/front-app/src/side_panel.rs#L200-L400)

### Layout System: Responsive Shell, Split Panels, and Modals
The workspace layout composes:
- An application header containing branding, a global search button, notifications, theme toggle, and user avatar/sign-out.
- A left navigation drawer populated from workspace metadata.
- A main content area rendered via a route outlet.
- The routed record side panel attached as part of the workspace shell.
- An unauthenticated loading placeholder before redirecting to welcome.

Responsive considerations:
- Side panel width is clamped using configured minimum and maximum values and adapted against viewport width.
- Overlay behaviors use scroll locking and modal background helpers supplied by the UI layer.
- Focus traps ensure keyboard users remain aware of modal vs panel focus boundaries.
- Body overflow and inert attributes manage screen-space when panels are active.

Modal dialogs and popovers rely on shared overlay support. When multiple overlays exist, the overlay system tracks order, z-index, and whether it is the topmost modal.

**Section sources**
- [layout.rs:1-220](file://rust/crates/front-app/src/layout.rs#L1-L220)
- [side_panel.rs:1-120](file://rust/crates/front-app/src/side_panel.rs#L1-L120)
- [side_panel.rs:399-768](file://rust/crates/front-app/src/side_panel.rs#L399-L768)
- [command_menu.rs:1-60](file://rust/crates/front-app/src/command_menu.rs#L1-L60)

### Dynamic Menu Generation Based on Permissions
Dynamic menu generation combines several inputs:
- Active, creatable, and navigable objects from metadata.
- Command menu items retrieved from the metadata endpoint.
- The current page context derived from the current route path.
- The workspace permission context derived from the authenticated user.
- Conditional availability expressions evaluated in the command evaluation context.
- Pinned ordering and position fields in command definitions.
- Hotkey bindings, icons, labels, sublabels, and destination paths.

Permissions are modeled as a set of flags. Settings sections and feature-gated functionality check both flags and optional client configuration feature flags. Commands may target specific object metadata or core object names.

**Section sources**
- [command_menu.rs:120-300](file://rust/crates/front-app/src/command_menu.rs#L120-L300)
- [access_context.rs:1-200](file://rust/crates/front-core/src/access_context.rs#L1-L200)
- [records.rs:120-200](file://rust/crates/front-app/src/records.rs#L120-L200)

### Page Head and Document Metadata
The page head system maintains:
- A route-based default title.
- A stack of child titles contributed by components.
- A workspace favicon link updated asynchronously when not on the gallery page.

Title resolution falls back to the route title when no scoped title overrides exist. The favicon URL derives from the workspace logo stored through public workspace data and falls back to a default value.

**Section sources**
- [head.rs:1-187](file://rust/crates/front-app/src/head.rs#L1-L187)

## Dependency Analysis
The following diagram shows module dependencies relevant to navigation and global features.

```mermaid
graph LR
    App_rs["app.rs"] --> Layout_rs["layout.rs"]
    App_rs --> SidePanel_rs["side_panel.rs"]
    App_rs --> CommandMenu_rs["command_menu.rs"]
    Layout_rs --> SidePanel_rs
    Layout_rs --> Records_rs["records.rs"]
    CommandMenu_rs --> Records_rs
    CommandMenu_rs --> Search_rs["front-core/search.rs"]
    CommandMenu_rs --> Access_rs["front-core/access_context.rs"]
    SidePanel_rs --> Records_rs
    Records_rs --> Access_rs
```

**Diagram sources**
- [app.rs:1-120](file://rust/crates/front-app/src/app.rs#L1-L120)
- [layout.rs:1-120](file://rust/crates/front-app/src/layout.rs#L1-L120)
- [side_panel.rs:1-120](file://rust/crates/front-app/src/side_panel.rs#L1-L120)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [search.rs:1-40](file://rust/crates/front-core/src/search.rs#L1-L40)
- [access_context.rs:1-60](file://rust/crates/front-core/src/access_context.rs#L1-L60)

**Section sources**
- [records.rs:1-200](file://rust/crates/front-app/src/records.rs#L1-L200)
- [command_menu.rs:1-120](file://rust/crates/front-app/src/command_menu.rs#L1-L120)

## Performance Considerations
- Metadata caching: Object, view, and command-menu metadata should be loaded once per workspace token where possible and invalidated only when needed.
- Lazy initialization: Heavy sections of the command palette and side panel should compute only when the panel is open.
- Network coalescing: Multiple consumers requesting the same metadata should share a single in-flight load and wait on completion.
- Debounced search: Long-running or frequent search queries benefit from debounce and cancellation strategies.
- Efficient rendering: Avoid unnecessary `For` re-renders by preserving stable keys and memoizing heavy derivations.
- Accessibility: Modal background handling, focus trapping, and Escape handling must remain performant even when many DOM nodes are present.
- Result limits: Respect the documented maximum search result limit and avoid paging through large result sets on the client.

[No sources needed since this section provides general guidance grounded in previously analyzed modules]

## Troubleshooting Guide
Common issues and their likely locations:
- Side panel does not trap focus:
  - Check focus-trap logic and selectors for enabled interactive elements.
  - Verify that `inert` attributes do not unintentionally block navigation.
- Escape does not close a modal:
  - Ensure Escape handling is not blocked by another overlay.
  - Confirm that key event listeners are attached to the correct element or window.
- Command palette missing expected entries:
  - Inspect conditional availability expressions and current page context.
  - Verify command items were successfully loaded from metadata.
  - Confirm hotkeys and labels match the user query.
- Navigation drawer missing objects:
  - Confirm objects are active, not system-only, and not remote-only.
  - Verify metadata loading succeeded for the current token.
- Page title or favicon does not update:
  - Review the title stack and favicon effect.
  - Confirm workspace logo fetch succeeds for the current origin.

**Section sources**
- [side_panel.rs:1-120](file://rust/crates/front-app/src/side_panel.rs#L1-L120)
- [side_panel.rs:120-260](file://rust/crates/front-app/src/side_panel.rs#L120-L260)
- [command_menu.rs:120-300](file://rust/crates/front-app/src/command_menu.rs#L120-L300)
- [layout.rs:1-120](file://rust/crates/front-app/src/layout.rs#L1-L120)
- [head.rs:120-187](file://rust/crates/front-app/src/head.rs#L120-L187)

## Conclusion
The Nudge navigation and global interface centers around three cooperating surfaces:
- The workspace navigation drawer, which reflects available and active objects.
- The command palette, which unifies navigation, creation, settings, AI actions, and record search through server-provided metadata and page context.
- The side panel and modal overlay system, which handles record details, split-pane navigation, resize, and accessibility.

Extending these features requires coordination across object metadata, command-item definitions, permission contexts, and routing. For large-scale usage, prioritize metadata caching, debounced and cancellable search operations, efficient filtering, and clear keyboard and focus behaviors.

[No sources needed since this section summarizes without analyzing specific files]