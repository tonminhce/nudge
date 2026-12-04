# #310 core half + #288 keep-decision (batch AB queue items 2, 3, 4)

Acceptance artifact: `rust/parity/backend/api-surface-diff-2026-12-04-e7ec2eb7-seeded.json`. The rows
this note covers are quoted verbatim in `ledger-rows.txt`.

## Item 3 - the two `deprecation-unmeasurable` / `type-absent` rows

| ledger example | what the artifact said | measured live on `:3001` before the change |
| --- | --- | --- |
| `type-absent:RichText` | "the reference's type RichText is absent from the port's `core` surface" | the port DID publish `RichText` with `markdown`, `tiptap`; only `blocknote` was missing |
| `type-absent:RichTextFilterInput` | same family, second example | the port had no `RichTextFilterInput` and no `StringFilter` |

The premise in the brief ("Do not publish a blocknote field - the reference exposes markdown+tiptap
only") is the reference's **default view**. Measured both views on both sides
(`views-default-vs-deprecated.json`):

| leg | reference default | reference `includeDeprecated:true` |
| --- | --- | --- |
| `/graphql RichText.fields` | markdown, tiptap | **blocknote (isDeprecated=true)**, markdown, tiptap |
| `/graphql RichTextFilterInput.inputFields` | markdown, tiptap | **blocknote (isDeprecated=true)**, markdown, tiptap |

The port's own runtime message names the same three sub-fields: asking `where: {bodyV2: "x"}` answers
`BAD_USER_INPUT: Sub field "0" not found for composite type: RICH_TEXT. Available sub fields:
blocknote, markdown, tiptap.` on both sides (`rich-text-where-runtime-two-sided.json`), and the
reference accepts the object-shaped filter (`{bodyV2: {markdown: {eq: ...}}}`) with the same answer as
the port. So `blocknote` is published with the family's existing `@deprecated` reason, which
`input_field_deprecation` (query/entry/schema.rs:1160) already stamps for every `RichText*` type - the
port already shipped deprecated `blocknote` on `RichTextCreateInput`/`RichTextUpdateInput`/
`RichTextGroupByInput`/`RichTextOrderByInput`.

Declared:
- `RichText` OBJECT `blocknote: String @deprecated`, `markdown: String`, `tiptap: String`
  (query/entry/graphql.rs:4729)
- `StringFilter` INPUT_OBJECT, 14 input fields in the reference's order
  (query/entry/graphql.rs:4793)
- `RichTextFilterInput` INPUT_OBJECT `blocknote`/`markdown`/`tiptap` -> `StringFilter`, blocknote
  deprecated (query/entry/graphql.rs:4801)
- printed SDL gains `input StringFilter` and `input RichTextFilterInput` next to the existing
  `input UUIDFilter` / `input DateTimeFilter` (query/entry/schema.rs:262)

Two names stay separate as instructed: `/metadata` calls the type `RichTextBody`, `/graphql` calls it
`RichText`. Nothing under `metadata/**` was touched.

## Item 2 - `op-extra` / `extra-op:abortFileUpload` (core/Mutation, Boolean!)

Decision: **keep**. Measured census (`upload-root-census.json`, `abort-family-census.json`):

| side | plane | Mutation roots | roots matching upload/abort/cancel/discard/expire/revoke |
| --- | --- | --- | --- |
| reference | `/graphql` | 418 | 0 |
| reference | `/metadata` | 309 | 15 (`createFileUpload`, `completeFileUpload`, ... no abort) |
| port | `/graphql` | 410 | 3 (`createFileUpload`, `completeFileUpload`, `abortFileUpload`) |
| port | `/metadata` | 309 | 15 |

There is no equivalent root under another name: the reference answers zero hits for the
abort/cancel/discard/expire/revoke family on the core plane. Removing the port root would break the
shipped caller (`front-core/src/file_upload.rs:16`, `:402`, `:407`, `:415` and
`front-app/src/file_field.rs:718`), and the abort path already has DB pins
(`the_abort_file_upload_graphql_mutation_cancels_unattached_files_only`,
`..._denies_a_co_workers_upload`). The keep is pinned by
`the_abort_file_upload_core_root_keeps_the_shape_its_caller_sends`.

## Item 4 - #288

`#288` (the `float-at-first` coercion divergence) landed on this branch in `32bc52e3`, which is an
ancestor of the current tip. Proof on the tip:
- pin `a_fractional_integer_connection_argument_answers_the_measured_database_text` present in
  `query/entry/graphql.rs`, and named in three tracked gate harness logs
  (`rust/parity/batch-x/gate-2026-12-04/gate-test.log`,
  `rust/parity/batch-y/gate-2026-12-04-round3/gate-Y3-harness.log`,
  `rust/parity/batch-z/gate-2026-12-04/harness.log`)
- the acceptance artifact scores the leg closed: `graphqlCoercion.divergentComparisons = 0` with
  `baselineDivergentComparisons = 3`, `rowsEmitted = 0`, cases
  `float-at-first`/`literal-list-at-first`/`list-at-offset`.

## Measured residuals this batch does not close

Counts from `filter-input-census.json` and `filter-set-census.json`, captured against the reference on
`:3001` and the lane server on `:3091` before the change:

Measured live on both sides after the change (`filter-census-after.json`, `core-type-diff-after.json`),
not derived from the diff:

| family | reference | port before | port after (measured) |
| --- | --- | --- | --- |
| core-plane type names total | 664 | 632 | 648 |
| reference-only type names | - | 48 | **32** |
| `*FilterInput` types | 46 | 38 | **40** |
| `*Filter` scalar-filter types | 26 | 2 (`UUIDFilter`, `DateTimeFilter`) | 3 (`StringFilter` added) |
| `*EnumFilter` types | 16 | 0 | 0 |
| cursor helpers (`Cursor`, `ConnectionCursor`) | 2 | 0 | 0 |

`*FilterInput` reads 40 rather than the 39 the diff alone predicts because the merged main tip also
declared `ProbeFilterInput`. Sixteen reference-only names closed: `StringFilter` and
`RichTextFilterInput` from this change, the fourteen `Probe*` names from the merged main commits.
The remaining 32 are: 16 `*EnumFilter`, 7 `*FilterInput` (`Actor`, `Address`, `Currency`, `Emails`,
`FullName`, `Links`, `Phones`), 7 `*Filter` (`Array`, `BigFloat`, `Boolean`, `Float`, `Int`,
`RawJson`, `TSVector`), and 2 cursor helpers.

Still open, with the measured leg:
1. reference-only `*FilterInput` (8): `ActorFilterInput`, `AddressFilterInput`, `CurrencyFilterInput`,
   `EmailsFilterInput`, `FullNameFilterInput`, `LinksFilterInput`, `PhonesFilterInput`,
   `ProbeFilterInput`.
2. the per-object filter field mapping: the reference types `NoteFilterInput.bodyV2` as
   `RichTextFilterInput`; the port types it `JSON`. The mapping is produced by
   `group_by_filter_input_fields` (query/entry/schema.rs:642) where every non-relation field becomes
   `JSON`, and the same function feeds the printed SDL (query/entry/schema.rs:397). Rewiring it needs
   the reference's 26-type `*Filter` family (measured in `filter-census-after.json`), otherwise the
   printed SDL references types that are not
   declared - left for the next batch rather than half-wired here.
3. `input_type_ref` (query/entry/graphql.rs:4348) resolves an unknown type name through `named_type`
   (:4284) which hardcodes `kind: "OBJECT"`. So any input field whose value is another INPUT_OBJECT -
   including the per-object `{Type}FilterInput` cross-references emitted at query/entry/graphql.rs:5477
   - publishes `kind: OBJECT` where the reference publishes `INPUT_OBJECT`. `RichTextFilterInput` is
   built with an explicit `schema_type("INPUT_OBJECT", "StringFilter")` to avoid inheriting that; the
   shared helper was not changed because it feeds every composite Create/Update input.
4. the `includeDeprecated` default: the reference hides deprecated members when the argument is false
   (measured on both `fields` and `inputFields`); the port publishes them regardless
   (`views-default-vs-deprecated.json`). That is the deprecation family the batch ledger already
   tracks, not this row.

## FLIP evidence

Each flip is a one-line break of the production writer; the pin must answer `101` with a real diff and
`0` after a byte-exact restore. Base leg measured green first (`base-green.log`: `PIN_RC=0`, 2 passed,
`GRAPHQL_RC=0`, 77 passed, `CHECK_RC=0`, `FMT_CHECK_RC=0`). Suite log: `flip-suite.log`.

| flip | site | break | RC | compile errors | FAILED | ENOSPC | assert line | what the failure message names |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| F1 | graphql.rs:4798 | `"name": "StringFilter",` -> `"name": "StringFilterZ",` | 101 | 0 | 1 | 0 | `:7929` | StringFilter published the wrong kind: null   left: None  right: Some("INPUT_OBJECT") |
| F2 | graphql.rs:4788 | `input_value_entry("startsWith", …)` -> `startsWithZ` | 101 | 0 | 1 | 0 | `:7963` | left: ["eq", "gt", "gte", "in", "lt", "lte", "neq", "startsWithZ", "endsWith", "like", " |
| F3 | graphql.rs:4804 | `(String::from("blocknote"), String::from("StringFilter"))` -> `blocknoteZ` | 101 | 0 | 1 | 0 | `:8008` | left: ["blocknoteZ", "markdown", "tiptap"]  right: ["blocknote", "markdown", "tiptap"] |
| F4 | graphql.rs:4802 | `String::from("RichTextFilterInput"),` -> `RichTextFilterInputZ` | 101 | 0 | 1 | 0 | `:7929` | RichTextFilterInput published the wrong kind: null   left: None  right: Some("INPUT_OBJE |
| F5 | graphql.rs:4813 | `schema_type("INPUT_OBJECT", "StringFilter")` -> `named_type("StringFilter")` | 101 | 0 | 1 | 0 | `:8013` | left: String("OBJECT")  right: "INPUT_OBJECT" |
| F6 | schema.rs:262 | `input StringFilter {` -> `input StringFilterZ {` (printed SDL) | 101 | 0 | 1 | 0 | `:8025` | thread 'query::entry::graphql::tests::the_core_plane_declares_the_rich_text_filter_famil |
| F7 | schema.rs:1167 | `type_name.starts_with("RichText")` -> `false` (deprecation rule) | 101 | 0 | 1 | 0 | `:7952` | left: Bool(false)  right: Bool(true) |
| F8 | graphql.rs:5272 | `"fileId",` -> `"fileIdZ",` (abortFileUpload arg) | 101 | 0 | 1 | 0 | `:7904` | abortFileUpload gained or lost an argument the shipped caller never sends   left: ["file |

`GREEN_RC=0` with `test result: ok. 2 passed; 0 failed` after all eight restores, `RESTORES=16`
(byte-exact, `filecmp` shallow=False), and the worktree read clean against the commit afterwards.
F1 and F4 share the assert line `:7929` because both go through the same `published()` helper, but their
messages name different types (`StringFilter published the wrong kind: null` vs
`RichTextFilterInput published the wrong kind: null`).

