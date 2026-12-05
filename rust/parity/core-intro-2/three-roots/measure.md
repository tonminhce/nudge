# The three metadata-plane roots leave the core surface (2026-12-05)

Lane `83964a70-d53b-5136-a9bd-df25a137a99b`, files `rust/crates/server/src/query/entry/graphql.rs` and
`rust/crates/server/src/query/entry/schema.rs`. Branch `feature/core-introspection-2`, tip before this
block `4d3b250e`.

## Premise, measured on the live reference (read-only)

`probe-two-plane.py` → `ref-three-roots.json`

- reference core plane: **116 Query + 418 Mutation = 534** roots; `recordPermissions`, `createFileUpload`,
  `completeFileUpload` are absent from `__schema`, answer `__type(name: …) = null`, and the operation is
  refused with `Cannot query field "recordPermissions" on type "Query".` /
  `Cannot query field "createFileUpload" on type "Mutation".` (`hasData: false`).
- reference `/metadata` plane: all three declared, with return types `[RecordPermissionsResult!]!`,
  `FileUploadTarget!`, `FileWithSignedUrl!`.

`probe-family-and-execution.py` → `ref-family-and-execution.json`

- the reference core publishes **none** of the eight family types (`FileUploadTarget`,
  `FileWithSignedUrl`, `RecordTargetInput`, `RecordPermissionsDTO`, `RecordPermissionsResult`, …), so the
  port deleting its five orphan core type specs matches the reference rather than hiding them.
- the reference `/metadata` **executes** `recordPermissions`: an absent target answers one object with the
  four booleans, an empty target list answers `[]`. Queries only, so no row is written anywhere.

## Baseline published by the instrument before this block

`rust/parity/backend/api-surface-diff-2026-12-05-50f971c0-seeded.json`

- **21 rows / 21 groups / 0 measurement gaps**, `byKind = {op-extra: 3, route-extra: 18}`,
  `byFamily = {core/Mutation/root-op-extra: 2, core/Query/root-op-extra: 1, rest/rest-route-extra: 18}`.
- the three `root-op-extra` rows are exactly this trio; the `SearchResultConnection!` row that earlier
  runs carried is **already closed** on this baseline.

## Expected after the drop — written before my tree was measured

- rows **21 → 18**, groups **21 → 18**, `op-extra` **3 → 0**, `route-extra` **18 unchanged** (auth lane).
- port core root counts move **Query 117 → 116** and **Mutation 420 → 418**, i.e. equal to the reference.
- published core type count **−5** (the five deleted specs); `ObjectRecordsPermissions` stays because
  `UserWorkspace.objectRecordsPermissions` still references it.
- the instrument cannot see two things, so they are reported as text instead: the `/metadata`
  `recordPermissions` execution gap (both sides declare the root, so no row is produced) and port-only
  published types (the differ has no `type-extra` leg).

## Port side after the edit

| item | anchor |
| --- | --- |
| core root catalog | `query/entry/graphql.rs:3938` (`CORE_ROOT_FIELDS: [&str; 3]`) |
| core dispatch | `query/entry/graphql.rs:3962-3997` (`core_operation`, only `coreWorkflows` / `answerToolCall` / `__typename`) |
| resolver retained for the metadata arm | `query/entry/graphql.rs:3999` (`pub async fn record_permissions`) |
| publication table | `query/entry/graphql.rs:5010` (`query_fields`), the five type specs deleted |
| declaration surface | `query/entry/schema.rs:1814` (`CORE_FIELDS: [&str; 10]`), `sdl()` no longer pushes the upload types/roots |
| pins | `graphql.rs:6308`, `:6674`, `:7411`, `:8887`, `:9355`, `:13367`, `:13419`, `:13449`; `schema.rs:1906`, `:1966` |

## Fold order — the front still posts these roots to core

`front-caller-census.py` → `front-caller-census.txt` (rc 1 at tip `4d3b250e`): five send sites still
bound to `Endpoint::Core` — `front-core/src/file_upload.rs:244` (used by `:273`, `:312`),
`front-core/src/file_upload.rs:256` (used by `:289`, `:334`), `front-app/src/record_merge.rs:250` — plus
the two front pins asserting that binding at `file_upload.rs:605` and `:621`. Owned by the front-ui lane;
this lane does not edit those files.

## Flip matrix

Run: `CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection`, `BUILD_RC=0`, every baseline pin `rc=0`,
then one product-code flip per row, restored from pristine bytes after each. Logs:
`/tmp/ci-three-roots-flip-2026-12-05/`.

