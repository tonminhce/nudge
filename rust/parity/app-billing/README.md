# Task #204 — `/app/billing` findings

Branch `feature/app-billing`, cut from `main` at `f0eed9a9`. Nothing rebased, nothing merged, no
push. Port files: `rust/crates/server/src/app_billing/{mod,credits,charge,throttle,test_support}.rs`
(3,544 lines including tests: `credits.rs` 1,355, `charge.rs` 1,102, `mod.rs` 545, `throttle.rs` 311,
`test_support.rs` 231). Mount and registration: see HANDOFF.md.

## Reference source read for the contract

Twenty 2.61.0, `packages/twenty-server/src` (local checkout at
`/Users/tonminh-mac/Documents/GitHub/twenty-2610`):

- `engine/core-modules/billing/app-billing/app-billing.controller.ts:49` —
  `@Controller(\`${ApiPath.App}/billing\`)`, and `apiPath.ts:5` gives `App = 'app'`. The family is
  exactly two routes: `@Get('credits')` (:71) and `@Post('charge')` (:112) with
  `@HttpCode(HttpStatus.NO_CONTENT)` (:111) and
  `@UsePipes(new ValidationPipe({ whitelist: true, forbidNonWhitelisted: true }))` (:113).
  No other billing route exists upstream, so the port declares no extra path.
- Same file `:38-39` — `APP_BILLING_CHARGE_THROTTLE_LIMIT = 1000`,
  `APP_BILLING_CHARGE_THROTTLE_TTL_MS = 60_000`; `:79-81` and `:130-132` build the bucket keys
  `` `${workspaceId}-${applicationId}-app-billing-credits` `` / `-charge` with cost 1.
- `app-billing.service.ts:54-95` (attribution, log line, quota charge), `:98-150`
  (operation resolution from `application.billing.operations`, own-key check, 400 wordings),
  `:152-168` (`findWorkspaceScopedUserWorkspaceId`).
- `billing/services/billing-usage.service.ts:56-83` (suspension → `workspace-suspended`,
  absent subscription → `no-subscription`), `:275-284` (exhaustion predicate).
- `billing/app-billing/dtos/charge.dto.ts:23-50` (declaration order, which fixes the order the
  ValidationPipe reports).
- `engine/guards/jwt-auth.guard.ts:23` — `canActivate` returns `false` at `:44` and `:56`, which is
  why a missing or unreadable bearer answers `403 Forbidden resource` rather than `401` on both
  sides.
- `engine/guards/constants/auth-principal-refused-message.constant.ts:2` — the 96-byte refusal
  wording.
- `engine/core-modules/throttler/throttler.service.ts:67-92`,
  `engine/core-modules/throttler/throttler.exception.ts:25`,
  `packages/twenty-shared/src/utils/errors/CustomError.ts:2-8`,
  `filters/unhandled-exception.filter.ts:43-44,49` — why a throttle denial on a REST route is
  HTTP 500 whose body is the JSON-encoded message string, not a 429 envelope.

## Smallest faithful port chosen for `findUsageRefusal`

Upstream `usageQuotaAdmissionService.findUsageRefusal` walks three stages: activation status →
billing subscription presence → the anchored-period counters for the limits whose scope matches
the spenders. The port reproduces all three stages and the counter-key format
(`credits.rs:97`, `credits.rs:126`, `credits.rs:181`, `credits.rs:246`, `credits.rs:294`) against
its own `core.usageLimit` rows and its own redis, reusing the existing
`crate::throttler` Lua for the bucket (`throttle.rs:49`). Two deliberate non-choices:

1. The subscription stage takes its input as an argument
   (`credits.rs:126` `has_billing_subscription: Option<bool>`, `None` from the route at
   `credits.rs:89`) instead of inventing a store. See gap G5.
2. The port reads `core.application` with SQL rather than recomputing the workspace flat maps.
   See gap G7.

## Route declaration diff

