# Ledger rows proposed by the workflow-tier lane — 2026-12-06

These are the rows the lane wants in the parity ledger, written here rather than into
`rust/UI_PARITY.md` (the coordinator owns the ledgers) and here rather than into
`LEDGER-ROWS-2026-12-05.md` because that file belongs to the parallel session working in this same
worktree and is untracked — committing it would publish their work under my name. Fold whichever of
these you accept; each row states its own evidence class.

The classes are not decorative: **port-source-derived** means I read the port's code and nothing else,
so the row proves the port does X and says nothing about the reference. **two-sided** means I have a
reference artifact and a port artifact measured in the same round against the same contract.

## LW-1 — run-status transition map: PORT-SOURCE-DERIVED, 7 of 9 legs unwitnessable

Anchors re-verified on the pushed tip `a43a35b2` (`rust/crates/server/src/workflow/runner/machine.rs`),
not carried over from an older read:

| transition | writer | guard | reference witness? |
| --- | --- | --- | --- |
| ENQUEUED → RUNNING | `machine.rs:332 start()` → `:354` | rejects any status that is not ENQUEUED or NOT_STARTED (`:333`) | none |
| NOT_STARTED → RUNNING | same `start()`, same `:354` write | same `:333` guard | none |
| RUNNING → STOPPING | `mark_stopping()` `:622` → `:633` | requires RUNNING (`:623`) | none |
| STOPPING → STOPPED | `compute_run_status()` `:595` → `end_run` at `:601` | requires STOPPING (`:599`) | none |
| RUNNING → FAILED | `:595` → `end_run(RUN_STATUS_FAILED, WORKFLOW_RUN_FAILED_ERROR)` at `:608` | a failed step with no safe-fail | none |
| RUNNING → COMPLETED | `:595` → `end_run(RUN_STATUS_COMPLETED, None)` at `:617` | every terminal step reached | none |
| any → any (forced) | `end_run()` `:638` | **unguarded** — the only writer that does not check the current status | none |
| enum labels | `status.rs:6-22` | 7 labels | **two-sided: 7 == 7, same order** |
| `enqueuedAt` / `startedAt` / `endedAt` | `repository.rs:248` (enqueue), `:782` (progress, COALESCE), `:324` (fail) | — | **two-sided: same three timestamp columns** |

`claim_staled_workflow_runs` (`repository.rs:433`) is the one place `enqueuedAt` moves *after* the run
exists, which is why a recovery test cannot treat that column as immutable.

**Why the seven rows must not be read as parity.** The reference has run *tables* but no run *history*:
63 `workflowRun` tables in `twenty_ref`, 0 rows in every one of them (measured SELECT-only). Nothing in
the reference's data can witness a transition, so each of those seven is an assertion about my code. If
the reference later refuses a transition the port allows, none of these rows would have caught it.

**What would close them.** Either a reference run that actually executed (a write to the read-only host,
declined) or a decision to treat the port's machine as canonical and demote the row to a design note.

## LW-2 — INVALID_STEP_TYPE: the reference emits no extensions code (premise correction)

The published CC-1/CC-2 framing said the reference surfaces `extensions.code = INVALID_STEP_TYPE` on the
run path. Measured false, and the correction is the row. Both channels, from the shipped bundle
(`rust/parity/workflow/ref-source/`):

- **Enabled guard** — throw at `wf-workflow-executor.workspace-service.js:290` with code
  `INVALID_STEP_TYPE`, *called from inside* the step try opened at `:424`; the catch at `:450` keeps only
  `error.message` and the boolean `isUserError` (`:451`, `:466-469`); `processStepExecutionResult` persists
  `{status: FAILED, error}` (`:366-370`). The code survives only as
  `isUserFacingWorkflowExecutorError`'s membership test over exactly four codes
  (`wf-is-user-facing-workflow-executor-error.util.js:16-19`, matched at `:34`).
- **Unknown type** — `workflowActionFactory.get(step.type)` at `:414` is *before* that try, the factory
  throws at `wf-workflow-action.factory.js:96`, so the step catch is skipped and
  `wf-run-workflow.job.js:70` fails the **run**: `endWorkflowRun({status: FAILED, error: error.message,
  isSystemError: true})` at `:74-79`, rethrow at `:81`.

