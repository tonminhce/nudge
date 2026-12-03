# Emailing capture + unsubscribe success branches (task #164)

## The ledger premise is wrong: there is no `campaignEngagement` table

`rust/FEATURE-PARITY.md` row `a3` describes the engagement writer as inserting a
`campaignEngagement` row. The reference has no such table in either engine.

| claim | evidence |
| --- | --- |
| no Postgres entity/table named `campaignEngagement` | `grep -rli campaignEngagement packages/twenty-server/src` returns only services, utils, jobs, types and one 2.47 upgrade command; no `*.entity.ts`, no `@Table` |
| the click leg lands in ClickHouse `shortLinkClick` | `src/database/clickhouse/migrations/010-create-short-link-click-table.sql` |
| the open leg lands in ClickHouse `messageView` | `src/database/clickhouse/migrations/011-create-message-view-table.sql` |
| the writer is the event service, not a repository | `src/modules/emailing/services/campaign-engagement-event.service.ts` |
| `campaignEngagement` is a read-side TS type only | `src/modules/emailing/types/campaign-engagement.type.ts` |

So the port cannot "insert the campaignEngagement row"; it needs an equivalent
store. This lane mirrors both ClickHouse tables into the port's `core` schema with
the same dedup keys, in
`rust/crates/server/migrations/core/20260101000700_core_campaign_engagement.sql`.

## Why nothing here is two-sided capturable

Every route in this cluster is reached with a token the reference signs itself:

- tracking tokens: `emailing-domain/utils/decode-campaign-tracking-token.util.ts`,
  plain `base64url(workspaceId.deliveryId.shortLinkId)`, so a forged token is
  possible — but using one would write engagement rows into the reference's
  ClickHouse, which the read-only rule forbids;
- unsubscribe tokens: `emailing-domain/services/unsubscribe-token.service.ts:28`
  encrypts the payload with `secretEncryptionService.encryptVersioned(..., {workspaceId})`,
  i.e. an AES-256-GCM envelope derived from the instance `APP_SECRET`
  (`enc:v2:{keyId}:{base64(nonce‖ct‖tag)}`). Without that secret no probe can mint
  a token that passes `verify`, so the preferences GET and both POST success
  branches answer `400 Malformed/Invalid unsubscribe token` to anything we send.

Read-only `GET /metadata` cannot see any of this either: `messageView` and
`shortLinkClick` are ClickHouse-only and `messageSuppression` is a workspace object
whose writes need a signed token. Behaviour therefore comes from the upstream
TypeScript sources, which are vendored at
`/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server`.

This makes row #164 an **evidence ceiling**, not a closed row: the parity harness does
not hold the reference's `APP_SECRET`, so no observation of the reference backs any of
the success branches. What this lane records is the corrected contract, the port-side
behaviour pinned by its own tests, and the open items below with `file:line`.

## Upstream contract used for the port

| behaviour | source |
| --- | --- |
| click leg: decode → short link → destination filter → capture → 302 | `modules/emailing/controllers/campaign-tracking.controller.ts:47-82` |
| open leg: format test, capture when decodable, always the 42-byte GIF | same file `:86-110` |
| token alphabet `^[A-Za-z0-9_-]+$`, separator `.` | same file `:34`, `emailing-domain/constants/campaign-tracking-token-separator.constant.ts` |
| uuid validity `^[0-9a-f]{8}-…[1-5][0-9a-f]{3}-[89ab]…$` (case-insensitive) | `packages/twenty-shared/src/utils/validation/isValidUuid.ts:3` |
| capture = throttle + enqueue with a 100 ms release budget, errors swallowed | `modules/emailing/services/campaign-engagement-capture.service.ts` |
| recording gates: delivery exists, no TRACKING suppression, per-leg workspace flag | `modules/emailing/services/campaign-engagement-recording.service.ts` |
| UA classes: `^Mozilla/5.0` → PRIVACY_PROXY, 26 automation markers + case-sensitive `Edge/12.246` → SUSPECTED_AUTOMATION | `modules/emailing/utils/classify-engagement-user-agent.util.ts` |
| 10 s scanner-prefetch window only for UNCLASSIFIED opens with a defined sentAt | `modules/emailing/utils/classify-campaign-open.util.ts` |
| engagement rate limits 60/60 s per link, 600/60 s per requester IP (clicks only) | `modules/emailing/utils/get-campaign-engagement-throttle-limits.util.ts` |
| unsubscribe token format `^[A-Za-z0-9_-]{1,1024}$`, 120/60 s per requester and per token | `modules/emailing/controllers/unsubscribe.controller.ts:34,52,70-90` |
| GET preferences page, collapsed when expired | same file `:115-149` |
| POST preferences: expired → 400, preview → preview page, else `setTopicOptOuts` + optional `setTrackingOptOut` | same file `:151-195` |
| POST all: expiry ignored, preview short-circuits, then `unsubscribeFromEverything` | same file `:196-220` |
| suppression writes: normalized email, hard-reason escalation, unique index `IDX_UNIQUE_14866214efbeb5ae8a79feac12d`, two insert attempts | `modules/emailing/services/message-suppression.service.ts` |
| resubscribe window 30 d vs token window 730 d | `emailing-domain/utils/is-unsubscribe-token-expired.util.ts`, controller `:53,166-170` |

