# Known issues

## Critical correctness/security

- Transactional email delivery now persists to a Redis queue with lease fencing,
  four bounded attempts and a graceful drain, verified against isolated Redis 7;
  live SMTP delivery parity with the reference container is still unmeasured.
- Webhook record delivery uses a Redis-backed queue; enqueue/retry/finish,
  deduplication and lease fencing passed against isolated Redis 7. Live failover,
  receipt expiry and reference delivery parity have not been measured.
- Webhook record delivery is not role-filtered. `EventStreamRegistry::publish_record_batch`
  (`crates/server/src/events/registry.rs:375-389`) hands the raw event snapshot to
  `webhook::service::spawn_record_event_batch` before any `RecordEventMask` is consulted.
  2.61.0 filters that path by the webhook's role: `CallWebhookJobsJob.handle`
  (`packages/twenty-server/src/engine/metadata-modules/webhook/jobs/call-webhook-jobs.job.ts:81-118`)
  resolves each webhook's role and awaits
  `RecordEventPermissionsReadService.filterReadableEvents` before it chunks and queues
  deliveries, skipping a webhook with no role. `filterReadableEvents`
  (`packages/twenty-server/src/engine/permissions/record-event-permissions-read.service.ts:60-84`)
  resolves principals, returns `[]` when they are undefined, and intersects readable record ids;
  a `webhook` auth context does hold roles (`.../internal/principal/utils/can-auth-context-hold-roles.util.ts:5-8`
  excludes only `system` and `pendingActivationUser`), and webhook role targets are loaded for that
  type alone (`.../principal-permissions-read.service.ts:126-128`). So a webhook bound to a role
  that cannot read the record still receives the event in this port.
  Scope decision for the bulk-event lane: the per-subscriber SSE mask is the deliverable, the
  webhook queue path stays workspace-level and this gap stays open pending a product call.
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

- `FEATURE-PARITY.md` still contains historical prose that can overstate completion;
  the concrete command results and current source are authoritative.
- `rust/HANDOFF.md` is an older 2026-11-26 snapshot. Prefer `PORTING_STATUS.md`,
  `UI_PARITY.md`, `BACKEND_PARITY.md` and the current `FEATURE-PARITY.md`.
- UI JSON captures omit candidate commit/build, fixture and verified auth state.
