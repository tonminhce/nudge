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

## Re-measured after the fold: the list is closed, 0 rows remain

Recomputed on this lane's `7531be26` (merge `f724585c` of `origin/main` `94c3dd17`), i.e. after the fold the
NOTE above asked for. Same two inputs, so the figures are comparable line for line:

`MAIN_TABLE_ENTRIES=469` (was 364)  `MISSING_ON_MAIN=0` (was 44)  `PENALISED_ROOTS_IN_ARTIFACT=52`, all 52
now agree with the reference's named return type. Zero duplicate root keys in the table.

The edges landed as `1c8b3639` (name the return type for the 44 roots), `0d375482` (drop the duplicate the
insert re-added), `53b6f818` (declare the three types the new edges named) and `3d22ec26` (fold the carrier
chains). Nothing here adds a row; the table above is kept as the record of what was asked.

Live leg, because a source grep is not this tier's contract: `census/probe-root-edges-live.py` boots two
`__type(name:)` selections (one per root) against the lane server on `:3079` and scores all 52 artifact rows
against what the server actually serves, wrappers included. Measured:

`CCS_RTE_TALLY rows=52 source_edges=52 live_closed=52 live_leg=judged`

with the per-row evidence in `census/root-edges-live-recheck-2026-12-06.json`. The instrument is non-vacuous
by control, not by assertion: `type_text` on a `NON_NULL>LIST>NON_NULL>ViewGroup` selection returns
`[ViewGroup!]!` (an earlier iterative version returned `[!!` and scored all 52 rows open), and a wrong or
absent name is rejected - `webhook` is in the table as `Webhook` only, so `webhook->NotAType` and a
`webhookZzz` field both read as misses.

Two traps worth recording, both hit while re-measuring this list:

1. `ROOT_TYPE_TEXTS` entries wrapped by rustfmt carry a trailing comma after the second string
   (`(\n "a",\n "b",\n)`), so the pattern `\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)` silently skips every
   multi-line row. It read the block as 406 entries and reported `upsertRowLevelPermissionRules` and
   `accessGroupPropagationProgress` as still missing - both are present, at lines 4927 and 5514.
2. The table's first element is the FIELD name and the artifact's `root`/`kind` columns mean field/root
   type; swapping them keyed the lookup on `Mutation` and produced `source_edges=0` for a closed tier.

