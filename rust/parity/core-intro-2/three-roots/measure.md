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

`front-caller-census.py` → `front-caller-census.txt` (rc 1 at tip `4d3b250e`). Re-read on the merged tip
`2046456e`, where `#[cfg(test)]` in `record_merge.rs` starts at `:1337`, so every site below is
production code. There are **five distinct `Endpoint::Core` sites** across the two files, and only three
of them carry a root this block drops:

- `front-core/src/file_upload.rs:244` — `create_upload_request_options` (`createFileUpload`), reached
  from the call sites `:274` and `:309`
- `front-core/src/file_upload.rs:256` — `complete_upload_request_options` (`completeFileUpload`),
  reached from `:290` and `:332`
- `front-app/src/record_merge.rs:250` — `RECORD_PERMISSIONS_QUERY` (`recordPermissions`, the const at `:30`)
- `front-app/src/record_merge.rs:775` and `:852` — these two post a `merge{Plural}` document
  (`response_field = format!("merge{}", pascal_case(&object.name_plural))`), a root the reference *does*
  serve on core, so the drop strands nothing here and they stay on `Endpoint::Core`
- the two front pins asserting the binding: `front-core/src/file_upload.rs:605` and `:621`
  (`assert_eq!(options.endpoint, Endpoint::Core)`)

The census artifact itself is coarser than this list: its footer reads
`{"sendSites": 5, "coreBound": 5, "coreBoundSites": […":250", …":244", …":244", …":256", …":256"]}`, so it
tallied the two `file_upload` builders once per call site and never enumerated `record_merge.rs:775`/`:852`
at all. The five above is the distinct-site count, verified by direct grep of the merged tip.

`front-core/src/client.rs:19` maps `Self::Core => "/graphql"`, which is why the three sites above are a
runtime dependency on this fold rather than a cosmetic one: once this branch lands they post a root the
core transport now refuses with `Cannot query field … on type "Query"/"Mutation"`. All six paths belong
to the front-ui lane; this lane does not edit them.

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

## Merged state against batch BH (2026-12-05, second block)

`origin/main` moved to `4712b394` ("Batch BH: fold the lane tips, publish the measured ledger and the
gate verdict"; its tracked round-1 chain log carries `HARNESS_RC=0`). This lane merged it as `2046456e`
after `git merge-tree --write-tree HEAD origin/main` returned rc 0 with no CONFLICT output.

Scope of that merge on the files this block reads:
`git diff --name-only 7f8e79fc origin/main -- query/entry/graphql.rs query/entry/schema.rs
metadata/api/service.rs` answers **empty** — batch BH carried `metadata/api.rs`, `metadata/api/handlers.rs`
and `metadata/api/selection.rs` instead. So the pin inventory re-grepped on the merged tip is unchanged,
at the same line numbers (`graphql.rs:6308`, `:6674`, `:7411`, `:8887`, `:9355`, `:13367`, `:13419`,
`:13449`; `schema.rs:1906`, `:1966`), `CORE_ROOT_FIELDS` is still `[&str; 3]` and `CORE_FIELDS` still
`[&str; 10]`. The crate changed though, so fmt / clippy `-D warnings` / the pins / the full `--lib` are
re-run on the merged tree rather than inherited from `325ec7f1`.

### Two independent corroborations arrived with BH

- `rust/parity/meta-converge-2/op-extra-placement/CORE-REMOVAL-ANCHORS.md` (meta-converge's own signed
  two-plane probe) reaches the same placement table this lane published from `probe-two-plane.py`:
  `recordPermissions` / `createFileUpload` / `completeFileUpload` ABSENT from the reference core plane
  with the `Cannot query field … on type "Query"/"Mutation"` refusals, served on `/metadata`; and
  `search` the reverse case — **served** on core (`Field "search" argument "limit" … required`, not a
  `Cannot query field`), hidden from its own `__schema`. That document names the core lane as the owner
  of the three removals and states the differ fix suppressed the `search` false row.
- `rust/parity/coverage-census-2026-12-05/mcp-ai/ref-core-roots.json` records
  `core_query_count = 116` from a different probe of the same reference, which agrees with this lane's
  tracked `../search-publication/ref-core-schema-full.json` (`queryCount` 116, `mutationCount` 418).

### The published baseline this fold is expected to move

`rust/UI_PARITY.md` on `4712b394`, inside the `GENERATED api-surface-diff` markers (`:6921`–`:6988`):
"Rows: **21** (21 API divergences, 0 data-derived), collapsed into **21 groups**", artifact
`api-surface-diff-2026-12-05-6e7962a1-seeded.json`. Coverage reads `/metadata 477/477` and core
`/graphql 534/534`; those are reference denominators, so they stay 534/534 after this fold — the
movement is in the rows, not the coverage table.

The three `op-extra` rows in that table are exactly this block's trio, and the differ anchors them on
meta-converge's side (`metadata/api/selection.rs:4245` `[RecordPermissionsResult!]!`, `:4300`
`FileWithSignedUrl!`, `:4329` `FileUploadTarget!`) with `no reference counterpart` on the core plane.
The remaining 18 are `rest/rest-route-extra`, owned by the auth lane, so the expected movement is
21 → 18 rows and 21 → 18 groups with `route-extra` untouched.

