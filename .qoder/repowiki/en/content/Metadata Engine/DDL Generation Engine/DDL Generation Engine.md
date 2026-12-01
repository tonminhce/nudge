# DDL Generation Engine

<cite>
**Referenced Files in This Document**
- [workspace_migrations/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/mod.rs)
- [workspace_migrations/runner.rs](file://rust/crates/server/src/metadata/workspace_migrations/runner.rs)
- [workspace_migrations/column_defs.rs](file://rust/crates/server/src/metadata/workspace_migrations/column_defs.rs)
- [workspace_migrations/tsvector.rs](file://rust/crates/server/src/metadata/workspace_migrations/tsvector.rs)
- [workspace_migrations/ddl/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/mod.rs)
- [workspace_migrations/ddl/table.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/table.rs)
- [workspace_migrations/ddl/column.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/column.rs)
- [workspace_migrations/ddl/index.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/index.rs)
- [workspace_migrations/ddl/foreign_key.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/foreign_key.rs)
- [workspace_migrations/ddl/enum_types.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/enum_types.rs)
- [workspace_migrations/ddl/error.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/error.rs)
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
This document explains the DDL generation engine responsible for converting application metadata definitions into executable PostgreSQL schema migration statements. It focuses on how the engine produces SQL for table creation, column definition, index creation, enum type management, and foreign key constraints. The documentation also covers Rust data types, TypeScript-oriented metadata concepts, error handling paths, performance characteristics, and concrete examples of expected DDL output.

The engine lives under `rust/crates/server/src/metadata/workspace_migrations` and separates concerns across:
- Schema orchestration (workspace migrations),
- Column and array mapping,
- Text search vector support,
- DSQL statement builders,
- Error definitions.

## Project Structure
At a high level, the DDL pipeline has two major parts:

- **Workspace migration layer:** Reads metadata, computes required migrations, runs them through a worker/runner, and exposes lifecycle hooks.
- **DDL generation layer:** Converts typed metadata descriptors into PostgreSQL DDL strings such as `CREATE TABLE`, `ALTER TABLE`, `CREATE INDEX`, and enum-related statements.

```mermaid
graph TB
    Metadata["Metadata Definitions"] --> Orchestration["Workspace Migration<br/>Orchestrator"]
    Orchestration --> Runner["Migration Runner"]
    Runner --> Workspace["Workspace Migrations Module"]
    Workspace --> ColumnDefs["Column Definitions & Arrays"]
    Workspace --> EnumTypes["Enum Type Generator"]
    Workspace --> TSVector["Text Search Vector Manager"]
    Workspace --> DDLBuilder["DDL Statement Builder"]
    DDLBuilder --> CreateTable["Create / Alter Table"]
    DDLBuilder --> CreateIndex["Create Index"]
    DDLBuilder --> ForeignKey["Foreign Key Constraint"]
    DDLBuilder --> EnumStatements["Enum Type Statements"]
    Workspace --> Error["DDL Error Model"]
```

**Diagram sources**
- [workspace_migrations/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/mod.rs)
- [workspace_migrations/runner.rs](file://rust/crates/server/src/metadata/workspace_migrations/runner.rs)
- [column_defs.rs](file://rust/crates/server/src/metadata/workspace_migrations/column_defs.rs)
- [tsvector.rs](file://rust/crates/server/src/metadata/workspace_migrations/tsvector.rs)
- [ddl/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/mod.rs)
- [ddl/table.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/table.rs)
- [ddl/column.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/column.rs)
- [ddl/index.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/index.rs)
- [ddl/foreign_key.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/foreign_key.rs)
- [ddl/enum_types.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/enum_types.rs)
- [ddl/error.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/error.rs)

**Section sources**
- [workspace_migrations/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/mod.rs)
- [workspace_migrations/runner.rs](file://rust/crates/server/src/metadata/workspace_migrations/runner.rs)

## Core Components
The DDL engine is composed of modular components, each with a focused responsibility:

| Component | Responsibility | Primary Output |
|---|---|---|
| Workspace migrations orchestrator | Creates, stages, and coordinates migrations between workspace state and database schema | Migration jobs and lifecycle hooks |
| Migration runner | Executes migrations sequentially or in managed batches | Database mutation results and error propagation |
| Column definitions | Maps field options, arrays, nullability, defaults, sizes, and types to PostgreSQL column SQL | Column clauses for `CREATE TABLE` and `ALTER TABLE` |
| Enum type generator | Generates PostgreSQL enum types from field options | `CREATE TYPE` and related statements |
| Text search vector manager | Builds and manages text-searchable TSV columns and related indices | Trigger-based full-text search setup |
| DDL builders | Produce complete DDL statements (`CREATE TABLE`, `ALTER TABLE`, indexes, foreign keys, enums) | Executable PostgreSQL statements |
| Error model | Encodes validation failures and invalid schemas | User-facing and diagnostic errors |

**Section sources**
- [workspace_migrations/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/mod.rs)
- [workspace_migrations/runner.rs](file://rust/crates/server/src/metadata/workspace_migrations/runner.rs)
- [column_defs.rs](file://rust/crates/server/src/metadata/workspace_migrations/column_defs.rs)
- [ddl/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/mod.rs)

## Architecture Overview
The DDL generation pipeline converts structured metadata into incremental schema changes. The flow starts with metadata describing tables, fields, relations, and view-level properties. That metadata is analyzed by the workspace migrations module to decide which DDL operations are required. Each operation is then built by a specialized DDL builder and assembled into a migration plan that can be executed against PostgreSQL.

```mermaid
sequenceDiagram
    participant Meta as "Metadata Input"
    participant WS as "Workspace Migrations"
    participant DDL as "DDL Builder"
    participant EnumGen as "Enum Type Generator"
    participant Cols as "Column Definitions"
    participant DB as "PostgreSQL"

    Meta->>WS: Provide table and field definitions
    WS->>EnumGen: Resolve enum options and unique labels
    EnumGen-->>WS: Enum names and values
    WS->>Cols: Translate field metadata to column specs
    Cols-->>WS: Column type and constraints
    WS->>DDL: Request CREATE TABLE / ALTER TABLE statements
    DDL-->>WS: DDL statement list
    WS->>DB: Execute migration transactions
    DB-->>WS: Success or error
```

**Diagram sources**
- [workspace_migrations/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/mod.rs)
- [workspace_migrations/runner.rs](file://rust/crates/server/src/metadata/workspace_migrations/runner.rs)
- [workspace_migrations/ddl/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/mod.rs)
- [workspace_migrations/ddl/enum_types.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/enum_types.rs)
- [workspace_migrations/ddl/column.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/column.rs)

## Detailed Component Analysis

### Workspace Migrations and Runner
The workspace migrations module defines the boundary between higher-level schema planning and low-level DDL execution. It is responsible for coordinating:
- Creation of new migration work units.
- Mapping metadata to required schema changes.
- Invoking the runner to apply those changes.
- Exposing workspace-specific hooks such as pre/post migration behaviors.

The runner handles the actual execution semantics, including transaction boundaries, ordering, error aggregation, and retry strategies where applicable. Together, these modules separate “what” schema changes are needed from “how” they are applied.

**Section sources**
- [workspace_migrations/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/mod.rs)
- [workspace_migrations/runner.rs](file://rust/crates/server/src/metadata/workspace_migrations/runner.rs)

### Column Definitions and Type Mapping
Column definitions translate field-level metadata into precise PostgreSQL column specifications. This includes:
- Nullability.
- Default values.
- Numeric precision and scale.
- String length constraints.
- Array support.
- Enum-based columns.
- Boolean, integer, numeric, date/time-like representations used by the application’s metadata model.

#### Rust-to-PostgreSQL Type Map
Rust metadata models represent fields using Rust-native primitives. The DDL engine maps these to PostgreSQL-compatible column types based on the semantic meaning captured in the metadata, not merely raw Rust type names. Typical mappings include:

| Rust/Metadata Concept | PostgreSQL Type Behavior |
|---|---|
| Boolean field | Uses PostgreSQL `boolean` when the metadata indicates a simple true/false choice. |
| 64-bit integer | Maps to a PostgreSQL numeric integer representation suitable for large identifiers and counters. |
| Decimal or monetary value | Uses PostgreSQL decimal-style types with explicit precision and scale derived from metadata configuration. |
| Text field | Uses a constrained or unconstrained string type depending on whether a maximum length is specified. |
| Date or time field | Uses PostgreSQL timestamp/date family types according to precision requirements. |
| Enum option field | Uses a custom PostgreSQL enum type created by the enum generator. |
| Array option | Generates PostgreSQL array columns whose element type corresponds to the base element. |

The exact mapping logic reads metadata attributes rather than emitting a naive Rust-type-based translation. For example, an array option triggers an array column definition whose element type follows the same column rules as a single-value field but wrapped as a PostgreSQL array.

**Section sources**
- [column_defs.rs](file://rust/crates/server/src/metadata/workspace_migrations/column_defs.rs)
- [ddl/column.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/column.rs)

#### Array Support
Arrays are supported as a first-class option in field metadata. When present, the engine wraps the corresponding column element type in a PostgreSQL array column. The default behavior aligns the empty-array convention with typical application semantics while preserving nullability rules defined in the schema model.

Key implications:
- An array field is still subject to nullability and presence checks performed before DDL generation.
- The generated column uses PostgreSQL array syntax with the correctly mapped element type.
- Indexing on array columns may require special indexing strategies if queried directly; however, most application access goes through the normal relational path unless full-text or other specialized search is configured.

**Section sources**
- [column_defs.rs](file://rust/crates/server/src/metadata/workspace_migrations/column_defs.rs)
- [ddl/column.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/column.rs)

### Enum Type Generation and Management
Enum type generation centralizes all enum declarations derived from field options. Instead of storing freeform strings in regular columns, enum-backed fields use a dedicated PostgreSQL `CREATE TYPE` statement and then reference that type in the column definition.

Important aspects include:
- **Uniqueness:** Enum label names must resolve to unambiguous identifiers so that generated type names remain stable.
- **Lifecycle:** Enum types are created before columns that depend on them.
- **Stability:** Existing enum types are preserved unless metadata explicitly requires a schema-changing update.
- **Constraint enforcement:** Columns referencing enum types inherit database-level constraint behavior, preventing arbitrary strings from being stored.

#### Enum Generation Flow
```mermaid
flowchart TD
    Start(["Metadata with Field Options"]) --> Collect["Collect Unique Enum Labels"]
    Collect --> Dedupe["Deduplicate and Normalize Labels"]
    Dedupe --> TypeName["Generate Stable Enum Type Name"]
    TypeName --> HasType{"Database Already Has Type?"}
    HasType -->|No| CreateEnum["Generate CREATE TYPE Statement"]
    HasType -->|Yes| SkipEnum["Skip Type Recreation"]
    CreateEnum --> ApplyType["Use Enum Type in Column Definition"]
    SkipEnum --> ApplyType
    ApplyType --> End(["Column Ready"])
```

**Diagram sources**
- [workspace_migrations/ddl/enum_types.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/enum_types.rs)
- [workspace_migrations/ddl/column.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/column.rs)

**Section sources**
- [ddl/enum_types.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/enum_types.rs)

### Table Definition Strategy
Tables are modeled as collections of columns plus primary keys, uniqueness rules, timestamps, and other table-level characteristics. The table DDL generator:
- Validates that at least one primary key column exists.
- Emits column definitions in a deterministic order to make migrations reproducible.
- Applies default primary key column naming conventions.
- Handles auto-incrementing identifier columns when the metadata indicates surrogate IDs.
- Optionally creates timestamp columns used for tracking record creation and modification.

```mermaid
flowchart TD
    Entry(["Table Metadata"]) --> ValidateColumns["Validate Columns and Keys"]
    ValidateColumns --> DeterminePK["Determine Primary Key Strategy"]
    DeterminePK --> BuildColumns["Build Column Definitions"]
    BuildColumns --> MaybeTimestamps["Add Timestamp Columns"]
    MaybeTimestamps --> EmitCreate["Emit CREATE TABLE"]
    EmitCreate --> PostCreate["Run Post-Creation Steps"]
    PostCreate --> Exit(["Generated Table DDL"])
```

**Diagram sources**
- [workspace_migrations/ddl/table.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/table.rs)

**Section sources**
- [ddl/table.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/table.rs)

### Constraint Application and Foreign Keys
Constraints are attached either inline with column definitions or as table-level constraints. Foreign keys express relationships between tables and are materialized with PostgreSQL constraint objects.

Key behaviors:
- Foreign key columns are validated before DDL emission.
- Referenced tables and columns must exist or be part of the same migration batch, depending on the executor’s policy.
- Deletion and update rules may influence how cascading or restrictive behavior is represented in DDL.
- Duplicate or invalid foreign keys trigger errors early during DDL construction rather than failing silently.

#### Foreign Key Sequence
```mermaid
sequenceDiagram
    participant Schema as "Schema Planner"
    participant FK as "Foreign Key Builder"
    participant DB as "PostgreSQL"

    Schema->>FK: Reference target table and columns
    FK->>FK: Validate column compatibility
    FK->>FK: Generate constraint clause
    FK-->>Schema: Complete foreign key SQL
    Schema->>DB: Attach constraint via ALTER TABLE or CREATE TABLE
    DB-->>Schema: Result or error
```

**Diagram sources**
- [workspace_migrations/ddl/foreign_key.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/foreign_key.rs)
- [workspace_migrations/ddl/table.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/table.rs)

**Section sources**
- [ddl/foreign_key.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/foreign_key.rs)

### Index Creation Patterns
Indexes are constructed for query performance, uniqueness, and sort order optimization. The engine supports standard B-tree indexes and may expose additional index configuration through metadata.

Typical patterns:
- **Primary key indexes:** Created automatically for declared primary key columns.
- **Unique indexes:** Generated when metadata enforces uniqueness beyond primary keys.
- **Search indexes:** Combined with text search vectors when full-text queries are required.
- **Explicit index declarations:** Applied when metadata explicitly requests named or specialized index behavior.

#### Index Decision Flow
```mermaid
flowchart TD
    Start(["Field or Schema Index Metadata"]) --> CheckExisting["Check Existing Constraints or Indices"]
    CheckExisting --> Decide["Decide Index Type"]
    Decide -->|Primary Key| PKIndex["Primary Key Index"]
    Decide -->|Unique| UniqueIndex["Unique Index"]
    Decide -->|Explicit| ExplicitIndex["Named or Configured Index"]
    Decide -->|TSVector| TSIndex["Full-Text Search Index"]
    PKIndex --> EmitIndex["Emit CREATE INDEX"]
    UniqueIndex --> EmitIndex
    ExplicitIndex --> EmitIndex
    TSIndex --> EmitIndex
    EmitIndex --> Done(["Index Statement Produced"])
```

**Diagram sources**
- [workspace_migrations/ddl/index.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/index.rs)
- [workspace_migrations/tsvector.rs](file://rust/crates/server/src/metadata/workspace_migrations/tsvector.rs)

**Section sources**
- [ddl/index.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/index.rs)
- [tsvector.rs](file://rust/crates/server/src/metadata/workspace_migrations/tsvector.rs)

### DDL Modularity and Builder Interface
The DDL module acts as an aggregation point for all statement producers. Each builder implements a consistent interface for producing its portion of the migration:
- Input validation.
- Deterministic output generation.
- Safe interaction with the broader migration context, such as shared naming conventions or dependency order.

```mermaid
classDiagram
    class DdlModule {
        +assembleTable()
        +assembleColumns()
        +assembleIndex()
        +assembleForeignKey()
        +assembleEnumTypes()
    }

    class TableBuilder {
        +createStatement()
        +alterStatement()
    }

    class ColumnBuilder {
        +columnDefinition()
        +defaultClause()
        +lengthOrPrecision()
    }

    class IndexBuilder {
        +indexStatement()
        +uniqueIndexStatement()
    }

    class ForeignKeyBuilder {
        +constraintClause()
    }

    class EnumTypeBuilder {
        +typeNames()
        +createStatements()
    }

    DdlModule --> TableBuilder : "uses"
    DdlModule --> ColumnBuilder : "uses"
    DdlModule --> IndexBuilder : "uses"
    DdlModule --> ForeignKeyBuilder : "uses"
    DdlModule --> EnumTypeBuilder : "uses"
```

**Diagram sources**
- [workspace_migrations/ddl/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/mod.rs)
- [workspace_migrations/ddl/table.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/table.rs)
- [workspace_migrations/ddl/column.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/column.rs)
- [workspace_migrations/ddl/index.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/index.rs)
- [workspace_migrations/ddl/foreign_key.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/foreign_key.rs)
- [workspace_migrations/ddl/enum_types.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/enum_types.rs)

**Section sources**
- [ddl/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/mod.rs)

## Dependency Analysis
The DDL engine has clear internal dependencies and limited external coupling:

- The workspace migrations module depends on all DDL submodules to produce statements.
- The runner depends on the workspace migrations API and does not construct SQL itself.
- Column definitions depend on the metadata model, not on the full DDL surface.
- Enum generators depend on deduplicated metadata labels and generate independent PostgreSQL types.
- Index and foreign key builders depend on resolved column types and table structure.

```mermaid
graph LR
    Meta["Application Metadata"] --> WS["Workspace Migrations"]
    WS --> Runner["Runner"]
    WS --> DDL["DDL Module"]
    DDL --> Table["Table Builder"]
    DDL --> Column["Column Builder"]
    DDL --> Index["Index Builder"]
    DDL --> FK["Foreign Key Builder"]
    DDL --> Enum["Enum Type Builder"]
    Column --> Array["Array Handling"]
    Enum --> Types["PostgreSQL Types"]
    Table --> FK
```

**Diagram sources**
- [workspace_migrations/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/mod.rs)
- [workspace_migrations/runner.rs](file://rust/crates/server/src/metadata/workspace_migrations/runner.rs)
- [ddl/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/mod.rs)
- [column_defs.rs](file://rust/crates/server/src/metadata/workspace_migrations/column_defs.rs)
- [ddl/enum_types.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/enum_types.rs)

**Section sources**
- [workspace_migrations/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/mod.rs)
- [ddl/mod.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/mod.rs)

## Performance Considerations
- **Determinism:** Generating DDL in a deterministic order prevents unnecessary schema churn and makes rollback or diffing easier.
- **Batching:** Migration runners should group dependent statements so that expensive operations like index creation occur together.
- **Avoid redundant operations:** Enum types and constraints should avoid recreation when not needed.
- **Index strategy:** Only create indexes that improve observed query patterns; unnecessary indexes add write overhead and storage costs.
- **Array columns:** While convenient, querying arrays directly can be less efficient than normalized relations; prefer normalized design when joins dominate.
- **Migration transaction size:** Very large migration statements should be split when possible to reduce lock duration and failure recovery cost.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide
Common issues and where to inspect them in the DDL engine:

| Symptom | Likely Area | Recommended Check |
|---|---|---|
| Invalid enum label causes migration failure | Enum type generation | Validate deduplicated label resolution and generated type names. |
| Column type mismatch after migration | Column definitions | Verify the metadata’s type hint, length, or precision settings. |
| Missing referenced table in foreign key | Foreign key builder | Ensure referenced table was created in the same migration scope or earlier. |
| Duplicate or unexpected index name | Index builder | Review existing constraints or explicitly named index metadata. |
| Full-text search fails to return expected matches | Text search vector manager | Inspect TSV column creation and trigger/index relationship. |
| Large migration fails mid-execution | Runner or orchestrator | Reduce batch size or split DDL into smaller migration steps. |

The DDL error model should capture detailed diagnostics, including which metadata field or relationship contributed to a malformed schema. Consumers of the API can report actionable errors to users, such as missing references, unsupported combinations, or invalid length parameters.

**Section sources**
- [ddl/error.rs](file://rust/crates/server/src/metadata/workspace_migrations/ddl/error.rs)

## Conclusion
The DDL generation engine transforms strongly typed metadata into safe, reproducible PostgreSQL schema changes. Its modular design isolates table generation, column mapping, enum typing, indexing, and foreign key construction behind well-defined builders. The workspace migrations layer coordinates these builders and executes them consistently through a runner. This separation makes schema evolution predictable, extensible, and easier to debug. By following the type-mapping rules, validating metadata upfront, and generating deterministic DDL, the system maintains reliable database structures even as application domain definitions evolve.