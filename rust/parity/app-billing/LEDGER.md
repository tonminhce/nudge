# Task #204 — `/app/billing` ledger (feature/app-billing, cut from `main` at `f0eed9a9`, which carries the `a1b8da44` the task was scoped against)

Reference: twenty-ref `http://127.0.0.1:3001`, read-only (no token minted against it, no
mutating request sent). Port: `nudge-server` built from this branch, served on
`127.0.0.1:3021` with `PG_DATABASE_URL=nudge_app_billing_test` and
`REDIS_URL=redis://127.0.0.1:6379/1`; the database only matters for the bearer legs, since the
guard refusals and route misses answer before any query. Captures in this directory: `ref-*.txt`
(reference) and `port-*.txt` (port), raw status line, headers, body.

Verdict vocabulary:
- TWO-SIDED — both sides captured, compared body/status/content-type.
- PORT-ONLY — behaviour implemented and pinned by a test, reference side not capturable
  read-only; reason in the last column.
- BLOCKED — no evidence either side, left open.

## Route family

| # | Leg | Upstream | Port | Test | Captures | Verdict |
|---|-----|----------|------|------|----------|---------|
| 1 | `GET /app/billing/credits`, no credentials | `app-billing.controller.ts:71` | `app_billing/credits.rs:60` via `guard` `mod.rs:59`, `admit` `mod.rs:114` | `the_credentialless_legs_answer_the_measured_forbidden_resource`, `the_credentialless_legs_answer_charset_json_like_the_reference` | `ref-GET-_app_billing_credits.txt` / `port-GET--app-billing-credits.txt` | TWO-SIDED — 403, `application/json; charset=utf-8`, 69-byte body, identical `W/"45-MZJWZc+Y+RUbHpnhz2B2Vipii24"` |
| 2 | `POST /app/billing/charge`, no credentials | `app-billing.controller.ts:112` | `app_billing/charge.rs:75` | same pair | `ref-POST-_app_billing_charge.txt` / `port-POST--app-billing-charge.txt` | TWO-SIDED — 403, 69-byte body, identical ETag |
| 3 | `GET /app/billing/credits` with a stale/invalid bearer | `engine/guards/jwt-auth.guard.ts:23` returns `false` at `:44`/`:56`, and a guard returning false is Nest's default `ForbiddenException` → `Forbidden resource` | `mod.rs:59` (`AuthContext::from_request_parts` fails → `Guard::Anonymous`) | covered by #1 assertion path | `ref-GET-_app_billing_credits-with-stale-token.txt` / `port-GET--app-billing-credits-with-stale-token.txt` | TWO-SIDED — both answer the 69-byte `Forbidden resource`, not a 401 |
| 4 | `GET /app/billing/credits` with a user ACCESS token | `app-billing.controller.ts:50-61` (`authPrincipals: {userSession: false, apiKey: false, oauthClient: false, application: true}`) and `engine/guards/constants/auth-principal-refused-message.constant.ts:2` | `mod.rs:64` → `principal_refused` `mod.rs:94` | `a_principal_that_is_not_an_application_is_refused_before_the_pipe` (extension-injected Access/ApiKey/Refresh — any principal outside the one upstream allows) | `port-GET--app-billing-credits-with-user-token.txt` (96 bytes, live bearer leg); reference leg needs a fresh reference token | PORT-ONLY on the wire, two-sided in code; the reference's 96-byte wording is not captured because minting a token writes |
| 5 | Application token without the `application` binding, credits | `app-billing.controller.ts:73-77` | `mod.rs:68` → `application_token_required` `mod.rs:98` | `only_the_credits_route_names_the_missing_application_binding`, `the_denial_bodies_carry_the_measured_nest_envelope_length` | none | PORT-ONLY — 109-byte body derived from the upstream message (58 chars) plus the 51-byte envelope measured live on leg #1; unreachable on the reference without an APPLICATION_ACCESS token |
| 6 | `IS_BILLING_ENABLED=false` on charge, before the binding check | `app-billing.controller.ts:120-122` | `charge.rs:146` (`charge_admission`) | `the_billing_disabled_not_found_precedes_the_application_check`, `the_billing_disabled_not_found_answers_the_nest_default_body` | none | PORT-ONLY — same token constraint as #5 |
| 7 | ValidationPipe before the handler checks | `app-billing.controller.ts:113` (`@UsePipes`) | `charge.rs:169` (`validation_denial`) reached from `charge_admission` `charge.rs:146` | `the_pipe_runs_before_the_billing_check_and_the_application_check` | none | PORT-ONLY ordering, wording from `charge.dto.ts` |
| 8 | `PUT /app/billing/credits` route miss | Express (no handler) | `routes/mod.rs:112-121` `not_found_fallback`, `credits.rs:64-66` | `an_undeclared_method_answers_the_express_route_miss` | `ref-PUT-_app_billing_credits.txt` / `port-PUT--app-billing-credits.txt` | TWO-SIDED — 404, 82 bytes |
| 9 | `POST /app/billing/credits` route miss | Express | `credits.rs:64-66` | same test | `ref-POST-_app_billing_credits.txt` / `port-POST--app-billing-credits.txt` | TWO-SIDED — 404, 83 bytes |
| 10 | `GET /app/billing/charge` route miss | Express | `charge.rs:79-81` | same test | `ref-GET-_app_billing_charge.txt` / `port-GET--app-billing-charge.txt` | TWO-SIDED — 404, 81 bytes |
| 11 | `GET /app/billing` (parent path) | Express | `routes/mod.rs:112-121` (no route declared) | no port test needed, the fallback answers | `ref-GET-_app_billing.txt` / `port-GET--app-billing.txt` | TWO-SIDED — 404, 74 bytes |