### Still reported, not fixed here

The `metadata/builders.rs:96` (`SearchResultConnection!`) anchor survives in `rust/UI_PARITY.md` at
`:13196` and `:13441`, inside two duplicated copies of the same hand-written section (both headings read
"Core-plane `__schema` residuals that no ledger row scores", at `:13182` and `:13427` of the 14,328-line
file on `4712b394`). Those are prose, not instrument output, so this lane leaves the splice and the
de-duplication to whoever owns the ledger file; the re-derived port anchors are in the "Open items"
section above.

## Re-measure on the merged tip (`2046456e`)

Driver `/tmp/ci-three-roots-verify/stage6.py`, log `stage6.log`, per-leg logs in the same directory. Every
cargo leg is preceded by a `pgrep`-based harness/chain probe so no build starts while a canonical gate's
harness is alive. All builds use `CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection`.

Static legs, measured on the merge (not inherited from `325ec7f1`):

| leg | rc | detail |
| --- | --- | --- |
| `cargo fmt --all --check` | 0 | `diff_files=0` |
| `cargo clippy -p nudge-server --all-targets -- -D warnings` | 0 | `error_lines=0 warning_lines=0` |
| `cargo test -p nudge-server --lib` (no db) | 101 | 2,667 passed / **39** failed — the db-gated and redis-gated classes |
| `cargo test -p nudge-server --lib` (this lane's db + redis) | 101 | 2,699 passed / **13** failed |

Pins: the eight non-db pins each `rc=0` with `test result: … 1 passed`. The two db pins were run twice to
separate a false green from a real one — with the environment unset both report
`PASSED-but-unrun ran=False`, i.e. the early-return is exactly the trap the coordinator named, and with
`NUDGE_TEST_DATABASE_URL` + `TEST_REDIS_URL` they actually execute; `direct_file_upload_graphql_mutations_deny_without_permission_and_create_no_rows`
then answers `1 passed`, and `the_app_tarball_upload_denies_a_scoped_calling_application` answers
`1 failed` at `graphql.rs:6753` with `STORAGE_INCONSISTENT: no encryption key matches the envelope key id`.

Nine flip legs re-applied on the merged tree, all `rc=101` **with** a `test result:` line, so none of them
is the compile-error class; the assertion site after each is the line the merged file really reports (the
pre-merge table above is 6 lines earlier in `graphql.rs` because the merge shifted it):

- A2 → `the_core_root_catalog_matches_the_roots_the_handler_serves` `graphql.rs:13368`, →
  `the_file_upload_roots_leave_the_core_surface…` `graphql.rs:9368`
- B → `the_core_schema_publishes_no_upload_contract…` `graphql.rs:7454`, →
  `the_core_schema_answers_no_metadata_plane_upload_or_permission_type` `graphql.rs:13484`
- D → `the_dropped_roots_stay_declared_on_the_metadata_carrier` `graphql.rs:13426`
- E → `the_sdl_drops_the_metadata_plane_upload_roots…` `schema.rs:1980`
- F → `roots_are_classified_into_the_three_upstream_execution_paths` `schema.rs:1945`
- H → `the_core_query_table_publishes_no_record_permissions…` `graphql.rs:8916`
- I → same pin, payload-shape leg `graphql.rs:8952`

Each leg was followed by a byte-compare against the pre-edit copy: `RESTORED byte_identical=True` for all
nine, and the phase ended `S6_RESTORE_CHECK dirty=[]`.

**C, G and G2 were not proven on `2046456e`.** Their target pins are the two db legs, and the second one is
red *before* any edit in this lane's environment (the signing-key event above), so an rc 101 after the flip
would prove nothing.

The fold settled the baseline half. Batch BJ gated a tree that already contains this branch (folded as
`b81ad194` "Fold core into main for batch BJ", tip `c4fffba9`, which carries
`CORE_ROOT_FIELDS: [&str; 3]`), and its canonical harness log `/tmp/gate-BJ-harness.log` — stamped
`13:43:11Z harness leg rc=0 passed=3588 failed=0 db_state=reachable db_loss_lines=0 redis_refusals=0
transitions=0` — executes both db pins:

```
test query::entry::graphql::tests::direct_file_upload_graphql_mutations_deny_without_permission_and_create_no_rows ... ok
test query::entry::graphql::tests::the_app_tarball_upload_denies_a_scoped_calling_application ... ok
test metadata::api::service::db_tests::the_app_tarball_upload_denies_a_scoped_calling_application_on_the_metadata_plane ... ok
```

That is the green the coordinator asked to see: the leg ran under the harness's own
`NUDGE_TEST_DATABASE_URL` against a reachable `infra-db-1` with `redis_refusals=0`, so the `... ok` is not
the early-return pass, and the removal passes the whole workspace suite at 3,588 / 0. My sandbox red is
therefore an environment event — though not the one I first guessed: adopting the parity database's
`APP_SECRET` (stage 7) and confirming it holds one signing-key row (stage 8) did **not** clear either
app-tarball leg, so the cause is foreign application/storage rows left in the shared `nudge_ui_parity`, not
a missing secret. Stated as measured, because the difference matters for anyone re-running this: the two
legs fail at different assertions (`graphql.rs:6753` envelope key id, `service.rs:9972` the scoped-application
precondition) and both are green inside the canonical harness's freshly created `nudge_workspace_test`.

Stage 7 (`/tmp/ci-three-roots-verify/stage7.py`, log `stage7.log`) then re-ran the db phase holding to the
window: `S7 WINDOW_OPEN before 'db baselines' (14 probes)` — it waited out batch BJ's harness (`pgrep` for
`test-workspace.sh` / `gate-batch.sh` plus `pgrep -x cargo` / `pgrep -x rustc` by pid, never by `pgrep -f`
against a string) and then built with `-j 1` into `/tmp/nudge-target-core-introspection`.