Port side: `ActionOutput` (`workflow/runner/machine.rs:60-72`) has no `code` field at all, so no code ever
exists in memory; `user_failure` (`:82`) and `system_failure` (`:90`) hard-code the boolean instead of
deriving it.

**Correction as of the carrier (`b9509f7e` onward):** that last sentence is now stale on this branch.
`ActionOutput` gained `pub code: Option<WorkflowStepExecutorErrorCode>` at `machine.rs:64` and a
`refused(error, code)` constructor at `:99`, and the MCP/send-chat refusals assert it
(`actions/live.rs`, pins added 2026-12-06). This does **not** change the verdict above — the code is
carried into the step output for the port's own dispatch classification and is still not serialised onto
the run frame, which is what the reference does not emit either. Read LW-2 as "no extensions code reaches
the run channel on either side", not "the port has no code field".

**Ledger claim to publish:** the parity contract for a refused step is a `{status, error}` frame whose
user/system split comes from the code list — *not* an extensions code. Any port change that adds a
persisted `code` key to the run frame would introduce a divergence rather than remove one.

## LW-3 — unknown-type placement and message: TWO-SIDED DIVERGENCE, still open

| aspect | reference | port (`57e1ac00` / `a43a35b2`) |
| --- | --- | --- |
| failure scope | run-level FAILED, `isSystemError: true` (`wf-run-workflow.job.js:74-79`) | step-level FAILED, run continues (`actions/live.rs:1107`) |
| step status | never written — the throw precedes the RUNNING write (`workspace-service.js:414` vs `:415-423`) | RUNNING is written and persisted before the refusal (`runner/execute.rs:331` → `:332` write → `:334` `run_step`) |
| message | ``Workflow step executor not found for step type '<type>'`` (`wf-workflow-action.factory.js:96`) | `"Step has no action type"` — port-invented, 1 site in `live.rs` + **9 in `actions/exec.rs`** |

Message wording is fixed on the lane's working tree. The placement divergence is **not** fixed: closing it
means reordering dispatch so an unknown type fails the run and skips the RUNNING write, which changes
run-level outcomes and every downstream retry classification. That needs a decision, not a quiet patch.

## LW-4 — routed, owned elsewhere

- `McpServerTool` object type (4 fields: `name, description, inputSchema, annotations`) and
  `McpServer.tools → [McpServerTool!]!`: absent on the port (`__type` = null), present on the reference.
  Registration lives in `metadata/api/selection.rs` → **meta-converge**.
- `core.skill` ref 16 vs port 2, `core.agent` ref 0 vs port 10: metadata surface, not `workflow/**` →
  **coordinator files these**.

## LW-5 — `core.skill` / `core.agent` / `core.mcpServer`: the DB shape is EQUAL, the rows are not product output

Re-measured by me 2026-12-05T18:5xZ, SELECT-only on both databases, because the row as briefed
("skill ref 16 vs port 2", "agent ref 0 vs port 10") reads like a schema divergence and is not one.

| table | columns ref / port | column-name diff | ref rows | port rows | port distinct workspaces |
| --- | --- | --- | --- | --- | --- |
| `core.skill` | 14 / 14 | **none** | 16 | 2 | 2 |
| `core.agent` | 23 / 23 | **none** | **0** | 10 | 8 |
| `core.mcpServer` | 14 / 14 | **none** | **0** | 70 | **70** |

The origin of each side's rows is measurable, and it disqualifies a naive row-count claim:

- The reference's 16 `skill` rows all live in **one** workspace
  (`00162a10-daa0-485a-953d-9b4fdc26883c`, the same one that owns the 2 authored `workflowVersion` rows)
  and all carry `createdAt` on **2026-11-26** — one authored/demonstration batch, not product emission.
- The port's 70 `mcpServer` rows sit in **70 distinct** `workspaceId` values — exactly one per workspace,
  which is the signature of workspace provisioning in the test path, not of a user creating servers. It is
  the same residue family as `core.workflowVersion`'s 220 rows / 201 workspaces
  (`definitions/seed-payload-2026-12-06.md`).
- The reference has **0** `agent` and **0** `mcpServer` rows, so there is nothing on that side to compare a
  port row against. A "port has 10 agents the reference lacks" row asserts a fixture difference.