## DTO / validation wording (ChargeDto)

| Leg | Upstream | Port | Test | Verdict |
|-----|----------|------|------|---------|
| Unknown key | `whitelist: true, forbidNonWhitelisted: true` (`app-billing.controller.ts:113`) | `charge.rs:169` | `an_unknown_key_is_rejected_in_body_order_before_the_range_checks` | PORT-ONLY — class-validator string reproduced, no two-sided capture possible without a token |
| Missing required key | `charge.dto.ts:23,28` (`@IsInt @Min @Max`) | `charge.rs:230` `integer_messages` | `a_missing_required_key_reports_every_declared_constraint` | PORT-ONLY |
| Absent vs null required key | class-validator treats both as missing | `charge.rs:222` `declared_field` | `a_null_required_key_reports_the_same_constraints_as_an_absent_one` | PORT-ONLY |
| Bounds before integer rule, same property | Max, Min then IsInt | `charge.rs:230` | `the_bounds_precede_the_integer_rule_for_the_same_property` | PORT-ONLY |
| Non-integer number reports only IsInt | Min/Max accept any number | `charge.rs:230` | `a_non_integer_number_reports_only_the_integer_rule` | PORT-ONLY |
| Out-of-range reports only the broken bound | — | `charge.rs:230` | `an_out_of_range_value_reports_only_the_bound_it_broke` | PORT-ONLY |
| Optional key order: operation, operationType, resourceContext, userWorkspaceId | `charge.dto.ts:34-50` declaration order | `charge.rs:169` (sequential pushes) | `an_optional_key_accepts_null_and_rejects_the_wrong_shape` | PORT-ONLY |
| `@IsUUID` shape | validator.js `uuid.all` | `charge.rs:249` `is_uuid_text` | `the_uuid_shape_rule_matches_the_reference_validator_pattern` | PORT-ONLY |

## Throttle (both buckets)

