# #159 — MCP_TOOL execution semantics

The last workflow action type without an execution path. This directory holds the two-sided evidence
for the port's `MCP_TOOL` dispatch arm and its outbound MCP client.

The reference tree is `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0` (2.61.0 layout,
`engine/core-modules/...`). The reference server is the running Twenty 2.61.0 on
`http://127.0.0.1:3001`, read-only throughout: no mutation was ever allowed to reach a row.

## What the reference does for MCP_TOOL in THIS deployment

### Wire-measured (the reference side)

`capture-reference.py` writes `reference-mcp-159.json`. Three facts, all measured:

1. **The flag is off everywhere.** `core."featureFlag"` is the only feature-flag table in the
   deployment (`information_schema.tables` confirms `core.featureFlag` is the sole location), and it
   holds **0** rows for `IS_MCP_SERVERS_ENABLED` — 0 for the signed-in workspace
   `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2` and 0 across all 67 workspaces.
2. **There is no MCP server to call.** `core."mcpServer"` holds **0** rows.
3. **The reference refuses the MCP surface on the wire.** The `mcpServer` query answers:

   ```json
   {"errors":[{"message":"Feature flag \"IS_MCP_SERVERS_ENABLED\" is not enabled for this workspace",
     "extensions":{"code":"FORBIDDEN","userFriendlyMessage":"An error occurred."}}],
    "data":{"mcpServer":null}}
   ```

   The reference's MCP surface is `mcpServer` / `mcpServers` (queries) and `createMcpServer` /
   `deleteMcpServer` / `syncMcpServerTools` / `updateMcpServer` (mutations), all gated by
   `requiredFeatureFlags: [FeatureFlagKey.IS_MCP_SERVERS_ENABLED]`
   (`packages/twenty-server/src/engine/metadata-modules/mcp-server/mcp-server.resolver.ts:42,48`).
   The guard that refuses them is
   `packages/twenty-server/src/engine/guards/access-policy/access-policy.service.ts:61-65`, which
   throws `Feature flag "<key>" is not enabled for this workspace`.

### Source-derived (the reference side — NOT wire-measured)

The reference's workflow **executor** surface is not served on this deployment: the authenticated
`__schema` answers 299 mutations, and none of them is a workflow run or step operation (the only
`workflow`-named operations are `prepareGettingStartedWorkflow` and
`gettingStartedWorkflowPreviews`). Producing a wire answer for a refused MCP_TOOL *step* would mean
creating and running a workflow on the reference, which the read-only rule forbids. So the step-level
contract below is anchored to the reference's source, with the file:line for each claim.

| Leg | Reference source | Claim |
| --- | --- | --- |
| The gate | `packages/twenty-server/src/modules/workflow/workflow-executor/workspace-services/workflow-executor.workspace-service.ts:391-411` | `assertActionTypeEnabled` reads `WORKFLOW_ACTION_FEATURE_FLAGS[type]`; for `MCP_TOOL` that is `IS_MCP_SERVERS_ENABLED` (`packages/twenty-shared/src/workflow/constants/WorkflowActionFeatureFlags.ts:9`). With the flag off it throws `WorkflowStepExecutorException("WorkflowActionType 'MCP_TOOL' is not enabled", INVALID_STEP_TYPE)`. |
| The refusal is a user error | `packages/twenty-server/src/modules/workflow/workflow-executor/utils/is-user-facing-workflow-executor-error.util.ts:15-20,34-37` | `INVALID_STEP_TYPE` is in `USER_FACING_STEP_EXECUTOR_EXCEPTION_CODES`, so `isUserError` is `true`. |
| The step result | `workflow-executor.workspace-service.ts:632-652` (the catch) and `:485-517` (the status mapping) | the catch returns `{ error: error.message, isUserError: true }`; with no `result` and no `wait` the step info is `{ status: FAILED, error }`. |
| No retry | `workflow-executor.workspace-service.ts:188-206` | the run retries only when `isDefined(actionOutput.error) && !actionOutput.isUserError`, so a user error stops the run. |
| The server lookup | `packages/twenty-server/src/modules/workflow/workflow-executor/workflow-actions/mcp-tool/services/mcp-tool-call.service.ts:21-65` | `server_not_found` → `MCP server with id {id} not found`; `server_inactive` → `MCP server {label} is inactive`; `tool_not_found` → `MCP server {label} no longer offers the tool {toolName}`. Each is raised as `INVALID_STEP_INPUT`, i.e. a user error. |
| The tool input | `mcp-tool-call.service.ts:67-102` and `.../utils/remove-null-tool-arguments.util.ts:15-56` | null arguments are dropped unless the tool schema requires them; a `toolInput` that does not resolve to an object is `Tool input of {toolName} must resolve to an object`, also `INVALID_STEP_INPUT`. |
| The call | `packages/twenty-server/src/engine/metadata-modules/mcp-server/services/mcp-server-tool-call.service.ts:40-105` and `.../utils/from-call-tool-result-to-tool-output.util.ts:33-63` | the JSON-RPC method is `tools/call` with `params: { name, arguments }`; `isError` → the step error is the joined text of the `text` content items (or `The MCP server reported an error`); success → the step result is `structuredContent`, or `{ content }` with the binary payloads stripped. |
| The call failure | `mcp-server-tool-call.service.ts:77-104` | a transport failure or an `McpError` is not a user error, so the step is a system error and the run retries it. |

