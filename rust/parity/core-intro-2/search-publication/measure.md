# core-intro-2 / search-publication (2026-12-05)

Block A of the core-plane operation contract. Every number here came from a probe against the live
reference (`http://127.0.0.1:3001`, read-only) or from the published instrument; nothing is derived
from what the diff adds.

## The measured contract, before the change

From `rust/parity/batch-ba/measure-ledger-ba.log` (tip `31cf5e7f`, `MEASURE_RC=0`):

| leg | value |
| --- | --- |
| reference core published roots | `{'Query': 116, 'Mutation': 418}` = 534 |
| port core published roots | `{'Query': 118, 'Mutation': 420}` = 538 |
| core coverage | ops 534/534, args 1296/1296, argOrder 268/268, dtoFields 15226/15226, dtoTypes 534/534 |
| core rows emitted | 4, all `op-extra` (`rows so far 4` before the type-name leg added 0) |
| `op-missing` on core | 0 |
| ledger | 29 rows / 29 groups / 0 gaps |

So the brief's ask "every reference core operation the port refuses is a row" measures as an **empty
set**: the port already publishes a superset of the reference's 534 core operations, and the two
removals this lane made (`abortFileUpload`, `currentWorkspace`) are what took `op-extra` 6 -> 4.
The `introspection` family is also absent from the published block now (it closed from the
behaviour-scored instrument leg, not from a product change).

## The two shapes inside those 4 rows

`probe.py` and `probe-hidden.py` (both in this directory, outputs in `ref-core-search.json` and
`ref-hidden-set.json`) separate roots the reference **hides but serves** from roots it **refuses**:

| reference core, `POST /graphql` | answer |
| --- | --- |
| `search(searchInput: "zz-never-seeded", limit: 1) { edges { node { __typename } } pageInfo { hasNextPage } }` | `{"data":{"search":{"edges":[],"pageInfo":{"hasNextPage":false}}}}` HTTP 200 |
| `search(searchInput: "x") { totalCount }` | `Cannot query field "totalCount" on type "SearchResultConnection".` |
| `search(term: "x") { __typename }` | `Unknown argument "term" on field "Query.search".` |
| `recordPermissions(targets: []) { canUpdate }` | `Cannot query field "recordPermissions" on type "Query".` |
| `createFileUpload(filename:"x", size:1, fileFolder:"IMAGES") { id }` | `Cannot query field "createFileUpload" on type "Mutation".` |
| `/metadata` with the valid search document | `Cannot query field "search" on type "Query".` |

And the publication side, same token:

| name | in `__schema.types` | `__type(name:)` | reference |
| --- | --- | --- | --- |
| `search` root (of 116 Query fields) | - | - | not published, still executed and validated |
| `SearchResultConnection` | no | null | hidden |
| `SearchResultEdge` | no | null | hidden |
| `SearchResultPageInfo` | no | null | hidden |
| `SearchRecord` | no | null | hidden |
| `ObjectRecordFilterInput` | no | null | hidden |
| `FilterIs` | **yes** (ENUM) | ENUM | published, must stay |
| `PageInfo` / `DateTime` / `Query` / `Mutation` | yes | - | published |
| `User` | **no** | - | the reference core publishes no `User` type |

`ObjectRecordFilterInput` unpublished on the reference core is also recorded independently in
`rust/parity/core/verb-allowance-2026-12-05/ci-type-inventory.json` (`/core/wanted`,
`published: false`).

The probe enumerated eleven hidden names on the reference core, not six. Six belong to the search
family; the sixth is `SearchResultType`, and
`grep -rn SearchResultType rust/crates/server/src/query/entry/` returns **0** lines - the port never
declared it, so there is nothing to hide and the const stays at the five names the port publishes.
The other five
(`FileUploadTarget`, `FileWithSignedUrl`, `RecordPermissionsInput`, `RecordPermissionsResult`,
`RecordTargetInput`) are hidden on the reference because their roots are refused there. This lane
still publishes those three roots, so hiding their types would leave a published field naming types
the schema says do not exist - they move with the root, in the front-repoint batch.

No published reference root uses `ObjectRecordFilterInput`: the record roots take per-object inputs
(`companies.filter: CompanyFilterInput`, `people.filter: PersonFilterInput`,
`notes.filter: NoteFilterInput`), which is what the port already emits
(`query/entry/graphql.rs:5208` uses `format!("{type_name}FilterInput")`). So hiding it strands no
published field.

## The change

