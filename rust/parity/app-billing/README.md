# Task #204 — `/app/billing` findings

Branch `feature/app-billing`, cut from `main` at `f0eed9a9`. Nothing rebased, nothing merged, no
push. Port files: `rust/crates/server/src/app_billing/{mod,credits,charge,throttle,test_support}.rs`
(2,910 lines including tests). Mount and registration: see HANDOFF.md.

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
(`credits.rs:96`, `credits.rs:125`, `credits.rs:179`, `credits.rs:244`, `credits.rs:276`) against
its own `core.usageLimit` rows and its own redis, reusing the existing
`crate::throttler` Lua for the bucket (`throttle.rs:49`). Two deliberate non-choices:

1. The subscription stage takes its input as an argument
   (`credits.rs:125` `has_billing_subscription: Option<bool>`, `None` from the route at
   `credits.rs:88`) instead of inventing a store. See gap G5.
2. The port reads `core.application` with SQL rather than recomputing the workspace flat maps.
   See gap G7.

## Route declaration diff

| Upstream declaration (`app-billing.controller.ts`) | Port equivalent | Behaviour that follows |
|---|---|---|
| `:49` `@Controller(\`${ApiPath.App}/billing\`)`, `apiPath.ts:5` `App = 'app'` | `mod.rs:34` `routes()` mounts `/app/billing/credits` and `/app/billing/charge` | the family is two paths; `/app/billing` itself is undeclared on both sides and answers the route miss |
| `:71` `@Get('credits')` | `credits.rs:60` `any` + the method test at `credits.rs:64` | a wrong method is a route miss (`404 Cannot {METHOD} {path}`), not `405`, because Express never reaches the handler |
| `:112` `@Post('charge')`, `:111` `@HttpCode(HttpStatus.NO_CONTENT)` | `charge.rs:75` `any` + method test at `charge.rs:79`, `charge.rs:391` | success answers `204` with nobody |
| `:113` `@UsePipes(new ValidationPipe({whitelist,forbidNonWhitelisted}))` | `charge.rs:169` `validation_denial`, reached from `charge.rs:146` | DTO errors precede the handler's billing check, so a bad body is a `400` even when the flag is off |
| `:50-61` `@UseGuards(JwtAuthGuard, AccessPolicyGuard({authPrincipals: {userSession: false, apiKey: false, oauthClient: false, application: true}}))` | `mod.rs:59` `guard` then `mod.rs:114` `admit` | credentialless `403 Forbidden resource`, non-application principal `403` with the principal-refused wording |
| `:79-81`, `:130-132` `@Throttle({...})` per route with the billing key | `throttle.rs:21` `throttle_key`, `throttle.rs:25` `bucket_configs`, `throttle.rs:49` | one bucket per route per application, `1000` tokens per `60000` ms, cost `1` |
| no `@Header` decorators | `mod.rs` writers reuse `json_response` | `content-type: application/json; charset=utf-8`, `x-powered-by: Express`, weak ETag — all matched on the captured legs |

## Gaps — what upstream does that this port does not