| leg | rc | `test result:` line | what it proves |
| --- | --- | --- | --- |
| baseline `direct_file_upload_graphql_mutations_deny…` | 0 | `ok. 1 passed; 0 failed; … 2711 filtered out` | the pin **executed** (the filter count is the proof it did not early-return) |
| baseline `the_app_tarball_upload_denies_a_scoped_calling_application` | 101 | `FAILED. 0 passed; 1 failed; … 2711 filtered out` @ `graphql.rs:6753` | red pre-edit even with the adopted secret → flip G is not a clean bite here |
| flip C (re-add the `createFileUpload` core arm) → the green pin above | 101 | `1 failed` @ `graphql.rs:6424`, *"the reference core plane publishes no createFileUpload root: Null"* | **biting, from a green baseline** |
| flip G2 (`granted.is_some_and` → always allow) → the green pin above | 101 | `1 failed` @ `graphql.rs:6436` | **biting, from a green baseline** |
| flip G (scoped-application branch forced off) → its own pin | 101 | `1 failed` @ `graphql.rs:6739` | the failure moved off `:6753` onto the guard's own assertion, but 101 → 101 is not a bite |
| full `cargo test -p nudge-server --lib` under that env | 101 | `FAILED. 2698 passed; 14 failed; … 325.27s` | the storage/auth-token class, see below |

