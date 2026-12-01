# Server Core & Lifecycle

<cite>
**Referenced Files in This Document**
- [main.rs](file://rust/crates/server/src/main.rs)
- [config.rs](file://rust/crates/core/src/config.rs)
- [error.rs](file://rust/crates/core/src/error.rs)
- [state.rs](file://rust/crates/server/src/state.rs)
- [migrate.rs](file://rust/crates/server/src/db/migrate.rs)
- [routes/mod.rs](file://rust/crates/server/src/routes/mod.rs)
- [health.rs](file://rust/crates/server/src/routes/health.rs)
- [middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [rest.rs](file://rust/crates/server/src/query/entry/rest.rs)
- [mod.rs (email)](file://rust/crates/server/src/email/mod.rs)
- [worker.rs (workspace migrations)](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [Cargo.toml](file://rust/crates/server/Cargo.toml)
- [layout.rs](file://rust/crates/front-app/src/layout.rs)
- [drawer-tabs.css](file://rust/crates/front-app/assets/drawer-tabs.css)
- [index.html](file://rust/crates/front-app/index.html)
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
This document explains Nudge’s Rust server core and application lifecycle. It covers the Axum HTTP router, middleware pipeline, shared application state, workspace startup procedures, database connection pooling with SQLx, Redis client configuration, background worker orchestration, environment-variable configuration through `nudge-core`, service registration during bootstrap, request processing flow, error handling, logging setup, and graceful shutdown. It also documents how the frontend shell layout changes — for example the `/settings*` drawer tab mode that repositions the header band into the navigation drawer column at wide breakpoints — relate to the routes served by the backend.

The server exposes:
- A health check route for readiness probes.
- Authentication routes.
- GraphQL endpoints under `/graphql`.
- REST query endpoints under `/rest`.
- Static frontend asset routing.

Background work includes email delivery, webhook dispatching, session cleanup, upload cleanup, and deferred workspace migration operations.

## Project Structure
The server crate is a binary built from `rust/crates/server/src/main.rs` and depends on the shared `nudge-core` library for configuration and core error types. The front-end entry point is `rust/crates/front-app/index.html`, which loads generated CSS files including `assets/drawer-tabs.css` and starts the Leptos-based application whose layout logic lives in `rust/crates/front-app/src/layout.rs`.

```mermaid
graph TB
    Binary["nudge-server binary"]
    Main["main.rs<br/>process bootstrap"]
    Config["core::Config<br/>environment variables"]
    State["AppState<br/>shared services"]
    Database["PostgreSQL via SQLx PgPool"]
    Redis["Redis client"]
    Router["Axum Router<br/>HTTP routes"]
    Workers["Background workers<br/>email, webhooks,<br/>session, upload,<br/>deferred workspace ops"]

    Binary --> Main
    Main --> Config
    Main --> State
    State --> Database
    State --> Redis
    Main --> Router
    Router --> Workers
```

**Diagram sources**
- [main.rs:1-108](file://rust/crates/server/src/main.rs#L1-L108)
- [config.rs:1-229](file://rust/crates/core/src/config.rs#L1-L229)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [routes/mod.rs:1-150](file://rust/crates/server/src/routes/mod.rs#L1-L150)

**Section sources**
- [Cargo.toml:1-55](file://rust/crates/server/Cargo.toml#L1-L55)
- [main.rs:1-108](file://rust/crates/server/src/main.rs#L1-L108)
- [index.html:96-107](file://rust/crates/front-app/index.html#L96-L107)

## Core Components
- **Configuration:** The `nudge-core::Config` struct reads process environment variables and validates them into typed values such as ports, URLs, token lifetimes, cache settings, storage paths, and security flags. Missing required values produce explicit configuration errors.
- **Application State:** `AppState` owns the PostgreSQL pool, Redis client, signed JWT verifier/signer, signing key manager, metadata cache, permission cache, and an event stream registry. It is cloned cheaply per request through `Arc`.
- **Database Layer:** `PgPoolOptions` creates a pooled SQLx client configured with max connections and acquisition timeout. Per connection, it sets `search_path` to `core, public` so schema resolution uses the expected namespace.
- **Redis Client:** Opened once from `redis_url`; reused across workers and handlers.
- **Routing and Middleware:** The root Axum `Router` nests API modules, installs a cookie-session CSRF layer, enables Brotli and Gzip compression, registers static frontend serving, and attaches `AppState` for handler access.
- **Frontend Shell Layout:** The front end applies the `is-settings-view` class on `.workspace-shell` when the current path matches `/settings*`. At ≥ 769 px this suppresses the `.app-header` band and shifts `.workspace-main` to span the full content grid column starting at y=0. Record routes remain unaffected; only the settings shell mode reflows the drawer.
- **Drawer Tab Switcher:** The top-of-drawer switcher bar (`drawer-tab-switcher`) contains the Home and Settings tabs, wired to `DrawerTab`/`drawer_tab_matches_path` and styled with a transparent active background and a 4px gap between items. In collapsed rail mode the label width shrinks to 0.
- **Background Workers:** Email delivery, webhook dispatching, session cleanup, upload cleanup, and deferred workspace migrations are installed or spawned at bootstrap.

**Section sources**
- [config.rs:1-229](file://rust/crates/core/src/config.rs#L1-L229)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [layout.rs:62-67](file://rust/crates/front-app/src/layout.rs#L62-L67)
- [layout.rs:255-259](file://rust/crates/front-app/src/layout.rs#L255-L259)
- [drawer-tabs.css:1-76](file://rust/crates/front-app/assets/drawer-tabs.css#L1-L76)
- [drawer-tabs.css:90-135](file://rust/crates/front-app/assets/drawer-tabs.css#L90-L135)
- [drawer-tabs.css:224-240](file://rust/crates/front-app/assets/drawer-tabs.css#L224-L240)

## Architecture Overview
The bootstrap sequence connects infrastructure, applies migrations, configures drivers, installs background tasks, builds the HTTP router, binds TCP, and starts Axum with graceful shutdown.

```mermaid
sequenceDiagram
    participant OS as "Operating System"
    participant Main as "main.rs"
    participant Cfg as "core::Config"
    participant AppState as "AppState"
    participant DB as "PostgreSQL / SQLx"
    participant R as "Redis"
    participant M as "Migrations"
    participant W as "Workers"
    participant AX as "Axum HTTP Server"

    OS->>Main: Process start
    Main->>Cfg: Config::from_env()
    CFG-->>Main: Config
    Main->>AppState: connect(Config)
    AppState->>DB: Connect with PgPoolOptions
    DB-->>AppState: PgPool
    AppState->>R: open(redis_url)
    R-->>AppState: Client
    AppState-->>Main: AppState
    Main->>M: run(&AppState)
    M->>DB: Apply core migrations
    DB-->>M: Done
    Main->>W: Install email/webhook workers
    Main->>AX: Serve listener with shutdown hook
    AX-->>OS: Listening
```

**Diagram sources**
- [main.rs:1-108](file://rust/crates/server/src/main.rs#L1-L108)
- [config.rs:1-229](file://rust/crates/core/src/config.rs#L1-L229)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [migrate.rs:1-29](file://rust/crates/server/src/db/migrate.rs#L1-L29)

## Detailed Component Analysis

### Request Processing Flow
HTTP requests enter Axum and follow this path:

1. Connection arrives at the bound address.
2. Root router selects the route group.
3. Cookie-session CSRF middleware adds authenticated context when applicable.
4. Compression layer may compress responses.
5. Nested routers handle `/auth`, `/metadata`, `/graphql`, `/rest`, and static files.
6. Handlers read `AppState` and perform domain logic against PostgreSQL, Redis, or filesystem resources.
7. Unauthorized requests are rejected by auth middleware; unknown paths fall back to a 404 response or serve static frontend assets where possible.

On the client side, the loaded index page instantiates the Leptos app. When the URL resolves to a `/settings*` route, the layout component applies the `is-settings-view` modifier on `.workspace-shell`, which moves the header band into the navigation drawer column at wide screens while record routes preserve the default shell structure.

```mermaid
flowchart TD
    Incoming["HTTP request"]
    Root["Root router"]
    CSRF["CSRF + session context middleware"]
    Compress["Compression layer"]
    AuthRoutes["Auth routes"]
    MetaRoute["Metadata routes"]
    Gql["GraphQL /graphql"]
    Rest["REST /rest"]
    Static["Static frontend routing"]
    Shell["Frontend shell layout"]
    Fallback["404 fallback / index.html"]

    Incoming --> Root
    Root --> CSRF
    CSRF --> Compress
    Compress --> AuthRoutes
    Compress --> MetaRoute
    Compress --> Gql
    Compress --> Rest
    Compress --> Static
    Static --> Shell
    Shell --> Fallback
    AuthRoutes --> Fallback
    MetaRoute --> Fallback
    Gql --> Fallback
    Rest --> Fallback
```

**Diagram sources**
- [routes/mod.rs:1-150](file://rust/crates/server/src/routes/mod.rs#L1-L150)
- [layout.rs:62-67](file://rust/crates/front-app/src/layout.rs#L62-L67)

**Section sources**
- [routes/mod.rs:1-150](file://rust/crates/server/src/routes/mod.rs#L1-L150)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)

### Axum Router Setup and Middleware Pipeline
- The root `router(state)` function creates the main `Router`.
- Routes include `/healthz`, authentication routes, `/metadata`, `/graphql`, and `/rest`.
- `.layer(middleware::from_fn_with_state(...csrf))` attaches cookie-based session CSRF protection while providing `AppState`.
- `.fallback(not_found_fallback)` serves static assets for non-directory GET/HEAD requests and returns JSON for other methods.
- `.layer(CompressionLayer::new().br(true).gzip(true))` enables Brotli and Gzip.
- `.merge(crate::file::router())` registers file download and upload routes.
- `.with_state(state)` injects shared `AppState`.

Frontend file serving:
- Uses the `NUDGE_FRONTEND_DIST` directory, defaulting to a relative front-app dist path.
- Validates requested paths to prevent parent traversal.
- Sets content type and cache headers based on extension.

**Section sources**
- [routes/mod.rs:1-150](file://rust/crates/server/src/routes/mod.rs#L1-L150)

### Application State Management
`AppState` centralizes long-lived resources:

| Field | Purpose | Ownership |
|---|---|---|
| `config` | Shared immutable runtime configuration | `Arc<Config>` |
| `core_pool` | PostgreSQL connection pool | `PgPool` |
| `redis` | Redis client | `Client` |
| `signing_keys` | Encrypt/decrypt or rotate signing keys per database-backed manager | `Arc<SigningKeyManager>` |
| `jwt` | JWT verify/sign service using app secret and dynamic signing keys | `Arc<JwtService>` |
| `metadata_cache` | Workspace flat maps metadata cache | `Arc<WorkspaceFlatMapsCache>` |
| `permission_cache` | Permission-related caches | `Arc<PermissionCache>` |
| `event_streams` | Live-event stream registry | `EventStreamRegistry` |

Connection pool initialization:
- Max connections come from `pg_pool_max_connections`.
- Acquisition timeout is 10 seconds.
- After every connection, the `search_path` is set to `core, public`.

**Section sources**
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)

### Database Connection Pooling with SQLx
SQLx manages a reusable pool of Postgres connections:

- `PgPoolOptions::new()` applies maximum connections and acquisition timeout.
- An `after_connect` hook runs SQL after each new connection is acquired.
- Health checks use `SELECT 1` against the same pool.
- Migration runner opens a separate single connection to apply SQLx migrations under the `public` schema unless migrations are skipped.

Configuration entry points:
- `PG_DATABASE_URL`: required DSN.
- `PG_POOL_MAX_CONNECTIONS`: optional pool size.
- `SKIP_MIGRATIONS`: skips migrations for development convenience.

**Section sources**
- [state.rs:17-45](file://rust/crates/server/src/state.rs#L17-L45)
- [migrate.rs:1-29](file://rust/crates/server/src/db/migrate.rs#L1-L29)
- [health.rs:24-40](file://rust/crates/server/src/routes/health.rs#L24-L40)

### Redis Client Configuration
- Redis is initialized from `REDIS_URL`.
- Used by authentication sessions, rate limiting, caching, email queueing, webhook queues, and health checks.
- Health probe obtains a multiplexed connection and executes `PING`.

**Section sources**
- [state.rs:39-46](file://rust/crates/server/src/state.rs#L39-L46)
- [health.rs:42-61](file://rust/crates/server/src/routes/health.rs#L42-L61)

### Frontend Shell Layout for Settings Routes
The front-end shell adapts its grid and header visibility when the user navigates to settings.

- Path detection: `drawer_tab_matches_path` returns `"settings"` for any path beginning with `/settings`, otherwise `"home"`.
- Active mode signal: `is_settings_tab` derives from the current URL path.
- Modifier class: the wrapper element with class `workspace-shell` receives `class:is-settings-view=move || is_settings_tab.get()`.
- Header hiding: at ≥ 769 px the rules `body.workspace-shell.is-settings-view .app-header { display: none; }` remove the global header band.
- Content reflow: at ≥ 769 px `body.workspace-shell.is-settings-view .workspace-main` spans `grid-column: 2 / -1` and `grid-row: 1 / -1`, letting settings content begin at y = 0 within the main grid area.
- Records behavior: because this selector targets the `is-settings-view` modifier, record views on `/objects/*` keep the normal header plus two-column layout unchanged.

```mermaid
flowchart LR
    URL["Current URL path"]
    Matcher["drawer_tab_matches_path"]
    Mode["is_settings_tab"]
    Modifier[".workspace-shell.is-settings-view"]
    Header[".app-header"]
    Main[".workspace-main"]

    URL --> Matcher
    Matcher --> Mode
    Mode --> Modifier
    Modifier --> Header
    Modifier --> Main
```

**Diagram sources**
- [layout.rs:62-67](file://rust/crates/front-app/src/layout.rs#L62-L67)
- [layout.rs:255-259](file://rust/crates/front-app/src/layout.rs#L255-L259)
- [drawer-tabs.css:116-135](file://rust/crates/front-app/assets/drawer-tabs.css#L116-L135)

**Section sources**
- [layout.rs:62-67](file://rust/crates/front-app/src/layout.rs#L62-L67)
- [layout.rs:255-259](file://rust/crates/front-app/src/layout.rs#L255-L259)
- [drawer-tabs.css:116-135](file://rust/crates/front-app/assets/drawer-tabs.css#L116-L135)

### Drawer Tab Switcher Strip
The navigation drawer begins with a compact strip that lets users toggle between Home and Settings modes.

- Container: `<div class="drawer-tab-switcher">` rendered above the navigation object list, with `role="group"` and `aria-label="Navigation modes"`.
- Tabs: two `DrawerTab` instances labelled `Home` and `Settings`, wired to `select_home` and `select_settings`. Navigating away from the active tab is gated so clicking the active tab does nothing.
- Matching: `drawer_tab_matches_path(path)` decides whether the Settings tab should appear active. Tests assert that `/settings` and `/settings/profile` match Settings, while `/objects/people` and `/getting-started` match Home.
- Button markup: the inner button carries class `drawer-tab` with `class:is-active=...`, `aria-label`, `aria-current=active`, and an `on:click` forwarding to the selected navigation callback. When collapsed, the label tooltip wraps the same button.
- Styling: `.drawer-tab-switcher` uses `display: flex`, `gap: var(--t-spacing-0_5)` (4 px), `border-bottom: 1px solid var(--t-border-color-light)`, and height `var(--t-spacing-10)`. Buttons use `background: transparent`, rounded corners, and a hover background of `var(--t-background-transparent-lighter)`.
- Active state: `.drawer-tab.is-active` gains `background: var(--t-background-transparent-light)`, `color: var(--t-font-color-primary)`, `flex-shrink: 1`, and `gap: var(--t-spacing-1)`, widening the button.
- Label animation: `.drawer-tab-label` animates `width` from `0` to `auto` and is hidden by default; it expands only when `.drawer-tab.is-active` is present.
- Collapsed rail layout: inside `.workspace-shell.is-rail`, `.drawer-tab-switcher` stacks vertically, `.drawer-tab` becomes a fixed 32 px square with centered content, and `.drawer-tab.is-active .drawer-tab-label { width: 0 }` collapses the text.
- Responsive mode: at ≤ 768 px the switcher stacks items vertically, removes the border and sets `height: auto`, and inactive tabs become pure icon buttons (`width: 32 px`).
- Reduced motion: `.drawer-tab` and `.drawer-tab-label` transitions are disabled when `prefers-reduced-motion: reduce`.

```mermaid
flowchart TD
    Switcher["drawer-tab-switcher"]
    HomeTab["DrawerTab 'Home'"]
    SettingsTab["DrawerTab 'Settings'"]
    Btn["button.drawer-tab"]
    Icon["span.drawer-tab-icon"]
    Label["span.drawer-tab-label"]
    Tooltip["Tooltip wrapper (collapsed)"]

    Switcher --> HomeTab
    Switcher --> SettingsTab
    HomeTab --> Btn
    SettingsTab --> Btn
    Btn --> Icon
    Btn --> Label
    Btn --> Tooltip
```

**Diagram sources**
- [layout.rs:93-147](file://rust/crates/front-app/src/layout.rs#L93-L147)
- [layout.rs:305-312](file://rust/crates/front-app/src/layout.rs#L305-L312)
- [drawer-tabs.css:1-76](file://rust/crates/front-app/assets/drawer-tabs.css#L1-L76)
- [drawer-tabs.css:270-340](file://rust/crates/front-app/assets/drawer-tabs.css#L270-L340)

**Section sources**
- [layout.rs:62-67](file://rust/crates/front-app/src/layout.rs#L62-L67)
- [layout.rs:93-147](file://rust/crates/front-app/src/layout.rs#L93-L147)
- [layout.rs:152-157](file://rust/crates/front-app/src/layout.rs#L152-L157)
- [layout.rs:305-312](file://rust/crates/front-app/src/layout.rs#L305-L312)
- [drawer-tabs.css:1-76](file://rust/crates/front-app/assets/drawer-tabs.css#L1-L76)
- [drawer-tabs.css:224-240](file://rust/crates/front-app/assets/drawer-tabs.css#L224-L240)
- [drawer-tabs.css:270-361](file://rust/crates/front-app/assets/drawer-tabs.css#L270-L361)

### Background Worker Orchestration
At application bootstrap, several asynchronous workers are installed or spawned:

| Worker | Initialization | Behavior |
|---|---|---|
| Email delivery | `email::worker::install` | Installed if an email driver is configured. |
| Webhook dispatching | `webhook::install_webhook_dispatcher` | Installs a dispatcher that processes queued webhooks. |
| Session cleanup | `tokio::spawn(auth::session::cleanup_loop)` | Periodically cleans expired sessions. |
| Upload cleanup | `tokio::spawn(file::upload::cleanup_loop)` | Periodically removes stale uploads. |
| Deferred workspace migrations | `workspace_migrations::worker::spawn_deferred_worker` | Polls pending operations and executes them with backoff and jitter. |

The deferred workspace worker:
- Polls at ~5-second intervals with up-to-500-microsecond jitter.
- Performs periodic stale-in-progress recovery.
- Claims a batch of queued operations per workspace.
- Stops gracefully when signaled.

**Section sources**
- [main.rs:41-74](file://rust/crates/server/src/main.rs#L41-L74)
- [mod.rs (email):1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [worker.rs (workspace migrations):1-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L197)

### Environment Variable Configuration
`nudge-core::Config::from_env` maps environment variables into strongly typed fields. Required variables fail fast during configuration loading; optional variables fall back to defaults.

Key environments include:

| Environment variable | Default behavior | Meaning |
|---|---:|---|
| `NODE_ENV` | Production | Runtime mode; only development, production, and test are accepted. |
| `NODE_PORT` | `3000` | Port Axum binds to. |
| `SERVER_URL` | `http://localhost:3000` | Server URL used in generated links. |
| `PG_DATABASE_URL` | Required | PostgreSQL connection string. |
| `PG_POOL_MAX_CONNECTIONS` | `10` | Maximum SQLx Postgres pool connections. |
| `REDIS_URL` | Required | Redis DSN. |
| `REDIS_CACHE_PREFIX` | Empty string | Optional prefix for Redis cache keys. |
| `APP_SECRET` | Required | Application secret used for JWT signing. |
| `ENCRYPTION_KEY` | Optional | Primary encryption key; falls back to app secret if missing. |
| `FALLBACK_ENCRYPTION_KEY` | Optional | Secondary rotation-friendly key. |
| Token lifetime variables | Various defaults | Control access, refresh, login, workspace-agnostic, and reuse-grace durations. |
| Session lifetime variables | Long defaults | Absolute and idle session timeouts. |
| `FRONTEND_URL` | Falls back to `SERVER_URL` or `http://localhost:3000` | Frontend URL consumed by clients. |
| Cookie variables | Lax same-site; empty allowed origins | Cookie policy configuration. |
| Feature flags | False unless otherwise noted | Cloudflare geolocation, locked workspace schema DDL, icon allowance, search fallback timeout. |
| `FILE_TOKEN_EXPIRES_IN` | 24 hours | Signed file URL expiration. |
| `STORAGE_LOCAL_PATH` | `.local-storage` | Local file storage path. |

Durations support numeric seconds plus `s`, `m`, `h`, or `d` suffixes. Validation rejects zero or unrecognized duration formats.

**Section sources**
- [config.rs:1-229](file://rust/crates/core/src/config.rs#L1-L229)
- [error.rs:1-22](file://rust/crates/core/src/error.rs#L1-L22)

### Service Registration During Bootstrap
During `main`:
1. Configuration is loaded.
2. Tracing is initialized.
3. `AppState::connect` builds PostgreSQL and Redis dependencies.
4. Core migrations run before normal requests.
5. Email driver configuration is applied.
6. Background workers are installed.
7. Routes are constructed with shared state.
8. TCP listener is bound and Axum serves with graceful shutdown.

This means all service registrations occur before the HTTP server begins accepting requests, ensuring consistent initialization order and avoiding races between listeners and shared state.

**Section sources**
- [main.rs:22-74](file://rust/crates/server/src/main.rs#L22-L74)

### Authentication Middleware and Context
Authentication is implemented as an Axum extractor over `AppState`. It supports:
- Bearer tokens containing a valid JWT verified through `JwtService`.
- Session cookies resolved through session lookup.
- Multiple token types: API keys, workspace-agnostic tokens, access tokens, and playground tokens.

The extractor produces an `AuthContext` including:
- User identity.
- Workspace identity.
- API key identity.
- Agent and provider hints.
- Impersonation flag.

Authorization decisions downstream use these fields together with permissions caches and workspace state.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Router as "Axum Router"
    participant CSurf as "Session CSRF middleware"
    participant Extractor as "AuthContext extractor"
    participant JWT as "JwtService"
    participant Session as "Session store"
    participant Handler as "Route handler"

    Client->>Router: HTTP request
    Router->>CSurf: Run CSRF/session layer
    CSurf->>Extractor: Extract authentication context
    alt Bearer token
        Extractor->>JWT: Verify JWT
        JWT-->>Extractor: Valid payload
    else Session cookie
        Extractor->>Session: Resolve session
        Session-->>Extractor: Resolved payload
    end
    Extractor-->>Handler: AuthContext
    Handler-->>Client: Response
```

**Diagram sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)

**Section sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [routes.rs:1-200](file://rust/crates/server/src/auth/routes.rs#L1-L200)

### Error Handling Strategy
Errors propagate through layered boundaries:

- **Startup failures:** The bootstrap uses `anyhow::Context` to attach readable context around configuration loading, connection building, migration execution, worker installation, listener binding, and server lifecycle.
- **Environment validation:** `nudge-core::Error` distinguishes missing required environment values, invalid parsed values, database errors, Redis errors, migration errors, and I/O errors.
- **Authentication rejection:** The auth extractor returns `AuthError`, which routes are converted into structured rejections or JSON bodies. GraphQL handlers map authentication problems to GraphQL-compatible errors.
- **Health reporting:** The health endpoint probes PostgreSQL and Redis, logging failures instead of failing the process. Its status remains operational even if backend components are unhealthy, giving external systems visibility into readiness.
- **Background workers:** Worker loops record warnings rather than crash the process on transient operation failures.

**Section sources**
- [main.rs:22-108](file://rust/crates/server/src/main.rs#L22-L108)
- [error.rs:1-22](file://rust/crates/core/src/error.rs#L1-L22)
- [health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)

### Logging Setup
Logging uses `tracing-subscriber`:
- The filter is built from `RUST_LOG` via `EnvFilter::try_from_default_env`.
- If that environment value cannot be read, the filter defaults to `info` level.
- Global subscriber initialization happens immediately after configuration load.

Log statements capture context around errors and events such as port exposure, worker installation, startup health issues, and shutdown signals.

**Section sources**
- [main.rs:100-108](file://rust/crates/server/src/main.rs#L100-L108)

### Graceful Shutdown Procedure
Shutdown handling:
- On Unix, both `Ctrl+C` and `SIGTERM` are observed through Tokio signal utilities.
- Non-Unix builds observe only interrupt signals.
- When either signal arrives, the server stops accepting new work and drains active requests.
- After the HTTP server stops, email worker shutdown is awaited to allow pending delivery work to drain.
- Shutdown is logged once the signal is received.

```mermaid
sequenceDiagram
    participant Sig as "Signal handler"
    participant AX as "Axum server"
    participant Email as "Email worker"

    Sig->>AX: Shut down
    Note over AX: Stop accepting new connections<br/>Complete in-flight requests
    AX-->>Sig: Stopped
    Sig->>Email: Await completion
    Email-->>Sig: Drained
```

**Diagram sources**
- [main.rs:108-108](file://rust/crates/server/src/main.rs#L108-L108)

**Section sources**
- [main.rs:74-108](file://rust/crates/server/src/main.rs#L74-L108)

## Dependency Analysis
High-level runtime dependencies:

```mermaid
graph LR
    Main_rs["main.rs"]
    CoreConfig["nudge-core::Config"]
    CoreError["nudge-core::Error"]
    AppState_rs["AppState"]
    Sqlx["sqlx"]
    Redis_rs["redis"]
    Axum_rs["axum"]
    TowerHttp["tower-http"]

    Main_rs --> CoreConfig
    Main_rs --> AppState_rs
    AppState_rs --> Sqlx
    AppState_rs --> Redis_rs
    Main_rs --> Axum_rs
    Main_rs --> TowerHttp
    CoreConfig --> CoreError
```

**Diagram sources**
- [main.rs:1-108](file://rust/crates/server/src/main.rs#L1-L108)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [Cargo.toml:1-55](file://rust/crates/server/Cargo.toml#L1-L55)

Key coupling characteristics:
- `main.rs` coordinates infrastructure and lifecycle but delegates most domain logic to modules mounted under the router.
- `AppState` couples all cross-cutting services behind `Arc`, creating lightweight per-request references.
- Routes depend on `auth::middleware::AuthContext`, keeping authentication concerns decoupled from business route implementations.
- Background workers share `AppState`, allowing them to execute domain work without tight coupling to individual module internals.

**Section sources**
- [routes/mod.rs:1-150](file://rust/crates/server/src/routes/mod.rs#L1-L150)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)

## Performance Considerations
- Use `PG_POOL_MAX_CONNECTIONS` to tune concurrent database throughput according to database capacity and workload characteristics.
- Prefer POST-style GraphQL requests or well-formed REST queries to avoid large GET payloads when appropriate; the GraphQL implementation enforces a body size limit to protect memory.
- Compression via Brotli and Gzip is enabled for network payloads.
- Background workers use polling with jitter to reduce thundering-herd effects across instances.
- File listing and avatar signing use task sets to parallelize independent URL sign operations while bounding concurrency at the task-set level.
- Frontend assets are served with immutable cache headers for static files, reducing repeated conditional requests.
- Drawer tab transitions use CSS-only animations tied to `--t-animation-duration-fast` and `--t-animation-duration-normal`; they do not trigger layout recalculation on inactive states because the label width is animated independently from button sizing.

## Troubleshooting Guide

**Server fails to start because of missing environment variables:**
- Check required variables such as `PG_DATABASE_URL`, `REDIS_URL`, and `APP_SECRET`.
- Inspect environment parsing errors produced by configuration loading.

**Database connectivity failures:**
- Confirm `PG_DATABASE_URL` is reachable.
- Review database health logs emitted by the health endpoint or bootstrap step.
- Ensure the `core` and `public` schemas exist, as the connection initializer expects them.

**Migration failures:**
- If migrations are intentionally disabled, set `SKIP_MIGRATIONS=true`.
- Otherwise, review migration output and confirm schema permissions.

**Redis connectivity failures:**
- Verify `REDIS_URL` and network reachability.
- Use the health endpoint to observe Redis ping results.

**Authentication not working:**
- Confirm bearer tokens are present and valid, or session cookies are sent appropriately.
- Verify that `AUTH_COOKIE_SAME_SITE` and `AUTH_COOKIE_ALLOWED_ORIGINS` match client expectations.

**Static frontend assets returning 404:**
- Set `NUDGE_FRONTEND_DIST` to point at the built frontend directory.
- Validate that the requested path does not escape the configured directory.

**Background jobs not executing:**
- Check logs for deferred worker polling errors or stalled workspace passes.
- Ensure PostgreSQL rows represent pending operations and are not blocked indefinitely.

**Graceful shutdown not terminating the process:**
- Confirm the container or shell sends an interrupt or SIGTERM signal.
- Review whether long-running worker drains are still pending.

**Settings shell hides the header unexpectedly:**
- The `.app-header` band is hidden only when the root shell element has class `is-settings-view`, which is applied when the URL path matches `/settings*`. Normal record routes such as `/objects/*` do not receive this modifier.
- At ≤ 768 px the settings layout uses the responsive rules under `@media (max-width: 768px)`, stacking the tab switcher and removing its bottom border.

**Tab switcher layout incorrect in rail mode:**
- Ensure the outer wrapper has class `workspace-shell` and that `.workspace-shell.is-rail` selectors apply to stack the switcher vertically and collapse the label width to 0.
- Confirm the drawer tab styles load through `assets/drawer-tabs.css`, which is linked by `index.html` before the application script.

**Section sources**
- [config.rs:1-229](file://rust/crates/core/src/config.rs#L1-L229)
- [health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)
- [migrate.rs:1-29](file://rust/crates/server/src/db/migrate.rs#L1-L29)
- [worker.rs (workspace migrations):1-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L197)
- [layout.rs:62-67](file://rust/crates/front-app/src/layout.rs#L62-L67)
- [layout.rs:255-259](file://rust/crates/front-app/src/layout.rs#L255-L259)
- [drawer-tabs.css:90-135](file://rust/crates/front-app/assets/drawer-tabs.css#L90-L135)
- [drawer-tabs.css:224-240](file://rust/crates/front-app/assets/drawer-tabs.css#L224-L240)
- [index.html:96-107](file://rust/crates/front-app/index.html#L96-L107)

## Conclusion
Nudge’s server core centers on a small but robust bootstrap sequence: load typed configuration, connect to PostgreSQL and Redis, run migrations, install background workers, mount Axum routes, and accept HTTP traffic with graceful shutdown. `AppState` is the single source of truth for shared resources, enabling clean separation among authentication, data access, workers, and HTTP entry points. Errors are surfaced early through configuration validation and layered into runtime diagnostics through tracing, health checks, and background-worker warnings. The front-end shell integrates cleanly with the routed API: `/settings*` paths receive a dedicated visual mode that hides the global header at wide widths and pushes settings content into the grid starting at y = 0, while record routes keep their standard two-column appearance. For reliable operation, administrators should tune database pool sizes, Redis connectivity, log levels, cookie policies, and frontend asset configuration according to deployment environment.

[No sources needed since this section summarizes without analyzing specific files]