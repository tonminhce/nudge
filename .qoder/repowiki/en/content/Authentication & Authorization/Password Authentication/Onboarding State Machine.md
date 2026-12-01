# Onboarding State Machine

<cite>
**Referenced Files in This Document**   
- [onboarding.rs](file://rust/crates/server/src/auth/onboarding.rs)
- [account_tokens.rs](file://rust/crates/server/src/auth/account_tokens.rs)
- [workspace_membership.rs](file://rust/crates/server/src/auth/workspace_membership.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [service.rs](file://rust/crates/server/src/metadata/api/service.rs)
- [account-tokens.inc.sh](file://rust/tools/e2e/account-tokens.inc.sh)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Account Email Verification](#account-email-verification)
3. [Onboarding State Model](#onboarding-state-model)
4. [Pending Step Constants and Persistence](#pending-step-constants-and-persistence)
5. [Variable Merge Precedence](#variable-merge-precedence)
6. [Status Resolution Priority](#status-resolution-priority)
7. [GraphQL Current-User Exposure](#graphql-current-user-exposure)
8. [SSO Join Flow](#sso-join-flow)
9. [Component Diagram](#component-diagram)
10. [Data Flow Sequence](#data-flow-sequence)
11. [Known Limitations and Edge Cases](#known-limitations-and-edge-cases)
12. [Troubleshooting Guide](#troubleshooting-guide)
13. [Conclusion](#conclusion)

## Introduction
This document describes the onboarding subsystem implemented in `rust/crates/server/src/auth/onboarding.rs` and its integration with the email verification flow implemented in `rust/crates/server/src/auth/account_tokens.rs`. It explains how pending steps are represented, where they are persisted, how user-scoped, workspace-scoped, and workspace-user-scoped variables are merged, how the final onboarding status is computed, and how the result is exposed through the GraphQL `currentUser` query.

The onboarding state machine controls whether a user should see workflow screens for account connection, profile creation, or team invitation, and it defers to workspace activation when applicable. The email verification endpoint is the consumer-facing operation that transitions an unverified user into an authenticated state while also writing the relevant onboarding signals during workspace join.

## Account Email Verification
The complete email-verification end-to-end path is exercised by `tools/e2e/account-tokens.inc.sh`. A disposable test user seeds a plaintext token, hashes it with SHA-256, inserts it as an `appToken` row of type `EMAIL_VERIFICATION_TOKEN`, and then calls `/auth/verify-email` with the plaintext value rather than manipulating the user record directly.

| Phase | Input | Verified behavior |
|---|---|---|
| Seeding | Plaintext token inserted only after hashing to `core.appToken.value` as `EMAIL_VERIFICATION_TOKEN` | Prevents exposing the real token in logs or databases. The server never stores the plaintext from `/auth/verify-email`. |
| Verify happy path | `/auth/verify-email` with matching plaintext token and email | Sets `isEmailVerified = true`, consumes and deletes the `appToken` row, returns the verified email plus a `loginToken`, and optionally joins the user to the target workspace. |
| Login-token exchange | `POST /auth/tokens` with the returned `loginToken` and workspace ID | Issues access tokens usable against normal API routes. |
| Replay rejection | Calling `/auth/verify-email` again with the same token | Returns 400 `EMAIL_ALREADY_VERIFIED`, because both the token was consumed and the user is already verified. |
| Unknown-token rejection | Call with a random plaintext string | Returns 403 `INVALID_TOKEN`. |
| Already-verified email rejection | Call for the same address again, even with different input | Returns 400 `EMAIL_ALREADY_VERIFIED`. |
| Resend gating | `POST /auth/resend-email-verification-token` for an already verified address | Returns 400 with either `EMAIL_VERIFICATION_NOT_REQUIRED` or `EMAIL_ALREADY_VERIFIED`. |

### Verification Validation Order
The handler follows this order:

1. Check whether the requested email has `isEmailVerified = true`. If so, return 400 `EMAIL_ALREADY_VERIFIED` immediately.
2. Look up `appToken` rows where `type = EMAIL_VERIFICATION_TOKEN` and `value = SHA-256(plain_token)`.
3. Reject a missing token with 403 `INVALID_TOKEN`.
4. Reject an expired token with 403 `TOKEN_EXPIRED`.
5. Extract the email from the token context and assert it matches the request body's email.
6. On success, update the user email if the token carries a different target email, set `isEmailVerified = true`, delete the single token row, and return a login token.

```mermaid
flowchart TD
    Start["/auth/verify-email"] --> AlreadyCheck{"isEmailVerified == true<br/>for requested email?"}
    AlreadyCheck -->|Yes| AlreadyVerified["Return 400 EMAIL_ALREADY_VERIFIED"]
    AlreadyCheck -->|No| Lookup["Find core.appToken<br/>where type = EMAIL_VERIFICATION_TOKEN<br/>and value = SHA-256(plaintext)"]
    Lookup --> ValidToken{"Token exists and not expired?"}
    ValidToken -->|No| InvalidToken["Return 403 INVALID_TOKEN or TOKEN_EXPIRED"]
    ValidToken --> ContextCheck{"Context email matches request email?"}
    ContextCheck -->|No| InvalidEmail["Return 400 INVALID_EMAIL"]
    ContextCheck --> Consume["Update email if context differs,<br/>set isEmailVerified = true,<br/>delete token row"]
    Consume --> Workspace{"Join workspace if invited?"}
    Workspace --> IssueLogin["Issue loginToken + workspace URLs"]
    IssueLogin --> Ok["Return 200 with verified user"]
```

**Diagram sources**
- [account_tokens.rs:304-374](file://rust/crates/server/src/auth/account_tokens.rs#L304-L374)
- [account_tokens.rs:544-598](file://rust/crates/server/src/auth/account_tokens.rs#L544-L598)
- [account_tokens.rs:381-413](file://rust/crates/server/src/auth/account_tokens.rs#L381-L413)

### End-to-End Evidence
The e2e script exercises all states in one disposable run:

- Lines 97–101 verify unknown-token rejection with a synthetic string, returning 403 `INVALID_TOKEN`.
- Lines 103–109 create the SHA-256 hash and insert it into `core.appToken` as `EMAIL_VERIFICATION_TOKEN`.
- Lines 111–126 call `/auth/verify-email`, assert 200, extract the returned email and `loginToken`, confirm `isEmailVerified = t`, verify that zero `EMAIL_VERIFICATION_TOKEN` rows remain, exchange the login token at `/auth/tokens`, and assert presence of the access token.
- Line 128 replays the consumed token and asserts 400 `EMAIL_ALREADY_VERIFIED`.
- Line 131 asserts 400 `EMAIL_ALREADY_VERIFIED` for a valid-shape request against the now-verified address.
- Lines 133–136 assert resend gating with either `EMAIL_VERIFICATION_NOT_REQUIRED` or `EMAIL_ALREADY_VERIFIED`.

**Section sources**
- [account_tokens.rs:304-413](file://rust/crates/server/src/auth/account_tokens.rs#L304-L413)
- [account_tokens.rs:544-600](file://rust/crates/server/src/auth/account_tokens.rs#L544-L600)
- [account_tokens.inc.sh:97-134](file://rust/tools/e2e/account-tokens.inc.sh#L97-L134)
- [TEST_RESULTS.md:557-577](file://rust/TEST_RESULTS.md#L557-L577)

## Onboarding State Model
The onboarding model uses three string-typed pending-step constants:

| Constant | String value | Meaning |
|---|---|---|
| `CONNECT_ACCOUNT_PENDING` | `ONBOARDING_CONNECT_ACCOUNT_PENDING` | User must connect their authentication account to this workspace. |
| `CREATE_PROFILE_PENDING` | `ONBOARDING_CREATE_PROFILE_PENDING` | User needs to create or complete a profile record inside the workspace. |
| `INVITE_TEAM_PENDING` | `ONBOARDING_INVITE_TEAM_PENDING` | Workspace-level step inviting additional team members. |

These constants are defined at module scope and are used both as persistence keys in the database variable store and by the caller components that mark work items during workspace membership transitions.

**Section sources**
- [onboarding.rs:7-11](file://rust/crates/server/src/auth/onboarding.rs#L7-L11)

## Pending Step Constants and Persistence
The subsystem exposes two persistence functions:

- `set_user_pending` writes a per-user pending flag.
- `set_workspace_pending` writes a workspace-wide pending flag.

Both write into the `core."keyValuePair"` table using the `USER_VARIABLE` type and the pending-step constant strings as keys. They use upsert semantics so repeated calls are idempotent: a later call updates the stored value and refreshes modification timestamps.

```mermaid
flowchart TD
    CallStart["Caller requests marking a pending step"] --> SelectScope{"Scope?"}
    SelectScope -->|Per user| SetUser["Call set_user_pending(user_id, workspace_id, key)"]
    SelectScope -->|Workspace-wide| SetWorkspace["Call set_workspace_pending(workspace_id, key)"]
    SetUser --> UpsertKV["Insert or update core.\"keyValuePair\" with USER_VARIABLE"]
    SetWorkspace --> UpsertKV
    UpsertKV --> Success["Pending step now included in onboarding_status query results"]
```

**Diagram sources**
- [onboarding.rs:27-73](file://rust/crates/server/src/auth/onboarding.rs#L27-L73)

### Persistence Details
- `set_user_pending` stores a row identified by `(userId, workspaceId)` and the pending key.
- `set_workspace_pending` stores a row where only `workspaceId` and `key` identify the entry; `userId` is expected to be `NULL` for workspace-level variables.
- Both operations insert `to_jsonb(true)` as the value.
- A helper `variable_is_true` checks whether a variable key maps to the boolean `true`, ignoring missing, non-boolean, or false values.

**Section sources**
- [onboarding.rs:27-73](file://rust/crates/server/src/auth/onboarding.rs#L27-L73)
- [onboarding.rs:203-207](file://rust/crates/server/src/auth/onboarding.rs#L203-L207)

## Variable Merge Precedence
The public `onboarding_status` query reads three categories of rows from `core."keyValuePair"`:

1. **Workspace-global:** rows matching `(userId IS NULL, workspaceId)`.
2. **Per-user global:** rows matching `(userId, workspaceId IS NULL)`.
3. **Workspace-scoped user override:** rows matching `(userId, workspaceId)`.

The rows are grouped into three intermediate maps:

| Map | Scopes covered | Role in precedence |
|---|---|---|
| `workspace_variables` | Workspace-global rows | Baseline for the workspace. |
| `user_variables` | Per-user global rows | Overrides workspace-global. |
| `workspace_user_variables` | Workspace-scoped per-user rows | Highest priority. |

The merge combines them in this order:

1. Start with workspace-global variables.
2. Overlay per-user global variables.
3. Overlay workspace-scoped per-user variables.

This means the precedence chain is:

**Workspace-scoped per-user > Per-user global > Workspace-global**

A test confirms:

- A workspace-scoped per-user `true` overrides a workspace-global `false`.
- When no workspace-scoped per-user row exists, per-user global `false` overrides workspace-global `true`.

```mermaid
flowchart TD
    Rows["Query core.\"keyValuePair\" matching user + workspace scopes"] --> Group["Group by (user_id, workspace_id) presence"]
    Group --> Workspace["Workspace-global map"]
    Group --> UserGlobal["Per-user global map"]
    Group --> WorkspaceUser["Workspace-scoped per-user map"]
    Workspace --> Merge["Merge in order:<br/>workspace → user → workspace+user"]
    UserGlobal --> Merge
    WorkspaceUser --> Merge
    Merge --> FinalMap["Merged variable map for this user/workspace pair"]
```

**Diagram sources**
- [onboarding.rs:13-43](file://rust/crates/server/src/auth/onboarding.rs#L13-L43)
- [onboarding.rs:109-177](file://rust/crates/server/src/auth/onboarding.rs#L109-L177)
- [onboarding.rs:203-253](file://rust/crates/server/src/auth/onboarding.rs#L203-L253)

**Section sources**
- [onboarding.rs:13-43](file://rust/crates/server/src/auth/onboarding.rs#L13-L43)
- [onboarding.rs:99-177](file://rust/crates/server/src/auth/onboarding.rs#L99-L177)
- [onboarding.rs:203-253](file://rust/crates/server/src/auth/onboarding.rs#L203-L253)

## Status Resolution Priority
The function `resolve_onboarding_status` computes a single stable static status string from workspace activation information and the three merged pending flags. The implementation follows this explicit priority order:

1. **WORKSPACE_ACTIVATION**: If the workspace activation status is `PENDING_CREATION` or `ONGOING_CREATION`, this takes precedence over every pending step.
2. **SYNC_EMAIL**: If `CONNECT_ACCOUNT_PENDING` is true, the system reports email/connection synchronization work remains.
3. **PROFILE_CREATION**: If `CREATE_PROFILE_PENDING` is true, the system requires profile completion.
4. **INVITE_TEAM**: If `INVITE_TEAM_PENDING` is true, team invitation is still pending.
5. **COMPLETED**: None of the above conditions match.

It does not combine multiple steps. Only the highest-priority active item is returned.

```mermaid
flowchart TD
    Input["Activation status<br/>connect_account_pending<br/>create_profile_pending<br/>invite_team_pending"] --> CheckActivation{"Activation PENDING_CREATION<br/>or ONGOING_CREATION?"}
    CheckActivation -->|Yes| WorkspaceActivation["Return WORKSPACE_ACTIVATION"]
    CheckActivation -->|No| ConnectCheck{"connect_account_pending == true?"}
    ConnectCheck -->|Yes| SyncEmail["Return SYNC_EMAIL"]
    ConnectCheck -->|No| ProfileCheck{"create_profile_pending == true?"}
    ProfileCheck -->|Yes| ProfileCreation["Return PROFILE_CREATION"]
    ProfileCheck -->|No| InviteCheck{"invite_team_pending == true?"}
    InviteCheck -->|Yes| InviteTeam["Return INVITE_TEAM"]
    InviteCheck -->|No| Completed["Return COMPLETED"]
```

**Diagram sources**
- [onboarding.rs:82-97](file://rust/crates/server/src/auth/onboarding.rs#L82-L97)

Test cases confirm:

- Any combination of pending flags is overridden by `PENDING_CREATION` or `ONGOING_CREATION`.
- With normal activation states, earlier steps prevent later ones from appearing.
- All false flags resolve to `COMPLETED`.

**Section sources**
- [onboarding.rs:82-97](file://rust/crates/server/src/auth/onboarding.rs#L82-L97)
- [onboarding.rs:209-253](file://rust/crates/server/src/auth/onboarding.rs#L209-L253)

## GraphQL Current-User Exposure
The onboarding status is exposed through the GraphQL dispatcher by including it in the `current_user` handler response.

The flow is:

1. The GraphQL dispatcher matches `currentUser`.
2. `current_user` authenticates the context and loads the authenticated user row.
3. It loads the current workspace permission context.
4. It calls `crate::auth::onboarding::onboarding_status` with the application state, user ID, and workspace ID.
5. The handler includes the returned `onboardingStatus` value in the JSON record for the GraphQL response.

If the onboarding status lookup returns `None`, which occurs when the target workspace is not found, that value becomes part of the `currentUser` payload under `onboardingStatus`. Tests cover the case where workspace-scoped and per-user variables coexist and produce the expected merged status.

```mermaid
sequenceDiagram
    participant Client as "GraphQL client"
    participant Dispatcher as "metadata api dispatcher"
    participant Handler as "current_user handler"
    participant AuthModule as "auth.onboarding"
    participant DB as "PostgreSQL"

    Client->>Dispatcher: "currentUser"
    Dispatcher->>Handler: "handle currentUser operation"
    Handler->>DB: "SELECT core.user WHERE id = auth user id"
    Handler->>AuthModule: "onboarding_status(state, user_id, workspace_id)"
    AuthModule->>DB: "Read workspace.activationStatus"
    AuthModule->>DB: "Read USER_VARIABLE rows for user/workspace scopes"
    AuthModule->>AuthModule: "Merge variables and resolve status"
    AuthModule-->>Handler: "Option<&str> status"
    Handler-->>Dispatcher: "current user JSON with onboardingStatus"
    Dispatcher-->>Client: "GraphQL data response"
```

**Diagram sources**
- [handlers.rs:1365-1405](file://rust/crates/server/src/metadata/api/handlers.rs#L1365-L1405)
- [onboarding.rs:109-207](file://rust/crates/server/src/auth/onboarding.rs#L109-L207)
- [service.rs:2691-2735](file://rust/crates/server/src/metadata/api/service.rs#L2691-L2735)

**Section sources**
- [handlers.rs:1365-1405](file://rust/crates/server/src/metadata/api/handlers.rs#L1365-L1405)
- [onboarding.rs:109-207](file://rust/crates/server/src/auth/onboarding.rs#L109-L207)
- [service.rs:2691-2735](file://rust/crates/server/src/metadata/api/service.rs#L2691-L2735)

## SSO Join Flow
The workspace membership addition path demonstrates how onboarding flags are applied during an invite-based join. Its behavior can be described in two parts.

### Profile Creation Step
For every successful member join, the implementation writes the `CREATE_PROFILE_PENDING` flag for the user and workspace pair. This reflects that a new member may need to create or complete a workspace-specific profile before becoming fully productive.

### Optional Account Connection Step
There is also a conditional `should_show_connect_account_step` parameter passed into the workspace add function. When it is `true`:

- The same transaction marks `CONNECT_ACCOUNT_PENDING` for the user.
- After that, it always marks `CREATE_PROFILE_PENDING`.
- Finally, it marks `INVITE_TEAM_PENDING` at the workspace level.

This means SSO join logic can opt into requiring account connection, but profile creation and team invitation steps are written regardless of that flag in the inspected code path.

```mermaid
flowchart TD
    Begin["add_user_to_workspace called"] --> LoadWorkspace["Lock workspace row"]
    LoadWorkspace --> MemberAction["Create/assign workspace role and relationship"]
    MemberAction --> MarkProfile["Set CREATE_PROFILE_PENDING for user/workspace"]
    MarkProfile --> CheckConnectAccount{"should_show_connect_account_step == true?"}
    CheckConnectAccount -->|Yes| MarkConnect["Set CONNECT_ACCOUNT_PENDING for user/workspace"]
    CheckConnectAccount -->|No| MarkTeam["Set INVITE_TEAM_PENDING for workspace"]
    MarkConnect --> MarkTeam
    MarkTeam --> Commit["Commit transaction"]
```

**Diagram sources**
- [workspace_membership.rs:8-15](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L15)
- [workspace_membership.rs:134-149](file://rust/crates/server/src/auth/workspace_membership.rs#L134-L149)
- [workspace_membership.rs:159-173](file://rust/crates/server/src/auth/workspace_membership.rs#L159-L173)

**Section sources**
- [workspace_membership.rs:8-15](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L15)
- [workspace_membership.rs:134-149](file://rust/crates/server/src/auth/workspace_membership.rs#L134-L149)
- [workspace_membership.rs:159-173](file://rust/crates/server/src/auth/workspace_membership.rs#L159-L173)

Note: The referenced snippets show how the workspace membership addition function receives and applies the optional connect-account preference. Other SSO or authentication flows elsewhere in the codebase may invoke different membership paths; callers should be consulted separately if those flows require precise verification.

## Component Diagram
The following diagram maps the source files involved in the onboarding and email-verification feature.

```mermaid
graph TB
  subgraph ServerAuthentication["Server Authentication Layer"]
    Onboarding["onboarding.rs"]
    AccountTokens["account_tokens.rs"]
    WorkspaceMembership["workspace_membership.rs"]
  end

  subgraph MetadataAPI["Metadata API Layer"]
    Handlers["handlers.rs"]
    Service["service.rs"]
  end

  AccountTokens --> WorkspaceMembership
  AccountTokens --> Onboarding
  WorkspaceMembership --> Onboarding
  Service --> Onboarding
  Handlers --> Onboarding
```

**Diagram sources**
- [account_tokens.rs:304-600](file://rust/crates/server/src/auth/account_tokens.rs#L304-L600)
- [workspace_membership.rs:134-173](file://rust/crates/server/src/auth/workspace_membership.rs#L134-L173)
- [handlers.rs:1382-1392](file://rust/crates/server/src/metadata/api/handlers.rs#L1382-L1392)
- [service.rs:2691-2735](file://rust/crates/server/src/metadata/api/service.rs#L2691-L2735)

## Data Flow Sequence
End-to-end, reading onboarding state looks like this:

1. GraphQL dispatch selects the `currentUser` query.
2. The handler obtains authenticated user information.
3. The handler calls `auth::onboarding::onboarding_status`.
4. That function:
   - Reads the workspace activation status.
   - Reads all matching `USER_VARIABLE` rows.
   - Merges workspace-global, per-user global, and workspace-scoped per-user rows.
   - Evaluates each pending-step key as a boolean.
   - Resolves one final status value.
5. The status is embedded into the `currentUser` JSON response.

The email verification path runs separately, triggered by `/auth/verify-email`:

1. The verifier rejects the request if the email is already verified.
2. It finds a hashed `EMAIL_VERIFICATION_TOKEN` row in `core.appToken`.
3. It validates expiry and email context.
4. It updates the user email when needed, sets `isEmailVerified`, and deletes the token row.
5. It attempts to join the user to the workspace and issues a login token.
6. The login token can subsequently be exchanged at `/auth/tokens`.

```mermaid
flowchart TD
  CQ["GraphQL current_user call"] --> H["current_user handler"]
  H --> OS["auth::onboarding::onboarding_status"]
  OS --> W["Load workspace.activationStatus"]
  OS --> KV["Load USER_VARIABLE rows"]
  KV --> M["merge_user_variables"]
  M --> R["resolve_onboarding_status"]
  R --> H
  H --> G["Include onboardingStatus in response"]

  AV["POST /auth/verify-email"] --> VA["validate_email_verification_token"]
  VA --> CV["consume_email_verification_token"]
  CV --> JT["issue_login_token"]
  JT --> EX["POST /auth/tokens"]
```

**Diagram sources**
- [handlers.rs:1365-1405](file://rust/crates/server/src/metadata/api/handlers.rs#L1365-L1405)
- [onboarding.rs:109-207](file://rust/crates/server/src/auth/onboarding.rs#L109-L207)
- [account_tokens.rs:304-600](file://rust/crates/server/src/auth/account_tokens.rs#L304-L600)

## Known Limitations and Edge Cases
- Missing workspace yields `None`: If the workspace lookup in `onboarding_status` finds no active workspace, the function returns `Ok(None)`. The caller embeds that value as `onboardingStatus`, so a frontend should treat `null` carefully rather than assuming a specific UI step.
- Boolean coercion is strict: Only a JSON boolean `true` makes a pending flag active. Values such as strings, numbers, objects, arrays, or JSON `false` are ignored by `variable_is_true`.
- No automatic clearing: The `set_*_pending` functions update existing entries to `true`; there is no dedicated “complete” helper shown in this snippet. Clearing a pending step therefore requires either writing a `false` value or managing deletion/expiration separately.
- Status is singular: `resolve_onboarding_status` returns one step string. If several pending flags are true, only the highest-priority one is visible to the client.
- Test-only fixture patterns: The metadata API service test writes workspace-wide and per-user globals explicitly to validate merging and resolution. Use it as behavioral evidence rather than as a general-purpose initialization routine.
- Email verification is not an onboarding-flag flipper: Verification succeeds through `/auth/verify-email`, which performs a full validation lifecycle over `core.appToken` and `core.user`. Tests must not flip `isEmailVerified` directly to exercise replay or already-verified paths.
- Unknown vs consumed tokens: An unrecognized SHA-256 digest returns 403 `INVALID_TOKEN`; a consumed token or an already verified email returns 400 `EMAIL_ALREADY_VERIFIED`.
- Resend gating accepts either `EMAIL_VERIFICATION_NOT_REQUIRED` or `EMAIL_ALREADY_VERIFIED` for an already-verified address.

**Section sources**
- [onboarding.rs:109-207](file://rust/crates/server/src/auth/onboarding.rs#L109-L207)
- [onboarding.rs:203-253](file://rust/crates/server/src/auth/onboarding.rs#L203-L253)
- [account_tokens.rs:304-413](file://rust/crates/server/src/auth/account_tokens.rs#L304-L413)
- [account_tokens.rs:544-600](file://rust/crates/server/src/auth/account_tokens.rs#L544-L600)
- [handlers.rs:1365-1405](file://rust/crates/server/src/metadata/api/handlers.rs#L1365-L1405)
- [service.rs:2691-2735](file://rust/crates/server/src/metadata/api/service.rs#L2691-L2735)

## Troubleshooting Guide
Common issues and diagnostics for the onboarding and email verification subsystems:

| Symptom | Likely cause | What to check |
|---|---|---|
| Frontend sees `COMPLETED` after adding a member | No pending variables were written, or they were written as falsy values. | Verify `CREATE_PROFILE_PENDING` and other relevant flags exist in `core."keyValuePair"` for the correct user and workspace. |
| Frontend shows `SYNC_EMAIL` even though profile creation is needed | `CONNECT_ACCOUNT_PENDING` has higher priority than `CREATE_PROFILE_PENDING`. | Inspect all three pending keys; resolve priority manually to determine which step drives the current view. |
| Frontend sees `PROFILES_CREATION` when workspace activation is ongoing | Workspace activation status wins over pending steps. | Check `workspace.activationStatus` for `PENDING_CREATION` or `ONGOING_CREATION`. |
| A workspace-global flag appears overridden unexpectedly | A workspace-scoped per-user variable set the same key differently. | Query rows for that key scoped to `(userId, workspaceId)` and compare with global workspace and global user rows. |
| `onboardingStatus` is null | No active workspace was found for the requested workspace ID. | Validate `workspace_id` in the GraphQL call context. |
| A pending flag is present but not respected | Value is not JSON boolean `true`. | Read the `value` column for the row and ensure it is exactly `true`. |
| `/auth/verify-email` returns 403 `INVALID_TOKEN` | Either no `EMAIL_VERIFICATION_TOKEN` matches the SHA-256 of the provided plaintext, or the token is expired. | Confirm the stored hash equals `SHA-256(plain_token)` and that `expiresAt` has not passed. |
| `/auth/verify-email` returns 400 `EMAIL_ALREADY_VERIFIED` before consuming the token | The address already has `isEmailVerified = true`. | The early check short-circuits before token lookup. |
| `/auth/resend-email-verification-token` rejects with gating codes | Address is already verified or no verification is required. | Assert either `EMAIL_VERIFICATION_NOT_REQUIRED` or `EMAIL_ALREADY_VERIFIED`. |
| E2E test fails after switching from direct DB writes to endpoint-driven verification | Old assertion flips `isEmailVerified` instead of seeding an `appToken`. | Create a SHA-256 `EMAIL_VERIFICATION_TOKEN` row and call `/auth/verify-email`, as in `account-tokens.inc.sh:103-114`. |

**Section sources**
- [onboarding.rs:82-108](file://rust/crates/server/src/auth/onboarding.rs#L82-L108)
- [onboarding.rs:109-207](file://rust/crates/server/src/auth/onboarding.rs#L109-L207)
- [account_tokens.rs:304-600](file://rust/crates/server/src/auth/account_tokens.rs#L304-L600)
- [account-tokens.inc.sh:97-134](file://rust/tools/e2e/account-tokens.inc.sh#L97-L134)
- [handlers.rs:1382-1392](file://rust/crates/server/src/metadata/api/handlers.rs#L1382-L1392)

## Conclusion
The onboarding subsystem represents three pending steps as named boolean variables persisted in `core."keyValuePair"`. It cleanly separates persistence from evaluation:

- Callers mark `CONNECT_ACCOUNT_PENDING`, `CREATE_PROFILE_PENDING`, and `INVITE_TEAM_PENDING`.
- The variable store supports three precedence tiers through user and workspace scoping.
- `resolve_onboarding_status` converts those signals and workspace activation state into a single, predictable UI-facing status.
- The GraphQL `current_user` query surfaces that status, enabling clients to drive the appropriate onboarding screen.

The email verification flow is implemented separately in `account_tokens.rs` and must be tested through the live `/auth/verify-email` and `/auth/tokens` endpoints. Tests seed a SHA-256 `EMAIL_VERIFICATION_TOKEN` row, assert the happy-path login token and consumption state, and then validate replay, unknown-token, already-verified, and resend-gating behavior rather than mutating `isEmailVerified` directly.

This design works best when every caller coordinates which pending flags to write during its lifecycle event, when email verification follows the real token-hashing and consumption protocol, and when clearing/completing onboarding flags follows the established variable conventions.