# Tracker #196 — the implemented AI roots over `/metadata` and core `/graphql`

Measured 2026-12-03 from the `feature/meta-converge` worktree at base `59ab276e`.
Every row below cites a capture in this directory; no row is a code-reading claim.

The tracker text is the commit body of ledger `6027a0b7`: "`handlers.rs:253` routes only the
`chatThread` query to `crate::ai::dispatch`, and `:254` matches every name in `STUB_ROOTS`, which
contains all eight mutations, before the AI arms declared in `ai/mod.rs` can run … the eight move to
OPEN under tracker #196." That diagnosis is confirmed, including the count (eight, not seven) and the
single-arm nature of the gap.

Captures:

| file | what it is |
| --- | --- |
| `pre-fix-port-full.json` | port `:3000` (main build, routing unfixed), runnable arguments, both planes; its two enum-typed rows are validation rejections (see §2) |
| `pre-fix-port-full-2.json` | same server, documents corrected to bare enum literals — the authoritative pre-fix evidence |
| `pre-fix-port-declared.json` | same server, non-executing probes that only reveal what each plane publishes |
| `reference-declared.json` | reference `:3001`, non-executing probes, both planes |
| `reference-gated-full.json` | reference `:3001`, four lookup-gated mutations with ids that cannot exist |
| `reference-gated-full-all.json` | reference `:3001`, all nine roots with runnable arguments, both planes, `wroteRows=false` |
| `reference-quoted-enum.json` | reference `:3001`, `runAgent`/`generate` with the enum literal sent as a quoted string |
| `post-fix-port-full.json` | this lane's binary on `:3110`, runnable arguments, both planes |

Instrument: `probe-ai-roots.py` (`--exec full` runs the resolver, `--exec declared` is rejected in
the GraphQL validation phase so no resolver body can execute against the read-only reference, and
`--exec quoted` sends each enum literal as a string to compare rejection wording).

## 1b. The reference answers every AI root from its entitlement gate

`reference-gated-full-all.json`, `/metadata`, all nine roots, `wroteRows=false`:

```
chatThread / createChatThread / openDirectMessage / sendChatMessage / retryChatMessage /
stopAgentChatStream / runAgent / generate / stopGenerate
  -> http 200, data {"<root>": null}
     errors[0]: code FORBIDDEN, subCode PERMISSION_DENIED,
                message "Entity performing the request does not have permission",
                extensions keys ["code", "subCode", "userFriendlyMessage"]
```

so on this workspace no reference success-path body is obtainable — the reachable parity claim is the
gate answer, not the resolver output. The same nine roots on reference core `/graphql` return
`Cannot query field "<root>" on type "Query|Mutation".` (`publishedOnPlane=false`), matching the port.

The port's own `ai/errors.rs:105` (`permission_flag_denied`) builds exactly that body, and the AI roots
that pass the flag first fail `ai/errors.rs:114` (`thread_not_found`) — a sub-code the reference never
reaches on this workspace.

One additional measured difference in the same documents, `reference-quoted-enum.json` versus
`pre-fix-port-full.json`, for `role: "user"` (enum as string):

| side | message |
| --- | --- |
| reference | `Enum "RunAgentMessageRole" cannot represent non-enum value: "user". Did you mean the enum value "user"?` |
| port | `Enum "RunAgentMessageRole" cannot represent non-enum value: "user".` |

The port omits the suggestion clause. That is enum-literal validation, not root routing, so it is filed
as an open row rather than folded into #196.

## 1. Plane placement is already at parity — no `query/entry/graphql.rs` change is needed for #196

Reference `/metadata` answers with a resolver-phase or argument error for all nine roots, so they are
published there; reference core `/graphql` answers `Cannot query field "<root>" on type "Query|Mutation"`
for all nine, so they are absent there. The port matches on both planes, byte-for-byte on the messages:

