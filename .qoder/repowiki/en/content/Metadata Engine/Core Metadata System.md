# Core Metadata System

<cite>
**Referenced Files in This Document**   
- [metadata module](file://rust/crates/server/src/metadata/mod.rs)
- [naming conventions and table-name generation](file://rust/crates/server/src/metadata/names.rs)
- [stable index and foreign-key naming](file://rust/crates/server/src/metadata/ids.rs)
- [workspace schema name derivation](file://rust/crates/core/src/ids.rs)
- [flat representation layer entry](file://rust/crates/server/src/metadata/flat.rs)
- [flat object metadata model](file://rust/crates/server/src/metadata/flat/object.rs)
- [flat field metadata model](file://rust/crates/server/src/metadata/flat/field.rs)
- [flat index models](file://rust/crates/server/src/metadata/flat/index.rs)
- [flat map collections](file://rust/crates/server/src/metadata/flat/maps.rs)
- [field type, relation, index, and UI enums](file://rust/crates/server/src/metadata/flat/enums.rs)
- [database row mapping and workspace load functions](file://rust/crates/server/src/metadata/flat/rows.rs)
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)
- [server application state](file://rust/crates/server/src/state.rs)
- [actions and metadata-type enumeration](file://rust/crates/server/src/metadata/actions.rs)
- [object action builder](file://rust/crates/server/src/metadata/builders/object.rs)
- [field action builder](file://rust/crates/server/src/metadata/builders/field.rs)
- [cross-entity metadata validation](file://rust/crates/server/src/metadata/validate.rs)
- [GraphQL metadata API router and dispatcher](file://rust/crates/server/src/metadata/api.rs)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Metadata Architecture Overview](#metadata-architecture-overview)
3. [Core Models](#core-models)
4. [Identification and Naming Strategy](#identification-and-naming-strategy)
5. [Flat Representation and Database Persistence](#flat-representation-and-database-persistence)
6. [Metadata Lifecycle](#metadata-lifecycle)
7. [Runtime Access and Caching](#runtime-access-and-caching)
8. [Validation and Mutation Safety](#validation-and-mutation-safety)
9. [External Access Surface](#external-access-surface)
10. [Performance and Consistency Considerations](#performance-and-consistency-considerations)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Conclusion](#conclusion)

## Introduction

The core metadata system is the server’s schema registry for an application or workspace. It describes objects, fields, indexes, options, and search fields rather than user records themselves. The central design idea is that metadata has several overlapping representations:

- **Stable identity**: each metadata entity has a `universalIdentifier`.
- **Writable definitions**: builders construct actions such as create, update, and delete.
- **Validated optimistic state**: mutation input is checked against existing and proposed metadata.
- **Flat runtime maps**: database rows are loaded into fast lookup structures keyed by stable identifiers.
- **Database persistence**: rows in workspace-specific tables provide durable storage.
- **External access surface**: clients interact through GraphQL-defined operations exposed by the metadata API.

This document focuses on how those pieces fit together, with emphasis on the modules under `rust/crates/server/src/metadata`, related ID helpers in `rust/crates/core/src/ids.rs`, and the runtime state held in the server application.

## Metadata Architecture Overview

At runtime, a workspace owns a collection of metadata entities. The central cache loads those entities from the database once per workspace and serves repeated lookups without re-parsing the database on every request.

```mermaid
graph TB
  Client["Client"] --> GraphQlApi["GraphQL Metadata API<br/>handlers + service"]
  GraphQlApi --> Actions["Actions + Builders<br/>object, field, index..."]
  Actions --> Validation["Cross-entity Validation"]
  Validation --> Optimistic["Optimistic Universal Workspace Maps"]
  Optimistic --> Cache["Workspace Flat Maps Cache"]
  Cache --> Database["PostgreSQL Workspace Tables"]
  Client --> RuntimeLookup["Runtime Metadata Lookup<br/>by universalIdentifier"]
  RuntimeLookup --> Cache
```

**Diagram sources**   
- [GraphQL metadata API router and dispatcher](file://rust/crates/server/src/metadata/api.rs)
- [object action builder](file://rust/crates/server/src/metadata/builders/object.rs)
- [field action builder](file://rust/crates/server/src/metadata/builders/field.rs)
- [cross-entity metadata validation](file://rust/crates/server/src/metadata/validate.rs)
- [flat map collections](file://rust/crates/server/src/metadata/flat/maps.rs)
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)
- [database row mapping and workspace load functions](file://rust/crates/server/src/metadata/flat/rows.rs)

The architecture separates concerns deliberately:

| Layer | Responsibility | Representative files |
|---|---|---|
| API layer | Accepts HTTP/GraphQL metadata requests and dispatches them | [api.rs](file://rust/crates/server/src/metadata/api.rs) |
| Action layer | Encodes mutations as typed create/update/delete actions | [actions.rs](file://rust/crates/server/src/metadata/actions.rs) |
| Builder layer | Validates a single metadata entity against its own invariants and rules | [builders/object.rs](file://rust/crates/server/src/metadata/builders/object.rs), [builders/field.rs](file://rust/crates/server/src/metadata/builders/field.rs) |
| Validation layer | Checks relationships across entities | [validate.rs](file://rust/crates/server/src/metadata/validate.rs) |
| Flat representation | Describes persistent entities and workspace-wide maps | [flat.rs](file://rust/crates/server/src/metadata/flat.rs), [maps.rs](file://rust/crates/server/src/metadata/flat/maps.rs) |
| Storage mapping | Converts SQL rows to flat entities | [rows.rs](file://rust/crates/server/src/metadata/flat/rows.rs) |
| Caching | Holds and invalidates workspace metadata at process level | [cache.rs](file://rust/crates/server/src/metadata/cache.rs) |
| Application state | Shares the cache, database pool, Redis client, authentication, and events | [state.rs](file://rust/crates/server/src/state.rs) |

**Section sources**   
- [metadata module](file://rust/crates/server/src/metadata/mod.rs)
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)
- [server application state](file://rust/crates/server/src/state.rs)

## Core Models

### Metadata Entities

The primary metadata kinds are:

| Entity | Purpose | Primary stable key |
|---|---|---|
| Object metadata | Schema-level container representing an entity class | `universal_identifier` |
| Field metadata | Column-like definition attached to an object | `universal_identifier` |
| Index metadata | Index configuration belonging to an object | `universal_identifier` |
| Field option metadata | Enum-like selection values for select types | `universal_identifier` |
| Search field metadata | Text-oriented search field configuration | `universal_identifier` |

All of these use UUID-based stable identifiers. In Rust data structures they typically expose both an internal database `id` column and a human- or integration-friendly `universal_identifier` string field.

### Flat Object Model

`FlatObjectMetadata` represents a complete object definition. Important fields include:

| Group | Meaning |
|---|---|
| Identity and scope | `id`, `universal_identifier`, `application_id`, `workspace_id`, `application_universal_identifier` |
| Labels and names | `name_singular`, `name_plural`, `label_singular`, `label_plural` |
| Behavior flags | `is_remote`, `is_active`, `is_system`, `is_searchable`, `is_audit_logged`, `is_ui_editable`, `is_ui_creatable`, `is_label_synced_with_name` |
| UI behavior | `open_record_in`, `disabled_object_permission_actions`, `target_table_name`, `shortcut` |
| Identifying fields | Reference to label and image identifier fields |
| Associations | Lists of related identifiers for fields, indices, permissions, views, layouts, navigation, and commands |

It serializes fields using camel-case JSON representation for external payloads while keeping separate snake_case database-backed mappings where required.

**Section sources**   
- [flat object metadata model](file://rust/crates/server/src/metadata/flat/object.rs)

### Flat Field Model

`FlatFieldMetadata` describes a field attached to an object. It contains:

| Category | Examples |
|---|---|
| Identity and ownership | Internal id, universal identifier, application/workspace ids, parent object ids |
| Type and display | `type`, `name`, `label`, `description`, `icon` |
| Storage and uniqueness | `is_nullable`, `is_unique`, `is_searchable`, `default_value`, `options`, `settings` |
| Relations | Target field, target object, morph discriminator |
| Ownership annotations | Whether it is system-owned, system side effect, UI-editable, audit-logged |
| Association lists | IDs and universal identifiers for views, filters, permissions, kanban/aggregation views, calendar views, and related predicates |

The field layer also uses the shared `FieldMetadataType` enum rather than raw strings.

**Section sources**   
- [flat field metadata model](file://rust/crates/server/src/metadata/flat/field.rs)

### Flat Index Model

Index metadata comes in two forms:

- `FlatIndexMetadata`: includes relational ids and timestamp columns.
- `UniversalFlatIndexMetadata`: drops database-scoped ids and keeps stable identifier references suitable for cross-workspace or presentation contexts.
- `FlatIndexFieldMetadata`: represents a column participating in an index, including order and optional sub-field reference.

Indexes also track whether they are unique, their PostgreSQL index type, an optional where clause, and whether they are generated by system-side effects.

**Section sources**   
- [flat index models](file://rust/crates/server/src/metadata/flat/index.rs)

### Field Types

`FieldMetadataType` is the canonical set of metadata field types. It supports scalar types, complex value shapes, relations, enumerations, and PostgreSQL text-search vector support. Notable groupings include:

- Scalars: `Text`, `Number`, `Numeric`, `Boolean`, `Date`, `DateTime`, `UUID`, `RawJson`.
- Complex values: `FullName`, `Emails`, `Phones`, `Address`, `Links`, `Files`, `Actor`, `Currency`, `RichText`.
- Relations: `Relation`, `MorphRelation`.
- Enumerations: `Select`, `MultiSelect`, `Rating`.
- Search-related: `TsVector`.

Other enums include:

- `ObjectOpenRecordIn`: how to open records in the UI.
- `IndexType`: PostgreSQL index backend, currently B-tree or GIN.
- Relation direction concepts used throughout relation handling.

**Section sources**   
- [field type, relation, index, and UI enums](file://rust/crates/server/src/metadata/flat/enums.rs)

## Identification and Naming Strategy

### Stable Identifiers

Every metadata entity is expected to have a stable `universal_identifier`. This is the preferred key for cross-component and cross-layer lookup. The code treats this as the durable contract between layers, while internal UUIDs may represent database rows.

The system validates uniqueness across entity types when creating new metadata so that one kind does not accidentally reuse another kind’s stable identifier.

**Section sources**   
- [cross-entity metadata validation](file://rust/crates/server/src/metadata/validate.rs)

### Schema and Workspace Scoping

Workspace scoping is derived from the workspace UUID using a deterministic base-36 conversion:

1. Convert a UUID to a hexadecimal string.
2. Parse the hex value as a 128-bit integer.
3. Encode that integer as base-36 digits.
4. Prefix the result with `workspace_` to obtain the PostgreSQL schema name.

This guarantees stable schema names tied to the workspace UUID without embedding long random or mutable values directly into database infrastructure names.

```mermaid
flowchart TD
  Start["Input: Workspace UUID"] --> Hex["Convert UUID to hexadecimal"]
  Hex --> UInt["Interpret as u128"]
  UInt --> Base36["Encode to base-36 digits"]
  Base36 --> Schema["Prefix with workspace prefix"]
  Schema --> Output["PostgreSQL workspace schema name"]
```

**Diagram sources**   
- [workspace schema name derivation](file://rust/crates/core/src/ids.rs)

**Section sources**   
- [workspace schema name derivation](file://rust/crates/core/src/ids.rs)

### Object Table Naming

Object metadata determines the target database table based on the object name and the application context. Standard objects (identified by the standard application universal identifier) use different table conventions than custom application objects.

| Context | Table rule |
|---|---|
| Custom object | The table name is prefixed with `_` to distinguish custom tables. |
| Standard object | Uses the original singular object name as the table. |

This is implemented by checking the object’s application universal identifier against the constant reserved for the standard application.

**Section sources**   
- [naming conventions and table-name generation](file://rust/crates/server/src/metadata/names.rs)

### Index and Foreign-Key Names

Deterministic names are required because migrations must be reproducible and avoid conflicts.

- Index names combine table name, ordered column names, uniqueness flag, and optional where-clause hash.
- Unique index names use a separate prefix.
- Foreign-key names are derived from table and column hashes.
- Index-name construction intentionally ignores random or non-deterministic inputs so that identical metadata definitions produce identical index names.

```mermaid
flowchart TD
  Input["Table name, column list, uniqueness, optional where clause"] --> HashSha256["SHA-256 digest"]
  HashSha256 --> Truncate["Take fixed-length prefix"]
  Truncate --> Prefix{"Is unique?"}
  Prefix -->|Yes| UniqueName["Unique index prefix + digest"]
  Prefix -->|No| NormalName["Normal index prefix + digest"]
```

**Diagram sources**   
- [stable index and foreign-key naming](file://rust/crates/server/src/metadata/ids.rs)

**Section sources**   
- [stable index and foreign-key naming](file://rust/crates/server/src/metadata/ids.rs)

## Flat Representation and Database Persistence

### Two Main Shape Families

The flat layer defines two shape families for many entities:

| Shape family | Use case | Example fields dropped |
|---|---|---|
| Database-backed flat model | Represents persisted rows; includes internal database ids | — |
| Universal flat model | Used for cross-boundary transfer, presentation, or cross-application metadata | Database-local ids and application/workspace ids |

For example, `UniversalFlatObjectMetadata` removes unstable workspace-only identifiers while preserving `universalIdentifier`.

**Section sources**   
- [flat object metadata model](file://rust/crates/server/src/metadata/flat/object.rs)
- [flat field metadata model](file://rust/crates/server/src/metadata/flat/field.rs)
- [flat index models](file://rust/crates/server/src/metadata/flat/index.rs)

### Map Collections

The runtime state is organized as workspace-wide maps:

- `FlatWorkspaceMaps` contains per-entity-type maps holding full database-backed models.
- `UniversalWorkspaceMaps` contains per-entity-type maps holding universal models.
- Each map type provides lookup by universal identifier, deletion by universal identifier, iteration, and insertion.
- `FromToAllMaps` supports transformation or comparison scenarios by pairing “from” and “to” maps during updates.

```mermaid
classDiagram
    class FlatEntityMaps {
        +by_universal_identifier: "HashMap"
        +universal_identifier_by_id: "HashMap"
        +universal_identifiers_by_application_id: "HashMap"
        +find_by_universal_identifier(universalIdentifier) Option
        +find_by_id(id) Option
        +add(id, entity, universalIdentifier, applicationId) void
        +delete_by_universal_identifier(universalIdentifier) Option
        +entities() Vec
        +universal_identifiers() Vec
    }

    class UniversalFlatEntityMaps {
        +by_universal_identifier: "HashMap"
        +find_by_universal_identifier(universalIdentifier) Option
        +add(universalIdentifier, entity) void
        +delete_by_universal_identifier(universalIdentifier) Option
        +entities() Vec
        +universal_identifiers() Vec
    }

    class FlatWorkspaceMaps {
        +object_metadata_maps: "FlatEntityMaps<Object>"
        +field_metadata_maps: "FlatEntityMaps<Field>"
        +index_metadata_maps: "FlatEntityMaps<Index>"
        +field_metadata_option_maps: "FlatEntityMaps<Option>"
        +search_field_metadata_maps: "FlatEntityMaps<SearchField>"
    }

    class UniversalWorkspaceMaps {
        +object_metadata_maps: "UniversalFlatEntityMaps<Object>"
        +field_metadata_maps: "UniversalFlatEntityMaps<Field>"
        +index_metadata_maps: "UniversalFlatEntityMaps<Index>"
        +field_metadata_option_maps: "UniversalFlatEntityMaps<Option>"
        +search_field_metadata_maps: "UniversalFlatEntityMaps<SearchField>"
    }

    UniversalWorkspaceMaps --> UniversalFlatEntityMaps : "uses"
    FlatWorkspaceMaps --> FlatEntityMaps : "uses"
    FlatEntityMaps --> UniversalFlatEntityMaps : "shares indexing pattern"
```

**Diagram sources**   
- [flat map collections](file://rust/crates/server/src/metadata/flat/maps.rs)

**Section sources**   
- [flat map collections](file://rust/crates/server/src/metadata/flat/maps.rs)

### Database Rows

Row structs like `ObjectMetadataRow`, `FieldMetadataRow`, `IndexMetadataRow`, `IndexFieldMetadataRow`, and `FieldMetadataOptionRow` are used by sqlx to read from the actual database schema. They map column names to snake_case fields using explicit rename attributes, then feed downstream logic that produces flat representations.

Important properties visible in the row layer include:

- All metadata rows carry UUID identifiers.
- Objects store `targetTableName`, enabling direct database queries against the correct schema/table.
- Fields store their `type`, default value, options, settings, overrides, and relation pointers.
- Index rows track PostgreSQL-style index configuration such as the type and where clause.

**Section sources**   
- [database row mapping and workspace load functions](file://rust/crates/server/src/metadata/flat/rows.rs)

## Metadata Lifecycle

### Definition

Metadata begins as a writable definition. For example, defining an object involves supplying a singular/plural name, labels, visibility/editability flags, UI behavior, permission controls, and optional overrides. Defining a field involves supplying a type, name, label, options, defaults, searchability, relation targets, and ownership characteristics.

The builder layer turns definitions into validated actions rather than mutating runtime state directly.

### Validation

Two validation stages protect correctness:

1. **Builder-level validation**: ensures the definition is internally consistent. For example, field creation checks parent object existence, prevents duplicate field identifiers, enforces constraints for enum fields, and validates naming rules.
2. **Cross-entity validation**: ensures proposed changes do not break relationships between entities. This includes global uniqueness checks for universal identifiers and relationship constraints across optimistic and remaining maps.

```mermaid
flowchart TD
  Start(["Receive Definition"]) --> Build["Create Universal Flat Entity"]
  Build --> BuilderCheck["Entity-Specific Builder Validation"]
  BuilderCheck --> BuilderOk{"Builder Valid?"}
  BuilderOk -->|No| ReportError["Return Validation Errors"]
  BuilderOk -->|Yes| CrossCheck["Cross-Entity Validation"]
  CrossCheck --> CrossOk{"Cross-Entity Valid?"}
  CrossOk -->|No| AggregateErrors["Aggregate Failure Report"]
  CrossOk -->|Yes| Actions["Produce Create/Update/Delete Actions"]
  Actions --> Persist["Apply Changes to Database"]
  Persist --> CacheUpdate["Recompute Flat Maps"]
```

**Diagram sources**   
- [object action builder](file://rust/crates/server/src/metadata/builders/object.rs)
- [field action builder](file://rust/crates/server/src/metadata/builders/field.rs)
- [cross-entity metadata validation](file://rust/crates/server/src/metadata/validate.rs)
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)

### Persistence

After validation, the system emits actions such as create, update, or delete. These actions are later applied to the database. When metadata in a workspace changes, the cache recomputes the flat maps so that subsequent requests see the updated schema definition.

### Runtime Access

When metadata is needed:

1. Check the process-local cache.
2. If absent, load the workspace flat maps from the database using `load_workspace_flat_maps`.
3. Store the fresh copy in `WorkspaceFlatMapsCache`.
4. Return the appropriate map by universal identifier.

```mermaid
sequenceDiagram
  participant Caller as "Caller"
  participant Cache as "WorkspaceFlatMapsCache"
  participant Loader as "Flat Rows Loader"
  participant DB as "PostgreSQL"
  participant State as "AppState"

  Caller->>Cache: "get_or_recompute(workspace_id)"
  alt "Cache hit"
    Cache-->>Caller: "existing maps"
  else "Cache miss"
    Cache->>Loader: "load_workspace_flat_maps(pool, workspace_id)"
    Loader->>DB: "Read metadata rows"
    DB-->>Loader: "Rows"
    Loader-->>Cache: "Flat workspace maps"
    Cache->>State: "share state indirectly via AppState"
    Cache-->>Caller: "new maps"
  end
```

**Diagram sources**   
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)
- [database row mapping and workspace load functions](file://rust/crates/server/src/metadata/flat/rows.rs)

**Section sources**   
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)
- [cross-entity metadata validation](file://rust/crates/server/src/metadata/validate.rs)
- [server application state](file://rust/crates/server/src/state.rs)

## Runtime Access and Caching

### Process-Local Metadata Cache

`WorkspaceFlatMapsCache` holds a thread-safe map of workspace identifier to `FlatWorkspaceMaps`. It exposes:

| Operation | Behavior |
|---|---|
| `get_or_recompute` | Returns cached maps if present; otherwise loads from the database, caches, and returns them. |
| `peek` | Reads from the map without replacing it. |
| `store` | Inserts or replaces maps for a workspace. |
| `invalidate` | Removes one workspace’s maps. |
| `invalidate_all` | Clears all cached maps. |

This cache avoids expensive database reads on hot paths such as repeated metadata lookups.

**Section sources**   
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)

### Sharing Through Application State

`AppState` is cloned across task boundaries and holds:

- Configuration
- PostgreSQL connection pool
- Redis client
- Signing key manager
- JWT service
- Metadata cache
- Permission cache
- Event stream registry

The metadata cache is initialized as part of normal app setup and stored behind an `Arc`.

**Section sources**   
- [server application state](file://rust/crates/server/src/state.rs)

### Loading and Accessing Metadata at Runtime

A typical access flow for a caller is:

1. Obtain the application state.
2. Request flat workspace maps for a specific workspace.
3. Look up an object by `universalIdentifier`.
4. From the object, look up its field or index references.
5. Perform query-building, validation, serialization, or UI rendering based on the returned metadata.

An example textual sequence:

- A client requests metadata for an object.
- The GraphQL API parses the request and selects the operation.
- The metadata service resolves the requested object.
- The resolver retrieves `FlatWorkspaceMaps` from the process-local cache.
- The maps return the object by universal identifier.
- The response is serialized back to the client.

**Section sources**   
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)
- [GraphQL metadata API router and dispatcher](file://rust/crates/server/src/metadata/api.rs)

## Validation and Mutation Safety

### Built-In Constraints

The object builder rejects:

- Duplicate object universal identifiers.
- Remote objects outside supported creation paths.
- Invalid object names or labels.
- Invalid disabled permission actions.
- Attempts to mutate or delete system objects in non-system builds.
- Attempts to delete standard application objects when the caller is not the standard application.

The field builder rejects:

- Creation when the parent object is missing.
- Duplicate field identifiers within an object.
- Mutations on remote objects.
- Invalid field names.
- Non-synced name-label pairs when label syncing is enabled.
- Enum fields without options.
- Platform-managed searchable-field configurations.
- Deletion of system-side-effect field relationships without allowing necessary removal order.

### Global Universally Identifier Uniqueness

Cross-entity validation collects owned entities and tracks their applications, ensuring a new universal identifier is not reused by another entity kind.

```mermaid
flowchart TD
  Start(["Proposed Create Actions"]) --> Collect["Collect existing universal identifiers"]
  Collect --> CheckConflicts{"Does proposed ID exist elsewhere?"}
  CheckConflicts -->|Yes| Fail["Report ENTITY_ALREADY_EXISTS"]
  CheckConflicts -->|No| Continue["Allow create"]
```

**Diagram sources**   
- [cross-entity metadata validation](file://rust/crates/server/src/metadata/validate.rs)
- [action and metadata enumeration](file://rust/crates/server/src/metadata/actions.rs)

**Section sources**   
- [object action builder](file://rust/crates/server/src/metadata/builders/object.rs)
- [field action builder](file://rust/crates/server/src/metadata/builders/field.rs)
- [cross-entity metadata validation](file://rust/crates/server/src/metadata/validate.rs)

## External Access Surface

The metadata subsystem exposes a GraphQL API. The router attaches routes under the metadata path and handles both GET and POST requests. Requests go through:

1. Parsing the GraphQL body.
2. Selecting the operation.
3. Checking whether the selected root field is allowed for metadata queries.
4. Dispatching public or authenticated handlers.
5. Returning normalized GraphQL responses.

The API also maps lower-level authentication errors into GraphQL error shapes so callers can interpret authentication or authorization failures uniformly.

```mermaid
sequenceDiagram
  participant Client as "GraphQL Client"
  participant Router as "Metadata Router"
  participant Parser as "GraphQL Request Parser"
  participant Dispatcher as "Handler Dispatcher"
  participant Service as "Metadata Service"

  Client->>Router: "POST /graphql"
  Router->>Parser: "Parse query and variables"
  Parser-->>Router: "Execution request"
  Router->>Dispatcher: "Dispatch selected operation"
  Dispatcher->>Service: "Resolve metadata operation"
  Service-->>Dispatcher: "Result"
  Dispatcher-->>Client: "GraphQL response"
```

**Diagram sources**   
- [GraphQL metadata API router and dispatcher](file://rust/crates/server/src/metadata/api.rs)

**Section sources**   
- [GraphQL metadata API router and dispatcher](file://rust/crates/server/src/metadata/api.rs)

## Performance and Consistency Considerations

### Cache Strategy

The cache reduces database round trips for repeated metadata lookups within the same process. It is keyed by workspace id and holds fully built maps. This favors fast lookups over stale reads because invalidation is tied to metadata mutations and event-driven cleanup.

### Map Complexity

Map operations are generally constant time per lookup or deletion when using hashmap-backed structures:

- Find by universal identifier: expected O(1).
- Delete by universal identifier: expected O(1).
- Iteration over entities: O(n).
- Insertion: expected O(1).
- Full workspace reload: O(total number of loaded rows).

### Deterministic Migration Names

Because index and foreign-key names are deterministically derived from table, column, uniqueness, and optional where clauses, migration runs are safe against accidental duplicate names. This matters especially for custom versus standard objects whose target tables differ.

### Stability of Identifiers

Using `universalIdentifier` as the primary integration key stabilizes API and internal contracts. Changing this would require migration or backward-compatibility handling; therefore, business logic should prefer it over transient database ids when referring to metadata across modules or services.

[No sources needed since this section aggregates previously cited performance observations]

## Troubleshooting Guide

### Common Metadata Issues

| Symptom | Likely Area | What to Inspect |
|---|---|---|
| Duplicate index names after changing metadata | Index naming or column order change | Verify that all indexed columns are included in the deterministic hash. |
| ForeignKey mismatch | Foreign-key naming or referenced schema | Compare table and column names used in the database DDL and the hashed naming function. |
| Workspace metadata not updating | Cache invalidation | Check whether the relevant workspace maps were invalidated after the mutation. |
| Query cannot find object | Wrong universe key | Confirm you are looking up by `universalIdentifier`, not an old internal id. |
| Field enum has no options | Field builder validation | Ensure the field’s options list is populated for select, multi-select, or rating types. |
| Cannot delete or modify object | Owner or system protection | Determine whether the object belongs to the standard application or is marked as system. |
| Database column or type mismatch | Row mapping | Check the `sqlx` rename attributes and corresponding flat model fields. |

### Debugging Workflow

1. Identify the metadata kind and its universal identifier.
2. Check whether the object exists in `UniversalWorkspaceMaps` or `FlatWorkspaceMaps`.
3. If missing, determine whether the cache was invalidated after the last mutation.
4. If present but wrong, inspect which build/validation path produced the current map snapshot.
5. For database-level issues, compare the target table name produced by the naming logic with the actual PostgreSQL schema and table.

**Section sources**   
- [stable index and foreign-key naming](file://rust/crates/server/src/metadata/ids.rs)
- [naming conventions and table-name generation](file://rust/crates/server/src/metadata/names.rs)
- [cache for flat workspace maps](file://rust/crates/server/src/metadata/cache.rs)

## Conclusion

The core metadata system is built around three strong principles:

1. **Stable identity**: `universalIdentifier` is the durable contract for metadata lookup and relationships.
2. **Layered integrity**: builders and cross-entity validators prevent inconsistent metadata before it reaches persistence.
3. **Predictable runtime representation**: flat maps give consumers efficient access to metadata after it is loaded from the database.

Objects, fields, indexes, options, and search fields all share this structure. Their database representations are isolated in the rows and maps layers, while the cache, actions, builders, and API layer coordinate lifecycle and access. This separation allows the system to remain flexible enough for customization while keeping the database schema stable and predictable.