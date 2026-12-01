# OAuth & SSO Providers

<cite>
**Referenced Files in This Document**
- [sso.rs](file://rust/crates/server/src/auth/sso.rs)
- [config.rs](file://rust/crates/server/src/auth/sso/config.rs)
- [flow.rs](file://rust/crates/server/src/auth/sso/flow.rs)
- [state_store.rs](file://rust/crates/server/src/auth/sso/state_store.rs)
- [google.rs](file://rust/crates/server/src/auth/sso/google.rs)
- [microsoft.rs](file://rust/crates/server/src/auth/sso/microsoft.rs)
- [oidc.rs](file://rust/crates/server/src/auth/sso/oidc.rs)
- [saml.rs](file://rust/crates/server/src/auth/sso/saml.rs)
- [KNOWN_ISSUES.md](file://rust/KNOWN_ISSUES.md)
- [auth/mod.rs](file://rust/crates/server/src/auth/mod.rs)
- [sso.inc.sh](file://rust/tools/e2e/sso.inc.sh)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Architecture Overview](#architecture-overview)
4. [Common Flows and State Management](#common-flows-and-state-management)
5. [Authorization Code Flow with Google and Microsoft Entra ID](#authorization-code-flow-with-google-and-microsoft-entra-id)
6. [Generic OpenID Connect Provider Integration](#generic-openid-connect-provider-integration)
7. [SAML Enterprise Identity Provider Integration](#saml-enterprise-identity-provider-integration)
8. [User Profile Mapping and Workspace Assignment](#user-profile-mapping-and-workspace-assignment)
9. [Configuration Reference](#configuration-reference)
10. [Security Considerations](#security-considerations)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Known Issues and Security Gate Status](#known-issues-and-security-gate-status)
13. [Conclusion](#conclusion)

## Introduction

Nudge’s Single Sign-On system provides a unified entry point for multiple authentication providers. The implementation centers on an Axum web server and is split between provider-specific handlers and shared flows that handle user lookup, workspace assignment, session issuance, and error redirection.

At runtime, client applications typically initiate authentication through a redirect flow. After the upstream provider authenticates the end user, Nudge maps the external identity to an internal user record, resolves or creates a workspace membership as required by the request, issues tokens, and redirects back to the frontend. A separate token-exchange endpoint allows already authenticated service-to-service flows or clients that received an SSO exchange token during sign-in to complete the session programmatically.

The supported integration patterns are:

| Provider family | Primary mechanism | Key security controls |
|---|---|---|
| Google OAuth 2.0 | Authorization code flow with Google userinfo | Callback configuration, email verification requirement, guarded HTTP client |
| Microsoft Entra ID (Azure AD) | Authorization code flow with Microsoft Graph | Callback configuration, common tenant, guarded HTTP client |
| Generic OpenID Connect | Discovery-driven authorization + PKCE + ID token verification | Issuer validation, HTTPS endpoints, JWKS key filtering, in-process cache TTL |
| SAML enterprise IdPs | Metadata generation, assertion parsing, optional signature verification gate | Assertion expiration, uniqueness, normalized email, optional signature acceptance flag |

## Project Structure

The SSO subsystem lives under the server crate’s authentication module. It exposes several route groups, one per provider family, plus shared configuration, state, and sign-in logic.

```mermaid
graph TB
    Router["Axum Router<br/>Provider Routes"] --> Google["Google OAuth Handler"]
    Router --> Microsoft["Microsoft Entra ID Handler"]
    Router --> OIDC["OpenID Connect Handler"]
    Router --> SAML["SAML Handler"]
    Router --> Exchange["SSO Token Exchange"]
    Google --> SharedFlow["Shared Sign-In Flow"]
    Microsoft --> SharedFlow
    OIDC --> SharedFlow
    SAML --> SharedFlow
    Exchange --> SessionLayer["Session and JWT Layer"]
    SharedFlow --> StateStore["Redis / App Token Store"]
    SharedFlow --> Database["Core Database"]
```

**Diagram sources**
- [sso.rs:89-136](file://rust/crates/server/src/auth/sso.rs#L89-L136)
- [auth/mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)

| File | Responsibility |
|---|---|
| `sso.rs` | Route registration, URL helpers, encoding helpers, and the token-exchange endpoint |
| `config.rs` | Environment-based flags and provider configuration values |
| `flow.rs` | Shared sign-in/up flow, workspace resolution, invitation handling, token lifecycle support |
| `state_store.rs` | Redis-backed OAuth/OIDC/SAML state, PKCE verifiers, exchange-token generation |
| `google.rs` | Google authorization URL building, token exchange, userinfo fetch, profile mapping |
| `microsoft.rs` | Microsoft Entra authorization URL building, token exchange, Graph user fetch |
| `oidc.rs` | OpenID Connect discovery, PKCE, ID token signing algorithm selection, generic callback |
- `saml.rs` | SAML response decoding, XML assertion parsing, metadata generation, relay state handling |

**Section sources**
- [auth/mod.rs:1-15](file://rust/crates/server/src/auth/mod.rs#L1-L15)
- [sso.rs:1-25](file://rust/crates/server/src/auth/sso.rs#L1-L25)

## Architecture Overview

The SSO subsystem is composed of three layers:

1. **Route layer**: Each provider defines `login` or `start` handlers that build an outbound authorization URL and redirect the user agent. Providers also define their callback handlers.
2. **Provider layer**: Each handler communicates with its upstream provider, exchanges the authorization code, validates provider-specific responses, and extracts a `SocialProfile`.
3. **Shared flow layer**: Common business logic determines whether to create a new user, join an existing workspace, accept an invitation, validate domain access, issue workspace-aware tokens, and set cookies.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Router as "SSO Router"
    participant Provider as "Provider Handler"
    participant Upstream as "Identity Provider"
    participant Flow as "Shared Flow"
    participant Frontend as "Frontend"
    
    Browser->>Router: GET /auth/google
    Router->>Provider: google::auth_start()
    Provider-->>Browser: 302 Redirect to provider authorize URL
    
    Upstream-->>Provider: Callback with authorization code
    Provider->>Provider: Exchange code for access token
    Provider->>Upstream: Fetch user profile
    Provider->>Flow: sign_in_up_with_social_sso(profile, state)
    Flow->>Flow: Lookup or create user<br/>Resolve workspace
    Flow-->>Provider: Welcome or verify redirect URL
    Provider-->>Browser: 302 Redirect to frontend
    
    Browser->>Frontend: Frontend requests token exchange
    Frontend->>Router: POST /auth/sso/exchange-token
    Router->>Flow: consume_sso_exchange_token()
    Flow-->>Router: Consumed token data
    Router-->>Frontend: Access token, refresh token, session cookies
```

**Diagram sources**
- [sso.rs:89-136](file://rust/crates/server/src/auth/sso.rs#L89-L136)
- [flow.rs:498-620](file://rust/crates/server/src/auth/sso/flow.rs#L498-L620)
- [google.rs:168-200](file://rust/crates/server/src/auth/sso/google.rs#L168-L200)
- [microsoft.rs:171-240](file://rust/crates/server/src/auth/sso/microsoft.rs#L171-L240)

The main responsibilities are:

- The router normalizes provider entry points into REST routes.
- Google and Microsoft providers follow a fixed authorization code flow.
- OIDC uses discovery and PKCE instead of hard-coded URLs.
- SAML builds SP metadata and parses an XML SAML response.
- All paths converge into shared workspace and sign-in logic.
- The token-exchange endpoint bridges out-of-band SSO authentication to an interactive Nudge session.

**Section sources**
- [sso.rs:1-25](file://rust/crates/server/src/auth/sso.rs#L1-L25)
- [sso.rs:89-136](file://rust/crates/server/src/auth/sso.rs#L89-L136)

## Common Flows and State Management

### Stateless Outbound Parameters

For Google and Microsoft, the authorization request includes JSON-encoded state that may carry workspace targeting information, locale, return path, billing checkout state, and an optional retry counter. There is no additional signed outbound nonce at the state level; security relies on requiring the upstream provider to deliver the same state value back on callback.

### OIDC and SAML State

OIDC stores a structured payload in Redis containing:

- Identity provider identifier
- PKCE code verifier
- Optional workspace invite hash
- Optional personal invite token

SAML stores similar invite-related data alongside the identity provider identifier. In both cases, the callback must consume the stored state before use.

### PKCE Support

OIDC uses PKCE with an S256 code challenge:

- A random code verifier is generated when starting login.
- The SHA-256 base64url-encoded challenge is sent in the authorization request.
- The same verifier is included in the token exchange.
- Invalid, missing, or unknown state is rejected before any network call to the provider’s token endpoint.

### SSO Exchange Tokens

During sign-in without an immediate workspace decision, the shared flow can issue an SSO exchange token. This short-lived, single-use token is hashed and stored in the core app token table. The frontend later posts it to `/auth/sso/exchange-token`, where Nudge:

1. Validates the plain token against its stored hash.
2. Verifies the token has not expired.
3. Reclaims the database row atomically.
4. Reads the associated user and auth provider.
5. Issues a workspace-agnostic access token.
6. Issues a refresh token for that token type.
7. Creates an interactive session cookie pair.

```mermaid
flowchart TD
    Start(["Start OAuth/SAML Login"]) --> BuildState["Build outbound state or relay state"]
    BuildState --> Persist["Persist OIDC/SAML state in Redis"]
    Persist --> Redirect["Redirect user to provider"]
    Redirect --> Callback["Callback from provider"]
    Callback --> ValidateState{"State present and valid?"}
    ValidateState -->|No| ErrorRedirect["Error redirect"]
    ValidateState -->|Yes| ResolveIdP["Resolve identity provider"]
    ResolveIdP --> Exchange["Exchange authorization code"]
    Exchange --> Profile["Map provider fields to social profile"]
    Profile --> SigninUp["Shared sign-in/workflow"]
    SigninUp --> Decision{"Workspace targeted?"}
    Decision -->|No| IssueExchange["Issue SSO exchange token"]
    IssueExchange --> Welcome["Welcome redirect"]
    Decision -->|Yes| WorkspaceFlow["Complete workspace sign-in up"]
    WorkspaceFlow --> Verify["Verify redirect"]
```

**Diagram sources**
- [state_store.rs:33-101](file://rust/crates/server/src/auth/sso/state_store.rs#L33-L101)
- [state_store.rs:124-168](file://rust/crates/server/src/auth/sso/state_store.rs#L124-L168)
- [flow.rs:100-194](file://rust/crates/server/src/auth/sso/flow.rs#L100-L194)
- [oidc.rs:441-496](file://rust/crates/server/src/auth/sso/oidc.rs#L441-L496)
- [saml.rs:396-461](file://rust/crates/server/src/auth/sso/saml.rs#L396-L461)

**Section sources**
- [state_store.rs:14-168](file://rust/crates/server/src/auth/sso/state_store.rs#L14-L168)
- [flow.rs:100-194](file://rust/crates/server/src/auth/sso/flow.rs#L100-L194)

## Authorization Code Flow with Google and Microsoft Entra ID

### Google OAuth

The Google flow starts by checking whether Google SSO is enabled through environment configuration. If disabled, the handler returns an error redirect rather than exposing the provider behavior.

On successful callback, the handler:

1. Parses incoming query parameters into `SocialSsoState`.
2. Exchanges the authorization code for an access token using the guarded HTTP client.
3. Calls Google’s userinfo endpoint.
4. Rejects users whose email is not marked verified.
5. Maps the Google profile to a social profile consisting of email and optional first/last name.
6. Delegates to the shared flow.

Key constants and behaviors include a ten-second timeout for HTTP exchanges, explicit error wrapping around non-successful responses, and scopes restricted to email and profile.

### Microsoft Entra ID (Azure AD)

Microsoft follows the same pattern but targets Microsoft Graph:

- The authorize endpoint is configured for the common tenant.
- The default scope is `User.Read`.
- The profile source is `/v1.0/me`.
- The email comes from `userPrincipalName`.
- First and last names come from `givenName` and `surname`.

Microsoft’s redirect handling carries the OAuth retry count through `SocialSsoState`, allowing the client to track retry attempts if needed.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant SSO as "SSO Router"
    participant Google as "Google Provider"
    participant Flow as "Shared Flow"
    participant Frontend as "Frontend"
    
    Client->>SSO: GET /auth/google
    SSO->>Google: Redirect to Google authorize URL
    Google-->>SSO: /auth/google/redirect?code=...&state=...
    SSO->>Google: POST token endpoint
    SSO->>Google: GET userinfo
    SSO->>Flow: sign_in_up_with_social_sso(profile)
    Flow-->>SSO: Welcome or verify redirect
    SSO-->>Client: 302 Redirect to frontend
```

**Diagram sources**
- [google.rs:15-105](file://rust/crates/server/src/auth/sso/google.rs#L15-L105)
- [google.rs:168-200](file://rust/crates/server/src/auth/sso/google.rs#L168-L200)
- [flow.rs:498-620](file://rust/crates/server/src/auth/sso/flow.rs#L498-L620)

### Google vs Microsoft Differences

| Aspect | Google | Microsoft Entra ID |
|---|---|---|
| Authorize endpoint | Hard-coded Google OAuth URL | Hard-coded common tenant endpoint |
| Token endpoint | Google OAuth token endpoint | Microsoft OAuth token endpoint |
| Profile source | Google userinfo endpoint | Microsoft Graph `/v1.0/me` |
| Default scope | `email profile` | `User.Read` |
| Email field | `email` | `userPrincipalName` |
| Name fields | `given_name`, `family_name` | `givenName`, `surname` |
| Verification check | Requires Google’s `email_verified` | No explicit Graph email-verified gate in the mapper |

**Section sources**
- [google.rs:15-167](file://rust/crates/server/src/auth/sso/google.rs#L15-L167)
- [microsoft.rs:15-170](file://rust/crates/server/src/auth/sso/microsoft.rs#L15-L170)
- [sso.inc.sh:13-41](file://rust/tools/e2e/sso.inc.sh#L13-L41)

## Generic OpenID Connect Provider Integration

The OIDC provider is designed for arbitrary providers that publish RFC-compliant discovery documents. Unlike Google and Microsoft, it does not require hard-coded authorize, token, or userinfo URLs.

### Discovery Phase

When login begins:

1. The handler loads an OIDC identity provider record.
2. It derives the `.well-known/openid-configuration` URL from the configured issuer.
3. It fetches the discovery document once and caches it per issuer for a configurable TTL.
4. It parses the document and validates that all exposed endpoints use `http://` or `https://`.

The implementation filters the returned signing algorithms and prefers `RS256` when available. Unsupported or unsigned algorithm sets are still allowed, but only if they contain at least one safe algorithm. This behavior should be treated carefully during production deployment because unsigned signatures are less protective.

### PKCE Flow

OIDC always uses PKCE with S256. The state payload contains the identity provider identifier and the generated code verifier. The callback validates state presence, reads the stored verifier, rejects errors from the provider, exchanges the code, and then verifies the returned ID token before proceeding.

### State Handling

Unlike Google/Microsoft’s embedded JSON state parameter, OIDC and SAML store a reference key in Redis. The actual payload is serialized to JSON and fetched via `GETDEL` so that replaying the same state key is impossible after consumption.

```mermaid
sequenceDiagram
    participant Frontend as "Frontend"
    participant OIDC as "OIDC Handler"
    participant Cache as "Discovery/JWKS Cache"
    participant IdP as "OIDC Provider"
    participant Flow as "Shared Flow"
    
    Frontend->>OIDC: GET /auth/oidc/login/{identityProviderId}
    OIDC->>Cache: Get cached discovery document
    alt Cache hit and not expired
        Cache-->>OIDC: Discovery document
    else Cache miss or expired
        OIDC->>IdP: GET .well-known/openid-configuration
        IdP-->>OIDC: Configuration
        OIDC->>Cache: Store discovery document
    end
    OIDC->>IdP: Redirect to authorization endpoint<br/>with PKCE S256
    IdP-->>OIDC: Callback with code and state
    OIDC->>OIDC: Verify state and PKCE verifier
    OIDC->>IdP: Exchange code with PKCE verifier
    OIDC->>IdP: Verify ID token signature using JWKS
    OIDC->>Flow: Process email and workspace context
    Flow-->>Frontend: Verify redirect
```

**Diagram sources**
- [oidc.rs:34-111](file://rust/crates/server/src/auth/sso/oidc.rs#L34-L111)
- [oidc.rs:441-548](file://rust/crates/server/src/auth/sso/oidc.rs#L441-L548)
- [oidc.rs:509-548](file://rust/crates/server/src/auth/sso/oidc.rs#L509-L548)

**Section sources**
- [oidc.rs:34-111](file://rust/crates/server/src/auth/sso/oidc.rs#L34-L111)
- [oidc.rs:441-548](file://rust/crates/server/src/auth/sso/oidc.rs#L441-L548)

## SAML Enterprise Identity Provider Integration

### Metadata Generation

The SAML handler provides a metadata endpoint per identity provider identifier. The endpoint builds an SP metadata document where:

- Entity ID is derived from the server URL and identity provider identifier.
- Assertions are expected to be signed.
- Asserting Party Service Location points at the provider-specific callback URL.

This lets an enterprise IdP generate a static configuration for each Nudge deployment.

### Authentication Request

SAML login begins by loading the configured identity provider, building an AuthnRequest XML element, deflating it, and base64-encoding it. The request is sent by redirecting the browser to the provider’s SSO URL with the encoded `SAMLRequest` parameter.

Optional workspace target data can be embedded in RelayState. When present, the handler stores a key-value pair in Redis keyed by `engine:session:sso`, then includes the key as `RelayState`.

### Response Processing

On callback:

1. The raw `SAMLResponse` form parameter is decoded from standard base64, including a fallback decoder that accepts variants sometimes produced by older or nonstandard libraries.
2. The string is parsed as UTF-8 and decomposed into an XML tree.
3. The `<Assertion>` element is extracted.
4. Subject confirmation method is validated against the SAML bearer confirmation method.
5. Assertion validity window is checked using `NotBefore` and `NotOnOrAfter`.
6. Assertion IDs are deduplicated through Redis to prevent replay.
7. Attributes are scanned for known name/email attributes.
8. The email is normalized before being passed to the shared SSO callback flow.

```mermaid
sequenceDiagram
    participant Frontend as "Frontend"
    participant SAML as "SAML Handler"
    participant IdP as "Enterprise SAML IdP"
    participant Redis as "Redis"
    participant Flow as "Shared Flow"
    
    Frontend->>SAML: GET /auth/saml/metadata/{providerId}
    SAML-->>Frontend: application/samlmetadata+xml
    
    Frontend->>SAML: GET /auth/saml/login/{providerId}?workspaceInviteHash=...
    SAML->>SAML: Build AuthnRequest XML
    SAML->>IdP: 302 Redirect to IdP SSO URL
    
    IdP-->>SAML: POST /auth/saml/callback/{providerId}<br/>SAMLResponse
    SAML->>SAML: Decode and parse XML
    SAML->>Redis: Mark assertion ID consumed
    SAML->>SAML: Extract email from assertion attributes
    SAML->>Flow: sso_idp_callback_redirect_url(email, context)
    Flow-->>Frontend: Verify redirect
```

**Diagram sources**
- [saml.rs:260-307](file://rust/crates/server/src/auth/sso/saml.rs#L260-L307)
- [saml.rs:323-461](file://rust/crates/server/src/auth/sso/saml.rs#L323-L461)
- [saml.rs:549-582](file://rust/crates/server/src/auth/sso/saml.rs#L549-L582)

### Attribute Extraction Strategy

The SAML attribute extraction logic iterates over `<Attribute>` elements under `<Subject><NameID>...</Subject>` or sibling attribute structures depending on the IdP output. The current extractor collects attributes by local name and searches for email-like attribute names. If no attribute yields an email, it falls back to extracting a `nameId` from the subject.

Important security note: the default SAML callback enforces an explicit configuration gate. Without enabling signature acceptance for unverified assertions, callbacks receive a forbidden error even if the response decodes successfully. This gate prevents deploying an IdP integration without verifying assertion signatures.

**Section sources**
- [saml.rs:149-260](file://rust/crates/server/src/auth/sso/saml.rs#L149-L260)
- [saml.rs:260-375](file://rust/crates/server/src/auth/sso/saml.rs#L260-L375)
- [saml.rs:377-541](file://rust/crates/server/src/auth/sso/saml.rs#L377-L541)
- [saml.rs:549-582](file://rust/crates/server/src/auth/sso/saml.rs#L549-L582)

## User Profile Mapping and Workspace Assignment

### Profile Mapping

All providers reduce their response to a normalized structure containing:

| Field | Google | Microsoft | OIDC | SAML |
|---|---|---|---|---|
| Email | Google userinfo `email` | Graph `userPrincipalName` | OIDC ID token claim mapping | SAML `Attribute` named after common email fields or fallback `NameID` |
| First name | Optional `given_name` | Optional `givenName` | ID token claim mapping | Not directly mapped by the current profile struct |
| Last name | Optional `family_name` | Optional `surname` | ID token claim mapping | Not directly mapped by the current profile struct |

Custom field mapping beyond email, first name, and last name is not currently exposed as a configuration surface in the analyzed files. To extend mapping, the provider mappers would need to return richer profile objects and the workflow would pass those fields through user creation.

### Sign-In or Sign-Up Without Workspace Targeting

If neither a workspace ID nor an invite hash is supplied, Nudge treats the flow as potentially creating a top-level user account:

1. Look up the existing user by lowercase email.
2. If new, check whether signup without workspace is allowed.
3. If allowed, create a user with locale defaulting to English unless supplied in state.
4. If no server admin exists yet, grant server-admin capability to the initial user.
5. Create a short-lived SSO exchange token.
6. Redirect the frontend to a welcome page carrying the token.

### Workspace-Aware Sign-In

When workspace targeting is present, Nudge resolves a workspace and applies stricter checks:

- Public invite links must be explicitly enabled.
- Existing password accounts must meet invitation and verification rules before joining via SSO.
- Uninvited users are denied.
- Invitations are invalidated after use.
- New users are created and linked to the resolved workspace.
- Workspace-login redirects carry a login token that the frontend consumes separately.

### Domain-Based Approval

There is an approved-access domain check that allows users whose email matches a workspace’s approved domain without a prior personal invitation. This supports enterprise scenarios where any email from the corporate domain can sign into workspaces governed by that domain.

```mermaid
flowchart TD
    Profile["Mapped social profile"] --> FindUser["Find user by email"]
    FindUser --> WorkspaceTarget{"Workspace targeted?"}
    WorkspaceTarget -->|No| SignupAllowed{"Signup allowed?"}
    SignupAllowed -->|No| BlockSignup["Block signup"]
    SignupAllowed -->|Yes| CreateTopLevel["Create top-level user"]
    CreateTopLevel --> ExchangeToken["Issue SSO exchange token"]
    ExchangeToken --> WelcomeRedirect["Welcome redirect"]
    WorkspaceTarget -->|Yes| ResolveWorkspace["Resolve by ID or invite hash"]
    ResolveWorkspace --> CheckAccess["Validate invited/domain/public link"]
    CheckAccess --> MemberCheck{"Existing user is member?"}
    MemberCheck -->|No and not invited| Forbidden["Deny access"]
    MemberCheck -->|Yes| AddMembership["Add membership if invited"]
    AddMembership --> LoginToken["Issue workspace login token"]
    LoginToken --> VerifyRedirect["Verify redirect"]
```

**Diagram sources**
- [flow.rs:419-496](file://rust/crates/server/src/auth/sso/flow.rs#L419-L496)
- [flow.rs:498-620](file://rust/crates/server/src/auth/sso/flow.rs#L498-L620)
- [flow.rs:690-850](file://rust/crates/server/src/auth/sso/flow.rs#L690-L850)

**Section sources**
- [google.rs:26-67](file://rust/crates/server/src/auth/sso/google.rs#L26-L67)
- [microsoft.rs:15-68](file://rust/crates/server/src/auth/sso/microsoft.rs#L15-L68)
- [flow.rs:419-850](file://rust/crates/server/src/auth/sso/flow.rs#L419-L850)

## Configuration Reference

### Google OAuth

Enable Google SSO and supply these values through environment variables:

| Variable | Required when enabled | Description |
|---|---:|---|
| `AUTH_GOOGLE_ENABLED` | Yes | Enable or disable Google SSO |
| `AUTH_GOOGLE_CLIENT_ID` | Yes | Google OAuth client ID |
| `AUTH_GOOGLE_CLIENT_SECRET` | Yes | Google OAuth client secret |
| `AUTH_GOOGLE_CALLBACK_URL` | Yes | Google OAuth callback URI registered in Google Cloud Console |

### Microsoft Entra ID

Enable Microsoft SSO and configure:

| Variable | Required when enabled | Description |
|---|---:|---|
| `AUTH_MICROSOFT_ENABLED` | Yes | Enable or disable Microsoft Entra ID SSO |
| `AUTH_MICROSOFT_CLIENT_ID` | Yes | Microsoft Entra ID application client ID |
| `AUTH_MICROSOFT_CLIENT_SECRET` | Yes | Microsoft Entra ID application client secret |
| `AUTH_MICROSOFT_CALLBACK_URL` | Yes | Microsoft Entra ID redirect URI |

### Generic OpenID Connect

OIDC configuration is loaded from the identity provider database records rather than environment variables in the analyzed provider file. Operators register an OIDC identity provider with:

- A UUID identifier used in routes.
- An issuer URL.
- A client ID.
- Any other fields required by the OIDC discovery and token exchange implementation.

Security-sensitive settings include choosing issuers that resolve to HTTPS endpoints, supporting secure id-token signing algorithms, and relying on JWKS verification.

### SAML

SAML metadata is served per registered identity provider. The operator configures the SAML provider’s trust boundary externally using Nudge’s published metadata endpoint and the callback URL generated by the routing layer.

Environment-controlled safety gates:

| Variable | Default | Behavior |
|---|---:|---|
| `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS` | False | Allows SAML callbacks without verified signatures only when explicitly set |
| `IS_EMAIL_VERIFICATION_REQUIRED` | None detected as boolean toggle | Used globally in SSO configuration |
| `IS_MULTIWORKSPACE_ENABLED` | None detected as boolean toggle | Controls multi-workspace behavior |
| `IS_WORKSPACE_CREATION_LIMITED_TO_SERVER_ADMINS` | Effective true unless explicitly false or zero | Prevents most users from creating workspaces outside of allowed conditions |

### Practical Examples

A typical Google integration requires:

- Registering a Google Cloud OAuth application.
- Adding the deployed `/auth/google` and `/auth/google/redirect` paths as authorized redirect URIs.
- Setting `AUTH_GOOGLE_ENABLED=true` and supplying client credentials.
- Ensuring the application returns the correct callback URL configured in Google Cloud.

A Microsoft Entra ID integration requires:

- Registering an application under the appropriate Microsoft tenant.
- Adding the deployed `/auth/microsoft` and `/auth/microsoft/redirect` redirect URIs.
- Enabling `AUTH_MICROSOFT_ENABLED=true`.
- Using scopes compatible with Microsoft Graph user access, since the handler requests `User.Read`.

An OIDC integration requires:

- Registering a client with the target OpenID Connect provider.
- Configuring the provider issuer and client ID through the server’s identity provider model.
- Directing users to `/auth/oidc/login/{identityProviderId}`.

A SAML integration requires:

- Pointing the enterprise IdP at the metadata endpoint `/auth/saml/metadata/{identityProviderId}`.
- Accepting the assertion consumer service URL as `/auth/saml/callback/{identityProviderId}`.
- Either configuring the IdP to sign assertions and verifying them in Nudge, or temporarily accepting unverified assertions for testing while explicitly documenting the risk.

**Section sources**
- [config.rs:11-71](file://rust/crates/server/src/auth/sso/config.rs#L11-L71)
- [oidc.rs:89-162](file://rust/crates/server/src/auth/sso/oidc.rs#L89-L162)
- [saml.rs:260-375](file://rust/crates/server/src/auth/sso/saml.rs#L260-L375)
- [sso.inc.sh:43-117](file://rust/tools/e2e/sso.inc.sh#L43-L117)

## Security Considerations

### Redirect URI Validation

OAuth handlers depend on proper upstream registration. Google and Microsoft send the same state value back to the callback. If a third party submits a different callback or manipulates the state, the resulting error path generally results in an error redirect rather than completing authentication.

The Google mapper additionally rejects users whose email is not verified by the provider. Microsoft does not apply an equivalent built-in verified-email check in the provided mapper, so organizations should rely on Entra ID policy and workspace-domain approvals where appropriate.

### State Parameter Verification

- **Google and Microsoft**: The state parameter holds an encoded `SocialSsoState` object. Its presence and round-tripped values are assumed to bind workspace targeting and frontend navigation.
- **OIDC**: The callback consumes Redis state with `GETDEL`, rejecting missing, empty, unknown, or malformed state before exchanging tokens.
- **SAML**: RelayState is optional but strongly recommended. If present, it must match the identity provider identifier used to start the request; otherwise the callback fails.

### SSO Exchange Token Security

Exchange tokens are:

- Randomly generated at 32 hex bytes.
- Stored as SHA-256 hashes.
- Limited to five minutes.
- Atomically deleted on consumption.
- Scoped by auth provider in the token context.
- Single-use; reusing an exchanged token yields an invalid-input error.

### OIDC ID Token and JWKS Security

OIDC:

- Restricts issuer discovery to HTTP or HTTPS schemes.
- Requires discovered endpoints to use HTTP or HTTPS.
- Caches discovery and JWKS results for a limited time.
- Prefers `RS256`.
- Parses only RSA keys with explicit modulus and exponent.
- Rejects keys with incompatible usage when possible.

Operators should ensure their OIDC providers advertise secure signing algorithms and rotate keys through normal JWKS rotation.

### SAML Signature and Replay Security

SAML:

- By default, rejects callbacks unless signature verification is explicitly relaxed.
- Decodes both padded and unpadded base64 variants.
- Validates assertion existence, bearer confirmation, and validity window.
- Stores consumed assertion IDs in Redis with TTL equal to the assertion’s remaining validity.
- Rejects duplicate assertion IDs within that TTL.

### Certificate Management for SAML

In environments where Nudge would independently verify SAML assertion signatures, operators must manage IdP X.509 certificates and trust anchors. The analyzed implementation introduces a strong signature acceptance gate and consumes assertion uniqueness from Redis, which indicates that production SAML integrations should favor signed assertions and IdP-signed responses rather than relying on `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS=true`.

**Section sources**
- [state_store.rs:10-168](file://rust/crates/server/src/auth/sso/state_store.rs#L10-L168)
- [flow.rs:100-194](file://rust/crates/server/src/auth/sso/flow.rs#L100-L194)
- [oidc.rs:89-162](file://rust/crates/server/src/auth/sso/oidc.rs#L89-L162)
- [saml.rs:549-582](file://rust/crates/server/src/auth/sso/saml.rs#L549-L582)

## Troubleshooting Guide

### Google OAuth

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Redirect mentions Google auth is not enabled | `AUTH_GOOGLE_ENABLED` is missing or false | Enable Google SSO in environment configuration |
| Callback shows access denied | Google returned an error or failed userinfo call | Inspect the upstream access-denied message and review Google API permissions |
| User cannot sign in due to email verification | Google reports email as not verified | Ensure the Google account has a verified primary email |
| Callback URL mismatch | Developer console redirect URI differs from deployed URL | Align the backend callback URL with Google’s registered URI |

**Section sources**
- [google.rs:15-167](file://rust/crates/server/src/auth/sso/google.rs#L15-L167)
- [sso.inc.sh:13-41](file://rust/tools/e2e/sso.inc.sh#L13-L41)

### Microsoft Entra ID

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Redirect mentions Microsoft auth is not enabled | `AUTH_MICROSOFT_ENABLED` is disabled | Enable the feature flag |
| Missing authorization code on callback | Browser or proxy removed the authorization code parameter | Verify the redirect chain preserves the code parameter |
| Graph user principal name is missing | Application lacks permission to read `userPrincipalName` | Grant the appropriate Microsoft Graph user-scoped permission and consent |
| Unexpected email address | `userPrincipalName` differs from display email | Treat `userPrincipalName` as the authoritative identifier in this handler |

**Section sources**
- [microsoft.rs:15-170](file://rust/crates/server/src/auth/sso/microsoft.rs#L15-L170)
- [sso.inc.sh:43-53](file://rust/tools/e2e/sso.inc.sh#L43-L53)

### OpenID Connect

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Unknown or malformed identity provider | Invalid or unsupported UUID in `/auth/oidc/login/{id}` | Use a registered OIDC identity provider identifier |
| Invalid state | Missing, consumed, or unknown Redis state | Clear stale browser state and restart the login flow |
| Invalid issuer | Issuer URL produces invalid discovery endpoint | Ensure issuer is a valid HTTP(S) authority pointing at a real OpenID Connect server |
| Endpoint URL error | Discovered endpoint is not HTTP(S) or the discovery document is malformed | Fix the provider configuration or allowlist trusted issuers |

**Section sources**
- [oidc.rs:89-162](file://rust/crates/server/src/auth/sso/oidc.rs#L89-L162)
- [oidc.rs:441-548](file://rust/crates/server/src/auth/sso/oidc.rs#L441-L548)
- [sso.inc.sh:55-73](file://rust/tools/e2e/sso.inc.sh#L55-L73)

### SAML

| Symptom | Likely Cause | Resolution |
|---|---|---|
| SAML callback blocked by signature gate | Signature verification is disabled for the deployment | Configure the IdP to sign assertions and enable signature verification instead of accepting unverified assertions |
| Invalid SAML response decode failure | Base64 or UTF-8 transformation failed | Confirm the IdP sends a properly encoded `SAMLResponse` |
| Empty or unbalanced SAML response | Invalid XML response | Inspect the IdP’s response and adjust the SAML configuration |
| Assertion expired | Current time exceeded assertion `NotOnOrAfter` | Ensure clocks are synchronized and the IdP issues short-valid assertions |
| SAML assertion has already been used | Assertion ID was previously consumed in Redis | Confirm the IdP did not replay the same assertion; fix clock skew or replay prevention failures |

**Section sources**
- [saml.rs:149-260](file://rust/crates/server/src/auth/sso/saml.rs#L149-L260)
- [saml.rs:377-582](file://rust/crates/server/src/auth/sso/saml.rs#L377-L582)
- [sso.inc.sh:75-108](file://rust/tools/e2e/sso.inc.sh#L75-L108)

### Workspace Access Problems

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Sign-up without workspace is disabled | Multi-workspace mode is off or creation is limited to admins | Review workspace policies and either provision the server admin or update environment flags |
| Public invite link is disabled | Workspace public invite link feature is disabled | Enable public invites or use a personal invitation |
| User does not have workspace access | User is neither invited nor a member, and domain approval did not apply | Send a personal invitation or add domain-based approved access |
| Invitation reuse fails | Invitation was already invalidated after completion | Send a new invitation |

**Section sources**
- [flow.rs:419-496](file://rust/crates/server/src/auth/sso/flow.rs#L419-L496)
- [flow.rs:690-850](file://rust/crates/server/src/auth/sso/flow.rs#L690-L850)

## Known Issues and Security Gate Status

### Dependency Security Gate Status

As recorded in the repository’s known issues, `cargo audit` currently reports five open advisories across SSO-related dependencies:

| Advisory package | Version | Notes |
|---|---:|---|
| `crypto-bigint` | 0.5.5 | Open advisory tracked in `cargo audit` |
| `libsqlite3-sys` | 0.30.1 | Open advisory tracked in `cargo audit` |
| `quick-xml` | 0.37.5 | Two separate advisories apply |
| `rsa` | 0.9.10 | Open advisory tracked in `cargo audit` |

A dedicated dependency-security branch is in progress to address these issues. Until `cargo audit` reports zero vulnerabilities, the repository must not be described as having a production-ready dependency security gate for SSO or other server components.

Practical guidance before production use:

- Run `cargo audit` locally and in CI before promoting changes involving Rust dependency updates.
- Do not release production artifacts claiming security compliance solely because the SSO handlers themselves perform correct state, token, signature, and redirect validation.
- Track the dependency-security branch referenced in the known issues until the five advisories are resolved.
- Revalidate provider-specific integration test coverage after updating cryptographic or XML-processing dependencies.
- Treat SSO as fully gated until the overall dependency-audit status is explicitly documented as clean.

These entries do not indicate that any specific provider integration bypasses its own security controls; they document the underlying dependency audit gap that blocks a full production security claim.

**Section sources**
- [KNOWN_ISSUES.md:4-9](file://rust/KNOWN_ISSUES.md#L4-L9)

## Conclusion

Nudge’s SSO subsystem separates provider concerns from shared user and workspace policy. Google and Microsoft provide fast, well-known OAuth flows. OIDC adds extensibility through discovery and PKCE. SAML provides enterprise-grade identity federation with metadata, assertion processing, replay protection, and a strong signature-verification gate.

For reliable integrations:

- Register exact callback URLs in each provider.
- Keep OIDC issuers scoped to trusted HTTPS endpoints.
- Prefer signed SAML assertions in production.
- Avoid enabling unverified SAML assertion acceptance except during controlled testing.
- Control workspace creation and sign-up behavior through environment flags.
- Use approved domains, invitations, and public invite settings to govern workspace assignment.
- Treat SSO exchange tokens as short-lived, single-use credentials that bridge SSO authentication into a full Nudge session.
- Do not claim a production security gate for SSO or the broader server while `cargo audit` reports the documented dependency advisories.