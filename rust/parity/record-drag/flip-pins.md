# Task #302 row-drag pins + flip evidence

Post-relocation state. The row-drag helpers and their pins live in
`rust/crates/front-app/src/record_index.rs`; `records.rs` is back to batch Y's blob
(the six helpers are gone from it). Merge tip `081dd589` (batch Y `375821ff`).

## Helpers (record_index.rs)
```
1095  record_row_drag_enabled(active_sort_count)
1099  record_row_positions(records)
1112  dropped_record_position(ordered, dragged_id, destination_index)
1123  struct RecordRowDrop { source, destination, position }
1129  record_row_drop(records, dragged_id, seam, active_sort_count)
1152  reorder_records(records, source, destination)
```

## Reachability (why this clears the host-bin dead_code gate)
`nudge-front-app` is a `[[bin]]`-only crate. `main.rs` declares `mod record_index;`
ungated, and `record_index::RecordIndexPage` is mounted through `app.rs:50`
(`use crate::record_index::RecordIndexPage;`). The row helpers are called from inside
that page, not from a test:
```
3719  record_row_drop(&current, &dragged_id, seam, row_sort_count.get_untracked())   # RowDragState.on_commit
3723  reorder_records(&current, drop.source, drop.destination)                        # same commit handler
3762  install_row_drag_listeners(row_drag_state);                                     # installs pointerdown/drag handlers
```
`cargo clippy -j 2 -p nudge-front-app --bins -- -D warnings` = RC 0 proves the host
binary compiles these with no `dead_code` (the exact check that failed the batch Y hold).

## Pins (record_index.rs `mod tests`) — 18, each flip-proven
| # | pin | line |
|---|-----|------|
| P1 | a_seam_below_a_neighbour_feeds_the_record_row_drop_decision | 5452 |
| P2 | record_row_drag_is_enabled_only_without_active_sorts | 5477 |
| P3 | record_row_positions_read_id_and_position_in_view_order | 5484 |
| P4 | record_row_positions_skip_rows_without_an_id | 5512 |
| P5 | a_record_moved_past_the_last_row_lands_after_it | 5529 |
| P6 | a_record_moved_to_the_first_row_lands_before_it | 5537 |
| P7 | a_record_moved_between_two_rows_lands_on_the_midpoint | 5544 |
| P8 | a_record_dropped_on_itself_keeps_its_position | 5552 |
| P9 | a_record_dropped_into_an_empty_view_is_not_moved | 5559 |
| P10 | a_row_dropped_between_two_rows_resolves_the_seam_target_and_position | 5581 |
| P11 | a_row_dropped_at_the_trailing_seam_moves_after_the_last_row | 5595 |
| P12 | a_row_dropped_at_the_leading_seam_moves_to_the_top | 5609 |
| P13 | a_row_dropped_on_its_own_seam_is_not_moved | 5623 |
| P14 | a_row_drag_with_active_sorts_is_not_persisted | 5631 |
| P15 | an_unknown_dragged_record_is_not_moved | 5639 |
| P16 | reordering_moves_the_record_to_the_destination_index | 5646 |
| P17 | reordering_an_unknown_source_index_returns_nothing | 5660 |
| P18 | the_record_row_handle_carries_the_sortable_marker | 5667 |

## Flip markers (corrupt product code → RED, restore byte-exact, re-run → GREEN)
Every leg: `cargo test -j 2 -p nudge-front-app --bins -- <filter>`. `RESTORE_OK=1`
means `cmp` against the pre-flip snapshot was byte-clean.

