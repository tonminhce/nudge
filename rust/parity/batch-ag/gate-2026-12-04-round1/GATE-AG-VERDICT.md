# Batch AG canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `6f71bf4d`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3447 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `584ebcf4` auth-transport: the missing-token contract, plane-scoped - `AuthError::missing_credential(path)` answers 401 ONLY for the `/auth/**` paths, while the reference answers 403 FORBIDDEN_EXCEPTION on guarded REST and 404 on `/auth/**` (the reference has no such routes); 401 lives only in the GraphQL `extensions` envelope. Changed files: `rust/crates/server/src/auth/error.rs`, `auth/middleware.rs`, `auth/workspace_lifecycle.rs`, with the proof set under `rust/parity/auth-transport-2/` (MISSING-TOKEN-CONTRACT.md, the unauth/guarded-shape captures, the plane-shapes comparison, the auth-e2e logs and the flip proof).
- `6145f9dd` chat-surface: the #201 reference-half notes for the AI chat surface.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `6f71bf4d`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
