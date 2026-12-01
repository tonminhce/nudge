# Security Considerations

<cite>
**Referenced Files in This Document**
- [main.rs](file://rust/crates/server/src/main.rs)
- [config.rs](file://rust/crates/core/src/config.rs)
- [csrf.rs](file://rust/crates/server/src/auth/csrf.rs)
- [jwt_service.rs](file://rust/crates/server/src/auth/jwt_service.rs)
- [signing_keys.rs](file://rust/crates/server/src/auth/signing_keys.rs)
- [tokens.rs](file://rust/crates/server/src/auth/tokens.rs)
- [two_factor.rs](file://rust/crates/server/src/auth/two_factor.rs)
- [crypto.rs](file://rust/crates/server/src/auth/crypto.rs)
- [middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [session.rs](file://rust/crates/server/src/auth/session.rs)
- [policy.rs](file://rust/crates/server/src/secure_http/policy.rs)
- [rls.rs](file://rust/crates/server/src/query/runner/rls.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Security Components](#core-security-components)
4. [Architecture Overview](#architecture-overview)
5. [Threat Model](#threat-model)
6. [Cross-Site Request Forgery Protection](#cross-site-request-forgery-protection)
7. [JWT and Token Lifecycle](#jwt-and-token-lifecycle)
8. [Two-Factor Authentication](#two-factor-authentication)
9. [Secret Management and Encryption](#secret-management-and-encryption)
10. [Input Validation and Policy Enforcement](#input-validation-and-policy-enforcement)
11. [Row-Level Security for Multi-Tenancy](#row-level-security-for-multi-tenancy)
12. [Security Headers, CORS, and Outbound HTTP Controls](#security-headers-cors-and-outbound-http-controls)
13. [Configuration Surface for Security](#configuration-surface-for-security)
14. [Security Audit Checklist](#security-audit-checklist)
15. [Penetration Testing Guidance](#penetration-testing-guidance)
16. [Incident Response Procedures](#incident-response-procedures)
17. [Conclusion](#conclusion)

## Introduction
This document provides a security-focused analysis of Nudge’s authentication, authorization, token lifecycle, encryption, CSRF protections, two-factor authentication, outbound request controls, and row-level security behavior. It also includes operational threat models, audit guidance, penetration testing considerations, and incident response recommendations based solely on the repository’s Rust server implementation and core configuration.

Nudge is an application server exposing authenticated endpoints, session cookies, short-lived access tokens, long-lived refresh tokens, JWT-based API keys, two-step verification with time-based one-time passwords, recovery codes, encrypted secrets at rest, signed signing keys for JWT integrity, and policy-driven query visibility.

## Project Structure
The security-relevant functionality lives primarily under:

- `rust/crates/server/src/auth`: Authentication, sessions, CSRF, JWT, two-factor, SSO routing, middleware parsing, signing keys, and token issuance helpers.
- `rust/crates/server/src/secure_http`: Outbound HTTP guard policy.
- `rust/crates/server/src/query/runner/rls.rs`: Query-layer row access filter composition.
- `rust/crates/core/src/config.rs`: Environment-driven configuration used by all security subsystems.
- `rust/crates/server/src/main.rs`: Process entry point where background tasks like session cleanup are started.

```mermaid
graph TB
  Client["Client Browser or API Caller"]
  ServerMain["Server Main<br/>Process Entry"]
  Routes["Auth Routes"]
  CsrfMiddleware["CSRF Middleware"]
  AuthMiddleware["Authorization Middleware<br/>Bearer + Session"]
  JwtService["JWT Service"]
  SigningKeys["Signing Key Manager"]
  TwoFactor["Two-Factor Module"]
  SessionStore["Session Store"]
  Database["PostgreSQL"]
  RlsEngine["Row Access Filter Engine"]

  Client --> ServerMain
  ServerMain --> Routes
  Client --> CsrfMiddleware
  CsrfMiddleware --> AuthMiddleware
  Routes --> AuthMiddleware
  AuthMiddleware --> JwtService
  JwtService --> SigningKeys
  Routes --> TwoFactor
  AuthMiddleware --> SessionStore
  SessionStore --> Database
  JwtService --> Database
  TwoFactor --> Database
  Routes --> RlsEngine
  RlsEngine --> Database
```

**Diagram sources**
- [main.rs:8-99](file://rust/crates/server/src/main.rs#L8-L99)
- [routes.rs:14-42](file://rust/crates/server/src/auth/routes.rs#L14-L42)
- [csrf.rs:10-54](file://rust/crates/server/src/auth/csrf.rs#L10-L54)
- [middleware.rs:7-149](file://rust/crates/server/src/auth/middleware.rs#L7-L149)
- [jwt_service.rs:21-200](file://rust/crates/server/src/auth/jwt_service.rs#L21-L200)
- [signing_keys.rs:10-153](file://rust/crates/server/src/auth/signing_keys.rs#L10-L153)
- [two_factor.rs:15-200](file://rust/crates/server/src/auth/two_factor.rs#L15-L200)
- [session.rs:15-150](file://rust/crates/server/src/auth/session.rs#L15-L150)
- [rls.rs:25-105](file://rust/crates/server/src/query/runner/rls.rs#L25-L105)

**Section sources**
- [main.rs:8-99](file://rust/crates/server/src/main.rs#L8-L99)

## Core Security Components
The following components form Nudge’s security boundary:

| Component | Responsibility | Key Files |
|---|---|---|
| CSRF protection | Skips unsafe methods when no relevant cookie is present; allows safe bearer requests; validates origins for cookie flows. | [csrf.rs](file://rust/crates/server/src/auth/csrf.rs) |
| Authorization middleware | Accepts Bearer JWTs or session cookies; rejects unauthorized or incorrectly scoped tokens; maps token claims to `AuthContext`. | [middleware.rs](file://rust/crates/server/src/auth/middleware.rs) |
| JWT service | Signs ES256 tokens, verifies signatures using current and revoked-safe public keys, checks `exp`, exposes typed verification. | [jwt_service.rs](file://rust/crates/server/src/auth/jwt_service.rs) |
| Signing key manager | Loads current PKI key from PostgreSQL; rotates new keys; encrypts private keys with data-at-rest keys. | [signing_keys.rs](file://rust/crates/server/src/auth/signing_keys.rs) |
| Session store | Issues, resolves, caches, and revokes browser sessions; stores hashed tokens. | [session.rs](file://rust/crates/server/src/auth/session.rs) |
| Token issuance | Creates access, refresh, login, workspace-agnostic, API key, playground, file, and upload tokens. | [tokens.rs](file://rust/crates/server/src/auth/tokens.rs) |
| Two-factor module | Handles TOTP provisioning, verification, backup code issuance, rate limiting, method deletion, recovery flows. | [two_factor.rs](file://rust/crates/server/src/auth/two_factor.rs) |
| Encryption utilities | Password hashing with bcrypt, AES-GCM envelope encryption, HKDF-derived keys, key rotation support. | [crypto.rs](file://rust/crates/server/src/auth/crypto.rs) |
| Outbound HTTP policy | Restricts internal hosts and IP addresses for server-initiated HTTP calls. | [policy.rs](file://rust/crates/server/src/secure_http/policy.rs) |
| Row-level security | Composes SQL filters enforcing read/write record permissions per object operation. | [rls.rs](file://rust/crates/server/src/query/runner/rls.rs) |
| Configuration | Defines token lifetimes, cookie settings, encryption keys, session policies, and feature flags. | [config.rs](file://rust/crates/core/src/config.rs) |

**Section sources**
- [csrf.rs:1-99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [jwt_service.rs:1-200](file://rust/crates/server/src/auth/jwt_service.rs#L1-L200)
- [signing_keys.rs:1-153](file://rust/crates/server/src/auth/signing_keys.rs#L1-L153)
- [session.rs:1-200](file://rust/crates/server/src/auth/session.rs#L1-L200)
- [tokens.rs:1-200](file://rust/crates/server/src/auth/tokens.rs#L1-L200)
- [two_factor.rs:1-200](file://rust/crates/server/src/auth/two_factor.rs#L1-L200)
- [crypto.rs:1-200](file://rust/crates/server/src/auth/crypto.rs#L1-L200)
- [policy.rs:1-200](file://rust/crates/server/src/secure_http/policy.rs#L1-L200)
- [rls.rs:1-200](file://rust/crates/server/src/query/runner/rls.rs#L1-L200)
- [config.rs:1-200](file://rust/crates/core/src/config.rs#L1-L200)

## Architecture Overview
Nudge uses a layered authentication and authorization design:

1. HTTP requests enter through Axum routes.
2. CSRF middleware permits safe methods and bearer-tokened APIs while validating origins for cookie-authenticated requests.
3. Route handlers invoke business services that issue credentials and perform operations.
4. Protected resource endpoints use `AuthContext` extraction to require either a valid Bearer JWT or an active session cookie.
5. JWT signatures are verified against ES256 ECDSA keys managed by the signing key table.
6. Refresh tokens rotate via server-side storage of the token identity (`jti`).
7. Two-factor authentication is enforced for sensitive step-up flows and enrollment.
8. Query execution injects row access filters before database reads and writes.
9. Secret values at rest are wrapped in versioned AES-GCM envelopes carrying a short key identifier.

```mermaid
sequenceDiagram
  participant Browser as "Browser"
  participant AxiosAxum as "Axum Router"
  participant C as "CSRF Middleware"
  participant H as "Auth Route Handler"
  participant M as "Auth Middleware"
  participant J as "JWT Service"
  participant K as "Signing Key Manager"
  participant DB as "PostgreSQL"

  Browser->>AxiosAxum: "HTTP request"
  AxiosAxum->>C: "Check method, origin, bearer presence"
  C-->>AxiosAxum: "Allow or 403"
  AxiosAxum->>H: "Route handler"
  H->>M: "Extract token or session"
  alt "Bearer JWT"
    M->>J: "Verify token signature"
    J->>K: "Get public key by kid"
    K-->>J: "PEM public key"
    J-->>M: "Decoded claims"
  else "Session cookie"
    M->>DB: "Resolve session"
    DB-->>M: "Session payload"
  end
  M-->>H: "AuthContext"
```

**Diagram sources**
- [csrf.rs:15-54](file://rust/crates/server/src/auth/csrf.rs#L15-L54)
- [middleware.rs:84-149](file://rust/crates/server/src/auth/middleware.rs#L84-L149)
- [jwt_service.rs:124-199](file://rust/crates/server/src/auth/jwt_service.rs#L124-L199)
- [signing_keys.rs:78-118](file://rust/crates/server/src/auth/signing_keys.rs#L78-L118)

**Section sources**
- [csrf.rs:10-54](file://rust/crates/server/src/auth/csrf.rs#L10-L54)
- [middleware.rs:7-149](file://rust/crates/server/src/auth/middleware.rs#L7-L149)
- [jwt_service.rs:119-199](file://rust/crates/server/src/auth/jwt_service.rs#L119-L199)
- [signing_keys.rs:20-118](file://rust/crates/server/src/auth/signing_keys.rs#L20-L118)

## Threat Model
### Actors and Trust Boundaries
| Actor | Trust Level | Potential Threats |
|---|---|---|
| Unknown client | Untrusted | Credential stuffing, brute force, CSRF, replay, XSS abuse if tokens leak. |
| Authenticated browser user | Low-to-medium | Session hijacking, token theft, cross-origin attacks. |
| Automated API caller | Medium (scoped) | Overprivileged API keys, stolen short-lived tokens. |
| Workspace admin | High within workspace | Misconfigured permissions, recovery code misuse. |
| Database attacker | Medium (requires breach) | Data exfiltration, key rotation bypass if private keys exposed. |
| Network observer | External | Plaintext traffic exposure if TLS termination is missing outside Nudge. |

### Attack Vectors Addressed
- **Token forgery**: Mitigated by ES256 signing, `kid`-based key lookup, and public-key-only verification without mutable state.
- **Expired session access**: Mitigated by expiration fields, session revocation, hash-stored cookies, and cleanup loops.
- **Cross-site forgery**: Mitigated by method whitelisting, bearer bypass, and origin checks for cookie flows.
- **Weak secret management**: Mitigated by bcrypt password hashing, AEAD encryption envelopes, and server-managed signing keys.
- **Outbound SSRF**: Mitigated by optional allowlisted internal host and address enforcement.
- **Tenant isolation**: Partially addressed through row access filter composition; not a substitute for database-level RLS unless explicitly deployed with Postgres policies.

**Section sources**
- [jwt_service.rs:119-199](file://rust/crates/server/src/auth/jwt_service.rs#L119-L199)
- [session.rs:80-150](file://rust/crates/server/src/auth/session.rs#L80-L150)
- [csrf.rs:15-54](file://rust/crates/server/src/auth/csrf.rs#L15-L54)
- [crypto.rs:184-240](file://rust/crates/server/src/auth/crypto.rs#L184-L240)
- [policy.rs:40-120](file://rust/crates/server/src/secure_http/policy.rs#L40-L120)

## Cross-Site Request Forgery Protection
### Threat
A malicious page could attempt to mutate server state using a victim’s authenticated session cookie.

### Mechanism
The CSRF middleware implements a pragmatic origin check only for cookie-authenticated requests:

- Safe HTTP methods GET, HEAD, and OPTIONS are allowed.
- Requests carrying a non-empty `Authorization: Bearer <token>` header skip the origin check because they do not rely on cookies.
- If a request has a session cookie but its `Origin` is empty or disallowed, it is rejected with forbidden status.
- Otherwise, the request continues to the route handler.

### Browser Compatibility Notes
- Cookies are checked only when present, making bearer APIs cookie-independent.
- Origin checking relies on the presence of a proper `Origin` header. Browsers sending cross-origin requests generally set this; script-forged simple XHR requests cannot forge headers, so explicit server checks are valuable.
- The implementation does not implement a double-submit cookie nonce; instead it delegates strong CSRF validation to the client when possible by allowing unauthenticated Bearer flows.

```mermaid
flowchart TD
  Start(["Request Received"]) --> MethodCheck{"Is method GET, HEAD, or OPTIONS?"}
  MethodCheck -->|Yes| Allow["Allow request"]
  MethodCheck -->|No| BearerCheck{"Has non-empty Bearer token?"}
  BearerCheck -->|Yes| Allow
  BearerCheck -->|No| SessionCheck{"Has session cookie?"}
  SessionCheck -->|No| Allow
  SessionCheck -->|Yes| OriginValidate["Validate Origin against configured policy"]
  OriginValidate --> OriginAllowed{"Origin allowed?"}
  OriginAllowed -->|Yes| Allow
  OriginAllowed -->|No| Reject["Return 403 CSRF origin mismatch"]
```

**Diagram sources**
- [csrf.rs:15-54](file://rust/crates/server/src/auth/csrf.rs#L15-L54)

### Recommendations
- Treat bearer-token APIs as the preferred client integration path when CSRF-prone mutations are needed.
- Ensure the frontend always sends correct `Origin` for cookie-based mutations if clients cannot migrate to bearer patterns.
- Combine CSRF protection with strict CSP and secure cookie attributes as part of deployment, even though header configuration logic is not fully shown here.

**Section sources**
- [csrf.rs:10-54](file://rust/crates/server/src/auth/csrf.rs#L10-L54)

## JWT and Token Lifecycle
### Token Types and Purposes
| Token Type | Purpose | Typical Expiration Source | Notable Claims or Behavior |
|---|---|---|---|
| `ACCESS` | Identifies a user in a specific workspace. | `access_token_expires_in_secs` | Contains user ID, workspace ID, member context, auth provider. |
| `REFRESH` | Rotates access credentials after expiry. | `refresh_token_expires_in_secs` | Stored in database with server-side ID; may target access tokens. |
| `WORKSPACE_AGNOSTIC` | User identification without workspace scope. | `workspace_agnostic_token_expires_in_secs` | Contains user identity, not workspace-bound. |
| `LOGIN` | Step-up credential during sign-in. | `login_token_expires_in_secs` | Often short-lived and tied to sign-in flow. |
| `API_KEY` | Programmatic access scoped by workspace. | Per key policy, validated at middleware. | Requires server-side API key validation. |
| `PLAYGROUND`, `FILE`, `FILE_UPLOAD` | Scoped utility tokens. | Config or policy values. | Validated through type checks and scopes. |

### Signature Algorithm
- Algorithm: ES256 using P-256 ECDSA.
- Header includes `alg: ES256`, `typ: JWT`, and `kid`.
- Signature covers base64-encoded header and payload.
- Verification requires the corresponding PEM public key looked up by `kid`.

```mermaid
classDiagram
  class JwtService {
    +sign(claims, type, expiresInSeconds, jwtId) string
    +decode_payload(token) Value
    +verify(token) Value
    +verify_with_expiration(token, enforce) Value
    +verify_typed(token, expected) Value
  }

  class SigningKeyManager {
    +current_key() SigningKeyPair
    +public_key_for_kid(kid) string
  }

  class SigningKeyPair {
    +string id
    +string public_key_pem
    +string private_key_pem
  }

  class TokenType {
    <<enum>>
  }

  JwtService --> SigningKeyManager : "uses current and rotated keys"
  JwtService --> TokenType : "validates type field"
```

**Diagram sources**
- [jwt_service.rs:21-118](file://rust/crates/server/src/auth/jwt_service.rs#L21-L118)
- [signing_keys.rs:17-118](file://rust/crates/server/src/auth/signing_keys.rs#L17-L118)
- [tokens.rs:25-52](file://rust/crates/server/src/auth/tokens.rs#L25-L52)

### Verification Flow
1. Split token into header, payload, and signature parts.
2. Decode JSON header and extract algorithm and `kid`.
3. For ES256, resolve the public key by `kid`; reject if missing.
4. Verify signature over the raw encoding string.
5. Optionally enforce `exp` timestamp.
6. Return decoded claims.

```mermaid
sequenceDiagram
  participant Handler as "Protected Handler"
  participant MW as "Auth Middleware"
  participant JWT as "JwtService"
  participant Keys as "SigningKeyManager"
  participant DB as "Database"

  Handler->>MW: "Require AuthContext"
  MW->>JWT: "Verify Bearer token"
  JWT->>JWT: "Split header/payload/signature"
  JWT->>Keys: "public_key_for_kid"
  Keys->>DB: "Lookup public key"
  DB-->>Keys: "Public PEM or error"
  Keys-->>JWT: "Public PEM"
  JWT-->>MW: "Claims"
  MW-->>Handler: "Typed AuthContext"
```

**Diagram sources**
- [middleware.rs:84-149](file://rust/crates/server/src/auth/middleware.rs#L84-L149)
- [jwt_service.rs:119-170](file://rust/crates/server/src/auth/jwt_service.rs#L119-L170)
- [signing_keys.rs:95-118](file://rust/crates/server/src/auth/signing_keys.rs#L95-L118)

### Refresh Strategy
Refresh tokens are stored with a UUID stored as the token’s `jti` claim and are created through dedicated issuance helpers. This supports:

- Rotation on successful renewal.
- Reuse grace windows controlled by `refresh_token_reuse_grace_period_secs`.
- Targeted token refreshes indicated by `targetedTokenType`.

Recommendations for production include:

- Rotate access tokens on every refresh.
- Invalidate old refresh tokens promptly after rotation, except for the documented grace window.
- Monitor failed renewals for brute-force activity.

**Section sources**
- [jwt_service.rs:21-118](file://rust/crates/server/src/auth/jwt_service.rs#L21-L118)
- [jwt_service.rs:119-200](file://rust/crates/server/src/auth/jwt_service.rs#L119-L200)
- [tokens.rs:109-199](file://rust/crates/server/src/auth/tokens.rs#L109-L199)
- [config.rs:45-116](file://rust/crates/core/src/config.rs#L45-L116)

## Two-Factor Authentication
### Capabilities
- Time-based one-time passwords (TOTP).
- Backup recovery codes.
- Recovery flows for other users restricted by admin privileges.
- Rate limits around OTP attempts and recovery code redemption.
- Support for multiple two-factor methods with method identifiers.
- Step-up verification requiring re-authentication for sensitive actions.

### TOTP Parameters
- Step interval: 30 seconds.
- Window: one step ahead and behind.
- Digits: six.
- Secret length: derived from cryptographically random bytes encoded in Base32.
- Issuer prefix: identifies the application to authenticator apps.

### OTPVerification Flow
1. Generate or provision a TOTP secret.
2. Provide an `otpauth://totp/...` URL compatible with standard authenticator applications.
3. Verify a submitted code against the windowed step range.
4. On success, complete enrollment or exchange the login token for final credentials.
5. Apply rate limiting against repeated attempts and recovery usage.

```mermaid
stateDiagram-v2
  [*] --> Unenrolled
  Unenrolled --> Provisioning : "Generate TOTP secret"
  Provisioning --> Verifying : "User submits OTP"
  Verifying --> Enrolled : "OTP matches window"
  Verifying --> Provisioning : "OTP invalid"
  Enrolled --> Active : "Step-up verification"
  Active --> NeedsRecovery : "Loss of device"
  NeedsRecovery --> Active : "Redeem recovery code"
  Active --> Revoked : "Delete method"
  Revoked --> Unenrolled
```

**Diagram sources**
- [two_factor.rs:15-200](file://rust/crates/server/src/auth/two_factor.rs#L15-L200)

### Recovery Codes
- Backups are generated as groups of characters from a specified alphabet.
- A fixed number of codes are issued.
- Redemption is rate-limited differently from issuance.
- Recovery can be administrative for certain targets but protected against self-target abuse and conflicts.

### Multi-Device Considerations
Two-factor state is associated with accounts and workspaces. Clients should handle:

- Multiple active sessions.
- Step-up flows requiring re-verification regardless of existing sessions.
- Device-specific UX for showing QR codes or provisioning URLs.
- Clear indication when a method is reset or changed during recovery.

**Section sources**
- [two_factor.rs:15-200](file://rust/crates/server/src/auth/two_factor.rs#L15-L200)

## Secret Management and Encryption
### Password Hashing
- Passwords use bcrypt with a computed cost factor of 10.
- Input validation enforces UTF-16 character length between 8 and 50 and disallows newlines.

### Secrets at Rest
Nudge encrypts sensitive stored values using a versioned envelope:

- Prefix marker indicates scheme version.
- Encrypted value carries a nonce plus ciphertext using AES-GCM.
- The envelope includes a truncated key identifier to select among rotation candidates.
- Derivation uses HKDF with SHA-256.
- Decryption tries configured keys until one matches the key ID tag.
- Legacy compatibility paths exist for older secrets.

```mermaid
flowchart TD
  RawKey["Raw Key Material"] --> Derive["HKDF-Derived AES Key"]
  Derive --> Encrypt["AES-256-GCM Encrypt"]
  Encrypt --> AttachNonce["Attach Random Nonce"]
  AttachNonce --> BuildEnvelope["Build Versioned Envelope"]
  BuildEnvelope --> Store["Store Base64 Payload With Key Id"]
  Store --> Decrypt["Decrypt By Matching Key Id"]
```

**Diagram sources**
- [crypto.rs:9-95](file://rust/crates/server/src/auth/crypto.rs#L9-L95)
- [crypto.rs:97-181](file://rust/crates/server/src/auth/crypto.rs#L97-L181)

### Signing Keys
- Each JWT signing key pair is stored in PostgreSQL.
- Private keys are encrypted with the primary encryption key.
- A current flag marks the active signing key.
- Rotation updates existing records rather than deleting them immediately.
- Public keys remain available for verification until revoked.

```mermaid
flowchart TD
  ConfigKeys["Encryption Keys"] --> LoadOrCreate["Load Current or Generate New Key"]
  LoadOrCreate --> EncryptPrivate["Encrypt Private Key"]
  EncryptPrivate --> Persist["Persist Public and Encrypted Private Key"]
  Persist --> UseForSigning["Sign New Tokens"]
  Persist --> VerifyOld["Verify Existing Keys by kid"]
```

**Diagram sources**
- [signing_keys.rs:27-153](file://rust/crates/server/src/auth/signing_keys.rs#L27-L153)
- [crypto.rs:63-181](file://rust/crates/server/src/auth/crypto.rs#L63-L181)

### Key Rotation Procedure
1. Supply primary encryption key material through configuration.
2. On first run or missing current key, generate a fresh ECDSA key pair.
3. Encrypt the private key before storage.
4. Mark the new key current.
5. Continue issuing tokens with the current key.
6. Verify tokens against any unrevoked public key identified by `kid`.
7. Rotate encryption keys externally and update configuration; decrypt historical secrets using both current and fallback keys if needed.

**Section sources**
- [crypto.rs:9-240](file://rust/crates/server/src/auth/crypto.rs#L9-L240)
- [signing_keys.rs:20-153](file://rust/crates/server/src/auth/signing_keys.rs#L20-L153)

## Input Validation and Policy Enforcement
### Email and Account Creation
- Email normalization trims whitespace, lowercases, and rejects malformed addresses.
- Duplicate accounts are prevented during sign-up.
- Workspace subdomains and display names are normalized and uniqueness-checked.

### General Validation Patterns
- Structured request bodies are deserialized with explicit camelCase rename rules.
- Authentication inputs validate required fields such as workspace IDs, login tokens, and two-factor method identifiers.
- Error responses distinguish input errors from authentication failures.

### Outbound HTTP Policy
When the server initiates HTTP requests internally, it can apply an outbound guard:

- Hosts are normalized, including scheme stripping and IPv6 bracket handling.
- `OUTBOUND_HTTP_SAFE_MODE_ENABLED` enables enforcement.
- `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` lists allowed hosts; `*` disables enforcement.
- Address checks restrict resolved IPs when link-local mode applies.
- Blocked hostname heuristics help prevent common SSRF bypass targets.

```mermaid
flowchart TD
  InboundReq["Internal Outbound Request"] --> NormalizeHost["Normalize Host"]
  NormalizeHost --> SafeMode{"Safe mode enabled?"}
  SafeMode -->|No| AllowAll["Allow request"]
  SafeMode -->|Yes| IsAllowed{"Host allowed?"}
  IsAllowed -->|Yes| ResolveIP["Resolve IP"]
  IsAllowed -->|No| BlockHost["Block hostname"]
  ResolveIP --> CheckIP{"Blocked IP?"}
  CheckIP -->|Yes| BlockIp["Block address"]
  CheckIP -->|No| Send["Send request"]
```

**Diagram sources**
- [policy.rs:4-120](file://rust/crates/server/src/secure_http/policy.rs#L4-L120)

**Section sources**
- [service.rs:15-50](file://rust/crates/server/src/auth/service.rs#L15-L50)
- [service.rs:56-92](file://rust/crates/server/src/auth/service.rs#L56-L92)
- [policy.rs:8-120](file://rust/crates/server/src/secure_http/policy.rs#L8-L120)

## Row-Level Security for Multi-Tenancy
### Current Implementation
The query runner composes an access predicate before executing object queries. It uses metadata about objects, permissions, and relations to compile filters such as:

- Whether a role or policy denies all reads or writes.
- Access group scoping through an `_accessGroupIds` array field.
- Special handling for company-related overlays.
- Debug logging of the compiled predicate under the `rls` target.

```mermaid
flowchart TD
  Query["Object Query"] --> LookupSchema["Resolve Object Schema"]
  LookupSchema --> Permissions["Read Record Permissions"]
  Permissions --> Allowed{"Operation Allowed?"}
  Allowed -->|Yes| Continue["Query Without Predicate"]
  Allowed -->|No| Compile["Compile Row Access Filter"]
  Compile --> ApplyFilter["Apply WHERE Clause"]
  ApplyFilter --> Execute["Execute Query"]
```

**Diagram sources**
- [rls.rs:25-105](file://rust/crates/server/src/query/runner/rls.rs#L25-L105)

### Important Distinction
This code represents application-layer row filtering, not PostgreSQL Row-Level Security policies. While effective for Nudge’s query layer, it is not equivalent to database-enforced RLS unless Postgres policies are separately created by infrastructure scripts. Operators should understand that:

- Application filters protect normal API flows.
- Direct database access bypasses these filters.
- Administrative or leaked privileged connections may expose broader data.

**Section sources**
- [rls.rs:25-105](file://rust/crates/server/src/query/runner/rls.rs#L25-L105)

## Security Headers, CORS, and Outbound HTTP Controls
### CSRF and Origin Handling
As analyzed, CSRF validation is tied to method safety, bearer presence, and origin validation for cookie flows. This functions similarly to a focused CORS-compatible origin check for state-changing requests.

### Cookie Configuration
Session and impersonation cookies use prefixed names indicating host-scoped variants, with configurable `SameSite` behavior derived from environment settings. Sessions also carry creation origin information such as initial sign-in or renewal bridging.

### CORS Policy
Explicit global CORS headers are not defined in the examined files. Deployment should configure the reverse proxy or load balancer to enforce:

- Strict allowed origins matching the frontend URL.
- `SameSite=Lax` or `Strict` for cookie-based flows.
- No wildcard origins for authenticated endpoints.
- Proper `Access-Control-Allow-Credentials` alignment with CSRF rules.

### Secure Outbound Calls
Use the external HTTP guard in safe mode to prevent SSRF and cloud metadata access unless a host is explicitly whitelisted.

**Section sources**
- [csrf.rs:15-54](file://rust/crates/server/src/auth/csrf.rs#L15-L54)
- [session.rs:18-44](file://rust/crates/server/src/auth/session.rs#L18-L44)
- [policy.rs:8-120](file://rust/crates/server/src/secure_http/policy.rs#L8-L120)

## Configuration Surface for Security
The server loads security-sensitive configuration from the environment:

| Setting | Security Purpose | Recommendation |
|---|---|---|
| `NODE_ENV` | Environment gating | Keep development and production separated. |
| `PG_DATABASE_URL` | Database access | Use least-privilege credentials. |
| `REDIS_URL` | Session/cache access | Protect Redis and restrict network access. |
| `APP_SECRET` | Used by legacy JWT secret helper and configuration root | Never commit secrets. |
| `ENCRYPTION_KEY` / `FALLBACK_ENCRYPTION_KEY` | Data-at-rest decryption | Rotate externally; keep out of logs. |
| `ACCESS_TOKEN_EXPIRES_IN` | Short-lived access token lifetime | Keep low for interactive use. |
| `REFRESH_TOKEN_EXPIRES_IN` | Long-lived credential rotation window | Limit maximum session life and monitor reuse. |
| `AUTH_COOKIE_SAME_SITE` | CSRF mitigation at cookie level | Set `lax` or stricter depending on cross-site layout. |
| `AUTH_COOKIE_ALLOWED_ORIGINS` | Origin restriction | Configure same-origin or explicitly trusted frontends. |
| `SESSION_ABSOLUTE_LIFETIME` | Maximum session validity | Align with enterprise policy. |
| `SESSION_IDLE_TIMEOUT` | Inactive session termination | Consider short idle timeout for sensitive deployments. |
| `OUTBOUND_HTTP_SAFE_MODE_ENABLED` | SSRF prevention | Enable safe mode in production. |
| `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` | Internal host allowlist | Restrict to known dependencies. |

**Section sources**
- [config.rs:30-150](file://rust/crates/core/src/config.rs#L30-L150)
- [policy.rs:136-150](file://rust/crates/server/src/secure_http/policy.rs#L136-L150)

## Security Audit Checklist
Use this checklist when auditing Nudge in production.

### Authentication and Session
- [ ] JWT signing uses ES256 with unique `kid` entries.
- [ ] Expired tokens return unauthenticated errors.
- [ ] Access tokens contain the correct workspace and user bindings.
- [ ] Refresh tokens are server-side backed and rotated.
- [ ] Session cookies use secure naming and predictable SameSite settings.
- [ ] Session tokens are hashed before storage.
- [ ] Sessions expire and clean up inactive records.

### CSRF and Origins
- [ ] Unsafe mutation methods do not succeed without a bearer token or allowed origin.
- [ ] Empty Bearer schemes are rejected.
- [ ] Frontend sends correct `Origin` for cookie mutations.
- [ ] Reverse proxy enforces HTTPS and proper CORS headers.

### Two-Factor Authentication
- [ ] TOTP secrets are cryptographically random.
- [ ] Six-digit codes use 30-second steps with bounded window.
- [ ] Recovery codes are rate-limited and finite.
- [ ] Self-target recovery and admin privilege checks behave as intended.
- [ ] Deleting a TOTP method revokes related sessions where applicable.

### Encryption
- [ ] Passwords use bcrypt with sufficient cost.
- [ ] Secrets at rest use versioned AES-GCM envelopes.
- [ ] Signing key private keys are stored encrypted.
- [ ] Rotation produces new keys and retains public keys for verification.

### Outbound and Data Exposure
- [ ] Outbound HTTP guard is enabled and allowlists are minimal.
- [ ] Cloud metadata addresses are blocked.
- [ ] Logging excludes secrets, tokens, passwords, and full payloads.

### Multi-Tenancy
- [ ] All object queries pass through row access filter compilation.
- [ ] Direct database access is restricted.
- [ ] Production databases optionally enforce database-level RLS or schema isolation.

## Penetration Testing Guidance
### Authorized Testing Scope
Before testing, obtain explicit authorization and limit tests to pre-approved environments. Do not test production systems without separate permission.

### Recommended Tests
| Area | Test Scenario | Expected Result |
|---|---|---|
| CSRF | Submit a mutating request from a cross-origin page with a valid cookie but no allowed origin. | Request rejected without performing state changes. |
| CSRF | Repeat same request with a valid Bearer token. | Request succeeds only if authorized. |
| JWT | Forge token signature with HS256 or unknown alg. | Verification fails. |
| JWT | Submit expired token. | Authentication rejected. |
| JWT | Submit token with valid signature but wrong scope or missing workspace. | Context resolution fails. |
| Two-Factor | Repeated OTP submissions beyond rate limit. | Temporary rejection due to rate limiting. |
| Two-Factor | Redeem more recovery codes than allowed. | Temporarily denied. |
| Encryption | Attempt decryption with wrong or missing keys. | Decryption fails. |
| SSRF | Initiate outbound request to loopback, link-local, or cloud metadata. | Blocked under safe mode. |
| Multi-Tenancy | Read records owned by another workspace without permission. | Either rejected by access filters or limited to permitted subset. |

### Tools
- Browser developer tools for CSRF and origin inspection.
- Standard security scanners for OWASP Top 10 where appropriate.
- Custom scripts for token fuzzing, OTP rate-limit pressure tests, and outbound URL scanning against controlled proxies.
- Do not deploy destructive vulnerability scans against shared or production databases.

## Incident Response Procedures
### Credential Compromise
1. Immediately invalidate active sessions by revoking session records and forcing re-authentication.
2. Rotate API keys and revoke compromised ones.
3. If JWT signing keys may be compromised, begin key rotation and issue warnings to clients that old signatures may need renewal.
4. Audit recent high-risk operations logged with tracing and event subsystems.

### CSRF or XSS Breach
1. Identify affected endpoints and origins.
2. Force logout by invalidating sessions.
3. Regenerate secrets if cookies or application secrets are suspected to have been leaked.
4. Tighten CORS and CSP configuration in the reverse proxy.

### Encryption Key Compromise
1. Treat prior secrets as potentially exposed.
2. Rotate encryption keys.
3. Update `ENCRYPTION_KEY` and optionally `FALLBACK_ENCRYPTION_KEY`.
4. Decrypt and re-encrypt sensitive values using the new primary key where feasible.
5. Rotate signing keys if they were derived from or exposed alongside breached keys.

### Brute Force or Enumeration
1. Enable or increase rate limiting around `/auth/check-user`, `/auth/sign-up`, `/auth/login-token`, two-factor endpoints.
2. Block abusive source addresses at the firewall or CDN.
3. Investigate account lockout or CAPTCHA mechanisms beyond current implementation.

### SSRF or Unauthorized Outbound Call
1. Stop processing outbound queues or webhook dispatchers if abused.
2. Review allowed host list and tighten internal host restrictions.
3. Patch any misconfigured integrations relying on broad allowlists.

### Containment and Recovery Steps
- Preserve traces, logs, and database snapshots according to organizational policy.
- Isolate affected tenants by restricting access and rotating workspace-scoped secrets.
- Restore encrypted backups only after verifying encryption key integrity.
- Communicate impact to stakeholders and users when legally or operationally required.

**Section sources**
- [session.rs:105-180](file://rust/crates/server/src/auth/session.rs#L105-L180)
- [jwt_service.rs:165-199](file://rust/crates/server/src/auth/jwt_service.rs#L165-L199)
- [policy.rs:40-120](file://rust/crates/server/src/secure_http/policy.rs#L40-L120)
- [main.rs:40-60](file://rust/crates/server/src/main.rs#L40-L60)

## Conclusion
Nudge’s security model combines several complementary controls:

- ES256-signed JWTs with `kid`-based key rotation provide verifiable, short-lived access control.
- Refresh tokens and sessions add operational flexibility while introducing rotation and revocation requirements.
- CSRF protection relies on bearer-token preferences and origin checks for cookie flows.
- Two-factor authentication adds multi-step verification and recovery mechanisms.
- Data-at-rest encryption and password hashing protect stored secrets.
- Application-layer row filtering tightens multi-tenant data visibility within the query engine.
- Outbound HTTP policies reduce SSRF risk.

Operators should treat the application-layer row filter as part of a defense-in-depth strategy rather than a complete replacement for database RLS when working with direct database access. Strong environment configuration, monitoring, audits, and incident procedures are essential to keep Nudge secure in real-world deployments.