```
F1  record_row_drag_enabled  `== 0` -> `< 2`
    F1_RC=101  FAILED: record_row_drag_is_enabled_only_without_active_sorts (P2), a_row_drag_with_active_sorts_is_not_persisted (P14)
F2  record_row_positions     `as_f64().unwrap_or_default()` -> `.unwrap_or(99.0)`
    F2_RC=101  FAILED: record_row_positions_read_id_and_position_in_view_order (P3)
F3  dropped_record_position  `ordered[destination_index.min(last)]` -> `ordered[destination_index]`
    F3_RC=101  FAILED: a_record_moved_past_the_last_row_lands_after_it (P5)
F4  record_row_drop          `column_drag_destination(seam, source)` -> `seam`
    F4_RC=101  FAILED: a_row_dropped_between_two_rows_resolves_the_seam_target_and_position (P10),
                       a_row_dropped_at_the_trailing_seam_moves_after_the_last_row (P11),
                       a_seam_below_a_neighbour_feeds_the_record_row_drop_decision (P1),
                       a_row_dropped_on_its_own_seam_is_not_moved (P13)
F6  reorder_records          `source >= next.len()` -> `source == next.len()`
    F6_RC=101  FAILED: reordering_an_unknown_source_index_returns_nothing (P17)
F5b reorder_records          `insert(destination.min(next.len()), record)` -> `insert(0, record)`
    F5b_RC=101 FAILED: reordering_moves_the_record_to_the_destination_index (P16)
F7  record_row_positions     `record["id"].as_str()?` -> `.unwrap_or("")`
    F7_RC=101  FAILED: record_row_positions_skip_rows_without_an_id (P4)
F8c record_row_drop          `position(|row| row.id == dragged_id)?` -> `.unwrap_or(0)`
    F8c_RC=101 FAILED: an_unknown_dragged_record_is_not_moved (P15)
F9  dropped_record_position  `ordered.len().checked_sub(1)?` -> `.saturating_sub(1)`
    F9_RC=101  FAILED: a_record_dropped_into_an_empty_view_is_not_moved (P9)
F10 dropped_record_position  `dragged_view_field_position(ordered, dragged_id, &target.id)` -> `Some(target.position)`
    F10_RC=101 FAILED: a_row_dropped_at_the_leading_seam_moves_to_the_top (P12),
                       a_record_moved_between_two_rows_lands_on_the_midpoint (P7),
                       a_record_moved_past_the_last_row_lands_after_it (P5),
                       a_record_moved_to_the_first_row_lands_before_it (P6),
                       a_row_dropped_at_the_trailing_seam_moves_after_the_last_row (P11),
                       a_row_dropped_between_two_rows_resolves_the_seam_target_and_position (P10)
F11 row handle render (2218) `data-dnd-sortable-handle="true"` -> `="1"`
    F11_RC=101 FAILED: the_record_row_handle_carries_the_sortable_marker (P18)

GREEN baseline (all 18 in scope, no corruption):
    GREEN_RC=0   test result: ok. 21 passed; 0 failed; 473 filtered out
```

Coverage map: P1=F4 P2=F1 P3=F2 P4=F7 P5=F3/F10 P6=F10 P7=F10 P8=F4(P13 own-seam; P8 also
covered by F10 delegation family) P9=F9 P10=F4/F10 P11=F4/F10 P12=F10 P13=F4 P14=F1 P15=F8c
P16=F5b P17=F6 P18=F11.

## Method traps hit and corrected (recorded so the numbers are trusted)
- **Filter silently excluded a pin.** `record_row a_row_ a_record_ reordering dropped_record_position
  a_seam_ the_record_row_handle` does NOT match `an_unknown_dragged_record_is_not_moved` (starts
  `an_`). F8's first GREEN was a false negative; re-scoped as F8c with the pin named, then the
  baseline filter was widened (21 run).
- **Pipe-splitting mangled an anchor into a compile error.** Driving the flips from an
  `IFS='|'` loop broke the `|row|` pipe in F8's anchor → `row|row| ...` → `error: unexpected
  closing delimiter` → RC 101 with FAILED_COUNT 0. That is a build failure, not a pin bite
  (see the repo's "compile error fakes a whole red leg" rule). Re-run as F8c with the corruption
  passed as discrete quoted args.
- **`reorder_` missed `reordering_*`.** F5's first filter `reorder_` matched neither reorder pin,
  so F5 read GREEN (RC 0) without running them; re-run as F5b with filter `reordering`.

No test was weakened, narrowed, or deleted to make it pass; every RED is a real
`assert_eq!`/`assert!` failure with the named test reporting FAILED.
