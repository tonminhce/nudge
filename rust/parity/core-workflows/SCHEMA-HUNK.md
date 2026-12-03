# `query/entry/schema.rs` hunk — handed off, deliberately NOT landed

Branch: `feature/core-workflows`. Only the `47c2f951` commit carries this file change; it is the lane's
sole content that main does not already have (`git diff --stat main feature/core-workflows --
rust/crates/server/src/query/entry/schema.rs` = 9 lines, +8/-1). Recorded here so the batch owner can
see the shape without reopening the branch, and so nobody re-adds it.

## The patch

```diff
@@ -255,6 +255,8 @@ impl WorkspaceSchema {
         sdl.push_str("type FileWithSignedUrl {\n  id: UUID!\n  path: String!\n  size: Float!\n  createdAt: DateTime!\n  url: String!\n}\n\n");
+        sdl.push_str("input AnswerToolCallInput {\n  threadId: UUID!\n  toolCallId: String!\n  response: JSON!\n  modelId: String\n}\n\n");
+        sdl.push_str("type AnswerToolCallResult {\n  streamId: String\n}\n\n");
@@ -523,6 +525,7 @@ impl WorkspaceSchema {
         sdl.push_str("  abortFileUpload(fileId: String!): Boolean!\n");
+        sdl.push_str("  answerToolCall(input: AnswerToolCallInput!): AnswerToolCallResult!\n");
@@ -1466,7 +1469,11 @@ mod tests {
-        assert!(sdl.contains("type Mutation {\n  createFileUpload(...)\n  completeFileUpload(...)\n  abortFileUpload(...)\n"));
+        assert!(sdl.contains("type Mutation {\n  createFileUpload(...)\n  completeFileUpload(...)\n  abortFileUpload(...)\n  answerToolCall(input: AnswerToolCallInput!): AnswerToolCallResult!\n"));
+        assert!(sdl.contains("input AnswerToolCallInput {\n  threadId: UUID!\n  toolCallId: String!\n  response: JSON!\n  modelId: String\n}"));
+        assert!(sdl.contains("type AnswerToolCallResult {\n  streamId: String\n}"));
```

The elided literals are byte-exact in `47c2f951`; the full text is `git show 47c2f951 --
rust/crates/server/src/query/entry/schema.rs`.

## Why it must not land

1. **The declaration is not what makes the root reachable.** The core entry validates membership and
   variable rules only (`query/entry/graphql.rs:365`), not the SDL, so the dispatch arm alone executes the
   root. main proves this: `git show main:rust/crates/server/src/query/entry/schema.rs` contains **zero**
   `AnswerToolCallInput` occurrences, yet main carries the seam in `query/entry/graphql.rs` — the 8-name
   `CORE_ROOT_FIELDS` at `:3584`, the gate `core_root_field` at `:3596`, the
   `"answerToolCall" if !is_query` arm at `:3677`, and 10 `answerToolCall` occurrences in that file.
2. **The only effect of declaring it is introspection output, and the reference has none.** Measured on
   the live reference core `/graphql`: `__type(name: "Mutation")` answers 418 fields with no
   `answerToolCall`, and `__type(name: "AnswerToolCallInput")` / `__type(name: "AnswerToolCallResult")`
   both answer `null` (`rust/parity/ai/answer-core-reference-2026-12-03.json`). The port without the
   declaration matches: 410 fields, root absent, both type lookups `null`, on the pre- and post-`#203`
   builds alike. Declaring the root therefore publishes a name the reference hides — new divergence, not
   parity. That is also why step 4 of `rust/parity/ai/registration-patch-2.txt` was skipped: see
   `rust/parity/ai/answer-core-2026-12-03.md`, verdict 3.
3. **It collides with main's stricter Mutation pin.** main's `the_sdl_declares_the_upload_mutation_contract`
   asserts a Mutation block ending at `abortFileUpload` (two `abortFileUpload(fileId` occurrences: the SDL
   line and the pin literal). Landing this hunk without editing that literal makes main's own test red;
   editing the literal to accept a fourth root is exactly the relaxation the #203 brief forbade.

## If a future lane wants it anyway

The prerequisite is a two-sided capture showing the reference exposing `answerToolCall` in core
introspection — today it does not. Absent that, the root belongs on the dispatch path only, which main
already implements, and the omission from introspection is pinned in-process by
`query::entry::graphql::tests::the_core_schema_keeps_answer_tool_call_out_of_introspection`
(`graphql.rs:5968`), which asserts the Mutation spec carries `createFileUpload`, omits `answerToolCall`,
and declares neither `AnswerToolCallInput` nor `AnswerToolCallResult`.

## Repro

```
git -C .worktrees/core-workflows show 47c2f951 -- rust/crates/server/src/query/entry/schema.rs
git show main:rust/crates/server/src/query/entry/schema.rs | grep -c AnswerToolCallInput   # 0
git show main:rust/crates/server/src/query/entry/graphql.rs | grep -c answerToolCall       # 10
python3 rust/parity/ai/probe-answer-core.py http://localhost:3001 <token> <host> /tmp/out.json
```
