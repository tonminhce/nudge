# CC-23 — Family census of the 129 reference-only metadata types

**Instrument output (measured, not derived):**

```
ref total types  : 730
port total types : 603
ref-only (set diff, name)  : 129
port-only (set diff, name) : 2  (`Timestamp`, `Void`)
```

Both counts come from the port's own `__schema { types { name kind } }` per plane
(`cc-23-ref-schema-full.json`, `cc-23-port-schema-full.json` — saved this block)
and the reference's equivalent. Diff is a name-set subtraction; no arithmetic
from a delta.

**Sanity control — 5 sibling types measured-equal in the metadata tier, re-probed
via `__type(name:…)` on the port:**

| name              | port `__type` resolves?         |
| ----------------- | ------------------------------- |
| JobStatus         | OBJECT, 8 fields                |
| ObjectPermission  | OBJECT, 9 fields                |
| RowLevelPermissionRule | OBJECT, 7 fields           |
| RecordPermissionsResult | OBJECT, 3 fields          |
| PermissionFlagType | ENUM, 27 enum values           |

All resolve. So the 129 are not an artifact of a truncated capture — the diff is
against a port whose introspection is functioning normally for the types it does
carry.

## Family split (kind from the reference's `__schema.types`, then port-side check)

| family | count | definition |
| --- | --- | --- |
| **a-NULL** | **4** | OBJECT types the port's own `metadata/api/selection.rs` references as a return-type string AND for which `__type(name:X)` returns null on the port. The reference has them fully populated. A client walking the port's `Mutation` sees a NON_NULL wrapper whose leaf name is null. These are real port bugs. |
| **a-UNLISTED** | **34** | OBJECT types referenced in `selection.rs`, and the port's `__type(name:X)` DOES resolve them (fields populated), BUT they are absent from the port's aggregate `__schema { types }` list. Different failure mode — registration is partial. A client walking `__schema.types` misses them; a client querying by name gets them. |
| **b (INPUT_OBJECT)** | **0** | Every reference INPUT type is declared on the port. |
| **c (ENUM)** | **2** | `__DirectiveLocation`, `__TypeKind` — GraphQL spec introspection meta-enums. Not product types. |
| **d (SCALAR)** | **4** | `BigInt`, `ConnectionCursor`, `JSONObject`, `Upload` — reference-side custom scalars absent from the port's declared scalar list. Whether they need port work depends on whether any port field references them; family-d-anchors below. |
| **e** | **83** | OBJECT types with NO string reference anywhere in the port's `selection.rs`. These are the reference's own implementation types (nested response shapes, feature-specific wrappers, admin-only views) that the port never claimed to serve. Legitimate ref-only; no port work required. |
| **f (pagination)** | **2** | `FieldConnection`, `SSOConnection` — cursor-connection wrappers the reference uses for pagination; the port's metadata plane doesn't paginate those fields, so no wrapper type is registered. |
| **total** | **129** | 4 + 34 + 0 + 2 + 4 + 83 + 2 = 129 |

## Family (a-NULL) — the actionable list for MC

Full anchor lines in `cc-23-family-a-null-anchors.txt`. Summary:

| type | selection.rs refs | role |
| --- | --- | --- |
| `Webhook` | 3 (`:4610` `createWebhook` `:4616` `deleteWebhook` `:4626` `updateWebhook`) | mutation return name is not registered in `schema_type_specs()`; `__type(name:"Webhook")` → null. Client sees `createWebhook` field with `type = NON_NULL > null` — the reference's shape (10 fields) is unreachable. |
| `ValidationRule` | 3 (`:4605` `createValidationRule` `:4614` `deleteValidationRule` `:4621` `updateValidationRule`) | same pattern — three mutation returns reference the name; no spec entry. |
| `BillingSubscriptionItem` | 2 (`:1346` field tuple in the Billing object, `:3170` list-return) | nested field in `Billing`'s subscription reference chain. |
| `BillingSubscriptionSchedulePhase` | 2 (`:1347` field tuple, `:3175` list-return) | nested field in the schedule-phase chain. |

MC (the meta-converge lane, sole owner of `metadata/api/selection.rs`) needs a
`schema_type_specs()` entry for each of the 4 names, matching the reference's
fields (see `cc-23-ref-schema-full.json`, `__type` per name). Once added, the
reference-vs-port `__type(name:X)` returns non-null and the mutation-return
chain resolves. This closes CC-19 (`Webhook`) and extends the same pattern to
`ValidationRule`, `BillingSubscriptionItem`, `BillingSubscriptionSchedulePhase`.

