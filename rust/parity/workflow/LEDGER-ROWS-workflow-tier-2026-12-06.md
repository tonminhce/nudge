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

**Ledger claim to publish:** the parity contract for a refused step is a `{status, error}` frame whose
user/system split comes from the code list — *not* an extensions code. Any port change that adds a
persisted `code` key would introduce a divergence rather than remove one.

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

## Evidence pointers

- `rust/parity/workflow/STATUS-2026-12-05.md` — full narrative, the retracted paragraph, the leg rcs.
- `rust/parity/workflow/ref-source/wf-run-workflow.job.js` — the run-level catch (14,611 B, `docker exec
  twenty-ref cat`, read-only).
- `rust/parity/workflow/run-carrier-legs.sh` — the runner that stamped the carrier legs.
- `rust/parity/workflow/flip-carrier-legs.py` — the five flips, **never executed**; until they run the
  carrier pins are green-but-unproven and must not be folded as verified.
