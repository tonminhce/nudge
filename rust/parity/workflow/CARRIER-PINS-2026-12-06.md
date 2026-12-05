# Carrier pin inventory — for flip-proofing (2026-12-06)

Request A item 3 asked for the pin names this lane added so the coordinator can flip-prove them. They are
listed here with what each one actually asserts, the product literal that feeds it, and the measurement
status. **Nothing below has met a compiler or a test runner yet** — see
`STATUS-2026-12-05.md` § "The foldable lane tip carries never-compiled `.rs`". A flip verdict is only
meaningful after the base legs are green, so the base legs and the flips both run in the same window
(`/tmp/wft-window.sh`).

## Pins added by `f0ac3a51` (4 new, 6 files, +253/−13)

| pin | file | asserts | product literal the flip breaks |
| --- | --- | --- | --- |
| `workflow::runner::tests::the_carried_code_decides_the_user_class_exactly_like_the_reference_util` | `runner/tests.rs` | `is_user_error` is derived from the carried code through `USER_FACING_WORKFLOW_STEP_EXECUTOR_ERROR_CODES`, i.e. the same membership test the reference's `isUserFacingWorkflowExecutorError` performs over its four codes | `actions/error.rs::is_user_facing` (flip `fc1-code-class`: replace the set membership with a 3-variant `matches!`) |
| `workflow::runner::tests::a_refused_frame_persists_only_the_keys_the_reference_writes` | `runner/tests.rs` | the persisted frame is `{status, error}` — **no** `code` key, which is LW-2's contract | `runner/machine.rs::insert_optional_error` (flip `fc2-persist-code`: add a persisted `code`) |
| `workflow::actions::live::live_step_db_tests::a_live_step_of_an_unknown_type_reports_the_reference_frame` | `actions/live.rs` | the refusal message is the reference's `Workflow step executor not found for step type '<type>'` | `actions/exec.rs::STEP_EXECUTOR_NOT_FOUND_MESSAGE` (flip `fc3-unknown-wording`: restore `"Step has no action type"`) |
| `workflow::actions::live::live_step_db_tests::a_live_step_without_an_action_type_keeps_the_reference_wording` | `actions/live.rs` | an absent `actionType` renders the reference's word for the missing type | `actions/action_type.rs` — the `None => String::from("undefined")` arm (flip `fc4-absent-type-text`: empty string) |

## Pre-existing pin the carrier changes the behaviour of

`workflow::actions::live::live_step_db_tests::a_live_mcp_tool_step_refuses...` exists on `origin/main`
(`git grep -c` = 3 occurrences of its assertion string in `actions/live.rs`) and the carrier adds **no** line
containing either the pin name or the `not enabled` string — so its body is untouched. It is the witness for the
enabled-guard leg: the carrier introduces `ActionOutput::refused` (`git grep ActionOutput::refused origin/main`
→ absent) and routes that refusal through it with `WorkflowStepExecutorErrorCode::InvalidStepType` instead of a
hard-coded boolean. Flip `fc5-refusal-drops-code` downgrades that call back to `user_failure(...)` and this pin
plus `the_carried_code` should both go red. The pin asserts the message
`WorkflowActionType 'MCP_TOOL' is not enabled`.

## Does the carrier close CC-1?

No — and the honest answer is that CC-1's premise was already refuted by this lane. CC-1/CC-2 were framed as
"the reference surfaces `extensions.code = INVALID_STEP_TYPE` on the run path"; LW-2 in
`LEDGER-ROWS-workflow-tier-2026-12-06.md` records that as measured false on both channels of the shipped
bundle. What the carrier does close:

- **LW-3 message wording** — `"Step has no action type"` (1 site in `live.rs`, 9 in `exec.rs`) replaced by
  the reference's factory string. This is a real two-sided closure, pinned by fc3 + fc4.
- **LW-2's mechanism** — the user/system split now derives from the code list instead of a hard-coded
  boolean, which is what makes the code-class pin (fc1) meaningful at all.

What stays **open**: LW-3's *placement* divergence (the reference fails the run at factory-throw time and never
writes the step's RUNNING row; the port writes RUNNING then refuses at step level), and the MCP_TOOL dispatch
ceiling — the reference has no dry-run/test/execute path that renders a step, so execution behaviour cannot be
witnessed from the read-only host (`no-dryrun-proof.json`).

## What a fold should do with this branch today

Hold it. `origin/feature/workflow-tier` = `c79e3ac5` contains four `rust/parity/workflow/` docs files plus the
uncompiled carrier; only the docs are proven by inspection. If a fold must happen for the harness-stamp fix
(`5eb30b0b`, which needs its canonical-leg proof anyway), take the docs and the tools change and leave the
`.rs` for a batch where the base legs and the five flips are green. Backup refs: `...-carrier-wip-2` = the
exact current state, `...-carrier-wip` = the same carrier over the pre-docs base (`1cfbfb86`, a sibling, not an
ancestor).
