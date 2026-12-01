# Workspace Membership Management

<cite>
**Referenced Files in This Document**
- [workspace_membership.rs](file://rust/crates/server/src/auth/workspace_membership.rs)
- [onboarding.rs](file://rust/crates/server/src/auth/onboarding.rs)
- [account_tokens.rs](file://rust/crates/server/src/auth/account_tokens.rs)
- [flow.rs](file://rust/crates/server/src/auth/sso/flow.rs)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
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
This document explains the workspace membership management functionality that enables user onboarding through SSO into an existing or newly created workspace. The central implementation lives in `rust/crates/server/src/auth/workspace_membership.rs`, which exposes two key APIs:

- `add_user_to_workspace`: Adds a user to a workspace when SSO, invitation acceptance, or metadata flows require membership setup and profile creation during onboarding.
- `ensure_workspace_member`: A lightweight idempotent helper that creates a per-workspace member record when only that row is missing.

The documentation validates and clarifies all required behaviors referenced by the repository evidence: workspace lookup with `FOR UPDATE`, duplicate-membership idempotency, activation-status gating, default and invitation role selection, assignment validation, membership record creation, per-workspace schema member insertion, onboarding pending variables, cache invalidation, and the callers that integrate these operations.

## Project Structure
Workspace membership is part of the Rust server authentication layer. The most relevant modules are:

| Module | Responsibility | Relationship to workspace membership |
|---|---|---|
| `auth::workspace_membership` | Core membership logic for adding and ensuring user records. | Primary API surface. |
| `auth::onboarding` | Onboarding state persistence and status resolution. | Provides pending-variable keys and writes. |
| `auth::account_tokens` | Invitation and account token handling. | Accepts invitations and calls the membership API. |
| `auth::sso::flow` | SSO exchange and welcome flow orchestration. | Calls membership when new users join via SSO or existing users accept invitations. |
| `auth::workspace_lifecycle` | Workspace creation and activation workflows. | Ensures the standard admin member exists after activation. |

```mermaid
graph TB
    Client["Client / Frontend"] --> Router["Auth router layer"]
    Router --> AccountTokens["account_tokens.rs<br/>invitation acceptance"]
    Router --> SsoFlow["sso/flow.rs<br/>SSO welcome flow"]
    Router --> WorkspaceLifecycle["workspace_lifecycle.rs<br/>workspace activation"]
    AccountTokens --> WorkspaceMembership["workspace_membership.rs<br/>add_user_to_workspace"]
    SsoFlow --> WorkspaceMembership
    WorkspaceLifecycle --> EnsureMember["ensure_workspace_member"]
    WorkspaceMembership --> Onboarding["onboarding.rs<br/>pending variables"]
    WorkspaceMembership --> Cache["metadata/cache<br/>invalidation"]
```

**Diagram sources**
- [workspace_membership.rs:8-160](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L160)
- [workspace_membership.rs:160-217](file://rust/crates/server/src/auth/workspace_membership.rs#L160-L217)
- [onboarding.rs:1-60](file://rust/crates/server/src/auth/onboarding.rs#L1-L60)
- [account_tokens.rs:489-560](file://rust/crates/server/src/auth/account_tokens.rs#L489-L560)
- [flow.rs:780-870](file://rust/crates/server/src/auth/sso/flow.rs#L780-L870)
- [workspace_lifecycle.rs:1047-1090](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1047-L1090)
- [workspace_lifecycle.rs:1190-1225](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1190-L1225)

**Section sources**
- [workspace_membership.rs:8-217](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L217)
- [onboarding.rs:1-60](file://rust/crates/server/src/auth/onboarding.rs#L1-L60)
- [account_tokens.rs:489-560](file://rust/crates/server/src/auth/account_tokens.rs#L489-L560)
- [flow.rs:780-870](file://rust/crates/server/src/auth/sso/flow.rs#L780-L870)
- [workspace_lifecycle.rs:1047-1225](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1047-L1225)

## Core Components
The membership subsystem has two entry points:

| Function | Parameters | Main return | Purpose |
|---|---|---|---|
| `add_user_to_workspace` | `AppState`, user ID, user email, workspace ID, optional invitation role ID, should-show-connect-account flag | UUID of the core `userWorkspace` record | Enroll a user into a workspace, enforce workspace readiness and role rules, create `core.userWorkspace` and `roleTarget` rows, create a per-workspace member if missing, set onboarding pending flags, and invalidate workspace caches. |
| `ensure_workspace_member` | `AppState`, user ID, user email, workspace ID | `Ok(())` or error | Create the per-workspace `workspaceMember` row only when it does not exist; this operation itself is idempotent because it returns successfully when the row already exists. |

Key implementation facts verified in the code:

1. **Workspace lookup uses `FOR UPDATE`.** `add_user_to_workspace` locks the selected workspace row, so concurrent enrollment cannot race across workspaces with different readiness states.
2. **Duplicate membership is idempotent.** If the user already has an active `core.userWorkspace` membership for the workspace, the transaction is rolled back early and the existing ID is returned.
3. **Activation-status gate enforces `CREATED` or `ACTIVE`.** Workspaces in other statuses reject new-member enrollment.
4. **Role selection prefers an invitation role over the workspace default role.** When neither is present, the function rejects the request because no usable role can be assigned.
5. **Role validity requires `canBeAssignedToUsers`.** Only roles marked as assignable to users are accepted.
6. **User lookup fails fast if the user row is missing or deleted.**
7. **Core membership creation inserts both `core.userWorkspace` and `core.roleTarget`.** The application ID comes from the workspace’s custom application identifier.
8. **Per-workspace schema member creation is conditional but safe.** It checks whether the user’s member row exists in the per-workspace schema and inserts one when absent.
9. **Onboarding variables are set before commit.** `CREATE_PROFILE_PENDING` is always written; `CONNECT_ACCOUNT_PENDING` is written only when the caller requests it.
10. **Cache invalidation happens after commit.** Workspace map invalidation and access-group rebuild run against the outer state, not inside the transaction.

**Section sources**
- [workspace_membership.rs:8-160](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L160)
- [workspace_membership.rs:160-217](file://rust/crates/server/src/auth/workspace_membership.rs#L160-L217)
- [onboarding.rs:11-35](file://rust/crates/server/src/auth/onboarding.rs#L11-L35)

## Architecture Overview
The end-to-end workspace-onboarding path differs slightly depending on whether the user is already known to the system.

### SSO New-User Enrollment Flow

```mermaid
sequenceDiagram
    participant Client as "Frontend"
    participant SsoFlow as "sso/flow.rs"
    participant State as "Database & State"
    participant Membership as "workspace_membership.rs"
    participant Onboarding as "onboarding.rs"
    participant Cache as "metadata/cache"

    Client->>SsoFlow: SSO login with exchange token
    SsoFlow->>State: Find or create user by SSO profile
    SsoFlow->>State: Resolve workspace invite/public link
    SsoFlow->>SsoFlow: Validate workspace CREATED/ACTIVE unless existing member
    alt Existing uninvited user without eligibility
        SsoFlow-->>Client: Forbidden
    else User needs membership
        SsoFlow->>Membership: add_user_to_workspace(...)
        Membership->>State: Lock workspace with FOR UPDATE
        Membership->>State: Check existing userWorkspace membership
        alt Already a member
            Membership-->>SsoFlow: Return existing membership UUID
        else Workspace ready and role assignable
            Membership->>State: Insert core.userWorkspace and roleTarget
            Membership->>State: Check/create per-workspace workspaceMember row
            Membership->>Onboarding: Set CREATE_PROFILE_PENDING
            opt Connect-account step required
                Membership->>Onboarding: Set CONNECT_ACCOUNT_PENDING
            end
            Membership->>State: Commit transaction
        end
        Membership->>Cache: Invalidate workspace maps
        Membership->>Cache: Rebuild access groups
        Membership-->>SsoFlow: Membership UUID
    end
    SsoFlow->>State: Issue login token
    SsoFlow-->>Client: Redirect URL
```

**Diagram sources**
- [flow.rs:780-870](file://rust/crates/server/src/auth/sso/flow.rs#L780-L870)
- [workspace_membership.rs:8-160](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L160)
- [workspace_membership.rs:160-217](file://rust/crates/server/src/auth/workspace_membership.rs#L160-L217)
- [onboarding.rs:35-55](file://rust/crates/server/src/auth/onboarding.rs#L35-L55)

### Existing Member Re-invitation Flow
When an existing user who is already a member attempts SSO, the SSO flow skips re-enrollment. If the workspace lacks any member with that user ID but the SSO flow still allows them (for example, because there is an invitation or approved domain), `add_user_to_workspace` is called again; it returns the existing core membership UUID without duplicating it.

### Post-Activation Admin Setup
After workspace activation completes, `workspace_lifecycle.rs` ensures the activation user appears as a workspace member, seeds standard objects, invalidates workspace maps, and rebuilds access groups.

**Section sources**
- [flow.rs:780-870](file://rust/crates/server/src/auth/sso/flow.rs#L780-L870)
- [workspace_lifecycle.rs:1047-1090](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1047-L1090)
- [workspace_lifecycle.rs:1190-1225](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1190-L1225)

## Detailed Component Analysis

### `add_user_to_workspace`

This function is the authoritative enrollment path for workspace onboarding and invitation completion. Its behavior breaks down into logical stages.

#### Transaction and Workspace Readiness

1. Begin a database transaction.
2. Select the workspace’s default role ID, custom application ID, and activation status.
3. Use `FOR UPDATE` locking while reading the workspace.
4. Reject with “workspace not found” if there is no active workspace row.
5. Reject when the activation status is neither `CREATED` nor `ACTIVE`.

These checks mean that a workspace must already be initialized and in a usable state before accepting new members through SSO, invitations, or similar flows.

```mermaid
flowchart TD
    Start(["Begin transaction"]) --> Lookup["Lookup workspace default role, application ID, activation status<br/>with FOR UPDATE lock"]
    Lookup --> Found{"Workspace found?"}
    Found -->|No| NotFound["Return AuthError::workspace_not_found"]
    Found -->|Yes| DuplicateCheck["Check existing core.userWorkspace row"]
    DuplicateCheck --> Duplicate{"Existing member?"}
    Duplicate -->|Yes| RollbackId["Rollback and return existing membership UUID"]
    Duplicate -->|No| ActiveCheck{"Activation status CREATED or ACTIVE?"}
    ActiveCheck -->|No| NotReady["Return forbidden error"]
    ActiveCheck -->|Yes| RoleSelection["Choose invitation role or default role"]
    RoleSelection --> HasRole{"Usable role provided?"}
    HasRole -->|No| NoRole["Return forbidden error"]
    HasRole -->|Yes| RoleValid{"Role assignable to users?"}
    RoleValid -->|No| InvalidRole["Return forbidden error"]
```

**Diagram sources**
- [workspace_membership.rs:8-87](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L87)

#### Membership and Role Target Creation

If validation passes:

- Read the user’s first name, last name, and locale, defaulting locale to `en` when null.
- Insert `core.userWorkspace` and capture its returned ID.
- Insert `core.roleTarget` with workspace ID, role ID, user workspace ID, a generated universal identifier, and the workspace’s custom application ID.

The function does not perform explicit uniqueness validation using unique constraints; it relies on the earlier membership lookup and rollback for idempotency at the caller level.

#### Per-Workspace Schema Member Row

Each workspace has its own schema identified by `nudge_core::ids::workspace_schema_name(&workspace_id)`. Before inserting into that schema’s `workspaceMember` table, the function checks whether the user already has such a row. If it is absent, it inserts fields including name parts, color scheme, UI scale, record-opening behavior, user ID, email, avatar URL, and locale.

Important clarification: this call does **not** represent the main workspace membership ownership check — that is `core.userWorkspace`. This per-workspace table provides additional workspace-scoped settings or member details and is populated by membership and lifecycle code paths.

#### Onboarding Variables

After persisting the membership-related core tables, the function sets onboarding state by writing key-value pairs in `core.keyValuePair`:

- `CREATE_PROFILE_PENDING` is always set.
- `CONNECT_ACCOUNT_PENDING` is set only when `should_show_connect_account_step` is `true`.

These values tell the frontend and later onboarding steps which action remains outstanding.

```mermaid
stateDiagram-v2
    [*] --> Checking
    Checking --> Created : "activationStatus = CREATED"
    Checking --> Active : "activationStatus = ACTIVE"
    Checking --> Blocked : "other status"
    Created --> ProfilePending : "set CREATE_PROFILE_PENDING"
    Active --> ProfilePending
    ProfilePending --> ConnectAccountOptional : "should_show_connect_account_step == true"
    ProfilePending --> Completed : "connect account not required"
    ConnectAccountOptional --> Completed
    Blocked --> [*]
```

**Diagram sources**
- [workspace_membership.rs:87-159](file://rust/crates/server/src/auth/workspace_membership.rs#L87-L159)
- [onboarding.rs:35-55](file://rust/crates/server/src/auth/onboarding.rs#L35-L55)
- [onboarding.rs:57-60](file://rust/crates/server/src/auth/onboarding.rs#L57-L60)

#### Cache Invalidation

Immediately after committing the transaction, the function performs two cache operations:

1. `invalidate_workspace_maps(state, workspace_id)`
2. `rebuild_access_groups_after_invalidation(state, workspace_id)`

Both operate outside the transaction. Returning the workspace’s core `userWorkspace` ID lets callers store or display the new membership handle to clients.

#### Complete Call Path Verified in Code

```mermaid
flowchart TD
    Caller["Callers"] --> AddFn["add_user_to_workspace"]
    AddFn --> Txn["Begin transaction"]
    Txn --> Lookup["Workspace FOR UPDATE + duplicate check"]
    Lookup --> Gate["Activation + role checks"]
    Gate --> CreateCore["Insert userWorkspace + roleTarget"]
    CreateCore --> PerSchema["Create workspaceMember when missing"]
    PerSchema --> Pending["Set pending onboarding variables"]
    Pending --> Commit["Commit"]
    Commit --> Cache["Invalidate workspace maps + rebuild access groups"]
    Cache --> Id["Return userWorkspace UUID"]
```

**Diagram sources**
- [workspace_membership.rs:8-159](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L159)
- [workspace_membership.rs:160-217](file://rust/crates/server/src/auth/workspace_membership.rs#L160-L217)

**Section sources**
- [workspace_membership.rs:8-159](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L159)
- [workspace_membership.rs:160-217](file://rust/crates/server/src/auth/workspace_membership.rs#L160-L217)
- [onboarding.rs:35-60](file://rust/crates/server/src/auth/onboarding.rs#L35-L60)

### `ensure_workspace_member`

`ensure_workspace_member` is narrower than `add_user_to_workspace`:

- It first queries the per-workspace schema’s `workspaceMember` table for the user.
- If the row exists, it returns immediately.
- Otherwise, it reads the user’s name and locale from `core.user`.
- It then selects the user’s default avatar URL from `core.userWorkspace`, allowing the value to be empty.
- Finally, it inserts the per-workspace `workspaceMember` row with the same pattern as the non-existent branch in `add_user_to_workspace`.

Unlike `add_user_to_workspace`, this function does not:

- Validate workspace existence.
- Check activation status.
- Verify role assignment.
- Create `core.userWorkspace` or `core.roleTarget`.
- Set onboarding variables.
- Invalidate caches.

Its contract is purely: ensure the per-workspace member presence and fail if the underlying user row cannot be found.

```mermaid
flowchart TD
    Start(["Start ensure_workspace_member"]) --> CheckRow["Check per-workspace schema workspaceMember row"]
    CheckRow --> Exists{"Row exists?"}
    Exists -->|Yes| OkReturn["Return Ok"]
    Exists -->|No| GetUser["Read user name, lastName, locale"]
    GetUser --> UserFound{"User exists?"}
    UserFound -->|No| UserNotFound["Return user_not_found error"]
    UserFound -->|Yes| AvatarQuery["Read default avatar from core.userWorkspace"]
    AvatarQuery --> Insert["Insert per-workspace workspaceMember row"]
    Insert --> Done(["Return Ok"])
```

**Diagram sources**
- [workspace_membership.rs:160-217](file://rust/crates/server/src/auth/workspace_membership.rs#L160-L217)

**Section sources**
- [workspace_membership.rs:160-217](file://rust/crates/server/src/auth/workspace_membership.rs#L160-L217)

### Invitation-Accepted Onboarding (`account_tokens.rs`)

Invitation acceptance routes into a local helper that delegates to `add_user_to_workspace` with the invitation context’s role ID and with `should_show_connect_account_step` set to `false`. After successful membership enrollment, the invitation itself is invalidated for the workspace and user email.

Acceptance of an invitation token also performs pre-checks:

- Token expiration is validated.
- The invitation must carry a workspace ID.
- The requesting email must correspond to an existing user.
- The role ID is extracted from the invitation context.
- The route then returns workspace identity plus the resulting `userWorkspaceId`.

This integration means that invitation acceptance produces the same workspace membership state as SSO-driven enrollment, except that connection-account linking is not triggered automatically through the invitation path.

```mermaid
sequenceDiagram
    participant Frontend as "Frontend"
    participant InviteRoute as "account_tokens.rs invitation accept"
    participant Membership as "workspace_membership.rs"
    participant Invitations as "invitation store"

    Frontend->>InviteRoute: Submit invitation token and email
    InviteRoute->>InviteRoute: Validate token and resolve workspace/user/role
    InviteRoute->>Membership: add_user_to_workspace(invitation_role_id, connect_account=false)
    Membership-->>InviteRoute: Return userWorkspaceId
    InviteRoute->>Invitations: Invalidate accepted invitation
    InviteRoute-->>Frontend: Workspace metadata + userWorkspaceId
```

**Diagram sources**
- [account_tokens.rs:489-560](file://rust/crates/server/src/auth/account_tokens.rs#L489-L560)
- [account_tokens.rs:1770-1810](file://rust/crates/server/src/auth/account_tokens.rs#L1770-L1810)

**Section sources**
- [account_tokens.rs:489-560](file://rust/crates/server/src/auth/account_tokens.rs#L489-L560)
- [account_tokens.rs:1770-1810](file://rust/crates/server/src/auth/account_tokens.rs#L1770-L1810)

### SSO Welcome Flow Integration (`sso/flow.rs`)

The SSO flow is where the proposed dedicated workspace membership page is backed into practice:

- If the workspace is not `CREATED` or `ACTIVE`, the flow checks whether the current user already has a workspace membership. If not, enrollment is forbidden.
- For existing users without membership but with eligibility (for example, due to an invitation, public invite link, or approved domain grant), `add_user_to_workspace` is called with `should_show_connect_account_step = false`.
- If the SSO flow also determines the user lacks a password or email verification, it separately marks the user as having a verified identity through an update to the user row.
- For entirely new users created during SSO sign-up, `add_user_to_workspace` is called with `should_show_connect_account_step = true`, enabling the additional onboarding variable alongside the mandatory profile-creation variable.
- After membership, any accepted invitation is invalidated, and a login token is issued.

```mermaid
sequenceDiagram
    participant Frontend as "Frontend"
    participant SsoFlow as "sso/flow.rs"
    participant Database as "Database"
    participant Membership as "workspace_membership.rs"
    participant Tokens as "tokens service"

    Frontend->>SsoFlow: Complete SSO exchange
    SsoFlow->>Database: Resolve workspace, existing user, invitation
    alt Workspace not CREATED/ACTIVE and user not a member
        SsoFlow-->>Frontend: Forbidden
    else Need membership
        SsoFlow->>Membership: add_user_to_workspace(...)
        alt New user
            Membership->>Database: Create core.userWorkspace + roleTarget
            Membership->>Database: Set CREATE_PROFILE_PENDING + CONNECT_ACCOUNT_PENDING
        else Existing user
            Membership->>Database: Create core.userWorkspace + roleTarget
            Membership->>Database: Set CREATE_PROFILE_PENDING only
        end
        Membership-->>SsoFlow: Membership UUID
    end
    SsoFlow->>Tokens: Issue login token
    SsoFlow-->>Frontend: Welcome redirect URL
```

**Diagram sources**
- [flow.rs:780-870](file://rust/crates/server/src/auth/sso/flow.rs#L780-L870)

**Section sources**
- [flow.rs:780-870](file://rust/crates/server/src/auth/sso/flow.rs#L780-L870)

### Workspace Lifecycle Integration (`workspace_lifecycle.rs`)

Workspace lifecycle endpoints call `ensure_workspace_member` after activation rather than full membership enrollment. The important distinction is that they do not recompute roles or set onboarding variables through this call.

Verification points:

- After seeding standard objects for a workspace whose activation status is `CREATED` or `ACTIVE`, the lifecycle code ensures the creator appears as a workspace member.
- During transition from activation planning to completed activation, the workspace state is updated, standard objects are seeded, the creator member is ensured, workspace maps are invalidated, and access groups are rebuilt.

```mermaid
flowchart TD
    Start(["Workspace activation endpoint"]) --> AlreadyActivated{"Already CREATED/ACTIVE?"}
    AlreadyActivated -->|Yes| Seed["Seed standard objects"]
    Seed --> EnsureAdmin["Ensure workspace member"]
    EnsureAdmin --> Respond["Return CREATED/ACTIVE response"]
    AlreadyActivated -->|No| ActivateWorkflow["Transition activation state"]
    ActivateWorkflow --> CommitActivation["Commit activation changes"]
    CommitActivation --> ReSeed["Seed standard objects"]
    ReSeed --> EnsureCreator["Ensure workspace member"]
    EnsureCreator --> Invalidate["Invalidate workspace maps + rebuild access groups"]
    Invalidate --> Completed["Return CREATED"]
```

**Diagram sources**
- [workspace_lifecycle.rs:1030-1090](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1030-L1090)
- [workspace_lifecycle.rs:1190-1225](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1190-L1225)

**Section sources**
- [workspace_lifecycle.rs:1030-1090](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1030-L1090)
- [workspace_lifecycle.rs:1190-1225](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1190-L1225)

## Dependency Analysis

```mermaid
graph LR
    account_tokens["account_tokens.rs"] --> ws_membership["workspace_membership.rs"]
    sso_flow["sso/flow.rs"] --> ws_membership
    workspace_lifecycle["workspace_lifecycle.rs"] --> ws_membership
    ws_membership --> onboarding["onboarding.rs"]
    ws_membership --> nudge_core["nudge_core::ids"]
    ws_membership --> cache["metadata/cache"]
```

**Diagram sources**
- [account_tokens.rs:489-560](file://rust/crates/server/src/auth/account_tokens.rs#L489-L560)
- [flow.rs:805-843](file://rust/crates/server/src/auth/sso/flow.rs#L805-L843)
- [workspace_lifecycle.rs:1047-1090](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1047-L1090)
- [workspace_lifecycle.rs:1208-1225](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1208-L1225)
- [workspace_membership.rs:8-159](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L159)
- [workspace_membership.rs:160-217](file://rust/crates/server/src/auth/workspace_membership.rs#L160-L217)

Coupling analysis:

- `add_user_to_workspace` is strongly coupled to `core` and per-workspace database schemas because it creates and reads multiple tables.
- `ensure_workspace_member` has weaker coupling: it reads core user data and writes only the per-workspace member table.
- Both functions depend on `nudge_core::ids::workspace_schema_name` to resolve per-workspace schemas safely.
- Cache operations depend on `metadata/cache` and occur outside the transaction boundary; callers in `workspace_lifecycle.rs` additionally trigger their own invalidation steps after their own transaction commits.

Potential circular dependencies:

- There is no direct module-level circular import between `workspace_membership.rs` and its callers. The dependency direction is one-way: callers depend on `workspace_membership`; `workspace_membership` depends on `onboarding` and generic state/cache helpers.

External integration points:

- The per-workspace schema is constructed dynamically from `workspace_id`, requiring correct schema layout on the target database.
- Access-group rebuilding is separate from membership creation; it ensures that ACL caching reflects new memberships after invalidation.

**Section sources**
- [workspace_membership.rs:8-217](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L217)
- [workspace_lifecycle.rs:1047-1090](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1047-L1090)
- [workspace_lifecycle.rs:1208-1225](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1208-L1225)
- [account_tokens.rs:489-560](file://rust/crates/server/src/auth/account_tokens.rs#L489-L560)
- [flow.rs:805-843](file://rust/crates/server/src/auth/sso/flow.rs#L805-L843)

## Performance Considerations

1. **Single transaction for critical enrollment.** `add_user_to_workspace` performs workspace locking, duplicate checking, membership creation, per-schema insertion, and onboarding updates within one transaction, reducing inconsistent intermediate states.
2. **Duplicate membership avoids expensive rework.** Early detection of an existing `core.userWorkspace` row short-circuits further permission and schema writes.
3. **Conditional per-workspace member creation avoids unnecessary inserts.** The function first checks for an existing member row in the workspace-specific schema.
4. **Cache invalidation occurs post-commit.** This prevents holding long-running locks while executing potentially async cache operations.
5. **`ensure_workspace_member` is lightweight.** It returns quickly if the row exists and otherwise touches only the minimal per-workspace member table and core user data.

Optimization opportunities visible in the implementation style:

- The per-workspace schema query uses `sqlx::AssertSqlSafe` to build dynamic SQL. This reduces driver indirection cost compared to constructing fully unsafe strings by hand, though schema names must remain trusted identifiers.
- Onboarding variable setting uses upsert semantics on `keyValuePair`, avoiding separate reads before writes for pending flags.

[No sources needed since this section provides general guidance derived from earlier file analysis]

## Troubleshooting Guide

| Symptom | Likely cause | Evidence and correction |
|---|---|---|
| SSO user cannot join a workspace even though invited | Workspace is not in `CREATED` or `ACTIVE` status | `add_user_to_workspace` returns a forbidden error when activation status differs. The SSO flow mirrors this check before calling the membership API. |
| New user sees only profile creation but no connect-account step during SSO | Invitation-based enrollment was used instead of pure new-user SSO sign-up | `account_tokens.rs` passes `false` for the connect-account flag when accepting invitations. New SSO users receive `true`. |
| `AuthError::user_not_found` during SSO workflow | Existing invitation acceptance attempted with an email that does not have an existing user row | The invitation acceptance path looks up the user before calling membership. |
| Missing `defaultRoleId` causes failure | Workspace was created without a default role usable for user assignments | Role selection falls back to the default role and errors if none is present. |
| Assignment fails because role cannot be given to users | Chosen role does not have `canBeAssignedToUsers` enabled | The role lookup explicitly checks this flag before creating membership. |
| Workspace is missing per-user workspace settings | Either `add_user_to_workspace` did not run, or `ensure_workspace_member` was never invoked after activation | `add_user_to_workspace` creates it; workspace lifecycle endpoints invoke `ensure_workspace_member`. |
| Permissions still stale after onboarding | Cache invalidation did not complete or another code path bypasses it | `add_user_to_workspace` invalidates workspace maps and rebuilds access groups; manual lifecycle endpoints also perform these steps after committing state. |
| Duplicate-core membership IDs observed | Intended behavior for returning an existing membership | `add_user_to_workspace` intentionally rolls back when an existing member is detected and returns the existing UUID. |

**Section sources**
- [workspace_membership.rs:8-159](file://rust/crates/server/src/auth/workspace_membership.rs#L8-L159)
- [flow.rs:780-870](file://rust/crates/server/src/auth/sso/flow.rs#L780-L870)
- [account_tokens.rs:489-560](file://rust/crates/server/src/auth/account_tokens.rs#L489-L560)
- [account_tokens.rs:1770-1810](file://rust/crates/server/src/auth/account_tokens.rs#L1770-L1810)

## Conclusion

The workspace membership subsystem provides a consistent, transactional foundation for bringing users into workspaces during SSO onboarding and invitation acceptance. `add_user_to_workspace` coordinates the authoritative membership contract — workspace readiness, role assignment, core user membership, role target, per-workspace member row, onboarding variables, and cache refresh — while `ensure_workspace_member` serves as a lightweight fallback for scenarios where only the per-workspace member record is missing.

The three primary callers share a common responsibility:

- `sso/flow.rs` drives the user-facing SSO welcome path and conditionally enables connect-account onboarding.
- `account_tokens.rs` converts a valid invitation into the same membership state as SSO, minus automatic connect-account triggering.
- `workspace_lifecycle.rs` guarantees the activating user becomes a workspace member after workspace activation and keeps permissions consistent.

For future extensions, new onboarding variants should continue to use `add_user_to_workspace` when they need full core membership and onboarding state, and `ensure_workspace_member` when they only need the workspace-scoped member row to exist. Any change to workspace activation, role policy, or membership schema should also consider the downstream effects on cache invalidation and access-group rebuilding.