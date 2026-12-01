# Repository Abstraction Layer

<cite>
**Referenced Files in This Document**   
- [repository/mod.rs](file://rust/crates/server/src/query/repository/mod.rs)
- [repository/sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
- [repository/table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [runner/create.rs](file://rust/crates/server/src/query/runner/create.rs)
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
The repository abstraction layer provides a consistent interface for constructing and executing database mutations over PostgreSQL tables. It separates workspace schema knowledge from SQL generation, parameter binding, and row-level execution. The main responsibilities are:

- Representing a cached table shape containing columns, relations, and virtual composite fields.
- Building INSERT, UPDATE, DELETE, SOFT_DELETE, and RESTORE statements with proper quoting and parameter binding.
- Expanding compound record data into columnar input rows.
- Injecting type casts based on column metadata.
- Enforcing workspace integrity checks such as unknown objects/columns, unsupported soft-delete behavior, and update batch limits.
- Returning compiled statement artifacts for the query runner to execute safely under transactions.

This documentation is aimed at developers extending mutation logic, debugging repository-level errors, or integrating new operations into the broader query pipeline.

## Project Structure
The relevant code lives in the server-side query layer under the repository module:

```mermaid
graph TB
  subgraph "Repository Layer"
    RM["repository/mod.rs<br/>Public exports, RepositoryError"]
    RS["repository/sql.rs<br/>MutationStatement, insert/update/delete builders"]
    RT["repository/table_shape.rs<br/>TableShape, ColumnShape, RelationShape cache"]
  end

  subgraph "Query Runner"
    RC["runner/create.rs<br/>InsertExecution usage"]
  end

  RM --> RS
  RM --> RT
  RC --> RS
  RS --> RT
```

**Diagram sources**
- [repository/mod.rs:1-97](file://rust/crates/server/src/query/repository/mod.rs#L1-L97)
- [repository/sql.rs:1-100](file://rust/crates/server/src/query/repository/sql.rs#L1-L100)
- [repository/table_shape.rs:1-100](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L100)
- [runner/create.rs:1-20](file://rust/crates/server/src/query/runner/create.rs#L1-L20)

The module re-exports its public API, keeping callers away from internal helpers while preserving explicit error propagation through `RepositoryError`.

**Section sources**
- [repository/mod.rs:1-97](file://rust/crates/server/src/query/repository/mod.rs#L1-L97)
- [repository/sql.rs:1-100](file://rust/crates/server/src/query/repository/sql.rs#L1-L100)
- [repository/table_shape.rs:1-120](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L120)
- [runner/create.rs:1-15](file://rust/crates/server/src/query/runner/create.rs#L1-L15)

## Core Components
This section describes the primary types used by the repository layer.

### Error Hierarchy
`RepositoryError` is the single repository-facing error type. It carries a stable static code string and a human-readable message. Public constructors include:

| Constructor | Code | Meaning |
|---|---:|---|
| `unknown_object(name_singular)` | `UNKNOWN_OBJECT` | An object name is not available in the current workspace shape. |
| `unknown_column(column_name, table)` | `UNKNOWN_COLUMN` | A column name cannot be resolved in the given table shape. |
| `unsupported_operation(message)` | `UNSUPPORTED_OPERATION` | A requested operation is invalid against the current schema. |
| `invalid_query(message)` | `INVALID_QUERY` | Generated SQL, quoting, or parameter handling failed. |
| `too_many_records_to_update()` | `TOO_MANY_RECORDS_TO_UPDATE` | More than `QUERY_MAX_RECORDS` records were targeted by an update operation. |

Errors implement `Display`, producing `code: message`, and also implement Rust’s `std::error::Error`, allowing them to integrate with standard error handling.

**Section sources**
- [repository/mod.rs:25-97](file://rust/crates/server/src/query/repository/mod.rs#L25-L97)

### Mutation Types and Clauses
The SQL builder uses three core kinds of control information:

| Type | Purpose |
|---|---|
| `MutationKind` | Identifies whether a mutation is Update, Delete, SoftDelete, or Restore. |
| `Conjunction` | Represents AND/OR grouping between where clause fragments. |
| `MutationWhereClause` | Holds a conjunction and one raw SQL fragment that must be combined safely. |

These types allow callers to describe complex filters while retaining direct control over SQL fragments. That flexibility comes with responsibility: repository-layer helpers do not automatically sanitize arbitrary user-supplied SQL fragments inside `where_clauses`. Validation and sanitization belong at higher layers before calling repository methods.

**Section sources**
- [repository/sql.rs:27-82](file://rust/crates/server/src/query/repository/sql.rs#L27-L82)

### Insert Data Model
INSERT construction goes through intermediate structures:

| Type | Responsibility |
|---|---|
| `InsertRowValue` | Represents either a named parameter or a DEFAULT placeholder. |
| `InsertRows` | Stores canonical column names, row values, parameters, and the inserted columns list. |
| `InsertExecution` | Finalizes INSERT SQL, returned columns, and which parameters need casting. |

```mermaid
classDiagram
    class InsertRowValue {
        +Parameter("string")
        +Default()
    }

    class InsertRows {
        +column_names : Vec<String>
        +rows : Vec<Vec<InsertRowValue>>
        +parameters : Map<String, Value>
        +inserted_columns : Vec<String>
    }

    class InsertExecution {
        +sql : String
        +columns : Vec<String>
    }

    InsertRows --> InsertRowValue : "uses"
    InsertExecution --> InsertRows : "consumes"
```

**Diagram sources**
- [repository/sql.rs:87-113](file://rust/crates/server/src/query/repository/sql.rs#L87-L113)
- [repository/sql.rs:396-412](file://rust/crates/server/src/query/repository/sql.rs#L396-L412)

### Mutable Operation State
A mutation request is represented as `MutationStatementState`, which centralizes everything needed to generate UPDATE or soft-mutation SQL:

| Field | Meaning |
|---|---|
| `alias` | Table alias used in generated SQL. |
| `shape` | Workspace-derived schema information for the target table. |
| `kind` | Mutation kind: update, delete, soft-delete, or restore. |
| `set_columns` | Columns and their serialized values for UPDATE. |
| `where_clauses` | User-provided filter fragments grouped by conjunction. |
| `where_parameters` | Serialized parameter values associated with those filters. |
| `row_access_conditions` | Additional safety conditions applied by the query system. |
| `include_deleted` | Controls whether deleted rows may participate. |
| `returning_columns` | Columns selected by RETURNING. |

The state is then converted by `build_mutation_statement` into a `MutationStatement`, which holds final SQL and a prepared parameter map.

**Section sources**
- [repository/sql.rs:417-560](file://rust/crates/server/src/query/repository/sql.rs#L417-L560)
- [repository/sql.rs:563-652](file://rust/crates/server/src/query/repository/sql.rs#L563-L652)

### Table Shape System
The table shape system caches workspace schema information in `TableShape`. Each shape contains:

| Attribute | Description |
|---|---|
| `object_metadata_id` | Identifier for the workspace object. |
| `name_singular` | Logical model name. |
| `schema_name` | Postgres schema name. |
| `table_name` | Postgres table name. |
| `columns` | Canonical ordered column list. |
| `column_names` | Column names in durable order. |
| `column_shape_by_column_name` | Fast lookup from column name to metadata. |
| `relation_shape_by_field_name` | Foreign-key-like relation metadata indexed by field. |
| `has_deleted_at_column` | Whether the table supports soft deletes. |

`ColumnShape` extends this with per-column type, composite parent relationship, array support, and default behavior. `RelationShape` captures field-level relation metadata including join column naming when required.

```mermaid
classDiagram
    class ColumnShape {
        +column_name : String
        +field_metadata_id : Uuid
        +field_name : String
        +field_metadata_type
        +composite_parent_field_name : Option<String>
        +is_array : bool
        +empty_string_default : bool
    }

    class RelationShape {
        +field_name : String
        +field_metadata_id : Uuid
        +relation_type
        +target_object_metadata_id : Option<Uuid>
        +target_field_metadata_id : Option<Uuid>
        +join_column_name : Option<String>
    }

    class TableShape {
        +object_metadata_id : Uuid
        +name_singular : String
        +schema_name : String
        +table_name : String
        +columns : Vec<ColumnShape>
        +column_names : Vec<String>
        +column_shape_by_column_name : HashMap<String, ColumnShape>
        +relation_shape_by_field_name : HashMap<String, RelationShape>
        +has_deleted_at_column : bool
        +column(column_name) : ColumnShape
        +relation(field_name) : RelationShape
    }

    TableShape --> ColumnShape : "contains"
    TableShape --> RelationShape : "contains"
```

**Diagram sources**
- [repository/table_shape.rs:14-83](file://rust/crates/server/src/query/repository/table_shape.rs#L14-L83)

The builder `build_workspace_table_shape` converts flat workspace metadata into this structure, expanding composite fields into physical columns and registering relation join columns where appropriate.

**Section sources**
- [repository/table_shape.rs:14-110](file://rust/crates/server/src/query/repository/table_shape.rs#L14-L110)

## Architecture Overview
The repository layer sits above the query execution pipeline. Callers provide shape-aware mutation requests; the layer produces parameterized SQL and prepares it for execution.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant CreateRunner as "Create Runner"
    participant SqlBuilder as "SQL Builder"
    participant ShapeCache as "TableShape Cache"
    participant Executor as "Query Executor"

    Caller->>CreateRunner: "Insert(records)"
    CreateRunner->>SqlBuilder: "build_insert_rows(shape, records)"
    SqlBuilder-->>CreateRunner: "InsertRows"
    CreateRunner->>SqlBuilder: "build_insert_execution(rows, return_columns, on_conflict)"
    SqlBuilder->>ShapeCache: "Look up column cast information"
    ShapeCache-->>SqlBuilder: "Type and metadata hints"
    SqlBuilder-->>CreateRunner: "InsertExecution"
    CreateRunner->>Executor: "Compile and execute InsertExecution"
    Executor-->>CreateRunner: "Inserted rows"
    CreateRunner-->>Caller: "Create result"
```

**Diagram sources**
- [runner/create.rs:285-295](file://rust/crates/server/src/query/runner/create.rs#L285-L295)
- [repository/sql.rs:396-412](file://rust/crates/server/src/query/repository/sql.rs#L396-L412)
- [repository/sql.rs:417-478](file://rust/crates/server/src/query/repository/sql.rs#L417-L478)

Key architectural properties:

- Parameter binding is explicit. Values are stored separately from SQL strings to prevent injection during value rendering.
- Quoting happens through `quote_identifier`, delegating to identifier escaping utilities.
- Cast suffixes are attached to specific parameter tokens rather than rewriting entire literals.
- Composite parent fields are expanded into concrete columns during insert preprocessing.
- Soft delete and restore depend on `deletedAt` being present.

**Section sources**
- [runner/create.rs:285-295](file://rust/crates/server/src/query/runner/create.rs#L285-L295)
- [repository/sql.rs:396-560](file://rust/crates/server/src/query/repository/sql.rs#L396-L560)

## Detailed Component Analysis

### MutationStatement Builder
`build_mutation_statement` is the central factory for UPDATE, DELETE, SOFT_DELETE, and RESTORE statements. Its process can be summarized as follows:

```mermaid
flowchart TD
    Start(["Start build_mutation_statement"]) --> QuoteAlias["Quote table alias and aliased table"]
    QuoteAlias --> BuildSet["Build set clauses"]
    BuildSet --> SetEmpty{"Update without set columns?"}
    SetEmpty -->|Yes| InvalidQuery["Return invalid_query error"]
    SetEmpty -->|No| RenderFilter["Render user where expression"]
    RenderFilter --> DeletedFilter{"Soft delete and not include deleted?"}
    DeletedFilter -->|Yes| AddLivePredicate["Add deleted_at IS NULL predicate"]
    DeletedFilter -->|No| ComposeWhere["Use existing filter"]
    AddLivePredicate --> ComposeWhere
    ComposeWhere --> AppendReturning["Append RETURNING columns"]
    AppendReturning --> ChooseStatement{"Delete or Update-style?"}
    ChooseStatement -->|Delete| EmitDelete["Emit DELETE FROM ..."]
    ChooseStatement -->|Update| EmitUpdate["Emit UPDATE ... SET ..."]
    EmitDelete --> Done(["Return MutationStatement"])
    EmitUpdate --> Done
```

**Diagram sources**
- [repository/sql.rs:657-752](file://rust/crates/server/src/query/repository/sql.rs#L657-L752)

Important behaviors:

- Updates require at least one set column; otherwise the builder returns `invalid_query`.
- DELETE has no set clause.
- SOFT_DELETE sets `deletedAt` to the current timestamp.
- RESTORE clears `deletedAt`.
- Both soft-delete and restore first assert that the target table has a `deletedAt` column; otherwise they return `unsupported_operation`.
- When soft-delete excludes already-deleted rows, the builder adds `deleted_at IS NULL` unless `include_deleted` is true.
- Returned columns are aliased using `build_column_result_alias`, with hashing applied for long aliases to respect PostgreSQL’s length limit.

**Section sources**
- [repository/sql.rs:563-752](file://rust/crates/server/src/query/repository/sql.rs#L563-L752)

### Update, Delete, Soft-Delete, and Restore APIs
Each convenience function constructs `MutationStatementState` and delegates to `build_mutation_statement`:

| Function | Input Summary | Primary Effect |
|---|---|---|
| `build_update_statement` | Shape, alias, column data, where clauses, where parameters, returning columns | Builds UPDATE with expanded column set. |
| `build_soft_delete_statement` | Shape, alias, where clauses, where parameters, returning columns | Sets `deletedAt = CURRENT_TIMESTAMP`. |
| `build_restore_statement` | Shape, alias, where clauses, where parameters, returning columns | Clears `deletedAt`. |
| `build_delete_statement` | Shape, alias, where clauses, where parameters, returning columns | Removes matching rows. |

For UPDATE, column expansion calls `expand_record_columns`; if any column name is unknown, the builder wraps it as `unknown_column` from the underlying shape.

**Section sources**
- [repository/sql.rs:753-917](file://rust/crates/server/src/query/repository/sql.rs#L753-L917)

### INSERT Construction and Multi-Row Optimization
The INSERT flow builds canonical column ordering across all input rows:

1. Expand each record through `expand_record_columns`.
2. Collect deduplicated canonical column names.
3. For every row, emit either:
   - A named insert parameter for explicit values.
   - A DEFAULT placeholder for missing columns.
4. Serialize JSONB and file-like values so database consumers receive the expected representation.
5. Generate a multi-row VALUES expression with placeholders.
6. Attach optional `ON CONFLICT DO NOTHING`.
7. Optionally add RETURNING selected columns.

This design naturally optimizes repeated inserts by combining multiple records into one statement with shared named parameters.

```mermaid
flowchart TD
    Enter(["build_insert_rows"]) --> LoopRecords["Iterate input records"]
    LoopRecords --> ExpandRecord["Expand columns"]
    ExpandRecord --> CollectColumns["Collect canonical column names"]
    CollectColumns --> LoopRows["Build rows with parameters or DEFAULT"]
    LoopRows --> ParamNaming["Name parameters with insert prefix"]
    ParamNaming --> SerializeValues["Serialize special column values"]
    SerializeValues --> ResultRows["Return InsertRows"]
```

**Diagram sources**
- [repository/sql.rs:115-235](file://rust/crates/server/src/query/repository/sql.rs#L115-L235)

### Row Expansion and Composite Parent Fields
`expand_record_columns` maps higher-level record fields to physical columns:

- Known direct columns are passed through unchanged.
- Composite parent fields such as emails, links, phones, or other composite-typed objects expand into separate column names calculated from the parent field plus the property suffix.
- Missing composite values are allowed only when null.
- Any unrecognized key is rejected as an unknown column.

```mermaid
flowchart TD
    Start(["expand_record_columns(data)"]) --> CheckKnown{"Column known?"}
    CheckKnown -->|Yes| KeepField["Keep original column and value"]
    CheckKnown -->|No| CheckComposite{"Is composite parent field?"}
    CheckComposite -->|Yes| ValidateObject{"Value is non-null object?"}
    ValidateObject -->|No| SkipNull{"Skip null or reject non-object"}
    SkipNull --> CheckOtherChildren["Scan child columns belonging to parent"]
    CheckOtherChildren --> ExtractSubfields["Map decapitalized property to physical column"]
    CheckComposite -->|No| UnknownColumn["Return unknown_column error"]
    KeepField --> End(["Return expanded columns"])
    ExtractSubfields --> End
```

**Diagram sources**
- [repository/sql.rs:120-170](file://rust/crates/server/src/query/repository/sql.rs#L120-L170)
- [repository/table_shape.rs:53-83](file://rust/crates/server/src/query/repository/table_shape.rs#L53-L83)

**Section sources**
- [repository/sql.rs:120-235](file://rust/crates/server/src/query/repository/sql.rs#L120-L235)
- [repository/table_shape.rs:100-170](file://rust/crates/server/src/query/repository/table_shape.rs#L100-L170)

### Cast Handling and Parameter Binding
Cast attachment is split between two phases:

1. **INSERT:** `cast_named_parameters` scans the generated INSERT SQL for named parameters matching insert prefixes. For each matched parameter, the builder knows which column produced it, derives the column’s Postgres cast suffix, and appends it to the parameter token. The resulting `InsertExecution` stores both finalized SQL and the list of columns whose values received casts.

2. **UPDATE set expressions:** `cast_set_parameters` similarly processes set parameters identified by the set prefix and attaches column-specific casts.

Special column handling includes:

- Actor source enum columns are cast through computed Postgres enum names associated with the table.
- Workspace member ID columns are cast to UUID.
- JSON fields receive `jsonb` cast hints.
- DateTime and Date columns receive timestamp and date casts.
- Missing shape metadata produces no cast suffix, falling back to the default driver interpretation.

```mermaid
sequenceDiagram
    participant Generator as "INSERT Generator"
    participant Binder as "cast_named_parameters"
    participant Resolver as "insert_column_cast"
    participant Output as "InsertExecution"

    Generator->>Generator: "Generate INSERT with :ormInsert_N"
    Generator->>Binder: "Scan SQL for insert parameters"
    Binder->>Resolver: "Resolve column cast by parameter-name mapping"
    Resolver-->>Binder: "Optional cast suffix"
    Binder-->>Generator: "Final SQL with matched parameters"
    Generator->>Output: "Store sql and affected columns"
```

**Diagram sources**
- [repository/sql.rs:293-394](file://rust/crates/server/src/query/repository/sql.rs#L293-L394)
- [repository/sql.rs:417-478](file://rust/crates/server/src/query/repository/sql.rs#L417-L478)

**Section sources**
- [repository/sql.rs:293-560](file://rust/crates/server/src/query/repository/sql.rs#L293-L560)

### Transaction Boundaries and Execution Integration
The repository layer itself does not manage database connections or transaction lifecycles. Instead, it returns structured artifacts:

- `MutationStatement` contains the rendered SQL and a prepared parameter map. Its `compile` method delegates to the query compile layer and wraps compilation failures as `INVALID_QUERY`.
- `InsertExecution` contains rendered INSERT SQL and lists of columns whose parameters were cast. The create runner compiles this artifact and executes it.

Higher layers decide commit and rollback policy, wrap execution in transactions, and translate repository or runner errors into domain or HTTP responses.

**Section sources**
- [repository/sql.rs:563-576](file://rust/crates/server/src/query/repository/sql.rs#L563-L576)
- [runner/create.rs:285-295](file://rust/crates/server/src/query/runner/create.rs#L285-L295)

## Dependency Analysis
The repository layer has clear directional dependencies:

```mermaid
graph LR
  Creator["runner/create.rs"] --> RepoSql["repository/sql.rs"]
  RepoMod["repository/mod.rs"] --> RepoSql
  RepoMod --> RepoShape["repository/table_shape.rs"]
  RepoSql --> RepoShape
  RepoShape --> Metadata["Flat metadata types"]
  RepoShape --> WmNames["Workspace name helpers"]
  RepoSql --> QueryCompile["Query parameter compilation"]
```

**Diagram sources**
- [repository/mod.rs:1-24](file://rust/crates/server/src/query/repository/mod.rs#L1-L24)
- [repository/sql.rs:1-16](file://rust/crates/server/src/query/repository/sql.rs#L1-L16)
- [repository/table_shape.rs:1-24](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L24)
- [runner/create.rs:1-20](file://rust/crates/server/src/query/runner/create.rs#L1-L20)

Coupling characteristics:

- The SQL builder depends on `TableShape` but not on runtime connection state.
- The shape builder depends on flat metadata and workspace migration utilities.
- Errors consistently propagate outward through `RepositoryError`, avoiding ad-hoc failure paths.
- There are no circular imports among these files; the direction is caller-to-repository.

**Section sources**
- [repository/mod.rs:1-24](file://rust/crates/server/src/query/repository/mod.rs#L1-L24)
- [repository/sql.rs:1-20](file://rust/crates/server/src/query/repository/sql.rs#L1-L20)
- [repository/table_shape.rs:1-24](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L24)

## Performance Considerations

### Multi-Row Inserts
Using `build_insert_rows` aggregates multiple records into a single INSERT statement. Benefits:

- Fewer round trips compared to inserting rows individually.
- Efficient use of PostgreSQL's multi-value VALUES syntax.
- Consistent canonical column ordering avoids sparse parameter gaps.

Space complexity increases linearly with the number of rows because all expanded rows and parameters are buffered before SQL emission.

### Parameter and Cast Caching
- `TableShape.column_shape_by_column_name` and `relation_shape_by_field_name` provide O(1) lookups by name.
- Cast suffix resolution is performed once per parameter during insertion preparation.
- Identifier quoting and alias hashing occur during statement construction, not repeatedly per row.

### Limits and Safety
- Update targeting is bounded by `check_update_many_limit`, which rejects updates affecting more than `QUERY_MAX_RECORDS` records.
- Long result aliases are truncated deterministically using SHA-256 to fit PostgreSQL identifier limits.

[No sources needed since this section provides general guidance derived from earlier referenced sections]

## Troubleshooting Guide

### UNKNOWN_OBJECT
**When it occurs:** A caller asked about an object not represented by the constructed workspace table shape.

**What to check:**
- Verify that the intended object exists in the workspace metadata supplied to `build_workspace_table_shape`.
- Confirm that the object's universal identifier and singular names match how the call site constructs requests.

**Resolution path:**
- If the workspace changed, rebuild shapes instead of reusing stale cache entries.
- Ensure the object metadata loader registers the object in `FlatEntityMaps`.

**Section sources**
- [repository/mod.rs:46-56](file://rust/crates/server/src/query/repository/mod.rs#L46-L56)

### UNKNOWN_COLUMN
**When it occurs:** A column name was not found in `TableShape`, commonly during record expansion or set-clause building.

**Common causes:**
- Misspelled field names.
- Using a virtual field name without corresponding composite expansion rules.
- Referencing a relation field directly instead of its join column name.

**Resolution path:**
- Inspect `TableShape.columns` and `column_shape_by_column_name`.
- For composite parents, verify the input uses the parent field with decapitalized property names mapped to physical column names.
- For relations, confirm the owning side join column is addressed explicitly if required.

**Section sources**
- [repository/mod.rs:58-66](file://rust/crates/server/src/query/repository/mod.rs#L58-L66)
- [repository/sql.rs:120-170](file://rust/crates/server/src/query/repository/sql.rs#L120-L170)
- [repository/sql.rs:601-648](file://rust/crates/server/src/query/repository/sql.rs#L601-L648)

### UNSUPPORTED_OPERATION
**When it occurs:** A soft-delete or restore is attempted on a table without the expected `deletedAt` column.

**Resolution path:**
- Verify the table includes a datetime `deletedAt` field.
- Avoid soft-delete / restore on models designed for hard deletion only.

**Section sources**
- [repository/mod.rs:68-75](file://rust/crates/server/src/query/repository/mod.rs#L68-L75)
- [repository/sql.rs:585-599](file://rust/crates/server/src/query/repository/sql.rs#L585-L599)

### INVALID_QUERY
**When it occurs:** SQL quoting, compile-time binding, unterminated quotes, empty INSERT definitions, or UPDATE without set columns fail.

**Typical triggers:**
- Empty or mismatched column lists for INSERT.
- UPDATE called without set columns.
- Mismatched parameter names or missing cast suffixes during compilation.
- Bad quoted fragments in manually composed where clauses.

**Resolution path:**
- Prefer `MutationWhereClause::and` / `or` with validated SQL fragments.
- Use the repository builders rather than constructing full mutation statements by hand.
- Check parameter keys used by the runner after `build_insert_rows` and `build_insert_execution`.

**Section sources**
- [repository/mod.rs:77-85](file://rust/crates/server/src/query/repository/mod.rs#L77-L85)
- [repository/sql.rs:184-192](file://rust/crates/server/src/query/repository/sql.rs#L184-L192)
- [repository/sql.rs:235-292](file://rust/crates/server/src/query/repository/sql.rs#L235-L292)
- [repository/sql.rs:692-707](file://rust/crates/server/src/query/repository/sql.rs#L692-L707)

### TOO_MANY_RECORDS_TO_UPDATE
**When it occurs:** An update targets more than `QUERY_MAX_RECORDS` rows.

**Resolution path:**
- Reduce the size of batches by filtering or paging before invoking update builders.
- Split large bulk workloads into smaller logical segments.

**Section sources**
- [repository/mod.rs:87-95](file://rust/crates/server/src/query/repository/mod.rs#L87-L95)
- [repository/sql.rs:748-752](file://rust/crates/server/src/query/repository/sql.rs#L748-L752)

## Conclusion
The repository abstraction layer turns workspace metadata and high-level mutation intents into safe, typed, and composable SQL artifacts. Its strength lies in separating concerns:

- `TableShape` caches schema details so callers do not repeat expensive metadata traversal.
- `MutationStatement` builders enforce well-known integrity constraints and represent mutation boundaries clearly.
- Insertion pipelines expand complex records and attach precise type casts without embedding unsafe SQL literals.
- `RepositoryError` provides a predictable diagnostic surface for unknown objects, columns, unsupported operations, malformed queries, and oversized update ranges.

To extend this layer safely:

- Preserve parameter separation from SQL rendering.
- Prefer existing builders over manual statement composition.
- Rely on `TableShape` for column and relation validation.
- Treat where-clause fragments as trusted developer-controlled SQL, not untrusted user input.
- Let higher layers manage transactions, retries, and result translation.