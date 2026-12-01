# Backend Architecture

<cite>
**Referenced Files in This Document**   
- [README.md](file://README.md)
- [rust/Cargo.toml](file://rust/Cargo.toml)
- [server main entry](file://rust/crates/server/src/main.rs)
- [application state](file://rust/crates/server/src/state.rs)
- [HTTP router and frontend fallback](file://rust/crates/server/src/routes/mod.rs)
- [authentication context extractor](file://rust/crates/server/src/auth/middleware.rs)
- [CSRF middleware](file://rust/crates/server/src/auth/csrf.rs)
- [session management](file://rust/crates/server/src/auth/session.rs)
- [JWT signing and verification](file://rust/crates/server/src/auth/jwt_service.rs)
- [workspace lifecycle and subdomain routing](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [events module facade](file://rust/crates/server/src/events.rs)
- [event stream registry](file://rust/crates/server/src/events/registry.rs)
- [query entry modules](file://rust/crates/server/src/query/entry/mod.rs)
- [query runner schema model](file://rust/crates/server/src/query/runner/base.rs)
- [metadata flat-map cache](file://rust/crates/server/src/metadata/cache.rs)
- [permissions layer and cache](file://rust/crates/server/src/permissions/mod.rs)
- [email module](file://rust/crates/server/src/email/mod.rs)
- [email worker](file://rust/crates/server/src/email/worker.rs)
- [webhook module](file://rust/crates/server/src/webhook/mod.rs)
- [webhook dispatcher](file://rust/crates/server/src/webhook/dispatch.rs)
- [file storage abstraction](file://rust/crates/server/src/file/storage.rs)
- [file download and signed URLs](file://rust/crates/server/src/file/mod.rs)
- [server configuration](file://rust/crates/core/src/config.rs)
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
This document describes the architecture of Nudge’s Rust backend server. The server is an Axum-based application running on Tokio, backed by Postgres and Redis. Its responsibilities include request routing, authentication, CSRF protection, workspace isolation, metadata-driven record queries via GraphQL and REST, webhooks, email delivery, file storage, event publishing, background workers, and multi-process caching and queueing through Redis.

At a high level, incoming HTTP requests pass through Axum middleware such as CSRF validation and cookie session handling, then delegate to workspace-scoped business logic layers that operate against isolated per-workspace Postgres schemas. Background workers use Redis for job claiming, while the application retains per-process caches for metadata and permission sets.

The repository README identifies the runtime stack as `axum`, `tokio`, and `sqlx`, and confirms multi-workspace schema-per-tenant isolation with a shared core schema for global metadata. Workspace migration scripts are verified deterministically.

**Section sources**
- [README.md:60-110](file://README.md#L60-L110)
- [rust/Cargo.toml:1-20](file://rust/Cargo.toml#L1-L20)
- [server main entry:7-71](file://rust/crates/server/src/main.rs#L7-L71)

## Project Structure
Nudge is organized as a Cargo workspace. The production server lives in `crates/server`, while shared primitives live in `crates/core`. Frontend assets and their Rust client code are kept under `crates/front-app`, `crates/front-core`, and `crates/front-ui`, but this document focuses on the backend.

| Area | Responsibility |
|---|---|
| `main.rs` | Process bootstrap, tracing setup, connection initialization, migration execution, background worker installation, route assembly, server startup, graceful shutdown |
| `state.rs` | Shared application state containing database pools, Redis clients, JWT service, signing keys, caches, and event stream registry |
| `routes/mod.rs` | Top-level Axum router, nested API routes, health endpoint, compression, fallback to static frontend assets |
| `auth/` | Authentication middleware, sessions, CSRF, JWT, API keys, signing keys, SSO, two-factor, workspace lifecycle |
| `metadata/` | Metadata engine, builders, flat workspace maps, caching, validation, and API surface |
| `permissions/` | Permissions kernel, loaders, model types, LRU cache, row-level access enforcement |
| `query/` | Query compilation, filtering, ordering, runners, and GraphQL/REST entry points |
| `email/` | Email driver configuration, queue integration, sender implementation, templates, and polling worker |
| `webhook/` | Webhook subscriptions, matching, payload preparation, rate limiting, sender, and dispatcher |
| `file/` | File drivers (local and S3), upload handling, folder model, MIME type and path validation, signed URL generation |
| `workspace_migrations/` | Per-workspace DDL and column-type migration processing |
| `events/` | Event stream registry, payload models, ACL, clock abstraction, and gate abstractions |

```mermaid
graph TB
    Client["Client or Tauri Desktop"]
    Http["Axum Router"]
    AuthMw["Authentication Middleware<br/>Authorization & Session Resolution"]
    CsrfMw["CSRF Origin Check"]
    ApiRoutes["Workspace APIs<br/>(/metadata, /graphql, /rest)"]
    State["AppState<br/>Postgres pool, Redis, JWT, Caches"]
    Postgres["Postgres<br/>core schema + per-workspace schemas"]
    Redis["Redis<br/>Sessions, queues, shared state"]
    Workers["Background Workers<br/>Email, Webhooks, Migrations, Uploads"]
    Files["File Storage<br/>Local or S3 Drivers"]

    Client --> Http
    Http --> CsrfMw
    CsrfMw --> AuthMw
    AuthMw --> ApiRoutes
    ApiRoutes --> State
    State --> Postgres
    State --> Redis
    State --> Workers
    ApiRoutes --> Files
    Workers --> Files
```

**Diagram sources**
- [server main entry:7-71](file://rust/crates/server/src/main.rs#L7-L71)
- [HTTP router and frontend fallback:22-59](file://rust/crates/server/src/routes/mod.rs#L22-L59)
- [authentication context extractor:12-37](file://rust/crates/server/src/auth/middleware.rs#L12-L37)
- [application state:9-36](file://rust/crates/server/src/state.rs#L9-L36)

**Section sources**
- [rust/Cargo.toml:1-20](file://rust/Cargo.toml#L1-L20)
- [server main entry:1-108](file://rust/crates/server/src/main.rs#L1-L108)

## Core Components
The server builds one `Router` around a single shared `AppState`. Startup performs four major phases:

1. Load configuration from environment variables through `nudge_core::Config`.
2. Connect to Postgres and Redis.
3. Run core database migrations.
4. Install background workers, spawn cleanup loops, register webhook dispatchers, then start the HTTP listener.

`AppState` centralizes long-lived dependencies:

| Field | Purpose |
|---|---|
| `config` | Server and runtime settings loaded from environment |
| `core_pool` | Primary Postgres connection pool; connections default search path to `core, public` |
| `redis` | Redis client used for sessions, queues, caches, and distributed state |
| `signing_keys` | Rotating ES256 signing key manager loaded from the database |
| `jwt` | Stateless token signer and verifier |
| `metadata_cache` | In-process cache of flat workspace metadata maps |
| `permission_cache` | LRU permission set cache keyed by workspace and version |
| `event_streams` | In-process channel registry for event-stream subscribers |

The Postgres pool initializes each connection with `SET search_path TO core, public`. Workspace schema isolation is enforced at a higher level: workspace-specific query and metadata paths target per-workspace schemas while keeping global metadata in the shared core schema.

**Section sources**
- [server configuration:13-128](file://rust/crates/core/src/config.rs#L13-L128)
- [application state:9-71](file://rust/crates/server/src/state.rs#L9-L71)
- [server main entry:24-71](file://rust/crates/server/src/main.rs#L24-L71)

## Architecture Overview

```mermaid
sequenceDiagram
    participant Client as "HTTP Client"
    participant Router as "Axum Router"
    participant Csrf as "CSRF Middleware"
    participant Auth as "Auth Context Extractor"
    participant Handler as "Business Logic Handler"
    participant State as "AppState"
    participant DB as "Postgres"
    participant Red as "Redis"
    participant Worker as "Background Workers"

    Client->>Router: "HTTP Request"
    Router->>Csrf: "Validate method and origin"
    alt Safe method or bearer token
        Csrf-->>Router: "Allow request"
    else Cookie-authenticated mutation
        Csrf->>Router: "Reject with 403 if origin mismatch"
    end
    Router->>Auth: "Resolve Authorization header or session cookie"
    Auth->>State: "Verify JWT or resolve session"
    State->>Red: "Read session or validate API key"
    Red-->>State: "Session / key data"
    State->>DB: "Query core or workspace schema"
    DB-->>State: "Record data"
    Auth-->>Handler: "Authenticated identity"
    Handler->>Worker: "Publish events or enqueue jobs"
    Worker->>Red: "Claim queue item"
    Red-->>Worker: "Job claim result"
    Handler-->>Client: "Response"
```

**Diagram sources**
- [CSRF middleware:17-65](file://rust/crates/server/src/auth/csrf.rs#L17-L65)
- [authentication context extractor:73-150](file://rust/crates/server/src/auth/middleware.rs#L73-L150)
- [session management:19-120](file://rust/crates/server/src/auth/session.rs#L19-L120)
- [email worker:47-200](file://rust/crates/server/src/email/worker.rs#L47-L200)
- [webhook dispatcher:1-120](file://rust/crates/server/src/webhook/dispatch.rs#L1-L120)

The HTTP request flow has two important axes:

- **Security axis:** CSRF first guards cookie-mutating requests, then the auth extractor resolves either a Bearer token or a signed session cookie into an `AuthContext`.
- **Workspace isolation axis:** Handlers use workspace-scoped queries through the metadata and query layers rather than touching arbitrary SQL directly.

**Section sources**
- [HTTP router and frontend fallback:22-59](file://rust/crates/server/src/routes/mod.rs#L22-L59)
- [authentication context extractor:73-150](file://rust/crates/server/src/auth/middleware.rs#L73-L150)

## Detailed Component Analysis

### Axum HTTP Pipeline and Middleware
The top-level router wires the health endpoint, authentication routes, workspace metadata API, GraphQL, REST, file serving, frontend asset fallback, compression, and CSRF protection.

Important characteristics:

- `/healthz` provides readiness checking.
- `/metadata`, `/graphql`, and `/rest` are mounted under a common path prefix.
- File endpoints are merged under `/file` after the authenticated routes.
- A fallback serves built frontend assets from disk when no route matches, applying content types and safe path traversal checks.
- Compression layer enables Brotli and Gzip for enabled responses.
- The CSRF middleware is attached early so that all subsequent routes benefit from its protection.

```mermaid
flowchart TD
    Request["Incoming Request"] --> Routes["Router Layer"]
    Routes --> Health["/healthz"]
    Routes --> AuthRoutes["Auth Routes"]
    Routes --> Meta["/metadata/*"]
    Routes --> Graphql["/graphql/*"]
    Routes --> Rest["/rest/*"]
    Routes --> FileRoutes["/file/*"]
    Routes --> Csrf["CSRF Middleware"]
    Csrf --> Fallback["Static Asset Fallback"]
```

**Diagram sources**
- [HTTP router and frontend fallback:22-59](file://rust/crates/server/src/routes/mod.rs#L22-L59)

**Section sources**
- [HTTP router and frontend fallback:10-150](file://rust/crates/server/src/routes/mod.rs#L10-L150)

#### CSRF Protection
The CSRF middleware allows safe GET, HEAD, and OPTIONS methods without further checks. Requests carrying a non-empty Bearer token also bypass the browser-cookie-origin check. For cookie-authenticated requests, the handler validates that an allowed Origin header is present. Otherwise it returns 403.

This design protects cross-site request forgery against browser-based clients using session cookies while preserving API-key and bearer-token workflows that already authenticate through headers.

```mermaid
flowchart TD
    Start["Start CSRF Check"] --> Method{"Is GET, HEAD, or OPTIONS?"}
    Method -->|Yes| Allow["Skip check"]
    Method -->|No| Bearer{"Has non-empty Bearer header?"}
    Bearer -->|Yes| Allow
    Bearer -->|No| Cookie{"Has session cookie?"}
    Cookie -->|No| Allow
    Cookie -->|Yes| Origin{"Origin is allowed?"}
    Origin -->|Yes| Allow
    Origin -->|No| Deny["Return 403 CSRF_ORIGIN_MISMATCH"]
```

**Diagram sources**
- [CSRF middleware:10-65](file://rust/crates/server/src/auth/csrf.rs#L10-L65)

**Section sources**
- [CSRF middleware:10-99](file://rust/crates/server/src/auth/csrf.rs#L10-L99)

#### Authentication Context
The `AuthContext` extractor parses authorization-bearing credentials into a normalized context suitable for downstream handlers. It supports:

- Bearer JWTs validated by the shared `JwtService`.
- Session tokens embedded in a cookie extracted from headers.
- Different token types, including access, refresh, workspace-agnostic, login, API key, playground, file, and file-upload tokens.
- Identity fields such as user ID, workspace ID, user workspace membership, API key identifier, agent identifier, provider name, and impersonation flag.

Bearer session tokens are explicitly rejected because session identifiers must come from the cookie. API key tokens are additionally validated in persistent storage before being accepted.

```mermaid
classDiagram
    class JwtService {
        +sign(claims, token_type, expires_in_secs, jwt_id) string
        +verify(token) Value
        +verify_typed(token, expected) Value
    }

    class SigningKeyManager {
        +current_key() Key
        +public_key_for_kid(kid) Pem
    }

    class AuthContext {
        +token_type TokenType
        +user_id Option<Uuid>
        +workspace_id Option<Uuid>
        +user_workspace_id Option<Uuid>
        +api_key_id Option<Uuid>
        +agent_id Option<Uuid>
        +is_impersonating bool
    }

    class AppState {
        +core_pool PgPool
        +redis Client
        +jwt JwtService
        +signing_keys SigningKeyManager
    }

    JwtService --> SigningKeyManager : "uses"
    AuthContext <-- AppState : "extracted with"
```

**Diagram sources**
- [authentication context extractor:12-150](file://rust/crates/server/src/auth/middleware.rs#L12-L150)
- [JWT signing and verification:18-115](file://rust/crates/server/src/auth/jwt_service.rs#L18-L115)
- [application state:9-36](file://rust/crates/server/src/state.rs#L9-L36)

**Section sources**
- [authentication context extractor:12-150](file://rust/crates/server/src/auth/middleware.rs#L12-L150)
- [JWT signing and verification:18-115](file://rust/crates/server/src/auth/jwt_service.rs#L18-L115)

### Authentication, Sessions, and Workspace Lifecycle
Authentication integrates three cooperating subsystems:

1. **JWT service** signs and verifies JSON Web Tokens using an ES256 key identified by `kid`. Tokens carry a `type` claim parsed into a strongly typed enum. Expiration enforcement is configurable through explicit verification helpers.
2. **Session management** stores long-lived sessions using hashed tokens with scoped claims. It handles sign-in, token rotation, renewal, revocation, impersonation scopes, cookie-safe names, idle timeouts, cleanup, and session persistence across the core database.
3. **Workspace lifecycle** manages workspace activation, subdomain resolution, role creation, invitations, impersonation policies, and related server-to-workspace boundaries.

The workflow begins in the auth extractor and can branch depending on whether a bearer token or a cookie session is present. For cookie-authenticated flows, the session middleware later ensures that mutating requests carry an allowed origin.

```mermaid
sequenceDiagram
    participant Client as "Browser"
    participant Csrf as "CSRF Middleware"
    participant Session as "Session Manager"
    participant Jwt as "JWT Service"
    participant CoreDb as "Core Database"

    Client->>Csrf: "Mutating request with cookie"
    Csrf->>Csrf: "Validate Origin against allowed list"
    Csrf->>Session: "Extract and resolve session cookie"
    Session->>CoreDb: "Find active unrevoked session"
    CoreDb-->>Session: "Session row"
    Session-->>Csrf: "Resolved session payload"
    Csrf-->>Client: "Proceed or reject"
```

**Diagram sources**
- [CSRF middleware:17-65](file://rust/crates/server/src/auth/csrf.rs#L17-L65)
- [session management:19-120](file://rust/crates/server/src/auth/session.rs#L19-L120)

Workspace lifecycle extends beyond authentication: it is responsible for creating per-workspace Postgres schemas, installing roles, assigning initial permissions, generating subdomains, and managing state transitions such as activation and suspension.

**Section sources**
- [JWT signing and verification:18-115](file://rust/crates/server/src/auth/jwt_service.rs#L18-L115)
- [session management:19-120](file://rust/crates/server/src/auth/session.rs#L19-L120)
- [workspace lifecycle and subdomain routing:14-60](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L14-L60)

### Schema Isolation and Workspace Lifecycle Management
Nudge uses schema-per-workspace isolation. Global server-wide metadata lives in the shared `core` schema, while workspace records and their runtime-defined objects live in a separate PostgreSQL schema per tenant. The Postgres pool configures connections with `search_path TO core, public`, ensuring that global queries remain predictable. Workspace-aware parts of the metadata and query layers then construct SQL targeting workspace-specific schema locations.

Startup runs core schema migrations before mounting routes or starting the HTTP server. This means the core database structure is prepared before workspace or metadata operations occur.

Key aspects:

| Aspect | Behavior |
|---|---|
| Core migrations | Executed once at process startup |
| Connection schema | Connections use `core, public` as the default search path |
| Workspace isolation | Workspace object tables, fields, views, and indexes live under a workspace-specific Postgres schema |
| Workspace lifecycle | Activation, subdomain assignment, initial roles, and policy control happen under workspace-oriented handlers |
| Metadata loading | Workspace metadata is read from Postgres and cached in-process |

```mermaid
flowchart TD
    Startup["Process Startup"] --> Migrate["Run Core Migrations"]
    Migrate --> Connect["Connect to Postgres + Redis"]
    Connect --> Mount["Mount Routes"]
    Mount --> Isolate["Workspace Queries Target Workspace Schema"]
    Isolate --> Cache["Cache Flat Metadata Maps"]
    Cache --> Query["GraphQL / REST Run Against Cached Model"]
```

**Diagram sources**
- [server main entry:24-55](file://rust/crates/server/src/main.rs#L24-L55)
- [application state:26-44](file://rust/crates/server/src/state.rs#L26-L44)
- [metadata flat-map cache:13-45](file://rust/crates/server/src/metadata/cache.rs#L13-L45)

**Section sources**
- [server main entry:24-55](file://rust/crates/server/src/main.rs#L24-L55)
- [application state:26-44](file://rust/crates/server/src/state.rs#L26-L44)
- [workspace lifecycle and subdomain routing:14-60](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L14-L60)

### Metadata Engine
The metadata engine turns runtime user definitions—objects, fields, options, relations, searches, and indices—into Postgres schema structures. At runtime, these definitions are flattened into workspace-wide metadata maps. The server loads them from the database and stores them in an in-process `WorkspaceFlatMapsCache` keyed by workspace ID.

Operations include:

- Loading flat workspace maps.
- Storing computed map snapshots.
- Peeking at cached maps.
- Invalidating single workspace maps.
- Invalidating all maps.
- Converting flat workspace maps into universal identifier mappings for applications.

The cache avoids repeated database load cycles during normal operation, making query compilation faster.

**Section sources**
- [metadata flat-map cache:9-107](file://rust/crates/server/src/metadata/cache.rs#L9-L107)

### Permissions System
The permissions layer separates the permission model from its storage and caching. Its responsibilities include:

- Loading workspace permission sets.
- Validating operations against object, field, and row-level rules.
- Providing helper functions for current-user workspace permissions and per-role record access.
- Maintaining an LRU-backed in-process `PermissionCache`.

The permission cache is bounded by capacity, uses a version counter per workspace, and invalidates entries coherently when workspace metadata changes.

```mermaid
classDiagram
    class PermissionCache {
        +version(workspace_id) u64
        +get(key) Option<WorkspacePermissionSet>
        +insert(key, value) void
        +invalidate_workspace(workspace_id) void
    }

    class WorkspacePermissionSet {
        <<model>>
    }

    class RoleRecordsPermissions {
        <<data>>
    }

    PermissionCache --> WorkspacePermissionSet : "stores"
    PermissionCache --> RoleRecordsPermissions : "contains"
```

**Diagram sources**
- [permissions layer and cache:38-108](file://rust/crates/server/src/permissions/mod.rs#L38-L108)

**Section sources**
- [permissions layer and cache:10-124](file://rust/crates/server/src/permissions/mod.rs#L10-L124)

### Query Execution
Query execution is exposed through GraphQL and REST entry points. The query module includes filtering, ordering, cursors, repositories, and multiple runners for aggregation, mutations, group-by, search, position updates, duplicates, snapshots, and relation traversal.

A central `RunnerSchema` builds an in-memory representation of workspace objects, fields, unique constraints, and table shapes from flattened metadata. The query runners then compile filters and execute SQL against the correct workspace schema, optionally masked by permission policies.

Key constants indicate limits and concurrency bounds, including maximum returned records, page size, nested relation concurrency, and query complexity thresholds.

**Section sources**
- [query entry modules:1-4](file://rust/crates/server/src/query/entry/mod.rs#L1-L4)
- [query runner schema model:14-95](file://rust/crates/server/src/query/runner/base.rs#L14-L95)

### Background Jobs, Events, and Redis Integration
Nudge uses background workers for work that should not block request handling. On startup, the server installs email and webhook dispatchers, spawns session cleanup and upload cleanup loops, and launches a deferred workspace migration worker.

Workers share durable state and coordination through Redis:

- **Email worker** acquires a lease from Redis, polls the email queue, periodically prunes expired entries, and shuts down gracefully.
- **Webhook dispatcher** transforms events into deliveries, computes deduplicated delivery IDs, and serializes payloads for outbound webhook calls.
- **Event stream registry** maintains in-process channels for subscribers bound to workspace identities, pruning stale streams based on time.

```mermaid
graph TB
    App["Application Process"]
    Redis["Redis"]
    EmailQ["Email Queue"]
    EmailW["Email Worker"]
    EventPub["Events Publisher"]
    HookQueue["Webhook Job Queue"]
    HookW["Webhook Dispatcher"]

    App --> EmailW
    App --> HookW
    App --> EventPub
    EmailW --> Redis
    HookW --> Redis
    EventPub --> HookQueue
    HookQueue --> HookW
```

**Diagram sources**
- [server main entry:37-71](file://rust/crates/server/src/main.rs#L37-L71)
- [email worker:47-200](file://rust/crates/server/src/email/worker.rs#L47-L200)
- [webhook dispatcher:1-120](file://rust/crates/server/src/webhook/dispatch.rs#L1-L120)
- [event stream registry:88-140](file://rust/crates/server/src/events/registry.rs#L88-L140)

**Section sources**
- [email module:6-11](file://rust/crates/server/src/email/mod.rs#L6-L11)
- [email worker:47-200](file://rust/crates/server/src/email/worker.rs#L47-L200)
- [webhook module:5-12](file://rust/crates/server/src/webhook/mod.rs#L5-L12)
- [webhook dispatcher:1-120](file://rust/crates/server/src/webhook/dispatch.rs#L1-L120)
- [events module facade:1-13](file://rust/crates/server/src/events.rs#L1-L13)
- [event stream registry:88-140](file://rust/crates/server/src/events/registry.rs#L88-L140)

### File Storage
File storage uses a driver interface with two implementations: local filesystem and S3-compatible storage. The public abstraction accepts validated file paths and delegates I/O operations to the underlying driver while returning structured error variants.

The file router exposes a secure download route protected by a typed JWT containing workspace and file identifiers. It also supports presigned upload/download URLs through the S3 driver where available.

```mermaid
classDiagram
    class StoredFile {
        +size u64
        +checksum Option<String>
    }

    class FileLocation {
        +workspace_id Uuid
        +application_universal_identifier Uuid
        +folder FileFolder
    }

    class RawDriver {
        <<enum>>
    }

    class LocalDriver
    class S3Driver
    class ValidatedDriver {
        +start_write(file_path, content_type) Writer
        +metadata(file_path) Option<StoredFile>
        +read_prefix(file_path, byte_count) Vec<u8>
        +open_read(file_path, start, length) Body
        +rename(from, to, checksum) Result
        +delete(file_path) Result
        +presigned_upload_url(path, ...) Option<String>
        +presigned_download_url(path, ...) Option<String>
    }

    class Writer {
        +write(chunk) Result
        +finish() Result
    }

    RawDriver <|-- LocalDriver
    RawDriver <|-- S3Driver
    ValidatedDriver --> RawDriver : "wraps"
    Writer <|-- LocalWriter
    Writer <|-- S3Writer
```

**Diagram sources**
- [file storage abstraction:11-120](file://rust/crates/server/src/file/storage.rs#L11-L120)

File URL safety is reinforced through signature checks on downloads, rejecting missing, expired, malformed, or workspace-mismatched tokens.

**Section sources**
- [file storage abstraction:11-200](file://rust/crates/server/src/file/storage.rs#L11-L200)
- [file download and signed URLs:36-185](file://rust/crates/server/src/file/mod.rs#L36-L185)

### Configuration and Environment
Configuration is environment-driven. Required values include the Postgres database URL, Redis URL, and application secret. Optional configuration controls token lifetimes, session timeout behavior, cookie SameSite policy, allowed origins, cloudflare geolocation toggles, workspace DDL locking, search fallback timeout, icon request allowlist, file token lifetime, and local storage path.

The release profile is tuned for small binary size with Link-Time Optimization enabled, whereas the server package itself uses aggressive optimization.

**Section sources**
- [server configuration:13-128](file://rust/crates/core/src/config.rs#L13-L128)
- [rust/Cargo.toml:43-69](file://rust/Cargo.toml#L43-L69)

## Dependency Analysis

```mermaid
graph LR
    Main["main.rs"] --> State["state.rs"]
    Main --> Routes["routes/mod.rs"]
    Main --> Email["email/mod.rs"]
    Main --> Webhook["webhook/mod.rs"]
    Routes --> Csrf["auth/csrf.rs"]
    Routes --> AuthMiddleware["auth/middleware.rs"]
    AuthMiddleware --> Jwt["auth/jwt_service.rs"]
    State --> Jwt
    State --> PermCache["permissions/mod.rs"]
    State --> MetaCache["metadata/cache.rs"]
    State --> Events["events/registry.rs"]
    Email --> Redis["Redis"]
    Webhook --> Redis
    State --> Postgres["Postgres"]
```

**Diagram sources**
- [server main entry:1-71](file://rust/crates/server/src/main.rs#L1-L71)
- [application state:9-71](file://rust/crates/server/src/state.rs#L9-L71)
- [HTTP router and frontend fallback:22-59](file://rust/crates/server/src/routes/mod.rs#L22-L59)

Dependencies follow a layered pattern:

- Entry point owns startup and lifecycle.
- Route layer owns request composition and response formatting.
- Authentication and security layers own identity resolution and request safety.
- Business logic owns workspace-scoped operations against Postgres and Redis.
- Background workers coordinate through Redis.
- Caches sit in memory inside `AppState` to reduce repeated lookups.

There are no obvious circular imports visible in the analyzed files. Module cohesion is high within feature directories such as `auth`, `email`, `webhook`, `file`, `metadata`, `permissions`, and `query`.

**Section sources**
- [server main entry:1-71](file://rust/crates/server/src/main.rs#L1-L71)
- [application state:9-71](file://rust/crates/server/src/state.rs#L9-L71)

## Performance Considerations
Several design choices favor low memory footprint and fast cold starts:

- A compiled Rust server on Tokio avoids interpreted-stack overhead.
- Per-process caches avoid unnecessary database reads for metadata and permissions.
- Postgres connection pooling controls contention against the database.
- Redis offloads distributed coordination, queues, and external services such as S3 presigned URLs.
- Compression reduces network payload size for large API responses and frontend assets.
- Query runners impose limits on record counts and query complexity.

Potential areas to monitor or improve:

| Area | Recommendation |
|---|---|
| Metadata cache | Ensure invalidation propagates after workspace migrations and permission changes |
| Permission cache | Observe LRU eviction behavior under many workspaces to avoid excessive recomputation |
| Event streams | Keep TTL refresh intervals aligned with client heartbeat frequency |
| Redis connectivity | Add retry/backoff and circuit-breaker behavior around queue operations |
| File uploads | Stream large uploads and rely on pre-signed URLs through S3 where possible |
| Query execution | Use workspace-indexed schemas and indexes; audit generated SQL patterns under workload |

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Action |
|---|---|---|
| 403 CSRF_ORIGIN_MISMATCH on mutating requests | Browser request lacks required Origin header or origin is not configured | Update `AUTH_COOKIE_ALLOWED_ORIGINS` and ensure frontend sends the correct origin |
| Unauthenticated errors for session logins | Session cookie missing or expired | Verify session store, cookie configuration, and absolute/idle timeouts |
| Unauthenticated for API calls | Missing or invalid Bearer token | Confirm token issuance, expiry, and correct `Authorization: Bearer ...` header |
| Workspace queries fail | Wrong schema path or missing workspace schema | Validate workspace lifecycle activation and core migrations |
| Email not delivered | Email worker disabled, not installed, or queue unavailable | Check installation result, Redis connectivity, worker logs, and email configuration |
| Webhook delays or misses | Worker did not claim lease or upstream call failed | Inspect Redis lease state, queue pruning, rate limits, and webhook sender outcomes |
| File download returns forbidden | Expired or invalid signed URL | Regenerate signed URL and verify workspace and file claims match request |
| Slow metadata lookups | Cache miss or frequent invalidation | Check metadata version propagation and workspace migration activity |

**Section sources**
- [CSRF middleware:17-65](file://rust/crates/server/src/auth/csrf.rs#L17-L65)
- [authentication context extractor:109-150](file://rust/crates/server/src/auth/middleware.rs#L109-L150)
- [email worker:47-200](file://rust/crates/server/src/email/worker.rs#L47-L200)
- [file download and signed URLs:98-185](file://rust/crates/server/src/file/mod.rs#L98-L185)

## Conclusion
Nudge’s backend combines a simple Axum pipeline with strong security controls and deeply workspace-isolated data handling. Authentication proceeds through Bearer tokens or session cookies, with CSRF protection guarding browser-initiated mutations. Workspace metadata and permissions are loaded once from Postgres and cached in memory, allowing the GraphQL and REST layers to operate efficiently. Background workers coordinate through Redis for email delivery, webhook dispatching, and cleanup tasks.

For new contributors, the recommended orientation is:

1. Start with configuration and `AppState`.
2. Follow requests through CSRF and auth middleware into workspace-scoped handlers.
3. Trace metadata loading, permission validation, and query execution.
4. Extend background workers only through their established Redis interfaces.
5. Preserve workspace schema isolation whenever adding new data access paths.

[No sources needed since this section summarizes without analyzing specific files]