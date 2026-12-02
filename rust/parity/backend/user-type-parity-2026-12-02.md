# User type parity — reference vs port (2026-12-02)

Measured with `tools/user-shape-probe.py` and `tools/user-field-probe.py` against the live
reference (`http://127.0.0.1:3001`, read-only) and the rebuilt port (`http://127.0.0.1:3000`).
Artifacts: `user-preference-shape-2026-12-02-main.json`, `user-field-probe-2026-12-02.json`,
`reference-type-fields-2026-12-02.json`.

## What the reference exposes

`__type(name: "User")` returns **26** fields. The port's registry now carries the same 26
(`crates/server/src/metadata/api/selection.rs`, `TYPE_REGISTRY`).

The reference **rejects** these names on `User`; the port answered `ok` before this change:

`avatarUrl`, `calendarStartDay`, `colorScheme`, `dateFormat`, `displayName`, `name`,
`numberFormat`, `openRecordIn`, `timeFormat`, `timeZone`, `uiScale`, `userEmail`, `userId`,
`userWorkspaceId`.

The reference answers them with the reference wording, e.g. `Cannot query field "timeZone" on
type "User".` and `Cannot query field "uiScale" on type "User". Did you mean "locale"?`.

## The leaf rule

The reference rejects an object field without a selection, with the field's own GraphQL type
text (list wrappers included):

```
Field "workspaceMember" of type "WorkspaceMember" must have a selection of subfields. Did you mean "workspaceMember { ... }"?
Field "userWorkspaces" of type "[UserWorkspace!]!" must have a selection of subfields. Did you mean "userWorkspaces { ... }"?
Field "availableWorkspaces" of type "AvailableWorkspaces!" must have a selection of subfields. Did you mean "availableWorkspaces { ... }"?
```

The port answered `ok` for every one of them. `OBJECT_FIELD_TYPES`
(`crates/server/src/metadata/api/selection.rs`) now carries the 114 object-typed fields of the
port's 77 tabled types, with the type text copied from the live reference introspection
(`tools/reference-type-fields.py` regenerates the table from
`reference-type-fields-2026-12-02.json`).

## The did-you-mean threshold

The port's suggestion threshold was `len / 2 + 1`; graphql-js uses `floor(len * 0.4) + 1` and
sorts equal-distance options lexicographically. With the reference threshold the port's
`uiScale` answer becomes `Did you mean "locale"?` (the port used to add `"disabled"`), and
`userEmail` becomes `Did you mean "email" or "userVars"?` in the reference's order.

## Resolved values

| Field | Reference | Port |
| --- | --- | --- |
| `userVars` | `{}` (allow-list of five onboarding keys) | same allow-list, same merge order |
| `previousOnboardingStatus` | `"PROFILE_CREATION"` (last entry of `ONBOARDING_REVERSIBLE_STEP_HISTORY`) | same key, same rule |
| `isWorkspaceCreator` | `false` | the member whose `core."userWorkspace"."createdAt"` equals the workspace's `createdAt` |
| `supportUserHash` | `null` (the reference's support driver is not `FRONT`) | `null` |

The reference's own data proves the creator rule: the probe user's `userWorkspace` was created
at `2026-11-30 13:58:34`, the workspace at `2026-11-28 16:44:11`, and the first member's
`userWorkspace` shares the workspace's timestamp exactly.

## Result

`tools/user-field-probe.py` probes all 40 names (26 exposed + 14 rejected) on both sides:
**40 / 40 identical** in status and message. The preference document
(`currentUser { … workspaceMember { … } }`) answers `ok` with **no null leaf** on both sides.

## Still open

`calendarStartDay` is stored as `7` on both sides (the reference's own row and the port's). The
port renders a stored `7` as "unset" and falls back to the system default, which the pinned
contract `calendar_start_day_follows_the_reference_int_contract`
(`crates/front-app/src/settings.rs`) asserts; a live capture of the reference's Settings > Calendar
row would settle whether the reference renders the stored `7` as Sunday or as the system default.


`reference-type-fields-2026-12-02.json` carries the reference's 738 field definitions for the
port's 77 tabled types and the field-list divergence: **30 port-only fields**, of which the 13
`User` names are closed here. The remaining 17 are port extras the reference does not expose:
`Agent.isCustom`, `Application.defaultRoleId`, `ConnectedAccountPublicDTO.visibility`,
`FrontComponent.applicationTokenPair`, `NavigationMenuItem.folderId`, `Object.isUIReadOnly`,
`Field.isUIReadOnly`, `Index.isCustom`, `PageLayoutTab.isOverridden`,
`PageLayoutWidget.gridPosition`, `PageLayoutWidget.isOverridden`, `View.isCustom`,
`View.openRecordIn`, `ViewField.isOverridden`, `ViewFieldGroup.isOverridden`,
`ObjectPermission.restrictedFields`, `ObjectRecordsPermissions.restrictedFields`.
`PageLayoutWidget.gridPosition` is read by `crates/front-app/src/dashboard.rs`, so that pair
belongs to the dashboard lane.
