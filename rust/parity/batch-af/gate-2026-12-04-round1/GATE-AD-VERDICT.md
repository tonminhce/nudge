# Batch AF canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AD`. Tip under gate: `c5cf35f8`.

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

- `c259c9ae` rest-dispatch: the framing family proof set (`rust/parity/rest-dispatch-2/framing-281-2026-12-04/` with its two capture scripts, the differ-shaped capture and the raw framing logs) plus the differ-window set (`rust/parity/rest-dispatch-2/differ-window-2026-12-04/`) and the lane's own seeded ledger artifact `api-surface-diff-335ebc47-framingbase-seeded.json`.
- `4943c6da` chat-surface: the #201 REFERENCE half of the AI chat surface - the capture instrument (`capture-ai-ref.mjs`), the DOM projector (`project-dom.py`), the light/dark named-selector artifacts with pixel captures of the AI settings surfaces, and the staged artifact set under `rust/parity/chat-surface-2/artifacts/`.

Both are EVIDENCE-ONLY: the `.rs` delta of this batch against the published tip is **0 files**, so the compiled product under this gate is identical to the batch AE tree the harness proved (3440 passed / 0 failed). The port half of the #201 pair is still owed - a capture against a stale binary is not evidence.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `c5cf35f8`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