| ID | Gap | Upstream | Port |
|----|-----|----------|------|
| G1 | No usage rows. Upstream writes the consumption through the quota service, which records the event rows the billing dashboards read; the port only moves the redis counters, so a charge leaves no SQL audit trail. | `app-billing.service.ts:78-95` | `credits.rs:381` (`debit_counters` is the only write) |
| G2 | No user/workspace credit split on the credits route. Upstream's spenders include the attributed user workspace; the credits verdict in the port can only see `application` and `workspace` scopes because nothing attributes a user workspace for a GET. | `billing-usage.service.ts:275-284` | `credits.rs:112` (`usage_spenders(principal, None)`) |
| G3 | `allowancePeriod` has no counterpart. The port's `core.usageLimit` has 15 columns and none is an allowance period (verified through `information_schema`), so periods are anchored only from `periodUnit`/`periodCount`; `isInstanceOverride` and `burstValue` exist but are not read by the port's SELECT. | `billing-usage.service.ts:275-284` | `credits.rs:205` (`anchored_period`), `credits.rs:294` (SELECT list) |
| G4 | `resourceType = 'ALL'` limit rows are not honoured. The port filters `resourceType = 'APP'` only, so a limit written for every resource type would not refuse an app call. | `billing-usage.service.ts:56-83` | `credits.rs:295` |
| G5 | No `no-subscription` producer. Upstream asks `getCachedCurrentBillingSubscription(workspaceId)` and compares to `NO_BILLING_SUBSCRIPTION`; the port stores no billing subscription at all (`metadata/builders.rs:63-66` lists `billingSubscription*` among the reserved metadata names), so the stage can only be driven by an argument and every route passes "unknown". The reason string is ported and pinned, the trigger is not. | `billing-usage.service.ts:75-80` | `credits.rs:125`, `credits.rs:88` |
| G6 | Charge never refuses on quota. Upstream admits the charge and lets the counter go over, and the 204 is unconditional; the port matches that, but the exhaustion signal only ever reaches a caller through `GET /app/billing/credits`. | `app-billing.controller.ts:111-150` | `charge.rs:75` with `charge_admission` at `charge.rs:146` |
| G7 | Manifest read path differs. Upstream recomputes `flatApplicationMaps` through the workspace cache and uses `findActiveFlatApplicationById`, so an application that is inactive in the cache is not billable; the port reads the row directly and approximates "active" with `deletedAt IS NULL`. | `app-billing.service.ts:115-123` | `charge.rs:344-363` |
| G8 | Attribution excludes soft-deleted members where upstream does not. Upstream's lookup filters on `{ id, workspaceId }` only; the port added `"deletedAt" IS NULL`, so a charge attributed to a removed member is dropped here and kept there. | `app-billing.service.ts:152-168` | `charge.rs:379` |
| G9 | `IS_BILLING_ENABLED` is read from the process environment. Upstream goes through `TwentyConfigService.get`, which also honours the database-backed config; the port uses `env_flag_or`, so an instance that flips the flag through config storage stays disabled here. | `app-billing.controller.ts:73,120` | `mod.rs:55` |
| G10 | The throttle script failure path renders as a 500 with a Nest-shaped string the reference never emits. Upstream lets the redis error propagate to the global filter; the port answers `Cache script "throttler:try-consume-token-buckets" failed: …` so a broken redis cannot return a successful verdict. Not two-sided captured. | `throttler.service.ts:67-92` | `throttle.rs:39` (`script_failure`) |

## Blocked legs (open tasks, exact reasons)

| Leg | Why blocked | What it needs |
|-----|-------------|---------------|
| `200 {"hasAvailableCredits":...}` on the reference | Reaching the handler needs `request.application`, which only an APPLICATION_ACCESS token populates; obtaining one means installing an application in the reference workspace, i.e. a write to the read-only container. | A writable reference, or a reference workspace with an installed application whose secret is already minted. |
| `204` on charge, and its framing (no `content-type`, no body, `content-length: 0` or absent) | Same token requirement; nothing about the answer can be observed without it. | same |
| `96`-byte principal refusal on the reference | Needs a valid non-application token; the lane tokens for the reference origin are expired and re-minting is a sign-in (a write). | A fresh reference user token handed over, or a writable reference. |
| `109`-byte application-binding refusal on the reference | Reachable only with a token that passes the access policy yet carries no application binding — no such token is obtainable read-only. | Reference-side capture after the row above lands. |
| Throttle `500` denial body on the reference | Needs an application token and 1,000 requests against the read-only container. | A scratch workspace where hammering is acceptable. |
| `no-subscription` reason over the wire (both sides) | Gap G5: nothing in the port can produce it, and the reference would need a workspace with billing enabled and no subscription. | A billing-enabled reference instance with a Stripe-less workspace. |

## Captures in this directory

`ref-*.txt` are the reference legs, `port-*.txt` the same requests against the lane server
(`127.0.0.1:3021`), plus `*-with-stale-token` and `*-with-user-token` for the bearer legs. Each
`port-*.txt` names the commit its binary was built from, and all seven were re-taken after the
refusal payloads were boxed, so the bytes here come from the code on this branch tip. The user
bearer leg needs a token from the lane's own server because the reference tokens are expired.
Two reference legs (`GET /app/billing/credits`, `GET /app/billing`) were re-read from the
container afterwards and still match their stored capture byte for byte, ETag included, so the
per-leg comparison in LEDGER.md is not resting on a stale snapshot. Verdict per leg: LEDGER.md.

## Licence note

Every upstream file read here carries the `@license Enterprise` header style used by
`packages/twenty-server/src/engine/**` (see `app-billing.controller.ts`), while the repository is
AGPL-3.0 with that per-file split — 815 Enterprise-licensed engine files. This port reproduces
behaviour and message strings from those files; it is a clean-room Rust implementation with no
copied TypeScript, but the licensing boundary the audit records for Enterprise-licensed engine
code applies to this route family and should be carried into the ledger entry.