| flip | product code changed | pin turned RED | rc | assertion that fired |
| --- | --- | --- | --- | --- |
| A2 | `CORE_ROOT_FIELDS` swaps `__typename` for `createFileUpload`, array kept at three entries | `the_core_root_catalog_matches_the_roots_the_handler_serves` | 101 | `graphql.rs:13368` |
| A2 | same | `the_file_upload_roots_leave_the_core_surface…` | 101 | `graphql.rs:9368` |
| B | `schema_type_specs` re-publishes `FileUploadTarget` | `the_core_schema_publishes_no_upload_contract…` | 101 | `graphql.rs:7448` |
| B | same | `the_core_schema_answers_no_metadata_plane_upload_or_permission_type` | 101 | `graphql.rs:13478` |
| C | `core_operation` re-adds the `createFileUpload` / `recordPermissions` arms | `direct_file_upload_graphql_mutations_deny…` (the new core-refusal leg) | 101 | `graphql.rs:6425` |
| D | `/metadata` `STUB_ROOTS` renames `recordPermissions` | `the_dropped_roots_stay_declared_on_the_metadata_carrier` | 101 | `graphql.rs:13426` |
| E | `sdl()` re-pushes `type FileUploadTarget` | `the_sdl_drops_the_metadata_plane_upload_roots_and_keeps_the_file_object` | 101 | `schema.rs:1980` |
| F | `CORE_FIELDS` re-adds `recordPermissions` (10 → 11) | `roots_are_classified_into_the_three_upstream_execution_paths` | 101 | `schema.rs:1945` |
| G | `/metadata` guard: the scoped-application branch forced off | `the_app_tarball_upload_denies_a_scoped_calling_application` | 101 | `graphql.rs:6753` |
| G2 | `/metadata` guard: the permission-flags branch returns `Ok(())` | `direct_file_upload_graphql_mutations_deny…` | 101 | `graphql.rs:6436` |
| H | core `query_fields` re-adds `recordPermissions` | `the_core_query_table_publishes_no_record_permissions…` | 101 | `graphql.rs:8908` |
| I | permission payload renames `canSoftDelete` | same pin, the payload-shape leg | 101 | `graphql.rs:8952` |

Two flips needed a second attempt, recorded so nobody reads the first rc as a proof:

- attempt A widened `CORE_ROOT_FIELDS` to four entries, which broke the pin's own fixed-size
  `assert_eq!(CORE_FIELDS, […; 3])` at compile time: `error[E0277] can't compare [&str; 4] with
  [&str; 3]`, `result_lines=0`, so the rc 101 was a compile failure and not a verdict. A2 swaps an entry
  instead and keeps the length.
- attempt G wrote `if false && granted.is_some_and(…)`, which forces the **deny** path — the direction the
  pin already expects, so `direct_file_upload_graphql_mutations_deny…` stayed green (`rc=0`, one test
  passed). G2 inverts the other way (`Ok(())`) and the pin bites.

Flips D, G and G2 edit `metadata/api/service.rs`, which the meta-converge lane owns; the edits exist only
inside this driver run, are restored from the pristine copy (`git status` after the run lists only the two
files this lane owns), and are never committed.

## Legs that looked red and were not this block

`cargo test -p nudge-server --lib -- metadata::api::service` with no redis in the environment answered
`68 passed; 2 failed` on `index_mutations_publish_metadata_events_to_the_subscribers`
(`service.rs:12488`, "index create events carry a collection token") and
`update_many_objects_publishes_one_grouped_batch_with_one_collection_token` (`service.rs:12628`). Both
pass run individually against a private redis with the names the harness exports (`TEST_REDIS_URL`,
`TEST_METADATA_REDIS_URL`) — an environment event, not a code verdict, and nothing about it touches the
core root catalog.

## Open items this block does not close

- `/metadata` `recordPermissions` answers declaration defaults (the `StubRoots` table), not computed
  permissions. The core registration is gone, so a record-merge flow that needs real decisions needs an
  arm calling `crate::query::entry::graphql::record_permissions` (`graphql.rs:3999`). Owned by
  meta-converge.
- The `search` anchor `metadata/builders.rs:96` sits inside `RESERVED_METADATA_NAME_KEYWORDS` (naming
  keywords, not a type), so the anchor text in the ledger prose is wrong even though the row itself no
  longer scores. Re-derived from where the port really declares it: the root is
  `query/entry/graphql.rs:4992` (`field_entry("search", non_null(named_type("SearchResultConnection")))`),
  it is unpublished from introspection by the field hide list at `query/entry/graphql.rs:5520`
  (`CORE_HIDDEN_INTROSPECTION_FIELDS: [&str; 1] = ["search"]`) and its result type by the type hide list at
  `query/entry/graphql.rs:5522-5528` (`CORE_HIDDEN_INTROSPECTION_TYPES`, carrying `SearchResultConnection`
  at `:5525`).
- That row was an instrument false positive, and the behaviour probe is the proof
  (`../search-publication/ref-core-search.json`): the live reference **executes** `search` on its core
  plane (`{"data":{"search":{"edges":[],"pageInfo":{"hasNextPage":false}}}}`), while
  `__type(name: "SearchResultConnection")` answers null and the type is absent from `__schema.types` — and
  its validator still knows the type, since selecting `totalCount` is refused with
  `Cannot query field "totalCount" on type "SearchResultConnection".` A row derived from a schema dump
  cannot read that as "no reference counterpart". Editing `rust/tools/api-surface-diff.py` to probe
  behaviour stays with meta-converge under its carve-out.
