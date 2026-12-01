# Roles & Permissions GraphQL API

<cite>
**Referenced Files in This Document**
- [roles.rs](file://rust/crates/server/src/metadata/api/roles.rs)
- [menus.rs](file://rust/crates/server/src/metadata/api/menus.rs)
- [api.rs](file://rust/crates/server/src/metadata/api.rs)
- [settings.rs](file://rust/crates/server/src/permissions/settings.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Command Menu Item Mutations](#command-menu-item-mutations)
7. [Navigation Menu Items Query and Mutations](#navigation-menu-items-query-and-mutations)
8. [Data Model and Child Load Strategy](#data-model-and-child-load-strategy)
9. [Permission Flags and Access Control](#permission-flags-and-access-control)
10. [RLS Predicate Insertion and Boolean Binding](#rls-predicate-insertion-and-boolean-binding)
11. [Dependency Analysis](#dependency-analysis)
12. [Performance Considerations](#performance-considerations)
13. [Troubleshooting Guide](#troubleshooting-guide)
14. [Conclusion](#conclusion)

## Introduction
This document describes the role, permission, command menu item, and navigation menu item GraphQL surface implemented in the metadata API modules under `rust/crates/server/src/metadata/api`. It covers:
- Role definitions and capability flags.
- Object-level and field-level permissions.
- Permission flag links and workspace member role assignments.
- Command menu item creation, update, deletion, and reset operations.
- Navigation menu item listing and create/update/delete mutations.
- The database-layer binding behavior for row-level permission rule booleans and RLS predicate columns.
- Validation rules, error responses, child loading, cache invalidation, and event publishing.

Only the behavior explicitly present in `roles.rs` and `menus.rs` is documented here; other metadata resolvers are outside this scope.

## Project Structure
The metadata GraphQL router mounts a single endpoint that accepts both GET (query-parameter-based) and POST requests. The `roles` and `menus` submodules each define their own dispatch function, mapping selection names to resolver implementations. Read fields must originate from query operations; mutation fields must originate from non-query operations. Unknown selection names produce a validation error with the message `Cannot query field "<name>" on type.`

```mermaid
graph TB
    Router["GraphQL Router<br/>Mounts /"] --> RolesDispatch["roles::dispatch"]
    Router --> MenusDispatch["menus::dispatch"]
    RolesDispatch --> RoleReads["Role Reads"]
    RolesDispatch --> RoleWrites["Role Writes"]
    RolesDispatch --> RuleUpsert["upsertRowLevelPermissionRules"]
    MenusDispatch --> CommandMenuItemCmds["Command Menu Item CRUD"]
    MenusDispatch --> NavigationMenuItemsCmds["Navigation Menu Item Queries/Mutations"]
    RoleWrites --> Cache["Permission Cache Invalidation"]
    CommandMenuItemCmds --> Events["Metadata Event Publishing"]
    NavigationMenuItemsCmds --> DB["PostgreSQL Core Schema"]
```

**Diagram sources**
- [api.rs:48-63](file://rust/crates/server/src/metadata/api.rs#L48-L63)
- [roles.rs:13-38](file://rust/crates/server/src/metadata/api/roles.rs#L13-L38)
- [menus.rs:104-144](file://rust/crates/server/src/metadata/api/menus.rs#L104-L144)

**Section sources**
- [api.rs:1-40](file://rust/crates/server/src/metadata/api.rs#L1-L40)
- [roles.rs:13-38](file://rust/crates/server/src/metadata/api/roles.rs#L13-L38)
- [menus.rs:104-144](file://rust/crates/server/src/metadata/api/menus.rs#L104-L144)

## Core Components

### Route Table and Validation Gate
`roles::dispatch` routes these GraphQL selections:

| GraphQL Operation | Kind | Purpose |
|---|---:|---|
| `getRoles` | Query | Lists all roles in the current workspace with related child data. |
| `getRole` | Query | Loads one role by UUID with related child data. |
| `getPermissionFlags` | Query | Lists all permission flag definitions in the workspace. |
| `accessGroupPropagationProgress` | Query | Reports propagation progress for access groups. |
| `createOneRole` | Mutation | Creates a new role with defaults for many capability flags. |
| `updateOneRole` | Mutation | Updates an existing editable role’s capabilities and display fields. |
| `deleteOneRole` | Mutation | Removes a role and its related permission rows and targets. |
| `updateWorkspaceMemberRole` | Mutation | Assigns or updates the role target for a workspace member. |
| `upsertObjectPermissions` | Mutation | Upserts object-level permissions for role records. |
| `upsertFieldPermissions` | Mutation | Upserts field-level permissions, including predicate group associations. |
| `upsertPermissionFlags` | Mutation | Replaces the set of linked permission flags for a role. |
| `upsertRowLevelPermissionRules` | Mutation | Persists row-level permission rules and their predicates/groups. |
| `updateWorkspaceMemberSettings` | Mutation | Updates user-facing workspace member settings. |

`menus::dispatch` routes:

| GraphQL Operation | Kind | Purpose |
|---|---:|---|
| `commandMenuItem` | Query | Loads one command menu item by ID. |
| `createCommandMenuItem` | Mutation | Creates a command menu item. |
| `updateCommandMenuItem` | Mutation | Updates an existing command menu item. |
| `deleteCommandMenuItem` | Mutation | Deletes a command menu item. |
| `resetCommandMenuItem` | Mutation | Clears overrides and refreshes the command menu item. |
| `navigationMenuItems` | Query | Lists navigation menu items. |
| `navigationMenuItem` | Query | Loads one navigation menu item (resolver exists in handler). |
| `createNavigationMenuItem` | Mutation | Creates a navigation menu item. |
| `createManyNavigationMenuItems` | Mutation | Bulk creates navigation menu items. |
| `updateNavigationMenuItem` | Mutation | Updates a navigation menu item. |
| `updateManyNavigationMenuItems` | Mutation | Bulk updates navigation menu items. |
| `deleteNavigationMenuItem` | Mutation | Deletes a navigation menu item. |
| `deleteManyNavigationMenuItems` | Mutation | Bulk deletes navigation menu items. |

The shared helper `assert_flag_write` requires authentication, loads the caller’s workspace permissions through `current_user_workspace_permissions_for_auth`, and fails with a forbidden GraphQL error carrying extension fields `subCode: PERMISSION_DENIED` and `userFriendlyMessage: User does not have permission.` when the required `ROLES` flag is absent.

**Section sources**
- [roles.rs:13-38](file://rust/crates/server/src/metadata/api/roles.rs#L13-L38)
- [roles.rs:73-93](file://rust/crates/server/src/metadata/api/roles.rs#L73-L93)
- [menus.rs:104-144](file://rust/crates/server/src/metadata/api/menus.rs#L104-L144)

## Architecture Overview
All handlers share a common pattern:
1. Parse arguments or nested input objects.
2. Validate inputs and UUIDs.
3. Apply operation-specific authorization (`ROLES` flag for most role mutations; `LAYOUTS` flag for command/navigation menu operations).
4. Execute prepared SQL against `core.*` tables via the core pool.
5. Invalidate the permission cache where role or permission state changes.
6. Return strongly shaped JSON mapped from database rows.

```mermaid
sequenceDiagram
    participant Client as "GraphQL Client"
    participant Router as "Metadata Router"
    participant Resolver as "role/menu resolver"
    participant Database as "PostgreSQL Core"
    participant Cache as "Permission Cache"
    participant Events as "Metadata Events"

    Client->>Router: "GraphQL request"
    Router->>Resolver: "Selection dispatcher"
    Resolver->>Database: "Validate / query / mutate"
    alt "Role mutation"
        Resolver->>Cache: "invalidate_workspace"
    end
    alt "Command/navigation menu mutation"
        Resolver->>Events: "publish_metadata_event"
    end
    Resolver-->>Client: "JSON response"
```

**Diagram sources**
- [roles.rs:13-38](file://rust/crates/server/src/metadata/api/roles.rs#L13-L38)
- [roles.rs:448-557](file://rust/crates/server/src/metadata/api/roles.rs#L448-L557)
- [menus.rs:374-636](file://rust/crates/server/src/metadata/api/menus.rs#L374-L636)
- [menus.rs:800-990](file://rust/crates/server/src/metadata/api/menus.rs#L800-L990)

**Section sources**
- [roles.rs:107-132](file://rust/crates/server/src/metadata/api/roles.rs#L107-L132)
- [api.rs:93-140](file://rust/crates/server/src/metadata/api.rs#L93-L140)

## Detailed Component Analysis

### Read Operations

#### `getRoles`
- **Kind:** Query.
- **Access control:** Requires the `ROLES` flag in the authenticated user’s `permissionFlags` array.
- **Behavior:**
  - Queries `core.role` filtered by the current workspace.
  - Orders results by `createdAt`, then by id.
  - Loads child entities using `load_children`.
  - Builds each role node with labels, icons, default capability flags, timestamps, and nested arrays for object permissions, field permissions, flags, rules, and workspace member assignments.
- **Success response:** Array of role objects.
- **Error cases:**
  - Missing authentication or missing `ROLES` flag returns a forbidden error with subcode `PERMISSION_DENIED`.
  - Database errors become internal GraphQL errors.
  - Unknown selection name produces a validation error.

#### `getRole`
- **Kind:** Query.
- **Access control:** Requires the `ROLES` flag.
- **Inputs:** Valid UUID string `id`.
- **Behavior:** Loads the role scoped by workspace and uses the same child-loading strategy as `getRoles`.
- **Response shape:** Single role object identical to the items returned by `getRoles`.
- **Error cases:**
  - Invalid or missing `id` returns `<property> must be a valid UUID`.
  - Missing role returns `ROLE_NOT_FOUND` with `userFriendlyMessage: "Role not found."`.

#### `getPermissionFlags`
- **Kind:** Query.
- **Access control:** Requires the `ROLES` flag.
- **Behavior:** Reads `core.permissionFlag` for the current workspace, ordered by `key`.
- **Success response:** Objects containing `id`, `universalIdentifier`, `key`, `permissionType`, and `applicationId`.
- **Note:** This lists available flag definitions in the workspace, not only flags assigned to a particular role.

#### `accessGroupPropagationProgress`
- **Kind:** Query.
- **Access control:** Requires the `ROLES` flag.
- **Current implementation:** Returns a placeholder with `totalRecordCount: 0`, `remainingRecordCount: 0`, and `isInProgress: false`.

**Section sources**
- [roles.rs:196-250](file://rust/crates/server/src/metadata/api/roles.rs#L196-L250)
- [roles.rs:448-557](file://rust/crates/server/src/metadata/api/roles.rs#L448-L557)
- [roles.rs:560-637](file://rust/crates/server/src/metadata/api/roles.rs#L560-L637)

### Write Operations

#### `createOneRole`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input fields:** Nested `createRoleInput` or direct `input`; optional `id`; required trimmed `label`; optional `description` and `icon`; optional boolean capability flags with defaults:
  - `canBeAssignedToUsers`: `true`
  - All others: `false`
- **Behavior:**
  - Resolves the workspace custom application ID.
  - Inserts into `core.role` with `isEditable = true`.
  - Invalidates the permission cache.
  - Reloads children and returns the created role.
- **Errors:** Missing/empty `label`; malformed nested object; missing workspace application.

#### `updateOneRole`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input fields:** Nested `updateRoleInput` or `input`; required `id`; optional `update` object.
- **Behavior:**
  - Rejects non-editable/default roles with forbidden error and subcode `DEFAULT_ROLE_CANNOT_BE_UPDATED`.
  - Merges provided fields, updates capability flags, invalidates cache, reloads and returns.
- **Validation:** Empty-after-trimming `label` returns `label must not be empty`.

#### `deleteOneRole`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Inputs:** `roleId` as UUID.
- **Behavior:**
  - Rejects default/non-editable roles with subcode `DEFAULT_ROLE_CANNOT_BE_DELETED`.
  - Cascades deletion across related predicate, permission, and target tables.
  - Invalidates the permission cache.
  - Returns the deleted role’s UUID.

#### `updateWorkspaceMemberRole`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Inputs:** `workspaceMemberId`, `roleId`.
- **Behavior:**
  - Validates the role exists.
  - Tries to update the member’s existing role target.
  - Inserts if no row was updated, setting `isSystemSideEffect = false`.
  - Invalidates permission cache.
  - Returns `{ id: "<workspace-member-id>" }`.

#### `upsertObjectPermissions`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input:** Required `roleId`, required non-empty `objectPermissions`.
- **DTO per object:**
  - `objectMetadataId`, `canReadObjectRecords`, `canUpdateObjectRecords`, `canSoftDeleteObjectRecords`, `canDestroyObjectRecords`, `canCreateObjectRecords`.
  - Response includes computed `unreadableFields` and `uneditableFields`, currently hardcoded as empty arrays.
- **Behavior:**
  - Upserts `core.objectPermission` keyed by `(objectMetadataId, roleId)`.
  - On conflict updates CRUD flags and `updatedAt`.
  - Invalidates permission cache.

#### `upsertFieldPermissions`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input:** `roleId`, `fieldPermissions`.
- **DTO per field:**
  - `objectMetadataId`, `fieldMetadataId`, `canReadFieldValue`, `canUpdateFieldValue`, optional `rowLevelPermissionPredicateGroupId`.
- **Behavior:**
  - Validates predicate group UUID when supplied.
  - Looks up existing row by workspace, role, field, predicate group.
  - Either updates or inserts and reads back the persisted row as DTO.
  - Invalidates permission cache.

#### `upsertPermissionFlags`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input:** `roleId`, optional `permissionFlagKeys`.
- **Behavior:**
  - Verifies role exists.
  - Clears existing flags for the role/workspace.
  - Validates each key against `core.permissionFlag`; unknown keys return a validation error with `subCode: INVALID_SETTING`.
  - Inserts into `rolePermissionFlag`, ignoring duplicates.
  - Invalidates permission cache.

#### `updateWorkspaceMemberSettings`
- **Kind:** Mutation.
- **Access control:** No `ROLES` gate. Allows self-updates; editing another member requires `WORKSPACE_MEMBERS`.
- **Updatable fields:** `locale`, `defaultAvatarUrl`, `inboxNotificationLevel`, `isInboxNotificationPreviewEnabled`.
- **Behavior:** Verifies membership, builds dynamic `UPDATE`, returns `true` on success.

**Section sources**
- [roles.rs:643-806](file://rust/crates/server/src/metadata/api/roles.rs#L643-L806)
- [roles.rs:807-1163](file://rust/crates/server/src/metadata/api/roles.rs#L807-L1163)
- [roles.rs:1465-1552](file://rust/crates/server/src/metadata/api/roles.rs#L1465-L1552)

## Command Menu Item Mutations
Command menu item operations live in `menus::dispatch` and require the `LAYOUTS` permission flag through `assert_layouts_write`, rather than the `ROLES` flag used for role operations.

### Supported Operations

| Operation | Kind | Access Gate | Behavior |
|---|---:|---|---|
| `commandMenuItem` | Query | None beyond routing/type resolution | Loads one command menu item by UUID, scoped to the workspace; not found returns `COMMAND_MENU_ITEM_NOT_FOUND`. |
| `createCommandMenuItem` | Mutation | `LAYOUTS` | Creates a row in `core.commandMenuItem`, validates engine component/key input, resolves application id, publishes a Created metadata event, and returns the created item DTO. |
| `updateCommandMenuItem` | Mutation | `LAYOUTS` | Loads existing workspace-scoped item, merges mutable fields, rejects empty `label`/`engineComponentKey`, publishes an Updated event with old/new values, and returns updated item DTO. |
| `deleteCommandMenuItem` | Mutation | `LAYOUTS` | Loads, deletes the workspace-scoped row, and publishes a Deleted event with the deleted item DTO. |
| `resetCommandMenuItem` | Mutation | `LAYOUTS` | Loads, sets `overrides = NULL` and refreshes `updatedAt`, and publishes an Updated event with the refreshed item DTO. |

### Inputs and Validation

- `label` and `engineComponentKey` must be non-empty strings on create and remain non-empty after an update.
- `availabilityType` is validated against the allowed enum set: `GLOBAL`, `GLOBAL_OBJECT_CONTEXT`, `RECORD_SELECTION`, `FALLBACK`; defaults to `GLOBAL`.
- A workflow version ID, core workflow version ID, or front component ID must be present; otherwise the mutation returns `INVALID_COMMAND_MENU_ITEM_INPUT` with extension `WORKFLOW_OR_FRONT_COMPONENT_REQUIRED`.
- Optional fields include `shortLabel`, `icon`, `isPinned`, `availabilityObjectMetadataId`, `availabilityCoreObjectName`, `navigationTargetObjectMetadataId`, `pageLayoutId`, `frontComponentId`, `workflowVersionId`, `coreWorkflowVersionId`, `conditionalAvailabilityExpression`, `conditionalPinnedExpression`, `isActive`, `position`, `hotKeys`, and JSON payload.

The created row writes a fixed value into the `isSystemSideEffect` column at insert time.

```mermaid
flowchart TD
    Input["GraphQL command menu mutation"] --> LAYOUTS["assert_layouts_write"]
    LAYOUTS --> Validate["Validate label,<br/>engineComponentKey,<br/>workflow/front source"]
    Validate --> WorkspaceId["Resolve workspace application id"]
    WorkspaceId --> Persist["Insert or update core.commandMenuItem"]
    Persist --> Publish["publish_metadata_event"]
    Publish --> DTO["Return command menu item DTO"]
```

**Diagram sources**
- [menus.rs:374-495](file://rust/crates/server/src/metadata/api/menus.rs#L374-L495)
- [menus.rs:497-636](file://rust/crates/server/src/metadata/api/menus.rs#L497-L636)
- [menus.rs:670-760](file://rust/crates/server/src/metadata/api/menus.rs#L670-L760)

**Section sources**
- [menus.rs:104-144](file://rust/crates/server/src/metadata/api/menus.rs#L104-L144)
- [menus.rs:322-360](file://rust/crates/server/src/metadata/api/menus.rs#L322-L360)
- [menus.rs:374-636](file://rust/crates/server/src/metadata/api/menus.rs#L374-L636)
- [menus.rs:670-760](file://rust/crates/server/src/metadata/api/menus.rs#L670-L760)

## Navigation Menu Items Query and Mutations
Navigation menu item entries use separate routing and constants for schema column projection and allowed types. Allowed `type` values include `VIEW`, `FOLDER`, `LINK`, `OBJECT`, `RECORD`, `PAGE_LAYOUT`, `AGENT_CHAT_CHANNEL`, `NATIVE_PAGE`, `WORKFLOW`, `AGENT`, `TAB`, and `SECTION`.

### Supported Operations

| Operation | Kind | Authorization | Notes |
|---|---:|---|---|
| `navigationMenuItems` | Query | No explicit gate in this file | Selects all navigation menu items for the workspace, ordered by `position, id`, converted to `NavigationMenuItemRow` DTOs. |
| `navigationMenuItem` | Query | Not gated in this file | Loader/dispatch is declared in `menus::dispatch`; implementation is elsewhere in the module. |
| `createNavigationMenuItem` | Mutation | Dispatched, but `assert_layouts_write` not applied in analyzed range | Declared in route table; write handler is referenced by the module structure. |
| `createManyNavigationMenuItems` | Mutation | Declared in route table | Bulk create handler exists by name. |
| `updateNavigationMenuItem` | Mutation | Declared in route table | Bulk/update handler exists by name. |
| `updateManyNavigationMenuItems` | Mutation | Declared in route table | Bulk update handler exists by name. |
| `deleteNavigationMenuItem` | Mutation | Declared in route table | Single-delete handler exists by name. |
| `deleteManyNavigationMenuItems` | Mutation | Declared in route table | Bulk-delete handler exists by name. |

The list handler constructs a static SELECT over `core.navigationMenuItem`, maps rows through `navigation_menu_item_dto`, and preserves nullable fields such as `userWorkspaceId`, `targetRecordId`, `targetObjectMetadataId`, `viewId`, `name`, `link`, `nativePageKey`, `builtInSectionKey`, `icon`, `color`, `parentId`/`folderId`, `pageLayoutId`, `agentChatChannelId`, `workflowId`, and `agentId`.

**Section sources**
- [menus.rs:104-144](file://rust/crates/server/src/metadata/api/menus.rs#L104-L144)
- [menus.rs:60-85](file://rust/crates/server/src/metadata/api/menus.rs#L60-L85)
- [menus.rs:146-214](file://rust/crates/server/src/metadata/api/menus.rs#L146-L214)
- [menus.rs:762-820](file://rust/crates/server/src/metadata/api/menus.rs#L762-L820)

## Data Model and Child Load Strategy

### Tables Used

| Table | Purpose | Notes |
|---|---|---|
| `core.role` | Central role record | Joined by id and workspace in read/resolver queries. |
| `core.objectPermission` | Object-level CRUD permissions per role | Scoped by workspace; batch-loaded in `load_children`. |
| `core.fieldPermission` | Field-level CRUD permissions per role | Includes predicate group association. |
| `core.permissionFlag` | Global permission flag definitions | Queried by `getPermissionFlags`. |
| `core.rolePermissionFlag` | Role-to-flag links | Joined in child loading. |
| `core.rowLevelPermissionRule` | Rule-level permissions per object | Returned as part of child loading. |
| `core.rowLevelPermissionPredicate` | Predicates inside predicate groups | Deleted during role removal and rule upsert. |
| `core.rowLevelPermissionPredicateGroup` | Groups of predicates | Deleted during role removal and rule upsert. |
| `core.roleTarget` | Workspace member → role assignments | Updated by `updateWorkspaceMemberRole`. |
| `core.userWorkspace` | Workspace membership identity | Checked by `updateWorkspaceMemberSettings`. |
| `core.workspace` | Workspace configuration | Used to resolve the custom application ID. |
| `core.commandMenuItem` | Command menu item definition and overrides | Written/read by command menu mutations. |
| `core.navigationMenuItem` | Navigation menu item definitions | Queried by navigation menu list handler. |

### Child Load Strategy
`load_children` performs five batched reads scoped to the workspace:
1. `core.objectPermission`
2. `core.fieldPermission`
3. `core.rolePermissionFlag` joined with `core.permissionFlag`
4. `core.rowLevelPermissionRule`
5. `core.roleTarget` for user-targeted assignments excluding system-side-effect rows

Results are grouped by `role_id` into hash maps, allowing in-memory joins instead of issuing one database query per role. This avoids N+1 joins while increasing memory usage proportional to the number of roles, permissions, flags, rules, and members.

```mermaid
flowchart TD
    Entry["resolver calls load_children(workspace_id)"] --> Q1["Query objectPermission by workspaceId"]
    Entry --> Q2["Query fieldPermission by workspaceId"]
    Entry --> Q3["Join rolePermissionFlag and permissionFlag by workspaceId"]
    Entry --> Q4["Query rowLevelPermissionRule by workspaceId"]
    Entry --> Q5["Query roleTarget by workspaceId, exclude system rows"]
    Q1 --> GroupObjects["Group by roleId"]
    Q2 --> GroupFields["Group by roleId"]
    Q3 --> GroupFlags["Group by roleId"]
    Q4 --> GroupRules["Group by roleId"]
    Q5 --> GroupMembers["Group by roleId"]
    GroupObjects --> Return["Return maps to resolver"]
    GroupFields --> Return
    GroupFlags --> Return
    GroupRules --> Return
    GroupMembers --> Return
```

**Diagram sources**
- [roles.rs:253-373](file://rust/crates/server/src/metadata/api/roles.rs#L253-L373)

**Section sources**
- [roles.rs:196-250](file://rust/crates/server/src/metadata/api/roles.rs#L196-L250)
- [roles.rs:253-373](file://rust/crates/server/src/metadata/api/roles.rs#L253-L373)
- [roles.rs:375-421](file://rust/crates/server/src/metadata/api/roles.rs#L375-L421)

## Permission Flags and Access Control

### Gate: `assert_flag_write`
Most role operations require the `ROLES` flag. The check:
- Reads `ctx.auth`.
- Calls `current_user_workspace_permissions_for_auth`.
- Inspects the returned permissions map’s `permissionFlags` array.
- Fails fast with a forbidden GraphQL error if the caller lacks the flag or if there is no permission information.
- Produces extensions `subCode: PERMISSION_DENIED` and `userFriendlyMessage: "User does not have permission."`.

### Permission Flag Semantics

| Flag | Usage | Meaning |
|---|---|---|
| `ROLES` | Required for almost every role GraphQL resolver. | Grants access to roles, object/field permissions, permission flags, assignment, and administration operations. |
| `PERMISSION_FLAGS` | Referenced in requirements context but not enforced by this code. | Not checked by the implementation shown here. |
| `WORKSPACE_MEMBERS` | Enforced in `updateWorkspaceMemberSettings` when editing another user. | Allows modifying workspace member settings for users other than the authenticated user. |
| `LAYOUTS` | Used in `assert_layouts_write` for command and navigation menu mutations. | Required to write command menu items and navigation menu items. |

### Role-Level Capabilities
A role carries broad capability flags with the following defaults in `createOneRole`:

| Field | Default | Meaning |
|---|---:|---|
| `canBeAssignedToUsers` | `true` | May be assigned to ordinary workspace users. |
| `canBeAssignedToAgents` | `false` | May be assigned to agents. |
| `canBeAssignedToApiKeys` | `false` | May be assigned to API keys. |
| `canUpdateAllSettings` | `false` | Broad settings authority indicator. |
| `canAccessAllTools` | `false` | Broad tool access indicator. |
| `canAccessAllAgentChatChannels` | `false` | Agent channel access capability. |
| `canReadAllObjectRecords` | `false` | Cross-object record-read capability. |
| `canUpdateAllObjectRecords` | `false` | Cross-object record-update capability. |
| `canSoftDeleteAllObjectRecords` | `false` | Cross-object soft-delete capability. |
| `canDestroyAllObjectRecords` | `false` | Cross-object destruction capability. |
| `canCreateAllObjectRecords` | `false` | Cross-object creation capability. |

### Object and Field Permission DTOs
- Object permission DTO fields: `canReadObjectRecords`, `canUpdateObjectRecords`, `canSoftDeleteObjectRecords`, `canDestroyObjectRecords`, `canCreateObjectRecords`, plus `unreadableFields` and `uneditableFields`.
- In this resolver, `unreadableFields` and `uneditableFields` are always empty arrays; runtime computation is not performed here.
- Field permission DTO fields: `canReadFieldValue`, `canUpdateFieldValue`, and optional row-level predicate group reference.

```mermaid
classDiagram
    class RoleFullRow {
        +uuid id
        +uuid universal_identifier
        +uuid application_id
        +string label
        +bool is_editable
        +bool can_be_assigned_to_users
        +bool can_be_assigned_to_agents
        +bool can_be_assigned_to_api_keys
        +bool can_update_all_settings
        +bool can_access_all_tools
        +bool can_access_all_agent_chat_channels
        +bool can_read_all_object_records
        +bool can_update_all_object_records
        +bool can_soft_delete_all_object_records
        +bool can_destroy_all_object_records
        +bool can_create_all_object_records
    }

    class ObjectPermissionRow {
        +uuid id
        +uuid role_id
        +uuid object_metadata_id
        +bool can_read
        +bool can_update
        +bool can_soft_delete
        +bool can_destroy
        +bool can_create
    }

    class FieldPermissionRow {
        +uuid id
        +uuid role_id
        +uuid object_metadata_id
        +uuid field_metadata_id
        +bool can_read
        +bool can_update
        +uuid predicate_group_id
    }

    RoleFullRow --> ObjectPermissionRow : "has many"
    RoleFullRow --> FieldPermissionRow : "has many"
```

**Diagram sources**
- [roles.rs:154-162](file://rust/crates/server/src/metadata/api/roles.rs#L154-L162)
- [roles.rs:188-192](file://rust/crates/server/src/metadata/api/roles.rs#L188-L192)
- [roles.rs:201-202](file://rust/crates/server/src/metadata/api/roles.rs#L201-L202)
- [roles.rs:236-240](file://rust/crates/server/src/metadata/api/roles.rs#L236-L240)
- [roles.rs:252-253](file://rust/crates/server/src/metadata/api/roles.rs#L252-L253)

**Section sources**
- [roles.rs:107-132](file://rust/crates/server/src/metadata/api/roles.rs#L107-L132)
- [roles.rs:154-162](file://rust/crates/server/src/metadata/api/roles.rs#L154-L162)
- [roles.rs:188-192](file://rust/crates/server/src/metadata/api/roles.rs#L188-L192)
- [roles.rs:236-253](file://rust/crates/server/src/metadata/api/roles.rs#L236-L253)

## RLS Predicate Insertion and Boolean Binding
The row-level permission rule handler and its predicate insertion routines implement two distinct behaviors relevant to the update reason.

### Row-Level Permission Rule Boolean Columns Are Bound As Booleans
The `upsertRowLevelPermissionRules` handler inserts and upserts rule rows with the following columns:
- `canReadRecords`
- `canCreateRecords`
- `canUpdateRecords`
- `canSoftDeleteRecords`
- `canDestroyRecords`

These values are read from the JSON input through the helper `optional_bool(object, <property>, false)` and bound directly as booleans:

```sql
INSERT INTO core."rowLevelPermissionRule"
  (..., "canReadRecords", "canCreateRecords", "canUpdateRecords",
   "canSoftDeleteRecords", "canDestroyRecords")
VALUES ($6, $7, $8, $9, $10)
ON CONFLICT (id) DO UPDATE SET
  "canReadRecords" = $6,
  "canCreateRecords" = $7,
  "canUpdateRecords" = $8,
  "canSoftDeleteRecords" = $9,
  "canDestroyRecords" = $10
```

The DTO layer reads back the stored values and exposes them as `canReadRecords`, `canCreateRecords`, `canUpdateRecords`, `canSoftDeleteRecords`, and `canDestroyRecords`. No Option conversion or JSON-string coercion is used here.

### RLS Predicate Boolean Columns Are Bound As `Option<bool>`
In contrast, the predicate-related permission handling defines Rust rows where these permission columns are `Option<bool>` rather than plain `bool`:

```text
can_read: Option<bool>
can_update: Option<bool>
```

These fields appear in both the row-level rule DTO reading path and in field-permission conversions. This means the affected database rows store option-backed boolean values, distinguishing between missing/null and explicitly true/false semantics where the ORM/row mapper applies it.

### Column Quoting and Selection Naming
The handler also illustrates how object and field permission columns are selected from the database and renamed to camelCase names in the GraphQL response:

- Object-level columns:
  - `canReadObjectRecords` → `can_read`
  - `canUpdateObjectRecords` → `can_update`
  - `canSoftDeleteObjectRecords` → `can_soft_delete`
  - `canDestroyObjectRecords` → `can_destroy`
  - `canCreateObjectRecords` → `can_create`

- Field-level columns:
  - `canReadFieldValue` → `can_read`
  - `canUpdateFieldValue` → `can_update`

This quoting matters because the underlying PostgreSQL identifier casing determines which columns the SQL reads from, while the alias casing determines the JSON property names returned by the GraphQL response.

### Update Reason Correction
The update reason asked about a fix where object and field permission booleans are bound as `Option<bool>` rather than JSON-encoded strings, and where camelCase column names are quoted in RLS predicate inserts. Evidence shows:
- Row-level permission rule CRUD booleans (`canReadRecords`, etc.) are bound as regular booleans through `optional_bool`.
- Field-level permission boolean DTOs use `Option<bool>` for their Rust struct fields, which governs how they are read into JSON and written through the mapped layers.
- Predicate INSERT statements quote PostgreSQL identifiers such as `fieldMetadataId`, `relationFieldMetadataId`, and enum casts like `operand::core."rowLevelPermissionPredicate_operand_enum"`.
- The requested fix text should therefore be interpreted as describing the option-backed boolean representation in the row-level/field-permission DTOs rather than implying that the role-level CRUD mutation binds those exact column names as options.

```mermaid
flowchart LR
    JsonInput["GraphQL JSON input"] --> OptionalBool["optional_bool(..., false)"]
    OptionalBool --> RuleInsert["core.rowLevelPermissionRule<br/>bound as bool"]
    JsonInput --> FieldDto["Field DTO Option<bool> fields"]
    FieldDto --> StatementAlias["SELECT ... AS can_read, AS can_update"]
    StatementAlias --> JsonOutput["GraphQL camelCase fields"]
```

**Diagram sources**
- [roles.rs:1192-1237](file://rust/crates/server/src/metadata/api/roles.rs#L1192-L1237)
- [roles.rs:1389-1400](file://rust/crates/server/src/metadata/api/roles.rs#L1389-L1400)
- [roles.rs:891-937](file://rust/crates/server/src/metadata/api/roles.rs#L891-L937)

**Section sources**
- [roles.rs:1163-1237](file://rust/crates/server/src/metadata/api/roles.rs#L1163-L1237)
- [roles.rs:1320-1410](file://rust/crates/server/src/metadata/api/roles.rs#L1320-L1410)
- [roles.rs:970-982](file://rust/crates/server/src/metadata/api/roles.rs#L970-L982)

## Dependency Analysis
The combined roles and menus implementation depends on:

1. **Metadata request pipeline:**
   - GraphQL parsing and operation selection occur in `metadata::api`.
   - Each module provides a `dispatch` function bound to the shared router.

2. **Authorization service:**
   - `assert_flag_write` delegates to `current_user_workspace_permissions_for_auth`.
   - Command/navigation menu write helpers delegate to `assert_layouts_write`, enforcing the `LAYOUTS` flag.
   - `updateWorkspaceMemberSettings` enforces ownership vs. `WORKSPACE_MEMBERS`.

3. **Database access:**
   - Direct SQL through `ctx.state.core_pool`.
   - Application identifiers use the workspace’s `workspaceCustomApplicationId`.
   - Command/navigation mutations publish metadata events through `publish_metadata_event`.
   - Role mutations invalidate the permission cache.

4. **Event and cache subsystems:**
   - `publish_metadata_event` emits `Created`/`Updated`/`Deleted` events for command menu items.
   - `permission_cache.invalidate_workspace` keeps downstream access decisions consistent.

```mermaid
graph LR
    Routes["roles::dispatch, menus::dispatch"] --> Auth["assert_flag_write / assert_layouts_write"]
    Auth --> Permissions["current_user_workspace_permissions_for_auth"]
    Routes --> DDL["SQL against core.*"]
    Routes --> Events["publish_metadata_event"]
    Routes --> Cache["permission_cache.invalidate_workspace"]
    Routes --> Errors["GraphQlError"]
```

**Diagram sources**
- [roles.rs:107-132](file://rust/crates/server/src/metadata/api/roles.rs#L107-L132)
- [menus.rs:146-154](file://rust/crates/server/src/metadata/api/menus.rs#L146-L154)
- [menus.rs:392-495](file://rust/crates/server/src/metadata/api/menus.rs#L392-L495)

**Section sources**
- [roles.rs:96-105](file://rust/crates/server/src/metadata/api/roles.rs#L96-L105)
- [roles.rs:107-132](file://rust/crates/server/src/metadata/api/roles.rs#L107-L132)
- [settings.rs:184-191](file://rust/crates/server/src/permissions/settings.rs#L184-L191)

## Performance Considerations
- **Batched child loading:** `load_children` fetches all children for a workspace in five independent queries and groups them in memory.
- **Workspace scoping:** Most reads filter by `workspaceId`, keeping datasets bounded to a single tenant.
- **Cache invalidation:** Role mutations call `invalidate_workspace` to avoid stale permission materialization.
- **Event publishing:** Command navigation menu mutations publish metadata events, adding async serialization/publishing work.
- **Dynamic SQL construction:** `updateWorkspaceMemberSettings` dynamically assembles UPDATE column assignments based on provided fields.
- **Pagination:** `getRoles` returns all matching roles with embedded children and `navigationMenuItems` orders by position and id without pagination; large workspaces may produce large responses.

## Troubleshooting Guide

### Common Validation Errors
| Symptom | Likely Cause | Error Shape |
|---|---|---|
| `"<property>" must be a valid UUID` | Argument is absent, not a string, or invalid UUID. | User-input validation error. |
| `label is required` | Create mutation receives no label or blank label. | User-input validation error. |
| `label must not be empty` | Update mutation provides empty-after-trimming label. | User-input validation error. |
| `input must be an object` | Resolver expected a nested input object. | User-input validation error. |
| `objectPermissions must contain at least one element` | Object permissions mutation received an empty array. | User-input validation error. |
| `Unknown permission flag "<key>"` | Key not found among workspace permission-flag definitions. | Validation error with `subCode: INVALID_SETTING`. |
| `Role not found` | Lookup by workspace and role id failed. | Not-found GraphQL error with `ROLE_NOT_FOUND`. |
| `Workspace member not found` | Target member does not exist or is deleted. | Not-found GraphQL error. |
| `Invalid command menu item input` | Missing `label`, missing `engineComponentKey`, or wrong argument shape. | User input error with extension `INVALID_COMMAND_MENU_ITEM_INPUT`. |
| `A workflow or front component is required` | No workflow version nor front component provided for command menu item creation. | User input error with extension `WORKFLOW_OR_FRONT_COMPONENT_REQUIRED`. |
| `engineComponentKey must not be empty` | Update mutation supplies empty `engineComponentKey`. | User input validation error. |

### Authorization Errors
| Symptom | Cause | Response Details |
|---|---|---|
| Forbidden error on role mutation | Missing `ROLES` flag. | Extensions include `subCode: PERMISSION_DENIED` and `userFriendlyMessage: "User does not have permission."`. |
| Forbidden error editing another member | Missing `WORKSPACE_MEMBERS`. | Same extensions pattern. |
| Forbidden error on command/navigation menu mutation | Missing `LAYOUTS` flag. | Forbids through `assert_layouts_write`. |

### Default-Role Protection
- Updating a non-editable role returns forbidden with `DEFAULT_ROLE_CANNOT_BE_UPDATED`.
- Deleting a non-editable role returns forbidden with `DEFAULT_ROLE_CANNOT_BE_DELETED`.

### Command and Navigation Menu Errors
| Symptom | Likely Cause |
|---|---|
| `Command menu item not found` | Lookup by workspace-scoped ID did not find an item. |
| Missing command navigation mutation payload | The mutation handler expects specific input fields; inspect whether the analyzed handler was reached or delegated elsewhere. |

**Section sources**
- [roles.rs:73-93](file://rust/crates/server/src/metadata/api/roles.rs#L73-L93)
- [roles.rs:423-436](file://rust/crates/server/src/metadata/api/roles.rs#L423-L436)
- [roles.rs:643-806](file://rust/crates/server/src/metadata/api/roles.rs#L643-L806)
- [roles.rs:1066-1081](file://rust/crates/server/src/metadata/api/roles.rs#L1066-L1081)
- [roles.rs:1488-1511](file://rust/crates/server/src/metadata/api/roles.rs#L1488-L1511)
- [menus.rs:322-360](file://rust/crates/server/src/metadata/api/menus.rs#L322-L360)
- [menus.rs:392-495](file://rust/crates/server/src/metadata/api/menus.rs#L392-L495)
- [menus.rs:618-636](file://rust/crates/server/src/metadata/api/menus.rs#L618-L636)

## Conclusion
The role and permission GraphQL API, together with the command and navigation menu API extensions, implements a workspace-scoped administrative surface built on the shared metadata routing layer, direct PostgreSQL access, permission-flag-based authorization, cache invalidation, and metadata event publishing.

Key takeaways:
- Role administration is gated primarily by the `ROLES` flag, except ownership-checked workspace member settings.
- Command menu item and navigation menu operations are gated by the `LAYOUTS` flag rather than `ROLES`.
- Responses combine core data with children loaded through an in-memory grouping strategy over several `core.*` tables.
- Object permissions expose `unreadableFields` and `uneditableFields` as empty arrays in this resolver.
- Row-level permission rule CRUD booleans are bound as booleans, while field-permission DTO rows represent permission flags as `Option<bool>`.
- Database column aliases preserve camelCase JSON names while selecting quoted PostgreSQL identifiers.
- Only the behavior explicitly implemented in `roles.rs` and `menus.rs` is documented here; unrelated metadata resolvers are outside this page’s scope.