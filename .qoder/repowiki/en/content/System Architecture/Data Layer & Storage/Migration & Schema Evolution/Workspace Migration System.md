# Workspace Migration System

<cite>
**Referenced Files in This Document**   
- [workspace-migrations.md](file://rust/research/workspace-migrations.md)
- [mod.rs](file://rust/crates/server/src/workspace_migrations/mod.rs)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [deferred.rs](file://rust/crates/server/src/workspace_migrations/deferred.rs)
- [column_defs.rs](file://rust/crates/server/src/workspace_migrations/column_defs.rs)
- [tsvector.rs](file://rust/crates/server/src/workspace_migrations/tsvector.rs)
- [ddl_mod.rs](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs)
- [ddl_table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [ddl_column.rs](file://rust/crates/server/src/workspace_migrations/ddl/column.rs)
- [ddl_enum_types.rs](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs)
- [server_metadata_mod.rs](file://rust/crates/server/src/metadata/mod.rs)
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

Nudge’s per-workspace migration system applies runtime schema evolution for each Nudge workspace without requiring developers to write DDL manually. Instead, high-level metadata mutations—such as adding an object, creating a field, or changing index configuration—are observed by the metadata engine and transformed into an ordered list of actions. The runner then transpiles those actions into two synchronized layers:

- Metadata rows persisted under `core`.
- Schema changes executed against the workspace’s own Postgres schema.

This design isolates tenant schema state from shared core schema state, keeps migrations safe inside transactions, separates expensive operations through deferred execution, and keeps workspaces consistent with their intended metadata model. The Rust implementation in `rust/crates/server/src/workspace_migrations` mirrors earlier TypeScript research; the research document explains the conceptual pipeline while the Rust crate implements it natively.

The documentation below focuses on the current Rust server implementation and references the research doc for the broader architectural rationale, ordering rules, and upstream relationships.

## Project Structure

The workspace migration system lives in one primary package: `rust/crates/server/src/workspace_migrations`. A smaller entry file re-exports the main subsystems, while the actual logic is split by responsibility.

```mermaid
graph TB
    WM["workspace_migrations<br/>per-workspace migration system"]
    Runner["runner.rs<br/>transactional migration execution"]
    Worker["worker.rs<br/>deferred operation background worker"]
    Deferred["deferred.rs<br/>queue persistence and claims"]
    ColumnDefs["column_defs.rs<br/>column/type mapping"]
    Tsvector["tsvector.rs<br/>search vector expression builder"]
    DdlMod["ddl/mod.rs<br/>DDL module exports"]
    Table["ddl/table.rs<br/>table DDL"]
    Column["ddl/column.rs<br/>column DDL"]
    EnumTypes["ddl/enum_types.rs<br/>PostgreSQL enum DDL"]
    MetaMod["metadata/mod.rs<br/>metadata integration surface"]

    WM --> Runner
    WM --> Worker
    WM --> Deferred
    WM --> ColumnDefs
    WM --> Tsvector
    WM --> DdlMod
    DdlMod --> Table
    DdlMod --> Column
    DdlMod --> EnumTypes
    Runner --> ColumnDefs
    Runner --> Tsvector
    Runner --> Deferred
    Runner --> DdlMod
    Worker --> Deferred
    MetaMod -. "imports actions/types used by runner" .-> Runner
```

**Diagram sources**
- [mod.rs:1-6](file://rust/crates/server/src/workspace_migrations/mod.rs#L1-L6)
- [runner.rs:1-50](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L50)
- [worker.rs:1-40](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L40)
- [deferred.rs:1-60](file://rust/crates/server/src/workspace_migrations/deferred.rs#L1-L60)
- [column_defs.rs:1-40](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L40)
- [tsvector.rs:1-30](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L30)
- [ddl_mod.rs:1-20](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L1-L20)

| Module | Responsibility | Key Responsibilities |
|---|---|---|
| `runner.rs` | Migration lifecycle controller | Validates input, resolves workspace/runtime, applies actions in order, persists deferred operations, bumps metadata version, invalidates cache |
| `worker.rs` | Deferred operation background processor | Polls pending operations, claims batches, runs them per workspace, performs stale recovery |
| `deferred.rs` | Deferred operation state and queue | Persisting operations, claiming rows, backoff computation, status transitions, in-flight gating |
| `column_defs.rs` | Schema type mapping | Maps high-level field types to PostgreSQL column types and generates SQL column definitions |
| `tsvector.rs` | Full-text search synthesis | Builds stored/generated expressions from the configured searchable fields |
| `ddl/` | Executable SQL generation | Table, column, enum, foreign key, index, and escaping primitives |
| `metadata/` | Integration point | Provides `MetadataName`, action shapes, flat entity variants, and names/helpers used by the runner |

**Section sources**
- [mod.rs:1-6](file://rust/crates/server/src/workspace_migrations/mod.rs#L1-L6)
- [runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)
- [worker.rs:1-80](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L80)
- [deferred.rs:1-80](file://rust/crates/server/src/workspace_migrations/deferred.rs#L1-L80)

## Core Components

### Migration Input and Ordering Surface

The runner consumes a `WorkspaceMigration` whose primary property is an ordered list of universal actions. It does not interpret raw user requests directly; it executes a prepared migration built by higher layers of the metadata system. Supported metadata names include:

| Metadata name | Create | Update | Delete | Notes |
|---|---:|---:|---:|---|
| Object metadata | Yes | Yes | Yes | Creates table + base columns, inserts metadata row |
| Field metadata | Yes | Yes | Yes | Adds/removes columns, enums, relations, default values |
| Index metadata | Yes | Yes | Yes | Can be deferrable when heavy |
| Field metadata option | Yes | Yes | Yes | Enum value rows that may alter enum types |
| Search field metadata | Yes | Yes | Yes | Controls how `searchVector` is computed |

Actions are dispatched by combining metadata name and action type. Unsupported combinations produce a typed error rather than silently passing through.

**Section sources**
- [runner.rs:480-620](file://rust/crates/server/src/workspace_migrations/runner.rs#L480-L620)
- [workspace-migrations.md:345-420](file://rust/research/workspace-migrations.md#L345-L420)

### Error Types

Runner errors carry a stable code string, a human-readable message, and an optional action index. Common cases include:

| Code | Meaning | Typical Cause |
|---|---|---|
| `DDL_LOCKED` | DDL migration is disabled at the instance level | Server config disallows mutating workspace schema |
| `DEFERRED_WORKSPACE_MIGRATION_ACTIONS_IN_PROGRESS` | Schema-affecting deferred work is still running | New migration attempted while older work has not completed |
| `APPLICATION_NOT_FOUND` | Application identifier cannot be resolved | Invalid or missing application association |
| `WORKSPACE_NOT_FOUND` | Workspace row is missing or deleted | Corrupted reference or bootstrap failure |
| `EXECUTION_FAILED` | Underlying SQL or handler failed | Missing column, invalid constraint, unsupported type |
| `UNSUPPORTED_METADATA_NAME` | No handler maps this name+action combination | Extension of the runner without registering a dispatch path |

Errors also implement conversion from lower-level `DdlError` and `sqlx::Error`, preserving diagnostics while keeping the top-level failure path uniform.

**Section sources**
- [runner.rs:20-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L20-L120)
- [runner.rs:430-475](file://rust/crates/server/src/workspace_migrations/runner.rs#L430-L475)

### Workspace Runtime State

For every migration, the runner resolves:

- Workspace database schema name.
- Workspace ID.
- Application ID and application universal identifier.

Custom applications can fall back to `workspace.applicationId`, otherwise the migration must explicitly resolve to an application record in `core.application`. If none matches, the runner reports `APPLICATION_NOT_FOUND`.

**Section sources**
- [runner.rs:180-245](file://rust/crates/server/src/workspace_migrations/runner.rs#L180-L245)

## Architecture Overview

At a high level, schema evolution flows through these stages:

1. The metadata API or standard-application sync produces a `WorkspaceMigration`.
2. The runner validates configuration guards and locks.
3. For each action, the runner executes both metadata row updates and workspace schema DDL inside one transaction.
4. Expensive follow-up operations are persisted as deferred operations.
5. After commit, the runner invalidates cached workspace maps and increments metadata version if schema changed.
6. A background worker later executes deferred operations safely.

```mermaid
sequenceDiagram
    participant Client as "Caller"
    participant Runner as "WorkspaceMigration Runner"
    participant CorePool as "Core Database Pool"
    participant Transaction as "Single Transaction"
    participant Deferred as "Deferred Operation Queue"
    participant Worker as "Background Worker"
    participant Cache as "Cache Layer"

    Client->>Runner: "run_workspace_migration(...)"
    Runner->>Runner: "validate DDL lock and deferred gating"
    Runner->>CorePool: "begin transaction"
    Runner->>Transaction: "SET LOCAL lock_timeout"
    Runner->>Transaction: "apply_action(action_1)"
    Transaction->>CorePool: "persist core metadata rows"
    Transaction->>CorePool: "execute workspace schema DDL"
    alt Some operations are expensive
        Runner->>Transaction: "persist_deferred_operations(...)"
        Transaction-->>CorePool: "commit"
    else No deferred operations
        Transaction-->>CorePool: "commit"
    end
    Runner->>Cache: "invalidate workspace maps"
    Runner->>CorePool: "increment metadataVersion"
    Note over Worker,Deferred: "Worker polls deferred operations later"
```

**Diagram sources**
- [runner.rs:140-220](file://rust/crates/server/src/workspace_migrations/runner.rs#L140-L220)
- [runner.rs:300-380](file://rust/crates/server/src/workspace_migrations/runner.rs#L300-L380)
- [deferred.rs:140-200](file://rust/crates/server/src/workspace_migrations/deferred.rs#L140-L200)
- [worker.rs:80-170](file://rust/crates/server/src/workspace_migrations/worker.rs#L80-L170)

### Deferred Execution Flow

The system intentionally separates immediate schema mutation from slower operations such as index building, relation validation, full table rebuilds, and cleanup. Deferred operations use a bounded retry/backoff mechanism:

```mermaid
stateDiagram-v2
    [*] --> PENDING
    PENDING --> IN_PROGRESS : "claim"
    IN_PROGRESS --> PENDING : "retry before maximum attempts"
    IN_PROGRESS --> FAILED : "exhausted attempts"
    PENDING --> DONE : "executed successfully"
    FAILED --> PENDING : "admin retry or scheduled backoff"
```

**Diagram sources**
- [deferred.rs:60-140](file://rust/crates/server/src/workspace_migrations/deferred.rs#L60-L140)
- [deferred.rs:140-220](file://rust/crates/server/src/workspace_migrations/deferred.rs#L140-L220)

**Section sources**
- [runner.rs:120-220](file://rust/crates/server/src/workspace_migrations/runner.rs#L120-L220)
- [worker.rs:20-120](file://rust/crates/server/src/workspace_migrations/worker.rs#L20-L120)
- [deferred.rs:60-220](file://rust/crates/server/src/workspace_migrations/deferred.rs#L60-L220)

## Detailed Component Analysis

### Migration Runner

The runner is the central orchestrator for a single `WorkspaceMigration`. Its primary responsibilities are:

- Reject migrations when `workspace_schema_ddl_locked` is enabled.
- Block schema-affecting migrations when another schema-affecting deferred operation is still pending or in progress.
- Resolve the target workspace and application.
- Begin one transaction.
- Apply each action sequentially.
- Persist deferred operations within that transaction.
- Commit only after all actions complete.
- Invalidate caches and bump metadata version afterward.

The preallocated-ID system allows multiple actions created in one migration to reference each other deterministically. When a referenced object or field was already created earlier in the same migration, its UUID is reused instead of issuing new identifiers at lookup time.

```mermaid
flowchart TD
    Start(["Run migration"]) --> CheckLocked["Check DDL lock"]
    CheckLocked --> Locked{"DDL locked?"}
    Locked -->|Yes| FailLocked["Return DDL_LOCKED"]
    Locked -->|No| CheckDeferred["Check in-flight schema-affecting deferred operations"]
    CheckDeferred --> DeferredInFlight{"Schema-affecting work in flight?"}
    DeferredInFlight -->|Yes| FailDeferred["Return DEFERRED_WORKSPACE_MIGRATION_ACTIONS_IN_PROGRESS"]
    DeferredInFlight -->|No| BeginTx["Begin core transaction"]
    BeginTx --> SetTimeout["Set local lock timeout"]
    SetTimeout --> ForEachAction["Iterate actions in order"]
    ForEachAction --> ApplyAction["Apply metadata + DDL"]
    ApplyAction --> DeferredInput{"Any deferred output?"}
    DeferredInput -->|Yes| Accumulate["Collect deferred inputs"]
    DeferredInput -->|No| NextAction["Next action"]
    Accumulate --> NextAction
    NextAction --> DoneActions{"All actions applied?"}
    DoneActions -->|No| ForEachAction
    DoneActions --> MaybePersist["Persist deferred ops (if any)"]
    MaybePersist --> Commit["Commit transaction"]
    Commit --> Invalidate["Invalidate cache"]
    Invalidate --> VersionBump{"Schema-affecting?"}
    VersionBump -->|Yes| BumpVersion["Increment metadataVersion"]
    VersionBump -->|No| Finish(["Return outcome"])
    BumpVersion --> Finish
```

**Diagram sources**
- [runner.rs:140-220](file://rust/crates/server/src/workspace_migrations/runner.rs#L140-L220)
- [runner.rs:380-450](file://rust/crates/server/src/workspace_migrations/runner.rs#L380-L450)

#### Action Dispatch

The runner uses a discriminator based on `MetadataName` and `WorkspaceMigrationActionType`. Every supported triple calls a dedicated function:

| Category | Create Handler | Update Handler | Delete Handler | Deferred Behavior |
|---|---|---|---|---|
| Object metadata | `apply_object_create` | `apply_object_update` | `apply_object_delete` | None directly |
| Field metadata | `apply_field_create` | `apply_field_update` | `apply_field_delete` | May defer FK validation |
| Index metadata | `apply_index_create` | `apply_index_update` | `apply_index_delete` | May defer index build |
| Field metadata option | `apply_option_create/update/delete` | — | — | Not deferred here |
| Search field metadata | `apply_search_field_create/update/delete` | — | — | Influences search vector rebuild |

Unsupported metadata names return `UNSUPPORTED_METADATA_NAME`, ensuring new metadata extensions require explicit runner support.

**Section sources**
- [runner.rs:520-660](file://rust/crates/server/src/workspace_migrations/runner.rs#L520-L660)

#### Preallocated Identifier Propagation

When a migration creates related objects together, later actions can need the identifiers assigned to earlier actions. The runner builds a map from metadata-name + universal-identifier to stable UUID:

1. Object create actions expose their own id plus optionally mapped field ids.
2. Field create actions may carry both a related field and related object universal identifiers.
3. Subsequent lookups prefer preallocated IDs and fall back to the database only when needed.

This avoids inconsistent intermediate states where relation fields reference temporary identifiers that change mid-migration.

**Section sources**
- [runner.rs:201-240](file://rust/crates/server/src/workspace_migrations/runner.rs#L201-L240)
- [runner.rs:660-780](file://rust/crates/server/src/workspace_migrations/runner.rs#L660-L780)

### DDL Generation Pipeline

The DDL layer transforms structured Rust inputs into safe Postgres statements. It never embeds unsanitized field or table names directly.

```mermaid
flowchart TD
    MetadataChange["High-level metadata change"] --> Action["Universal action"]
    Action --> ColumnDef["Column definitions"]
    Action --> ForeignKey["Foreign key definitions"]
    Action --> IndexDef["Index definitions"]
    Action --> EnumOps["Enum operations"]
    ColumnDef --> Sql["Executable SQL"]
    ForeignKey --> Sql
    IndexDef --> Sql
    EnumOps --> Sql
    Sql --> Execute["Execute in transaction"]
```

**Diagram sources**
- [column_defs.rs:100-180](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L100-L180)
- [ddl_column.rs:20-80](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L20-L80)
- [ddl_enum_types.rs:30-90](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L30-L90)
- [runner.rs:1000-1100](file://rust/crates/server/src/workspace_migrations/runner.rs#L1000-L1100)

#### Table Modifications

Table creation always includes a minimal bare identity column when no custom column definitions are provided. Tables are created with `IF NOT EXISTS` for idempotent startup paths, though re-running a previously committed migration still depends on its diff being empty. Table drops allow controlled cascading, and rename operations escape both old and new identifiers.

| Operation | Input Type | Generated SQL Concept | Idempotency |
|---|---|---|---|
| Create table | Table name + column definitions | `CREATE TABLE IF NOT EXISTS schema.table (...)` | Safe for repeated bootstrap |
| Drop table | Table name + cascade flag | `DROP TABLE IF EXISTS schema.table [CASCADE]` | Conditional drop |
| Rename table | Old name + new name | `ALTER TABLE ... RENAME TO ...` | Requires valid existing table |

**Section sources**
- [ddl_table.rs:10-60](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L10-L60)

#### Column Definitions

Columns are described using `WorkspaceSchemaColumnDefinition`. The runner translates universal field metadata into column inputs, then derives:

- Name normalization.
- Base Postgres type.
- Nullable flag.
- Primary-key status.
- Array representation.
- Default value serialization.
- Generated generated column behavior.
- Text-based generated expressions for search vectors.

The supported field type mapping includes scalar types, JSON, arrays, timestamps, enums, text-like families, and special composite or relation handling. Unsupported mappings raise `UNSUPPORTED_FIELD_METADATA_TYPE`.

| Field Metadata Type | Target Column Type | Special Behavior |
|---|---|---|
| `TEXT`, `ARRAY`, legacy rich text variants | `text` / `text[]` | Normalized through text-type helpers |
| `UUID` | `uuid` | Standard identifier |
| `NUMERIC` | `numeric` | Precise numeric storage |
| `NUMBER`, `POSITION` | `float` | Float8-style approximation |
| `BOOLEAN` | `boolean` | Native boolean |
| `DATE_TIME` | `timestamptz` | Timezone-aware timestamp |
| `DATE` | `date` | Date-only |
| `FILES`, `RAW_JSON` | `jsonb` | JSONB |
| `TS_VECTOR` | `tsvector` | Generated expression or special column |
| `RELATION`, `MORPH_RELATION`, composites | Not plain columns | Handled through joins, morph columns, or composite flattening |

Array flags are derived from the underlying field type: for example, array-backed fields and multi-select options produce array-typed columns. Composite columns are flattened into multiple columns, each inheriting sensible defaults and nullability.

**Section sources**
- [column_defs.rs:30-140](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L30-L140)
- [column_defs.rs:140-220](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L140-L220)

#### Foreign Keys and Relations

Relation handling follows data-model conventions:

- Many-to-one relations add a `<fieldName>Id` column of type `uuid`.
- Other relation directions do not necessarily add a join column at the field level; they are represented by metadata relationships and query-layer logic.
- Foreign keys are added separately from column definition, pointing to the referenced object’s table.
- Delete behavior comes from field settings and defaults to `CASCADE`.

```mermaid
flowchart TD
    RelationField["RELATION field"] --> Direction{"Many-to-one?"}
    Direction -->|No| NoJoin["No extra column at field level"]
    Direction -->|Yes| JoinCol["Add <name>Id uuid column"]
    JoinCol --> FK["Create foreign key constraint"]
    FK --> OnDelete["Map onDelete action"]
    OnDelete --> RefTable["Reference target table via object metadata"]
```

**Diagram sources**
- [runner.rs:1100-1240](file://rust/crates/server/src/workspace_migrations/runner.rs#L1100-L1240)

Delete-on-action mapping includes:

| Setting | SQL behavior |
|---|---|
| Undefined or `CASCADE` | `ON DELETE CASCADE` |
| `SET_NULL` | `ON DELETE SET NULL` |
| `RESTRICT` | `ON DELETE RESTRICT` |
| `NO_ACTION` | `ON DELETE NO ACTION` |

**Section sources**
- [runner.rs:1100-1240](file://rust/crates/server/src/workspace_migrations/runner.rs#L1100-L1240)
- [workspace-migrations.md:380-441](file://rust/research/workspace-migrations.md#L380-L441)

#### Enum Types

Select, multi-select, rating, and specific composite enum properties produce schema-qualified Postgres enums. Enum creation requires at least one value; renaming and dropping are supported through the enum DDL primitives. Value addition supports ordered placement relative to another value.

Enum changes can trigger either:

- Direct `CREATE TYPE` when the enum is first introduced.
- `ALTER TYPE ... ADD VALUE` / `RENAME VALUE` / `DROP VALUE` when values evolve.
- Column casting using `'<literal>'::schema.enum_name`.

Re-running a migration that already created an enum fails at the first duplicate enum unless the diff naturally resolves to an empty set on the second run.

**Section sources**
- [ddl_enum_types.rs:1-160](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L1-L160)
- [runner.rs:1160-1220](file://rust/crates/server/src/workspace_migrations/runner.rs#L1160-L1220)

#### Indexes

Indexes can be marked deferrable. This allows index creation to remain lightweight during an immediate schema update while delegating the potentially expensive build phase to the background worker. Index updates are generally expressed as a drop-then-create pattern to avoid partial-constraint ambiguity.

**Section sources**
- [deferred.rs:80-140](file://rust/crates/server/src/workspace_migrations/deferred.rs#L80-L140)
- [workspace-migrations.md:400-441](file://rust/research/workspace-migrations.md#L400-L441)

#### Search Vector Generation

The search vector system computes a generated expression from configured searchable fields. The order of search fields matters because positions determine concatenation order. Composite fields expand into their searchable subcolumns; special processing exists for phone numbers, links, emails, and similar structured text fields.

Unsafe expressions are rejected at the column-definition stage through an assertion helper, preventing arbitrary function injection through `tsvector` expressions.

**Section sources**
- [tsvector.rs:1-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L1-L200)
- [runner.rs:740-780](file://rust/crates/server/src/workspace_migrations/runner.rs#L740-L780)

### Deferred Worker

The background worker periodically scans the deferred operation queue and processes work for each workspace independently. Important constants include:

| Constant | Purpose | Value or Meaning |
|---|---|---|
| `DEFERRED_POLL_INTERVAL` | Base sleep between queue passes | 5 seconds |
| `DEFERRED_POLL_JITTER_MAX` | Random jitter bound | 500 milliseconds |
| `DEFERRED_CLAIM_BATCH` | Maximum operations claimed per pass | 10 |
| `STALE_RECOVERY_EVERY_TICKS` | Frequency of stale-in-progress recovery | 120 ticks |
| `MAX_ATTEMPTS` | Maximum retries before marking operation failed | 3 |
| `INITIAL_BACKOFF_MS` | Initial exponential backoff interval | 30 seconds |

The worker loop:

1. Attempts stale recovery once at startup and periodically thereafter.
2. Sleeps with randomized jitter.
3. Claims pending operations in batch order.
4. Executes them one by one.
5. Reports and stops on failure but still returns the count processed so far.

Backoff ensures transient failures do not immediately thrash the queue. Exponential backoff grows by doubling attempts up to a capped exponent.

```mermaid
flowchart TD
    Start(["Worker start"]) --> RecoverStale["Reset stale in-progress operations"]
    RecoverStale --> Tick["Sleep with jitter"]
    Tick --> Claim["Claim pending backlog"]
    Claim --> Empty{"Any claimed?"}
    Empty -->|No| SleepAgain["Sleep again"]
    Empty -->|Yes| ExecuteOne["Execute next operation"]
    ExecuteOne --> Success{"Success?"}
    Success -->|Yes| Count["Increment executed count"]
    Success -->|No| StopPass["Stop this workspace pass"]
    Count --> Claim
    SleepAgain --> RecoverStale
    StopPass --> RecoverStale
```

**Diagram sources**
- [worker.rs:20-120](file://rust/crates/server/src/workspace_migrations/worker.rs#L20-L120)
- [deferred.rs:140-220](file://rust/crates/server/src/workspace_migrations/deferred.rs#L140-L220)

**Section sources**
- [worker.rs:1-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L197)

### Deferred Operation Persistence and Recovery

Deferred operations are persisted in `core.deferredWorkspaceOperation` inside the same transaction that runs the main migration. Their position column guarantees stable ordering for a workspace. Each operation records its name, payload, application identifier, attempt count, last error, and execution state.

Operation names define what kind of work remains:

| Operation | Purpose |
|---|---|
| `build_index` | Build indexes without blocking table or column creation |
| `validate_foreign_key` | Validate foreign-key integrity after bulk changes |
| `rebuild_object` | Rebuild an object table with new schema shape |
| `delete_logic_function_resources` | Cleanup logic-function resources |
| `delete_workflow_runs` | Cleanup workflow runs |
| `compute_record_access_group_ids` | Recalculate access-group permission tables |
| `compute_stored_formula_fields` | Recompute formula-field outputs |

Schema-affecting operations gate new schema-altering migrations. If a `build_index`, `validate_foreign_key`, or `rebuild_object` operation is still pending or in progress, subsequent schema-affecting migrations are rejected until the prior work completes.

Recovery mechanisms include:

- Exponential backoff on claim queries.
- Stale recovery for possibly orphaned in-progress operations.
- Admin commands or cron jobs for failing cases.
- Distinct workspace ordering so operations execute in order per workspace.

**Section sources**
- [deferred.rs:1-140](file://rust/crates/server/src/workspace_migrations/deferred.rs#L1-L140)
- [deferred.rs:140-220](file://rust/crates/server/src/workspace_migrations/deferred.rs#L140-L220)

## Dependency Analysis

### Runner Dependencies

The runner depends on several internal modules and external state:

```mermaid
classDiagram
    class Runner {
        +run_workspace_migration(state, input) Result
        +resolve_workspace_runtime(core_pool, workspace_id, application_id) Result
        +bump_metadata_version(pool, workspace_id) Result
        -apply_action(connection, runtime, action, should_defer, preallocated) Result
    }

    class Deferred {
        +has_in_flight_schema_affecting(state, workspace_id) bool
        +persist_many(transaction, workspace_id, inputs) Result
        +claim_pending_backback(state, workspace_id, limit) Vec
        +next_attempt_backoff_ms(attempts) u64
    }

    class ColumnDefs {
        +field_metadata_type_to_column_type(type) string
        +WorkspaceSchemaColumnDefinition
        +FlatFieldColumnInput
    }

    class DdlTable {
        +create_table_sql(...)
        +drop_table_sql(...)
    }

    class DdlColumn {
        +add_columns_sql(...)
        +alter_column_default_sql(...)
    }

    class DdlEnum {
        +create_enum_sql(...)
        +upsert_enum_value_sql(...)
    }

    Runner --> Deferred : "persist + gate"
    Runner --> ColumnDefs : "type + definition mapping"
    Runner --> DdlTable : "table DDL"
    Runner --> DdlColumn : "column DDL"
    Runner --> DdlEnum : "enum DDL"
```

**Diagram sources**
- [runner.rs:120-240](file://rust/crates/server/src/workspace_migrations/runner.rs#L120-L240)
- [deferred.rs:80-220](file://rust/crates/server/src/workspace_migrations/deferred.rs#L80-L220)
- [column_defs.rs:80-180](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L80-L180)
- [ddl_table.rs:20-60](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L20-L60)
- [ddl_column.rs:20-120](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L20-L120)
- [ddl_enum_types.rs:30-160](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L30-L160)

### Metadata Engine Integration

The Rust runner imports common action shapes from `crate::metadata`:

- `MetadataName`.
- `UniversalAction`.
- `UniversalCreateAction`, `UniversalUpdateAction`, `UniversalDeleteAction`.
- `UniversalFlatEntity`.
- `WorkspaceMigration`.
- `WorkspaceMigrationActionType`.
- Flat field/object/index metadata types.

The metadata layer is responsible for building the migration itself—comparing desired and current metadata, computing builders, aggregating actions, and enforcing ordering. The runner is not responsible for deciding which fields to change; it executes a prepared action sequence safely.

```mermaid
graph LR
    MetaApi["Metadata API / Services"] --> Builders["Builders & Aggregators"]
    Builders --> Migration["WorkspaceMigration"]
    Migration --> Runner["Runner"]
    Runner --> CoreTables["core.* metadata tables"]
    Runner --> WorkspaceSchema["Per-workspace schema"]
```

**Diagram sources**
- [runner.rs:1-50](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L50)
- [server_metadata_mod.rs:1-11](file://rust/crates/server/src/metadata/mod.rs#L1-L11)
- [workspace-migrations.md:200-400](file://rust/research/workspace-migrations.md#L200-L400)

**Section sources**
- [runner.rs:1-80](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L80)
- [server_metadata_mod.rs:1-11](file://rust/crates/server/src/metadata/mod.rs#L1-L11)
- [workspace-migrations.md:200-441](file://rust/research/workspace-migrations.md#L200-L441)

## Performance Considerations

### Large Workspaces

For large workspaces, the most important distinction is between immediate DDL and deferred operations:

- Immediate steps modify schemas inside a transaction and should remain fast enough for normal operational latency.
- Heavy index builds, full-object rebuilds, formula recomputation, and large relation validations are typically deferred.
- Gating prevents overlapping schema mutations from compounding lock contention.

The runner limits destructive waits by setting a short local lock timeout inside the transaction. This helps detect locking scenarios early rather than hanging indefinitely.

### Concurrent Migrations

Concurrent migration safety relies on three mechanisms:

1. Per-workspace deferred-operation gating blocks new schema-affecting migrations when schema-affecting deferred work is pending.
2. A single-core database transaction covers each migration.
3. Deferred operations are ordered per workspace using a monotonic position column.

This does not make all concurrent operations globally conflict-free. Applications should still serialize long-running migrations around deployment boundaries when necessary.

### Cache and Metadata Versioning

After successful completion, the runner invalidates workspace maps. If the migration affected access-groups, it also rebuilds access groups after invalidation. Schema-affecting migrations increment `core.workspace.metadataVersion`; clients can use that version to invalidate frontend or client-side metadata caches.

**Section sources**
- [runner.rs:300-380](file://rust/crates/server/src/workspace_migrations/runner.rs#L300-L380)
- [worker.rs:20-120](file://rust/crates/server/src/workspace_migrations/worker.rs#L20-L120)
- [deferred.rs:60-140](file://rust/crates/server/src/workspace_migrations/deferred.rs#L60-L140)

## Troubleshooting Guide

### DDL Lock Confusion

If a caller sees `DDL_LOCKED`, verify the server configuration that controls whether workspace schema DDL is allowed. This flag intentionally disables runtime workspace schema mutations on managed instances.

**Recommended checks:**

- Inspect the instance configuration flag controlling `workspace_schema_ddl_locked`.
- Confirm the migration call path is not blocked by an unrelated guard.
- For planned deployments, temporarily allow DDL or prepare schema changes differently.

### Deferred Operations Blocking Migration

If a migration fails with `DEFERRED_WORKSPACE_MIGRATION_ACTIONS_IN_PROGRESS`, there is likely an older schema-affecting operation still pending or running.

**Recommended checks:**

- Query the deferred operation table for the workspace.
- Look for `PENDING` or `IN_PROGRESS` rows with names like `build_index`, `validate_foreign_key`, or `rebuild_object`.
- Allow the background worker to process them, or invoke administrative recovery commands if the worker appears stuck.

### Failed Migration State

Because DDL runs inside a transaction, most partial changes roll back. However, handlers may delete already-inserted `core` rows for rollback compensation. Re-running a migration usually works because the diff becomes empty on the next evaluation, not because every SQL statement is fully idempotent.

Enum creation is an exception: it is not guarded by `CREATE TYPE IF NOT EXISTS`, so a failed-but-partially-committed migration could leave an enum partially evolved. In practice, rollback should have discarded the transaction, but operators should audit enum names after real failures.

**Recommended checks:**

- Review the transaction log around the failing action index.
- Inspect cache invalidation logs.
- Re-run the migration after resolving the underlying issue.
- Verify enum existence and values for select/multi-select/rating fields.

### Background Worker Stall

If queued operations are not completing:

1. Check whether the deferred worker process is alive.
2. Verify database connectivity and permissions for the deferred queue.
3. Look for repeated `FAILED` entries indicating unrecoverable payloads.
4. Use admin commands to reset stale in-progress rows when workers crashed mid-execution.

**Section sources**
- [runner.rs:140-220](file://rust/crates/server/src/workspace_migrations/runner.rs#L140-L220)
- [runner.rs:430-475](file://rust/crates/server/src/workspace_migrations/runner.rs#L430-L475)
- [worker.rs:120-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L120-L197)
- [deferred.rs:80-140](file://rust/crates/server/src/workspace_migrations/deferred.rs#L80-L140)

## Conclusion

Nudge’s workspace migration system replaces manual DDL workflows with a deterministic transformation chain:

- High-level metadata changes are converted into universal actions.
- Actions are ordered and aggregated according to dependency contracts.
- The runner applies metadata row mutations and workspace schema changes in a single transaction.
- Expensive operations are deferred and later processed by a robust background worker.
- Cache and metadata-version updates keep client and service-side views consistent.

The separation between metadata generation and DDL execution makes schema evolution safer, auditable, and maintainable. Adding new feature-specific schema evolution should extend the metadata builder and handler layers while respecting the runner’s dispatch model, transaction guarantees, deferred queue contract, and column/enum/index DDL generation rules.