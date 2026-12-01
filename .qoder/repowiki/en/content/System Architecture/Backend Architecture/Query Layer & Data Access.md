# Query Layer & Data Access

<cite>
**Referenced Files in This Document**
- [query-layer.md](file://rust/research/query-layer.md)
- [graphql-rest-api.md](file://rust/research/graphql-rest-api.md)
- [mod.rs](file://rust/crates/server/src/query/mod.rs)
- [compile.rs](file://rust/crates/server/src/query/compile.rs)
- [filter_mod.rs](file://rust/crates/server/src/query/filter/mod.rs)
- [arg_processor.rs](file://rust/crates/server/src/query/filter/arg_processor.rs)
- [model.rs](file://rust/crates/server/src/query/filter/model.rs)
- [snapshot.rs](file://rust/crates/server/src/query/filter/snapshot.rs)
- [sql.rs](file://rust/crates/server/src/query/filter/sql.rs)
- [cursor_mod.rs](file://rust/crates/server/src/query/cursor/mod.rs)
- [order_mod.rs](file://rust/crates/server/src/query/order/mod.rs)
- [repository_mod.rs](file://rust/crates/server/src/query/repository/mod.rs)
- [table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
- [runner_mod.rs](file://rust/crates/server/src/query/runner/mod.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [find_one.rs](file://rust/crates/server/src/query/runner/find_one.rs)
- [aggregate.rs](file://rust/crates/server/src/query/runner/aggregate.rs)
- [create.rs](file://rust/crates/server/src/query/runner/create.rs)
- [mutation.rs](file://rust/crates/server/src/query/runner/mutation.rs)
- [nested.rs](file://rust/crates/server/src/query/runner/nested.rs)
- [group_by.rs](file://rust/crates/server/src/query/runner/group_by.rs)
- [relation_nested.rs](file://rust/crates/server/src/query/runner/relation_nested.rs)
- [rls.rs](file://rust/crates/server/src/query/runner/rls.rs)
- [entry_graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [rest_parser.rs](file://rust/crates/server/src/query/entry/rest_parser.rs)
- [metadata_api.rs](file://rust/crates/server/src/metadata/api.rs)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Architecture Overview](#architecture-overview)
3. [Wire Entry Points: GraphQL and REST](#wire-entry-points-graphql-and-rest)
4. [Dynamic Schema Generation](#dynamic-schema-generation)
5. [Query Compilation Pipeline](#query-compilation-pipeline)
6. [Filter Expression Evaluation](#filter-expression-evaluation)
7. [Sorting, Ordering, and Cursor-Based Pagination](#sorting-ordering-and-cursor-based-pagination)
8. [Repository Pattern and Database Abstraction](#repository-pattern-and-database-abstraction)
9. [Aggregates, Grouping, Search, and Snapshots](#aggregates-grouping-search-and-snapshots)
10. [Mutation and Transaction Semantics](#mutation-and-transaction-semantics)
11. [Performance Optimization Strategies](#performance-optimization-strategies)
12. [Caching Model](#caching-model)
13. [Debugging Complex Nested Queries](#debugging-complex-nested-queries)
14. [Troubleshooting Guide](#troubleshooting-guide)
15. [Conclusion](#conclusion)

## Introduction

This document describes the Rust Nudge query layer built on top of the workspace metadata system. It covers how abstract GraphQL and REST queries are translated into optimized SQL through a compilation pipeline, how dynamic schemas drive resolvers for both mutations and read operations, and how repository abstractions encapsulate database access.

The Rust codebase is organized around the `query` crate under `server/src/query`. The research specifications under `rust/research` document the original Twenty ORM behavior that this implementation mirrors or intentionally deviates from. The server’s own `metadata::api` module provides the already-portable metadata-plane GraphQL entry point; the record plane lives inside `query`, with dedicated modules for filtering, ordering, pagination, repositories, runners, and cursor logic.

At a high level, a request enters either:

- The metadata-plane GraphQL endpoint at the `metadata` router, or
- A new record-data-plane GraphQL/REST surface whose entry points are defined under `query/entry`.

From there, user input becomes a typed operation argument tree, which the compiler translates into named parameters and positional SQL, then the repository runs the statement against PostgreSQL through `sqlx`.

**Section sources**
- [query-layer.md:1-120](file://rust/research/query-layer.md#L1-L120)
- [graphql-rest-api.md:1-40](file://rust/research/graphql-rest-api.md#L1-L40)
- [metadata_api.rs:1-60](file://rust/crates/server/src/metadata/api.rs#L1-L60)

## Architecture Overview

The query layer separates concerns along six axes:

| Layer | Primary responsibility | Main module path |
|---|---|---|
| Wire entrance | Parse HTTP payloads into GraphQL or REST representations | `query/entry` |
| Schema binding | Connect object names and fields to table shapes | `repository/table_shape.rs` |
| Filter construction | Turn filter expressions into WHERE fragments and bound values | `query/filter` |
| Ordering and pagination | Build ORDER BY clauses and cursor predicates | `query/order`, `query/cursor` |
| Query compilation | Rewrite `:param` and `:...param` syntax into safe positional `$n` parameters | `query/compile.rs` |
| Runner orchestration | Execute reads, aggregates, grouping, mutations, nested writes, and search | `query/runner` |

```mermaid
flowchart TD
    Client["Client App"] --> Gql["GraphQL Input"]
    Client --> Rest["REST Request"]
    Gql --> EntryGql["query/entry/graphql.rs"]
    Rest --> EntryRest["query/entry/rest_parser.rs"]
    EntryGql --> Args["Operation Arguments"]
    EntryRest --> Args
    Args --> Compile["query/compile.rs"]
    Args --> Filters["query/filter/*"]
    Args --> Order["query/order/mod.rs"]
    Args --> Pagination["query/cursor/mod.rs"]
    Compile --> Repo["query/repository/*"]
    Filters --> Repo
    Order --> Repo
    Pagination --> Repo
    Repo --> Runners["query/runner/*"]
    Runners --> PgPool["PostgreSQL via sqlx"]
```

**Diagram sources**
- [entry_graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [rest_parser.rs](file://rust/crates/server/src/query/entry/rest_parser.rs)
- [compile.rs:1-80](file://rust/crates/server/src/query/compile.rs#L1-L80)
- [filter_mod.rs:1-54](file://rust/crates/server/src/query/filter/mod.rs#L1-L54)
- [order_mod.rs](file://rust/crates/server/src/query/order/mod.rs)
- [cursor_mod.rs](file://rust/crates/server/src/query/cursor/mod.rs)
- [repository_mod.rs](file://rust/crates/server/src/query/repository/mod.rs)
- [runner_mod.rs:1-80](file://rust/crates/server/src/query/runner/mod.rs#L1-L80)

The runtime types exported by `query/mod.rs` make the public contract explicit: callers import aggregate functions, create helpers, find-many and find-one runners, group-by support, mutation helpers, actor context types, cursor primitives, order utilities, and repository components without importing every internal file.

**Section sources**
- [mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)
- [renderer architecture concept](#architecture-overview)

## Wire Entry Points: GraphQL and REST

### Metadata-plane GraphQL endpoint

The metadata-plane GraphQL endpoint is already implemented under `metadata::api`. Its router exposes GET and POST handlers over `/`. On GET it reads a URL-encoded `query` parameter and an optional `variables` JSON parameter. On POST it parses the body as a JSON request object with a maximum body size of 1 MiB, serializes it into the internal GraphQL request shape, selects the operation, and dispatches only metadata-compatible root fields. Non-metadata GraphQL requests receive a validation-style error rather than silently executing unknown workspace fields.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Router as "metadata::api::router"
    participant Handler as "GraphQL GET/POST handler"
    participant Parser as "parse_request / select_operation"
    participant Dispatcher as "handlers::dispatch_public"
    
    Client->>Handler: "GET /?query=...&variables=..."
    Handler->>Parser: "parse_request(body)"
    Parser-->>Handler: "ExecutionRequest"
    Handler->>Parser: "select_operation(request)"
    Parser-->>Handler: "Selected field + OperationKind"
    alt "Public metadata root field"
        Handler->>Dispatcher: "dispatch_public(state, field, variables)"
        Dispatcher-->>Client: "{ data }"
    else "Non-public or non-metadata root"
        Handler-->>Client: "{ errors: [{ message, locations, extensions }] }"
    end
```

**Diagram sources**
- [metadata_api.rs:80-200](file://rust/crates/server/src/metadata/api.rs#L80-L200)

The key boundary is in `execute_metadata_request`: only metadata root fields may execute directly. Workspace record queries are intentionally outside the current metadata-router path.

**Section sources**
- [metadata_api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)
- [query-layer.md:700-820](file://rust/research/query-layer.md#L700-L820)

### Record-plane entry points

The record data plane is exposed through the query crate's entry modules:

- `query/entry/graphql.rs`: GraphQL-oriented request interpretation.
- `query/entry/rest_parser.rs`: REST request parsing tied to workspace objects.
- `query/entry/schema.rs` and `query/entry/rest.rs` together define the mapping from workspace metadata to API inputs and outputs.

These modules transform wire-format input into the typed runner arguments (`FindManyArgs`, `CreateArgs`, `MergeManyArgs`, etc.). Their output should remain free of direct SQL construction so that security-sensitive parts live in the filter and compilation layers.

**Section sources**
- [graphql-rest-api.md:700-938](file://rust/research/graphql-rest-api.md#L700-L938)

## Dynamic Schema Generation

Two concepts of schema are distinct in this system:

1. **Metadata schema:** the object/field/index view definitions persisted in the workspace.
2. **API schema:** the generated GraphQL or REST interface derived from metadata for each workspace.

The query layer does not generate GraphQL SDL directly in its current Rust structure. Instead, it consumes the resolved runtime metadata representation—flat maps of objects and fields—through the repository and table-shape subsystem. The generated GraphQL API resolvers would refer to these same object names, and the runners validate that the requested object exists before building SQL.

The shared research spec defines the generator-originated naming strategy for GraphQL operations. For example, `findMany` uses the pluralized object name, `findOne` uses the singular, duplicate search uses `<Object>Duplicates`, creates use Pascalized singular forms, and update/delete variants follow the same source of truth.

```mermaid
classDiagram
    class ObjectMetadata {
        +id: string
        +universalIdentifier: string
        +nameSingular: string
        +namePlural: string
        +fields: Field[]
    }

    class FieldMetadata {
        +id: string
        +name: string
        +joinColumnName: string
        +kind: enum
        +options: map
        +subFields: FieldMetadata[]
    }

    class GeneratedResolverName {
        +findMany: pluralName
        +findOne: singularName
        +findDuplicates: singular + "Duplicates"
        +createOne: "create" + Pascal(singular)
        +updateOne: "update" + Pascal(singular)
        +deleteOne: "delete" + Pascal(singular)
        +restoreOne: "restore" + Pascal(singular)
        +groupBy: pluralName + "GroupBy"
    }

    ObjectMetadata --> FieldMetadata : "has many"
    GeneratedResolverName --> ObjectMetadata : "derived from metadata"
```

**Diagram sources**
- [graphql-rest-api.md:700-780](file://rust/research/graphql-rest-api.md#L700-L780)
- [repository_table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [model.rs](file://rust/crates/server/src/query/filter/model.rs)

For REST, resource paths use the plural form, and query parameters such as limit, filters, ordering, cursors, depth, projection, grouping, and aggregation are converted into runner arguments.

**Section sources**
- [graphql-rest-api.md:700-938](file://rust/research/graphql-rest-api.md#L700-L938)

## Query Compilation Pipeline

The compilation pipeline has two primary jobs:

1. **Parameter binding:** Translate the builder's named-parameter notation into positional parameters accepted by `sqlx`.
2. **Statement assembly:** Combine filter WHERE fragments, ordering expressions, cursor predicates, joins, projections, aggregations, and grouping into one final SQL text and value list.

### Named parameter compilation

`query/compile.rs` implements `compile_named_parameters`. It accepts:

- A SQL template containing `:parameterName` placeholders.
- Spread placeholders like `:...arrayParam`.
- A JSON-like parameter map.

It walks the SQL character-by-character, skipping quoted literals so that colons inside strings do not become parameters. It also treats `:` followed immediately by another `:` as a cast operator escape. For spread arrays:

- Empty arrays become the literal `NULL`.
- Non-empty arrays expand into comma-separated positional `$n` placeholders with indexed subparameters.

Errors fall into three categories:

| Error kind | When raised | Example meaning |
|---|---|---|
| `MissingParameter` | A referenced parameter name is absent | A required filter or join value was not supplied |
| `InvalidParameter` | A spread placeholder received a non-array | Likely a malformed REST/GraphQL filter argument |
| `MalformedSql` | An unterminated string or identifier quote was found during expansion | Template generation bug or unexpected input escaping |

```mermaid
flowchart TD
    Start(["compile_named_parameters(sql, parameters)"]) --> NextChar["Read next character"]
    NextChar --> IsQuote{"Inside a quoted literal?"}
    IsQuote -->|Yes| CopyQuoted["Copy until closing quote"] --> NextChar
    IsQuote -->|No| IsCast{"Character == ':' and next char == ':'"}
    IsCast -->|Yes| EmitCast["Emit '::'"] --> NextChar
    IsCast -->|No| IsColon{"Character == ':'"}
    IsColon -->|No| AppendChar["Append character"] --> NextChar
    IsColon -->|Yes| FindName["Read parameter name after ':' or ':...'"]
    FindName --> HasValue{"Parameter present?"}
    HasValue -->|No| MissingErr["Return MissingParameter"]
    HasValue -->|Yes| IsSpread{"Is '...spread'?"}
    IsSpread -->|Yes| ValidateArray{"Value is array?"}
    ValidateArray -->|No| InvalidErr["Return InvalidParameter"]
    ValidateArray -->|Yes| ExpandParams["Expand :arr__0, :arr__1, ..."] --> NextChar
    IsSpread -->|No| BindParam["Bind single parameter"] --> NextChar
    ExpandParams --> NextChar
    BindParam --> NextChar
    NextChar --> End("Return CompiledStatement{text, values}")
```

**Diagram sources**
- [compile.rs:1-200](file://rust/crates/server/src/query/compile.rs#L1-L200)

After templating, the compiled SQL and values are passed to the repository and ultimately executed through `sqlx`. Because parameters go through `serde_json::Value` binding rather than unsafe concatenation, string escaping is delegated to the driver where possible, while identifiers must be escaped separately using the filter and repository utilities.

**Section sources**
- [compile.rs:1-200](file://rust/crates/server/src/query/compile.rs#L1-L200)
- [query-layer.md:250-260](file://rust/research/query-layer.md#L250-L260)

## Filter Expression Evaluation

Filters are evaluated in multiple stages so that validation never reaches SQL unprocessed:

1. **Input validation and shape resolution** — identify the target field from the field name, join column name, or composite key.
2. **Operator eligibility** — reject operators that are not valid for the underlying metadata type.
3. **Null-equivalent normalization** — translate `null`, empty arrays, or other null semantics into their Postgres default null equivalents where relevant.
4. **WHERE fragment synthesis** — produce a `WhereClause`, possibly wrapped in logical groups.
5. **Compilation into safe SQL fragments** — emit parameter bindings and safe identifiers.

### Public interface

`query/filter/mod.rs` exposes a clean surface:

- Filter model and error types.
- Operator enums, suffix handling, compound operators, and relation join operators.
- Argument processor utilities such as operator selection, field-reference handling, identifier/literal escaping, and TSVector safety checks.
- Null-equivalent helpers for Postgres defaults.
- Snapshot matching for optimistic concurrency and audit scenarios.
- SQL expression builders for searching and WHERE composition.

| Module | Responsibility |
|---|---|
| `arg_processor.rs` | Operator selection, field-reference normalization, identifier escaping |
| `model.rs` | Abstract filter AST, operators, join operators, predicate trees |
| `null_equiv.rs` | Default null equivalence rules used by Postgres |
| `snapshot.rs` | Deterministic snapshot matchers for pre-mutation assertions |
| `sql.rs` | SQL fragment composition and search term formatting |

```mermaid
flowchart TD
    Input["Filter input (JSON / REST params)"] --> Parse["arg_processor.parse_field_reference_value"]
    Parse --> Resolve["Resolve field by name or join column"]
    Resolve --> Allowed{"Operator allowed for field type?"}
    Allowed -->|No| Reject["FilterError / INVALID_QUERY_INPUT"]
    Allowed -->|Yes| Normalize["Normalize null-equivalent values"]
    Normalize --> Expressions["Build WhereClause expressions"]
    Expressions --> Groups["Apply and/or/not nesting"]
    Groups --> Compile["compile_filter / render_where_clauses"]
    Compile --> Sql["Positional WHERE + $n parameters"]
```

**Diagram sources**
- [filter_mod.rs:1-54](file://rust/crates/server/src/query/filter/mod.rs#L1-L54)
- [model.rs](file://rust/crates/server/src/query/filter/model.rs)
- [arg_processor.rs](file://rust/crates/server/src/query/filter/arg_processor.rs)
- [snapshot.rs](file://rust/crates/server/src/query/filter/snapshot.rs)
- [sql.rs](file://rust/crates/server/src/query/filter/sql.rs)

### Operator classification

Allowed operators depend on field type and include equality, inequality, comparison, containment, set membership, null checks, text search, regex-style patterns, and field-to-field comparisons. Field-referenced comparisons compare column-to-column instead of embedding raw values into SQL, which keeps filter values out of identifiers.

Composite sub-fields add an extra validation layer because some relational and numeric operators cannot be applied uniformly across nested columns.

### Relation filters

Relation filters are supported by converting relation selections into either inline EXISTS tokens or normalized join conditions. To avoid duplicating parent rows when filtering through to-many relations, the design emits correlated EXISTS clauses instead of unconditional joins.

**Section sources**
- [filter_mod.rs:1-54](file://rust/crates/server/src/query/filter/mod.rs#L1-L54)
- [query-layer.md:730-938](file://rust/research/query-layer.md#L730-L938)

## Sorting, Ordering, and Cursor-Based Pagination

### Ordering

The order subsystem builds:

- `OrderByClause` entries describing direction and target.
- Safe column expressions for multi-level sorts.
- Case-insensitive sorting hints for text-like fields.
- Effective scan orders derived from metadata indexes when available.
- Null handling configuration per sort direction.

Key responsibilities:

- Converting abstract order definitions into stable, readable SQL fragments.
- Detecting when casting to text improves performance for heterogeneous text-like comparisons.
- Supporting reverse ordering for cursor continuation.
- Preserving deterministic tiebreaks so pagination remains stable.

### Cursor-based pagination

Cursor pagination is exposed through several exported symbols:

- `encode_cursor` and `decode_cursor` for stable binary/text cursors.
- `get_cursor`, `get_cursor_value_for_leaf`, and `build_cursor_data` for extracting leaf values.
- `build_cursor_page`, `get_page_info`, and `merge_cursor_conditions` for assembling page boundaries.
- `compute_cursor_arg_filter`, `build_cursor_leaf_where_condition`, and `encode_cursor_data` for integrating cursor constraints into query execution.
- `LeafKind` and `OrderDirection` to distinguish ascending, descending, forward, and backward navigation.

```mermaid
flowchart TD
    Start["Ordered dataset"] --> BuildCursor["encode_cursor(data)"]
    BuildCursor --> EncodeData["encode_cursor_leaf_values"]
    EncodeData --> PageNode["Page nodes with last_seen cursor"]
    PageNode --> PageInfo["PageInfo{startCursor,endCursor,hasNextPage,...}"]
    PageNode --> Continue["Client sends cursor"]
    Continue --> Decode["decode_cursor(cursor)"]
    Decode --> Compare["Compute leaf comparison against previous row"]
    Compare --> Condition["Build leaf WHERE condition"]
    Condition --> Merge["merge_cursor_conditions(existing_filter, cursor_filter)"]
    Merge --> NextPage["Execute limited ordered query"]
```

**Diagram sources**
- [cursor_mod.rs](file://rust/crates/server/src/query/cursor/mod.rs)

Pagination supports both `before`/`after` cursor semantics and `first`/`last` sizing, combined with existing filter and order constraints. Cursor values should be treated as opaque but deterministic and derived from the effective sort columns.

**Section sources**
- [order_mod.rs](file://rust/crates/server/src/query/order/mod.rs)
- [cursor_mod.rs](file://rust/crates/server/src/query/cursor/mod.rs)

## Repository Pattern and Database Abstraction

The repository layer abstracts database access behind a workspace-aware table shape rather than raw table names. Each workspace object resolves to a `TableShape` containing column metadata, relations, foreign-key relationships, computed columns, permissions state, and index information.

### Table shape

`repository/table_shape.rs` represents the compiled physical layout of a workspace object, including:

- Columns and their shapes.
- Indexes and searchable fields.
- Relations and join columns.
- Relationship cardinalities.
- Permissions and visibility flags.
- System vs user-owned distinction.

This mirrors the upstream `WorkspaceDataSource.getTableShape` behavior: table shape is cached across contexts and avoids rebuilding object models for every request.

### Repository API

The repository subsystem currently exposes:

- Table shape access.
- SQL helper utilities for generating parameterized statements.
- A conceptual bridge between metadata and `sqlx` execution.

```mermaid
classDiagram
    class TableShape {
        +objectName: string
        +columns: ColumnShape[]
        +relations: RelationShape[]
        +indexes: IndexShape[]
        +permissions: PermissionFlags
        +computedColumns: ComputedColumn[]
        +isSystem: boolean
        +isActive: boolean
    }

    class Repository {
        +getTableShape(object)
        +findBy(args)
        +findOne(args)
        +create(records)
        +update(input)
        +delete(ids)
        +runTransaction(work)
    }

    class StatementBuilder {
        +select(columns)
        +from(table)
        +where(conditions)
        +orderBy(orderClauses)
        +limitAndOffset()
        +cursorConditions()
        +compile()
    }

    Repository --> TableShape : "reads"
    Repository --> StatementBuilder : "assembles"
    StatementBuilder --> Compile : "converts to $n parameters"
```

**Diagram sources**
- [repository_mod.rs](file://rust/crates/server/src/query/repository/mod.rs)
- [table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
- [compile.rs:1-80](file://rust/crates/server/src/query/compile.rs#L1-L80)

The repository pattern centralizes permission enforcement, field masking, record stock checks, event emission hooks, soft-deleted row handling, position field backfilling, and transaction boundaries.

**Section sources**
- [repository_mod.rs](file://rust/crates/server/src/query/repository/mod.rs)
- [table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [sql.rs](file://rust/crates/server/src/query/repository/sql.rs)

## Aggregates, Grouping, Search, and Snapshots

### Aggregates

The runner exposes aggregate operations with a small type-driven interface:

- `AggregateOperation` enumerates available aggregations.
- `AggregateExpression` represents aggregated fields.
- `aggregate_result_name` computes stable result keys.
- `aggregate` orchestrates compute, SQL projection, and result collection.

Aggregates should return lightweight summary rows instead of full records. This matches the upstream expectation that aggregation endpoints provide dimension and count or numeric summaries.

### Grouping

The group-by runner introduces:

- `Granularity` for time-based, bucketed, or flat grouping.
- `GroupByDefinition` and `GroupByRow` for structured grouped results.
- `group_expression` for deriving dimension values.
- `DEFAULT_NUMBER_OF_GROUPS_LIMIT` for controlling expensive large-group results.

Grouping combines filter evaluation, ordering, projection, and SQL aggregation. It is particularly sensitive to index coverage and cardinality, so group-limit strategies belong in the runner policy layer.

### Search

Search has two levels in the reference design:

1. Per-field search against a `searchVector` column, emitting tsvector-based predicates such as prefix AND tsquery plus substring fallbacks.
2. Cross-object ranked search using ranking functions and cursor continuation.

In Nudge’s current split, the record DSL `search` vector functionality belongs to wave 4, while cross-object command-menu search is deferred. The filter SQL utilities expose `format_search_terms`, `assert_safe_ts_vector_expression`, and where-part assembly for that vector search.

### Snapshots

Snapshot logic allows pre- and post-operation comparison. `filter/snapshot.rs` exports snapshot matching helpers for:

- Single sub-field snapshots.
- Composite sub-field snapshots.
- Deterministic snapshot-to-record comparators.

Snapshots are commonly used for optimistic concurrency and audit assertions.

**Section sources**
- [runner_mod.rs:1-80](file://rust/crates/server/src/query/runner/mod.rs#L1-L80)
- [aggregate.rs](file://rust/crates/server/src/query/runner/aggregate.rs)
- [group_by.rs](file://rust/crates/server/src/query/runner/group_by.rs)
- [sql.rs](file://rust/crates/server/src/query/filter/sql.rs)
- [snapshot.rs](file://rust/crates/server/src/query/filter/snapshot.rs)

## Mutation and Transaction Semantics

### Mutation API

Mutations in this layer are exposed via:

- `run_mutation` and `run_mutation_with_snapshots` for generalized mutation routing.
- `run_mutation_one` and `run_mutation_one_with_snapshot` for single-record mutation guarantees.
- `require_filtered_mutation` to prevent accidental full-table updates.
- `FilteredMutationKind` for update, delete, restore, and related write categories.
- `MutationSnapshot` to capture pre-mutation state.
- `ActorContext` and `ActorSource` for injecting audit fields like `createdBy` and `updatedBy`.

### Create flow

The create runner handles:

- Batch creation and single-record creation.
- Validation against writable fields and metadata.
- Position field assignment where applicable.
- Relation connection or creation through `relation_nested`.
- Event emission and side effects outside pure SQL.

### Nested relation writes

Nested relation writes allow connecting, disconnecting, or creating related records. Key constraints include:

- Depth limits for recursive nested operations.
- Conflict detection if both raw join-column and nested relation input are provided.
- Wrapped transactions for nested creates.
- Caller-supplied nested record factories where needed.

### Transactions and real-time updates

Transactions wrap consistent reads, validations, writes, and side effects. Real-time updates in the reference design propagate through an event-emitting abstraction: changes trigger database events, which are emitted to an event stream and delivered to clients through Server-Sent Events. In Nudge, this is represented by:

- The `events` integration used by `metadata::api`.
- SSE-capable response types in `metadata::api::service` or the metadata GraphQL route.
- A potential future connector in the repository or runner for record-level change streams.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Runner as "runner::mutation"
    participant Validator as "Validation & permissions"
    participant Repo as "repository"
    participant Tx as "Database transaction"
    participant Events as "Event stream"
    
    Client->>Runner: "run_mutation(args)"
    Runner->>Validator: "require_filtered_mutation / actor stamping"
    Validator-->>Runner: "validated args"
    Runner->>Repo: "assemble SQL + bind parameters"
    Repo->>Tx: "BEGIN"
    Tx-->>Repo: "OK"
    Repo->>Tx: "UPDATE / INSERT / DELETE"
    Tx-->>Repo: "affected rows"
    Repo->>Events: "emit change events"
    Events-->>Client: "Server-Sent Events"
    Tx-->>Runner: "COMMIT"
    Runner-->>Client: "{ data, snapshots }"
```

**Diagram sources**
- [runner_mod.rs:1-120](file://rust/crates/server/src/query/runner/mod.rs#L1-L120)
- [create.rs](file://rust/crates/server/src/query/runner/create.rs)
- [mutation.rs](file://rust/crates/server/src/query/runner/mutation.rs)
- [relation_nested.rs](file://rust/crates/server/src/query/runner/relation_nested.rs)
- [metadata_api.rs:1-120](file://rust/crates/server/src/metadata/api.rs#L1-L120)

**Section sources**
- [query-layer.md:700-938](file://rust/research/query-layer.md#L700-L938)

## Performance Optimization Strategies

### Avoid N+1 relationship loading

To-many relationship data loading should prefer batch queries keyed by parent IDs rather than one query per row. The design should:

- Collect distinct foreign keys for one-to-many children.
- Batch-fetch targets in `IN (...)` queries.
- Distribute child rows back to parents in memory.
- Respect per-parent limits instead of loading all descendants.

### Use efficient cursor predicates

Cursor filters must reuse the existing sort expression and apply strict ordering. Random scans or full sorts on every page are unacceptable for large result sets.

### Prefer index-backed scan orders

The order subsystem should choose collation-safe sort expressions while preferring indexes when they exist. Repeated case-insensitive scans without proper indexes should be guarded by feature flags or warnings.

### Cap query complexity

Complexity limits protect expensive deeply nested GraphQL queries. The reference implementation tracks relation fields and caps complexity before executing queries. The Rust runner should enforce a similar constant to reject deeply chained relations too early.

### Limit group counts

Large group-by results can exhaust memory or slow aggregation. Enforce a hard cap such as `DEFAULT_NUMBER_OF_GROUPS_LIMIT` and return an informative error when exceeded.

### Cache table shapes and metadata

Table shape computation should be memoized per workspace metadata version. This avoids reconstructing column, relation, and permission structures on every request.

### Parameter reuse

Named parameter compilation deduplicates repeated references through the internal `position_by_parameter_name` map, ensuring `$1` appears once even if a filter condition references the same parameter multiple times.

### Defensive rate limiting at the runner boundary

Before invoking expensive runtimes such as search or group-by, apply rate limits derived from configured query budgets.

[No sources needed since this section summarizes general optimization guidance aligned with the repository]

## Caching Model

Three distinct cache tiers matter in the record query layer:

| Tier | What it caches | Typical scope |
|---|---|---|
| Table-shape cache | Compiled `TableShape` per workspace metadata snapshot | Process or workspace-scoped map |
| Metadata-flat-map cache | Flat object/field/index maps | `(workspaceId, metadataVersion)` |
| Connection pool | PostgreSQL connections | Process-wide |

The reference spec uses a `WeakMap`-based two-level cache keyed by flat field maps and object metadata to avoid re-resolving table shapes. Nudge’s equivalent should store table shapes behind a mutex-protected cache keyed by `(workspaceId, metadataVersion)`.

The metadata flat maps come from the workspace cache layer loaded in earlier waves. That cache keeps an in-process LRU with optional Redis synchronization and invalidation. Nudge’s `WorkspaceFlatMapsCache` must be invalidated whenever `metadataVersion` increments.

The connection pool is process-wide, per workspace through fully qualified schema routing rather than changing session search paths. Read-only replica pooling is mentioned as an extension.

```mermaid
flowchart LR
    Request["Workspace request"] --> MetaCache["WorkspaceFlatMapsCache(workspaceId, metadataVersion)"]
    MetaCache --> ShapeCache["TableShapeCache(workspaceId, metadataVersion)"]
    ShapeCache --> Repo["Repository.resolveTableShape"]
    Repo --> Pool["sqlx::PgPool(schema-qualified tables)"]
```

**Diagram sources**
- [table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [query-layer.md:201-260](file://rust/research/query-layer.md#L201-L260)

**Section sources**
- [query-layer.md:201-260](file://rust/research/query-layer.md#L201-L260)
- [repository_mod.rs](file://rust/crates/server/src/query/repository/mod.rs)

## Debugging Complex Nested Queries

### Recommended telemetry layers

A robust query-debugging stack should emit structured logs at these boundaries:

1. **Entry transformation** — the wire format being parsed and whether it came from GraphQL or REST.
2. **Argument rendering** — the validated operation arguments with sanitized secrets.
3. **Filter compilation** — the constructed filter tree, chosen operators, and null-equivalent normalization decisions.
4. **SQL rendering** — the final compiled SQL and the number of bound parameters.
5. **Execution timing** — duration, affected rows, and whether the plan hit a cursor seek or full sort.
6. **Side effects** — mutation kind, actor identity, event emission success, and rollback status.

### Diagnostics for common failures

| Symptom | First place to inspect | Likely cause |
|---|---|---|
| `UNKNOWN_OBJECT` | `RunnerError.unknown_object` | Workspace lacks the expected object or metadata is stale |
| `UNKNOWN_RELATION` | Relation lookup in nested runner | Incorrect field name or wrong cardinality assumption |
| `UNKNOWN_COLUMN` | Table shape column lookup | Metadata mismatch or renamed column not propagated |
| `INVALID_QUERY_INPUT` | Filter argument processor | Disallowed operator for the field type |
| Cursor breaks after sort change | `cursor/mod.rs` ordering merge | Sort expression changed between pages |
| Too much latency on list | Runner complexity check | Excessive nested relations or uncapped group-by |
| `TOO_COMPLEX_QUERY` | Base runner complexity validator | Deeply nested relations beyond threshold |

### Logging guardrails

- Do not log raw passwords, API keys, JWT contents, or filtered input that could contain secrets.
- Include workspace ID, user ID, resolver name, and metadata version correlation.
- Separate debug traces from production metrics.
- Never serialize entire large result sets into structured logs.
- Provide trace IDs that connect HTTP → GraphQL/REST → runner → SQL execution.

[No sources needed since this section provides operational guidance not tied to specific source lines]

## Troubleshooting Guide

### GraphQL validation errors

When a GraphQL request fails validation:

- Check that the body is valid JSON and within the size limit.
- Confirm the selected top-level field is allowed for the API surface.
- Verify the workspace metadata version is loaded.
- Confirm the root field is supported by the active router.

Relevant failure modes include method-not-handled errors, missing query parameters, malformed query bodies, and unresolved workspace roots.

**Section sources**
- [metadata_api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)

### Runtime runner errors

Common `RunnerError` codes include:

- `UNKNOWN_OBJECT`: requested object is missing.
- `UNKNOWN_RELATION`: field name is not a relation.
- `UNKNOWN_COLUMN`: field does not exist on the object.
- `UNKNOWN_SUB_FIELD`: composite field selector is invalid.
- `INVALID_QUERY_INPUT`: filter or order argument is malformed.
- `ARGS_CONFLICT`: mutually exclusive pagination or operation flags.
- `RECORD_NOT_FOUND`: single-record operation did not match.
- `PERMISSION_DENIED`: authorization blocked the operation.
- `INTERNAL_SERVER_ERROR`: generic database or infrastructure failure.

**Section sources**
- [runner_mod.rs:80-L200](file://rust/crates/server/src/query/runner/mod.rs#L80-L200)

### Parameter compilation errors

Use `ExecutorError` when tracing SQL construction issues:

- `MISSING_PARAMETER`: a filter or bind value was dropped before compilation.
- `INVALID_PARAMETER`: a spread parameter was not an array.
- `MALFORMED_SQL`: generated SQL contains an unterminated quote.

If you encounter malformed SQL, start by isolating the exact generated template, printing parameter keys, and confirming no raw user input reached an identifier context.

**Section sources**
- [compile.rs:1-L80](file://rust/crates/server/src/query/compile.rs#L1-L80)

### Pagination instability

If `hasNextPage` is incorrect:

- Verify that cursor leaf values derive from the effective sort expression.
- Confirm that reverse pagination flips direction consistently.
- Ensure NULL handling is stable across pages.
- Check that filters have not changed between pages.
- Confirm that the cursor merge adds the correct directional inequality.

**Section sources**
- [cursor_mod.rs](file://rust/crates/server/src/query/cursor/mod.rs)

## Conclusion

Nudge’s query layer follows a clear separation of responsibilities:

- **Entry modules** parse external APIs safely.
- **Metadata-driven table shapes** anchor every query in workspace schema.
- **Filters and orderings** are validated and rendered into positional parameters.
- **The compiler** rewrites named parameters into driver-safe placeholders.
- **Runners** encode the business semantics for reads, aggregates, grouping, search, mutations, nested writes, and transactions.
- **Repositories** encapsulate SQL generation, permissions, side effects, and connection usage.
- **Caches** minimize redundant metadata and table-shape work.

The most important design guarantees are deterministic cursor pagination, bounded query complexity, parameterized SQL, metadata-bound object and column resolution, and a runner error taxonomy that distinguishes client-input problems from infrastructure failures. Future waves should extend row-level security, private-record policies, advanced search, and real-time subscription delivery while preserving these boundaries.