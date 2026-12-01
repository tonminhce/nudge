# View Metadata API & Create View Workflow

<cite>
**Referenced Files in This Document**
- [HANDOFF-2026-11-29.md](file://rust/HANDOFF-2026-11-29.md)
- [events.rs](file://rust/crates/server/src/metadata/api/events.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [service.rs](file://rust/crates/server/src/metadata/api/service.rs)
- [api.rs](file://rust/crates/server/src/metadata/api.rs)
- [views.rs](file://rust/crates/server/src/metadata/api/views.rs)
- [standard_objects.rs](file://rust/crates/server/src/standard_objects.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Scope and Evidence Status](#scope-and-evidence-status)
3. [System Architecture Overview](#system-architecture-overview)
4. [GraphQL Root Field Allow-list](#graphql-root-field-allow-list)
5. [Metadata Event Broadcast Layer](#metadata-event-broadcast-layer)
6. [View Mutation Plane](#view-mutation-plane)
7. [Column Visibility Wiring](#column-visibility-wiring)
8. [Create View UI Flow](#create-view-ui-flow)
9. [Read-side Changes](#read-side-changes)
10. [Workspace Permission Gating and Ownership Check](#workspace-permission-gating-and-ownership-check)
11. [Standard Index View Backfill](#standard-index-view-backfill)
12. [Object, Field, and Index Metadata Mutation Events](#object-field-and-index-metadata-mutation-events)
13. [Open Work and Limitations](#open-work-and-limitations)
14. [Error and Validation Points](#error-and-validation-points)
15. [Performance Characteristics](#performance-characteristics)
16. [Conclusion](#conclusion)

## Introduction

This document describes the Rust-based view metadata mutation plane that allows named, user-defined views to be created, updated, reordered, and destroyed through the metadata GraphQL endpoint. It documents the read-side changes exposing `type`, `icon`, `visibility`, resolved names, expanded view field columns, and `createdByUserWorkspaceId`; the browser-visible create view entry point under the record index view picker; column visibility toggles; workspace permission gating behind the `VIEWS` flag; ownership availability for unlisted views owned by the selected member; standard INDEX view backfill; and the metadata event broadcast layer used by these mutations so an open tab refreshes when its metadata collection changes.

The material reflects the porting slice recorded by `HANDOFF-2026-11-29.md`. Several server behaviors are implemented; others remain planned or incomplete at the browser level. The open items section below explicitly records what is not yet wired or guarded.

## Scope and Evidence Status

The evidence base is the current repository tree plus the handoff file for 2026-11-29. Verified additions since earlier snapshots include explicit column visibility wiring through `updateViewField` and `createViewField`, alignment for upstream-style read endpoints returning plain lists, nested payload support in field updates, a workspace-level permission guard on `createView`, view-control gating behind the `VIEWS` flag with an ownership fallback for selected unlisted views, `createdByUserWorkspaceId` on the minimal view DTO and GraphQL response, restoration of the current user after page reload, standard INDEX view backfill, and the metadata event broadcast implementation used by view, object/field/index metadata mutations.

| Area | Implemented | Status |
|---|---:|---|
| GraphQL root fields for view mutations | Yes | Root fields exist, are allow-listed, and dispatch to handlers. |
| Read side: `type`, `icon`, `visibility`, resolved name | Yes | `list_views` and DTOs resolve names. |
| Read side: expanded view field columns | Yes | `isCanonical`, `aggregateOperation`, `viewFieldGroupId`, `relationTargetFieldMetadataId` are returned. |
| Minimal view DTO: `created_by_user_workspace_id` / `createdByUserWorkspaceId` | Yes | Service maps the database column into the JSON field used by the front end. |
| Front-end create view entry point | Yes | View picker contains “Create view”; form calls `create_view_from_current`. |
| Create flow: copy existing view fields, filters, sorts | Yes | Fields, flat filters, and flat sorts are copied. |
| Column visibility toggles via `updateViewField` | Yes | Hiding sends `updateViewField { id, isVisible: false }`; adding uses `createViewField` with size 100 and position after the last. |
| Workspace-level view creation permission guard | Yes | `assert_can_create_view` requires the `VIEWS` flag for non-private views. |
| Nested field updates via `updateViewField` | Yes | Input can include `id`, `update`, and individual update keys. |
| Create view and Columns button gated by VIEWS flag | Yes | They are hidden/disabled for members without the flag unless the selected view is an unlisted view owned by that member. |
| Current user restoration after reload | Yes | Authentication queries use `spawn_scoped` and carry enough context for the ownership check. |
| Standard index view backfill | Yes | Gated by `NUDGE_STANDARD_VIEW_BACKFILL`; scans workspaces with `INDEX` key missing. |
| Metadata event broadcast for view, filter, sort, field-group and field-metadata mutations | Yes | `publish_metadata_event` publishes `MetadataBroadcastEvent`s scoped by workspace and parent views. |
| Object metadata batch events (`updateManyObjects`) | Yes | One `objectMetadata updated` event per successfully updated object is emitted after the result is built. |
| Index metadata lifecycle events | Yes | `createOneIndex` emits `indexMetadata created`; `deleteOneIndex` emits `indexMetadata deleted`. |
| Front-end SSE metadata subscription and invalidation | Partial | Record index subscribes to `SseEvent::Metadata` and invalidates its metadata cache when the hash differs. |
| Persistent filter/sort binding beyond select/persistence | Partial | Sort persistence survives reload in some flows; general filter builder remains local. |
| Rename/reorder Kanban field groups | No | Pending. |
| Full upstream private-vs-workspace modification parity beyond creation | No | Modification ownership uses `assert_can_modify_view`; full upstream policy is not fully ported. |

**Section sources**
- [HANDOFF-2026-11-29.md:1-65](file://rust/HANDOFF-2026-11-29.md#L1-L65)
- [HANDOFF-2026-11-29.md:66-89](file://rust/HANDOFF-2026-11-29.md#L66-L89)
- [HANDOFF-2026-11-29.md:107-138](file://rust/HANDOFF-2026-11-29.md#L107-L138)
- [events.rs:1-39](file://rust/crates/server/src/metadata/api/events.rs#L1-L39)
- [views.rs:680-740](file://rust/crates/server/src/metadata/api/views.rs#L680-L740)
- [views.rs:993-1173](file://rust/crates/server/src/metadata/api/views.rs#L993-L1173)
- [views.rs:1073-1143](file://rust/crates/server/src/metadata/api/views.rs#L1073-L1143)
- [handlers.rs:407-434](file://rust/crates/server/src/metadata/api/handlers.rs#L407-L434)
- [handlers.rs:946-1195](file://rust/crates/server/src/metadata/api/handlers.rs#L946-L1195)
- [handlers.rs:1197-1246](file://rust/crates/server/src/metadata/api/handlers.rs#L1197-L1246)

## System Architecture Overview

```mermaid
graph TB
    Browser["Front-end app<br/>Leptos UI"] --> MetadataEndpoint["Metadata GraphQL endpoint<br/>api.rs router()"]
    MetadataEndpoint --> Dispatcher["dispatch handler<br/>handlers.rs"]
    Dispatcher --> ViewsModule["views module<br/>views.rs"]
    Dispatcher --> ObjectIndexHandlers["object/index handlers<br/>handlers.rs"]
    ViewsModule --> Events["event broadcast<br/>events.rs"]
    ObjectIndexHandlers --> Events
    Events --> EventStreams["event_streams.publish_metadata"]
    ViewsModule --> ServiceLayer["service layer<br/>service.rs"]
    ViewsModule --> Database["Postgres<br/>core.view,<br/>core.viewField,<br/>core.viewFilter,<br/>core.viewSort"]
    Browser --> Records["record_index.rs + records.rs<br/>view picker, create flow, SSE cache invalidation"]
    SeedSweep["standard_objects.rs<br/>backfill_missing_index_views"] --> Database
    UserAuth["auth.rs<br/>currentUser query"] --> Browser
```

**Diagram sources**
- [api.rs:44-52](file://rust/crates/server/src/metadata/api.rs#L44-L52)
- [handlers.rs:100-130](file://rust/crates/server/src/metadata/api/handlers.rs#L100-L130)
- [views.rs:1-40](file://rust/crates/server/src/metadata/api/views.rs#L1-L40)
- [events.rs:13-39](file://rust/crates/server/src/metadata/api/events.rs#L13-L39)
- [record_index.rs:302-438](file://rust/crates/front-app/src/records.rs#L302-L438)
- [record_index.rs:637-680](file://rust/crates/front-app/src/record_index.rs#L637-L680)
- [standard_objects.rs:1232-1270](file://rust/crates/server/src/standard_objects.rs#L1232-L1270)
- [auth.rs:387-403](file://rust/crates/front-app/src/auth.rs#L387-L403)

The request path is straightforward:

1. Axios/GraphQL client sends either a query or mutation against the metadata endpoint.
2. `api.rs::router()` exposes POST and GET support for GraphQL.
3. The request is parsed and validated; metadata root field selection is checked against `is_metadata_root_field`.
4. Non-subscription requests enter `dispatch`.
5. View mutation roots dispatch to functions in `views.rs`; object and index mutation roots dispatch to handlers in `handlers.rs`.
6. Services execute SQL against the Postgres core tables and return values to the GraphQL layer.
7. Selected mutations publish metadata events carrying before/after state through `event_streams.publish_metadata`.
8. Clients that subscribe to the server’s event stream invalidate their cached metadata and force a revision bump.

**Section sources**
- [api.rs:44-52](file://rust/crates/server/src/metadata/api.rs#L44-L52)
- [api.rs:136-233](file://rust/crates/server/src/metadata/api.rs#L136-L233)
- [handlers.rs:100-130](file://rust/crates/server/src/metadata/api/handlers.rs#L100-L130)

## GraphQL Root Field Allow-list

### Verified root fields

The metadata router allow-list in `api.rs` accepts the following root fields relevant to views:

| Category | Root field(s) | Direction |
|---|---|---|
| Read | `views`, `viewFields`, `viewFilters`, `viewSorts` | Query |
| Write | `createView`, `updateView`, `deleteView`, `destroyView` | Mutation |
| Write | `createManyViewFields`, `createViewField`, `updateViewField`, `deleteViewField`, `destroyViewField` | Mutation |
| Write | `createViewFilter`, `updateViewFilter`, `deleteViewFilter`, `destroyViewFilter` | Mutation |
| Write | `createViewFilterGroup`, `updateViewFilterGroup`, `deleteViewFilterGroup`, `destroyViewFilterGroup` | Mutation |
| Write | `createViewSort`, `updateViewSort`, `deleteViewSort`, `destroyViewSort` | Mutation |
| Write | `updateManyObjects` | Batch object mutation |
| Write | `createOneIndex`, `deleteOneIndex` | Index mutation |

The handler table maps every route name into a concrete function in `views.rs` or `handlers.rs`. `deleteView` and `destroyView` share one handler, as do several other destroy-style aliases.

```mermaid
flowchart TD
    Request["GraphQL request"] --> Parse["Parse and select operation"]
    Parse --> CheckAllowList{"Root field in allow-list?"}
    CheckAllowList -- "No" --> Reject["Return validation error"]
    CheckAllowList -- "Yes" --> Dispatch["dispatch handler"]
    Dispatch --> RouteName{"Route name"}
    RouteName --> ViewsMutations["views.rs mutation"]
    RouteName --> ObjectIndexHandlers["handlers.rs mutations"]
    RouteName --> ViewsQueries["views.rs/read-side queries"]
    ViewsQueries --> Response["GraphQL response"]
    ViewsMutations --> Response
    ObjectIndexHandlers --> Response
    Reject --> Response
```

**Diagram sources**
- [api.rs:245-317](file://rust/crates/server/src/metadata/api.rs#L245-L317)
- [handlers.rs:100-130](file://rust/crates/server/src/metadata/api/handlers.rs#L100-L130)

The test at the end of `api.rs` asserts that `views`, `viewFields`, and `commandMenuItems` are selected as authenticated metadata queries and should not be publicly accessible.

**Section sources**
- [api.rs:245-317](file://rust/crates/server/src/metadata/api.rs#L245-L317)
- [api.rs:423-479](file://rust/crates/server/src/metadata/api.rs#L423-L479)
- [handlers.rs:100-130](file://rust/crates/server/src/metadata/api/handlers.rs#L100-L130)

## Metadata Event Broadcast Layer

### Publisher

The new `publish_metadata_event` function builds a broadcastable metadata event rather than simply relying on local GraphQL responses:

1. It collects optional `before` and `after` payloads into a JSON `Map<String, serde_json::Value>` property bag keyed as `"before"` and `"after"`.
2. It wraps them in a `MetadataBroadcastEvent` whose type is one of `Created`, `Updated`, or `Deleted`.
3. It creates a `MetadataEventBatch` scoped to `ctx.workspace_id` with the requested metadata entity name (for example, `"view"`, `"objectMetadata"`, `"fieldMetadata"`, or `"indexMetadata"`).
4. It attaches a workspace-wide broadcast context enriched with parent-view information for child entities such as view filters, sorts, or field groups.
5. It loads the workspace ACL for the `VIEWS` permission flag and hands the batch to `event_streams.publish_metadata`.

```mermaid
sequenceDiagram
    participant Mutator as "Mutation handler"
    participant Publisher as "publish_metadata_event"
    participant Batch as "MetadataEventBatch"
    participant Context as "MetadataBroadcastContext"
    participant Streams as "event_streams.publish_metadata"

    Mutator->>Publisher: metadata_name, EventType, record_id, before?, after?
    Publisher->>Publisher: Build {before, after} properties
    Publisher->>Batch: New(batch(workspace_id), metadata_name, [event])
    Batch->>Context: with_context(workspace_wide().with_parent_views(...))
    Publisher->>Streams: publish(&batch, acl_for_VIEWS)
```

**Diagram sources**
- [events.rs:13-39](file://rust/crates/server/src/metadata/api/events.rs#L13-L39)

### Child-scope helpers

Child mutations such as view fields, filters, sorts, and field groups use two helpers:

- `publish_child_event`: given a known parent view UUID, it calls `parent_views_map` and broadcasts with the resulting parent-view map.
- `publish_child_event_by_id`: given a child record ID, it tries to parse the child as a UUID, resolves its parent view ID, then constructs the same parent-view context. If no parent can be determined, it uses an empty parent-view map instead of failing.

This design lets mutation paths construct targeted event contexts even when only a flattened identifier is available from the call site.

```mermaid
flowchart TD
    Child["child event helper"] --> ByUUID{"record_id parses as UUID?"}
    ByUUID -- "Yes" --> Resolve["child_parent_view_id(ctx, metadata_name, id)"]
    Resolve --> ParentMap["parent_views_map(parent_view_id)"]
    ByUUID -- "No" --> Empty["HashMap::new()"]
    ParentMap --> Publish["publish_metadata_event(...)"]
    Empty --> Publish
```

**Diagram sources**
- [views.rs:680-740](file://rust/crates/server/src/metadata/api/views.rs#L680-L740)

### View and record metadata events

#### View mutations

- `create_view` publishes `Created` for the newly inserted view using `MetadataEventType::Created`, passing only the after value.
- `update_view` loads the row before mutating, persists it, then publishes `Updated` with both before and after `view_node_dto`.
- `destroy_view` publishes `Deleted` with the previously loaded node as the before value when a row was actually deleted.
- Field, filter, sort, group, and field-group mutation functions emit events through the child-scope helpers so clients already subscribed to the parent view hierarchy receive filtered metadata updates.

#### Record/object metadata mutations

Record metadata handlers in `handlers.rs` emit events for:

- Object metadata `Created`.
- Object metadata `Updated`, including before and after DTOs.
- Object metadata `Deleted`, with the pre-deletion DTO.
- Field metadata `Created`.
- Field metadata `Updated`, comparing old and new field DTOs.

These are relevant to the Wiki scope because record metadata mutations affect the view editing domain: objects, fields, and options appear in view creation and column configuration screens.

#### Filter, sort, and group mutations

The view mutation module exports `create_view_filter`, `update_view_filter`, `destroy_view_filter`, `create_view_sort`, `update_view_sort`, `destroy_view_sort`, `create_view_filter_group`, `update_view_filter_group`, `destroy_view_filter_group`, `create_view_group`, `update_view_group`, `destroy_view_group`, `create_view_field_group`, `update_view_field_group`, and `destroy_view_field_group`. Where these callers emit `publish_child_event` or `publish_child_event_by_id`, open tabs listening to metadata events can refresh their derived view state instead of requiring manual reload.

### Front-end event reception and cache invalidation

The record index subscribes to the shared event stream using `subscribe_event_stream`. When an `SseEvent::Metadata` arrives:

1. It checks whether `updated_collection_hash.is_some()`.
2. It compares the incoming hash against the previous `callback_metadata_hash` held locally.
3. If the hashes differ, it stores the new hash.
4. It invalidates the metadata cache associated with the stream.
5. It increments a local revision counter so Leptos redraws reactive subscriptions.

For object record events, the same subscription also supports automatic data reconciliation based on object name, singular label, and matching query IDs.

```mermaid
flowchart TD
    Stream["SSE metadata event"] --> HasHash{"Has updated_collection_hash?"}
    HasHash -- "No" --> Ignore["Ignore"]
    HasHash -- "Yes" --> Same{"Same as callback_metadata_hash?"}
    Same -- "Yes" --> Drop["Drop duplicate"]
    Same -- "No" --> Invalidate["Invalidate metadata cache"]
    Invalidate --> UpdateHash["Write new hash"]
    UpdateHash --> BumpRevision["revision += 1"]
```

**Diagram sources**
- [record_index.rs:637-680](file://rust/crates/front-app/src/record_index.rs#L637-L680)
- [sse.rs:319-379](file://rust/front-core/src/sse.rs#L319-L379)

**Section sources**
- [events.rs:1-39](file://rust/crates/server/src/metadata/api/events.rs#L1-L39)
- [views.rs:680-740](file://rust/crates/server/src/metadata/api/views.rs#L680-L740)
- [views.rs:993-1173](file://rust/crates/server/src/metadata/api/views.rs#L993-L1173)
- [handlers.rs:375-411](file://rust/crates/server/src/metadata/api/handlers.rs#L375-L411)
- [handlers.rs:609-643](file://rust/crates/server/src/metadata/api/handlers.rs#L609-L643)
- [handlers.rs:696-732](file://rust/crates/server/src/metadata/api/handlers.rs#L696-L732)
- [handlers.rs:834-871](file://rust/crates/server/src/metadata/api/handlers.rs#L834-L871)
- [handlers.rs:917-955](file://rust/crates/server/src/metadata/api/handlers.rs#L917-L955)
- [record_index.rs:637-680](file://rust/crates/front-app/src/record_index.rs#L637-L680)

## View Mutation Plane

### Mutations supported by this slice

| GraphQL mutation | Handler location | Current responsibility |
|---|---|---|
| `createView` | `views.rs` | Validate inputs, enforce `VIEWS` permission flag, insert the view, optionally seed Kanban groups, and publish a `view` Created event. |
| `updateView` | `views.rs` | Load the before state, validate and write changes, and publish a `view` Updated event. |
| `deleteView` | `views.rs` | Alias for destruction. |
| `destroyView` | `views.rs` | Deactivate or remove a view, preventing deletion of the only view for an object and protecting engine-owned views, and emit `view` Deleted when rows were removed. |
| `createManyViewFields` | `views.rs` | Batch-create view fields by invoking per-entry `create_view_field`. |
| `createViewField` | `views.rs` | Add a single view field, defaulting position to `lastPosition + 1`; children events are emitted through the child publisher where applicable. |
| `updateViewField` | `views.rs` | Modify a single view field, supporting both direct and nested update payloads; children events are emitted through the child publisher where applicable. |
| `deleteViewField` / `destroyViewField` | `views.rs` | Remove a single view field. |
| `createViewFilter` | `views.rs` | Add a filter predicate. |
| `updateViewFilter` | `views.rs` | Modify a filter predicate. |
| `deleteViewFilter` / `destroyViewFilter` | `views.rs` | Remove a filter predicate. |
| `createViewFilterGroup` | `views.rs` | Add grouped filter structure. |
| `updateViewFilterGroup` | `views.rs` | Modify grouped filter structure. |
| `deleteViewFilterGroup` / `destroyViewFilterGroup` | `views.rs` | Remove grouped filter structure. |
| `createViewSort` | `views.rs` | Add a sort. |
| `updateViewSort` | `views.rs` | Modify a sort. |
| `deleteViewSort` / `destroyViewSort` | `views.rs` | Remove a sort. |
| Group mutation roots | `views.rs` | Provide CRUD operations for Kanban group and field-group structures; emissions follow the established child-event pattern where present. |
| `updateManyObjects` | `handlers.rs` | Validate input identity uniqueness, run batchable object updates, then publish one `objectMetadata updated` event per successful result. |
| `createOneIndex` | `handlers.rs` | Validate object metadata, fields, composite sub-fields, duplicates, limits, and index type, persist the index, load the created entity, and publish `indexMetadata created`. |
| `deleteOneIndex` | `handlers.rs` | Load and protect system indices, delete custom index metadata, run the migration, and publish `indexMetadata deleted` with the pre-deletion DTO. |

The view types allowed by the handler include table, Kanban, calendar, list, and corresponding widget variants. Filter operands, sort directions, logical operators, aggregate operations, group load limits, default column width, and related constants live at the top of `views.rs`.

```mermaid
sequenceDiagram
    participant UI as "Record index UI"
    participant Records as "records.rs"
    participant Server as "metadata GraphQL"
    participant Views as "views.rs"
    participant DB as "Postgres"
    participant Events as "events.rs"

    UI->>Records: Call create_view_from_current(name, type)
    Records->>Server: POST { createView }
    Server->>Views: create_view(ctx)
    Views->>DB: INSERT core.view
    DB-->>Views: Created view
    Views->>Events: publish_metadata_event(Created, "view")
    Records->>Server: POST { createManyViewFields(inputs) }
    Records->>Server: POST { createViewFilter(...) } x N
    Records->>Server: POST { createViewSort(...) } x M
    Server-->>UI: SSE triggers metadata hash change → cache invalidation
```

**Diagram sources**
- [record_index.rs:1004-1270](file://rust/crates/front-app/src/record_index.rs#L1004-L1270)
- [records.rs:302-438](file://rust/crates/front-app/src/records.rs#L302-L438)
- [api.rs:245-317](file://rust/crates/server/src/metadata/api.rs#L245-L317)
- [views.rs:680-740](file://rust/crates/server/src/metadata/api/views.rs#L680-L740)
- [views.rs:993-1173](file://rust/crates/server/src/metadata/api/views.rs#L993-L1173)

### Important verification notes

- `create_view_from_current` is the documented driver for the current UI slice.
- It copies active view fields from a source view, optionally preserving column size.
- It also copies filters and sorts associated with the source view.
- Only flat filter and sort nodes are persisted by the create-view path shown here; grouping mutation routes exist but may not all be exercised by the initial create flow.
- `updateViewField` now supports an optional nested input shape where an existing field is addressed by `id` and receives its patch under `update`.
- The HANDOFF confirms that column visibility has been wired end-to-end; it does not claim full upstream authorization parity beyond creation.

**Section sources**
- [api.rs:245-317](file://rust/crates/server/src/metadata/api.rs#L245-L317)
- [handlers.rs:100-130](file://rust/crates/server/src/metadata/api/handlers.rs#L100-L130)
- [views.rs:1-40](file://rust/crates/server/src/metadata/api/views.rs#L1-L40)
- [views.rs:1158-1260](file://rust/crates/server/src/metadata/api/views.rs#L1158-L1260)
- [records.rs:302-438](file://rust/crates/front-app/src/records.rs#L302-L438)

## Column Visibility Wiring

### Hiding a column

Hiding a visible column sends `updateViewField { id, isVisible: false }`. The request carries the view field’s database identifier as `id`, not merely the displayed label; this matters because some objects, such as Person, can have two fields labelled identically (for example, multiple Email columns). The handler resolves the child identifier, loads the existing row, applies the boolean `isVisible` patch alongside other writable columns, and returns the updated field DTO.

Key implementation points:

- The mutation validates the view field ID and owner using `resolve_child_id`, `child_parent_view_id`, and `assert_can_modify_view`.
- The `update_view_field` handler computes an effective update map and reads individual fields from `input_of(ctx)`.
- If the caller does not own the unlisted view being modified, the same ownership guard used by other view mutations applies.

```mermaid
sequenceDiagram
    participant User as "User"
    participant ColumnsMenu as "Columns menu"
    participant Client as "records.rs"
    participant Server as "metadata GraphQL"
    participant Views as "views.rs"

    User->>ColumnsMenu: Toggle a column off
    ColumnsMenu->>Client: updateViewField({ id, isVisible: false })
    Client->>Server: POST { updateViewField }
    Server->>Views: update_view_field(ctx)
    Views->>Views: resolve_child_id + assert_can_modify_view
    Views->>Views: merged_update(&input)
    Views->>DB: UPDATE core."viewField" WHERE id AND workspaceId
    DB-->>Views: Updated view field DTO
    Views-->>Client: New isVisible state
    Client-->>ColumnsMenu: Refresh column set
```

**Diagram sources**
- [views.rs:573-640](file://rust/crates/server/src/metadata/api/views.rs#L573-L640)
- [views.rs:1158-1260](file://rust/crates/server/src/metadata/api/views.rs#L1158-L1260)

### Adding a column

Adding an invisible column mirrors the upstream behavior described in the handoff. The front end calls `createViewField` with:

| Property | Value |
|---|---|
| `fieldMetadataId` | The target object field. |
| `viewId` | The view receiving the new column. |
| `size` | `100`. |
| `position` | The previous maximum position plus one, matching `lastPosition + 1`. |
| `isVisible` | Defaulted to `true` by the handler when absent. |

The server validates ownership and field membership, rejects duplicate canonical field+view pairs when requested as canonical, assigns an explicit UUID when provided, and falls back to the next position derived from the latest existing position for that view.

```mermaid
flowchart TD
    Trigger["Show hidden column"] --> Request["createViewField"]
    Request --> OwnerCheck["assert_can_modify_view(ctx, viewId, None)"]
    OwnerCheck --> FieldCheck["Validate field exists on view object"]
    FieldCheck --> Canonical{"isCanonical?"}
    Canonical -- "Yes, duplicate" --> Conflict["Return GraphQlError::conflict"]
    Canonical -- "No or unique" --> Position["Use given position<br/>or next_view_field_position"]
    Position --> Insert["INSERT core.\"viewField\""]
    Insert --> Dto["Return view_field_dto"]
```

**Diagram sources**
- [views.rs:1068-1157](file://rust/crates/server/src/metadata/api/views.rs#L1068-L1157)

### Nested update support

The `update_view_field` function builds an effective update map from the raw input and then reads individual writable properties. Because the effective payload includes any nested data supplied in `update`, callers may address the mutation with `{ id, update: { isVisible: false } }`. Direct keys such as `isVisible`, `size`, `position`, `aggregateOperation`, `isActive`, `viewFieldGroupId`, and `relationTargetFieldMetadataId` are still supported; presence checks control whether grouped and relation-related fields are accepted.

**Section sources**
- [HANDOFF-2026-11-29.md:1-23](file://rust/HANDOFF-2026-11-29.md#L1-L23)
- [views.rs:1068-1157](file://rust/crates/server/src/metadata/api/views.rs#L1068-L1157)
- [views.rs:1158-1260](file://rust/crates/server/src/metadata/api/views.rs#L1158-L1260)

## Create View UI Flow

### Entry point

The view picker under the record index header contains four default view buttons plus a conditional “Create view” item. The item appears only when the user can persist view changes — that is, either when the current user’s workspace permission context allows `Views`, or when the currently selected view is an unlisted view whose `created_by_user_workspace_id` matches that member’s workspace ID.

Selecting “Create view” opens the form. The selected view label comes from the current record and view selection logic; persistent storage keys track the selected view ID and recorded view type per object.

Key paths:

- Menu population and conditional “Create view” item: near line 1370–1393 in `record_index.rs`.
- Permission memo and ownership fallback: near line 958–996 in `record_index.rs`.
- Form submission: near line 1004–1160.
- Form markup and toggle-column trigger: near line 1160–1425.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Picker as "View picker"
    participant Form as "Create view form"
    participant Store as "LocalStorage"
    participant Client as "records.rs"
    participant Server as "GraphQL"

    User->>Picker: Click "Create view"
    Picker->>Form: Open create panel
    User->>Form: Enter name and choose type
    User->>Form: Submit
    Form->>Store: Write view type
    Form->>Client: create_view_from_current(source, name, type)
    Client->>Server: createView
    Server-->>Client: New view
    Client->>Server: createManyViewFields
    Client->>Server: createViewFilter x N
    Client->>Server: createViewSort x M
    Server-->>Client: SSE metadata event with updated_collection_hash
    Client-->>Form: Invalidate metadata cache, re-render
```

**Diagram sources**
- [record_index.rs:958-1270](file://rust/crates/front-app/src/record_index.rs#L958-L1270)
- [records.rs:302-438](file://rust/crates/front-app/src/records.rs#L302-L438)
- [record_index.rs:637-680](file://rust/crates/front-app/src/record_index.rs#L637-L680)

### Behavior

1. The selector rejects empty names and concurrent creations.
2. It finds the preferred source view based on stored state and metadata.
3. If there is no suitable source view, it reports an error instead of proceeding.
4. On success, it selects the newly created view ID, updates stored view identity, collapses the panel, clears the input, invalidates the metadata cache, and forces a UI revision bump.
5. The frontend relies on the metadata SSE event subscription for cache invalidation: when the `updated_collection_hash` changes, its metadata cache is invalidated and the reactive graph redraws.

This is a practical integration path: the end-to-end browser exercise verifies the network sequence, the resulting view, its column headers, persistence of the local view ID, and restoration after hard reload.

**Section sources**
- [record_index.rs:1004-1270](file://rust/crates/front-app/src/record_index.rs#L1004-L1270)
- [records.rs:302-370](file://rust/crates/front-app/src/records.rs#L302-L370)
- [HANDOFF-2026-11-29.md:12-33](file://rust/HANDOFF-2026-11-29.md#L12-L33)

### Existing view metadata queries

The client requests:

- `views`: id, name, key, object metadata id, position, type, icon, visibility, and `createdByUserWorkspaceId`.
- `viewFields`: id, field metadata id, view id, visibility, position, size, active status, canonical flag, aggregate operation, group ID, and relation target field metadata.
- `viewFilters`: predicate shape including operand, value, group id, sort, and relation target field metadata.
- `viewSorts`: direction and relation target field metadata.

The `VIEWS_QUERY` constant already includes `type`, `icon`, `visibility`, and now `createdByUserWorkspaceId`, showing the front end depends on those newer read-side fields for ownership evaluation.

**Section sources**
- [records.rs:18-30](file://rust/crates/front-app/src/records.rs#L18-L30)
- [metadata_store.rs:108-122](file://rust/crates/front-core/src/metadata_store.rs#L108-L122)

## Read-side Changes

### `views`: type, icon, visibility, resolved name

The read side returns a view’s type, icon, visibility, and a display name produced by `resolve_view_name`. This applies both to the dedicated view node DTO used by `views.rs` and to the service-layer `view_dto` used by the generic handler path.

In the handler:

- `get_views` builds a query filtered by workspace and soft-deletion state, with optional `objectMetadataId` and `viewTypes` arguments.
- It orders results by `position`, then `id`.
- Results are projected through `upstream_view_rows(..., view_dto)`.
- Name resolution uses singular and plural object labels resolved from `objectMetadata`.

In `views.rs`:

- `VIEW_NODE_COLUMNS` includes all relevant view configuration fields.
- `view_node_dto` passes the raw name and object labels to `resolve_view_name`.

```mermaid
classDiagram
    class ViewNodeRow {
        +id Uuid
        +name String
        +key Option~String~
        +object_metadata_id Uuid
        +position f64
        +view_type String
        +icon String
        +visibility String
        +object_label_singular Option~String~
        +object_label_plural Option~String~
    }

    class ServiceViewDto {
        +id String
        +name String
        +key Option~String~
        +objectMetadataId String
        +position f64
        +type String
        +icon String
        +visibility String
        +createdByUserWorkspaceId String?
    }

    ViewNodeRow --> ServiceViewDto : "view_node_dto resolves name"
```

**Diagram sources**
- [views.rs:22-38](file://rust/crates/server/src/metadata/api/views.rs#L22-L38)
- [views.rs:178-237](file://rust/crates/server/src/metadata/api/views.rs#L178-L237)
- [handlers.rs:1479-1527](file://rust/crates/server/src/metadata/api/handlers.rs#L1479-L1527)
- [service.rs:1447-1467](file://rust/crates/server/src/metadata/api/service.rs#L1447-L1467)

### `viewFields`: expanded column information

The handler selects additional columns:

- `isCanonical`
- `aggregateOperation`
- `viewFieldGroupId`
- `relationTargetFieldMetadataId`

These map to view field configuration such as canonical identification, Kanban aggregation settings, group membership, and relation target field resolution.

The read endpoints return plain arrays rather than wrapping each result in a `createOne`-style envelope. `get_view_fields` uses `upstream_view_children`, passing the `VIEW_FIELD_COLUMNS`, ordering by position, and projecting the view field DTO.

```mermaid
erDiagram
  CORE_VIEW ||--o{ CORE_VIEW_FIELD : has
  CORE_VIEW ||--o{ CORE_VIEW_FILTER : defines
  CORE_VIEW ||--o{ CORE_VIEW_SORT : orders_by
```

**Diagram sources**
- [handlers.rs:1528-1559](file://rust/crates/server/src/metadata/api/handlers.rs#L1528-L1559)
- [service.rs:1368-1467](file://rust/crates/server/src/metadata/api/service.rs#L1368-L1467)

The service-level DTOs preserve those fields so the front end can inspect them when rendering columns.

### `createdByUserWorkspaceId` in view rows

The `VIEW_COLUMNS` constant projects the database column `"createdByUserWorkspaceId"` as `created_by_user_workspace_id`. The service-layer mapping places this value into the JSON field `createdByUserWorkspaceId`, and the front-end minimal view DTO owns `created_by_user_workspace_id: Option<String>`.

This enables the ownership comparison needed when the workspace-level `VIEWS` flag is absent: the UI compares the current caller’s workspace ID with the selected view’s `created_by_user_workspace_id` while requiring the view’s `visibility` to be `UNLISTED`.

**Section sources**
- [handlers.rs:1290-1360](file://rust/crates/server/src/metadata/api/handlers.rs#L1290-L1360)
- [service.rs:1368-1475](file://rust/crates/server/src/metadata/api/service.rs#L1368-L1475)
- [metadata_store.rs:108-122](file://rust/crates/front-core/src/metadata_store.rs#L108-L122)
- [records.rs:18-30](file://rust/crates/front-app/src/records.rs#L18-L30)

## Workspace Permission Gating and Ownership Check

### Create view and Columns button gating

The view-picker code derives a single memo called `can_persist_view_changes`. Its evaluation order is:

1. Read the current user’s permission context from `auth.user`.
2. Convert it to `PermissionContext::from_current_user` and check whether `PermissionFlag::Views` is allowed.
3. Return `true` immediately if the flag is present.
4. If not, require a selected `selected_view_id`.
5. Resolve the current caller’s workspace ID from `user.currentUserWorkspace.id`.
6. Find the selected view by id in `view_metadata.views`.
7. Allow persistence only when the selected view’s `visibility` is `UNLISTED` **and** its `created_by_user_workspace_id` equals the caller’s workspace ID.

The memo is used in two places:

- Rendering the “Create view” menu item.
- Setting the `disabled` attribute on the Columns button.

If the current user is missing, no view is selected, the selected view cannot be found, the view is not unlisted, or the owner does not match, the memo evaluates to `false` and hides/disables the controls.

```mermaid
flowchart TD
    Eval["Evaluate can_persist_view_changes"] --> HasFlag{"Permissions allow Views?"}
    HasFlag -- "Yes" --> Allow(["True"])
    HasFlag -- "No" --> HasView{"Selected view id exists?"}
    HasView -- "No" --> Deny(["False"])
    HasView -- "Yes" --> Caller["Resolve currentUserWorkspace.id"]
    Caller --> ViewFound{"View found in view_metadata.views?"}
    ViewFound -- "No" --> Deny
    ViewFound -- "Yes" --> OwnerTest{"visibility == UNLISTED<br/>AND created_by_user_workspace_id == caller"}
    OwnerTest -- "Yes" --> Allow
    OwnerTest -- "No" --> Deny
```

**Diagram sources**
- [record_index.rs:958-996](file://rust/crates/front-app/src/record_index.rs#L958-L996)
- [record_index.rs:1383-1404](file://rust/crates/front-app/src/record_index.rs#L1383-L1404)

### Creation requires the VIEWS flag

At startup, `create_view` treats a null or missing `isPrivate` as `false`, meaning ordinary calls produce workspace-level views. Such calls enter `assert_can_create_view`, which:

1. Grants immediate allowance for private (`UNLISTED`) views if an authenticated caller is present.
2. Rejects anonymous private-view attempts with a forbidden error.
3. Requires the caller’s `user_workspace_id` to have the `VIEWS` permission flag for non-private view creation.

Permission evaluation uses `events::acl::load_permission_flag_acl` against the current workspace and compares the caller against the loaded ACL entry for `VIEWS`.

```mermaid
flowchart TD
    Input["createView(input)"] --> IsPrivate{"isPrivate or UNLISTED?"}
    IsPrivate -- "Yes" --> Authed{"Authenticated user?"}
    Authed -- "No" --> Forbidden["FORBIDDEN: cannot create workspace-level views"]
    Authed -- "Yes" --> Allowed(["Allowed"])
    IsPrivate -- "No" --> Flag{"Caller has VIEWS flag?"}
    Flag -- "No" --> Forbidden
    Flag -- "Yes" --> Allowed
```

**Diagram sources**
- [views.rs:573-640](file://rust/crates/server/src/metadata/api/views.rs#L573-L640)
- [views.rs:668-740](file://rust/crates/server/src/metadata/api/views.rs#L668-L740)

### Modification uses a different per-view guard

Unlike creation, modifications such as `createViewField`, `updateViewField`, and several other view children call `assert_can_modify_view` with the target view ID. That helper permits the operation if the view itself cannot be identified, otherwise it compares:

- The stored view visibility (`WORKSPACE` or `UNLISTED`).
- The view’s `createdByUserWorkspaceId`.
- The caller’s current user workspace context.
- The intended privacy state of the change.

Existing unlisted views owned by the caller can stay unlisted; changing an existing view toward a less permissive state or outside that ownership path would fail the normal ownership/permission flow.

### Current user restoration after reload

The front-end authentication query fetches `currentUser { id email firstName lastName isEmailVerified currentUserWorkspace { id permissionFlags } }`. The assignment of `current_user_value` wraps this response into the application user state, giving the ownership memo access to `currentUserWorkspace.id`. The authentication callback runs inside `spawn_scoped`, so its asynchronous task is tied to the scoped lifecycle rather than leaking indefinitely during route mount/resume.

This restoration ensures that the condition evaluating `user.currentUserWorkspace.id` is satisfied after a page reload, allowing a workspace member without the `VIEWS` flag to still see view controls for their own unlisted view.

**Section sources**
- [record_index.rs:958-996](file://rust/crates/front-app/src/record_index.rs#L958-L996)
- [auth.rs:387-403](file://rust/crates/front-app/src/auth.rs#L387-L403)

**Section sources**
- [views.rs:573-640](file://rust/crates/server/src/metadata/api/views.rs#L573-L640)
- [views.rs:1068-1157](file://rust/crates/server/src/metadata/api/views.rs#L1068-L1157)
- [views.rs:1158-1260](file://rust/crates/server/src/metadata/api/views.rs#L1158-L1260)

## Standard Index View Backfill

Pre-seeded workspaces may lack the standard `INDEX` view and its view fields. This slice adds a sweep that detects and seeds such objects.

### Gate

Backfill is enabled only when `NUDGE_STANDARD_VIEW_BACKFILL=true`. Environment variable normalization accepts `"true"` or `"1"`.

### Scan logic

The scan selects workspaces where:

- The workspace is not soft-deleted.
- The activation status is `CREATED` or `ACTIVE`.
- At least one object metadata exists in the workspace.
- No view with `key = 'INDEX'` exists.

Rows are ordered by creation time.

### Seeding

For each matching workspace, `seed_standard_index_views` runs migration logic. When rows are inserted, the workspace metadata version is incremented, the update timestamp is refreshed, and the workspace maps cache is invalidated.

```mermaid
flowchart TD
    Start([Start]) --> Enabled{"NUDGE_STANDARD_VIEW_BACKFILL true?"}
    Enabled -- "No" --> Exit([Exit])
    Enabled -- "Yes" --> Scan["Scan workspaces without INDEX view"]
    Scan --> Empty{"Any workspace found?"}
    Empty -- "No" --> Exit
    Empty -- "Yes" --> Seed["Seed standard index views and fields"]
    Seed --> Increment["Increment workspace metadataVersion"]
    Increment --> Invalidate["Invalidate workspace maps"]
    Invalidate --> Next["Next workspace"]
    Next --> End([Done])
    Exit --> End
```

**Diagram sources**
- [standard_objects.rs:1232-1270](file://rust/crates/server/src/standard_objects.rs#L1232-L1270)

**Section sources**
- [standard_objects.rs:1232-1270](file://rust/crates/server/src/standard_objects.rs#L1232-L1270)
- [HANDOFF-2026-11-29.md:1-20](file://rust/HANDOFF-2026-11-29.md#L1-L20)

## Object, Field, and Index Metadata Mutation Events

This section extends the metadata broadcast coverage to the record/object/index mutation handlers referenced by the update reason.

### Batch object updates: `updateManyObjects`

`update_many_objects` takes a batch input, validates it, delegates mutation to `update_objects`, then publishes one metadata event per returned node:

| Element | Published value |
|---|---|
| Entity name | `"objectMetadata"` |
| Event type | `MetadataEventType::Updated` |
| Record id | Extracted from the node’s `id` field, defaulting to an empty string when absent. |
| Before data | `None` |
| After data | The entire mutated node returned by `update_objects`. |
| Parent views | `None`, because batch object updates do not carry view-scoped parent metadata. |

Important behavioral consequence: publishing occurs inside `for node in &results`. It is not protected by a transactional boundary around event emission, so it executes after `update_objects` has already succeeded for all entries. Consequently:

- A successful batch returns a list of result nodes.
- For every element in that list, `publish_metadata_event` is called once.
- Subscribers therefore receive one `objectMetadata updated` event per successfully completed batch element, not one aggregate event for the whole mutation.
- Errorful batch mutations do not reach the publication loop; they return early with `GraphQlError::user_input` for empty input, duplicate ids, disallowed non-batchable properties, or unknown update ids.

```mermaid
flowchart TD
    Inputs["updateManyObjects(inputs)"] --> Empty{"inputs empty?"}
    Empty -- "Yes" --> EmptyResult(["[]"])
    Empty -- "No" --> Validate["update_objects(ctx, inputs)"]
    Validate --> Success{"Batch success?"}
    Success -- "No" --> MutationError(["Return GraphQlError"])
    Success -- "Yes" --> EmitLoop["for each result node"]
    EmitLoop --> Publish["publish_metadata_event('objectMetadata', Updated, nodeId, before=null, after=node)"]
    Publish --> More{"More nodes?"}
    More -- "Yes" --> EmitLoop
    More -- "No" --> ReturnResults(["Return results"])
```

**Diagram sources**
- [handlers.rs:407-434](file://rust/crates/server/src/metadata/api/handlers.rs#L407-L434)

### Index creation: `createOneIndex`

`create_one_index` follows a comprehensive validation path before persistence:

1. Requires the `index` input object and extracts `objectMetadataId`.
2. Resolves object metadata and rejects missing objects with a `INDEX_OBJECT_NOT_FOUND` extension.
3. Requires at least one index field.
4. Parses `indexType` as an `IndexType` and rejects invalid values.
5. Iterates `fields`, requiring `fieldMetadataId` for each entry.
6. Enforces deduplication over `<fieldMetadataId>::<subFieldName>`.
7. Requires composite fields such as address-like types to provide a sub-field, and rejects sub-fields for non-composite fields.
8. Restricts GIN indexes to compatible field types and forbids sub-properties under GIN.
9. Enforces a per-object custom index limit.
10. Builds column names for relation, composite, and regular fields.
11. Assigns a universal identifier across the index metadata and its field metadata rows.
12. Persists the index through `run_migration`.
13. Reloads flat maps, finds the created entity by its universal identifier, converts it to a DTO, and publishes `indexMetadata created`.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Handler as "create_one_index"
    participant Maps as "flat_maps"
    participant Migration as "run_migration"
    participant Publisher as "publish_metadata_event"

    Client->>Handler: CreateIndexInput
    Handler->>Maps: Resolve object_metadata_id
    Handler->>Handler: Validate fields + limits + indexType
    Handler->>Migration: Persist UniversalFlatIndexMetadata
    Handler->>Maps: Reload and find created index
    Handler->>Publisher: Created("indexMetadata", id, newData=DTO)
    Publisher-->>Client: SSE event delivered
```

**Diagram sources**
- [handlers.rs:946-1195](file://rust/crates/server/src/metadata/api/handlers.rs#L946-L1195)

### Index deletion: `deleteOneIndex`

`delete_one_index` first requires the index id, resolves it through `flat_maps.index_metadata_maps`, and refuses deletion of system-side-effect indices with a `CANNOT_DELETE_SYSTEM_INDEX` subcode. Once confirmed deletable, it deletes the `IndexMetadata` entity, runs the migration, loads the pre-deletion DTO, and publishes `indexMetadata deleted` with that DTO as the before value and `None` for after data.

```mermaid
flowchart TD
    Id["Index id"] --> Lookup["Find by id"]
    Lookup --> Found{"Index found?"}
    Found -- "No" --> NotFound["Not found"]
    Found -- "Yes" --> Protected{"Is system index?"}
    Protected -- "Yes" --> Forbidden["Forbidden"]
    Protected -- "No" --> Delete["Delete via FlatEntityOperationsMatrix"]
    Delete --> Dto["Load index_dto"]
    Dto --> Publish["publish_metadata_event(Deleted, before=dto, after=null)"]
    Publish --> Result(["Return dto"])
```

**Diagram sources**
- [handlers.rs:1197-1246](file://rust/crates/server/src/metadata/api/handlers.rs#L1197-L1246)

### Before and after data semantics

The observed callers illustrate three patterns:

| Mutation | `before` | `after` | Meaning |
|---|---:|---:|---|
| `update_many_objects` | `None` | Each updated node | Batch update notifications report the final object without capturing previous state. |
| `create_one_index` | `None` | Created index DTO | Creation reports the persisted resource but does not need a previous version. |
| `delete_one_index` | Pre-delete DTO | `None` | Deletion preserves the deleted resource for subscribers; consumers can reconcile removal. |

These shapes matter for external systems listening over the metadata event stream. A consumer must treat `after` as authoritative for updates and creation, and `before` as authoritative for deletions.

**Section sources**
- [handlers.rs:407-434](file://rust/crates/server/src/metadata/api/handlers.rs#L407-L434)
- [handlers.rs:946-1195](file://rust/crates/server/src/metadata/api/handlers.rs#L946-L1195)
- [handlers.rs:1197-1246](file://rust/crates/server/src/metadata/api/handlers.rs#L1197-L1246)
- [events.rs:1-39](file://rust/crates/server/src/metadata/api/events.rs#L1-L39)

## Open Work and Limitations

The handoff explicitly enumerates the main gaps. The evidence confirms these claims rather than inventing new ones.

| Open item | Current state | Required next step |
|---|---|---|
| Filter/sort persistence | Builder state is local | Wire builder actions to `createView*`/`updateView*`/`destroyView*` for filters and sorts, including grouped predicates. Respect the existing store’s omission of `viewFilterGroupId`. |
| View rename and reorder UI | Server supports view update routes | Wire move events and rename actions; upstream sends `updateView { position }` for moved views. |
| `viewFieldGroup` and Kanban controls | Handlers for seeding and related config exist | Implement column width and aggregate controls. |
| SSE-driven invalidation maturity | Metadata events are emitted; record index subscribes to SSE and invalidates metadata by hash, but the broader view-edit flow still often performs local cache invalidation and revisions manually. | Verify that all client subscriptions consume the metadata events consistently and do not duplicate invalidation. |
| Full upstream visibility/private-guard parity beyond creation | `destroyView` refuses the only view and deactivates engine-owned views; private-vs-workspace modification gate is not fully ported | Port upstream private-vs-workspace visibility guard such as `useCanPersistViewChanges`/`viewAccessService.canUserModifyView`. |
| Leptos double-mount behavior | Task lifecycle fixed to scoped cancellation, but route mounting still doubles | Watch for growth effects; already mitigated at the task-cancellation layer. |
| General filter builder persistence | Select sort persistence survives in observed flows; complex filter builder state does not | Persist filter builder state through the view-filter mutation family. |
| Ownership exposure across all clients | The minimal view DTO includes `created_by_user_workspace_id` | Verify downstream consumers render ownership-aware controls consistently. |

**Section sources**
- [HANDOFF-2026-11-29.md:34-89](file://rust/HANDOFF-2026-11-29.md#L34-L89)
- [HANDOFF-2026-11-29.md:107-138](file://rust/HANDOFF-2026-11-29.md#L107-L138)
- [record_index.rs:637-680](file://rust/crates/front-app/src/record_index.rs#L637-L680)

## Error and Validation Points

### Request-level errors

- Too-large request bodies and unreadable JSON return a successful HTTP response containing GraphQL errors.
- Missing or invalid POST body strings produce a validation error.
- GET requests require a query string.
- Non-metadata root fields return a validation error stating the query field cannot be accessed.
- Unsupported or unmapped root field names fall through to a general dispatcher error.

### Permission-level errors

- Creating a private view without authentication produces a FORBIDDEN error stating the caller does not have permission to create workspace-level views.
- Creating a normal workspace-level view without the `VIEWS` permission flag produces a FORBIDDEN error from the same guard.
- Duplicate canonical view fields for the same field and view conflict.
- Unknown or invalid identifiers can reach internal errors unless a handler explicitly converts them to a not-found response.

### Event-audit boundary

The event broadcast layer itself does not reject unauthorized mutations; it uses the workspace ACL loaded in the calling mutation context. A malformed or early-returning mutation may still publish an event, so callers should ensure they publish after successful persistence or handle pre-published state correctly. In the current `updateManyObjects` implementation, the loop publishes one event per result after the mutation stage has already succeeded; callers should not assume that an emitted object-metadata event is individually compensatable if later business logic fails elsewhere.

### Input-level errors

View mutation inputs use helpers like `require_string` and `optional_string`, so missing required values are reported as user-input errors. The `GraphQlError` model wraps message and sub-code information; handler helper functions compose payloads into `{ data, errors }`.

### Data-level errors

Several places return user-input errors when required identifiers or inputs are absent, while database failures generally surface as internal errors. Some mutation-specific guards, such as refusing deletion of the last view of an object and protecting reserved `INDEX` keys, belong to the mutation handlers referenced in `views.rs`.

```mermaid
flowchart TD
    Input["Mutation input"] --> Validate["Require presence and valid type"]
    Validate --> Valid{"Valid?"}
    Valid -- "No" --> ValidationError["GraphQlError::user_input"]
    Valid --> Permissions["Check VIEWS flag / ownership"]
    Permissions --> PermsOK{"Authorized?"}
    PermsOK -- "No" --> Forbidden["GraphQlError::forbidden/conflict"]
    PermsOK --> Persist["Persist change"]
    Persist --> DbError{"Database error?"}
    DbError -- "Yes" --> InternalError["GraphQlError::internal"]
    DbError -- "No" --> Result["Returned node"]
    Result --> Project["Project GraphQL projection"]
```

**Diagram sources**
- [api.rs:106-145](file://rust/crates/server/src/metadata/api.rs#L106-L145)
- [api.rs:136-233](file://rust/crates/server/src/metadata/api.rs#L136-L233)
- [handlers.rs:28-79](file://rust/crates/server/src/metadata/api/handlers.rs#L28-L79)
- [views.rs:573-740](file://rust/crates/server/src/metadata/api/views.rs#L573-L740)

**Section sources**
- [api.rs:106-145](file://rust/crates/server/src/metadata/api.rs#L106-L145)
- [api.rs:136-233](file://rust/crates/server/src/metadata/api.rs#L136-L233)
- [api.rs:423-479](file://rust/crates/server/src/metadata/api.rs#L423-L479)
- [handlers.rs:28-79](file://rust/crates/server/src/metadata/api/handlers.rs#L28-L79)
- [handlers.rs:100-130](file://rust/crates/server/src/metadata/api/handlers.rs#L100-L130)
- [handlers.rs:407-434](file://rust/crates/server/src/metadata/api/handlers.rs#L407-L434)
- [handlers.rs:946-1195](file://rust/crates/server/src/metadata/api/handlers.rs#L946-L1195)
- [handlers.rs:1197-1246](file://rust/crates/server/src/metadata/api/handlers.rs#L1197-L1246)
- [views.rs:573-740](file://rust/crates/server/src/metadata/api/views.rs#L573-L740)

## Performance Characteristics

- The metadata GraphQL endpoint caps request bodies to 1 MB.
- The front-end metadata loader uses retries and a short timeout loop so repeated token-based loads converge rather than run forever.
- The create flow batches `createManyViewFields`, reducing separate mutations when copying multiple view fields.
- Individual flat filters and sorts are still sent as separate mutations inside `create_view_from_current`.
- The backfill scan orders eligible workspaces by creation time and increments the workspace metadata version after successful writes, which lets caches know they need invalidation.
- A large read-only constant of allowed values lives in `views.rs`; the validator is likely applied before expensive persistence operations, though actual validation depth is determined by the handlers it exports.
- Column visibility toggling avoids re-creating fields; hiding updates only the existing row’s visibility flags.
- `can_persist_view_changes` is evaluated incrementally as a Leptos memo from the current user, selected view ID, and view metadata, avoiding unnecessary recomputation.
- Metadata events are published per successful mutation and delivered via `event_streams.publish_metadata` scoped to the workspace and parent view hierarchy.
- The frontend SSE subscription compares `updated_collection_hash` against previously seen values, dropping duplicate metadata events and performing one cache invalidation per changed stream.

Potential improvements worth noting:

- Batching filter and sort copies could reduce round-trips.
- Centralizing event emission through higher-level commit boundaries would avoid inconsistent half-state publication when later steps fail.
- Additional server-side guards around edit/delete could prevent unnecessary mutation attempts from unauthorized clients before reaching the database.
- Moving ownership calculation behind an explicit `canUpdateOwnUnlistedView` memo or helper could make the UI permission flow easier to audit across future changes.

[No sources needed since this section provides general guidance derived from earlier sourced locations]

## Conclusion

The ported slice makes named user views writable at the GraphQL metadata layer and wires them to real browser actions. All required root fields are registered, dispatch routes exist, and the read side exposes richer view and view field properties. The UI provides an entry point, a functional create workflow backed by backend mutations for creating a view, copying its active fields, and copying basic filters and sorts, plus a Columns menu that hides columns via `updateViewField` and shows them via `createViewField` with size 100 positioned after the last existing column.

A major infrastructure addition in this release is the metadata event broadcast layer. View mutations use `publish_metadata_event`, with child mutations routing through `publish_child_event` or `publish_child_event_by_id` to attach workspace-wide broadcast context and parent-view information. Record object and field metadata handlers similarly emit `Created`, `Updated`, or `Deleted` events. Object batch updates now publish one `objectMetadata updated` event for each successfully updated node in `updateManyObjects`, while index metadata operations publish `indexMetadata created` from `createOneIndex` and `indexMetadata deleted` from `deleteOneIndex`. The front-end record index subscribes to the server event stream and invalidates its metadata cache whenever a new `updated_collection_hash` arrives, causing a reactive revision bump instead of requiring manual reload.

Important security and correctness details in this release include view-control gating based on the `VIEWS` flag, ownership fallback for unlisted views owned by the current caller, the requirement to restore `currentUserWorkspace.id` after page reload, and the fact that event publishing follows successful persistence rather than a transactional boundary. Consumers must therefore treat the emitted events as best-effight notification channels whose existence does not guarantee atomicity between persistence and broadcast.

What remains is primarily integration and security work: wiring up persistence for filters and sorts, implementing reorder/rename/Kanban controls, improving the per-view edit guard, emitting metadata events for real-time subscription clients, and aligning fully with upstream view-modification policies. The standard INDEX view backfill closes a data readiness gap for older workspaces and is clearly gated behind an environment flag.