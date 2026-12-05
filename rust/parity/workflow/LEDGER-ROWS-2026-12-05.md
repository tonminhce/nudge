# workflow-tier lane — ledger row deltas, 2026-12-05

`rust/parity/coverage-census-2026-12-05/ledger-rows.md` is the coverage-census lane's file, so this lane
does not edit it. Every row below is the exact replacement text with the measurement that justifies it;
the census lane or the batch fold applies them.

Row ids and line numbers refer to that file as of main `931e18a9` (census lane's own commit).

## CC-1 — MCP_TOOL step dispatch: OPEN → CLOSED for the dispatch frame, with one named sub-row left

Current row (line 14):

> | CC-1 | OPEN | MCP_TOOL step dispatch — port returns its own `MCP_TOOL_DISABLED_MESSAGE` through the
> `run_mcp_tool` early-return; the reference falls through the action factory to a `INVALID_STEP_TYPE`
> throw for a disabled step | `.../live.rs:1116` → `:368-410` (pin `:1741`) | meta-workflow (engine)
> lane — decide whether a disabled MCP_TOOL step should throw like the reference factory or keep the
> disabled-message |

Proposed row:

> | CC-1 | CLOSED (dispatch frame) | The port now refuses a flag-disabled action **before** the step body,
> on the reference's own template: `WorkflowActionType '<TYPE>' is not enabled`, `isUserError: true`,
> generic over the flag key, so `SEND_CHAT_MESSAGE` is covered by the same code path it previously lacked.
> Residual sub-row: the reference carries this as a GraphQL error with `extensions.code =
> INVALID_STEP_TYPE`; the port reaches the frame through the step **output** `error` string because
> `ActionOutput` has no code field. Needs `workflow/actions/error.rs` + `crates/api-errors` + the metadata
> error mapper — three files outside this lane | `workflow/actions/live.rs:363 refuse_disabled_action`
> (hooked at `:1110`), `workflow/actions/exec.rs:3063` const / `:3072` builder | workflow (engine) lane
> closed the frame; the `api-errors`/metadata owner owns the extensions code |

Anchors re-measured at the tip: `refuse_disabled_action` is defined at `workflow/actions/live.rs:363` and
hooked at `:1110`; the frame template is `workflow/actions/exec.rs:3063` with the builder at `:3072`.

Evidence, all recorded in this directory:

- Reference contract from the shipped bundle: `ref-source/wf-workflow-action.factory.js`
  (`assertActionTypeEnabled` throws `INVALID_STEP_TYPE` with that message and `user: true`, ahead of every
  permission and usage check) and `ref-source/wf-WorkflowActionFeatureFlags.cjs`
  (`WORKFLOW_MCP_TOOL` default false, `WORKFLOW_SEND_CHAT_MESSAGE` default true).
- Flag state measured, not assumed: `twenty_ref` `core.featureFlag` (SELECT-only) has **no**
  `WORKFLOW_MCP_TOOL` / `WORKFLOW_SEND_CHAT_MESSAGE` row, so the factory default is what the reference runs.
- Port behaviour: **7 `MCP_TOOL` + 2 `SEND_CHAT_MESSAGE`** live db_tests in `workflow/actions/live.rs`
  (module `live_step_db_tests`, 25 tokio tests total) run the real executor against `nudge_ui_parity`,
  including the flag-on control legs that answer success — so the pins are not a blanket refusal.
- Flip proof: `f1-gate-off` (pin the flag key to `Code`) goes red on 3 named refusal pins, and
  `f2-hardcoded-name` (freeze the type name inside the shared message builder) goes red on
  `a_live_send_chat_step_refuses_when_the_workspace_flag_is_off` while its MCP leg stays green, which is the
  control that shows the flip is narrow. Both restores byte-identical.
  f2 only became decisive after the pins stopped deriving their expectation from
  `action_type_not_enabled_message` — see the flip section of `STATUS-2026-12-05.md`.
- Deleted with the old channel: `MCP_TOOL_DISABLED_MESSAGE`, `unsupported_action`,
  `WORKFLOW_ACTION_UNAVAILABLE` (0 references each).
- Anchors at tip `5ead8f7b`: `live.rs:363 refuse_disabled_action` (hooked at `:1110`),
  `exec.rs:3063 ACTION_TYPE_NOT_ENABLED_MESSAGE` / `:3072 action_type_not_enabled_message()`.

## Per-step Handlebars / variable resolution (line 100): ceiling → resolver-level closure

Current row says "**No — needs the dry-run-endpoint decision**", and names the port's
`template.rs:96` as an unaligned second resolver.

Proposed row:

> | Per-step Handlebars/variable resolution | **Split.** The *resolver contract* is closed two-sided: the
> port's `workflow/filter.rs` no longer carries its own looser resolver — it delegates to
> `variable::resolve::resolve_input`, the same dotted-path + fallback semantics as twenty-shared
> `resolveInput`, including the strict `resolvedValue !== null` distinction that decides the emptiness
> operand switch (48-row matrix + 6-pair operand table, pinned and flip-proven). What is **still** a
> ceiling is the *per-step rendered output inside a real run*: no dry-run root among the reference's 995
> roots and `twenty_ref` carries 63 `workflowRun` tables with **0 rows**, so it cannot be produced
> read-only. | Port-side dry-run endpoint (product decision) for the per-step output half only — the
> resolver half needs no further decision. |

Evidence:

- `handlebars/resolveInput.ref-2026-12-05.json` — the reference's own shipped `twenty-shared` bundle
  evaluated inside `twenty-ref` (`docker exec … node --input-type=module`), 48 rows, no write to the
  reference or its database; `whyNotHttp` recorded in the file.
- `resolver-matrix.json` — the same 48 inputs asserted by the port.
- `handlebars/malformed-template-variable.ref-2026-12-05.json` — measured reference answers for
  `findMalformedTemplateVariable` / `replaceTemplateVariables` / `isVariableReference` over 6 inputs, plus
  the verbatim shipped source of all three. It settles a nested-brace case the port and the reference agree
  on: an unparsable token is **left in place**, so the malformed slice begins at the **outer** brace
  (`Hi {{{trigger.name | there}}}` → `{{{trigger.name | there}}`), and a parsable one is removed
  (`Hi {{{trigger.name}}}` → no malformed variable).
- Pins (all four matched by the `workflow::filter::tests::the_` leg, `MATCHED=4`):
  `the_step_filter_resolver_answers_the_reference_matrix` (`filter.rs:725`),
  `the_emptiness_operand_table_matches_the_reference` (`:839`),
  `the_port_accepts_the_step_definitions_the_reference_ships` (`:1062`),
  `the_reference_shipped_templates_resolve_through_the_run_context_seam` (`:1124`), plus the nested-brace
  pins in `variable/tests.rs`.
- Flip proofs: `f5-operand-switch`, `f7-null-undefined-collapse`, `f8-emptiness-table`, `f9-passthrough`,
  `f3-token-scan`, `f4-pattern-scan`, `f6-is-reference`.

## MCP_TOOL step execution semantics (line 101): ceiling unchanged, now with a measured reason

The briefed ceiling holds, and two new measurements sharpen *why*:

- There is **no step-test route to call** in this reference build:
  `grep -rlo 'testStep' /app/packages/twenty-server/dist` → no file, and `/metadata` introspection answers
  `GRAPHQL_VALIDATION_FAILED: "GraphQL introspection has been disabled"` without a token. So no read-only
  HTTP call reaches the factory frame for an unsaved step; the reference side of D1 stays source-derived.
- The reference does ship `mcp-tool-step-test.service.js`, and it throws
  `WorkflowVersionStepException` codes (`NOT_FOUND`, `INVALID_REQUEST`) with `userFriendlyMessage` ids —
  **not** `INVALID_STEP_TYPE`. So `INVALID_STEP_TYPE` is specifically the run/dispatch channel, which is
  what CC-1 now matches.
- Executing a real MCP_TOOL step opens an outbound client to a live server; `twenty_ref` has
  **0 `core.mcpServer` rows** and no `mcpServerTool` table on either side. Faking it would require writing
  to the reference.

## "Reference serves 21 step types vs the port's 23" — no row, the premise does not reproduce

Asked to mirror the missing two into `query/entry/graphql.rs` (another lane's file). Not done, because every
surface this lane can measure gives 23, or a number that is not 21:

| surface | measured count | anchor |
| --- | --- | --- |
| port enum | 23 | `workflow/actions/action_type.rs:8` |
| reference `/metadata` enum, today | 23, same set and order | `re-measure-equals-2026-12-05.json` → `graphql[0]` |
| reference `/metadata` enum, 2026-12-03 | 23 | `reference-workflow-schema-2026-12-03.json` → `workflowTypes.WorkflowActionType` |
| reference stored step types | 7 distinct over 2 versions / 12 steps | `definitions/ref-workflowVersion-2026-12-05.json` |
| metadata selection plane | publishes none of the 23 names | `grep` over `metadata/api/selection.rs` |
| query entry | registers no action-type enum (dispatches workflow records) | `query/entry/graphql.rs:3981` |

A reproducible selector that yields 21 would change this; none was found.
