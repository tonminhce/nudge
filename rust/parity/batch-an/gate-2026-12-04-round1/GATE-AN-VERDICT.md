# Batch AN canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `267c6f3f`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3478 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `417101bc` meta-converge: the content-type seam - `mark_bare_content_type` in the credential rejection, honoured by `rust/crates/server/src/routes/json_charset.rs`, so the reference's BARE `application/json` for a rejected credential survives while every validation error keeps `application/json; charset=utf-8` (MATCH_CONTENTTYPE 13/13, ENVELOPE_DRIFT=0, 21 flips RC=101, module suite 365/0). Evidence under `rust/parity/metadata-op-extra-aa-2026-12-04/` and the auth-roots comparison scripts.
- `32ec6c0d` rest-dispatch: the #294 evidence set.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `267c6f3f`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
