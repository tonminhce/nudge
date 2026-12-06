# CC-1 — MCP_TOOL dispatch: what is measured, what is a ceiling (2026-12-06 read)

Captured read-only from the running reference container plus the port source, while a canonical harness leg
owned port 3040 (`harness=2 gate=2` at capture). Six reference files are now parked in
`rust/parity/workflow/ref-source/`: `wf-mcp-tool.workflow-action.js`, `wf-mcp-tool-call.service.js`,
`wf-mcp-tool-step-test.service.js`, `wf-mcp-server-tool-call.service.js`, `wf-mcp-server-client.service.js`,
`wf-from-call-tool-result-to-tool-output.util.js`.

## Why the published row cannot be reproduced as written

Main's row reads: *"port returns its own `MCP_TOOL_DISABLED_MESSAGE` through the `run_mcp_tool` early-return;
the reference falls through the action factory to a `INVALID_STEP_TYPE` throw for a disabled step"*. Three parts
of that are stale:

- `MCP_TOOL_DISABLED_MESSAGE` and the `run_mcp_tool` early-return no longer exist. The refusal is
  `refuse_disabled_action` (`workflow/actions/live.rs:363`, hooked at `:1110`) and the message is the reference's
  own template `WorkflowActionType '<TYPE>' is not enabled` (`actions/exec.rs` `action_type_not_enabled_message`).
- The reference does not "fall through the factory" for a **flag-disabled** step: `assertActionTypeEnabled` throws
  first (`ref-source/wf-workflow-action.factory.js`), inside the step's try.
- The residual the lane proposed last round — "the reference carries this as a GraphQL error with
  `extensions.code = INVALID_STEP_TYPE`, needs `api-errors` + the metadata mapper" — is measured false
  (`LEDGER-ROWS-workflow-tier-2026-12-06.md` § LW-2). The step catch keeps only `error.message` and the boolean,
  so no extensions code exists on the run channel and no three-file change is owed.

## The dispatch frame, measured on both sides

| gate | reference | port | pinned |
| --- | --- | --- | --- |
| action type disabled | `assertActionTypeEnabled` throws `WorkflowActionType 'MCP_TOOL' is not enabled`, code `INVALID_STEP_TYPE`, ahead of every permission and usage check (`wf-workflow-action.factory.js`) | `refuse_disabled_action` returns the same template before the step body | `a_live_mcp_tool_step_refuses_before_the_step_body_runs`, `a_live_mcp_tool_step_refuses_when_the_workspace_flag_is_off`, `a_live_send_chat_step_refuses_when_the_workspace_flag_is_off` |
| flag default | `WORKFLOW_MCP_TOOL` default **false**; `core.featureFlag` in `twenty_ref` has no `WORKFLOW_MCP_TOOL` / `WORKFLOW_SEND_CHAT_MESSAGE` row, so the default is what runs | same split, generic over the flag key | f1/f2 flips (previous round) + fc5 this round |

## The execution tier, measured on both sides by artifact

This is the part CC-1 called a ceiling. It is largely **not** a ceiling: the reference's execution code is in the
shipped bundle, so the taxonomy is comparable from source, and the port's own client is exercised against a local
stub HTTP server (`actions/mcp_client.rs:552-600`), which needs no reference write.