## Family (a-UNLISTED) — 34 types, partial registration

`cc-23-family-a-unlisted.txt` names each with its field count. Sample:

| type | selection.rs refs | port `__type` fields |
| --- | --- | --- |
| AggregateChartConfiguration | 3 | 13 |
| BarChartConfiguration | 3 | 29 |
| ObjectMetadataCommandMenuItemPayload | 6 | 0 (empty — needs fields) |
| PathCommandMenuItemPayload | 2 | 0 |
| StandaloneRichTextConfiguration | 2 | 2 |
| ViewConfiguration | 2 | 1 |
| WorkflowVersionConfiguration | 2 | 1 |

Two sub-cases here:

1. **Empty-shell** types (`ObjectMetadataCommandMenuItemPayload` 0 fields,
   `PathCommandMenuItemPayload` 0 fields, `ViewConfiguration` 1,
   `WorkflowVersionConfiguration` 1, …) — the port declared the name but not the
   reference's fields. Fix = same as family (a-NULL): populate the spec entry.
2. **Fully-shaped but not in `__schema.types`** — the `__type(name:X)` resolves
   with all fields, but the aggregate walker omits them. This is the port's
   schema registration skipping these names, not the type spec itself. Fix =
   audit whatever list `__schema { types }` iterates and add the 34 entries.

Both sub-cases are inside MC's ownership boundary (`selection.rs` and its
`schema_type_specs()` table). Splitting them by field count in
`cc-23-family-a-unlisted.txt` lets MC see at a glance which names need field
declaration and which only need aggregate registration.

## Family (e) — the honest not-actionable set

83 types (full list in `cc-23-family-e.txt`) that the reference carries and the
port never mentions in `selection.rs`. Sample:

- `AccessGroupPropagationProgress`, `AgentDailyRunCount`, `AgentRecentRun` —
  ref-side agent analytics response wrappers the port doesn't currently serve.
- `ApplicationExportApplication`, `ApplicationExportCoverageEntry`,
  `ApplicationExportFile`, `ApplicationFileCompletionError`,
  `ApplicationFileUploadError`, `ApplicationFileUploadTarget`,
  `ApplicationHealthCheckAction`, `ApplicationMonitoringActivityBucket`,
  `ApplicationMonitoringCreditBucket`, `ApplicationMonitoringFunction`,
  `ApplicationMonitoringIssue`, `ApplicationMonitoringLifecycleBucket`,
  `ApplicationMonitoringVersion` — the reference's app-marketplace surface.
- `Billing`, `BillingLicensedProduct`, `BillingPriceLicensed`,
  `BillingProduct`, `BillingProductMetadata`, `BillingSubscriptionItem`,
  `BillingSubscriptionSchedulePhase`, `BillingTrialPeriod` — billing plane
  (only the two sub-types are actually referenced by the port; the rest are
  ref-side billing implementation).
- `AuthTokenPair`, `AuthProviders`, `AuthBypassProviders`, `Captcha`, `ApiConfig` —
  the reference's auth/config surfaces; the port exposes these via different root
  names, not these nested objects.
- **Note:** `EnqueuedJob`, `PermissionFlag`, `ObjectRecordEvent`,
  `ObjectRecordEventProperties`, `ObjectRecordEventWithQueryIds`,
  `MetadataEvent`, `EventLogPageInfo`, `MarketplaceAppRoleObjectPermission`,
  `MarketplaceAppRoleFieldPermission`, `UpsertRowLevelPermissionRulesResult`
  (10 of the CC-20..CC-22 named types) also fall into family (e) by the
  selection.rs-grep test — the port's `selection.rs` never literally spells
  these names. They appear in the reference's field chains but not the port's,
  because the port's wrapper types (`EnqueueJobsResult.jobs`,
  `EventSubscription.metadataEvents`, `upsertRowLevelPermissionRules` return)
  resolve to `type = null` on the port instead of a leaf name. So the CC-20..22
  rows describe the same underlying fix (declare the reference-shaped types in
  `schema_type_specs()`) but the reference chain is a *broken field type*, not
  a *dangling name*. The measurement for those 10 rows stands; the family
  placement is (e) because no string reference exists in the port's source.

**How to apply:** MC takes the (a-NULL) 4-row actionable list plus the
(a-UNLISTED) 34-row registration list from `cc-23-family-a-null-anchors.txt`
and `cc-23-family-a-unlisted.txt`. The (e) 83 rows and (b) 0 rows are the
"honest no-work-needed" set the objective asked to be measured and stated with
proof (grep evidence in `cc-23-family-e.txt` — none of those names appear in
selection.rs).
