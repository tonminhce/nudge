# Batch AP canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AF`. Tip under gate: `dcd59378`.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines, 3499 passed, 0 failed, 0 `FAILED` lines, 0 `no space left` lines.

## Components folded in batch AE

- `2409ebd0` mcp-tool: the MCP_TOOL execution semantics (#159, the last unexecuted workflow action type) - a new `rust/crates/server/src/workflow/actions/mcp_client.rs`, the dispatch arm in `workflow/actions/live.rs`, the step execution in `workflow/actions/exec.rs` and the module wiring in `workflow/actions/mod.rs`. The reference's contract was measured first: `WorkflowActionType 'MCP_TOOL' is not enabled` / INVALID_STEP_TYPE, with IS_MCP_SERVERS_ENABLED off for every workspace, and the port's `core."mcpServer"` registry (url/tools/isActive).
- `9e2be93c` core-introspection: the two unscored residuals (the filter members typed `JSON` at schema.rs:675/:937 and the cursor members typed `String` at graphql.rs:4632-4633/:5079 against the reference's `ConnectionCursor` / `NON_NULL(Cursor)`) plus the #289 and #230b work, in `rust/crates/server/src/query/entry/graphql.rs` and `query/entry/schema.rs`.
- `3fb93881` ui-parity: the frontend row work in `rust/crates/front-app/src/record_index.rs` (the #201 rows the lane owns, the drag-image behaviour and the empty-state header row).
- `714d71bf` meta-converge: the auth-root evidence set (the comparison scripts under `rust/parity/auth-roots-ac-2026-12-04/`); the auth roots themselves landed with the batch AN seam.

The `.rs` delta of this batch against the previous published tip is exactly two files: `rust/crates/server/src/auth/account_tokens.rs` and `rust/crates/front-app/src/pages/onboarding.rs`. HEAD at stamp time: `dcd59378`.

`commits.txt` lists every commit carried by this push. `chain.log` is the full leg-by-leg chain output including the `GATE_DONE` marker. `ledger-delta.txt` records the post-batch measurement.
