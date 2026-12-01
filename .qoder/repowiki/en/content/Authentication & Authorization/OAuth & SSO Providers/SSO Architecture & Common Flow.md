# SSO Architecture & Common Flow

<cite>
**Referenced Files in This Document**
- [mod.rs](file://rust/crates/server/src/auth/mod.rs)
- [sso.rs](file://rust/crates/server/src/auth/sso.rs)
- [routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [csrf.rs](file://rust/crates/server/src/auth/csrf.rs)
- [error.rs](file://rust/crates/server/src/auth/error.rs)
- [service.rs](file://rust/crates/server/src/auth/service.rs)
- [config.rs](file://rust/crates/server/src/auth/sso/config.rs)
- [flow.rs](file://rust/crates/server/src/auth/sso/flow.rs)
- [state_store.rs](file://rust/crates/server/src/auth/sso/state_store.rs)
- [google.rs](file://rust/crates/server/src/auth/sso/google.rs)
- [microsoft.rs](file://rust/crates/server/src/auth/sso/microsoft.rs)
- [oidc.rs](file://rust/crates/server/src/auth/sso/oidc.rs)
- [saml.rs](file://rust/crates/server/src/auth/sso/saml.rs)
- [queue.rs](file://rust/crates/server/src/email/queue.rs)
- [queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [test-support.rs](file://rust/crates/server/src/test_support.rs)
- [ci.yml](file://github/workflows/ci.yml)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Unified SSO Interface](#unified-sso-interface)
6. [Authorization Code Flow Lifecycle](#authorization-code-flow-lifecycle)
7. [State Store & CSRF Protection](#state-store--csrf-protection)
8. [Provider Configuration Model](#provider-configuration-model)
9. [Redirect URI Validation Mechanisms](#redirect-uri-validation-mechanisms)
10. [Error Handling Patterns](#error-handling-patterns)
11. [Data Transformation Across the Flow](#data-transformation-across-the-flow)
12. [Security Best Practices](#security-best-practices)
13. [Test Infrastructure & Redis Test Harness](#test-infrastructure--redis-test-harness)
14. [Extensibility Patterns](#extensibility-patterns)
15. [Troubleshooting Guide](#troubleshooting-guide)
16. [Conclusion](#conclusion)

## Introduction

Nudge implements server-side Single Sign-On around three authentication families:

| Provider family | Protocol used | Main endpoints | Typical state mechanism |
|---|---|---|---|
| Google | OAuth 2 authorization code | `/auth/google`, `/auth/google/redirect` | JSON-encoded `SocialSsoState` URL parameter |
| Microsoft | OAuth 2 authorization code | `/auth/microsoft`, `/auth/microsoft/redirect` | JSON-encoded `SocialSsoState` URL parameter |
| Generic OIDC | OpenID Connect authorization code with PKCE | `/auth/oidc/login/{identityProviderId}`, `/auth/oidc/callback` | Redis-backed state key plus client secret |
| SAML 2.0 | HTTP-POST binding | `/auth/saml/metadata/{identityProviderId}`, `/auth/saml/login/{identityProviderId}`, `/auth/saml/callback/{identityProviderId}` | Optional Redis-backed `RelayState` key |

All providers converge on two shared outcomes:

1. A workspace or user is resolved from email.
2. The frontend obtains an exchange token that authorizes the next step of sign-in, registration, invite acceptance, or workspace assignment.

The central cross-cutting concern is **session-bound state preservation**. During the redirect to the upstream identity provider, Nudge persists request-scoped data so the callback can prove it belongs to the same session and identity-provider interaction.

## Project Structure

At the server crate level, SSO lives under the authentication subsystem:

```mermaid
graph TB
    Auth["Auth Subsystem"]
    Core["Database<br/>PostgreSQL + sqlx"]
    Cache["Redis"]
    ExternalIdP["External Identity Providers"]

    SsoRouter["SSO Router<br/>sso.rs"]
    Providers["Provider Handlers<br/>Google / Microsoft / OIDC / SAML"]
    FlowEngine["Flow Engine<br/>flow.rs"]
    StateStore["State Store<br/>state_store.rs"]
    ConfigLoader["Config Loader<br/>config.rs"]
    Routes["Public Auth Routes<br/>routes.rs"]
    Middleware["Authorization Middleware<br/>middleware.rs"]
    ErrorModel["Error Model<br/>error.rs"]

    Auth --> SsoRouter
    Auth --> Routes
    Auth --> Middleware
    Auth --> ErrorModel

    SsoRouter --> Providers
    Providers --> FlowEngine
    Providers --> StateStore
    Providers --> ConfigLoader
    FlowEngine --> Core
    StateStore --> Cache
    Providers --> ExternalIdP
```

**Diagram sources**
- [sso.rs:78-136](file://rust/crates/server/src/auth/sso.rs#L78-L136)
- [routes.rs:24-42](file://rust/crates/server/src/auth/routes.rs#L24-L42)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [error.rs:1-101](file://rust/crates/server/src/auth/error.rs#L1-L101)
- [config.rs:1-71](file://rust/crates/server/src/auth/sso/config.rs#L1-L71)
- [state_store.rs:1-120](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L120)
- [flow.rs:1-120](file://rust/crates/server/src/auth/sso/flow.rs#L1-L120)

The file layout is deliberately modular:

- `auth/sso.rs`: route registration, provider-agnostic utilities, and the token-exchange endpoint.
- `auth/routes.rs`: non-SSO authentication routes; it merges the SSO router.
- `auth/middleware.rs`: JWT/session-based authentication context extraction.
- `auth/sso/config.rs`: environment-driven provider settings.
- `auth/sso/flow.rs`: user/workspace resolution, invitation handling, and sign-up/sign-in strategy.
- `auth/sso/state_store.rs`: cryptographic values and Redis-backed state persistence.
- `auth/sso/{google,microsoft,oidc,saml}.rs`: provider-specific flows.
- `auth/error.rs`: canonical error shape returned by all auth handlers.

**Section sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [sso.rs:78-136](file://rust/crates/server/src/auth/sso.rs#L78-L136)
- [routes.rs:24-42](file://rust/crates/server/src/auth/routes.rs#L24-L42)

## Core Components

### SSO Router

The SSO router declares every public path handled by the unified SSO layer. It separates:

| Area | Responsibility |
|---|---|
| Built-in social providers | Google and Microsoft direct OAuth flows |
| Generic OIDC | Discovery-driven identity providers |
| SAML 2.0 | SP metadata, login redirect, and POST-based callback |
| Token exchange | Backend-to-backend issuance of workspace-agnostic tokens |

A critical design point is that built-in social providers return an immediate redirect to the frontend’s welcome screen with a signed exchange token, while OIDC and SAML redirect through workspace-level identity providers stored in the database.

**Section sources**
- [sso.rs:78-136](file://rust/crates/server/src/auth/sso.rs#L78-L136)

### Flow Engine

The flow engine is the integration layer between identity information and application identity:

- Normalizes emails.
- Looks up existing users.
- Decides whether to create a user.
- Resolves workspaces from `workspaceId` or an invitation hash.
- Validates invite eligibility.
- Checks approved domains when configured.
- Creates or updates workspace membership.
- Issues a short-lived SSO exchange token.
- Returns a frontend redirect URL.

This means no provider implementation directly owns workspace assignment logic.

**Section sources**
- [flow.rs:201-735](file://rust/crates/server/src/auth/sso/flow.rs#L201-L735)

### State Store

The state store separates **token generation**, **cryptographic helpers**, and **persistent storage**:

| Concern | Implementation detail |
|---|---|
| Random state keys | 32 random bytes encoded as hex |
| Exchange token generation | Same randomness model as state keys |
| SHA-256 hashing | Hex-encoded byte output |
| PKCE verifier | Base64URL-safe string without padding |
| PKCE challenge (S256) | SHA-256 digest base64URL-encoded |
| Cross-request persistence | Redis `SETEX` / `GETDEL` with TTL |
| Social state payload | JSON-compatible representation |
| OIDC state payload | IDP identifier, PKCE verifier, invite data |
| SAML relay state payload | IDP identifier, invite/hash/token data |

For social providers, state is URL-parameter-friendly JSON. For OIDC and SAML, a short opaque key points to a longer JSON payload stored in Redis.

**Section sources**
- [state_store.rs:1-120](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L120)
- [state_store.rs:121-332](file://rust/crates/server/src/auth/sso/state_store.rs#L121-L332)

### Authentication Middleware

Middleware translates bearer JWTs and session cookies into an `AuthContext`. Its fields carry everything downstream controllers need:

| Field | Meaning in SSO context |
|---|---|
| `user_id` | Principal identity after successful authentication |
! workspace_id` | Workspace scope for access tokens |
| `auth_provider` | Recorded authentication origin, including SSO providers |
| `token_type` | Whether the token is API-key-based, workspace-agnostic, or scoped |

Session tokens are explicitly rejected as Bearer headers because they must come from cookies; this prevents accidental exposure and reuse across CORS contexts.

**Section sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)

## Architecture Overview

There are two conceptual layers of SSO authentication.

| Layer | Scope | Primary contract |
|---|---|---|
| Provider layer | Browser → identity provider | Redirect, authorization code, state, PKCE/SAML data |
| Flow layer | Server internals | Email → user → workspace → membership → token |

```mermaid
graph TB
    Client["Frontend Application"]
    AppRouter["App Router<br/>routes.rs"]
    SsoRouter["SSO Router<br/>sso.rs"]
    ProviderLayer["Provider Layer"]
    FlowLayer["Flow Layer<br/>flow.rs"]
    Database["Core Database"]
    Redis["Redis"]
    IdP["Identity Provider"]
    Frontend["Sign-in Welcome Page"]

    Client --> AppRouter
    AppRouter --> SsoRouter
    SsoRouter --> ProviderLayer
    ProviderLayer --> IdP
    ProviderLayer --> FlowLayer
    FlowLayer --> Database
    FlowLayer --> Redis
    FlowLayer --> Frontend
```

**Diagram sources**
- [routes.rs:24-42](file://rust/crates/server/src/auth/routes.rs#L24-L42)
- [sso.rs:78-136](file://rust/crates/server/src/auth/sso.rs#L78-L136)
- [flow.rs:90-180](file://rust/crates/server/src/auth/sso/flow.rs#L90-L180)

There is also a backend-only exchange path that does not involve browser redirects:

```mermaid
sequenceDiagram
    participant Service as "Calling Service"
    participant Exchange as "/auth/sso/exchange-token"
    participant Flow as "Exchange Token Logic"
    participant DB as "appToken Table"
    participant Tokens as "JWT Issuer"
    participant Session as "Session Manager"

    Service->>Exchange: POST { ssoExchangeToken }
    Exchange->>Flow: consume_sso_exchange_token(token)
    Flow->>DB: find + revoke single-use token
    DB-->>Flow: user_id, auth_provider
    Flow->>Tokens: issue workspace-agnostic access token
    Flow->>Tokens: issue refresh token
    Flow->>Session: issue session cookies
    Session-->>Service: { accessToken, refreshToken }
```

**Diagram sources**
- [sso.rs:36-77](file://rust/crates/server/src/auth/sso.rs#L36-L77)
- [flow.rs:90-180](file://rust/crates/server/src/auth/sso/flow.rs#L90-L180)

## Unified SSO Interface

The unified interface is best understood as a pipeline rather than a trait abstraction. All provider handlers normalize incoming protocol data into one of two internal forms:

1. `SocialProfile`
2. Invitation/workspace parameters

Then they delegate decision-making to `flow.rs`.

```mermaid
classDiagram
    class SocialProfile {
        +string email
        +string first_name
        +string last_name
    }

    class SocialSsoState {
        +string workspace_invite_hash
        +string workspace_id
        +string billing_checkout_session_state
        +string action
        +string locale
        +string return_to_path
        +u32 oauth_retry_count
    }

    class OidcStatePayload {
        +string identity_provider_id
        +string code_verifier
        +string workspace_invite_hash
        +string workspace_personal_invite_token
    }

    class SamlRelayStatePayload {
        +string identity_provider_id
        +string workspace_invite_hash
        +string workspace_personal_invite_token
    }

    SocialProfile <.. Google : "derived from userinfo"
    SocialProfile <.. Microsoft : "derived from Graph"
    SocialSsoState <.. Google : "URL state"
    SocialSsoState <.. Microsoft : "URL state"
    OidcStatePayload <.. OIDC : "Redis state"
    SamlRelayStatePayload <.. SAML : "RelayState key"
```

**Diagram sources**
- [flow.rs:1-89](file://rust/crates/server/src/auth/sso/flow.rs#L1-L89)
- [state_store.rs:1-120](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L120)

The shared surface contracts are:

| Contract | Detail |
|---|---|
| Profile normalization | Email is required and normalized |
| State encoding | URL-safe for social providers, Redis-backed for OIDC/SAML |
| Redirect construction | Centralized via flow utility functions |
| Error presentation | Errors return a verification/welcome page, not raw protocol responses |
| Session creation | Happens after token issuance, using `CreationOrigin::SignIn` |

**Section sources**
- [google.rs:1-199](file://rust/crates/server/src/auth/sso/google.rs#L1-L199)
- [microsoft.rs:1-120](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L120)
- [oidc.rs:201-709](file://rust/crates/server/src/auth/sso/oidc.rs#L201-L709)
- [saml.rs:201-670](file://rust/crates/server/src/auth/sso/saml.rs#L201-L670)

## Authorization Code Flow Lifecycle

The end-to-end lifecycle is split differently for built-in social providers versus OIDC/SAML.

### Google Authorization Code Flow

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Frontend as "Frontend"
    participant Google as "Google Authorization"
    participant Server as "Nudge SSO Server"
    participant Flow as "Flow Engine"

    Browser->>Frontend: Start Google sign-in
    Frontend->>Server: GET /auth/google?workspaceInviteHash&...
    Server->>Server: Validate config, build SocialSsoState
    Server->>Google: Redirect with client_id, redirect_uri, state
    Note over Google,Browser: User authenticates at Google
    Google->>Server: GET /auth/google/redirect?code&state
    Server->>Server: Decode SocialSsoState
    Server->>Google: Exchange code for access_token
    Server->>Google: Fetch user info
    Server->>Flow: sign_in_up_with_social_sso(profile, state)
    Flow->>Flow: Resolve user/workspace
    Flow->>Server: Return welcome redirect
    Server->>Browser: Redirect to frontend welcome page
```

**Diagram sources**
- [google.rs:62-199](file://rust/crates/server/src/auth/sso/google.rs#L62-L199)
- [flow.rs:440-520](file://rust/crates/server/src/auth/sso/flow.rs#L440-L520)

### Microsoft Authorization Code Flow

Microsoft follows the same social flow pattern but uses Graph:

1. Authorization redirect uses `login.microsoftonline.com/common/oauth2/v2.0/authorize`.
2. Token exchange returns an access token.
3. User info comes from the Graph `/me` endpoint.
4. Email is taken from `userPrincipalName`.
5. Redirect retry count survives in `SocialSsoState.oauthRetryCount`.

```mermaid
flowchart TD
    Start["Microsoft auth_start"] --> BuildUrl["Build authorization URL"]
    BuildUrl --> Redirect["Redirect to Microsoft"]
    Redirect --> Callback["Microsoft redirect with code"]
    Callback --> CheckState{"Code present?"}
    CheckState -- No --> Error["Invalid input error"]
    CheckState -- Yes --> Exchange["Exchange code for access token"]
    Exchange --> FetchUser["Fetch Graph user profile"]
    FetchUser --> ExtractEmail["Extract userPrincipalName"]
    ExtractEmail --> SocialFlow["flow.sign_in_up_with_social_sso"]
    SocialFlow --> Result["Welcome redirect"]
```

**Diagram sources**
- [microsoft.rs:35-120](file://rust/crates/server/src/auth/sso/microsoft.rs#L35-L120)
- [microsoft.rs:121-200](file://rust/crates/server/src/auth/sso/microsoft.rs#L121-L200)

### Generic OIDC Flow

OIDC adds discovery, JWKS loading, PKCE, and id token verification.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Server as "Nudge SSO Server"
    participant Redis as "Redis"
    participant OIDC as "OIDC Provider"

    Browser->>Server: GET /auth/oidc/login/{id}
    Server->>Server: Load workspace OIDC identity provider
    Server->>OIDC: Fetch .well-known/openid-configuration
    OIDC-->>Server: Discovery document
    Server->>Server: Generate PKCE verifier and challenge
    Server->>Redis: Save OidcStatePayload with TTL
    Server-->>Browser: Redirect with Redis-backed state key
    Note over OIDC,Browser: User signs in at OIDC provider
    OIDC->>Server: GET /auth/oidc/callback?code&state
    Server->>Redis: GETDEL state key
    Server->>OIDC: Exchange code + code_verifier for tokens
    Server->>OIDC: Fetch JWKS
    Server->>Server: Verify id_token signature, issuer, audience, expiry
    Server->>OIDC: Fetch userinfo
    OIDC-->>Server: User attributes
    Server-->>Browser: Redirect to common SSO workflow
```

**Diagram sources**
- [oidc.rs:201-420](file://rust/crates/server/src/auth/sso/oidc.rs#L201-L420)
- [oidc.rs:420-709](file://rust/crates/server/src/auth/sso/oidc.rs#L420-L709)

### SAML Flow

SAML uses HTTP-POST:

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Server as "Nudge SSO Server"
    participant IdP as "SAML Identity Provider"
    participant Redis as "Redis"

    Browser->>Server: GET /auth/saml/login/{id}
    Server->>Server: Build entity ID and AuthnRequest
    Server->>Redis: Optional RelayState with invite/hash/token
    Server->>IdP: Redirect with SAMLRequest and RelayState
    Note over IdP,Browser: IdP authenticates user
    Browser->>Server: POST /auth/saml/callback/{id}<br/>SAMLResponse + RelayState
    Server->>Server: Base64 decode SAML response
    Server->>Server: Parse XML assertion
    Server->>Server: Validate NotBefore, NotOnOrAfter, bearer method
    Server->>Redis: Optional take_relay_state(key)
    Server->>Server: Normalize email
    Server-->>Browser: Redirect to common SSO workflow
```

**Diagram sources**
- [saml.rs:201-500](file://rust/crates/server/src/auth/sso/saml.rs#L201-L500)
- [saml.rs:500-670](file://rust/crates/server/src/auth/sso/saml.rs#L500-L670)

## State Store & CSRF Protection

### Cross-Request State Persistence

For Google and Microsoft, the authorization `state` parameter carries JSON-encoded state:

```json
{
  "workspaceInviteHash": "...",
  "workspaceId": "...",
  "billingCheckoutSessionState": "...",
  "action": "...",
  "locale": "...",
  "returnToPath": "...",
  "oauthRetryCount": 0
}
```

For OIDC and SAML, the redirect contains a Redis-backed state key instead of large inline JSON. The Redis key namespace is `engine:session:sso`.

| Operation | Command behavior | Security property |
|---|---|---|
| `save_state` | Uses `SETEX` with a fixed TTL | State expires automatically |
| `take_state` | Uses `GETDEL` | Once consumed, the state cannot be replayed |
| State key generation | 32 random bytes as hex | Unpredictable key space |

The default state TTL is 30 minutes, which bounds the window during which an attacker could try to replay a redirect.

### CSRF Protection

CSRF protection operates at the server middleware layer, not through the provider authorization state alone. The CSRF middleware checks:

1. Safe methods are always allowed.
2. Requests carrying a Bearer token skip cookie-origin validation.
3. Non-authenticated requests skip the check.
4. Cookie-session requests must have an allowed origin.

This design intentionally separates:

- **CSRF protection**: Protects the server against malicious web pages making unauthorized requests on behalf of authenticated sessions.
- **OAuth/OIDC state validation**: Ensures the redirect callback corresponds to the request initiated by the same browser session.

The two mechanisms complement each other: state prevents redirect hijacking, while origin validation protects subsequent server-initiated flows such as account setup or workspace assignment.

```mermaid
flowchart TD
    Request["Incoming Request"] --> SafeMethod{"Safe method?"}
    SafeMethod -- Yes --> Allow["Allow"]
    SafeMethod -- No --> HasBearer{"Has valid Bearer token?"}
    HasBearer -- Yes --> Allow
    HasBearer -- No --> HasSessionCookie{"Has session cookie?"}
    HasSessionCookie -- No --> Allow
    HasSessionCookie -- Yes --> CheckOrigin{"Allowed origin?"}
    CheckOrigin -- Yes --> Allow
    CheckOrigin -- No --> Deny["CSRF rejection"]
```

**Diagram sources**
- [csrf.rs:10-68](file://rust/crates/server/src/auth/csrf.rs#L10-L68)

**Section sources**
- [state_store.rs:1-120](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L120)
- [state_store.rs:121-332](file://rust/crates/server/src/auth/sso/state_store.rs#L121-L332)
- [csrf.rs:10-68](file://rust/crates/server/src/auth/csrf.rs#L10-L68)

## Provider Configuration Model

Built-in Google and Microsoft configuration is strictly environment-driven and opt-in:

| Provider | Required environment variables | Enable flag |
|---|---|---|
| Google | `AUTH_GOOGLE_CLIENT_ID`, `AUTH_GOOGLE_CLIENT_SECRET`, `AUTH_GOOGLE_CALLBACK_URL` | `AUTH_GOOGLE_ENABLED` |
| Microsoft | `AUTH_MICROSOFT_CLIENT_ID`, `AUTH_MICROSOFT_CLIENT_SECRET`, `AUTH_MICROSOFT_CALLBACK_URL` | `AUTH_MICROSOFT_ENABLED` |

The configuration loader uses helper functions to treat empty or missing variables as absent, and flags accept both `"true"` and `"1"`.

OIDC and SAML identities are loaded from the database table `core.workspaceSSOIdentityProvider`. Each identity provider has a UUID, type discriminator, issuer/client credentials, and associated workspace.

Additional global controls include:

| Setting | Effect |
|---|---|
| `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS` | Allows SAML sign-in without signature verification |
| `IS_EMAIL_VERIFICATION_REQUIRED` | Enables domain-based access checking |
| `IS_MULTIWORKSPACE_ENABLED` | Controls whether multiple workspaces can be created |
| `IS_WORKSPACE_CREATION_LIMITED_TO_SERVER_ADMINS` | Restricts new workspace creation policy |

**Section sources**
- [config.rs:1-71](file://rust/crates/server/src/auth/sso/config.rs#L1-L71)
- [oidc.rs:420-520](file://rust/crates/server/src/auth/sso/oidc.rs#L420-L520)
- [saml.rs:332-380](file://rust/crates/server/src/auth/sso/saml.rs#L332-L380)

## Redirect URI Validation Mechanisms

The codebase distinguishes three kinds of redirection:

| Kind | Direction | Validator |
|---|---|---|
| Identity provider redirect | Server → browser → identity provider | Provider-specific URL builder |
| Callback redirect | Identity provider → server | Route path and state consumption |
| Frontend redirect | Server → Nudge frontend | Controlled via `frontend_base`, verified path prefix, percent-encoding |

### Frontend Redirect Safety

Frontend destination URLs are constructed centrally:

- `frontend_base` returns the configured frontend root.
- `error_redirect_url` appends to `/verify`.
- `welcome_redirect_url` appends to `/welcome`.
- `verify_redirect_url` appends to `/verify` and carries login/billing/return-to query parameters.
- Return-to paths are accepted only when they start with `/`.
- Query parameter values are percent-encoded using a restricted character set.

This prevents arbitrary redirects to external hosts as normal success flows.

### SSO Exchange Token Validation

The `/auth/sso/exchange-token` endpoint validates:

1. The request body contains a non-empty `ssoExchangeToken`.
2. The token exists in the database.
3. The token has not been revoked or deleted.
4. The token has not expired.
5. The token contains a valid `auth_provider` value.
6. Exactly one token row is matched before deletion.

The token is then deleted atomically within the same call, preventing replay.

```mermaid
flowchart TD
    Start["Exchange Token Request"] --> ParseBody["Parse ssoExchangeToken"]
    ParseBody --> ValidBody{"Non-empty token?"}
    ValidBody -- No --> Reject["Reject invalid input"]
    ValidBody -- Yes --> Lookup["Lookup hashed token"]
    Lookup --> Found{"Row found?"}
    Found -- No --> Reject
    Found -- Yes --> Delete["Delete single-use token"]
    Delete --> Deleted{"Exactly one row deleted?"}
    Deleted -- No --> Reject
    Deleted -- Yes --> ValidateExpiry{"Not expired?"}
    ValidateExpiry -- No --> Reject
    ValidateExpiry -- Yes --> IssueTokens["Issue workspace-agnostic tokens"]
    IssueTokens --> CreateSession["Create session cookies"]
    CreateSession --> Success["Return token pair"]
```

**Diagram sources**
- [sso.rs:36-77](file://rust/crates/server/src/auth/sso.rs#L36-L77)
- [flow.rs:90-180](file://rust/crates/server/src/auth/sso/flow.rs#L90-L180)

**Section sources**
- [sso.rs:12-34](file://rust/crates/server/src/auth/sso.rs#L12-L34)
- [flow.rs:31-89](file://rust/crates/server/src/auth/sso/flow.rs#L31-L89)
- [flow.rs:90-180](file://rust/crates/server/src/auth/sso/flow.rs#L90-L180)

## Error Handling Patterns

All authentication components return `AuthResult<T>` wrapped around `AuthError`. The error model centralizes:

| Constructor | Status | Code |
|---|---:|---|
| `invalid_input` | 400 | `INVALID_INPUT` |
| `unauthenticated` | 401 | `UNAUTHENTICATED` |
| `workspace_not_found` | 401 | `WORKSPACE_NOT_FOUND` |
| `forbidden` | 403 | `FORBIDDEN_EXCEPTION` |
| `user_already_exists` | 403 | `USER_ALREADY_EXISTS` |
| `internal` | 500 | `INTERNAL_SERVER_ERROR` |

Common SSO-specific errors include:

| Case | Error |
|---|---|
| Missing authorization code | Invalid input |
| Invalid Redis state key | Invalid input |
| Invalid or expired SSO exchange token | Invalid input |
| Identity provider not found | Forbidden `OAUTH_ACCESS_DENIED` |
| Google/Microsoft/OIDC access denied | Forbidden `OAUTH_ACCESS_DENIED` |
| SAML malformed response | Invalid input |
| SAML assertion expired | Forbidden `SSO_AUTH_FAILED` |
| Unsupported token type | Forbidden `INVALID_JWT_TOKEN_TYPE` |

Errors are converted into JSON responses with `statusCode`, `error`, and `messages`. There is little sensitive stack trace leakage because most transport-level failures become generic internal errors.

**Section sources**
- [error.rs:1-101](file://rust/crates/server/src/auth/error.rs#L1-L101)
- [google.rs:31-78](file://rust/crates/server/src/auth/sso/google.rs#L31-L78)
- [microsoft.rs:70-120](file://rust/crates/server/src/auth/sso/microsoft.rs#L70-L120)
- [oidc.rs:201-340](file://rust/crates/server/src/auth/sso/oidc.rs#L201-L340)
- [saml.rs:170-240](file://rust/crates/server/src/auth/sso/saml.rs#L170-L240)

## Data Transformation Across the Flow

### Provider Inputs to Internal Profiles

| Provider | Raw input | Transformed output |
|---|---|---|
| Google | Authorization code, access token, userinfo JSON | `SocialProfile.email/given_name/family_name` |
| Microsoft | Authorization code, access token, Graph `/me` JSON | `SocialProfile` from `userPrincipalName` |
| OIDC | Authorization code, id token, userinfo | Email from `email` or `upn` |
| SAML | Base64-decoded, inflated/assertion-parsed XML | Email from attribute or `NameID` fallback |

### Profile to Workflows

```mermaid
flowchart TD
    Email["Normalized email"] --> ExistingUser{"Existing user?"}
    ExistingUser -- No --> RequireWorkspace{"Workspace specified?"}
    ExistingUser -- Yes --> RequireWorkspace
    RequireWorkspace -- No --> CreateUser["Create user"]
    CreateUser --> IssueExchange["Issue SSO exchange token"]
    IssueExchange --> Welcome["Welcome redirect"]
    RequireWorkspace -- Yes --> ResolveWorkspace["Resolve workspace"]
    ResolveWorkspace --> ValidateAccess{"Access allowed?"}
    ValidateAccess -- Yes --> Membership["Create/update membership"]
    ValidateAccess -- No --> Forbidden["Forbidden"]
    Membership --> Welcome
```

**Diagram sources**
- [flow.rs:440-735](file://rust/crates/server/src/auth/sso/flow.rs#L440-L735)

### Exchange Token to Session

The exchange endpoint issues:

1. A workspace-agnostic access token.
2. A refresh token marked workspace-agnostic.
3. Session cookies bound to IP address and request headers.
4. A JSON body containing both access and refresh tokens.

This enables the frontend to proceed with workspace selection without leaking workspace context prematurely.

**Section sources**
- [sso.rs:36-77](file://rust/crates/server/src/auth/sso.rs#L36-L77)
- [flow.rs:440-735](file://rust/crates/server/src/auth/sso/flow.rs#L440-L735)

## Security Best Practices

### Implemented Protections

| Threat | Mitigation in current code |
|---|---|
| CSRF | Origin validation for cookie sessions |
| OAuth state replay | Redis `GETDEL` removes state after use |
| SSO exchange token replay | Database delete-one operation with TTL check |
| SAML assertion replay | One-time Redis `SET NX` with expiration matching assertion validity |
| Internal network SSRF | Secure HTTP client enforces policy against loopback and private addresses |
| Malicious frontend redirect | Constructed frontends are controlled, return-to paths require `/` prefix |
| Unauthorized OIDC issuer changes | Issuer discovery result is validated against configured issuer |
| Exposed private identity provider secrets | Environment variables for Google/Microsoft, database-stored for workspace OIDC/SAML |

### Recommended Operational Practices

1. **Never enable `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS` in production.** The implementation intentionally rejects unverified SAML assertions unless the deployment opts in.
2. **Prefer OIDC with RS256 id token signing.** OIDC prefers RS256 and explicitly rejects unsupported algorithms.
3. **Use HTTPS identity provider issuers.** The OIDC discovery URL generator only accepts `http://` or `https://`; internal or private endpoints should be blocked by infrastructure policies since the secure client already enforces network restrictions.
4. **Treat `SocialSsoState` as untrusted input.** Although state keys are random, the decoded JSON content should never grant privileges beyond what the flow engine expects.
5. **Avoid embedding sensitive data in browser-facing state.** Google and Microsoft encode state as URL-query-friendly JSON. Redis-backed OIDC/SAML state is preferable when passing larger or more sensitive payloads.
6. **Monitor Redis connectivity failures.** State store operations translate Redis errors into internal auth errors, which may hide operational signals if not logged externally.

## Test Infrastructure & Redis Test Harness

The SSO flow itself is unchanged by the test harness update; the change is isolated to testing infrastructure. It replaces ad-hoc per-module `test_redis_url` callers with one centralized, crate-level helper that standardizes how Redis-dependent tests discover and validate their connection target.

### Centralized Test Helper

The new `test_redis_url` helper lives at the crate test support layer:

| Input | Behavior |
|---|---|
| Missing `TEST_REDIS_URL` | Returns `None` when optional; panics if `NUDGE_REQUIRE_REDIS_TESTS` is set |
| Empty `TEST_REDIS_URL` | Returns `None` when optional; panics if `NUDGE_REQUIRE_REDIS_TESTS` is set |
| Non-empty `TEST_REDIS_URL` | Returns `Some(url)` for the Redis connection string |
| `NUDGE_REQUIRE_REDIS_TESTS` unset | Permits skipping Redis-dependent tests gracefully |
| `NUDGE_REQUIRE_REDIS_TESTS` set | Requires `TEST_REDIS_URL` to be present and non-empty |

```mermaid
flowchart TD
    Env["Load TEST_REDIS_URL and NUDGE_REQUIRE_REDIS_TESTS"] --> Exists{"TEST_REDIS_URL set?"}
    Exists -- No --> Required{"Required?"}
    Required -- Yes --> Panic["panic: TEST_REDIS_URL must be set when NUDGE_REQUIRE_REDIS_TESTS is set"]
    Required -- No --> Skip["Return None"]
    Exists -- Yes --> Trimmed{"Trimmed value non-empty?"}
    Trimmed -- No --> Required
    Trimmed -- Yes --> Ok["Return Some(TEST_REDIS_URL)"]
```

**Diagram sources**
- [test-support.rs:1-21](file://rust/crates/server/src/test_support.rs#L1-L21)

### Test-Suite Adoption

The expected adoption path for Redis-dependent suites, including SAML, email queue, webhook queue, and any other tests that previously performed ad-hoc redis configuration, is:

1. Call the module-level `test_redis_url()` helper instead of reading environment variables directly.
2. Treat `None` as “skip this Redis-dependent test” when running without the hard requirement.
3. Set `NUDGE_REQUIRE_REDIS_TESTS=1` when the suite must fail loudly if Redis is unavailable.

This makes failure explicit in CI and quiet during local development when Redis is intentionally absent.

### CI Configuration

The continuous integration job for Rust formatting, clippy, and unit/integration tests now starts a single Redis container and exposes two environment variables:

| Variable | Value in CI | Used by |
|---|---|---|
| `REDIS_URL` | `redis://127.0.0.1:6379` | Runtime and runtime-connected services |
| `TEST_REDIS_URL` | `redis://127.0.0.1:6379` | Redis-backed test suites |
| `TEST_METADATA_REDIS_URL` | `redis://127.0.0.1:6379/15` | Metadata-related test suites |
| `NDUGE_REQUIRE_REDIS_TESTS` | `"1"` | Forces Redis-dependent tests to require `TEST_REDIS_URL` |

```mermaid
flowchart TD
    CI["CI Gate Job"] --> StartRedis["Start Redis service"]
    StartRedis --> SetVars["Set TEST_REDIS_URL and TEST_METADATA_REDIS_URL"]
    SetVars --> RunTests["Run nudge-server and nudge-core tests"]
    RunTests --> Suite1["SSO state, OIDC, SAML tests"]
    RunTests --> Suite2["Email queue tests"]
    RunTests --> Suite3["Webhook queue tests"]
    RunTests --> Suite4["Other Redis-dependent suites"]
```

**Diagram sources**
- [ci.yml:8-29](file://.github/workflows/ci.yml#L8-L29)
- [ci.yml:31-35](file://.github/workflows/ci.yml#L31-L35)
- [test-support.rs:1-21](file://rust/crates/server/src/test_support.rs#L1-L21)

### Relationship to Production Behavior

| Concern | Current status |
|---|---|
| Production SSO state store | Uses Redis through its normal runtime configuration; unaffected by `TEST_REDIS_URL` |
| Production email/webhook queues | Use Redis through normal runtime configuration; unaffected by `TEST_REDIS_URL` |
| Test discovery of Redis URL | Now centralized under `test_redis_url()` |
| Test failure mode | Optional by default, strict when `NUDGE_REQUIRE_REDIS_TESTS=1` |
| New provider integration tests | Should reuse the same helper instead of introducing another ad-hoc environment lookup |

This distinction matters: documentation authors and reviewers should not infer that `TEST_REDIS_URL` alters how production SSO, OIDC, SAML, email queue, webhook queue, or other Redis-backed services connect. It is a test-only convention that helps Redis-dependent tests consistently locate the CI Redis instance.

**Section sources**
- [test-support.rs:1-21](file://rust/crates/server/src/test_support.rs#L1-L21)
- [ci.yml:8-35](file://.github/workflows/ci.yml#L8-L35)

## Extensibility Patterns

### Adding a New Social Provider

A new Google/Microsoft-style provider should follow these patterns:

1. Add environment-backed provider configuration in `auth/sso/config.rs`.
2. Implement a handler module with:
   - Authorization URL builder.
   - Code-to-token exchange.
   - User profile extraction.
   - `auth_start` handler.
   - Redirect callback handler.
3. Use `SocialSsoState` for state parameters.
4. Use `SecureHttpClient.shared()` for outbound requests.
5. Map provider data into `SocialProfile`.
6. Delegate sign-in/up logic to `flow::sign_sign_in_up_with_social_sso`.
7. Register routes in the SSO router.

### Adding a New OIDC or SAML Identity Provider

New providers do not usually require new Rust modules. Instead:

1. Insert a workspace SSO identity provider record into the database.
2. Configure the appropriate OIDC issuer, client credentials, or SAML SSO endpoint.
3. Use the generic OIDC route or SAML route with the provider’s UUID.

This keeps the routing stable while allowing per-workspace identity providers.

```mermaid
classDiagram
    class SocialProvider {
        +build_authorize_url(config, state) String
        +exchange_code_for_tokens(config, code) AccessToken
        +fetch_user_info(access_token) Json
        +profile_from_remote_response(json) SocialProfile
        +auth_start(request) Response
        +auth_redirect(request) Response
    }

    class GoogleProvider
    class MicrosoftProvider

    class NewProvider {
        +implement_profile_extraction()
        +register_routes()
        +add_config_loader()
    }

    SocialProvider <|.. GoogleProvider
    SocialProvider <|.. MicrosoftProvider
    SocialProvider <|-- NewProvider
```

**Diagram sources**
- [google.rs:62-199](file://rust/crates/server/src/auth/sso/google.rs#L62-L199)
- [microsoft.rs:35-200](file://rust/crates/server/src/auth/sso/microsoft.rs#L35-L200)
- [sso.rs:78-136](file://rust/crates/server/src/auth/sso.rs#L78-L136)
- [config.rs:15-59](file://rust/crates/server/src/auth/sso/config.rs#L15-L59)

## Troubleshooting Guide

### Symptoms

| Symptom | Likely cause | Investigation |
|---|---|---|
| Provider redirects never start | Provider not enabled | Check environment flags in config loader |
| Google redirects reject email verification | `email_verified` missing or false | Inspect Google userinfo payload |
| Microsoft flow fails with missing principal | `userPrincipalName` not present | Inspect Graph `/me` response |
| OIDC callback says invalid state | State key missing or expired | Check Redis TTL and `GETDEL` behavior |
| OIDC callback reports invalid issuer | Configured issuer differs from discovery issuer | Confirm issuer matches `.well-known` configuration |
| OIDC token exchange fails | Wrong client secret, wrong code verifier, or unsupported method | Compare discovered auth methods vs requested form/basic auth |
| SAML login requires unverified assertions | `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS` is disabled | Review deployment security policy |
| SAML callback reports invalid state | RelayState mismatch or missing key | Verify identity provider ID in Redis payload |
| SSO exchange token rejected | Expired, deleted, revoked, or missing | Check `core.appToken` records |
| Frontend never gets session cookies | Exchange failed before session issuance | Inspect exchange endpoint logs and error code |
| CSRF rejection after sign-in | Browser sent a mutation without expected origin/header | Check CSRF middleware rules |
| Internal network requests blocked | Secure HTTP client policy rejects loopback/private IPs | Investigate outbound network access policy |

### Test-Only Symptoms

| Symptom | Likely cause | Investigation |
|---|---|---|
| Redis-dependent tests panic early | `NUDGE_REQUIRE_REDIS_TESTS=1` without `TEST_REDIS_URL` | Set `TEST_REDIS_URL` before running the affected test group |
| Redis-dependent tests pass silently locally | Local Redis is unreachable but the requirement flag is unset | Set `NUDGE_REQUIRE_REDIS_TESTS=1` to match CI behavior |
| Metadata tests run against a different database | `TEST_METADATA_REDIS_URL` differs from `TEST_REDIS_URL` | Confirm the intended database index and Redis configuration |
| SSO, email, or webhook tests behave inconsistently | Some code still reads Redis configuration ad-hoc rather than using `test_redis_url()` | Locate the caller and route it through the shared helper |

### Diagnostic Order

1. **Validate environment configuration.** Confirm the provider is enabled and credentials are present.
2. **Check provider health.** Ensure the identity provider can issue codes/tokens for the configured `redirect_uri`.
3. **Inspect browser redirects.** Verify state is present and unchanged.
4. **Check Redis connectivity.** State and assertion replay prevention depend on Redis availability.
5. **Check core database connectivity.** User lookup, invitations, and exchange token storage require the core connection pool.
6. **Review error codes.** Most failures map to standardized error codes like `INVALID_INPUT`, `OAUTH_ACCESS_DENIED`, `SSO_AUTH_FAILED`, `INVALID_ISSUER_URL`.
7. **Inspect outgoing network traffic.** Secure HTTP client blocks internal addresses; ensure the actual identity provider endpoint is externally reachable from the server.

### Debugging Aid

When testing, focus on these failure boundaries:

- **Request parsing:** malformed JSON, missing query fields, invalid UUIDs.
- **Provider negotiation:** enabled checks, discovery documents, JWKS retrieval.
- **State lifecycle:** save before redirect, consume once from Redis.
- **Exchange token lifecycle:** insert with hash, retrieve by hash, delete exactly once.
- **Session lifecycle:** issued only after successful token exchange or successful service flow.
- **Redis test harness:** `TEST_REDIS_URL` presence, emptiness, `NUDGE_REQUIRE_REDIS_TESTS` gate, and whether individual suites use the central `test_redis_url()` helper.

**Section sources**
- [config.rs:1-71](file://rust/crates/server/src/auth/sso/config.rs#L1-L71)
- [google.rs:201-374](file://rust/crates/server/src/auth/sso/google.rs#L201-L374)
- [microsoft.rs:201-284](file://rust/crates/server/src/auth/sso/microsoft.rs#L201-L284)
- [oidc.rs:201-709](file://rust/crates/server/src/auth/sso/oidc.rs#L201-L709)
- [saml.rs:500-670](file://rust/crates/server/src/auth/sso/saml.rs#L500-L670)
- [flow.rs:90-180](file://rust/crates/server/src/auth/sso/flow.rs#L90-L180)
- [test-support.rs:1-21](file://rust/crates/server/src/test_support.rs#L1-L21)

## Conclusion

The Nudge SSO architecture is centered on a small number of shared concerns:

- **One routing layer** exposes clean public endpoints.
- **Provider adapters** translate protocol differences into common profiles and state payloads.
- **A centralized flow engine** decides user creation, workspace resolution, invitation handling, and membership assignment.
- **A secure state store** prevents CSRF-like redirect misuse while remaining efficient.
- **A backend exchange endpoint** bridges provider authentication to frontend session establishment.
- **A centralized test helper** standardizes how Redis-backed test suites locate and require a Redis instance.

The strongest security guarantees come from combining several layers: randomized state, single-use exchange tokens, time-limited Redis entries, strict email and workspace resolution, controlled frontend redirect destinations, CSRF origin checks, and hardened OIDC id token verification. Extension points—whether adding a new provider adapter, configuring a workspace OIDC or SAML identity provider, or writing Redis-dependent tests—should preserve these constraints rather than bypass them, especially around trust boundaries involving identity provider callbacks, Redis session state, and test-only environment variables.