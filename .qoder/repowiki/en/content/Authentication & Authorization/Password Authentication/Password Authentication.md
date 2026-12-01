# Password Authentication

<cite>
**Referenced Files in This Document**
- [mod.rs](file://rust/crates/server/src/auth/mod.rs)
- [routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [service.rs](file://rust/crates/server/src/auth/service.rs)
- [crypto.rs](file://rust/crates/server/src/auth/crypto.rs)
- [tokens.rs](file://rust/crates/server/src/auth/tokens.rs)
- [jwt_service.rs](file://rust/crates/server/src/auth/jwt_service.rs)
- [session.rs](file://rust/crates/server/src/auth/session.rs)
- [account_tokens.rs](file://rust/crates/server/src/auth/account_tokens.rs)
- [two_factor.rs](file://rust/crates/server/src/auth/two_factor.rs)
- [templates.rs](file://rust/crates/server/src/email/templates.rs)
- [docker-compose.yml](file://rust/infra/docker-compose.yml)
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
This document explains Nudge’s password-based authentication system from client request through session establishment, credential verification, account validation, and password reset workflows. It covers:

- End-to-end login flows using credentials or login tokens.
- Secure password storage with bcrypt.
- JWT issuance for access, refresh, and login tokens.
- Cookie-based sessions with Redis-backed caching and token hashing.
- Email verification integration.
- Password reset token generation, email delivery, validation, and secure update.
- Security considerations including timing-safe verification, CSRF/origin checks, rate limiting, and brute-force protection.
- Two-factor authentication as an optional enforcement layer on top of password login.

## Project Structure
Password authentication is implemented under the server’s auth module, which exposes route handlers, a business service layer, credential crypto utilities, token helpers, session management, and supporting flows such as account tokens and two-factor authentication.

```mermaid
graph TB
  subgraph "Server Auth Module"
    Routes["Route Handlers<br/>/auth/*"]
    Service["Authentication Service<br/>credential validation<br/>token issuance logic"]
    Crypto["Crypto Utilities<br/>bcrypt<br/>password policy"]
    Tokens["Token Helpers<br/>login/access/refresh tokens"]
    JwtService["JWT Service<br/>ES256 signing & verification"]
    Session["Session Manager<br/>cookies, Redis cache, DB rows"]
    AccountTokens["Account Token Flows<br/>email verify, password reset, invitations"]
    TwoFactor["Two-Factor Flow<br/>TOTP and recovery"]
    Templates["Email Templates"]
  end

  Routes --> Service
  Service --> Crypto
  Service --> Tokens
  Service --> JwtService
  Routes --> Session
  RouteSess["Login/token flow"] --> Session
  Session -->|Reads/Caches| Db["Postgres<br/>users, sessions, app tokens"]
  Session -->|Cache store| Redis["Redis"]
  AccountTokens --> Service
  AccountTokens --> Templates
```

**Diagram sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [routes.rs:26-67](file://rust/crates/server/src/auth/routes.rs#L26-L67)
- [service.rs:1-45](file://rust/crates/server/src/auth/service.rs#L1-L45)
- [crypto.rs:160-214](file://rust/crates/server/src/auth/crypto.rs#L160-L214)
- [tokens.rs:1-120](file://rust/crates/server/src/auth/tokens.rs#L1-L120)
- [jwt_service.rs:45-167](file://rust/crates/server/src/auth/jwt_service.rs#L45-L167)
- [session.rs:1-80](file://rust/crates/server/src/auth/session.rs#L1-L80)
- [account_tokens.rs:83-157](file://rust/crates/server/src/auth/account_tokens.rs#L83-L157)
- [two_factor.rs:1-100](file://rust/crates/server/src/auth/two_factor.rs#L1-L100)
- [templates.rs:5-40](file://rust/crates/server/src/email/templates.rs#L5-L40)

**Section sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)

## Core Components
- **Routes**: REST endpoints for sign-in, sign-up, login token exchange, token renewal, sign-out, me, roles, API keys, and merged two-factor and account-token routes.
- **Service**: Normalizes input, validates workspace configuration, verifies credentials, enforces email verification status, checks two-factor requirements, issues login tokens, and produces short-lived token pairs for final session bridge.
- **Crypto**: Password policy (UTF-16 code point length), bcrypt hashing and verification.
- **Tokens**: Issues workspace-scoped access tokens, workspace-agnostic tokens, one-time login tokens, and refresh tokens backed by application token records.
- **JWT Service**: ES256-signed JSON Web Tokens with `type`, `iat`, `exp`, optional `jti`, key ID rotation, and expiration enforcement.
- **Session**: Hashes session tokens, stores cookies with security attributes, reads hashed tokens from the database, caches active session metadata in Redis, rotates idle timestamps, and handles revocation checks.
- **Account Tokens**: Email verification link creation/validation, password reset token lifecycle, rate-limited email sending via Redis buckets, and token expiration handling.
- **Two-Factor**: Optional TOTP enrollment, step-up verification, and session blocking when 2FA is enforced but not provisioned.

**Section sources**
- [routes.rs:26-200](file://rust/crates/server/src/auth/routes.rs#L26-L200)
- [service.rs:1-120](file://rust/crates/server/src/auth/service.rs#L1-L120)
- [crypto.rs:160-214](file://rust/crates/server/src/auth/crypto.rs#L160-L214)
- [tokens.rs:1-120](file://rust/crates/server/src/auth/tokens.rs#L1-L120)
- [jwt_service.rs:45-200](file://rust/crates/server/src/auth/jwt_service.rs#L45-L200)
- [session.rs:1-160](file://rust/crates/server/src/auth/session.rs#L1-L160)
- [account_tokens.rs:83-220](file://rust/crates/server/src/auth/account_tokens.rs#L83-L220)
- [two_factor.rs:1-100](file://rust/crates/server/src/auth/two_factor.rs#L1-L100)

## Architecture Overview
The password login process uses a two-stage authentication model:

1. The client submits credentials to `/auth/login-token`. If valid, the server returns a short-lived, single-use login token.
2. The client exchanges the login token at `/auth/tokens` to receive access and refresh tokens, plus a cookie-authenticated session.
3. On sign-up, the server creates a user and workspace, hashes the password, optionally sends an email verification email, and immediately sets cookies after issuing tokens.
4. Session cookies are validated with hashed tokens stored in Postgres and fast-path checked via a Redis cache.
5. Refresh tokens can be rotated to rotate long-lived access without forcing re-login.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Router as "Auth Routes"
  participant Service as "Auth Service"
  participant Crypto as "Bcrypt"
  participant Jwt as "JWT Service"
  participant Tokens as "Token Helpers"
  participant Session as "Session Manager"
  participant DB as "Postgres"
  participant Redis as "Redis"

  Client->>Router: POST /auth/login-token {email, password, workspaceId}
  Router->>Service: get_login_token_from_credentials(input)
  Service->>DB: lookup user + passwordHash + emailVerified
  Service->>Crypto: verify_password(password, hash)
  alt Password matches and allowed
    Service->>Service: check email verified requirement
    Service->>Service: check workspace password auth enabled
    Service->>Jwt: sign(login claims)
    Service-->>Router: login token
    Router-->>Client: {loginToken}
    Client->>Router: POST /auth/tokens {loginToken, workspaceId}
    Router->>Service: get_auth_tokens_from_login_token
    Service->>Jwt: verify typed login token + jti
    Service->>DB: resolve userId, userWorkspace, 2FA status
    Service->>Redis: claim login token uniqueness
    Service->>Tokens: issue access + refresh token pair
    Service-->>Router: issued tokens
    Router->>Session: issue_session_for_token_pair(context, pair)
    Session->>DB: insert userSession
    Session->>Redis: set short TTL session cache
    Router-->>Client: 200 OK, cookies, accessToken, refreshToken
  else Invalid
    Service-->>Router: error response
    Router-->>Client: error
  end
```

**Diagram sources**
- [routes.rs:89-176](file://rust/crates/server/src/auth/routes.rs#L89-L176)
- [service.rs:296-505](file://rust/crates/server/src/auth/service.rs#L296-L505)
- [crypto.rs:205-214](file://rust/crates/server/src/auth/crypto.rs#L205-L214)
- [jwt_service.rs:92-167](file://rust/crates/server/src/auth/jwt_service.rs#L92-L167)
- [tokens.rs:102-142](file://rust/crates/server/src/auth/tokens.rs#L102-L142)
- [session.rs:780-838](file://rust/crates/server/src/auth/session.rs#L780-L838)

## Detailed Component Analysis

### Credential Submission and Login Flow
Endpoints involved:

| Endpoint | Method | Purpose | Notes |
|---|---:|---|---|
| `/auth/check-user` | POST | Determines whether an email already exists | Returns existence without leaking password status |
| `/auth/sign-up` | POST | Creates a workspace, role set, application, and user; may send verification email | Emits signed access and refresh tokens plus session cookies |
| `/auth/login-token` | POST | Verifies credentials and returns a login token | Does not establish a cookie session yet |
| `/auth/tokens` | POST | Redeems login token for a token pair and cookie session | Blocks if 2FA is required |
| `/auth/sign-out` | POST | Revokes sessions and clears cookies | Supports optional refresh token revocation |

Key behaviors:

- Email normalization removes surrounding whitespace, lowercases it, rejects empty or malformed addresses.
- Workspace-level password authorization is enforced before credentials are checked.
- Successful credential verification ensures the user belongs to the requested workspace.
- A missing `passwordHash` causes rejection because login must use a supported method.
- When email verification is required, unverified users are blocked from obtaining login tokens.
- A login token is signed by the JWT service with type `LOGIN`, short expiry, and a random `jti`.
- Redeeming a login token consumes its `jti` using a non-blocking Redis lock.
- Access tokens and refresh tokens are issued afterward. Refresh tokens are persisted as application tokens with an expiry.

```mermaid
flowchart TD
  Start([Credential Request]) --> Normalize["Normalize and validate email"]
  Normalize --> CheckWorkspace["Check workspace password auth"]
  CheckWorkspace --> LookupUser["Lookup user by email"]
  LookupUser --> UserFound{"User found?"}
  UserFound -- "No" --> NotFound["Return user not found"]
  UserFound -- "Yes" --> HasHash{"Has password hash?"}
  HasHash -- "No" --> WrongMethod["Return incorrect login method"]
  HasHash -- "Yes" --> Verify["Compare submitted password with stored hash"]
  Verify --> Match{"Match?"}
  Match -- "No" --> WrongPassword["Return wrong password"]
  Match -- "Yes" --> VerifyEmail["Check email verification requirement"]
  VerifyEmail --> Verified{"Verified or not required?"}
  Verified -- "No" --> EmailNotVerified["Return email not verified"]
  Verified -- "Yes" --> IssueLogin["Issue one-time login token"]
  IssueLogin --> End([Return login token])
```

**Diagram sources**
- [service.rs:64-85](file://rust/crates/server/src/auth/service.rs#L64-L85)
- [service.rs:266-294](file://rust/crates/server/src/auth/service.rs#L266-L294)
- [service.rs:296-396](file://rust/crates/server/src/auth/service.rs#L296-L396)

**Section sources**
- [routes.rs:26-106](file://rust/crates/server/src/auth/routes.rs#L26-L106)
- [routes.rs:137-176](file://rust/crates/server/src/auth/routes.rs#L137-L176)
- [service.rs:64-120](file://rust/crates/server/src/auth/service.rs#L64-L120)
- [service.rs:266-505](file://rust/crates/server/src/auth/service.rs#L266-L505)

### Sign-Up Flow
Sign-up creates multiple related resources atomically:

1. Validates the email and applies a UTF-16-aware password length policy.
2. Checks that no other user owns the same email.
3. Hashes the password with bcrypt.
4. Creates a new workspace, custom application record, Admin and Member roles, updates the workspace defaults, and commits the transaction.
5. Creates the user and assigns the Admin role.
6. Creates the initial workspace membership and seeds standard objects.
7. Issues an access token, refresh token, and login token pair bound to the created workspace.
8. Optionally queues an email verification message.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Router as "Sign-Up Handler"
  participant Service as "sign_up()"
  participant Crypto as "bcrypt"
  participant DB as "Postgres Transaction"
  participant Tokens as "issue_token_pair"

  Client->>Router: POST /auth/sign-up {email, password, locale, workspaceDisplayName, subdomain}
  Router->>Service: sign_up(input)
  Service->>Service: normalize email and apply password policy
  Service->>DB: check duplicate email
  Service->>Crypto: hash_password
  Service->>DB: create workspace, application, roles, default application reference
  Service->>DB: create user, userWorkspace, roleTarget, schema seed
  Service->>Tokens: issue_access_token + issue_refresh_token
  Tokens-->>Service: IssuedTokenPair
  Service-->>Router: SignedUp result
  Router->>Router: issue session cookies for token pair
  Router-->>Client: 201 Created with user, workspace, tokens, cookies
```

**Diagram sources**
- [routes.rs:108-135](file://rust/crates/server/src/auth/routes.rs#L108-L135)
- [service.rs:87-265](file://rust/crates/server/src/auth/service.rs#L87-L265)
- [crypto.rs:205-214](file://rust/crates/server/src/auth/crypto.rs#L205-L214)
- [tokens.rs:212-241](file://rust/crates/server/src/auth/tokens.rs#L212-L241)

**Section sources**
- [service.rs:87-265](file://rust/crates/server/src/auth/service.rs#L87-L265)
- [routes.rs:108-135](file://rust/crates/server/src/auth/routes.rs#L108-L135)

### Password Verification and Storage
- Passwords are stored in the user record as a bcrypt hash.
- Validation uses `bcrypt::hash` and `bcrypt::verify`.
- Password policy accepts values with a UTF-16 code point length between 8 and 50 and explicitly rejects newlines.
- During login, the implementation compares the submitted plaintext against the stored bcrypt value rather than comparing hashes directly.

Security implications:

- Storing bcrypt hashes protects against offline password exposure even if the database is leaked.
- Using bcrypt’s verifier avoids manual timing-sensitive comparison.
- Rejection of newline characters reduces ambiguous input while keeping length semantics tied to Unicode characters used by UIs.

**Section sources**
- [service.rs:100-104](file://rust/crates/server/src/auth/service.rs#L100-L104)
- [service.rs:245-254](file://rust/crates/server/src/auth/service.rs#L245-L254)
- [service.rs:304-337](file://rust/crates/server/src/auth/service.rs#L304-L337)
- [crypto.rs:160-214](file://rust/crates/server/src/auth/crypto.rs#L160-L214)

### Token Model and Expiration
Nudge distinguishes among three main token categories for password authentication:

| Token Type | Purpose | Lifespan Characteristics | Storage or Validation Approach |
|---|---|---|---|
| Login token | One-time proof of correct credentials before full session creation | Short-lived according to configuration | ES256-signed JWT with `LOGIN` type and unique `jti`; consumed once in Redis |
| Access token | Per-request authentication into a workspace | Configured access token expiry | ES256-signed JWT containing user and workspace identifiers |
| Refresh token | Rotates access tokens without requiring full relogin | Longer-lived; persisted in Postgres as `REFRESH_TOKEN` in `appToken` | Stored token identifier signed into JWT and tracked in DB |

Refresh token renewal:

- Validates the refresh token’s signature and type.
- Uses a shared advisory lock scoped by user identity to serialize rotation.
- Marks the previous token as revoked with a grace period allowing the outgoing token to be safely invalidated across replicas.
- Emits a new refresh token and a fresh access or workspace-agnostic token based on the original target type.

```mermaid
flowchart TD
  RStart([Renew Request]) --> Decode["Decode refresh token"]
  Decode --> ValidateType{"Type is REFRESH?"}
  ValidateType -- "No" --> RejectInvalid["Reject invalid"]
  ValidateType -- "Yes" --> InGrace{"Still in reuse grace period?"}
  InGrace -- "No" --> RejectExpired["Reject as expired"]
  InGrace -- "Yes" --> AdvisoryLock["Acquire per-user advisory lock"]
  AdvisoryLock --> FindRow["Find refresh token row"]
  FindRow --> ValidRow{"Exists and not revoked outside grace?"}
  ValidRow -- "No" --> RejectToken["Reject token"]
  ValidRow -- "Yes" --> MarkRevoked["Mark old refresh token revoked + issuer context"]
  MarkRevoked --> InsertNew["Insert new refresh token id"]
  InsertNew --> IssueAccess["Issue access or workspace-agnostic token"]
  IssueAccess --> IssueNewRefresh["Sign new refresh token with new id"]
  IssueNewRefresh --> Rend([Return token pair])
```

**Diagram sources**
- [service.rs:506-610](file://rust/crates/server/src/auth/service.rs#L506-L610)
- [tokens.rs:143-210](file://rust/crates/server/src/auth/tokens.rs#L143-L210)
- [jwt_service.rs:45-167](file://rust/crates/server/src/auth/jwt_service.rs#L45-L167)

**Section sources**
- [tokens.rs:12-44](file://rust/crates/server/src/auth/tokens.rs#L12-L44)
- [tokens.rs:102-241](file://rust/crates/server/src/auth/tokens.rs#L102-L241)
- [jwt_service.rs:92-200](file://rust/crates/server/src/auth/jwt_service.rs#L92-L200)
- [service.rs:450-610](file://rust/crates/server/src/auth/service.rs#L450-L610)

### Session Management and Cookie Handling
Sessions are cookie-backed:

- Generated session tokens are prefixed, base64-encoded, and then hashed with SHA-256 before being stored in the database.
- Clients send the full unhashed token in cookies named either a `__Host-*` secure cookie or a regular cookie depending on deployment mode.
- Requests read the hashed cookie, locate the corresponding session row, build a payload, and cache a compact session view in Redis for short-lived high-performance path lookups.
- Sessions expire based on their configured lifetime and last activity timestamp; idle touch operations are throttled.
- Revoked sessions return explicit unauthenticated or superseded errors.

Important security settings:

- Cookies include `Path=/`, `HttpOnly`, configurable `SameSite=Lax`, `Strict`, or `None`.
- Production deployments add the `Secure` attribute automatically.
- Origin checks protect cookie authentication from unintended cross-site requests.

```mermaid
flowchart TD
  CStart([Incoming Request with Cookies]) --> Extract["Extract session token"]
  Extract --> Hash["SHA-256 hash of token"]
  Hash --> RedisGet["Try Redis cached session"]
  RedisGet --> CacheHit{"Cache hit?"}
  CacheHit -- "Yes" --> IsActive{"Active within idle timeout?"}
  IsActive -- "Yes" --> CheckRevoked["Final revocation check in DB"]
  IsActive -- "No" --> Touch["Touch lastActiveAt if interval elapsed"]
  Touch --> UpdateCache["Update Redis cache"]
  UpdateCache --> CheckRevoked
  CacheHit -- "No" --> DBLoad["Load session row by tokenHash"]
  DBLoad --> Valid{"Active, not revoked, not expired?"}
  Valid -- "No" --> Error["Invalid or revoked session"]
  Valid -- "Yes" --> BuildPayload["Build signed-style session payload"]
  BuildPayload --> UpdateCache
  CheckRevoked --> Payload(["Use session for authorization context"])
```

**Diagram sources**
- [session.rs:144-159](file://rust/crates/server/src/auth/session.rs#L144-L159)
- [session.rs:640-838](file://rust/crates/server/src/auth/session.rs#L640-L838)
- [session.rs:808-838](file://rust/crates/server/src/auth/session.rs#L808-L838)

**Section sources**
- [session.rs:1-160](file://rust/crates/server/src/auth/session.rs#L1-L160)
- [session.rs:300-505](file://rust/crates/server/src/auth/session.rs#L300-L505)
- [session.rs:640-838](file://rust/crates/server/src/auth/session.rs#L640-L838)

### Email Verification Integration
After sign-up, Nudge can send an email verification email:

- If enabled, it deletes any existing verification tokens for the user.
- Generates a random token, hashes it with SHA-256, persists the token with type `EMAIL_VERIFICATION_TOKEN`, embeds the original email in its JSON context, and includes an expiration time.
- Builds a frontend URL containing the token and email and queues a transactional email template.
- Resend endpoints enforce:
  - A minimum cooldown since the latest token’s creation.
  - A sliding bucket limit using Redis for the total number of verification emails sent per email over a day.

Verification flow:

- Validates that the email is not already verified.
- Loads the token by its hash and checks expiration.
- Ensures the email in the request matches the embedded email context.
- Marks the email as verified and removes the token.

```mermaid
sequenceDiagram
  participant Client as "Frontend"
  participant Account as "Account Token Handler"
  participant DB as "Postgres"
  participant Redis as "Redis Bucket"
  participant Email as "Email Queue"

  Client->>Account: POST resend-email-verification-token
  Account->>DB: find user by normalized email
  Account->>DB: check isEmailVerified
  Account->>DB: find latest verification token for cooldown
  Account->>Redis: consume_bucket(cooldown window)
  Redis-->>Account: count
  Account->>Email: enqueue verification email
  Email-->>Account: queued status
  Client->>Account: POST verify-email
  Account->>DB: mark isEmailVerified true and delete token
  Account-->>Client: success
```

**Diagram sources**
- [account_tokens.rs:760-1040](file://rust/crates/server/src/auth/account_tokens.rs#L760-L1040)
- [account_tokens.rs:357-494](file://rust/crates/server/src/auth/account_tokens.rs#L357-L494)
- [templates.rs:120-180](file://rust/crates/server/src/email/templates.rs#L120-L180)

**Section sources**
- [account_tokens.rs:83-157](file://rust/crates/server/src/auth/account_tokens.rs#L83-L157)
- [account_tokens.rs:357-523](file://rust/crates/server/src/auth/account_tokens.rs#L357-L523)
- [account_tokens.rs:760-1040](file://rust/crates/server/src/auth/account_tokens.rs#L760-L1040)
- [templates.rs:5-40](file://rust/crates/server/src/email/templates.rs#L5-L40)

### Password Reset Workflow
Password reset is intentionally leak-resistant and rate-limited:

- Requesting a reset normalizes the email and applies a Redis sliding-bucket rate limit.
- It finds at least one workspace where the user has password authentication enabled.
- If a specific workspace is requested, it verifies the user is still a member of that workspace.
- A fresh random token is generated and persisted with its hashed value, type, expiration, and associated workspace.
- Previous reset tokens for the user are revoked.
- An email is queued with a reset link and duration hint.
- The validation endpoint confirms that the token is live and belongs to the user.
- Updating the password validates the token again and hashes the new password, then marks all reset tokens revoked.

Token properties:

- Plain tokens are hashed with SHA-256 before storage.
- Tokens expire after a short configured window.
- Token validity requires both `expiresAt` in the future and no `revokedAt`.
- Successful use revokes any remaining reset tokens.

```mermaid
flowchart TD
  RQStart([Reset Request]) --> RateLimit["Rate-limit by email using Redis"]
  RateLimit --> FindWorkspace["Resolve password-enabled workspace"]
  FindWorkspace --> Silent{"User or workspace available?"}
  Silent -- "No" --> QuietSuccess["Return success without revealing absence"]
  Silent -- "Yes" --> RotateToken["Revoke previous reset tokens and insert new hashed token"]
  RotateToken --> QueueEmail["Queue password reset email"]
  QueueEmail --> RQEnd([Return success])

  ValidateStart([Validate Token]) --> LoadLive["Lookup live password-reset token"]
  LoadLive --> Valid{"Valid?"}
  Valid -- "No" --> Forbidden["Forbidden invalid token"]
  Valid -- "Yes" --> Detail([Return user id, email, hasPassword])

  UpdateStart([Update Password]) --> LoadLive2["Lookup live password-reset token"]
  LoadLive2 --> HashNew["Hash new password with bcrypt"]
  HashNew --> Apply["Apply new passwordHash"]
  Apply --> Revoke["Revoke password reset tokens"]
  Revoke --> UPEnd([Success])
```

**Diagram sources**
- [account_tokens.rs:1040-1200](file://rust/crates/server/src/auth/account_tokens.rs#L1040-L1200)
- [account_tokens.rs:1200-1398](file://rust/crates/server/src/auth/account_tokens.rs#L1200-L1398)
- [account_tokens.rs:1401-1486](file://rust/crates/server/src/auth/account_tokens.rs#L1401-L1486)

**Section sources**
- [account_tokens.rs:1040-1486](file://rust/crates/server/src/auth/account_tokens.rs#L1040-L1486)

### Two-Factor Authentication Enforcement
Two-factor authentication integrates with password login:

- After successful credentials and a valid login token exchange, the server checks whether the user’s workspace member record has a verified two-factor method.
- If so, the login token exchange responds with a `TWO_FACTOR_AUTHENTICATION_VERIFICATION_REQUIRED` error instead of producing a session.
- When two-factor authentication is enforced at the workspace level, the second step is blocked until provisioning completes.
- Two-factor routes provide TOTP provisioning, OTP verification, recovery code flows, and step-up flows.

This design keeps traditional password login usable while ensuring environments requiring stronger authentication do not accidentally allow cookie sessions.

**Section sources**
- [service.rs:450-505](file://rust/crates/server/src/auth/service.rs#L450-L505)
- [two_factor.rs:1-100](file://rust/crates/server/src/auth/two_factor.rs#L1-L100)

### Implementation Examples

#### Custom Login Endpoint
A minimal custom endpoint should mirror the repository’s route:

1. Accept email, password, and workspace identifier.
2. Normalize email.
3. Enforce workspace password authorization.
4. Load user and ensure workspace membership.
5. Compare the provided password with the stored bcrypt hash.
6. Check email verification and workspace two-factor requirements.
7. Return a one-time login token.

See these files for exact implementation details:

- Route handler: `[routes.rs:137-176](file://rust/crates/server/src/auth/routes.rs#L137-L176)`
- Credential processing: `[service.rs:266-396](file://rust/crates/server/src/auth/service.rs#L266-L396)`
- Bcrypt verification: `[crypto.rs:205-214](file://rust/crates/server/src/auth/crypto.rs#L205-L214)`

#### Validate Credentials Safely
Preferred pattern:

- Never compare raw passwords with stored hashes.
- Use `bcrypt::verify` or equivalent constant-time-compatible operation.
- Avoid returning different error messages for “user not found” and “wrong password” unless necessary, to reduce enumeration risks.
- Always check workspace membership and user deletion state before returning success.

See:

- Credential load and membership check: `[service.rs:304-337](file://rust/crates/server/src/auth/service.rs#L304-L337)`
- Workspace check and bcrypt verification: `[service.rs:339-358](file://rust/crates/server/src/auth/service.rs#L339-L358)`

#### Manage User Sessions
Preferred pattern:

- Issue cookies only after obtaining a token pair from the authenticated flow.
- Generate session tokens with cryptographically random bytes and prefix.
- Store only the SHA-256 hash in the database.
- Allow clients to send both secure and insecure cookie names during development and production.
- Validate origin headers and honor `SameSite` and `Secure` deployment rules.
- On sign-out, clear session cookies and revoke or invalidate active sessions.

See:

- Session token generation and hashing: `[session.rs:144-160](file://rust/crates/server/src/auth/session.rs#L144-L160)`
- Cookie value creation and clear values: `[session.rs:300-387](file://rust/crates/server/src/auth/session.rs#L300-L387)`
- Origin enforcement: `[session.rs:626-713](file://rust/crates/server/src/auth/session.rs#L626-L713)`
- Sign-out handler: `[routes.rs:178-206](file://rust/crates/server/src/auth/routes.rs#L178-L206)`

## Dependency Analysis

```mermaid
graph LR
  AuthMod["auth mod.rs"]
  AuthRoutes["auth/routes.rs"]
  AuthService["auth/service.rs"]
  AuthCrypto["auth/crypto.rs"]
  AuthTokens["auth/tokens.rs"]
  AuthJwt["auth/jwt_service.rs"]
  AuthSession["auth/session.rs"]
  AuthAccount["auth/account_tokens.rs"]
  Auth2FA["auth/two_factor.rs"]
  EmailTemplates["email/templates.rs"]

  AuthMod --> AuthRoutes
  AuthMod --> AuthService
  AuthMod --> AuthCrypto
  AuthMod --> AuthTokens
  AuthMod --> AuthJwt
  AuthMod --> AuthSession
  AuthMod --> AuthAccount
  AuthMod --> Auth2FA
  AuthRoutes --> AuthService
  AuthRoutes --> AuthSession
  AuthService --> AuthCrypto
  AuthService --> AuthTokens
  AuthService --> AuthJwt
  AuthAccount --> AuthService
  AuthAccount --> EmailTemplates
  Auth2FA --> AuthService
  Auth2FA --> AuthSession
```

**Diagram sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [routes.rs:26-87](file://rust/crates/server/src/auth/routes.rs#L26-L87)
- [service.rs:1-45](file://rust/crates/server/src/auth/service.rs#L1-L45)
- [account_tokens.rs:83-120](file://rust/crates/server/src/auth/account_tokens.rs#L83-L120)
- [two_factor.rs:1-60](file://rust/crates/server/src/auth/two_factor.rs#L1-L60)

Coupling notes:

- Routes depend heavily on service functions and session cookie helpers.
- The service composes crypto, token, JWT, and account-token flows.
- Account tokens and two-factor authenticate indirectly through the same service and session systems.
- Email templates are data-rendering utilities invoked by account token flows rather than core authentication logic.

**Section sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)

## Performance Considerations

- Database I/O is the dominant cost in login: querying users, workspace memberships, and refresh token rows occurs on every sensitive operation.
- Bcrypt verification is intentionally CPU-intensive; avoid redundant comparisons and log only opaque errors.
- Session lookups use a Redis cache keyed by hashed session tokens to reduce repeated DB reads.
- The Redis cache TTL is short, while session expiry is handled by both Redis TTL and DB columns, providing fast path performance with authoritative stale-data safety.
- Refresh token rotation uses a PostgreSQL advisory lock to serialize concurrent renewal attempts for the same user.
- Password reset and verification email sending are rate-limited via Redis scripts and per-user cooldown checks.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Recommended Action |
|---|---|---|
| Login returns “incorrect login method” | User lacks a password hash | Confirm password setup flow was executed and password storage is populated |
| Login returns “email is not verified” | Email verification is required and account is unverified | Send or resend verification email and complete verification before login |
| Login token exchange returns “two factor authentication verification required” | Target workspace member has an active TOTP method | Complete TOTP setup or handle the error in the client’s flow |
| Login token exchange returns “two factor authentication setup required” | Workspace enforces 2FA | Enable and provision two-factor authentication |
| Login token exchange returns “login token has already been used” | Duplicate redemption attempt or Redis lock conflict | Treat the token as consumed and redirect or fail gracefully |
| Refresh token renewal fails with “Token invalid.” | Token expired, revoked, out-of-grace rotation, or missing record | Clear stale cookies, force relogin, and investigate refresh token rotation failures |
| Session becomes invalid | Session revoked, expired, replaced, or Redis cache stale | Invalidate client cookies and perform a new sign-in |
| Password reset always returns success even for unknown email | Intentional silent-fail behavior | Do not expose information about user existence in logs; monitor queue success signals |
| Verification emails cannot be sent | Redis unavailable or mail queue failed | Check Redis connectivity and email worker logging |

**Section sources**
- [service.rs:319-374](file://rust/crates/server/src/auth/service.rs#L319-L374)
- [service.rs:450-505](file://rust/crates/server/src/auth/service.rs#L450-L505)
- [service.rs:506-610](file://rust/crates/server/src/auth/service.rs#L506-L610)
- [account_tokens.rs:1094-1184](file://rust/crates/server/src/auth/account_tokens.rs#L1094-L1184)
- [account_tokens.rs:1200-1266](file://rust/crates/server/src/auth/account_tokens.rs#L1200-L1266)

## Conclusion
Nudge’s password authentication combines strong cryptographic storage, staged credential verification, robust JWT lifecycle management, and resilient cookie sessions. The system mitigates common risks by hashing session tokens, restricting refresh token reuse through a grace window, enforcing workspace configuration gates, protecting email endpoints with rate limits, and offering optional two-factor enforcement. Extending or replacing any component requires preserving the timing-safe verification behavior, token identity tracking, origin-aware session controls, and consistent error presentation.

[No sources needed since this section summarizes without analyzing specific files]

## Appendices

### Environment Requirements
Development relies on a Postgres database and Redis. Docker Compose provisions both services for local testing.

- Postgres provides user accounts, sessions, applications, and application tokens.
- Redis provides login-token consumption, email-sending rate limiting, and session cache.

**Section sources**
- [docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)

### Security Best Practices Summary
- Store only bcrypt-hashed passwords.
- Use `bcrypt::verify` for credential comparison.
- Avoid revealing whether an email exists during login failure paths.
- Require workspace and user membership checks before authentication decisions.
- Treat login tokens as one-time secrets with Redis-backed consumption locks.
- Persist refresh tokens with expiration and revocation fields.
- Use secure, HttpOnly cookies with appropriate SameSite and Secure flags.
- Validate request origins before setting authentication cookies.
- Apply rate limits around password reset and verification email sending.
- Honor workspace-enforced password and two-factor policies.

[No sources needed since this section aggregates previously cited practices]