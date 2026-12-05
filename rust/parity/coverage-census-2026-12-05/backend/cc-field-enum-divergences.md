# Field-shape + enum-label divergence census (2026-12-05)

- port measured at: `2026-12-05T17:55:50Z`
- reference measured at: `2026-12-05T17:55:50Z`
- shared `/metadata` names: **480** (port-only 0, ref-only 0)

## Enum label layer

- shared enum names: **110**
- divergent label lists: **0**

See `cc-enum-divergences.md` for the full narrative. The 28-label gap on the reference side
is entirely GraphQL spec meta (`__DirectiveLocation` 20 + `__TypeKind` 8).

## Field-shape layer — buckets

The two artifacts hold the per-type introspection results (fields + args + input fields).
Both sides report the same field NAMES per shared OBJECT type (0 missing / 0 extra). The
divergence lives entirely in the port's field TYPE resolution:

| bucket | count |
| --- | --- |
| `__X` GraphQL spec meta OBJECTs present in `__schema.types` but per-type `__type(name:"__X")` returns null | **6** |
| Shared OBJECT types where every field's type resolves to null | **160** |
| Shared OBJECT types where some (but not all) fields' types resolve to null | **40** |
| Shared OBJECT types where every field type resolves (matching the reference) | **49** |
| Real field-name missing/extra | 0 / 0 |
| Real arg-name missing/extra | 2 / 11 |
| Real input-field-name missing/extra | 0 / 4 |
| Real type-divergence on a fully-resolved field | 0 |
| Real type-divergence on a fully-resolved input field | 0 |

### What "null type" means on the port

The port's `/metadata` schema resolver emits `{"kind":"NON_NULL","name":null,"ofType":null}`
when it cannot look up a type name in `schema_type_specs()`. My renderer prints `NON_NULL`
or `?` for those; the raw capture is unambiguous: the wrapper is present, the element type is
missing. Reference always resolves to a named type. This is the concrete shape of the CC-19
through CC-22 "port registers a field that references an undeclared type" pattern — one root
cause, tens of surfaces.

### The 6 GraphQL spec meta OBJECTs

Port `__schema.types` aggregate lists `__Directive`, `__EnumValue`, `__Field`, `__InputValue`,
`__Schema`, `__Type` (they appear in the aggregate walk), but per-type `__type(name:"__Directive")`
returns `{"data":{"__type":null}}`. Reference resolves all 6 fully. **This is a real
presence divergence** for the introspection-meta types themselves — CC-28.

### The 160 all-null shared OBJECT types

These 160 OBJECT types are in the aggregate on both sides and the port's per-type probe
returns them with the correct field NAMES but every field's type=null. Top rows by field count:

- `MarketplaceAppDetail` — 29 fields, all unresolved
- `MessageChannel` — 25 fields, all unresolved
- `ApplicationConnectedAccountDTO` — 20 fields, all unresolved
- `AgentRun` — 18 fields, all unresolved
- `ApplicationRegistration` — 17 fields, all unresolved
- `CalendarChannel` — 16 fields, all unresolved
- `ApplicationMonitoring` — 15 fields, all unresolved
- `AgentMessage` — 14 fields, all unresolved
- `AppConnection` — 14 fields, all unresolved
- `TimelineActivityType` — 14 fields, all unresolved
- `UsageQuotaWithConsumption` — 14 fields, all unresolved
- `AgentChatThread` — 13 fields, all unresolved
- `McpServer` — 13 fields, all unresolved
- `UsageLimit` — 13 fields, all unresolved
- `ApplicationRegistrationVariable` — 12 fields, all unresolved
- `Skill` — 12 fields, all unresolved
- `AgentChatChannelSummary` — 11 fields, all unresolved
- `ApplicationAuthorization` — 11 fields, all unresolved
- `BillingResourceCreditUsage` — 11 fields, all unresolved
- `AgentChatOpenThreadsSummary` — 10 fields, all unresolved

Full list in `cc-field-enum-divergences.json → buckets.all_null_field_types`. **CC-27 covers
these as one root cause (the port's field-type resolver drops unregistered names on the floor
rather than surfacing them via the schema); the specific unregistered names inside each type
are the follow-up.**

### The 40 partial-null shared OBJECT types

These resolve MOST of their fields; the nulls are the fields whose return types are not in
`schema_type_specs()`. Two concrete cases:

- **`Mutation`** — 43 fields, all with type=null. This is the CC-23 family (a) list: the
  mutation roots are declared, but the return-type OBJECT names they reference are not
  registered. Names and reference type chains:

| field | reference return type | selection.rs anchor lines |
| --- | --- | --- |
| `createCommandMenuItem` | `CommandMenuItem!` | 106, 201, 2844 |
| `createManyNavigationMenuItems` | `[NavigationMenuItem!]!` | 379, 2998, 3480 |
| `createManyViewFieldGroups` | `[ViewFieldGroup!]!` | 771, 805, 3126 |
| `createManyViewGroups` | `[ViewGroup!]!` | 775, 857, 1301 |
| `createNavigationMenuItem` | `NavigationMenuItem!` | 379, 2998, 3480 |
| `createOneRole` | `Role!` | 108, 515, 908 |
| `createValidationRule` | `ValidationRule!` | 4605, 4614, 4621 |
| `createViewFieldGroup` | `ViewFieldGroup!` | 771, 805, 3126 |
| `createViewFilterGroup` | `ViewFilterGroup!` | 773, 842, 1299 |
| `createViewGroup` | `ViewGroup!` | 775, 857, 1301 |
| `createWebhook` | `Webhook!` | 4610, 4616, 4626 |
| `deleteCommandMenuItem` | `CommandMenuItem!` | 106, 201, 2844 |
| `deleteManyNavigationMenuItems` | `[NavigationMenuItem!]!` | 379, 2998, 3480 |
| `deleteNavigationMenuItem` | `NavigationMenuItem!` | 379, 2998, 3480 |
| `deleteOneRole` | `String!` | 20, 3183, 3184 |
| `deleteValidationRule` | `ValidationRule!` | 4605, 4614, 4621 |
| `deleteView` | `Boolean!` | 14, 3189, 3190 |
| `deleteViewFieldGroup` | `ViewFieldGroup!` | 771, 805, 3126 |
| `deleteViewFilter` | `ViewFilter!` | 774, 823, 1300 |
| `deleteViewFilterGroup` | `Boolean!` | 14, 3189, 3190 |
| `deleteViewGroup` | `ViewGroup!` | 775, 857, 1301 |
| `deleteViewSort` | `Boolean!` | 14, 3189, 3190 |
| `deleteWebhook` | `Webhook!` | 4610, 4616, 4626 |
| `destroyView` | `Boolean!` | 14, 3189, 3190 |
| `destroyViewField` | `ViewField!` | 772, 780, 820 |
| `destroyViewFieldGroup` | `ViewFieldGroup!` | 771, 805, 3126 |
| `destroyViewFilter` | `ViewFilter!` | 774, 823, 1300 |
| `destroyViewFilterGroup` | `Boolean!` | 14, 3189, 3190 |
| `destroyViewGroup` | `ViewGroup!` | 775, 857, 1301 |
| `destroyViewSort` | `Boolean!` | 14, 3189, 3190 |
| `resetCommandMenuItem` | `CommandMenuItem!` | 106, 201, 2844 |
| `trackAnalytics` | `Analytics!` | 62, 3201, 4335 |
| `updateCommandMenuItem` | `CommandMenuItem!` | 106, 201, 2844 |
| `updateManyNavigationMenuItems` | `[NavigationMenuItem!]!` | 379, 2998, 3480 |
| `updateManyObjects` | `[Object!]!` | 112, 409, 457 |
| `updateManyViewGroups` | `[ViewGroup!]!` | 775, 857, 1301 |
| `updateNavigationMenuItem` | `NavigationMenuItem!` | 379, 2998, 3480 |
| `updateOneRole` | `Role!` | 108, 515, 908 |
| `updateValidationRule` | `ValidationRule!` | 4605, 4614, 4621 |
| `updateViewFieldGroup` | `ViewFieldGroup!` | 771, 805, 3126 |
| `updateViewFilterGroup` | `ViewFilterGroup!` | 773, 842, 1299 |
| `updateViewGroup` | `ViewGroup!` | 775, 857, 1301 |
| `updateWebhook` | `Webhook!` | 4610, 4616, 4626 |
| `updateWorkspaceMemberRole` | `WorkspaceMember!` | 561, 889, 1118 |
| `updateWorkspaceMemberSettings` | `Boolean!` | 14, 3189, 3190 |
| `upsertFieldPermissions` | `[FieldPermission!]!` | 548, 551, 993 |
| `upsertObjectPermissions` | `[ObjectPermission!]!` | 549, 967, 3019 |
| `upsertPermissionFlags` | `[RolePermissionFlag!]!` | 550, 960, 3071 |
| `upsertRowLevelPermissionRules` | `UpsertRowLevelPermissionRulesResult!` | - |

