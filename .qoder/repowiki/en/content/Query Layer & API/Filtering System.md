# Filtering System

<cite>
**Referenced Files in This Document **
- [query/mod.rs](file://rust/crates/server/src/query/mod.rs)
- [filter/mod.rs](file://rust/crates/server/src/metadata/query/filter/mod.rs)
- [filter/model.rs](file://rust/crates/server/src/metadata/query/filter/model.rs)
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)
- [filter/snapshot.rs](file://rust/crates/server/src/metadata/query/filter/snapshot.rs)
- [filter/sql.rs](file://rust/crates/server/src/metadata/query/filter/sql.rs)
- [compile.rs](file://rust/crates/server/src/metadata/query/compile.rs)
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
This document explains how high-level filter specifications are validated, translated, and compiled into PostgreSQL WHERE clauses within the server’s query layer. It focuses on the Filter model, supported operators, boolean combinations, null-equivalence handling for PostgreSQL defaults, field type validation, operator-per-type restrictions, reference-based comparisons, compilation to SQL, snapshot-based client-side filtering, tsvector full-text search integration, and maximum relation filter depth constraints. The goal is to make both implementation details and practical usage clear for developers working with record querying, views, APIs, or related system features.

## Project Structure
The filtering system lives under the query subsystem of the server Rust crate. Its main public surface is re-exported through a query module that also exposes runners, cursors, ordering, and visibility logic. The core filtering pipeline comprises:

- Model types representing filters, fields, values, and compiled filters.
- Argument processors that validate user-provided filter inputs against metadata (field types, options, relations).
- Null equivalence conversion that aligns missing input values with database default expressions.
- SQL clause generation that turns logical filters into PostgreSQL expressions while respecting field types and optimization strategies.
- Snapshot filtering for lightweight client-side evaluation of simple predicate expressions over loaded snapshots.
- Full-text search integration against tsvector columns via dedicated text-search filters.

```mermaid
graph TB
    Client["Caller<br/>Runner / API"] --> CompileFilter["Compile Filter Expression"]
    CompileFilter --> Validate["Validate Arguments<br/>Arg Processor"]
    Validate --> Normalize["Normalize Values<br/>Null Equivalence"]
    Normalize --> BuildSQL["Build SQL Clause<br/>Type-Safe Operators"]
    BuildSQL --> CompiledFilter["CompiledFilter"]
    SnapshotFilter["Snapshot Filter"] -->|Client-side evaluate| Clients["Frontend / Local Cache"]
```

**Diagram sources**
- [query/mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)
- [filter/mod.rs](file://rust/crates/server/src/metadata/query/filter/mod.rs)
- [filter/model.rs](file://rust/crates/server/src/metadata/query/filter/model.rs)
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)
- [filter/sql.rs](file://rust/crates/server/src/metadata/query/filter/sql.rs)
- [filter/snapshot.rs](file://rust/crates/server/src/metadata/query/filter/snapshot.rs)

**Section sources**
- [query/mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)

## Core Components
This section summarizes the principal abstractions involved in the filtering pipeline.

- Filter model: A tree of predicates built from unary/binary operators and relation-aware field references. Includes support for AND/OR/NOT combinations, field value comparisons, and text/full-text operations.
- Field and value typing: Each filter operand carries enough type information to select safe operators and generate correct SQL types. This avoids untyped string-to-type coercion at runtime when possible.
- Arg processor: Validates user-supplied filter arguments against the current schema, including allowed values for enums, ranges for numeric/date fields, option list membership, reference target validity, and presence of tsvector-capable search fields.
- Null equivalence converter: Replaces explicit null checks or absent values with appropriate `IS NOT NULL`, default-expression comparisons, or equivalent constructs used by the data model so filters remain correct under PostgreSQL defaults.
- SQL builder: Translates a validated filter tree into executable SQL fragments. It composes binary predicates safely, applies index-friendly operators, wraps function calls such as tsvector searches, and tracks bound parameters.

These components collectively ensure that only semantically valid, type-safe, and index-friendly predicates reach the database.

**Section sources**
- [filter/model.rs](file://rust/crates/server/src/metadata/query/filter/model.rs)
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)
- [filter/sql.rs](file://rust/crates/server/src/metadata/query/filter/sql.rs)

## Architecture Overview
At a high level, a caller submits a filter specification. The system validates inputs, normalizes them using null-equivalence semantics, compiles the filter into an internal form, and produces SQL suitable for execution by the query runner. Snapshot filtering bypasses SQL for simple predicates evaluated locally against in-memory records.

```mermaid
sequenceDiagram
    participant Caller as "Query Runner / API"
    participant FilterModel as "Filter Model"
    participant ArgProcessor as "Argument Validator"
    participant NullEquiv as "Null-Equivalence Converter"
    participant SQLBuilder as "SQL Clause Generator"
    participant Compiled as "CompiledFilter"
    participant DB as "PostgreSQL"

    Caller->>FilterModel: "Create filter expression"
    Caller->>ArgProcessor: "Validate inputs against field metadata"
    ArgProcessor-->>Caller: "Validated operands"
    Caller->>NullEquiv: "Normalize null/default semantics"
    NullEquiv-->>Caller: "Normalized expression"
    Caller->>SQLBuilder: "Generate SQL and parameters"
    SQLBuilder-->>Compiled: "Return CompiledFilter"
    Compiled-->>DB: "Execute parameterized SQL"
```

**Diagram sources**
- [query/mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)
- [filter/model.rs](file://rust/crates/server/src/metadata/query/filter/model.rs)
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)
- [filter/sql.rs](file://rust/crates/server/src/metadata/query/filter/sql.rs)

## Detailed Component Analysis

### Filter Model and Operator Semantics
The Filter model represents a typed predicate tree. Its primary concerns are:

- Data-type-specific comparisons: scalar comparisons such as equality, inequality, substring matching, prefix/suffix matching, comparison operators, membership tests, and nullability checks.
- Boolean combinations: grouping expressions through AND, OR, and NOT nodes.
- Relation-aware references: comparing fields across relationships where supported, typically enforced by metadata-driven validation rather than ad hoc linking in raw SQL.
- Text and full-text variants: plain text matches such as starts-with, contains, ends-with; and tsvector-powered search filters when present.

The exact set of operators depends on field types. Not every operator is valid for every column. For example:

- Equality and inequality apply to most scalars.
- Ordering comparisons such as less-than/greater-than require comparable types like numbers and timestamps.
- String-like pattern matching applies to text-compatible fields.
- Membership requires arrays or predefined option sets depending on field modeling.
- Nullability checks (`isNull`) are converted according to null-equivalence rules.

Boolean composition enables arbitrarily nested conditions, subject to a maximum relation filter depth constraint that prevents runaway joins or cross-table comparisons.

Practical examples include:

- Combining multiple property checks on a record: status equals a specific value AND created timestamp greater than a boundary.
- Negating a condition with NOT: not belongs to a given category.
- Grouping sub-conditions with OR: either starts with a prefix OR contains a token.
- Cross-field comparisons where two columns in the same table are compared for order or equality.
- Text full-text search when a tsvector-backed column is referenced.

**Section sources**
- [filter/model.rs](file://rust/crates/server/src/metadata/query/filter/model.rs)

### Field Type Validation Through Arg Processors
The arg processor enforces that filter inputs match the schema and their permitted domain. Key responsibilities include:

- Validating each filter’s data type against the corresponding field definition.
- Accepting only operators appropriate for the field’s type.
- Verifying literal values for correctness, including enum membership, range bounds, dates/times, network addresses where applicable, and option lists.
- Resolving relationship fields and ensuring the referenced target exists and is allowed by the query context.
- Detecting and routing full-text search fields to tsvector-enabled handlers when present.
- Emitting actionable errors when types do not line up or a requested operation is unsupported.

Typical error categories covered are:

- Wrong argument type for a field.
- Operator not available for the target data type.
- Missing required values in complex conditions.
- Unsupported text operation if a field does not support it.
- Invalid references between relations outside allowed depths.

By moving these validations early, later stages can rely on well-typed, normalized inputs instead of defensive runtime checks.

**Section sources**
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)

### Null Equivalence Handling for PostgreSQL Defaults
PostgreSQL models often use default expressions. A logically empty user input should not accidentally reject rows merely because the user did not provide a value. The null-equivalence layer maps missing or explicitly null input to database semantics:

- If a database column has a default expression, absence of a user value may be normalized to ignore that filter branch or compare directly to the computed default.
- Explicit `null` can be treated consistently with `IS NULL` semantics when null values are meaningful for that field.
- Default-preserving joins and comparisons avoid generating redundant or misleading predicates.

This normalization step occurs after argument validation and before SQL generation, ensuring operators receive canonical forms.

```mermaid
flowchart TD
    Start(["Input Value Present?"]) --> CheckDefault{"Column Has Default?"}
    CheckDefault -->|No| UseValue["Use Provided Value or Null"]
    CheckDefault -->|Yes| CheckProvided{"User Explicitly Sent Null?"}
    CheckProvided -->|Yes| IsNull["Treat as IS NULL"]
    CheckProvided -->|No| CompareDefault["Compare Against Default"]
    UseValue --> Next(["Normalized Operand"])
    IsNull --> Next
    CompareDefault --> Next
```

**Diagram sources**
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)

**Section sources**
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)

### Operator Restrictions Per Data Type
Each field type constrains the set of usable operators:

- Numeric and timestamp scalars support ordering comparisons, equality, inequality, and optionally range or interval checks.
- Text fields support equality, inequality, pattern matching, prefix/suffix matching, containment, and full-text search when enabled.
- Enumerations and option lists support membership, equality, inequality, and exclusion, depending on representation.
- Arrays may support overlap, containment, or length-related checks where relevant.
- Relationship fields allow referencing other records when traversals are permitted and constrained by relation depth limits.

The arg processor rejects invalid combinations and surfaces precise diagnostic messages. The SQL builder then selects optimized PostgreSQL operators, such as B-tree-friendly comparisons, index-friendly prefixes, or tsvector functions.

**Section sources**
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)

### Field Reference Comparisons
Field reference comparisons enable evaluating predicates that compare one field to another field, rather than a constant value. The compiler must ensure that:

- Both sides refer to columns in compatible tables and have compatible types.
- No unintended cross-table joins arise unless explicitly modeled by a relation traversal.
- Index availability and ordering requirements are respected.

These checks are primarily performed during argument validation and compile time, keeping runtime SQL generation simpler and safer.

**Section sources**
- [filter/model.rs](file://rust/crates/server/src/metadata/query/filter/model.rs)
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)

### Compilation to CompiledFilter and SQL Generation
Compilation transforms a validated filter into a `CompiledFilter`. The key goals are:

- Producing immutable, parameter-bound SQL strings ready for execution.
- Tracking binding parameters separately to avoid string interpolation risks.
- Composing boolean combinations efficiently.
- Applying normalization from the null-equivalence stage.
- Wrapping tsvector search expressions where appropriate.
- Preserving sufficient metadata so downstream runners can optimize query plans, merge conditions with cursor pagination, and enforce visibility rules.

The SQL builder walks the filter tree recursively and emits well-formed PostgreSQL expressions. Boolean operators compose with parentheses and precedence handled explicitly. Leaf comparisons dispatch to per-type helpers that choose optimal operators.

```mermaid
classDiagram
    class Filter {
        +operators
        +boolean_combinations
        +field_references
    }

    class ArgProcessor {
        +validate_inputs()
        +check_operator_availability()
        +resolve_field_types()
    }

    class NullEquivalence {
        +normalize_missing_values()
        +handle_defaults()
    }

    class SQLBuilder {
        +build_expressions()
        +compose_boolean_nodes()
        +bind_parameters()
    }

    class CompiledFilter {
        +sql_fragment
        +parameters
    }

    Filter --> ArgProcessor : "validated by"
    Filter --> NullEquivalence : "normalized by"
    ArgProcessor --> SQLBuilder : "provides typed leaves"
    NullEquivalence --> SQLBuilder : "provides normalized values"
    SQLBuilder --> CompiledFilter : "produces"
```

**Diagram sources**
- [filter/model.rs](file://rust/crates/server/src/metadata/query/filter/model.rs)
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)
- [filter/sql.rs](file://rust/crates/server/src/metadata/query/filter/sql.rs)
- [filter/mod.rs](file://rust/crates/server/src/metadata/query/filter/mod.rs)

**Section sources**
- [filter/sql.rs](file://rust/crates/server/src/metadata/query/filter/sql.rs)
- [compile.rs](file://rust/crates/server/src/metadata/query/compile.rs)

### Optimization Strategies
Several optimizations improve performance:

- Early pruning of trivially true/false branches after validation and normalization.
- Preferring index-friendly patterns, such as starting with a prefix rather than arbitrary substring scans.
- Avoiding unnecessary casts or type coercions by retaining strong types in filters.
- Minimizing repeated parameters and combining adjacent leaf predicates where possible.
- Using full-text search against tsvector indexes instead of scanning all rows with text functions.
- Enforcing a maximum relation depth limit to prevent overly deep traversals that degrade plan quality.

These strategies are implemented within argument processing, null-equivalence normalization, and the SQL builder.

**Section sources**
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)
- [filter/sql.rs](file://rust/crates/server/src/metadata/query/filter/sql.rs)

### Snapshot-Based Client-Side Filtering
For preloaded records, the system can evaluate simple filter expressions against in-memory snapshots without issuing additional SQL. This is useful for:

- Instant feedback in the user interface as users type or toggle filters.
- Reducing round trips for read-only, local views.
- Supporting offline or partially cached scenarios where full server queries are unavailable.

The snapshot evaluator translates a simplified subset of the filter model into JavaScript-side predicates. It supports:

- Boolean combinations.
- Scalar comparisons and pattern matching where feasible.
- Text matches when the underlying snapshot includes text fields.
- Basic null-equivalent behavior aligned with server-side defaults.

Complex relational queries, expensive functions, and certain operator forms are intentionally not executed on snapshots and fall back to server-side evaluation.

```mermaid
flowchart TD
    Client["UI Updates Filter UI"] --> LocalEval["Evaluate Simple Predicates Locally"]
    LocalEval --> UpdateUI["Update Table View"]
    LocalEval --> ServerFallback{"Expression Too Complex?"}
    ServerFallback -->|Yes| ServerQuery["Run Server-Side Filter"]
    ServerFallback -->|No| Skip["Skip Round Trip"]
    ServerQuery --> UpdateUI
```

**Diagram sources**
- [filter/snapshot.rs](file://rust/crates/server/src/metadata/query/filter/snapshot.rs)

**Section sources**
- [filter/snapshot.rs](file://rust/crates/server/src/metadata/query/filter/snapshot.rs)

### tsvector Full-Text Search Integration
When a field is backed by a tsvector column, full-text search filters delegate to PostgreSQL’s indexing infrastructure. The pipeline ensures:

- The query specifies a recognized full-text operation and a text-like search term.
- The target field is declared and indexed for tsvector usage.
- Generated SQL invokes appropriate search functions that leverage GIN/GiST or similar indexes.
- Plain-text operators such as starts-with remain regular column operators where index coverage allows.

This keeps heavy full-text work delegated to the database while preserving uniform filter composition semantics.

**Section sources**
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)
- [filter/sql.rs](file://rust/crates/server/src/metadata/query/filter/sql.rs)

### Maximum Relation Filter Depth Constraints
Cross-table relation references are subject to a maximum depth limit. This prevents:

- Deep joins that cause query planner instability.
- Expensive fan-out scenarios across large relation graphs.
- Accidental exposure of unrelated tables beyond intended scope.

During validation, any attempt to reference a field deeper than permitted is rejected with a descriptive error. Valid relation chains remain shallow enough to map efficiently to joined WHERE conditions.

**Section sources**
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)

## Dependency Analysis
The filter subsystem integrates tightly with the surrounding query pipeline.

```mermaid
graph LR
    QueryMod["query::mod"] --> FilterMod["filter::mod"]
    FilterMod --> FilterModel["filter::model"]
    FilterMod --> ArgProc["filter::arg_processor"]
    FilterMod --> NullEquiv["filter::null_equiv"]
    FilterMod --> SQLGen["filter::sql"]
    FilterMod --> Snapshot["filter::snapshot"]
    QueryMod --> Compile["compile"]
```

**Diagram sources**
- [query/mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)
- [filter/mod.rs](file://rust/crates/server/src/metadata/query/filter/mod.rs)
- [compile.rs](file://rust/crates/server/src/metadata/query/compile.rs)

Coupling characteristics:

- The filter module owns its own DSL-style models and translation logic but relies on shared compile utilities and runner-facing types exposed by the query module.
- The argument processor depends on schema and metadata context to validate field types and allowed operators.
- Null equivalence depends on default-value metadata and cannot fully resolve without awareness of database defaults.
- SQL generation consumes normalized, typed nodes and delegates to per-type helper code paths.
- Snapshot evaluation implements a lightweight interpreter that mirrors a constrained subset of server-side predicates for fast local updates.

Potential circular dependencies are minimized by separating model definitions, validation, normalization, and SQL generation into distinct files.

**Section sources**
- [query/mod.rs:1-75](file://rust/crates/server/src/query/mod.rs#L1-L75)
- [filter/mod.rs](file://rust/crates/server/src/metadata/query/filter/mod.rs)

## Performance Considerations
To keep filtering fast and predictable:

- Prefer operators that align with database indexes. Prefix and containment checks are generally cheaper than generic pattern matches on large text columns.
- Use full-text search operators on tsvector-backed columns for natural language searches.
- Avoid unnecessarily broad OR groups that can reduce index selectivity.
- Combine constraints on selective fields first, especially those covering primary keys, foreign keys, or commonly filtered business columns.
- Keep relation traversal depth low. When complex joins become necessary, consider view materialization or precomputed aggregation instead of deep runtime joins.
- Leverage snapshot evaluation for lightweight UI interactions while deferring heavy computations to the server.

These considerations apply equally to client-side snapshot filtering and server-side SQL generation.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide
Common issues and how to diagnose them:

- Unsupported operator for a field
  - Cause: Requested an operator not available for the target type.
  - Action: Narrow the operator to ones allowed by the field’s type, or coerce input at a higher layer to a supported type.

- Unexpected rows excluded despite “no value”
  - Cause: The absence of a value was interpreted differently from the database default.
  - Action: Review null-equivalence settings and whether the field uses defaults; adjust the filter to match the intended semantic behavior.

- Slow text search results
  - Cause: Using generic string functions instead of tsvector indexing, or searching a non-indexed column.
  - Action: Switch to tsvector-based full-text filters where available and verify that the backing index exists.

- Relation cross-filter errors
  - Cause: Attempted to compare or traverse beyond the allowed relation depth.
  - Action: Simplify the filter, split the query, or redesign the view to expose derived values at shallower levels.

- Client-side filtering behaves differently from server results
  - Cause: Snapshot evaluation only supports a subset of filters.
  - Action: Confirm the predicate is supported locally; otherwise expect server fallback.

**Section sources**
- [filter/arg_processor.rs](file://rust/crates/server/src/metadata/query/filter/arg_processor.rs)
- [filter/null_equiv.rs](file://rust/crates/server/src/metadata/query/filter/null_equiv.rs)
- [filter/snapshot.rs](file://rust/crates/server/src/metadata/query/filter/snapshot.rs)

## Conclusion
The filtering system in the Nudge query layer is a type-driven, metadata-aware pipeline that converts expressive high-level filters into safe, optimized PostgreSQL WHERE clauses. It separates concerns into validation, normalization, SQL compilation, and optional snapshot evaluation, enabling both responsive client-side interfaces and reliable server-side query execution. Correct use of null equivalence, operator selection, tsvector search, and relation depth constraints is essential for correctness and performance.

[No sources needed since this section summarizes without analyzing specific files]