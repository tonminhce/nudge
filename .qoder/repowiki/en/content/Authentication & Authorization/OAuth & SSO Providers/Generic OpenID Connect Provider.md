# Generic OpenID Connect Provider

<cite>
**Referenced Files in This Document **
- [README.md](file://README.md)
- [config.rs](file://rust/crates/core/src/config.rs)
- [oidc.rs](file://rust/crates/server/src/auth/sso/oidc.rs)
- [sso.rs](file://rust/crates/server/src/auth/sso.rs)
- [flow.rs](file://rust/crates/server/src/auth/sso/flow.rs)
- [state_store.rs](file://rust/crates/server/src/auth/sso/state_store.rs)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Generic OIDC Provider Configuration](#generic-oidc-provider-configuration)
6. [OIDC Discovery and Endpoint Validation](#oidc-discovery-and-endpoint-validation)
7. [PKCE Flow for Mobile and Deep-Link Scenarios](#pkce-flow-for-mobile-and-deep-link-scenarios)
8. [JWT Signature and Issuer Validation](#jwt-signature-and-issuer-validation)
9. [Claim Resolution and Attribute Mapping](#claim-resolution-and-attribute-mapping)
10. [Provider Examples](#provider-examples)
11. [Troubleshooting Common OIDC Issues](#troubleshooting-common-oidc-issues)
12. [Limitations and Missing Features](#limitations-and-missing-features)
13. [Performance Characteristics](#performance-characteristics)
14. [Security Checklist](#security-checklist)
15. [Conclusion](#conclusion)

## Introduction

Nudge supports standard OpenID Connect authentication through an extensible identity provider model. Beyond the built-in Google and Microsoft integrations, administrators can register any OIDC-compliant identity provider by configuring its issuer URL, client credentials, and required endpoints.

This document explains how Nudge consumes OIDC discovery documents, validates ID tokens, processes authorization codes with PKCE, retrieves user information, and resolves a minimal set of attributes from non-standard providers. It focuses on the provider-side configuration rather than frontend customization: Nudge expects a standard OIDC server to perform user consent, enforce provider-side identity policies, and return standardized token payloads.

The generic OIDC flow is implemented in the Nudge Rust server. The integration layer discovers endpoints at runtime, caches discovery metadata, validates JWT signatures using JWKS keys, and uses those claims to locate or create users. Claim extraction itself is intentionally conservative because different providers publish different attribute names.

**Section sources**
- [README.md:81-95](file://README.md#L81-L95)
- [README.md:102-112](file://README.md#L102-L112)
- [oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120)

## Project Structure

Nudge’s OpenID Connect implementation lives under the authentication subsystem of the server crate. The relevant files are:

| File | Responsibility |
|---|---|
| `sso.rs` | HTTP route registration for OIDC login, callback, and SSO token exchange |
| `oidc.rs` | Core OIDC logic: discovery, PKCE, token exchange, userinfo retrieval, and ID token verification |
| `state_store.rs` | Session state storage for OIDC state, PKCE code verifier, and invite context |
| `flow.rs` | Shared SSO flows, redirect construction, workspace invite handling, and token exchange |
| `config.rs` | Environment-driven application configuration used during callback redirects |

```mermaid
graph TB
    Client["Browser"] --> Router["Nudge Auth Router"]
    Router --> OidcLogin["OIDC Login Handler"]
    Router --> OidcCallback["OIDC Callback Handler"]
    Router --> ExchangeToken["SSO Token Exchange"]

    OidcLogin --> IdpMetadata["PostgreSQL: Identity Provider Record"]
    OidcLogin --> Discovery["OIDC Discovery Cache"]
    OidcLogin --> StateStore["Redis: Session State + PKCE Verifier"]
    OidcLogin --> AuthorizationEndpoint["OIDC Authorization Endpoint"]

    OidcCallback --> TokenExchange["OIDC Token Endpoint"]
    OidcCallback --> JwksCache["JWKS Cache"]
    OidcCallback --> UserInfo["OIDC Userinfo Endpoint"]
    UserInfo --> WorkflowRedirect["SSO Workflow Redirect"]
```

**Diagram sources**
- [sso.rs:114-136](file://rust/crates/server/src/auth/sso.rs#L114-L136)
- [oidc.rs:300-700](file://rust/crates/server/src/auth/sso/oidc.rs#L300-L700)
- [state_store.rs:1-120](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L120)

**Section sources**
- [sso.rs:99-136](file://rust/crates/server/src/auth/sso.rs#L99-L136)
- [oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120)

## Core Components

### OIDC Route Surface

Nudge exposes two primary OIDC routes:

| Route | Method | Purpose |
|---|---|---|
| `/auth/oidc/login/{identityProviderId}` | GET | Begins OIDC authorization with the configured provider |
| `/auth/oidc/callback` | GET | Receives the authorization code and exchanges it for tokens |
| `/auth/sso/exchange-token` | POST | Finalizes the SSO flow after frontend processing |

The generic OIDC flow differs from Google and Microsoft paths but converges into the same shared SSO exchange token pipeline. Administrators configure identity providers externally; Nudge selects them by their database UUID rather than a human-readable name.

**Section sources**
- [sso.rs:99-136](file://rust/crates/server/src/auth/sso.rs#L99-L136)

### Identity Provider Persistence

Identity provider settings are not environment variables for the generic OIDC path. Instead, Nudge reads the following columns from the `workspaceSSOIdentityProvider` table when the provider type is `OIDC`:

| Column | Role |
|---|---|
| `id` | Identity provider record identifier selected via the login route |
| `issuer` | Base OIDC issuer URL that points to the discovery document |
| `clientID` | Client identifier sent in the authorization request |
| `clientSecret` | Client secret used during the token endpoint exchange |
| `type` | Must be `OIDC` for the generic OIDC flow |

If the record does not exist or has a type other than `OIDC`, Nudge treats it as “identity provider not found.” There is no dynamic client registration endpoint exposed by Nudge. Client creation and discovery configuration must be performed through your deployment tooling or the database/metadata administration surface described elsewhere in the project documentation.

**Section sources**
- [oidc.rs:364-400](file://rust/crates/server/src/auth/sso/oidc.rs#L364-L400)

### Session State Storage

OIDC session data is stored in Redis with a fixed lifetime. Each state entry stores:

| Field | Description |
|---|---|
| `identityProviderId` | UUID identifying the registered identity provider |
| `codeVerifier` | PKCE code verifier used to protect the authorization request |
| `workspaceInviteHash` | Optional invite context propagated through the OIDC flow |
| `workspacePersonalInviteToken` | Optional personal invite token propagated through the OIDC flow |

State keys are single-use: once consumed during callback processing, they are deleted. State TTL is 30 minutes, which is long enough to tolerate slow browser navigation but short enough to discourage replay abuse without requiring explicit logout coordination.

**Section sources**
- [state_store.rs:1-80](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L80)
- [state_store.rs:200-260](file://rust/crates/server/src/auth/sso/state_store.rs#L200-L260)

## Architecture Overview

The OIDC integration follows the Authorization Code flow with PKCE. Nudge acts as an OAuth/OIDC client and delegates user identity management entirely to the upstream provider.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Nudge as "Nudge Server"
    participant IdP as "OIDC Identity Provider"
    participant Postgres as "PostgreSQL"
    participant Redis as "Redis"

    Browser->>Nudge: GET /auth/oidc/login/{id}
    Nudge->>Postgres: Load OIDC identity provider record
    Nudge->>IdP: GET /.well-known/openid-configuration
    IdP-->>Nudge: Discovery document
    Nuke->>Redis: Save session state + PKCE verifier
    Nudge->>Browser: 302 redirect to Authorization endpoint

    Browser->>IdP: Complete sign-in
    IdP->>Browser: 302 to /auth/oidc/callback with code and state

    Browser->>Nudge: GET /auth/oidc/callback
    Nudge->>Redis: Get and delete saved state
    Nudge->>IdP: POST token endpoint with code and PKCE
    IdP-->>Nudge: id_token + access_token
    Nudge->>IdP: GET userinfo with access_token
    IdP-->>Nudge: Email and optional user attributes
    Nudge->>Nudge: Verify ID token signature and claims
    Nudge->>Browser: 302 redirect into Nudge workflow
```

**Diagram sources**
- [oidc.rs:400-700](file://rust/crates/server/src/auth/sso/oidc.rs#L400-L700)
- [state_store.rs:180-260](file://rust/crates/server/src/auth/sso/state_store.rs#L180-L260)

**Section sources**
- [oidc.rs:400-700](file://rust/crates/server/src/auth/sso/oidc.rs#L400-L700)
- [flow.rs:1-80](file://rust/crates/server/src/auth/sso/flow.rs#L1-L80)

## Generic OIDC Provider Configuration

### Prerequisites

Before configuring a generic provider:

1. Ensure Postgres and Redis are running.
2. Ensure you have administrative access to create or inspect identity provider records.
3. Create a client application in your identity provider’s admin console.
4. Configure the client callback URL to Nudge’s server URL followed by `/auth/oidc/callback`.
5. Store the provider’s issuer URL, client ID, and client secret.
6. Create an OIDC-type identity provider record with the provider’s UUID, issuer, client ID, and client secret.

### Required Identity Provider Record Fields

| Field | Required Value | Notes |
|---|---|---|
| `type` | `OIDC` | Selects the generic OIDC handler instead of SAML |
| `issuer` | Full HTTPS issuer URL | Used to resolve discovery endpoints |
| `clientID` | String provided by your OIDC provider | Sent as `client_id` |
| `clientSecret` | String provided by your OIDC provider | Sent with token exchange |
| `id` | UUID | Selected by the login route |

There is no separate realm field in this implementation. Realm configuration is expressed indirectly through the issuer URL itself. For example, Keycloak-style realms are part of the issuer path rather than an extra Nudge configuration property.

**Section sources**
- [oidc.rs:364-400](file://rust/crates/server/src/auth/sso/oidc.rs#L364-L400)

### Supported Standard OIDC Parameters

Nudge reads these fields from the OIDC discovery document returned by the provider’s `.well-known/openid-configuration`:

| Parameter | Purpose |
|---|---|
| `issuer` | Validates that the discovered base issuer matches the configured issuer |
| `authorization_endpoint` | Where the browser is redirected to begin authorization |
| `token_endpoint` | Where Nudge exchanges the authorization code for tokens |
| `userinfo_endpoint` | Where Nudge fetches user attributes after successful token exchange |
| `jwks_uri` | Where Nudge loads RSA public keys for ID token signature verification |
| `id_token_signing_alg_values_supported` | Determines the preferred ID token signing algorithm |
| `token_endpoint_auth_methods_supported` | Controls whether Nudge sends the client secret as HTTP Basic or form parameter |

Discovery endpoint responses are cached in memory for 600 seconds. JWKS responses are also cached for 600 seconds. These TTL values reduce repeated network requests during normal operation but do not persist across process restarts.

**Section sources**
- [oidc.rs:28-95](file://rust/crates/server/src/auth/sso/oidc.rs#L28-L95)
- [oidc.rs:120-260](file://rust/crates/server/src/auth/sso/oidc.rs#L120-L260)

## OIDC Discovery and Endpoint Validation

### Well-Known Discovery URL Generation

Nudge derives the discovery URL from the configured issuer by appending `.well-known/openid-configuration`. If the issuer includes a path such as a realm, the discovery URL preserves that prefix.

| Issuer Input | Resolved Discovery URL |
|---|---|
| `https://idp.example.com` | `https://idp.example.com/.well-known/openid-configuration` |
| `https://idp.example.com/` | `https://idp.example.com/.well-known/openid-configuration` |
| `https://idp.example.com/realms/myrealm` | `https://idp.example.com/realms/myrealm/.well-known/openid-configuration` |
| `ftp://...` | Rejected |
| `https://` | Rejected |

### Discovery Validation Rules

After retrieving the discovery document, Nudge validates:

1. The response is valid JSON.
2. The issuer, authorization, token, userinfo, and JWKS endpoints use `http://` or `https://`.
3. The issuer inside the discovery document matches the configured issuer exactly.
4. The discovery endpoint is not blocked by internal IP restrictions enforced by the secure HTTP client.

If validation fails, Nudge returns an `INVALID_ISSUER_URL` error. This prevents misconfigured issuers and mitigates basic SSRF-related discovery abuse.

```mermaid
flowchart TD
    Start(["Start Generic OIDC Login"]) --> ResolveUrl["Resolve discovery URL from issuer"]
    ResolveUrl --> CheckScheme["Reject non-http/https issuers"]
    CheckScheme --> FetchDiscovery["GET discovery document"]
    FetchDiscovery --> ParseJson["Parse JSON discovery document"]
    ParseJson --> ValidateEndpoints["Validate endpoint prefixes"]
    ValidateEndpoints --> MatchIssuer{"Discovered issuer equals configured issuer?"}
    MatchIssuer -->|No| Error["INVALID_ISSUER_URL"]
    MatchIssuer -->|Yes| Success["Use discovery endpoints"]
    Error --> End(["End"])
    Success --> End
```

**Diagram sources**
- [oidc.rs:60-95](file://rust/crates/server/src/auth/sso/oidc.rs#L60-L95)
- [oidc.rs:200-260](file://rust/crates/server/src/auth/sso/oidc.rs#L200-L260)

### Internal Network Protection

Tests confirm that private or loopback addresses are rejected by the underlying secure HTTP client during discovery, JWKS retrieval, and userinfo calls. This behavior matters because some development environments advertise local endpoints that should not be contacted by a server-side worker process.

**Section sources**
- [oidc.rs:60-95](file://rust/crates/server/src/auth/sso/oidc.rs#L60-L95)
- [oidc.rs:701-760](file://rust/crates/server/src/auth/sso/oidc.rs#L701-L760)

## PKCE Flow for Mobile and Deep-Link Scenarios

### PKCE Behavior

Nudge always uses Proof Key for Code Exchange (`S256`). During login, it generates a random code verifier and derives the corresponding challenge. The authorization request includes both the challenge and `code_challenge_method=S256`. When the provider redirects back with an authorization code, Nudge presents the original verifier when exchanging the code for tokens.

| Phase | What Is Sent |
|---|---|
| Login initiation | `response_type=code`, scope, client ID, redirect URI, state, PKCE challenge |
| Callback token exchange | Grant type, authorization code, redirect URI, client ID, PKCE verifier, client credentials |

### Security Implications

PKCE protects against authorization-code interception attacks and is suitable for mobile applications, native apps, single-page applications, and deep-link flows where the redirect target may be controlled by a web app rather than a confidential backend-only service.

However, note that Nudge still transmits the authorization code over the browser’s normal redirect chain. Secure setup therefore requires:

- HTTPS everywhere, including Nudge’s public-facing URL and the provider’s domains.
- A correctly configured provider callback URL.
- No logging of query parameters containing codes or state.
- A sufficiently large nonce or state entropy source, which Nudge provides via cryptographically safe state generation and PKCE verifier generation.

```mermaid
sequenceDiagram
    participant App as "Caller"
    participant Nudge as "Nudge Server"
    participant Redis as "Redis"
    participant Browser as "Browser"
    participant IdP as "OIDC Provider"

    App->>Nudge: Request OIDC login
    Nudge->>Nudge: Generate PKCE code verifier
    Nudge->>Redis: Persist state with verifier
    Nudge->>Browser: Redirect to provider with PKCE challenge

    Browser->>IdP: Complete sign-in

    IdP->>Browser: Redirect to /auth/oidc/callback?code&state

    Browser->>Nudge: Return to callback
    Nudge->>Redis: Retrieve and consume state
    Nudge->>IdP: Exchange code + PKCE verifier for tokens
```

**Diagram sources**
- [oidc.rs:400-700](file://rust/crates/server/src/auth/sso/oidc.rs#L400-L700)
- [state_store.rs:140-260](file://rust/crates/server/src/auth/sso/state_store.rs#L140-L260)

**Section sources**
- [oidc.rs:400-700](file://rust/crates/server/src/auth/sso/oidc.rs#L400-L700)
- [state_store.rs:140-200](file://rust/crates/server/src/auth/sso/state_store.rs#L140-L200)

## JWT Signature and Issuer Validation

### Algorithm Selection

For ID token signature verification, Nudge prefers `RS256`. It filters out `none` from the advertised algorithm list and falls back to the first remaining supported algorithm if `RS256` is absent. Only `RSA` keys are accepted from the JWKS. EC keys and encryption-only keys are ignored.

| Situation | Result |
|---|---|
| Provider advertises `RS256` | Use `RS256` |
| Provider only advertises `ES256` or another non-`none` algorithm | Fall back to that algorithm |
| Provider only advertises `none` | Algorithm resolution fails |
| ID token header algorithm does not match expected | Verification fails |

The implementation includes explicit enforcement that ID tokens must use `RS256`; tokens with another algorithm will be rejected even if algorithm selection succeeded earlier.

### Signature Verification

Nudge performs full cryptographic verification:

1. Decode the three-part JWT.
2. Validate the header contains the expected algorithm.
3. Resolve the key by `kid`; if missing, accept a JWKS with exactly one matching RSA signing key.
4. Decode the modulus and exponent from base64url.
5. Construct the RSA public key.
6. Verify the RSASSA-PKCS1-v1_5 signature over the header.payload portion.
7. Deserialize the payload.
8. Validate `iss`, `aud`, `exp`, and presence of `sub`.

### JWKS Filtering

JWKS parsing keeps only keys where:

- `kty` is `RSA`.
- Both `n` and `e` are present.
- Either `use` is unset or explicitly `sig`.

This filtering reduces attack surface by rejecting encryption keys, elliptic-curve keys, and malformed key sets.

```mermaid
flowchart TD
    Begin(["Receive ID Token"]) --> Parts["Split token into three parts"]
    Parts --> Header["Decode and parse header"]
    Header --> Alg["Check algorithm"]
    Alg --> KID["Resolve RSA key from kid or single-key JWKS"]
    KID --> VerifySig["Verify RS256 signature"]
    VerifySig --> Payload["Decode payload"]
    Payload --> Issuer["Validate iss"]
    Issuer --> Audience["Validate aud"]
    Audience --> Expiry["Validate exp"]
    Expiry --> Subject["Validate sub"]
    Subject --> Success["Authenticated payload"]
```

**Diagram sources**
- [oidc.rs:230-340](file://rust/crates/server/src/auth/sso/oidc.rs#L230-L340)
- [oidc.rs:120-160](file://rust/crates/server/src/auth/sso/oidc.rs#L120-L160)

**Section sources**
- [oidc.rs:28-160](file://rust/crates/server/src/auth/sso/oidc.rs#L28-L160)
- [oidc.rs:230-340](file://rust/crates/server/src/auth/sso/oidc.rs#L230-L340)

## Claim Resolution and Attribute Mapping

### Current Attribute Extraction

The generic OIDC implementation extracts a very small subset of the OIDC response:

| Field | Resolution Order | Required for Success |
|---|---|---|
| Email address | `user_info.email`, then `user_info.upn` | Yes |
| Access token | Present in token endpoint response | Yes |
| Identifier subject | Derived from verified `sub` claim | Yes |

Notably, there is no configurable mapping layer for arbitrary user claims. First and last name mapping is not implemented in this file. The upstream social profile struct does include first and last name fields, but the generic OIDC callback currently extracts only email.

### Non-Standard Claims

Because attribute mapping is hard-coded to `email` and optionally `upn`, providers using custom claim names for email require one of the following approaches outside this code path:

1. Configure the identity provider to expose a standard `email` claim.
2. Map the provider’s custom claim to `upn` when issuing OIDC tokens.
3. Extend Nudge’s OIDC callback to support additional fallback claims and possibly configurable mappings.
4. Post-process the user profile in an identity synchronization layer before Nudge consumes the result.

### Scope Behavior

Nudge requests the default OIDC scopes: `openid`, `email`, and `profile`. Whether the provider honors these scopes is controlled by the provider’s client configuration. Some providers require explicit role, group, or enterprise claim requests in their own client settings.

**Section sources**
- [oidc.rs:230-340](file://rust/crates/server/src/auth/sso/oidc.rs#L230-L340)
- [oidc.rs:560-640](file://rust/crates/server/src/auth/sso/oidc.rs#L560-L640)
- [flow.rs:10-20](file://rust/crates/server/src/auth/sso/flow.rs#L10-L20)

## Provider Examples

These examples assume you already have a working OIDC-capable identity provider and that you can create a client application whose callback points to `<SERVER_URL>/auth/oidc/callback`.

### Auth0

Common considerations:

- Set the issuer to your tenant base URL.
- Ensure the callback URL is registered in Auth0 Application Settings.
- Make sure the application grants permission to read standard OIDC scopes, including `email`.
- If your organization uses custom rules or actions, ensure the `email` claim is included in the ID token or userinfo response.
- If your users authenticate with work emails, configure domain-based auth routing in Auth0 so the correct connection is used.

Typical issuer:

- `https://dev-xxxx.us.auth0.com`
- `https://your-domain.auth0.com`

Key requirement: The provider must return a `email` claim in the userinfo response.

### Okta

Common considerations:

- Use the Okta org URL as the issuer, for example `https://your-org.okta.com`.
- Create an OpenID Connect application of type web.
- Assign the user scope.
- Add an authorization server rule or scope mapping to include `email`.
- For Enterprise Application workflows, ensure the user’s email is mapped into the ID token or userinfo.

Okta often publishes standard claims by default, but custom claims and group membership depend on the configured Authorization Server policy.

### Keycloak

Keycloak works well because Nudge supports realm-prefixed discovery URLs.

Configuration guidance:

- Use the realm-scoped issuer URL, such as `https://keycloak.example.com/realms/myrealm`.
- The resolved discovery URL becomes `https://keycloak.example.com/realms/myrealm/.well-known/openid-configuration`.
- Create an OpenID Connect client with:
  - Valid redirect URIs pointing at `/auth/oidc/callback`.
  - OpenID Connect protocol enabled.
  - Public client settings adjusted per your threat model.
  - Mappers configured to include the email claim.

### ForgeRock

Common considerations:

- ForgeRock typically uses an AM or OpenAM identity zone.
- The issuer usually includes the zone prefix.
- Ensure the client can obtain the standard `email` claim.
- Validate the issuer returned by the discovery document matches your configured issuer; ForgeRock may vary issuer representations depending on proxy configuration.

### General Provider-Specific Checks

When integrating a less common provider, verify:

1. The discovery document includes all required endpoints.
2. The issuer string in the discovery document matches the configured issuer exactly.
3. The JWKS is reachable over HTTPS.
4. ID tokens use `RS256` unless the provider intentionally advertises another algorithm; remember Nudge enforces RS256 at verification time.
5. Userinfo returns `email` or `upn`.
6. Tokens are signed with a key present in JWKS under `use=sig` and `kty=RSA`.

**Section sources**
- [oidc.rs:60-120](file://rust/crates/server/src/auth/sso/oidc.rs#L60-L120)
- [oidc.rs:200-340](file://rust/crates/server/src/auth/sso/oidc.rs#L200-L340)
- [oidc.rs:560-700](file://rust/crates/server/src/auth/sso/oidc.rs#L560-L700)

## Troubleshooting Common OIDC Issues

### “Invalid issuer” Errors

Likely causes:

- Wrong issuer URL.
- Issuer includes an unexpected trailing slash or scheme.
- Discovery document returns a different issuer than configured.
- Localhost, LAN, or cloud metadata addresses are reached through a reverse proxy that hides internal network boundaries.

Resolution:

- Compare the configured issuer with the issuer inside the discovery document.
- Avoid exposing internal networks directly to the server.
- Use the same issuer string shown by the provider’s administration UI.

**Section sources**
- [oidc.rs:200-260](file://rust/crates/server/src/auth/sso/oidc.rs#L200-L260)

### Token Exchange Returns Access Denied

Likely causes:

- Incorrect client ID or client secret.
- Misconfigured redirect URI on the provider side.
- Authorization code expired or already used.
- Provider denied the request due to scope, consent, account lockout, or account policy.
- Unsupported token endpoint authentication method.

Resolution:

- Confirm the provider client registration matches the database record.
- Validate the redirect URI is exactly `<SERVER_URL>/auth/oidc/callback`.
- Inspect the provider logs for OAuth errors attached to the token request.
- Confirm whether the provider uses HTTP Basic or form-based client secret submission.

**Section sources**
- [oidc.rs:560-700](file://rust/crates/server/src/auth/sso/oidc.rs#L560-L700)

### ID Token Invalid

Likely causes:

- Wrong or stale JWKS key.
- Provider rotates signing keys and JWKS cache has not refreshed.
- ID token uses an unsupported algorithm.
- Issuer mismatch.
- Audience does not include the client ID.
- Expired token.
- Token was tampered with.

Resolution:

- Refresh the provider’s JWKS manually if necessary, or wait for cache expiry.
- Confirm ID tokens use `RS256`.
- Confirm the audience claim matches the client ID.
- Verify issuer and client ID configuration.

**Section sources**
- [oidc.rs:230-340](file://rust/crates/server/src/auth/sso/oidc.rs#L230-L340)
- [oidc.rs:760-1055](file://rust/crates/server/src/auth/sso/oidc.rs#L760-L1055)

### Email Not Found in Identity Provider Payload

Likely causes:

- Provider did not return `email`.
- Provider returned the email in a nonstandard claim.
- Scopes requested did not grant email visibility.
- Consent was denied on the provider side.

Resolution:

- Ask the provider to return the standard `email` claim.
- Map the custom email claim to `upn` at the provider.
- Adjust scope and consent configurations.

**Section sources**
- [oidc.rs:600-640](file://rust/crates/server/src/auth/sso/oidc.rs#L600-L640)

## Limitations and Missing Features

### No Configurable Claim Mapping

Nudge’s generic OIDC handler does not provide a general-purpose claim mapping interface. You cannot configure alternate field names for email, name, role, or department through this OIDC module.

### No Dynamic Client Registration

Nudge does not expose an endpoint to dynamically register new OIDC clients at runtime. Client registration must be performed in the identity provider and persisted into Nudge’s identity provider record store.

### Limited User Profile Fields

Although internal types model first and last names, the generic OIDC callback currently relies primarily on email. Name-based registration or profile enrichment is not handled by this code path.

### Narrow Algorithm Support

Only RS256 is fully supported for ID token verification at runtime. Providers relying exclusively on other algorithms require operator action to change the provider’s signing configuration or an extension to the Nudge OIDC module.

### Discovery and JWKS Are In-Memory Cached Per Process

Both discovery and JWKS responses use process-local caches. Restarting Nudge clears the cache. The defaults of 600 seconds aim to balance freshness against outbound endpoint load.

**Section sources**
- [oidc.rs:28-120](file://rust/crates/server/src/auth/sso/oidc.rs#L28-L120)
- [oidc.rs:340-400](file://rust/crates/server/src/auth/sso/oidc.rs#L340-L400)
- [oidc.rs:560-640](file://rust/crates/server/src/auth/sso/oidc.rs#L560-L640)

## Performance Characteristics

| Area | Behavior | Operational Impact |
|---|---|---|
| Discovery caching | In-memory hash map with 600-second TTL | Reduces external DNS and TLS overhead |
| JWKS caching | In-memory hash map with 600-second TTL | Reduces signature key reloads after provider rotation |
| State caching | Redis-backed with 30-minute TTL | Supports slower browser behavior while limiting replay window |
| Network timeout | 10 seconds for discovery, JWKS, and userinfo requests | Protects servers from slow downstream OIDC providers |
| Preferred algorithm | RS256 | Aligns with widely deployed RSA key infrastructure |
| Default scope | `openid email profile` | Minimizes unnecessary consent while requesting email |
| Token refresh | Uses Nudge’s workspace-agnostic token and refresh token system | Decouples OIDC lifecycle from Nudge application sessions |

The main bottlenecks in production deployments are likely external OIDC endpoints rather than Nudge’s internal logic. High availability therefore depends on:

- Reliable DNS resolution.
- TLS connectivity to the identity provider.
- JWKS availability during key rotation windows.
- Redis availability for session state.
- PostgreSQL availability for identity provider lookup and SSO token exchange.

**Section sources**
- [oidc.rs:16-25](file://rust/crates/server/src/auth/sso/oidc.rs#L16-L25)
- [oidc.rs:120-160](file://rust/crates/server/src/auth/sso/oidc.rs#L120-L160)
- [oidc.rs:560-700](file://rust/crates/server/src/auth/sso/oidc.rs#L560-L700)
- [sso.rs:46-95](file://rust/crates/server/src/auth/sso.rs#L46-L95)

## Security Checklist

Use this checklist when integrating a generic OIDC provider:

| Control | Recommended Setting |
|---|---|
| Issuer URL | Exact match to provider’s documented issuer |
| Redirect URI | Exactly `<SERVER_URL>/auth/oidc/callback` |
| Transport security | Require HTTPS for issuer, discovery, token, userinfo, and JWKS |
| ID token algorithm | Prefer RS256 |
| JWKS availability | Ensure endpoint responds quickly during rotation |
| Client secret confidentiality | Store in the provider-administered client record, never in logs or plaintext process arguments |
| Internal IPs | Do not expose loopback or private network discovery endpoints directly to untrusted networks |
| State handling | Keep Redis protected; state is single-use with 30-minute TTL |
| Scopes | Request only what is needed; start with standard OIDC scopes |
| Email claim | Ensure provider returns `email` or configure `upn` mapping |
| Error exposure | Avoid printing raw provider error details in sensitive contexts |

**Section sources**
- [oidc.rs:28-160](file://rust/crates/server/src/auth/sso/oidc.rs#L28-L160)
- [oidc.rs:230-340](file://rust/crates/server/src/auth/sso/oidc.rs#L230-L340)
- [oidc.rs:701-760](file://rust/crates/server/src/auth/sso/oidc.rs#L701-L760)

## Conclusion

Nudge’s generic OIDC integration is a focused implementation of the standard Authorization Code flow with PKCE. It delegates identity authority to your chosen provider while validating ID tokens cryptographically and resolving email through a narrow, predictable contract.

For most enterprise providers, success comes down to three items:

1. Configure the correct issuer and client credentials.
2. Ensure the provider returns a standard email attribute in the userinfo response.
3. Make sure the provider’s JWKS uses RSA signing keys compatible with RS256.

If your provider uses non-standard claim names or complex multi-tenant realm semantics, adjust the provider configuration before attempting to modify Nudge. Extending Nudge’s claim mapping or supporting additional ID token algorithms would require changes to the generic OIDC callback and verification modules documented in this file.

**Section sources**
- [oidc.rs:120-700](file://rust/crates/server/src/auth/sso/oidc.rs#L120-L700)
- [README.md:81-112](file://README.md#L81-L112)