# Known issues

## Critical correctness/security

- Transactional email delivery now persists to a Redis queue with lease fencing,
  four bounded attempts and a graceful drain, verified against isolated Redis 7;
  live SMTP delivery parity with the reference container is still unmeasured.
- Webhook record delivery uses a Redis-backed queue; enqueue/retry/finish,
  deduplication and lease fencing passed against isolated Redis 7. Live failover,
  receipt expiry and reference delivery parity have not been measured.
- Webhook record delivery is role-filtered before enqueue. `WebhookDispatcher::dispatch_record_events`
  (`crates/server/src/webhook/service.rs:233-283`) reads each matched webhook's role from
  `core."roleTarget"` (`"webhookId"`, non-system-side-effect rows only, `crates/server/src/webhook/service.rs:87-107`),
  builds one readable/masked event set per distinct role
  (`crates/server/src/webhook/dispatch.rs:479-514`) with the same `RecordEventMask` row-level rules and
  field masks the SSE path applies, and hands only that set to the queue. A webhook with no role, or a role
  whose permissions do not resolve, gets no delivery
  (`crates/server/src/webhook/dispatch.rs:489-496`, `crates/server/src/permissions/settings.rs:63-126`),
  which is what 2.61.0 does in `CallWebhookJobsJob.handle`
  (`packages/twenty-server/src/engine/metadata-modules/webhook/jobs/call-webhook-jobs.job.ts:81-124`):
  role from `findFlatRoleTargetFromForeignKey` with `targetMetadataForeignKey: 'webhookId'`
  (`.../flat-role-target/utils/find-flat-role-target-from-foreign-key.util.ts:11-25`), skip with a warning
  when undefined, memoized per role id, then `admitWebhookEventsWithinRateLimit`.
  `createWebhook`/`updateWebhook` now write that binding in the same transaction as the webhook row
  (`crates/server/src/metadata/api/handlers.rs:2886-2922` and `:2999-3044`, helpers at `:3090-3160`) and
  reject a roleId outside the workspace with `Role <id> not found`, the message upstream throws in
  `compute-webhook-role-target-operations-or-throw.util.ts:40-63`; `deleteWebhook` clears it (`:3071-3078`).
  Open in this lane: the filtered path has not been replayed against the reference container, the worker
  does not re-filter a queued job after a permission change (upstream does not either), and the dispatcher
  shares the metadata/permission caches installed at `crates/server/src/main.rs:43-48`, whose invalidation
  under load is unmeasured.
- The rate-limit admission for record deliveries follows 2.61.0: the filtered batch is admitted before it
  reaches the queue and only the admitted prefix is queued, as `admitWebhookEventsWithinRateLimit` does
  (`packages/twenty-server/src/engine/metadata-modules/webhook/jobs/webhook-rate-limit.service.ts:34-49`)
  with `maxCost = filtered length` and `webhookEvents.slice(0, admittedCount)`, called from
  `call-webhook-jobs.job.ts:120-124` before `messageQueueService.add`; the HTTP executor
  `call-webhook.job.ts:49-58` performs no admission. The port spends the budget on the filtered set
  (`crates/server/src/webhook/service.rs:273-282`, `:482-489`), marks the queued deliveries as admitted
  (`crates/server/src/webhook/queue.rs:143`, `crates/server/src/webhook/dispatch.rs:411`) and the worker
  skips the admission for them (`crates/server/src/webhook/service.rs:380-385`). A delivery that reaches the
  queue without that mark, i.e. one an older build left in Redis, spends its token at claim time and defers
  while the budget is empty (`crates/server/src/webhook/service.rs:387-409`). The dropped remainder is
  reported with the upstream throttled-calls warning (`crates/server/src/webhook/service.rs:495-505`).
  `dispatch_record_events_admits_the_filtered_batch_before_the_queue`
  (`crates/server/src/webhook/service.rs:1614`) pins the drop of an over-budget batch before the queue, the
  admitted prefix and the absence of a second token in the worker;
  `process_claimed_defers_a_delivery_queued_without_admission`
  (`crates/server/src/webhook/service.rs:1525`) pins the path of a delivery queued without admission. Both
  are DB+Redis gated and run through `tools/test-workspace.sh`.
