# Authentication & Authorization

<cite>
**Referenced Files in This Document**
- [auth/mod.rs](file://rust/crates/server/src/auth/mod.rs)
- [auth/middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [auth/session.rs](file://rust/crates/server/src/auth/session.rs)
- [auth/csrf.rs](file://rust/crates/server/src/auth/csrf.rs)
- [auth/two_factor.rs](file://rust/crates/server/src/auth/two_factor.rs)
- [auth/api_keys.rs](file://rust/crates/server/src/auth/api_keys.rs)
- [auth/routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [metadata/api/service.rs](file://rust/crates/server/src/metadata/api/service.rs)
- [metadata/api/handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [migrations/core/20260101000200_core_user_preferences.sql](file://rust/crates/server/migrations/core/20260101000200_core_user_preferences.sql)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Security Model
9. Troubleshooting Guide
10. Conclusion

## Introduction

Nudge implements a centralized, Rust-based authentication and authorization system on top of an Axum web server. Requests arrive through HTTP routes, traverse a middleware-based security pipeline, validate credentials or tokens, create sessions, issue short-lived JWT access tokens and refresh tokens, and reach handlers that apply workspace-scoped and role-based permissions.

The system supports:
- Password-based sign-up and login with email normalization, hashed passwords, and two-step credential exchange.
- OAuth providers for Google and Microsoft.
- OpenID Connect integration.
- SAML enterprise single sign-on.
- Two-factor authentication using TOTP, including enrollment, code verification, recovery codes, rate limiting, and administrative recovery.
- CSRF protection for cookie-authenticated browser flows.
- API keys for programmatic, workspace-scoped access.
- Account tokens for external integrations.
- Administrator impersonation with isolated session cookies and scoped claims.
- A `currentUser` query returning authenticated user identity together with locale and user preference metadata exposed from the user record.

This document explains the end-to-end request flow, token lifecycle, authorization model, user context response shape, and operational safeguards observed in the implementation.

## Project Structure

Authentication-related logic is grouped under `rust/crates/server/src/auth/`. The module exposes services, session management, CSRF validation, SSO routing, APIs for roles, API keys, two-factor operations, account tokens, and routes consumed by the broader authentication surface. The authenticated user's identity and preferences are surfaced through metadata API handlers and queries rather than as part of the raw password-token endpoint responses.

```mermaid
graph TB
  subgraph "HTTP Layer"
    R["Auth Router<br/>routes.rs"]
    CS["CSRF Middleware<br/>csrf.rs"]
  end

  subgraph "Security Pipeline"
    M["Auth Extractor<br/>middleware.rs"]
    S["Session Store<br/>session.rs"]
    J["JWT Service<br/>(via state)"]
  end

  subgraph "Core Services"
    TK["Token Issuance<br/>(tokens via service/state)"]
    TF["Two-Factor Auth<br/>two_factor.rs"]
    AK["API Keys<br/>api_keys.rs"]
  end

  subgraph "User Context"
    HU["current-user handler<br/>handlers.rs"]
    MS["Metadata API service<br/>service.rs"]
  end

  subgraph "External Identity"
    SSORouter["SSO Routing<br/>sso.rs"]
  end

  R --> CS --> M --> S
  M --> J
  R --> TK
  TK --> TF
  TK --> AK
  HU --> MS
  HU --> M
  R --> SSORouter
```

**Diagram sources**
- [auth/routes.rs:1-L40](file://rust/crates/server/src/auth/routes.rs#L1-L40)
- [auth/csrf.rs:1-L99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)
- [auth/middleware.rs:1-L150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [auth/session.rs:1-L200](file://rust/crates/server/src/auth/session.rs#L1-L200)
- [metadata/api/handlers.rs:200-L210](file://rust/crates/server/src/metadata/api/handlers.rs#L200-L210)
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)
- [metadata/api/service.rs:2392-L2434](file://rust/crates/server/src/metadata/api/service.rs#L2392-L2434)

**Section sources**
- [auth/mod.rs:1-L15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [auth/routes.rs:1-L40](file://rust/crates/server/src/auth/routes.rs#L1-L40)

## Core Components

### Authentication Extractor and Request Context

The central extractor derives an `AuthContext` from each request:
- It accepts `Authorization: Bearer ...` tokens or cookies carrying session tokens.
- Session tokens beginning with the session prefix are rejected from bearer handling; they must come from cookies.
- Bearer tokens are verified through the JWT service, parsed into `TokenType`, and populated with user, workspace, member, provider, agent, and impersonation information.
- `AccessToken`, `WorkspaceAgnostic`, `Login`, and `ApiKey` token types are supported.
- `ApiKey` tokens require runtime validation of the key's identity and expiration against the database.
- When no bearer token exists, the extractor attempts to resolve a session from cookies.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Routes as "Auth Routes"
  participant Extractor as "Auth Extractor"
  participant Jwt as "JWT Service"
  participant ApiKeys as "API Key Validator"
  participant Session as "Session Store"

  Client->>Routes: "HTTP request"
  Routes->>Extractor: "from_request_parts()"
  alt "Bearer token present"
    Extractor->>Jwt: "verify(token)"
    Jwt-->>Extractor: "payload"
    Extractor->>Extractor: "parse_payload(type)"
    opt "API Key token"
      Extractor->>ApiKeys: "validate_api_key_for_auth()"
      ApiKeys-->>Extractor: "valid or error"
    end
    Extractor-->>Routes: "AuthContext"
  else "No valid bearer token"
    Extractor->>Session: "extract_session_token()"
    Session-->>Extractor: "optional resolved session payload"
    Extractor-->>Routes: "AuthContext or unauthenticated"
  end
```

**Diagram sources**
- [auth/middleware.rs:60-L150](file://rust/crates/server/src/auth/middleware.rs#L60-L150)
- [auth/api_keys.rs:120-L190](file://rust/crates/server/src/auth/api_keys.rs#L120-L190)

**Section sources**
- [auth/middleware.rs:1-L150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)

### Token Types and Claims

Nudge uses JWT-like JSON payloads categorized by token type:
- `Access`: per-user, per-workspace access with user and workspace identifiers.
- `WorkspaceAgnostic`: user-scoped without a workspace, used by SSO external bridges or certain integrations.
- `Login`: temporary login token containing an email and target workspace.
- `Refresh`: long-lived token associated with a database-backed app token row.
- `ApiKey`: workspace-scoped programmatic access with embedded key metadata.

```mermaid
classDiagram
  class TokenType {
    +Access
    +WorkspaceAgnostic
    +Login
    +Refresh
    +ApiKey
    +Playground
  }

  class Claims {
    +sub
    +userId
    +workspaceId
    +userWorkspaceId
    +authProvider
    +isImpersonating
    +agentId
    +targetedTokenType
    +jti
  }

  TokenType --> Claims : "determines required fields"
```

**Diagram sources**
- [auth/middleware.rs:15-L58](file://rust/crates/server/src/auth/middleware.rs#L15-L58)

**Section sources**
- [auth/middleware.rs:15-L58](file://rust/crates/server/src/auth/middleware.rs#L15-L58)

### Password-Based Authentication

Password authentication follows a sign-up and login sequence:
1. **Email existence check**: clients can normalize an email address and ask whether an active account exists.
2. **Sign-up**: validates email format and password strength, hashes the password, creates a workspace, application record, Admin and Member roles, sets activation status, and generates initial tokens.
3. **Two-step login**:
   - Clients submit `CredentialsInput`, which contains email, password, and target workspace.
   - The server returns a one-time `login_token`.
   - The client exchanges the `login_token` for an `IssuedTokenPair`, i.e., access and refresh tokens.
4. **Token renewal**: clients use a refresh token endpoint to obtain a new access token pair.

```mermaid
flowchart TD
  Start(["Sign In Flow"]) --> CheckUser["Check User Endpoint"]
  CheckUser --> Exists{"Account exists?"}
  Exists -->|No| AllowSignup["Allow Sign-Up"]
  Exists -->|Yes| SubmitCreds["Submit Credentials"]
  SubmitCreds --> LoginToken["Issue Login Token"]
  LoginToken --> ExchangeTokens["Exchange for Access + Refresh"]
  ExchangeTokens --> IssueSession["Issue Browser Session Cookies"]
  IssueSession --> Done(["Authenticated"])
```

**Diagram sources**
- [auth/routes.rs:40-L180](file://rust/crates/server/src/auth/routes.rs#L40-L180)

**Section sources**
- [auth/routes.rs:40-L200](file://rust/crates/server/src/auth/routes.rs#L40-L200)

### Session Management

Sessions bridge browser cookies and internal authentication state:
- Sessions are stored with user, optional workspace membership context, provider metadata, activity timestamps, and expiration.
- Generated session tokens are prefixed to distinguish them from bearer JWTs.
- Cookie names include secure `__Host-*` variants and less-secure variants for development.
- Sessions track impersonation flags and both impersonator and impersonated workspace identifiers where applicable.
- Tokens may be superseded, revoked, refreshed, or replaced depending on sign-in, sign-out, password change, or other security events.
- Cache keys and timeouts are applied alongside database lookup in session resolution.

```mermaid
stateDiagram-v2
  [*] --> Active
  Active --> Superseded : "Newer sign-in"
  Active --> Revoked : "Explicit sign-out"
  Active --> Expired : "Time passes"
  Superseded --> [*]
  Revoked --> [*]
  Expired --> [*]
```

**Diagram sources**
- [auth/session.rs:1-L160](file://rust/crates/server/src/auth/session.rs#L1-L160)

**Section sources**
- [auth/session.rs:1-L200](file://rust/crates/server/src/auth/session.rs#L1-L200)

### CSRF Protection

The CSRF middleware protects cookie-authenticated requests:
- Safe methods `GET`, `HEAD`, and `OPTIONS` pass through without CSRF checks.
- Any request carrying a non-empty `Authorization: Bearer ...` header bypasses cookie CSRF checks because bearer authentication is already explicit.
- For cookie-authenticated requests, the origin header is validated according to session configuration rules.
- Origin mismatches return a forbidden response with a specific error message.

```mermaid
flowchart TD
  Entry(["CSRF Middleware"]) --> MethodCheck{"Safe method?"}
  MethodCheck -->|Yes| Continue["Continue"]
  MethodCheck -->|No| BearerCheck{"Bearer token?"}
  BearerCheck -->|Yes| Continue
  BearerCheck -->|No| SessionCheck{"Has session cookie?"}
  SessionCheck -->|No| Continue
  SessionCheck -->|Yes| OriginCheck{"Origin allowed?"}
  OriginCheck -->|Yes| Continue
  OriginCheck -->|No| Forbidden["403 CSRF Origin Mismatch"]
```

**Diagram sources**
- [auth/csrf.rs:1-L99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)

**Section sources**
- [auth/csrf.rs:1-L99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)

### Two-Factor Authentication

TOTP two-factor authentication includes:
- Secure secret generation and Base32 encoding for authenticator apps.
- An issuer label derived from the Nudge display name or server name.
- Enrollment endpoints producing provisioning URIs.
- OTP code validation using configurable time steps, digit count, window tolerance, and SHA-1 HMAC computation.
- Recovery code issuance, redemption, rate limiting, backup code limits, and administrator-controlled recovery flows.
- Rate limiting guards around OTP submission, recovery code redemption, and recovery code issuance.
- Error paths covering invalid tokens, workspace mismatch, expired flows, self-targeting restrictions, and impersonation boundaries.
- Integration with session creation so that two-factor completion produces authenticated tokens and cookies.

```mermaid
flowchart TD
  Enroll["Enroll TOTP"] --> Secret["Generate Secret"]
  Secret --> Provision["Return Provisioning URI"]
  Provision --> Verify["Verify OTP Code"]
  Verify --> Valid{"Code Valid Within Window?"}
  Valid -->|Yes| Complete["Complete Enrollment / Step-Up"]
  Valid -->|No| Retry["Reject With Rate-Limit Error"]
  Complete --> Tokens["Issue Tokens or Continue Login"]
```

**Diagram sources**
- [auth/two_factor.rs:1-L180](file://rust/crates/server/src/auth/two_factor.rs#L1-L180)

**Section sources**
- [auth/two_factor.rs:1-L200](file://rust/crates/server/src/auth/two_factor.rs#L1-L200)

### External Identity Providers and Enterprise SSO

SSO routing provides:
- Google OAuth endpoints: `/auth/google` and `/auth/google/redirect`.
- Microsoft OAuth endpoints: `/auth/microsoft` and `/auth/microsoft/redirect`.
- OIDC endpoints: `/auth/oidc/login/{identityProviderId}` and `/auth/oidc/callback`.
- SAML endpoints: metadata, login, and callback routes bound to configured providers.
- An internal exchange endpoint for server-to-server SSO flows.

The shared SSO exchange handler consumes an exchange token, issues workspace-agnostic access and refresh tokens, and optionally creates browser session cookies for client-side SSO flows. Redirect responses and string sanitization utilities such as percent encoding and XML escaping support protocol-specific requirements.

```mermaid
sequenceDiagram
  participant Browser as "Browser"
  participant Google as "Google/Microsoft/OIDC/SAML"
  participant SsoRouter as "SSO Router"
  participant Flow as "Flow State"
  participant Tokens as "Token Issuer"
  participant Session as "Session Store"

  Browser->>SsoRouter: "Start SSO provider flow"
  SsoRouter->>Google: "Redirect to provider"
  Google->>SsoRouter: "Callback with exchange token"
  SsoRouter->>Flow: "Consume exchange token"
  Flow-->>SsoRouter: "Resolved user identity"
  SsoRouter->>Tokens: "Issue workspace-agnostic token pair"
  SsoRouter->>Session: "Issue session cookies"
  SsoRouter-->>Browser: "Success response"
```

**Diagram sources**
- [auth/routes.rs:1-L20](file://rust/crates/server/src/auth/routes.rs#L1-L20)

**Section sources**
- [auth/routes.rs:1-L40](file://rust/crates/server/src/auth/routes.rs#L1-L40)

### API Key Management

API keys provide programmatic, workspace-scoped authorization:
- Creation requires a key name, expiry, optional revocation date, and role binding within the workspace.
- Runtime checks reject revoked, expired, or missing API keys.
- Minting endpoints bind short-lived bearer JWTs to the requesting workspace and embed the key identifier.
- Public endpoints expose role information from workspace settings when authenticated by an API key.

```mermaid
flowchart TD
  CreateKey["Create API Key"] --> Validate["Validate Name, Expiry, Role"]
  Validate --> Store["Persist API Key Record"]
  Store --> MintToken["Mint Scoped Bearer Token"]
  MintToken --> Use["Use Token in Authorization Header"]
  Use --> Check["Validate Key in Middleware"]
  Check --> Authorized["Allowed Workspace Access"]
```

**Diagram sources**
- [auth/api_keys.rs:1-L200](file://rust/crates/server/src/auth/api_keys.rs#L1-L200)
- [auth/routes.rs:20-L80](file://rust/crates/server/src/auth/routes.rs#L20-L80)

**Section sources**
- [auth/api_keys.rs:1-L200](file://rust/crates/server/src/auth/api_keys.rs#L1-L200)
- [auth/routes.rs:20-L100](file://rust/crates/server/src/auth/routes.rs#L20-L100)

### Account Tokens

Account tokens are exposed as part of the auth router merge. They allow external integrations to act programmatically. Because the router merges their route set into the main authentication module, their endpoints follow the same security boundary as other auth operations but operate outside ordinary user sessions.

**Section sources**
- [auth/routes.rs:12-L20](file://rust/crates/server/src/auth/routes.rs#L12-L20)

### Current User Context and User Preferences

The authenticated user context is primarily surfaced through the metadata API's `currentUser` query rather than the raw password/token endpoints. The current-user handler constructs a user object using the authenticated principal's ID and workspace membership, selecting basic profile columns together with user preference columns from the user table.

The `core.user` table was extended by migration `20260101000200_core_user_preferences.sql` to add six user preference fields:

| Column | Type | Default Meaning |
|---|---|---|
| `timeZone` | String (`varchar`) | System timezone fallback |
| `dateFormat` | String (`varchar`) | System date format fallback |
| `timeFormat` | String (`varchar`) | System time format fallback |
| `numberFormat` | String (`varchar`) | System number formatting fallback |
| `colorScheme` | String (`varchar`) | System color scheme fallback |
| `uiScale` | String (`varchar`) | System UI scale fallback |

The current-user handler reads these values and maps `timeZone` into the response field `timeZone`; the test suite asserts that all six preference columns are present and returned alongside `id`, `email`, `locale`, `dateFormat`, `timeFormat`, `numberFormat`, `colorScheme`, and `uiScale`. The integration test also verifies that defaults match the database defaults defined in the migration:
- `timeZone`: `"system"`
- `dateFormat`: `"SYSTEM"`
- `timeFormat`: `"SYSTEM"`
- `numberFormat`: `"SYSTEM"`
- `colorScheme`: `"System"`
- `uiScale`: `"Default"`

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant MetadataHandler as "current-user handler"
  participant Db as "core.user"
  participant Migration as "20260101000200 preferences"
  participant Test as "Preference assertion"

  Client->>MetadataHandler: "GraphQL query(currentUser {...})"
  MetadataHandler->>Db: "Select user identity + preference columns"
  Db-->>MetadataHandler: "Row with preferences"
  MetadataHandler-->>Client: "currentUser id, email, locale, timeZone, dateFormat, timeFormat, numberFormat, colorScheme, uiScale"
  Note over Migration,Test: "Six preference columns added by migration and asserted by tests"
```

**Diagram sources**
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)
- [migrations/core/20260101000200_core_user_preferences.sql:1-L7](file://rust/crates/server/migrations/core/20260101000200_core_user_preferences.sql#L1-L7)
- [metadata/api/service.rs:6221-L6308](file://rust/crates/server/src/metadata/api/service.rs#L6221-L6308)

**Section sources**
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)
- [metadata/api/service.rs:6221-L6308](file://rust/crates/server/src/metadata/api/service.rs#L6221-L6308)
- [migrations/core/20260101000200_core_user_preferences.sql:1-L7](file://rust/crates/server/migrations/core/20260101000200_core_user_preferences.sql#L1-L7)

## Architecture Overview

```mermaid
graph TB
  subgraph "Incoming Requests"
    Route["Axum Routes"]
    Csrf["CSRF Middleware"]
  end

  subgraph "Identity Resolution"
    Extractor["Auth Extractor"]
    Jwt["JWT Verification"]
    Session["Session Resolve"]
    Provider["SSO Providers"]
  end

  subgraph "Core Auth Domain"
    Tokens["Token Manager"]
    TwoFactor["Two-Factor Manager"]
    ApiKeys["API Key Manager"]
  end

  subgraph "User Context"
    Handler["current-user handler"]
    UserService["Metadata API service"]
  end

  Route --> Csrf --> Extractor
  Extractor --> Jwt
  Extractor --> Session
  Route --> Tokens
  Route --> TwoFactor
  Route --> ApiKeys
  Route --> Provider
  Handler --> UserService
```

**Diagram sources**
- [auth/routes.rs:1-L40](file://rust/crates/server/src/auth/routes.rs#L1-L40)
- [auth/csrf.rs:1-L99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)
- [auth/middleware.rs:1-L150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)

## Detailed Component Analysis

### Password Flow Endpoints

| Endpoint | Method | Purpose | Main Behaviors |
|---|---:|---|---|
| `/auth/check-user` | POST | Determine if a normalized email corresponds to an existing active account | Normalizes email, queries user table |
| `/auth/sign-up` | POST | Create user, workspace, application, default roles, and issue tokens | Password hashing, subdomain reservation, activation state |
| `/auth/login-token` | POST | Convert email/password/workspace to a one-time login token | Validates credentials, stores transient login state |
| `/auth/tokens` | POST | Exchange login token for access and refresh tokens | Creates token pair and browser session cookies |
| `/auth/token` | POST | Renew tokens using a refresh token | Returns fresh access and refresh pairs |
| `/auth/sign-out` | POST | Terminate sessions and invalidate tokens | Clears cookies, revokes or supersedes sessions |
| `/auth/me` | GET | Return authenticated user context | Requires authenticated context via extractor |
| `/auth/roles` | GET | Return workspace roles | Resolves workspace from API key or session |

**Section sources**
- [auth/routes.rs:1-L200](file://rust/crates/server/src/auth/routes.rs#L1-L200)

### Two-Factor API Surface

| Endpoint Group | Method | Purpose | Security Notes |
|---|---:|---|---|
| TOTP provision | POST or GET (router-defined) | Generate secret and provisioning URI | Uses secure random secret; displays issuer |
| TOTP verify | POST or GET (router-defined) | Validate generated OTP code | Time-windowed validation with rate limits |
| Recovery code | Various | Issue, redeem, or manage backup codes | Stricter rate limits and administrative constraints |
| Method delete | POST or GET (router-defined) | Remove a two-factor method | Ownership and membership validation |

**Section sources**
- [auth/two_factor.rs:1-L200](file://rust/crates/server/src/auth/two_factor.rs#L1-L200)

### SSO Provider Routing

| Route Pattern | Method | Identity Source | Output |
|---|---:|---|---|
| `/auth/google` | GET | Google | Redirect to Google authorization |
| `/auth/google/redirect` | GET | Google callback | Exchange result, tokens, optional session |
| `/auth/microsoft` | GET | Microsoft | Redirect to Microsoft authorization |
| `/auth/microsoft/redirect` | GET | Microsoft callback | Exchange result, tokens, optional session |
| `/auth/oidc/login/{identityProviderId}` | GET | Configured OIDC provider | Redirect to IdP login |
| `/auth/oidc/callback` | GET | OIDC callback | Consume exchange token, issue tokens |
| `/auth/saml/metadata/{identityProviderId}` | GET | SAML provider | Metadata response |
| `/auth/saml/login/{identityProviderId}` | GET | SAML provider | Redirect to SAML login |
| `/auth/saml/callback/{identityProviderId}` | POST | SAML assertion | Exchange token, issue session |
| `/auth/sso/exchange-token` | POST | Internal exchange token | Server-to-server token and optional session |

**Section sources**
- [auth/routes.rs:1-L40](file://rust/crates/server/src/auth/routes.rs#L1-L40)

### Authorization Model Observations

Although fine-grained policy evaluation lives outside this module directory, the authentication layer contributes important context:
- Roles are created automatically during sign-up with universal identifiers for built-in Admin and Member roles.
- Role and permission metadata is exposed to clients through `/auth/roles` when accessed by an authenticated principal.
- User-to-workspace linkage appears as `userId`, `workspaceId`, and `userWorkspaceId` claims, supporting workspace-scoped enforcement downstream.
- Impersonation is modeled explicitly in both bearer claims and cached sessions, indicating that privileged flows can alter the effective actor.

The authentication context additionally exposes locale information through the metadata API's current-user query and returns six user preference columns added by the user-preferences migration. These fields represent display, localization, and platform appearance choices available to clients.

**Section sources**
- [auth/routes.rs:1-L200](file://rust/crates/server/src/auth/routes.rs#L1-L200)
- [auth/middleware.rs:20-L58](file://rust/crates/server/src/auth/middleware.rs#L20-L58)
- [auth/session.rs:80-L140](file://rust/crates/server/src/auth/session.rs#L80-L140)
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)

### User Preference Column Reference

| Field | Response Shape | Source Column | Default Value | Client Interpretation |
|---|---|---|---|---|
| `id` | `string` | `user.id` | Primary key value | User identity reference |
| `email` | `string` | `user.email` | Registration email | Verified user email |
| `locale` | `string` | `user.locale` | Example value such as `"fr"` | Language/locale setting |
| `timeZone` | `string` | `user."timeZone"` | `"system"` | Preferred timezone |
| `dateFormat` | `string` | `user."dateFormat"` | `"SYSTEM"` | Preferred date presentation |
| `timeFormat` | `string` | `user."timeFormat"` | `"SYSTEM"` | Preferred time presentation |
| `numberFormat` | `string` | `user."numberFormat"` | `"SYSTEM"` | Preferred numeric presentation |
| `colorScheme` | `string` | `user."colorScheme"` | `"System"` | Preferred theme mode |
| `uiScale` | `string` | `user."uiScale"` | `"Default"` | Preferred interface scaling |

**Section sources**
- [migrations/core/20260101000200_core_user_preferences.sql:1-L7](file://rust/crates/server/migrations/core/20260101000200_core_user_preferences.sql#L1-L7)
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)
- [metadata/api/service.rs:6288-L6308](file://rust/crates/server/src/metadata/api/service.rs#L6288-L6308)

### Token Lifecycle Summary

```mermaid
flowchart TD
  A["Sign Up or Login"] --> L["Login Token<br/>temporary"]
  L --> T["Access + Refresh Token Pair"]
  T --> C["Browser Session Cookie"]
  C --> Q["Protected Resource Calls"]
  T --> Renew["Renew Tokens Endpoint"]
  Renew --> T
  Q --> UseApi["Optional API Key Path"]
  UseApi --> ApiToken["Workspace-Scoped API Token"]
```

**Diagram sources**
- [auth/routes.rs:40-L200](file://rust/crates/server/src/auth/routes.rs#L40-L200)
- [auth/session.rs:1-L160](file://rust/crates/server/src/auth/session.rs#L1-L160)
- [auth/api_keys.rs:1-L200](file://rust/crates/server/src/auth/api_keys.rs#L1-L200)

**Section sources**
- [auth/routes.rs:40-L200](file://rust/crates/server/src/auth/routes.rs#L40-L200)
- [auth/session.rs:1-L160](file://rust/crates/server/src/auth/session.rs#L1-L160)
- [auth/api_keys.rs:1-L200](file://rust/crates/server/src/auth/api_keys.rs#L1-L200)

## Dependency Analysis

The authentication subsystem depends on:
- Axios-style HTTP routing via `axum`.
- Database access via SQL queries against core schema tables.
- UUIDs, JSON serialization, cryptographic primitives, base encoding, time handling, and random generation.
- Centralized error typing to represent invalid input, authentication failures, and server errors consistently.
- Application state that provides configuration, JWT signing, pool access, and service-wide capabilities.
- The metadata API handler infrastructure for exposing the current user and its preference fields.

```mermaid
graph LR
  Csrf["csrf.rs"] --> Session["session.rs"]
  Routes["routes.rs"] --> Csrf
  Routes --> TwoFactor["two_factor.rs"]
  Routes --> ApiKeys["api_keys.rs"]
  Handler["handlers.rs current-user"] --> MetaService["service.rs"]
  MetaService --> Db["core.user preferences"]
  Extractor["middleware.rs"] --> ApiKeys
  Extractor --> Session
```

**Diagram sources**
- [auth/csrf.rs:1-L99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)
- [auth/routes.rs:1-L40](file://rust/crates/server/src/auth/routes.rs#L1-L40)
- [auth/two_factor.rs:1-L40](file://rust/crates/server/src/auth/two_factor.rs#L1-L40)
- [auth/api_keys.rs:1-L60](file://rust/crates/server/src/auth/api_keys.rs#L1-L60)
- [auth/middleware.rs:1-L40](file://rust/crates/server/src/auth/middleware.rs#L1-L40)
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)
- [migrations/core/20260101000200_core_user_preferences.sql:1-L7](file://rust/crates/server/migrations/core/20260101000200_core_user_preferences.sql#L1-L7)

**Section sources**
- [auth/mod.rs:1-L15](file://rust/crates/server/src/auth/mod.rs#L1-L15)

## Performance Considerations

Observed performance characteristics suggest the following design priorities:
- Session resolution combines an in-memory cache namespace with database storage to reduce repeated lookups.
- Token exchange is split into a short-lived login token and a reusable refresh token pattern, reducing exposure of long-term secrets.
- Two-factor operations define constants for time windows, step durations, digits, and rate limits that constrain brute-force and replay attack surfaces while keeping interactive usability feasible.
- CSRF checks skip safe methods and bearer-authenticated requests, avoiding unnecessary origin validation for those paths.
- API key minting and validation perform bounded checks rather than full object materialization where possible, focusing on validity and scope.
- The current-user query reads a small fixed set of lightweight user columns, including preference strings, instead of loading large application or workspace objects through the normal auth path.

Practical implications:
- Short-lived access tokens reduce the impact of token leakage.
- Refresh token rotation can shorten useful token lifetimes while preserving user experience.
- Two-factor rate limiting prevents rapid OTP guessing at the cost of occasional user friction; monitoring should balance retry thresholds with abuse signals.
- Cache-only sessions improve responsiveness but must be paired with correct revocation semantics in persistence.
- User preference fields are stable string defaults and do not require dynamic joins, keeping the current-user response efficient.

[No sources needed since this section provides general guidance based on previously analyzed code behavior]

## Security Model

### Middleware-Based Security Pipeline

Requests enter the router, then pass through CSRF protection before reaching route handlers. Authentication context extraction resolves either:
- A verified bearer JWT, optionally validated further for API key ownership and lifetime.
- A session token carried in cookies, mapped back to an internal user and workspace context.

This order ensures:
- CSRF protections apply to cookie-based browser interactions.
- Bearer tokens are treated differently and bypass cookie CSRF checks when present.
- Downstream handlers can rely on a stable `AuthContext`.

**Section sources**
- [auth/csrf.rs:1-L99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)
- [auth/middleware.rs:60-L150](file://rust/crates/server/src/auth/middleware.rs#L60-L150)

### Validation and Protection Mechanisms

- Email normalization rejects malformed addresses and normalizes casing and spacing.
- Password validation enforces length constraints before hashing.
- Subdomain availability is checked during sign-up to prevent collisions.
- API key minting enforces existence, workspace ownership, non-revocation, and expiration.
- CSRF protection validates origins only for cookie-authenticated writes.
- Two-factor operations enforce rate limits, time windows, and membership constraints.
- Session management tracks revocation reasons and supersession to support logout and security-sensitive state changes.
- User preference columns have database-level defaults, ensuring the current-user response remains stable even before the client sets custom values.

**Section sources**
- [auth/routes.rs:40-L200](file://rust/crates/server/src/auth/routes.rs#L40-L200)
- [auth/api_keys.rs:60-L200](file://rust/crates/server/src/auth/api_keys.rs#L60-L200)
- [auth/csrf.rs:1-L99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)
- [auth/two_factor.rs:1-L120](file://rust/crates/server/src/auth/two_factor.rs#L1-L120)
- [auth/session.rs:60-L160](file://rust/crates/server/src/auth/session.rs#L60-L160)
- [migrations/core/20260101000200_core_user_preferences.sql:1-L7](file://rust/crates/server/migrations/core/20260101000200_core_user_preferences.sql#L1-L7)

### Authorization Model Notes

The authentication layer models authority using:
- Universal role identifiers that differentiate Admin and Member roles during workspace bootstrap.
- Per-workspace role metadata returned by `/auth/roles`.
- Claims containing user, workspace, workspace membership, provider, and impersonation data.
- Distinct token scopes (`Access`, `WorkspaceAgnostic`, `ApiKey`).

This suggests a role-based and workspace-scoped model that feeds downstream policy evaluation rather than implementing every business rule inside auth.

**Section sources**
- [auth/routes.rs:1-L200](file://rust/crates/server/src/auth/routes.rs#L1-L200)
- [auth/middleware.rs:20-L58](file://rust/crates/server/src/auth/middleware.rs#L20-L58)

## Troubleshooting Guide

### Common Authentication Errors and Causes

| Symptom | Likely Cause | Remediation |
|---|---|---|
| Missing authorization header | No bearer token and no session cookie was sent | Provide an `Authorization: Bearer ...` header or send the expected session cookie |
| Unsupported or invalid JWT token type | Malformed payload or wrong token category | Confirm that the client sends a valid `Access`, `WorkspaceAgnostic`, `Login`, or `ApiKey` token |
| Session token rejected from bearer path | Session tokens belong in cookies, not the Authorization header | Move session tokens to cookies |
| Unauthenticated requests | Neither bearer nor cookie identity could be resolved | Re-login, renew refresh tokens, or ensure SSO exchange completed |
| CSRF origin mismatch | Modified headers, proxy configuration, or cross-origin browser interaction with cookies | Configure allowed origins correctly or use bearer tokens for programmatic flows |
| Invalid or expired session | Token expired, revoked, superseded, or invalidated by another action | Sign in again; investigate why the session was superseded or revoked |
| API key revoked or expired | Key was manually revoked or exceeded its configured lifetime | Generate a new API key and update dependent applications |
| Workspace not found during API key validation | Workspace does not exist or has been deleted | Ensure the API key belongs to an active workspace |
| Two-factor code invalid | Wrong code, time skew, or rate limit hit | Regenerate QR, verify device clock, respect rate limits, or use recovery code |
| SSO exchange token missing | Callback payload did not include the expected token field | Inspect provider redirect and exchange handler inputs |
| `currentUser` response missing preference fields | Client query selected insufficient fields, or database migration has not been applied | Ensure the query selects all requested preference columns and run `20260101000200_core_user_preferences.sql` |

**Section sources**
- [auth/middleware.rs:60-L150](file://rust/crates/server/src/auth/middleware.rs#L60-L150)
- [auth/csrf.rs:1-L99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)
- [auth/session.rs:1-L120](file://rust/crates/server/src/auth/session.rs#L1-L120)
- [auth/api_keys.rs:120-L200](file://rust/crates/server/src/auth/api_keys.rs#L120-L200)
- [auth/two_factor.rs:1-L200](file://rust/crates/server/src/auth/two_factor.rs#L1-L200)
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)
- [metadata/api/service.rs:6221-L6308](file://rust/crates/server/src/metadata/api/service.rs#L6221-L6308)
- [migrations/core/20260101000200_core_user_preferences.sql:1-L7](file://rust/crates/server/migrations/core/20260101000200_core_user_preferences.sql#L1-L7)

### Current User Query Validation

If the `currentUser` response is unexpected, verify the following:
1. The request supplies a valid authenticated context via bearer token, session, or workspace API key.
2. The query selects all expected fields: `id`, `email`, `locale`, `timeZone`, `dateFormat`, `timeFormat`, `numberFormat`, `colorScheme`, and `uiScale`.
3. The `core.user` table includes the six preference columns introduced by the user-preferences migration.
4. The client interprets `"SYSTEM"` and `"System"` default values correctly before applying localized overrides.
5. The response matches the intended wire format used by upstream dependencies referencing the same shape.

**Section sources**
- [metadata/api/service.rs:6221-L6308](file://rust/crates/server/src/metadata/api/service.rs#L6221-L6308)
- [metadata/api/handlers.rs:1687-L1729](file://rust/crates/server/src/metadata/api/handlers.rs#L1687-L1729)
- [migrations/core/20260101000200_core_user_preferences.sql:1-L7](file://rust/crates/server/migrations/core/20260101000200_core_user_preferences.sql#L1-L7)

## Conclusion

Nudge's authentication architecture separates concerns cleanly between route dispatch, CSRF guardrails, identity extraction, session state, token issuance, and domain-specific flows like password login, two-factor authentication, SSO, and API key management. The extractor provides a unified `AuthContext` while supporting multiple identities: human users, workspace-scoped API callers, and external SSO exchanges. Sessions, tokens, CSRF policies, and two-factor controls work together to protect interactive and programmatic access.

The current-user context extends beyond authentication into localized user metadata. Through the metadata API handler and migration `20260101000200_core_user_preferences.sql`, clients can read locale and six preference fields—`timeZone`, `dateFormat`, `timeFormat`, `numberFormat`, `colorScheme`, and `uiScale`—with consistent database defaults. This enables frontend code to configure language, dates, numbers, themes, and scale based on the authenticated user's persisted preferences.

Operational security depends on:
- Keeping JWTs short-lived and rotating refresh tokens.
- Treating session cookies carefully and honoring CSRF origin rules.
- Restricting API keys to minimal workspace scopes and explicit expirations.
- Monitoring two-factor rate-limit and failure patterns.
- Using SSO flows for enterprise identity while ensuring internal exchange tokens are handled securely.
- Querying the `currentUser` endpoint with the expected schema and maintaining the user-preferences migration.
- Logging relevant state changes for sessions, tokens, two-factor activities, and administrator operations.