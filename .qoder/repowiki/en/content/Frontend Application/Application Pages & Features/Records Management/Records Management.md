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
- [record_empty_state.rs](file://rust/crates/front-app/src/record_empty_state.rs)
- [view_query.rs](file://rust/crates/front-app/src/view_query.rs)
- [empty-states.css](file://rust/crates/front-app/assets/empty-states.css)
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
- Rendering records using multiple view types.
- Editing record fields through a field editor, including validation and relationship selection.
- Managing record views, including public workspace views, private unlisted views, renaming, moving, and view persistence.
- Persisting selected-view filters into workspace metadata when users submit a supported filter set.
- Generating structured queries for the backend while preserving access control, projections, saved view constraints, and channel visibility enforcement.
- Rendering a stateful grid empty-state surface whose copy and action buttons depend on load failures, permissions, remote tables, soft-deleted views, plain emptiness, workflow-run metadata, and applied filters.

Channel-visibility enforcement applies to read and aggregation paths: unauthorized channel dimensions are masked at the RunnerSchema level, numeric aggregates are projected as text and decoded back as JSON numbers, GroupBy select-field names are validated against role permissions before SQL execution, and create/update/delete/upsert mutation paths carry actor identity consistently through `ActorContext` propagated by the base mutation runner.

## Project Structure
Records management lives primarily under `front-app`, with shared data and interaction layers in `front-core` and reusable widgets in `front-ui`. The record index integrates both rendering helpers and a dedicated empty-state resolver so that missing, permission-denied, remote-table, soft-deleted, plain-empty, workflow-run, and applied-filter scenarios receive distinct copy and optional actions.

```mermaid
graph TB
  main_rs["front-app main.rs"] --> app_rs["front-app app.rs"]
  app_rs --> pages_rs["front-app pages.rs"]
  pages_rs --> records_rs["front-app records.rs"]
  records_rs --> record_index_rs["front-app record_index.rs"]
  record_index_rs --> record_empty_state_rs["front-app record_empty_state.rs"]
  record_index_rs --> empty_css["front-app assets/empty-states.css"]
  records_rs --> record_field_editor_rs["front-app record_field_editor.rs"]
  records_rs --> record_filters_rs["front-app record_filters.rs"]
  records_rs --> record_order_rs["front-app record_order.rs"]
  records_rs --> record_views_rs["front-app record_views.rs"]
  records_rs --> view_query_rs["front-app view_query.rs"]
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
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)

## Core Components
| Component | Role | User Interaction Points | Key Interactions |
|---|---|---|---|
| Record index | Lists records with tabs, filtering, sorting, pagination, bulk actions, search, and selected-view curation | Tab bar, filter toolbar, table header, paginator, view selector, rename dialog | Applies filters, ordering, projections, cursor pagination; renames or moves selected views |
| Empty-state resolver | Chooses the grid empty message, subtitle, and optional action button | Invisible decision point driven by computed loading, permissions, remote, soft-delete, and filter state | Returns `GridEmptyState`, `EmptyStateAction`, and `EmptyStateButton` values consumed by the index fallback |
| Field editor | Creates or edits one record, validates fields, selects relationships, previews state | Inline form controls, relationship dropdowns, validation messages, side panel layout | Writes validated field values to backend through client and query builder |
| Filters | Builds structured query filters and saves named filters | Operator dropdowns, value inputs, saved filter list | Converts UI selections into query-layer filter expressions |
| Ordering | Sorts records by one or more fields | Column sort toggles, multi-sort order list | Translates to query-layer ordering descriptors |
| Views | Renders record collections as table, kanban, calendar, or list views | View switcher control | Changes layout and data presentation without changing the underlying query |
| View query | Composes complete view query parameters including filters, ordering, grouping, projection, pagination | Implicitly updated by all above components | Produces the query object consumed by the client layer |
| Client and query builder | Executes queries and encodes constraints, access context, and projection | Invisible during normal usage | Serializes filters, ordering, grouping, pagination, and search options into API payloads |

**Section sources**
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)
- [record_empty_state.rs:12-88](file://rust/crates/front-app/src/record_empty_state.rs#L12-L88)
- [record_field_editor.rs:1-200](file://rust/crates/front-app/src/record_field_editor.rs#L1-L200)
- [record_filters.rs:1-200](file://rust/crates/front-app/src/record_filters.rs#L1-L200)
- [record_order.rs:1-150](file://rust/crates/front-app/src/record_order.rs#L1-L150)
- [record_views.rs:1-150](file://rust/crates/front-app/src/record_views.rs#L1-L150)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)

## Architecture Overview
The records system follows a layered architecture:

- Frontend composition layer (`front-app`) wires pages, panels, tables, editors, the record-grid empty-state resolver, and selected-view curation controls.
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
  RecordPage --> EmptyStateResolver["Record-grid empty-state resolver"]
  RecordPage --> FieldEditor["Field editor"]
  FilterBuilder --> QueryComposer["View query composer"]
  OrderEditor --> QueryComposer
  ViewSwitcher --> QueryComposer
  ViewMenu --> MetadataMutation["Metadata mutation client"]
  CreateViewPanel --> MetadataMutation
  FieldEditor --> QueryComposer
  EmptyStateResolver --> LoadFailed{"Load failed?"}
  EmptyStateResolver --> PermissionDenied{"Not allowed to create?"}
  EmptyStateResolver --> RemoteTable{"Remote table?"}
  EmptyStateResolver --> SoftDeleted{"Soft-deleted view active?"}
  EmptyStateResolver --> PlainEmpty{"No applied filters?"}
  EmptyStateResolver --> AppliedFilters{"Applied filters but no match?"}
  QueryComposer --> ClientLayer["Client layer and query builder"]
  MetadataMutation --> ServerAPI["Server metadata API"]
  ClientLayer --> ServerQuery["Server query engine"]
  ServerQuery --> Runners["Runner layer with channel visibility<br/>and actor propagation"]
```

**Diagram sources**
- [record_index.rs:1245-1287](file://rust/crates/front-app/src/record_index.rs#L1245-L1287)
- [record_index.rs:1582-1595](file://rust/crates/front-app/src/record_index.rs#L1582-L1595)
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)
- [record_empty_state.rs:12-88](file://rust/crates/front-app/src/record_empty_state.rs#L12-L88)
- [records.rs:482-513](file://rust/crates/front-app/src/records.rs#L482-L513)
- [find_one.rs:1-177](file://rust/crates/server/src/query/runner/find_one.rs#L1-L177)
- [find_many.rs:350-420](file://rust/crates/server/src/query/runner/find_many.rs#L350-L420)
- [aggregate.rs:610-778](file://rust/crates/server/src/query/runner/aggregate.rs#L610-L778)
- [actors.rs:1-200](file://rust/crates/server/src/query/runner/actors.rs#L1-L200)
- [mutation.rs:1-200](file://rust/crates/server/src/query/runner/mutation.rs#L1-L200)

## Detailed Component Analysis

### Record Index Page
The record index presents tabular or list-oriented exploration of records for a selected object type. Its behavior can be understood as a controlled pipeline:

1. Resolve the current object type and its metadata.
2. Compute allowed columns, labels, and projections.
3. Combine text search, persisted view filters, local applied filters, ordering, grouping, and pagination.
4. Execute a paginated query.
5. Render rows, column headers, bulk checkboxes, pagination controls, selected-view curation controls, and the grid empty-state fallback.

```mermaid
sequenceDiagram
  participant User as "User"
  participant Index as "Record index component"
  participant EmptyState as "Empty-state resolver"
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
  ViewMenu->>Index: Request rename, move up, or move down
  Index->>EmptyState: Compute grid empty state from load, permission, remote, soft-delete, and filter signals
  Query->>Client: Send constructed query
  Client->>Server: Execute find-many request
  Server-->>Client: Paginated records with masked channel dimensions
  Client-->>Index: Records and metadata
  Index-->>User: Updated table, pagination, bulk state, or grid empty-state fallback
```

**Diagram sources**
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_index.rs:1122-1210](file://rust/crates/front-app/src/record_index.rs#L1122-L1210)
- [record_index.rs:1582-1595](file://rust/crates/front-app/src/record_index.rs#L1582-L1595)
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)
- [record_empty_state.rs:12-88](file://rust/crates/front-app/src/record_empty_state.rs#L12-L88)
- [record_filters.rs:1-200](file://rust/crates/front-app/src/record_filters.rs#L1-L200)
- [record_order.rs:1-150](file://rust/crates/front-app/src/record_order.rs#L1-L150)
- [record_views.rs:1-150](file://rust/crates/front-app/src/record_views.rs#L1-L150)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)

Key behaviors:
- **Tabs**: The application route selects an object type. The index loads metadata so users can browse People, Companies, Deals, or custom objects defined through workspace schema.
- **Tabular data**: A table widget renders rows according to projected fields. Headers are interactive for sorting when permitted by metadata and permissions.
- **Filtering**: Users refine results through operators and values; saved filters persist names and their query fragments for reuse.
- **Pagination**: Cursor-style pagination avoids costly deep scanning of large tables. The index sends a first-count pair along with optional filters and ordering.
- **Search**: Text search integrates with a dedicated search component and updates the query composition before execution.
- **Bulk operations**: Row selection toggles enable bulk actions. Selection state is local to the rendered result set but may have server-aware semantics when actions mutate records.
- **Selected-view curation**: When a view is selected and the current interface permits persisted changes, the view menu provides Rename view, Move view up, and Move view down. These operations require the selected view identity, an authentication token, loaded workspace metadata, and an available object definition.
- **Loading and empty fallback**: While loading, the index shows a loading container with a `data-empty-state` marker once loading completes; otherwise it falls back to a simple “No records found” label.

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
- [pages.rs:1-150](file://rust/crates/front-app/src/pages.rs#L1-L150)
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)
- [record_index.rs:1582-1595](file://rust/crates/front-app/src/record_index.rs#L1582-L1595)
- [search.rs:1-120](file://rust/crates/front-core/src/search.rs#L1-L120)
- [table.rs:1-150](file://rust/crates/front-ui/src/components/table.rs#L1-L150)
- [find_many.rs:350-420](file://rust/crates/server/src/query/runner/find_many.rs#L350-L420)
- [find_one.rs:90-177](file://rust/crates/server/src/query/runner/find_one.rs#L90-L177)

#### Record-Grid Empty State
The record-grid empty state is resolved centrally through `resolve_grid_empty_state`, which consumes a `GridEmptyStateInput` containing load status, creation abilities, remote-table status, soft-delete state, applied-filter state, object identifiers, and plural/singular labels. It returns a `GridEmptyState` carrying title, subtitle, and an optional `EmptyStateButton`.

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
- [record_empty_state.rs:12-88](file://rust/crates/front-app/src/record_empty_state.rs#L12-L88)
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)

Soft-delete detection supports both persisted view filters and ad-hoc rules:

- `SOFT_DELETE_FILTER_FIELD_NAME` identifies the canonical soft-delete field by name: `deletedAt`.
- `object_soft_delete_field` finds the metadata field only when its name equals `deletedAt`.
- `soft_delete_operand_matches` treats the operand as a soft-delete indicator when it is `IS_NOT_EMPTY`, or when it is `IS` with a non-empty value. Empty operands—such as `null`, blank strings, empty arrays, or empty objects—are considered non-deleted checks.
- `view_has_soft_delete_filter` requires all of the following: a non-null `view_id`, the target object having a `deletedAt` field, a persisted filter for that exact field ID, no relation-target field override, and a matched operand-value combination.
- `is_soft_delete_rule` detects ad-hoc rules referencing the `deletedAt` field either by literal name or by matching the detected field ID. It accepts `IsNotEmpty` regardless of value, or equality against a non-blank string. Blank strings do not count.
- `rules_have_soft_delete_filter` delegates to `is_soft_delete_rule`; if any rule matches, the index should consider the active view as viewing deleted records.

Recommended UI handling for the soft-delete cases:
- Show the `RemoveDeletedFilter` action when the current stored view is identified as a deleted view.
- Handle the action by clearing or adjusting the soft-delete filter so the grid reloads without restricting results to deleted records.
- If the user created a temporary filter instead of modifying a saved view, expose equivalent logic so the current session also stops treating the soft-deleted view as active.

Shared styling for the record-grid empty state surface is provided by the repository stylesheet:

| CSS class | Responsibility |
|---|---|
| `.record-grid-empty` | Centered flex container for the empty-state surface |
| `.record-grid-empty-visual` | Decorative visual placeholder box |
| `.record-grid-empty-content` | Columnar content container for title, description, and actions |
| `.record-grid-empty-title` | Primary title typography |
| `.record-grid-empty-description` | Secondary descriptive copy |
| `.record-grid-empty-action` | Inline action button grouping |
| `.settings-empty-placeholder` | Generic settings empty-message style |

```mermaid
flowchart LR
  Resolver["resolve_grid_empty_state"] --> State["GridEmptyState<br/>title, subtitle, button?"]
  State --> Visual[".record-grid-empty-visual"]
  State --> Content[".record-grid-empty-content"]
  Content --> Title[".record-grid-empty-title"]
  Content --> Description[".record-grid-empty-description"]
  Content --> Action[".record-grid-empty-action"]
  Action --> ButtonLabel["Label driven by EmptyStateAction"]
```

**Diagram sources**
- [record_empty_state.rs:12-88](file://rust/crates/front-app/src/record_empty_state.rs#L12-L88)
- [record_empty_state.rs:104-215](file://rust/crates/front-app/src/record_empty_state.rs#L104-L215)
- [empty-states.css:1-67](file://rust/crates/front-app/assets/empty-states.css#L1-L67)

Test coverage confirms:
- Load failures win over every other state.
- Permission denial keeps the generic “No records found” title and removes the action button.
- Remote tables show the dedicated settings action.
- Active soft-deleted views use the deleted-focused title, subtitle, and remove-filter action.
- Plain empty states prompt adding the first record but hide the action button when the current user cannot add records.
- Workflow-run object names switch to “No workflow runs yet” copy.
- Applied filters switch to “No … found” rather than “Add your first …”.
- Only negative-is and is-not-empty combinations identify persisted deleted views; `IS` with an empty value does not.
- Ad-hoc `deletedAt` detection accepts `IsNotEmpty` and non-blank equality, rejects blank equality and unrelated fields.

**Section sources**
- [record_empty_state.rs:12-88](file://rust/crates/front-app/src/record_empty_state.rs#L12-L88)
- [record_empty_state.rs:104-215](file://rust/crates/front-app/src/record_empty_state.rs#L104-L215)
- [record_empty_state.rs:216-371](file://rust/crates/front-app/src/record_empty_state.rs#L216-L371)
- [empty-states.css:1-67](file://rust/crates/front-app/assets/empty-states.css#L1-L67)
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)

#### Selected-View Renaming and Positioning
The selected-view menu exposes three curation operations behind the current view selector:

| Menu item | Condition | User action | Implementation |
|---|---|---|---|
| Rename view | A view is selected and `can_persist_view_changes` is enabled | Opens a rename dialog prefilled with the view's current name; submits a name mutation | Calls `rename_view(token, view_id, name)` through the client layer |
| Move view up | A view is selected and `can_persist_view_changes` is enabled | Attempts to swap the selected view with the previous view in the object-scoped ordered list | Computes target position and swaps positions via `move_view` |
| Move view down | A view is selected and `can_persist_view_changes` is enabled | Attempts to swap the selected view with the next view in the object-scoped ordered list | Computes target position and swaps positions via `move_view` |

Rename operation:
1. The handler finds the currently selected view by `selected_view_id`.
2. It fills `rename_view_name` with that view's stored name.
3. It opens the rename dialog and closes the open view picker.
4. The form requires a non-empty trimmed name and is disabled while renaming is in progress.
5. Submission invokes `rename_view`, which sends `UPDATE_VIEW_MUTATION` with `{ id, input: { name } }`.

Move up/down operation:
1. The handler requires the selected view identity, an authentication token, loaded workspace metadata, and at least one object definition.
2. It filters `view_metadata.views` to entries matching the current object's ID.
3. It clones those views and sorts them by `position`, breaking ties by `id`.
4. It locates the selected view in that sorted list.
5. For Move view up, the target index is the previous index if it exists; otherwise the command does nothing.
6. For Move view down, the target index is the next index only if it is still inside the ordered collection; otherwise the command does nothing.
7. It reads `current_position` from the selected view and `target_position` from the matched view at the computed index.
8. It requests an invalidating metadata cache reference and spawns a background task.
9. It calls `move_view(token, view_id, target_position)` to move the selected view.
10. If the first call succeeds, it then calls `move_view(token, target_id, current_position)` to swap the target view into the original position.
11. If both calls succeed, it invalidates the cache and bumps the revision signal.
12. Any error after the first call becomes the error state.

```mermaid
flowchart TD
  OpenMenu["Open selected-view menu"] --> HasView{"Selected view present?"}
  HasView -->|No| HideItems["Hide Rename and Move items"]
  HasView -->|Yes| CanPersist{"can_persist_view_changes?"}
  CanPersist -->|No| HideItems
  CanPersist -->|Yes| ShowItems["Show Rename view, Move view up,<br/>and Move view down"]
  ShowItems --> Rename{"User clicks Rename view"}
  ShowItems --> MoveUp{"User clicks Move view up"}
  ShowItems --> MoveDown{"User clicks Move view down"}
  Rename --> FillName["Prepopulate rename dialog<br/>with current view name"]
  FillName --> SubmitRename["Submit name mutation"]
  SubmitRename --> RenameAPI["UPDATE_VIEW_MUTATION with id and input.name"]
  MoveUp --> SortViews["Sort matching views by position, then id"]
  MoveDown --> SortViews
  SortViews --> FindIndex{"Find selected view index"}
  FindIndex -->|Up and no previous| DoNothingUp["Ignore - already at top"]
  FindIndex -->|Down and no next| DoNothingDown["Ignore - already at bottom"]
  FindIndex --> Compute["Compute target position<br/>and target view id"]
  Compute --> SwapFirst["Swap first: move selected view to target position"]
  SwapFirst --> SwapSecond{"First swap succeeded?"}
  SwapSecond -->|Yes| SwapOther["Swap second: move target view to current position"]
  SwapSecond -->|No| SetError["Show error and stop"]
  SwapOther --> CacheBump["Invalidate metadata cache<br/>bump revision"]
  RenameAPI --> CacheBump
```

**Diagram sources**
- [record_index.rs:383-395](file://rust/crates/front-app/src/record_index.rs#L383-L395)
- [record_index.rs:1122-1210](file://rust/crates/front-app/src/record_index.rs#L1122-L1210)
- [record_index.rs:1350-1405](file://rust/crates/front-app/src/record_index.rs#L1350-L1405)
- [record_index.rs:1582-1595](file://rust/crates/front-app/src/record_index.rs#L1582-L1595)
- [records.rs:482-513](file://rust/crates/front-app/src/records.rs#L482-L513)

Constraints:
- Rename requires a selected view and is guarded by the same ability to persist view changes that protects other selected-view mutations.
- Move operations require both a selected view and network credentials; they also require workspace metadata containing views for the current object.
- Move operations silently ignore out-of-bounds directions rather than allowing invalid positions.
- Because position assignment can create conflicts, the frontend performs two swaps rather than blindly assigning duplicate positions. The implementation assumes the backend accepts numeric `position` updates through `UPDATE_VIEW_MUTATION`.
- Successful curation depends on both swap calls completing successfully; partial success after the first swap leaves the backend in a swapped-but-not-symmetric state until the caller reloads metadata.

**Section sources**
- [record_index.rs:383-395](file://rust/crates/front-app/src/record_index.rs#L383-L395)
- [record_index.rs:1122-1210](file://rust/crates/front-app/src/record_index.rs#L1122-L1210)
- [record_index.rs:1350-1405](file://rust/crates/front-app/src/record_index.rs#L1350-L1405)
- [record_index.rs:1582-1595](file://rust/crates/front-app/src/record_index.rs#L1582-L1595)
- [records.rs:482-513](file://rust/crates/front-app/src/records.rs#L482-L513)

#### View Filter Persistence
A critical capability is that applying filters on the Record Index page can persist them into the currently selected view. This turns a temporary session filter into durable workspace metadata owned by the view.

When the filter form is submitted:

1. The handler checks whether a view is selected. If no view is selected, it applies rules locally to the current session only.
2. It then checks `can_persist_view_changes`. If persistence is disabled at the UI level, filters remain local.
3. It requires an authenticated token.
4. It requires loaded workspace metadata and an available object definition.
5. It converts rules to `ViewFilterPayload` entries through `view_filter_payloads`.
6. It calls `set_view_filters`, which destroys every existing filter on that view and recreates them through `createViewFilter`.
7. On success, it clears the local applied filters, invalidates the metadata cache, and bumps the revision signal so the index reloads.
8. Rules whose operators lack a backend operand equivalent remain available for the current session and are reported to the user.

The operator mapping is:

| Frontend operator | Persisted backend operand | Notes |
|---|---:|---|
| `eq` | `IS` | Equality becomes null-safe equality |
| `neq` | `IS_NOT` | Inequality becomes null-safe inequality |
| `contains` | `CONTAINS` | Supported for string-like matching |
| `isEmpty` | `IS_EMPTY` | No value required |
| `isNotEmpty` | `IS_NOT_EMPTY` | No value required |
| `lte` | `LESS_THAN_OR_EQUAL` | Includes boundary values |
| `gte` | `GREATER_THAN_OR_EQUAL` | Includes boundary values |
| `lt` | `IS_BEFORE` | Numeric, date, or comparable field comparison |
| `gt` | Not persisted | Remains session-only |
| `startsWith` | Not persisted | Remains session-only |
| `endsWith` | Not persisted | Remains session-only |

```mermaid
flowchart TD
  Submit["Submit filter form"] --> HasView{"Selected view present?"}
  HasView -->|No| ApplySession["Apply rules to current session only"]
  HasView -->|Yes| CanPersist{"can_persist_view_changes?"}
  CanPersist -->|No| ApplySession
  CanPersist -->|Yes| HasToken{"Authenticated token available?"}
  HasToken -->|No| ApplySession
  HasToken -->|Yes| HasMetadata{"Object and metadata loaded?"}
  HasMetadata -->|No| ApplySession
  HasMetadata -->|Yes| Convert["Convert rules to ViewFilterPayload"]
  Convert --> Mutate["Destroy existing view filters<br/>and create persisted filters"]
  Mutate --> Success{"Mutation succeeded?"}
  Success -->|Yes| ClearLocal["Clear local applied filters<br/>invalidate metadata cache<br/>bump revision"]
  Success -->|Yes| ReportUnsupported{"Unsupported rules?"}
  ReportUnsupported -->|Yes| ShowWarning["Warn that filters stay session-only"]
  ReportUnsupported -->|No| Done["Done"]
  Success -->|No| ShowError["Show error message"]
```

**Diagram sources**
- [record_index.rs:1245-1287](file://rust/crates/front-app/src/record_index.rs#L1245-L1287)
- [records.rs:421-513](file://rust/crates/front-app/src/records.rs#L421-L513)

Important implications:
- Persistent view filters replace prior filters for that view; they do not append to them.
- After persistence, the selected view's stored filters participate in query construction through `view_filter` and `record_query_filter`.
- Session-only operators (`gt`, `startsWith`, `endsWith`) still contribute to the live query, even though they are not stored.
- Invalid or unavailable field references from the rule set are treated as unsupported and omitted from the persisted payload.

**Section sources**
- [record_index.rs:1245-1287](file://rust/crates/front-app/src/record_index.rs#L1245-L1287)
- [records.rs:303-305](file://rust/crates/front-app/src/records.rs#L303-L305)
- [records.rs:421-513](file://rust/crates/front-app/src/records.rs#L421-L513)

### Field Editor
The field editor supports creating new records and editing existing ones. It validates user input, presents relationships and nested structures when applicable, and submits changes through the client layer.

```mermaid
classDiagram
  class FieldEditor {
    +mode
    +recordId
    +objectType
    +fieldValues
    +validationErrors
    +relationshipState
    +updateField(field,value)
    +validate() ValidationErrors
    +applyChanges()
    +openRelationshipSelector(field)
    +closeRelationshipSelector()
  }

  class RelationshipSelector {
    +selectedIds
    +loadCandidates(query)
    +confirmSelection()
    +cancelSelection()
  }

  class AccessContext {
    +tenantId
    +userId
    +accessLevel
    +resolveObjectVisibility()
  }

  FieldEditor --> RelationshipSelector : "uses"
  FieldEditor --> AccessContext : "reads write permissions"
```

**Diagram sources**
- [record_field_editor.rs:1-200](file://rust/crates/front-app/src/record_field_editor.rs#L1-L200)
- [access_context.rs:1-120](file://rust/crates/front-core/src/access_context.rs#L1-L120)

Core capabilities:
- **Creation and editing**: Distinguishes between creating a fresh record and updating an existing one by mode and identifier.
- **Validation**: Checks required fields, type constraints, uniqueness where enforced, business rules tied to specific object types, and relationships.
- **Live preview**: Shows computed values, formatting hints, or relationship summaries while the user edits.
- **Relationship selection**: Lets users pick referenced records, often through a searchable selector. Selected targets become part of the mutation payload.
- **Side panel layout**: The editor typically appears inside a side panel so users can keep the index visible while editing.
- **Optimistic updates**: Mutations may update local state before the server confirms, with rollback handling when necessary.

Input control integration:
- Text and textarea use input components appropriate to field type.
- References use select components with search and option groups.
- Popovers can provide help text, field descriptions, or secondary actions.

Mutations propagate writer identity:
- Actor information is represented by `ActorContext`, which captures user or workspace-member identifiers, source classification (manual, API key, application, agent), an optional human-readable name, and an extension context.
- For creation, the runner can inject `createdBy` and `updatedBy` when the model declares those fields.
- For updates, the runner sets `updatedBy` when the model declares it, without overwriting values already supplied by the client.
- This ensures audit attributes reflect who initiated the change, including API key integrations or application identities distinct from interactive workspace members.

```mermaid
sequenceDiagram
  participant User as "User"
  participant Panel as "Side panel"
  participant Editor as "Field editor"
  participant Validator as "Validator logic"
  participant Client as "Client layer"
  participant MutationRunner as "Base mutation runner"
  participant Server as "Server"

  User->>Panel: Open create or edit record
  Panel->>Editor: Load initial fields
  User->>Editor: Type or select field values
  Editor->>Validator: Validate changes
  Validator-->>Editor: Errors or warnings
  User->>Editor: Submit changes
  Editor->>Client: Send mutation
  Client->>MutationRunner: run_mutation(actor, kind, data, filter, returning columns)
  MutationRunner->>MutationRunner: Inject createdBy/updatedBy through ActorContext
  MutationRunner->>Server: Execute create/update
  Server-->>Client: Mutation result
  Client-->>Editor: Success or error response
  Editor-->>Panel: Show toast and refresh index if needed
```

**Diagram sources**
- [side_panel.rs:1-120](file://rust/crates/front-ui/src/components/side_panel.rs#L1-L120)
- [record_field_editor.rs:1-200](file://rust/crates/front-app/src/record_field_editor.rs#L1-L200)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [actors.rs:1-200](file://rust/crates/server/src/query/runner/actors.rs#L1-L200)
- [mutation.rs:1-200](file://rust/crates/server/src/query/runner/mutation.rs#L1-L200)

**Section sources**
- [record_field_editor.rs:1-200](file://rust/crates/front-app/src/record_field_editor.rs#L1-L200)
- [access_context.rs:1-120](file://rust/crates/front-core/src/access_context.rs#L1-L120)
- [select.rs:1-120](file://rust/crates/front-ui/src/components/select.rs#L1-L120)
- [input.rs:1-120](file://rust/crates/front-ui/src/components/input.rs#L1-L120)
- [popover.rs:1-120](file://rust/crates/front-ui/src/components/popover.rs#L1-L120)
- [side_panel.rs:1-120](file://rust/crates/front-ui/src/components/side_panel.rs#L1-L120)
- [actors.rs:1-200](file://rust/crates/server/src/query/runner/actors.rs#L1-L200)
- [mutation.rs:1-200](file://rust/crates/server/src/query/runner/mutation.rs#L1-L200)

### Filters System
The filter system transforms user selections into query-layer filter expressions and persists named filters for reuse. When the selected view permits persistence, it also translates UI operators into backend operands for stored view filters. It additionally participates in soft-delete view detection so the record-grid empty state can show the deleted-specific state.

```mermaid
flowchart TD
  UISelection["UI selection"] --> MetadataCheck["Check field availability<br/>and operator support"]
  MetadataCheck --> Builder["Build filter node"]
  Builder --> Composition["Compose with AND/OR groupings"]
  SoftDeleteCheck["Detect soft-delete field<br/>and operator/value"] --> SoftActive{"Soft-delete active?"}
  Composition --> Save{"Save to selected view?"}
  SoftActive -->|Yes| GridState["Set is_soft_delete_active<br/>for grid empty state"]
  SoftActive -->|No| DirectPath["Continue path"]
  Save -->|Yes and supported| Converted["Map operator to backend operand"]
  Converted --> DestroyOld["Destroy existing view filters"]
  DestroyOld --> CreateNew["Create persisted view filters"]
  Save -->|Not supported or no view| LocalOnly["Keep filter for current session"]
  GridState --> LocalOnly
  CreateNew --> QueryParams["Active query parameters"]
  LocalOnly --> QueryParams
  QueryParams --> Serialization["Serialize into query object"]
  Serialization --> Execution["Pass to client and execute"]
```

**Diagram sources**
- [record_filters.rs:1-200](file://rust/crates/front-app/src/record_filters.rs#L1-L200)
- [record_index.rs:1245-1287](file://rust/crates/front-app/src/record_index.rs#L1245-L1287)
- [record_empty_state.rs:104-215](file://rust/crates/front-app/src/record_empty_state.rs#L104-L215)
- [records.rs:429-513](file://rust/crates/front-app/src/records.rs#L429-L513)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)

Recommended supported operators include:
- Equality and inequality.
- Range and boundary checks.
- Presence and null checks.
- Numeric comparisons.
- Date and time comparisons.
- String contains or starts-with patterns.
- Enumeration membership.
- Reference equality and reference absence.
- Boolean presence.
- Compound combinations built using AND and OR.

For soft-delete fields specifically:
- Matching the `deletedAt` field by name or metadata ID.
- Operators `IsNotEmpty` or equality against non-blank values.
- For persisted view filters: operands `IS_NOT_EMPTY` or `IS` with a non-empty value, no relation target override, and an explicitly selected view identity.

Constraints are enforced at both UI and server levels. Disallowed operator-field combinations should fail early with clear feedback.

**Section sources**
- [record_filters.rs:1-200](file://rust/crates/front-app/src/record_filters.rs#L1-L200)
- [record_empty_state.rs:104-215](file://rust/crates/front-app/src/record_empty_state.rs#L104-L215)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)

### Ordering and Grouping
Ordering lets users sort records by one or more fields. Grouping organizes results by field values, especially useful in kanban or calendar-like layouts.

For channels where ordering expressions touch sensitive fields, the server masks expressions through `mask_channel_visibility_order_expressions` so that restricted columns cannot influence ordering without permission. The mask adjusts field names or expressions before SQL generation so only readable values affect order.

```mermaid
flowchart TD
  HeaderClick["User clicks column header"] --> SingleSort["Apply single field order"]
  SingleSort --> MultiSort["Shift-click adds another order rule"]
  MultiSort --> DirectionToggle["Toggle ascending or descending"]
  DirectionToggle --> RemoveRule["Remove redundant rule"]
  RemoveRule --> Serialize["Serialize ordering descriptors"]
  Serialize --> MaskCheck{"Sensitive field in expression?"}
  MaskCheck -->|Yes| MaskExpression["Mask expression through RunnerSchema"]
  MaskCheck -->|No| Execute["Send ordering with query"]
  MaskExpression --> Execute
  Execute --> GroupCheck{"Group enabled?"}
  GroupCheck -->|Yes| GroupBy["Add grouping descriptor"]
  GroupCheck -->|No| FlatResult["Flat ordered result"]
  GroupBy --> LayoutSwitch["Use grouped rendering like kanban"]
  FlatResult --> TableList["Use table or list rendering"]
```

**Diagram sources**
- [record_order.rs:1-150](file://rust/crates/front-app/src/record_order.rs#L1-L150)
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [find_many.rs:367-420](file://rust/crates/server/src/query/runner/find_many.rs#L367-L420)

Guidance:
- Preserve stable secondary sorts for deterministic ordering.
- Respect metadata restrictions on nullable fields and computed columns.
- Use grouping sparingly for very large datasets; consider limiting group depth.

Grouping has additional permission and typing requirements:
- GroupBy select-field names are validated against role permissions before the grouping query runs.
- Aggregates involving ratios or numeric families can project intermediate sums as text and decode them back to JSON numbers, ensuring percentage calculations retain numeric semantics even when string projection was necessary.

**Section sources**
- [record_order.rs:1-150](file://rust/crates/front-app/src/record_order.rs#L1-L150)
- [find_many.rs:367-420](file://rust/crates/server/src/query/runner/find_many.rs#L367-L420)
- [aggregate.rs:610-778](file://rust/crates/server/src/query/runner/aggregate.rs#L610-L778)

### View Types
The view system supports:
- Table: dense tabular data with columns and sortable headers.
- Kanban: cards grouped by a categorical field such as deal stage.
- Calendar: time-based cards positioned on temporal fields.
- List: compact vertical list for focused scrolling scenarios.

The selected-view menu extends this interface beyond read-only selection. When a view is selected and the current interface permits persisted changes, users can:

| Operation | Purpose | Client behavior |
|---|---|---|
| Rename view | Update the view's label | Prepopulates the rename dialog with the current view name and calls `rename_view` |
| Move view up | Move closer to the beginning of the object-scoped view list | Swaps the selected view's position with the previous view in the sorted metadata list |
| Move view down | Move closer to the end of the object-scoped view list | Swaps the selected view's position with the next view in the sorted metadata list |

```mermaid
flowchart TD
  Selection["User switches view type"] --> DetermineMode["Determine view-specific requirements"]
  DetermineMode --> TableMode{"Table view?"}
  TableMode -->|Yes| EnsureSort["Ensure stable sort exists"]
  DetermineMode --> KanbanMode{"Kanban view?"}
  KanbanMode -->|Yes| GroupByColumn["Group by status or board column"]
  DetermineMode --> CalendarMode{"Calendar view?"}
  CalendarMode -->|Yes| EnsureDate["Ensure date field is present"]
  TableMode -->|No| ListMode{"List view?"}
  ListMode -->|Yes| CompactLayout["Compact row layout"]
  DetermineMode --> ComposeQuery["Compose common query parameters"]
  EnsureSort --> ComposeQuery
  GroupByColumn --> ComposeQuery
  EnsureDate --> ComposeQuery
  CompactLayout --> ComposeQuery
  ComposeQuery --> Execute["Execute query with view mode"]
  Execute --> Render["Render selected view layout"]
  Render --> Curation{"Selected view curatable?"}
  Curation -->|Yes| MenuItems["Rename view, Move view up,<br/>Move view down"]
  Curation -->|No| ReadOnly["Read-only selection"]
```

**Diagram sources**
- [record_views.rs:1-150](file://rust/crates/front-app/src/record_views.rs#L1-L150)
- [record_index.rs:1582-1595](file://rust/crates/front-app/src/record_index.rs#L1582-L1595)
- [record_index.rs:1122-1210](file://rust/crates/front-app/src/record_index.rs#L1122-L1210)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)

Best practices:
- Table view should always include ordering for predictable pagination.
- Kanban needs a suitable categorical field and explicit grouping.
- Calendar requires temporal fields and appropriate range filters.
- List mode can show fewer fields for faster loading.
- Selected-view curation should only be exposed when the interface enables persisted metadata changes.
- Position swapping should avoid manual arithmetic over duplicate or unstable positions; rely on the two-step swap implemented in the index handler.

Channel-visibility considerations for views:
- If a view includes fields or relations that are channel-restricted, the backend may inject additional join conditions or mask the final result.
- Clients should not infer that channel IDs or channel-owned metadata are always exposed, even if the object type supports messages or calendar events.

**Section sources**
- [record_views.rs:1-150](file://rust/crates/front-app/src/record_views.rs#L1-L150)
- [record_index.rs:1582-1595](file://rust/crates/front-app/src/record_index.rs#L1582-L1595)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [find_one.rs:90-177](file://rust/crates/server/src/query/runner/find_one.rs#L90-L177)

### Create View Panel
The create-view panel sits next to other view-management controls in the record index. Users can choose a view type, give it a name, mark it private, save it, and then apply it to the current object type and query. The panel exposes:

- A view-type selector defaulting to table.
- A required text input for the view name.
- A Private checkbox that makes the resulting view private and unlisted.
- An action button to create the view.
- Temporary state for the new name, chosen type, private flag, and creation progress.

When the Private checkbox is selected, the frontend sets `isPrivate: true` on the create-view mutation instead of using the legacy `visibility: "UNLISTED"` property. For unchecked Private, the frontend does not rely on legacy visibility values; the server applies compatibility handling.

The server accepts both `isPrivate` and the legacy `visibility` field when creating or modifying views. If `isPrivate` is `true`, the server stores the view as `UNLISTED`. If `isPrivate` is omitted but `visibility` is explicitly `"UNLISTED"`, the server treats the operation as private for permission checking. Otherwise, workspaces views default to `WORKSPACE` visibility.

This means a private unlisted view behaves consistently whether created through the new frontend path or an older client that still sends `visibility: "UNLISTED"`.

For modification, the server reads the current view's stored visibility and creator so ownership can be checked for unlisted views independently of the workspace-level VIEWS permission flag. If the caller owns the existing `UNLISTED` view and keeps it private after the change, the modification is allowed. Otherwise, the caller must satisfy the workspace-level VIEWS permission flag.

```mermaid
sequenceDiagram
  participant User as "User"
  participant Panel as "Create-view panel"
  participant Index as "Record index"
  participant Client as "Client layer"
  participant Server as "Metadata API"

  User->>Panel: Open create-view panel
  User->>Panel: Choose view type and enter name
  User->>Panel: Toggle Private checkbox
  Panel->>Panel: Set new_view_type, new_view_name, new_view_private
  User->>Panel: Click Create
  Panel->>Client: Call create_view(name, kind, is_private, metadata)
  Client->>Server: send isPrivate=true (private), no legacy visibility
  Server->>Server: Accept isPrivate or legacy visibility
  alt isPrivate true or legacy UNLISTED
    Server->>Server: Store as UNLISTED and assign owner when required
  else not private
    Server->>Server: Default WORKSPACE visibility
  end
  Server-->>Client: Created view record
  Client-->>Panel: Clear temporary state, optionally show success
  Panel-->>Index: Refresh available views
```

**Diagram sources**
- [record_index.rs:375-395](file://rust/crates/front-app/src/record_index.rs#L375-L395)
- [record_index.rs:1182-1199](file://rust/crates/front-app/src/record_index.rs#L1182-L1199)
- [record_index.rs:1438-1455](file://rust/crates/front-app/src/record_index.rs#L1438-L1455)
- [views.rs:474-488](file://rust/crates/server/src/metadata/api/views.rs#L474-L488)
- [views.rs:668-672](file://rust/crates/server/src/metadata/api/views.rs#L668-L672)

Permission summary for creating private unlisted views:
- When `isPrivate` is `true`, the server requires an authenticated workspace member identity; otherwise it rejects the request as forbidden.
- Workspace members without the VIEWS flag can still create private unlisted views because the ownership and unlisted exception protects that specific case.
- Without an authenticated workspace member, private view creation is blocked.
- Changing an existing view to or from private invokes the same ownership and VIEWS-flag checks through the modification guard.

Operational notes:
- Do not mix `isPrivate` and `visibility` unless deliberately relying on server compatibility behavior. Prefer setting only `isPrivate`.
- Treat private unlisted views differently from workspace-visible views in client-side display: they are not generally selectable by every workspace member unless ownership rules permit access.
- Keep the Private toggle labeled and documented so users understand that a private unlisted view may not appear as a normal workspace-wide view.

**Section sources**
- [record_index.rs:383-395](file://rust/crates/front-app/src/record_index.rs#L383-L395)
- [record_index.rs:1182-1199](file://rust/crates/front-app/src/record_index.rs#L1182-L1199)
- [record_index.rs:1438-1455](file://rust/crates/front-app/src/record_index.rs#L1438-L1455)
- [views.rs:474-488](file://rust/crates/server/src/metadata/api/views.rs#L474-L488)
- [views.rs:573-643](file://rust/crates/server/src/metadata/api/views.rs#L573-L643)
- [views.rs:668-672](file://rust/crates/server/src/metadata/api/views.rs#L668-L672)

### Query Generation
All user interactions converge into a single query composed by the view query layer and executed by the client.

```mermaid
sequenceDiagram
  participant Index as "Record index"
  participant Filters as "Filters"
  participant Order as "Order"
  participant Views as "Views"
  participant CreateView as "Create-view panel"
  participant ViewCuration as "View curation"
  participant EmptyState as "Empty-state resolver"
  participant Query as "View query composer"
  participant Client as "Client layer"
  participant Builder as "Query builder"
  participant Context as "Access context"
  participant Projection as "Projection"
  participant Runners as "Finder, aggregator, mutation runners"
  participant Server as "Server query engine"

  Index->>Filters: Active filters
  Index->>Order: Active ordering
  Index->>Views: Selected view type
  Index->>EmptyState: Compute empty state
  CreateView->>Query: Create view settings
  ViewCuration->>Client: Rename or move view mutations
  Filters->>Query: Filter nodes
  Order->>Query: Ordering descriptors
  Views->>Query: View-specific options
  Query->>Context: Resolve tenant and visibility
  Query->>Projection: Resolve available fields
  Query->>Builder: Build structured query
  Builder->>Client: Ready-to-execute query
  Client->>Runners: findOne / findMany / aggregate / mutation
  Runners->>Server: Execute SQL with channel masking and actor propagation
  Server-->>Client: Records or mutation result
  Client-->>Index: Update UI state
```

**Diagram sources**
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)
- [record_empty_state.rs:12-88](file://rust/crates/front-app/src/record_empty_state.rs#L12-L88)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [records.rs:482-513](file://rust/crates/front-app/src/records.rs#L482-L513)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [query_builder.rs:1-200](file://rust/crates/front-core/src/query_builder.rs#L1-L200)
- [access_context.rs:1-120](file://rust/crates/front-core/src/access_context.rs#L1-L120)
- [projection.rs:1-120](file://rust/crates/front-core/src/projection.rs#L1-L120)
- [actors.rs:1-200](file://rust/crates/server/src/query/runner/actors.rs#L1-L200)
- [mutation.rs:1-200](file://rust/crates/server/src/query/runner/mutation.rs#L1-L200)

Responsibilities:
- Collect filters, ordering, grouping, search, projection, pagination, and view settings.
- Enforce access context rules.
- Limit projection to readable fields.
- Serialize into the format expected by the client layer and server.
- Route selected-view curation commands to the metadata mutation client instead of the read query path.
- Delegate execution to typed runners so channel masking, numeric aggregate decoding, GroupBy permission checks, and actor propagation happen consistently.
- Feed relevant load, permission, remote-table, soft-delete, and applied-filter signals into the empty-state resolver so the index can render the correct fallback when there are no displayed records.

**Section sources**
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [query_builder.rs:1-200](file://rust/crates/front-core/src/query_builder.rs#L1-L200)

## Dependency Analysis
The records feature couples several modules. Understanding these dependencies helps avoid circular imports and keeps responsibilities clear.

```mermaid
graph LR
  Pages["Pages router"] --> Records["Records orchestration"]
  Records --> Index["Record index"]
  Records --> FieldEditor["Field editor"]
  Records --> Filters["Filters"]
  Records --> Order["Order"]
  Records --> Views["Views"]
  Records --> ViewQuery["View query"]
  Records --> EmptyState["Empty-state resolver"]
  Index --> Search["Search integration"]
  Index --> Curation["View curation"]
  Index --> EmptyCSS[".record-grid-empty styles"]
  FieldEditor --> Access["Access context"]
  FieldEditor --> Projection["Projection"]
  Records --> Client["Client"]
  Client --> QueryBuilder["Query builder"]
  Records --> Meta["Metadata store"]
  Client --> Runners["Backend runners"]
  Runners --> Actors["ActorContext"]
  Runners --> Visibility["Channel visibility enforcement"]
```

**Diagram sources**
- [pages.rs:1-150](file://rust/crates/front-app/src/pages.rs#L1-L150)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [record_index.rs:1-200](file://rust/crates/front-app/src/record_index.rs#L1-L200)
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)
- [record_empty_state.rs:1-12](file://rust/crates/front-app/src/record_empty_state.rs#L1-L12)
- [record_field_editor.rs:1-200](file://rust/crates/front-app/src/record_field_editor.rs#L1-L200)
- [record_filters.rs:1-200](file://rust/crates/front-app/src/record_filters.rs#L1-L200)
- [record_order.rs:1-150](file://rust/crates/front-app/src/record_order.rs#L1-L150)
- [record_views.rs:1-150](file://rust/crates/front-app/src/record_views.rs#L1-L150)
- [view_query.rs:1-150](file://rust/crates/front-app/src/view_query.rs#L1-L150)
- [search.rs:1-120](file://rust/crates/front-core/src/search.rs#L1-L120)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [query_builder.rs:1-200](file://rust/crates/front-core/src/query_builder.rs#L1-L200)
- [access_context.rs:1-120](file://rust/crates/front-core/src/access_context.rs#L1-L120)
- [projection.rs:1-120](file://rust/crates/front-core/src/projection.rs#L1-L120)
- [metadata_store.rs:1-120](file://rust/crates/front-core/src/metadata_store.rs#L1-L120)
- [actors.rs:1-200](file://rust/crates/server/src/query/runner/actors.rs#L1-L200)

**Section sources**
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [query_builder.rs:1-200](file://rust/crates/front-core/src/query_builder.rs#L1-L200)
- [actors.rs:1-200](file://rust/crates/server/src/query/runner/actors.rs#L1-L200)

## Performance Considerations
For large CRM datasets, focus on bounded queries, minimal projections, and efficient rendering.

Recommendations:
- Prefer cursor pagination over offset-based navigation.
- Project only requested fields in the index view.
- Avoid deep joins or unnecessary nested references.
- Cache immutable metadata such as object definitions and field configurations.
- Debounce text search input.
- Limit grouped view cardinality by enforcing maximum groups or pre-filtering with strong predicates.
- Keep saved filters small and selective to reduce repeated expensive scans.
- Avoid excessive live validation on every keystroke for large relation selectors; batch validation or defer heavy checks until submission.
- Use view-specific defaults: narrow default filters and stable ordering for table and kanban views.
- Debounce bulk actions that would cause many mutations; instead, queue mutations and report progress.
- For view creation, avoid recomputing the full view definition unless metadata changes; cache created-view state until the server responds.
- Treat view filter persistence as destructive metadata work: existing view filters are replaced, so avoid frequent rapid re-submissions that could thrash workspace metadata.
- Treat view renaming and movement as lightweight mutations compared to filter persistence, but still avoid racing rapid successive reorder commands because the two-step swap depends on valid current state.
- Avoid calling rename or move functions without a selected view, token, or loaded metadata; the current handlers return early in those cases.
- For channel-enabled object types, avoid requesting highly sensitive fields when channel resolution will force extra joins; let the backend inject the temporary identifier internally instead of exposing channel data unnecessarily.
- For aggregations involving ratios or numeric family operations, ensure the frontend interprets decoded JSON numbers correctly, since intermediate representation may use text to preserve precision.
- For the record-grid empty state, prefer a central resolver over scattered conditional branches in template code; compose `GridEmptyStateInput` from upstream computed signals and render the resulting `GridEmptyState` consistently for load failures, permission denials, remote tables, soft-deleted views, plain emptiness, workflow-run copies, and applied-filter mismatches.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

Common issues and resolutions:
- Missing fields in the editor:
  - Verify the object metadata defines the field and the current access context has write permission.
  - Check whether the field is excluded by projection or read-only due to permissions.
  - For channel-enabled objects, the field may be present in metadata but masked in results after permission evaluation.
- Unexpected empty results after applying a filter:
  - Inspect the generated filter expression and verify operator-field compatibility.
  - Confirm the saved filter is active and not overridden by another condition.
- Slow page load for large record sets:
  - Add indexing-friendly filters such as equality, range, or enumeration membership.
  - Reduce projected fields and disable unnecessary related references.
  - Set explicit ordering to stabilize pagination.
- Relationship selector performance problems:
  - Constrain search input before loading candidates.
  - Disable auto-complete for unrelated objects.
  - Consider selecting by ID lookup when the referenced record is already known.
- Bulk action failures:
  - Inspect per-record access errors and allow partial success reporting.
  - Retry transient network errors with backoff.
- Saved filters behave inconsistently across environments:
  - Verify environment-specific metadata differences between workspaces or tenants.
  - Ensure tenant or workspace identifiers are applied before constructing queries.
- Private view created but not appearing where expected:
  - Remember that a private unlisted view is owned by the creator and is not treated as a normal workspace-visible view for all members.
  - Confirm whether `isPrivate: true` was sent rather than accidentally sending both legacy visibility and `isPrivate`.
- Forbidden error when creating a private view:
  - Check that the request comes from an authenticated workspace member. Private view creation without a workspace member identity is rejected.
- Cannot modify a private unlisted view:
  - If the view is marked `UNLISTED`, the caller normally needs to be the original creator. If modifying away from private, additional workspace-level VIEWS permission flags may be required.
- Applied filters disappear after reload:
  - Check whether a selected view had no filters before persistence. Persisting replaces earlier stored filters; if none were supplied, the previous filters may have been removed.
- Some filters remain session-only:
  - Operators such as `gt`, `startsWith`, and `endsWith` are not mapped to backend operands. They continue affecting the current session but are not persisted.
- Metadata cache stale after saving filters:
  - `set_view_filters` invalidates the associated metadata cache and bumps the revision. Reloads triggered by this revision should reflect newly persisted view filters.
- Rename view options are not visible:
  - Ensure a view is selected and `can_persist_view_changes` is enabled. The Rename view, Move view up, and Move view Down items are hidden otherwise.
- Move view up does nothing:
  - The selected view may already be the first item in the object-scoped sorted list. The handler ignores attempts to move before the first position.
- Move view down does nothing:
  - The selected view may already be the last item. The handler ignores attempts to move past the final position.
- Rename dialog remains open or shows Saving:
  - The dialog disables submission while `renaming_view` is true and when the name is empty after trimming. Supply a non-empty name and wait for the rename mutation.
- Move operation partially succeeds:
  - The frontend performs two swap calls. Only when both succeed is the cache invalidated and the revision bumped. Network failure or a failed second swap can leave inconsistent ordering until the metadata cache is refreshed.
- Metadata invalidation did not refresh positions:
  - Ensure the cache reference obtained for sort curation was actually used to invalidate metadata after successful swaps. Also confirm the revision signal was bumped so dependent queries reload.
- Cannot rename a selected view:
  - Verify that the selected view belongs to the current object metadata, that the rename dialog is bound to the correct view, and that the client mutation target uses `UPDATE_VIEW_MUTATION` with `name`.
- Channel-related results contain unexpected missing or hidden fields:
  - Channel-visibility enforcement hides or masks sensitive fields and relations based on viewer ownership and channel policy. Fields may be resolved internally but stripped from the final result.
- Ordered results seem unstable with channel-enabled objects:
  - Sensitive ordering fields can be masked through `mask_channel_visibility_order_expressions`. Ordering may therefore operate on substituted or masked expressions rather than the raw sensitive value.
- Aggregate percentages appear as numbers despite text projection:
  - The aggregate runner projects sums as text when required and decodes them as JSON floats, so downstream consumers should treat them as numbers rather than strings.
- GroupBy rejects a select field:
  - GroupBy select-field names are validated against role permissions before the query runs. Removing unread fields or adjusting permissions resolves the rejection.
- Audit fields are unexpectedly empty after mutations:
  - Actor propagation injects `createdBy` and `updatedBy` when the model declares them. If a field is absent from metadata or actor context is omitted, injection does not occur.
- Writer identity looks like an API key rather than a user:
  - API-key tokens set `source` to `ApiKey` and omit workspace member identity, while application identities set `source` to `Application` and include application context. Normal interactive logins map to `Manual`.
- Empty-state copy is unexpected:
  - Check `GridEmptyStateInput` in the prescribed priority order: load failure, permission-denied, remote table, soft-deleted view, plain emptiness, workflow-run object kind, and finally applied filters.
- Remote table shows no data but settings button is missing:
  - The remote-table branch supplies a `GoToSettings` button. If the button is missing elsewhere, check whether custom rendering bypasses the central resolver or passes `is_remote` incorrectly.
- Soft-deleted view does not show the Remove Deleted filter action:
  - Verify that the view id is supplied to `view_has_soft_delete_filter`, that the object has a `deletedAt` field, that no relation target overrides the field, and that the operand/value combination matches `IS_NOT_EMPTY` or `IS` with a non-empty value.
- Ad-hoc filters on `deletedAt` do not make the view soft-deleted:
  - Only `IsNotEmpty` and non-blank `Eq` rules detect soft delete. Blank strings do not count. Unrelated fields do not count.
- Empty-state styling looks wrong:
  - Confirm the surface is styled through the shared `.record-grid-empty` classes in `assets/empty-states.css`. The loader fallback marks its container with `data-empty-state`, while the resolver drives title, subtitle, and button label rather than raw CSS classes.

**Section sources**
- [record_empty_state.rs:12-88](file://rust/crates/front-app/src/record_empty_state.rs#L12-L88)
- [record_empty_state.rs:104-215](file://rust/crates/front-app/src/record_empty_state.rs#L104-L215)
- [record_empty_state.rs:216-371](file://rust/crates/front-app/src/record_empty_state.rs#L216-L371)
- [empty-states.css:1-67](file://rust/crates/front-app/assets/empty-states.css#L1-L67)
- [record_index.rs:2550-2560](file://rust/crates/front-app/src/record_index.rs#L2550-L2560)
- [record_filters.rs:1-200](file://rust/crates/front-app/src/record_filters.rs#L1-L200)
- [record_field_editor.rs:1-200](file://rust/crates/front-app/src/record_field_editor.rs#L1-L200)
- [record_index.rs:383-395](file://rust/crates/front-app/src/record_index.rs#L383-L395)
- [record_index.rs:1122-1210](file://rust/crates/front-app/src/record_index.rs#L1122-L1210)
- [record_index.rs:1350-1405](file://rust/crates/front-app/src/record_index.rs#L1350-L1405)
- [record_index.rs:1582-1595](file://rust/crates/front-app/src/record_index.rs#L1582-L1595)
- [record_index.rs:1245-1287](file://rust/crates/front-app/src/record_index.rs#L1245-L1287)
- [records.rs:482-513](file://rust/crates/front-app/src/records.rs#L482-L513)
- [access_context.rs:1-120](file://rust/crates/front-core/src/access_context.rs#L1-L120)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [views.rs:573-643](file://rust/crates/server/src/metadata/api/views.rs#L573-L643)
- [find_one.rs:90-177](file://rust/crates/server/src/query/runner/find_one.rs#L90-L177)
- [find_many.rs:350-420](file://rust/crates/server/src/query/runner/find_many.rs#L350-L420)
- [aggregate.rs:610-778](file://rust/crates/server/src/query/runner/aggregate.rs#L610-L778)
- [actors.rs:1-200](file://rust/crates/server/src/query/runner/actors.rs#L1-L200)
- [mutation.rs:1-200](file://rust/crates/server/src/query/runner/mutation.rs#L1-L200)

## Conclusion
The Records management feature provides a consistent, extensible interface for standard and custom objects in the Nudge CRM frontend. It composes metadata-driven table and editor interfaces with a robust query composition pipeline, ensuring that filters, ordering, grouping, search, projections, view modes, view creation, renaming, and positioning map cleanly onto backend query and metadata execution.

The most important recent expansion is the selected-view curation menu under the Record Index page. When a view is selected and persisted changes are allowed, users can rename the view through a dedicated dialog and move it up or down by swapping its `position` with the adjacent view in the object-scoped metadata list. Rename delegates to `rename_view`, which sends `UPDATE_VIEW_MUTATION` with the view ID and the new name. Move operations compute a sorted view order, locate the selected view and its target, and then perform two positional updates through `move_view`, invalidating the metadata cache and bumping the revision only when both swaps succeed.

The feature also preserves filter persistence through `set_view_filters`, private unlisted view creation through the Private toggle, and the broader client-to-query-layer pipeline that serializes filters, ordering, grouping, search, projections, and pagination for backend execution.

Beyond the frontend, the backend runners now enforce channel visibility consistently across read and aggregation paths:
- `findOne` detects channel-restricted fields, injects `id` only when necessary for channel joins, removes the injected field before returning the record, and applies channel visibility after loading results.
- `findMany` applies channel visibility after fetching records and masks sensitive ordering expressions so restricted fields cannot drive sorting without permission.
- Aggregates project numeric family sums as text when required and decode them as JSON numbers, keeping percentage calculations numerically meaningful.
- GroupBy selects are validated against role permissions before SQL execution, protecting unauthorized grouping dimensions.
- Mutation execution carries `ActorContext` through the base mutation runner, injecting `createdBy` and `updatedBy` where the model declares them and propagating manual, API-key, application, or agent actor identity consistently across create, update, delete, upsert, and transactional mutation paths.

The record-grid empty-state system now centralizes the empty state decision around `GridEmptyStateInput`. Load failures take absolute priority and suppress action buttons. Denial of creation rights yields a permission-denied empty state without an action button. Remote tables render a separate state with a “Go to Settings” action. Active soft-deleted views render a dedicated title, explanatory subtitle, and a “Remove Deleted filter” action. Plain empty surfaces prompt users to add their first record and may hide the button when addition is not allowed; workflow-run objects receive specialized copy. When no records match applied filters, the surface uses the “No … found” copy while still offering an optional AddRecord button when permitted. All decisions flow through the documented priority and are backed by tests covering the title, subtitle, button behavior, soft-delete detection helpers, and supported operator/value combinations.

Together, these pieces let users interact with records and their views without exposing raw SQL, while keeping validation, metadata checks, projections, channel-visibility masking, numeric aggregate precision, GroupBy permission checks, audit actor propagation, and a coherent empty-state experience close to the appropriate layers.