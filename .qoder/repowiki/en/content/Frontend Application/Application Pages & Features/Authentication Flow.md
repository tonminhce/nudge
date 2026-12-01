# Authentication Flow

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [rust/crates/front-app/src/app.rs](file://rust/crates/front-app/src/app.rs)
- [rust/crates/front-app/src/auth.rs](file://rust/crates/front-app/src/auth.rs)
- [rust/crates/front-app/src/record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [rust/crates/front-core/src/client.rs](file://rust/crates/front-core/src/client.rs)
- [rust/crates/front-core/src/access_context.rs](file://rust/crates/front-core/src/access_context.rs)
- [rust/crates/front-core/src/sse.rs](file://rust/crates/front-core/src/sse.rs)
- [rust/crates/server/src/auth/mod.rs](file://rust/crates/server/src/auth/mod.rs)
- [rust/crates/server/src/auth/csrf.rs](file://rust/crates/server/src/auth/csrf.rs)
- [rust/crates/server/src/auth/middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [rust/crates/server/src/auth/session.rs](file://rust/crates/server/src/auth/session.rs)
- [rust/crates/server/src/auth/sso.rs](file://rust/crates/server/src/auth/sso.rs)
- [rust/crates/server/src/auth/two_factor.rs](file://rust/crates/server/src/auth/two_factor.rs)
- [rust/crates/server/src/auth/tokens.rs](file://rust/crates/server/src/auth/tokens.rs)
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
This document explains how authentication works in the Nudge frontend and server, focusing on:

- Password-based login with username/email and optional sign-up.
- OAuth and SSO integration through Google, Microsoft, OpenID Connect, and SAML flows.
- Two-factor authentication provisioning and verification on the server.
- How authenticated state is represented, persisted, and attached to client requests.
- Real-time event-stream subscriptions used for live record updates after authentication.
- Access control flags derived from the current user's workspace context.
- Server-side CSRF protection for cookie-authenticated requests.
- Recommended practices for handling JWTs, session cookies, and sensitive browser data.

At a high level, the front-end is a Leptos web application that renders into WebAssembly. It calls a Rust backend built with Axum, which provides GraphQL/Metadata APIs, REST auth routes, OAuth/SSO endpoints, two-factor operations, secure sessions, and real-time event streams backed by Postgres.

**Section sources**
- [README.md:57-88](file://README.md#L57-L88)

## Project Structure
The authentication-related code is split between three packages:

| Area | Responsibility | Key files |
|---|---|---|
| Frontend UI | Login/sign-up UI, local storage for tokens, URL routing, live query state | `front-app/src/auth.rs`, `front-app/src/app.rs`, `front-app/src/record_index.rs` |
| Frontend client layer | HTTP/GraphQL transport, structured error mapping, event-stream subscription | `front-core/src/client.rs`, `front-core/src/sse.rs` |
| Frontend access model | Permission flags and settings route gating | `front-core/src/access_context.rs` |
| Backend auth module | Modular authentication surface area | `server/src/auth/mod.rs` |
| Middleware and context | Token parsing and request authorization | `server/src/auth/middleware.rs` |
| Sessions | Secure cookie names, token issuance, session resolution | `server/src/auth/session.rs` |
| SSO | OAuth/SAML/OIDC endpoints and exchange logic | `server/src/auth/sso.rs` |
| Two-factor | TOTP setup, verification, recovery codes | `server/src/auth/two_factor.rs` |
| Tokens | JWT signing and refresh flow types | `server/src/auth/tokens.rs` |
| CSRF | Origin validation for cookie-authenticated requests | `server/src/auth/csrf.rs` |

```mermaid
graph TB
  subgraph "Frontend"
    App["Leptos app<br/>Routes"]
    AuthPage["Auth page<br/>Password + sign-up"]
    RecordIndex["Record index<br/>Live stream client"]
    Client["BrowserGraphQLClient<br/>HTTP transport"]
    Sse["Event stream API<br/>Subscription"]
    Access["PermissionContext<br/>Permission flags"]
  end

  subgraph "Backend"
    Routes["Auth routes"]
    Graphql["Metadata + Core GraphQL"]
    Sso["SSO OAuth/SAML/OIDC"]
    Session["Session + cookies"]
    Jwt["JWT service<br/>Access / Refresh / Login"]
    Csrf["CSRF origin check"]
    Mid["Authorization middleware"]
    Db[(Postgres)]
  end

  App --> AuthPage
  App --> RecordIndex
  App --> Client
  App --> Access
  AuthPage --> Client
  RecordIndex --> Sse
  RecordIndex --> Client
  Client --> Graphql
  Sse --> Graphql
  Sso --> Jwt
  Sso --> Session
  Routes --> Jwt
  Mid --> Session
  Mid --> Jwt
  Csrf --> Session
  Session --> Db
```

**Diagram sources**
- [app.rs:166-290](file://rust/crates/front-app/src/app.rs#L166-L290)
- [auth.rs:1-447](file://rust/crates/front-app/src/auth.rs#L1-L447)
- [client.rs:1-417](file://rust/crates/front-core/src/client.rs#L1-L417)
- [access_context.rs:1-200](file://rust/crates/front-core/src/access_context.rs#L1-L200)
- [sse.rs:247-384](file://rust/crates/front-core/src/sse.rs#L247-L384)
- [sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)
- [session.rs:1-200](file://rust/crates/server/src/auth/session.rs#L1-L200)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [csrf.rs:1-99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)

**Section sources**
- [README.md:57-88](file://README.md#L57-L88)

## Core Components
This section summarizes the most important authentication concepts exposed to the frontend and backend.

### Frontend Authentication State
The frontend maintains an `AuthState` containing:

| Field | Meaning | Current behavior |
|---|---|---|
| `token` | A string used to identify the current user or session | Persisted under `nudge.token` |
| `workspace_id` | The workspace associated with the current session | Persisted under `nudge.workspaceId` |
| `user` | Optional current-user object fetched after login | Used for UI permissions |
| `is_authenticated()` | Returns whether `token` exists | Derived; not validated server-side |
| `sign_out()` | Clears signals and removes stored keys | Performs local cleanup only |

The `AuthState` constructor reads tokens from local storage on startup. Logout clears both memory and storage.

**Security note:** There is no automatic refresh implementation in this file. When using session cookies, the cookie value itself expires or becomes invalid when the server revokes or replaces the session. Requests using bearer tokens will not automatically be refreshed unless additional client-side refresh logic is added.

**Section sources**
- [app.rs:51-94](file://rust/crates/front-app/src/app.rs#L51-L94)

### Frontend Storage Helpers
Local storage helpers are thin wrappers around browser local storage:

| Function | Purpose |
|---|---|
| `read_storage` | Reads a string value |
| `write_storage` | Writes a string value |
| `remove_storage` | Removes a key |

These are used by both authentication and theme persistence.

**Section sources**
- [app.rs:95-133](file://rust/crates/front-app/src/app.rs#L95-L133)

### Request Transport Layer
The frontend GraphQL client supports:

- Sending queries over Metadata (`/metadata`) or Core (`/graphql`).
- Optional bearer authorization header.
- Optional explicit session cookie header in native mode.
- Browsers use credentials based on whether a bearer token is present.

The browser implementation uses `SameOrigin` when a bearer token is sent, otherwise `Include`.

All transport-layer failures—including JSON decode problems, GraphQL error envelopes, missing response data, cancelled futures, and HTTP status mismatches—return a typed `ClientError`.

**Section sources**
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [client.rs:257-417](file://rust/crates/front-core/src/client.rs#L257-L417)

### Event Stream Subscriptions for Live Updates
After successful authentication, some frontend views subscribe to server-sent events for live record updates. This happens primarily in the record index view, where a scoped task registers a query against an `eventStreamId`, starts an SSE subscription, increments a revision on readiness, and unregisters the query on cleanup.

The SSE layer currently exposes:

- `register_event_query`: posts `AddQueryToEventStream` against `/metadata` with a bearer token.
- `unregister_event_query`: posts `RemoveQueryFromEventStream`.
- `subscribe_event_stream`: opens a POST to `/metadata` with `Accept: text/event-stream` and consumes SSE frames until aborted.

Both `register_event_query` and `subscribe_event_stream` return results typed with `ClientError`. Registration failures propagate through the same structured error path as other GraphQL transport, JSON decoding, and response-status issues. The consumer stores errors through a dedicated error signal rather than throwing raw exceptions.

**Section sources**
- [sse.rs:247-301](file://rust/crates/front-core/src/sse.rs#L247-L301)
- [sse.rs:318-384](file://rust/crates/front-core/src/sse.rs#L318-L384)
- [record_index.rs:1062-1083](file://rust/crates/front-app/src/record_index.rs#L1062-L1083)
- [record_index.rs:1151-1188](file://rust/crates/front-app/src/record_index.rs#L1151-L1188)

### Permission Context
The permission system exposes a set of permission flags. Important examples include API keys, workspace membership, roles, data model access, security controls, file upload/download, impersonation, OIDC bypass, and AI features.

The frontend derives `PermissionContext` from the server response and maps it into boolean flags for UI decisions. Settings navigation uses rules that pair a required permission flag with an optional feature-flag requirement.

**Section sources**
- [access_context.rs:14-64](file://rust/crates/front-core/src/access_context.rs#L14-L64)
- [access_context.rs:114-177](file://rust/crates/front-core/src/access_context.rs#L114-L177)

## Architecture Overview

```mermaid
sequenceDiagram
  participant Browser as "Browser"
  participant Route as "Leptos Route"
  participant AuthUI as "AuthPage"
  participant Client as "BrowserGraphQLClient"
  participant Sse as "Event Stream Subscription"
  participant Server as "Nudge Server"
  participant Jwt as "JWT Service"
  participant Session as "Session Store"
  participant Routes as "Auth Route Handlers"

  Browser->>Route: Navigate to "/welcome"
  Route-->>Browser: Render AuthPage
  Browser->>AuthUI: Enter email
  AuthUI->>Client: Check whether user exists
  Client->>Server: REST POST /auth/check-user
  Server-->>Client: Exists status
  AuthUI->>Client: Sign-in or sign-up
  Client->>Server: GraphQL Metadata signIn mutation
  Server->>Jwt: Issue login token
  Server-->>Client: Available workspaces + login token
  AuthUI->>Client: Exchange login token
  Client->>Server: getAuthTokensFromLoginToken
  Server->>Jwt: Issue access / workspace-agnostic token
  Server->>Session: Create/update session cookies
  Server-->>Client: Access token and related session response
  AuthUI->>AuthUI: Store tokens locally and navigate
  Note over AuthUI,Sse: Later, record list subscribes to event stream
  AuthUI->>Sse: Register query and start subscription
  Sse->>Server: SSE stream for live updates
```

**Diagram sources**
- [auth.rs:74-158](file://rust/crates/front-app/src/auth.rs#L74-L158)
- [auth.rs:317-398](file://rust/crates/front-app/src/auth.rs#L317-L398)
- [client.rs:121-256](file://rust/crates/front-core/src/client.rs#L121-L256)
- [sse.rs:247-384](file://rust/crates/front-core/src/sse.rs#L247-L384)

**Section sources**
- [app.rs:230-290](file://rust/crates/front-app/src/app.rs#L230-L290)

## Detailed Component Analysis

### Password-Based Login and Sign-Up
#### User Flow
1. The user visits `/welcome`.
2. The `AuthPage` starts at the email step.
3. For sign-up, the frontend posts to `/auth/check-user`; if the user does not exist, it proceeds to sign up.
4. For existing users, it performs a `signIn` GraphQL mutation against the metadata endpoint.
5. It exchanges the returned login token for access credentials.
6. After success, it writes `nudge.token` and `nudge.workspaceId` to local storage and navigates to the people records index.

#### Error Handling
- Email checks return either existence information or error messages.
- Invalid emails and missing response fields produce user-facing error text.
- Loading states disable buttons during asynchronous operations.
- Password reset links trigger a toast notice rather than exposing sensitive backend errors.

#### Security Characteristics
- Local storage is used for persistence. This makes logout convenient but leaves tokens in browser storage until cleared.
- No client-side expiration or background refresh is implemented here; it depends on session cookies or bearer token lifecycle on the server.

```mermaid
flowchart TD
  Start["User opens login page"] --> Email["Enter email"]
  Email --> Check{"User exists?"}
  Check -->|No| SignUp["Create account with workspace"]
  Check -->|Yes| SignIn["Sign-in mutation"]
  SignUp --> Success["Get access token and workspace ID"]
  SignIn --> Exchange["Exchange login token"]
  Exchange --> Success
  Success --> Store["Write token and workspace ID to local storage"]
  Store --> Navigate["Navigate to protected area"]
  Email --> Invalid{"Invalid input?"}
  Invalid -->|Yes| ShowError["Show client error message"]
  SignIn --> ErrorFlow["Handle GraphQL or payload error"]
  SignUp --> ErrorFlow
  Exchange --> ErrorFlow
  ErrorFlow --> End(["Stay on login page"])
  ShowError --> End
```

**Diagram sources**
- [auth.rs:74-158](file://rust/crates/front-app/src/auth.rs#L74-L158)
- [auth.rs:317-416](file://rust/crates/front-app/src/auth.rs#L317-L416)
- [app.rs:230-290](file://rust/crates/front-app/src/app.rs#L230-L290)

**Section sources**
- [auth.rs:74-158](file://rust/crates/front-app/src/auth.rs#L74-L158)
- [auth.rs:317-416](file://rust/crates/front-app/src/auth.rs#L317-L416)
- [app.rs:230-290](file://rust/crates/front-app/src/app.rs#L230-L290)

### OAuth Providers: Google and Microsoft
The server exposes OAuth entry points and redirect handlers:

- `/auth/google`
- `/auth/google/redirect`
- `/auth/microsoft`
- `/auth/microsoft/redirect`

When the provider flow completes, the server issues a workspace-agnostic access token, a refresh token, sets session cookies, and returns credentials for the client. These endpoints are part of the broader SSO module.

```mermaid
sequenceDiagram
  participant Browser as "Browser"
  participant Provider as "OAuth Provider"
  participant Sso as "SSO Router"
  participant Jwt as "JWT Service"
  participant Session as "Session Cookies"

  Browser->>Sso: GET /auth/google
  Sso->>Provider: Redirect to provider
  Provider-->>Sso: Redirect back with authorization code
  Sso->>Jwt: Issue workspace-agnostic access token
  Sso->>Session: Issue refresh token and session cookies
  Sso-->>Browser: OK with tokens and cookies
```

**Diagram sources**
- [sso.rs:60-136](file://rust/crates/server/src/auth/sso.rs#L60-L136)

**Section sources**
- [sso.rs:1-66](file://rust/crates/server/src/auth/sso.rs#L1-L66)
- [sso.rs:68-136](file://rust/crates/server/src/auth/sso.rs#L68-L136)

### OIDC and SAML Integration
The SSO router also registers:

| Route | Method | Purpose |
|---|---|---|
| `/auth/oidc/login/{identityProviderId}` | GET | Start OIDC login flow |
| `/auth/oidc/callback` | GET | Receive OIDC callback |
| `/auth/saml/metadata/{identityProviderId}` | GET | Provide SAML provider metadata |
| `/auth/saml/login/{identityProviderId}` | GET | Start SAML login |
| `/auth/saml/callback/{identityProviderId}` | POST | Handle SAML assertion |
| `/auth/sso/exchange-token` | POST | Consume a server-side SSO exchange token |

These routes delegate to the corresponding modules inside the SSO package while sharing common helpers such as redirect responses, query-string filtering, percent encoding, and XML escaping.

**Section sources**
- [sso.rs:68-136](file://rust/crates/server/src/auth/sso.rs#L68-L136)

### Two-Factor Authentication
The server contains substantial support for two-factor authentication. Relevant elements include:

- TOTP constants for time window, digits, secret size, and rate limits.
- Recovery code constants for count, length, alphabet, grouping, TTL, and issuer naming.
- Messages describing provisioning state, method deletion constraints, workspace mismatch, rate limiting, and step-up requirements.
- Types for provisioning inputs, OTP verification inputs, recovery inputs, method deletion, recovery targets, and two-factor status.
- Constants indicating that certain flows should revoke sessions for two-factor resets.

The presence of TOTP utilities and recovery-code generation helpers indicates that TOTP is supported on the server side. The frontend files examined do not directly implement a two-factor UI; two-factor steps would typically be coordinated through server-provided login or provisioning endpoints and reflected in the application UI through appropriate pages and navigation.

**Section sources**
- [two_factor.rs:1-100](file://rust/crates/server/src/auth/two_factor.rs#L1-L100)

### Event Stream Registration and Subscription
After initial authentication, the record index creates a stable `eventStreamId` and registers its query against that stream. If registration succeeds, the component bumps a revision to trigger re-rendering. If registration fails, it sets a user-facing error message through the component's error signal. During cleanup, the query is removed from the stream, and the abort handle cancels the SSE subscription.

```mermaid
sequenceDiagram
  participant RecordIndex as "Record index"
  participant Sse as "front-core SSE"
  participant Server as "Metadata GraphQL"
  participant Stream as "SSE channel"

  RecordIndex->>Sse: register_event_query(event_stream_id, query_id, signature)
  Sse->>Server: POST /metadata AddQueryToEventStream
  Server-->>Sse: Boolean result
  alt Registration failed
    Sse-->>RecordIndex: Err(ClientError)
    RecordIndex->>RecordIndex: Set user-facing error
  else Registration succeeded
    Sse-->>RecordIndex: Ok(true)
    RecordIndex->>RecordIndex: Increment view revision
  end
  RecordIndex->>Sse: subscribe_event_stream()
  Sse->>Server: POST /metadata Accept: text/event-stream
  Server-->>Sse: Ready event + subsequent change events
  RecordIndex->>Sse: Cleanup / cancel
  Sse->>Server: unregister_event_query()
```

**Diagram sources**
- [record_index.rs:1062-1083](file://rust/crates/front-app/src/record_index.rs#L1062-L1083)
- [record_index.rs:1151-1188](file://rust/crates/front-app/src/record_index.rs#L1151-L1188)
- [sse.rs:247-301](file://rust/crates/front-core/src/sse.rs#L247-L301)
- [sse.rs:318-384](file://rust/crates/front-core/src/sse.rs#L318-L384)

**Section sources**
- [sse.rs:247-301](file://rust/crates/front-core/src/sse.rs#L247-L301)
- [sse.rs:318-384](file://rust/crates/front-core/src/sse.rs#L318-L384)
- [record_index.rs:1062-1083](file://rust/crates/front-app/src/record_index.rs#L1062-L1083)
- [record_index.rs:1151-1188](file://rust/crates/front-app/src/record_index.rs#L1151-L1188)

### Session Management and Cookie Security
#### Cookie Names and Prefixes
The session module defines:

- A constant prefix for generated user session tokens beginning with `sess_`.
- Preferential secure host cookie name for primary sessions.
- A fallback insecure session cookie name.
- Preferential secure host impersonator session cookie name.
- A fallback insecure impersonator session cookie name.
- A custom opt-in header for session-cookie selection.

```mermaid
stateDiagram-v2
  [*] --> Unauthenticated
  Unauthenticated --> CookiePresent : "Cookie issued"
  CookiePresent --> Active : "Token resolved and valid"
  CookiePresent --> Forbidden : "CSRF origin denied"
  Active --> Expired : "Session expired"
  Active --> Revoked : "Password change or sign-out"
  Active --> Superseded : "Newer sign-in"
  Expired --> Unauthenticated
  Revoked --> Unauthenticated
  Superseded --> Unauthenticated
  Forbidden --> Unauthenticated
```

**Diagram sources**
- [session.rs:17-44](file://rust/crates/server/src/auth/session.rs#L17-L44)
- [session.rs:119-163](file://rust/crates/server/src/auth/session.rs#L119-L163)
- [csrf.rs:20-63](file://rust/crates/server/src/auth/csrf.rs#L20-L63)

#### Secure Token and Storage Design
Key behaviors observed in the implementation:

- Generated session tokens are random base64 values prefixed with a known identifier.
- Tokens can be hashed for database-safe storage.
- Session rows track user, workspace, authentication provider, impersonation state, and timestamps including creation, last activity, expiry, and revocation state.
- CSRF protection rejects cookie-authenticated mutations when the origin is not allowed, unless safe methods, bearer tokens, or valid origins are present.

#### Automatic Refresh Behavior
The server implements refresh token issuance and verification, including grace periods after revocation and explicit refresh token records. However, the frontend files analyzed do not show automatic background refresh scheduling. In practice, refresh must be triggered by some client operation or additional frontend logic not shown here.

```mermaid
classDiagram
  class IssuedTokenPair {
    +string access_token
    +string refresh_token
  }

  class VerifiedRefreshToken {
    +payload
    +jwt_id
    +user_id
    +workspace_id
    +revoked_at
    +revoked_reason
    +is_renewable(grace_period_secs) bool
  }

  class AuthProvider {
    <<enum>>
    Google
    Microsoft
    Password
    Sso
    Impersonation
  }

  IssuedTokenPair --> VerifiedRefreshToken : "refresh grants new tokens"
  AuthProvider --> IssuedTokenPair : "issued for provider type"
```

**Diagram sources**
- [tokens.rs:12-23](file://rust/crates/server/src/auth/tokens.rs#L12-L23)
- [tokens.rs:180-242](file://rust/crates/server/src/auth/tokens.rs#L180-L242)

**Section sources**
- [session.rs:17-163](file://rust/crates/server/src/auth/session.rs#L17-L163)
- [csrf.rs:1-63](file://rust/crates/server/src/auth/csrf.rs#L1-L63)
- [tokens.rs:180-242](file://rust/crates/server/src/auth/tokens.rs#L180-L242)

### Access Control and Role-Based UI Rendering
The frontend derives permission flags from the `currentUser` response. Each permission flag is mapped to a boolean value through `PermissionContext::flag_map()`. UI components can then decide what to show or hide.

Settings sections have explicit access rules:

| Settings Section | Required Permission Flag |
|---|---|
| Profile | `ProfileInformation` |
| Data model | `DataModel` |
| Members | `WorkspaceMembers` |
| Roles | `Roles` |
| API keys | `ApiKeysAndWebhooks` |
| General | `Workspace` |

Some settings may also require a runtime feature flag.

**Section sources**
- [access_context.rs:14-64](file://rust/crates/front-core/src/access_context.rs#L14-L64)
- [access_context.rs:114-177](file://rust/crates/front-core/src/access_context.rs#L114-L177)
- [settings.rs:82-100](file://rust/crates/front-app/src/settings.rs#L82-L100)

### Protected Route Guards
The current router does not wrap protected routes with a guard component. Instead, authenticated pages commonly inspect `auth.token` and may fall back to a default action or render placeholder content when unauthenticated.

Example behaviors visible in the frontend:

- The welcome page is publicly routable and renders the login/sign-up UI.
- Core app routes live under a parent workspace layout.
- Some pages read the token and handle missing cases.

Because there is no centralized route-level redirect-to-login guard, protecting newly created routes requires adding explicit token checks or an auth guard component in those components.

```mermaid
flowchart TD
  Request["Request matched route"] --> GuardCheck{"Does the page have an auth check?"}
  GuardCheck -->|Yes| HasToken{"Token present?"}
  GuardCheck -->|No| RenderAny["Render without auth check"]
  HasToken -->|Yes| PageBody["Render protected page body"]
  HasToken -->|No| Fallback["Fallback behavior defined in component"]
```

[No diagram sources needed since this diagram shows conceptual routing behavior rather than mapping a specific guarded component implementation.]

**Section sources**
- [app.rs:230-290](file://rust/crates/front-app/src/app.rs#L230-L290)
- [pages.rs:75-75](file://rust/crates/front-app/src/pages.rs#L75-L75)
- [pages.rs:150-150](file://rust/crates/front-app/src/pages.rs#L150-L150)
- [pages.rs:175-175](file://rust/crates/front-app/src/pages.rs#L175-L175)
- [pages.rs:234-234](file://rust/crates/front-app/src/pages.rs#L234-L234)

### CSRF Protection
The server applies CSRF-like protection specifically for cookie-authenticated requests:

- Safe methods (`GET`, `HEAD`, `OPTIONS`) pass through.
- Requests with a non-empty `Bearer` authorization header bypass the cookie-origin check.
- Requests with a session cookie must supply an allowed origin.
- Disallowed cookie-origin mutation requests receive a forbidden response with a CSRF-origin-mismatch message.

This mechanism defends against cross-site request forgery by ensuring that same-origin cookie authentication is only trusted when the request comes from an expected origin.

```mermaid
flowchart TD
  Start["Incoming request"] --> SafeMethod{"Is request safe?"}
  SafeMethod -->|Yes| Allow["Allow request"]
  SafeMethod -->|No| BearerCheck{"Has bearer token?"}
  BearerCheck -->|Yes| Allow
  BearerCheck -->|No| SessionCookie{"Has session cookie?"}
  SessionCookie -->|No| Allow
  SessionCookie -->|Yes| OriginAllowed{"Origin allowed?"}
  OriginAllowed -->|Yes| Allow
  OriginAllowed -->|No| Forbidden["Return 403 CSRF origin mismatch"]
```

**Diagram sources**
- [csrf.rs:6-63](file://rust/crates/server/src/auth/csrf.rs#L6-L63)

**Section sources**
- [csrf.rs:6-63](file://rust/crates/server/src/auth/csrf.rs#L6-L63)

## Dependency Analysis

```mermaid
graph LR
  AuthUi["front-app auth.rs"] --> Client["front-core client.rs"]
  AuthUi --> App["front-app app.rs"]
  App --> Pages["front-app pages.rs"]
  App --> RecordIndex["front-app record_index.rs"]
  RecordIndex --> Sse["front-core sse.rs"]
  RecordIndex --> Access["front-core access_context.rs"]
  Client --> Graphql["GraphQL/Metadata endpoints"]
  Sse --> Graphql
  Graphql --> ServerMid["server auth middleware.rs"]
  ServerMid --> JwtService["JWT service"]
  ServerMid --> SessionMod["server session.rs"]
  SsoRouter["server sso.rs"] --> SessionMod
  SsoRouter --> JwtService
  TwoFactor["server two_factor.rs"] --> SessionMod
  CsrfGuard["server csrf.rs"] --> SessionMod
```

**Diagram sources**
- [auth.rs:1-447](file://rust/crates/front-app/src/auth.rs#L1-L447)
- [client.rs:1-417](file://rust/crates/front-core/src/client.rs#L1-L417)
- [sse.rs:247-384](file://rust/crates/front-core/src/sse.rs#L247-L384)
- [record_index.rs:16-30](file://rust/crates/front-app/src/record_index.rs#L16-L30)
- [record_index.rs:1062-1083](file://rust/crates/front-app/src/record_index.rs#L1062-L1083)
- [record_index.rs:1151-1188](file://rust/crates/front-app/src/record_index.rs#L1151-L1188)
- [app.rs:166-290](file://rust/crates/front-app/src/app.rs#L166-L290)
- [access_context.rs:1-177](file://rust/crates/front-core/src/access_context.rs#L1-L177)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)
- [two_factor.rs:1-100](file://rust/crates/server/src/auth/two_factor.rs#L1-L100)
- [csrf.rs:1-63](file://rust/crates/server/src/auth/csrf.rs#L1-L63)

**Section sources**
- [auth.rs:1-447](file://rust/crates/front-app/src/auth.rs#L1-L447)
- [client.rs:1-417](file://rust/crates/front-core/src/client.rs#L1-L417)
- [sse.rs:247-384](file://rust/crates/front-core/src/sse.rs#L247-L384)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)

## Performance Considerations
- The GraphQL client uses short-lived async operations for login, password reset, and current user fetches.
- On non-WASM targets, the native client uses a configured timeout and direct HTTP posting; on WASM targets, it uses browser-specific transport with status normalization.
- Permission lookups in the frontend are O(1) property accesses over a flattened boolean map.
- Server-side session lookup and token verification are bounded by the cryptographic costs of verifying signed JWTs and performing database lookups where tokens are recorded or revoked.
- There is no token refresh scheduler in the examined frontend files; adding one should avoid unnecessary network calls and should fail gracefully when the server is unavailable.
- Event-stream registration and subscription also spawn scoped tasks and maintain a cancellation handle; cleanup runs on component teardown to remove the registered query and abort the SSE handler.

[No sources needed since this section provides general guidance tied to the referenced files.]

## Troubleshooting Guide

### Login Fails After Entering Credentials
Possible causes:

| Symptom | Likely Cause | What to Check |
|---|---|---|
| Username/password entered but nothing happens | UI validation prevented submission | Confirm email format and minimum password length. |
| GraphQL error after sign-in | Server mutation failed | Inspect GraphQL error envelope and message. |
| Missing access token | Response did not include expected field | Verify signIn response structure and token exchange path. |
| Navigation occurs but API requests fail later | Local token may be stale or server rejected it | Treat server responses as authoritative; clear local state and reauthenticate. |

Relevant client errors include JSON decode failures, GraphQL errors, missing data, transport failures, cancelled futures, and generic response statuses with messages.

**Section sources**
- [auth.rs:74-158](file://rust/crates/front-app/src/auth.rs#L74-L158)
- [auth.rs:317-416](file://rust/crates/front-app/src/auth.rs#L317-L416)
- [client.rs:57-119](file://rust/crates/front-core/src/client.rs#L57-L119)
- [client.rs:341-372](file://rust/crates/front-core/src/client.rs#L341-L372)

### Event Stream Query Fails to Start
If the record index reports that query registration failed, check:

| Symptom | Likely Cause | What to Check |
|---|---|---|
| Error message about event stream query registration failed | `AddQueryToEventStream` returned false or raised a client error | Inspect `register_event_query` result and surrounding error signal. |
| Streaming never produces a ready event | SSE subscription returned early or never reached `text/event-stream` | Check `subscribe_event_stream` response status and headers. |
| Events stop after tab loss or navigation | Browser canceled the underlying stream or scope was destroyed | Review cancellation and cleanup paths in `EventStreamCancellation`. |

The event stream registration now uses `ClientError` across GraphQL transport, JSON decoding, and response handling, so callers should treat these failures as structured error cases rather than unexpected panics.

**Section sources**
- [sse.rs:247-384](file://rust/crates/front-core/src/sse.rs#L247-L384)
- [record_index.rs:1151-1188](file://rust/crates/front-app/src/record_index.rs#L1151-L1188)

### SSO Redirects Do Not Complete
Check:

- Whether the provider-specific start route was reached.
- Whether the provider redirected back correctly.
- Whether the server produced a workspace-agnostic token and refresh token.
- Whether session cookies were set after exchanging the SSO exchange token.

**Section sources**
- [sso.rs:60-136](file://rust/crates/server/src/auth/sso.rs#L60-L136)

### CSRF 403 Responses on Form Submissions
Check:

- Whether the request is a mutating method.
- Whether a bearer token is present; its presence skips the CSRF-origin check.
- Whether a session cookie is being sent.
- Whether the request includes an allowed origin.

If none of these conditions apply, the server returns a CSRF-origin-mismatch error.

**Section sources**
- [csrf.rs:6-63](file://rust/crates/server/src/auth/csrf.rs#L6-L63)

### Session Suddenly Becomes Unauthenticated
Likely reasons:

- The session expired.
- The user signed out and local tokens were removed.
- A newer sign-in superseded the old session.
- The password changed.
- An admin or process revoked the session.

The server distinguishes invalid sessions, superseded sessions, and other revocations, though much of that detail is consumed by route handlers rather than displayed directly to the frontend.

**Section sources**
- [session.rs:46-118](file://rust/crates/server/src/auth/session.rs#L46-L118)

### Adding Another OAuth Provider
To add another OAuth or OIDC provider:

1. Add an identity-provider identifier and configuration in the SSO configuration area.
2. Implement provider-specific start and redirect handlers similar to Google and Microsoft.
3. Register routes under the SSO router.
4. Ensure the exchange step produces workspace-agnostic credentials, refresh tokens, and session cookies.
5. Update any documentation or configuration UI to expose the provider.

The existing provider patterns provide a reusable pattern because shared SSO redirection, encoding, and exchange behavior already exists.

**Section sources**
- [sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)

### Customizing the Login Flow
The existing flow currently covers:

- Username/email discovery.
- Password-based sign-up.
- Password-based sign-in with a login token exchange.
- Password reset link dispatch.

Customization options include:

- Replacing the first step to skip the "check user" call.
- Adding step-up flows such as two-factor verification prompts after credential validation.
- Routing provider-specific pages based on workspace configuration or query parameters.
- Coordinating event-stream registration errors separately from regular GraphQL authentication errors.

Any custom flow should preserve the invariant that sensitive secrets never reach the client unnecessarily, and the frontend should treat server responses as the source of truth rather than relying solely on local tokens.

**Section sources**
- [auth.rs:74-158](file://rust/crates/front-app/src/auth.rs#L74-L158)
- [auth.rs:317-416](file://rust/crates/front-app/src/auth.rs#L317-L416)

## Security Best Practices

### Token Management in the Browser
Follow these practices when extending authentication:

| Recommendation | Reasoning |
|---|---|
| Prefer session cookies for same-origin interactive flows | The backend already issues secure session cookies for OAuth/SSO and CSRF protects cookie-origin mutations. |
| Use bearer tokens only when necessary, such as programmatic clients | Bearer tokens are easier to leak via logs, history, XSS, or cross-site scripts. |
| Never trust frontend-only authentication checks | The client's `is_authenticated()` only reflects local state. Always verify requests on the server. |
| Clear stored tokens on logout | The current logout implementation removes keys from local storage. Extend this consistently across flows. |
| Avoid embedding long-lived secrets in URL fragments, analytics, or localStorage alongside non-secret UI state | Separate and protect sensitive values. |
| Treat event-stream cancellations and registration errors as structured failures | They are now typed as `ClientError` and propagated to consumers like the record index. |

### Secure Cookie Handling
Recommended operational practices:

- Serve the application over HTTPS.
- Configure secure, HttpOnly, SameSite, and path attributes for session cookies at the reverse proxy or application boundary.
- Restrict origins accepted for cookie authentication to the deployment domains.
- Treat session cookies as opaque credentials; never log their contents.
- Invalidate active sessions when a user signs out or changes high-risk credentials.

These behaviors align with the cookie names, session revocation states, CSRF origin checks, and refresh token lifecycle present in the backend.

### Handling Sensitive Data
Recommendations:

- Minimize the amount of sensitive data returned by GraphQL resolvers.
- Redact tokens and secrets from error messages before they reach the client.
- Validate all inputs on both client and server.
- Rate-limit authentication-sensitive endpoints to prevent brute-force, enumeration, or token stuffing attacks.
- Store only minimal user and permission state in the frontend.
- Keep event-stream payloads separate from credentials wherever possible.

## Conclusion
The Nudge authentication flow combines a straightforward frontend login UI with a backend that supports password-based accounts, Google and Microsoft OAuth, OIDC, SAML, two-factor authentication, secure sessions, CSRF protection for cookie-based requests, and real-time event-stream subscriptions for live record updates.

On the frontend, authentication state is represented by `AuthState`, persisted through simple local storage helpers, and used to gate UI content. The SSE layer extends this foundation by registering queries against server-managed event streams and handling streaming errors as structured `ClientError` values. On the server, requests are authorized through middleware that understands multiple token types, validates bearer tokens, resolves session cookies, and enforces CSRF policy for cookie-authenticated mutation requests.

For future improvements, consider adding:

- Centralized route guards for protected areas.
- Automatic JWT or session refresh driven by observable token lifetimes.
- Dedicated two-factor UI integrated with the current server provisioning and verification endpoints.
- Consistent error translation from server `ClientError` values into user-friendly messages across all flows, including event-stream registration.
- Clear documentation linking new providers to the shared SSO pattern.
- Explicit handling of SSE disconnection strategies beyond cancellation and stream EOF.