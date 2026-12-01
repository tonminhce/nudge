# Records Management

<cite>
**Referenced Files in This Document**   
- [main.rs](file://rust/crates/front-app/src/main.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [pages.rs](file://rust/crates/front-app/src/pages.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [record_field_editor.rs](file://rust/crates/front-app/src/record_field_editor.rs)
- [record_filters.rs](file://rust/crates/front-app/src/record_filters.rs)
- [record_order.rs](file://rust/crates/front-app/src/record_order.rs)
- [record_views.rs](file://rust/crates/front-app/src/record_views.rs)
- [hotkeys.rs](file://rust/crates/front-app/src/hotkeys.rs)
- [record_empty_state.rs](file://rust/crates/front-app/src/record_empty_state.rs)
- [record_aggregates.rs](file://rust/crates/front-app/src/record_aggregates.rs)
- [view_query.rs](file://rust/crates/front-app/src/view_query.rs)
- [style.css](file://rust/crates/front-app/assets/style.css)
- [parity-cells.css](file://rust/crates/front-app/assets/parity-cells.css)
- [icon-states.css](file://rust/crates/front-app/assets/icon-states.css)
- [empty-states.css](file://rust/crates/front-app/assets/empty-states.css)
- [create-form.css](file://rust/crates/front-app/assets/create-form.css)
- [record-table.css](file://rust/crates/front-app/assets/record-table.css)
- [kanban-hotkey-port-2026-12-01.md](file://rust/parity/ui/kanban-hotkey-port-2026-12-01.md)
- [kanban-hotkey-capture.mjs](file://rust/tools/kanban-hotkey-capture.mjs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
- [query_builder.rs](file://rust/crates/front-core/src/query_builder.rs)
- [search.rs](file://rust/crates/front-core/src/search.rs)
- [metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [access_context.rs](file://rust/crates/front-core/src/access_context.rs)
- [projection.rs](file://rust/crates/front-core/src/projection.rs)
- [client_config.rs](file://rust/crates/front-core/src/client_config.rs)
- [views.rs](file://rust/crates/server/src/metadata/api/views.rs)
- [table.rs](file://rust/crates/front-ui/src/components/table.rs)
- [select.rs](file://rust/crates/front-ui/src/components/select.rs)
- [input.rs](file://rust/crates/front-ui/src/components/input.rs)
- [popover.rs](file://rust/crates/front-ui/src/components/popover.rs)
- [side_panel.rs](file://rust/crates/front-ui/src/components/side_panel.rs)
- [find_one.rs](file://rust/crates/server/src/query/runner/find_one.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [aggregate.rs](file://rust/crates/server/src/query/runner/aggregate.rs)
- [actors.rs](file://rust/crates/server/src/query/runner/actors.rs)
- [mutation.rs](file://rust/crates/server/src/query/runner/mutation.rs)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
- [objects-plane-regions-round3-verified-2026-12-01.json](file://rust/parity/ui/objects-plane-regions-round3-verified-2026-12-01.json)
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
The Records management feature is the user-facing entry point for working with CRM records such as People, Companies, Deals, and custom objects defined through workspace metadata. It combines a list-driven interface for browsing and filtering records with an editor for creating or editing individual records. The feature operates from a Rust-based frontend layer that composes UI components with a client abstraction that generates queries against the server's query engine.

Key responsibilities include:
- Displaying record indices grouped by standard object types and custom objects.
- Building, applying, saving, and sharing filters.
- Sorting and grouping record lists.
- Rendering records using multiple view types: table, kanban board, calendar, and list.
- Editing record fields through a field editor, including validation, live preview, relationship selection, and actor-propagated mutation attributes.
- Managing record views, including public workspace views, private unlisted views, renaming, moving, and view persistence.
- Persisting selected-view filters into workspace metadata when users submit a supported filter set.
- Generating structured queries for the backend while preserving access control, projections, saved view constraints, and channel visibility enforcement.
- Rendering a stateful grid empty-state surface whose copy, placeholder imagery, and action buttons depend on load failures, permissions, remote tables, soft-deleted views, plain emptiness, workflow-run metadata, and applied filters.
- Rendering a client-side aggregate footer row beneath populated record-table rows.
- Providing accessible keyboard navigation and selection on kanban boards, mirroring upstream row/column movement, first-available focus behavior, Shift+anchor range selection, Ctrl+A/Meta+A select-all toggling, and Escape clearing.
- Deriving record-row min-width from metadata-driven column tracks so the head row equals the measured desktop-reference layout width.
- Presenting Create Record inside a full-height side-panel shell rather than a centered dialog, with a header icon resolved from the object’s icon id through `object_glyph_view`, a persistent “Create another” option, draft population via `default_create_draft`, and label rendering through `first_object_label`.
- Providing a pill-shaped Filter/Sort toolbar trigger with 16 px border-radius and active styling aligned to Twenty’s closed Filter/Sort popovers.

Channel-visibility enforcement applies to read and aggregation paths: unauthorized channel dimensions are masked at the RunnerSchema level, numeric aggregates are projected as text and decoded back as JSON numbers, GroupBy select-field names are validated against role permissions before SQL execution, and create/update/delete/upsert mutation paths carry actor identity consistently through `ActorContext` propagated by the base mutation runner.

## Project Structure
Records management lives primarily under `front-app`, with shared data and interaction layers in `front-core` and reusable widgets in `front-ui`. The record index integrates both rendering helpers and dedicated modules for empty-state resolution and aggregate footers so that missing, permission-denied, remote-table, soft-deleted, plain-empty, workflow-run, and applied-filter scenarios receive distinct copy, imagery, and optional actions.

```mermaid
graph TB
  main_rs["front-app main.rs"] --> app_rs["front-app app.rs"]
  app_rs --> pages_rs["front-app pages.rs"]
  pages_rs --> records_rs["front-app records.rs"]
  records_rs --> record_index_rs["front-app record_index.rs"]
  record_index_rs --> record_empty_state_rs["front-app record_empty_state.rs"]
  record_index_rs --> record_aggregates_rs["front-app record_aggregates.rs"]
  record_index_rs --> empty_css["front-app assets/empty-states.css"]
  record_index_rs --> record_table_css["front-app assets/record-table.css"]
  records_rs --> record_field_editor_rs["front-app record_field_editor.rs"]
  records_rs --> record_filters_rs["front-app record_filters.rs"]
  records_rs --> record_order_rs["front-app record_order.rs"]
  records_rs --> record_views_rs["front-app record_views.rs"]
  records_rs --> hotkeys_rs["front-app hotkeys.rs"]
  records_rs --> view_query_rs["front-app view_query.rs"]
  records_rs --> style_css["front-app assets/style.css"]
  front_core_client["front-core client.rs"] --> front_core_query_builder["front-core query_builder.rs"]
  record_index_rs --> front_core_search["front-core search.rs"]
  record_filters_rs --> front_core_metadata["front-core metadata_store.rs"]
  record_field_editor_rs --> front_core_access["front-core access_context.rs"]
  record_field_editor_rs --> front_core_projection["front-core projection.rs"]
  ui_table["front-ui table.rs"] --> record_index_rs
  ui_select["front-ui select.rs"] --> record_field_editor_rs
  ui_input["front-ui input.rs"] --> record_field_editor_rs
  ui_popover["front-ui popover.rs"] --> record_filters_rs
  ui_sidepanel["front-ui side_panel.rs"] --> record_field_editor_rs
```

**Section sources**
- [main.rs:1-120](file://rust/crates/front-app/src/main.rs#L1-L120)
- [app.rs:1-100](file://rust/crates/front-app/src/app.rs#L1-L100)
- [pages.rs:1-150](file://rust/crates/front-app/src/pages.rs#L1-L150)
- [record_index.rs:2875-L2926](file://rust/crates/front-app/src/record_index.rs#L2875-L2926)

## Core Components
| Component | Role | User Interaction Points | Key Interactions |
|---|---|---|---|
| Record index | Lists records with tabs, filtering, sorting, pagination, bulk actions, search, and selected-view curation | Tab bar, filter toolbar, table header, paginator, view selector, rename dialog | Applies filters, ordering, projections, cursor pagination; renames or moves selected views; wires aggregate footer for populated tables |
| Grid empty-state resolver | Chooses the grid empty message, subtitle, animated placeholder, and optional action button | Invisible decision point driven by computed loading, permissions, remote, soft-delete, and filter state | Returns `GridEmptyState`, `EmptyStateAction`, and `EmptyStateButton` values consumed by the index fallback |
| Aggregate footer renderer | Renders one static aggregate row below the table body | Static Calculate prompt and operated column cells | Computes count, percentages, min/max, averages, sums, unique counts, true/false counts, and date ranges over the currently fetched page |
| Field editor | Creates or edits one record, validates fields, selects relationships, previews state | Inline form controls, relationship dropdowns, validation messages, side panel layout | Writes validated field values to backend through client and query builder with actor-propagated audit attributes |
| Filters | Builds structured query filters and saves named filters | Operator dropdowns, value inputs, saved filter list | Converts UI selections into query-layer filter expressions and persisted backend operands |
| Ordering | Sorts records by one or more fields | Column sort toggles, multi-sort order list | Translates to query-layer ordering descriptors |
| Views | Renders record collections as table, kanban, calendar, or list views | View switcher control | Changes layout and data presentation without changing the underlying query |
| Kanban board navigation and selection | Moves DOM focus between cards, manages logical column-row position, handles Selection ranges, select-all, and Escape unfocus | Arrow keys, x/Shift+x, Ctrl+A/Meta+A, Escape | Updates logical focus index, card styling attributes, and `BoardSelection` |
| View query | Composes complete view query parameters including filters, ordering, grouping, projection, pagination | Implicitly updated by all above components | Produces the query object consumed by the client layer |
| Client and query builder | Executes queries and encodes constraints, access context, and projection | Invisible during normal usage | Serializes filters, ordering, grouping, pagination, and search options into API payloads |

**Section sources**
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_index.rs:2875-L2926](file://rust/crates/front-app/src/record_index.rs#L2875-L2926)
- [record_empty_state.rs:1-L88](file://rust/crates/front-app/src/record_empty_state.rs#L1-L88)
- [record_aggregates.rs:1-L200](file://rust/crates/front-app/src/record_aggregates.rs#L1-L200)
- [record_field_editor.rs:1-200](file://rust/crates/front-app/src/record_field_editor.rs#L1-L200)
- [record_filters.rs:1-200](file://rust/crates/front-app/src/record_filters.rs#L1-L200)
- [record_order.rs:1-150](file://rust/crates/front-app/src/record_order.rs#L1-L150)
- [record_views.rs:1-150](file://rust/crates/front-app/src/record_views.rs#L1-L150)
- [record_views.rs:290-520](file://rust/crates/front-app/src/record_views.rs#L290-L520)
- [record_views.rs:936-1203](file://rust/crates/front-app/src/record_views.rs#L936-L1203)
- [hotkeys.rs:168-168](file://rust/crates/front-app/src/hotkeys.rs#L168-L168)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)

## Architecture Overview
The records system follows a layered architecture:

- Frontend composition layer (`front-app`) wires pages, panels, tables, editors, the record-grid empty-state resolver, aggregate footer renderer, selected-view curation controls, kanban board keyboard handling, and the redesigned Create Record panel shell.
- Data interaction layer (`front-core`) isolates client configuration, access context, metadata lookups, query construction, search, caching, and server transport.
- Reusable UI primitives are provided by `front-ui`.
- Backend query execution occurs outside the frontend; the frontend produces typed query descriptors rather than raw SQL.
- Workspace-view mutations allow persistent changes to column visibility, filters, sort orders, view definitions, names, and positions.
- Channel-visibility enforcement is integrated into runners that produce records or aggregates: `findOne`, `findMany`, `aggregate`, plus their nested relation paths. Read-only actors can be denied access to sensitive fields and relations, and results are masked accordingly after data retrieval.

```mermaid
flowchart TD
  UserInteraction["User interacts with records UI"] --> PageRouter["App page routing"]
  PageRouter --> RecordPage["Record index and editor page"]
  RecordPage --> FilterBuilder["Filter UI and saved filters"]
  RecordPage --> OrderEditor["Order and grouping controls"]
  RecordPage --> ViewSwitcher["Table, kanban, calendar, list switching"]
  RecordPage --> ViewMenu["Selected-view curation menu"]
  RecordPage --> CreateViewPanel["Create-view panel"]
  RecordPage --> CreateRecordPanel["Create Record full-height panel"]
  RecordPage --> EmptyStateResolver["Record-grid empty-state resolver"]
  RecordPage --> AggregateFooter["Aggregate footer renderer"]
  RecordPage --> FieldEditor["Field editor"]
  RecordPage --> KanbanHotkeys["Kanban board key handler"]
  FilterBuilder --> QueryComposer["View query composer"]
  OrderEditor --> QueryComposer
  ViewSwitcher --> QueryComposer
  ViewMenu --> MetadataMutation["Metadata mutation client"]
  CreateViewPanel --> MetadataMutation
  CreateRecordPanel --> QueryComposer
  FieldEditor --> QueryComposer
  KanbanHotkeys --> BoardLogic["BoardNavigation, BoardCardIndex, BoardSelection"]
  EmptyStateResolver --> LoadFailed{"Load failed?"}
  EmptyStateResolver --> PermissionDenied{"Not allowed to create?"}
  EmptyStateResolver --> RemoteTable{"Remote table?"}
  EmptyStateResolver --> SoftDeleted{"Soft-deleted view active?"}
  EmptyStateResolver --> PlainEmpty{"No applied filters?"}
  EmptyStateResolver --> AppliedFilters{"Applied filters but no match?"}
  AggregateFooter --> CurrentPage{"Computed over current page rows"}
  QueryComposer --> ClientLayer["Client layer and query builder"]
  MetadataMutation --> ServerAPI["Server metadata API"]
  ClientLayer --> ServerQuery["Server query engine"]
  ServerQuery --> Runners["Runner layer with channel masking<br/>and actor propagation"]
```

**Diagram sources**
- [record_index.rs:2875-L2926](file://rust/crates/front-app/src/record_index.rs#L2875-L2926)
- [record_index.rs:2966-L3100](file://rust/crates/front-app/src/record_index.rs#L2966-L3100)
- [record_empty_state.rs:1-L88](file://rust/crates/front-app/src/record_empty_state.rs#L1-L88)
- [record_aggregates.rs:1-L200](file://rust/crates/front-app/src/record_aggregates.rs#L1-L200)
- [record_views.rs:290-520](file://rust/crates/front-app/src/record_views.rs#L290-L520)
- [record_views.rs:936-L1203](file://rust/crates/front-app/src/record_views.rs#L936-L1203)
- [hotkeys.rs:168-L168](file://rust/crates/front-app/src/hotkeys.rs#L168-L168)
- [records.rs:482-L513](file://rust/crates/front-app/src/records.rs#L482-L513)
- [find_one.rs:1-L177](file://rust/crates/server/src/query/runner/find_one.rs#L1-L177)
- [find_many.rs:350-L420](file://rust/crates/server/src/query/runner/find_many.rs#L350-L420)
- [aggregate.rs:610-L778](file://rust/crates/server/src/query/runner/aggregate.rs#L610-L778)
- [actors.rs:1-L200](file://rust/crates/server/src/query/runner/actors.rs#L1-L200)
- [mutation.rs:1-L200](file://rust/crates/server/src/query/runner/mutation.rs#L1-L200)

## Detailed Component Analysis

### Record Index Page
The record index presents tabular or list-oriented exploration of records for a selected object type. Its behavior can be understood as a controlled pipeline:

1. Resolve the current object type and its metadata.
2. Compute allowed columns, labels, and projections.
3. Combine text search, persisted view filters, local applied filters, ordering, grouping, and pagination.
4. Execute a paginated query.
5. Render rows, column headers, bulk checkboxes, pagination controls, selected-view curation controls, the grid empty-state fallback, and a client-side aggregate footer.

```mermaid
sequenceDiagram
  participant User as "User"
  participant Index as "Record index component"
  participant EmptyState as "Empty-state resolver"
  participant Aggregates as "Aggregate footer"
  participant Filters as "Filters module"
  participant Order as "Order module"
  participant Views as "View module"
  participant ViewMenu as "Selected-view menu"
  participant Query as "View query composer"
  participant Client as "Client layer"
  participant Server as "Server query engine"

  User->>Index: Select object type tab
  Index->>Filters: Read saved filters and active conditions
  User->>Filters: Change operator or value
  Filters->>Query: Update filter expression
  User->>Order: Toggle column sort or add order rule
  Order->>Query: Add ordering descriptor
  User->>Views: Switch table, kanban, calendar, or list
  Views->>Query: Update view type payload
  User->>ViewMenu: Open selected-view menu
  Index->>EmptyState: Compute grid empty state from load, permission, remote, soft-delete, and filter signals
  Index->>Aggregates: Render footer when rows are present
  Query->>Client: Send constructed query
  Client->>Server: Execute find-many request
  Server-->>Client: Paginated records with masked channel dimensions
  Client-->>Index: Records and metadata
  Index-->>User: Updated table, pagination, aggregate footer, bulk state, or grid empty-state fallback
```

**Diagram sources**
- [record_index.rs:1-L200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_index.rs:2875-L2926](file://rust/crates/front-app/src/record_index.rs#L2875-L2926)
- [record_empty_state.rs:1-L88](file://rust/crates/front-app/src/record_empty_state.rs#L1-L88)
- [record_aggregates.rs:1-L200](file://rust/crates/front-app/src/record_aggregates.rs#L1-L200)
- [record_filters.rs:1-L200](file://rust/crates/front-app/src/record_filters.rs#L1-L200)
- [record_order.rs:1-L150](file://rust/crates/front-app/src/record_order.rs#L1-L150)
- [record_views.rs:1-L150](file://rust/crates/front-app/src/record_views.rs#L1-L150)
- [view_query.rs:1-L150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [client.rs:1-L120](file://rust/crates/front-core/src/client.rs#L1-L120)

Key behaviors:
- **Tabs**: The application route selects an object type. The index loads metadata so users can browse People, Companies, Deals, or custom objects defined through workspace schema.
- **Tabular data**: A table widget renders rows according to projected fields. Headers are interactive for sorting when permitted by metadata and permissions.
- **Filtering**: Users refine results through operators and values; saved filters persist names and their query fragments for reuse.
- **Pagination**: Cursor-style pagination avoids costly deep scanning of large tables. The index sends a first-count pair along with optional filters and ordering.
- **Search**: Text search integrates with a dedicated search component and updates the query composition before execution.
- **Bulk operations**: Row selection toggles enable bulk actions. Selection state is local to the rendered result set but may have server-aware semantics when actions mutate records.
- **Selected-view curation**: When a view is selected and the current interface permits persisted changes, the view menu provides Rename view, Move view up, and Move view down. These operations require the selected view identity, an authentication token, loaded workspace metadata, and an available object definition.
- **Loading and empty fallback**: While loading, the index shows a loading container with a `data-empty-state` marker once loading completes; otherwise it falls back to a simple “Loading records...” label. When not loading, it renders the centralised grid empty-state surface.

Operational concerns:
- Columns and display behavior depend on metadata. Read-only fields cannot be edited directly in table cells unless the feature allows inline editing within an editor surface.
- Bulk operations should validate per-row permissions before executing mutations.
- Selected-view curation items are only shown when `selected_view_id` has a value and `can_persist_view_changes` is enabled.
- The index uses `front-ui`'s table and popover primitives for headers, menus, and contextual tools.

Channel-visibility effects:
- For `findMany`, unauthorized channel dimensions and relations are hidden behind runtime masking.
- For objects such as message-related or calendar entities, selected fields may trigger additional joins through channel association tables. If `id` is not already requested, it is injected temporarily to resolve channel ownership and then removed from the final result.
- Clients should never assume that every object exposes the same fields across tenants or roles: a field may exist in metadata but be masked in returned data.

**Section sources**
- [pages.rs:1-L150](file://rust/crates/front-app/src/pages.rs#L1-L150)
- [record_index.rs:1-L200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_index.rs:2875-L2926](file://rust/crates/front-app/src/record_index.rs#L2875-L2926)
- [search.rs:1-L120](file://rust/crates/front-core/src/search.rs#L1-L120)
- [table.rs:1-L150](file://rust/crates/front-ui/src/components/table.rs#L1-L150)
- [find_many.rs:350-L420](file://rust/crates/server/src/query/runner/find_many.rs#L350-L420)
- [find_one.rs:90-L177](file://rust/crates/server/src/query/runner/find_one.rs#L90-L177)

#### Name Column Geometry Parity
The record index now derives `--record-min-width` from metadata-driven column widths instead of a fixed count arithmetic formula. Each visible column contributes its metadata width, and the index adds 72 px plus one border pixel per visible field:

```rust
total + 72 + widths.len()
```

This corresponds to the upstream layout measurement of approximately `total + 82`:

| Measured source | Contribution |
|---|---|
| First recorded column (Name) | 210 px |
| Remaining seven full columns | 7 × 150 px = 1,050 px |
| Head-cell border fill from upstream `widthOfBorders` | ≈ 8 px |
| Additional padding/border fill added by the port | 72 px |
| One border pixel per visible column | widths.len() px |
| Target head-row minimum width | 1,340 px |

The implementation therefore treats the extra 8 px as part of the 72 px adjustment, with `total` supplying the combined recorded column widths and `widths.len()` accounting for one border pixel per field. This makes the calculated minimum equal the reference 1,340 px layout width for the measured People/Companies/Deals profile used by the comparison tooling.

Mobile alignment was adjusted alongside the header width derivation. Under the `@media (max-width: 768px)` breakpoint, `.record-table` receives `margin-inline-start: 1px` so the mobile content area origin aligns with the desktop-reference x=221 content column used by the region comparison. Without that shift, the grid appears offset relative to the desktop screenshot even though the total width remains correct.

CSS variables produced by the index for a typical column set include:

| Variable | Meaning |
|---|---|
| `--record-columns: 12px 28px {tracks} 32px minmax(0, 1fr)` | Grid-template tracks used by the table header |
| `--record-field-tracks` | Derived field track string |
| `--record-add-new-width` | Width assigned to the first column cell in the add-new row |
| `--record-min-width` | Final minimum width of the record row grid |
| `--record-field-widths-rest` | Rest-of-fields remainder for the body and aggregates |
| `--record-field-widths` | Full metadata-derived field widths |

At smaller screens the mobile stylesheet also adjusts font-size and zoom and sets `.record-table { margin-inline-start: 1px }`. This is not a global chrome fix; it aligns the record table itself with the measured content origin. Out-of-scope gaps remain:

- The Name-chip hue mismatch noted by the broader audit remains open.
- The app-bar and drawer chrome still show a ~1 px gap around the record table area in the region comparison; this is not addressed by the `.record-table { margin-inline-start: 1px }` rule alone.
- Background color, border radius, and unrelated chrome margins may affect perception of alignment depending on how the surrounding layout renders behind the table.

For debugging record-row width regression, prefer inspecting the computed CSS variables on the nearest parent rather than assuming a `count * 160 + 64` formula:

1. Confirm that the metadata includes the expected number of column widths.
2. Inspect `--record-field-widths`, `--record-fields-sum`, `--record-field-widths-rest`, and `--record-min-width`.
3. Verify `widths.len()` reflects visible fields.
4. Compare `total + 72 + widths.len()` with 1,340 px for the reference case.
5. Check the mobile breakpoint to confirm `.record-table { margin-inline-start: 1px }` when measuring below 769 px.
6. Do not infer alignment errors solely from residual regions where other elements—background, borders, or outer chrome—are responsible.

**Section sources**
- [record_index.rs:1895-L1915](file://rust/crates/front-app/src/record_index.rs#L1895-L1915)
- [record-index.rs:1908-L1908](file://rust/crates/front-app/src/record_index.rs#L1908-L1908)
- [record-table.css:150-L160](file://rust/crates/front-app/assets/record-table.css#L150-L160)

#### Record-Grid Empty State
The record-grid empty state is resolved centrally through `resolve_grid_empty_state`, which consumes a `GridEmptyStateInput` containing load status, creation abilities, remote-table status, soft-delete state, applied-filter state, object identifiers, and plural/singular labels. It returns a `GridEmptyState` carrying title, subtitle, placeholder, and an optional `EmptyStateButton`.

Resolution priority is explicit:

| Priority | Condition | Title pattern | Subtitle | Button |
|---|---|---|---|---|
| 1 | `load_failed` | `Something went wrong` | Generic failure referring to the object's plural label | None |
| 2 | `!can_create` | `No records found` | Permission-denied message | None |
| 3 | `is_remote` | `No Data Available for Remote Table` | Settings verification message | `GoToSettings` labeled “Go to Settings” |
| 4 | `is_soft_delete_active` | `No Deleted {label_singular} found` | Deleted-filter-match explanation | `RemoveDeletedFilter` labeled “Remove Deleted filter” |
| 5 | `!has_applied_filters` | Plain-empty or workflow-run copy depending on `object_name_singular` | General creation guidance or workflow-run guidance | Optional `AddRecord`, shown only when `can_add_record` |
| 6 | Default | `No {label_singular} found` | Applied-filter mismatch message | Optional `AddRecord`, shown only when `can_add_record` |

```mermaid
flowchart TD
  Input["GridEmptyStateInput"] --> LoadFailed{"load_failed"}
  LoadFailed -->|Yes| Failure["Something went wrong<br/>No action button"]
  LoadFailed -->|No| CanCreate{"can_create"}
  CanCreate -->|No| NoRecords["No records found<br/>Permission denied"]
  CanCreate -->|Yes| IsRemote{"is_remote"}
  IsRemote -->|Yes| Remote["No Data Available for Remote Table<br/>Go to Settings"]
  IsRemote -->|No| IsSoftDelete{"is_soft_delete_active"}
  IsSoftDelete -->|Yes| DeletedView["No Deleted <singular> found<br/>Remove Deleted filter"]
  IsSoftDelete -->|No| HasFilters{"has_applied_filters"}
  HasFilters -->|No| ObjectKind{"object_name_singular == workflow?"}
  ObjectKind -->|Yes| Workflow["No workflow runs yet<br/>Run a workflow and return here to view its executions"]
  ObjectKind -->|No| PlainFirst["Add your first <singular><br/>Use our API or add manually"]
  Workflow --> MaybeAdd["Maybe AddRecord button"]
  PlainFirst --> MaybeAdd
  MaybeAdd --> ActionCheck{"can_add_record?"}
  ActionCheck -->|Yes| AddButton["AddRecord"]
  ActionCheck -->|No| NoButton["No button"]
  HasFilters -->|Yes| AppliedCopy["No <singular> found<br/>No records matching the filter criteria were found.<br/>Maybe AddRecord button"]
```

**Diagram sources**
- [record_empty_state.rs:1-L88](file://rust/crates/front-app/src/record_empty_state.rs#L1-L88)
- [record_index.rs:2875-L2900](file://rust/crates/front-app/src/record_index.rs#L2875-L2900)

The record index now renders `GridEmptyStateView` directly from the index fallback inside a `.record-loading record-grid-empty-host` wrapper, passing a `GridEmptyStateActions` callback bundle composed of `add_record`, `go_to_settings`, and `remove_deleted_filter`. The rendering path therefore replaced previously dead-code-allowed inline empty-state markup with the centralised component:

- During loading, the fallback returns a `.record-loading` element containing a `.record-grid-empty` element carrying `data-animation="empty-state"` and `data-empty-state=""`, populated with the plain text “Loading records...”.
- Once loading resolves and there are no visible records, the fallback renders the host container and calls `grid_empty_state()` to compute the resolved state and `GridEmptyStateActions` to forward action callbacks.
- The empty-state view itself owns the animated placeholder, content container, title, description, and optional action button.

```mermaid
flowchart LR
  Resolver["resolve_grid_empty_state"] --> State["GridEmptyState<br/>title, subtitle, placeholder, button?"]
  State --> Host[".record-loading record-grid-empty-host"]
  Host --> Placeholder["AnimatedPlaceholder<br/>single background + moving image"]
  Placeholder --> Content[".record-grid-empty-content"]
  Content --> Title[".record-grid-empty-title"]
  Content --> Description[".record-grid-empty-description"]
  State --> Action[".t-button record-grid-empty-action"]
  Action --> SemanticButton["t-button-content / t-button-icon / t-button-label"]
```

**Diagram sources**
- [record_empty_state.rs:1-L88](file://rust/crates/front-app/src/record_empty_state.rs#L1-L88)
- [record_empty_state.rs:200-L350](file://rust/crates/front-app/src/record_empty_state.rs#L200-L350)
- [record_index.rs:2875-L2900](file://rust/crates/front-app/src/record_index.rs#L2875-L2900)

The animated placeholder resolves its asset paths through the active `Scheme` context:

| Scenario | Background path | Moving image path |
|---|---|---|
| Dark scheme | `/placeholders/dark-background/{slug}_bg.png` | `/placeholders/dark-moving-image/{slug}.png` |
| Light scheme | `/placeholders/background/{slug}_bg.png` | `/placeholders/moving-image/{slug}.png` |

The slug is drawn from `PlaceholderType`, distinguishing `no_record`, `no_match_record`, `no_deleted_record`, and `error_index`.

Shared styling for the record-grid empty-state surface is provided by the repository stylesheet:

| CSS class | Responsibility |
|---|---|
| `.record-grid-empty` | Root empty-state container carrying `data-animation="empty-state"` and `data-empty-state=""` |
| `.record-grid-empty-placeholder` | Container for background and moving images |
| `.record-grid-empty-placeholder-bg` | Static background placeholder image |
| `.record-grid-empty-placeholder-moving` | Parallax-capable moving image |
| `.record-grid-empty-content` | Columnar content container for title, description, and associated elements |
| `.record-grid-empty-title` | Primary title typography |