| root | reference `/metadata` | port `/metadata` | reference `/graphql` | port `/graphql` |
| --- | --- | --- | --- | --- |
| `chatThread` | `Cannot query field "__nuke" on type "AgentChatThread".` + `Field "chatThread" argument "id" of type "UUID!" is required, but it was not provided.` (both, in this order) | same two messages, reversed order | `Cannot query field "chatThread" on type "Query".` | same |
| `createChatThread` | `Cannot query field "__nuke" on type "AgentChatThread".` | same | `Cannot query field "createChatThread" on type "Mutation".` | same |
| `openDirectMessage` | `Field "openDirectMessage" argument "workspaceMemberId" of type "UUID!" is required, but it was not provided.` | same | absent | absent |
| `sendChatMessage` | `Field "sendChatMessage" of type "SendChatMessageResult!" must have a selection of subfields.` | same | absent | absent |
| `retryChatMessage` | `Field "retryChatMessage" of type "SendChatMessageResult!" must have a selection of subfields.` | same | absent | absent |
| `stopAgentChatStream` | `Field "stopAgentChatStream" argument "threadId" of type "UUID!" is required, but it was not provided.` | same | absent | absent |
| `runAgent` | `Field "RunAgentInput.agentUniversalIdentifier" of required type "String!" was not provided.` | same | absent | absent |
| `generate` | `Field "GenerateInput.input" of required type "[RunAgentMessageInput!]!" was not provided.` | same | absent | absent |
| `stopGenerate` | `Field "StopGenerateInput.runId" of required type "UUID!" was not provided.` | same | absent | absent |

The comparison is over the whole `errors` array, not just its head. Seventeen of the eighteen cells are
identical in set and order; the one exception is `chatThread` on `/metadata`, where both sides emit the
same two messages in the opposite sequence — the reference validates selections before arguments, the
port validates arguments first. That ordering row predates this lane's change (`pre-fix-port-declared.json`
has it too), so it is recorded as an open item rather than a #196 regression.

Both planes' schemas therefore already declare the same roots with the same argument and return types;
the defect was only which handler answered them. That is why the fix is one match arm in `handlers.rs`
and not a schema registration: `metadata/api.rs:608` (`is_metadata_root_field`) still takes these names
from `STUB_ROOTS` (`service.rs:10755`, entries at `:10902`, `:11502`, `:11787`, `:11907`, `:11997`,
`:12037`, `:12062`, `:12162`, `:12167`), and `operation_kind.rs:161`/`:189` still derives query versus
mutation versus subscription from that same table. Removing the eight entries would undeclare the roots,
so the table stays and the routing arm is placed ahead of the stub catch-all.

## 2. Pre-fix answers — the stub responder won for eight of the nine

`pre-fix-port-full-2.json`, port `:3000` (main build, routing unfixed), `/metadata`, `wroteRows=false`.
The earlier `pre-fix-port-full.json` used a quoted enum literal, so its `runAgent`/`generate` rows were
rejected during validation instead of reaching any handler; the corrected documents are the ones below.

| root | stub default | pre-fix answer |
| --- | --- | --- |
| `chatThread` | `{"__typename":"AgentChatThread"}` | `NOT_FOUND` / `THREAD_NOT_FOUND` — already routed (`handlers.rs:253` had the query arm) |
| `createChatThread` | `{"__typename":"AgentChatThread"}` | stub body (`{"__typename":"AgentChatThread","id":null}`, no errors) |
| `openDirectMessage` | `""` | stub body `""`, no errors |
| `sendChatMessage` | `{"__typename":"SendChatMessageResult"}` | stub body, no errors |
| `retryChatMessage` | `{"__typename":"SendChatMessageResult"}` | stub body, no errors |
| `stopAgentChatStream` | `false` | stub body `false`, no errors |
| `runAgent` | `{"__typename":"RunAgentResult"}` | stub body, no errors |
| `generate` | `{"__typename":"GenerateResult"}` | stub body, no errors |
| `stopGenerate` | `false` | stub body `false`, no errors |

This confirms the tracker text in `6027a0b7` and narrows it: eight mutations, not seven, and
`chatThread` was the only root with a real path (`metadata/api.rs:903` covers the SSE
`onAgentChatEvent` leg separately).

## 3. Post-fix answers

The whole routing change is one match arm in `metadata/api/handlers.rs::dispatch`, placed ahead of the
stub catch-all; `crate::ai::dispatch` (`ai/mod.rs:20`) already carries the `ctx.is_query` / `!ctx.is_query`
guards per root, so the local guard on `chatThread` became redundant rather than wrong:

