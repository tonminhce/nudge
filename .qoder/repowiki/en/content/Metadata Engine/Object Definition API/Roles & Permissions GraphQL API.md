# Roles & Permissions GraphQL API

<cite>
**Referenced Files in This Document**
- [roles.rs](file://rust/crates/server/src/metadata/api/roles.rs)
- [api.rs](file://rust/crates/server/src/metadata/api.rs)
- [settings.rs](file://rust/crates/server/src/permissions/settings.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Data Model and Child Load Strategy](#data-model-and-child-load-strategy)
7. [Permission Flags and Access Control](#permission-flags-and-access-control)
8. [Dependency Analysis](#dependency-analysis)
9. [Performance Considerations](#performance-considerations)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction
This document describes the role and permission GraphQL surface implemented in `rust/crates/server/src/metadata/api/roles.rs`. It documents the supported operations, inputs, outputs, validation rules, error responses, database tables used, and the access-control checks that gate write operations. The surface is focused on roles, object-level permissions, field-level permissions, permission flags, row-level permission rules, workspace member assignment, and selected workspace member settings updates.

The implementation lives behind the shared metadata GraphQL router, which parses the request, selects the operation, constructs an `OperationContext`, and dispatches to the resolver through a single dispatch function. Only the behavior explicitly present in `roles.rs` is documented here; other metadata resolvers are not part of this scope.

## Project Structure
The route table for metadata GraphQL endpoints is defined by the metadata API module. It mounts a single router at path `/`, accepting both GET (query parameter–based) and POST requests for GraphQL execution. The `roles` module is declared as a sibling module under `metadata::api`.

```mermaid
graph TB
    Router["GraphQL Router<br/>Mounts /"] --> Dispatch["Operation Dispatcher"]
    Dispatch --> RoleDispatch["roles::dispatch"]
    RoleDispatch --> Reads["Read Resolvers"]
    RoleDispatch --> Writes["Write Resolvers"]
    Reads --> DB["PostgreSQL Core Schema"]
    Writes --> Cache["Permission Cache Invalidation"]
    Writes --> DB
```

**Diagram sources**
- [api.rs:48-63](file://rust/crates/server/src/metadata/api.rs#L48-L63)
- [api.rs:93-140](file://rust/crates/server/src/metadata/api.rs#L93-L140)
- [roles.rs:13-38](file://rust/crates/server/src/metadata/api/roles.rs#L13-L38)

**Section sources**
- [api.rs:1-40](file://rust/crates/server/src/metadata/api.rs#L1-L40)
- [roles.rs:13-38](file://rust/crates/server/src/metadata/api/roles.rs#L13-L38)

## Core Components

### Route Table and Validation Gate
`roles::dispatch` routes incoming GraphQL selection names to the corresponding handler. Read fields must originate from a query operation, while mutation fields must originate from a non-query operation. Unknown selection names return a validation error with the message `Cannot query field "<name>" on type.`

| GraphQL Operation | Kind | Purpose | Write Flag Requirement |
|---|---:|---|---:|
| `getRoles` | Query | Lists all roles in the current workspace, together with related child data. | `ROLES` |
| `getRole` | Query | Loads one role by UUID, plus related child data. | `ROLES` |
| `getPermissionFlags` | Query | Lists all permission flag definitions in the workspace. | `ROLES` |
| `accessGroupPropagationProgress` | Query | Reports propagation progress for access groups. | `ROLES` |
| `createOneRole` | Mutation | Creates a new role with defaults for many capability flags. | `ROLES` |
| `updateOneRole` | Mutation | Updates an existing editable role’s capabilities and display fields. | `ROLES` |
| `deleteOneRole` | Mutation | Removes a role and its related permission rows and targets. | `ROLES` |
| `updateWorkspaceMemberRole` | Mutation | Assigns or updates the role target for a workspace member. | `ROLES` |
| `upsertObjectPermissions` | Mutation | Upserts object-level permissions for role records. | `ROLES` |
| `upsertFieldPermissions` | Mutation | Upserts field-level permissions, including predicate group associations. | `ROLES` |
| `upsertPermissionFlags` | Mutation | Replaces the set of linked permission flags for a role. | `ROLES` |
| `upsertRowLevelPermissionRules` | Mutation | Persists row-level permission rules and their predicates/groups. | Referenced but implementation not reached in the analyzed range. |
| `updateWorkspaceMemberSettings` | Mutation | Updates user-facing workspace member settings. | Requires caller to own the member or have `WORKSPACE_MEMBERS`. |

The `assert_flag_write` helper performs three checks:
1. The request must include authentication context.
2. The caller’s current workspace permissions are fetched through `current_user_workspace_permissions_for_auth`.
3. The returned `permissionFlags` array must contain the required flag as a string value.

If authorization fails, the response includes:
- HTTP status derived from a forbidden GraphQL error.
- Extension field `subCode` equal to `PERMISSION_DENIED`.
- Extension field `userFriendlyMessage` equal to `User does not have permission.`

**Section sources**
- [roles.rs:13-38](file://rust/crates/server/src/metadata/api/roles.rs#L13-L38)
- [roles.rs:107-132](file://rust/crates/server/src/metadata/api/roles.rs#L107-L132)

## Architecture Overview
All read and write handlers follow the same basic flow:
1. Validate input arguments and UUIDs.
2. Apply write-flag checks where applicable.
3. Query or mutate the PostgreSQL core schema using prepared statements.
4. Update application state such as cache invalidation.
5. Return strongly shaped JSON responses mapped from database rows.

```mermaid
sequenceDiagram
    participant Client as "GraphQL Client"
    participant Router as "Metadata Router"
    participant Dispatcher as "roles::dispatch"
    participant Handler as "Resolver Function"
    participant Database as "PostgreSQL Core"
    participant PermissionCache as "Permission Cache"

    Client->>Router: "GraphQL request"
    Router->>Dispatcher: "Parsed selection"
    Dispatcher->>Handler: "Resolve operation"
    Handler->>Database: "Validate / query / mutate"
    alt "Mutation writes metadata"
        Handler->>PermissionCache: "Invalidate workspace"
    end
    Handler-->>Client: "JSON response"
```

**Diagram sources**
- [roles.rs:13-38](file://rust/crates/server/src/metadata/api/roles.rs#L13-L38)
- [roles.rs:448-557](file://rust/crates/server/src/metadata/api/roles.rs#L448-L557)
- [roles.rs:643-806](file://rust/crates/server/src/metadata/api/roles.rs#L643-L806)
- [roles.rs:807-1163](file://rust/crates/server/src/metadata/api/roles.rs#L807-L1163)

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
  - Loads child entities by workspace using `load_children`.
  - Builds each role node with labels, icons, default flags, timestamps, and nested arrays for permissions, flags, rules, and workspace members.
- **Success response:** Array of role objects.
- **Error cases:**
  - Missing authentication or missing `ROLES` flag returns a forbidden error with subcode `PERMISSION_DENIED`.
  - Database errors are wrapped as internal GraphQL errors.
  - Unknown selection name returns a validation error.

#### `getRole`
- **Kind:** Query.
- **Access control:** Requires the `ROLES` flag.
- **Inputs:** `id` as a valid UUID string.
- **Behavior:**
  - Loads the role from `core.role` scoped by workspace.
  - Uses the same child-loading strategy as `getRoles`.
- **Response shape:** Single role object identical in structure to the items in `getRoles`.
- **Error cases:**
  - Invalid or missing `id` returns a user-input validation error: `<property> must be a valid UUID`.
  - Missing role returns a `ROLE_NOT_FOUND` error with `userFriendlyMessage: "Role not found."`.

#### `getPermissionFlags`
- **Kind:** Query.
- **Access control:** Requires the `ROLES` flag.
- **Behavior:**
  - Reads from `core.permissionFlag` for the current workspace.
  - Orders by `key`.
- **Success response:** Array of objects containing:
  - `id`
  - `universalIdentifier`
  - `key`
  - `permissionType`
  - `applicationId`
- **Note:** This resolver returns the flag definitions available in the workspace; it does not return only flags assigned to a particular role.

#### `accessGroupPropagationProgress`
- **Kind:** Query.
- **Access control:** Requires the `ROLES` flag.
- **Current implementation:** Returns a fixed placeholder result:
  - `totalRecordCount`: `0`
  - `remainingRecordCount`: `0`
  - `isInProgress`: `false`

**Section sources**
- [roles.rs:448-557](file://rust/crates/server/src/metadata/api/roles.rs#L448-L557)
- [roles.rs:560-637](file://rust/crates/server/src/metadata/api/roles.rs#L560-L637)

### Write Operations

#### `createOneRole`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input fields:**
  - Nested `createRoleInput` or directly `input` if supplied as a variable/argument object.
  - `id` (optional UUID; defaults to a generated v4 UUID).
  - `label` (required; trimmed non-empty).
  - `description` (optional).
  - `icon` (optional).
  - Capability flags, all optional booleans with these defaults:
    - `canBeAssignedToUsers`: `true`
    - `canBeAssignedToAgents`: `false`
    - `canBeAssignedToApiKeys`: `false`
    - `canUpdateAllSettings`: `false`
    - `canAccessAllTools`: `false`
    - `canAccessAllAgentChatChannels`: `false`
    - `canReadAllObjectRecords`: `false`
    - `canUpdateAllObjectRecords`: `false`
    - `canSoftDeleteAllObjectRecords`: `false`
    - `canDestroyAllObjectRecords`: `false`
    - `canCreateAllObjectRecords`: `false`
- **Behavior:**
  - Retrieves the workspace’s custom application ID from `core.workspace`.
  - Inserts into `core.role`; `isEditable` is hard-coded to `true`.
  - Invalidates the permission cache.
  - Reloads children and returns the created role node.
- **Errors:**
  - Missing or empty `label` returns a validation error: `label is required`.
  - Input is not an object: validation error about `createRoleInput`.
  - Missing workspace application: internal error.
  - Other database failures map to internal GraphQL errors.

#### `updateOneRole`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input fields:**
  - Nested `updateRoleInput` or `input`.
  - `id` (required).
  - `update` (optional nested update object).
- **Behavior:**
  - Looks up the existing role by workspace.
  - Rejects updates to default/non-editable roles with:
    - Forbidden error
    - Subcode `DEFAULT_ROLE_CANNOT_BE_UPDATED`
  - Merges provided fields into existing values.
  - Updates capability flags and timestamp.
  - Invalidates permission cache.
  - Reloads and returns updated role node.
- **Validation notes:**
  - A provided `label` that is empty after trimming returns `label must not be empty`.

#### `deleteOneRole`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Inputs:**
  - `roleId` as a UUID.
- **Behavior:**
  - Loads and verifies the role belongs to the current workspace.
  - Prevents deletion of non-editable roles with:
    - Forbidden error
    - Subcode `DEFAULT_ROLE_CANNOT_BE_DELETED`
  - Deletes related rows from:
    - `core.rowLevelPermissionPredicate`
    - `core.rowLevelPermissionPredicateGroup`
    - `core.rowLevelPermissionRule`
    - `core.fieldPermission`
    - `core.objectPermission`
    - `core.rolePermissionFlag`
    - `core.roleTarget`
    - `core.role`
  - Invalidates permission cache.
  - Returns the deleted role’s UUID.

#### `updateWorkspaceMemberRole`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Inputs:**
  - `workspaceMemberId`
  - `roleId`
- **Behavior:**
  - Validates that the role exists in the workspace.
  - Attempts to update the role target for the workspace member, excluding system side-effect rows.
  - If no row was updated, inserts a new entry into `core.roleTarget`.
  - Sets `isSystemSideEffect` to `false` when inserting.
  - Invalidates permission cache.
  - Returns `{ id: "<workspace-member-id>" }`.

#### `upsertObjectPermissions`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input shape:** Object with:
  - `roleId` (required UUID).
  - `objectPermissions` (required non-empty array of permission objects).
- **Child DTO:** Each object has:
  - `objectMetadataId`
  - `canReadObjectRecords`
  - `canUpdateObjectRecords`
  - `canSoftDeleteObjectRecords`
  - `canDestroyObjectRecords`
  - `canCreateObjectRecords`
  - Response also contains computed `unreadableFields` and `uneditableFields`, both hardcoded to empty arrays in the DTO.
- **Behavior:**
  - Validates the role exists.
  - For each permission object:
    - Generates a new id and universal identifier.
    - Upserts into `core.objectPermission` by unique key `(objectMetadataId, roleId)`.
    - On conflict, updates the five CRUD flags and sets `updatedAt`.
  - Invalidates permission cache.
  - Returns array of persisted object-permission nodes.

#### `upsertFieldPermissions`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input shape:** Object with:
  - `roleId`
  - `fieldPermissions` (array of field permission objects).
- **Child DTO:** Each field permission has:
  - `objectMetadataId`
  - `fieldMetadataId`
  - `canReadFieldValue`
  - `canUpdateFieldValue`
  - `rowLevelPermissionPredicateGroupId` (nullable UUID).
- **Behavior:**
  - Validates the role exists and loads the workspace application ID.
  - For each field permission:
    - Validates `rowLevelPermissionPredicateGroupId` as a UUID when present.
    - Looks for an existing row keyed by workspace, role, field, and predicate group.
    - Either updates the existing row or inserts a new row.
    - Reads back the persisted row and converts it into the standard DTO.
  - Invalidates permission cache.
  - Returns the resulting field permission nodes.

#### `upsertPermissionFlags`
- **Kind:** Mutation.
- **Access control:** Requires `ROLES`.
- **Input shape:** Object with:
  - `roleId`
  - `permissionFlagKeys` (array of strings; defaults to empty if omitted).
- **Behavior:**
  - Verifies the role exists.
  - Clears existing flags for that role and workspace.
  - For each requested flag key:
    - Validates that it is a string.
    - Looks up the flag definition in `core.permissionFlag`.
    - If unknown, returns a validation error with `subCode: INVALID_SETTING` and message indicating the unknown flag key.
    - Inserts a link into `rolePermissionFlag`, ignoring duplicates by unique constraint.
  - Invalidates permission cache.
  - Returns array of created flag-link objects.

#### `updateWorkspaceMemberSettings`
- **Kind:** Mutation.
- **Access control:** No `ROLES` gate. Instead, it enforces ownership semantics:
  - If updating the authenticated user themselves, any authenticated user may proceed.
  - If updating another member, the caller must have the `WORKSPACE_MEMBERS` flag in their `permissionFlags`.
- **Input shape:**
  - Nested `input` object.
  - `workspaceMemberId` (required).
  - `update` (optional object).
- **Updatable fields:**
  - `locale` (string or null).
  - `defaultAvatarUrl` (string or null).
  - `inboxNotificationLevel` (string or null).
  - `isInboxNotificationPreviewEnabled` (boolean).
- **Behavior:**
  - Verifies the workspace member exists and is not soft-deleted.
  - Dynamically builds an `UPDATE` statement only for provided fields.
  - Returns `true` on success.

**Section sources**
- [roles.rs:643-806](file://rust/crates/server/src/metadata/api/roles.rs#L643-L806)
- [roles.rs:807-1163](file://rust/crates/server/src/metadata/api/roles.rs#L807-L1163)
- [roles.rs:1465-1552](file://rust/crates/server/src/metadata/api/roles.rs#L1465-L1552)

## Data Model and Child Load Strategy

### Tables Used
| Table | Purpose | Notes |
|---|---|---|
| `core.role` | Central role record | Joined by id and workspace in read/resolver queries. |
| `core.objectPermission` | Object-level CRUD permissions per role | Scoped by workspace; queried in batch by `load_children`. |
| `core.fieldPermission` | Field-level CRUD permissions per role | Includes predicate group association. |
| `core.permissionFlag` | Global permission flag definitions | Queried by `getPermissionFlags`. |
| `core.rolePermissionFlag` | Many-to-many link between roles and flags | Joined in `load_children`. |
| `core.rowLevelPermissionRule` | Rule-level permissions per object | Returned as part of child loading. |
| `core.rowLevelPermissionPredicate` | Predicates inside predicate groups | Deleted during role removal. |
| `core.rowLevelPermissionPredicateGroup` | Groups of predicates | Deleted during role removal. |
| `core.roleTarget` | Workspace member → role assignments | Updated by `updateWorkspaceMemberRole`. |
| `core.userWorkspace` | Workspace membership identity | Checked by `updateWorkspaceMemberSettings`. |
| `core.workspace` | Workspace configuration | Used to resolve the custom application ID needed by identifiers. |

### Child Load Strategy
`load_children` performs five batched reads scoped to the workspace:
1. `core.objectPermission`
2. `core.fieldPermission`
3. `core.rolePermissionFlag` joined with `core.permissionFlag`
4. `core.rowLevelPermissionRule`
5. `core.roleTarget` for user-targeted assignments excluding system-side-effect rows

The results are grouped by `role_id` into hash maps:
- Objects per role
- Fields per role
- Flags per role
- Rules per role
- Workspace member ids per role

This allows the resolver layer to join children in memory rather than issuing one database query per role, improving N+1 performance when rendering multiple roles.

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
Every role mutation and most role-related reads require the caller to hold the `ROLES` flag. The check:
- Reads `ctx.auth`.
- Calls `current_user_workspace_permissions_for_auth(state, auth)`.
- Reads the `permissionFlags` array from the returned permissions map.
- Requires at least one array element whose value equals the required flag string.
- Fails fast with a forbidden GraphQL error if the caller lacks the flag or if there is no permission information.

### Permission Flag Semantics
| Flag | Usage in this file | Meaning |
|---|---|---|
| `ROLES` | Required for almost every role GraphQL resolver. | Grants access to roles, role permissions, permission flags, and related administration operations. |
| `PERMISSION_FLAGS` | Mentioned in requirements but not validated by the implementation shown. | Not enforced by the code in this file. |
| `WORKSPACE_MEMBERS` | Checked only in `updateWorkspaceMemberSettings` when editing another user. | Allows modifying settings for users other than the authenticated user. |

### Role-Level Capabilities
A role carries capability flags that describe broad permissions and assignment behavior:

| Field | Default in create | Meaning |
|---|---:|---|
| `canBeAssignedToUsers` | `true` | Whether the role may be assigned to ordinary workspace users. |
| `canBeAssignedToAgents` | `false` | Whether the role may be assigned to agents. |
| `canBeAssignedToApiKeys` | `false` | Whether the role may be assigned to API keys. |
| `canUpdateAllSettings` | `false` | Indicates broad settings authority at the role level. |
| `canAccessAllTools` | `false` | Indicates broad tool access at the role level. |
| `canAccessAllAgentChatChannels` | `false` | Indicates agent channel access capability. |
| `canReadAllObjectRecords` | `false` | Record-read capability across all objects. |
| `canUpdateAllObjectRecords` | `false` | Record-update capability across all objects. |
| `canSoftDeleteAllObjectRecords` | `false` | Record soft-delete capability across all objects. |
| `canDestroyAllObjectRecords` | `false` | Record destruction capability across all objects. |
| `canCreateAllObjectRecords` | `false` | Record creation capability across all objects. |

### Object and Field Permission DTOs
Object permissions returned by `object_permission_dto` expose per-object CRUD flags plus `unreadableFields` and `uneditableFields`. In the current implementation:
- `unreadableFields` is always an empty array.
- `uneditableFields` is always an empty array.
- Actual unreadable/uneditable computation is not performed here.

Field permissions returned by `field_permission_dto` expose per-field read/write control and an optional row-level predicate group reference.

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

    class PermissionFlagLinkRow {
        +uuid id
        +uuid role_id
        +string key
    }

    RoleFullRow --> ObjectPermissionRow : "has many"
    RoleFullRow --> FieldPermissionRow : "has many"
    RoleFullRow --> PermissionFlagLinkRow : "has many"
```

**Diagram sources**
- [roles.rs:134-195](file://rust/crates/server/src/metadata/api/roles.rs#L134-L195)
- [roles.rs:180-195](file://rust/crates/server/src/metadata/api/roles.rs#L180-L195)
- [roles.rs:214-234](file://rust/crates/server/src/metadata/api/roles.rs#L214-L234)

**Section sources**
- [roles.rs:107-132](file://rust/crates/server/src/metadata/api/roles.rs#L107-L132)
- [roles.rs:134-195](file://rust/crates/server/src/metadata/api/roles.rs#L134-L195)
- [roles.rs:214-250](file://rust/crates/server/src/metadata/api/roles.rs#L214-L250)

## Dependency Analysis
The roles resolver depends on three external layers:

1. **Metadata request pipeline:**
   - GraphQL parsing and operation selection happen in `metadata::api`.
   - `OperationContext`, workspace-scoped state, and authentication info are passed into each resolver.

2. **Permission resolution:**
   - `assert_flag_write` delegates workspace permission materialization to `current_user_workspace_permissions_for_auth`.
   - That function loads context/workspace data and returns a permissions map containing a `permissionFlags` array.
   - The roles resolver then inspects that array for required flags.

3. **Database access:**
   - All persistence is done through direct SQL queries bound against `ctx.state.core_pool`.
   - Application identifiers use the workspace’s `workspaceCustomApplicationId`.
   - Mutations invalidate the permission cache to avoid serving stale role and permission data.

```mermaid
graph LR
    RolesResolver["roles.rs resolvers"] --> Assert["assert_flag_write"]
    Assert --> PermissionService["current_user_workspace_permissions_for_auth"]
    PermissionService --> AppState["AppState / permissions layer"]
    RolesResolver --> CoreDB["core.* tables"]
    RolesResolver --> PermissionCache["Permission cache"]
    RolesResolver --> GraphQLError["GraphQlError"]
```

**Diagram sources**
- [roles.rs:107-132](file://rust/crates/server/src/metadata/api/roles.rs#L107-L132)
- [settings.rs:184-191](file://rust/crates/server/src/permissions/settings.rs#L184-L191)

**Section sources**
- [roles.rs:96-105](file://rust/crates/server/src/metadata/api/roles.rs#L96-L105)
- [roles.rs:107-132](file://rust/crates/server/src/metadata/api/roles.rs#L107-L132)
- [settings.rs:184-191](file://rust/crates/server/src/permissions/settings.rs#L184-L191)

## Performance Considerations
- **Batched child loading:** `load_children` fetches all children for a workspace in five independent queries and groups them in memory. This avoids per-role N+1 joins but increases memory usage proportional to the number of roles, permissions, flags, and rules.
- **Workspace scoping:** Most reads filter by `workspaceId`, keeping datasets bounded to a single tenant.
- **Cache invalidation:** Every mutating operation calls permission-cache invalidation, reducing stale-data risk at the cost of extra application-state work and possibly subsequent expensive permission recomputation.
- **Dynamic SQL construction:** `update_workspace_member_settings` builds an `UPDATE` command dynamically based on provided fields. While flexible, this introduces some complexity around binding parameters and should be carefully reviewed for future changes.
- **Pagination:** No pagination or filtering is applied to `getRoles`. For large workspaces, response size could grow significantly since each role payload embeds its object permissions, field permissions, permission flags, row-level rules, and workspace member references.

## Troubleshooting Guide

### Common Validation Errors
| Symptom | Likely Cause | Error Shape |
|---|---|---|
| `"<name>" must be a valid UUID` | Argument is absent, not a string, or not a valid UUID. | User-input validation error. |
| `label is required` | Create mutation receives no label or a blank label. | User-input validation error. |
| `label must not be empty` | Update mutation provides an empty-after-trimming label. | User-input validation error. |
| `input must be an object` | Resolver expected a nested object argument. | User-input validation error. |
| `objectPermissions must contain at least one element` | Upsert object permissions received an empty array. | User-input validation error. |
| `Unknown permission flag "<key>"` | The key was not found among workspace permission-flag definitions. | User-input validation error with `subCode: INVALID_SETTING`. |
| `Role not found` | Lookup by workspace and role id failed. | Not-found GraphQL error with `subCode: ROLE_NOT_FOUND`. |
| `Workspace member not found` | Target member does not exist or is deleted in the workspace. | Not-found GraphQL error. |

### Authorization Errors
| Symptom | Cause | Response Details |
|---|---|---|
| Forbidden error on role mutation | Missing `ROLES` flag in caller’s workspace permissions. | Extensions include `subCode: PERMISSION_DENIED` and `userFriendlyMessage: "User does not have permission."`. |
| Forbidden error editing another member | Caller does not have `WORKSPACE_MEMBERS`. | Same extensions pattern, checked specifically for `WORKSPACE_MEMBERS`. |

### Default-Role Protection
- Updating a non-editable role returns a forbidden error with subcode `DEFAULT_ROLE_CANNOT_BE_UPDATED`.
- Deleting a non-editable role returns a forbidden error with subcode `DEFAULT_ROLE_CANNOT_BE_DELETED`.

**Section sources**
- [roles.rs:73-93](file://rust/crates/server/src/metadata/api/roles.rs#L73-L93)
- [roles.rs:423-436](file://rust/crates/server/src/metadata/api/roles.rs#L423-L436)
- [roles.rs:643-806](file://rust/crates/server/src/metadata/api/roles.rs#L643-L806)
- [roles.rs:1066-1081](file://rust/crates/server/src/metadata/api/roles.rs#L1066-L1081)
- [roles.rs:1488-1511](file://rust/crates/server/src/metadata/api/roles.rs#L1488-L1511)

## Conclusion
The role and permission GraphQL API in `roles.rs` implements a focused administrative surface for managing role definitions, assignment capabilities, object- and field-level permissions, permission flags, and selected workspace member settings. It relies on the shared metadata routing layer, workspace-scoped PostgreSQL queries, and a permission-flag-based write gate that checks the caller’s `permissionFlags` array.

Key takeaways:
- Almost every operation requires the `ROLES` flag except `updateWorkspaceMemberSettings`, which uses ownership or the `WORKSPACE_MEMBERS` flag.
- Responses combine core role data with child payloads loaded through an in-memory grouping strategy over several `core.*` tables.
- Object permissions are returned with `unreadableFields` and `uneditableFields` as empty arrays; runtime computation of those lists is not present in this resolver.
- Mutations invalidate the permission cache to keep downstream access decisions consistent.
- Only the behavior explicitly implemented in this file is documented here; other metadata resolvers are outside the scope of this page.