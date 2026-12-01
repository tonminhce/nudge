# Session Management

<cite>
**Referenced Files in This Document **
- [session.rs](file://rust/crates/server/src/auth/session.rs)
- [csrf.rs](file://rust/crates/server/src/auth/csrf.rs)
- [middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [service.rs](file://rust/crates/server/src/auth/service.rs)
- [tokens.rs](file://rust/crates/server/src/auth/tokens.rs)
- [mod.rs](file://rust/crates/server/src/auth/mod.rs)
- [main.rs](file://rust/crates/server/src/main.rs)
- [state.rs](file://rust/crates/server/src/state.rs)
- [config.rs](file://rust/crates/core/src/config.rs)
- [README.md](file://README.md)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Conclusion

## Introduction
This document explains Nudge’s session management system. It covers the complete session lifecycle, storage and caching behavior, CSRF protection, middleware-driven request context binding, cookie security configuration, revocation and cleanup procedures, and guidance for programmatic access and future extensibility such as custom stores or external cache integrations. The implementation is a Rust server built on `axum`, `tokio`, `sqlx`, and Redis, with PostgreSQL storing durable session records.

Nudge supports:
- Cookie-based browser sessions using hashed session tokens.
- Dual token pairs comprising short-lived access tokens and longer-lived refresh tokens stored in PostgreSQL.
- Workspace-scoped and workspace-agnostic session payloads that downstream middleware translates into authenticated request context.
- Cross-site request defenses by validating origins only when requests carry credentials but no bearer token.

The following sections describe how sessions are created, resolved, reused across concurrent requests, protected against CSRF, rotated on renewal, revoked, and eventually cleaned up.

## Project Structure
Session logic lives primarily under the authentication subsystem:

- Authentication entrypoint module exports all auth features.
- Session lifecycle, cookie handling, origin checks, caching, revocation, and background cleanup live in one cohesive module.
- CSRF validation is an Axum middleware layer that coordinates with session logic.
- Request identity extraction integrates both bearer JWTs and cookie sessions.
- Public authentication routes issue and clear session cookies after successful credential flows.
- Application state wires Postgres, Redis, signing keys, and the JWT service.

```mermaid
graph TB
  Client["Browser or API client"]
  Routes["Authentication routes"]
  Middleware["Axum middleware<br/>AuthContext extractor"]
  Csrf["CSRF middleware"]
  Session["Session store/cache<br/PostgreSQL + Redis"]
  State["Application state"]
  Redis["Redis connection"]
  Postgres["PostgreSQL connection pool"]

  Client --> Routes
  Client --> Middleware
  Client --> Csrf
  Routes --> Session
  Middleware --> Session
  Csrf --> Session
  Session --> State
  State --> Redis
  State --> Postgres
```

**Diagram sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [routes.rs:10-26](file://rust/crates/server/src/auth/routes.rs#L10-L26)
- [middleware.rs:1-35](file://rust/crates/server/src/auth/middleware.rs#L1-L35)
- [csrf.rs:1-12](file://rust/crates/server/src/auth/csrf.rs#L1-L12)
- [session.rs:233-240](file://rust/crates/server/src/auth/session.rs#L233-L240)
- [state.rs:13-71](file://rust/crates/server/src/state.rs#L13-L71)

**Section sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [main.rs:12-23](file://rust/crates/server/src/main.rs#L12-L23)
- [state.rs:13-71](file://rust/crates/server/src/state.rs#L13-L71)
- [README.md:142-165](file://README.md#L142-L165)

## Core Components

### Session Data Model
A database row represents a durable session. Its fields identify the user, optional workspace context, authentication source, impersonation state, geographic metadata when enabled, timestamps for creation, last activity, expiration, and revocation information. A shorter-lived in-memory cache mirrors active sessions to reduce database reads during normal use.

Key responsibilities:
- Generate a random session token prefixed with a known marker.
- Store only the SHA-256 hex digest of the token in the database.
- Cache the full session structure under a Redis key composed from a namespace prefix and the token hash.
- Translate cached rows into JWT-style payloads consumed by the authorization pipeline.
- Support workspace-scoped sessions, workspace-agnostic sessions, and impersonation sessions with distinct lifetimes and payload fields.

Complexity considerations:
- Database lookups occur once per cold resolution, then frequently bypassed by Redis lookup plus bounded idle touches.
- Serialization/deserialization uses JSON over Redis; correctness includes corruption-handling and cache invalidation.
- Revocation immediately invalidates cached entries so invalidated sessions cannot remain active through stale cache hits.

```mermaid
classDiagram
    class CachedSession {
        +uuid session_id
        +uuid user_id
        +uuid workspace_id
        +uuid user_workspace_id
        +string auth_provider
        +boolean is_impersonating
        +uuid impersonator_user_workspace_id
        +uuid impersonated_user_workspace_id
        +datetime expires_at
        +datetime last_active_at
        +datetime authenticated_at
    }

    class SessionRow {
        +uuid id
        +uuid user_id
        +uuid workspace_id
        +uuid user_workspace_id
        +string auth_provider
        +boolean is_impersonating
        +uuid impersonator_user_workspace_id
        +uuid impersonated_user_workspace_id
        +datetime expires_at
        +datetime last_active_at
        +datetime created_at
        +datetime revoked_at
        +string revoked_reason
        +to_cached() CachedSession
        +is_active(config) bool
    }

    SessionRow --> CachedSession : "converts"
```

**Diagram sources**
- [session.rs:52-64](file://rust/crates/server/src/auth/session.rs#L52-L64)
- [session.rs:85-131](file://rust/crates/server/src/auth/session.rs#L85-L131)

**Section sources**
- [session.rs:52-64](file://rust/crates/server/src/auth/session.rs#L52-L64)
- [session.rs:85-131](file://rust/crates/server/src/auth/session.rs#L85-L131)
- [session.rs:629-701](file://rust/crates/server/src/auth/session.rs#L629-L701)

### Session Storage and Caching
Storage has two layers:

| Layer | Purpose | Lifetime / Behavior | Durability |
|---|---|---|---|
| PostgreSQL | Stores session records, refresh tokens, and revocation markers | Absolute lifetime configured via environment | Yes |
| Redis | Caches active session structures behind token-hash keys | 60 seconds | No |
| Browser cookie | Holds the raw session token only | Expiration set at issuance | No |

Cache operations:
- Keys use the form `engine:auth-session:<token_hash>`.
- Writes serialize `CachedSession` into JSON and apply a fixed TTL.
- Reads deserialize and discard malformed values while deleting their keys.
- Idle touch updates the `lastActiveAt` timestamp at most half the configured idle timeout every call, capped at five minutes between touches.
- After a touch, the code verifies the session has not been revoked before returning it.

Invalidation occurs when:
- The server revokes a session directly.
- Revoke-all operations enumerate matching token hashes and delete corresponding cache entries.
- Touch detects zero affected database rows, indicating the record has disappeared or become revoked.

**Section sources**
- [session.rs:154-231](file://rust/crates/server/src/auth/session.rs#L154-L231)
- [session.rs:508-557](file://rust/crates/server/src/auth/session.rs#L508-L557)
- [session.rs:582-644](file://rust/crates/server/src/auth/session.rs#L582-L644)
- [session.rs:900-985](file://rust/crates/server/src/auth/session.rs#L900-L985)

### Token Lifecycle and Renewal Bridge
Sessions are tied to token pairs issued by the authentication service:
- Access tokens carry either workspace-scoped or workspace-agnostic claims.
- Refresh tokens are recorded in PostgreSQL, associated with a JWT ID, and signed like other tokens.
- Session issuance derives data from the access token payload rather than reading user profiles again.

Renewal semantics:
- On explicit sign-in, a new session cookie is always issued.
- On token renewal, if a valid existing session matches the requested scope—user, workspace, impersonation flags, and relevant workspace IDs—the handler returns without issuing a new session cookie.
- Otherwise, the previous session is superseded and revoked so its cache entries are purged and subsequent resolutions fail.

```mermaid
flowchart TD
    Start(["Request token renewal"]) --> CheckCookie["Check presented session cookie"]
    CheckCookie --> ValidPresented{"Presented session valid?"}
    ValidPresented -->|"No"| CreateNew["Create new session"]
    ValidPresented -->|"Yes"| ScopeMatches{"Scope matches renewal input?"}
    ScopeMatches -->|"Yes"| SkipIssuance["Do not issue new session cookie"]
    ScopeMatches -->|"No"| CreateNew
    CreateNew --> SetCookie["Set new session cookie"]
    SkipIssuance --> End(["Return response"])
    SetCookie --> RevokeOld{"Should revoke old session?"}
    RevokeOld -->|"Non-impersonation"| RevokeSuperseded["Revoke previous session"]
    RevokeOld -->|"Impersonation"| Continue["Keep both cookies"]
    RevokeSuperseded --> End
    Continue --> End
```

**Diagram sources**
- [routes.rs:114-168](file://rust/crates/server/src/auth/routes.rs#L114-L168)
- [session.rs:1220-1298](file://rust/crates/server/src/auth/session.rs#L1220-L1298)
- [session.rs:1260-1298](file://rust/crates/server/src/auth/session.rs#L1260-L1298)

**Section sources**
- [tokens.rs:123-176](file://rust/crates/server/src/auth/tokens.rs#L123-L176)
- [tokens.rs:207-276](file://rust/crates/server/src/auth/tokens.rs#L207-L276)
- [service.rs:1-60](file://rust/crates/server/src/auth/service.rs#L1-L60)
- [routes.rs:88-168](file://rust/crates/server/src/auth/routes.rs#L88-L168)
- [session.rs:986-1298](file://rust/crates/server/src/auth/session.rs#L986-L1298)

### Session Cookies and Security Attributes
Session cookies are selected based on deployment security posture:

- In secure deployments:
  - Secure server URL or explicit SameSite=None setting enables the secure cookie name.
  - Cookies carry `Secure`, `HttpOnly`, and the configured SameSite attribute.
- In non-secure deployments:
  - A fallback insecure cookie name may be used.
  - Cookies still carry `HttpOnly` but do not force `Secure`.

Cookie access control prevents browsers from attaching cookies to certain internal requests unless explicitly opted in:
- Requests must send either an opt-in header or a navigation-mode fetch mode header.
- Without permission, the server refuses to read session cookies or attach new ones.
- Origin policy rejects setting session cookies when a browser-originated request comes from an unauthorized cross-origin source.

Configuration is environment-driven:
- `AUTH_COOKIE_SAME_SITE` accepts strict, lax, or none.
- `SERVER_URL`, `FRONTEND_URL`, and `AUTH_COOKIE_ALLOWED_ORIGINS` contribute to allowed credentialed origins.
- Production filters derived loopback URLs unless explicitly listed.

**Section sources**
- [session.rs:18-27](file://rust/crates/server/src/auth/session.rs#L18-L27)
- [session.rs:201-324](file://rust/crates/server/src/auth/session.rs#L201-L324)
- [session.rs:358-439](file://rust/crates/server/src/auth/session.rs#L358-L439)
- [config.rs:123-151](file://rust/crates/core/src/config.rs#L123-L151)

### CSRF Protection and Cross-Site Defenses
The CSRF middleware protects authenticated cookie-based web requests:

- GET, HEAD, and OPTIONS requests pass through without CSRF validation.
- Requests carrying a valid-looking Bearer token skip CSRF validation because they use explicit authorization instead of automatic cookie credentials.
- If no session cookie is present, there is nothing for CSRF to compromise, so processing continues.
- For cookie-authenticated non-safe requests, the server validates the request origin against the host-derived base origin and configured allowlist.
- Mismatched origins receive HTTP 403 with a CSRF error response.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Csrf as "CSRF middleware"
    participant Session as "Session helpers"
    participant Next as "Next handler"

    Browser->>Csrf: Non-safe HTTP request with cookies
    Csrf->>Csrf: Check method safety
    alt Safe method
        Csrf-->>Next: Pass through
    else Not safe
        Csrf->>Csrf: Check bearer token
        alt Has bearer token
            Csrf-->>Next: Pass through
        else No bearer token
            Csrf->>Session: Extract session cookie
            alt No session cookie
                Csrf-->>Next: Pass through
            else Session exists
                Csrf->>Session: Validate origin
                alt Allowed
                    Csrf-->>Next: Pass through
                else Disallowed
                    Csrf-->>Browser: 403 Forbidden CSRF_ORIGIN_MISMATCH
                end
            end
        end
    end
```

**Diagram sources**
- [csrf.rs:13-54](file://rust/crates/server/src/auth/csrf.rs#L13-L54)
- [session.rs:358-439](file://rust/crates/server/src/auth/session.rs#L358-L439)

**Section sources**
- [csrf.rs:13-54](file://rust/crates/server/src/auth/csrf.rs#L13-L54)

### Middleware Pipeline and Request Context Binding
Authorization does not rely solely on sessions. The `FromRequestParts<AppState>` implementation provides `AuthContext`, which routes can depend on:

- Bearer JWTs are verified through the shared JWT service and transformed into structured context.
- Session tokens are recognized by their prefix and must arrive via the session cookie, never through the Authorization header.
- Session tokens are resolved into payloads, which are parsed similarly to JWT payloads to yield authenticated identities.
- API key tokens include extra validation through the API-key authorization flow.

```mermaid
flowchart TD
  AuthEntry["AuthContext extraction"] --> CheckHeader{"Authorization header present?"}
  CheckHeader -->|"Yes"| SessionPrefix{"Token starts with session prefix?"}
  SessionPrefix -->|"Yes"| Reject["Reject: session tokens must use cookie"]
  SessionPrefix -->|"No"| JwtVerify["Verify JWT payload"]
  JwtVerify --> ApiKeyCheck{"API key token?"}
  ApiKeyCheck -->|"Yes"| ValidateApiKey["Validate API key"]
  ApiKeyCheck -->|"No"| BuildContext["Build AuthContext"]
  CheckHeader -->|"No"| ReadCookie["Extract session cookie"]
  ReadCookie --> SessionResolve{"Valid session?"}
  SessionResolve -->|"No"| Unauthenticated["Unauthenticated error"]
  SessionResolve -->|"Yes"| ParsePayload["Parse session payload into AuthContext"]
  ParsePayload --> BuildContext
```

**Diagram sources**
- [middleware.rs:38-150](file://rust/crates/server/src/auth/middleware.rs#L38-L150)
- [session.rs:233-270](file://rust/crates/server/src/auth/session.rs#L233-L270)
- [session.rs:703-785](file://rust/crates/server/src/auth/session.rs#L703-L785)

**Section sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)

### Request Context Bindings
The resulting `AuthContext` captures enough identity and scoping data for downstream handlers and permission checks:

| Field | Meaning |
|---|---|
| `token_type` | Type of credential: access, playground, API key, workspace-agnostic, or refresh. |
| `user_id` | Logged-in user identifier when available. |
| `workspace_id` | Target workspace for workspace-scoped access. |
| `user_workspace_id` | User’s membership identifier within the workspace. |
| `workspace_member_id` | Additional member relationship identifier where present. |
| `api_key_id` | External API key identifier for machine-to-machine flows. |
| `agent_id` | Agent identifier when applicable. |
| `auth_provider` | Source of authentication, such as password, OAuth provider, or SSO. |
| `is_impersonating` | Indicates whether the current identity represents impersonation. |

Session payloads mirror these concepts: access tokens and resolved sessions produce consistent field shapes, including impersonation-related workspace identifiers when needed.

**Section sources**
- [middleware.rs:10-36](file://rust/crates/server/src/auth/middleware.rs#L10-L36)
- [middleware.rs:38-150](file://rust/crates/server/src/auth/middleware.rs#L38-L150)
- [session.rs:703-745](file://rust/crates/server/src/auth/session.rs#L703-L745)

## Architecture Overview

```mermaid
sequenceDiagram
    participant UI as "Client application"
    participant AuthRoutes as "Authentication routes"
    participant AuthService as "Auth service"
    participant Session as "Session layer"
    participant Redis as "Redis"
    participant Postgres as "PostgreSQL"

    UI->>AuthRoutes: POST /auth/login-token or /auth/sign-up
    AuthRoutes->>AuthService: Authenticate credentials
    AuthService-->>AuthRoutes: Issued access and refresh tokens
    AuthRoutes->>Session: Issue session for token pair
    Session->>Session: Build session input from access token
    Session->>Session: Optionally resolve presented cookie
    Session->>Postgres: Insert session record
    Session->>Session: Derive cookie expiration
    Session-->>UI: Response with session cookie
    Note over Session,Redis: Active sessions cached briefly for performance
```

**Diagram sources**
- [routes.rs:64-168](file://rust/crates/server/src/auth/routes.rs#L64-L168)
- [service.rs:1-60](file://rust/crates/server/src/auth/service.rs#L1-L60)
- [tokens.rs:123-176](file://rust/crates/server/src/auth/tokens.rs#L123-L176)
- [session.rs:1070-1298](file://rust/crates/server/src/auth/session.rs#L1070-L1298)

**Section sources**
- [routes.rs:1-26](file://rust/crates/server/src/auth/routes.rs#L1-L26)
- [routes.rs:64-168](file://rust/crates/server/src/auth/routes.rs#L64-L168)
- [session.rs:1070-1298](file://rust/crates/server/src/auth/session.rs#L1070-L1298)

## Detailed Component Analysis

### Session Creation Flow
Programmatic creation happens through the session layer after the service produces a token pair:

1. Validate that the request is permitted to receive a session cookie.
2. Decode and validate the access token payload to build session input.
3. Optionally compare against a previously held session during token renewal.
4. Persist the hashed session token and related metadata to PostgreSQL.
5. Compute absolute expiration; use a shorter absolute lifetime for impersonation.
6. Return a secure session cookie header and, where required, an impersonator cookie.
7. Revoke the older session when it would conflict with the newly issued scope.

```mermaid
flowchart TD
    BuildInput["Build CreateSessionInput from token payload"] --> ValidateScope{"Required scopes valid?"}
    ValidateScope -->|"No"| Error["Reject invalid session input"]
    ValidateScope -->|"Yes"| DetermineLifetime["Compute absolute expiration"]
    DetermineLifetime --> StoreInDb["Store hashed token and session metadata"]
    StoreInDb --> BuildCookies["Derive cookie names and attributes"]
    BuildCookies --> HandlePrevious{"Has previous session?"}
    HandlePrevious -->|"No"| ReturnCookies["Return session cookie"]
    HandlePrevious -->|"Yes"| MaybeRevoke["Revoke conflicting previous session"]
    MaybeRevoke --> Impersonation{"Is impersonation?"}
    Impersonation -->|"Yes"| IssueImpersonatorCookie["Issue impersonator cookie"]
    Impersonation -->|"No"| ReturnCookies
    IssueImpersonatorCookie --> ReturnCookies
```

**Diagram sources**
- [session.rs:1010-1068](file://rust/crates/server/src/auth/session.rs#L1010-L1068)
- [session.rs:1144-1298](file://rust/crates/server/src/auth/session.rs#L1144-L1298)

**Section sources**
- [session.rs:986-1298](file://rust/crates/server/src/auth/session.rs#L986-L1298)
- [routes.rs:114-168](file://rust/crates/server/src/auth/routes.rs#L114-L168)

### Session Resolution and Idle Timeout
Resolution follows this order:

1. Hash the raw session cookie value.
2. Look up a cached session in Redis.
3. Verify the cached entry is still inside absolute and idle limits.
4. Update the last-active timestamp when appropriate and verify the session has not been revoked.
5. Fall back to PostgreSQL if there is no valid Redis entry.
6. Load the row, check revocation, build a cached representation, and populate Redis afterward.

Idle timeout is computed relative to `SESSION_IDLE_TIMEOUT`. Idle touches occur at most half that interval but no more often than every five minutes.

```mermaid
flowchart TD
    Enter(["Resolve session"]) --> Hash["Hash token"]
    Hash --> GetCache["Read Redis cache"]
    GetCache --> CacheHit{"Cache hit?"}
    CacheHit -->|"Yes"| CheckActive{"Still active?"}
    CheckActive -->|"No"| CacheInvalid["Delete invalid cache"]
    CheckInvalid --> InvalidExpired["Return invalid/expired error"]
    CheckActive -->|"Yes"| TouchIfNeeded["Update last active if due"]
    TouchIfNeeded --> AfterTouch["Validate not revoked"]
    AfterTouch --> ReturnResolved["Return resolved session"]
    CacheHit -->|"No"| FetchDb["Fetch PostgreSQL session row"]
    FetchDb --> RowFound{"Row found and active?"}
    RowFound -->|"No"| InvalidExpired
    RowFound -->|"Yes"| PopulateCache["Populate Redis and validate not revoked"]
    PopulateCache --> ReturnResolved
```

**Diagram sources**
- [session.rs:644-785](file://rust/crates/server/src/auth/session.rs#L644-L785)
- [session.rs:745-785](file://rust/crates/server/src/auth/session.rs#L745-L785)

**Section sources**
- [session.rs:582-644](file://rust/crates/server/src/auth/session.rs#L582-L644)
- [session.rs:644-785](file://rust/crates/server/src/auth/session.rs#L644-L785)

### Concurrent Session Handling
Concurrency is handled at several layers:

- Tokio and async I/O handle many concurrent HTTP requests.
- Postgres connections come from a configured connection pool.
- Redis multiplexed connections are acquired per cache operation.
- The database handles concurrent insertion, revocation, and cleanup through atomic SQL statements.
- The Redis cache is advisory and stateless: even if multiple workers race to repopulate after eviction, incorrect data is guarded by revocation checks and expiry.
- Cleanup is single-threaded within one process but runs in the background task loop.

Potential contention points:
- Heavy read traffic repeatedly touching session last-active timestamps increases Postgres write load after idle-threshold intervals.
- Bursty token renewals may cause many sessions to attempt cache writes around the same time.
- Cleanup batches run sequentially until each table has fewer rows than the batch size.

Recommended operational tuning:
- Size the Postgres connection pool for expected concurrency and concurrent auth-heavy routes.
- Monitor Redis latency; the 60-second cache TTL is modest and should keep cache memory low even under high concurrency.
- Adjust `SESSION_IDLE_TIMEOUT` and `SESSION_ABSOLUTE_LIFETIME` according to expected login patterns and security requirements.
- Use rate limiting or connection quotas around authentication endpoints in fronting proxies if necessary.

**Section sources**
- [state.rs:23-71](file://rust/crates/server/src/state.rs#L23-L71)
- [session.rs:489-557](file://rust/crates/server/src/auth/session.rs#L489-L557)
- [session.rs:644-785](file://rust/crates/server/src/auth/session.rs#L644-L785)
- [session.rs:1333-1356](file://rust/crates/server/src/auth/session.rs#L1333-L1356)
- [main.rs:34-48](file://rust/crates/server/src/main.rs#L34-L48)

### Session Fixation Prevention
The implementation mitigates fixation through these mechanisms:

- Every successful sign-in flow issues a fresh, randomly generated session token.
- Session tokens have a long absolute lifetime but short-lived idle timeouts; inactive sessions are rejected without further extension.
- When token renewal occurs, the previous session is superseded and revoked unless the renewed scope exactly matches the already-held session.
- Password changes and explicit sign-out invalidate sessions.
- Sign-out clears session cookies from the browser.
- CSRF validation prevents attackers from tricking users into submitting authenticated forms from unintended origins.
- Session tokens are accepted only through properly constrained cookies and must not be submitted in the Authorization header.

Note: While the token is random and refreshed on sign-in, session renewal allows a newer token to reuse an existing session record instead of creating another row; however, the older cookie is still revoked in the normal case, breaking continuity with the prior cookie value.

**Section sources**
- [session.rs:132-136](file://rust/crates/server/src/auth/session.rs#L132-L136)
- [session.rs:1144-1298](file://rust/crates/server/src/auth/session.rs#L1144-L1298)
- [session.rs:1200-1246](file://rust/crates/server/src/auth/session.rs#L1200-L1246)
- [csrf.rs:13-54](file://rust/crates/server/src/auth/csrf.rs#L13-L54)
- [middleware.rs:116-150](file://rust/crates/server/src/auth/middleware.rs#L116-L150)

### Session Cleanup Procedures
Cleanup runs as a spawned background task:

- Runs once per day at approximately three hours local time.
- Deletes expired or revoked sessions in batches.
- Deletes expired or revoked refresh tokens separately.
- Logs aggregate counts when deletions occur.
- Retains sessions for a configured period beyond expiration or revocation before deletion.

This is not a lazy per-request cleanup mechanism; long-lived sessions continue occupying database rows until the background job removes them.

```mermaid
flowchart TD
    Scheduled["Scheduled at next daily run"] --> Threshold["Compute retention threshold"]
    Threshold --> BatchLoop{"More expired or revoked sessions?"}
    BatchLoop -->|"Yes"| DeleteSessions["Delete batch of session rows"]
    DeleteSessions --> MoreSessions{"Deleted full batch?"}
    MoreSessions -->|"Yes"| BatchLoop
    MoreSessions -->|"No"| RefreshLoop{"More expired or revoked refresh tokens?"}
    MoreSessions -->|"No"| RefreshLoop
    RefreshLoop -->|"Yes"| DeleteTokens["Delete batch of refresh tokens"]
    DeleteTokens --> MoreRefresh{"Deleted full batch?"}
    MoreRefresh -->|"Yes"| RefreshLoop
    MoreRefresh -->|"No"| Log["Log cleanup counts"]
    Log --> Wait["Sleep until next scheduled run"]
```

**Diagram sources**
- [main.rs:34-48](file://rust/crates/server/src/main.rs#L34-L48)
- [session.rs:1298-1356](file://rust/crates/server/src/auth/session.rs#L1298-L1356)

**Section sources**
- [session.rs:1298-1356](file://rust/crates/server/src/auth/session.rs#L1298-L1356)
- [main.rs:34-48](file://rust/crates/server/src/main.rs#L34-L48)

### Programmatic Session Access
Applications interact with sessions indirectly through middleware and route handlers:

- Web handlers can accept `AuthContext` from the request extraction layer rather than parsing headers themselves.
- For authentication endpoints, session cookies are produced by calling `issue_session_for_token_pair`.
- To inspect whether a browser session cookie is present, use `has_session_cookie`.
- To programmatically sign out, pass the raw session token from the request or a refresh token; the handler combines session revocation and refresh-token revocation.
- To obtain the current user’s workspace membership ID in other parts of the authentication stack, use `tokens::user_workspace_id`.

Avoid passing session tokens through URL parameters, logs, non-HTTPS contexts, or the Authorization header. Prefer the dedicated session cookie path and CSRF-protected handlers.

**Section sources**
- [middleware.rs:116-150](file://rust/crates/server/src/auth/middleware.rs#L116-L150)
- [routes.rs:169-214](file://rust/crates/server/src/auth/routes.rs#L169-L214)
- [tokens.rs:38-66](file://rust/crates/server/src/auth/tokens.rs#L38-L66)
- [session.rs:272-300](file://rust/crates/server/src/auth/session.rs#L272-L300)
- [session.rs:1200-1246](file://rust/crates/server/src/auth/session.rs#L1200-L1246)

### Custom Session Stores and External Cache Integration
Out of the box, Nudge relies on PostgreSQL for persistent session state and Redis for fast, short-lived caching. The repository does not expose an abstract store trait for session persistence itself. However, the layered design makes it possible to evolve integration points:

- Redis acts mainly as a performance cache around PostgreSQL. Because the database remains authoritative, replacing or extending the cache layer requires preserving the contract around serialized session data and invalidation during revocation.
- To integrate with another external cache:
  - Keep the PostgreSQL-backed row model unchanged unless you also migrate schema expectations.
  - Replace cache helper functions with implementations targeting your cache backend.
  - Preserve key namespacing, serialization errors, negative paths, and TTL behavior.
  - Ensure every revocation path calls cache deletion consistently.
  - Verify that touched sessions retain their last-active timestamp under the new TTL and that staleness detection still works.
- Adding separate worker-based cleanup is straightforward since cleanup is already invoked by a spawned tokio task.

Migration advice for multi-store setups:
- Introduce a feature flag or runtime switch that selects the active cache implementation.
- Start with a dual-write-and-discard strategy during rollout: write to both caches, invalidate the legacy cache on revocation.
- Measure Redis-like miss rates and latencies before deprecating the existing cache.
- Do not replace PostgreSQL storage without first modeling the new durable store; doing so would remove durable session revocation guarantees.

**Section sources**
- [session.rs:489-557](file://rust/crates/server/src/auth/session.rs#L489-L557)
- [session.rs:582-644](file://rust/crates/server/src/auth/session.rs#L582-L644)
- [session.rs:900-985](file://rust/crates/server/src/auth/session.rs#L900-L985)
- [main.rs:34-48](file://rust/crates/server/src/main.rs#L34-L48)

### Session Migration Strategies During Upgrades
While this document focuses on runtime session behavior, upgrade planning should account for:

- Schema migrations are managed separately and applied during server startup.
- Existing session rows may outlive the upgrade; the cleanup job retains them for a configured retention window.
- If a future change modifies session payload shape, preserve backward-compatible parsing and add migration-specific transformation logic before changing row structures.
- If Redis cache format changes, prefer key rotation (namespace or version suffix) so old entries expire naturally rather than poisoning the cache with incompatible data.
- Rotate signing keys and encryption keys using the configured primary and fallback mechanisms, ensuring clients holding earlier tokens continue resolving until their absolute expiry or revocation.

**Section sources**
- [main.rs:18-23](file://rust/crates/server/src/main.rs#L18-L23)
- [state.rs:37-71](file://rust/crates/server/src/state.rs#L37-L71)
- [session.rs:1298-1356](file://rust/crates/server/src/auth/session.rs#L1298-L1356)

## Dependency Analysis

```mermaid
graph LR
  AuthMod["auth/mod.rs"]
  Session["auth/session.rs"]
  Csrf["auth/csrf.rs"]
  Middleware["auth/middleware.rs"]
  Routes["auth/routes.rs"]
  Tokens["auth/tokens.rs"]
  Service["auth/service.rs"]
  Main["main.rs"]
  State["state.rs"]
  Config["core/config.rs"]
  Postgres["PostgreSQL"]
  Redis["Redis"]

  AuthMod --> Session
  AuthMod --> Csrf
  AuthMod --> Middleware
  AuthMod --> Routes
  AuthMod --> Tokens
  AuthMod --> Service
  Routes --> Service
  Routes --> Session
  Csrf --> Session
  Middleware --> Session
  Service --> Tokens
  State --> Config
  Session --> State
  Middleware --> State
  Routes --> State
  Session --> Postgres
  Session --> Redis
  Main --> Session
  Main --> State
```

**Diagram sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [routes.rs:1-26](file://rust/crates/server/src/auth/routes.rs#L1-L26)
- [csrf.rs:1-12](file://rust/crates/server/src/auth/csrf.rs#L1-L12)
- [middleware.rs:1-12](file://rust/crates/server/src/auth/middleware.rs#L1-L12)
- [session.rs:1-21](file://rust/crates/server/src/auth/session.rs#L1-L21)
- [main.rs:1-16](file://rust/crates/server/src/main.rs#L1-L16)
- [state.rs:1-22](file://rust/crates/server/src/state.rs#L1-L22)
- [config.rs:1-23](file://rust/crates/core/src/config.rs#L1-L23)

**Section sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [main.rs:12-48](file://rust/crates/server/src/main.rs#L12-L48)
- [state.rs:13-71](file://rust/crates/server/src/state.rs#L13-L71)

## Performance Considerations
- Database writes dominate session creation and periodic cleanup. Batch cleanup reduces repeated scans and lock contention.
- Redis avoids most session reads but introduces network latency; keep Redis close to the Nudge server process.
- Frequent idle touches increase Postgres update load for highly interactive sessions. Tuning the idle timeout affects both security freshness and write throughput.
- Token renewal without scope changes intentionally skips creating another database row to avoid unnecessary churn.
- Background cleanup does not block request processing; it sleeps until the next scheduled run.
- Monitoring should track:
  - Redis misses versus hits.
  - Postgres queries per second from session resolution and touch operations.
  - Number of revoked but uncleaned sessions.
  - Errors from Redis connectivity and deserialization failures.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Session Does Not Appear in Responses
Likely causes:
- The request did not opt in to cookie usage.
- The request is not a browser navigation fetch.
- The request came from a disallowed origin.
- The deployment selected secure cookies but the request was served over HTTP without proper configuration.

Check:
- Presence of the session cookie opt-in header or navigation fetch mode.
- `SERVER_URL` and frontend configuration.
- `AUTH_COOKIE_SAME_SITE` and `AUTH_COOKIE_ALLOWED_ORIGINS`.
- Whether the endpoint returned forbidden due to CSRF origin validation.

**Section sources**
- [session.rs:201-231](file://rust/crates/server/src/auth/session.rs#L201-L231)
- [session.rs:358-439](file://rust/crates/server/src/auth/session.rs#L358-L439)
- [csrf.rs:22-54](file://rust/crates/server/src/auth/csrf.rs#L22-L54)

### Sessions Are Immediately Invalid
Likely causes:
- The session token expired according to absolute lifetime.
- The session became idle beyond the configured timeout.
- The session was superseded, revoked, or removed.
- The browser attached a session cookie from an unauthorized origin.
- The request sent the session value in the Authorization header instead of the cookie.

Check:
- Session creation timestamps and expiration settings.
- Recent sign-out or password-change flows.
- Whether `issue_session_for_token_pair` encountered a scope mismatch during renewal.
- CSRF responses containing `CSRF_ORIGIN_MISMATCH`.
- Authorization header content and rejection diagnostics.

**Section sources**
- [session.rs:132-153](file://rust/crates/server/src/auth/session.rs#L132-L153)
- [session.rs:582-644](file://rust/crates/server/src/auth/session.rs#L582-L644)
- [session.rs:644-785](file://rust/crates/server/src/auth/session.rs#L644-L785)
- [session.rs:1200-1298](file://rust/crates/server/src/auth/session.rs#L1200-L1298)
- [middleware.rs:116-150](file://rust/crates/server/src/auth/middleware.rs#L116-L150)

### High CPU or Postgres Pressure on Login Routes
Likely contributors:
- Many simultaneous token renewals generating new sessions.
- Short idle timeouts causing frequent last-active updates.
- Small Postgres connection pools under high concurrency.
- Redis latency causing repeated retries in resolution paths.

Remedies:
- Increase `PG_POOL_MAX_CONNECTIONS` appropriately.
- Tune `SESSION_IDLE_TIMEOUT` and confirm business requirements support shorter freshness windows.
- Inspect Redis availability and placement.
- Rate-limit sensitive endpoints upstream if needed.

**Section sources**
- [state.rs:23-71](file://rust/crates/server/src/state.rs#L23-L71)
- [session.rs:557-582](file://rust/crates/server/src/auth/session.rs#L557-L582)
- [session.rs:644-785](file://rust/crates/server/src/auth/session.rs#L644-L785)

## Conclusion
Nudge’s session management separates durable identity state from high-frequency runtime cache state. Raw session tokens live in secure, HttpOnly cookies; hashed tokens persist in PostgreSQL; active session structures are briefly mirrored in Redis. The middleware pipeline converts validated sessions and JWTs into a uniform `AuthContext`, while CSRF middleware adds cross-site protections specifically for credential-carrying requests.

For production deployments, prioritize:
- Explicitly configuring trusted origins and cookie security attributes.
- Choosing sensible absolute and idle session lifetimes.
- Monitoring Redis and Postgres usage under authentication workloads.
- Planning schema and cache migrations carefully because sessions span long absolute lifetimes and rely on durable revocation guarantees.

[No sources needed since this section summarizes without analyzing specific files]