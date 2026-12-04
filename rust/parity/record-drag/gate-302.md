# Task #302 relocation + merge gate — record-drag-2

Legs run in this worktree only (`feature/record-drag-2`). The canonical harness
(`rust/tools/test-workspace.sh`, port 3040) was not run — it belongs to the batch
gate in main's worktree.

## What changed
- `records.rs` returned to batch Y's blob: the six row helpers + their tests are
  gone from this file (diffstat `268 deletions`). `RECORDS_MATCH_MAIN=1` was checked
  against `375821ff:rust/crates/front-app/src/records.rs` both before and after the
  merge (`RECORDS_STILL_MAIN=1`).
- The row layer was re-landed inside `record_index.rs` (`+271`), so the helpers reach
  the host `bin` through `RowDragState.on_commit` instead of an ungated `records.rs`
  module. See `flip-pins.md` for the reachability chain and pin lines.

## Marker log (echoed into the run logs, not inferred)
```
# pre-merge, on the relocated tree
FMT_RC=0
CLIPPY_BINS_RC=0      (cargo clippy -j 2 -p nudge-front-app --bins -- -D warnings)
CLIPPY_ALL_RC=0       (cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings)

# merge
MTREE_RC=0 conflicts=0      (merge-tree --write-tree vs 375821ff, committed tip)
MERGE_RC=0                  (081dd589 = merge commit, no-ff, batch Y 375821ff)

# post-merge, on 081dd589
RECORDS_STILL_MAIN=1
helpers_present=5           (record_row_drag_enabled/positions/dropped_record_position/record_row_drop/reorder_records)
reorder_pin_present=1
FMT_POST_RC=0
CLIPPY_BINS_POST_RC=0 errors=0
TEST_POST_RC=0  test result: ok. 20 passed; 0 failed; 0 ignored; 474 filtered out
```

`--bins` leg is the one that matters for the block reason: a `pub` helper with no
non-test caller is `dead_code` in the host bin build. Green there proves the re-land
is genuinely host-reachable. The batch gate still runs the full workspace leg; this
lane only proves the front-app crate.

## Deviations / honesty
- The flip + gate legs built against `/tmp/nudge-target-meta-converge` (warm front-app
  cache). This lane owns no `rust/target` dir of its own and disk is ~19 GiB, so a cold
  rebuild was avoided. Only builds were run there — no `cargo clean`, no deletion, no
  other lane's source touched. Concurrent cargo was on a different target dir
  (`/tmp/nudge-target-wf-stale-2`), so no lock was fought.
- Flip harness F5 in the first pass used filter `reorder_`, which does not match the
  `reordering_*` test names — those legs were filtered out, not passed, so F5 was
  non-decisive. Re-run as F5b/F6 with filter `reordering` (see `flip-pins.md`).
- `an_unknown_dragged_record_is_not_moved` was excluded by every earlier leg filter (it
  starts `an_`, not `record_row`/`a_row_`/...). Its corruption was also mangled once by an
  `IFS='|'` loop splitting the `|row|` pipe into a compile error. Re-scoped and re-run as
  F8c with the pin named and the args passed discretely: real `assert_eq` RED, `RC=101`.

## Correction re-scope (verified against the real main tip, not assumed)
`origin/main` was fetched == local `main` == `375821ff`; the batch-Y fold chain ends at
`c315292a` (the five `Fold <branch> into batch Y` merges), which is an ancestor of the tip
already merged here.
```
git diff --numstat origin/main...HEAD -- .../records.rs   -> (empty; records.rs == main)
git diff origin/main...HEAD -- .../records.rs | grep '^+' | grep 'fn '   -> (empty)
records_plus_lines=0
git diff --numstat origin/main...HEAD -- .../record_index.rs   -> 600  3
CLIPPY_WS_RC=0   (cargo clippy -j 2 --workspace --all-targets -- -D warnings; dead_code=0)
```
`90cabc50`'s `git show --numstat` = `0 268  records.rs`. The deleted definitions were exactly
my six: `record_row_drag_enabled`, `record_row_positions`, `dropped_record_position`,
`record_row_drop`, `reorder_records`, `struct RecordRowDrop` (plus their 19 test fns/fixtures)
— all re-landed in `record_index.rs`. Main's own column layer (`column_drag_destination:925`,
`dragged_view_field_position:933`, pins `:2012/:2024/:2032/:2046`) is untouched: my diff adds
no `fn` to `records.rs`, so nothing there is re-landed or duplicated. My pins exercise the row
wrappers that call main's column fns, not main's column pins themselves.
Reachability of the private additions: `row_seam_from_rects` ← `begin_pointer` at
`record_index.rs:1195`; `begin_pointer` ← the rendered handle at `:1578`/`:2227`;
`install_row_drag_listeners` ← `:3762`.