| Upstream declaration (`app-billing.controller.ts`) | Port equivalent | Behaviour that follows |
|---|---|---|
| `:49` `@Controller(\`${ApiPath.App}/billing\`)`, `apiPath.ts:5` `App = 'app'` | `mod.rs:36` `routes()` mounts `/app/billing/credits` and `/app/billing/charge` | the family is two paths; `/app/billing` itself is undeclared on both sides and answers the route miss |
| `:71` `@Get('credits')` | `credits.rs:61` `any` + the method test at `credits.rs:65` | a wrong method is a route miss (`404 Cannot {METHOD} {path}`), not `405`, because Express never reaches the handler |
| `:112` `@Post('charge')`, `:111` `@HttpCode(HttpStatus.NO_CONTENT)` | `charge.rs:75` `any` + method test at `charge.rs:79`, `charge.rs:389` | success answers `204` with nobody |
| `:113` `@UsePipes(new ValidationPipe({whitelist,forbidNonWhitelisted}))` | `charge.rs:169` `validation_denial`, reached from `charge.rs:146` | DTO errors precede the handler's billing check, so a bad body is a `400` even when the flag is off |
| `:50-61` `@UseGuards(JwtAuthGuard, AccessPolicyGuard({authPrincipals: {userSession: false, apiKey: false, oauthClient: false, application: true}}))` | `mod.rs:114` `guard` then `mod.rs:169` `admit` | credentialless `403 Forbidden resource`, non-application principal `403` with the principal-refused wording |
| `:79-81`, `:130-132` `@Throttle({...})` per route with the billing key | `throttle.rs:21` `throttle_key`, `throttle.rs:25` `bucket_configs`, `throttle.rs:49` | one bucket per route per application, `1000` tokens per `60000` ms, cost `1` |
| no `@Header` decorators | `mod.rs` writers reuse `json_response` | `content-type: application/json; charset=utf-8`, `x-powered-by: Express`, weak ETag — all matched on the captured legs |

## Gaps — what upstream does that this port does not