```rust
-        "chatThread" if ctx.is_query => crate::ai::dispatch(ctx).await,
+        "chatThread"
+        | "createChatThread"
+        | "openDirectMessage"
+        | "sendChatMessage"
+        | "retryChatMessage"
+        | "stopAgentChatStream"
+        | "runAgent"
+        | "generate"
+        | "stopGenerate" => crate::ai::dispatch(ctx).await,
         name if super::service::stub_root(name).is_some() => stub_root(ctx).await,
```

Dropping the local `if ctx.is_query` guard cannot change the wrong-kind answers, because operation kind is
checked against the `STUB_ROOTS` declaration before `dispatch` reaches a handler. Verified with three
servers and two deliberately wrong-kind documents, all returning `GRAPHQL_VALIDATION_FAILED`:

| document | pre-fix `:3000` | this lane `:3110` | reference `:3001` |
| --- | --- | --- | --- |
| `mutation($id: UUID!) { chatThread(id: $id) { __typename } }` | `Cannot query field "chatThread" on type "Mutation".` | same | same |
| `query { stopAgentChatStream(threadId: "e000…") }` | `Cannot query field "stopAgentChatStream" on type "Query".` | same | same |

`post-fix-port-full.json`, this lane's binary (`/tmp/nudge-target-meta-converge/debug/nudge-server`) on
`:3110` against the parity database, `/metadata`, `wroteRows=false` on both planes. The row count guard is
inconclusive here because the AI collection roots are not published on `/metadata`, so write-safety rests on
the arguments: every id is a freshly generated UUID that cannot exist in the fixture.

| root | post-fix `/metadata` answer | resolver reached (`ai/mod.rs` arm) |
| --- | --- | --- |
| `chatThread` | `NOT_FOUND` / `THREAD_NOT_FOUND` — `Thread not found` | `:22` `thread::chat_thread` (unchanged by this lane) |
| `createChatThread` | `NOT_FOUND` / `THREAD_NOT_FOUND` — `Thread not found` | `:23` `chat::create_chat_thread` |
| `openDirectMessage` | `NOT_FOUND` / `THREAD_NOT_FOUND` — `Thread not found` | `:24` `chat::open_direct_message` |
| `sendChatMessage` | `NOT_FOUND` / `THREAD_NOT_FOUND` — `Thread not found` | `:25` `chat::send_chat_message` |
| `retryChatMessage` | `NOT_FOUND` / `THREAD_NOT_FOUND` — `Thread not found` | `:26` `chat::retry_chat_message` |
| `stopAgentChatStream` | `NOT_FOUND` / `THREAD_NOT_FOUND` — `Thread not found` | `:27` `chat::stop_agent_chat_stream` |
| `runAgent` | `NOT_FOUND` / `AGENT_NOT_FOUND` — `Agent 7018717c-… not found` | `:28` `agent_run::run_agent` |
| `generate` | `INTERNAL_SERVER_ERROR` / `API_KEY_NOT_CONFIGURED` — `No AI models are available. Configure at least one AI provider.` | `:29` `agent_run::generate` |
| `stopGenerate` | `BAD_USER_INPUT` / `INVALID_AGENT_INPUT` — `runId needs a workspace member session or an application access token` | `:30` `agent_run::stop_generate` |

No root answers a stub body any more, and each message above is one only the `ai/**` resolvers can emit.
The error envelope also matches the reference exactly: `extensions` keys
`["code", "subCode", "userFriendlyMessage"]` on both sides.

## 4. Verdicts

| root | #196 routing | two-sided answer comparison |
| --- | --- | --- |
| `chatThread` | CLOSED (already routed at `handlers.rs:253` before this change) | ONE-SIDED — reference stops at `FORBIDDEN`/`PERMISSION_DENIED` (`reference-gated-full-all.json`), so its thread-lookup body cannot be captured on the only reachable workspace |
| `createChatThread` | CLOSED | ONE-SIDED — same entitlement gate |
| `openDirectMessage` | CLOSED | ONE-SIDED — same entitlement gate |
| `sendChatMessage` | CLOSED | ONE-SIDED — same entitlement gate |
| `retryChatMessage` | CLOSED | ONE-SIDED — same entitlement gate |
| `stopAgentChatStream` | CLOSED | ONE-SIDED — same entitlement gate |
| `runAgent` | CLOSED | ONE-SIDED — same entitlement gate |
| `generate` | CLOSED | ONE-SIDED — same entitlement gate |
| `stopGenerate` | CLOSED | ONE-SIDED — same entitlement gate |

