# Batch AE canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AD`. Tip under gate: `e727ad73`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3440 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

--- the AE components
- `dcfba5c7` auth-transport: the invite-hash pin flip proof (`rust/parity/auth-transport-2/FLIP-PROOF.md`) - the server pin re-inserting the deleted route reads rc 101, the frontend pin re-adding the REST constant reads rc 101, both restore to rc 0 with `TREE_DIRTY=0`.
- `fa916569` auth-transport: the invite-route capture and the metadata-root handoff (`rust/parity/auth-transport-2/INVITE-ROUTE-CAPTURE.md`, `METADATA-ROOT-HANDOFF.md`, the reference root shapes and signatures, and the lane's own seeded ledger artifact `api-surface-diff-2026-12-04-e6fe9923-auth-transport.json`).
- `96b01509` rest-dispatch: the export-envelope proof set (`rust/parity/rest-dispatch-2/export-252-2026-12-04/`, with its flip script `scripts/flip-252.sh`) and the lane's seeded ledger artifact.

All three are EVIDENCE-ONLY: the `.rs` delta of this batch against the published tip is **0 files**, so the compiled product under this gate is identical to the batch AD tree the harness already proved (3440 passed / 0 failed).

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `e727ad73`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