## Port deviations from the reference (all open rows)

1. **Synchronous capture instead of the queue.** Upstream enqueues
   `RecordCampaignEngagementJob` on the `campaignEngagement` queue; the port records
   inline inside a 100 ms budget (`capture_within_budget`) because no queue consumer
   exists for this name. Response shape and status codes are unchanged.
2. **Postgres instead of ClickHouse.** `core."messageView"` / `core."shortLinkClick"`
   mirror the ClickHouse dedup keys, but `occurredAt` is microsecond precision while
   upstream `DateTime64(3)` truncates to milliseconds, so two events in the same
   millisecond with the same `eventId` dedup upstream and survive here.
3. **Stricter tracking-token uuid check.** The port additionally requires the
   canonical lowercase form, which main already pins
   (`decode_rejects_non_canonical_and_non_uuid_payloads`, uppercase case assertion);
   the reference accepts an uppercase uuid because `isValidUuid` is `/i`.
4. **Format check before the requester throttle.** Upstream throttles first, so a
   dead cache answers 500 even for a malformed token. The port checks the token
   format first so the malformed-token 400 stays independent of Redis.
5. **Client IP source.** Upstream uses express `request.ip` (with `trust proxy`);
   the port uses axum `ConnectInfo<SocketAddr>`, so behind a proxy the throttle
   bucket keys on the proxy address.
6. **`isAvailable()` always true** for the engagement store, and the
   `messageCampaignService` statistics refresh plus the ClickHouse-backed counters
   after a recorded event are not ported.

## What the port's own suite pins

`rust/crates/server/src/routes/rest_clusters/emailing.rs` carries two test modules.
`mod tests` needs no services; `mod db_tests` needs `NUDGE_TEST_DATABASE_URL`,
`TEST_REDIS_URL` and `TEST_METADATA_REDIS_URL` and returns early without them, so a
filtered run with no env proves nothing about the row shapes.

| behaviour | test |
| --- | --- |
| one OPEN row per event, the PK absorbing the replay | `an_open_writes_one_message_view_row_and_the_dedup_key_absorbs_the_replay` |
| `shortLinkId` inside the click dedup key | `a_click_writes_its_short_link_row` |
| the click route writes before it redirects | `the_click_route_records_before_it_redirects` |
| the pixel route answers the 42-byte GIF and writes | `the_pixel_route_answers_the_gif_after_writing_the_row` |
| delivery-missing / leg-disabled / TRACKING-suppressed gates | `an_unknown_delivery_and_a_disabled_leg_record_nothing`, `a_tracking_opt_out_drops_the_capture` |
| the 10 s prefetch window only for UNCLASSIFIED opens, privacy proxy keeps its class | `an_open_inside_the_prefetch_window_lands_in_the_automation_class` |
| one global suppression row under the normalized address | `unsubscribing_from_everything_writes_one_global_suppression_row` |
| `setTopicOptOuts` suppress/lift plus the `canResubscribe=false` asymmetry | `set_topic_opt_outs_suppresses_dropped_topics_and_lifts_kept_ones` |
| public-only topic state, hidden topic excluded | `a_global_suppression_opts_out_every_public_topic_in_the_state` |
| preferences page, preview page, one-click empty body, expired branches | `a_sealed_token_renders_the_preferences_page_over_the_seeded_workspace` |
| requester bucket exhausted | `an_exhausted_requester_bucket_answers_the_rate_limited_page` |

Two defects in the code this lane added surfaced only because these tests ran against
a real database; both were corrected in the writer, and the assertion that caught each
one is named below:

- `insert_open` / `insert_click` spelled the last column `activityClass` without
  quotes, so Postgres folded it to `activityclass` and every engagement INSERT
  failed with `42703`; `capture_within_budget` swallows the error the way upstream
  swallows a job-enqueue failure, so both routes kept answering 302 and the GIF
  while writing nothing.
- the first `find_suppression` took a `topic_id` argument but never bound it, so a
  topic-scoped row and the global row were indistinguishable to the caller; it is now
  two queries — the `TRACKING` probe on the address alone, and the topic probe with
  `"unsubscribeTopicId" IS NOT DISTINCT FROM $2` so the global row is still reachable.
