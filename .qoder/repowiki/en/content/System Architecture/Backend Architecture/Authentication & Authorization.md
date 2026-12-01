# Authentication & Authorization

<cite>
**Referenced Files in This Document**   
- [auth module index](file://rust/crates/server/src/auth/mod.rs)
- [authentication middleware](file://rust/crates/server/src/auth/middleware.rs)
- [HTTP authentication routes](file://rust/crates/server/src/auth/routes.rs)
- [business logic service](file://rust/crates/server/src/auth/service.rs)
- [session storage, cookies, and Redis session lifecycle](file://rust/crates/server/src/auth/session.rs)
- [JWT construction, verification, and key management](file://rust/crates/server/src/auth/jwt_service.rs)
- [token issuance helpers](file://rust/crates/server/src/auth/tokens.rs)
- [password hashing, encryption envelopes, and password policy](file://rust/crates/server/src/auth/crypto.rs)
- [CSRF origin validation middleware](file://rust/crates/server/src/auth/csrf.rs)
- [two-factor authentication flows](file://rust/crates/server/src/auth/two_factor.rs)
- [account tokens, invitations, password resets, and email verification](file://rust/crates/server/src/auth/account_tokens.rs)
- [API keys and scoped API authorization](file://rust/crates/server/src/auth/api_keys.rs)
- [single sign-on entry points and configuration](file://rust/crates/server/src/auth/sso.rs)
- [Google OAuth integration](file://rust/crates/server/src/auth/sso/google.rs)
- [Microsoft OAuth integration](file://rust/crates/server/src/auth/sso/microsoft.rs)
- [OpenID Connect integration](file://rust/crates/server/src/auth/sso/oidc.rs)
- [SAML integration](file://rust/crates/server/src/auth/sso/saml.rs)
- [SSO flow, exchange tokens, and social profile handling](file://rust/crates/server/src/auth/sso/flow.rs)
- [workspace activation, membership transitions, and impersonation boundaries](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [normalized error model](file://rust/crates/server/src/auth/error.rs)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Authentication Endpoints](#authentication-endpoints)
7. [Single Sign-On Integration](#single-sign-on-integration)
8. [Account Tokens and Workflows](#account-tokens-and-workflows)
9. [Security Considerations](#security-considerations)
10. [Performance Considerations](#performance-considerations)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Conclusion](#conclusion)

## Introduction

This document explains the authentication and authorization system for the Nudge server. It covers how users register, log in, authenticate with passwords, two-factor authentication, SSO providers, API keys, and workspace-scoped identities. It describes the middleware pipeline that attaches authenticated context to requests, JWT token types and lifetimes, session storage in Redis-backed persistence, token refresh, CSRF protection, security headers, and multi-workspace membership validation.

The implementation is modular: HTTP routes receive requests, business logic services orchestrate identity and workspace operations, sessions store active browser state, JWTs provide short-lived request credentials, API keys provide machine-to-machine access, and two-factor or SSO layers add step-up authentication and third-party provider trust.

## Project Structure

The authentication subsystem lives under `rust/crates/server/src/auth`. The module index declares all subcomponents, and each concern has its own file:

| Area | Responsibility | Key files |
|---|---|---|
| Pipeline | Middleware extracts tokens, resolves sessions, validates API keys | `middleware.rs` |
| Routes | Public authentication endpoints | `routes.rs`, `two_factor.rs`, `account_tokens.rs`, `api_keys.rs`, `sso.rs` |
| Business Logic | Registration, login, token renewal, role resolution | `service.rs` |
| Sessions | Cookie handling, Redis-based persistence, revocation | `session.rs` |
| JWT | ES256 signing, rotation, kid-based verification | `jwt_service.rs`, `signing_keys.rs` |
| Tokens | Access, refresh, login, workspace-agnostic tokens | `tokens.rs` |
| Crypto | Password hashes, AES-GCM envelope, HKDF-derived keys | `crypto.rs` |
| CSRF | Protects cookie-authenticated form submissions | `csrf.rs` |
| Two-Factor | TOTP, recovery codes, step-up 2FA | `two_factor.rs` |
| Account Tokens | Email verification, password reset, invitations | `account_tokens.rs` |
| API Keys | Scoped, revocable, expired-token-safe tokens | `api_keys.rs` |
| SSO | Google, Microsoft, OIDC, SAML | `sso.rs` and provider modules |
| Workspace Lifecycle | Activation, membership transitions, impersonation boundaries | `workspace_lifecycle.rs` |

```mermaid
graph TB
    Client["Browser, CLI, or API client"]
    Routes["Authentication routes<br/>register, login, logout, tokens, API keys, SSO"]
    Pipeline["Auth middleware<br/>Extract bearer / session<br/>Resolve claims"]
    Session["Session layer<br/>Redis-backed session store"]
    JWT["JWT service<br/>ES256 signing, key rotation"]
    Service["Auth service<br/>Email, workspace, roles"]
    TOTP["Two-factor layer"]
    Accounts["Account tokens<br/>invitations, password reset"]
    APIKeys["API key layer"]
    Providers["SSO providers<br/>Google, Microsoft, OIDC, SAML"]
    DB["PostgreSQL core tables"]

    Client --> Routes
    Routes --> Pipeline
    Routes --> TOTP
    Routes --> Accounts
    Routes --> Providers
    Pipeline --> Session
    Pipeline --> JWT
    Pipeline --> APIKeys
    Routes --> Service
    Service --> DB
    TOTP --> DB
    Accounts --> DB
    Providers --> DB
    APIKeys --> DB
```

**Diagram sources**
- [auth module index:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [authentication middleware:8-150](file://rust/crates/server/src/auth/middleware.rs#L8-L150)
- [HTTP authentication routes:17-39](file://rust/crates/server/src/auth/routes.rs#L17-L39)
- [JWT construction, verification, and key management:17-159](file://rust/crates/server/src/auth/jwt_service.rs#L17-L159)
- [token issuance helpers:12-276](file://rust/crates/server/src/auth/tokens.rs#L12-L276)

**Section sources**
- [auth module index:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)

## Core Components

### Auth Context and Token Types

Authenticated requests are represented by an `AuthContext`. It contains:

| Field | Meaning |
|---|---|
| `token_type` | Whether the identity came from an access token, refresh token, API key, workspace-agnostic token, playground token, or similar category |
| `user_id` | The authenticated user when present |
| `workspace_id` | The workspace scope required by endpoint contracts |
| `user_workspace_id` | The per-user-per-workspace linkage ID |
| `workspace_member_id` | Membership identifier when available |
| `api_key_id` | API key owner reference when using API-key authentication |
| `agent_id` | Optional downstream agent identity for delegation contexts |
| `auth_provider` | The provenance of the credential such as password, Google, Microsoft, SSO, or impersonation |
| `is_impersonating` | Whether the current identity is acting on behalf of another user |

JWT tokens carry a `type` claim that maps to values such as access, refresh, workspace-agnostic, login, API key, playground, file, and file upload. The middleware parses this claim first, then branches on whether the token represents a human session, a workspace-scoped identity, or a machine-scoped API key.

### Error Model

Errors use a normalized structure with three fields: HTTP status code, structured error code, and messages. Common variants include unauthenticated, invalid input, forbidden, internal server error, invalid JWT token type, user not found, and workspace not found. Database errors and core-layer errors are converted into `AuthError` through standard conversion implementations.

**Section sources**
- [authentication middleware:8-79](file://rust/crates/server/src/auth/middleware.rs#L8-L79)
- [JWT construction, verification, and key management:17-60](file://rust/crates/server/src/auth/jwt_service.rs#L17-L60)
- [token issuance helpers:12-62](file://rust/crates/server/src/auth/tokens.rs#L12-L62)
- [normalized error model:6-100](file://rust/crates/server/src/auth/error.rs#L6-L100)

## Architecture Overview

### Request Pipeline

Most protected endpoints do not implement authentication directly. Instead, they accept an `AuthContext` parameter provided by Axum's request extraction. The extraction order is:

1. Read the `Authorization` header.
2. If it begins with `Bearer`, validate the bearer token through the JWT service.
3. Reject bearer tokens that look like session prefixes because session tokens must come from cookies.
4. For API-key tokens, perform an extra runtime check against the persisted API key record.
5. Otherwise, fall back to cookie authentication by extracting the session cookie.
6. Resolve the session, validate its contents, and parse the stored payload into `AuthContext`.
7. Return the context so handlers can enforce workspace membership, permissions, and two-factor requirements.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Routes as "Route handler"
    participant Extractor as "AuthContext extractor"
    participant JWT as "JWT service"
    participant APIKeys as "API key validator"
    participant Session as "Session resolver"

    Client->>Routes: "Request with headers"
    Routes->>Extractor: "FromRequestParts<AppState>"
    alt "Bearer token present"
        Extractor->>JWT: "Verify(token)"
        JWT-->>Extractor: "Claims"
        alt "Token type is API_KEY"
            Extractor->>APIKeys: "Validate workspace + key + expiry + revocation"
            APIKeys-->>Extractor: "Valid or error"
        end
    else "Cookie session"
        Extractor->>Session: "Extract and resolve session"
        Session-->>Extractor: "Resolved session payload"
    else "Missing credentials"
        Extractor-->>Routes: "Unauthenticated error"
    end
    Extractor-->>Routes: "AuthContext"
    Routes-->>Client: "Response"
```

**Diagram sources**
- [authentication middleware:80-150](file://rust/crates/server/src/auth/middleware.rs#L80-L150)
- [API keys and scoped API authorization:134-211](file://rust/crates/server/src/auth/api_keys.rs#L134-L211)

**Section sources**
- [authentication middleware:17-150](file://rust/crates/server/src/auth/middleware.rs#L17-L150)

## Detailed Component Analysis

### JWT Signing and Verification

JWTs use ES256 with P-256 keys. Each token includes:

| Claim | Purpose |
|---|---|
| `type` | Required token category |
| `iat` | Issued-at timestamp |
| `exp` | Expiration timestamp |
| `jti` | Optional JWT ID, used for refresh tokens and API key tokens |
| `sub`, `userId` | User identifier depending on token type |
| `workspaceId` | Workspace scope where applicable |
| `authProvider` | Credential source |
| `targetedTokenType` | The token category a refresh token may renew |
| `isImpersonating` | Impersonation state propagated into subsequent access tokens |

Signing uses the current EC private key. Verification supports both the legacy app secret path and modern kid-based public key lookup. A signed JWT cannot be trusted solely by inspection; middleware calls the verifier, which checks algorithm, kid, signature, and expiration before trusting claims.

Key rotation is managed by `SigningKeyManager`:

- It loads or creates the current key.
- It caches the current signing pair for approximately 60 seconds.
- Public keys are stored as PEM and can be resolved by their UUID `kid`.
- Private keys are stored encrypted and decrypted at load time using configured raw encryption keys.
- When rotating, existing keys are marked non-current before inserting the new key.

```mermaid
classDiagram
    class JwtService {
        -string app_secret
        -SigningKeyManager signing_keys
        +sign(claims, token_type, expires_in_secs, jwt_id) string
        +decode_payload(token) Value
        +verify(token) Value
        +verify_with_expiration(token, enforce_expiration) Value
        +verify_typed_with_expiration(token, expected, enforce_expiration) Value
    }

    class SigningKeyManager {
        -PgPool pool
        -Vec~string~ raw_keys
        -RwLock cache
        +current_key() SigningKeyPair
        +public_key_for_kid(kid) string
    }

    class SigningKeyPair {
        +Uuid id
        +string public_key_pem
        +string private_key_pem
    }

    class TokenType {
        <<enum>>
        ACCESS
        REFRESH
        WORKSPACE_AGNOSTIC
        LOGIN
        API_KEY
        PLAYGROUND
        FILE
        FILE_UPLOAD
        as_str() string
        parse(raw) TokenType
    }

    JwtService --> SigningKeyManager : "uses"
    SigningKeyManager --> SigningKeyPair : "loads or creates"
    JwtService --> TokenType : "adds type claim"
```

**Diagram sources**
- [JWT construction, verification, and key management:17-240](file://rust/crates/server/src/auth/jwt_service.rs#L17-L240)
- [key management:10-152](file://rust/crates/server/src/auth/signing_keys.rs#L10-L152)

**Section sources**
- [JWT construction, verification, and key management:17-300](file://rust/crates/server/src/auth/jwt_service.rs#L17-L300)
- [key management:10-152](file://rust/crates/server/src/auth/signing_keys.rs#L10-L152)

### Sessions, Cookies, and Redis

Sessions are intended for browser clients. The following rules apply:

- Session tokens are prefixed and sent via cookies named for secure and insecure transport modes.
- Cookie selection respects an opt-in request header and navigational safety rules.
- Resolved sessions contain user identity, optional workspace identity, auth provider, impersonation flags, and expiration.
- A short Redis-style cached session object is used in addition to database rows to reduce repeated loading cost.
- Refresh tokens live in the application token table with explicit expiration.
- Sessions can be revoked due to sign-out, supersession, password changes, or two-factor resets.

Key behaviors:

| Behavior | Policy |
|---|---|
| Bearer reuse of session tokens | Forbidden; session tokens only accepted from cookies |
| Origin-checked cookie requests | CSRF-mismatch returns forbidden unless bypass conditions are met |
| Safe methods | GET, HEAD, OPTIONS pass CSRF checks without validating `Origin` |
| Bearer presence | Skips CSRF validation because bearer APIs are assumed not vulnerable to cross-site cookie submission |
| Session cookie naming | Uses host-prefixed names for secure cookies plus fallback names for older clients |
| Session lifetime and activity tracking | Includes active timestamps, creation timestamps, and expiration |
| Revocation reason propagation | Allows distinguishing between generic invalidation and supersession events |

```mermaid
stateDiagram-v2
    [*] --> Active
    Active --> Expired : "TTL reached"
    Active --> Superseded : "New sign-in replaces session"
    Active --> Revoked : "Sign out, password change, or 2FA reset"
    Expired --> [*]
    Superseded --> [*]
    Revoked --> [*]
```

**Diagram sources**
- [session storage, cookies, and Redis session lifecycle:25-97](file://rust/crates/server/src/auth/session.rs#L25-L97)
- [session storage, cookies, and Redis session lifecycle:102-146](file://rust/crates/server/src/auth/session.rs#L102-L146)

**Section sources**
- [session storage, cookies, and Redis session lifecycle:25-200](file://rust/crates/server/src/auth/session.rs#L25-L200)
- [CSRF origin validation middleware:9-63](file://rust/crates/server/src/auth/csrf.rs#L9-L63)

### Password Authentication and Registration

Registration performs the following steps:

1. Normalize and validate the email address.
2. Enforce a UTF-16 character-length password policy.
3. Reject duplicates.
4. Hash the password.
5. Create the workspace, application, default admin and member roles, and schema information in a transaction.
6. Generate workspace identifiers, subdomain, and invitation hash.
7. Issue a token pair and create a browser session for successful registration.

Login proceeds in stages that separate user-secret verification from token issuance:

- Credentials verify an email and password against stored hashes.
- A one-time login token is issued for that workspace and email.
- The frontend exchanges that temporary login token for an access/refresh token pair and a browser session.

Password hashing uses bcrypt with a configurable work factor. Password validation checks length and disallows embedded newlines. Encryption envelopes use AES-256-GCM with randomly generated nonces and HKDF-derived workspace-scoped keys.

**Section sources**
- [business logic service:33-120](file://rust/crates/server/src/auth/service.rs#L33-L120)
- [business logic service:122-200](file://rust/crates/server/src/auth/service.rs#L122-L200)
- [HTTP authentication routes:63-165](file://rust/crates/server/src/auth/routes.rs#L63-L165)
- [password hashing, encryption envelopes, and password policy:163-222](file://rust/crates/server/src/auth/crypto.rs#L163-L222)

### Token Renewal Mechanism

Token renewal is driven by the refresh token route. The handler:

1. Accepts a refresh token.
2. Validates it through the JWT service.
3. Issues a new access token and a replacement refresh token.
4. Creates a new cookie session marked as coming from the renewal bridge rather than initial sign-in.

Refresh tokens are persisted with `REFRESH_TOKEN` type, include the target token type (for example, access), and expire according to configuration. Access tokens are short-lived and contain user, workspace, and user-workspace linkage details.

```mermaid
sequenceDiagram
    participant Frontend as "Frontend"
    participant Routes as "/auth/token"
    participant Service as "Renew token"
    participant JWT as "JWT service"
    participant Session as "Session layer"

    Frontend->>Routes: "POST refresh_token"
    Routes->>Service: "renew_token(refresh_token)"
    Service->>JWT: "Verify refresh token"
    JWT-->>Service: "Claims"
    Service->>JWT: "Sign access token and new refresh token"
    JWT-->>Service: "Issued token pair"
    Service-->>Routes: "Issued token pair"
    Routes->>Session: "Issue session from renewal bridge"
    Session-->>Routes: "Cookies"
    Routes-->>Frontend: "New tokens and cookies"
```

**Diagram sources**
- [HTTP authentication routes:142-165](file://rust/crates/server/src/auth/routes.rs#L142-L165)
- [token issuance helpers:134-200](file://rust/crates/server/src/auth/tokens.rs#L134-L200)

**Section sources**
- [HTTP authentication routes:123-165](file://rust/crates/server/src/auth/routes.rs#L123-L165)
- [token issuance helpers:134-200](file://rust/crates/server/src/auth/tokens.rs#L134-L200)

### Logout

Logout clears browser session cookies and optionally records refresh token invalidation through the session layer. The response sets cleared cookie values only if a session cookie was present.

For API key consumers, logout is implicit once the key is revoked or expires. There is no equivalent bearer-clear mechanism since those tokens do not rely on browser cookies.

**Section sources**
- [HTTP authentication routes:167-186](file://rust/crates/server/src/auth/routes.rs#L167-L186)
- [session storage, cookies, and Redis session lifecycle:25-97](file://rust/crates/server/src/auth/session.rs#L25-L97)

### API Key Support

API keys provide workspace-scoped machine authentication. They are validated in two places:

1. During middleware authentication when an API-key JWT is presented.
2. During API key minting and lifecycle operations through explicit validation functions.

Validation ensures:

- The referenced workspace exists and is not deleted.
- The API key belongs to the workspace.
- The API key is not revoked.
- The API key has not expired.
- Minted tokens include `workspaceId`, optional `agentId`, and optional `jti`.

The maximum token lifetime defaults to a very long value derived from years plus hours, but minting caps effective lifetime to zero or less as one second.

```mermaid
flowchart TD
    Start(["API key JWT received"]) --> LookupWorkspace["Check workspace exists and is not deleted"]
    LookupWorkspace --> Found{"Workspace found?"}
    Found -- "No" --> Forbidden["Return forbidden error"]
    Found -- "Yes" --> LookupKey["Load API key by ID and workspace"]
    LookupKey --> Exists{"Key exists?"}
    Exists -- "No" --> Revoked["Return forbidden error"]
    Exists -- "Yes" --> CheckRevoked{"Is revoked?"}
    CheckRevoked -- "Yes" --> Revoked
    CheckRevoked -- "No" --> CheckExpiry{"Has expired?"}
    CheckExpiry -- "Yes" --> Revoked
    CheckExpiry -- "No" --> Allow["Allow authenticated request"]
```

**Diagram sources**
- [authentication middleware:97-110](file://rust/crates/server/src/auth/middleware.rs#L97-L110)
- [API keys and scoped API authorization:134-211](file://rust/crates/server/src/auth/api_keys.rs#L134-L211)

**Section sources**
- [API keys and scoped API authorization:17-273](file://rust/crates/server/src/auth/api_keys.rs#L17-L273)
- [authentication middleware:97-110](file://rust/crates/server/src/auth/middleware.rs#L97-L110)

### Two-Factor Authentication

Two-factor authentication supports:

- TOTP enrollment and verification using RFC-compliant URIs and SHA-1 with six-digit, 30-second steps.
- Recovery code generation, usage, rate limiting, and revocation-aware reset flows.
- Step-up challenges requiring a second factor for sensitive actions.
- Rate-limited OTP validation and redemption.
- Session invalidation reasons tied to two-factor reset.

Important constants include:

| Concept | Value |
|---|---|
| TOTP period | 30 seconds |
| Verification window | One step tolerance |
| OTP digits | Six |
| Used OTP TTL | Multiple windows covering retry overlap |
| OTP rate limit window | 15 minutes |
| Recovery code issue rate limit window | One hour |
| Recovery code redemption rate limit window | 15 minutes |

Two-factor protects workflows by requiring method provisioning, OTP verification, recovery-code fallback, or administrative recovery for workspace members.

**Section sources**
- [two-factor authentication flows:18-150](file://rust/crates/server/src/auth/two_factor.rs#L18-L150)

### Workspace Membership Validation

Access tokens carry `userId`, `workspaceId`, and `userWorkspaceId`. Token issuance queries the `userWorkspace` relationship to ensure the user actually belongs to the requested workspace before embedding the linkage ID in the access token. Role and permission checks happen downstream; token issuance itself enforces basic membership linkage.

Workspace-specific API contexts also extract workspace identity from API keys or other tokens so endpoints can validate ownership and avoid horizontal privilege escalation across workspaces.

**Section sources**
- [token issuance helpers:64-90](file://rust/crates/server/src/auth/tokens.rs#L64-L90)
- [HTTP authentication routes:188-200](file://rust/crates/server/src/auth/routes.rs#L188-L200)

## Authentication Endpoints

### Registered Routes

The main authentication router registers:

| Route | Method | Purpose |
|---|---|---|
| `/auth/check-user` | POST | Determine whether an email is already registered |
| `/auth/sign-up` | POST | Create a user and workspace, set initial session |
| `/auth/login-token` | POST | Authenticate credentials and return a short-lived login token |
| `/auth/tokens` | POST | Exchange a login token for an access/refresh token pair |
| `/auth/token` | POST | Refresh an access token using a refresh token |
| `/auth/sign-out` | POST | Invalidate session cookies and optionally invalidate refresh tokens |
| `/auth/me` | GET | Fetch current authenticated user context |
| `/auth/roles` | GET | Resolve workspace roles for current caller |
| `/auth/api-keys` | POST | Create an API key |
| `/auth/api-keys/token` | POST | Mint a workspace-scoped API bearer token |
| `/auth/api-keys/revoke` | POST | Revoke an existing API key |

Additional routers merged into the same namespace include two-factor account operations, account tokens for invitations and password resets, workspace lifecycle operations, and SSO routes.

```mermaid
flowchart TD
    CheckUser["/auth/check-user"]
    SignUp["/auth/sign-up"]
    LoginToken["/auth/login-token"]
    AuthTokens["/auth/tokens"]
    Token["/auth/token"]
    SignOut["/auth/sign-out"]
    Me["/auth/me"]
    Roles["/auth/roles"]
    ApiKeys["/auth/api-keys"]
    ApiKeyToken["/auth/api-keys/token"]
    RevokeApiKey["/auth/api-keys/revoke"]
    TwoFactor["/auth/... two-factor routes"]
    AccountTokens["/auth/... account tokens"]
    WorkspaceLifecycle["/auth/... workspace lifecycle"]
    SSO["/auth/google, microsoft, oidc, saml, exchange-token"]

    SignUp --> LoginToken --> AuthTokens --> Token
    SignInFlow["Password/Social sign-in"]
    LoginToken --> SignInFlow
    AccountTokens --> SignInFlow
    TwoFactor --> SignInFlow
    WorkspaceLifecycle --> SignInFlow
    Me --> Roles
    ApiKeyToken --> Roles
```

**Diagram sources**
- [HTTP authentication routes:17-39](file://rust/crates/server/src/auth/routes.rs#L17-L39)
- [two-factor authentication flows:1-150](file://rust/crates/server/src/auth/two_factor.rs#L1-L150)
- [account tokens, invitations, password resets, and email verification:40-90](file://rust/crates/server/src/auth/account_tokens.rs#L40-L90)
- [single sign-on entry points and configuration:61-118](file://rust/crates/server/src/auth/sso.rs#L61-L118)

**Section sources**
- [HTTP authentication routes:17-39](file://rust/crates/server/src/auth/routes.rs#L17-L39)
- [HTTP authentication routes:41-200](file://rust/crates/server/src/auth/routes.rs#L41-L200)

## Single Sign-On Integration

### General Flow

Each SSO provider follows the same conceptual pattern:

1. Start redirects the client to the provider’s authorization URL.
2. The provider authenticates the user.
3. The backend callback receives an authorization code.
4. Backend exchanges the code for an access token.
5. Backend fetches the user profile.
6. Backend issues a signed SSO exchange token.
7. The frontend exchanges that token at `/auth/sso/exchange-token`.
8. Exchange returns workspace-agnostic access and refresh tokens and establishes a browser session.

The exchange token is persisted in the application token table with a fixed TTL, consumed exactly once, and bound to the authenticated user and auth provider metadata.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant App as "Nudge SSO entry point"
    participant Provider as "OAuth/OIDC/SAML provider"
    participant Flow as "SSO flow layer"
    participant DB as "Application token store"
    participant Client as "Frontend client"

    Browser->>App: "Start SSO"
    App-->>Provider: "Redirect to authorize URL"
    Provider-->>App: "Callback with authorization code"
    App->>Flow: "Authenticate and build social profile"
    Flow->>DB: "Insert one-time exchange token"
    Flow-->>Browser: "Redirect to frontend with exchange token fragment"
    Client->>App: "POST exchange-token"
    App->>DB: "Consume exchange token"
    App-->>Client: "Access + refresh tokens + session cookies"
```

**Diagram sources**
- [single sign-on entry points and configuration:61-118](file://rust/crates/server/src/auth/sso.rs#L61-L118)
- [SSO flow, exchange tokens, and social profile handling:88-157](file://rust/crates/server/src/auth/sso/flow.rs#L88-L157)

**Section sources**
- [single sign-on entry points and configuration:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)

### Google and Microsoft

Google and Microsoft use OAuth authorization code flow:

- Authorization URLs include client ID, callback, scope, and state.
- State carries workspace invite information, billing checkout data, locale, return path, and optional OAuth retry counters.
- Code exchange requires client ID, client secret, redirect URI, and grant type.
- User info is fetched with the returned access token.
- Google requires verified email fields.
- Microsoft maps principal name or email to the social profile.
- Both use the shared guarded HTTP client.

Configuration is environment-driven. Providers are disabled unless explicitly enabled and populated with client ID, secret, and callback URL.

**Section sources**
- [Google OAuth integration:12-200](file://rust/crates/server/src/auth/sso/google.rs#L12-L200)
- [Microsoft OAuth integration:12-200](file://rust/crates/server/src/auth/sso/microsoft.rs#L12-L200)
- [SSO configuration:12-70](file://rust/crates/server/src/auth/sso/config.rs#L12-L70)

### OpenID Connect

OIDC support includes discovery-driven endpoint resolution, JWKS caching, preferred signing algorithm negotiation, and strict issuer validation. Discovery documents require HTTPS for endpoints and reject malformed issuers. JWKS parsing filters RSA signing keys and ignores non-signing or non-RSA entries.

Discovery and JWKS results are locally cached for 10 minutes to reduce external dependency load. Errors around unsupported algorithms, missing endpoints, or network failures are translated into structured authentication errors.

**Section sources**
- [OpenID Connect integration:18-200](file://rust/crates/server/src/auth/sso/oidc.rs#L18-L200)

### SAML

SAML support decodes base64 responses, parses XML assertions, locates subject confirmation elements, validates assertion timestamps, and extracts identity attributes. Response parsing handles deflated or direct payloads and rejects malformed or empty assertions. Configuration supports an environment flag for accepting unverified assertions, although production deployments should keep validation enabled.

**Section sources**
- [SAML integration:10-150](file://rust/crates/server/src/auth/sso/saml.rs#L10-L150)
- [SSO configuration:60-70](file://rust/crates/server/src/auth/sso/config.rs#L60-L70)

## Account Tokens and Workflows

### Email Verification

Email verification uses short-lived application tokens. The feature can be enforced through an environment variable. Sending verification emails is throttled per email and workspace-wide, preventing enumeration and abuse.

Verification links embed the token and the email for client-side routing.

### Password Reset

Password reset workflow:

1. Client requests a reset link with an email.
2. Server rate-limits resets per email within a sliding window.
3. Server stores a short-lived password reset token.
4. Server sends a reset URL with the token.
5. Client validates the reset token.
6. Client updates the password while the token is still valid.
7. Successful update causes session revocation for associated credentials so prior sessions become invalid.

### Invitations

Invitation tokens support batch invites with duplicate-checking normalization. Rate limits exist per email, per workspace, and per sender domain to prevent invitation flooding. Invitations can be sent, resent, listed, deleted, and accepted.

```mermaid
flowchart TD
    Request["Request password reset link"]
    Throttle["Apply email-based throttle"]
    Throttle --> Exists{"Email permitted?"}
    Exists -- "No" --> Limit["Return rate limit error"]
    Exists -- "Yes" --> Store["Store short-lived reset token"]
    Store --> Send["Send email with reset link"]
    Send --> Validate["Validate token"]
    Validate --> Valid{"Valid and not expired?"}
    Valid -- "No" --> Invalid["Return invalid token error"]
    Valid -- "Yes" --> Update["Update password"]
    Update --> Invalidation["Invalidate related sessions and tokens"]
    Invalidation --> Done["Reset complete"]
```

**Diagram sources**
- [account tokens, invitations, password resets, and email verification:40-120](file://rust/crates/server/src/auth/account_tokens.rs#L40-L120)
- [account tokens, invitations, password resets, and email verification:122-200](file://rust/crates/server/src/auth/account_tokens.rs#L122-L200)

**Section sources**
- [account tokens, invitations, password resets, and email verification:40-200](file://rust/crates/server/src/auth/account_tokens.rs#L40-L200)

## Security Considerations

### Threat Mitigations

| Threat | Mitigation |
|---|---|
| Cross-site request forgery | CSRF validation for cookie-authenticated requests; safe-method bypass; bearer token bypass |
| Session fixation or hijacking | Secret session tokens, cookie-only acceptance for session tokens, refresh bridges, revocation, supersession |
| Token replay | Short access token lifetimes, refresh tokens stored centrally, single-consumption SSO exchange tokens, token expiration |
| Weak signatures | ES256 keys, kid-based key rotation, HMAC fallback only for legacy app secret path |
| Misuse of API keys | Workspace scoping, revocation check, expiration check, JTI linkage, bearer scheme enforcement |
| Brute-force password guesses | Bcrypt hashing, login token split from credential exchange, rate-limited SSO and account-token flows |
| Social-engineered SSO redirection | Stateless SSO authorization codes, server-side code exchange, bounded exchange tokens |
| Identity mismatch | Workspace binding on access tokens and API keys, workspace lookup during API-key validation |
| Data leakage in logs | Normalized error codes with limited message exposure through the error model |
| Unauthorized impersonation | Impersonation restrictions, permission checks, two-factor requirement for server-level impersonation, separate impersonation session cookies |

### Best Practices Aligned with Implementation

- Prefer bearer APIs for automation and avoid sending browser cookies over untrusted scripts.
- Always use the renewal bridge behavior to rotate refresh tokens on access token renewal.
- Rotate signing keys through the configured signing key manager rather than replacing secrets manually.
- Keep CSRF validation enabled for browser forms and avoid exposing session cookies to untrusted JavaScript unless necessary.
- Require two-factor authentication for privileged operations in production environments.
- Restrict SSO providers through environment variables instead of allowing arbitrary OIDC/IAM endpoints blindly.
- Treat API keys as high-value secrets and revoke them immediately after compromise.
- Use HTTPS endpoints for all SSO providers and rely on strict issuer and algorithm validation for OIDC.

**Section sources**
- [CSRF origin validation middleware:9-63](file://rust/crates/server/src/auth/csrf.rs#L9-L63)
- [authentication middleware:87-150](file://rust/crates/server/src/auth/middleware.rs#L87-L150)
- [JWT construction, verification, and key management:117-240](file://rust/crates/server/src/auth/jwt_service.rs#L117-L240)
- [workspace activation, membership transitions, and impersonation boundaries:18-73](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L18-L73)

## Performance Considerations

| Area | Characteristic | Practical guidance |
|---|---|---|
| JWT verification | Local cryptographic operation with cached current key | Keep signing key cache active; avoid per-request rekey materialization |
| Session lookup | May combine cached session objects and database rows | Use reasonable session TTLs and avoid excessive session churn |
| Refresh token validation | Requires database insert/read cycle | Minimize unnecessary renewals and reuse access tokens until near expiration |
| API key validation | Database lookup per bearer request | Cache frequently accessed workspace and key data if needed at higher levels |
| SSO discovery | Cached discovery and JWKS for OIDC | Avoid disabling caching unless strictly testing identity provider drift |
| Email flows | Potentially asynchronous queue dispatch | Do not block request latency on slow SMTP delivery |
| Rate limiting | Bucket counters based on constant-size windows | Tune windows and limits per deployment scale and threat model |

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Unauthenticated Requests

Common causes:

- Missing `Authorization` header.
- Non-`Bearer` scheme.
- Expired JWT.
- Unsupported JWT token type.
- Expired or revoked session.
- Superseded session caused by a newer login.
- Missing or rejected SSO exchange token.

Remediation:

- Verify the token value reaches the server unchanged.
- Confirm the token type matches the endpoint expectation.
- Renew access tokens using the refresh endpoint before expiry.
- Clear cookies and reauthenticate when sessions are superseded.
- Check error responses for structured codes such as `UNAUTHENTICATED`, `INVALID_JWT_TOKEN_TYPE`, or session-specific codes.

**Section sources**
- [authentication middleware:112-150](file://rust/crates/server/src/auth/middleware.rs#L112-L150)
- [session storage, cookies, and Redis session lifecycle:148-189](file://rust/crates/server/src/auth/session.rs#L148-L189)
- [normalized error model:6-46](file://rust/crates/server/src/auth/error.rs#L6-L46)

### Forbidden or Workspace Errors

- API key revoked or expired.
- API key does not belong to the requested workspace.
- Workspace deleted or missing.
- User not a member of the requested workspace.
- Insufficient permissions or impersonation restrictions.

Remediation:

- Recreate the API key if expired or revoked.
- Ensure the token’s `workspaceId` matches the resource.
- Verify membership through the access token and workspace membership APIs.
- Avoid impersonation unless the caller has explicit privileges and meets two-factor requirements.

**Section sources**
- [API keys and scoped API authorization:134-211](file://rust/crates/server/src/auth/api_keys.rs#L134-L211)
- [token issuance helpers:64-90](file://rust/crates/server/src/auth/tokens.rs#L64-L90)
- [workspace activation, membership transitions, and impersonation boundaries:18-100](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L18-L100)

### CSRF Rejection

A cookie-authenticated request may be rejected when:

- It is not a safe method.
- It lacks a bearer token.
- It has a session cookie.
- Its `Origin` header is absent or not allowed by configuration.

Remediation:

- Include a valid `Origin` header.
- Use a bearer token for programmatic APIs.
- Preserve cookies for browser navigation flows.
- Configure the allowed origin list through server configuration.

**Section sources**
- [CSRF origin validation middleware:9-63](file://rust/crates/server/src/auth/csrf.rs#L9-L63)

### Two-Factor Failures

Symptoms include codes rejected, recovery codes invalid, or prompts requiring 2FA even after enabling it.

Remediation:

- Confirm TOTP device sync is within the 30-second step window.
- Use recovery codes only after confirmed method loss.
- Clear or re-provision the authentication method when method state is corrupted.
- Retry after rate-limit windows expire.
- Admin recovery requires sufficient server-level privileges.

**Section sources**
- [two-factor authentication flows:18-200](file://rust/crates/server/src/auth/two_factor.rs#L18-L200)

### SSO Problems

Symptoms include access denied, missing user info, or malformed issuer errors.

Remediation:

- Enable the provider through environment variables.
- Confirm client ID, secret, and callback URL match the provider’s console settings.
- Check network connectivity to provider endpoints.
- Validate OIDC issuer URLs and endpoint schemes.
- Check whether provider-required fields like email verification are satisfied.
- Review error redirects for SSO flow error messages.

**Section sources**
- [SSO configuration:12-70](file://rust/crates/server/src/auth/sso/config.rs#L12-L70)
- [Google OAuth integration:38-114](file://rust/crates/server/src/auth/sso/google.rs#L38-L114)
- [Microsoft OAuth integration:38-114](file://rust/crates/server/src/auth/sso/microsoft.rs#L38-L114)
- [OpenID Connect integration:126-200](file://rust/crates/server/src/auth/sso/oidc.rs#L126-L200)

## Conclusion

The authentication system separates concerns cleanly between bearer tokens, cookie sessions, API keys, and provider flows. JWTs are short-lived and strongly typed; sessions persist active browser state with revocation and supersession support; API keys are workspace-scoped and revocable; two-factor provides step-up security; SSO integrates multiple providers through standardized flow patterns.

Operational security depends on correct configuration: TLS, CSRF origins, provider enablement flags, strong signing keys, reasonable timeouts, rate limits, email delivery reliability, and workspace membership validation. For compliance and auditability, prefer structured error responses, token rotation, short-lived secrets, and minimal logging of sensitive values.