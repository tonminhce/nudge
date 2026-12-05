# Definition-surface measurement — 2026-12-05 (coordinator block items 1-3)

Everything reference-side here is **SELECT-only against `twenty_ref`** or read from a tracked
introspection capture. Nothing was written to the reference. Port-side live numbers come from the
coverage-census captures, which were taken against a booted port, and each row names its source.

## 1. Column shape — measured equal, live two-sided

| table | ref cols | port cols | only in ref | only in port | field-level diffs |
| --- | --- | --- | --- | --- | --- |
| `core.workflow` | 14 | 14 | — | — | 0 of 14 |
| `core.workflowVersion` | 13 | 13 | — | — | **0 of 13** |

- `core.workflowTrigger` and `core.workflowStage` **do not exist on either side**. Triggers live in
  `core.workflowVersion."triggers"` (a jsonb column), so there is no trigger table to diff.
- Correction to the coordinator's number: `core.workflow` measures **14** columns on both sides
  (`information_schema.columns`, `table_schema='core'`), not 15. The 15-column reading is one too many.
- The 13 `workflowVersion` columns: `applicationId, coreWorkflowId, createdAt, id, isSystemSideEffect,
  status, steps, triggers, universalIdentifier, updatedAt, workflowId, workspaceId,
  workspaceWorkflowVersionId`.

## 2. Row counts — and why the stored rows are NOT a parity measurement

| side | `core.workflow` | `core.workflowVersion` |
| --- | --- | --- |
| `twenty_ref` | 2 | 2 |
| `nudge_ui_parity` | 78 | 66 |

A naive field-for-field diff of the stored `steps` arrays reports a large divergence, and it is
**wrong**:

- reference steps carry `__typename, id, name, type, valid, nextStepIds, settings{input, outputSchema,
  errorHandlingOptions}` on all 12 steps;
- the port's 66 version rows expose only `{id, type}` with types `WAIT`×6 and no-type×8.

Those port rows are **harness/parity residue, not product output**. Measured:
`rust/tools/seed-parity-fixture.py` contains **no** `workflowVersion` write, and the only `WAIT`
literal in the whole workflow tree is the test fixture at
`rust/crates/server/src/workflow/wake.rs:666` (`json!([{ "id": "step-1", "type": "WAIT" }])`).
So the comparison is "residue written by tests" vs "definitions authored by the reference UI", which
is not a product claim. The valid measurement is the port's **validator** run over the reference's
own bytes, below.

## 3. The reference's authored definitions, run through the port

Fixture: `ref-workflowVersion-2026-12-05.json` (32,519 bytes, captured read-only, 2 versions, 12 steps).

- Step types the reference actually authors: CODE 3, CREATE_RECORD 3, UPDATE_RECORD 2, FILTER 1,
  FIND_RECORDS 1, FORM 1, IF_ELSE 1 = 12. Every one is inside the port's accepted set
  (`actions/settings.rs:27 WORKFLOW_ACTION_TYPE_NAMES: [&str; 23]`).
- `validate_steps_params()` (actions/settings.rs:305) over the reference's verbatim step array returns
  **0 issues**. The port accepts the reference's own authored definitions, including the `__typename`
  keys the reference stores, because the strict `known` rules apply inside `settings.input`
  (`check_input_object` → `check_branch(sink, settings, "input", …)` at settings.rs:1113-1122), not to
  the step envelope.
- Template inventory harvested from the reference rows: **23 occurrences, 17 distinct paths**, all plain
  dotted paths (no helper syntax), depths 2/4/5, split **14 step-output-rooted + 3 trigger-rooted**,
  over **8 distinct roots**.
- Structural property of the reference's definitions: **0 unbacked roots** (every root is a step id in
  the same version, or `trigger`) and **0 forward references** (no template addresses a step that
  appears later in the version). That is exactly the address space the port's `run_context`
  (`actions/exec.rs:87-98`) produces, because it keys `context[step_id] = step result` and only for
  steps that have a result.