| ID | Gap | Upstream | Port |
|----|-----|----------|------|
| G1 | Closed as a deliberate non-port, with the sink named. Upstream's `charge()` debits the counters and then hands the consumption to `usageRecorderService.record`, whose store is the ClickHouse `usageEvent` table behind `eventLogEmitterService.isEnabled()`; the port has no ClickHouse driver and no `eventLog` relation in any baseline, so a charge moves redis counters and leaves no SQL audit trail. A port that wanted the rows needs `usageEvent(timestamp, workspaceId, userWorkspaceId, resourceType, operationType, quantity, unit, creditsUsedMicro, resourceId, resourceContext, metadata, periodStart, apiKeyId, applicationId, agentId, workflowId, logicFunctionId, userCreditsUsedMicro)`. Pinned by `a_charge_moves_only_the_redis_counters_the_quota_service_owns` — port-only measurement. | `usage-limit/services/usage-limit-quota.service.ts:112-135`, `usage/services/usage-recorder.service.ts:69-82` | `credits.rs:386` (`debit_counters` is the only write) |
| G2 | Closed as a premise correction: the port already matches upstream on this route. The credits controller calls `findUsageRefusal` with `spenders: { applicationId: request.application.id }` and nothing else, so a user-workspace-scoped limit is invisible to the GET on both sides; `usage_spenders(principal, None)` is the same vector. The attribution the charge route adds sits behind `buildSpendersFromUsageSpenders`, which puts `userWorkspaceId` first and the workspace entry last. Pinned by `the_credits_leg_offers_only_the_application_and_workspace_spenders`, `an_attributed_user_workspace_leads_the_spender_vector`, `a_user_workspace_scoped_limit_never_refuses_the_credits_leg` — port-only, the reference leg needs an `APPLICATION_ACCESS` token. | `billing/app-billing/app-billing.controller.ts:86-93`, `usage-limit/utils/build-spenders-from-usage-spenders.util.ts:19-32` | `credits.rs:113`, `credits.rs:148` |
| G3 | `allowancePeriod` has no counterpart. The port's `core.usageLimit` has 15 columns and none is an allowance period (verified through `information_schema`), so periods are anchored only from `periodUnit`/`periodCount`; `isInstanceOverride` and `burstValue` exist but are not read by the port's SELECT. | `billing-usage.service.ts:275-284` | `credits.rs:205` (`anchored_period`), `credits.rs:294` (SELECT list) |
| G4 | Ported. Upstream spreads `usageLimits.byResourceType[resourceType]` ahead of `byResourceType[ALL]`, and each limit builds its counter under the row's own `resourceType`. The SELECT now takes `resourceType IN ($app, $all)` ordered so the request bucket precedes the ALL bucket, and `counters_for` keys with `limit.resource_type` instead of a hard-coded `APP`. Pinned by `a_workspace_all_limit_joins_the_app_scope_and_keys_under_its_own_bucket`, `a_workspace_all_scoped_limit_refuses_the_app_credits_leg`, `a_limit_of_another_resource_type_never_loads`, `the_app_bucket_is_read_before_the_all_bucket` — port-only: the reference workspace holds 0 `usageLimit` rows (`ref-db-probe.md`), so the ALL bucket cannot be read back there. Within-bucket row order stays the port's `createdAt, id` because `usageLimitRepository.find` declares no `ORDER BY`. | `usage-limit/utils/find-limits-for-resource.util.ts:8-13`, `usage-limit/utils/build-limit-quota-counter.util.ts:15-24` | `credits.rs:294` (SELECT), `credits.rs:258` (key scope) |
| G5 | Closed as a deliberate non-port with the ceiling pinned. Upstream asks `getSubscriptionInactiveReason` → `getCachedCurrentBillingSubscription` and returns `NO_SUBSCRIPTION` for the `NO_BILLING_SUBSCRIPTION` sentinel; the port stores no subscription at all — `rust/baseline/core-2.61.0.sql` has no `%billing%` relation and the live reference `core` schema has none either (`ref-db-probe.md`), and `metadata/builders.rs:63-66` reserves the `billingSubscription*` names. So the route's `None` at `credits.rs:89` is the only input the stage ever gets. The upstream answer this makes unreachable over the wire is `200 {"hasAvailableCredits":false,"reason":"no-subscription"}`; the port can only answer `{"hasAvailableCredits":true}`, `{"hasAvailableCredits":false,"reason":"workspace-suspended"}` and `{"hasAvailableCredits":false,"reason":"no-credits"}` on this route. Pinned by `no_activation_status_reaches_the_subscription_verdict_without_a_producer` (every `core.workspace_activationStatus_enum` label, port-only) and `a_suspended_workspace_refuses_before_any_quota_lookup`. | `billing/services/billing-usage.service.ts:56-83`, `usage-limit/services/usage-quota-admission.service.ts:43-67` | `credits.rs:126`, `credits.rs:89` |
| G6 | Charge never refuses on quota. Upstream admits the charge and lets the counter go over, and the 204 is unconditional; the port matches that, but the exhaustion signal only ever reaches a caller through `GET /app/billing/credits`. | `app-billing.controller.ts:111-150` | `charge.rs:75` with `charge_admission` at `charge.rs:146` |
| G7 | Manifest read path differs. Upstream recomputes `flatApplicationMaps` through the workspace cache and uses `findActiveFlatApplicationById`, so an application that is inactive in the cache is not billable; the port reads the row directly and approximates "active" with `deletedAt IS NULL`. | `app-billing.service.ts:115-123` | `charge.rs:344-363` |
| G8 | Closed as not-a-divergence: the port's extra filter is what the reference's own ORM emits. `UserWorkspaceEntity.deletedAt` is `@DeleteDateColumn({ type: 'timestamptz' })`, and typeorm 0.3.31 appends `"<deleteDateColumn>" IS NULL` to every select of an entity with a delete-date column unless `withDeleted` is set (`query-builder/QueryBuilder.js:560-575`, read from inside the reference container), which `findWorkspaceScopedUserWorkspaceId` does not set. So upstream's `findOne({ where: { id, workspaceId } })` already excludes the row. Pinned by `a_soft_deleted_user_workspace_is_never_attributed`, which first proves the row is still stored with `deletedAt` set, then that attribution drops it — port-only measurement, the reference holds 0 soft-deleted members (`ref-db-probe.md`). | `billing/app-billing/app-billing.service.ts:154-171`, `typeorm/query-builder/QueryBuilder.js:560-575` | `charge.rs:377` |
| G9 | Ported. `billing_enabled` resolves `IS_BILLING_ENABLED` through the global `CONFIG_VARIABLE` row first and the environment second, the way `TwentyConfigService.get` layers the database driver over the env driver (`twenty-config.service.ts:57-71`), with the reference's boolean transformer (`true/on/yes/1`, `false/off/no/0`, any other number by `!== 0`, anything else undefined → env fallback) and the driver gate `IS_CONFIG_VARIABLES_IN_DB_ENABLED` (`isEnvOnly: true`, default `true`). The reader deliberately has no `deletedAt` clause: `KeyValuePairEntity.deletedAt` is a plain `@Column`, so typeorm adds no condition and `getConfigVariableWhereClause` declares none. Pinned by `a_config_variable_row_governs_the_billing_gate_without_the_environment` (stored row flips the HTTP answer, undecodable and null values fall back, a soft-deleted row still governs) plus `the_config_boolean_decoder_matches_the_reference_transformer` and `a_config_row_that_does_not_decode_leaves_the_environment_in_charge` — port-only, 0 `CONFIG_VARIABLE` rows exist on the reference. Two residuals: the reference caches the loaded values and refreshes them on the `*/15 * * * * *` cron while the port reads the row per request, and `routes/discovery/client_config.rs:142` still reads the flag from the environment only — that file belongs to another lane, see `HANDOFF-g9-client-config.md`. | `billing/app-billing/app-billing.controller.ts:73,120`, `twenty-config/twenty-config.service.ts:57-71`, `twenty-config/storage/config-storage.service.ts:35-43` | `mod.rs:104` (`billing_enabled`), `mod.rs:79` (`config_value`) |
| G10 | The throttle script failure path renders as a 500 with a Nest-shaped string the reference never emits. Upstream lets the redis error propagate to the global filter; the port answers `Cache script "throttler:try-consume-token-buckets" failed: …` so a broken redis cannot return a successful verdict. Not two-sided captured. | `throttler.service.ts:67-92` | `throttle.rs:39` (`script_failure`) |

