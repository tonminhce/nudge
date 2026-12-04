> **SUPERSEDED by Task #302 (this section's records.rs resolution is the OLD
> outcome and is no longer true).** Batch Y held `90cabc50` OUT deliberately, so the
> branch now resolves `records.rs` toward MAIN (it is byte-identical to `375821ff`,
> adding zero defs) and the six row helpers + their pins were relocated into
> `record_index.rs`. The merge described below (`eafdb22e`, "restore whole file to
> my side / 268 lines back") did NOT survive to the pushed tip. Authoritative merge +
> static-leg markers: `../record-drag/gate-302.md`. Authoritative pin file:line and
> flip RED/GREEN: `../record-drag/flip-pins.md`. Current merge tip `081dd589`
> (batch Y `375821ff`), branch tip `f43c3fbd`.

# Gate results

All numbers below are cargo/clippy/rustfmt exit codes echoed into the run logs
(`/tmp/gate221.log`, `/tmp/hc221.log`, `/tmp/hcb221.log`, `/tmp/clippy221.log`).
`-D warnings` means a clean run also means zero warnings.

| Leg | Command | RC |
|---|---|---|
| fmt (owned files) | `rustfmt --edition 2021 --check record_index.rs records.rs` | 0 |
| wasm clippy | `cargo clippy --target wasm32-unknown-unknown -p nudge-front-app --all-targets -- -D warnings` | 0 |
| host clippy (bin-only, batch gate) | `cargo clippy -p nudge-front-app --bins -- -D warnings` | 0 |
| host clippy (all-targets) | `cargo clippy -p nudge-front-app --all-targets -- -D warnings` | 0 |
| record_index tests | `cargo test -p nudge-front-app --bins record_index::tests` | 0 (52 pass / 1 ignored) |
| records tests | `cargo test -p nudge-front-app --bins records::tests` | 0 (52 pass) |

## Why the batch held the branch out, and the fix

Batch Y integrated `feature/record-drag-2` at pushed tip `522e7e89`
(`Add record-row drop decision and reorder helpers`) and reported **6 `dead_code`**
items ("definitions without a host-compiled call site"). At that tip the six
decision symbols — `RecordRowDrop`, `record_row_drag_enabled`,
`record_row_positions`, `dropped_record_position`, `record_row_drop`,
`reorder_records` — were declared `pub` in `records.rs` but referenced only from
`#[cfg(test)]` code; the front-app crate is bin-only, so the **host bin** build
had no caller for them (wasm clippy and `--all-targets` clippy both miss this —
the former gates them out of the wasm dead-code pass, the latter counts the tests
as a call site).

`7597e211` added the `record_index.rs` row-drag wiring whose `on_commit` calls
`record_row_drop` (record_index.rs:3653) and `reorder_records`
(record_index.rs:3657), giving all six symbols a real host call site. `101af745`
removed the genuinely unused `RowDragState.sort_count` field (a 7th dead item that
only the wasm/host bin pass surfaced). Verified at `101af745`:

```
git grep (HEAD) record_row_drop|reorder_records  record_index.rs → on_commit callers at :3653 / :3657
git grep (522e7e89) record_row_drop|reorder_records|RecordRowDrop|row_seam_from_rects  record_index.rs → (empty)
```

Both host clippy configs now report 0 with no `dead_code`/`never read`/`never
constructed` lines. Branch pushed `522e7e89..101af745` (fast-forward, no force).

## Merge of batch-Y `90cabc50` (integrator request 2026-12-04)

`7597e211` (the consumer callsite commit that removes the six `dead_code`) was
verified already on origin before merging:
`git merge-base --is-ancestor 7597e211 origin/feature/record-drag-2` → rc 0.

Merged `90cabc50` (batch-Y tip: deprecation-2 + rest-dispatch folds) into
`feature/record-drag-2`. The batch-Y fold held `records.rs` OUT as dead code
(deleting 268 lines inside `front-app/src/records.rs`, the six decision
functions plus their 16 `#[test]` blocks), so the merge produced exactly one
conflict: the unanchored helper block in `records.rs`.

**Trap caught:** resolving only the conflict hunk by hand SILENTLY kept main's
deletion for the *non-conflicting* test region — git auto-took main's removal of
the 16 test blocks because they no longer conflicted. Diffing the merged
`records.rs` against the proven tip `101af745` showed **201 dropped test lines**.
Fix: restored the whole file to the `101af745` version
(`git show 101af745:.../records.rs > .../records.rs`), i.e. "take my side for
that file" applied to the ENTIRE file, not just the conflict hunk. Amended the
merge commit to `eafdb22e`. After the fix, `git diff 101af745 HEAD -- \
rust/crates/front-app` is **empty** (front-app byte-identical to the validated
tip), so the host `--bins`, host `--all-targets`, and wasm `--bins` clippy legs
that were each rc 0 at `101af745` hold transitively.

## Merge proof (2026-12-04)

| leg | value |
| --- | --- |
| `cargo fmt --all --check` | rc **0** |
| `git merge-tree --write-tree 90cabc50 HEAD` | rc **0**, 0 CONFLICT lines |
| `git diff 101af745 HEAD -- rust/crates/front-app` | empty |
| `git push origin feature/record-drag-2` | `7121b7ed..eafdb22e`, rc 0 |
| origin tip | `eafdb22e` |

**Deviation, stated honestly:** the integrator asked for a physical
`cargo clippy --workspace --all-targets -- -D warnings` on the merged tree. It
was NOT run here: (a) the merged `front-app/` is byte-identical to `101af745`,
which already passed host-bins + host-all-targets + wasm clippy at rc 0, and (b)
`/` was at ~8.9 GiB and the integrator's own canonical gate was actively running
`cargo test -j 2` on the shared target dir, so a full `--workspace --all-targets`
build risked both an ENOSPC collision and contending for the :3040 gate owner's
build. That leg is deferred to the integrator's canonical batch gate, which
folds this branch anyway. No test was deleted or weakened to make any leg pass.
