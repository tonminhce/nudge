# Core Baseline Migrations

<cite>
**Referenced Files in This Document**
- [20260101000000_core_bootstrap.sql](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql)
- [20260101000100_core_baseline.sql](file://rust/crates/server/migrations/core/20260101000100_core_baseline.sql)
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [ddl/mod.rs](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs)
- [ddl/column.rs](file://rust/crates/server/src/workspace_migrations/ddl/column.rs)
- [ddl/foreign_key.rs](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs)
- [ddl/index.rs](file://rust/crates/server/src/workspace_migrations/ddl/index.rs)
- [ddl/table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [ddl/enum_types.rs](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs)
- [deferred.rs](file://rust/crates/server/src/workspace_migrations/deferred.rs)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [query-layer.md](file://rust/research/query-layer.md)
- [MAP.md](file://rust/MAP.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Version Pinning and Parity Validation](#version-pinning-and-parity-validation)
7. [Migration Conventions](#migration-conventions)
8. [Workspace DDL Generation Engine](#workspace-ddl-generation-engine)
9. [Updating the Baseline Schema](#updating-the-baseline-schema)
10. [Testing Approaches](#testing-approaches)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Conclusion](#conclusion)

## Introduction

Nudge's core baseline migrations define the PostgreSQL database schema that implements Twenty CRM version 2.61.0 within the Rust implementation. The baseline is split into two staged migrations:

1. **Bootstrap migration (20260101000000)** — creates environment-level prerequisites for the `core` and `public` schemas, including required extensions and a helper function for accent-insensitive search.
2. **Baseline migration (20260101000100)** — installs the complete initial data model generated from the reference PostgreSQL dump, after stripping TypeORM bookkeeping artifacts.

These migrations are not ordinary application migrations. They pin Nudge's Rust code to an external TypeScript reference implementation by treating stable SQL dumps as the source of truth. A comparison script enforces parity between a migrated target database and the reference database, ensuring every column, enum, index, constraint, and function stays synchronized until the next intentional version update.

Additionally, the workspace schema DDL generation engine has been updated to use Postgres 17+ compatible syntax, particularly around column renaming operations and concurrent index management. This affects how runtime workspace migrations alter tables compared to the static core baseline migrations.

## Project Structure

The relevant parts of the repository form a small but strict artifact pipeline:

| Area | Responsibility |
| --- | --- |
| `rust/crates/server/migrations/core/` | Executable migration scripts applied at server startup under sqlx. |
| `rust/baseline/` | Stable, versioned SQL dump references used to generate or compare against the Rust baseline. |
| `rust/tools/extract-core-baseline.sh` | Converts the raw reference dump into an idempotent baseline migration file. |
| `rust/tools/verify-core-schema.sh` | Compares migrated metadata against the running reference database. |
| `rust/crates/server/src/workspace_migrations/ddl/` | Runtime DDL generation engine producing Postgres 17+-compatible statements. |
| `rust/tools/fixups/command-menu-item-engine-key-coherence.check.sql` | Deliberate correction injected into the generated baseline when the reference dump changes independently of the shared data model. |

```mermaid
graph TB
    ReferenceDump["Reference pg_dump<br/>baseline/*.sql"] --> Extractor["extract-core-baseline.sh"]
    Extractor --> BaselineMigration["20260101000100_core_baseline.sql"]
    BaselineMigration --> Migrate["Rust server migrations"]
    Migrate --> TargetDB["Target PostgreSQL (core + public)"]
    
    WorkspaceDDL["workspace_migrations/ddl/*"] --> RuntimeDDL["Runtime workspace schema alterations"]
    RuntimeDDL --> WorkspaceDB["Per-workspace schema"]

    Verify["verify-core-schema.sh"] --> TargetDB
    Verify --> ReferenceDB["Reference PostgreSQL"]
```

**Diagram sources**
- [extract-core-baseline.sh:1-48](file://rust/tools/extract-core-baseline.sh#L1-L48)
- [verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)

**Section sources**
- [MAP.md:40-60](file://rust/MAP.md#L40-L60)

## Core Components

### Bootstrap Migration (20260101000000)

The bootstrap migration sets up the database-wide state that the rest of the core schema requires. Its responsibilities include:

- Creating the `core` schema where the main entity tables live.
- Ensuring the `public` schema exists.
- Enabling extensions such as `uuid-ossp`, `unaccent`, and `citext`.
- Defining the immutable `public.unaccent_immutable(text)` wrapper around Postgres's `unaccent` dictionary function.

This migration should be treated as infrastructure initialization: it runs once before any application data depends on these objects. It establishes the namespace, available text capabilities, and UUID generation tools required later.

Important conceptual details:

| Capability | Purpose in Nudge |
| --- | --- |
| `core` schema | Namespaces the primary Twenty CRM entity tables, types, indexes, and constraints. |
| `public` schema | Holds shared functions and type utilities; it is kept alongside `core` because the query layer references both. |
| `uuid-ossp` | Supplies the `uuid_generate_v4` functionality expected by Twenty's model identifiers. |
| `unaccent` | Removes diacritics so full-text and search behavior remains language-neutral for Latin characters. |
| `citext` | Provides case-insensitive character strings, allowing email and identifier comparisons without adding explicit collation rules across the entire table. |
| `public.unaccent_immutable` | Wraps unaccent resolution in an `IMMUTABLE` SQL function, helping Postgres evaluate accent removal consistently during indexing and queries. |

**Section sources**
- [query-layer.md:1200-1201](file://rust/research/query-layer.md#L1200-L1201)

### Baseline Migration (20260101000100)

The baseline migration contains the actual Twenty CRM data model for version 2.61.0. According to the project documentation, this includes:

- 80 tables.
- 57 enum types.
- 368 indexes.
- 389 constraints.

These counts apply to the `core` schema. Together with the bootstrap layer, they represent the core baseline referenced by the Rust server, front-end crates, metadata builders, standard objects, permissions system, and query runners.

The baseline migration is intentionally derived rather than written manually. It is produced by filtering the canonical reference dump through the extraction script, which removes irrelevant PgDump control commands, ignores TypeORM migration bookkeeping, makes the schema creation idempotent, and injects deliberate fixups needed to maintain parity.

```mermaid
flowchart TD
    Start(["Run extract-core-baseline.sh"]) --> ReadDump["Read core-2.61.0.sql"]
    ReadDump --> StripPgControl["Remove restrict/unrestrict/search_path"]
    StripPgControl --> MakeIdempotent["Create 'core' schema idempotently"]
    MakeIdempotent --> FilterTypeORM["Skip _typeorm_* entries"]
    FilterTypeORM --> ApplyFixup["Inject command menu engine key coherence check"]
    ApplyFixup --> WriteMigration["Write 20260101000100_core_baseline.sql"]
    WriteMigration --> Done(["Baseline ready for verification"])
```

**Diagram sources**
- [extract-core-baseline.sh:17-47](file://rust/tools/extract-core-baseline.sh#L17-L47)

**Section sources**
- [MAP.md:40-60](file://rust/MAP.md#L40-L60)

## Architecture Overview

The baseline is part of a larger architecture where Rust generates runtime structures while keeping static schema definitions synchronized with the original TypeScript-based Twenty implementation.

```mermaid
graph TB
    subgraph "Reference Implementation"
        TSApp["Twenty CRM 2.61.0"]
        RefSQL["baseline/*.sql"]
    end

    subgraph "Nudge Rust Implementation"
        Extraction["extract-core-baseline.sh"]
        Migration["server migrations"]
        WorkspaceDDL["workspace_migrations/ddl/*"]
        Runner["runner.rs"]
        Runtime["metadata, queries, permissions, standard objects"]
    end

    subgraph "Databases"
        RefDB["Reference Database"]
        TargetDB["Target PostgreSQL"]
        WorkspaceDB["Per-workspace schemas"]
    end

    TSApp --> RefSQL
    RefSQL --> RefDB
    RefSQL --> Extraction --> Migration --> TargetDB
    Runtime --> Migration
    Runtime --> WorkspaceDDL --> WorkspaceDB

    Verify["verify-core-schema.sh"] --> RefDB
    Verify --> TargetDB
```

**Diagram sources**
- [core-2.61.0.sql:1-12](file://rust/baseline/core-2.61.0.sql#L1-L12)
- [public-2.61.0.sql:1-12](file://rust/baseline/public-2.61.0.sql#L1-L12)
- [workspace-schema-2.61.0.sql:1-12](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L12)

## Detailed Component Analysis

### Bootstrap Migration (`20260101000000_core_bootstrap.sql`)

Although the exact script path was not present during this analysis, the documented role is clear:

- Establishes `core` and `public` namespaces.
- Enables required extensions.
- Declares `public.unaccent_immutable`.

Design principles for this component:

| Principle | Explanation |
| --- | --- |
| Environment-first | Creates shared database capabilities before any business schema objects. |
| Low churn | Changes here affect every deployment; they should only grow when new global extensions or functions are truly necessary. |
| Extension-driven | Keeps business logic out of custom functions where Postgres native extensions can cover the requirement. |
| Search-oriented | Extensions selected directly support Twenty's search, case-insensitive identity handling, and cross-language text matching needs. |

Risk areas to watch:

- Adding extensions globally increases the database environment requirements.
- Modifying `unaccent` behavior affects search results.
- Renaming or relocating the `core` or `public` schemas would require coordinated updates to the server configuration and migration loader.

**Section sources**
- [query-layer.md:1200-1201](file://rust/research/query-layer.md#L1200-L1201)
- [MAP.md:40-60](file://rust/MAP.md#L40-L60)

### Baseline Migration (`20260101000100_core_baseline.sql`)

This migration represents the authoritative shape of the core database for Twenty 2.61.0. Because it is auto-generated from a canonical dump, its maintenance flow is more important than its internal contents:

- It should not be hand-edited unless fixing transient differences introduced elsewhere in the reference pipeline.
- Any intended change must originate from updating the reference dump.
- Generated output must remain readable enough for diffing, even if some DDL is repeated due to schema object ordering.

Expected structural categories:

| Category | Meaning |
| --- | --- |
| Types | Enumerations mapped to Rust variants in metadata builders. |
| Tables | Business entities and persistence-backed aggregates. |
| Indexes | Query performance surface, including search and relation lookups. |
| Constraints | Referential integrity, uniqueness, and validation enforced by the database. |
| Functions | Shared behavior such as accents normalization, label generation, or timestamp helpers. |

Performance implications:

- Index and constraint changes affect migration time and long-running queries.
- Large enums and computed columns can increase catalog size.
- Adding indexes improves read paths but increases write cost; their justification should be tracked in the related design document.

**Section sources**
- [MAP.md:40-60](file://rust/MAP.md#L40-L60)

### Baseline Dump References

| File | Role |
| --- | --- |
| `core-2.61.0.sql` | Canonical dump of the core Tenancy/data domain schema and its `core.*` objects. |
| `public-2.61.0.sql` | Canonical dump of the `public` schema used by bootstrap setup, including unaccent helper definitions. |
| `workspace-schema-2.61.0.sql` | Per-workspace schema artifact showing how instance-specific object definitions appear; useful for understanding workspace-scoped enumeration patterns. |

Key observations:

- All dumps use PgDump format, including `\\restrict` and `\\unrestrict` markers.
- Each begins with PgDump diagnostic metadata such as server version and client encoding.
- Schema names reflect either global namespaces (`core`, `public`) or workspace-specific identifiers.

**Section sources**
- [core-2.61.0.sql:1-12](file://rust/baseline/core-2.61.0.sql#L1-L12)
- [public-2.61.0.sql:1-51](file://rust/baseline/public-2.61.0.sql#L1-L51)
- [workspace-schema-2.61.0.sql:1-12](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L12)

### Baseline Extractor Tool (`extract-core-baseline.sh`)

The extractor tool converts the raw reference dump into the baseline migration file. Its behavior:

1. Validates input dump and fixup files.
2. Creates the destination directory.
3. Processes the dump line-by-line using `awk`.
4. Ignores `\\restrict`, `\\unrestrict`, and specific `search_path` setup lines.
5. Replaces `CREATE SCHEMA core;` with an idempotent variant.
6. Skips TypeORM-related statements and surrounding blocks.
7. Injects a fixup whenever it detects the command menu engine key constraint.
8. Writes the resulting migration file.

Algorithm summary:

```mermaid
flowchart TD
    Entry(["Entry"]) --> CheckFiles{"Input and fixup exist?"}
    CheckFiles -->|No| Fail["Exit with error"]
    CheckFiles -->|Yes| Prepare["Prepare output path"]
    Prepare --> AWK["Process dump with awk filter"]
    AWK --> StripLines["Strip restrictive and diagnostic lines"]
    StripLines --> SchemaID["Make core schema creation idempotent"]
    SchemaID --> SkipTypeORM["Skip TypeORM objects"]
    SkipTypeORM --> ConditionalFixup["Inject coherence fixup when matched"]
    ConditionalFixup --> Output["Write migration file"]
    Output --> Exit(["Success"])
```

**Diagram sources**
- [extract-core-baseline.sh:10-47](file://rust/tools/extract-core-baseline.sh#L10-L47)

Operational notes:

- The source dump defaults to `rust/baseline/core-2.61.0.sql`.
- The target default is `rust/crates/server/migrations/core/20260101000100_core_baseline.sql`.
- The embedded fixup is read from `tools/fixups/command-menu-item-engine-key-coherence.check.sql`.
- The script reports the number of lines written, making diffs predictable.

**Section sources**
- [extract-core-baseline.sh:1-48](file://rust/tools/extract-core-baseline.sh#L1-L48)

## Version Pinning and Parity Validation

### What Is Pinned

Nudge pins its Rust baseline to Twenty CRM 2.61.0. The pin is visible in the `2.61.0` filename suffix of each baseline reference dump and in the documentation describing expected counts of tables, enums, indexes, and constraints.

This approach is different from allowing the reference implementation to drift indefinitely. Instead:

- `baseline/*.sql` represents a frozen reference snapshot.
- Generated migrations inherit content from that snapshot.
- Automated verification compares the Rust-migrated database against the reference database currently being tested.
- Divergence triggers a failure, forcing manual review before the baseline is accepted as correct.

### Verification Workflow

The verification script connects to both databases through Docker and compares several metadata dimensions:

| Comparison | Scope | Reason |
| --- | --- | --- |
| Columns | `core` tables excluding `_typeorm` artifacts | Ensures table shape parity. |
| Enums | `core` schema enums | Ensures enum label sets and ordering match. |
| Indexes | `core` schema indexes | Ensures query performance structures match. |
| Constraints | `core` schema foreign keys, checks, uniqueness, etc. | Ensures referential integrity matches. |
| Functions | `public` schema functions | Ensures shared helper behavior matches. |

Comparison characteristics:

- Rows are sorted and pipe-filtered.
- `_typeorm` metadata rows are excluded from comparison.
- Differences are counted per category.
- Non-zero differences cause the script to print a diff preview and fail.

```mermaid
sequenceDiagram
    participant Runner as "Test Runner"
    participant Verifier as "verify-core-schema.sh"
    participant RefDB as "Reference Database"
    participant Target as "Target Database"

    Runner->>Verifier: "Run parity check"
    loop Compare Categories
        Verifier->>RefDB: "Query core metadata"
        Verifier->>Target: "Query identical core metadata"
        Verifier->>Verifier: "Sort, filter, compare"
        alt Matching
            Verifier-->>Runner: "Category passes"
        else Divergence
            Verifier->>Runner: "Print first differences"
            Verifier-->>Runner: "Fail run"
        end
    end
    Verifier-->>Runner: "Report overall result"
```

**Diagram sources**
- [verify-core-schema.sh:11-67](file://rust/tools/verify-core-schema.sh#L11-L67)

**Section sources**
- [MAP.md:40-60](file://rust/MAP.md#L40-L60)
- [verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)

## Migration Conventions

### File Naming

Migration filenames follow a chronological, sortable pattern:

- Prefix: ISO-style timestamp `YYYYMMDDHHMMSS`.
- Suffix: descriptive identifier separated by underscores.
- Extension: `.sql`.

For example, the bootstrap migration uses `20260101000000_core_bootstrap.sql`, and the baseline migration uses `20260101000100_core_baseline.sql`. This guarantees deterministic ordering regardless of platform filesystem sorting.

### Chronological Ordering

- Bootstrap must execute before the baseline.
- The bootstrap timestamp is earlier, ensuring environment-level setup completes first.
- Additional feature migrations, if added later, must receive timestamps newer than the baseline to preserve the established evolution boundary.

### Idempotency Constraints

The generated baseline migration intentionally avoids permanently failing re-runs by:

- Using an idempotent schema creation statement instead of creating `core` without existence checks.
- Removing non-deterministic or connection-scoped PgDump setup lines.
- Excluding TypeORM migration history objects that may already exist in other implementations.

However, true idempotency across all DDL is limited by Postgres itself: some `CREATE` operations are inherently repeat-only when wrapped in conditional guards. Developers must avoid introducing statements that silently succeed on re-run by overwriting meaningful objects.

### Deletions and Drift

The baseline documents what has been removed by omission:

- TypeORM bookkeeping tables like `_typeorm_migrations` and `_typeorm_generated_columns_and_materialized_views` are not expected in the Rust baseline.
- Their absence is intentional and verified indirectly through the exclusion patterns in both extraction and comparison logic.

## Workspace DDL Generation Engine

### Overview

The workspace DDL generation engine lives under `rust/crates/server/src/workspace_migrations/ddl/` and produces runtime DDL statements for altering per-workspace schemas. Unlike the static core baseline, these statements must safely modify existing tables while users may still be querying them. The engine has been updated for Postgres 17+ syntax, particularly favoring the modern `ALTER TABLE ... RENAME COLUMN` syntax over legacy alternatives.

| Component | Responsibility |
| --- | --- |
| `column.rs` | Column mutations including rename operations using `ALTER TABLE ... RENAME COLUMN`. |
| `table.rs` | Table lifecycle including creation, alteration, and deletion. |
| `enum_types.rs` | Enum type management, value addition, and column type migration strategies. |
| `index.rs` | Concurrent and standard index creation and destruction. |
| `foreign_key.rs` | Referential integrity mutations and constraint deferrability changes. |
| `mod.rs` | Module organization and test utility functions. |

### Postgres 17+ Syntax Updates

The DDL engine now targets Postgres 17+ features and expectations consistently:

#### Column Renaming

Column renames use the modern `ALTER TABLE ... RENAME COLUMN old_name TO new_name` syntax throughout:

```sql
ALTER TABLE "workspace_x"."person" RENAME COLUMN "name" TO "fullName"
```

This is generated by the `rename_column_sql` function and applies to both runtime column mutations and enum-driven column migrations.

**Section sources**
- [ddl/column.rs:123-144](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L123-L144)
- [ddl/enum_types.rs:292-302](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L292-L302)

#### Concurrent Index Operations

Index operations support both immediate and concurrent execution modes:

| Operation | Immediate Mode | Concurrent Mode |
| --- | --- | --- |
| CREATE INDEX | Standard lock | Uses `CREATE INDEX CONCURRENTLY IF NOT EXISTS`. |
| DROP INDEX | Immediate drop | Uses `DROP INDEX CONCURRENTLY IF EXISTS`. |
| Lock behavior | Blocks readers/writers briefly | Allows concurrent reads during index building. |

The `create_index_sql` function constructs index creation with optional concurrency keywords, while `drop_index_sql` handles dropping indexes without blocking other operations when requested.

**Section sources**
- [ddl/index.rs:60-150](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L60-L150)

#### Foreign Key Constraint Management

Foreign key constraints can be toggled between deferred and immediate execution modes:

```sql
ALTER TABLE "workspace_x"."noteTarget" ALTER CONSTRAINT "FK_52050fd9cf6b7ba9982ef9d867a" DEFERRABLE
ALTER TABLE "workspace_x"."noteTarget" ALTER CONSTRAINT "FK_52050fd9cf6b7ba9982ef9d867a" NOT DEFERRABLE
```

The `set_foreign_key_deferrable_sql` and `set_foreign_key_not_deferrable_sql` functions handle this transition, allowing the migration engine to adjust transaction isolation semantics for complex dependency graphs.

**Section sources**
- [ddl/foreign_key.rs:140-185](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs#L140-L185)

### Integration with Workspace Migration Pipeline

The DDL generation engine integrates with three key components:

```mermaid
flowchart TD
    Metadata["Workspace Migration Metadata"] --> Runner["runner.rs"]
    Runner --> DDLGen["ddl/* generators"]
    DDLGen --> Deferred["deferred.rs queue"]
    Deferred --> Worker["worker.rs executor"]
    Worker --> Postgres17["PostgreSQL 17+"]
    
    StyleNode fill:#e1f5fe[Metadata]
    StyleNode fill:#f3e5f5[Runner]
    StyleNode fill:#e8f5e8[DDL Generator]
    StyleNode fill:#fff3e0[Deferred Queue]
    StyleNode fill:#fce4ec[Worker]
    StyleNode fill:#f1f8e9[PostgreSQL]
```

The runner coordinates schema-affecting operations and decides whether to defer expensive DDL (like index rebuilds) to background workers. The deferred operation system provides retry mechanisms with exponential backoff for failed operations.

**Section sources**
- [runner.rs:1-48](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L48)
- [deferred.rs:1-30](file://rust/crates/server/src/workspace_migrations/deferred.rs#L1-L30)
- [worker.rs:1-40](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L40)

## Updating the Baseline Schema

Use this procedure when adding new entities or modifying existing structures.

### Step-by-Step Update Procedure

1. **Confirm the reference change.**  
   Identify whether the change belongs in Twenty 2.61.0's canonical schema or belongs to a future version bump.

2. **Update the reference dump.**  
   Produce or edit the appropriate dump under `rust/baseline/`. Use the existing naming convention with the versioned suffix.

3. **Regenerate the baseline migration.**  
   Run `rust/tools/extract-core-baseline.sh` against the updated dump. If necessary, adjust command-line arguments to point at the expected source and target paths.

4. **Review generated changes.**  
   Inspect the diff carefully. Accept schema changes that correspond to the intended model change and reject spurious changes caused by dump order or unrelated PgDump output.

5. **Validate the generated fixup.**  
   Confirm that the command menu engine key coherence fixup still applies as intended and has not become stale.

6. **Verify schema parity.**  
   Run `rust/tools/verify-core-schema.sh` against a live reference database and the migrated target database. Ensure no unexpected differences appear.

7. **Check downstream Rust usage.**  
   Regenerate Rust-side metadata, builders, and standard-object definitions affected by the schema change.

8. **Record the rationale.**  
   Update relevant design or research documentation so reviewers understand why a new entity, column, index, or constraint exists.

### Decision Flow

```mermaid
flowchart TD
    Change["Schema change requested"] --> Origin{"Originates from<br/>reference implementation?"}
    Origin -->|No| SeparateChange["Document as separate migration or runtime configuration"]
    Origin -->|Yes| UpdateDump["Update reference baseline dump"]
    UpdateDump --> Regenerate["Regenerate baseline migration"]
    Regenerate --> Review["Review generated changes"]
    Review --> Validate["Run verify-core-schema.sh"]
    Validate -->|Pass| UpdateCode["Update Rust model and generators"]
    Validate -->|Fail| Investigate["Investigate difference"]
    Investigate --> Review
```

**Section sources**
- [extract-core-baseline.sh:1-48](file://rust/tools/extract-core-baseline.sh#L1-L48)
- [verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)

## Testing Approaches

### Automated Schema Verification

The primary automated verification is shell-based and operates against two databases:

| Test Target | Source |
| --- | --- |
| Column parity | Metadata from `pg_attribute` joined with classes and namespaces, filtered to the `core` schema. |
| Enum parity | Metadata from `pg_type` joined with `pg_enum`, grouped by enum name. |
| Index parity | Metadata from `pg_indexes` scoped to the `core` schema. |
| Constraint parity | Metadata from `pg_constraint` scoped to the `core` schema. |
| Function parity | Metadata from `pg_proc` scoped to the `public` schema. |

These checks detect structural drift before it reaches production. They do not test application semantics directly, but they provide a strong guardrail for data-model changes.

### Generated Migration Diff Tests

Although not implemented as a standalone binary in the analyzed snippet, the presence of an extraction tool implies the following recommended test:

- After running `extract-core-baseline.sh`, assert that the generated baseline migration matches the committed version.
- Treat unexpected diffs as failures requiring author attention.

This prevents accidental regeneration drift from being merged silently.

### Workspace DDL Compatibility Testing

The workspace DDL generation engine includes comprehensive tests for Postgres 17+ compatibility:

| Test Focus | Validation |
| --- | --- |
| Column renaming | Verifies `ALTER TABLE ... RENAME COLUMN` syntax generation. |
| Index operations | Confirms proper use of `CONCURRENTLY` keyword placement. |
| Enum migrations | Tests complete rename-and-migrate workflows for enum-typed columns. |
| Foreign key constraints | Validates deferrability transitions and constraint name quoting. |
| Identifier escaping | Ensures special characters in schema/table/column names are properly escaped. |

**Section sources**
- [ddl/column.rs:328-333](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L328-L333)
- [ddl/enum_types.rs:455-517](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L455-L517)
- [ddl/index.rs:240-247](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L240-L247)

### Manual Validation Checklist

When touching baseline or bootstrap migrations, reviewers should verify:

- Required extensions are enabled and named consistently.
- The `core` schema is isolated from application data.
- The `public` schema contains only shared utilities.
- No TypeORM artifacts leak into the Rust baseline.
- Fixups have an explicit reason and location.
- Counts of tables, enums, indexes, and constraints match documentation expectations.
- Workspace DDL uses Postgres 17+ compatible syntax.
- Existing tests still pass.

**Section sources**
- [verify-core-schema.sh:11-67](file://rust/tools/verify-core-schema.sh#L11-L67)
- [MAP.md:40-60](file://rust/MAP.md#L40-L60)

## Troubleshooting Guide

### Common Problems

| Symptom | Likely Cause | Resolution |
| --- | --- | --- |
| Baseline generation fails immediately | Missing input dump or missing fixup file. | Ensure the dump path and fixup path exist. |
| Baseline differs from expected commit | Dump order or unrelated PgDump metadata changed. | Regenerate deliberately, inspect the diff, and stabilize if acceptable. |
| Verification reports column mismatches | New column added or dropped in one database but not the other. | Update reference dump, regenerate baseline, rerun migration, or fix the test database. |
| Verification reports enum mismatches | Enum labels were reordered or modified. | Compare label sets and restore canonical ordering in the reference dump. |
| Index count differs | Indexes created differently between reference and target. | Align the schema change in both environments. |
| Constraint count differs | Foreign keys or checks differ. | Compare constraint definitions and ensure both databases reflect the same model. |
| Function count differs | Helper functions diverge. | Confirm `public.unaccent_immutable` and other expected functions exist identically. |
| Migrations cannot reapply safely | Migration introduces non-idempotent DDL. | Wrap additions with existence checks or move unsafe setup into dedicated bootstrap steps. |
| Workspace DDL fails with syntax error | Not using Postgres 17+ compatible syntax. | Ensure column renames use `ALTER TABLE ... RENAME COLUMN` form. |
| Index creation locks table | Using non-concurrent index operations in production. | Switch to `create_index_concurrently` or wrap in deferred operations. |
| Enum migration breaks data | Incorrect old/new enum value mapping. | Review `add_enum_value_sql` parameters and ensure value transformations are correct. |

### Diagnostic Commands

Useful investigation points include:

- Listing `core` tables and column counts.
- Comparing enum definitions between reference and target databases.
- Checking whether `_typeorm*` artifacts appear in the target.
- Verifying that the `core` schema exists and has the expected ownership.
- Confirming that `public.unaccent_immutable` resolves without error.
- Running the extractor with verbose output by logging intermediate file sizes.
- Checking PostgreSQL server version and supported features.
- Verifying concurrent index operation availability.

### When to Break the Pin

A version bump beyond 2.61.0 should occur when:

- The upstream Twenty implementation adopts a new data model.
- Nudge intentionally diverges from Twenty's schema.
- Multiple compatible snapshots need consolidation.
- Significant bootstrap infrastructure grows beyond temporary helpers.

Before changing the pinned version:

1. Record the new version explicitly in the baseline filenames and documentation.
2. Generate the new baseline migration cleanly.
3. Update all automated comparisons.
4. Regenerate Rust-side model artifacts.
5. Add explicit release or migration notes explaining incompatible or additive changes.

### Workspace DDL Troubleshooting

For workspace schema issues:

- Verify the DDL generator produces valid Postgres 17+ syntax.
- Check that concurrent operations don't conflict with active transactions.
- Ensure deferred operations complete within timeout thresholds.
- Monitor worker queues for stuck or failed operations.
- Validate that schema naming follows Postgres identifier limits.
- Confirm proper escaping of reserved words and special characters.

**Section sources**
- [extract-core-baseline.sh:10-16](file://rust/tools/extract-core-baseline.sh#L10-L16)
- [verify-core-schema.sh:11-67](file://rust/tools/verify-core-schema.sh#L11-L67)
- [ddl/column.rs:123-144](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L123-L144)
- [worker.rs:140-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L140-L197)

## Conclusion

Nudge's core baseline migrations encode a strict contract with Twenty CRM 2.61.0. The bootstrap migration prepares the database environment, while the baseline migration captures the canonical PostgreSQL schema shape. The reference dumps in `rust/baseline/` serve as the source of truth, and the extractor plus verification scripts enforce synchronization between the TypeScript reference implementation and the Rust runtime.

The workspace DDL generation engine complements this foundation by providing safe, Postgres 17+-compatible runtime schema modifications for per-workspace data. This separation allows the static baseline to remain anchored to the reference implementation while enabling flexible schema evolution in production environments.

The most important responsibility for contributors is not editing generated DDL by hand, but maintaining the baseline generation and parity validation pipeline. Every structural change must be traceable to a reference dump, justified in documentation, and validated by automated schema parity checks. For runtime schema changes, ensure all DDL follows Postgres 17+ syntax standards and leverages concurrent operations where appropriate to minimize disruption to live workloads.