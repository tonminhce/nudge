# Batch AC canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AB`. Tip under gate: `9a539f12` (origin/main was `cdce8697` when the gate started).

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3439 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AC

-  rest-dispatch: the route-missing proof set ( - before/after captures, flip-suite log, uuid nibble sweep, rule table).
-  meta-converge: the metadata-plane capture evidence for the #310 declarations.
-  auth-transport: the auth REST transport census and the stub-root audit ().

All three are EVIDENCE-ONLY: the delta against the gate tip contains 0  files, so the compiled product under this gate is identical to the batch AB tree the harness already proved (3439 passed / 0 failed). The only commit after the gate tip is , which moves the parity token tools (mint-port-token.py, nudge-token.py, seed-parity-fixture.py, api-surface-diff.py) from the REST /auth routes onto the GraphQL signIn / getAuthTokensFromLoginToken roots - .py only, 0 .rs, and the differ selftest reads rc 0. HEAD at stamp time: cdce8697.

Both merges were checked with `git merge-tree --write-tree` before folding: rc 0 / 0 CONFLICT, and each delta touches only its owning lane's file.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker.
