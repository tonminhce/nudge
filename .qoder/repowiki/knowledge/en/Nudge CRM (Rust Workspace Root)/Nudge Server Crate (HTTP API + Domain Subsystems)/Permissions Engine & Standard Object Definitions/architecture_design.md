Two sibling Rust submodules serve distinct but related roles:

- `permissions/` implements the runtime permission engine.
  - `model.rs` + `kernel.rs`: core data types (`WorkspacePermissionSet`, `RoleDefinition`, `RowLevelRecordsPermissions`, `ObjectRecordsOperationType`) and `compute_role_records_permissions`, which translates a user's role/RLS rules into effective per-object read/write masks by walking `object_metadata_id -> predicates -> predicate_groups`. 
  - `context.rs`: carries current actor/workspace context across checks.
  - `access_group.rs`: access group strategies (e.g. `CompanyAccessStrategy`) that materialize RLS conditions.
  - `restrict.rs`: downstream action pruning such as disabling write fields.
  - `settings.rs` / `validate.rs`: flags lookup and assertion helpers (`assert_operation_allowed`, `validate_operation_is_permitted_or_throw`).
  - `loader.rs`: loads persisted permission graph into memory.
  - `mod.rs` exposes the module surface plus an LRU-protected `PermissionCache` keyed by `(workspace_id, version)` with bounded capacity 256 and atomic invalidation via a per-workspace counter, so cache entries can be evicted incrementally.

- `standard_objects/` is metadata only — no runtime behavior beyond DDL.
  - `definitions.rs`: static `StandardFieldDefinition` / `StandardObjectDefinition` const arrays declaring every built-in object (agentChatThread, workflowRun, etc.) and their schema columns.
  - `permissions.rs`: SQL DDL strings for the `accessGroup` and `recordShare` tables used to persist permission data, plus helper selectors (`is_permission_storage_object`, `permission_storage_universal_identifiers`).

Dependency direction: `standard_objects/*` has no dependency on `permissions/`; `permissions/kernel.rs` depends on `metadata::flat` for object shape and on the other files within `permissions/`. The engine reads from `metadata` + cached permission sets; it does not talk directly to PostgreSQL at evaluation time.