`query/entry/graphql.rs` only (this lane's file):

- `CORE_HIDDEN_INTROSPECTION_FIELDS` = `["search"]`, `CORE_HIDDEN_INTROSPECTION_TYPES` = the 5
  hidden names, applied in `visible_introspection_spec`, which now feeds all three publication
  paths: `__schema.queryType.fields`, `__schema.types`, and `__type(name:)`.
- `schema_type_specs()` is untouched, so the arg/filter contract the reference still enforces stays
  validator-visible and the dispatch is untouched: `classify_root` keeps its guarded string form
  `root_field == "search"` (`query/entry/schema.rs:1844`) and the resolver keeps
  `if field.name == "search"` (`query/entry/graphql.rs:1038`). Both spellings the arm census checks
  are therefore still present for a root that is now unpublished, exactly like the reference's
  `coreWorkflows` / `answerToolCall` pair in `CORE_ROOT_FIELDS`.
- Pins: `the_core_schema_hides_the_search_family_because_the_reference_publishes_neither_the_root_nor_the_types`
  and `the_search_root_stays_served_and_validator_visible_although_the_core_schema_hides_it`
  (`query/entry/graphql.rs`, after `the_core_root_catalog_matches_the_roots_the_handler_serves`).
- The hide pin walks its own literal `MEASURED_HIDDEN_SEARCH_FAMILY` (`query/entry/graphql.rs:13570`)
  rather than `CORE_HIDDEN_INTROSPECTION_TYPES`, because a pin that iterates the constant it is
  supposed to constrain stays green when the constant is narrowed - the flip would have nothing to
  bite. The third pin, `the_core_hide_list_only_covers_names_measured_hidden_on_the_reference_core`,
  closes the other direction: a name may only enter the hide list if
  `ref-core-schema-full.json` measured it absent from the reference's 664 published core types.

## Premise corrected in an existing pin

`core_schema_types_answer_carries_no_schema_field_names` required `ObjectRecordFilterInput` in the
port's `__schema.types` answer. That requirement is contradicted by the live reference (row above),
so the entry became `FilterIs`, a type the reference does publish on core. No assertion was removed:
the leg still requires five named types and still refuses `__Schema` field-name leakage.

Still open, measured, not fixed here: that same list requires `User`, which the reference core does
**not** publish. There is no `type-extra` leg in `rust/tools/api-surface-diff.py` (the type-name leg
only scores reference types the port lacks: 32 `type-missing` rows closed in batches AK/AL), so the
port's extra core types are invisible to the ledger. Adding that leg is a `rust/tools/**` change,
owned by the auth lane under this brief, so it is reported rather than done.

## The 3 rows this lane cannot close, and why

`recordPermissions`, `createFileUpload`, `completeFileUpload` are refused by the reference core at
validation, so port parity means refusing them on core too. The port's own shipped front reads all
three from the core endpoint:

- `front-app/src/record_merge.rs:30` (`RECORD_PERMISSIONS_QUERY`)
- `front-core/src/file_upload.rs:13` and `:14` (`CREATE_FILE_UPLOAD_MUTATION`,
  `COMPLETE_FILE_UPLOAD_MUTATION`), consumed at `:277`, `:293`, `:317`, `:339`
- `front-core/src/query_builder.rs:298` (`search`), sent with `Endpoint::Core` at
  `front-core/src/search.rs:57`

Dropping the root before those callers move to `/metadata` is the regression the brief forbids. The
three roots are already armed on the port's metadata plane (`metadata/api/service.rs:2364` matches
`createFileUpload`/`completeFileUpload`), and the reference declares all three on metadata
(`metadata/Query` 163 roots has `recordPermissions`, `metadata/Mutation` 309 has
`createFileUpload` + `completeFileUpload`), so the closure path is a front repoint plus removing the
`field_entry` publication, which needs `front-app/**` and the rest of `front-core/src/file_upload.rs`
- neither is this lane's file.

## The complete published universe, measured after the first pass

`probe-schema-full.py` (same directory, output `ref-core-schema-full.json`) takes the whole
`__schema` answer instead of a named subset, because the brief's `introspection` row cannot be closed
against a list the probe never enumerated.

| leg | live reference |
| --- | --- |
| `/graphql` published types | **664** - 173 OBJECT, 455 INPUT_OBJECT, 23 ENUM, 13 SCALAR |
| `/graphql` root fields | **116** Query, **418** Mutation |
| `/metadata` published types | **730** |
| types on both planes | **31** (`Query`, `Mutation`, `PageInfo`, `DateTime`, `ConnectionCursor`, `UUID`, `JSON`, `WorkspaceMember`, the 8 `__*` meta types, 5 scalars, …) |

So the two planes are near-disjoint (633 core-only, 699 metadata-only). Any type name outside those
664 is invisible to the ledger, since the differ has no `type-extra` leg.

Where the 11 hidden-on-core names actually went:

| name | on `/metadata`? | meaning |
| --- | --- | --- |
| `FileUploadTarget`, `FileWithSignedUrl`, `RecordPermissionsResult`, `RecordTargetInput` | **yes** | a plane move - the root belongs on `/metadata`, so the type moved with it |
| `SearchRecord`, `SearchResultConnection`, `SearchResultEdge`, `SearchResultPageInfo`, `SearchResultType`, `ObjectRecordFilterInput` | **no** | hidden from introspection on *both* planes while `search` still executes on core |
| `RecordPermissionsInput` | **no** | the reference declares no such type anywhere - my first probe guessed the name |

Corrections this enumeration forced:

- the port already names the enum `WorkflowRunStatusEnum` (`query/entry/graphql.rs:8739`), the same
  name the reference publishes, so the `Enum`-suffix family is not a divergence;
- the port already types cursors as `ConnectionCursor` (`query/entry/graphql.rs:4697-4698`, pinned at
  `:13977`), so the residual recorded against the earlier lane run is closed;
- `recordPermissions` is hidden on core *publication* too, not merely refused at validation, so the
  pin message in `the_core_schema_hides_the_search_family…` now says why the port still publishes it
  (the shipped front reads it from `/graphql`) instead of implying the reference publishes it;
- the remaining port-side extra that no ledger leg scores is `User`
  (`query/entry/graphql.rs:5421`): the reference core publishes no type containing `User` at all
  (`user-ish core: []`), it is metadata-only. `ObjectRecordFilterInput` was the second such name and
  this change removes it.

## Restated on the published batch BE tip (`db4cd007`, merged as `525a7646`)

`rust/parity/batch-be/measure-ledger-be.log` (`MEASURE_RC=0`) moved the denominators, so the
expectation below is keyed to these numbers rather than the batch BA ones:

| leg | value on the BE tip |
| --- | --- |
| reference core | `types=656 roots={'Query': 116, 'Mutation': 418}` |
| port core | `types=672 roots={'Query': 118, 'Mutation': 420}` |
| core coverage | 534/534 operations, `/metadata` 477/477 |
| `handDispatched` | 5, `unpublished=['coreWorkflows', 'answerToolCall']` (no `op-unpublished` row) |
| ledger | **23 rows / 23 groups / 0 gaps** = 19 `rest route-extra` + 4 `core op-extra` |

The 664 in this file reconciles exactly: the differ excludes the 8 `__*` meta types, and
664 − 8 = 656, while both sides agree on the roots (116 / 418). The capture holds 664 unique names
and 730 metadata names with no duplicates, so the gap is methodology, not measurement.

## BLOCK B, the static half

`arm-census.sh` (same directory, output `arm-census.txt`) greps the declaration surface for every
core-plane operation and reports one line number per spelling, so it runs inside a build hold. Each
reported line was read back before this was written.

| root | catalog | arm | dispatch | classify | publish | hide |
| --- | --- | --- | --- | --- | --- | --- |
| `recordPermissions` | yes | :3988 | - | - | :5177 | - |
| `coreWorkflows` | yes | :3991 | - | - | **none** | - |
| `createFileUpload` | yes | :3994 | - | - | :5359 | - |
| `completeFileUpload` | yes | :4014 | - | - | :5369 | - |
| `answerToolCall` | yes | :4018 (`if !is_query`) | - | - | **none** | - |
| `search` | **none** | **none** | :1038 | schema.rs:1844 | :5158 | :5717 |

Two things fall out of it. The census's two `publish = none` rows are exactly the instrument's
`unpublished=['coreWorkflows', 'answerToolCall']` line in `rust/parity/batch-be/measure-ledger-be.log`,
so the static reading reproduces what the differ measures - the arm census and the ledger agree. And
this change adds no core operation, so no new spelling is owed: the root that left publication keeps
both forms the census checks (the guarded dispatch at `graphql.rs:1038` and the classification test at
`schema.rs:1844`), which is what `the_search_root_stays_served_and_validator_visible…` asserts with
line-level evidence rather than a name count.

## Expectation stated before measuring

For the folded tip, with `SYNC_UI_PARITY=0` and a redirected `OUT_DIR` on this lane's own port:

- `op-extra` 4 -> **3** (the `SearchResultConnection!` row disappears; the three upload/permission
  rows stay, because their roots are still published for the shipped front).
- ledger **23 -> 22 rows / 22 groups**, `measurementGaps` stays **0**, `dataDerived` stays **0**.
- reference denominators unchanged: ops 534/534, args 1296/1296, dtoTypes 534/534, types 656.
- port published roots `{'Query': 118, 'Mutation': 420}` -> `{'Query': 117, 'Mutation': 420}`, and
  the differ's port core `types=672` -> **667** (the five hidden names leave the published answer).
- **no** new `op-missing`, `op-unpublished`, `type-missing`, `arg-*` or `rest-*` row. The reference
  publishes neither the root nor the types, so hiding them cannot open a `missing` leg, and
  `op-unpublished` requires the reference to declare the root.
