# Task #203 — `answerToolCall` on the core plane (lane `feature/core-workflows`, 2026-12-03)

Three legs, one battery of 13 GraphQL cases plus introspection, all read-only
(every case names a thread id that does not exist, so no row is written on any
side).

| leg | origin | build | token |
| --- | --- | --- | --- |
| reference | `http://127.0.0.1:3001`, `Host: ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` | Twenty 2.61.0 reference app | minted 10:17 local against the reference parity workspace |
| port before | `http://127.0.0.1:3000` | `main` build (no #203 change) | `POST /auth/sign-up` scratch workspace |
| port after | `http://127.0.0.1:3026` | lane build at `452635d4` + the #203 edit | `POST /auth/sign-up` scratch workspace |

Captures: `answer-core-reference-2026-12-03.json`,
`answer-core-port-before-2026-12-03.json`, `answer-core-port-after-2026-12-03.json`.
Generator: `probe-answer-core.py` (positional `ORIGIN TOKEN_FILE HOST_TEMPLATE OUT.json`).

## Case table

| case | reference `:3001` | port before `:3000` | port after `:3026` |
| --- | --- | --- | --- |
| `lit-unknown-thread` | `The tool call to answer could not be found` `NOT_FOUND` `TOOL_CALL_NOT_FOUND` | `Cannot query field "answerToolCall" on type "Mutation".` `GRAPHQL_VALIDATION_FAILED` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `var-input` | `The tool call to answer could not be found` `NOT_FOUND` `TOOL_CALL_NOT_FOUND` | same as before column | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `missing-input` | `Field "answerToolCall" argument "input" of type "AnswerToolCallInput!" is required, but it was not provided.` `GRAPHQL_VALIDATION_FAILED` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `no-subfields` | `Field "answerToolCall" of type "AnswerToolCallResult!" must have a selection of subfields…` `GRAPHQL_VALIDATION_FAILED` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `bogus-subfield` | `Cannot query field "bogus" on type "AnswerToolCallResult".` `GRAPHQL_VALIDATION_FAILED` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `flat-args` | `Unknown argument "threadId" on field "Mutation.answerToolCall".` `GRAPHQL_VALIDATION_FAILED` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `null-input` | `Expected value of type "AnswerToolCallInput!", found null.` `GRAPHQL_VALIDATION_FAILED` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `non-uuid-thread` | `threadId must be a UUID` `BAD_USER_INPUT` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `empty-tool-call-id` | `toolCallId should not be empty` `BAD_USER_INPUT` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `non-object-response` | `response must be an object` `BAD_USER_INPUT` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `number-thread-id` | `UUID must be a string` `GRAPHQL_VALIDATION_FAILED` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `three-violations` | `threadId must be a UUID, toolCallId should not be empty, response must be an object` `BAD_USER_INPUT` | `Cannot query field "answerToolCall" on type "Mutation".` | `Thread not found` `NOT_FOUND` `THREAD_NOT_FOUND` |
| `query-kind` | `Cannot query field "answerToolCall" on type "Query".` `GRAPHQL_VALIDATION_FAILED` | identical to the reference | identical to the reference |

Introspection, measured on the same battery:

| measurement | reference | port before | port after |
| --- | --- | --- | --- |
| core `__type(name: "Mutation") { fields { name } }` count | 418 | 410 (`__schema.mutationType`) | 410 (`__schema.mutationType`) |
| `answerToolCall` in that list | absent | absent | absent |
| `__type(name: "AnswerToolCallInput")` | `null` | `null` | `null` |
| `__type(name: "AnswerToolCallResult")` | `null` | `null` | `null` |
| multi-root introspection query (`a: __type … b: __type … c: __type …`) | accepted, 200 | — | rejected: `Operation "query" has more than one root field.` `GRAPHQL_VALIDATION_FAILED` |

The reference rows for the three types come from the single aliased round this
morning; the port rows come from three separate single-root queries because the
port rejects the aliased form (last row). Counts are therefore comparable
field-name-by-field-name, not query-for-query.

## What the change touches

- `rust/crates/server/src/query/entry/graphql.rs:3584` — `CORE_ROOT_FIELDS`
  carries 8 names now, `answerToolCall` among them, so the membership gate at
  `query/entry/graphql.rs:372` stops refusing the root.
- `rust/crates/server/src/query/entry/graphql.rs:3613-3622` — `core_operation`
  takes `variables: &Value` and `is_query: bool` (the eighth argument carries the
  file's existing `#[allow(clippy::too_many_arguments)]` idiom, also used at
  `query/entry/graphql.rs:743` and `:3014`); the call site at
  `query/entry/graphql.rs:342-352` forwards `execution_request.variables` and
  `selected.kind == OperationKind::Query`.
- `rust/crates/server/src/query/entry/graphql.rs:3667-3678` — the
  `"answerToolCall" if !is_query` arm builds an `OperationContext` and calls
  `crate::ai::dispatch`.
- `rust/crates/server/src/query/entry/schema.rs:258-259` — `AnswerToolCallInput`
  and `AnswerToolCallResult` declarations; `schema.rs:528` — the Mutation root;
  `schema.rs:1472-1476` — the existing Mutation contract assertion extended with
  the new root and the two type blocks. `schema.rs:1231-1236` and its pin at
  `:1713` are untouched.
- `rust/crates/server/src/query/entry/graphql.rs:10679` — the catalog test
  asserts `core_root_field("answerToolCall")`.

## Verdicts

1. **Registration moved.** Before the change the core entry refused the root in
   the membership gate (`query/entry/graphql.rs:372` → `CORE_ROOT_FIELDS`), so a
   mutation-shaped `answerToolCall` answered
   `Cannot query field "answerToolCall" on type "Mutation".`. After the change
   12 of 13 mutation cases reach `crate::ai::dispatch`
   (`query/entry/graphql.rs:3667-3678`) and answer inside the AI resolver chain.
2. **The reference's target sentence is not live-reachable on the port.** With a
   token the port can mint itself, every mutation case answers `NOT_FOUND` /
   `subCode: THREAD_NOT_FOUND` / `Thread not found` instead of `TOOL_CALL_NOT_FOUND`.
   Cause: the decoded claim set of a port token is
   `authProvider, exp, iat, isImpersonating, sub, type, userId, userWorkspaceId, workspaceId`
   — there is no `workspaceMemberId` claim (`auth/middleware.rs:120` reads the
   member id from the claim, and no REST issuer in `auth/routes.rs:79-133`
   embeds one), so `ai/chat.rs:388-391` bails before the resolver body. This is
   the same seam the AI lane recorded for the five chat roots
   (`rust/parity/ai/routing-2026-12-03.md:70`, citing `metadata/api/service.rs:8052`).
   The `TOOL_CALL_NOT_FOUND` behaviour is pinned in-process instead, by
   `query::entry::graphql::tests::answer_tool_call_mutations_reach_the_ai_resolver_on_the_core_plane`,
   which drives `core_operation` with a seeded caller that does carry a member id.
3. **Patch step 4 (introspection specs) was skipped on purpose.** The reference
   executes the root and hides it: 418 Mutation fields without `answerToolCall`
   and both `AnswerToolCallInput` / `AnswerToolCallResult` resolving to `null`.
   Declaring the root in `schema_type_specs` would have added a root the
   reference does not expose. The port already matches the hidden behaviour
   (410 / absent / null / null), and
   `query::entry::graphql::tests::the_core_schema_keeps_answer_tool_call_out_of_introspection`
   pins it so a later lane cannot accidentally publish it.
4. **`answerToolCall` was not added to `STUB_ROOTS`**, per the instruction; the
   metadata plane keeps refusing it.
5. **Eleven cases remain open on the validation half.** The reference answers
   those with schema validation or resolver input-violation sentences; the port's
   core entry runs only variable rules plus root membership
   (`core_validation_errors`, `query/entry/graphql.rs:365`), so the request
   reaches the resolver instead. That gap is pre-existing on the core plane for
   every core root and is not specific to `answerToolCall`; it is listed below as
   an open row for whoever owns core-plane SDL validation.

## Open rows this measurement creates

- Core-plane SDL validation: the port answers no
  `Field "answerToolCall" argument "input" … is required`,
  `Unknown argument "threadId" on field "Mutation.answerToolCall".`,
  `must have a selection of subfields`, or the three `BAD_USER_INPUT`
  resolver sentences that the reference returns. Evidence: rows above.
- Token seam: no port-mintable human token carries `workspaceMemberId`, so every
  AI root that needs `chat::session` answers `THREAD_NOT_FOUND` live. Owner: the
  auth token issuance path (`auth/routes.rs:79-133`, `auth/middleware.rs:120`),
  not this lane.
- Core `/graphql` rejects multi-root aliased queries the reference accepts
  (introspection row above). Owner: the re-measure / differ lane.
- The Mutation field count is 418 on the reference against 410 on the port. That
  8-field delta is measured, pre-existing, and belongs to the re-measure lane.

## Constraint check — `answerToolCall` is still not a metadata root

`POST /metadata` with the same mutation answers, on both port builds,
`Cannot query field "answerToolCall" on type "Mutation".` with
`extensions.code: GRAPHQL_VALIDATION_FAILED` and `data: null` — unchanged by this
work, matching the reference's `/metadata` behaviour recorded in
`registration-patch-2.txt`. Capture: `answer-core-metadata-refusal-2026-12-03.json`.
`answerToolCall` is not in `STUB_ROOTS`.

## Surface-differ impact

None measured. The port's core `/graphql` Mutation list is 410 fields on both the
before build (`:3000`) and the after build (`:3026`), with `answerToolCall` absent
from both, so the introspection-driven rows of the api-surface differ cannot move.
The reference's 418-field list is unchanged by this work; the 410-vs-418 gap stays
with the re-measure lane.

## Repro

```sh
# reference leg (needs a live reference token file with keys token/workspaceId)
python3 rust/parity/ai/probe-answer-core.py http://127.0.0.1:3001 <token.json> \
  ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001 /tmp/ref.json
# port legs: start the build on a free port with the parity DB, sign up a scratch
# workspace through POST /auth/sign-up, then
python3 rust/parity/ai/probe-answer-core.py http://127.0.0.1:3026 <token.json> \
  127.0.0.1:3026 /tmp/port.json
```

In-process legs:

```sh
cd rust && cargo test -j 2 -p nudge-server --lib answer_tool_call
cd rust && cargo test -j 2 -p nudge-server --lib the_core_schema_keeps_answer_tool_call
cd rust && cargo test -j 2 -p nudge-server --lib the_core_root_catalog_matches_the_roots_the_handler_serves
cd rust && cargo test -j 2 -p nudge-server --lib the_sdl_declares_the_upload_mutation_contract
```
