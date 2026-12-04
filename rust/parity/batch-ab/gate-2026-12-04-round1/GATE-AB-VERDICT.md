# Batch AB canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AB`. Tip under gate: `b109352b` (origin/main was `b0c5c5fc` when the gate started).

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3439 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AB

- `190bad4cd` meta-converge: #310 metadata half - declares `RichTextBody` and `IndexFilter` on the /metadata plane (`rust/crates/server/src/metadata/api/selection.rs`). Live reference probe shows a deprecated `blocknote` member on RichTextBody and a deprecated `isCustom` on IndexFilter; the implementation follows the probe, not the original brief.
- `1c41b3c8` rest-dispatch: #251 record-dispatcher last-segment rule and #252 export envelope (`rust/crates/server/src/rest_metadata/mod.rs`).

Both merges were checked with `git merge-tree --write-tree` before folding: rc 0 / 0 CONFLICT, and each delta touches only its owning lane's file.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker.
