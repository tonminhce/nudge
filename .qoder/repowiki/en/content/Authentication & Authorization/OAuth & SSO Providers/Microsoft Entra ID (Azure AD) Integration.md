# Microsoft Entra ID (Azure AD) Integration

<cite>
**Referenced Files in This Document**   
- [microsoft.rs](file://rust/crates/server/src/auth/sso/microsoft.rs)
- [config.rs](file://rust/crates/server/src/auth/sso/config.rs)
- [flow.rs](file://rust/crates/server/src/auth/sso/flow.rs)
- [oidc.rs](file://rust/crates/server/src/auth/sso/oidc.rs)
- [tokens.rs](file://rust/crates/server/src/auth/tokens.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure for Microsoft Entra ID Integration](#project-structure-for-microsoft-entra-id-integration)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Configuration, Environment Variables, and Manifest Guidance](#configuration-environment-variables-and-manifest-guidance)
8. [Domain-Based Routing and Workspace Behavior](#domain-based-routing-and-workspace-behavior)
9. [Multi-Tenant Configuration Considerations](#multi-tenant-configuration-considerations)
10. [Microsoft Graph API Usage](#microsoft-graph-api-usage)
11. [Attribute Mapping](#attribute-mapping)
12. [Troubleshooting Guide](#troubleshooting-guide)
13. [License, Compliance, and Enterprise Deployment Patterns](#license-compliance-and-enterprise-deployment-patterns)
14. [Operational Checklist](#operational-checklist)
15. [Conclusion](#conclusion)

## Introduction
This document explains how the Nudge server integrates with Microsoft Entra ID (formerly Azure Active Directory) as a social SSO identity provider. It focuses on the actual implementation present in the repository: authorization redirects to the Microsoft `common` endpoint, exchange of an authorization code for an access token, retrieval of the user profile from Microsoft Graph, mapping into the application’s internal `SocialProfile`, workspace resolution, sign-in or sign-up flow completion, and session/token issuance.

The integration does not use Microsoft Entra external OIDC discovery internally; instead, it uses hardcoded Microsoft endpoints and makes explicit HTTP requests using the secure outbound HTTP client. Group membership, tenant-specific user attributes beyond the Microsoft Graph basic profile, Conditional Access behavior, license validation, and tenant provisioning are outside the scope of this repository’s code.

## Project Structure for Microsoft Entra ID Integration
The Microsoft Entra ID support lives inside the server crate under `auth/sso`. The important modules are:

| Area | Responsibility | Relevant source file |
|---|---|---|
| Provider handler | Authorization URL construction, redirect handling, token exchange, Microsoft Graph user info fetch, profile mapping | [microsoft.rs:1-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L199), [microsoft.rs:201-284](file://rust/crates/server/src/auth/sso/microsoft.rs#L201-L284) |
| Provider configuration | `MicrosoftSsoConfig` loading from environment variables | [config.rs:12-53](file://rust/crates/server/src/auth/sso/config.rs#L12-L53) |
| Social SSO orchestration | User lookup/provisioning, invitation validation, workspace resolution, login/session generation | [flow.rs:1-96](file://rust/crates/server/src/auth/sso/flow.rs#L1-L96), [flow.rs:201-960](file://rust/crates/server/src/auth/sso/flow.rs#L201-L960) |
| Token model | `AuthProvider::Microsoft`, token claims including `authProvider` | [tokens.rs:12-35](file://rust/crates/server/src/auth/tokens.rs#L12-L35), [tokens.rs:61-86](file://rust/crates/server/src/auth/tokens.rs#L61-L86) |
| Generic OIDC baseline | General OIDC patterns such as discovery, JWKS, timeouts (used by other providers but not by the direct Microsoft path) | [oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120) |

```mermaid
graph TB
    Browser["Browser"] --> AxumRouter["Axum route handlers"]
    AxumRouter --> MicrosoftHandler["Microsoft SSO handler"]
    MicrosoftHandler --> SecureClient["SecureHttpClient"]
    SecureClient --> LoginMicrosoft["https://login.microsoftonline.com<br/>token endpoint"]
    SecureClient --> GraphMe["https://graph.microsoft.com/v1.0/me"]
    MicrosoftHandler --> FlowEngine["Social SSO flow engine"]
    FlowEngine --> Database["Application database"]
    FlowEngine --> TokenIssuer["JWT/access token issuer"]
    Browser <-- Verify["Verify/welcome redirect"]
    Verify <-- Session["Authenticated session"]
```

**Diagram sources**
- [microsoft.rs:13-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L13-L19)
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)
- [microsoft.rs:143-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L143-L199)
- [flow.rs:464-520](file://rust/crates/server/src/auth/sso/flow.rs#L464-L520)
- [tokens.rs:61-86](file://rust/crates/server/src/auth/tokens.rs#L61-L86)

**Section sources**
- [microsoft.rs:1-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L199)
- [microsoft.rs:201-284](file://rust/crates/server/src/auth/sso/microsoft.rs#L201-L284)
- [config.rs:12-53](file://rust/crates/server/src/auth/sso/config.rs#L12-L53)
- [flow.rs:1-96](file://rust/crates/server/src/auth/sso/flow.rs#L1-L96)
- [flow.rs:201-960](file://rust/crates/server/src/auth/sso/flow.rs#L201-L960)
- [oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120)
- [tokens.rs:12-86](file://rust/crates/server/src/auth/tokens.rs#L12-L86)

## Core Components

### Microsoft Identity Handler
The Microsoft handler performs:
- Authorization redirect construction with the Microsoft common endpoint, `User.Read` scope, and state.
- Exchange of the Microsoft authorization code for an access token.
- Retrieval of the current user object from `https://graph.microsoft.com/v1.0/me`.
- Extraction of `userPrincipalName`, `givenName`, and `surname` into `SocialProfile`.
- Delegation to the shared social SSO flow for account creation/sign-in and workspace resolution.

Key behaviors validated by tests include:
- Outbound calls go through a guarded secure HTTP client that blocks RFC 1918 destinations.
- Missing or empty `userPrincipalName` produces an invalid-input error.
- Authorize URLs target the common flow with `scope=User.Read` and `prompt=select_account`.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Server as "Microsoft handler"
    participant Microsoft as "Microsoft identity"
    participant Graph as "Microsoft Graph /me"
    participant Flow as "SSO flow engine"
    participant DB as "Database"

    Browser->>Server: "Start Microsoft SSO"
    Server->>Microsoft: "Authorization redirect"
    Microsoft-->>Browser: "Authorize with code"
    Browser->>Server: "Redirect with code and state"
    Server->>Microsoft: "Exchange code for token"
    Server->>Graph: "Fetch /me with bearer token"
    Graph-->>Server: "User object"
    Server->>Flow: "Map profile and complete sign-in/up"
    Flow->>DB: "Resolve user, workspace, invitation"
    Flow-->>Browser: "Welcome or verify redirect"
```

**Diagram sources**
- [microsoft.rs:13-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L13-L19)
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)
- [microsoft.rs:143-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L143-L199)
- [flow.rs:464-520](file://rust/crates/server/src/auth/sso/flow.rs#L464-L520)

**Section sources**
- [microsoft.rs:1-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L199)
- [microsoft.rs:201-284](file://rust/crates/server/src/auth/sso/microsoft.rs#L201-L284)

### Microsoft SSO Configuration
Microsoft configuration is optional and guarded by an enabled flag:

| Requirement | Meaning |
|---|---|
| `AUTH_MICROSOFT_ENABLED` | Enables the provider; its value must be truthy for configuration to be loaded. |
| `AUTH_MICROSOFT_CLIENT_ID` | Registered application client ID. |
| `AUTH_MICROSOFT_CLIENT_SECRET` | Application client secret. |
| `AUTH_MICROSOFT_CALLBACK_URL` | Redirect URI registered in the application registration and returned to Microsoft after authorization. |

If any required field is missing after enabling, the configured struct cannot be constructed, and the handler treats Microsoft SSO as disabled.

```mermaid
flowchart TD
    Start(["Process startup"]) --> CheckFlag{"AUTH_MICROSOFT_ENABLED is true?"}
    CheckFlag -->|No| Disabled["Microsoft config unavailable"]
    CheckFlag -->|Yes| LoadFields["Load client_id, client_secret, callback_url"]
    LoadFields --> AllPresent{"All fields present?"}
    AllPresent -->|No| Disabled
    AllPresent -->|Yes| Configured["MicrosoftSsoConfig available"]
    Disabled --> End(["Use fallback or error page"])
    Configured --> End
```

**Diagram sources**
- [config.rs:1-21](file://rust/crates/server/src/auth/sso/config.rs#L1-L21)
- [config.rs:35-53](file://rust/crates/server/src/auth/sso/config.rs#L35-L53)

**Section sources**
- [config.rs:1-71](file://rust/crates/server/src/auth/sso/config.rs#L1-L71)

### Social SSO Flow Engine
The flow engine handles the business logic after credentials are exchanged:

- Normalizes email to lowercase.
- Locates existing users by email.
- Supports creating a new user when allowed by multiworkspace policy.
- Issues a short-lived `SSO_EXCHANGE_TOKEN`.
- Resolves the destination workspace based on either an invite hash or a stored workspace identifier.
- Validates invitations, approved domains, and workspace membership.
- Inserts user-to-workspace memberships where appropriate.
- Emits a `verify_redirect` containing a login token for frontend verification and session establishment.

It also contains utility functions used elsewhere in SSO:
- `email_domain` splits an address at the last `@`.
- `email_matches_approved_access_domain` checks the workspace’s approved domain list.
- `has_provisioned_destination` allows signup without workspace when invitations or prior memberships exist.
- `assert_sign_up_without_workspace_allowed` enforces whether users can create workspaces directly from social SSO.

**Section sources**
- [flow.rs:1-96](file://rust/crates/server/src/auth/sso/flow.rs#L1-L96)
- [flow.rs:201-520](file://rust/crates/server/src/auth/sso/flow.rs#L201-L520)
- [flow.rs:520-960](file://rust/crates/server/src/auth/sso/flow.rs#L520-L960)

### Auth Provider Model
The `AuthProvider` enum includes `Microsoft`, which is persisted in token context and in SSO exchange tokens so downstream components know which identity provider authenticated the user.

```mermaid
classDiagram
    class AuthProvider {
        <<enum>>
        Google
        Microsoft
        Password
        Sso
        Impersonation
    }

    class ClaimsContext {
        +string sub
        +uuid userId
        +uuid workspaceId
        +uuid userWorkspaceId
        +string authProvider
        +boolean isImpersonating
    }

    ClaimsContext --> AuthProvider : "stores string representation"
```

**Diagram sources**
- [tokens.rs:12-35](file://rust/crates/server/src/auth/tokens.rs#L12-L35)
- [tokens.rs:61-86](file://rust/crates/server/src/auth/tokens.rs#L61-L86)

**Section sources**
- [tokens.rs:1-200](file://rust/crates/server/src/auth/tokens.rs#L1-L200)

## Architecture Overview
The Microsoft integration follows an OAuth 2.0 authorization-code-like interaction with Microsoft Identity, followed by a Graph API call to enrich the signed-in user profile. It then delegates all account/workspace lifecycle concerns to the generic social SSO flow module rather than maintaining separate Microsoft-specific workspace routing.

```mermaid
graph LR
    ClientID["Registered app client ID"] --> MicrosoftApp["Microsoft Entra ID application"]
    Secret["Client secret"] --> MicrosoftApp
    Callback["Authorized redirect URI"] --> MicrosoftApp

    Browser["Nudge browser session"] --> Backend["Nudge server"]
    Backend --> MicrosoftHandler["Microsoft SSO handler"]
    MicrosoftHandler --> MicrosoftApp
    MicrosoftHandler --> GraphAPI["Microsoft Graph /me"]
    MicrosoftHandler --> FlowEngine["Shared social SSO flow"]
    FlowEngine --> Database["Postgres tables:<br/>user, userWorkspace, appToken, workspace"]
    FlowEngine --> Frontend["Frontend verify/welcome workflow"]
```

**Diagram sources**
- [microsoft.rs:13-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L13-L19)
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)
- [microsoft.rs:143-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L143-L199)
- [flow.rs:464-520](file://rust/crates/server/src/auth/sso/flow.rs#L464-L520)
- [tokens.rs:61-86](file://rust/crates/server/src/auth/tokens.rs#L61-L86)

## Detailed Component Analysis

### Microsoft Handler Implementation Details

#### Constants and Endpoints
| Constant | Value | Purpose |
|---|---|---|
| `AUTHORIZATION_URL` | `https://login.microsoftonline.com/common/oauth2/v2.0/authorize` | Starts the Microsoft authentication flow across tenants. |
| `TOKEN_URL` | `https://login.microsoftonline.com/common/oauth2/v2.0/token` | Exchanges the authorization code for an access token. |
| `USER_INFO_URL` | `https://graph.microsoft.com/v1.0/me` | Retrieves the signed-in user object used for profile enrichment. |
| `EXCHANGE_TIMEOUT` | 10 seconds | Timeouts applied to Microsoft token exchange and Graph requests. |

These constants indicate that the integration targets Microsoft’s common multitenant endpoint and does not pin a single tenant GUID in the URL.

#### Profile Extraction
The function derives `SocialProfile` from the Graph user object:
- `email` = `userPrincipalName`.
- `first_name` = optional `givenName`.
- `last_name` = optional `surname`.

An absent or empty `userPrincipalName` is rejected as invalid input because the flow needs a reliable email to locate or create users. Optional fields may be omitted if missing or blank.

#### Token Exchange
Code exchange:
- Uses the shared `SecureHttpClient`.
- Sends a form-encoded request with `code`, `client_id`, `client_secret`, `redirect_uri`, and `grant_type=authorization_code`.
- Requires a successful response containing an `access_token`.

#### Graph Fetch
After obtaining an access token:
- A GET request is issued to `/v1.0/me` with a bearer token.
- Failure maps to an access-denied style error.
- The JSON response is parsed before profile extraction.

#### Test Coverage Highlights
Tests confirm:
- Private network ranges are blocked by the outbound HTTP policy.
- `userPrincipalName` becomes the normalized email.
- Missing or empty `userPrincipalName` triggers an invalid-input error.
- Authorization URLs contain the expected common endpoint, scope, response type, and state encoding.

**Section sources**
- [microsoft.rs:1-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L19)
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)
- [microsoft.rs:143-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L143-L199)
- [microsoft.rs:201-284](file://rust/crates/server/src/auth/sso/microsoft.rs#L201-L284)

### Social SSO Orchestration

#### Account Creation Path
When no existing user or workspace association is provided by the upstream state:
1. The flow determines whether signup without a pre-existing workspace is permitted.
   - It is permitted when there are no workspaces yet.
   - It is also permitted when multiworkspace mode is enabled and server-admin-only workspace creation is not enforced.
2. If there is no existing user, a new user record is created with verified email status and localized fields.
3. An SSO exchange token is issued.
4. A welcome redirect with the exchange token is returned to the frontend.

#### Workspace Sign-In Path
For existing users or when a workspace association exists:
1. Email is lowercased.
2. The destination workspace is resolved from an invite hash or workspace ID.
3. Invitation checks and approved-domain grants affect access decisions.
4. Existing users may be added to a workspace when invited.
5. New users may be created directly into the workspace.
6. A login token is issued and a verification redirect is produced for the frontend.

#### Access Decision Flow
```mermaid
flowchart TD
    Entry(["Identity confirmed"]) --> Lookup["Lookup user by email"]
    Lookup --> Workspace["Resolve workspace"]
    Workspace --> Invitation["Check invitation and approved domain"]
    Invitation --> IsExisting{"Existing user?"}
    IsExisting -->|No| AllowedNew{"Signup allowed?"}
    AllowedNew -->|No| Denied["Deny access"]
    AllowedNew -->|Yes| Create["Create user and add to workspace"]
    IsExisting -->|Yes| MemberCheck{"Member or invited?"}
    MemberCheck -->|No| Forbidden["Deny access"]
    MemberCheck -->|Yes| Proceed["Proceed to login token"]
    Create --> Proceed
    Proceed --> Exit(["Return verify or welcome redirect"])
    Denied --> Exit
    Forbidden --> Exit
```

**Diagram sources**
- [flow.rs:380-520](file://rust/crates/server/src/auth/sso/flow.rs#L380-L520)
- [flow.rs:620-900](file://rust/crates/server/src/auth/sso/flow.rs#L620-L900)

**Section sources**
- [flow.rs:201-520](file://rust/crates/server/src/auth/sso/flow.rs#L201-L520)
- [flow.rs:520-960](file://rust/crates/server/src/auth/sso/flow.rs#L520-L960)

### Generic OIDC Baseline Context
While the Microsoft implementation does not use OpenID Connect discovery, the `oidc.rs` module provides reusable infrastructure for broader OIDC providers:
- Discovery document parsing.
- JWKS signing key processing.
- Endpoint validation.
- Caching for discovery documents and signing keys.
- Outbound timeout configuration.

Although unrelated to the direct Microsoft integration path in this codebase, it demonstrates the project’s general approach to remote identity providers and time-bounded outbound requests.

**Section sources**
- [oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120)

## Dependency Analysis

```mermaid
graph TD
    MicrosoftModule["Microsoft handler"] --> ConfigModule["SSO configuration"]
    MicrosoftModule --> FlowModule["Social SSO flow"]
    MicrosoftModule --> TokensModule["Auth provider token model"]
    MicrosoftModule --> SecureHTTP["Secure HTTP client"]
    FlowModule --> Database["Postgres"]
    FlowModule --> TokensModule
```

**Diagram sources**
- [microsoft.rs:1-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L19)
- [microsoft.rs:143-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L143-L199)
- [config.rs:35-53](file://rust/crates/server/src/auth/sso/config.rs#L35-L53)
- [flow.rs:464-520](file://rust/crates/server/src/auth/sso/flow.rs#L464-L520)
- [tokens.rs:12-86](file://rust/crates/server/src/auth/tokens.rs#L12-L86)

### Coupling Characteristics
- Microsoft handler depends on generic SSO configuration rather than provider-specific credential loaders.
- Microsoft handler delegates all workspace/account logic to the shared social SSO flow.
- Microsoft handler does not parse standard OpenID Connect ID tokens; it exchanges an authorization code manually and queries Microsoft Graph directly.
- Workspace decisions are made centrally by the flow engine; Microsoft contributes only the authenticated email and display name fragments.
- There is no Microsoft-specific routing layer for domain-based workspace selection in this repository’s code.

**Section sources**
- [microsoft.rs:1-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L199)
- [config.rs:35-53](file://rust/crates/server/src/auth/sso/config.rs#L35-L53)
- [flow.rs:201-520](file://rust/crates/server/src/auth/sso/flow.rs#L201-L520)
- [flow.rs:520-960](file://rust/crates/server/src/auth/sso/flow.rs#L520-L960)
- [tokens.rs:12-86](file://rust/crates/server/src/auth/tokens.rs#L12-L86)

## Configuration, Environment Variables, and Manifest Guidance

### Required Environment Variables
| Variable | Type | Required when enabled | Description |
|---|---|---:|---|
| `AUTH_MICROSOFT_ENABLED` | Boolean-style string | Yes | Turns Microsoft SSO on. Accepts values treated as true in the helper. |
| `AUTH_MICROSOFT_CLIENT_ID` | String | Yes | Application client ID. |
| `AUTH_MICROSOFT_CLIENT_SECRET` | String | Yes | Application client secret. |
| `AUTH_MICROSOFT_CALLBACK_URL` | String | Yes | Authorized redirect URL. |

Additionally, global toggles relevant to SSO account lifecycle include:
| Variable | Type | Meaning |
|---|---|---|
| `IS_MULTIWORKSPACE_ENABLED` | Boolean-style string | Controls whether users can create a first workspace directly during social SSO signup. |
| `IS_WORKSPACE_CREATION_LIMITED_TO_SERVER_ADMINS` | Boolean-style string | Restricts new workspace creation to server administrators when enabled. |
| `IS_EMAIL_VERIFICATION_REQUIRED` | Boolean-style string | Activates approved-access-domain checks in certain signup workflows. |

**Section sources**
- [config.rs:12-53](file://rust/crates/server/src/auth/sso/config.rs#L12-L53)
- [config.rs:55-71](file://rust/crates/server/src/auth/sso/config.rs#L55-L71)
- [flow.rs:380-464](file://rust/crates/server/src/auth/sso/flow.rs#L380-L464)

### Azure AD Application Registration Notes
This repository does not contain Azure CLI or PowerShell commands. The following guidance describes what the implemented code expects, derived strictly from the source constants and behavior:

| Registration requirement | Evidence in code |
|---|---|
| Redirect URI must match the configured callback URL | Used exactly in token exchange and authorize URL building. |
| Client ID and client secret must be configured via environment variables | Loaded by `MicrosoftSsoConfig::from_env`. |
| `User.Read` scope must be granted to the application client | Explicit `scope=User.Read` parameter in authorization URL. |
| Microsoft Graph should return `userPrincipalName`, `givenName`, `surname` | Profile mapping extracts these fields. |
| Application type should be compatible with Microsoft Web APIs | Authorization code flow and client secret token exchange are used. |

A compliant application registration should therefore expose:
- A platform for web applications with the exact redirect URI.
- Credentials containing `client_id` and `client_secret`.
- API permissions that include Microsoft Graph `User.Read` delegated permission.
- Admin consent if required by tenant policy.

Do not confuse these requirements with Microsoft’s “External Providers” feature; this integration implements custom Microsoft OAuth against Microsoft Identity and Graph, rather than relying on Nudge’s generic external provider metadata mechanism.

### Example Tenant Setup Artifacts
Because the repository does not ship a setup script, avoid assuming specific command output. Instead, refer to your organization’s standard process for:
- Registering a Microsoft Entra web application.
- Creating a client secret.
- Adding the correct redirect URI.
- Granting `User.Read` to the application.
- Ensuring admin consent for the chosen environment.

Validate your registration against the requirements above:
- Does the callback URL match `AUTH_MICROSOFT_CALLBACK_URL`?
- Is `User.Read` included?
- Do `client_id` and `client_secret` populate successfully?

**Section sources**
- [microsoft.rs:13-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L13-L19)
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)
- [config.rs:35-53](file://rust/crates/server/src/auth/sso/config.rs#L35-L53)
- [microsoft.rs:227-284](file://rust/crates/server/src/auth/sso/microsoft.rs#L227-L284)

## Domain-Based Routing and Workspace Behavior

### What the Code Implements
The codebase does not perform Entra ID-driven domain-based routing. Workspace resolution supports:
- An explicit workspace ID carried by the provider state.
- A workspace invite hash.
- Shared account-lifecycle rules that depend on email domain approval lists per workspace, not Entra-specific attribute-based routing.

Specifically:
- `email_domain` splits the email at the last `@`.
- `email_matches_approved_access_domain` checks whether the email’s domain matches a validated domain associated with a workspace.
- Approved domain checking applies when email verification is required and during workspace invitation evaluation.
- The final workspace is selected by the flow engine before login.

### Domain-Based Routing Limitation
This integration does **not** extract a tenant domain from Microsoft Entra claims or Graph user data and route users automatically by that value. Any domain-based routing must use:
- Workspace invite links.
- Existing `userWorkspace` membership.
- Preconfigured state passed into the provider flow.
- Approved domain records in the Nudge database.

### Workspace Resolution Flow
```mermaid
flowchart TD
    State["Social SSO state"] --> HasWorkspaceID{"Has explicit workspace ID?"}
    HasWorkspaceID -->|Yes| LookupByWorkspace["Find workspace by ID"]
    HasWorkspaceID -->|No| HasInviteHash{"Has invite hash?"}
    HasInviteHash -->|Yes| LookupByInvite["Find workspace by invite hash"]
    HasInviteHash -->|No| Error["Require workspace before completing SSO"]
    LookupByWorkspace --> Finalize["Complete sign-in or sign-up"]
    LookupByInvite --> Finalize
```

**Diagram sources**
- [flow.rs:201-260](file://rust/crates/server/src/auth/sso/flow.rs#L201-L260)
- [flow.rs:464-520](file://rust/crates/server/src/auth/sso/flow.rs#L464-L520)

**Section sources**
- [flow.rs:201-260](file://rust/crates/server/src/auth/sso/flow.rs#L201-L260)
- [flow.rs:340-464](file://rust/crates/server/src/auth/sso/flow.rs#L340-L464)
- [flow.rs:464-520](file://rust/crates/server/src/auth/sso/flow.rs#L464-L520)

## Multi-Tenant Configuration Considerations

### Common Endpoint Behavior
The Microsoft handler targets `login.microsoftonline.com/common/oauth2/v2.0/*`. This allows authentication from multiple tenants but requires careful enterprise policy alignment:
- Applications targeting the common endpoint may authenticate users from any Microsoft Entra tenant.
- Scope and permission behavior still depends on the application registration and tenant policies.
- The handler does not validate the Entra ID tenant or directory information beyond accepting whatever token Microsoft issues.

### Suggested Administrative Practices
While enforcement is not performed in this code, multi-tenant deployments should consider:
- Restricting who can register applications to the common endpoint in your organization.
- Enabling conditional access policies that require compliant devices or MFA.
- Using scopes and consent carefully to minimize over-permissioned client configurations.
- Treating `User.Read` as sufficient for basic profile enrichment; additional Graph scopes would require changes to both application registration and application code.

**Section sources**
- [microsoft.rs:13-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L13-L19)
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)

## Microsoft Graph API Usage

### Graph Scope and Request
The handler requests the scope `User.Read` and calls `https://graph.microsoft.com/v1.0/me`. No group-scoped Graph endpoints or expand parameters are used.

### Supported Attributes
The mapping function reads:
- `userPrincipalName` → required email.
- `givenName` → optional first name.
- `surname` → optional last name.

The test fixtures reference fields like `id`, `displayName`, `mail`, and `userPrincipalName`, but the production mapping does not rely on `id` or `mail` for `SocialProfile`. Therefore, applications should not assume that Graph fields beyond the mapped ones are consumed.

### Missing Features
This codebase does not implement:
- Group membership retrieval.
- `memberOf` extraction.
- Enterprise context enrichment.
- License or subscription checks.
- Conditional Access policy evaluation.
- Custom claim transformation from Microsoft tokens.

Any feature requiring those capabilities requires application-level changes: updating scopes, calling additional Graph endpoints, changing the profile mapper, and adapting access-control logic.

**Section sources**
- [microsoft.rs:13-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L13-L19)
- [microsoft.rs:21-36](file://rust/crates/server/src/auth/sso/microsoft.rs#L21-L36)
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)
- [microsoft.rs:239-266](file://rust/crates/server/src/auth/sso/microsoft.rs#L239-L266)

## Attribute Mapping

### Microsoft-Specific Fields Consumed
| Microsoft Graph field | Usage in Nudge | Validation rule |
|---|---|---|
| `userPrincipalName` | Primary email address | Must be non-empty; otherwise the profile is rejected. |
| `givenName` | First name | Optional; empty values become missing. |
| `surname` | Last name | Optional; empty values become missing. |

### Field That Is Not Mapped
Although test fixtures and Microsoft objects often contain `object_id`, `mail`, and `displayName`, this repository’s profile mapper does not consume:
- `object_id` from Graph.
- The raw `mail` property.
- `displayName` as a full name field.

Consequently, documentation or future development should not treat `object_id` as the application’s principal identifier unless new mapping code is added.

### Internal Profile Model
```mermaid
classDiagram
    class SocialProfile {
        +string email
        +string first_name
        +string last_name
    }
```

**Diagram sources**
- [flow.rs:15-24](file://rust/crates/server/src/auth/sso/flow.rs#L15-L24)

### Mapping Rules Summary
```mermaid
flowchart TD
    GraphObject["Microsoft Graph user object"] --> UPN["Extract 'userPrincipalName'"]
    UPN --> ValidUPN{"Non-empty?"}
    ValidUPN -->|No| Reject["INVALID_INPUT: User principal name not found"]
    ValidUPN -->|Yes| Email["Normalize to lowercase email"]
    GraphObject --> GivenName["Optional 'givenName'"]
    GraphObject --> Surname["Optional 'surname'"]
    Email --> Final["SocialProfile"]
    GivenName --> Final
    Surname --> Final
```

**Diagram sources**
- [microsoft.rs:21-36](file://rust/crates/server/src/auth/sso/microsoft.rs#L21-L36)
- [flow.rs:464-520](file://rust/crates/server/src/auth/sso/flow.rs#L464-L520)
- [microsoft.rs:239-266](file://rust/crates/server/src/auth/sso/microsoft.rs#L239-L266)

**Section sources**
- [flow.rs:15-24](file://rust/crates/server/src/auth/sso/flow.rs#L15-L24)
- [microsoft.rs:21-36](file://rust/crates/server/src/auth/sso/microsoft.rs#L21-L36)
- [microsoft.rs:239-266](file://rust/crates/server/src/auth/sso/microsoft.rs#L239-L266)

## Troubleshooting Guide

### Symptom: Microsoft Auth Is Treated as Disabled
**Likely causes:**
- `AUTH_MICROSOFT_ENABLED` is missing, empty, or falsy.
- Any of `AUTH_MICROSOFT_CLIENT_ID`, `AUTH_MICROSOFT_CLIENT_SECRET`, `AUTH_MICROSOFT_CALLBACK_URL` is missing.

**Checks:**
- Confirm the provider is enabled by `is_flag`.
- Inspect whether `MicrosoftSsoConfig::from_env` returns `Some`.
- Review logs around the Microsoft route handler returning the “Microsoft auth is not enabled” redirect.

**Section sources**
- [config.rs:35-53](file://rust/crates/server/src/auth/sso/config.rs#L35-L53)
- [microsoft.rs:143-199](file://rust/crates/server/src/auth/sso/microsoft.rs#L143-L199)

### Symptom: Token Exchange Fails
**Likely causes:**
- Incorrect redirect URI configuration.
- Invalid or expired client secret.
- Network connectivity to `login.microsoftonline.com`.
- Outbound security policy blocking the Microsoft endpoint.

**Checks:**
- Ensure the configured callback URL exactly matches the redirect registered in the Microsoft app.
- Validate environment variable values for trailing whitespace or incorrect quoting.
- Confirm the secure HTTP client policy does not block the endpoint.

**Section sources**
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)

### Symptom: Graph User Info Request Fails
**Likely causes:**
- Missing or insufficient Graph scopes.
- Missing or denied `User.Read` permission.
- User object missing required attributes.
- Network issues reaching Microsoft Graph.

**Checks:**
- Ensure `User.Read` is included in API permissions.
- Verify Graph returns `userPrincipalName`.
- Confirm timeout or network errors surface as OAuth access-denied or internal errors in the handler.

**Section sources**
- [microsoft.rs:97-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L97-L128)
- [microsoft.rs:239-266](file://rust/crates/server/src/auth/sso/microsoft.rs#L239-L266)

### Symptom: Missing `userPrincipalName` Blocks Sign-In
**Cause:**
The profile mapper rejects absent or empty `userPrincipalName` because the flow depends on it as the normalized email.

**Fixes:**
- Adjust Microsoft app configuration to emit `userPrincipalName`.
- Ensure Microsoft Graph has permission to read the user principal name.
- Avoid adding custom mappings that bypass the required check until the flow is updated.

**Section sources**
- [microsoft.rs:21-36](file://rust/crates/server/src/auth/sso/microsoft.rs#L21-L36)
- [microsoft.rs:239-266](file://rust/crates/server/src/auth/sso/microsoft.rs#L239-L266)

### Symptom: User Cannot Join or Create Workspaces During SSO
**Likely causes:**
- `IS_MULTIWORKSPACE_ENABLED` disabled while expecting free signup.
- Workspace creation restricted to server admins.
- User lacks invitation or approved domain membership.
- Public invite link disabled for the target workspace.

**Checks:**
- Evaluate `assert_sign_up_without_workspace_allowed`.
- Inspect workspace existence, public invite link setting, and invitation status.
- Review approved domain configuration when email verification is required.

**Section sources**
- [flow.rs:340-464](file://rust/crates/server/src/auth/sso/flow.rs#L340-L464)
- [flow.rs:620-900](file://rust/crates/server/src/auth/sso/flow.rs#L620-L900)

### Debugging Tools Available in Tests
The Microsoft module includes unit tests demonstrating:
- Blocked private-range outbound requests through the secure HTTP policy.
- Correct `profile_from_graph_user` behavior for valid Microsoft Graph JSON.
- Errors when `userPrincipalName` is missing or empty.
- Authorize URL composition details.

These are valuable templates for writing debugging assertions against real inputs.

**Section sources**
- [microsoft.rs:201-284](file://rust/crates/server/src/auth/sso/microsoft.rs#L201-L284)

## License, Compliance, and Enterprise Deployment Patterns

### License Requirements
This repository does not enforce Microsoft licensing checks. Licensing behavior is controlled by Microsoft Entra ID, application registrations, Conditional Access, and Microsoft Graph entitlements. Administrators should follow Microsoft’s own guidance:
- Ensure users hold the licenses required for Entra ID features used by the organization.
- Ensure API permissions and admin consent satisfy organizational compliance.
- Do not infer application license eligibility from Nudge alone.

### Compliance Considerations
Compliance-relevant characteristics observable in this codebase include:
- Outbound HTTP traffic is sent through a guarded secure HTTP client with timeouts.
- The Microsoft identity endpoint uses the common multi-tenant URL.
- Profiles are mapped conservatively: only a subset of Graph fields are used.
- Sensitive credentials live in environment variables referenced by `MicrosoftSsoConfig`.
- Session and token behavior are governed by the core token system.

This section should not be interpreted as a Microsoft license compliance statement; organizations must validate their own deployment against applicable regulatory requirements.

### Enterprise Deployment Patterns
Recommended enterprise practices consistent with the implementation:
- Pin trusted environments by validating callback URLs.
- Centralize configuration via deployment secrets management.
- Enable Conditional Access requiring device compliance and MFA at the Microsoft level, since Nudge does not evaluate Conditional Access.
- Use invitations or workspace approval policies when allowing broad social SSO access.
- Audit `AuthProvider::Microsoft` in tokens to identify accounts authenticated via Microsoft.
- Use approved domain lists cautiously and enable email verification requirements where appropriate.

**Section sources**
- [microsoft.rs:13-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L13-L19)
- [tokens.rs:12-86](file://rust/crates/server/src/auth/tokens.rs#L12-L86)
- [flow.rs:340-464](file://rust/crates/server/src/auth/sso/flow.rs#L340-L464)

## Operational Checklist

### Before Enabling Microsoft SSO
- [ ] Register a web application in Microsoft Entra ID.
- [ ] Add a redirect URI equal to `AUTH_MICROSOFT_CALLBACK_URL`.
- [ ] Configure `User.Read` permission and grant admin consent if required.
- [ ] Set `AUTH_MICROSOFT_ENABLED`, `AUTH_MICROSOFT_CLIENT_ID`, `AUTH_MICROSOFT_CLIENT_SECRET`, and `AUTH_MICROSOFT_CALLBACK_URL`.
- [ ] Confirm outbound traffic can reach Microsoft Identity and Microsoft Graph.

### After Enabling Microsoft SSO
- [ ] Verify that the authorization redirect points to the common endpoint.
- [ ] Confirm token exchange succeeds and Graph `/me` returns the user object.
- [ ] Verify that `userPrincipalName` resolves to the intended email.
- [ ] Ensure the expected workspace is selected for the user.
- [ ] Validate that new user signup behavior matches `IS_MULTIWORKSPACE_ENABLED` and workspace creation limits.
- [ ] Test edge cases: missing `userPrincipalName`, revoked permissions, malformed callback, and private-network blocking.

**Section sources**
- [microsoft.rs:13-19](file://rust/crates/server/src/auth/sso/microsoft.rs#L13-L19)
- [microsoft.rs:59-128](file://rust/crates/server/src/auth/sso/microsoft.rs#L59-L128)
- [microsoft.rs:239-284](file://rust/crates/server/src/auth/sso/microsoft.rs#L239-L284)
- [config.rs:35-71](file://rust/crates/server/src/auth/sso/config.rs#L35-L71)

## Conclusion
The Nudge server’s Microsoft Entra ID integration is a focused OAuth-plus-Graph flow. It authenticates users against Microsoft’s common endpoint, retrieves a minimal profile from `/v1.0/me`, maps it into an internal email-first social profile, and delegates all account and workspace lifecycle decisions to the shared SSO flow engine.

Important boundaries:
- Workspace routing is not performed by Microsoft tenant or domain claims.
- Group membership and enterprise context enrichment are not implemented.
- Attribute mapping intentionally uses only a small set of Graph fields.
- Security relies on Microsoft-side Conditional Access and tenant policy, not on Nudge evaluating Conditional Access itself.

For deployments needing richer attributes, group-based access control, or stricter Entra-driven routing, additional implementation is required beyond the files analyzed here.