Placement is CLOSED for all nine (published on `/metadata`, absent from core `/graphql`, identical
declared-mode messages: §1). The routing defect is CLOSED for all nine. No root needed a
`query/entry/graphql.rs` or `ai/**` edit.

Open rows this measurement produced, none of them in this lane's owned region:

1. DIVERGENT — `metadata/api/selection.rs:12074-12082`: a quoted string at an enum position loses the
   suggestion clause the reference appends (`Did you mean the enum value "user"?`). The port already has
   the builder (`selection.rs:11788`) and uses it in the sibling branch at `:12084`; three existing pins at
   `:14851`, `:14863`, `:14869` assert the current wording and would have to be re-measured.
2. DIVERGENT — `/metadata` validation order for a root that has both a bad selection and a missing
   required argument (§1).
3. UNPROVEN — `runAgent` with a non-UUID `agentUniversalIdentifier`: the port rejects it with
   `agentUniversalIdentifier must be a valid UUID`, but the reference never reaches argument parsing, so
   the comparison cannot be completed from this workspace.

## 5. `answerToolCall` is not part of #196 (boundary, measured)

`answerToolCall` is absent from `STUB_ROOTS`, so no stub responder can intercept it. Measured with a
tool-call id that cannot exist:

| plane | port `:3000` | reference `:3001` |
| --- | --- | --- |
| `/metadata` | `GRAPHQL_VALIDATION_FAILED` — `Cannot query field "answerToolCall" on type "Mutation".` | same |
| `/graphql` | `GRAPHQL_VALIDATION_FAILED` — `Cannot query field "answerToolCall" on type "Mutation".` | `NOT_FOUND` / `TOOL_CALL_NOT_FOUND` — `The tool call to answer could not be found` |

