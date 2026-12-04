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
