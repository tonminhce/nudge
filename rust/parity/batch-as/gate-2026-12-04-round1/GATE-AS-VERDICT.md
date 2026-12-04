# Batch AS canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `7f755c29`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3518 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- meta-converge `ddb66989`: the auth GraphQL roots wired against the visibility grant, plus the metadata-plane error-family work (`metadata/api.rs`, `metadata/api/{handlers.rs,operation_kind.rs,service.rs}`, `routes/json_charset.rs`).
- auth-transport `4602f604`: the auth transport move - the port's frontend onto the GraphQL auth roots (front-app/src/{auth.rs,pages/onboarding.rs}) and the REST /auth registrations dropped from server/src/auth/account_tokens.rs, which is what closes the 35 `route-extra` rows.
- ui-parity `de77c0a9`: the settings-tab addressing back-verified against the reference (hash addressing + data-active + data-page-surface="main") in front-app/src/settings.rs.
- chat-surface `4c54d613`: the composer work in front-app/src/pages/chat.rs.

The .rs delta of this batch against the published tip: rust/crates/front-app/src/auth.rs rust/crates/front-app/src/pages/chat.rs rust/crates/front-app/src/pages/onboarding.rs rust/crates/front-app/src/settings.rs rust/crates/server/src/auth/account_tokens.rs rust/crates/server/src/metadata/api.rs rust/crates/server/src/metadata/api/handlers.rs rust/crates/server/src/metadata/api/operation_kind.rs rust/crates/server/src/metadata/api/service.rs rust/crates/server/src/routes/json_charset.rs

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `7f755c29`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