- if the measurement lands anywhere else, that difference is the finding.

## Measured verdict on the folded tip (`847e56a0`, 2026-12-05)

Log `/tmp/ci-search-hide-2026-12-05.log`, per-leg logs in `/tmp/ci-search-hide-2026-12-05/`, ledger
artifact pair kept in `/tmp/ci-search-hide-2026-12-05/keep/`. `CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection`,
private redis :6498, `rust/target` untouched, `rust/UI_PARITY.md` untouched (`SYNC_UI_PARITY=0`).

| leg | value |
| --- | --- |
| build | `BUILD_RC=0 errors=0`, `LIST_LINES=2702` |
| pins | **23/23** green, each `running 1 test` + `test result: ok. 1 passed; 0 failed` |
| clippy | `CLIPPY_RC=0 checking=1 errors=0 warnings=0` under `-D warnings` |
| fmt | `FMT_RC=0`, log 0 bytes |
| ledger | `LEDGER2_RC=0` - **22 rows / 22 groups / api 22 / data 0 / gaps 0** |
| byKind | `op-extra 3` (was 4), `route-extra 19` (unchanged), nothing else |
| port core roots | `{'Query': 117, 'Mutation': 420}` - the `Query` count fell by exactly one |
| reference core roots | `{'Query': 116, 'Mutation': 418}` - unchanged |
| port core types | **667** (was 672), reference core types **656** unchanged |
| core coverage | args 1296/1296, argOrder 268/268, `/metadata` ops 477/477 |

Every number in the pre-stated expectation landed: `op-extra` 4 -> 3, ledger 23 -> 22 rows and groups,
port `Query` 118 -> 117, port core types 672 -> 667, gaps 0, data 0, and no new row of any other kind.
The 3 surviving `core/` rows are the `recordPermissions` / `createFileUpload` / `completeFileUpload`
trio this lane cannot drop while the shipped front reads them from `/graphql`.

Two instrument facts worth keeping:

- a redirected `OUT_DIR` is not enough on its own. `fidelity_selftest` reads its own inputs from
  `OUT_DIR` (`differ-fidelity-probe-2026-12-03.json`, `differ-fidelity-dispatch-fixture.rs`, the
  framing hand-capture, and it walks `api-surface-diff-*-seeded.json` as render fixtures), so the first
  redirected run failed with `FAIL fidelity selftest: missing live capture`. The canonical
  `rust/parity/backend/` copies were **copied aside** into `/tmp/ci-ledger-out/`; nothing in the shared
  directory was written.
- flip F1 as first written is **not a verdict**. Emptying the field const to `[&str; 0]` collides with
  the tripwire pin's `assert_eq!` against a `[&str; 1]` literal, so cargo died with
  `error[E0277]: can't compare [&str; 0] with [&str; 1]` at `graphql.rs:13680` and the leg reported
  `rc=101 running=0 result_line=NONE` - the test never ran. F2/F3/F4 are real reds
  (`rc=101` with `test result: FAILED. 0 passed; 1 failed`, each restore leg back to `ok`, dirty 1 -> 0
  across the `git checkout --`), and F1 is re-derived as a same-length name drift so the file still
  parses and the red can only come from behaviour.

### F1 re-derived, then measured (phase 4)

The drift form is `CORE_HIDDEN_INTROSPECTION_FIELDS: [&str; 1] = ["search-unpublished-root-name-drift"]`
- same array length, so the tripwire's `assert_eq!` still compiles and can only fail on content.
Helper `/tmp/ci-f1b-flip.py` (exact literal replace, refuses unless the line occurs once, prints the
rewritten line), log stamps `P4_*` in the same file.

| stamp | value |
| --- | --- |
| flip proof | `drift_hits=1 dirty=1` on `graphql.rs:5717`, and `compiled=1` in the leg log - the recompile read the flipped tree |
| hide pin | `rc=101 running=1 failed=1` `test result: FAILED. 0 passed` |
| the assertion that fired | `graphql.rs:13558` - `the reference publishes 116 core Query roots and none of them is \`search\`: ["search", "recordPermissions"]` |
| tripwire pin | `rc=101 running=1 failed=1`, `graphql.rs:13680` - `left: ["search-unpublished-root-name-drift"] right: ["search"]` |
| after revert | `drift_hits=0 dirty=0`, both legs `rc=0 test result: ok. 1 passed` |

So the published `search` root reappears the moment the hidden name stops matching, which is the
behaviour the pin is for: the hide is driven by the const, not by the catalog or the dispatch. The
final worktree stamp `P4_DIRTY=1` is this document, edited while the legs ran; `graphql.rs` is clean.


