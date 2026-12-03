# HANDOFF — toolcall-seam lane (task #203)

Everything here needs a file this lane does not own. Nothing was applied: the worktree's
`rust/crates/server/src/metadata/**` is untouched (`git status --porcelain` in this lane lists only
`ai/answer.rs`, `query/entry/graphql.rs`, and `parity/toolcall-seam/`).

## 1. The 8 sibling roots need `metadata/api/handlers.rs` (forbidden here)

Measured on the read-only reference (`http://127.0.0.1:3001`, capture
`roots-reference.json`, empty-selection probes `mutation { <root> }`):

| root | core `/graphql` | metadata `/metadata` |
| --- | --- | --- |
| `answerToolCall` | **present** | absent |
| `createChatThread` | absent | present |
| `openDirectMessage` | absent | present |
| `sendChatMessage` | absent | present |
| `retryChatMessage` | absent | present |
| `stopAgentChatStream` | absent | present |
| `runAgent` | absent | present |
| `generate` | absent | present |
| `stopGenerate` | absent | present |

So the chat-stream / stop roots are `@MetadataResolver` roots upstream and must NOT be added to the core
plane. They are already declared as metadata stub roots (`service.rs:11502`, `:11787`, `:11907`,
`:11997`, `:12037`, `:12062`, `:12162`, `:12167`) and `ai/mod.rs:23-30` already routes all eight into the
real runtime — but `handlers.rs:254` (`name if super::service::stub_root(name).is_some() => stub_root(ctx)`)
catches them first, so `/metadata` answers them with the declared default and the runtime never executes.
Registering them on core is therefore wrong; registering them on metadata is one arm, and it has to sit
above that fall-through:

```diff
--- a/rust/crates/server/src/metadata/api/handlers.rs
+++ b/rust/crates/server/src/metadata/api/handlers.rs
@@ -251,7 +251,13 @@
         "addQueryToEventStream" if !ctx.is_query => add_query_to_event_stream(ctx).await,
         "removeQueryFromEventStream" if !ctx.is_query => remove_query_from_event_stream(ctx).await,
         "chatThread" if ctx.is_query => crate::ai::dispatch(ctx).await,
+        "createChatThread" | "openDirectMessage" | "sendChatMessage" | "retryChatMessage"
+        | "stopAgentChatStream" | "runAgent" | "generate" | "stopGenerate"
+            if !ctx.is_query =>
+        {
+            crate::ai::dispatch(ctx).await
+        }
         name if super::service::stub_root(name).is_some() => stub_root(ctx).await,
         _ => Err(GraphQlError::validation(format!(
             "Cannot query field \"{operation_name}\" on type."
```

`git apply --check` against this worktree's tip: passes (`-p1` from the repo root, i.e. the same prefix as
`rust/parity/ai/registration-patch-2.txt`). `rustfmt` will want the or-pattern wrapped; run
`cargo fmt --all` after applying.

`rust/parity/ai/registration-patch-2.txt` still contains this same hunk and applies unchanged; steps 3 and
4 of that note (SDL block + introspection specs) must be dropped — see §2.

## 2. Do not add `answerToolCall` to the metadata plane or to the SDL

Measured on the reference, same capture:

- `/metadata` rejects the root: `Cannot query field "answerToolCall" on type "Mutation".` — so it must not
  enter `service.rs`'s stub registry, and the `ROOT_FIELDS`/SDL legs that would publish it on metadata keep
  the port divergent.
- The core plane **executes** the root but does not **publish** it: `__type(name: "Mutation")` returns 418
  fields with `answerToolCall` absent, and `__type(name: "AnswerToolCallInput")` and
  `__type(name: "AnswerToolCallResult")` both return `data.__type = null`. The root is reachable through the
  schema-less core resolver only. Adding the SDL block from the handover note would move the port's
  published Mutation field count away from 418 and manufacture divergence, which is why this lane registers
  execution and pins the absence instead (tests
  `the_core_plane_keeps_the_answer_root_on_the_mutation_type_only` in `ai/answer.rs`,
  `the_core_plane_keeps_the_answer_root_out_of_the_introspection_specs` in `query/entry/graphql.rs`).

## 3. Rows the core-workflows / meta-converge owner inherits

- `handlers.rs:255-257` and `:278-280` reject an unknown metadata root with `Cannot query field "X" on type.`
  — the reference words the same class `Cannot query field "X" on type "Mutation".` (type name present, and
  with `locations`). Two-sided capture needed before touching it; the core plane now matches this wording
  (`graphql.rs` `cannot_query_core_field`, with locations).
- The reference validates metadata-root arguments positionally per operation kind; the `if !ctx.is_query`
  guards above mean a Query-op `query { createChatThread }` still falls into `stub_root`, which returns its
  declared default rather than a validation error. Not measured two-sided on this lane.
- `schema.rs:1231-1236` / its pin at `:1713` were left untouched (owned elsewhere); this lane does not need
  them — the seam is `query/entry/graphql.rs` only.

- Ledger row B5: the reference refuses `createFileUpload` / `completeFileUpload` / `abortFileUpload` on core
  (`reference-sibling-roots.json` `/graphql`) while the port executes them there (`graphql.rs:3588-3590`,
  measured live in `port-main-baseline.json`). Moving them is the same `handlers.rs` dispatcher file:
  `createFileUpload` and `completeFileUpload` are live on `/metadata` (result types `FileUploadTarget!` and
  `FileWithSignedUrl!`), `abortFileUpload` is published on neither plane. Not touched here.
