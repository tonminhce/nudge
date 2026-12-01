# Advanced Topics & Troubleshooting

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [PERFORMANCE.md](file://rust/PERFORMANCE.md)
- [KNOWN_ISSUES.md](file://rust/KNOWN_ISSUES.md)
- [HANDOFF.md](file://rust/HANDOFF.md)
- [config.rs](file://rust/crates/core/src/config.rs)
- [error.rs](file://rust/crates/core/src/error.rs)
- [server main.rs](file://rust/crates/server/src/main.rs)
- [auth middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [auth service.rs](file://rust/crates/server/src/auth/service.rs)
- [JWT service.rs](file://rust/crates/server/src/auth/jwt_service.rs)
- [session.rs](file://rust/crates/server/src/auth/session.rs)
- [signing_keys.rs](file://rust/crates/server/src/auth/signing_keys.rs)
- [api_keys.rs](file://rust/crates/server/src/auth/api_keys.rs)
- [csrf.rs](file://rust/crates/server/src/auth/csrf.rs)
- [sso.rs](file://rust/crates/server/src/auth/sso.rs)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [two_factor.rs](file://rust/crates/server/src/auth/two_factor.rs)
- [email queue.rs](file://rust/crates/server/src/email/queue.rs)
- [email worker.rs](file://rust/crates/server/src/email/worker.rs)
- [webhook queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [webhook sender.rs](file://rust/crates/server/src/webhook/sender.rs)
- [migrate.rs](file://rust/crates/server/src/db/migrate.rs)
- [workspace migrations runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [workspace migrations worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [query cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [metadata query handler.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [metadata store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [health routes.rs](file://rust/crates/server/src/routes/health.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Performance Optimization Guide](#performance-optimization-guide)
6. [Security Considerations](#security-considerations)
7. [Extension Points and Customization](#extension-points-and-customization)
8. [Migration and Upgrade Procedures](#migration-and-upgrade-procedures)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Known Limitations, Workarounds, and Roadmap](#known-limitations-workarounds-and-roadmap)
11. [Scalability Considerations](#scalability-considerations)
12. [Operational Monitoring Checklist](#operational-monitoring-checklist)
13. [Conclusion](#conclusion)

## Introduction
This document provides advanced operational guidance for Nudge. It focuses on performance optimization, security hardening, customization mechanisms, migration procedures, troubleshooting techniques, known limitations, scalability constraints, and monitoring practices grounded in the current Rust server implementation. It is intended for operators, platform engineers, and developers integrating or extending the system.

Nudge is a self-hosted CRM composed of:
- A Rust/Tokio server exposing REST and GraphQL entry points.
- Postgres 16 as the persistent data plane, with one `core` schema and per-workspace schemas.
- Redis 7 as an auxiliary layer used for queues, sessions, leases, and caching.
- A statically served browser UI that fetches runtime metadata from the server.

The repository documents its baseline architecture and development status, including waves of functionality such as authentication, workspace lifecycle, standard objects, query execution, and frontend surfaces.

**Section sources**
- [README.md:35-105](file://README.md#L35-L105)
- [README.md:133-186](file://README.md#L133-L186)

## Project Structure
At a high level, Nudge organizes functionality into feature-oriented modules:

```mermaid
graph TB
    Client["Browser Tauri Desktop<br/>Leptos WASM"]
    Server["Nudge Server<br/>axum · tokio · sqlx"]
    Postgres["Postgres 16"]
    Redis["Redis 7"]
    Email["Email Workers<br/>SMTP"]
    Webhooks["Webhook Dispatchers<br/>HTTP"]

    Client --> Server
    Server --> Postgres
    Server --> Redis
    Server --> Email
    Server --> Webhooks
```

Key module families visible in the codebase include:
- `crates/core`: shared configuration, error types, identifiers.
- `crates/server`: HTTP routing, authentication, workspace lifecycle, metadata engine, query runners, files, webhooks, email, events, permissions, migrations.
- `crates/front-core` / `crates/front-app` / `crates/front-ui`: browser-side crates for queries, metadata access, components, and pages.
- `rust/baseline` and `rust/tools`: schema baselines and verification scripts.
- `rust/research`: architecture decisions, design notes, and planning documents.

```mermaid
flowchart TD
    Start(["Request"]) --> Route{"GraphQL or REST"}
    Route -->|GraphQL| Auth["Authentication and authorization"]
    Route -->|REST| Auth
    Auth --> QueryLayer["Query compiler + repository"]
    QueryLayer --> Runner["Runners: find, create, update, aggregate, group_by"]
    Runner --> DB["Postgres row access"]
    Runner --> Cache["Metadata and query caches"]
    Cache --> DB
    Runner --> Events["Events + webhooks + email queues"]
    Events --> Redis
    Redis --> Workers["Async workers"]
    Workers --> External["SMTP / webhook endpoints"]
```

**Diagram sources**
- [README.md:133-186](file://README.md#L133-L186)
- [server main.rs:1](file://rust/crates/server/src/main.rs#L1)
- [metadata query handler.rs:1](file://rust/crates/server/src/metadata/api/handlers.rs#L1)
- [query cache.rs:1](file://rust/crates/front-core/src/query_cache.rs#L1)

**Section sources**
- [README.md:133-186](file://README.md#L133-L186)
- [PERFORMANCE.md:1-20](file://rust/PERFORMANCE.md#L1-L20)

## Core Components
This section maps the most relevant production-facing subsystems for advanced operations and troubleshooting.

| Area | Responsibility | Key Evidence |
|---|---|---|
| Shared core | Environment-driven configuration, canonical errors, IDs | `config.rs`, `error.rs` |
| HTTP entrypoints | Health, GraphQL, REST routing | `main.rs`, `health routes.rs` |
| Authentication | Sessions, API keys, signing keys, CSRF, JWT, SSO, two-factor | `middleware.rs`, `service.rs`, `jwt_service.rs`, `session.rs`, `signing_keys.rs`, `api_keys.rs`, `csrf.rs`, `sso.rs`, `two_factor.rs` |
| Workspace lifecycle | Tenant creation, activation, isolation, admin grants | `workspace_lifecycle.rs` |
| Metadata engine | Schema builders, flat representations, DDL generation | `metadata/*` crate directories |
| Query engine | Filter/order/cursor compilation, table shape mapping, runners | `query/*` crate directories |
| Storage drivers | Local and S3 file storage | `file/drivers/local.rs`, `file/drivers/s3.rs` |
| Email pipeline | Queue persistence, SMTP sending, scheduled workers | `email/queue.rs`, `email/worker.rs`, `email/smtp.rs` |
| Webhook pipeline | Enqueuing, retry, rate limiting, signed delivery | `webhook/queue.rs`, `webhook/sender.rs`, `webhook/rate_limit.rs` |
| Migrations | Core baseline SQL and deferred DDL work | `db/migrate.rs`, `workspace_migrations/runner.rs`, `workspace_migrations/worker.rs` |
| Frontend caches | Browser-side query and metadata caching | `front-core/query_cache.rs`, `front-core/metadata_store.rs` |

The system treats Postgres as authoritative: all record mutations, permission checks, and search indexes ultimately resolve through database statements built by the Rust query layers. Async operations such as email and webhook delivery offload work to bounded queues, providing resilience at the cost of eventual consistency between mutation completion and delivery observability.

**Section sources**
- [config.rs:1](file://rust/crates/core/src/config.rs#L1)
- [error.rs:1](file://rust/crates/core/src/error.rs#L1)
- [server main.rs:1](file://rust/crates/server/src/main.rs#L1)
- [health routes.rs:1](file://rust/crates/server/src/routes/health.rs#L1)
- [AUTH midddleware.rs:1](file://rust/crates/server/src/auth/middleware.rs#L1)
- [email queue.rs:1](file://rust/crates/server/src/email/queue.rs#L1)
- [webhook queue.rs:1](file://rust/crates/server/src/webhook/queue.rs#L1)
- [migrate.rs:1](file://rust/crates/server/src/db/migrate.rs#L1)

## Architecture Overview
Nudge follows a layered request model with strict separation between identity, metadata, record queries, and side effects.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Router as "Server Router"
    participant Auth as "Auth Middleware"
    participant AuthSvc as "AuthService"
    participant QueryLayer as "Query Layer"
    participant Store as "Postgres"
    participant Queue as "Redis Queue"
    participant Worker as "Background Worker"
    
    Browser->>Router: "HTTP/GraphQL/REST Request"
    Router->>Auth: "Authorize request"
    Auth->>AuthSvc: "Validate token or session"
    AuthSvc-->>Auth: "Authenticated context"
    Auth->>QueryLayer: "Compile query with visibility rules"
    QueryLayer->>Store: "Run SQL"
    Store-->>QueryLayer: "Rows or error"
    QueryLayer-->>Browser: "Result envelope"
    Note over QueryLayer: "Side effects may enqueue work"
    QueryLayer->>Queue: "Enqueue email/webhook event"
    Queue-->>Worker: "Leased job"
    Worker->>Store: "Read event context"
    Worker->>External: "SMTP/HTTP delivery attempt"
```

**Diagram sources**
- [server main.rs:1](file://rust/crates/server/src/main.rs#L1)
- [auth middleware.rs:1](file://rust/crates/server/src/auth/middleware.rs#L1)
- [auth service.rs:1](file://rust/crates/server/src/auth/service.rs#L1)
- [email queue.rs:1](file://rust/crates/server/src/email/queue.rs#L1)
- [webhook queue.rs:1](file://rust/crates/server/src/webhook/queue.rs#L1)

### Identity Flow
Authentication supports multiple strategies:
- Password-based accounts with session cookies.
- Signed short-lived tokens with rotation.
- API keys attached to roles and revocation.
- OpenID Connect, Google/Microsoft OAuth, and SAML providers.
- Two-factor TOTP with backup codes and recovery flows.

Authorization uses role assignments, access groups, record-level rules, and workspace-scoped isolation.

```mermaid
flowchart TD
    Request["Incoming Request"] --> CheckCookie["Check Session Cookie"]
    CheckCookie --> CookieValid{"Session Valid?"}
    CookieValid -->|Yes| ResolveRoles["Load Roles and Permissions"]
    CookieValid -->|No| CheckAPIKey["Check API Key"]
    CheckAPIKey --> KeyValid{"Key Valid and Not Revoked?"}
    KeyValid -->|Yes| ResolveRoles
    KeyValid -->|No| CheckBearer["Validate Bearer Token"]
    CheckBearer --> BearerValid{"Token Valid?"}
    BearerValid -->|Yes| ResolveRoles
    BearerValid -->|No| Reject["Return Unauthorized"]
    ResolveRoles --> Policy["Evaluate Access Group / Record Rules"]
    Policy --> Allow{"Allowed?"}
    Allow -->|Yes| Proceed["Execute API Workflow"]
    Allow -->|No| Deny["Return Forbidden"]
```

**Diagram sources**
- [auth middleware.rs:1](file://rust/crates/server/src/auth/middleware.rs#L1)
- [auth service.rs:1](file://rust/crates/server/src/auth/service.rs#L1)
- [api_keys.rs:1](file://rust/crates/server/src/auth/api_keys.rs#L1)
- [jwt_service.rs:1](file://rust/crates/server/src/auth/jwt_service.rs#L1)

**Section sources**
- [HANDOFF.md:24-118](file://rust/HANDOFF.md#L24-L118)
- [auth middleware.rs:1](file://rust/crates/server/src/auth/middleware.rs#L1)
- [auth service.rs:1](file://rust/crates/server/src/auth/service.rs#L1)

## Performance Optimization Guide
Performance documentation in the repository emphasizes reproducible measurements rather than static claims. Before applying optimizations, establish the current baseline using the same environment, dataset, concurrency level, and command used by the parity benchmark.

### Measurement Baseline
Required backend measurements:
- Release builds only; debug builds are not comparable.
- Throughput and latency percentiles for health, authentication errors, record retrieval, mutation, relation loading, and queue processing.
- CPU, RSS memory usage, Postgres time, and connection pool saturation.
- Query profiling with planner analysis for list, detail, and relationship paths.

Required frontend measurements:
- Release WASM bundle size and initialization time.
- Long-list rendering speed and input latency on indexed views.
- Main-thread long tasks, layout shifts, redundant DOM changes, and memory growth.
- Animation frame timing for overlays, menus, dialogs, panels, and loading skeletons.
- Network waterfall behavior during navigation, including duplicate requests.

```mermaid
flowchart TD
    Setup["Define Target Scenario"] --> Instrument["Instrument Latency, Memory, CPU, Pool Saturation"]
    Instrument --> MeasureBackend["Measure Backend Scenarios"]
    Instrument --> MeasureFrontend["Measure Frontend Paths"]
    MeasureBackend --> AnalyzeQueries["Analyze Query Plans and N+1 Patterns"]
    MeasureFrontend --> AnalyzeBundle["Analyze Bundle Size and Runtime Behavior"]
    AnalyzeQueries --> OptimizeDB["Optimize Queries, Indexes, and Relations"]
    AnalyzeBundle --> OptimizeUI["Reduce List Rendering, Caching, Listener Ownership"]
    OptimizeDB --> Verify["Re-measure Under Same Conditions"]
    OptimizeUI --> Verify
```

**Diagram sources**
- [PERFORMANCE.md:1-59](file://rust/PERFORMANCE.md#L1-L59)

### Database Indexing Strategy
The metadata engine generates real Postgres tables for workspace data. Because objects and fields can change at runtime, indexing should follow these principles:

1. Start from the query profile. Measure actual filter, order, and join patterns before adding indexes.
2. Index columns commonly used in equality filters, sort keys, and cursor values.
3. For full-text search, rely on the generated text-search vector structures when present; avoid duplicating generic text indexes unless the workload proves them necessary.
4. Composite indexes should match multi-column scan orders rather than arbitrary combinations.
5. Avoid unnecessary unique indexes; existing enforcement already includes unique-constraint scanning during upserts.
6. Use `EXPLAIN (ANALYZE, BUFFERS)` for slow list and relation paths after each index addition.
7. In deferred migration mode, heavy index creation can be separated into background work to reduce transaction lock duration.

Database tuning should also consider:
- Connection pool sizing relative to concurrency.
- Autovacuum and statistics accuracy for evolving custom object schemas.
- Lock timeouts configured for metadata DDL and long-running mutations.
- Read replicas or partitioning only after confirming that single-database queries remain within acceptable latency.

### Query Optimization
The Rust query layer compiles filters, ordering, cursors, aggregates, grouping, nested relations, and access rules into SQL. Important concerns:

- Validate generated plans for complex relation graphs and composite fields.
- Avoid excessive `depth` and fan-out across many-to-many joins.
- Cap page sizes through the upstream-defined maximum where applicable.
- Use cursor pagination for large lists instead of offset pagination.
- Prefer narrow field projections for bulk listing endpoints.
- Cache immutable metadata (objects, views, field descriptors) while invalidating it deterministically on schema evolution.

The repository specifically notes that record index/show currently issue authenticated metadata requests and recommends measuring refetch cost and cache invalidation before optimization.

### Caching Layers
Caching appears in several places:

| Layer | Purpose | Operational Guidance |
|---|---|---|
| Frontend query cache | Avoid unnecessary repeated network calls | Inspect invalidation triggers; measure navigation refetch costs. |
| Frontend metadata store | Cache object/view metadata in the browser | Ensure `fieldsList` and related nested metadata resolves consistently. |
| Server metadata cache | Reduce repeated metadata loader cost | Invalidate on DDL changes via version bump. |
| Redis-backed queues | Persist email/webhook jobs with leasing | Monitor backlog, retry rates, failures, and graceful drains. |
| Redis sessions | Store hashed session state with idle touch | Configure idle timeout, cleanup policy, and failover plan. |
| LRU table-shape cache | Avoid repeated schema shaping | Tune bounds based on object density and concurrent workspaces. |

```mermaid
flowchart TD
    Mutation["Schema or Data Mutation"] --> Invalidate["Invalidate Metadata Version"]
    Invalidate --> ClearServerCache["Clear Server Metadata Cache"]
    Invalidate --> NotifyClients["Notify Clients of Metadata Change"]
    NotifyClients --> InvalidateFrontend["Invalidate Frontend Metadata Store"]
    InvalidateFrontend --> RefetchNeeded["Next Navigation May Fetch Fresh Metadata"]
```

**Diagram sources**
- [query cache.rs:1](file://rust/crates/front-core/src/query_cache.rs#L1)
- [metadata store.rs:1](file://rust/crates/front-core/src/metadata_store.rs#L1)
- [metadata query handler.rs:1](file://rust/crates/server/src/metadata/api/handlers.rs#L1)

### Monitoring Approaches
The current public surface includes a health endpoint suitable for liveness probes. Beyond that, recommended monitoring dimensions are:

- HTTP status distribution and error-code breakdown by route family.
- p50/p95/p99 latency per endpoint family.
- Postgres active connections, pool saturation, query duration, rows returned, index hit ratio, locks, and deadlocks.
- Redis connection count, memory, eviction, queue depth, retry counts, and worker throughput.
- Email/Webhook enqueued, delivered, failing, rate-limited, and expired job counts.
- Upload success and failure metrics per storage driver.
- Workspace lifecycle outcomes, especially activation and migration progress.
- Disk, CPU, RSS, and WASM bundle initialization time where available.

**Section sources**
- [PERFORMANCE.md:1-59](file://rust/PERFORMANCE.md#L1-L59)
- [health routes.rs:1](file://rust/crates/server/src/routes/health.rs#L1)

## Security Considerations
Nudge implements multiple identity and authorization primitives. Operators should treat defaults conservatively and review settings before production exposure.

### Threat Model
High-risk areas include:

| Attack Surface | Primary Risk | Mitigation |
|---|---|---|
| HTTP endpoints | Brute-force login, credential stuffing, replay | Rate limiting where applied, strong secrets, account lockout, 2FA, CSRF protection. |
| Cookies | Session theft or tampering | Secure cookie handling, CSRF origin checks, bounded lifetime, rotation. |
| Tokens | Exfiltration or misuse | Short lifetimes, rotation grace windows, revocation checks. |
| API keys | Broad write/read access | Scoped roles, least privilege, rotation and revocation. |
| SSO providers | OIDC/SAML/JWK compromise or misconfiguration | JWKS validation, PKCE, provider signature checks, flag-gated features. |
| File uploads | Malicious content or traversal | Validation, sanitizers, allowed MIME types, storage backend policies. |
| Webhooks | Excessive outbound calls or retries | Signing, retry limits, rate limits, TLS, destination allowlists. |
| Queues | Leaked tokens or sensitive payloads | Protect Redis transport, enforce lease fencing, sanitize logs. |
| Database | Direct exposure or lateral tenant movement | Least-privilege DB users, workspace schema isolation, firewalling. |

```mermaid
flowchart TD
    ClientReq["Client Request"] --> Gateway["TLS + Reverse Proxy"]
    Gateway --> Origin["Origin Host + CSRF Checks"]
    Origin --> Authn["Authenticator"]
    Authn --> Tokens["Tokens / Sessions / API Keys"]
    Tokens --> Authorization["Role + Access Group + Record Rules"]
    Authorization --> Payload["Input Validation + Sanitization"]
    Payload --> Exec["Query Execution"]
    Exec --> SensitiveData["Tenant Isolation"]
    Exec --> SideEffects["Webhooks / Email / Files"]
    SideEffects --> EgressControl["Outbound Policies + Signing"]
```

**Diagram sources**
- [auth middleware.rs:1](file://rust/crates/server/src/auth/middleware.rs#L1)
- [csrf.rs:1](file://rust/crates/server/src/auth/csrf.rs#L1)
- [auth service.rs:1](file://rust/crates/server/src/auth/service.rs#L1)
- [api_keys.rs:1](file://rust/crates/server/src/auth/api_keys.rs#L1)
- [sso.rs:1](file://rust/crates/server/src/auth/sso.rs#L1)
- [webhook sender.rs:1](file://rust/crates/server/src/webhook/sender.rs#L1)

### Authentication and Authorization
- Sessions use secure cookie storage with CSRF protection and renewal bridges.
- API keys have role targets and live revocation checks.
- Signing keys support rotation; secret envelopes protect sensitive values.
- Two-factor uses TOTP, backup codes, and recovery codes.
- SSO supports OAuth/OIDC/SAML with JWK verification where enabled.

Operators should verify:
- All secret environments (`APP_SECRET`, token secrets, database credentials).
- Rotation schedules for signing keys and secrets.
- Whether SAML signature verification remains disabled behind a configuration flag.
- Impersonation controls and admin-grant propagation.
- Role and access-group assignments against expected least-privilege baselines.

### Security Headers and Transport
Although explicit header configuration is not detailed here, production deployments should enforce:

- TLS termination at the reverse proxy.
- Strict transfer encodings and CORS policies.
- Content Security Policy appropriate for SPA asset loading.
- HTTPS-only redirects and secure cookie flags where supported.
- Origin checking for CSRF-protected forms.
- Rate limiting for unauthenticated auth endpoints.
- Log redaction for secrets, tokens, cookies, and bearer payloads.

### Data Encryption and Secrets
Recommendations derived from the repository’s emphasis on envelope-based secrets and rotating signing keys:

- Rotate signing keys according to a documented process.
- Treat `enc:v2:`-enveloped values as sensitive; back them up securely.
- Restrict Redis and Postgres network access to the application subnet.
- Enable encryption at rest for disk-backed files if using local storage.
- Audit outbound webhook destinations and enable source verification on receiving systems.
- Avoid logging raw tokens, passwords, cookies, or secret-enveloped values.

**Section sources**
- [HANDOFF.md:24-118](file://rust/HANDOFF.md#L24-L118)
- [csrf.rs:1](file://rust/crates/server/src/auth/csrf.rs#L1)
- [jwt_service.rs:1](file://rust/crates/server/src/auth/jwt_service.rs#L1)
- [session.rs:1](file://rust/crates/server/src/auth/session.rs#L1)
- [signing_keys.rs:1](file://rust/crates/server/src/auth/signing_keys.rs#L1)
- [api_keys.rs:1](file://rust/crates/server/src/auth/api_keys.rs#L1)
- [two_factor.rs:1](file://rust/crates/server/src/auth/two_factor.rs#L1)
- [sso.rs:1](file://rust/crates/server/src/auth/sso.rs#L1)

## Extension Points and Customization
Nudge exposes several extension mechanisms for tenants and integrators.

### Runtime Data Model Customization
Custom objects and fields can be created at runtime without redeploying the server. The metadata engine transforms object definitions into concrete Postgres tables, indices, and search fields.

Use cases include:
- Adding domain-specific record types.
- Extending records with rich composite fields.
- Building views, filters, sorts, and aggregates tailored to workflows.
- Defining default options, relationships, and label expressions.

Operational precautions:
- Always test DDL in staging because custom indexes and search vectors can grow quickly.
- Track which indexes are user-defined versus generated by the metadata engine.
- Review uniqueness constraints before enabling broad uniqueness policies.
- Use deferred workers for expensive schema changes.

### Custom Field Types
Field definitions and composite types are defined in the metadata and validation layers. New field kinds require:
- A validation definition.
- Mapping to physical columns or JSON structures.
- Handling in form editors and display logic.
- Search and sorting compatibility when applicable.
- Compatibility tests against the reference schema where feature parity matters.

### Authentication Providers
Nudge supports password-based accounts, SSO protocols, and token-based access. Extending authentication includes:

- Adding an OIDC or SAML provider configuration.
- Validating issuer URLs, JWKS endpoints, scopes, and claim mappings.
- Implementing safe session attachment and workspace resolution.
- Testing failure modes: bad signatures, missing claims, revoked identities, redirect loops.
- Verifying whether specific capabilities (such as SAML signature verification) are behind feature flags.

### Storage Backends
Files can be stored locally or on S3-compatible services. Custom backends would need:

- An interface for uploading, reading, validating, and deleting files.
- Support for multipart uploads and streaming where required.
- Robust retry, timeout, and credential-handling semantics.
- Input validation to reject dangerous filenames, symlinks, oversized blobs, and malicious content.
- Tests covering backend outages, partial uploads, encoding mismatches, and directory traversal.

### Webhooks and Event-Driven Extensions
Webhooks provide a contract for external integration:

- Sign payloads with HMAC to verify integrity.
- Retry with backoff and bounded attempts.
- Respect rate limits.
- Keep idempotency requirements on the receiver end.
- Monitor delivery status, failures, retries, and expiration.

```mermaid
flowchart TD
    Event["Record Event"] --> Match["Matching Rules"]
    Match --> Queue["Persist Job in Redis"]
    Queue --> Schedule["Claim with Lease Fencing"]
    Schedule --> BuildPayload["Build and Sign Payload"]
    BuildPayload --> Send["Send HTTP Request"]
    Send --> Outcome{"Success?"}
    Outcome -->|Yes| Complete["Mark Complete"]
    Outcome -->|No| Retry{"Within Retry Budget?"}
    Retry -->|Yes| Reschedule["Reschedule with Backoff"]
    Retry -->|No| Fail["Fail Job for Inspection"]
```

**Diagram sources**
- [webhook queue.rs:1](file://rust/crates/server/src/webhook/queue.rs#L1)
- [webhook sender.rs:1](file://rust/crates/server/src/webhook/sender.rs#L1)
- [webhook rate_limit.rs:1](file://rust/crates/server/src/webhook/rate_limit.rs#L1)

**Section sources**
- [README.md:50-89](file://README.md#L50-L89)
- [PERFORMANCE.md:38-59](file://rust/PERFORMANCE.md#L38-L59)
- [KNOWN_ISSUES.md:12-25](file://rust/KNOWN_ISSUES.md#L12-L25)
- [webhook queue.rs:1](file://rust/crates/server/src/webhook/queue.rs#L1)

## Migration and Upgrade Procedures
Nudge separates bootstrap and baseline migrations, then lets workspaces evolve their own schema.

### Upgrade Sequence
A typical upgrade flow involves:

1. Freeze writes if performing destructive manual changes, otherwise prefer backward-compatible DDL.
2. Back up the PostgreSQL instance and relevant Redis state.
3. Pull the new server binary and run migrations under a controlled rollout.
4. Confirm the core schema matches the expected baseline through verification tools where available.
5. Watch workspace migrations for errors, retries, or stalled workers.
6. Validate workspace activation and seed data.
7. Run functional smoke tests against health and a small set of record operations.
8. Gradually restore full traffic.

```mermaid
flowchart TD
    Backup["Backup Database and Queues"] --> UpdateBinary["Deploy Updated Server Binary"]
    UpdateBinary --> RunCore["Run Core Migrations"]
    RunCore --> Verify["Verify Core Schema Parity"]
    Verify --> TriggerWorkspaces["Trigger Workspace Migrations"]
    TriggerWorkspaces --> Observe["Observe Deferred Worker Progress"]
    Observe --> SmokeTest["Run Smoke Tests"]
    SmokeTest --> RollbackPlan{"Issues Found?"}
    RollbackPlan -->|Yes| Rollback["Roll Back Binary and Apply Revert Plan"]
    RollbackPlan -->|No| Promote["Promote to Full Traffic"]
```

**Diagram sources**
- [migrate.rs:1](file://rust/crates/server/src/db/migrate.rs#L1)
- [workspace migrations runner.rs:1](file://rust/crates/server/src/workspace_migrations/runner.rs#L1)
- [workspace migrations worker.rs:1](file://rust/crates/server/src/workspace_migrations/worker.rs#L1)

### Schema Evolution Strategy
- Prefer adding nullable columns, non-blocking indexes, and dual-write patterns before removing old fields.
- Backfill in batches to avoid long locks.
- Use deferred migration workers for index creation and expensive schema changes.
- Validate generated standard objects against baseline dumps.
- Keep metadata versioning consistent so clients reload schemas safely.
- Test both online and offline rollback scenarios.

### Rollback Plan
Recommended rollback controls:

- Maintain a tested snapshot and revert script for the last stable database schema.
- Keep prior binaries available until full verification passes.
- Quarantine failed deferred workers before reapplying migrations.
- If queues contain jobs referencing removed fields, quarantine and reconcile them separately.
- Do not blindly drop databases; the repository explicitly warns against dropping Postgres databases without approval due to test fixtures.

**Section sources**
- [migrate.rs:1](file://rust/crates/server/src/db/migrate.rs#L1)
- [workspace migrations runner.rs:1](file://rust/crates/server/src/workspace_migrations/runner.rs#L1)
- [workspace migrations worker.rs:1](file://rust/crates/server/src/workspace_migrations/worker.rs#L1)
- [HANDOFF.md:65-118](file://rust/HANDOFF.md#L65-L118)
- [KNOWN_ISSUES.md:42-55](file://rust/KNOWN_ISSUES.md#L42-L55)

## Troubleshooting Guide

### Common Symptoms and Diagnoses

| Symptom | Likely Area | Diagnostic Steps |
|---|---|---|
| Health check fails | Startup, dependency, or basic routing | Inspect startup logs, environment variables, Postgres connectivity, Redis availability, and port binding. |
| Authenticated requests receive unauthorized errors | Sessions, tokens, CSRF, or identity provider | Verify cookie presence, freshness, CSRF headers, token expiry, provider response parsing, and session store reachability. |
| API key accepted but operation denied | Authorization or scope | Review assigned roles, access groups, workspace membership, and revocation status. |
| Metadata returns empty or null nested objects | Metadata loader / frontend compatibility | Compare selector fields such as `fieldsList`; confirm nested nesting bounds and client parser expectations. |
| Record list shows wrong results or is slow | Query plan, missing index, relation fan-out | Profile with planner output, inspect generated filters, relation joins, and page-size settings. |
| Email not delivered | Email queue, SMTP, or worker | Check Redis queue depth, worker processes, SMTP connectivity, credential config, and retry state. |
| Webhook not delivered or retried forever | Webhook queue, rate limit, signature, receiver | Inspect enqueued jobs, retry counts, rate limits, payload signature, and receiver HTTP responses. |
| Workspace activation stalls | Workspace lifecycle or metadata seeding | Monitor workspace activation flow, role seeding, and generated standard objects. |
| Large bundle or slow UI | Frontend runtime | Measure WASM size, navigation refetch, listener ownership, virtualized list behavior, and bundle contents. |

### Log Analysis Techniques
Focus logs around:

1. **Startup**: environment variables, database URL, Redis URL, bound address, migrated versions.
2. **Requests**: method, path, user/work-agent identity, workspace, latency, status code, and error code.
3. **Database**: statement preparation, slow queries, lock waits, pool exhaustion, and DDL errors.
4. **Queues**: enqueue, claim, send, retry, and failure entries; include job type and correlation ID.
5. **File operations**: upload start/complete, path normalization, rejected content, storage-driver error messages.
6. **Migrations**: planned steps, worker activity, retry boundaries, rollback triggers.

Logs must never emit secrets. Redact cookies, bearer tokens, email bodies, webhook payloads, and secret-envelope values.

### Diagnostic Tools and Commands
- Health probe: `curl http://127.0.0.1:3000/healthz` after starting the server.
- Environment setup: Docker Compose, Postgres and Redis connection URLs, and application secret.
- Unit and end-to-end test suites as described in handoff instructions.
- Schema-parity verification scripts where present.
- Pluggable SMTP sink for testing email delivery paths.

```mermaid
flowchart TD
    StartDiagnose["Receive Incident Report"] --> Reproduce["Attempt Reproduction"]
    Reproduce --> Collect["Collect Request, Identity, Workspace, Error Codes"]
    Collect --> Logs["Inspect Application Logs"]
    Logs --> DependencyCheck["Check Postgres and Redis Health"]
    DependencyCheck --> QueryProfile["Profile Database Queries When Relevant"]
    QueryProfile --> QueueState["Inspect Email/Webhook Queues"]
    QueueState --> FixAndVerify["Apply Controlled Fix and Verify"]
```

**Diagram sources**
- [health routes.rs:1](file://rust/crates/server/src/routes/health.rs#L1)
- [email queue.rs:1](file://rust/crates/server/src/email/queue.rs#L1)
- [webhook queue.rs:1](file://rust/crates/server/src/webhook/queue.rs#L1)

**Section sources**
- [HANDOFF.md:118-145](file://rust/HANDOFF.md#L118-L145)
- [KNOWN_ISSUES.md:1-16](file://rust/KNOWN_ISSUES.md#L1-L16)

## Known Limitations, Workarounds, and Roadmap

### Known Limitations
From the current issues document:

- Transactional email delivery queues and webhook delivery queues are isolated against Redis 7 but broader failover, receipt expiry, and full parity behaviors are not yet measured.
- Some UI evidence captures are stale or improperly routed and must not be treated as current proof.
- Certain frontend capabilities such as groups, aggregates, drag-and-drop, filter builder, command menu authenticated search, permission-gated conditional commands, settings pages, and storage-provider parity still require additional coverage.
- Metadata parsing failures can propagate silently when nested fields resolve as null.
- Test data such as `twenty_ref` and residual probe rows require operator attention before cleanup.
- Dropping the existing Postgres databases requires explicit approval.

### Operational Workarounds
- Treat asynchronous emails and webhooks as eventually consistent; implement receivers that tolerate retries and out-of-order notifications.
- When metadata parses unexpectedly, validate the requested selection fields against what the server actually returns.
- Quarantine failed webhook/email jobs and inspect payloads offensively but safely.
- Delay risky DDL and bulk index creation to low-traffic windows using deferred workers.
- Validate any storage-backend change against both success and failure paths before production deployment.

### Roadmap Context
The repository describes Nudge as under active development, organized in waves. Current highlights include:

- Completed foundational server, authentication, workspace lifecycle, and some metadata/query-layer work.
- Pending waves covering richer metadata engines, the web UI/desktop app, file storage, search, import/export, activities, workflows, AI agents, and sync integrations.
- Feature-parity tracking across front-end, backend, and UI parity files.

Operators should align upgrades and customizations with these ongoing waves, treating unreleased features as experimental where parity markers indicate open gaps.

**Section sources**
- [KNOWN_ISSUES.md:1-55](file://rust/KNOWN_ISSUES.md#L1-L55)
- [README.md:163-207](file://README.md#L163-L207)
- [PERFORMANCE.md:20-59](file://rust/PERFORMANCE.md#L20-L59)

## Scalability Considerations

### Horizontal Scaling
The Rust server uses async I/O on Tokio, making multiple horizontally scaled instances viable behind a reverse proxy when:

- Postgres is centrally accessible with adequate CPU, I/O, connections, and autovacuum tuning.
- Redis is centrally accessible and durable enough for queues and sessions.
- Stateful assets such as uploaded files are stored on shared or cloud-native storage.
- Sticky sessions are not required unless session affinity has been explicitly adopted.

### Concurrency Limits
Common bottlenecks include:

- Database connection pool saturation.
- Expensive recursive relation traversals.
- Large nested queries driven by deep graph loading.
- Bulk metadata regeneration after heavy schema changes.
- Queue consumers lagging behind producers during spikes.

Recommended scaling controls:

- Bound worker counts for email and webhook consumers.
- Set safe upper limits for query result depth and page size.
- Use cursor pagination and narrow field selections.
- Monitor lock waits and deadlock frequency.
- Preprovision Redis and Postgres capacity independently from application nodes.
- Scale storage backends based on throughput and object size.

### Large Dataset Considerations
For very large datasets:

- Partition or archive historical records where retention policies allow.
- Maintain accurate statistics and autovacuum parameters.
- Prefer exact scans backed by targeted indexes for hot queries.
- Avoid full-table full-text searches unless the table and workload justify the cost.
- Measure index bloat and rebuild indexes periodically if necessary.
- Separate read-heavy reporting workloads from transactional workloads, possibly through reporting queries or materialized views if supported by your deployment.

[No sources needed since this section provides general guidance]

## Operational Monitoring Checklist
Use the following checklist during rollout and steady-state operation:

- [ ] Health endpoint responds under expected latency.
- [ ] Postgres connections, CPU, I/O, replication lag, locks, and deadlocks are observed.
- [ ] Redis memory, eviction, connection count, and queue depths are observed.
- [ ] Authentication failure rates and suspicious token reuse are flagged.
- [ ] API-key revocation takes effect immediately for affected operations.
- [ ] Webhook delivery rate, retry rate, failure reason, and average delivery latency are monitored.
- [ ] Email enqueue/consume throughput and SMTP error rates are tracked.
- [ ] Migration progress and deferred-worker failures are alertable.
- [ ] File-upload success/failure rates and storage-driver errors are reported.
- [ ] Frontend initialization time and long-list latency are measured after releases.
- [ ] Bundle size and WASM initialization time are compared after frontend changes.
- [ ] Secrets and audit-sensitive actions are logged without sensitive values.

[No sources needed since this section provides general guidance]

## Conclusion
Nudge’s strength lies in combining a compiled Rust backend, Postgres-native data modeling, and clear operational boundaries. Advanced reliability depends on disciplined measurement before optimization, conservative security configuration, robust queue and session management, deterministic schema evolution, and careful handling of asynchronous side effects.

For operators, the most effective strategy is to keep the system observable, treat queues and webhooks as eventual, validate every schema or authentication change against staging parity checks, and maintain a tested rollback path. For developers extending Nudge, add validation, tests, and telemetry for every new extension point rather than assuming the existing safety nets apply universally.