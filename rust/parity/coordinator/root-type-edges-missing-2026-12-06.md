# Coordinator verification: roots with no `ROOT_TYPE_TEXTS` edge on main

Independently recomputed on `main` at `6f0cafd3` from `rust/crates/server/src/metadata/api/selection.rs`
(table declared at the `const ROOT_TYPE_TEXTS` line) against the reference introspection artifact
`rust/parity/dto-field-parity/root-return-type-two-sided-2026-12-06.json` (`refNamed=52`, `portLiveNamed=0`).

`MAIN_TABLE_ENTRIES=364`  `MISSING_ON_MAIN=44`  `PENALISED_ROOTS_IN_ARTIFACT=52`

One row per root: the port must register `(root, reference return type)`. Names come from the
reference's own `__type`/field-return-type chain, never inferred from the mutation name.

| root | reference return type | note |
| --- | --- | --- |
| `createCommandMenuItem` | `CommandMenuItem` |  |
| `createManyNavigationMenuItems` | `NavigationMenuItem` |  |
| `createManyViewFieldGroups` | `ViewFieldGroup` |  |
| `createManyViewGroups` | `ViewGroup` |  |
| `createNavigationMenuItem` | `NavigationMenuItem` |  |
| `createOneRole` | `Role` |  |
| `createViewFieldGroup` | `ViewFieldGroup` |  |
| `createViewFilterGroup` | `ViewFilterGroup` |  |
| `createViewGroup` | `ViewGroup` |  |
| `deleteCommandMenuItem` | `CommandMenuItem` |  |
| `deleteManyNavigationMenuItems` | `NavigationMenuItem` |  |
| `deleteNavigationMenuItem` | `NavigationMenuItem` |  |
| `deleteViewFieldGroup` | `ViewFieldGroup` |  |
| `deleteViewFilter` | `ViewFilter` |  |
| `deleteViewGroup` | `ViewGroup` |  |
| `destroyViewField` | `ViewField` |  |
| `destroyViewFieldGroup` | `ViewFieldGroup` |  |
| `destroyViewFilter` | `ViewFilter` |  |
| `destroyViewGroup` | `ViewGroup` |  |
| `resetCommandMenuItem` | `CommandMenuItem` |  |
| `trackAnalytics` | `Analytics` |  |
| `updateCommandMenuItem` | `CommandMenuItem` |  |
| `updateManyNavigationMenuItems` | `NavigationMenuItem` |  |
| `updateManyObjects` | `Object` |  |
| `updateManyViewGroups` | `ViewGroup` |  |
| `updateNavigationMenuItem` | `NavigationMenuItem` |  |
| `updateOneRole` | `Role` |  |
| `updateViewFieldGroup` | `ViewFieldGroup` |  |
| `updateViewFilterGroup` | `ViewFilterGroup` |  |
| `updateViewGroup` | `ViewGroup` |  |
| `updateWorkspaceMemberRole` | `WorkspaceMember` |  |
| `upsertFieldPermissions` | `FieldPermission` | also in the CC-19/CC-22 cluster on `origin/feature/meta-converge-2-wip` |
| `upsertObjectPermissions` | `ObjectPermission` | also in the CC-19/CC-22 cluster on `origin/feature/meta-converge-2-wip` |
| `upsertPermissionFlags` | `RolePermissionFlag` | also in the CC-19/CC-22 cluster on `origin/feature/meta-converge-2-wip` |
| `upsertRowLevelPermissionRules` | `UpsertRowLevelPermissionRulesResult` | also in the CC-19/CC-22 cluster on `origin/feature/meta-converge-2-wip` |
| `accessGroupPropagationProgress` | `AccessGroupPropagationProgress` |  |
| `commandMenuItem` | `CommandMenuItem` |  |
| `fields` | `FieldConnection` |  |
| `getRole` | `Role` |  |
| `getRoles` | `Role` |  |
| `navigationMenuItem` | `NavigationMenuItem` |  |
| `validationRules` | `ValidationRule` |  |
| `validationRulesReadingField` | `ValidationRule` |  |
| `webhook` | `Webhook` | also in the CC-19/CC-22 cluster on `origin/feature/meta-converge-2-wip` |

NOTE: BM8 folds `origin/feature/meta-converge-2-wip`, which registers the Webhook / event /
permission object types. Re-derive this list AFTER that fold lands; some rows above may
already be satisfied by the folded table and must not be added twice.