### Pins added (both in my ownership)

| pin | file:line | legs |
| --- | --- | --- |
| `the_port_accepts_the_step_definitions_the_reference_ships` | `rust/crates/server/src/workflow/filter.rs` (tests) | step types ⊂ accepted set, 0 unbacked roots, `validate_steps_params` = 0 issues |
| `the_reference_shipped_templates_resolve_through_the_run_context_seam` | same module | context keyed by the reference's roots, 0 forward refs, all 17 paths resolve whole **and** inside surrounding text, no unresolved token left in any real `settings.input`, absent root → null |

Green: `test result: ok. 4 passed; 0 failed` for `workflow::filter::tests::the_*`.

### Flip proof — each pin bites (log `/tmp/wf-def-flip.log`)

| flip | edit | rc | verdict | failing test |
| --- | --- | --- | --- | --- |
| A | `exec.rs:94` keys the context `steps.<id>` instead of `<id>` | `101` | `test result: FAILED. 0 passed; 1 failed` | `the_reference_shipped_templates_resolve_through_the_run_context_seam` — "the run context does not key the reference's template root 0715b6cd-…" |
| restore A | — | `0` | `1 passed; 0 failed` | — |
| B | `settings.rs:41` `"FORM"` → `"FORMX"` (array length kept at 23) | `101` | `test result: FAILED. 0 passed; 1 failed` | `the_port_accepts_the_step_definitions_the_reference_ships` — "the reference authors step types the port does not know" |
| restore B | `git diff --numstat` empty | `0` | `4 passed; 0 failed` | — |

Both restores are byte-identical to the committed files.

**What this closes:** the *definition half* of the Handlebars ceiling is measured two-sided — real
reference templates, real reference step payloads, port behaviour. **What stays a ceiling:** a live
render of an actual run. The reference has 63 `workflowRun` tables and **0 rows**, and none of its 995
roots is a dry-run/test/execute render, so there is still no reference output to compare a executed
step's variables against.

## 4. MCP_TOOL — the definition surface, measured

| surface | reference | port | verdict |
| --- | --- | --- | --- |
| `McpServer` object fields | 13: id, name, label, url, connectionProviderId, signInScope, isActive, tools, toolsSyncedAt, toolsSyncError, applicationId, createdAt, updatedAt | 13, identical set | **equal** |
| `McpServerTool` object type | present, 4 fields: `name`, `description`, `inputSchema`, `annotations` | `__type(name:"McpServerTool")` = **null** | **port-only gap** |
| `core.mcpServerTool` table | does not exist | does not exist | equal (absent both sides) |
| `core.mcpServer` rows | **0** | 8 | the reference stores no servers, so no stored tool definitions exist |
| `mcpServers` query | `FORBIDDEN` — `Feature flag "IS_MCP_SERVERS_ENABLED" is not enabled for this workspace` | returns `{"mcpServers":[]}` | different gate |
| `core.skill` rows | 16 | 2 | divergence (metadata tier) |
| `core.agent` rows | 0 | 10 | divergence (metadata tier) |

Sources: `rust/parity/backend/introspection-2026-12-03-stage1.json` (ref fields),
`rust/parity/coverage-census-2026-12-05/mcp-ai/{McpServer-shape.ref,McpServer-shape.port,McpServerTool.port,mcpServers-query.ref,mcpServers-query.port,type-presence}.json`
(live both sides).

Caution recorded so nobody re-reads this wrong: the port capture
`coverage-census-2026-12-05/backend/cc-port-schema-metadata.json` introspected only `{kind, name}`
(257 OBJECT types, **all** with 0 fields), while the reference capture introspected fields (378 OBJECT
types, all with fields). "McpServer has 0 fields on the port" from that file is a **capture artifact**,
not a divergence — the field-level equality above comes from the shape captures.

