# Known issues

## Critical correctness/security

- Non-default workspace-member roles are not classified as limiting in
  `permissions/context.rs`; criteria-only collection reads can still pass where
  upstream denies them.
- Transactional email jobs are in-process tasks, not durable queue entries; process
  termination drops queued mail.
- Webhook record delivery uses a Redis-backed queue; enqueue/retry/finish,
  deduplication and lease fencing passed against isolated Redis 7. Live failover,
  receipt expiry and reference delivery parity have not been measured.
- Existing UI evidence includes stale or mis-route captures; do not cite it as current
  parity proof.

## Frontend gaps

- Overlay/navigation behavior is implemented, including nested Modal-over-Popover
  stacking and Tabs `ResizeObserver` updates, but authenticated side-by-side
  visual parity is still open.
- Record index/show derive labels, columns, display values and editable fields from
  object/view metadata, and standard INDEX views plus a shared metadata cache are in
  place; named views, filter builder, groups/aggregates/drag-and-drop remain.
- Command menu and routed side panel are implemented, but authenticated record-search,
  permission/conditional-command and zero-diff browser evidence remains open.
- Settings routes are permission-gated and show real Profile/Data Model data; Members,
  Roles, API keys and General still render explicit unavailable states.
- File storage/upload code compiles; traversal, symlink, SVG sanitizer and S3
  multipart-response tests pass. Local/S3 driver failure modes and live
  storage-provider parity need more coverage.

## Data/cleanup requiring approval

- `twenty_ref` contains test workspaces/users/tokens created by E2E drivers.
- Two `ProbeWhere T` rows in workspace `workspace_2uyacdvjhehfx4qxnjecohfkd` block a
  clean `findMany-first2` measurement. Ask before deleting them.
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