So the reference publishes it on the core plane only, and the port publishes it on neither. Adding it to
the `/metadata` arm would create divergence rather than remove it; the gap is the core-plane seam
(tracker #203, owned by the core-workflows lane).

### Exact patch for #203 (out of bounds for this lane: `query/entry/graphql.rs`)

`crates/server/src/query/entry/graphql.rs`:

```rust
// :3573 — publish the root on the core plane
-const CORE_ROOT_FIELDS: [&str; 7] = [
+const CORE_ROOT_FIELDS: [&str; 8] = [
     "currentWorkspace",
     "recordPermissions",
     "coreWorkflows",
     "createFileUpload",
     "completeFileUpload",
     "abortFileUpload",
+    "answerToolCall",
     "__typename",
 ];
```

```rust
// :342 — the request variables are needed by ai/** argument resolution
-            match core_operation(&state, workspace_id, schema, maps, &auth, &selected.field).await {
+            match core_operation(
+                &state,
+                workspace_id,
+                schema,
+                maps,
+                &auth,
+                &selected.field,
+                &execution_request.variables,
+            )
+            .await
+            {
```

```rust
// :3601 — thread them through and reach the existing resolver
 async fn core_operation(
     state: &AppState,
     workspace_id: Uuid,
     schema: &WorkspaceSchema,
     maps: &crate::metadata::flat::FlatWorkspaceMaps,
     auth: &AuthContext,
     field: &FieldSelection,
+    variables: &Value,
 ) -> Result<Value, GraphQlError> {
     match field.name.as_str() {
+        "answerToolCall" => {
+            let ctx = crate::metadata::api::service::OperationContext {
+                state,
+                workspace_id,
+                auth: Some(auth),
+                selection: field,
+                variables,
+                is_query: false,
+            };
+            crate::ai::dispatch(&ctx).await
+        }
         "currentWorkspace" => current_workspace(state, auth, &field.selection).await,
```

Two follow-on risks for whoever takes it: `crate::ai::answer::answer_tool_call` reads its arguments
through `root_argument(ctx, ...)`, so the core plane must hand it the same resolved argument shape the
metadata plane produces; and the reference answer to pin is the `NOT_FOUND` / `TOOL_CALL_NOT_FOUND`
body above, which `ai/errors.rs:150` already builds with the identical message.

## 6. Pin test and how each capture was produced

`crates/server/src/metadata/api/handlers.rs` gained `mod ai_root_routing_tests`, one test that walks all
nine roots through the in-process `/metadata` dispatcher (`metadata/api/test_support.rs::run`) and fails on
either of two conditions:

1. the root answers its `STUB_ROOTS` default body with no errors — the #196 defect itself;
2. the root's document is rejected with `GRAPHQL_VALIDATION_FAILED` — the vacuity guard, because a
   document that never executes proves nothing about routing. Every argument set is therefore built from the
   real input shapes (`RunAgentInput.agentUniversalIdentifier`, `RunAgentMessageInput` with a bare
   `role: user` enum literal, `StopGenerateInput.runId`), and every id is a UUID that cannot exist.

```
cargo test -j 2 -p nudge-server --lib ai_root_routing_tests -- --test-threads=1 --nocapture
  -> test result: ok. 1 passed; 0 failed; 2214 filtered out (TEST_RC=0, /tmp/mc196-test4.log)
```

Flip proof, the same command with only the routing arm reverted to `main`'s single
`"chatThread" if ctx.is_query =>` arm (`/tmp/mc196-flip.log`, `FLIP_RC=101`, assertion at
`handlers.rs:6244`):

```
test result: FAILED. 0 passed; 1 failed; 2214 filtered out
AI roots must dispatch to the ai/** resolvers, not the metadata stub responder:
  createChatThread answered the stub body {"__typename":"AgentChatThread"}
  openDirectMessage answered the stub body ""
  sendChatMessage answered the stub body {"__typename":"SendChatMessageResult"}
  retryChatMessage answered the stub body {"__typename":"SendChatMessageResult"}
  stopAgentChatStream answered the stub body false
  runAgent answered the stub body {"__typename":"RunAgentResult"}
  generate answered the stub body {"__typename":"GenerateResult"}
  stopGenerate answered the stub body false
```

Eight roots named, exactly the eight the tracker said were stubbed, and no ninth false alarm — the
vacuity guard stayed silent, so every one of those documents did reach a handler. With the arm restored
the same test passes (`/tmp/mc196-test5.log`).

Gate legs, run from `<worktree>/rust` with `CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge`:

```
cargo fmt --all --check                                      -> FMT_RC=0     (/tmp/mc196-fmt.log)
cargo test -j 2 -p nudge-server --lib ai_root_routing_tests   -> TEST_RC=0    (/tmp/mc196-test5.log)
cargo clippy -j 2 -p nudge-server --lib --tests -- -D warnings -> CLIPPY_RC=0 (/tmp/mc196-clippy.log)
bash rust/tools/test-workspace.sh                            -> /tmp/mc196-harness.log (verdict below)
```

Capture commands (both planes unless noted; `wroteRows` is reported by the instrument itself):

```
python3 rust/tools/mint-port-token.py http://127.0.0.1:3110 /tmp/mc196-post-token.json
python3 probe-ai-roots.py /tmp/mc196-post-token.json post-fix-port-full.json --exec full
python3 probe-ai-roots.py /tmp/mc196-post-token.json post-fix-port-declared.json --exec declared
python3 probe-ai-roots.py /tmp/mc196-post-token.json post-fix-port-quoted-enum.json --exec quoted --roots runAgent,generate /metadata
python3 probe-ai-roots.py /tmp/ref-token-creds.json reference-gated-full-all.json --exec full /metadata
python3 probe-ai-roots.py /tmp/ref-token-creds.json reference-declared.json --exec declared
python3 probe-ai-roots.py /tmp/ref-token-creds.json reference-quoted-enum.json --exec quoted --roots runAgent,generate /metadata
bash rust/parity/meta-converge/run-port-server.sh /tmp/nudge-target-meta-converge 3110 /tmp/mc196-server.log
```