**What the row should say instead:** parity for these three tables is at the **shape** level (14/23/14
columns, identical names, both sides), and the only real surface gap is the GraphQL object type —
`McpServerTool` and the skill/agent object registration — which lives in `metadata/api/selection.rs`
(**meta-converge owns it**, LW-4). Closing a skill/agent row needs a *seeded, comparable* fixture on both
sides (same workspace, same count) or it will keep flipping every batch as the harness writes more rows.

## TR-1 — trigger kinds: 4 == 4, equal sets, not introspection-scoreable

| field | value |
| --- | --- |
| reference anchor | `/app/packages/twenty-server/dist/modules/workflow/workflow-trigger/types/workflow-trigger.type.js` (TS string enum, 4 members) + the switch arms at `.../workflow-builder/workflow-schema/workflow-schema.workspace-service.js:45,52,63,128` |
| port anchor | `rust/crates/server/src/workflow/trigger.rs:117-122` (variants) and `:125-133` (the wire spellings `parse` accepts); read at `workflow/repository.rs:113-116` |
| measured set, both sides | `DATABASE_EVENT`, `MANUAL`, `CRON`, `WEBHOOK` — byte-equal strings, no side-only member |
| storage class | jsonb `"type"` inside `core.workflowVersion."triggers"` array elements — **no `workflowTrigger` table, no pg_enum** (0 rows from `information_schema.tables where table_name ilike '%trigger%'` outside `pg_catalog`) |
| evidence class | two-sided by artifact (reference bundle file + port source file); **not** two-sided by API surface |
| instrument note | `WorkflowTriggerType` is not a GraphQL enum on either side (`registerEnumType` absent in the ref file; the port references the type only inside `workflow/`), so an api-surface diff cannot open or close this row. Do not score it from `__schema`. |
| data caveat | the reference holds 2 `workflowVersion` rows exercising only `MANUAL` and `DATABASE_EVENT`; a SELECT-based count reads 2, the bundle reads 4. The 4 is the contract; the 2 is fixture sparsity. |

Artifact: `rust/parity/workflow/definitions/trigger-kinds-2026-12-06.md` (verbatim enum text, the SQL
probes and their readings, the jsonb sample).

## CC-1 — MCP_TOOL dispatch: CLOSED for the frame and the status taxonomy, one narrow live ceiling

The published row framed CC-1 as "port returns its own `MCP_TOOL_DISABLED_MESSAGE` through the `run_mcp_tool`
early-return; the reference falls through the action factory to an `INVALID_STEP_TYPE` throw". All three
elements of that text are stale, and the execution tier the row called a ceiling turned out to be in the
shipped reference bundle — so it is measurable by artifact, no reference write needed. Full table in
`definitions/mcp-execution-2026-12-06.md`; the row itself:

