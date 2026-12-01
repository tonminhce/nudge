# Schema Isolation & Multi-Tenancy

<cite>
**Referenced Files in This Document**
- [config.rs](file://rust/crates/core/src/config.rs)
- [ids.rs](file://rust/crates/core/src/ids.rs)
- [README.md](file://README.md)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [workspace-migrations.md](file://rust/research/workspace-migrations.md)
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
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
This document explains Nudge's schema-based multi-tenancy model. Nudge is a Rust backend that uses one Postgres database per application deployment, with:

- A shared `core` schema for tenant metadata, roles, permissions, configuration, and system state.
- One isolated PostgreSQL schema per workspace for user-owned records, views, indexes, and runtime metadata.
- Deterministic naming so any workspace schema can be derived from its UUID without reading the database.
- Runtime query execution inside each workspace schema to enforce isolation at the database level.

This approach isolates user data by default: queries do not reach into another workspace schema unless explicitly written against it, which ordinary record APIs do not do.

## Project Structure
Nudge's multi-tenancy touches three layers:

1. **Core identity layer**: converts workspace UUIDs into stable PostgreSQL schema names.
2. **Workspace lifecycle layer**: creates, activates, seeds, and tears down workspace schemas and core-level workspace records.
3. **Query/migration layer**: builds SQL against a resolved workspace schema name and executes it under the correct schema context.

```mermaid
graph TB
    Client["Client / API Caller"]
    AuthLayer["Workspace Lifecycle Layer<br/>creates, activates, drops workspaces"]
    CoreSchema["PostgreSQL `core` Schema<br/>tenant metadata, roles, permissions"]
    WorkspaceSchema["PostgreSQL `<workspace_schema>` Schemas<br/>user objects and data"]
    QueryRunner["Query Runner<br/>builds schema-scoped SQL"]
    MigrationRunner["Workspace Migration Runner<br/>applies DDL in workspace schema"]

    Client --> AuthLayer
    Client --> QueryRunner
    AuthLayer --> CoreSchema
    AuthLayer --> WorkspaceSchema
    QueryRunner --> WorkspaceSchema
    QueryRunner --> CoreSchema
    MigrationRunner --> WorkspaceSchema
```

**Diagram sources**
- [workspace_lifecycle.rs:915-1217](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1217)
- [sql.rs:336-410](file://rust/crates/server/src/query/repository/sql.rs#L336-L410)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)

**Section sources**
- [README.md](file://README.md)

## Core Components
Nudge has five principal components relevant to schema isolation and multi-tenancy.

| Component | Responsibility | Location |
|---|---|---|
| Workspace schema name generator | Converts a workspace UUID into a PostgreSQL-safe, deterministic schema name prefixed with `workspace_`. | `rust/crates/core/src/ids.rs` |
| Workspace lifecycle | Creates subdomains, persisting workspace rows; activates workspace records and creates the first workspace schema; seeds role metadata. | `rust/crates/server/src/auth/workspace_lifecycle.rs` |
| Repository SQL builder | Computes and caches each object's physical table name and schema; quotes identifiers safely. | `rust/crates/server/src/query/repository/sql.rs` |
| Workspace migration runner | Applies metadata-driven DDL inside each workspace schema during standard-object seeding and runtime metadata changes. | `rust/crates/server/src/workspace_migrations/runner.rs` |
| Configuration | Enables features such as locking or restricting workspace DDL operations. | `rust/crates/core/src/config.rs` |

**Section sources**
- [ids.rs:3-53](file://rust/crates/core/src/ids.rs#L3-L53)
- [workspace_lifecycle.rs:31-32](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L31-L32)
- [sql.rs:257-272](file://rust/crates/server/src/query/repository/sql.rs#L257-L272)
- [config.rs:12-48](file://rust/crates/core/src/config.rs#L12-L48)

## Architecture Overview

### Schema Boundary
The architecture splits responsibility between two schema families:

| Scope | Purpose | Examples |
|---|---|---|
| Shared `core` schema | Tenant registry, users, roles, permissions, features, webhooks, workflows, application metadata, deferred operations, search configuration. | `core.workspace`, `core.user`, `core.role`, `core.objectMetadata` |
| Per-workspace schema | All tables generated for standard objects (`company`, `person`, `opportunity`, `task`, `note`, etc.), custom objects, indexes, relations, enum types, and generated structures. | `workspace_<id>.company`, `workspace_<id>.person`, ... |
| Shared `public` schema | Shared infrastructure functions provided by Postgres tooling or bootstrap scripts; not where tenant data lives. | `public.unaccent_immutable` |

```mermaid
graph LR
    PublicSchema["`public` schema<br/>shared utilities"]
    CoreSchema["`core` schema<br/>tenant registry + global metadata"]
    TenantA["`workspace_aaa...`<br/>Workspace A user data"]
    TenantB["`workspace_bbb...`<br/>Workspace B user data"]
    TenantC["`workspace_ccc...`<br/>Workspace C user data"]

    CoreSchema --> TenantA
    CoreSchema --> TenantB
    CoreSchema --> TenantC
    PublicSchema -.-> CoreSchema
    TenantA -.- TenantB
    TenantA -.- TenantC
    TenantB -.- TenantC
```

**Diagram sources**
- [public-2.61.0.sql:18-23](file://rust/baseline/public-2.61.0.sql#L18-L23)
- [core-2.61.0.sql:32-44](file://rust/baseline/core-2.61.0.sql#L32-L44)
- [workspace-schema-2.61.0.sql:18-23](file://rust/baseline/workspace-schema-2.61.0.sql#L18-L23)

**Section sources**
- [public-2.61.0.sql:18-46](file://rust/baseline/public-2.61.0.sql#L18-L46)
- [core-2.61.0.sql:32-2600](file://rust/baseline/core-2.61.0.sql#L32-L2600)
- [workspace-schema-2.61.0.sql:18-60](file://rust/baseline/workspace-schema-2.61.0.sql#L18-L60)

### Data Model Boundaries
The baseline dump for `core` contains hundreds of metadata tables, including:

- Object and field metadata definitions.
- Roles, permissions, row-level rules, access groups, and permissions flags.
- Application registration and variables.
- Webhooks, workflows, agents, integrations, channels, and settings menus.
- Deferred workspace migrations and upgrade tracking.
- User accounts and workspace membership.

This contrasts with per-workspace schema dumps, which contain tenant-specific tables such as companies, people, opportunities, tasks, notes, timelines, workflow runs, workspace members, record shares, short links, message threads, and agent chat entities.

**Section sources**
- [core-2.61.0.sql:754-2600](file://rust/baseline/core-2.61.0.sql#L754-L2600)
- [workspace-schema-2.61.0.sql:1280-2450](file://rust/baseline/workspace-schema-2.61.0.sql#L1280-L2450)

## Detailed Component Analysis

### Workspace Schema Name Algorithm
Every workspace schema follows this rule:

```text
workspace_schema_name = "workspace_" + base36(uuid_simple())
```

Implementation details:

1. The UUID is normalized to a simple hexadecimal representation.
2. That 32-character hex string is parsed as a base-16 number into a 128-bit integer.
3. The integer is converted to base-36 using digits `0–9` and lowercase letters `a–z`.
4. The resulting string is prefixed with `workspace_`.

Key consequences:

- A schema name is fully deterministic for a given workspace UUID.
- There are no UUID separators, slashes, dots, dashes, or other characters with special Postgres identifier semantics.
- Lowercase base-36 digits keep identifiers compact while still being readable after the prefix.
- Tests assert known mappings such as small numeric IDs producing expected short suffixes like `16`, `z`, or `10`.

```mermaid
flowchart TD
    Start(["Input: workspace_id UUID"]) --> Simple["Normalize UUID to simple hex"]
    Simple --> Parse["Parse hex string as u128 value"]
    Parse --> Convert["Convert u128 to base-36 string"]
    Convert --> Prefix["Prefix with `workspace_`"]
    Prefix --> End(["Output: PostgreSQL schema name"])

    subgraph Naming Rules
        Allowed["Lowercase letters and digits"]
        Length["Variable length depending on UUID value"]
        Deterministic["Same UUID always produces same name"]
    end
```

**Diagram sources**
- [ids.rs:5-36](file://rust/crates/core/src/ids.rs#L5-L36)

**Section sources**
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)

### Subdomain Naming Versus Schema Naming
Subdomain names used for workspace discovery have different constraints from workspace schema names:

| Property | Subdomain | Workspace schema name |
|---|---|---|
| Source | Email domain, display name slug, random generator, or explicit input | Deterministically computed from workspace UUID |
| Maximum length enforced | Yes; 30 characters plus collision handling | Not directly length-limited here; driven by UUID length |
| Collision strategy | Tries numbered suffixes up to a limit and then random fallbacks | None; UUID uniqueness guarantees no collision |
| Validation target | Database-wide unique subdomain in `core.workspace` | PostgreSQL identifier uniqueness across schemas |
| Example purpose | User-facing routing, URL segments, invitations | Database namespace for tenant objects |

The workspace creation endpoint accepts an optional subdomain, validates it, checks availability in the `core.workspace` table, and falls back to generating candidates based on email and display name when not supplied.

**Section sources**
- [workspace_lifecycle.rs:31-32](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L31-L32)
- [workspace_lifecycle.rs:860-913](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L860-L913)
- [workspace_lifecycle.rs:915-1011](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1011)

### Workspace Creation Flow
Workspace creation does not immediately create the workspace schema. It performs the following steps in a transaction:

1. Validate the workspace display name.
2. Read caller identity and locale from `core.user`.
3. Normalize or generate the subdomain.
4. Insert the workspace record with status `PENDING_CREATION`.
5. Insert the workspace's custom application record.
6. Link the calling user to the workspace through `core.userWorkspace`.
7. Issue a login token scoped to the new workspace.
8. Return the workspace identity and initial token to the client.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Auth as "Auth Layer"
    participant Core as "`core` Schema"
    participant Tokens as "Token Service"

    Client->>Auth: Create workspace request
    Auth->>Core: Read caller user
    Auth->>Auth: Validate or generate subdomain
    Auth->>Core: Insert workspace (status pending creation)
    Auth->>Core: Insert custom application
    Auth->>Core: Insert userWorkspace link
    Auth-->>Tokens: Issue scoped login token
    Tokens-->>Auth: Login token
    Auth-->>Client: Workspace ID + login token
```

**Diagram sources**
- [workspace_lifecycle.rs:915-1011](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1011)

**Section sources**
- [workspace_lifecycle.rs:915-1011](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1011)

### Workspace Activation and Schema Creation
Activation is where the workspace becomes operational and acquires its schema.

Steps:

1. Load workspace record by ID.
2. If status is already created or active, return existing workspace state.
3. Lock activation with optimistic concurrency against `activationStatus` and timestamp.
4. Confirm the activating user is linked to the workspace.
5. Compute the workspace schema name via the UUID-to-base36 function.
6. Create the workspace schema if it does not exist.
7. Insert core-level roles, including admin, member, and the workspace custom application role.
8. Assign the calling user as a workspace admin target.
9. Update the workspace record with the generated `databaseSchema`, default role, and created status.
10. Seed standard objects into the new workspace schema.
11. Invalidate and rebuild permission/access-group caches.

```mermaid
flowchart TD
    Start(["Activate workspace"]) --> Lookup["Lookup workspace by id"]
    Lookup --> AlreadyActive{"Already created or active?"}
    AlreadyActive -->|Yes| ReturnExisting["Return existing workspace state"]
    AlreadyActive -->|No| Lock["Lock activation with timestamp check"]
    Lock --> MemberCheck["Verify activator belongs to workspace"]
    MemberCheck --> SchemaName["Compute workspace schema name from UUID"]
    SchemaName --> CreateSchema["Create workspace schema"]
    CreateSchema --> Roles["Insert workspace roles"]
    Roles --> AdminTarget["Assign creator as admin target"]
    AdminTarget --> PersistSchema["Persist schema name in workspace record"]
    PersistSchema --> Seed["Seed standard objects"]
    Seed --> RebuildCache["Invalidate and rebuild permission caches"]
    RebuildCache --> End(["Activated workspace"])
```

**Diagram sources**
- [workspace_lifecycle.rs:1015-1217](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1015-L1217)

Important behavior:

- `CREATE SCHEMA IF NOT EXISTS` protects against re-invocation but must still respect authorization before persisting schema state.
- On success, standard objects are seeded after activation commits, and errors during seeding are logged rather than rolled back through the current activation transaction path.
- After successful seeding, metadata maps are rebuilt so the metadata engine recognizes the newly activated workspace.

**Section sources**
- [workspace_lifecycle.rs:1015-1217](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1015-L1217)

### Query Routing Through Workspace Schema Name
The repository SQL layer computes object metadata and binds each entity to a physical schema name. In test scaffolding, this includes:

- Resolving the workspace schema name from the workspace ID.
- Writing that schema name into the workspace record.
- Creating the matching schema.
- Seeding standard objects.
- Validating object shapes against the resolved schema name.

For production queries, the important invariant is that object metadata points tables to their workspace schema, so generated SELECT, INSERT, UPDATE, DELETE, search, aggregation, cursor, snapshot, RLS-aware, and mutation statements are qualified for the correct workspace.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Repo as "Repository SQL Builder"
    participant Core as "`core` Schema"
    participant TargetSchema as "Workspace Schema"

    Caller->>Repo: Request operation on an object
    Repo->>Repo: Resolve object metadata
    Repo->>Core: Read workspace metadata and mapping
    Repo->>Repo: Build statement using resolved schema name
    Repo->>TargetSchema: Execute statement
    TargetSchema-->>Repo: Result set
    Repo-->>Caller: Rows
```

**Diagram sources**
- [sql.rs:257-410](file://rust/crates/server/src/query/repository/sql.rs#L257-L410)
- [sql.rs:1669-1690](file://rust/crates/server/src/query/repository/sql.rs#L1669-L1690)

**Section sources**
- [sql.rs:257-410](file://rust/crates/server/src/query/repository/sql.rs#L257-L410)

### Workspace Migration Strategy
Workspace schema evolution is metadata-driven. At a high level:

- Desired metadata is represented as universal flat maps.
- Changes are diffed against current metadata.
- Universal actions are built and aggregated into an ordered migration plan.
- The runner executes metadata mutations for the core schema and DDL mutations for the workspace schema.
- Cached metadata is invalidated after commit.
- Long-running operations are persisted as deferred workspace operations for queue processing.

```mermaid
flowchart TD
    Desired["Desired Metadata"] --> Diff["Diff Against Current Metadata"]
    Diff --> Actions["Build Universal Actions"]
    Actions --> Aggregate["Aggregate and Order Actions"]
    Aggregate --> Run["Run Migration"]
    Run --> CoreChanges["Apply Core Metadata Changes"]
    Run --> WorkspaceChanges["Apply Workspace DDL Changes"]
    WorkspaceChanges --> Invalidate["Invalidate Cache"]
    Invalidate --> Defer["Persist Deferred Operations"]
```

**Diagram sources**
- [workspace-migrations.md:1-30](file://rust/research/workspace-migrations.md#L1-L30)

Key design characteristics:

- The migration object is ephemeral; only deferred operations are persisted.
- Recovery after failure is rollback plus best-effort metadata rollback, not replay.
- Action ordering prevents broken foreign key or cascading constraints.
- Search-vector updates are deprioritized so they run after other column changes.
- Relation fields are paired so owner and related sides are migrated consistently.

**Section sources**
- [workspace-migrations.md:1-30](file://rust/research/workspace-migrations.md#L1-L30)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)

### Table Partitioning
The current baseline files and referenced source lines do not show partitioning clauses on the primary workspace tables. Instead, the implementation appears to rely on:

- Per-workspace schema isolation.
- Indexes defined by workspace metadata builders.
- Standard objects like timeline or event data living in normal heap tables within the workspace schema.

If scaling later requires range-based partitioning, the safe place to add it would be around large append-only tables such as timeline activities, log entries, workflow runs, or audit-related entities—where temporal keys are stable, well-indexed, and suitable for partition pruning. This is currently architectural guidance rather than an existing implementation detail.

**Section sources**
- [workspace-schema-2.61.0.sql:1280-2450](file://rust/baseline/workspace-schema-2.61.0.sql#L1280-L2450)

### Cross-Schema Foreign Keys
Cross-schema foreign keys in PostgreSQL require explicit privileges across schemas and can complicate multi-tenant isolation. In Nudge's model:

- Most tenant data references are intentionally intra-workspace; both sides of the relation belong to the same workspace schema.
- Shared metadata resides in `core`, while tenant records reference that metadata indirectly through workspace membership and role assignments.
- Direct cross-schema foreign keys between `core` and workspace schemas are not visible in the examined baseline fragments.

Where shared references exist, the recommended approach remains:

- Keep IDs opaque and consistent.
- Keep tenant-side records scoped to their own schema.
- Use application-layer authorization in `core` for ownership and access decisions.
- Avoid adding implicit database-level referential integrity between schemas unless the access boundary is strictly bounded.

**Section sources**
- [core-2.61.0.sql:2236-2367](file://rust/baseline/core-2.61.0.sql#L2236-L2367)
- [workspace-schema-2.61.0.sql:1280-2450](file://rust/baseline/workspace-schema-2.61.0.sql#L1280-L2450)

### Security Implications
Schema-level isolation provides strong technical isolation by default, but several operational controls should be considered:

1. **Default isolation:**
   - Normal record queries target the current workspace's schema and cannot reach sibling workspaces accidentally.
2. **DDL control:**
   - Configuration exposes a flag for workspace schema DDL restrictions; use it to prevent unexpected metadata-altering operations in production environments.
3. **Access control:**
   - Workspaces alone are not enough if a caller is granted privileged roles; row-level security and permission predicates must also scope visibility.
4. **Privilege boundaries:**
   - Database roles owning shared schemas must be managed carefully.
   - Tenants should not normally receive privileges on `core` or other workspace schemas.
5. **Backup and restore:**
   - Backups must account for both `core` and all workspace schemas.
   - Workspace schema names are derived from UUIDs, so restores can be validated programmatically without human guesswork.
6. **Leak surfaces:**
   - Avoid ad-hoc `core` joins outside authorized administrative contexts.
   - Audit background jobs that may need cross-workspace analysis; route them through controlled services rather than raw tenant connections.

**Section sources**
- [config.rs:48-78](file://rust/crates/core/src/config.rs#L48-L78)
- [workspace_lifecycle.rs:1015-1217](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1015-L1217)
- [core-2.61.0.sql:32-44](file://rust/baseline/core-2.61.0.sql#L32-L44)

### Performance Considerations
Schema-per-workspace tenancy trades simplicity and isolation for Postgres catalog growth. Recommended considerations include:

- **Catalog size:** Every workspace adds schema metadata plus many tables, indexes, types, and functions as the workspace matures. Monitor `pg_namespace` and object counts.
- **Index selection:** Because most queries are intra-workspace, index choices become critical even though workload is split across schemas.
- **Connection pooling:** Large deployments benefit from connection pool sizing configured through environment variables such as `PG_POOL_MAX_CONNECTIONS`.
- **Metadata caching:** Workspace metadata is cached and invalidated after migration runs; avoid frequent hot-path DDL or metadata churn.
- **Search performance:** Full-text search is tsvector-based; schema-level isolation avoids sharing tokenized columns, allowing independent indexing per workspace.
- **Autovacuum and maintenance:** Schedule vacuum and index maintenance across many workspace schemas, prioritizing write-heavy tenants.

[No sources needed since this section provides general guidance]

## Dependency Analysis

```mermaid
graph TD
    IDs["ids::workspace_schema_name"]
    Config["Config<br/>workspace_schema_ddl_locked"]
    Lifecycle["Workspace Lifecycle"]
    RepoSQL["Repository SQL Builder"]
    Runner["Workspace Migration Runner"]
    CoreBaseline["`core` Baseline Dump"]
    WorkspaceBaseline["Workspace Schema Baseline Dump"]
    PublicBaseline["`public` Baseline Dump"]

    IDs --> Lifecycle
    IDs --> RepoSQL
    Config --> RepoSQL
    Config --> Runner
    Lifecycle --> CoreBaseline
    Lifecycle --> WorkspaceBaseline
    RepoSQL --> WorkspaceBaseline
    Runner --> WorkspaceBaseline
    PublicBaseline -. Public helpers .-> CoreBaseline
```

**Diagram sources**
- [ids.rs:5-36](file://rust/crates/core/src/ids.rs#L5-L36)
- [config.rs:48-78](file://rust/crates/core/src/config.rs#L48-L78)
- [workspace_lifecycle.rs:915-1217](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1217)
- [sql.rs:257-410](file://rust/crates/server/src/query/repository/sql.rs#L257-L410)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [core-2.61.0.sql:32-44](file://rust/baseline/core-2.61.0.sql#L32-L44)
- [workspace-schema-2.61.0.sql:18-60](file://rust/baseline/workspace-schema-2.61.0.sql#L18-L60)
- [public-2.61.0.sql:18-23](file://rust/baseline/public-2.61.0.sql#L18-L23)

**Section sources**
- [ids.rs:5-36](file://rust/crates/core/src/ids.rs#L5-L36)
- [config.rs:12-78](file://rust/crates/core/src/config.rs#L12-L78)
- [workspace_lifecycle.rs:915-1217](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1217)
- [sql.rs:257-410](file://rust/crates/server/src/query/repository/sql.rs#L257-L410)
- [workspace-migrations.md:1-30](file://rust/research/workspace-migrations.md#L1-L30)

## Performance Considerations
Beyond the earlier general discussion, schema isolation introduces specific scale vectors:

1. **Schema count increases linearly with active workspaces.**
2. **Indexes multiply per workspace per indexed column combination.**
3. **Permissions and role-target relationships live in `core`, so permission checks remain centralized while data access happens behind schema scoping.**
4. **Migration overhead grows with metadata surface area, especially when objects gain fields, indexes, views, and search vectors.**

Operational recommendations:

- Limit schema DDL in production when possible using `workspace_schema_ddl_locked`.
- Batch metadata changes instead of emitting one DDL statement per change.
- Monitor workspace sizes separately because each schema can grow independently.
- Prefer indexes over filtering in generated SQL; schema isolation prevents accidental broad scans of unrelated workspaces.
- Plan backup rotation for many schemas, potentially grouping by workspace age or tier.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Workspace Schema Name Mismatches
Symptoms:

- Queries fail with invalid schema or table names.
- Tests seed one schema name but code reads another.
- Migration fails to find tables after activation.

Checks:

- Verify the workspace UUID is correct.
- Ensure the schema name uses `workspace_schema_name` instead of an ad-hoc format.
- Confirm the workspace schema exists before querying tenant tables.
- Check that the workspace record stores the expected `databaseSchema` value.

**Section sources**
- [ids.rs:5-25](file://rust/crates/core/src/ids.rs#L5-L25)
- [workspace_lifecycle.rs:1086-1112](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1086-L1112)
- [sql.rs:1669-1690](file://rust/crates/server/src/query/repository/sql.rs#L1669-L1690)

### Workspace Already Being Created
Symptoms:

- Activation fails because the workspace is already in progress.
- Parallel activation attempts produce a conflict.

Cause:

- The activation flow locks the workspace by updating its activation status and timestamp.
- Concurrent activations compare the stored updated time against a stale threshold.

Resolution:

- Retry activation after backing off.
- Investigate stalled workspaces whose timestamp exceeds the stale lock window.
- Do not bypass the activation lock manually.

**Section sources**
- [workspace_lifecycle.rs:1037-1085](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1037-L1085)

### Subdomain Collisions
Symptoms:

- Provided subdomain is unavailable.
- Generated subdomain keeps changing during setup tests.

Behavior:

- Explicit subdomains are normalized and checked for validity.
- Availability is checked against `core.workspace`.
- Candidates include the base name, numbered suffixes, and random fallbacks.

Resolution:

- Use unique display names or manual subdomains.
- Avoid repeated test fixtures that reuse UUID-derived names.
- Inspect collision lists during troubleshooting.

**Section sources**
- [workspace_lifecycle.rs:860-913](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L860-L913)
- [workspace_lifecycle.rs:915-1011](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1011)

### Migration Failures
Symptoms:

- DDL fails mid-seed.
- Workspace appears activated but missing tables.
- Permission or access group cache is inconsistent.

Behavior:

- Built migrations are ephemeral; only deferred operations are persisted.
- Failed runs roll back and attempt best-effort metadata rollback.
- Successful runs invalidate workspace maps and rebuild access groups afterward.

Resolution:

- Inspect logs around workspace activation or metadata update.
- Avoid retrying the same transformation without clearing intermediate state if the failure partially applied DDL.
- Use deferred operations for long-running schema changes.

**Section sources**
- [workspace-migrations.md:1-30](file://rust/research/workspace-migrations.md#L1-L30)
- [workspace_lifecycle.rs:1203-1217](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1203-L1217)

### Schema DDL Restrictions
Symptoms:

- DDL operations should not run in production.
- Workspace schema mutation paths are unexpectedly writable.

Control:

- Use the `workspace_schema_ddl_locked` configuration setting to constrain workspace schema DDL.

**Section sources**
- [config.rs:58-62](file://rust/crates/core/src/config.rs#L58-L62)

## Conclusion
Nudge's multi-tenancy relies on clear separation of concerns:

- `core` owns system metadata and platform boundaries.
- Each workspace owns one PostgreSQL schema containing user data.
- Workspace schema names are deterministic, database-safe, and reversible through the public UUID.
- Lifecycle operations create, protect, activate, and eventually drop tenant schemas.
- Query routing depends on workspace metadata resolution rather than ambiguous `search_path` tricks.
- Workspace migration evolves schemas deterministically, preserving isolation while keeping the metadata engine source of truth.

For large-scale deployments, focus on catalog growth, connection pools, metadata caching, strict DDL policies, and careful permission boundaries. Cross-workspace data should never be exposed through ordinary record queries; any intentional cross-workspace reporting must go through controlled administrative paths.

[No sources needed since this section summarizes without analyzing specific files]

## Appendices

### A. Directory of Evidence Files

| File | Role |
|---|---|
| `rust/crates/core/src/ids.rs` | Workspace schema name algorithm |
| `rust/crates/core/src/config.rs` | Configuration including workspace schema DDL lock flag |
| `rust/crates/server/src/auth/workspace_lifecycle.rs` | Workspace creation, activation, seeding, and error handling |
| `rust/crates/server/src/query/repository/sql.rs` | Repository-level schema and identifier handling, including test scaffolding |
| `rust/crates/server/src/workspace_migrations/runner.rs` | Workspace migration orchestration |
| `rust/research/workspace-migrations.md` | Research documentation about action modeling and migration pipeline |
| `rust/baseline/core-2.61.0.sql` | Baseline shared core schema dump |
| `rust/baseline/workspace-schema-2.61.0.sql` | Baseline per-workspace schema dump |
| `rust/baseline/public-2.61.0.sql` | Baseline public schema and helper function |

**Section sources**
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)
- [config.rs:1-78](file://rust/crates/core/src/config.rs#L1-L78)
- [workspace_lifecycle.rs:1-1217](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1-L1217)
- [sql.rs:257-1760](file://rust/crates/server/src/query/repository/sql.rs#L257-L1760)
- [workspace-migrations.md:1-30](file://rust/research/workspace-migrations.md#L1-L30)
- [core-2.61.0.sql:32-2600](file://rust/baseline/core-2.61.0.sql#L32-L2600)
- [workspace-schema-2.61.0.sql:18-2450](file://rust/baseline/workspace-schema-2.61.0.sql#L18-L2450)
- [public-2.61.0.sql:18-46](file://rust/baseline/public-2.61.0.sql#L18-L46)

### B. Conceptual Cross-Workspace Query Patterns
Conceptually, cross-workspace analysis in Nudge should be treated as administrative or platform functionality, not ordinary tenant behavior.

Safe examples:

- Platform analytics aggregating workspace counts or feature adoption from `core`.
- Compliance audits summarizing license or usage exposure tracked in `core`.
- Operational job scanning workspace metadata to schedule cleanup or health checks.

Unsafe or discouraged examples:

- Ad-hoc joins between `core` and arbitrary workspace schemas without authorization.
- Dynamic SQL executed under a tenant connection that switches schemas without validation.
- Export routines exposing all workspace rows unless scoped by operator permissions.

These patterns are conceptual and not tied to a single implementation path shown in the analyzed files.

```mermaid
flowchart TD
    AdminJob["Platform Administrative Job"]
    ReadOnly["Read-Only Platform View"]
    CoreData["Core System Metadata"]
    WorkspaceA["Workspace A Schema"]
    WorkspaceB["Workspace B Schema"]

    AdminJob --> ReadOnly
    ReadOnly --> CoreData
    ReadOnly --> WorkspaceA
    ReadOnly --> WorkspaceB
```

[No sources needed since this diagram shows conceptual workflow, not actual code structure]