# Batch AK canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `5ecafc61`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3467 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `720efa26` core-introspection: the 32 reference core filter types the port never published - one `CORE_FILTER_SHAPES` table driving BOTH `schema_type_specs()` (rust/crates/server/src/query/entry/graphql.rs:4886) and `sdl()` (rust/crates/server/src/query/entry/schema.rs:268), with the rule that a SCALAR spec must omit `inputFields` or it renders `[]`. Evidence under `rust/parity/core-types-32-2026-12-04/`.
- `6f361843` ui-parity: the four cell types made explicit in the cell path (output byte-identical to the reference) with one flip-proven pin per type and the cell-type census on both sides (`rust/parity/ui-parity-2026-12-04/`, including the reference and port pixel pairs and 9 flips).

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `5ecafc61`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
