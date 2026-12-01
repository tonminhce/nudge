# Query Layer & API

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [query-layer.md](file://rust/research/query-layer.md)
- [graphql-rest-api.md](file://rust/research/graphql-rest-api.md)
- [query-mod.rs](file://rust/crates/server/src/query/mod.rs)
- [compile.rs](file://rust/crates/server/src/query/compile.rs)
- [repository-mod.rs](file://rust/crates/server/src/query/repository/mod.rs)
- [repository-sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
- [table-shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [filter-mod.rs](file://rust/crates/server/src/query/filter/mod.rs)
- [filter-model.rs](file://rust/crates/server/src/query/filter/model.rs)
- [filter-arg-processor.rs](file://rust/crates/server/src/query/filter/arg_processor.rs)
- [filter-sql.rs](file://rust/crates/server/src/query/filter/sql.rs)
- [filter-snapshot.rs](file://rust/crates/server/src/query/filter/snapshot.rs)
- [cursor-mod.rs](file://rust/crates/server/src/query/cursor/mod.rs)
- [order-mod.rs](file://rust/crates/server/src/query/order/mod.rs)
- [entry-graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [entry-rest.rs](file://rust/crates/server/src/query/entry/rest.rs)
- [entry-rest-parser.rs](file://rust/crates/server/src/query/entry/rest_parser.rs)
- [entry-schema.rs](file://rust/crates/server/src/query/entry/schema.rs)
- [find-many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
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
This document explains Nudge’s unified query layer that powers both the GraphQL and REST data planes. The layer sits between HTTP entry points, metadata about workspace objects and fields, permission policies, and Postgres SQL execution. High-level queries expressed as GraphQL operations or REST query parameters are compiled into parameterized SQL statements with efficient joins, filtering, pagination, grouping, and projection.

At a high level:
- HTTP endpoints accept a normalized request and resolve the requesting workspace from authentication context.
- An object name is mapped to a resolver method such as `findMany`, `findOne`, `group_by`, or a mutation operation.
- A filter DSL is validated against field metadata and translated to Postgres WHERE conditions.
- Pagination uses URL-safe cursors based on sort columns and primary keys.
- The repository subsystem builds type-safe insert/update/delete/restore SQL and maintains a table shape derived from workspace metadata.
- Runners construct full SELECT or DML queries, execute them against a Postgres connection pool, and map rows back to JSON for the response.

The project README describes Nudge as a Rust-based CRM using an axum server, tokio concurrency, sqlx database access, and a separate Postgres schema per workspace. It explicitly documents the dual GraphQL and REST surfaces and cursor pagination, ordering, grouping, and aggregates.

**Section sources**
- [README.md:1-100](file://README.md#L1-L100)
- [README.md:120-170](file://README.md#L120-L170)

## Project Structure
The unified query layer is centered under `crates/server/src/query` and re-exports its primary runtime and type building blocks through `query::mod.rs`. Key submodules:

| Area | Responsibility |
|---|---|
| `entry` | GraphQL and REST endpoint handlers; shared REST parameter parser; workspace-aware GraphQL schema builder from flat metadata |
| `filter` | Filter model, operator validation by field type, SQL WHERE generation, argument processing, and snapshot evaluation |
| `order` | Sort directions, null placement, effective scan direction, and order expression helpers |
| `cursor` | Cursor encode/decode, page construction, leaf spec derivation, and cursor-condition merging |
| `repository` | Row/column SQL builders, DDL-safe identifier handling, updatable table shape, and table shape cache |
| `runner` | Runtime operations such as find-one, find-many, aggregate, group-by, nested relations, permissions, RLS, search, duplicates, snapshots, and mutations |
| `compile` | Parameterized named-parameter compilation into safe `$N` placeholders |
| `visibility` | Record visibility rules used during row-level and result evaluation |

```mermaid
graph TB
    GraphQLEntry["GraphQL Entry<br/>GraphQL body parsing and authorization"] --> SchemaResolver["Schema Resolver<br/>Resolve object + resolver method"]
    RESTEntry["REST Entry<br/>Path + query parameter dispatch"] --> SchemaResolver
    SchemaResolver --> FindManyRunner["Find Many Runner<br/>Filters, joins, pagination"]
    SchemaResolver --> FindOneRunner["Find One Runner"]
    SchemaResolver --> GroupByRunner["Group By Runner"]
    SchemaResolver --> SearchRunner["Search Runner"]
    SchemaResolver --> MutationRunner["Mutation Runner"]
    FindManyRunner --> RepositorySQL["Repository SQL Builder"]
    FindManyRunner --> CursorModule["Cursor Module"]
    FindManyRunner --> OrderModule["Order Module"]
    FindManyRunner --> FilterEngine["Filter Engine"]
    RepositorySQL --> TableShape["Table Shape"]
    CompileStage["Compile Named Parameters"] --> RepositorySQL
```

**Diagram sources**
- [entry-graphql.rs:30-90](file://rust/crates/server/src/query/entry/graphql.rs#L30-L90)
- [entry-rest.rs:50-90](file://rust/crates/server/src/query/entry/rest.rs#L50-L90)
- [entry-schema.rs:30-120](file://rust/crates/server/src/query/entry/schema.rs#L30-L120)
- [find-many.rs:30-120](file://rust/crates/server/src/query/runner/find_many.rs#L30-L120)
- [repository-sql.rs:60-110](file://rust/crates/server/src/query/repository/sql.rs#L60-L110)
- [table-shape.rs:40-100](file://rust/crates/server/src/query/repository/table_shape.rs#L40-L100)
- [compile.rs:60-120](file://rust/crates/server/src/query/compile.rs#L60-L120)

**Section sources**
- [query-mod.rs:3-75](file://rust/crates/server/src/query/mod.rs#L3-L75)
- [entry-schema.rs:15-110](file://rust/crates/server/src/query/entry/schema.rs#L15-L110)
- [repository-mod.rs:3-97](file://rust/crates/server/src/query/repository/mod.rs#L3-L97)

## Core Components

### Unified Entry Points
Both entry points validate authentication and select the workspace before delegating to runners:
- The GraphQL entry point accepts POST and GET requests, enforces a maximum body size, handles both `application/graphql` and JSON bodies, rejects agent tokens, requires a workspace ID, and dispatches root operations through the workspace schema.
- The REST entry point registers `/rest/{*path}`, parses path segments, query parameters, filters, ordering, pagination, depth, groups, and aggregates, and maps them to runner calls.

Both routes reuse shared types such as `ActorContext`, `CreateArgs`, `FindManyArgs`, `MergeManyArgs`, `RunnerSchema`, and the error/result conventions defined by runners.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant GraphQL as "GraphQL Entry"
    participant REST as "REST Entry"
    participant Auth as "Auth Context"
    participant Schema as "Workspace Schema"
    participant Runner as "Find Many Runner"

    Client->>GraphQL: POST /graphql {query, variables}
    GraphQL->>Auth: Extract token and workspace
    GraphQL->>Schema: Classify root field
    Schema-->>GraphQL: Resolver method + object name
    GraphQL->>Runner: Execute with selected fields and filter

    Client->>REST: GET /rest/companies?filter=...&order_by=...
    REST->>Auth: Extract token and workspace
    REST->>Schema: Map path to resolver
    REST->>Runner: Execute with parsed params
    Runner-->>Client: Records + page info + optional total count
```

**Diagram sources**
- [entry-graphql.rs:30-160](file://rust/crates/server/src/query/entry/graphql.rs#L30-L160)
- [entry-rest.rs:50-160](file://rust/crates/server/src/query/entry/rest.rs#L50-L160)
- [entry-schema.rs:30-120](file://rust/crates/server/src/query/entry/schema.rs#L30-L120)
- [find-many.rs:60-140](file://rust/crates/server/src/query/runner/find_many.rs#L60-L140)

**Section sources**
- [entry-graphql.rs:60-120](file://rust/crates/server/src/query/entry/graphql.rs#L60-L120)
- [entry-rest.rs:90-160](file://rust/crates/server/src/query/entry/rest.rs#L90-L160)

### Dynamic Workspace Schema Generation
The schema builder derives GraphQL and REST root resolvers directly from workspace metadata:
- Each object defines resolvers for listing (`camelCase plural`), detail (`camelCase singular`), standard CRUD mutations, duplicate discovery (when configured), grouping, and merge operations.
- Object names are transformed using camel case and Pascal case helpers applied to `name_singular`, `name_plural`, and application universal identifiers.
- Field lookup uses an index by object ID, so field availability follows current flat metadata state rather than code-defined schemas.

This design implements dynamic schema generation from metadata: runtime object configuration controls available endpoints without changing server code.

**Section sources**
- [entry-schema.rs:15-120](file://rust/crates/server/src/query/entry/schema.rs#L15-L120)
- [entry-schema.rs:140-200](file://rust/crates/server/src/query/entry/schema.rs#L140-L200)

### Dynamic Query Compilation to SQL
Compilation occurs in two stages:
1. **High-level composition**: Runners collect where clauses, JOINs, ORDER BY expressions, column projections, paging limits, and offset values. Filters may join relation tables; order leaves may reference related columns.
2. **Named-parameter compilation**: User input remains separated from SQL text. Named parameters such as `:key` or spread parameters such as `:array...` are compiled into positional `$N` values passed to Postgres through sqlx.

The compiler:
- Skips quoted string literals and escaped `::` casts.
- Rejects missing parameter names.
- Validates spread parameters must be arrays.
- Deduplicates parameter references so repeated use of the same parameter consumes one value slot.
- Produces `CompiledStatement{text, values}` for later execution.

```mermaid
flowchart TD
    Input["Raw template SQL with ':name' and ':values...'"] --> Scan["Character scan and quote skip"]
    Scan --> DetectColon{"Colon found?"}
    DetectColon -->|No| KeepChar["Append character"]
    DetectColon -->|Yes| CheckSpread{"Is ':...'?"}
    CheckSpread -->|No| ReadParam["Read parameter name"]
    CheckSpread -->|Yes| ReadParam
    ReadParam --> HasValue{"Parameter present?"}
    HasValue -->|No| MissingError["MissingParameter error"]
    HasValue -->|Yes| IsSpread{"Spread parameter?"}
    IsSpread -->|No| Placeholder["Append :param -> $N"]
    IsSpread -->|Yes| ArrayCheck{"Value is array?"}
    ArrayCheck -->|No| SpreadError["InvalidParameter error"]
    ArrayCheck -->|Yes| ForEach["Iterate items as :name__0 ... :name__k"]
    ForEach --> Placeholder
    KeepChar --> Next["Next character"]
    Placeholder --> Next
    Next --> Done["CompiledStatement(text, values)"]
```

**Diagram sources**
- [compile.rs:60-180](file://rust/crates/server/src/query/compile.rs#L60-L180)

**Section sources**
- [compile.rs:10-180](file://rust/crates/server/src/query/compile.rs#L10-L180)
- [repository-sql.rs:60-110](file://rust/crates/server/src/query/repository/sql.rs#L60-L110)

### Filter System
The filter system supports complex boolean logic, typed operator validation, relational joins, null semantics, date ranges, and full-text-style operators where applicable.

Key capabilities:
- Boolean combinations: clause nodes allow AND/OR recursion through `WhereClause`.
- Operators include equality, inequality, comparison operators, set membership, null checks, strict variants, text search variants, substring matching, empty-array checks, and a full-text `search` operator.
- Operator allowance is constrained per `FieldMetadataType`, preventing invalid filters such as numeric comparisons on unrelated types.
- Field-reference operators (`gtField`, `gteField`, `ltField`, `lteField`) compare a field value to another field via `relation.field`.
- Relation filters can add JOINs; depth is bounded to avoid unbounded graph traversal.
- DateTime operators wrap timestamps into half-open intervals for reliable range semantics.
- Null-equivalent defaults are supported for certain column defaults.
- REST exposes a limited comparator subset, while the GraphQL pipeline carries the richer typed representation.
- Snapshot evaluation provides in-memory filtering over fetched records for consistency checking.

```mermaid
classDiagram
    class WhereClause {
        +string conjunction
        +CompiledFilter left
        +CompiledFilter right
    }

    class CompiledFilter {
        +Vec~WhereClause~ clauses
        +Map~String,Value~ params
    }

    class Operator {
        +Eq
        +Neq
        +Gt
        +Gte
        +Lt
        +Lte
        +In
        +Is
        +Like
        +ILike
        +StartsWith
        +EndsWith
        +Contains
        +NotContains
        +ContainsAny
        +ContainsIlike
        +IsEmptyArray
        +Search
    }

    class WhereConditionParts {
        +string sql
        +Map~String,Value~ params
    }

    WhereClause --> CompiledFilter : "uses"
    CompiledFilter --> WhereConditionParts : "renders"
    WhereConditionParts --> Operator : "validates by field type"
```

**Diagram sources**
- [filter-model.rs:40-120](file://rust/crates/server/src/query/filter/model.rs#L40-L120)
- [filter-sql.rs:20-60](file://rust/crates/server/src/query/filter/sql.rs#L20-L60)

Example filter scenarios:
- Exact UUID match and UUID array membership.
- Date range using `>=` lower bound and `<` upper bound for time zones and precision.
- Text search and case-insensitive substring matching.
- Empty-array vs non-empty-array discrimination for Postgres default arrays.
- Multi-select array membership via contains-like operators.
- Relational comparison pointing to another record field.
- Boolean null checks including explicit NULL and NOT NULL.

**Section sources**
- [filter-mod.rs:12-54](file://rust/crates/server/src/query/filter/mod.rs#L12-L54)
- [filter-model.rs:40-220](file://rust/crates/server/src/query/filter/model.rs#L40-L220)
- [filter-arg-processor.rs:12-100](file://rust/crates/server/src/query/filter/arg_processor.rs#L12-L100)
- [filter-arg-processor.rs:120-220](file://rust/crates/server/src/query/filter/arg_processor.rs#L120-L220)
- [filter-sql.rs:60-200](file://rust/crates/server/src/query/filter/sql.rs#L60-L200)
- [filter-snapshot.rs:120-160](file://rust/crates/server/src/query/filter/snapshot.rs#L120-L160)

### Pagination Strategies Using Cursors
Pagination supports forward and backward cursor navigation plus an optional offset. The implementation:
- Encodes cursor payloads as URL-safe base64 JSON containing ordered field values.
- Decoders normalize URL variants and reject malformed or mismatched cursors.
- Builds a leaf specification per order column: scalar, composite, or relation leaf with nullable hints.
- Translates an after/before cursor into a merged WHERE condition representing “before this value” or “after this value.”
- Combines cursor constraints with explicit filter parameters.
- Constructs page-info flags based on whether more items exist and which direction was requested.

```mermaid
flowchart TD
    Start(["GET with cursor"]) --> Decode["Decode after/before cursor"]
    Decode --> Spec["Derive orderBy leaf specs"]
    Spec --> CompareDir{"Forward or backward?"}
    CompareDir -->|Forward| AfterConstraint["Build greater-than-or-equal constraint"]
    CompareDir -->|Backward| BeforeConstraint["Build less-than-or-equal constraint"]
    AfterConstraint --> Merge["Merge with existing filter params"]
    BeforeConstraint --> Merge
    Merge --> Select["Select with limit + 1"]
    Select --> PageInfo["Compute has_next_page / has_previous_page"]
    PageInfo --> Truncate["Truncate to requested limit"]
    Truncate --> ReverseIfBackward{"Backward?"}
    ReverseIfBackward -->|Yes| Reverse["Reverse item list"]
    ReverseIfBackward -->|No| Return["Return page"]
    Reverse --> Return
```

**Diagram sources**
- [cursor-mod.rs:20-120](file://rust/crates/server/src/query/cursor/mod.rs#L20-L120)
- [cursor-mod.rs:120-240](file://rust/crates/server/src/query/cursor/mod.rs#L120-L240)
- [find-many.rs:120-220](file://rust/crates/server/src/query/runner/find_many.rs#L120-L220)

Practical guidance:
- Always provide stable sort columns for cursor pagination; ties are normally resolved by primary key ordering.
- Re-paginate without a cursor if the sort definition changes.
- Use `first` for forward pagination and `last` for backward pagination.
- Respect `has_next_page` and `has_previous_page` even when the list has fewer than the requested limit.

**Section sources**
- [cursor-mod.rs:20-240](file://rust/crates/server/src/query/cursor/mod.rs#L20-L240)
- [find-many.rs:120-240](file://rust/crates/server/src/query/runner/find_many.rs#L120-L240)

### Sorting Mechanisms and Ordering Semantics
Sort configuration includes ascending/descending direction and null position. The layer converts user-facing ordering into effective scan behavior for both result ordering and cursor correctness:
- Asc/Desc map to PostgreSQL `ASC` / `DESC`.
- Null-first and null-last are mapped to `NULLS FIRST` / `NULLS LAST`.
- Effective scan direction depends on pagination direction so cursor evaluation is correct.
- Case-insensitive ordering and text casting are handled for text-like and enum-like types.
- Identifier-collision-safe aliases protect against long column labels.

```mermaid
flowchart TD
    DirectionInput["Order direction + null position"] --> Parse["Parse OrderByDirection"]
    Parse --> ForwardCheck{"Forward pagination?"}
    ForwardCheck --> ComputeScan["Compute effective scan direction"]
    ComputeScan --> OrderClause["Build ASC/DESC + NULLS FIRST/LAST"]
    OrderClause --> TypeChecks{"Text/select/multi-select?"}
    TypeChecks -->|Yes| Cast["Cast to text for consistent ordering"]
    TypeChecks -->|No| Apply["Apply expression as-is"]
    Cast --> Apply
    Apply --> JoinSafe["Join-safe aliasing"]
```

**Diagram sources**
- [order-mod.rs:20-200](file://rust/crates/server/src/query/order/mod.rs#L20-L200)

**Section sources**
- [order-mod.rs:20-200](file://rust/crates/server/src/query/order/mod.rs#L20-L200)
- [find-many.rs:180-240](file://rust/crates/server/src/query/runner/find_many.rs#L180-L240)

### Grouping and Aggregation
Grouping is exposed both as a GraphQL root resolver and through REST parameters:
- REST `groupBy` accepts a JSON array where each item selects exactly one field and optionally a granularity such as `NONE`.
- REST aggregates parse additional aggregate descriptors separately from grouping.
- Runners define shared enumeration types for aggregation results, groups, and row output.

This separation lets aggregation parameters remain composable across GraphQL and REST without duplicating serializer logic in every handler.

**Section sources**
- [entry-rest-parser.rs:140-220](file://rust/crates/server/src/query/entry/rest_parser.rs#L140-L220)
- [find-many.rs:30-100](file://rust/crates/server/src/query/runner/find_many.rs#L30-L100)

### Repository Pattern Abstraction
The repository module abstracts database mutation and read-side SQL construction:
- It exports builder functions for inserts, updates, deletes, soft deletes, restores, and general mutation statement assembly.
- It centralizes constants such as the maximum number of records updated in bulk and insertion parameter prefixes.
- It supplies canonical errors for unknown objects, unknown columns, unsupported operations, invalid queries, and too-large update sets.
- It integrates named-parameter compilation and type-safe column expansion, mapping logical field names to physical Postgres columns including composite and array storage.

```mermaid
classDiagram
    class RepositoryError {
        +code() string
        +message() string
        +unknown_object(name)
        +unknown_column(column, table)
        +invalid_query(message)
        +too_many_records_to_update()
    }

    class TableShape {
        +column_name
        +field_name
        +field_type
        +columns
        +relations
        +deleted_at
    }

    class ColumnShape {
        +column_name
        +field_id
        +field_name
        +field_type
        +composite_parent
        +is_array
        +empty_string_default
    }

    class RelationShape {
        +field_name
        +field_id
        +relation_type
        +target_field
        +join_column
    }

    TableShape --> ColumnShape : "contains"
    TableShape --> RelationShape : "contains"
    RepositorySQLBuilder --> TableShape : "reads"
    RepositoryError <.. RepositorySQLBuilder : "throws"
```

**Diagram sources**
- [repository-mod.rs:30-97](file://rust/crates/server/src/query/repository/mod.rs#L30-L97)
- [table-shape.rs:40-160](file://rust/crates/server/src/query/repository/table_shape.rs#L40-L160)
- [repository-sql.rs:60-120](file://rust/crates/server/src/query/repository/sql.rs#L60-L120)

**Section sources**
- [repository-mod.rs:3-97](file://rust/crates/server/src/query/repository/mod.rs#L3-L97)
- [repository-sql.rs:60-260](file://rust/crates/server/src/query/repository/sql.rs#L60-L260)
- [table-shape.rs:40-160](file://rust/crates/server/src/query/repository/table_shape.rs#L40-L160)

### Projection System
Projection determines which columns are selected, ensuring efficient field selection:
- The runner receives `selected_field_names` and resolves column reads from the runner schema.
- If no projection is provided or `id` is not selected, the primary key is added to the read set to support cursor ordering and pagination tiebreakers.
- Result rows are aliased using a deterministic helper; long aliases are hashed to fit Postgres identifier limits.
- Nested relations carry their own selection lists and depth control.

This prevents selecting unnecessary JSONB blobs or large columns when only lightweight identifiers or summary fields are required.

**Section sources**
- [find-many.rs:140-220](file://rust/crates/server/src/query/runner/find_many.rs#L140-L220)
- [repository-sql.rs:90-110](file://rust/crates/server/src/query/repository/sql.rs#L90-L110)
- [entry-rest-parser.rs:90-140](file://rust/crates/server/src/query/entry/rest_parser.rs#L90-L140)

## Architecture Overview

```mermaid
graph LR
    Client["Client"] --> HTTP["HTTP Routes<br/>Axum Router"]
    HTTP --> GraphQLRoute["GraphQL Route"]
    HTTP --> RESTRoute["REST Route"]

    GraphQLRoute --> RequestContext["Auth Context + Workspace"]
    RESTRoute --> RequestContext

    RequestContext --> SchemaGen["Workspace Schema from Metadata"]
    SchemaGen --> Dispatcher["Root Resolver Dispatcher"]

    Dispatcher --> FindMany["FindMany"]
    Dispatcher --> FindOne["FindOne"]
    Dispatcher --> GroupBy["GroupBy"]
    Dispatcher --> Aggregate["Aggregate"]
    Dispatcher --> Search["Search"]
    Dispatcher --> Create["Create"]
    Dispatcher --> Update["Update"]
    Dispatcher --> Delete["Delete"]

    FindMany --> FilterCompiler["Filter → WHERE"]
    FindMany --> OrderHelper["Order Helper"]
    FindMany --> CursorHelper["Cursor Helper"]
    FindMany --> RepoSQL["Repository SQL"]

    RepoSQL --> PgPool["Postgres Pool"]
    RepoSQL --> ParamCompile["Named Parameter Compiler"]
```

**Diagram sources**
- [entry-graphql.rs:30-120](file://rust/crates/server/src/query/entry/graphql.rs#L30-L120)
- [entry-rest.rs:50-120](file://rust/crates/server/src/query/entry/rest.rs#L50-L120)
- [entry-schema.rs:30-120](file://rust/crates/server/src/query/entry/schema.rs#L30-L120)
- [find-many.rs:60-220](file://rust/crates/server/src/query/runner/find_many.rs#L60-L220)
- [compile.rs:60-160](file://rust/crates/server/src/query/compile.rs#L60-L160)

## Detailed Component Analysis

### GraphQL Data Plane Integration
The GraphQL route:
- Extracts `query`, `operationName`, and `variables`.
- Parses `application/graphql` raw bodies and standard JSON bodies.
- Enforces a maximum body size and rejects malformed payloads.
- Requires an authenticated user context; agent tokens are rejected at the record path.
- Disallows mixing core and workspace fields in a single request to keep workspace data isolated.
- Maps roots to finder, mutator, group-by, duplicate, and search runners.

Reference research documents note that the original Twenty platform separates a static metadata GraphQL schema from a generated workspace data schema and executes workspace queries through a direct-execution path. Nudge’s implementation mirrors this split by generating resolvers dynamically and delegating actual data work to typed runners instead of ad-hoc code resolvers.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Route as "GraphQL Route"
    participant Body as "Body Parser"
    participant Auth as "Authorization"
    participant Schema as "Workspace Schema"
    participant Runner as "Typed Runner"

    Client->>Route: HTTP POST
    Route->>Body: Read and decode payload
    Body-->>Route: Parsed GraphQL request
    Route->>Auth: Extract workspace and principal
    Auth-->>Route: AuthContext
    Route->>Schema: Lookup resolver by root name
    Schema-->>Route: ResolverMethod + object name
    Route->>Runner: Execute with arguments and selections
    Runner-->>Route: Typed result
    Route-->>Client: JSON response
```

**Diagram sources**
- [entry-graphql.rs:60-160](file://rust/crates/server/src/query/entry/graphql.rs#L60-L160)
- [entry-schema.rs:30-120](file://rust/crates/server/src/query/entry/schema.rs#L30-L120)
- [find-many.rs:60-140](file://rust/crates/server/src/query/runner/find_many.rs#L60-L140)

**Section sources**
- [entry-graphql.rs:60-200](file://rust/crates/server/src/query/entry/graphql.rs#L60-L200)
- [graphql-rest-api.md:120-220](file://rust/research/graphql-rest-api.md#L120-L220)
- [query-layer.md:40-120](file://rust/research/query-layer.md#L40-L120)

### REST Endpoint Mapping
The REST router maps `/rest/{*path}` to a flexible dispatcher:
- Path segments identify the target object, reserved methods, IDs, and batch/duplicate/group-by/merge operations.
- Common query parameters include `filter`, `fields`, `order_by`, `limit`, `depth`, `groupBy`, `aggregates`, cursors, delete options, and booleans.
- Errors are normalized into status-code-documented payloads with localized error strings and optional developer codes.

Reserved REST routing patterns documented in the research notes include create, create many, duplicates, find one/many, group-by, update, restore, merge, delete, and destroy.

```mermaid
flowchart TD
    PathReq["Request /rest/{path}?params"] --> ParsePath["Extract object, id, method"]
    ParsePath --> ValidateObject["Validate workspace metadata version"]
    ValidateObject --> ParseParams["Parse filter, order, limit, depth, groups"]
    ParseParams --> Dispatch{"Operation type"}
    Dispatch -->|Query| FindRunner["Find one or find many"]
    Dispatch -->|Aggregation| GroupByRunner["Group by + aggregates"]
    Dispatch -->|Mutation| MutRunner["Create/update/delete/restore/merge"]
    FindRunner --> Serialize["JSON serialize + headers"]
    GroupByRunner --> Serialize
    MutRunner --> Serialize
```

**Diagram sources**
- [entry-rest.rs:50-200](file://rust/crates/server/src/query/entry/rest.rs#L50-L200)
- [entry-rest-parser.rs:12-220](file://rust/crates/server/src/query/entry/rest_parser.rs#L12-L220)
- [graphql-rest-api.md:80-140](file://rust/research/graphql-rest-api.md#L80-L140)

**Section sources**
- [entry-rest.rs:50-200](file://rust/crates/server/src/query/entry/rest.rs#L50-L200)
- [graphql-rest-api.md:80-180](file://rust/research/graphql-rest-api.md#L80-L180)

### Complex Query Example Patterns
While specific client queries are not reproduced here, the following usage patterns are directly supported by the architecture:

- List companies with a filtered created-at date range, sorted by creation descending with nulls last, and paginated by cursor using `first`.
- Look up a company by UUID and select only `id`, `name`, and the first two related contacts.
- Find multiple deals grouped by stage with a count aggregate and a filter restricting won-stage probability above a threshold.
- Search contacts using a text field operator that compiles into Postgres text-search predicates.
- Perform a batch update using REST, subject to the bulk-update limit and repository validation.

These flows are implemented by combining REST parameter parsing, GraphQL argument mapping, typed filtering, cursor computation, table-shape projection, and runner SQL generation.

[No sources needed since this section summarizes patterns already analyzed above]

## Dependency Analysis

```mermaid
graph LR
    Compile["compile.rs"] --> RepositorySQL["repository/sql.rs"]
    FilterModel["filter/model.rs"] --> FilterSQL["filter/sql.rs"]
    FilterArg["filter/arg_processor.rs"] --> FilterSQL
    FilterSnapshot["filter/snapshot.rs"] --> FilterModel
    Cursor["cursor/mod.rs"] --> FindMany["runner/find_many.rs"]
    Order["order/mod.rs"] --> FindMany
    TableShape["repository/table_shape.rs"] --> RepositorySQL
    EntryGraphQL["entry/graphql.rs"] --> EntrySchema["entry/schema.rs"]
    EntryREST["entry/rest.rs"] --> EntryRESTParser["entry/rest_parser.rs"]
    FindMany --> FindMany
    EntrySchema --> FindMany
```

**Diagram sources**
- [compile.rs:10-180](file://rust/crates/server/src/query/compile.rs#L10-L180)
- [repository-sql.rs:60-260](file://rust/crates/server/src/query/repository/sql.rs#L60-L260)
- [filter-model.rs:40-220](file://rust/crates/server/src/query/filter/model.rs#L40-L220)
- [filter-sql.rs:20-200](file://rust/crates/server/src/query/filter/sql.rs#L20-L200)
- [filter-arg-processor.rs:12-220](file://rust/crates/server/src/query/filter/arg_processor.rs#L12-L220)
- [filter-snapshot.rs:12-60](file://rust/crates/server/src/query/filter/snapshot.rs#L12-L60)
- [cursor-mod.rs:20-240](file://rust/crates/server/src/query/cursor/mod.rs#L20-L240)
- [order-mod.rs:20-200](file://rust/crates/server/src/query/order/mod.rs#L20-L200)
- [table-shape.rs:40-160](file://rust/crates/server/src/query/repository/table_shape.rs#L40-L160)
- [entry-graphql.rs:60-160](file://rust/crates/server/src/query/entry/graphql.rs#L60-L160)
- [entry-rest.rs:50-200](file://rust/crates/server/src/query/entry/rest.rs#L50-L200)
- [entry-rest-parser.rs:12-220](file://rust/crates/server/src/query/entry/rest_parser.rs#L12-L220)

Cohesion and coupling observations:
- Filters are strongly cohesive around predicate construction, leaving SQL assembly concerns in `filter/sql.rs`.
- The cursor subsystem depends on ordering semantics, but not vice versa, making cursor logic reusable by other runners.
- Repository SQL depends on table shape metadata, keeping physical layout knowledge separate from higher-level query logic.
- Entry handlers depend on schema generation and runners but do not themselves compute WHERE clauses.

**Section sources**
- [query-mod.rs:3-75](file://rust/crates/server/src/query/mod.rs#L3-L75)

## Performance Considerations

### Query Caching Strategies
Known architectural caching layers relevant to query performance:
- The metadata layer caches flat workspace maps used by schema and filter resolution.
- The repository table shape construction includes a cache capacity constant, indicating that table metadata is cached rather than recomputed per request.
- The REST and GraphQL entry routes load flat metadata for workspace validation and resolver generation.

Recommended caching policy:
- Cache workspace metadata maps keyed by workspace ID until a metadata version change invalidates them.
- Cache table shapes keyed by workspace and object identity.
- Avoid caching query results that depend on mutable records unless accompanied by strong invalidation.

**Section sources**
- [table-shape.rs:20-40](file://rust/crates/server/src/query/repository/table_shape.rs#L20-L40)
- [entry-rest.rs:120-200](file://rust/crates/server/src/query/entry/rest.rs#L120-L200)
- [entry-graphql.rs:120-200](file://rust/crates/server/src/query/entry/graphql.rs#L120-L200)

### Rate Limiting Approaches
This repository documentation and code area focused on the record query layer do not implement rate limiting within these files. Observed limits include:
- Maximum GraphQL/REST body sizes.
- Maximum page sizes in REST.
- Bulk-update record cap.
- Maximum relation filter depth.
- Maximum cursor/page length implied by fetching `limit + 1` rows.

External rate-limiting should therefore be applied at the HTTP edge or reverse proxy, while internal guards continue to enforce payload size and record-count safety boundaries.

**Section sources**
- [entry-graphql.rs:50-80](file://rust/crates/server/src/query/entry/graphql.rs#L50-L80)
- [entry-rest.rs:60-80](file://rust/crates/server/src/query/entry/rest.rs#L60-L80)
- [repository-sql.rs:30-50](file://rust/crates/server/src/query/repository/sql.rs#L30-L50)
- [filter-arg-processor.rs:12-20](file://rust/crates/server/src/query/filter/arg_processor.rs#L12-L20)

### Database Execution Characteristics
- Filter rendering uses parameterized SQL to prevent injection and enable prepared-statement benefits.
- DateTime ranges apply an interval extension so inclusive upper bounds become half-open timestamp windows.
- UUID arrays are rendered with `ANY(ARRAY[:...param]::uuid[])` for efficient containment checks.
- Identifiers are safely escaped and aliased to avoid Postgres length collisions.
- Pagination fetches one extra row to detect `has_next_page` efficiently.

**Section sources**
- [filter-sql.rs:60-200](file://rust/crates/server/src/query/filter/sql.rs#L60-L200)
- [repository-sql.rs:60-120](file://rust/crates/server/src/query/repository/sql.rs#L60-L120)
- [find-many.rs:200-260](file://rust/crates/server/src/query/runner/find_many.rs#L200-L260)

## Troubleshooting Guide

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Malformed SQL or unterminated quotes | Custom query templates passed to parameter compiler contain literal quoting mistakes | Review templated SQL and use parameter placeholders |
| Missing parameter error | A named parameter was referenced but never supplied | Ensure all `:name` parameters exist and spreads supply arrays |
| Invalid parameter error | A spread parameter value is not an array | Convert inputs to arrays before calling parameter compilation |
| Invalid cursor | Bad encoding, wrong sort definition, or reused cursor from a different view | Recreate pagination from a stable `orderBy` or restart without a cursor |
| Record not found | Primary-key lookup returned no rows | Verify workspace permissions and existence |
| Too many records to update | Bulk mutation exceeds repository limit | Split updates into smaller batches |
| Unknown object | Wrong object name in REST path or GraphQL root | Confirm workspace metadata supports the object |
| Unsupported filter operator | Operator does not apply to the field’s metadata type | Choose an operator allowed for the field type |
| Empty array expected | Array-based operator such as `in` received no elements | Provide a non-empty array |
| Not one operator | A filter key declared more than one operator | Consolidate to one operator per key |
| Method not supported | REST path maps to an unsupported combination of verb and segment | Follow documented REST operations |

**Section sources**
- [compile.rs:14-50](file://rust/crates/server/src/query/compile.rs#L14-L50)
- [cursor-mod.rs:16-40](file://rust/crates/server/src/query/cursor/mod.rs#L16-L40)
- [repository-mod.rs:40-90](file://rust/crates/server/src/query/repository/mod.rs#L40-L90)
- [filter-model.rs:120-220](file://rust/crates/server/src/query/filter/model.rs#L120-L220)
- [entry-rest.rs:100-200](file://rust/crates/server/src/query/entry/rest.rs#L100-L200)

## Conclusion
Nudge’s unified query layer separates request routing, metadata-driven schema generation, typed filter compilation, cursor-safe pagination, repository SQL construction, and runner execution. This separation allows the GraphQL and REST APIs to share identical business logic while presenting different contracts. Dynamic schema generation means new objects and fields appear automatically in API roots, filters, projections, and table shape analysis. Security and performance rely on parameterized SQL, bounded recursion, restricted operators per field type, safe identifiers, pagination caps, and metadata-backed validation rather than unsanitized SQL concatenation.

For future maintenance:
- Add new operators by updating operator allowlists and SQL rendering.
- Extend sorting by adding casing and casting rules in the order helper.
- Introduce query result caching at the runner boundary if workload characteristics justify it.
- Keep external rate limiting separate from internal record-count safety limits.
- Validate filter expressions against metadata early to reject invalid graphs before expensive joins.

[No sources needed since this section summarizes findings]