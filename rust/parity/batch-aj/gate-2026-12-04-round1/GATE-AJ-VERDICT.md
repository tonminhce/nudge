# Batch AJ canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `da3c6f82`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3457 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `6047d0f1` core-introspection: the core-plane operator contract - the reference's allowed operators per field type (UUID 8, TEXT 12, DATE_TIME 12 with gtField/gteField/ltField/lteField, TS_VECTOR 3), the port's writers at `rust/crates/server/src/query/filter/model.rs`, and the two-sided captures under `rust/parity/operator-message-290-2026-12-04/`. The port accepted `is: "nope"` where the reference rejects it.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `da3c6f82`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