Every flip leg ended `RESTORED byte_identical=True`, and the phase ended
`S7_FINAL dirty=[M rust/parity/core-intro-2/three-roots/measure.md]` — only this document.

**Flip G, and what it would take to prove it here.** Stage 8 (`stage8.py`, same adopted-secret recipe,
`S8_SIGNING_KEY_ROWS=1` so the parity database does carry a signing key) tried the independent watcher —
`metadata::api::service::db_tests::the_app_tarball_upload_denies_a_scoped_calling_application_on_the_
metadata_plane` at `service.rs:9839`, the only non-core pin of that guard (grepping
`fn upload_app_tarball` across `crates/server/src` returns nothing, so there is no third leg). It is also
red before any edit, but at a different place: `service.rs:9972`, *"an oauth-only application is not
scoped…"*. That is the shared `nudge_ui_parity` holding application rows another lane wrote, not a secret
mismatch and not this block. So G's bite is **not** proven in this sandbox; stage 7 only showed the failure
moving from `:6753` (storage envelope) onto the guard's own assertion at `:6739`, which is directional and
recorded as such. Proving it needs a freshly recreated + re-seeded parity database, which this lane will
not do while the ledger instrument owns that database; the ask is that the next canonical gate run
`if false && calling_application_is_scoped(...)` at `metadata/api/service.rs:2418` and confirm the pin goes
red, since that harness has a clean fixture.

### Measured core surface, before and after the drop

The stage 6 count leg was non-decisive (it fed `core_introspect` a multi-root `__schema` document the
parser refuses, giving `query=0 mutation=0`). Stage 7 reads the publication tables instead, and the
*before* half is obtained by reverse-applying `66db2ffa` with `rust/`-prefixed pathspecs
(`S7_PATCH_BYTES=38740`, `S7_REVERSE_APPLY_RC=0`), measuring, then restoring:

| tree | `CORE_ROOT_FIELDS` | `CORE_FIELDS` | Query roots in the core table | Mutation roots | **published core roots** | trio published |
| --- | --- | --- | --- | --- | --- | --- |
| before (`66db2ffa` reverted) | 6 | 11 | 2 | 2 | **3** | `["recordPermissions", "createFileUpload", "completeFileUpload"]` |
| after (this branch) | 3 | 10 | 1 | 0 | **0** | `[]` |

Both legs ran as real tests (`1 passed; 2712 / 2710 filtered out`). The published Query root before is
`recordPermissions` (`search` is declared but hidden by `CORE_HIDDEN_INTROSPECTION_FIELDS`), and after the
drop the core table publishes nothing beyond the object-derived roots, which is what the reference does.
The seeded-workspace absolute the instrument reports for the port is 537 core root fields against the
reference's 534, so the −3 measured here is the whole gap: 537 → 534. Both flips of the count leg restored
the file byte-identically.

### The failing legs read as a shared-database class, not this block

