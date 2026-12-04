# Batch AD canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AD`. Tip under gate: `2f525e23`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3440 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AD

- `9ee73826` auth-transport: the invite-hash transport moved onto the metadata plane and its REST pair dropped (`rust/crates/server/src/auth/account_tokens.rs`, `rust/crates/front-app/src/pages/onboarding.rs`), plus the two-sided invite probe under `rust/parity/auth-transport-2/` and new `meta_post` legs in `rust/tools/auth-e2e.sh`. The differ's route census now lists `/auth/workspace-from-invite-hash` and `/auth/workspace-invite-hash-valid` as removed (`rust/tools/build-rest-route-artifact.py`).

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `2f525e23`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
