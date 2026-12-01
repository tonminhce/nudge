# API Keys & External Access

<cite>
**Referenced Files in This Document**   
- [api_keys.rs](file://rust/crates/server/src/auth/api_keys.rs)
- [routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [jwt_service.rs](file://rust/crates/server/src/auth/jwt_service.rs)
- [middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [signing_keys.rs](file://rust/crates/server/src/auth/signing_keys.rs)
- [tokens.rs](file://rust/crates/server/src/auth/tokens.rs)
- [payload.rs](file://rust/crates/server/src/events/payload.rs)
- [rate_limit.rs](file://rust/crates/server/src/webhook/rate_limit.rs)
- [ip_range.rs](file://rust/crates/server/src/secure_http/ip_range.rs)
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
This document describes Nudge’s external authentication and authorization surface for programmatic access. It focuses on two mechanisms:

- **API keys:** Scoped, workspace-bound secrets that authorize long-lived automation integrations.
- **Account tokens:** Token-based credentials issued during account-related flows such as password reset, email verification, invitations, and similar operational workflows.

The documentation explains how API keys are created, scoped by role and workspace, minted into signed JWTs, validated at request time, rotated, and revoked. It also covers token types, signing algorithms, workspace scoping, webhook rate limiting, IP range utilities used elsewhere in the secure HTTP subsystem, and integration guidance for external tools and automation.

For clarity, this document does not repeat code; instead it references precise file paths and line ranges where behaviors are implemented.

**Section sources**
- [routes.rs:17-30](file://rust/crates/server/src/auth/routes.rs#L17-L30)

## Project Structure
External access functionality lives primarily under the server’s `auth` module, with supporting logic in webhook rate limiting, secure IP parsing, event payloads, and token/JWT services.

```mermaid
graph TB
  AuthRoutes["Auth Routes<br/>(HTTP entry points)"] --> ApiKeys["API Key Lifecycle<br/>Creation, validation, minting"]
  AuthRoutes --> JwtService["JWT Service<br/>Signing & Verification"]
  JwtService --> SigningKeys["Signing Key Manager<br/>ES256 key rotation"]
  Middleware["Authentication Middleware<br/>Bearer + Session parsing"] --> JwtService
  Middleware --> ApiKeys
  WebhookRateLimit["Webhook Rate Limiting<br/>Token bucket throttling"] -->|"Shared Redis patterns"| Tokens["Account Token Flows<br/>Verification, invites, reset"]
  SecureIp["IP Range Utilities<br/>CIDR, private/link-local checks"] -->|"Used by other secure HTTP components"| App["Nudge Server"]
  Events["Event Payloads<br/>Structured event serialization"] --> App
```

**Diagram sources**
- [routes.rs:17-30](file://rust/crates/server/src/auth/routes.rs#L17-L30)
- [api_keys.rs:1-381](file://rust/crates/server/src/auth/api_keys.rs#L1-L381)
- [jwt_service.rs:1-389](file://rust/crates/server/src/auth/jwt_service.rs#L1-L389)
- [signing_keys.rs:1-153](file://rust/crates/server/src/auth/signing_keys.rs#L1-L153)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [rate_limit.rs:1-200](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L200)
- [tokens.rs:1-200](file://rust/crates/server/src/auth/tokens.rs#L1-L200)
- [ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)
- [payload.rs:1-214](file://rust/crates/server/src/events/payload.rs#L1-L214)

**Section sources**
- [routes.rs:17-30](file://rust/crates/server/src/auth/routes.rs#L17-L30)
- [api_keys.rs:1-381](file://rust/crates/server/src/auth/api_keys.rs#L1-L381)

## Core Components

### API Key Lifecycle
An API key represents a scoped credential tied to a workspace and a workspace role. The lifecycle consists of:

| Stage | Behavior | Source |
|---|---|---|
| Creation | Requires workspace-scoped authorization, a name, an expiration timestamp, and a valid role identifier. Validation ensures the role exists within the same workspace. A new UUID is assigned to the key, then persisted together with target binding to workspace roles. | [api_keys.rs:229-324](file://rust/crates/server/src/auth/api_keys.rs#L229-L324) |
| Scoping | Permissions come from the bound workspace role. No direct “permission object” is embedded in the key; instead the system grants the key access through its associated role targets. | [api_keys.rs:300-324](file://rust/crates/server/src/auth/api_keys.rs#L300-L324) |
| Token Minting | Active, non-expired API keys can mint a JWT containing workspace identity fields. | [api_keys.rs:171-196](file://rust/crates/server/src/auth/api_keys.rs#L171-L196) |
| Authorization Use | During request processing, the middleware verifies the JWT and then validates that the referenced API key is still present, not expired, and not revoked. | [middleware.rs:82-110](file://rust/crates/server/src/auth/middleware.rs#L82-L110), [api_keys.rs:112-168](file://rust/crates/server/src/auth/api_keys.rs#L112-L168) |
| Expiration | Checked both when minting tokens and when using a key. Expiration defaults to a very large maximum lifetime when not explicitly set in token requests. | [api_keys.rs:49-56](file://rust/crates/server/src/auth/api_keys.rs#L49-L56), [api_keys.rs:150-168](file://rust/crates/server/src/auth/api_keys.rs#L150-L168), [api_keys.rs:169-170](file://rust/crates/server/src/auth/api_keys.rs#L169-L170) |
| Revocation | Updates the revoke timestamp in storage. Subsequent requests fail authorization. | [api_keys.rs:326-351](file://rust/crates/server/src/auth/api_keys.rs#L326-L351) |
| Role Querying | Roles for a workspace can be returned for clients building UI or orchestration logic around key creation. | [api_keys.rs:353-371](file://rust/crates/server/src/auth/api_keys.rs#L353-L371) |

Important constraints:

- An API key’s active identity is a workspace ID, not necessarily a user ID.
- A revoked key cannot mint or use tokens.
- An expired key cannot mint or use tokens.
- A missing or invalid workspace blocks the request early.
- Input uses camelCase fields after deserialization.

**Section sources**
- [api_keys.rs:1-381](file://rust/crates/server/src/auth/api_keys.rs#L1-L381)
- [routes.rs:27-30](file://rust/crates/server/src/auth/routes.rs#L27-L30)

### Account Tokens and Service-to-Service Authentication
Account tokens support operational account flows rather than general API access:

| Purpose | Token characteristics | Primary source |
|---|---|---|
| Email verification | Time-limited token generated during verification flows; includes cooldown and sending limits. | [account_tokens.rs:1-80](file://rust/crates/server/src/auth/account_tokens.rs#L1-L80) |
| Password reset | Time-limited reset flow with separate thresholds and hashing of stored values. | [account_tokens.rs:1-65](file://rust/crates/server/src/auth/account_tokens.rs#L1-L65) |
| Invitations | Batch invitation validation, unique email normalization, and per-sender/workspace thresholds. | [account_tokens.rs:86-170](file://rust/crates/server/src/auth/account_tokens.rs#L86-L170) |
| Generic JWTs | System issues several JWT types including access, refresh, login, workspace-agnostic, API key, playground, file, and file upload. | [jwt_service.rs:26-63](file://rust/crates/server/src/auth/jwt_service.rs#L26-L63), [tokens.rs:10-23](file://rust/crates/server/src/auth/tokens.rs#L10-L23) |

The common pattern is:

1. Generate a random 32-byte token.
2. Hash the plain value with SHA-256 before storing it.
3. Enforce short TTLs and bounded retry rates.
4. Use Redis-style bucket counters for throttle state.

Account tokens are typically single-use or flow-specific, whereas API keys represent longer-lived automation identity.

**Section sources**
- [account_tokens.rs:1-80](file://rust/crates/server/src/auth/account_tokens.rs#L1-L80)
- [tokens.rs:10-45](file://rust/crates/server/src/auth/tokens.rs#L10-L45)

### Token Formats and Cryptographic Signing
Nudge signs tokens using JSON Web Token structure and supports both modern ES256 signing and legacy HMAC-SHA256 compatibility.

| Property | Detail |
|---|---|
| Format | Three base64url parts: header, payload, signature. |
| Algorithm header | `"alg": "ES256"` for current tokens. Legacy tokens may use HS256. |
| Key identifier | `"kid"` points to a managed signing key record. |
| Type field | Payload contains a `type` field selecting one of the token types. |
| Expiration | Standard `iat` and `exp` timestamps are added automatically. |
| Identifier claim | For some tokens, `jti` identifies the underlying resource (for example, a refresh token row or API key reference). |
| Signature algorithm | ECDSA P-256 (`p256::ecdsa`) with ES256 for new keys; HS256 for backward compatibility. |
| Key rotation | Current signing key is cached briefly and loaded from a database-backed key store. Revoked keys cannot be used for lookup. |

Key management responsibilities:

- Load the current, non-revoked signing key.
- Encrypt stored private keys with configured application encryption material.
- Create a fresh primary signing key if none is currently active.
- Mark existing keys inactive and insert a new primary key atomically in a transaction.
- Provide public PEM values by key ID for verifiers.

```mermaid
classDiagram
    class TokenType {
        +Access
        +Refresh
        +WorkspaceAgnostic
        +Login
        +ApiKey
        +Playground
        +File
        +FileUpload
        +as_str() string
        +parse(raw) TokenType
    }

    class JwtService {
        +sign(claims, token_type, expires_in_secs, jwt_id) string
        +verify(token) Value
        +verify_typed(token, expected) Value
        +decode_payload(token) Value
    }

    class SigningKeyManager {
        +current_key() SigningKeyPair
        +public_key_for_kid(kid) string
    }

    class SigningKeyPair {
        +id string
        +public_key_pem string
        +private_key_pem string
    }

    JwtService --> TokenType : "embeds"
    JwtService --> SigningKeyManager : "loads current key"
    SigningKeyManager --> SigningKeyPair : "produces"
```

**Diagram sources**
- [jwt_service.rs:26-135](file://rust/crates/server/src/auth/jwt_service.rs#L26-L135)
- [jwt_service.rs:200-389](file://rust/crates/server/src/auth/jwt_service.rs#L200-L389)
- [signing_keys.rs:15-60](file://rust/crates/server/src/auth/signing_keys.rs#L15-L60)
- [signing_keys.rs:62-153](file://rust/crates/server/src/auth/signing_keys.rs#L62-L153)

**Section sources**
- [jwt_service.rs:1-389](file://rust/crates/server/src/auth/jwt_service.rs#L1-L389)
- [signing_keys.rs:1-153](file://rust/crates/server/src/auth/signing_keys.rs#L1-L153)
- [tokens.rs:46-140](file://rust/crates/server/src/auth/tokens.rs#L46-L140)

## Architecture Overview
The request flow for a client invoking Nudge’s API over an API key is shown below.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Router as "Auth Routes"
    participant Middleware as "Auth Middleware"
    participant JwtSvc as "JWT Service"
    participant ApiKeys as "API Key Store"
    participant App as "Domain Handler"

    Client->>Router: Bearer JWT containing type API_KEY
    Router->>Middleware: Parse authorization header
    Middleware->>JwtSvc: Verify token
    JwtSvc-->>Middleware: Decoded claims
    Middleware->>ApiKeys: Validate workspace and key status
    ApiKeys-->>Middleware: Validated context
    Middleware-->>App: Resolved auth context
    App-->>Client: Authorized response
```

**Diagram sources**
- [routes.rs:27-30](file://rust/crates/server/src/auth/routes.rs#L27-L30)
- [middleware.rs:82-110](file://rust/crates/server/src/auth/middleware.rs#L82-L110)
- [jwt_service.rs:99-198](file://rust/crates/server/src/auth/jwt_service.rs#L99-L198)
- [api_keys.rs:112-196](file://rust/crates/server/src/auth/api_keys.rs#L112-L196)

## Detailed Component Analysis

### API Key Creation Workflow
A caller creates an API key through the `/auth/api-keys` endpoint while authenticated. The handler validates:

- Name is not empty.
- Expiration is a valid ISO date.
- Optional revocation timestamp is a valid ISO date.
- Role exists in the requested workspace.
- Insertion succeeds for both the API key table and its role target linkage.

```mermaid
flowchart TD
    Start(["Create API Key Request"]) --> ValidateName["Validate name not empty"]
    ValidateName --> ValidateDates["Parse expiresAt and optional revokedAt"]
    ValidateDates --> CheckRole["Lookup workspace role"]
    CheckRole --> RoleValid{"Role found?"}
    RoleValid -- "No" --> RoleError["Return invalid input error"]
    RoleValid -- "Yes" --> InsertKey["Insert API key record"]
    InsertKey --> LinkRole["Bind role target for API key"]
    LinkRole --> VerifyTarget["Count linked targets equals one"]
    VerifyTarget --> TargetOk{"Target linked correctly?"}
    TargetOk -- "No" --> TargetError["Return internal error"]
    TargetOk -- "Yes" --> Commit["Commit transaction"]
    Commit --> ReturnId["Return created key identity"]
```

**Diagram sources**
- [api_keys.rs:229-324](file://rust/crates/server/src/auth/api_keys.rs#L229-L324)

Operational notes:

- If the role target insertion fails, the handler returns an internal error rather than leaving the key orphaned without role access.
- The creation response returns identifier, name, and expiration, but not a secret value; the API key itself is the durable identifier used later for token minting.

**Section sources**
- [api_keys.rs:229-324](file://rust/crates/server/src/auth/api_keys.rs#L229-L324)

### API Key Authorization Validation
Before domain handlers run, the middleware parses the authorization header and distinguishes between session tokens and bearer JWTs. For API key tokens:

1. Decode the payload.
2. Resolve token type.
3. Extract workspace identity and optional key reference.
4. Re-check the API key’s active state by looking up the record again.

```mermaid
flowchart TD
    Entry(["Request with Authorization header"]) --> ParseHeader["Extract Bearer token or session"]
    ParseHeader --> IsSession{"Is session token prefix?"}
    IsSession -- "Yes" --> RejectSession["Reject bearer-session mix"]
    IsSession -- "No" --> JwtVerify["Verify and decode JWT"]
    JwtVerify --> TokenTypeCheck{"Type is API_KEY?"}
    TokenTypeCheck -- "No" --> UsualContext["Resolve usual user context"]
    TokenTypeCheck -- "Yes" --> FindKey["Fetch API key by ID and workspace"]
    FindKey --> Found{"Key found?"}
    Found -- "No" --> Forbidden["Forbidden"]
    Found -- "Yes" --> CheckRevoked{"Revoked?"}
    CheckRevoked -- "Yes" --> Forbidden
    CheckRevoked -- "No" --> CheckExpired{"Expired?"}
    CheckExpired -- "Yes" --> Forbidden
    CheckExpired -- "No" --> Allow["Allow request"]
```

**Diagram sources**
- [middleware.rs:82-110](file://rust/crates/server/src/auth/middleware.rs#L82-L110)
- [api_keys.rs:112-168](file://rust/crates/server/src/auth/api_keys.rs#L112-L168)

**Section sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [api_keys.rs:112-168](file://rust/crates/server/src/auth/api_keys.rs#L112-L168)

### API Key Token Minting
A workspace member holding a valid API key can request a further JWT that carries workspace scope. Minting enforces:

- The referenced API key must exist in the same workspace.
- The key must not be revoked.
- The key must not be expired.
- The token’s lifetime is calculated from either an explicit expiration or a very large default.
- Claims include workspace identifiers and optionally reference the originating API key identifier.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Routes as "API Keys Routes"
    participant ApiKeys as "API Key Service"
    participant Jwt as "JWT Service"
    participant Sign as "Signing Key Manager"

    Client->>Routes: POST /auth/api-keys/token
    Routes->>ApiKeys: generate_api_key_token(workspaceId, apiKeyId, expiresAt)
    ApiKeys->>ApiKeys: validate_api_key_for_minting()
    ApiKeys->>Sign: current_key()
    Sign-->>ApiKeys: SigningKeyPair
    ApiKeys->>Jwt: sign(workspace claims, API_KEY type, lifetime, jti)
    Jwt-->>ApiKeys: Signed JWT
    ApiKeys-->>Routes: JWT
    Routes-->>Client: Token response
```

**Diagram sources**
- [api_keys.rs:169-196](file://rust/crates/server/src/auth/api_keys.rs#L169-L196)
- [jwt_service.rs:48-135](file://rust/crates/server/src/auth/jwt_service.rs#L48-L135)
- [signing_keys.rs:31-49](file://rust/crates/server/src/auth/signing_keys.rs#L31-L49)

**Section sources**
- [api_keys.rs:169-196](file://rust/crates/server/src/auth/api_keys.rs#L169-L196)
- [jwt_service.rs:48-135](file://rust/crates/server/src/auth/jwt_service.rs#L48-L135)

### API Key Rotation Procedures
There are two distinct concepts of rotation:

1. **Signing key rotation:** Managed by the signing key manager. It rotates cryptographic keys used to sign all tokens.
2. **API key rotation:** Per-workspace credentials used by integrations. The API provides revocation and creation endpoints, so a client should generate a replacement key and rotate traffic off the old one.

#### Signing Key Rotation
- The current signing key pair is cached for a short window.
- A public key lookup rejects revoked keys.
- If no active key exists, the system generates a new P-256 key pair, encrypts the private PEM with configured app encryption material, marks previous active keys inactive, and inserts the new key.

#### API Key Rotation
- Callers create a new API key bound to the intended role.
- They update their automation to use the new key identifier.
- They revoke the older key via the revoke endpoint.
- Any still-active tokens minted with the old key will continue working until expiration unless manually invalidated at the infrastructure level; however, any new tokens minted afterward cannot be created once revoked.

```mermaid
flowchart TD
    Begin(["Rotation Trigger"]) --> NewApiKey["Create new API key with role and expiry"]
    NewApiKey --> UpdateClients["Update automation to use new key identifier"]
    UpdateClients --> ValidateNew["Validate new token issuance"]
    ValidateNew --> RotateSigningKey["Rotate signing key?"]
    RotateSigningKey -- "Yes" --> LoadCurrent["Load current signing key"]
    LoadCurrent --> GenerateNewKey["Generate P-256 key pair"]
    GenerateNewKey --> InactivateOld["Inactivate existing current key"]
    InactivateOld --> InsertNew["Insert encrypted new signing key"]
    RotateSigningKey -- "No" --> RevokeOld["Revoke old API key"]
    InsertNew --> Done["Rotation complete"]
    RevokeOld --> Done
```

**Diagram sources**
- [api_keys.rs:229-324](file://rust/crates/server/src/auth/api_keys.rs#L229-L324)
- [api_keys.rs:326-351](file://rust/crates/server/src/auth/api_keys.rs#L326-L351)
- [signing_keys.rs:62-153](file://rust/crates/server/src/auth/signing_keys.rs#L62-L153)

**Section sources**
- [signing_keys.rs:1-153](file://rust/crates/server/src/auth/signing_keys.rs#L1-L153)
- [api_keys.rs:229-351](file://rust/crates/server/src/auth/api_keys.rs#L229-L351)

### Permission Scoping
API keys do not carry custom permissions. Instead, they receive the effective permissions of the workspace role to which they are bound.

- Role selection happens at creation time.
- Permissions are enforced by the broader permission layer when domain queries execute.
- The ACL loader maps role flags and target bindings to allow/deny decisions for feature flags and tool access.

Recommended scoping model:

| Integration type | Recommended role capability | Reason |
|---|---|---|
| Read-only monitoring | Least-privileged read-only role | Limits damage from leaked keys |
| Data integration | Role with minimal model mutations needed | Follows least privilege |
| Full administrator automation | Administrative role with strict key rotation controls | High impact requires strong control |

**Section sources**
- [api_keys.rs:229-324](file://rust/crates/server/src/auth/api_keys.rs#L229-L324)
- [acl.rs:55-110](file://rust/crates/server/src/events/acl.rs#L55-L110)

### Rate Limiting Policies
There are two relevant rate-limiting areas:

- **Webhook throughput:** Uses a token-bucket policy executed via a Redis Lua script. Defaults expose per-workspace limits and configurable partial vs full admission semantics.
- **Account operations:** Includes send-cooldown timers and per-email/per-workspace/per-sender limits for password reset and invitation emails.

These are not per-API-key request throttling for ordinary API routes, but they constrain outbound webhook delivery and account-triggered email volumes.

| Mechanism | Scope | Default or configuration | File location |
|---|---|---|---|
| Webhook speed bucket | Workspace-level outbound call rate | Window, burst, refill driven by constants and key builders | [rate_limit.rs:1-120](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L120) |
| Password reset email limits | By email and workspace windows | Separate thresholds for resets, resends, and invitations | [account_tokens.rs:20-60](file://rust/crates/server/src/auth/account_tokens.rs#L20-L60) |
| Generic token buckets | Shared Redis usage pattern | Used throughout authenticated and service flows | [rate_limit.rs:120-200](file://rust/crates/server/src/webhook/rate_limit.rs#L120-L200) |

```mermaid
flowchart TD
    HookCall["Webhook Event Outbound"] --> BuildKey["Build per-workspace throttle key"]
    BuildKey --> Consume["Try consume token buckets"]
    Consume --> Allowed{"Admitted?"}
    Allowed -- "Yes" --> Dispatch["Send webhook"]
    Allowed -- "No" --> Reject["Drop or defer webhook"]
```

**Diagram sources**
- [rate_limit.rs:100-200](file://rust/crates/server/src/webhook/rate_limit.rs#L100-L200)

**Section sources**
- [rate_limit.rs:1-200](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L200)
- [account_tokens.rs:20-60](file://rust/crates/server/src/auth/account_tokens.rs#L20-L60)

### IP Restriction Capabilities
The repository exposes reusable IP address utilities covering:

- IPv4 and IPv6 CIDR matching.
- Private address detection.
- Link-local address detection.
- Normalization of unusual octet representations.

These utilities can be used across secure HTTP layers. However, per-API-key IP restrictions are not directly visible as dedicated API key attributes in the files analyzed here; administrators may choose to apply IP policies at reverse proxy, load balancer, or gateway boundaries based on the known integration identity represented by the API key.

Common capabilities available from the IP utility layer:

| Capability | Description |
|---|---|
| `is_private_addr` | Detect RFC-defined private IPv4/IPv6 ranges. |
| `is_link_local_addr` | Detect link-local ranges. |
| CIDR evaluation | Efficient bit mask matching for V4/V6 networks. |
| Address normalization | Support hexadecimal, octal, and decimal segment forms. |

**Section sources**
- [ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)

### Audit Logging and Usage Tracking
The analyzed audit-related code shows structured event serialization, notably:

- Queue job events.
- Metadata events.
- Record events carrying actor context fields such as user IDs and workspace membership identifiers.

For API key usage specifically, the request pipeline passes the resolved `AuthContext`, which can contain the API key identifier. Consumers integrating logging or audit sinks should:

- Correlate outgoing webhook deliveries with identity and workspace.
- Persist incoming event streams where applicable.
- Capture authentication context where required by organizational audit policy.

Note: No dedicated “audit log of every API key usage” row is inserted by the specific files examined here. Audit collection should be performed at the logging infrastructure boundary or within custom audit event producers.

**Section sources**
- [payload.rs:100-214](file://rust/crates/server/src/events/payload.rs#L100-L214)

## Dependency Analysis

```mermaid
graph LR
  ApiKeys["API Key Module"] --> Db["Core Database Queries"]
  ApiKeys --> JwtService["JWT Service"]
  Routes["Auth Routes"] --> ApiKeys
  Routes --> Tokens["Generic Token Issuance"]
  Middleware["Auth Middleware"] --> JwtService
  Middleware --> ApiKeys
  JwtService --> SigningKeys["Signing Key Manager"]
  SigningKeys --> Crypto["Versioned Encryption / Keys"]
  Webhook["Webhook Dispatch"] --> RateLimit["Token Bucket Throttling"]
  SecureHttp["Secure HTTP Helpers"] --> IpRange["IP Range Utilities"]
  Events["Event Serialization"] --> Gate["Event Gate / Broadcast Types"]
```

**Diagram sources**
- [api_keys.rs:112-196](file://rust/crates/server/src/auth/api_keys.rs#L112-L196)
- [routes.rs:27-30](file://rust/crates/server/src/auth/routes.rs#L27-L30)
- [tokens.rs:46-140](file://rust/crates/server/src/auth/tokens.rs#L46-L140)
- [middleware.rs:82-110](file://rust/crates/server/src/auth/middleware.rs#L82-L110)
- [jwt_service.rs:48-198](file://rust/crates/server/src/auth/jwt_service.rs#L48-L198)
- [signing_keys.rs:31-153](file://rust/crates/server/src/auth/signing_keys.rs#L31-L153)
- [rate_limit.rs:1-120](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L120)
- [ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)
- [payload.rs:100-214](file://rust/crates/server/src/events/payload.rs#L100-L214)

**Section sources**
- [api_keys.rs:1-381](file://rust/crates/server/src/auth/api_keys.rs#L1-L381)
- [jwt_service.rs:1-389](file://rust/crates/server/src/auth/jwt_service.rs#L1-L389)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [rate_limit.rs:1-200](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L200)
- [signing_keys.rs:1-153](file://rust/crates/server/src/auth/signing_keys.rs#L1-L153)
- [tokens.rs:1-200](file://rust/crates/server/src/auth/tokens.rs#L1-L200)
- [ip_range.rs:1-200](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L200)
- [payload.rs:1-214](file://rust/crates/server/src/events/payload.rs#L1-L214)

## Performance Considerations
- **JWT verification cost:** Verifying ES256 requires loading the public key for the given key identifier and running P-256 verification. The signing key cache reduces repeated database reads for the same period.
- **Database round-trips:** API key authorization performs additional lookups to confirm workspace existence and key status; these costs are low relative to sensitive operation workloads but matter under high concurrency.
- **Webhook rate limiting:** Token-bucket computation runs inside Redis to avoid shared-memory contention across processes, reducing lock overhead.
- **Key rotation:** Creating a signing key begins a transaction and updates previous keys atomically; this should be scheduled carefully to avoid startup spikes during deployment.

Practical recommendations:

- Cache verified token payloads only within request scope; JWT payloads already provide necessary identity information.
- Prefer connection pooling for database queries; the implementation already uses SQLx pools.
- Use short-lived API key tokens for long-running automated jobs by refreshing them periodically if a shorter minted token lifetime is desired.
- Monitor Redis latency because both webhook throttling and some account-token flows depend on it.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Common API Key Errors

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Forbidden during key validation | Missing workspace, missing key, revoked key, or expired key | Check the key identifier, workspace association, revocation timestamp, and expiration. |
| Unsupported token type | Invalid or mismatched `type` claim | Ensure the client used an API key token and not a different JWT type. |
| Session token rejected in Bearer header | Mixed authorization mechanism | Use cookie sessions for browsers or Bearer tokens for APIs. |
| Internal error during role target linking | Transaction inconsistency after inserting the key | Retry key creation after confirming database integrity. |

**Section sources**
- [api_keys.rs:112-168](file://rust/crates/server/src/auth/api_keys.rs#L112-L168)
- [api_keys.rs:326-351](file://rust/crates/server/src/auth/api_keys.rs#L326-L351)
- [middleware.rs:82-150](file://rust/crates/server/src/auth/middleware.rs#L82-L150)

### Token Verification Failures

| Symptom | Cause | Reference |
|---|---|---|
| Token invalid | Malformed three-part structure, invalid base64, unsupported algorithm, missing or revoked `kid`, signature mismatch | [jwt_service.rs:99-198](file://rust/crates/server/src/auth/jwt_service.rs#L99-L198), [jwt_service.rs:200-389](file://rust/crates/server/src/auth/jwt_service.rs#L200-L389) |
| Token has expired | `exp` timestamp is in the past | [jwt_service.rs:136-198](file://rust/crates/server/src/auth/jwt_service.rs#L136-L198) |
| Legacy HS256 token verification changed behavior | Legacy secret derivation depends on body identity and token type | [jwt_service.rs:229-290](file://rust/crates/server/src/auth/jwt_service.rs#L229-L290) |

**Section sources**
- [jwt_service.rs:99-389](file://rust/crates/server/src/auth/jwt_service.rs#L99-L389)

### Compromised Key Response Procedure
When an API key may have been exposed:

1. **Identify scope:** Determine the workspace, role, and time window of suspected misuse.
2. **Stop new minting:** If feasible, stop affected clients from minting additional tokens immediately.
3. **Revoke:** Call the API key revocation endpoint to prevent future use of the key.
4. **Assess existing tokens:** Existing tokens minted before revocation remain valid until their own expiration; plan mitigation accordingly.
5. **Rotate signing key if necessary:** If there is suspicion about tampering or key-store compromise, trigger signing key rotation.
6. **Audit logs:** Collect related event streams, webhook delivery records, and request logs to reconstruct incident impact.
7. **Rotate integration credentials:** Migrate automation clients to newly minted API keys.
8. **Review rate limits and network controls:** Evaluate whether rate limiting, IP restriction, or API gateway controls need tightening.

**Section sources**
- [api_keys.rs:326-351](file://rust/crates/server/src/auth/api_keys.rs#L326-L351)
- [signing_keys.rs:62-153](file://rust/crates/server/src/auth/signing_keys.rs#L62-L153)
- [payload.rs:100-214](file://rust/crates/server/src/events/payload.rs#L100-L214)

## Conclusion
Nudge’s external authentication separates long-lived automation identity from interactive user sessions. API keys are workspace-scoped, role-scoped, and validated against persistent store state, with their authorization power derived from bound roles rather than embedded permissions. Token signing uses modern ES256 with key rotation and supports legacy HS256 for compatibility. Account tokens cover operational flows like verification, password reset, and invitations with hashed storage, strict TTLs, and Redis-backed throttling.

For robust deployments:

- Treat API keys as secrets.
- Bind each integration to the smallest necessary workspace role.
- Rotate keys regularly and revoke compromised ones quickly.
- Keep signing keys current and protected.
- Apply network-level IP restrictions and upstream request filtering to complement server-side checks.
- Implement organized audit capture around event emissions and request handling.
- Use webhook rate limiting and consider extending rate-limit strategies for inbound API traffic at the platform boundary.

[No sources needed since this section summarizes without analyzing specific files]

## Appendices

### API Key Endpoints Summary
| Endpoint | Method | Purpose | Notes |
|---|---|---|---|
| `/auth/api-keys` | POST | Create an API key | Requires workspace-scoped authority and a valid role. |
| `/auth/api-keys/token` | POST | Mint an API key–based JWT | Only works if the underlying key is active and not expired. |
| `/auth/api-keys/revoke` | POST | Revoke an API key | Sets the revocation timestamp and prevents future use. |
| `/auth/roles` | GET | List workspace roles | Useful for callers choosing a restrictive role during key creation. |

**Section sources**
- [routes.rs:27-30](file://rust/crates/server/src/auth/routes.rs#L27-L30)
- [routes.rs:110-130](file://rust/crates/server/src/auth/routes.rs#L110-L130)

### Practical Implementation Guidance
While concrete request bodies are omitted here, implementers should follow these steps:

- **Generating API keys programmatically:**
  - Authenticate with a token that has sufficient workspace privileges.
  - Send a creation request to the API keys endpoint.
  - Save the returned key identifier securely; it becomes your primary secret identifier.
  - Select a minimally privileged role.
  - Set a clear expiration for both the API key itself and any minted tokens.

- **Validating incoming requests:**
  - Accept only Bearer tokens for API access.
  - Reject session tokens in the Bearer header.
  - Verify the JWT through the provided signing path.
  - Inspect the decoded claims to determine workspace and token type.

- **Implementing automated key rotation:**
  - Provision a replacement API key through the creation route.
  - Deploy updated clients with the new key identifier.
  - Confirm successful token issuance with the new key.
  - Revoke the old key.
  - Retain observability to detect failed requests during rollout.

- **Security best practices:**
  - Never hardcode API keys in front-end code or public repositories.
  - Use a secrets manager or vault.
  - Restrict outbound network access for automation systems to required domains.
  - Rotate signing keys according to organizational policy or after incidents.
  - Use HTTPS everywhere.
  - Enable alerting on forbidden and unauthorized responses that indicate misuse or misconfiguration.

- **Integration patterns for external tools:**
  - Short-lived worker scripts: authenticate once per workflow run using a minted token, then discard.
  - Long-lived services: retain the API key identifier and refresh tokens as needed, applying rotation procedures.
  - CI/CD pipelines: inject secrets at runtime and bind integration keys to narrow roles.
  - Webhook consumers: treat webhook signatures and timestamp headers seriously and use HMAC-SHA256 as documented by the webhook signature module.

**Section sources**
- [routes.rs:27-30](file://rust/crates/server/src/auth/routes.rs#L27-L30)
- [middleware.rs:82-150](file://rust/crates/server/src/auth/middleware.rs#L82-L150)
- [api_keys.rs:169-324](file://rust/crates/server/src/auth/api_keys.rs#L169-L324)
- [webhook_signature_path.md:N/A](file://rust/crates/server/src/webhook/signature.rs#L1-L68)