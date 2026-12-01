# Google OAuth Integration

<cite>
**Referenced Files in This Document **
- [README.md](file://README.md)
- [google.rs](file://rust/crates/server/src/auth/sso/google.rs)
- [config.rs](file://rust/crates/server/src/auth/sso/config.rs)
- [flow.rs](file://rust/crates/server/src/auth/sso/flow.rs)
- [oidc.rs](file://rust/crates/server/src/auth/sso/oidc.rs)
- [saml.rs](file://rust/crates/server/src/auth/sso/saml.rs)
- [microsoft.rs](file://rust/crates/server/src/auth/sso/microsoft.rs)
- [sso.rs](file://rust/crates/server/src/auth/sso.rs)
- [service.rs](file://rust/crates/server/src/auth/service.rs)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Privacy and Security Notes
10. Workspace Assignment Strategies
11. Account Linking and Migration Behavior
12. Conclusion

## Introduction
This document explains how to integrate Google OAuth with Nudge’s server-side authentication system. It covers configuring a Google Cloud project, setting the required environment variables, choosing scopes, mapping Google profile fields into Nudge’s user model, understanding workspace assignment behavior during sign-in or sign-up, and troubleshooting common Google OAuth errors.

Nudge supports password authentication alongside several SSO options, including Google OAuth, Microsoft OAuth, OpenID Connect, and SAML. The Google integration is implemented as an authorization-code flow that exchanges a temporary code for an access token, reads verified user info from Google, then either signs in an existing user or creates a new one according to server-wide signup policies.

**Section sources**
- [README.md:38-109](file://README.md#L38-L109)
- [README.md:124-159](file://README.md#L124-L159)

## Project Structure
Google OAuth support lives inside the Rust backend crate under `rust/crates/server`. The relevant files are grouped in `src/auth/sso`:

| Area | Responsibility |
|---|---|
| `sso.rs` | HTTP routes for `/auth/google`, `/auth/google/redirect`, the shared SSO exchange endpoint, redirects, and URL helpers |
| `google.rs` | Google-specific authorize URL building, token exchange, user-info fetch, profile mapping, error handling |
| `config.rs` | Environment-based configuration loading and feature flags used across Google, Microsoft, OIDC, and SAML |
| `flow.rs` | Shared social SSO workflow: finding users, creating users, issuing SSO exchange tokens, resolving workspaces, invitation checks |
| `state_store.rs` | State storage primitives referenced by Google/Microsoft/OIDC/SAML flows |
| `oidc.rs`, `saml.rs`, `microsoft.rs` | Related identity providers sharing parts of the social SSO pattern |

```mermaid
graph TB
  Browser["Browser"]
  Router["Auth router<br/>/auth/google<br/>/auth/google/redirect"]
  Google["Google OAuth handler<br/>google.rs"]
  Config["SOS configuration<br/>config.rs"]
  Flow["Shared social SSO workflow<br/>flow.rs"]
  Tokens["Token issuer<br/>session & JWT layer"]
  DB["Postgres core schema"]

  Browser --> Router
  Router --> Google
  Google --> Config
  Google --> Flow
  Flow --> Tokens
  Flow --> DB
```

**Diagram sources**
- [sso.rs:107-136](file://rust/crates/server/src/auth/sso.rs#L107-L136)
- [google.rs:28-95](file://rust/crates/server/src/auth/sso/google.rs#L28-L95)
- [flow.rs:432-523](file://rust/crates/server/src/auth/sso/flow.rs#L432-L523)

**Section sources**
- [sso.rs:107-136](file://rust/crates/server/src/auth/sso.rs#L107-L136)
- [sso.rs:15-41](file://rust/crates/server/src/auth/sso.rs#L15-L41)

## Core Components

### Google OAuth Handler
The Google handler implements the standard OpenID Connect authorization-code flow:
- Builds an authorization URL pointing at Google’s account server.
- Redirects the browser to Google when signing in.
- Receives the callback at `/auth/google/redirect`.
- Exchanges the authorization code for an access token.
- Reads the userinfo endpoint to confirm the email and name fields.
- Hands the resulting social profile to the shared SSO workflow.

Key implementation points:
- Authorization endpoint URL: `https://accounts.google.com/o/oauth2/v2/auth`
- Token exchange URL: `https://oauth2.googleapis.com/token`
- Userinfo endpoint URL: `https://www.googleapis.com/oauth2/v3/userinfo`
- Scopes: `email` and `profile`
- Access type is set to offline and `select_account` prompting is enabled.

Profile mapping rules:
- Email is required and must be non-empty.
- Email verification status is checked; boolean `true` and string `"true"` both pass.
- First name comes from `given_name`.
- Last name comes from `family_name`.
- Google avatar (`picture`) is not mapped into Nudge’s internal profile model.

Error behavior:
- An explicit `access_denied` from Google is converted into a user-facing authentication error.
- Missing code, failed token exchange, or unsuccessful userinfo response produces a structured OAuth access-denied-style error rather than exposing raw provider details.

**Section sources**
- [google.rs:1-100](file://rust/crates/server/src/auth/sso/google.rs#L1-L100)
- [google.rs:201-229](file://rust/crates/server/src/auth/sso/google.rs#L201-L229)

### Configuration Loading
Google OAuth is opt-in through environment variables:
- `AUTH_GOOGLE_ENABLED` must be truthy to enable the provider.
- When enabled, the server requires `AUTH_GOOGLE_CLIENT_ID`, `AUTH_GOOGLE_CLIENT_SECRET`, and `AUTH_GOOGLE_CALLBACK_URL`.

If the configuration is absent, `/auth/google` and its redirect route return a frontend-friendly error redirect saying Google authentication is not enabled. This prevents broken buttons from starting incomplete flows.

Related environment settings affect broader SSO behavior:
- `IS_EMAIL_VERIFICATION_REQUIRED` controls whether approved domain checks matter in the shared SSO flow.
- `IS_MULTIWORKSPACE_ENABLED` allows users to create additional workspaces under configured policy.
- `IS_WORKSPACE_CREATION_LIMITED_TO_SERVER_ADMINS` restricts automatic first-workspace creation.

Configuration parsing ignores empty strings and treats only exact truthy values like `true` or `1` as enabled flags.

**Section sources**
- [config.rs:1-71](file://rust/crates/server/src/auth/sso/config.rs#L1-L71)

### Shared Social SSO Workflow
After Google validates the user and returns verified profile data, control moves to the shared SSO workflow. This workflow handles the business logic rather than leaving it scattered in provider handlers.

Main responsibilities:
- Normalize the incoming email to lowercase.
- Find an existing Nudge user by normalized email.
- Determine whether this is a workspace-less welcome flow or a workspace-targeted sign-in/sign-up flow.
- For workspace-less sign-in/sign-up:
  - Validate whether anonymous signup is allowed.
  - Create the user on first login if needed.
  - Issue a short-lived SSO exchange token tied to the chosen auth provider.
  - Redirect to the frontend welcome page.
- For workspace-focused flows:
  - Resolve the destination workspace.
  - Complete workspace sign-in or workspace sign-up, consuming invitations where applicable.

```mermaid
sequenceDiagram
  participant Browser as "Browser"
  participant Routes as "Auth router"
  participant Google as "Google handler"
  participant GoogleApi as "Google OAuth API"
  participant Flow as "Shared SSO flow"
  participant Frontend as "Nudge frontend"

  Browser->>Routes: GET /auth/google
  Routes->>Google: auth_start()
  Google-->>Browser: Redirect to Google authorization URL

  GoogleApi-->>Routes: GET /auth/google/redirect?code=...&state=...
  Routes->>Google: auth_redirect()
  Google->>GoogleApi: Exchange code for access token
  Google->>GoogleApi: Fetch /userinfo
  Google->>Flow: sign_in_up_with_social_sso(profile)
  Flow-->>Frontend: Redirect to welcome or verify page
```

**Diagram sources**
- [sso.rs:107-136](file://rust/crates/server/src/auth/sso.rs#L107-L136)
- [google.rs:96-229](file://rust/crates/server/src/auth/sso/google.rs#L96-L229)
- [flow.rs:432-523](file://rust/crates/server/src/auth/sso/flow.rs#L432-L523)

**Section sources**
- [flow.rs:29-35](file://rust/crates/server/src/auth/sso/flow.rs#L29-L35)
- [flow.rs:432-523](file://rust/crates/server/src/auth/sso/flow.rs#L432-L523)

## Architecture Overview
Nudge’s authentication subsystem separates route registration, provider-specific networking, shared workflow logic, and session/JWT issuance. Google is one among multiple identity providers, which lets us reuse workspace resolution and user management without duplicating them per provider.

```mermaid
classDiagram
    class AuthRouter {
        +routes "/auth/google"
        +routes "/auth/google/redirect"
        +routes "/auth/sso/exchange-token"
        +redirect_response(location)
        +percent_encode(raw)
    }

    class GoogleHandler {
        +build_authorize_url(config, state)
        +profile_from_user_info(user_info)
        +exchange_code_for_tokens(code)
        +fetch_user_info(access_token)
    }

    class GoogleConfig {
        +client_id
        +client_secret
        +callback_url
        +from_env()
    }

    class SsoFlow {
        +sign_in_up_with_social_sso(profile, state, provider)
        +find_existing_user(email)
        +create_user(email, profile, locale, grant_admin)
        +issue_sso_exchange_token(user_id, provider)
        +resolve_workspace_for_sign_in_up(workspace_id, invite_hash)
    }

    AuthRouter --> GoogleHandler : "handles HTTP callbacks"
    GoogleHandler --> GoogleConfig : "reads environment config"
    GoogleHandler --> SsoFlow : "delegates login/signup/workspaces"
```

**Diagram sources**
- [sso.rs:15-41](file://rust/crates/server/src/auth/sso.rs#L15-L41)
- [sso.rs:107-136](file://rust/crates/server/src/auth/sso.rs#L107-L136)
- [google.rs:17-145](file://rust/crates/server/src/auth/sso/google.rs#L17-L145)
- [config.rs:9-41](file://rust/crates/server/src/auth/sso/config.rs#L9-L41)
- [flow.rs:432-523](file://rust/crates/server/src/auth/sso/flow.rs#L432-L523)

## Detailed Component Analysis

### Google Profile Mapping
Google’s userinfo response is treated as flexible JSON because Google may add or change fields over time. Only three fields are consumed:

| Google field | Nudge internal field | Rule |
|---|---:|---|
| `email` | `user.email` | Required, trimmed, and checked for emptiness |
| `given_name` | `user.firstName` | Optional |
| `family_name` | `user.lastName` | Optional |
| `email_verified` | Authentication gate | Must be `true` or the string `"true"` |
| `name`, `picture`, `sub` | Not stored by the SSO profile mapper | Ignored by profile mapping |

Avatar handling has two parts:
1. **Incoming mapping**: The profile structure does not include an avatar field, so Google’s `picture` is not transferred to Nudge’s internal profile model during OAuth.
2. **User creation**: The database insert stores first name and last name but no avatar URL.

A unit test confirms that the normal Google userinfo shape maps email, first name, and last name successfully. Another test confirms that missing emails, empty emails, or unverified emails reject the request with an `EMAIL_NOT_VERIFIED` error.

**Section sources**
- [google.rs:27-83](file://rust/crates/server/src/auth/sso/google.rs#L27-L83)
- [flow.rs:483-502](file://rust/crates/server/src/auth/sso/flow.rs#L483-L502)
- [google.rs:201-374](file://rust/crates/server/src/auth/sso/google.rs#L201-L374)

### Authorization and Callback Control Flow
Google’s redirect may carry `error=access_denied`. The handler converts this directly into an authentication error. A successful redirect must include an authorization code and a state value; otherwise the request fails validation early.

The callback uses a shared state object carrying optional workspace targeting information such as `workspaceId`, `workspaceInviteHash`, locale, return path, action, and billing checkout state. These values let Nudge preserve post-login navigation while keeping sensitive data encoded and bound to the flow.

HTTP requests to Google are made through Nudge’s guarded secure HTTP client, which enforces network access policy. Tests assert that loopback addresses and cloud metadata endpoints are blocked during normal operation.

```mermaid
flowchart TD
  Start(["Google redirect"]) --> CheckError{"Google reports error?"}
  CheckError -->|Yes| Deny["Return OAuth access denied"]
  CheckError -->|No| ParseState["Decode state and extract authorization code"]
  ParseState --> ValidCode{"Authorization code present?"}
  ValidCode -->|No| InvalidInput["Return invalid input error"]
  ValidCode -->|Yes| ExchangeTokens["Exchange code for access token"]
  ExchangeTokens --> UserInfo["Fetch verified Google user info"]
  UserInfo --> ValidateProfile["Check email verified and non-empty"]
  ValidateProfile -->|Rejected| EmailNotVerified["Return EMAIL_NOT_VERIFIED"]
  ValidateProfile -->|Accepted| CallFlow["Call shared SSO workflow"]
```

**Diagram sources**
- [google.rs:201-229](file://rust/crates/server/src/auth/sso/google.rs#L201-L229)

**Section sources**
- [google.rs:100-145](file://rust/crates/server/src/auth/sso/google.rs#L100-L145)
- [google.rs:146-229](file://rust/crates/server/src/auth/sso/google.rs#L146-L229)

## Dependency Analysis
Google OAuth depends on other auth layers, not just external APIs:

- **Routes**: Mounted under `/auth/google` and `/auth/google/redirect`.
- **Environment config**: Provider activation and credential loading come from environment variables.
- **Network layer**: Google endpoints are called via the shared secure HTTP client.
- **Workflow layer**: The social profile is handled by shared sign-in/sign-up logic.
- **Database layer**: Existing user lookup, user creation, workspace lookup, invitation lookup, and membership checks use Postgres queries against Nudge’s core schema.
- **Token layer**: After successful authentication, the system issues SSO exchange tokens, workspace-agnostic access tokens, refresh tokens, and session cookies.

```mermaid
graph LR
  GoogleCfg["ENV:<br/>AUTH_GOOGLE_*"] --> GoogleH["Google handler"]
  Browser["Browser"] --> Route["/auth/google* routes"]
  Route --> GoogleH
  GoogleH --> SecureHttp["Secure HTTP client"]
  SecureHttp --> GoogleApi["Google OAuth endpoints"]
  GoogleH --> SsoFlow["Social SSO flow"]
  SsoFlow --> Postgres["Postgres core schema"]
  SsoFlow --> Tokens["Access & refresh tokens"]
  Tokens --> Browser
```

**Diagram sources**
- [config.rs:23-41](file://rust/crates/server/src/auth/sso/config.rs#L23-L41)
- [google.rs:84-145](file://rust/crates/server/src/auth/sso/google.rs#L84-L145)
- [flow.rs:483-502](file://rust/crates/server/src/auth/sso/flow.rs#L483-L502)

**Section sources**
- [sso.rs:107-136](file://rust/crates/server/src/auth/sso.rs#L107-L136)
- [config.rs:23-41](file://rust/crates/server/src/auth/sso/config.rs#L23-L41)
- [google.rs:84-145](file://rust/crates/server/src/auth/sso/google.rs#L84-L145)
- [flow.rs:107-208](file://rust/crates/server/src/auth/sso/flow.rs#L107-L208)

## Performance Considerations
- Token exchange and userinfo requests have a fixed timeout. Failed upstream communication should fail fast rather than blocking workers indefinitely.
- The secure HTTP client is reused across handlers.
- OIDC support includes discovery-document caching, demonstrating a pattern useful for any idempotent external lookups.
- No heavy profile transformation is performed beyond minimal field extraction and validation.
- Google requests are validated early, reducing unnecessary downstream work.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Prerequisites Checklist
1. Enable Google OAuth in Google Cloud Console.
2. Create an OAuth client ID for your application.
3. Add your Nudge server’s public callback URL to authorized redirect URIs: `/auth/google/redirect`.
4. Make sure the client secret is correct and scoped to your Google Cloud project.
5. Set all required environment variables:
   - `AUTH_GOOGLE_ENABLED=true`
   - `AUTH_GOOGLE_CLIENT_ID=<your-client-id>`
   - `AUTH_GOOGLE_CLIENT_SECRET=<your-client-secret>`
   - `AUTH_GOOGLE_CALLBACK_URL=https://your-nudge-server/auth/google/redirect`
6. Ensure Nudge can reach Google’s OAuth endpoints and that outbound TLS works.

### Common Google-Specific Errors

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Google says “auth is not enabled” | `AUTH_GOOGLE_ENABLED` is unset or false | Set the flag to `true` |
| Missing client credentials | One or more `AUTH_GOOGLE_CLIENT_ID`/`SECRET`/`CALLBACK_URL` missing | Configure all three required variables |
| “Missing authorization code” | Browser did not receive the authorization code after Google callback | Check redirect URI configuration and browser history |
| Google says `access_denied` | User canceled consent or provider denied the request | Verify scopes, redirect URI, and corporate access policy |
| Token exchange fails | Wrong client secret, wrong redirect URI, expired code, or incorrect scope | Recheck Google Cloud Console settings and Nudge env vars |
| Userinfo returns empty or invalid email | Google returned an unverified or malformed response | Ask user to verify email in Google |
| Email not verified error | Google userinfo has `email_verified=false` or no email | Require verified emails or adjust organizational policy |

### Error Codes from Code Paths
- `EMAIL_NOT_VERIFIED`: Returned when Google does not report a verified non-empty email.
- `OAUTH_ACCESS_DENIED`: Used broadly when Google rejects the request, denies access, or returns an unsuccessful token/userinfo response.
- Invalid input errors: Returned for missing authorization codes or malformed request parameters.

```mermaid
flowchart TD
  Problem["Google OAuth failure"] --> Env["Check AUTH_GOOGLE_* environment variables"]
  Env --> Gcloud["Check Google Cloud Console settings"]
  Gcloud --> Redirect["Confirm /auth/google/redirect is authorized"]
  Gcloud --> Scope["Confirm email and profile scopes are requested"]
  Env --> Network["Verify Nudge can call Google OAuth endpoints"]
  Network --> Result["Restart or redeploy with corrected configuration"]
```

**Diagram sources**
- [config.rs:23-41](file://rust/crates/server/src/auth/sso/config.rs#L23-L41)
- [google.rs:17-48](file://rust/crates/server/src/auth/sso/google.rs#L17-L48)

**Section sources**
- [google.rs:17-48](file://rust/crates/server/src/auth/sso/google.rs#L17-L48)
- [google.rs:49-95](file://rust/crates/server/src/auth/sso/google.rs#L49-L95)
- [config.rs:23-41](file://rust/crates/server/src/auth/sso/config.rs#L23-L41)

## Privacy and Security Notes

- **Data minimization**: Google’s userinfo response is parsed as JSON, but Nudge only extracts email, given name, family name, and verification status. Other fields such as avatar or full display name are not part of the mapped profile.
- **Email verification**: By default, the Google handler requires `email_verified` to be truthy before accepting the profile.
- **State encoding**: SSO state carries optional routing parameters, not secrets. It is intended to preserve navigation hints and target workspace information during the OAuth round trip.
- **Network safety**: The secure HTTP client enforces policies that block local loopback and well-known insecure destinations, protecting the OAuth handshake from SSRF-like patterns.
- **Token lifecycle**: The SSO exchange token is stored with a TTL and consumed atomically. It enables the frontend to complete login securely without embedding long-lived provider credentials.
- **Privacy recommendation**: Treat the client secret as production-sensitive configuration. Avoid logging it and rotate it in Google Cloud Console if it is exposed.

**Section sources**
- [google.rs:27-83](file://rust/crates/server/src/auth/sso/google.rs#L27-L83)
- [google.rs:84-145](file://rust/crates/server/src/auth/sso/google.rs#L84-L145)
- [flow.rs:53-99](file://rust/crates/server/src/auth/sso/flow.rs#L53-L99)
- [flow.rs:107-190](file://rust/crates/server/src/auth/sso/flow.rs#L107-L190)

## Workspace Assignment Strategies

### Automatic Workspaceless Welcome
When no workspace is explicitly targeted in the OAuth state, Nudge attempts a regular sign-in or sign-up:
- If the email already exists, it logs in the existing account.
- If the email does not exist, it checks whether signup is allowed based on deployment policy.
- If signup is allowed, it creates a new Nudge user and issues an SSO exchange token for frontend welcome completion.

By default, the first user becomes a server administrator if there is already another server admin. This helps avoid a locked-out deployment when enabling SSO for the first time.

### Workspace-Targeted Sign-In or Sign-Up
When the OAuth state contains a workspace identifier or invite hash, Nudge resolves that workspace and performs a workspace-scoped sign-in or sign-up:
- Workspace resolution prefers an invite hash over an explicit workspace ID.
- The workflow checks invitations before allowing signup into that workspace.
- Invitation consumption is part of completing the workspace sign-in/sign-up path.

### Approved Domain Restrictions
Workspace assignment can be influenced by approved domains:
- `IS_EMAIL_VERIFICATION_REQUIRED` controls whether approved domain checks apply in this path.
- When enabled, Nudge checks the `approvedAccessDomain` table for a validated domain matching the Google user’s email domain.
- This mechanism lets administrators restrict workspace access to specific Google domains instead of allowing any personal Gmail address.

### Multiworkspace and Signup Restrictions
Server-level configuration determines whether users may independently create or enter additional workspaces:
- `IS_MULTIWORKSPACE_ENABLED` relaxes signup restrictions under configured policy.
- `IS_WORKSPACE_CREATION_LIMITED_TO_SERVER_ADMINS` limits automatic workspace creation unless overridden by multiworkspace settings.

These controls are evaluated before creating a first user without an explicit workspace destination.

```mermaid
flowchart TD
  Entry["Google profile received"] --> Targeted{"Workspace id or invite hash provided?"}
  Targeted -->|No| NormalLogin["Find existing user or check signup policy"]
  NormalLogin --> Allowed{"Signup allowed?"}
  Allowed -->|No| DenyNew["Deny automatic signup"]
  Allowed -->|Yes| CreateUser["Create user and issue SSO exchange token"]
  Targeted -->|Yes| ResolveWs["Resolve workspace by invite or ID"]
  ResolveWs --> InviteCheck["Validate invitation if present"]
  InviteCheck --> CompleteWorkspace["Complete workspace sign-in or sign-up"]
```

**Diagram sources**
- [flow.rs:483-523](file://rust/crates/server/src/auth/sso/flow.rs#L483-L523)
- [flow.rs:192-253](file://rust/crates/server/src/auth/sso/flow.rs#L192-L253)
- [flow.rs:356-409](file://rust/crates/server/src/auth/sso/flow.rs#L356-L409)
- [config.rs:53-71](file://rust/crates/server/src/auth/sso/config.rs#L53-L71)

**Section sources**
- [flow.rs:432-523](file://rust/crates/server/src/auth/sso/flow.rs#L432-L523)
- [flow.rs:192-253](file://rust/crates/server/src/auth/sso/flow.rs#L192-L253)
- [flow.rs:356-409](file://rust/crates/server/src/auth/sso/flow.rs#L356-L409)
- [config.rs:53-71](file://rust/crates/server/src/auth/sso/config.rs#L53-L71)

## Account Linking and Migration Behavior

### Existing Password Users
For existing Nudge users with email accounts:
- The shared flow looks up the user by normalized email.
- Existing user records include information about whether a password hash is present.
- When the existing user is found, the flow continues sign-in or workspace signing without replacing their password.

Because the profile-mapping function does not store avatar URLs, changing from password authentication to Google SSO will not automatically update a saved avatar even if the user already had one elsewhere in Nudge’s metadata.

### New Google SSO Users
For first-time Google users:
- Nudge inserts a new user with the verified email, first name, last name, locale, and default admin capabilities depending on whether another admin already exists.
- The inserted account is considered email verified within this flow.
- The account is then linked to the Google identity through the authenticated SSO session and subsequent token issuance.

### Migrating from Password to Google SSO
Recommended operational steps:
1. Keep password authentication enabled temporarily so existing users remain able to sign in.
2. Configure Google OAuth credentials and activate the provider.
3. Test with controlled accounts before rolling out organizationally.
4. Use approved domains if you want to restrict access to an organizational Google Workspace domain.
5. Communicate to users that signing in through Google will use the same Nudge account based on email address.
6. Monitor for users who have the same email registered under different names; ensure the expected first/last name migration behavior matches organizational expectations.
7. Retire password-only authentication after verifying SSO behavior and backup paths.

There is no dedicated “link existing password account to Google” endpoint visible in the analyzed files. Existing password accounts are matched by email during OAuth, so migration is primarily operational and policy-driven rather than a programmatic account merger.

**Section sources**
- [flow.rs:254-291](file://rust/crates/server/src/auth/sso/flow.rs#L254-L291)
- [flow.rs:483-502](file://rust/crates/server/src/auth/sso/flow.rs#L483-L502)
- [google.rs:27-83](file://rust/crates/server/src/auth/sso/google.rs#L27-L83)

## Conclusion
Nudge’s Google OAuth integration follows a clean separation of concerns: a small provider-specific handler forwards verified profile data to a shared authentication workflow that manages users, workspaces, invitations, and tokens. Administrators configure the provider through environment variables and Google Cloud Console settings. Users with verified Google accounts are mapped to Nudge accounts by email, with first name and last name optionally populated from Google’s profile. Avatar data is not persisted from Google during this flow.

To deploy safely:
- Enable Google OAuth only after environment variables and redirect URIs are correct.
- Restrict access using approved domains when appropriate.
- Test workspace assignment behavior with invites and direct workspace links.
- Treat credential changes as coordinated rollouts when migrating from passwords to Google SSO.

[No sources needed since this section summarizes without analyzing specific files]