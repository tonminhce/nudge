# Batch AC canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AC`. Tip under gate: `9a539f12` (origin/main was `cdce8697` when the gate started).

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3439 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines. `GATE_DONE` at 2026-12-04T08:06:19Z.

## Components folded in batch AC

- `8d19f894` rest-dispatch: the route-missing proof set (`rust/parity/rest-dispatch-2/route-missing-2026-12-04/` - before/after captures, flip-suite log, uuid nibble sweep, rule table).
- `e5867968` meta-converge: the metadata-plane capture evidence for the #310 declarations.
- `25f9d71c` auth-transport: the auth REST transport census and the stub-root audit (`rust/parity/auth-transport-2026-12-04/`).

All three are EVIDENCE-ONLY: the delta between the gate tip and the previous published tip contains 0 `.rs` files, so the compiled product under this gate is identical to the batch AB tree the harness already proved (3439 passed / 0 failed).

The only commit after the gate tip is `cdce8697`, which moves the parity token tools (`mint-port-token.py`, `nudge-token.py`, `seed-parity-fixture.py`, `api-surface-diff.py`) from the REST /auth routes onto the GraphQL `signIn` / `getAuthTokensFromLoginToken` roots - `.py` only, 0 `.rs`, and the differ's own selftest reads rc 0. It was verified live: a port instance on :3077 minted a 590-character token through the GraphQL path and `GET /auth/me` with it answered 200.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-AC measurement (65 rows / 52 groups / 4 measurement gaps, unchanged from batch AB because this batch carried no product code).
