# Migration & Upgrade Guide

<cite>
**Referenced Files in This Document**   
- [README.md](file://README.md)
- [Cargo.toml](file://rust/Cargo.toml)
- [main.rs](file://rust/crates/server/src/main.rs)
- [migrate.rs](file://rust/crates/server/src/db/migrate.rs)
- [core_bootstrap.sql](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql)
- [core_baseline.sql](file://rust/crates/server/migrations/core/20260101000100_core_baseline.sql)
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [workspace-migrations.md](file://rust/research/workspace-migrations.md)
- [data-model.md](file://rust/research/data-model.md)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [deferred.rs](file://rust/crates/server/src/workspace_migrations/deferred.rs)
- [ddl_mod.rs](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs)
- [mod.rs (workspace_migrations)](file://rust/crates/server/src/workspace_migrations/mod.rs)
- [CAPTURES.md](file://rust/tools/e2e-capture/CAPTURES.md)
- [extract-core-baseline.sh](file://rust/tools/extract-core-baseline.sh)
- [verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [test-workspace.sh](file://rust/tools/test-workspace.sh)
- [workspace-lifecycle.inc.sh](file://rust/tools/e2e/workspace-lifecycle.inc.sh)
- [HANDOFF-2026-11-28.md](file://rust/HANDOFF-2026-11-28.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Migration System Overview](#migration-system-overview)
3. [Core Database Schema Evolution](#core-database-schema-evolution)
4. [Workspace Migration System](#workspace-migration-system)
5. [Version Compatibility & Baseline Management](#version-compatibility--baseline-management)
6. [Upgrade Procedures](#upgrade-procedures)
7. [Backward Compatibility & Rollout Strategies](#backward-compatibility--rollout-strategies)
8. [Migration Testing & Validation](#migration-testing--validation)
9. [Troubleshooting Failed Migrations](#troubleshooting-failed-migrations)
10. [Appendices](#appendices)

## Introduction

Nudge is a Rust-based, self-hosted customer relationship manager organized around three database scopes: a shared `public` schema for extensions and helpers, a shared `core` schema for instance-wide metadata, and one isolated `workspace_<id>` schema per tenant.

This guide documents every migration surface used by Nudge:

| Scope | Purpose | Versioning approach | Primary tooling |
|---|---|---|---|
| Core PostgreSQL extensions and helpers | Text search, case-insensitive identifiers, immutable functions needed by later schema objects | One-time bootstrap; not version-tracked | Bootstrap migration |
| Core metadata schema | Applications, users, workspaces, permissions, deferred operations, feature flags, and ~80 tables | sqlx application-managed migrations | `sqlx::migrate!(\"./migrations/core\")` |
| Per-workspace schema | Tenant tables generated from the metadata model | Runtime DDL execution driven by workspace migration actions | Workspace migration runner + deferred worker |
| Baseline reference | Byte-level schema parity targets derived from Twenty CRM 2.61.0 | Pinned to `2.61.0` in repo artifacts | `extract-core-baseline.sh`, `verify-core-schema.sh` |

The repository states that Nudge uses \"a plain Postgres schema you can dump, inspect and migrate whenever you like.\" Core migrations are deterministic because they are generated SQL verified against a reference dump; `tools/verify-core-schema.sh` proves column, enum, index, constraint, and function parity. The project status marks Wave 1 as including Postgres/Redis, database migrations, and health checks.

**Section sources**
- [README.md:1-120](file://README.md#L1-L120)
- [data-model.md:1-60](file://rust/research/data-model.md#L1-L60)

## Migration System Overview

At startup, Nudge connects to Postgres and Redis, runs core database migrations against the configured `PG_DATABASE_URL`, and then launches HTTP routes alongside background workers that process deferred workspace operations.

```mermaid
flowchart TD
    Start["Process start"] --> Connect["Connect to Postgres and Redis"]
    Connect --> RunMigrations["Run core schema migrations<br/>sqlx Migrator"]
    RunMigrations --> InitEmail["Initialize email driver"]
    InitEmail --> CheckBackfill{"Backfill enabled?"}
    CheckBackfill -->|Yes| SpawnBackfill["Spawn standard index view backfill"]
    CheckBackfill -->|No| LaunchServer["Build and launch HTTP server"]
    SpawnBackfill --> LaunchServer
    LaunchServer --> SpawnSessionCleanup["Spawn session cleanup loop"]
    SpawnSessionCleanup --> SpawnFileCleanup["Spawn file upload cleanup loop"]
    SpawnFileCleanup --> SpawnWorker["Spawn deferred workspace migration worker"]
```

**Diagram sources**
- [main.rs:28-57](file://rust/crates/server/src/main.rs#L28-L57)

Key behaviors:

- **Skip control:** Setting `SKIP_MIGRATIONS=true` or `SKIP_MIGRATIONS=1` short-circuits the migration runner while keeping the process alive.
- **Connection path:** A dedicated `PgConnection` is obtained from the configured database URL, not necessarily reused through an existing pool.
- **Search path:** The connection sets `search_path TO public` before running migrations so that extensions and bootstrap helpers resolve correctly.
- **Error handling:** The migration call returns a contexted anyhow error labeled `running the core schema migrations`; if it fails, the server does not reach route setup.
- **Background work:** After routing begins, the app spawns session cleanup, file upload cleanup, and the deferred workspace migration worker.
- **Standard object backfill:** An optional task scans workspaces and backfills missing index views using the live application state.

For deployment operators, `SKIP_MIGRATIONS=false` is the safe default. Do not set it unless a managed migration pipeline outside Nudge already applied the required core schema.

**Section sources**
- [main.rs:28-57](file://rust/crates/server/src/main.rs#L28-L57)
- [migrate.rs:1-29](file://rust/crates/server/src/db/migrate.rs#L1-L29)

### Migration Entry Points Summary

| Entry point | File | Responsibility | Operator control |
|---|---|---|---|
| Server startup | `rust/crates/server/src/main.rs` | Connects DB, runs migrations, starts routes and background workers | Environment variables, startup command |
| Core migration runner | `rust/crates/server/src/db/migrate.rs` | Applies `./migrations/core` via sqlx | `SKIP_MIGRATIONS`, `PG_DATABASE_URL` |
| Deferred worker | `rust/crates/server/src/workspace_migrations/worker.rs` | Executes queued post-DDL operations | Built into server lifecycle |
| Test-only migrator | `rust/crates/server/src/workspace_migrations/ddl/mod.rs` | Applies core migrations under advisory lock in tests | Test harness only |

**Section sources**
- [main.rs:28-57](file://rust/crates/server/src/main.rs#L28-L57)
- [migrate.rs:1-29](file://rust/crates/server/src/db/migrate.rs#L1-L29)
- [ddl_mod.rs:14-43](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L14-L43)

## Core Database Schema Evolution

Core schema evolution occurs in two stages inside `rust/crates/server/migrations/core`.

### Bootstrap Migration

`20260101000000_core_bootstrap.sql` prepares the foundational schemas and comments:

- Creates `public` if it does not exist.
- Creates `core` if it does not exist.
- Assigns `public` the documented comment identifying it as the standard public schema.

This migration is idempotent and must be applied before any other core schema objects. In production deployments where a fully managed database may have custom restrictions, operators should validate that the deployment user has permission to create schemas.

### Baseline Migration

`20260101000100_core_baseline.sql` installs the full core metadata schema — tables, constraints, indexes, enums, views, sequences, and helper functions — based on the downstream transformation of the upstream Twenty CRM 2.61.0 reference dump.

Important characteristics:

- It derives from `rust/baseline/core-2.61.0.sql`.
- The extraction script converts `CREATE SCHEMA core;` to `CREATE SCHEMA IF NOT EXISTS core;`.
- `_typeorm` rows are excluded because Nudge's implementation does not use those legacy TypeORM metadata structures.
- Fixups such as `CHK_CMD_MENU_ITEM_ENGINE_KEY_COHERENCE` are injected from `tools/fixups/command-menu-item-engine-key-coherence.check.sql`.
- The resulting baseline is checked in as deterministic migration SQL rather than rebuilt on demand.
- CI and local verification use `verify-core-schema.sh` to compare columns, enums, indexes, constraints, and functions between the target database and the reference database.

### Extension Requirements

Although the bootstrap and baseline cover most schema objects, some workspace tests demonstrate that the test harness also creates extensions directly:

- `uuid-ossp`
- `unaccent`
- `citext`
- A wrapper function `public.unaccent_immutable(text)` marked immutable because tsvector-generated columns invoke it.

These are created during test preparation when connecting through `WORKSPACE_SCHEMA_DDL_LOCKED`-protected paths and should be considered part of the deployment prerequisites even though the migration generator currently strips them from the baseline.

### Base36 Workspace Schema Names

Every tenant data resides under `workspace_<base36>`, where `<base36>` is the lowercase base36 encoding of the workspace UUID after stripping hyphens. For example, UUID `20202020-0000-...` maps to `workspace_2uyacdvjhehfx4qxnjecohfkd` in the provided `workspace-schema-2.61.0.sql` artifact.

```mermaid
erDiagram
  PUBLIC {
    string name "public"
    string purpose "Extensions and helper functions"
  }
  CORE {
    string name "core"
    string purpose "Application metadata and instance state"
  }
  WORKSPACE_6N57ZNB4W89F8R7XUDEBMF0 {
    string name "workspace_6n57znb4w89f8r7xudebmf0"
    string purpose "Tenant records for one workspace"
  }
  PUBLIC ||..|| PUBLIC_SCHEMA : "reference"
  CORE ||..|| CORE_SCHEMA : "reference"
  WORKSPACE_6N57ZNB4W89F8R7XUDEBMF0 ||..|| TENANT_SCHEMA : "tenant data"
```

**Diagram sources**
- [public-2.61.0.sql:20-43](file://rust/baseline/public-2.61.0.sql#L20-L43)
- [workspace-schema-2.61.0.sql:17-33](file://rust/baseline/workspace-schema-2.61.0.sql#L17-L33)
- [data-model.md:16-43](file://rust/research/data-model.md#L16-L43)

### Version Compatibility Matrix

The current repository pins its schema to Twenty CRM **2.61.0**.

| Version category | Current value | Meaning |
|---|---:|---|
| Data model version | 2.61.0 | Last upstream release pinned for schema generation and parity testing |
| Next expected version | 2.62.0 | Declared in upstream constants referenced by the research notes |
| Previously supported versions | 1.21.0 … 2.60.0 | Cross-upgrade history from upstream |
| Nudge source code version | 0.2.1 | Placeholders in the monorepo root; explicitly *not* the DB compatibility version |
| Rust toolchain requirement | 1.85+ | Required to build Nudge |

The research documentation warns against interpreting the root package.json version as the database schema version; the correct anchor is the `2.61.0` server release.

**Section sources**
- [core_bootstrap.sql:1-7](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql#L1-L7)
- [data-model.md:3-23](file://rust/research/data-model.md#L3-L23)
- [README.md:68-120](file://README.md#L68-L120)

## Workspace Migration System

The workspace migration system translates desired metadata changes into durable Postgres DDL for each tenant schema. It mirrors the conceptual design described in the upstream research and the port’s Rust implementation.

```mermaid
sequenceDiagram
    participant Client as "API caller"
    participant Builder as "Metadata action builder"
    participant Runner as "Workspace migration runner"
    participant Tx as "Postgres transaction"
    participant Worker as "Deferred worker"

    Client->>Builder: Build desired metadata change matrix
    Builder->>Runner: Submit WorkspaceMigration actions
    Runner->>Tx: Execute actions twice in one transaction
    Tx->>Tx: ExecuteForMetadata — update core metadata tables
    Tx->>Tx: ExecuteForWorkspaceSchema — apply DDL
    alt Long-running step
        Runner->>Worker: Persist deferred operation
        Note over Worker: Index build / FK validation / object rebuild
    end
    Tx-->>Client: Success or error with action position
```

**Diagram sources**
- [workspace-migrations.md:12-30](file://rust/research/workspace-migrations.md#L12-L30)
- [runner.rs:61-113](file://rust/crates/server/src/workspace_migrations/runner.rs#L61-L113)
- [deferred.rs:60-108](file://rust/crates/server/src/workspace_migrations/deferred.rs#L60-L108)

### Runner Architecture

The Rust workspace migration runner lives in `crates/server/src/workspace_migrations/runner.rs`. Its high-level responsibilities include:

- Identifying whether a migration affects schema objects versus metadata-only rows.
- Mapping universal metadata identifiers to runtime DDL.
- Generating column definitions, enum types, tables, indexes, and foreign keys for the workspace schema.
- Managing preallocated identifiers.
- Returning structured `RunnerError` results containing codes, messages, and optionally the failing action index.
- Exposing `DDL_LOCK_TIMEOUT` and `DEFAULT_RUN_BY_VERSION`.

The module exposes four schema-affecting metadata names: object metadata, field metadata, field metadata option, and index. Operations involving roles, permissions, row-level rules, and access groups trigger additional safety checks through `migration_affects_access_groups`.

### Deferred Operation Pipeline

Some DDL operations cannot execute safely inside the tight transactional window. Examples include expensive index builds, foreign key validations, and full object rebuilds. These are persisted as deferred operations in the core schema and executed later by a background worker.

| Constant | Value | Purpose |
|---|---|---|
| `BUILD_INDEX` | `"build_index"` | Defers expensive index creation |
| `VALIDATE_FOREIGN_KEY` | `"validate_foreign_key"` | Defers FK validation |
| `REBUILD_OBJECT` | `"rebuild_object"` | Reconstructs a workspace table/object state |
| `MAX_ATTEMPTS` | 3 | Maximum retry attempts before permanent failure |
| `DEFERRED_STATEMENT_TIMEOUT_MS` | 1 hour | Prevents runaway operations |
| `INITIAL_BACKOFF_MS` | 30,000 | Exponential backoff for failed retries |

Deferred operations track:

- Workspace isolation (`workspaceId`)
- Application origin (`applicationUniversalIdentifier`)
- Ordered execution position
- Status transitions: Pending → In Progress → Pending or Failed
- Retry attempts and last error message
- Backoff calculation that doubles until a capped exponent

A check blocks new schema-affecting migrations while pending or in-flight deferred operations exist, preventing concurrent destructive DDL across instances.

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> InProgress : "Claimed by worker"
    InProgress --> Pending : "Failed attempt < MAX_ATTEMPTS"
    InProgress --> Failed : "Attempts >= MAX_ATTEMPTS"
    InProgress --> Pending : "Retry with exponential backoff"
    Failed --> [*]
```

**Diagram sources**
- [deferred.rs:72-108](file://rust/crates/server/src/workspace_migrations/deferred.rs#L72-L108)
- [deferred.rs:100-117](file://rust/crates/server/src/workspace_migrations/deferred.rs#L100-L117)
- [deferred.rs:120-179](file://rust/crates/server/src/workspace_migrations/deferred.rs#L120-L179)

### Conflict Resolution Strategies

Workspace migrations do not maintain a replayable migration log. Research notes confirm there is no `workspaceMigration` table in `core`; instead, migrations are ephemeral and rely on best-effort rollback plus durable deferred operations.

Conflict resolution strategy:

| Scenario | Behavior |
|---|---|
| Concurrent DDL requests | DDL lock timeouts and deferred-operation guards prevent overlapping destructive schema changes |
| Partial workspace migration | The runner returns errors with actionable metadata names, application identifiers, and optional action positions |
| Stale worker operation | Attempts use exponential backoff up to the maximum, then mark the operation failed |
| No-op vs destructive changes | Schema-affecting metadata names are distinguished from metadata-only updates |
| Access group changes | Additional flags indicate when permissions may need invalidation or reload |

There is no built-in \"rollback script\" table. Recovery relies on:

1. Rolling back the server binary to a known-good version.
2. Restoring the workspace schema from backup if irreversible DDL succeeded partially.
3. Repairing corrupted metadata through supported API mutation workflows rather than manual DDL edits.
4. Using deferred operations when rebuilding schema-dependent structures is necessary after recovery.

**Section sources**
- [workspace-migrations.md:18-30](file://rust/research/workspace-migrations.md#L18-L30)
- [runner.rs:61-147](file://rust/crates/server/src/workspace_migrations/runner.rs#L61-L147)
- [deferred.rs:60-179](file://rust/crates/server/src/workspace_migrations/deferred.rs#L60-L179)
- [mod.rs (workspace_migrations):1-6](file://rust/crates/server/src/workspace_migrations/mod.rs#L1-L6)

## Version Compatibility & Baseline Management

Baseline management ensures that Nudge’s generated core schema remains byte-level equivalent to the intended upstream 2.61.0 reference.

### Artifact Flow

```mermaid
flowchart TD
    RefDump["Upstream ref dump<br/>baseline/core-2.61.0.sql"] --> Extract["Extract and normalize<br/>extract-core-baseline.sh"]
    Extract --> Fixup["Apply fixups<br/>command-menu-item-engine-key-coherence.check.sql"]
    Fixup --> MigratedBaseline["Generated migration<br/>20260101000100_core_baseline.sql"]
    MigratedBaseline --> Apply["Apply to target database"]
    ReferenceDB["Reference database<br/>nudge_ref"] --> Compare["verify-core-schema.sh"]
    Apply --> Compare
    Compare --> ParityCheck{"Differences == 0?"}
    ParityCheck -->|Yes| Pass["core schema matches the reference"]
    ParityCheck -->|No| Fail["core schema differs from the reference"]
```

**Diagram sources**
- [extract-core-baseline.sh:1-48](file://rust/tools/extract-core-baseline.sh#L1-L48)
- [verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)

### Extraction Script Behavior

`extract-core-baseline.sh` performs these operations:

- Reads source dump from `rust/baseline/core-2.61.0.sql` by default.
- Writes output into `rust/crates/server/migrations/core/20260101000100_core_baseline.sql`.
- Requires the fixup file `tools/fixups/command-menu-item-engine-key-coherence.check.sql`.
- Strips `\\restrict` and `\\unrestrict` markers.
- Removes `SET search_path = ''` statements.
- Normalizes core schema creation to `IF NOT EXISTS`.
- Skips all `_typeorm` bodies and rows.
- Includes the command menu coherence fixup when encountered.

### Verification Script Behavior

`verify-core-schema.sh` compares six surface areas:

| Surface | Comparison query | Scope |
|---|---|---|
| Columns | Column identity, type, nullability, defaults | `core` relations |
| Enums | Name and ordered labels | `core` enum types |
| Indexes | Name and definition | `core` schema |
| Constraints | Referenced class, name, type, and definition | `core` relations excluding `_typeorm` |
| Functions | Function name and definition | `public` functions |
| Aggregate status | Number of differences across queries | All above |

It treats both reference and target databases identically and filters `_typeorm` rows so the comparison focuses on the Nudge-relevant schema.

### Baseline Artifacts

| Artifact | Role |
|---|---|
| `baseline/core-2.61.0.sql` | Canonical upstream schema reference |
| `baseline/public-2.61.0.sql` | Public schema extensions and helper functions reference |
| `baseline/workspace-schema-2.61.0.sql` | Reference tenant schema sample used by parity comparisons |
| `crates/server/migrations/core/20260101000100_core_baseline.sql` | Generated core migration applied at runtime |

**Section sources**
- [extract-core-baseline.sh:1-48](file://rust/tools/extract-core-baseline.sh#L1-L48)
- [verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)
- [data-model.md:3-23](file://rust/research/data-model.md#L3-L23)

## Upgrade Procedures

### Prerequisites

Before upgrading:

1. Install Rust 1.85 or newer.
2. Ensure Postgres 16 and Redis 7 are available according to Docker Compose defaults.
3. Back up the current `core` schema and relevant `workspace_*` schemas.
4. Confirm the deployment environment can connect to Postgres with a migration-capable user.
5. Decide whether the managed deployment will run migrations internally or externally.

For interactive development, the README instructions set `PG_DATABASE_URL`, `REDIS_URL`, and `APP_SECRET`, then run `cargo run -p nudge-server`. For operator automation, the same connection URL drives the sqlx migration runner.

### Zero-Downtime Deployment Strategy

Because Nudge performs core migrations synchronously at startup, true zero downtime depends on the container orchestration layer:

1. Create database backups.
2. Deploy a rolling update to a secondary set of instances.
3. Let one secondary node boot and complete `db::migrate::run`.
4. Verify its `/healthz` endpoint responds.
5. Route production traffic to the healthy secondary.
6. Drain and stop the old primary.
7. Repeat for remaining nodes.

If the database cannot tolerate concurrent write-heavy traffic during migration, place the service behind a draining load balancer and mark readiness only after the migration completes successfully.

### Data Migration Automation

Core migration automation is handled by sqlx:

- `MIGRATOR = sqlx::migrate!(\"./migrations/core\")` embeds all core migration files.
- `run_migrate.rs` opens a `PgConnection`, sets `search_path TO public`, and calls `MIGRATOR.run()`.
- Tests reuse the same migration path with an advisory lock named `nudge-core-migrations` to serialize test migrations.

For automated pipelines, treat `SKIP_MIGRATIONS` as unsafe unless external tooling manages migrations. Prefer running Nudge as the single owner of core schema evolution.

### Failure Recovery Plan

| Failure | Recovery action |
|---|---|
| Core migration fails during startup | Stop rollout; inspect `running the core schema migrations` context error; restore database backup if partial DDL occurred |
| `SKIP_MIGRATIONS` hides an unapplied migration | Restart without the variable and let the normal startup path apply migrations |
| Workspace migration partially applies DDL | Use backups; avoid manual DDL; reapply through supported API flows after restoring consistent state |
| Deferred worker stuck or failing repeatedly | Inspect `deferredWorkspaceOperation` rows; investigate last error and attempts; repair underlying schema/index issues before allowing retries |
| Reference parity check fails after manual migration changes | Avoid modifying target manually; regenerate baselines only through supported tooling |

### Progressive Deployment Checklist

- [ ] Backup confirmed and restored to staging.
- [ ] `verify-core-schema.sh` passes against a staged target.
- [ ] Single-node rollout completed successfully.
- [ ] Health and authentication endpoints pass smoke tests.
- [ ] Existing workspaces remain readable/writable.
- [ ] Deferred operations drain and complete.
- [ ] Full rollout completed with observability.
- [ ] Rollback plan verified against backups.

**Section sources**
- [README.md:68-120](file://README.md#L68-L120)
- [main.rs:28-57](file://rust/crates/server/src/main.rs#L28-L57)
- [migrate.rs:1-29](file://rust/crates/server/src/db/migrate.rs#L1-L29)
- [ddl_mod.rs:14-43](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L14-L43)

## Backward Compatibility & Rollout Strategies

### Feature Waves

The README defines a wave-based delivery cadence. At time of this repository snapshot, Wave 1 contains the server foundation and database migrations, Wave 2 adds authentication, workspaces, roles, permissions, sessions, invitations, SSO, and related features. Wave 3 onward includes the metadata engine and record APIs.

Operators planning upgrades across waves should expect behavior changes tied to schema evolution and authentication/workspace lifecycle gates.

### Deprecated Columns and Legacy Metadata

The data model identifies several deprecated surfaces:

- `core.workspace.metadataVersion` is deprecated but retained for compatibility.
- `core.workspace.logo` is deprecated in favor of `logoFileId`.
- `core.keyValuePair.textValueDeprecated` exists for older key-value representations.
- The `dataSource` table is kept for data preservation only.
- Target table references in flat entity actions may carry `DEPRECATED` values.

Do not depend on deprecated fields for new functionality. They are retained because removing them could break existing data or older client expectations.

### Workspace Lifecycle Gating

Workspace activation state controls whether roles and permissions are available. The e2e workspace lifecycle test shows:

1. A user signs up and receives a workspace ID.
2. A second workspace can be created.
3. Activation turns the workspace into an operable state.
4. Admin and member roles appear after activation.
5. Activation is idempotent.
6. API keys and impersonation require appropriate workspace and role state.

When deploying upgrades that affect permissions, ensure workspaces transition from inactive or pending states before enabling read/write operations.

### Gradual Rollout Techniques

Recommended techniques for Nudge:

- **Feature flag gating:** Keep potentially breaking schema or behavior changes behind environment flags where supported by the surrounding service logic.
- **Dark mode reads:** Serve queries compatible with the older schema while the baseline migration runs, then switch once all workspaces have applied.
- **Read-only windows:** Restrict writes during heavy workspace migrations or deferred-index rebuilds.
- **Blue/green instances:** Run one set of Nudge instances against the new migrated schema while retaining the previous binary until parity is proven.
- **Per-environment baselines:** Use reference databases for dev, staging, and prod-like scale tests.

**Section sources**
- [README.md:120-207](file://README.md#L120-L207)
- [data-model.md:96-126](file://rust/research/data-model.md#L96-L126)
- [workspace-lifecycle.inc.sh:1-145](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L1-L145)
- [runner.rs:20-35](file://rust/crates/server/src/workspace_migrations/runner.rs#L20-L35)

## Migration Testing & Validation

Nudge’s testing surface covers unit tests, workspace integration tests, schema parity checks, and captured API fixtures.

### Unit and Integration Gates

The handoff document records that the workspace test gate executes formatting checks, clippy diagnostics, and workspace tests, and previously reported thousands of passing tests. The shell script `tools/test-workspace.sh`:

- Creates a temporary Postgres database prefixed with the process ID.
- Derives a test database URL from the same server configuration used by the demo stack.
- Runs `cargo test --workspace` with single-threaded test execution.
- Cleans up the database on exit.

This isolation ensures that each workspace migration test run operates against a fresh, unrelated schema.

### Schema Parity Gate

`verify-core-schema.sh` compares the running database against `nudge_ref` and exits non-zero on differences. It prints either `core schema matches the reference` or `core schema differs from the reference`.

### Live Capture Fixes

Captured JSON payloads normalize sensitive dynamic values such as UUIDs, timestamps, JWT-shaped strings, cursor tokens, and `metadataVersion`. This enables reliable API parity checks without brittle timestamp or identifier comparisons.

### Recommended Migration Test Suite

Add automated checks for:

| Category | Requirement |
|---|---|
| Bootstrap idempotency | Running the bootstrap migration multiple times succeeds. |
| Baseline idempotency | Running the baseline migration without errors confirms `IF NOT EXISTS` semantics where applicable. |
| Extension coverage | Extensions and immutable helper functions are available before workspace schema creation. |
| Per-workspace DDL | Creating, altering, and dropping workspace-related objects round-trip. |
| Deferred operations | Expensive jobs claim, retry, complete, and report failures correctly. |
| Rollback assumptions | Restored backups do not leave conflicting metadata/workspace state. |
| Version parity | `verify-core-schema.sh` passes after baseline regeneration. |
| Capture integrity | Normalized wire-format captures match expected contracts. |

### Manual Validation Steps

After applying a new migration or upgrading a server:

1. Connect to Postgres and verify `public` and `core` exist.
2. Confirm the expected number of tables, enums, and indexes are present.
3. Check `deferredWorkspaceOperation` for stale entries.
4. Create a test workspace and perform object/field/create/read/update/delete operations.
5. Force deferred operations to complete and verify resulting indexes.
6. Compare reference and target schemas using the parity script.
7. Validate authentication, workspace creation, activation, roles, and API queries.

**Section sources**
- [test-workspace.sh:1-39](file://rust/tools/test-workspace.sh#L1-L39)
- [verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)
- [ddl_mod.rs:6-12](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L6-L12)
- [ddl_mod.rs:45-106](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L45-L106)
- [CAPTURES.md:1-30](file://rust/tools/e2e-capture/CAPTURES.md#L1-L30)
- [HANDOFF-2026-11-28.md:28-47](file://rust/HANDOFF-2026-11-28.md#L28-L47)

## Troubleshooting Failed Migrations

### Symptom: Server Starts But Does Not Apply Migrations

**Likely cause:** `SKIP_MIGRATIONS=true`.

**Resolution:**

1. Clear the environment variable.
2. Redeploy.
3. If an external migration system owns schema changes, keep `SKIP_MIGRATIONS=true` and ensure that the external system reaches at least `20260101000100_core_baseline.sql`.

### Symptom: Core Migration Fails with SQL Errors

**Likely cause:** Missing extensions, insufficient privileges, incompatible Postgres version, or corrupt baseline/dump mismatch.

**Resolution:**

1. Check that Postgres meets minimum requirements and supports schema and extension creation.
2. Verify the deployment user owns or can create the `public` and `core` schemas.
3. Check whether `_typeorm` or other unexpected objects interfere with expected schema state.
4. Regenerate the baseline using `extract-core-baseline.sh` from a clean 2.61.0 reference dump.
5. Re-run `verify-core-schema.sh`.

### Symptom: Workspace DDL Fails with Lock Timeout or Conflict

**Likely cause:** A concurrent workspace migration or a locked worker process.

**Resolution:**

1. Look for `DDL_LOCKED` or deferred-operation conflict messages.
2. Ensure only one Nudge instance is mutating workspace schema DDL.
3. Inspect in-progress or failed deferred operations.
4. Remove stale locks or recover the worker process, depending on deployment architecture.
5. Avoid manual DDL on the workspace schema; reapply mutations through supported APIs when possible.

### Symptom: Deferred Operations Never Complete

**Likely cause:** Underlying index, FK, or object state is broken, causing repeated failures.

**Resolution:**

1. Query `deferredWorkspaceOperation` for pending/in-progress items.
2. Review `lastError`, `attempts`, and `position`.
3. Investigate the affected workspace and application.
4. Repair corrupted indexes or constraints.
5. Allow retries up to `MAX_ATTEMPTS`; expired attempts become permanently failed.

### Symptom: Schema Parity Check Fails

**Likely cause:** Manual schema modification or an outdated/mismatched target database.

**Resolution:**

1. Do not edit the target database manually to force parity.
2. Identify whether the difference is in columns, enums, indexes, constraints, or functions.
3. Regenerate the generated migration through the official extraction pipeline if the reference dump changed.
4. Rerun the verification.

### Symptom: Workspace State Is Inconsistent After Partial Upgrade

**Likely cause:** DDL succeeded for some steps but metadata or deferred operations did not finish.

**Resolution:**

1. Stop writes to the affected workspace if corruption risk is suspected.
2. Take a fresh backup.
3. Restore the workspace schema if the inconsistency came from partial destructive DDL.
4. Repopulate or repair metadata through supported API operations.
5. Validate deferred operations and rebuild indices as needed.

### Root Cause Diagnostics

| Diagnostic | Command or location |
|---|---|
| Migration skip flag | `SKIP_MIGRATIONS` environment variable |
| Core migration logs | Startup logs after `running the core schema migrations` |
| Workspace migration errors | Runner error codes, action index, and metadata name |
| Deferred operation state | `core.deferredWorkspaceOperation` table |
| Test migration serializability | Advisory lock `nudge-core-migrations` used by test helper |
| Schema differences | Output of `verify-core-schema.sh` |

**Section sources**
- [migrate.rs:11-25](file://rust/crates/server/src/db/migrate.rs#L11-L25)
- [runner.rs:61-147](file://rust/crates/server/src/workspace_migrations/runner.rs#L61-L147)
- [deferred.rs:72-179](file://rust/crates/server/src/workspace_migrations/deferred.rs#L72-L179)
- [ddl_mod.rs:14-43](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L14-L43)
- [verify-core-schema.sh:12-67](file://rust/tools/verify-core-schema.sh#L12-L67)

## Appendices

### A. Operator Commands Summary

| Goal | Recommended approach |
|---|---|
| Run locally | Follow README quickstart to install Docker, configure environment, and start `nudge-server` |
| Apply core migrations automatically | Deploy Nudge with default `SKIP_MIGRATIONS=false` |
| Skip internal migrations | Set `SKIP_MIGRATIONS=true` only when another system manages core schema |
| Validate schema parity | Run `rust/tools/verify-core-schema.sh` |
| Regenerate baseline | Run `rust/tools/extract-core-baseline.sh` against a clean 2.61.0 dump |
| Run workspace tests | Run `rust/tools/test-workspace.sh` |
| Inspect workspace lifecycle e2e flow | Run `rust/tools/e2e/workspace-lifecycle.inc.sh` within the test harness |

**Section sources**
- [README.md:68-120](file://README.md#L68-L120)
- [HANDOFF-2026-11-28.md:28-47](file://rust/HANDOFF-2026-11-28.md#L28-L47)

### B. Risk Register for Migrations

| Risk | Impact | Mitigation |
|---|---|---|
| Unapplied core migration | Service cannot represent new metadata models | Default to internal migration ownership; never enable skip without alternative pipeline |
| Corrupted baseline | Parity checks fail and deployed schema drifts | Always generate baselines from canonical dump; run verifier in CI |
| Parallel workspace DDL | Inconsistent tenant schema | Single writer policy or advisory locks; defer long-running steps |
| Stale deferred operation | Slow or broken object rebuild | Monitor attempt count, error text, and queue depth |
| Partial workspace upgrade | Read/write inconsistency | Backups, rollbacks, and API-driven repair |
| External manual schema changes | Loss of reproducibility | Centralize schema changes through Nudge migrations or approved pipeline |

[No sources needed since this section summarizes risks from earlier analysis]