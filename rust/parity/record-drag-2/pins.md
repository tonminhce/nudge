> **SUPERSEDED (Task #302).** The `records::tests::*` file:line paths below predate the
> relocation — the six decision fns and their pins are now in `record_index.rs`, and the
> post-relocation flip evidence (18 pins, per-anchor RED rc 101 / GREEN rc 0, byte-exact
> restore) is in `../record-drag/flip-pins.md`. The `records.rs` decision-fn flips here no
> longer exist on the branch (`records.rs` == main).

# Non-vacuous pin evidence

Every behavioral pin was proven by breaking the product predicate, observing a
RED (cargo exit `101`) with a real assertion failure, restoring the file
byte-exact (`cmp` clean), then re-observing GREEN (`0`). Raw marker lines pasted
from the run logs; script output under `/tmp`.

## records.rs decision fns

Flip A — `record_row_drop` own-seam guard `destination == source` → `!=`
(`/tmp/flip221b.log`):

```
FLIP_RC[flipA]=101
records::tests::a_row_dropped_on_its_own_seam_is_not_moved --- FAILED   (records.rs:2332)
records::tests::a_row_dropped_at_the_trailing_seam_moves_after_the_last_row --- FAILED (records.rs:2304)
records::tests::a_row_dropped_at_the_leading_seam_moves_to_the_top --- FAILED (records.rs:2318)
records::tests::a_row_dropped_between_two_rows_resolves_the_seam_target_and_position --- FAILED (records.rs:2290)
RESTORED_CMP=clean
```

Flip B — `reorder_records` clamp `destination.min(next.len())` → `next.len()`
(`/tmp/flip221b.log`):

```
FLIP_RC[flipB]=101
records::tests::reordering_moves_the_record_to_the_destination_index --- FAILED (records.rs:2355)
RESTORED_CMP=clean
FLIP_RC[greenA]=0   (4 passed)
FLIP_RC[greenB]=0   (3 passed)
```

## record_index.rs pointer seam

Flip R1 — `row_seam_from_rects` vertical-half branches swapped
(`/tmp/riflip221.log`):

```
FLIP_RC[flipR1]=101
record_index::tests::the_row_drop_seam_is_the_nearest_rows_vertical_half --- FAILED (record_index.rs:5376)
RESTORED_CMP=clean
FLIP_RC[flipR1b]=0
FLIP_RC[greenR1]=0
FLIP_RC[greenR2]=0
```

`a_seam_below_a_neighbour_feeds_the_record_row_drop_decision` — seams the rect
result into `record_row_drop` and pins `(source, destination) == (0, 1)`; green.

## Row-handle sortable marker

The first version asserted a raw HTML substring
(`cell-drag table-cell record-table-column-drag-and-drop" data-dnd-sortable-handle="true"`).
Its true→false flip PASSED (`/tmp/riflip221.log` `FLIP_RC[flipR2]=0`) — a header
cell emits the same attribute string, so the substring matched markup unrelated
to the row handle. That test was **vacuous** and was replaced with a node-based
assertion (order-independent `rendered_nodes`, the crate's existing convention)
that uniquely selects the `cell-drag` + `table-cell` node carrying
`data-dnd-sortable-handle` and pins it to `"true"`.

Re-proven on the corrected test (`/tmp/mk221b.log`):

```
MARKER_RC[green]=0     (1 passed — correct tree)
2148: data-dnd-sortable-handle="false"
MARKER_RC[flipped]=101  (record_index.rs:5411 assertion `left == right` failed)
RESTORED_CMP=clean
GIT_DIFF=dirty          (only the intended record_index/records wiring)
MARKER_RC[green2]=0
```

## Post-fix full battery

After removing the dead `RowDragState.sort_count` field (wasm-clippy
`field is never read`, which host `cargo test` does not catch), `record_index::tests`
and `records::tests` were re-run; results recorded in `gate.md`.
