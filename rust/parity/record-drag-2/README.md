> **File-location note (Task #302):** the "decision layer" block below still says the six
> row fns live in `records.rs` — after batch Y's hold they live in `record_index.rs`
> (`records.rs` == main). Upstream Twenty mapping and the divergences/blocked-legs sections
> remain accurate. Current pin lines + flip markers: `../record-drag/flip-pins.md`;
> merge/static legs: `../record-drag/gate-302.md`; #221 open legs: `../record-drag/221-open.md`.

# Record-row drag reorder — behavior port (task #221)

Branch `feature/record-drag-2`. Scope: the record table row drag now *reorders
records and persists the new `position`*, not just styles the handle. Styling was
already settled on `main` (`UI_PARITY` `.cell-drag` opacity hover-reveal, span
before checkbox); the open gap was behavior (`FEATURE-PARITY` row
"drag/drop, groups and aggregates remain"). This dir tracks that behavior work.

## Upstream source of truth (Twenty 2.61.0)

All paths under
`packages/twenty-front/src/modules/object-record/` unless noted. Source proves
intent, not wire behaviour — the live wire capture is blocked (see *Blocked legs*).

- `record-drag/hooks/useProcessRecordWithoutGroupDrop.ts:42` — gate:
  `if (store.get(currentRecordSortsCallbackState).length > 0)` then
  `:43` `openDialog(getRecordIndexRemoveSortingModalId(...))` and `:44` `return`.
  The sort signal source is `currentRecordSortsComponentState` (imported `:11`).
- `record-drag/hooks/useProcessRecordWithoutGroupDrop.ts:47` —
  `computeDroppedRecordPositions({ destinationRecordIds, destinationIndex, draggedRecordId })`.
- `record-drag/hooks/useProcessRecordWithoutGroupDrop.ts:57-61` — for each
  `{ id, position }`, `updateOneRecord({ ..., updateOneRecordInput: { position } })`.
- `record-drag/utils/computeDroppedRecordPositions.ts` — builds the ordered id
  list, maps seam → destination, derives each record's new position.
- `utils/computeNewPositionOfDraggedRecord.ts` — the fractional position scheme:
  `:38` drop past end `targetPosition + 1`, `:58` drop at front `targetPosition - 1`,
  `:65-66` midpoint with the item before (`target - (target - before)/2`),
  `:82-83` midpoint with the item after (`target + (after - target)/2`). No stride,
  no re-numbering of siblings.
- `../ui/utilities/drag-and-drop/utils/getDestinationIndex.ts:20` —
  `dropTargetIndex > sourceIndex ? dropTargetIndex - 1 : dropTargetIndex`
  (remove-then-insert mapping; reused verbatim by the port's column math).
- `../ui/utilities/drag-and-drop/utils/resolveDropFromPointer.ts:45,49-51` —
  nearest target's `top + height/2`; `pointer.y < midpoint ? index : index + 1`.

## What the port implements

`records.rs` (decision layer, host-testable pure fns):
- `record_row_drag_enabled(active_sort_count) -> active_sort_count == 0` mirrors
  the `:42` gate.
- `record_row_positions` reads each row's `position` (mirrors
  `computeDroppedRecordPositions`/`extractRecordPositions`).
- `dropped_record_position` = port of `computeNewPositionOfDraggedRecord`
  midpoint edges.
- `column_drag_destination` (existing column fn) reused for the seam→destination
  mapping (`getDestinationIndex.ts:20`).
- `record_row_drop(...) -> Option<RecordRowDrop{source,destination,position}>`
  composes the above and returns `None` when gated, unknown-id, or own-seam.
- `reorder_records(records, source, destination)` — optimistic list reorder.
- `update_record` — issues the persisted `updateOne{Object}(input:{position})`
  mutation (`:57-61`).

`record_index.rs` (pointer/DOM layer):
- `row_seam_from_rects(rows, pointer_y)` = `resolveDropFromPointer` vertical-half.
- `RowDragState` (row_rects/seam_at/begin_pointer/activate/move_pointer/end_pointer)
  + `install_row_drag_listeners` — handle-gated `pointerdown`, activation-distance
  gate, window pointermove/up/cancel, click suppression after a drag.
- parent `on_commit` — `record_row_drop` → `reorder_records` → set the moved row's
  `position` → optimistic `records.set` → `spawn_local(update_record)` reverting to
  the previous list on error.
- seam resolves against the full view order via each row's `data-row-index`
  (absolute index), so the 240-slot virtualisation window does not skew the target.

## Divergences (deliberate, port ≠ reference)

1. **Sort gate has no modal.** The reference (`:43`) opens a "remove sorting"
   dialog when sorts are active; the port treats the drop as a no-op (no modal
   built). Behavior is gated identically (drop ignored), only the recovery affordance
   is absent.
2. **Pointer-only reorder.** Reference row sortable is keyboard-attainable; the
   port drives reorder through the pointer handle only, to avoid colliding with the
   existing Enter/Space row-navigation handler on the same row.

## Port-side evidence actually produced

- **Rendered-DOM (real leptos HTML, not a headless guess):**
  `record_index::tests::the_record_row_handle_carries_the_sortable_marker` builds
  `rendered_record_table()` (a real `record_table_row(... row_drag_fixture() ...)`
  view) and asserts — via the crate's `rendered_nodes` parser — that the
  `cell-drag` + `table-cell` node carries `data-dnd-sortable-handle="true"`.
  Non-vacuous (true→false flip goes RED), see `pins.md`.
- **Decision + seam math:** pure-fn pins in `records.rs` / `record_index.rs`
  (seam→destination→position, reorder indices, vertical-half), each flip-proven.

NOT yet captured: a live pointer-drag against a running server (before/after DOM
order + the `updateOne{Object}(input:{position})` network call). See *Blocked legs*.

## Blocked legs

- `live_e2e_blocked_disk`: a port-side browser drag needs a trunk-built bundle
  from this worktree (it had no `dist`). The `trunk build` wasm link drove
  `df -k /` to ~4.48 GiB (timestamped 2026-12-04T00:42:31Z, 4,700,352 KiB),
  **below the 8,000,000 KiB STOP floor**, compounded by a concurrent
  `cargo test --workspace` from another lane. Per the task guard the build was
  halted before ENOSPC; **no target dir or artifact was deleted** and no other
  lane's process was touched. The build can be retried once disk clears the
  floor, then: `createdb` a private copy (the existing `nudge_drag_lane`/`nudge_drag_lane2`
  DBs hold a single person each — insufficient to observe a reorder, so seed
  ≥3 ordered people), boot `nudge-server` on a spare `NODE_PORT` with
  `NUDGE_FRONTEND_DIST=<this worktree dist>`, `mint-port-token.py <origin>`, and
  drive a real handle drag through the in-app browser.
- `reference_unreachable`: `:3001` down (HTTP 000) and Docker not running
  (`_ping` 000), so no live wire/pixel parity capture against the reference was
  taken. No parity/PASS claim is made for the reference side.
- `port_3000_foreign`: `:3000` is served by another lane's binary
  (`/tmp/nudge-target-envelope/debug/nudge-server`) from **main**'s dist, so it
  cannot host this worktree's bundle without touching main; live E2E must run on a
  separate port (recipe above).

## FEATURE-PARITY splice (do NOT auto-edit — for the integrator)

Current row, `rust/FEATURE-PARITY.md:2149`, ends:

```
… and 240-slot virtualization are metadata-driven. … reach the query runner as
upstream predicates; drag/drop, groups and aggregates remain
```

Proposed replacement of only the trailing clause (record-table row drag landed,
groups/aggregates still open; the kanban row at :2150 is a different lane):

```
… reach the query runner as upstream predicates; record-table drag/drop landed
(column reorder + row reorder persisted to `position`, unit + rendered-DOM pins;
live drag E2E pending on disk-blocked capture), groups and aggregates remain
```