| status / step | reference (file:line) | port (file:line) | equal? |
| --- | --- | --- | --- |
| server absent | `mcp-tool-call.service.js:39-42` → `MCP server with id ${id} not found`, code `INVALID_STEP_INPUT` (`mcp-tool.workflow-action.js:44-46`) | `exec.rs:3066`, `live.rs:1886` | message yes; the reference tags it `INVALID_STEP_INPUT`, the port refuses with the message + `is_user_error` |
| server inactive | `:45-48` → `MCP server ${label} is inactive` | `exec.rs:3067`, `live.rs:1922` | yes |
| tool gone | `:52-55` → `MCP server ${label} no longer offers the tool ${name}` | `exec.rs:3069`, `live.rs:1958` | yes |
| arguments not an object | `:64-71` — `removeNullToolArguments({value, schema: tool.inputSchema})` then `isPlainObject` → `Tool input of ${tool.name} must resolve to an object` | `exec.rs:3071`, `live.rs:1994`; `mcp_client.rs:145 remove_null_tool_arguments(value, Option<&Value>)` with pin `null_tool_arguments_are_dropped_but_kept_when_the_schema_requires_them` | yes — same rule, positional vs object argument |
| call failed | `from-call-tool-result-to-tool-output.util.js:44-52`: text items joined `\n`, fallback `'The MCP server reported an error'` | `mcp_client.rs:194-218`, fallback const `exec.rs:3072` | **partial — see the divergences below** |
| call succeeded | `:54-60`: `structuredContent` (`:57`) else `{content}` after binary stripping (`:43`) | `mcp_client.rs:221-224`, pins `a_successful_tool_call_prefers_the_structured_content`, `a_successful_tool_call_without_structured_content_keeps_the_content_items` | yes |
| not an MCP action | `mcp-tool.workflow-action.js:34-36` → `Step is not an MCP tool action`, `INVALID_STEP_TYPE` | `mcp_client.rs:59` same string | yes |
| transport | `mcp-server-client.service.js:113-122`: `AbortSignal.timeout`, `StreamableHTTPClientTransport(new URL(target.url))` with `requestInit.headers.Authorization = Bearer …`; `LIST_TOOLS_TIMEOUT_MS = 20_000` / `CALL_TOOL_TIMEOUT_MS = 60_000` / `SIGN_IN_PROBE_TIMEOUT_MS = 5_000` at `:34-37`; `isUnauthorizedError` on `StreamableHTTPError.code === 401` at `:38` | `mcp_client.rs:21 MCP_CALL_TIMEOUT_MS = 60_000`, `:290 call_tool` → `:304 "tools/call"`, `:368-382 request` with `accept` (`:22`) and `mcp-session-id` (`:23`); `initialize_session` at `:328` | call timeout equal; SSE framing and the session-header handshake modelled both sides — **the Authorization half is not, see divergence 2** |

### Two divergences this pass actually found

1. **Error-text selection.** The reference builds the error string from the *transformed* items and keeps only
   those whose `type === 'text'` (`from-call-tool-result-to-tool-output.util.js:43` maps through
   `toContentItemWithoutBinaryPayload`, `:45-47` filters). The transform drops `text` for `image`/`audio`
   (`:20-25`) and nests it under `resource` (`:26-33`). The port reads a **top-level `text` from the raw
   response items with no type filter** (`mcp_client.rs:200-210`, `item.get("text")`). So the two agree on the
   normal cases — a `text` item contributes on both sides, and a `resource` item's text lives under
   `item.resource.text` so the port's `item.get("text")` misses it exactly as the reference's filter does — and
   diverge on an item that carries a top-level `text` alongside a non-`text` type: it lands in the port's error
   string and not in the reference's. Narrow, but it is a real selection difference and it is flip-provable
   against the port's own stub server (`mcp_client.rs:552-600`) without touching the reference. Related
   observation, stated as source not behaviour: the reference's transform has no `default` arm (`:13-41`), so an
   unrecognised `type` produces an `undefined` element in the mapped array.
2. **No connected-account / bearer tier on the port.** The reference resolves a connected account and its access
   token before every call (`mcp-server-client.service.js:68-70`
   `findConnectedAccountOrThrowIfSignInRequired` → `resolveAccessTokenOrMarkAuthFailed`), retries once with a
   refreshed token on a 401 (`:84-105`, predicate `isUnauthorizedError` at `:38`), and passes the header as
   `requestInit.headers.Authorization = \`Bearer ${accessToken}\`` (`:120-122`). When there is no account it
   emits `Connect an account for the ${mcpServer.label} MCP server before using its tools.`
   (`mcp-server-tool-call.service.js:66-73`). The port's request builder sends only `accept` (`:377`) and
   `mcp-session-id` (`:382`) — no `Authorization` — and `grep 'Connect an account'` over `rust/crates/server/src`
   is 0 hits. All 58 `connected_account` hits under `workflow/` are the calendar tier
   (`actions/live.rs:832-951`, `exec.rs:2310-2584`), none is MCP: `grep -c connected_account` on `mcp_client.rs`
   is **0**.