| field | value |
| --- | --- |
| disabled-flag frame | reference `assertActionTypeEnabled` → `WorkflowActionType 'MCP_TOOL' is not enabled`, code `INVALID_STEP_TYPE`, ahead of every permission/usage check (`ref-source/wf-workflow-action.factory.js`); port `refuse_disabled_action` (`actions/live.rs:363`, called at `:1110`) emits the same template |
| status taxonomy | reference five statuses (`ref-source/wf-mcp-tool-call.service.js:39-87`) ↔ port `exec.rs:3066-3072` — `server_not_found`, `server_inactive`, `tool_not_found`, `invalid_arguments`, plus the reported-error fallback and the `Step is not an MCP tool action` guard (`mcp_client.rs:59` == bundle `mcp-tool.workflow-action.js:34-36`). Messages match; the port pins each one live (`live.rs:1886/1922/1958/1994`) |
| result mapping | reference `fromCallToolResultToToolOutput` (`ref-source/wf-from-call-tool-result-to-tool-output.util.js:42-61`) ↔ port `from_call_tool_result` (`mcp_client.rs:194-224`): newline join, `structuredContent` preferred over `{content}` (`:57` vs `:221`), binary payloads stripped (`:43` vs `:229`), fallback const `exec.rs:3072`; call timeout `60_000` both sides (bundle `mcp-server-client.service.js:35,54` vs `mcp_client.rs:21`) |
| null-argument rule | reference `removeNullToolArguments({value, schema})` (`mcp-tool-call.service.js:64-67`) ↔ port `remove_null_tool_arguments(value, Option<&Value>)` (`mcp_client.rs:145`), incl. the "required schema still keeps null" leg — same rule, positional vs object argument |
| two real divergences (open, in-lane) | (a) error-text selection: the port takes a top-level `text` from any RAW content item (`mcp_client.rs:200-210`), the reference filters `type === 'text'` over the transformed items (`from-call-tool-result-to-tool-output.util.js:43-47`) - they agree for `text` and for `resource` (whose text is nested under `item.resource`), and differ only for a non-`text` item carrying a top-level `text`; (b) the port has no connected-account/bearer tier — `Connect an account for the "<label>" MCP server before using its tools.` (bundle `mcp-server-tool-call.service.js:66-73`) has **0** matches in `rust/crates/server/src`, `grep -c connected_account` on `mcp_client.rs` is **0**, and the request builder sends only `accept` (`:377`) + `mcp-session-id` (`:382`) where the bundle sends `Authorization: Bearer` (`mcp-server-client.service.js:120-122`) with a 401 refresh retry (`:38,84-105`) |
| CEILING | reference-side **live** dispatch. Needs three writes to the read-only host: a `core.featureFlag` `WORKFLOW_MCP_TOOL` row, an `mcpServer` row pointing at a controllable endpoint, and a `connectedAccount` for the auth tier. No read-only path exists — the bundle has a step-test service but no `testStep` route in dist, and `rust/parity/workflow/no-dryrun-proof.json` (995 ref roots) shows nothing that renders a step |
| evidence class | two-sided by artifact for the frame, taxonomy and result mapping; port-side verified against a local stub MCP server (`mcp_client.rs:428,552-600`), which is why no reference write was needed |
| what closes the residue | divergence (a) is a small in-lane code fix plus a stub-server leg. Divergence (b) is a design decision (does the port resolve MCP auth at all?) and should be filed as its own row, not folded into CC-1 |
| not a divergence | the bundle's `message: MCP tool ${toolName} failed / executed` (`from-call-tool-result-to-tool-output.util.js:50,56`) is discarded by its caller (`mcp-tool.workflow-action.js:63-74` returns only `error` or `result`), so its absence in the port is unobservable on the run channel — do not file it |

## Evidence pointers

- `rust/parity/workflow/STATUS-2026-12-05.md` — full narrative, the retracted paragraph, the leg rcs.
- `rust/parity/workflow/definitions/mcp-execution-2026-12-06.md` — the CC-1 evidence: the six-row two-sided
  comparison, the three divergences with their anchors, the ceiling statement, and a copy-pasteable
  `docker exec twenty-ref sed …` reproduction block that needs no build.
- `rust/parity/workflow/definitions/trigger-kinds-2026-12-06.md` — TR-1 evidence, now with the five-command
  reproduction and the explanation of why a `pg_enum` / `%trigger%` / `__schema` probe reads empty **by
  construction** on the reference.
- `rust/parity/workflow/HARNESS-STAMP-PROPOSAL-2026-12-06.md` — coordinator-owned file, so the instrument
  follow-up is a patch shape plus a proof plan here rather than an edit in `rust/tools/`.
- `rust/parity/workflow/ref-source/` — six new MCP-tier bundle captures: `wf-mcp-tool.workflow-action.js`,
  `wf-mcp-tool-call.service.js`, `wf-mcp-tool-step-test.service.js`, `wf-mcp-server-tool-call.service.js`,
  `wf-mcp-server-client.service.js`, `wf-from-call-tool-result-to-tool-output.util.js` (all `docker exec
  twenty-ref cat`, read-only, no reference write).
- `rust/parity/workflow/ref-source/wf-run-workflow.job.js` — the run-level catch (14,611 B, `docker exec
  twenty-ref cat`, read-only).
- `rust/parity/workflow/run-carrier-legs.sh` — the runner that stamped the carrier legs.
- `rust/parity/workflow/flip-carrier-legs.py` — the five flips, **never executed**; until they run the
  carrier pins are green-but-unproven and must not be folded as verified.
