# Dashboard Edit Mode & Widget Editor

<cite>
**Referenced Files in This Document**
- [dashboard.rs](file://rust/crates/front-app/src/dashboard.rs)
- [dashboard.css](file://rust/crates/front-app/assets/dashboard.css)
- [probe-dashedit-click.mjs](file://rust/tools/probe-dashedit-click.mjs)
- [probe-dashedit-drag.mjs](file://rust/tools/probe-dashedit-drag.mjs)
- [probe-dashedit-hit.mjs](file://rust/tools/probe-dashedit-hit.mjs)
- [probe-dashedit-net.mjs](file://rust/tools/probe-dashedit-net.mjs)
- [probe-dashedit-save.mjs](file://rust/tools/probe-dashedit-save.mjs)
- [probe-dashedit-stack.mjs](file://rust/tools/probe-dashedit-stack.mjs)
- [probe-dashedit-zorder.mjs](file://rust/tools/probe-dashedit-zorder.mjs)
- [capture-dashboard-edit.mjs](file://rust/tools/capture-dashboard-edit.mjs)
- [routes-final.json](file://rust/parity/dashboards/routes-final.json)
- [routes-bulk-save-port-2026-12-02.json](file://rust/parity/dashboards/routes-bulk-save-port-2026-12-02.json)
- [routes-tabs-keys-reference-2026-12-02.json](file://rust/parity/dashboards/routes-tabs-keys-reference-2026-12-02.json)
- [routes-tabs-keys-port-2026-12-02.json](file://rust/parity/dashboards/routes-tabs-keys-port-2026-12-02.json)
- [routes-tabs-narrow-port-2026-12-02.json](file://rust/parity/dashboards/routes-tabs-narrow-port-2026-12-02.json)
- [routes-tabs-overflow-after-2026-12-02.json](file://rust/parity/dashboards/routes-tabs-overflow-after-2026-12-02.json)
- [routes-tabs-overflow-port-2026-12-02.json](file://rust/parity/dashboards/routes-tabs-overflow-port-2026-12-02.json)
- [edit-nudge-index-committed.json](file://rust/parity/dashboards/edit-nudge-index-committed.json)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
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
9. [Parity Evidence](#parity-evidence)
10. [Conclusion](#conclusion)

## Introduction
This document explains the dashboard editor surface implemented in `rust/crates/front-app/src/dashboard.rs`. It covers:

- The `/object/dashboard/:id` route flow that loads a dashboard record and its page layout.
- The grid-based view (`GRID` mode) showing tabs, widgets, placeholders, resize handles, drag affordances, remove controls, and the overflow-aware tab strip.
- The widget picker (Pie, Line, Aggregate, Bar vertical/horizontal, iFrame, Rich Text) and default sizes from `widget_size`.
- Grid constants, including 12 columns, minimum rows, buffer rows, margin, row height, and padding.
- The tab strip as an overflow-aware control list rendered through measurement nodes and a More popover.
- Arrow-key navigation within `role=tablist` without exiting the strip.
- Drag-and-drop repositioning using `GridInteraction` + `interacted_geometry`.
- Eight-axis resizing using `.widget-card-resize-handle` and `ResizeAxis`.
- Removal flow for individual widgets and tabs.
- Single-request bulk layout persistence sending the whole draft layout under one `updatePageLayoutWithTabsAndWidgets` mutation.
- Shared placeholder rendering via `AnimatedPlaceholder`.
- CSS assets under `dashboard.css`.
- The CDP parity captures and new routes-tab-strip fixtures under `rust/parity/dashboards/`.

## Project Structure
The dashboard edit mode lives inside a single Leptos component file plus associated CSS and tests. Evidence is provided by UI parity markers, route-level CDP traces, probe scripts, and dedicated tab-strip and bulk-save fixture files.

```mermaid
graph TB
    Route["Route /object/dashboard/:id"] --> FetchDashboard["Load dashboard record<br/>and page layout"]
    FetchDashboard --> DashboardRenderer["Dashboard renderer"]
    DashboardRenderer --> ViewMode["View mode:<br/>tabs, widgets, grid"]
    DashboardRenderer --> EditActions["DashboardEditActions"]
    EditActions --> EditState["DashboardEditState"]
    EditState --> Strip["Overflow-aware tab strip<br/>visible_tab_count + mirror measurement"]
    Strip --> Visible["Visible tabs"]
    Strip --> More["More popover"]
    EditState --> Grid["12-column GRID grid"]
    Grid --> Placeholders["AnimatedPlaceholder"]
    Grid --> Picker["Widget picker"]
    EditState --> Bulk["Bulk layout save"]
    Bulk --> Mutation["UpdatePageLayoutWithTabsAndWidgets"]
```

**Diagram sources**
- [dashboard.rs:2100-2259](file://rust/crates/front-app/src/dashboard.rs#L2100-L2259)
- [dashboard.rs:2032-2089](file://rust/crates/front-app/src/dashboard.rs#L2032-L2089)
- [dashboard.rs:1217-1235](file://rust/crates/front-app/src/dashboard.rs#L1217-L1235)
- [dashboard.rs:1293-1334](file://rust/crates/front-app/src/dashboard.rs#L1293-L1334)

**Section sources**
- [dashboard.rs:1-100](file://rust/crates/front-app/src/dashboard.rs#L1-L100)
- [dashboard.rs:2171-2225](file://rust/crates/front-app/src/dashboard.rs#L2171-L2225)
- [dashboard.css:259-377](file://rust/crates/front-app/assets/dashboard.css#L259-L377)
- [UI_PARITY.md:4091-4102](file://rust/UI_PARITY.md#L4091-L4102)

## Core Components

### Route and data loading
The route resolves the object dashboard metadata, queries `FindManyDashboards` filtered by the ID, then queries `FindOnePageLayout` using the linked `pageLayoutId`. A missing object or dashboard produces an error; a missing layout also fails early.

- Object name constant: `DASHBOARD_OBJECT`.
- Dashboard query: `DASHBOARDS_QUERY`.
- Page layout query: `PAGE_LAYOUT_QUERY`.
- Loading runs asynchronously and sets breadcrumbs, page title, dashboard state credentials, persisted tabs, layout model, and loading/error signals.

**Section sources**
- [dashboard.rs:40-41](file://rust/crates/front-app/src/dashboard.rs#L40-L41)
- [dashboard.rs:2171-2225](file://rust/crates/front-app/src/dashboard.rs#L2171-L2225)

### Edit button and view switching
`DashboardEditActions` shows three actions:

- In normal mode: an “Edit” button wrapped in a tooltip.
- While saving: “Save” disabled and “Cancel”.
- After entering editing: “Save” (possibly disabled while saving) and “Cancel”.

In this implementation, the header is rendered whenever the loaded layout has type `DASHBOARD_TYPE`. The `DASHBOARDS_QUERY` response does not expose an `owner_widget`, and the component does not perform a write-permission check on the owner widget. Therefore, any user who can view the dashboard and whose session reaches the `/object/dashboard/:id` route can see the Edit button if the layout is a `DASHBOARD`.

```mermaid
flowchart TD
    Start["Loaded layout"] --> IsDashboard{"layout_type == DASHBOARD?"}
    IsDashboard -->|No| HideHeader["No header actions"]
    IsDashboard -->|Yes| ShowActions["Render DashboardEditActions"]
    ShowActions --> NotEditing{"editing flag"}
    NotEditing -->|No| EditButton["Show 'Edit'"]
    NotEditing -->|Yes| EditingButtons["Show 'Save' and 'Cancel'"]
```

**Diagram sources**
- [dashboard.rs:1807-1893](file://rust/crates/front-app/src/dashboard.rs#L1807-L1893)
- [dashboard.rs:2127-2140](file://rust/crates/front-app/src/dashboard.rs#L2127-L2140)

**Correction to requirements:** The current code gates the header solely on the layout type, not on the owning widget having write permission. The stated permission gate is not present in this file.

### Dashboard view mode
In view mode, the component delegates to `render_dashboard(layout, preferred_tab_id, on_placeholder_click)`:

- It selects the preferred tab, falling back to the first GRID tab with widgets, then the active tab.
- If the layout is not `DASHBOARD` or the selected tab is not `GRID`, it renders nothing.
- An empty widget list renders a shared placeholder item.
- Otherwise it renders `react-grid-item` wrappers containing `WidgetCard`.

**Section sources**
- [dashboard.rs:2227-2269](file://rust/crates/front-app/src/dashboard.rs#L2227-L2269)

### Grid geometry and constants
The grid uses explicit constants at the top of the file:

- `GRID_COLUMNS = 12`
- `GRID_MIN_ROWS = 25`
- `GRID_BUFFER_ROWS = 10`
- `GRID_MARGIN_PX = 8`
- `GRID_ROW_HEIGHT_PX = 55`
- `GRID_PADDING_PX = 8`

Total visible grid rows are computed as the larger of `GRID_MIN_ROWS` and the maximum widget bottom edge plus `GRID_BUFFER_ROWS`. The CSS `.page-layout-grid` aligns with these values by defining twelve template columns, a 55 px automatic row size, gap, padding, and z-index rules for dragging and widget placement.

**Section sources**
- [dashboard.rs:69-74](file://rust/crates/front-app/src/dashboard.rs#L69-L74)
- [dashboard.rs:370-377](file://rust/crates/front-app/src/dashboard.rs#L370-L377)
- [dashboard.css:18-33](file://rust/crates/front-app/assets/dashboard.css#L18-L33)

### Widget picker
The picker is backed by `WIDGET_PICKER_ITEMS` and grouped into “Charts” and “Other”:

| Label | Widget type | Configuration | Graph key | Bar layout | Notes |
|---|---|---|---|---|---|
| Vertical Bar Chart | GRAPH | BAR_CHART | VERTICAL_BAR | VERTICAL | Icon rotated false |
| Horizontal Bar Chart | GRAPH | BAR_CHART | HORIZONTAL_BAR | HORIZONTAL | Icon rotated true |
| Line Chart | GRAPH | LINE_CHART | LINE_CHART | VERTICAL | Default for graph fallback after pie |
| Pie Chart | GRAPH | PIE_CHART | PIE_CHART | VERTICAL | |
| Aggregate Chart | GRAPH | AGGREGATE_CHART | AGGREGATE_CHART | VERTICAL | |
| iFrame | IFRAME | IFRAME | empty | empty | Sandbox permits scripts, forms, popups, same-origin |
| Rich Text | STANDALONE_RICH_TEXT | STANDALONE_RICH_TEXT | empty | empty | Also called “Untitled Rich Text” |

Default sizes and minimum sizes come from `widget_size(widget_type, configuration_type)`, chosen by widget type first, then by configuration:

| Widget / configuration | Default size | Minimum size |
|---|---|---|
| iFrame | 6 × 6 | 4 × 5 |
| Rich Text | 4 × 4 | 2 × 2 |
| PIE_CHART | 4 × 4 | 3 × 4 |
| LINE_CHART | 6 × 10 | 4 × 4 |
| AGGREGATE_CHART | 2 × 2 | 2 × 2 |
| BAR_CHART | 6 × 6 | 4 × 4 |
| Fallback | 4 × 4 | 2 × 2 |

A picked widget also receives a title derived from the chart label and an existing count sharing the same graph key. Its position is calculated from a dragged area when one exists, clamped into the grid, otherwise centered at column 0, row 0.

```mermaid
flowchart TD
    SelectPickerItem["Select picker item"] --> Size["Resolve default + minimum sizes"]
    Size --> Title["Compute chart-aware title"]
    SelectPickerItem --> Config["Create default widget configuration"]
    Title --> Geometry["Place on selected area or origin"]
    Config --> Geometry
    Geometry --> NewWidget["New draft widget with id generated by state.next_id"]
```

**Diagram sources**
- [dashboard.rs:114-159](file://rust/crates/front-app/src/dashboard.rs#L114-L159)
- [dashboard.rs:311-336](file://rust/crates/front-app/src/dashboard.rs#L311-L336)
- [dashboard.rs:338-367](file://rust/crates/front-app/src/dashboard.rs#L338-L367)
- [dashboard.rs:702-717](file://rust/crates/front-app/src/dashboard.rs#L702-L717)

**Section sources**
- [dashboard.rs:311-367](file://rust/crates/front-app/src/dashboard.rs#L311-L367)
- [dashboard.rs:702-727](file://rust/crates/front-app/src/dashboard.rs#L702-L727)

### Overflow-aware tab strip
The tab strip is no longer a plain horizontal button row. It is a control list with a measured width budget and a hidden overflow region surfaced through a More popover.

The visible set is determined by `visible_tab_count`, which:

- Takes the number of available tabs, their measured widths, the container width, the More button width, the add-tab button width, and right-side padding.
- Skips zero-width measurements.
- Reserves space for the More indicator when there are more than enough items to fit.
- Iterates tab widths in order, accumulating gaps between tabs, and returns the first index where adding the next tab would exceed the available width.

The component builds a mirrored measurement region rendered offscreen and inert:

- `.page-layout-tab-measure-row` contains all tabs.
- `.page-layout-tab-measure-node` hosts the wider More label and the add-tab button.
- `measure_strip` measures child widths, the list container, the More indicator, and the add-button width.
- On mount and resize, an effect triggers measurement once per animation frame and rebinds window resize listeners on the wasm target.
- `visible.get()` is used both to render only the visible tabs and to compute the active tab stop index.

Hidden tabs beyond the measured window are rendered through a `.page-layout-tab-more` node that wraps a Popover triggered by a More button labeled with `+N More`, where `N` is the length of the hidden list. Selecting an overflow tab activates that tab and updates route state like normal.

The strip’s visible range therefore depends on live DOM metrics rather than a fixed tab count.

**Section sources**
- [dashboard.rs:856-914](file://rust/crates/front-app/src/dashboard.rs#L856-L914)
- [dashboard.rs:1798-1837](file://rust/crates/front-app/src/dashboard.rs#L1798-L1837)
- [dashboard.rs:1872-1907](file://rust/crates/front-app/src/dashboard.rs#L1872-L1907)
- [dashboard.rs:2032-2089](file://rust/crates/front-app/src/dashboard.rs#L2032-L2089)
- [dashboard.rs:2097-2164](file://rust/crates/front-app/src/dashboard.rs#L2097-L2164)
- [dashboard.css:259-293](file://rust/crates/front-app/assets/dashboard.css#L259-L293)

### Keyboard navigation inside the tab strip
Keyboard input is handled by `rove_tab`, wired to the `.page-layout-tab-list` div with `role="tablist"`.

Before delegating focus movement, it rejects modifiers:

- `Alt`, `Ctrl`, `Meta`, and `Shift` cause immediate return without preventing default or stopping propagation.
- Only unmodified arrow keys, Home, and End move focus.

It asks the state for the next highlight index using `move_tab_focus`, passing a boolean availability vector computed from actual DOM tab elements. `move_tab_focus` finds the current active tab among available tabs, maps keystrokes through `next_tab_highlight`, stores the focused index separately from the selected tab, and prevents default event behavior only when focus actually moves.

Resulting behaviors:

- ArrowRight/ArrowLeft move the focus ring among available tabs without changing the active tab, unless selection occurs through an explicit Enter handler in a caller that requires it.
- Home moves focus to the first available tab.
- End moves focus to the last available tab.
- Loop focus is enabled: reaching the end on ArrowRight wraps to the first available tab; reaching the start on ArrowLeft wraps to the last.
- Focus may stay on another host element if the tab strip reports no available targets.

Tab availability ignores disabled, aria-disabled, hidden, or inert ancestors and also treats nodes with zero bounding rectangles as unavailable.

```mermaid
sequenceDiagram
    participant User as "Keyboard"
    participant List as "[role=tablist]"
    participant rove_tab as "rove_tab"
    participant State as "move_tab_focus"
    participant Available as "tab_availability"
    participant Focus as "focus_tab"

    User->>List: ArrowRight/ArrowLeft/Home/End
    List->>rove_tab: Keydown event
    rove_tab->>rove_tab: Reject Alt/Ctrl/Meta/Shift
    rove_tab->>Available: Read role=tab nodes
    Available-->>rove_tab: Enabled/hidden flags
    rove_tab->>State: Compute next highlight index
    State-->>rove_tab: Next index or None
    rove_tab->>Focus: Update focus
```

**Diagram sources**
- [dashboard.rs:856-874](file://rust/crates/front-app/src/dashboard.rs#L856-L874)
- [dashboard.rs:1759-1796](file://rust/crates/front-app/src/dashboard.rs#L1759-L1796)
- [dashboard.rs:1943-1993](file://rust/crates/front-app/src/dashboard.rs#L1943-L1993)
- [dashboard.rs:2093-2096](file://rust/crates/front-app/src/dashboard.rs#L2093-L2096)

**Section sources**
- [dashboard.rs:856-874](file://rust/crates/front-app/src/dashboard.rs#L856-L874)
- [dashboard.rs:1759-1796](file://rust/crates/front-app/src/dashboard.rs#L1759-L1796)
- [dashboard.rs:1926-1993](file://rust/crates/front-app/src/dashboard.rs#L1926-L1993)
- [routes-tabs-keys-reference-2026-12-02.json:5-61](file://rust/parity/dashboards/routes-tabs-keys-reference-2026-12-02.json#L5-L61)
- [routes-tabs-keys-port-2026-12-02.json:1-60](file://rust/parity/dashboards/routes-tabs-keys-port-2026-12-02.json#L1-L60)

### Tabs and new-tab control
The tab strip is composed from the current layout tabs followed by the More popover, then by the `.page-layout-tab-new` button shown only while `editing.get()` is true. Tests assert that tabs are assigned `data-testid="tab-{id}"`, that tab elements carry `role="tab"`, and that the strip follows reference rules around tab class names, labels, orientation, and tabindex.

The parity evidence ties these behaviors to upstream components such as `PageLayoutTabList`, `Tabs.List`, `Tabs.Indicator`, and `Tab.module.scss`.

**Section sources**
- [dashboard.rs:2093-2164](file://rust/crates/front-app/src/dashboard.rs#L2093-L2164)
- [dashboard.rs:1760-1805](file://rust/crates/front-app/src/dashboard.rs#L1760-L1805)
- [dashboard.css:259-320](file://rust/crates/front-app/assets/dashboard.css#L259-L320)
- [UI_PARITY.md:5566-5640](file://rust/UI_PARITY.md#L5566-L5640)

### Drag-and-drop positioning
Drag-and-drop repositioning uses `GridInteraction`:

- Fields include widget ID, optional `axis` for resize vs move, pointer coordinates, column and row step sizes, and minimum geometry constraints.
- The initial interaction starts from `interacted_geometry(interaction, pointer_x, pointer_y)`, which computes the hit cell and applies grid snapping, boundary clamping, and axis-specific rules.
- Move interactions do not set `axis`; resize interactions set one of the eight `ResizeAxis` values.
- The resulting geometry map drives live card placement and resize preview.

Probe scripts verify event sequencing during hover, press, move, release, element-at-point hit testing, placeholder presence, and style changes.

```mermaid
sequenceDiagram
    participant User as "Pointer"
    participant Card as "WidgetCardContext"
    participant State as "DashboardEditState"
    participant Interact as "interacted_geometry"
    participant Grid as ".react-grid-item"

    User->>Card: Pointer down at widget
    Card->>State: begin_interaction(axis=none or ResizeAxis, x, y, width)
    State->>Interact: Compute start geometry
    Interact-->>State: Snapped, clamped grid cell
    State->>Grid: Update placement style
    loop pointermove
        User->>State: move_interaction(x, y)
        State->>Interact: Recompute geometry
        Interact-->>State: Updated grid position or resize box
        State->>Grid: Update placement style
    end
    User->>State: end_interaction()
    State->>State: Record pending geometry until save
```

**Diagram sources**
- [dashboard.rs:279-295](file://rust/crates/front-app/src/dashboard.rs#L279-L295)
- [dashboard.rs:402-455](file://rust/crates/front-app/src/dashboard.rs#L402-L455)
- [dashboard.rs:1005-1035](file://rust/crates/front-app/src/dashboard.rs#L1005-L1035)

**Section sources**
- [dashboard.rs:279-295](file://rust/crates/front-app/src/dashboard.rs#L279-L295)
- [dashboard.rs:402-455](file://rust/crates/front-app/src/dashboard.rs#L402-L455)
- [dashboard.rs:1005-L1053](file://rust/crates/front-app/src/dashboard.rs#L1005-L1053)
- [probe-dashedit-drag.mjs:1-112](file://rust/tools/probe-dashedit-drag.mjs#L1-L112)
- [probe-dashedit-hit.mjs:1-110](file://rust/tools/probe-dashedit-hit.mjs#L1-L110)

### Resize handles
Resizing uses eight axes defined by `ResizeAxis`:

- Cardinal: N, S, E, W.
- Diagonal: NE, NW, SE, SW.

Each handle is marked with `.widget-card-resize-handle` and exposed alongside the widget card. Corner axes carry different cursors and icons, while side axes use shared bar visuals. The parity evidence references the upstream eight-axis implementation in `PageLayoutGridResizeHandle.tsx`, including spacing, icon thickness, cursor direction, inset size, and corner opacity behavior.

**Section sources**
- [dashboard.rs:194-202](file://rust/crates/front-app/src/dashboard.rs#L194-L202)
- [dashboard.rs:236-275](file://rust/crates/front-app/src/dashboard.rs#L236-L275)
- [dashboard.rs:1503-1535](file://rust/crates/front-app/src/dashboard.rs#L1503-L1535)
- [UI_PARITY.md:5637-5640](file://rust/UI_PARITY.md#L5637-L5640)

### Remove widget
Removing a widget calls `remove()` on the `WidgetCardContext`, which delegates to `DashboardEditState::remove_widget(widget_id)`. In view mode, cards are read-only; in edit mode, hover brings out the card’s remove affordance. Tests assert the aria label matches `REMOVE_WIDGET_LABEL` and that each edited widget card exposes exactly one removal control.

**Section sources**
- [dashboard.rs:1256-1258](file://rust/crates/front-app/src/dashboard.rs#L1256-L1258)
- [dashboard.rs:1598-1609](file://rust/crates/front-app/src/dashboard.rs#L1598-L1609)
- [dashboard.rs:3456-3463](file://rust/crates/front-app/src/dashboard.rs#L3456-L3463)

### Placeholder widgets
Empty dashboards and interactive overlay cells render placeholder cards through the shared `AnimatedPlaceholder` from `crate::record_empty_state`. Tests explicitly assert the placeholder image comes from the shared component rather than a local duplicate asset.

**Section sources**
- [dashboard.rs:35](file://rust/crates/front-app/src/dashboard.rs#L35)
- [dashboard.rs:2271-2279](file://rust/crates/front-app/src/dashboard.rs#L2271-L2279)
- [dashboard.rs:2904-2910](file://rust/crates/front-app/src/dashboard.rs#L2904-L2910)

### Single-request bulk save
Dashboard edits are no longer persisted as a per-op GraphQL stream of create, update, and destroy mutations with client-assigned draft id remapping. Instead, the entire desired layout is sent in one request.

The bulk payload is built by `bulk_layout_input(name, layout_type, tabs)` and serialized into the standard shape:

| Field | Source | Meaning |
|---|---|---|
| `name` | Draft layout name signal | Layout name stored by the server |
| `type` | Draft layout type signal | Layout type, usually `DASHBOARD` |
| `tabs` | Current draft tab array | Full desired tab order and contents |

Each tab entry contains its id, title, positional index in the saved array, layout mode, and the serialized widgets for that tab. Each widget body includes its id, owning tab id, title, type, configuration, position, and optional object metadata id. The ids included in the payload are those present on the draft: server-assigned ids for persisted tabs/widgets and uuid-shaped ids for newly created drafts.

Draft ids are generated by `state.next_id`, which increments an internal counter and constructs a uuid-shaped value starting with `DRAFT_UUID_PREFIX = "7da77a7a-0000-4000-8000-"`. Tests verify:

- Every call produces a unique id.
- Ids have UUID segment lengths.
- Id characters are hex digits and hyphens.
- Both tab ids and widget ids survive serialization unchanged.

On click, Save calls `run_bulk_save(token, layout_id, input)`, which executes a single GraphQL mutation named by parsing `BULK_SAVE_MUTATION`:

```graphql
mutation UpdatePageLayoutWithTabsAndWidgets($id: String!, $input: UpdatePageLayoutWithTabsInput!) {
  updatePageLayoutWithTabsAndWidgets(id: $id, input: $input) { id }
}
```

Success is verified by checking that the returned nested `id` equals the requested `layout_id`. On success, the draft replaces the persisted layout and the visible tabs, geometry is cleared, editing is disabled, and pending operations are resolved. Before persisting, the state computes `selectedTab` after sync, cancel, and draft load so that `#<tabId>` URLs select the intended tab even when no tab has been clicked yet.

```mermaid
flowchart TD
    Edit["User edits draft tabs and widgets"] --> Selected["Derive selectedTab from route hash"]
    Selected --> ClickSave["Click Save"]
    ClickSave --> Input["bulk_layout_input(draft_name, draft_type, draft_tabs)"]
    Input --> Body["Single UpdatePageLayoutWithTabsAndWidgets payload"]
    Body --> Server["run_bulk_save(token, layout_id, input)"]
    Server --> Verify{"response.id == layout_id?"}
    Verify -->|Yes| Replace["Set persisted = draft<br/>Clear geometries<br/>Exit edit mode"]
    Verify -->|No| Error["SAVE_ERROR_LABEL"]
```

**Diagram sources**
- [dashboard.rs:1217-1235](file://rust/crates/front-app/src/dashboard.rs#L1217-L1235)
- [dashboard.rs:1293-1334](file://rust/crates/front-app/src/dashboard.rs#L1293-L1334)
- [dashboard.rs:767-770](file://rust/crates/front-app/src/dashboard.rs#L767-L770)
- [dashboard.rs:485-492](file://rust/crates/front-app/src/dashboard.rs#L485-L492)

**Section sources**
- [dashboard.rs:485-492](file://rust/crates/front-app/src/dashboard.rs#L485-L492)
- [dashboard.rs:767-770](file://rust/crates/front-app/src/dashboard.rs#L767-L770)
- [dashboard.rs:1217-1235](file://rust/crates/front-app/src/dashboard.rs#L1217-L1235)
- [dashboard.rs:1293-1334](file://rust/crates/front-app/src/dashboard.rs#L1293-L1334)
- [dashboard.rs:637](file://rust/crates/front-app/src/dashboard.rs#L637)
- [dashboard.rs:956-970](file://rust/crates/front-app/src/dashboard.rs#L956-L970)
- [routes-bulk-save-port-2026-12-02.json:1-78](file://rust/parity/dashboards/routes-bulk-save-port-2026-12-02.json#L1-L78)
- [edit-nudge-index-bulksave2-2026-12-02.json:1-7](file://rust/parity/dashboards/edit-nudge-index-bulksave2-2026-12-02.json#L1-L7)
- [edit-nudge-index-bulksave4-2026-12-02.json:1-7](file://rust/parity/dashboards/edit-nudge-index-bulksave4-2026-12-02.json#L1-L7)

### Broken save dispatch fixed
Two defects were identified by parity probes:

1. Save ran inside `spawn_scoped`, which owned the reactive future created by the click handler. The network request could be dropped before reaching the wire. The fix uses `crate::app::spawn_detached` for the actual save chain, preserving `spawn_scoped` for the host test build under the same conditional compilation block.

2. `operation_name(query)` parsed the whitespace-split tokens incorrectly and returned the whole second token, sending a body like `operationName: "UpdatePageLayoutWidget($id:"`. The server responded with `Unknown operation named ...`. The fix makes every mutation document’s operation name match its parsed form.

Evidence includes:

- Before defect 1: edit mode remained after clicking Save, zero mutations, header stayed visible.
- After defect 1 but before defect 2: mutations reached the wire, but validation failed; the app showed `Could not save the dashboard layout.`
- After both fixes: mutations carry the correct `operationName`, edit mode clears cleanly, and saved changes persist.

Tests pin derived names for all six mutation documents by comparing `operation_name(query)` against explicit strings such as `UpdatePageLayoutWidget` and `DestroyPageLayoutWidget`.

**Section sources**
- [dashboard.rs:1194-1223](file://rust/crates/front-app/src/dashboard.rs#L1194-L1223)
- [dashboard.rs:1358-1366](file://rust/crates/front-app/src/dashboard.rs#L1358-L1366)
- [dashboard.rs:3378-L3390](file://rust/crates/front-app/src/dashboard.rs#L3378-L3390)
- [UI_PARITY.md:5621-5640](file://rust/UI_PARITY.md#L5621-L5640)

## Architecture Overview
The runtime workflow combines frontend state, an overflow-aware measurement-driven tab strip, a 12-column CSS grid, a Leptos component hierarchy, and a single-request layout mutation.

```mermaid
graph LR
    Client["Browser"] --> RouteHandler["Dashboard page state"]
    RouteHandler --> QueryCore["FindManyDashboards"]
    RouteHandler --> QueryMetadata["FindOnePageLayout"]
    RouteHandler --> ViewComponent["DashboardEditActions + tabs/grid"]
    ViewComponent --> GridState["DashboardEditState"]
    GridState --> MeasureStrip["mirror_ref + calculate_visible_tab_count"]
    MeasureStrip --> VisibleTabs["Visible buttons"]
    VisibleTabs --> MorePopover["More popover for hidden tabs"]
    GridState --> Pickers["Widget picker"]
    GridState --> DragResize["GridInteraction / interacted_geometry"]
    GridState --> Bulk["bulk_layout_input"]
    Bulk --> Mutations["UpdatePageLayoutWithTabsAndWidgets"]
    Mutations --> Server["metadata/core GraphQL endpoints"]
```

**Diagram sources**
- [dashboard.rs:2032-2089](file://rust/crates/front-app/src/dashboard.rs#L2032-L2089)
- [dashboard.rs:1293-1334](file://rust/crates/front-app/src/dashboard.rs#L1293-L1334)
- [dashboard.rs:1798-1837](file://rust/crates/front-app/src/dashboard.rs#L1798-L1837)
- [dashboard.rs:2171-L2259](file://rust/crates/front-app/src/dashboard.rs#L2171-L2259)

**Section sources**
- [dashboard.rs:770-892](file://rust/crates/front-app/src/dashboard.rs#L770-L892)
- [dashboard.rs:2100-L2259](file://rust/crates/front-app/src/dashboard.rs#L2100-L2259)

## Detailed Component Analysis

### DashboardEditActions
The action bar switches between:

- Idle: one “Edit” button.
- Editing: “Save” and “Cancel”.
- Saving: “Save” disabled.

It uses tooltips with labels and content matching `ACTION_*_LABEL`/`ACTION_*_TOKEN` constants. There is no ownership check or permission predicate here; visibility depends only on the surrounding layout type check performed by the parent view.

**Section sources**
- [dashboard.rs:1807-L1893](file://rust/crates/front-app/src/dashboard.rs#L1807-L1893)
- [dashboard.rs:77-L88](file://rust/crates/front-app/src/dashboard.rs#L77-L88)
- [dashboard.rs:3472-L3505](file://rust/crates/front-app/src/dashboard.rs#L3472-L3505)

### Tab bar and strip alignment
The strip renders tab elements with classes expected by parity, adds the `.page-layout-tab-new` add-tab control during editing, and follows reference rules around `--tab-list-row-height`, cursor behavior, active underline, and minimum sizing. The parity section records exact upstream source locations for tab-gap, tab height, horizontal padding, container overflow, indicator styling, and tab sizing.

**Section sources**
- [dashboard.rs:1760-L1805](file://rust/crates/front-app/src/dashboard.rs#L1760-L1805)
- [dashboard.css:240-L320](file://rust/crates/front-app/assets/dashboard.css#L240-L320)
- [UI_PARITY.md:5566-L5640](file://rust/UI_PARITY.md#L5566-L5640)

### Grid layout
The grid uses a CSS Grid layout with:

- `grid-template-columns: repeat(12, minmax(0, 1fr))`
- `grid-auto-rows: 55px`
- Column/row gaps sourced from theme spacing
- Relative positioning
- Z-index elevation during drag

Widget cards inherit a common widget class and can apply secondary background, header-less layouts, and a header bar containing a title and optional actions.

**Section sources**
- [dashboard.css:18-L33](file://rust/crates/front-app/assets/dashboard.css#L18-L33)
- [dashboard.css:65-L164](file://rust/crates/front-app/assets/dashboard.css#L65-L164)
- [dashboard.rs:69-L74](file://rust/crates/front-app/src/dashboard.rs#L69-L74)

## Dependency Analysis
The primary internal dependencies are:

- `front_core` for the GraphQL client, endpoint configuration, object metadata projection, and page-title computation.
- `front_ui` for reusable UI primitives: buttons, icons, tooltips, skeletons, and Popover.
- The front-app `record_empty_state` module for `AnimatedPlaceholder`.
- The crate-local `records::WorkspaceMetadata` for object lookup.
- The Rust `serde_json` module for building layout mutations and parsed responses.

External contracts used directly in this file:

| Contract | Direction | Used for |
|---|---:|---|
| Core GraphQL API | Outbound | `FindManyDashboards` |
| Metadata GraphQL API | Outbound | `FindOnePageLayout` and layout mutations |
| Shared UI primitives | Outbound | Button, Tooltip, Icon, Skeleton, Popover |
| Shared placeholder | Outbound | Empty-state visualization |

There are no circular imports within the analyzed scope. The heavy integration point is GraphQL, and the parity risk centers on operation names, payload shapes, and server-side mutation handling.

```mermaid
graph TB
    DashboardRs["dashboard.rs"] --> FrontCoreClient["front_core::client"]
    DashboardRs --> FrontUi["front_ui components"]
    DashboardRs --> AppRecords["crate records / WorkspaceMetadata"]
    DashboardRs --> RecordEmptyState["crate record_empty_state"]
    DashboardRs --> SerdeJson["serde_json"]
```

**Diagram sources**
- [dashboard.rs:1-L12](file://rust/crates/front-app/src/dashboard.rs#L1-L12)
- [dashboard.rs:29-L37](file://rust/crates/front-app/src/dashboard.rs#L29-L37)

**Section sources**
- [dashboard.rs:1-L37](file://rust/crates/front-app/src/dashboard.rs#L1-L37)

## Performance Considerations
The dominant cost is not the widget rendering itself but the two GraphQL reads during load, the real-time measurement work behind the tab strip, and the single layout mutation on save:

- Initial load performs a core query for the dashboard record and a metadata query for its page layout.
- The tab strip measures all tab widths, the measure list, the More indicator, and the add-tab button in a requestAnimationFrame, then recalculates visible counts on change and resize.
- Save serializes the full draft layout into one `UpdatePageLayoutWithTabsAndWidgets` request rather than issuing many incremental mutations.
- Layout diff complexity is proportional to persisted tabs and widgets: removing missing widgets and tabs is done with linear scans, and creating/updating widgets compares fields after mapping persisted tabs to draft positions.

Recommended areas for attention are:

- Avoid unnecessary recomputation of visible tab counts if large dashboards grow beyond browser layout budgets.
- Keep the grid row budget reasonable; increasing `GRID_MIN_ROWS` or `GRID_BUFFER_ROWS` increases overlay cell calculations and redraw work.
- Validate POST payloads exceeding typical capture limits; the parity harness caps captured POST bodies at `PARITY_POST_DATA_LIMIT`, currently defaulting to 3000 bytes.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Edit button does not appear
Check whether the loaded layout has type `DASHBOARD`. The header is only rendered when `layout.layout_type == DASHBOARD_TYPE`.

**Section sources**
- [dashboard.rs:2127-L2140](file://rust/crates/front-app/src/dashboard.rs#L2127-L2140)

### Clicking Edit has no effect
Verify `state.editing` becomes true after clicking “Edit”, and that subsequent headers show “Save” and “Cancel”. Tests assert that idle mode contains the edit button text, that editing mode contains both save and cancel texts, and that save disables the save button.

**Section sources**
- [dashboard.rs:3472-L3505](file://rust/crates/front-app/src/dashboard.rs#L3472-L3505)

### Widget picker defaults are wrong
Use `widget_size` for the affected widget type and configuration. For graphs, remember that type-level defaults may be overridden by configuration: pie charts default to 4×4, line charts to 6×10, aggregate charts to 2×2, and bar charts to 6×6, while iFrame defaults to 6×6.

**Section sources**
- [dashboard.rs:311-L336](file://rust/crates/front-app/src/dashboard.rs#L311-L336)
- [dashboard.rs:3114-L3123](file://rust/crates/front-app/src/dashboard.rs#L3114-L3123)

### Dragging does not snap correctly
Confirm that pointer events are dispatched near the `.drag-handle`, that `.react-draggable-dragging` appears, and that grid-line attributes change on the moving `react-grid-item`. The drag, hit, net, and stack probes capture element states and styles around grip interaction.

**Section sources**
- [probe-dashedit-drag.mjs:1-L112](file://rust/tools/probe-dashedit-drag.mjs#L1-L112)
- [probe-dashedit-hit.mjs:1-L110](file://rust/tools/probe-dashedit-hit.mjs#L1-L110)
- [probe-dashedit-stack.mjs:1-L58](file://rust/tools/probe-dashedit-stack.mjs#L1-L58)

### Resize handles are missing or invisible
After hovering a widget in edit mode, inspect `.widget-card-resize-handle` nodes. Expect eight axes. Tests assert that the edited grid item contains resize handles equal to `RESIZE_HANDLE_AXES.len()`.

**Section sources**
- [dashboard.rs:3437-L3449](file://rust/crates/front-app/src/dashboard.rs#L3437-L3449)

### Tab strip does not show More overflow
Inspect the offscreen `.page-layout-tab-measure` tree and verify that measured widths exist for tabs and the More indicator. Visible tab count is based on the container width, tab widths, the More button width, the add-tab width, and padding. If the visible window shrinks below the number of tabs, hidden tabs should appear in the More popover instead.

**Section sources**
- [dashboard.rs:1798-L1837](file://rust/crates/front-app/src/dashboard.rs#L1798-L1837)
- [dashboard.rs:1872-L1907](file://rust/crates/front-app/src/dashboard.rs#L1872-L1907)
- [dashboard.rs:2032-L2089](file://rust/crates/front-app/src/dashboard.rs#L2032-L2089)
- [dashboard.css:273-L293](file://rust/crates/front-app/assets/dashboard.css#L273-L293)

### Arrow-key navigation behaves unexpectedly
Make sure a modifier is not pressed and that the active element is inside a `[role=tablist]`. Unhandled modifiers return early without stealing focus; only pure ArrowRight, ArrowLeft, Home, and End move focus. The navigation stops inside the enabled set but loops at boundaries when wrapping. Tests assert behavior for ArrowRight, Enter, End, ArrowLeft, and Home across reference and port fixtures.

**Section sources**
- [dashboard.rs:1984-L1993](file://rust/crates/front-app/src/dashboard.rs#L1984-L1993)
- [dashboard.rs:1759-L1796](file://rust/crates/front-app/src/dashboard.rs#L1759-L1796)
- [routes-tabs-keys-reference-2026-12-02.json:5-L61](file://rust/parity/dashboards/routes-tabs-keys-reference-2026-12-02.json#L5-L61)

### Save does not reach the server
For the refactor that sends a single bulk layout mutation, confirm that Save builds `bulk_layout_input` from the full draft and passes it to `run_bulk_save`. Inspect the payload for `name`, `type`, and `tabs`; check that each tab has `id`, `title`, `position`, `layoutMode`, and `widgets`, and that each widget carries its id, tab id, type, configuration, and position. The parity harness captures the bulk-save route up to the POST data limit.

**Section sources**
- [dashboard.rs:1217-L1235](file://rust/crates/front-app/src/dashboard.rs#L1217-L1235)
- [dashboard.rs:1293-L1334](file://rust/crates/front-app/src/dashboard.rs#L1293-L1334)
- [capture-dashboard-edit.mjs:1-L200](file://rust/tools/capture-dashboard-edit.mjs#L1-L200)
- [routes-bulk-save-port-2026-12-02.json:1-L78](file://rust/parity/dashboards/routes-bulk-save-port-2026-12-02.json#L1-L78)

### Wire network activity should be inspected
For mutation requests and failures, use `probe-dashedit-net.mjs`. It enables CDP network recording, clicks Edit, drags, triggers save, and logs request payloads and console output.

**Section sources**
- [probe-dashedit-net.mjs:1-L95](file://rust/tools/probe-dashedit-net.mjs#L1-L95)

### Known operation name defects still appear
If the server replies that an operation name is unknown, confirm the mutation text and `operationName` are consistent. The fix pins each mutation document’s derived operation name against a literal value.

**Section sources**
- [dashboard.rs:1358-L1366](file://rust/crates/front-app/src/dashboard.rs#L1358-L1366)
- [dashboard.rs:3378-L3390](file://rust/crates/front-app/src/dashboard.rs#L3378-L3390)
- [UI_PARITY.md:5633-L5640](file://rust/UI_PARITY.md#L5633-L5640)

## Parity Evidence

### Two-sided CDP captures
The CDP trace entry at `rust/parity/dashboards/routes-final.json` defines a final route under the same path used by the port: `/object/dashboard/7a7a0000-0000-4000-8000-800000000021`. The steps wait for the tab list, measure tab strip CSS, capture a screenshot, click “Edit”, assert presence of new-tab and tab-order selectors, hover a card, inspect drag handles, check remove affordance, then click “Cancel”.

This evidence exercises:

- Load settling.
- Tab list CSS.
- Active tab underline measurement.
- “Edit” button click.
- `.page-layout-tab-new` presence.
- Drag handle presence.
- Resize handle geometry and cursor state.
- Widget card border/background and hover state.
- Cancel button and post-cancel cleanup.

The parity directory naming convention also includes committed snapshot metadata such as `edit-nudge-index-committed.json`, pointing a populated layout capture to a relative JSON artifact.

**Section sources**
- [routes-final.json:1-L110](file://rust/parity/dashboards/routes-final.json#L1-L110)
- [edit-nudge-index-committed.json:1-L7](file://rust/parity/dashboards/edit-nudge-index-committed.json#L1-L7)

### Tab-strip navigation fixtures
The new routes fixtures pinned for the tab strip and bulk-save refactor are:

| Fixture | Purpose |
|---|---|
| `routes-tabs-keys-reference-2026-12-02.json` | Reference-side tab navigation capturing tablist role, orientation, tabindex, and keystroke results for ArrowRight, Enter, End, ArrowLeft, and Home. |
| `routes-tabs-keys-port-2026-12-02.json` | Port-side equivalent including URL hash, focus position, tab text/tabindex/select status, and panel text before and after editing. |
| `routes-tabs-narrow-port-2026-12-02.json` | Narrow viewport representation of the tab strip. |
| `routes-tabs-overflow-after-2026-12-02.json` | Overflow state after creating additional tabs. |
| `routes-tabs-overflow-port-2026-12-02.json` | Port-side overflow capture exercised by repeated Add-tab clicks. |
| `routes-bulk-save-port-2026-12-02.json` | Single-path dashboard edit and save sequence exercising tab addition, widget picking, and Save, with route name `bulk-save`. |
| `edit-nudge-index-bulksave2-2026-12-02.json` | Payload anchor for the second bulk-save capture. |
| `edit-nudge-index-bulksave4-2026-12-02.json` | Payload anchor for the fourth bulk-save capture. |

These fixtures confirm the new single-request save surface and the narrowed/overflow states of the overflow-aware tab strip.

**Section sources**
- [routes-tabs-keys-reference-2026-12-02.json:1-L61](file://rust/parity/dashboards/routes-tabs-keys-reference-2026-12-02.json#L1-L61)
- [routes-tabs-keys-port-2026-12-02.json:1-L60](file://rust/parity/dashboards/routes-tabs-keys-port-2026-12-02.json#L1-L60)
- [routes-bulk-save-port-2026-12-02.json:1-L78](file://rust/parity/dashboards/routes-bulk-save-port-2026-12-02.json#L1-L78)

### Seven probe helpers
| File | Purpose |
|---|---|
| `probe-dashedit-click.mjs` | Opens the dashboard URL, clicks “Edit”, and asserts edit-mode DOM flags, grid attribute names, item counts, picker state, and tab-list presence. |
| `probe-dashedit-drag.mjs` | Simulates mouse-down, movement, and release over a drag handle; reports event order, dragging state, grid-style lines, and placeholder presence. |
| `probe-dashedit-hit.mjs` | Validates hit-testing around `.drag-handle`, overlay pointer-events, z-index, and drag state transitions. |
| `probe-dashedit-net.mjs` | Enables CDP network logging, runs an editable drag, then checks mutations, failures, and console messages. |
| `probe-dashedit-save.mjs` | Performs a direct GraphQL `updatePageLayoutWidget` mutation with a known widget ID and payload, verifies response status/body, and inspects localStorage. |
| `probe-dashedit-stack.mjs` | Measures z-index, pointer-events, and hit outcomes for card center, left edge, header, grip, resize handles, and remove overlay. |
| `probe-dashedit-zorder.mjs` | Inspects absolute-positioned children, canvas/SVG stacking, and handle hit targets within a widget card. |

**Section sources**
- [probe-dashedit-click.mjs:1-L58](file://rust/tools/probe-dashedit-click.mjs#L1-L58)
- [probe-dashedit-drag.mjs:1-L112](file://rust/tools/probe-dashedit-drag.mjs#L1-L112)
- [probe-dashedit-hit.mjs:1-L110](file://rust/tools/probe-dashedit-hit.mjs#L1-L110)
- [probe-dashedit-net.mjs:1-L95](file://rust/tools/probe-dashedit-net.mjs#L1-L95)
- [probe-dashedit-save.mjs:1-L51](file://rust/tools/probe-dashedit-save.mjs#L1-L51)
- [probe-dashedit-stack.mjs:1-L58](file://rust/tools/probe-dashedit-stack.mjs#L1-L58)
- [probe-dashedit-zorder.mjs:1-L38](file://rust/tools/probe-dashedit-zorder.mjs#L1-L38)

### Open tasks and reference authority
The dashboards section of `rust/UI_PARITY.md` explains why the reference leg is source-based rather than pure pixel-captures: the live Twenty workspace has no `DASHBOARD` page layout, dashboard root fields are unavailable, and probing only returns empty or unrelated surfaces. The parity analysis therefore pins implementation claims to upstream source paths.

The section also tracks open items across UI parity and lists remaining dashboard-related work, noting that ten open tasks remain tracked in the overall UI parity document for this lane.

**Section sources**
- [UI_PARITY.md:5554-L5640](file://rust/UI_PARITY.md#L5554-L5640)

## Conclusion
The dashboard editor surface in `dashboard.rs` implements a complete edit mode built around a 12-column grid, configurable widgets, a rich set of interaction affordances, and a single-request bulk layout mutation. Its tab strip is now an overflow-aware control list: tabs are measured in an offscreen mirror, the visible count comes from `visible_tab_count`, hidden tabs surface through a More popover, and arrow keys navigate within `role=tablist` without escaping the strip. Persistence now sends the entire draft layout to one `updatePageLayoutWithTabsAndWidgets` mutation rather than many per-operation mutations.

Importantly, it correctly models:

- Grid geometry with documented constants.
- A widget picker supporting charts, iFrame, and Rich Text with explicit default sizes.
- An overflow-aware tab strip with mirror measurement, visible-window calculation, and a More popover.
- Keyboard focus movement confined to the tab strip with Stop/Enter/Snake modifier rules and Wrap behavior.
- A single-request bulk save using `bulk_layout_input` and `run_bulk_save`, with server-assigned uuid-shaped draft ids under the prefix used by `draft_uuid`.
- Draft id generation verified to be unique and UUID-shaped.
- Route-selected tab resolution reading the current selected tab after sync/cancel/draft load.
- Drag-and-drop repositioning driven by `GridInteraction` and snapped by `interacted_geometry`.
- Eight-axis resizing through `.widget-card-resize-handle` and `ResizeAxis`.
- Widget removal and layout-operation diffing to `LayoutOp`.
- Shared placeholder rendering through `AnimatedPlaceholder`.
- CSS under `dashboard.css`.
- Route, bulk-save, narrow, and overflow tab fixtures pinning the new wire behavior.

Where requirements diverge from implementation, the current code does not restrict the “Edit” button to owners of the dashboard widget with write permission. It gates the header on the layout type being `DASHBOARD`. Any further permission gating should be implemented outside this component’s presentation layer or integrated with owner-widget permissions earlier in the fetch pipeline.

[No sources needed since this section summarizes without analyzing specific files]