# Workspace Management

<cite>
**Referenced Files in This Document **
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [deferred.rs](file://rust/crates/server/src/workspace_migrations/deferred.rs)
- [table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [column.rs](file://rust/crates/server/src/workspace_migrations/ddl/column.rs)
- [foreign_key.rs](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs)
- [index.rs](file://rust/crates/server/src/workspace_migrations/ddl/index.rs)
- [tsvector.rs](file://rust/crates/server/src/workspace_migrations/tsvector.rs)
- [column_defs.rs](file://rust/crates/server/src/workspace_migrations/column_defs.rs)
- [column_defs/composite_types.rs](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs)
- [main.rs](file://rust/crates/server/src/main.rs)
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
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

## Introduction
This document explains how Nudge implements workspace management as a multi-tenant platform where each workspace owns an isolated PostgreSQL schema. The system separates server-level core state from per-workspace state, applies workspace migration operations against the tenant schema rather than directly mutating application metadata, and supports a complete lifecycle that begins with workspace creation and ends with deletion.

The workspace-per-schema model means that:
- Core platform data lives in the `core` schema.
- Each workspace has its own Postgres schema named according to a deterministic prefix (for example, `workspace_<uuid>`).
- User membership links accounts in the core schema to workspaces.
- All workspace-owned objects — tables for standard objects, indexes, enums, and custom user-defined objects — reside inside the workspace schema.
- Migration operations are applied per workspace, allowing different workspaces to evolve independently of one another and independently of core schema migrations.

This is distinct from single-schema isolation approaches: instead of adding a `workspace_id` column to every table and relying on row-level filters alone, Nudge enforces strong isolation at the database boundary while still connecting core and workspace entities through explicit references.

## Project Structure
Workspace-related logic spans several modules in the Rust server crate:

| Area | Primary Responsibility | Key File or Directory |
| --- | --- | --- |
| Auth and provisioning | Workspace creation endpoint, activation flow, subdomain generation, invitation helpers | [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs) |
| Workspace migration runner | Converts flat metadata changes into executable DDL operations, defers long-running actions, records execution outcomes | [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs) |
| DDL generators | Produces safe SQL for tables, columns, foreign keys, indexes, enum types, composite storage, and search vectors | [ddl/*](file://rust/crates/server/src/workspace_migrations/ddl/) |
| Deferred queue | Tracks long-running background workspace changes and processes them via a worker | [deferred.rs](file://rust/crates/server/src/workspace_migrations/deferred.rs), [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs) |
| Column definitions | Maps flat field metadata to workspace-schema-safe column definitions and composite types | [column_defs.rs](file://rust/crates/server/src/workspace_migrations/column_defs.rs), [column_defs/composite_types.rs](file://rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs) |
| API surface | Accepts metadata mutation requests and invokes the migration builder and runner | [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs) |
| Server bootstrap | Starts the main process and spawns the deferred worker | [main.rs](file://rust/crates/server/src/main.rs) |
| Baseline schemas | Reference PostgreSQL schemas for `core`, `public`, and a sample workspace schema | [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql), [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql) |

```mermaid
graph TB
    Client["Client / Admin Tool"] --> AuthRouter["Auth Router<br/>Create, Activate, Impersonate"]
    Client --> MetaRouter["Metadata API Router<br/>Objects, Fields, Indexes"]
    AuthRouter --> Lifecycle["Workspace Lifecycle Handlers"]
    MetaRouter --> Handlers["Metadata API Handlers"]
    Lifecycle --> Schema["PostgreSQL Database"]
    Handlers --> Builder["Workspace Migration Builder"]
    Builder --> Runner["Workspace Migration Runner"]
    Runner --> DDL["DDL Generators"]
    Runner --> Queue["Deferred Operation Queue"]
    Queue --> Worker["Deferred Worker"]
    Workers["Server Bootstrap"] --> Worker
    Schema --- CoreSchema["core Schema"]
    Schema --- WS["workspace_* Schemas"]
```

**Diagram sources **
- [workspace_lifecycle.rs:1542-1548](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1542-L1548)
- [handlers.rs:206-223](file://rust/crates/server/src/metadata/api/handlers.rs#L206-L223)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [main.rs:56](file://rust/crates/server/src/main.rs#L56)
- [core-2.61.0.sql:30-170](file://rust/baseline/core-2.61.0.sql#L30-L170)

**Section sources**
- [workspace_lifecycle.rs:1542-1548](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1542-L1548)
- [handlers.rs:206-223](file://rust/crates/server/src/metadata/api/handlers.rs#L206-L223)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [main.rs:56](file://rust/crates/server/src/main.rs#L56)

## Core Components

### Workspace Per Schema Multi-Tenancy
Nudge uses one PostgreSQL schema per workspace. The baseline schemas show separate physical layouts:

- `core`: holds server-level configuration, integrations, account tokens, and other platform-wide structures.
- `public`: shared utilities such as sequence-generating functions referenced by workspace schemas.
- `workspace_schema-*`: a generated sample reflecting the structure created inside a tenant schema, including tables like `accessGroup` and object tables.

The baseline files confirm that workspaces are referenced from core-state tables and that tenant-specific tables use workspace-scoped type names and fully qualified identifiers.

```mermaid
graph TB
    PG["PostgreSQL"]
    subgraph "Core Layer"
        CORE["core schema"]
        PUBLIC["public schema"]
    end
    subgraph "Workspace A"
        WS_A["workspace_<A> schema"]
    end
    subgraph "Workspace B"
        WS_B["workspace_<B> schema"]
    end
    CLIENT["Authenticated Client"] --> CORE
    CLIENT --> WS_A
    CLIENT --> WS_B
    CORE --> PUBLIC
    WS_A -. FK .-> PUBLIC
    WS_B -. FK .-> PUBLIC
```

**Diagram sources **
- [core-2.61.0.sql:30-170](file://rust/baseline/core-2.61.0.sql#L30-L170)
- [workspace-schema-2.61.0.sql:1294-1330](file://rust/baseline/workspace-schema-2.61.0.sql#L1294-L1330)

**Section sources**
- [core-2.61.0.sql:30-170](file://rust/baseline/core-2.61.0.sql#L30-L170)
- [workspace-schema-2.61.0.sql:1294-1330](file://rust/baseline/workspace-schema-2.61.0.sql#L1294-L1330)

### Workspace Lifecycle Entry Points
The workspace lifecycle router exposes endpoints for:
- Creating a workspace.
- Activating a newly created workspace.
- Workspace-level and server-level impersonation flows, which operate alongside workspace boundaries.

The router registers `/auth/workspace` for creation, `/auth/workspace/activate` for activation, and related impersonation routes.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Router as "Auth Router"
    participant Lifecycle as "Lifecycle Handler"
    participant DB as "PostgreSQL"
    participant Queue as "Deferred Queue"

    Client->>Router: POST /auth/workspace
    Router->>Lifecycle: create_workspace(input)
    Lifecycle->>DB: Resolve target workspace and identity<br/>Generate schema name<br/>Check subdomain availability
    Lifecycle->>DB: Create workspace record
    Lifecycle->>DB: Initialize or verify workspace schema
    Lifecycle->>DB: Apply standard objects and baseline structure
    alt Deferred schema operations
        Lifecycle->>Queue: Enqueue deferred workspace action
    else Immediate operation
        Lifecycle->>DB: Execute DDL through runner
    end
    DB-->>Lifecycle: Success or error
    Lifecycle-->>Router: Workspace result
    Router-->>Client: Response
```

**Diagram sources **
- [workspace_lifecycle.rs:1542-1548](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1542-L1548)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [deferred.rs:805-806](file://rust/crates/server/src/workspace_migrations/deferred.rs#L805-L806)

**Section sources**
- [workspace_lifecycle.rs:1542-1548](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1542-L1548)

### Workspace Migration System
The workspace migration system is central to all per-workspace schema evolution. It does not simply run ad hoc SQL; it translates metadata mutations into a typed migration graph, validates schema-affecting operations, and then executes DDL through dedicated generators.

Key responsibilities:
- Classify whether a metadata change affects the underlying schema.
- Build and normalize migration actions for workspace-specific updates.
- Delegate table, column, index, foreign key, and enum-type changes to the DDL subsystem.
- Separate expensive or risky schema operations into the deferred queue.
- Produce structured errors, including codes and optional action indices.

```mermaid
flowchart TD
    Start["Metadata Mutation Request"] --> Validate["Build Workspace Migration"]
    Validate --> IsSchema{"Schema-Affecting?"}
    IsSchema -- No --> RecordMeta["Record Metadata Only"]
    IsSchema -- Yes --> CanRun{"DDL Lock Free<br/>No Deferred Conflicts?"}
    CanRun -- No --> ErrLocked["Return Locked Error"]
    CanRun -- Yes --> Compute["Compute Operations<br/>Objects, Fields, Indices, Permissions"]
    Compute --> Immediate["Immediate DDL"]
    Compute --> Defer["Deferred Action"]
    Immediate --> DDLExec["Execute Through DDL Generators"]
    Defer --> Queue["Enqueue Deferred Operation"]
    DDLExec --> Done["Migration Complete"]
    Queue --> Worker["Background Worker Executes"]
```

**Diagram sources **
- [handlers.rs:206-223](file://rust/crates/server/src/metadata/api/handlers.rs#L206-L223)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [deferred.rs](file://rust/crates/server/src/workspace_migrations/deferred.rs)

**Section sources**
- [runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)
- [handlers.rs:206-223](file://rust/crates/server/src/metadata/api/handlers.rs#L206-L223)

### Standard Object Setup and Template Application
The codebase includes a concept of applications and templates through its metadata builders and handler layer. Metadata mutations produce migrations through `build_workspace_migration`, and operations such as creating fields, objects, and indexes go through a common pipeline that resolves applications and computes flat entity matrices before execution.

Template concepts appear around:
- Resolving applications associated with a workspace.
- Expanding matrix operations that can include side effects.
- Normalizing create actions after migration build.
- Using workspace-scoped flat maps and universal identifiers.

Cloning capabilities should be reviewed carefully because the provided source fragments focus on creation, activation, field/object/index mutations, and migration execution. Cloning may exist but its implementation was not confirmed from these snippets; administrators should rely on documented APIs rather than inferring behavior from baseline SQL snapshots.

```mermaid
sequenceDiagram
    participant Admin as "Admin UI / CLI"
    participant GraphQL as "GraphQL Handlers"
    participant Service as "Metadata Service"
    participant Builder as "Migration Builder"
    participant Runner as "Runner"
    participant DDL as "DDL Generators"

    Admin->>GraphQL: Create/update field, object, index
    GraphQL->>Service: Resolve workspace, applications, flat maps
    Service->>Builder: Expand matrix, build migration
    Builder-->>Service: WorkspaceMigration
    Service->>Runner: run_workspace_migration(workspace, migration)
    Runner->>DDL: Create/add/drop table, column, index, FK, enum
    DDL-->>Runner: Result
    Runner-->>GraphQL: Migration outcome
    GraphQL-->>Admin: Updated metadata response
```

**Diagram sources **
- [handlers.rs:45-58](file://rust/crates/server/src/metadata/api/handlers.rs#L45-L58)
- [handlers.rs:206-223](file://rust/crates/server/src/metadata/api/handlers.rs#L206-L223)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)

**Section sources**
- [handlers.rs:188-223](file://rust/crates/server/src/metadata/api/handlers.rs#L188-L223)

## Architecture Overview

### System Boundaries
```mermaid
graph TB
    subgraph "Server Process"
        AUTH["Auth Layer"]
        META["Metadata Layer"]
        MIG["Workspace Migration Runner"]
        DEF["Deferred Worker"]
        STATE["Application State"]
    end
    subgraph "Database Cluster"
        CORE["core schema"]
        PUB["public schema"]
        W1["workspace_..."]
        W2["workspace_..."]
    end

    AUTH --> STATE
    META --> STATE
    META --> MIG
    MIG --> DEF
    AUTH --> W1
    AUTH --> W2
    MIG --> W1
    MIG --> W2
    STATE --> CORE
```

**Diagram sources **
- [main.rs:56](file://rust/crates/server/src/main.rs#L56)
- [workspace_lifecycle.rs:1542-1548](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1542-L1548)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [core-2.61.0.sql:30-170](file://rust/baseline/core-2.61.0.sql#L30-L170)

### Data Ownership Model
| Entity | Owned By | Purpose | Isolation Boundary |
| --- | --- | --- | --- |
| `core` schema rows | Platform | Authentication, configuration, integrations, global state | Server level |
| Workspace record | Platform + workspace identity | Maps core users to a workspace | Identified by workspace ID |
| Workspace schema | Single workspace | All tenant-owned tables, views, enums, and indexes | Schema-level |
| Users and sessions | Platform and authenticated context | Identify who performs operations | Verified against authentication and workspace membership |

Data isolation is therefore enforced both by connection routing (operating against a workspace’s schema) and by core-to-workspace relationship tables that keep cross-boundary references explicit.

```mermaid
erDiagram
    ACCOUNT {
        uuid id PK
        string email
        string provider
    }
    WORKSPACE {
        uuid id PK
        string slug
        datetime created_at
    }
    WORKSPACE_MEMBER {
        uuid id PK
        uuid workspace_id FK
        uuid account_id FK
    }
    CORE_OBJECTS ||--o{ WORKSPACE : "platform-owned"
    WORKSPACE ||--o{ WORKSPACE_SCHEMA : "owns"
    WORKSPACE ||--o{ WORKSPACE_MEMBER : "has members"
    ACCOUNT ||--o{ WORKSPACE_MEMBER : "belongs to"
```

**Diagram sources **
- [core-2.61.0.sql:30-170](file://rust/baseline/core-2.61.0.sql#L30-L170)
- [workspace-lifecycle.rs:344-366](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L344-L366)

**Section sources**
- [core-2.61.0.sql:30-170](file://rust/baseline/core-2.61.0.sql#L30-L170)

## Detailed Component Analysis

### Workspace Creation Flow
Workspace creation goes through the auth workspace route. Its inputs contain enough information to derive a workspace identifier and resolve the requesting user’s permissions. The handler also participates in subdomain strategy when a subdomain-based workspace URL is requested.

Important aspects:
- Subdomains are derived from display names and validated against length constraints.
- Candidate subdomains include base names, numbered suffixes, and randomized combinations.
- The handler uses constants to limit repeated collision resolution attempts.

```mermaid
flowchart TD
    Receive["Receive create request"] --> Parse["Parse input and authentication context"]
    Parse --> DetermineSubdomain["Derive desired subdomain"]
    DetermineSubdomain --> CheckCollision{"Subdomain available?"}
    CheckCollision -- No --> TryMore["Try numbered and random variants"]
    TryMore --> CheckCollision
    CheckCollision -- Exhausted --> Reject["Reject due to unavailability"]
    CheckCollision -- Yes --> Init["Initialize workspace record"]
    Init --> SchemaInit["Prepare workspace schema"]
    SchemaInit --> StandardObjects["Apply standard objects and baseline setup"]
    StandardObjects --> Return["Return created workspace"]
```

**Diagram sources **
- [workspace_lifecycle.rs:915-915](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L915-L915)
- [workspace_lifecycle.rs:862-912](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L862-L912)

**Section sources**
- [workspace_lifecycle.rs:862-915](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L862-L915)
- [workspace_lifecycle.rs:1542-1548](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1542-L1548)

### Workspace Activation and Member Invitation
Activation is a separate step from creation, registered under `/auth/workspace/activate`. This separation allows administrative workflows to provision many workspaces and activate them later, or to require verification steps before exposing workspace services.

Invitation and member workflows typically rely on:
- Creating or accepting a membership relation between a core account and a workspace.
- Verifying the target workspace exists and is active.
- Assigning roles through role and permission structures defined in workspace metadata.
- Generating invitations when required by the authentication workflow.

The presence of admin/member role identifiers and impersonation validation shows that workspace membership controls are enforced early in auth processing.

```mermaid
sequenceDiagram
    participant Admin as "Admin Client"
    participant Activate as "Activate Route"
    participant Members as "Membership Records"
    participant Session as "Session"
    Admin->>Activate: Activate workspace
    Activate->>Members: Confirm workspace exists and is pending
    Activate->>Members: Set workspace status
    Activate->>Session: Establish workspace context
    Activate-->>Admin: Workspace activated
```

**Diagram sources **
- [workspace_lifecycle.rs:1544-1546](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1544-L1546)
- [workspace_lifecycle.rs:349-368](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L349-L368)

**Section sources**
- [workspace_lifecycle.rs:349-368](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L349-L368)
- [workspace_lifecycle.rs:1544-1548](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1544-L1548)

### Workspace Deletion
Deletion is a destructive operation and must remove:
- All workspace-scoped schema objects.
- Membership relations.
- Any references from core-side resources to the workspace, subject to referential integrity.
- Audit trails only if required by retention policy.

The migration runner’s ability to drop tables, indexes, and foreign keys demonstrates the technical capacity to reverse workspace metadata mutations. Actual deletion orchestration should be implemented in the lifecycle layer with strict transactional guarantees.

```mermaid
stateDiagram-v2
    [*] --> Provisioned
    Provisioned --> Active : "activate"
    Active --> Suspended : "suspend"
    Active --> Deleting : "delete"
    Suspending --> Deleted : "remove schema and membership"
    Pending --> Active : "activation completed"
    Provisioned --> Deleted : "abort before activation"
```

**Section sources**
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)

### Schema Initialization and Standard Objects
Workspace schema initialization is part of the bootstrap path. After a workspace record exists, the system must ensure its schema and baseline metadata are consistent. This typically involves:
- Creating the workspace schema if missing.
- Ensuring extensions and shared primitives exist.
- Applying baseline standard objects.
- Starting the workspace migration state used by subsequent metadata updates.

The baseline file `workspace-schema-2.61.0.sql` provides a reference snapshot showing the resulting workspace schema contents, including standard object tables.

```mermaid
flowchart TD
    WorkspaceRecord["Workspace record created"] --> CheckSchema{"Schema exists?"}
    CheckSchema -- No --> CreateSchema["Create workspace schema"]
    CheckSchema -- Yes --> SkipCreate["Reuse existing schema"]
    CreateSchema --> EnsureExt["Ensure required extensions"]
    SkipCreate --> EnsureExt
    EnsureExt --> StandardObjects["Apply standard object baseline"]
    StandardObjects --> MigrationState["Initialize workspace migration tracking"]
    MigrationState --> Ready["Workspace ready for client usage"]
```

**Diagram sources **
- [workspace_schema_baseline:workspace-schema-2.61.0.sql:1294-1330](file://rust/baseline/workspace-schema-2.61.0.sql#L1294-L1330)

**Section sources**
- [workspace-schema-2.61.0.sql:1294-1330](file://rust/baseline/workspace-schema-2.61.0.sql#L1294-L1330)

### Workspace Migration System Details
The workspace migration runner is the central component for workspace schema evolution. It accepts a workspace identifier, a migration, and a flag indicating whether schema-affecting actions should be deferred.

Important elements:
- `RunnerError` encodes operational failure modes such as locked DDL, deferred operations in progress, unknown applications, missing workspaces, and generic execution failures.
- `SCHEMA_AFFECTING_METADATA_NAMES` identifies metadata types that mutate database objects.
- `DEFAULT_RUN_BY_VERSION` represents a default migration version marker.
- `is_schema_affecting` and `migration_is_schema_affecting` gate high-risk paths.

```mermaid
classDiagram
    class RunnerInput {
        +Uuid workspace_id
        +WorkspaceMigration* migration
        +bool should_defer_actions
    }
    class RunnerError {
        +string code
        +string message
        +usize? action_index
        +new(code, message)
        +at(index) RunnerError
        +ddl_locked()
        +deferred_in_progress()
        +application_not_found(id)
        +workspace_not_found(id)
        +execution_failed(message)
        +unsupported_metadata_name(name)
    }
    class WorkspaceMigration {
        +Vector~Action~ actions
    }

    RunnerInput --> WorkspaceMigration : "executes"
    RunnerError <-- Runner : "produces"
```

**Diagram sources **
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)

**Section sources**
- [runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)

### DDL Generators
The DDL subsystem generates safe, workspace-scoped SQL from high-level definitions:
- Tables are created, altered, and dropped through the table generator.
- Columns add, alter, and remove flat field storage without mutating arbitrary schemas.
- Foreign keys enforce relationships between workspace tables.
- Indexes support query performance for workspace data.
- Enum types represent domain values within each workspace.
- Composite storage types map richer object fields to flat Postgres columns.

```mermaid
graph TB
    Input["Flat Field/Object/Index Definition"] --> Defs["Column Definitions"]
    Defs --> TableGen["Table Generator"]
    Defs --> ColumnGen["Column Generator"]
    Defs --> ForeignKeyGen["Foreign Key Generator"]
    Defs --> IndexGen["Index Generator"]
    Defs --> EnumGen["Enum Type Generator"]
    Defs --> TSVec["Search Vector Helper"]

    TableGen --> SQL["SQL Statement"]
    ColumnGen --> SQL
    ForeignKeyGen --> SQL
    IndexGen --> SQL
    EnumGen --> SQL
    TSVec --> SQL
```

**Diagram sources **
- [table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [column.rs](file://rust/crates/server/src/workspace_migrations/ddl/column.rs)
- [foreign_key.rs](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs)
- [index.rs](file://rust/crates/server/src/workspace_migrations/ddl/index.rs)
- [column_defs.rs:175-176](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L175-L176)
- [tsvector.rs:5-9](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L5-L9)

**Section sources**
- [table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [column.rs](file://rust/crates/server/src/workspace_migrations/ddl/column.rs)
- [foreign_key.rs](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs)
- [index.rs](file://rust/crates/server/src/workspace_migrations/ddl/index.rs)
- [column_defs.rs:175-176](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L175-L176)
- [tsvector.rs:5-9](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L5-L9)

### Deferred Execution
Long-running or riskier schema operations are moved into a deferred queue. The runner flags certain actions as deferable, and a background worker picks them up. The server bootstrap explicitly spawns this worker.

```mermaid
sequenceDiagram
    participant Runner as "Runner"
    participant Queue as "Deferred Queue"
    participant Worker as "Worker"
    participant DB as "Workspace Schema"

    Runner->>Queue: Enqueue deferred operation
    Note over Queue: Operation waits until lock free
    Worker->>Queue: Poll next operation
    Worker->>DB: Execute deferred DDL
    DB-->>Worker: Outcome
    Worker-->>Queue: Mark completed or failed
```

**Diagram sources **
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [deferred.rs:805-806](file://rust/crates/server/src/workspace_migrations/deferred.rs#L805-L806)
- [main.rs:56](file://rust/crates/server/src/main.rs#L56)

**Section sources**
- [main.rs:56](file://rust/crates/server/src/main.rs#L56)

### Workspace Settings Management
Workspace settings belong to workspace metadata and therefore follow the same migration path. Updating settings should:
- Be routed through the metadata API.
- Build a migration that describes the desired setting values.
- Apply only non-schema changes unless the setting itself requires a schema effect.
- Reflect immediately in workspace-scoped read queries.

Settings are not schema objects themselves, so they do not normally trigger DDL locks, but they participate in workspace isolation because they are stored and resolved using workspace metadata.

```mermaid
flowchart TD
    SettingsRequest["Update workspace settings"] --> Build["Build settings migration"]
    Build --> Verify{"Schema-affecting?"}
    Verify -- No --> ApplyMeta["Apply metadata-only update"]
    Verify -- Yes --> RunMig["Run workspace migration"]
    ApplyMeta --> ReadSettings["Reload workspace settings"]
    RunMig --> ReadSettings
```

**Section sources**
- [handlers.rs:206-223](file://rust/crates/server/src/metadata/api/handlers.rs#L206-L223)
- [runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)

### Relationship Between Workspaces, Users, and Isolation
Users exist in the platform-wide account domain and gain access to a workspace through a membership relation. During authenticated requests:
- The current user and workspace are established in the authentication context.
- Workspace-scoped API calls operate only against the target workspace schema.
- Cross-worklookups must pass through explicit foreign-key relationships or platform-level APIs.

Impersonation routes distinguish between workspace-level and server-level access control, reinforcing that impersonation across workspace boundaries requires stricter checks.

```mermaid
graph LR
    User["Account"] --> Member["Workspace Membership"]
    Member --> WS["Workspace Schema"]
    WS --> Objects["Workspace Objects"]
    Admin["Platform Admin"] --> Core["Core Schema"]
    Admin -. Optional audit/provisioning .-> WS
```

**Section sources**
- [workspace_lifecycle.rs:349-368](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L349-L368)
- [workspace-schema-2.61.0.sql:1294-1330](file://rust/baseline/workspace-schema-2.61.0.sql#L1294-L1330)

## Dependency Analysis

```mermaid
graph LR
    Main["server/main.rs"] --> Worker["workspace_migrations/worker.rs"]
    Lifecycle["auth/workspace_lifecycle.rs"] --> Runner["workspace_migrations/runner.rs"]
    Handlers["metadata/api/handlers.rs"] --> Runner
    Runner --> Defs["workspace_migrations/column_defs.rs"]
    Runner --> DDL["workspace_migrations/ddl/*"]
    Runner --> TS["workspace_migrations/tsvector.rs"]
    Runner --> Deferred["workspace_migrations/deferred.rs"]
```

**Diagram sources **
- [main.rs:56](file://rust/crates/server/src/main.rs#L56)
- [workspace_lifecycle.rs:1542-1548](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1542-L1548)
- [handlers.rs:206-223](file://rust/crates/server/src/metadata/api/handlers.rs#L206-L223)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [column_defs.rs:175-176](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L175-L176)
- [tsvector.rs:5-9](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L5-L9)

**Section sources**
- [main.rs:56](file://rust/crates/server/src/main.rs#L56)
- [handlers.rs:206-223](file://rust/crates/server/src/metadata/api/handlers.rs#L206-L223)
- [runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)

## Performance Considerations
- Avoid running large DDL changes during peak traffic. Prefer the deferred queue for costly schema operations.
- Use narrow metadata updates. Building a migration with many unrelated changes increases locking and rollback complexity.
- Cache workspace metadata reads where possible; workspace migration completion should invalidate caches before downstream readers pick up the new shape.
- Monitor DDL lock and deferred queue backlogs. A locked runner prevents schema changes even if no real conflict is visible to users.
- Keep baseline schema sizes predictable. Excessive enum growth or redundant custom indexes can slow migration execution.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Common Errors
- `DDL_LOCKED`: Indicates the workspace schema migration runner is unavailable on the current instance.
- `DEFERRED_WORKSPACE_MIGRATION_ACTIONS_IN_PROGRESS`: Prevents overlapping schema-affecting operations. Wait for the worker to clear the queue.
- `APPLICATION_NOT_FOUND`: A referenced application identifier does not exist in the workspace scope.
- `WORKSPACE_NOT_FOUND`: The requested workspace record is missing or inaccessible.

These error codes come from `RunnerError`, which surfaces stable machine-readable codes along with human-friendly messages.

### Diagnostic Steps
1. **Confirm workspace existence**: Verify the workspace record and ownership context before invoking schema operations.
2. **Check the deferred queue**: Inspect whether background workers have processed recent deferred operations.
3. **Inspect migration build output**: If a mutation fails before DDL, validate the built migration graph rather than raw SQL.
4. **Review baseline expectations**: Compare expected workspace schema content against the workspace schema baseline.
5. **Re-run safely**: Once locks are cleared, retry smaller batches of changes.

**Section sources**
- [runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)
- [runner.rs:266-366](file://rust/crates/server/src/workspace_migrations/runner.rs#L266-L366)
- [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [workspace-schema-2.61.0.sql:1294-1330](file://rust/baseline/workspace-schema-2.61.0.sql#L1294-L1330)

## Conclusion
Nudge’s workspace management system combines three major ideas:

1. **Strong isolation through per-workspace schemas.** Each tenant owns its own schema, minimizing accidental cross-workspace access at the database level.
2. **Migration-driven evolution.** Workspace metadata changes become declarative migrations executed through a typed runner and DDL generators, enabling safe retries, deferral, and independent evolution.
3. **Separation of concerns between provisioning and operation.** Workspace creation, activation, and member management live alongside the metadata API, but schema changes are always funneled through the workspace migration pipeline.

Administrators should provision workspaces through the auth lifecycle endpoints, configure workspace behavior through the metadata API, and rely on the workspace migration system for durable, observable, and recoverable schema changes.

[No sources needed since this section summarizes without analyzing specific files]