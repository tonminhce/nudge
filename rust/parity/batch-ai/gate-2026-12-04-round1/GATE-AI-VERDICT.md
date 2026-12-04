# Batch AI canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `fff54d7c`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3455 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `84795eee` ui-parity: the #202 Filter CTA is now the reference's floating popover - trigger rect and 18 of 19 computed properties, the popover at 322px anchored bottom-end +8px, the glass surface, the 2px close icon, the search-field focus entry and the reference's NO fade on open (the Sort popup keeps its own 0.15s ease-out). Changed files: `rust/crates/front-app/src/record_index.rs` and the CSS `rust/crates/front-app/assets/{parity-cells.css,record-filters.css,style.css}`. Proof: 5 pins with 4 flips (each rc 101 on a distinct failing test, restore rc 0, cmp-clean) and the two-sided DOM + pixel captures under `rust/parity/ui-parity-2026-12-04/`.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `227854c1`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
