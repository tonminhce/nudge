# Batch AH canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `d751cff0`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3450 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `332b690d` core-introspection: the core-plane type declarations (which close 2 of the newly measured `type-missing` rows) and the #290 operator-contract work with its two-sided captures - `rust/crates/server/src/query/entry/graphql.rs` (+566) and `query/entry/schema.rs` (+6), with the proof sets under `rust/parity/framing-311-2026-12-04/`, `rust/parity/operator-message-290-2026-12-04/` and `rust/parity/type-absent-310-2026-12-04/`.
- the three clippy fixes the first gate run caught in that code (`clippy::op_ref` twice, `clippy::result_large_err` once): the comparisons use the value directly and the form-body refusal response is boxed, so `cargo clippy -j 2 --workspace --all-targets -- -D warnings` reads 0.
- the differ's core-plane TYPE-NAME leg, which scores the reference's core types against the port's published schema instead of leaving them invisible.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `d751cff0`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
