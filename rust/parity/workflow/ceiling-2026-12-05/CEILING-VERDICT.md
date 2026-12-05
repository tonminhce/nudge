# The three workflow ceilings — measured verdict, 2026-12-05

Read-only throughout: `twenty_ref` was queried with SELECT only (census script and its output are in this
directory), and `http://127.0.0.1:3001` was never asked to render or execute anything.

## The route the brief proposed has no data behind it

The suggestion was: *measure the reference's step shape from a real workflow run's stored output*. Measured
against `twenty_ref` (`ref-run-census.py`, output `ref-run-census.txt`):

```
run_tables=63
TOTALS runs=0 with_step_logs=0 with_state=0 completed=0
```

63 per-workspace `workflowRun` tables exist and **not one of them has a row**, so there is no persisted
`state` / `stepLogs` to read a resolved step out of. The reference does hold workflow *definitions*
(`core.workflow` = 2 rows, `core.workflowVersion` = 2 rows), just no executions. The run table columns that
would carry the shape are there and typed (`state jsonb`, `stepLogs jsonb`, `status USER-DEFINED`), so the
ceiling is **data absence, not schema absence** — producing the row requires executing a workflow on the
reference, which writes to `twenty_ref`, which the brief forbids.

## The port half DOES have an evaluate-without-executing path

The engine already resolves a step's variables in a pure function that never runs the action:

- `rust/crates/server/src/workflow/actions/exec.rs:87` `pub fn run_context(machine: &RunMachine) -> Value`
  builds the same `{ "<stepId>": <result> }` context twenty hands to `resolveInput`.
- `rust/crates/server/src/workflow/actions/exec.rs:100`
  `pub fn resolve_step_input(step: &Value, context: &Value) -> Value` reads
  `step_settings_input(step)` and returns `resolve_input(input, context).unwrap_or_null()` — no DB, no HTTP,
  no queue.
- underneath it: `variable/resolve.rs:96 resolve_input`, `:82 resolve_string`, `:63
  resolve_string_template`, `:39 is_variable_reference`, `:9 find_variable_tokens`.
- the per-action call sites already using it: `actions/exec.rs:102`, `:1359`, `:1464`, `:2991`, `:3002`,
  `:3151`, `:3200`.

So the ceiling is **half removable**: the port-side leg is measurable and is already pinned — CC-2 landed
`filter.rs:59-61` delegating to `variable::resolve::resolve_input`, with
`the_step_filter_resolver_answers_the_reference_matrix` (`filter.rs:725`), the four shape pins
(`:606/:612/:618/:624`), `the_emptiness_operand_table_matches_the_reference` (`:839`) and
`variable/tests.rs:236 resolve_input_matches_the_upstream_fixture_table`, all against
`rust/parity/workflow/handlebars/resolveInput.ref-2026-12-05.json` + `resolver-matrix.json` (48 reference
rows == 48 matrix rows, ids identical and ordered, every row carrying an assertion leg).

What is **not** removable is the live two-sided render: there is no dry-run root among the reference's 995
GraphQL roots, and no stored run to read instead. That stays a ceiling with this evidence attached.

## MCP_TOOL execution — ceiling stands

`live.rs:409` `remove_null_tool_arguments(&plan.tool_input, Some(&server_tool.input_schema))` is the closest
the port gets to an MCP step without a call, and it needs a registered `server_tool` with an
`input_schema`, i.e. a live MCP server. The reference side additionally needs a run row that does not exist.
Unchanged from the brief: do not fake it.

## Run-status VALUE — ceiling stands for the reference, closable on the port

The status *set* is measured two-sided (`WorkflowRunStatusEnum` 7 == 7 in the coverage census, and the
`workflowRun_status_enum` pg enum is identical in both databases per
`../re-measure-equals-2026-12-05.json`). What is unmeasured is an observed **transition value** in a real
reference run — same blocker: 0 rows. On the port the transition is observable and pinned in
`workflow/recovery.rs` db_tests (stuck RUNNING is flagged and rechecked, stuck STOPPING is finalized), which
is engine behaviour, not reference parity.

## If a dry-run endpoint were wanted (not built)

The exact change would be one read-only metadata GraphQL field, not a new engine: accept
`{ workflowVersionId, stepId, recordId }`, build the machine, call `run_context` (`actions/exec.rs:87`) then
`resolve_step_input` (`:100`), and return the resolved JSON. It touches `metadata/api/**` and
`query/entry/**`, which are other lanes' files, and it has no reference counterpart to diff against (995
roots, no such field), so it would be a port-only invention — deliberately not done.

## Fixture note found while preparing the stale-row seed

The port's `workflowRun` table has `"state" jsonb NOT NULL` **with no column default** (measured:
`SEED=blocked_by_not_null_columns:state`), so any seed of a stuck run must supply `state` explicitly.
