# JWT Token Handling

<cite>
**Referenced Files in This Document**
- [jwt_service.rs](file://rust/crates/server/src/auth/jwt_service.rs)
- [signing_keys.rs](file://rust/crates/server/src/auth/signing_keys.rs)
- [crypto.rs](file://rust/crates/server/src/auth/crypto.rs)
- [error.rs](file://rust/crates/server/src/auth/error.rs)
- [middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [tokens.rs](file://rust/crates/server/src/auth/tokens.rs)
- [routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
- [generate-jwt-test-vectors.mjs](file://rust/tools/generate-jwt-test-vectors.mjs)
- [Cargo.toml](file://rust/Cargo.toml)
- [PERFORMANCE.md](file://rust/PERFORMANCE.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Security Considerations](#security-considerations)
8. [Performance and Release Baseline](#performance-and-release-baseline)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Appendices](#appendices)

## Introduction
This document explains how Nudge issues, validates, rotates, and revokes authentication tokens. The primary token format is a JSON Web Token signed with ES256. Legacy HS256 tokens are still accepted for backward compatibility. Tokens encode user identity, workspace scope, optional impersonation state, temporal constraints, issuer key identifiers, and type-scoped claims such as refresh target or login context. Access tokens are short-lived without persistent storage, while refresh tokens are persisted and support renewal and revocation through a grace-period-aware model. Session cookies bridge front-end applications to the server using an internal session mechanism rather than embedding bearer credentials in every cookie.

Rust dependencies used by the signing stack—`base64`, `sha2`, `hmac`, `p256`, and `rand`—are pinned through the workspace dependency declarations, including the security-updated release baseline referenced by the repository performance notes. The SSO layer continues to use `quick-xml` for OIDC XML parsing and SAML processing.

## Project Structure
JWT-related code lives under the server authentication module:

| Area | Responsibility |
|---|---|
| `auth/jwt_service.rs` | Claims mutation, signing, base decoding, signature verification, algorithm dispatch |
| `auth/signing_keys.rs` | Key loading, current-key caching, public-key lookup, key creation and rotation |
| `auth/middleware.rs` | Authorization header parsing, token-to-context conversion, API key revalidation |
| `auth/tokens.rs` | High-level issuance helpers, refresh-token validation, token pairs |
| `auth/crypto.rs` | Encrypted private key storage envelope and legacy secret derivation |
| `auth/routes.rs` | Public REST endpoints for sign-up, login tokens, token issuance, renewal, and sign-out |
| `front-core/client.rs` | Front-end HTTP client configuration including bearer token and session cookie support |
| `tools/generate-jwt-test-vectors.mjs` | Test vector generator for legacy HS256 and ES256 examples |

```mermaid
graph TB
    subgraph "Server Auth Layer"
        Routes["auth/routes.rs<br/>REST endpoints"]
        Service["auth/service.rs<br/>Authentication flows"]
        Tokens["auth/tokens.rs<br/>Issuance + refresh logic"]
        Jws["auth/jwt_service.rs<br/>Sign / Verify JWT"]
        Keys["auth/signing_keys.rs<br/>Signing key manager"]
        Crypto["auth/crypto.rs<br/>Encrypted keys<br/>Legacy secrets"]
        Middleware["auth/middleware.rs<br/>Request auth pipeline"]
        Errors["auth/error.rs<br/>Auth error model"]
    end

    subgraph "Frontend"
        FrontClient["front-core/client.rs<br/>Bearer + session cookie"]
    end

    Routes --> Service
    Service --> Tokens
    Tokens --> Jws
    Jws --> Keys
    Keys --> Crypto
    Middleware --> Jws
    FrontClient --> Routes
    Middleware --> Errors
    Routes --> Errors
```

**Diagram sources**
- [routes.rs:22-36](file://rust/crates/server/src/auth/routes.rs#L22-L36)
- [jwt_service.rs:35-80](file://rust/crates/server/src/auth/jwt_service.rs#L35-L80)
- [tokens.rs:62-97](file://rust/crates/server/src/auth/tokens.rs#L62-L97)
- [signing_keys.rs:23-49](file://rust/crates/server/src/auth/signing_keys.rs#L23-L49)
- [middleware.rs:36-112](file://rust/crates/server/src/auth/middleware.rs#L36-L112)
- [crypto.rs:45-75](file://rust/crates/server/src/auth/crypto.rs#L45-L75)
- [client.rs:120-132](file://rust/crates/front-core/src/client.rs#L120-L132)

**Section sources**
- [routes.rs:22-65](file://rust/crates/server/src/auth/routes.rs#L22-L65)

## Core Components

### Token Types
Nudge distinguishes tokens by a `type` claim. Supported types include access tokens, refresh tokens, workspace-agnostic tokens, login tokens, API key tokens, playground tokens, file tokens, and file-upload tokens. Validation can enforce an expected type.

| Token type | Intended audience | Principal | Workspace scope |
|---|---|---|---|
| `ACCESS` | Per-workspace resources | User | Required |
| `REFRESH` | Renewal endpoint | User | Optional; may be scoped to one workspace |
| `WORKSPACE_AGNOSTIC` | Account-wide operations | User | None |
| `LOGIN` | Login flow bootstrap | Email identifier | Per workspace |
| `API_KEY` | Machine or agent access | API key ID plus optional agent ID | Required |
| `PLAYGROUND` | Interactive access | User | Required |
| `FILE`, `FILE_UPLOAD` | File-oriented operations | Context depends on usage | Usually workspace-specific |

**Section sources**
- [jwt_service.rs:21-57](file://rust/crates/server/src/auth/jwt_service.rs#L21-L57)
- [middleware.rs:20-112](file://rust/crates/server/src/auth/middleware.rs#L20-L112)

### Claim Payloads
Tokens are JSON objects encoded into the JWT body. All issued tokens receive common temporal metadata. Workspace-specific tokens add user and workspace identity fields.

| Claim | Meaning | Typical presence |
|---|---|---|
| `sub` | Subject: user ID, email, or workspace depending on token type | Always |
| `userId` | Numeric or UUID-style user identifier where relevant | Access, refresh, workspace-agnostic tokens |
| `workspaceId` | Scoped resource boundary | Access, login, refresh, workspace-restricted tokens |
| `userWorkspaceId` | Join entity between user and workspace | Access tokens |
| `userWorkspaceMemberId` | Membership record for finer-grained permissions | Access tokens parsed by middleware |
| `authProvider` | Origin authentication method | Many account-scoped tokens |
| `isImpersonating` | Whether the subject is acting on behalf of another actor | Parsed by middleware |
| `targetedTokenType` | What kind of token a refresh token should produce | Refresh tokens |
| `jti` | Unique token identifier | Refresh tokens, login tokens, API-key-backed contexts |
| `agentId` | Identity of programmatic caller | API key and agent-scoped tokens |
| `type` | Internal token classification | All tokens produced by `JwtService` |
| `iat` | Issued-at timestamp | All tokens signed through `JwtService::sign` |
| `exp` | Expiration timestamp | All tokens signed through `JwtService::sign` |
| `kid` | Signing key identifier | ES256 headers |

Access tokens contain both `sub` and `userId` because the request context supports either field, with a fallback from `userId` to `sub`. Refresh tokens may carry no workspace ID when used for workspace-agnostic renewal scenarios.

**Section sources**
- [tokens.rs:62-97](file://rust/crates/server/src/auth/tokens.rs#L62-L97)
- [tokens.rs:100-115](file://rust/crates/server/src/auth/tokens.rs#L100-L115)
- [tokens.rs:120-145](file://rust/crates/server/src/auth/tokens.rs#L120-L145)
- [middleware.rs:36-112](file://rust/crates/server/src/auth/middleware.rs#L36-L112)

## Architecture Overview

```mermaid
sequenceDiagram
    participant Client as "Frontend"
    participant Server as "HTTP Router"
    participant Auth as "Auth Service"
    participant Token as "Token Issuer"
    participant DB as "PostgreSQL"
    participant JWTSvc as "JWT Service"
    participant Keys as "SigningKeyManager"

    Client->>Server: "POST /auth/sign-up or /auth/login-token"
    Server->>Auth: "Validate input and authenticate"
    Auth->>DB: "Store user or validate login"
    DB-->>Auth: "User/workspaces rows"
    Auth->>Token: "issue_token_pair(...)"
    Token->>JWTSvc: "Sign access token"
    JWTSvc->>Keys: "Get current ES256 key"
    Keys-->>JWTSvc: "Current key pair"
    JWTSvc-->>Token: "JWT"
    Token->>DB: "Insert refresh token record"
    DB-->>Token: "Refresh token ID"
    Token-->>Auth: "Issued token pair"
    Auth->>Server: "Issue session cookies and response"
    Server-->>Client: "Cookies + tokens"
```

**Diagram sources**
- [routes.rs:67-124](file://rust/crates/server/src/auth/routes.rs#L67-L124)
- [tokens.rs:153-187](file://rust/crates/server/src/auth/tokens.rs#L153-L187)
- [jwt_service.rs:35-80](file://rust/crates/server/src/auth/jwt_service.rs#L35-L80)
- [signing_keys.rs:37-49](file://rust/crates/server/src/auth/signing_keys.rs#L37-L49)

The access token is signed by the current ES256 key without a persistent database row. The refresh token is stored in `core.appToken` and linked to a user, optional workspace, expiration, and status. On renewal, the backend reads and possibly updates the stored refresh token before issuing new tokens.

**Section sources**
- [routes.rs:22-124](file://rust/crates/server/src/auth/routes.rs#L22-L124)
- [tokens.rs:153-187](file://rust/crates/server/src/auth/tokens.rs#L153-L187)

## Detailed Component Analysis

### JWT Service
The JWT service is responsible for:
- Adding immutable metadata such as `type`, `jti`, `iat`, and `exp`.
- Selecting the active signing key via `SigningKeyManager`.
- Encoding the ES256 header with header fields `alg`, `typ`, and `kid`.
- Building a signing input from the URL-safe base64-encoded header and payload.
- Verifying tokens only when their signature and time bounds are valid.

#### Signing Algorithm and Header
For modern tokens:
- Algorithm: `ES256`
- Header type: `JWT`
- Key ID: drawn from the active signing key
- Signature: ECDSA over P-256 (ES256)

For legacy tokens:
- Algorithm: `HS256`
- No required `kid`
- Secret derived from application secret, optionally bounded by workspace or user identity and token type.

```mermaid
classDiagram
    class JwtService {
        +app_secret String
        +signing_keys SigningKeyManager
        +sign(claims, token_type, expires_in_secs, jwt_id) string
        +decode_payload(token) Value?
        +verify(token) Value
        +verify_with_expiration(token, enforce_expiration) Value
        +verify_typed(token, expected) Value
        +verify_typed_with_expiration(token, expected, enforce_expiration) Value
    }

    class SigningKeyManager {
        +current_key() SigningKeyPair
        +public_key_for_kid(kid) string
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
    }

    JwtService --> SigningKeyManager : "uses current key"
    JwtService --> TokenType : "sets type claim"
```

**Diagram sources**
- [jwt_service.rs:21-125](file://rust/crates/server/src/auth/jwt_service.rs#L21-L125)

**Section sources**
- [jwt_service.rs:35-125](file://rust/crates/server/src/auth/jwt_service.rs#L35-L125)

### Signing Key Management
The signing key manager provides:
- In-memory caching of the active key pair for 60 seconds.
- Loading the current unrevoked signing key from PostgreSQL.
- Decrypting the stored private key using one of the configured raw encryption keys.
- Generating and rotating a new current key when none exists.
- Fetching the public key associated with a given `kid` during verification.

Key rotation behavior:
- When creating a key, existing current keys are marked non-current.
- The new private key is encrypted and persisted alongside its public key.
- Verification only accepts public keys for unrevoked records.

```mermaid
flowchart TD
    Start(["Get current key"]) --> CacheCheck["Read cached key pair"]
    CacheCheck --> Cached{"Cache fresh?"}
    Cached -->|Yes| ReturnCache["Return cached key"]
    Cached -->|No| LockCache["Acquire write lock"]
    LockCache --> Recheck["Check again after lock"]
    Recheck --> Loaded{"Cached loaded after lock?"}
    Loaded -->|Yes| ReturnCache
    Loaded -->|No| LoadOrCreate["Load or create current key"]
    LoadOrCreate --> HasStored{"Existing unrevoked current key?"}
    HasStored -->|Yes| Decrypt["Decrypt private key"]
    Decrypt --> Wrap["Wrap as key pair"]
    HasStored -->|No| Create["Generate P-256 key pair"]
    Create --> MarkInactive["Mark previous key inactive"]
    MarkInactive --> Persist["Persist public key and encrypted private key"]
    Persist --> Wrap
    Wrap --> StoreCache["Store in cache"]
    StoreCache --> ReturnCache
```

**Diagram sources**
- [signing_keys.rs:37-83](file://rust/crates/server/src/auth/signing_keys.rs#L37-L83)
- [signing_keys.rs:100-153](file://rust/crates/server/src/auth/signing_keys.rs#L100-L153)

**Section sources**
- [signing_keys.rs:23-153](file://rust/crates/server/src/auth/signing_keys.rs#L23-L153)

### Token Lifecycle Management

#### Issuance Flow
Access tokens are produced directly from user identity and workspace identity. Refresh tokens are persisted and tied to a generated identifier that doubles as the JWT `jti`.

```mermaid
sequenceDiagram
    participant Caller as "Auth Service"
    participant Tokens as "tokens.rs helpers"
    participant DB as "PostgreSQL"
    participant JWS as "JwtService"
    participant Keys as "SigningKeyManager"

    Caller->>Tokens: "issue_access_token(user, workspace, provider)"
    Tokens->>DB: "Resolve userWorkspaceId"
    DB-->>Tokens: "workspace-user relation"
    Tokens->>JWS: "Sign(claims, ACCESS, TTL, jti=None)"
    JWS->>Keys: "current_key()"
    Keys-->>JWS: "Active ES256 key"
    JWS-->>Tokens: "access_token"

    Caller->>Tokens: "issue_refresh_token(user, workspace, provider, ACCESS)"
    Tokens->>DB: "INSERT appToken(type=REFRESH_TOKEN)"
    DB-->>Tokens: "row id"
    Tokens->>JWS: "Sign(claims, REFRESH, TTL, jti=row_id)"
    JWS-->>Tokens: "refresh_token"
```

**Diagram sources**
- [tokens.rs:62-97](file://rust/crates/server/src/auth/tokens.rs#L62-L97)
- [tokens.rs:153-187](file://rust/crates/server/src/auth/tokens.rs#L153-L187)
- [jwt_service.rs:35-80](file://rust/crates/server/src/auth/jwt_service.rs#L35-L80)
- [signing_keys.rs:37-49](file://rust/crates/server/src/auth/signing_keys.rs#L37-L49)

#### Renewal and Grace Periods
A refresh token carries a `targetedTokenType` claim so that renewal can issue the appropriate replacement token. Renewal validation checks:
- Signature validity.
- Exact refresh token type.
- Presence and parseability of `jti`.
- Presence and parseability of `userId`.
- Persistence in the refresh-token table.
- Revocation information returned from storage.

The result includes whether a token is renewable within a grace period. A grace period allows renewal if the token has been revoked but not too long ago and does not carry a revocation reason that explicitly disallows renewal.

```mermaid
flowchart TD
    Start(["Receive refresh token"]) --> VerifyType["Verify JWT type == REFRESH"]
    VerifyType --> ExtractClaims["Extract jti and userId"]
    ExtractClaims --> Query["Query core.appToken"]
    Query --> Found{"Row found?"}
    Found -->|No| Reject["Reject as invalid"]
    Found -->|Yes| InspectRevocation["Inspect revokedAt and revokedReason"]
    InspectRevocation --> Grace{"Grace period applicable?"}
    Grace -->|No and revoked| HardRevoke["Treat as hard revocation"]
    Grace -->|Yes| AllowRenew["Allow renewal bridge"]
    HardRevoke --> Reject
    AllowRenew --> IssueNew["Issue new token pair"]
    IssueNew --> Done(["Return new tokens"])
```

**Diagram sources**
- [tokens.rs:201-276](file://rust/crates/server/src/auth/tokens.rs#L201-L276)

**Section sources**
- [tokens.rs:62-97](file://rust/crates/server/src/auth/tokens.rs#L62-L97)
- [tokens.rs:153-276](file://rust/crates/server/src/auth/tokens.rs#L153-L276)

#### Revocation Mechanisms
Revocation for refresh tokens is implemented through stored state rather than per-access-token blocking lists:
- Insertion gives each refresh token a database identifier equal to `jti`.
- Sign-out and explicit revocation paths mark this row with a revocation time and optional reason.
- Renewal consults revocation data and may apply a grace window.
- Expired refresh tokens fail persistence queries and are rejected.

There is no shown access-token revocation list. Because access tokens are short-lived and validated primarily by signature and expiry, their deactivation relies on key rotation, session invalidation, and frontend logout.

**Section sources**
- [tokens.rs:153-187](file://rust/crates/server/src/auth/tokens.rs#L153-L187)
- [tokens.rs:201-276](file://rust/crates/server/src/auth/tokens.rs#L201-L276)

### Token Validation and Request Middleware
Requests accept two principal identities:
1. `Authorization: Bearer <token>`
2. A session cookie managed by the session subsystem.

Session cookies whose value is a known user-session prefix cannot be used as bearer tokens; the middleware rejects them outright to prevent misuse across transport channels. For normal bearer tokens, the middleware:
- Parses the header.
- Verifies the JWT.
- Converts the payload into an `AuthContext`.
- Re-validates API keys when the token type is API key–related.

For session-based requests, the middleware resolves the stored session and parses its payload directly rather than validating it as an external bearer JWT.

```mermaid
flowchart TD
    Request(["Incoming request"]) --> BearerCheck{"Bearer header present?"}
    BearerCheck -->|Yes| PrefixCheck{"Is prefix a session token?"}
    PrefixCheck -->|Yes| Reject["Reject: session tokens belong in cookies"]
    PrefixCheck -->|No| Verify["state.jwt.verify(token)"]
    Verify --> Parse["parse_payload(payload)"]
    Parse --> ApiKey{"TokenType is API_KEY?"}
    ApiKey -->|Yes| ValidateApiKey["Revalidate API key"]
    ApiKey -->|No| BuildContext["Build AuthContext"]
    ValidateApiKey --> BuildContext
    BearerCheck -->|No| Cookie{"Has session cookie?"}
    Cookie -->|Yes| ResolveSession["resolve_session(...)"]
    ResolveSession --> Parse
    Cookie -->|No| Missing["Missing authorization header"]
    BuildContext --> Success(["AuthContext available"])
```

**Diagram sources**
- [middleware.rs:77-150](file://rust/crates/server/src/auth/middleware.rs#L77-L150)

**Section sources**
- [middleware.rs:1-35](file://rust/crates/server/src/auth/middleware.rs#L1-L35)
- [middleware.rs:36-150](file://rust/crates/server/src/auth/middleware.rs#L36-L150)

### Error Handling
All authentication failures surface as typed `AuthError` values. Common statuses include:
- `401 UNAUTHENTICATED`: Invalid signature, expired token, missing credentials, malformed JWT fields.
- `400 INVALID_INPUT`: Client-supplied input problems.
- `403 FORBIDDEN_EXCEPTION` or `INVALID_JWT_TOKEN_TYPE`: Unsupported or forbidden token classification.
- `500 INTERNAL_SERVER_ERROR`: Internal decoding, encryption, or database errors.

Malformed tokens consistently map to unauthenticated responses; structural problems such as wrong part count, illegal base64 encoding, missing algorithm, missing key ID for ES256, or failed signature verification do not expose low-level cryptographic details.

**Section sources**
- [error.rs:8-101](file://rust/crates/server/src/auth/error.rs#L8-L101)
- [jwt_service.rs:88-125](file://rust/crates/server/src/auth/jwt_service.rs#L88-L125)
- [jwt_service.rs:219-289](file://rust/crates/server/src/auth/jwt_service.rs#L219-L289)
- [middleware.rs:77-150](file://rust/crates/server/src/auth/middleware.rs#L77-L150)

## Dependency Analysis

```mermaid
graph LR
    Routes["auth/routes.rs"] --> ServiceMod["auth/service.rs"]
    ServiceMod --> TokensMod["auth/tokens.rs"]
    TokensMod --> JWTSvc["auth/jwt_service.rs"]
    JWTSvc --> SigningKeys["auth/signing_keys.rs"]
    SigningKeys --> CryptoMod["auth/crypto.rs"]
    Middleware["auth/middleware.rs"] --> JWTSvc
    Middleware --> ApiKeys["auth/api_keys.rs"]
    JWTSvc --> Errors["auth/error.rs"]
    Routes --> Errors
```

**Diagram sources**
- [routes.rs:22-36](file://rust/crates/server/src/auth/routes.rs#L22-L36)
- [jwt_service.rs:12-23](file://rust/crates/server/src/auth/jwt_service.rs#L12-L23)
- [signing_keys.rs:14-21](file://rust/crates/server/src/auth/signing_keys.rs#L14-L21)
- [middleware.rs:9-14](file://rust/crates/server/src/auth/middleware.rs#L9-L14)

Coupling analysis:
- `JwtService` depends on `SigningKeyManager` but not on request handling code, keeping cryptographic concerns isolated.
- `SigningKeyManager` depends on the database pool and the shared encryption utility.
- Request authentication is centralized in `middleware.rs`, which decouples route handlers from raw JWT validation.
- Tests in `jwt_service.rs` exercise both `ES256` and legacy `HS256` behaviors and verify malformed-token rejection.

**Section sources**
- [jwt_service.rs:290-389](file://rust/crates/server/src/auth/jwt_service.rs#L290-L389)

## Security Considerations

| Concern | Current design | Recommended practices |
|---|---|---|
| Signing algorithm | ES256 for current tokens; limited HS256 for legacy | Prefer ES256 exclusively after legacy migration |
| Key escrow | Private key stored encrypted with instance or per-workspace encryption envelope | Restrict encryption key exposure; manage keys in a dedicated secret store |
| Distributed signing | Single current key resolved per process with local cache | Share encrypted private keys securely; rotate uniformly across replicas |
| Replay prevention | Short access-token lifetime; refresh-token persistence and revocation | Avoid accepting replayed refresh tokens; log suspicious renewal attempts |
| Token theft protection | Bearer vs session separation, strict header prefix checks | Use HTTPS, secure cookies, same-site settings, and least-privilege scopes |
| Key rotation | New current key marks previous key inactive | Rotate on schedule and incidents; validate `kid` and cache TTL policy |
| Malformed tokens | Centralized unauthenticated error mapping | Log minimal diagnostic traces and avoid leaking internals to clients |
| Rust dependency baseline | Workspace pins `base64`, `sha2`, `hmac`, `p256`, and `rand`; security-updated release documented separately | Review Cargo dependency upgrades against RustSec advisories before upgrading |
| SSO XML/SVG processing | `quick-xml` remains in the dependency graph for OIDC and SAML flows | Audit parser configurations and limits before exposing SSO inputs beyond existing endpoints |

**Section sources**
- [jwt_service.rs:88-125](file://rust/crates/server/src/auth/jwt_service.rs#L88-L125)
- [signing_keys.rs:86-153](file://rust/crates/server/src/auth/signing_keys.rs#L86-L153)
- [crypto.rs:45-117](file://rust/crates/server/src/auth/crypto.rs#L45-L117)
- [error.rs:8-101](file://rust/crates/server/src/auth/error.rs#L8-L101)
- [Cargo.toml](file://rust/Cargo.toml)

## Performance and Release Baseline
Performance results must name the binary, build date, hardware, workers, and scenario. The existing historical figures predate the current main-line work and are retained only as background measurements.

The security-updated release measurement documents the post-dependency-security merge:
- Binary size: 15 MiB
- SHA-256: `4a86f2de57d3a0b00abac59c0368b746f0ea6e880e4c72d5d808f24438e2dcb9`
- Quiet-host benchmark (`tools/parity-bench.py`, 8 workers × 250 requests):
  - `GET /healthz`: 3,398.8 rps at 1.36× Twenty throughput
  - Unauthenticated `POST /graphql { __typename }`: 8,845.8 rps at 6.74× Twenty throughput
- Both sides returned zero errors.

Previous comparison points remain useful as historical context, but the updated baseline replaces earlier commit-specified output when comparing the security-updated production build.

| Scenario | Historical reference | Security-updated release |
|---|---:|---:|
| `GET /healthz` | 1,546.3 → 2,507.7 rps | 2,492.0 → 3,398.8 rps (1.36×) |
| Unauthenticated GraphQL typename | 1,778.3 → 7,837.1 rps | 1,313.2 → 8,845.8 rps (6.74×) |

**Section sources**
- [PERFORMANCE.md](file://rust/PERFORMANCE.md)

## Troubleshooting Guide

### Common Symptom: “Token invalid”
**Likely causes:**
- Wrong number of dot-separated parts.
- Illegal base64url encoding.
- Missing or unsupported `alg`.
- Missing `kid` for an ES256 token.
- Unrecognizable or revoked key ID.
- Incorrect public key for the key ID.
- Tampered header or payload.
- Expired token when expiration enforcement is enabled.
- Mismatch between requested type and actual type.

**Diagnostic steps:**
1. Check the number of segments in the token.
2. Decode the header and confirm `alg` is `ES256`.
3. Verify `kid` corresponds to an unrevoked signing key.
4. Confirm the runtime’s effective key material matches the signing key used at issuance.
5. Validate `exp` against current time.
6. For renewal errors, inspect refresh-token revocation state in `core.appToken`.

**Section sources**
- [jwt_service.rs:88-125](file://rust/crates/server/src/auth/jwt_service.rs#L88-L125)
- [jwt_service.rs:219-289](file://rust/crates/server/src/auth/jwt_service.rs#L219-L289)
- [tokens.rs:201-276](file://rust/crates/server/src/auth/tokens.rs#L201-L276)

### Common Symptom: “Unsupported token type”
**Likely causes:**
- Custom or outdated client sending an unknown `type` claim.
- Using a workspace-agnostic token where a workspace-scoped token is required.
- Middleware receiving an API-key token where an access token is expected.

**Diagnostic steps:**
1. Read the token payload and check `type`.
2. Confirm the requesting service expects that token type.
3. Ensure the frontend or API client attaches the correct credential: bearer for access tokens, session cookie for internal session bridges, or API-key-bearing token for agents.

**Section sources**
- [middleware.rs:36-112](file://rust/crates/server/src/auth/middleware.rs#L36-L112)
- [jwt_service.rs:201-214](file://rust/crates/server/src/auth/jwt_service.rs#L201-L214)

### Common Symptom: Session token sent as a Bearer
The middleware rejects session tokens presented as bearer values because they are meant to live only in cookies.

**Resolution:**
- Send session-based authentication using the cookie supplied by the `/auth/*` endpoints.
- Use `Authorization: Bearer <JWT>` only for externally issued JWTs.
- Use the front-end client configuration options for bearer and cookie modes.

**Section sources**
- [middleware.rs:77-150](file://rust/crates/server/src/auth/middleware.rs#L77-L150)
- [client.rs:120-132](file://rust/crates/front-core/src/client.rs#L120-L132)

## Appendices

### Example: Custom Claim Addition
Adding custom claims is done at issuance before signing:
1. Construct a JSON object.
2. Add domain-specific fields beside the standard fields.
3. Call the token issuer helper to embed type, timestamps, and identifiers.
4. The resulting object becomes the decoded payload.

Custom claims must remain serializable, bounded, and non-authoritative outside the backend. If downstream validation needs them, extract them in middleware or handler code after successful `JwtService::verify`.

**Section sources**
- [jwt_service.rs:35-80](file://rust/crates/server/src/auth/jwt_service.rs#L35-L80)
- [tokens.rs:62-115](file://rust/crates/server/src/auth/tokens.rs#L62-L115)
- [middleware.rs:18-76](file://rust/crates/server/src/auth/middleware.rs#L18-L76)

### Example: Conditional Token Scopes
Use token types rather than broad permission flags:
- Use `ACCESS` for single-workspace resources.
- Use `WORKSPACE_AGNOSTIC` for account management.
- Use `API_KEY` with an `agentId` claim for programmatic callers.
- Use `targetedTokenType` on refresh tokens to constrain renewal output.

Middleware already differentiates these cases and populates `AuthContext` accordingly.

**Section sources**
- [jwt_service.rs:21-57](file://rust/crates/server/src/auth/jwt_service.rs#L21-L57)
- [tokens.rs:153-187](file://rust/crates/server/src/auth/tokens.rs#L153-L187)
- [middleware.rs:60-112](file://rust/crates/server/src/auth/middleware.rs#L60-L112)

### Example: Frontend Persistent Authentication
Frontends can operate in two major modes:
1. **Bearer mode**: Store and send a JWT in the `Authorization` header.
2. **Session-cookie mode**: Store the session cookie returned by signup or login endpoints and send it automatically.

The front-end client exposes bearer and session cookie options, allowing applications to choose the most appropriate strategy for browser or native clients.

Best practice:
- For browsers, prefer session cookies because they integrate with CSRF protections and avoid exposing tokens in memory to less trusted JavaScript contexts.
- For headless clients, set the bearer token explicitly when making authenticated requests.
- Never pass session cookies as bearer tokens.

**Section sources**
- [client.rs:120-132](file://rust/crates/front-core/src/client.rs#L120-L132)
- [client.rs:227-232](file://rust/crates/front-core/src/client.rs#L227-L232)
- [routes.rs:67-124](file://rust/crates/server/src/auth/routes.rs#L67-L124)