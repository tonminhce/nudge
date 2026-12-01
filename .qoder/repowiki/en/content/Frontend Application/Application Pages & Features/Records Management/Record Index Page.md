# Record Index Page

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [date_format.rs](file://rust/crates/front-core/src/date_format.rs)
- [record_fields.rs](file://rust/crates/front-core/src/record_fields.rs)
- [record_order.rs](file://rust/crates/front-app/src/record_order.rs)
- [query_builder.rs](file://rust/crates/front-core/src/query_builder.rs)
- [table.rs](file://rust/crates/front-ui/src/components/table.rs)
- [nudge-people-wire-relative-date-2026-11-30.json](file://rust/parity/ui/nudge-people-wire-relative-date-2026-11-30.json)
- [record_aggregates.rs](file://rust/crates/front-app/src/record_aggregates.rs)
- [parity-cells.css](file://rust/crates/front-app/assets/parity-cells.css)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Conclusion

## Introduction
The Record Index page is the table-driven browsing surface for listing records in Nudge CRM. It works across standard objects such as People, Companies, and Deals as well as custom objects defined at runtime by the metadata engine. The page loads records from a GraphQL endpoint through cursor-based pagination, renders a table-like list using virtual scrolling techniques, supports full-text search with indexed fields, integrates saved views and filters, resolves sorting by multiple field types and relations, and provides record creation through a modal form driven by editable field metadata.

This document explains how those features are composed in the front-end Rust Leptos components and the shared frontend-core modules that generate query structures, format displayed values, and handle cursors.

[No sources needed since this section summarizes without analyzing specific files]

## Project Structure
The Record Index feature spans several modules:

- `record_index.rs`: UI component that owns state (current object, columns, selected view, records, cursor, filters, sorts, view type), composes the list view, handles search, view selection, inline create flow, live updates via server-sent events, virtual scrolling, and pagination controls.
- `records.rs`: Metadata caching, GraphQL metadata queries, `load_records`, relation options loading, cursor extraction, record list mapping, create/update mutations, sort persistence through view metadata mutations, workspace-wide invalidation signals, and standalone total-count queries through `load_record_total_count`.
- `record_aggregates.rs`: Aggregate computation helpers including label generation, value calculation per aggregate operation, date and number cell parsing, percentage and unique-value aggregation, and the `format_count` formatter used when presenting counts such as “All” for COUNT operations.
- `date_format.rs`: Reusable absolute and relative date formatter used when rendering date-related values in the index and other UIs.
- `record_fields.rs`: Field display helpers and routing logic for composite fields; formats DATE and DATE_TIME values through the date formatter rather than showing raw ISO strings.
- `record_order.rs`: Sorting helpers, sub-field resolution for composite fields like full name, address, currency, actor, emails, phones, links, and relation identifier ordering.
- `query_builder.rs`: Dynamic GraphQL query construction with `FindManyArgs`, cursor arguments, projections, and total count inclusion.
- `table.rs`: Shared table constants (`ROW_HEIGHT`, `ROW_SLOT_COUNT`), slot allocation helpers, header sorting UI, skeleton rows, and row rendering utilities used elsewhere in the UI crate.
- `parity-cells.css`: Front-end stylesheet aligning record index toolbar spacing, header and table row cell sizing, avatar presentation, and chip styling with upstream design tokens.
- `app.rs`: Application bootstrap, context providers for authentication state and workspace metadata cache, URL-based server URL resolution, and storage helpers.

```mermaid
graph TB
  App["App application bootstrap"]
  RecordIndex["Record Index page"]
  Records["Records client and metadata cache"]
  Aggregates["Aggregate helpers"]
  DateFormatter["Date formatter"]
  FieldDisplay["Field display helpers"]
  QueryBuilder["GraphQL query builder"]
  TableUI["Shared table UI components"]
  OrderHelpers["Sorting helpers"]
  ParityCSS["Parity cell stylesheets"]
  Server["Nudge GraphQL API"]
  Postgres["Postgres database"]

  App --> RecordIndex
  RecordIndex --> TableUI
  RecordIndex --> Records
  RecordIndex --> Aggregates
  Aggregates --> FieldDisplay
  Aggregates --> DateFormatter
  FieldDisplay --> FieldDisplay
  RecordIndex --> OrderHelpers
  FieldDisplay --> FieldDisplay
  Records --> QueryBuilder
  Records --> Server
  QueryBuilder --> Server
  RecordIndex --> ParityCSS
  Server --> Postgres
```

**Diagram sources**
- [app.rs:100-200](file://rust/crates/front-app/src/app.rs#L100-L200)
- [record_index.rs:350-500](file://rust/crates/front-app/src/record_index.rs#L350-L500)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [date_format.rs:1-227](file://rust/crates/front-core/src/date_format.rs#L1-L227)
- [record_fields.rs:1-190](file://rust/crates/front-core/src/record_fields.rs#L1-L190)
- [query_builder.rs:1-120](file://rust/crates/front-core/src/query_builder.rs#L1-L120)
- [record_aggregates.rs:1-120](file://rust/crates/front-app/src/record_aggregates.rs#L1-L120)
- [parity-cells.css:1-246](file://rust/crates/front-app/assets/parity-cells.css#L1-L246)

**Section sources**
- [app.rs:1-120](file://rust/crates/front-app/src/app.rs#L1-L120)
- [record_index.rs:350-500](file://rust/crates/front-app/src/record_index.rs#L350-L500)
- [records.rs:1-120](file://rust/crates/front-app/src/records.rs#L1-L120)
- [date_format.rs:1-227](file://rust/crates/front-core/src/date_format.rs#L1-L227)
- [record_fields.rs:1-190](file://rust/crates/front-core/src/record_fields.rs#L1-L190)
- [query_builder.rs:1-120](file://rust/crates/front-core/src/query_builder.rs#L1-L120)
- [table.rs:1-60](file://rust/crates/front-ui/src/components/table.rs#L1-L60)
- [record_aggregates.rs:1-120](file://rust/crates/front-app/src/record_aggregates.rs#L1-L120)
- [parity-cells.css:1-246](file://rust/crates/front-app/assets/parity-cells.css#L1-L246)

## Core Components
The Record Index component owns most user-facing state:

| State | Purpose | Key behavior |
|---|---|---|
| Object metadata | Determines current plural route segment and field definitions | Loaded from workspace metadata; selected by matching `name_plural` |
| View metadata | Supplies configured views, fields, filters, and sorts | Loads default or stored view and falls back to index defaults |
| Columns | Derived from view field configuration | For INDEX views, uses index-specific field discovery; otherwise uses configured view fields |
| Create fields | Derives editable fields for new records | Uses editable field metadata, including defaults and relation option sources |
| Cursor | Tracks last-page position | Extracted from response `pageInfo.endCursor`; drives pagination requests |
| Total count | Displays filtered dataset size | Obtained through `load_record_total_count` and cached in a signal named `total_count` |
| Search and filters | Combine text search, saved view filters, and user filter rules | Combined into a single GraphQL filter before load |
| Sort | Supports built-in presets plus persisted view order | Converts presets to `RecordSortField` then to GraphQL `orderBy`; selected index sort is persisted to the active view |
| Virtual scroll offset and viewport height | Keeps rendered rows visible while scrolling large lists | Updated on scroll events with fixed row height |
| Live update subscription | Re-lists on created/updated/deleted record events for the same query signature | Invalidates metadata and refreshes data when relevant SSE events arrive |

The column configuration system is metadata-driven rather than hard-coded. Fields come from:

- Saved views’ configured fields when present.
- A special INDEX view when key equals `INDEX`.
- Fallback index discovery based on object and workspace metadata.

Field display values use helper functions for label, value display, editing capability detection, and relation traversal. Date and date-time values are no longer displayed as raw ISO strings: they pass through `display_field_value_at`, which routes DATE and DATE_TIME fields to `format_date` and `format_date_time`. These formatters decide between human-readable absolute values and relative distances based on the field’s settings. Sortable fields follow composite type handling: full name sorts first by primary subfield then secondary; address sorts by an enabled or default subfield; currency sorts by amount micros; actor, emails, phones, and links sort by their primary semantic subfields.

**Section sources**
- [record_index.rs:350-520](file://rust/crates/front-app/src/record_index.rs#L350-L520)
- [record_index.rs:520-650](file://rust/crates/front-app/src/record_index.rs#L520-L650)
- [records.rs:80-160](file://rust/crates/front-app/src/records.rs#L80-L160)
- [record_fields.rs:120-190](file://rust/crates/front-core/src/record_fields.rs#L120-L190)
- [date_format.rs:10-85](file://rust/crates/front-core/src/date_format.rs#L10-L85)
- [record_order.rs:60-200](file://rust/crates/front-app/src/record_order.rs#L60-L200)

## Architecture Overview
The record listing lifecycle combines routing, metadata retrieval, view resolution, filtering, sorting, pagination, and rendering.

```mermaid
sequenceDiagram
  participant User as "User"
  participant Index as "RecordIndexPage"
  participant Cache as "WorkspaceMetadata"
  participant FieldDisplay as "display_field_value_at"
  participant DateFormat as "format_date / format_date_time"
  participant RecordsClient as "load_records"
  participant TotalCount as "load_record_total_count"
  participant Aggregates as "aggregate helpers"
  participant MetadataApi as "Metadata API"
  participant Server as "GraphQL API"
  participant DB as "Postgres"
  participant SSE as "Event stream"

  User->>Index: Navigate to /objects/:plural
  Index->>Cache: Load metadata(token)
  Cache-->>Index: Objects and view metadata
  Index->>Index: Resolve view, columns, depth, filters, order
  Index->>RecordsClient: Load first page with filter and orderBy
  Index->>TotalCount: Compute totalCount for the applied filter
  RecordsClient->>Server: FindMany{Object}(first, filter, orderBy)
  TotalCount->>Server: aggregate_query(filter)
  Server->>DB: Execute query
  DB-->>Server: Result with edges and pageInfo
  Server-->>RecordsClient: Paginated response
  RecordsClient-->>Index: Records, endCursor, totalCount
  Index->>Aggregates: Format COUNT totals using total_count
  Aggregates-->>Index: Count formatted with format_count(total_count.max(0))
  Index->>FieldDisplay: Display each field value
  FieldDisplay->>DateFormat: Format DATE or DATE_TIME through settings
  DateFormat-->>FieldDisplay: Human-readable date or relative distance
  Index->>Index: Render virtualized rows and pagination UI

  Note over Index: When user picks Name A-Z, Z-A, Newest first, Oldest first
  Index->>MetadataApi: destroyViewSort for every existing view sort
  Index->>MetadataApi: createViewSort for current view

  SSE-->>Index: Ready event
  Index->>SSE: Register event query with operation signature
  SSE-->>Index: Record event if query matches
  Index->>Cache: Invalidate metadata on metadata change
  Index->>Cache: Refresh records on relevant record event
```

**Diagram sources**
- [record_index.rs:350-800](file://rust/crates/front-app/src/record_index.rs#L350-L800)
- [records.rs:140-220](file://rust/crates/front-app/src/records.rs#L140-L220)
- [records.rs:275-300](file://rust/crates/front-app/src/records.rs#L275-L300)
- [record_aggregates.rs:270-285](file://rust/crates/front-app/src/record_aggregates.rs#L270-L285)
- [record_fields.rs:120-190](file://rust/crates/front-core/src/record_fields.rs#L120-L190)
- [date_format.rs:10-85](file://rust/crates/front-core/src/date_format.rs#L10-L85)
- [query_builder.rs:40-120](file://rust/crates/front-core/src/query_builder.rs#L40-L120)

The page also registers server-sent events when the current object, filter, and order are stable. On relevant created/updated/deleted events, it increments the metadata revision signal so dependent effects reload records with the latest server data. Metadata changes invalidate the workspace cache to reflect dynamic model changes without reloading the whole app.

**Section sources**
- [record_index.rs:560-800](file://rust/crates/front-app/src/record_index.rs#L560-L800)

## Detailed Component Analysis

### Column Configuration System
The Record Index page does not define a fixed column schema. Instead, it derives visible columns through these priorities:

1. If the selected view exists and belongs to the current object, use its configured fields.
2. For the INDEX view key, use index-aware field discovery.
3. Otherwise, fall back to index fields.
4. Depth is increased when any displayed column contains a many-to-one relation.

This enables the same page to render People, Companies, Deals, and arbitrary custom objects whose fields are defined at runtime.

For each column, the page displays a human-readable label through field metadata and renders the field value through a display helper tailored to the field’s type and possible relations.

To customize column visibility in practice, configure a saved view and its fields. For INDEX surfaces, rely on metadata-defined index visibility for the object and workspace. The component explicitly prefers selected view state over stored view state and rejects views bound to other objects, ensuring column sets stay consistent with the active record type.

```mermaid
flowchart TD
  Start["Resolve current object from route"]
  CheckSelected{"Selected view ID<br/>from URL or signal?"}
  FoundSelected{"Found view for current object?"}
  StoredViewId["Read stored view ID"]
  CheckStored{"Found stored view for current object?"}
  SelectIndex["Use INDEX view"]
  FallbackIndex["Fallback to index fields"]
  ChooseFields["Choose view fields or index fields"]
  CalculateDepth{"Any MANY_TO_ONE relation?<br/>Increase depth"}

  Start --> CheckSelected
  CheckSelected -->|Yes| FoundSelected
  CheckSelected -->|No| StoredViewId
  FoundSelected -->|Yes| SelectIndex
  FoundSelected -->|No| StoredViewId
  StoredViewId --> CheckStored
  CheckStored -->|Yes| ChooseFields
  CheckStored -->|No| SelectIndex
  SelectIndex --> FallbackIndex
  FallbackIndex --> ChooseFields
  ChooseFields --> CalculateDepth
```

**Diagram sources**
- [record_index.rs:380-470](file://rust/crates/front-app/src/record_index.rs#L380-L470)

**Section sources**
- [record_index.rs:380-520](file://rust/crates/front-app/src/record_index.rs#L380-L520)

### Row Selection and Bulk Operations
In the analyzed implementation, the table layout includes checkbox cells, but there is no visible bulk-selection toggle, selected-count badge, selection state signal, or bulk-delete action wired into the Record Index component shown here. Rows are navigational links pointing to the record detail page. Existing tests for the broader table module include a skeleton row with a checkbox, but the Record Index implementation under analysis does not currently expose a completed bulk operation workflow.

As a result:

- Checkbox UI is available at the visual level but not presented as a fully implemented selection-and-bulk-action flow in this component.
- Row click navigation remains the primary interaction.
- To implement bulk delete, you would need to add selection state, a command handler to map selected IDs to mutation calls, confirmation feedback, and optimistic or error-driven UI updates. That logic is not present in the analyzed Record Index code.

If building forward, prefer adding:

- A selection state signal bounded by the currently loaded page.
- A clear “Select all on page” control.
- A bulk action menu restricted by user permissions and object mutability.
- Confirmation and status feedback around mutation results.

**Section sources**
- [record_index.rs:1160-1250](file://rust/crates/front-app/src/record_index.rs#L1160-L1250)
- [table.rs:120-220](file://rust/crates/front-ui/src/components/table.rs#L120-L220)

### Sorting by Any Column
Built-in sort presets map to record order entries:

| Preset | Primary sort field | Direction |
|---|---|---|
| Name ascending | Label identifier field | Ascending |
| Name descending | Label identifier field | Descending |
| Newest | Created-at timestamp | Descending |
| Oldest | Created-at timestamp | Ascending |

The component then converts those preset fields into `RecordSortField` values and transforms them through the ordering helpers into GraphQL `orderBy` arrays. Composite fields receive special treatment:

- Full-name fields sort first by the primary subfield and second by the complementary subfield.
- Address fields resolve a valid subfield based on configuration and allowed subfield lists.
- Currency fields sort by amount micros.
- Actor fields sort by associated name.
- Emails, phones, and links sort by their primary semantic subfield.
- Relation fields can be sorted by the target object’s label identifier, recursing into composite label fields.

The table header UI exposes clickable sortable headers through the shared table component and passes sort callback keys upward.

```mermaid
flowchart TD
  UserSort["User selects column sort"]
  ConvertPresets["Convert to RecordSortField values"]
  ApplyCompositeRules["Apply composite subfield rules"]
  BuildOrderArray["Build orderBy array"]
  LoadWithOrder["Reload records with orderBy"]

  UserSort --> ConvertPresets
  ConvertPresets --> ApplyCompositeRules
  ApplyCompositeRules --> BuildOrderArray
  BuildOrderArray --> LoadWithOrder
```

**Diagram sources**
- [record_index.rs:60-130](file://rust/crates/front-app/src/record_index.rs#L60-L130)
- [record_index.rs:1450-1510](file://rust/crates/front-app/src/record_index.rs#L1450-L1510)
- [record_order.rs:120-220](file://rust/crates/front-app/src/record_order.rs#L120-L220)

#### Persistence of Index Page Sorting
When the user chooses a sort through the Record Index select, the choice persists to the active view instead of remaining local-only. The implementation proceeds in two phases:

1. It derives the field identity for the selected preset: the object’s label identifier field for Name A-Z and Name Z-A, and the `createdAt` field for Newest first and Oldest first.
2. It validates that the resolved field exists in the object’s `fields_list` and selects the appropriate direction (`ASC` for Name A-Z and Oldest first, `DESC` for Name Z-A and Newest first).
3. It invokes `set_view_sort` with the current view ID, field metadata ID, direction, and the complete cached view metadata.
4. `set_view_sort` destroys every existing view sort belonging to the target view by calling `DESTROY_VIEW_SORT_MUTATION` once per existing sort.
5. It then creates exactly one new sort for that view using `CREATE_VIEW_SORT_MUTATION`, providing `viewId`, `fieldMetadataId`, and `direction`.
6. After success, the component invalidates the metadata cache and increments the revision signal so subsequent data loads pick up the new view order.

The effective sorting observed by the Record Index comes from three layers:

- The selected view’s persisted sort, read through `view_order_by(&object, &record_metadata.view_metadata, view_id)`.
- Falling back to the component’s local `RecordSort` when the selected view does not produce an order.
- Rendering the computed `orderBy` through `turn_sorts_into_order_by`, which applies composite subfield resolution and generates GraphQL order arrays.

```mermaid
flowchart TD
  Change["User changes Record Index sort select"]
  ResolveField["Resolve field:<br/>label identifier for name sorts,<br/>createdAt for time sorts"]
  Validate{"Field exists in object<br/>metadata?"}
  DirectSort["Call set_view_sort(viewId, fieldMetadataId, direction)"]
  DestroyOld["Destroy every existing view sort for viewId"]
  CreateNew["CreateViewSort(fieldMetadataId, direction)"]
  InvalidateCache["Invalidate metadata cache"]
  ReloadData["Refresh records with updated view sort"]

  Change --> ResolveField --> Validate
  Validate -->|Yes| DirectSort
  DirectSort --> DestroyOld --> CreateNew --> InvalidateCache --> ReloadData
```

**Diagram sources**
- [record_index.rs:1240-1330](file://rust/crates/front-app/src/record_index.rs#L1240-L1330)
- [records.rs:450-470](file://rust/crates/front-app/src/records.rs#L450-L470)

Important behavioral notes:

- Only views bound to the current object participate, because the selected view ID belongs to the selected view metadata derived for the object.
- All earlier view sorts for that view are removed before inserting the new sort; this means multi-view-sort preservation is not supported through this UI path.
- If the field cannot be found in the object metadata, the mutation is not issued locally, though the local `sort` signal has already been updated.
- Successful persistence requires a token, the current metadata snapshot, and a resolved view ID; otherwise the effect exits early.

**Section sources**
- [record_index.rs:1240-1330](file://rust/crates/front-app/src/record_index.rs#L1240-L1330)
- [record_index.rs:400-470](file://rust/crates/front-app/src/record_index.rs#L400-L470)
- [records.rs:420-470](file://rust/crates/front-app/src/records.rs#L420-L470)
- [record_order.rs:60-220](file://rust/crates/front-app/src/record_order.rs#L60-L220)
- [table.rs:60-120](file://rust/crates/front-ui/src/components/table.rs#L60-L120)

### Pagination Behavior with Cursor-Based Navigation
Pagination is handled through cursor-based navigation rather than simple offset paging:

- First page load uses no cursor and includes a request for total count.
- Response parsing extracts an `endCursor` from `pageInfo`.
- A “Load more” button triggers `load_more`, which sends another `load_records` call with `after = cursor`.
- Scroll proximity to the bottom of the container triggers incremental loading for large lists.
- Virtual row rendering avoids mounting every record element by applying fixed-row height and top positioning relative to row index.
- The table footer shows current loaded count against total count and disables load-more when already loading or when no cursor remains.

```mermaid
flowchart TD
  FirstLoad["First page load with no cursor"]
  SetCursor["Set endCursor from pageInfo"]
  ShowTable["Render records with virtual positioning"]
  NearBottom{"Scroll near bottom?"}
  LoadMore["Send next page with after=endCursor"]
  AppendResults["Append or replace records as needed"]
  UpdateCursor["Update cursor from new pageInfo"]
  DisableLoad["Disable when no cursor"]

  FirstLoad --> SetCursor --> ShowTable
  ShowTable --> NearBottom
  NearBottom -->|Yes| LoadMore
  LoadMore --> AppendResults --> UpdateCursor
  UpdateCursor --> DisableLoad
```

**Diagram sources**
- [record_index.rs:750-840](file://rust/crates/front-app/src/record_index.rs#L750-L840)
- [record_index.rs:1170-1250](file://rust/crates/front-app/src/record_index.rs#L1170-L1250)
- [records.rs:250-300](file://rust/crates/front-app/src/records.rs#L250-L300)
- [query_builder.rs:60-120](file://rust/crates/front-core/src/query_builder.rs#L60-L120)

Important behavioral notes:

- The virtual row computation references both the current number of loaded records and viewport geometry, making it suitable for progressive list growth.
- When a fresh load happens (for example, due to changed filters, view, or persisted sort), the component resets cursor, scrolled position, and records to ensure consistency.
- Depth increases only when the column set contains many-to-one relations, improving fetch efficiency by limiting nested relation projection unless actually needed.

**Section sources**
- [record_index.rs:700-860](file://rust/crates/front-app/src/record_index.rs#L700-L860)
- [record_index.rs:1120-1260](file://rust/crates/front-app/src/record_index.rs#L1120-L1260)
- [records.rs:240-300](file://rust/crates/front-app/src/records.rs#L240-L300)

### Search Integration
Search builds a GraphQL filter over searchable fields derived from the object’s metadata. The search term becomes an `ilike` pattern and is applied across supported field types:

- Full name fields expand to firstName and lastName subqueries.
- Multi-value composite fields use their primary semantic subfield, such as primary email, primary phone, or primary link URL.
- Text-like and select fields receive direct pattern matching.
- Relation fields recursively drill into the related object’s label identifier field.
- Multiple predicates are combined with `or` when more than one searchable leaf contributes.

This makes global search effective across standard and custom objects without requiring hard-coded per-object search logic.

```mermaid
flowchart TD
  Input["User enters search text"]
  Normalize["Trim and normalize pattern"]
  DiscoverFields["Discover searchable fields"]
  ExpandType{"Field type expansion"}
  RelationDrill{"Relation field?<br/>Drill into label field"}
  CombinePredicates["Combine into OR filter"]
  MergeWithViewFilter["Merge with view filter and explicit filter rules"]
  ReloadRecords["Reload records with filter"]

  Input --> Normalize --> DiscoverFields --> ExpandType
  ExpandType --> RelationDrill --> CombinePredicates
  CombinePredicates --> MergeWithViewFilter --> ReloadRecords
```

**Diagram sources**
- [record_index.rs:1230-1340](file://rust/crates/front-app/src/record_index.rs#L1230-L1340)

**Section sources**
- [record_index.rs:1230-1340](file://rust/crates/front-app/src/record_index.rs#L1230-L1340)

### Record Creation Buttons and Inline Editing
The Record Index page includes a create modal:

- The modal opens through a user-facing trigger managed by a boolean signal.
- The field set comes from editable fields for the current object.
- Draft state persists inputs until submission.
- Relations support id-style draft keys alongside nested object shapes.
- Submission calls the create mutation and reports creating/error state.

Inline editing in the strict sense — editable cells within the table row — is not directly implemented in the analyzed Record Index code. The show page demonstrates inline editing state management, while the record index focus appears to be listing, navigation, creation, and real-time synchronization. Where inline editing is desired on the index, reuse the field editor and mutate through the shared update helper rather than hand-crafting GraphQL mutation payloads.

```mermaid
sequenceDiagram
  participant User as "User"
  participant Index as "RecordIndexPage"
  participant Editor as "Field editor"
  participant RecordsMut as "Create mutation"
  participant Server as "GraphQL API"

  User->>Index: Click Create
  Index->>Editor: Open modal with editable fields
  User->>Editor: Fill draft fields
  User->>Index: Submit create form
  Index->>RecordsMut: Call create_record with draft payload
  RecordsMut->>Server: CreateOneObject(data)
  Server-->>RecordsMut: New record
  RecordsMut-->>Index: Returned data
  Index->>Index: Close modal and refresh as needed
```

**Diagram sources**
- [record_index.rs:800-860](file://rust/crates/front-app/src/record_index.rs#L800-L860)
- [records.rs:250-280](file://rust/crates/front-app/src/records.rs#L250-L280)

**Section sources**
- [record_index.rs:780-860](file://rust/crates/front-app/src/record_index.rs#L780-L860)
- [records.rs:240-280](file://rust/crates/front-app/src/records.rs#L240-L280)

### Date and Date-Time Cell Rendering
Before the formatting update, people record grid columns such as Creation date could appear as raw ISO timestamps even when the underlying metadata carried `settings.displayFormat=RELATIVE`. The implementation now routes DATE and DATE_TIME fields through `display_field_value_at`, which delegates to `format_date` and `format_date_time`. The formatters read the current time from `current_time_millis()`, return human-readable output, and base relative calculations on UTC rather than the browser timezone.

The display pathway is:

1. The Record Index renders a column cell and asks `display_field_value(field, value)` for its text.
2. `display_field_value` immediately calls `display_field_value_at(field, value, current_time_millis())`.
3. For `DATE_TIME` values, `display_date_time` parses the string and calls `format_date_time`.
4. For `DATE` values, `display_date` parses the string and calls `format_date`.
5. Other types continue to use their specialized renderer, such as full name, emails, links, phones, addresses, currencies, actors, files, select values, and many-to-one relation labels.

```mermaid
flowchart TD
  IndexCell["Index column cell"]
  ValueAt["display_field_value_at(field, value, current_time_millis)"]
  DateOrDateTime{"Field type is<br/>DATE or DATE_TIME?"}
  DateTimeRoute["format_date_time(settings, iso_string, now)"]
  DateRoute["format_date(settings, iso_date, now)"]
  SettingsBranch{"settings.displayFormat == \"RELATIVE\"?"}
  RelativeOutput["Relative distance"]
  AbsoluteOutput["Absolute formatted value"]

  IndexCell --> ValueAt
  ValueAt --> DateOrDateTime
  DateOrDateTime -->|DATE_TIME| DateTimeRoute
  DateOrDateTime -->|DATE| DateRoute
  DateTimeRoute --> SettingsBranch
  DateRoute --> SettingsBranch
  SettingsBranch -->|Yes| RelativeOutput
  SettingsBranch -->|No| AbsoluteOutput
```

**Diagram sources**
- [record_fields.rs:130-190](file://rust/crates/front-core/src/record_fields.rs#L130-L190)
- [date_format.rs:10-85](file://rust/crates/front-core/src/date_format.rs#L10-L85)

#### RELATIVE Branch
When a DATE or DATE_TIME field’s settings contain `displayFormat=RELATIVE`, the formatter chooses a relative representation based on the difference between the field value and the current time.

For dates:

| Distance | Output |
|---|---|
| Same day | Today |
| One day in the past | Yesterday |
| One day in the future | Tomorrow |
| Larger distance | Values such as `3 days ago` or `in about 3 months` |

For date-times:

| Time difference | Example output |
|---|---|
| Less than one minute ago | less than a minute ago |
| Several minutes ago | 5 minutes ago |
| Around an hour ago | about 1 hour ago |
| More than a day | 2 days ago |
| Future time | in about 2 hours |

The relative output uses month abbreviations, ordinal day names where supported, and rounding buckets such as minutes, hours, days, months, and years. Negative differences indicate future times; positive differences say “ago”.

#### DISPLAY Branch
When the setting is absent, null, or anything other than `RELATIVE`, the formatter produces an absolute representation:

| Type | Example output |
|---|---|
| DATE_TIME | `Nov 30, 2026 15:58` |
| DATE | `Nov 30, 2026` |

#### Fallback Behavior
Both formatters preserve unparseable input:

- Unrecognized ISO timestamps or dates are returned as the original string.
- Null values in DATE and DATE_TIME handlers return an empty string.
- Non-string JSON values pass through other field-type renderers rather than being forced into date format.

#### Time Zone Notes
On WebAssembly targets, `current_time_millis()` uses JavaScript’s `Date.now()`, meaning the relative calculation occurs in the browser’s environment. On native targets, it uses `SystemTime` and the resulting time is converted into a UTC `DateTime<Utc>` before comparison. Crucially, relative date comparisons and the internal UTC normalization operate in UTC; upstream Twenty formats dates in the user’s browser timezone, so the current implementation is an open gap where Nudge may render relative dates differently from Twenty depending on deployment context.

| Environment | Current-time source | Relative calculation zone |
|---|---|---|
| Wasm | `js_sys::Date::now()` → milliseconds since Unix epoch | Converted to `DateTime::<Utc>` before comparison |
| Native | `SystemTime::now()` duration since Unix epoch | Explicitly treated as UTC through `DateTime::<Utc>` |
| Upstream Twenty reference | Browser timezone | Not reproduced by the current UTC-based comparison |

#### Evidence Capture
Live parity evidence was captured on 2026-11-30 with the Nudge front-end running under Chrome for Testing and the relative date display format enabled. The capture includes workspace metadata retrieval, authentication flows, object metadata queries, and visible UI text containing relative dates such as “30 minutes ago” alongside record information. The file `rust/parity/ui/nudge-people-wire-relative-date-2026-11-30.json` documents this behavior as the baseline for DATE and DATE_TIME rendering under RELATIVE settings.

**Section sources**
- [record_fields.rs:130-190](file://rust/crates/front-core/src/record_fields.rs#L130-L190)
- [date_format.rs:10-85](file://rust/crates/front-core/src/date_format.rs#L10-L85)
- [date_format.rs:87-149](file://rust/crates/front-core/src/date_format.rs#L87-L149)
- [date_format.rs:192-227](file://rust/crates/front-core/src/date_format.rs#L192-L227)
- [nudge-people-wire-relative-date-2026-11-30.json:480-510](file://rust/parity/ui/nudge-people-wire-relative-date-2026-11-30.json#L480-L510)

### Optimizing Large Datasets with Virtual Scrolling Techniques
The current component implements several performance-conscious patterns aligned with virtual scrolling concepts:

| Technique | Current implementation |
|---|---|
| Fixed row height | Uses `ROW_HEIGHT` to compute top positions and content height. |
| Scroll-triggered rendering window | Calculates `start` and `end` from scroll position, row slot count, and overscan. |
| Incremental list growth | Uses a fixed first-page size and appends additional pages via cursor. |
| Minimum DOM work | Skips heavy rendering by using relative positioning instead of absolute row elements. |
| Efficient metadata fetching | Computes relation depth dynamically to avoid over-fetching deeply nested relations. |

While the table utility module provides reusable slot-window allocation and skeleton row helpers, the Record Index component defines its own scrolling constants and computes virtual row ranges locally. This keeps the listing implementation self-contained but should be evaluated against the shared table helpers if future refactoring aims to consolidate virtualization logic.

Optimization recommendations grounded in the current design:

- Keep row heights uniform to maintain predictable virtual positioning.
- Prefer lazy loading of relation options and expensive column cells only when needed.
- Defer heavy computations in `on_scroll` handlers, for example by throttling scroll processing where appropriate.
- Avoid resetting records unnecessarily during live updates; consider targeted insert/update/remove operations where feasible.
- Use cached column metadata efficiently by avoiding repeated scans of the full object schema.

```mermaid
flowchart TD
  Scroll["Container scroll event"]
  ReadGeometry["Read scrollTop and clientHeight"]
  ComputeRange["Compute start/end rows using row height and overscan"]
  RenderWindow["Render only visible window rows"]
  LoadMoreIfNeeded{"Near bottom?"}
  FetchNext["Fetch next page with cursor"]

  Scroll --> ReadGeometry --> ComputeRange --> RenderWindow
  RenderWindow --> LoadMoreIfNeeded
  LoadMoreIfNeeded -->|Yes| FetchNext
  LoadMoreIfNeeded -->|No| Idle["Keep current view"]
```

**Diagram sources**
- [record_index.rs:70-80](file://rust/crates/front-app/src/record_index.rs#L70-L80)
- [record_index.rs:200-210](file://rust/crates/front-app/src/record_index.rs#L200-L210)
- [record_index.rs:1170-1220](file://rust/crates/front-app/src/record_index.rs#L1170-L1220)
- [table.rs:15-40](file://rust/crates/front-ui/src/components/table.rs#L15-L40)

**Section sources**
- [record_index.rs:70-80](file://rust/crates/front-app/src/record_index.rs#L70-L80)
- [record_index.rs:200-210](file://rust/crates/front-app/src/record_index.rs#L200-L210)
- [record_index.rs:1170-1260](file://rust/crates/front-app/src/record_index.rs#L1170-L1260)
- [table.rs:15-60](file://rust/crates/front-ui/src/components/table.rs#L15-L60)

### Record Index Footer, Total Count, and Aggregate Formatting
The record index footer has changed from reporting the length of the currently loaded page rows to reporting the connection-level filtered total for the entire dataset. This matters when paged grids are used: instead of saying “Showing 1 of 1” for the single row shown on one page, the UI should report the full filtered dataset size, such as “Showing 1 of 482”.

The update involves three cooperating pieces:

1. **Independent total count query**: The component imports and calls `load_record_total_count(&token, &object, filter.clone(), &cancellation)`. This function builds an `aggregate_query` for the object with the same filter used by the page, executes it through `execute_core_document`, and reads `totalCount` from the response root for the plural object name, falling back to `0` when missing.
2. **Signal holding the server-reported total**: The component stores the result in a `RwSignal<i64>` named `total_count`. On successful initial load and Kanban/group loads, it assigns `page.total_count` to the signal; on regular paginated loads, it assigns the separately fetched total count.
3. **Formatted display**: The footer template renders `"Showing {} of {}"` where the left side is `records.len()` (rows currently loaded) and the right side is `total_count.get()`. Aggregate helpers such as COUNT use the same approach: `format_count(total_count.max(0) as f64)`, ensuring negative or malformed values do not produce confusing output.

```mermaid
flowchart TD
  PageLoad["Initial page load"]
  LoadRecords["Call load_records_cancellable"]
  LoadTotal["Call load_record_total_count(filter)"]
  AssignCount["Assign page.total_count to total_count signal"]
  RenderFooter["Render 'Showing {loaded} of {total}'"]
  AggregateCount["COUNT aggregate -> format_count(total_count.max(0))"]

  PageLoad --> LoadRecords
  PageLoad --> LoadTotal
  LoadRecords --> AssignCount
  AssignCount --> RenderFooter
  LoadTotal --> AggregateCount
  AggregateCount --> RenderFooter
```

**Diagram sources**
- [record_index.rs:980-1015](file://rust/crates/front-app/src/record_index.rs#L980-L1015)
- [record_index.rs:2077-2080](file://rust/crates/front-app/src/record_index.rs#L2077-L2080)
- [record_index.rs:2292-2294](file://rust/crates/front-app/src/record_index.rs#L2292-L2294)
- [record_index.rs:2515-2517](file://rust/crates/front-app/src/record_index.rs#L2515-L2517)
- [records.rs:279-300](file://rust/crates/front-app/src/records.rs#L279-L300)
- [record_aggregates.rs:270-285](file://rust/crates/front-app/src/record_aggregates.rs#L270-L285)
- [record_aggregates.rs:282-290](file://rust/crates/front-app/src/record_aggregates.rs#L282-L290)

Key behavioral implications:

- The left side of the footer still describes what is present in the current page or group.
- The right side describes the overall filtered result set reported by the server.
- If the connection returns no `totalCount`, `load_record_total_count` yields `0`, and the aggregate formatter clamps it to non-negative output through `total_count.max(0)`.
- Changes to filter, view, sort, search, object, or group values cause a new total count to be requested independently from the page-load query.

In addition, the record index table layout now has parity styles under `rust/crates/front-app/assets/parity-cells.css`. The stylesheet covers:

- `.record-index-toolbar`: flex-aligned toolbar container with fixed height and border.
- `.record-index-toolbar-actions`: toolbar action alignment and gap.
- `.record-sort-bar`: sortable bar container and separator.
- `.record-table-head span.record-header-cell`: header cell sizing, overflow, background, and border.
- `.record-table-row span.record-table-cell`: row cell sizing and text overflow.
- `.record-table-cell-display` and `.record-table-cell-inner`: inner cell alignment and truncation.
- `.t-avatar-root`, `.t-avatar-image`, and `.t-avatar-fallback`: avatar shape, border radius, color, fallback text weight, and responsive sizing.
- `.t-chip` variants and `.t-chip-label`: chip padding, corner shape, weight, color, background, outline, and truncated label handling.

These selectors are designed to make the record index toolbar, header, row cells, avatars, and chips align visually with upstream layouts without changing data flow.

**Section sources**
- [record_index.rs:980-1015](file://rust/crates/front-app/src/record_index.rs#L980-L1015)
- [record_index.rs:2070-2090](file://rust/crates/front-app/src/record_index.rs#L2070-L2090)
- [record_index.rs:2280-2298](file://rust/crates/front-app/src/record_index.rs#L2280-L2298)
- [record_index.rs:2510-2520](file://rust/crates/front-app/src/record_index.rs#L2510-L2520)
- [records.rs:279-300](file://rust/crates/front-app/src/records.rs#L279-L300)
- [record_aggregates.rs:270-290](file://rust/crates/front-app/src/record_aggregates.rs#L270-L290)
- [parity-cells.css:1-246](file://rust/crates/front-app/assets/parity-cells.css#L1-L246)

### Example Customization Guides

#### Customizing Column Visibility
- Define a saved view for the target object.
- Configure the desired fields, visibility, and order inside that view.
- Navigate to the record index and activate that view so the component loads its field set.
- For INDEX surfaces, verify index metadata and workspace configuration determine which fields are considered index-appropriate.
- Avoid manually hard-coding columns in the Record Index component unless you intentionally want to bypass view-driven configuration.

Relevant implementation locations:
- Preferred view resolution and field loading occur in the component effect responsible for initial load.
- INDEX versus saved-view field paths differ in whether they call index-aware discovery or view-scoped fields.

**Section sources**
- [record_index.rs:380-520](file://rust/crates/front-app/src/record_index.rs#L380-L520)

#### Configuring Sortable Fields
- Use built-in presets for label identity and timestamp-based ordering.
- For custom objects, ensure the label identifier field is correctly set in the object’s metadata so name-based sort has a meaningful source.
- For composite fields, rely on existing helper resolution for full name, address, currency, actor, emails, phones, and links.
- For relation fields, sorting uses the target object’s label identifier field through helper functions.
- Persist the final `orderBy` array in the view metadata where applicable so users get consistent experience across sessions.

Index page sorting specifically persists through the view sort mutations rather than keeping order local to the page instance. This means the chosen preset affects the current view and subsequent reloads will observe the resulting order through `view_order_by`.

**Section sources**
- [record_index.rs:60-130](file://rust/crates/front-app/src/record_index.rs#L60-L130)
- [record_index.rs:1240-1330](file://rust/crates/front-app/src/record_index.rs#L1240-L1330)
- [record_index.rs:1440-1510](file://rust/crates/front-app/src/record_index.rs#L1440-L1510)
- [records.rs:420-470](file://rust/crates/front-app/src/records.rs#L420-L470)
- [record_order.rs:60-220](file://rust/crates/front-app/src/record_order.rs#L60-L220)

#### Implementing Bulk Delete Operations
There is no bulk delete implementation in the analyzed component. To add it:

1. Introduce a selection state signal for selected record IDs.
2. Add checkboxes and a select-all control tied to the selection signal.
3. Restrict bulk actions based on object mutability and user permissions.
4. Map selected IDs to individual deletions using existing record action or delete mutation patterns found in the wider codebase.
5. Provide confirmation dialog, progress indication, and success/error feedback.
6. After successful deletions, refresh records, preserve cursor and search state, and clear selection.

Do not send unrelated mutations concurrently without debouncing or confirmation, because record index data may be actively refreshed by live SSE events.

**Section sources**
- [record_index.rs:1160-1260](file://rust/crates/front-app/src/record_index.rs#L1160-L1260)
- [query_builder.rs:160-220](file://rust/crates/front-core/src/query_builder.rs#L160-L220)

## Dependency Analysis
The Record Index depends on several layers:

| Layer | Responsibility | Relationship to Record Index |
|---|---|---|
| App bootstrap | Provides contexts and URL/config helpers | Supplies authentication, workspace metadata cache, and server URL |
| Workspace metadata cache | Caches objects, views, view fields, filters, and sorts | Prevents redundant metadata fetches and coordinates invalidation |
| Records client | Executes GraphQL queries and mutations | Builds `find_many_query`, creates records, updates records, extracts cursors, persists view sorts |
| Total count client | Queries aggregated total count | Reads server-reported `totalCount` for the applied filter |
| Field display helpers | Formats values for composite, relation, and date-related fields | Drives human-readable rendering in the index |
| Aggregate helpers | Formats COUNT and aggregate values | Uses `format_count(total_count.max(0))` for consistent numeric display |
| Date formatter | Converts raw date strings to absolute or relative forms | Consumed by DATE and DATE_TIME field rendering |
| Query builder | Serializes structured query arguments into GraphQL documents | Encodes filter, orderBy, first, after, offset, depth, and total count |
| Sorting helpers | Resolves composite field ordering and relation ordering | Translates high-level sort intent to low-level GraphQL order arrays |
| Table UI helpers | Defines common constants and shared table structure | Used by table-related parts of the UI crate, influencing design decisions |
| Parity stylesheets | Styles toolbar, headers, row cells, avatars, and chips | Aligns index UI appearance with upstream design |
| SSE layer | Delivers live updates | Causes the index to refresh when relevant server-side mutations occur |

```mermaid
graph LR
  RecordIndex["Record Index"]
  AuthState["AuthState"]
  MetaCache["WorkspaceMetadata"]
  RecordsClient["Records client"]
  TotalCountClient["Total count client"]
  Aggregates["Aggregate helpers"]
  FieldDisplay["Field display helpers"]
  DateFormat["Date formatter"]
  QueryBuilder["Query builder"]
  ParityCSS["Parity cell stylesheets"]
  SSE["SSE event stream"]

  RecordIndex --> AuthState
  RecordIndex --> MetaCache
  RecordIndex --> RecordsClient
  RecordIndex --> TotalCountClient
  RecordIndex --> Aggregates
  RecordIndex --> FieldDisplay
  RecordIndex --> ParityCSS
  Aggregates --> FieldDisplay
  Aggregates --> DateFormat
  RecordsClient --> QueryBuilder
  TotalCountClient --> RecordsClient
  RecordIndex --> SSE
```

**Diagram sources**
- [app.rs:100-200](file://rust/crates/front-app/src/app.rs#L100-L200)
- [record_index.rs:350-800](file://rust/crates/front-app/src/record_index.rs#L350-L800)
- [record_index.rs:980-1015](file://rust/crates/front-app/src/record_index.rs#L980-L1015)
- [records.rs:140-220](file://rust/crates/front-app/src/records.rs#L140-L220)
- [records.rs:279-300](file://rust/crates/front-app/src/records.rs#L279-L300)
- [record_aggregates.rs:270-290](file://rust/crates/front-app/src/record_aggregates.rs#L270-L290)
- [record_fields.rs:130-190](file://rust/crates/front-core/src/record_fields.rs#L130-L190)
- [date_format.rs:10-85](file://rust/crates/front-core/src/date_format.rs#L10-L85)
- [query_builder.rs:40-120](file://rust/crates/front-core/src/query_builder.rs#L40-L120)
- [parity-cells.css:1-246](file://rust/crates/front-app/assets/parity-cells.css#L1-L246)

Potential coupling concerns:

- Heavy reliance on metadata: the index behavior changes when objects, views, or fields are modified at runtime.
- Tight association between view metadata and rendering shape: column changes affect table structure directly.
- Sorting is now coupled to persisted view sorts through `set_view_sort`; mutating view order removes prior view sorts and writes exactly one new entry.
- Date formatting is decoupled from the Record Index but still depends on field metadata settings; changing those settings alters the displayed string.
- Live updates depend on exact query signatures being re-registered; order or filter changes must trigger registration cleanup.
- Total count is now a separate server request; failures or mismatched filters can cause the footer to show a disconnected total if error handling is not uniform.
- Parity CSS is additive visual styling and does not change data flow, but renaming class names in the index markup could break the expected visual alignment.

**Section sources**
- [record_index.rs:350-800](file://rust/crates/front-app/src/record_index.rs#L350-L800)
- [record_index.rs:980-1015](file://rust/crates/front-app/src/record_index.rs#L980-L1015)
- [record_index.rs:1240-1330](file://rust/crates/front-app/src/record_index.rs#L1240-L1330)
- [records.rs:80-160](file://rust/crates/front-app/src/records.rs#L80-L160)
- [records.rs:279-300](file://rust/crates/front-app/src/records.rs#L279-L300)
- [records.rs:420-470](file://rust/crates/front-app/src/records.rs#L420-L470)
- [record_aggregates.rs:270-290](file://rust/crates/front-app/src/record_aggregates.rs#L270-L290)
- [query_builder.rs:40-120](file://rust/crates/front-core/src/query_builder.rs#L40-L120)
- [parity-cells.css:1-246](file://rust/crates/front-app/assets/parity-cells.css#L1-L246)

## Performance Considerations
- Use metadata caching effectively. Reuse `WorkspaceMetadata::load` rather than repeatedly querying objects/views separately.
- Control relation depth. Increase depth only when columns require many-to-one relation display.
- Keep pagination finite. Do not paginate forever without respecting lack of an `endCursor`.
- Limit reactive recalculation in scroll handlers. The component reads scroll properties and viewport size on each scroll event; avoid doing heavy work there.
- Prefer efficient field lookup. Cache resolved column lists for a given view and object where possible, especially during frequent rerenders.
- Optimize search predicate building. Large numbers of searchable fields can produce wide `or` filters; consider limiting search scope when necessary.
- Balance live updates and network traffic. Each relevant record event causes a refresh; coordinate with deduplication or debounce if multiple events arrive quickly.
- Align virtualization constants with actual row heights. Changing `ROW_HEIGHT` requires consistent use across content height, positioning, and slot calculation.
- Treat sort persistence as a server-write operation. Selecting a sort triggers destruction of all existing view sorts and creation of one new sort; batch further UI changes when updating several view settings at once to reduce unnecessary mutations.
- Avoid recomputing date formatting unnecessarily. Relative date output depends on `current_time_millis()`, so stale display windows should be recreated when timing-sensitive presentation needs refresh.
- Account for independent total count queries. Since the footer total is fetched separately, avoid excessive concurrent aggregations by ensuring filter and object changes cancel or deduplicate pending requests where appropriate.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely cause | Resolution |
|---|---|---|
| Page says object was not found | Route plural does not match any loaded object’s `name_plural` | Verify the route segment and ensure the object exists in workspace metadata. |
| No records appear after filters | Filter produces empty result set | Inspect combined filter construction and text predicate generation. |
| Sorting does nothing | Label identifier field missing or unsupported sort rule | Confirm object’s label identifier field exists and the sort helper returns non-empty entries. |
| Selected index sort disappears after refresh | Active view sort was destroyed or no view ID was resolved | Ensure the view ID is known and that `set_view_sort` succeeds; check for missing field ID or missing token. |
| “Loading…” never completes | Metadata cache timed out or query failed | Check workspace metadata loading and GraphQL errors; look at error signal. |
| Cursor disappears but more records exist | Server returned no `endCursor` or previous cursor was lost | Inspect response pagination shape and avoid clearing cursor incorrectly. |
| Live updates do not refresh | Event stream registration mismatch or wrong object/filter/order signature | Ensure session is established and query signature matches current filter and order. |
| Table feels slow with thousands of rows | Too many DOM nodes or excessive relation depth | Validate virtual row window usage and reduce unnecessary nested relation loading. |
| Create modal fails silently | Mutation returned unexpected shape or field payload is incomplete | Inspect mutation response and ensure draft fields map correctly to editable field metadata. |
| Dates show raw ISO strings | Field settings do not include `displayFormat=RELATIVE` or input string is unparsable | Verify field settings and confirm the value can be parsed as a date or date-time. |
| Relative dates feel inconsistent across environments | UTC-based relative comparison differs from browser-timezone formatting used by upstream Twenty | Treat this as an open parity gap; alignment may require timezone-aware relative comparison in the future. |
| Footer shows “Showing N of M” where M seems stale | New filter/sort/load triggered a new total count query that arrived out of order or failed | Ensure `total_count` is assigned from the successful load that corresponds to the current filter and object; inspect errors from `load_record_total_count`. |
| COUNT aggregates report zero | Connection response lacked `totalCount` or the filtered dataset was empty | Check server pagination shape; remember `format_count(total_count.max(0))` preserves non-negative counts. |
| Record index visuals look misaligned | Missing parity style hooks or renamed classes | Verify presence of `.record-index-toolbar`, `.record-table-head .record-header-cell`, `.record-table-row .record-table-cell`, `.t-avatar-root`, and `.t-chip` selector paths. |

Key troubleshooting entry points:

- Error state is surfaced through an error signal and rendered conditionally.
- Metadata invalidation propagates through `WorkspaceMetadata::invalidate` and the revision signal.
- Cursor and total count come from parsed GraphQL pagination responses.
- Live updates propagate readiness, record events, and metadata changes.
- View sort persistence failures surface through the component’s error signal after attempting the destructive and create mutations.
- Unexpected date strings are usually field-metadata or parser issues rather than a Record Index bug; inspect `display_field_value_at` and `date_format.rs` for parse or settings branches.
- Incorrect totals often originate from a missing `totalCount` field, a stale signal assignment, or a request cancellation mismatch.
- Visual inconsistencies in index headers, row cells, avatars, and chips should be checked against `parity-cells.css`.

**Section sources**
- [record_index.rs:470-650](file://rust/crates/front-app/src/record_index.rs#L470-L650)
- [record_index.rs:980-1015](file://rust/crates/front-app/src/record_index.rs#L980-L1015)
- [record_index.rs:1240-1330](file://rust/crates/front-app/src/record_index.rs#L1240-L1330)
- [record_fields.rs:130-190](file://rust/crates/front-core/src/record_fields.rs#L130-L190)
- [date_format.rs:10-85](file://rust/crates/front-core/src/date_format.rs#L10-L85)
- [date_format.rs:192-227](file://rust/crates/front-core/src/date_format.rs#L192-L227)
- [records.rs:100-180](file://rust/crates/front-app/src/records.rs#L100-L180)
- [records.rs:279-300](file://rust/crates/front-app/src/records.rs#L279-L300)
- [records.rs:250-323](file://rust/crates/front-app/src/records.rs#L250-L323)
- [records.rs:420-470](file://rust/crates/front-app/src/records.rs#L420-L470)
- [record_aggregates.rs:270-290](file://rust/crates/front-app/src/record_aggregates.rs#L270-L290)
- [parity-cells.css:1-246](file://rust/crates/front-app/assets/parity-cells.css#L1-L246)

## Conclusion
The Record Index page is a metadata-driven tabular listing for standard and custom objects in Nudge CRM. It composes workspace metadata, saved views, field display helpers, sorting utilities, cursor-based pagination, search integration, and live updates into a coherent user interface. Its strengths include strong metadata alignment, sensible defaults for composite fields, efficient page traversal through cursors, and a clean separation between view configuration and rendering.

The most notable recent change to the page is that DATE and DATE_TIME columns are no longer rendered as raw ISO strings when field metadata carries `settings.displayFormat=RELATIVE`. The display helper routes these fields to `format_date` and `format_date_time`, producing either absolute values like `Nov 30, 2026` and `Nov 30, 2026 15:58`, or relative labels such as `Today`, `Yesterday`, `30 minutes ago`, or `about X days` depending on the field’s display settings. Untyped input values are preserved, while parse failures and null inputs remain safe.

A parallel change to the record index footer separates the count of loaded rows from the server-reported filtered total. The component now fetches `totalCount` independently via `load_record_total_count`, stores it in the `total_count` signal, and displays `"Showing {records.len()} of {total_count}"`. Aggregate helpers such as COUNT render the connected total through `format_count(total_count.max(0) as f64)`, so paged grids show the full dataset size rather than just the rows currently mounted. Visual alignment for the index toolbar, table headers, row cells, avatars, and chips is supported by parity styles under `parity-cells.css`.

Sorting selected through the Record Index is also no longer purely local: choosing A-Z, Z-A, Newest first, or Oldest first persists to the active view by removing every existing view sort and creating a new view sort for the corresponding label identifier field or `createdAt`. This makes view-based order durable across reloads, while the rendering layer still composes view metadata order with local sort logic and composite field helpers.

Current limitations include absence of a complete bulk-selection and bulk-delete UX, absence of true inline cell editing in the index, a mix of shared and local virtualization constants, an independent total count request that may race with page loads, and an open parity gap where relative dates are compared in UTC rather than the user’s browser timezone. Future work should consolidate virtual scrolling logic with the shared table primitives, extend selection and bulk operations thoughtfully, continue leveraging metadata-first design so People, Companies, Deals, and future custom objects share one robust index foundation, evaluate timezone-aligned relative formatting against upstream Twenty, consider coordinating total count freshness with page loads, and balance parity styling with existing markup without breaking downstream consumers.