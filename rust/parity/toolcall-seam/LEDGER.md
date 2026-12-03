# LEDGER — toolcall-seam lane (task #203)

Measured 2026-12-03 against the read-only reference `http://127.0.0.1:3001`
(`reference-core-seam.json`, `reference-sibling-roots.json`; both carry `counts` == `countsAfter`, so no
reference row was written) and the port at `feature/toolcall-seam` off `main@59ab276e`.

Every row below cites the port file:line and the reference capture case that produced it. No row claims a
parity verdict the captures cannot support.

## A. Rows this lane closes

| # | row | reference evidence | port evidence |
| --- | --- | --- | --- |
| 1 | `answerToolCall` resolves on the core `/graphql` plane (`@CoreResolver` upstream). Before this lane the core plane refused it, reproduced over HTTP on main's build in `port-main-baseline.json` (`baseline-answer-root-on-core`) | `core-executes-the-measured-input-object`, `core-answers-a-variable-supplied-input` → `http=200`, single `NOT_FOUND` error, `data: null` | arm at `rust/crates/server/src/query/entry/graphql.rs:3677`, gate entry at `:3584`/`:3595`; proven by `ai::answer::live_tests::the_core_plane_answers_a_paused_pair_through_the_registered_arm` (`answer.rs:1893`) and `the_core_plane_keeps_the_answer_root_on_the_mutation_type_only` (`answer.rs:1997`), both driving `core_operation` (`answer.rs:1459`) not `ai::dispatch` |
| 2 | The pause→answer round trip runs end to end through the registration and writes rows: answering call 1 leaves the head message pending and appends exactly one member answer message; answering call 2 releases the head and drives the continuation to the provider seam. | not capturable two-sided — see C1 | `the_core_plane_answers_a_paused_pair_through_the_registered_arm`: asserts `answered_output` part row `result.answer = {selectedOptionIndices: [1]}`, `message_count + 1` (`answer.rs:1471`), `head == (Some(message_id), None)` then `(None, None)`, and `part_rows(llm::assistant_message_id(stream_id)) == [("text", "mock reply")]` against harness rows in `NUDGE_TEST_DATABASE_URL` |
| 3 | A variable-supplied `AnswerToolCallInput!` works on core, so the seam carries `ctx.variables` rather than only inlined literals. | `core-answers-a-variable-supplied-input` | same test, second leg (`answer.rs:1893`), plus `variables` plumbed at `graphql.rs:3617` from the call site at `:343` |
| 4 | The field refusal names the operation type the document actually used: `Cannot query field "X" on type "Query".` for a query document, `… on type "Mutation".` for a mutation document, with `locations` and `extensions = ["code"]` only. | `core-rejects-the-root-on-a-query-operation`; `reference-sibling-roots.json` `/graphql` rows (8 sibling roots + 3 upload roots all refused `… on type "Mutation".`) | **already correct over HTTP before this lane** — `graphql.rs:372-378` passes `selected.kind`, reproduced on main's build in `port-main-baseline.json` (`baseline-chat-sibling-on-core`, `baseline-stop-sibling-on-core`). What this lane changed is the dispatcher's own fall-through at `graphql.rs:3689`, which hardcoded `OperationKind::Query`; it is now `operation_kind` and pinned by `the_core_plane_keeps_the_answer_root_on_the_mutation_type_only` (`answer.rs:1997`), which calls `core_operation` directly |
| 5 | `mutation { __typename }` returns `"Mutation"`, `query { __typename }` returns `"Query"`. | `core-mutation-typename-view` = `{"__typename": "Mutation"}`, `core-query-typename-view` = `{"__typename": "Query"}` | `graphql.rs:3688` now returns `core_type_name(operation_kind)`. Before: main's build returned `{"__typename": "Query"}` for a **mutation** document — reproduced live in `port-main-baseline.json` (`baseline-mutation-typename`, `baseline-query-typename`), so this is a measured fixed divergence, and it is reachable over HTTP because `__typename` is in the catalog |
| 6 | The unknown-tool-call refusal envelope survives the core hop: `code NOT_FOUND`, `subCode TOOL_CALL_NOT_FOUND`, `userFriendlyMessage "This request for input could not be found."`, `extensionKeys ["code","subCode","userFriendlyMessage"]`, `locations: null`. | `core-executes-the-measured-input-object` | `ai/errors.rs:150` (`tool_call_not_found`), reached via `ai/answer.rs:577`; asserted in `the_core_plane_keeps_the_answer_root_on_the_mutation_type_only` |
| 7 | A metadata-only sibling requested on core is refused, so the seam did not over-register: `createChatThread`, `stopAgentChatStream` → `Cannot query field "X" on type "Mutation".` | `reference-sibling-roots.json` `/graphql`: all 8 siblings ABSENT | `graphql.rs:3584` catalog keeps them out; pinned by the sibling loop in `the_core_root_catalog_matches_the_roots_the_handler_serves` (`graphql.rs:10504`) and by `the_core_plane_keeps_the_answer_root_on_the_mutation_type_only` |
| 8 | The reference **executes** the root on core but its live `__type(name:"Mutation")` does not **publish** it: 418 fields, no `answerToolCall`; `__type(name:"AnswerToolCallInput")` → `null`; `__type(name:"AnswerToolCallResult")` → `null`. Upstream agrees the root is a core mutation (`twenty-2610` `packages/twenty-server/src/engine/metadata-modules/ai/ai-tool-call-answer/resolvers/tool-call-answer.resolver.ts:31` `@CoreResolver()`, `:60` `@Mutation(() => AnswerToolCallResultDTO)`, `:63` a single `input` arg) and the front excludes it from the metadata codegen (`packages/twenty-front/codegen-metadata.cjs:12-13`, included at `codegen.cjs:14`) — see C3 for why the live introspection still omits it. | `core-mutation-introspection-view` (`answerToolCallDeclared: false`, `mutationFieldCount: 418`), `core-input-type-introspection-view`, `core-result-type-introspection-view` | `the_core_plane_keeps_the_answer_root_out_of_the_introspection_specs` (`graphql.rs:10541`) pins the port's `schema_type_specs` to the same omission. This is why steps 3–4 of `rust/parity/ai/registration-patch-2.txt` (SDL block + introspection specs) were NOT applied — see HANDOFF.md §2 |

