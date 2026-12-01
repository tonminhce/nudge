# System Architecture

<cite>
**Referenced Files in This Document**   
- [README.md](file://README.md)
- [Cargo.toml](file://rust/Cargo.toml)
- [DECISIONS.md](file://rust/DECISIONS.md)
- [MAP.md](file://rust/MAP.md)
- [HANDOFF.md](file://rust/HANDOFF.md)
- [PORTING_STATUS.md](file://rust/PORTING_STATUS.md)
- [performance.md](file://rust/performance.md)
- [main.rs](file://rust/crates/server/src/main.rs)
- [research/data-model.md](file://rust/research/data-model.md)
- [research/frontend-architecture.md](file://rust/research/frontend-architecture.md)
- [workers-workflows-integrations.md](file://rust/research/workers-workflows-integrations.md)
- [docker-compose.yml](file://rust/infra/docker-compose.yml)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Scalability and Deployment Topology](#scalability-and-deployment-topology)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
Nudge is a Rust-native, self-hosted customer relationship manager designed to deliver instant load times, low memory usage, and deterministic scaling by adding processor cores rather than coordinating multiple language runtimes. Its primary goal is maximum feature parity with the Twenty CRM 2.61.0 codebase while replacing the Node/Tenstack stack with a single compiled axum server, PostgreSQL, Redis, and a pure Rust Leptos frontend wrapped in Tauri for desktop operating systems.

The project uses a modular monolith architecture inside a Rust workspace. The backend, frontend application, and shared libraries are separate compilation units with explicit Cargo dependencies. At the database layer, Nudge isolates tenants using one Postgres schema per workspace plus a shared `core` metadata schema. It provides REST and GraphQL APIs through an Axum router, real-time updates through event channels and background workers, and persistent background processing through a dedicated Redis-backed queue.

This document explains how those pieces fit together, how tenant data is isolated, how requests flow from the browser or desktop shell to Postgres, and what operational infrastructure is required for production-grade operation.

**Section sources**
- [README.md:24-93](file://README.md#L24-L93)
- [DECISIONS.md:1-20](file://rust/DECISIONS.md#L1-L20)
- [Cargo.toml:1-20](file://rust/Cargo.toml#L1-L20)

## Project Structure
The repository organizes Nudge into a clear Rust workspace that separates compile targets and responsibilities:

| Package | Role | Key responsibility |
|---|---|---|
| `nudge-core` | Shared library | Configuration, configuration parsing, error types, identifiers, workspace-schema helpers, cross-crate primitives |
| `nudge-server` | Executable server | Axum HTTP server, authentication, permissions, metadata engine, query runner, REST and GraphQL entry points, email/webhook workers, file storage abstraction, workspace migrations |
| `front-ui` | Shared UI library | Reusable Leptos components, icons, tokens, and design-system building blocks |
| `front-core` | Frontend runtime library | Client configuration, client API, optimistic updates, metadata store, access context, caching, search, SSE utilities, projection models |
| `front-app` | Desktop-facing Leptos app | Router, pages, layout, auth integration, record editor, command menu, settings, and other user-visible features |

```mermaid
graph TB
    subgraph "Rust Workspace"
        Core["nudge-core<br/>Config, errors, IDs"]
        Server["nudge-server<br/>Axum server"]
        FrontUI["front-ui<br/>Leptos components"]
        FrontCore["front-core<br/>Client state, cache, SSE"]
        FrontApp["front-app<br/>Routes, pages, commands"]
    end

    Browser["Browser / Desktop Shell"]
    Postgres["PostgreSQL"]
    Redis["Redis"]

    Browser --> FrontApp
    FrontApp --> FrontCore
    FrontCore --> Server
    Server --> Postgres
    Server --> Redis
```

**Diagram sources**
- [Cargo.toml:1-7](file://rust/Cargo.toml#L1-L7)
- [main.rs:1-47](file://rust/crates/server/src/main.rs#L1-L47)
- [research/frontend-architecture.md:27-43](file://rust/research/frontend-architecture.md#L27-L43)

The root README describes the external boundary: the Leptos web UI (or Tauri desktop shell) communicates with the Nudge server over HTTP/GraphQL/REST, while the server persists data to PostgreSQL and uses Redis for cache, session state, queues, and background work. The root Docker Compose file defines PostgreSQL 16 and Redis 7 as system dependencies.

**Section sources**
- [README.md:80-160](file://README.md#L80-L160)
- [Cargo.toml:1-20](file://rust/Cargo.toml#L1-L20)
- [main.rs:1-47](file://rust/crates/server/src/main.rs#L1-L47)
- [docker-compose.yml](file://rust/infra/docker-compose.yml)

## Core Components
Nudge can be understood as five interacting layers rather than three: presentation, API, data engine, persistence, and background systems.

### Backend Server (`nudge-server`)
The server is the process boundary for business logic, authentication, metadata management, query execution, permissions, and event-driven side effects. On startup it:

1. Reads environment-driven configuration.
2. Initializes tracing.
3. Connects to PostgreSQL and Redis.
4. Runs core schema migrations.
5. Configures the email driver.
6. Optionally installs the email delivery worker.
7. Optionally installs the webhook dispatcher.
8. Starts periodic cleanup and deferred-workspace-migration workers.
9. Builds the Axum router.
10. Binds the TCP listener and serves requests until shutdown.

```mermaid
flowchart TD
    Start["Process start"] --> ReadConfig["Read configuration"]
    ReadConfig --> InitLogging["Initialize tracing"]
    InitLogging --> ConnectServices["Connect to PostgreSQL and Redis"]
    ConnectServices --> MigrateCore["Run core schema migrations"]
    MigrateCore --> InitEmail["Configure email driver"]
    InitEmail --> InstallWorkers{"Background workers enabled?"}
    InstallWorkers -->|Yes| InstallEmailWorker["Install email delivery worker"]
    InstallWorkers -->|Yes| InstallWebhookDispatcher["Install webhook dispatcher"]
    InstallEmailWorker --> BackgroundWorkers["Start cleanup and migration workers"]
    InstallWebhookDispatcher --> BackgroundWorkers
    InstallWorkers -->|No| BackgroundWorkers
    BackgroundWorkers --> BuildRouter["Build Axum router"]
    BuildRouter --> ServeHTTP["Bind TCP listener and serve requests"]
    ServeHTTP --> GracefulShutdown["Graceful shutdown"]
    GracefulShutdown --> DrainWorkers["Drain background workers"]
```

**Diagram sources**
- [main.rs:10-85](file://rust/crates/server/src/main.rs#L10-L85)

Key modules exposed by the server include authentication, database migration, email, events, file storage, metadata, permissions, query execution, secure HTTP, standard objects, validation, webhooks, and workspace migrations. The module list itself shows the boundaries of concern; none of these packages re-import each other loosely through the root — they are organized under the same process but separated by crate modules.

**Section sources**
- [main.rs:1-23](file://rust/crates/server/src/main.rs#L1-L23)
- [main.rs:10-85](file://rust/crates/server/src/main.rs#L10-L85)

### Frontend Application (`front-app`, `front-core`, `front-ui`)
The frontend is a Leptos-based client-side rendered application built with Trunk and wrapped by Tauri 2 for the desktop experience. The upstream architectural decision explicitly avoids reusing React code, opting instead for a pure-Rust Leptos implementation of Twenty's UX.

There are three distinct frontend layers:

| Layer | Crate | Purpose |
|---|---|---|
| Design system | `front-ui` | Buttons, inputs, tables, dialogs, theme tokens, icons, and reusable component primitives |
| Runtime and client logic | `front-core` | Authentication context, workspace metadata store, server client, request cache, optimistic updates, SSE handling, field projections, query builder, and conditional availability |
| User application | `front-app` | Route graph, page composition, record editors, filters, views, command menu, settings pages, layout, and Tauri host behavior |

```mermaid
classDiagram
    class FrontApplication {
        +routes()
        +layout()
        +recordEditor()
        +commandMenu()
        +settings()
        +authIntegration()
    }

    class FrontRuntime {
        +client()
        +metadataStore()
        +accessContext()
        +requestCache()
        +sseHandler()
        +optimisticUpdateEngine()
        +queryBuilder()
    }

    class FrontUIComponents {
        +buttons()
        +tables()
        +dialogs()
        +themeTokens()
        +icons()
    }

    class ServerAPI {
        +graphql()
        +rest()
        +auth()
        +metadata()
        +events()
    }

    FrontApplication --> FrontRuntime : "uses"
    FrontApplication --> FrontUIComponents : "composes"
    FrontRuntime --> ServerAPI : "calls over HTTP/SSE"
```

**Diagram sources**
- [research/frontend-architecture.md:27-43](file://rust/research/frontend-architecture.md#L27-L43)
- [Cargo.toml:3-6](file://rust/Cargo.toml#L3-L6)

The research documentation identifies two critical frontend constraints:
- A metadata gate prevents authenticated screens from rendering before the metadata store is hydrated.
- The virtualized record index follows a slot-based model with 240 reusable DOM slots, fetch-on-demand by row index, and server-sent event diffs.

These decisions directly influence server caching strategy and payload shapes because the frontend depends on predictable metadata availability and performant record lists.

**Section sources**
- [research/frontend-architecture.md:27-43](file://rust/research/frontend-architecture.md#L27-L43)
- [research/frontend-architecture.md:99-135](file://rust/research/frontend-architecture.md#L99-L135)

### Shared Libraries (`nudge-core`, `front-core`, `front-ui`)
`nudge-core` holds shared backend primitives such as configuration and identifier utilities. Its purpose is to avoid duplicating cross-cutting behavior between server modules and tests.

On the frontend, `front-core` centralizes the contract between Leptos pages and the Nudge server. It owns serialized state hydration, request deduplication, optimistic updates, and synchronization with server-side metadata and access rules. `front-ui` owns purely visual primitives so that application pages do not embed table rows, buttons, or theme values directly.

This separation supports the porting rule described in the project status: UI parity is delivered incrementally while preserving stable contracts between components.

**Section sources**
- [Cargo.toml:3-7](file://rust/Cargo.toml#L3-L7)
- [PORTING_STATUS.md:34-65](file://rust/PORTING_STATUS.md#L34-L65)

## Architecture Overview
At a high level, Nudge has four system boundaries:

```mermaid
graph TB
    subgraph "Client Boundary"
        WebUI["Leptos UI"]
        DesktopShell["Tauri 2 Desktop Shell"]
    end

    subgraph "Nudge Server Boundary"
        HTTPRouter["Axum HTTP Router"]
        AuthLayer["Authentication & Authorization"]
        MetadataEngine["Metadata Engine"]
        QueryRunner["Query Runner"]
        Workers["Background Workers"]
    end

    subgraph "Storage Boundary"
        Postgres["PostgreSQL"]
        Cache["Redis"]
        Storage["Local Disk or S3-compatible Files"]
    end

    ExternalSystem["External Systems"]

    WebUI --> HTTPRouter
    DesktopShell --> HTTPRouter
    HTTPRouter --> AuthLayer
    HTTPRouter --> MetadataEngine
    HTTPRouter --> QueryRunner
    HTTPRouter --> Workers
    QueryRunner --> Postgres
    MetadataEngine --> Postgres
    AuthLayer --> Cache
    Workers --> Postgres
    Workers --> Cache
    Workers --> Storage
    Workers --> ExternalSystem
```

**Diagram sources**
- [DECISIONS.md:5-12](file://rust/DECISIONS.md#L5-L12)
- [main.rs:18-85](file://rust/crates/server/src/main.rs#L18-L85)
- [README.md:80-160](file://README.md#L80-L160)

### System Boundaries
| Boundary | Responsibility | Protocol or Mechanism |
|---|---|---|
| Client | Renders UI, handles local state, commands, and navigation | WASM + Tauri |
| HTTP boundary | Entry point for GraphQL, REST, health checks, and static assets | Axum |
| Authentication boundary | Validates tokens, sessions, CSRF, SSO flows, API keys, impersonation | In-process Rust services |
| Data boundary | Converts metadata into durable SQL operations | sqlx via Postgres |
| Background boundary | Processes long-running tasks without blocking HTTP responses | Redis queues and in-process workers |
| File boundary | Uploads, validates, streams, and stores binary attachments | Local disk or S3-compatible driver |

### Tenant Isolation Model
Nudge uses a **workspace-per-schema** approach. All instance-wide configuration and identity live in the shared `core` schema, while every workspace’s records live in its own Postgres schema named after a base36-encoded workspace UUID prefixed by `workspace_`.

```mermaid
erDiagram
  CORE_SCHEMA {
    uuid id PK
    text name
    enum activation_status
    varchar database_schema
  }

  WORKSPACE_SCHEMA {
    uuid person_id PK
    uuid company_id PK
    text person_name
    text company_name
    jsonb custom_field
  }

  CORE_SCHEMA ||--o{ WORKSPACE_SCHEMA : "owns records"
```

**Diagram sources**
- [research/data-model.md:26-75](file://rust/research/data-model.md#L26-L75)

Data isolation works at the database layer because:
- Each workspace has its own schema.
- Standard objects create physical tables per workspace.
- Migration and seeding routines set or verify the workspace’s schema name.
- Queries target the active workspace schema instead of scanning all schemas.
- Cross-workspace access must go through explicit identity, membership, and permission mechanisms in the `core` schema.

This makes backup, audit, replication, and schema-level locking simpler than row-level tenancy, though it increases the number of schemas in a multi-workspace deployment.

**Section sources**
- [research/data-model.md:26-75](file://rust/research/data-model.md#L26-L75)

## Detailed Component Analysis

### Request Lifecycle
A typical authenticated data request traverses several internal gates before reaching Postgres.

```mermaid
sequenceDiagram
    participant Client as "Leptos UI or Tauri App"
    participant Server as "Axum HTTP Server"
    participant Auth as "Authentication"
    participant Perms as "Permissions"
    participant Meta as "Metadata Engine"
    participant Query as "Query Runner"
    participant DB as "PostgreSQL"

    Client->>Server: HTTP /graphql or /rest request
    Server->>Auth: Resolve bearer token, cookie, or API key
    Auth-->>Server: Identity and workspace context
    Server->>Perms: Validate operation against role/object/field policy
    Perms-->>Server: Allowed or denied
    Server->>Meta: Load workspace metadata when needed
    Meta-->>DB: Read object/field/view definitions
    DB-->>Meta: Metadata rows
    Meta-->>Server: Compiled model and schema
    Server->>Query: Compile filter/order/cursor/mutation
    Query->>DB: Execute parameterized SQL
    DB-->>Query: Record results
    Query-->>Server: Normalized response
    Server-->>Client: JSON result or error envelope
```

**Diagram sources**
- [main.rs:48-85](file://rust/crates/server/src/main.rs#L48-L85)
- [research/frontend-architecture.md:44-98](file://rust/research/frontend-architecture.md#L44-L98)

### Authentication and Tenancy Flow
The authentication subsystem produces an identity context used by authorization, metadata loading, record queries, and event publication. The documented capability includes:

- Password authentication and sign-up.
- ES256-signed JWTs.
- Session cookies stored securely with CSRF origin checks.
- API keys scoped to workspaces.
- Two-factor authentication.
- Email verification and password reset tokens.
- Workspace invitations.
- Impersonation.
- Social and enterprise identity providers.

For a workspace-aware request, authentication resolves the user and current workspace before any sensitive metadata or record data is loaded. If the request arrives with an agent token, higher layers reject it according to the intended API surface.

```mermaid
flowchart TD
    StartReq["Incoming request"] --> ExtractAuth["Extract authentication credential"]
    ExtractAuth --> AuthKind{"Credential type?"}
    AuthKind -->|Cookie/Bearer| CheckToken["Validate JWT/session/API key"]
    AuthKind -->|SSO exchange| ValidateExchange["Validate SSO exchange token"]
    CheckToken --> ResolveContext["Resolve identity and workspace context"]
    ValidateExchange --> ResolveContext
    ResolveContext --> PolicyCheck{"Policy permits this route?"}
    PolicyCheck -->|No| Deny["Return authorization error"]
    PolicyCheck -->|Yes| Next["Proceed to metadata/query layer"]
```

**Diagram sources**
- [main.rs:48-85](file://rust/crates/server/src/main.rs#L48-L85)
- [PORTING_STATUS.md:17-28](file://rust/PORTING_STATUS.md#L17-L28)

**Section sources**
- [PORTING_STATUS.md:17-28](file://rust/PORTING_STATUS.md#L17-L28)
- [research/frontend-architecture.md:44-98](file://rust/research/frontend-architecture.md#L44-L98)
- [DECISIONS.md:55-79](file://rust/DECISIONS.md#L55-L79)

### Metadata Engine and Schema Evolution
The metadata engine turns user-defined objects, fields, relations, indexes, options, and views into real PostgreSQL tables. This is where Nudge’s “live data model” property lives.

Important characteristics:
- It is driven by flat maps and builders representing fields, relations, options, indexes, and search fields.
- Standard objects are generated from the pinned Twenty 2.61.0 dump.
- Workspace schemas are created during workspace activation.
- Physical schema parity with the reference is verified through baseline dumps and comparison scripts.
- Migration DDL is append-only and never rewritten once executed.
- Deferred migration tasks are dispatched to prevent long-running schema changes from blocking HTTP requests.

```mermaid
flowchart TD
    UserChange["User changes data model or views"] --> BuildMetadata["Build metadata representation"]
    BuildMetadata --> GenerateDDL["Generate migration statements"]
    GenerateDDL --> QueueMigration["Queue deferred workspace migration"]
    QueueMigration --> Worker["Worker executes DDL safely"]
    Worker --> VerifyParity["Verify schema parity"]
    VerifyParity --> InvalidateCache["Invalidate metadata cache/version"]
    InvalidateCache --> Ready["Live schema available to queries"]
```

**Diagram sources**
- [research/data-model.md:26-75](file://rust/research/data-model.md#L26-L75)
- [MAP.md:64-104](file://rust/MAP.md#L64-L104)

**Section sources**
- [MAP.md:64-104](file://rust/MAP.md#L64-L104)
- [DECISIONS.md:31-37](file://rust/DECISIONS.md#L31-L37)
- [DECISIONS.md:49-62](file://rust/DECISIONS.md#L49-L62)
- [PORTING_STATUS.md:17-28](file://rust/PORTING_STATUS.md#L17-L28)

### Query Execution Pipeline
Nudge compiles client requests into typed SQL expressions. The pipeline includes filtering, ordering, cursors, joins, pagination, aggregation, grouping, creation, mutation, soft deletion, restoration, and upsert semantics.

```mermaid
flowchart TD
    ParseInput["Parse GraphQL or REST input"] --> NormalizeFilters["Normalize filters and comparators"]
    NormalizeFilters --> CompileOrder["Compile order and cursor"]
    CompileOrder --> ResolveShapes["Resolve table shape and columns"]
    ResolveShapes --> BuildSQL["Build parameterized SQL"]
    BuildSQL --> ApplyRLS["Apply row-level and permission constraints"]
    ApplyRLS --> Execute["Execute with sqlx"]
    Execute --> FormatResults["Format composites, relations, aggregates"]
    FormatResults --> ReturnResponse["Return normalized envelope"]
```

**Diagram sources**
- [MAP.md:104-199](file://rust/MAP.md#L104-L199)

Key constraints include:
- Page size defaults and caps.
- Keyset cursors derived from effective scan order.
- Automatic tie-breaking by primary key.
- Soft-delete visibility through `deletedAt`.
- Batched relation loading.
- Deterministic aggregate naming aligned with the reference server.

**Section sources**
- [MAP.md:104-199](file://rust/MAP.md#L104-L199)

### Real-Time Updates and Events
The server maintains an event system that decouples state-changing mutations from downstream subscribers. Real-time delivery is primarily handled by background workers, WebSocket-style channels, and server-sent event tools used by the frontend.

A typical mutation path publishes an event, which may enqueue email delivery, webhook dispatch, or workspace-scoped invalidation. Background consumers then perform irreversible work: calling external HTTP endpoints, sending SMTP mail, updating indexes, or broadcasting UI changes.

```mermaid
sequenceDiagram
    participant API as "GraphQL/REST Endpoint"
    participant Domain as "Domain Mutation"
    participant Events as "Event Publisher"
    participant Queue as "Redis Queue"
    participant Worker as "Background Worker"
    participant Target as "File Storage / External Service"

    API->>Domain: Create/Update/Delete record
    Domain->>Events: Publish domain event
    Events->>Queue: Enqueue async job
    Queue->>Worker: Lease job
    Worker->>Target: Deliver email, webhook, or write side effect
    Worker-->>Queue: Confirm or retry
```

**Diagram sources**
- [research/workers-workflows-integrations.md:1-36](file://rust/research/workers-workflows-integrations.md#L1-L36)
- [main.rs:28-72](file://rust/crates/server/src/main.rs#L28-L72)

#### Background Job Patterns
- Email delivery: Redis-backed durable queue with fenced worker leases, bounded retries, backoff, retention receipts, lease recovery, and graceful drain.
- Webhook delivery: Event-driven enqueuing with Redis-backed retry and distributed workers.
- Workspace migrations: Deferred, non-blocking DDL tasks executed by a dedicated worker.

**Section sources**
- [PORTING_STATUS.md:50-65](file://rust/PORTING_STATUS.md#L50-L65)
- [main.rs:28-72](file://rust/crates/server/src/main.rs#L28-L72)
- [research/workers-workflows-integrations.md:1-36](file://rust/research/workers-workflows-integrations.md#L1-L36)

### Error Handling Strategy
Errors in Nudge have layered boundaries:

| Layer | Behavior |
|---|---|
| Configuration | Startup fails early with a descriptive context |
| Infrastructure connection | Fails fast if PostgreSQL or Redis cannot connect |
| Migration | Stops startup until the core schema is applied |
| Authentication | Returns structured authorization failures rather than leaking internals |
| Permissions | Blocks unauthorized object, field, or operation access |
| Query compilation | Maps invalid inputs to explicit domain codes |
| Persistence | Wraps SQL errors with actionable context |
| Shutdown | Drains background jobs before exiting |

This keeps interactive errors useful while protecting operational safety through fail-fast initialization, explicit permission denials, and controlled worker drain.

**Section sources**
- [main.rs:12-85](file://rust/crates/server/src/main.rs#L12-L85)

## Dependency Analysis

### Workspace Module Dependencies
```mermaid
graph LR
    Core["nudge-core"]
    Server["nudge-server"]
    FrontUI["front-ui"]
    FrontCore["front-core"]
    FrontApp["front-app"]

    Core <-- "crate dependency" --> Server
    FrontApp --> FrontCore
    FrontApp --> FrontUI
    FrontCore --> FrontUI
```

**Diagram sources**
- [Cargo.toml:1-7](file://rust/Cargo.toml#L1-L7)

The server does not depend on frontend crates, and frontend crates do not depend on `nudge-server`. This preserves the deployment rule that the desktop app and the web UI are thin clients communicating with a standalone backend over HTTP.

### Database and Cache Relationships
```mermaid
graph TD
    Server["nudge-server"]
    CoreSchema["PostgreSQL `core` schema"]
    WorkspaceSchemas["PostgreSQL `workspace_*` schemas"]
    Redis["Redis"]
    Files["Local or S3 File Storage"]

    Server --> CoreSchema
    Server --> WorkspaceSchemas
    Server --> Redis
    Server --> Files
```

**Diagram sources**
- [main.rs:18-35](file://rust/crates/server/src/main.rs#L18-L35)
- [research/data-model.md:26-75](file://rust/research/data-model.md#L26-L75)

### Operational Process Boundaries
| Process | Responsibility | External dependency |
|---|---|---|
| Nudge server process | HTTP routing, auth, metadata, queries, permissions | PostgreSQL, Redis, optional external file provider |
| Email delivery worker | Sends transactional mail | Redis, SMTP |
| Webhook dispatcher | Dispatches signed record events | Redis, outbound HTTPS |
| Workspace migration worker | Applies deferred DDL | PostgreSQL |
| Tauri desktop application | Hosts Leptos bundle | Nudge server URL |
| Browser application | Loads static assets and calls server APIs | Nudge server or CDN |

**Section sources**
- [main.rs:18-85](file://rust/crates/server/src/main.rs#L18-L85)
- [DECISIONS.md:7-12](file://rust/DECISIONS.md#L7-L12)

## Performance Considerations
The performance guidance emphasizes release builds, measurable baselines, and specific measurement areas rather than assumed optimizations.

Backend concerns include throughput, latency percentiles, CPU, memory, database time, pool saturation, query plan inspection, and background queue latency. Frontend concerns include WASM size, initialization time, long-list render count, main-thread long tasks, redundant network requests, and frame timing.

Two documented concerns deserve attention:

1. **Overlay listeners and portal containers**: Dialog and Popover install window/document listeners per instance. Optimizations should be measured, not assumed safe.
2. **Record metadata fetching**: The current index/show pages historically made multiple authenticated requests for object, view, and field metadata. Any caching or request consolidation must preserve correctness across workspace refresh and metadata invalidation.

```mermaid
flowchart TD
    Measure["Measure release build"] --> BackendMetrics["Throughput, p50/p95/p99, CPU, RSS, DB time"]
    Measure --> QueueLatency["Queue latency and worker throughput"]
    Measure --> FESize["WASM size and initialization time"]
    Measure --> FEMetrics["Long tasks, frame timing, memory growth"]
    BackendMetrics --> Optimize["Identify optimization candidates"]
    QueueLatency --> Optimize
    FESize --> Optimize
    FEMetrics --> Optimize
    Optimize --> Validate["Re-measure and compare"]
```

**Diagram sources**
- [performance.md:3-38](file://rust/performance.md#L3-L38)
- [performance.md:39-59](file://rust/performance.md#L39-L59)

[No additional section sources beyond those already cited above]

## Scalability and Deployment Topology
Nudge’s current deployment topology favors simplicity:

```mermaid
graph TB
    Proxy["Reverse proxy or ingress"]
    Server["Nudge server process"]
    Postgres["PostgreSQL 16"]
    Redis["Redis 7"]
    Storage["File storage"]

    Proxy --> Server
    Server --> Postgres
    Server --> Redis
    Server --> Storage
```

**Diagram sources**
- [DECISIONS.md:5-12](file://rust/DECISIONS.md#L5-L12)
- [README.md:80-160](file://README.md#L80-L160)
- [docker-compose.yml](file://rust/infra/docker-compose.yml)

### Horizontal Scaling Considerations
Because each workspace owns its PostgreSQL schema, horizontal scaling must account for two different workload patterns:

| Workload | Scaling implication |
|---|---|
| HTTP requests | Stateless server processes can scale out behind a reverse proxy |
| PostgreSQL | Must handle many schemas and concurrent workspace queries |
| Redis cache | Single-source-of-truth for short-lived state and worker coordination |
| File storage | Shared filesystem or distributed S3-compatible storage |
| Background workers | Multiple workers can share Redis queues, but job handlers must be idempotent where required |

### Vertical vs Horizontal Trade-offs
Nudge is optimized for small deployments with a single server process, which matches its stated design: it should fit on modest hardware, start quickly, and use memory efficiently. Vertical scaling often improves PostgreSQL performance first because tenant data is partitioned by schema rather than by sharding key.

### Infrastructure Dependencies
| Dependency | Required version or capability | Primary use |
|---|---:|---|
| PostgreSQL | 16 | Metadata, identity, workspace-record data |
| Redis | 7 | Cache, sessions, background queues, worker coordination |
| SMTP | Configurable | Transactional email delivery |
| HTTP-capable endpoint | Outbound HTTPS | Webhook delivery and integrations |
| Local disk or S3-compatible storage | Vendor-provided | File uploads and attachments |

The quick-start instructions expose environment variables for PostgreSQL, Redis, and the application secret. Production deployments should derive secrets from a secrets manager and place the service behind TLS-terminating infrastructure.

**Section sources**
- [README.md:94-115](file://README.md#L94-L115)
- [DECISIONS.md:5-12](file://rust/DECISIONS.md#L5-L12)
- [docker-compose.yml](file://rust/infra/docker-compose.yml)

## Troubleshooting Guide

### Startup Failures
If the server cannot start, check the ordered startup sequence:

| Symptom | Likely cause | Action |
|---|---|---|
| Missing configuration | Environment variable not set | Verify application config source |
| Cannot connect to database | Wrong URL, missing credentials, or unavailable PostgreSQL | Inspect connection logs and ensure PostgreSQL is running |
| Cannot connect to Redis | Wrong URL, no Redis, or firewall issue | Ensure Redis is reachable |
| Migration failure | Partially migrated core schema or incompatible baseline | Restore or recreate the configured database and rerun migrations |
| Worker installed but failing later | Background task misconfiguration or downstream service down | Inspect email/webhook/migration logs |

### Authentication and Session Problems
Common issues include:
- Invalid or expired JWT.
- Session cookie rejected due to mismatched origin or path attributes.
- CSRF validation failing when requests originate from an unexpected header or site.
- API key revoked but still cached or presented.
- SSO state expired in Redis because the identity provider redirect took longer than the allowed window.

Verify token validity, session existence, CSRF headers, and SSO session TTLs.

### Workspace Schema Issues
Workspace lifecycle problems typically occur around schema creation, activation, or migration:
- Workspace schema name mismatch.
- Deferred workspace migration stalled or failed.
- Standard-object seed data not present.
- Permission tables or enrichment columns absent.

Confirm the workspace activation state, inspect queued migration workers, and validate schema names.

### Query and Performance Regression
When a record list becomes slow:
1. Verify whether the request passes through the new query runner.
2. Measure database time and EXPLAIN output for the affected query.
3. Inspect table shape resolution and composite column expansion.
4. Check whether metadata was refetched unnecessarily.
5. Review pagination limits and nested relation depth.

Frontend regression symptoms typically include:
- Large WASM bundles.
- Long initialization after Tauri launch.
- Layout shifts or frame drops on menus and dialogs.
- Excessive DOM nodes in large record lists.
- Duplicate API calls after navigation.

**Section sources**
- [main.rs:12-85](file://rust/crates/server/src/main.rs#L12-L85)
- [PORTING_STATUS.md:34-65](file://rust/PORTING_STATUS.md#L34-L65)
- [performance.md:3-59](file://rust/performance.md#L3-L59)

## Conclusion
Nudge’s architecture is intentionally layered and portable:

- A Rust workspace cleanly separates shared primitives, the backend server, and frontend crates.
- An Axum server exposes HTTP, GraphQL, and REST entry points backed by Postgres and Redis.
- Tenant isolation uses one PostgreSQL schema per workspace plus a shared metadata schema.
- The Leptos frontend is independent of the server and runs in browsers or the Tauri desktop shell.
- Background workers offload emails, webhooks, and schema evolution.
- Compatibility with the Twenty 2.61.0 data model and API surface constrains design choices and reduces migration risk.

The most important operational properties remain simple: one server binary, PostgreSQL, Redis, and optionally an email and file-storage backend. Scalability comes from more server instances behind a proxy and vertical capacity for Postgres, rather than a complex distributed orchestration layer. Future waves extend automation, workflows, AI agents, and the frontend product surface while preserving the established boundary between client, API, metadata, persistence, and background systems.

[No sources needed since this section summarizes without analyzing specific files]