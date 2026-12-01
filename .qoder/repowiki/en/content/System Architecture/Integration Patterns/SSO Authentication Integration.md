# SSO Authentication Integration

<cite>
**Referenced Files in This Document**   
- [server mod.rs](file://rust/crates/server/src/auth/mod.rs)
- [sso.rs](file://rust/crates/server/src/auth/sso.rs)
- [config.rs](file://rust/crates/server/src/auth/sso/config.rs)
- [flow.rs](file://rust/crates/server/src/auth/sso/flow.rs)
- [state_store.rs](file://rust/crates/server/src/auth/sso/state_store.rs)
- [google.rs](file://rust/crates/server/src/auth/sso/google.rs)
- [microsoft.rs](file://rust/crates/server/src/auth/sso/microsoft.rs)
- [oidc.rs](file://rust/crates/server/src/auth/sso/oidc.rs)
- [saml.rs](file://rust/crates/server/src/auth/sso/saml.rs)
- [session.rs](file://rust/crates/server/src/auth/session.rs)
- [csrf.rs](file://rust/crates/server/src/auth/csrf.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Unified SSO Architecture](#unified-sso-architecture)
4. [Provider Implementations](#provider-implementations)
5. [Identity Resolution and User Provisioning](#identity-resolution-and-user-provisioning)
6. [Session State Management](#session-state-management)
7. [Token, Session, and CSRF Security](#token-session-and-csrf-security)
8. [Environment Configuration](#environment-configuration)
9. [Setup Guides](#setup-guides)
10. [Attribute Mapping, Role Assignment, and Group Synchronization](#attribute-mapping-role-assignment-and-group-synchronization)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Performance Characteristics](#performance-characteristics)
13. [Conclusion](#conclusion)

## Introduction
This document explains Nudge’s Single Sign-On integration. Nuddle does not implement its own password database for these flows; instead it accepts identities from:
- Google OAuth 2.0
- Microsoft Identity Platform
- An OpenID Connect identity provider registered per workspace
- A SAML 2.0 identity provider configured per workspace

After identity validation, Nudge resolves or creates an application user, resolves or provisions the workspace, issues signed access and refresh tokens, records a server-side session, and returns browser cookies. The same unified completion path handles account linking, invitation acceptance, workspace selection, and welcome navigation.

## Project Structure
The SSO feature lives under the server authentication module. The route registry wires every handler into Axum routers, while shared state handling, token issuance, sessions, CSRF checks, error modeling, and storage interactions are reused by each provider.

```mermaid
graph TB
  subgraph "Auth Router"
    SSO["auth/sso.rs"]
    ROUTES["Route table"]
  end
  subgraph "Providers"
    GOOGLE["google.rs"]
    MICROSOFT["microsoft.rs"]
    OIDC["oidc.rs"]
    SAML["saml.rs"]
  end
  subgraph "Core Logic"
    FLOW["flow.rs<br/>Profile, workspace, invite, sign-in-up"]
    STATE["state_store.rs<br/>Redis-backed state, PKCE, exchange tokens"]
    CFG["config.rs<br/>Environment configuration"]
  end
  subgraph "Server Auth"
    SESSION["session.rs<br/>Cookies, sessions, rotation"]
    CSRF["csrf.rs<br/>Origin-based CSRF"]
  end

  SSO --> ROUTES
  SSO --> GOOGLE
  SSO --> MICROSOFT
  SSO --> OIDC
  SSO --> SAML
  GOOGLE --> FLOW
  MICROSOFT --> FLOW
  OIDC --> FLOW
  SAML --> FLOW
  FLOW --> STATE
  GOOGLE --> STATE
  MICROSOFT --> STATE
  OIDC --> STATE
  SAML --> STATE
  SSO --> SESSION
  CSRF --> SESSION
  GOOGLE --> CFG
  MICROSOFT --> CFG
```

**Diagram sources**
- [sso.rs:58-136](file://rust/crates/server/src/auth/sso.rs#L58-L136)
- [google.rs:1-76](file://rust/crates/server/src/auth/sso/google.rs#L1-L76)
- [microsoft.rs:1-74](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L74)
- [oidc.rs:1-58](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L58)
- [saml.rs:1-58](file://rust/crates/server/src/auth/sso/saml.rs#L1-L58)
- [flow.rs:1-56](file://rust/crates/server/src/auth/sso/flow.rs#L1-L56)
- [state_store.rs:1-64](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L64)
- [config.rs:9-71](file://rust/crates/server/src/auth/sso/config.rs#L9-L71)

**Section sources**
- [mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [sso.rs:1-17](file://rust/crates/server/src/auth/sso.rs#L1-L17)

## Unified SSO Architecture
Nudge follows three phases per provider:

| Phase | Responsibility |
|---|---|
| Initiation | Redirect the browser to the identity provider with a cryptographically safe `state` (and optional `code_verifier`). |
| Callback validation | Validate the callback state, exchange authorization artifacts for tokens or assertions, extract the identity, and reject invalid responses. |
| Completion | Resolve workspace membership, provision or update the user, issue exchange tokens and server sessions, and redirect the client to Nudge. |

The top-level router registers:
- Google start/redirect endpoints
- Microsoft start/redirect endpoints
- OIDC login and callback endpoints parameterized by workspace identity provider ID
- SAML metadata, login, and callback endpoints parameterized by workspace identity provider ID
- A final token exchange endpoint used after the frontend validates the successful login

```mermaid
sequenceDiagram
  participant Browser as "Browser"
  participant Provider as "Identity Provider"
  participant Server as "Nudge Server"
  participant Redis as "Redis"
  participant DB as "Database"

  Browser->>Server: "GET /auth/{google|microsoft|oidc|saml}..."
  Server->>Redis: "Create state key"
  Server-->>Browser: "302 Redirect to identity provider"
  Browser->>Provider: "Authenticate"
  Provider-->>Browser: "Redirect with authorization data"
  Browser->>Server: "Callback URL"
  Server->>Redis: "Validate and consume state"
  Server->>Provider: "Exchange code / validate assertion"
  Server->>DB: "Find or create user"
  Server->>DB: "Resolve workspace membership"
  Server->>DB: "Issue SSO exchange token"
  Server->>DB: "Create session record"
  Server-->>Browser: "302 Redirect to welcome / verify"
```

**Diagram sources**
- [sso.rs:77-136](file://rust/crates/server/src/auth/sso.rs#L77-L136)
- [state_store.rs:154-200](file://rust/crates/server/src/auth/sso/state_store.rs#L154-L200)
- [flow.rs:570-735](file://rust/crates/server/src/auth/sso/flow.rs#L570-L735)
- [session.rs:35-74](file://rust/crates/server/src/auth/session.rs#L35-L74)

The flow normalizes all provider results into a small social profile consisting of email and optional name fields before entering the core sign-in-or-up logic.

**Section sources**
- [sso.rs:58-136](file://rust/crates/server/src/auth/sso.rs#L58-L136)
- [flow.rs:9-23](file://rust/crates/server/src/auth/sso/flow.rs#L9-L23)

## Provider Implementations

### Google OAuth 2.0
- Authorization URL: Google Accounts
- Token URL: Google OAuth 2
- UserInfo URL: Google OAuth2 v3 userinfo
- Scopes: `email`, `profile`
- Additional request parameters: offline access and account chooser

Key behavior:
- Requires `email_verified` to be truthy before accepting the email from the userInfo response.
- Builds the authorize URL with encoded client credentials and state.
- Exchanges the authorization code with `client_id`, `client_secret`, `redirect_uri`, and grant type.
- Fetches user info using an access bearer token.
- Uses a guarded secure HTTP client for external requests.

```mermaid
flowchart TD
  Start(["Google auth start"]) --> CheckConfig["Enable Google configuration?"]
  CheckConfig -->|No| Error["Redirect to error page"]
  CheckConfig -->|Yes| BuildURL["Build authorize URL<br/>scopes: email, profile"]
  BuildURL --> Redirect["Redirect browser to Google"]
  Redirect --> RedirectHandler["Google redirect handler"]
  RedirectHandler --> Exchange["Exchange code for access token"]
  Exchange --> UserInfo["Fetch user info endpoint"]
  UserInfo --> VerifyEmail{"Email verified?"}
  VerifyEmail -->|No| Reject["Reject with email-not-verified error"]
  VerifyEmail --> MapProfile["Map to SocialProfile"]
  MapProfile --> Complete["Use unified sign-in/up flow"]
```

**Diagram sources**
- [google.rs:19-76](file://rust/crates/server/src/auth/sso/google.rs#L19-L76)
- [google.rs:78-156](file://rust/crates/server/src/auth/sso/google.rs#L78-L156)

**Section sources**
- [google.rs:1-156](file://rust/crates/server/src/auth/sso/google.rs#L1-L156)
- [google.rs:158-200](file://rust/crates/server/src/auth/sso/google.rs#L158-L200)

### Microsoft Identity Platform
- Authorization URL: Microsoft Common OAuth2 v2 authorize
- Token URL: Microsoft Common OAuth2 v2 token
- UserInfo URL: Microsoft Graph `/me`
- Scopes: `User.Read`
- Email field comes from `userPrincipalName`.

Behavior mirrors Google, except that:
- It reads the optional retry counter from query state when redirecting again after failures.
- Name mapping uses `givenName` and `surname`.
- It reuses the shared social state parser, including retry count serialization.

**Section sources**
- [microsoft.rs:1-140](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L140)
- [microsoft.rs:142-200](file://rust/crates/server/src/auth/sso/microsoft.rs#L142-L200)

### OpenID Connect
The generic OIDC integration supports any compatible identity provider whose configuration is stored in the `workspaceSSOIdentityProvider` table:
- Issuer URL
- Client ID
- Client secret
- Type `OIDC`

#### Discovery and JWKS Caching
- Discovery documents and JWKS sets are loaded via the guarded secure HTTP client.
- In-memory caches store discovery and JWKS with time-to-live values.
- Discovery issuer must match the configured issuer; endpoints must use absolute URLs.
- Loopback and internal IP issuers are rejected by network policy enforcement.

#### PKCE
- Every login generates a random PKCE `code_verifier`.
- The S256 challenge is sent to the authorization endpoint.
- The verifier is restored from Redis-backed state during callback and passed during token exchange.

#### ID Token Verification
- Preferred algorithm is `RS256`; other algorithms are rejected unless explicitly advertised and accepted through the provider-supported list, though only `RS256` passes verification.
- Validation verifies header structure, `alg`, RS256 signing against a matching JWK, issuer, audience (single or array), `exp`, and presence of `sub`.

```mermaid
sequenceDiagram
  participant Client as "Browser"
  participant Nudge as "OIDC Handler"
  participant IdP as "OpenID Connect Provider"
  participant Cache as "In-Memory Discovery/JWKS Cache"
  participant Store as "Redis State"
  participant Flow as "Flow Completion"

  Client->>Nudge: "/auth/oidc/login/{idp}"
  Nudge->>Cache: "Load or fetch discovery document"
  Nudge->>Store: "Save state containing code verifier"
  Nudge-->>Client: "Redirect to authorization endpoint with code_challenge=S256"
  Client->>IdP: "Authorize"
  IdP-->>Client: "Redirect with code"
  Client->>Nudge: "/auth/oidc/callback?state=...&code=..."
  Nudge->>Store: "Consume state and recover code verifier"
  Nudge->>IdP: "Exchange code + verifier for id_token"
  Nudge->>Cache: "Load or refresh JWKS"
  Nudge->>Nudge: "Verify id_token signature, issuer, audience, exp, sub"
  Nudge->>Flow: "Call unified callback redirect with email"
```

**Diagram sources**
- [oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120)
- [oidc.rs:201-289](file://rust/crates/server/src/auth/sso/oidc.rs#L201-L289)
- [oidc.rs:533-709](file://rust/crates/server/src/auth/sso/oidc.rs#L533-L709)
- [state_store.rs:106-200](file://rust/crates/server/src/auth/sso/state_store.rs#L106-L200)

**Section sources**
- [oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120)
- [oidc.rs:533-709](file://rust/crates/server/src/auth/sso/oidc.rs#L533-L709)

### SAML 2.0
The SAML integration implements HTTP-POST binding between Nudge as service provider and a corporate SAML identity provider:
- Metadata endpoint returns Nudge SP entity ID and assertion consumer service location.
- Login builds an `<AuthnRequest>` and redirects to the IdP SSO URL with `SAMLRequest`.
- Optional `RelayState` carries workspace invitation context.
- Callback decodes the base64 `SAMLResponse`, parses XML, extracts bearer subject confirmation, validity windows, and email attributes.

Important limitations visible in the current implementation:
- Current callback rejects SAML responses unless a deployment enables unverified assertion acceptance via environment configuration. Signature verification is not currently implemented; the code deliberately requires the bypass flag rather than enforcing cryptographic signature verification.
- Assertion reuse is prevented per identity provider using Redis `SET ... NX EX` with the assertion lifetime.
- Workspace invitations can be tied to the relay payload.

```mermaid
sequenceDiagram
  participant Browser as "Browser"
  participant Nudge as "SAML Handler"
  participant IdP as "Corporate SAML IdP"
  participant Redis as "Redis"

  Browser->>Nudge: "GET /auth/saml/login/{idp}"
  Nudge->>Redis: "Optionally save RelayState"
  Nudge-->>Browser: "Redirect to IdP with SAMLRequest"
  Browser->>IdP: "Authenticate"
  IdP-->>Browser: "HTTP-POST SAMLResponse + RelayState"
  Browser->>Nudge: "POST /auth/saml/callback/{idp}"
  Nudge->>Nudge: "Decode + parse assertion"
  Nudge->>Redis: "Mark assertion consumed once"
  Nudge-->>Browser: "Redirect to workflow completion"
```

**Diagram sources**
- [saml.rs:53-116](file://rust/crates/server/src/auth/sso/saml.rs#L53-L116)
- [saml.rs:118-200](file://rust/crates/server/src/auth/sso/saml.rs#L118-L200)
- [saml.rs:266-430](file://rust/crates/server/src/auth/sso/saml.rs#L266-L430)
- [saml.rs:431-670](file://rust/crates/server/src/auth/sso/saml.rs#L431-L670)

**Section sources**
- [saml.rs:1-200](file://rust/crates/server/src/auth/sso/saml.rs#L1-L200)
- [saml.rs:266-430](file://rust/crates/server/src/auth/sso/saml.rs#L266-L430)
- [saml.rs:431-670](file://rust/crates/server/src/auth/sso/saml.rs#L431-L670)

## Identity Resolution and User Provisioning
After extracting a normalized email, the unified flow performs:

1. Existing user lookup by email.
2. Workspace resolution from either:
   - Explicit `workspaceId`
   - Invitation hash
   - Workspace associated with the SSO identity provider
3. Invitation resolution:
   - Personal invite token plus existing user
   - Or open invitation for email
4. Signup guard:
   - When no workspace context exists, signup may be blocked unless multiple workspaces are enabled or workspace creation is limited to administrators.
   - If a server admin already exists, new users created during free signup receive server-admin privileges in the current implementation.
5. Workspaces:
   - Users without membership are invited or linked if allowed by public invitation settings, approved access domain, or explicit invitation.
   - Successful completion issues an SSO exchange token for frontend handoff.

```mermaid
flowchart TD
  Input["Email + workspace context"] --> Lookup["Find existing user"]
  Lookup --> HasWorkspace{"Has workspace context?"}
  HasWorkspace -->|No| SignupGuard["Check signup rules"]
  SignupGuard --> CreateUser{"User exists?"}
  CreateUser -->|No| Create["Create user with profile"]
  CreateUser -->|Yes| UseExisting["Use existing user"]
  HasWorkspace -->|Yes| Resolve["Resolve workspace by ID or invite"]
  Resolve --> LinkOrInvite["Link user or send invitation"]
  Create --> IssueToken["Issue SSO exchange token"]
  UseExisting --> IssueToken
  LinkOrInvite --> InviteCompletion["Return to verification/welcome"]
```

**Diagram sources**
- [flow.rs:312-435](file://rust/crates/server/src/auth/sso/flow.rs#L312-L435)
- [flow.rs:570-735](file://rust/crates/server/src/auth/sso/flow.rs#L570-L735)

**Section sources**
- [flow.rs:201-312](file://rust/crates/server/src/auth/sso/flow.rs#L201-L312)
- [flow.rs:312-435](file://rust/crates/server/src/auth/sso/flow.rs#L312-L435)
- [flow.rs:570-735](file://rust/crates/server/src/auth/sso/flow.rs#L570-L735)

## Session State Management
Nudge uses two distinct short-lived credential types during cross-domain flows:

| Credential | Storage | Purpose | Lifetime |
|---|---|---|---|
| Social/OIDC/SAML state key | Redis under namespace `engine:session:sso` | Correlates callback with initiation context such as workspace invite, locale, return path, PKCE verifier, and identity provider ID | 30 minutes |
| SSO exchange token | Database `appToken` table | Hand-off token exchanged by the frontend to complete token and session issuance | 5 minutes |

Security properties:
- Randomly generated state keys and exchange tokens.
- One-time use: Redis uses `GETDEL`, and the exchange token is deleted on successful consumption.
- Expiration validation for the exchange token.
- Strict callback validation: OIDC consumes the exact state entry, SAML validates relay state and asserts first-use semantics using Redis SETNX with TTL.

```mermaid
classDiagram
  class SocialSsoState {
    +workspace_invite_hash : String?
    +workspace_id : String?
    +billing_checkout_session_state : String?
    +action : String?
    +locale : String?
    +return_to_path : String?
    +oauth_retry_count : u32?
    +encode() : String
    +decode(raw) : Self
  }

  class OidcStatePayload {
    +identity_provider_id : String
    +code_verifier : String
    +workspace_invite_hash : String?
    +workspace_personal_invite_token : String?
  }

  class SamlRelayStatePayload {
    +identity_provider_id : String
    +workspace_invite_hash : String?
    +workspace_personal_invite_token : String?
  }

  class StateStore {
    +save_state(state, payload) : String
    +take_state(state, key) : Option~payload~
    +pkce_code_verifier() : String
    +pkce_code_challenge_s256(verifier) : String
    +sha256_hex(input) : String
    +generate_plain_exchange_token() : String
  }

  SocialSsoState <.. StateStore : stored in Redis
  OidcStatePayload <.. StateStore : stored in Redis
  SamlRelayStatePayload <.. StateStore : stored in Redis
```

**Diagram sources**
- [state_store.rs:12-52](file://rust/crates/server/src/auth/sso/state_store.rs#L12-L52)
- [state_store.rs:54-106](file://rust/crates/server/src/auth/sso/state_store.rs#L54-L106)
- [state_store.rs:136-200](file://rust/crates/server/src/auth/sso/state_store.rs#L136-L200)

**Section sources**
- [state_store.rs:1-200](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L200)

## Token, Session, and CSRF Security

### SSO Exchange Token
After provider login completes, Nudge stores a one-time `SSO_EXCHANGE_TOKEN` referencing the resolved user and authentication provider. The frontend exchanges this token over HTTPS for access and refresh tokens.

**Section sources**
- [flow.rs:60-120](file://rust/crates/server/src/auth/sso/flow.rs#L60-L120)
- [sso.rs:19-76](file://rust/crates/server/src/auth/sso.rs#L19-L76)

### Token Issuance
The exchange endpoint:
- Validates the request body contains `ssoExchangeToken`.
- Consumes the token exactly once.
- Issues a workspace-agnostic access token.
- Issues a refresh token marked workspace-agnostic.
- Records the authentication provider in token metadata.
- Issues server session cookies.

**Section sources**
- [sso.rs:28-76](file://rust/crates/server/src/auth/sso.rs#L28-L76)

### Session Cookies and Rotation
Sessions use:
- A secure host-prefixed cookie name by default, with alternative insecure names retained for backward compatibility.
- Hashed token storage format for persisted session identifiers.
- Origin validation to control whether cookies are issued for a given request.
- Session creation origin tagged as sign-in in the SSO flow.

```mermaid
flowchart TD
  Exchange["POST /auth/sso/exchange-token"] --> Validate["Validate ssoExchangeToken"]
  Validate --> Consume["Delete one-time token"]
  Consume --> IssueTokens["Issue workspace-agnostic access + refresh tokens"]
  IssueTokens --> CreateSession["Create server session"]
  CreateSession --> SetCookies["Set __Host-twenty-session cookie"]
  SetCookies --> Response["Return token JSON"]
```

**Diagram sources**
- [sso.rs:28-76](file://rust/crates/server/src/auth/sso.rs#L28-L76)
- [session.rs:21-39](file://rust/crates/server/src/auth/session.rs#L21-L39)

**Section sources**
- [session.rs:21-74](file://rust/crates/server/src/auth/session.rs#L21-L74)

### CSRF Protection
The CSRF middleware protects cookie-authenticated non-safe requests by validating request origin. Requests carrying a non-empty Bearer token are permitted to skip this check. Safe HTTP methods include GET, HEAD, and OPTIONS.

```mermaid
flowchart TD
  Request["Incoming request"] --> Safe{"Safe method?"}
  Safe -->|Yes| Allow["Allow request"]
  Safe -->|No| Bearer{"Has Bearer token?"}
  Bearer -->|Yes| Allow
  Bearer -->|No| SessionCookie{"Has session cookie?"}
  SessionCookie -->|No| Allow
  SessionCookie -->|Yes| Origin{"Origin allowed?"}
  Origin -->|Yes| Allow
  Origin -->|No| Deny["403 CSRF_ORIGIN_MISMATCH"]
```

**Diagram sources**
- [csrf.rs:9-46](file://rust/crates/server/src/auth/csrf.rs#L9-L46)

**Section sources**
- [csrf.rs:1-99](file://rust/crates/server/src/auth/csrf.rs#L1-L99)

## Environment Configuration
The SSO module reads configuration directly from process environment variables.

| Variable | Provider/Area | Description |
|---|---|---|
| `AUTH_GOOGLE_ENABLED` | Google | Enables or disables Google SSO |
| `AUTH_GOOGLE_CLIENT_ID` | Google | OAuth client identifier |
| `AUTH_GOOGLE_CLIENT_SECRET` | Google | OAuth client secret |
| `AUTH_GOOGLE_CALLBACK_URL` | Google | Registered redirect URI for Google OAuth |
| `AUTH_MICROSOFT_ENABLED` | Microsoft | Enables or disables Microsoft SSO |
| `AUTH_MICROSOFT_CLIENT_ID` | Microsoft | OAuth client identifier |
| `AUTH_MICROSOFT_CLIENT_SECRET` | Microsoft | OAuth client secret |
| `AUTH_MICROSOFT_CALLBACK_URL` | Microsoft | Registered redirect URI for Microsoft OAuth |
| `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS` | SAML | Currently required for the SAML callback to proceed; signature verification is not enforced |
| `IS_EMAIL_VERIFICATION_REQUIRED` | General | Controls domain-based approval flow behavior |
| `IS_MULTIWORKSPACE_ENABLED` | General | Controls whether new users may create workspaces outside server-admin limits |
| `IS_WORKSPACE_CREATION_LIMITED_TO_SERVER_ADMINS` | General | Restricts automatic workspace creation to server administrators when true |

Boolean detection treats `true` and `1` as enabled. Other variables are trimmed and empty-checked before use.

**Section sources**
- [config.rs:1-71](file://rust/crates/server/src/auth/sso/config.rs#L1-L71)

## Setup Guides

### Before You Begin
- Confirm the desired provider: Google, Microsoft, generic OpenID Connect, or SAML 2.0.
- Ensure the Nudge server has outbound network access to identity provider endpoints.
- Prepare the server’s public base URL because callbacks and metadata depend on it.
- Prepare workspace registration and identity provider records for OIDC and SAML, because they are looked up per workspace.

### Google SSO Setup
1. In Google Cloud Console, create an OAuth 2.0 client and enable the Gmail API scope.
2. Authorize the Nudge sign-in redirect endpoint in the Google client configuration.
3. Copy the client ID and secret to your deployment environment.
4. Enable Google SSO and set the required environment variables.
5. Verify the `/auth/google` redirect begins the flow.
6. After successful login, verify that the welcome or verification URL is reached and that the frontend can exchange the returned SSO exchange token.

Relevant validation points:
- Google requires `email_verified` in user info.
- Authorized scopes include `email` and `profile`.
- Redirect state carries workspace and locale context.

**Section sources**
- [google.rs:19-76](file://rust/crates/server/src/auth/sso/google.rs#L19-L76)
- [google.rs:118-156](file://rust/crates/server/src/auth/sso/google.rs#L118-L156)
- [config.rs:17-38](file://rust/crates/server/src/auth/sso/config.rs#L17-L38)

### Microsoft Identity SSO Setup
1. Register an application in Microsoft Entra ID.
2. Add the Microsoft sign-in redirect URI to the application.
3. Record the tenant-scoped common endpoint client ID and secret.
4. Enable Microsoft SSO and set the required environment variables.
5. Test the `/auth/microsoft` redirect chain.
6. Confirm that the Graph `/me` response includes `userPrincipalName`.

Notes:
- Microsoft uses `User.Read`.
- The email attribute comes from `userPrincipalName`.
- Retry context can be propagated through social state.

**Section sources**
- [microsoft.rs:24-74](file://rust/crates/server/src/auth/sso/microsoft.rs#L24-L74)
- [microsoft.rs:90-140](file://rust/crates/server/src/auth/sso/microsoft.rs#L90-L140)
- [config.rs:40-52](file://rust/crates/server/src/auth/sso/config.rs#L40-L52)

### Generic OpenID Connect Setup
1. Prepare an OIDC-compatible identity provider.
2. Configure a workspace-level identity provider record with:
   - `type = OIDC`
   - `issuer`
   - `clientID`
   - `clientSecret`
3. Ensure the provider supports PKCE, `openid email profile` scopes, and `RS256` signing.
4. Navigate to `/auth/oidc/login/{identityProviderId}`.
5. On callback, verify the discovery document matches the configured issuer and the JWT signature verifies against JWKS.

Operational notes:
- Discovery and JWKS responses are cached in process memory.
- Internal IPs and loopback issuers are blocked.
- Client authentication supports Basic or form-secret based on provider capability.

**Section sources**
- [oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120)
- [oidc.rs:289-440](file://rust/crates/server/src/auth/sso/oidc.rs#L289-L440)
- [oidc.rs:533-709](file://rust/crates/server/src/auth/sso/oidc.rs#L533-L709)

### SAML 2.0 Setup
1. Obtain the SAML identity provider SSO URL.
2. Configure a workspace-level SAML identity provider record with:
   - `type = SAML`
   - `ssoURL`
3. Publish Nudge’s SAML metadata at `/auth/saml/metadata/{identityProviderId}` and register it with the corporate IdP.
4. Ensure the IdP sends a SAML POST response to `/auth/saml/callback/{identityProviderId}`.
5. Because the current implementation intentionally requires unsigned SAML assertions, enable `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS=true` in your environment to allow sign-in.

Limitations:
- The implementation does not enforce IdP X.509 signature verification for SAML responses.
- Assertions are validated for bearer confirmation and validity windows but not digitally verified against IdP certificates.
- Each assertion ID is consumed once within its expiration window to prevent replay.

**Section sources**
- [saml.rs:266-350](file://rust/crates/server/src/auth/sso/saml.rs#L266-L350)
- [saml.rs:431-670](file://rust/crates/server/src/auth/sso/saml.rs#L431-L670)
- [config.rs:54-56](file://rust/crates/server/src/auth/sso/config.rs#L54-L56)

## Attribute Mapping, Role Assignment, and Group Synchronization

### Profile Attributes Mapped Today
| Provider | Email source | Given name | Family name |
|---|---|---|---|
| Google | `email` (from userinfo) | `given_name` | `family_name` |
| Microsoft | `userPrincipalName` | `givenName` | `surname` |
| OIDC | `email`, with fallback to `upn` | Not mapped by current profile extractor | Not mapped by current profile extractor |
| SAML | First matching `name=email` or `name=mail`, then `NameID` text | Not mapped | Not mapped |

The profile is normalized to lowercase before further identity resolution. For OIDC and SAML, only the email portion reaches the unified sign-in-up path; Google and Microsoft add first and last names where present.

**Section sources**
- [google.rs:21-47](file://rust/crates/server/src/auth/sso/google.rs#L21-L47)
- [microsoft.rs:14-43](file://rust/crates/server/src/auth/sso/microsoft.rs#L14-L43)
- [oidc.rs:644-670](file://rust/crates/server/src/auth/sso/oidc.rs#L644-L670)
- [saml.rs:213-259](file://rust/crates/server/src/auth/sso/saml.rs#L213-L259)
- [flow.rs:570-640](file://rust/crates/server/src/auth/sso/flow.rs#L570-L640)

### Role and Permission Implications
- Creating a new user during signup stores the extracted first and last name, marks the account email verified, stores locale, and assigns impersonation and full admin panel access flags according to whether another server administrator already exists.
- Workspace permissions themselves are managed separately and are not assigned solely by identity attributes. Current flow logic focuses on identity resolution, workspace membership, and invitation handling rather than role mapping from claims.
- There is no direct mapping from identity groups or roles into Nudge roles in the analyzed code paths.

```mermaid
flowchart TD
  IdPAttributes["IdP attributes"] --> Normalize["Normalize email and basic name fields"]
  Normalize --> UserProfile["Application profile"]
  UserProfile --> CreateUser["Create user record when missing"]
  CreateUser --> AdminCheck["Check existing server admin presence"]
  AdminCheck --> AssignAdmin["Grant admin flags when signup is first admin"]
  AssignAdmin --> WorkspacePath["Resolve workspace and membership"]
```

**Diagram sources**
- [flow.rs:436-512](file://rust/crates/server/src/auth/sso/flow.rs#L436-L512)

**Section sources**
- [flow.rs:436-512](file://rust/crates/server/src/auth/sso/flow.rs#L436-L512)

### Recommended Approach for Groups and Roles
Because the repository code does not map identity groups into application roles, administrators should treat identity attributes as identity input rather than authorization material. Typical enterprise approaches would be applied around Nudge’s existing permission layer:
- Map corporate group membership in an upstream provisioning system to Nudge workspace memberships or permission policies.
- Use server-admin status selectively when the organization trusts initial signup behavior, noting that first admin signup grants administrative flags in the current implementation.
- Avoid deriving sensitive permissions directly from untrusted SAML/OIDC claims.

[No sources needed since this section proposes operational guidance beyond literal code analysis]

## Troubleshooting Guide

### Google SSO Failures
| Symptom | Likely Cause | Action |
|---|---|---|
| Google says access denied | Invalid client credentials, redirect mismatch, or disabled OAuth consent | Verify `AUTH_GOOGLE_*` variables and authorized redirect URI |
| Email-not-verified error | Google user info lacks verified email | Have the user verify their Google account |
| Network timeout during token exchange | TLS, DNS, or proxy failure to Google domains | Verify server connectivity to `accounts.google.com`, `oauth2.googleapis.com`, and `www.googleapis.com` |

**Section sources**
- [google.rs:78-156](file://rust/crates/server/src/auth/sso/google.rs#L78-L156)

### Microsoft SSO Failures
| Symptom | Likely Cause | Action |
|---|---|---|
| Missing authorization code | Browser did not follow Microsoft redirect correctly | Check redirect URIs and state decoding |
| Graph user info fails | Access token scope or consent issue | Ensure `User.Read` and proper tenant configuration |
| Error redirect shows retry context | Microsoft may require reauthorization | Inspect `oauthRetryCount` in state and fix upstream consent |

**Section sources**
- [microsoft.rs:90-200](file://rust/crates/server/src/auth/sso/microsoft.rs#L90-L200)

### OIDC Discovery or JWKS Errors
| Symptom | Likely Cause | Action |
|---|---|---|
| Invalid issuer URL | Malformed issuer, non-HTTPS endpoint, or discovered issuer mismatch | Fix `issuer` and confirm discovery consistency |
| Invalid ID token | Algorithm mismatch, unknown key, expired token, wrong audience | Ensure RS256, correct client ID, and valid token lifetime |
| Internal IP issuer blocked | IdP issuer points to loopback or private address | Use a resolvable public or trusted endpoint |

**Section sources**
- [oidc.rs:121-200](file://rust/crates/server/src/auth/sso/oidc.rs#L121-L200)
- [oidc.rs:289-440](file://rust/crates/server/src/auth/sso/oidc.rs#L289-L440)
- [oidc.rs:533-709](file://rust/crates/server/src/auth/sso/oidc.rs#L533-L709)

### SAML Validation Issues
| Symptom | Likely Cause | Action |
|---|---|---|
| SAML signature verification unavailable | Signature verification is not enforced | Understand that this is a known limitation and consider upgrading or avoiding untrusted IdPs |
| Unverified assertions blocked by environment | Flag not enabled | Set `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS=true` if acceptable |
| Invalid state | Relay state missing, expired, or mismatched identity provider ID | Revalidate workspace invitation context and Redis availability |
| Assertion already used | Replay protection triggered by earlier submission | Resubmit login or wait until assertion TTL expires; investigate replay attempts |

**Section sources**
- [saml.rs:431-560](file://rust/crates/server/src/auth/sso/saml.rs#L431-L560)
- [config.rs:54-56](file://rust/crates/server/src/auth/sso/config.rs#L54-L56)

### DNS Resolution Problems
These problems generally appear during outbound HTTPS requests to identity providers:
- Google token/userinfo endpoints
- Microsoft authorize/token/graph endpoints
- OIDC discovery and JWKS endpoints
- Any corporate SAML IdP endpoint reachable through the IdP SSO URL

Diagnosis:
- Confirm the server hostname can resolve all identity provider hostnames.
- Verify that no firewall, proxy, or certificate authority pool blocks outbound HTTPS.
- For OIDC, ensure the issuer domain resolves consistently with the discovery document.

[No sources needed since this section provides general troubleshooting without analyzing specific lines]

### Session and Cookie Issues
| Symptom | Likely Cause | Action |
|---|---|---|
| Frontend cannot exchange SSO exchange token | Token expired or already consumed | Repeat login or check for replay misuse |
| CSRF mismatch on protected requests | Cross-origin request without expected origin or missing bearer | Ensure same-origin navigation or proper CORS and origin policy |
| No session cookie received | Origin denied or security policy prevents cookie | Verify request origin and server URL configuration |

**Section sources**
- [csrf.rs:9-46](file://rust/crates/server/src/auth/csrf.rs#L9-L46)
- [session.rs:21-74](file://rust/crates/server/src/auth/session.rs#L21-L74)

## Performance Characteristics
- External identity-provider calls use timeouts and a guarded HTTP client with network-policy enforcement.
- OIDC discovery documents and JWKS sets are cached in process memory with fixed TTLs to reduce repeated remote calls.
- State persistence for SSO flows uses Redis with short TTLs, minimizing storage size.
- SSO exchange tokens are one-time-use and quickly consumed by the frontend, limiting long-lived secret exposure.

Optimization considerations:
- Redis availability is required for SSO state and SAML assertion deduplication.
- Process memory cache reduces latency but does not share state across multiple server processes.
- Connection pool usage occurs when reading, creating, or updating users and workspace relationships.

**Section sources**
- [oidc.rs:102-160](file://rust/crates/server/src/auth/sso/oidc.rs#L102-L160)
- [state_store.rs:136-200](file://rust/crates/server/src/auth/sso/state_store.rs#L136-L200)

## Conclusion
Nudge’s SSO integration centers on a small number of secure primitives: randomized state, optional PKCE, one-time exchange tokens, workspace-aware identity resolution, and authenticated sessions. Providers differ mainly in how they issue authorization data and map profile fields. Google and Microsoft are ready-out-of-the-box via environment variables; OIDC supports generic providers through workspace identity provider records; SAML provides standard HTTP-POST binding with notable limitations around signature verification. Administrators must carefully manage environment flags, identity provider records, and workspace invitation controls, especially because some SAML pathways require explicitly permitting unsigned assertions.