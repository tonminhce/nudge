# Multi-Tenant Isolation

<cite>
**Referenced Files in This Document**
- [ids.rs](file://rust/crates/core/src/ids.rs)
- [state.rs](file://rust/crates/server/src/state.rs)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [core_bootstrap.sql](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql)
- [core_baseline.sql](file://rust/crates/server/migrations/core/20260101000100_core_baseline.sql)
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [search.rs](file://rust/crates/server/src/query/runner/search.rs)
- [mutation.rs](file://rust/crates/server/src/query/runner/mutation.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [nested.rs](file://rust/crates/server/src/query/runner/nested.rs)
- [sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
- [permissions/kernel.rs](file://rust/crates/server/src/permissions/kernel.rs)
- [permissions/access_group.rs](file://rust/crates/server/src/permissions/access_group.rs)
- [README.md](file://README.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Security Considerations](#security-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction

Nudge is a self-hosted CRM designed for multi-workspace operation. As described in its README, the project exposes a single server process backed by PostgreSQL and serves GraphQL, REST, and workspace-facing UI assets from one binary. Under the hood, each workspace owns a dedicated PostgreSQL schema that isolates application metadata and row data, while shared infrastructure—such as global workspaces, roles, applications, standard objects, configuration, and event sources—resides in a `core` schema.

The tenant isolation mechanism has several important properties:

- **Schema-per-workspace isolation**: Each workspace's dynamic object model and record data live in a schema named `workspace_<base36_uuid>`.
- **Deterministic naming**: The schema suffix is a base36 encoding of the workspace UUID, produced from the UUID without separators and interpreted as a 128-bit value.
- **Lifecycle control**: Workspace creation initializes the `core.workspace` row, but actual schema provisioning and seed role setup happen during activation.
- **Predictable routing**: Query builders and repository code explicitly use the base36-derived schema name instead of relying on connection-wide defaults.
- **Multi-pool posture**: The current implementation keeps a single connection pool routed to the core database; per-workspace pools are an explicit area to consider rather than an already implemented detail.

This document traces how these pieces connect in the Rust server crate and accompanying baseline SQL definitions.

## Project Structure

The multi-tenant behavior touches three primary layers:

| Layer | Responsibility | Key Files |
|---|---|---|
| ID generation | Converts workspace UUIDs into deterministic `workspace_<base36>` schema names | [`rust/crates/core/src/ids.rs`](file://rust/crates/core/src/ids.rs) |
| Runtime routing | Uses workspace IDs to build queries against the correct schema | Repository, runner, and entrypoint files under `rust/crates/server/src/query/` |
| Lifecycle management | Creates schemas, manages workspace activation state, and seeds initial roles | [`rust/crates/server/src/auth/workspace_lifecycle.rs`](file://rust/crates/server/src/auth/workspace_lifecycle.rs) |
| Core storage | Defines the central workspace table, activation status, and `databaseSchema` field | [`rust/baseline/core-2.61.0.sql`](file://rust/baseline/core-2.61.0.sql), [`rust/crates/server/migrations/core/20260101000100_core_baseline.sql`](file://rust/crates/server/migrations/core/20260101000100_core_baseline.sql) |
| Schema baseline | Shows representative schema-scoped types and tables for workspaces | [`rust/baseline/workspace-schema-2.61.0.sql`](file://rust/baseline/workspace-schema-2.61.0.sql) |
| Connection setup | Initializes PostgreSQL and Redis pools and sets the default `search_path` | [`rust/crates/server/src/state.rs`](file://rust/crates/server/src/state.rs) |
| Infrastructure bootstrap | Establishes initial `public`, `core`, extensions, and helper functions | [`rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql`](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql) |

```mermaid
graph TB
    CoreIds["nudge_core::ids<br/>UUID-to-base36 schema names"]
    Lifecycle["Workspace lifecycle API<br/>schema and role activation"]
    Repository["Query repositories<br/>schema-aware table shapes"]
    Runners["Query runners<br/>GraphQL/REST search and mutations"]
    State["PostgreSQL pool setup<br/>search_path defaults"]
    CoreSchema["core schema<br/>workspace table and infrastructure"]
    WorkspaceSchema["workspace_<base36>_ schema<br/>tenant-specific metadata and rows"]

    CoreIds --> Repository
    CoreIds --> Runners
    CoreIds --> Lifecycle
    State --> Repository
    State --> Runners
    Lifecycle --> CoreSchema
    Lifecycle --> WorkspaceSchema
    Repository --> WorkspaceSchema
    Runners --> WorkspaceSchema
    Repository --> CoreSchema
    Runners --> CoreSchema
```

**Diagram sources**
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)
- [state.rs:1-70](file://rust/crates/server/src/state.rs#L1-L70)
- [workspace_lifecycle.rs:1015-1245](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1015-L1245)
- [table_shape.rs:180-240](file://rust/crates/server/src/query/repository/table_shape.rs#L180-L240)
- [core-2.61.0.sql:2616-2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)
- [workspace-schema-2.61.0.sql:22-32](file://rust/baseline/workspace-schema-2.61.0.sql#L22-L32)

**Section sources**
- [README.md:1-100](file://README.md#L1-L100)
- [core_bootstrap.sql:1-20](file://rust/crates/server/migrations/core/20260101000000_core_bootstrap.sql#L1-L20)
- [state.rs:1-70](file://rust/crates/server/src/state.rs#L1-L70)

## Core Components

### Base36 UUID Naming

The system avoids using raw UUID strings as schema names because they contain hyphens. Instead, it converts a workspace UUID into a base36 string and prefixes it with `workspace_`.

The algorithm works as follows:

1. Convert the workspace UUID to its standard dash-free hexadecimal representation.
2. Interpret the 32 hex digits as a 128-bit unsigned integer.
3. Repeatedly divide by 36, emitting the least-significant digit among `0–9a–z`.
4. Reverse the emitted digits so the first conversion step becomes the most significant position.
5. Prepend `workspace_`.

This produces a lowercase ASCII identifier that is unique per UUID, case-sensitive in PostgreSQL, and predictable from the workspace's UUID.

```mermaid
flowchart TD
    Start(["UUID input"]) --> Hex["Format UUID without separators"]
    Hex --> BigInt["Parse as u128 base16"]
    BigInt --> CheckZero{"Value is zero?"}
    CheckZero -->|Yes| One["Return '0'"]
    CheckZero -->|No| Loop["Repeatedly divide by 36"]
    Loop --> Emit["Emit base36 digit"]
    Emit --> More{"More quotient?"}
    More -->|Yes| Loop
    More -->|No| Reverse["Reverse digits"]
    Reverse --> Prefix["Prepend 'workspace_'"]
    One --> Prefix
    Prefix --> End(["Base36 schema suffix"])
```

**Diagram sources**
- [ids.rs:3-27](file://rust/crates/core/src/ids.rs#L3-L27)

Important consequences:

- The function always returns lowercase base36 output.
- `uuid_to_base36(0)` yields `"0"`, not an empty suffix.
- `workspace_schema_name` consistently applies the `workspace_` prefix.
- Existing tests verify the JavaScript-compatible base36 mapping for small inputs such as `42`, `0`, `35`, and `36`.

**Section sources**
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)

### Core Schema and Workspaces Table

The `core` schema holds cross-workplace infrastructure:

- Applications
- Roles and role targets
- Global users
- Global workspaces
- Standard object metadata and related structures
- Event-related tables and background job state

The `core.workspace` table records every workspace instance and includes:

| Field | Purpose |
|---|---|
| `id` | Workspace UUID |
| `displayName` | Human-readable name |
| `subdomain` | Routing key used elsewhere in authentication services |
| `activationStatus` | Lifecycle state such as inactive, pending, ongoing, created, or active |
| `databaseSchema` | Name of the workspace's dedicated PostgreSQL schema after activation |
| `workspaceCustomApplicationId` | Identifier for the workspace-scoped custom application |

A database-level constraint enforces that any workspace past the early creation phases must have both a default role and a non-null, non-empty `databaseSchema`. This prevents workspaces from being considered operational without a backing schema reference.

```mermaid
erDiagram
  WORKSPACE {
    uuid id PK
    text display_name
    text subdomain
    enum activation_status
    text database_schema
    uuid workspace_custom_application_id FK
    timestamptz deleted_at
    timestamptz created_at
    timestamptz updated_at
  }

  ROLE {
    uuid id PK
    text label
    text universal_identifier
    uuid application_id
    uuid workspace_id
  }

  USER_WORKSPACE {
    uuid user_workspace_id PK
    uuid user_id
    uuid workspace_id
  }

  APPLICATION {
    uuid id PK
    uuid workspace_custom_application_id UK
  }

  WORKSPACE ||--o{ ROLE : "has default and assigned roles"
  WORKSPACE ||--o{ USER_WORKSPACE : "members belong to"
  ROLE ||--o{ WORKSPACE : "scoped to"
```

**Diagram sources**
- [core-2.61.0.sql:2616-2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)

**Section sources**
- [core-2.61.0.sql:2616-2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)
- [core_baseline.sql:1-L200](file://rust/crates/server/migrations/core/20260101000100_core_baseline.sql#L1-L200)

### Workspace Schema Baseline

The baseline workspace schema demonstrates the per-workspace ownership model. A sample workspace schema in the baseline dump is `workspace_6n57znb4w89f8r7xudebmf0`. That same pattern—`workspace_` followed by a base36-encoded UUID suffix—applies to runtime-created schemas.

The baseline shows:

- A workspace-scoped schema definition.
- Per-workspace enum and type definitions.
- Tenant-scoped tables such as access groups, agent chat threads, attachments, blocks, and more.
- Explicit references between entity types through column metadata identifiers.

These baselines describe what tenant data and metadata look like once provisioning completes. They are not generated directly from every request; instead, they inform migration tools and tests about the expected structure for workspace schemas.

**Section sources**
- [workspace-schema-2.61.0.sql:22-32](file://rust/baseline/workspace-schema-2.61.0.sql#L22-L32)
- [workspace-schema-2.61.0.sql:1286-1354](file://rust/baseline/workspace-schema-2.61.0.sql#L1286-L1354)

## Architecture Overview

At runtime, Nudge routes database interactions through explicit schema qualification derived from the active workspace.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Router as "Auth/Lifecycle Routes"
    participant Lifecycle as "activate_workspace"
    participant Pool as "Core PgPool"
    participant CoreDb as "core schema"
    participant TenantDb as "workspace_<base36>_ schema"

    Client->>Router: POST /auth/workspace/activate
    Router->>Lifecycle: Authenticate user and workspace
    Lifecycle->>Pool: Acquire transaction
    Lifecycle->>Pool: SELECT workspace metadata
    Lifecycle->>TenantDb: CREATE SCHEMA IF NOT EXISTS
    Lifecycle->>CoreDb: INSERT roles and application mappings
    Lifecycle->>CoreDb: SET defaultRoleId, databaseSchema, CREATED
    Lifecycle-->>Client: Return activated workspace
```

**Diagram sources**
- [workspace_lifecycle.rs:1015-1245](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1015-L1245)
- [core-2.61.0.sql:2616-2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)

Key architectural decisions visible here:

- Activation occurs within a single transaction over the core pool.
- Schema creation uses `CREATE SCHEMA IF NOT EXISTS`, which makes repeated activation idempotent at that boundary.
- The workspace table’s `activationStatus` prevents concurrent activations until the lock is released.
- Role insertion and assignment happen alongside schema provisioning.
- After success, standard-object seeding and metadata cache invalidation are triggered outside the transaction.

```mermaid
graph LR
    Request["Authenticated request"]
    TenantId["Resolve workspaceId"]
    Base36["Base36 UUID encoding"]
    TableName["Table shape with schema + table name"]
    Sql["Generated SQL"]
    Pool["PgPool connection"]
    WorkspaceSchema["tenant schema tables"]

    Request --> TenantId
    TenantId --> Base36
    Base36 --> TableName
    TableName --> Sql
    Sql --> Pool
    Pool --> WorkspaceSchema
```

**Diagram sources**
- [table_shape.rs:180-240](file://rust/crates/server/src/query/repository/table_shape.rs#L180-L240)
- [search.rs:898-898](file://rust/crates/server/src/query/runner/search.rs#L898-L898)

**Section sources**
- [workspace_lifecycle.rs:915-1245](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1245)

## Detailed Component Analysis

### Schema Naming and Deterministic Routing

Every place that needs to address workspace data calls the central `workspace_schema_name` function rather than composing names ad hoc. Examples include query runners and repository helpers:

- Search handling computes the schema name from the workspace ID before proceeding with tenant-specific queries.
- Mutation handling reads workspace membership and builds schema-qualified table shapes.
- Find-many runners load workspace metadata including the stored schema name and use base36-derived names where appropriate.
- Nested query handling constructs schema names tied to nested workspace scope resolution.
- Repository SQL utilities construct workspace-scoped table shapes using the same canonical function.

This centralized design ensures that a workspace's schema name is consistent across all query paths.

```mermaid
flowchart TD
    WorkspaceId["Workspace UUID"]
    Canonical["workspace_schema_name()"]
    Candidates["Routes that need the schema name"]
    SearchRunner["search.rs"]
    MutationRunner["mutation.rs"]
    FindManyRunner["find_many.rs"]
    NestedRunner["nested.rs"]
    RepoSql["repository/sql.rs"]

    WorkspaceId --> Canonical
    Canonical --> SearchRunner
    Canonical --> MutationRunner
    Canonical --> FindManyRunner
    Canonical --> NestedRunner
    Canonical --> RepoSql
```

**Diagram sources**
- [ids.rs:8-14](file://rust/crates/core/src/ids.rs#L8-L14)
- [search.rs:898-898](file://rust/crates/server/src/query/runner/search.rs#L898-L898)
- [mutation.rs:671-671](file://rust/crates/server/src/query/runner/mutation.rs#L671-L671)
- [find_many.rs:887-895](file://rust/crates/server/src/query/runner/find_many.rs#L887-L895)
- [nested.rs:321-321](file://rust/crates/server/src/query/runner/nested.rs#L321-L321)
- [sql.rs:1669-1678](file://rust/crates/server/src/query/repository/sql.rs#L1669-L1678)

**Section sources**
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)
- [search.rs:890-905](file://rust/crates/server/src/query/runner/search.rs#L890-L905)
- [mutation.rs:660-680](file://rust/crates/server/src/query/runner/mutation.rs#L660-L680)
- [find_many.rs:850-900](file://rust/crates/server/src/query/runner/find_many.rs#L850-L900)
- [nested.rs:310-330](file://rust/crates/server/src/query/runner/nested.rs#L310-L330)
- [sql.rs:1660-1690](file://rust/crates/server/src/query/repository/sql.rs#L1660-L1690)

### Workspace Schema Lifecycle

#### Creation vs. Activation

Creating a workspace prepares the logical entity, while activating it provisions the database-side boundaries. The activation handler performs several coordinated steps:

1. Validate the requesting user and target workspace.
2. Mark the workspace as undergoing creation if the previous state allows it.
3. Ensure the user is actually a member of the target workspace.
4. Create the schema using the canonical base36-derived name.
5. Insert admin, member, and custom-application roles into `core.role`.
6. Map the active user to the admin role via `roleTarget`.
7. Store `defaultRoleId` and `databaseSchema`, then mark the workspace as created.
8. Seed standard objects and invalidate relevant caches.

```mermaid
flowchart TD
    Start(["Activate request"]) --> ReadWorkspace["Read core.workspace"]
    ReadWorkspace --> AlreadyCreated{"Already CREATED or ACTIVE?"}
    AlreadyCreated -->|Yes| SeedOnly["Seed standard objects if needed"]
    AlreadyCreated -->|No| LockState["Lock activationStatus to ONGOING_CREATION"]
    LockState --> VerifyMember["Verify user belongs to workspace"]
    VerifyMember --> CreateSchema["CREATE SCHEMA IF NOT EXISTS"]
    CreateSchema --> InsertRoles["Insert roles in core.schema"]
    InsertRoles --> MapAdmin["Assign current user as admin role target"]
    MapAdmin --> UpdateWorkspace["Set defaultRoleId, databaseSchema, CREATED"]
    UpdateWorkspace --> SeedStandardObjects["Seed workspace standard objects"]
    SeedStandardObjects --> InvalidateCache["Invalidate metadata and permissions caches"]
    SeedOnly --> AlreadyCreated
    InvalidateCache --> Done([Success])
```

**Diagram sources**
- [workspace_lifecycle.rs:1015-1245](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1015-L1245)

Important details:

- The activation path uses `CREATE SCHEMA IF NOT EXISTS`, protecting against partial re-execution in this specific hook.
- The initial update stores `activationStatus = 'CREATED'` and writes `databaseSchema` to `core.workspace`.
- There is also an alternate activation path that inserts both `defaultRoleId` and `databaseSchema` directly, indicating multiple internal activation workflows exist.
- Cache invalidation occurs after the successful write and seeding operations.

**Section sources**
- [workspace_lifecycle.rs:1015-1245](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1015-L1245)

#### Schema Deletion

In the analyzed code, the explicit schema creation and activation flow is present, but a direct “on workspace removal → DROP SCHEMA” path is not evident in the excerpts examined. Instead:

- Workspaces are soft-deleted through `deletedAt`.
- The workspace can be set to states such as inactive, suspended, or deleted.
- Schema cleanup may require separate administrative operations, migrations, or other deletion flows not included in the analyzed sections.
- Tests and validation code frequently check that schema names match the `workspace_` prefix, reinforcing that canonical naming is critical even when manual cleanup is involved.

Given the absence of a visible unconditional cascade drop policy, production deployments should treat schema deletion as a sensitive administrative operation rather than relying solely on automatic orphaned-schema removal.

**Section sources**
- [core-2.61.0.sql:725-732](file://rust/baseline/core-2.61.0.sql#L725-L732)
- [core-2.61.0.sql:2616-2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)
- [standard_objects.rs:2327-2327](file://rust/crates/server/src/standard_objects.rs#L2327-L2327)

### Row-Level Security and Tenant Boundaries

In the examined baseline SQL dumps, RLS is disabled for the dump contexts (`SET row_security = off`). In the workspace baseline, tenant data lives in a dedicated schema. In the core baseline, the `workspace` table stores the workspace schema identity and constraints protect the combination of activation status, default role, and schema presence.

Row-level security enforcement appears to integrate primarily through permission machinery rather than simple session-scoped RLS policies. For example:

- Permission kernel logic binds workspace attributes including `databaseSchema`.
- Access-group processing dynamically generates executable statements against the workspace schema.
- Access group triggers reconstruct values and increment generation counters when permissions change.

This suggests that tenant scoping is enforced through:

1. **Database schema ownership**, separating workspace metadata and row data.
2. **Permission models and role assignments**, scoped per workspace.
3. **Runtime lookup of `databaseSchema`**, ensuring DML and visibility checks target the correct tenant.

```mermaid
graph TB
    Identity["Session identity"]
    WorkspaceContext["Resolved workspaceId"]
    DatabaseSchema["workspace.databaseSchema"]
    PermissionModel["Role, access group, RLS predicate"]
    TargetSchema["workspace_<base36>_ schema"]
    Tables["Tenant tables and rows"]

    Identity --> WorkspaceContext
    WorkspaceContext --> DatabaseSchema
    DatabaseSchema --> PermissionModel
    PermissionModel --> TargetSchema
    TargetSchema --> Tables
```

**Diagram sources**
- [permissions/kernel.rs:1826-1836](file://rust/crates/server/src/permissions/kernel.rs#L1826-L1836)
- [permissions/access_group.rs:754-763](file://rust/crates/server/src/permissions/access_group.rs#L754-L763)
- [core-2.61.0.sql:2616-2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)

**Section sources**
- [permissions/kernel.rs:1826-1836](file://rust/crates/server/src/permissions/kernel.rs#L1826-L1836)
- [permissions/access_group.rs:754-763](file://rust/crates/server/src/permissions/access_group.rs#L754-L763)
- [workspace-schema-2.61.0.sql:22-L32](file://rust/baseline/workspace-schema-2.61.0.sql#L22-L32)
- [core-2.61.0.sql:19-L19](file://rust/baseline/core-2.61.0.sql#L19-L19)

### Connection Pooling and Tenant Routing

#### Current Implementation

The current server initialization creates a single `PgPool`:

| Configuration aspect | Current behavior |
|---|---|
| Primary pool | One `PgPool` called `core_pool` |
| Maximum connections | Configured through `config.pg_pool_max_connections` |
| Acquire timeout | 10 seconds |
| Default search path | `core, public` |
| Tenant databases | Not isolated by pool |
| Tenant isolation method | Schema names inside SQL, plus permission-scoped execution |

```mermaid
classDiagram
    class AppState {
        +config
        +core_pool : PgPool
        +redis
        +signing_keys
        +jwt
        +metadata_cache
        +permission_cache
        +event_streams
    }

    class PgPoolOptions {
        +max_connections
        +acquire_timeout
        +after_connect
        +connect
    }

    class WorkspaceTables {
        "core workspace"
        "core roles"
        "core apps"
    }

    class WorkspaceSchemas {
        "workspace_* metadata"
        "workspace_* records"
    }

    AppState --> PgPoolOptions : "creates"
    AppState --> WorkspaceTables : "queries through core_pool"
    AppState --> WorkspaceSchemas : "targets via schema-qualified SQL"
```

**Diagram sources**
- [state.rs:15-L70](file://rust/crates/server/src/state.rs#L15-L70)
- [core-2.61.0.sql:2616-L2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)
- [workspace-schema-2.61.0.sql:22-L32](file://rust/baseline/workspace-schema-2.61.0.sql#L22-L32)

#### Routing Strategy

Because every connection begins with `search_path TO core, public`, unqualified object names resolve in `core`. All workspace-specific objects are accessed through explicit schema qualification computed from the workspace ID:

- Repository `TableShape` structures store `schema_name` as `workspace_<base36_uuid>` for workspace-scoped entities.
- Query runners compose qualified table references using those shapes.
- Lifecycle code queries and updates only `core.*` tables.

This means tenant isolation at query time is primarily achieved by building correctly qualified SQL, rather than by setting a different `search_path` per tenant connection.

```mermaid
flowchart TD
    Connect["Connection acquired from pool"]
    SetPath["SET search_path TO core, public"]
    Unqualified["Unqualified tables → core"]
    TenantName["Canonical workspace_<base36> name"]
    Qualified["Schema-qualified tenant tables"]

    Connect --> SetPath
    SetPath --> Unqualified
    SetPath --> TenantName
    TenantName --> Qualified
```

**Diagram sources**
- [state.rs:28-41](file://rust/crates/server/src/state.rs#L28-L41)
- [table_shape.rs:180-240](file://rust/crates/server/src/query/repository/table_shape.rs#L180-L240)

**Section sources**
- [state.rs:1-70](file://rust/crates/server/src/state.rs#L1-L70)
- [table_shape.rs:180-240](file://rust/crates/server/src/query/repository/table_shape.rs#L180-L240)

## Dependency Analysis

The multi-tenant system depends on stable coordination among several modules:

```mermaid
graph LR
    CoreIds["nudge_core::ids.rs"]
    Auth["workspace_lifecycle.rs"]
    RepoTableShape["repository/table_shape.rs"]
    RepoSql["repository/sql.rs"]
    RunnerSearch["query/runner/search.rs"]
    RunnerMutation["query/runner/mutation.rs"]
    RunnerFindMany["query/runner/find_many.rs"]
    RunnerNested["query/runner/nested.rs"]
    PermissionsKernel["permissions/kernel.rs"]
    PermissionsAccessGroup["permissions/access_group.rs"]
    CoreSchema["core-2.61.0.sql"]
    WorkspaceBaseline["workspace-schema-2.61.0.sql"]

    CoreIds --> Auth
    CoreIds --> RepoTableShape
    CoreIds --> RunnerSearch
    CoreIds --> RunnerMutation
    CoreIds --> RunnerFindMany
    CoreIds --> RunnerNested
    CoreIds --> PermissionsKernel
    CoreIds --> PermissionsAccessGroup
    RepoTableShape --> RepoSql
    Auth --> CoreSchema
    RepoSql --> CoreSchema
    RepoSql --> WorkspaceBaseline
    RunnerSearch --> WorkspaceBaseline
    RunnerMutation --> WorkspaceBaseline
    RunnerFindMany --> WorkspaceBaseline
    RunnerNested --> WorkspaceBaseline
    PermissionsKernel --> CoreSchema
    PermissionsAccessGroup --> WorkspaceBaseline
```

**Diagram sources**
- [ids.rs:1-L53](file://rust/crates/core/src/ids.rs#L1-L53)
- [workspace_lifecycle.rs:915-L1245](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1245)
- [table_shape.rs:180-L240](file://rust/crates/server/src/query/repository/table_shape.rs#L180-L240)
- [sql.rs:1660-L1690](file://rust/crates/server/src/query/repository/sql.rs#L1660-L1690)
- [search.rs:890-L905](file://rust/crates/server/src/query/runner/search.rs#L890-L905)
- [mutation.rs:660-L680](file://rust/crates/server/src/query/runner/mutation.rs#L660-L680)
- [find_many.rs:850-L900](file://rust/crates/server/src/query/runner/find_many.rs#L850-L900)
- [nested.rs:310-L330](file://rust/crates/server/src/query/runner/nested.rs#L310-L330)
- [permissions/kernel.rs:1826-L1836](file://rust/crates/server/src/permissions/kernel.rs#L1826-L1836)
- [permissions/access_group.rs:754-L763](file://rust/crates/server/src/permissions/access_group.rs#L754-L763)
- [core-2.61.0.sql:2616-L2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)
- [workspace-schema-2.61.0.sql:22-L32](file://rust/baseline/workspace-schema-2.61.0.sql#L22-L32)

**Section sources**
- [ids.rs:1-L53](file://rust/crates/core/src/ids.rs#L1-L53)
- [workspace_lifecycle.rs:915-L1245](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L1245)
- [table_shape.rs:180-L240](file://rust/crates/server/src/query/repository/table_shape.rs#L180-L240)

## Performance Considerations

Schema-based isolation has measurable performance implications compared to other multi-tenancy strategies:

| Aspect | Schema-based isolation (current) | Column-scoped multi-tenancy | Single-database isolation |
|---|---|---|---|
| Query plan reuse | Limited per tenant due to schema-qualified paths and per-workspace metadata | Good within the same schema | Best within the same database/connection |
| Plan cache locality | Reduced across tenants because each schema has distinct object identifiers | Higher | Highest |
| Migration complexity | High; tenant schemas grow independently | Lower; one migration across many tenants | Lowest |
| Backup and restore granularity | Per schema | Per table subset | Per database |
| Denial-of-service surface | Larger number of schema objects to maintain | Smaller | Largest per-object contention |
| Planning overhead | Increases with tenant count and per-schema DDL growth | Lower planning overhead per tenant | Shared plans can help low-cardinality tenant filters |
| Join cost across tenants | Explicit joins must reach across schemas and require privileges | Usually prevented or expensive through indexes/policies | Cheaper when combined through common columns |

Current observations:

- The server maintains a single pooled connection group to the core database.
- Each connection sets `search_path TO core, public`, so cross-workspace queries rely on explicit schema names rather than implicit search-path switches.
- Workspace metadata caching reduces repeated decoding and rebuilding of flat metadata maps per workspace.
- Permission caches further reduce repeated computation for visibility checks.

Recommended measurement focus:

- Per-workspace query latency under varying tenant counts.
- PostgreSQL query-plan cache hit ratios per schema.
- Metadata loading and cache miss behavior during cold starts.
- Cost of schema enumeration and validation when many workspaces exist.

[No sources needed since this section provides general guidance]

## Security Considerations

### SQL Injection Prevention

The strongest defense in Nudge's workspace routing is the use of prepared-bound parameters for values and canonical schema-name generation for identifiers:

- UUID-to-base36 transformation is numeric-safe and does not interpolate user input.
- All workspace-related queries that bind values use parameter binding.
- Schema names come from `workspace_schema_name(workspace_id)`, avoiding direct concatenation of untrusted strings.

Where dynamic SQL exists—for example, executing generated statements against tenant tables—the caller must still guarantee that the target schema or object identifiers are derived from trusted context and quoted safely.

**Section sources**
- [ids.rs:1-L27](file://rust/crates/core/src/ids.rs#L1-L27)
- [workspace_lifecycle.rs:1070-L1100](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1070-L1100)
- [permissions/access_group.rs:754-L763](file://rust/crates/server/src/permissions/access_group.rs#L754-L763)

### Schema Enumeration Attacks

Schema names are deterministic from workspace UUIDs. An attacker who obtains or guesses a valid workspace UUID can derive the corresponding schema name. This has two implications:

1. **Visibility risk**: If database credentials leak, the schema name offers no additional secrecy beyond the UUID itself.
2. **Enumeration mitigation**: The schema name alone does not prove access. Authentication and authorization must still validate that the requester owns the workspace.

Mitigations include:

- Restricting database user privileges to minimal required scopes.
- Avoiding exposing schema discovery APIs.
- Logging unexpected attempts to access unknown schemas.
- Enforcing workspace ownership before allowing schema or tenant-scoped operations.

**Section sources**
- [ids.rs:1-L27](file://rust/crates/core/src/ids.rs#L1-L27)
- [README.md:1-L100](file://README.md#L1-L100)

### Data Leakage Between Tenants

Isolation relies on three cooperating mechanisms:

| Mechanism | Boundary | Risk if broken |
|---|---|---|
| Schema separation | Physical grouping of tenant tables and types | Direct inter-tenant reads possible if privileges are too broad |
| Schema-qualified SQL | Every workspace query references `workspace_<base36>_.*` | Misgenerated SQL could read or mutate another tenant's objects |
| Permission and access-group checks | Logical authorization bound to workspace identity | Policy bugs could expose records across users in the same workspace |

The current code leans heavily on explicit schema names and permission-scoped execution rather than relying solely on RLS policies defined in the analyzed baseline SQL files. This means code correctness around tenant resolution is essential: any path that falls back to unqualified table names or incorrectly resolves the workspace context could cross tenant boundaries.

```mermaid
flowchart TD
    Request["Request"]
    Identity["Identity verification"]
    WorkspaceCheck["Workspace ownership or privilege check"]
    TenantQuery["Tenant-qualified SQL"]
    Result["Result filtered by permissions"]

    Request --> Identity
    Identity --> WorkspaceCheck
    WorkspaceCheck --> TenantQuery
    TenantQuery --> Result
    Result --> Response["Response"]
```

**Diagram sources**
- [permissions/kernel.rs:1826-L1836](file://rust/crates/server/src/permissions/kernel.rs#L1826-L1836)
- [permissions/access_group.rs:754-L763](file://rust/crates/server/src/permissions/access_group.rs#L754-L763)

**Section sources**
- [permissions/kernel.rs:1826-L1836](file://rust/crates/server/src/permissions/kernel.rs#L1826-L1836)
- [permissions/access_group.rs:754-L763](file://rust/crates/server/src/permissions/access_group.rs#L754-L763)

## Troubleshooting Guide

| Symptom | Likely cause | Investigation and remedy |
|---|---|---|
| Workspace activates repeatedly or fails with “already being created” | Activation lock is held or another request owns `PENDING_CREATION`/`ONGOING_CREATION` state | Inspect `core.workspace.activationStatus` and `updatedAt`; clear stale locks carefully |
| Queries cannot find tenant tables | `databaseSchema` is missing, wrong, or refers to a nonexistent schema | Confirm activation succeeded and the canonical base36 schema name matches the existing schema |
| Queries accidentally target `core` tables instead of tenant tables | Missing or incorrect schema qualification | Trace the call path through table shape and runner construction |
| Workspaces report a missing schema despite activation | Schema creation was rolled back or failed after initial row updates | Check PostgreSQL logs; inspect whether the schema exists and permissions allow access |
| Permission changes do not affect tenant data | Generation counter or permissions cache did not refresh | Review access group rebuild and metadata invalidation after DDL changes |
| Cross-schema joins fail | Permissions or privilege model lacks required access | Grant only the necessary cross-schema access for integration use cases |

Operational recommendations:

- Never insert schema names from untrusted user input.
- Validate that `databaseSchema` matches the regex-like expectation `workspace_[base36]+`.
- When restoring workspaces, ensure the referenced schema exists before marking a workspace active.
- Treat workspace deactivation or deletion as a controlled administrative process that separately handles schema cleanup and cache invalidation.
- Monitor workspace activation state transitions and failures for stalled activations.

**Section sources**
- [workspace_lifecycle.rs:1015-L1245](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1015-L1245)
- [core-2.61.0.sql:2616-L2665](file://rust/baseline/core-2.61.0.sql#L2616-L2665)
- [metadata/cache.rs:1-L80](file://rust/crates/server/src/metadata/cache.rs#L1-L80)

## Conclusion

Nudge implements multi-tenant isolation primarily through PostgreSQL schemas named `workspace_<base36_uuid>`. The base36 encoding makes those names deterministic, safe, and portable across languages. Workspace creation initializes metadata, while activation provisions the tenant schema, assigns initial roles, and records `databaseSchema` in `core.workspace`.

The runtime layer relies on explicit schema qualification rather than per-tenant connection routing. At present, Nudge shares a single `PgPool`, sets a conservative default `search_path`, and directs tenant queries through canonical schema names built from workspace IDs. Permission and access-group systems complement this by adding logical tenant scoping even when queries span metadata.

From a deployment perspective, schema-based isolation gives clean physical boundaries for backup, restoration, and tenant growth, but increases planning and maintenance costs per tenant. Security requires disciplined reliance on canonical names, parameterized queries, robust ownership checks, and careful handling of dynamic SQL for permission rules. Where available, future investigations should measure per-tenant query plan locality and consider whether per-workspace database pools make sense for very large deployments—balancing isolation strength against connection count and cross-schema join costs.