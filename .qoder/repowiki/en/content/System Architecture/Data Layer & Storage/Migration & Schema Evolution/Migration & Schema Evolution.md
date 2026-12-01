# Migration & Schema Evolution

<cite>
**Referenced Files in This Document**
- [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [rust/baseline/workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)
- [rust/server/migrations/core/20260101000100_core_baseline.sql](file://rust/server/migrations/core/20260101000100_core_baseline.sql)
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)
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
This document explains Nudge’s dual-migration strategy for PostgreSQL:

- A **bootstrap migration** creates the required shared database foundations (schemas, extensions, and helper functions).
- A **baseline migration** pins the complete `core` schema to a stable Twenty CRM reference.
- A separate **workspace migration system** evolves per-workspace schemas by generating DDL from metadata mutations.

The system is designed to keep Nudge’s Rust implementation and schema artifacts strictly aligned with the Twenty CRM 2.61.0 reference, while allowing workspace-level objects to evolve independently through controlled, ordered, transactional migrations.

## Project Structure
Migration-related artifacts are split across three locations:

| Area | Responsibility |
|---|---|
| `rust/baseline` | Frozen, reference-postgres-dump SQL snapshots of public, core, and representative workspace schemas at version 2.61.0 |
| `rust/server/migrations/core` | Ordered, timestamped migrations applied to the server process’s own data layer (bootstrap + baseline) |
| `rust/tools` | Scripts that normalize reference dumps, generate or regenerate the baseline migration, and compare live databases against the reference |
| `rust/research/workspace-migrations.md` | Design and ordering documentation for the per-workspace metadata-driven migration pipeline |

```mermaid
flowchart TD
    ReferenceTwenty["Reference Twenty 2.61.0"] --> PublicDump["public-2.61.0.sql"]
    ReferenceTwenty --> CoreDump["core-2.61.0.sql"]
    ReferenceTwenty --> WorkspaceDump["workspace-schema-2.61.0.sql"]

    PublicDump --> Bootstrap["Bootstrap Migration"]
    CoreDump --> BaselineTool["extract-core-baseline.sh"]
    BaselineTool --> Baseline["Baseline Migration"]

    Bootstrap --> Database["PostgreSQL Server"]
    Baseline --> Database

    MetadataChanges["Workspace metadata changes"] --> Runner["Workspace Migration Builder + Runner"]
    Runner --> TargetSchema["Target Workspace Schema"]

    CompareTools["Verification scripts"] --> Database
    CompareTools --> Baseline
```

**Diagram sources**
- [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [rust/baseline/workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)
- [rust/server/migrations/core/20260101000100_core_baseline.sql](file://rust/server/migrations/core/20260101000100_core_baseline.sql)
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

**Section sources**
- [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [rust/baseline/workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)

## Core Components

### Bootstrap Migration
The bootstrap migration establishes shared infrastructure before any domain or application schema is created. Its responsibilities are:

1. Create or ensure the existence of the `public` schema used by global helpers.
2. Create or ensure extensions such as `uuid-ossp`, `unaccent`, and `citext`.
3. Provide a deterministic immutable unaccent helper used by search and indexing operations.
4. Avoid mutating application-owned tables; these belong in later migrations.

The bootstrap migration must be idempotent and safe to replay, especially because it touches globally visible database objects. It should:

- Use `CREATE SCHEMA IF NOT EXISTS` and equivalent guards where supported.
- Ignore or safely handle repeated extension installation attempts.
- Recreate helper functions only when their definition changes, if the engine requires this.
- Never rely on object OID stability across clusters.

Expected initial order after bootstrap:
- Extension availability verified.
- `public.unaccent_immutable` present.
- No application table definitions yet.
- No workspace-level schema created.

The bootstrap migration file is:

- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)

**Section sources**
- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)

### Baseline Migration
The baseline migration pins the server’s internal schema to Twenty CRM 2.61.0. It is intentionally derived from a PostgreSQL dump of the reference system, then sanitized into an executable migration artifact under `rust/server/migrations/core`.

Key characteristics:

- Represents the authoritative snapshot of Twenty CRM 2.61.0 core semantics exposed to Nudge.
- Is not a general-purpose “latest” dump; upgrading reference versions means introducing a new pin and corresponding baseline migration.
- Excludes ORM or test artifacts such as TypeORM tables.
- Replaces restrictive `restrict`/`unrestrict` pg_dump markers with safe DDL like `CREATE SCHEMA IF NOT EXISTS core`.
- Embeds additional fixups where necessary to reconcile exact constraints with Nudge’s deployment expectations.

Reference baseline files:

| File | Meaning |
|---|---|
| [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql) | Reference `public` schema and global helper state |
| [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql) | Full reference core dump, including enums, tables, indexes, constraints, and functions |
| [rust/baseline/workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql) | Representative reference workspace schema; not directly embedded in the server baseline |

Generated baseline migration path:

- [rust/server/migrations/core/20260101000100_core_baseline.sql](file://rust/server/migrations/core/20260101000100_core_baseline.sql)

#### Version Pinning Mechanism
Version pinning is enforced by filenames, directories, and tooling rather than by an explicit semantic-version field inside the migration itself:

1. **Filename convention**: Migrations use a numeric timestamp prefix (`YYYYMMDDHHMMSS_...`). The baseline migration is named `20260101000100_core_baseline.sql`, ensuring insertion after the bootstrap migration.
2. **Reference tag**: Baseline source dumps carry a fixed Twenty CRM version identifier: `2.61.0`.
3. **Extraction script input**: `extract-core-baseline.sh` accepts the absolute baseline dump path as its first argument; defaulting to `rust/baseline/core-2.61.0.sql`.
4. **Generated output location**: Default destination is `crates/server/migrations/core/20260101000100_core_baseline.sql`.
5. **Verification script**: `verify-core-schema.sh` compares columns, enums, indexes, constraints, and public functions between two databases to detect divergence.
6. **Normalization utility**: `dump-normalize.py` prepares canonicalized SQL statement sets so that diffs ignore whitespace, temporary index names, random object identifiers, and irrelevant row differences.

```mermaid
sequenceDiagram
    participant Author as "Maintainer"
    participant Dump as "Reference Dump<br/>core-2.61.0.sql"
    participant Extractor as "extract-core-baseline.sh"
    participant Baseline as "Baseline Migration"
    participant Verifier as "verify-core-schema.sh"
    participant Normalizer as "dump-normalize.py"

    Author->>Extracto r: Run extraction with pinned dump
    Extractor->>Extractor: Remove restrict markers<br/>Remove _typeorm definitions
    Extractor->>Extractor: Rewrite schema creation statements
    Extractor->>Extractor: Embed fixup check constraint
    Extractor-->>Baseline: Write generated baseline migration

    Verifier->>Verifier: Query columns, enums,<br/>indexes, constraints, functions
    Normalizer->>Normalizer: Normalize baseline and target SQL
    Verifier-->>Author: Pass or fail parity report
```

**Diagram sources**
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)

**Section sources**
- [rust/server/migrations/core/20260101000100_core_baseline.sql](file://rust/server/migrations/core/20260101000100_core_baseline.sql)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)

### Workspace Migration System
Unlike the server bootstrap and baseline migrations, workspace evolution is not represented by static timestamped SQL files committed as a single monolithic schema. Instead, it is driven by metadata mutations.

The research design defines the workspace migration pipeline as follows:

1. Input metadata change: create, update, or delete an entity such as `objectMetadata`, `fieldMetadata`, `fieldMetadataOption`, `index`, `view`, `workflow`, `role`, or related metadata.
2. Builders expand the mutation into universal flat actions.
3. Actions are aggregated into dependency-aware DDL-friendly operations.
4. The runner transpiles each action into flat operations and executes them twice in one transaction:
   - Update core metadata tables.
   - Apply workspace schema DDL.
5. After commit, cache entries are invalidated and `core.workspace.metadataVersion` is advanced.
6. Deferred operations are persisted and processed by queue jobs.

```mermaid
flowchart TD
    Change["Metadata Mutation<br/>create/update/delete"] --> Build["Builder Pipeline"]
    Build --> Universal["Universal Flat Actions"]
    Universal --> Aggregate["Aggregation<br/>Field folding<br/>Relation pairing<br/>tsvector ordering"]
    Aggregate --> Order["Final Ordered Action List"]
    Order --> Transpile["Transpile to Flat Actions"]
    Transpile --> TxMeta["Execute For Metadata"]
    TxMeta --> TxDdl["Execute For Workspace Schema DDL"]
    TxDdl --> PostCommit["Cache Invalidation<br/>metadataVersion Increment"]
    PostCommit --> Deferred["Persist Deferred Operations"]
```

**Diagram sources**
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

Key workflow rules derived from the workspace migration research document:

| Rule | Reason |
|---|---|
| Three base action types: `create`, `update`, `delete` | All DDL variants are synthesized from these verbs and flat entity contents |
| Fixed builder execution order | Builders mutate optimistic maps read by downstream builders |
| Aggregation folds fields into object creates | Produces efficient table + column creation |
| Relation pairs are paired before DDL | Ensures foreign key references resolve correctly |
| `searchVector` creation/update runs last among relevant fields | Indexes or expressions depend on sibling columns |
| Deletions run before related creates in constrained categories | Respects FK/CASCADE constraints |
| No `workspaceMigration` table exists in core | Only deferred operations are persisted; recovery is rollback + best-effort reconciliation |
| Final state includes cache invalidation and metadata version bump | Keeps application caches consistent with persisted metadata |

**Section sources**
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

## Architecture Overview
The overall architecture separates concerns along four axes:

| Axis | Component | Responsibility |
|---|---|---|
| Shared foundation | Bootstrap migration | Schemas, extensions, immutable helpers |
| Pinned core | Baseline migration + reference dumps | Deterministic Twenty CRM 2.61.0 core semantics |
| Per-workspace runtime | Metadata builder + runner | Generated, ordered DDL from metadata changes |
| Validation layer | Verification scripts + normalization | Automated comparison between running database and reference |

```mermaid
graph TB
    subgraph "Database Foundation"
      Extensions["Extensions<br/>uuid-ossp / unaccent / citext"]
      PublicSchema["public schema"]
      UnaccentHelper["public.unaccent_immutable"]
      CoreSchema["core schema"]
      WorkspaceSchemas["One or more workspace_ schemas"]
    end

    subgraph "Core Artifacts"
      PublicDump["public-2.61.0.sql"]
      CoreDump["core-2.61.0.sql"]
      BootstrapMig["Bootstrap Migration"]
      BaselineMig["Baseline Migration"]
    end

    subgraph "Workspace Runtime"
      MetadataAPI["Metadata API<br/>Object / Field / Index"]
      Builder["Builder Pipeline"]
      Runner["Runner + Queue"]
    end

    subgraph "Validation Tools"
      ExtractScript["extract-core-baseline.sh"]
      VerifyScript["verify-core-schema.sh"]
      NormalizeTool["dump-normalize.py"]
    end

    PublicDump --> ExtractScript
    CoreDump --> ExtractScript
    ExtractScript --> BaselineMig
    BootstrapMig --> PublicSchema
    BootstrapMig --> Extensions
    BootstrapMig --> UnaccentHelper
    BaselineMig --> CoreSchema
    MetadataAPI --> Builder
    Builder --> Runner
    Runner --> WorkspaceSchemas
    VerifyScript --> CoreSchema
    NormalizeTool --> BaselineMig
```

**Diagram sources**
- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)
- [rust/server/migrations/core/20260101000100_core_baseline.sql](file://rust/server/migrations/core/20260101000100_core_baseline.sql)
- [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [rust/baseline/workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

## Detailed Component Analysis

### Bootstrap Migration Details
The bootstrap migration is responsible for preparing the database environment for both the pinned core schema and workspace evolution. It should establish:

- The `public` schema.
- Required extensions:
  - `uuid-ossp`: provides UUID generation utilities expected by systems that rely on UUID-based identifiers.
  - `unaccent`: provides text normalization for search workflows.
  - `citext`: enables case-insensitive text behavior where appropriate.
- The `public.unaccent_immutable` helper function.

```mermaid
flowchart TD
    Start(["Apply Bootstrap Migration"]) --> CheckPublic["Ensure public schema exists"]
    CheckPublic --> InstallUuidOssp["Enable uuid-ossp extension"]
    InstallUuidOssp --> InstallUnaccent["Enable unaccent extension"]
    InstallUnaccent --> InstallCitext["Enable citext extension"]
    InstallCitext --> CreateHelper["Create or update unaccent_immutable"]
    CreateHelper --> VerifyEnv["Verify extensions and helper presence"]
    VerifyEnv --> Done(["Bootstrap ready for core baseline"])
```

Idempotency requirements include:

- Creating schemas without failing if they already exist.
- Enabling extensions even when previously enabled.
- Defining or replacing the immutable unaccent wrapper function only when needed.
- Not altering unrelated database objects owned by tenants.

If this migration fails, the baseline migration must not proceed, because core objects may depend on extensions or helper behavior.

**Section sources**
- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)

### Baseline Migration Generation Flow
Baseline migration generation has a strict maintenance contract:

1. Upgrade or obtain the correct reference dump for Twenty CRM 2.61.0.
2. Place it at or point to `rust/baseline/core-2.61.0.sql`.
3. Regenerate the baseline using `extract-core-baseline.sh`.
4. Review the generated baseline migration.
5. Validate against a reference database instance.
6. Commit both the pinned reference dump and the resulting baseline migration.
7. Run `verify-core-schema.sh` to detect accidental divergence.

```mermaid
flowchart TD
    Source["Reference core-2.61.0.sql"] --> Script["extract-core-baseline.sh"]
    Script --> Fixup["Embed command-menu-item-engine-key-coherence.check.sql"]
    Fixup --> Cleaned["Cleaned Statements<br/>No restrict/unrestrict<br/>No search_path override<br/>No _typeorm definitions"]
    Cleaned --> Written["Baseline Migration File"]
    Written --> Verify["verify-core-schema.sh"]
    Verify --> Parity{"Parity OK?"}
    Parity -->|Yes| Ready["Ready for release"]
    Parity -->|No| Investigate["Investigate diff<br/>Check normalization and fixups"]
```

Important processing details in the extraction script:

- Removes `\\restrict` and `\\unrestrict` lines.
- Removes `SELECT pg_catalog.set_config('search_path', '', false);`.
- Rewrites `CREATE SCHEMA core;` to be safer for reapplication.
- Skips `_typeorm` object definitions entirely.
- Removes comment-only lines.
- Embeds a specialized fixup constraint for command menu item coherence.

The baseline migration should therefore remain close to the cleaned, transformed dump, but still follow migration-safe principles for deployment.

**Diagram sources**
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/fixups/command-menu-item-engine-key-coherence.check.sql](file://rust/tools/fixups/command-menu-item-engine-key-coherence.check.sql)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)

**Section sources**
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/fixups/command-menu-item-engine-key-coherence.check.sql](file://rust/tools/fixups/command-menu-item-engine-key-coherence.check.sql)
- [rust/server/migrations/core/20260101000100_core_baseline.sql](file://rust/server/migrations/core/20260101000100_core_baseline.sql)

### Baseline Diff Normalization Utility
`dump-normalize.py` supports comparisons by producing canonical SQL facts suitable for set difference checks.

Normalization steps:

1. Split input SQL into individual statements.
2. Drop leading comments, `restrict`/`unrestrict`, generic `SET` statements, search-path assignments, and warnings.
3. Remove `ALTER ... OWNER TO ...` statements.
4. Replace the baseline schema name with a normalized alias for workspace diffs.
5. Mask randomized index name suffixes such as access-group and private-record index hashes.
6. Optionally sort table column declarations so positional differences do not cause diff noise.

Arguments expected by the script:

| Argument | Purpose |
|---|---|
| First positional | Path to baseline SQL file |
| Second positional | Source schema name used by baseline SQL |
| Third positional | Path to a freshly dumped SQL file |
| Fourth positional | Target schema name used by the fresh dump |
| Fifth positional | Sort column mode flag: `0` or `1` |

Exit code is `0` only if neither set has unique items compared to the other.

**Section sources**
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)

### Workspace Migration Ordering Contract
The workspace migration runner emits DDL according to a carefully maintained final order. Breaking this order can violate foreign keys or cascading dependencies.

High-level phases:

1. Search field deletions and creations.
2. Object, field, option, and index deletions before creates.
3. Objects and relation-related entities created in grouped passes.
4. View-related hierarchy constructed incrementally.
5. Workflow-related objects with archive-before-create rules.
6. Logic functions, roles, permissions, webhooks, agents, page layouts, navigation menus, and related permission predicates.
7. Deferred operations queued afterward.

```mermaid
flowchart TD
    Phase1["Search Field Metadata Deletes/Creates/Updates"] --> Phase2["Object, Field, Option, Index Deletes"]
    Phase2 --> Phase3["Object Metadata Creates/Updates"]
    Phase3 --> Phase4["Field Metadata Creates/Updates"]
    Phase4 --> Phase5["View Hierarchy Delta"]
    Phase5 --> Phase6["Workflow and Workflow Version Rules"]
    Phase6 --> Phase7["Roles, Permissions, Agents, Webhooks, Page Layouts, Navigation"]
    Phase7 --> Phase8["Deferred Operation Queue Persistence"]
```

**Diagram sources**
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

**Section sources**
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

### Reference Public Schema Alignment
The reference `public-2.61.0.sql` shows the intended shape of the `public` schema before tenant workspaces are involved. It includes:

- Creation of the `public` schema.
- An explanatory comment describing it as the standard public schema.
- The `public.unaccent_immutable` helper function.

These elements inform what the bootstrap migration should provide or ensure during initialization.

**Section sources**
- [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)

### Reference Core Schema Alignment
The reference `core-2.61.0.sql` is the authoritative Twenty CRM 2.61.0 core dump. It includes:

- The `core` schema.
- Many strongly typed enumerations used by the core object model.
- Tables and indexes consumed by the server.
- Functions and constraints referenced by the application.

This dump is the anchor for baseline migration generation and verification.

**Section sources**
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)

### Reference Workspace Schema Alignment
The representative workspace dump illustrates how workspace-local schemas encapsulate tenant-specific objects:

- Namespaces follow a `workspace_<identifier>` pattern.
- Object-specific enums and types live inside the workspace schema.
- Each workspace holds its own evolving schema, independent of the server-side baseline.

This separation justifies why workspace migrations are generated at runtime rather than bundled as static server migrations.

**Section sources**
- [rust/baseline/workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)

## Dependency Analysis
Migration components have clear directional dependencies:

```mermaid
graph LR
    Bootstrap["Bootstrap Migration"] --> Environment["Extensions & Helpers"]
    PublicRef["public-2.61.0.sql"] --> Bootstrap
    CoreRef["core-2.61.0.sql"] --> Extractor["extract-core-baseline.sh"]
    Extractor --> Baseline["Baseline Migration"]
    Bootstrap --> Baseline
    Baseline --> CoreSchema["core Schema"]
    EnvCheck["verify-core-schema.sh"] --> CoreSchema
    Normalizer["dump-normalize.py"] --> Baseline
    MetaOps["Workspace Metadata Operations"] --> Runner["Workspace Migration Runner"]
    Runner --> WorkspaceSchema["workspace_* Schema"]
```

**Diagram sources**
- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)
- [rust/server/migrations/core/20260101000100_core_baseline.sql](file://rust/server/migrations/core/20260101000100_core_baseline.sql)
- [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

### Coupling Summary

| Component | Coupled To | Coupling Direction |
|---|---|---|
| Bootstrap migration | Extensions, `public` schema | Outward to database environment |
| Baseline migration | Reference dump, extraction script, fixup | Downstream from reference |
| Extraction script | Reference dump, fixup SQL | Reads reference, writes migration |
| Verification script | Two databases | Compares live state |
| Normalization utility | Baseline and dumped SQL | Text normalization for diffing |
| Workspace migration runner | Core metadata tables and workspace schema | Read core, write workspace |
| Research workspace migration document | Original TypeScript reference | Specification reference, not code dependency |

**Section sources**
- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)
- [rust/server/migrations/core/20260101000100_core_baseline.sql](file://rust/server/migrations/core/20260101000100_core_baseline.sql)
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

## Performance Considerations
- The bootstrap migration should run once during platform or server setup, not per request or per workspace creation.
- Extending or recreating helper functions can incur transient locking or catalog updates; schedule such changes during low-traffic maintenance windows when possible.
- Baseline migration regeneration is a build-time operation. It should not be part of normal runtime startup unless explicitly configured.
- Workspace migration operations execute DDL within transactions. Large bulk metadata changes can lock significant portions of the workspace schema; batch changes where feasible.
- Avoid triggering full rebuilds of full-text search vectors for large tables unless explicitly required by a field update marked for rebuild.
- Prefer incremental metadata changes over rebuilding entire workspace schemas, because the runner currently transpiles and executes actions per metadata entity.

## Troubleshooting Guide

### Bootstrap Migration Fails
Symptoms:
- Extensions cannot be loaded.
- Helper functions are absent.
- Subsequent baseline or workspace migrations fail due to missing catalog primitives.

Checks:
- Confirm the database user has privileges to install extensions and create schemas.
- Ensure `uuid-ossp`, `unaccent`, and `citext` are available in the PostgreSQL distribution being used.
- Inspect the bootstrap migration file and validate that it uses safe idempotent constructs.

**Section sources**
- [rust/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/server/migrations/core/20260101000000_core_bootstrap.sql)

### Baseline Migration Does Not Match Reference
Symptoms:
- `verify-core-schema.sh` reports differences in columns, enums, indexes, constraints, or functions.
- Manual diffs between production and reference show unexpected changes.

Resolution steps:
1. Confirm the reference dump is the correct Twenty CRM 2.61.0 snapshot.
2. Rerun `extract-core-baseline.sh` with the pinned dump path.
3. Compare the generated baseline against the previous version.
4. Use `dump-normalize.py` to suppress normalization-only diffs.
5. If differences are intentional, review whether the Twenty CRM reference has drifted or whether Nudge needs a separate feature-specific migration.
6. Re-run `verify-core-schema.sh` against a clean reference and target database pair.

**Section sources**
- [rust/tools/extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)

### Workspace Migration Order Violation
Symptoms:
- Foreign key violations during workspace DDL.
- Cascading constraint failures when creating or deleting views, objects, roles, or page layouts.
- Unexpected partial state after failed workspace migration runs.

Resolution steps:
1. Trace the failing operation back to its metadata change.
2. Confirm it is expressed with the correct base action type: `create`, `update`, or `delete`.
3. Do not attempt to reorder builder-emitted actions manually.
4. Split complex changes into logically correct sequences where the builder supports staged expansion.
5. Treat partial failure as non-replayable until rollback and best-effort metadata reconciliation occur.

**Section sources**
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)

### Test Harness Setup
A practical testing routine includes:

| Test | Procedure | Expected Result |
|---|---|---|
| Bootstrap readiness | Run bootstrap migration on empty database | Extensions and helpers available |
| Baseline parity | Load `core-2.61.0.sql` reference database; apply baseline; run `verify-core-schema.sh` | Zero reported differences |
| Workspace metadata round trip | Emit small create/update/delete actions for fields or indexes | Correct DDL and no constraint violations |
| Normalization resilience | Introduce harmless formatting or random index suffix differences | `dump-normalize.py` removes only known noise |
| Deployment safety | Replay bootstrap and baseline migration in isolation | Idempotent success |

The reference verifier queries:

- Columns in `core`.
- Enum names and labels in `core`.
- Index definitions in `core`.
- Constraint definitions in `core`, excluding `_typeorm`.
- Function definitions in `public`.

**Section sources**
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)

## Conclusion
Nudge’s schema evolution strategy cleanly separates shared foundation concerns from per-tenant runtime schema mutations:

- The **bootstrap migration** ensures deterministic, cross-cluster shared prerequisites such as extensions and helper functions.
- The **baseline migration** pins the server’s core schema to Twenty CRM 2.61.0 through a documented, scripted extraction process from frozen reference dumps.
- The **workspace migration system** provides flexible, metadata-driven DDL generation for tenant schemas while preserving a strict ordering contract to satisfy database constraints.
- Tooling around baseline extraction, normalization, and schema verification enforces fidelity to the original reference implementation.

For future releases, maintain version pinning rigorously: update the reference dump, regenerate the baseline migration, run parity verification, and treat workspace migrations as complementary, per-tenant evolutions rather than replacements for the pinned core baseline.

## Appendices

### Adding a New Migration
There are two categories:

| Category | When to Add | Guidance |
|---|---|---|
| Bootstrap change | Requires a new shared extension, schema, or immutable helper | Modify `rust/server/migrations/core/20260101000000_core_bootstrap.sql`; make it idempotent; verify bootstrap alone before applying baseline |
| Baseline change | Twenty CRM reference version changes | Update `rust/baseline/core-2.61.0.sql`, regenerate baseline with `extract-core-baseline.sh`, then verify with `verify-core-schema.sh` |
| Workspace evolution | Tenant-facing metadata change | Educe metadata mutations through the existing workspace migration builder/runner flow; do not edit workspace schema files manually |

### Updating the Baseline Schema
Recommended procedure:

1. Freeze the target Twenty CRM version by choosing a new reference dump filename and path.
2. Populate `rust/baseline/core-2.61.0.sql` with the chosen dump.
3. Run `rust/tools/extract-core-baseline.sh "$REFERENCE_DUMP_PATH"` if overriding defaults.
4. Inspect the generated baseline migration.
5. Apply the updated bootstrap and baseline migrations to a clean database.
6. Run `rust/tools/verify-core-schema.sh`.
7. Audit all detected differences before release.

### Maintaining Parity with the Original TypeScript Implementation
The workspace migration research document explicitly documents the TypeScript source paths, builder order, aggregation strategy, and final action ordering. When implementing or updating Rust equivalents:

- Keep action shapes aligned with `create`, `update`, and `delete`.
- Preserve builder dependency order.
- Preserve aggregation passes, especially field folding, relation pairing, and `searchVector` deprioritization.
- Preserve the final migration action emission order.
- Continue treating `core.workspace.metadataVersion` and cache invalidation as part of the post-commit invariant.

**Section sources**
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)