## The port's side

* `crates/server/src/workflow/actions/mcp_client.rs` — the MCP client: the server/tool lookup, the
  null-argument stripping, the JSON-RPC `initialize` → `notifications/initialized` → `tools/call`
  handshake over the hardened `SecureHttpClient` (`OutboundRequestSource::McpServer`), and the
  result/error mapping.
* `crates/server/src/workflow/actions/live.rs` — `run_mcp_tool` and the dispatch block that reaches
  it. The gate reads `core."featureFlag"` through the port's existing reader
  (`crate::ai::flags::is_feature_enabled`).
* `crates/server/src/workflow/actions/exec.rs` — the refusal texts, as named constants.

The port's step-result contract, and the reference source it mirrors:

| Situation | Port output | Reference |
| --- | --- | --- |
| the flag is off | `user_failure("WorkflowActionType 'MCP_TOOL' is not enabled")` | `INVALID_STEP_TYPE`, user error, step FAILED |
| the server is unknown | `user_failure("MCP server with id {id} not found")` | `INVALID_STEP_INPUT`, user error, step FAILED |
| the server is inactive | `user_failure("MCP server {label} is inactive")` | `INVALID_STEP_INPUT`, user error, step FAILED |
| the tool is gone | `user_failure("MCP server {label} no longer offers the tool {toolName}")` | `INVALID_STEP_INPUT`, user error, step FAILED |
| the tool input is not an object | `user_failure("Tool input of {toolName} must resolve to an object")` | `INVALID_STEP_INPUT`, user error, step FAILED |
| the call failed | `system_failure(error)` | not a user error, so the run retries |
| the call succeeded | `success(result)` | step SUCCESS with the tool's result |

The port's `ActionOutput::user_failure` / `system_failure` split is the same user/system split the
reference makes: `crates/server/src/workflow/runner/machine.rs:392-406` retries a step only when the
output carries an error and is **not** a user error, which is the reference's rule at
`workflow-executor.workspace-service.ts:188-206`.

## Non-vacuity

`flip.sh` cuts the MCP_TOOL dispatch block out of `live.rs` and re-runs the live pins. With the cut,
every MCP_TOOL step falls through to the build-gap arm and answers
`MCP_TOOL action execution is not available in this build`, so the pins that expect the reference's
answer go red. The logs are `flip-red-mcp-tool.log` and `flip-green-mcp-tool.log`, with the markers in
`flip-markers.txt`.

## The ledger

`sh rust/tools/measure-batch-ledger.sh`, run in this worktree with `NUDGE_BIN` pointed at this
branch's binary, moved **no** ledger row. The two runs below are the same instrument on the two tips:

| Run | Tip | Totals | Ledger row set |
| --- | --- | --- | --- |
| `ledger-branch.json` | this branch | `rows=64 apiDivergences=62 dataDerived=0 gaps=2` | 50 rows |
| `ledger-base-cdce8697.json` | `cdce8697` (the base) | `rows=64 apiDivergences=62 dataDerived=0 gaps=2` | 50 rows, **the same 50** |

The row sets are identical (0 added, 0 removed, every count equal), so the branch changes nothing
the API-surface differ can see.

That is the expected result, not a gap in the measurement: the differ scores the GraphQL and REST
surface, and the reference stores a workflow step's settings as arbitrary JSON, so there is no
`McpToolStepInput` type and no MCP_TOOL root to diverge over. MCP_TOOL execution semantics is a
step-behaviour contract, and it is pinned in the port by the six pins above rather than by a ledger
row.

The published ledger on this repo's `main` reads 65 rows / 4 gaps
(`rust/parity/backend/api-surface-diff-2026-12-04-9b93b1e9-seeded.json`). The 65 → 64 difference is
**not** this branch: measuring the base `cdce8697` with the same instrument in the same session
produced the same 64 / 2. The movement is in the `error-contentType` and `error-envelope` families —
the expired-token probe reached the expiry rejection on both sides this time, which closed two
measurement-gap markers and moved one expired-token case out of the `malformed-bearer` bucket. Both
tips moved identically, so the delta belongs to the probe's state, not to any code in this branch.