3. Smaller: the port has no `tools/list` tier at all (`grep 'tools/list'` over `rust/crates/server/src` = 0 hits;
   it speaks only `tools/call` at `:304`) — its tool list comes from stored metadata, which is why the
   reference's `LIST_TOOLS_TIMEOUT_MS = 20_000` has no port counterpart. That belongs with the `McpServerTool`
   object-type row (CC-19), not here.

The port's own client is not untested: `mcp_client.rs:428 mod tests` drives it against
`spawn_stub_mcp_server()` (`:552-600`), a `TcpListener` on port 0 that answers `initialize` with a
`mcp-session-id` (`:591`) and `tools/call` (`:593`), and the legs assert the wire body contains `"tools/call"`
(`:715`). **No reference write is needed to exercise the port side of this tier** — which is why the taxonomy
above is a measurement rather than a guess.

The reference gates the MCP server against the **running workflow's application** in two places, and the port has
no analogue in either: `mcp-tool.workflow-action.js:49-56`
(`assertRunApplicationCanTriggerStepTargetOrThrow` with `targetLabel: \`MCP server "${mcpServer.label}"\``) and
the step-test service, which words the same rule as
`MCP server "…", belongs to another application than "…", so this workflow cannot use it`
(`mcp-tool-step-test.service.js:67`, code `INVALID_REQUEST`). The same file shows a confirmation gate the run path
does not have — `Tool ${toolName} may change data and the test was not confirmed` (`:75`) — which belongs to the
dry-run tier (`no-dryrun-proof.json`), not to CC-1.

Non-divergences worth naming so nobody re-files them: the reference's `message: MCP tool ${toolName} failed /
executed` (`from-call-tool-result-to-tool-output.util.js:50,56`) is discarded by the caller
(`mcp-tool.workflow-action.js:63-74` returns only `error` or `result`), so its absence in the port is not
observable on the run channel.

## What is genuinely a ceiling

Only the reference's **live** execution: making `twenty-ref` actually dispatch a tool call needs three writes to
the read-only host — a `core.featureFlag` row flipping `WORKFLOW_MCP_TOOL`, an `mcpServer` row whose URL points at
an endpoint I control, and (for the auth tier) a `connectedAccount`. There is no read-only path: the bundle has a
step-test service (`wf-mcp-tool-step-test.service.js`) but no `testStep` route in the shipped dist, and the
995-root probe in `rust/parity/workflow/no-dryrun-proof.json` shows no dry-run/test/execute renders a step.

## Ledger row

The replacement CC-1 row lives in exactly one place:
`rust/parity/workflow/LEDGER-ROWS-workflow-tier-2026-12-06.md` § CC-1. This file is the evidence behind it; do
not copy the row text here or the two will drift when a capture is re-taken.

## How to reproduce every line above without a build

```bash
B=/app/packages/twenty-server/dist
docker exec twenty-ref sed -n '30,90p' \
  "$B/modules/workflow/workflow-executor/workflow-actions/mcp-tool/services/mcp-tool-call.service.js"
docker exec twenty-ref sed -n '13,61p' \
  "$B/engine/metadata-modules/mcp-server/utils/from-call-tool-result-to-tool-output.util.js"
docker exec twenty-ref sed -n '34,122p' \
  "$B/engine/metadata-modules/mcp-server/services/mcp-server-client.service.js"
grep -rn 'Connect an account\|tools/list' rust/crates/server/src          # both 0 hits
grep -rn 'MCP_TOOL_SERVER_INACTIVE_MESSAGE\|no longer offers' rust/crates/server/src/workflow/actions
grep -c connected_account rust/crates/server/src/workflow/actions/mcp_client.rs   # 0
```

Bundle paths are the ones captured on `twenty-ref` on 2026-12-06; if a `sed` prints nothing the layout moved —
`docker exec twenty-ref sh -c 'find /app/packages/twenty-server/dist -name "mcp-tool-call.service.js"'`.
