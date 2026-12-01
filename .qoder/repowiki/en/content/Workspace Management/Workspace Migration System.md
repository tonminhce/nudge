# Workspace Migration System

<cite>
**Referenced Files in This Document**   
- [workspace-migrations.md](file://rust/research/workspace-migrations.md)
- [mod.rs](file://rust/crates/server/src/workspace_migrations/mod.rs)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [deferred.rs](file://rust/crates/server/src/workspace_migrations/deferred.rs)
- [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [column_defs.rs](file://rust/crates/server/src/workspace_migrations/column_defs.rs)
- [composite_types.rs](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs)
- [tsvector.rs](file://rust/crates/server/src/workspace_migrations/tsvector.rs)
- [ddl_mod.rs](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs)
- [ddl_column.rs](file://rust/crates/server/src/workspace_migrations/ddl/column.rs)
- [ddl_table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [ddl_index.rs](file://rust/crates/server/src/workspace_migrations/ddl/index.rs)
- [ddl_enum.rs](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs)
- [ddl_foreign_key.rs](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs)
- [ddl_error.rs](file://rust/crates/server/src/workspace_migrations/ddl/error.rs)
- [ddl_escape.rs](file://rust/crates/server/src/workspace_migrations/ddl/escape.rs)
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
10. [Appendices](#appendices)

## Introduction
This document explains the Rust workspace migration subsystem that evolves per-workspace Postgres schemas independently of core application migrations. It is a code-to-repository documentation based on the current workspace migration modules under `rust/crates/server/src/workspace_migrations` and their companion research notes.

At a high level:

- The system receives a metadata-driven `WorkspaceMigration`, containing ordered actions for objects, fields, indexes, and related metadata.
- A runner converts those actions into two coordinated sets of operations:
  - Core metadata row changes (for example, object and field metadata).
  - Per-workspace DDL changes (`CREATE TABLE`, `ALTER TABLE`, `CREATE TYPE`, `CREATE INDEX`, etc.).
- Schema-affecting work can be deferred to background workers when necessary, while still guarding concurrent migrations with database locks and state checks.
- Column definitions are described through an explicit schema, supporting scalar fields, composite types, enums, arrays, generated search vectors, foreign keys, constraints, and indexes.

## Project Structure
The workspace migration subsystem lives under one top-level module and splits responsibilities by concern:

| Module / File | Responsibility |
|---|---|
| `workspace_migrations/mod.rs` | Declares all submodule exports. |
| `workspace_migrations/runner.rs` | Translates metadata actions into runtime DDL requests, applies them inside transactions, enforces DDL lock timeouts, and gates concurrent schema work. |
| `workspace_migrations/deferred.rs` | Defines persisted deferred operation records, insertion, claiming, retry backoff, stale recovery, and execution helpers. |
| `workspace_migrations/worker.rs` | Runs a Tokio loop that polls pending work per workspace with jittered backoff and graceful shutdown. |
| `workspace_migrations/column_defs.rs` | Models column types, generated columns, default value conversion, and maps `FieldMetadataType` to Postgres column shapes. |
| `workspace_migrations/column_defs/composite_types.rs` | Maps eight composite field families to fixed sub-columns. |
| `workspace_migrations/tsvector.rs` | Builds PostgreSQL `to_tsvector(...)` expressions for searchable metadata fields. |
| `workspace_migrations/ddl/*` | SQL builders and executors for table, column, enum, index, and foreign-key DDL plus input sanitization and errors. |

```mermaid
graph TB
    Runner["Runner<br/>Translates metadata actions → DDL"] --> ColumnDefs["Column Definition System<br/>Scalar + composite types"]
    Runner --> DdlTable["DDL: Tables"]
    Runner --> DdlColumn["DDL: Columns"]
    Runner --> DdlEnum["DDL: Enum Types"]
    Runner --> DdlIndex["DDL: Indexes"]
    Runner --> DdlForeignKey["DDL: Foreign Keys"]
    ColumnDefs --> CompositeTypes["Composite Type Catalog"]
    Runner --> TsVector["Search Vector Expression Builder"]
    Runner --> Deferred["Deferred Operations State"]
    Worker["Deferred Worker Loop"] --> Deferred
```

**Diagram sources** 
- [runner.rs:1-80](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L80)
- [column_defs.rs:1-40](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L40)
- [composite_types.rs:1-40](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs#L1-L40)
- [ddl_table.rs:1-30](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L1-L30)
- [ddl_column.rs:1-30](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L1-L30)
- [ddl_enum.rs:1-30](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L1-L30)
- [ddl_index.rs:1-30](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L30)
- [ddl_foreign_key.rs:1-30](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs#L1-L30)
- [tsvector.rs:1-30](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L30)
- [deferred.rs:1-40](file://rust/crates/server/src/workspace_migrations/deferred.rs#L1-L40)
- [worker.rs:1-40](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L40)

**Section sources**
- [mod.rs:1-6](file://rust/crates/server/src/workspace_migrations/mod.rs#L1-L6)
- [workspace-migrations.md:1-60](file://rust/research/workspace-migrations.md#L1-L60)

## Core Components

### Runner
The runner is the control flow hub. It owns constants such as:

- `DDL_LOCK_TIMEOUT`: the `SET LOCAL lock_timeout` duration used around schema DDL.
- `SCHEMA_AFFECTING_METADATA_NAMES`: the four metadata kinds whose actions require special locking and gating.
- Error helpers: `ddl_locked()`, `deferred_in_progress()`, `application_not_found()`, `workspace_not_found()`, `execution_failed()`, and `unsupported_metadata_name()`.

Its main public contract takes a workspace identifier, a `WorkspaceMigration`, and a `should_defer_actions` flag. It validates guards before applying DDL and produces `RunnerError` instances with stable error codes for callers.

Key responsibilities include:

- Determining whether a migration affects workspace schema structure.
- Detecting when access-group or permission-related metadata may need cache invalidation downstream.
- Coordinating transpilation from universal metadata actions to flat, id-keyed actions.
- Executing metadata row changes and workspace schema DDL inside a transaction.
- Persisting deferred operations when heavy operations should not run inline.

**Section sources**
- [runner.rs:1-80](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L80)
- [runner.rs:80-180](file://rust/crates/server/src/workspace_migrations/runner.rs#L80-L180)

### Deferred Operations
Deferred operations persist long-running or non-blocking DDL follow-ups in `core.deferredWorkspaceOperation`. The deferred layer defines:

- Operation names: `build_index`, `validate_foreignKey`, and `rebuild_object`.
- Schema-affecting guard list for blocking new migrations.
- Retry state: attempts, status values, last error, position ordering.
- Backoff calculation using exponential doubling from a starting interval.
- Claim queries with `FOR UPDATE SKIP LOCKED` so multiple workers can cooperate.
- Stale threshold calculations to detect and recover stuck operations.

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> InProgress : "Worker claims"
    InProgress --> Pending : "Retryable failure"
    InProgress --> Failed : "Attempts >= maximum"
    Failed --> Pending : "Manual retry"
    Pending --> Completed : "Success"
    Completed --> [*]
```

**Diagram sources**
- [deferred.rs:40-100](file://rust/crates/server/src/workspace_migrations/deferred.rs#L40-L100)

**Section sources**
- [deferred.rs:1-60](file://rust/crates/server/src/workspace_migrations/deferred.rs#L1-L60)
- [deferred.rs:60-160](file://rust/crates/server/src/workspace_migrations/deferred.rs#L60-L160)

### Worker
The worker is a lightweight Tokio task that:

1. Starts with a stale-in-progress recovery pass.
2. Repeatedly sleeps with randomized jitter.
3. Periodically rescans workspaces for PENDING rows.
4. Claims up to a configured batch per workspace using backoff-aware queuing.
5. Executes each claimed operation and reschedules failures.
6. Shuts down cleanly on a channel signal.

It deliberately stops processing a workspace on a failing operation, allowing later passes to resume after the blocker is resolved rather than crashing the whole worker.

```mermaid
flowchart TD
    Start(["Spawn worker"]) --> Recovery["Reset stale in-progress operations"]
    Recovery --> Tick["Wait with jitter"]
    Tick --> CheckShutdown{"Shutdown requested?"}
    CheckShutdown -->|Yes| End(["Exit"])
    CheckShutdown -->|No| Count["Advance tick counter"]
    Count --> PeriodicRecovery{"Every N ticks"}
    PeriodicRecovery --> Rescan["Rescan stale operations"]
    Rescan --> Pass["Run queue pass"]
    PeriodicRecovery --> Pass
    Pass --> Workspaces["Get pending workspace IDs"]
    Workspaces --> ForWorkspace["For each workspace: claim + execute"]
    ForWorkspace --> Tick
```

**Diagram sources**
- [worker.rs:1-120](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L120)

**Section sources**
- [worker.rs:1-120](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L120)

### Column Definition System
The column definition system translates abstract `FieldMetadataType` values into concrete Postgres-compatible definitions. It separates:

1. **High-level type modeling**: scalar types, composite types, array behavior, generated columns, identity columns, and generated column kind (`STORED` vs `VIRTUAL`).
2. **Per-field column inputs**: name, source field type, nullability, default value, universal identifier, relation context, and morph relation context.
3. **Postgres column description**: column type expression, nullability, default literal, primary key, array flag, `AS ... STORED|VIRTUAL`, identity behavior, and nullable defaults.

Errors distinguish unsupported field types, invalid defaults, unsafe search vector expressions, and escape failures.

Important behavior includes:

- Text-like scalar types map to text columns.
- Arrays and multi-select fields can produce typed arrays.
- Composite fields do not reach simple scalar mapping; they are flattened per `composite_types`.
- Generated columns can wrap computed expressions such as search vectors.
- Default values are converted safely into SQL-safe literals.

**Section sources**
- [column_defs.rs:1-120](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L120)
- [column_defs.rs:120-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L120-L200)

### Composite Types
Composite types represent rich semantic fields stored as multiple base columns. Eight family types are declared, including links, currency, full name, address, actor, emails, phones, and rich text. Each has a fixed catalog of properties with explicit column semantics:

| Composite Family | Examples of Subcolumns | Notes |
|---|---|---|
| Links | Primary label, primary URL, secondary links JSON | Primary URL participates in unique constraint logic. |
| Currency | Amount micros, currency code | Stores amount as micros for precision. |
| Full Name | First name, last name | Always text subcolumns. |
| Address | Street lines, city, postcode, state, country, latitude, longitude | Geospatial coordinates are numeric. |
| Actor | Source select, workspace member ID, display name, context JSON | Source is a selectable enum over allowed origins. |
| Emails | Primary email, additional emails JSON | Primary email participates in uniqueness rules. |
| Phones | Phone numbers, calling codes, additional phone JSON | Special handling in search vector generation. |
| Rich Text | Markdown content | Search vector targets markdown subfields. |

Composite columns are always nullable in the generated workspace schema because required values are expected at write/read time rather than enforced as strict NOT NULL defaults on every generated subcolumn.

**Section sources**
- [composite_types.rs:1-80](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs#L1-L80)
- [composite_types.rs:80-200](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs#L80-L200)

### Search Vector Generation
Search vectors are built by selecting fields considered text-searchable, flattening composite targets when applicable, ordering them by registered position and sort key, and concatenating normalized text fragments into `to_tsvector('simple', ...)`.

Supported searchable scalar types include text, full name, emails, address, links, phones, rich text, and UUID. Composite subfield selection adds special rules for rich text, phones, emails, and links because their internal layout requires additional normalization.

```mermaid
flowchart TD
    Input["Target searchable fields"] --> Sort["Sort by position then sort key"]
    Sort --> Filter["Filter supported field types"]
    Filter --> Flatten["Flatten composite subfields if applicable"]
    Flatten --> BuildFragments["Build normalized column fragment strings"]
    BuildFragments --> Concat{"Any fragments?"}
    Concat -->|No| NullExpr["NULL expression"]
    Concat -->|Yes| ToTsvector["Concatenate with spaces"]
    ToTsvector --> Output["to_tsvector('simple', concatenated)"]
```

**Diagram sources**
- [tsvector.rs:1-60](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L60)
- [tsvector.rs:60-120](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L60-L120)

**Section sources**
- [tsvector.rs:1-60](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L60)
- [tsvector.rs:60-180](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L60-L180)

## Architecture Overview
This subsystem sits between metadata planning and direct Postgres schema mutation. Metadata-driven models define what should exist in the workspace. The runner resolves identifiers, orders work, generates DDL statements, executes them within controlled sessions, and persists any remaining work for background execution.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Runner as "Runner"
    participant Db as "Postgres"
    participant Deferred as "DeferredQueue"
    participant Worker as "DeferredWorker"

    Caller->>Runner: Submit WorkspaceMigration
    Runner->>Runner: Validate metadata + guards
    Runner->>Db: Start transaction
    Runner->>Db: Set DDL lock timeout
    Runner->>Db: Execute metadata + workspace schema DDL
    Db-->>Runner: Success or failure
    alt Success
        Runner->>Db: Persist deferred operations
        Runner->>Db: Commit transaction
        Runner->>Worker: Enqueue background work
    else Failure
        Runner->>Db: Rollback transaction
        Runner-->>Caller: Return structured error
    end
    Worker->>Db: Claim pending operations
    Worker->>Db: Execute DDL follow-up
    Db-->>Worker: Success or retry
```

**Diagram sources**
- [runner.rs:1-100](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L100)
- [deferred.rs:120-220](file://rust/crates/server/src/workspace_migrations/deferred.rs#L120-L220)
- [worker.rs:60-160](file://rust/crates/server/src/workspace_migrations/worker.rs#L60-L160)

### Atomic Schema Update Model
PostgreSQL DDL is generally transactional, which allows the runner to apply many dependent schema changes and metadata row mutations together. The design also adds an extra safety layer via:

- A short DDL lock timeout around workspace schema operations.
- Blocking of new schema-affecting runs while expensive deferred operations are active.
- Idempotent `IF NOT EXISTS` constructs where appropriate.
- Transaction rollback on failure instead of partial DDL commits.

However, idempotency depends on the exact DDL path: enum creation currently uses `CREATE TYPE` without `IF NOT EXISTS` in the upstream runner workflow, so resubmitting the same committed migration may fail unless the effective diff is empty on retry.

**Section sources**
- [workspace-migrations.md:201-270](file://rust/research/workspace-migrations.md#L201-L270)
- [ddl_enum.rs:30-70](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L30-L70)
- [ddl_table.rs:15-45](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L15-L45)
- [ddl_index.rs:20-65](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L20-L65)

## Detailed Component Analysis

### Migration Runner Flow
The runner transforms high-level metadata actions into workspace-specific DDL. Its principal phases are:

1. Guard checks for DDL lock status and in-flight schema-affecting deferred work.
2. Translation from universal metadata actions to id-keyed flat actions.
3. Preallocation of deterministic identifiers for cross-action references.
4. Application of metadata-row changes and workspace DDL.
5. Persistence of deferred operations.
6. Post-commit effects such as cache invalidation and background job dispatch.
7. Rollback and best-effort metadata-only rollback on failure.

```mermaid
flowchart TD
    Entry(["Runner entry"]) --> Guards["Check DDL lock + deferred operations"]
    Guards --> Valid{"Actions present?"}
    Valid -->|No| ReturnEmpty["Return no-op"]
    Valid -->|Yes| Resolve["Resolve application + flat maps"]
    Resolve --> Plan["Plan metadata + DDL actions"]
    Plan --> Execute["Execute inside transaction"]
    Execute --> Defer{"Has deferred work?"}
    Defer -->|No| Commit["Commit"]
    Defer -->|Yes| Persist["Persist deferred operations"] --> Commit
    Commit --> Post["Invalidate caches + enqueue workers"]
    Execute -->|Error| Rollback["Rollback + metadata-only rollback"]
```

**Diagram sources**
- [runner.rs:100-220](file://rust/crates/server/src/workspace_migrations/runner.rs#L100-L220)
- [workspace-migrations.md:201-270](file://rust/research/workspace-migrations.md#L201-L270)

**Section sources**
- [runner.rs:100-300](file://rust/crates/server/src/workspace_migrations/runner.rs#L100-L300)
- [workspace-migrations.md:201-360](file://rust/research/workspace-migrations.md#L201-L360)

### Column Definition System Deep Dive
The column definition layer is designed to be declarative. New field types extend it primarily by adding a variant and its mapping.

#### Scalar Mapping Overview
| Abstract Field Concept | Postgres Representation | Special Behavior |
|---|---|---|
| Text, Array, RichText | Text-like variants | Array fields become typed arrays when applicable. |
| UUID | UUID | Used for record reference identifiers. |
| Numeric | Numeric | Preserves decimal precision when needed. |
| Number, Position | Float | Uses floating-point storage. |
| Boolean | Boolean | Native boolean column. |
| DateTime | Timestamp with timezone | Timezone-aware timestamps. |
| Date | Date | Calendar date only. |
| Select, MultiSelect, Rating | Enum type in workspace schema | Created as `CREATE TYPE` before use. |
| Files, RawJson | JSONB | Flexible payload storage. |
| TsVector | TSVector | Generated or rebuilt from searchable columns. |
| Relation, MorphRelation, Composite | No single scalar column | Flattened or represented differently. |

#### Composite Type Emission
Each composite type becomes multiple columns named according to the parent field name plus a camel-cased property name. Composite columns have these properties:

- They are nullable by construction.
- They are never marked as primary keys.
- Their defaults come from parent configuration.
- Some properties participate in uniqueness constraints at the data model level, not necessarily as SQL unique indexes in every case.
- Relations inside composites are rejected by the column definition layer, because composite flattening only supports scalar sub-fields.

```mermaid
classDiagram
    class ColumnDefinition {
        +string name
        +string column_type
        +bool is_nullable
        +string default
        +bool is_primary
        +bool is_array
        +string as_expression
        +GeneratedType generated_type
        +bool is_generated_always_as_identity
    }

    class FlatFieldInput {
        +string name
        +FieldMetadataType field_type
        +bool is_nullable
        +default_value
        +string universal_identifier
        +string morph_id
        +string relation_type
    }

    class CompositeProperty {
        +string name
        +FieldMetadataType field_type
        +bool is_unique_constraint_member
        +bool is_array
        +string[] options
    }

    ColumnDefinition <.. FlatFieldInput : "produced from"
    CompositeProperty <.. ColumnDefinition : "flattens into"
```

**Diagram sources**
- [column_defs.rs:60-120](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L60-L120)
- [composite_types.rs:20-45](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs#L20-L45)

**Section sources**
- [column_defs.rs:1-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L200)
- [composite_types.rs:1-200](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs#L1-L200)

### DDL Layer
The DDL layer provides safe SQL builders for each structural element.

| Component | Purpose | Safety Characteristics |
|---|---|---|
| Table | Creates, drops, renames, and generates `CREATE TABLE IF NOT EXISTS`. | All identifiers quoted; bare tables still receive a UUID primary key column. |
| Column | Adds, drops, renames, alters defaults, and manages nullable defaults. | Uses escaped identifiers and column definition builder. |
| Enum | Creates, drops, renames enum types, adds or upserts values, renames values. | Empty value lists are rejected; identifiers and literals are escaped. |
| Index | Creates standard, unique, conditional, or concurrent indexes. | Allows only allowed index types and allowlisted `WHERE` clauses. |
| Foreign Key | Adds, validates, drops, defers, and un-defers constraints. | Restricts `ON DELETE`/`ON UPDATE` actions to known set. |
| Escape | Escapes identifiers, string literals, and validates tsvector expressions. | Rejects null bytes, disallows forbidden tokens, balances parentheses. |

#### Index Safety Restrictions
The index builder rejects arbitrary user-controlled index predicates and index types:

- Allowed index types: BTREE, HASH, GIST, SPGIST, GIN, BRIN.
- Allowed `WHERE` patterns: only explicitly listed filters.
- Concurrent index creation cannot run inside a transaction.

```mermaid
flowchart TD
    Input["Index definition"] --> CheckConcurrency["Can we create concurrently?"]
    CheckConcurrency --> AllowlistIndexType["Validate index type"]
    CheckConcurrency --> ValidateWhere["Validate WHERE clause"]
    ValidateWhere --> BuildSql["Quote columns + build statement"]
    AllowlistIndexType --> BuildSql
    BuildSql --> Execute["Execute via sqlx"]
```

**Diagram sources**
- [ddl_index.rs:15-110](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L15-L110)

**Section sources**
- [ddl_mod.rs:1-30](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L1-L30)
- [ddl_table.rs:1-120](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L1-L120)
- [ddl_column.rs:1-140](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L1-L140)
- [ddl_enum.rs:1-140](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L1-L140)
- [ddl_index.rs:1-140](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L140)
- [ddl_foreign_key.rs:1-140](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs#L1-L140)

### Error Model
Errors travel through several layers:

| Layer | Primary Error Type | Representative Codes |
|---|---|---|
| Column definitions | `ColumnDefsError` | Unsupported field type, invalid default, unsafe tsvector, escape error. |
| DDL executors | `DdlError` | Enum failure, concurrent index in transaction, unsupported index type or WHERE clause, unsafe tsvector, unsupported FK action, null-byte injection attempt. |
| Runner | `RunnerError` | DDL locked, deferred work in progress, application not found, workspace not found, unsupported metadata name, execution failed. |
| Deferred state | Deferred status plus structured last-error messages | Pending, in progress, failed, with retry counts and backoff. |

```mermaid
flowchart TD
    UserMutation["Metadata mutation"] --> ColumnDef["Column definition validation"]
    ColumnDef --> DDLBuilder["DDL builder"]
    DDLBuilder --> DDLExecutor["DB executor"]
    DDLExecutor --> Runner["Runner error wrapping"]
    ColumnDef -.-> ColumnError["Unsupported or invalid input"]
    DDLBuilder -.-> DdlError["Rejected by safety checks"]
    Runner -.-> RunnerError["Structured error returned to caller"]
```

**Diagram sources**
- [column_defs.rs:120-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L120-L200)
- [ddl_error.rs:1-120](file://rust/crates/server/src/workspace_migrations/ddl/error.rs#L1-L120)
- [runner.rs:60-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L60-L120)
- [deferred.rs:100-180](file://rust/crates/server/src/workspace_migrations/deferred.rs#L100-L180)

**Section sources**
- [ddl_error.rs:1-120](file://rust/crates/server/src/workspace_migrations/ddl/error.rs#L1-L120)
- [runner.rs:40-140](file://rust/crates/server/src/workspace_migrations/runner.rs#L40-L140)
- [column_defs.rs:100-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L100-L200)

## Dependency Analysis
The following diagram shows how the Rust workspace migration modules depend on each other:

```mermaid
graph LR
    Mod["workspace_migrations/mod.rs"] --> Runner["runner.rs"]
    Mod --> Deferred["deferred.rs"]
    Mod --> Worker["worker.rs"]
    Mod --> ColumnDefs["column_defs.rs"]
    Mod --> DdlMod["ddl/mod.rs"]
    Runner --> ColumnDefs
    Runner --> Deferred
    Runner --> DdlMod
    ColumnDefs --> Composite["column_defs/composite_types.rs"]
    Worker --> Deferred
    Deferred --> DdlMod
    Runner --> TsVector["tsvector.rs"]
    ColumnDefs --> TsVector
```

**Diagram sources**
- [mod.rs:1-6](file://rust/crates/server/src/workspace_migrations/mod.rs#L1-L6)
- [runner.rs:1-40](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L40)
- [deferred.rs:1-20](file://rust/crates/server/src/workspace_migrations/deferred.rs#L1-L20)
- [worker.rs:1-20](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L20)
- [column_defs.rs:1-20](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L20)
- [ddl_mod.rs:1-15](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L1-L15)
- [composite_types.rs:1-20](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs#L1-L20)
- [tsvector.rs:1-20](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L20)

### Coupling and Cohesion Observations
- The runner has the broadest coupling because it orchestrates column definitions, deferred state, DDL builders, and search vector generation.
- The DDL layer has strong cohesion: each file handles one structural concept.
- The worker couples mainly to deferred state, keeping the polling loop independent of DDL details.
- Column definitions couple to composite type catalogs and search target lists indirectly through imports.
- The escape and error modules are shared utilities with no domain coupling beyond their error domains.

Potential circular dependencies are avoided by keeping DDL and column definition builders unidirectional with respect to the runner. However, extending either `FieldMetadataType` requires reviewing several places: scalar mapping, composite type registration, and search vector handling.

**Section sources**
- [runner.rs:1-40](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L40)
- [column_defs.rs:1-20](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L20)
- [composite_types.rs:1-20](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs#L1-L20)
- [worker.rs:1-20](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L20)
- [ddl_mod.rs:1-15](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L1-L15)

## Performance Considerations
- **DDL lock timeout:** `DDL_LOCK_TIMEOUT` is defined as a constant in the runner. Use this as the primary tuning knob for preventing long-running DDL from holding locks excessively.
- **Concurrent indexing:** The DDL index module supports both ordinary and concurrent index creation. Ordinary indexes are preferred inside transactions; concurrent indexes must run outside transactions and can take longer.
- **Deferred batch size:** The worker claims batches of deferred operations. Large batches increase memory and statement throughput but reduce parallelism across workspaces.
- **Poll interval and jitter:** The worker poll cadence avoids thundering herds by combining a fixed interval with random jitter.
- **Exponential backoff:** Deferred retries double the initial backoff interval up to a bounded exponent, limiting aggressive retries while still giving transient failures time to resolve.
- **Cache and metadata versioning:** Although not implemented in this repository snapshot, the upstream design increments a workspace metadata version and invalidates derived cache keys when schema-affecting operations succeed, causing clients to refresh metadata.

[No sources needed since this section provides general guidance grounded in observed constants and behaviors]

## Troubleshooting Guide

### Common Runner Errors
| Error Code or Symptom | Likely Cause | Recommended Action |
|---|---|---|
| DDL locked | DDL is locked on the instance by another process. | Wait for existing DDL to complete or investigate long-running transactions. |
| Deferred work in progress | Heavy schema-affecting deferred operations are still pending or running. | Wait for the deferred worker to finish or inspect stuck operations. |
| Application not found | Migration refers to an application universal identifier that does not exist. | Verify the application exists before migrating, or remove the invalid reference. |
| Workspace not found | The workspace identifier does not match a known workspace. | Confirm the workspace was created and is accessible. |
| Execution failed | DDL or metadata mutation raised an error. | Inspect the underlying cause in logs; check DDL errors, missing types, or constraint violations. |
| Unsupported metadata name | The runner has no handler for the requested metadata change. | Extend the runner handler registry or use supported metadata operations. |

**Section sources**
- [runner.rs:40-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L40-L120)

### DDL-Specific Failures
| Problem | Reason | Resolution |
|---|---|---|
| Unsupported field type | Field metadata type has no column mapping. | Add a mapping in the column definition system or avoid it in migrations. |
| Unsafe tsvector expression | Expression contains forbidden characters or unbalanced parentheses. | Simplify or validate the expression; ensure identifiers and literals are clean. |
| Invalid field default | Default value could not be serialized or escaped. | Provide a properly serialized default matching the field type. |
| Unsupported index type | Index type is not in the allowed list. | Use BTREE, HASH, GIST, SPGIST, GIN, or BRIN. |
| Unsupported WHERE clause | Index predicate is not allowlisted. | Only use approved filtered patterns, or add a reviewed exception. |
| Concurrent index in transaction | `CREATE INDEX CONCURRENTLY` is executed inside a transaction. | Run outside a transaction block. |
| Unsupported FK action | `ON DELETE` or `ON UPDATE` is not one of the permitted actions. | Use CASCADE, SET NULL, RESTRICT, NO ACTION, or SET DEFAULT. |
| Null byte in identifier or literal | Input contains a prohibited zero byte. | Sanitize metadata before generating DDL. |

**Section sources**
- [ddl_error.rs:1-120](file://rust/crates/server/src/workspace_migrations/ddl/error.rs#L1-L120)
- [ddl_escape.rs:1-140](file://rust/crates/server/src/workspace_migrations/ddl/escape.rs#L1-L140)
- [ddl_index.rs:80-140](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L80-L140)
- [ddl_foreign_key.rs:100-180](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs#L100-L180)
- [column_defs.rs:100-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L100-L200)

### Deferred Operation Problems
| Symptom | Meaning | Fix |
|---|---|---|
| Many operations stay PENDING | Worker is not picking them up or hitting backoff. | Inspect worker logs; confirm the worker is running and connected. |
| Operation keeps failing | Backend step fails repeatedly. | Check the latest `lastError`; adjust external dependencies or workload. |
| Operation stuck IN_PROGRESS indefinitely | Worker crashed or did not update completion state. | Use stale recovery; worker starts with a recovery pass and periodically rescans. |
| New migration blocked | Schema-affecting deferred work exists. | Wait until `build_index`, `validate_foreignKey`, or `rebuild_object` finishes. |

**Section sources**
- [deferred.rs:140-220](file://rust/crates/server/src/workspace_migrations/deferred.rs#L140-L220)
- [worker.rs:80-160](file://rust/crates/server/src/workspace_migrations/worker.rs#L80-L160)

### Custom Field Implementation Checklist
To add support for a custom field type:

1. Decide whether the type maps to a simple scalar column or needs composite flattening.
2. If scalar:
   - Add or extend the scalar mapping in the column definition module.
   - Ensure default serialization covers the new type.
   - Add searchable support if the type represents human-readable text.
3. If composite:
   - Define the family's properties in the composite type catalog.
   - Decide which properties participate in uniqueness or search.
   - Handle naming for each subcolumn.
   - Update search vector handling if composite subfields are searchable.
4. Review runner coverage:
   - Confirm the field is reachable through object or field metadata actions.
   - Ensure rename, drop, and alter paths are handled by the DDL tools.
5. Test:
   - Create a table with the new field.
   - Alter the field.
   - Generate defaults and search vectors.
   - Drop the field and verify cleanup.
   - Validate failure cases: unsupported mapping, invalid defaults, unsafe expressions.

**Section sources**
- [column_defs.rs:1-120](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L120)
- [composite_types.rs:1-200](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs#L1-L200)
- [tsvector.rs:1-180](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L180)

### Migration Rollback Strategy
The migration runner follows a two-phase consistency model:

- On success:
  - Apply metadata and workspace schema changes inside a transaction.
  - Persist deferred operations inside the same transaction.
  - Commit once everything succeeds.
- On failure:
  - Roll back the entire transaction.
  - Attempt best-effort rollback of metadata-only rows inserted during the run.
  - Do not issue compensating DDL; workspace schema changes are already rolled back by Postgres.

This means that **database transaction rollback is the primary safety mechanism**, not individual DDL undo statements.

```mermaid
flowchart TD
    TxBegin["Start Transaction"] --> Apply["Apply Actions"]
    Apply --> Succeeded{"All succeeded?"}
    Succeeded -->|Yes| Commit["Commit"]
    Succeeded -->|No| TxBail["Rollback Transaction"]
    TxBail --> MetadataRollback["Best-effort reverse metadata rollback"]
    MetadataRollback --> Report["Report error with code preserved"]
```

**Diagram sources**
- [workspace-migrations.md:230-360](file://rust/research/workspace-migrations.md#L230-L360)
- [runner.rs:140-220](file://rust/crates/server/src/workspace_migrations/runner.rs#L140-L220)

**Section sources**
- [workspace-migrations.md:230-360](file://rust/research/workspace-migrations.md#L230-L360)

## Conclusion
The workspace migration system is a focused pipeline that turns metadata-driven schema evolution into safe, transactional DDL while isolating expensive follow-ups behind a durable, retried worker queue. Its strengths are:

- Clear separation between metadata planning and Postgres DDL execution.
- Explicit column and composite type catalogs that keep DDL predictable.
- Strong error classification and escape validation.
- Deferral mechanisms that allow heavy schema work to proceed asynchronously.
- Lock and state guards that prevent conflicting migrations.

When extending the system, prioritize backward compatibility, safety checks, and clear error codes. Every new field or composite family increases coupling across the column definition system, search vector builder, and DDL generators, so tests should cover creation, alteration, renaming, dropping, defaulting, and invalid inputs.

[No sources needed since this section summarizes without analyzing specific files]

## Appendices

### Key Constants Summary
| Constant | Location | Meaning |
|---|---|---|
| `DDL_LOCK_TIMEOUT` | Runner | DDL lock timeout applied around workspace schema mutations. |
| `DEFAULT_RUN_BY_VERSION` | Runner | Version tag associated with migration execution. |
| `SCHEMA_AFFECTING_METADATA_NAMES` | Runner | Metadata kinds that gate concurrent schema-altering runs. |
| `MAX_ATTEMPTS` | Deferred | Maximum retry attempts before marking an operation failed. |
| `DEFERRED_STATEMENT_TIMEOUT_MS` | Deferred | Statement timeout for deferred operation execution. |
| `DEFERRED_POLL_INTERVAL` | Worker | Poll cadence for the deferred worker loop. |
| `DEFERRED_CLAIM_BATCH` | Worker | Maximum number of operations claimed per backlog scan. |

**Section sources**
- [runner.rs:1-80](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L80)
- [deferred.rs:1-60](file://rust/crates/server/src/workspace_migrations/deferred.rs#L1-L60)
- [worker.rs:1-40](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L40)