| Leg | Upstream | Port | Test | Verdict |
|-----|----------|------|------|---------|
| Key text `{workspaceId}-{applicationId}-app-billing-{credits\|charge}` | `app-billing.controller.ts:79-81,130-132` | `throttle.rs:21` | `the_throttle_key_names_the_billing_bucket_of_each_route` | PORT-ONLY (two-sided in code: literal from upstream source) |
| cost 1, burst 1000, window 60000 ms | `app-billing.controller.ts:38-39` | `throttle.rs:25`, `mod.rs:24-25` | `the_bucket_carries_the_measured_capacity_and_window` | PORT-ONLY |
| Denial answers HTTP 500 with the JSON string `"Limit reached (1000 tokens per 60000 ms)"` | `throttler.service.ts:86-89` throws `ThrottlerException` (`throttler.exception.ts:25`) which extends `CustomException` → `CustomError` (`twenty-shared/src/utils/errors/CustomError.ts:2-8`, no `response` field), so `filters/unhandled-exception.filter.ts:43-44,49` renders `status 500` + `.json(exception.message)` | `throttle.rs:49` | `a_denied_bucket_answers_the_measured_nest_string_body`, `an_emptied_bucket_answers_the_denial_at_the_boundary` | PORT-ONLY — derivation is from upstream source, not a capture; the reference denial needs an application token |
| Fresh bucket starts at burst, PTTL within the window | throttler Lua | `throttle.rs:49` | `a_fresh_bucket_starts_at_the_measured_capacity_and_consumes_one_token` | PORT-ONLY against the lane redis |
| credits bucket empty leaves charge open | separate keys | `throttle.rs:49` | `an_emptied_credits_bucket_leaves_the_charge_bucket_open` | PORT-ONLY |
| Last token admits, next refuses | refill is continuous | `throttle.rs:49` | `the_last_token_admits_and_the_request_after_it_refuses` | PORT-ONLY (bucket seeded with the server's own `TIME`) |

## Credits verdict (`CreditAvailability`)

| Leg | Upstream | Port | Test | Verdict |
|-----|----------|------|------|---------|
| `{"hasAvailableCredits":true}` key order | `app-billing.controller.ts:100-108` | `credits.rs:53` | `the_availability_shapes_keep_the_reference_field_order` | PORT-ONLY |
| `reason` values `workspace-suspended` / `no-subscription` / `no-credits` | `CREDIT_UNAVAILABLE_REASON_BY_SUBSCRIPTION_INACTIVE_REASON`, `billing-usage.service.ts:56-83` | `credits.rs:44` | `the_availability_shapes_keep_the_reference_field_order`, `the_credits_scope_only_matches_an_all_operation_limit` | PORT-ONLY |
| Suspension refuses only while billing is enabled | `billing-usage.service.ts:56-83` | `credits.rs:125` | `a_suspended_workspace_refuses_only_while_billing_is_enabled`, `a_suspended_workspace_refuses_before_any_quota_lookup` | PORT-ONLY |
| Absent subscription refuses after the suspension check | `billing-usage.service.ts:75-80` | `credits.rs:125` (`has_billing_subscription` input) | `an_absent_subscription_refuses_after_the_suspension_check` | PORT-ONLY — the port has no subscription store, see gap G5 |
| Scope matching: `ALL` plus the operation type, spender `application` then `workspace`, own application only | `billing-usage.service.ts:275-284` | `credits.rs:179` `matching_limits`, `credits.rs:147` `usage_spenders` | `a_limit_written_for_another_application_never_refuses_this_one` | PORT-ONLY against the port schema |
| Anchored period day/week/month, unanchored produces no counter | `usage-limit-quota` period helpers | `credits.rs:205` `anchored_period`, `credits.rs:217`, `credits.rs:223` | `an_unanchored_period_never_reaches_a_counter`, `the_counter_key_carries_the_app_scope_and_absent_spender` | PORT-ONLY |
| Exhaustion `consumed >= limit \|\| consumed + cost > limit`, absent counter never exhausts | same | `credits.rs:276` `find_exhausted` | `a_counter_below_the_limit_stays_available_and_a_full_one_refuses` | PORT-ONLY |
| Unreachable redis reads as no consumed credit | `usageRecorder` cache tolerance | `credits.rs:330` `read_consumed` | `an_unreachable_redis_reads_as_no_consumed_credit` | PORT-ONLY |
| 200 body over HTTP | — | `credits.rs:60` | `an_application_principal_reads_available_credits_from_the_seeded_state`, `an_exhausted_scope_answers_the_no_credits_verdict_over_http` | PORT-ONLY over the lane server with an injected application principal; reference 200 needs an installed application |

## Charge debit

| Leg | Upstream | Port | Test | Verdict |
|-----|----------|------|------|---------|
| 204 with no body | `app-billing.controller.ts:111` (`@HttpCode(NO_CONTENT)`) | `charge.rs:391` | `the_no_content_answer_carries_nobody` | PORT-ONLY — reference 204 needs an application token |
| Manifest read `application.billing.operations`, own key only | `app-billing.service.ts:123-137` | `charge.rs:344`, `charge.rs:293` | `a_declared_operation_resolves_through_the_manifest_entry` (`__proto__`/`constructor` included), `a_manifest_entry_on_the_application_row_resolves_the_operation` | PORT-ONLY |
| Unknown declared `operationType` refuses with the second 400 wording | `app-billing.service.ts:141-148` | `charge.rs:293` | same test | PORT-ONLY |
| Attribution: token binding wins over the body key, body key scoped to the token workspace | `app-billing.service.ts:62-69,152-168` | `charge.rs:367` | `attribution_reads_a_user_workspace_only_from_the_callers_workspace`, `a_principal_bound_to_a_user_workspace_wins_over_the_body_key` | PORT-ONLY |
| Unit table + debit only when the limit unit matches the event unit | `USAGE_UNIT_BY_OPERATION_TYPE` | `charge.rs:327`, `charge.rs:335` | `the_operation_units_answer_the_reference_table`, `a_debit_only_counts_when_the_limit_unit_matches_the_event_unit` | PORT-ONLY |
| Debit lands on the counter the credits route reads | `usageLimitQuotaService.charge` | `credits.rs:381` `debit_counters` | `a_debit_lands_on_the_counter_the_credits_route_reads` | PORT-ONLY against the port schema |

## Framing residuals on the two-sided legs

- Header order differs (port lowercases and orders differently); reference adds
  `Connection`/`Keep-Alive: timeout=65`, port does not. Body, status, content-type,
  content-length and ETag match on legs #1, #2, #3, #8, #9, #10, #11.
- No compression on either side.