## B. Rows left open (each with the file that must change)

| # | row | measured reference behaviour | port behaviour + file:line | owner |
| --- | --- | --- | --- | --- |
| B1 | The 8 AI runtime siblings are reachable but inert on `/metadata`. | PRESENT on `/metadata` (`reference-sibling-roots.json`), rejected on core | `metadata/api/handlers.rs:254` catches them through the stub registry (`metadata/api/service.rs:11502`, `:11787`, `:11907`, `:11997`, `:12037`, `:12062`, `:12162`, `:12167`) before `ai/mod.rs:23-30` can run | HANDOFF.md §1; file owned by the core-workflows / meta-converge lane |
| B2 | Flat (non-`input`) arguments produce **four** validation errors: `Unknown argument "threadId" …`, `Unknown argument "toolCallId" …`, `Unknown argument "response" …`, plus the missing-required-`input` error. | `core-rejects-flat-arguments` (`errors` length 4, each with `locations`) | one error only, the first unknown argument, at `ai/answer.rs:531-534` — `core_operation` returns a single `GraphQlError`, so the multi-error envelope cannot be produced from this seam | core-workflows (`query/entry/graphql.rs` error aggregation) |
| B3 | An input object rejects an undeclared key: `Field "bogus" is not defined by type "AnswerToolCallInput".` | `core-rejects-an-unknown-input-field` | unknown keys inside `input` are ignored by `parse_answer_input`/`answer_input_violations` (`ai/answer.rs:473`, `:523`), so the request proceeds to `NOT_FOUND` | ai module, next round |
| B4 | The result selection is validated against the published result type: `Cannot query field "bogusField" on type "AnswerToolCallResult".` | `core-rejects-an-unknown-selection-on-the-result` | the core plane projects the resolver node (`graphql.rs` `data_response` path) and an unknown subfield yields no error | core-workflows — needs a result-type check that does not publish the type (row A8) |
| B5 | The port serves `createFileUpload` / `completeFileUpload` / `abortFileUpload` on core, which the reference refuses there. | `/graphql`: all three ABSENT (`Cannot query field "X" on type "Mutation".`). `/metadata`: `createFileUpload` PRESENT → `FileUploadTarget!`, `completeFileUpload` PRESENT → `FileWithSignedUrl!`, `abortFileUpload` ABSENT → `Cannot query field "abortFileUpload" on type "Mutation". Did you mean "createFileUpload" or "completeFileUpload"?` (`reference-sibling-roots.json`) | **measured executing on the port's core plane**: `port-main-baseline.json` `baseline-upload-root-on-core` → `{"abortFileUpload": null}` + `File not found: 00000000-…`, i.e. the resolver ran. Entries live at `graphql.rs:3588-3590`, pinned by `the_core_root_catalog_matches_the_roots_the_handler_serves`. Two of the three belong on `/metadata`; `abortFileUpload` is published by the reference on neither plane | file-upload lane / records-plane owner (out of this seam) |
| B6 | `/metadata` refusals omit the type name: port `Cannot query field "X" on type.` vs reference `… on type "Mutation".`, and no `locations`. | `reference-sibling-roots.json` `/metadata` rows | `metadata/api/handlers.rs:255-257`, `:278-280` | meta-converge; HANDOFF.md §3 |

