# `McpServerTool` and the `mcpServers` feature gate

Two divergences the tier-2 AI/agents/MCP census measured in the metadata plane
(`../../coverage-census-2026-12-05/report.md:40-41`): a declared type the port does not carry, and a
list root the port answers instead of refusing.

## Capture

| file | what it holds |
| --- | --- |
| `capture-reference-mcp-frames.py` | type introspection for the MCP family, ten gate documents, one control mutation (bogus root) |
| `capture-reference-mcp-validation.py` | the `McpServerTool` kind/name/interfaces frame, six selection-error documents, the six root argument shapes |
| `ref-mcp-types.json` | `__type` field lists for `McpServerTool`, `McpServer`, `McpToolSettings` |
| `ref-mcpserver-tool-kind.json` | the full kind frame for `McpServerTool` — `OBJECT`, `interfaces: []`, four fields |
| `ref-mcp-arg-shapes.json` | the argument list of each of the six `mcp*` roots on `Query`/`Mutation` |
| `ref-mcp-validation-frames.json` | the six selection-error frames (messages verbatim) |
| `ref-mcp-gate-frames.json` | the answer for each of the ten gate documents, `data` node included |
| `ref-mcp-gate-order-frames.json` | argument-error vs feature-refusal ordering on the roots |
| `ref-capture-meta.json` | the host label, the workspace id, the token *length*, and the control probe |

Both scripts resolve the tenant through the `Host` header, are read-only, and print no credential
value. The reference's `core.featureFlag` table holds zero rows for this workspace (read-only
counted probe in `capture-reference-mcp-frames.py`), so every MCP root is measured in the
flag-off state — and the port's `ai::flags::is_feature_enabled` (`crates/server/src/ai/flags.rs:10`)
reads an absent row as `false`, so both planes start from the same condition without a seed.

## What the reference actually answers

`McpServerTool` is an `OBJECT` with four fields and no interfaces
(`ref-mcpserver-tool-kind.json`):

| field | type text |
| --- | --- |
| `name` | `String!` |
| `description` | `String` |
| `inputSchema` | `JSON!` |
| `annotations` | `JSON` |

It is reachable through `McpServer.tools`, declared `[McpServerTool!]!` (`ref-mcp-types.json`). The
type carries no `id` — probing one is what proves the type is consulted for field errors.

The gate (`ref-mcp-gate-frames.json`) refuses four roots with one sentence,
`Feature flag "IS_MCP_SERVERS_ENABLED" is not enabled for this workspace`, `extensions.code`
`FORBIDDEN`, `userFriendlyMessage` `"An error occurred."`, no `subCode`:

| root | `data` node |
| --- | --- |
| `mcpServers` (`[McpServer!]!`) | `null` |
| `deleteMcpServer` (`McpServer!`) | `null` |
| `syncMcpServerTools` (`McpServer!`) | `null` |
| `mcpServer` (`McpServer`, nullable) | `{"mcpServer": null}` |

Order (`ref-mcp-gate-order-frames.json`): a selection or argument error outranks the refusal, so the
guard sits behind validation, not in front of it. `applicationContent_mcpServers` answers a different
frame entirely (`NOT_FOUND` / `APPLICATION_NOT_FOUND`), which is why the collection root's own refusal
is the one that matters.

## What is NOT claimed

- `createMcpServer` and `updateMcpServer` are excluded from the gated set. Because validation
  outranks the guard, a probe invalid by construction (missing `label`, stray `id`) never reaches the
  guard, and a probe with a valid shape would insert a row whose only remover is the gated
  `deleteMcpServer`. Their flag state is therefore **unobservable on a read-only reference** and stays
  unclaimed rather than guessed.
- Field **order** is not pinnable across the planes: the reference reports its declaration order, the
  registry is alphabetical. Only the field set and each field's type text are asserted.
- `McpServer`'s field set, the AI/MCP root counts, `McpToolSettings` and
  `WorkflowMcpToolActionSettings` were measured equal by the same census and are untouched here.

## Port side

- Type declaration — `crates/server/src/metadata/api/selection.rs`: `McpServerTool` in `TYPE_REGISTRY`
  at `:2165`, the `McpServer.tools` child at `:2995`, the four scalar rows at `:3486`–`:3489`.
- Gate — `crates/server/src/metadata/api/service.rs`: `guard_denial_carries_null_data` (`:2395`) now
  folds the feature-gated stub roots into the null-data rule through the root's own declared type
  text; `IS_MCP_SERVERS_ENABLED` (`:2408`), `feature_flag_gated_stub_root` (`:2416`) and
  `feature_flag_denial` (`:2425`) carry the frame. The refusal is raised in `stub_root`,
  `handlers.rs:330` (function at `:322`), which is the single choke point every stub root passes.

## Pins

| pin | file:line | legs |
| --- | --- | --- |
| `the_metadata_plane_declares_mcp_server_tool_the_way_the_reference_does` | `selection.rs:16701` | the `__type` OBJECT frame, the `tools` child and its type text, the four field type texts, an undeclared name still answers `null` |
| `the_mcp_tool_selection_errors_match_the_measured_reference_frames` | `selection.rs:16756` | six documents, each against the reference's verbatim message |
| `the_mcp_roots_declare_the_probed_reference_argument_shapes` | `selection.rs:16811` | the six `mcp*` roots against `ref-mcp-arg-shapes.json` |
| `the_mcp_feature_flag_gate_covers_the_measured_roots_and_claims_no_more` | `service.rs:9617` | the `data` shape per root, `UNAUTHENTICATED` excluded, the four-member gate list, the two excluded mutations, the serialized frame |
| `the_mcp_stub_roots_answer_the_flag_gate_then_their_declared_defaults` | `service.rs:9380` | four roots refused flag-off, the same four answering their defaults once the `core.featureFlag` row exists, refusal restored when the row is deleted |

The last pin is `NUDGE_TEST_DATABASE_URL`-gated: without a live database it returns early, so its
green count only means something beside a reachable `infra-db-1`. Its own non-vacuity control is the
flag leg — an unconditional block would fail there.

## Rows this is expected to close

The census rows `McpServerTool` type-absent and `mcpServers` empty-list-instead-of-refusal
(`report.md:40-41`). Neither is one of the eighteen published `rest-route-extra` ledger rows, so the
published count does not move; the census re-measure in `../CENSUS.md` is where the change shows.
