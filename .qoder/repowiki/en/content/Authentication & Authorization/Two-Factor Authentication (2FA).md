# Two-Factor Authentication (2FA)

<cite>
**Referenced Files in This Document**   
- [two_factor.rs](file://rust/crates/server/src/auth/two_factor.rs)
- [routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [mod.rs](file://rust/crates/server/src/auth/mod.rs)
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [generate-totp-test-vectors.mjs](file://rust/tools/generate-totp-test-vectors.mjs)
- [totp-test-vectors.json](file://rust/tools/totp-test-vectors.json)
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
This document explains Nudge’s two-factor authentication implementation using Time-based One-Time Passwords, also known as TOTP. It describes how a user enrolls an authenticator app, generates and scans the required QR code, manages secrets securely, verifies time-limited codes, performs step-up authentication, uses backup codes, and completes recovery when the authenticator is lost or compromised.

The implementation follows RFC 6238 behavior: SHA-1 HMAC over a time counter, six-digit output, 30-second time steps, and a small time-window allowance. It integrates with Nudge’s password login flow so that verifying a TOTP or a recovery code upgrades a temporary login token into authenticated access tokens. It also stores encrypted workspace-scoped secrets, issues backup codes against verified TOTP methods, and provides administrative recovery controls for accounts that need their 2FA state reset.

## Project Structure
Nudge’s TOTP functionality lives under the server authentication crate:

- `rust/crates/server/src/auth/two_factor.rs` — TOTP algorithm, secret management, API handlers, database operations, rate limiting, Redis helpers, encryption envelopes, and recovery flows.
- `rust/crates/server/src/auth/routes.rs` — Central route registration; it mounts the two-factor router.
- `rust/crates/server/src/auth/mod.rs` — Auth module entry point; imports and wires up the two-factor routes.
- `rust/baseline/core-2.61.0.sql` — Core database schema containing the two-factor method table, session tables, workspaces, and application tokens used for backup and recovery.
- `rust/tools/generate-totp-test-vectors.mjs` — Reference implementation generating test vectors compatible with the Node implementation.
- `rust/tools/totp-test-vectors.json` — Embedded JSON used by tests to validate TOTP outputs, URI formats, and recovery code hashing.

```mermaid
graph TB
    Router["Route Router"]
    TwoFactor["Two-Factor Module<br/>TOTP + Recovery"]
    Database["PostgreSQL Schema"]
    Redis["Redis State"]
    Config["Encryption Configuration"]

    Router --> TwoFactor
    TwoFactor --> Database
    TwoFactor --> Redis
    TwoFactor --> Config
```

**Diagram sources** 
- [routes.rs:14-32](file://rust/crates/server/src/auth/routes.rs#L14-L32)
- [mod.rs:32](file://rust/crates/server/src/auth/mod.rs#L32)
- [two_factor.rs:165-300](file://rust/crates/server/src/auth/two_factor.rs#L165-L300)

**Section sources**
- [two_factor.rs:1-200](file://rust/crates/server/src/auth/two_factor.rs#L1-L200)
- [routes.rs:14-32](file://rust/crates/server/src/auth/routes.rs#L14-L32)
- [core-2.61.0.sql:518-531](file://rust/baseline/core-2.61.0.sql#L518-L531)

## Core Components

### Totals and Security Constants
The two-factor module defines important security parameters and defaults:

| Area | Constant | Purpose |
| --- | --- | --- |
| Algorithm | `TOTP_STEP_SECS = 30` | 30-second TOTP period |
| Validation | `TOTP_WINDOW = 1` | Accepts current step plus one step backward and forward |
| Code format | `TOTP_DIGITS = 6` | Six-digit numeric codes |
| Secret length | `TOTP_SECRET_BYTES = 10` | 10 random bytes masked to base32 |
| OTP validation limits | `OTP_RATE_LIMIT_MAX`, window | Rate-limit 2FA verification attempts |
| Single-use code TTL | `USED_OTP_TTL_SECS` | Prevent reuse of the same generated OTP value |
| Backup codes | `BACKUP_CODE_COUNT = 10` | Batch size issued per backup-code generation operation |
| Recovery code alphabet | Custom uppercase digits and letters excluding similar-looking values | Human-readable recovery strings |
| Recovery issuance | Admin issuance rate limits and redemption rate limits | Protect recovery workflows |
| Provisioning reuse window | `PENDING_METHOD_REUSE_WINDOW_SECS = 60 * 60` | Allow re-issuing a provisioning URL shortly after request |

These constants make the security policy explicit rather than buried in conditional logic.

### Data Model
Nudge persists TOTP state in the core schema:

- **`core.twoFactorAuthenticationMethod`**
  - Holds `id`, `secret`, `status`, `strategy`, workspace linkage, timestamps, deletion marker.
  - `status` includes at least `PENDING` and `VERIFIED`.
  - `strategy` supports `TOTP`.
  - A constraint requires stored secrets to use the versioned encrypted envelope prefix.
  - Unique index covers `(userWorkspaceId, strategy)` so only one TOTP method can exist per user-workspace pair.

- **`core.appToken`**
  - Stores hashed backup codes and admin-issued recovery codes.
  - Uses type values such as `TWO_FACTOR_AUTHENTICATION_BACKUP_CODE` and `TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE`.
  - Has a conditional unique index for pending recovery codes per user and workspace.

- **`core.userSession`**
  - Represents existing sessions.
  - 2FA reset operations revoke sessions explicitly.

```mermaid
erDiagram
  TWO_FACTOR_METHOD {
    uuid id PK
    uuid user_workspace_id FK
    string secret
    enum status
    enum strategy
    uuid workspace_id FK
    timestamp created_at
    timestamp updated_at
    timestamp deleted_at
  }

  APP_TOKEN {
    uuid id PK
    uuid user_id FK
    uuid workspace_id FK
    text type
    text value
    timestamp expires_at
    timestamp revoked_at
    timestamp deleted_at
    jsonb context
  }

  USER_WORKSPACE ||--o{ TWO_FACTOR_METHOD : "has"
  USER_WORKSPACE ||--o{ APP_TOKEN : "owns codes"
  WORKSPACE ||--o{ TWO_FACTOR_METHOD : "scopes"
```

**Diagram sources** 
- [core-2.61.0.sql:518-531](file://rust/baseline/core-2.61.0.sql#L518-L531)
- [core-2.61.0.sql:2183-2196](file://rust/baseline/core-2.61.0.sql#L2183-L2196)
- [core-2.61.0.sql:3718](file://rust/baseline/core-2.61.0.sql#L3718)
- [core-2.61.0.sql:3970](file://rust/baseline/core-2.61.0.sql#L3970)
- [core-2.61.0.sql:2295-2632](file://rust/baseline/core-2.61.0.sql#L2295-L2632)

**Section sources**
- [two_factor.rs:85-145](file://rust/crates/server/src/auth/two_factor.rs#L85-L145)
- [core-2.61.0.sql:518-531](file://rust/baseline/core-2.61.0.sql#L518-L531)
- [core-2.61.0.sql:2183-2196](file://rust/baseline/core-2.61.0.sql#L2183-L2196)
- [core-2.61.0.sql:3718](file://rust/baseline/core-2.61.0.sql#L3718)
- [core-2.61.0.sql:3970](file://rust/baseline/core-2.61.0.sql#L3970)
- [core-2.61.0.sql:2295-2632](file://rust/baseline/core-2.61.0.sql#L2295-L2632)

### REST Endpoints
The two-factor router registers endpoints under `/auth/otp`:

| Endpoint | Method | Purpose |
| --- | --- | --- |
| `/auth/otp/provision` | POST | Initialize enrollment with a login token and workspace ID |
| `/auth/otp/provision-user` | POST | Start enrollment from an already authenticated user context |
| `/auth/otp/verify` | POST | Verify a TOTP during enrollment or step-up auth |
| `/auth/otp/tokens` | POST | Exchange a consumed login token and valid TOTP for access and refresh tokens |
| `/auth/otp/recovery/tokens` | POST | Redeem a recovery code, optionally restoring access or forcing 2FA reset |
| `/auth/otp/backup-codes` | POST | Generate new backup codes after fresh step-up verification |
| `/auth/otp/backup-codes/status` | GET | Query remaining unused backup codes |
| `/auth/otp/method/delete` | POST | Delete a TOTP method as the owning user |
| `/auth/otp/recovery/generate` | POST | Admin generates a recovery code for another account |
| `/auth/otp/recovery/revoke` | POST | Admin revokes pending recovery codes |
| `/auth/otp/recovery/status` | GET | Admin queries recovery and enforcement state |

**Section sources**
- [two_factor.rs:1750-2120](file://rust/crates/server/src/auth/two_factor.rs#L1750-L2120)
- [routes.rs:14-32](file://rust/crates/server/src/auth/routes.rs#L14-L32)

## Architecture Overview
At a high level, 2FA is layered on top of existing password authentication:

1. The client authenticates with username and password.
2. If required, the server returns a short-lived login token instead of full tokens.
3. The client calls a 2FA endpoint with the login token.
4. Either:
   - The client submits a TOTP, or
   - The client submits a recovery code when enrolled 2FA is unavailable.
5. On success, the server issues normal access and refresh tokens.
6. For sensitive administrative recovery actions, a second TOTP check may be required to protect the administrator.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant AuthRoutes as "Auth Routes"
    participant TwoFactor as "Two-Factor Service"
    participant Database as "PostgreSQL"
    participant Redis as "Redis"
    participant Session as "Session Layer"

    Client->>AuthRoutes: "Password login"
    AuthRoutes->>Client: "Login token"
    Client->>TwoFactor: "Provision 2FA with login token"
    TwoFactor->>Database: "Read or create pending TOTP"
    Database-->>TwoFactor: "Encrypted secret"
    TwoFactor-->>Client: "Provisioning URI / QR data"
    Client->>TwoFactor: "Verify TOTP"
    TwoFactor->>Redis: "Rate limit + single-use check"
    TwoFactor->>Database: "Mark method verified"
    Client->>TwoFactor: "Exchange login token + TOTP for tokens"
    TwoFactor->>Redis: "Consume login token"
    TwoFactor->>Session: "Issue session cookies"
    Session-->>Client: "Access token and refresh token"
```

**Diagram sources** 
- [routes.rs:23-123](file://rust/crates/server/src/auth/routes.rs#L23-L123)
- [two_factor.rs:165-340](file://rust/crates/server/src/auth/two_factor.rs#L165-L340)
- [two_factor.rs:1245-1300](file://rust/crates/server/src/auth/two_factor.rs#L1245-L1300)
- [two_factor.rs:1750-1905](file://rust/crates/server/src/auth/two_factor.rs#L1750-L1905)

## Detailed Component Analysis

### TOTP Algorithm
Nudge implements TOTP according to standard concepts:

- Base32 decoding of the stored secret.
- Conversion to a hex key suitable for the HMAC layer.
- Short keys are padded to a minimum length consistent with other implementations.
- SHA-1 HMAC over the big-endian 64-bit time counter.
- RFC-compatible truncation: byte offset selection and four-byte extraction.
- Final modulo arithmetic to obtain a zero-padded six-digit string.

The reference time window is three counters: current, previous, and next. This protects against small clock skew while limiting brute force opportunities across many time slots. Input validation rejects empty codes and any non-numeric characters early.

```mermaid
flowchart TD
    Start["Receive Secret and Token"]
    Validate["Trim and Validate Numeric Digits Only"]
    Decode["Decode Base32 Secret"]
    Counter["Compute Time Counter from Epoch Milliseconds"]
    HMAC["Compute SHA-1 HMAC Over Counter"]
    Truncate["Apply RFC Truncation"]
    Digitize["Extract Fixed-Length Numeric Code"]
    Window["Compare Against Current, Previous, and Next Step"]
    Match{"Code Matches Any Time Slot?"}
    Accept["Accept TOTP"]
    Reject["Reject Invalid TOTP"]

    Start --> Validate
    Validate --> Decode
    Decode --> Counter
    Counter --> HMAC
    HMAC --> Truncate
    Truncate --> Digitize
    Digitize --> Window
    Window --> Match
    Match -->|"Yes"| Accept
    Match -->|"No"| Reject
```

**Diagram sources** 
- [two_factor.rs:230-310](file://rust/crates/server/src/auth/two_factor.rs#L230-L310)
- [generate-totp-test-vectors.mjs:63-134](file://rust/tools/generate-totp-test-vectors.mjs#L63-L134)
- [totp-test-vectors.json:1-60](file://rust/tools/totp-test-vectors.json#L1-L60)

**Section sources**
- [two_factor.rs:200-310](file://rust/crates/server/src/auth/two_factor.rs#L200-L310)
- [generate-totp-test-vectors.mjs:63-134](file://rust/tools/generate-totp-test-vectors.mjs#L63-L134)
- [totp-test-vectors.json:1-60](file://rust/tools/totp-test-vectors.json#L1-L60)

### Enrollment and QR Code Flow
Enrollment begins with a login token. The handler validates the login token type, confirms it is not from impersonation, checks that the target workspace matches, resolves the email address and user, and then initiates provisioning.

Key behaviors:

- If a `PENDING` method exists but was recently created, the endpoint reuses the same secret and issuer instead of regenerating it. This lets users retry scanning a QR without losing setup progress.
- Otherwise, a fresh random secret is generated.
- The secret is immediately stored encrypted and marked `PENDING`.
- An `otpauth://totp/...` URI is built from the issuer, account name, secret, and configuration. Authenticator apps consume this URI to scan the resulting QR code.
- After returning the URI, the service again asserts that enrollment has not been restricted by a concurrent recovery flow.

The issuer is derived from the workspace display name, with a project prefix. This makes the resulting authenticator entry easier to identify.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant TwoFactor as "Two-Factor Handler"
    participant JWT as "Login Token Validator"
    participant Database as "PostgreSQL"

    Client->>TwoFactor: "POST provision(login_token, workspace_id)"
    TwoFactor->>JWT: "Verify login token type and workspace"
    JWT-->>TwoFactor: "Subject email and provider"
    TwoFactor->>Database: "Check existing PENDING method"
    alt "Recently reusable pending method"
        Database-->>TwoFactor: "Existing encrypted secret"
    else "No usable pending method"
        TwoFactor->>TwoFactor: "Generate secret"
        TwoFactor->>TwoFactor: "Encrypt workspace secret"
        TwoFactor->>Database: "Insert PENDING TOTP method"
    end
    TwoFactor->>TwoFactor: "Build otpauth URI"
    TwoFactor-->>Client: "URI for QR code"
```

**Diagram sources** 
- [two_factor.rs:1320-1390](file://rust/crates/server/src/auth/two_factor.rs#L1320-L1390)
- [two_factor.rs:1470-1540](file://rust/crates/server/src/auth/two_factor.rs#L1470-L1540)

**Section sources**
- [two_factor.rs:1320-1400](file://rust/crates/server/src/auth/two_factor.rs#L1320-L1400)
- [two_factor.rs:1470-1540](file://rust/crates/server/src/auth/two_factor.rs#L1470-L1540)
- [totp-test-vectors.json:52-56](file://rust/tools/totp-test-vectors.json#L52-L56)

### Secret Key Management
Secret storage follows a defense-in-depth approach:

1. Random bytes are generated.
2. High-order bits are masked before base32 encoding. This avoids ambiguity caused by base32 alphabets including character classes that may overlap in some representations.
3. Secrets are never persisted in plaintext in the TOTP method record. They are wrapped in a versioned encryption envelope.
4. Envelope format starts with a version prefix, followed by a key identifier and base64-encoded ciphertext.
5. The system tries configured encryption keys, selects the correct key by key ID, derives a workspace-scoped AES-GCM key, and decrypts the payload.
6. Decryption fails if the key ID does not match or no configured key can decrypt the envelope.
7. New secrets are always encrypted with the primary configured encryption key.

A database constraint enforces that stored `secret` values begin with the expected encrypted envelope prefix, preventing accidental insertion of raw base32 values.

```mermaid
flowchart TD
    Generate["Generate Random Bytes"]
    Mask["Mask Random Bytes"]
    Encode["Encode as Base32"]
    Wrap["Create Versioned Encrypted Envelope"]
    Store["Store in twoFactorAuthenticationMethod"]
    Read["Load Encrypted Envelope"]
    Identify["Identify Correct Encryption Key"]
    Derive["Derive Workspace-Scoped GCM Key"]
    Decrypt["Decrypt with AES-256-GCM"]
    Use["Use Plaintext Secret for TOTP Computation"]

    Generate --> Mask --> Encode --> Wrap --> Store --> Read
    Read --> Identify --> Derive --> Decrypt --> Use
```

**Diagram sources** 
- [two_factor.rs:250-310](file://rust/crates/server/src/auth/two_factor.rs#L250-L310)
- [two_factor.rs:340-450](file://rust/crates/server/src/auth/two_factor.rs#L340-L450)
- [core-2.61.0.sql:2183-2196](file://rust/baseline/core-2.61.0.sql#L2183-L2196)

**Section sources**
- [two_factor.rs:340-450](file://rust/crates/server/src/auth/two_factor.rs#L340-L450)
- [core-2.61.0.sql:2183-2196](file://rust/baseline/core-2.61.0.sql#L2183-L2196)

### Verification and Step-Up Authentication
When a client sends a TOTP during enrollment or during a protected action, the system performs several security checks:

1. Check global per-user-per-workspace rate limits.
2. Load the user’s active `TOTP` method.
3. Reject empty or malformed records.
4. Decrypt the stored secret.
5. Validate the TOTP using the current time and allowed window.
6. Claim single use via Redis so the same generated token cannot succeed twice.
7. Acquire a transaction-level advisory lock scoped to the user.
8. Update the method status to `VERIFIED` under the original secret value to prevent race conditions.
9. Revoke previously issued backup codes tied to the old method when enrollment completes.

For step-up authentication, the handler first ensures a fresh TOTP is present, then verifies that the workspace already has a verified method. If not, it returns an error indicating that 2FA must be enabled in the workspace for the requested action.

```mermaid
flowchart TD
    Receive["Receive OTP"]
    RateLimit["Apply OTP Rate Limit"]
    Lookup["Find TOTP Method"]
    CheckRecord["Validate Record Not Empty"]
    DecryptSecret["Decrypt Stored Secret"]
    Verify["Check OTP Against Time Window"]
    Claim["Claim Single-Use Code"]
    Lock["Acquire User Authentication Lock"]
    MarkVerified["Update Status to VERIFIED"]
    RevokeBackups["Revoke Old Backup Codes"]
    Success["Return Validated Method"]
    Fail["Return Error"]

    Receive --> RateLimit --> Lookup --> CheckRecord --> DecryptSecret --> Verify
    Verify -->|"Invalid"| Fail
    Verify --> Claim --> Lock --> MarkVerified --> RevokeBackups --> Success
```

**Diagram sources** 
- [two_factor.rs:709-770](file://rust/crates/server/src/auth/two_factor.rs#L709-L770)
- [two_factor.rs:790-845](file://rust/crates/server/src/auth/two_factor.rs#L790-L845)

**Section sources**
- [two_factor.rs:709-845](file://rust/crates/server/src/auth/two_factor.rs#L709-L845)

### Login Token Exchange
After a successful TOTP verification during initial enrollment, the system converts the temporary login token into normal credentials:

1. Resolve the login token subject from its JWT payload.
2. Validate the strategy using the same verification logic.
3. Decode the login token to extract its ID.
4. Consume the login token in Redis so it cannot be reused.
5. Issue access and refresh tokens for the user and workspace.
6. Create a session cookie bundle and return the tokens and user identity.

The `/auth/otp/tokens` route additionally creates a session and includes response cookies.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant TwoFactor as "Two-Factor Handler"
    participant Redis as "Redis"
    participant Tokens as "Token Issuer"
    participant Session as "Session Layer"

    Client->>TwoFactor: "POST otp_tokens(login_token, otp, workspace_id)"
    TwoFactor->>TwoFactor: "validate_strategy()"
    TwoFactor->>Redis: "consume_login_token(jti)"
    Redis-->>TwoFactor: "Success"
    TwoFactor->>Tokens: "issue_token_pair(user, workspace)"
    Tokens-->>TwoFactor: "Access and refresh tokens"
    TwoFactor->>Session: "issue_session_for_token_pair"
    Session-->>Client: "Cookies + tokens"
```

**Diagram sources** 
- [two_factor.rs:1245-1300](file://rust/crates/server/src/auth/two_factor.rs#L1245-L1300)
- [two_factor.rs:1905-1945](file://rust/crates/server/src/auth/two_factor.rs#L1905-L1945)

**Section sources**
- [two_factor.rs:1245-1300](file://rust/crates/server/src/auth/two_factor.rs#L1245-L1300)
- [two_factor.rs:1905-1945](file://rust/crates/server/src/auth/two_factor.rs#L1905-L1945)

### Backup Codes
Backup codes provide offline recovery after a TOTP method is verified. The relevant lifecycle is:

- Generation requests require a fresh step-up TOTP.
- The verified method is checked to ensure it still matches the requesting context.
- Existing backup codes are revoked atomically within a transaction.
- Ten new randomized codes are inserted as hashes.
- Remaining count queries only count active, unredeemed, and unreverted backup codes tied to the verified method.

The generated codes use a custom uppercase alphanumeric alphabet and are grouped for readability. They are stored as SHA-256 hashes. When a backup code is redeemed successfully, it marks the matching token deleted rather than storing a boolean redemption flag.

```mermaid
flowchart TD
    Request["Request Backup Code Generation"]
    StepUp["Require Fresh TOTP"]
    CheckMethod["Verify Current Verified Method"]
    RevokeOld["Revoke Existing Backup Codes"]
    Generate["Generate Ten Random Codes"]
    HashAndStore["Hash Codes and Insert as Backups"]
    ReturnCodes["Return Plain Codes Once"]
    QueryCount["Query Remaining Count"]

    Request --> StepUp --> CheckMethod --> RevokeOld --> Generate --> HashAndStore --> ReturnCodes
    QueryCount --> ReturnCodes
```

**Diagram sources** 
- [two_factor.rs:845-1015](file://rust/crates/server/src/auth/two_factor.rs#L845-L1015)
- [two_factor.rs:1945-2015](file://rust/crates/server/src/auth/two_factor.rs#L1945-L2015)

**Section sources**
- [two_factor.rs:845-1015](file://rust/crates/server/src/auth/two_factor.rs#L845-L1015)
- [two_factor.rs:1945-2015](file://rust/crates/server/src/auth/two_factor.rs#L1945-L2015)

### Recovery Codes and Account Reset
Recovery distinguishes between ordinary backup code redemption and administrative account recovery:

- A successful backup code redemption grants immediate tokens without resetting 2FA.
- A specialized administrative recovery code can remove the user’s 2FA method and issue a fresh enrollment URI.
- Administrative recovery revokes active sessions and unrevoked refresh tokens marked for the affected scope.
- When a reset occurs and 2FA is enforced, the system inserts a new `PENDING` TOTP method with a provisioning URI for the account owner to enroll immediately.
- Self-target recovery by an administrator is blocked.
- Recovery for administrators can only be initiated by other administrators.
- Concurrent issuance of recovery codes returns a conflict response.

```mermaid
sequenceDiagram
    participant Admin as "Admin Client"
    participant Recovery as "Recovery Service"
    participant Database as "PostgreSQL"
    participant Redis as "Redis"

    Admin->>Recovery: "Redeem recovery_code"
    Recovery->>Recovery: "Validate login token"
    Recovery->>Recovery: "Rate limit redemption"
    Recovery->>Database: "Try redeem backup code"
    alt "Backup code redeemed"
        Database-->>Recovery: "Success"
        Recovery-->>Admin: "Access tokens"
    else "Administrative recovery code"
        Recovery->>Database: "Remove 2FA method"
        Recovery->>Database: "Revoke backup codes and refresh tokens"
        Database-->>Recovery: "Reset complete"
        Recovery->>Redis: "Revoke active sessions"
        Recovery-->>Admin: "Provisioning URI"
    end
```

**Diagram sources** 
- [two_factor.rs:1300-1390](file://rust/crates/server/src/auth/two_factor.rs#L1300-L1390)
- [two_factor.rs:1600-1745](file://rust/crates/server/src/auth/two_factor.rs#L1600-L1745)

**Section sources**
- [two_factor.rs:1300-1390](file://rust/crates/server/src/auth/two_factor.rs#L1300-L1390)
- [two_factor.rs:1600-1745](file://rust/crates/server/src/auth/two_factor.rs#L1600-L1745)

## Dependency Analysis

```mermaid
graph LR
    Routes["auth/routes.rs"]
    TwoFactor["auth/two_factor.rs"]
    Mod["auth/mod.rs"]
    Db["core-2.61.0.sql"]
    Vectors["tools/totp-test-vectors.json"]
    TestVectors["tools/generate-totp-test-vectors.mjs"]

    Mod --> Routes
    Routes --> TwoFactor
    TwoFactor --> Db
    TwoFactor --> Vectors
    TestVectors --> Vectors
```

**Diagram sources** 
- [mod.rs:32](file://rust/crates/server/src/auth/mod.rs#L32)
- [routes.rs:23-32](file://rust/crates/server/src/auth/routes.rs#L23-L32)
- [two_factor.rs:1-60](file://rust/crates/server/src/auth/two_factor.rs#L1-L60)
- [core-2.61.0.sql:2183-2196](file://rust/baseline/core-2.61.0.sql#L2183-L2196)
- [totp-test-vectors.json:1-60](file://rust/tools/totp-test-vectors.json#L1-L60)
- [generate-totp-test-vectors.mjs:154-181](file://rust/tools/generate-totp-test-vectors.mjs#L154-L181)

The main dependencies are:

- Axum routing, headers, and responses in the two-factor module.
- Cryptographic primitives: HMAC with SHA-1, SHA-256 for recovery codes, AES-GCM for secrets.
- Base32 for TOTP secrets and Base64 for envelope payloads.
- Redis for rate limits, single-use OTP claims, and login-token consumption.
- PostgreSQL for persistent TOTP method state, backup codes, recovery codes, user sessions, and workspace metadata.
- Shared auth utilities for errors, JWT handling, session creation, token issuance, workspace identification, and cryptographic envelope encryption.

**Section sources**
- [two_factor.rs:1-60](file://rust/crates/server/src/auth/two_factor.rs#L1-L60)
- [routes.rs:23-32](file://rust/crates/server/src/auth/routes.rs#L23-L32)

## Performance Considerations

### TOTP Computation
Each verification computes HMAC-SHA1 over a single 8-byte counter, then truncates a fixed-size digest. This is constant-time CPU cost per attempt and cheap enough for interactive verification, especially because attempts are rate-limited.

### Redis Dependencies
Verification depends on Redis for:

- Global OTP rate limits keyed by user and workspace.
- Single-use OTP tokens keyed by method ID and token value.
- Login-token consumption.

If Redis becomes slow or unavailable, authentication will fail defensively. Operators should monitor connection health and treat Redis outages as authentication blockers.

### Transaction Safety
Critical updates use transactions and PostgreSQL advisory locks:

- Advisory lock prevents concurrent changes to a user’s authentication state during verification or recovery.
- `UPDATE ... WHERE secret = $3` ensures that once a method is replaced, the earlier code cannot retroactively verify.
- Revocation operations are included in the same transaction where practical.

### Database Index Usage
Indexes support common 2FA queries:

- Unique index on `(userWorkspaceId, strategy)` prevents duplicate strategies.
- Workpace-scoped index supports workspace-wide lookups.
- Sessions include indexes for expiration, revocation, token hash uniqueness, user, and user-workspace associations.

**Section sources**
- [two_factor.rs:340-430](file://rust/crates/server/src/auth/two_factor.rs#L340-L430)
- [two_factor.rs:709-810](file://rust/crates/server/src/auth/two_factor.rs#L709-L810)
- [two_factor.rs:1590-1645](file://rust/crates/server/src/auth/two_factor.rs#L1590-L1645)
- [core-2.61.0.sql:3718](file://rust/baseline/core-2.61.0.sql#L3718)
- [core-2.61.0.sql:4831-4866](file://rust/baseline/core-2.61.0.sql#L4831-L4866)

## Troubleshooting Guide

### Common Errors

| Symptom | Likely Cause | Recommended Action |
| --- | --- | --- |
| “A two factor authentication method has already been set” | A verified or stale pending method exists | Delete the existing method or wait for the reusable window |
| “Two Factor Authentication Method not found” | No active `TOTP` method, or wrong user/workspace context | Confirm enrollment started for the correct account |
| “Invalid OTP” | Wrong code, expired code, network time drift beyond window, or repeated attempt | Resync authenticator device and try the current code |
| “Malformed Two Factor Authentication Method object” | Database secret field missing, empty, or not encrypted | Investigate migration history; do not insert raw secrets |
| “Login token has already been used” | Duplicate exchange or replay attack | Obtain a new login token |
| “Recovery code was issued concurrently” | Two administrative recovery operations raced | Retry after resolving conflicts |
| “You can only delete your own two-factor authentication methods” | Deleting another user’s method | Use only your own method ID |
| “Only a server administrator can manage recovery codes for a server administrator” | Insufficient privilege for admin-to-admin recovery | Use an authorized administrator |
| “Enrollment after a recovery must use the authenticator issued with the recovery code” | Attempting normal enrollment while recovery enrollment is reserved | Complete the recovery-provided enrollment flow |

### Brute Force Protection
The following protections are applied:

- TOTP input is rejected if it contains non-digits or is empty.
- OTP verification is rate-limited by user and workspace.
- Generated TOTP values are claimed once in Redis during verification.
- Secret rotation prevents an old encrypted secret from being used after replacement.
- Backup code redemption is rate-limited per user-workspace.
- Administrative recovery code issuance is rate-limited per actor.
- Concurrent recovery code issuance produces a conflict error.

### Clock Skew Tolerance
The time window accepts:

- Code computed for the current 30-second step.
- Code computed for the previous step.
- Code computed for the next step.

It rejects two steps back or two steps ahead. Clients should keep device clocks synchronized with system time. Persistent failures suggest configuring automatic time synchronization on the authenticator device.

### Compromised Secret Handling
If a TOTP secret may be compromised:

1. Authenticate normally if possible.
2. Delete the existing TOTP method using the owned-method deletion endpoint.
3. Issue a fresh enrollment URI.
4. Optionally generate backup codes through the protected backup-code workflow.
5. If recovery codes or access tokens are suspected, revoke or regenerate them through appropriate admin mechanisms.
6. Monitor audit logs and session activity for suspicious activity around the compromised window.

**Section sources**
- [two_factor.rs:60-115](file://rust/crates/server/src/auth/two_factor.rs#L60-L115)
- [two_factor.rs:300-410](file://rust/crates/server/src/auth/two_factor.rs#L300-L410)
- [two_factor.rs:709-845](file://rust/crates/server/src/auth/two_factor.rs#L709-L845)
- [two_factor.rs:1085-1160](file://rust/crates/server/src/auth/two_factor.rs#L1085-L1160)

## Conclusion
Nudge’s 2FA implementation is a focused, standards-aligned TOTP integration. It separates concerns cleanly between UI-facing HTTP handlers, domain logic, Redis-backed safety nets, and PostgreSQL persistence. Its security model relies on:

- Random, masked, workspace-scoped encrypted TOTP secrets.
- Strict time-window validation with minimal skew tolerance.
- Single-use OTP protection through Redis.
- Per-user and per-context rate limiting for OTPs, backup codes, and recovery codes.
- Transactions and advisory locks for race-resistant enrollment and recovery.
- Clear separation between backup codes, administrative recovery codes, and active sessions.
- Comprehensive test vectors validating compatibility with known TOTP outputs and upstream behaviors.

Operators should ensure robust configuration of encryption keys, Redis connectivity, and monitoring around rate limits and failed 2FA events. Developers integrating additional authentication providers or extending 2FA workflows should preserve these atomicity guarantees and avoid exposing raw secrets or bypassing rate limits.