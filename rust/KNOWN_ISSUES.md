# Known issues

## Critical correctness/security

- Non-default workspace-member roles are not classified as limiting in
  `permissions/context.rs`; criteria-only collection reads can still pass where
  upstream denies them.
- Transactional email jobs are in-process tasks, not durable queue entries; process
  termination drops queued mail.
- Webhook delivery is not wired to record-event commit callbacks.
- Existing UI evidence includes stale or mis-route captures; do not cite it as current
  parity proof.

## Frontend gaps

- Overlay/navigation behavior is implemented, including nested Modal-over-Popover
  stacking and Tabs `ResizeObserver` updates, but authenticated side-by-side
  visual parity is still open.
- Record index/show now derive labels, columns, display values and editable fields
  from object/view metadata, but named views, filter builder,
  groups/aggregates/drag-and-drop, standard view seeding and a shared metadata cache
  remain.
- Command menu is global/static rather than contextual.
- Side panel is local state rather than a routed stack.
- Settings routes render placeholders.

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