Taken verbatim from `s6-lib-with-db.log` (stage 6), the thirteen storage / signing / export-fixture /
auth-token legs are: `file::db_tests::signed_local_files_enforce_workspace_folder_expiry_and_ranges`;
`file::upload::db_tests::{a_completed_upload_that_is_never_attached_expires_and_is_reaped,
cleanup_leaves_a_soft_deleted_row_outside_the_files_field_folder,
expiry_cleanup_skips_a_file_a_record_claimed_after_the_select}`;
`query::record_export::tests::{fixture_cleanup_retains_the_file_row_when_storage_delete_fails,
fixture_download_rechecks_changed_permissions_and_removes_the_export,
fixture_http_sse_download_is_bound_to_auth_single_use_and_cleans_up}`;
`metadata::api::handlers::tests::{sign_in_and_login_token_exchange_round_trip_through_the_public_dispatch,
the_auth_root_generate_api_key_token_mints_a_token_that_verifies,
the_renew_token_root_rotates_the_pair_and_refuses_a_bogus_app_token}`;
`metadata::api::collections::collection_tests::public_auth_and_analytics_roots_answer_the_reference_shape`;
and the two app-tarball legs
(`metadata::api::service::db_tests::…_on_the_metadata_plane`,
`query::entry::graphql::tests::the_app_tarball_upload_denies_a_scoped_calling_application`).

Stage 7's rerun with the adopted `APP_SECRET` is the same population plus one — **2,698 passed / 14
failed** in 325.27 s — the fourteenth being
`workflow::repository::db_tests::only_a_stale_open_run_is_offered_for_recovery`, a stale-row assertion on a
database several lanes share. **None of the fourteen reads a core root catalog, a core type table, the SDL
surface or the root classifier** — the four surfaces this block edits. The canonical batch-BJ harness
measured 3,588 pass / 0 fail on a tree that *does* carry this branch's two files, so the difference is the
environment this lane assembled (a storage envelope inside the shared `nudge_ui_parity` that predates any
secret I can adopt, plus rows other lanes left behind), not the code. The authority for these legs is that
gate, and it is green. I did not recreate the parity database to make my own numbers look right: the ledger
instrument owns its contents.

### The published baseline re-read on current main (`cac6b5e3`)

The "537 → 534" figure I quoted in chat was arithmetic at the time, but it turns out the instrument
publishes the same number: the ledger block on `cac6b5e3` (artifact
`rust/parity/backend/api-surface-diff-2026-12-05-9f44e9f7-seeded.json`, tracked) says *"Root fields counted
before the exclusion: reference `/metadata` 477 (after: 477), reference core 534 (after: 534), **port core
537** (after: 537)"* — measured against `port.core = http://127.0.0.1:3021/graphql` from the artifact. So
the port-side count is an instrument reading, not my sum, and the expected post-fold reading is
**port core 534** with the reference denominator still 534 (116 Query + 418 Mutation, corroborated twice:
the tracked `search-publication/ref-core-schema-full.json` lists `queryRoots` 116 and
`mutationRoots` 418 with none of the trio present, and the coverage census records
`core_query_count = 116`). Stage 7's compiled table measures the same −3 directly: three published core
roots carrying the trio before the drop, zero after.

The row detail in that artifact names my trio exactly, and all three hang off one differ anchor:

| case | surface | port half | anchor |
| --- | --- | --- | --- |
| `extra-op:recordPermissions` | core/Query | `port serves [RecordPermissionsResult!]!` | `query/entry/schema.rs:254` |
| `extra-op:createFileUpload` | core/Mutation | `port serves FileUploadTarget!` | `query/entry/schema.rs:254` |
| `extra-op:completeFileUpload` | core/Mutation | `port serves FileWithSignedUrl!` | `query/entry/schema.rs:254` |

Two corrections to the numbers this document carried from `4712b394`: the current published summary reads
**21 rows collapsed into 20 groups**, not 21/21 — the table has 20 lines because the two `core/Mutation`
rows share a line (`rows` column = 2). And `schema.rs:254` is the differ's core-surface reader anchor, not
one of this lane's pin lines, so the row's file:line does not move when the pins shift.

The prediction for the next re-measure, written before it: **21 → 18 rows, 20 → 18 groups**, both
root-op-extra table lines gone, `rest-route-extra` untouched at 18, and the prose count reading
`port core 534 (after: 534)`.

