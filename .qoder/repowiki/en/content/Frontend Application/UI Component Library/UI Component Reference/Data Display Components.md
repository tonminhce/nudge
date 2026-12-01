# Data Display Components

<cite>
**Referenced Files in This Document**
- [table.rs](file://rust/crates/front-ui/src/components/table.rs)
- [list_item.rs](file://rust/crates/front-ui/src/components/list_item.rs)
- [collapsible.rs](file://rust/crates/front-ui/src/components/collapsible.rs)
- [citations.rs](file://rust/crates/front-ui/src/components/citations.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Accessibility Guide](#accessibility-guide)
9. [Leptos Usage Examples](#leptos-usage-examples)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction
This document explains the data presentation components used in the project: Table, ListItem, Collapsible, and Citations. It focuses on how these components bind data, support sorting, filtering, selection, pagination-style windowing, virtualization, expandable rows, nested data handling, accessibility, and efficient rendering through Leptos signals and callbacks.

The Table component implements a server-driven record table with fixed-height row virtualization, selectable rows, sort column indicators, custom cell rendering, and pagination-ready slot allocation. ListItem renders accessible list items that can act as links or buttons. Collapsible manages an expanded state for toggling content visibility with ARIA attributes. Citations is not a UI component itself; it is a metadata contract asserting where the corresponding upstream Twenty UI styles are sourced from.

## Project Structure
The relevant source lives under the Rust frontend crates:

- `rust/crates/front-ui/src/components/table.rs` — Table primitives and virtualized record table.
- `rust/crates/front-ui/src/components/list_item.rs` — Accessible ListItem component.
- `rust/crates/front-ui/src/components/collapsible.rs` — Trigger/content collapsible region.
- `rust/crates/front-ui/src/components/citations.rs` — Upstream Twenty UI class contracts for Visual Parity.
- `rust/crates/front-app/src/record_index.rs` — Application-level record page demonstrating large dataset handling, view-type switching to Table, query construction, sorting, filtering, and pagination flow.

```mermaid
graph TB
    subgraph "Frontend UI Library"
        T["Table Components<br/>Virtual Rows + Selection"]
        L["ListItem<br/>Action Rows"]
        C["Collapsible<br/>Expand Regions"]
        I["Citations<br/>Twenty UI Contracts"]
    end

    subgraph "Application Page"
        RI["RecordIndex<br/>Queries, Sort, Filter, Pagination"]
    end

    RI --> T
    RI --> L
    RI --> C
    I -. "Parity Assertion Only" .-> T
```

**Diagram sources**
- [table.rs:1-200](file://rust/crates/front-ui/src/components/table.rs#L1-L200)
- [list_item.rs:1-154](file://rust/crates/front-ui/src/components/list_item.rs#L1-L154)
- [collapsible.rs:1-144](file://rust/crates/front-ui/src/components/collapsible.rs#L1-L144)
- [citations.rs:1-107](file://rust/crates/front-ui/src/components/citations.rs#L1-L107)
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)

**Section sources**
- [table.rs:1-60](file://rust/crates/front-ui/src/components/table.rs#L1-L60)
- [list_item.rs:1-40](file://rust/crates/front-ui/src/components/list_item.rs#L1-L40)
- [collapsible.rs:1-40](file://rust/crates/front-ui/src/components/collapsible.rs#L1-L40)
- [citations.rs:1-50](file://rust/crates/front-ui/src/components/citations.rs#L1-L50)
- [record_index.rs:1-120](file://rust/crates/front-app/src/record_index.rs#L1-L120)

## Core Components

### Table Virtualization Constants and Layout
The Table layer defines the virtualization strategy:

| Symbol | Meaning | Value |
|---|---|---:|
| `ROW_SLOT_COUNT` | Number of visible rows rendered in memory | 240 |
| `RECORDS_PER_PAGE` | Logical page size constant | 10 |
| `OVERSCAN_PAGES` | Extra buffer pages around the viewport | 7 |
| `ROW_HEIGHT` | Fixed pixel height per row | 32 |
| `COLUMN_MIN_WIDTH` | Minimum column width in pixels | 104 |
| `CHECKBOX_COLUMN_WIDTH` | Checkbox column width | 32 |
| `TABLE_HORIZONTAL_CELL_MARGIN` | Header inline margin | 8 |
| `TABLE_HORIZONTAL_CELL_PADDING` | Cell horizontal padding | 8 |

Virtualization works by computing a slot window from scroll position rather than rendering all rows. The visible area uses 240 slots; the overscan adds several pages before the first and after the last visible slot so scrolling feels smooth. Rows are positioned with `transform: translateY` at a fixed 32px spacing, while the body container gets a total height proportional to the number of records.

Key responsibilities:

- `allocate_row_slots`: Compute the starting row index and slot count based on scroll offset.
- `row_offset_y`: Translate a row index into pixels using the fixed row height.
- `total_content_height`: Calculate the scrollable content height for empty space under the last row.

Complexity:

- Slot allocation is O(1) math.
- Row rendering is O(slot_count), independent of the full dataset.
- Column layout is O(columns).

Selection and interactivity do not affect the asymptotic cost because they operate within the slot window and rely on stored IDs.

**Section sources**
- [table.rs:11-45](file://rust/crates/front-ui/src/components/table.rs#L11-L45)
- [table.rs:175-198](file://rust/crates/front-ui/src/components/table.rs#L175-L198)
- [table.rs:330-367](file://rust/crates/front-ui/src/components/table.rs#L330-L367)
- [table.rs:390-438](file://rust/crates/front-ui/src/components/table.rs#L390-L438)

### Data Model Types

| Type | Purpose | Important Fields |
|---|---|---|
| `TableColumn` | Defines a table column | `key`, `label`, `width` |
| `TableRow` | Holds one record's id and cell values | `id`, `cells: Vec<Value>` |
| `SlotWindow` | Defines which rows should be rendered | `first_row_index`, `slot_count` |

`TableColumn::new` defaults each column width to `COLUMN_MIN_WIDTH`. `TableRow::new` stores the globally unique row identifier and the JSON value for each cell. Values are intentionally generic: booleans, numbers, strings, nested objects, arrays, or null. This design lets downstream components display simple text or render complex content with a custom `render_cell` callback.

**Section sources**
- [table.rs:61-90](file://rust/crates/front-ui/src/components/table.rs#L61-L90)

### TableHeaderCell
Renders a table header `<th>` with optional sortable behavior.

Public props:

| Prop | Type | Default | Behavior |
|---|---|---|---|
| `column` | `TableColumn` | required | Supplies column key, label, and width |
| `on_sort` | `Callback<String>` | None | Called with the active column key |
| `sortable` | `bool` | false | Makes the header render a clickable button when sorting is available |
| `sort_active` | `bool` | false | Highlights the active sort column |
| `sort_ascending` | `bool` | false | Sets `aria-sort="ascending"` or `"descending"` when active |

Accessibility features:

- `aria-sort` reflects ascending, descending, or no sort direction.
- When sortable, a button contains the label and invokes `on_sort`.
- Column identity goes into `data-column-key`.

```mermaid
flowchart TD
    Start(["Render header"]) --> CheckSort["Is column sortable?"]
    CheckSort -->|"No"| PlainLabel["Render label in th"]
    CheckSort -->|"Yes"| Button["Render sort button"]
    PlainLabel --> ARIA["Apply aria-sort"]
    Button --> ClickHandler["onClick(key)"]
    Button --> ARIA
    ARIA --> End(["Done"])
    ClickHandler --> End
```

**Diagram sources**
- [table.rs:91-145](file://rust/crates/front-ui/src/components/table.rs#L91-L145)

**Section sources**
- [table.rs:91-145](file://rust/crates/front-ui/src/components/table.rs#L91-L145)

### TableRowSkeleton
Renders placeholder rows at their correct virtual positions. It is used for slots whose row exceeds the available dataset, such as initial load or sparse buffers.

Props:

| Prop | Type | Default | Description |
|---|---|---|---|
| `row_index` | `usize` | required | Position used for `transform: translateY` |
| `columns` | `Vec<TableColumn>` | required | Widths and column identities |
| `selected` | `bool` | false | Adds selected row styling |
| `checkbox` | `bool` | false | Renders the checkbox cell |

It outputs `role="row"` semantics via the `<tr>`, assigns `data-row-slot`, applies `t-table-row-selected` when requested, and positions each row using `row_offset_y`.

**Section sources**
- [table.rs:147-200](file://rust/crates/front-ui/src/components/table.rs#L147-L200)

### TableDataRow
Renders a single virtualized data row. It supports selection, optional checkbox cells, click interactions, keyboard activation, and custom cell rendering.

Props:

| Prop | Type | Default | Description |
|---|---|---|---|
| `row_index` | `usize` | required | Index within the slot window |
| `row` | `TableRow` | required | Unique row id and cell values |
| `columns` | `Vec<TableColumn>` | required | Column definitions |
| `selected` | `bool` | false | Marks this row as selected |
| `checkbox` | `bool` | false | Adds a checkbox cell |
| `interactive` | `bool` | false | Enables keyboard and click behaviors |
| `on_select` | `Callback<(String, bool)>` | None | Fired when checkbox changes |
| `on_row_click` | `Callback<String>` | None | Fired when row is clicked or activated |
| `render_cell` | `Callback<(usize, usize, Value), AnyView>` | None | Custom cell renderer |

Important behaviors:

- Each cell either uses `render_cell` if supplied, otherwise falls back to `display_value`.
- `display_value` serializes JSON `Value` types to a readable string.
- The checkbox stops event propagation from bubbling into the row click handler.
- `tabindex="0"` and `Enter` key handling make interactive rows reachable and activatable.
- `aria-selected` is set when the row is selected.
- `data-row-id` exposes the underlying record id.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Row as "TableDataRow"
    participant Cell as "Custom Renderer"
    participant Parent as "Parent"

    User->>Row: Click row or press Enter
    Row-->>Parent: on_row_click(row.id)

    User->>Checkbox: Change checkbox
    Checkbox-->>Row: Stop propagation
    Row-->>Parent: on_select((id, checked))

    note over Row,Cell: For each column:
    Row->>Cell: render_cell?(column_index, value)
    Cell-->>Row: Custom view
    alt No custom renderer
        Row->>Row: display_value(value)
    end
```

**Diagram sources**
- [table.rs:201-290](file://rust/crates/front-ui/src/components/table.rs#L201-L290)
- [table.rs:292-320](file://rust/crates/front-ui/src/components/table.rs#L292-L320)

**Section sources**
- [table.rs:201-320](file://rust/crates/front-ui/src/components/table.rs#L201-L320)
- [table.rs:292-320](file://rust/crates/front-ui/src/components/table.rs#L292-L320)

### RecordTable
The primary data-bound table component that orchestrates headers, virtual rows, selection, sorting indicators, and custom cell rendering.

Props:

| Prop | Type | Default | Description |
|---|---|---|---|
| `columns` | `Vec<TableColumn>` | required | Column schema |
| `total_rows` | `usize` | required | Total dataset size for scroll sizing |
| `scroll_top` | `usize` | 0 | Current scroll position passed from parent |
| `checkbox_column` | `bool` | false | Add a leftmost selection column |
| `data` | `Option<Vec<TableRow>>` | None | Available rows for the current window |
| `selected_ids` | `BTreeSet<String>` | Empty set | Checked row identifiers |
| `on_select` | `Callback<(String, bool)>` | None | Row selection changes |
| `on_row_click` | `Callback<String>` | None | Row click activates navigation or details |
| `on_sort` | `Callback<String>` | None | Sort column changed |
| `sort_column` | `Option<String>` | None | Currently sorted column key |
| `sort_ascending` | `bool` | false | Direction indicator |
| `render_cell` | `Callback<(usize, usize, Value), AnyView>` | None | Custom cell renderer |

Control flow:

1. Compute the slot window from `scroll_top` and `total_rows`.
2. Determine whether rows are interactive based on presence of `on_row_click`.
3. Render the header with sort-active styling and `aria-sort` for the active column.
4. Create one element per slot: real `TableDataRow` when row data exists, otherwise `TableRowSkeleton`.
5. Give `<tbody>` a computed block size equal to `total_rows * ROW_HEIGHT`.

```mermaid
flowchart TD
    Input["Receive columns, total_rows, scroll_top"] --> Window["Compute SlotWindow"]
    Window --> Head["Render Headers"]
    Window --> Body["For each slot"]
    Body --> HasData{"Row exists?"}
    HasData -->|"Yes"| DataRow["Render TableDataRow"]
    HasData -->|"No"| Skeleton["Render TableRowSkeleton"]
    DataRow --> Selectors["Check selection by stored ids"]
    DataRow --> CustomCells["Apply render_cell or fallback"]
    Head --> SortIndicators["Apply aria-sort for active column"]
    Skeleton --> Done["Return table DOM"]
    CustomCells --> Done
    Selectors --> Done
    SortIndicators --> Done
```

**Diagram sources**
- [table.rs:322-390](file://rust/crates/front-ui/src/components/table.rs#L322-L390)
- [table.rs:390-438](file://rust/crates/front-ui/src/components/table.rs#L390-L438)

**Section sources**
- [table.rs:322-438](file://rust/crates/front-ui/src/components/table.rs#L322-L438)

### ListItem
A focused list item component that can render as:

- Disabled action without link.
- Navigable `<a>` when `href` is provided.
- Interactive `<button>` otherwise.

Props:

| Prop | Type | Default | Description |
|---|---|---|---|
| `title` | `&'static str` | required | Primary label |
| `description` | `&'static str` | None | Optional secondary label |
| `href` | `Option<&'static str>` | None | Renders `<a>` |
| `selected` | `bool` | false | Sets selected state |
| `disabled` | `bool` | false | Disables interaction and sets aria-disabled |
| `on_click` | `Callback<MouseEvent>` | None | Handles user click when enabled |
| `class` | `&'static str` | None | Additional root class name |

Semantic structure:

- Root `<div role="row">` with `aria-selected` and `aria-disabled`.
- Inner cell `<div role="cell">`.
- Action spans when disabled; otherwise renders `<a>` or `<button>`.

Tests assert the HTML output for selected/disabled states, href behavior, and default row semantics.

**Section sources**
- [list_item.rs:12-100](file://rust/crates/front-ui/src/components/list_item.rs#L12-L100)
- [list_item.rs:102-154](file://rust/crates/front-ui/src/components/list_item.rs#L102-L154)

### Collapsible
Manages an exposed trigger and associated hidden content region. It binds both to a signal-controlled open state and an optional external callback.

Props:

| Prop | Type | Default | Description |
|---|---|---|---|
| `trigger` | `AnyView` | required | Expand/collapse trigger content |
| `content` | `AnyView` | required | Region shown when open |
| `open` | `Signal<bool>` | None | Controlled open state |
| `on_open_change` | `Callback<bool>` | None | Toggle callback receiving next state |
| `class` | `&'static str` | None | Root class |
| `id` | `&'static str` | None | Base id; auto-generated if omitted |

Accessibility:

- Trigger has `aria-expanded` reflecting the current state.
- Trigger has `aria-controls` pointing to content id.
- Content has `role="region"` and `aria-labelledby` pointing to trigger id.
- When closed, content is `hidden`.

The component stores two derived ids: `{base}-trigger` and `{base}-content`. If no `id` is supplied, it delegates to `next_dom_id("t-collapsible")`.

**Section sources**
- [collapsible.rs:7-104](file://rust/crates/front-ui/src/components/collapsible.rs#L7-L104)

### Citations
`Citations` is not a rendered component. It declares a `CLASS_CONTRACTS` table mapping UI components to their originating Twenty UI module paths and CSS classes, plus `TOKEN_SHEET_CONTRACT` pointing to theme sheets.

This file exists to enforce parity assertions in tests: every listed Twenty UI component must appear in the citation map, and citations must point inside `packages/twenty-ui/src/` or `packages/twenty-front/src/`.

Notable mappings include `RecordTable`, which documents the upstream constants for 32px row height, 104px minimum column width, and 240 row slots.

**Section sources**
- [citations.rs:1-107](file://rust/crates/front-ui/src/components/citations.rs#L1-L107)

## Architecture Overview

```mermaid
graph TB
    A["RecordIndex (front-app)"]
    B["RecordTable (front-ui)"]
    C["TableHeaderCell"]
    D["TableDataRow"]
    E["TableRowSkeleton"]
    F["ListItem"]
    G["Collapsible"]

    A --> B
    B --> C
    B --> D
    B --> E
    A --> F
    A --> G
```

- `RecordIndex` coordinates the application view model: metadata, view selection, filtering, ordering, loading, and pagination-like cursor-based queries.
- `RecordTable` presents the data model through columns, virtual rows, selection, sort indicators, and custom cell rendering.
- `ListItem` and `Collapsible` provide auxiliary row and region controls often used alongside tables, filters, side panels, or record details.

**Diagram sources**
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [table.rs:322-438](file://rust/crates/front-ui/src/components/table.rs#L322-L438)
- [list_item.rs:12-100](file://rust/crates/front-ui/src/components/list_item.rs#L12-L100)
- [collapsible.rs:7-104](file://rust/crates/front-ui/src/components/collapsible.rs#L7-L104)

## Detailed Component Analysis

### Table Component Analysis

#### Rendering Pipeline
The table does not render a row for every record. Instead, it computes a visible window and fills it with actual data rows or skeleton placeholders. This keeps DOM size bounded even when `total_rows` is very large.

Key characteristics:

- Virtualization window is driven by `scroll_top`, `ROW_HEIGHT`, and `OVERSCAN_PAGES`.
- Selected state uses a set of row ids supplied by the parent; this avoids embedding selection state in large datasets.
- Sorting is purely a UI contract: `on_sort` receives the active column key, but the actual sort order is implemented by the application layer.
- Cell content supports custom renderers keyed by row and column indices.

```mermaid
flowchart TD
    S["State Changes"] --> W["Recompute SlotWindow"]
    W --> R["Build Visible Rows"]
    R --> V{"Has Dataset Entry?"}
    V -->|"Yes"| DR["Render Real Row"]
    V -->|"No"| SK["Render Skeleton"]
    DR --> Sel["Evaluate Selected Id Set"]
    DR --> Cell["Invoke Custom Cell Renderer"]
    Sel --> Out["Mount View Fragment"]
    Cell --> Out
    SK --> Out
```

**Diagram sources**
- [table.rs:322-390](file://rust/crates/front-ui/src/components/table.rs#L322-L390)

**Section sources**
- [table.rs:322-438](file://rust/crates/front-ui/src/components/table.rs#L322-L438)

#### Selection Data Flow

```mermaid
sequenceDiagram
    participant UI as "User"
    participant CB as "Checkbox Input"
    participant RT as "RecordTable"
    participant DR as "TableDataRow"
    participant App as "Caller State"

    UI->>CB: Check or uncheck
    CB->>DR: Event propagated
    DR-->>RT: on_select((row_id, checked))
    RT-->>App: Selection callback updates parent BTreeSet
    App-->>RT: Pass updated selected_ids
    RT->>DR: Re-render row with new selected value
```

**Diagram sources**
- [table.rs:230-270](file://rust/crates/front-ui/src/components/table.rs#L230-L270)
- [table.rs:322-367](file://rust/crates/front-ui/src/components/table.rs#L322-L367)

**Section sources**
- [table.rs:201-290](file://rust/crates/front-ui/src/components/table.rs#L201-L290)
- [table.rs:322-367](file://rust/crates/front-ui/src/components/table.rs#L322-L367)

#### Sorting Contract

Sorting is declared by providing `on_sort`, `sort_column`, and optionally `sort_ascending`. The Table components propagate these into:

- Active header highlighting.
- `aria-sort` for screen readers.
- The sort button click callback.

Actual row ordering is performed upstream because the table owns only display state.

**Section sources**
- [table.rs:91-145](file://rust/crates/front-ui/src/components/table.rs#L91-L145)
- [table.rs:358-388](file://rust/crates/front-ui/src/components/table.rs#L358-L388)

### ListItem Component Analysis

ListItem composes a title and optional description, then chooses between three modes:

| Mode | Rendered Element | Accessibility Notes |
|---|---|---|
| Disabled | `<span aria-disabled="true">` | Not interactive |
| Link mode | `<a href="...">` with optional click callback | Natural navigation |
| Button mode | `<button type="button">` with optional click callback | Native focus and activation |

The root div expresses row semantics for assistive technologies that navigate structured lists. Tests validate class names, roles, ARIA flags, disabled behavior, link avoidance when disabled, and presence of a button without an href.

**Section sources**
- [list_item.rs:12-100](file://rust/crates/front-ui/src/components/list_item.rs#L12-L100)
- [list_item.rs:102-154](file://rust/crates/front-ui/src/components/list_item.rs#L102-L154)

### Collapsible Component Analysis

Collapsible separates visual concerns from control state:

- Controlled through `open`.
- Optionally notifies parents through `on_open_change`.
- Uses ARIA `expanded` and `controls` together with an `id`-based relationship to its region.
- Hides content with the `hidden` attribute when closed.

It is suitable for:

- Expanded detail sections inside list items.
- Nested data panels behind an expand trigger.
- Accordion-style groups where the parent manages individual open states.

**Section sources**
- [collapsible.rs:7-104](file://rust/crates/front-ui/src/components/collapsible.rs#L7-L104)

### Citations Contract Analysis

The citations module does not introduce UI logic. Its purpose is to connect Rust code to upstream Twenty UI implementation paths:

- `Button`, `Chip`, `Tag`, `Input`, `InputGroup`, `Select`, `Dialog`, `Tooltip`, `Tabs`, `Avatar`, `IconButton`, `Menu`, `SidePanel`, and `RecordTable` are mapped to upstream modules.
- The test enforces that every listed component appears in the map.
- Another test requires each path to start under `packages/twenty-ui/src/` or `packages/twenty-front/src/`.
- `RecordTable` explicitly maps to 32px row height, 104px minimum column width, and 240 row slots, matching the Table implementation’s constants.

This helps maintain long-term compatibility with the original Twenty UI design system.

**Section sources**
- [citations.rs:1-107](file://rust/crates/front-ui/src/components/citations.rs#L1-L107)

## Dependency Analysis

```mermaid
graph LR
    CU["components.rs"] --> CT["table.rs"]
    CU --> CL["list_item.rs"]
    CU --> CC["collapsible.rs"]
    CI["citations.rs"] -. "no runtime import" .-> CT

    FA["record_index.rs"] --> CT
    FA --> CL
    FA --> CC
```

Observations:

- `table.rs`, `list_item.rs`, and `collapsible.rs` are UI primitives exported by `front-ui`.
- `citations.rs` is metadata for parity tests and does not define runtime behavior.
- `record_index.rs` imports UI components and constructs queries, filters, sorts, views, and paging logic.
- Table virtualization constants deliberately match upstream Twenty UI parity expectations.

**Diagram sources**
- [citations.rs:1-30](file://rust/crates/front-ui/src/components/citations.rs#L1-L30)
- [record_index.rs:1-120](file://rust/crates/front-app/src/record_index.rs#L1-L120)

**Section sources**
- [citations.rs:1-107](file://rust/crates/front-ui/src/components/citations.rs#L1-L107)
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)

## Performance Considerations

### Virtualization Strategy
The table is optimized for large datasets:

- Fixed row height (`ROW_HEIGHT = 32`) makes scrolling math predictable.
- Only `ROW_SLOT_COUNT = 240` slots are mounted, regardless of `total_rows`.
- Overscan buffering avoids expensive re-layout during fast scrolls.
- The body uses a relative layout with absolute-like positioning through `translateY`.

Best practices:

- Always pass accurate `total_rows`; incorrect values break scroll height and slot boundaries.
- Keep `scroll_top` synchronized with the scrollable container in your parent component.
- Use `selected_ids` instead of storing selection in each row object.
- Provide stable row ids so `TableDataRow` can update efficiently across selections and renders.

### Cell Rendering Cost
Custom `render_cell` functions execute per visible row and column. Keep them cheap:

- Avoid heavy calculations inside the renderer.
- Precompute formatted values in your data pipeline when possible.
- Memoize computed views where appropriate.

### Filtering and Server-Side Queries
The application does not implement client-side filtering of the entire dataset for pagination-style tables. Instead, it builds filter rules, combines them, converts order/sort fields, and sends requests through the front-core query layer. This pushes filtering and ordering to the server, keeping the client focused on display and small windowed datasets.

### Memory Characteristics
- Memory usage scales with visible slots and columns, not total records.
- The `BTreeSet<String>` for selected ids scales with the number of selected rows.
- JSON `Value` cells hold serialized data, so nested structures are acceptable but larger payloads still increase memory and network transfer.

### Recommendations for Very Large Tables
- Combine table virtualization with server-side pagination or cursor paging.
- Debounce rapid sort/filter requests.
- Paginate or stream results when the backend supports cursors.
- Minimize expensive child components; use lightweight cell renderers.
- Avoid frequent recreation of large callback closures inside reactive scopes; lift shared callbacks out where practical.

[No sources needed since this section provides general guidance]

## Accessibility Guide

### Keyboard Navigation

| Component | Supported Interactions | Guidance |
|---|---|---|
| Sortable header | Click to sort | Provide focus style; screen readers announce sort direction via `aria-sort`. |
| Selectable row | Click or Enter | Enable `interactive=true` when you want keyboard activation. |
| Checkbox | Click and keyboard | Use the built-in checkbox cell when selection is supported. |
| Collapsible trigger | Click and focus activation | Connect it with `aria-expanded` and `aria-controls`. |
| ListItem link/button | Focus and activate | Avoid overriding default button/link behavior. |

#### Table Accessibility Details
- Sortable headers include `aria-sort`.
- Selected rows may include `aria-selected="true"`.
- Interactive rows receive `tabindex="0"`.
- Row click handlers also respond to the Enter key.

#### ListItem Accessibility Details
- Root carries `role="row"`.
- Cell wrapper carries `role="cell"`.
- Disabled items expose `aria-disabled`.
- Selected items expose `aria-selected`.

#### Collapsible Accessibility Details
- Trigger exposes `aria-expanded`.
- Trigger exposes `aria-controls`.
- Content is labeled by trigger id.
- Closed content is `hidden`.

### Screen Reader Support

Use these techniques when integrating these components into pages:

- Provide accessible table descriptions with a surrounding descriptive heading or caption-like text above the table.
- Announce dynamic filter changes and result counts separately from the grid, ideally in a live region outside the table.
- Keep column keys stable across sorts so assistive technology can infer relationships.
- Wrap collapsible panels with meaningful trigger labels describing what will open.
- For lists, ensure each `ListItem` clearly describes its action, especially when title and description are short.

### Structured Data Exploration Pattern

```mermaid
flowchart TD
    Header["Dataset Heading"] --> Filters["Filter Controls"]
    Filters --> Status["Result Count / Live Announcement"]
    Status --> Table["RecordTable"]
    Table --> RowClick["Open Detail Panel"]
    RowClick --> Details["Expanded Record Details"]
    Details --> Expandable["Collapsible Sections"]
```

- Place filters above the table and announce filter result changes.
- Use the table for tabular browsing and selection.
- Use collapsibles for deep data exploration within list or record details.
- Provide keyboard shortcuts where appropriate for common actions like “open selected row”.

**Section sources**
- [table.rs:91-145](file://rust/crates/front-ui/src/components/table.rs#L91-L145)
- [table.rs:230-270](file://rust/crates/front-ui/src/components/table.rs#L230-L270)
- [list_item.rs:12-100](file://rust/crates/front-ui/src/components/list_item.rs#L12-L100)
- [collapsible.rs:7-104](file://rust/crates/front-ui/src/components/collapsible.rs#L7-L104)

## Leptos Usage Examples

### Rendering a Dynamic Table
To render a dynamic dataset:

1. Load or subscribe to records through the application’s data layer.
2. Convert records into `Vec<TableRow>` with stable ids and JSON cell values.
3. Define `TableColumn`s matching those cell values.
4. Track `scroll_top` in your parent container and pass it to `RecordTable`.
5. Maintain a `BTreeSet<String>` for `selected_ids`.
6. Implement `on_row_click` for opening details or navigation.
7. Implement `on_sort` to update sorting and reload data.
8. Provide a `render_cell` function for non-textual cell values.

Efficient patterns:

- Do not rebuild `columns` on every reactive run unless columns actually change; store columns in a signal or derive them immutably.
- Keep `selected_ids` centralized.
- Debounce heavy `render_cell` computations.
- Bind scroll events to update `scroll_top` incrementally rather than forcing full table recomputation.

### Binding Columns and Rows
Define columns once and reuse them across table instances. Rows should contain:

- A stable id field.
- One JSON value per column.
- Prefer preprocessed display values in cells if custom rendering is expensive.

### Sorting Without Rebuilding All Rows
Pass the active sort column and direction through props. When the sort changes, request a fresh dataset and preserve `selected_ids` after remapping. Update `scroll_top` carefully so the table window remains close to where the user scrolled.

### Filtering Through the Query Layer
Use the application’s filter pipeline to construct a server-side filter expression from user input. Combine view filters, free-text search, and explicit rule trees before querying. After results return, remap raw records to `TableRow` values and feed them into the table.

### Selecting Multiple Rows
Maintain a `BTreeSet<String>` of selected row ids. Pass it as `selected_ids`, and toggle entries in `on_select`. Clear the set on new queries unless multi-selection across pages is intentional.

### Expanding Rows With Collapsible
Use Collapsible to add nested information beneath a row:

- Store per-row expand states in a map keyed by row id.
- Render a trigger column with `Collapsible`.
- Control the collapsed panel with the row id’s signal entry.
- Apply the same selection highlight from the outer row when the detail is expanded.

### Using ListItem Inside Lists
Use `ListItem` for:

- Filter menus.
- Navigation chips.
- Selection previews.
- Lightweight record previews outside the main table.

### Building a Complete Record Page Flow
The `record_index` module demonstrates a full workflow:

1. Read workspace and view metadata.
2. Choose the active view; switch to table mode when appropriate.
3. Build query filters from search text, view rules, and explicit filter rules.
4. Transform sort selections into ordered fields.
5. Load records using the frontend core client.
6. Map responses to table-friendly structures.
7. Handle cursor-based pagination endpoints for infinite browsing.

```mermaid
sequenceDiagram
    participant Page as "RecordIndex"
    participant Metadata as "Metadata Store"
    participant Client as "Query Client"
    participant Table as "RecordTable"

    Page->>Metadata: Read view and object metadata
    Metadata-->>Page: View metadata, object fields
    Page->>Client: build_record_filter()
    Page->>Client: turn_sorts_into_order_by()
    Page->>Client: load_records(filter, order, pagination)
    Client-->>Page: Record response
    Page-->>Table: columns, rows, total_rows, selection, sort
    Table-->>Page: on_row_click, on_sort, on_select
    Page->>Client: Reload data on sort/filter/pagination change
```

**Diagram sources**
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [table.rs:322-438](file://rust/crates/front-ui/src/components/table.rs#L322-L438)

### Nested Data Structures
Because cells accept JSON `Value`, you can:

- Embed object graphs and render them as badges, summaries, or nested grids.
- Use a custom `render_cell` to unwrap specific fields from nested structures.
- Avoid putting deeply nested DOM subtrees directly into every cell unless necessary; prefer lightweight summaries and drill-through details.

### Pagination Versus Virtual Scrolling
The table already virtualizes visible DOM nodes. If your dataset is huge:

- Prefer server-side pagination or cursor-based fetching for extremely large collections.
- Combine scroll-driven incremental loading with the table’s slot window.
- Preserve selection across page changes by persisting selected ids in session or state.
- Debounce fetch triggers to avoid excessive network bursts.

[No sources needed since this section provides usage guidance based on previously analyzed files]

## Troubleshooting Guide

### Table Does Not Scroll Correctly
Symptoms:

- The table body height seems wrong.
- Overscroll causes layout jumps.
- Slots render unexpectedly at low or high scroll positions.

Likely causes:

- `total_rows` does not match the actual dataset size.
- `scroll_top` is not bound to the container’s scroll event.
- Row height configuration differs from `ROW_HEIGHT = 32`.

Resolution:

- Ensure `total_rows` reflects the total number of records known by the server.
- Attach a scroll listener to the table container and propagate `scroll_top`.
- Verify CSS does not override `ROW_HEIGHT` expectations.

**Section sources**
- [table.rs:322-367](file://rust/crates/front-ui/src/components/table.rs#L322-L367)
- [table.rs:390-438](file://rust/crates/front-ui/src/components/table.rs#L390-L438)

### Custom Cells Do Not Render
Symptoms:

- Cell shows default serialization or empty text.
- Custom renderer never runs.
- Nested structures serialize as JSON strings instead of formatted UI.

Likely causes:

- `render_cell` was not supplied.
- The column index in `render_cell` does not match the cell order.
- Heavy computation blocks Reactivity and stalls rendering.

Resolution:

- Provide `render_cell` when you need typed or rich rendering.
- Validate column indexing by logging both index and value safely during development.
- Move expensive work out of the reactive cycle; compute memoized values beforehand.

**Section sources**
- [table.rs:201-260](file://rust/crates/front-ui/src/components/table.rs#L201-L260)
- [table.rs:292-320](file://rust/crates/front-ui/src/components/table.rs#L292-L320)

### Selection Is Lost Between Reloads
Symptoms:

- Checked boxes reset after a sort or filter change.
- `selected_ids` appears stale.

Likely causes:

- The selected set is recreated instead of updated.
- Remapping rows changes ids or removes selected rows unexpectedly.

Resolution:

- Keep selection state outside the row array.
- Preserve and remap selected ids after new data loads.
- Ensure row ids remain stable across sorts and filters.

**Section sources**
- [table.rs:322-367](file://rust/crates/front-ui/src/components/table.rs#L322-L367)

### Sort Indicator Mismatches
Symptoms:

- Wrong column highlights.
- Incorrect `aria-sort` direction.

Likely causes:

- `sort_column` is not updated when clicking headers.
- `sort_ascending` toggles inconsistently with backend order.

Resolution:

- Treat `on_sort` as a command to refresh the query, not to locally sort.
- Derive `sort_active` and `aria-sort` consistently from `sort_column` and `sort_ascending`.

**Section sources**
- [table.rs:91-145](file://rust/crates/front-ui/src/components/table.rs#L91-L145)
- [table.rs:358-388](file://rust/crates/front-ui/src/components/table.rs#L358-L388)

### Collapsible Content Hides Unexpectedly
Symptoms:

- Opening the trigger does not show content.
- Screen readers do not announce the region correctly.

Likely causes:

- External `open` signal is not updated in `on_open_change`.
- Missing `id` conflicts between multiple collapsibles.

Resolution:

- Wire `on_open_change` to toggle the parent signal.
- Give each collapsible a unique `id` to avoid overlapping `aria-controls` targets.
- Inspect `aria-expanded` and `aria-labelledby` bindings.

**Section sources**
- [collapsible.rs:7-104](file://rust/crates/front-ui/src/components/collapsible.rs#L7-L104)

### ListItem Appears Non-Interactive
Symptoms:

- List item cannot be focused.
- Click callbacks do not fire.
- Links do not navigate as expected.

Likely causes:

- `disabled=true` disables the action.
- `href` causes link mode, overriding button semantics.
- An ancestor consumes the click event.

Resolution:

- Remove `disabled` unless intentional.
- Avoid attaching click handlers that cancel navigation unintentionally.
- Use button mode when you need programmatic actions; use link mode for navigation.

**Section sources**
- [list_item.rs:12-100](file://rust/crates/front-ui/src/components/list_item.rs#L12-L100)

## Conclusion
The Table, ListItem, Collapsible, and Citations layers together form a compact but powerful data presentation stack:

- Table offers server-aware virtualization, selection, sort indicators, and extensible cell rendering.
- ListItem provides accessible, semantic row-like actions.
- Collapsible enables safe expansion regions suitable for nested record data.
- Citations anchors visual parity to the Twenty UI source paths.

For large datasets, prioritize server-side filtering, ordering, and pagination; keep the table focused on rendering a bounded slot window and exposing interaction callbacks. Keep selection and expanded-state models in parent signals so rendering remains efficient, responsive, and accessible.