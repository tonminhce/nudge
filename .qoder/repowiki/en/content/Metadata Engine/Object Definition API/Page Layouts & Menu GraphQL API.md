# Page Layouts & Menu GraphQL API

<cite>
**Referenced Files in This Document **
- [page_layouts.rs](file://rust/crates/server/src/metadata/api/page_layouts.rs)
- [menus.rs](file://rust/crates/server/src/metadata/api/menus.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [record_board_css](file://rust/crates/front-app/assets/record-board.css)
- [UI parity tracker](file://rust/UI_PARITY.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Request Routing and Ownership](#request-routing-and-ownership)
3. [Security Model](#security-model)
4. [Page Layout Read Operations](#page-layout-read-operations)
5. [Page Layout Write Operations](#page-layout-write-operations)
6. [Kanban Board Geometry Alignment](#kanban-board-geometry-alignment)
7. [Command Menu Item API](#command-menu-item-api)
8. [Navigation Menu Item API](#navigation-menu-item-api)
9. [Shared Constants, Enumerations, and Validation](#shared-constants-enumerations-and-validation)
10. [Architecture Diagrams](#architecture-diagrams)
11. [Data Flows](#data-flows)
12. [Error Handling and Diagnostics](#error-handling-andiagnostics)
13. [Performance and Pagination](#performance-and-pagination)
14. [Troubleshooting Guide](#troubleshooting-guide)
15. [Conclusion](#conclusion)

## Introduction
This document explains the Twenty 2.61 metadata GraphQL surface for page layouts and menus as implemented in the server's metadata API layer. It focuses on:

- Page layout queries and mutations across layouts, tabs, and widgets.
- Kanban board geometry alignment with upstream Twenty.
- Command menu item read and write operations.
- Navigation menu item listing, singular retrieval, and many-item create/update/delete operations.
- Availability-type enums, navigation item types, and widget/type lists.
- The `MAX_MENU_PAGE_SIZE` pagination guard.
- Workspace application ID resolution.
- Mutation routing through `handlers.rs`.
- The `LAYOUTS` permission flag enforcement for layout-related mutations and some menu mutations.

The implementation is a GraphQL-like JSON request adapter backed by Postgres tables in the `core` schema. It reuses shared DTO conversion helpers from the metadata service layer rather than exporting GraphQL schema definitions inline.

## Request Routing and Ownership
Three layers participate in handling these requests:

1. **Main metadata handler (`handlers::dispatch`)**: Routes top-level operation names to module-specific dispatchers or handlers.
2. **Module dispatcher**: Accepts an `OperationContext`, inspects the selection name, validates query-vs-mutation intent, and calls domain handlers.
3. **Domain handler**: Performs argument parsing, authorization/permission checks, database access, DTO projection, and event emission.

```mermaid
graph TB
    Client["GraphQL-like client"] --> MainDispatch["handlers::dispatch"]
    MainDispatch --> PageLayoutDispatcher["page_layouts::dispatch"]
    MainDispatch --> MenuDispatcher["menus::dispatch"]
    PageLayoutDispatcher --> PageLayoutHandlers["Page layout handlers"]
    MenuDispatcher --> MenuHandlers["Menu item handlers"]
    PageLayoutHandlers --> Database["Postgres core schema"]
    MenuHandlers --> Database
```

**Diagram sources**
- [handlers.rs:117-200](file://rust/crates/server/src/metadata/api/handlers.rs#L117-L200)
- [handlers.rs:215-228](file://rust/crates/server/src/metadata/api/handlers.rs#L215-L228)
- [page_layouts.rs:88-124](file://rust/crates/server/src/metadata/api/page_layouts.rs#L88-L124)
- [menus.rs:151-193](file://rust/crates/server/src/metadata/api/menus.rs#L151-L193)

**Section sources**
- [handlers.rs:117-200](file://rust/crates/server/src/metadata/api/handlers.rs#L117-L200)
- [handlers.rs:215-228](file://rust/crates/server/src/metadata/api/handlers.rs#L215-L228)
- [page_layouts.rs:88-124](file://rust/crates/server/src/metadata/api/page_layouts.rs#L88-L124)
- [menus.rs:151-193](file://rust/crates/server/src/metadata/api/menus.rs#L151-L193)

## Security Model

### Permission Flag Guard
Layout-related mutations share an authorization helper that enforces:

- Authentication must be present; otherwise the request returns an unauthenticated error.
- The caller's workspace permissions are fetched using the current user context.
- The payload must include a `permissionFlags` array.
- That array must contain the string `"LAYOUTS"` for mutations to proceed.
- Missing flags or missing `"LAYOUTS"` produces a forbidden error with sub-code `PERMISSION_DENIED`.

This `assert_layouts_write` helper is used by most page layout write methods and several command menu item mutation handlers.

| Operation | Requires `LAYOUTS` | Notes |
|---|---:|---|
| `updatePageLayout` | Yes | Uses `assert_layouts_write` |
| `updatePageLayoutTab` | Yes | Uses `assert_layouts_write` |
| `updatePageLayoutWidget` | Yes | Uses `assert_layouts_write` |
| `updatePageLayoutWithTabsAndWidgets` | Yes | Uses `assert_layouts_write` |
| `createCommandMenuItem` | Yes | Uses `assert_layouts_write` |
| `updateCommandMenuItem` | Yes | Uses `assert_layouts_write` |
| `deleteCommandMenuItem` | Yes | Uses `assert_layouts_write` |
| `resetCommandMenuItem` | Yes | Uses `assert_layouts_write` |
| Navigation menu mutations | No explicit check in this file | The current file does not call `assert_layouts_write`; routing and any external auth behavior may vary elsewhere |

**Section sources**
- [page_layouts.rs:149-197](file://rust/crates/server/src/metadata/api/page_layouts.rs#L149-L197)
- [menus.rs:360-396](file://rust/crates/server/src/metadata/api/menus.rs#L360-L396)

## Page Layout Read Operations
All layout reads operate inside a workspace boundary. They reject soft-deleted rows by filtering on `deletedAt IS NULL`, so deleted layouts, tabs, and widgets do not appear.

### Available Queries
| Operation | Purpose | Key Input | Return Shape |
|---|---|---|---|
| `getPageLayout` | Fetch one layout and its nested tabs and widgets | `id` | A page layout node with a `tabs` array containing tab nodes and their `widgets` |
| `getPageLayoutTabs` | Fetch all active tabs for a layout | `pageLayoutId` | Array of tab nodes |
| `getPageLayoutTab` | Fetch one tab and its widgets | `id` | Single tab node |
| `getPageLayoutWidgets` | Fetch all widgets for one tab | `pageLayoutTabId` | Array of widget nodes |
| `getPageLayoutWidget` | Fetch one widget | `id` | Single widget node |

#### Behavior
- Layout, tab, and widget row fetching use dedicated SQL statements selecting typed columns for each entity.
- Widgets are retrieved in batch per tab IDs using `ANY(tab_ids)` and then grouped back into tab nodes in memory.
- Ordering uses position-related rules depending on layout mode and grid coordinates.
- Tabs are ordered by `position, id`.
- If a parent record is missing, the relevant not-found error is raised instead of returning `null`.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Dispatcher as "page_layouts::dispatch"
    participant Handler as "get_page_layout"
    participant DB as "Postgres"
    participant DTO as "DTO mapper"
    
    Client->>Dispatcher: Call "getPageLayout"
    Dispatcher->>Handler: Resolve arguments + validation
    Handler->>DB: SELECT layout by id + workspace + not deleted
    DB-->>Handler: PageLayoutRow or none
    Handler->>Handler: Not-found if absent
    Handler->>DB: Select tabs by pageLayoutId
    DB-->>Handler: Tab rows
    Handler->>DB: Select widgets for collected tab ids
    DB-->>Handler: Widget rows
    Handler->>DTO: Convert layout, tabs, widgets
    DTO-->>Client: Layout node with tabs and widgets
```

**Diagram sources**
- [page_layouts.rs:88-124](file://rust/crates/server/src/metadata/api/page_layouts.rs#L88-L124)
- [page_layouts.rs:214-274](file://rust/crates/server/src/metadata/api/page_layouts.rs#L214-L274)
- [page_layouts.rs:342-373](file://rust/crates/server/src/metadata/api/page_layouts.rs#L342-L373)
- [page_layouts.rs:393-408](file://rust/crates/server/src/metadata/api/page_layouts.rs#L393-L408)

**Section sources**
- [page_layouts.rs:214-427](file://rust/crates/server/src/metadata/api/page_layouts.rs#L214-L427)

## Page Layout Write Operations
All listed layout write operations require authentication and the `LAYOUTS` permission flag. After successful mutations, they publish metadata events with old and new payloads where applicable.

### Mutations
| Operation | Mutated Entity | Key Inputs and Validations |
|---|---|---|
| `updatePageLayout` | `pageLayout` | `name`; validated `type`; nullable `objectMetadataId`; writes updated layout and emits a layout update event |
| `updatePageLayoutTab` | `pageLayoutTab` | `title`, `position`, nullable `icon`, validated `layoutMode` |
| `updatePageLayoutWidget` | `pageLayoutWidget` | Title, validated `type`, optional `objectMetadataId`, tab assignment, nullable `position`, object-typed `configuration`, conditional display and availability fields, `isActive` |
| `updatePageLayoutWithTabsAndWidgets` | Layout, tabs, and nested widgets atomically in logic order | Validates required non-empty tabs; applies tab updates and nested widget updates; rejects empty or invalid objects inside arrays |

```mermaid
flowchart TD
    Start(["Update layout with tabs and widgets"]) --> CheckWrite["Check LAYOUTS permission"]
    CheckWrite --> ValidateId["Validate layout UUID"]
    ValidateId --> LoadExisting["Load existing layout"]
    LoadExisting --> ValidateName["Reject empty layout name"]
    ValidateName --> ValidateType["Validate layout type enum"]
    ValidateType --> ValidateTabs["Require non-empty tabs array"]
    ValidateTabs --> ForEachTab["For each tab object"]
    ForEachTab --> VerifyTabId["Validate and load existing tab"]
    VerifyTabId --> UpdateTitlePositionIconMode["Validate and update title, position, icon, layoutMode"]
    UpdateTitlePositionIconMode --> HandleWidgets{"Has widgets?"}
    HandleWidgets -->|Yes| ForEachWidget["Validate widget id and load existing widget"]
    ForEachWidget --> ApplyWidgetUpdate["Apply mutable widget fields"]
    ApplyWidgetUpdate --> NextTab["Next tab"]
    HandleWidgets -->|No| NextTab
    NextTab --> ReloadLayout["Reload final layout"]
    ReloadLayout --> PublishEvent["Emit pageLayout Updated event"]
    PublishEvent --> End(["Return layout node"])
```

**Diagram sources**
- [page_layouts.rs:642-733](file://rust/crates/server/src/metadata/api/page_layouts.rs#L642-L733)
- [page_layouts.rs:472-627](file://rust/crates/server/src/metadata/api/page_layouts.rs#L472-L627)

### Validation Summary
| Field or Structure | Rule |
|---|---|
| Layout `type` | Must be one of `RECORD_PAGE`, `RECORD_FORM`, `RECORD_INDEX`, `DASHBOARD`, `STANDALONE_PAGE` |
| Layout `name` in bulk update | Cannot be empty when provided |
| Tab `layoutMode` | Must be one of `GRID`, `VERTICAL_LIST`, `CANVAS` |
| Widget `type` | Must be one of the declared widget type list |
| Widget `configuration` | Must be an object when provided; otherwise retained |
| Bulk `tabs` | Required and cannot be an empty array |
| Every tab | Must be an object with at least a valid `id`; title must be non-empty when provided |
| Every nested widget | Must be an object with at least a valid `id` |

**Section sources**
- [page_layouts.rs:428-733](file://rust/crates/server/src/metadata/api/page_layouts.rs#L428-L733)

## Kanban Board Geometry Alignment
The kanban board visual layout is defined in the frontend style sheet that is loaded by the front-app entry point. It aligns column geometry, lane-header band height, chip rendering for select-option values, card structure, drag and selection state styles, keyboard accessibility, and scrollbar offsets with Twenty 2.61.0.

### Column Width Variable
The `.record-kanban-column` selector constrains every kanban column to a configurable CSS custom property `--record-board-column-width`, falling back to `200px`. The same property drives `width`, `max-width`, and `min-width`, keeping the column fixed-width but overridable at the host level. Upstream measured values clamp stored view widths to bounds of `150px`–`400px` (`RecordBoardColumnMinWidth.ts`, `RecordBoardColumnMaxWidth.ts`). The port ships the variable definition in `assets/record-board.css` with the default; storing a per-view width requires code that sets the corresponding CSS variable on the kanban root.

| Selector | Role | Key Value |
|---|---|---|
| `.record-kanban-column` | Column container | `width: var(--record-board-column-width, 200px)` plus matching max/min width |
| `:first-child` | Leftmost column edge | Removes the left border since the first column has no preceding divider |

**Section sources**
- [record_board_css:1-18](file://rust/crates/front-app/assets/record-board.css#L1-L18)

### Lane Header Band
`.record-kanban-header` renders the lane header band. Its height is `40px`, which matches the upstream `StyledHeaderContainer` (see `RecordBoardHeader.tsx:8-21`). The port places one band element per column since there is no separate sticky header row above the columns. The inner label area `.record-kanban-header-left` measures `24px` after accounting for `padding: 0 var(--t-spacing-2)` on the band — the full control inside the band is therefore the aggregate count button at `24px`, not the `20px` Tag component alone. This height is duplicated as `scroll-margin-block-start: 40px` on the card so that in-body scrolling reserves space under the lane header band.

| Element | Height | Alignment Reference |
|---|---:|---|
| `.record-kanban-header` (band) | `40px` | Matches `StyledHeaderContainer` |
| `.record-kanban-header-left` (header cell content) | `24px` | Derived from `40px − 2 × 8px` padding |
| Card `scroll-margin-block-start` | `40px` | Prevents scrolled-to cards from being hidden under the band |

**Section sources**
- [record_board_css:20-40](file://rust/crates/front-app/assets/record-board.css#L20-L40)
- [UI parity tracker:2713-2723](file://rust/UI_PARITY.md#L2713-L2723)

### Group Chip Tokens and Outline Variant
Group chips use tag tokens derived from the Twenty design token set. The port's `board_group_tag` maps a group option value to the underlying select option's color, then to `--t-tag-background-*` / `--t-tag-text-*` theme tokens. The inline custom properties come from `record_views.rs`, and the chip CSS consumes them as follows:

- Background defaults to `var(--kb-chip-bg, --t-tag-background-gray)`.
- Text color defaults to `var(--kb-chip-text, --t-font-color-secondary)`.
- Chips with `data-tag="outline"` receive a `1px dashed --t-border-color-strong` border and medium font weight.
- Colors whose lowercase ASCII keys are unknown fall back to transparent background and secondary text color.
- Options without a matching color fall back to the outline variant because no real value exists.

| State | Visual Result |
|---|---|
| Named option color | Solid chip using `--t-tag-background-{color}` and `--t-tag-text-{color}` |
| Unknown color | Transparent background with `--t-font-color-secondary` |
| No value / non-matching option | `data-tag="outline"` → dashed border outline chip |

```mermaid
flowchart LR
    OptionValue["Select option value"] --> ColorLookup["Map to option.color"]
    ColorLookup --> TokenToken{"Recognized lowercase<br/>design-token color?"}
    TokenToken -->|Yes| NormalChip[".record-kanban-header-option<br/>background/text = --t-tag-background-*/*text-*"]
    TokenToken -->|No| FallbackChip["Fallback background/text"]
    FallbackChip --> DataTag["Set data-tag='outline'"]
    DataTag --> OutlineStyle["1px dashed outline,<br/>medium weight"]
```

**Diagram sources**
- [record_board_css:42-65](file://rust/crates/front-app/assets/record-board.css#L42-L65)
- [UI parity tracker:2699-2703](file://rust/UI_PARITY.md#L2699-L2703)

**Section sources**
- [record_board_css:42-65](file://rust/crates/front-app/assets/record-board.css#L42-L65)
- [UI parity tracker:2699-2705](file://rust/UI_PARITY.md#L2699-L2705)

### Cards, Chip+Avatar Header, Rows, Skeleton State, and Drag States
Card markup separates a header from a body. The header contains a chip and avatar, while subsequent rows follow; skeleton loading is expressed through `BOARD_SKELETON_CARD_COUNT`. Relevant styles are:

- `.record-kanban-card`: removable border-radius `8px`, flat background, disabled shadow, cursor state, gap-less children, `overflow: hidden`, and zero initial padding.
- Hover: strengthens the border to `--t-border-color-strong` while preserving the secondary background.
- Active/dragging: switch to `grabbing` cursor; the `[data-dragging="true"]` modifier reduces opacity to `0.3`.
- Selected: `[data-selected="true"]` highlights the card using `--t-accent-quaternary`.
- Focused: `[data-focused="true"]` switches background to `--t-background-tertiary`.
- Keyboard focus ring: `.record-kanban-card-keyboard-active` adds a blue border and removes the generic box-shadow; `:focus-visible` adds an `outline: 2px solid var(--t-color-blue)` with offset `1px`.
- `.record-kanban-card-header`: `32px` tall flex row with chip and avatar area; padding transitions over `160ms` for hover responsiveness.
- `.record-kanban-card-body`: column of field rows below the header, with `8px` side padding and `10px` left padding; row fields are capped at `156px` width.
- Skeleton loading: the port references `BOARD_SKELETON_CARD_COUNT` to render placeholder rows while data loads.

| Class or Attribute | Interaction | Style Effect |
|---|---|---|
| `.record-kanban-card` | Default | Flat secondary background, rounded corners, disabled shadow |
| `.record-kanban-card:hover` | Mouse hover | Stronger border |
| `.record-kanban-card:active` | Pointer down | Grabbing cursor |
| `[data-dragging="true"]` | Drag active | Opacity `0.3` |
| `[data-selected="true"]` | Selection active | Accent-quaternary background |
| `[data-focused="true"]` | Programmatic focus | Tertiary background |
| `.record-kanban-card-keyboard-active` | Keyboard activation | Blue border override |
| `:focus-visible` | Keyboard focus | Blue outline ring |

**Section sources**
- [record_board_css:67-164](file://rust/crates/front-app/assets/record-board.css#L67-L164)
- [UI parity tracker:2705-2713](file://rust/UI_PARITY.md#L2705-L2713)

### Remaining Open Measurement Tasks
These items are recorded in the UI parity tracker as work still needing reference measurement, live capture, or implementation against Twenty:

| Task | Status and Notes |
|---|---|
| No-value lane chip pixel measurement | The parity fixture groups Opportunities on `stage`, which is `NOT NULL`, so the test data cannot produce a true “no value” column. Outline-mode mapping is covered by tests but needs a relation-grouped board capture with nullable values such as `company`. |
| Lane header hover actions | The upstream column header shows hover-reveal actions with opacity and duration animations; the port renders chip and count only, without the More options and Add New affordances. |
| Column resize and per-view width storage | The port exposes the CSS variable with a `200px` default, but does not yet apply stored `kanbanColumnWidth` values constrained by the upstream `clamp` function at bounds `150px`–`400px`. |
| Count badge vs aggregate dropdown | The port always renders the lane record count; upstream conditionally shows `RecordGroupAggregateDropdown` only when an aggregate is configured. Pixel geometry already matches, but the dropdown affordance is not ported. |
| Card checkbox reveal | Upstream reveals a checkbox container on hover and selection via collapsing/expanding layout with `160ms` transitions. The port currently has no checkbox node in its card render and includes port-specific focus styles not present in upstream. |
| Empty-lane height | The port inherits a `120px` minimum height fallback; upstream stretches lanes through board-level sizing and applies bottom spacing to the new-content container rather than the cards container. |
| Card appear animation | No upstream appear keyframe was found for Twenty 2.61.0 board cards; captured measurements confirm initial cards mount at full opacity with no animation. |
| Full reference pixel capture | A live kanban board capture requires provisioning a KANBAN view on the parity workspace, which depends on explicit approval. Until that data exists, the board verdict rests on the upstream extractor rather than direct reference pixels. |

**Section sources**
- [UI parity tracker:2725-2812](file://rust/UI_PARITY.md#L2725-L2812)

## Command Menu Item API
The command menu item API exposes reading, creation, updating, deletion, and reset functionality.

### Operations
| Operation | Intent | Authorization | Notable Behavior |
|---|---|---|---|
| `commandMenuItem` | Read one command menu item | Query (no explicit workspace permission check in this dispatcher) | Returns not-found when the item or workspace record is missing |
| `createCommandMenuItem` | Create a command menu item | Requires `LAYOUTS` | Requires non-empty `engineComponentKey` and `label`; requires either workflow or front component identifiers; resolves application ID from workspace; generates UUID for defaults |
| `updateCommandMenuItem` | Update command menu item fields | Requires `LAYOUTS` | Enforces non-empty label and engine component key when supplied; supports optional arrays and nullable scalar fields |
| `deleteCommandMenuItem` | Delete a command menu item | Requires `LAYOUTS` | Deletes within the caller's workspace and publishes a Deleted event |
| `resetCommandMenuItem` | Reset overrides | Requires `LAYOUTS` | Sets the `overrides` column to `NULL` and publishes an Updated event |

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Dispatcher as "menus::dispatch"
    participant Handler as "create_command_menu_item"
    participant Service as "workspace_application_id"
    participant DB as "Postgres"
    
    Client->>Dispatcher: Call "createCommandMenuItem"
    Dispatcher->>Handler: Parse input + validate
    Handler->>Service: Get workspace custom application ID
    Service->>DB: SELECT workspaceCustomApplicationId
    DB-->>Service: Application UUID or none
    Handler->>DB: INSERT commandMenuItem
    DB-->>Handler: Created row
    Handler-->>Client: Command menu item DTO
```

**Diagram sources**
- [menus.rs:322-396](file://rust/crates/server/src/metadata/api/menus.rs#L322-L396)
- [menus.rs:418-510](file://rust/crates/server/src/metadata/api/menus.rs#L418-L510)

### Creation Constraints
- `engineComponentKey` is required and must be non-empty.
- `label` is required and must be non-empty.
- Either `workflowVersionId`, `coreWorkflowVersionId`, or `frontComponentId` must be provided; otherwise the server returns `WORKFLOW_OR_FRONT_COMPONENT_REQUIRED`.
- Default values: `isPinned` defaults to false, `isActive` defaults to true, and `position` defaults to `0.0`.
- `hotKeys` is accepted as an array of strings; only string entries are preserved.

### Availability Enums
| Value | Meaning in code |
|---|---|
| `GLOBAL` | Available globally without object or selection context; also the default when unspecified |
| `GLOBAL_OBJECT_CONTEXT` | Available globally but scoped to an object context |
| `RECORD_SELECTION` | Tied to a selected record context |
| `FALLBACK` | Fallback availability mode |

**Section sources**
- [menus.rs:322-627](file://rust/crates/server/src/metadata/api/menus.rs#L322-L627)

## Navigation Menu Item API
Navigation menu items represent workspace UI navigation nodes such as views, folders, links, objects, records, pages, channels, workflows, agents, tabs, and sections.

### Operations
| Operation | Intent | Authorization in file | Notes |
|---|---|---|---|
| `navigationMenuItems` | List navigation menu items with paging and filtering | None here; delegated to shared list helper | Uses `MAX_MENU_PAGE_SIZE` |
| `navigationMenuItem` | Read one navigation menu item | None here | Returns not-found when missing |
| `createNavigationMenuItem` | Create one item | None here | Calls shared insert helper |
| `createManyNavigationMenuItems` | Create multiple items | None here | Each element is validated and inserted sequentially |
| `updateNavigationMenuItem` | Update item attributes | None here | Wrapper around update-input helper |
| `updateManyNavigationMenuItems` | Update multiple items | None here | Sequential updates with errors propagated immediately |
| `deleteNavigationMenuItem` | Delete one item | None here | Deletion is performed within the workspace |
| `deleteManyNavigationMenuItems` | Delete multiple items | None here | Takes an `ids` array and deletes each valid UUID entry |

### Available Types
| Type |
|---|
| `VIEW` |
| `FOLDER` |
| `LINK` |
| `OBJECT` |
| `RECORD` |
| `PAGE_LAYOUT` |
| `AGENT_CHAT_CHANNEL` |
| `NATIVE_PAGE` |
| `WORKFLOW` |
| `AGENT` |
| `TAB` |
| `SECTION` |

### Important Parenting Field
Both creation and update allow specifying `parentId` or `folderId`. The implementation treats them as aliases: if `parentId` is present it is used; otherwise `folderId` is used. Supplying both raises an input validation error. The resulting value is persisted as `parentId`.

**Section sources**
- [menus.rs:195-312](file://rust/crates/server/src/metadata/api/menus.rs#L195-L312)
- [menus.rs:669-1002](file://rust/crates/server/src/metadata/api/menus.rs#L669-L1002)

## Shared Constants, Enumerations, and Validation

### Page Layout Types
Used by layout and bulk-layout mutations:
- `RECORD_PAGE`
- `RECORD_FORM`
- `RECORD_INDEX`
- `DASHBOARD`
- `STANDALONE_PAGE`

### Layout Modes
Used by tab-level mutations:
- `GRID`
- `VERTICAL_LIST`
- `CANVAS`

### Widget Types
Accepted widget types include view-based and frontend-oriented widgets:
- `VIEW`
- `IFRAME`
- `FIELD`
- `FIELDS`
- `GRAPH`
- `STANDALONE_RICH_TEXT`
- `TIMELINE`
- `TASKS`
- `NOTES`
- `FILES`
- `EMAILS`
- `CALENDAR`
- `FIELD_RICH_TEXT`
- `WORKFLOW`
- `WORKFLOW_VERSION`
- `WORKFLOW_RUN`
- `FRONT_COMPONENT`
- `RECORD_TABLE`
- `EMAIL_THREAD`
- `CALL_RECORDING_SUMMARY`
- `CALL_RECORDING_TRANSCRIPT`
- `MESSAGE_CAMPAIGN_BODY`
- `MESSAGE_CAMPAIGN_DETAILS`
- `FORM_FIELD`
- `CHAT_THREADS`
- `CHAT`

### Navigation Item Types
See the navigation menu section above; there are twelve supported item types.

### Menu Page Size Guard
`MAX_MENU_PAGE_SIZE` is defined as `1000`. The `navigationMenuItems` query delegates to `list_ordered_page_with_options` and passes this constant as the maximum page size. Consumers should paginate accordingly and never assume more than 1,000 results in a single logical page.

### Workspace Application ID Resolution
When creating command menu items and navigation menu items, the server resolves the workspace's custom application ID from the `core.workspace` table using the `workspaceCustomApplicationId` column. If that record cannot be found, the operation fails with an internal error indicating the workspace custom application was not found.

**Section sources**
- [page_layouts.rs:39-95](file://rust/crates/server/src/metadata/api/page_layouts.rs#L39-L95)
- [page_layouts.rs:97-124](file://rust/crates/server/src/metadata/api/page_layouts.rs#L97-L124)
- [menus.rs:19-193](file://rust/crates/server/src/metadata/api/menus.rs#L19-L193)
- [menus.rs:337-396](file://rust/crates/server/src/metadata/api/menus.rs#L337-L396)
- [handlers.rs:2684-3015](file://rust/crates/server/src/metadata/api/handlers.rs#L2684-L3015)

## Architecture Diagrams

### System Responsibilities
```mermaid
graph TB
    subgraph "API Layer"
        H["handlers.rs<br/>main metadata dispatcher"]
        PL["page_layouts.rs<br/>layout/tab/widget API"]
        M["menus.rs<br/>command/navigation menu API"]
    end
    
    subgraph "Shared Service"
        S["metadata service DTOs<br/>operation context<br/>event publishing helpers"]
    end
    
    subgraph "Storage"
        PG["Postgres<br/>core.pageLayout<br/>core.pageLayoutTab<br/>core.pageLayoutWidget<br/>core.commandMenuItem<br/>core.navigationMenuItem"]
    end
    
    subgraph "Frontend Styles"
        RB[".record-board.css<br/>kanban column, header, cards,<br/>tag tokens, drag/select/focus"]
    end
    
    H --> PL
    H --> M
    PL --> S
    M --> S
    PL --> PG
    M --> PG
    RB --> FrontApp["twenty 2.61 kanban UI"]
```

**Diagram sources**
- [handlers.rs:117-228](file://rust/crates/server/src/metadata/api/handlers.rs#L117-L228)
- [page_layouts.rs:1-124](file://rust/crates/server/src/metadata/api/page_layouts.rs#L1-L124)
- [menus.rs:1-193](file://rust/crates/server/src/metadata/api/menus.rs#L1-L193)
- [record_board_css:1-164](file://rust/crates/front-app/assets/record-board.css#L1-L164)

### Top-Level Routing Decision
```mermaid
flowchart TD
    A["Request arrives"] --> B["handlers::dispatch"]
    B --> C{"Is page layout<br/>or command/navigation menu operation?"}
    C -->|Yes| D["Delegate to module dispatcher"]
    C -->|No| E["Handle other metadata operations"]
    D --> F{"Query or mutation?"}
    F -->|Query| G["Read path"]
    F -->|Mutation| H["Authorization and write path"]
```

**Diagram sources**
- [handlers.rs:117-228](file://rust/crates/server/src/metadata/api/handlers.rs#L117-L228)
- [page_layouts.rs:88-124](file://rust/crates/server/src/metadata/api/page_layouts.rs#L88-L124)
- [menus.rs:151-193](file://rust/crates/server/src/metadata/api/menus.rs#L151-L193)

## Data Flows

### Page Layout Tree Loading
1. Load layout by `id` and `workspaceId`.
2. Load all tabs belonging to that layout.
3. Collect tab IDs.
4. Load widgets for those tab IDs using array parameter binding.
5. Assign widgets to matching tabs.
6. Serialize via page layout and tab DTO mappers.

### Mutation Event Emission
Most mutations follow the same post-mutation pattern:
- Read the existing row or rows before applying changes.
- Perform SQL updates.
- Optionally reload the final row(s).
- Call `publish_metadata_event` with the event category, event type, identifier, previous value, new value, and optional additional fields.

```mermaid
flowchart TD
    Start(["Mutation receives input"]) --> Validate["Parse and validate inputs"]
    Validate --> Auth["Check LAYOUTS permission where required"]
    Auth --> Load["Load existing row(s)"]
    Load --> Update["Execute UPDATE/INSERT/DELETE"]
    Update --> Reload["Reload affected row(s)"]
    Reload --> Emit["Publish metadata event"]
    Emit --> Response(["Return response or event-augmented result"])
```

**Diagram sources**
- [page_layouts.rs:428-627](file://rust/crates/server/src/metadata/api/page_layouts.rs#L428-L627)
- [menus.rs:475-510](file://rust/crates/server/src/metadata/api/menus.rs#L475-L510)
- [menus.rs:577-627](file://rust/crates/server/src/metadata/api/menus.rs#L577-L627)

**Section sources**
- [page_layouts.rs:214-627](file://rust/crates/server/src/metadata/api/page_layouts.rs#L214-L627)
- [menus.rs:475-627](file://rust/crates/server/src/metadata/api/menus.rs#L475-L627)

## Error Handling and Diagnostics

| Category | Example Errors |
|---|---|
| Authentication | Unauthenticated when no auth context exists |
| Authorization | Forbidden when `LAYOUTS` permission flag is missing |
| Validation | Invalid UUID, empty name/title/engineComponentKey/label, unsupported enum value, required array field omitted |
| Not Found | Layout, tab, widget, command menu item, navigation menu item, workspace application not found |
| Internal | Database query failures and missing workspace application configuration |

Errors commonly include extension data with a readable `subCode` and sometimes a human-friendly message, enabling clients to distinguish user errors from internal failures.

| Error Source | Sub-code Examples |
|---|---|
| Layout not found | `PAGE_LAYOUT_NOT_FOUND` |
| Tab not found | `PAGE_LAYOUT_TAB_NOT_FOUND` |
| Widget not found | `PAGE_LAYOUT_WIDGET_NOT_FOUND` |
| Command menu item not found | `COMMAND_MENU_ITEM_NOT_FOUND` |
| Navigation menu item not found | `NAVIGATION_MENU_ITEM_NOT_FOUND` |
| Missing permission | `PERMISSION_DENIED` |
| Command menu creation constraint | `INVALID_COMMAND_MENU_ITEM_INPUT`, `WORKFLOW_OR_FRONT_COMPONENT_REQUIRED` |
| Navigation menu input conflict | `INVALID_NAVIGATION_MENU_ITEM_INPUT` |

**Section sources**
- [page_layouts.rs:126-197](file://rust/crates/server/src/metadata/api/page_layouts.rs#L126-L197)
- [page_layouts.rs:536-627](file://rust/crates/server/src/metadata/api/page_layouts.rs#L536-L627)
- [menus.rs:337-396](file://rust/crates/server/src/metadata/api/menus.rs#L337-L396)
- [menus.rs:629-711](file://rust/crates/server/src/metadata/api/menus.rs#L629-L711)

## Performance and Pagination

### Query Performance
- Reads use targeted column lists rather than selecting full rows.
- Soft-deleted entities are filtered out by database predicates, ensuring consumers see only active content.
- Widget loads batch by tab IDs using array binding.
- Sorting is expressed in SQL based on layout mode and grid coordinates to avoid expensive client-side ordering.

### Pagination Guard
Navigation menu listing relies on the shared list helper with a hardcoded maximum page size of `1000`. Clients should iterate through cursor-based or offset-based pagination options exposed by the shared helper rather than assuming one call can return all items.

```mermaid
flowchart TD
    Start(["List navigation menu items"]) --> Delegate["list_ordered_page_with_options"]
    Delegate --> Limit["Apply MAX_MENU_PAGE_SIZE = 1000"]
    Limit --> Filter["Apply accepted filter fields"]
    Filter --> Project["Project NavigationMenuItemRow to DTO"]
    Project --> Result(["Paged navigation menu items"])
```

**Diagram sources**
- [menus.rs:697-718](file://rust/crates/server/src/metadata/api/menus.rs#L697-L718)
- [handlers.rs:2984-3015](file://rust/crates/server/src/metadata/api/handlers.rs#L2984-L3015)

**Section sources**
- [menus.rs:12-19](file://rust/crates/server/src/metadata/api/menus.rs#L12-L19)
- [menus.rs:697-718](file://rust/crates/server/src/metadata/api/menus.rs#L697-L718)
- [handlers.rs:2984-3015](file://rust/crates/server/src/metadata/api/handlers.rs#L2984-L3015)

## Troubleshooting Guide

### Permission Denied on Layout Mutations
**Symptoms:** Mutations like `updatePageLayout` fail with a forbidden error.  
**Likely cause:** The caller's permissions do not contain the `LAYOUTS` flag in the `permissionFlags` array, or authentication is missing.  
**Resolution:** Ensure the workspace permission grant includes the `LAYOUTS` flag and that the request has a valid authenticated context.

**Section sources**
- [page_layouts.rs:149-197](file://rust/crates/server/src/metadata/api/page_layouts.rs#L149-L197)

### Not Found on Layout, Tab, Widget, or Menu Item
**Symptoms:** Read operations return a not-found error with a descriptive sub-code.  
**Likely cause:** The requested entity does not exist in the workspace, or it has been soft-deleted where applicable.  
**Resolution:** Confirm the UUID, workspace context, and active state of the record.

**Section sources**
- [page_layouts.rs:163-197](file://rust/crates/server/src/metadata/api/page_layouts.rs#L163-L197)
- [menus.rs:452-472](file://rust/crates/server/src/metadata/api/menus.rs#L452-L472)
- [menus.rs:719-743](file://rust/crates/server/src/metadata/api/menus.rs#L719-L743)

### Command Menu Item Creation Rejects Input
**Symptoms:** Creation returns `INVALID_COMMAND_MENU_ITEM_INPUT` or `WORKFLOW_OR_FRONT_COMPONENT_REQUIRED`.  
**Likely causes:** Missing or empty `engineComponentKey` or `label`; or missing workflow and front-component identifiers.  
**Resolution:** Provide a non-empty `engineComponentKey` and `label`, and set at least one of `workflowVersionId`, `coreWorkflowVersionId`, or `frontComponentId`.

**Section sources**
- [menus.rs:418-510](file://rust/crates/server/src/metadata/api/menus.rs#L418-L510)

### Navigation Menu Item Parent Conflict
**Symptoms:** Creation or update reports an invalid navigation menu item input.  
**Likely cause:** Both `parentId` and `folderId` were provided.  
**Resolution:** Supply only one parent reference. The implementation uses `parentId` when present and falls back to `folderId`.

**Section sources**
- [menus.rs:766-805](file://rust/crates/server/src/metadata/api/menus.rs#L766-L805)
- [menus.rs:855-916](file://rust/crates/server/src/metadata/api/menus.rs#L855-L916)

### Large Navigation Menus
**Symptoms:** Lists appear truncated or performance degrades.  
**Likely cause:** Requests exceed or approach the server-side page limit of 1,000 items.  
**Resolution:** Use the list endpoint's pagination support and avoid requesting excessively large result sets.

**Section sources**
- [menus.rs:12-19](file://rust/crates/server/src/metadata/api/menus.rs#L12-L19)
- [handlers.rs:2984-3015](file://rust/crates/server/src/metadata/api/handlers.rs#L2984-L3015)

### Kanban Column Width Appears Fixed at 200px
**Symptoms:** Kanban columns do not widen despite a custom value being expected.  
**Likely cause:** `--record-board-column-width` defines the default `200px` value but the port currently exposes the CSS variable only; applied per-view stored widths are not yet wired into the runtime that would change the variable. Additionally, upstream clamps widths to `150px`–`400px`.  
**Resolution:** Set `--record-board-column-width` on the kanban root during the view initialization path once the store-resolved `kanbanColumnWidth` is available. Confirm values remain within the `150px`–`400px` bounds enforced by upstream clamping logic.

**Section sources**
- [record_board_css:8-12](file://rust/crates/front-app/assets/record-board.css#L8-L12)
- [UI parity tracker:2744-2750](file://rust/UI_PARITY.md#L2744-L2750)

### Group Chip Shows an Outline Instead of a Color
**Symptoms:** A group chip has a dashed border rather than a solid colored background.  
**Likely causes:** The group value came from a null relation, producing “no value”; or the underlying select option has no color, so no matching token name exists. Both cases intentionally route to the `outline` variant.  
**Resolution:** Inspect whether the group originates from a nullable relation (e.g., company) or whether the source field's option lacks `color`. Supply matching lowercase-design-token colors in metadata if solid-colored chips are desired.

**Section sources**
- [record_board_css:42-65](file://rust/crates/front-app/assets/record-board.css#L42-L65)
- [UI parity tracker:2699-2705](file://rust/UI_PARITY.md#L2699-L2705)

## Conclusion
The page layout and menu GraphQL surfaces expose a consistent design:

- Query endpoints return strongly structured nodes built from Postgres rows and shared DTO mappers.
- Mutation endpoints enforce workspace scoping, perform targeted updates, and emit metadata events.
- The `LAYOUTS` permission flag is central to safe modification of page layouts and command menu items.
- Available types and enumerations are explicitly constrained on the server side.
- Navigation menu listings respect a conservative 1,000-item page-size guard.

The frontend kanban board geometry aligns closely with Twenty 2.61 in column-width variables, lane-header band height, chip tag-token mapping, card structure, drag-selection-focus states, and scroll-margin compensation, while remaining work includes hover action buttons, per-view column resizing, the aggregate dropdown affordance, checkbox reveal, deterministic empty-lane height, and a live pixel capture requiring a parities workspace KANBAN view.

For clients, correctness depends on supplying valid UUIDs, respecting enum constraints, honoring pagination limits, providing appropriate workspace-level permissions for mutations, and coordinating CSS-variable-based kanban column sizing with any future per-view width wiring.