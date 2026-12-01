# Performance Optimization

<cite>
**Referenced Files in This Document**
- [PERFORMANCE.md](file://rust/PERFORMANCE.md)
- [state.rs](file://rust/crates/server/src/state.rs)
- [tsvector.rs](file://rust/crates/server/src/workspace_migrations/tsvector.rs)
- [sql.rs](file://rust/crates/server/src/query/repository/sql.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [search.rs](file://rust/crates/server/src/query/runner/search.rs)
- [cache.rs](file://rust/crates/server/src/metadata/cache.rs)
- [context.rs](file://rust/crates/server/src/permissions/context.rs)
- [query_cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [access_context.rs](file://rust/crates/front-core/src/access_context.rs)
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
This document is a performance optimization guide for Nudge, focused on database indexing, caching, query execution, asynchronous Rust coordination, connection pooling, memory and cache lifecycle, monitoring, and scalability patterns. It maps every optimization concept to concrete repository components so that operators and contributors can verify behavior directly in the codebase and compare results against the current measured release baselines.

## Project Structure
Nudge’s backend is organized around a Rust server containing:
- Query compilation and execution under `server/src/query`.
- Metadata and permission infrastructure under `server/src/metadata` and `server/src/permissions`.
- Full-text search logic under `server/src/query/runner/search.rs`.
- Client-side caches under `front-core`.
- Global application state and connection pooling under `server/src/state.rs`.

```mermaid
graph TB
    Server["Server State<br/>Connection Pool, Caches"]
    Repository["Repository Layer<br/>SQL Generation, Limits"]
    RunnerMany["Find Many Runner<br/>Cursor Pagination"]
    RunnerSearch["Search Runner<br/>Full-Text Fallback"]
    PermissionCtx["Permission Context<br/>Role Resolution"]
    PgPool["PostgreSQL<br/>B-tree, tsvector, RLS"]
    Redis["Redis"]
    FrontCache["Frontend Query Cache"]
    FrontMetadata["Frontend Metadata Store"]

    Server --> PgPool
    Server --> Redis
    RunnerMany --> Repository
    RunnerSearch --> Repository
    Repository --> PgPool
    PermissionCtx --> PgPool
    Server --> RunnerMany
    Server --> RunnerSearch
    FrontCache --> Server
    FrontMetadata --> Server
```

**Diagram sources**
- [state.rs:10-71](file://rust/crates/server/src/state.rs#L10-L71)
- [sql.rs:10-18](file://rust/crates/server/src/query/repository/sql.rs#L10-L18)
- [find_many.rs:18-62](file://rust/crates/server/src/query/runner/find_many.rs#L18-L62)
- [search.rs:18-60](file://rust/crates/server/src/query/runner/search.rs#L18-L60)
- [context.rs:14-45](file://rust/crates/server/src/permissions/context.rs#L14-L45)
- [query_cache.rs:27-54](file://rust/crates/front-core/src/query_cache.rs#L27-L54)
- [metadata_store.rs:14-23](file://rust/crates/front-core/src/metadata_store.rs#L14-L23)

**Section sources**
- [state.rs:10-71](file://rust/crates/server/src/state.rs#L10-L71)
- [PERFORMANCE.md](file://rust/PERFORMANCE.md)

## Core Components
The most relevant performance components are:
- PostgreSQL full-text search configuration and vector column generation.
- Repository SQL generation limits and parameterization.
- Cursor-based pagination with safe page-size enforcement.
- Concurrent object-level searches with bounded worker sets.
- Per-workspace metadata cache and Redis-driven invalidation.
- Permission context loading and role-resolution queries.
- Frontend query cache and record-indexed reference tracking.
- Frontend metadata store with collection-hasher freshness checks.

**Section sources**
- [tsvector.rs:10-68](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L10-L68)
- [sql.rs:10-18](file://rust/crates/server/src/query/repository/sql.rs#L10-L18)
- [find_many.rs:333-445](file://rust/crates/server/src/query/runner/find_many.rs#L333-L445)
- [search.rs:200-417](file://rust/crates/server/src/query/runner/search.rs#L200-L417)
- [cache.rs:10-93](file://rust/crates/server/src/metadata/cache.rs#L10-L93)
- [context.rs:64-143](file://rust/crates/server/src/permissions/context.rs#L64-L143)
- [query_cache.rs:27-166](file://rust/crates/front-core/src/query_cache.rs#L27-L166)
- [metadata_store.rs:469-554](file://rust/crates/front-core/src/metadata_store.rs#L469-L554)

## Architecture Overview
At runtime, HTTP or SSE requests arrive at the server, where authenticated context is converted into a permission context. The query layer compiles filters, joins, order, and cursor clauses into strongly parameterized SQL executed through `sqlx::PgPool`. Read-heavy workloads benefit from the per-workspace metadata cache, while client-side GraphQL-like endpoints use the frontend query cache for repeated reads.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant App as "AppState"
    participant Repo as "Repository Layer"
    participant Runner as "Query Runner"
    participant Db as "PostgreSQL"
    participant Meta as "Workspace Flat Maps Cache"

    Client->>App: "HTTP/GraphQL/SSE request"
    App->>Meta: "Get workspace metadata"
    Meta-->>App: "FlatWorkspaceMaps or load from DB"
    App->>Runner: "Execute query with filter/order/cursor"
    Runner->>Repo: "Compile SQL safely"
    Repo->>Db: "Parameterized SELECT/UPDATE/INSERT"
    Db-->>Repo: "Rows"
    Repo-->>Runner: "Typed results"
    Runner-->>Client: "Paginated data + cursors"
```

**Diagram sources**
- [state.rs:25-71](file://rust/crates/server/src/state.rs#L25-L71)
- [cache.rs:25-68](file://rust/crates/server/src/metadata/cache.rs#L25-L68)
- [sql.rs:186-264](file://rust/crates/server/src/query/repository/sql.rs#L186-L264)
- [find_many.rs:333-520](file://rust/crates/server/src/query/runner/find_many.rs#L333-L520)

**Section sources**
- [state.rs:25-71](file://rust/crates/server/src/state.rs#L25-L71)
- [cache.rs:25-68](file://rust/crates/server/src/metadata/cache.rs#L25-L68)
- [find_many.rs:333-520](file://rust/crates/server/src/query/runner/find_many.rs#L333-L520)

## Detailed Component Analysis

### PostgreSQL Full-Text Search and Index Strategy
Nudge builds a searchable vector representation from user-defined fields using `to_tsvector('simple', ...)`. The implementation selects text-friendly field types, handles composite properties such as phones, links, emails, and rich text, and normalizes values through `public.unaccent_immutable`.

Key design points:
- Searchable field types include text variants, phone numbers, emails, links, UUIDs, and rich text content.
- Composite fields are expanded into subfields when they represent searchable properties.
- Special handling exists for normalization of phone formatting and link/email cleaning.
- The generated expression is wrapped in `to_tsvector('simple', ...)` before being stored or queried.

For optimal performance:
- Ensure every searchable table includes a `searchVector` column built with this same expression.
- Add B-tree indexes on equality predicates used frequently by filters, especially workspace-scoped identifiers and soft-delete guard columns.
- If filtering commonly combines a high-cardinality field with workspace membership, prefer a composite index ordered by discriminator first, then target column.
- For exact-match lookups and relation joins, ensure foreign-key columns and join keys are indexed; many baseline schemas already create workspace-scoped unique and filtered indexes.

Validation approach:
- Compare the generated expression in `get_ts_vector_column_expression_from_fields` with actual table definitions.
- Run `EXPLAIN (ANALYZE, BUFFERS, COSTS)` against representative searches to verify index usage on both the filter predicate and the vector column.
- Confirm that unaccent transforms do not prevent planner reuse by comparing normalized query text across runs.

```mermaid
flowchart TD
    StartTS["Build search vector target"] --> FilterType["Filter by searchable field type"]
    FilterType --> Composite{"Is composite?"}
    Composite -->|Yes| Expand["Expand selectable subfields"]
    Composite -->|No| Quote["Quote column name"]
    Expand --> Normalize["Apply email/phone/link normalization"]
    Normalize --> BuildPart["Prepare part expression"]
    Quote --> BuildPart
    BuildPart --> Concat["Concatenate parts"]
    Concat --> Vector["Wrap with to_tsvector"]
```

**Diagram sources**
- [tsvector.rs:28-68](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L28-L68)
- [tsvector.rs:91-151](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L91-L151)
- [tsvector.rs:153-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L153-L200)

**Section sources**
- [tsvector.rs:10-68](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L10-L68)
- [tsvector.rs:91-151](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L91-L151)
- [tsvector.rs:153-200](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L153-L200)

### Repository Layer Query Optimization
The repository layer centralizes SQL construction and protection:
- Maximum batch limit for read/write operations is enforced through `QUERY_MAX_RECORDS`, currently set to 200.
- Insert rows and mutation builders normalize actor, JSON, timestamp, and relation fields according to metadata shapes.
- Result aliases are truncated to Postgres alias length by hashing longer candidates.
- Named parameters are compiled once, reducing per-call string construction overhead.

Performance recommendations:
- Keep bulk mutations below `QUERY_MAX_RECORDS`; larger batches should be chunked by caller if needed.
- Prefer selecting only required fields; runners compose selection lists explicitly and validate schema compatibility.
- Use computed `updatedAt` updates only where appropriate; tests confirm update semantics around explicit null assignments.
- Validate generated SQL through repository unit tests for casting, placeholder numbering, and aliased output.

```mermaid
flowchart TD
    Input["Input record map"] --> ExpandCols["Expand composite parent fields"]
    ExpandCols --> ShapeCheck["Match against TableShape"]
    ShapeCheck --> Serialize["Serialize according to FieldMetadataType"]
    Serialize --> Parameters["Bind named parameters"]
    Parameters --> Compile["Compile named-parameter statement"]
    Compile --> Execute["Execute via sqlx"]
```

**Diagram sources**
- [sql.rs:117-171](file://rust/crates/server/src/query/repository/sql.rs#L117-L171)
- [sql.rs:186-264](file://rust/crates/server/src/query/repository/sql.rs#L186-L264)

**Section sources**
- [sql.rs:10-18](file://rust/crates/server/src/query/repository/sql.rs#L10-L18)
- [sql.rs:117-171](file://rust/crates/server/src/query/repository/sql.rs#L117-L171)
- [sql.rs:186-264](file://rust/crates/server/src/query/repository/sql.rs#L186-L264)

### Cursor-Based Pagination and Aggregate Operations
The `find_many` runner implements robust cursor pagination:
- Pagination direction is derived from `after` versus `before`.
- Order expressions are synthesized with zero-padded scan names to avoid collisions.
- An extra row (`page_size.saturating_add(1)`) determines whether additional pages exist.
- After fetching, the implementation builds per-id cursor encodings and derives stable paging information.
- Optional total counts use a separate aggregate query over the same base `from` and filter conditions.

Optimization tips:
- Always provide an `order_by` whose leading columns align with available indexes.
- Avoid excessively large requested pages; page size is capped by repository constants.
- Use `first` or `last`, not both, and pair them with the correct cursor field.
- Be aware that total count queries trigger full aggregations; omit `include_total_count` for paginated lists.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Runner as "find_many runner"
    participant Planner as "Planner"
    participant DB as "PostgreSQL"

    Caller->>Runner: "find_many(filter, order_by, after/before)"
    Runner->>Planner: "Compile filter, joins, order, cursor predicates"
    Planner-->>Runner: "WHERE + ORDER BY + LIMIT"
    Runner->>DB: "SELECT with page_size + 1"
    DB-->>Runner: "Rows"
    Runner->>Runner: "Build cursor encoding per record"
    Runner->>DB: "Optional COUNT(*)"
    Runner-->>Caller: "Records + PageInfo + Cursors (+ Total)"
```

**Diagram sources**
- [find_many.rs:63-268](file://rust/crates/server/src/query/runner/find_many.rs#L63-L268)
- [find_many.rs:333-520](file://rust/crates/server/src/query/runner/find_many.rs#L333-L520)

**Section sources**
- [find_many.rs:63-268](file://rust/crates/server/src/query/runner/find_many.rs#L63-L268)
- [find_many.rs:333-520](file://rust/crates/server/src/query/runner/find_many.rs#L333-L520)

### Concurrency Control and Global Search Execution
Global search supports concurrent object scans but enforces concurrency boundaries:
- Allowed limit is 100 records.
- Object metadata chunks are processed in groups of five.
- Each object query runs concurrently inside a `JoinSet`.
- Results are collected, sorted by ranking functions and object priority, truncated, and returned with encoded cursors.
- CJK fallback uses ILIKE when the fast vector path returns no results.
- ILIKE fallback applies `statement_timeout` within a transaction to avoid long-running fuzzy queries.

Performance guidance:
- Reduce `limit` for live global search in production dashboards.
- Prefer vector search indexes and proper token configuration for primary paths.
- Tune the ILIKE fallback timeout and measure fallback frequency; persistent fallback indicates missing indexes or non-normalized input.
- Monitor cancellation errors to distinguish timeouts from plan or access failures.

```mermaid
flowchart TD
    EnterSearch["search(pool, schema, objects, args)"] --> LimitCheck{"Limit <= 100?"}
    LimitCheck -->|No| BadLimit["Return BAD_REQUEST"]
    LimitCheck -->|Yes| Chunk["Chunk objects by OBJECT_METADATA_ITEMS_CHUNK_SIZE"]
    Chunk --> Spawn["Spawn JoinSet tasks per object"]
    Spawn --> Collect["Collect ordered results"]
    Collect --> Sort["Sort by rankCD, rank, object priority"]
    Sort --> Truncate["Truncate to args.limit"]
    Truncate --> Encode["Encode cursors and edges"]
    Encode --> MaybeFallback{"Empty results and CJK?"}
    MaybeFallback -->|Yes| IlLike["ILIKE fallback with statement timeout"]
    MaybeFallback -->|No| Return["Return edges"]
    IlLike --> Return
```

**Diagram sources**
- [search.rs:200-417](file://rust/crates/server/src/query/runner/search.rs#L200-L417)

**Section sources**
- [search.rs:200-417](file://rust/crates/server/src/query/runner/search.rs#L200-L417)

### Metadata Cache, Invalidation, and Access Groups
Server-side metadata caching centers on per-workspace flat maps:
- `WorkspaceFlatMapsCache` stores loaded workspace maps and exposes peek, store, invalidate, and invalidate-all methods.
- A miss triggers loading workspace flat maps and inserts a clone into the process-local cache.
- `invalidate_workspace_maps` removes the in-memory map and Redis-stored version key, then rebuilds company access groups.
- Rebuilding logs group count and updated record count on success and logs an error when materialization fails.

Operational notes:
- Cache lifetime is tied to workspace metadata changes rather than time-based expiration.
- Invalidations are cooperative; callers must call the shared invalidation routine.
- Process-local cache is safe through `Mutex` and simple clones for cached objects.
- Monitoring should watch for frequent metadata churn and failed rebuilds.

```mermaid
flowchart TD
    Request["Read metadata for workspace"] --> Peek{"Cached?"}
    Peek -->|Yes| Return["Return clone"]
    Peek -->|No| Load["Load workspace flat maps"]
    Load --> Insert["Insert into WorkspaceFlatMapsCache"]
    Insert --> Return
    Mutate["Metadata write or migration"] --> Invalidate["Call invalidate_workspace_maps"]
    Invalidate --> RedisDel["Delete Redis version key"]
    RedisDel --> Rebuild["Rebuild company access groups"]
    Rebuild --> LogSuccess["Log successful materialization"]
    Rebuild --> LogFailure["Log failed materialization"]
```

**Diagram sources**
- [cache.rs:25-68](file://rust/crates/server/src/metadata/cache.rs#L25-L68)
- [cache.rs:204-240](file://rust/crates/server/src/metadata/cache.rs#L204-L240)

**Section sources**
- [cache.rs:25-68](file://rust/crates/server/src/metadata/cache.rs#L25-L68)
- [cache.rs:204-240](file://rust/crates/server/src/metadata/cache.rs#L204-L240)

### Permission Context Loading and Role Resolution
Permission context carries identity dimensions such as principal kind, workspace IDs, user IDs, API key IDs, agent IDs, and role sets:
- Principal kinds include workspace member, API key, agent, application, and system.
- Loading validates authentication context and resolves roles through direct queries.
- Roles are split between main roles and limiting roles depending on principal type.
- Error handling maps database errors into domain-specific permission errors.

Scalability considerations:
- Frequent permission-context creation without a broader permission cache could generate repeated role-resolution queries.
- Applications should reuse or deduplicate permission context construction when processing related mutations.
- Ensure the database tables used for role resolution have workspace-scoped indexes.

```mermaid
classDiagram
    class PermissionsContext {
        +Option<Uuid> workspace_id
        +PermissionPrincipalKind principal_kind
        +Option<Uuid> user_id
        +Vec<Uuid> main_role_ids
        +Vec<Uuid> limiting_role_ids
        +role_ids() BTreeSet<Uuid>
        +load(pool, auth)
    }

    class AuthContext
    class DatabaseQueries {
        +UserWorkspace lookup
        +RoleTarget lookup
    }

    PermissionsContext --> AuthContext : "reads"
    PermissionsContext --> DatabaseQueries : "executes"
```

**Diagram sources**
- [context.rs:14-45](file://rust/crates/server/src/permissions/context.rs#L14-L45)
- [context.rs:64-143](file://rust/crates/server/src/permissions/context.rs#L64-L143)

**Section sources**
- [context.rs:14-45](file://rust/crates/server/src/permissions/context.rs#L14-L45)
- [context.rs:64-143](file://rust/crates/server/src/permissions/context.rs#L64-L143)

### Frontend Query Cache and Record Indexing
The frontend cache stores query responses keyed by operation name, endpoint, and canonicalized variables:
- Object graph variable serialization sorts map entries so equivalent payloads produce identical keys.
- Query states support idle, loading, success, and error.
- Subscriptions are tracked per entry to enable invalidation.
- A secondary record index maps object-name/id pairs to queries referencing them, enabling targeted cache busting.
- Root-record extraction understands singular nodes, edges, and plain arrays.

Best practices:
- Keep variable payloads minimal and deterministic; avoid floating-point rounding differences.
- Use subscriptions or explicit mutation invalidations after writes.
- Bound overall cache size in higher layers if the application retains very long-lived contexts.

```mermaid
flowchart TD
    Key["Canonicalized QueryKey"] --> Entry["QueryEntry"]
    Entry --> Status["Status: Idle/Loading/Success/Error"]
    Entry --> Subscription["Subscription IDs"]
    Write["Write response"] --> IndexRecords["Index root records"]
    IndexRecords --> ReferenceMap["Bind query references"]
```

**Diagram sources**
- [query_cache.rs:10-54](file://rust/crates/front-core/src/query_cache.rs#L10-L54)
- [query_cache.rs:56-166](file://rust/crates/front-core/src/query_cache.rs#L56-L166)
- [query_cache.rs:168-334](file://rust/crates/front-core/src/query_cache.rs#L168-L334)

**Section sources**
- [query_cache.rs:10-54](file://rust/crates/front-core/src/query_cache.rs#L10-L54)
- [query_cache.rs:168-334](file://rust/crates/front-core/src/query_cache.rs#L168-L334)

### Frontend Metadata Store and Freshness
The frontend metadata store holds multiple entity collections with current/draft payloads and load statuses:
- Minimal initialization opens the UI gate only after object metadata and views are present.
- Collection hashes allow stale-detection and selective refetches.
- Parsing helpers accept both raw arrays and GraphQL-style edge connections.

Operational advice:
- Prefer minimal metadata bootstrap to render early and fetch heavy entities lazily.
- Treat collection hash mismatches as signals to refresh only affected collections.
- Track loading gates for critical UI surfaces to avoid empty-state flicker.

**Section sources**
- [metadata_store.rs:14-23](file://rust/crates/front-core/src/metadata_store.rs#L14-L23)
- [metadata_store.rs:469-554](file://rust/crates/front-core/src/metadata_store.rs#L469-L554)

### Client-Side Permission Context Representation
On the frontend, `PermissionContext` represents feature flags and allows checking access rules:
- Flags are parsed from strings, ignoring unknown values.
- A complete flag map provides deterministic rendering for settings sections and command menu availability.
- Command menu contexts include page type, object metadata ID, core object name, selected record IDs, and panel state.

Optimization insight:
- Computing a full flag map costs O(f) where f is the number of known flags; this is small and deterministic.
- Avoid recomputing contexts repeatedly inside hot UI loops by storing them in component state.

**Section sources**
- [access_context.rs:23-48](file://rust/crates/front-core/src/access_context.rs#L23-L48)
- [access_context.rs:323-412](file://rust/crates/front-core/src/access_context.rs#L323-L412)
- [access_context.rs:200-322](file://rust/crates/front-core/src/access_context.rs#L200-L322)

## Dependency Analysis
Runtime dependencies center on connection pooling, Redis-backed cache keys, and the repository/search runtimes:

```mermaid
graph LR
    AppState["AppState"] --> PgPool["sqlx::PgPool"]
    AppState --> Redis["redis::Client"]
    AppState --> MetadataCache["WorkspaceFlatMapsCache"]
    AppState --> PermissionCache["PermissionCache"]
    FindMany["find_many"] --> Compile["compile_named_parameters"]
    Search["search"] --> Tokio["tokio task::JoinSet"]
    SqlGen["repository/sql"] --> Schema["TableShape/Metadata"]
```

**Diagram sources**
- [state.rs:25-71](file://rust/crates/server/src/state.rs#L25-L71)
- [find_many.rs:333-520](file://rust/crates/server/src/query/runner/find_many.rs#L333-L520)
- [search.rs:200-417](file://rust/crates/server/src/query/runner/search.rs#L200-L417)
- [sql.rs:186-264](file://rust/crates/server/src/query/repository/sql.rs#L186-L264)

**Section sources**
- [state.rs:25-71](file://rust/crates/server/src/state.rs#L25-L71)
- [find_many.rs:333-520](file://rust/crates/server/src/query/runner/find_many.rs#L333-L520)
- [search.rs:200-417](file://rust/crates/server/src/query/runner/search.rs#L200-L417)
- [sql.rs:186-264](file://rust/crates/server/src/query/repository/sql.rs#L186-L264)

## Performance Considerations

### Release Measurement Baselines
Performance claims must name the build, dataset, hardware, concurrency, commands, and date. Current evidence comes from two quiet-host parity-bench runs.

Baseline:
- Date: 2026-11-30 security-updated release.
- Binary: 15 MiB, SHA-256 `4a86f2de57d3a0b00abac59c0368b746f0ea6e880e4c72d5d808f24438e2dcb9`.
- Hardware: macOS 15.7.4 ARM64 Apple M4, 10 logical CPUs, 17.2 GB RAM.
- Command: `tools/parity-bench.py` with 8 workers and 250 requests per scenario.
- Scenarios: `GET /healthz` and unauthenticated `POST /graphql { __typename }`; neither scenario uses the database.

Verified results:
| Scenario | Twenty rps | Nudge rps | Throughput | Twenty p99 | Nudge p99 |
| --- | ---: | ---: | ---: | ---: | ---: |
| `GET /healthz` | 2,492.0 | 3,398.8 | 1.36x | 15.52 ms | 5.35 ms |
| unauthenticated `POST /graphql { __typename }` | 1,313.2 | 8,845.8 | 6.74x | 92.53 ms | 1.86 ms |

The healthz path improves throughput by 1.36x compared with Twenty while dropping p99 latency from 15.52 ms to 5.35 ms. The GraphQL path shows a 6.74x throughput gain with p99 latency of 1.86 ms. Both sides returned zero errors, and the binary passed the `findMany-first2` parity check with an authenticated People page load showing no console errors or failed requests.

Earlier measurements from commit `dc96d4c` show WASM size at 3.47 MB and cold navigation metrics, but the healthz and GraphQL results above remain the authoritative release-performance baselines because they were captured with quiet-host concurrency and include SHA-256 verification.

[No sources needed since this section cites existing documented release measurements]

### Webhook Queue Latency and Per-Webhook Rate-Limit Behavior
The webhook queue probe was exercised against isolated Postgres and Redis with a local HTTP sink.

Observed behavior:
- 30 `createCompany` mutations with 10 workers produced 30 deliveries in 881 ms (34.0/s). Event-to-receiver latency was p50 122.28 ms, p95 245.23 ms, and p99/max 245.26 ms.
- All 30 event IDs were unique; HMAC signatures, event names, record IDs, and secret omission checks passed.
- A 200-record/20-worker run delivered 123 events within 60 seconds. After the initial burst, delivery slowed to roughly one every 1.09 seconds, consistent with the configured per-webhook rate limit rather than worker starvation.
- A 200-record `createCompanies` mutation produced zero webhook deliveries. The GraphQL `CreateMany` branch returns records without calling `publish_record`; this is a correctness gap tracked separately, not a queue failure.

Operational interpretation:
- Short-run latency appears acceptable under controlled load, but the p95/p99 range around 245 ms should be validated under realistic event sizes and network targets.
- The post-burst rate stabilizes at the webhook rate limit; increasing workers will not increase throughput beyond that limit for the same webhook.
- Bulk mutations intended to trigger webhooks must publish individual record events; `CreateMany` alone does not emit them.

```mermaid
flowchart TD
    Mutation["createCompanies / createCompany"] --> EventQueue["Event queue"]
    EventQueue --> Worker["Workers"]
    Worker --> Delivery["Receiver HTTP delivery"]
    Delivery --> RateLimit["Per-webhook rate limit"]
    CreateManyPath["GraphQL CreateMany"] --> Records["Returns created records"]
    CreateManyPath -.->|Correctness gap| NoPublish["Does not call publish_record"]
```

**Diagram sources**
- [PERFORMANCE.md:168-177](file://rust/PERFORMANCE.md#L168-L177)

**Section sources**
- [PERFORMANCE.md:160-177](file://rust/PERFORMANCE.md#L160-L177)

### Query-Plan Probe — Missing Partial Sort Index and Index Only Scan Mitigation
The largest existing `person` table in the reference dataset has only 12 rows, so the live six-row People workspace cannot demonstrate hotspot sorting. A session-local temporary table with 100,000 rows matching the same `createdAt`/`deletedAt`/email/name structure and the existing partial unique email index demonstrated three typical plans:

| Scenario | Plan | Execution |
| --- | --- | ---: |
| `ORDER BY createdAt DESC,id ASC LIMIT 60` | Seq Scan + top-N heapsort | 9.543 ms |
| live-row `count(*)` | Seq Scan + aggregate | 7.045 ms |
| three-field `%Dup%` ILIKE search plus sort | Seq Scan + top-N heapsort | 28.293 ms |

Adding a partial index on `(createdAt DESC,id ASC) WHERE deletedAt IS NULL` changed the sort plan to an Index Only Scan and reduced execution to 0.023 ms on the same synthetic dataset.

Practical implications:
- Queries that sort active rows by descending creation time with an immutable tiebreaker can jump from multi-millisecond sequential scans to microseconds when the matching partial index exists.
- Because this test used a session-local temporary table dropped afterward, it documents the hotspot and mitigation but is not a production latency gate.
- Operators should verify whether their active-row workload matches this partial-index shape; otherwise, construct a partial or filtered index aligned with the common predicate prefix.
- When validating, prefer `EXPLAIN (ANALYZE, BUFFERS, FORMAT TEXT)` with a dataset large enough to eliminate transient planner choices, and compare heap tuples scanned and sort memory usage.

[No additional sources needed; this section translates the documented synthetic probe into actionable guidance]

### Database Indexing Strategies
- Full-text search: ensure every searchable object has a `searchVector` column produced by the repository generator. Add a GIN index on this column if query plans show sequential scans.
- Equality filters: add B-tree indexes on common filter columns, including workspace identifiers, relation join keys, and `deletedAt`.
- Composite indexes: prefer `(workspace_id, id)` and similar discriminators for multi-tenant queries. Align order with frequent WHERE clause prefixes.
- Partial/filtered indexes: leverage `WHERE ("deletedAt" IS NULL)` patterns for active-row views where supported by the baseline schema. The documented hotspot shows how a partial index on `(createdAt DESC,id ASC)` can reduce an otherwise expensive top-N heapsort to an Index Only Scan.

Verification technique:
- Use `EXPLAIN (ANALYZE, BUFFERS, FORMAT TEXT)` for representative queries.
- Compare index selectivity for high-cardinality filters.
- Validate that normalization functions like `public.unaccent_immutable` retain usable indexes; sometimes functional indexes or precomputed normalized columns are necessary.

[No sources needed since this section synthesizes indexing principles mapped to existing files]

### Caching Layers
- Process-local metadata cache: use it for rapid workspace metadata access. Call invalidation consistently after schema changes.
- Redis cache keys: maintain stable keys such as `workspace-metadata-version:<workspace_id>` and clear them on metadata mutation.
- Permission context: if role resolution becomes a bottleneck, consider adding a dedicated permission cache keyed by principal and workspace.
- Frontend query cache: canonicalize variables, track subscriptions, and invalidate by record ID after mutations.

[No sources needed since this section aggregates previously analyzed components]

### Query Optimization Patterns
- Efficient filtering: push predicates down to the repository layer; avoid late client-side filtering when dataset size grows.
- Pagination: always use cursor-based navigation. Provide indexes matching the leading order expressions.
- Aggregates: compute totals separately and only when needed; otherwise return cursor-driven pagination without counting the entire result set.

[No sources needed since this section summarizes repository-layer patterns]

### Memory Management and Async Task Coordination
- Tokio task coordination: global search spawns limited concurrent tasks and collects results in insertion-order buffers before sorting.
- Batch sizes: `OBJECT_METADATA_ITEMS_CHUNK_SIZE` caps object-concurrency bursts.
- Connection pooling: `PgPoolOptions` configures maximum connections and acquire timeouts; pool connections set schema search paths during connection setup.
- Garbage collection and lifecycle: Rust uses ownership and `Mutex`/`Arc`-based sharing rather than manual garbage collection. Long-lived caches rely on explicit invalidation calls.

[No sources needed since this section provides conceptual guidance based on referenced modules]

### Frontend Frame, Heap, and Layout Stability — 2026-11-30 Overlay Measurements
Commit `dc96d4c` released WASM of 3,473,702 bytes (3.31 MiB) with JS glue of 67,610 bytes and CSS distributed across five emitted stylesheets. The reported browser metrics are important evidence for overlay stability, not standalone performance guarantees.

Verified bundle and startup observations:
- Release bundle: WASM SHA-256 `e51f8e63f45c98fc1980e02e6ec1938da63bfd54a329bab0d93ec0fabcfb2408`, JS glue 67,610 bytes, CSS 255,644 bytes.
- Cold `/objects/people` reload: response end 7.9 ms, DOMContentLoaded 28.0 ms, first paint/first contentful paint 188 ms, 421 DOM nodes, 2.87 MB used JS heap, 25 resources totalling 1,261,171 transferred bytes.
- Idle frames: 240 sampled frames with p50 13.3 ms, p95 15.0 ms, p99 15.3 ms, worst 15.4 ms, 0 frames above 50 ms, and 0 long tasks.

Overlay stability findings:
- View picker open/close: 120 frames sampled in each state with p50 13.3 ms, p95 14.7–14.9 ms, p99/worst 15.2 ms, 0 frames above 50 ms; Escape closed the menu.
- Repeated view-picker cycles: 20 open/close cycles kept DOM nodes stable at 421 and moved the JS heap from 2.81 MB to 2.76 MB, indicating no monotonic growth.
- Twenty command-menu cycles: DOM nodes remained at 421; two 10-cycle heap samples moved 3.04→3.19 MB then 3.34→2.89 MB, with p99 15.3 ms and 0 long tasks.
- Layout shifts: ten view-picker cycles recorded a total layout-shift score of 0.0101 and a maximum shift of 0.0099.
- Network load: 20 authenticated fetch/XHR requests; all 26 observed network entries returned 2xx with no console errors or failed requests. The only warning was the existing Chromium `integrity` preload warning.
- Build warnings: the build still reports the known missing `target_features` warning caused by `strip = true`.

Operational conclusion:
- The overlay surface does not exhibit unstable frame times, DOM-node growth, or monotonic memory growth in these controlled cycles.
- These results are single-browser, cold-reload measurements and do not replace long-duration memory-profiling, N+1 query analysis, or network-waterfall measurement.
- Any further bundle-splitting or lazy-loading strategy should preserve icon coverage and be evaluated against frame-time and layout-shift budgets.

[No additional sources needed; this section consolidates the documented frontend overlay results into operational guidance]

### Email Queue Retry Behavior
A verification-email probe exercised retry semantics against a local SMTP sink returning `451` twice and `250` successfully on the third attempt. Observed delivery timings show delays of approximately 4,822 ms and 6,086 ms before the accepted delivery at 10,909 ms. Subject content was present and credentials or tokens were not logged.

This confirms observable retry sequencing, but it is a single-path observation and does not establish retry-backoff formulas, exponential factors, dead-letter policies, or worker saturation thresholds.

[No additional sources needed; this section restates the documented probe outcome]

### Monitoring Approaches
Recommended metrics and observability targets:
- Database latency distributions for slow queries.
- Query-plan changes over time, especially transitions from index scans or index-only scans to sequential scans.
- Metadata-cache hit rate, invalidation frequency, and rebuild-success rates.
- Permission-context load latency and role-query frequencies.
- Frontend cache hit ratios, subscription churn, and stale-detection events.
- Search fallback percentage and ILIKE timeout cancellation rates.
- Parity benchmark scores for `GET /healthz` and unauthenticated GraphQL endpoints.
- Webhook event-to-delivery latency percentiles, per-webhook rate-limit pacing, and retry outcomes.

Measurement locations to instrument:
- Repository query execution wrappers.
- Metadata cache load-and-insert path.
- Permission context loader and role queries.
- Global search executor and fallback branch.
- Webhook queue dispatch and worker loop.
- Frontend bundle initialization and overlay interaction profiling.

[No sources needed since this section proposes general instrumentation]

### Scalability Considerations
- Large datasets: partition workload by workspace; avoid unbounded full-table scans and favor indexed filters.
- Connection limits: tune `max_connections` in connection pool options to match expected concurrent queries and database capacity.
- Concurrent requests: keep global-search worker pools bounded; use cursor pagination and small page sizes.
- Cache contention: serialize cache writes with mutex guards already present; avoid holding locks during expensive I/O outside locked regions.
- Webhook scaling: remember that per-webhook rate limits bound delivery pacing; additional workers help recover backlog but do not override the per-webhook limit.

[No sources needed since this section provides architectural scaling guidance]

## Troubleshooting Guide

### Slow Full-Text Search
Symptoms:
- Search results take excessive time or fall back to ILIKE often.

Checks:
- Verify that each searchable object has a properly constructed `searchVector`.
- Run `EXPLAIN` with and without search terms.
- Check that function calls and collation are predictable and that text transformation matches the vector-builder logic.

**Section sources**
- [tsvector.rs:28-68](file://rust/crates/server/src/workspace_migrations/tsvector.rs#L28-L68)
- [search.rs:485-600](file://rust/crates/server/src/query/runner/search.rs#L485-L600)

### Missing Cursor Navigation Behavior
Symptoms:
- Page info is inconsistent or next-page detection fails.

Checks:
- Confirm that `ORDER BY` contains at least one indexed column plus an immutable tiebreaker.
- Verify that the extra row fetch is preserved in query construction.
- Ensure the cursor encodes all ordering columns.

**Section sources**
- [find_many.rs:333-520](file://rust/crates/server/src/query/runner/find_many.rs#L333-L520)

### Stale Metadata or Missing Objects
Symptoms:
- UI does not reflect newly created objects or changed layouts.

Checks:
- Ensure metadata invalidation is called.
- Verify Redis version key deletion.
- Watch rebuild logs for access-group materialization failures.

**Section sources**
- [cache.rs:204-240](file://rust/crates/server/src/metadata/cache.rs#L204-L240)

### Excessive Database Connections or Timeouts
Symptoms:
- Request latency increases and connection acquisition stalls.

Checks:
- Increase `max_connections` carefully and monitor saturation.
- Reduce per-request concurrency in global search.
- Shorten long-running queries; use statement timeouts where supported.

**Section sources**
- [state.rs:25-71](file://rust/crates/server/src/state.rs#L25-L71)
- [search.rs:585-600](file://rust/crates/server/src/query/runner/search.rs#L585-L600)

### Webhook Deliveries Do Not Appear for Bulk Mutations
Symptoms:
- Individual webhook-producing mutations deliver normally, but `createCompanies` produces none.

Checks:
- Confirm that `publish_record` is invoked for events that should trigger the webhook receiver.
- Remember that the current GraphQL `CreateMany` branch returns created records without calling `publish_record`.
- Inspect webhook payload uniqueness, HMAC validity, event names, record IDs, and secret configuration.
- Investigate per-webhook rate-limit pacing if deliveries start and then slow to approximately one per second under sustained load.

**Section sources**
- [PERFORMANCE.md:160-177](file://rust/PERFORMANCE.md#L160-L177)

### Frontend Overlay Shows Layout Shift or Heap Growth
Symptoms:
- Open/close menus causes layout-shift scores, repeated DOM mutations, or growing JS heap.

Checks:
- Reproduce the documented cycle pattern: view-picker open/close, repeated overlays, Twenty command-menu cycles, and escape-triggered close.
- Record DOM node count, JS heap, frame time distribution, long-task count, and layout-shift score.
- Compare against the documented baselines: 421 DOM nodes, 0 frames above 50 ms, stable or decreasing heap after repeated interactions, and small layout-shift scores.
- Distinguish isolated bundle/build warnings, such as the known missing `target_features` warning from `strip = true`, from runtime instability.

**Section sources**
- [PERFORMANCE.md:90-135](file://rust/PERFORMANCE.md#L90-L135)

### Release Measurements Not Comparable
Symptoms:
- Reported throughput or latency differs significantly from documentation.

Checks:
- Confirm the reported binary commit or SHA-256 matches the documented baseline.
- Confirm the environment is quiet, not debug, and not under external load.
- Reproduce with `tools/parity-bench.py` using 8 workers and 250 requests per scenario.
- Compare against `GET /healthz` and unauthenticated `POST /graphql { __typename }`, which do not exercise the database.

**Section sources**
- [PERFORMANCE.md](file://rust/PERFORMANCE.md)

## Conclusion
Nudge’s performance model relies on controlled SQL generation, cursor pagination, process-local metadata caching, Redis-driven invalidation, bounded concurrency, and strong separation between fast full-text search and slower fuzzy fallback. Operators should focus on verifying index coverage for search vectors and filter/join predicates, ensuring a partial active-row sort index when `ORDER BY createdAt DESC,id ASC WHERE deletedAt IS NULL` is common, keeping page sizes reasonable, ensuring metadata invalidation propagates, and measuring cache hit rates alongside query latencies. Frontend users gain responsiveness through variable-canonicalized query caches and lightweight metadata bootstrapping.

Current measured baselines establish that the security-updated release handles `GET /healthz` at 1.36× Twenty throughput with p99 latency reduced from 15.52 ms to 5.35 ms, and handles unauthenticated GraphQL at 6.74× Twenty throughput with p99 latency of 1.86 ms. The `dc96d4c` frontend bundle demonstrates stable view-picker open/close frames, stable DOM node counts, non-monotonic heap movement, bounded command-menu heap movement, low layout-shift scores, and clean network responses. Remaining required measurements include N+1 query counts, `EXPLAIN (ANALYZE, BUFFERS)` analysis of record/list/relation paths, webhook queue worker throughput beyond the initial burst, long-list render counts, extended overlay memory growth, and full network waterfalls. Existing concerns about dialog and popover listener ownership, triple-authenticated record-metadata requests per route navigation, embedding the full 4,187-icon catalog, and the `createCompanies` correctness gap should continue influencing future optimization decisions.