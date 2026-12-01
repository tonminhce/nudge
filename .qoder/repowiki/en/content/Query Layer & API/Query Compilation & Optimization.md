# Query Compilation & Optimization

<cite>
**Referenced Files in This Document**
- [mod.rs](file://rust/crates/server/src/query/mod.rs)
- [compile.rs](file://rust/crates/server/src/query/compile.rs)
- [table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
- [repository_mod.rs](file://rust/crates/server/src/query/repository/mod.rs)
- [cursor_mod.rs](file://rust/crates/server/src/query/cursor/mod.rs)
- [order_mod.rs](file://rust/crates/server/src/query/order/mod.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [runner_error_and_pagination.rs](file://rust/crates/server/src/query/runner/mod.rs)
- [graphql_entry.rs](file://rust/crates/server/src/query/entry/graphql.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Error Classification and Client-Facing Messages](#error-classification-and-client-facing-messages)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
This document describes the query compilation and optimization pipeline used by the server-side query layer. It explains how SQL templates with named parameters are converted into parameterized statements, how table metadata is cached for fast column and relation access, how cursor-based pagination works across forward and backward scans, how order-by expressions are selected and optimized, how visibility constraints are integrated into compiled queries, and how database failures are classified for stable GraphQL responses. The goal is to help developers understand both the high-level architecture and the lower-level implementation details without needing to read every source file directly.

## Project Structure
The query system lives under `rust/crates/server/src/query`. It separates concerns into modules:

- `compile`: Converts SQL templates with named parameters into safe parameterized PostgreSQL statements.
- `repository::table_shape`: Builds and caches per-object structural metadata such as columns, composite properties, relations, and soft-delete presence.
- `repository::sql`: Generates SQL fragments and handles mutation helpers, including parameter casting and identifier quoting.
- `cursor`: Encodes cursors, builds cursor filters, computes page direction flags, and represents ordered leaf specifications.
- `order`: Defines sort directions, null strategies, case-insensitive ordering rules, and scan-order computation.
- `runner/*`: Orchestrates full query execution, including filter collection, join construction, visibility filtering, cursor application, paging, result projection, and database error classification.
- `entry/graphql`: Translates runner errors into structured GraphQL errors with codes and user-friendly guidance.
- `mod.rs`: Re-exports public symbols so these subsystems compose cleanly at the query-layer boundary.

```mermaid
graph TB
  subgraph "Query Layer"
    Compile["Named Parameter Compiler"]
    RepoSql["Repository SQL Builder"]
    Cursor["Cursor Logic"]
    Order["Order & Scan Logic"]
    FindMany["Find Many Runner"]
    ErrorClass["Runner Error Classifier"]
  end

  subgraph "Metadata Layer"
    ShapeCache["TableShape Cache"]
    ShapeBuild["TableShape Builder"]
  end

  subgraph "Client Layer"
    GraphQL["GraphQL Entry"]
  end

  Cursor --> FindMany
  Order --> FindMany
  ShapeCache --> RepoSql
  ShapeBuild --> RepoSql
  Compile --> RepoSql
  RepoSql --> FindMany
  FindMany --> ErrorClass
  ErrorClass --> GraphQL
```

**Diagram sources**
- [compile.rs:1-200](file://rust/crates/server/src/query/compile.rs#L1-L200)
- [table_shape.rs:1-200](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L200)
- [sql.rs:1-60](file://rust/crates/server/src/query/repository/sql.rs#L1-L60)
- [cursor_mod.rs:1-200](file://rust/crates/server/src/query/cursor/mod.rs#L1-L200)
- [order_mod.rs:1-200](file://rust/crates/server/src/query/order/mod.rs#L1-L200)
- [find_many.rs:1-120](file://rust/crates/server/src/query/runner/find_many.rs#L1-L120)
- [runner_error_and_pagination.rs:220-316](file://rust/crates/server/src/query/runner/mod.rs#L220-L316)
- [graphql_entry.rs:373-410](file://rust/crates/server/src/query/entry/graphql.rs#L373-L410)

**Section sources**
- [mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)

## Core Components
- **NamedParameter compiler**: Parses SQL, recognizes `:param` and `:...param` spread syntax, emits positional `$n` placeholders, deduplicates repeated bindings, safely skips quoted literals and cast operators, and returns typed execution errors.
- **TableShape caching system**: Builds a flat index of columns, composite properties, relations, soft-delete markers, and schema/table identity; stores results in an LRU cache keyed by workspace, metadata version, and object ID.
- **Cursor pagination**: Encodes nested cursor payloads, extracts leaf values, translates cursor data into operator-compatible WHERE conditions, and computes directional page flags.
- **Order-by optimization**: Selects ascending/descending, null-first/null-last positioning, text-casting rules, and case-insensitive sorting based on field type and navigation direction.
- **Execution planning**: Collects filters, joins, row-access filters, deletions predicates, cursor conditions, and final WHERE expressions before executing and projecting records.
- **Database error classification**: Extracts PostgreSQL SQLSTATE codes from `sqlx::Error`, maps known client-visible violation codes to stable GraphQL errors, and preserves unknown failures as internal errors.

**Section sources**
- [compile.rs:1-200](file://rust/crates/server/src/query/compile.rs#L1-L200)
- [table_shape.rs:1-200](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L200)
- [cursor_mod.rs:1-200](file://rust/crates/server/src/query/cursor/mod.rs#L1-L200)
- [order_mod.rs:1-200](file://rust/crates/server/src/query/order/mod.rs#L1-L200)
- [find_many.rs:1-200](file://rust/crates/server/src/query/runner/find_many.rs#L1-L200)
- [runner_error_and_pagination.rs:120-316](file://rust/crates/server/src/query/runner/mod.rs#L120-L316)
- [graphql_entry.rs:373-410](file://rust/crates/server/src/query/entry/graphql.rs#L373-L410)

## Architecture Overview
The query pipeline converts high-level request inputs into a concrete SQL statement and runtime execution plan. The runner coordinates validation, metadata lookups, filter-to-SQL translation, cursor handling, visibility enforcement, and result projection. When the database rejects the statement or data, the classifier reads the PostgreSQL SQLSTATE and constraint context to decide whether the failure should be surfaced as a client-facing user input error or a backend internal error.

```mermaid
sequenceDiagram
  participant Request as "Caller"
  participant Runner as "Find Many Runner"
  participant Metadata as "Flat Object Metadata"
  participant Cache as "TableShape Cache"
  participant RepoSql as "Repository SQL Builder"
  participant Compiler as "Named Parameter Compiler"
  participant DB as "PostgreSQL"
  participant GraphQL as "GraphQL Entry"

  Request->>Runner: "Validate and collect args"
  Runner->>Metadata: "Resolve object shape"
  Runner->>Cache: "Get or build TableShape"
  Cache-->>Runner: "Arc<TableShape>"
  Runner->>RepoSql: "Collect filters, joins, orders"
  RepoSql->>Compiler: "Compile named parameters"
  Compiler-->>RepoSql: "CompiledStatement"
  Runner->>DB: "Execute final statement"
  DB-->>Runner: "Rows or sqlx::Error"
  alt Success
    Runner-->>Request: "Page of records with page info"
  else Database failure
    Runner->>GraphQL: "RunnerError::database(error)"
    GraphQL-->>Request: "Stable GraphQL error"
  end
```

**Diagram sources**
- [find_many.rs:60-180](file://rust/crates/server/src/query/runner/find_many.rs#L60-L180)
- [table_shape.rs:236-335](file://rust/crates/server/src/query/repository/table_shape.rs#L236-L335)
- [sql.rs:1-40](file://rust/crates/server/src/query/repository/sql.rs#L1-L40)
- [compile.rs:64-174](file://rust/crates/server/src/query/compile.rs#L64-L174)
- [runner_error_and_pagination.rs:220-316](file://rust/crates/server/src/query/runner/mod.rs#L220-L316)
- [graphql_entry.rs:373-410](file://rust/crates/server/src/query/entry/graphql.rs#L373-L410)

## Detailed Component Analysis

### NamedParameter Compiler
The compiler transforms template SQL containing named tokens into a PostgreSQL-compatible statement with positional placeholders. Its responsibilities include:

- Recognizing single-parameter tokens like `:name`.
- Recognizing array-spread tokens like `:...ids`, which expand to one placeholder per item.
- Leaving double-colon PostgreSQL casts untouched by emitting `::`.
- Skipping literal strings and identifiers enclosed in quotes.
- Deduplicating parameters so repeated references reuse the same placeholder.
- Returning structured errors for missing parameters, invalid spread parameters, and malformed SQL.

#### Data Structures and Complexity
- `ExecutorError`: Code/message error pair.
- `CompiledStatement`: Holds rendered SQL text and bind values vector.
- Internal character iterator and helper structure track scanning position.
- Time complexity is linear in SQL length; each character is visited once.
- Placeholder insertion uses a hash map for deduplication by parameter name.

```mermaid
flowchart TD
  Start(["Compile Template"]) --> Init["Initialize state<br/>character scanner, output text, values map"]
  Init --> Loop{"More characters?"}
  Loop -->|Quote start| Quote["Skip quoted string or identifier"]
  Quote --> Loop
  Loop -->|":: Cast"| Cast["Emit '::' token"] --> Loop
  Loop --> NonColon["Append non-colon character"] --> Loop
  Loop --> Colon["Found colon"]
  Colon --> CheckSpread{"Starts with '...'}"}
  CheckSpread -->|Yes| SpreadName["Read parameter name after ':...'"]
  CheckSpread -->|No| Name["Read parameter name after ':'"]
  SpreadName --> ValidateSpread["Bind spread value as array"]
  Name --> Lookup["Look up parameter value"]
  ValidateSpread --> EmitSpreads["Emit one placeholder per item"]
  Lookup --> EmitSingle["Emit single placeholder"]
  EmitSpreads --> UpdateIndex["Advance index past name"] --> Loop
  EmitSingle --> UpdateIndex
  Loop --> Done(["Return CompiledStatement"])
```

**Diagram sources**
- [compile.rs:64-174](file://rust/crates/server/src/query/compile.rs#L64-L174)
- [compile.rs:201-212](file://rust/crates/server/src/query/compile.rs#L201-L212)

Key behaviors validated by tests include:
- Safe handling of casts inside string literals.
- Correct NULL expansion for empty arrays in spread operators.
- Error messages mapping to stable code and human-readable descriptions.

**Section sources**
- [compile.rs:1-63](file://rust/crates/server/src/query/compile.rs#L1-L63)
- [compile.rs:64-174](file://rust/crates/server/src/query/compile.rs#L64-L174)
- [compile.rs:201-398](file://rust/crates/server/src/query/compile.rs#L201-L398)

### TableShape Caching System
The table-shape subsystem models an object’s storage layout independently from its runtime records. A `TableShape` captures:

- Schema and table identifiers.
- Column shapes with field metadata id, type, parent composites, array flags, and default string behavior.
- Relation shapes including direction, targets, and join column names.
- Soft-delete detection through `deletedAt` presence.

It exposes O(1)-style lookups for a column or relation by name through embedded maps.

#### Build Flow
The builder walks field metadata and distinguishes several cases:
- Skip morph heads that should not become ordinary relations.
- Record relation fields with optional owning-side join columns.
- Expand composite fields into individual physical columns.
- Treat normal scalar fields as direct columns.
- Detect whether a soft-delete column exists.

```mermaid
flowchart TD
  Start(["Build TableShape"]) --> WalkFields["Iterate object fields"]
  WalkFields --> MorphHead{"Morph head field?"}
  MorphHead -->|Yes| Skip["Skip morph head"] --> NextField["Next field"]
  MorphHead -->|No| RelationCheck{"Relation or morph relation?"}
  RelationCheck -->|Yes| RelationCase["Record relation shape<br/>Optional owning-side join column"] --> NextField
  RelationCheck -->|No| CompositeCheck{"Composite field type?"}
  CompositeCheck -->|Yes| CompositeExpand["Expand into per-property columns"] --> NextField
  CompositeCheck -->|No| ScalarColumn["Add direct column shape"] --> NextField
  NextField --> More{"More fields?"}
  More -->|Yes| WalkFields
  More -->|No| Finalize["Finalize columns, names, relations, delete marker"] --> Return(["Return TableShape"])
```

**Diagram sources**
- [table_shape.rs:1-120](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L120)
- [table_shape.rs:121-235](file://rust/crates/server/src/query/repository/table_shape.rs#L121-L235)

#### Cache Contract
`TableShapeCache` implements capacity-bounded LRU eviction backed by a mutex:

- `get_or_build` tries the cache first, validates field references, builds the shape if needed, inserts it, and returns an Arc shared reference.
- `invalidate_workspace` evicts entries matching a workspace, useful after metadata refresh or deployment.
- Capacity defaults to a tuned constant but can be configured explicitly.

```mermaid
classDiagram
  class TableShape {
    +uuid object_metadata_id
    +string name_singular
    +string schema_name
    +string table_name
    +Vec~ColumnShape~ columns
    +Vec~String~ column_names
    +column(column_name) ColumnShape?
    +relation(field_name) RelationShape?
  }

  class ColumnShape {
    +string column_name
    +uuid field_metadata_id
    +string field_name
    +field_type field_metadata_type
    +string? composite_parent_field_name
    +bool is_array
    +bool empty_string_default
  }

  class RelationShape {
    +string field_name
    +uuid field_metadata_id
    +relation_type relation_type
    +uuid? target_object_metadata_id
    +uuid? target_field_metadata_id
    +string? join_column_name
  }

  class TableShapeCache {
    +capacity usize
    +get(key) Arc~TableShape~?
    +insert(key, shape) void
    +get_or_build(workspace_id, metadata_version, object, maps) Arc~TableShape~
    +invalidate_workspace(workspace_id) usize
  }

  TableShape "1" o-- "*" ColumnShape : "has"
  TableShape "1" o-- "*" RelationShape : "has"
  TableShapeCache --> TableShape : "caches Arc"
```

**Diagram sources**
- [table_shape.rs:1-90](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L90)
- [table_shape.rs:236-335](file://rust/crates/server/src/query/repository/table_shape.rs#L236-L335)

**Section sources**
- [table_shape.rs:1-120](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L120)
- [table_shape.rs:121-235](file://rust/crates/server/src/query/repository/table_shape.rs#L121-L235)
- [table_shape.rs:236-400](file://rust/crates/server/src/query/repository/table_shape.rs#L236-L400)
- [repository_mod.rs:1-97](file://rust/crates/server/src/query/repository/mod.rs#L1-L97)

### Cursor-Based Pagination
The cursor subsystem provides stable, efficient pagination over ordered result sets. It supports:

- Bidirectional pagination using `after` and `before` cursors.
- Nested path values through dot-separated keys or nested objects.
- Leaf kinds distinguishing scalars, composites, and relations.
- Generation of filter conditions compatible with the existing filter model.

#### Core Types
- `CursorData`: A JSON-style map representing encoded leaf values plus record ID.
- `OrderByLeafSpec`: Describes an ordered field path, direction, kind, and nullability.
- `LeafKind`: Marks scalar, composite, or relation leaves for correct filter semantics.
- `CursorPage`: Records, next/previous flags, and `PageInfo`.
- `PaginationArgs`: URL/query argument container for `after`/`before`.

```mermaid
classDiagram
  class CursorData {
    +Map~string,Value~ payload
  }

  class OrderByLeafSpec {
    +Vec~string~ path
    +direction OrderByDirection
    +kind LeafKind
    +bool can_field_hold_null_value
    +join_path() String
  }

  class LeafKind {
    <<enumeration>>
    Scalar
    Composite
    Relation
  }

  class CursorPage<TItem> {
    +Vec~TItem~ items
    +page_info CursorPageFlags
  }

  class CursorPageFlags {
    +bool has_next_page
    +bool has_previous_page
  }

  class PageInfo {
    +string? start_cursor
    +string? end_cursor
    +bool has_next_page
    +bool has_previous_page
  }

  CursorPage<TItem> --> CursorPageFlags : "contains"
  OrderByLeafSpec --> LeafKind : "references"
```

**Diagram sources**
- [cursor_mod.rs:1-120](file://rust/crates/server/src/query/cursor/mod.rs#L1-L120)
- [cursor_mod.rs:121-210](file://rust/crates/server/src/query/cursor/mod.rs#L121-L210)

#### Encoding, Decoding, and Values
- Cursors are URL-safe base64-encoded JSON payloads.
- Normalization strips or remaps standard characters to support cross-platform round-trips.
- `get_cursor_value_for_leaf` navigates nested JSON paths and falls back to flat dotted keys when appropriate.
- Missing leaf values return `MissingLeafValue`, guiding callers to restart pagination when ordering changes.

#### Where-Condition Construction
For each ordered leaf:
1. Equality comparisons are generated for all preceding ordered fields.
2. A primary inequality comparison selects rows beyond the cursor based on scan direction.
3. Null handling adds explicit IS NULL or NOT NULL checks when necessary.
4. All leaf conditions are combined through OR to match any valid starting position.

```mermaid
flowchart TD
  Start(["Compute Cursor Filters"]) --> ExtractValues["Extract one value per leaf"]
  ExtractValues --> ForEachLeaf{"For each leaf index"}
  ForEachLeaf --> Equality["Preceding equality conditions"]
  Equality --> MainCondition["Build main inequality condition"]
  MainCondition --> NullHandling{"Null check required?"}
  NullHandling -->|Yes| WithNull["Combine main + null condition"]
  NullHandling -->|No| ReturnCond["Use main condition"]
  WithNull --> Accumulate["Accumulate AND/OR branches"]
  ReturnCond --> Accumulate
  Accumulate --> Combine["Merge all leaf conditions with OR"]
  Combine --> End(["Return where-filter candidates"])
```

**Diagram sources**
- [cursor_mod.rs:201-350](file://rust/crates/server/src/query/cursor/mod.rs#L201-L350)

**Section sources**
- [cursor_mod.rs:1-200](file://rust/crates/server/src/query/cursor/mod.rs#L1-L200)
- [cursor_mod.rs:201-350](file://rust/crates/server/src/query/cursor/mod.rs#L201-L350)

### Order-by Compilation and Text Casting Optimizations
The order module centralizes sort semantics:

- `OrderByDirection` includes null positioning variants.
- `SortDirection` and `NullsPosition` represent final SQL-oriented ordering.
- `EffectiveScanOrder` determines ascending vs descending and whether nulls are scanned last during execution.
- Case-insensitive ordering is applied to text-like field types.
- Select and multi-select columns are cast to text before case-insensitive sorting.

Key operations:
- Parse and validate input directions.
- Convert request directions into runtime scan order taking pagination direction into account.
- Decide text casting and case-insensitivity according to field type.
- Provide a deterministic tiebreaker order for primary identifiers.

```mermaid
flowchart TD
  Input(["Order Direction + Page Direction"]) --> Parse["Parse OrderByDirection"]
  Parse --> Effective["Compute EffectiveScanOrder"]
  Effective --> Decision{"Forward pagination?"}
  Decision -->|Yes| AscLast["Match requested ascending/null presentation"]
  Decision -->|No| Flipped["Flip ascending and null scan axis"]
  AscLast --> Clause["Produce SortDirection + NullsPosition"]
  Flipped --> Clause
  Clause --> TextRules{"Text-like field type?"}
  TextRules -->|Yes| CaseInsensitive["Enable case-insensitive sort"]
  TextRules -->|Maybe| CastToText["Cast select/multi-select to text"]
  TextRules -->|No| Native["Use native column ordering"]
  CaseInsensitive --> Result(["Ordered clause"])
  CastToText --> Result
  Native --> Result
```

**Diagram sources**
- [order_mod.rs:1-160](file://rust/crates/server/src/query/order/mod.rs#L1-L160)
- [order_mod.rs:161-303](file://rust/crates/server/src/query/order/mod.rs#L161-L303)

**Section sources**
- [order_mod.rs:1-160](file://rust/crates/server/src/query/order/mod.rs#L1-L160)
- [order_mod.rs:161-303](file://rust/crates/server/src/query/order/mod.rs#L161-L303)

### Query Execution Planning, Join Optimization, and Visibility Integration
The find-many runner coordinates the highest-level parts of the pipeline:

1. **Argument validation**: Enforces allowed options such as page size and direction.
2. **Filter compilation**: Translates the high-level filter model into SQL clauses and parameters.
3. **Join collection**: Scans filters for referenced relations and constructs joins before querying.
4. **Order resolution**: Parses client-specified orders into internal representation and appends a deterministic ID tiebreaker.
5. **Row-access (RLS) filter**: Integrates runtime visibility constraints into the query.
6. **Cursor integration**: Converts cursor data into additional filter conditions when present.
7. **Deleted predicate**: Optionally excludes records with a soft-delete timestamp.
8. **FROM/build and projection**: Generates joins, WHERE clauses, and projected result columns.

```mermaid
sequenceDiagram
  participant Runner as "Find Many Runner"
  participant Filter as "Filter Model"
  participant Joins as "Join Collector"
  participant Orders as "Order Resolver"
  participant RLS as "Row-Access Filter"
  participant CursorLogic as "Cursor Logic"
  participant Where as "WHERE Builder"

  Runner->>Filter: "Compile root filter"
  Runner->>Joins: "Collect required relation joins"
  Runner->>Orders: "Parse order specs"
  Runner->>Orders: "Append ID tiebreaker"
  Runner->>RLS: "Asynchronously collect visibility clauses"
  Note over Runner,RLS: "Visibility may add extra WHERE conditions"
  Runner->>CursorLogic: "Convert cursor data to filter conditions"
  CursorLogic-->>Runner: "Merged cursor conditions"
  Runner->>Where: "Resolve clauses, deleted-at predicate, total filter"
  Where-->>Runner: "Final WHERE expressions"
```

**Diagram sources**
- [find_many.rs:1-200](file://rust/crates/server/src/query/runner/find_many.rs#L1-L200)

Key integration points:
- Row-access and cursor conditions extend the same clause list as user filters.
- Deleted-at filtering is derived from `TableShape.has_deleted_at_column`, ensuring consistent soft-delete behavior across queries.
- Parameters produced by cursor conditions flow through the same runner parameters, later materialized by repository SQL helpers.

**Section sources**
- [find_many.rs:1-200](file://rust/crates/server/src/query/runner/find_many.rs#L1-L200)

## Dependency Analysis
The following diagram shows the primary dependency relationships between the components discussed here.

```mermaid
graph LR
  Compile["compile.rs"] --> RepoSql["repository/sql.rs"]
  RepoSql --> FindMany["runner/find_many.rs"]
  TableShape["repository/table_shape.rs"] --> RepoSql
  Cursor["cursor/mod.rs"] --> FindMany
  Order["order/mod.rs"] --> Cursor
  Order --> FindMany
  RunnerMod["runner/mod.rs"] --> FindMany
  GraphQL["entry/graphql.rs"] --> RunnerMod
  ModExport["query/mod.rs"] --> Compile
  ModExport --> Cursor
  ModExport --> Order
  ModExport --> RepoSql
```

**Diagram sources**
- [mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)
- [compile.rs:1-40](file://rust/crates/server/src/query/compile.rs#L1-L40)
- [sql.rs:1-40](file://rust/crates/server/src/query/repository/sql.rs#L1-L40)
- [find_many.rs:1-40](file://rust/crates/server/src/query/runner/find_many.rs#L1-L40)
- [cursor_mod.rs:1-40](file://rust/crates/server/src/query/cursor/mod.rs#L1-L40)
- [order_mod.rs:1-40](file://rust/crates/server/src/query/order/mod.rs#L1-L40)
- [runner_error_and_pagination.rs:120-316](file://rust/crates/server/src/query/runner/mod.rs#L120-L316)
- [graphql_entry.rs:373-410](file://rust/crates/server/src/query/entry/graphql.rs#L373-L410)

### Coupling Observations
- The compiler does not depend on metadata or persistence layers, keeping transformation logic pure and testable.
- Repository SQL depends on the compiler for final parameter binding.
- The runner depends on cursor, order, repository SQL, and metadata-related shapes.
- The runner also owns the boundary between low-level `sqlx::Error` values and higher-level GraphQL user-facing errors.
- The cursor module depends only on order direction definitions and filter operator models.
- The table shape cache is self-contained behind a simple API.
- The GraphQL entry treats specific stable error codes such as `BAD_USER_INPUT` specially when constructing GraphQL extensions, preserving the underlying message and any user-friendly guidance added downstream.

**Section sources**
- [mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)
- [find_many.rs:1-200](file://rust/crates/server/src/query/runner/find_many.rs#L1-L200)
- [graphql_entry.rs:373-410](file://rust/crates/server/src/query/entry/graphql.rs#L373-L410)

## Performance Considerations
- **Linear parsing for named parameters**: The named-parameter compiler scans SQL once and uses O(n) time and memory proportional to input length. Duplicate parameter references are reused through a hash map, reducing repeated bind values.
- **Cursors avoid expensive OFFSET operations**: Pagination derives bounds from ordered fields rather than skipping many rows, making deep pages stable.
- **LRU TableShape cache reduces rebuild cost**: Metadata shape building is avoided for repeated workspaces, versions, and objects. Entries are invalidated by workspace, improving correctness during deployments.
- **Forward/backward optimization**: `EffectiveScanOrder` flips ascending and null-scanning axes so the database can scan in a single predictable direction.
- **Selective text casting**: Only text-like fields enable case-insensitive ordering, and only select/multi-select fields require casting to text, avoiding unnecessary function calls on number, UUID, or date columns.
- **Soft-delete predicate reuse**: The deleted predicate is appended consistently for both regular results and total counts, ensuring visibility parity.
- **Predictable GraphQL error shaping**: Known database failure codes are matched once in `from_database_fields` and then routed to stable GraphQL error paths, avoiding repeated branching during response formatting.

[No sources needed since this section provides general guidance]

## Error Classification and Client-Facing Messages
Previously, many PostgreSQL execution failures would surface through the query layer as generic internal errors because caller code relied on a broad `INTERNAL_SERVER_ERROR` path for `sqlx::Error`. The current runner classifier extracts the raw PostgreSQL SQLSTATE, constraint name, and table name, then decides whether to expose a client-facing user input error.

### Database Error Entry Point
`RunnerError::database` inspects `sqlx::Error` and delegates database-backed errors to `from_database_fields` with the following fields:

- `code`: The PostgreSQL SQLSTATE extracted from `database.code()`.
- `constraint`: The violated unique/referential constraint name.
- `table`: The affected table name.
- `raw`: The full database error string preserved for logs and diagnostics.

Non-database `sqlx::Error` variants fall back to a generic `RunnerError::Database`, which becomes `INTERNAL_SERVER_ERROR`.

### SQLSTATE Classification Rules
Five PostgreSQL SQLSTATE codes are mapped to the stable GraphQL code `BAD_USER_INPUT`. Unknown codes remain `INTERNAL_SERVER_ERROR`.

| SQLSTATE | Meaning | Upstream Message | User-Friendly Guidance |
|---|---|---|---|
| `23505` | Unique constraint violation | A duplicate-entry message enriched with `table.constraint` when available | "This record already exists. Please check your data and try again." |
| `22P02` | Bind/data-type or invalid input error | Raw database error text | "Invalid input provided." |
| `23502` | Not-null constraint violation | Raw database error text | "A required field is missing. Please provide all required values and try again." |
| `23503` | Foreign-key constraint violation | Raw database error text | "This operation references a record that does not exist or cannot be modified due to existing relationships." |
| `23001` | Referential-delete violation | Raw database error text | "This record cannot be deleted because it is still referenced by other records." |

For `23505`, the constructor prefers a qualified form `table.constraint` when both are present; otherwise it falls back to the constraint alone. If neither constraint nor table information is available, it still returns a stable duplicate-entry message.

Unknown SQLSTATE values, such as `XX000`, are treated as unexpected database failures. They do not receive a user-friendly message and remain `INTERNAL_SERVER_ERROR` in GraphQL responses.

### GraphQL Response Mapping
The GraphQL entry treats `BAD_USER_INPUT` as a user input error. If a runner error carries `user_friendly_message`, that guidance is included in the GraphQL extension under `userFriendlyMessage`. Other GraphQL error paths preserve the original upstream message while using the runner code.

```mermaid
flowchart TD
  DBError["sqlx::Error"] --> IsDatabase{"Is database error?"}
  IsDatabase -->|No| GenericDb["RunnerError::Database"]
  IsDatabase -->|Yes| Fields["SQLSTATE + constraint + table + raw"]
  Fields --> Classify{"Known client-facing code?"}
  Classify -->|23505| UniqueViolation["BAD_USER_INPUT<br/>Duplicate entry with constraint detail"]
  Classify -->|22P02| BindError["BAD_USER_INPUT<br/>Invalid input provided"]
  Classify -->|23502| NotNullViolation["BAD_USER_INPUT<br/>Required field missing"]
  Classify -->|23503| FkViolation["BAD_USER_INPUT<br/>Referencing record unavailable"]
  Classify -->|23001| RefDelete["BAD_USER_INPUT<br/>Still referenced elsewhere"]
  Classify -->|Other| UnknownDb["INTERNAL_SERVER_ERROR<br/>No user-friendly message"]
  UniqueViolation --> Gql["GraphQL BAD_USER_INPUT"]
  BindError --> Gql
  NotNullViolation --> Gql
  FkViolation --> Gql
  RefDelete --> Gql
  UnknownDb --> Gql
  GenericDb --> Gql
```

**Diagram sources**
- [runner_error_and_pagination.rs:220-316](file://rust/crates/server/src/query/runner/mod.rs#L220-L316)
- [graphql_entry.rs:373-410](file://rust/crates/server/src/query/entry/graphql.rs#L373-L410)

This change means developers can no longer assume that every PostgreSQL violation appears as an internal GraphQL error. Instead:

- Stable client-visible violations should use the five documented SQLSTATE mappings.
- New client-facing database failures must be justified and added only if they represent incorrect or unresolvable client input.
- Server-side anomalies, connection problems, or unsupported PostgreSQL states should remain `INTERNAL_SERVER_ERROR` so monitoring and alerting can distinguish expected user input mistakes from backend issues.
- Tests should assert both the GraphQL code and the optional `userFriendlyMessage`, not just the message text.

**Section sources**
- [runner_error_and_pagination.rs:220-316](file://rust/crates/server/src/query/runner/mod.rs#L220-L316)
- [runner_error_and_pagination.rs:317-453](file://rust/crates/server/src/query/runner/mod.rs#L317-L453)
- [graphql_entry.rs:373-410](file://rust/crates/server/src/query/entry/graphql.rs#L373-L410)

## Troubleshooting Guide

### Common Compilation Errors
| Error | Cause | Resolution |
|---|---|---|
| Missing parameter | SQL template references `:name` but the parameter map lacks that key. | Verify the caller passes every named parameter. Use diagnostics to print referenced parameter names. |
| Invalid parameter | Spread syntax `:...param` is bound to a non-array. | Ensure spread parameters are arrays. Handle the error gracefully and log the offending parameter name. |
| Malformed SQL | Unterminated string or quoted identifier prevents quote parsing. | Escape SQL properly or move dynamic content into parameters instead of string concatenation. |
| Invalid cursor | Cursor cannot be decoded or deserialized into an object. | Regenerate the cursor without preserving it across ordering or schema changes. |
| Missing leaf value in cursor | Cursor was encoded for a different orderBy configuration. | Restart pagination without the stale cursor when the order changes. |
| Unknown column in repository expansion | Provided write data refers to a column not present in `TableShape`. | Align request data with actual table columns or composite mappings. |
| Unknown object | Metadata lookup could not resolve field IDs. | Refresh metadata or inspect workspace/version consistency. |

### Recommended Diagnostics
- Log executor error codes along with human-friendly messages.
- Include parameter names in missing-parameter and invalid-parameter diagnostics.
- For cursor failures, distinguish between invalid encoding and missing leaf values, because the recovery action differs.
- When debug output is enabled, record computed effective scan orders for complex order+pagination combinations.
- When analyzing database failures, record the raw SQLSTATE and constraint context alongside the classified GraphQL code.
- Do not treat every database error as a stable client message; only the documented SQLSTATEs should produce `BAD_USER_INPUT`.

**Section sources**
- [compile.rs:1-63](file://rust/crates/server/src/query/compile.rs#L1-L63)
- [cursor_mod.rs:1-70](file://rust/crates/server/src/query/cursor/mod.rs#L1-L70)
- [repository_mod.rs:37-97](file://rust/crates/server/src/query/repository/mod.rs#L37-L97)
- [runner_error_and_pagination.rs:220-316](file://rust/crates/server/src/query/runner/mod.rs#L220-L316)

## Conclusion
The query layer combines a small, deterministic SQL template compiler with robust metadata-driven planning. TableShape caching avoids repeated metadata traversal, while cursor and order systems together produce efficient, deterministic pagination aligned with database scanning semantics. Visibility constraints and soft deletes are integrated uniformly into the WHERE layer, allowing client-facing filters to coexist with backend-enforced policies. Recent improvements classify known PostgreSQL violation codes into stable GraphQL user input errors, giving callers actionable guidance while leaving truly unexpected database failures as internal server errors. For maintenance and performance, prefer stable ordering configurations, avoid changing cursors across schema updates, rely on the cache’s workspace invalidation boundaries when metadata evolves, and keep the database error classification focused on client input problems rather than backend exceptions.