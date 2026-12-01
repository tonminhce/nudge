# Data Layer & Storage

<cite>
**Referenced Files in This Document **   
- [README.md](file://README.md)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [rust/baseline/workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql)
- [rust/crates/server/migrations/core/20260101000100_core_baseline.sql](file://rust/crates/server/migrations/core/20260101000100_core_baseline.sql)
- [rust/crates/server/src/db/migrate.rs](file://rust/crates/server/src/db/migrate.rs)
- [rust/crates/server/src/workspace_migrations/mod.rs](file://rust/crates/server/src/workspace_migrations/mod.rs)
- [rust/crates/server/src/workspace_migrations/ddl/mod.rs](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs)
- [rust/crates/server/src/workspace_migrations/ddl/table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [rust/crates/server/src/workspace_migrations/runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [rust/crates/server/src/workspace_migrations/deferred.rs](file://rust/crates/server/src/workspace_migrations/deferred.rs)
- [rust/crates/server/src/workspace_migrations/worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [rust/crates/server/src/state.rs](file://rust/crates/server/src/state.rs)
- [rust/crates/core/src/config.rs](file://rust/crates/core/src/config.rs)
- [rust/research/data-model.md](file://rust/research/data-model.md)
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)
- [rust/tools/verify-core-schema.sh](file://rust/tools/verify-core-schema.sh)
- [rust/tools/dump-normalize.py](file://rust/tools/dump-normalize.py)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Storage Architecture Overview](#storage-architecture-overview)
3. [Database Design and Schema Layers](#database-design-and-schema-layers)
4. [Multi-Tenant Isolation Model](#multi-tenant-isolation-model)
5. [Migration System](#migration-system)
6. [Per-Workspace Schema Evolution](#per-workspace-schema-evolution)
7. [Core Entity Relationships](#core-entity-relationships)
8. [Data Access Patterns and Query Routing](#data-access-patterns-and-query-routing)
9. [Indexing and Search Strategy](#indexing-and-search-strategy)
10. [Integrity Constraints](#integrity-constraints)
11. [Backup and Restore Procedures](#backup-and-restore-procedures)
12. [Performance Tuning Recommendations](#performance-tuning-recommendations)
13. [Schema Validation and Tooling](#schema-validation-and-tooling)
14. [Troubleshooting Guide](#troubleshooting-guide)
15. [Conclusion](#conclusion)

## Introduction

Nudge is a Rust-native, self-hosted CRM whose data layer is built around PostgreSQL with three layered responsibilities:

| Layer | Purpose | Scope |
|---|---|---|
| `public` | Shared extensions and helper functions such as `uuid-ossp`, `unaccent`, `citext`, and an immutable unaccent wrapper. | Database-wide. |
| `core` | Instance metadata, identity, authentication, workspaces, applications, files, connections, roles, permissions, queues, and system configuration. | Server-wide. |
| `workspace_<base36>` | One schema per workspace containing tenant data tables generated from user-defined objects and fields. | Tenant-scoped. |

The README identifies Nudge as “one compiled server, a Postgres database, and static assets,” with multi-tenancy implemented as schema-per-workspace isolation backed by a shared `core` metadata store. The active product version used by the current baselines is 2.61.0, while the research docs document both the upstream reference behavior and how it maps into the Rust implementation.

This document focuses exclusively on the storage architecture: schemas, tenants, migrations, object and record model generation, access patterns, constraints, indexing, durability procedures, and operational guidance.

**Section sources**
- [README.md:1-115](file://README.md#L1-L115)
- [rust/research/data-model.md:1-40](file://rust/research/data-model.md#L1-L40)

## Storage Architecture Overview

```mermaid
graph TB
    Client["HTTP/GraphQL/REST Clients"] --> Server["Nudge Server<br/>Rust · axum · tokio · sqlx"]
    Server --> CorePool["Core PostgreSQL Pool<br/>search_path = core, public"]
    CorePool --> Public["public schema"]
    CorePool --> Core["core schema"]
    Server --> WorkspaceSchemas["One PostgreSQL schema per workspace"]
    Client --> ClientLayer["Frontend and Desktop App"]

    subgraph "PostgreSQL"
        Public
        Core
        WS1["workspace_<base36> (workspaces data)"]
        WS2["workspace_<base36> (workspaces data)"]
        WS3["workspace_<base36> (workspaces data)"]
    end
```

**Diagram sources**
- [README.md:87-115](file://README.md#L87-L115)
- [rust/crates/server/src/state.rs:21-40](file://rust/crates/server/src/state.rs#L21-L40)
- [rust/crates/server/src/db/migrate.rs:15-27](file://rust/crates/server/src/db/migrate.rs#L15-L27)

### Key design decisions

1. **Single database, multiple schemas.** Workspaces do not use separate databases; they are isolated at the schema level using deterministic schema names derived from workspace UUIDs.
2. **Two-tier evolution.** Static SQL baselines drive the instance-wide `core` and `public` layers. Per-workspace DDL is generated at runtime from metadata actions.
3. **Generated tables, not code migrations.** Each user-defined object becomes a physical table; each field becomes a column, enum type, index definition, or trigger depending on its type.
4. **Declarative verification.** The baseline SQL dump is treated as canonical. A byte-equivalent comparison ensures runtime migrations reproduce the expected shape.
5. **Deferred heavy operations.** Index builds, foreign-key validation, and object rebuilds are queued and processed asynchronously because they can be long-running.

```mermaid
flowchart TD
    Request["API / GraphQL request"] --> Auth["Authentication and workspace routing"]
    Auth --> Metadata["Workspace flat metadata cache"]
    Auth --> Routing{"Target is core or workspace?"}
    Routing -->|core| CoreRepo["Core repository"]
    Routing -->|workspace| WorkspaceRepo["Workspace repository"]
    CoreRepo --> CoreSchema["Execute against core schema"]
    WorkspaceRepo --> WorkspaceSchema["Execute against workspace_<base36> schema"]
```

[No sources needed since this diagram shows conceptual workflow, not actual code structure]

**Section sources**
- [rust/crates/server/src/state.rs:21-40](file://rust/crates/server/src/state.rs#L21-L40)
- [rust/research/workspace-migrations.md:1-30](file://rust/research/workspace-migrations.md#L1-L30)

## Database Design and Schema Layers

### Public schema

The `public` schema is intentionally lightweight:

| Object | Responsibility |
|---|---|
| `public.unaccent_immutable(text)` | Immutable SQL wrapper around the `unaccent` function. Required because full-text search columns may call it inside generated expressions. |
| `uuid-ossp` extension | Enables `uuid_generate_v4()` seed values across the database. |
| `unaccent` extension | Accent-insensitive normalization for full-text search. |
| `citext` extension | Case-insensitive text storage, primarily supporting the email column in core users. |

Bootstrap creation happens in a single idempotent migration, and the test harness can recreate these same objects using advisory locking so parallel tests do not race on extension installation.

### Core schema

The `core` schema contains ~80 instance-level entities covering:

- Workspaces and their activation state.
- Users, sessions, API keys, app tokens, and role-based identity.
- Applications, feature flags, and key-value variables.
- Connection providers, messaging channels, calendar channels, and synchronization state.
- Objects, fields, indexes, views, roles, permission rules, webhooks, workflows, logic functions, commands, page layouts, and other metadata.
- Files, attachments, blocklists, agents, chat threads, activities, audits, invitations, notifications, search vectors, and deferred queue entries.
- Enumerated types such as sync stages, message import policies, file status, index type, application variable scope, and many others.

Because Nudge’s current Rust baseline uses direct SQL baselines rather than TypeORM entities, the exact runtime schema comes from `rust/baseline/core-2.61.0.sql`. The older research data model documents some original TypeScript ORM shapes for context; in the Nudge branch, prefer the baseline dump and the Rust source when implementing parity.

### Workspace schemas

Each workspace receives its own schema named `workspace_` followed by the base36 representation of its UUID. For example, a workspace UUID produces a schema like `workspace_6n57znb4w89f8r7xudebmf0`.

Inside that schema live tenant-owned tables:

| Pattern | Meaning |
|---|---|
| `workspace_\<base36\>.person*` | Generated tables and auxiliary structures for the standard *Person* object. |
| `workspace_\<base36\>.company*` | Standard *Company* object data and related structures. |
| `workspace_\<base36\>.deal*` | Deal pipeline records. |
| `workspace_\<base36\>.app_xxxxx` | Tables associated with installed applications. |
| `workspace_\<base36\>.<object_metadata_name>*` | User-created objects mapped to database tables. |
| Enums such as `accessGroup_type_enum`, `attachment_createdBySource_enum`, `blocklist_scope_enum` | Workspace-scoped domain values. |

The workspace baseline dump demonstrates how the same conceptual object generates multiple artifacts: the primary table, composite field columns, relation join tables, foreign-key constraints, indexes, triggers, enums, and search-vector helpers.

**Section sources**
- [rust/baseline/public-2.61.0.sql:1-51](file://rust/baseline/public-2.61.0.sql#L1-L51)
- [rust/baseline/core-2.61.0.sql:1-200](file://rust/baseline/core-2.61.0.sql#L1-L200)
- [rust/baseline/workspace-schema-2.61.0.sql:1-200](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L200)
- [rust/research/data-model.md:14-40](file://rust/research/data-model.md#L14-L40)

## Multi-Tenant Isolation Model

Nudge implements multi-tenancy using PostgreSQL schemas, not row-scoped filters.

| Concern | Mechanism |
|---|---|
| Identifier | `workspaceId` uuid on all `WorkspaceRelatedEntity`-derived core entities. |
| Tenant boundary | One PostgreSQL schema per workspace. |
| Schema naming | `workspace_` + lowercase base36 conversion of the workspace UUID. |
| Record ownership | Record rows include `workspaceId`; table-level access follows the schema connection path, but business-layer checks also enforce workspace scoping. |
| Cross-tenant queries | Not allowed by normal per-tenant connections. |
| Instance metadata | Stored in `core`, never copied into every workspace schema. |
| Workspace-to-schema mapping | `workspace.databaseSchema` varchar column stores the target schema name. |
| Hard isolation | Application layer chooses the correct connection and sets the workspace-specific search path for query execution. |

Important distinction: core entities such as users and API keys are stored once in `core` and linked to one or more workspaces via `core.userWorkspace` and similar relations. Workspace data lives only under the corresponding `workspace_<base36>` schema.

```mermaid
erDiagram
  WORKSPACE {
    uuid id PK
    string displayName
    varchar databaseSchema
    enum activationStatus
    varchar subdomain UK
    varchar customDomain UK
    timestamptz createdAt
    timestamptz updatedAt
    timestamptz deletedAt
  }

  USER {
    uuid id PK
    text email UK
    text firstName
    text lastName
    boolean disabled
    boolean isEmailVerified
    timestamptz createdAt
    timestamptz updatedAt
    timestamptz deletedAt
  }

  USER_WORKSPACE {
    uuid userId FK
    uuid workspaceId FK
    enum locale
    timestamptz createdAt
    timestamptz updatedAt
    timestamptz deletedAt
  }

  RECORD_TABLE {
    uuid id PK
    jsonb data
    uuid workspaceId
    timestamptz createdAt
    timestamptz updatedAt
    timestamptz deletedAt
  }

  WORKSPACE ||--o{ USER_WORKSPACE : "membership"
  USER ||--o{ USER_WORKSPACE : "membership"
  WORKSPACE ||--o{ RECORD_TABLE : "owns"
```

**Diagram sources**
- [rust/research/data-model.md:42-130](file://rust/research/data-model.md#L42-L130)
- [rust/baseline/workspace-schema-2.61.0.sql:1-200](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L200)
- [rust/baseline/core-2.61.0.sql:1266-1308](file://rust/baseline/core-2.61.0.sql#L1266-L1308)

**Section sources**
- [rust/research/data-model.md:14-40](file://rust/research/data-model.md#L14-L40)
- [rust/research/data-model.md:113-155](file://rust/research/data-model.md#L113-L155)

## Migration System

Nudge has two independent migration paths:

| Path | Driver | Target | Lifecycle |
|---|---|---|---|
| Core baseline migration | `sqlx::migrate!` embedded at build time | `public` and `core` schemas | Run once during server startup on the database URL configured by `PG_DATABASE_URL`. |
| Per-workspace schema evolution | Runtime metadata engine | Individual `workspace_<base36>` schemas | Triggered whenever object, field, index, view, role, permission, webhook, workflow, or related metadata changes. |

### Core bootstrap migration

`20260101000000_core_bootstrap.sql` creates:

- `CREATE SCHEMA IF NOT EXISTS "public"`
- `CREATE SCHEMA IF NOT EXISTS "core"`
- `uuid-ossp`, `unaccent`, and `citext` extensions
- `public.unaccent_immutable(text)` as an immutable function

### Core baseline migration

`20260101000100_core_baseline.sql` reproduces the complete expected state of the `core` schema, including all types, tables, constraints, and indexes. It is the authoritative artifact compared against a live dump.

### Startup flow

```mermaid
sequenceDiagram
    participant Main as "Server main"
    participant State as "AppState::connect"
    participant Migrator as "core migration runner"
    participant DB as "PostgreSQL"

    Main->>State: Initialize application state
    State->>DB: Connect using PG_DATABASE_URL
    State->>DB: SET search_path TO core, public
    Main->>Migrator: run(state)
    Migrator->>DB: Skip if SKIP_MIGRATIONS=true
    Migrator->>DB: SET search_path TO public
    Migrator->>DB: sqlx migrate run(core directory)
    Migrator->>DB: Close connection
    Main->>Main: Start HTTP/GraphQL/REST server
```

**Diagram sources**
- [rust/crates/server/src/state.rs:21-40](file://rust/crates/server/src/state.rs#L21-L40)
- [rust/crates/server/src/db/migrate.rs:15-27](file://rust/crates/server/src/db/migrate.rs#L15-L27)

### Controlled shutdown

The migrator honors `SKIP_MIGRATIONS=true` or `SKIP_MIGRATIONS=1`, which is useful for deployments where database initialization is outsourced or disabled in specific environments.

**Section sources**
- [rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql:1-20](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql#L1-L20)
- [rust/crates/server/migrations/core/20260101000100_core_baseline.sql:1-80](file://rust/crates/server/migrations/core/20260101000100_core_baseline.sql#L1-L80)
- [rust/crates/server/src/db/migrate.rs:9-27](file://rust/crates/server/src/db/migrate.rs#L9-L27)

## Per-Workspace Schema Evolution

The per-workspace migration subsystem does not rely on a persistent `workspace_migration` history table. Instead, it computes the difference between desired and current metadata, transforms that diff into an ordered action list, applies it, updates the workspace’s metadata version, then invalidates caches.

### Action model

| Concept | Description |
|---|---|
| Universal flat entity | Metadata described with stable identifiers instead of transient database IDs. |
| Universal action | Create/update/delete envelope keyed by metadata name and universal identifier. |
| Flat action | Same action transpiled to runtime IDs (`objectMetadataId`, field ids, index ids). |
| Workspace migration | An envelope wrapping a sequence of actions and identifying the producing application. |
| Deferred operation | Long-running or safety-sensitive operation persisted in `core.deferredWorkspaceOperation`. |

### Builder pipeline

1. Build universal flat entity maps from desired metadata.
2. Compute differences against cached current maps.
3. Expand side effects such as dependent options, indexes, page layout widgets, and views.
4. Validate each entity change through per-metadata-name builders and validators.
5. Aggregate non-relation field creates into parent object creates.
6. Pair related sides of relations.
7. Prioritize `searchVector` creations and rebuilds after other columns exist.
8. Produce a strictly ordered final action list.

The order is important because later actions assume relationships created earlier. Violating the documented contract—deleting referenced objects before dependents, creating indexes before their backing columns, rebuilding search vectors before computed fields—are unsafe.

### Execution model

The runner executes actions twice within one transaction:

| Phase | Purpose |
|---|---|
| Metadata phase | INSERT/UPDATE/DELETE rows in core metadata tables so the flat maps stay consistent. |
| Workspace-schema phase | Generate and apply DDL against the workspace schema: create tables, add/enums/columns/indexes, rename, drop, rebuild tsvector. |
| Post-commit | Invalidate metadata cache and increment `workspace.metadataVersion`. |

If an error occurs during a schema-affecting action, recovery is rollback plus best-effort metadata reconciliation, not replay of previous migrations.

```mermaid
flowchart TD
    Desired["Desired metadata map"] --> Current["Current cached metadata map"]
    Current --> Diff["Compute diff"]
    Diff --> SideEffects["Expand side effects"]
    SideEffects --> Validate["Validate per-metadata handlers"]
    Validate --> Aggregate["Aggregate and prioritize"]
    Aggregate --> Ordered["Ordered action list"]
    Ordered --> MetadataPhase["Apply metadata rows"]
    MetadataPhase --> SchemaPhase["Apply workspace-schema DDL"]
    SchemaPhase --> Commit["Update metadataVersion and invalidate cache"]
```

**Diagram sources**
- [rust/research/workspace-migrations.md:1-30](file://rust/research/workspace-migrations.md#L1-L30)
- [rust/crates/server/src/workspace_migrations/runner.rs:1-60](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L60)
- [rust/research/workspace-migrations.md:180-250](file://rust/research/workspace-migrations.md#L180-L250)

**Section sources**
- [rust/research/workspace-migrations.md:1-120](file://rust/research/workspace-migrations.md#L1-L120)
- [rust/research/workspace-migrations.md:180-360](file://rust/research/workspace-migrations.md#L180-L360)
- [rust/crates/server/src/workspace_migrations/runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)

## Core Entity Relationships

The most important core entities for data-layer reasoning are:

| Entity | Role | Relationship |
|---|---|---|
| `workspace` | Tenant container | Has zero or many users, applications, API keys, feature flags, and files. |
| `user` | Identity | Belongs to zero or more workspaces through `userWorkspace`. |
| `userWorkspace` | Membership | Bridges `user` and `workspace`. |
| `application` | Feature or integration bundle | Installed in a workspace and referenced by object/application-scoped metadata. |
| `role` | Permission collection | Assigned to users, API keys, agents, and applications. |
| `objectMetadata` | User or system data table description | Defines object name, label, visibility, searchability, audit logging, duplicate criteria, and relation targets. |
| `fieldMetadata` | Column or association descriptor | Can be scalar, composite, select, relation, or search-related; often references `objectMetadata`. |
| `index` | Query acceleration rule | Applied to objects and fields. |
| `deferredWorkspaceOperation` | Background workload | Tracks asynchronous schema-affecting tasks for a workspace. |

### Core relationship model

```mermaid
erDiagram
  WORKSPACE ||--o{ APPLICATION : "contains"
  WORKSPACE ||--o{ API_KEY : "owns"
  WORKSPACE ||--o{ FEATURE_FLAG : "owns"
  WORKSPACE ||--o{ KEY_VALUE_PAIR : "owns"
  WORKSPACE ||--o{ OBJECT_METADATA : "owns"
  WORKSPACE ||--o{ USER_WORKSPACE : "has members"
  WORKSPACE ||--o{ DEFERRED_WORKSPACE_OPERATION : "owns"

  USER ||--o{ USER_WORKSPACE : "memberships"

  OBJECT_METADATA ||--o{ FIELD_METADATA : "declares fields"
  OBJECT_METADATA ||--o{ INDEX : "targets"

  DEFERRED_WORKSPACE_OPERATION }o--|| USER : "created_by"
```

**Diagram sources**
- [rust/baseline/core-2.61.0.sql:1266-1308](file://rust/baseline/core-2.61.0.sql#L1266-L1308)
- [rust/research/data-model.md:60-155](file://rust/research/data-model.md#L60-L155)

Note on versioning: the research data model documents original TypeScript ORM entities such as `WorkspaceActivationStatus`, `WorkspaceDiscoverability`, default avatar URL handling, and TypeORM-generated constraint and index names. When porting constraints, avoid copying those generated names; rely on the current Rust source and `rust/baseline/core-2.61.0.sql`.

**Section sources**
- [rust/baseline/core-2.61.0.sql:1200-1350](file://rust/baseline/core-2.61.0.sql#L1200-L1350)
- [rust/research/data-model.md:42-155](file://rust/research/data-model.md#L42-L155)

## Data Access Patterns and Query Routing

### Default search path

The shared core pool sets `search_path TO core, public` on each new connection. This means core repositories normally target `core` without explicit schema qualification.

### Core vs workspace routing

Requests affecting workspace data must explicitly connect to the workspace’s generated schema. Core repositories read identity, permissions, roles, workspace configuration, and metadata from `core`. Workspace repositories execute statements under the corresponding `workspace_<base36>` namespace.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant API as "API route"
    participant Workspace as "Workspace router"
    participant Repo as "Repository"
    participant PG as "PostgreSQL"

    Client->>API: Request with workspace context
    API->>Workspace: Resolve target workspace
    Workspace->>Repo: Call repository scoped to workspace schema
    Repo->>PG: Execute query under workspace_<base36>
    Repo->>PG: Optionally fall back to core for metadata
    PG-->>Repo: Result set
    Repo-->>API: Domain result
```

[No sources needed since this diagram shows conceptual workflow, not actual code structure]

### Caching

The server initializes a metadata cache and a permission cache alongside the core database pool and Redis client. Because workspace schema changes mutate metadata rows and DDL simultaneously, successful completion triggers cache invalidation to keep subsequent requests consistent.

### Query builder and filter translation

The frontend-core query builder and server-side filter modules translate user-visible filters into efficient Postgres conditions. Index-heavy operations such as searches go through workspace schema indexes and PostgreSQL full-text operators. Non-indexable fallback filters may use ILIKE-style patterns subject to a configurable timeout.

**Section sources**
- [rust/crates/server/src/state.rs:21-40](file://rust/crates/server/src/state.rs#L21-L40)
- [rust/crates/core/src/config.rs:22-46](file://rust/crates/core/src/config.rs#L22-L46)
- [rust/crates/core/src/config.rs:98-140](file://rust/crates/core/src/config.rs#L98-L140)

## Indexing and Search Strategy

### Index categories

| Category | Example | Purpose |
|---|---|---|
| Primary key | Every generated table includes a UUID `id` primary key. | Row lookup, relations, and deletion propagation. |
| Unique constraints | Email, workspace membership combinations, unique field mappings. | Identity and data integrity. |
| Foreign keys | Records to workspace, users to workspaces, dependencies across metadata. | Referential integrity and cascade semantics. |
| Workspace-scoped query indices | `workspaceId`, search vector columns, enum discriminator columns. | Filter performance. |
| Full-text index | GIN-based search index on `tsvector` columns. | Accent-insensitive text search. |
| Deferred index operations | Rebuilt asynchronously in batches. | Avoid blocking metadata mutations. |

### Generated table identity

The workspace DDL generator defaults every table to:

```
"id" uuid PRIMARY KEY DEFAULT gen_random_uuid()
```

When no explicit columns are supplied, this bare ID definition is still applied, keeping empty-looking schema artifacts usable.

### Full-text search

Nudge uses PostgreSQL `tsvector` columns combined with the `unaccent` extension. The immutable wrapper `public.unaccent_immutable(text)` exists specifically so generated columns can call `unaccent` inside a `GENERATED ALWAYS AS` expression safely.

### Deferred index rebuild

Heavy index construction is modeled as a deferred operation named `build_index`. The worker polls pending operations with jitter, claims up to ten per pass, retries with exponential backoff, and resets stale in-flight operations periodically.

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> InProgress : "Claimed by worker"
    InProgress --> Pending : "Failure before MAX_ATTEMPTS"
    InProgress --> Failed : "Attempts exceeded"
    InProgress --> Pending : "Backoff elapsed"
    InProgress --> Committed : "Execution succeeds"
    Failed --> Pending : "Retry schedule"
    Committed --> [*]
```

**Diagram sources**
- [rust/crates/server/src/workspace_migrations/deferred.rs:64-104](file://rust/crates/server/src/workspace_migrations/deferred.rs#L64-L104)
- [rust/crates/server/src/workspace_migrations/worker.rs:138-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L138-L197)

### Performance recommendations for indexing

1. Use dedicated B-tree or GIN indexes on high-cardinality columns used for filtering and ordering.
2. Prefer workspace-scoped indexes for per-tenant range scans.
3. Avoid over-indexing JSONB payloads unless you consistently query known virtual paths.
4. Use partial indexes for filtered scenarios such as soft-deleted records or active-only workloads.
5. Defer large GIN rebuilds during peak metadata write traffic.
6. Monitor index bloat caused by repeated workspace DDL drops and recreations during development.
7. Keep search_vector rebuilds in the deferred queue because rebuilding a large table can lock indexes during generation.

**Section sources**
- [rust/crates/server/src/workspace_migrations/ddl/table.rs:7-60](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L7-L60)
- [rust/baseline/public-2.61.0.sql:17-51](file://rust/baseline/public-2.61.0.sql#L17-L51)
- [rust/crates/server/src/workspace_migrations/worker.rs:1-58](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L58)
- [rust/crates/server/src/workspace_migrations/deferred.rs:20-104](file://rust/crates/server/src/workspace_migrations/deferred.rs#L20-L104)

## Integrity Constraints

### Hard database constraints

From the baseline schemas and research model:

- Primary keys on core entities and generated workspace tables.
- `email` uniqueness for active users.
- `userId`+`workspaceId` uniqueness for active workspace memberships.
- Unique workspace subdomains and optional custom domains.
- Workspace activation constraints requiring either an initial status or a valid default role and schema mapping.
- Deferred operation foreign key from `core.deferredWorkspaceOperation.workspaceId` to `core.workspace.id` with `ON DELETE CASCADE`.
- Deferrable foreign-key cycles between `workspace` and `application`, allowing controlled dependency resolution.
- Soft-delete constraints using partial indexes on `deletedAt IS NULL`.

### Soft delete pattern

Several core entities expose `createdAt`, `updatedAt`, and a nullable `deletedAt` timestamp. Queries targeting workspace data and core admin surfaces should usually filter out deleted rows, often enforced via partial indexes on `userId`/`workspaceId` combinations.

### Workspace lifecycle constraint

Workspaces have an activation state machine that includes creation statuses, active, inactive, and suspended. During PENDING_CREATION or ONGOING_CREATION states, certain validations require a default role and a database schema to exist before completion.

### Schema evolution safety

Runtime DDL is executed with a configurable `DDL_LOCK_TIMEOUT`. The server also provides a `WORKSPACE_SCHEMA_DDL_LOCKED` environment flag used during hot upgrades or maintenance to prevent concurrent schema-altering mutations.

```mermaid
flowchart TD
    Mutation["Workspace metadata mutation"] --> CheckLock{"DDL locked?"}
    CheckLock -->|Yes| Block["Reject schema-affecting mutations"]
    CheckLock -->|No| Validate["Validate metadata diffs"]
    Validate --> Apply["Apply metadata rows and workspace DDL"]
    Apply --> Defer{"Long-running operation?"}
    Defer -->|Yes| Queue["Persist deferredWorkspaceOperation"]
    Defer -->|No| Complete["Update metadataVersion and clear cache"]
    Queue --> Worker["Background worker"]
    Worker --> Complete
```

**Diagram sources**
- [rust/crates/server/src/workspace_migrations/runner.rs:60-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L60-L120)
- [rust/crates/core/src/config.rs:120-140](file://rust/crates/core/src/config.rs#L120-L140)

**Section sources**
- [rust/research/data-model.md:113-210](file://rust/research/data-model.md#L113-L210)
- [rust/baseline/core-2.61.0.sql:1266-1308](file://rust/baseline/core-2.61.0.sql#L1266-L1308)
- [rust/baseline/core-2.61.0.sql:3353-3357](file://rust/baseline/core-2.61.0.sql#L3353-L3357)
- [rust/crates/server/src/workspace_migrations/runner.rs:60-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L60-L120)
- [rust/crates/core/src/config.rs:120-140](file://rust/crates/core/src/config.rs#L120-L140)

## Backup and Restore Procedures

Nudge stores relational data in PostgreSQL and file attachments outside the default data-directory path, typically on local disk or S3-compatible storage.

### Core backup scope

For full isolation guarantees, distinguish what lives in PostgreSQL versus external storage:

| Component | Storage | Notes |
|---|---|---|
| Core metadata | PostgreSQL `core` schema | Authentication, workspaces, roles, permissions, metadata, queues. |
| Public helpers | PostgreSQL `public` schema | Extensions and immutable functions. |
| Workspace data | PostgreSQL `workspace_<base36>` schemas | Tenant records generated from objects and fields. |
| File bodies | Local disk or S3 | Governed by `STORAGE_LOCAL_PATH` or an S3 driver. |
| Cache/session materialization | Redis | Ephemeral state unless configured otherwise; not a durable backup. |

### Recommended logical backup

Use `pg_dump` or your managed-provider equivalent against the Nudge database URL. Include both `public` and `core` and all workspace schemas. If workspace schemas are numerous, script selection from `pg_namespace`:

```text
SELECT schema_name
FROM pg_namespace
WHERE schema_name LIKE 'workspace_%'
   OR schema_name IN ('public', 'core');
```

### Recommended physical backup

Use the underlying provider’s snapshot, WAL archival, or PITR mechanism. PostgreSQL 16 is the baseline version indicated by the generated dumps.

### Restore procedure

1. Provision a compatible PostgreSQL 16 cluster.
2. Restore base backups or perform point-in-time recovery.
3. If upgrading, start the server once so core migrations can run against `public` and `core`.
4. Verify the core schema against the current baseline.
5. Validate that workspace schemas match expectations by inspecting workspace records.
6. Ensure file storage matches the original location or migration plan.
7. Update any secrets or external integrations; database restore alone does not update encryption keys, API providers, or remote file buckets.

### Encryption and key rotation

The config supports `ENCRYPTION_KEY` and `FALLBACK_ENCRYPTION_KEY`. Rotating keys requires supported application-level key migration; restoring into a cluster with missing old keys will not transparently decrypt existing encrypted payloads unless both keys remain available during transition.

### Backfill considerations

Large index rebuilds and metadata changes are intentionally deferred. After restore, check `core.deferredWorkspaceOperation` for any remaining pending or failed operations so background workers can finish consistency work.

**Section sources**
- [rust/baseline/public-2.61.0.sql:1-51](file://rust/baseline/public-2.61.0.sql#L1-L51)
- [rust/baseline/core-2.61.0.sql:1266-1308](file://rust/baseline/core-2.61.0.sql#L1266-L1308)
- [rust/crates/core/src/config.rs:22-46](file://rust/crates/core/src/config.rs#L22-L46)
- [rust/crates/core/src/config.rs:140-229](file://rust/crates/core/src/config.rs#L140-L229)

## Performance Tuning Recommendations

### Connection pool settings

The default core pool uses `PG_POOL_MAX_CONNECTIONS` with an acquire timeout of ten seconds. Tune `max_connections` relative to:

- Number of Nudge server processes.
- Peak concurrent GraphQL/REST consumers.
- Heavy background jobs such as index rebuilds and metadata operations.
- Workspace schema count if cross-workspace administrative queries occur.

### Transaction behavior

- Keep workspace schema mutations in short transactions where possible.
- Defer expensive indexes to the background worker.
- Avoid long-running scans over `core.deferredWorkspaceOperation` during peak times.
- Enable statement timeout tuning where appropriate for large workspace migrations.

### Query performance

- Favor exact lookups and indexed comparisons over ILLIKE-like patterns.
- Use workspace-scoped filters first; global prefix matching is expensive.
- Select only needed columns from generated workspace tables because they can grow rapidly.
- Avoid scanning across all workspace schemas from a single connection; route queries per workspace.
- Consider extending the workspace baseline dump to confirm new indexes are present after rollout.

### Search optimization

- Keep the `unaccent` function in `public` as an immutable function.
- Rebuild full-text search indexes after bulk imports.
- Watch for plans switching to sequential scans when predicate selectivity is poor.
- Limit free-text search on very large objects.

### Disk and WAL tuning

- Allocate sufficient shared memory for complex GIN indexes.
- Monitor checkpoint frequency when performing metadata batch mutations.
- Avoid frequent DROP+RECREATE of workspace tables in production; prefer ADD/DROP/RENAME with deferred indexes.

[No sources needed since this section provides general guidance]

## Schema Validation and Tooling

### Reference baseline parity

The repository maintains a byte-level baseline comparison process:

1. Generate a live schema dump.
2. Normalize the dump and the committed baseline using `dump-normalize.py`.
3. Compare statement sets after renaming the active schema and removing transient artifacts such as TypeORM internal metadata.
4. Fail if the live schema differs from the expected baseline.

### Automated verification script

`verify-core-schema.sh` compares several aspects of the target database against a reference database:

| Comparison | What it validates |
|---|---|
| Columns | Core table column names, types, nullability, and defaults. |
| Enums | Enum type names and labels. |
| Indexes | Core index definitions. |
| Constraints | Constraint types and definitions on core relations. |
| Functions | Function definitions under `public`. |

### Normalization

`dump-normalize.py` removes statement noise, owner clauses, restrictive directives, and normalized object identifiers so comparisons remain meaningful despite deployment-time variations. It can optionally sort column definitions deterministically for reproducible diffs.

```mermaid
flowchart TD
    Baseline["Baseline SQL dump"] --> Normalize["dump-normalize.py"]
    LiveDump["Live database dump"] --> Normalize
    Normalize --> SetComparison["Normalize statement sets"]
    SetComparison --> Difference{"Sets differ?"}
    Difference -->|No| Pass["Schema validated"]
    Difference -->|Yes| Fail["Print only-base-only-live diffs"]
```

**Diagram sources**
- [rust/tools/dump-normalize.py:1-76](file://rust/tools/dump-normalize.py#L1-L76)
- [rust/tools/verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)

**Section sources**
- [rust/tools/verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)
- [rust/tools/dump-normalize.py:1-76](file://rust/tools/dump-normalize.py#L1-L76)

## Troubleshooting Guide

### Core migrations fail on startup

**Likely causes:**

- Missing required database URL.
- Insufficient privileges for `CREATE EXTENSION`, `CREATE SCHEMA`, or installing `uuid-ossp`, `unaccent`, or `citext`.
- Running migrations against the wrong database.

**Checks:**

- Confirm `PG_DATABASE_URL` points to the intended database.
- Ensure the service user can create schemas and extensions.
- If migrations are intentionally skipped, verify `SKIP_MIGRATIONS=true` is intentional.

**Section sources**
- [rust/crates/server/src/db/migrate.rs:9-27](file://rust/crates/server/src/db/migrate.rs#L9-L27)
- [rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql:1-20](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql#L1-L20)

### Workspace DDL is rejected

**Likely causes:**

- `WORKSPACE_SCHEMA_DDL_LOCKED=true`.
- A schema-affecting deferred operation is already running for the workspace.
- Conflicting or malformed metadata diff.

**Checks:**

- Temporarily disable schema mutations only when diagnosing a problem.
- Inspect `core.deferredWorkspaceOperation` for pending or in-progress operations.
- Review the failing metadata action and ensure referenced objects exist.

**Section sources**
- [rust/crates/core/src/config.rs:120-140](file://rust/crates/core/src/config.rs#L120-L140)
- [rust/crates/server/src/workspace_migrations/runner.rs:60-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L60-L120)

### Deferred index or validation job never completes

**Likely causes:**

- Worker process is not running.
- Backoff timer has not elapsed.
- Operation hit `MAX_ATTEMPTS`.
- Stale in-progress state after crash.

**Checks:**

- Confirm the deferred worker loop is active.
- Check operation attempts and last error.
- Let stale recovery reset stuck work if necessary.
- Re-run the relevant metadata mutation only after verifying idempotency.

**Section sources**
- [rust/crates/server/src/workspace_migrations/worker.rs:138-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L138-L197)
- [rust/crates/server/src/workspace_migrations/deferred.rs:64-104](file://rust/crates/server/src/workspace_migrations/deferred.rs#L64-L104)

### Core schema differs from baseline

**Likely causes:**

- Manual migration against production or staging.
- Orphaned extensions or functions.
- Drift introduced by an outdated deploy.
- Test harness altering shared objects.

**Resolution:**

- Reproduce against a fresh database.
- Run `verify-core-schema.sh`.
- Investigate differences reported by the normalized statement comparison.
- Avoid ad-hoc schema changes; prefer migrations or updated baselines.

**Section sources**
- [rust/tools/verify-core-schema.sh:1-67](file://rust/tools/verify-core-schema.sh#L1-L67)
- [rust/tools/dump-normalize.py:1-76](file://rust/tools/dump-normalize.py#L1-L76)

### Tenant sees empty data

**Likely causes:**

- Wrong workspace selected in routing.
- Workspace schema missing.
- Workspace not activated yet.
- Filters excluding all records.

**Checks:**

- Verify `workspace.databaseSchema` resolves to an existing PostgreSQL schema.
- Confirm activation state permits reads.
- Ensure workspace-scoped repository was used rather than a core repository.

**Section sources**
- [rust/research/data-model.md:20-40](file://rust/research/data-model.md#L20-L40)
- [rust/research/data-model.md:80-113](file://rust/research/data-model.md#L80-L113)

## Conclusion

Nudge’s data layer combines a small, stable Postgres foundation with a dynamic workspace schema engine. The `public` and `core` layers provide extensions, identity, multi-tenant metadata, security, and persistence primitives. Each workspace receives a generated schema whose structure mirrors the declared object model.

Operational stability depends on keeping the core baseline accurate, honoring workspace DDL locking rules, letting background workers finish deferred jobs, and validating the deployed schema against committed dumps. The separation of core from workspace data gives strong isolation boundaries, while the metadata-driven model makes Nudge’s data model itself a deployable, evolvable asset.

[No sources needed since this section summarizes without analyzing specific files]