## C. Ceilings — what this lane could not prove

- **C1** The reference workspace has zero AI rows (`agentChatThreads`, `agentMessages`, `agentTurns` all
  `totalCount: 0` in both captures) and its AI roots are entitlement-gated, so no reference-side pause or
  answer can be produced. The reference leg therefore proves the *contract* (reachable root, `NOT_FOUND`
  envelope, validation wording, introspection omission) but not a reference round trip. Row A2 is proven on
  harness rows only. A writable reference copy is already blocked on the user (batch K item 5).
- **C2** The reference's published core `Mutation` field count (418) is a differ-measured surface this lane
  does not own; row A8 pins only that `answerToolCall` stays out of it.
- **C3** The live reference publishes a core `Mutation` of 418 fields that contains record-API style roots
  (`createPerson`, `createProbes`, `createAgentChatThread`) but neither `answerToolCall` nor the file-upload
  roots, while executing both. The read on it is that the workspace-scoped `/graphql` answers `__type` from the
  dynamic record-API schema and merges the engine resolvers only for execution. That is a hypothesis, not a
  measurement: nothing in this lane can distinguish it from "the resolver is registered without SDL". Either way
  the lane pins the live surface. If the integrator wants the upstream SDL published instead, that is a different
  (schema-plane) task and would move the published Mutation field count away from 418.
- **C4** `/metadata` behaviour for the eight siblings after HANDOFF §1 is applied is unmeasured (the file is
  forbidden here); the row is handed as a patch, not as a verdict.

## D. Captures and commands

| artifact | how produced |
| --- | --- |
| `reference-core-seam.json` | `python3 rust/parity/toolcall-seam/capture-core-seam.py reference` → `/tmp/toolcall-seam-reference.json`, 12 legs, read-only (AI row counts identical before/after) |
| `reference-sibling-roots.json` | `python3 rust/parity/toolcall-seam/capture-sibling-roots.py reference` → 24 empty-selection probes over both planes (12 roots) |
| `port-main-baseline.json` | `python3 rust/parity/toolcall-seam/capture-main-baseline.py` — the same core-plane legs against the build `:3000` serves (main), i.e. the before-state; AI row counts identical before/after |
| `port-core-seam.json` | `bash rust/parity/toolcall-seam/serve-and-capture.sh` (private port 3041, private database `nudge_toolcall_seam_port`, token minted by that server's own `/auth/sign-up`) |
| `port-sibling-roots.json` | same run, second capture |

```
cargo check -j 2 -p nudge-server --lib                                       # CHECK_RC=0
cargo test -j 2 -p nudge-server --lib ai::answer -- --test-threads=1         # TEST_RC=0, 21 passed / 0 failed / 2196 filtered
cargo test -j 2 -p nudge-server --lib query::entry::graphql -- --test-threads=1  # GQL_TEST_RC=0, 57 passed / 0 failed / 2160 filtered
cargo fmt --all --check                                                      # FMT_RC=0 (from <repo>/rust)
cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings              # CLIPPY_RC=<fill>
```

All `test` legs ran with `CARGO_TARGET_DIR=/tmp/nudge-target-toolcall-seam`,
`NUDGE_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/nudge_toolcall_seam_test`,
`TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15`, `TEST_REDIS_URL=redis://127.0.0.1:6379`. The two
core-plane DB tests are not vacuous: both are gated on `NUDGE_TEST_DATABASE_URL`, which was set, and each
seeds a workspace and reads rows back (14.33 s and 30.28 s legs, `… ok` lines in
`/tmp/answer-tests.log` and `/tmp/gql-tests.log`).

