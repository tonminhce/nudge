# Optimistic Updates Pattern

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [optimistic.rs](file://rust/crates/front-core/src/optimistic.rs)
- [query_cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
- [live_reference.rs](file://rust/crates/front-core/tests/live_reference.rs)
- [front-app Cargo.toml](file://rust/crates/front-app/Cargo.toml)
- [group_by.rs](file://rust/crates/server/src/query/runner/group_by.rs)
- [visibility.rs](file://rust/crates/server/src/query/visibility.rs)
- [style.css](file://rust/crates/front-app/assets/style.css)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Client-Side vs. Server-Side Consistency
7. Dependency Analysis
8. Performance Considerations
9. UI Rendering and Visual Consistency
10. Troubleshooting Guide
11. Best Practices for Implementing Optimistic Mutations
12. Edge Cases and Practical Guidance
13. Conclusion
14. Appendices

## Introduction
This document explains Nudge's optimistic update implementation and shows how to build fast, immediately responsive UI interactions for record edits, relations, deletions, batch operations, and undo workflows. The system applies local changes before server confirmation and rolls them back automatically when a mutation fails or the user explicitly asks for undo. It integrates with Leptos reactivity through query caches so that updated records propagate automatically into UI components.

The core optimistic state machine is intentionally small and layered: it mutates an in-memory record index, patches cached query results, and exposes snapshot-based rollback. Network communication is kept separate from the optimistic logic, so the same rollback behavior can be reused regardless of whether the backend operation fails because of a permission issue, validation failure, network outage, partial operation failure, or server-side conflict.

Group-by view lookups are an important part of the consistency contract: read paths such as `merge_group_by_view_filter` now validate view access against workspace and unlisted visibility rules, reconstruct grouped filter trees from view filter tables, support negation semantics such as `DOES_NOT_CONTAIN` and `IS_NOT`, skip unreadable fields during any-field search, and compose resolved view filters with explicit user-supplied filters using AND composition after combining multiple view-scoped filter branches.

## Project Structure
Nudge separates the optimistic data layer from networking and UI concerns; server-side read helpers enforce permissions independently so clients only observe safe, validated state.

| Layer | Responsibility | Key files |
|---|---|---|
| Optimistic state engine | Applies immediate local mutations, tracks snapshots, and supports rollback | `optimistic.rs` |
| Query cache | Stores GraphQL responses, their status, timestamps, subscriptions, and normalized query keys | `query_cache.rs` |
| Record index | Keeps per-object record lookup by ID and maps which queries reference each record | `query_cache.rs` |
| HTTP client abstraction | Defines GraphQL request/response structures and transport errors | `client.rs` |
| Frontend application package | Declares Leptos integration points used throughout the UI | `front-app/Cargo.toml` |
| Integration test | Shows live round-trip setup of metadata, queries, record indexing, and optimistic editing | `live_reference.rs` |
| Group-by view filter resolution | Validates view access, reconstructs view filters, and composes them with query filters | `group_by.rs` |
| Group-by execution context | Serves group-by queries through visibility and permission gates | `visibility.rs` |
| Record table CSS | Styles table rows, add-new prompts, aggregates, and column headers for optimistic-rendered layouts | `style.css` |

```mermaid
graph TB
  subgraph "Frontend Application"
    UI["Leptos UI<br/>Routed views and controls"]
    Table["Record table<br/>rows, add-new, aggregates"]
  end

  subgraph "Front-Core Data Layer"
    Engine["OptimisticEngine<br/>apply + rollback"]
    Cache["QueryCache<br/>GraphQL response cache"]
    Index["RecordIndex<br/>per-record lookups"]
  end

  subgraph "Network"
    Client["GraphQLClient<br/>transport + envelope handling"]
    Server["Nudge Server API"]
  end

  DB["Postgres"]

  UI --> Engine
  Engine --> Cache
  Engine --> Index
  UI --> Client
  Client --> Server
  Server --> DB

  Table --> Cache
  Table --> Style["Row dividers and header alignment"]
  Cache -.-> UI
  Index -.-> UI
```

**Diagram sources**
- [optimistic.rs:1-239](file://rust/crates/front-core/src/optimistic.rs#L1-L239)
- [query_cache.rs:1-334](file://rust/crates/front-core/src/query_cache.rs#L1-L334)
- [client.rs:1-200](file://rust/crates/front-core/src/client.rs#L1-L200)
- [style.css:328-350](file://rust/crates/front-app/assets/style.css#L328-L350)
- [README.md:127-200](file://README.md#L127-L200)

**Section sources**
- [README.md:127-200](file://README.md#L127-L200)

## Core Components
### OptimisticEngine
`OptimisticEngine` is the central coordination point for optimistic updates. It owns:
- A `QueryCache`, which holds full GraphQL payloads.
- A `RecordIndex`, which keeps indexed copies of individual records and tracks which queries contain those records.

Its main public methods are:

| Method | Behavior | Returns |
|---|---|---|
| `new(cache, records)` | Constructs the engine with existing cache and record index | `OptimisticEngine` |
| `edit_field(object_name, record_id, field_name, value)` | Applies an immediate local change to a single record field | `OptimisticSnapshot` |
| `attach_relation(object_name, record_id, relation_field, target_record)` | Optimistically sets a relation field to an object value | `OptimisticSnapshot` |
| `detach_relation(object_name, record_id, relation_field)` | Optimistically clears the relation field | `OptimisticSnapshot` |
| `rollback(snapshot)` | Restores previously saved records and query payloads | `void` |

The engine does not directly perform HTTP requests. Its job is to mutate the in-memory state so the UI responds instantly, then return a snapshot that describes exactly what changed.

**Section sources**
- [optimistic.rs:1-72](file://rust/crates/front-core/src/optimistic.rs#L1-L72)

### OptimisticSnapshot
`OptimisticSnapshot` is a compact memory representation of the state before an optimistic edit. It stores:
- The affected object name.
- The previous record value for the edited row, if one existed.
- A list of `(QueryKey, pre-mutation data)` pairs for every query whose cached payload was patched.

Rollback replaces those cached query payloads first, then restores the old record when present. This ordering matters: restoring exact pre-edit query data is usually safer than trying to reverse-field-by-field after nested fields have been modified.

**Section sources**
- [optimistic.rs:74-85](file://rust/crates/front-core/src/optimistic.rs#L74-L85)

### QueryCache
`QueryCache` manages:
- Response entries keyed by `QueryKey`.
- Query statuses such as idle, loading, success, and error.
- Per-entry timestamps.
- Subscription tracking used to reconnect or invalidate subscribers.
- Normalized variables so different JSON key orders produce equal cache keys.

For optimistic updates, the cache contributes two things: the ability to find and patch existing query results, and a clean place to restore snapshot data.

**Section sources**
- [query_cache.rs:1-148](file://rust/crates/front-core/src/query_cache.rs#L1-L148)

### RecordIndex
`RecordIndex` maintains:
- A map of `object_name + id` to record values.
- A reverse map from `QueryKey` to `RecordId`s found in a bound response.

When a record changes optimistically, Nudge uses this index to discover all cached queries that reference the affected record and patch them.

**Section sources**
- [query_cache.rs:149-211](file://rust/crates/front-core/src/query_cache.rs#L149-L211)
- [query_cache.rs:212-304](file://rust/crates/front-core/src/query_cache.rs#L212-L304)

### Client Abstraction
The GraphQL client module defines request and response shapes, including:
- `GraphQlResponse`, wrapping optional `data` and optional `errors`.
- `ClientError`, covering transport failures, invalid JSON, GraphQL errors, missing data, SSE errors, and malformed base URLs.
- The `GraphQLClient` trait with `execute` and `execute_data`.

Although optimistic mutations are applied locally first, these types are essential when writing the failure path, where the call must still go to the server and react properly to server failures.

**Section sources**
- [client.rs:1-177](file://rust/crates/front-core/src/client.rs#L1-L177)
- [client.rs:178-200](file://rust/crates/front-core/src/client.rs#L178-L200)

## Architecture Overview
The optimistic update pattern follows three phases: optimistic apply, server confirmation, and recovery.

```mermaid
sequenceDiagram
  participant UI as "Leptos UI"
  participant Engine as "OptimisticEngine"
  participant Cache as "QueryCache"
  participant Index as "RecordIndex"
  participant Client as "GraphQLClient"
  participant Server as "Nudge Server"

  UI->>Engine: "edit_field(...) / attach_relation() / detach_relation()"
  Engine->>Index: "Load before record"
  Engine->>Engine: "Apply field locally"
  Engine->>Index: "Find referencing queries"
  Engine->>Cache: "Patch query payloads"
  Engine-->>UI: "Return OptimisticSnapshot"
  UI->>UI: "Immediate UI feedback"

  UI->>Client: "Send actual mutation"
  Client->>Server: "HTTP / GraphQL request"
  Server-->>Client: "Success or error"

  alt "Mutation succeeds"
    Client-->>UI: "Server response"
    UI->>Cache: "Replace with canonical server result"
    UI->>Engine: "Drop snapshot after commit"
  else "Mutation fails"
    Client-->>UI: "Transport / GraphQL / business error"
    UI->>Engine: "rollback(snapshot)"
    Engine->>Cache: "Restore pre-edit payloads"
    Engine->>Index: "Restore old record"
  end
```

This separation is important:
- The optimistic phase is synchronous with respect to state mutation.
- The server request runs asynchronously and does not block the UI.
- Rollback restores the exact previous state captured by the snapshot.

Read-only GroupBy views use an additional server-side pipeline: `merge_group_by_view_filter` validates that the view belongs to the expected model, enforces `WORKSPACE` or creator-bound `UNLISTED` visibility, reconstructs filter groups from the database, applies negation semantics for unsupported operands, and combines resolved view-scoped filters with an explicit user-supplied filter using AND composition.

**Diagram sources**
- [optimistic.rs:22-72](file://rust/crates/front-core/src/optimistic.rs#L22-L72)
- [optimistic.rs:74-85](file://rust/crates/front-core/src/optimistic.rs#L74-L85)
- [query_cache.rs:68-111](file://rust/crates/front-core/src/query_cache.rs#L68-L111)
- [client.rs:59-88](file://rust/crates/front-core/src/client.rs#L59-L88)
- [client.rs:103-177](file://rust/crates/front-core/src/client.rs#L103-L177)
- [group_by.rs:171-327](file://rust/crates/server/src/query/runner/group_by.rs#L171-L327)

## Detailed Component Analysis

### EditField Implementation Logic
The core edit flow performs five steps:

1. Fetch the current record from the `RecordIndex`.
2. Create or clone the record and set the target field.
3. Insert the updated record into the index.
4. Find all `QueryKey` values whose cached data references that record.
5. Patch every matching cached query result and capture the original values.

```mermaid
flowchart TD
  Start["edit_field called"] --> LoadRecord["Read previous record from RecordIndex"]
  LoadRecord --> CloneOrCreate["Clone record or create minimal object with id"]
  CloneOrCreate --> ApplyField["Set field on record"]
  ApplyField --> IndexUpdate["Write updated record into RecordIndex"]
  IndexUpdate --> FindKeys["Find all QueryKeys referencing the record"]
  FindKeys --> ForEachKey{"Cached entry exists?"}
  ForEachKey -->|Yes| CaptureBefore["Save original cached data"]
  CaptureBefore --> PatchQuery["Patch query payload for matching node"]
  PatchQuery --> MarkSuccess["Mark query status as Success"]
  ForEachKey -->|No| NextKey["Skip non-cached key"]
  MarkSuccess --> ReturnSnapshot["Build and return OptimisticSnapshot"]
  NextKey --> ReturnSnapshot
```

**Diagram sources**
- [optimistic.rs:25-58](file://rust/crates/front-core/src/optimistic.rs#L25-L58)
- [query_cache.rs:193-209](file://rust/crates/front-core/src/query_cache.rs#L193-L209)
- [query_cache.rs:212-286](file://rust/crates/front-core/src/query_cache.rs#L212-L286)

**Section sources**
- [optimistic.rs:22-72](file://rust/crates/front-core/src/optimistic.rs#L22-L72)
- [query_cache.rs:184-211](file://rust/crates/front-core/src/query_cache.rs#L184-L211)
- [query_cache.rs:212-304](file://rust/crates/front-core/src/query_cache.rs#L212-L304)

### Nested Field Writing and Graph Patching
Two supporting helpers make optimistic edits work across complex GraphQL payloads:

- `set_field` recursively writes a dot-separated field path onto a JSON value, creating missing objects along the way. Composite fields like names and addresses benefit from this.
- `patch_record_field` walks a query payload and updates edges by node ID, plus singular mutation results.

```mermaid
flowchart TD
  EditField["Edit a field path like name.firstName"] --> SplitPath["Split path into segments"]
  SplitPath --> LeafNode{"One segment left?"}
  LeafNode -->|Yes| SetLeaf["Replace final leaf value"]
  LeafNode -->|No| EnsureObject["Ensure child is an object"]
  EnsureObject --> Recurse["Recurse into child segment"]
  SetLeaf --> Done["Record updated"]
  Recurse --> Done

  style SetLeaf stroke-width:0
  style EnsureObject stroke-width:0
  style Recurse stroke-width:0
```

**Diagram sources**
- [optimistic.rs:87-109](file://rust/crates/front-core/src/optimistic.rs#L87-L109)
- [optimistic.rs:111-131](file://rust/crates/front-core/src/optimistic.rs#L111-L131)

**Section sources**
- [optimistic.rs:87-131](file://rust/crates/front-core/src/optimistic.rs#L87-L131)

### Snapshot-Based Rollback
Rollback takes an `OptimisticSnapshot` and restores both the record index and cached queries:

1. Restore every `(QueryKey, data)` pair back into the cache.
2. If the snapshot contains a previous record, overwrite the record at the same object and ID.

Because the snapshot preserves complete cached payloads, this avoids fragile incremental reverse operations, especially under nested fields and composite values.

```mermaid
flowchart TD
  Start["rollback(snapshot)"] --> RestoreQueries["Iterate captured (QueryKey, data) pairs"]
  RestoreQueries --> Reinsert["Insert each original data into QueryCache"]
  Reinsert --> HasRecord{"Snapshot has previous record?"}
  HasRecord -->|Yes| RestoreRecord["Overwrite record in RecordIndex"]
  HasRecord -->|No| End["Done"]
  RestoreRecord --> End
```

**Diagram sources**
- [optimistic.rs:72-85](file://rust/crates/front-core/src/optimistic.rs#L72-L85)

**Section sources**
- [optimistic.rs:72-85](file://rust/crates/front-core/src/optimistic.rs#L72-L85)

### Relation Attach and Detach Helpers
Nudge provides convenience wrappers around field editing for relations:

- `attach_relation` writes a full object-like value into the relation field.
- `detach_relation` writes null into the relation field.

These delegate to `edit_field`, which means they inherit the same snapshot, record-index, and query-patch behavior.

**Section sources**
- [optimistic.rs:54-71](file://rust/crates/front-core/src/optimistic.rs#L54-L71)

### Live Reference Round-Trip Example
The integration test shows a realistic workflow:

1. Fetch and hydrate metadata.
2. Build a `FindManyPeople` query from metadata.
3. Execute the query against a live backend.
4. Bind the response to a `RecordIndex`.
5. Insert the raw response into a `QueryCache`.
6. Construct `OptimisticEngine` with those structures.
7. Edit a record field optimistically.
8. Verify the local index and rollback removes the edit.

This test confirms that optimistic state sits on top of real query payloads rather than only simple maps.

**Section sources**
- [live_reference.rs:1-104](file://rust/crates/front-core/tests/live_reference.rs#L1-L104)

## Client-Side vs. Server-Side Consistency
Optimistic UI updates handle responsiveness; server-side consistency handles correctness.

### Immutable Server-State Reference
The optimistic layer trusts its own `OptimisticSnapshot` to represent client-pre-mutation state, but canonical truth comes from the server. Every write path eventually reaches server endpoints where:

- View access is validated for reads that depend on named views.
- Read filters are validated through `validate_filter_read`.
- Named fields referenced by projections are checked by `validate_named_read`.
- Group-by definitions and aggregates are validated by `validate_group_by_read`.
- Row-level security conditions are attached for the active user.

This means the UI should treat optimistic changes as provisional until a durable response arrives.

### Group-By View Filter Hardening
`merge_group_by_view_filter` enforces stronger security and structural validation before constructing view-scoped filters:

| Requirement | Implementation detail |
|---|---|
| View ownership validation | Verifies the selected view’s object matches the queried model and restricts access by `workspaceId`, deletion status, and visibility type |
| Workspace visibility | Any `WORKSPACE`-visible view belonging to the same workspace is allowed |
| Unlisted visibility | `UNLISTED` views require the caller to be inside a workspace and restrict access to views created by that same workspace |
| Filter table scanning | Reads every view filter associated with the view, workspace, and non-deleted rows |
| Group table scanning | Reads `viewFilterGroup` entries to reconstruct nested logical trees |
| Parent-child integrity | Detects unresolved parent IDs, cyclic relationships, and orphaned groups |
| Relation field validation | Requires a relation or morph-relation type when a target field is supplied, and rejects target fields on non-relation fields |
| Target field validation | Resolves the relation, validates that the specified target field belongs to the correct related object, and rejects unmapped targets |
| Operator mapping | Maps `IS` → `eq`, `IS_NOT` → `neq`, `CONTAINS` → case-insensitive match, `DOES_NOT_CONTAIN` → case-insensitive match, plus date-relative operators |
| Negation semantics | `DOES_NOT_CONTAIN` wraps the expression in `not`; `IS_NOT` combines the expression with a null-expression branch using `or` |
| Subfield routing | Recursive expansion of compound filter arrays through `view_filter_expression` |
| Any-field filtering | Adds a per-model text search derived from `anyFieldFilterValue`, skipping fields marked unreadable by schema policy |
| Filter combination | Combines all view-derived filters with AND grouping; combines user-supplied and view-derived filters with AND |

```mermaid
flowchart TD
  Input["merge_group_by_view_filter(view_id, user_workspace, user_filter)"] --> LoadView["Load view by UUID with workspaceId and deletedAt"]
  LoadView --> CheckVisibility{"Permission valid?"}
  CheckVisibility -->|No| Deny["Return permission_denied"]
  CheckVisibility -->|Yes| LoadFilters["Load viewFilter rows"]
  LoadFilters --> LoadGroups["Load viewFilterGroup rows"]
  LoadGroups --> MapFilters["Map each filter through build_group_by_view_filter"]
  MapFilters --> BuildTree["Build recursive tree from root groups"]
  BuildTree --> Integrity["Validate parent links, cycles, and orphaned groups"]
  Integrity --> AnyField{"Has anyFieldFilterValue?"}
  AnyField -->|Yes| AddAnyField["Build searchable text filter for readable fields"]
  AnyField -->|No| CombineView["Combine view filters"]
  AddAnyField --> CombineView
  CombineView --> CombineUser["AND with explicit user filter"]
  CombineUser --> Output["Return merged filter or None"]
  Deny --> Output
```

**Diagram sources**
- [group_by.rs:171-327](file://rust/crates/server/src/query/runner/group_by.rs#L171-L327)
- [group_by.rs:417-643](file://rust/crates/server/src/query/runner/group_by.rs#L417-L643)
- [group_by.rs:750-849](file://rust/crates/server/src/query/runner/group_by.rs#L750-L849)

**Section sources**
- [group_by.rs:141-170](file://rust/crates/server/src/query/runner/group_by.rs#L141-L170)
- [group_by.rs:171-327](file://rust/crates/server/src/query/runner/group_by.rs#L171-L327)
- [group_by.rs:417-643](file://rust/crates/server/src/query/runner/group_by.rs#L417-L643)
- [group_by.rs:750-849](file://rust/crates/server/src/query/runner/group_by.rs#L750-L849)
- [visibility.rs:2535-2650](file://rust/crates/server/src/query/visibility.rs#L2535-L2650)

## Dependency Analysis
The optimistic layer depends on shared frontend utilities; the UI layer depends on the engine.

```mermaid
classDiagram
  class OptimisticEngine {
    +cache
    +records
    +new(cache, records)
    +edit_field(object_name, record_id, field_name, value)
    +attach_relation(object_name, record_id, relation_field, target_record)
    +detach_relation(object_name, record_id, relation_field)
    +rollback(snapshot)
  }

  class OptimisticSnapshot {
    -object_name
    -before_record
    -before_queries
  }

  class QueryCache {
    +entries
    +read(key)
    +insert(key, data)
    +get_mut(key)
    +subscribe(key, subscription_id)
    +unsubscribe(key, subscription_id)
  }

  class QueryKey {
    +operation
    +variables
    +endpoint
    +new(operation, endpoint, variables)
  }

  class RecordIndex {
    +bind_query(key, object_name, data)
    +index_response(object_name, data)
    +insert_record(object_name, record)
    +queries_referencing(object_name, record_id)
  }

  OptimisticEngine --> QueryCache : "reads and patches"
  OptimisticEngine --> RecordIndex : "loads and updates"
  QueryCache --> QueryKey : "uses"
```

**Diagram sources**
- [optimistic.rs:1-85](file://rust/crates/front-core/src/optimistic.rs#L1-L85)
- [query_cache.rs:1-211](file://rust/crates/front-core/src/query_cache.rs#L1-L211)

### Coupling and Cohesion Observations
- `OptimisticEngine` has low coupling beyond its direct dependencies (`QueryCache`, `RecordIndex`) and `serde_json::Value`.
- Field writing helpers are focused and reusable within the file.
- Query mutation patching operates directly on `serde_json::Value`, which makes the pattern flexible but less strongly typed than a domain-model approach.
- There is no network-layer coupling inside `OptimisticEngine`, preserving good separation between UI responsiveness and connectivity.
- Group-by view filter processing is self-contained in `group_by.rs` and exposed as a stable utility for higher-level visibility and GraphQL layers.

**Section sources**
- [optimistic.rs:1-131](file://rust/crates/front-core/src/optimistic.rs#L1-L131)
- [query_cache.rs:1-211](file://rust/crates/front-core/src/query_cache.rs#L1-L211)
- [group_by.rs:171-849](file://rust/crates/server/src/query/runner/group_by.rs#L171-L849)

## Performance Considerations
### Time Complexity
Let:
- `K` = number of queries binding the affected record.
- `E` = average number of edges in those query results.
- `V` = cost of setting or patching JSON fields.
- `F` = number of view filter entries.
- `G` = number of view filter groups.

In the common case, `edit_field`:
- Reads the record: expected O(1) for a hash-map lookup.
- Finds referencing queries: proportional to the index mapping size.
- Iterates known querying keys: O(K).
- Patches each cached payload: roughly O(E × V).

For `merge_group_by_view_filter`:
- Loading filters: O(F).
- Loading groups: O(G).
- Mapping filters and building the group tree: O(F + G).
- Final combination and user-filter merge: O(number of resulting filter branches).

Space complexity:
- Snapshot data grows with the sum of pre-edit query payloads.
- The record index adds one JSON copy per indexed record.
- Cached queries store full GraphQL envelopes.
- View filter reconstruction holds loaded rows and mapped filter values temporarily.

### Optimization Opportunities
| Area | Current behavior | Practical optimization |
|---|---|---|
| Query scanning | Scans all cached payloads for an edge containing the record ID | Add a reverse index from record ID to `(QueryKey, edge path)` |
| Deep cloning | Clones entire payloads into snapshots | Store compact diffs and compute deltas only for affected paths |
| Nested field writing | Creates missing intermediate objects lazily | Track composite schema shape to avoid repeated object construction |
| Batch mutation | Each edit re-scans queried records | Group pending mutations by object and apply once per UI frame |
| Concurrency | Snapshot captures state at edit time | Use mutation versions or immutable append-only snapshots for safe concurrent history |
| View filter rebuilding | Rebuilds filter tree from raw rows per call | Cache decoded view-filter structure behind a short-lived per-request view cache where appropriate |
| Relation target resolution | Re-resolves relation metadata and field identity per filter | Resolve by field metadata ID once per view scope when several filters share the same target |

[No sources needed since this section provides general guidance]

## UI Rendering and Visual Consistency
Optimistic updates affect not only Rust state but also the rendered record table. The record table is styled as a grid-aligned container where the head, body rows, the add-new prompt, and aggregate summaries share the same column layout but differ visually around borders and alignment.

Current behavior:

| Element | Visual rule | Relevance to optimistic updates |
|---|---|---|
| `.record-table-head` | Grid layout, `align-items: center`, later overridden to `align-items: start` for header cell positioning | Head columns stay aligned differently from regular rows |
| `.record-table-row` | Grid layout, row divider via `border-bottom: 1px solid var(--t-border-color-light)` | Each optimized row gets its own divider rather than inheriting a shared class |
| `.record-table-add-new` | Grid layout, same divider color as body rows | Add-new rows align with the same visual rhythm as editable rows |
| `.record-table-aggregates` | Grid layout, sticky bottom aggregate summary | Aggregate footer continues to share the table column grid |
| Header cells `[role=columnheader]` | Explicit 32 px height and `border-bottom: 1px solid var(--t-border-color-light)` | Head cells get their own bottom border instead of relying on the shared head-class selector |

The important change is that the head selector no longer serves as the source for the table row divider color. Instead, `.record-table-row`, `.record-table-add-new`, and `.record-table-aggregates` each receive their own `border-bottom: 1px solid var(--t-border-color-light)`, while `.record-table-head` is primarily responsible for header layout and alignment, and each header cell receives its own bottom border declaration. This adjustment lifts the visual divider relative to the reference port by about one pixel and ensures that optimistic-rendered rows remain consistent with the rest of the table.

```mermaid
flowchart TD
  OptEdit["OptimisticEngine patches record index and queries"] --> State["QueryCache marks updated entry Success"]
  State --> Render["Record table renders from patched payload"]
  Render --> RowStyle[".record-table-row uses border-bottom: 1px solid --t-border-color-light"]
  Render --> HeadStyle[".record-table-head > [role=columnheader] uses its own border-bottom"]
  RowStyle --> PixelAlign["Divider aligned beneath normal rows"]
  HeadStyle --> HeaderAlign["Header column headings aligned separately"]
```

**Diagram sources**
- [optimistic.rs:25-58](file://rust/crates/front-core/src/optimistic.rs#L25-L58)
- [style.css:332-339](file://rust/crates/front-app/assets/style.css#L332-L339)

This visual detail is practical when validating parity for optimistic row states such as hover highlights, focus placement, undo affordances, delete transitions, and drag-and-drop rearrangements. An optimistic change should not alter the divider thickness, grid column widths, sticky aggregate positioning, or header alignment.

**Section sources**
- [style.css:328-350](file://rust/crates/front-app/assets/style.css#L328-L350)

## Troubleshooting Guide
Common issues and their likely locations in the codebase:

| Symptom | Likely cause | Where to investigate |
|---|---|---|
| Optimistic field change appears in the view row but not in a table list | The affected query was not bound to the record index | Confirm `bind_query` is called with the same query key and object name |
| Editing a composite field resets sibling fields | Incorrect nested path or overwriting instead of merging into object | Check dot-separated field path and nested object initialization |
| Undo restores the query but not the detail view | Detail view reads from another cache entry or direct server data | Ensure details also bind to the same record and cache |
| Rollback appears correct, but later server response overwrites it | Server response replaced optimistic state without accounting for pending rollbacks | Coordinate snapshot lifetime with server acknowledgment |
| Network failure leaves UI showing an invalid edit | Failure handler did not call rollback | Inspect client error handling using `ClientError` variants |
| Partial operation fails during batch mutation | Only some mutations succeeded | Apply batched optimistic changes atomically and recover per-item failures |
| GroupBy view returns no groups | View visibility denied or user not in required workspace | Check `permission_denied` path in `merge_group_by_view_filter` |
| Relation view filter is rejected | Missing or invalid relation target field | Validate the relation and target field in `build_group_by_view_filter` |
| User-search terms ignore certain fields | Fields are marked unreadable by schema policy | Check `is_field_unreadable` usage in `build_any_field_view_filter` |
| Grouped filter expression is incorrect | Logical group operator or negation mapping misunderstood | Review `build_group_by_view_filter_group` and `complete_view_filter_expression` |
| Row divider appears shifted compared to the reference implementation | Head no longer shares the row-divider color and column headers use a separate border rule | Compare `.record-table-row` and `.record-table-head > [role=columnheader]` in `style.css` |
| Hover background on an optimistic row feels misaligned | Absolute positioning of `.record-table-row` may overlap adjacent rows during rapid edits | Confirm mutation batching and viewport scrolling do not shift the absolute row stack |

### Error Recovery Flow
The server interaction should use the same error model everywhere, including optimistic flows:

```mermaid
flowchart TD
  Start["Submit optimistic mutation"] --> ServerCall["Call server via GraphQLClient"]
  ServerCall --> Ok{"Server returned data?"}
  Ok -->|Yes| ReplaceData["Replace cache with canonical response"]
  ReplaceData --> KeepSnapshot["Keep snapshot until UI commits"]
  Ok -->|No| CheckType{"Error type"}
  CheckType --> Transport["Transport / JSON / SSE error"]
  CheckType --> Graphql["GraphQL errors"]
  CheckType --> Missing["Missing data"]
  Transport --> Rollback["rollback(snapshot)"]
  Graphql --> Rollback
  Missing --> Rollback
  KeepSnapshot --> Commit["Commit after UI acknowledgment"]
  Rollback --> Notify["Show error notification"]
```

**Diagram sources**
- [client.rs:59-88](file://rust/crates/front-core/src/client.rs#L59-L88)
- [client.rs:89-177](file://rust/crates/front-core/src/client.rs#L89-L177)

**Section sources**
- [client.rs:59-177](file://rust/crates/front-core/src/client.rs#L59-L177)

## Best Practices for Implementing Optimistic Mutations

### Pattern: Optimistic Update Function
Use a function that follows this contract:

1. Call `OptimisticEngine.edit_field`, `attach_relation`, or `detach_relation` and store the returned snapshot.
2. Update Leptos reactive signals based on the newly visible state.
3. Send the server mutation separately.
4. On success, replace cache data with the server response and drop the snapshot.
5. On any failure, call `rollback(snapshot)` and surface the error to the user.

This pattern keeps immediate feedback independent of network timing while guaranteeing consistent recovery.

### Optimistic Delete for Records
Implement deletion by:
- Removing the record from `RecordIndex`.
- Clearing or skipping it in matching query caches.
- Capturing enough state in the snapshot to reconstruct the row.
- Deleting on the server asynchronously.
- Rolling back to the saved record if delete fails.
- Showing an undo affordance even before rollback occurs.

Because the repository's public API currently exposes field editing and relation detachment, record deletion can be built by composing a detach or by extending the engine with a `delete_record` helper that behaves similarly to other mutations.

### Optimistic Field Edits with Undo
For editable fields:
- Save the whole record before the edit.
- Show immediate visual change.
- Provide an explicit undo button that triggers rollback.
- Automatically undo if server confirmation fails.
- After successful confirmation, remove the old record copy so future queries load fresh data.

This matches the existing snapshot strategy already tested for record index restoration.

### Batched Optimistic Operations
Batching reduces repeated scans and redundant UI updates:
- Collect multiple edits into a single pending operation.
- Generate one snapshot describing all affected rows and queries.
- Apply all edits to the record index and query caches.
- Submit all mutations together when possible.
- Rollback everything if any operation fails.
- Merge incremental server responses only after full success.

The current engine does a loop over referenced queries per edit; batching can be added at the caller layer or extended into the engine with a compound snapshot structure.

### Concurrent Mutation Handling
Edge cases include:
- Two users editing the same record.
- Parallel edits to different fields.
- One edit succeeding and another failing.
- UI navigation changing active queries while a background mutation is in flight.

Recommended safeguards:
- Assign each optimistic mutation a monotonically increasing version.
- Reject stale server responses or cache writes that conflict with newer snapshots.
- Treat unknown network errors conservatively and always preserve rollbackability.
- Debounce rapid successive edits to the same field.
- Serialize heavy write paths when transactional server guarantees are required.

### Leptos Reactive Signal Integration
The front-end app declares Leptos as its runtime dependency. The optimistic engine updates pure Rust state (`QueryCache` and `RecordIndex`); UI integration therefore maps those mutations to Leptos signals so components react automatically. Common approaches include:

- Deriving computed signal values from records and queries, so optimistic updates trigger re-renders naturally.
- Using the cache status, updated timestamps, and subscriptions to drive loading indicators and refresh scheduling.
- Wrapping `OptimisticEngine` in a Leptos resource or scope state holder that exposes reactive getters for views and form bindings.
- Avoiding frequent large clones by subscribing to query cache entries where possible.

**Section sources**
- [front-app Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [query_cache.rs:68-111](file://rust/crates/front-core/src/query_cache.rs#L68-L111)
- [optimistic.rs:22-85](file://rust/crates/front-core/src/optimistic.rs#L22-L85)

## Edge Cases and Practical Guidance

| Edge Case | Risk | Recommended handling |
|---|---|---|
| Network failure before server acknowledgment | UI may show a change that never persisted | Always retain snapshot and rollback on transport error |
| Race condition: user edits twice quickly | Later snapshot may overwrite earlier intent | Use mutation IDs or timestamps and reject stale rollbacks |
| Partial operation failure in batch | Some mutations succeed, others fail | Roll back all optimistic changes or provide granular per-operation recovery |
| Server returns conflicting data after optimistic change | Local state diverges from canonical source | Prefer server response after commit, then reconcile conflicts visibly |
| Nested field path misses target object | Change silently ignored | Validate field paths or ensure intermediate composite objects exist |
| Deleted record remains visible | Pagination or unrelated queries do not see removal | Update or evict affected query caches |
| User navigates away while mutation is pending | Snapshot held by dead component | Tie snapshot lifetime to the owning UI scope and cancel or confirm before disposal |
| Unlisted GroupBy view exposed to wrong workspace | Sensitive view becomes readable outside intended context | Rely on view visibility check rejecting non-creator workspaces |
| Relation filter refers to wrong target field | Invalid or unsafe filter generated | Validate relation and target field ownership before evaluation |
| ANY field search leaks unreadable data | Information disclosure through global search | Skip fields where schema marks them unreadable |
| Invalid view filter group topology | Runtime crash or silent misfiltering | Detect cycles, unresolved parents, and orphaned filters early |
| Optimistic row rendering differs by one pixel from reference | Shared `record-table-head` no longer supplies the row divider color | Confirm each row, add-new, and aggregate cell has its own `border-bottom`, and header columns have their own separator |

[No sources needed since this section summarizes practical guidance]

## Conclusion
Nudge's optimistic update implementation centers on a clear separation between immediate UI feedback and durable server state. `OptimisticEngine` captures pre-mutation state in an `OptimisticSnapshot`, mutates the record index and query caches synchronously, and allows either committed replacement with canonical server data or exact rollback. The design works with GraphQL-shaped payloads, nested composite fields, relation attachments, and existing query caches.

On the server side, GroupBy view filtering now enforces stricter safety and structural guarantees: view ownership, workspace-scoped `WORKSPACE` visibility, creator-bound `UNLISTED` visibility, relation target validation, supported operand mapping, explicit negation semantics, unreadable field exclusion in any-field search, and safe AND-composition of view filters with user-provided filters.

In the frontend, optimistic-rendered record table rows now receive their own `border-bottom` declaration rather than sharing the divider color through the head selector. Column headers keep their own border and alignment, improving visual alignment between optimistic body rows and the table head.

For production features, extend the exposed patterns with:
- Explicit deletion and batch mutation APIs.
- Mutation versions for conflict resolution.
- Structured undo interfaces driven by snapshots.
- Robust error classification using `ClientError`.
- Careful Leptos signal binding to ensure reactive consistency after server responses.
- Reliable view-scope diagnostics when GroupBy visibility denial blocks queries.
- Visual regression checks around record table dividers and header alignment for optimistic rows.

These additions keep Nudge's promise of instant-feeling interactions while maintaining correctness across network failures, concurrency, partial failures, hardened view access controls, and consistent table rendering.

## Appendices

### File Index Summary

| File | Purpose |
|---|---|
| `README.md` | High-level architecture overview and project context |
| `optimistic.rs` | Optimistic engine, snapshot type, and field/relation helpers |
| `query_cache.rs` | Query cache, record index, normalization, and identity helpers |
| `client.rs` | GraphQL client traits, envelope, and transport error model |
| `live_reference.rs` | End-to-end setup using a live backend |
| `front-app Cargo.toml` | Frontend package declaring Leptos and core dependencies |
| `group_by.rs` | Group-by definition, view filter reconstruction, view filter combination, and execution entry points |
| `visibility.rs` | Integration tests and usage of `merge_group_by_view_filter` against owner and outsider schemas |
| `style.css` | Record table styles for rows, add-new, aggregates, and column headers used by optimistic rendering |

**Section sources**
- [README.md:127-200](file://README.md#L127-L200)
- [optimistic.rs:1-239](file://rust/crates/front-core/src/optimistic.rs#L1-L239)
- [query_cache.rs:1-334](file://rust/crates/front-core/src/query_cache.rs#L1-L334)
- [client.rs:1-200](file://rust/crates/front-core/src/client.rs#L1-L200)
- [live_reference.rs:1-104](file://rust/crates/front-core/tests/live_reference.rs#L1-L104)
- [front-app Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)
- [group_by.rs:141-849](file://rust/crates/server/src/query/runner/group_by.rs#L141-L849)
- [visibility.rs:2535-2650](file://rust/crates/server/src/query/visibility.rs#L2535-L2650)
- [style.css:328-350](file://rust/crates/front-app/assets/style.css#L328-L350)