- Existing UI evidence includes stale or mis-route captures; do not cite it as current
  parity proof.

## Frontend gaps

- Every record page used to abort the WASM instance on load: `leptos_router` 0.8.17 rebuilds the
  matched nested route once its loaders resolve, which disposed the record index while its
  metadata task was in flight, and the task then read a disposed signal. The frontend tasks now
  run through `spawn_local_scoped_with_cancellation` and are aborted with their owner. The router
  still mounts every route twice; that upstream behaviour is not ported away.
- Overlay/navigation behavior is implemented, including nested Modal-over-Popover
  stacking and Tabs `ResizeObserver` updates, but authenticated side-by-side
  visual parity is still open.
- Record index/show derive labels, columns, display values and editable fields from
  object/view metadata; standard INDEX views, the shared metadata cache, named views and
  the filter builder are in place and browser-verified against a live session. Groups,
  aggregates and drag-and-drop remain.
- The Create view path was exercised in the browser: the view is created, selected, its
  `viewField` rows drive the rendered columns and a hard reload restores it from
  `localStorage`. Evidence: `parity/ui/create-view-flow-evidence.json`. Column visibility,
  filter/sort persistence and rename/reorder are still local state only.
- The metadata API previously answered `fieldsList` and `relation` as null, which made
  the frontend parse no objects at all; both now resolve with a two-level nesting bound.
  Any other metadata selection that the frontend asks for must be checked the same way,
  because an unresolved nested field fails silently into an empty metadata set.
- Command menu and routed side panel are implemented, and the panel now renders a real
  record in the browser. Authenticated record-search, permission/conditional-command and
  zero-diff visual evidence remains open.
- Settings routes are permission-gated and show real Profile/Data Model data; Members,
  Roles, API keys and General still render explicit unavailable states.
- File storage/upload code compiles; traversal, symlink, SVG sanitizer and S3
  multipart-response tests pass. Local/S3 driver failure modes and live
  storage-provider parity need more coverage.

## Data/cleanup requiring approval

- `twenty_ref` contains test workspaces/users/tokens created by E2E drivers.
- Two `ProbeWhere T` rows remain in workspace `workspace_2uyacdvjhehfx4qxnjecohfkd`.
  They no longer block the current `findMany-first2` parity measurement. Ask before deleting them.
- Do not drop the 42 Postgres databases without explicit approval.

## Product decisions

- Email brand strings use Nudge where upstream uses Twenty.
- Upstream builds some verification links as workspace URLs; the port uses the
  frontend base URL.

## Evidence hygiene

- `tools/test-workspace.sh` starts an ephemeral `redis:7` container per run for `TEST_REDIS_URL`
  and resolves `TEST_METADATA_REDIS_URL` to the shared `redis://127.0.0.1:6380/15` unless the
  caller overrides it. The webhook queue keys (`nudge:webhook:delivery:v1:jobs`, `:due`) are one
  global FIFO with no per-workspace or per-run namespacing, so inside one Redis database a claim
  takes whatever job is due first. Each `webhook::service` queue test now selects its own database
  on the run's Redis (`isolated_queue_client`, indexes 7-12) so a job left by one test cannot be
  claimed by the next; `redis_scripts_enqueue_retry_finish_deduplicate_and_fence_leases` still
  uses the default database. `redis_metadata_jobs_are_enqueued_claimed_and_delivered`
  (`crates/server/src/webhook/queue.rs:1005`) and the metadata API tests take the shared
  `TEST_METADATA_REDIS_URL`, so a harness run made while another lane executes the same tests
  claims that lane's job and a webhook FIFO assertion can fail without any change in the code
  under test. Isolate the metadata Redis (an ephemeral `redis:7` container plus
  `TEST_METADATA_REDIS_URL`) before reading a red webhook result.
- `FEATURE-PARITY.md` still contains historical prose that can overstate completion;
  the concrete command results and current source are authoritative.
- `rust/HANDOFF.md` is an older 2026-11-26 snapshot. Prefer `PORTING_STATUS.md`,
  `UI_PARITY.md`, `BACKEND_PARITY.md` and the current `FEATURE-PARITY.md`.
- UI JSON captures omit candidate commit/build, fixture and verified auth state.