## Divergence pass, 2026-12-03 (`feature/billing-divergences`)

The pass branch was cut from `main` at `57c7ef00` and rebased onto `main` at `1441a87b` (the batch M
merge set) with no conflicts; it is unpushed and carries three commits — the code, the reference probe
plus handoff, and this ledger refresh. `git diff --stat main` is limited to `app_billing/**`,
`rust/parity/app-billing/**` and the `/app/billing (task #204)` section of `rust/FEATURE-PARITY.md`.

The six answer-changing rows were worked in the order G4, G5, G8, G9, then G1, G2. Two became code
(G4, G9), four became pins (G5, G8, G1, G2). No upstream expression below is paraphrased.

G4, `usage-limit/utils/find-limits-for-resource.util.ts:8-13`:

```ts
}): FlatUsageLimit[] => [
  ...(usageLimits.byResourceType[resourceType] ?? []),
  ...(usageLimits.byResourceType[UsageResourceType.ALL] ?? []),
];
```

and `usage-limit/utils/build-limit-quota-counter.util.ts:15-24`, which keys the counter with
`resourceType: limit.resourceType` and `spenderId: normalizeSpenderId(limit.spenderId)`. Both halves
mattered: widening the SELECT alone would have folded an `ALL` row into an `APP`-scoped counter key.

G5, `billing/services/billing-usage.service.ts:56-83`:

```ts
    const currentBillingSubscription =
      await this.getCachedCurrentBillingSubscription(workspaceId);

    if (currentBillingSubscription === NO_BILLING_SUBSCRIPTION) {
      return 'NO_SUBSCRIPTION';
    }
```

G8, `billing/app-billing/app-billing.service.ts:154-171` (`findWorkspaceScopedUserWorkspaceId`, a
`findOne({ where: { id: userWorkspaceId, workspaceId }, select: { id: true } })` with no
`withDeleted`), plus the ORM rule quoted in the row above.

G9, `twenty-config/twenty-config.service.ts:57-71`:

```ts
    if (this.isDatabaseDriverActive) {
      const cachedValueFromDb = this.databaseConfigDriver.get(key);

      if (cachedValueFromDb !== undefined) {
        return cachedValueFromDb;
      }
    }

    return this.environmentConfigDriver.get(key);
```

with `storage/config-storage.service.ts:35-43` as the where clause (`type`, `key`, `userId IS NULL`,
`workspaceId IS NULL` — no `deletedAt`) and `:197-233` skipping `configVar.value !== null` and
`value !== undefined`, which is why an undecodable stored value falls back rather than storing false.

G2, `billing/app-billing/app-billing.controller.ts:86-93`, which passes

```ts
      spenders: { applicationId: request.application.id },
```

to `findUsageRefusal` for the credits leg — no `userWorkspaceId` on that route.

Evidence classification: every pin above is a one-sided, port-only measurement. The reference legs
are blocked because the container is read-only, so no `ALL` limit, no `CONFIG_VARIABLE` row and no
soft-deleted member can be written there, and reaching either handler needs an `APPLICATION_ACCESS`
token (see the blocked-legs table). `ref-db-probe.md` records the read-only reference-side schema and
row counts that set the ceilings for G4, G5, G8 and G9.

## Blocked legs (open tasks, exact reasons)

| Leg | Why blocked | What it needs |
|-----|-------------|---------------|
| `200 {"hasAvailableCredits":...}` on the reference | Reaching the handler needs `request.application`, which only an APPLICATION_ACCESS token populates; obtaining one means installing an application in the reference workspace, i.e. a write to the read-only container. | A writable reference, or a reference workspace with an installed application whose secret is already minted. |
| `204` on charge, and its framing (no `content-type`, no body, `content-length: 0` or absent) | Same token requirement; nothing about the answer can be observed without it. | same |
| `96`-byte principal refusal on the reference | Needs a valid non-application token; the lane tokens for the reference origin are expired and re-minting is a sign-in (a write). | A fresh reference user token handed over, or a writable reference. |
| `109`-byte application-binding refusal on the reference | Reachable only with a token that passes the access policy yet carries no application binding — no such token is obtainable read-only. | Reference-side capture after the row above lands. |
| Throttle `500` denial body on the reference | Needs an application token and 1,000 requests against the read-only container. | A scratch workspace where hammering is acceptable. |
| `no-subscription` reason over the wire (both sides) | Gap G5 is now pinned as a deliberate non-port: nothing in the port can produce it, and the reference would need a workspace with billing enabled and no subscription. The reference-side row evidence says the subscription is not even in `core` (`ref-db-probe.md`). | A billing-enabled reference instance with a Stripe-less workspace, plus an `APPLICATION_ACCESS` token on it. |

## Captures in this directory

`ref-*.txt` are the reference legs, `port-*.txt` the same requests against the lane server
(`127.0.0.1:3021`), plus `*-with-stale-token` and `*-with-user-token` for the bearer legs. Each
`port-*.txt` names the commit its binary was built from, and all seven were re-taken after the
refusal payloads were boxed, so the bytes here come from the code on this branch tip. The user
bearer leg needs a token from the lane's own server because the reference tokens are expired.
Two reference legs (`GET /app/billing/credits`, `GET /app/billing`) were re-read from the
container afterwards and still match their stored capture byte for byte, ETag included, so the
per-leg comparison in LEDGER.md is not resting on a stale snapshot. Verdict per leg: LEDGER.md.
`ref-db-probe.md` is the read-only `information_schema` and row-count probe of the reference `core`
schema taken for the divergence pass; it is row evidence, not wire evidence.

## Licence note

Every upstream file read here carries the `@license Enterprise` header style used by
`packages/twenty-server/src/engine/**` (see `app-billing.controller.ts`), while the repository is
AGPL-3.0 with that per-file split — 815 Enterprise-licensed engine files. This port reproduces
behaviour and message strings from those files; it is a clean-room Rust implementation with no
copied TypeScript, but the licensing boundary the audit records for Enterprise-licensed engine
code applies to this route family and should be carried into the ledger entry.
