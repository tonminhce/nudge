# Carrier pin inventory — for flip-proofing (2026-12-06)

Request A item 3 asked for the pin names this lane added so the coordinator can flip-prove them. They are
listed here with what each one actually asserts, the product literal that feeds it, and the measurement status.

**Status update (measured 2026-12-06 20:2xZ, was: unproven).** The carrier now has a compiler behind it:
`FMT_RC=0`, `CLIPPY_RC=0` with `-D warnings`, base legs `workflow::actions::live` 27 passed / 0 failed,
`workflow::runner::tests` 21, `workflow::trigger` 6, and **all five flips produce a real bite**. The full
verdicts, including the one flip that needed new pins, are in `STATUS-2026-12-05.md` § "The carrier is proven".
Fold `origin/feature/workflow-tier` = `57db0865`; nothing here is held any more. The legs ran on `b9509f7e`
(code plus driver), and `git diff --name-only b9509f7e 57db0865 -- '*.rs'` is empty — only these two docs files
sit between the proven tree and the tip.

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

## Pins added after the first flip round, because fc5 did not bite

`fc5-refusal-drops-code` swaps `ActionOutput::refused(msg, InvalidStepType)` for
`ActionOutput::user_failure(msg)`. The two builders differ only in `code` (`runner/machine.rs:84-99`), so any pin
that asserts the refusal text and `is_user_error` but not `output.code` cannot see the flip. Three assertions
close that gap in the idiom `a_live_step_of_an_unknown_type_reports_the_reference_frame` already used:

| pin | file:line | new assertion |
| --- | --- | --- |
| `a_live_mcp_tool_step_refuses_when_the_workspace_flag_is_off` | `actions/live.rs:1763` | `output.code == Some(InvalidStepType)` |
| `a_live_send_chat_step_refuses_when_the_workspace_flag_is_off` | `actions/live.rs:1807` | same, for the chat gate |
| `a_live_mcp_tool_step_refuses_before_the_step_body_runs` | `actions/live.rs:1861` | same, so the gate-before-lookup claim carries the code too |

`live_step_db_tests::a_live_send_chat_step_refuses` was added to the `fc5` leg list in
`flip-carrier-legs.py`, and the driver now takes `anchors | full | <flip-name>` and removes its own
`*.carrier-pre` backup on every exit path.

## What a fold should do with this branch today

Fold it. `origin/feature/workflow-tier` = `57db0865` carries the carrier (6 files, +253/−13), the three code
pins, the `run_pick` self-attribution, four `rust/parity/workflow/` evidence files and the harness-stamp fix
(`5eb30b0b`, `:229-233` export block preserved, tail prints `HARNESS_LOCK_WAIT_PAIRS` / `_POLLS`). Every leg
listed above ran on this tree. The one item that still needs a **canonical** leg is the harness-instrument
change: only the coordinator's `gate-batch.sh` proves that, so if a batch folds it, the batch's own harness
result is the proof — it should not be folded as evidence-only.

Backup refs: `...-carrier-wip-2` = `27c6168f` (carrier before these pins), `...-carrier-wip` = `1cfbfb86`
(same carrier over the pre-docs base, a sibling and not an ancestor, so a push to it is correctly refused).