- **`Agent`** — 1/20 fields null: `isCustom`
- **`Application`** — 1/35 fields null: `defaultRoleId`
- **`ApplicationRegistrationSummary`** — 1/4 fields null: `sourceType`
- **`ApplicationVariable`** — 1/11 fields null: `scope`
- **`BarChartData`** — 2/12 fields null: `groupMode, layout`
- **`CollectionHash`** — 1/2 fields null: `collectionName`
- **`CommandMenuItem`** — 2/25 fields null: `availabilityType, engineComponentKey`
- **`ConnectedAccountPublicDTO`** — 2/19 fields null: `scope, visibility`
- **`Field`** — 2/29 fields null: `isUIReadOnly, type`
- **`FieldEdge`** — 1/2 fields null: `cursor`
- **`FrontComponent`** — 1/20 fields null: `applicationTokenPair`
- **`FrontComponentWidgetAvailability`** — 1/2 fields null: `pageLayoutType`
- **`Index`** — 2/11 fields null: `indexType, isCustom`
- **`IndexEdge`** — 1/2 fields null: `cursor`
- **`LogicFunction`** — 1/18 fields null: `executionMode`
- **`MinimalView`** — 2/4 fields null: `key, type`
- **`NavigationMenuItem`** — 2/24 fields null: `folderId, type`
- **`Object`** — 3/32 fields null: `duplicateCriteria, isUIReadOnly, openRecordIn`
- **`ObjectEdge`** — 1/2 fields null: `cursor`
- **`ObjectPermission`** — 1/10 fields null: `restrictedFields`
- **`ObjectRecordsPermissions`** — 1/11 fields null: `restrictedFields`
- **`PageInfo`** — 2/4 fields null: `endCursor, startCursor`
- **`PageLayout`** — 1/13 fields null: `type`
- **`PageLayoutTab`** — 2/15 fields null: `isOverridden, layoutMode`
- **`PageLayoutWidget`** — 3/20 fields null: `gridPosition, isOverridden, type`
- **`PublicConnectionParametersOutput`** — 1/4 fields null: `connectionSecurity`
- **`Query`** — 11/163 fields null: `accessGroupPropagationProgress, commandMenuItem, fields, getPermissionFlags, getRole, getRoles` …
- **`Relation`** — 1/5 fields null: `type`
- **`RowLevelPermissionPredicate`** — 1/14 fields null: `operand`
- **`RowLevelPermissionPredicateGroup`** — 1/11 fields null: `logicalOperator`
- **`SettingsMenuItem`** — 1/11 fields null: `scope`
- **`User`** — 3/26 fields null: `onboardingStatus, previousOnboardingStatus, userVars`
- **`UserWorkspace`** — 1/13 fields null: `permissionFlags`
- **`View`** — 7/37 fields null: `calendarLayout, isCustom, kanbanAggregateOperation, key, openRecordIn, type` …
- **`ViewFieldGroup`** — 1/12 fields null: `isOverridden`
- **`ViewFilter`** — 1/13 fields null: `operand`
- **`ViewFilterGroup`** — 1/9 fields null: `logicalOperator`
- **`ViewSort`** — 1/10 fields null: `direction`
- **`WorkspaceMember`** — 4/16 fields null: `dateFormat, numberFormat, openRecordIn, timeFormat`

Full list in `cc-field-enum-divergences.json → buckets.partial_null_field_types`.

### Real name-level divergences (after the null-type bucket is factored out)

- **Field names**: 0 ref-only / 0 port-only across shared OBJECT types.
- **Arg names**: 2 ref-only / 11 port-only.

Reference-only args the port omits:
- `Object.indexMetadatas(filter: IndexFilter!)`
- `Object.indexMetadatas(paging: CursorPaging!)`

Port-only args the reference does not declare:
- `Application.objects(filter: ObjectFilter!)`
- `Application.objects(paging: CursorPaging!)`
- `ApplicationContent.fields(filter: FieldFilter!)`
- `ApplicationContent.fields(paging: CursorPaging!)`
- `ApplicationContent.objects(filter: ObjectFilter!)`
- `ApplicationContent.objects(paging: CursorPaging!)`
- `CommandMenuItem.frontComponent(id: UUID!)`
- `Field.object(id: UUID!)`
- `GenerateResult.object(id: UUID!)`
- `MarketplaceAppDetail.objects(filter: ObjectFilter!)`
- `MarketplaceAppDetail.objects(paging: CursorPaging!)`

- **Input-field names**: 0 ref-only / 4 port-only.

Port-only input fields:
- `CreateViewInput.isPrivate` = `Boolean`
- `CreateViewInput.isSystemSideEffect` = `Boolean`
- `CreateViewInput.universalIdentifier` = `UUID`
- `UpdateViewInput.isPrivate` = `Boolean`

No real type divergence survives once you separate the port's null-type-resolution bug from
actual shape differences. **0 genuine type mismatches on shared fully-resolved field names.**

## Instrument recipe

- `curl -sS --max-time 15` subprocess per type (urllib hangs on CLOSE_WAIT under reference
  load).
- Single-root `__type(name:$n)` (the port's `/metadata` parser rejects multi-root documents).
- `ofType` walked 4 levels deep to capture `[[X!]!]!`-style chains.
- Timestamp captured separately for each half — reference token has a ~30 min TTL, so the
  reference and port halves are recorded in DIFFERENT files with their own timestamps.
- Reference token: `/tmp/ref-token-creds.json`; port token: `/tmp/cc-port-token.json`. Neither
  token value is stored in the artifacts, only the lengths.

## Files

- `cc-field-shapes-ref.json` — 480 shared types, per-side field/arg/input shapes.
- `cc-field-shapes-port.json` — port equivalent.
- `cc-ref-measured-at.json` / `cc-port-measured-at.json` — separate timestamps per half.
- `cc-field-enum-divergences.json` — this pass's machine diff.

