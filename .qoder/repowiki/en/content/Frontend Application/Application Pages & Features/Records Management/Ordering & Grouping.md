# Ordering & Grouping

<cite>
**Referenced Files in This Document**
- [hotkeys.rs](file://rust/crates/front-app/src/hotkeys.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [record_order.rs](file://rust/crates/front-app/src/record_order.rs)
- [projection.rs](file://rust/crates/front-core/src/projection.rs)
- [query_builder.rs](file://rust/crates/front-core/src/query_builder.rs)
- [metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [group_by.rs](file://rust/crates/server/src/query/runner/group_by.rs)
- [order.rs](file://rust/crates/server/src/query/order/mod.rs)
- [sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure and Relevant Modules](#project-structure-and-relevant-modules)
3. [User Interaction Model](#user-interaction-model)
4. [Grid Hotkey System](#grid-hotkey-system)
5. [Row Selection and Range Selection](#row-selection-and-range-selection)
6. [Selection Navigation with Keyboard Focus](#selection-navigation-with-keyboard-focus)
7. [Frontend Ordering Pipeline](#frontend-ordering-pipeline)
8. [Projection System](#projection-system)
9. [Backend Query Translation](#backend-query-translation)
10. [Grouping and Aggregation](#grouping-and-aggregation)
11. [Saved View Sorting](#saved-view-sorting)
12. [Performance Considerations](#performance-considerations)
13. [Implementation Examples and Best Practices](#implementation-examples-and-best-practices)
14. [Verification Drivers and Parity Notes](#verification-drivers-and-parity-notes)
15. [Troubleshooting Guide](#troubleshooting-guide)
16. [Conclusion](#conclusion)

## Introduction
This document explains how Nudge orders, groups, projects, persists, and interacts with record views. It focuses on:

- Sorting records by one or multiple columns with ascending, descending, and explicit NULL positioning control.
- Grouping categorical records into hierarchical buckets for display and analysis.
- Saving favorite sorts as part of a view’s metadata so users can quickly return to their preferred order.
- The row-level hotkey system used for selection, range selection, and keyboard navigation in the record grid.
- Translating UI-level sort and group specifications into efficient GraphQL and SQL queries.
- Optimizing grouped views, calculated fields, NULL ordering, and large dataset traversal.

Nudge is described in its repository documentation as an Rust-based CRM server built on Postgres, GraphQL and REST APIs, cursor pagination, filtering, ordering, grouping, and saved views, together with a frontend that ships as static assets.

**Section sources**
- [README.md:1-15](file://README.md#L1-L15)
- [README.md:57-79](file://README.md#L57-L79)

## Project Structure and Relevant Modules
The ordering, grouping, and grid interaction system spans three layers:

| Layer | Responsibility | Key files |
|---|---|---|
| Frontend UI state | Sort field selection, direction, sub-field resolution, group-by selection, and saved view loads. | `rust/crates/front-app/src/record_order.rs`, `rust/crates/front-app/src/record_views.rs` |
| Grid interaction layer | Keyboard shortcuts, row toggling, range selection, and focus movement between visible rows. | `rust/crates/front-app/src/hotkeys.rs`, `rust/crates/front-app/src/record_index.rs` |
| Frontend data layer | Field projection, default query arguments, GraphQL request building. | `rust/crates/front-core/src/projection.rs`, `rust/crates/front-core/src/metadata_store.rs` |
| Server execution | ORDER BY parsing, cursor tiebreakers, GROUP BY translation, permission checks, aggregation, and SQL generation. | `rust/crates/server/src/query/runner/find_many.rs`, `rust/crates/server/src/query/runner/group_by.rs`, `rust/crates/server/src/query/order/mod.rs`, `rust/crates/server/src/query/repository/sql.rs` |

```mermaid
graph TB
    User["User selects columns, directions, groups, or grid keys"]
    GridHotkeys["Grid hotkey specs"]
    RowHandler["Record table keydown handler"]
    FrontOrder["Frontend record ordering logic"]
    Projection["Field projection system"]
    MetadataStore["Saved view metadata store"]
    RunnerFindMany["Server find_many runner"]
    OrderModule["Order helper module"]
    GroupByRunner["GROUP BY runner"]
    SqlRepo["Postgres SQL execution"]

    User --> GridHotkeys
    GridHotkeys --> RowHandler
    RowHandler --> FrontOrder
    FrontOrder --> Projection
    RowHandler --> MetadataStore
    Projection --> RunnerFindMany
    RunnerFindMany --> OrderModule
    GroupByRunner --> SqlRepo
```

**Diagram sources**
- [hotkeys.rs:1-96](file://rust/crates/front-app/src/hotkeys.rs#L1-L96)
- [hotkeys.rs:198-268](file://rust/crates/front-app/src/hotkeys.rs#L198-L268)
- [record_index.rs:1638-1649](file://rust/crates/front-app/src/record_index.rs#L1638-L1649)
- [record_index.rs:2580-2631](file://rust/crates/front-app/src/record_index.rs#L2580-L2631)
- [record_order.rs:13-89](file://rust/crates/front-app/src/record_order.rs#L13-L89)
- [projection.rs:1-120](file://rust/crates/front-core/src/projection.rs#L1-L120)
- [metadata_store.rs:171-224](file://rust/crates/front-core/src/metadata_store.rs#L171-L224)

**Section sources**
- [hotkeys.rs:1-96](file://rust/crates/front-app/src/hotkeys.rs#L1-L96)
- [hotkeys.rs:198-268](file://rust/crates/front-app/src/hotkeys.rs#L198-L268)
- [record_index.rs:1638-1649](file://rust/crates/front-app/src/record_index.rs#L1638-L1649)
- [record_index.rs:2580-2631](file://rust/crates/front-app/src/record_index.rs#L2580-L2631)
- [record_order.rs:13-89](file://rust/crates/front-app/src/record_order.rs#L13-L89)
- [projection.rs:1-120](file://rust/crates/front-core/src/projection.rs#L1-L120)
- [metadata_store.rs:171-224](file://rust/crates/front-core/src/metadata_store.rs#L171-L224)

## User Interaction Model
Users configure ordering and grouping through the CRM record interfaces, and the record table supports keyboard-driven row selection and navigation when merging is available.

| Feature | User action | Internal result |
|---|---|---|
| Column sorting | Choose one or more columns and select ascending or descending order. | A list of `RecordSortField` values with directional preferences. |
| Composite column sorting | Sort full name, address, currency, actor, link collections, emails, or phones. | Resolved sub-fields such as `firstName`, `addressCity`, `amountMicros`, `primaryEmail`, or `primaryPhoneNumber`. |
| Relation sorting | Sort by a related object’s label identifier. | Expansion into the target object’s primary sortable property or fallback relation ID. |
| Grouping | Select a categorical field to organize records hierarchically. | Client-side grouping over already fetched records, using displayed string labels. |
| Saved views | Store filters, fields, sorts, and groups under a named view. | Persistent `viewSort` metadata entries attached to a view. |
| Row toggle | Press `x` while the row is focused. | Toggles the current record’s checkbox selection. |
| Range selection | Hold Shift and press `X`, targeting the currently focused row. | Extends the existing selection from the first selected row to the current index. |
| Select all | Press `Ctrl+A` or `Meta+A`. | Selects every visible record up to the merge limit. |
| Reset selection | Press `Escape` while inside the table region. | Calls the view’s reset-selection callback. |
| Move focus upward | Press `ArrowUp` or `k`. | Focuses the previous mounted `.record-table-row`. |
| Move focus downward | Press `ArrowDown` or `j`. | Focuses the next mounted `.record-table-row`. |

In tables and kanban lists, each row is formatted through the shared display logic so grouping keys remain readable even when underlying values are missing.

**Section sources**
- [record_order.rs:13-89](file://rust/crates/front-app/src/record_order.rs#L13-L89)
- [record_order.rs:90-200](file://rust/crates/front-app/src/record_order.rs#L90-L200)
- [hotkeys.rs:1-96](file://rust/crates/front-app/src/hotkeys.rs#L1-L96)
- [hotkeys.rs:198-268](file://rust/crates/front-app/src/hotkeys.rs#L198-L268)
- [record_index.rs:1638-1649](file://rust/crates/front-app/src/record_index.rs#L1638-L1649)
- [record_index.rs:2580-2631](file://rust/crates/front-app/src/record_index.rs#L2580-L2631)
- [metadata_store.rs:171-224](file://rust/crates/front-core/src/metadata_store.rs#L171-L224)

## Grid Hotkey System
The record-grid hotkey system is ported from Twenty 2.61 and implemented in `rust/crates/front-app/src/hotkeys.rs`. It defines a declarative specification format for matching keyboard events without coupling user-facing labels to internal modifier semantics.

### Data Model
At the center is `HotkeySpec`, which stores a vector of alternates. Each `Alternate` captures:

- A key match, either a specific normalized key name or a wildcard `*`.
- Required modifiers.
- Whether the alternate requires modifiers at all.

Modifiers are represented by `Modifiers { ctrl, meta, shift, alt }`, derived directly from a browser `KeyboardEvent`:

| Event property | Meaning |
|---|---|
| `ctrl_key()` | Maps to `ctrl`. |
| `meta_key()` | Maps to `meta`. |
| `shift_key()` | Maps to `shift`. |
| `alt_key()` | Maps to `alt`. |

```mermaid
classDiagram
    class Modifiers {
        +bool ctrl
        +bool meta
        +bool shift
        +bool alt
        +from_event(event)
    }

    class KeyMatch {
        <<enum>>
        Any
        Named(String)
    }

    class Alternate {
        +KeyMatch key
        +Modifiers mods
        +bool has_mods
        +matches(key, mods)
    }

    class HotkeySpec {
        +Vec~Alternate~ alternates
        +parse(spec)
        +matches(key, mods)
        +matches_event(event)
    }

    HotkeySpec --> Alternate : "contains"
    Alternate --> KeyMatch : "uses"
    Alternate --> Modifiers : "requires"
```

**Diagram sources**
- [hotkeys.rs:1-96](file://rust/crates/front-app/src/hotkeys.rs#L1-L96)

### Spec Syntax
A hotkey spec string supports comma-separated alternates, additive plus-separated modifiers, aliases, case-insensitive key names, blank-token normalization, and a wildcard alternate:

| Syntax | Example | Behavior |
|---|---|---|
| Bare key | `x` | Matches only when no modifiers are pressed. |
| Modified key | `shift+x` | Requires Shift plus the specified key. |
| Multiple modifiers | `ctrl+Enter` | Requires Ctrl and Enter. |
| Comma-separated alternates | `ctrl+Enter, meta+Enter` | Matches either alternate. |
| Modifier alias | `ctrl`, `control`, `meta`, `cmd`, `command`, `super`, `mod`, `option` | All normalize to the same modifier. |
| Space token | `space` | Normalizes to the space bar. |
| Wildcard | `*` | Matches any key with no required modifiers unless combined with a bare key syntax; as an entire alternate it acts as a catchall for its modifier requirements. |
| Case-insensitive keys | `ArrowDown`, `arrowdown`, `j` | Keys are lowercased before matching. |

Parsing proceeds by splitting on commas, then trimming and filtering empty tokens. Each alternate splits on `+`; everything except the last token is interpreted as modifiers, while the last token becomes either `*` or a normalized named key. If a non-modifier token appears among modifier positions, parsing fails silently for that alternate.

### Matching Rules
An `Alternate` matches a runtime event when:

1. The wildcard alternate (`*`) always matches.
2. A named key alternate first normalizes the incoming key.
3. If the alternate declares modifiers, each declared modifier must be present and unset modifiers must be absent.
4. If the alternate declares no modifiers, the event must have zero modifiers.

This distinction matters for upstream input written as `ctrl+Enter, meta+Enter` versus a bare `Enter`: a bare alternate accepts only `ENTER` with no modifiers, while `ctrl+Enter` accepts `Enter` only when Ctrl is active.

**Section sources**
- [hotkeys.rs:1-96](file://rust/crates/front-app/src/hotkeys.rs#L1-L96)
- [hotkeys.rs:172-196](file://rust/crates/front-app/src/hotkeys.rs#L172-L196)
- [hotkeys.rs:201-268](file://rust/crates/front-app/src/hotkeys.rs#L201-L268)

## Row Selection and Range Selection
The record table in `record_index.rs` wires four primary selection-related specs:

| Specification | Intent | Effect |
|---|---|---|
| `x` | Toggle current row | Calls `on_row_toggle` with the record and its opposite checkbox state. |
| `shift+x` | Range-select from anchor | Finds the first selected row and fills the range between anchor and current index. |
| `ctrl+a, meta+a` | Select all visible | Calls `on_select_all(true)` if enabled. |
| `Escape` | Reset selection | Calls `on_reset_selection(())`. |

These specs are stored locally through `StoredValue::new_local(HotkeySpec::parse(...))` so they can be reused across event handlers.

### Row Toggle
When the focused row receives `x`:

1. The handler confirms the event target is within `.record-table-row`.
2. It skips inner interactive elements such as inputs, buttons, and anchors.
3. It reads the row’s `data-record-id`.
4. It looks up the corresponding record from the current `records` signal.
5. It toggles the record in the table state’s selected list via `on_row_toggle`.

### Range Selection
Shift-based range selection works from the first selected row:

1. `on_select_range(to_index)` is created once and invoked for `shift+x`.
2. It finds the anchor row by scanning visible records for a currently selected record ID.
3. If no anchor exists, it adds the target record itself if the total selection would remain below `MAX_MERGE_RECORDS`.
4. If an anchor exists, it computes the lower and upper bounds of `[anchor..=to_index]`.
5. It scans visible records inside that range, skipping already-selected IDs and stopping when the merge-selection cap is reached.
6. It refreshes selection through the shared refresh callback.

### Select All
Select-all triggers call `on_select_all.run(true)`. The visible selection logic behind this callback iterates records, collects visible record IDs, removes non-visible IDs from the selected set, and appends remaining visible IDs up to merge-selection limits.

**Section sources**
- [record_index.rs:1512-1630](file://rust/crates/front-app/src/record_index.rs#L1512-L1630)
- [record_index.rs:2580-2631](file://rust/crates/front-app/src/record_index.rs#L2580-L2631)

## Selection Navigation with Keyboard Focus
Focus movement is intentionally decoupled from selection. Arrow-key and vim-style navigation commands do not modify the selected records; they move DOM focus between mounted row elements.

### Navigation Specifiers
| Command | Alternate syntax | Target |
|---|---|---|
| Move up | `ArrowUp, k` | Previous mounted `.record-table-row`. |
| Move down | `ArrowDown, j` | Next mounted `.record-table-row`. |

These handlers use `event.prevent_default()` so scrolling is avoided during intentional navigation.

### Focus Adjacency Algorithm
`focus_adjacent_row(row, delta)` implements deterministic row traversal:

1. Get the focused row’s parent element.
2. Query all descendants matching `.record-table-row`.
3. Convert the focused node to a `web_sys::Node`.
4. Iterate the NodeList to find the focused index.
5. Compute the next index by adding `delta`.
6. Validate bounds against the number of matched rows.
7. Cast the target to `HtmlElement`.
8. Call `element.focus()` and return its success result.

If any step fails—missing parent, missing selector, invalid node reference, out-of-bounds index, wrong DOM type—the function returns `false`.

```mermaid
flowchart TD
    Start(["focused_row"]) --> Parent["Parent element"]
    Parent --> Selector[".record-table-row"]
    Selector --> Nodes["DOM NodeList"]
    Nodes --> FindIndex["Find focused row index"]
    FindIndex --> Bounds{"next_index valid?"}
    Bounds --> No["Return false"]
    Bounds --> Yes["Read next node"]
    Yes --> Cast{"HtmlElement cast?"}
    Cast --> No
    Cast --> Yes["Call element.focus()"]
    element_focus["element.focus()"] --> Return["Return success"]
```

**Diagram sources**
- [hotkeys.rs:198-268](file://rust/crates/front-app/src/hotkeys.rs#L198-L268)

**Section sources**
- [hotkeys.rs:198-268](file://rust/crates/front-app/src/hotkeys.rs#L198-L268)
- [record_index.rs:1638-1649](file://rust/crates/front-app/src/record_index.rs#L1638-L1649)
- [record_index.rs:2580-2631](file://rust/crates/front-app/src/record_index.rs#L2580-L2631)

## Frontend Ordering Pipeline
The frontend constructs sort entries from user choices and then maps field types into database-safe ordering expressions.

### Direction Mapping
The frontend now represents sorting direction through two small enums:

| Enum | Variants | Behavior |
|---|---|---|
| `ViewSortDirection` | `Asc`, `Desc` | Represents the UI-facing choice. |
| `OrderBy` | `AscNullsLast`, `DescNullsLast` | Represents the concrete ordering emitted by the frontend. |

`Asc` converts to `AscNullsLast`; `Desc` converts to `DescNullsLast`. There is no `DescNullsFirst` variant in this frontend enum, so UI-driven ordering defaults to putting empty values after populated values for ascending sort and before them for descending sort according to `OrderBy::DescNullsLast`.

### Sort Data Structure
A sort entry contains:

| Property | Meaning |
|---|---|
| `field_name` | The logical field being sorted. |
| `direction` | Ascending or descending direction, converted internally into `OrderBy::AscNullsLast` or `OrderBy::DescNullsLast`. |
| `sub_field_name` | Optional sub-field used for composite columns such as full name or address. |

```mermaid
flowchart TD
    Start(["User chooses sort"]) --> Direction["Convert ViewSortDirection<br/>to OrderBy"]
    Direction --> FieldType{"Field type"}
    FieldType --> FullName["FULL_NAME<br/>firstName, then lastName"]
    FieldType --> Address["ADDRESS<br/>Resolved enabled address sub-field"]
    FieldType --> Currency["CURRENCY<br/>Sort by amountMicros"]
    FieldType --> Actor["ACTOR<br/>Sort by name"]
    FieldType --> Emails["EMAILS<br/>Sort by primaryEmail"]
    FieldType --> Phones["PHONES<br/>Sort by primaryPhoneNumber"]
    FieldType --> Links["LINKS<br/>Sort by primaryLinkUrl"]
    FieldType --> Scalar["Scalar field<br/>Direct column sort"]
    FullName --> Emit["Emit ordered JSON entries"]
    Address --> Emit
    Currency --> Emit
    Actor --> Emit
    Emails --> Emit
    Phones --> Emit
    Links --> Emit
    Scalar --> Emit
```

**Diagram sources**
- [record_order.rs:13-89](file://rust/crates/front-app/src/record_order.rs#L13-L89)

### Composite Sub-field Resolution
Composite fields require careful sub-field selection:

| Composite field | Default behavior | Notes |
|---|---|---|
| Full name | Primary sub-field is `firstName`, secondary is `lastName`. | Both are emitted so secondary alphabetical order is stable. |
| Address | Uses configured enabled address sub-fields; defaults include city when available. | Only allowed sub-fields from metadata settings are selected. |
| Currency | Sorts by `amountMicros`. | Avoids floating-point comparison issues. |
| Actor, links, emails, phones | Sorts the primary human-readable sub-field. | Ensures deterministic display order. |

The following mapping is produced by `get_order_by_for_field_metadata_type`:

| Field type | Emitted sort expression |
|---|---|
| `FULL_NAME` | Primary and secondary full-name sub-fields. |
| `ADDRESS` | One resolved address sub-field. |
| `CURRENCY` | `amountMicros`. |
| `ACTOR` | `name`. |
| `EMAILS` | `primaryEmail`. |
| `PHONES` | `primaryPhoneNumber`. |
| `LINKS` | `primaryLinkUrl`. |
| Other scalar | Direct column order. |

**Section sources**
- [record_order.rs:13-89](file://rust/crates/front-app/src/record_order.rs#L13-L89)
- [record_order.rs:90-199](file://rust/crates/front-app/src/record_order.rs#L90-L199)

### Relation Sorting
When sorting by a relation, the code follows this logic:

1. Resolve the target object’s label identifier field.
2. Translate that label field into a sortable expression for its own composite mapping.
3. Wrap the resulting expression under the relation field name.
4. If no target metadata exists, fall back to ordering by the relation ID field.

```mermaid
sequenceDiagram
    participant UI as "Record order logic"
    participant Meta as "Target object metadata"
    participant Mapper as "Composite mapper"
    participant Output as "Order entries"

    UI->>Meta: "Resolve label identifier field"
    Meta-->>UI: "Label field or none"
    alt "Target exists"
        UI->>Mapper: "Map label field to sortable composite"
        Mapper-->>UI: "Sub-field mappings"
        UI->>Output: "Wrap under relation field"
    else "No target"
        UI->>Output: "Use relationId"
    end
```

**Diagram sources**
- [record_order.rs:158-199](file://rust/crates/front-app/src/record_order.rs#L158-L199)

**Section sources**
- [record_order.rs:158-199](file://rust/crates/front-app/src/record_order.rs#L158-L199)

## Projection System
The projection system determines which fields are requested and returned by record queries. Its responsibilities are distinct from sorting and grouping but closely interact with them because:

- Queries only request necessary columns where possible.
- Composite fields expand into relevant sub-properties.
- Relation projections depend on query depth.

### Object and Field Metadata
An `ObjectMetadata` value describes a CRM object and its fields. A `FieldMetadata` value describes a single column or composite property, including nullability, relationship information, options, editability flags, mutator information, morph metadata, searchability, and system status.

Key behaviors:

| Aspect | Behavior |
|---|---|
| Label identifier field | Uses the configured `labelIdentifierFieldMetadataId`, otherwise falls back to a field named `name`. |
| Composite properties | Expands nested sub-fields for full name, links, emails, phones, currencies, actors, rich text, and similar compound types. |
| Relations | Requests `relationId` for many-to-one relations unless deeper nesting is explicitly requested. |
| System fields | Can be included or excluded depending on projection options. |
| Morph targets | Excluded from standard projections. |
| One-to-many relations | Omitted unless `include_to_many_relations` is enabled and `depth > 0`. |

```mermaid
classDiagram
    class ObjectMetadata {
        +string id
        +string name_singular
        +string name_plural
        +string label_singular
        +string label_plural
        +string label_identifier_field_metadata_id
        +bool is_active
        +bool is_system
        +bool is_remote
        +bool is_searchable
        +bool is_ui_editable
        +bool is_ui_creatable
        +vector~FieldMetadata~ fields_list
        +label_identifier_field()
        +from_metadata_response(data)
    }

    class FieldMetadata {
        +string id
        +string name
        +string label
        +string type
        +string description
        +string icon
        +json default_value
        +json options
        +json settings
        +bool is_active
        +bool is_system
        +bool is_ui_editable
        +bool is_nullable
        +bool is_searchable
        +RelationMetadata relation
        +string morph_id
    }

    class RelationMetadata {
        +string type
        +ObjectMetadata target_object_metadata
    }

    ObjectMetadata --> FieldMetadata : "contains"
    FieldMetadata --> RelationMetadata : "optional"
```

**Diagram sources**
- [projection.rs:1-120](file://rust/crates/front-core/src/projection.rs#L1-L120)
- [projection.rs:120-200](file://rust/crates/front-core/src/projection.rs#L120-L200)

### Generated Projections
The projection builder emits a space-separated field string for GraphQL usage. It includes:

- Plain scalar fields.
- Composite sub-properties.
- Many-to-one target IDs.
- Recursive many-to-one relations up to a configurable depth.
- Selectable child nodes from one-to-many relations when enabled.

It excludes one-to-many relationships by default and morph targets from normal projections.

**Section sources**
- [projection.rs:1-200](file://rust/crates/front-core/src/projection.rs#L1-L200)

### Query Builder Integration
The `FindManyArgs` structure connects ordering into generated GraphQL documents:

| Query argument | Purpose |
|---|---|
| `filter` | Restricts rows before ordering. |
| `order_by` | Supplies the serialized order specification. |
| `first`, `last` | Cursor pagination. |
| `after`, `before` | Cursor token position. |
| `offset` | Offset-based pagination. |
| `depth` | Controls nested relation projection depth. |
| `include_total_count` | Adds `totalCount` to the response. |

```mermaid
flowchart TD
    Args["FindManyArgs"] --> Validate["Validate object names"]
    Validate --> TypeName["Build operation type name"]
    TypeName --> Project["Call project_node"]
    Project --> BuildQuery["Construct GraphQL query"]
    Args --> Variables["Bind optional orderBy, filter, pagination"]
    BuildQuery --> Result["GraphQLDocument"]
```

**Diagram sources**
- [query_builder.rs:13-58](file://rust/crates/front-core/src/query_builder.rs#L13-L58)
- [query_builder.rs:58-120](file://rust/crates/front-core/src/query_builder.rs#L58-L120)

**Section sources**
- [query_builder.rs:13-120](file://rust/crates/front-core/src/query_builder.rs#L13-L120)

## Backend Query Translation
The server receives GraphQL or REST input containing ordering directives and converts them into structured order expressions, then into SQL.

### ORDER BY Parsing
The main backend flow is:

1. Accept an optional array or object representing `orderBy`.
2. Parse each order entry recursively.
3. Reject ordering against many-to-many relations.
4. Join required to-one relations.
5. Recognize composite sub-fields.
6. Resolve physical column names and field types.
7. Append a deterministic UUID tiebreaker order on `id`.
8. Render final SQL with explicit ascending/descending and NULL positioning.

```mermaid
flowchart TD
    Input["orderBy input"] --> Entries{"Array or single object?"}
    Entries --> Array["Iterate entries"]
    Entries --> Single["Treat as one entry"]
    Array --> ParseEntry["Parse order entry"]
    Single --> ParseEntry
    ParseEntry --> Leaf{"Leaf is direction?"}
    Leaf --> Yes["Scalar order"]
    Leaf --> No {"Relation or composite?"}
    No --> Relation["Add to-one join if needed"]
    No --> Composite["Enter composite path"]
    Relation --> ParseEntry
    Composite --> ParseEntry
    Scalar --> Expression["Build order expression"]
    Relation --> Expression
    Composite --> Expression
    Expression --> AddId["Append id tiebreaker"]
    AddId --> SQL["Render ORDER BY SQL"]
```

**Diagram sources**
- [find_many.rs:517-740](file://rust/crates/server/src/query/runner/find_many.rs#L517-L740)
- [order.rs:163-164](file://rust/crates/server/src/query/order/mod.rs#L163-L164)

### NULL Value Ordering
Nudge represents explicit NULL-aware ordering directions with explicit NULL semantics. At the frontend, the documented directions are:

| Enum variant | Meaning |
|---|---|
| `AscNullsLast` | Ascending with NULLs last. |
| `DescNullsLast` | Descending with NULLs last. |

At the server side, `OrderByDirection` provides a complete cardinal set, allowing backward and forward scan handling where the effective direction and null placement flip accordingly:

| Effective direction | Null placement convention |
|---|---|
| Forward ascending | NULLS FIRST or NULLS LAST based on the requested direction. |
| Backward ascending | NULLS LAST or NULLS FIRST based on the requested direction. |
| Forward descending | NULLS FIRST or NULLS LAST based on the requested direction. |
| Backward descending | NULLS LAST or NULLS FIRST based on the requested direction. |

The frontend’s `ViewSortDirection::Asc` maps to `AscNullsLast`, so empty values appear after populated values in ascending lists. This remains consistent with typical user expectations for CRM grids.

**Section sources**
- [record_order.rs:13-52](file://rust/crates/front-app/src/record_order.rs#L13-L52)
- [order.rs:10-164](file://rust/crates/server/src/query/order/mod.rs#L10-L164)
- [find_many.rs:682-740](file://rust/crates/server/src/query/runner/find_many.rs#L682-L740)

### Relation Scoping in ORDER BY
Only to-one relations are allowed as sorting paths. Many-to-many relation ordering is rejected with an error. To-one relations introduce joins, while composite sorting expands into properly quoted composite column names.

**Section sources**
- [find_many.rs:517-640](file://rust/crates/server/src/query/runner/find_many.rs#L517-L640)

## Grouping and Aggregation
Grouping has two layers in Nudge:

1. **Client-side hierarchical grouping**: Used inside UI components like kanban and lists to split fetched records by a categorical column.
2. **Server-side GROUP BY with aggregates**: Used for backend report-style operations with well-defined field validation, permission checks, timezone-aware granularity, and literal SQL emission.

### Client-Side Grouping Logic
The UI implementation:

- Chooses a suitable SELECT field when grouping kanban boards.
- Builds a BTreeMap keyed by the displayed label.
- Uses empty or null-displayed labels as a “No \<Field\>” bucket.

```mermaid
flowchart TD
    Records["Fetched records"] --> Field["Choose group-by field"]
    Field --> Iterate["Iterate records"]
    Iterate --> Display["Display label for value"]
    Display --> Empty{"Empty or null?"}
    Empty --> Yes["Use No <Field> bucket"]
    Empty --> No["Use real label bucket"]
    Yes --> Bucket["Put record into bucket"]
    No --> Bucket
    Bucket --> Groups["Return ordered group map"]
```

**Diagram sources**
- [record_views.rs:140-190](file://rust/crates/front-app/src/record_views.rs#L140-L190)

**Section sources**
- [record_views.rs:120-200](file://rust/crates/front-app/src/record_views.rs#L120-L200)

### Server-Side GROUP BY Model
The backend supports:

| Concept | Implementation detail |
|---|---|
| Granularity | None, day-of-week, month-of-year, day, week, month, quarter, year. |
| Date-time handling | Timezone-aware truncation when needed. |
| Definitions | Group-by entries may include field names and optional sub-fields. |
| Validation | Each definition is validated against the object schema. |
| Aggregates | Separate aggregate objects produce derived columns. |
| Limits | A default number-of-groups constant defines a bounded expectation around returned groups. |
| Row visibility | Filter clauses and row-level security predicates are combined into WHERE. |

```mermaid
classDiagram
    class Granularity {
        +parse(value)
        +as_str()
        +sql_truncation()
        +requires_timezone()
    }

    class GroupByDefinition {
        +string field_name
        +string sub_field_name
        +Granularity granularity
    }

    class GroupByRow {
        +Value group_key
        +vector~(String, Value)~ values
    }

    class GroupByRunner {
        +validate_definitions()
        +build_where_expression()
        +group_expression()
        +aggregate_expression()
        +execute_json_rows()
    }

    GroupByRunner --> Granularity : "uses"
    GroupByRunner --> GroupByDefinition : "iterates"
    GroupByRunner --> GroupByRow : "produces"
```

**Diagram sources**
- [group_by.rs:16-95](file://rust/crates/server/src/query/runner/group_by.rs#L16-L95)
- [group_by.rs:95-120](file://rust/crates/server/src/query/runner/group_by.rs#L95-L120)

**Section sources**
- [group_by.rs:16-160](file://rust/crates/server/src/query/runner/group_by.rs#L16-L160)

### Backend GROUP BY Query Flow
The server-group pipeline validates metadata, compiles filters, applies row-access filters, collects required relation joins, builds WHERE clauses, emits grouping expressions, computes result aliases, applies limits, and executes JSON-backed rows.

```mermaid
flowchart TD
    Start(["group_by call"]) --> Schema["Load workspace object model"]
    Schema --> ValidateFields["Validate group definitions"]
    ValidateFields --> CompileFilter["Compile filters"]
    CompileFilter --> RowAccess["Apply row-access filter"]
    RowAccess --> Joins["Collect relation joins"]
    Joins --> Where["Resolve WHERE expressions"]
    Where --> GroupExpr["Build grouping expressions"]
    GroupExpr --> Aggregate["Build aggregated columns"]
    Aggregate --> Limit["Apply group-limit and pagination"]
    Limit --> Execute["Execute JSON rows"]
```

**Diagram sources**
- [group_by.rs:120-220](file://rust/crates/server/src/query/runner/group_by.rs#L120-L220)

**Section sources**
- [group_by.rs:120-220](file://rust/crates/server/src/query/runner/group_by.rs#L120-L220)

## Saved View Sorting
Saved sorts persist per view. The frontend loads view metadata, sorts, filters, and fields together, then saves newly created or updated view sorts as `ViewSort` entries.

### Stored Sort Shape
| Field | Description |
|---|---|
| `id` | Persistent unique identifier. |
| `field_metadata_id` | The field’s metadata identifier. |
| `direction` | Saved direction value. |
| `view_id` | Target view identifier. |
| `sub_field_name` | Optional composite sub-field. |
| `relation_target_field_metadata_id` | Optional relation target context. |

### Lifecycle
1. Load `views`, `viewFields`, `viewFilters`, and `viewSorts` via GraphQL.
2. Populate frontend `RecordViewMetadata`.
3. For new or synced views, emit `CREATE_VIEW_SORT_MUTATION` per stored sort.
4. Present the view with those sorts applied to the active query.

```mermaid
sequenceDiagram
    participant UI as "Record metadata loader"
    participant Client as "GraphQL client"
    participant Store as "Metadata store"
    participant API as "View sort API"

    UI->>Client: Load views, fields, filters, sorts
    Client-->>UI: Metadata responses
    UI->>Store: Build RecordViewMetadata
    Store-->>UI: sorts_for_view(viewId)
    loop One sort per entry
        UI->>API: Create or update ViewSort
        API-->>UI: Persisted sort
    end
```

**Diagram sources**
- [metadata_store.rs:143-158](file://rust/crates/front-core/src/metadata_store.rs#L143-L158)
- [metadata_store.rs:171-224](file://rust/crates/front-core/src/metadata_store.rs#L171-L224)

**Section sources**
- [metadata_store.rs:143-158](file://rust/crates/front-core/src/metadata_store.rs#L143-L158)
- [metadata_store.rs:171-224](file://rust/crates/front-core/src/metadata_store.rs#L171-L224)

## Performance Considerations
Complex ordering, grouping, and grid interaction should be planned carefully.

### Multiple Columns
- Every additional order clause increases sorting cost and complicates index usage.
- The frontend resolves composite fields into concrete sortable properties, avoiding ambiguous multi-property sorting against raw objects.
- The server always appends an `id` tiebreaker for deterministic results, which matters for consistent pagination.

### Relation Sorting
- To-one relation sorting requires joins.
- Deep relation joins increase query complexity.
- Many-to-many relation sorting is intentionally unsupported.

### Composite Fields
- Composite sorting expands into specific sub-columns such as `amountMicros`, address sub-fields, `primaryEmail`, `primaryPhoneNumber`, and `primaryLinkUrl`.
- This avoids computing or comparing entire JSON structures.

### GROUP BY Performance
- Large group counts can produce broad aggregations.
- Date/time grouping uses `sql_truncation()` and timezone-aware processing, which can be expensive on very large datasets.
- Permissions, filters, row-level security, and relation joins are all combined before aggregation.
- The default group count constant signals a bounded expectation around the number of returned groups, encouraging selective categorization.

### Pagination
- Cursor-based pagination integrates with ORDER BY.
- Scan order and null placement are computed so backward and forward pages behave consistently.
- LIMIT is applied with one extra row to determine page boundaries.

### Grid Selection Performance
- Range selection scans visible records and maintains a `HashSet` of selected IDs to avoid duplicates.
- Selection is capped at `MAX_MERGE_RECORDS` to keep downstream operations predictable.
- Focus adjacency uses a DOM selector query rather than virtual-index assumptions, so only rendered rows participate in navigation.

**Section sources**
- [find_many.rs:517-740](file://rust/crates/server/src/query/runner/find_many.rs#L517-L740)
- [order.rs:85-164](file://rust/crates/server/src/query/order/mod.rs#L85-L164)
- [group_by.rs:16-95](file://rust/crates/server/src/query/runner/group_by.rs#L16-L95)
- [hotkeys.rs:198-268](file://rust/crates/front-app/src/hotkeys.rs#L198-L268)
- [record_index.rs:1567-1630](file://rust/crates/front-app/src/record_index.rs#L1567-L1630)

## Implementation Examples and Best Practices

### Implementing Calculated Field Sorting
Calculated fields do not yet have a dedicated frontend resolver shown in the examined files; instead, composite fields act as structured calculated-like columns with predefined sub-properties.

Recommended approach based on existing patterns:

| Step | Action |
|---|---|
| 1 | Identify the composite field type and its usable sub-fields. |
| 2 | Use `get_order_by_for_field_metadata_type` or a similar selector to derive the correct sub-property. |
| 3 | Map business calculations onto normalized numeric or string sub-fields where possible. |
| 4 | Prefer integer micro-values or canonical string representations for determinism. |
| 5 | Ensure the projected and sorted columns are physically accessible to the table shape. |

Existing examples follow this pattern:

- Currency uses `amountMicros`.
- Full name splits into `firstName` then `lastName`.
- Address resolves among enabled city/postcode/street sub-fields.
- Emails sort by `primaryEmail`.
- Phones sort by `primaryPhoneNumber`.
- Links sort by `primaryLinkUrl`.

**Section sources**
- [record_order.rs:90-199](file://rust/crates/front-app/src/record_order.rs#L90-L199)
- [projection.rs:160-200](file://rust/crates/front-core/src/projection.rs#L160-L200)

### Creating Smart Sort Algorithms
A smart sort algorithm should decide between:

| Condition | Recommended behavior |
|---|---|
| Unset or unknown field | Fall back to the label identifier or `id`. |
| Composite field | Expand to the most useful sub-field. |
| Relation field | Resolve target label or fall back to ID. |
| Empty value | Respect user-selected NULL-first vs NULL-last policy. |
| Large dataset | Prefer indexed columns and avoid unnecessary joins. |

This mirrors the current frontend mapping strategy for composite and relation fields.

**Section sources**
- [record_order.rs:90-199](file://rust/crates/front-app/src/record_order.rs#L90-L199)

### Handling NULL Value Ordering
Best practices:

- Do not assume empty values are smaller or larger than valid values.
- Use explicit NULL-aware order strategies.
- Remember that frontend `Asc` maps to `AscNullsLast`, so empty categories generally appear below populated categories unless overridden by configuration or server interpretation.
- Always append a non-null deterministic tiebreaker such as `id` for stable ordering, as the server does.

**Section sources**
- [record_order.rs:13-52](file://rust/crates/front-app/src/record_order.rs#L13-L52)
- [order.rs:10-164](file://rust/crates/server/src/query/order/mod.rs#L10-L164)
- [find_many.rs:682-740](file://rust/crates/server/src/query/runner/find_many.rs#L682-L740)

### Implementing Grid Hotkeys
When adding a new record-grid command:

1. Keep user-facing labels in UI strings.
2. Define the shortcut as a `HotkeySpec::parse(...)` instance.
3. Use comma-separated alternates for platform-neutral combinations, for example `ctrl+a, meta+a`.
4. Treat a bare alternate like `x` as requiring no modifiers.
5. Treat aliased modifiers uniformly, allowing `ctrl/control`, `meta/cmd/command/super/mod`, and `alt/option`.
6. Avoid relying solely on modifier detection from the event; prefer the spec parser for clarity and testability.

Verified current bindings are:

| Command | Spec | Handler effect |
|---|---|---|
| Toggle current row | `x` | Toggle row checkbox through `on_row_toggle`. |
| Range select | `shift+x` | Fill range between anchor and current row. |
| Select all | `ctrl+a, meta+a` | Select all visible records. |
| Reset selection | `Escape` | Invoke the reset-selection callback. |
| Move up | `ArrowUp, k` | Focus the previous mounted row. |
| Move down | `ArrowDown, j` | Focus the next mounted row. |

**Section sources**
- [hotkeys.rs:1-96](file://rust/crates/front-app/src/hotkeys.rs#L1-L96)
- [hotkeys.rs:198-268](file://rust/crates/front-app/src/hotkeys.rs#L198-L268)
- [record_index.rs:1638-1649](file://rust/crates/front-app/src/record_index.rs#L1638-L1649)
- [record_index.rs:2580-2631](file://rust/crates/front-app/src/record_index.rs#L2580-L2631)

### Optimizing Grouped Views for Large Datasets
For UI grouping:

- Fetch only the subset of fields needed for grouping and display.
- Avoid grouping by highly cardinal fields, such as free-text comments or UUID identifiers.
- Prefer low-cardinality SELECT-type fields for horizontal layouts like kanban boards.
- Use saved filters to reduce dataset size before grouping.

For server-side grouping:

- Combine filters before GROUP BY.
- Use coarse date-time granularities when appropriate.
- Be mindful of the group-limit constant and application-specific limits.
- Include only necessary aggregates.

**Section sources**
- [record_views.rs:140-190](file://rust/crates/front-app/src/record_views.rs#L140-L190)
- [group_by.rs:120-220](file://rust/crates/server/src/query/runner/group_by.rs#L120-L220)

## Verification Drivers and Parity Notes
The ordering and grouping implementation supports verification through both unit-test patterns in the hotkey module and a new CDP-based CLI driver for end-to-end parity capture.

### Unit Tests for Hotkey Matching
The hotkey module includes tests defining modifier constants for Ctrl, Meta, and other modifier configurations. These verify that the spec parser and matcher handle alternative key forms and modifier combinations without exposing internal state in public test output.

### CDP-Based Hotkey Capture Driver
`rust/tools/hotkey-capture.mjs` spawns Chrome for Testing through the Puppeteer remote debugging protocol to send real input events against both `nudge` and `reference` modes.

Key design points:

| Capability | Implementation |
|---|---|
| Browser binary selection | Reads `CHROME_BIN` or a known Chrome for Testing bundle path and refuses production Chrome bundles. |
| Protocol communication | Opens a WebSocket to `http://127.0.0.1:{port}/json/version` and dispatches `Input.dispatchKeyEvent` and `Input.dispatchMouseEvent` CDP messages. |
| Supported inputs | Hardcoded key codes for `x`, `a`, `j`, `k`, `Escape`, `Enter`, `ArrowDown`, and `ArrowUp`, with bitwise `modifiers` for Ctrl, Meta, and Shift. |
| Target mode | Selected through `--mode nudge|reference`. |
| Authentication setup | Navigates to the welcome page and waits for input fields before attempting automated sign-in. |
| State snapshot | Emits `selectedLabel`, `rowCount`, `checked`, `pageChecked`, `focusedRowIndex`, `activeTag`, `activeText`, and truncated `bodyHead`. |
| Mode-specific selectors | Uses `[data-selectable-id]` for reference mode and `.record-table-row` for nudge mode. |
| Output contract | Requires `--origin`, `--creds`, and `--out`; supports optional `--route` and `--label`. |

```mermaid
flowchart TD
    Args["CLI arguments"] --> Validate["Validate origin, creds, output"]
    Validate --> Chrome["Launch Chrome for Testing"]
    Chrome --> Debug["Connect to debug port"]
    Debug --> Page["Attach to target page"]
    Page --> Signin["Navigate to welcome and sign in"]
    Signin --> Route["Navigate to route"]
    Route --> Dispatch["Dispatch Input CDP events"]
    Dispatch --> Snapshot["Evaluate state expression"]
    Snapshot --> Write["Write JSON snapshot"]
```

**Diagram sources**
- [hotkey-capture.mjs:1-100](file://rust/tools/hotkey-capture.mjs#L1-L100)
- [hotkey-capture.mjs:100-200](file://rust/tools/hotkey-capture.mjs#L100-L200)

### Usage Constraints
The driver enforces these constraints:

- Production Chrome bundles are rejected by rejecting binaries whose path does not contain a Chrome for Testing marker.
- Headless Chrome is launched with sandbox and GPU disabled.
- The debug-port polling loop waits up to 40 seconds for a response from `/json/version`.
- Evaluation errors surface as thrown exceptions rather than silent failures.
- Signed-in state is assumed before hotkey interactions are dispatched.

**Section sources**
- [hotkeys.rs:230-268](file://rust/crates/front-app/src/hotkeys.rs#L230-L268)
- [hotkey-capture.mjs:1-200](file://rust/tools/hotkey-capture.mjs#L1-L200)

## Troubleshooting Guide

| Problem | Likely cause | Investigation and fix |
|---|---|---|
| Sort disappears after refresh | Saved sorts were not persisted. | Check whether view sorts were loaded and saved through `ViewSort` mutations. |
| Composite column sorts unexpectedly | Wrong sub-field resolved. | Verify `get_order_by_for_field_metadata_type` mapping and metadata settings for enabled sub-fields. |
| Relation sort produces no results | Relation target not found or metadata missing. | Confirm `get_order_by_for_relation_field` fallback to relation ID and target metadata availability. |
| NULL values appear in unexpected positions | Incorrect order strategy or frontend conversion. | Confirm direction uses the intended `AscNullsLast` or `DescNullsLast` value. |
| Multi-column sort is unstable | Missing deterministic tiebreaker. | Ensure an `id` tiebreaker is present and the server renders final `ORDER BY`. |
| GROUP BY query is slow | Too many groups, unindexed filters, or complex joins. | Narrow filters, choose lower-cardinality grouping fields, and review time granularities. |
| Relation ORDER BY fails | Attempting to sort by many-to-many or invalid relation. | Convert to to-one path or remove unsupported relation sort. |
| Query requests too many columns | Projection depth too high. | Adjust `ProjectionOptions.depth` or rely on default `relationId` projection. |
| Hotkey `x` fires when another modifier is held | Confusing bare key with a modified alternate. | Bare `x` requires no modifiers; use `shift+x` for Shift-based range selection. |
| `ctrl+a, meta+a` does not select all | Event does not have the expected Ctrl or Meta flag. | Verify OS/platform modifier mapping; `ctrl+a` and `meta+a` are separate alternates. |
| Arrow keys scroll instead of moving focus | Row is not focused or handler did not reach the navigation branches. | Focus a `.record-table-row` cell and ensure the target is not inside an input, button, or anchor. |
| Vim-style `k`/`j` focus jumps unexpectedly | DOM rows contain fewer mounted `.record-table-row` nodes than the logical page. | Confirm the current row belongs to the same `.record-table-row` NodeList and that rendering is complete before navigation. |
| Hotkey capture fails to connect | Chrome for Testing binary not found or debug port unavailable. | Set `CHROME_BIN`, confirm headless startup, and inspect the debug port loop output. |
| Hotkey capture writes incomplete snapshots | Authentication timeout or target page not fully ready. | Inspect `wait_for` labels and verify credentials, network reachability, and page routes. |

**Section sources**
- [hotkeys.rs:1-96](file://rust/crates/front-app/src/hotkeys.rs#L1-L96)
- [hotkeys.rs:198-268](file://rust/crates/front-app/src/hotkeys.rs#L198-L268)
- [record_index.rs:1567-1630](file://rust/crates/front-app/src/record_index.rs#L1567-L1630)
- [record_index.rs:2580-2631](file://rust/crates/front-app/src/record_index.rs#L2580-L2631)
- [record_order.rs:90-200](file://rust/crates/front-app/src/record_order.rs#L90-L200)
- [order.rs:85-164](file://rust/crates/server/src/query/order/mod.rs#L85-L164)
- [find_many.rs:517-740](file://rust/crates/server/src/query/runner/find_many.rs#L517-L740)
- [group_by.rs:120-220](file://rust/crates/server/src/query/runner/group_by.rs#L120-L220)
- [metadata_store.rs:171-224](file://rust/crates/front-core/src/metadata_store.rs#L171-L224)
- [hotkey-capture.mjs:1-200](file://rust/tools/hotkey-capture.mjs#L1-L200)

## Conclusion
Nudge’s ordering and grouping system remains layered, with clear separation between UI-level selection behavior, frontend sort construction, projection rules, and backend query execution:

- The frontend translates UI direction choices into `OrderBy::AscNullsLast` or `OrderBy::DescNullsLast`.
- Composite fields expand into stable sub-properties such as full name parts, addresses, `amountMicros`, `primaryEmail`, `primaryPhoneNumber`, and `primaryLinkUrl`.
- Relation sorting follows label identifiers when available and falls back to relation IDs.
- The projection system narrows payloads to needed scalars, composite sub-properties, and targeted relation IDs.
- The server parses, validates, joins, and renders ORDER BY clauses with explicit NULL-aware ordering and deterministic tiebreaking by `id`.
- Grouping operates both at the display layer and at the backend query layer, with the latter supporting aggregation, granular date-time bucketing, and security-aware filtering.
- Saved view sorts provide persistent user preferences, enabling fast repeat access to favorite organization modes.
- The record table exposes keyboard shortcuts: `x` toggles rows, `shift+x` range-selects from the first selected row, `ctrl+a` or `meta+a` selects all visible records, `Escape` resets selection, and `ArrowUp`/`k` plus `ArrowDown`/`j` move focus between mounted rows.
- New end-to-end testing can use `hotkey-capture.mjs` to send real input events through the Puppeteer protocol against `nudge` and `reference` modes and emit normalized state snapshots.

For reliable behavior, implement sort algorithms that normalize composite values, respect explicit NULL ordering semantics, restrict relation sorting to to-one paths, keep projections minimal, plan grouped views around reasonably bounded categorization keys, and define UI shortcuts as `HotkeySpec` values rather than hard-coding individual modifier combinations.