**Why MCP_TOOL execution stays a ceiling, with the owner named:** the reference declares the tool
shape only as the `McpServerTool` GraphQL object, stores no server rows, and refuses the `mcpServers`
root outright on this workspace — so there is no reference-side tool name, input schema, or output
shape to diff a live execution against. Closing it needs two changes outside `workflow/**`:
register the `McpServerTool` object type (4 reference fields) and make `McpServer.tools` resolve to
`[McpServerTool!]!` — both in `metadata/api/selection.rs`, which is meta-converge's file. The port's
**consumption** side is already reference-shaped: the step input contract requires
`{mcpServerId, toolName, toolInput}` (`actions/settings.rs:1866-1868`) and the live step reads
`server_tool.input_schema` (`actions/live.rs:409`), i.e. the port consumes `name` + `inputSchema`, the
two reference fields it needs. The port gates MCP behind the same flag the reference uses, but on the
**action type** rather than the query root: `actions/action_type.rs:118 feature_flag_key()` →
`:121 Self::McpTool => Some("IS_MCP_SERVERS_ENABLED")`.

## 5. Run-status transition map — the port's own state machine

Status labels: `runner/status.rs:6-22`, `RUN_STATUSES: [&str; 7]` = NOT_STARTED, RUNNING, COMPLETED,
FAILED, ENQUEUED, STOPPING, STOPPED — measured equal to the reference's 7-label enum.

| transition | guarded where | timestamps that move |
| --- | --- | --- |
| (create) → ENQUEUED | `repository.rs:248 create_workflow_run` (SQL `:292`) | writes `enqueuedAt` at insert |
| ENQUEUED → RUNNING, NOT_STARTED → RUNNING | `runner/machine.rs:332 start()` (`:354`), returns false for any other status | `startedAt` via `persist_workflow_run_progress` (`repository.rs:782`, SQL `:795/:802` `COALESCE("startedAt", now())`) |
| RUNNING → STOPPING | `runner/machine.rs:622 mark_stopping()` (`:633`), RUNNING only; iterator steps marked stopped | none |
| STOPPING → STOPPED | `runner/machine.rs:595 compute_run_status()` (`:601`) when `workflow_has_running_steps` is false (`state.rs:611`) | `endedAt` (`repository.rs:335` shape) |
| RUNNING → FAILED | `compute_run_status()` (`:608`) when `workflow_should_fail` (`state.rs:605`); also `machine.rs:384/:450` and `execute.rs:134/:362` for `STEP_NOT_FOUND_ERROR` | `repository.rs:324 fail_workflow_run` (SQL `:335`) sets status + `endedAt = now()` |
| RUNNING → COMPLETED | `compute_run_status()` (`:617`) when neither failing nor keep-running (`state.rs:617`) | `endedAt` |
| stale claim → ENQUEUED again | `repository.rs:433 claim_staled_workflow_runs` (SQL `:453`) sets status + **`enqueuedAt = now()`**, predicate `:353-354` on `enqueuedAt < now() - interval` **or `enqueuedAt IS NULL`** | `enqueuedAt` moves again |
| any terminal write | `runner/machine.rs:638 end_run(status, error)` is **unguarded** — it takes any status string, marks running steps FAILED, and sets or removes `state.workflowRunError` | — |

**What the reference's own data cannot witness:** all seven transitions. `twenty_ref` has 63
`workflowRun` tables and **0 rows**, so there is no observed `status` value, no observed
`enqueuedAt`/`startedAt`/`endedAt` movement, and no observed STOPPING→STOPPED sequence anywhere in the
reference. The reference-side evidence is limited to the 7-label enum (equal) and the column set
(`enqueuedAt`, `startedAt`, `endedAt` present on both). Every row in the table above is therefore
**port source-derived**, not two-sided, and must be labeled that way in any ledger row. The only way to
make it two-sided is to execute a workflow in the reference, which writes to the read-only host.
