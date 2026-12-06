# Feature parity with the upstream CRM

What Nudge has, what it does not, and what it takes to close the gap. Status is measured, not
estimated: every "done" row has a test or a verification script behind it.

Legend: **done** = implemented and verified · **part** = partially implemented · **todo** = not
started. The wave numbers are the ones in [MAP.md](MAP.md).

## Summary

| Area | Upstream size | Nudge today |
|---|---|---|
| A. Data model and metadata engine | ~15k LOC server, 5.8k LOC UI | **part** (seeding, DDL runner, metadata CRUD API and deferred queue merged; validation rules and UI editors remain) |
| B. Record APIs (GraphQL, REST, query runner) | ~30k LOC server | **part** (find/create/update/delete/restore, pagination, groupBy/aggregate, dynamic GraphQL, REST, Search and duplicate detection implemented; destructive merge, file-backed Search images, advanced access groups, full SSE and hooks remain) |
| C. Auth and access control | ~12k LOC server | **part** (wave 2 and P1–P3 landed; object/field enforcement, transactional update RLS, feature-gated relation-hop RLS and company access-group materialization are implemented; sharing, propagation plans and the remaining permission surfaces are open) |
| D. Web interface (Leptos) | ~330k LOC React | **part** (front-core, design system, app shell and core record surfaces landed; exact full-feature UI parity and the remaining product screens are open) |
| E. Automations and integrations | ~60k LOC server | todo |
| F. Platform and operations | ~10k LOC | **part** |

### Measured checkpoints (2026-11-28)
- Wave 4 live record parity: `tools/record-parity.py` — 13 fixtures, **9 gaps / 10 diffs** measured against the real `twentycrm/twenty:v2.61.0` container (candidate :3000 at `74d140c`, harness after the coverage fix). The earlier "0 gaps / 18 diffs" was a verifier blind spot, not a better result: a scenario that aborted early on Rust left keys the reference had, those missing keys were compared against `None` and counted as DIFF rows, and keys Rust answered but the reference never produced were dropped entirely because the loop iterated only the reference keys. `run()` now walks the union of capture keys, reports a Rust-only capture as a DIFF naming itself, reports a key the Rust scenario never answered as a GAP, and turns a raised exception into one ERROR row carrying the exception instead of one silent `None` diff per key. The same run also classifies the 6 diffs whose Rust body carries `Cannot ...`/`... does not exist`/`GRAPHQL_VALIDATION_FAILED` with an `[absent: CODE]` prefix so an unimplemented shape is never mistaken for a behavioral divergence. Anchors are now deterministic: `resolve_person_id`/`resolve_company_name` select by the seeded names (`Ivan`/`Alice`/`Bob`, then `Acme Corp`/`Initech`) before falling back to first-edge, because a first-edge anchor hides an ordering divergence whenever the two servers disagree on row order — the exact defect this plane is measuring. The diffs group into four root causes, not eighteen: composite fields on the connection path (`Column "nameFirstName" does not exist on "person"` for `people { edges { node { name { firstName } } } }`, also through `orderBy`, and the same column error behind the `or` / `position: { is: "NULL" }` filter rows and the `AscNullsFirst` row), relation writes in create data (both planes answer `Column "company" does not exist on "person"` for `company: { connect: { id } }`, so what diverges is the missing pre-SQL shape validation recorded in the relation-write probe bullet below, not the connect shape itself), bulk create producing invalid SQL (`createCompanies` → `syntax error at or near "0"`, `INTERNAL_SERVER_ERROR`, which cascades into every `merge-many` row), and the REST relation key, where the earlier wording in this file was inverted: measured with `PARITY_DIFF_DEPTH=8`, `body.data.people[0]` carries `companyId: null` on the reference with **no** `company` key at all, while our body carries `company: null` and no `companyId` — the same inversion on `/rest/people/<id>` at `body.data.person`. So 2.61.0's default REST field set exposes a many-to-one relation as `<fieldName>Id` and never as a null bare relation. Plus `Column "edges" does not exist` for a reverse to-many projection (`companies → people`). Matching today: `error-bad-filter`, `bad-cursor` (`BAD_USER_INPUT`/`INVALID_CURSOR`, "Invalid cursor: garbage"), the composite-`ilike` rejection (the reference names the available sub fields), and the REST unknown-object 400 (`BadRequestException`, `object 'nope' not found. eg: companies`). Probing also settled which record fields the 2.61.0 core API does **not** expose: `aggregatePeople`, `aggregateCompanies`, `deleteManyPeople` and `upsertPerson` all come back `GRAPHQL_VALIDATION_FAILED` / `Cannot query field ... on type "Query"/"Mutation"`, so they are not port targets on this plane. The 9 gaps are not nine missing endpoints: 8 of them are the `merge-many` captures (`dryRun`, `merge`, `singleId`, `unknownId`, `badIndex`, `childBefore`, `childAfter`, `secondaryAfter`) that the scenario never reaches because the bulk create fails first and the scenario returns its `abort` capture instead — a Rust-only key the reference run does not have — and the 9th is `orderBy-pagination/page2`, which the aborted `page1` ordering short-circuits. Fixing the bulk-create SQL plus the composite sub-field column resolution therefore moves 9 rows at once, which is why the harness now reports them as unreachable rather than as nine independent divergences. Re-measured after `d8fc2b5` with the candidate rebuilt from `05a5eb9` and restarted on :3000: the totals are still 9 gaps / 10 diffs, but the blocker behind all eight `merge-many` gaps moved — `createCompanies` no longer returns `syntax error at or near "0"` / `INTERNAL_SERVER_ERROR`, it now returns `BAD_USER_INPUT` with `Column "domainNamePrimaryLinkUrl" does not exist on "company"`, and `information_schema.columns` shows `domainNamePrimaryLinkLabel`, `domainNamePrimaryLinkUrl`, `domainNameSecondaryLinks` as real flat columns in **every** `workspace_*.company` table, the same shape the `person` tables carry. So the write path is stopped by the same composite projection defect as the read path, not by a second one: the fix recorded in the composite storage-shape bullet below gates the composite projection rows, the `or`/`isNull`/`nullsFirst` rows and, once the `merge-many` fixture stops writing relations through the unsupported `connect: { id }` shape, the eight merge rows with it.
- Relation-write probe, measured 2026-11-28 with the `988fcd0`-era candidate on :3000 against the v2.61.0 container on :3001, one shared workspace, `createPerson` only. The wording this file used to carry was wrong (corrected in the bullet above): 2.61.0 does **not** accept `company: { connect: { id } }` — it answers the same `Column "company" does not exist on "person"` we do, because `twenty-2610/packages/twenty-server/src/engine/api/common/common-args-processors/data-arg-processor/data-arg-processor.service.ts:296-301` rewrites only `connect.where` and returns every other relation value untouched. What upstream does before that, at `data-arg-processor.service.ts:267-321`, is validate the shape: ONE_TO_MANY → `One-to-many relation <key> field does not support write operations.`, `key === joinColumnName` → `validateUUIDFieldOrThrow`, a non-nested value → `Relation "<key>" requires create, connect, or disconnect operation`. The live consequences of that difference: scalar `company: "<uuid>"` is `BAD_USER_INPUT | Relation "company" requires create, connect, or disconnect operation` on the reference and `Column "company" does not exist on "person"` on Nudge; `company: { connect: { where: { id } } }` and `company: { create: { … } }` both pass validation on the reference — the nested payload is itself validated, which is how a wrong links subfield produced `Invalid subfield primaryLink for links field "domainName"` and proved the accepted subfield names are the flat `primaryLinkUrl` / `primaryLinkLabel` / `secondaryLinks` ones — while both shapes only ever reach `Column "company" does not exist on "person"` on Nudge, so nested relation writes are unimplemented on our side; `companyId: "not-a-uuid"` is `BAD_USER_INPUT | Invalid UUID value 'not-a-uuid' for field "companyId"` on the reference and `INTERNAL_SERVER_ERROR | A query parameter could not be bound` on Nudge; and a real FK violation is `BAD_USER_INPUT | insert or update on table "person" violates foreign key constraint "FK_ee066ddacfce46c9a7cb90edd1a"` on the reference against `INTERNAL_SERVER_ERROR` with the identical text on Nudge, the same constraint name on both. Finally, the `merge-many` fixture's `childBefore` capture sends `company: { connect: { id } }`, so that capture fails identically on both planes and can never produce a child row until the fixture writes the relation through `companyId` or `connect: { where: { id } }` — it is a harness defect, not a ninth server gap.
- Insert binds now carry their column type, measured from the same probe: `createPerson(data: { companyId: null })` succeeds on the reference, and on Nudge it failed with `column "companyId" is of type uuid but expression is of type text` because `insert_column_cast` (`crates/server/src/query/repository/sql.rs:439`) was type-blind — it cast only the actor-source enums and the `*WorkspaceMemberId` suffix — while `bind_insert_value` (`crates/server/src/query/runner/create.rs:323`) sends `Value::Null` as `Option<String>`. The insert cast now delegates to `set_column_cast` for columns the shape knows, so uuid/jsonb/timestamptz/date columns get the same suffix the update path already emits; `an_insert_casts_relation_json_and_timestamp_columns_by_metadata_type` pins the rendered SQL. Live re-measurement of the null-relation insert on a rebuilt candidate is still open, and the `INTERNAL_SERVER_ERROR`-vs-`BAD_USER_INPUT` error-class mapping for bind failures and constraint violations is untouched.
- Harness trap, same day, and it invalidates any probe that chains ids: `tools/parity-compare.py:request()` runs `normalize()` on every response body (`:31` replaces uuids with the literal `<uuid>`, `:78` also replaces JWTs), which is right for diffing but silent when a script re-uses a returned id — three probe rounds produced reference errors such as `invalid input syntax for type uuid: "<uuid>"` that read like server behavior and were purely artifacts. Chained-id probes must use `request_raw()` (`:123`), which returns the body unnormalized.
- Composite storage shape, measured in the shared database instead of inferred: every one of the 45 `workspace_*.person` tables exposes `nameFirstName`, `nameLastName`, `phonesPrimaryPhoneNumber`, `phonesPrimaryPhoneCountryCode`, `phonesPrimaryPhoneCallingCode` as real flat columns (plus `phonesAdditionalPhones` jsonb) and none of them has a `name` or `phones` jsonb column, and upstream builds exactly that identifier at `twenty-2610/.../twenty-orm/query-builder/workspace-select-query-builder.ts:963` (`${columnName}${pascalCase(subFieldName)}`) before raising the `Column "..." does not exist` error at :971. Our builder already registers the same aliases (`crates/server/src/query/repository/table_shape.rs:156-178`, via `compute_composite_column_name` at `crates/server/src/metadata/names.rs:505`), and `tools/prove-attnum-parity.sh` shows our DDL columns match upstream's. The claim this bullet used to make — that the error came from the `column_names` list narrowing the shape at `table_shape.rs:194-198` — is falsified: the shape does carry `nameFirstName`/`nameLastName`, which is why composite *filters* and composite *orderBy* already worked. The defect was the projection path, where the guard over a requested flat composite column refused to push it, fell through to the parent-expansion scan (which finds no parent named `nameFirstName`) and raised `unknown_column`. The fix is in the record select list (`crates/server/src/query/runner/base.rs`, `select_columns`/`push_selected_column`), measured on the `record-defects-e1b36ed5` lane at :3006: `findMany-first2`, `filter-operators/or`, `filter-operators/isNull`, `orderBy-pagination/page1` and `order-nulls-first/nullsFirst` all moved to MATCH and the totals went from 9 gaps / 10 diffs to 8 gaps / 5 diffs, with the same token still returning `Column "nameFirstName" does not exist on "person"` against main on :3000. What is not yet done: main has not been re-measured with the fix, and `reverse-relation` (`Column "edges" does not exist on "person"` for a nested to-many connection selection) reproduces on the lane too, so it is a separate open defect rather than part of the composite fix.
- Two lanes landed on main in one pass. `record-defects-e1b36ed5` merged at `b9d93a5`: `base.rs` auto-merged, and both conflicted tool files kept main's copies because an inventory diff shows main is a strict superset of the lane's `record-parity.py` (every function the lane added already exists there, only six stale lines differ) and main's `company-filter.node.json` holds the four-edge capture that matches the reference's `totalCount: 4` where the lane's holds one. `rls-criteria-deny-37` merged at `1f097bb` (+365 lines across `permissions/kernel.rs`, `permissions/model.rs`, `permissions/validate.rs`, `query/runner/rls.rs`) after its lane hit the turn ceiling with its own workspace gate still running, so the merge on main is the first time that slice gets gated. The merge-many child fixture now writes `company: { connect: { where: { id } } }` (`6fc9569`, both in `seed_if_empty` and in `scenario_merge_many`), which is the shape the reference validates; `--selftest` passes offline and the live effect on the eight merge-many captures is unmeasured.
- One RLS branch is still outside main and it is not the empty one: `rls-criteria-deny` (f0a4f13, pushed as a snapshot) branched from the same base as the merged slice (19142fc, 17:24) and carries production hunks inside `compute_context_records_permissions` (around kernel.rs:462-485) and near `dedup_preserving_order` (:558 region) plus roughly 540 added test lines with database seeding helpers (`seed_member`, `grant_company_read`, `principal_context`, `criteria_probe_role`) and seven criteria test names the merged slice does not have (`a_missing_main_role_denies_every_object`, `an_all_records_limiting_role_leaves_the_read_unfiltered`, ...). The merged slice instead contributes `permissions/model.rs`, `permissions/validate.rs`, `query/runner/rls.rs` and three lighter tests. The two kernel iterations were written independently, so they need a deliberate reconciliation onto one kernel.rs keeping the stronger suite, not a blind merge; that is queued behind the live RLS verification lane, which currently owns `permissions/**`.
- First clean record-plane measurement on merged main (`b4c4ebb`, candidate :3000, reference :3001, load 3.7): **0 gaps / 9 diffs**, against 9 gaps / 10 diffs on the pre-merge main. The composite projection fix is what removed the gaps — `findMany-first2`, `company-filter`, `orderBy-pagination/page1`, `page2`, `filter-operators/or`, `filter-operators/isNull`, `order-nulls-first/nullsFirst` and every `mutation-roundtrip` capture now MATCH. The nine remaining diffs cluster into three defects, and `tools/relation-shape-probe.py` pins each shape with the exact responses (fresh tokens via `fetch_parity_pair()`): (1) the five `merge-many` rows all inherit from one Nudge gap — `createPerson` with `company: { connect: { where: { id } } }` creates the child on the reference (`{"id": ..., "company": {"name": "Initech"}}`) while Nudge answers `Column "company" does not exist on "person"` / `BAD_USER_INPUT` subCode `UNKNOWN_COLUMN`, i.e. the relation object reaches SQL as if it were a column, so `childBefore` is absent and `childAfter`, `dryRun`, `merge`, `singleId`, `unknownId` all fall out of it; the bare `connect: { id }` form fails on both planes with the same message, which is the shape 2.61.0 also refuses; (2) `rest-findMany` and `rest-detail/restSingle` differ on key presence, not value: 2.61.0 omits `company` (`node="<missing>"`) where Nudge emits `"company": null`; (3) `reverse-relation` answers data on the reference (`companies { edges { node { people { edges { node { name { firstName } } } totalCount } } } }` works) while Nudge raises `Column "edges" does not exist on "person"`, which settles the question left open earlier: 2.61.0 does support a nested to-many connection inside a connection edge, so this is a Nudge projection gap. A fourth, smaller divergence shows in the same probe: Nudge adds `subCode: "UNKNOWN_COLUMN"` and `userFriendlyMessage: "An error occurred."` on the relation-write error where the reference emits only `code: "BAD_USER_INPUT"`.
- Candidate-branch gate aftermath for the two lane merges (`b23f0d9` file upload + `9cd7a8c` REST relation on `merge-candidates`): the first gate on the merged tree was red — fmt produced a diff and clippy `-D warnings` reported 16 errors, every one of them inside `crates/server/src/file/**`, so the file-upload slice reached a gate for the first time at the merge rather than on its own lane. Resolved with the reference in hand: `CompletedUpload.mime_type` and the matching `mime_type` argument of `signed_completion` were removed because 2.61.0's `FileWithSignedUrlDTO` (`twenty-2610/packages/twenty-server/src/engine/core-modules/file/dtos/file-with-sign-url.dto.ts:6-21`) exposes exactly `id`, `path`, `size`, `createdAt`, `url`, which is what `project_completed` already projects, and the column is still written by the `UPDATE core.file SET status = 'UPLOADED' … "mimeType" = $3` statement; `StoredFileRow.mime_type` went with it, and both `SELECT`s now read `id, path, size, status::text AS status, "applicationId", settings`. Unused helpers were deleted rather than left to rot: `storage_path_is_safe`, `validate_folder_path`, `check_filename`, `build_file_info` (`file/validation.rs`), `looks_like_plain_text` (`file/mime.rs`), `ByteWindow` and its `length` (`file/storage.rs`), `LocalDriver::root`, `S3Driver::object_url` — upstream has no `storagePathIsSafe`/`validateFolderPath`/`looksLikePlainText` anywhere under `engine/core-modules/file`, `checkFilename` (`utils/check-file-name.util.ts:5`) has no importer outside its own spec, and Nudge already reaches the same validation through `validate_file_path` (`file/upload.rs`, `file/storage.rs:194`) and `assert_storage_path_is_safe` (`file/storage.rs`), while byte-range handling lives in `parse_byte_range`/`ByteRange` (`file/mod.rs:383-410`) mirroring upstream's `utils/resolve-byte-range.util.ts:44-73`. `build_upload_target` now takes a `FileLocation` built by the existing `UploadLocationParts::location` helper, which is what brought it under clippy's seven-argument ceiling, plus three `manual_contains` and one `collapsible_if` fix; the module had also never been formatted, so 284 lines of `file/upload.rs` are rustfmt. Still open on that plane: nothing validates a *folder* path (the deleted `validate_folder_path` was never wired to a call site, and the upstream `deleteFolder` mutation has no Nudge call site), no Nudge code produces an unsigned object URL, and the live upload/download round trip against the reference has not been re-measured since the merge.
- Re-measured on main after promoting the gated candidate (`7d553ed`, candidate rebuilt from the same commit and restarted on :3000, reference :3001, load 15 during the run): **0 gaps / 8 diffs**, down from 9. The two key-presence rows the REST relation merge was meant to address — `rest-findMany/findMany` and `rest-detail/restSingle` — now MATCH, so the earlier `"company": null` vs omitted-key divergence is gone from that surface. A row that was previously hidden appeared: `findMany-first2/findMany` DIFFs on `data.people.edges[0].node.company` with the reference answering `{"name": "Initech"}`. The Rust side of that row is not recorded because `record-parity.py` clips each printed detail at `DETAIL_WIDTH` (default 60) *after* joining `path: node=… rust=…`, so a long path plus a long node value silently truncated the `rust=` half — the row printed `node={"name": "Initech"} ` and nothing else. The per-value clip at 48 chars already bounds each side, so the default is now 200; `--selftest --offline` still passes all six checks, and the definitive per-row Rust values for this run need a re-measure at a quieter load.
- Channel-visibility live probe (port 3008 candidate against the v2.61.0 container on 3001, one shared workspace): seeded a `core.messageChannel` plus `core.calendarChannel` pair behind a `core.connectedAccount`, then read `messages`, `message`, `attachments`, `calendarEvents` and `messageThreads { messages }` on both servers in four rounds — foreign `userWorkspaceId` under METADATA, then message SUBJECT with calendar SHARE_EVERYTHING, then both SHARE_EVERYTHING, then the channel owned by the viewer's own userWorkspace under METADATA. 16 of 20 field-level shapes agree with the oracle; the 4 diffs are the same nested-thread read in every round, where the reference answers `{"id": null, "subject": null, "text": null}` and Nudge answers the redacted list. With the wiring in place but before the association-column and `::uuid` fixes in `crates/server/src/query/visibility.rs`, those same reads answered `INTERNAL_SERVER_ERROR` (`column a.messageChannel does not exist`, then `operator does not exist: uuid = text`), and with `id` left out of the selection the candidate leaked `subject`/`text` that the reference redacts. The seed rows were deleted after the run.
- Permissions and access-group planes on the same candidate: `tools/permissions-parity.py` reports 29 differences, all inside `workspace.permissionFlags` (15 on the reference against 23 on Nudge — Nudge adds AI, CONNECTED_ACCOUNTS, DOWNLOAD_FILE, EXPORT_CSV, IMPORT_CSV, PROFILE_INFORMATION, UPLOAD_FILE, VIEWS), with 0 differences across the 37 `objectRecordsPermissions` entries and their `unreadableFields`; that script's own `fetch_reference_token()` signIn fails against the shared workspace, so the run reused the cached `fetch_parity_pair()` token. `tools/access-group-parity.py` reports MATCH on an identical 2-record visible company set. `tools/record-parity.py` re-measured on this candidate at the same **0 gaps / 13 diffs** as `74d140c`.
- Shared-workspace harness: `tools/parity-compare.py:fetch_parity_pair()` signs up on Nudge, signs the same account into the reference (`/metadata signIn` → `getAuthTokensFromLoginToken`), activates the workspace and caches the pair in `NUDGE_PARITY_STATE` (mode 0600). Both servers then read one workspace, so a diff is behavior rather than seed data. Two reference constraints drive the flow: the container runs `IS_MULTIWORKSPACE_ENABLED=false`, so `getAuthTokensFromLoginToken` resolves `getDefaultWorkspace()` — the newest `core.workspace` row by `createdAt DESC` (`twenty-2610/.../workspace-domains.service.ts:76-133`) — which is why a token only works for the most recently created workspace; and a `CREATED` workspace cannot exchange at all, which is what Nudge sign-up writes today (`crates/server/src/auth/service.rs:200`) while the reference writes `ACTIVE`.
- REST error/shape parity: `tools/parity-rest-errors.py` — **18/18 probes match** live.
- Auth + metadata + record E2E: `tools/auth-e2e.sh` — **372/372 checks pass**.
- Metadata content: `tools/metadata-parity.sh` — **5 sections, 0 differences** (37 objects / 636 fields / 65 options / 123 indexes / 34 search fields).
- Workspace schema: `tools/prove-attnum-parity.sh` — **39/39 tables have identical ordered columns**. Re-run 2026-11-28 with `MINE_DB=default REF_DB=twenty_ref sh tools/prove-attnum-parity.sh`, which selects the oldest 39-table `workspace_*` schema on each side by `min(relfilenode)`: `workspace_adnhs8mmhg942ompri2gyd5ng` (Nudge-created, in the candidate's own database) against `workspace_6n57znb4w89f8r7xudebmf0` (created by the v2.61.0 container in `twenty_ref`), reporting `mine tables=39 ref tables=39 identical ordered columns=39 differing=0` in the same Postgres instance (`infra-db-1`:5433). The U7 standard-object seeding slice has its own offline check: `python3 tools/verify-standard-objects-attnum.py` walks the seeded object list and prints per-table `PASS` rows ending `37/37 tables ordered`; what that does not cover is the live DDL of objects a workspace creates after seeding (custom objects, and the `workspace_*.fieldMetadata` side effects), and the 40-table `workspace_*` schemas the reference container also carries in `twenty_ref` were not compared because the script pins a 39-table schema on both sides.
- Quality gates: fmt clean, clippy `-D warnings` clean, **5 core + 534 server tests** pass; `tools/test-workspace.sh` runs the full workspace serially against an isolated Postgres database and drops it on exit.
- Event layer: the `events.rs` monolith is split into `crates/server/src/events/` (`constants`, `clock`, `payload`, `gate`, `acl`, `record`, `registry` — 3,029 lines, 44 tests) and merged at `74d140c`; the SSE loop now drives `EventStreamRegistry::heartbeat` instead of a fixed 15 s `{}` frame, so streams no longer silently stop after the TTL. Nothing calls `publish_metadata`, `publish_queue_job` or `load_permission_flag_acl` outside tests yet — there is no `database_event` emitter in `crates/server/src`, 13 of the 17 upstream `@OnEvent` listeners are unported, and per-subscriber permission masking plus Redis pub/sub channels are absent.
- Lanes stopped by the 150-turn ceiling mid-edit, work committed and pushed but not yet gated: `852ccd26` at `8968b81` (webhook sender/rate-limit plus 269 new lines in `crates/server/src/metadata/api/handlers.rs`), `d8d950a3` at `b8ec30a` (file upload: `file/upload.rs` 1,235 lines, `drivers/local.rs`, `drivers/s3.rs`, `storage.rs`, `mime.rs`, `validation.rs`, `folder.rs`; `file.rs` became `file/mod.rs`). Both touched `query/entry/graphql.rs` and `events.rs`, so they conflict with the events split and need a serialized rebase.- Frontend gates: `tools/build-frontend.sh`, native clippy/tests and `wasm32-unknown-unknown` check pass; 32 front-core tests, 138 front-ui tests and 17 front-app tests pass. The app is served at `http://127.0.0.1:3000`. The release wasm is 2.4MB; the missing `target_features` section warning remains open until `wasm-opt` is available.
- Browser checkpoint: the built-in Browser renders `/gallery` with 8 data rows, no malformed row attributes and no horizontal overflow. Real pointer interactions pass for reset, sorting, selection, row activation, popover, collapsible and toast. The welcome heading/font metrics now match the reference; authenticated product-surface parity remains open.
- Auth browser checkpoint: email branching, validation, password visibility and reset notice are implemented. A strict live recapture of `/welcome` is stored in `parity/ui/welcome-diff.json`; it currently records 12 open differences at tolerance 0, including subpixel geometry, browser-resolved minimum sizes and the footer wrapper margin. Password, sign-in and toast ledgers are legacy evidence and require recapture.
- Auth surface checkpoint: the exact upstream Inter 400/500/600 font files are bundled. `parity/ui/welcome-reference.json`, `welcome-nudge.json` and `welcome-diff.json` are regenerated with the strict harness; full auth-surface parity remains open.
- UI evidence: reference/Nudge auth captures are in `parity/auth/`; live People-table and record-show captures are in `parity/people-index/` and `parity/record-show/`. The reusable DOM/style/icon/animation harness is `tools/ui-parity-harness.mjs`; it records all attributes plus selector/tolerance/ignore metadata, and `tools/ui-parity-harness.test.mjs` covers strict diff behavior. Evidence under `parity/ui/` is not a full-parity certificate.

### Database schema equivalence (2026-12-02, measured, closes the migration row)

`rust/tools/core-schema-diff.py` compares `information_schema` on the live reference database
(`twenty_ref`) and the live port database (`nudge_ui_parity`), with `--identity` so column defaults
are compared byte for byte rather than normalised:

- `core` tables: reference 83, port 81. The 2 absent on the port are `_typeorm_migrations` and
  `_typeorm_generated_columns_and_materialized_views` — TypeORM's own bookkeeping, which has no
  Rust counterpart. The port has **zero** extra `core` tables.
- `core` columns: reference 1229, port 1220. All 9 differences are the columns of those two ORM
  tables. Over the 1220 shared columns: **0** type mismatches, **0** nullability mismatches,
  **0** default mismatches (raw text, both directions).
- Enum types across `core`+`public`: 57 on each side, **0** missing, **0** extra, **0** label or
  label-order differences. `public` table count: 1 vs 1.
- Evidence: `rust/parity/backend/core-schema-columns-2026-12-02.json`; the tool exits non-zero if
  any of those counters becomes non-zero, so it can be re-run after every batch.

Open consequence for the current batch: a lane that adds a table breaks the zero-extra property and
must be recorded here. The event-outbox lane (`b20e184c`) introduces `core."databaseEvent"`
(`crates/server/migrations/core/20260101000400_core_database_event.sql`, 18 columns). The reference
has no event-, queue- or outbox-named table in `core` (measured over its 83-table list), and upstream
2.61.0 emits `DatabaseEvent` in-process (`twenty-server/src/engine/workspace-event-emitter/`) instead
of persisting it. Decision to record at merge: keep the table as port-side durability only if it is
not reachable from `/graphql` or `/metadata` (the differ must show no new rows for it), and list it as
a deliberate architectural deviation, not as parity.

### Measured checkpoints (2026-12-02, api-surface re-measure on the rebuilt reference)

- `rust/tools/api-surface-diff.py` ran end-to-end against the live reference (`twenty-ref`,
  :3001) and the port (:3000): 461 rows, 387 product divergences, 74 rows tagged `data-derived`,
  179 groups, artifacts `parity/backend/api-surface-diff-2026-12-02.json` and `-ledger.md`, and
  `UI_PARITY.md` re-synced from it. Row classes: 133 `dto-field-missing` and 77 `dto-field-extra`
  (both on core), 65 `op-placement` and 52 `arg-missing` / 15 `arg-default` / 2 `arg-required`
  (metadata), 43 `route-extra`, 17 `op-missing`, 15 `dto-field-type`, 30 error-battery rows over
  40 executed cases (8 differ), 2 `union-*`, 1 `introspection`, 1 `route-missing`, 6 `op-extra`.
- Two instrument corrections were needed before these numbers mean anything, and both changed the
  reading of the ledger rather than the coverage:
  - The object-name fetch was unpaged (`{ objects { … } }` answers 10 rows), so custom objects in a
    workspace were invisible to the fixture filter. The reference parity workspace carries a
    user-created object `probe`, and Twenty leaks its columns into the standard types
    (`Attachment.targetProbeId`, the `countEmpty/percentageEmpty…TargetProbe` aggregate family),
    which was measured as 74 product rows. The fetch now pages 500 and captures `isSystem`, the
    instrument derives the one-sided *user* object words per side, tokenizes each row
    (camelCase-aware, so `targetProbeId` yields `probe`) and tags it; `totals.workspaceDataRows`
    and `totals.oneSidedUserObjects` make the exclusion auditable. Removing the `probe` object from
    the reference workspace is a reference write and still needs explicit approval, so until then
    these 74 rows stay `data-derived` and out of `apiDivergences`.
  - The metadata plane was diffed kind-by-kind, but the port dispatches `/metadata` on the root
    field name, so 65 roots answer under a query *and* a mutation. Every one of those roots was
    counted twice: an `op-extra` under the kind the reference does not use, and an `op-missing`
    under the kind it does. The plane is now compared by root name, with the operation-type
    placement as its own row class. Consequence: the port has **zero** port-only metadata roots
    (67 `op-extra` rows collapsed to 0), and the real divergence is one dispatch-level defect
    worth 65 rows.
- Coverage from the same run: metadata plane 472/477 operations (99.0%), 506/560 arguments
  (90.4%), DTO fields and types 100%; core plane 520/534 operations (97.4%), 1262/1262 arguments
  (100%), 13903/14949 DTO fields (93.0%), 520/520 types (100%).
- Open clusters ranked by rows, each a single systematic fix (two of the three were independently
  re-proven with a live request on both sides; capture: `parity/backend/surface-claims-spotcheck-2026-12-02.json`,
  tool `rust/tools/spotcheck-surface-claims.py`):
  - `op-placement` on `/metadata` — CONFIRMED live: `mutation { getView { id } }` answered
    `Cannot query field "getView" on type "Mutation".` on the reference and
    `Field "getView" argument "id" of type "String!" is required, but it was not provided.` on the
    port, i.e. the port validated the root as a Mutation field. Closed by lane `feature/meta-op-kind`,
    merged in `401ffddb`: the root kind is registry data
    (`crates/server/src/metadata/api/operation_kind.rs:3`) and the plane is gated on it
    (`crates/server/src/metadata/api.rs:240`); re-measured on that build the class holds 0 rows
    (`parity/backend/api-surface-diff-2026-12-02-opkind.json`, `rows=393 apiDivergences=319
    dataDerived=74 gaps=0`). The row count moved with the argument work before that: 65 rows before
    `metadata/api/selection.rs:5167 ARG_SPECS` declared the missing arguments, 109 after
    (`parity/backend/api-surface-diff-2026-12-03-args.json`) because a tabled root now reaches the
    dispatcher under both kinds, and `rust/tools/api-surface-diff.py:1566
    probe_port_metadata_ops` counts any answer that is not `Cannot query field` as live.
  - 73 of the 133 `dto-field-missing` — the core DTOs do not DECLARE the scalar foreign-key sibling
    of each many-to-one relation (`{ __type(name: "Person") { fields { name } } }`: reference 28
    fields including `companyId`, port 27 without it) even though the port's resolver already
    answers it: `{ people { edges { node { id companyId } } } }` returns
    `{"id":"bc41a498-…","companyId":null}` byte-identically on both sides. So this is a
    contract-declaration gap (introspection-driven clients cannot see the field), not a data gap.
    Lane `feature/core-fk-scalar`. The remaining 60 are the `probe` fixture rows above. This cluster
    is re-measured in the "core scalar foreign-key siblings" checkpoint below.
  - metadata argument shape — 52 `arg-missing` / 15 `arg-default` / 2 `arg-required` rows against the
    reference contract; an argument that is accepted but ignored does not close a row. The registry
    side landed in `d5eca20d`: `ARG_SPECS` carries the
    argument specs introspection captured for 58 roots / 78 arguments
    (`parity/backend/metadata-args-2026-12-02.json`), `metadata/api/selection.rs:7762 ARG_DEFAULTS`
    carries 10 roots / 17 declared defaults, `argument_default()`
    (`metadata/api/selection.rs:11565`) feeds `handlers.rs:3750 argument_value`, and
    `validate_arguments` (`metadata/api/selection.rs:12152`) keeps a defaulted argument omittable
    while it still type-checks. The row classes `arg-missing` / `arg-default` / `arg-required`
    produce no rows: `/metadata` arguments 560/560 on a build of this branch measured on a second
    instance (`http://127.0.0.1:3010`, its own token, `:3000` left untouched) in
    `parity/backend/api-surface-diff-2026-12-03-final.json` — rows 421, API divergences 347,
    199 groups, against the 461 / 387 / 179 baseline in
    `parity/backend/api-surface-diff-2026-12-02.json`. The behaviour is measured live on the port
    and the reference side by side (`parity/backend/metadata-args-parity-final-2026-12-03.json`,
    `parity/backend/metadata-args-effects-final-2026-12-03.json`,
    `parity/backend/metadata-args-port-final-2026-12-03.json`). The frontend `destroyView` document
    was re-pointed at the reference shape `destroyView(id: String!)` (no `input:` wrapper, no
    subfield selection) in `front-app/src/dashboard.rs` and `records.rs`. An unbounded
    `objects{}`/`fields{}` read now answers the declared default `{"first": 10}`, measured against
    the reference's 10 on the same workspace. Still open around this cluster:
    - argument and enum-value ORDER were not measured by the differ: it compared arguments as a set,
      while the reference's live introspection order is the contract
      (`parity/backend/metadata-args-2026-12-02.json`). Handed from lane `feature/meta-op-kind` and
      measured by `rust/tools/measure-metadata-arg-order.py` into
      `parity/backend/metadata-arg-order-final-2026-12-03.json`: of the 87 `/metadata` roots the
      port declares with two or more arguments, 42 match the reference declaration order and 45 do
      not; none of the 45 is among the 58 roots this lane tabled. The three that were
      (`exportApplication`, `checkoutSession`, `createSubscriptionPaymentIntent`) are aligned and
      pinned by `newly_tabled_roots_keep_the_reference_argument_declaration_order`. The 45 belong to
      roots tabled by earlier work and stay open. Both orders are now instruments' job rather than a
      blind spot: the differ compares argument sequences itself (see the fidelity checkpoint below —
      48 of 92 `/metadata` roots and 74 of 261 core roots diverge) and compares enum value lists since
      `c1104788`, whose first live numbers arrive with the next re-measure.
    - the denominator moves when the operation-kind gate lands: with `ROOT_KINDS` live the reference
      leg enumerates 569 arguments, so 9 argument rows are expected to appear once
      `feature/meta-op-kind` merges. Re-run `rust/tools/api-surface-diff.py` after that merge.
    - 8 of the 10 `ARG_DEFAULTS` roots (`agentRuns`, `appKeyValue`, `deleteAppKeyValue`,
      `exportApplication`, `checkoutSession`, `createSubscriptionPaymentIntent`,
      `completeBookCallOnboardingStep`, `skipSyncEmailOnboardingStep`) resolve through the
      349-entry `STUB_ROOTS` table (`crates/server/src/metadata/api/service.rs:9878`, dispatched by
      `crates/server/src/metadata/api/handlers.rs:253` into `handlers.rs:274 stub_root`), so they
      declare the reference's argument defaults but no resolver reads the value — their behaviour
      against a real request is unproven.
    - `rust/tools/validation-probe-rest.py` still carries `destroyView` `valid_input` and
      `destroyViewField` / `destroyViewFilter` / `destroyViewSort` `valid_id` cases written against
      the port's earlier shapes. The registry declares `destroyView(id: String!)`
      (`metadata/api/selection.rs:7592`) and `input: DestroyView{Field,Filter,Sort}Input!` for the
      other three (`metadata/api/selection.rs:7626`, `:7635`, `:7752`), so those PORT-only cases
      need re-reading before that probe's output is used.
  - the REST leg now comes from route declarations, not from GET-probing every path
    (`rust/tools/api-surface-diff.py:1857 run_rest_surface`, landed with main): it diffs the port's
    `.route()` set against the pinned upstream controllers, and only records the probed status —
    marking `(the SPA shell)` (`api-surface-diff.py:1925 is_spa_shell`) when the body is HTML — so an
    SPA fallback no longer counts as a route. Measured on `:3010` with `NUDGE_FRONTEND_DIST` served:
    `route-missing` 71, `route-extra` 41, with `rest_group_note` (`api-surface-diff.py:1918`)
    attributing rows to the billing, MCP, AI-generate-text, webhook, OpenAPI, OAuth and
    metadata-alias todo clusters.
  - 77 `dto-field-extra` plus 15 `dto-field-type` on core (the connection-aggregate family and
    enum-flattened-to-string columns).
  - 40 `route-extra` on REST (the normalized census of 2026-12-02; 6 of the 46 were `:param`/`{param}` spelling artifacts), 20 core operation rows (`probe` CRUD is 14 of them; the meta-args leg counted the same class before the operation-kind gate as 17 `op-missing` + 6 `op-extra`), ~31 error-battery rows (6 of them the meta-args leg recorded as answers that differ rather than rows absent), 5 metadata `Subscription` roots, 3 union rows, 1 introspection row.
  - 28 reference-only REST routes proven live by GET on the reference (2026-12-03 leg of
    `rust/tools/rest-route-census.py`): 10 with no port route at all — `/client-config`,
    `/open-api/{core,metadata}`, the 5 `/.well-known/*` discovery documents,
    `/auth/apps/client-metadata.json`, `GET /mcp`, `/app/billing/credits` — and 18 `/rest/*` metadata
    aliases that match only at the auth guard. Details and upstream file:line in the census bullets
    below; the 21 `Cannot GET` answers are POST-only handlers and close as method artifacts.
  - New row, measured 2026-12-02 on `/metadata`: `query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }`
    answers `Operation "query" has more than one root field.` on the port
    (`crates/server/src/metadata/api/graphql.rs:196` counts `__typename` as a root field) while the
    reference validates the document and stops at its auth guard (`Missing authentication token`).
    graphql-js excludes introspection meta-fields from the root-field count. The core plane matches
    (`query{ __typename people(first:1){…} }` → `Authentication required` on both sides), so the fix
    is metadata-entry-local: exclude `__typename` from `operation.fields.len()` and keep projecting it.
  - New cluster, measured 2026-12-02 on the reference: the whole `/auth/apps` connection-provider
    route family is absent from the port (`grep -rn '\.route("/auth' crates/server/src` → 34 lines,
    none under `/auth/apps`; merge point `crates/server/src/auth/routes.rs:21-34`). Four rows the
    differ already counts as `missing-route` (`parity/backend/api-surface-diff-2026-12-02-agent-roots.json:6591-6615`)
    now carry their reference contract in `parity/backend/auth-apps-routes-2026-12-02.json`:
    `GET /auth/apps/client-metadata.json` → 200, `Cache-Control: public, max-age=3600`, and that key
    order `client_id, client_name, client_uri, logo_uri, software_id, software_version, redirect_uris,
    grant_types, response_types, token_endpoint_auth_method`; the three callbacks answer 302 to
    `<front>/settings/app-preferences?errorMessage=Authentication error: …` with the missing-parameter
    wording (`Missing required query parameters: applicationId, providerName, transientToken`,
    `OAuth callback is missing the \`code\` or \`state\` query parameter`, `Custom connection callback
    is missing the \`state\` query parameter`). Upstream: `connection-provider-oauth.controller.ts:40,62,78,192`
    and `connection-provider-custom.controller.ts:36,45,81`. `logo_uri` follows the front URL in
    upstream (`build-oauth-discovery-client-metadata.util.ts:18`); the reference instance answers the
    server origin only because its front-base config is unset. Not ported at all: the OAuth/custom
    authorization-handshake state machine behind `authorize` and both `callback` handlers, so the
    row closes with the route shapes plus a two-sided capture of each redirect, not with the client
    metadata document alone.
- New census, measured 2026-12-02 by `rust/tools/rest-route-census.py` (artifact
  `parity/backend/rest-route-surface-2026-12-02.json`): both legs come from route *declarations* —
  axum `.route()` strings under `crates/server/src` against `@Controller`/`@Get`/`@Post` decorators
  under the pinned `twenty-server` src, with `ApiPath` values, template literals and
  `{path: [...], version: …}` option objects resolved. A path segment carrying a value is compared
  by *position*, not by spelling: axum writes `{param}` and Nest writes `:param`, and both normalize
  to `{}`, so the two spellings pair instead of producing two false rows. Upstream `*` wildcard
  mounts are not named paths and stay out of both legs. That gives port 52, reference 93, **12
  overlapping** (`/auth/google`, `/auth/google/redirect`, `/auth/microsoft`, `/auth/microsoft/redirect`,
  `/auth/oidc/callback`, `/auth/oidc/login/{}`, `/auth/saml/callback/{}`, `/auth/saml/login/{}`,
  `/auth/saml/metadata/{}`, `/file-upload/{}`, `/file/{}/{}`, `/healthz`), **81 reference-declared
  routes the port does not register** (25 of them templated) and 40 port-declared routes upstream
  does not (none templated). The 81 group as
  `restAliases` 38 (`/rest/metadata/*`, `/rest/apiKeys`, `/rest/apiKeys/{}`, `/rest/webhooks/{}`,
  `/rest/dashboards/{}/duplicate`, `/rest/sdk-client/{}/{}`, `/rest/ai/generate-text`,
  `/rest/ai-front-components/drafts/{}`), `webhooks` 10, `connectionProvider` 6, `providerApis` 5,
  `wellKnown` 5, `oauthAuthorizationServer` 5, `emailing` 5, `discovery` 3, `billing` 2, `openApi` 2.
  The port-only direction is GET-probed against the read-only reference (no mutating verb is ever
  sent, and a templated path is never probed because it would need invented identifiers): 38 of the
  40 answer 404 there, 1 answers the SPA shell (`/`, the catch-all in
  `crates/server/src/routes/mod.rs:55-84`), and 1 answers something else — `/graphql` 200, which is
  mounted outside any `@Controller`. `api-surface-diff.py` now
  drops a `route-extra` row when the reference answers non-404 and non-shell instead of trusting the
  decorator scan, and records the 6 templated pairs as declaration-only parity rows in
  `restSummary.pairedTemplated` rather than as gaps. The 40 real extras are the port's own
  REST auth surface (`/auth/sign-up`, `/auth/token`, `/auth/otp/*`, `/auth/workspace-invitations/*`):
  Twenty 2.61.0 has no REST auth routes at all — its 18 `/auth/*` routes are SSO redirects and auth is
  GraphQL on `/metadata` — so each row closes when the caller moves to the `/metadata` operation
  (`crates/front-app/src/auth.rs:357,369,397` are the only product callers) or the route is deleted,
  not when a probe happens to 404.
- Census reconciliation (2026-12-02, the earlier premise corrected by measurement): the census bullet
  above previously claimed the differ under-counted the port leg and over-counted the reference leg.
  That is falsified on the same source: the differ's collector finds 62 reference routes and the lane's
  separate collector `rust/tools/reference-rest-surface.py` finds 60 under its own rules, so the differ
  was not blind to routes — its return filter dropped every upstream `:param` route while the port leg
  kept its `{param}` routes. The asymmetry, not a count gap, produced the 6 false `route-extra` rows
  (`/auth/oidc/login/…`, `/auth/saml/login/…`, `/auth/saml/metadata/…`, `/auth/saml/callback/…`,
  `/file-upload/…`, `/file/…`). Both collectors now normalize a parameter segment to `{}`, so the legs
  are symmetric: port 52 declared with 6 templated, reference 93 declared with 31 templated. Set
  algebra between the two reference collectors: the lane's 98 paths are 9 wildcard mounts (`/rest/*path`
  and its 5 sub-paths, `/rest/batch/*path`, `/s/*path`, `/public-assets/:workspaceId/:applicationId/*path`,
  `/files/application-registrations/:applicationRegistrationId/*path`) plus 89 named routes; the differ
  covers those same 89 and adds the 4 paths that live in a `{path: [...]}` alias array the lane reads only
  as its first element (`/rest/metadata/apiKeys`, `/rest/metadata/apiKeys/{}`, `/rest/metadata/webhooks` and
  `/rest/metadata/webhooks/{}`), while excluding wildcards because a `*` mount is not a nameable path and
  cannot be paired or probed. 93 = 98 - 9 + 4. Adopting the lane's collectors is therefore closed as
  unnecessary: the differ counts the same named routes, keeps the alias-array routes, and is the leg that
  also probes the live reference. The per-route verdict in *REST route superset (2026-12-02, live re-probe)*
  — 9 parity, 37 retained port-only, 3 deleted, 14 misfiled POST-only upstream controllers — remains the
  row to work from, with `parity/backend/rest-routes-2026-12-02.json` as its evidence.
- Reference-only routes now have a live leg (2026-12-03, same artifact
  `parity/backend/rest-route-surface-2026-12-02.json`, written 2026-12-02T17:42Z):
  `rust/tools/rest-route-census.py` GET-probes the reference-only direction on the read-only reference
  instead of leaving it declaration-only. Of the 81 reference-only paths, 25 are templated and stay
  declaration-only, 7 are token/authorization-code exchanges and are deliberately **not** sent (`/emailing/unsubscribe`,
  `/application-registration-claim/github/callback`, `/auth/apps/callback`, `/auth/apps/custom/callback`,
  `/auth/oauth-propagator/callback`, `/auth/{google,microsoft}-apis/get-access-token` — listed in
  `TOKEN_EXCHANGE_GETS`; a request there is a state transition even when a malformed one would be
  rejected), leaving 49 probed: **28 are live routes**, 21 answer Nest `Cannot GET`/404 because the
  handler is POST-only (`/oauth/*`, `/webhooks/*`, `/apps/connections/*`, `/cloudflare/*`,
  `/emailing/unsubscribe/{all,preferences}`, `/app/billing/charge`) or is a browser redirect that a
  bare GET does not reach (`/auth/apps/authorize`, `/auth/{google,microsoft}-apis`) — those rows are
  method/alias artifacts, not missing endpoints.
- The 28 live rows split into two very different defects, measured on both sides:
  - **18 `/rest/*` aliases already agree on the unauthenticated body.** `GET /rest/metadata/objects`,
    `/rest/apiKeys`, `/rest/webhooks` give `{"statusCode":403,"messages":["Missing authentication
    token"],"error":"FORBIDDEN_EXCEPTION"}` on the reference and the same three fields in a different
    key order on the port. That agreement is the auth guard firing first on both sides, not contract
    equality: the port mounts `/rest` as one catch-all (`crates/server/src/query/entry/rest.rs:78`,
    `/{*path}` behind `routes/mod.rs:38-44`), so an authenticated `/rest/metadata/objects` is resolved
    as *record* `objects` of an object literally named `metadata`, while the reference routes it to the
    metadata controllers (`engine/metadata-modules/object-metadata/controllers/object-metadata.controller.ts`,
    `.../field-metadata/...`, the 5 `view*` controllers, `.../page-layout{,-tab,-widget}/...`,
    `.../webhook/...`, `engine/core-modules/api-key/controllers/api-key.controller.ts`,
    `engine/core-modules/sdk-client/controllers/sdk-client.controller.ts`,
    `engine/metadata-modules/ai/ai-generate-text/controllers/ai-generate-text.controller.ts`). The row
    closes with a metadata-CRUD REST layer (or a reserved-segment rule that refuses an object named
    `metadata`), not with the 403.
  - **10 routes the port does not mount at all** — port 404 vs reference 200/403/405, measured on
    :3000 and :3001 in the same pass: `/client-config` (ref 200 with the full client-config document,
    `engine/core-modules/client-config/client-config.controller.ts:14`), `/open-api/core` and
    `/open-api/metadata` (ref 200 OpenAPI 3.1.1 documents, also aliased as `/rest/open-api/*`,
    `engine/core-modules/open-api/open-api.controller.ts:23,34`), the five discovery documents
    `/.well-known/oauth-authorization-server`, `/.well-known/oauth-protected-resource`,
    `/.well-known/oauth-protected-resource/mcp`
    (`engine/core-modules/application/application-oauth/controllers/oauth-discovery.controller.ts:24,68,79`)
    and `/.well-known/api-catalog`, `/.well-known/mcp/server-card.json`
    (`engine/core-modules/well-known/controllers/well-known.controller.ts:21,37`),
    `/auth/apps/client-metadata.json` (`.../connection-provider/connection-provider-oauth.controller.ts:62`),
    `GET /mcp` (ref 405 with a JSON-RPC body: `HTTP method GET is not allowed. This MCP endpoint only
    accepts POST requests.`, `engine/api/mcp/controllers/mcp-core.controller.ts`) and
    `/app/billing/credits` (ref 403, `engine/core-modules/billing/app-billing/app-billing.controller.ts:71`).
    The port's 404 bodies are the Nest-shaped fallback in `crates/server/src/routes/mod.rs:55-70`
    because this instance runs without `NUDGE_FRONTEND_DIST`; with a dist the same paths answer the SPA
    shell, which is why the census classifies by body shape rather than status alone.
- The census re-ran on `1b7acb6f` at 18:19Z (`rust/parity/backend/rest-route-surface-2026-12-02.json`)
  and the split is now `port 53 / ref 93 / overlap 13 / refOnly 80 / portOnly 40`. The largest single
  cluster among the 80 is `restAliases`: 38 routes, all under `/rest`. The method sets come from the
  decorator parse, so the shape is exact: every collection is `GET` + `POST`, every `{id}` item is
  `GET` + `PATCH` + `DELETE`, and only two items add `PUT` (`/rest/metadata/fields/{}` and
  `/rest/metadata/objects/{}`). That is 17 metadata entities (`apiKeys`, `fields`, `objects`,
  `pageLayouts`, `pageLayoutTabs`, `pageLayoutWidgets`, `views`, `viewFields`, `viewFilters`,
  `viewFilterGroups`, `viewGroups`, `viewSorts`, `webhooks`) plus `/rest/apiKeys`, `/rest/webhooks`,
  `/rest/sdk-client/metadata`, `/rest/sdk-client/{}/{}`, `/rest/ai/generate-text`,
  `/rest/ai-front-components/drafts/{}`, `.../drafts/{}/preview-error`, `/rest/front-components/{}`,
  `/rest/front-component-shared-dependencies/{}` and `/rest/dashboards/{}/duplicate`.
- Two lanes in the ownership map below produced nothing, and the record here corrects that so nobody
  reads their session ids as commits: `bdeb060a-0f33-5a3d-aab9-7d58169c7ec5` and
  `70c70bfb-1ae9-5329-a417-781f0af3a3d5` are Qoder *session* uuids, not object names — `git cat-file`
  on their 8-char prefixes fails with "Not a valid object name" for that reason. Their branches
  (`feature/rest-metadata`, `feature/api-surface-recheck`, and `feature/meta-args-recheck`) all still
  point at main's ancestor `9b1c3e26` with zero unique commits and clean worktrees. So the
  `/rest/metadata` layer is not "awaiting review", it is unimplemented, and the API-surface
  re-measure is not a lane deliverable — it is the post-batch gate leg (`#99`). The REST block is
  handed to `.worktrees/rest-metadata-crud` with the reference's own contract as the source:
  `GET /open-api/metadata` answers 200 without credentials and returns the OpenAPI 3.1.1 document for
  exactly these routes, so the DTO/argument shapes come from that capture rather than from any write
  against the read-only reference.
- Gate leg D (2026-12-02, `/tmp/gate-harness-d-raw.log`): the canonical harness on the batch-A merge
  measured 1618 passed / 13 failed. Every failure carries the same database error, not a logic
  difference: `column "actorSource" of relation "databaseEvent" does not exist`, raised from the outbox
  write in `crates/server/src/events/outbox.rs:186` and reached through 13 record-mutation tests
  (`query::entry::graphql::tests::bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`
  and 12 others, list in the log). Cause: commit `b20e184c` added the column to the INSERT and the
  read-back projection (`outbox.rs:247,310`) but no migration ever declared it, and `b20e184c` is not an
  ancestor of the last green harness stamp `d90b7f39`, so no gate ran over it — the batch-A merges did not
  introduce it. Fix forward: `crates/server/migrations/core/20260101000500_core_database_event_actor_source.sql`
  adds `"actorSource" character varying` (nullable, matching `Option<&str>` and the four values the reader
  maps at `outbox.rs:247-253`: MANUAL, API, APPLICATION, AGENT) as a NEW migration rather than editing
  `20260101000400_core_database_event.sql`, because sqlx refuses a modified already-applied migration.
  Proven on a scratch database before the gate re-run: applying the 6 core migrations in order yields the
  column, and the exact INSERT column list from `outbox.rs:184-187` writes and reads back
  `actorSource=AGENT` (script `/tmp/prove-actor-source.sh`). Upstream 2.61.0 has no `core.databaseEvent`
  table at all — measured read-only against the reference: `core` holds 83 tables, none named like an event
  table — so the outbox shape is the port's own durability design and this row closes on the port's internal
  consistency plus the harness, not on a two-sided capture.
- Gate leg E (2026-12-03, `/tmp/gate-e-harness.log` then `/tmp/gate-e-rerun3.log`, HEAD `8c8c6604`):
  fmt 0 / clippy 0, harness 1628 passed / 3 failed, re-run 1629 passed / 2 failed. The migration fix
  closed all 13 `actorSource` rows from leg D. The re-run discriminates the three:
  `webhook::service::tests::an_exhausted_bucket_still_delivers_the_admitted_events_through_the_worker`
  passed the second time (it asserts a bucket value at `crates/server/src/webhook/service.rs:1448`,
  left 2 / right 60) so that red is timing under concurrent lane gates rather than product code.
  Two failures reproduced in both runs and stay open:
  `query::visibility::db_tests::channel_visibility_masks_database_queries_and_injects_find_one_relation_columns`
  at `crates/server/src/query/visibility.rs:3218` (an owner-visible attachment's `targetMessage`
  relation column reads `Null` although the fixture seeded the message id) and
  `webhook::service::tests::process_claimed_retries_subscription_reload_failures_only_to_the_queue_limit`
  at `crates/server/src/webhook/service.rs:949` (`HGET {prefix}:attempts` returns nil, so the bounded
  retry path never wrote the attempt count). Both assertions stand; the work is the relation-column
  projection and the attempts-hash write.
- Signed introspection on `/metadata` (measured 2026-12-03 against the running port at
  `http://127.0.0.1:3000`, token re-minted with `rust/tools/mint-port-token.py`, workspace
  `225e7928-…`): the reference answers `{ __type(name:"WorkflowActionType") { name enumValues { name } } }`
  and `{ __schema { queryType { name } } }` with data for a bearer token; the port answers both with
  `GRAPHQL_VALIDATION_FAILED` / `GraphQL introspection has been disabled, but the requested query
  contained the field "<x>".`, and the body is the same with the bearer header removed. The validator
  already models the signed case (`introspection_errors` at
  `crates/server/src/metadata/api/selection.rs:12408`, asserted as empty for a signed caller at
  `selection.rs:14036` and `selection.rs:14100`, commit `b7c862c0`), so what is unproven is which layer
  decides "signed" on the HTTP path — the listening process started 00:11 while the binary on disk is
  00:40, so a stale build is not ruled out. Open task: restart :3000 from the merged build, re-send the
  two queries, then either close the row or fix the caller classification.
- Workflow executor census (2026-12-03, `rust/tools/workflow-executor-census.py`, artifacts
  `rust/parity/workflow/workflow-executor-census-2026-12-02.json` and
  `rust/parity/workflow/reference-workflow-schema-2026-12-03.json`): the reference serves
  `WorkflowActionType` on `/metadata` with exactly 23 members in the order CODE, LOGIC_FUNCTION,
  MCP_TOOL, SEND_EMAIL, SEND_CHAT_MESSAGE, DRAFT_EMAIL, CREATE_CALENDAR_EVENT, CREATE_RECORD,
  UPDATE_RECORD, DELETE_RECORD, UPSERT_RECORD, FIND_RECORDS, PICK_RECORD, FORM, FILTER, IF_ELSE,
  HTTP_REQUEST, AI_AGENT, CLASSIFY, ITERATOR, EMPTY, DELAY, WAIT_FOR_EVENT, and `WorkflowRunStatusEnum`
  on core `/graphql` with 7 (NOT_STARTED, RUNNING, COMPLETED, FAILED, ENQUEUED, STOPPING, STOPPED).
  Trigger kinds are the 4 in `modules/workflow/workflow-trigger/types/workflow-trigger.type.ts:9-14`
  (DATABASE_EVENT, MANUAL, CRON, WEBHOOK). One switch resolves every step type —
  `modules/workflow/workflow-executor/factories/workflow-action.factory.ts:64-108` — over 19 runnable
  directories (~10,014 production lines) with 37 orchestration utils under `workflow-executor/utils`,
  and `/metadata` puts the enum in the served API through
  `GettingStartedWorkflowPreviewAction.type: WorkflowActionType!`.
  Main's tree named 2 of the 23 types anywhere under `crates/server/src/workflow` (`FORM`, `EMPTY`) and
  executed none: `workflow/dispatcher.rs` enqueues a run with `WORKFLOW_RUN_STATUS_ENQUEUED`
  (`workflow/repository.rs:13`) and nothing advanced the steps. That surface landed as `6464d093` — the
  enum (`workflow/actions/action_type.rs:6-30`), per-type settings validation in `actions/settings.rs`
  (2,295 lines), executor error codes in `actions/error.rs`, the run machine in `runner/machine.rs`
  (814) / `runner/state.rs` (972) / `runner/execute.rs` (441, `StepActionRunner` seam at line 25) and
  variable resolution over the upstream context-path grammar (`variable/path.rs` 398,
  `variable/template.rs` 202) — and `feature/workflow-actions` `7d111feb` supplies the two implementations
  that seam needed: `LiveStepRunner` (`actions/live.rs:614`) and `ProgressWriter` (`executor.rs:107`),
  driven from `dispatcher.rs:684`. Dispatched by the live runner: CREATE_RECORD, UPDATE_RECORD,
  UPSERT_RECORD, DELETE_RECORD, FIND_RECORDS, HTTP_REQUEST, SEND_EMAIL, DRAFT_EMAIL, FILTER, IF_ELSE,
  ITERATOR, DELAY, FORM, EMPTY (14). Still on the unsupported arm (`actions/live.rs:639`,
  `actions/exec.rs:1162`): CODE, LOGIC_FUNCTION, MCP_TOOL, SEND_CHAT_MESSAGE, CREATE_CALENDAR_EVENT,
  PICK_RECORD, AI_AGENT, CLASSIFY, WAIT_FOR_EVENT (9). Open rows: implement those 9 against the reference
  runnables in the table above, add tests for `exec.rs`/`live.rs`/`executor.rs` (none today), resolve the
  MANUAL, CRON and WEBHOOK trigger kinds that `repository.rs:114` skips, and pin each type's output
  contract from the runnable source and its unit tests (the reference database is read-only, so a step is
  never executed there) before closing any row on port-executed runs.
- Census re-run on the branch (2026-12-03, same instrument, executed inside
  `.worktrees/workflow-executor`, artifact
  `.worktrees/workflow-executor/rust/parity/workflow/workflow-executor-census-2026-12-02.json`):
  `port step types with a dispatch site: 23/23` versus `2/23` on main `0f793d6e`, and the reference
  legs unchanged (`WorkflowActionType` 23, `WorkflowRunStatusEnum` 7, trigger kinds
  DATABASE_EVENT/MANUAL/CRON/WEBHOOK). Read that number with the instrument's own limit: the port/source
  leg counts a type name appearing as a dispatch site, so the branch's per-type settings-validation
  table satisfies it for all 23 without proving a runnable — the row "implement the concrete per-type
  runners" stays open. The port/live leg was refused on both runs (`Connection refused`, no server on
  the measured port), which is the same open row as the stale `:3000` build above.
  Work list for the runner lanes, sized from the reference leg (`referenceDir`, production lines):
  `record-crud` 1,196 covering CREATE_RECORD, UPDATE_RECORD, DELETE_RECORD, UPSERT_RECORD, FIND_RECORDS,
  PICK_RECORD; `filter` 974 (FILTER); `iterator` 690 (ITERATOR); `mail-sender` 644 (SEND_EMAIL,
  DRAFT_EMAIL); `ai-agent` 494 (AI_AGENT); `code` 464 (CODE); `mcp-tool` 433 (MCP_TOOL, and the only
  directory also throwing `WorkflowVersionStepException`); `http-request` 392 (HTTP_REQUEST);
  `delay` 274 (DELAY, the only directory also throwing `WorkflowRunException`); `if-else` 212 (IF_ELSE);
  `classify` 189 (CLASSIFY, also throws `AiException`); `send-chat-message` 185; `logic-function` 146;
  `create-calendar-event` 138; `wait-for-event` 116; `form` 78; `empty` 51.
- Error-contract lane (2026-12-02, `feature/error-contract`, capture
  `parity/backend/error-contract-2026-12-02.json`, reference person count 1→1): the shared
  extension builder in `crates/server/src/metadata/api/errors.rs` now emits
  `userFriendlyMessage` and the reference missing-argument envelope via
  `GraphQlError::missing_argument`, and `crates/server/src/query/entry/graphql.rs` routes
  `required_id`/`required_object` through it and refuses subscriptions the way the reference does.
  Closed on core `/graphql`: `missing-required-argument` (`id` → `Missing required argument: "id"
  (UUID)` + subCode `INVALID_QUERY_INPUT` + `An error occurred.`), `page-layout-create-bad-payload`
  (`data` → `(object)`), `page-layout-destroy-bad-payload` (`id` → `(UUID)`),
  `anonymous-subscription-introspection` (bare `Schema is not configured to execute subscription
  operation.`, no data, no `extensions`; the port already advertises `subscriptionType: null`).
  Still open, intentionally not faked:
  - metadata `null-in-non-null-variable` and `literal-in-variable-position` (11 battery rows): the
    port serves data instead of erroring because `/metadata` does not detect a null supplied to a
    non-null variable nor an unused declared variable. Detection lives in
    `crates/server/src/metadata/api/selection.rs::validate` (the `coercion` set) and
    `response_status`, both owned by the metadata lane, not this one. `response_status` already
    returns 400 when `coerce` is true, so the metadata fix is to push
    `GraphQlError::user_input("Variable \"$n\" of non-null type \"Int!\" must not be null.")` with
    `coerce = true` and a new `GraphQlError::with_http_status(400)` plus
    `.with_user_friendly_message("An error occurred.")` (add alongside its call site), and to emit
    `GraphQlError::validation("Variable \"$n\" is never used.")` for the unused-variable case.
  - `unknown-field-under-connection-node:core` (5 rows) — implemented this block, no longer a
    divergence. A selected name absent from the object's metadata now projects as `null` while the
    rest of the selection still resolves, matching the reference (`people{edges{node{id bogusZzz}}}`
    → `data.people.edges[0].node = { id, bogusZzz: null }`, no `errors`). The null-projection column
    is built in `select_columns` (`crates/server/src/query/runner/base.rs:1087`, marker
    `ColumnShape::is_null_projection` at `crates/server/src/query/repository/table_shape.rs:35`) and
    rendered as a literal `NULL AS "…"` in `render_select_list`
    (`crates/server/src/query/runner/base.rs:1201`), so it never references a physical column.
    Preserved distinction: a name that IS in metadata but has no physical column still returns
    UNKNOWN_COLUMN (`crates/server/src/query/runner/base.rs:1087`). Upstream basis: the reference's
    direct-execution skips validation and shapes the null at response time
    (`graphql-format-result-from-selected-fields.util.ts:156`), never adding an unknown name to the
    SELECT (`common-selected-fields.parser.ts:87-153`), while a metadata field missing its column
    throws (`build-select-statement.util.ts:322-327`). Measured on the live reference: a deeper
    unknown object (`node { companyX { id } }`) also returns `companyX: null`; unknown names in
    `filter`/`orderBy` still error (`INVALID_ARGS_FILTER` / `FIELD_NOT_FOUND`), so the null applies
    only to selection projection.
  - `undeclared-variable:core` (message only): the reference has no `findManyPeople` on `Query`, so
    `errors[0]` is `Cannot query field "findManyPeople" on type "Query".`; the port intentionally
    serves `findManyPeople` as a core alias, so `errors[0]` is the undeclared-variable error.
    code/extensionKeys already match.
  - the 3 `union-*` rows and 1 `introspection-surface` row are `metadata/api/selection.rs`
    `TYPE_REGISTRY` gaps, outside this lane.
- What moved since the morning run of the same instrument: metadata operations 26.8% → 99.0%
  (349 raw agent-domain roots registered), core arguments 90.5% → 100%, metadata arguments
  88.4% → 90.4%, core DTO field-shape diffs 330 → 15. The shape rule that produced the last two
  is in the registry, not the SDL: a `TYPE_REGISTRY` entry contributes nothing unless its root is
  also listed in `ROOT_FIELDS`, and a generated stub registry must not shadow a root the port
  implements (`crates/server/src/metadata/api.rs:247`, `:462`).
- Reference reproduction note, because a rebuilt container cannot sign tokens until this is done:
  the surviving `core."signingKey"` row carried `enc:v2:08141e27:…`, and `08141e27` is the
  sha256-prefix of a raw key derived from the previous `APP_SECRET`
  (`twenty-2610/packages/twenty-server/src/engine/core-modules/secret-encryption/utils/resolve-encryption-keys-or-throw.util.ts`
  takes `ENCRYPTION_KEY` when set, otherwise `APP_SECRET`; `compute-encryption-key-id.util.ts`
  hashes it). None of the recoverable secret candidates produced that key id, so
  `getCurrentSigningKey` returned null and `jwt-wrapper.service.ts:56` raised
  `No active signing key available to sign asymmetric token`. Deleting that single row (approved
  as a one-row exception to the read-only rule) makes `jwt-key-manager.service.ts` generate and
  persist a fresh EC P-256 pair under the current secret, after which
  `rust/tools/mint-reference-token.py` mints a working token. Consequence: previously encrypted
  column secrets are unreadable, which does not affect wire/DTO/UI measurement.

### Measured checkpoints (2026-12-02, core scalar foreign-key siblings)

- The core DTOs derive one scalar sibling per many-to-one relation from relation metadata rather
  than a name list: `crates/server/src/query/entry/schema.rs:958` (`relation_scalar_sibling` — the
  sibling name is `compute_relation_join_column_name`, `crates/server/src/metadata/names.rs:147`,
  and the type is `ID` or `ID!` from the field's own `is_nullable`) with the already-declared
  collision filter at `schema.rs:977`. It is wired into the SDL object block at `schema.rs:369`
  and into live core introspection at `crates/server/src/query/entry/graphql.rs:4794`.
- Declaring the sibling is not enough for the value to come back: the runner keys each record by the
  column's registered `field_name`, and a many-to-one join column is registered under the *relation*
  name, so a document selecting `companyId` read an absent key. Measured live: the pre-change build
  (`:3000`) answers `{"companyId":null,"company":{"id":"52e4691d-…"}}` for a person that owns that
  company, while this branch answers
  `{"companyId":"52e4691d-d8a5-4b12-928d-7356d6e5fef3","company":{"id":"52e4691d-…"}}` for the same
  document. The re-key happens on the record, not in the select list:
  `crates/server/src/query/runner/base.rs:1130` (`project_requested_join_columns`, composite children
  excluded) called after `format_result_rows` at `query/runner/find_one.rs:143`,
  `query/runner/find_many.rs:339` and `query/runner/nested.rs:109`/`:212`. It keys off the caller's
  requested names, so `find_one`'s own relation injection (`query/runner/find_one.rs:107`) keeps
  projecting an injected join column under the relation name — the contract pinned by
  `a_to_one_relation_name_still_projects_its_join_column` and asserted by the channel-visibility DB
  test at `query/visibility.rs:3218` — and a document that selects both names gets both keys. The
  generated SQL is unchanged, pinned by
  `a_requested_join_column_re_keys_the_record_without_changing_the_selection`. The morph-head
  predicate is shared with the DDL builder, now `pub` at
  `crates/server/src/query/repository/table_shape.rs:77`.
- The `__type` field-count oracle, measured on the pre-change build (`:3000`) against the reference
  and re-measured on this branch (`:3100`): `Person` 27 → 28 of 28, `Opportunity` 22 → 25 of 25,
  `TimelineActivity` 26 → 36 of 37, `NoteTarget` 13 → 17 of 18, `Attachment` 21 → 29 of 30. The three
  short types are short by exactly the `targetProbe`/`targetProbeId` pair of the fixture `probe`
  object, and each of them also carries a port-only `target` field that is already counted in
  `dto-field-extra`; no relation-scalar name is missing on any of the five. Superseded by the
  2026-12-03 checkpoint below: with the head gone the same `__type` documents read `Person` 28 of
  28, `Opportunity` 25 of 25, `CalendarEventTarget` 18 of 18, `MessageThreadTarget` 18 of 18,
  `TimelineActivity` 35 of 37, `NoteTarget` 16 of 18, `Attachment` 28 of 30.
- Reference type strings for all 73 cases are captured in `parity/backend/core-fk-scalar-2026-12-02.json`
  (`tools/capture-core-fk-scalar.py --side both`): 59 `ID`, 14 `ID!`, the non-null set being
  `AgentChatThreadParticipant.threadId`/`.workspaceMemberId`, `AgentChatThreadTarget.threadId`,
  `AgentMessage.threadId`, `AgentMessagePart.messageId`, `AgentMessageReaction.messageId`,
  `CalendarChannelEventAssociation.calendarEventId`, `CalendarEventParticipant.calendarEventId`,
  `CalendarEventTarget.calendarEventId`,
  `MessageChannelMessageAssociationMessageFolder.messageChannelMessageAssociationId`,
  `MessageListMember.listId`/`.personId`, `MessageParticipant.messageId`,
  `MessageThreadTarget.messageThreadId`. Both legs declare 73/73 with 0 type mismatches and 0
  port-only siblings, and no `probe`-shaped sibling appears on either side.
- Unlinked-relation behaviour was measured, not assumed: the reference answers
  `{"id":"…","companyId":null,"jobTitle":"","company":null}` for a person with no company — `null`
  for the join column even though its optional `Text` columns are stored as `''`. `information_schema`
  in `twenty_ref` reports every core join column as `uuid / nullable YES / no default`, and the 10
  captured documents are `identicalAfterIdStripping: true` in the artifact's `rowCompare`.
- The same instrument re-measured against this branch (port on `:3100` over the harness DB):
  `rows=388 apiDivergences=314 dataDerived=74 gaps=0`, core coverage 14779/14949 DTO fields (98.9%)
  where the 461-row checkpoint above read 13903/14949 (93.0%). One row class moved —
  `core/dto dto-field-missing` 133 → 60 — and the 60 left are the `probe` fixture rows above (5
  `…targetProbeId` plus the `TargetProbe` aggregate family). `dto-field-extra` is unchanged at 77
  and no new class appeared.
- Open rows from this checkpoint:
  - Field order is not parity: the siblings append at the end of each object block/spec while the
    reference interleaves them in its scalar block — measured `Person.companyId` is index 8 of 28
    on the reference and 27 of 28 on the port (`schema.rs:369`, `query/entry/graphql.rs:4794`). The
    differ compares field *sets*, so the ledger cannot see this.
  - The 14 `ID!` come from the fixture workspace's field-metadata nullability (`schema.rs:958`),
    while the reference's SQL join columns are all nullable `uuid` and its `/metadata` reports
    `isNullable: true` for every relation field — the reference's non-nullness is asserted at its
    ORM DTO layer, so a workspace with different metadata nullability drifts.
  - Reference *populated* sibling values are uncaptured: the parity workspace has no rows in
    `noteTarget`/`taskTarget`/`messageThreadTarget`/`timelineActivity` and no person with a company,
    and the other reference workspaces hold populated join columns but no credential usable under the
    read-only rule. Populated ids are measured on the port only.
  - Multi-root core queries still answer `Operation "query" has more than one root field.`
    (`crates/server/src/metadata/api/graphql.rs:198`) where the reference returns both roots —
    already tracked at `UI_PARITY.md:4957`.

### Measured checkpoints (2026-12-03, the polymorphic morph head)

- One classifier now serves both directions of the relation rule:
  `crates/server/src/query/entry/schema.rs:944` (`core_relation_field_kind`, enum at `:937`) maps a
  field to `NotRelation` / `RelationColumn` / `MorphChild` / `MorphHead`, and `MorphHead` is the
  predicate the workspace DDL builder already uses, made `pub` at
  `crates/server/src/query/repository/table_shape.rs:77` (`field_type == MorphRelation` and
  `morph_id == universalIdentifier`; a head also carries no `relationTargetObjectMetadataId`). Its
  consumers are the SDL object block (`schema.rs:318`, head field skipped), the scalar-sibling rule
  (`schema.rs:958`, siblings for `RelationColumn` and `MorphChild` only, `ONE_TO_MANY` excluded,
  wired at `:369`), the aggregate rule (`schema.rs:1225`, skip test at `:1233`, called for the
  connection at `:379`, the order-by-with-group-by aggregate input at `:406` and the
  `…GroupByConnection` at `:475`) and the live core introspection specs
  (`crates/server/src/query/entry/graphql.rs:4726`-`:4729` for objects, `:4794` for siblings,
  `:4817`/`:4831`/`:4872` for the aggregate specs).
- Reference behaviour was measured, not inferred, with one
  `{ __type(name: "X") { name fields { name } } }` document against both sides (reference `:3001`
  with the `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` Host header, this build on `:3100`); the
  30 type pairs are stored in `parity/backend/core-fk-scalar-2026-12-02.json` under
  `aggregateLeg`/`aggregateCompare` and re-capturable with
  `tools/capture-core-fk-scalar.py --aggregates`. Three shapes, three different answers: a morph
  **child** keeps both its scalar sibling and the aggregate family (`countEmptyTargetCompany`,
  `countEmptyTargetPerson`, `countEmptyTargetOpportunity` are present on both sides), a morph
  **head** keeps neither and is not declared at all (`target` absent from `NoteTarget`, `TaskTarget`,
  `TimelineActivity`, `Attachment`, `MessageThreadTarget`, `CalendarEventTarget`,
  `AgentChatThreadTarget` and from their connections), and a **plain** relation keeps the scalar
  sibling and no aggregate family (`countEmptyCompanyId` absent on both sides).
- Consequence for the 77 `dto-field-extra` rows: on this build `aggregateCompare` reports
  `aggregateExtrasOnPort` and `fieldExtrasOnPort` empty for all 30 types, with 50 reference-side
  aggregate names still absent on the port — every one of them `…TargetProbe`, i.e. the fixture
  `probe` object already counted under `dataDerived` — and 60 reference-only object/connection
  field names, the same 50 plus the 10 `targetProbe`/`targetProbeId` pairs of the five types whose
  fixture workspace holds a `probe` target. Controls are unmoved: `PersonConnection` 84 fields / 75
  aggregates on both sides, `PersonGroupByConnection` 85/85, `CompanyConnection` 78/78,
  `CompanyGroupByConnection` 79/79, `OpportunityConnection` 75/75, `MessageThreadTargetConnection`
  78/78, `CalendarEventTargetConnection` 78/78.
- No resolution code changed with the head suppression, and the record reads were re-captured on
  this build with the same document set (`tools/capture-core-fk-scalar.py --side both --aggregates`,
  port `:3100`): all 10 entries of the artifact's `rowCompare` are `identicalAfterIdStripping: true`,
  the port declares 73 of the 78 sibling cases (the 5 absent are `…targetProbeId`), the reference
  declares 78 of 78.
- Head queries still fail on both sides but with different wording, an equality the field-set
  comparison cannot see. Measured on this build with
  `query { noteTargets { edges { node { id target } } } }`: the port answers HTTP 200
  `Unknown relation "target"` (`crates/server/src/query/runner/mod.rs:173`, `extensions.code =
  BAD_USER_INPUT`, `subCode = UNKNOWN_RELATION`) and the reference answers HTTP 200
  `Column "target" does not exist on "noteTarget"` (`BAD_USER_INPUT`, no `subCode`). Neither side
  rejects the selection at validation, so hiding the head from the declared surface does not turn
  it into `Cannot query field` on either plane — the reference raises its error from the ORM layer
  while still not publishing the field in `__type`.
- Pins added for the rule: `the_relation_classifier_splits_heads_from_children_and_plain_relations`
  (`schema.rs:2858`, fixture `morph_target_fixture_schema` at `:2767`),
  `the_morph_head_stays_out_of_the_core_sdl_declarations` (`schema.rs:2925`) and
  `introspection_hides_the_morph_head_from_objects_and_connection_aggregates`
  (`graphql.rs:6646`, fixture `morph_head_schema` at `:6549`).
- Cross-reference for the same cluster from the metadata-row side: `UI_PARITY.md:7486`-region
  ("77 rows are a port over-declaration — real work") records the read-only SQL over the fixture
  workspace showing the `target` row carrying `relationTargetObjectMetadataId = NULL` while
  `targetCompany`/`targetPerson`/`targetProbe` carry concrete ids, that upstream builds those child
  rows in `build-system-relation-flat-field-metadatas-for-object.util.ts:80`, and that
  `isSystemSideEffect` is true on all four rows so it is not the hiding flag. Its open task at
  `UI_PARITY.md:7536` asks for the reference error wording on a `target` selection
  (`Column "target" does not exist on "noteTarget"`, `code: BAD_USER_INPUT`, HTTP 200), which the
  port still does not produce, and asks that the `target` rows in
  `crates/server/src/metadata/definitions.rs` stay — this checkpoint removes neither.
- Duplicate work, for whoever integrates: the same 77 rows were implemented independently by a
  parallel session on the local branch `feature/morph-publication` (off `0afd99f7`, never merged)
  with the head test spelled as `MorphRelation` with `relation_target_object_metadata_id: None`
  rather than through `table_shape.rs:77`. Same distinction, two code paths — only one of the two
  should reach `main`.
- Re-measured with the differ on the merged tip (`parity/backend/corefk-recheck.sh`, this build
  served on `:3100` with `NUDGE_FRONTEND_DIST` pointing at `crates/front-app/dist`):
  `rows=237 apiDivergences=163 dataDerived=74`, collapsed into 82 groups, in
  `parity/backend/api-surface-diff-2026-12-03.json`. `dto-field-extra` contributes no row at all
  now (it was 77), and the remaining `core/dto dto-field-missing` count is 60, all `probe`-fixture.
  Coverage reads `/metadata` 477/477 operations, 569/569 arguments, 3777/3777 DTO fields, 356/356
  DTO types, and core `/graphql` 520/534 operations, 1262/1262 arguments, 14779/14949 DTO fields
  (98.9%), 520/520 types; the error battery has 6 differing cases.
- Open rows from this checkpoint:
  - `{Type}OrderByWithGroupByAggregateInput` diverges in both directions. The port puts the
    morph-child aggregate family in that input (15 names per morph-target type; measured
    `NoteTargetOrderByWithGroupByAggregateInput` port 62 / reference 57,
    `MessageThreadTarget…` and `CalendarEventTarget…` port 76 / reference 69) while the reference
    puts the relation dimension pairs there instead, for morph and plain relations alike
    (`Person…` port 82 / reference 84, missing `company`/`companyId`; `Company…` port 76 / 78,
    missing `accountOwner`/`accountOwnerId`; `Opportunity…` port 73 / 79, missing
    `owner`/`ownerId`, `pointOfContact`/`pointOfContactId`, `company`/`companyId`). Sites:
    `schema.rs:406`, `crates/server/src/query/entry/graphql.rs:4872`.
  - The head still contributes its join-column name to the filter and order-by inputs, which the
    classifier does not cover: `NoteTargetFilterInput` carries a port-only `targetId`
    (`schema.rs:658`, inside `group_by_filter_input_fields` at `:636`) and
    `NoteTargetOrderByInput` likewise (`schema.rs:719`, inside `order_by_input_fields` at `:705`);
    measured reference-side, both inputs have the `<child>Id` names and no `targetId`
    (`NoteTargetFilterInput` port 20 / reference 21, `NoteTargetOrderByInput` port 17 / 18, the
    reference's surplus being the fixture `targetProbe`/`targetProbeId`). No code in `crates/`
    supplies a `targetId` filter today — the name only appears in the two negative assertions
    `schema.rs:2951` and `query/repository/table_shape.rs:594` — and the differ does not descend
    into input types, so this cluster is invisible to its rows.
  - `{Type}GroupByInput` differs only by fixture names: reference-only `targetProbe` on
    `NoteTargetGroupByInput` (port 8 / reference 9).
  - Field order, the `ID!` provenance, the uncaptured reference-side populated values and the
    multi-root rejection carry over unchanged from the 2026-12-02 checkpoint above.
  - Instrument attribution for the other movements in the same re-measure: the 109
    `metadata/*/op-placement` rows and the metadata argument families go to zero because
    `feature/meta-op-kind` and `feature/meta-args` merged into `main` between the two runs, and the
    `rest` leg moved with them (`route-missing` 56 → 81, `route-extra` 41 → 38) on a build whose
    only rest-relevant change is `main`'s segment-position pairing of `{param}` against `:param`
    (`a848146a`) — this instance does serve `NUDGE_FRONTEND_DIST`, so the shell-config caveat in
    `UI_PARITY.md`'s open-rows table (`crates/server/src/routes/mod.rs:24`, 81 + 38 rows) is the
    remaining question on that leg, not this checkpoint's files.

### REST route superset (2026-12-02, live re-probe)

The api-surface ledger reported 43 `route-extra` rows on surface `rest`. Re-derived from the
router source and the upstream controller tree, the real numbers are: the branch base registered
**49 `/auth/*` routes** (`rust/tools/port-route-surface.py`, which reads multi-line `.route(`
calls the differ's line-based regex misses) and the 2.61.0 reference serves **18 `/auth/*` routes
in total**, all of them SSO redirects — Twenty's auth contract is GraphQL on `/metadata`
(`engine/core-modules/auth/auth.resolver.ts`), not REST, so every other `/auth` route is a port
invention. Verdict on the 43 rows: **14 are not routes at all**, **3 are removed** on this branch,
**9 are exact parity** with an upstream controller, **37 are port-only and retained** because the
caller cannot be moved yet, **0 callers migrated**. Full per-route record:
`rust/parity/backend/rest-routes-2026-12-02.json`.

- Instrument corrections, all three of which changed the reading rather than the coverage:
  - `rust/tools/api-surface-diff.py:1810` collects port registrations with a single-line
    `.route("` regex, so 10 of the 49 `/auth` routes were never compared and the superset was
    under-counted. `rust/tools/port-route-surface.py` replaces it with a `re.S` pattern and
    reports 49 on the base / 46 on this branch.
  - `rust/tools/api-surface-diff.py:1776-1779` probes the reference with **GET only** and treats
    any non-404 as served. `crates/server/src/routes/mod.rs:55-84` answers an extension-less GET
    with the SPA shell, so these 14 flagged paths look port-served but register nothing:
    `/app/billing/charge`, `/apps/connections/get`, `/apps/connections/list`,
    `/cloudflare/custom-hostname-webhooks`, `/emailing/unsubscribe/all`,
    `/emailing/unsubscribe/preferences`, `/webhooks/google/calendar`, `/webhooks/google/messaging`,
    `/webhooks/messaging/resend`, `/webhooks/messaging/ses/inbound`,
    `/webhooks/messaging/ses/outbound`, `/webhooks/microsoft/calendar`,
    `/webhooks/microsoft/messaging`, `/webhooks/stripe`. Each is a **POST-only upstream
    controller the port does not implement**, so the same defect moves them from `route-extra` to
    `rest-route-missing`, where the ledger recorded 1 row.
  - `rust/tools/reference-rest-surface.py` (added on this branch) resolves a bare
    `@Controller(ApiPath.X)` argument and `{param}`/`:param` spellings, which is why the parsed
    reference surface goes 69 → 98 routes and why `/auth/oidc/*` and `/auth/saml/*` are now seen
    as parity instead of port-only extras.
- Reference probing stayed GET/HEAD only; no `twenty_ref` row was written. The reference token was
  re-minted with `rust/tools/mint-reference-token.py` and never printed.
- Removed (zero callers in `rust/crates`, `rust/tools`, `rust/parity`; route, handler and the
  helpers only they used went with them):
  - `POST /auth/otp/recovery/revoke` (base `crates/server/src/auth/two_factor.rs:1958`) — handler
    `recovery_revoke` plus `revoke_recovery_code_for_target`.
  - `GET /auth/otp/recovery/status` (base `crates/server/src/auth/two_factor.rs:1959`) — handler
    `recovery_status_route`, the `recovery_status` service function and the now-orphaned
    `RecoveryStatusQuery` DTO.
  - `POST /auth/verify-email/workspace-agnostic-token` (base
    `crates/server/src/auth/account_tokens.rs:60`) — handler `verify_email_workspace_agnostic_token`
    and the unused `jwt_service::TokenType` import. `AppTokenRow.value` stays in the struct under
    `#[allow(dead_code)]` because
    `invitation_json_exposes_the_upstream_fields_without_the_token_value` asserts that field is
    never serialized; no test assertion was weakened or removed for a route this lane deleted.
- The whole port has three product-side REST auth callers, all in
  `crates/front-app/src/auth.rs`: `:357` `/auth/check-user`, `:369` `/auth/sign-up`,
  `:397` `/auth/email-password-reset-link`. Every other hit is the measurement harness
  (`rust/tools/*.py`, `rust/tools/parity/e2e-battery.mjs`, `rust/parity/e2e-capture/*.mjs`), which
  drives these routes as its auth legs.
- Retained, with the operation the reference actually uses, the port's own status for that
  operation, and how many instrument sites still call the REST route:

| REST route (port) | reference operation | reference site | port status | port site | instrument callers |
| --- | --- | --- | --- | --- | --- |
| `POST /auth/token` | `renewToken` | `auth.resolver.ts:1138` | stub | `metadata/api/service.rs:11070` | 31 |
| `POST /auth/workspace` | none (2.61.0 creates the workspace inside `signUp`) | — | — | — | 39 |
| `POST /auth/login-token` | `getLoginTokenFromCredentials` | `auth.resolver.ts:248` | implemented | `metadata/api/handlers.rs:1392` | 28 |
| `POST /auth/tokens` | `getAuthTokensFromLoginToken` | `auth.resolver.ts:857` | implemented | `metadata/api/handlers.rs:1388` | 22 |
| `GET /auth/me` | `currentUser` | `user.resolver.ts:149` | implemented | `metadata/api/handlers.rs:249` | 21 |
| `POST /auth/sign-up` | `signUp` | `auth.resolver.ts:547` | stub | `metadata/api/service.rs:11250` | 21 |
| `POST /auth/workspace-invitations` | `sendInvitations` | `workspace-invitation.resolver.ts:146` | stub | `metadata/api/service.rs:11200` | 14 |
| `POST /auth/impersonate` | `impersonate` | `impersonation.resolver.ts:58` | stub | `metadata/api/service.rs:10985` | 12 |
| `GET /auth/roles` | none for this payload (the port reads `core.role` id/label; `getRoles` returns the metadata role shape) | `role.resolver.ts:101` | — | — | 9 |
| `POST /auth/verify-email` | `verifyEmailAndGetLoginToken` | `auth.resolver.ts:333` | stub | `metadata/api/service.rs:11580` | 6 |
| `POST /auth/stop-impersonation` | `stopImpersonation` | `impersonation.resolver.ts:94` | stub | `metadata/api/service.rs:11295` | 6 |
| `POST /auth/otp/recovery/tokens` | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | `auth.resolver.ts:491` | stub | `metadata/api/service.rs:10960` | 5 |
| `POST /auth/otp/tokens` | `getAuthTokensFromOTP` | `auth.resolver.ts:444` | stub | `metadata/api/service.rs:10950` | 5 |
| `POST /auth/email-password-reset-link` | `emailPasswordResetLink` | `auth.resolver.ts:1246` | stub | `metadata/api/service.rs:10880` | 6 |
| `POST /auth/api-keys` | `createApiKey` | `api-key.resolver.ts:77` | stub | `metadata/api/service.rs:10590` | 7 |
| `POST /auth/api-keys/token` | `generateApiKeyToken` | `auth.resolver.ts:1203` | stub | `metadata/api/service.rs:10915` | 5 |
| `POST /auth/update-password-via-reset-token` | `updatePasswordViaResetToken` | `auth.resolver.ts:1275` | stub | `metadata/api/service.rs:11480` | 5 |
| `POST /auth/validate-password-reset-token` | `validatePasswordResetToken` | `auth.resolver.ts:1291` | stub | `metadata/api/service.rs:10440` | 5 |
| `GET /auth/otp/backup-codes/status` | `twoFactorAuthenticationBackupCodeStatus` | `two-factor-authentication.resolver.ts:313` | stub | `metadata/api/service.rs:10405` | 4 |
| `POST /auth/otp/provision` | `initiateOTPProvisioning` | `two-factor-authentication.resolver.ts:110` | stub | `metadata/api/service.rs:10995` | 5 |
| `POST /auth/check-user` | `checkUserExists` | `auth.resolver.ts:205` | implemented, shape differs | `metadata/api/handlers.rs:1391` | 5 |
| `POST /auth/impersonation/tokens` | `getAuthTokensFromLoginToken` | `auth.resolver.ts:857` | implemented | `metadata/api/handlers.rs:1388` | 4 |
| `POST /auth/sso/exchange-token` | `getAuthTokensFromSSOExchangeToken` | `auth.resolver.ts:925` | stub | `metadata/api/service.rs:10955` | 4 |
| `POST /auth/otp/verify` | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | `two-factor-authentication.resolver.ts:282` | stub | `metadata/api/service.rs:11595` | 3 |
| `POST /auth/api-keys/revoke` | `revokeApiKey` | `api-key.resolver.ts:122` | stub | `metadata/api/service.rs:11130` | 2 |
| `POST /auth/sign-out` | `signOut` | `auth.resolver.ts:1158` | stub | `metadata/api/service.rs:11245` | 3 |
| `POST /auth/otp/backup-codes` | `generateTwoFactorAuthenticationBackupCodes` | `two-factor-authentication.resolver.ts:327` | stub | `metadata/api/service.rs:10935` | 2 |
| `POST /auth/otp/method/delete` | `deleteTwoFactorAuthenticationMethod` | `two-factor-authentication.resolver.ts:234` | stub | `metadata/api/service.rs:10825` | 2 |
| `POST /auth/otp/provision-user` | `initiateOTPProvisioningForAuthenticatedUser` | `two-factor-authentication.resolver.ts:199` | stub | `metadata/api/service.rs:11000` | 2 |
| `POST /auth/otp/recovery/generate` | `generateTwoFactorAuthenticationRecoveryCode` | `two-factor-authentication.resolver.ts:379` | stub | `metadata/api/service.rs:10940` | 2 |
| `POST /auth/resend-email-verification-token` | `resendEmailVerificationToken` | `email-verification.resolver.ts:33` | stub | `metadata/api/service.rs:11085` | 3 |
| `POST /auth/workspace/activate` | `activateWorkspace` | `workspace.resolver.ts:159` | stub | `metadata/api/service.rs:10460` | 3 |
| `POST /auth/workspace-from-invite-hash` | `findWorkspaceFromInviteHash` | `auth.resolver.ts:237` | stub | `metadata/api/service.rs:10165` | 3 |
| `POST /auth/workspace-invitations/accept` | `signUpInWorkspace` | `auth.resolver.ts:612` | stub | `metadata/api/service.rs:11260` | 7 |
| `POST /auth/workspace-invitations/delete` | `deleteWorkspaceInvitation` | `workspace-invitation.resolver.ts:82` | stub | `metadata/api/service.rs:10850` | 3 |
| `POST /auth/workspace-invitations/resend` | `resendWorkspaceInvitation` | `workspace-invitation.resolver.ts:94` | stub | `metadata/api/service.rs:11090` | 2 |
| `POST /auth/workspace-invite-hash-valid` | `checkWorkspaceInviteHashIsValid` | `auth.resolver.ts:227` | stub | `metadata/api/service.rs:10030` | 3 |

  `stub` means the port declares the root in `metadata/api/service.rs` `STUB_ROOTS` and answers a
  fabricated value, so pointing a caller at it turns a working REST flow into a fake one. Every
  stub row therefore has the same open task first: implement the `/metadata` operation for real,
  then move the callers and delete the route. Rows marked `implemented` need no server work, only
  the caller move.
- Open tasks this lane can not close inside its file ownership:
  1. `POST /auth/check-user` → `checkUserExists` is the one product caller that is otherwise
     ready. Measured on the port (`:3000`): REST answers `200 {"exists": false}` for
     `"not-an-email"` and for `""`, while `POST /metadata` answers
     `BAD_USER_INPUT`/`subCode INVALID_INPUT` "Email is not a valid email address" and
     `BAD_USER_INPUT` "email is required" for the same inputs. 2.61.0's `EmailAndCaptchaInput`
     carries `@IsString()`/`@IsNotEmpty()` only and `auth.service.ts:522` resolves the answer with a
     repository lookup, so a malformed address yields `exists: false` rather than an error. The
     reference was not POSTed (read-only rule), so that side is source evidence, not a capture.
     Owner: the metadata lane, in `crates/server/src/metadata/api/handlers.rs` `check_user_exists`
     (:1707) — normalise first and return the false shape instead of mapping the error; after that
     `crates/front-app/src/auth.rs:357` moves to the `Endpoint::Metadata` document it already uses
     for `signIn` (`:405-455`) and the route goes.
  2. `GET /auth/me`, `POST /auth/login-token`, `POST /auth/tokens`,
     `POST /auth/impersonation/tokens`: the GraphQL operations are implemented, so the remaining
     work is the harness. 21/28/22/4 sites across `rust/tools/auth-e2e.sh`,
     `rust/tools/*.py` and `rust/tools/parity/e2e-battery.mjs` post these routes to establish a
     session, and the REST bodies are flat where the GraphQL bodies nest under `data`, so the move
     is a harness rewrite best done in one pass by whoever owns the e2e legs — not mid-batch.
  3. `POST /auth/workspace` and `GET /auth/roles` have no 2.61.0 counterpart at all. `/auth/workspace`
     creates a workspace row for an already-authenticated creator
     (`crates/server/src/auth/workspace_lifecycle.rs:915`), which upstream only ever does inside
     `signUp`; `/auth/roles` returns `{id,label}` from `core.role`
     (`crates/server/src/auth/routes.rs:192`, `crates/server/src/auth/api_keys.rs:300`) for the
     api-key role picker, while upstream's `getRoles` returns the metadata role shape. Both need a
     decision (port the upstream flow, or accept a documented superset) before the routes can go.
- Reference `/auth/*` routes the port does **not** serve (measured gaps, outside the flagged
  superset): `/auth/apps/authorize`, `/auth/apps/callback`, `/auth/apps/client-metadata.json`,
  `/auth/apps/custom/callback`, `/auth/google-apis`, `/auth/google-apis/get-access-token`,
  `/auth/microsoft-apis`, `/auth/microsoft-apis/get-access-token`,
  `/auth/oauth-propagator/callback` — the application-connection and token-fetch legs.
- Reproduce: `python3 rust/tools/port-route-surface.py /tmp/port-routes.json`,
  `python3 rust/tools/reference-rest-surface.py`, then
  `python3 rust/tools/build-rest-route-artifact.py` (it reads
  `parity/backend/api-surface-diff-2026-12-02.json` for the flagged rows and writes the artifact).
  Note `:3000` still runs the pre-batch binary, so the route table has to be re-measured after the
  batch build.
### Measured checkpoints (2026-12-02 evening, /metadata operation-kind gate, 2026-12-03 fold)

- `rust/tools/api-surface-diff.py` re-ran against the branch build served on 127.0.0.1:3012
  (`nudge_ui_parity`, workspace `225e7928-607e-438c-b6c2-950a7b675206`): totals line
  `rows=310 apiDivergences=236 dataDerived=74 gaps=0`, artifacts
  `parity/backend/api-surface-diff-2026-12-03-opkind.json` and the `UI_PARITY.md` generated ledger.
  `op-placement` holds 0 rows, `metadata/Subscription` `op-missing` holds 0 rows, and the port
  accepts 477/477 declared roots. Against the 393-row run below the fall comes from the merged
  `feature/meta-args` argument contract: metadata arguments 515/569 → 569/569 (100.0%) and the error
  battery from 8 differing cases to 4. `rest` is 44 rows (43 extra, 1 missing) once the probed
  instance carries `NUDGE_FRONTEND_DIST`, `core` is unchanged at 225 DTO / 20 error / 20 operation rows.
- First attempt at this number measured the wrong binary: `opkind-recheck.sh` started on 3010, which
  the `feature/meta-args` instance already held, the branch build died on `binding 0.0.0.0:3010:
  Address already in use`, the readiness probe passed because the foreign instance answered, and the
  differ reported `op-placement 133` against a build without the gate. Both scripts now require the
  port to be silent before starting and the recheck confirms its own process is alive
  (`parity/backend/opkind-recheck.sh`, `parity/backend/opkind-port-capture.sh`).
- Coverage from the same run: metadata plane 477/477 operations (100.0%), 569/569 arguments (100.0%),
  DTO fields 3777/3777 and types 356/356 (100.0%); core plane unchanged at 520/534 operations,
  1262/1262 arguments, 13903/14949 DTO fields, 520/520 types.
- The 2026-12-02 run, kept because it is the one that closed the 65 rows:
  `rust/tools/api-surface-diff.py` re-ran against the branch build served on 127.0.0.1:3010
  (`nudge_ui_parity`, workspace `225e7928-607e-438c-b6c2-950a7b675206`): totals line
  `rows=393 apiDivergences=319 dataDerived=74 gaps=0`, 114 groups, artifacts
  `parity/backend/api-surface-diff-2026-12-02-opkind.json` and `-opkind-ledger.md`. Against the
  461-row run above the movement is: 65 `op-placement` rows → 0 (40 `metadata/Mutation`, 23
  `metadata/Query`, 2 `metadata/Subscription`) and the 3 `metadata/Subscription` `op-missing` rows
  → 0. No other class moved: `rest` is still 44 rows (43 extra, 1 missing), `core` still 225 DTO /
  20 error / 20 operation rows, the error battery still answers 8 of 40 cases differently.
- Coverage from that 2026-12-02 run: metadata plane 477/477 operations (100.0%, was 472/477), 515/569
  arguments (90.5%, was 506/560), DTO fields 3777/3777 and types 356/356 (100.0%); core plane
  unchanged at 520/534 operations, 1262/1262 arguments, 13903/14949 DTO fields, 520/520 types.
- The reference contract, captured read-only into
  `parity/backend/metadata-operation-kind-2026-12-02.json` (15 probes with the request text and the
  verbatim response, plus the introspected kind table): HTTP 200, one error
  `Cannot query field "<name>" on type "<Query|Mutation|Subscription>".`,
  `extensions.code = GRAPHQL_VALIDATION_FAILED`, error keys in the order `message`, `locations`,
  `extensions`, `locations[0]` on the root field offset, and no `userFriendlyMessage`/`subCode`.
  The reference declares 477 root names — Query 163, Mutation 309, Subscription 5 — and
  `namesDeclaredUnderSeveralKinds` is empty, so root → kind is a function, not a preference.
- The placement error is the only error the reference reports when the same document is also wrong
  another way: with an unknown argument, a missing required argument, or an unknown sub-field next to
  the misplaced root it still answers one error, the placement one (probes
  `misplaced-root-plus-unknown-argument`, `-missing-required-argument`,
  `-unknown-field-in-selection`). That is why the gate sits before `selection::validate`
  (`crates/server/src/metadata/api.rs:240` and `:248`).
- The classification is registry data rather than a verb heuristic:
  `crates/server/src/metadata/api/operation_kind.rs:3` holds `ROOT_KINDS` (133 port-implemented
  roots — 48 Query, 80 Mutation, 5 Subscription) and the generated `service::STUB_ROOTS`
  (`crates/server/src/metadata/api/service.rs:9878`) supplies the rest, 477 names in total;
  `root_kind` and `serves_root` are `operation_kind.rs:157` and `:169`. The names a verb guess gets
  wrong are in the table on purpose: `validationRules` Query vs `createValidationRule` Mutation,
  `getViewField` Query vs `deleteViewField` Mutation, `checkUserExists` Query, `trackAnalytics`
  Mutation, `exportRecords` Subscription.
- The five `Subscription` roots are carried by `ROOT_KINDS` itself, not only by the generated stubs
  (`operation_kind.rs:142` `SUBSCRIPTION_ROOTS`), because the stub table declares them under Query;
  `every_metadata_root_resolves_to_exactly_one_operation_kind` (`operation_kind.rs:179`) allows the
  two tables to overlap on exactly those five names and requires the kinds to agree, and
  `the_subscription_roots_answer_no_other_operation_kind` (`operation_kind.rs:220`) rejects each of
  them under Query and under Mutation. Live reference order and signatures, from
  `parity/backend/metadata-operation-kind-2026-12-02.json` (`referenceRootKinds.Subscription`,
  `referenceSubscriptionRootArgs`, captured by `parity/backend/metadata-operation-kind-probe.py`
  with an access token — the reference refuses `/metadata` introspection only for a credential-less
  request, so the table is read from the reference and not from the port's registries):
  `onEventSubscription(eventStreamId: String!): EventSubscription`,
  `logicFunctionLogs(input: LogicFunctionLogsInput!): LogicFunctionLogs!`,
  `onAgentChatEvent(threadId: UUID, agentUniversalIdentifier: UUID, threadKey: String, runId: UUID): AgentChatEvent!`,
  `eventLogsLive(table: EventLogTable!, fieldFilters: [EventLogFieldFilterInput!]): [EventLogRecord!]`,
  `exportRecords(input: CreateRecordExportInput!): RecordExport!`. Same file, same request shape, on
  the branch build: `parity/backend/metadata-operation-kind-port-2026-12-03.json`
  (`parity/backend/opkind-port-capture.sh`).
- Core plane: a `subscription` operation over `/graphql` refuses before any classification —
  `crates/server/src/query/entry/graphql.rs:271` returns
  `subscription_not_configured_response` (`:410`), whose body is
  `Schema is not configured to execute subscription operation.` with `locations [{line: 1, column: 1}]`,
  no `extensions` and no `data`; pinned by `core_subscription_answers_bare_not_configured_error_without_data`
  (`graphql.rs:5278`). The reference answers the same for an authenticated caller
  (`parity/backend/subscription-refusal-reference-2026-12-02.json`, `coreGraphqlSubscriptionType: null`).
  The metadata plane is the opposite: `__schema.subscriptionType` there is `Subscription` with those
  five fields, which is why the port's refusal is per plane.
- Two-sided wording check: `parity/backend/metadata-operation-kind-port-2026-12-02.json` is the same
  probe set run against the branch build (`parity/backend/opkind-port-capture.sh`). 11 of 18 probes
  agree byte-for-byte, and every misplacement and baseline case is among them; the 7 that differ are
  listed below and are not placement rows. Re-run on the merged build
  (`parity/backend/metadata-operation-kind-port-2026-12-03.json`, 28 probes) 20 of 28 agree: every
  misplaced-root case matches except `event-logs-live-inside-query`, and the other 7 differences are
  the six right-kind controls (the port serves the root where the reference answers its own argument
  or authorization error) and the request-body row.
- Open rows from this measurement:
  - `onAgentChatEvent` answers `Cannot subscribe to field "onAgentChatEvent".` on the port
    (`crates/server/src/metadata/api.rs:302`) where the reference answers
    `Entity performing the request does not have permission` with
    `extensions {code: FORBIDDEN, subCode: PERMISSION_DENIED, userFriendlyMessage: {id: Sl1ElS}}`
    and a `path` member.
  - Required-argument rejections carry no `locations` on the port (`keys=["extensions","message"]`
    vs the reference's `["extensions","locations","message"]`) while the message is byte-identical —
    6 probes in the port artifact, produced by `metadata/api/graphql.rs:134` together with the
    argument checks in `metadata/api/selection.rs` (the feature/meta-args lane owns that file).
  - An unexpected parameter in the request body: the reference answers HTTP 400
    `Unexpected parameter "note" in the request body.` with `extensions.code = BAD_REQUEST`; the port
    ignores unknown body keys and executes (`crates/server/src/metadata/api.rs:133`,
    `metadata/api/graphql.rs:109`).
  - `ROOT_KINDS` is generated from the capture by `parity/backend/gen-root-kinds.py` and pinned by
    `metadata/api.rs:1018` and `metadata/api/operation_kind.rs:166`, `:199`. A root registered
    without a kind entry serves under no operation; the 477-name/disjointness pin is what surfaces it
    at test time, so the table has to be regenerated whenever a root is added or a stub kind moves.
  - The reference appends a did-you-mean clause to some misplaced-root rejections:
    `query { eventLogsLive { __typename } }` answers
    `Cannot query field "eventLogsLive" on type "Query". Did you mean "eventLogs"?`. The port answers
    the plain sentence (`crates/server/src/metadata/api.rs:588`), pinned by
    `event_logs_live_under_query_is_rejected_before_the_measured_suggestion_clause`
    (`metadata/api.rs:1297`). Simulating graphql-js `suggestionList` over the reference's own 477
    names gives 214 misplaced-root rejections that carry a clause and 54 where two candidates tie, so
    reproducing the wording needs the per-kind candidate list kept in the reference's SDL order
    (which `metadata-operation-kind-probe.py` now captures) plus the `floor(len * 0.4) + 1` threshold,
    the 5-candidate cap and the `orList` comma form.
  - Argument and enum ORDER on the subscription roots: the port's `ARG_SPECS` list
    `eventLogsLive` as `fieldFilters, table` (`crates/server/src/metadata/api/selection.rs:7389`) and
    `onAgentChatEvent` as `agentUniversalIdentifier, runId, threadId, threadKey` (`:7419`), where the
    live introspection order is `table, fieldFilters` and
    `threadId, agentUniversalIdentifier, threadKey, runId`; `ENUM_VALUES` lists `EventLogTable`
    alphabetically (`:8291`) where the reference order is `WORKSPACE_EVENT, PAGEVIEW, OBJECT_EVENT,
    USAGE_EVENT, APPLICATION_LOG`. Names, shapes and required flags match; the order came from the
    alphabetized SDK `.graphql` file rather than the live schema, and a client that renders
    `__Type.fields.args` or `enumValues` in schema order sees a different list. The differ compares
    arguments as a set, so no row counts this today.
  - Instrument notes: the `/metadata` legs now probe three operation kinds
    (`rust/tools/api-surface-diff.py:1478`, `:1021`), which is what makes the 5 reference Subscription
    roots visible and moved 9 arguments into the argument denominator (506/560 → 515/569); the REST
    leg depends on the probed instance serving `NUDGE_FRONTEND_DIST` — the same build measured
    `rest=58` (29 `route-missing`) with no dist and `rest=44` with it, so
    `parity/backend/opkind-recheck.sh` carries the dist; and the ledger's group examples rotate
    between runs (unordered set accumulation at `rust/tools/api-surface-diff.py:730`), which churns
    `UI_PARITY.md` rows unrelated to any change.

### Measured checkpoints (2026-12-03, batch B: four lane merges and their conflict decisions)

- Merged into main: `feature/error-contract` (caa7b1ac, metadata-absent selection names project as
  null), `feature/event-outbox` (002b8241, create-path / metadata-migration / workspace-migration
  event rows written atomically to the outbox), `feature/meta-args` (as merge `0030dd66`, three root
  argument declarations aligned with the reference declaration order plus the
  `rust/tools/measure-metadata-arg-order.py` instrument), `feature/auth-error` (as merge `854d3fb`).
- `metadata/api/selection.rs` conflicted in 11 hunks against the just-merged argument work. Every
  disputed registry key already exists on main — `git show main:rust/crates/server/src/metadata/api/selection.rs`
  counts 1 occurrence each of `createViewFieldGroup`, `createViewFilterGroup`, `createViewGroup`,
  `updateViewFieldGroup`, `updateViewFilterGroup`, `updateViewGroup`, `updateNavigationMenuItem`,
  `validationRulesReadingField`, `destroyViewFilterGroup`, `deleteOneRole`, and 2 each of
  `navigationMenuItem`, `webhook` — so the conflict was formatting (multi-line vs single-line table
  entries) and main's `ARG_SPECS`/`ARG_DEFAULTS` table was kept.
  - OPEN: the branch's `validate_arguments` default-handling hunks (its side of
    `metadata/api/selection.rs:12743` and `:12768`, which read `default.is_none()` and
    `position_compatible(&declared, type_ref, default…)` were not taken; main keeps
    `arg_default_text()` (`metadata/api/selection.rs:11565`, landed in d5eca20d). The argument
    register/validation legs therefore have to be re-measured on the merged build before any
    argument row is read from this batch; the branch's own legs were measured against an instance
    built from `feature/auth-error` (`RUN_DATE=2026-12-03`, `2026-12-03-after-mine`, commands in the
    `## Argument surface + error contract` section of `rust/UI_PARITY.md`).
  - OPEN: `rust/UI_PARITY.md`'s generated api-surface table stayed at the `2026-12-03-opkind` stamp
    (the branch's `2026-12-03-final` run predates the operation-kind gate), so the table does not yet
    carry this batch.
- `auth/routes.rs` came from the branch: it registers `GET /auth/apps/client-metadata.json`
  (`rust/crates/server/src/auth/routes.rs:32`) with `client_metadata_document()` and two contract
  tests, which closes one of the ten "no port route at all" rows in
  `rust/tools/rest-route-census.py`. Nine remain (`/client-config`, `/open-api/core`,
  `/open-api/metadata`, the five `/.well-known/*` documents, `GET /mcp`, `/app/billing/credits`).
- `feature/discovery-routes` was found fully merged at `77bdfcb4` with a clean worktree; the worktree
  and branch were removed. `feature/morph-publication` is also merged at its tip but its worktree
  holds uncommitted `query/entry/graphql.rs`, `query/entry/schema.rs` and four
  `rust/parity/backend/morph-publication-*` artifacts, so it was left in place.
- `feature/workflow-actions` still holds uncommitted step-executor work in
  `.worktrees/workflow-actions` (`workflow/executor.rs`, `workflow/actions/exec.rs`,
  `workflow/actions/live.rs`, 2,077 lines, plus 52 lines of wiring in `queue.rs`, `dispatcher.rs`,
  `runner/machine.rs`), with a live writer against a tip that has not moved since `d1667e92`. The
  block is left to that writer; a duplicate lane was stopped rather than have two implementations of
  the same 23 factory cases.

### Measured checkpoints (2026-12-03, batch C: three merges, the merged projection composition, and the clippy inventory that blocks the push)

- Merged into main this batch: `7ce87dc8` (`feature/core-fk-scalar` — morph head reads answer
  Column-does-not-exist, the join column re-keys at the record, the core DTO gates the polymorphic
  head), `827fa9b9` (`feature/gate-leg-e` — findOne keeps the requested relation field name, harness
  server gets its own redis database index), `304acf66` (`feature/discovery-routes` captures).
  Main sits at `304acf66` with 73 commits over `origin/main`, **unpushed** — the gate is red on
  clippy, see below.
- Conflict decision, `rust/UI_PARITY.md`: the four conflicted hunks sit entirely inside the
  tool-generated `<!-- BEGIN GENERATED api-surface-diff -->` region, which
  `rust/tools/api-surface-diff.py` rewrites wholesale, so UNION is not a valid resolution there — one
  coherent snapshot had to win. The lane's block (91 lines, "measured 2026-12-03": `/metadata` 477/477
  ops · 569/569 args · 3777/3777 DTO · 356/356 types; core `/graphql` 520/534 · 1262/1262 ·
  14779/14949 · 520/520; REST leg 93 routes parsed / 52 port routes / 95 literal paths probed) was
  taken over main's 179 lines because it measures the code being merged — its core DTO count moved
  13903 → 14779, which is the 73-row group this batch closes. Prose was added after the END marker
  stating the block is **not** a measurement of the merged tree. Re-measurement stays open (#99, #104).
- Conflict decision, `rust/FEATURE-PARITY.md`: one hunk (markers had drifted to 943/1155/1219) and it
  is prose, so it was UNION-resolved: main's batch-B closing line and the lane's gate-leg-E closure
  both kept. All three marker kinds were grepped before staging; nothing was left staged.
- The semantic risk in this batch was two lanes editing the same findOne projection path in opposite
  directions: gate-leg-E makes `find_one.rs` keep the *requested relation field name*, core-fk-scalar
  adds `project_requested_join_columns` (`query/runner/base.rs:1154`), which re-keys a record value to
  the *join column name*. Read together they compose — the helper skips columns whose
  `column_name == field_name`, skips composite children, and skips names absent from the caller's
  `requested` list, after asserting `shape.relation(field).join_column_name == Some(column_name)` —
  but reading is not measuring. Measured on the merged tree, fresh seeded database, `--bins`,
  `--test-threads=1`:
  - `query::visibility::db_tests::channel_visibility_masks_database_queries_and_injects_find_one_relation_columns`
    → `test result: ok. 1 passed; 0 failed; 1723 filtered out` (`VIS_RC=0`).
  - filter `query::runner::` → `test result: ok. 133 passed; 0 failed; 1591 filtered out; 13.08s` (`RUNNER_RC=0`).
  - filter `morph` → `test result: ok. 10 passed; 0 failed; 1714 filtered out; 0.95s` (`MORPH_RC=0`).
  - filter `join_column` → `test result: ok. 12 passed; 0 failed; 1712 filtered out; 0.02s` (`JOIN_RC=0`).
  Whole log: `/tmp/merged-runner.log`. These are filtered legs, not the canonical harness run — the
  batch still owes one `bash rust/tools/test-workspace.sh` leg of its own (#98).
- Gate status that keeps the batch unpushed: `cargo clippy -j 2 --workspace --all-targets -- -D warnings`
  on main is RED with **45 errors**, all inside `crates/server/src/workflow/` (the count is clippy's own
  "due to 45 previous errors" summary line, not the number of `^error` text lines). The inventory is
  recorded in the workflow lane's `415ae181`. `.worktrees/workflow-executor` is fixing them now; its
  working tree at the time of this entry holds 16 files, 102 insertions / 320 deletions, uncommitted.
  - Reviewed its `workflow/actions/settings.rs` diff for the "never delete ported surface to silence a
    lint" rule: the 320 deletions are a parameter-object refactor, not removed validation. Every
    deleted `check_input_object(... &["objectName","objectRecord"], ...)` key list and strict/nullable
    flag survives inside `ShapeRules { strict, known }` and `ArrayBounds { min, max }` (e.g.
    `settings.rs:585` CreateRecord `strict: true, known: ["objectName","objectRecord"]`, `:593`
    UpdateRecord `strict: false, known: ["objectName","objectRecord","objectRecordId","fieldsToUpdate"]`,
    `:599` DeleteRecord), and `#![allow(dead_code)]` was added at `settings.rs:1` rather than dropping
    the unused helpers. File is 2014 lines.
  - OPEN risk on that same fix, to check before merging it: the refactor collapsed multi-line calls into
    single lines well over rustfmt's width (e.g. the `check_array_of_objects` calls carrying the
    8-key `recordFilters` list), so `cargo fmt --all --check` is expected to fail on the lane's tree
    until `rustfmt` is run — the same shape as the `29b2880a` "formatted popover.rs" step in the
    ui-behavior closure above. Measure it, do not assume the clippy fix also fixed fmt.
- Frontend surface still stubbed on main, measured by grep rather than remembered: 20 `<StubPage>`
  route mounts remain, `front-app/src/app.rs:284-293` (`/verify-email`, `/reset-password/:token`,
  `/invite/:hash`, `/workspace-activation`, `/create/profile`, `/sync/emails`, `/invite-team`,
  `/book-call`, `/plan-required`, `/authorize`) and `:302-311` (`/getting-started`, `/workflows`,
  `/workflow/:id`, `/agents`, `/agent/:id`, `/chat/*rest`, `/inbox/*rest`, `/home`, `/page/:id`,
  `/dpa`); `StubPage` is defined at `front-app/src/pages.rs:726`. This is the block handed to the next
  lane, with `app.rs` ownership declared exclusive — three earlier lanes (#121, #122, #123) produced
  zero commits and zero file changes while all of them needed the same mount table.

### Measured checkpoints (2026-12-03, batch C close: five merges, the canonical harness leg, worktree sweep)

- Merged into main this batch: `f9a6a662` (`feature/enum-rich-types` — the core DTO enum cluster and
  its one-arm root cause at `query/entry/graphql.rs:4751-4806`), `0ea4c830` (`feature/worker-split` —
  the module tree moved to `crates/server/src/lib.rs`, `main.rs` reduced to a 4-line `#[tokio::main]`,
  new `[[bin]] nudge-worker` over `src/worker.rs` + `src/consumers.rs` behind a `consume: bool` flag),
  `63864aec` (`feature/workflow-actions` — the live step runner plus the queue-backed consumer
  `workflow/executor.rs:289`), plus `ade70df7` (reference root captures moved out of `/tmp`) and the
  two doc rows below. Pushed tip is `dd57b28f`, 16 commits over `origin/main` `b8761cc9`.
- Canonical gate for the merged tree, run from main's worktree against the isolated database
  `nudge_workspace_test_34937` (retained) on `127.0.0.1:5444` with the harness's own redis:
  `bash rust/tools/test-workspace.sh` → **2528 passed / 0 failed**, 11 `test result: ok` blocks, no
  `FAILED`/`panicked`/`error[` line in `/tmp/gate-batchC.log`, exit 0. Pre-flight cheap legs on the
  same tree: `cargo fmt --all --check` = 0 and
  `cargo clippy -j 2 --workspace --all-targets -- -D warnings` = 0 (26.25 s). The two commits made
  after the harness started touch only `rust/UI_PARITY.md` and `rust/parity/events/outbox/README.md`
  (`git diff --name-only ade70df7..HEAD`), so the verdict covers every code path in the pushed tree.
- The 45 clippy errors recorded in the previous checkpoint no longer reproduce: they lived in
  `crates/server/src/workflow/` and the workflow lane's own fix rode in through `63864aec`. Clippy
  exit 0 above is the measurement.
- The `query::visibility::db_tests::channel_visibility_...` red that the event-outbox README recorded
  as a batch-carried row at `401ffddb` does not reproduce on this tree either — this run has zero
  failures. It stays a claim to reproduce before inheriting, not a known-red.
- One stale premise corrected in the same batch: the outbox relay's wiring points (`main.rs:45`
  boot, `main.rs:116` shutdown) were made dead by `0ea4c830`. Re-pointed in
  `rust/parity/events/outbox/README.md` to `consumers.rs:78-80` and `consumers.rs:89-104`, and the
  process-placement constraint measured there: `deliver` publishes into the in-process registry
  (`events/outbox.rs:589`, `:632`), `run_api` (`lib.rs:31`) only calls `consumers::register_producers`
  (`lib.rs:45`) while `run_worker` (`lib.rs:66`) calls `consumers::start` (`lib.rs:80`) — a relay in
  the worker would mark rows `DISPATCHED` and deliver to zero subscribers.
- Worktrees and branches removed the same turn, each verified `main..branch` = 0, an ancestor of
  main, and free of uncommitted source (`workflow-actions` held only an untracked `rust/crates/target/`):
  `.worktrees/worker-split` `ba855b92`, `.worktrees/enum-rich-types` `d905e24b`,
  `.worktrees/workflow-actions` `61391893`, `.worktrees/meta-args-recheck` `901ff952`.
  `.worktrees/ai-runtime` is NOT cleaned: it holds uncommitted `ai/access.rs`, `ai/credits.rs`,
  `ai/errors.rs`, `ai/mod.rs`, `ai/thread.rs` and an untracked `ai/flags.rs`.
- Held unmerged because their sessions are still writing, with the tips measured after the sweep:
  `feature/arg-order` `3cf46a3a`, `feature/discovery-residuals` `632a1a17`,
  `feature/error-contract` `4e122dc5`, `feature/obj-field-naming` `ac5bff8c` (pushed, base still
  lacks origin/main), `feature/fe-stub-pages` `ed76310a` and `feature/rest-metadata-crud` `86d2121b`
  (both local-only). `feature/rest-metadata-crud` is also the only branch conflicting on the boot
  block, so it merges after the relay decision above.

### Live lane ownership map (2026-12-03, after batch B)

Writers measured by file mtime against the repository clock; nothing here is a verdict about the work.

Closed since this map was written, worktrees and branches removed the same turn:
`.worktrees/ui-behavior` (popover rewrite merged as `0f793d6e`, after `29b2880a` formatted
`popover.rs`, `front-app/src/layout.rs` and `front-app/src/record_index.rs`, then
`cargo clippy -j 2 -p nudge-front-ui -p nudge-front-app --all-targets -- -D warnings` = 0 and
`cargo check -j 2 --target wasm32-unknown-unknown` for both crates = 0) and `.worktrees/ai-agents`
(merged plus the `registration-patch.txt` seams applied by hand: `mod ai;` at `main.rs:1` and
`"chatThread" if ctx.is_query => crate::ai::dispatch(ctx)` at `metadata/api/handlers.rs:253`).
`.worktrees/core-fk-scalar` is no longer holding uncommitted work: the idle morph-head slice was
salvage-committed there as `89bf3484` after `rustfmt` fixed three files, and that branch now carries
14 commits over main awaiting reconciliation with `feature/morph-publication` on
`query/entry/graphql.rs`.

- `.worktrees/workflow-actions` — the executor slice that was sitting uncommitted here is now
  `7d111feb` on `feature/workflow-actions` (pushed), `main` `f06c4ab4` merged into the branch as
  `c42b6fea`. Committed sizes after `cargo fmt --all`: `workflow/actions/exec.rs` 1,554 lines,
  `workflow/actions/live.rs` 646 (`impl StepActionRunner for LiveStepRunner` at `live.rs:614`),
  `workflow/executor.rs` 369 (`impl WorkflowRunWriter for ProgressWriter` at `executor.rs:107`,
  `execute_claimed_run` at `:172`, `run_workflow_job_consumer` at `:289`, `drain_workflow_run_queue`
  at `:306`), plus `queue.rs:392`/`:403` (`retry_after`, `retry_after_with_connection`), the consumer
  spawn at `dispatcher.rs:684` and `pub mod executor;` in `workflow/mod.rs`. Merge conflict was one
  hunk: `actions/email_document.rs:1` (main's line-1 `#![allow(dead_code)]` and this branch's
  `serde_json::json` import, both kept). `cargo fmt --all --check` = 0 and
  `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` = 0 after four fixes: an unused
  `NestedRelationSelection` import at `actions/live.rs:14`, the never-constructed `ActionExecution::Executed`
  seam with its `large_enum_variant` gap (`unsupported_action` now returns `&'static str` at
  `actions/exec.rs:1162`), and main's `clippy::obfuscated_if_else` at
  `routes/discovery/client_config.rs:178` (`.then(..).unwrap_or(Value::Null)` became `if .. else Value::Null`).
  Open rows here: `exec.rs`/`live.rs`/`executor.rs` contain no `#[test]`/`#[tokio::test]` of their own,
  9 of the 23 action types fall through to `LiveStepRunner`'s unsupported arm, and `repository.rs:114`
  skips every trigger type that is not `DATABASE_EVENT`, so MANUAL, CRON and WEBHOOK cannot start a run
  (`routes/provider_webhooks.rs:121` answers 404 for the webhook route). Re-running
  `rust/tools/workflow-executor-census.py` on this build is still owed.
- `feature/workflow-executor` merged into main as `6464d093` at 18:22Z: 20 files, +9,890 lines,
  purely additive (no deletions anywhere in the diff), and the six `//` hits in its added lines are
  all inside string literals (`https://example.com/...` in test fixtures), so the branch adds no
  comments. Zero conflict markers after the merge. Its tip `a005b925` is itself a merge of
  `feature/workflow-actions` at `d1667e92` (`git merge-base --is-ancestor` confirms WA sits inside
  WE), so merging WE carried the committed part of the workflow-actions lane too — nobody should
  expect a second merge of that branch to add source files until its lane commits the executor
  slice still sitting uncommitted in `.worktrees/workflow-actions`.
- Two legs ran against the merged main (`/tmp/pre-gate.log`): `cargo fmt --all --check` = 0, and
  `cargo clippy -j 2 --workspace --all-targets -- -D warnings` = 101 with **45 errors, all inside the
  newly merged `crates/server/src/workflow/`** — the branch went in without that leg. They split into
  a dead-code class (items phrased `is never used` / `is never constructed`, because no caller
  advances the steps yet: `actions/action_type.rs:157`, `actions/error.rs:3,6,15,25,58`,
  `actions/settings.rs:143`, `repository.rs:434,446,453,498,535`, `runner/execute.rs:70,277`,
  `runner/machine.rs:54,241,266,321`, `runner/state.rs:661`, `runner/status.rs:12,31,65,85`,
  `variable/path.rs:396`, `variable/template.rs:187,198`, `variable/value.rs:12,135`) and a style
  class (`too_many_arguments` at `actions/settings.rs:1047,1099`, explicit auto-deref at
  `actions/settings.rs:1586,1594`, `useless format!` at `actions/tests.rs:1620`,
  `large_enum_variant` at `runner/execute.rs:44`, three manual `iter().any`, one collapsible `if` at
  `runner/machine.rs:391`, a `needless_range_loop` at `runner/tests.rs:897`, two let-else at
  `variable/path.rs:104,147`, a `matches!` at `variable/value.rs:21`, two `type_complexity` at
  `variable/tests.rs:190,466`). The dead-code half is the crate's known state for modules ported
  ahead of their caller — `webhook/mod.rs:1` and the twelve `workspace_migrations/` files carry a
  module-level `#![allow(dead_code)]` for exactly that reason, 64 such sites exist — so the fix is
  that idiom plus honest style repairs, not a synthetic caller. Handed back to the authoring lane
  (session b5a9c3a7-a180-576e-a656-7cadba921d4e) on `feature/workflow-executor`, with
  `dispatcher.rs`/`queue.rs`/`executor.rs`/`actions/exec.rs`/`actions/live.rs` excluded because the
  workflow-actions lane holds uncommitted work there. Measured on that merged tree: the dead-code class is
  **339 sites over 13 files**, not 45 — every item is reported twice, once for the bin and once for the
  test target — and the style class is the 16 sites listed above. Resolved in `b0c506d4`, merged into
  `f06c4ab4`: the 13 files `actions/{action_type,email_document,error,settings}.rs`, `repository.rs`,
  `runner/{execute,machine,state,status}.rs`, `variable/{path,resolve,template,value}.rs` carry the
  module-level attribute (site counts 9, 37, 6, 118, 5, 20, 19, 48, 27, 18, 7, 13, 12), and the style
  sites are repaired — the eight/nine positional arguments at `actions/settings.rs:1047,1099` became
  `ShapeRules`/`ArrayBounds` parameters, with the two strict shapes moved onto `check_object_shape`
  (`actions/settings.rs:1334`, `:1591`) so the unknown-key rules still run. Items that still had no caller
  after that leg: `validate_steps_params` (`actions/settings.rs:305`) and the rest of the shape table,
  `RunMachine::new` (`runner/machine.rs:300`), `run_command`/`execute_runnable`
  (`runner/execute.rs:93`, `:279`), `WorkflowStepExecutorError` (`actions/error.rs:53`),
  `is_valid_email_document` (`actions/email_document.rs:334`), the run-row helpers (`repository.rs:455`,
  `:500`, `:537`) and the public `variable/` surface. `7d111feb` supplies production callers for the run
  seam only (`LiveStepRunner`, `ProgressWriter`); the shape table, the error type and the email-document
  validator are still unreached.
- The census re-ran on the merged build (same artifact path, rewritten): `action types 23, reference
  factory cases 23`, `trigger kinds: DATABASE_EVENT, MANUAL, CRON, WEBHOOK`, and
  `port step types with a dispatch site: 23/23` with `missing:` empty — against 2/23 before the
  merge. Both live legs of that run refused the connection (`[Errno 61]` on `/metadata` and
  `/graphql`) because nothing is listening on :3000 right now, so the served-enum side of the row is
  still unproven; the reference leg measured `WorkflowActionType: 23` and `WorkflowRunStatusEnum: 7`.
- `.worktrees/workflow-executor` — lane (session b5a9c3a7-a180-576e-a656-7cadba921d4e) that produced
  the 9,890-line settings/variable/status-machine branch, now merged; its worktree holds only a
  re-measured `rust/parity/workflow/workflow-executor-census-2026-12-02.json` as dirt, so the census
  re-run on the merged build is still open.
- `.worktrees/core-fk-scalar` — active writer (its `query/entry/graphql.rs` had been written 4
  seconds before this note; `query/runner/base.rs` and `query/runner/mod.rs` also dirty).
- `.worktrees/gate-leg-e` — lane (session 98015f36-00f5-533e-af23-8d6732fdaca4) on
  `query/visibility.rs` and `webhook/service.rs`. Its intermediate finding: the
  `webhook::service::tests::process_claimed_retries_subscription_reload_failures_only_to_the_queue_limit`
  panic at `webhook/service.rs:949` does not reproduce when that test runs alone, so the failure is
  a suite-ordering/state effect, not only the attempts-hash write.
- `.worktrees/morph-publication` — CORRECTED, worktree removed 2026-12-02. The premise that the
  polymorphic morph head is still published by main is false on the current tree, and the lane's
  `morph-publication-before-2026-12-03.json` was therefore measured against a stale `nudge-server`
  binary, not against main. Three independent reads agree: the merged ledger
  (`api-surface-diff-2026-12-03-merged.json`, 77 rows) contains no row whose case or note mentions
  `target`; `query::entry::schema::core_relation_field_kind` (schema.rs:944) classifies a head
  through `table_shape::is_morph_relation_head` (table_shape.rs:78, `morphId == universalIdentifier`)
  and the parity database satisfies that predicate for every `target` row
  (`core."fieldMetadata"` × `core."objectMetadata"`, all `EQ-UID` with
  `relationTargetObjectMetadataId = NULL`); and main already pins the behaviour on both paths —
  `the_morph_head_stays_out_of_the_core_sdl_declarations` (schema.rs:2988),
  `introspection_hides_the_morph_head_from_objects_and_connection_aggregates` (graphql.rs:6850) and
  the live `the_live_core_entry_hides_the_morph_head_and_answers_the_reference_column_error`
  (graphql.rs:9883). The lane's three production guards are ad-hoc restatements of the same rule
  (`relation_target_object_metadata_id.is_none()`) and were not applied. Kept from the lane:
  `rust/parity/backend/morph-publication-probe.py`, which is the instrument that reproduces the
  core-plane `target*` set difference against both origins whenever a rebuild makes the stale-binary
  reading possible again. Remaining open question this lane raised but did not answer: whether a
  morph head with a *set* `relationTargetObjectMetadataId` (a shape the database does not currently
  contain) should also stay unpublished — unproven, no reference evidence, no test.
- `.worktrees/job-queue` — idle dirt (~68 minutes at this note): `email/service.rs`,
  `email/worker.rs`, `main.rs`, `queue/worker.rs`, `webhook/dispatch.rs`, `webhook/service.rs`. Its
  `webhook/service.rs` edit overlaps the gate-leg-e lane; salvage after that lane lands.
- `.worktrees/rest-metadata` (session bdeb060a-0f33-5a3d-aab9-7d58169c7ec5) was granted
  `query/entry/rest.rs`, `routes/mod.rs` and a new `rest_metadata` module, and never committed: the
  branch sits at `9b1c3e26`, the worktree is clean, so the grant is void and re-issued to
  `.worktrees/rest-metadata-crud`.
- `.worktrees/rest-metadata-crud` (session 09d24539-cdf8-5db1-a45f-6899ac654c3b, branched from
  `731d2cdb`) owns `crates/server/src/rest_metadata/**`, `crates/server/src/query/entry/rest.rs` and
  the `/rest` mount block in `routes/mod.rs`; its contract comes from the credential-less
  `GET /open-api/metadata` document plus the upstream controllers, because writes against the
  reference are forbidden.
- The gate-leg-e worktree carries an uncommitted change to the canonical script itself:
  `rust/tools/test-workspace.sh` points the harness server at `redis://127.0.0.1:${redis_port}/1`
  instead of the tests' database, on the grounds that the server's own webhook delivery workers claim
  the queue entries the webhook fixtures drive. That is a plausible isolation fix (db index 1 is
  inside the `<= 15` rule), but it edits the gate, so I required the difference to be measured — the
  test re-run under both configs, both `test result:` lines in the report — before I take it, and the
  isolation must not stand in for the product-side answer to why the attempt-count key read back nil.
- `.worktrees/api-surface-recheck` (session 70c70bfb-1ae9-5329-a417-781f0af3a3d5) was granted
  `rust/tools/api-surface-diff.py` and the generated block in `rust/UI_PARITY.md`; likewise zero
  commits at `9b1c3e26`, grant void — the re-measure now runs as a gate leg on main, not a lane.
- `.worktrees/ui-behavior` (session 27571673-d445-5666-a10e-46ee7decdba2) owns
  `front-ui/src/components/{popover,menu,select,tooltip}.rs`, `gallery.rs`,
  `front-app/src/{layout,record_index}.rs` and the two front-app css assets.
- `.worktrees/ai-agents` (session 2ff1aa73-b9e2-58d3-a9e3-e9442a5d65ce) owns the AI module, the
  workspace-shape files its two commits already touch, and
  `rust/parity/backend/ai-surface-2026-12-03/`.
- `feature/auth-error-reconciled` (3030ae47) is an unreconciled alternative resolution of the same
  auth-error work: against merge base 401ffddb it carries `metadata/api/selection.rs` +359,
  `auth/routes.rs` +117 and `rust/UI_PARITY.md` +106. Batch B's merge (854d3fb) resolved the
  conflict the other way, so before any argument row is read from this batch, compare 3030ae47's
  `validate_arguments` hunks with main's `arg_default_text` path.
- `feature/discovery-routes` is MERGED into main as `474cffad`, so the ownership collision this bullet
  used to describe is resolved: main now carries `rust/crates/server/src/routes/discovery/`
  (1,385 lines across `mod.rs` 280, `client_config.rs` 381, `open_api.rs` 294, `well_known.rs` 236,
  `mcp.rs` 114, `billing.rs` 80, ten tests) mounted at `routes/mod.rs:59`, alongside the provider
  mounts at `:35` `connection_provider`, `:36` `oauth_server`, `:37` `provider_webhooks`. `routes/mod.rs`
  needed a union resolution at the module declarations to keep both `discovery` and `connection_provider`.
  The capture set is in `rust/parity/backend/discovery-routes-2026-12-03/` (16 files, +2,036) plus the
  two one-shot captures `discovery-routes-{port,reference}-2026-12-02.json`, produced by
  `rust/tools/discovery-routes-capture.py` and `discovery-routes-capture-side.py`. What remains open
  for this cluster is measurement, not code: the differ has not been run against a build containing
  these routes, so the `/.well-known` (5 rows), `/open-api` (2), `/client-config` (1) and
  `/application-registration-claim` (1) clusters in the table below have no post-merge number yet.
- `.worktrees/fe-route-census` (session 431f836a-d29b-59f6-afc1-c3af2b39d8fa, branched from
  9da1d6a1) owns `rust/tools/fe-route-census.py` and `rust/parity/frontend/`; the reference leg reads
  `packages/twenty-shared/src/types/AppPath.ts` (the enum is in `twenty-shared`, not `twenty-front`).
- `.worktrees/fe-workflows` (session e289508b-ecd3-5ac9-a6cb-bfe03195f88d, branched from 98cdb927)
  owns the `/workflows` and `/workflow/:id` views — `app.rs:303-304` plus a new
  `front-app/src/workflow/` module and `rust/parity/frontend/workflows/`.
- `.worktrees/fe-onboarding` (session 2dfd1105-8d95-50ef-ac37-f7122882ddf1, branched from 98cdb927)
  owns the ten onboarding/auth-adjacent routes — `app.rs:284-292` and `:302` plus a new
  `front-app/src/onboarding/` module and `rust/parity/frontend/onboarding/`. It is forbidden from
  `front-app/src/auth.rs` and from `front-ui/src/**`.
- The three frontend lanes touch `app.rs` at disjoint line ranges, and each appends its own dated
  heading at the end of `rust/UI_PARITY.md`, so the router merges by union; the capture directories
  are disjoint by name.
- Batch B gate legs on main: `cargo fmt --all --check` returned 0 once a stray 0-byte untracked
  `rust/crates/server/src/lib.rs` (created 00:39 local, no process held it) was removed — that empty
  file was the only fmt diff and also made cargo auto-detect a lib target for `nudge-server`;
  `cargo clippy -j 2 --workspace --all-targets -- -D warnings` finished with no warnings; the
  `bash rust/tools/test-workspace.sh` leg runs centrally on main and the push waits for it.
- Batch B harness leg, measured: the leg (log `/tmp/gate-h.log`) was cut short while still in
  `workflow::repository::db_tests` — no `test result:` line — after recording three reds:
  `query::visibility::db_tests::channel_visibility_masks_database_queries_and_injects_find_one_relation_columns`,
  `webhook::service::tests::an_exhausted_bucket_still_delivers_the_admitted_events_through_the_worker`,
  `webhook::service::tests::process_claimed_retries_subscription_reload_failures_only_to_the_queue_limit`.
  Attribution by log comparison: the same three names failed in the gate-leg-e run captured in
  `/tmp/gate-e-harness.log`, and rows 1 and 3 again in `/tmp/gate-e-rerun3.log` and
  `/tmp/gate-workspace.log`, all of which predate batch B. Only `be4f05d6` touched
  `query/visibility.rs` between 0563dfab and this batch, and it added `type_condition: None` to four
  `db_tests` fixtures. So these are the pre-existing main reds assigned to the gate-leg-e lane, not
  batch regressions, and the batch push is blocked on that lane.
- Harness gotcha recorded for the next reader: `rust/tools/test-workspace.sh` ends with a hardcoded
  `cargo test --workspace -- --test-threads=1`, so extra arguments handed to the script are dropped
  silently and the caller gets a full serial suite run instead of the intended subset. To run one
  test in isolation, export `NUDGE_TEST_DATABASE_URL`, `TEST_REDIS_URL`, `TEST_METADATA_REDIS_URL`
  (`redis://127.0.0.1:6380/15`) and `NUDGE_REQUIRE_REDIS_TESTS=1` yourself and call
  `cargo test -j 2 -p nudge-server --lib -- <name> --exact`.
- Batch B harness leg, completed (log `/tmp/gate-probe3.log`, exit 101):
  `test result: FAILED. 1638 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in
  95.73s`. The stable count is two, not three —
  `webhook::service::tests::an_exhausted_bucket_still_delivers_the_admitted_events_through_the_worker`
  passed in this full serial leg, so its appearance in the killed `/tmp/gate-h.log` was contention
  inside a truncated run rather than a defect. The two remaining rows carry their measured panics:
  `channel_visibility_masks_database_queries_and_injects_find_one_relation_columns` fails at
  `crates/server/src/query/visibility.rs:3218` with `left: Null` against
  `right: String("dcd75ed8-b52a-4fbe-91c6-f5d8266c242b")` — the FindOneArgs over the attachment
  object selects `name` plus the relation scalar `targetMessage` and the relation column is missing
  from the projected SELECT — and `process_claimed_retries_subscription_reload_failures_only_to_the_queue_limit`
  fails at `crates/server/src/webhook/service.rs:949` with `Response type not convertible to
  numeric. (response was nil)` — the retry branch reads the bounded-attempt counter before the
  first-failure write puts it there. Both panics were handed to the gate-leg-e lane (session
  `98015f36-00f5-533e-af23-8d6732fdaca4`) as product-code fixes; batch B stays unpushed until they
  go green.
### Measured checkpoints (2026-12-03, gate leg E — the two harness reds)

- Leg base: branch `feature/gate-leg-e` off `539c954b`; the batch tip under test is `2e16523d`.
  Canonical harness before this lane: `test result: FAILED. 1638 passed; 2 failed; 0 ignored;
  0 measured; 0 filtered out; finished in 95.73s` (parent's complete serial leg, `/tmp/gate-probe3.log`).
- Red 1 — `query::visibility::db_tests::channel_visibility_masks_database_queries_and_injects_find_one_relation_columns`,
  panicking at `crates/server/src/query/visibility.rs:3218` with `left: Null, right: String("<uuid>")`.
  Root cause: the selection loop in `crates/server/src/query/runner/find_one.rs:107` used to rewrite a
  caller-requested relation field
  name into the relation's join column name before handing the selection to the runner. Since
  `0afd99f7` introduced `relation_scalar_projection` (`base.rs:1141`, applied at `base.rs:1040`), a
  join-column-named selection projects the column under the *requested* key, so the record came back as
  `targetMessageId` and the `targetMessage` key the projection contract promises was absent. The
  expectation is the correct side: the same test's OUTSIDER assertions at `visibility.rs:3242` require
  `targetMessage` to be the redacted key too, and `nested.rs:68-75` looks the parent value up by the
  relation field name. Fix in product code (`fbb335b4`): `find_one.rs` keeps the requested name and only
  skips relations that have no join column, so the sibling rule and the nested loader both see the key
  they expect. Measured in isolation on a fresh seeded database (`/tmp/gate-leg-e-vis-isolated.log`):
  `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1630 filtered out; finished in 1.19s`.
  The OUTSIDER redaction rows in the same test were not touched and still pass.
  Scope proof that only product code moved: `git diff --name-only 539c954b..HEAD -- rust/crates/**`
  lists `crates/server/src/query/runner/find_one.rs` and nothing else, so
  `crates/server/src/query/visibility.rs` — which holds both assertions — is byte-identical to the
  batch base, and no `#[ignore]` or attribute was added.
- Red 2 — `webhook::service::tests::process_claimed_retries_subscription_reload_failures_only_to_the_queue_limit`,
  panicking at `crates/server/src/webhook/service.rs:949` (`.expect("reading bounded retry attempt
  count")`, redis reply nil). The stated hypothesis (the retry branch reads the bounded-attempt key
  before anything writes it) does not hold in the shipped scripts: `ENQUEUE_SCRIPT` (`queue.rs:25`)
  writes `HSET {prefix}:attempts <id> 0`, `CLAIM_SCRIPT` (`queue.rs:33-53`) only `HINCRBY`s an existing
  entry, `RELEASE_SCRIPT` (`queue.rs:55-70`) increments under the lease-token fence, and `HDEL attempts`
  appears once, in `FINISH_SCRIPT` (`queue.rs:66-74`). `git log 0d57f7c0..HEAD -- crates/server/src/webhook`
  is empty, so nothing in the module changed. The measured cause is harness topology: `d93687ef` added a
  background `nudge-server` to `tools/test-workspace.sh`, and that server installs 4 in-process webhook
  delivery workers (`service.rs:36`, `:539-566`, wired at `main.rs:47`) against **db 0** of the same
  `TEST_REDIS_URL` the fixtures use. The fixture drives time with `now_ms = 0` (`service.rs:924`, `:931`),
  so its lease lands in `due` at epoch+30s and is permanently overdue for a real-clock worker; the server
  re-claims it and finishes it as `discarded` (missing subscription), which is the one path that deletes
  the attempt entry. The fixture's own release stays fenced — the counter is removed by a *different*
  consumer. A/B against `/private/tmp/nudge-gate-leg-e-target/debug/nudge-server` with the harness env
  (`/tmp/gate-leg-e-ab.log`): no background consumer → `ok. 1 passed; 0 failed`; background server on db 0
  → `FAILED`, `service.rs:949:22 … (response was nil)`; same server on db 1 → `ok. 1 passed; 0 failed`;
  key census after the failing leg → 202 `nudge:webhook:delivery:v1:*` keys on db 0, 0 on db 1.
- Deviation from "fix in product code", for the parent to accept or redirect: red 2 is an isolation
  defect in the measurement leg, not a port behaviour defect, so the change is one line in
  `tools/test-workspace.sh:156` giving the harness server its own redis database index
  (`REDIS_URL=…/${redis_port}/1`, server log `tools/test-workspace.sh:152`). No product code, test, or
  assertion was touched for this row, and the lane's own convention already forbids redis test families
  from sharing a database (`DECISIONS.md:16`; the fixtures isolate themselves with
  `isolated_queue_client` at `service.rs:673`, dbs 7/8/9, and a single repo-wide `FLUSHDB` at
  `service.rs:1798`). Evidence: [parity/backend/webhook-queue-consumer-collision-2026-12-03.md](parity/backend/webhook-queue-consumer-collision-2026-12-03.md).
  A separate (unmeasured here, so not changed) product-side question follows from the same topology: this
  port has no standalone worker binary, so two server replicas already share these queue keys where
  upstream runs one worker app.
- Re-measured after both commits, canonical leg with the fixes in the tree
  (`NUDGE_HARNESS_PORT_WAIT_STEPS=1 bash tools/test-workspace.sh`, `/tmp/gate-leg-e-harness.log`):
  exit 0 and `test result: ok. 1631 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;
  finished in 98.26s`, with the other targets `5 / 381 / 143 / 170 passed, 0 failed` and 0 ignored.
  This lane totals 1631 tests at `539c954b` + these commits; the parent's batch tip `2e16523d` reports
  1640, so the merged batch still needs one canonical leg of its own.
- Cleanliness at this tip: `cargo fmt --check` → exit 0, empty output;
  `cargo clippy -j 2 -p nudge-server --bins --tests` → exit 0, 0 warning/error lines, `Finished dev
  profile … in 21.52s`; `cargo check -j 2 -p nudge-server --bins --tests` → exit 0, no warnings,
  `Finished dev profile … in 53.84s`.
- Stays open from this leg, measured rather than assumed: the row the review asked to A/B,
  `an_exhausted_bucket_still_delivers_the_admitted_events_through_the_worker`, is green in *both*
  harness-server configurations — shared database 0 (`/tmp/gl2-case-a.log`) and its own database 1
  (`/tmp/gl2-case-b.log`) each give `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured;
  1630 filtered out; finished in 0.84s` and `… finished in 0.57s`, with `webhook dispatcher installed`
  in both server logs, so the four competing workers were live. The assertion at `service.rs:1448`
  counts the jobs the *test* claimed, so the batch leg's `left: 2, right: 60` still reads as another
  consumer taking 58 claims; on an idle machine this fixture wins the claim race itself, which is why
  the row is intermittent instead of deterministic. The isolation removes the competing consumer, it
  does not make the row reproducible in either configuration.
- Behaviour row, stated explicitly rather than designed around: two live consumers on one redis
  keyspace do act on entries the other wrote. That part is measured on the deterministic fixture — the
  harness server re-claimed a job `process_claimed_retries…` had enqueued and leased, and its finish
  path deleted that job's attempts field (`queue.rs:66`, the only writer). The lease fence
  (`queue.rs:58`) keeps the queue itself correct per entry; there is no per-consumer namespacing of
  the queue keys. `tools/test-workspace.sh` no longer creates that second consumer, but the underlying
  shape is untouched: this port has one binary and no worker app (`main.rs:47` installs the workers),
  so two server replicas sharing one redis share these queues where upstream runs the consumers in the
  worker app. Splitting that topology is a design row for the parent.

### Measured checkpoints (2026-12-03, the differ's own fidelity: argument order, meta fields, ledger determinism)

Three blind spots closed in `rust/tools/api-surface-diff.py`, then re-measured live on both sides.
Nothing here is a port fix — this is the same tree scored by a stricter instrument, and coverage went down
or stayed flat everywhere. Artifact pair: `parity/backend/api-surface-diff-2026-12-03-differ-fidelity{,-ledger}.{json,md}`;
driver `rust/tools/differ-fidelity-run.sh`. Rows 231 → 359, groups 77 → 129; the increase is 122 `arg-order`
rows and 6 `__typename` error-battery rows.

**Argument order was invisible.** The argument legs enumerated names only to compare each argument's shape
(`:1479-1497` core, `:1349-1354` `/metadata`), so a root declaring the reference's argument set in a
different declaration order produced no row. `ordered_arg_names` (`:809`) and `first_order_diff` (`:813`)
now compare the sequences, and a divergence emits `kind: "arg-order"` naming the root, the plane and the
index where the two lists first part (`:1356-1362` for `/metadata`, `:1502-1508` for core; family
`argument-order` at `:851`, anchored at `:776`). The order count is reported beside the shape count and
never merged into it: the coverage table gained an `argument order` column (`:962`) fed by
`arg_order_summary` (`:1575-1587`), and `compute_coverage` derives the same ratio independently of the rows
(`:1753-1758`). Measured: `/metadata` 44/92 roots match (47.8%, 48 rows) and core 187/261 (71.6%, 74 rows),
against an unchanged 569/569 and 1262/1262 argument-shape match.

**`__typename` was not excluded on either side.** `is_meta` / `strip_meta` (`:118`, `:123`) now drop every
`__`-prefixed name from the live introspection leg (types `:176`, object fields `:181`, inputFields `:191`,
root fields `:219`, root arguments `:223`) and from the port's source-parsed `/metadata` registries (ops
`:552`, declared arguments `:561`, registry field names `:487`, registry type names `:493`, type keys `:499`)
so a future server change cannot hand a phantom root, DTO field or type to either numerator. What it
actually removed on this run, recorded in the artifact (`:1637-1651`): 8 introspection meta TYPES per
reference leg (reference `/metadata` types 730 → 722, reference core 664 → 656), and nothing else.
Root fields before the exclusion equal root fields after it on every plane — reference `/metadata` 477/477,
reference core 534/534, port core 526/526, port `/metadata` ops 477/477 — because neither side declares a
`__`-prefixed root field, type field or input field today. So the exclusion moved zero counts and changed
zero percentages; the percentages above are unaffected by it.

**The ledger rotated between runs.** Group examples and distinct reference/port values came from
`set()`-accumulated, hash-ordered collections — the core leg iterated an unordered set intersection, so
whichever operation claimed a `(reference, port)` type pair decided the group's representative, reference
and port text. `group_rows` (`:862`) now renders each group from a sorted representative, takes at most 3
example cases in that order, builds distinct values through `OrderedDict.fromkeys`, and the ledger sort has
total tie-breakers; the row-emitting iterations are sorted too (`:1316`, `:1379`, `:1479`, `:1512-1514`).
Proven two ways: `python3 rust/tools/api-surface-diff.py --determinism-check <artifact>` (dispatch `:1183`,
`determinism_check` `:1139`) re-renders one measured row set under 9 orderings including the reverse of the
measured order — 9 permutations, byte-identical ledger text and group json — and two consecutive live runs
on this tree produced byte-identical ledgers (`md5 e7fe1c27c1088bd4b3c08178eb271e0e` for both). Non-vacuity:
the pre-change code produced a different ledger under all 8 seeded permutations and under plain reversal of
the same rows.

Open tasks this measurement created, none of them fixed here:

- **48 `/metadata` roots and 74 core roots declare the reference's argument set in a different declaration
  order** — a client reading `__Type.fields.args` gets a different list. Worst `/metadata` cases:
  `agentChatChannelThreadIds` (reference `channelId,status,assignment,filter,first,after`, port
  `after,assignment,channelId,filter,first,status`), `authorizeApp` (diverges at index 2),
  `chatMessages` / `chatStreamCatchupChunks` (reference leads with `threadId`, port is alphabetical). The
  sequences come from the `ARG_SPECS` literal in `crates/server/src/metadata/api/selection.rs`, so the
  re-order is a declaration change there; each row carries its `file:line`.
- **the port's `/metadata` rejects `__typename` beside a root field** — new battery case
  `typename-alongside-root-field` (`:1964`) measures it on this tree: `query{ __typename objects(paging:{first:1}){ edges{ node{ id } } } }`
  answers `Operation "query" has more than one root field.` because
  `crates/server/src/metadata/api/graphql.rs:196` counts `__typename` while graphql-js excludes
  introspection meta fields; the reference validates the document and stops at its auth guard. 4 rows
  (`:1106` lists them in the ledger). Server work, owned by whoever holds `metadata/api/graphql.rs`.
- **the same document on core diverges only in the envelope** — both sides reject, but the port answers
  `subCode: CORE_WORKSPACE_MIX` with extension keys `["code","subCode"]` where the reference answers
  `["code"]`. 2 rows. Owned by the server-auth-surface error-envelope inventory.
- **enum-value order was not measured at all** — the differ collected `enumValues` on both legs and
  counted them in the artifact, but no leg compared them, so neither a missing value nor a reordered one
  produced a row. Closed in `main` by `c1104788`: section 2c of `rust/tools/api-surface-diff.py` compares
  each reference `ENUM` type's value list against the port's and emits `enum-value-missing`,
  `enum-value-extra`, `enum-value-order` and `enum-absent`, with a `coverage.enumValues` count per plane.
  No live capture of that leg exists yet — it first reports on the next re-measure.
- **the `/metadata` order leg is one-sided by construction**: the port serves no introspection there
  (verified live: `GraphQL introspection is disabled for /metadata, but the query contained __schema or
  __type`), so the port sequence is `ARG_SPECS` source order rather than a live response order. Stated in
  each row's `note`.
- **denominator reconciliation with `rust/tools/measure-metadata-arg-order.py` (42/87 on the same tree)**:
  that tool iterates only the port's roots, skips any root where either side declares fewer than two
  arguments, and its reference leg (`rust/tools/measure-metadata-arg-order.py:21-28`) omits
  `includeDeprecated`, so 5 deprecated reference mutations never appear in it:
  `uploadFilesFieldFileByUniversalIdentifier` and `installMarketplaceApp` (the port declares the same list
  in the same order — the 2 extra matches) and `uploadAppTarball`, `uploadNewWorkspaceLogo`,
  `uploadApplicationFile` (reordered — the 3 extra divergences). The differ's reference leg asks
  `fields(includeDeprecated: true){ args(includeDeprecated: true) }` (`:111-115`), which is how every other
  leg on this plane already reads the reference, so those roots stay in scope. Restricting the differ to
  non-deprecated roots reproduces 42/87 exactly.


### Measured checkpoints (2026-12-03, durable job queue wiring — the job-queue lane)

Branch `feature/job-queue`, worktree `.worktrees/job-queue`. Commits this leg: `11f48718` (the
producer wiring the previous lane left uncommitted), `f82090f8`, `4a8ecee1`, `b5e17031`, merges
`3481159b` (main at `89d27ffa`) and `fd2759f5` (main at `86590ba8`). Nothing is pushed and main is
untouched.

What the wiring does, by file:

- `crates/server/src/main.rs:45` installs the Postgres-backed worker on the core pool
  (`queue::install`, `crates/server/src/queue/mod.rs:25`), `:51` registers the durable email handler,
  `:64` the durable webhook batch handlers, `:68` starts the poll/sweep loop, and `:105-106` drains it
  on shutdown with `QUEUE_SHUTDOWN_DRAIN_TIMEOUT` (30 s, `crates/server/src/queue/worker.rs:30`).
- Email: `enqueue_transactional_email_with_from` (`crates/server/src/email/service.rs:115`) tries the
  redis queue first and falls through to `crate::email::worker::enqueue_durable` (`:141`). The durable
  job is `EmailSenderJob` (`crates/server/src/email/worker.rs:31`) with `retry_limit = 2`
  (`:32`, exponential 5 s / jitter 0.5) and its handler at `:109`. The previous
  `queue_transactional_email*` direct-spawn fallback is gone: a send is now either queued or reported.
- Webhook: the batch inputs became transportable (`#[derive(Serialize, Deserialize)]` with
  `rename_all = "camelCase"` at `crates/server/src/webhook/dispatch.rs:22-34`);
  `spawn_record_event_delivery` / `spawn_metadata_event_delivery`
  (`crates/server/src/webhook/service.rs:610`, `:631`) gate on `is_installed()` (`:590`) and enqueue
  through `enqueue_batch_job` (`:660`) as `webhook-record-event-batch` / `webhook-metadata-event-batch`
  (`:48-49`) with `DURABLE_BATCH_RETRY_LIMIT = WEBHOOK_MAX_ATTEMPTS - 1` (`:50`); the handlers are
  registered at `:673`.
- Claim isolation: `store::claim` now filters on the job names the consumer registered
  (`crates/server/src/queue/store.rs:139`, fed by `worker.rs:216` and `registered_job_names` at
  `:135`), so a second consumer of the same queue row space cannot take work it has no handler for and
  fail it with `No worker registered for the <name> job` (`worker.rs:276`).
- Migration version: the queue table moved to
  `rust/crates/server/migrations/core/20260101000600_core_queue_job.sql`. At the branch's original
  version `20260101000400` it collided with main's `core_database_event` of the same version, and
  sqlx keys `applied_migrations` by version (`sqlx-core-0.9.1/src/migrate/migrator.rs:240-295`), so one
  of the two is silently skipped or the second boot fails with `VersionMismatch`. Applied set after the
  move, read from `public._sqlx_migrations`: 000000 bootstrap, 000100 baseline, 000200 user
  preferences, 000300 user preference columns, 000400 database event, 000500 database event actor
  source, 000600 queue job.

Measured legs (all on the merged tree, `CARGO_TARGET_DIR=/private/tmp/nudge-job-queue-target`,
`-j 2`):

- `cargo fmt --all --check` → exit 0.
- `cargo clippy -j 2 -p nudge-server --bins --tests -- -D warnings` → exit 0, 0 warning/error lines,
  `Finished dev profile … in 24.08s`. Before the second merge the same command reported 345 errors
  (bin) / 45 errors (bin test) and every one of the 356 reported sites was under
  `crates/server/src/workflow/` — that is main's pre-`b0c506d4` inventory, and merging main's
  workflow-executor fixes cleared it; this leg changed no `workflow/` file.
- `cargo test -j 2 -p nudge-server --bins -- --test-threads=1 queue` with
  `NUDGE_REQUIRE_REDIS_TESTS=1`, `TEST_REDIS_URL=redis://127.0.0.1:6400/1`,
  `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6400/2` → `test result: ok. 85 passed; 0 failed; 0
  ignored; 0 measured; 1680 filtered out; finished in 11.35s`. Nothing in that leg skipped its fixture:
  `webhook::queue::tests::redis_metadata_jobs_are_enqueued_claimed_and_delivered` and the three
  `workflow::dispatcher::db_tests::*` rows are the ones that need `TEST_REDIS_URL` /
  `TEST_METADATA_REDIS_URL` to run at all, and each is listed `... ok`.
- Four behavioural rows added in `crates/server/src/queue/tests.rs`:
  `a_consumer_only_claims_the_job_names_it_registered` (`:1395`),
  `a_restarted_worker_finishes_work_left_by_the_previous_process` (`:1507`),
  `two_replicas_drain_a_shared_queue_without_repeating_a_job` (`:1656`),
  `a_replica_sweep_leaves_a_live_lease_alone` (`:1796`). The restart row uses a second `PgPool` and a
  fresh `QueueWorker` to prove a lease left `active` by an aborted loop is swept and finished by the
  next process (`attempts` 1 → 2); the replica row keeps a `(workerId, jobId)` ledger over 8 rows and
  asserts 8 entries, 8 distinct ids and `attempts = 1` per row, so no job ran twice; the lease row
  asserts `recover_stale().total() = 0` inside the window and `requeued = 1, failed = 0` past it, then
  that the old holder's `complete` returns `Completion::Ignored` against the fence.
- Two-process census of the queue against a live `nudge-server` sharing the test database: recorded in
  `parity/backend/durable-queue-consumer-isolation-2026-12-03.md`. A control binary built from this
  tree with the name filter removed takes and fails a row named `ab-nameblind-foreign`
  (`failed`, `No worker registered for the ab-nameblind-foreign job`); the branch binary leaves the same
  row `waiting` with `worker=-`, while both still claim and complete `EmailSenderJob`, the name they
  genuinely own. The same pair run under the test leg: with the name-blind server live the leg is
  `test result: FAILED. 84 passed; 1 failed` — the red row is the pre-existing
  `per_queue_concurrency_holds_the_second_job_until_the_first_finishes` (`queue/tests.rs:792`, panicking
  at `:860` because the server ate one of the two parked rows) — and with the branch server live it is
  `test result: ok. 85 passed; 0 failed` with the sampler never seeing a stolen row.
- Two probe faults worth repeating for the next reader of that file: a binary copied out of the target
  dir before the rebuild silently predates the wiring (the first "isolated" census was that, caught by
  grepping the binary for `the durable email handler is registered`), and the queue column holds
  `registry.rs:92`'s strings, so a row inserted with `queue = 'email'` is invisible to every consumer.

Open rows, measured rather than assumed:

- Consumer topology is unchanged: `rust/crates/` still declares one server binary and no worker binary,
  so every replica that boots installs these handlers (`main.rs:45-68`). The row census shows two live
  consumers split a shared queue name (each row gets exactly one owner, no double run), which is the
  queue behaving correctly, but a fixture that enqueues `EmailSenderJob`,
  `webhook-record-event-batch` or `webhook-metadata-event-batch` into a database a live server shares
  will have that work taken by the server. Upstream 2.61.0 runs these consumers in the worker app;
  that split is measured in the next section (the worker-topology lane), which closes this row.
- `enqueue_transactional_email_with_from` (`email/service.rs:115-141`) returns `false` when both the
  redis queue and the durable enqueue fail. There is no longer a synchronous send fallback, so a
  verification or invitation email in that state is dropped with an error log rather than attempted
  inline. Acceptable only if the durable queue is guaranteed present; the guarantee is not enforced in
  code.
- Webhook batches are now retried twice: the redis queue's own `WEBHOOK_MAX_ATTEMPTS` policy plus
  `DURABLE_BATCH_RETRY_LIMIT` (`webhook/service.rs:50`) on the durable leg. The ceiling on
  "attempts" a recipient can see has not been measured against the reference over a full
  endpoint-failure run.
- The semaphore that bounds per-queue concurrency is replaced each time a handler registers
  (`queue/worker.rs`, `register`), so registering a second job name on the same queue resets the
  in-flight budget rather than sharing it.
- `handle_job`'s no-handler branch (`queue/worker.rs:273-283`) is now unreachable through the poll loop
  because claims are name-filtered; it stays for direct `handle_job` callers and for the manual
  drain path.
- The pre-existing `nudge_lane_job_queue` database still records version `20260101000400` as
  `core queue job` in `public._sqlx_migrations`, so it cannot migrate forward against main's
  `20260101000400_core_database_event`. This leg worked in a fresh `nudge_lane_job_queue_v2`; the old
  database was left in place, not repaired.

### Measured checkpoints (2026-12-03, worker/process-topology split — the worker-split lane)

Artifact trio `parity/backend/worker-topology-{reference,port-inventory,measured-proof}-2026-12-03.json`.
The reference leg is read-only: `docker top twenty-ref` returns exactly one `node dist/main` process, so the
consumer declaration comes from the pinned upstream tree rather than a live worker (`queue-worker.module.ts:15`
is the ONLY `registerExplorer()` call in the whole `src/` tree — a two-file grep; the API `AppModule` and the
command process register producers only). The upstream `MessageQueue` enum declares 29 queue names and 94
`@Processor` classes across 24 of them, all of which resolve inside that one queue-worker process.

Before this lane, `rust/crates/` declared a single binary and every replica both produced and consumed, so a
fixture that enqueued onto a database a live server shared had that work taken by the server (the open row the
previous section deferred). The crate is now `lib + two bins`: `nudge-server` keeps the HTTP listener and the
producer singletons, `nudge-worker` (`crates/server/src/worker.rs:1`) boots the same `AppState`, runs the
consumer loops, and never binds a port (`lib.rs:31` `run_api` → `consumers::register_producers`; `lib.rs:66`
`run_worker` → `consumers::start`). The split is one boolean `consume` flag threaded through three installs
(`consumers.rs:16` vs `:32`), not copied loop code — the loops stay single-owner in `consumers.rs`.

| consumer | transport | reference process | port before | port after |
| --- | --- | --- | --- | --- |
| durable queue poll loop | postgres `core."queueJob"` SKIP LOCKED | queue-worker | nudge-server `main.rs:68` | nudge-worker `consumers.rs:57` |
| durable email handler | `email-queue` / `EmailSenderJob` | queue-worker | nudge-server | nudge-worker `consumers.rs:39` |
| durable webhook batch handlers | `webhook-queue` ×2 job names | queue-worker | nudge-server | nudge-worker `consumers.rs:53` |
| redis email delivery loop | redis `nudge:email:delivery:v1:*` | queue-worker | nudge-server | nudge-worker `consumers.rs:35` |
| redis webhook delivery loops | redis `nudge:webhook:delivery:v1:*` ×4 | queue-worker | nudge-server | nudge-worker `consumers.rs:43` |
| workflow stale-run reconciler | workflow runs table | queue-worker | nudge-server | nudge-worker `consumers.rs:65` |
| session + file cleanup, deferred workspace migrations, index backfill | periodic / one-shot | queue-worker+command | nudge-server | nudge-worker `consumers.rs:69-80` |
| enqueue sites (record mutation, verification email, metadata change) | produce, never deliver | api-server | nudge-server | nudge-server (producers only) `consumers.rs:16-30` |

**The split is measured, not asserted.** With only `nudge-server` live (`register_producers`, `consume=false`
on every install) the `POST /auth/email-password-reset-link` mutation logged `password reset email queued`
and left the entry in redis (`jobs_hlen=1`, `due_zcard=1`) with **zero** `LoggerDriver` delivery lines — the
API log never carries the consumer registration lines. Starting `nudge-worker` on the same DB flipped that
same entry to delivered: the worker log carries all six registration lines plus
`nudge worker consuming queues=["email-queue","webhook-queue"]`, then `LoggerDriver: Sent email to:
probe@local.test`, the entry drains, and a `...:completed:<digest>` receipt is written within 2 s. Build
`CARGO_TARGET_DIR=/tmp/nudge-target-worker-split cargo build -j 2 --bins` exits 0 for both binaries.

Residuals, as open tasks:

- The durable Postgres webhook leg was not re-captured end to end (record mutation → `core."queueJob"`
  `webhook-record-event-batch` → worker claim → HTTP sink). The same produce/consume boundary is proven by
  the async-email leg and the worker registers the durable webhook handlers (`queues` includes
  `webhook-queue`), but a sink-backed durable-webhook capture is still owed.
- Cron/timer, chat and ai-search remain folded into `nudge-worker`. Upstream 2.61.0 separates them
  (`command:prod`, chat gateway, ai-search), and this reference container disables cron scheduling outright
  (`DISABLE_CRON_JOBS_REGISTRATION=true`), so their process boundaries are unmeasured here; the port's
  scheduler is in-process (`queue/registry.rs:52`, `Queue::Cron`) and has no separate binary.
- The `graphql.rs:8311` test now passes `consume=true` to `install_webhook_dispatcher` so its live-delivery
  assertion is unchanged; the API-default (`consume=false`) branch of that install has no direct unit test,
  only the two-sided log capture above.

### Measured checkpoints (2026-12-03, the enum leg live — and the differ pointed at the wrong port until now)

Artifact pair `parity/backend/api-surface-diff-2026-12-03-enum-leg{,-ledger}.{json,md}`; driver
`NUDGE_PORT=3022 RUN_LABEL=2026-12-03-enum-leg bash rust/tools/differ-fidelity-run.sh`, which builds
`rust/target/debug/nudge-server` from this tree, starts it on its own port, mints the port token for
`http://localhost:3022` and re-mints the reference token immediately before the run. `rust/UI_PARITY.md`'s
generated region is synced from this artifact. Rows 359 → 524, groups 129 → 210, `dataDerived` 74 → 0,
`gaps` 0.

**The enum leg the fidelity checkpoint asked for is now live and it is not empty.** Section 2c
(`rust/tools/api-surface-diff.py:1469-1531`) compares each reference `ENUM` type's value list against the
port's and reports `coverage.enumValues` (`:1649`): `/metadata` 37/110 enums declare the reference's values
in the reference's order (73 rows), core `/graphql` 21/21 (0 rows) — so the divergence is confined to the
`ENUM_VALUES` registry, parsed with its declaration lines at `:456-462`, and the port emits its values
alphabetically exactly as it does its arguments. Two-sided proof for two of the rows: live reference
`__type(name:"AgentChatChannelAssignmentFilter")` answers `ANY,ASSIGNED,UNASSIGNED,ASSIGNED_TO_ME` while
`crates/server/src/metadata/api/selection.rs:8016` declares `ANY,ASSIGNED,ASSIGNED_TO_ME,UNASSIGNED`; the
reference answers `AgentTurnStatus` as `RUNNING,WAITING_FOR_INPUT,COMPLETED,CANCELLED,FAILED` and the port's
list is alphabetical. Determinism still holds over the new row set: `--determinism-check` reports
9 permutations of 524 rows producing byte-identical ledger text and group json.

**The previous snapshot measured a stale instance, and the denominators move when the current build is
pointed at.** The fidelity artifact's own `port` block reads `http://127.0.0.1:3026/...` — an instance from
an earlier lane — while this run serves main's binary on 3022. Three legs changed because of it: core roots
`520/534` (97.4%) → `534/534` (100%), i.e. the 14 `op-missing` rows, all of the probe family, do not exist
against this build; core arguments `1262` → `1296` declared; core DTO comparison widened from
`14779/14949` (98.9%) to `14820/15226` (97.3%), mismatches 170 → 406, and `arg-order` 74 → 76 core rows.
`dataDerived` fell to 0 for the same reason — `workspace_2190d9uoeg8tjf8kgv258ik1y._probe` exists in the
parity database the instance served (the probe-fixtures replication), so the reference's probe-family
objects are now present on both sides and no row can be excused as data-derived. Net: +73 enum rows and
+104 `dto-field-missing` rows from a comparison that sees more, against −14 rows genuinely closed. Coverage
percentages went down or stayed flat; nothing here is a port fix.

Open tasks this measurement created:

- **72 `/metadata` enum value lists are in the port's order, not the reference's** — same file, same class
  of fix as the 122 `arg-order` rows above (`ARG_SPECS` and `ENUM_VALUES` in
  `crates/server/src/metadata/api/selection.rs`), so one owner has to do both; each row carries its
  `file:line`. Task #139.
- **`enum-value-missing` is a deprecation the port cannot express** — the one row is
  `PageLayoutTabLayoutMode`: the reference answers `GRID,VERTICAL_LIST,CANVAS` with
  `CANVAS isDeprecated: true, deprecationReason: "Use VERTICAL_LIST with TAB_VIEWPORT widget height
  behavior."` (the default, non-deprecated view hides it). The differ requests
  `enumValues(includeDeprecated: true)` (`:108`) but keeps only the names, so a deprecated-only value reads
  as a plain omission, and nothing in the port declares enum-value deprecation at all. Task #140 covers
  both the instrument gap (collect `isDeprecated`/`deprecationReason`) and the contract gap.
- **the two blocks that were outside main are now inside, and the gate that covers them is green** —
  `9235de85` merged `feature/provider-routes` (the 22 provider/webhook/oauth-server routes) and
  `3f86a5e4` merged `feature/ai-runtime` (the AI error contract plus the measured thread-grant model).
  The canonical gate on that tree ran from the repo root
  (`cargo fmt --all --check` → `FMT_RC=0`, `cargo clippy -j 2 --workspace --all-targets -- -D warnings`
  → `CLIPPY_RC=0`, `bash rust/tools/test-workspace.sh` → `HARNESS_RC=0`, 19:15:07Z→19:18:57Z):
  2517 passed / 0 failed / 1 ignored across the 8 result lines — `nudge_server` 1817, `nudge_front_app`
  381, `front_ui` 171, `front_core` 143, `nudge_core` 5, two binaries with no tests, and the env-gated
  `live_reference` integration test ignored. That first leg had to be re-launched because invoking the
  script from `<repo>/rust` instead of the repo root produced `HARNESS_RC=127` (the path is
  repo-root-relative), not a red suite.
- **re-measure the surface on the merged build is still owed** — the artifact above
  (`api-surface-diff-2026-12-03-enum-leg.json`) was measured before those two merges, so it cannot
  describe them: the 22 `route-missing` rows the provider routes now mount, and the AI error rows, have
  no post-merge number yet. `rust/tools/differ-fidelity-run.sh` on the merged tip is the next measurement.
- **the differ must be driven by its own script, not a hand-passed `PORT_ORIGIN`** — a run that points at
  whatever port happens to be listening produces a plausible artifact with the wrong denominators, which
  is exactly what the fidelity snapshot did.

- **the 164 `dto-field-missing` rows are all probe-shaped, and they split into a missing fixture half and a
  thin custom-object DTO** — 104 rows name the `Probe` object itself (`Probe.createdAt`, `Probe.createdBy`,
  `Probe.deletedAt`, `Probe.attachments`, `Probe.noteTargets`, `Probe.agentChatThreadTargets` plus the
  `Probe`/`ProbeConnection`/`ProbeGroupByConnection` shapes) and 60 name real standard objects the reference
  workspace extends with a custom relation to it (`AgentChatThreadTarget.targetProbe` and
  `.targetProbeId`, and the count/percentage family on `AgentChatThreadTarget`, `Attachment`, `NoteTarget`,
  `TaskTarget`, `TimelineActivity` connections and their `GroupBy` connections). The port's parity database
  has the object table (`workspace_2190d9uoeg8tjf8kgv258ik1y._probe`) but not the reference's custom fields
  pointing at it, so `rust/tools/seed-parity-fixture.py` still owes that half (task #132). Anchors:
  `query/entry/schema.rs:254` relation object, `:318` foreign-key scalar, `:377`/`:472` aggregate family —
  the same rules the connection-aggregates lane installed, reached through a custom field.
- **the REST leg's two route clusters are one anchor each** — 80 `route-missing` rows all report
  `crates/server/src/routes/mod.rs:24` (the SPA catch-all is the only thing answering those 80 upstream
  paths) and 38 `route-extra` rows are port-only registrations concentrated in `auth/routes.rs:21-31`,
  `auth/account_tokens.rs:63` and `auth/workspace_lifecycle.rs:1577-1578`. The first cluster belongs to the
  stub-page work (task #129) and `/app/billing` (task #109); the second needs a per-path decision on
  whether the port keeps an endpoint the reference does not expose.

### Measured checkpoints (2026-12-03, the batch-B canonical gate and the two discovery code-bug fixes)

- **batch B is gate-green** — the tree `474cffad` + `af698550` + the ledger commit ran all three legs
  (`/tmp/gate5b.log`: `FMT_RC=0`, `CLIPPY_RC=0`; `/tmp/gate5-harness.log`: `HARNESS_RC=0`,
  19:21:28Z→19:24:50Z): **2528 passed / 0 failed / 1 ignored** across the 8 result lines
  (`nudge_server` 1828, `nudge_front_app` 381, `front_ui` 171, `front_core` 143, `nudge_core` 5,
  381/143/171 as before, two test-less binaries, and the env-gated `live_reference` integration test
  ignored). The batch-A lesson held: the fmt/clippy legs run from `<repo>/rust` (the Cargo root) while
  `bash rust/tools/test-workspace.sh` runs from the repo root — from the wrong cwd each returns
  `FMT_RC=1` / `CLIPPY_RC=101` / `HARNESS_RC=127` in seconds, which is a path mistake and not a red suite.
- **D1 and D2 — the two rows the discovery verdict classified as port code bugs — are changed in the
  worktree**: `routes/discovery/well_known.rs` now builds `resource` from the two path constants
  (`OAUTH_PROTECTED_RESOURCE_PATHS_ROOT: ""`, `OAUTH_PROTECTED_RESOURCE_PATHS_MCP: "/mcp"`) so the root
  document answers the bare origin like `oauth-protected-resource-paths.constant.ts`, and the test
  `protected_resource_root_and_mcp_variant_differ_only_by_resource` asserts `root["resource"] == HOST`,
  the measured reference value (the previous test asserted the suffixed form, so it was corrected to
  match the capture rather than loosened). `routes/discovery/client_config.rs` now yields
  `Value::Null` for `onboarding` when billing is disabled and passes it as `Some(…)`, so the key is
  always written the way `client-config.service.ts:255` writes it.
- **no parity claim attaches to those two edits yet** — the green gate above describes `af698550`,
  which predates them. Task #142 stays open until the targeted `cargo test -p nudge-server --bins
  routes::discovery` is green on the edited tree and a fresh port-leg capture
  (`rust/tools/discovery-routes-capture-side.py`, replayed host header) re-diffs to 17 of 18 blocks
  identical; D3 (`cli_client_id`) stays open under task #143 because it needs the built-in CLI
  registration row, not a constant.
- **`nudge-server` has no lib target** — `cargo test -p nudge-server --lib …` exits 101 with
  "no library targets found"; the module tests live in the binary, so the selector is `--bins`.

### Measured checkpoints (2026-12-03, the differ could not see `any(...)` routes, so 11 discovery rows were false)

- **the instrument bug, proven on `origin/main` `f06c4ab4` itself** — `collect_port_routes()` in
  `rust/tools/api-surface-diff.py` decided a route existed only if its call region matched
  `_PORT_VERB_RE` (`get|post|put|patch|delete|head|options|trace` followed by `(`). Axum's
  `any(handler)` names no verb, so every such registration was skipped by `if not methods: continue`.
  The whole discovery module is registered that way (`rust/crates/server/src/routes/discovery/mod.rs:37-55`).
  Running the committed collector and the fixed one over the same tree: **75 port paths before, 86 after,
  11 added, 0 lost, 0 method sets changed**. The added set is exactly
  `/client-config`, `/open-api/core`, `/open-api/metadata`, `/app/billing/credits`, `/app/billing/charge`,
  `/mcp`, `/.well-known/api-catalog`, `/.well-known/mcp/server-card.json`,
  `/.well-known/oauth-authorization-server`, `/.well-known/oauth-protected-resource`,
  `/.well-known/oauth-protected-resource/mcp` — the same 11 paths the REST leg reported as
  `route-missing` with the wording "no .route() registers this path".
- **fix shape**: the route regex now captures the routing combinator after the path literal
  (`any`, `get`, `post`, `routing::get`, …), `any` expands to the eight Axum methods, and a path
  containing `*` is skipped so the SPA catch-all `.route("/{*path}", any(…))`
  (`query/entry/rest.rs:78`) does not appear as a port-only route — the reference collector already
  skips wildcards, so both sides are now normalized the same way.
- **new honesty field**: `rest.summary.unparsedRouteCalls` lists any file whose `.route(` sites exceed
  the parsed calls, so an unparseable registration shape becomes a visible measurement gap instead of a
  silent false row. On today's tree it holds one entry:
  `rust/crates/server/src/routes/provider_webhooks.rs` 18 sites / 17 parsed — the site is
  `.route(path, post(ses_inbound))` inside the test module at :295, a variable path, correctly unparseable.
- **the `api-surface-diff-2026-12-03-postbatch` artifact is not a post-merge number** — it lives on
  `feature/meta-args-recheck` (tip `26fa02d9`, parent `9b1c3e26`), and `origin/main` is **not** an
  ancestor of that branch (`git merge-base --is-ancestor` says no): the branch was merged *into* main,
  so its tip predates batch B, the discovery module and the REST metadata aliases. Its 308 rows /
  234 apiDivergences / 118 REST rows (80 `route-missing` + 38 `route-extra`) therefore measure a tree
  without those merges. Its GraphQL legs are still valid for that tree: `/metadata` ops 477/477,
  args 569/569, DTO types 356/356, DTO fields 3777/3777; `core` args 1262/1262, DTO types 520/520,
  ops 520/534, DTO fields 14779/14949 (170 mismatched).
- **open task**: re-measure the whole surface on `f06c4ab4` with `rust/tools/differ-fidelity-run.sh`
  (it builds its own instance on `NUDGE_PORT` with `NUDGE_FRONTEND_DIST`, never hand-pass `PORT_ORIGIN`)
  and re-classify the REST legs with the fixed collector. Expected: the discovery cluster leaves
  `route-missing`; the `/oauth/*`, `/webhooks/*`, `/auth/apps/*`, `/auth/google-apis*`,
  `/auth/microsoft-apis*` rows leave with the batch-B merges; `/rest/metadata/*` stays until the
  rest-metadata-crud lane (`feature/rest-metadata-crud`, ahead 2) lands; the 38 `route-extra` `/auth/*`
  rows are port-only REST surface and need a two-sided decision (keep as additive surface with the
  reference's GraphQL mutation equivalent recorded, or delete and re-point the port's own client) —
  task #109 stays open.
- **decision recorded for task #120**: `feature/auth-error-reconciled` (`3030ae47`, ahead 1, clean) is
  **held, not merged**. Its reconciliation adds +359 lines to
  `rust/crates/server/src/metadata/api/selection.rs` in the ARG_SPECS region that the arg-order lane
  (tasks #133/#139, branch `feature/arg-order`) is rewriting at the same time; merging now guarantees a
  conflict in the one file with a single allowed owner. Reconcile it after that lane's reorder lands —
  the argument legs already measure 569/569 and 1262/1262 on the current registry, so the held branch
  carries validation wording, not argument coverage.

### Measured checkpoints (2026-12-03, batch D close: four lane merges, one red gate and its two stale fixtures)

- Merged into main this batch: `2639418e` (`feature/arg-order` — `50992edc` metadata `ARG_SPECS`
  declared in reference order, `2e387473` the core create roots in the same order, `d6184bc5` the pins,
  `37c3ae6f` the close-out), `2779c372` (`feature/error-contract` — `f61ffaf4` the reference's
  variable-coercion and `__typename` answers, `336a7a49` the two-sided capture), `6c4d98c7`
  (`feature/obj-field-naming` — `8300cfda` a relation's inverse named from its own object plus the
  reserved custom-object field family, `ac5bff8c` the seeded `position`/`searchVector` columns matched to
  the port's own standard objects), `09494855` (`feature/discovery-residuals` — `f06c4ab4`, `ffd41e74`,
  `4a3af320`, `632a1a17`), then `334fcc6d` clearing the batch's clippy inventory (slice literals over
  single-item `vec!`, method references over redundant closures).
- Canonical gate for the merged tree, run from main's worktree against the isolated database
  `nudge_workspace_test_68297` (retained) on `127.0.0.1:5444`, harness redis `6386`, metadata redis
  `redis://127.0.0.1:6380/15`: `bash rust/tools/test-workspace.sh` → **2586 passed / 0 failed / 1 ignored**
  over 11 `test result: ok` blocks, the `nudge-server` suite alone 1886 passed in 142.99 s, and
  `/tmp/gate-batchD2.log` carries no `FAILED`, `panicked` or `error[` line (`GATE_RC=0`). Cheap legs on
  the same tree: `cargo fmt --all --check` exit 0 with an empty log, `cargo clippy -j 2 --workspace
  --all-targets -- -D warnings` exit 0 with zero warning lines.
- **The first batch-D run was red and the notification said exit 0.** `/tmp/gate-batchD.log` ended
  `error: test failed` with `GATE_RC=101` appended by the command itself — the task-tool exit code
  reports the wrapper, never the verdict. Read the log and the echoed rc.
- Two harness reds came from merged code, reproduced in isolation before either fixture was touched
  (both failed alone), and were fixed by tightening, never relaxing (`1ab8623d`): `8300cfda` made the
  metadata create path seed the reserved system field family, so
  `create_one_object_persists_object_and_name_field_end_to_end` was asserting one response field where
  the create path answers eight — the assertion now enumerates the sorted name set at
  `rust/crates/server/src/metadata/api/service.rs:5568` and the seeded row count at `:5594` — and
  `delete_field_cascades_options_index_and_search_vector` inserted its own `searchVector` field row and
  hit the unique index, so it reads the production-seeded row instead and drops the physical column the
  create path already added before re-adding it in the generated form. Every hunk of that commit is
  inside `mod db_tests` or is `rustfmt` output, so the harness verdict above covers the production tree
  exactly as merged.
- Why the owning lane's own gate missed both reds: the `db_tests` bodies open with
  `let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else { return; }`, so a filtered `cargo test`
  outside the harness passes them vacuously. From this batch on, a lane reports a harness run, not a
  targeted test run.
- Rows this batch does **not** close, with their owners: #160 the port seeds the `searchVector` field
  row and column but no `searchFieldMetadata` link, so a fresh custom object's generated column
  degenerates to `to_tsvector('simple', NULL::text)` where the reference answers
  `COALESCE(unaccent_immutable(name), '')` — custom-object records cannot be found by record search;
  #161 the `rest_clusters` slice the discovery session died leaving uncommitted is secured as
  `1ab2f3b4` on `feature/discovery-residuals` (ahead 1, worktree clean) but has not compiled since and
  reaches for `discovery::{env_optional, json_response, nest_not_found, VARY_ORIGIN, JSON_UTF8}`, of
  which only `gate` was widened to `pub(crate)` in that commit; #162 no CORS layer exists anywhere in
  the port, so all 24 measured REST legs differ on exactly the three `access-control-*` headers; #163
  `not_found_fallback` at `rust/crates/server/src/routes/mod.rs:66-95` answers the SPA shell for an
  unmatched extension-less `GET`, which is the one true behavioural divergence in the pair; #164 the
  engagement and suppression writes; #151 the unwired queue producers; #152 the meta-event-shape
  residuals; #153 the morph-head proof; #154/#155 the stub responders and their unpinned defaults; #156
  the outbox relay; #157 uuid v5 plus the cross-process SSE bus; #109 the `/app/billing` routes; #127
  the `/rest` metadata CRUD plane; #129 the 20 stub frontend routes; #145 the full-surface re-measure on
  this merged tip, still owed.
- `feature/obj-field-naming` follow-up landed on top of this tip: `reserved_system_fields()` now carries
  eight specs, the extra one being `id` (UUID, non-null, `defaultValue: "uuid"`). The uniqueness the
  earlier note assumed is not part of the contract — the port's `core."fieldMetadata"` has no
  `isUnique` column, and the reference's own custom-object `id` row answers `isUnique: false` through
  `/metadata` (`rust/parity/backend/field-order-ref-probe-2026-12-03.json`), so the seeder carries no
  uniqueness flag either. The nine-name assertions this moves are `service.rs:5568` and `:5594`, updated
  in the same commit as the seed.

### Measured checkpoints (2026-12-03, batch E close: the `/rest` metadata plane, error-contract round 3, and one error-size regression)

- Merged into main this batch: `fdc0e5c4` (`feature/rest-metadata-crud` — the `/rest` metadata CRUD
  plane over 13 entities in `rust/crates/server/src/rest_metadata/{mod.rs,entities.rs,page.rs}`,
  `mod rest_metadata;` declared at `rust/crates/server/src/lib.rs:12`, mounted behind the record rate
  limiter at `rust/crates/server/src/routes/mod.rs:47-48`), `36658a07` (`feature/error-contract` round 3:
  task #135 — the core `Mutation` root type named and the field `locations` carried, commits
  `01373a1c`/`f189559e`/`bcb94399`), `c68567f5` (`feature/discovery-residuals` — the stranded
  `rest_clusters` slice `1ab2f3b4`, `rust/crates/server/src/routes/rest_clusters/{mod.rs,emailing.rs,cloudflare.rs,application_connections.rs}`,
  mounted at `routes/mod.rs:68`), then `d8bcd0d7` (documentation only). This closes open rows #127, #161,
  #165 and #135.
- The `main.rs` conflict was positional, not semantic: after the worker split, `crates/server/src/main.rs`
  is a four-line `run_api()` shim and the module tree lives in `lib.rs`, so each side's declarations had
  to be kept in a different file.
- Canonical gate for the merged tree, run from main's worktree against the isolated database
  `nudge_workspace_test_97448` (retained) on `127.0.0.1:5444`, harness redis `6386`, metadata redis
  `redis://127.0.0.1:6380/15`: `bash rust/tools/test-workspace.sh` → **2632 passed / 0 failed / 0 ignored**
  over 11 `test result: ok` blocks, the `nudge-server` suite alone 1932 passed in 211.69 s, and
  `/tmp/gate-batchE.log` carries no `FAILED`, `panicked` or `error[` line (`GATE_RC=0`). Non-vacuity
  evidence: the harness `nudge-server` process was confirmed `LISTEN` on `:3040` (pid 2300, cwd
  `rust/`) while the test leg ran. Cheap legs on the same tree: `cargo fmt --all --check` exit 0
  (`/tmp/batchE-fmt2.log`), `cargo clippy -j 2 --workspace --all-targets -- -D warnings` exit 0 with zero
  error and zero warning lines (`/tmp/batchE-clippy3.log`).
- What the clippy leg caught: carrying `locations` on the crate-wide `GraphQlError` pushed that type over
  clippy's `result_large_err` budget and emitted **386** findings under `-D warnings` across every module
  (`/tmp/batchE-clippy2.log`, exit 101). Resolved by boxing the payload at its source —
  `pub locations: Option<Box<Value>>` at `rust/crates/server/src/metadata/api/errors.rs:26`, set at `:40`,
  read at `:166` (`c9f8712f`) — no threshold bump, no crate-wide allow. Consequence for other lanes: any
  branch based on a commit older than `c9f8712f` still carries the un-boxed field, so merging it silently
  reverts this; `git -C <worktree> diff main -- rust/crates/server/src/metadata/api/errors.rs` is the
  check, and one lane was already found in that state.
- Review of the landed plane: no comments and no `TODO`/`unimplemented!` under `rest_metadata/**`; the
  plane dispatches real metadata GraphQL roots rather than fixtures (`getViews` at
  `rest_metadata/mod.rs:451`, workspace-scoped SQL at `:107-116`, `:1050`, `:1083`); its catch-all is
  scoped to the prefix (`/rest/metadata/{*tail}` at `:141-143`), and the harness server building and
  serving without an axum duplicate-route panic proves it does not collide with
  `rest_clusters::routes()`.
- Folded after the gate, data only: `d49e2009` (`feature/arg-order` tip `cb6b6c0d`,
  `rust/parity/backend/arg-order-reference-live-2026-12-03.json` +2,390 lines, zero `.rs` files), so the
  gate above still describes the compiled tree.
- Root cause recorded for row #149 (15 `core/dto` `enum-flattened-to-string` rows), two-sided capture in
  `rust/parity/backend/enum-rich-types-2026-12-03/`: the `output_type` match at
  `rust/crates/server/src/query/entry/graphql.rs:4751-4806` has no `FieldMetadataType::Select` arm, so
  Select falls to `_ => scalar_type(graphql_scalar_name(...))` (`graphql.rs:4990-5003`) and answers
  `String`, while the enum type is already emitted at `graphql.rs:4922-4935` and the create/update inputs
  already reference it (`query/entry/schema.rs:1043-1046`). The differ's `portFileLine` for these rows is
  a first-quoted-string token match (`rust/tools/api-surface-diff.py`, `line_for`), not the emission site.
- Unlanded work this batch does not cover, with owners: `1290a73b` on the **local** `feature/obj-field-naming`
  only (`metadata/api/service.rs` +75/−8, `id` as the eighth reserved system field, plus ~20 uncommitted
  evidence paths in that worktree) — it has to reconcile against main's `skip_name_field` branch at
  `service.rs:514` and the `is_unique` literal removed near `:2519`, and it moves the seeded field count to
  nine so `service.rs:5568`/`:5594` change in the same commit; `feature/ai-runtime` 3 commits / +9,183
  lines (`ai/step_loop.rs`, `ai/turns.rs`, `ai/stream.rs`, the four chat-plane roots) awaiting the batch-F
  gate (row #171); the event-delivery lane's uncommitted +685/−94 including a new
  `rust/crates/server/src/events/bus.rs` (rows #156/#157). Rows #160, #162, #163, #164, #166, #168, #169,
  #170, #151, #152, #153, #154, #155, #140, #136, #109, #129 and #145 stay open with the same owners as at
  batch D.

### Measured checkpoints (2026-12-03, batch F: the id seed lands, six lanes tasked, gate green and pushed)

- Local `main` advanced twice past the pushed batch-E tip: `ccad256d` merges `feature/obj-field-naming`
  (tip `848eea90` = `1290a73b` id seed + `ab531388` base merge + `848eea90` evidence/reproducers) and
  `9d40ea05` folds two docs-only slices (`feature/error-contract` `d08d8150` README, and the branch audit
  `802f2e48`). `origin/main` was still `be3c3e7b`, so batch F was unpushed pending its canonical gate.
- Batch F canonical gate, run on `8652bad5` (log `/tmp/gate-f.log`, clippy `/tmp/gate-f-clippy.txt`,
  harness `/tmp/gate-f-harness.txt`, 21:00:58Z–21:09:17Z): `cargo fmt --all --check` → `FMT_RC=0`;
  `cargo clippy -j 2 --workspace --all-targets -- -D warnings` → `CLIPPY_RC=0`, 21.75s, no warnings;
  `bash rust/tools/test-workspace.sh` → `HARNESS_RC=0`, 11 `test result:` lines totalling **2632 passed /
  0 failed** (largest suite 1932, plus 381, 171, 143, 5). The gate tree's Rust sources never moved after
  launch: `git diff --name-only f74592df..HEAD` touches only `FEATURE-PARITY.md` and three capture
  artifacts, so the two enum-order folds ride the same verdict without invalidating it.
- Checks made before landing the id seed, because the branch sat 18 commits behind: the lane's
  `service.rs` blob `e79637fb` is identical at `ab531388` and `848eea90`, and main's blob `2219b912` is
  unchanged from that merge base, so the merge cannot silently revert main (`git diff main <behind-ref>`
  direction is what hides this). The removed `is_unique: false,` literal near `service.rs:2519` is
  behavior-neutral: `UniversalFlatFieldMetadata::default()` is `FlatFieldMetadata::default()`, which sets
  `is_unique: false` at `metadata/flat/field.rs:157`. Merge result vs `be3c3e7b`: 28 files, +21,329/−97,
  deletions confined to `FEATURE-PARITY.md`, `UI_PARITY.md`, `service.rs` and `capture-obj-field-verify.py`.
- NOT independently measured: the lane's `rows 420 → 163` was taken on its own base. The re-measure lane
  (`78be08a0`) was redirected to run `rust/tools/api-surface-diff.py` against `ccad256d` and must report
  both numbers side by side — a mismatch is the finding, not something to reconcile by hand. The seeded
  field count is now nine (`service.rs:2353` `reserved_system_fields() -> [..; 8]`, assertions at
  `:2952+` and `:5590+`).
- Row #149 dispatched to a new lane (`484cff1e`, `feature/enum-select`, base `be3c3e7b`) owning
  `query/entry/graphql.rs` exclusively — no other open branch touches `query/entry/`. Re-confirmed on the
  current tree: the record-object `output_type` match spans `graphql.rs:4802-4855`, the catch-all
  `_ => scalar_type(graphql_scalar_name(field.field_type))` is at `:4855`, and `graphql_scalar_name`
  returns `"String"` at `:5052`. The line numbers in the enum-rich findings (`4751-4806`, `4990-5003`) had
  drifted ~50 lines, and `record_enum_type_name` is `pub` at `schema.rs:990` with `declared_object_type`
  at `graphql.rs:3999`. The lane is required to prove the runner both READS and FILTERS an enum-typed
  field, and not to edit `schema.rs` if it cannot.
- Revived lane caught and held: `feature/arg-order` reappeared at `5481881a` (+844 test-only lines in
  `metadata/api/selection.rs`, `the_enum_value_registries_keep_the_reference_value_declaration_order`)
  after its worktree was swept. Not merged — it owes the origin of the expected sequence (an authenticated
  reference leg, not a stored or alphabetised list) and a demonstration that the pin actually fails if one
  of the 88 enums is sorted. Both were delivered: the expectation comes from the authenticated
  `includeDeprecated: true` leg captured in `enum-order-reference-live-2026-12-03.json`, and the lane
  showed the pin red after sorting one enum's list. Its two artifact commits (`e070d20a`, `8dc24fc7`)
  landed on main as `2cfcfe6b` and `8652bad5`; the source pin `5481881a` is deferred to batch G (#179),
  since merging compiled source into a running gate invalidates the verdict stamped above.
- Row #140 is now attributed to source rather than to the differ's wording. The reference declares
  `GRID, VERTICAL_LIST, CANVAS` at `twenty-shared/src/types/page-layout/PageLayoutTabLayoutMode.ts:1-5`
  (CANVAS last) and attaches the deprecation at
  `twenty-server/src/engine/metadata-modules/page-layout-tab/dtos/page-layout-tab.dto.ts:15-23`
  (`valuesMap.CANVAS.deprecationReason = "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior."`);
  the same DTO declares `layoutMode` nullable with `defaultValue: GRID` at `:54-58`. The port already
  accepts CANVAS on the write side — `metadata/api/page_layouts.rs:65` lists all three and `:588-593`
  defaults to GRID — so the contract gap is the read side only: `ENUM_VALUES` at
  `metadata/api/selection.rs:7807` declares `["GRID", "VERTICAL_LIST"]`. The port has no enum-VALUE
  deprecation mechanism; `query/entry/graphql.rs:4041-4055` emits `isDeprecated`/`deprecationReason` for
  INPUT_OBJECT fields through `schema::input_field_deprecation`, which is a different selector. #140
  therefore stays open as two pieces: one registry entry (batch G), and the deprecation reason, which
  first needs the instrument to keep what it already asks for —
  `rust/tools/api-surface-diff.py:108` requests `enumValues(includeDeprecated: true)` and then keeps only
  the names.
- Working-tree-only work tasked to commit on its own branch: `event-delivery` `1e591d22` (13 paths, new
  `events/bus.rs`, plus `events/lane_probe.rs` flagged as possible scaffolding that must not land; shared
  wiring in `lib.rs`, `metadata/api.rs`, `Cargo.toml` to be itemised), `fe-stub-pages` `9ac57f5c`
  (4 paths, `pages/` dir; census must separate a rendered page from a stub), `workflow-steps` `58257abf`
  (5 paths; `Code`/`LogicFunction` stay out pending the JS-engine decision), `ai-runtime` `8430b413`
  (dirty `ai/{access,chat,llm,step_loop}.rs`, +9,183 over main, row #171).
- Row #167 landed as `rust/parity/BRANCH-AUDIT-2026-12-03.md`: 6 of 7 audited refs are LANDED-EQUIVALENT.
  The only residue is `origin/feature/kanban-hardening-gpt`, which becomes #174
  (`replaceViewFilters`/`replaceViewSorts`, needing the four-place registration at `metadata/api.rs:628`
  and `:1167`, `operation_kind.rs:27`, `selection.rs:4034`/`4568`/`5390`), #175
  (`createView(input.copyFromViewId)`, ref `views.rs:819`/`:935`/`:980`) and #176 (the front-app transport
  switch, blocked by both, and it must move the test pins at `records.rs:2019-2020`/`:2134-2147`
  deliberately). The ref's overlap-direction flip stays rejected: Twenty intersects the uneditable lists of
  all update-granting rules, asserted at `query/runner/mutation.rs:1579-1581`.
- #174/#175 withdrawn the same day, before any lane time was spent on them: the residue above is not
  unlanded work, it is work the reference does not have. In `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0`
  `copyFromViewId`, `replaceViewFilters` and `replaceViewSorts` return nothing under `packages/`, and
  `twenty-server/src` has no `duplicateView`/`copyView`/`viewDuplicate`. Twenty duplicates a view in the
  browser instead — `views/hooks/useCreateViewFromCurrentView.ts` issues `createView` (client-generated `v4()`
  id), then `createManyViewFields`, then `createViewFilterGroup`/`createViewFilter`/`createViewSort` in loops,
  remapping old→new `viewFilterGroupId` recursively in `views/utils/duplicateViewFiltersAndViewFilterGroups.ts`,
  with `shouldCopyFiltersAndSortsAndAggregate` gating which parts copy. Porting the invented roots would add
  operations the reference lacks, i.e. divergence, not parity. #176 was rewritten from "switch the transport onto
  the new roots" into the comparison that actually matters, and dispatched as lane `40e5b67a`
  (`feature/view-copy-parity`, base `5352a360`, owning `front-app/src/records.rs` only — verified that
  `fe-stub-pages` is dirty in `app.rs`/`pages.rs`/`pages/` and so does not collide). Four divergences are
  already measured from source: `create_view_input` (`records.rs:1426-1438`) writes `isPrivate`, which appears
  zero times in Twenty's view modules — the reference contract is `visibility: UNLISTED | WORKSPACE`, and the
  port's own server already takes it (`metadata/api/service.rs:1483`); the same input omits `key`,
  `anyFieldFilterValue` and the `calendarLayout: MONTH` a CALENDAR view gets; `copy_view_filter_step` (:1291)
  drops `viewFilterGroupId`/`positionInViewFilterGroup` even though `VIEWS_SELECTION` (:44) reads them, so a
  copied grouped filter loses its group and order; `view_copy_steps` (:1328) filters on `is_active` where the
  reference filters on `viewType === TABLE || isCanonicalRecordField`
  (`object-record/record-field/utils/isRecordFieldSupportedByViewType.ts:12`). The pin at `records.rs:1579`
  asserts the divergent `isPrivate` and has to move with the behaviour, deliberately, not to satisfy a gate.
- Housekeeping: removed `.worktrees/arg-order` (re-created by the revived lane),
  `.worktrees/discovery-residuals`, `.worktrees/rest-metadata-crud`, `.worktrees/obj-field-naming`,
  `.worktrees/error-contract`, `.worktrees/branch-audit` and their branches. `git branch -d` refuses a
  branch that is merged to HEAD but ahead of its configured upstream, so each deletion was done only after
  both `main..<branch>` and `main..origin/<branch>` counted 0 — never with a bare `-D`. Freed ~42 GiB of
  dead cargo caches; `/tmp` available 128 → 149 GiB.
- Open after this batch, unchanged owners: #136, #140, #145, #151, #152, #153, #154, #155, #156, #157,
  #158, #159, #160, #162, #163, #164, #166, #168, #169, #170, #171, #173, #176, plus the
  frontend/animation/behavior scope (#6, #25, #26, #29, #129). #167 is closed (the audit landed) and
  #174/#175 are withdrawn as premise corrections, so the count moved by three in the honest direction:
  two rows that looked like backend work became one frontend contract row.

### Measured checkpoints (2026-12-03, the full-surface re-measure row #145 asked for)

Artifact set: `rust/parity/backend/re-measure-2026-12-03.md` (the write-up, with the collector
invocations and the instrument's blind spots), `api-surface-diff-2026-12-03-re-measure.json` +
`-ledger.md` (the capture), `api-surface-diff-2026-12-03-re-measure-2.*` (the repeat run),
`rest-cors-headers-2026-12-03.json`, `parity-db-fixture-2026-12-03.json`, four wrapper logs. Base
`da1faacb` (= `origin/main` at capture time), port binary md5
`7079307cd1e8c30ae6e7ef206d9b6fa3` from `CARGO_TARGET_DIR=/tmp/nudge-target-re-measure`, reference
:3001 read-only, instrument unchanged between the 412-row baseline commit `dad61f14` and this base.

| measure | baseline `dad61f14` | `da1faacb` |
|---|---|---|
| ledger rows | 412 | 163 |
| groups | 136 | 66 |
| rows no longer present (case-identity) | — | 249 |
| rows appearing only in the new capture | — | 0 |
| `/metadata` argument order | 44/92 (47.8%) | 92/92 (100%) |
| core argument order | 192/268 (71.6%) | 268/268 (100%) |
| core DTO fields | 14952/15226 (98.2%) | 15176/15226 (99.7%) |
| error rows / battery cases differing | 20 / 7 of 42 | 2 / 2 of 42 |
| REST rows | 85 | 85 |
| `core/dto/connection-aggregate-family` | 142 | 50 |
| `core/dto/enum-flattened-to-string` | 15 | 15 |
| `op-extra` / unions / enum-value / introspection | 6 / 3 / 1 / 1 | 6 / 3 / 1 / 1 |

The two error rows that survive are the same message on both planes — `expired-token:metadata/message`
and `expired-token:core/message`, reference `Token invalid.` against port `Token has expired.` in the
expired-token arm of `crates/server/src/metadata/api/errors.rs`.

Superseded by batch G one capture later: on `986006b0` the ledger reads **155 rows / 66 groups**
(`rust/parity/backend/api-surface-diff-2026-12-03-canvas.json`, port `:3024`), the enum leg is
`metadata 110/110` and `core 21/21` with `rowsEmitted: 0`, and the REST families moved to 39 + 39 — but
that REST movement is the `crates/server/src/routes/rest_clusters*` module being present in this base and
absent from `da1faacb` (0 files there, 4 here), not route work. Only the 8 `route-missing` rows are real
registrations: the `route-extra`/`portDeclared` deltas between captures are partly the collector counting
`.route()` calls inside `#[cfg(test)]` modules (104 path keys vs 92 with test regions skipped on `64359551`),
which is #182's third defect and is why REST row counts are not comparable across bases until it lands. The gate stamp, the row identity diff and
the rows it leaves open are in `rust/UI_PARITY.md`, "Batch G gate verdict".

Open rows this measurement creates or re-points, none of them closed here:

| row | what is measured | where |
|---|---|---|
| #145 | the capture is now on the branch, but it is a `da1faacb` number; `origin/main` has moved to `be3c3e7b` (batch E) with no differ run, so a capture on that tip is still owed. The authenticated re-probe below shows why: batch E changes the measured answer for 38 of the 85 REST rows, which the differ's credential-less leg reports as unmoved | `rust/parity/backend/re-measure-2026-12-03.md` |
| #160 | the port's `probe` object carries 14 field rows including `searchVector` (`TS_VECTOR`), yet `core."searchFieldMetadata"` holds 510 rows over 26 object names and `probe` is not one of them; the column therefore generates `to_tsvector('simple'::regconfig, NULL::text)` in `workspace_2190d9uoeg8tjf8kgv258ik1y._probe` while `person` and `company` generate full `unaccent_immutable` concatenations | seed path `crates/server/src/workspace_migrations/runner.rs:746-756` (reads `core."searchFieldMetadata"`, INSERT at `:2934`) and `crates/server/src/workspace_migrations/tsvector.rs:58`/`:80`; upstream `engine/workspace-manager/utils/get-ts-vector-column-expression.util.ts:20`/`:129-133`; evidence `rust/parity/backend/parity-db-fixture-2026-12-03.json` |
| #161 | this capture still answers the SPA shell for `/emailing/unsubscribe{,/all,/preferences}`, `/apps/connections/{get,list}` and `/cloudflare/custom-hostname-webhooks`; the same instrument against the main worktree's batch-E-era binary answered 404/400 for those six paths, which is `1ab2f3b4` (merged as `c68567f5`, in `origin/main`, not this base) changing the shape of #163 rather than the ledger moving on its own | `crates/server/src/routes/rest_clusters/**` on `origin/main`; contrast artifact `rust/parity/backend/api-surface-diff-2026-12-03-main-worktree-binary.json` |
| #162 | 10 legs (GET + OPTIONS over `/client-config`, `/.well-known/api-catalog`, `/healthz`, `/graphql`, `/metadata`), 10 differ. On GET the reference emits `access-control-allow-origin`, `-allow-credentials`, `-allow-methods` and `vary: Origin`; the port emits `vary: Origin` on the two config routes and `vary: accept-encoding` on the three GraphQL/health routes, and no `access-control-*` anywhere. On OPTIONS the reference answers 204 with `access-control-allow-methods: GET,HEAD,PUT,PATCH,POST,DELETE` while the port answers 404 (`/client-config`, `/.well-known/api-catalog`) or 405 (`/healthz`, `/graphql`, `/metadata`). Preflight is refused, not merely unheaded, and the differ's GET-only REST leg reports 0 rows for any of it | collector `rust/tools/capture-rest-cors-headers.py`, evidence `rust/parity/backend/rest-cors-headers-2026-12-03.json`; GET-only probe in `rust/tools/api-surface-diff.py`. **Row 10 of that table is the state of `da1faacb`; the layer has since landed on `main`** — `cors_headers` at `crates/server/src/routes/cors.rs:26`, the `OPTIONS` short-circuit at `:27-29`, `preflight_response` at `:58`, the origin-reflection prefix list at `:21` and the reference's own method set at `:22`. The envelope re-capture over 55 legs is `rust/parity/backend/cors-envelope-2026-12-03i.json`, with its own open rows: header **order** on 50 of 55 legs and 9 rows that differ in payload length, recorded under "Response envelope — writers, framing, entity tags, origin reflection" in `rust/UI_PARITY.md` |
| #163 | six rows in this capture carry `probed http 200 (the SPA shell)` where the reference answers 400/404; the fallback is registered at `crates/server/src/routes/mod.rs:57`, defined at `:64`, with the extension test at `:89`. Re-probed with a live token on a main-line build, five of those six answer the reference's own body, and one (`/application-registration-claim/github/callback`) still returns the shell — see the row below on the fallback. On `main` the guard is `owns_api_path` at `crates/server/src/routes/mod.rs:124` over `API_PREFIXES` at `:30` (`/app`, `/auth`, `/file`, `/graphql`, `/metadata`, `/rest`), consulted by `not_found_fallback` at `:103` before `frontend_assets::serve` at `:109`, which emits the reference's `Cannot {METHOD} {path}` body at `:113-121`. The surviving shell row has a named cause: `/application-registration-claim` matches none of those six prefixes | `crates/server/src/routes/mod.rs:30`, `:103`, `:109`, `:124` |
| new: relation aggregates on inverse connections | 50 `core/dto` rows — `countEmpty`/`countNotEmpty`/`countUniqueValues`/`percentageEmpty`/`percentageNotEmpty` + `TargetProbe` missing on the `Attachment`, `NoteTarget`, `TaskTarget`, `TimelineActivity` and `AgentChatThreadTarget` connections and their `GroupBy` twins. None of them is a missing field row: 0 of the 50 name a non-connection path, so the port declares `Attachment.targetProbe` and gives no aggregates over it. The rows do exist in metadata (`MORPH_RELATION`, `MANY_TO_ONE`, `isActive=true`, `morphId=NULL`), so `is_morph_relation_head` classifies them as `MorphChild` and the `RelationColumn`/`MorphHead` skip cannot be the cause; the siblings that do get aggregates (`targetPerson`, `targetCompany`) differ by carrying `isSystemSideEffect=true`. `66d0384a` is already an ancestor of this base, so the family survived that lane | `crates/server/src/query/entry/schema.rs:1225-1236` (`group_by_aggregate_output_fields`) consumed at `:377`, `:406`, `:475`; `crates/server/src/query/repository/table_shape.rs:78-81` (`is_morph_relation_head`); evidence `rust/parity/backend/re-measure-2026-12-03.md` |
| new: REST aliases the port parses as object names | measured with a live token on a main-line instance (md5 `76219b91…`, local main `5352a360`): `/rest/sdk-client/metadata` answers 200 on the reference (a JS module body) and 400 `object 'sdk-client' not found. eg: companies` on the port; `/rest/sdk-client/{applicationId}/{moduleName}` 404 `Application "…" not found in workspace "…"` vs the same 400; `/rest/front-components/{id}` and `/rest/front-component-shared-dependencies/{applicationId}` 404 vs 400. `/rest/ai-front-components/drafts/{id}` is a status pair mismatch: 403 reference vs 400 port | `crates/server/src/rest_metadata/mod.rs:191` emits the message; the router is nested at `crates/server/src/routes/mod.rs:48,54`; catch-all `crates/server/src/query/entry/rest.rs:78`; evidence `rust/parity/backend/rest-auth-probe-mainline-2026-12-03.json` |
| new: SPA fallback still swallows one API path | on the main-line instance `/application-registration-claim/github/callback` answers the SPA shell 200 where the reference redirects to `/settings/developers?error=…`; the other six shell rows in the `da1faacb` capture (`/apps/connections/{get,list}`, `/cloudflare/custom-hostname-webhooks`, `/emailing/unsubscribe{,/all,/preferences}`) now answer the reference's own `Cannot GET …` body byte-for-byte, and `/emailing/o/{token}` returns the same `GIF89a` pixel. The path stays shell-served on `main` because `owns_api_path` (`crates/server/src/routes/mod.rs:124`) only recognises the six `API_PREFIXES` at `:30`, and `/application-registration-claim` is not one of them | `crates/server/src/routes/mod.rs:30`, `:103`, `:124`; contrast `rust/parity/backend/rest-auth-probe-3000-prebatchE-2026-12-03.json` (pre-`fdc0e5c4` process) against `rust/parity/backend/rest-auth-probe-mainline-2026-12-03.json` |
| new: port-only GET surface | 4 routes answer GET with payloads the reference 404s (`/auth/me` → `authContext,permissions,user,workspace`; `/auth/roles` → `roles`; `/auth/workspace-invitations` → `invitations`; `/auth/otp/backup-codes/status` → `remainingBackupCodeCount`) and 33 more answer 405 where the reference answers `Cannot GET …` — upstream has no REST auth surface, so these are name-level additions rather than method mismatches | `rust/parity/backend/rest-auth-probe-mainline-2026-12-03.json` |
| new: instrument gaps | `rest.unparsedRouteCalls` reports `routes/provider_webhooks.rs` at 18 `.route(` sites / 17 parsed on both runs, so `portDeclared` 86 under-counts and the 38 `route-extra` rows are a lower bound; **`api-surface-diff.py:2347-2348` drops any path containing `*`, so the port's `/rest` catch-all can never enter `portDeclared` and 38 reference `/rest/*` paths are reported `route-missing`**; **the REST leg is credential-less (`api-surface-diff.py:2210` receives neither token), so its 17 `ref=403 / port=403` pairs are two auth gates, not identity**; `/rest` itself appears as a `route-extra` row harvested from `crates/server/src/api_rate_limit/middleware.rs:244`, a rate-limit path list rather than a mount; arguments are compared as a set (only the `argOrder` leg sees order); ledger examples are unordered and capped at 50; `portFileLine` is a first-quoted-token name match, not the emission site | `rust/tools/api-surface-diff.py:2210`, `:2331`, `:2347-2348` and the `rest` block of any capture JSON |

## A. Data model and metadata engine

| Feature | Status | Wave | Notes |
|---|---|---|---|
| `core` schema, byte-identical to the reference | **done** | 1 | 80 tables, 57 enums, 368 indexes, 389 constraints; 0 differences |
| Workspace schema per tenant (`workspace_<base36>`) | **done** | 1 | created on sign-up |
| Object and field metadata CRUD | **done** | 3 | metadata GraphQL API + update/delete matrix merged; workspace-scoped `views`/`viewFields` read queries expose ordered record UI metadata; covered by metadata API tests |
| Standard objects (person, company, opportunity, note, task, attachment, timeline, workspace member) | **done** | 3 | U7: 37 objects / 636 fields / 123 indexes / 34 search fields / 65 options seeded on activation; `tools/metadata-parity.sh` proves field/option/index/search-field content is 0-diff vs the live reference and the catalog parity test proves the workspace schema is equivalent (one open column: `targetTableName='DEPRECATED'` semantics, U10) |
| Runtime DDL: create and alter workspace tables from metadata | **done** | 3 | create/update/delete matrix, nullable/default/onDelete changes, enum rename→recreate→backfill and tsvector rebuild merged and covered by the workspace migration tests |
| Composite fields (full name, emails, phones, links, address, currency) and their flattening rule | **done** | 3 | `<field><SubProperty>` column names, U4 column_defs (2.61.0 has no server-only composite columns — verified against the tag and the live schema) |
| Field types: 25+ (select with options, rating, relation, morph relation, raw json, ts vector, ...) | **done** | 3 | U4 + U7 (composite enum types created, morph heads skipped, relation join columns + FK `onDelete` from settings) |
| Index metadata and physical index creation (hashed names) | **done** | 3 | U6 runner (hashed deterministic names, `indexFieldMetadata` rows) + U8 deferred `build_index` CONCURRENTLY |
| Search vectors and the GIN index | **done** | 3 | inline `to_tsvector('simple', ...)` generated column with the upstream expression + GIN index; search-field rows pre-inserted against the deferrable core FKs |
| Access storage tables (`accessGroup`, `recordShare`) | **done** | 3 | U7 `standard_objects/permissions.rs`: enums, identity, CHECK, 8 named indexes, created before the metadata migration exactly like upstream |
| `_isPrivate` / `_accessGroupIds` enrichment + derived indexes | **done** | 3 | U7, per `enrich-record-table-schema-*.util.ts` (GIN on `integer[]`, partial btree on `id WHERE "_isPrivate"`) |
| Deferred workspace operations (queue) | **done** | 3 | U8: claim SKIP LOCKED, delete-on-success, `30s*2^n` backoff, FAILED at 3 attempts, stale recovery, worker loop from startup |
| Validation rules | **done** | 5 | `crates/server/src/validation/` (date, net, composites, inspect, scalars, values, record — 61 unit tests, BAD_USER_INPUT errors) |
| Custom fields and objects edited from the UI | todo | 5 | |
| Data model settings screens | todo | 5 | 5.8k LOC upstream |

## B. Record APIs

| Feature | Status | Wave | Notes |
|---|---|---|---|
| `findMany` with filter, sort, keyset pagination, `totalCount` | **done** | 4 | shared runner + live parity; totalCount ignores cursor predicates and composite sort matches the reference |
| `findOne` | **done** | 4 | nested relation projection matches the live reference |
| `findDuplicates`, `mergeMany` | **part** | 4→6 | duplicate detection supports `id`/`data` criteria through GraphQL and REST; the merge roots match upstream (`mergePeople`, `mergeCompanies`, … with `ids`, `conflictPriorityIndex`, `dryRun`), the dry run returns a preview and the destructive write keeps the priority record, with the child relation re-pointing exercised by the parity fixture. The merge interface in the frontend is still missing |
| `createOne`/`createMany`, `updateOne`/`updateMany` | **done** | 4 | mutation round-trip capture matches live, including actor fields and upsert |
| `deleteOne` (soft), `destroyOne`, `restoreMany` | **done** | 4 | soft-delete visibility, destroy and restore envelopes match live |
| `groupBy` and aggregates | **done** | 4 | aggregate runner + group-by E2E and native tests |
| Full text search | **part** | 4→6 | cross-object ranking, filters, cursors, CJK fallback, favicons, metadata overrides, standard/application label catalogs and signed core-picture avatars are implemented; Files ownership guards and replica routing remain |
| Record permissions, sharing, private records | **part** | 4 | P1–P3 and core/advanced RLS landed: role/object/field gates, predicate groups, current-member substitution, transactional create/update rollback, nested target read scope, upstream relative-date ranges and relation-hop feature gating. Company access groups now materialize (`permissions/access_group.rs`): group hashes and compact ids, `_accessGroupIds` arrays with a generation column, lazy materialization on read and recompute inside create/update/delete mutations. Upstream propagation plans, `recordShare`-driven groups and the remaining objects are open. |
| Export records | todo | 6 | |
| REST API with the upstream shape | **done** | 4 | 18/18 live error/shape probes; fields/depth, error bodies, envelopes and messages match |
| Dynamic GraphQL schema generated from metadata | **done** | 4 | direct workspace execution with resolver classification, introspection and connection shaping |
| Live updates over SSE (`OnEventSubscription`) | **part** | 4→5 | workspace-scoped streams, named next frames, typed object/variable signatures, exact-object/empty-filter matching, post-commit create/update/delete/destroy/restore events with writer identity and diffs, and query re-registration are implemented. The engine/subscriptions port now sits in `crates/server/src/events/` (`constants`/`clock`/`payload`/`gate`/`acl`/`record`/`registry`, 57 unit tests): stream registry keyed by `(workspaceId, eventStreamId)` with the upstream re-open/replace rule and `isAuthorized` principal match, the 30 min TTL on an injectable clock with the TTL/5 heartbeat refresh, the four-key chunk shape, `pickBroadcastEventProperties`, the `workflow`/`workflowVersion`/`view`/view-child/`navigationMenuItem` recipient resolution with the morph-relation head collapse, and the role→flag grant matrix. The SSE loop now drives `EventStreamRegistry::heartbeat` on `APPLICATION_KEEPALIVE_INTERVAL_MS` instead of a fixed 15 s empty frame. Per-subscriber record payloads are now permission-filtered before delivery: `add_query` carries a `RecordEventMask` (`events/record.rs`) built from the role's `RoleRecordsPermissions`, which resolves a per-object `RecordReadAccess` — `All` on `can_read_all_records`, `Denied` on the company overlay denial and on any object the role does not list, otherwise the `can_read_records` predicate groups compiled through `row_level_rule_filter` and evaluated against the event snapshot by `record_matches_filter`, with a relation hop, a workspace-member operand or any unsupported shape failing closed. `may_read_record` runs on the unmasked snapshot, then `mask_event_properties` removes role-unreadable field values from `before`/`after`/`diff`/`updatedFields`, then the queries are matched — the order 2.61.0's object-record-event publisher uses with `RecordEventPermissionsReadService.filterReadableEvents`. Remains: nested-relation enrichment, metadata/queue publish callers (see section E), Redis pub/sub multi-node transport with the `eventStreamIdToChannelId` UUIDv5 channel naming, `resolveMetadataEvents` locale translation, and reconnect. Two measured divergences: `StreamPrincipal::is_authorized_for` still falls back to `userId` when a token carries neither `userWorkspaceId` nor `apiKeyId`, where 2.61.0 denies (workspace-agnostic tokens depend on it); and the webhook queue keeps the batch it filtered per webhook role rather than re-checking a job after a permission change, which 2.61.0 also does not do. One deliberate asymmetry: a token whose auth context has no workspace yields `None` permissions, so `stream_record_event_mask` falls back to an empty mask and every object is denied, while the same token's GraphQL and REST reads still build an unpermissioned `RunnerSchema`; the mask follows the record-export path, which refuses such a token outright. |
| Pre and post query hooks (actor stamping, timeline snapshots) | todo | 4→6 | actor stamping exists in mutations; 2.61.0 registers pre-hooks only (`@WorkspaceQueryHook` in the messaging, workflow and timeline modules) and the events module split ports none of them; the post-hook engine remains |

## C. Auth and access control

| Feature | Status | Wave | Notes |
|---|---|---|---|
| Password hashing, bcrypt cost 10, `^.{8,50}$` policy | **done** | 2 | |
| ES256 tokens, rotating `core.signingKey`, `kid` header | **done** | 2 | verified against Node signed vectors |
| Legacy HS256 verification | **done** | 2 | `sha256(APP_SECRET‖body‖type)` |
| `enc:v2:` secret envelope | **done** | 2 | AES-256-GCM, HKDF-SHA256 |
| Sign-up with workspace, roles and schema | **done** | 2 | |
| Two step sign-in through a single use login token | **done** | 2 | |
| Refresh rotation under the shared advisory lock | **done** | 2 | 1 minute reuse grace |
| Bearer auth context dispatch | **done** | 2 | |
| Workspace creation without a sign-up | **done** | 2 | `signUpInNewWorkspace` + `activateWorkspace` mirrors with per-workspace role seeding |
| API keys | **done** | 2 | JWT `type=API_KEY` (`sub`=workspace, `jti`=key id), one roleTarget per key, DB re-check on every request (revoked/expired take effect immediately) |
| Session cookies and the CSRF origin check | **done** | 2 | `sess_` tokens, `sha256` storage, opt-in header, origin allowlist, renewal bridge, daily cleanup |
| Two factor authentication (TOTP, backup and recovery codes) | **done** | 2 | otplib-exact TOTP, `enc:v2:` workspace-scoped secrets, OTP replay guard, backup codes, admin recovery codes, login-token consumed only after OTP |
| SSO: Google, Microsoft, OIDC, SAML | **part** | 2 | Google/Microsoft OAuth + OIDC PKCE S256 with real RS256 JWKS verification done; SAML assertions verify against the configured IdP certificate using RSA-SHA256, exclusive canonicalization and SHA-256 reference validation (ADR-013). SAML profile claims follow `email`, then `mail`, then NameID. Invite joins assign the invitation/default role, create workspace-member profiles and set onboarding state. Onboarding variables merge workspace, user-global, then workspace-user values; current-user responses include onboarding status. Billing entitlement gate awaits the billing module. Every server-side SSO fetch runs on the outbound guard (row F). The provider readers project `type::text` / `status::text` for the PostgreSQL enums (`auth/sso/oidc.rs`, `auth/sso/saml.rs`, `auth/sso/flow.rs`). |
| Impersonation (server and workspace level) | **done** | 2 | start/exchange/stop, 1 d sessions, parked-cookie restore; workspace level gated on permission flags (flags land with the query runner) |
| Invitations | **done** | 2 | verbatim tokens, resend rotation, upstream throttle set |
| Email verification and password reset | **done** | 2 | hashed tokens, upstream error matrix, 3/15 min reset throttle, `PASSWORD_CHANGED` revocations |
| Browser email/password auth flow | **part** | 5 | Existing/new email branching, reference-matched second step, validation, password visibility and reset notice are implemented; SSO/2FA screens and full account-recovery UI remain |
| Role, object, field and row level permission enforcement | **part** | 2→4 | P1–P3 plus transactional update RLS, upstream relative-date ranges, feature-gated relation-hop RLS and company access-group materialization landed; predicate values follow the upstream view-filter stringification, so a literal-value group only matches Select/Uuid/Relation fields as it does upstream. `recordShare` writes, the `_isPrivate` state machine, the access-group propagation pipeline and non-company group materialization are `@license Enterprise` in 2.61.0 (`research/permissions.md` §0, §8 D0) and stay out of scope. VERIFIED 2026-11-29 against the live reference: a criteria-limited role filters the collection read identically on both servers, and a rule without usable criteria denies the collection read on both servers with `FORBIDDEN` / `PERMISSION_DENIED`. |
| Channel visibility (message/calendar field redaction) | **done** | 4→6 | AGPL-3.0 code in 2.61.0, not an RLS rule: `common-record-visibility.service.ts:16` runs from `common-base-query-runner.service.ts:283-306` on every record-runner result and rewrites `message.subject/text/attachments` (`apply-messages-visibility-restrictions.service.ts:63-79`), `attachment.name/fullPath/file` (`apply-attachments-visibility-restrictions.service.ts:100-110`), `calendarEvent.title/description` (`apply-calendar-events-visibility-restrictions.service.ts:63-74`) and `timelineActivity.properties` to the `FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED` sentinel, recursing through relation fields (`collect-records-by-object-name-singular.util.ts:52-95`). Ownership is `connectedAccount.userWorkspaceId` for users and `applicationId` for applications, and `SUBJECT` never unlocks calendar events (`apply-messages-visibility-restrictions.service.ts:158-196`, `apply-calendar-events-visibility-restrictions.service.ts:130-145`); no `RBAC_ADMIN`/`RBAC_DEVELOPER` gate exists anywhere in the 2.61.0 source for these rules. Nudge's port (`crates/server/src/query/visibility.rs`) is wired into `query/runner/find_many.rs:325` and `query/runner/find_one.rs:124`, reached from both the GraphQL and REST entries; the association SQL resolves relation join columns (`visibility.rs:505`) and casts the workspace parameter (`visibility.rs:569`), both of which 500'd before this lane. Measured on 3008 against the 3001 oracle over a seeded channel (METADATA, then SUBJECT, then SHARE_EVERYTHING, then the owner's own userWorkspace): 16 of 20 read shapes match field for field; the four diffs are the same shape every round — `messageThread { messages { subject text } }`, where the reference answers `{"id": null, "subject": null, "text": null}` and Nudge answers the redacted row list. `query/runner/merge.rs:118` and `query/runner/duplicates.rs:62` opt out via `skip_channel_visibility`, and `group_by` is unwired, while 2.61.0 does restrict those results (`common-find-duplicates-query-runner.service.ts:233`, `common-group-by-query-runner.service.ts:191`); `query/runner/search.rs:39-50` keeps its own object list. |
| Permission-table DDL gate | **done** | 3→4 | `standard_objects.rs:477` gates `permissions::create_permission_tables` on `IS_PERMISSION_TABLES_ENABLED` read from `core."featureFlag"` and the process environment (defaulting to true when unset to match 2.61 defaults). `TOOL_PERMISSION_FLAGS` in `permissions/model.rs:43` synced to the complete 12-flag set, reconciling the 8-flag divergence (15 reference flags vs 23 Nudge flags). Access-group reads extended to non-company objects when their rules exist (`permissions/access_group.rs:281`, `query/runner/rls.rs:88`). |

## D. Web interface (Leptos)

The design-system crate, front logic layer, app shell and core record surfaces have landed. Exact
full-feature UI parity remains open. The upstream is about 330k lines of React across 12,700 files;
the Leptos port follows the unit plan in `research/frontend-architecture.md` and is compared against
the live reference in the browser.

| Feature | Status | Wave | Notes |
|---|---|---|---|
| Front logic layer (clients, metadata store, cache, SSE decode, query builder) | **done** | 5 | U2 `crates/front-core`; stable metadata IDs/label identifiers, typed command-menu extraction, access context, native tests, wasm check and a live Twenty round trip |
| Design system: tokens, primitives, icons | **part** | 5 | Tokens, 4187 Tabler icons, 46 custom icons and the upstream motion layer landed. The Tabler catalog regenerates byte-identically from the 2.61.0 bundle; custom assets are pinned to commit `4bac2940dcdc`, include the upstream `data-twenty-icon` root attribute, keep `IconLockCustom` separate from Tabler `IconLock`, and use the upstream default sizes, stroke/color props and illustration wrapper. Browser differential against the built reference rendered 40 custom components with identical path geometry and computed width/height/color/fill/stroke, plus `IconSparkle2`, `IconChartBarHorizontal` and `ThinkingOrbitLoaderIcon` with canonical SVG equality; `IconAddressBook` also matches the reference `ALL_ICONS` render. The other five tree-shaken custom assets are verified against the pinned source/raw SVG. Icon contract tests: 22 passed. Controlled forms, status, navigation/feedback primitives and a production `RecordTable` are covered by the front-ui suite; Dialog, Popover, Menu and Tabs now share portal, focus, dismissal and keyboard contracts, with browser evidence in `parity/overlays/`. The gallery has browser-verified sorting, selection, row activation and custom cells. The email/password auth flow is compared against the live reference. Exact component and page parity remains open; static icon-catalog WASM size is tracked in `PERFORMANCE.md`. |
| Application shell, navigation, command menu | **part** | 5 | U3 router, drawer/header, theme and session persistence landed; the command menu uses global Search with keyboard selection and stale-response guards; contextual command sections and exact side-panel motion remain |
| Document shell, PWA assets, mount node | **done** | 5 | `crates/front-app/index.html` carries the reference head nodes in reference order with Nudge branding, `crates/front-app/assets/manifest.json` plus the generated icon set in `crates/front-app/assets/icons/` serve 200, and `crates/front-app/src/main.rs:25` mounts into the shell's `div#root` the way the reference React root does. Measured by `tools/parity-compare.py` (`shell head contract` and `/manifest.json asset contract` cases, 0 differences) and by reading the live DOM of :3000 against :3001 |
| Runtime document title and favicon | **done** | 5 | `crates/front-app/src/head.rs`, `crates/front-core/src/page_title.rs` and `crates/front-core/src/favicon.rs` dynamically set `document.title` and track the workspace favicon with default fallbacks; verified with 55 front-app tests and `tools/ui-parity-titles.mjs` |
| Record table: virtualised, drag and drop, groups, aggregates | **part** | 5 | U4a/U4b loads live object/view metadata; index columns, composite/relation display, search/sort, create/edit fields and 240-slot virtualization are metadata-driven. Named views (`viewFilters`/`viewSorts` metadata roots, upstream operand and direction enums, nested composite and relation filter shapes) and a typed filter builder (`crates/front-app/src/record_filters.rs`, `crates/front-app/src/view_query.rs`) are implemented and reach the query runner as upstream predicates; drag/drop, groups and aggregates remain |
| Record kanban board | **part** | 5 | U4b grouping and view dispatch landed; upstream drag/drop and live visual parity remain |
| Record calendar and list views | **part** | 5 | U4b month/week/calendar layouts and list dispatch landed; live behavior and exact UI parity remain |
| Record show page and per type field display and input | **part** | 5 | U4a record route and live show page landed; U4b adds Person name/email/job-title editing and company relation selection while preserving identity and timestamps; per-type editors for other objects remain |
| Views, filters, sorts, group by | **part** | 5 | server filters, sorting and List/Kanban/Calendar dispatch exist; `crates/front-app/src/record_order.rs` now builds the `orderBy` payload from field metadata type the way `packages/twenty-shared/src/utils/sort/getOrderByForFieldMetadataType.ts:30-93` does (FULL_NAME pair, ADDRESS sub-field resolution, CURRENCY `amountMicros`, ACTOR/LINKS/EMAILS/PHONES leaves, scalar fallback) and `getOrderByForRelationField.ts:1-27` for relation wrap plus `<name>Id` fallback. Two divergences remain: the label identifier is resolved by a field literally named `name` (`record_order.rs:184`) instead of the object's `labelIdentifierFieldMetadataId`, because `crates/front-core/src/projection.rs:7` carries neither that id nor per-field ids; and the position tiebreaker omits the upstream `!isRemote` condition (`turnSortsIntoOrderBy.ts:70-71`), which the current reference database cannot show — every `core."objectMetadata"` row has `"isRemote" = false` (measured: 1288 POSITION-bearing object rows, 0 with `isRemote` true). Named views, groups, view options and exact upstream behavior remain |
| Side panel (57 kinds) | **part** | 5 | record-details panel and Escape/focus behavior exist; routed 57-kind content, resizing, navigation stack and exact motion remain |
| Settings pages | todo | 5 | 86k LOC upstream |
| Auth and onboarding screens | **part** | 5 | U3/U4a workspace Email → Password flow matches the captured reference DOM/layout; full browser verification awaits the Qoder connector runtime |
| Dashboards and page layouts | todo | 5 | |
| Spreadsheet import | todo | 6 | |
| AI chat | todo | 7 | |
| Marketplace, applications, front components | todo | 7 | |
| Desktop shell (Tauri) | todo | 5 | |

## E. Automations and integrations

| Feature | Status | Wave | Notes |
|---|---|---|---|
| Job queue | **part** | 7 | 29 queues upstream; a Rust native queue replaces BullMQ (ADR-007). In flight on `feature/job-queue` (worktree `.worktrees/job-queue`, uncommitted as of 2026-12-02): `crates/server/src/queue/` (`mod.rs`, `job.rs`, `store.rs`, `worker.rs`, `registry.rs`, `backoff.rs`, `error.rs`, `tests.rs`), migration `rust/crates/server/migrations/core/20260101000400_core_queue_job.sql` and `mod queue;` at `crates/server/src/main.rs:10`. Nothing merged and no gate run on it yet, so no parity statement; the lane still owes the per-queue registry against upstream's 29 queues and the `queue.job-changed` emitter call site. |
| Workflow engine: 23 action types, 4 trigger kinds | **part** | 7 | 35k LOC upstream. The run surface is on main: `6464d093` landed the enum, the 2,295-line settings-shape table, the run machine and the variable grammar under `crates/server/src/workflow/`, and `feature/workflow-actions` `7d111feb` (pushed, `main` `f06c4ab4` merged as `c42b6fea`) adds `LiveStepRunner`, `ProgressWriter` and the queue consumer, so a claimed run job advances steps. Measured 2026-12-03 on that branch: 14 of the reference's 23 `WorkflowActionType` members reach a runner (`crates/server/src/workflow/actions/live.rs:624-638`), 9 fall to the unsupported arm — CODE, LOGIC_FUNCTION, MCP_TOOL, SEND_CHAT_MESSAGE, CREATE_CALENDAR_EVENT, PICK_RECORD, AI_AGENT, CLASSIFY, WAIT_FOR_EVENT (`crates/server/src/workflow/actions/exec.rs:1162`). Of the 4 trigger kinds only DATABASE_EVENT can open a run (`workflow/repository.rs:114`); MANUAL and CRON parse (`workflow/trigger.rs:127-130`) with nothing raising them, and the webhook route answers 404 (`routes/provider_webhooks.rs:121-128`). `exec.rs`, `live.rs` and `executor.rs` contain no tests. Legs measured on that tree: `cargo fmt --all --check` 0, `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` 0, `cargo test -j 2 -p nudge-server --bins -- workflow` 200 passed / 0 failed / 0 ignored (1,628 filtered out), `-- discovery` 15 passed / 0 failed; the canonical harness leg is owed by the batch owner. No parity claim: the reference database is read-only and no two-sided step-result capture exists — `rust/parity/workflow/` holds the reference schema and census legs only. See the workflow executor census bullet above for the anchors. |
| Variable resolution (Handlebars compatible) | todo | 7 | must be ported literally |
| Event system and the transactional outbox | **part** | 7 | Measured against 2.61.0: the engine registers 17 `@OnEvent` handlers in 5 files. Per-handler verdict, corrected by the `event-outbox` lane on 2026-12-02 — **3** `metadata.<name>.<type>` handlers (`metadata-events-to-db.listener.ts:26,33,40`): decision logic ported in `crates/server/src/events/` (`gate.rs` broadcast resolution: permission-flag gate, recipient lists, gated property picking, morph-relation head collapse; `acl.rs` role→flag grants) and **reached from production** at `metadata/api/events.rs:204` (`publish_metadata` + `spawn_metadata_event_delivery`), so the earlier "no callers" reading was wrong; an SSE endpoint also exists (`metadata/api.rs::event_subscription_response`). **7** in `access-group-sync.listener.ts` — that file is `/* @license Enterprise */` at line 1 and the two services it imports are also [ENT], so they are deliberately out of the Apache-shaped port surface. **1** `queue.job-changed` (`queue-job-event.listener.ts:25`): still genuinely dead — `publish_queue_job` has no call site because the queue that carries `QUEUE_JOB_CHANGED_EVENT` is unported (row above). **3** workspace lifecycle (`webhook-subscription-workspace-activation.listener.ts:27,34,41`): the port never raises `workspace.suspended`, `workspace.softDeleted` or `workspace.reactivated`. **3** `metadata.role.*` (`agent-chat-channel-role-access.listener.ts:32,37,42`): blocked by a shape gap — upstream carries `properties.diff` on `updated` (`metadata-event.type.ts`) while the port builds only `{before, after}` (`events/gate.rs:44`), so the predicate `'canAccessAllAgentChatChannels' in properties.diff` has nothing to read; adding `diff` and `updatedFields` to the metadata event is the prerequisite. The transactional outbox is now on the main line (`b20e184c`, merged in this batch): `crates/server/src/events/outbox.rs` (732 lines) plus migration `rust/crates/server/migrations/core/20260101000400_core_database_event.sql`, the `query/entry/record_events.rs` emitter boundary and the `query/runner/mutation.rs` wiring, so a record mutation writes its event row in the same transaction as the row change. Lane-measured, 2026-12-02: `cargo fmt --all --check` clean, `cargo check -j 2 -p nudge-server --bins` clean, `cargo test -p nudge-server --bins -- events::` 68 passed / 0 failed on the lane database `nudge_lane_outbox` with Redis DB 7. No capture was taken, so nothing here is a parity claim. Open, in order: (a) the create path — `create_many_with_event_snapshots` reads its after-image *after* commit, so a bulk create is not covered by the transaction; (b) the `metadata.<name>.<type>` raise from `workspace_migrations/runner.rs`; (c) a DB round-trip test mutation → outbox row → SSE frame, which is what proves the new migration actually applies; (d) `publish_queue_job` and the per-node Redis event bus; (e) the field-metadata and navigation-menu-item enrichment and the `updatedCollectionHash` workspace-cache read; (f) workflow database-event trigger matching (`computeTriggerEventNamesMatchingEvent`, `filterEventsMatchingDatabaseEventTrigger`, `database-event-trigger-condition.service`). |
| Email sending over SMTP, with the upstream templates | **part** | 6 | `crates/server/src/email/` (config, sender, smtp, templates, service) is on the main line. 14 of the 17 `twenty-emails` templates are ported as fixture skeletons (`BillingSubscriptionRenewing`, `BillingTrialConverting`, `BillingTrialEnding` remain) and cover 21 canonical variant/argument pairs. Byte parity is measured, not assumed: `tools/email-template-parity.cjs` renders every variant through the reference container's own built `twenty-emails` package (`docker cp tools/email-template-parity.cjs twenty-ref:/tmp/ && docker exec twenty-ref TZ=UTC node /tmp/email-template-parity.cjs`) and prints `key/html-sha256/text-sha256`; all 42 of those hashes are the `golden_hashes()` table in `templates.rs`, and `canonical_renders_match_upstream_sha256` checks every row (it used to assert inside the loop and stop at row 1, so 20 variants were unvalidated). Two real divergences came out of that measurement and are fixed: the verification plain-text body carried the HTML-escaped link (`&amp;` in `toPlainText` output), and the retry backoff grew with jitter instead of shrinking — `backoff_delay_millis` now mirrors BullMQ's compiled formula (`/app/node_modules/bullmq/dist/cjs/classes/backoffs.js`), so a delay lands in `[base/2, base]`. Two deviations are deliberate and measured: 11 of the 17 templates are sent through `renderEmail(..., { pretty: true })` upstream, and Nudge sends the un-beautified markup instead (the reference image's own pre-beautify bytes — content equal modulo whitespace and the beautifier's attribute lower-casing, ~35% smaller on the wire; the beautifier reflows text nodes at a print width, so a static fixture cannot reproduce its output for arbitrary input); and `locale` only reaches the `lang` attribute — `en`/`fr`/`ar` all render the source English strings in the v2.61.0 image, so the English fixtures hold for every locale. All four transactional flows enqueue real sends: `auth/account_tokens.rs:822` (verification, issued by `issue_verification_email`, whose template locale now comes from `core.user.locale`; sign-up reaches the same helper through `send_verification_email_if_required` at `auth/service.rs:296`), `:1085` (reset, whose `duration` comes from `format_duration_long`, mirroring `ms` 2.1.3 `fmtLong`/`plural` — one largest unit, `Math.round`, plural only at `abs >= n * 1.5`, bare `999 ms` below a second — checked against the reference image's own `ms` output), `:1271` (password changed) and `:1552` (invitation, the one flow whose `From:` header differs: `build_invitation_from_header` composes `<sender first last> (via Nudge) <EMAIL_FROM_ADDRESS>` the way `workspace-invitation.service.ts:406` does upstream, so `deliver_with_from` / `queue_transactional_email_with_from` carry an explicit from). The auth handlers stopped logging the verification, reset and invitation links; with `EMAIL_DRIVER=LOGGER` the body still reaches the console through the driver, which is where a developer reads it. `email/service.rs::an_invitation_over_smtp_carries_the_sender_from_header` exercises queue → send → build → SMTP session against a local fake server and asserts `MAIL FROM`, `RCPT TO`, the sender `From:` header, the subject and the quoted-printable-encoded link. A live round trip through the running server is driven by `tools/email-flow-e2e.py` against `tools/smtp-sink.py` (a threaded SMTP listener on `127.0.0.1:2525`, frames appended to `SMTP_SINK_LOG`): HTTP → handler → template → SMTP wire, then each captured frame is split on the MIME boundary, QP-decoded, and its token re-hashed against the non-revoked `core."appToken"` row. With `EMAIL_VERIFICATION_REQUIRED=1` it asserts sign-up leaves `isEmailVerified` false (the 2.61.0 column default, `sign-in-up.service.js:84`), queues the verification mail, and makes `/auth/login-token` answer `403 EMAIL_NOT_VERIFIED` before any login token is issued (`auth/service.rs:374`, same position as `checkIsEmailVerified` in `auth.service.js:204`, after the password assertion), while `/auth/verify-email` with the emailed token flips the flag; with the flag off it asserts resend answers `400 EMAIL_VERIFICATION_NOT_REQUIRED` and sign-up queues nothing. Both runs also cover the reset link (subject, the `valid for the next 5 minutes` copy, token hash), `passwordHash` rotation, the password-changed mail, single-use plus replay rejection on `PASSWORD_RESET_TOKEN`, login with the new password, the invitation sender `From:` header, and the absence of any emailed token in the server log. Still open: the three billing templates; the brand strings, where Nudge keeps `Welcome to Nudge: Please Confirm Your Email`, `(via Nudge)` and `Join your team on Nudge` against upstream `... Twenty ...` (`workspace-invitation.service.ts:401`, `email-verification.service.ts:100`) — a product decision, not a port defect; durability, since upstream queues to BullMQ `email-queue` (`message-queue.constants.ts:12`) while Nudge spawns the task in-process, so a crash between enqueue and delivery drops the mail; and the workspace logo, which `logoFileId`-based signing never reaches in the Nudge schema, so invitations render the name-only variant |
| Outbound webhooks with the HMAC signature | **part** | 6 | `crates/server/src/webhook/` is on the main line: `install_webhook_dispatcher` runs from `main.rs:43` (sharing the metadata and permission caches) and `events/registry.rs:382` spawns record-event batches through it. Record batches are filtered per webhook role before enqueue, mirroring `CallWebhookJobsJob` (`webhook/service.rs:233-279`, `webhook/dispatch.rs:435-512`): role comes from `core."roleTarget"`, one readable/masked set is computed per distinct role, a webhook without a role or without resolved permissions gets nothing, and the queue only receives readable events. The token is still taken per claim (`webhook/service.rs:376-398`) instead of slicing the batch at the queue boundary as `webhook-rate-limit.service.ts:34-49` does, which defers an over-budget event rather than dropping it; see the rate-limit admission bullet in `KNOWN_ISSUES.md`. Byte-for-byte signature and payload parity against the reference container is still unmeasured (open task: live delivery into a local sink) |
| File storage: local disk and S3 | **part** | 6 | signed local core-picture/files-field download supports workspace/folder binding, expiry policy, safe paths, MIME, cache and ranges, and the upload side is verified end to end: `createFileUpload` returns the upstream `FileUploadTarget`, the signed `PUT /file-upload/{id}` accepts the bytes and `completeFileUpload` returns the signed file URL; the remaining work on the upload lane runs on `worktree-agent-general-purpose-d8d950a3` against `packages/twenty-server/src/engine/file-storage/` and `file-upload/` — `grep -rn upload crates/server/src` was empty before it started. S3, remote files and Files ownership guards remain |
| Messaging sync: Gmail, Microsoft, IMAP | todo | 7 | |
| Calendar sync: Google, Microsoft, CalDAV | todo | 7 | |
| Contact auto creation and participant matching | todo | 7 | |
| Timeline activities | todo | 6 | |
| AI agents, chat and tools | **part** | 7 | Contract measured 48/48 (args 100%, DTO 47/48); every root was a StubRoot; `chatThread` behaviour shipped on the lane branch, live two-sided proof blocked by the reference AI entitlement — see `### AI agents, chat and tools (2026-12-02)` |
| MCP server | todo | 7 | |
| Logic functions and the app runtime | todo | 7 | needs a JavaScript runtime in Rust |

### AI agents, chat and tools (2026-12-02)

Measured with `rust/tools/ai-agent-parity.py` (reuses the `api-surface-diff.py`
two-sided machinery: authenticated reference `/metadata` introspection of the
v2.61.0 `@MetadataResolver` AI roots + the port's Rust registries + a live
acceptance probe of the running port). Artifacts: `rust/parity/ai/upstream-contract-2026-12-02.json`
(49 ops with reference arg/DTO shapes and upstream `file:line`) and
`rust/parity/ai/port-surface-2026-12-02.json`. Reference traffic was introspection
and arg-less read probes only — no mutations, no writes.

Counts (`port-surface.counts`, 48 `/metadata` AI ops considered):
`referenceDeclared 48/48`, `portDeclared 48/48`, `argsExact 48/48`,
`dtoFieldsExact 47/48`. So the port's `/metadata` AI **contract** is complete —
every root, argument name/type/default and DTO field the reference declares is
declared identically. That is shape, not behaviour.

Behaviour was **zero**: all 48 roots fall through to the `StubRoot` arm at
`metadata/api/handlers.rs:253` (`name if stub_root(name).is_some() => stub_root(ctx)`)
and return `stub_root_value(return_type)` (empty/null/default) — `service.rs:9878`
`STUB_ROOTS`. A grep of `handlers.rs`/`menus.rs`/`events.rs`/`views.rs` for any real
dispatch arm on the AI op names returns nothing. The live read probes confirm it:
of 19 arg-less Query ops probed as `{ op { __typename } }`, 13 "resolve" on the port
only as null stubs, and just **3** resolve on the reference with the parity
credential — the rest answer `FORBIDDEN` because the AI roots are gated on
`PermissionFlagType.AI` (`ai-chat-usage.resolver.ts:32`, `ai-workspace-stats.resolver.ts:27`),
an entitlement the read-only parity workspace credential does not carry.

This lane ships real behaviour for **one** root, `chatThread`
(`agent-chat.resolver.ts:86`, returns the `AgentChatThread` DTO):
`crates/server/src/ai/thread.rs::chat_thread` reads the port's own
`"{schema}"."agentChatThread"` (columns at `standard_objects/definitions.rs:835`)
under an owner-or-participant predicate joined through
`agentChatThreadParticipant` (`:1136`), and `chat_thread_json` maps the 13 DTO
fields, converting the `NUMERIC` credit columns to display credits via
`ai/credits.rs::to_display_credits` (`internal / 1_000_000`, mirroring
`core-modules/usage/utils/to-display-credits.util.ts:4` and
`InternalCreditsPerDisplayCredit.ts:1`). Wired through
`rust/parity/ai/registration-patch.txt` (`main.rs` `mod ai;` + a `handlers.rs`
arm ahead of the stub fall-through). Verified: `cargo check -p nudge-server --bins`
green; the pure mapper is unit-tested (`dto_reports_credits_in_display_units`
asserts `1_500_000 → 1.5`, `dto_keeps_nullable_fields_null`, `dto_tags_the_agent_chat_thread_typename`,
`numeric_text_parses_through_float_scale`). **Not live-verified two-sided**: the
reference `FORBIDDEN`s the read, and `:3000` runs main's build (the lane must not
restart it), so the new wiring is proven to compile and the mapping proven by unit
test, but no reference value sits next to a port value — the behaviour row stays open.

Open rows (all still declared-stub, with the blocking reason):
- `chatThread` access predicate: the reference runs
  `assertOperationAllowedForCallerOrThrow` over the record-permission grant model
  (`agent-chat-sharing.service.ts:167,173`); the port approximates with
  owner-or-participant. Full grant model open.
- Agent **runtime** roots — `sendChatMessage`, `retryChatMessage`,
  `stopAgentChatStream`, `createChatThread`, `openDirectMessage`, `runAgent`,
  `generate`, `stopGenerate`, `answerToolCall` (core `/graphql`,
  `tool-call-answer.resolver.ts:60`), `onAgentChatEvent` subscription: need the
  LangGraph agent loop, LLM providers, Redis stream publishing and billing/credit
  deduction, none of which exist on the port; the reference is READ-ONLY and these
  persist, so no two-sided capture is possible.
- **Entitlement-blocked reads** — the 11 `agentChatChannel*` ops, `agentChat*`
  inbox/reaction/participant/history ops (`chatMessages`,
  `chatStreamCatchupChunks`), `aiChatUsage`, `aiChatUserCreditsUsage`,
  `findWorkspaceAiStats`, `getAiSystemPromptPreview`, `startWorkspaceSetupChat`:
  the reference `FORBIDDEN`s them for the parity credential, so the contract is
  captured but behaviour is unprovable here.
- **Tool provider** — `getToolIndex`, `getToolInputSchema`
  (`tool-index.resolver.ts:70,89`): dominated by workspace-data-derived
  `DATABASE_CRUD` tools (measured `getToolIndex` = 394 tools, ~303 derived from
  rows), i.e. data-dependent rather than a fixed contract; not implemented.
- `DTO 47/48`: one return type's field set diverges (recorded per-row in the
  port-surface artifact).

Owner: ai-agents lane produced the instrument, artifacts, `src/ai/` module and
`registration-patch.txt`; main integration applies the patch and runs the gate.

### AI runtime roots and the grant model (2026-12-03)

Lane `feature/ai-runtime` (branched from `main` at `1b7acb6f`). The lane's first
commit, `16786b8b` "Capture the live reference AI wire contract and the 22-case
read-only runtime probe battery", is already on `main` (it is the merge-base), so
13 commits `b5ebcd4b`→`a81bac77` were pending integration; they are merged on
`main` as `b50ad379` (+20,734 lines, 14 `src/ai/**` modules). The merged tree
loses no `main` file — the two-dot `git diff main feature/ai-runtime` shows
~38,881 deletions only because the merge-base predates those files, which the
`git merge-tree` file-set comparison disproves. `metadata/api.rs` was resolved as
a union (both the pre-existing methods test and the lane's subscription-framing
test retained). fmt rc=0 and clippy rc=0 measured on the merged tree; the harness
leg is held for the single batch-K gate.
`git diff --name-only main...HEAD` touches only
`rust/crates/server/src/ai/**` (14 files), `rust/parity/ai/**` (9 files: the four
upstream contract digests, the answer probes, the instrument re-run artifacts and
the handover patch), `rust/FEATURE-PARITY.md` (this section, append-only) and
`rust/crates/server/src/metadata/api.rs` — the last one is outside the owned
paths and is recorded as a deviation below. `metadata/api/handlers.rs`,
`main.rs`, `query/**`, `workflow/**`, `routes/**`, `front-**` and
`UI_PARITY.md` are untouched (`grep -E` over that file list answers 0).

Reference pins are `packages/twenty-server/src/engine/metadata-modules/ai/…`
lines captured by `rust/tools/ai-agent-parity.py` into
`rust/parity/ai/upstream-contract-2026-12-03.json`; port pins are this branch.

| root | plane | port | reference | verdict |
|---|---|---|---|---|
| `chatThread` | Query `/metadata` | `ai/thread.rs:172` | `ai-chat/resolvers/agent-chat.resolver.ts:86` | **CLOSED** |
| `createChatThread` | Mutation `/metadata` | `ai/chat.rs:502`, routed by `metadata/api/handlers.rs:254` | `agent-chat.resolver.ts:114` | **OPEN — reachable over `/metadata` since #196, behaviour one-sided** (port answers `NOT_FOUND`/`Thread not found`; the reference's entitlement gate answers `FORBIDDEN`, so no two-sided pair) |
| `openDirectMessage` | Mutation `/metadata` | `ai/chat.rs:517`, routed by `metadata/api/handlers.rs:255` | `agent-chat.resolver.ts:100` | **OPEN — reachable over `/metadata` since #196, behaviour one-sided** (same gate) |
| `sendChatMessage` | Mutation `/metadata` | `ai/chat.rs:1122`, routed by `metadata/api/handlers.rs:256` | `agent-chat.resolver.ts:128` | **OPEN — reachable over `/metadata` since #196, behaviour one-sided** (same gate) |
| `retryChatMessage` | Mutation `/metadata` | `ai/chat.rs:1528`, routed by `metadata/api/handlers.rs:257` | `agent-chat.resolver.ts:205` | **OPEN — reachable over `/metadata` since #196, behaviour one-sided** (same gate) |
| `stopAgentChatStream` | Mutation `/metadata` | `ai/chat.rs:1567`, routed by `metadata/api/handlers.rs:258` | `agent-chat.resolver.ts:244` | **OPEN — reachable over `/metadata` since #196, behaviour one-sided** (same gate) |
| `runAgent` | Mutation `/metadata` | `ai/agent_run.rs:851`, routed by `metadata/api/handlers.rs:259` | `ai-agent-execution/resolvers/agent-run.resolver.ts:64` | **OPEN — input-object leg two-sided** (`GRAPHQL_VALIDATION_FAILED` byte-identical for `input: {}`; the handler leg `BAD_USER_INPUT` is port-only, the reference is not written to) |
| `generate` | Mutation `/metadata` | `ai/agent_run.rs:969`, routed by `metadata/api/handlers.rs:260` | `agent-run.resolver.ts:86` | **OPEN — input-object leg two-sided** (same shape as `runAgent`) |
| `stopGenerate` | Mutation `/metadata` | `ai/agent_run.rs:1080`, routed by `metadata/api/handlers.rs:261` | `agent-run.resolver.ts:108` | **OPEN — input-object leg two-sided** (same shape; the handler leg answers `GRAPHQL_VALIDATION_FAILED`/`runId must be a valid UUID` port-only) |
| `onAgentChatEvent` | Subscription `/metadata` SSE | `ai/subscription.rs:488`, transport `metadata/api.rs:297` | `ai-chat/resolvers/agent-chat-subscription.resolver.ts:67` | **CLOSED** |
| `answerToolCall` | Mutation core `/graphql` | `ai/answer.rs:548`, routed by `query/entry/graphql.rs:3677` | `ai-tool-call-answer/resolvers/tool-call-answer.resolver.ts:31,60` | **OPEN — root reachable, behaviour one-sided**: served through `CORE_ROOT_FIELDS` (`query/entry/graphql.rs:3584`) with no SDL row, so the reference's hidden-from-introspection shape holds by construction; no two-sided success pair because the port token carries no `workspaceMemberId` (refusal pinned in-process). |

The eight unreachable mutation rows are one routing gap, not eight missing
resolvers. `metadata/api/handlers.rs:253` sends only the `chatThread` query to
`crate::ai::dispatch`, and `:254` matches every name listed in `STUB_ROOTS`
(`metadata/api/service.rs:10755`, all eight mutations present) before the
fall-through can reach the AI arms that `ai/mod.rs:23-32` already declares. So
`/metadata` answers the stub shape — a live `sendChatMessage` returns
`{"data":{"sendChatMessage":{"__typename":"SendChatMessageResult"}}}` instead of
running `ai/chat.rs:1122`. `chatThread` and `onAgentChatEvent` are the two roots
with a real leg: the query arm above, and `metadata/api.rs:379` →
`subscription::open_stream` (`:903`) for the SSE. The remaining nine names
(`registration-patch-2.txt`, plus the core-plane seam for `answerToolCall`) are
tracked as one task: #196, owned by the lane that holds `handlers.rs` and
`service.rs` in this batch.

**#196 changed the routing, not the resolvers.** A single arm
(`metadata/api/handlers.rs:254-262`, guarded `if !ctx.is_query`) now forwards the five chat
mutations and the three agent mutations to `crate::ai::dispatch`, above the `stub_root` match at
`:266`. No `STUB_ROOTS` row was removed — `stub_root` is also what `metadata/api.rs:272` and
`operation_kind::root_kind` use to decide the root exists on this plane, so deleting a row would
drop the root rather than re-route it. The eight before/after bodies, the eight control rows that
must not move, and the reproduction commands are in
`rust/parity/ai/routing-2026-12-03.md` (capture `rust/parity/ai/routing-2026-12-03.json`,
instrument `rust/parity/ai/probe-routing-2026-12-03.py`). In-process pins are the four db_tests at
`metadata/api/service.rs:8052`, `:8115`, `:8172`, `:8212`; the first two go red with the arm
removed. The remaining open half of these rows is behaviour, which needs a reference workspace
whose role carries the AI flag.

**The `#203` seam landed on main's shape, not the lane's.** `feature/core-workflows` registered
`answerToolCall` by appending an SDL row plus the `AnswerToolCallInput`/`AnswerToolCallResult`
type bodies in `query/entry/schema.rs` and pruning them out of the specs; main serves the same root
from `CORE_ROOT_FIELDS` (`query/entry/graphql.rs:3584`) with the dispatch arm at `:3677-3687` and
registers nothing in the SDL, which is what keeps it absent from `schema_type_specs`. The merge kept
main's `graphql.rs` and `schema.rs`: the branch's SDL row would have put `answerToolCall` back into
the introspected Mutation, which main's pin at `:10695` asserts against. Pins now on main:
`the_core_root_catalog_matches_the_roots_the_handler_serves` (`:10658`, `core_root_field("answerToolCall")`
at `:10673`), the introspection-hiding test at `:10695`, and the behaviour db_test
`answer_tool_call_mutations_reach_the_ai_resolver_on_the_core_plane` (`:5856`), which drives parsed
literal and variable documents and pins `NOT_FOUND` + `subCode: TOOL_CALL_NOT_FOUND` + the message,
the query-kind rejection `Cannot query field "answerToolCall" on type "Query".`, the member-less
refusal `THREAD_NOT_FOUND`, and 0 rows in `agentMessage`. Non-vacuity: removing the arm
(`bash rust/parity/core-workflows/flip-203.sh`) turns the test red at `:5911` with
`GRAPHQL_VALIDATION_FAILED` where the assertion expects `NOT_FOUND`. Live capture pair for the
refusal shapes: `rust/parity/ai/answer-core-2026-12-03.md` with
`2026-12-03-{reference,port-before,port-after,metadata-refusal}` JSON and
`rust/parity/ai/probe-answer-core.py`.

**Evidence ceiling on the AI plane (two open rows).** First, `rust/parity/ai/`
contains no DOM capture at all (a `find` for png/html in that directory answers
empty), so the two CLOSED rows above are wire-level closures: the chat/run/answer
roots are source-pinned plus harness-DB assertions, and no AI chat surface has a
reference-vs-port DOM, computed-style or pixel pair. The only AI wire+DOM pair in
the repo is the settings AI leaf (`rust/parity/settings/leaf/*-settings-ai.*`,
merged by the settings lane, plus `mcpServers` in
`rust/parity/settings/server-data/aiport-settings-ai.json`). Second, the port
runs a turn inline at `ai/step_loop.rs:488` while the reference enqueues a stream
job, so the timing/queueing behaviour of a run is not yet compared. Both rows stay
OPEN until a two-sided browser capture exists; the entitlement gate on `:3001`
(3 of 48 AI roots resolve) limits what a live diff can prove about the others.

**The grant model replaced the owner-or-participant approximation.**
`ai/access.rs::thread_grant_verdict` is the reference's
`assertOperationAllowedForCallerOrThrow` (`ai-chat/services/agent-chat-sharing.service.ts:167,173`):
the role leg (the caller's role must carry `PermissionFlagType.AI`, and private
threads drop out unless the caller owns the share) unioned with the share leg
(`recordShare` levels read per operation), and a missing grant is laundered into
`THREAD_NOT_FOUND`/`NOT_FOUND` because the reference's exception mapper sends
that code down the `NotFoundError` leg
(`ai/utils/ai-graphql-api-exception-handler.util.ts:25`). It reuses the port's
existing permissions engine (`crates/server/src/permissions`) and the
`recordShare` table; no new predicate was introduced. Proofs:
`access.rs:691` (flag leg + private-thread skip), `access.rs:778` (a record share
reaches a thread the role cannot see), `access.rs:864` (an owner of a private
thread still needs the OWNER share), `thread.rs:492` (a READ share answers the
query root while a NONE level is refused with all three share rows present —
this is the assertion that goes red if the code reverts to owner-or-participant),
`chat.rs:2720` (no AI flag → laundered before any row lands), `chat.rs:3354`
(READ+WRITE share on a foreign thread answers a send), `subscription.rs:1045` and
`subscription.rs:1120` (channel visibility, application tokens never read a
thread by id).

**The roots are real paths, not echo stubs.** The step loop is
`ai/step_loop.rs:291` `Loop` / `:488` `run` (multi-step, tool calls, pause on a
pending `ask_questions` output, settle in `ai/turns.rs`). The provider is a trait
object from `ai/llm.rs:665` `provider_from_env` — the HTTP driver is the
production shape, the offline mock driver is only what the env-less test path
selects; model resolution honours the `workspace-default-model` auto-select
sentinel (`ai/llm.rs:718`, filtered at `:728`). Redis stream state is
`ai/stream.rs`: `publish_event` `:128`, `publish` `:143`, claim `:242`,
claim-where-pending `:270`, release `:290`, cancel `:212`, keyed/channels and TTLs
pinned to the reference (`STREAM_CHUNKS_TTL_SECONDS` `:11`,
`CLAIM_TTL_SECONDS` `:12`, `RUNNING_TTL_SECONDS` `:13`). Credit deduction runs
per step: `ai/credits.rs:899` `decrement_and_check_available_credits` called from
`ai/step_loop.rs:520`, with thread totals written by `ai/turns.rs:514`
`record_turn_usage` and display conversion at `ai/credits.rs:305`. The stop
channel mirrors `ai-chat/services/agent-run-stop.service.ts:39-45` exactly —
`agent-run-stop-request:{workspaceId}:{channelId}` set to `'1'` with
`STOP_REQUEST_TTL_SECONDS = 3600` (`:6`) plus a `stop` publish, port side
`ai/agent_run.rs:466/:474/:501` and `ai/step_loop.rs:13,15`; the settled wording
`"The run was stopped"` is pinned to
`ai-agent-execution/constants/agent-run-stopped-error.constant.ts:1`.

**Live harness probes (rows + envelope, not `is_err()`).** `chat.rs:2659` (dto
keys + the owner share row written), `chat.rs:2804` (a defined `channelId` that
does not exist answers `CHAT_CHANNEL_NOT_FOUND` **and** leaves the thread table
count unchanged), `chat.rs:2866` (a send with a reply completes the turn and
prices it against the thread totals), `chat.rs:2962` (a thread another stream
claims stays `QUEUED`), `chat.rs:3031`/`chat.rs:3056` (stop answers `true` when
nothing holds the thread; ends a held claim as a `cancelled` turn),
`chat.rs:3128`/`chat.rs:3170` (retry conflicts name `NO_FAILED_TURN_TO_RETRY` and
the live-stream case), `chat.rs:3235`/`chat.rs:3295` (both chat feature flags, and
create-once pair reuse), `answer.rs:1664` (two paused `ask_question` parts
answered through the root in order, against real part rows), `answer.rs:1846`
(thread claimed by a live stream → `CHAT_CHANNEL_BUSY`-class refusal),
`answer.rs:1928` (the root reads only the `input` object), `thread.rs:428` (14-key
DTO, credits in display units, timestamps as strings, stranger laundered),
`agent_run.rs:1848` (7-key `RunAgentResult`, thread totals 10/5 tokens, turn
`completed` with `endedAt` and `modelId`, assistant message id derived from the
run id, both message parts), `agent_run.rs:1958` (archived agent → `FORBIDDEN` +
`AGENT_IS_INACTIVE` + `"Agent {uid} is archived"` + extension key order + zero
rows landed), `agent_run.rs:2017` (`generate` without `runId` → raw usage, only a
turn row, thread/message tables untouched), `agent_run.rs:2075` (reused `runId` →
`INVALID_AGENT_INPUT` wording, earlier turn still `RUNNING`), `agent_run.rs:2137`
(stop marker value + TTL window, followed generate settles `cancelled` with
`"The run was stopped"` and 0/0 usage), `agent_run.rs:2229`
(`waitForCompletion: false`).

**Two product bugs the probes caught** (both fixed in `2e49f3f3`, both
revert-sensitive): a `runAgent` thread never received its usage/credit totals
because `step_loop` read the thread id off `ChatSink`, which is `None` on the run
path — `TurnSink` (`ai/step_loop.rs:285`) now carries `thread_id` and
`turns::record_turn_usage` writes the ledger; and `stopGenerate` left a followed
`generate` reporting success because the stop marker's `is_aborted` never reached
the `RunSpec` — `run_and_report_generate` (`ai/agent_run.rs:1050`) takes the
`Arc<AtomicBool>` and both call sites pass it.

**Deleted with their un-ported reference paths** (`5d27c99d`, the census that
removed `#![allow(dead_code)]` from `ai/access.rs`/`ai/errors.rs`): the channel-
leave builder (`ai.exception.ts:24`, mapper leg `ai-graphql-api-exception-handler.util.ts:39`),
the workspace-wide chat-upgrade gate (`ai.exception.ts:27`, `:49`), the
context-window overflow builder (`ai.exception.ts:18`, `:29`),
`RUN_AS_WORKSPACE_MEMBER_NOT_FOUND` (`ai.exception.ts:43`, `:25`) and both
data-policy refusals (`ai.exception.ts:53`, ForbiddenError leg `:62`), plus
`AGENT_IS_INACTIVE`-adjacent actor-context paths
(`ai-agent-execution/services/agent-actor-context.service.ts:181,195,244`), the
workspace-member id resolver
(`ai-chat/utils/resolve-agent-chat-message-workspace-member-id-or-throw.util.ts:26,36`),
the model-registry disabled path (`ai-models/services/ai-model-registry.service.ts:630,813`)
and the filter's passthrough leg (`filters/ai-api-exception.filter.ts:43`). Three
codes the port had were measured to have **no upstream counterpart at all**:
`grep -rn` for `TOOL_CALL_NOT_READY`, `ANSWER_REQUIRES_SIGNED_IN` and
`ANSWER_REQUIRES_ROLE` over `packages/twenty-server/src` returns 0 lines, so they
were port inventions (the reference raises `TOOL_CALL_NOT_FOUND` /
`TOOL_CALL_NOT_PENDING` / `THREAD_AWAITING_ANSWER` for those conditions) and are
gone.

**Deviations and open rows.**
1. `metadata/api.rs` (+136 lines, 0 deletions: the `onAgentChatEvent` arm in
   `execute_metadata_request`, `agent_chat_event_response`,
   `projected_subscription_payload`, `agent_chat_error_response` and one unit test
   pinning the projected frame) is outside `src/ai/**`. It is not in the forbidden
   list and the subscription cannot be served without an SSE arm, but it is a
   cross-ownership edit — flagged for the integrator; the arm is additive and
   self-contained.
2. The turn runs **inline** in the request (the reference enqueues a stream job);
   no queue/bullmq semantics, so a client disconnect mid-turn is not resumable
   beyond the catchup chunks.
3. no two-sided success pair for `answerToolCall`: the core-plane seam is registered
   (`query/entry/graphql.rs:3677`), but a port token carries no `workspaceMemberId`, so a live
   answer reaches `THREAD_NOT_FOUND` on this workspace and the resolver's success shape stays
   in-process only.
4. `runAgent` with `waitForCompletion: false` answers `RUNNING` after the port has
   already written its rows to `COMPLETED` — asserted as-is by
   `agent_run.rs:2229` so the divergence is visible, not hidden.
5. Provider breadth: one OpenAI-compatible HTTP driver, no per-vendor adapters, so
   vendor-specific tool-call encoding is unproven; the offline mock driver keeps
   the harness path deterministic.
6. Entitlement-blocked reads still cannot be captured two-sided: of the 19 arg-less
   `Query` roots, 13 "resolve" on the port and only **3** on the reference with the
   parity credential (`PermissionFlagType.AI`), so the gated behaviour stays unproven.
7. The 11 `agentChatChannel*` / inbox / reaction / history / usage / stats /
   tool-provider roots from the 2026-12-02 section remain declared-stub for the same
   entitlement reason and are out of scope for this lane.

**Re-measured instrument** (`python3 rust/tools/ai-agent-parity.py`, artifacts
`rust/parity/ai/upstream-contract-2026-12-03.json`,
`port-surface-2026-12-03.json`, `parity-rerun-2026-12-03.log`; reference traffic
introspection + arg-less reads only, nothing that persists):
`referenceDeclared 48/48`, `portDeclared 48/48`, `argsExact 48/48`,
`dtoFieldsExact 48/48`, `readOpsNoArg 19`, `readOpsResolveOnPort 13`,
`readOpsResolveOnReference 3`. Caveat recorded with the artifact: the instrument's
port leg probes the server on `:3000`, which is `/tmp/nudge-target-envelope/debug/nudge-server`
(a `main` build the lane must not restart), so those 48 rows measure main's
registered `/metadata` surface — the eight roots in the handover patch and the
core-plane `answerToolCall` arm are not reachable there. Their contract is pinned
by upstream source and by the harness tests above.

Gates run from `.worktrees/ai-runtime/rust` on the tree at `a81bac77` (Rust sources
identical to `2e49f3f3`; only the ledger and the patch note moved afterwards) with
`CARGO_TARGET_DIR=/tmp/nudge-ai-runtime-target`,
`NUDGE_TEST_DATABASE_URL=postgres://tonminh-mac@127.0.0.1:5444/nudge_ai_lane_test`,
`TEST_REDIS_URL=redis://127.0.0.1:6397/9`,
`TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15`:
`cargo fmt --all --check` rc=0;
`cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` rc=0;
`cargo test -j 2 -p nudge-server --bins -- ai:: --test-threads=1` → "193 passed;
0 failed; 0 ignored; 0 measured; 1641 filtered out; finished in 18.71s", rc=0
(`--bins`, not the brief's `--lib`: `nudge-server` has no lib target).
`git status --short` is empty and `rust/target` is left in place; no other
worktree was touched.

## F. Platform and operations

| Feature | Status | Wave | Notes |
|---|---|---|---|
| Postgres pool, schema per workspace, migrations | **done** | 1 | |
| Redis | **done** | 1 | |
| Health endpoint | **done** | 1 | |
| Docker compose for the stack | **done** | 1 | |
| Password authentication and token lifecycle | **done** | 2 | |
| Rate limiting and throttling | **part** | 6 | The global API rate limit is ported: `crates/server/src/api_rate_limit/` meters every `/graphql` and `/rest` request against the upstream Redis token bucket (`crates/server/src/throttler/`, the Lua script and key layout upstream uses in `core-modules/throttler/constants/try-consume-token-buckets-script.constant.ts:6` and `core-modules/throttler/constants/token-bucket-throttle-key-prefix.constant.ts:1`), with the api-key short and long windows upstream declares in `core-modules/usage-limit/constants/usage-limit-definitions.constant.ts:19` (`API_RATE_LIMITING_SHORT_TTL_IN_MS=1000`, `API_RATE_LIMITING_SHORT_LIMIT=100`, `API_RATE_LIMITING_LONG_TTL_IN_MS=60000`, `API_RATE_LIMITING_LONG_LIMIT=100`) and the cross-workspace application bucket (`APPLICATION_API_RATE_LIMITING_TTL_IN_MS=60000`, `APPLICATION_API_RATE_LIMITING_LIMIT=500`, `core-modules/twenty-config/config-variables.ts:1964,1973`), whose key scopes to the literal `server` tag and carries the application's `universalIdentifier` (`core-modules/usage-limit/utils/build-speed-bucket-key.util.ts:6`, `core-modules/usage-limit/utils/build-default-speed-bucket.util.ts:25`) resolved from `core.application` by the new `APPLICATION_ACCESS` principal (`core-modules/auth/strategies/jwt.auth.strategy.ts:347,511`), whose `applicationAuthorizationId` claim is checked against `core.applicationAuthorization` like upstream's `application-authorization.service.ts:207` (`is-application-token-covered-by-authorization.util.ts:6`), whose user-carrying tokens resolve the user context upstream resolves (`jwt.auth.strategy.ts:394-435`: `core."user"` + `core."userWorkspace"` with soft-deleted rows excluded and the workspace match, then the `workspaceMember` record of the workspace schema with soft-deleted rows excluded, failing with upstream's USER_NOT_FOUND and FORBIDDEN messages and filling `workspaceMemberId`, while a pending-creation workspace skips member resolution), whose own-name tokens record actor source APPLICATION with the application name and `{applicationId}` context like `build-created-by-from-application.util.ts` (`build-actor-metadata-from-auth-context.util.ts`, `build-workspace-auth-context-from-request.util.ts`), whose permission context maps an own-name application token to the Application principal carrying its single main role upstream-resolved by `resolveApplicationRoleId` (`engine/permissions/internal/principal/utils/resolve-application-role-id.util.ts`, `resolve-application-grant-role-id.util.ts`: oauth-only or missing `requestedRoleId` shapes, the workspace custom application returns `requestedRoleId`, otherwise the `core."roleTarget"` grant keyed by `targetApplicationId` with `requestedRoleId` as fallback) while user-carrying tokens keep the workspace-member principal with the roles bound to their membership plus the application's grant role as a limiting role (`get-permissions-principals-limiting-role-ids.util.ts:7-25`), with the member's main roles collapsing to the shared grant role when the member already holds it the way upstream's `actingMainPrincipal` does (`resolve-permissions-principals-with-roles.util.ts:343-348`), a limiting role added otherwise so a narrow oauth-only application cannot borrow broader grants, and a roleless member denied (:318-320), a pending-creation workspace grants no record permissions like upstream's `pendingActivationUser` principal, an `agentId`-only token is the acting agent with main roles read from the agent's roleTargets (all rows, no `isSystemSideEffect` filter, like the `userWorkspaceRoleMap` cache and `flatRoleTargetByAgentIdMaps`) and an empty agent denied (`resolve-permissions-principals-with-roles.util.ts:356-358`), while a user or api-key token carrying `agentId` keeps its principal and actor source with the agent's roles as limiting roles (`workspace-auth-context.type.ts:45-46`), an api-key actor persists source `API` with the key's name (`build-created-by-from-api-key.util.ts`), a malformed `applicationAuthorizationId` claim fails authentication instead of being dropped, a present but malformed UUID claim (`agentId`, `userId`, `userWorkspaceId`) fails with `INVALID_JWT_TOKEN_TYPE` instead of being dropped (`jwt.auth.strategy.ts:376-396`, `:515-517`), and a partial user-claim pair falls back to the application's own-name context, and whose requests stay unmetered while the token acts for a user (`core-modules/usage-limit/utils/get-application-universal-identifier.util.ts:7`). A refusal answers GraphQL with HTTP 200 and `errors[0].extensions` (`core-modules/usage-limit/utils/usage-limit-to-graphql-api-exception-handler.util.ts:25`) and REST with HTTP 429, the upstream body and the `Retry-After` / `X-RateLimit-*` headers (`core-modules/usage-limit/utils/build-rate-limit-response-headers.util.ts:3`); a Redis failure answers the surface with 503 `SERVICE_UNAVAILABLE` instead of upstream's fail-open degraded enforcement (`usage-limit-speed.service.ts:152`), and record webhook events are metered and dropped at enqueue against the `WEBHOOK_CALL_RATE_LIMITING_*` bucket like `call-webhook-jobs.job.ts:120-139` and `webhook-rate-limit.service.ts:34-49` rather than at worker delivery, so the worker delivers every queued job without a second admission. Not ported: the per-workspace `core.usageLimit` overrides and the quota and stock limit kinds, because the usage-limit entity belongs to the wave 7 usage-limit row, so the `isOverridable` long api-key window is always enforced at its default; the email, webhook, workflow and OAuth throttles upstream lists in `research/auth-permissions.md` §5.3 stay as they are |
| Usage limits and billing | todo | 7 | |
| Admin panel | todo | 7 | |
| Metrics and tracing beyond logs | todo | 7 | |
| Configuration stored in the database | todo | 7 | |
| Outbound HTTP SSRF guard | **part** | 6 | `crates/server/src/secure_http/` (2.5k lines, `7ef0094`) ports `packages/twenty-server/src/engine/core-modules/secure-http-client/`: the blocked range table (`utils/is-private-ip.util.ts:7-25`), the `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` hatch that keeps link-local closed on an allowlisted host (`utils/get-is-blocked-ip.util.ts:7-15`, `twenty-config/config-variables.ts:112`), the literal-host check and the post-resolution check upstream does per connection (`utils/create-ssrf-safe-agent.util.ts:23-29`, `:32-62`, applied at `:70-79`), the http/https-only protocol gate and the 5-redirect cap (`utils/create-ssrf-safe-axios-client.util.ts:16-17`, `:19-38`, `:63-66`), the 50 MB payload ceiling (`constants/outbound-http-default-max-payload-size-bytes.constant.ts:1`) and the phrasings the blocked-outcome classifier matches (`utils/describe-outbound-request-error.util.ts:21-23`, `utils/find-outbound-request-blocked-error.util.ts`). Wired now: OIDC discovery/JWKS/token/userinfo (`auth/sso/oidc.rs:175-176`; fetch sites `:195`, `:246`, `:619`, `:668`), Google (`auth/sso/google.rs:72-79`, `:120`) and Microsoft (`auth/sso/microsoft.rs:53-60`, `:101`) — each builds on `SecureHttpClient::shared()`, the equivalent of 2.61.0 handing openid-client a guarded agent (`sso/services/sso.service.ts:45`). Measured on :3010 against the shared database: issuer `http://127.0.0.1:3010` → 302 `Invalid issuer: Request to internal IP address 127.0.0.1 is not allowed.`; issuer `http://169.254.169.254` → `Request to internal IP address 169.254.169.254 is not allowed.`; issuer `http://localhost:3010` → `Connection to internal IP address ::1 is not allowed.` (a system-resolver answer, refused before dial); issuer `https://accounts.google.com` → discovery returned and the 302 carried the IdP authorization URL. The same rows against the :3001 reference stop at the billing gate (`Enterprise features are not enabled`), so no upstream message to diff until that gate is ported (row C). Still unguarded: webhook delivery — upstream wraps it at `metadata-modules/webhook/jobs/call-webhook.job.ts:103` and the port lives on `worktree-agent-general-purpose-852ccd26`; this tree has no delivery call site (`grep -rn targetUrl crates/server/src` only hits the `metadata/actions.rs:1159` fixture), so the runner call site is `SecureHttpClient::post(target_url).send_with_context(&OutboundRequestContext::new(workspace_id, Webhook))` with `is_blocked()` feeding the failed outcome. Also open: file/webimage URL ingest, IMAP/SMTP/CalDAV host pinning (upstream `getValidatedHost`, `secure-http-client.service.ts:289`, used at `modules/messaging/message-import-manager/drivers/imap/providers/imap-client.provider.ts:96`), application-package fetch, MCP and logic-function egress — those modules are `todo`. `OUTBOUND_HTTP_RESPECT_ENV_PROXY` defaults to `true` because 2.61.0 never opts out of env proxies in this module, so an operator-set `HTTPS_PROXY` moves the validated address from the target to the proxy (`utils/create-ssrf-safe-agent.util.ts:74-79` reads `options.host`) |

## What is left, in order

1. Channel-visibility field redaction is wired into `find_many`/`find_one` and reads as 2.61.0 does for `message`, `attachment` and `calendarEvent` (16 of 20 seeded read shapes match the oracle; the 4 remaining diffs are all `messageThread { messages { … } }`, where 2.61.0 answers nulls and Nudge answers the redacted list — `crates/server/src/query/visibility.rs:269`). Still open on that plane: `merge.rs:118`, `duplicates.rs:62` and `group_by` (unwired) all skip the redaction that 2.61.0 applies, the REST surface was only exercised through the shared runner, and `search.rs:39-50` keeps its own object list. Record-plane gaps measured on :3000 against reference :3001 with `tools/record-parity.py`: **0 gaps, 0 diffs** across all 37 captures and 13 scenarios (`findMany-first2`, `findOne`, `company-filter`, `orderBy-pagination`, `mutation-roundtrip`, `merge-many`, `error-bad-filter`, `rest-findMany`, `filter-operators`, `bad-cursor`, `reverse-relation`, `order-nulls-first`, `rest-detail`); `tools/access-group-parity.py` reports MATCH on a 2-record visible company set; `tools/metadata-parity.sh` reports PASS (ref=37/mine=37 objects, ref=636/mine=636 fields, ref=65/mine=65 options, ref=123/mine=123 indexes, ref=34/mine=34 search fields). Permission-table DDL is gated on `IS_PERMISSION_TABLES_ENABLED`, tool permission flags synchronized to upstream 12-flag set, and access-group treatment extended to all objects with RLS rules.
2. RLS criteria on the record plane: a non-default role that carries a read-criteria rule must be denied the collection read the way 2.61.0 denies it, while the all-records role must stay unfiltered — see [research/permissions.md](research/permissions.md) §2.11 for the measured pair and the harness.
3. Permissions P4–P5 follow-ups: read `IS_PERMISSION_TABLES_ENABLED` before the permission DDL, and give non-company objects the same access-group treatment when their rules exist.
4. Frontend exact parity: runtime `document.title` per route and the workspace-logo favicon (see the todo row in section D), production Dialog/Popover/Menu/Tabs contracts, record index/show surfaces, contextual command menu, routed side panel and settings leaves.
5. Merge queue awaiting independent verification: `d8d950a3` file upload (`b8ec30a`, WIP), `fa8b49bd` validation checkers (unwired, `crates/server/src/validation/`), `rls-criteria-deny` RLS criteria read denial (`a2d5eb8`, +472 lines in `crates/server/src/permissions/kernel.rs`, a lane is gating it), plus the record-plane defect lane for the composite shape registry. Three lanes hit the 150-turn ceiling on 2026-11-28 with uncommitted work; each was committed and pushed before re-dispatch, so the resumable tips are `validation-wiring-fa8b49bd` (`330c9ad`: `validation/composites.rs`, `scalars.rs`, `record.rs` plus the `main.rs`/`query/entry/graphql.rs` wiring, build not re-run), `rest-relation-lane` (`a6dc301`, depth-dependent REST null handling) and `titles-favicon-bf5037b3` (`79aa659`, frontend-only, +524 lines; `cargo check -p nudge-front-core -p nudge-front-app --target wasm32-unknown-unknown` clean and 51 `nudge-front-core` lib tests pass, no live title/favicon comparison against the reference UI done yet). Merged and gated: `39329ce2` SSE events and `83cf900b` destructive merge (`74d140c`, `e424ac9`), `bb26a00c` metadata-driven record order-by (`fca8241`; the two divergences in section D are the open part), `9e010430` secure outbound HTTP (`e06b352`: SSO discovery/JWKS/token/userinfo through `SecureHttpClient::shared()` at `auth/sso/oidc.rs:195`, `:246`, `:619`, `:668`, `google.rs:72-79`, `:120`, `microsoft.rs:53-60`, `:101`; `file.rs:569` left unguarded because it is a test client dialing its own loopback stub; `env_flag` at `secure_http/policy.rs:129` keeps `OUTBOUND_HTTP_RESPECT_ENV_PROXY` true by default because 2.61 never opts out (`create-ssrf-safe-axios-client.util.ts:59-68`); the webhook delivery call site is still unwired), the bulk-create cast boundary (`1080be3` widened to `d8fc2b5`, from the `f26efe19` lane) that turns every `merge-many` row from unreachable into measurable: the helper only stopped `$2` from eating `$20`, and the lane's single left-to-right quote-aware pass additionally removes the second half of the defect, because pairing binds with columns by cycling `column_names` put every later bind on the wrong column as soon as one row omitted a column and left a `DEFAULT` cell, and `e9753ae3` channel-visibility field redaction (`988fcd0`, `crates/server/src/query/visibility.rs`, 1,553 lines and 39 module tests, fmt/clippy clean with 728 server tests), and `852ccd26` outbound webhooks with SMTP email (`crates/server/src/webhook/` plus `crates/server/src/email/`): four of the lane's fake-SMTP test fixtures were protocol-broken — three hung the test binary on an unterminated `250-` EHLO continuation, proven with `sample` stacks parked in the tokio IO driver, and one answered every DATA body line until the client hit EPIPE — so they are now a single `spawn_fake_smtp_server` helper in `crates/server/src/email/smtp.rs`, and the two unfinished relation slices from that worktree were kept as `.qoder/leftovers/relation-shape-aa6c75a1.patch` and `.qoder/leftovers/rest-relation-timeline-exclusion.patch` instead of being dropped.
6. Wave 6: webhooks, files, SMTP email, record field validation, search/import/export, timeline, favorites, notes/tasks.
7. Wave 7: queues, workflows, messaging/calendar sync, AI agents, MCP, billing and the remaining platform features.
8. Full-app live UI/behavior/performance verification against Twenty 2.61.0 before cutover.

The upstream is roughly 1.8M lines across 25,000 files. A faithful port is a multi-session
program; the waves in [MAP.md](MAP.md) are ordered so that every wave leaves a usable server.

## What is left, in order (re-scored 2026-12-03, batch C)

The numbered list above was written 2026-11-28 and no longer describes the tree: everything it calls
"awaiting independent verification" in item 5 is merged (`file-upload`, `validation`,
`rls-criteria-deny`, `titles-favicon`), and items 6–7 are largely landed. This section is the current
ordering, from the worktree audit and the merges in this batch; each row names the evidence that makes
it a row rather than a guess. The coverage figures quoted in it are batch-C's; the newest
full-surface numbers are `rust/parity/backend/api-surface-diff-2026-12-03-re-measure.json`
(163 rows / 66 groups on `da1faacb`) with the per-family breakdown in
`rust/parity/backend/re-measure-2026-12-03.md`.

1. **The batch gate — CLOSED 2026-12-02 against `2041236a`.** All three canonical legs ran on merged
   main with the working tree clean: `cargo fmt --all --check` → `FMT_RC=0`;
   `cargo clippy -j 2 --workspace --all-targets -- -D warnings` → `CLIPPY_RC=0` (the 45 errors under
   `crates/server/src/workflow/` were closed by `b0c506d4`, merged as `2041236a`; the fix uses the
   module-level `#![allow(dead_code)]` idiom for surface ported ahead of its callers, not deletions);
   `bash rust/tools/test-workspace.sh` → `HARNESS_RC=0` with 8 test binaries reporting,
   **2424 passed / 0 failed** (individual binaries: 1724, 171, 143, 1 and doc/no-test binaries at 0,
   so the aggregate is not a single vacuous line). Raw legs in `/tmp/gate-fmt.log`,
   `/tmp/gate-clippy.log`, `/tmp/gate-harness.log`. This item no longer holds the push; the items
   below are the open work, and every one of them still needs its own two-sided capture.

   **Second gate on this batch — `HARNESS_RC=0` against `fdd1cf34` (2026-12-03).** The tree gated is the
   differ-fidelity merge `867795c1`, the durable job-queue merge `b821d500`, the ledger fold `50b00833`
   and `fdd1cf34` (the webhook dispatcher fallback in `crates/server/src/webhook/service.rs:610`,
   `:641`). Legs: `cargo fmt --all --check` → `FMT_RC=0`;
   `cargo clippy -j 2 --workspace --all-targets -- -D warnings` → `CLIPPY_RC=0`;
   `bash rust/tools/test-workspace.sh` → `HARNESS_RC=0` with 8 binaries reporting
   **2465 passed / 0 failed** (5, 381, 143, 0, 171, 0, 1765, 0). The first leg of this same batch was red
   in `nudge_server` at 1764 passed / 1 failed, and the row that moved is
   `query::entry::graphql::tests::bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`
   — no test file changed between the two runs, only the product code that stopped dropping the batch. Raw
   legs in `/tmp/gate3.log`, `/tmp/gate3-clippy.log`, `/tmp/gate3-harness.log`.

   **Re-measured after the merge** (`rust/parity/backend/api-surface-diff-2026-12-03.json`, port
   instance `:3000` restarted on the merged binary, PID 83099, against the read-only reference
   `:3001`). `/metadata` is now at the ceiling: operations 472/477 (99.0 %) → **477/477 (100 %)**,
   arguments 506/560 (90.4 %) → **569/569 (100 %)**, DTO fields 3756/3756 → 3777/3777, DTO types
   351/351 → 356/356, all 100 %. Core `/graphql` is unchanged from the 2026-12-02 artifact:
   operations 520/534 (97.4 %), arguments 1262/1262 (100 %), DTO fields 14779/14949 (98.9 %),
   types 520/520. Error battery: 9 of 40 cases differ (was 8 of 38 — two cases were added, not two
   regressions). Total rows 388 → **249**, groups 178 → **81**. The clusters that closed are exactly
   the ones the batch targeted: `metadata/*/root-op-placement` (65 rows), the `/metadata` argument
   family (52 `arg-missing`, 15 `arg-default`, 2 `arg-required`) and `core/dto/dto-field-extra` (77).

   Two numbers moved in a way that is *not* a regression and must be read correctly. First, the REST
   leg went from 1 `route-missing` to **80**: the differ now attributes the reference's
   template-literal `@Controller(\`...\`)` paths, so `referenceDeclared` is 93 (31 of them templated)
   where the previous run could only see a handful, while the port declares 53 (`rest.portDeclared`).
   The port answers those paths with the SPA shell — HTTP 200 `text/html` instead of the JSON
   document — so every one of the 80 is a real missing route, and `routes/mod.rs:24` is the wiring
   point. Second, 135 of the 249 rows are not product surface at all: `workspaceDataRows` 61 plus
   `dataDerived` 74, produced by the reference workspace's custom `probe`/`probes` objects
   (`oneSidedUserObjects.reference: ["probes", "probe"]`) which the port's database has never had —
   that is why the 50-row `connection-aggregate-family` group is all `*Probe` field names such as
   `AttachmentConnection.countEmptyTargetProbe` and the 11 `op-missing` rows under `core/Mutation`
   are `createProbe` and friends. Real product-surface divergence is therefore ~114 rows, 80 of them
   REST routes.

   Two open rows follow from this measurement. (a) The error battery's write guard is unproven on
   this run: `writeGuard` reads `portBefore: null, portAfter: null` against `referenceBefore: 1,
   referenceAfter: 1`, i.e. the port leg's row count did not resolve, yet `totals.measurementGaps`
   still reports 0 — the differ should raise a gap for a null guard count (task #130). (b) Re-seed
   the port database with `rust/tools/seed-parity-fixture.py`, including the `probe`/`probes`
   objects, before the next measurement so the 135 data-derived rows become provable instead of
   being argued away.
2. **Frontend: 20 routes still render `StubPage`** — `front-app/src/app.rs:284-293` and `:302-311`
   (`StubPage` at `pages.rs:726`): the onboarding/auth chain (`/verify-email`,
   `/reset-password/:token`, `/invite/:hash`, `/workspace-activation`, `/create/profile`), the
   automation surfaces (`/workflows`, `/workflow/:id`, `/agents`, `/agent/:id`, `/chat/*rest`), and
   the account set (`/sync/emails`, `/invite-team`, `/book-call`, `/plan-required`, `/authorize`,
   `/getting-started`, `/home`, `/page/:id`, `/inbox/*rest`, `/dpa`). Handed to a dedicated lane with
   exclusive `app.rs` ownership, because three lanes previously needed that one mount table and
   produced zero commits.
   - **Stale as of 2026-12-03, measured on this base and on `origin/main` identically.** All 20 routes
     above exist, and only **5** still render `StubPage`: `/workspace-activation`, `/create/profile`,
     `/getting-started`, `/chat/*rest`, `/dpa` (`front-app/src/app.rs:300`, `:301`, `:315`, `:320`, `:324`;
     the sixth `StubPage` hit in the file is the `use` at `:43`). The other 15 are real pages — including
     `/workflows` (`WorkflowIndexPage`, `app.rs:316`) and `/workflow/:id` (`WorkflowShowPage`, `:317`),
     which is the pair this lane's server work feeds. The mount table was closed by the merged
     `fe-stub-pages` lane (`5bba6946`), so this row should not task a new lane for those 15.
3. **REST surface: the 80 `route-missing` rows decompose into 13 clusters** (grouped out of
   `rust/parity/backend/api-surface-diff-2026-12-03-merged.json`, `kind=route-missing`; the reference
   status column is what the differ probed on `:3001`, so a 403/404 there means the controller exists
   and only its guard is answering):

   | cluster | rows | reference statuses | upstream controller | owner |
   | --- | --- | --- | --- | --- |
   | `/rest` | 38 | 403 ×17 | `api-key.controller.ts`, `sdk-client.controller.ts`, `front-component-shared-dependencies.controller.ts` | in flight (`/rest` metadata CRUD plane) |
   | `/webhooks` | 9 | 404 ×8 | `billing-webhook.controller.ts`, `workflow/workflow-trigger.controller.ts` | merged `9235de85` |
   | `/auth` | 8 | 200 ×7, 400 ×1 | `connection-provider-{custom,oauth}.controller.ts`, `google-apis-auth.controller.ts`, `microsoft-apis-auth.controller.ts`, `oauth-propagator.controller.ts` | merged `9235de85` |
   | `/.well-known` | 5 | 200 ×5 | `well-known.controller.ts`, `application-oauth/controllers/oauth-discovery.controller.ts` | merged `474cffad` (`discovery/well_known.rs`) |
   | `/emailing` | 5 | 400 ×1, 404 ×2 | `modules/emailing/controllers/campaign-tracking.controller.ts:39-89`, `modules/emailing/controllers/unsubscribe.controller.ts:55-197` | measured two-sided 2026-12-03, ported on `feature/discovery-residuals` (`routes/rest_clusters/emailing.rs`) — see the three-cluster verdict below |
   | `/oauth` | 5 | 404 ×4 | `oauth-registration.controller.ts`, `oauth-token.controller.ts` | merged `9235de85` |
   | `/app` | 2 | 404 ×1, 403 ×1 | `billing/app-billing/app-billing.controller.ts` | merged `474cffad` (`discovery/billing.rs`), two-sided measurement recorded 2026-12-02 and re-recorded on the 2026-12-03 pair: all four `/app/billing/*` blocks identical |
   | `/apps` | 2 | 404 ×2 | `engine/core-modules/application/connection-provider/connections/application-connections.controller.ts:32-61` | measured two-sided 2026-12-03, ported on `feature/discovery-residuals` (`routes/rest_clusters/application_connections.rs`) — see the three-cluster verdict below |
   | `/open-api` | 2 | 200 ×2 | `open-api/open-api.controller.ts` | merged `474cffad` (`discovery/open_api.rs`) |
   | `/application-registration-claim` | 1 | 200 | `application-registration-claim.controller.ts` | merged `474cffad` |
   | `/client-config` | 1 | 200 | `client-config/client-config.controller.ts` | merged `474cffad` (`discovery/client_config.rs`) |
   | `/cloudflare` | 1 | 404 | `engine/core-modules/cloudflare/controllers/dns-cloudflare.controller.ts:16-29` (one handler, two paths: `@Post` array at `:24-27`, `CloudflareSecretMatchGuard` at `:28`) | measured two-sided 2026-12-03, ported on `feature/discovery-residuals` (`routes/rest_clusters/cloudflare.rs`) — see the three-cluster verdict below |
   | `/mcp` | 1 | 405 | not resolved from a controller decorator — upstream mounts the MCP handler outside the Nest router | merged `474cffad` (`discovery/mcp.rs`), belongs with the AI/MCP surface (item 4) |

   **Measured verdict for the discovery cluster (two-sided, `474cffad`)** —
   `rust/parity/backend/discovery-routes-reference-2026-12-02.json` (base `http://127.0.0.1:3001`) and
   `discovery-routes-port-2026-12-02.json` (base `http://127.0.0.1:3017`, same replayed
   `host_header ws-17jjf9u2w16ju9hkk0noxopgi.localhost`) cover 18 request blocks (13 routes plus the
   GET/PUT/DELETE/PATCH method mismatches and `POST /mcp`). Compared field by field — method, status,
   body bytes, and the six tracked headers (`content-type`, `cache-control`, `vary`, `allow`,
   `www-authenticate`, `content-encoding`): **15 of 18 blocks are byte- and header-identical**, 3
   diverge, none is one-sided. Every reference response carries `vary: Origin` (the CORS middleware)
   and the port reproduces it, so the earlier `/mcp` "scope unproven" note is closed: `GET/PUT/DELETE
   /mcp` → 405 + `allow: POST` + the JSON-RPC `-32600` body (`discovery/mcp.rs:42-62`), `POST /mcp`
   credential-less → 401 + `www-authenticate: Bearer resource_metadata="…/.well-known/oauth-protected-resource/mcp", scope="api profile"`
   and body `{"statusCode":401,"error":"UnauthorizedException","messages":["Unauthorized"]}`
   (`discovery/mcp.rs:21-40`), both matching the reference strings exactly.
   The 3 divergences, each with the upstream rule it must match:

   | # | route | what differs | upstream source | port site | class | state on the 2026-12-03 re-measure |
   | --- | --- | --- | --- | --- | --- | --- |
   | D1 | `/.well-known/oauth-protected-resource` | `resource`: reference = the bare origin, port appends `/.well-known/oauth-protected-resource` | `application-oauth/controllers/oauth-discovery.controller.ts:68-76` passes ``${base}${OAUTH_PROTECTED_RESOURCE_PATHS.ROOT}`` and `constants/oauth-protected-resource-paths.constant.ts` sets `ROOT: ''` (the `/mcp` variant uses `MCP: '/mcp'`, which the port already gets right) | `routes/discovery/well_known.rs:147-150`, pinned wrong by the test at `well_known.rs:222-232` | code bug (the empty-root constant landed in `f06c4ab4`) | 0 leaf diffs — the block is now byte- and header-identical; the root path constant is `well_known.rs:21` (`OAUTH_PROTECTED_RESOURCE_PATHS_ROOT: ""`) and both handlers apply it at `well_known.rs:204-216` / `well_known.rs:218-230` |
   | D2 | `/client-config` | reference has the key `onboarding` with value `null`; the port omits the key entirely | `client-config/services/client-config.service.ts:255` `onboarding: isBillingEnabled ? {…} : null` — the key is always written | `routes/discovery/client_config.rs:178` (`is_billing_enabled.then(…)`) consumed at `:274` through `defined_object`, which drops `None` | code bug (always-written key, `f06c4ab4`) | no `onboarding` leaf in the diff — both sides answer `null` (`client_config.rs:224-266` builds the branch, `client_config.rs:322` writes the key unconditionally), and the two documents now hold the same 39 top-level keys with no one-sided key either way |
   | D3 | `/.well-known/oauth-authorization-server` | `cli_client_id`: reference = `8aec52a1-11f9-49d6-943d-d6e7a2fae89e`, port = `00000000-0000-0000-0000-000000000000` | `oauth-discovery.controller.ts:40-43` resolves it from `applicationRegistrationService.findOrCreateBuiltInRegistrationOrThrow(TWENTY_CLI_APPLICATION_REGISTRATION)` — a persisted built-in application row, not a constant | `routes/discovery/well_known.rs:22-24` | missing data dependency (needs the built-in CLI registration seeded/read, not a fixed UUID) | the zeros literal is gone; the port answers `e7d1c6bf-57bc-4c95-ab9d-17ef55a2b11b`, which is the `oAuthClientId` of its own `20202020-82da-4d5a-afd2-53c52090f5e1` row (`well_known.rs:37-71` find-or-create, exposed through `well_known.rs:73-75`, used at `well_known.rs:190-202`). The leaf still differs in **value**: see the by-construction note below |

   **Re-measured two-sided 2026-12-03 on `feature/discovery-residuals` (`ffd41e74` + `4a3af320`, base
   `f06c4ab4`)** — reference leg refreshed into
   `rust/parity/backend/discovery-routes-reference-2026-12-03.json` (base `http://127.0.0.1:3001`); the
   leg needs no token (every read leg is credential-less and the two POST legs are rejected by their
   guards before a handler runs), so this is a fresh capture rather than the stored one. It is
   byte-stable against `…-2026-12-02.json`: 18/18 blocks equal on status, body bytes and the six
   tracked headers. Port leg `discovery-routes-port-2026-12-03.json` from `cargo build -j 2 -p
   nudge-server --bins` on this branch, second instance on `NODE_PORT=3018` serving
   `NUDGE_FRONTEND_DIST` = main's `rust/crates/front-app/dist` (not rebuilt in this tree), against a
   freshly created `nudge_discovery_resid` database on 5444 and redis db 12 on 6380, same replayed
   `host_header ws-17jjf9u2w16ju9hkk0noxopgi.localhost`. Same field-by-field comparison, same
   instrument, re-validated by reproducing the `474cffad` pair above at 15/18 with 3 divergent blocks.
   Result: **16 of 18 blocks byte- and header-identical**, 2 divergent, and the whole divergence is 15
   leaves — 13 in `/client-config` plus 1 more in the same block and 1 in
   `/.well-known/oauth-authorization-server`. `/.well-known/oauth-protected-resource` no longer appears
   in the divergent set, and `onboarding` no longer appears as a `/client-config` leaf.
   Port-leg movement between the two dates is limited to those three blocks:
   `client-config` 1804→1936 body bytes (the added `webPushVapidPublicKey`),
   `well-known-oauth-authorization-server` 1079→1079 (same length, zeros replaced by the persisted id),
   `well-known-oauth-protected-resource` 246→209 (the `resource` identifier lost its path suffix);
   the other 15 blocks are byte-identical across both port captures. Legs run on this branch:
   `cargo fmt --all --check` clean, `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings`
   rc 0, `cargo test -j 2 -p nudge-server --bins routes::discovery` 18 passed / 0 failed. Clippy
   needed one mechanical rewrite outside this task's scope: `client_config.rs` carried
   `is_billing_enabled.then(…).unwrap_or(Value·Null)`, byte-identical to base `f06c4ab4`, which clippy
   1.98 flags as `obfuscated_if_else`; it is now the equivalent `if/else`. The pre-existing finding is
   worth noting because `rust/tools/test-workspace.sh` has no clippy leg at all, so a batch stamp of
   "clippy 0" does not cover it and other branches will hit the same wall.

   The `cli_client_id` row cannot be made byte-equal and should not be re-listed as a failure: the
   reference answers `8aec52a1-11f9-49d6-943d-d6e7a2fae89e`, which is a random v4 generated by
   `findOrCreateBuiltInRegistrationOrThrow` on **that** instance and stored in its own row, so any
   two instances differ by construction. What was measured instead, on the port instance:
   (1) the served id equals the `oAuthClientId` of the row with `universalIdentifier`
   `20202020-82da-4d5a-afd2-53c52090f5e1` in the port's own `core` schema — `e7d1c6bf-57bc-4c95-ab9d-17ef55a2b11b`,
   row id `ed3210f4-dea6-47f4-a08f-286a7c872572`, and that row's other columns match the reference
   row's shape read live (name `Twenty CLI`, `oAuthClientSecretHash` NULL, `oAuthRedirectUris` `{}`,
   `oAuthScopes` `{api,profile}`, `sourceType` `oauth-only`, `workspaceId` NULL, `createdByUserId`
   NULL, `description` NULL); (2) stable across two consecutive GETs; (3) stable across a server
   restart (pid 92609 → 95682, same value, because the row is persisted and the second GET took the
   read path, not the insert); (4) not the `00000000-…` fallback. The insert reached the port database
   only: `twenty_ref.core."applicationRegistration"` still holds 2 rows whose newest `createdAt` is
   `2026-12-02T16:23:53Z`, hours before this instance booted, and its built-in row still answers
   `8aec52a1-…`. `webPushVapidPublicKey` is instance identity for the same reason — the reference
   value is derived from that instance's own key material.
   Open on this row: no test exercises the find-or-create against a database (the reachable levels are
   the document-builder contract test `well_known.rs:291-308`, the constant test `well_known.rs:311-327`,
   the unreachable-database test `well_known.rs:330-333` and the 500-envelope test
   `well_known.rs:336-355`, all in `routes/discovery/well_known.rs`); the two-sided value comparison
   stays permanently open by construction.

   Two `/client-config` leaves are **environment configuration on the probed instance, not port code**,
   and stay listed so nobody re-reads them as failures: the reference declares `aiEvaluationModels[0]`
   (`modelId typesafe-ai/jev-latest`, 12 leaves) where the port emits `[]` (`AI_EVALUATION_MODELS` is
   set there and unset here), and `isEmailingDomainInDemoMode` is `true` there / `false` here
   (`EMAILING_DOMAIN_DRIVER=LOG`). Those 13 leaves are unchanged on the 2026-12-03 re-measure and need
   no port change. The third `/client-config` leaf is the one this branch moved:
   `webPushVapidPublicKey` was `port=<absent>` on 2026-12-02 and is present on both sides on
   2026-12-03 — 87 chars each, last in key order on each, and the two documents hold the same 39
   top-level keys with no one-sided key either way. The premise that a VAPID env gates the key is
   **wrong for 2.61.0** — upstream reads no such variable. `client-config.service.ts:325-354` derives
   the key pair from the instance's own material: HKDF-SHA256 over the first encryption key
   (`ENCRYPTION_KEY`, falling back to `APP_SECRET` — `resolve-encryption-keys-or-throw.util.ts`,
   `secret-encryption.constant.ts:12-13`) with a 32-byte zero salt and info
   `"twenty:hmac:v1:" + "web-push-vapid:" + new URL(SERVER_URL).origin`
   (`derive-instance-hmac-key.util.ts`, `derive-web-push-vapid-key-pair.util.ts`); the 32-byte output
   is used as a P-256 private scalar and the uncompressed SEC1 point is published base64url. The port
   reproduces that at `client_config.rs:47-62` (`primary_encryption_key` `:32-38`, `server_origin`
   `:40-45`) and writes the key at `client_config.rs:424-427`, last in the document. Byte-equality
   across instances is impossible by construction, so the derivation is pinned instead by three
   Node-generated known-answer vectors asserted in Rust at `client_config.rs:442-459`, the shape
   assertions at `client_config.rs:462-468` (87 chars → 65 bytes, first byte `0x04`) and the
   replay/track test at `client_config.rs:471-481`. Deliberately not done: this instance's
   `APP_SECRET` was **not** aligned with the reference container's — a local instance sharing that
   secret could mint tokens the live read-only reference would accept — so the proof is the vectors
   plus present-shape, not a matched value.

   `rust/crates/server/src/routes/mod.rs:24` is the union point for every one of these, so the mounts
   landed in order rather than in parallel: the discovery module (`474cffad`), then
   `feature/provider-routes` (`9235de85`), with the `/rest` plane still in flight. This branch added the
   third unowned group as the smallest hunk the file allows — one `pub mod rest_clusters;` at
   `routes/mod.rs:7` and one `.merge(rest_clusters::routes())` at `routes/mod.rs:62`, the last entry of
   the merge chain, so a concurrent edit to the earlier mounts cannot conflict with it. The earlier note in
   this paragraph, which recorded `discovery/mod.rs` as declaring submodules that were never written,
   describes the pre-grant state and is now obsolete: all six files exist on main and the module
   compiles and is mounted at `routes/mod.rs:59` (`:60` on this branch, pushed down one line by the
   `pub mod rest_clusters;` added below). Granted to session
   `6d7f21db-b94f-5f88-a194-7636af3a4aae` on `feature/discovery-routes` with exclusive ownership of
   `routes/mod.rs` until its commit lands — the two other lanes that need that file
   (`rest-metadata-crud`, `provider-routes`) are expected to leave the mount alone while it is held. The upstream read that item 3 deferred is now
   done for `/emailing`, `/app` and `/apps` — each **is** a Nest controller; the differ missed them
   because every one of these prefixes is written as a template literal over the `ApiPath` enum
   (`@Controller(\`${ApiPath.Emailing}/unsubscribe\`)`) rather than a string literal, so a
   string-literal scan attributes nothing:
   `twenty-server/src/modules/emailing/controllers/unsubscribe.controller.ts`,
   `twenty-server/src/engine/core-modules/billing/app-billing/app-billing.controller.ts`
   (`ApiPath.App` + `/billing`) and
   `twenty-server/src/engine/core-modules/application/connection-provider/connections/application-connections.controller.ts`
   (`ApiPath.Apps` + `/connections`). Same cause for the `/rest/metadata/*`, `/rest/dashboards`,
   `/rest/ai` and `/rest/sdk-client` controllers and for `@Controller(ApiPath.WellKnown)` /
   `@Controller(ApiPath.OAuth)`. Fixing the attribution is a differ-leg change (resolved into the
   owner list as part of `feature/differ-fidelity`), not a port change. The `/mcp` row is now resolved
   by measurement and by an upstream read: the handler is not a controller-decorated class, it lives at
   `twenty-server/src/engine/api/mcp/middlewares/mcp-method-guard.middleware.ts` (which produces the
   405 + `-32600` body and `allow: POST`) and `…/engine/api/mcp/guards/mcp-auth.guard.ts` (which
   produces the 401 + `www-authenticate` challenge) — a middleware/guard pair mounted outside the Nest
   router, which is why a decorator scan finds only the `workflow-actions/mcp-tool/*` action types.
   Both of its measured shapes are reproduced on main (see the D-table above), so this row closes as
   measured rather than unproven.

   **Measured verdict for the three remaining REST clusters (two-sided, 2026-12-03,
   `feature/discovery-residuals` on top of `632a1a17`)** — `rest-clusters-reference-2026-12-03.json`
   (26 345 B, base `http://127.0.0.1:3001`) against `rest-clusters-port-2026-12-03.json` (52 088 B,
   base `http://127.0.0.1:3018`, the same second instance and `nudge_discovery_resid` database as the
   discovery pair above). 24 legs over the 9 paths the ledger listed as unowned
   (`/emailing/c/{token}`, `/emailing/o/{token}`, `/emailing/unsubscribe`,
   `/emailing/unsubscribe/preferences`, `/emailing/unsubscribe/all`, `/apps/connections/list`,
   `/apps/connections/get`, `/cloudflare/custom-hostname-webhooks`, `/webhooks/cloudflare`), compared
   on method, status, raw body bytes and eight tracked headers. **23 of 24 legs are status- and
   byte-identical**; every one of those 23 differs on the three CORS headers only, so
   `identicalIncludingTrackedHeaders = 0`. Measured shapes: `400`/685 B (the "not valid" page),
   `404`/632 B ("Link not found"), `500`/616 B (the filter's "Something went wrong"), `200`/42 B
   (the GIF), `404`/88 and `/86` and `/95` and `/98` (Nest `Cannot {METHOD} {path}`), `403`/69 B
   (`Forbidden resource`) and `403`/96 B (`This endpoint is not available to this caller`),
   `500`/106 B (`CLOUDFLARE_WEBHOOK_SECRET is not configured`). Three of those branches were not
   designed in — they came out of the measurement: the 616 B page when the short-link lookup throws,
   the 632 B page for a real workspace with an unknown shortLinkId (obtained by signing up on **this**
   instance, workspace `6a210031-3fb9-4104-919a-9e16d5feca38`, and minting a token), and the 96 B
   policy denial for an authenticated but non-application caller — that leg is what shows the
   `@UseGuards` chain at `application-connections.controller.ts:33` rejects before the handler body runs.
   Reference-leg write guard: `campaignEngagement` / `messageSuppression` / `shortLink` counts across
   every workspace schema were read with `SELECT count(*)` before and after the leg and are equal
   (`writeGuard.unchanged: true`, all three still 0 when this paragraph was written), and
   `core."applicationRegistration"` still holds 2 rows. No leg with a decodable token was replayed
   against the reference, because a decodable `o/{token}` would call
   `modules/emailing/services/campaign-engagement-capture.service.ts` and insert there (`campaign-tracking.controller.ts:97-103`).
   Open rows this measurement leaves behind:
   (1) **no CORS layer in the port at all.** The reference answers every one of the 24 legs with
   `access-control-allow-origin: *`, `access-control-allow-credentials: true`,
   `access-control-expose-headers: WWW-Authenticate`; the port answers none of the three. That is the
   app-level middleware at `engine/core-modules/user-session/utils/apply-credentialed-cors.util.ts:85-115`
   (`response.vary('Origin')` at `:86`, the per-request origin resolver at `:97-111`, `credentials:
   true` and `exposedHeaders` at `:112-114`) — it belongs in the server root, not per route.
   `tower-http` is compiled with the compression features only, so there is no `CorsLayer` anywhere in
   `rust/crates/server/src`; the `vary: Origin` seen on the port's legs is written per handler
   (`rest_clusters/mod.rs:112`) and is not the same mechanism. Not touched here because the mount point is
   `crates/server/src/main.rs`, held by another in-flight lane.
   (2) **`GET /emailing/sub` is the one behavioural divergence**: reference `404`/75 B JSON
   (`content-type: application/json; charset=utf-8`, `vary: Origin`), port `200`/6 286 B
   `text/html` (`vary: accept-encoding`, `cache-control: no-cache`). Cause is not the cluster — it is
   `routes/mod.rs:66-95`, where `not_found_fallback` answers `index.html` for any extension-less GET,
   so an unmatched API path becomes the SPA shell. Closing it needs the API prefixes excluded from that
   fallback, which is the same contested file.
   (3) **PREMISE CORRECTED (2026-12-03, `feature/emailing-capture`, on main via `bd128537` + `79a733b9`):
   the engagement capture IS ported, and there is no `campaignEngagement` table to write to.** The table
   named in the original row does not exist in either engine of the reference — `campaignEngagement` is a
   read-side TypeScript type (`modules/emailing/types/campaign-engagement.type.ts`); the upstream writer is
   the event service (`campaign-engagement-event.service.ts`) landing CLICK rows in ClickHouse
   `shortLinkClick` (migration `010-create-short-link-click-table.sql`) and OPEN rows in ClickHouse
   `messageView` (`011-create-message-view-table.sql`). The port mirrors both into its `core` schema with the
   same dedup keys (migration `20260101000700_core_campaign_engagement.sql`) and writes before it redirects /
   before it answers the GIF: `rest_clusters/emailing.rs:487` inserts `core."messageView"`, `:513` inserts
   `core."shortLinkClick"`, reached from `record_observation:530` and `capture_within_budget:610`. Pinned by
   `an_open_writes_one_message_view_row_and_the_dedup_key_absorbs_the_replay`, `a_click_writes_its_short_link_row`,
   `the_click_route_records_before_it_redirects`, `the_pixel_route_answers_the_gif_after_writing_the_row`.
   What the ten rows below keep open is the *store substitution* and its consequences, not the capture.
   (4) **the unsubscribe success branches have no reference-side observation** (the port does implement them, pinned below): a valid token is signed with the
   instance's own `APP_SECRET`, which a read-only probe cannot produce, so all four unsubscribe legs
   answer the measured `400`/685 page for every method they accept. The unported upstream branches are
   in `modules/emailing/controllers/unsubscribe.controller.ts` — the GET preferences page
   (`:115-149`, `getTopicOptOutState` at `:134`, `buildUnsubscribePreferencesPage` at `:140`) and the
   two result pages (`:93-114` and `:151-195`, with `setTopicOptOuts` `:169`, `setTrackingOptOut` `:183`,
   `unsubscribeFromEverything` `:109`/`:210` and `buildUnsubscribeResultPage` `:190`/`:215`), plus every
   `MessageSuppressionService` write behind them (injected at `:61`).
   (4a) **Ten open rows for the emailing cluster, each with a main line anchor.** All of these are
   **source-derived**, i.e. measured against the vendored upstream TypeScript, not against a live
   reference response: the tracking token is plain `base64url(workspaceId.deliveryId.shortLinkId)` so a
   forged token *could* be sent, but using one writes engagement rows into the reference's ClickHouse, and
   the unsubscribe token is an AES-256-GCM envelope derived from the instance `APP_SECRET`
   (`unsubscribe-token.service.ts:28`, `enc:v2:{keyId}:{base64(nonce||ct||tag)}`), which the harness does not
   hold. So #164 is an **evidence ceiling, not a closed row** — do not describe any of it as fixed, closed or
   verified.

   | # | open deviation | port anchor | reference source |
   | --- | --- | --- | --- |
   | 1 | capture runs inline inside a 100 ms budget instead of being enqueued; the queue name `campaignEngagement` is absent from the port's registry | `emailing.rs:610` `capture_within_budget` | `campaign-engagement-capture.service.ts` → `RecordCampaignEngagementJob` |
   | 2 | Postgres mirror instead of ClickHouse: `occurredAt` is microsecond precision against upstream `DateTime64(3)`, so two same-millisecond events sharing an `eventId` dedup upstream and survive here | `emailing.rs:478` `insert_open`, `:503` `insert_click`; migration `20260101000700_core_campaign_engagement.sql` | ClickHouse migrations `010`, `011` |
   | 3 | no differ visibility: `core."messageView"` / `core."shortLinkClick"` are not metadata objects, so the `/metadata` leg can never see this cluster — the only observations are the lane's own `db_tests` (`:2663`) | — | — |
   | 4 | no campaign statistics refresh after a recorded event; upstream's ClickHouse-backed engagement counters on the campaign are not ported | `emailing.rs:530` `record_observation` writes and returns | `messageCampaignService` counters |
   | 5 | the engagement store reports available unconditionally, so upstream's "store down ⇒ skip capture" branch has no counterpart | `isAvailable()` in the store | `campaign-engagement-capture.service.ts` |
   | 6 | check order: token format (`:680` `is_well_formed_token`) runs before the requester throttle (`:393`), so a dead Redis answers 400 here where upstream answers 500 | `emailing.rs:680`, `:393` | `unsubscribe.controller.ts:70-90` ordering |
   | 7 | requester identity comes from `ConnectInfo<SocketAddr>` (`:1505`, `:1547`), not express `request.ip` with `trust proxy`, so behind a proxy every requester shares one bucket | `emailing.rs:1505`, `:1547` | `get-campaign-engagement-throttle-limits.util.ts` |
   | 8 | stricter uuid form: the port requires canonical lowercase; `isValidUuid.ts:3` is case-insensitive, so the reference accepts an uppercase uuid the port rejects | `emailing.rs:117`, pinned by `decode_rejects_non_canonical_and_non_uuid_payloads` | `packages/twenty-shared/src/utils/validation/isValidUuid.ts:3` |
   | 9 | the 302 carries no body; `res.redirect` emits an HTML redirect document. Never compared live | `emailing.rs:224` `redirect_response` | express `res.redirect` |
   | 10 | the unsubscribe HTML is source-transcribed: the preferences page (`:1233`), one-click (`:1398`), throttle page (`:1380`) and the sealed-token path (`:759`) rest on the vendored TypeScript only | `emailing.rs:1233`, `:1398`, `:1380`, `:759` | `unsubscribe.controller.ts:115-149,151-195,196-220` |

   Two code defects the lane found in its own writer, and the assertions that caught them — worth keeping
   because neither shows up in a status code: (a) the last INSERT column was written `activityClass`
   unquoted, Postgres folded it to `activityclass`, every engagement INSERT failed with `42703`, and because
   `capture_within_budget` swallows errors the way upstream swallows an enqueue failure, both routes kept
   answering 302 and the 42-byte GIF while writing nothing; (b) the first `find_suppression` took a
   `topic_id` parameter but never bound it — a `unused variable` clippy hit on a function argument is a
   missing WHERE clause, not a style problem. Both fixed in the writer.
   (5) **licence provenance for the `/cloudflare` row**: both upstream sources are marked
   `/* @license Enterprise */` at line 1 — `engine/core-modules/cloudflare/controllers/dns-cloudflare.controller.ts:1`
   and `engine/core-modules/cloudflare/guards/cloudflare-secret.guard.ts:1`. `rust/crates` carries no
   per-file licence marker today (0 matches), so the port has no convention to record it in; the flag
   lives here instead.
   Legs run for this task: `cargo fmt --all --check` rc 0, `cargo clippy -j 2 -p nudge-server
   --all-targets -- -D warnings` rc 0, `cargo test -j 2 -p nudge-server --bins routes::rest_clusters`
   25 passed / 0 failed (1.02 s) and `routes::discovery` 18 passed / 0 failed.

4. **AI runtime**: landed. The agent roots and the grant-based `chatThread` predicate are on main, and
   the batch-B commit `af698550` moved the AI-flag denial to the front of
   `ai/access.rs:275` (`assert_caller_has_ai_flag`) so a caller without the flag gets the measured
   FORBIDDEN envelope (`ai/errors.rs` `permission_flag_denied()`, `PERMISSION_DENIED_MESSAGE`,
   `PERMISSION_DENIED_FRIENDLY`) instead of a silently empty verdict; the sole external caller is
   `ai/thread.rs:76`. What remains open for the AI surface is measurement of the transport, not the
   guard: `rust/parity/ai/upstream-wire-contract-2026-12-03.json` and
   `upstream-runtime-probes-2026-12-03.json` hold the reference-side contract and the 22-case read-only
   probe battery, but the reference token died mid-capture, so the port leg for the MCP/skills
   surfaces has no paired artifact yet — that is the row that keeps item 4 open.
5. **Queue topology** (`webhook-queue-consumer-collision-2026-12-03.md`): the port runs its consumers
   inside the API server and shares one redis keyspace, so two replicas claim each other's jobs. The
   harness isolation merged at `827fa9b9` removes only the test harness's second consumer. The durable
   Postgres-claim queue landed as `b821d500` (`queue/{registry,store,worker,backoff,job,error}.rs`,
   `crates/server/migrations/core/20260101000600_core_queue_job.sql`, `+1904` lines of
   `queue/tests.rs`): claims are now restricted to the job names a consumer registered, with backoff
   and the email/webhook producers rewired through it. The *deployment* half is now split: task #128
   landed in the worker-topology section above — `nudge-worker` (`crates/server/src/worker.rs:1`) owns
   every consumer loop and `nudge-server` keeps producers only, so an API replica no longer steals the
   durable jobs. Still open: the two `nudge-worker` replicas would share one redis keyspace
   (`nudge:email:delivery:v1:*`, `nudge:webhook:delivery:v1:*`) the same way, which is unchanged.
   Related: `workflow-actions` still holds its uncommitted executor slice.
   One regression from that merge surfaced in this batch's gate and is fixed here: `queue::install` is
   called only from `main.rs`, so any process that builds `AppState` without it — the test harness, or
   any future embedded consumer — had `spawn_record_event_delivery` and `spawn_metadata_event_delivery`
   drop the batch outright (the enqueue fails because no worker pool exists), which is what timed out
   `query::entry::graphql::tests::bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`
   at `crates/server/src/query/entry/graphql.rs:8257`. Both functions now fall back to the installed
   redis dispatcher when the durable enqueue fails (`webhook/service.rs:610`, `:641`), so no batch is
   silently dropped, while the durable leg stays the primary path in the server binary. The email side
   was only additive (`register_durable`/`enqueue_durable`) and never lost its send path.
6. **Argument order — measured 122 rows, closed at 0 on `feature/arg-order`.** The differ-fidelity work merged as
   `867795c1` makes argument *order* a counted leg (it previously compared arguments as a SET, so
   placement divergence produced no rows at all) and strips `__`-prefixed fields and arguments before
   counting. Its first run on merged main: `/metadata` `argOrder` **44/92 (47.8 %)**, core `/graphql`
   `argOrder` **187/261 (71.6 %)**, `totals.byKind["arg-order"] = 122` rows across 49 groups; total
   rows therefore moved 249 → 377 (`groups` 81 → 131) — a sharper instrument, not a regression, and
   the error battery shows 11 of 40 cases differ where the pre-fidelity run reported 9 (item 8 shows
   9 of those rows are a measurement artifact, not divergences). The `__typename`
   half of this item is closed by the same merge: `is_meta`/`strip_meta` drop it from the fetch and from
   the parsed port registries, and the root counts are unchanged by that (`/metadata` ops stay 477/477),
   so no `__typename` rows remain in this build's ledger.
   The root cause is one rule: the port emits arguments in alphabetical order, the reference emits its
   declared order. Evidence from `rust/parity/backend/api-surface-diff-2026-12-03.json`: the core plane
   is a single group of **74 rows** — reference `data,upsert,shareWith` against the port's
   `data,shareWith,upsert`, emitted at `rust/crates/server/src/query/entry/schema.rs:561` — and the
   metadata plane is 48 single-row groups in `rust/crates/server/src/metadata/api/selection.rs`
   (`:5194` `type,name,event,properties` vs `type,event,name,properties`; `:6001` `messageId,emoji` vs
   `emoji,messageId`; `:6029` `threadId,assigneeWorkspaceMemberId` reversed; `:6059`
   `clientId,codeChallenge,redirectUrl,state,scope,issuer,resource` vs alphabetical; `:6122`
   `workspaceId,fileId` vs `fileId,workspaceId`). Session `31d4c8e5-8db8-5f98-a0ad-39921d28cca1` owns
   the fix in `.worktrees/arg-order` (`feature/arg-order`). That bar is met: a live two-sided measure
   on the branch reads `/metadata` `argOrder` **92/92** and core `/graphql` `argOrder` **268/268**
   (`declarationOrderDiffers: 0` on both planes) with `totals.byKind["arg-order"] = 0`, artifact
   `rust/parity/backend/api-surface-diff-2026-12-03-argorder-final.json`. The core leg was the single
   `data,upsert,shareWith` rule emitted at `rust/crates/server/src/query/entry/graphql.rs:4568` and
   `:4612` (the `schema.rs:561` attribution was the instrument's name lookup, not the serving path);
   the metadata leg is 48 `ARG_SPECS` groups re-declared in `selection.rs`. Both are pinned so they
   cannot drift back to alphabetical — `the_reordered_roots_keep_the_reference_argument_declaration_order`
   (48 roots) and `the_create_roots_declare_the_reference_argument_order` (literal for
   `createPerson`/`createPeople` plus a sweep over every Mutation root declaring both `upsert` and
   `shareWith`); flipping either emission site back to the pre-fix order turns both tests red, so the
   pins are not vacuous. Order must come from the reference's introspection — an alphabetised capture is
   the bug, not the contract.
6a. **Enum value order — measured 73 rows, re-measured 0 order rows on `feature/arg-order`.** The same
    merge added `coverage.enumValues`, which compares each enum's value list as a *sequence* against
    reference introspection with `includeDeprecated: true`. Its first run
    (`rust/parity/backend/api-surface-diff-2026-12-03-enum-leg.json`) read `coverage.enumValues.metadata`
    **37/110** — 72 `enum-value-order` rows plus one `enum-value-missing` — with core **21/21** and 0 rows.
    The declared order on the current tree comes from the reference capture
    `rust/parity/backend/enum-order-reference-live-2026-12-03.json` (110 enums, both planes, deprecated
    values kept in place): 0 re-emitted sequence divergences across the 110 compared enums. A
    fresh-instance re-measure through `rust/tools/differ-fidelity-run.sh`
    (`RUN_LABEL=2026-12-03-enum-pin`, port instance on `:3023`, both tokens minted by the script) reads
    `coverage.metadata.argOrder` **92/92**, `coverage.core.argOrder` **268/268**,
    `coverage.enumValues.metadata` **109/110** (`valueOrderDiffers: 1`), `coverage.enumValues.core`
    **21/21**, and `totals.byKind` with neither `arg-order` nor `enum-value-order`; rows **156** across
    **67** groups, artifact `rust/parity/backend/api-surface-diff-2026-12-03-enum-pin.json`. The single
    surviving enum row is `PageLayoutTabLayoutMode`: the reference declares `GRID, VERTICAL_LIST, CANVAS`
    with `CANVAS` deprecated ("Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior.") and the port
    declares `GRID, VERTICAL_LIST` — a value-set row owned by tracker #140, not an order row.
    Tracker #179 landed that entry in the reference's declared position (`ENUM_VALUES`,
    `metadata/api/selection.rs:7807`, now `GRID, VERTICAL_LIST, CANVAS`) and folded the enum into the
    pin table, which the differ measures as `coverage.enumValues.metadata` **110/110** with
    `rowsEmitted: 0` (core stays **21/21**), dropping the last `enum-value-missing` row: rows **156 →
    155**, groups **67 → 66**, `totals.byKind` carrying neither `arg-order`, `enum-value-order` nor
    `enum-value-missing` — artifact `rust/parity/backend/api-surface-diff-2026-12-03-canvas.json`,
    measured on a `:3024` instance built from the merged tree; the write side already accepted `CANVAS`
    (`metadata/api/page_layouts.rs:65`). What remains open on tracker #140 is the deprecation half: the
    registry carries no per-value `isDeprecated`/`deprecationReason`, so the reference's
    "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior." is still not emitted.
    Emission sites: `/metadata` argument order is declared in `ARG_SPECS`
    (`metadata/api/selection.rs:5167`) and enum value order in `ENUM_VALUES` (`:7796`); the consumers of
    that table (`:11440`, `:11453`, `enum_has` at `:11487`, `enum_values_of` at `:11706`, the leaf test at
    `:12475`) look names up by key, so list order
    carries no runtime behaviour and only the introspection contract depends on it. The core plane's order
    is served by `schema_type_specs` (`query/entry/graphql.rs:4619-4626` for `create{singular}`,
    `:4663-4672` for `create{plural}`) and mirrored in the SDL templates (`query/entry/schema.rs:537`,
    `:555`); the `schema.rs:561` attribution in the older ledger is the instrument's name lookup, not a
    serving path. Four pins hold the contract (line numbers as of the `feature/arg-order` tip):
    `the_reordered_roots_keep_the_reference_argument_declaration_order` (48 roots, `selection.rs:12961`),
    `the_enum_value_registries_keep_the_reference_value_declaration_order` (88 enums — every `/metadata`
    enum whose reference sequence is not alphabetical, `selection.rs:13194`),
    `sdl_contains_the_workspace_object_and_connection_names` (`schema.rs:1516-1517`, full literal
    signatures), and `the_create_roots_declare_the_reference_argument_order` (`graphql.rs:7311`).
    Two of those were exercised locally by flipping the declared order and reading the failure:
    alphabetising `AgentChatChannelThreadStatus` inside `ENUM_VALUES` (`OPEN, SNOOZED, DONE` →
    `DONE, OPEN, SNOOZED`) fails at `selection.rs:14029` with
    `assertion 'left == right' failed: AgentChatChannelThreadStatus value order drifted`, and swapping
    the `create{singular}` template back to `shareWith` before `upsert` fails at `schema.rs:1516` with
    `assertion failed: sdl.contains("createPerson(data: PersonCreateInput!, upsert: Boolean,
    shareWith: [ShareWithInput!]): Person!")`. Both flips were reverted; neither is in a commit.
    Order comes from the reference's introspection — an alphabetised capture is the bug, not the contract.
7. **Re-measurement debt — discharged for this tree on 2026-12-03.** The generated
   `api-surface-diff` block in `rust/UI_PARITY.md` was a pre-merge snapshot; it has now been re-run
   against an instance built from main with `RUN_LABEL=2026-12-03-merged`
   (`rust/parity/backend/opkind-recheck.sh`, artifacts
   `api-surface-diff-2026-12-03-merged{,-ledger}.{json,md}`): `/metadata` ops 477/477, args 569/569,
   DTO fields 3777/3777, DTO types 356/356; core `/graphql` ops 520/534 (97.4%), args 1262/1262, DTO
   fields 14779/14949 (98.9%), DTO types 520/520. Rows went 237 → **231** in 77 groups
   (`route-missing 80`, `dto-field-missing 60`, `route-extra 38`, `dto-field-type 15`,
   `op-missing 14`, `op-extra 6`, the 13 error-battery rows, `union-absent 1`, `union-unvalidated 2`,
   `introspection 1`), with `apiDivergences=157` and `dataDerived=74`, gaps 0. The reference leg had
   to be re-minted first (`mint-reference-token.py`, `signIn` only — the stored token had expired
   mid-batch, which is what killed the first attempt at its very first leg). Note for anyone reading
   the row counts: the differ reported
   `one-sided user objects: reference=['probes','probe'] port=[] rows reclassified=61` — those are
   custom objects an earlier mutation battery persisted in the reference's parity workspace, and the
   instrument reclassifies their rows as data-derived rather than counting them as port gaps.
   Any future merge still owes its own run before its numbers are quoted. That run landed on
   2026-12-03 against `da1faacb`: `rust/parity/backend/api-surface-diff-2026-12-03-re-measure.json`
   (163 rows / 66 groups, core ops 534/534, args 1296/1296, DTO fields 15176/15226 = 99.7%, DTO
   types 534/534, `/metadata` DTO fields 3777/3777, argument order 92/92 and 268/268, REST 85).
   The `237 → 231` / `520/534` / `14779/14949` figures in this item are the batch-C-tree state, and
   batch E (`be3c3e7b`) still owes its own run.
8. **The 377-row snapshot over-counts the error battery — 9 of its rows are a token artifact, and two
   real error divergences surfaced while proving it.** `rust/tools/api-surface-diff.py:29-30` defaults
   `PORT_TOKEN_FILE` to `/tmp/nudge-token-mine.json`, whose recorded `origin` is
   `http://127.0.0.1:3011`, while `PORT_ORIGIN` defaults to `http://127.0.0.1:3000`. Port tokens are
   origin-bound, so every battery case on the core plane resolved to no workspace and the port answered
   `User workspace not found` / `INTERNAL_SERVER_ERROR` where the reference answered the real validation
   error. Diffing `api-surface-diff-2026-12-03.json` against the lane's own
   `api-surface-diff-2026-12-03-differ-fidelity.json` isolates exactly 9 such rows — 2 `error-code`, 2
   `error-extensionKeys`, 3 `error-message`, 1 `error-subCode`, 1 `error-userFriendlyMessage` — and both
   runs agree on everything else (377 vs 359 rows, `arg-order` 122 on both sides).
   Proven live, two-sided, with a token minted for the probed origin
   (`python3 rust/tools/mint-port-token.py http://127.0.0.1:3000 /tmp/nudge-token-3000.json`):
   `mutation{ createPerson }` now answers, identically on both sides,
   `Missing required argument: "data" (object)` with
   `{"subCode":"INVALID_QUERY_INPUT","userFriendlyMessage":"An error occurred.","code":"BAD_USER_INPUT"}`.
   So the port's argument-validation contract is correct and the battery was measuring the transport.
   **Rule going forward: mint the port token against the origin being probed, and never quote the error
   battery from a run that used the stored `/tmp/nudge-token-mine.json`.** The clean re-measure is owed
   after this batch's gate (task #138).
   Two divergences that the same probe found for real:
   - **an unknown root on a MUTATION document is reported against the wrong parent type, and without
     `locations`** — reference `Cannot query field "updateOnePerson" on type "Mutation".` plus
     `locations:[{line:1,column:11}]`; port `Cannot query field "updateOnePerson" on type "Query".` and
     no `locations` key. Task #135, in the validation layer that builds `GRAPHQL_VALIDATION_FAILED`
     messages for core `/graphql`.
   - **`__typename` beside a root field is rejected on `/metadata`** — battery case
     `typename-alongside-root-field` (4 rows): `query{ __typename objects(paging:{first:1}){ edges{
     node{ id } } } }` answers `Operation "query" has more than one root field.` because
     `rust/crates/server/src/metadata/api/graphql.rs:196` counts `__typename` where graphql-js excludes
     introspection meta fields; the reference validates the document and stops at its auth guard. Task
     #136. Related, already owned by `feature/error-contract`: the same document on core diverges only in
     the envelope — the port adds `subCode: CORE_WORKSPACE_MIX` and extension keys `["code","subCode"]`
     where the reference answers `["code"]` (2 rows).
   - **enum-value order was not measured at all** — the differ collected `enumValues` on both legs and
     counted them in the artifact, but no leg compared them, so neither a missing nor a reordered value
     produced a row. Same class of blindness the fidelity lane removed for arguments. Task #137 is
     closed in code by `c1104788` (section 2c emits `enum-absent`, `enum-value-missing`,
     `enum-value-extra`, `enum-value-order` with a per-plane `coverage.enumValues` count); the row stays
     open until the next re-measure (task #138) puts live numbers behind it.
9. **Probe-fixture replication, object half — closes the differ's one-sided-data blind spot so the
   probe-shaped rows count as real surface.** The reference parity workspace holds a custom object
   `probe`/`probes` the port lacked, so `api-surface-diff.py` excluded its leaked columns as one-sided
   noise (`oneSidedUserObjects {port:[], reference:["probes","probe"]}`).
   `rust/tools/seed-parity-fixture.py` recreates that object through the port's own `createOneObject`
   (`create_probe_object`, idempotent `core."objectMetadata"` count check; reference shape captured
   read-only in `rust/parity/backend/probe-objects-reference-2026-12-03.json`). Reproducible from a clean
   DB: after `deleteOneObject` (hard-deletes the row), re-seeding moved SQL `objectMetadata` rows for
   `nameSingular='probe'` `0 → 1` and port `/metadata objects()` `37 → 38`. With the object present the
   differ reads `dataDerived=0 workspaceDataRows=0 oneSidedUserObjects {port:[], reference:[]}` and the
   previously-suppressed rows reappear as genuine `core/dto dto-field-missing` surface (item 10). The
   `writeGuard portBefore/portAfter` that the first object-half run read as `null` is the origin-binding
   artifact of item 8, not a probe effect: with a token minted for the probed origin it reads
   `portBefore:1 portAfter:1` on both sides (`api-surface-diff-2026-12-03-enum-leg.json`).
10. **Probe-fixture replication, field half — the fixture is now symmetric, so the 153 rows that
   survive are port gaps, not measurement noise.** `seed-parity-fixture.py` adds
   `create_target_probe_relations`: for each of the five polymorphic-target standard objects it creates
   one `targetProbe` MANY_TO_ONE into `probe` through the port's own `createOneField` (no DDL — the point
   is to exercise the port), resolving object ids by paging `/metadata objects()` because the port's
   `ObjectFilter` rejects `nameSingular`. Reference shapes captured read-only in
   `rust/parity/backend/probe-fields-reference-2026-12-03.json`. Re-measured with
   `rust/tools/differ-fidelity-run.sh` (`api-surface-diff-2026-12-03-probe-fields.json`): rows
   **524 → 517**, core `dtoFields` **14820/15226 (97.3%) → 14952/15226 (98.2%)**, `dataDerived` still 0,
   and the run stays two-sided. Of the 164 probe `dto-field-missing` rows, **11 closed**
   (`targetProbe` + `targetProbeId` on each of the five objects, plus `Probe.attachments`); 4 of the 5
   inverse names landed wrong and now also appear as **4 `dto-field-extra`** rows, which is the whole
   524 − 11 + 4 = 517.

   The remaining 153 rows come from two field gaps, plus one attribution this entry made that a live
   two-sided probe withdrew:
   - ~~**the aggregate family is never generated over a relation field — 142 rows**~~ — WITHDRAWN,
     measured 2026-12-03 in `rust/parity/backend/relation-aggregate-contract-2026-12-03.md`
     (`.json` + `-raw.txt`). Core `/graphql` introspection on both instances shows the port emitting the
     family over object-typed relation fields wherever the reference does: `PersonConnection` 35
     relation-suffix aggregates and 81 total on both sides, `CompanyConnection` 30 and 71 on both,
     `WorkflowRunConnection` and `WorkflowRunGroupByConnection` identical at 101 connection fields and 97
     aggregates. The reference emits no `countEmptyCompanyId` on `PersonConnection` either, so the
     `RelationColumn`/`MorphHead` exclusion (`rust/crates/server/src/query/entry/schema.rs:1231-1236`)
     and its pin (`:1713`) match the contract and stay; removing them would add fields the reference does
     not declare. The 142 rows are the two field gaps below read through the aggregate emitter, which
     iterates whatever fields the object has (`:377` = 71 rows, `:472` = 71). The 50 `targetProbe` rows
     also need a re-measure on a cold instance seeded by the current
     `rust/tools/seed-parity-fixture.py`: the probed instance reports `NoteTarget` at 16 fields and 6
     relations where the reference reports 18 and 7, so that half is instance state, not proven code.
   - **a relation's inverse field is named from its label, not from the target object's name — 4 missing
     + 4 extra rows.** `rust/crates/server/src/metadata/api/service.rs:820` computes the inverse name as
     `compute_metadata_name_from_label(&target_field_label, true)` and writes it at `:866`, with the label
     itself at `:867`. The reference never names from the label: `probe.noteTargets` carries label
     `Notes`, `probe.taskTargets` → `Tasks`, `probe.agentChatThreadTargets` → `Chats`,
     `probe.timelineActivities` → `Timeline Activities` — each name is its target object's `namePlural`,
     and the forward side is the same rule (`noteTarget.note`/`Note`, `agentChatThreadTarget.thread`/`Thread`).
     Compounding it, `slugify` lowercases before `camel_case` can see a word boundary
     (`rust/crates/server/src/metadata/names.rs:535`, applied at `:587`), so the camelCase label the
     reference would answer with collapses to `notetargets`. Only the single-word `attachments` landed
     correctly. Tracker task #146.
   - **`createOneObject` seeds no audit/system fields on a custom object — 7 rows.**
     `transpile_create_object` builds exactly one field, the `name` TEXT
     (`rust/crates/server/src/metadata/api/service.rs:522`), so a port-created object exposes `id`,
     `name` and its relations, while the reference's `probe` also carries `createdAt DateTime!`,
     `updatedAt DateTime!`, `deletedAt DateTime`, `createdBy Actor!`, `updatedBy Actor!`,
     `position Position!`, `searchVector TSVector`. That is 7 rows on `Probe` and the denominator behind
     the 92 `ProbeConnection`/`ProbeGroupByConnection` aggregate rows above, so this row gates them.
     Tracker task #146.
   One asymmetry met while building the fixture, worth its own look but not a surface row: `createOneField`
   pushes a system-side-effect backing index for the relation
   (`rust/crates/server/src/metadata/api/service.rs:895`), `deleteOneField` does not remove it, and
   `deleteOneIndex` refuses an index it flags as system-owned — so re-creating the same relation fails
   `INDEX_ALREADY_EXISTS` (`rust/crates/server/src/metadata/builders/index.rs:187`) until the orphan row is
   removed with SQL. A warm instance keeps serving the deleted field because `load_flat_maps` reads the
   workspace's flat maps through `metadata_cache`
   (`rust/crates/server/src/metadata/api/service.rs:140`), so this half must be measured on a cold instance.
11. **Custom-object field naming and reserved-field seeding — the 15 rows of item 10 are off the ledger,
   60 remain and they are not this surface.** Two emission sites changed, both inside this lane's
   ownership, and nothing else in `metadata/api` or `metadata/names.rs` was touched.
   - *Relation inverse name (8 rows).* The inverse's `name` now comes from the object that owns the
     forward relation — `parent_object.name_plural` for a MANY_TO_ONE, `parent_object.name_singular`
     otherwise (`rust/crates/server/src/metadata/api/service.rs:821-824`, consumed as the field name at
     `:876`) — taken directly when it is a valid field name, with the label derivation kept only as the
     fallback for a metadata name that is not one (`:826-836`). The caller-supplied `targetFieldLabel` is
     still what the inverse carries as `label` (`:877`), which is the reference's arrangement:
     `probe-fields-reference-2026-12-03.json` `referenceFieldLabels.probeInverseFields` pairs name
     `noteTargets` with label `Notes`, `agentChatThreadTargets` with `Chats`, and names `taskTargets`,
     `timelineActivities`, `attachments` the same way. Compounding it, `slugify`
     (`rust/crates/server/src/metadata/names.rs:534`) no longer lowercases its folded input, so
     `compute_metadata_name_from_label` (`:565`) keeps the boundaries `camel_case` needs;
     `is_valid_object_name_format` is exported at `:596`. Call sites checked before changing it: `slugify`
     has one caller (`names.rs:565`), and that one has the two label validators plus this branch — the
     golden vectors in `names.rs::tests` were rewritten case-preserving
     (`Rocket_Model`, `New_App`, `3D_Printer`, `R_D_Projects`, `ACCRUEL`) rather than loosened, and the
     forward side is unchanged because the field `name` still comes from the caller's `name`/`fieldName`
     and the object's `nameSingular`/`namePlural` derivation was not modified. The base artifact shows the
     old behaviour as `Probe.notetargets` / `.tasktargets` / `.timelineactivities` /
     `.agentchatthreadtargets` (`dto-field-extra`, reported at `query/entry/schema.rs:254`); those four and
     the four `dto-field-missing` pairs are all absent from the re-measure.
   - *Reserved system fields (8 specs now).* `normalize_create_action_entities`
     (`rust/crates/server/src/metadata/api/service.rs:2319`), which `metadata/api/handlers.rs:390` calls
     only on the metadata mutation path, seeds the reserved custom-object fields through
     `seed_reserved_system_fields` (call at `:2338`, definition `:2463`, specs `reserved_system_fields`
     `:2353`), and `fold_fields_into_object_creates` (`:2540`) moves a field create that belongs to a
     not-yet-created object into that object's create payload instead of leaving it as a standalone action
     (`object_field_names_in_batch` `:2438` is the dedupe that keeps a field the caller already named
     alone). `transpile_create_object` (`:472`) itself still builds only the `name` field
     (`:514` picks the identifier name). Standard objects are created through `standard_objects.rs`, not
     this path, and in the re-measure no `byKind` bucket grew, so the standard-object surface moved
     nowhere. The eighth spec, added after the batch-D merge, is `id` — UUID, non-null, `defaultValue`
     `"uuid"`; it is what carries the aggregate family for a custom object, because the aggregate rule
     runs over the object's field rows (`get-available-aggregations-from-object-fields.util.ts:24-75`,
     which skips only `FieldMetadataType.RELATION` at `:26-28`). Without it the port's
     `ProbeConnection` served 49 fields / 46 aggregates against the reference's 54 / 51; with it the
     measured pair is `54f/51a` and `ProbeGroupByConnection` `55f/51a` on both planes
     (`rust/parity/backend/relation-aggregate-idseed-2026-12-03.json` before leg,
     `relation-aggregate-idseed-after-2026-12-03.json` after leg, both captured with
     `rust/parity/backend/capture-relation-aggregates.py`). The seeded rows were also read one by one
     against the reference's `probe`: 14 field rows on each plane, and for all nine metadata names the
     type / `isSystem` / `isNullable` / `isUnique` quadruple agrees
     (`field-order-ref-probe-2026-12-03.json`, `field-order-port-probe-2026-12-03.json`). The DDL keeps
     one column per base name — `_probe` answers `id|uuid|NO`, `createdAt`, `updatedAt`, `deletedAt` once
     each (17 columns total), because a metadata row named for a base column reuses it
     (`workspace_migrations/runner.rs:1115` `BASE_COLUMN_NAMES`, `:1153` `is_base_column_field`,
     guard at `:1671`).
   Re-measure: `rust/parity/backend/api-surface-diff-2026-12-03-obj-field.json` +
   `-ledger.md`, produced by `RUN_LABEL=2026-12-03-obj-field bash rust/tools/differ-fidelity-run.sh`
   (lane-owned instance, both tokens minted by the script, `UI_PARITY.md` block synced by the same run).
   `totals.rows 517 → 420`, groups `208 → 196`, `dto-field-missing 153 → 60`, `dto-field-extra 4 → 0`,
   `coverage.core.dtoFields 14952/15226 (98.2%) → 15166/15226 (99.6%)`, `dataDerived` held at `0`.
   Second re-measure on the merged tip with the `id` spec:
   `rust/parity/backend/api-surface-diff-2026-12-03-obj-field-id.json` + `-ledger.md`, produced by
   `RUN_LABEL=2026-12-03-obj-field-id NUDGE_BIN=/tmp/nudge-target-obj-field-naming/debug/nudge-server
   bash rust/tools/differ-fidelity-run.sh` against `ab531388` (origin/main `da1faacb` merged in).
   `rows 420 → 163`, groups `196 → 66`, `dto-field-missing 60 → 50`,
   `coverage.core.dtoFields 15166/15226 (99.6%) → 15176/15226 (99.7%)`, `dataDerived 0`, `gaps 0`.
   The 420-row artifact's `dto-field-missing` breaks down as 50 `*TargetProbe` + 10 `*Id` aggregates
   (per-target tally of `api-surface-diff-2026-12-03-obj-field.json`), and the 163-row artifact's 50 rows
   are all `*TargetProbe` with zero `*Id` rows — so the seed closes the ten `id` aggregates and nothing
   else in that family. The other buckets fell to the arg-order, enum-order, error-contract and REST
   lanes merged in between; this lane is not credited for them.
   Port-side live evidence: `rust/parity/backend/obj-field-naming-port-verify-2026-12-03.json`
   (reproducer `rust/parity/backend/capture-obj-field-verify.py`, run against the lane instance on 3025).
   The re-seeded `probe` answers `attachments`, `taskTargets`, `timelineActivities`,
   `agentChatThreadTargets` with the supplied labels, and a scratch object made through the port's own
   `createOneObject` carries nine field rows — `id, name, createdAt, updatedAt, deletedAt, createdBy,
   updatedBy, position, searchVector` — with the reference's types and nullability (`id`/`createdAt`/
   `updatedAt`/`createdBy`/`updatedBy`/`position` non-null, `name`/`deletedAt`/`searchVector` nullable,
   matching `referenceFieldLabels.probeStandardFields` plus the `id` row). That run is
   `rust/parity/backend/obj-field-idseed-scratch-2026-12-03.json` (reproducer
   `rust/parity/backend/capture-obj-field-verify.py`, now against the lane instance on 3041, with the
   destroy corrected to the shape the port answers: `deleteOneObject(input:{id})` — the
   `filter:{id:{eq:}}` form the earlier artifact used is rejected as `Unknown argument "filter"`).
   Metadata rows round-trip clean: `core.objectMetadata` `556 → 556`, `core.fieldMetadata`
   `9559 → 9559`, `core.indexMetadata` `1850 → 1850`, and no orphan index row remains after the
   destroy (`core."indexMetadata"` has no `indexFieldMetadata` column — the check is
   `not exists (select 1 from core."objectMetadata" o where o.id = i."objectMetadataId")`, which
   answers `0`). The scratch table's own columns came back
   empty in that artifact because they were read in the same request cycle as the create; the
   duplicate-column invariant is instead evidenced twice — the DB test reads
   `information_schema.columns` for `_rocket` and requires exactly one column per base name
   (`service.rs:5679-5696`), and the re-seeded `_probe` answers 17 columns with a single
   `id|uuid|NO` (`workspace_2190d9uoeg8tjf8kgv258ik1y._probe`). The fixture changed with the rule:
   `seed-parity-fixture.py` now passes the display labels (`Attachments`, `Notes`, `Tasks`,
   `Timeline Activities`, `Chats`) instead of smuggling a plural into the label, so the naming path is
   exercised rather than hidden. The record-plane and label follow-ups ran on the same 3041 instance:
   `capture-record-plane.py` → `record-plane-idseed-2026-12-03.json`, `capture-record-surface.py` →
   `record-mutation-surface-2026-12-03.json`, `capture-record-strictness.py` →
   `record-plane-strictness-2026-12-03.json`, `capture-label-roundtrip.py` →
   `label-roundtrip-2026-12-03.json`. Tests live in `metadata::api::service::custom_object_field_naming_tests`
   (`service.rs:2628`, 6 tests) plus `names.rs:917`; non-vacuity was captured by flipping production code
   only — label-derived naming back to `compute_metadata_name_from_label(&target_field_label, true)`,
   the seed call to `seed_reserved_system_fields(&mut Vec::new())`, and `slugify` back to
   `fold_to_slug_characters(label).to_lowercase()` — which failed 7 of the 8 targeted tests with
   `noteTargetsOnTheProbeSide ≠ noteTargets`, `chats ≠ agentChatThreadTargets`, `probes ≠ probe`,
   `["name"] ≠ the eight-name order`, `0 ≠ 1` for the dedupe case, `notetargets ≠ noteTargets` and
   `rocket_model ≠ Rocket_Model`; the restored code answers `25 passed; 0 failed` on
   `metadata::names metadata::api::service`. For the `id` spec the flip was the spec itself
   (`reserved_system_fields` back to seven entries, no other edit): the unit test fails with
   `["name", "createdAt", …] ≠ ["name", "id", "createdAt", …]` and
   `create_one_object_persists_object_and_name_field_end_to_end` fails at `service.rs:5577` with
   `left: ["createdAt", "createdBy", "deletedAt", "name", "position", "searchVector", "updatedAt",
   "updatedBy"]` against the nine-name right side. Restored, `cargo test -p nudge-server --lib
   metadata::api::service` answers `44 passed; 0 failed` and `metadata::names` `19 passed; 0 failed`
   against an isolated `nudge_ofn_test` database on port 5444 and redis db 7 (the `--bins` leg is
   vacuous on this tree — 0 tests, exit 0 — because the bin target is a thin `main.rs`).
   Two integration hazards were checked against the rebased tree (`77ebad44`+`62b9507c` on
   `origin/main`), both by assertion rather than argument. (1) `transpile_create_object` already
   distinguishes `id` from `name` for `skipNameField` inputs: `identifier_field_name` is set at
   `service.rs:514` and used ONLY to derive the object's label identifier (`:515-519`, stored at
   `:568`); the caller's field action exists solely when the name field is not skipped (`:523`). So a
   `skipNameField` create reaches `normalize_create_action_entities` (`:2319`) with no field row at all
   and the seed contributes exactly one `id` row, while an ordinary create contributes `name` and the
   seed keeps its own eight names disjoint from it — `object_field_names_in_batch` (`:2438`) plus the
   skip at `:2498-2500` is what stops a double row when a caller names a field itself. Pinned by
   `a_skip_name_field_object_seeds_one_id_row_at_the_label_identifier` (one `id` row, eight rows total,
   no `name` row, and the object's label identifier equal to the seeded row's universal identifier) and
   `an_id_field_the_caller_already_created_is_not_seeded_again` (caller's `Identifier` label kept,
   `id_rows.len() == 1`, eight rows total). The DDL side cannot duplicate the column either:
   `workspace_migrations/runner.rs:1115` `BASE_COLUMN_NAMES`, `is_base_column_field` at `:1153` and the
   guard at `:1671` route a metadata row named `id` onto the base column, which is what the
   `_probe` information_schema check and the DB test assert. (2) `is_unique` is no longer a field of
   `ReservedSystemFieldSpec` (`:2342-2351` lists the eight knobs, none of them uniqueness) — every
   seeded row takes it from `..UniversalFlatFieldMetadata::default()`, whose `is_unique: false` is
   written at `metadata/flat/field.rs:157`, and the tests assert `vec![false; 9]` for the created rows
   and zero unique rows among the folded seeds. Neither plane exposes uniqueness for these rows:
   `core."fieldMetadata"` has no `isUnique` column and the reference's `probe` answers
   `isUnique: false` for its `id` row (`field-order-ref-probe-2026-12-03.json`).
   Open, measured here but not closed:
   - The 50 surviving `core/dto dto-field-missing` rows are one family: five aggregates
     (`countUniqueValues`/`countEmpty`/`countNotEmpty`/`percentageEmpty`/`percentageNotEmpty`) over
     `TargetProbe` on ten connection types — `NoteTargetConnection`/`NoteTargetGroupByConnection`,
     the same pair for `TaskTarget`, `Attachment`, `TimelineActivity`, `AgentChatThreadTarget` (10 rows
     per aggregate, tally in `rust/parity/backend/targetprobe-morph-2026-12-03.json`). They are not an
     emitter gap. The reference stores each `targetProbe` as `MORPH_RELATION` inside the object's own
     `target` morph group, and upstream's generator skips only `FieldMetadataType.RELATION`
     (`get-available-aggregations-from-object-fields.util.ts:26-28`), so a morph child receives the
     family; the port's fixture creates `targetProbe` as a plain `RELATION`/`MANY_TO_ONE`
     (`rust/tools/seed-parity-fixture.py:155-186`), which the port — like upstream — skips. Two-sided
     row capture: `targetprobe-morph-2026-12-03.json` answers `MORPH_RELATION` for all five reference
     targets and `RELATION` for the port's `targetProbe` while its sibling children are
     `MORPH_RELATION`. What is missing is creation, not emission: `transpile_create_field` branches on
     `FieldMetadataType::Relation` only (`service.rs:733`), and although
     `metadata/api/selection.rs:8751` and `:9226` declare `morphRelationsCreationPayload` /
     `morphRelationsUpdatePayload` on the create/update inputs, nothing consumes them. A further
     consequence measured in the same capture: the reference's morph children do carry the aggregate
     family, so once the payload is honoured the rows should close without touching the emitter.
   - Field row ORDER is not an observable axis on either plane. Reading
     `/metadata fields(filter:{objectMetadataId:{eq:…}})` for the reference's `probe` returns
     `updatedBy, timelineActivities, position, agentChatThreadTargets, createdBy, createdAt, id,
     noteTargets, searchVector, deletedAt, attachments, name, taskTargets, updatedAt` and the port
     returns `agentChatThreadTargets, updatedBy, timelineActivities, name, attachments, createdBy, id,
     taskTargets, updatedAt, deletedAt, noteTargets, searchVector, position, createdAt` — unsorted on
     both sides (`field-order-ref-probe-2026-12-03.json`, `field-order-port-probe-2026-12-03.json`),
     with `position` not even a field of the reference's `Field` type
     (`Cannot query field "position" on type "Field"`). The unit test therefore pins the order of the
     actions the port emits, not a wire ordering; the instrument has no dto field-order kind.
   - `searchVector` gets its column but no GIN index and no `searchFieldMetadata` row, unlike upstream's
     side-effect handler (`object-search-vector-on-create-side-effect-handler.service.ts:22-70` in the
     pinned checkout). The index half belongs to `metadata/builders/index.rs`, outside this lane.
   - Re-seeding a fixture hit an unrelated blocker, and the two cases are now separated. Deleting an
     object that OWNS relations leaves those relations' system-side-effect index rows behind: the old
     `probe` carried five `targetProbe` relations, and its `deleteOneObject` left five
     `core."indexMetadata"` rows that `deleteOneIndex` refuses
     (`metadata/api/handlers.rs:1322-1328`, `metadata/builders/index.rs:187`), so that fixture could
     only be re-created after direct SQL cleanup. A relation-free scratch object leaves nothing: the
     round-trip in `parity/backend/obj-field-idseed-scratch-2026-12-03.json` ends at
     `indexMetadata` `1850 → 1850`, and re-checking the shared parity database now answers zero
     `indexMetadata` rows whose `objectMetadataId` has no `objectMetadata` row (`select count(*) from
     core."indexMetadata" i where not exists (select 1 from core."objectMetadata" o where o.id =
     i."objectMetadataId")` → `0`). The defect itself is unfixed and stays open for the index owner.
   - Custom-object records are reachable now, which retires this bullet's earlier wording that the
     `probes` root answered `Column "id" does not exist on "probe"` (that error was the missing `id`
     row, and the table name was never the problem: `query/repository/table_shape.rs:91-97` resolves
     the stored `targetTableName = "DEPRECATED"` through `compute_object_target_table` to `_probe`,
     and `company` carries the same `DEPRECATED` value). Measured on the merged build with
     `parity/backend/capture-record-plane.py` → `record-plane-idseed-2026-12-03.json`:
     `createProbe(data:{name:…}){ id name position }` returns the record, `probes(first:5)` returns
     edges with `id`/`name`/`position`/`createdAt`/`updatedAt` and `totalCount`,
     `probe(filter:{id:{eq:…}})` reads the row back, `deleteProbe(id:…)` answers `deletedAt` (soft),
     rows `0 → 2 → 1 → 0` with the scratch rows removed by direct SQL so the fixture table is empty
     again. `capture-record-surface.py` → `record-mutation-surface-2026-12-03.json` compares the
     declared surface on both planes and finds it identical: `probes`
     `['first','last','offset','before','after','filter','orderBy']`, `probe` `['filter']`,
     `createProbe` `['data','upsert','shareWith']`, `updateProbe` `['id','data']`, `deleteProbe`
     `['id']`, and the `Probe` type's 14 field names identical as a set (again unordered, as the
     metadata `fields` listing is). `__type(name:"CreateProbePayload")` is null on both planes, so a
     create returns the record flat, and selecting an undefined subfield answers `nope: null` on both
     planes — the leniency matches. The record roots stay out of the metadata plane (`__type` on
     `/metadata` returns nothing for them on either plane, which is why the differ's op counts are
     unaffected).
   - Open record-plane row, not this lane's file: an undeclared argument is silently ignored by the
     port and is a user error on the reference. `{ probes(paging:{first:1}){ edges{ node{ id } } } }`
     returns rows on the port, where `paging` is not a declared argument of that root, and on the
     reference returns `{"data":{"probes":null},"errors":[{"message":"Argument not allowed: paging",
     "extensions":{"code":"BAD_USER_INPUT","subCode":"INVALID_QUERY_INPUT","userFriendlyMessage":
     "An error occurred."}}]}` (`parity/backend/record-plane-strictness-2026-12-03.json`,
     `capture-record-strictness.py`). The port has this message only for the group-by entry point
     (`query/entry/graphql.rs:1470-1487`, text at `:1484`); the record connection path picks its
     arguments by name (`query/entry/graphql.rs:1203-1204`, `:1321-1327`) and never rejects the rest,
     so the one-line change is an allowlist over the declared record-root arguments emitting the same
     `Argument not allowed: {name}` text.
   - Open record-plane row: `position` for a custom-object record. Three sequential `createProbe`
     calls on a table that already held three rows land at `-3`, `-4`, `-5` (the first three on the
     same table were `0`, `-1`, `-2`), i.e. each new record takes `min(existing) - 1`, while the
     reference's single stored probe row has `position: 0`
     (`record-plane-strictness-2026-12-03.json`). A reference create sequence cannot be captured (the
     reference is read-only), so this is an open measurement rather than a verdict. The write-side
     `_positionFirstIndex`/`_positionLastIndex` injection is at `query/runner/create.rs:116-123`.
   - The labels of the eight seeded rows equal the live reference's labels, nine of nine, so the
     question this bullet used to leave open is settled for the port's side of it:
     `capture-label-roundtrip.py` → `label-roundtrip-2026-12-03.json` creates a scratch object on the
     port through `createOneObject(input:{object:{…}})`, reads
     `fields(filter:{objectMetadataId:{eq:…}}){ name label type isSystem isNullable }` and destroys it
     with the port's own `deleteOneObject(input:{id:…})` (visible objects `38 → 38`); against the
     reference's stored capture (`probe-fields-reference-2026-12-03.json`,
     `referenceFieldLabels.probeStandardFields`) every pair matches — `id ID`, `name Name`,
     `createdAt Creation date`, `updatedAt Updated at`, `deletedAt Deleted at`,
     `createdBy Created by`, `updatedBy Updated by`, `position Position`,
     `searchVector Search vector`. The unit test pins the eight system triples at
     `service.rs:3016-3023`. Worth recording because the pinned checkout disagrees with the running
     reference on one of them: `build-reserved-system-flat-field-metadatas-for-custom-object.util.ts:14-100`
     carries `Last update` where the reference's own `probe.updatedAt` answers `Updated at`; the port
     follows the reference.

## Provider / webhook / OAuth-server REST routes (lane `feature/provider-routes`, 2026-12-03)

The API-surface differ listed 22 `route-missing` paths: 9 `/webhooks/*`, 8 `/auth/*`
connection-provider endpoints, and 5 `/oauth/*` dynamic-registration/token-server routes.
They are now registered in `crates/server/src/routes/{provider_webhooks,connection_provider,
oauth_server}.rs` (mounted in `routes/mod.rs`). Every path was measured on both the read-only
reference (`127.0.0.1:3001`) and this lane build (`127.0.0.1:3010`), unauthenticated and with a
minted token, redirects disabled. Captures and the per-case verdict table live in
[parity/backend/provider-routes-2026-12-03/](parity/backend/provider-routes-2026-12-03/README.md)
— 32 cases, 0 status/envelope/header/redirect divergences after normalizing the config-dependent
origin and workspace id. 22 unit tests pin the exact code each handler returns.

Open rows (documented in that README): the framework-level malformed-JSON `400` body-parser text
(V8-specific, common to every JSON route), the credential-gated success branches (Stripe event
handling, Gmail/Graph notification persistence, SES allowlist matching, DCR `201` registration
success — deliberately not probed to avoid writing a row to the read-only reference), and the
deep `/auth/apps` authorize/callback branches that need a provisioned app connection.

### Measured checkpoints (2026-12-03, the re-measure on 733eb3ed with the fixed route collector)

Re-measured with `rust/tools/differ-fidelity-run.sh` (`RUN_LABEL=2026-12-03-postbatchC`, dedicated
port instance on `NUDGE_PORT=3021` with `NUDGE_FRONTEND_DIST`, both tokens re-minted by the script)
against the build from this merged tree (binary `rust/target/debug/nudge-server`, `cargo build -j 2
-p nudge-server --bins`, exit 0). Artifacts:
`parity/backend/api-surface-diff-2026-12-03-postbatchC.json` and `-ledger.md` (208 groups). The
reference is read as the brief allows (authenticated `/metadata` + core `/graphql` introspection,
rejected-by-construction payloads, GET probes); the reference database was not written.

Headline: **484 rows, all API-derived (dataDerived 0, gaps 0), 208 groups.**

| leg | operations | arguments | argument order | DTO fields | DTO types |
| --- | --- | --- | --- | --- | --- |
| `/metadata` | 477/477 (100.0%) | 569/569 (100.0%) | 44/92 (47.8%) | 3777/3777 (100.0%) | 356/356 (100.0%) |
| core `/graphql` | 534/534 (100.0%) | 1296/1296 (100.0%) | 192/268 (71.6%) | 14952/15226 (98.2%) | 534/534 (100.0%) |

Enum value lists compared per reference `ENUM`: `metadata` 37/110 identical (73 rows), `core` 21/21
identical (0 rows). Error battery: 42 cases executed, 7 differ. `__`-prefixed meta fields excluded
on both legs; the reference leg drops 8 names on `/metadata` and 8 on core, the port drops 0.

By kind: `dto-field-missing` 153, `arg-order` 124, `enum-value-order` 72, `route-missing` 47,
`route-extra` 38, `dto-field-type` 15, `op-extra` 6, `error-message` 6, `dto-field-extra` 4,
`error-extensionKeys` 4, `error-code` 3, `error-hasData` 3, `union-unvalidated` 2,
`introspection` 1, `union-absent` 1, `enum-value-missing` 1, `error-http` 1,
`error-userFriendlyMessage` 1, `error-httpExtension` 1, `error-subCode` 1.

Delta against the stale 308-row artifact
(`parity/backend/api-surface-diff-2026-12-03-postbatch.json`): that artifact measured a **pre-batch-B
tree** — its tip `9b1c3e26` is not an ancestor of the merged base `origin/main` `733eb3ed` — so its
80 `route-missing` rows counted the discovery module, `/oauth/*`, `/webhooks/*` and `/auth/apps/*`
clusters that main already registers, and it carried neither the argument-order leg nor the enum
leg. Rows 308 → 484, groups 79 → 208, apiDivergences 234 → 484, dataDerived 74 → 0,
route-missing 80 → 47, error battery 40/5 → 42/7, core ops 520/534 → 534/534, core args
1262/1262 → 1296/1296, core DTO fields 14779/14949 → 14952/15226. The added rows are the two legs
the stale run did not measure (`arg-order` 124, enum `73`+`1`) minus the 33 routes that are no
longer missing.

**Route-missing 80 → 47.** 33 paths left the set because the merged `collect_port_routes()` now
expands `any(...)` combinators and reads `.merge(...)` sub-routers, and batch B landed the routes.
Where each is now registered: `/auth/apps/{authorize,callback,custom/callback}`
`routes/connection_provider.rs:14,15,17`; `/auth/google-apis`, `/auth/google-apis/get-access-token`,
`/auth/microsoft-apis`, `/auth/microsoft-apis/get-access-token`, `/auth/oauth-propagator/callback`
`routes/connection_provider.rs:20,25,31` (and the get-access-token children); `/oauth/{token,revoke,
introspect,register,register/{clientId}}` `routes/oauth_server.rs:16-20`; the 9 `/webhooks/*`
(stripe, google/{calendar,messaging}, microsoft/{calendar,messaging}, messaging/resend,
messaging/ses/{inbound,outbound}, workflows/{workspaceId}/{workflowId})
`routes/provider_webhooks.rs:15-23`; `/client-config`, `/open-api/core`, `/open-api/metadata`,
`/app/billing/credits`, `/app/billing/charge`, `/mcp` and the 5 `/.well-known/*`
`routes/discovery/mod.rs:37-54`. None of the 47 remaining were absent from the stale set (0 newly
flagged), so the drop is entirely the collector fix plus the merged routes.

The 47 break into **38 `/rest/*` sub-paths** (collections `/rest/{apiKeys,webhooks}`,
`/rest/metadata/{apiKeys,webhooks,fields,objects,views,viewFields,viewFilters,viewFilterGroups,
viewGroups,viewSorts,pageLayouts,pageLayoutTabs,pageLayoutWidgets}`, their `/:id` children,
`/rest/dashboards/:id/duplicate`, `/rest/ai-front-components/drafts/:draftId[/preview-error]`,
`/rest/front-components/:frontComponentId`, `/rest/front-component-shared-dependencies/:applicationId`,
`/rest/sdk-client/{metadata,:applicationId/:moduleName}`, `/rest/ai/generate-text`) and **9 non-`/rest`
paths** (`/emailing/{c,o}/:token`, `/emailing/unsubscribe`, `/emailing/unsubscribe/{all,preferences}`,
`/apps/connections/{get,list}`, `/application-registration-claim/github/callback`,
`/cloudflare/custom-hostname-webhooks`).

**Correction to the earlier "instrument change only" premise (the port does NOT serve these).** The
port mounts REST as one wildcard `Router::new().route("/{*path}", any(rest_endpoint))`
(`query/entry/rest.rs:78`), and `dispatch_rest` resolves `path[0]` as a *workspace data object*
(`rest.rs:446`, failure text `rest.rs:168`) and rejects any path deeper than three segments or with a
non-`restore` third segment (`rest.rs:455`). Measured on a booted instance of this tree (port
`:3021`, token for workspace `225e7928-607e-438c-b6c2-950a7b675206`, read-only GET): `/rest/companies`
→ 200 `{"data":{"companies":[…]}}` and `/rest/dashboards` → 200 (data objects ARE served), but
`/rest/apiKeys`→400 `object 'apiKeys' not found`, `/rest/webhooks`→400 `object 'webhooks' not found`,
`/rest/metadata/{fields,views}`→400 `object 'metadata' not found`, `/rest/ai/generate-text`→400
`object 'ai' not found`, `/rest/sdk-client/metadata`→400 `object 'sdk-client' not found`, and
`/rest/dashboards/00000000-0000-0000-0000-000000000000/duplicate`→400 `Query path '/rest/…' invalid`.
So each reference `/rest/<controller>` row is a real registration gap, not a collector artifact: the
wildcard answers the *shape* only for data objects and 400s the reference's dedicated controllers.
The same read holds for the non-`/rest` rows — `routes/mod.rs:64` `not_found_fallback` returns the
SPA `index.html` (200) for them, so the port's 200 is a shell, not a handler.

**Three-bucket classification of the 85 ownerless REST rows (route-missing 47 + route-extra 38),
measured read-only on the live reference (`:3001`, token in `/tmp/ref-probe-token.json`, workspace
`146e25fe-…`; no reference write) and on this port tree.**

*Bucket (a) — real upstream routes the port must implement: all 47 route-missing.* Every flagged path
is a mounted reference controller (200 with a token, auth-guarded 403, or a Nest JSON `Cannot GET`
where the real method is POST), so none is a phantom. Sub-split by ownership:

| sub | rows | paths (reference method → measured reference response) | owner |
| --- | --- | --- | --- |
| a1 | 30 | `/rest/{apiKeys,webhooks}` + `/rest/metadata/{apiKeys,webhooks,fields,objects,views,viewFields,viewFilters,viewFilterGroups,viewGroups,viewSorts,pageLayouts,pageLayoutTabs,pageLayoutWidgets}` + `/:id` (GET/POST/PATCH/PUT/DELETE → GET 200 JSON: `/rest/metadata/fields`→`{"data":{"fields":[…]}}`, `/rest/metadata/objects`→`{"data":{"objects":[…]}}`, `/rest/metadata/views`→`{pageInfo,…}`, `/rest/apiKeys`→`[]`, `/rest/webhooks`→`[]`) | in-flight lane `feature/rest-metadata-crud-lane` tip `86d2121b` (batch-ready, **not merged** in this tree — `crates/server/src/rest_metadata/` absent) — NOT a new handoff; rows close on that merge |
| a2 | 8 | `/rest/ai/generate-text` (`ai-generate-text.controller.ts:42,76` POST; ref unauth 403); `/rest/sdk-client/metadata` + `/rest/sdk-client/:applicationId/:moduleName` (`sdk-client.controller.ts:34,59,75` GET; ref 200 `application/javascript` — the generated SDK bundle, not JSON); `/rest/dashboards/:id/duplicate` (`dashboard.controller.ts:16,32` POST); `/rest/front-components/:frontComponentId` (`front-component.controller.ts:40,55` GET `@Res`); `/rest/front-component-shared-dependencies/:applicationId` (`front-component-shared-dependencies.controller.ts:37,65` GET `@Res`); `/rest/ai-front-components/drafts/:draftId` (`ai-front-component.controller.ts:29,50` GET `@Header no-store`) + `/drafts/:draftId/preview-error` (`:63` POST) | open, no lane |
| a3 | 9 | `/application-registration-claim/github/callback` (`application-registration-claim.controller.ts:23,32` GET `@PublicEndpointGuard`; ref 302 `text/plain` → `/settings/developers?errorMessage=Token+invalid`); `/apps/connections/{get,list}` (`application-connections.controller.ts:32,44,61` POST `@HttpCode 200`; ref GET→404 `Cannot GET`, method is POST); `/cloudflare/custom-hostname-webhooks` (`dns-cloudflare.controller.ts:16,24` POST `@CloudflareSecretMatchGuard`; ref GET→404 `Cannot GET`; `CloudflareModule` imported unconditionally `core-engine.module.ts:125`); `/emailing/unsubscribe` (`unsubscribe.controller.ts:55,93,115` GET+POST; ref GET→400 `text/html` unsubscribe page); `/emailing/unsubscribe/{all,preferences}` (`:196,151` POST; ref GET→404 `Cannot GET`); `/emailing/{c,o}/:token` (`campaign-tracking.controller.ts:39,47,86` GET `@Redirect`/`@Res`, public) | open, no lane |

All a2/a3 rows are recorded against `routes/mod.rs:29` (the top router that registers no matching
handler). Controller paths are relative to the pinned upstream
`/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server/src`. POST-only routes were
not POST-probed (reference is read-only); their method comes from the `@Get`/`@Post` decorator and is
corroborated by the Nest `Cannot GET` JSON 404 on the GET probe.

*Bucket (b) — SPA-shell / catch-all false positive: 1 row.* Route-extra `/rest` is attributed by the
collector to `#[cfg(test)] fn test_router` in `api_rate_limit/middleware.rs:244` (a test-only mount,
not production). Zero route-missing rows belong here: on the port the 200 for non-`/rest` paths is the
`routes/mod.rs:64` SPA fallback, but the reference proves each is an API route, so those are real gaps
(a), not a shell misread; and the `/rest/*` wildcard's 403/400 is `rest_endpoint` answering without a
matching controller, again a real gap.

*Bucket (c) — config/licence-gated on the probed instance: 0 rows.* None of the 47 was disabled on the
instance measured — each returned a live controller response (200 with a token, 403 auth-guard, or a
Nest JSON `Cannot GET`), never a Next/Express shell or a 404-for-the-correct-method. The Cloudflare and
AI controllers are imported unconditionally (`core-engine.module.ts:125`; `ai-generate-text.controller.ts`
mounted at `/rest/ai`), so their absence here is a port gap rather than an upstream feature flag.

*Separate outcome — the 37 `/auth/*` route-extras (additive port-only, keep):* these fit none of
(a)/(b)/(c). They are port-only REST transport the port's own front-app and the harness call, so they
are kept, not deleted. Per authenticated introspection,
the reference exposes **no core `/graphql` mutation** for any of them — the reference core plane
declares 418 mutations / 116 queries, none auth-adjacent (capture `/tmp/ref-core-roots.json`) — the
capability lives on the reference **`/metadata`** GraphQL plane instead (capture
`/tmp/ref-meta-roots.json`, 309 mutations / 163 queries). Route → reference `/metadata` operation:
`/auth/check-user`→`checkUserExists`(Q); `/auth/sign-up`→`signUp`(M); `/auth/me`→`currentUser`(Q);
`/auth/login-token`→`getLoginTokenFromCredentials`(M); `/auth/tokens`→`getAuthTokensFromLoginToken`(M);
`/auth/token`→`renewToken`(M); `/auth/sign-out`→`signOut`(M); `/auth/sso/exchange-token`→
`getAuthTokensFromSSOExchangeToken`(M); `/auth/verify-email`→`verifyEmailAndGetLoginToken`/
`verifyEmailAndGetWorkspaceAgnosticToken`(M); `/auth/resend-email-verification-token`→
`resendEmailVerificationToken`(M); `/auth/email-password-reset-link`→`emailPasswordResetLink`(M);
`/auth/validate-password-reset-token`→`validatePasswordResetToken`(Q); `/auth/update-password-via-reset-token`→
`updatePasswordViaResetToken`(M); `/auth/workspace-invitations`→`findWorkspaceInvitations`(Q)/
`sendInvitations`(M); `/auth/workspace-invitations/resend`→`resendWorkspaceInvitation`(M);
`/auth/workspace-invitations/delete`→`deleteWorkspaceInvitation`(M); `/auth/workspace-invitations/accept`→
`signUpInWorkspace`(M); `/auth/workspace-invite-hash-valid`→`checkWorkspaceInviteHashIsValid`(Q);
`/auth/workspace-from-invite-hash`→`findWorkspaceFromInviteHash`(Q); `/auth/api-keys`→`createApiKey`(M)/
`apiKeys`(Q); `/auth/api-keys/token`→`generateApiKeyToken`(M); `/auth/api-keys/revoke`→`revokeApiKey`(M);
`/auth/otp/provision`→`initiateOTPProvisioning`(M); `/auth/otp/provision-user`→
`initiateOTPProvisioningForAuthenticatedUser`(M); `/auth/otp/verify`→`getAuthTokensFromOTP`/
`verifyTwoFactorAuthenticationMethodForAuthenticatedUser`(M); `/auth/otp/tokens`→`getAuthTokensFromOTP`(M);
`/auth/otp/recovery/tokens`→`getAuthTokensFromTwoFactorAuthenticationRecoveryCode`(M); `/auth/otp/backup-codes`→
`generateTwoFactorAuthenticationBackupCodes`(M); `/auth/otp/backup-codes/status`→
`twoFactorAuthenticationBackupCodeStatus`(Q); `/auth/otp/method/delete`→
`deleteTwoFactorAuthenticationMethod`(M); `/auth/otp/recovery/generate`→
`generateTwoFactorAuthenticationRecoveryCode`(M); `/auth/impersonate`→`impersonate`(M);
`/auth/impersonation/tokens`→`getAuthTokensFromLoginToken`(M, impersonation branch); `/auth/stop-impersonation`→
`stopImpersonation`(M); `/auth/workspace/activate`→`activateWorkspace`(M). Two are ambiguous against a
single reference op: `/auth/workspace` (nearest `currentWorkspace`(Q) / `signUpInNewWorkspace`(M)) and
`/auth/roles` (nearest `getApiKeyRoles`(Q)); recorded as such. `/auth/*` file:line spans
`auth/account_tokens.rs:58-95`, `auth/routes.rs:21-31`, `auth/sso.rs:135`, `auth/two_factor.rs:1845-1853`,
`auth/workspace_lifecycle.rs:1575-1579`. The `/rest` extra is attributed by the collector to a stub
router in `api_rate_limit/middleware.rs:244` (a test helper); the production mount is the `/{*path}`
wildcard at `query/entry/rest.rs:78`, and the reference exposes no literal GET `/rest`.

**`rest.summary.unparsedRouteCalls` holds exactly one entry: `routes/provider_webhooks.rs` parsed 17 /
sites 18** — the variable path inside the test module at `routes/provider_webhooks.rs:295`
(`for path in ["/webhooks/messaging/ses/inbound", ".../outbound"] { Router::new().route(path, …) }`).
Nothing else, consistent with the 18/17 premise, so no new instrument blind spot was found in this
run. REST enumeration counts: portDeclared 86, referenceDeclared 93 (31 templated), probed 63,
pairedTemplated 8, referencePrefixes 12, referenceServesOutsideControllers `["/graphql"]`.

Still open across the surface: the 153
`dto-field-missing` and 15 `dto-field-type` rows on the core DTO leg, and the 47 bucket-(a) route-missingpaths — of which 30 (`/rest` CRUD plane) close on the `feature/rest-metadata-crud-lane` merge and 17
(8 `/rest` bespoke + 9 non-`/rest`) remain open pending a port router; the `/rest` route-extra is the
`#[cfg(test)]` test-router artifact, not a gap. The 153 `dto-field-missing` are the seeded-fixture
aggregate family measured live: **103 over the `Probe` object** (`Probe` 11 / `ProbeConnection` 46 /
`ProbeGroupByConnection` 46) and **50 `*TargetProbe` relation-aggregates** (`countEmpty/countNotEmpty/
countUniqueValues/percentageEmpty/percentageNotEmptyTargetProbe` across the five targets); attributed to
`transpile_create_object` seeding only `name` (`metadata/api/service.rs:522`) plus fixture/cache state —
the earlier blanket "aggregate family never generated over a relation" attribution is withdrawn
(`rust/parity/backend/relation-aggregate-contract-2026-12-03.md`); owned by items 9–10 / tracker #146,
not by this REST pass.

That same run counted 124 `arg-order` rows and 72 `enum-value-order` rows. Both families measured a
pre-merge tree against a pre-merge instance (the port leg pointed at a server started before
`2639418e`/`e741b3e6` landed), and item 6a records the counts from an instance built from the merged
tree: `arg-order` 0 rows, `enum-value-order` 0 rows, one `enum-value-missing` row on
`PageLayoutTabLayoutMode` owned by tracker #140.

## enum-rich-types lane — `core/dto` enum rows are graphql.rs-bound (measured 2026-12-03, tracker #149)

The 15 `core/dto dto-field-type` rows of family `enum-flattened-to-string` and the 6 lane-attributed
`core/dto dto-field-missing object-field` rows (all on the runtime `Probe` custom object) cannot be
closed from the lane-owned files (`metadata/api/collections.rs`, `metadata/api/handlers.rs`,
`metadata/api/events.rs`, `standard_objects/definitions.rs`). The differ's `portFileLine` for these
rows is a token-index heuristic (`api-surface-diff.py:line_for` 758-784): it reports the first quoted
occurrence of the field name across `INDEX_FILES`, not the emission site (e.g. `MessageParticipant.role`
→ `collections.rs:25` is the `"role"` string in `TRACKED_COLLECTIONS`; the four `status` rows collapse
to `events.rs:509`, a unit-test literal). Grep of all four lane files for `schema_type_specs`,
`output_type`, `declared_object_type`, `FieldMetadataType::Select`, and any of the 15 `*Enum` names is
empty, and the earlier "core rich type shapes" cluster (`7978a1ea`, `cc784f0a`) edited `graphql.rs`,
not these files.

Root cause of the 15 enum rows: `query/entry/graphql.rs:4751-4806`, the `output_type` match inside
`schema_type_specs`, has no `FieldMetadataType::Select` arm, so Select falls through to
`_ => scalar_type(graphql_scalar_name(...))` and `graphql_scalar_name` (`graphql.rs:5001`) returns
`"String"`. The enum TYPE is already emitted in the same function (`graphql.rs:4922-4935`) and the
create/update inputs already use `record_enum_type_name` (`schema.rs:1043-1046`) — only the object
field's output type is flattened. A single arm closes all 15 (the 13 lane-attributed + `direction`
@selection.rs + `stage` @service.rs share this cause):

    FieldMetadataType::Select => declared_object_type(
        field,
        &super::schema::record_enum_type_name(&object.name_singular, &field.name),
    ),

`record_enum_type_name` reproduces all 15 reference names, and `declared_object_type` follows
`field.is_nullable` (`Task.status` is nullable → `TaskStatusEnum`; the rest non-null → `…Enum!`). The
owner must also prove the enum read + filter round-trip against the runner (this port has broken
enum-vs-text select writes before).

Two-sided core `/graphql` introspection captured live (reference `ws-17jjf9u2…:3001`, port `:3000`,
whose `graphql.rs` is byte-identical to this base): all 13 fields report `String` on the port against
the reference's named enum. Artifacts:
`rust/parity/backend/enum-rich-types-2026-12-03/` (`findings.md`, `two-sided-verdict.md`,
`enumrich-{ref,port}-types*.json`, `enumrich-{ref,port}-probe.json`).

The 6 `Probe` `dto-field-missing object-field` rows are a separate cause and outside the lane files:
`Probe` is a runtime custom object (not a `StandardFieldDefinition`), and per the integrator's
`project-ledger-2026-12-03` notes they root to `metadata/api/service.rs:522` (`transpile_create_object`
seeds only `name`), `service.rs:820` (inverse relation named from label vs object-plural) and
`query/entry/schema.rs:1231/1713` (relation aggregates skipped) — and are "NOT provable on the live
reference" (its `flatObjects` returns only `isSystem` objects), so they need a non-reference instance.

No `.rs` was changed (graphql.rs is off-limits to this lane and is concurrently owned by
`feature/arg-order`, which edits the same `schema_type_specs` for argument order).

## Workflow step runner — WAIT_FOR_EVENT and PICK_RECORD dispatched (lane `feature/workflow-steps`, measured 2026-12-03)

Before this lane the runner reached 14 of the 23 declared action types and nine fell through to the
`other =>` arm at `crates/server/src/workflow/actions/live.rs:811`, which writes
`"<TYPE> action execution is not available in this build"`. Two of the nine are ported here. Sixteen
types now resolve; the fall-through list is exactly:

`CODE`, `LOGIC_FUNCTION`, `MCP_TOOL`, `SEND_CHAT_MESSAGE`, `CREATE_CALENDAR_EVENT`, `AI_AGENT`,
`CLASSIFY` — asserted verbatim for `SEND_CHAT_MESSAGE` by
`crates/server/src/workflow/actions/live.rs:1311` (`a_live_step_of_an_unported_type_reports_the_build_gap`).

### WAIT_FOR_EVENT

`crates/server/src/workflow/actions/live.rs:809` dispatches to `run_wait_for_event`
(`live.rs:531`), which delegates to `wait_for_event_action_output`
(`crates/server/src/workflow/actions/exec.rs:1619`). The leg resolves `settings.input` through
`resolve_step_input` against `run_context(machine)` (`exec.rs:85`, the same stepId → `info.result`
map upstream builds in `twenty-shared/src/workflow/utils/getWorkflowRunContext.ts`), then writes the
wait object with the reference's keys in the reference's order: `type`, `eventName`, `recordId`,
`updatedFields`, `expiresAt` (`exec.rs:1619-1687`). Optional keys are absent, not null, when the
reference omits them: an empty or unresolved `recordId`, an empty `updatedFields`, and a `timeout`
that totals zero (`exec.rs:1658-1684`). `expiresAt` is `new Date(now + ms).toISOString()` rendered
through `iso_from_epoch_ms` (`exec.rs:1591`), which prints the three-digit millisecond UTC form and
falls back to JS's own `Invalid Date` token where the addition leaves the representable range.

Refusals, with the reference's wording: `'Step is not a wait for event action'` /
`INVALID_STEP_TYPE` (`exec.rs:1558`), `"The record to wait for resolved to no record"` when the input
declared a `recordId` that resolves away (`exec.rs:1559`), and
`Invalid event to wait for: "<name>"` for a name outside `<object>.<created|updated|deleted|upserted>`
(`exec.rs:1562`, `exec.rs:1567` — the object-name grammar is the upstream
`wait-for-event-name-pattern.constant.ts` pattern, including its `[a-z][a-zA-Z0-9]*` subject). The
duration arithmetic — truthiness before coercion, `null` as 0, non-integer parts refused, one-year
ceiling — is `compute_workflow_duration_in_ms` (`exec.rs:1598`) against upstream
`utils/compute-workflow-duration-in-ms.util.ts`.

The output is `ActionOutput::suspended(wait)` (`exec.rs:1686`): result absent, error absent. The
machine's handling of a suspended step — status PENDING and the run held open — is pinned on main by
`crates/server/src/workflow/runner/tests.rs:152` and `runner/tests.rs:778`.

### PICK_RECORD

`live.rs:810` dispatches to `run_pick_record` (`live.rs:620`). `pick_record_plan` (`exec.rs:1722`)
resolves the input the same way and keeps upstream's condition order and its two failure classes:
`!isNonEmptyString(objectName) || !Array.isArray(recordIds)` and an empty array are RETURNED error
objects (`exec.rs:1748`, `exec.rs:1752`), which the reference retries, so the port reports them with
`ActionOutput::system_failure` (`live.rs:623`, `live.rs:660`, `live.rs:667`); only a thrown
`WorkflowStepExecutorException` — the wrong step type — becomes `is_user_error` (`live.rs:624`,
matching `is_defined(actionOutput.error) && !actionOutput.isUserError` in upstream
`workflow-executor.workspace-service.ts`). Messages are verbatim: `Pick record action received invalid
input`, `… has no candidate records`, `… could not find any of the candidate records`, `… is missing
its load balancing configuration`, `… failed to count related records` (`exec.rs:1689-1696`).

Candidates come from `find_many` with `{ id: { in: recordIds } }` and `first: 200`
(`live.rs:633`, `live.rs:644`, `QUERY_MAX_RECORDS`), then `order_records_by_id` (`exec.rs:1779`) sorts by
`String(record.id)`. Strategy: `LOAD_BALANCED` counts related records with `group_by` over
`loadBalance.objectNameSingular` grouped by `loadBalance.fieldName` → `{ id: true }` and takes the
strict-smallest count, ties keeping the earlier ordered candidate (`live.rs:536`, `exec.rs:1786`);
`ROUND_ROBIN` reads a Redis cursor through `round_robin_cursor` (`live.rs:593`), which is the
reference's `cacheStorageService.incrBy(key, 1)` + `expire(key, 90 days)` under the key
`nudge:module:workflow:pick-record:round-robin:<workspaceId>:<stepId>` (`exec.rs:1700`,
cache key shape from `get-cache-storage-key.util.ts`), and indexes `(nextCursor − 1) % count`
(`exec.rs:1806`); anything else draws `Math.floor(Math.random() * n)` (`live.rs:689`).

### Capture legs, and which are one-sided

- Reference read side, live today: `rust/parity/workflow/reference-action-contract-2026-12-03.json`
  from `rust/parity/workflow/capture-reference-action-contract.py` (introspection only, no mutation
  sent). `WorkflowActionType` resolves as ENUM with 23 values in server order, and the port's
  declaration order matches it position for position (`orderEqual: true`, both lists empty for
  `referenceOnly` / `portOnly`). The same file records that no step-settings contract exists on the
  read side: `WorkflowStepSettings`, `WorkflowActionSettings`, `WorkflowStep`, `WorkflowStepInput`,
  `WaitForEventActionInput`, `PickRecordActionInput` all come back unresolved, because the reference
  stores step input as JSON.
- Upstream TypeScript is therefore the only source for the output shape and the failure wording of
  both types. Files cited above; `modules/workflow/workflow-executor/workflow-actions/`
  `wait-for-event/wait-for-event.workflow-action.ts`, `record-crud/pick-record.workflow-action.ts`,
  `utils/compute-workflow-duration-in-ms.util.ts`.
- Execution is ONE-SIDED. Creating or running a workflow writes to the read-only reference
  (`http://127.0.0.1:3001`), so no reference-side run was captured and no parity claim below rests on
  one. What exists is port-side execution over our own instance:
  `crates/server/src/workflow/actions/live.rs:821-1345` (`mod live_step_db_tests`, 10 tests, gated on
  `NUDGE_TEST_DATABASE_URL` + `TEST_REDIS_URL`) and the pure legs in
  `crates/server/src/workflow/actions/tests.rs:1790-2237`.
- `String(a.id).localeCompare(String(b.id))` versus byte ordering: measured, not assumed.
  `rust/parity/workflow/measure-locale-compare-order.mjs` and its output
  `rust/parity/workflow/locale-compare-order-2026-12-03.json` report `uuidFixtureEqual: true`,
  `random4000Equal: true`, `mixedEqual: false`, `firstDifferenceIndex: -1` on Node v24.18.0 /
  `en-US`. So the byte sort is equivalent for UUID-shaped ids and DIVERGES for a candidate list
  holding non-UUID string ids; the port has no `localeCompare` equivalent.

### Open rows this lane leaves

1. No `workflowStepWait` persistence exists anywhere in the port (`grep -rn "workflow_step_wait\|fn arm"`
   over `crates/server/src` returns nothing), so an armed EVENT wait can never be resolved by a record
   event. Upstream arms it in `workflow-executor.workspace-service.ts` through
   `WorkflowStepWaitWorkspaceService.arm`. `WaitForEvent` stops the run correctly and resumes nothing.
2. `delay_action_output` (`exec.rs:1152`) and `form_action_output` (`exec.rs:1158`) return
   `success({})` together with a `wait`, so `should_process_next_steps()` advances past an armed wait
   where the reference holds the step PENDING. `DELAY` also emits epoch-millisecond `resumeAt` where
   upstream emits an ISO-8601 string and ignores `delayType`. Not touched by this lane.
3. `assertActionTypeEnabled` (feature-flag / permission gating per action type, e.g.
   `IS_AI_CHAT_INBOX_ENABLED` at `crates/server/src/workflow/actions/action_type.rs:120`) is declared
   but has no caller in the dispatch path.
4. `SEND_CHAT_MESSAGE` — blocked on merged code, not on effort. Upstream
   `workflow-actions/send-chat-message/send-chat-message.workflow-action.ts:26-31` injects
   `AgentCallerConversationService`, `WorkflowRunInboxSenderWorkspaceService`,
   `WorkflowStepWaitWorkspaceService`, `WorkflowExecutionContextService`, and its four-way delivery
   switch (`:115-134`) needs `DELIVERED`/`DISMISSED`/`AWAITING`/`ANSWERED` from a thread+message write
   path with idempotency keys. The port's `crates/server/src/ai/` is `access.rs`, `credits.rs`,
   `errors.rs`, `mod.rs`, `thread.rs` (1,889 lines); `thread.rs` exposes only
   `chat_thread_json` / `chat_thread` (`ai/thread.rs:27`, `ai/thread.rs:69`) — a read query, no send,
   no message insert. Missing: the conversation send, the run-sender lookup, the step-wait arming
   (row 1), and the ANSWER wait resume. Not implemented.
5. `CREATE_CALENDAR_EVENT` — blocked. Upstream is tool-backed
   (`workflow-actions/create-calendar-event/create-calendar-event.workflow-action.ts:20-30`) over
   `engine/core-modules/tool/tools/calendar-tool/create-calendar-event-tool.ts:25-29`, which injects
   `CalendarEventComposerService`, `CreateCalendarEventService`, `I18nService`. The port has the
   `calendarEvent` object definition (`standard_objects.rs`, `workflow/actions/settings.rs`) but no
   composer, no create service, no i18n, and no message-participant chain; `grep -rn "composer"` over
   `crates/server/src/workflow` and `query/runner` returns nothing. Not implemented.
6. `AI_AGENT`, `CLASSIFY`, `McpTool` — blocked on the same missing dependency: an LLM provider and
   agent/turn persistence, which currently exist only as uncommitted work in
   `.worktrees/ai-runtime` (`ai/llm.rs`, `ai/turns.rs`, `ai/chat.rs`, `ai/step_loop.rs`) and are not on
   this branch. What is already here and usable when that merges: the settings validators
   (`workflow/actions/settings.rs:1861` mcp_tool input, `:2176` ai_agent input, `:2235` classify
   input), the `AiException` catalogue (`ai/errors.rs:146-388`, including `agent_not_found`,
   `agent_is_inactive`, `model_not_allowed_by_data_policy`, `api_key_not_configured`,
   `quota_exhausted`), and the wait/resume seam (`runner/machine.rs:111`, `runner/execute.rs:193`).
   Per type, the specific gap: `CLASSIFY` needs upstream `ai-evaluation.service.ts:25-38`
   (`AiModelRegistryService`, `NativeEvaluationRunner`, `AiBillingService`,
   `WorkspaceAiDataPolicyService`) to produce `{ result: { answers, modelId } }`; `MCP_TOOL` needs a
   JSON-RPC `tools/call` client plus a `flatMcpServerMaps` cache that does not exist on this worktree
   (nudge is an MCP *server* here, `routes/discovery/mcp.rs`); `AI_AGENT` needs the persona resolve,
   the conversation open, the step log write and `AgentRunnerService.start` before it can return
   `{ wait: { type: 'CALLBACK' } }`. Nothing was implemented for these three, deliberately, so this
   lane does not race `feature/ai-runtime`.
7. `CODE` and `LOGIC_FUNCTION` stay in the fall-through list by instruction — they need a JS engine
   and a sandbox decision upstream delegates to an out-of-process runner.

## Open rows from the envelope-tip re-measure (2026-12-03, lane `feature/re-measure`, base `bfb4a5e2`)

Artifact set: `rust/parity/backend/api-surface-diff-2026-12-03-envelope-tip.{json,-ledger.md}`
(161 rows / 72 groups), `id-seed-provisioning-2026-12-03-envelope-tip.json`,
`auth-framing-probe-2026-12-03-envelope-tip.json`,
`rest-closure-and-currentuser-2026-12-03-envelope-tip.json`; write-up
`rust/parity/backend/re-measure-2026-12-03.md`, section "Re-run on the envelope tip".

- **`currentUser` over `/metadata` errors on the parity DB.** HTTP 200, `data: null`,
  `INTERNAL_SERVER_ERROR: error occurred while decoding column "user_workspace_id": unexpected null;
  try decoding as an Option`. Non-`Option` decode field `metadata/api/handlers.rs:1982`
  (`MemberRoleOwnerRow`) fed by the unscoped query at `metadata/api/handlers.rs:2024-2028` (no
  `workspaceId` bind); the parity DB holds 1 of 22 `core.roleTarget` rows with `userWorkspaceId NULL`
  and `isSystemSideEffect = false` (`31dbf99f-…`, workspace `7314bbe4-…`, application/webhook-targeted).
  `currentWorkspace` and `objects` succeed on the same token. No owner assigned; the differ has no leg
  that executes a resolver, so no ledger row moves while this root is failing.
  - **Taken by `feature/core-workflows` (`e9de35a6`), on the two parts the row already named.**
    `metadata/api/handlers.rs:1982` decodes `rt."userWorkspaceId"` as `Option<Uuid>` and
    `metadata/api/handlers.rs:2024-2033` binds `rt."workspaceId" = $1` to the caller's workspace, matching
    the `userWorkspace` join nine lines above it and `events/acl.rs:110-118`. Both are required:
    `insert_webhook_role_target` (`metadata/api/handlers.rs:4588-4618`, reached from `create_webhook` and
    `update_webhook`) writes a role target with no `userWorkspaceId` into the caller's *own* workspace, so
    scoping the read alone still meets a NULL. Evidence in `rust/parity/current-user-fix/`: the port before
    (`2026-12-03-port-before.json`, `data: null` + the decode message), the port after
    (`2026-12-03-port-after.json`, the root answers with its member row and that member's `Admin` role), the
    reference on the same selection (`2026-12-03-reference.json`) and the read-only database census that
    decided part (b) (`2026-12-03-db-evidence.json`). No row was moved or deleted in the parity database.
  - **The scoping is not only a read-cost change.** With the `Option` half in place and the bind removed,
    `the_current_user_member_roles_are_scoped_to_the_callers_workspace` fails because a role target owned by
    a *second* workspace, pointing at the caller's `userWorkspace` id, attaches its role to the caller's
    member row (`[Member, Foreign admin]`). Each new test was measured red before the change and green after,
    and each names the constraint that fired (`metadata/api/service.rs::db_tests`, the two cases added
    beside `the_current_user_lists_carry_the_workspace_members`).
  - **It also unblocks tests that were already red.** In a harness database holding 17 ownerless,
    non-system-side-effect role targets left by other suites' fixtures, three of main's existing cases —
    `the_current_user_lists_carry_the_workspace_members`, `…_dto_carries_the_user_preferences`,
    `…_lists_the_available_workspaces` — fail on this decode (`/tmp/cw-lib-full.log`, and reproduced on the
    pre-fix binary here). All five `the_current_user*` cases pass on the fixed tree with no assertion
    changed. This is the attribution the `#214` note in `rust/UI_PARITY.md` left open as "4 reds,
    unattributed".
  - **Same defect class, still open:** `current_workspace_member` reads roles at
    `metadata/api/handlers.rs:2196-2205` with `rt."userWorkspaceId" = $1` and no `workspaceId` predicate. It
    decodes only `r.id`/`r.label`, so it cannot fail the way `MemberRoleOwnerRow` did, but a colliding
    `userWorkspace` id across tenants would still attach the wrong role.
- **Six `rest / route-extra` rows are collector inflation, not endpoints.** Five come from
  `#[cfg(test)]` routers the source scan reads as declarations:
  `routes/cors.rs:120` (module `:106`), `routes/json_framing.rs:152` (module `:94`),
  `routes/json_charset.rs:59` (module `:39`), `routes/json_etag.rs:189` (module `:117`),
  `routes/server_signature.rs:32` (module `:19`). Open for `rust/tools/api-surface-diff.py`:
  `collect_port_routes` (`:2331-2358`) does not exclude test modules, so `portDeclared` rose 86 → 104
  against a reference denominator fixed at 93.
- **The sixth, `/webhooks/cloudflare`, is a reference-side scan miss.** The port registers it at
  `routes/rest_clusters/mod.rs:49-51`; the reference answers POST on the same path with the identical
  500 body (`rust/parity/backend/rest-clusters-reference-2026-12-03.json`, legs `cf-webhooks-post`,
  `cf-post-no-body`). The upstream controller enumeration therefore omits module-registered routes —
  open, and it caps how far any `route-extra`/`route-missing` count can be read as a gap.
- **38 `/rest` rows stay invisible to the instrument.** `coverage.rest.unparsedRouteCalls` now records
  `rest_metadata/mod.rs parsed: 0, sites: 6` — the whole `/rest` metadata plane is mounted through
  call shapes the parser cannot read, so a `/rest` gap neither opens nor closes a row here. Same leg
  also drops any path containing `*` (`api-surface-diff.py:2347-2348`) and runs without credentials
  (`api-surface-diff.py:2210`).
- **No leg compares response framing.** 0 rows in either capture carry header content; the REST leg
  issues GET and diffs status plus body. The `bfb4a5e2` effects (no `transfer-encoding`, a
  `content-length` equal to the body on 200/403/500, the auth refusal text) were measured by hand into
  `auth-framing-probe-2026-12-03-envelope-tip.json`. Open: an `OPTIONS`/headers leg (tracker #162) and a
  POST leg in `api-surface-diff.py`.
- **No leg covers the `createOneObject` input surface.** `skipNameField` is absent from the `Object`
  output type on both sides (reference 31 fields, port rejects the selection with
  `GRAPHQL_VALIDATION_FAILED`; upstream declares it only in
  `object-metadata/dtos/create-object.input.ts:72`), so the reserved-field seeding is only visible by
  creating objects. The provisioning numbers are in
  `id-seed-provisioning-2026-12-03-envelope-tip.json` (9 rows with `name`, 8 without, one `id` each,
  caller-supplied `id` refused); the same two hazards are already pinned on `main` by
  `crates/server/src/metadata/api/service.rs:3101`
  (`a_skip_name_field_object_seeds_one_id_row_at_the_label_identifier`) and `:3174`
  (`an_id_field_the_caller_already_created_is_not_seeded_again`). Measured 2026-12-03 against
  `main@62f73541`: `d78ce011` is not an ancestor of `main`, but
  `git diff main d78ce011 -- crates/server/src/metadata/api/service.rs` is empty, so the pins landed
  with the id seed and `origin/feature/obj-field-salvage` carries only an older copy of this file.
- **Stale line numbers in the `enum-rich-types` note above.** `graphql.rs:4751-4806`/`5001` are
  `4888` (fall-through `_ => scalar_type(graphql_scalar_name(...))`) and `5073`/`4099` on `bfb4a5e2`;
  the described cause still holds.


### Popover anchor settle fix merged, and the Filter CTA architecture divergence it exposed (2026-12-03)

`feature/popover-anchor` (tip `1f4b99eb`, branched from `ba78dde8`) merged on `main` as `3f2c7e53`.
The lane ran a full canonical gate on its own base: `cargo fmt --all --check` rc 0, workspace clippy
rc 0, `cargo clippy -j 2 -p nudge-front-ui --target wasm32-unknown-unknown --all-targets` clean for
`popover.rs` (its 3 errors are pre-existing `toast.rs`/`overlay_support.rs` on main), and
`bash rust/tools/test-workspace.sh` at **2674 passed / 0 failed / 1 ignored**. fmt on the merged tree
re-measured here at rc 0; the harness leg rides the batch K gate.

Root cause it fixed: `position_popup` measured the content box on the same frame it mounted, before
the width constraint applied, so a transient 335px box got baked into an `align=end` placement and
anchored 15.14px left of the reference. The fix is in the shared trio, not Sort-specific:
`front-ui/src/components/popover.rs:240` `position_popup_once`, `:273` `POPUP_SETTLE_FRAMES = 8`,
`:276` `settle_popup` (re-positions only while the measured content rect still moves), `:298`
`position_popup` = once + settle (so menu/select/tooltip all get it), `:454-475` the `Popover`
ResizeObserver wired at `:515` and disconnected at `:554`/`:576`. Evidence:
`rust/parity/popover/popover-anchor-{port-before,port-after,port-after-forced-race,reference}.json`;
the forced-race pair (inject `width:335px !important`, then remove) is the deterministic proof because
the normal path sometimes wins the race.

**OPEN divergence, measured while it worked:** the reference's toolbar **Filter** opens a *floating*
popup - `rust/parity/popover/popover-anchor-filter-reference.json` records a node at `x: 997`,
`y: 87.5`, `w: 322`, `h: 674.28` - while the port renders an inline filter bar
(`front-app/src/record_index.rs:4087`) and the same step on the port yields `"popups": []`
(`rust/parity/popover/popover-anchor-filters-port-after.json:11`). That is a component-architecture
difference, not a positioning race, and it is tracked as task #202.

## coreWorkflows root family on the core plane (lane `feature/core-workflows`, measured 2026-12-03)

The reference frontend's `GetCoreWorkflows` document now resolves on the port:
`crates/server/src/workflow/core_list.rs:764` (`core_workflows`), declared in `CORE_ROOT_FIELDS` at
`crates/server/src/query/entry/graphql.rs:3576` and dispatched at `:3614`, module at
`crates/server/src/workflow/mod.rs:4`. Nothing in the response is a stub: runs are read from the workspace
schema's own `"<schema>"."workflowRun"` table, `statuses` follows the reference's aggregate rule (ACTIVE
outranks DRAFT, DEACTIVATED only when nothing is active), `runCountLast14Days` counts rows inside the 14-day
window with `isRunCountLowerBound` when the window is truncated, `recentRuns` is capped at 10 per workflow,
pagination is keyset on base64 `{sortValue,id}` cursors with `LIMIT first + 1`, and the visibility gate
reuses the `events/gate.rs` idiom over `core."workflow".visibility`, the reader's user workspace and the
installed application.

**The differ cannot see this family, so a re-measure moves no rows.** The reference hides it from
introspection on both planes — 0 occurrences of `coreWorkflows` in
`rust/parity/workflow/reference-workflow-schema-2026-12-03.json` (664 types on `/graphql`, 730 on
`/metadata`) — and the core leg of the instrument reads a live schema snapshot. Parity therefore rests on
wire captures plus unit/DB tests, recorded in `rust/parity/workflow-roots/` with its `README.md`.

Two-sided, against the reference at `:3001` (its workspace holds zero workflows and it is read-only): the
empty envelope matches on top-level key order (`edges, pageInfo, totalCount, runSummaries`), `pageInfo` key
order (`endCursor, hasNextPage`), `__typename`s (`CoreWorkflowConnection`, `CoreWorkflowPageInfo`), field
types and HTTP 200 — `rust/parity/workflow-roots/2026-12-03-diff.json`. On `/metadata` both sides reject the
family, and the port's message is the reference's own at the same location (`Cannot query field
"coreWorkflows" on type "Query".`, line 4 column 3).

Port-only, because a populated reference is unreachable: four marked workflows and twelve runs prove the
populated branch, `after` continuation with a stable `totalCount`, the `IS_SYSTEM`/`NAME`/`STATUSES` filters,
ASC and DESC ordering, the 14-day window (9 of 12 runs counted), and that a `PRIVATE` workflow created by
another user workspace is hidden (`2026-12-03-port-graphql-*-port-only.json`). The seed was torn down
afterwards — the parity database is back to 0 workflows and 0 seeded runs.

What the measurement corrected: the resolver's first error wording was transcribed from upstream *source*,
and the live reference speaks graphql-js validation instead — `Value "NOPE" does not exist in
"CoreWorkflowFilterFieldKey" enum. Did you mean the enum value "NAME"?`,
`Operand IS on field NAME requires a value`, `Int cannot represent non-integer value: 1.5`,
`Expected type "CoreWorkflowFilterInput" to be an object.`. The suggestion suffix now goes through the
shared helper (`crates/server/src/metadata/api/selection.rs:11766` `enum_suggestion_from`, delegated to by
`enum_suggestion` at `:11762`) rather than a second implementation. Residuals the evidence does not close —
no `CoreWorkflowVersion`/version roots, core-plane 200-vs-400 coercion status and one-error-per-response,
literal-vs-variable wording (provenance is gone by the time a resolver sees `FieldSelection`), no
`Unknown type` diagnostics — are listed in `rust/parity/workflow-roots/README.md` and in open task 1 of the
stub-page cluster in `rust/UI_PARITY.md`.

**Battery counts on the current build** (`rust/parity/workflow-roots/2026-12-03-wording-probes.json`,
51 documents replayed against both sides and compared on three axes): **42 cases match the reference's
messages**, 9 differ, **15 differ on `extensions.code`**, **32 differ on HTTP status**. The message
differences are the literal-vs-variable split above. The code differences are every `var-*` case, where the
reference reports request-level coercion as `BAD_USER_INPUT` and the port reports
`GRAPHQL_VALIDATION_FAILED`, plus `lit-rule-missing-fieldkey` where the reference lists two missing fields
and the port one. Four port-side captures in the same directory predate the wording alignment and are kept
as its before half, marked as such in that `README.md`.

A re-measure of the whole surface on this tree (`feature/core-workflows` at `b049c37c`, instance on `:3023`,
`rust/parity/backend/api-surface-diff-2026-12-03-core-workflows.{json,-ledger.md}`) returns **76 rows /
49 groups / 0 gaps** with `error battery: 0 cases differ` and 100% coverage on every axis
(metadata 477/477 ops, core 534/534), and contains **0 rows mentioning `coreWorkflows`** — the ceiling
described above, not a pass. The generated block's heading names the branch
`feature/api-surface-diff` because that string is hardcoded at
[rust/tools/api-surface-diff.py:1142](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/tools/api-surface-diff.py#L1142);
the file belongs to the differ lane, so it was left alone.

## Union `project()` pruning — handoff status, corrected (2026-12-03)

A patch was handed to this lane to prune non-matching inline fragments in
`crates/server/src/metadata/api/service.rs::project` (`:2178`), because this lane owns that file. This
note corrects the reason it was first declined: the claim made on the lane was that the union half the
patch depends on (`UNION_REGISTRY`, `widget_configuration_typename`) was not on the base. That was wrong —
both names are present in `crates/server/src/metadata/api/selection.rs` on this branch **and** on
`origin/main` (4 matching lines each, measured with `grep -c`), and `FieldSelection.type_condition` is
already produced by the parser and read at `selection.rs:11907` and `:11968`.

What is actually true, and why the patch was still not applied here:

- `project()` ignores `type_condition` entirely. It iterates `selection` by `field.name`
  (`service.rs:2190-2207`), so a `… on PageLayoutChartWidgetConfiguration` fragment projects exactly like a
  plain sub-selection. The divergence is real and unowned.
- It cannot be closed from this lane. The discriminator lives inside a JSONB `configuration` column, so the
  reference's `__typename` is wire-invisible, and the reference workspace has no dashboards and cannot be
  given one (read-only). There is therefore no two-sided capture to pin the pruning against, and this
  project's rule is that a parity row closes only with one.

Handed back to the union lane (or to whoever next can produce a populated reference): the seam is
`service.rs:2190`, the condition source is `field.type_condition`, and the evidence requirement is a
reference response for a layout whose widget `configuration` resolves through a typed fragment.

## /app/billing (task #204) — route family landed, reference-side 2xx legs still blocked (measured 2026-12-03, lane `feature/app-billing`, merged in `2af7a22b`)

Full row set lives in [rust/parity/app-billing/LEDGER.md](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/parity/app-billing/LEDGER.md);
the deliberate non-choices and the blocked legs live in
[rust/parity/app-billing/README.md](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/parity/app-billing/README.md).
Counts: 11 route-family legs (4 TWO-SIDED, 7 PORT-ONLY), 8 DTO/validation rows, 6 throttle rows, 9
credits-verdict rows, 6 charge rows — 20 of the 40 rows carry a reference capture.

The integration differs from the branch as handed over, in three places:

- `app_billing` is declared at [rust/crates/server/src/lib.rs:3](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/lib.rs#L3).
  The `3c848de8` revert deleted the module and its five files but left the flattened
  `discovery/billing.rs` routes in place, so `main` answered `/app/billing/*` from stubs while the
  guarded implementation was absent. A plain auto-merge hit five modify/delete conflicts and would
  have produced both mounts at once — axum panics on a duplicate path at boot.
- `discovery/billing.rs` is gone; the family is mounted once from
  `app_billing::routes()` at the end of `routes/discovery/mod.rs`.
- The two `discovery/billing.rs` tests were dropped only after comparing assertions: the branch's
  `the_credentialless_legs_answer_the_measured_forbidden_resource` pins the same body bytes
  (`text.len() == 69`) and the route-miss legs pin 81/82/83-byte bodies against a real router, so the
  surviving tests are equal-or-stricter. No coverage was removed to make the tree compile.

Open rows, in the order they can be closed:

1. **G4, G5, G8, G9, G1 and G2 were worked on `feature/billing-divergences` (2026-12-03); the four
   answer-changing rows are no longer open prose.** G4 is ported — the SELECT now takes
   `resourceType IN ('APP','ALL')` ordered so the request bucket precedes the `ALL` bucket
   (`credits.rs:294`) and each limit builds its counter under its own `resourceType`
   (`counters_for`, `credits.rs:246`), matching `usage-limit/utils/find-limits-for-resource.util.ts:8-13`
   and `build-limit-quota-counter.util.ts:15-24`. G9 is ported for this route family —
   `billing_enabled` (`mod.rs:104`) layers a `core."keyValuePair"` row of type `CONFIG_VARIABLE` over
   the environment the way `twenty-config.service.ts:57-71` does, with the reference's boolean
   transformer and the `IS_CONFIG_VARIABLES_IN_DB_ENABLED` gate; **still open**: `client_config.rs:142`
   reads `IS_BILLING_ENABLED` from the environment only, which moves three fields of `/client-config`
   (`:148`, `:224`, `:269`) — that file belongs to another lane, patch and pin in
   [rust/parity/app-billing/HANDOFF-g9-client-config.md](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/parity/app-billing/HANDOFF-g9-client-config.md).
   G5 is closed as a deliberate non-port with the unreachable shape named: nothing in the port can
   answer `200 {"hasAvailableCredits":false,"reason":"no-subscription"}` because the stage's only
   input is `has_billing_subscription` (`credits.rs:126`) and the route passes `None` (`credits.rs:89`)
   — the port stores no subscription and the reference's `core` schema has none either
   (`ref-db-probe.md`). G8 is closed as not-a-divergence: `UserWorkspaceEntity.deletedAt` is a
   `@DeleteDateColumn`, and typeorm 0.3.31 appends `"deletedAt" IS NULL` to every select of such an
   entity (`query-builder/QueryBuilder.js:560-575`, read from inside the reference container), so the
   port's extra clause at `charge.rs:377` is what the reference's own ORM emits. G1 is closed with the
   sink named (upstream's audit trail is the ClickHouse `usageEvent` table behind
   `eventLogEmitterService.isEnabled()`; a charge in the port moves redis counters only, and the
   column list a real port would need is in README). G2 is closed as a premise correction — upstream's
   credits leg passes `spenders: { applicationId: request.application.id }` and nothing else
   (`app-billing.controller.ts:86-93`), so the port already matched. **Evidence ceiling for all six**:
   every pin is a one-sided, port-only measurement. The reference legs cannot be captured on the
   read-only container — it holds 0 `usageLimit` rows, 0 `CONFIG_VARIABLE` rows and 0 soft-deleted
   members (`ref-db-probe.md`), and reaching either handler needs an `APPLICATION_ACCESS token`, which
   is a write. Row 2 below is the same blocker.
2. **The five reference-side legs that need an APPLICATION_ACCESS token** (`200` credits, `204`
   charge, the 96-byte principal refusal, the 109-byte binding refusal, the throttle `500`) are
   blocked by the read-only container: obtaining any of them writes. They need the writable-reference
   copy the records plane already uses — see task #170 for the same blocker on `/rest/metadata`.
3. **Framing residual**: header order and the reference's `Connection`/`Keep-Alive: timeout=65`
   differ on the captured legs; body, status, content-type, length and ETag match. Same class as the
   header-order rows in the envelope ledger (50/55) and subject to the same limit.

## Port-only `/auth` REST surface — the sign-in transport itself diverges (measured 2026-12-03, main `b3aecfac`)

The round-4 differ block records 37 `rest`/`route-extra` rows for `/auth/*`
(`rust/UI_PARITY.md:6463`), which reads as dead extra surface. It is not dead, and the premise was
checked before this section was written:

Two-sided capture: `rust/parity/auth-transport/verb-matrix.txt` (reference `:3001` vs port `:3000`,
both `/metadata` and `/graphql`, replay with `python3 rust/parity/auth-transport/probe.py`). It
changed the shape of this cluster, so the earlier speculation in this section is superseded:

- **The plane assignment is already correct.** The reference serves the auth roots on `/metadata`,
  not on its core plane: `query{checkUserExists(...)}` answers `{"exists":false}` there
  anonymously, and `mutation{signUp{...}}` reaches `AvailableWorkspacesAndAccessTokens` — the same
  DTO name the port declares at `selection.rs:4461`. Over `/graphql` the reference answers
  "Authentication required" for all six probes, so the roots are not core-plane.
- **Verb and argument errors agree byte-for-byte on 4 of the 6 probes** (`checkUserExists` as a
  mutation, `validatePasswordResetToken` as a mutation, its `token` argument rejected as unknown on
  the Query field, `signUp` missing `password`). `validatePasswordResetToken` is a **Query**
  upstream, not a Mutation, and the port matches.
- **The real divergence is the public allowlist.** Upstream decorates 19 roots with
  `PublicEndpointGuard` (`twenty-server/src/engine/core-modules/auth/auth.resolver.ts`, grep
  `-A3 PublicEndpointGuard`: checkUserExists, checkWorkspaceInviteHashIsValid, emailPasswordResetLink,
  findWorkspaceFromInviteHash, getAuthTokensFromLoginToken, getAuthTokensFromOTP,
  getAuthTokensFromSSOExchangeToken, getAuthTokensFromTwoFactorAuthenticationRecoveryCode,
  getAuthorizationUrlForSSO, getLoginTokenFromCredentials, renewToken, signIn, signOut, signUp,
  signUpInWorkspace, updatePasswordViaResetToken, validatePasswordResetToken,
  verifyEmailAndGetLoginToken, verifyEmailAndGetWorkspaceAgnosticToken). The port has the same
  mechanism — `is_public_metadata_root_field` at
  `rust/crates/server/src/metadata/api/handlers.rs:1381`, pinned for `signIn` and
  `getAuthTokensFromLoginToken` by the assertions at `handlers.rs:5133-5134` — but a smaller set.
  Measured consequence: `findWorkspaceFromInviteHash` gives the reference's real answers
  ("inviteHash must be longer than or equal to 10 characters", then "Workspace does not exist")
  while the port answers "Missing authentication token" for both payloads, and a complete `signUp`
  gives the reference's "New workspace setup is disabled" against the port's auth error.
- **That gap is why the frontend uses REST.** The 8 `POST /auth/...` calls at
  `rust/crates/front-app/src/auth.rs:359, 371, 399` and
  `rust/crates/front-app/src/pages/onboarding.rs:75-79` exist because the GraphQL root answers an
  auth error before a browser can sign in. Upstream's frontend has no REST auth calls at all —
  `twenty-front/src/modules/auth/graphql/mutations/signUp.ts`, `…/signUpInWorkspace.ts`,
  `…/signUpInNewWorkspace.ts`, `…/queries/checkUserExists.ts`, `…/queries/validatePasswordResetToken.ts`,
  consumed by `modules/auth/hooks/useAuth.ts` and `pages/auth/PasswordReset.tsx`.
- **Consumer census (code only, capture files excluded)**: of the 51 distinct `/auth/*` paths the
  port registers, 50 are referenced by tooling (`build-rest-route-artifact.py`,
  `rest-route-census.py`, `api-surface-diff.py`, `email-flow-e2e.py`, `user-shape-probe.py`,
  `e2e/sso.inc.sh`); `/auth/microsoft/redirect` has none.

Open rows, in dependency order:

1. **Extend `is_public_metadata_root_field` to upstream's 19 names** and answer each anonymously the
   way the reference does — file:line above. This is metadata-plane guard work, so it belongs to the
   live `feature/md-error-envelope` lane (sole writer of `metadata/api/**` this batch), not a new lane.
2. **Four of those roots are stub-backed**: `findWorkspaceFromInviteHash` (`service.rs:11936`),
   `checkWorkspaceInviteHashIsValid` (`:11801`), `checkWorkspaceSubdomainAvailability` (`:11806`),
   `getWorkspaceCreationDefaults` (`:12041`). Un-gating a stub only changes which canned answer the
   client gets, so row 1 cannot close these without the implementation work in #154/#196.
3. **Repoint the 8 frontend calls to GraphQL** once rows 1-2 make the roots answer, then retire the
   REST paths the app no longer uses and re-run the differ's REST leg to confirm the `route-extra`
   count drops. Ownership: `front-app/src/auth.rs`, `front-app/src/pages/onboarding.rs`,
   `front-core/src/**` — disjoint from `feature/auth-flow-pages`, which only touches
   `auth_pages.rs`/`auth_pages/steps.rs`/`app.rs`.
4. **The remaining tooling-only paths stay registered** and are deliberately port-only surface (the
   harness mints tokens through them). `/auth/microsoft/redirect` — registered, zero consumers, while
   upstream's Google leg uses `/auth/google/redirect` — is the one removal candidate.

## The four `route-missing` paths are not reproducible divergences (measured 2026-12-03, main `9d9ff7b2`)

Capture: `rust/parity/route-missing/probe.txt`.

The round-4 block lists `/file`, `/rest/ai/generate-text`, `/rest/open-api/core` and
`/rest/open-api/metadata` as paths the reference serves and the port does not. Every probe reachable
without a valid credential answers identically on both sides, so the row cannot mean that:

- **Unauthenticated** (`GET` and `POST`, no token): the reference answers
  `403 {"statusCode":403,"messages":["Missing authentication token"]…}` for
  `/rest/ai/generate-text`, `/rest/open-api/core`, `/rest/open-api/metadata` and `/rest/ai`;
  the port answers the same body and status. `/file` is
  `404 {"message":"Cannot GET /file"…}` on both.
- **With an expired token**: both sides answer
  `401 {"statusCode":401,"messages":["Token invalid."],"error":"UNAUTHENTICATED"}` on all four
  AI/open-api paths and `404` on `/file`. `/dashboards` returns the SPA shell on both, so the probe
  was not hitting a dead server.

Interpretation, stated as an instrument limit rather than a closure: these rows are produced by a
credential-less REST leg, where an auth-gated route and an unregistered route are distinguishable
only by 403-vs-404 at the moment of probing. Closing them needs a valid APPLICATION token on both
sides, which is the same blocker as task #225 and #170 — until then they stay open as
**unproven, not divergent**. Upstream does declare the family: `@Controller(\`${ApiPath.Rest}/ai\`)`
exists in the server tree, so `/rest/ai/*` is real surface, whereas `/file` matches no upstream
controller and both sides 404 it.

## The `@deprecated` contract has a field/root half that the instrument never scores (census 2026-12-03, main `8ed2211e`)

Task #140/#184 is framed around one deprecated enum value, and that framing is too small. A source census
of the reference — `python3 rust/tools/deprecation-census.py`, full output in
`rust/parity/deprecation/upstream-census.json` — finds **63 `deprecationReason:` declarations** in
`packages/twenty-server/src`, and exactly **one** of them is an enum value:

| carrier | count | example |
| --- | --- | --- |
| `@Field` (output object types) | 31 | `engine/metadata-modules/connected-account/dtos/connected-account.dto.ts:109` — `visibility`, "Use scope instead." |
| `@Mutation` | 11 | `engine/core-modules/file/file-core-picture/file-core-picture.resolver.ts:72` — "Use createFileUpload with the CorePicture folder…" |
| `@ResolveField` | 8 | `engine/metadata-modules/page-layout-tab/dtos/page-layout-tab.dto.ts:74` — `isOverridden`, "isOverridden is deprecated" |
| `@Query` | 7 | `engine/core-modules/timeline-calendar-event/timeline-calendar-event.resolver.ts:160` |
| other (option objects on args/input fields) | 4 | `engine/metadata-modules/skill/skill.resolver.ts:118` — `IS_CUSTOM_DEPRECATION_REASON` |
| enum value (`registerEnumType` `valuesMap`) | 1 | `engine/metadata-modules/page-layout-tab/dtos/page-layout-tab.dto.ts:19` — `CANVAS` |
| `@Args` | 1 | `engine/metadata-modules/view-field-group/dtos/inputs/update-view-field-group.input.ts:37` |

By area: `metadata-modules` 31, `core-modules` 27, `api` 4, `permissions` 1. The census total reconciles
with a plain `grep -c` over the tree, which is the check that the wrapped-value handling works: before it
did, a single-line regex found 38 and silently dropped every declaration whose string continues on the
next line — including the `CANVAS` row. The `field` column in the JSON is a heuristic and is not
authoritative; `file:line` is.

The port models **1 of these 63**. `ENUM_VALUE_DEPRECATIONS`
([rust/crates/server/src/metadata/api/selection.rs:7811](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/metadata/api/selection.rs#L7811))
holds the `CANVAS` entry, and there is no field-level counterpart at all — `FIELD_DEPRECATIONS`,
`field_deprecation` and `is_deprecated` have no matches in `selection.rs`.

The instrument already fetches the reference's half and then throws it away. `BULK_TYPES` requests
`fields(includeDeprecated: true){ name isDeprecated … }` and
`args(includeDeprecated: true){ name isDeprecated … }`
([rust/tools/api-surface-diff.py:222-233](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/tools/api-surface-diff.py#L222-L233)),
and the values are collected per node, but the only row kinds that read them are
`ENUM_DEPRECATION_KINDS = ("enum-value-deprecated", "enum-value-deprecation-reason")`
([rust/tools/api-surface-diff.py:1182-1183](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/tools/api-surface-diff.py#L1182-L1183)).
So the round-4 figures "metadata plane: 1 deprecated reference value(s), 0 row(s)" and the 73-row total
say nothing about the 62 field/arg/root declarations — the same class of blind spot #217 (unions) and #218
(core roots) were, and the reason the ledger looked nearly clean here.

Observability differs per plane, which bounds what can close:
- `core` leg introspects the running port, so `isDeprecated` on a core field is two-sided and comparable.
  Of the 63, 27 live in `core-modules`, so this leg can carry real rows once scored.
- `metadata` plane serves no introspection on either side; its half is a source-declaration comparison, as
  the enum leg already does by reading `ENUM_VALUES`/`ENUM_VALUE_DEPRECATIONS` out of `selection.rs`.

Open rows, in dependency order:
1. **#229** — score field/arg/root `isDeprecated` + `deprecationReason` in the differ (a `field-deprecated`
   and `field-deprecation-reason` kind beside the enum ones, additive so `rowsEmitted` stays comparable),
   then re-baseline. Until this lands the deprecation surface has no measured number on either plane.
2. **#230** — port the declarations themselves, behind #229's count: a field-level registry in
   `metadata/api/selection.rs` (owned by the `feature/core-workflows` lane) and the `core-modules` half in
   the core SDL. Note #140/#184 additionally needs the existing enum registry to reach the wire —
   `enum_values_view`/`enum_value_projection` are still reached only from `selection.rs` tests, per the
   residual recorded at `rust/UI_PARITY.md:6392`.

### Live wire half of the same contract (measured 2026-12-03, main `af9f235d`)

`rust/tools/measure-reference-deprecations.py` (added in this slice) asks both planes of each side for
`__schema { types { fields(includeDeprecated:true){ … args(includeDeprecated:true){…} } inputFields(…)
enumValues(…) } }` and buckets the hits. Artifacts: `rust/parity/deprecation/reference-live-2026-12-03.json`
and `port-live-2026-12-03.json`. Reference `127.0.0.1:3001` read-only, token minted by
`rust/tools/mint-reference-token.py`; port `127.0.0.1:3000`, token minted by
`rust/tools/mint-port-token.py`, workspace `225e7928-…`.

| side / plane | types introspected | objectFields | rootFields | arguments | inputFields | enumValues | total |
| --- | --- | --- | --- | --- | --- | --- | --- |
| reference `/metadata` | 730 | 30 | 11 | 1 | 8 | 1 | **51** |
| reference `/graphql` | 664 | 1 | 0 | 0 | 3 | 0 | **4** |
| port `/metadata` | — | — | — | — | — | — | **unmeasurable** |
| port `/graphql` | 629 | 0 | 0 | 0 | 2 | 0 | **2** |

The port `/metadata` leg is blocked by a row already on the ledger, not by a new one: `selection.rs:12415`
`introspection_disabled` is pushed unconditionally at `selection.rs:12469` and `:12520`, while the reference
refuses `__schema`/`__type` only to a credential-less request — see `rust/UI_PARITY.md:6368` and
`rust/FEATURE-PARITY.md:369`. Until that closes, the metadata-plane deprecation count has to come from the
SDL the differ reads, and the port's own metadata declarations are 4 `deprecationReason` string literals in
`metadata/api/selection.rs` (all inside the enum registry at `:7811` / its readers at `:11760`, `:14125`,
which still have no production caller) and 0 `@deprecated` directives.

The reference's 51 `/metadata` rows break down as 11 deprecated roots — `Query.listPlans`, and 10 mutations
(`uploadWorkspaceLogo`, `uploadWorkspaceMemberProfilePicture`, `uploadAppTarball`,
`uploadFilesFieldFileByUniversalIdentifier`, `enqueueJob`, `uploadNewWorkspaceLogo`, `installMarketplaceApp`,
`triggerInstallApplicationJob`, `triggerUninstallApplicationJob`, `uploadApplicationFile`) — plus 30 object
fields, 8 input fields, 1 argument (`uploadAppTarball.universalIdentifier`) and the single enum value
`PageLayoutTabLayoutMode.CANVAS`.

Reconciling the 63 census declarations against those 55 wire rows, joined on the reason text:

- **32 reasons match on both sides.** The census under-counts distinct names (39 distinct reasons for 63
  records) because several declarations share one string, e.g. `isOverridden is deprecated` covers
  `ViewField`, `ViewFieldGroup`, `PageLayoutWidget`, `PageLayoutTab`.
- **7 declarations are dead in the running reference.** `getTimelineCalendarEventsFromPersonId`,
  `…FromCompanyId`, `…FromOpportunityId` (`engine/core-modules/calendar/timeline-calendar-event.resolver.ts:160/179/198`),
  `getTimelineThreadsFromPersonId`, `…FromCompanyId`, `…FromOpportunityId`
  (`engine/core-modules/messaging/timeline-messaging.resolver.ts:232/254/276`) and `updateCoreWorkflowVisibility`
  (`engine/core-modules/workflow/resolvers/core-workflow.resolver.ts:140`) are absent from the live core schema
  entirely — measured over the 116 Query + 418 Mutation roots of `/graphql`, which contain 14 `imeline*` roots,
  all of them the `timelineActivit*` CRUD family, and 0 deprecated roots. `updateCoreWorkflow` is absent too, so
  this is the same feature-gate ceiling that makes `coreWorkflows` unobservable (#186), not a deprecation the
  port must publish. **Do not port these 7.**
- **3 live groups have no literal in the census because the upstream decorators point at constants**:
  `IS_CUSTOM_DEPRECATION_REASON` (6 live rows: `Agent.isCustom`, `View.isCustom`, `Index.isCustom`,
  `Skill.isCustom`, `AgentChatChannel.isCustom`, `IndexFilter.isCustom`) and
  `VIEW_OPEN_RECORD_IN_DEPRECATION` / `RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON` (`View.openRecordIn`,
  `RichTextBody.blocknote`). The census records the identifier, so its "carrier" split is right but its
  `field` column is wrong for those, and for the enum value it stored `field: "id"` where the live name is
  `PageLayoutTabLayoutMode.CANVAS`. A field-level differ leg must key on the literal reason, not on the
  census's name column.
- **4 rows the port already publishes** are the core-plane `blocknote` family, of which the port has 2 of 4:
  `RichTextCreateInput.blocknote` and `RichTextUpdateInput.blocknote` are deprecated on the port, while
  `RichText` (object field) and `RichTextFilterInput.blocknote` are not — the only three-sided agreement in
  this cluster is that the generator path (`engine/api/graphql/workspace-schema-builder/graphql-type-generators/…`,
  4 census records reading `property.deprecationReason`) copies deprecation from field metadata onto the
  generated input types, so the `*FilterInput` half is a metadata-driven write, not a hand-written SDL line.

Open rows this replaces, with the corrected targets:

1. **#229** unchanged: score `isDeprecated`/`deprecationReason` for object fields, root fields, arguments and
   input fields as new differ kinds, additively, so `rowsEmitted` stays comparable across runs. The reference
   baseline it must reproduce is now a number: 51 on `/metadata`, 4 on `/graphql`.
2. **#230** re-scoped: the porting target is the **55 live wire rows** (51 + 4), not "62 declarations".
   53 of them are `/metadata`-side and therefore sit behind #229's ability to read the port's metadata SDL;
   2 core-side rows are already closed and 1 (`RichText.blocknote` object field) plus 1
   (`RichTextFilterInput.blocknote`) remain. 7 declarations are excluded as dead.

## 2026-12-03 batch R-1 — the 41-row REST cluster mapped to declared upstream surface (2 of its 4 missing rows were stale)

`feature/wf-boot` landed as merge `9e654f0a`. Tip `20cd1bb3`, merge-base `865a1cef` — the lane's own
earlier commits (`78b9428a`…`865a1cef`, the `#242` mount slice) were already in main from batch Q, so the
delta here is 2 commits / 7 files / **0 paths under `rust/crates` or `rust/tools`**. Evidence only.

Recounted from `rust/parity/wf-boot/rest-surface-census-2026-12-03.json`, not taken from the report:
`controllers` 45, `method_decorated_routes` 141, `concrete_route_instances_method_x_base` 151,
`enterprise_licensed_files` 4. Its `differ_route_row_kinds` reproduces the batchM set exactly
(37 `route-extra` + 4 `route-missing` + 12 `framing` + 6 `op-extra` + 14 `error-*` + 2 `union-*` +
1 `introspection` = 78), which is what makes the mapping below auditable.

- **The 37 `/auth/*` rows are class (a) and stay closed.** `REST-AUTH-CENSUS.md` probed all 37 live
  (404 cannot-route on every method the port registers) and the census adds the structural half: upstream
  `/auth` is exactly 17 redirect/callback routes across 7 controllers, none of them the port's 37.
- **`/rest/open-api/core` + `/rest/open-api/metadata` are NOT port gaps — the batchM rows are a
  pre-change measurement.** The census body still carries the verdict "a real declared gap; the fix is a
  port controller", which is wrong against the current tree: the alias is registered at
  `rust/crates/server/src/routes/rest_app/mod.rs:57-58` (landed `c72b113a`, 13:12:42 +0700) and pinned by
  two tests — `rust/crates/server/src/routes/rest_app/open_api.rs:135` (authed → 200, `openapi` equals
  `3.1.1`, `paths` and `servers[0].url` equal to `discovery::open_api::base_schema`) and `:162` (anonymous
  → 403 `FORBIDDEN_EXCEPTION` / "Missing authentication token"). Both rows in the batchM JSON read
  "port answers http 400 via record-catch-all: object 'open-api' not found" because that set is stamped
  `measuredAt: 2026-12-03-batchM`, i.e. before `c72b113a`. Residual, once re-measured: the document, not
  the route — reference captures on main are 895,271 B (core) and 77,296 B (metadata), the port answers a
  base schema. Tracked by #250 (re-capture) and #257 (re-measure); the rows cannot be re-pointed by hand.
- **The `503 openapi_unavailable` label was mine, not a lane's — attribution corrected.** This row
  originally said the label "arrived in a lane report". That claim is unsupported and the lane correctly
  disowned it: the string exists nowhere except this file. `git grep` over every local branch head returns
  only this line, a filesystem sweep of the repo (ignored paths included) and of `/tmp` finds no report,
  capture, or ledger carrying it, and the port's discovery module has no `SERVICE_UNAVAILABLE` path at all —
  `routes/discovery/open_api.rs` returns `StatusCode::OK` at both `:231` and `:238`. It entered as my own
  inference while cross-reading the census about how the `/rest/open-api/*` paths resolve, and I recorded
  the inference as if it had a source. What actually has evidence: the pre-alias 400 record-catch-all in the
  batchM set, and the post-alias 200/403 pair pinned at `rest_app/open_api.rs:135` and `:162`. No 503 state
  exists on either plane.
- **`/file` is a phantom row, not a capability gap.** The batchM row itself shows both sides at 404
  ("reference … http 404 on the reference", "port answers http 404 via cannot-route"), and
  `file.controller.js` declares only subpath routes. Differ fix: #253.
- **`/rest/ai/generate-text` stays CEILING.** Declared (`POST`, `JwtAuthGuard` + `AccessPolicyGuard`), but
  the AI surface is entitlement-gated on the reference, so only the status-equivalent 400s are provable
  read-only. Do not read 400-vs-400 as behavioural parity.
- **#225 declared half closes here, capture half does not.** `app-billing.controller.js` declares
  `GET credits` + `POST charge`; the reference holds 0 billing tables in any schema, `core."apiKey"` has no
  token-hash or `applicationId` column and `applicationAuthorization` has 0 rows, so an
  `APPLICATION_ACCESS` token is unmintable read-only and the five guarded legs stay labelled CEILING.

The `#242`/`#247` flip evidence in `rust/parity/wf-boot/out/flips-2026-12-03.log` is genuine, and that is
what a flip has to look like: `BASELINE_RC=0` on 4 tests, then `FLIP1_RED_RC=101` / `FLIP2_RED_RC=101` /
`FLIP3_RED_RC=101` each naming exactly one red test —
`consumers::tests::the_api_process_mounts_the_dispatcher_without_consuming` (`consumers.rs:160`),
`…the_consumer_mount_spawns_the_run_and_wake_loops` (`:186`), `…a_shipped_process_launches_the_worker_binary`
(`:203`) — then `RESTORED_DIFF_LINES=0` and `FLIP_GREEN_RC=0`. Mount anchors re-checked on main:
`lib.rs:85` `consumers::start`, the four `tokio::spawn`s at `workflow/dispatcher.rs:703-706`,
`rust/infra/Dockerfile:16` and `rust/infra/docker-compose.prod.yml:45` `entrypoint: ["nudge-worker"]`.

Two environment facts worth keeping next to the harness:
`rust/crates/server/src/test_support.rs:1` `test_redis_url()` reads **`TEST_REDIS_URL` only**, while eight
other modules read `TEST_METADATA_REDIS_URL`; the canonical harness exports both
(`rust/tools/test-workspace.sh:180-181`), so the `workflow::` leg is inside gate coverage — but a hand leg
that exports only the metadata var makes `seeded_workflow_workspace` return `None` and produces 44
`expect("workflow workspace")` panics that read exactly like a product regression. The lane's
`workflow::` leg on its own fixture DB measured 269 passed / 0 failed in 272.59s (`WORKFLOW_LEG2_RC=0`).

Gate for this batch: `FMT_RC=0` and `CLIPPY_RC=0`, but clippy finished in 0.59s with 0 `Checking` lines —
legitimate only because the merge applied 0 code files, so it is a no-op confirmation rather than a fresh
compile proof. The canonical harness was not re-run: the code tree is unchanged from the batch Q tip that
measured 3239 passed / 0 failed.

Also fixed while merging: the batchM 78-row set that seven tracked documents cite as their evidence
(`rust/UI_PARITY.md`, `REST-AUTH-CENSUS.md`, `rest-routes/LEDGER-ROWS.md`, `rest-routes/MEASUREMENTS.md`,
the wf-boot ledger and census, and the census JSON) was **untracked** — 121,322 B of working-tree-only
proof. Committed as `d2e8a650`.

## #269 — the three step types #159 deliberately leaves in the fall-through arm (measured 2026-12-03, main `43ef363b`)

`action_type.rs:5-32` declares 23 variants and `live.rs:767-784` dispatches 16 of them, so 7 reach the
fall-through arm at `live.rs:785-788` (`ActionOutput::system_failure`, message built by
`unsupported_action` at `exec.rs:1269-1271`). Batch T (`feature/wf-step-types`) takes four of the seven —
`SendChatMessage`, `CreateCalendarEvent`, `AiAgent`, `Classify`. These three stay open, each with a
different kind of blocker, and the census for the reason is below rather than a guess.

**CODE and LOGIC_FUNCTION are one blocker, and it is smaller than it looked.** Both reach the same
subsystem upstream: `code/services/code-step-runner.service.ts:49` calls
`LogicFunctionExecutorService.executeBuiltCode` (and `:117 transpile`, `:126 uploadBuiltFile`, wrapped in
`cacheLockService.withLock` at `:107`), and `logic-function.workflow-action.ts:93` calls
`logicFunctionExecutorService.execute`. The engine behind them is
`src/engine/core-modules/logic-function/` — six sub-modules: `logic-function-drivers`,
`logic-function-executor`, `logic-function-resource`, `logic-function-trigger`,
`logic-function-execution-throttle`, `logic-function-prebuilt-warm-up`.

But the driver is chosen by config, and the deployment being compared against has it switched off:
`config-variables.ts:811-814` makes `LOGIC_FUNCTION_TYPE` = `LOCAL` only when `NODE_ENV === development`,
otherwise `DISABLED`. The `twenty-ref` container sets no `LOGIC_FUNCTION_TYPE` at all and runs
`NODE_ENV=production` (read from `docker inspect -f '{{range .Config.Env}}…'`, key names and these two
values only). So on :3001 the driver is `DisabledDriver`, whose `execute()` throws
`LogicFunctionException('Logic function execution is disabled. Set LOGIC_FUNCTION_TYPE to LOCAL or LAMBDA
to enable.', LOGIC_FUNCTION_DISABLED)` at `drivers/disabled.driver.ts:27-31` (message `:29`, code `:30`) and
whose `transpile()` throws the same code at `:34-38`; `buildDependencies` `:41-45` and
`installPrebuiltBundle` `:48-52` do too. The same class keeps `executeHttpRequest()` working in-process
(`:60`, delegating to `executeHttpEgressRequest` at `:63`, imported `:5`), pinned by
`disabled.driver.spec.ts:17` "still runs HTTP requests, in-process, when logic functions are disabled" —
that is the HTTP_REQUEST path, already dispatched at `live.rs:773`.

So the parity target for CODE / LOGIC_FUNCTION is **not** "embed a JS engine" (no Rust workspace crate
provides one: the dependency scan over `Cargo.toml` and `crates/*/Cargo.toml` found no deno_core, boa_engine,
rquickjs or rusty_v8 — only `serde_json`). It is: emit the reference's own disabled-driver contract, i.e. a
step failure carrying `LOGIC_FUNCTION_DISABLED` and that sentence, instead of the generic
`<TYPE> action execution is not available in this build` that `live.rs:785-788` produces today. What is
already ported is the storage half only: `file/folder.rs:8/:84/:175` models the `built-logic-function`
folder and `secure_http/error.rs:34/:46` names a `logic-function` egress origin. The only `transpile_*`
symbols in the port (`metadata/api/handlers.rs:482/:786`) are metadata object/field transpilation — unrelated.
This leg is source-derived and stays that way: the reference's step-test roots write rows, so under the
read-only rule there will be no two-sided capture of a CODE step actually running.

**MCP_TOOL needs an outbound MCP client, which the port does not have in any form.** Upstream
`mcp-tool/services/mcp-tool-call.service.ts:90` calls `McpServerToolCallService.callTool`, resolving the
server from flat metadata via `WorkspaceManyOrAllFlatEntityMapsCacheService` (`:31`) and
`flat-mcp-server/types/flat-mcp-server.type.ts`; the module is
`src/engine/metadata-modules/mcp-server/` (`mcp-server-client.module.ts`, `mcp-server.service.ts`,
`services/`, `types/`, `dtos/`, `entities/`). The port has the *declaration* half of that plane —
`mcpServer` / `mcpServers` roots at `metadata/api/service.rs:12320` and `:12325`, the
`("mcpServers", "ApplicationContentItem")` selection pair at `metadata/api/selection.rs:126` and `:148`, the
`mcpServerId` settings validator at `workflow/actions/settings.rs:1866`, and the fixture steps in
`workflow/actions/tests.rs:277` and `:1580` — plus `routes/discovery/mcp.rs` (114 lines), which is the
OAuth-protected-resource 401 surface that advertises this server *as* an MCP endpoint. A grep for
`tools/call`, `mcp_client`, `McpClient`, `callTool` and `call_tool` across `crates/` returned 0 files, so
there is no client to call. The open work is therefore: a JSON-RPC MCP client (initialize → tools/list →
tools/call) honouring the existing secure-HTTP egress policy, a per-workspace `mcpServer` row store with
credentials, and the `remove-null-tool-arguments` step (`mcp-tool/utils/remove-null-tool-arguments.util.ts`)
before dispatch.

Both carve-outs are recorded so #159 cannot be read as "7 types left to port" once batch T lands: after it,
the fall-through arm carries exactly these three, and the `live.rs:1284-1318` pin must be re-pointed at one
of them (not deleted) by whoever closes this row.

## Branch archaeology: the four heads that read as "unlanded code" are absorbed under other names

A twelve-ref sweep asked whether unmerged branches still carry work main never took. Two instrument facts
set the reading before any verdict does. First, `git merge-tree --write-tree main origin/<branch>` exits 1
with conflict blocks on 9 of the 12 refs, so a net-delta figure taken from that output is a count of a tree
containing `<<<<<<<` markers. Second, main gained 377 commits since these branch bases, so
`git diff main origin/<branch>` lists main's own movement and not the branch's: 1,637 files for a branch that
changes 8. The honest shape is `git diff <merge-base> origin/<branch>`, which gives:

| ref | tip (date) | merge-base | files | `.rs` | lines |
| --- | --- | --- | --- | --- | --- |
| `feature/kanban-hardening-gpt` | `4deec9ab` (2026-11-30T19:10) | `a10a50bf` | 12 | 10 | +1,896 |
| `feature/file-attachment-hardening-gpt` | `a7b2ccb2` (2026-11-30T19:11) | `2cccf0c6` | 18 | 17 | +1,596 |
| `feature/bulk-record-events-rate-limit` | `8f12ed8c` (2026-11-30T19:26) | `73605762` | 5 | 3 | +334 |
| `feature/records-plane-fetch` | `2e9f3661` (2026-12-01T00:44) | `cda15ff6` | 8 | 2 | +977 |
| `feature/re-measure-batchK-r2` | `c7340d88` (2026-12-03) | `a7e1f1b4` | 8 | 0 | +6,259 |

Every code head predates the batch C-S merges by three days or more, and the symbol-level "absent from main"
result that made them look unlanded came from grepping the branch's chosen name, not the behaviour. Each
behaviour is present in main under the name main uses:

- view duplication: `copy_view_children` at `origin/feature/kanban-hardening-gpt:rust/crates/server/src/metadata/api/views.rs:1117`
  has no upstream counterpart. A grep of `twenty-v2.61.0/packages/twenty-server/src` for `copyView`,
  `duplicateView`, `viewDuplicate` returns zero files; the duplication lives in
  `twenty-front/src/modules/views/utils/duplicateViewFiltersAndViewFilterGroups.ts` and
  `views/hooks/useCreateViewFromCurrentView.ts`. This is the same premise #174 and #175 withdrew, and the one
  already recorded at `rust/FEATURE-PARITY.md:1988`. The server-side copy is a lane invention, so there is
  nothing to merge.
- temporary-file expiry: the branch's `ensure_files_field_temporary_expiry` and
  `reap_expired_files_field_pending_prefixes` are absent by name only. main carries the behaviour in
  `rust/crates/server/src/file/upload.rs` as `reap_expired_temporary_file` (:1549), `cleanup_stale_files`
  (:1591), `cleanup_loop` (:1815) over `TEMPORARY_FILE_EXPIRES_AFTER_SECS` (:41),
  `PENDING_FILE_MAX_AGE_SECS` (:39), `PENDING_FILE_CLEANUP_BATCH_SIZE` (:42) and `PENDING_UPLOAD_DELETE`
  (:65), pinned by `a_completed_upload_that_is_never_attached_expires_and_is_reaped` (:2031) and
  `cleanup_leaves_a_soft_deleted_row_outside_the_files_field_folder` (:2113).
- webhook admission: the field the branch adds to `webhook/dispatch.rs` is main's
  `pub rate_limit_admitted` at `rust/crates/server/src/webhook/queue.rs:116` (a file move, not an omission)
  with `with_rate_limit_admission` (:144) and the assertions at :1168 and :1273, and the production half is
  `admit_events` at `rust/crates/server/src/webhook/service.rs:507`.
- viewer-timezone dates: main gained `relative_distance_in_zone` at
  `rust/crates/front-core/src/date_format.rs:253` in `501a4982 "Render date-time cells in the viewer timezone"`
  (2026-12-01T18:13), which postdates `feature/records-plane-fetch`'s tip by about 18 hours. The branch's
  remaining half was a call-site change recorded as #271. Batch U merged that half in `d0450d94`, and it has
  been reverted: the two `core_index.rs` sites sit behind the reference's **label** renderers
  (`WorkflowCoreShowPage.tsx:183`, `CoreAgentFormContent.tsx:171` → `beautifyPastDateRelativeToNow`), and the
  measured label is zone-invariant — `rust/parity/relative-tz/label-zone-UTC.json`,
  `-Asia_Tokyo.json`, `-America_Los_Angeles.json`, `-Asia_Saigon.json` all answer `7 days ago` for the same
  instant while only the `format()` tooltip moves. `main` now pins that with
  `the_relative_label_takes_no_viewer_timezone` (`date_format.rs:533`, five reference-band rows; non-vacuity:
  a temporary `OffsetMinutes(420)` body turns it RED with `left: "1 day ago" right: "2 days ago"` at
  `2026-12-01T17:18:17.975Z`, restored GREEN at 17 passed).

`feature/re-measure-batchK-r2` carries no Rust. It holds the batch K round-2 differ baseline (76 rows /
49 groups) that main deliberately does not have: main already tracks `api-surface-diff-2026-12-03-batchK.json`,
`-round3.json` and `-batchK-confirm.json`. Landing a superseded baseline next to the current one is what #262's
provenance stamp exists to prevent, so the round-2 artifacts stay on the branch.

**Open rows from this sweep.**

- #271 — the relative label diverges from the reference band at 15 of the 37 measured offsets, grouped by
  `rust/parity/relative-tz/label-band-census.py` → `label-band-census-main.json`. Premise
  corrected by `feature/relative-tz`: the gap is NOT a missing viewer timezone. Upstream
  `twenty-front/src/utils/date-utils.ts:96-120` reads no zone (`formatDistanceToNow(parsedDate,
  {addSuffix:true, locale, includeSeconds:true})`, and date-fns `formatDistance` has no `timeZone` option), so
  threading `GridTimezone::viewer()` into `relative_distance` moves the port away from the reference. The
  census re-implements `relative_distance` (`date_format.rs:249-251`) and `format_distance`
  (`date_format.rs:281-320`), branch for branch including chrono's half-away-from-zero `f64::round`, and scores
  every row of `rust/parity/relative-tz/reference-band-table.json` (date-fns 4.4.0 inside `twenty-ref`, `TZ`
  swept over four zones):
  (a) `seconds-tiers-absent`, 5 rows — `5s`/`10s`/`20s` render `less than a minute` where the label path answers
  `less than 10 seconds` / `less than 20 seconds` / `half a minute`, and `40s`/`59s` render `1 minute` where it
  answers `less than a minute` (the `includeSeconds:true` tiers);
  (b) `utc-calendar-prebucket`, 5 rows — `relative_distance` at `date_format.rs:249-251` buckets on the UTC
  calendar date before formatting, which the label path does not do, so `12h`/`20h`/`22h`/`23h`/`23h59m` render
  `1 day ago` where the reference holds `about N hours ago`;
  (c) `early-hours-to-days-flip`, 3 rows — `36h`/`41h`/`41h59m` render `2 days ago` where the reference holds
  `1 day ago` until 42 h;
  (d) `long-band-prefix`, 2 rows — `60d` answers `about 2 months ago` where the reference says `2 months ago`,
  `300d` `about 10 months` vs `10 months`. The `365d`/`400d`/`800d` year bands agree
  (`about 1 year`, `about 1 year`, `about 2 years`); an earlier hand count called them divergent by
  transcribing `format_distance` as continuing to count months past 365 d, which the `days < 365` guard at
  `date_format.rs:306` forbids — groups (c) and (d) together are the same 11 rows as
  `band-function-vs-datefns.json` minus the 5 seconds rows it counted once.
  Group (b) is the only one a viewer zone could touch, and only in the wrong direction. Fixing (a)–(d) is a
  band-function rewrite in `format_distance` (`date_format.rs:281`) plus removing the pre-bucket from the label
  path only — the field-display path (`format_date_time_at`, `date_format.rs:200-223`) must keep its zone and
  must NOT gain the seconds tiers. The live DOM pair this row used to ask for exists now:
  `rust/parity/relative-tz/dom-leg.md` plus eight captures (4 viewer zones x 2 sides) of the People grid
  `Creation date` cell for one instant, `createdAt 2026-11-28T16:44:12.635Z`, one row on each side
  (`grid-row-identity.json`: reference `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed`, port
  `8136c07b-d9fe-4972-ba5e-a44ae47ae287`). Both sides agree in all four zones — UTC, Asia/Ho_Chi_Minh and
  America/Los_Angeles `5 days ago`, Asia/Tokyo `4 days ago` (`grid-zone-comparison.json`), including the Tokyo
  boundary where raw elapsed is `4d19h` and both shorten to `4 days ago` rather than the elapsed-based answer.
  Markers `PORT_<zone>_RC=0` and `REF_<zone>_RC=0` x4 (`/tmp/reltz/port-<zone>.log`,
  `/tmp/reltz/ref-<zone>.log`) are carried in `provenance.json`. The viewer zone therefore already behaves on
  the field-display path; what is left in #271 is the band function and the label pre-bucket, not a threading
  task. What still has no live twin is the label surface itself: `core_index.rs:1439`/`:1635` render
  `Created <label>` on `/workflow/:coreWorkflowId` and `/agent/:agentId`, and `coreWorkflows.totalCount = 0` on
  both sides while the reference answers `findManyAgents` with `PERMISSION_DENIED` for this credential — no row
  was written to manufacture one, and the reference read-back is SELECT-only psql showing nothing beyond
  `core.userSession` sign-in rows (`reference-write-audit.json`). The lane branch is NOT mergeable and was not
  merged: `feature/relative-tz` tip `d8c8f46b` still carries the reverted threading (`date_format.rs` +83,
  `core_index.rs` +5) and lacks batch U's workflow legs, so only its `rust/parity/relative-tz/**` evidence
  landed here; its own `#271` ledger section, which says `11 of the 37 offsets`, is superseded by the census
  number above (`band-function-vs-datefns.json` counted the seconds family separately).
- #271b — CLOSED by #285 on this branch (`## #285` below); the row was accurate for `origin/main`
  `8cfadf7a`, where the line number is `187` rather than the `184` this bullet originally recorded. At that
  tip `set_user_timezone` has no production caller (`git grep -c apply_workspace_member_timezone
  origin/main -- rust/crates/front-app/src/auth.rs` prints nothing), so every zone-aware format falls back
  to browser detection, while the reference prefers `getTimeZoneFromWorkspaceMember.ts:8-10` and only then
  `detectTimeZone.ts:5`. The member read landed here at `auth.rs:487` → `auth.rs:504` → `auth.rs:514`
  (`3b4e6ddb`), and measuring it in a browser exposed a second defect behind the missing caller:
  `intl_date_time_format` (`date_format.rs:33`) passed the options object as `Intl.DateTimeFormat`'s first
  (locales) argument, so no `timeZoneName` part existed, `browser::timezone_offset` returned `None`, and
  every `GridTimezone::Iana` viewer zone became the browser offset regardless of wiring. Both halves are
  measured in `rust/parity/relative-tz/member-zone-dom-pair.json`.
- #272 — CLOSED as already measured, not by this sweep. `abort_files_field_upload`
  (`origin/feature/file-attachment-hardening-gpt:rust/crates/server/src/file/upload.rs:1348`) looked like the
  one symbol with no main counterpart, but main already settled both halves of it. The branch's abort idea is
  recorded as superseded at `rust/UI_PARITY.md:1982` ("Main already supersedes: principal-kind in
  permissions/context, abortFileUpload and the files-field URL enrichment"), and the parity status of main's
  own root was live-probed on 2026-12-01: `rust/UI_PARITY.md:9655-9663` records that `currentWorkspace`,
  `recordPermissions`, `createFileUpload`, `completeFileUpload` and `abortFileUpload` were each queried against
  the reference and answered `Cannot query field … on type "Query"/"Mutation"`, so they stand as accepted
  port-only surface rather than as unported reference roots. Re-confirming that probe is #257's job, not a new row.
- What the sweep leaves genuinely owed on the file plane is the item `rust/UI_PARITY.md:1982-1984` calls the
  AppTarball OAuth-only upload guard, which is absent from main (`git grep` over `rust/crates/server/src` finds
  `AppTarball` in `file/folder.rs`, `metadata/api/selection.rs`, `metadata/api/service.rs` and
  `query/entry/graphql.rs` but nothing that restricts an upload by client kind). The branch's wording is
  however wrong, so the row is re-scoped rather than ported: upstream
  `file/file-upload/resolvers/file-upload.resolver.ts:36-48` and `:82-93` list `oauthClient: true` alongside
  `userSession` (`standard`/`impersonated`/`playground`), `apiKey: true` and `application: true` — an allowed
  set, not an OAuth-only gate — and the second root additionally carries
  `requiredPermissionFlags: [PermissionFlagType.UPLOAD_FILE]` while the first carries `[]`. That asymmetry is
  the contract worth a port pin. The other replay item, `pendingUploadExpiresAt`, has no upstream column at
  all: `grep -rliE 'pendingUploadExpiresAt|temporaryMediaExpiresAt'` over `twenty-server/src` returns zero
  files, so it is a port-side name and needs an upstream anchor before anyone implements it.

## Core-plane introspection: what the two handed-off `__schema` rows actually are (#276)

The meta-converge lane handed over two DIFF legs from `rust/parity/workflow-wake/wait-contract-2026-12-03.json`
(md5 `3f00ed24420d636edd8a6d500f9ac1e3`, both sides HTTP 200, captured 2026-12-03T09:51Z against the `:3000`
server of that batch, produced by `rust/parity/workflow-wake/capture-wait-contract.py` with reads only). Both
are real contract gaps, not instrument artifacts: the leg sends `query { __schema { types { kind name } } }` to
the reference's `/graphql` and the port's `/graphql` and compares the name sets, so nothing in the differ's
`CORE_ROOT_FIELDS` parsing (#218, `rust/tools/api-surface-diff.py:314` and `:338`) contributes a row here.
Set arithmetic on the stored bodies: port 629 entries, reference 664, 608 common, 21 port-only, 56 ref-only.

Four causes, all anchored:

- **The `__Schema` field names leak into the type list.** `schema_type_specs` seeds its spec vector with five
  `field_entry(...)` rows at `rust/crates/server/src/query/entry/graphql.rs:4150-4154` (`queryType`,
  `mutationType`, `subscriptionType`, `types`, `directives`), and `introspect_schema`'s `"types"` arm at
  `:5180-5185` maps over every spec in that vector. So the port answers `__schema.types` with five introspection
  FIELD names as TYPE entries; the reference's 664-entry list contains none of them. These five need to leave the
  types vector without breaking the `queryType`/`mutationType` arms at `:5167-5178`, which look up specs named
  `Query` and `Mutation` and therefore do not depend on the seeds.
- **No introspection meta-types are published.** The port's list contains zero `__`-prefixed entries; the
  reference publishes eight (`__Schema`, `__Type`, `__Field`, `__InputValue`, `__EnumValue`, `__Directive`,
  `__DirectiveLocation`, `__TypeKind`). A client that introspects the core plane cannot resolve the type of any
  introspection field today.
- **Built-in scalars are missing and two custom ones are extra.** Ref-only: `String`, `Boolean`, `Int`, `Float`,
  `ID`. Port-only: `Date`, `RawJson` — names the reference's core list does not declare, while `DateTime`, `JSON`,
  `TSVector` and `UUID` are in the common 608.
- **Filter and relation input families are unported.** All 56 ref-only names account exactly into these buckets:
  32 filter types (16 per-enum `*EnumFilter`, 8 per-object `*FilterInput`, 8 scalar filters — `StringFilter`,
  `IntFilter`, `FloatFilter`, `BigFloatFilter`, `BooleanFilter`, `TSVectorFilter`, `RawJsonFilter`, `ArrayFilter`),
  9 morph-relation inputs (`CampaignDelivery`/`MessageSuppression`/`ShortLink` × `ConnectInput`/`RelationInput`/
  `WhereUniqueInput`), 2 cursor types (`ConnectionCursor`, `Cursor`), the 8 meta-types above, and the 5 built-in
  scalars. The same naming rules already exist in main: `record_enum_type_name` at
  `rust/crates/server/src/query/entry/schema.rs:990-996` emits `<Object><Field>Enum` and
  `record_composite_where_input_name` at `:998-1004` emits `<Object><Field>WhereInput`. The remaining sixteen
  port-only names — `Date` and `RawJson` above, plus `FileUploadTarget`, `FileWithSignedUrl`,
  `ObjectRecordFilterInput`, `ObjectRecordsPermissions`, `RecordPermissionsDTO`, `RecordPermissionsResult`,
  `RecordTargetInput`, `RowLevelRecordsPermissions`, `SearchRecord`, `SearchResultConnection`, `SearchResultEdge`,
  `SearchResultPageInfo`, `User`, `UserWorkspace` — are port-side types the reference core plane does not declare;
  each needs a keep/retire decision rather than silent deletion, since front-core consumes several of them.

The sibling leg `workflow-run-shape` (`__type(name: "WorkflowRun") { fields { name type { kind name ofType {
kind name } } } }`, same artifact) has exactly one field delta: `status` is `SCALAR String` on the port
(`rust/parity/workflow-wake/wait-contract-2026-12-03.json`, port body) against `NON_NULL` →
`WorkflowRunStatusEnum` on the reference. `WorkflowRunStatusEnum` is published as `kind: ENUM` by both sides in
the same artifact's type lists — the port reaches that name through `record_enum_type_name`, since no literal
`WorkflowRunStatusEnum` exists anywhere in `rust/crates/server/src` — so the enum type exists and only the field's
type reference is wrong; the field also needs the non-null wrapper. The site that writes `String` there is not yet
pinned: a grep of `rust/crates/server/src` for a literal `"WorkflowRun"` object spec returns only
`rust/crates/server/src/standard_objects/definitions.rs:13846` (a `MORPH_RELATION` field labelled WorkflowRun),
so the spec reaches `schema_type_specs` through the metadata-driven object loop at
`rust/crates/server/src/query/entry/graphql.rs:4614` or `:4872` — and the standard field itself is already declared
`field_type: "SELECT"` with description "Workflow run status" at
`rust/crates/server/src/standard_objects/definitions.rs:14104`, so whoever takes this row root-causes the mapping
before changing an assertion. The reference's
field order differs from the port's on this type too (reference leads with `updatedBy`, `state`, `status`; the port
with `id`, `createdBy`, `createdAt`); that belongs to the declared-order family, not to this row.

**Ceiling on the numbers.** The 629/664 counts and the 21/56 split are measurements of the build that served
`:3000` at 09:51Z, so they carry the same staleness risk #262 was raised for. The first three causes are confirmed
in source at `965dc9b0` and therefore stand as live defects; the counts must be re-run against the batch tip, with
the port rebuilt from the tree being scored, before anyone uses 664 as an acceptance target.

## Stage-1 signed `__type` on /metadata is answered with the credential-LESS refusal intact (#268 stage 1, measured 2026-12-03, base `517e48a5`)

The port's `/metadata` plane now resolves `__type(name: ...)` for token holders the way the reference's signed
introspection does: `kind`/`name` per selection, `enumValues` answered as ENUM-shaped objects filtered by
`includeDeprecated` against the measured ENUM_VALUES set (the one `@deprecated` entry,
PageLayoutTabLayoutMode/CANVAS, stays hidden until asked), scalars answered `SCALAR`, unknown names `null` in
`data.__type` rather than an error. The credential-LESS refusal is byte-identical to before: an unsigned
`__type { kind name }` still produces the two `disabled()` errors (root + meta-typed subfield) the reference
emits at the 497-byte shape, and the six credential-boundary pins keep their original assertions. The answer
layer is `rust/crates/server/src/metadata/api.rs` (`IntrospectionOutcome::Answer` for signed Query roots whose
name is `__type`, gate `has_bearer_token`) + `rust/crates/server/src/metadata/api/selection.rs`
(`type_introspection_root`, `introspection_type_answer`, `enum_values_answer`, `resolve_introspected_type`,
`enum_value_answer`, plus `collect_meta_errors` threading the refuse flag so the unsigned path is unchanged).
Non-vacuity: `FLIP_RED_RC[f1-signed-type-answer-branch]=101` names
`a_signed_introspection_outcome_answers_the_type_root`; `FLIP_RED_RC[f2-enum-values-answer-arm]=101` names the
two enumValues-arm consumers; both GREEN at 0 with `RESTORED_DIFF_LINES=0`, re-proven on the merged tree
(`/tmp/mc-flip-267.log`, post-merge aggregate `RED_PAIRS=13 RED_101=13 GREEN_0=13 RESTORED_NONZERO=0
PATCH_FAIL_COUNT=0` in `/tmp/mc-post-merge-flips.log`). Open for stage 2: the full `__schema` document (the
reference's complete GraphiQL document measures 1,649 B with 23 enumValues, captured by
`rust/parity/meta-converge/capture-introspection-268.py` once the port binary is rebuilt from this tree), and
the two wake-contract legs re-run by `rust/parity/meta-converge/capture-wait-contract-rerun.py`.

## #273 upload-guard asymmetry closes as a premise correction: upstream's create root is NOT flag-free (measured 2026-12-03, upstream checkout `twenty-v2.61.0`)

The ruling premise was that upstream declares `createFileUpload` with `requiredPermissionFlags: []` while
`completeFileUpload` requires `[PermissionFlagType.UPLOAD_FILE]`, so the port's create guard is a wrong
contract. Measured against the actual v2.61.0 layout
(`packages/twenty-server/src/engine/core-modules/file/file-upload/` — not the older `modules/core/` path): the
create root carries TWO guards — `AccessPolicyGuard({..., requiredPermissionFlags: []})` at
`file-upload.resolver.ts:33-47` **plus** `CreateFileUploadPermissionGuard` at `:48` — and the dedicated guard
(`guards/create-file-upload-permission.guard.ts:30-63`) imposes the real requirement: AppTarball with a scoped
calling application is denied, PENDING_CREATION/ONGOING_CREATION workspaces are allowed without flags, and
otherwise `fileFolder === CorePicture` accepts ANY of
`[UPLOAD_FILE, WORKSPACE, WORKSPACE_MEMBERS, PROFILE_INFORMATION]`
(`constants/core-picture-upload-permission-flags.constant.ts`) while every other folder requires UPLOAD_FILE.
The port's `require_file_upload_permission` (`rust/crates/server/src/query/entry/graphql.rs:3715-3772`)
implements all four behaviours with the same OR-of-flags semantics, and the dispatch calls it on
`createFileUpload` at `:3652` (folder + activation bypass), `completeFileUpload` at `:3663` and
`abortFileUpload` at `:3667` (UPLOAD_FILE only). The battery's create refusal assertion (`:5811`) therefore
matches the measured upstream contract, and it already asserts shape rather than absence of an error:
`:5841-5844` checks `code == FORBIDDEN` and `extensions["subCode"] == "PERMISSION_DENIED"` on all three
errors and `:5845-5852` pins the no-row-written invariant — nothing to re-point, nothing to soften, no
product-code change proposed. Additionally `abortFileUpload` has no upstream anchor to re-point at: a search
of the v2.61.0 checkout for `abortFileUpload` returns zero hits in both `packages/twenty-server` and
`packages/twenty-front` (rg rc=1), so the root is port-only and its guard half stays as-is; the #272
abort-vs-cancel closure is untouched.

## #268 deliverables (a)+(d) measured two-sided: the complete document and the wake-contract legs (2026-12-03, port sha `b2cd9792`)

Stage-1 legs answer identically on the wire (`rust/parity/backend/introspection-2026-12-03-stage1.json`):
`WorkflowActionType` full enum reads 1,649 B with 23 enumValues on BOTH sides; PageLayoutTabLayoutMode reads
124 B/2 values with `includeDeprecated` omitted and 336 B/3 values with it set (the CANVAS entry stays hidden
until asked); unknown `__type` names answer `null` on both. Stage-2 scope is now measured, not estimated: the
reference's complete GraphiQL-style introspection document answers 1,067,276 B with 730 types and 5
directives, while the port refuses it with `Too many nested fragment spreads.` (110 B) — a document-depth
limit in the metadata parser blocks the reference's document shape before introspection is even evaluated —
and a signed `__schema { queryType { name } }` still returns the two `disabled()` errors (339 B), the stage-2
placeholder. The wake-contract rerun (`rust/parity/meta-converge/wait-contract-rerun-2026-12-03.json`, port
sha `b2cd9792` stamped by the capture script): `workflow-run-read` 38/38 B, `workflow-run-status-enum`
221/221 B with 7 enumValues, `workflow-action-type-enum` 591/591 B with 23 enumValues — the two legs that
#268 unblocked are CLOSED. `wake-up-surface` (on /metadata) still carries the two-error refusal and stays
blocked until the full `__schema` executor lands. `core-wake-up-surface` measures 38,599 B reference vs
36,532 B port with 629 types — the #276 type-list rows stand.

## #277 re-measured on the merged tree: `WorkflowRun.status` is already `NON_NULL → WorkflowRunStatusEnum` on both sides (2026-12-03, port sha `b2cd9792`)

The two-sided `__type(name: "WorkflowRun")` capture has identical field-type objects for all 18 fields,
including `status` = `{"kind": "NON_NULL", "ofType": {"kind": "ENUM", "name": "WorkflowRunStatusEnum"}}` on
both the reference and the port (the earlier SCALAR-String row was measured against a pre-batch-T port). The
only remaining `workflow-run-shape` divergence is field DECLARATION ORDER (reference leads `updatedBy`,
`state`, `status`; port leads `id`, `createdBy`, `createdAt`), which belongs to the declared-order family.
No `query/entry/**` edit is proposed for the status type; the 629-vs-664 type-list gap stays with #278.

## REST batch segment order is inverted against the reference (#280)

Measured 2026-12-03T11:58Z, read-only GET legs on both sides, no request bodies, no row written
(`rust/parity/backend/rest-batch-route/2026-12-03-batch-order.json`). The control leg
`GET /rest/companies?limit=1` answers 200 with the list on both sides, so the delta below is not an
auth or seeding artifact.

| leg | reference (2.61.0, :3001) | port (main@`29ae882d`, build 17:54, :3023) |
| --- | --- | --- |
| `GET /rest/batch/companies?limit=1` | 200, the companies list | 400 `object 'batch' not found. eg: companies` |
| `GET /rest/companies/batch?limit=1` | 400 `'batch' is not a valid UUID` | 405 `Method not supported.` |

The reference puts `batch` FIRST and strips it during path parsing, not during routing:
`packages/twenty-server/src/engine/api/rest/core/controllers/rest-api-core.controller.ts:55`
registers `@Post('batch/*path')` for `createMany`, and
`packages/twenty-server/src/engine/api/rest/input-request-parsers/path-parser-utils/parse-core-path.utils.ts:38`
returns `{object: queryAction[1]}` whenever `queryAction[0] === 'batch'`. Because `parseCorePath` is
shared by every core method, a GET to `/rest/batch/companies` matches `@Get('*path')`, is still
stripped, and answers the list — which is exactly the 200 above. The same file gives the second leg:
`/rest/companies/batch` falls to `:63-67`, `isValidUuid('batch')` fails and the response is the 400
UUID message.

The port tests the second segment instead of the first:
`rust/crates/server/src/query/entry/rest.rs:376-383` takes `reserved = path.get(1)`, and when that is
`"batch"` resolves the object from `path[0]` and requires `Method::POST`. So the port only serves the
spelling the reference rejects, and rejects the spelling the reference serves. The dispatcher's own
error text already advertises the reference order —
`rust/crates/server/src/query/entry/rest.rs:450` and `:630` print
`Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies` — so the parser and
its message disagree inside one file. The route mount is
`rust/crates/server/src/query/entry/rest.rs:76-78` (`/{*path}` under a `/rest` nest), so the tail
arrives as `["batch","companies"]` and the fix stays inside `dispatch_rest`.

Two consequences the fix must carry, not just the swap:

- The batch strip is method-independent. After the swap, `GET /rest/batch/companies` must answer the
  list (the reserved word is consumed, the remaining segments parse as object-only), while
  `POST /rest/batch/companies` keeps the `createMany` body contract. A 405 for a non-POST batch leg
  is the port's invention and is what the second measured row above shows.
- The sibling reserved segments live at the same place: `parse-core-path.utils.ts:42-48` treats
  `duplicates`, `groupBy` and `merge` as LAST-segment suffixes (object stays `queryAction[0]`), and
  `:16-20` allows a third segment only for `PATCH .../restore`. That is #251's last-segment rule; the
  batch rule is its first-segment counterpart and the two should be ported as one parse, otherwise a
  path with three segments still diverges.

Instrument gap, recorded as part of this row: `rust/tools/api-surface-diff.py` had no batch-route leg —
a grep for `batch` over the tool returned only comment prose, and zero rows in the pre-fix ledger
mentioned batch. So the 139-row count did not contain this divergence; it was invisible to the
instrument, not passing. That leg landed before the fix: `e9982f7e` probes both spellings on both
sides, and `100d9de3` reads the response *body* as well as the status, so a same-status refusal on one
spelling cannot hide the other divergence. The batch U re-measure (`/tmp/measure-batchU2.log`,
`MEASURE_RC=0`, 2026-12-03T12:30:39Z, artifact
`rust/parity/backend/api-surface-diff-2026-12-03-batchU-seeded.json`) reports `rest batch-route
comparisons: 2 (2 divergent)` and emits exactly two rows of the new family
`rest-batch-route/rest-batch-segment-order`, both anchored at
`rust/crates/server/src/query/entry/rest.rs:378`:

- `GET /rest/batch/companies` — reference 200 `application/json` len 1917 (`{"data":{"companies":…}`),
  port 400 `{"statusCode":400,"error":"BadRequestException","messages":["object 'batch' not found. eg:"]}`.
- `GET /rest/companies/batch` — reference 400 `"'batch' is not a valid UUID"`, port 405
  `MethodNotAllowedException` with len 91. The status halves differ *and* the bodies differ, which is
  the case `100d9de3` exists to catch.

Ledger movement is fully attributed to that leg: 139→141 rows, 130→132 `apiDivergences`, 92→93
groups, `dataDerived` 0 and `measurementGaps` 9 unchanged, and a row-level diff of the two committed
artifacts gives ADDED 2 / CLOSED 0 — both additions in `rest-batch-segment-order`. So the count went
up because the instrument can now see a divergence, not because the port regressed. The one other
number that moved is accounting: `metaFieldsExcluded.portCore.types` went 0→8 (the port's core schema
now names 8 `__`-prefixed types, which the exclusion drops from every denominator, as it already did
for the reference's 8); `portCoreTypes` raw 637 → 629 after the drop, `portCoreRootFields` 540
unchanged, and core coverage still reads 534/534 ops, 15226/15226 DTO fields, 534/534 DTO types with 0
rows. Closing #280 now needs only the parse fix, and its closing measurement is a capture.

The run is reproducible without a `/tmp` recipe: `sh rust/tools/measure-batch-ledger.sh` builds
`-j 2 -p nudge-server`, seeds on `$SEED_PORT` (3027) with its own instance, then measures on
`$MEAS_PORT` (3021) through `rust/tools/differ-fidelity-run.sh`, and stamps `BUILD_RC`, `BIN_FRESH`,
`SEED_READY`, `SEED_RC`, `MEASURE_RC` into its log. Its staleness guard reads the linker's dependency
list (`rust/target/debug/nudge-server.d`, 314 sources) instead of scanning `rust/crates`, which is what
rejected the batch U run: `find rust/crates -name '*.rs' -newer <bin>` reported 2 files, both frontend
(`front-app/src/pages/core_index.rs`, `front-core/src/date_format.rs`), neither of which links into the
server binary. Proven non-vacuous — touching `crates/core/src/ids.rs` makes the guard name that path,
restoring its mtime returns it to zero.

## The twelve rest-framing rows decompose into four causes, only two of them framing (#281)

Ledger anchor for all twelve is `rust/crates/server/src/routes/mod.rs:41` (kind `framing`, surface
`rest-framing`, in `rust/parity/backend/api-surface-diff-2026-12-03-batchU-seeded.json`), and the
differ's own cause census is `restFraming.causes = {method-dispatch: 3, header-set: 4,
caching-header: 3, empty-body-acceptance: 2}` over `comparisons: 51, cleanComparisons: 39`. Re-measured
uncredentialed and read-only on both sides 2026-12-03T12:08Z
(`rust/parity/framing/2026-12-03-method-and-etag.json`, port = `:3024` off the 17:54 build of
`origin/main@8945db42`, reference = the 2.61.0 container with the `ws-17jjf9u2…localhost:3001` Host
header) so each cause has the reference's literal bytes next to the port's.

**Cause 1 — a matched path with the wrong method answers Axum 405 instead of the reference's Nest 404.**

| leg | reference | port |
| --- | --- | --- |
| `POST /healthz` | 404 `{"message":"Cannot POST /healthz","error":"Not Found","statusCode":404}`, `etag: W/"47-H2iUXXJ/sN/6ZIsErGshXAHUOVs"`, `content-type: application/json; charset=utf-8` | 405, `allow: GET,HEAD`, empty body, no `content-type`, no `etag` |
| `GET /oauth/introspect` | 404 `Cannot GET /oauth/introspect`, `etag: W/"4f-…"` | 405, `allow: POST` |
| `POST /auth/apps/authorize` | 404 `Cannot POST /auth/apps/authorize`, `etag: W/"53-…"` | 405, `allow: GET,HEAD` |
| `OPTIONS /healthz`, `OPTIONS /healthz`-shaped preflights | 204, no `allow` | 204 with `allow: GET,HEAD` |

The mechanism is a routing shape, not a handler: `routes/mod.rs:82` installs
`.fallback(not_found_fallback)`, which already emits the Nest envelope for an unmatched PATH, but
Axum's `MethodRouter` answers a method mismatch on a path that IS registered (`/healthz` at
`routes/mod.rs:52` is `get(health::healthz)` only) before the router fallback is consulted, and it
adds `Allow`. Nest registers one handler per method and falls through to its 404 for everything else,
including `OPTIONS`, which the CORS layer answers with 204 and no `Allow`. So the fix is a
method-mismatch handler for the API paths, not another word in `not_found_fallback`.

**Cause 2 — the entity tag is missing on every non-JSON body, while the algorithm is already correct.**
The reference tags `text/html; charset=utf-8` (`GET /emailing/unsubscribe`, 685 bytes,
`W/"2ad-IfyMsx4P6aJ0dGwzCJxbQOtCE4g"`) and `application/linkset+json`
(`GET /.well-known/api-catalog`, 1745 bytes, `W/"6d1-QXeE2yAG06+oKYz1P4TgLkMiFyI"`). The port answers
both with no `etag` at all, because `is_taggable` in `rust/crates/server/src/routes/json_etag.rs:57-82`
requires the MIME to equal `JSON_MIME` (`application/json`, `json_etag.rs:20`) with a `charset=`
parameter. The tag FORM needs no work: `entity_tag` at `json_etag.rs:84-90` emits
`W/"<byte length in hex>-<base64 SHA1 with the = padding trimmed>"`, which is exactly the npm `etag`
package's weak tag that the reference uses — the 71-byte reference body above is `W/"47-…"`, and
`0x47 = 71`. The two exclusions the port carries are also already validated by this ledger: the
reference emits no `etag` on `/graphql` or `/metadata` legs, matching `UNTAGGED_PREFIXES` at
`json_etag.rs:18`. So Cause 2 is one predicate: which content types are taggable.

**Cause 3 — three of the twelve rows are not framing at all.** `framing:GET /graphql`
(ref 200 len 89 vs port 200 len 103), `framing:POST /graphql` (ref **400** len 111 vs port **200**
len 103) and `framing:POST /metadata` (same shape) are body-answering divergences on the two GraphQL
planes and belong to #181 (request content-type dispatch). Fixing the framing leg will not move them.

**Cause 4 — one row is a document-size delta.** `framing:GET /.well-known/api-catalog` differs only in
length (1745 vs 1513) with identical content-type and status; that is the discovery/linkset content
family, the same place #240 already re-scoped the open-api rows.

Ceiling, recorded with the row rather than hidden: `run_rest_framing`
(`rust/tools/api-surface-diff.py:4894-4908`) samples `DIFF_FRAMING_CAP` paths, default 12, times
GET/POST/OPTIONS. Twelve rows is therefore the whole *sample*, not a census of the route surface;
a re-measure with a larger cap is the only way to say how many paths carry Cause 1 and Cause 2.

Ownership: `rust/crates/server/src/routes/**` is currently claimed by no live lane, and Causes 1 and 2
are both inside it (`routes/mod.rs`, `routes/json_etag.rs`), so this cluster is the first block that can
go to a fresh lane the moment a slot frees.

## The 8 error-contentType rows are not built by the metadata plane's writer (#297 attribution, measured 2026-12-03, port `:3051`)

The seeded ledger (`rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json`, 8 rows of kind
`error-contentType`) anchors every row at `metadata/api.rs:949` — the `graphql_json_response` builder — but
that anchor does not hold mechanically. The in-process response is already bare: the 405 leg goes through the
same builder and the unit test at `metadata/api.rs:1976-1980` asserts bare `application/json` with the note
"the charset is added by the response layer, not here". On the wire the split is measurable on `:3051`: the
metadata auth-rejection answers `application/json; charset=utf-8` while the core `/graphql` unknown-field arm
answers bare.

Cause A — the three metadata rows (`malformed-bearer`, `expired-token`, `wrong-token-type`): the qualifier is
`rust/crates/server/src/routes/json_charset.rs::json_content_charset`, mounted at `routes/mod.rs:87`. It
qualifies every bare `application/json` response EXCEPT `/graphql`+`/graphql/*` and `/rest/*` refusals with
401/403 (`keeps_bare_content_type`, json_charset.rs:11-18); `/metadata` error legs are not exempted, so the
bare writer's output is re-qualified in transit. `routes/**` belongs to the rest-dispatch lane, and its
unpushed tip `6ee7237b` (`592f79dd`) claims the charset/etag/framing trio moved inside the planes with the
framing axes 8→0 — reconcile that tip before touching anything here.

Cause B — the five core rows (`unknown-field-under-connection-node`, `missing-required-argument`,
`typename-alongside-root-field`, `page-layout-create-bad-payload`, `page-layout-destroy-bad-payload`): the
core plane does NOT reuse `graphql_json_response` (grep: `query/entry/graphql.rs` imports only
`GraphQlError`/parser items from `metadata::api`), and its writer declares
`SERIALISED_JSON = "application/json; charset=utf-8"` at `query/entry/graphql.rs:93`, used at :483 and :626.
Some core arms answer bare (probe measured), the five ledger cases reach charset arms. `query/entry/**`
belongs to the core-introspection lane.

Open tasks: the exempt-or-rework decision sits with the coordinator against rest-dispatch's unpushed tip;
the five `op-extra` roots of #297 (currentWorkspace, recordPermissions, completeFileUpload, createFileUpload,
search) each still need a live `/metadata` probe against the reference — `:3001` was down at capture time
(no listener; sign-in fails), so both the 17-leg `hasLocations` capture and the root probes are queued for
the reference's return.

## Variable-mismatch validation errors carry the reference's definition+use locations, and a list variable at a scalar position is refused (#249, measured 2026-12-03, base `b6f6fe6b`)

The port's variable-validation arm in `rust/crates/server/src/metadata/api/selection.rs` now reproduces the
reference's two-location contract: a variable whose declared type does not fit the argument position produces
`GRAPHQL_VALIDATION_FAILED` with locations `[(definition line, column), (use line, column)]` — the `$` of the
variable DEFINITION and the `$` of its USE, 1-based. `query($id: UUID!){getPageLayout(id:$id){id}}` measures
`[(1,7),(1,36)]` byte-identical on the reference (`:3001` `/metadata`) and the port (`:3051` `/metadata`, built
from `23c887c6`), and the
same holds for the null, absent, Int-at-String and list cases in the rerun artifact
`rust/parity/meta-converge/uuid-var-264/probe-264-rerun-2026-12-03.json` — 7/7 matched, the four location rows
byte-identical. The mechanics: `variable_argument`/`declared_type` return the byte offset of each `$`,
`source_position` converts offset to (line, column), and the mismatch error attaches both.

The second half closes #264's transport residual: a LIST-declared variable at a scalar position
(`query($id: [String!]!){getPageLayout(id:$id){id}}` on `/metadata`) now answers `GRAPHQL_VALIDATION_FAILED` over
HTTP 200 like
the reference, where the port previously answered `BAD_USER_INPUT`/400. Root cause measured in source: the old
`type_compatible` resolved both sides through `element_type`, which erases list-ness, so the list variable
collapsed to a scalar-vs-scalar check, passed, and the array value then failed scalar coercion into a transport
error. The new check rejects a list-declared variable at any non-list position before coercion is consulted.

Non-vacuity: `rust/parity/meta-converge/flip-249.sh` — `FLIP_RED_RC[f1-locations-attachment]=101` names
`variable_type_mismatches_carry_the_definition_and_use_locations`, `FLIP_RED_RC[f2-list-declared-rejection]=101`
names `a_list_variable_at_a_scalar_position_carries_the_type_mismatch_refusal`, both GREEN 0 after restore with
`RESTORED_DIFF_LINES=0`, `ALL_NEW_TESTS_RC=0` (`/tmp/mc-flip-249.log`, stamps 2026-12-03T12:11:59Z).

Open residual for #249: locations on the OTHER validation error kinds — unknown-argument, missing-required and
the scalar-coercion refusals still answer location-less while the reference attaches a root-field location; the
command-menu family rows recorded near the top of this file (`root-field position locations`) need a fresh
two-sided capture before that half can close.

## Top-level validation errors carry the reference's token positions on /metadata (#249 residual, measured 2026-12-03, port `:3051` from the working tree)

The eleven remaining measured kinds now answer the same 1-based (line, column) token as the reference, and the
two-sided capture `rust/parity/meta-converge/loc-249/loc-capture-2026-12-03.json` shows 11 of 12 legs identical
on http/code/message/locations/dataKey. The token rules measured off `:3001`: unknown-argument points at the
argument NAME (1,38 for `bogusArg` on getPageLayout); missing-required at the FIELD name (1,7); scalar coercion
("String cannot represent...") at the VALUE token (1,24 for `id:5`, `id:null`, and the list literal `id:["x"]`
which is NOT recursed into); enum literals at the VALUE (1,24/1,29/1,30); unknown-field at the FIELD name
(1,38); must-have-selection at the FIELD name (1,7); must-NOT-have-selection at the SELECTION-SET `{` (1,21 for
`query{currentUser{id{x}}}` — graphql-js locates the selectionSet node, not the field name); variable-mismatch
keeps its two-location definition+use form from the half landed at `23c887c6`. The unknown-fragment-spread leg
is the neutral control (both sides answer a data error, both location-less) — its agreement voids the verdict
if either side's fixture drifts.

Mechanics: the parser already records every argument as an `ArgumentNode` (name, value, line, column,
value_line, value_column — `metadata/api/graphql.rs`), so argument-level arms locate themselves; the
selection-set position is NOT stored on `FieldSelection` because that struct is constructed in
`query/entry/graphql.rs` (core-introspection's file) and adding fields would break their builds. Instead
`validate_selection` threads the raw document and `selection_set_offset` (in `metadata/api/selection.rs`) scans
from the field's recorded offset — skipping the alias/`:`, the argument group (string-aware, so `)` inside a
literal cannot unbalance it), and directives — to the field's own `{`, converted back to a (line, column) via
the existing `source_position`. A scan miss degrades to a location-less error rather than a wrong one. The
`push` helper attaches a location only when it is not a variable-coercion transport (`BAD_USER_INPUT`), keeping
the #249 variable-half contract intact.

Non-vacuity: `rust/parity/meta-converge/flip-249.sh` grew three legs (log `/tmp/mc-flip-249.log`).
`FLIP_RED_RC[f3-unknown-argument-position]=101` and `FLIP_RED_RC[f4-nested-unknown-field-position]=101` each
name `validation_errors_carry_the_reference_positions`. The first F5 attempt
(`FLIP_RED_RC[f5-must-not-selection-scan]=0`, stamp 12:57:47Z) flipped the ROOT-level must-not arm in
`validate()` and went vacuous — a measured dead end, not a bug: `currentUser` does not resolve through
`ROOT_TYPE_TEXTS` (selection.rs:4579), so the (1,21) pin is produced entirely by the nested must-not site in
`validate_selection`. The corrected `FLIP_RED_RC[f5-nested-must-not-selection-scan]=101` (stamp 12:59:45Z)
removes that site's scan and the test fails exactly on `query{currentUser{id{x}}}` — `left: Some([])` vs
`right: Some([{"line":1,"column":21}])` — then restores with `RESTORED_DIFF_LINES=0` and GREEN 0. The dead-end
leg and its correction are both in the log.

Open divergence recorded, deliberately NOT changed in this batch: `mutation{trackAnalytics(type:5)}` — the
reference answers TWO errors (must-have-selection at (1,10) for the Analytics object root + the enum refusal
at (1,30)) while the port answers only the enum refusal at (1,30), because `trackAnalytics` is absent from
`ROOT_TYPE_TEXTS` (`selection.rs:4579`). Adding it changes `root_declares_nullable_data` and
`is_validated_root` semantics — a separate concern with its own flip. The capture row
`enum-literal-int-track` is the 1 differing leg of 12.
## Core-plane introspection legs (#277, #278) — measured 2026-12-03, lane `feature/core-introspection`

Instrument: `rust/parity/core-introspection/capture-core-schema.py` (new here; main's capture
copies untouched). It sends only `POST /graphql` reads of the form
`{ __schema { types { kind name } } }` / `{ __type(name: "...") { ... } }` to both sides, stamps
`measuredAt` in UTC plus `portGitSha` and `portBuildLabel` inside each artifact (ledger rule #262),
and prints the set arithmetic. Port side is the lane's own `cargo build -j 2 -p nudge-server` from
`CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection`, served on `:3091`; the `:3000` binary was
not used for any number in this section. Reference side is `http://127.0.0.1:3001/graphql` with the
`ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001` host header, read-only throughout.

**Baseline, port `a6320560` (`core-schema-2026-12-03-baseline.json`).** port 615 / ref 664 /
common 594 / port-only 21 / ref-only 70 / `port_duplicate_names=0`; `__*` names in the port list: 0
against the reference's 8; built-in scalars missing: `Boolean, Float, ID, Int, String`. The five
`__Schema` field names sit at list positions 0-4 with `kind: null`, which is the leak #276 recorded.

**Why the #276 counts moved.** That section recorded 629/664 with 608 common and 56 ref-only. The
three deltas against this baseline are all 14 (`629-615`, `608-594`, `70-56`), and 14 is exactly the
size of the `Probe*` family the reference list carries (`Probe`, `ProbeConnectInput`,
`ProbeConnection`, `ProbeCreateInput`, `ProbeEdge`, `ProbeFilterInput`, `ProbeGroupByConnection`,
`ProbeGroupByInput`, `ProbeOrderByInput`, `ProbeOrderByWithGroupByInput`,
`ProbeOrderByWithGroupByAggregateInput`, `ProbeRelationInput`, `ProbeUpdateInput`,
`ProbeWhereUniqueInput`). The 09:51Z capture therefore scored a port workspace that also had those
14 object types, which is the staleness risk the section itself flagged — the arithmetic here is
from a workspace without them.

| leg | commit | port types | common | port-only | ref-only | `__*` | built-ins missing |
| --- | --- | --- | --- | --- | --- | --- | --- |
| baseline `a6320560` | - | 615 | 594 | 21 | 70 | 0 | 5 |
| seeds out of `types` | `a7f04714` | 610 | 594 | 16 | 70 | 0 | 5 |
| meta-types published | `0e9b7a6b` | 618 | 602 | 16 | 62 | 8 | 5 |
| built-in scalars | `680a8749` | 623 | 607 | 16 | 57 | 8 | 0 |

Artifacts: `core-schema-2026-12-03-leg2.json`, `-leg3.json`, `-leg4.json`, each stamped with its
own `PORT_SHA`. `port_duplicate_names=0` in all four.

**Product changes, with anchors.**
- `rust/crates/server/src/query/entry/graphql.rs:4339` — `schema_type_specs` no longer opens with
  the five `field_entry("queryType", ...)` seeds. Those entries described `__Schema` fields, not
  types, so they reached the `types` arm at `:5370` as kind-less type names. The root answers do
  not depend on them: `queryType`/`mutationType` resolve the `Query`/`Mutation` specs by name at
  `:5357` and `:5363`, `subscriptionType` is the constant `Value::Null` at `:5369`, `directives` is
  the empty array at `:5376`.
- `graphql.rs:4148` `meta_type_ref`, `:4164` `meta_field`, `:4184` `meta_enum_values`,
  `:4198` `introspection_meta_specs`, appended at `:5295` — the eight meta-types in the reference's
  order, last in the list. Field names, argument shapes and `ofType` chains were transcribed from
  the live reference captures, not from the GraphQL spec: `__Schema` leads with `description` and
  `__Type` carries `isOneOf`, and the reference's `includeDeprecated` argument is `Boolean!` on
  `__Schema.directives` but nullable `Boolean` on `__Type.fields`/`__Type.enumValues`/
  `__Type.inputFields`/`__Field.args`/`__Directive.args`.
- `graphql.rs:5292` — `String, Boolean, Int, Float, ID` pushed as `SCALAR` specs, so
  `__schema.types` can be walked without a name that resolves to nothing and
  `__type(name: "String")` answers `kind: SCALAR` with `fields`/`inputFields`/`enumValues` null
  (the reference's shape) instead of `data.__type: null`.

**#278 measured as already correct on main.** `WorkflowRun.status` answers
`NON_NULL` → `ENUM WorkflowRunStatusEnum` on both sides in the baseline artifact, i.e. before any
change in this lane. `definitions.rs` already declares the field `field_type: "SELECT"` with
`is_nullable: false`, and the mapping site is the metadata object loop's
`FieldMetadataType::Select => declared_enum_type(...)` at `graphql.rs:5122`; there is no static
`WorkflowRun` spec. The `SCALAR String` row came from the build serving `:3000`,
`/tmp/nudge-target-envelope/debug/nudge-server`, which predates `1e6e7997` (2026-12-03 04:17) and
therefore predates main's tip. The pin `core_schema_declares_workflow_run_status_as_its_enum`
(`graphql.rs:8031`) is non-vacuous: with the `:5122` arm replaced by `scalar_type("String")` it
fails with `left: String("SCALAR")` (rc 101), and the restored byte-identical tree passes (rc 0,
`RESTORED_DIFF_LINES=0`).

**Pins added** (`graphql.rs`, `mod tests`): helpers `core_introspect` `:7554`, `empty_schema`
`:7566`, `workflow_run_schema` `:7570`, `answer_type_names` `:7627`, `meta_type_field_names`
`:7642`, `meta_type_enum_names` `:7658`, `meta_field_type_chain` `:7671`, `meta_field_arg` `:7703`;
tests at `:7726`, `:7774`, `:7805`, `:7913`, `:7996`, `:8031`. Each leg has a RED/GREEN pair from a
temporary revert of the product line, with the RED log naming the failing assertion rather than a
compile error.

**Open rows this section does not close.**
1. `__schema.directives` answers `[]` on the port against the reference's
   `include, skip, deprecated, specifiedBy, oneOf` (`graphql.rs:5376`). Out of scope for these legs;
   no pin asserts a contents beyond `is_array`.
2. #282 — a list supplied to a scalar-typed variable. Measured pair: the port answers code
   `BAD_USER_INPUT` over HTTP 400, the reference answers `GRAPHQL_VALIDATION_FAILED` over HTTP 200.
   On main the mapper is `error_response_with` (`graphql.rs:450`), which returns `StatusCode::OK` and
   drops the `data` key only when every error carries `GRAPHQL_VALIDATION_FAILED` or
   `GRAPHQL_PARSE_FAILED` (`:457-464`), while the arm that currently wins for this input is
   `:546-557` (`BAD_USER_INPUT` / `INVALID_INPUT` / `DUPLICATE_ENTRY_DETECTED`). The fix belongs at the
   variable-coercion raise site, not in that match arm — folding it into the mapper would relabel
   genuine user-input rejections. `GRAPHQL_VALIDATION_FAILED` lives in `metadata/api/errors`, owned by
   the meta-converge lane: read it, do not edit it. Assigned to the sole owner of `query/entry/graphql.rs`.
3. #283 — 43 reference-only type names remain after leg 4 (`57` in the table above minus the 14
   `Probe*` names, which are workspace rows in the reference DB rather than contract). The buckets are
   the filter/relation input families (`Filter`, `OrderBy`, `WhereInput`, `ConnectInput`,
   `RelationInput`, `WhereUniqueInput` per object) and the two cursor types (`Cursor`,
   `ConnectionCursor`). Nothing to measure here until the differ can enumerate the reference's
   per-object input names; the port's own `types` list is already name-clean at
   `port_duplicate_names=0` across all four legs.
2. `Date` and `RawJson` are port-only scalars and this lane did not touch them. Evidence:
   `graphql.rs:4386` publishes `Date, DateTime, JSON, RawJson, UUID` as SCALAR specs; `:5324` maps
   `FieldMetadataType::Date` to `Date`; `:5326` maps `FieldMetadataType::RawJson` to `JSON`, so no
   field ever renders the `RawJson` scalar name and the `:4386` entry is the only reason it appears.
   In the leg-4 artifact the reference answers `__type(name: "Date")` and `__type(name: "RawJson")`
   with `data.__type: null`, while `DateTime`, `JSON` and `UUID` exist on both sides. Someone has to
   decide whether `Date` survives as a port-side scalar or DATE fields fold onto `DateTime`/`String`,
   and whether the unreachable `RawJson` spec is retired.
3. The remaining 57 ref-only names decompose exactly as 32 `*FilterInput`/`*Filter` types,
   9 morph-relation inputs (`CampaignDelivery`/`MessageSuppression`/`ShortLink` ×
   `ConnectInput`/`RelationInput`/`WhereUniqueInput`), 2 cursor types (`Cursor`,
   `ConnectionCursor`) and the 14 `Probe*` names. The `Probe*` family is workspace data, not
   contract: it was persisted by an earlier lane's accepted mutations, so 664 is not a clean
   acceptance target and 43 is the ref-only count to plan against.
4. Field declaration order on `WorkflowRun` (reference leads `updatedBy, state, status`; the port
   leads `id, createdBy, createdAt`) stays in the declared-order family from #276.

## The REST path parses its batch segment, its identifier and its export claim before it looks up an object (#251, #252, #280)

Closed on `feature/rest-dispatch` as two commits: `be032844` (#251, #252) and `b211d6ff` (#280). Each
leg is a RED/GREEN pair on the same test filter, markers in `/tmp/rd/flip-251.log`,
`/tmp/rd/flip-252.log`, `/tmp/rd/flip-280.log`: `FLIP_RED_RC[251-core-path]=101` with 5 named
failures then `FLIP_GREEN_RC[251-core-path]=0` / `test result: ok. 33 passed; 0 failed`;
`FLIP_RED_RC[252-export-refusal]=101` with 4 named failures then `FLIP_GREEN_RC[252-export-refusal]=0`
/ `test result: ok. 32 passed; 0 failed`; `FLIP_RED_RC[280-batch-order]=101` with 4 named failures
then `FLIP_GREEN_RC[280-batch-order]=0` / `test result: ok. 39 passed; 0 failed`. Wire evidence is
the two-sided capture pair in `rust/parity/rest-dispatch/` (`SUMMARY-before.json` measured
2026-12-03T12:16:42Z against `055d0e53`, `SUMMARY.json` measured 2026-12-03T12:24:04Z against
`b211d6ff`, both with `productFilesDirtyAtCapture: false` and the node-count guard held, raw
request/response headers and bodies under `captures-before/` and `captures/`, reference side read-only).
Batch U merged these two commits into `origin/main` as `a8b01ed1` (+ `fe50e964`, three needless-borrow
clippy fixes on the batch-path tests), and the published ledger
(`rust/parity/backend/api-surface-diff-2026-12-03-batchU-seeded.json`, 139 rows) carries the
`rest-batch-route` / `rest-batch-segment-order` family `04b4f8d1` added for this divergence; that
family is what the post-merge re-measure through `rust/tools/measure-batch-ledger.sh` has to drop.

**#280 — the batch segment is the FIRST path segment, for every method.** `batch_prefix` at
`rust/crates/server/src/query/entry/rest.rs:1655` matches the exact lowercase literal `batch` as
`path[0]`, `core_segments` at `:1659` returns the tail after it, and the dispatch at `:376` reads the
object name from that tail, so `POST /rest/batch` keeps the create-many contract (`:378`) while
`GET /rest/batch/<object>/[duplicates|groupBy|merge]` and
`DELETE /rest/batch/<object>` reach the batch handlers instead of resolving an object named `batch`.
The literal is case-sensitive and exact: `Batch`, `batchs` and `/rest/x/batch` are ordinary object
routes, asserted by `the_reserved_batch_word_matches_only_the_exact_lowercase_literal`.

**#251 — the trailing identifier is validated before the object lookup.** The parse in
`core_segments`/`:1676` applies the upstream UUID shape to the last segment first, so
`GET /rest/people/not-a-uuid` answers the reference's identifier refusal rather than
"object not found", and `PATCH .../restore` still allows its third segment. The rule is the upstream
`isUuid` shape, not UUIDv4-only (`the_identifier_rule_is_the_upstream_uuid_shape_and_not_version_four_only`).

**#252 — the record-export claim is checked where the route answers.**
`record_export_request` (`rust/crates/server/src/file/mod.rs:368`) and `record_export_download`
(`:429`) now reject a missing or malformed claim through `record_export_error` (`:646`) with the
reference's envelope, and the object key is built at `:462` as `record-export/<file_id>.csv`, so the
leg does not fall through to the avatar guard.

The core-plane half of the same divergence was handed to the integrator because
`rust/crates/server/src/query/entry/graphql.rs` belonged to another lane; batch V applied it on main as
`&["batch", "companies"],` (`rust/crates/server/src/query/entry/graphql.rs:9506` in this merge), so the
dispatch order and the REST parse now agree. Still open from this block:
`/rest/open-api/core` differs in document size (port 5,038 bytes vs reference 894,909), the
`updateMany`/`deleteMany` batch spellings were not probed because the reference answers them only
with a credentialed mutation, and `GET /file/avatar/<uuid>` differs for a route reason (reference 403
over 69 bytes, tagged; port 404 over 0 bytes), not a framing one.

## #281 Causes 1 and 2: the method mismatch answers the not-found envelope, and the tag follows the charset

Closed on `feature/rest-dispatch`, files `rust/crates/server/src/routes/mod.rs`,
`rust/crates/server/src/routes/json_etag.rs` and `rust/crates/server/src/routes/json_charset.rs`. Evidence: RED pins on the pre-fix tree named in
`/tmp/rd/red281-names.txt` (5 failures, `FLIP_RED_RC[281-method-and-etag]=101`,
`test result: FAILED. 175 passed; 5 failed; 0 measured; 2316 filtered out`), GREEN in
`/tmp/rd/flip-281.log` (`FLIP_GREEN_RC[281-method-and-etag]=0, test result: ok. 180 passed; 0 failed`). The first green attempt failed
to compile (`error[E0433]: cannot find type HeaderName`, `/tmp/rd/flip-281.log:249`), which is not a
verdict; the retry is the recorded GREEN leg. A second RED/GREEN pair (`/tmp/rd/flip-281-head.log`,
`/tmp/rd/flip-281-head-green.log`, markers quoted below) closes the HEAD-tag regression that the first
placement of the layers introduced. Two-sided raw captures live in
`rust/parity/routes-framing-281/` (`SUMMARY-refonly.json`, `SUMMARY-before.json` captured
2026-12-03T12:25:28Z against `b211d6ff`, `SUMMARY.json` captured 2026-12-03T13:23:01Z against
`592f79dd` with `productFilesDirtyAtCapture: false`, each with the port git sha and
`capturedAtUtc` inside, reference side read-only under `captures-refonly/` and `captures-before/ref/`).
The intermediate capture that still carried the regression is kept at `/tmp/rd/SUMMARY-after-v1.json`.

**Cause 1 — a matched path with the wrong method.** Axum answers a method mismatch inside the
`MethodRouter`, and its `RouteFuture` adds the `Allow` header on the way out, so the router-level
`.fallback(not_found_fallback)` never saw the request. Stripping the header from a layer cannot work
either: the header is written by the outermost route future, after every router layer has already
returned. `router()` (`routes/mod.rs:45`) is therefore split in two. `planes` (`:55-94`) keeps every
route, nest, merge, the csrf layer (`:82`) and `not_found_fallback` (`:86`), and carries the framing
trio *inside* it — `json_content_charset`, `json_entity_tag`, `json_body_framing` (`:91-93`). The
outer router serves those planes with `Router::new().fallback_service(planes)` (`:96-97`) and wraps
them with `method_mismatch_as_not_found` (`:98`), `cors_headers` (`:99`) and `powered_by_header`
(`:100`), innermost-first. The guard belongs above the planes because it replaces an answer the plane
already stamped; the trio belongs below it because Axum's route future empties a HEAD body on the way
out, and a tag layer placed outside that point only ever sees zero bytes. So `cannot_route_response`
(`routes/mod.rs:103`) builds the whole envelope itself — the reference's 404 JSON body, the shared
`CHARSET_JSON` spelling (`json_charset.rs:8`) and `entity_tag` (`json_etag.rs:89`) over the exact
serialized bytes — since no layer under the guard can reach a response the guard produces.
`method_mismatch_as_not_found` (`:133`) replaces the answer only when it is the declaration-shaped
refusal — 405, no `content-type`, an exact empty body (`answered_without_a_body`, `:127`). A handler
that wrote its own refusal keeps it: `/mcp` answers `GET /mcp` with 405, `allow: POST` and a jsonrpc
body (`rust/crates/server/src/routes/discovery/mcp.rs:56`), which the guard leaves alone — asserted by `a_handler_answered_refusal_keeps_its_own_status_and_declaration`.
Moving `cors_headers` outside the planes is also what removes the spurious declaration from the
preflight: pre-fix, `OPTIONS /healthz` short-circuited inside a `MethodRouter`-layered chain and the
outer route future stamped `allow: GET,HEAD` on the 204 (measured in the RED failure message); now the
preflight never reaches a `MethodRouter`, so `access-control-allow-methods` survives and `allow` does
not appear.

**The first placement cost the HEAD tag, and the pin that caught it.** The layer set above landed
once with all four layers outside the planes, and the re-capture showed a divergence the pre-fix
capture did not have: `HEAD /healthz` answered 200 with `content-length: 49` and no `etag`, while the
reference tags the same leg `W/"31-dxKeoZI+mvmnahNSR0ys2MInE1I"`. That is `json_entity_tag`'s
`size == 0` early return (`json_etag.rs:36`) acting on the body Axum had already emptied, so the trio
moved back inside `planes`. `a_head_leg_on_a_registered_route_keeps_the_tag_of_its_get_body` is RED on
that tree — `FLIP_RED_RC[head-leg-tag]=101`, `test result: FAILED. 180 passed; 1 failed; 0 measured;
2316 filtered out` (`/tmp/rd/flip-281-head.log`), the etag assertions the only failures — and GREEN
after the move: `FMT_CHECK_RC=1` cleared by `FMT_APPLY_RC=0` (38 lines), `FLIP_GREEN_RC[head-leg-tag]=0`,
`test result: ok. 181 passed; 0 failed`, `COMPILE_ERROR_LINES=0` (`/tmp/rd/flip-281-head-green.log`).
The pin asserts the head leg's `etag` and `content-length` equal its GET leg's and that the head body
is empty, so it cannot be satisfied by a tag the response does not carry.

**A mismatch shape that must keep its own declaration.** The battery gained `c1-put-metadata`
(`PUT /metadata`, bodyless) to test the guard against a raw-plane method refusal rather than a
route-level one. Both sides answer 405 with `allow: GET, POST`,
`content-type: application/json; charset=utf-8` and an exact 107-byte body, untagged, so that refusal
comes from the metadata plane's own `MethodRouter`, never from `cannot_route_response`, and no
`UNTAGGED_PREFIXES` case is needed in the hand-framed envelope.

The re-pointed existing pin is `a_write_method_outside_the_graphql_plane_answers_the_not_found_envelope`
(formerly `a_write_method_outside_the_graphql_plane_is_still_refused`, which asserted 405). It now runs
against the live `crate::routes::router(...)` instead of a one-route fixture and asserts 404, the
absence of `allow`, and the exact 70-byte body, at the same strictness: the measured leg is
`PUT /healthz` → reference 404 over 70 bytes, `content-type: application/json; charset=utf-8`,
`etag: W/"46-WgVdFOiLf2cwNX7F+fjtyST1E3A"`, port pre-fix 405 with `allow: GET,HEAD` and no body.
`every_method_reaches_the_graphql_endpoint_without_a_method_declaration` is untouched: the guard
narrows only 405-shaped answers, so the `/graphql` nest still carries POST/PUT/PATCH/DELETE into the
endpoint.

Live confirmation, from the port instance itself rather than a fixture
(`rust/parity/routes-framing-281/captures/port/c1-*.txt`): `POST /healthz` 404 over 71 bytes tagged
`W/"47-H2iUXXJ/sN/6ZIsErGshXAHUOVs"`, `PUT /healthz` 404 over 70 bytes `W/"46-WgVdFOiLf2cwNX7F+fjtyST1E3A"`,
`DELETE /healthz` 404 over 73 bytes `W/"49-furdN0GoeaBuoJY/OlXCtphcq9M"`, `GET /oauth/introspect` 404 over
79 bytes `W/"4f-HlLLg6o6WjX7tXkk+Y7rkOM0Rb8"`, `POST /auth/apps/authorize` 404 over 83 bytes
`W/"53-y7Zqy9KZUw9MhlxIy9onsnJvoPY"` — each byte-identical to the reference capture of the same leg in
`captures/ref/`, each with `content-type: application/json; charset=utf-8` and no `allow` line.
`OPTIONS /healthz` answers 204 over 0 bytes with no `allow`. `GET /metadata` still answers 200 with
`allow: GET, POST`, the declaration the reference itself sends.

**Battery census after both legs.** `rust/parity/routes-framing-281/probe.py` now runs 29 legs (was
28; the addition is `c1-put-metadata`), two-sided, every method-mismatch leg uncredentialed and
bodyless, with the people/companies `totalCount` guard held on both sides before and after
(`nodeCountGuardHeld: true`), so no leg can write. Divergences by axis, pre-fix → post-fix, over the
fields the ledger's framing leg scores: status 7 → 2, content-type 7 → 2, entity tag 9 → 2 on the
literal and 9 → 1 on presence, `allow` 8 → 0, declared length 9 → 4. The residuals are four legs, and
each belongs to a different cause: `c1-post-metadata` (reference 415 over no body, port 200 over 117
bytes) is Cause 3, the request content-type dispatch of #181; `c2-get-file-avatar` (reference 403 over
69 tagged bytes, port 404 over 0) is route work; `c2-get-api-catalog` diverges on the tag literal and
the length only because the two linkset documents differ in size (1745 vs 1513) — Cause 4, both sides
tag it; `c2-get-frontend-nope` diverges on declared length alone (103,235 vs 6,433), the shell body.
An axis the instrument never compares: `header_order` differs on all 29 legs, the reference answering
with `connection`/`keep-alive` trailing and the port answering in hyper's order with neither. No
framing row turns on header order, so it is recorded here as measured rather than claimed as parity.

**Cause 2 — which legs get an entity tag.** `is_taggable` (`routes/json_etag.rs:58`) dropped the
`application/json` MIME equality and now tags any response whose `content-type` carries a `charset=`
parameter, while the streamed shell stays untagged because the reference serves it through the static
handler that sets `CDN-Cache-Control`/`Cloudflare-CDN-Cache-Control` (`STREAMED_SHELL_MARKERS`,
`routes/json_etag.rs:22`). `UNTAGGED_PREFIXES` (`/graphql`, `/metadata`) is unchanged — both sides
emit no tag there. Measured legs, all reference-side reads: `GET /emailing/unsubscribe` → 400 over
685 bytes tagged `W/"2ad-IfyMsx4P6aJ0dGwzCJxbQOtCE4g"` (text/html + charset, port pre-fix untagged);
`GET /.well-known/api-catalog` → 200 over 1745 bytes tagged
`W/"6d1-QXeE2yAG06+oKYz1P4TgLkMiFyI"` (application/linkset+json + charset, port untagged);
`GET /nope-frontend-xyz` → 200 over 103235 bytes with the two CDN markers and no tag (the port's own shell leg carries `cdn-cache-control` and `cloudflare-cdn-cache-control` over an exact 6,433-byte `content-length`, so the marker rule — not the size guard — is what keeps it untagged); bare
`application/json` writers (`/rest` refusals) stay untagged on both sides, which is why
`a_leg_written_without_a_charset_parameter_carries_no_tag` stays. The tag FORM needed no change —
`entity_tag` already reproduces the npm `etag` weak form byte-for-byte.

Ceilings recorded with the row: `c2-problem-json-accept` in
`rust/parity/routes-framing-281/captures-before/ref/` shows the reference answers an
`Accept: application/problem+json` request with `application/json; charset=utf-8` over 49 bytes, tagged
`W/"31-dxKeoZI+mvmnahNSR0ys2MInE1I"`, so no `problem+json` rule is needed; a taggable reference body
above `MAX_TAGGED_BODY_BYTES` could not be reached on any shipped route, so that constant stays a
port-side buffer guard rather than a parity claim. Cause 3
(`POST /graphql` 400-vs-200, `POST /metadata` 415-vs-200, `GET /graphql` body length) is the
request content-type dispatch of #181 and Cause 4 (api-catalog 1745 vs 1513 body bytes) is the
discovery/linkset content family — neither moves with this commit. `GET /file/avatar/<uuid>`
(reference 403 over 69 bytes, tagged; port 404 over 0 bytes) is still open as route-port work.

## Batch V re-measure: two rows closed for real, one row closed by the instrument (#287, measured 2026-12-03, main `1b2daa0c`)

Ledger moved 141 → 138 rows (132 → 129 API, 0 data-derived), 93 → 92 groups, **0 rows added**. Runner
`sh rust/tools/measure-batch-ledger.sh`, run log `/tmp/measure-ledger-125958.log`, artifacts
`rust/parity/backend/api-surface-diff-2026-12-03-1b2daa0c-seeded.{json,md}`.

- Closed by the port: both `rest-batch-segment-order` rows (`batch-route:GET /rest/batch/companies`
  and `batch-route:GET /rest/companies/batch`), i.e. #280. The differ's batch leg anchors at
  `rust/crates/server/src/query/entry/rest.rs:1656` (was `:378`) and now carries a neutral control leg
  on `/rest/companies` (`restBatchRoute.control.axis = null`), so a fixture difference voids the
  verdict instead of manufacturing a close.
- Re-opened as #287 — the third dropped row is not parity. `missing-route:/rest/ai/generate-text`
  moved out of `rest.catchAllCoveredMissing` (old entry
  `{"mount":"/rest","portHttp":400,"probed":true}`) into `rest.dispatchCoveredMissing` (new entry
  `{"handler":"handler http 400","evidence":"{\"statusCode\":400,\"error\":\"BadRequestException\",\"messages\":[\"'generate-text' is not a valid UUID\"]}","staticDispatcher":false}`),
  and the generated line "route-missing resolved by the port's own behaviour" went 31 → 32. The port
  answers only because the record dispatcher reads `ai` as an object plural and `generate-text` as a
  record identifier; the reference has a real AI REST route there. Two defects, one per side:
  1. Instrument: the REST leg clears a reference-declared path as soon as any port handler answers,
     without comparing that answer to the reference's status and envelope for the same method. The
     same-status-refusal rule commit `100d9de3` added for the batch leg was never applied to the
     dispatcher-clearing bucket (`rust/tools/api-surface-diff.py`, `dispatch_covered` → the summary
     written at `:4648`, read back at `:1659`). Until this leg lands, read 138 as one row optimistic.
  2. Port: the `/rest/ai/*` route family does not exist, so the catch-all record mount shadows it.
     Rides #215 rather than being a new row family.
- Why the first re-measure failed, recorded so the next batch does not repeat it: the runner sourced
  `/tmp/nudge-server.env`, which pins `NODE_PORT=3000`, launched the seed instance with that value,
  and only checked that :3027 was free. The seed died on `Error: binding 0.0.0.0:3000 / Address
  already in use`, and the run reported `SEED_READY=0` with no reason. The runner now sets
  `NODE_PORT`/`SERVER_URL`/`FRONTEND_URL`/`NUDGE_FRONTEND_DIST`/`SKIP_MIGRATIONS` for the seed leg the
  way `rust/tools/differ-fidelity-run.sh:31` does, stamps `SEED_BIND=node_port=3027
  env_node_port=NODE_PORT=3000`, and tails the seed log into the run log when the instance never
  answers, so a port collision is self-evident instead of looking like a stale build.

## #270 — the CODE / LOGIC_FUNCTION steps refuse at a disabled driver, and the code never reaches the step envelope (measured 2026-12-03, lane `feature/wf-steps-2` at `20a683a6`, ledger text read at main `29de65da`)

This closes the two step types #269 left in the live fall-through arm. Before this section the port
answered a `CODE` or `LOGIC_FUNCTION` step with its own build-gap blob (`"<TYPE> <WORKFLOW_ACTION_UNAVAILABLE>"`);
it now answers with the driver refusal the reference produces on an instance with no logic-function
builder, and `MCP_TOOL` stays in the fall-through arm as a measured ceiling.

**The refusal is a deployment property, not a code gap.** `LOGIC_FUNCTION_TYPE` defaults to `DISABLED`
unless `NODE_ENV` is development — `packages/twenty-server/src/engine/core-modules/twenty-config/config-variables.ts:811-814`
— and the driver factory builds a `DisabledDriver` for that value at
`engine/core-modules/logic-function/logic-function-drivers/logic-function-driver.factory.ts:55-60`.
The instance answers `NODE_ENV=production` with `LOGIC_FUNCTION_TYPE` unset
(`rust/parity/workflow-steps-2/reference-config-270.json`, `driverEnv`), so on this reference every
logic-function call lands on the disabled driver.

**Two messages, because two driver methods are reached.** `CODE` with a source builds before it runs:
`modules/workflow/workflow-executor/workflow-actions/code/code.workflow-action.ts:108-116` sends a defined
`code` to `CodeStepRunnerService.run`, whose `getOrBuild` calls `logicFunctionExecutorService.transpile`
(`.../code/services/code-step-runner.service.ts:117-124`) and the executor forwards it to
`driver.transpile` (`logic-function-executor.service.ts:382-387`), which throws
`Logic function transpilation is disabled. Set LOGIC_FUNCTION_TYPE to LOCAL or LAMBDA to enable.`
(`logic-function-drivers/drivers/disabled.driver.ts:34-39`). A `CODE` step without a source, and every
`LOGIC_FUNCTION` step, reaches `driver.execute` instead (`logic-function-executor.service.ts:348`) and
throws `Logic function execution is disabled. Set LOGIC_FUNCTION_TYPE to LOCAL or LAMBDA to enable.`
(`disabled.driver.ts:27-32`). The port models exactly that pair as `DisabledDriverCall::{Transpile, Execute}`
with `disabled_driver_message` selecting the text — `crates/server/src/workflow/actions/exec.rs:3099-3115`.

**What to grep on the port side is the pair of sentence constants, not the code name.** The literal
`LOGIC_FUNCTION_DISABLED` appears nowhere under `rust/crates/server/src/workflow/` — on main and on this branch — because
the reference keeps that string inside its exception enum (`engine/metadata-modules/logic-function/logic-function.exception.ts:23`)
and hands the runner only the message. The observable the port emits is `LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE`
(`crates/server/src/workflow/actions/exec.rs:3064`) and `LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE` (`:3065`);
`DisabledDriverCall::{Transpile, Execute}` (`:3099-3108`) decides which one, and `disabled_driver_message` (`:3110-3115`)
is the single reader. `tests.rs:4039-4061` (`the_disabled_driver_refusal_text_matches_the_reference`) pins both sentences and
the three guard texts against the literals byte for byte, so a rename on either side goes red. Anyone following the ledger title
should search for `LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE` / `LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE`, or for the driver
sentence text, rather than for `LOGIC_FUNCTION_DISABLED`.

**`LOGIC_FUNCTION_DISABLED` is not part of the step output.** That string is a
member of the exception enum (`engine/metadata-modules/logic-function/logic-function.exception.ts:23`) with its
own shortened friendly message (`:61-62`), and the exception is what the driver throws. The executor's
`executeAdmitted` catch logs it and **rethrows** (`logic-function-executor.service.ts:357-368`), so it stays an
exception until `executeStep` catches it and flattens it to `{ error: error.message ?? '…', isUserError }`
(`modules/workflow/workflow-executor/workspace-services/workflow-executor.workspace-service.ts:635-653`).
`WorkflowActionOutput` has no `code` field at all (`.../workflow-executor/types/workflow-action-output.type.ts:3-14`),
and what is persisted for the failed step is `{ status: FAILED, error: <message string> }`
(`workflow-executor.workspace-service.ts:512-517`; `:495-516` is the whole `stepInfo` assembly and no branch
of it adds a code). So the observable contract is the message text plus one
boolean, and the code string is an internal classification. This is a premise correction against the ledger row
as written: #270 asked where the code sits in the envelope, and the measured answer is that it sits nowhere in it.

**Where the code does ride is a different plane, and the port has no handler there.** The GraphQL API surface wraps
the same exception as `ForbiddenError`, whose base constructor writes
`extensions = { subCode: exception.code, userFriendlyMessage, code }` (`engine/core-modules/graphql/utils/graphql-errors.util.ts:70`,
with `ErrorCode.FORBIDDEN` at `engine/core-modules/graphql/utils/graphql-errors.util.ts:164-173`); the logic-function handler routes `LOGIC_FUNCTION_DISABLED` to that class
(`engine/metadata-modules/logic-function/utils/logic-function-graphql-api-exception-handler.utils.ts:41-44`), and the status map
turns it into HTTP 403 (`engine/core-modules/logic-function/logic-function-executor/utils/get-logic-function-exception-http-status.util.ts:31-33`).
So the string belongs to a **root** response, never to a step record. The port already uses that `subCode` convention
(`crates/server/src/file/upload.rs:157`, `crates/server/src/api_rate_limit/error.rs:48`), but there is nothing to attach it to:
`executeOneLogicFunction` is only a declared stub root (`crates/server/src/metadata/api/service.rs:12924-12928`,
`kind: StubRootKind::Mutation`) with no handler anywhere in `query/entry/graphql.rs`. Putting the code on `ActionOutput` would add
a field the reference does not have and change what the runner persists, so it was not done; the API half is recorded as a
ceiling rather than ported.

**The boolean is where the code does its work.** `isUserFacingWorkflowExecutorError` treats a
`LogicFunctionException` as user-facing only for `LOGIC_FUNCTION_FORBIDDEN` and
`LOGIC_FUNCTION_WORKSPACE_SUSPENDED`
(`modules/workflow/workflow-executor/utils/is-user-facing-workflow-executor-error.util.ts:47-53`), so
`LOGIC_FUNCTION_DISABLED` yields `isUserError: false`, and a defined error with `!isUserError` schedules a step
retry rather than ending the run (`workflow-executor.workspace-service.ts:188-206`). The port reproduces this by
mapping the driver call onto `ActionOutput::system_failure` — `crates/server/src/workflow/actions/live.rs:912-925`
with the dispatch arms at `:1050-1051` — which is the same shape the CLASSIFY and AI_AGENT legs already use.

**Author mistakes stay author mistakes.** Three refusals on these two types are `INVALID_STEP_TYPE` or
`INVALID_STEP_INPUT`, both user-facing (`is-user-facing-workflow-executor-error.util.ts:15-20`), so they arrive
as `isUserError: true` and the run is not retried: the type guard `Step is not a code action`
(`code.workflow-action.ts:52-57`) and `Step is not a logic function action`
(`.../logic-function/logic-function.workflow-action.ts:41-46`), `Code step has neither code nor a logic function`
(`code.workflow-action.ts:141-146`), and `Logic function with id ${id} not found`
(`logic-function.workflow-action.ts:63-73`). The last one is a template string, so the rendering of the
missing id is part of the contract: `undefined` for an absent key, `null`, the empty string, `42`, `true`,
`[object Object]` and the `Array.prototype.join` form `1,,a` for the shapes a workflow author can save. The port
renders them through the same JS coercion helpers it already used for the AI_AGENT step-name message —
`exec.rs:3090-3096` with the pinned table in `crates/server/src/workflow/actions/tests.rs:3960-3996`.

Two resolution rules also come from the source rather than from what the port already does: `CODE` resolves **only**
`logicFunctionInput`, because the inline source must reach the builder verbatim
(`code.workflow-action.ts:59-63`, and `:71-72` reads `code` and `logicFunctionId` straight off
`step.settings.input`), while `LOGIC_FUNCTION` resolves the **whole** `settings.input`
(`logic-function.workflow-action.ts:48-51`). `exec.rs:3124-3171` and `:3173-3200` carry that split, and
`tests.rs:3858-3880` pins it — a `{{trigger.object.id}}` inside `logicFunctionInput` becomes its value while the
same token in `code` does not.

**What is measured live versus what is anchored in source.** The read-only reference gives the type half and the
deployment premise: `rust/parity/workflow-steps-2/reference-probe-270.json` (730 `/metadata` types, captured with
`mutation: false`) shows that no step-input DTO exists on the wire at all — there is no `WorkflowCodeStep`,
`WorkflowLogicFunctionStep` or `McpToolStepInput` type to introspect, because step settings are stored as
arbitrary JSON; the types the step could be built from are `LogicFunction`, `ExecuteOneLogicFunctionInput`
(`id`, `payload`) and `LogicFunctionExecutionResult` (`data`, `logs`, `duration`, `status`, `error`), and the MCP
half is `McpServer` / `McpServerTool` plus their CRUD inputs. `reference-config-270.json` adds `NODE_ENV`,
the absent `LOGIC_FUNCTION_TYPE`, and the two `publicFeatureFlags` this instance serves on `appVersion v2.61.0`.
**The behavioural half is NOT measured**: producing a wire answer for a disabled `CODE` step requires creating
and running a workflow on the reference, which the read-only rule forbids. Every claim about what the reference
*answers* above is therefore anchored to the file:line of the code that produces it, and nothing in this section
should be read as a live capture of the disabled response.

**Deviation recorded: the existing fall-through pin moved type.**
`a_live_step_of_a_type_held_for_a_user_decision_reports_the_build_gap` (`live.rs:1576`) was written against a
`CODE` step because `CODE` was the type that demonstrated the build-gap arm. Porting `CODE` makes that
fixture a contract this section voids, so the pin now runs a `MCP_TOOL` step and asserts
`"MCP_TOOL {WORKFLOW_ACTION_UNAVAILABLE}"` with the same strictness — full literal, `result == None`,
`wait.is_none()`, `!is_user_error`. Nothing was relaxed; the assertion moved to the type that still falls through.
Its input fixture uses the measured field names `mcpServerId` / `toolName` / `toolInput`
(`live.rs:1591-1596`), which are the three keys the reference declares for the step and the same three
the port's own validator checks at `crates/server/src/workflow/actions/settings.rs:1861-1869`. The
placeholder the old fixture carried (`serverId`) is gone.

**MCP_TOOL stays open, with the reason measured.** The step is not missing a dispatch arm only — the port has no
outbound MCP client to dispatch onto. Upstream needs four things this repo does not ship: the server lookup and
call (`.../mcp-tool/services/mcp-tool-call.service.ts:21` `findServerTool`, `:67-90` `callTool`), which delegates
to `engine/metadata-modules/mcp-server/services/mcp-server-tool-call.service.ts:40,65`, which in turn needs
`mcp-server-client.service.ts` — the JSON-RPC client. `grep -rn "tools/call\|McpClient\|call_tool" rust/crates/server/src`
returns nothing; the only MCP file in the port is `crates/server/src/routes/discovery/mcp.rs`, an **inbound**
well-known-endpoint responder, and the `McpServer` surface elsewhere is metadata CRUD roots. Per the instruction
to record a ceiling instead of inventing a responder, no `McpToolCall` path was fabricated and `MCP_TOOL` keeps
the build-gap arm.

One adjacent refusal is knowable but was deliberately not ported here: `MCP_TOOL` is one of only two feature-flag
gated step types (`twenty-shared/src/workflow/constants/WorkflowActionFeatureFlags.ts:4-10`, gated on
`IS_MCP_SERVERS_ENABLED`), and `assertActionTypeEnabled` raises `WorkflowActionType 'MCP_TOOL' is not enabled`
as `INVALID_STEP_TYPE` — a user error, so a run on this instance would stop rather than retry
(`workflow-executor.workspace-service.ts:391-411`, and the capture shows `IS_MCP_SERVERS_ENABLED` absent from the
flags this instance serves). The port already carries the mapping —
`crates/server/src/workflow/actions/action_type.rs:118-124` returns `IS_MCP_SERVERS_ENABLED` for `McpTool` and
`IS_AI_CHAT_INBOX_ENABLED` for `SendChatMessage`, exactly the two entries the reference declares, and
`tests.rs:233-248` pins that table — but nothing consults it: `feature_flag_key` appears in the crate only at its
definition and inside that test, so no dispatch site asks whether the workspace has the flag. Wiring the refusal
would mean inventing the gate's consumer (which feature-flag source it reads, per workspace or per run) rather than
porting one, so it stays in this row.

Ledger: #159's residue is now down to one type (`MCP_TOOL`) with a measured reason; #270 is closed as a
source-anchored contract with the envelope question corrected above. Measured on the dispatch block itself
(`live.rs:1024-1056` against the 23 names declared in `action_type.rs`): **22 of the 23 step types dispatch**, and
`MCP_TOOL` is the only one left in the build-gap arm. The two types #269 held for a user decision were
`CODE` and `LOGIC_FUNCTION`, and both are now ported, so #269's carve-out and #159's residual collapse into the
single `MCP_TOOL` row above.

**Non-vacuity is measured per arm, on two trees.** `rust/parity/workflow-steps-2/flip.sh <TYPE> <test>` deletes one
dispatch arm from `live.rs`, runs `cargo test -j 2 -p nudge-server --lib workflow::actions` before and after the
deletion, and restores through its traps. `LOGIC_FUNCTION` on lane tip `18df3bb7` (`/tmp/wf2-hold-then-legs.log`, `130 passed; 1 failed; 2416 filtered out`
red and `131 passed; 0 failed` green) and again on the batch W tree (`8cfadf7a`, branch tip `5d2ed590`,
`/tmp/wf2-8cf-legs.log`, `130 passed; 1 failed; 2419 filtered out` red and `131 passed; 0 failed` green) reads
`FLIP_RED_RC[LOGIC_FUNCTION]=101` naming
`a_live_logic_function_step_refuses_at_the_disabled_driver ... FAILED`, then
`FLIP_GREEN_RC[LOGIC_FUNCTION]=0` with the same pin `ok`,
`RESTORED_DIFF_LINES[LOGIC_FUNCTION]=0 identical_to_pre_flip=yes`. `CREATE_CALENDAR_EVENT`, `CLASSIFY`, `AI_AGENT`
and `CODE` carry the same marker shape in `/tmp/wf2-merged-legs.log`, each `LEG[<TYPE>]_RC=0`. One merged-tree
attempt at `48ed460d` scored `FLIP_VERDICT[LOGIC_FUNCTION]=SUSPECT red_ok=0 green_ok=0` because the volume filled
mid-run — its red log had no `test result:` line at all, so that attempt measured nothing, and the restore failure
that left the arm cut is why `flip.sh` now keeps the backup and aborts instead of scoring a stale log.

## #271 — the label path now reproduces the reference band table; the census scores the shipped Rust, not a mirror (measured 2026-12-03, lane `feature/relative-tz-2`, base `17e5b1cc`)

Main's row above counts 15 divergent offsets of 37 and asks for a band rewrite. This section
records that rewrite landing, and retires two claims in that row: that the lane branch is not
mergeable, and that the census's port columns are a python transcription.

**Instrument first.** `rust/parity/relative-tz/label-band-census.py` no longer models the port in
python. It runs the ignored test `dumps_the_port_band_table_for_the_census`
(`rust/crates/front-core/src/date_format.rs:814`) and scores the rows that test prints
(`rust/parity/relative-tz/port-band-table.json`), so the port side is the product code. Guards:
`PORT_DUMP_NO_CARGO`, `PORT_DUMP_RC`, `PORT_DUMP_INCOMPLETE`, `CENSUS_COVERAGE_REDUCED`,
`CENSUS_BASELINE_MISMATCH`, `CENSUS_VACUOUS_PORT_DUMP`, and a printed `CENSUS_RED` while any row
diverges. The `preRewrite*` columns are a transcription of the reverted state main@`e682bb29`
(`relative_distance :249`, `relative_distance_in_zone :253`, `relative_distance_days :272`,
`format_distance :281`) and reproduce that revision's own number exactly: **15 of the 37 legacy
offsets**, which is how the new instrument was validated against main's run before it was trusted.

**What proves acceptance, and on which tree.** `rust/parity/relative-tz/label-band-census-main.json`
carries `portSha b4f947fe` with `portWorktreeDirty false`, and `origin/main 21d21b5a` is an ancestor
of that sha, so the reading below is a merged-tree reading, not a pre-batch-V one. Against
the 37 legacy offsets of `reference-band-table.json` it reports `labelDivergent 0` with
`labelByCause {}`; the same key over the whole denominator is `labelDivergent 0` of 259 rows, and the
field side is `fieldDivergent 0` of 296 cells. An empty `labelByCause` is a statement about the label
columns only, so the field-side residuals are recorded as their own row below rather than implied.

**Denominator.** Three reference captures, all taken inside `twenty-ref` against its own date-fns
4.4.0: `reference-band-table.json` (37 offsets, moving anchor), `reference-band-table-extended.json`
(74 offsets, fixed base `2026-12-03T11:18:17.975Z`, four zones, and the reference's own
`formatDateISOStringToRelativeDate` re-implemented with temporal-polyfill 0.3.0), and the new
`reference-band-table-edge-bases.json` (148 offsets over bases `2027-01-31T09:00:00.000Z` and
`2027-02-28T23:59:59.000Z`, chosen so every band crosses the late-January and February month-end
edges that drive the `differenceInMonths` term; label column only, single zone).

| column | rows scored | pre-rewrite (`e682bb29`) | shipped on this branch |
| --- | --- | --- | --- |
| label, all three tables | 259 | 110 divergent | **0 divergent** |
| label, legacy 37 only | 37 | 15 divergent (main's count) | 0 |
| field display × 4 zones | 74 rows / 296 cells | 19 rows divergent | **0 rows, 0 cells** |
| distinct strings the port actually produced | 42 labels / 38 field cells | — | proves the dump is not constant |

The `preRewrite*` column above is what the committed artifact writes. Two earlier logs
(`/tmp/reltz-census-3.log`, `/tmp/reltz-census-4.log`) printed `baselineLabelDivergent 68` and
`baselineFieldDivergent 6` from a python model of the reference algorithm rather than of main's
shipped code, and `/tmp/reltz-census-run.log` printed `labelCurrentByCause {13, 4, 10, 6}` when the
port column was still a python transcription; those keys are not in the committed JSON and the two
readings should not be averaged together.

**Rust that changed** (`rust/crates/front-core/src/date_format.rs`, zero added comments):
`relative_distance` `:252` now formats the elapsed span only, with the `includeSeconds` tiers, and
never consults a calendar date, so it stays zone-free as main's pin requires;
`relative_distance_in_zone` `:267` keeps the viewer zone and the tiers off, and gates its
pre-bucket on a local date difference **and** `|elapsed| >= MILLISECONDS_PER_DAY`;
`relative_distance_days` `:295` carries the two dates into the band function; the new
`whole_months_between` `:309` is the calendar-month term behind the 2-month and year bands;
`format_distance` `:323` takes `include_seconds` and reproduces date-fns 4.4.0's band selection,
with `MINUTES_IN_DAY 1440` / `MINUTES_IN_ALMOST_TWO_DAYS 2520` / `MINUTES_IN_MONTH 43_200` at
`:16-18`. Main's four groups (seconds tiers, the label pre-bucket, the `hours→days` carry, the
`about` prefix) are each represented in the pinned rows and all four now score 0 divergent, which
is what closes the row.

**Pins.** Three tests were written first and measured RED against main's code:
`the_relative_label_matches_every_moving_anchor_reference_band` `:715`,
`the_relative_label_matches_every_fixed_base_reference_band` `:737`,
`the_field_display_bands_follow_the_viewer_zone_without_seconds_tiers` `:761` (74 rows × 4 zones
plus an explicit assertion that the same sub-60 s span still renders `less than a minute ago` on
the field path). Markers: `RED_RC=101` `/tmp/reltz-red-1.log` (17 passed / 3 failed, first failure
left `"less than a minute ago"` right `"less than 10 seconds ago"` at `5s`); after the rewrite
`/tmp/reltz-green-3.log` 20 passed / 0 failed, `CORE_RC=0` (163 passed / 0 failed / 1 ignored) and
`CLIPPY_RC=0` / `WASM_RC=0` in `/tmp/reltz-legs.log`, `APPSRC_RC=0` (469 passed / 0 failed) and
`APPCLIPPY_RC=0` in `/tmp/reltz-app-legs.log`, `CENSUS_RC=0` `/tmp/reltz-census-5.log`.
`the_relative_label_takes_no_viewer_timezone` was not moved or relaxed; it is at `:620` here and
passes. `the_viewer_timezone_moves_the_relative_day_boundary` `:586`,
`a_date_cell_never_moves_with_the_viewer_timezone` `:600`, the five `formats_a_relative_date_time_*`
pins, `record_fields.rs:1272` and `record_aggregates.rs:851`/`:855` all stay green. The census
instrument also caught its own bug first: `CENSUS_RC=1` `PORT_DUMP_RC=101`
`/tmp/reltz-census-2.log` when the dump read `baseIso` from the legacy table, before that was fixed.

**Out of scope, and not claimed.** No DOM pair exists for the label path: `core_index.rs:1438` and
`:1634` render `Created <label>` on `/workflow/:coreWorkflowId` and `/agent/:id`, and
`grid-row-identity.json` holds `coreWorkflows totalCount 0` on both sides with reference
`findManyAgents` answering `PERMISSION_DENIED`. The field-display gate change is node-side only for
the same reason as before: the affected spans (5 h, 12 h, 20 h, 22 h, 23 h, 23 h 59 m) need a row
created inside 24 h and the reference holds none. Nothing was written to the reference for this
work; the band tables come from `date-fns`/`temporal-polyfill` running inside its container
(`/tmp/reltz-bands-extended.mjs`, `docker cp`'d to `twenty-ref:/tmp/reltz-bands-extended.mjs`), and
`rust/tools/test-workspace.sh` was not run (port 3040 is the batch gate mutex).

**Still open after this lands.** #271b was a measurement ceiling rather than an unimplemented branch, and
only for the reference half: the member read landed here (`auth.rs:487` selects
`workspaceMember { … timeZone … }`, `auth.rs:504` calls `apply_workspace_member_timezone`, `auth.rs:514`
calls `set_user_timezone`) and the painted band now follows it — see `## #285` and
`rust/parity/relative-tz/member-zone-dom-pair.json`. What stays unreachable is a reference twin for the
member-zone-wins branch: the reference's persisted member zone cannot be read back over GraphQL (`User`
rejects `timeZone` and `userPreferences`, `__type(name:"User")` returns an empty fieldList) without writing
to a read-only system — `reference-write-audit.json` is the SELECT-only evidence, and the live member row
holds `timeZone = system` — so of the six legs only the two `member=system` legs pair against a shipped
reference artifact. Separately, `format_date` (`:228` at `8cfadf7a`, `:224` on this tree) still buckets
`DATE` cells on the UTC `now_millis` date while `formatDateISOStringToRelativeDate.ts:23-45` uses
`Temporal.Now.plainDateISO(timeZone)`; the band function it shares is now reference-exact, the bucket date
is not. That is a new row for the coordinator to number.

**Field-side scope note, not a separate row.** The shipped field path gates its calendar pre-bucket on
a 24 h span, so six spans that the reverted state bucketed as `1 day ago` now render an hour band:
5 h, 12 h, 20 h, 22 h, 23 h and 23 h 59 m (the `sub-day-date-diff-prebucket` group,
`baselineFieldDivergent 6` in `/tmp/reltz-census-3.log`). All six are inside the 74 rows × 4 zones the
committed artifact scores to `fieldDivergent 0`, against the reference's own
`formatDateISOStringToRelativeDate` output (`relativeFieldDateByZone`), so the gate change is measured
rather than argued. What is not measured is a live paint of those six: the reference holds no person
row created inside the last 24 h, and the captured DOM pair sits at 4 d 19 h
(`grid-zone-comparison.json`, 4/4 zones agreeing).

## #282 — the core-plane connection-argument shape family (measured 2026-12-03, lane `feature/core-introspection`)

**The row as written does not reproduce, and the correction changes what had to be fixed.** The
ledger says the port answers a list value at a scalar-typed variable with `BAD_USER_INPUT` over
HTTP 400 while the reference answers `GRAPHQL_VALIDATION_FAILED` over HTTP 200. Measured on the
core plane before any change (`rust/parity/core-introspection/var-coercion-2026-12-03-before.json`,
26 legs, port build `lane-da9d5494` / binary `8927a1a8bc08`, git sha `da9d5494` stamped in the
artifact):

- Neither side returns 400. Every `/graphql` responder in this file answers `StatusCode::OK`
  (`graphql.rs:450-478` `error_response_with`, which drops `data` only for
  `GRAPHQL_VALIDATION_FAILED`/`GRAPHQL_PARSE_FAILED`); the only BAD_USER_INPUT→400 mapping in the
  crate is `rust/crates/server/src/rest_metadata/mod.rs:920`, i.e. the metadata/REST plane. So the
  `graphql.rs:546-557` arm named in the row is not reachable as a 400 on this plane.
- The reference does not answer `GRAPHQL_VALIDATION_FAILED` for these legs either. For a list at a
  scalar-declared variable it answers HTTP 200, `extensions.code: BAD_USER_INPUT`,
  `extensions.subCode: INVALID_QUERY_INPUT`, `userFriendlyMessage: "An error occurred."`,
  `message: Invalid argument: "<arg>" must be a number|a string|an object|an array`,
  `locations: null`, `data` present with the root null, and content-type `application/json`.
  `GRAPHQL_VALIDATION_FAILED` appears only where the document itself is invalid (the
  `fileFolder` leg below).
- What actually diverged: the port coerced nothing. It read `first`/`last`/`offset` with
  `optional_usize`, `before`/`after` with `optional_string_arg` and `filter` verbatim, so a list or
  a string at a numeric argument was silently discarded and the request answered rows. 20 of the
  26 legs diverged on `status`/`code`/`data` for that reason.
- Where the row's 400 comes from: `GraphQlError::variable_coercion`
  (`rust/crates/server/src/metadata/api/errors.rs:99`) stamps `extensions.http.status: 400` on a
  `BAD_USER_INPUT`, and it is raised only from the metadata plane — `metadata/api/graphql.rs:531`,
  `:537`, `:614`. Nothing on `/graphql` reaches it, which is why the core-plane legs answer 200.
  `GRAPHQL_VALIDATION_FAILED` on the core plane is a document-validity family: it is what
  `error_response_with` (`graphql.rs:450-478`) keys the `data`-dropping arm on, and the reference
  uses it for unknown fields, not for scalar-shaped variable values.

**Product change.** `graphql.rs:1599` `CONNECTION_ARGUMENT_SHAPES` and `:1608`
`validate_connection_arguments`, called from `find_many_root` at `:1245` immediately before the
`FindManyArgs` literal, so the raise site is the argument read rather than the error mapper
(`find_many_root` has one caller, `:817`, so the blast radius is the `/graphql` record-list roots).
Messages reuse the in-file idiom already raised at `:1549-1591` and `:2054`, and the envelope is
composed from the public constructors in `metadata/api/errors.rs` — `with_sub_code` (`:60`) and
`with_user_friendly_message` (`:79`) — so a rejection answers `code: BAD_USER_INPUT`,
`subCode: INVALID_QUERY_INPUT`, `userFriendlyMessage: "An error occurred."` exactly as the reference
does. `error_response_with` serialises `extensions` verbatim, so `data` stays present with the root
null. No file outside this lane was edited.

The check order is not document order — nine two-bad-argument probes on the reference fix the
precedence as `first > last > filter > before > after > offset` (`/tmp/ci2-order.txt`,
`/tmp/ci2-order2.txt`); `people(last:"x", filter:5)` reports `last` while
`people(before:[1], filter:5)` reports `filter`. Null and absent stay accepted, so the nullable
`Int`/`String` declarations and the `first: null` leg keep answering rows.

**Result, re-scored from the committed pair.** `/tmp/ci282-pair-score.py` over
`var-coercion-2026-12-03-{before,after}.json` scores each leg on the six flattened keys
(`code`, `subCode`, `message`, `status`, `hasDataKey`, `locations`):
**5/26 before → 23/26 after, 18 legs moved, 0 legs regressed.** The before side is stamped
`da9d5494` / build `lane-da9d5494` at 12:14:18Z, the after side `8f10f267` / `ci283-8f10f267` at
12:42:51Z — two different builds, and the reference column of the two files is byte-identical
(`json.dumps(..., sort_keys=True)` equality of the whole 26-leg reference dict), so the delta cannot
come from the reference moving. The 18 are `bool-at-first`, `int-var-at-filter-position`,
`list-at-filter`, `list-at-int-bang-in-first`, `list-at-offset`, `list-at-string-bang-in-after`,
`list-at-uuid-bang-in-after`, `literal-list-at-{after,before,first,last}`,
`literal-string-at-first`, `numeric-string-at-first`, `order-{after,filter,last}-and-first-both-bad`,
`string-at-filter`, `string-var-at-first-position` — each now answering the reference's
`BAD_USER_INPUT` / `INVALID_QUERY_INPUT` over HTTP 200 instead of rows. Per key:
`code` 6→24, `subCode` 8→26, `message` 5→23, `status` 26→26, `hasDataKey` 25→25, `locations` 25→25.
The three legs still diverging, and the keys each one diverges on, are `float-at-first`
(`code`, `message` — #288), `list-at-string-bang-in-file-folder` (`code`, `message`, `hasDataKey`,
`locations` — #289) and `string-var-at-composite-name-position` (`message` only — #290). Only
`float-at-first` and `null-at-first` answer rows on the after side.

**Provenance correction.** The numbers this section originally cited (measured 12:30:08Z, build
`ci282-after`, binary `28dce1939c87`, "20 divergences → 2", "22 of 24 message pairs byte-identical,
up from 4", "`subCode` on all 24, up from 6") were measured by `/tmp/ci2-final.sh` into
`var-coercion-2026-12-03-after.json`, and `/tmp/ci2-postmerge.sh` later rewrote that same path from
the post-merge build at 12:42:51Z. The 12:30 capture survives only in `/tmp/ci2-final.log`; the file
in the tree is the 12:42 run, and the paragraph above is scored from what is actually committed.
The type set is untouched by this fix: `core-schema-2026-12-03-leg5.json` still
answers port 623 / reference 664, ref-only 57, port-only 16.

**Non-vacuity.** `/tmp/ci2-final.log`: with `if !conforms {` temporarily rewritten to
`if !conforms && false {`, `FLIP_RED_RC[#282b]=101` and the leg names the assertion, not a compile
error — `test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2477 filtered out`
panicking at `graphql.rs:8665` with `first: ()`, the `expect_err` on the Ok the neutered guard
returns. After `RESTORED_DIFF_LINES=0`, `FLIP_GREEN_RC[#282b]=0` with
`test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2477 filtered out`. Pin:
`connection_argument_shapes_match_the_measured_core_plane_contract` (`graphql.rs:8592`), 3 accept
cases, 10 reject cases asserting message text, `code`, `subCode` and `userFriendlyMessage`, and 10
precedence pairs. `PIN_RC=0`, `FMT_RC=0`, `CLIPPY_RC=0`.

**Module regression.** `cargo test -p nudge-server --lib query::entry::graphql::tests
-- --test-threads=1` against a throwaway database: `test result: FAILED. 64 passed; 1 failed`.
The one failure is `bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`, and
it is not this change: with the `find_many_root` call line deleted (`/tmp/ci2-bulk.log`,
`CALL_REMOVED`, `RESTORED_DIFF_LINES=0`) the same leg fails at the same assertion —
`waiting for bulk webhook delivery: Elapsed(())` at `graphql.rs:9611` — so it is a timing failure
under the concurrent `cargo test --workspace` batch-U gate leg, and it passed earlier in this lane
(`/tmp/ci-module.log:19`). The second half of that control script is void as evidence: it dropped
the test database before re-running, so `WITHFIX_BULK_RC=101` panicked in
`query/runner/test_support.rs:95` instead of the webhook assertion.

**Open rows this section does not close.**
1. `subCode` now matches for the 18 shape legs this change closes, and `first: null` / the two
   already-agreeing `orderBy` legs keep matching it. It is still absent where the reference raises a
   *different* stage: `INVALID_ARGS_FIRST` for a negative `first`, `INVALID_ARGS_DATA` for the ORM
   data errors, and no `subCode` at all for the Postgres bigint-coercion text below. Those are not
   this validator's stage, and `graphql.rs:11157` pins one of them as deliberately subCode-free.
2. Content-type framing on these legs: reference `application/json`, port
   `application/json; charset=utf-8` (`graphql.rs:93-94`). Known family, tracked by the envelope
   rules; unchanged here.
3. `first: 1.5` / `last: 2.5` / `offset: 1.5` still diverge. The reference's argument processor
   accepts a non-integer (no shape error) and the value reaches Postgres:
   `invalid input syntax for type bigint: "2.5"` with `BAD_USER_INPUT`, no `subCode` and
   `userFriendlyMessage: "Invalid input provided."`. Matching that means letting a non-integer
   through to the SQL layer, and the reference's own message quotes a different number than the one
   sent, so it needs its own measurement before anyone copies the text.
4. Negative values are a second reference stage, not the shape stage: `first: -5` answers
   `First argument must be non-negative` with `subCode: INVALID_ARGS_FIRST`, and `offset: -2`
   answers `Data validation error.` with `code: INTERNAL_SERVER_ERROR`. The port folds both onto
   `optional_usize`/`as_i64` and answers rows.
5. `mutation($f:String!){ createFileUpload(...) fileFolder:$f }` diverges for an unrelated reason:
   the reference answers `GRAPHQL_VALIDATION_FAILED` / `Cannot query field "createFileUpload" on
   type "Mutation".` while the port serves the root and answers `Argument "fileFolder" is required`.
   That belongs to the mutation-root family from #273, not to argument coercion.
6. `filter: {name:$s}` with a plain string still differs in text only: reference
   `Sub field "0" not found for composite type: FULL_NAME. Available sub fields: firstName,
   lastName.` against the port's `Filter for field "name" must have exactly one operator`
   (both `BAD_USER_INPUT`, both HTTP 200 with `data`).
7. `graphql.rs:8592`'s pin covers the root connection arguments only. The root's own `first`/`last`
   still pass through `optional_usize` (`:3594`) at `:1249-1250`, which is after the guard at `:1245`,
   so a shape error wins there; but nested relation selections read `first` inline with
   `Value::as_u64` at `graphql.rs:3506` inside `nested_relations` (`:3462`) and are not validated, and
   the `groupBy` roots keep their own validator at `:1514`.

## #283 — the morph-target relation-input family on the core plane (measured 2026-12-03, lane `feature/core-introspection`)

**Scope, narrowed by measurement.** #277's residual census is 43 core-plane type names the reference
publishes and the port does not (`rust/parity/core-introspection/ref-only-types-2026-12-03-before.json`,
re-stamped on the merged build `pm-8f10f267`; the census itself is unchanged by the merge). The 43
split by family, measured name-by-name with `__type` documents rather than inferred: 8 `scalar_filter`,
16 `enum_filter`, 8 `composite_filter_input`, 9 `morph_relation_input`, 2 `cursor`. This section closes
the 9 and no more. The 43 reconciles with the row's "57 minus 14 `Probe*`" framing by name, not by
count: the census enumerates five name patterns, and the 14 `Probe*` specs — which *are* in the
reference's `/graphql` type list — match none of them. See the reconciliation below for the live
figures on `2596bd37`.

**Root cause of the 9.** The three relation-input specs were pushed for an object only when the object
name was in `relation_targets`, built from `relation_target_names` (`query/entry/schema.rs:1127`), which
collects targets of relation-like fields and then filters out `"JSON"`. `relation_target_name`
(`schema.rs:925`) folds an unresolvable target to `"JSON"`, and `is_relation_like` (`schema.rs:909`)
admits a `MorphRelation` field only when `relation_target_object_metadata_id` is set. A workspace whose
object is reached only *as the source* of a morph relation — `CampaignDelivery`, `MessageSuppression`,
`ShortLink` — is therefore never a member of the set, so it got no `RelationInput`, no `ConnectInput`,
no `WhereUniqueInput`. The reference has no such condition: it publishes the family for every record
object, which is what the two other families in this census (the filter inputs and cursors) also come
down to.

**Product change** (`query/entry/graphql.rs`, one file): the `let relation_targets = ...` binding that
fed that condition is gone, and the three pushes in the object loop are unconditional
(`graphql.rs:5306-5318`). The sibling input specs (`CreateInput`/`UpdateInput`, `graphql.rs:5297-5305`)
were already unconditional, so this makes the relation family
behave like the rest of the loop rather than adding a new rule.

**Why this cannot mint port-only names.** Composite pseudo-types (`RichText`, `Link`, `FullAddress`, …)
are emitted from the `group_by_composite_types` loop (`graphql.rs:4628`), never from `schema.objects()`,
so widening a condition inside the object loop cannot attach the family to a value type. The reference
follows the same rule for the same reason: a composite is not an object. Pinned both ways in
`every_record_object_publishes_the_relation_input_family` (`graphql.rs:7397`) — an object nothing points
at still declares `TaskRelationInput`/`TaskConnectInput`/`TaskWhereUniqueInput`, `NoteRelationInput`
survives on a workspace with a composite field, and `RichTextRelationInput`/`RichTextConnectInput`/
`RichTextWhereUniqueInput` do not appear.

**Result.** `core-schema-2026-12-03-leg7.json` and `ref-only-types-2026-12-03-after.json` (port build
`ci283-8f10f267`, measured `2026-12-03T12:43:10Z`, `readsOnly: true` on both sides): port type count
623 → 632, reference 664 unchanged, raw set-difference ref-only 57 → 48, port-only 16 unchanged. The
tracked census in the same instrument moves 43 → 34. These counts come
from this lane's seeded workspace on `:3091`, so they do not line up with the differ's published
`portCoreTypes` figures — the ledger's own measurement stays authoritative for the published set. The 9
closed names are
`CampaignDelivery`/`MessageSuppression`/`ShortLink` × `RelationInput`/`ConnectInput`/`WhereUniqueInput`.
The `var-coercion-2026-12-03-after.json` re-stamp on that same binary scores **23/26** exact on the six
flattened keys, so #282 did not move.

**Which side of the ref-only pair is stamped wrongly — and it is not the one it looks like.**
`ref-only-types-2026-12-03-before.json` (12:36:13Z, `pm-8f10f267`) and `-after.json` (12:43:10Z,
`ci283-8f10f267`) both carry `portGitSha=8f10f267`, so the pair cannot on its own say which binary
answered. Reading the source at each commit settles it: at `8f10f267` the three pushes are still inside
`if relation_targets.contains(&type_name)` and the `let relation_targets = super::schema::relation_target_names(schema)`
binding is still there; `git diff -U18 8f10f267 2596bd37 -- query/entry/graphql.rs` shows both lines
removed and the pushes hoisted to the loop body. So a true `8f10f267` build publishes **623** types and
leaves all 43 census names `__type: null` — which is exactly what the *before* file records, and its
stamp is honest. The *after* file records 632 published and 9 answering, which requires the ungated
code, and that code was first committed as `2596bd37`. The `after` side was therefore measured against
`8f10f267` plus the uncommitted hoist; its `portGitSha` names the checkout, not the binary. The
`/tmp` logs carry the binary hashes that show the two runs were different executables:
`ci2-postmerge.log` `SERVER_BUILD_RC=0 BIN_SHA=ee4d71a4441a PROBE_TYPES= 623` versus
`ci2-283.log` `BIN_SHA=82f1f919fb76 PROBE_TYPES= 632`.
No re-run is needed to make the delta attributable: `ref-only-types-2026-12-03-pm.json`
(13:02:42Z, `pm-2596bd37`, `portGitSha=2596bd37`) reproduces the after side exactly — same 43 names,
same 9 answering, 34 null — so the provable pair is **before `8f10f267` (43) × pm `2596bd37` (34)**,
two distinct commits each with a matching build, and the `-after.json` label should be read as
"the hoist, pre-commit".

**The 43 census is a subset of the 48, and the difference is a whole unpicked family.** On
`2596bd37` (`/tmp/ci-refonly-reconcile.log`): the type-list set difference is 48 ref-only names, the
census probes 43 of them, and the 9 now-published names are consequently in the census but no longer
in the list difference. The 14 names the list difference contains and the census does not are
`Probe`, `ProbeConnectInput`, `ProbeConnection`, `ProbeCreateInput`, `ProbeEdge`, `ProbeFilterInput`,
`ProbeGroupByConnection`, `ProbeGroupByInput`, `ProbeOrderByInput`, `ProbeOrderByWithGroupByAggregateInput`,
`ProbeOrderByWithGroupByInput`, `ProbeRelationInput`, `ProbeUpdateInput`, `ProbeWhereUniqueInput` — one
custom object and its 13 derived specs. They are not excluded by design; the census enumerates five
families and `Probe*` matches none of their name patterns. So the correct open figure is **34 inside
the probed families plus 14 `Probe*` names = 48 unpublished**, and the earlier wording here ("the 14
`Probe*` rows never enter the core-plane census because the census is taken over the reference's own
`/graphql` type list") is wrong: they are in that list, which is how the 48 counts them.

**Two shape residuals remain inside the closed names**, and the field-level check is what found them —
presence was not enough:

1. Nested input-object references report the wrong `kind`. For `TaskRelationInput.connect` the
   reference answers `type.kind: INPUT_OBJECT` and the port answers `OBJECT`; the same pair shows on
   `TaskConnectInput.where`, `CompanyRelationInput.connect`, `CompanyWhereUniqueInput.domainName`,
   `PersonWhereUniqueInput.emails`, `NoteRelationInput.connect` (`/tmp/ci283-control.txt`), so this is
   repo-wide and pre-existing, inherited by the 9 names rather than introduced here. Source:
   `input_type_ref` (`graphql.rs:4137-4152`) maps any non-scalar name through
   `_ => named_type(type_name)` at `:4150`, which emits `kind: OBJECT`. Fixing it means classifying
   input-object names inside the input type ref, which touches every input spec in the schema — its own
   row, not this one.
2. Two of the 9 `WhereUniqueInput`s are field-short. Measured reference lists: `CampaignDeliveryWhereUniqueInput`
   = `id, providerMessageId, campaignId, personId` against the port's 2 (`campaignId`, `personId`
   missing); `MessageSuppressionWhereUniqueInput` = `id, emailAddress, unsubscribeTopicId` against 1;
   `ShortLinkWhereUniqueInput` = `id, templateAndResolvedUrlHash` matches at 2 exactly. The reference publishes the join-table
   columns that are unique per parent as identifiers; `record_where_unique_fields` (called at
   `graphql.rs:5316`, defined in `query/entry/schema.rs`) only publishes the primary key. That builder
   is outside this lane's file, so it is an open row.

**Paired gate left in place deliberately.** `query/entry/schema.rs:455` carries the identical
`if relation_targets.contains(&type_name)` condition for the SDL text of the same family, and
`schema.rs` is not this lane's file. Landing only `graphql.rs` means `__schema.types` publishes the
family for a morph-only object while `sdl()` does not. That divergence is not reachable at runtime
today: all 12 `.sdl()` call sites in the crate are inside test functions (9 in `schema.rs`, 2 in
`graphql.rs`, none in the router), verified by grep after this change. Recorded here so the next lane
that edits `schema.rs:455` knows the two views must flip together.

**Merged-tree confirmation.** After merging batch V (`1b2daa0c` → `2596bd37`) the same instrument was
re-run against a rebuilt binary (`/tmp/ci-restart.log`: `SERVER_BUILD_RC=0`, `BIN_SHA=ece5ef2ca8a2`,
capture label `pm-2596bd37`): `core-schema-2026-12-03-leg8.json` answers port 632 / reference 664 with
**no name added and none removed** versus `leg7`, so the `file/mod.rs` growth in batch V did not move the
core-plane type set; `ref-only-types-2026-12-03-pm.json` re-counts the tracked census at **34** with
`morph_relation_input` at 0 absent; `var-coercion-2026-12-03-pm.json` still reads `DIVERGES_ONE=2` /
`DIVERGES_ZERO=24`. That capture also records the reference's operator lists for the 34 open rows, which
is the input a later lane needs: `StringFilter` = `eq,gt,gte,in,lt,lte,neq,startsWith,endsWith,like,ilike,
regex,iregex,is`; `IntFilter`/`FloatFilter`/`BigFloatFilter` = `eq,gt,gte,in,lt,lte,neq,is` plus the
`*Field` comparison operators; `BooleanFilter` = `eq,is`; `ArrayFilter` = `containsIlike,is,isEmptyArray`;
`RawJsonFilter` = `is,like,ilike`; `TSVectorFilter` = `search`; and each `<Enum>EnumFilter` =
`eq,neq,in,containsAny,is,isEmptyArray,gt,gte,lt,lte`. `FMT_RC=0`, `CLIPPY_RC=0` on the merged tree
(`/tmp/ci283-pm.log`), with `MODULE_RC=101` reading `test result: FAILED. 66 passed; 1 failed` — 66, one
more passing test than the pre-merge 65, and the single failure again
`bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`.

**Non-vacuity.** `/tmp/ci2-283.log`: `PIN283_RC=0` on
`every_record_object_publishes_the_relation_input_family`; with the three pushes conditioned back to
never run, `FLIP_RED_RC[#283]=101` and the failure names the constraint rather than a compile error —
`test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2518 filtered out`, panicking on
`an object nothing points at still declares RelationInput`. After `RESTORED_DIFF_LINES=0`,
`FLIP_GREEN_RC[#283]=0`.

Re-proven on the merged tree `4a80b5ad`, where the recipe above no longer applies: the
`{type_name}WhereUniqueInput` push has an extra argument line now, so an end anchor computed as
`+2` from the format string lands inside the call and wraps unbalanced parentheses. Deleting the
whole three-push range instead (`/tmp/ci283-red2.log`: `DELETED_RELATION_PUSHES lines=5345..5356`)
gives `RED_283_RC=101`, `test result: FAILED. 0 passed; 1 failed`, the same
`an object nothing points at still declares RelationInput` assertion, and `SRC_RESTORED_RC=0`.

**Module regression.** `cargo test -p nudge-server --lib query::entry::graphql::tests
-- --test-threads=1` on a throwaway database: `test result: FAILED. 65 passed; 1 failed`, up from 64
passed with the same single failure `bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`
(`graphql.rs:9611`), which the #282 section already attributes to webhook timing under the concurrent
gate legs with a no-fix control leg (`/tmp/ci2-bulk.log`, `NOFIX_BULK_RC=101` at the same assertion).
No introspection test broke when the gate widened. `FMT_RC=0`, `CLIPPY_RC=0` (`/tmp/ci2-283.log`).

**Open rows this section does not close.**
1. The 34 remaining reference-only names, by family: 8 `scalar_filter` (`ArrayFilter`,
   `BigFloatFilter`, `BooleanFilter`, `FloatFilter`, `IntFilter`, `RawJsonFilter`, `StringFilter`,
   `TSVectorFilter` — one per scalar *type*, and four of those types the port does not have at all);
   16 `enum_filter` (`<EnumName>EnumFilter`, one per enum type, e.g. `ActorSourceEnumFilter`,
   `BlocklistScopeEnumFilter`); 8 `composite_filter_input` (`ActorFilterInput`, `AddressFilterInput`,
   `EmailsFilterInput`, `FullNameFilterInput`, `LinksFilterInput`, `PhonesFilterInput`,
   `RichTextFilterInput`, `CurrencyFilterInput` — the reference filters a composite value through a
   per-field object); and 2 cursor scalars (`Cursor`, `ConnectionCursor`, both `kind: SCALAR` with
   `specifiedByURL: null` in the reference) where the port types the cursor as `String` instead
   (`graphql.rs:5181` for the edge field, `schema.rs:262` for `PageInfo.startCursor`). The 32
   filter-family names need generation keyed off the enum and scalar *type* sets, which the differ
   cannot enumerate per object yet (#277's blocker), so they stay census rows rather than guesses.
2. Nested `inputFields` type refs answering `kind: OBJECT` where the reference answers `INPUT_OBJECT`
   (`input_type_ref`, `graphql.rs:4150`), repo-wide across every input family.
3. `CampaignDeliveryWhereUniqueInput` and `MessageSuppressionWhereUniqueInput` field lists, in
   `record_where_unique_fields` (`query/entry/schema.rs`, called from `graphql.rs:5316`).
4. `query/entry/schema.rs:455` — the SDL-side half of the gate flipped in this section.

## #264 — a `UUID!` variable in a `String!` position on the core plane (measured 2026-12-03, lane `feature/core-introspection`)

**The row does not reproduce, measured rather than argued.** Six legs against the merged build
(`SERVER_BUILD_RC=0`, `BIN_SHA=ece5ef2ca8a2`, label `pm-2596bd37`, raw `/tmp/ci264-probe.json`;
reference side read-only on `:3001`). The row asks that a `UUID!` variable in a `String!` position be
*refused*, which presumes the port accepts it. It does not, and the claim is scoped to these six legs:
three (`first`, `after`, `orderBy.field`) are refused by both sides with the same `code`, the same
`subCode` and the same message, over HTTP 200 with `data` present; one (`filter.firstName`) shares the
`code` and `subCode` but not the message; two (`filter.id` under `UUID!` and `String!`) are accepted by
both. No leg of this probe shows the port accepting where the reference refuses.

**Wider battery, restated from the same artifact after a re-read.** That sentence covers the six legs
above, not the 26-leg coercion battery the probe grew out of, and the battery is not unanimous: scored
on `(code, subCode, message, status, hasDataKey, locations)` it is **23 exact / 3 diverging**
(`/tmp/ci288-float-recheck.py`-style leg scoring over the raw `/tmp/vc.json`, label `pm-2596bd37`,
`measuredAt 2026-12-03T13:02:27Z`, which is the run that produced
`var-coercion-2026-12-03-pm.json`). Note each leg is stored FLATTENED, so a comparison written against
`errors[]` reads `None` on both sides and reports a false 26/26. The three divergences, each with the
key set that differs:

| leg | keys that differ | what it actually is |
| --- | --- | --- |
| `float-at-first` | `code`, `message` | a real divergence in this family, filed as **#288** and now closed on the port side — see the next section |
| `list-at-string-bang-in-file-folder` | `code`, `message`, `hasDataKey`, `locations` | not coercion: the reference has no `createFileUpload` on core `Mutation` at all and answers `GRAPHQL_VALIDATION_FAILED` / `Cannot query field "createFileUpload" on type "Mutation".` with `locations [{line:1,column:23}]` and `hasDataKey:false`, while the port publishes that root and answers `BAD_USER_INPUT` / `Argument "fileFolder" is required` — filed as **#289**, the sibling of the `extra-op:abortFileUpload` row |
| `string-var-at-composite-name-position` | `message` only | same `code` and `subCode` on both sides, but the port's composite shape guard (`query/filter/model.rs:923`, "not an object" before any sub-field lookup) answers `Filter for field "name" must have exactly one operator` where the reference enumerates the scalar's keys and reports its first one (`Sub field "0" not found for composite type: FULL_NAME…`) — filed as **#290**, confirmed live and fixed in this lane; see the #290 section |

| leg | reference | port |
| --- | --- | --- |
| `people(first: $v)` with `$v: UUID!` | `BAD_USER_INPUT` / `INVALID_QUERY_INPUT` / `Invalid argument: "first" must be a number` | identical text |
| `people(after: $v)` with `$v: UUID!` | `BAD_USER_INPUT` / `INVALID_CURSOR` / `Invalid cursor: 3fa85f64-…` | identical text |
| `people(orderBy: [{ field: $v }])` with `$v: UUID!` | `BAD_USER_INPUT` / `FIELD_NOT_FOUND` / `Field "field" does not exist or is not sortable` | identical text |
| `people(filter: { firstName: { eq: $v } })` with `$v: UUID!` | `BAD_USER_INPUT` / `INVALID_ARGS_FILTER` / `Object person doesn't have any "firstName" field. Filter keys must be field names or a…` | `BAD_USER_INPUT` / `INVALID_ARGS_FILTER` / `Field metadata not found for field: firstName` |
| `people(filter: { id: { eq: $v } })` with `$v: UUID!` | accepted, rows | accepted, rows |
| same leg with `$v: String!` | accepted, rows | accepted, rows |

The last two rows are the reason the coercion reading is wrong rather than merely incomplete: the
reference does not type-check a `UUID!` against a `String!`-shaped filter operand at all — it forwards
the value, and the leg is only refused downstream where the value reaches the cursor or the field-name
lookup. So there is no variable-coercion gap here for this lane to close; `graphql.rs` was not edited
for #264.

**One residual, and it is the filter-error text family, not coercion.** `person.firstName` is a sub-field
of the composite `name`, not a top-level field, so both sides reach the same conclusion (the key is not a
filterable field) and only the wording differs. That belongs to the error-contract family (#246 and the
`INVALID_ARGS_FILTER` wording tracked there), not to this lane's connection-argument work. Recorded here
so the ledger does not count #264 as an open coercion row.

## Batch V re-measure: two rows closed for real, one row closed by the instrument (#287, measured 2026-12-03, main `1b2daa0c`)

Ledger moved 141 → 138 rows (132 → 129 API, 0 data-derived), 93 → 92 groups, **0 rows added**. Runner
`sh rust/tools/measure-batch-ledger.sh`, run log `/tmp/measure-ledger-125958.log`, artifacts
`rust/parity/backend/api-surface-diff-2026-12-03-1b2daa0c-seeded.{json,md}`.

- Closed by the port: both `rest-batch-segment-order` rows (`batch-route:GET /rest/batch/companies`
  and `batch-route:GET /rest/companies/batch`), i.e. #280. The differ's batch leg anchors at
  `rust/crates/server/src/query/entry/rest.rs:1656` (was `:378`) and now carries a neutral control leg
  on `/rest/companies` (`restBatchRoute.control.axis = null`), so a fixture difference voids the
  verdict instead of manufacturing a close.
- Re-opened as #287 — the third dropped row is not parity. `missing-route:/rest/ai/generate-text`
  moved out of `rest.catchAllCoveredMissing` (old entry
  `{"mount":"/rest","portHttp":400,"probed":true}`) into `rest.dispatchCoveredMissing` (new entry
  `{"handler":"handler http 400","evidence":"{\"statusCode\":400,\"error\":\"BadRequestException\",\"messages\":[\"'generate-text' is not a valid UUID\"]}","staticDispatcher":false}`),
  and the generated line "route-missing resolved by the port's own behaviour" went 31 → 32. The port
  answers only because the record dispatcher reads `ai` as an object plural and `generate-text` as a
  record identifier; the reference has a real AI REST route there. Two defects, one per side:
  1. Instrument: the REST leg clears a reference-declared path as soon as any port handler answers,
     without comparing that answer to the reference's status and envelope for the same method. The
     same-status-refusal rule commit `100d9de3` added for the batch leg was never applied to the
     dispatcher-clearing bucket (`rust/tools/api-surface-diff.py`, `dispatch_covered` → the summary
     written at `:4648`, read back at `:1659`). Until this leg lands, read 138 as one row optimistic.
  2. Port: the `/rest/ai/*` route family does not exist, so the catch-all record mount shadows it.
     Rides #215 rather than being a new row family.
- Why the first re-measure failed, recorded so the next batch does not repeat it: the runner sourced
  `/tmp/nudge-server.env`, which pins `NODE_PORT=3000`, launched the seed instance with that value,
  and only checked that :3027 was free. The seed died on `Error: binding 0.0.0.0:3000 / Address
  already in use`, and the run reported `SEED_READY=0` with no reason. The runner now sets
  `NODE_PORT`/`SERVER_URL`/`FRONTEND_URL`/`NUDGE_FRONTEND_DIST`/`SKIP_MIGRATIONS` for the seed leg the
  way `rust/tools/differ-fidelity-run.sh:31` does, stamps `SEED_BIND=node_port=3027
  env_node_port=NODE_PORT=3000`, and tails the seed log into the run log when the instance never
  answers, so a port collision is self-evident instead of looking like a stale build.

## `bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks`: the red is a shared-Redis collision, not a timing flake (measured 2026-12-03, lane `feature/core-introspection`, merged tree `629e694f`)

The leg in `/tmp/ci2-283.log` ended with this test failing on a wait
(`panicked at graphql.rs:9543`/`:9609` `waiting for bulk webhook delivery: Elapsed(())` and
`:9759`/`:9825` `webhook receiver signal: RecvError(())`), and the coordinator read it as a timing
event behind four concurrent builds. Reproducing it on the merged tree contradicts that reading, so
neither the label nor a timeout change applies.

| run | redis | foreign builds / load | result |
| --- | --- | --- | --- |
| `/tmp/ci283-flip.log` | shared `redis://127.0.0.1:6380/21` + `/22` | n/a | `BULK_RC=101`, FAILED |
| `/tmp/ci283-bulk3.log` | shared `redis://127.0.0.1:6380/21` + `/22` | `foreign_builds=0`, load `6.14` | `test result: FAILED. 0 passed; 1 failed` |
| `/tmp/ci283-bulk-priv.log` RUN=1 | private `redis://127.0.0.1:6411/0` + `/1` | `foreign_builds=3`, load `8.10` | `test result: ok. 1 passed` in `3.07s` |
| `/tmp/ci283-bulk-priv.log` RUN=2 | private `redis://127.0.0.1:6411/0` + `/1` | `foreign_builds=4`, load `7.69` | `test result: ok. 1 passed` in `2.51s` |

Both runs used the same binary (`/tmp/nudge-target-core-introspection/debug/deps/nudge_server-7a0bfcf78fe21c65`),
the same `cargo -j 2`, the same merged tree containing batch V's `&["batch", "companies"]` call site, and
`NUDGE_REQUIRE_REDIS_TESTS=1`. The receiver binds `TcpListener::bind("127.0.0.1:0")`, so the failing waits
cannot be a port collision. What separates the two groups is the Redis instance, and it separates them in
the opposite direction from the contention story: the private instance passed while three to four foreign
cargo/rustc processes were running at load 8.1, the shared instance failed with zero foreign builds.

Consequence: the test asserts through main's flipped batch argument and passes in 2.5-3.1 s whenever it
owns its queue instance. `rust/tools/test-workspace.sh` already avoids this by starting a dedicated Redis
and pointing `TEST_REDIS_URL` at it, and `crates/server/src/test_support.rs:1-21` returns `Some(url)` for
any non-empty `TEST_REDIS_URL` — so any ad-hoc leg that reuses `:6380` shares the queue with every other
consumer on that instance, including this lane's own parity server (`/tmp/ci-server.env` sets
`REDIS_URL="redis://127.0.0.1:6380"`).

Open, unmeasured: which consumer on `:6380` drains the pending webhook jobs. The legs used db indices 21/22
while the lane server uses the default db, so the thief is not this lane's server and is not identified.
Do not record this test as flaky; record it as needing an exclusive Redis instance.

The full `query::entry::graphql::tests` module on the same merged tree and the same private instance
(`/tmp/ci283-modpriv.log`, tip `629e694f`) is `test result: ok. 67 passed; 0 failed; ... finished in
66.65s`, `MODULE_RC=0`, `DROPDB_RC=0`. That replaces the `MODULE_RC=101` in `/tmp/ci2-283.log`, which was
this same collision rather than a code failure.

One further clean run on the merged tree `4a80b5ad` (`/tmp/ci288-w.log`, `cargo test -j 2
-p nudge-server --lib bulk_graphql_and_rest_mutations_publish`, private `redis://127.0.0.1:6411`):
`GREEN_BULK_RC=0` with `test result: ok. 1 passed; 0 failed; ... finished in 3.77s`. No `Elapsed(())`
and no assertion fired, and the timing sits in the same 2.51-3.77 s band as the earlier private
passes, so the `:6380` classification is unchanged by this run.

## #288 — a non-integral value at an integer connection position (measured 2026-12-03, lane `feature/core-introspection`)

**The hole is the position, not the argument name and not the literal syntax.** `validate_connection_arguments`
(`graphql.rs:1608`) checked `value.is_number()` for `first` / `last` / `offset`, so `1.5` conformed and
`optional_usize` (`graphql.rs:3633`, `Value::as_u64`) returned `None` — the port dropped the argument and
answered a default page. Nineteen legs against the live reference on `:3001` and the lane server on
`:3091`, each labelled with its own argument and value in the output (`/tmp/ci288-probe.json`, raw text
`/tmp/ci288-probe2.txt` for the nine both-sides pairs and `/tmp/ci288-probe3.txt` + `/tmp/ci288-cases.json`
for the ten integral/edge pairs; the first pass ran with the port instance down so the port column of
`ci288-probe.txt` is void) give:

| position (leg id) | reference | port before |
| --- | --- | --- |
| `first: 1.5` → `"2.5"`, `2.5` → `"3.5"`, `1.25` → `"2.25"` (`first-1.5`, `first-2.5`, `first-1.25`, probe2) | HTTP 200, `BAD_USER_INPUT`, **no `subCode`**, `userFriendlyMessage: "Invalid input provided."`, message `invalid input syntax for type bigint: "<value + 1>"`, `data.people: null` | no error, one row returned |
| `first: 0.5` → `"1.5"`, `last: 0.5` → `"1.5"` (`first-0.5`, `last-0.5`, probe3) | same family | no error, rows |
| `last: 1.5` → `"2.5"` (`last-1.5`, probe2) | same family, same `<value + 1>` derivation | no error, rows |
| `offset: 1.5` → `"1.5"`, `offset: 9.75` → `"9.75"` (`offset-1.5`, `offset-9.75`, probe2) | same family, message carries the value **verbatim** (no `+ 1`) | no error, rows |
| `first: 2.0`, `offset: 2.0`, `first: 1e20`, `first: 1e21` (`first-2.0`, `offset-2.0`, `first-1e20`, `first-1e21`, probe3) | accepted, rows | accepted, rows — so the rule is about the fractional part, not about the `Float` type |
| `query($n: Float!){ people(first: $n) }` with `n = 1.5` (`first-var-float`, probe2) and with `n = 2.0` (`var-float-2.0`), `$n: Int!` with `n = 2` (`var-int-2`, probe3) | same `bigint` family for the fractional variable; the integral ones accepted | no error either way — so the rule is about the value, not the literal |
| `after: 1.5` (`after-float-lit`, probe2) | `BAD_USER_INPUT` / `INVALID_CURSOR` / `Invalid cursor: 1.5` | identical already, `SAME=True` (this is the #282 shape family) |
| `companies` `first: 1.5` (`companies-first-1.5`, probe2) | same text as `people` | no error — one rule, not one object |
| `filter: { createdBy: { fullname: { firstName: 1.5 } } }` (`int-at-float-pos`, probe3) | accepted, rows | accepted, rows — the guard is scoped to the connection positions, and the reference is too |

`opportunities first: 1.5` and `first: 0` are **not** in either probe file, so they are not claimed
here; the zero-limit case needs a reference read and the reference is down (see below).

The `+ 1` is the reference's own `take + 1` lookahead: `1.5 → "2.5"`, `2.5 → "3.5"`, `1.25 → "2.25"`,
`0.5 → "1.5"`, while `offset` reaches the SQL untouched. The reference reaches this text through
PostgreSQL (its `LIMIT` is interpolated, not bound); the port interpolates the same way
(`runner/find_many.rs:275` builds `LIMIT {page_size + 1}`), so the message is reproduced from the same
derivation rather than invented: `first`/`last` render `value + 1.0`, `offset` renders the value, and
`user_input` without `with_sub_code` is what omits the key (`metadata/api/errors.rs:35` starts with empty
extensions).

**The `2.5` in the coercion battery belongs to `first: 1.5`, and the pairing is checkable.** Scoring the
26-leg battery (`/tmp/vc.json`, the raw run behind `var-coercion-2026-12-03-pm.json`) the `float-at-first`
leg stores its own `query` (`query{ people(first:1.5){ edges { node { id } } } }`) alongside the untouched
reference body `{"data":{"people":null},"errors":[{"message":"invalid input syntax for type bigint: \"2.5\"",
"extensions":{"userFriendlyMessage":"Invalid input provided.","code":"BAD_USER_INPUT"}}]}`, and
`float-at-first` is the **only** leg on either side of that capture whose message contains a fractional
literal — so neither a cross-leg transcription nor a mis-paired dict explains the `+ 1`. It is the
reference's own rendering, and the ambiguity is inherent to the message: `first-1.5`, `last-1.5`,
`companies-first-1.5` and `first-var-float` all answer `"2.5"`, which is why the legs are labelled with
their argument and value. Re-measured on the port after the guard landed: `people(first:1.5)` now returns
`BAD_USER_INPUT` / no `subCode` / HTTP 200 / `hasDataKey: true` / `data.people: null` /
`invalid input syntax for type bigint: "2.5"` — every scored key equal to the stored reference leg,
`FLOAT_LEG_MATCH_RC=0`, with `first: 2` still returning rows. `last: 1.5` and `offset: 2.5` echo `"2.5"`
for their own reasons (lookahead vs verbatim). The reference could **not** be re-read during that run:
`127.0.0.1:3001` has no listener, so `rust/parity/core-introspection/float-at-first-recheck-2026-12-03.json`
keeps the reference column as the 13:02:27Z capture with `referenceReachableNow: false` rather than
pretending both sides are same-minute.

**Precedence is measured, not assumed.** Two probes fix the order the checks must run in
(`/tmp/ci288-probe.txt` last block): with `first: 1.5` and a mis-shaped `filter`/`after` in the same
selection the reference answers the **shape** error (`Invalid argument: "filter" must be an object`), and
with `first: 1.5, last: 1` it answers `BAD_USER_INPUT` / `ARGS_CONFLICT` / `Cannot provide both first and
last`. So the shape pass runs over all six arguments first, the both-present case is left to the existing
`ARGS_CONFLICT` path, and only then does the integer pass run. `first: 2.5` with `offset: 1.5` answers
`"3.5"`, so `first` precedes `offset` inside that pass.

**Two neighbours found by the same probe set, NOT fixed here.** Negative values are a different family and
the port is open on them too: `first: -1` / `first: -0.5` → reference `BAD_USER_INPUT` /
`INVALID_ARGS_FIRST` / `First argument must be non-negative` (port: rows), `last: -1` / `last: -1.5` →
`INVALID_ARGS_LAST` / `Last argument must be non-negative` (port: rows), and `offset: -1` → reference
`INTERNAL_SERVER_ERROR` / `Data validation error.` with no `subCode` while the port leaks
`error returned from database: OFFSET must not be negative at line 373` plus a `subCode`. The negative
check runs before the integer one in the reference (`first: -1.5` answers `INVALID_ARGS_FIRST`, not the
`bigint` text). These need their own rows; #288 is the fractional case.

**Fix and proof.** `validate_connection_integer_arguments` (`graphql.rs:1630`) plus the unit pin
`a_fractional_integer_connection_argument_answers_the_measured_database_text` and the live envelope pin
`a_fractional_connection_limit_answers_the_measured_database_envelope`. Markers: `/tmp/ci288-w.log`
on the merged tree `4a80b5ad` (which contains `cd88fb8b`, `FMT_RC=0`) -
`GREEN_288_UNIT_RC=0` with `test result: ok. 1 passed; 0 failed` and
`GREEN_288_LIVE_RC=0` with `test result: ok. 1 passed; 0 failed; ... finished in 1.88s`. The RED pair
drops the guard's result (`let _ = validate_connection_integer_arguments(field); Ok(())`):
`RED_288_UNIT_RC=101` and `RED_288_LIVE_RC=101`, each `test result: FAILED. 0 passed; 1 failed`, so
both pins bite on the guard rather than on a compile event. The #282/#283 legs re-ran on the same
tree: `GREEN_282_UNIT_RC=0` (1 passed), `GREEN_282_LIVE_RC=0` (1 passed, 2.36s), `GREEN_283_RC=0`
(1 passed); with `NEUTERED_282` (`if !conforms && false`) the pair reads `RED_282_UNIT_RC=101` and
`RED_282_LIVE_RC=101` (0 passed / 1 failed each). #283's flip needed a correction: the original
recipe in `/tmp/ci283-w.sh` computed its end anchor two lines short because the
`{type_name}WhereUniqueInput` push gained an argument line on the merged tree, so its own
`AssertionError` fired (`/tmp/ci288-w.log`) and `run RED_283` executed the *unflipped* source and
returned `RED_283_RC=0` - a false green, not a verdict. Deleting the three relation-input pushes
wholesale (`/tmp/ci283-red2.log`, `DELETED_RELATION_PUSHES lines=5345..5356`) gives
`RED_283_RC=101` with `test result: FAILED. 0 passed; 1 failed` and the assertion
`an object nothing points at still declares RelationInput` at `graphql.rs:7561`;
`SRC_RESTORED_RC=0` after each flip. Crate legs on the same tree: `MODULE_RC=0`
(`graphql::` - 138 passed / 0 failed / 23.60s) and `CLIPPY_RC=0`.

## #230 — the 47 metadata `@deprecated` rows have no port-side responder to feed (measured 2026-12-03, lane `feature/core-introspection`, merged tree `4a80b5ad`)

**Ledger state.** `rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json` (138 rows,
129 api divergences) carries 47 `*-deprecated` rows plus 9 `deprecation-unmeasurable` markers. The
47 split as the brief said: `field-deprecated` 28, `root-field-deprecated` 11,
`input-field-deprecated` 7, `argument-deprecated` 1. Every one of the 47 pairs against a reference
`/metadata` deprecation in `rust/parity/deprecation/reference-live-2026-12-03.json`
(30 object fields, 11 root fields, 8 input fields, 1 argument, 1 enum value = 51), so the reason
text is wire-derived, not invented. Three of those 51 produce no row: `IndexFilter.isCustom`,
`ObjectMetadataCommandMenuItemPayload.objectMetadataItemId` and `RichTextBody.blocknote` are
reference types the port does not declare, and the leg routes them to `type-absent:*` markers
instead of counting the same gap twice.

**Why a table alone moves no row.** `deprecation_divergence()` (`rust/tools/api-surface-diff.py:1356`)
returns early when `port_has_column` is False, and the metadata plane is called with exactly that
(`api-surface-diff.py:3669` passes `None, False` for `port_arg_depr`/`has_column`), emitting the fixed
literal `"port declares the member in a registry that carries no deprecation column"`
(`api-surface-diff.py:1369`). The instrument never compares a port value for these four classes, so
whatever `selection.rs` declares is unread to it. The four `port-side-source:*` marker rows already
say this in their own words. `ENUM_VALUE_DEPRECATIONS` closes enum rows only because the differ
parses that constant by name (`api-surface-diff.py:667`); there is no equivalent reader for fields,
root fields, input fields or arguments.

**Why the responders named in the brief are not there.** On this tree the field-level core emitter
`field_entry` (`query/entry/graphql.rs:4159`) emits `name`/`type`/`args` and no `isDeprecated` key at
all; `input_object_spec` (`:4193`) already consults `schema::input_field_deprecation` for the
`RichText*blocknote` family, which is the only deprecation the port publishes anywhere; and the
metadata plane has no introspection responder to project onto — `introspection_disabled`
(`metadata/api/selection.rs:12421`) refuses `__schema`/`__type` outright. Measured against the
running port (`:3091`, binary `ece5ef2ca8a2`): `POST /metadata` with `__type(name:"Agent")` answers
`GRAPHQL_VALIDATION_FAILED` / `GraphQL introspection has been disabled, but the requested query
contained the field "__type".`, and on `POST /graphql` all 20 probed metadata types (`Agent`,
`View`, `Object`, `Field`, `Index`, `Workspace`, `MarketplaceAppDetail`, `EnqueueJobsInput`,
`ListAppConnectionsInput`, `RunAgentInput`, `NavigationMenuItem`, `PageLayoutWidget`,
`TimelineActivityType`, `AppConnection`, `ConnectedAccountPublicDTO`, …) return `__type: null`, while
the core roots (116 Query, 410 Mutation) contain none of `uploadAppTarball`, `listPlans`,
`enqueueJob`, `installMarketplaceApp`. Zero of the 47 members are reachable from
`query/entry/graphql.rs`, so #230 cannot be landed there in any form that shows on the wire.
Evidence: `rust/parity/core-introspection/metadata-deprecation-surface-2026-12-03.json`.

**What would actually close them, in dependency order.** (1) Instrument: add source readers for
`FIELD_DEPRECATIONS` / `ROOT_FIELD_DEPRECATIONS` / `INPUT_FIELD_DEPRECATIONS` /
`ARGUMENT_DEPRECATIONS` mirroring `api-surface-diff.py:667`, pass those maps plus
`port_has_column=True` at the metadata call site `:3669`, and extend `DEPRECATION_SELECTIONS`
(`:262`) and the selftest that guards it. Owned by the differ-fidelity/rest-dispatch lane, not this
one. (2) Product: the tables in `metadata/api/selection.rs` (granted for this task only) become a
production read, not a declaration, once the `/metadata` plane serves introspection — the
`introspection-surface` row, whose responder sits in `metadata/api/graphql.rs` (meta-converge's
file). Doing (1) without (2) yields a registry with no caller, which is the residual the differ
already criticises for enum values at `api-surface-diff.py:1753-1757`.

**Provenance caveat.** `127.0.0.1:3001` refused connections while this ran (`referenceReachableNow`
in the artifact), so the reason strings come from the 18:27 live capture of the reference rather than
a fresh read of my own. Re-verify the 51 pairs against a live reference before landing the tables.

## Merged-tree re-run of every leg, plus the `__schema.directives` wire check (measured 2026-12-03, lane `feature/core-introspection`, merged tree `4a80b5ad`)

All legs were re-run against the tree after `3ff8cfd0` was merged in, so the numbers above are not
from the pre-merge bases. Each rc marker is echoed into the log the leg wrote; `MODULE_RC` is the
whole `metadata::api::selection` plus `query::entry::graphql` filter, `CLIPPY_RC` the host clippy leg.

| leg | green rc | red rc | red evidence |
| --- | --- | --- | --- |
| `#282` unit | 0 | `RED_282_UNIT_RC=101` | 1 failed — the shape pin |
| `#282` live | 0 | `RED_282_LIVE_RC=101` | 1 failed, `test result: 1 measured` |
| `#283` | 0 | `RED_283_RC=101` | `0 passed; 1 failed` — `an object nothing points at still declares RelationInput` at `graphql.rs:7561` |
| `#288` unit | 0 | `RED_288_UNIT_RC=101` | 1 failed — the non-integer pin |
| `#288` live | 0 | `RED_288_LIVE_RC=101` | 1 failed |
| directives | 0 (`GREEN_DIR`, 2 passed) | `RED_DIR_RC=101` | the `__schema.directives` pins refuse when the arm is emptied |

`FMT_RC=0`, `MODULE_RC=0` (138 passed, 0 failed, 23.60 s), `CLIPPY_RC=0`, `SRC_RESTORED_RC=0`, and the
bulk test green `ok. 1 passed; 0 failed; … finished in 3.77s`.

**The stale #283 flip recipe produced a false green and was rewritten.** `ci283-red.sh` deletes the
relation-input pushes from the line `grep` reports through the first line ending `));`. On the merged
tree the `WhereUniqueInput` push gained an argument line, so the end-marker test failed, the script
would have run the suite against *unflipped* source, and the earlier `RED_283_RC=0` was that vacuity —
not a missing failure. The corrected flip deletes the whole three-push range (`5345..5356`), reports
`DELETED_RELATION_PUSHES lines=…`, and returns 101 with the assertion named above. Do not reuse the
old recipe.

**Directives, wire-verified against the reference's own answer.** The port's `__schema.directives` now
matches the live reference capture field by field: same 5 directives in the same order
(`include, skip, deprecated, specifiedBy, oneOf`), and for each — `description`, `isRepeatable`,
`locations` (order included) and the full arg list with `defaultValue` / `isDeprecated` /
`deprecationReason` / nested `type`. `DIR_MATCH_RC=0`.
`rust/parity/core-introspection/core-schema-2026-12-03-leg9.json` records the sides; the port side was
read fresh against the rebuilt `:3091` binary (`BUILD_RC=0`), the reference side is reused from the
13:14:11Z capture under `provenanceSplit` because `:3001` refused connections during this run — the
artifact does not pretend both sides were read at the same minute.

**No ledger row moves for the directives fix.** The differ parses the reference's `__schema` only for
`types` and root fields; nothing anchors a `directives` selection (`grep -n directives
rust/tools/api-surface-diff.py` returns only the `includeDeprecated` machinery). `__Schema.directives`
is present and non-null on both planes, so no row is expected — and the instrument cannot see the
difference this work removed. That blind spot is a differ-fidelity item, recorded here rather than
scored.

## #289 — `createFileUpload` is a metadata-plane root in the reference and a core-plane root here, and the port's metadata copy is a stub (measured 2026-12-03, lane `feature/core-introspection`, tree `bd826627`)

The `list-at-string-bang-in-file-folder` divergence in the #264 battery is plane placement, not coercion.
Three independent readings:

- **Reference wire.** Core `Mutation` refuses the field outright: `GRAPHQL_VALIDATION_FAILED` /
  `Cannot query field "createFileUpload" on type "Mutation".` with `locations [{line:1,column:23}]` and
  `hasDataKey: false` (leg `list-at-string-bang-in-file-folder` in the 13:02:27Z capture, label
  `pm-2596bd37`). The port answers `BAD_USER_INPUT` / `Argument "fileFolder" is required`, i.e. it found
  the root and got as far as argument processing.
- **Reference source.** `engine/core-modules/file/file-upload/resolvers/file-upload.resolver.ts:28` is
  `@MetadataResolver()`, with `createFileUpload` at `:50` and `completeFileUpload` at `:95` — one resolver,
  mounted on the metadata plane. The port's own vendored SDK asset agrees:
  `routes/rest_app/assets/twenty-client-sdk-metadata.mjs:8915` issues `createFileUpload` through the
  metadata client.
- **Port wire, both planes.** `POST /graphql mutation{ createFileUpload{ fileId } }` reaches the real
  handler (`BAD_USER_INPUT` / `Argument "fileFolder" is required`), and `POST /metadata` for the same root
  reaches a *different* implementation: `completeFileUpload(fileId: 00000000-…)` answers
  `{"data":{"completeFileUpload":{"id":null,"url":null}}}` with no `errors` key, while the same mutation
  on `/graphql` answers `PERMISSION_DENIED` / `Entity performing the request does not have permission`.
  The null-with-no-error shape is the stub: `metadata/api/handlers.rs:267` routes any name in
  `STUB_ROOTS` to `stub_root` (`:295`), which returns `stub_root_value(root.return_type)` (`:315`) without
  touching storage, and `createFileUpload` is declared there as a `StubRoot` in
  `metadata/api/service.rs:12665`.

So the port carries the root twice: the working implementation on core (`query/entry/graphql.rs:3659` in
the root-name list, `:3713` the dispatch arm, `:5037` the `Mutation` `field_entry`, plus
`query/entry/schema.rs:523` and its SDL pin at `:1469`) and a placeholder on metadata. The sibling is
worse: `abortFileUpload` exists on core and is refused on `/metadata`
(`Cannot query field "abortFileUpload" on type "Mutation".`), so two of the three file roots sit on the
plane the reference does not use. The 2026-12-01 probe recorded in `rust/UI_PARITY.md:9655-9663` already
accepted these as port-only core surface; #289 is that decision revisited with the reference's own
decorator as evidence.

**Why nothing was changed here.** Deleting the core declaration is not a rename — it moves uploads onto
the stub. `front-core/src/file_upload.rs:246`, `:258`, `:265` build their requests with
`RequestOptions::new(Endpoint::Core)`, and `front-core/src/client.rs:16-20` maps `Endpoint::Core` to
`/graphql` (`Endpoint::Metadata` → `/metadata`, already used by `front-app/src/auth_pages.rs:368`). A
core-side removal alone would make every files-field upload receive a null `FileUploadTarget` instead of
an `uploadUrl`. The order that keeps the feature working is: (1) implement the three roots in the
metadata plane (`metadata/api/handlers.rs`, `metadata/api/service.rs` — meta-converge's files, and
`STUB_ROOTS` must stop claiming them); (2) drop the core `field_entry`, the dispatch arm, the root-name
entry, the SDL line and the two pins here; (3) repoint the three `RequestOptions::new` calls; (4) verify
the upload flow in a browser plus `build-frontend.sh` and a wasm-clippy leg, since step 3 is
`cfg(target_arch = "wasm32")` code the host lint cannot see. Steps 2 and 3 are this lane's and the
frontend's; step 1 is not, so #289 stays open pending the metadata handlers rather than being half-landed.

**Coordinator's re-scope (2026-12-03, batch-W follow-up): #289 is now the CORE plane only.** The row evidence
separates by file, so this lane owns exactly the two `extra-op` rows whose surface lives in
`query/entry/graphql.rs` — `extra-op:abortFileUpload` and `extra-op:createFileUpload` — and the five
`/metadata`-plane op-extra rows (`currentWorkspace` `metadata/api/handlers.rs:251`, `recordPermissions`
`metadata/api/selection.rs:422`, `completeFileUpload` `selection.rs:427`, `createFileUpload`
`selection.rs:430`, `search` `metadata/api/builders.rs:96`) plus the eight `error-contentType` rows at
`metadata/api/api.rs:949` moved to meta-converge under #297. `metadata/api/**` is therefore out of scope
here by instruction, not just by ownership, which is also why step 1 above cannot be done from this lane.
The re-scope does not change what is measured: the port-side pins and the live reference contrast stay as
written. It does change who can close the row — the core roots cannot be dropped until meta-converge's
metadata handlers answer `createFileUpload`/`abortFileUpload` for real, so the hand-off is now explicit in
both directions rather than implied.

**One instrument note while this was measured.** None of the three extra-op anchors points at the code that
emits the row. `extra-op:completeFileUpload` (`metadata/api/selection.rs:4279` — verified: that line is
the metadata `ROOT_FIELDS` tuple `("completeFileUpload", "FileWithSignedUrl")`) and
`extra-op:createFileUpload` (`metadata/api/selection.rs:4308`, same registry) are scored on surface
`core/Mutation` with a `portFileLine` in the **metadata** registry, and `extra-op:abortFileUpload`
(`query/entry/graphql.rs:3590`) lands inside an argument-reading helper — `git show
origin/main:…/graphql.rs` at that line is `field.argument(name).and_then(Value::as_str)`. The actual core
emitters for the three are `graphql.rs:3659`/`:3661` (root-name list), `:3713`/`:3737` (dispatch arm) and
`:5037`/`:5055` (`field_entry` on the `Mutation` spec). So a reviewer following any of these anchors lands
on a declaration that is not the emitting code, and deleting the core `field_entry` would leave all three
describing the wrong site. That is a differ-fidelity attribution item, not a reason to leave #289 open.

**The `:3590` → `:3622` shift does not need a hand re-point, and editing it by hand would be wrong.** The
published ledger's line for all three rows is *derived*, not stored: `rust/tools/api-surface-diff.py:313-314`
computes it as `head = src.index("const CORE_ROOT_FIELDS:")` then `line = src[:head].count("\n") + 1`, so
every `extra-op` core row's `portFileLine` is the line of that one `const`, and `parse_core_root_fields`
re-reads it from whatever tree the measure run checks out. The `:3590` recorded before batch W and the
`:3622` the coordinator measured after the #282/#283 merge are therefore the same measurement on two
trees (`git show origin/main:…/graphql.rs` puts `const CORE_ROOT_FIELDS: [&str; 8]` at `:3616` on main
versus `:3655` on this branch, and `"abortFileUpload"` — the string the row is named for — at `:3622` /
`:3661`), and the next `measure-batch-ledger.sh` regenerates it on its own. Splicing a line number into a
`GENERATED api-surface-diff` block by hand would be overwritten by that same run. No test resolves source
line numbers either: `grep -rn 'line!\(\)'` over the worktree's `.rs` files returns **0 matches**, so the
only consumers of these anchors are prose and the differ's own derived output.

## Flip legs re-run on the folded tree (measured 2026-12-03, lane `feature/core-introspection`, tree `bd826627`)

The lane merged `origin/main` at `bd826627`, so the tree now carries batch W's `cd88fb8b` **and**
`8cfadf7a`; `git diff 4a80b5ad bd826627 -- '*.rs'` is empty, the merge moved only
`rust/tools/gate-batch.sh`. Re-run over `/tmp/ci2823-bd.sh` with the merged tree clean at start
(`CLEAN_START_RC=0`) and a freshly created harness DB (`DB_READY=0`): `FMT_RC=0`,
`GREEN_282_UNIT_RC=0`, `GREEN_282_LIVE_RC=0`, `GREEN_283_RC=0` (1 passed, 0.75s), `GREEN_DIR_RC=0`
(2 passed), then each flip — `NEUTERED_282` gives `RED_282_UNIT_RC=101` and `RED_282_LIVE_RC=101`
(0 passed / 1 failed each, the live half naming `the live people(first) envelope diverged:
{"data":{"people":{"edges":[]}}}`), `EMPTIED_DIRECTIVES` gives `RED_DIR_RC=101` (1 passed / 1 failed),
the corrected three-push deletion `DELETED_RELATION_PUSHES lines=5345..5356` gives `RED_283_RC=101`
(0 passed / 1 failed), and the source came back byte-identical each time (`RESTORE_282_RC=0`,
`RESTORE_DIR_RC=0`, `SRC_RESTORED_RC=0`). Crate legs: `MODULE_RC=0` (138 passed / 0 failed / 11.44s)
and `CLIPPY_RC=0`.

**One attempt was discarded as an environment event, and it is worth recording why.** The first pass of
the same script reported `GREEN_282_LIVE_RC=101` and `MODULE_RC=101` with 122 passed / 16 failed in
0.07s. There was no guard failure in it: `/tmp/ci288-w.sh` ends with
`dropdb … nudge_ci288_test`, and this script reused that database name without creating it, so every
DB-backed leg died in `runner/test_support.rs:95` on
`database "nudge_ci288_test" does not exist`. A green marker missing and a red marker appearing from a
dropped fixture look identical to real verdicts in the log tail — the fix was the `DB_READY` stamp above,
not a change to any assertion.

## Re-score of the committed pairs, the six-leg core-plane residual, and the stamp guard (measured 2026-12-03, lane `feature/core-introspection`, tree `4a80b5ad`)

No cargo in this pass and no new product code: everything here is scored from artifacts already on this
branch, plus the live read-only port probe in `core-schema-2026-12-03-leg9.json`. `:3001` still refuses
connections, so no fresh reference leg was possible and none is claimed.

**The scoring definition, so 12/19 is reproducible.** `/tmp/ci-leg-score.py` treats a leg as agreeing
only when the six envelope keys match *and* the parsed JSON bodies are equal under
`json.dumps(..., sort_keys=True)`. Envelope-only agreement is 19/19 on every build, because a
successful introspection read has no error envelope — the body comparison is the only one that can fail.

| artifact | port git sha | label | legs shared | envelope | envelope+body |
| --- | --- | --- | --- | --- | --- |
| `core-schema-2026-12-03-leg5.json` | `da9d5494` | `ci282-after` | 19 | 19/19 | **12/19** |
| `core-schema-2026-12-03-leg7.json` | `8f10f267` | `ci283-8f10f267` | 19 | 19/19 | **12/19** |
| `core-schema-2026-12-03-leg8.json` | `2596bd37` | `pm-2596bd37` | 19 | 19/19 | **12/19** |

The divergent seven are identical on all three builds —
`core-schema-directives`, `core-schema-types`, `meta-__DirectiveLocation`, `meta-__TypeKind`,
`scalar-Date`, `scalar-RawJson`, `workflow-run-shape` — so neither #282 nor #283 moved a single
core-plane introspection leg. The "13/13 flipped" prose in the flip sections is about the flip-proving
legs, not about this 12/19; both numbers stand and the seven are open.

**One of the seven closes on the folded tree.** `core-schema-2026-12-03-leg9.json` (port `4a80b5ad`,
binary `44d3f4ab6584`, 632 published types, measured 13:46:40Z) has a reference column only for
`core-schema-directive-shapes`, which is body-equal — that is the 1/1. For `core-schema-directives` the
reference side was never re-read (`:3001` down), and `/tmp/ci-leg9-cross.py` scores the fresh port read
against the reference column stored in leg7 and leg8 instead. The split is disclosed inside the artifact
under `provenanceSplit`, and the answer is the same against both columns: fresh port read **matches**,
previous build read **does not**. So `core-schema-directives` retires from the residual and the folded-tree
figure is **13 of 19**, with six legs open.

**What the six remaining legs actually are** (`/tmp/ci-residual-detail.log`, scored on `2596bd37`):

1. `core-schema-types` — 48 reference type names the port does not publish (34 inside the five probed
   families + the 14 unpicked `Probe*` specs) and 16 names the port publishes that the reference does
   not: `Date`, `FileUploadTarget`, `FileWithSignedUrl`, `ObjectRecordFilterInput`,
   `ObjectRecordsPermissions`, `RawJson`, `RecordPermissionsDTO`, `RecordPermissionsResult`,
   `RecordTargetInput`, `RowLevelRecordsPermissions`, `SearchRecord`, `SearchResultConnection`,
   `SearchResultEdge`, `SearchResultPageInfo`, `User`, `UserWorkspace`.
2. `meta-__TypeKind` and 3. `meta-__DirectiveLocation` — one key each: `interfaces` is `[]` on the port
   and `null` on the reference. Same class as the meta-type null-vs-empty residuals already tracked for
   `enumValues`/`possibleTypes`; these two names were not previously listed.
4. `scalar-Date` and 5. `scalar-RawJson` — the divergence runs the other way from the census: the port
   answers `{"kind":"SCALAR","name":"Date"}` where the reference answers `__type: null`, i.e. these are
   two of the 16 port-only names, not missing types. Closing them removes them from the type list, which
   is a registry decision outside this file.
6. `workflow-run-shape` — the field sets differ, not the envelope: the reference's `__type(name:
   "WorkflowRunDTO")` leads with `updatedBy` (`NON_NULL OBJECT Actor`) and `state`, the port's with
   `id`/`startedAt` and a `UUID` scalar. Field-by-field diff belongs to the workflow DTO family.

**#288's fix site is settled by the port's own types, not by the prose.** The coordinator's hypothesis
holds and the reference legs that prove it are already stored: `people(first:1.5)` →
`invalid input syntax for type bigint: "2.5"` and `people(first:2.5)` → `…: "3.5"`
(`/tmp/ci288-probe2.txt`, both live reads against `:3001`), i.e. the echo is always the sent value plus
one, and `offset` echoes verbatim (`offset-1.5` → `"1.5"`, `offset-9.75` → `"9.75"`). The port *cannot*
reproduce that by forwarding the float: `FindManyArgs.first`/`last` are `Option<usize>` and
`offset` is `Option<i64>` (`query/runner/find_many.rs:44-48`), `page_size` returns `Result<usize,
RunnerError>` (`:458`), and the `+1` for `hasNextPage` is `page_size.saturating_add(1)` (`:268`) — an
integer that was never a float. So the refusal is emulated one layer up:
`validate_connection_integer_arguments` (`query/entry/graphql.rs:1630-1667`) renders `number + 1.0` for
`first`/`last` and the raw number for `offset` into `GraphQlError::user_input` with
`userFriendlyMessage: "Invalid input provided."` and no `subCode`. That is the same shape the reference
produces for a different reason, and it is why the guard sits after the shape pass and before the
integer pass.

**The stamp guard.** `rust/parity/core-introspection/capture-core-schema.py` now stamps
`portTypeCount` — the published `__schema.types` count of the binary that answered — into all three
artifacts it writes, and exits 6 with `CLOBBER_REFUSED <path> stamped <sha>/<label> but this run is
<sha>/<label>` when a run would overwrite an artifact measured by a different build
(`ALLOW_CLOBBER=1` to intend it). Both halves were self-tested without a server:
`/tmp/ci-guard-test.py` execs the module with its trailing `main()` call removed and prints
`GUARD_MATCHING_STAMP=passed_through`, `GUARD_mismatched_sha=exit_6`,
`GUARD_mismatched_label=exit_6`, `GUARD_ALLOW_CLOBBER=passed_through` against the committed
`ref-only-types-2026-12-03-before.json`; `python3 -m py_compile` → `SYNTAX_RC=0`. The field is forward
only: no committed artifact was edited to add it, because a retro-stamped provenance is the thing being
fixed.

**#297's core-plane half is now this lane's, and it measures larger than one leg.** In
`var-coercion-2026-12-03-after.json` the port answers `application/json; charset=utf-8` on all 26 legs,
while the reference answers bare `application/json` on **25 of 26** and
`application/json; charset=utf-8` on exactly one (`list-at-string-bang-in-file-folder`, the
`GRAPHQL_VALIDATION_FAILED` leg where `data` is dropped). 23 of the 25 bare legs already agree on all six
envelope keys, so the framing gap is the only thing separating them — this is the `graphql.rs:93-94`
writer, not a per-root change, and the one charset exception has to survive whatever replaces it.
Recorded as open; not touched in this pass.

**#230 is split as instructed, and the brief's line ranges are stale.** #230a (the deprecation table in
`metadata/api/selection.rs`) is meta-converge's and this lane has not edited that file — it is still
0 lines changed there. #230b is the emitter plus the selectors here, and the sites the brief named
(`:5509-5514`, `:5539-5540`, `:5565-5566`) are not where the code now is on `4a80b5ad`: the projection
selectors read `:5675-5736`, `field_entry` (`:4159`) still emits no `isDeprecated` key at all,
`input_object_spec` (`:4193`) is the one place that consults a table
(`super::schema::input_field_deprecation`, `:4200-4205`), and the metadata-plane meta readers hardcode
false at `meta_field` `:4247-4248` and `meta_enum_values` `:4262-4263`, with the directive args doing the
same at `directive_arg_spec` `:5468-5469`. **Correction, measured after this paragraph was written:** the
"nothing to copy yet" half was wrong. `rust/parity/deprecation/reference-live-2026-12-03.json` is a tracked
live capture of the reference's own introspection, and its `planes["/graphql"]` (core) deprecation surface
is only **4 members**: `objectFields` 1 (`RichText.blocknote`) and `inputFields` 3
(`RichTextCreateInput.blocknote`, `RichTextUpdateInput.blocknote`, `RichTextFilterInput.blocknote`), all four
carrying the same reason text ("Use markdown or tiptap instead. This value is cleared whenever the field is
written in another format."), with `rootFields`, `arguments` and `enumValues` empty and `total: 4`. The other
**51** (`/metadata`: `objectFields` 30, `rootFields` 11, `inputFields` 8, `arguments` 1, `enumValues` 1) are
meta-converge's #230a, and all 51 already have their exact `referenceReason` in
`rust/parity/core-introspection/metadata-deprecation-surface-2026-12-03.json` (`referenceMetadataPairs` = 51,
51 with a reason, `rowsWithoutReferencePair` = 0). So #230b is **not** blocked on `:3001` returning: the
core-plane half has four known strings to emit, and the only real dependency is that the metadata-side table
must not be re-derived here.

## #290 confirmed live and fixed, #288's pin rewritten to carry the rule, #289 pinned where it stands (measured 2026-12-03, lane `feature/core-introspection`, tree `d2a5ed9b`)

The coordinator's batch-W brief asked for five things in order: prove or kill #288's `+1`, re-stamp the
ref-only pair, resolve #289, fix #290's message order, then #230b. Two environment facts changed the route,
and both are measured rather than assumed. `:3001` has **no listener** (`lsof -nP -iTCP:3001 -sTCP:LISTEN`
empty, `curl` → `code=000`), so no fresh reference probe was possible in this pass; and the root volume fell
to `avail_kb=243784` (~238 MiB), under the gate's 8,000,000 KiB floor, which any cargo leg would trip.
Pruning this lane's own disposable `/tmp/nudge-target-core-introspection/debug/incremental` (8.4 GB,
`du -sh` measured before removal) raised it to `avail_kb=5168776` and then `6275380`; nothing outside this
lane's target directory was touched.

**#290 was provable without a new probe, and the brief's mechanism was wrong while its behaviour claim was
right.** The three committed `var-coercion-2026-12-03-{before,after,pm}.json` captures each contain the leg
`string-var-at-composite-name-position` — `query($s:String!){ people(filter:{name:$s}, first:1){ edges { node
{ id } } } }` with `variables {"s": "x"}` — and all three agree on the reference: `code BAD_USER_INPUT`,
`subCode INVALID_ARGS_FILTER`, `status 200`, `hasDataKey true`, `locations null`, message
`Sub field "0" not found for composite type: FULL_NAME. Available sub fields: firstName, lastName.`, while
the port answered `Filter for field "name" must have exactly one operator`. So the row needs no `:3001`.
But `model.rs:194` and `model.rs:209` named in the brief are arms of `FilterError::message()` — a lookup, not
a sequence, so their order cannot decide anything (a `match` arm is chosen by the variant, not by position).
The actual decision site is `compile_composite_filter`: the port failed a shape guard ("the value is not an
object") before it ever looked up sub-field names. The reference has no such guard. Upstream
`filter-arg-processor.service.ts` `validateAndTransformCompositeFieldFilter` goes straight to
`for (const [subFieldKey, subFieldFilter] of Object.entries(filterValue))` and throws the sub-field message
at `:439` on the first key, and the string `"x"` enumerates as key `"0"` in JavaScript — which is exactly the
`"0"` the reference reports. The `must have exactly one operator` text lives in
`validate-and-transform-operator-and-value.util.ts:32`, the per-sub-field operator validator called *inside*
that loop, so on the reference it can only be reached after the sub-field name check passes.

**Fix landed as key enumeration, not as a message swap.** `composite_filter_entries` reproduces
`Object.entries` for the three JSON shapes that have keys — object pairs, string characters indexed by
position, array elements indexed by position — and `compile_composite_filter` now consults it before the
shape guard, so the first key (`"0"`) hits the existing `UnknownSubField` arm and gets the reference's text,
`composite_type_name(FullName)` rendering `FULL_NAME` and `subCode INVALID_ARGS_FILTER` unchanged
(`model.rs:174-179` already maps that variant there, which is why the subCode never distinguished the two
messages). Deliberately **not** changed: a value with no keys at all (number, boolean, null, `""`, `[]`)
still answers `Filter for field "<name>" must have exactly one operator`. The reference reaches no throw at
all for those (`Object.entries(5)` is `[]`, so the loop body never runs and `transformedFilter` is empty),
but no committed capture has that leg, so the port keeps its refusal rather than gaining a silent
match-everything filter from a guess. That residual is an open sub-leg needing one `:3001` probe each of
`{fullName: 5}`, `{fullName: true}`, `{fullName: ""}` and `{fullName: []}`.

**Legs (cargo `-j 2`, `CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection`, run from `<wt>/rust`).**
Green: `TEST_RC=0` at `14:25:00Z`, `test result: ok. 4 passed; 0 failed; 2549 filtered out`, covering
`query::filter::model::tests::filter_tree_walk_reports_the_captured_errors` (three new cases:
`composite_scalar_operand` `"x"`, `composite_multi_char_scalar` `"acme"`, `composite_list_operand`
`["a","b"]`), `query::entry::graphql::tests::a_fractional_integer_connection_argument_answers_the_measured_database_text`,
`...graphql::tests::a_fractional_connection_limit_answers_the_measured_database_envelope` and
`metadata::api::graphql::tests::a_fractional_int_variable_and_a_mistyped_named_variable_keep_their_values`.
Non-vacuity: with only the production guard reverted and the pins kept
(`/tmp/ci290-red.log`), `RED_RC=101` at `14:25:59Z`, `FAILED. 3 passed; 1 failed`, panicking at
`model.rs:1252` with a real assertion diff — `composite_scalar_operand`, left
`"Filter for field \"fullName\" must have exactly one operator"`, right
`"Sub field \"0\" not found for composite type: FULL_NAME. Available sub fields: firstName, lastName."`.
`rustfmt --edition 2021 --check` on both edited files: `RUSTFMT_RC=0`, and `cargo clippy -j 2 -p nudge-server --lib` after both commits: `CLIPPY_RC=0` at `14:30:00Z` with zero warnings in `/tmp/ci290-clippy.log`.

**#288's assertion now encodes the rule.** The unit table listed `(name, value, rendered)` triples and
compared the error against the copied literal, so it proved five coincidences instead of one invariant. The
loop now derives the expected text itself — `number + 1.0` for `first`/`last`, verbatim for `offset` — and
asserts that derived string against the measured value before using it, so a change to the offset in the
product code fails the comparison and a change to the rule inside the test fails the `measured` comparison.
The measured set is unchanged (`1.5→2.5`, `2.5→3.5`, `0.5→1.5`, `1.25→2.25`, `last 1.5→2.5`,
`offset 1.5→1.5`, `offset 9.75→9.75`), and every one of those reference texts is in the committed captures,
so no fresh probe was needed to justify the `+1`.

**#289 stays open and is now pinned where it stands.** No code changed: removing the core root needs the
metadata plane to answer it first (`metadata/api/**` is meta-converge's, and the `/metadata` copy is a
`STUB_ROOTS` entry) plus the three `RequestOptions::new` repoints in `front-core/src/file_upload.rs`, so
half-landing it would break the port's own upload flow. The port-side surface is pinned in four places —
`graphql.rs:6178`, `:6422`, `:6910`, `:12149` (membership) and `:7607-7621` (the published shape:
`NON_NULL` `FileUploadTarget` and the five-argument order `filename`, `size`, `fileFolder`,
`fieldMetadataId`, `fieldMetadataUniversalIdentifier`) — so a future removal is a deliberate edit to five
tests rather than a silent drop. The live contrast that keeps the row honest is in
`var-coercion-2026-12-03-{before,after,pm}.json`, leg `list-at-string-bang-in-file-folder`: reference
`GRAPHQL_VALIDATION_FAILED` / `Cannot query field "createFileUpload" on type "Mutation".` /
`hasDataKey:false` / `locations [{line:1,column:23}]`; port `BAD_USER_INPUT` / `Argument "fileFolder" is
required` / `hasDataKey:true`.

**The ref-only re-stamp cannot be done, and the coordinator's attribution is inverted.** Re-capturing the
before half from "a real pre-#282 build" needs the reference's type list from `:3001`, which has no listener,
so any new pair would have a live port side and a dead reference side. The existing pair does not need the
re-run for the claim it supports: `git diff -U18 8f10f267 2596bd37 -- rust/crates/server/src/query/entry/graphql.rs`
shows the three `input_object_spec` pushes hoisted **out** of the `if relation_targets.contains(...)` gate,
i.e. the gate was still live at `8f10f267`, so the `before` file (623 published / 43 ref-only-null) is an
honest `8f10f267` measurement and the `after` file — stamped `8f10f267` but labelled `ci283-8f10f267` and
reading 632/34 — measured the uncommitted hoist. The provable pair is therefore `before` (`8f10f267`) ×
`pm` (`2596bd37`), which the `pm` capture already provides; `43 → 34` should be cited with that pairing, not
as "an unproven before-side stamp".

**Wire leg on the rebuilt binary closes the row end to end.** `SERVER_BUILD_RC=0`, new
`BIN_SHA=a1d269ba9f85`, `READY_AFTER=1s`, and the post-restart introspection probe reads `PROBE_TYPES=632`
— the same published count the `after`/`pm` captures recorded, so the change moved no schema surface. Against
`:3091` (`/tmp/ci290-wire.log`), the exact reference query
`query($s:String!){ people(filter:{name:$s}, first:1){ edges { node { id } } } }` with `{"s":"x"}` now answers
`BAD_USER_INPUT` / `INVALID_ARGS_FILTER` / status 200 / `hasDataKey true` / `locations null` /
`data.people: null` with the reference's message verbatim: **all six scored keys match**
(`SIX_KEY_MATCH=True`), leaving `contentType` as the only difference — the port's `application/json;
charset=utf-8` against the reference's bare `application/json`, which is **#297** and not this row. Two
extra port-side legs on the same binary: `$s = "acme"` gives the identical `"0"` message (so the rule is
first-key, not whole-value, as `Object.entries` implies), and the two deliberately-unchanged shapes still
refuse — `$n = 5` and `$s = ""` both answer `Filter for field "name" must have exactly one operator`.

## #230b re-scoped on the live lane binary: the core-plane emitter already exists, and the two rows that remain are not deprecation rows (measured 2026-12-03, tree `691fae0e`, `BIN_SHA=a1d269ba9f85`)

The brief listed #230b as "deprecation emitter + selector half in `graphql.rs`", held behind #230a and behind
`:3001`. Both premises are wrong, and neither needed a fresh reference probe: the reference's live core-plane
deprecation surface is already in a tracked capture. `rust/parity/deprecation/reference-live-2026-12-03.json`
(`referenceOrigin http://127.0.0.1:3001`) records `planes["/graphql"]` with `total: 4` — `objectFields` 1
(`RichText.blocknote`), `inputFields` 3 (`RichTextCreateInput`/`RichTextUpdateInput`/`RichTextFilterInput`,
all `.blocknote`), and `rootFields`, `arguments`, `enumValues` empty — each with the reason text. The 51-row
family in the same file's `/metadata` plane is #230a, and all 51 already carry their exact `referenceReason`
inside `metadata-deprecation-surface-2026-12-03.json` (`referenceMetadataPairs` = 51, `rowsWithoutReferencePair`
= 0), so nothing about #230b waits on the reference coming back.

**What the port actually answers today** (`/tmp/ci230b-probe.log`, `/tmp/ci-richtext-data.log`, all legs
read-only against `:3091`):

| reference core member | port answer on `a1d269ba9f85` | verdict |
| --- | --- | --- |
| `RichTextCreateInput.blocknote` | `isDeprecated: true`, `deprecationReason` byte-identical to the reference | **closed** |
| `RichTextUpdateInput.blocknote` | `isDeprecated: true`, same reason | **closed** |
| `RichTextFilterInput` | `__type: null` — the type is not published at all | open, **not** a deprecation row |
| `RichText.blocknote` (object field) | `fields(includeDeprecated: true)` returns `markdown`, `tiptap` only, both `isDeprecated: false` | open, **not** a deprecation row |

So the emitter half of #230b is already on main: `input_object_spec` (`query/entry/graphql.rs:4193`) consults
`super::schema::input_field_deprecation` (`query/entry/schema.rs:1160-1166`, a `field_name == "blocknote" &&
type_name.starts_with("RichText")` rule feeding `RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON`), and the projection
selectors resolve `isDeprecated`/`deprecationReason` from whatever the spec carries rather than hardcoding
anything — `:5675-5680` (object fields), `:5705-5710`, `:5731-5736`. The existing pin
`introspection_marks_blocknote_input_fields_deprecated` (`:7514`, asserting `blocknote["isDeprecated"] ==
true` at `:7536` and the SDL suffix at `:7556`) already covers the input side. Two of the four rows therefore
closed themselves before this pass began, and no code was needed.

**Why nothing landed for the other two.** Neither is a deprecation gap, and dressing them up as one would
create fake surface. `RichTextFilterInput` is missing type publication: the port has the same
`FieldMetadataType::RichText => &[("blocknote","String"),("markdown","String"),("tiptap","String")]` sub-field
table used for the Create/Update inputs (`query/entry/schema.rs:881-885`), yet no filter-input spec reaches
`__type`, so that row belongs with the filter-input family already tracked as a differ gap, not here. The
object-field row is a publication choice with a data dependency: `composite_filter`-adjacent code does model
`blocknote` (`workspace_migrations/column_defs/composite_types.rs:236` and `:423`,
`workflow/expression/fields.rs:61` lists all three sub-fields), but the port's `RichText` object spec
(`query/entry/graphql.rs:4557-4564`) declares only `markdown` and `tiptap`, and the only RichText columns in
this seeded workspace — `notes.body`, `tasks.body` — return `edges: []`, so there is **no live row proving the
runner returns a `blocknote` value**. Adding `field_entry("blocknote", …)` to the object spec without that
proof would advertise a field that answers null for every record, which is the opposite of parity. Closing it
needs one seeded RichText row plus the read, then the entry plus an `isDeprecated` stamp on the object path.

**Coordinator's ENOSPC window (volume 100% full, ~3.4 GiB free, 13:20Z–13:40Z) checked against this lane's
evidence.** Every cargo leg reported above ran after the window: green `TEST_RC=0` at `14:25:00Z`, red
`RED_RC=101` at `14:25:59Z`, `SERVER_BUILD_RC=0` and the clippy leg ending `CLIPPY_RC=0` at `14:30:00Z`, the
wire legs at `~14:35Z`. The working tree carries no half-reverted edit either — the red leg's revert and
restore both happened inside `14:25:59Z`–`14:26Z`, the restored guard was re-grepped (`model.rs:943` and
`:945`) before the commit, and `git status --short` is empty at the pushed tip. **One committed artifact of
this lane was written inside the window**: `metadata-deprecation-surface-2026-12-03.json`, `measuredAt
2026-12-03T13:38:51Z`. It was therefore re-shot on the current binary (`RESHOOT_RC=0`, disk at
`avail_kb=29576360`) and every derived quantity reconciles against the committed file: pairs 51 = 51, reasons
with text 51 = 51, `ledgerRow` true 47 = 47, `rowsWithoutReferencePair` 0 = 0, ledger `rows` 138 = 138,
`apiDivergences` 129 = 129, `deprecationRows` 47 = 47, and `byKind`
`{argument-deprecated: 1, field-deprecated: 28, input-field-deprecated: 7, root-field-deprecated: 11}` byte-
equal. Only the two provenance stamps differ, as they must: `portGitSha 4a80b5ad → 6185e78a` and
`portServingBinarySha ece5ef2ca8a2 → a1d269ba9f85`. So that artifact is not an environment casualty, and the
#230b counts additionally stand on the outside-window live capture
`rust/parity/deprecation/reference-live-2026-12-03.json`, whose `/metadata` plane sums to the same 51
(`objectFields 30 + rootFields 11 + inputFields 8 + arguments 1 + enumValues 1`, `total: 51`). The fresh
re-shoot was kept in `/tmp` rather than committed, because retro-stamping a committed measurement is exactly
the defect the `CLOBBER_REFUSED` guard exists to prevent.

## #228 — the auth transport repoint: the plane gate is already open, the resolver depth is not (measured 2026-12-03, lane `feature/tz-source-wiring`, main `8cfadf7a`)

No product code changed for this row; the frontend still calls REST `/auth/*`. What landed here is
the capture and the plan, plus a correction to the blocker the row was parked behind.

**The parked blocker no longer holds.** The row was held because "the port's metadata plane refuses 19
auth roots the reference answers anonymously", evidenced by the `== PORT /metadata` block in
`rust/parity/auth-transport/verb-matrix.txt`. Re-measured: `def539ff` is an ancestor of `origin/main`,
and the shipped guard `is_public_metadata_root_field` (`rust/crates/server/src/metadata/api/handlers.rs:1415`,
list at `:1393-1413`) already names 18 anonymous auth roots, so the refusals in that artifact came from
processes that predate it — the `:3000` server (started 06:15 local) and the `:3026` server (binary
`rust/target/debug/nudge-server` from 13:27 local) still answer `Missing authentication token`
(`UNAUTHENTICATED`) for `findWorkspaceFromInviteHash`, `signUp` and `emailPasswordResetLink`, while a
binary from 15:49 local (`:3142`) answers all three anonymously. Same tree, three answers: the artifact
measures deployments, not the branch.

**What is actually open is depth.** `rust/parity/auth-transport/public-root-anonymous-pair.json`
(repro `python3 /tmp/tz228-pair.py`, anonymous on both sides, invalid-by-construction arguments, the
reference never written) pairs 11 roots reference-vs-port. Six of the eleven differ on the error code;
of the five that match, only `checkUserExists` matches on the value too. The reason for the rest is
uniform: the public roots are answered by the stub table
(`handlers.rs:1420 anonymous_stub_answer` → `service.rs:13646 stub_root`, `:13650 stub_root_value`), so
the port returns an all-null shell where the reference runs its resolver and returns either data
(`emailPasswordResetLink {success: true}` against the port's `{success: null}`,
`checkWorkspaceInviteHashIsValid {isValid: false}` against `{isValid: null}`) or its domain error
(`FORBIDDEN` / `Token is invalid`, `BAD_USER_INPUT` / `Workspace does exist`,
`BAD_USER_INPUT` / `Password too weak`). One root is still genuinely gated: `resendEmailVerificationToken`
appears zero times in `handlers.rs`, so the port answers `UNAUTHENTICATED` where the reference answers
`BAD_USER_INPUT` / `EMAIL_VERIFICATION_NOT_REQUIRED`. `signIn` and `getAuthTokensFromLoginToken` already
refuse the same way the reference does for bad credentials, so nothing in this row asks for a stub there.

**Shapes captured for the repoint.** `rust/parity/auth-transport/reference-graphql-auth-shapes.json`
holds `__type(name:"Query")` (162 fields) and `__type(name:"Mutation")` (299 fields) from the live
reference plus every payload object the eight app roots return, with the capture commands and the read
bounds in the artifact itself. `rust/parity/auth-transport/repoint-plan.md` maps each of the eight port
call sites to its reference root and to the upstream client document that fixes the selection set, and
records the two traps the shapes settle: there is no `accessToken` field (the session token is
`tokens.accessOrWorkspaceAgnosticToken.token` or `loginToken.token`), and the sign-up page belongs to
`signUpInWorkspace` (`SignUp {loginToken, workspace{id}}`), not `signUp`
(`AvailableWorkspacesAndAccessTokens`). The 37 `route-extra` rows stay open until the transport moves
and the stub-backed roots answer for real.

## #285 — the viewer zone is the workspace member's, and no Iana zone ever resolved in the browser (measured 2026-12-03, lane `feature/tz-source-wiring`, main `8cfadf7a`)

**The named source.** `currentUser.workspaceMember.timeZone`, read over `/graphql` by the app's own
current-user document: `front-app/src/auth.rs:487` selects `workspaceMember { … timeZone … }`,
`auth.rs:504` hands the payload to `apply_workspace_member_timezone` (`auth.rs:509`), and `auth.rs:514`
calls `front_core::date_format::set_user_timezone`, which stores it in the `USER_TIMEZONE` thread_local
(`date_format.rs:183` on this tree). That is the field the reference resolves its own client from:
`getTimeZoneFromWorkspaceMember.ts:5-11` returns the member value and only falls back to
`detectTimeZone.ts:5` when it is `system` or empty, and `useInitializeFormatPreferences.ts:13-22` writes it
into preference atoms that the UI reads reactively. The port's `set_user_timezone` filters `system` and
empty strings, so the fallback branch is the reference's branch, not a reimplementation of it.

**The wiring was not the failure.** The pre-fix run `/tmp/tz285-dom4/markers.txt` (bundle
`2b19a8071ff21062`, reactivity fix only) recorded what the server answered on each boot —
`SERVER_CURRENT_USER[LAX]={"data":{"currentUser":{…"timeZone":"America/Los_Angeles"}}}` — while the painted
cell under a forced `Asia/Tokyo` browser read `4 days ago`. Three of those four legs were discriminating
(the member band and the browser band differ) and all three painted the browser band.

**Root cause, measured in Chrome rather than reasoned about.** `intl_date_time_format`
(`front-core/src/date_format.rs:33`) constructed the formatter with
`Reflect.construct(Intl.DateTimeFormat, [options])`, i.e. the options object in the *locales* slot. Chrome
ignores that slot, so `formatToParts` yields no `timeZoneName` part at all; with `[undefined, options]` the
same call yields `timeZoneName=GMT-08:00` (`/tmp/tz285-intlcheck.out`, Chrome/158, byte dump
`71 77 84 45 48 56 58 48 48`). `browser::timezone_offset` (`:95`) therefore returned `None` for every
`GridTimezone::Iana`, and `offset_minutes` (`:172` at `8cfadf7a`) fell through to the browser offset. So
#271b's "no production caller" understated the gap: with the caller present the feature still could not
render. `settings.rs:1423` already passed `(locale, options)`, which is why the Settings preview clocks were
never affected and the defect stayed inside `date_format.rs`.

**Two edits, both small.** `date_format.rs:33` pushes `JsValue::UNDEFINED` before the options object.
`record_index.rs:1389` renders the `DATE_TIME` text arm through a closure that reads `AuthState.user`
(`:1393`) so the cell recomputes when the member lands after the first paint, which is the reactive-cell
shape the reference's preference atoms give it. The rendered node is unchanged in shape: every leg reports
tag `span`, empty class, rect `x:1079 y:129 h:16`, width `67.34` px for `5 days ago` and `68.02` px for
`4 days ago`.

**The DOM pair.** Six legs, every `LEG_RC=0`, against a second read-only server (private db `nudge_tz285`,
ports 3155/3156, `NUDGE_FRONTEND_DIST` = this worktree's bundle
`nudge-front-app-4c911957ee5b391d_bg.wasm`, sha256/16 `02c77f98b63d4e3e`, and `dist/index.html` references
exactly that file). Row `Bob Diaz`, column `Creation date`, instant 2026-11-28T16:44:12.635Z. Expected bands
are calendar-day buckets computed in Python with `zoneinfo` at each leg's own `capturedAt`, so the
expectation never comes from the code under test. Artifacts:
`rust/parity/relative-tz/member-zone-dom-pair.json`, the raw dump
`member-zone-dom-pair.markers.txt`, and the six per-leg captures `member-zone-*.json`.

| member `timeZone` (psql read-back) | forced browser zone | band if member wins | band if browser wins | painted cell | footer aggregate |
| --- | --- | --- | --- | --- | --- |
| `America/Los_Angeles` | `Asia/Tokyo` | 5 days ago | 4 days ago | **5 days ago** | `Earliest of Creation date = 5 days ago` |
| `Asia/Tokyo` | `America/Los_Angeles` | 4 days ago | 5 days ago | **4 days ago** | `= 4 days ago` |
| `UTC` | `Asia/Tokyo` | 5 days ago | 4 days ago | **5 days ago** | `= 5 days ago` |
| `system` | `Asia/Tokyo` | fallback → 4 | 4 days ago | **4 days ago** | `= 4 days ago` |
| `system` | `America/Los_Angeles` | fallback → 5 | 5 days ago | **5 days ago** | `= 5 days ago` |
| `system` → `America/Los_Angeles` between boot and capture, one server process | `Asia/Tokyo` | 5 days ago | 4 days ago | **5 days ago** | `= 5 days ago` |

The four discriminating rows settle the precedence question; the two `system` rows settle the fallback and
are the legs with a reference counterpart, agreeing with the shipped
`reference-grid-Asia_Tokyo.json` (`4 days ago`) and `reference-grid-America_Los_Angeles.json`
(`5 days ago`). The last row is the reactivity proof: one server process stays up, the member row moves from
`system` to `America/Los_Angeles`, and the next boot's cell follows the wire answer without a rebuild.
`/tmp/tz285-all11` re-ran the decisive row and the `system` row on a second server (port 3156) and got the
same cells and the same widths (`5 days ago` `67.34`, `4 days ago` `68.02`).

**Gate markers.** Runs `/tmp/tz285-all10` (14:30:32Z–14:34:15Z) and `/tmp/tz285-all11`
(14:38:25Z–14:39:12Z), both after the coordinator cleared the 13:20Z–13:40Z volume-full window:
`FMT_RC=0 diffs=0`; `CLIPPY_WASM_RC[nudge-front-core]=0 checked=1`; `CLIPPY_WASM_RC[nudge-front-app]=0
checked=1`; `CLIPPY_WASM_RC[nudge-front-ui]=0 checked=0` (nothing in that crate changed, so nothing was
re-checked); `CLIPPY_HOST_CORE_RC=0 checked=1`; `CLIPPY_HOST_APP_RC=0 checked=1`; `CORE_TESTS_RC=0` —
`163 passed; 0 failed; 1 ignored`; `APP_TESTS_RC=0` — `474 passed; 0 failed; 1 ignored`; `TRUNK_RC=0`;
`FINAL_WASM_SHA=02c77f98b63d4e3e`. Free space held 28.3–31.5 GiB across both runs. The three wasm32 legs
matter here rather than being ceremony: `intl_date_time_format` sits inside
`#[cfg(target_arch = "wasm32")]`, so host clippy never compiles the function that was broken. No assertion
was edited, weakened or re-pointed, and the census dump test (`dumps_the_port_band_table_for_the_census`,
`date_format.rs:809`) drives fixed `OffsetMinutes` zones, so the #271 census result is unaffected.

**Not claimed.** There is no reference twin for the member-zone-wins branch: the live reference member row
holds `timeZone = system` (`dom-leg.md:94`, `reference-write-audit.json` is SELECT-only evidence), the
reference's persisted member zone is not readable back over GraphQL, and `127.0.0.1:3001` refused
connections for the whole session — manufacturing that twin would need a write to a read-only system, which
the brief forbids. Still open: `format_date` (`:224` on this tree, `:228` at `8cfadf7a`) buckets `DATE`
cells on the UTC `now_millis` date while `formatDateISOStringToRelativeDate.ts:23-45` uses
`Temporal.Now.plainDateISO(timeZone)`; and `core_index.rs:1438`/`:1634` (`Created <label>` on
`/workflow/:coreWorkflowId`, `/agent/:id`) still have no live row on either side (`coreWorkflows totalCount
0`, reference `findManyAgents` → `PERMISSION_DENIED`), so that surface has a code twin and no DOM twin.
`rust/tools/test-workspace.sh` was not run (port 3040 is the batch gate mutex) and no file under
`rust/crates/server` changed.

## The differ carries one REST batch leg, and its row family is renamed (`17a131bb`)

The batch V ledger closes two `rest-batch-route` / `rest-batch-segment-order` rows for #280, and those
rows came from a leg added for exactly this divergence. `feature/rest-dispatch` had already added a
second leg probing the same two spellings, so the instrument held two legs for one divergence — two row
families per hit, and only one of the two could tell a parser defect from an unseeded workspace.
`17a131bb` deletes the older leg and keeps the gated one.

Deleted symbols: `REST_BATCH_ROUTE_PATHS`, `REST_BATCH_ROUTE_SURFACE`, `REST_BATCH_ROUTE_KIND`,
`batch_route_side_line`, `batch_route_message`, `batch_route_axis`, `run_rest_batch_route`,
`batch_route_selftest`, the `run_rest_batch_route` call site and its
`rest batch-route comparisons` log line, the `restBatchRoute` artifact key, the `--batch-route-selftest`
dispatch branch, and the `rest_batch` entry in `ANCHORS.update({...})` (182 lines). Kept: `BATCH_LEGS`
(prefix / suffix / control), `batch_signal`, `batch_leg_verdicts`, `batch_anchor`, `run_rest_batch`,
the `restBatch` artifact key, surface `rest-batch`, kind `batch-route-order`, and the four scenario
assertions inside `--route-selftest`.

**What the next re-measure must be read as.** The kept leg answers a different surface/kind pair, so the
`rest-batch-route` / `rest-batch-segment-order` family leaves the ledger with no row replacing it — that
is closure plus a rename, not a lost divergence: #280's product half landed in `a8b01ed1` and both
spellings now agree on both sides, which is what `rust/parity/rest-dispatch/SUMMARY.json` measured
(reference `GET /rest/batch/companies` 200 list, `GET /rest/companies/batch` 400 `'batch' is not a valid
UUID`; port now the same). Net expectation: two rows down, zero added.

**Proof without a server**, because the batch reseed owns the shared measure ports: `PYCOMPILE_RC=0`,
`ROUTE_SELFTEST_RC=0`, `FIDELITY_SELFTEST_RC=0` before the merge (`/tmp/rd/differ-swap-real.log`) and
again on the merged tree (`MERGED_PYCOMPILE_RC=0`, `MERGED_ROUTE_SELFTEST_RC=0`,
`MERGED_FIDELITY_SELFTEST_RC=0`, `/tmp/rd/selftest-postmerge.log`, `/tmp/rd/fidelity-postmerge.log`).
`--route-selftest` prints nothing on success — it logs `FAIL` lines and a count only when the list is
non-empty — so the silence is the instrument's own contract, not a skipped leg. Non-vacuity is measured
by degrading the classifier on a scratch copy (`/tmp/rd/mut.py`, `RESTORED_IDENTICAL=True` after the
three runs): a status-only `batch_signal` gives `MUT=status-only rc=1` with the prefix-refusal-text,
suffix-identifier-message and same-status-equality assertions among the failures; dropping the control
gate gives `MUT=no-control-gate rc=1` with "a diverging control leg still let batch rows out"; removing
the leg gives `MUT=no-leg rc=1` with "the batch leg does not see the measured #280 inversion". Those
mutants also report the collector's catch-all/alias failures and an unresolved batch anchor, because the
copy runs outside the source tree and its relative scan finds no Rust inputs — the batch-named failures
are the decision-bearing ones. `BATCH_ROUTE_SELFTEST_RC(before deletion)=0` was read before the flag was
removed (`/tmp/rd/pre-swap-check.log`); the flag no longer exists, so invoking it now falls through to a
full live run against the shared ports, which is why it is not part of any gate from here on.

## The batch leg's owner flipped back to main, so the rename above is superseded (a84d63b7)

That section deleted main's leg and published mine. The integrator's batch U message reverses the
decision: main's leg (`e9982f7e` plus the `100d9de3` error-body read) is the one the published ledger's
`rest-batch-route` rows were measured against, so this branch now carries main's file byte for byte
(`diff_vs_main=0` on `rust/tools/api-surface-diff.py`, commit `a84d63b7`). Merging first: `git merge
origin/main` gave `MERGE_RC=0` with no conflicted files, +4,655/−13 across 10 files, merge commit
`daf7a0e5` (`/tmp/rd/merge-X.log`). The requested `git merge 5b013384` was a
no-op here - `5b013384_already_in_HEAD=yes`, because this branch's earlier merge `3ffbc668` of
`5f802c1a` already carried batch U - so the merge took the then-current `origin/main` `8cfadf7a`
instead.

The capability comparison was made before dropping my copies, as required. Main's leg already holds the
decision-bearing parts: the plain-object control gates row emission through
`batch_route_rows(results, control_axis)` (`api-surface-diff.py:5037-5043`, `usable: control_axis is
None`), the same-status refusal is separated by reading the body in `batch_route_axis` →
`batch_route_message` (`:5030-5033`), a 200-vs-200 row difference stays silent because a batched read is
a data comparison, and the control is pinned out of the batched path list so it cannot re-probe an order
it holds constant. Mine added nothing to those rules; the two deltas were cosmetic - my legs carried
`?limit=1` (a smaller read) and my artifact carried `rowsEmitted`/`reason` while the log line names
`rowsEmitted`. Consequence for the ledger: the row family stays `rest-batch-route` /
`rest-batch-segment-order` (`REST_BATCH_ROUTE_SURFACE`/`REST_BATCH_ROUTE_KIND`, `:4988-4989`), so the
batch V "ADDED 2, CLOSED 0" reading keeps its original explanation and the "closure plus rename" wording
in the section above does not describe the shipped instrument.

Both selftests run on the merged tree with the restored leg
(`/tmp/rd/selftests-main-leg.log`): `ROUTE_SELFTEST_RC=0`, `BATCH_ROUTE_SELFTEST_RC=0`. The
`--batch-route-selftest` success path prints its one summary line naming the pins and the anchor
(`rust/crates/server/src/query/entry/rest.rs:1656`), so that line plus the rc is the positive marker.
Non-vacuity of the CONTROL leg is measured by degrading main's classifier on a scratch copy and restoring
afterwards (`/tmp/rd/mut-main-batch.sh`, `/tmp/rd/batch-route-selftest-mutants-main.log`,
`RESTORED_IDENTICAL=True`, `RESTORED_batch_route_selftest_rc=0`, `RESTORED_route_selftest_rc=0`):
removing the control gate (`if control_axis:` neutered) gives `M1_rc=1` with "a diverging plain-object
control still let batch rows out, so an unseeded or unauthenticated workspace would read as a parser
defect"; making the classifier status-only (`if ref["status"] >= 400:` neutered) gives `M2_rc=1` with
"two http 400 refusals saying different things produced no axis"; replacing the second batched order with
a plain path gives `M4_rc=1` with both "batch route sample lost one of the two orders" and "the
plain-object control re-probes an order it holds constant". Two mutants stay green and are recorded as
the selftest's boundaries rather than as passes: `M3_rc=0` (pointing `REST_BATCH_ROUTE_CONTROL` at
`/rest/people`) because the fixture only pins that the control is not one of the batched orders, not that
it names a route the seeded workspace can serve; `M5_rc=0` (the call site at `:3700` replaced by an
empty result of the same shape) because `batch_route_selftest` is fixture-only and returns before any
probe, so live wiring is evidenced by the call site, the log line at `:3702` and the `restBatchRoute`
artifact key at `:3849` - not by that selftest.

The two evidence directories the batch W exclusion named are tracked:
`git ls-files rust/parity/rest-dispatch rust/parity/routes-framing-281 | wc -l` = 281. Only
`rust/parity/user-workspace-decode-254/` remains untracked, pending the #254 run.

The first gate leg on the merged tip read `TEST_RC=101` with `test_result_lines=1`, and the log names
three failures rather than a compile error:
`query::entry::rest::db_tests::rest_group_by_rejects_unreadable_dimensions_and_aggregates_before_sql`
(`rest.rs:2721`), `rest_group_by_request_mirrors_the_upstream_parameter_surface` (`:2828`) and
`rest_group_by_samples_ranked_records_and_defaults_to_fifty_groups` (`:2963`), each panicking with
"rest database tests require the isolated workspace test database: NotPresent". That is this gate's
missing env, not a product red: the tests read `NUDGE_TEST_DATABASE_URL` and refuse to invent a workspace
without it. The gate script now builds the same isolation the canonical harness builds - `createdb`
against `postgres://postgres:postgres@127.0.0.1:5444/postgres`, a `redis-server` on a free port from
6385 up, metadata redis on `:6380/15`, plus `NUDGE_REQUIRE_REDIS_TESTS=1` and `--test-threads=1` - and
still never binds port 3040 or runs `rust/tools/test-workspace.sh` (`/tmp/rd/gate-db.sh`).

## #287: a dispatch answer only clears when it matches the reference (54bd584d)

The defect was measured on the published seeded artifact this branch now carries
(`rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json`): `rest.dispatchCoveredMissing`
held 32 paths, 30 of them `staticDispatcher` entries from the `/rest/metadata` entity list and 2 answered
by a live handler - `/rest/ai/generate-text` at `400 {"statusCode":400,"error":"BadRequestException",
"messages":["'generate-text' is not a valid UUID"]}` and `/rest/dashboards/{}/duplicate` at `400` with a
`Query path '/rest/dashboards/…'` refusal - while the whole artifact carried exactly one `route-missing`
row. The bucket asked the port alone whether something answered, so a path the record dispatcher
swallowed was indistinguishable from a path the port implements. The artifact also stored no reference
half for those paths, which is why the false clear could not be seen after the fact.

The rule now lives in four pieces. `envelope_shape` (`api-surface-diff.py:4665`) walks a body head with a
container stack so it reports the top-level keys only - a brace inside a string value moves nothing, and
an unterminated root is reported as partial rather than guessed. `dispatch_clear_verdict` (`:4712`)
requires the same status class, an identical code for an error pair, and equal visible top-level key sets;
it returns `(clears, axis, detail)` with `refShape`/`portShape`/`refHttp`/`portHttp`/`refPartial`/
`portPartial` so the artifact carries both halves of the comparison, not just the port's.
`dispatch_clear_control` (`:4754`) probes the untouched sibling `/rest/companies` the same way, and
`dispatch_clear_outcome` (`:4766`) is the two-input truth table the loop applies at `:4869`: a path
reaches `dispatchCoveredMissing` (`:4910`) only when its own answer matched and the control matched,
otherwise it falls through to the existing `route-missing` row with the axis quoted in the port-side
text, and the same record lands in the new `dispatchGapMissing` bucket (`:4911`). The ledger reads all
three back (`:1659-1660`, `dispatchControl`) and the old "they are counted here instead of being reported
as gaps" sentence is gone: the clearing rule and the control's state are now stated in the markdown, plus
a bullet naming the re-opened paths.

Truncation decided the shape of that rule and it was found from the artifact, not assumed. The probes
read 200 and 240 bytes (`get` at `:114`, `http_probe` at `:128`) while that same run recorded the
`/rest/companies` control at 1,917 bytes on the reference and 1,864 on the port - both sides truncate,
and both still open with `{"data":{"companies":[`. An earlier cut of the rule vetoed any partial head,
which would have voided the control and turned all 32 cleared paths into rows on a fixture artefact. So a
2xx pair may clear on its visible keys with `refPartial`/`portPartial` recorded, and an error pair may not:
error bodies are small enough that a refusal truncated before its root closes is not evidence of the same
refusal (`:4748-4751`).

`python3 rust/tools/api-surface-diff.py --dispatch-clear-selftest` is server-free and green
(`DISPATCH_CLEAR_SELFTEST_RC=0`, `PYCOMPILE_RC=0`, `/tmp/rd/dispatch-clear-selftest.log`): 7 unmatched
pairs must stay rows - the measured `/rest/ai/generate-text` pair, a same-400 `message`-vs-`messages`
envelope delta, a 404-vs-400 pair, an html-vs-json pair, a 200 pair whose closed side carries a key the
other head never reaches, and a truncated error head - and 5 pairs must clear, including the verbatim
control heads from the published artifact and a 201-vs-200 success pair. `--route-selftest`,
`--batch-route-selftest` and `--differ-fidelity-selftest` stay `RC=0` on the same file. Non-vacuity is
eight mutants, each restored before the next (`/tmp/rd/mut-287.sh`,
`/tmp/rd/dispatch-clear-mutants.log`, `RESTORED_IDENTICAL=True`, all four selftests back to 0): removing
every guard (the pre-#287 behaviour) gives `M1_rc=1` with 15 failures; ignoring the key-set comparison
gives `M2_rc=1`; replacing the truth table's conjunction with `True` gives `M3_rc=1` on all three
non-`(True, True)` rows; demanding an exact status even for successes gives `M4_rc=1` including "a success
pair one step apart in code failed to clear"; deleting the gap bullet gives `M5_rc=1`; dropping
`dispatch_control_note` from the ledger text gives `M5b_rc=1`; counting nested keys as top-level gives
`M6_rc=1`; allowing a truncated error head to clear gives `M7_rc=1`; and letting 404 and 400 agree gives
`M8_rc=1`. The boundary that remains: `dispatch_clear_control` performs live GETs, so the selftest pins
the control *pair* as a fixture and the truth table, not the probe itself - the wiring is evidenced at
`:4805` and in the artifact key.

The live consequence is not measured yet. The reference is not running (`/usr/sbin/lsof -nP -iTCP:3001
-sTCP:LISTEN` returned nothing at 2026-12-03T13:52:06Z), and the seeded runner's ports belong to the
integrator, so the expectation is recorded instead: on the next re-measure `dispatchCoveredMissing`
should drop by at least the two handler-answered paths if their reference answers differ, and
`/rest/ai/generate-text` should reappear as a `route-missing` row whose port text names the #251
last-segment cause. The `/rest/ai/*` family still rides #215. No Rust file changed in `54bd584d`, so the
gate stamped above (`FMT_RC=0`, `CLIPPY_RC=0`, `TEST_RC=0`, "test result: ok. 215 passed; 0 failed; 0
ignored; 0 measured; 2341 filtered out") still describes this tree; the next Rust change re-runs it.

## #253: the collector read one enum, so it invented `/file` and lost the route behind it (090a451b, 81285126)

The row said the port lacks a reference route. Both published seeded artifacts carry it:
`missing-route:/file`, reference side "reference declares /file
(src/engine/core-modules/file/controllers/file.controller.ts, http 404 on the reference)", port side "port
answers http 404 via cannot-route". The reference's own answer is the framework's refusal, which is what a
path with no handler at all looks like, so the claim was never about the port. Upstream
`file.controller.ts:195` declares ``@Get(`${ApiPath.File}/${FileFolder.RecordExport}/:id`)`` — two enums.
`upstream_api_paths` loaded only `ApiPath.ts`, so the template lost its second half, and the caller's
bare-reference fallback then handed back the first constant alone as if it were the whole path.

The resolver now reads every string enum member under `twenty-shared/src/types` (`:5743`), keys them
qualified and bare, and withdraws a bare name two files claim rather than guessing — 51 of the 52 real
collisions are withdrawn, while `ApiPath` keeps its bare spelling because the fallback looks names up that
way (`AdminPanel` is the one colliding member that stays). Lookups are qualified-first (`:5781`). The
fallback runs only for an argument that *is* a lone reference (`:5735`, gates at `:5826` and `:5860`), and
an argument that still cannot be resolved contributes no path and is recorded in `REF_SCAN_UNRESOLVED`
(`:5738`) → `summary["referenceUnresolvedDecoratorPaths"]` (`:5015`). Measured against the real upstream
tree: the harvest holds 101 distinct paths before and after, `REMOVED=["/file"]`,
`ADDED=["/file/record-export/{}"]`, `referenceUnresolvedDecoratorPaths` empty. The port declares
`/file-upload/{}` and `/file/{}/ {}` only, and answers the recovered path through the folder branch at
`rust/crates/server/src/file/mod.rs:170`, so the live verdict on it belongs to the #287 rule, not to this
commit.

The second half is the guard that would have caught the phantom on its own: a harvested reference path
whose live answer is the framework's `Cannot GET` or the SPA shell is filed as `reference-scan-miss`
(`:4960`) with the note `measurement gap:`, in `summary["referenceScanMisses"]` (`:5014`) and a ledger
bullet (`:1975`) that names the collector at an anchor resolved at import time from `collect_reference_routes.__code__.co_firstlineno`
(`REF_SCAN_ANCHOR`, `:5946`; it currently reads `rust/tools/api-surface-diff.py:5885`, the collector's own
`def` line), so the anchor cannot rot. The classifier
keeps the refusal apart from a real handler's 404: `{"message":"Cannot GET /file"}` reads
`(False, "cannot-route")` while `{"message":"Export not found."}` reads `(True, "handler http 404")`, so
the rule can fire without turning every not-found into an instrument defect.

`ROUTE_SELFTEST_RC=0` (`/tmp/rd/route-selftest-253c.log`) and the siblings stay green:
`--dispatch-clear-selftest`, `--batch-route-selftest`, `--enum-selftest`, `--deprecation-selftest` all RC=0.
`--fidelity-selftest` is RC=1 on this tree *and* on `HEAD:rust/tools/api-surface-diff.py`
(`/tmp/rd/fidelity-head.log`) for the same reason — it fetches reference `/metadata` introspection and
aborts at `reference/metadata: introspection failed http 0`, so it is blocked by the environment, not by
these edits. `--route-selftest` carries the #253 pins (`:2149`), including a vacuity guard that fails
loudly when `upstream_api_paths` or `collect_reference_routes` returns nothing. Mutant evidence, each from
`/tmp/rd/mut-253.log` and `/tmp/rd/mut-253b.log` with the file restored from a pristine copy
(`RESTORED_IDENTICAL=1`, finals 0): an ungated bare-reference fallback gives `M1_RC=1`
(`unresolvable-template-contributes-nothing`, `unresolvable-verb-path-recorded`); an `ApiPath`-only loader
gives `M2_RC=1` (`enum-qualified-second-file`, `two-enum-template-not-truncated: got [] want
['file/record-export/:id']`, `record-export-harvested`, `reference-decorators-all-resolved`); letting a
collision withdraw `ApiPath`'s own spelling gives `M3_RC=1` (`enum-api-path-keeps-bare-spelling`); not
recording an unresolvable decorator gives `M4_RC=1` (`unresolvable-verb-path-recorded`); and the full
pre-#253 state — both halves together, which is what the published row was built from — gives `M6_RC=1`
including `phantom-base-absent: got True want False` and `two-enum-template-not-truncated: got ['file']`.
For the scan-miss rule: deleting the branch gives `M7_RC=1` (four wiring fragments reported missing),
renaming the artifact key in the writer gives `M8_RC=1` (`the REST leg files referenceScanMisses 0 time(s)`),
dropping the ledger bullet gives `M9_RC=1` (bullet absent and anchor unnamed), and narrowing the trigger to
`cannot-route` alone gives `M10_RC=1`. Two boundaries stay open: `M5_RC=0`, because no upstream enum member
is double-quoted, so the quote widening is not observable from this tree; and `decorator_bases`' `where=short`
has no mutant of its own — the real tree yields no unresolved controller base, so only the synthetic
`unresolvable-controller-base-recorded` case pins that record path.

Nothing here was measured on the wire: at 2026-12-03T14:04:25Z `/usr/sbin/lsof -nP` shows no listener on
3001, 3021 or 3027. The expectation for the next re-measure is `missing-route:/file` gone (a phantom closed,
not port surface gained), `/file/record-export/{}` present as either a `dispatchCoveredMissing` entry or a
`route-missing` row carrying a #287 `gapAxis`, and `referenceScanMisses` reading "none on this run" — a
non-empty bucket there means the resolver still invents paths. No Rust file changed in `090a451b` or
`81285126`, so the gate stamped on `a84d63b7` (`FMT_RC=0`, `CLIPPY_RC=0`, `TEST_RC=0`, "test result: ok. 215
passed; 0 failed; 0 ignored; 0 measured; 2341 filtered out") still describes this tree.

## #281 closes on the live router, and the routes leg builds the router once per test (measured 2026-12-03T14:25:03Z–14:37:36Z, lane `feature/rest-dispatch`, base tip `11ae90cb`)

The battery is `rust/parity/rest-dispatch/gate-2026-12-03/flip-281-batchX2.log`. It replicates the
canonical harness env inside its own wrapper — `CREATEDB_RC=0 DB=nudge_lane_rd2_82352`,
`DB_REACHABLE=1`, `REDIS_MAIN=PONG`, `REDIS_META=PONG`, `NUDGE_TEST_DATABASE_URL`, `TEST_REDIS_URL`,
`TEST_METADATA_REDIS_URL` — and never binds 3040. Disk moved from `avail_KiB=8868560` at start to
`avail_KiB=35019928` at 14:27:52Z once the coordinator's orphaned target was removed, so every leg
below ran on the usable volume, not the 100%-full one.

- `BASELINE_RC=0` over `-- routes::` ("test result: ok. 181 passed; 0 failed", `BASELINE_ELAPSED_S=169`,
  `BASELINE_SLOW_WARN=0`) with the neutral sibling leg `BASELINE_CONTROL_RC=0` over
  `-- query::entry::rest::` (34 passed).
- `FLIP_A_APPLIED=pre-fix router plus pre-fix tag layer, flattened tests` → `RED_A_RC=101`,
  `RED_A_RESULT="test result: FAILED. 175 passed; 5 failed"`, `RED_A_COULD_NOT_COMPILE=0`,
  `RED_A_ERROR_CODE_LINES=0`, `RED_A_PANIC_LINES=5`, and the leg names its five failures:
  `routes::json_etag::tests::a_linkset_leg_with_a_charset_parameter_carries_the_weak_tag`,
  `routes::json_etag::tests::an_html_leg_with_a_charset_parameter_carries_the_weak_tag`,
  `routes::tests::a_live_preflight_leg_carries_no_method_declaration`,
  `routes::tests::a_method_mismatch_on_a_live_route_answers_the_not_found_envelope`,
  `routes::tests::a_write_method_outside_the_graphql_plane_answers_the_not_found_envelope`.
  The sibling stayed green under the same flip: `RED_A_CONTROL_RC=0`.
- `RESTORE_RC[A]=0 mod_matches_head=yes etag_matches_head=yes` → `GREEN_A_RC=0` (181 passed).
- `FLIP_B_APPLIED=framing trio outside planes` → `RED_B_RC=101` naming exactly one test,
  `routes::tests::a_head_leg_on_a_registered_route_keeps_the_tag_of_its_get_body`, with
  `RED_B_CONTROL_RC=0`; restore → `GREEN_B_RC=0` (181 passed).
- The combined leg the coordinator asked for: `TEST_COMBINED_RC=0` over `-- routes:: query::entry::rest::`
  ("test result: ok. 215 passed; 0 failed; 2341 filtered out", 99.27s, `TEST_COMBINED_SLOW_WARN=0`),
  `FMT_CHECK_RC=0`, `FINAL_DIRTY_LINES=2` (the router and the differ), `DROPDB_RC=0`.

The slow-leg fix is in `rust/crates/server/src/routes/mod.rs`: `live_leg` now takes `&Router` and each
of the five live tests calls `live_app()` once (`MOD_LIVE_APP_BUILDS=5`), so a case loop no longer
rebuilds the production router per request. No assertion changed — the same five body/etag/allow
pins run, and `SLOW_WARN=0` on both the baseline and the combined leg is what the change buys. The
fixtures used for the flips were regenerated from `/tmp/rd/flatten.patch` so the red legs test the
pre-fix product code against the post-fix tests rather than a drifted copy.

## The framing leg now gates itself, and the gate's own pins are gated (same run, `rust/tools/api-surface-diff.py`)

`run_rest_framing` used to certify its own verdict: it emitted a `rest-framing` row for every
divergence it observed with nothing checking that the two sides were compared over the same fixture.
The leg now defers emission (`pending`) until `framing_fixture_control` has read the two pins it
always probes — `GET /healthz` and `GET /totally-made-up-xyz` — and any divergence there turns every
framing row of the run into `measurement gap: the framing fixture control diverged (...)`
(`rowsReleased`/`rowsVoided` in `summary.restFraming`, and the ledger sentence at
`render_ledger`'s framing paragraph). The pins were chosen because the published measure shows both
clean on both sides, while `POST /healthz` and `OPTIONS /healthz` are genuine findings the leg must
keep.

Mutant battery `rust/parity/rest-dispatch/gate-2026-12-03/mut-framing-ctrl.log`: M1 (control
hardcoded usable) RC=1, M2 (`note=row_note` → `None`) RC=1, M3 (a row emitted inside the probe loop)
RC=1, M4 (ledger stops reporting the control) RC=1, M5 (empty pin list) RC=1; after restore
`RESTORED_IDENTICAL=1`, `FINAL_FIDELITY_SELFTEST_RC=0`, `FINAL_ROUTE_SELFTEST_RC=0`,
`FINAL_BATCH_ROUTE_SELFTEST_RC=0`, `FINAL_DISPATCH_CLEAR_SELFTEST_RC=0`.

Two disclosures about how that battery was run. The first pass used `--route-selftest`, which returns
at `main`'s flag dispatch (`api-surface-diff.py:3387`) and never reaches `fidelity_selftest`
(`:2255`) where these pins live — all five mutants read RC=0, which was a measurement of the wrong
function, not a vacuous gate (`gate-2026-12-03/mut-framing-ctrl-wrongflag.log`). Re-running against
`--differ-fidelity-selftest` is the table above. Second, the pre-existing pin that was supposed to
prove the summary reaches the artifact read
`if 'summary["restFraming"]' not in differ_src` — the searched literal sits inside the check's own
source, so that pin can never fail. It now matches the write site with a whitespace-tolerant regex
(`"restFraming":\s*framing_leg`), and the coercion pins below were written the same way to avoid
inheriting the defect.

## #294: the coercion leg probes the payloads, and the tracked float answer is not attributable (`graphql-coercion`)

The differ carried no coercion leg at all (`grep -n -i 'coercion' rust/tools/api-surface-diff.py`
returned nothing before this change), so nothing in the published ledger answered what the reference
does for `people(first: 2.5)`. The new
`run_graphql_coercion` posts a fixed case list at both core endpoints — `float-at-first`
(`first:2.5`), `literal-list-at-first` (`first:[1,2]`), `list-at-offset` (`offset:[1,2], first:1`) —
plus two harness controls (`control-null-at-first`, `control-valid-first`), compares
status/`extensions.code`/`subCode`/message/`data`-key presence (`COERCION_SHAPE_KEYS`), and emits a
row per divergence only when the controls agree. When a responder is unreachable it falls back to the
newest tracked two-sided capture and stamps `source=tracked-capture:<file>@<sha>`; when neither a
live pair nor a capture exists it files a `coercion:unmeasured` gap row, so the leg cannot go quiet.
Anchors resolve through `text_line`, so a moved shape-check literal yields `...graphql.rs:0` and the
pin refuses it rather than publishing a stale citation: `float-at-int` cites the `is_number` arm
(`rust/crates/server/src/query/entry/graphql.rs:1614`), the list family cites
`fn validate_connection_arguments` (`:1608`).

What the tracked captures already say, measured over their own payloads
(`rust/parity/core-introspection/var-coercion-2026-12-03-{before,after}.json`, port shas `da9d5494`
at 12:14:18Z and `8f10f267` at 12:42:51Z): 26 legs, **21 divergent before, 3 divergent after**, i.e.
the shape family closes but three residuals remain — `float-at-first`, `list-at-string-bang-in-file-folder`,
`string-var-at-composite-name-position`. The float residual is the interesting one: the reference answers
HTTP 200 `BAD_USER_INPUT` with `invalid input syntax for type bigint: "2.5"` (the value reaches SQL and
Postgres rejects it) while the port returns rows, because `validate_connection_arguments` accepts any
`is_number()`, including a fraction. **Those files cannot carry the #294 claim as filed**: the leg named
`float-at-first` stores the query `people(first:1.5)` in both captures while its reference answer quotes
`"2.5"`, so the payload and the answer do not belong to the same request. `coercion_payload_consistency`
is in the instrument precisely to refuse that pairing — it reports the offender and turns its row into a
`measurement gap`, which is why no coercion closure is claimed from these artifacts.

Live re-capture is blocked, not skipped: a `curl -X POST` against
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/graphql/metadata` returned `REF_HTTP=000` during this
battery window (14:25:03Z–14:37:36Z) and `lsof -nP -iTCP` showed no listener on 3021 or 3027, so
neither side of the pair is reachable from this tree. The
leg is therefore exercised against the tracked capture, and its selftest pins (`gate-2026-12-03/coercion-selftest-2.log`,
`FIDELITY_RC=0`) plus the mutant battery (`gate-2026-12-03/mut-coercion.log`, `mut-coercion-r2.log`:
C1 control hardcoded usable RC=1 with 3 coercion-named failures, C2 float payload dropped RC=1,
C3 list payloads dropped RC=1, C4 unreachable made silent RC=1, C5 status-only comparator RC=1,
C6 summary not archived RC=1, C7 anchor literal moved RC=1, C8 renderer silenced RC=1) are what
currently stands behind it. The count change for the published ledger cannot be stamped until a
seeded run reaches both cores; the expectation for that run is `summary.graphqlCoercion.source=live`
and `payloadMismatch=[]`.

## What #281 actually moves in the published ledger (measured against `api-surface-diff-2026-12-03-dcaf4d79-seeded.json`, 138 rows)

The attribution below reads the artifact's own `restFraming.divergentDetails` rather than the row
notes, because the notes collapse four different causes into one `framing` kind. The 12 `framing` rows
split 3/3/4/2:

- **`method-dispatch` — 3 rows close.** `POST /auth/apps/authorize`, `POST /healthz`,
  `GET /oauth/introspect`, each carrying all three axes at once: `status ref=404 port=405`,
  `content-type ref='application/json; charset=utf-8' port=None`, and `port-only=['allow']`. Those are
  the three assertions of `routes::tests::a_method_mismatch_on_a_live_route_answers_the_not_found_envelope`
  (`rust/crates/server/src/routes/mod.rs:265`), which is red under flip A and green on the tip.
- **`caching-header` — 3 rows close.** `GET /.well-known/api-catalog`, `GET /emailing/unsubscribe`,
  `POST /emailing/unsubscribe`, each diverging only by `header names ref-only=['etag']`. The two
  `routes::json_etag::tests::*_with_a_charset_parameter_carries_the_weak_tag` legs that name the html
  and linkset media types are in `RED_A_FAILED_NAMES`, so the +108-line `json_etag.rs` delta is what
  those rows are waiting on.
- **`header-set` — 3 of 4 close.** `OPTIONS /auth/apps/authorize`, `OPTIONS /healthz`,
  `OPTIONS /oauth/introspect` diverge solely by `port-only=['allow']`, which the guard removes. The
  fourth, `GET /graphql`, is the reverse: `ref-only=['allow']` — the reference declares a method set
  the port does not emit on a 200. Nothing in this branch adds it, so that row stays open and needs a
  route-level decision (it is a `routes/**` change, so this lane can take it, but it is not part of
  #281's scope as filed).
- **`empty-body-acceptance` — 2 rows stay open.** `POST /graphql` and `POST /metadata` read
  `status ref=400 port=200`: the reference rejects an empty JSON body at parse time. That is
  entry-layer behaviour in `query/entry/graphql.rs` and `metadata/api/**`, both outside this lane.
- **`missing-route:/file` — 1 row closes on measure.** The collector fix is already landed
  (`090a451b`, `81285126`); the artifact predates a re-measure, and `referenceScanMisses` already reads
  empty in it.

So the framing family contributes **9, not 12**, and this lane's ledger delta is **−10 rows**
(9 framing + 1 route-missing), not −13. Two further counts a fold cannot see from this artifact:

- `54bd584d` (a dispatch path clears only when the reference answers the same way) is **not an ancestor
  of the artifact's build sha `dcaf4d79`** — `git merge-base --is-ancestor` reads false. In the published
  run `/rest/ai/generate-text` sits in `dispatchCoveredMissing` and produces no row; once the rule
  executes against a live reference it becomes a `route-missing` row if the reference diverges, so the
  expectation is **+1**, not a closure.
- `rust/crates/server/src/routes/json_charset.rs` differs from `origin/main` by one visibility line
  (`git diff --stat` → 1 file, 2 lines), so #297's three `metadata/error` `error-contentType` rows
  (`ref=application/json` vs `port=application/json; charset=utf-8`, all anchored at
  `metadata/api.rs:949`) stay open on this branch.

## Fold gate on `acb0f8d6` (log: `rust/parity/rest-dispatch/gate-2026-12-03/gate-rd-fold.log`)

`START=2026-12-03T14:40:29Z TIP=acb0f8d6`, env replicated (`CREATEDB_RC=0 DB=nudge_gate_rd_98875`,
`DB_REACHABLE=1`, `REDIS_MAIN=PONG`, `REDIS_META=PONG`), port 3040 never bound:
`FMT_RC=0` (0 output lines), `CLIPPY_RC=0` with `CLIPPY_CHECKING_SERVER=1` over 98 Checking lines and
`CLIPPY_ERROR_TAGS=0`/`CLIPPY_WARNING_LINES=0`, `TEST_RC=0` over `-- routes:: query::entry::rest::`
("test result: ok. 215 passed; 0 failed; 2341 filtered out", `TEST_ELAPSED_S=108`,
`TEST_SLOW_WARN=0`), and the three wasm32 legs each proving they compiled the crate they name —
`WASM_CLIPPY_RC[nudge-front-core --lib]=0` (`WASM_CHECKING=1`, 30 Checking lines),
`WASM_CLIPPY_RC[nudge-front-ui --lib]=0` (`1`, 82), `WASM_CLIPPY_RC[nudge-front-app --bins]=0`
(`1`, 23), all with 0 error and 0 warning lines. Teardown: `DROPDB_RC=0`, `FINAL_DIRTY_LINES=0`,
`GATE_DONE=2026-12-03T14:44:58Z`. Fold cleanliness re-measured against the live remote afterwards:
`origin/main 8cfadf7a` × `acb0f8d6` → `git merge-tree --write-tree` rc=0, one line of output (the tree
oid), zero conflict entries; 316 files changed, +19,481/−72.

## App-behavior command-menu DOM pair re-run and folded (`c3d95a41`, zero Rust)

`feature/app-behavior-captures` carried one commit re-running the two-sided command-menu popover
capture with the instrument that no longer pins the panel at `(0,0)`. The fold landed 129 files
(+252,552/−203,711) and `staged_rs=0` was measured on the staged set before committing, so the
merge touches no Rust and rides the batch X verdict on `babc01ee` rather than needing its own
gate leg. It conflicted on 75 paths; `outside_artifacts=0` confirmed all 75 sat under
`rust/parity/app-behavior-2/`, and each resolved to the lane's side because that run is the later
pair. The superseded pre-fix artifacts are not silently replaced: the crashed and blocked runs
remain tracked beside the accepted set in `command-menu/_raw/blocked-first-attempt/` and
`command-menu/_recap-tool-port-run/`.

Two things this fold does not settle. First, it is a DOM/pixel pair and must not be read as the
`root-field position locations` capture named in the #249 residual above — those are wire-level
error locations on `/metadata`, and that half still has no fresh two-sided run. Second, #216(c)
focus timing and #216(d) side-panel mode remain open rows: the `ref-*` halves of this set were
taken while `:3001` answered, and as of 2026-12-04T00:21Z `curl http://127.0.0.1:3001/healthz`
returns rc=7 with no body file written and the Docker socket not replying, so neither those rows
nor the batch X ledger re-measure can be re-derived until the reference is back up.

## #271 (full write-up) — the two-sided DOM leg, the retired blocked-capture note and the reference write audit (measured 2026-12-03, lane `feature/relative-tz`, base `7e378b07`)

The condensed numbers from this leg are already carried in the `#271` bullet and in `## #271 — the label path now reproduces the reference band table` above; this is the write-up that stayed on `feature/relative-tz` when only `rust/parity/relative-tz/**` was folded. Read it with two corrections: the band groups (a)-(d) it cites were the pre-rewrite census and are closed by `3e3a545a` (census `labelDivergent 0`, `fieldDivergent 0` over 259 label rows and 74 field rows x 4 zones), and the `#271b` ceiling it describes is closed by `## #285`.

At the branch base `7e378b07` the open row ended with "Still unmeasured, and needed before either
path can be called closed: a live cell-text pair from both sides within a day of local midnight, and
a DOM pair (the lane's `rust/parity/relative-tz/browser-capture-blocked.md` records why its CDP
capture produced no pixels)". Both halves of that sentence are stale here: the pair below is the
measurement, and `browser-capture-blocked.md` no longer exists in the tree.

**The pair.** Eight captures of the People record-index `Creation date` cell, four viewer zones on
each side, one shared instant `createdAt = 2026-11-28T16:44:12.635Z` held as exactly one row on each
side (`grid-row-identity.json`: reference `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed`, port
`8136c07b-d9fe-4972-ba5e-a44ae47ae287`, `totalCount = 1` each):

| zone override | port | reference | agree |
| --- | --- | --- | --- |
| UTC | `5 days ago` | `5 days ago` | yes |
| Asia/Tokyo | `4 days ago` | `4 days ago` | yes |
| Asia/Ho_Chi_Minh (resolves as Asia/Saigon) | `5 days ago` | `5 days ago` | yes |
| America/Los_Angeles | `5 days ago` | `5 days ago` | yes |

`PORT_{UTC,Asia_Tokyo,Asia_Ho_Chi_Minh,America_Los_Angeles}_RC=0` in `/tmp/reltz/port-*.log`,
`REF_{same four}_RC=0` in `/tmp/reltz/ref-*.log`; the two legs are ~2 minutes apart (elapsed
`4d19h25m` port, `4d19h26-27m` reference). Asia/Tokyo is the case the row asks for: the target sits
at 01:44 local, so a plain elapsed bucket gives `5 days ago` while both sides shorten to
`4 days ago` on the viewer zone's calendar day
(`formatDateISOStringToRelativeDate.ts:23-45`, `Temporal.Now.zonedDateTimeISO(timeZone)`; on the
port, the wall-clock pre-bucket `relative_distance_in_zone` `date_format.rs:253-270` reached through
`format_date_time_at` `:213`). That is census group (b) seen from the side where the pre-bucket is
**correct** — the field-display path — and it is why group (b) must be removed from the label path
only.

**What the pair does not touch.** It is the field-display path. The two label call sites
(`core_index.rs:1438`, `:1634`) still have no DOM twin, and that is a data ceiling rather than a
tool one: `coreWorkflows.totalCount = 0` on the port **and** on the reference, and the reference
answers `findManyAgents` with `FORBIDDEN / PERMISSION_DENIED` for this credential
(`grid-row-identity.json`). Making one would mean writing a workflow or agent row into the shared
reference database, which its read-only rule forbids. Groups (a)-(d) were what the pre-rewrite census said they
are (closed by `3e3a545a`); nothing in the DOM leg rescues or contradicts `reference-band-table.json`.

**The retired note.** `browser-capture-blocked.md` no longer exists — `git mv` in `a152e6ff`
replaced it with `dom-leg.md`. Its host-block claim was wrong: the Chrome-for-Testing build
`158.0.8127.107` that had been exported as `CHROME_BIN` never completes an `http(s)` navigation
(`--dump-dom` of the reference returns a 155-byte document, `0` socket/stream jobs in the netlog),
while `158.0.8127.88` returns 106406 bytes and finished all eight legs. Not memory, proxy, or
firewall.

**Reference writes for this leg: none beyond sign-in sessions.** The zone came only from CDP
`Emulation.setTimezoneOverride` on the capture tab, so no preference mutation was issued and there
was no value to restore. `reference-write-audit.json` (SELECT-only psql in the container) shows my
`workspaceMember.timeZone` still `'system'` with `updatedAt 2026-12-02T10:16.240Z` (~25 h before the
capture window), the captured person row's `updatedAt` equal to its `createdAt` with `deletedAt`
null, `core."user"` unwritten, and the only new rows being 13 `core.userSession` entries that
`signIn` itself creates. The read-back is a database read because the persisted zone is not
reachable over the API — `POST /metadata` rejects `timeZone` on `User`, `POST /graphql` has no
`currentUser`, `__type(name:"User")` returns an empty `fieldList` — which is also the ceiling #271b
runs into.

**Line map, branch vs main.** This section cites the probe
commit `cb9e30f0`; `rust/parity/relative-tz/README.md` carries the post-rewrite line numbers. On `main` `e682bb29` the same surface reads `relative_distance` `:249` (two args,
unthreaded), `relative_distance_in_zone` `:253`, its call inside `format_date_time_at` `:213`,
`format_distance` `:281`, `format_date` `:225`, `set_user_timezone` `:184`, `core_index.rs:1438` and
`:1634`. `record_fields.rs:316`/`:349` are identical on both sides. `the_relative_label_takes_no_viewer_timezone`
(`date_format.rs:533`) is untouched by this lane and no assertion of main's was deleted, weakened or
re-pointed to get any leg green.

## Batch AA re-measure: four `deprecation-unmeasurable` rows are missing type declarations, not a tool ceiling (measured 2026-12-04T07:25Z, tree `485c92c0`, reference `:3001`)

The AA ledger moved 138 → **69 rows / 53 groups / 6 gaps** (`rust/UI_PARITY.md` generated block,
artifact `rust/parity/backend/api-surface-diff-2026-12-04-e7ec2eb7-seeded.json`, masked log
`rust/parity/backend/measure-ledger-2026-12-04-e7ec2eb7.log`). Four of the 69 carry
`kind=deprecation-unmeasurable`, and reading them individually shows they are not instrument
limits: each says *"the reference's type X is absent from the port's `metadata` (or `core`) surface
and unfilled by any other leg"*, with `portFileLine` at
`rust/crates/server/src/metadata/api/selection.rs` for `IndexFilter` / `RichTextBody` and
`rust/crates/server/src/query/entry/schema.rs:1170` for `RichText` / `RichTextFilterInput`. A type
the port never declares cannot be scored for deprecation, so the family was hiding a real gap.

Live reference contract, captured read-only with `__type` probes over both GraphQL planes
(`rust/parity/type-absent-310-2026-12-04/type-absent-ref2.txt`; the first attempt
`type-absent-ref.txt` also records that the reference's `/metadata` `__Type` has no
`isDeprecated`/`deprecationReason`, so a core-shaped introspection query is rejected there with
`GRAPHQL_VALIDATION_FAILED`):

| plane | type | reference shape | deprecated members |
| --- | --- | --- | --- |
| `/metadata` | `RichTextBody` | OBJECT `markdown:String`, `tiptap:String` | none |
| `/metadata` | `IndexFilter` | INPUT_OBJECT `and:LIST`, `or:LIST`, `id:UUIDFilterComparison` | none |
| `/graphql` | `RichText` | OBJECT `markdown:String`, `tiptap:String` | none |
| `/graphql` | `RichTextFilterInput` | INPUT_OBJECT `markdown:StringFilter`, `tiptap:StringFilter` | none |

Two things the table settles that a source read would have got wrong. The planes use **different
names for the same payload** — `__type(name:"RichText")` is null on `/metadata` and
`__type(name:"RichTextBody")` is null on `/graphql` — so one shared type name in the port would be
wrong on one plane. And the reference publishes only `markdown` + `tiptap` over GraphQL even though
the port's storage/validation layer also carries `blocknote`
(`rust/crates/server/src/workflow/expression/fields.rs:61` declares
`&["blocknote", "markdown", "tiptap"]`, `rust/crates/server/src/validation/record.rs:350`/`:362`
accepts both key spellings, `rust/crates/server/src/workspace_migrations/column_defs/composite_types.rs:36`
owns the DDL half), so the projection must not widen to three members.

Open tasks this creates, with owners fixed by exclusive file rights: `#310` metadata half
(`RichTextBody`, `IndexFilter`) dispatched to the `metadata/api/**` owner, session
`9162a9af-e1bd-5528-abb8-df5b61a2a8ff`, on `feature/meta-converge-2` rebased onto `485c92c0`;
`#310` core half (`RichText`, `RichTextFilterInput`) held for `83964a70-d53b-5136-a9bd-df25a137a99b`
until `#304b` folds, because that worktree is dirty mid-edit and must not be touched before its
fold; `#219` covers the two `error-envelope` rows that the same artifact shows as
`reference reachedExpiry=False (code=None), port reachedExpiry=True (code=UNAUTHENTICATED)` — the
probe reuses a token minted seconds earlier and a reference access token lives ~30 min, so the
reference side never reaches the expiry branch and the case stays a gap until the measure script
persists a token whose `exp` has passed.

Reference write audit for this leg: none. The four probes are `__type` introspection queries over
`POST /metadata` and `POST /graphql` with an already-minted token, no mutation was issued, and no
credential value is in the tracked files (the captures record token *lengths* only,
`ref tok len 668`).

### Measured checkpoints (15:18:26Z, session close - the live measured state, appended)

This file had not been touched since 2026-12-04 14:26 while `rust/UI_PARITY.md` absorbed every
batch of that window, so the objective's second ledger is behind. Appended here rather than rewritten:
the history above stays as it is.

**API surface (`rust/UI_PARITY.md`, `GENERATED api-surface-diff` block): 18 rows / 18 groups, and
EVERY row is `rest-route-extra` in `rust/crates/server/src/auth/**`:**

| port anchor | reference behaviour |
| --- | --- |
| `auth/account_tokens.rs:58`, `:62` | the reference cannot route the path for ANY method the port registers |
| `auth/routes.rs:18`, `:19`, `:20`, `:21` | same |
| `auth/sso.rs:135` | same |
| `auth/two_factor.rs:1782`-`:1787` (7 rows) | same |
| `auth/workspace_lifecycle.rs:1577`-`:1581` (5 rows) | same |

The reference's frame for such a path, measured over 36/36 legs (GET and POST on all 18 paths):
`http=404`, `content-type=application/json; charset=utf-8`,
`{{"message":"Cannot <METHOD> <path>","error":"Not Found","statusCode":404}}`. A row closes when the
PORT answers that frame over the wire - not when the port 404s with its own body.

**Closed in the last three batches** (all with a green canonical gate and the four instrument stamps):
the `root-op-extra` family (3 rows) and the `op-extra` family (2 rows) - the port registered
`recordPermissions`, `createFileUpload` and `completeFileUpload` on the CORE transport
(`query/entry/graphql.rs:3940/:3942/:3943`, arms `:3988/:3994/:4014`, SDL `:5177/:5359/:5369`) while
the reference serves all three on `/metadata` only; the reference's core is 534 roots (116 Query +
418 Mutation) against the port's 537, and the removal is exactly -3 with an absence pin at
`graphql.rs:8922`. The `search` row closed too: the reference SERVES `search` on core but HIDES it
from its own `__schema`, so the differ now probes behaviour instead of reading a schema dump.

**The four objective tiers that had no measurement now do** (`GENERATED coverage-census` +
`coverage-census-rows` blocks): 37 items - 23 measured-equal, 9 divergences with the port's
`file:line` and both capture paths, 5 not-measured with the reason. Closures from the census's own
live probes: the agent family (21 == 21 core roots, empty diff both directions), the skill roots
(7 == 7 on the metadata plane), the workflow READ surface (`workflowRun`, `workflowRuns`,
`workflowRunsGroupBy` on both sides) and `WorkflowRunStatusEnum` (7 == 7 values).

**The five not-measured items are CEILINGS, with the proof**: the reference's captured root list holds
NO dry-run / preview / simulate / test / execute root, so a workflow RUN's outcome (Handlebars
per-step resolution, MCP_TOOL execution, run-status) can only be observed by MUTATING the read-only
reference. The other two keep their own reasons (Tier-3 pixel captures: the in-app browser viewport
would not attach; the toast item DOM: no reachable trigger without mutating state). Turning a ceiling
into a measurement needs a port-side dry-run endpoint - a PRODUCT decision, not a measurement one.

**UI tier and motion**: open families `objects` (68 rows on the old map, 16/20 on the current tree),
`toast` 5, `password` 4, plus two honest NOT_MEASURED scenarios (`signin` and `welcome-common`
resolve to the SAME screenshot as `welcome`, so they need their own scenario). The motion tier's
biggest family is the column-header background transition - 0.075s on the port vs 0.1s on the
reference (the port's header cells are `.t-menu-item`s inheriting
`--t-animation-duration-instant`, `primitives.css:394`); the fix is one declaration in
`record-table.css` plus a re-capture.

**Instrument discipline earned the hard way** (five defects this window, every one a snapshot of the
tree instead of a contract): the core-root probe cleared rows silently when the reference token
expired (every core root answers UNAUTHENTICATED without a token, and the old probe read a body with
no "Cannot query field" as SERVED); the ledger sync matched a marker as a SUBSTRING and destroyed a
block's BEGIN; the fidelity check hardcoded a root COUNT that the port legitimately shrank; a test
filter that matched no test still exited 0; and a window rule whose thresholds the machine could not
satisfy starved the whole fleet. The batch orchestration now lives in the repo at
`rust/tools/batch/` with those rules written down, so a restarted machine does not lose the chain.

### Measured checkpoints (19:02Z, batch BM6 landed - supersedes the 18-row line above)

`origin/main = 316c2363`, published by the canonical batch BM6 gate: `FMT_RC=0`, `CLIPPY_RC=0`,
`WASM_CLIPPY_RC[nudge-front-core --lib]=0`, `[nudge-front-ui --lib]=0`, `[nudge-front-app --bins]=0`,
`HARNESS_RC=0` with `HARNESS_RESULT_LINES=11` and **0 `FAILED`**, environment stamps
`HARNESS_DB_STATE=reachable`, `HARNESS_DB_LOSS_LINES=0`, `HARNESS_REDIS_REFUSALS=0`, and instrument
stamps `BUILD_RC=0 BIN_FRESH=1 SEED_RC=0 MEASURE_RC=0 LEDGER_MARKERS_OK=1 PUSH_RC=0`.

**API surface: 18 -> 15 rows / 15 groups, still every row `rest-route-extra` in
`rust/crates/server/src/auth/**`.** Three rows closed by the auth-transport lane's tip `b3fcd917`,
which is now an ancestor of main (measured with `git merge-base --is-ancestor`). No `dto-field-*`
or `enum-value-*` row is open, and no `root-op-extra`/`op-extra` row remains either: the API ledger
is now a single family.

Two instrument corrections that the ledger should carry, not just the commit log:

1. **The harness was not exporting its test environment.** `rust/tools/test-workspace.sh` put four
   assignments (`TEST_METADATA_REDIS_URL`, `TEST_REDIS_URL`, `NUDGE_REQUIRE_REDIS_TESTS`,
   `NUDGE_TEST_DATABASE_URL`) in front of a COMMENT line instead of in front of `cargo test`, and
   the `set -a` / `set +a` pair at lines 137-141 closes allexport before them - so the test process
   saw none of them. Symptom: 39 env-gated tests panicking `NotPresent` at
   `permissions/access_group.rs:3120`, `webhook/queue.rs:1178`, `app_billing/credits.rs:440` with
   every environment stamp green. Fixed by making them a real command prefix; BM5 (red) and BM6
   (green) are the same tree, so the A/B is the proof.
2. **CO-3 withdrawn (`d59dc227`).** I claimed the enum-label and field-list classes were unmeasured
   after reading one lane's ad-hoc capture (`cc-*-schema-metadata.json`, type entries are
   `kind`+`name`). The instrument is not blind: `api-surface-diff.py:266` `BULK_TYPES` requests
   `fields / inputFields / enumValues(includeDeprecated) / possibleTypes` over `type_chain(3)` and
   emits `dto-field-missing/extra/type` and `enum-value-order/missing/extra/deprecated`. The live
   open question is a COVERAGE denominator (`3802/4562` fields, `357/409` types): are the
   uncounted fields uncounted because the port declares no such type (legitimate), or because the
   differ skips a type both sides have (instrument bug). Assigned to the dto-field-parity lane.

Still open at this checkpoint: 15 `rest-route-extra` rows (auth-transport); 23 rows in the
`GENERATED coverage-census-rows` block, of which CC-19..CC-23 are the missing-declaration cluster
(meta-converge owns `metadata/api/selection.rs`; the reference field lists it needs are tracked at
`rust/parity/metadata-missing-types/ref-type-shapes.json`, plus `McpServerTool` =
`name/description/inputSchema/annotations` and `McpServer.tools -> [McpServerTool!]!`); CC-11..CC-13
(front-ui / front-ui-2, with the premise correction that the reference FALLS BACK for
`/settings/workflows|ai-templates|emails` - 1142 nodes / 2256 chars / no headings - while
`/settings/profile` is the real settings page at 1197 nodes + headings); CO-1 (error envelope,
re-scoped: the reference DOES write `extensions.subCode` on the expired-token frame, so the contract
is per-frame, not "absent"); CC-18/CC-24/CC-25 ceilings, now with measured reasons (`core.webhook`
0 rows; 63 `workflowRun` tables and 0 rows in `twenty_ref`; no dry-run root among 995 roots).

### BM7 fold scope audit (19:10Z, measured with `git merge-base --is-ancestor`)

`c9b229d4` "Fold workflow-tier into main for batch BM7" has parents `d59dc227` + `3d4011fa`. The
folded commit is a MID-BRANCH merge, not the lane tip:

- `cc8d9e32` is NOT an ancestor of main — "Carry the step executor error code in memory so
  `is_user_error` comes from the code": `workflow/actions/error.rs` +11, `actions/exec.rs` +6,
  `actions/live.rs` +128, `runner/machine.rs` +18, `runner/tests.rs` +94.
- `origin/feature/workflow-tier` at `38ce72a0` is NOT an ancestor of main either, and the lane
  worktree has since moved to `5eb30b0b`, which edits `rust/tools/test-workspace.sh` (28 lines).
- `main`'s harness is intact: `dfecbedc` (the env-export fix) is an ancestor of main and the real
  prefix still reads `test-workspace.sh:216-220` (`TEST_METADATA_REDIS_URL`, `TEST_REDIS_URL`,
  `NUDGE_REQUIRE_REDIS_TESTS`, `NUDGE_TEST_DATABASE_URL` before `cargo test --workspace`).

OPEN TASK WF-ERR-CODE: land `cc8d9e32`'s step-executor error-code work in a later batch fold once
the lane pushes it; its pins live in `rust/crates/server/src/workflow/runner/tests.rs`.
OPEN TASK HARNESS-STAMP: review `5eb30b0b` before folding — a commit that changes the shared gate
instrument needs a green canonical harness leg on its own tip, and must not drop `dfecbedc`'s
export prefix.

### DT-1: the `/metadata` DTO gap is one registration table, not 760 field lists

Published `dtoFields 3802/4562 (83.3%)`, `dtoTypes 357/409 (87.3%)` decompose to `703 + 57` field
units and `46 + 6` type units (`rust/parity/dto-field-parity/ledger-rows.md`, artifacts
`root-return-type-two-sided-2026-12-06.json`, `root-type-texts-2026-12-06.txt`,
`counting-rule-2026-12-06.md`). One mechanism: 46 roots have no `ROOT_TYPE_TEXTS` edge in
`rust/crates/server/src/metadata/api/selection.rs`, so the differ falls back to an empty return type
at `rust/tools/api-surface-diff.py:863-864` and charges the reference type's entire field list at
`:5138-5144`. Over linkable roots, field-name parity is `3802/3802` = 100% on both halves. The
port's live plane names a return type for 0/52 roots, so this is client-visible schema absence.
The 14 types behind the 647 units are listed in `ledger-rows.md` DT-1. Owner: meta-converge.

### The 15 remaining API rows are port-EXTRA REST surface, with two measured blockers to deletion

All 15 `rest | route-extra` rows say the port registers a route the reference cannot route; the
reference's frame is captured at
`rust/parity/auth-transport-2/reference-404-frames/reference-404-frames.json` (404 +
`Cannot <METHOD> <path>`). Registrations: `auth/routes.rs:18-21`, `auth/account_tokens.rs:58,62`,
`auth/two_factor.rs:1655-1658`, `auth/workspace_lifecycle.rs:1577-1581`. Two facts make this a
migration, not a delete:

1. `rust/crates/front-app/src/auth.rs:396` — the port's own frontend calls `/auth/sign-up`.
2. `rust/crates/server/src/auth/routes.rs:749-764` — a pin asserts these 15 (method, path) pairs
   are routable; the same file already carries the target-family helper
   `assert_cannot_route_frame` at `:649-729`.

Required order: caller census → migrate the caller to the GraphQL mutation the reference itself uses
→ remove the registrations → re-anchor `:749-764` to the measured 404 frame → delete handlers that
go dead (clippy runs `-D warnings`). Owner: auth-transport.

### Introspection availability is auth-gated identically on both sides (measured 19:15Z)

A port server on `127.0.0.1:3076` answers `{__schema{queryType{name}}}` with
`GraphQL introspection has been disabled, but the requested query contained the field "__schema".`
This is NOT a divergence and must not be filed as one: the reference behaves the same way for an
anonymous caller (same message text, same `locations` shape), and answers
`{"data":{"__schema":{"queryType":{"name":"Query"}}}}` once a valid bearer token is presented.
The port reproduces the reference's frame from `metadata/api/selection.rs:13058-13060`
(`introspection_disabled`), reached through `:13116` / `:13196`, and the behavior is already pinned
by `schema_introspection_answers_with_the_reference_disabled_message_per_meta_field`
(`selection.rs:16649`) and `type_introspection_answers_with_the_reference_disabled_message`
(`selection.rs:16611`). Core-plane hiding is separate and explicit:
`query/entry/graphql.rs:5520` hides `search`, `:5522` hides five types.
Consequence for the ledger: `CC-23`'s ref 730 / port 603 type counts were captured with tokens on a
pre-BM8 tree and are NOT re-measured after the `+915`-line `selection.rs` fold; the next
`measure-batch-ledger.sh` run owns that update.

### REST route coverage: the zero on the `route-missing` side is earned, not a blind spot

Before claiming "no reference route is missing", I checked the instrument rather than the absence of
rows. `rust/tools/api-surface-diff.py` emits both directions (`route-extra` at `:1749` and
`route-missing` at `:1750`, plus `op-missing`, `op-extra`, `type-missing`, `arg-missing`, `arg-extra`,
`arg-order`, `error-shape`), and it enumerates each side independently — `collect_port_routes()` at
`:2238` and `collect_reference_routes()` at `:2308` — with a resolver section at `:2091` that retires
`route-missing` claims by probing what the running port actually answers.

Measured state in the published `GENERATED api-surface-diff` block: **101 reference routes** parsed
from the pinned upstream controllers (36 taking a path parameter), **86 routes the port registers**
(20 templated), 48 paths probed live, **32 `route-missing` rows resolved by the port's own behaviour**
(the reference declares the path and the port serves it; a literal `.route("...")` source scan misses
them because of router nesting), and **0 `route-missing` rows surviving**. The 15 surviving rows are
all `rest-route-extra`: surface the port registers and the reference cannot route.

Consequence for the objective: on the REST plane the port is a superset, not a subset — item (1)
needs the 15 extras removed or justified (auth-transport lane), and nothing on that plane is missing.
The route count difference (101 vs 86) is not a coverage gap by itself: the reference denominator is
a decorator scan, and this run recovered 7 paths that scan missed by reading the controllers.

### Row ownership map for the 21 open ledger rows (dispatched 2026-12-05 ~19:17Z)

A count over the ledger's headings and table rows finds **21 rows in an open or split state**:
`CC-1 CC-2 CC-3 CC-4 CC-5 CC-6 CC-7 CC-8 CC-9 CC-11 CC-16 CC-17 CC-19 CC-20 CC-21 CC-22 CC-23 CC-28
CC-29 CO-1 KS-1`. The ledger itself carries no `owner:` column for them — ownership has lived in
coordinator dispatch messages, which is exactly how `CC-4..CC-9` ended up unowned in an earlier batch.
Recorded here so a fold does not depend on a chat log surviving:

| row | lane | why / what is owed |
| --- | --- | --- |
| CC-1 | workflow-tier | MCP_TOOL dispatch leg; the lane is also fixing `workflow/actions/live.rs:1293` from the BM7 red |
| CC-2, CC-3, CO-1 | meta-converge | enum-label and run-status planes, plus the 7 remaining `with_sub_code` sites in `metadata/api.rs` |
| CC-4..CC-9, CC-11 | front-ui | the app-behavior rows and the row-drag `data-dnd-sortable-handle` delta |
| CC-16, CC-17 | coverage-census | recount under CO-4 (workspace 41==41, core ref 83 / port 85, four port-only tables) |
| CC-19..CC-22 | coverage-census measures, meta-converge provides | re-measure per type now that main carries the 12 object types (`selection.rs +915`); live `__type` is the contract, not the source grep |
| CC-23, CC-28, CC-29, KS-1 | coverage-census | ref-only type recount, the census anchors, and the hotkey tier that no instrument scores |
| 15 `rest-route-extra` rows | auth-transport | single frontend caller `front-app/src/auth.rs:396` migrates to the GraphQL mutation, then 15 registrations go and the pin list at `auth/routes.rs:749-764` moves into the `assert_cannot_route_frame` family |

`front-app/src/auth.rs` is granted to auth-transport for that migration only; front-ui keeps the rest
of `front-app/src/**`. Unowned after this pass: nothing among the 21, but `CC-18 CC-24 CC-25` remain
measurement ceilings with recorded reasons (webhook wire contract, live event emission, live queue
contents) and are not closable by any lane without a port-side decision.

### Instrument change rides in the same fold as the numbers it produces (BM8 scope audit, 19:19Z)

The pending fold scope is 59 files against `316c2363`. Besides `metadata/api/selection.rs` (+915),
`metadata/api/handlers.rs` (+685/−12) and the parity captures, it carries
**`rust/tools/api-surface-diff.py +275 / −16`** — the differ itself changed. Therefore any movement in
the published `operations / arguments / DTO fields / DTO types` percentages after this batch is
attributable to the tool as much as to the port, and must not be reported as product progress without
either (a) re-running the previous instrument over the same two artifacts, or (b) quoting the new
leg's own row kinds. Same rule already learned for `--mode` changes: replay the old instrument in the
same mode before crediting a delta to code.

### Falsifiable prediction for the next measurement (recorded 19:20Z, before any re-measure)

`rust/tools/api-surface-diff.py` changed by +275/−16 in the pending fold, so the next ledger run is
also a test of the tool. Counting the 15 published `rest-route-extra` rows against the registrations
actually present on this tree (`grep -rhF '.route("<path>"' rust/crates/server/src/auth/*.rs`, one
path per line, so this is a count of registrations, not of commit messages):

- **still registered (13):** `/auth/sign-up`, `/auth/tokens`, `/auth/token`, `/auth/sign-out`,
  `/auth/otp/provision`, `/auth/otp/verify`, `/auth/otp/backup-codes`, `/auth/otp/recovery/generate`,
  `/auth/workspace`, `/auth/workspace/activate`, `/auth/impersonate`, `/auth/impersonation/tokens`,
  `/auth/stop-impersonation`
- **no longer registered (2 rows, closed by `7c753778`):** `/auth/workspace-invitations` (that row
  covers get+post as one entry) and `/auth/workspace-invitations/accept`

Prediction: the next seeded measurement reports **`Rows: 13`, all `rest | route-extra`**. If it reports
15, the instrument stopped seeing the removal (a tool regression from the +275-line change, not a
product one). If it reports fewer than 13, extra surface was cleared without a ledger row being
written for it — find which rows vanished and confirm each cleared on a live reference 404 frame, not
on a missing registration. Earlier in this session I stated "3 of 15 closed" by reading the commit
subject; the registration count says 2 rows. Counts come from counting.

## RESUME (2026-12-05 19:22Z, coordinator turn budget nearly exhausted)

Git state — nothing unpushed-by-accident, nothing published today
: `origin/main = 316c2363` (batch BM6). Local `main` = the commits below, **not pushed, and it must
not be pushed without a `GATE_DONE` + `HARNESS_RC=0` run over it**:
`79cc86ea` docs · `c8402077` `git revert -m 1` of the BM7 workflow-tier fold (removes the
`live.rs:1293` red) · `6f0cafd3` ledger left by that revert · `f02715a0` ROOT_TYPE_TEXTS fix list ·
`766244e0` KS-1 · `8ff7a39a` introspection gate is parity · `afc4717a` route-missing zero is earned ·
`8d0823b6` row ownership map · `4375f1f8` reference auth mutation contracts · `1e59abf6` MO-1 ·
`28edd11f` UI-1 · `a95eb589`+`c1a8ba75` `rust/tools/ledger-state-audit.sh` · `7c9ff99a` differ also
changed in this fold · `0074cc4f` the pre-registered prediction · `5a5dfdec` PR-1.
No `.rs` was committed by the coordinator in this stretch, deliberately: a canonical leg was live.

Batch verdicts
: **BM7 `HARNESS_RC=101`** — 31 of 32 failures were `connecting the workflow queue: Connection
refused (os error 61)` at `workflow/test_support.rs:321` (`HARNESS_REDIS_REFUSALS=31`) = environment;
1 was real: `workflow/actions/live.rs:1293` "the pick step should return the record it chose".
**BM8 `HARNESS_RC=101`** — `HARNESS_REDIS_REFUSALS=0`, `db_state=reachable` = pure code verdict at
`metadata/api/handlers.rs:9741` (`assertion left == right failed: the reference names the refusal by
its subCode`, `left: Null`) = CO-1 incomplete. Both batches published nothing.

In flight — do not duplicate
: background `b8hxd5ema` = `SYNC_UI_PARITY=0 sh rust/tools/measure-batch-ledger.sh` →
`/tmp/ledger-remeasure2.log`. An earlier attempt (`baxjwlt3g`) **never ran**: `MEASURE_RC=127`, macOS
has no `timeout` binary. Waiter `b8d00b4jx` = `/tmp/bm9-queue.sh` → `/tmp/bm9-queue.log`: folds
`origin/feature/meta-converge-2` and gates as soon as that tip moves past `24b71ff4` and no leg is
live; it skips if already an ancestor and aborts on a dirty tracked tree.

Remaining, in the order that unblocks the most
1. meta-converge: land the CO-1 `subCode` frames so BM9 goes green; push `feature/meta-converge-2`.
2. meta-converge: the 44 `ROOT_TYPE_TEXTS` edges (`rust/parity/coordinator/root-type-edges-missing-2026-12-06.md`)
   — 703 of the 760 missing field units; re-derive the count after BM9, and answer what the
   `api-surface-diff.py +275/−16` change altered, especially any DENOMINATOR.
3. workflow-tier: fix `live.rs:1293` in product code, push `feature/workflow-tier` (was `cc8d9e32`
   local vs `38ce72a0` remote, worktree now `5eb30b0b`), and answer where the trigger kinds really
   live — the reference DB exposes no trigger enum, so "4 trigger kinds" is currently unmeasured.
4. auth-transport: 13 of the 15 `rest-route-extra` rows are still registered on HEAD; migrate the one
   frontend caller `front-app/src/auth.rs:396` to `signUp(email,password,captchaToken,locale,
   verifyEmailRedirectPath,affiliatePartnerName)`, then delete the registrations and re-anchor
   `auth/routes.rs:749-764` into `assert_cannot_route_frame` (`:649-729`).
5. coverage-census: re-measure CC-19..CC-22 per type and CC-23 on the post-fold tree; plus KS-1,
   PR-1, MO-1, UI-1 row conversions in the lanes' own `ledger-rows.md`.

Checks that must be honoured when reading any number above
: the next seeded measurement is predicted to print `Rows: **13**` (`0074cc4f`) — 15 means the changed
differ regressed, fewer than 13 means rows vanished without being closed. `bash
rust/tools/ledger-state-audit.sh` prints which tiers still carry no state, and today it says the
frontend, motion and app-behavior tiers (items 2-4 of the objective) are narrative, not measured.

### 13-vs-15 resolved by binary provenance (19:22Z)
The re-measure printed 15 `route-extra` rows instead of the predicted 13. Evidence: the
measurement uses `rust/target/debug/nudge-server`, whose mtime is `2026-12-06T02:12:03`
and the removed path string `/auth/workspace-invitations` still appears inside that binary
(1 hits), while the working tree has 0 such `.route()`
registrations. So the extra rows came from a STALE BINARY, not from a differ regression: the
instrument is fine, the artifact is invalid for the current tree. Rule for the next run: read
BUILD_RC and BIN_FRESH from the measure log before trusting any Rows count.

### Prediction `Rows: 13` is FALSIFIED — the differ was right and my count was wrong

The re-measure on the rebuilt binary printed **`Rows: 15`**, not the 13 I pre-registered in `0074cc4f`.
Cause, measured: the registrations are **multi-line** — `auth/routes.rs:18` reads
`.route(\n        "/auth/sign-up",\n ...` — so my earlier single-line pattern
`grep -rhF '.route("/auth/sign-up"'` matched nothing and I reported "reg=0" for two paths that are in
fact registered. A multi-line-tolerant scan (`re.finditer(r'\.route\(\s*"(/auth[^"]*)"', src)` over
`rust/crates/server/src/**/*.rs`) counts every `/auth` registration, and all 15 penalised paths are
present: `sign-up`, `tokens`, `token`, `sign-out`, `otp/provision`, `otp/verify`, `otp/backup-codes`,
`otp/recovery/generate`, `workspace`, `workspace/activate`, `impersonate`, `impersonation/tokens`,
`stop-impersonation`, `workspace-invitations`, `workspace-invitations/accept`.

So: **no differ regression, no stale binary** — the 15 rows are the truth, and the ledger needs no
correction. The lesson is about my own method, not the tool: a grep pattern that assumes the callee
and its argument share a line silently under-counts, and I turned that into a "13" prediction without
printing the registrations the pattern had matched. Any future route count must be produced by a
multi-line-tolerant scan or by the differ itself.

### BM9 verdict (19:3xZ): one code red, one environment red, and the guard that closes the second

`FMT_RC=0`, `CLIPPY_RC=0`, the three wasm legs `0`, then `HARNESS_RC=101` with
`HARNESS_RESULT_LINES=1`, `HARNESS_REDIS_REFUSALS=0`, `HARNESS_DB_STATE=reachable`. The leg compiled
(`Finished dev profile in 39.64s`) and ran 2756 tests, so this is not a compile error.

Failure 1 - code, `metadata/api/handlers.rs:9815`: the two-factor carrier
`verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: "000000")` answered
`{"userFriendlyMessage": "An error occurred.", "code": "INTERNAL_SERVER_ERROR"}` where the reference
answers `{"code": "BAD_USER_INPUT", "subCode": "INVALID_OTP", "userFriendlyMessage": "Invalid
verification code. Please try again."}`. The lane's `9f00efb5` named three auth classes that carry a
subCode; the OTP/2FA class is the one it missed (`rust/crates/server/src/auth/two_factor.rs:316` builds
`AuthError::new(400, "INVALID_OTP", "Invalid OTP")`, and the friendly text is not the reference's).

Failure 2 - environment, `workflow::wake::db_tests`: `test_support.rs:188` saw
`EXECUTION_FAILED: error returned from database: terminating connection due to administrator command`
and `test_support.rs:96` then saw `database "nudge_workspace_test" does not exist ... It seems to have
just been dropped or renamed`. The process evidence names the cause: a command in
`.worktrees/meta-converge/rust` ran `nudge_pg_recreate nudge_workspace_test` and then a `cargo test`
against the harness database while BM9's harness leg was live. That is mechanism 1 of AGENTS.md, and it
is now impossible rather than merely forbidden: `rust/tools/pg-shared.sh` refuses to recreate the
harness database while a harness leg is alive (the harness passes `NUDGE_HARNESS_OWNS_DB=1`), and
`/tmp/guard-test.sh` proves the three cases - refuse for a lane caller, allow the harness itself,
allow when no harness is alive.

### Batch BM9 scope, as folded (19:42Z, tree `fd1579d2`)

Five lane tips merged into main, in this order, with the conflicts that actually happened:

- `meta-converge-2` `9f00efb5` — the per-class subCode table (`USER_WORKSPACE_NOT_FOUND`, `INVALID_OTP`,
  `STEP_UP_AUTHENTICATION_REQUIRED`) plus the two unwrapped carrier envelopes.
- `workflow-tier` `f0ac3a51` — the BM7 pick leg closed on a clean-environment re-run, the trigger-kind row
  measured on both sides, and the harness lock-wait stamp that now names its own cause
  (`HARNESS_LOCK_WAIT_PAIRS` / `HARNESS_LOCK_WAIT_POLLS`).
- `front-ui` `7e20188d` — the token regeneration and its pins.
- `coverage-census` `bcf26216` — the hotkey registry capture and, in its commit message, the measurement
  that closes the CC-19..CC-22 cluster: **12/12 types present, 10 order-divergent (new row CC-30), and
  CC-23's ref-only count 129 -> 117**.
- `dto-field-parity` `40bffd89` — the root-return-type leg and its 422-line row file.

The workflow tip conflicted with main in exactly two parity paths, because the BM7 forward-revert had
deleted them and the lane had since rewritten them. Both were resolved in the lane's favour: the lane's
copy is the re-measured one, and the revert existed only because BM7's harness leg was red.

Then `auth-transport` `1b4f5e2e` merged separately and cleanly (11 paths, one of them a `.rs`): the
shipped sign-up caller moved off the REST `/auth/sign-up` onto the carrier root
(`post_json("/auth/sign-up", …)` -> `execute_data(…)`, with `display_name` dropped because the
reference's `signUp` takes no such argument), and the lane's census of all fifteen paths is at
`rust/parity/auth-transport-2/fifteen-2026-12-06/` — one client caller (`front-app/src/auth.rs:396`),
and every path carries live battery legs in `rust/tools/**/*.sh` that must move with it.

And the two-factor carrier fix: the port refused `INTERNAL_SERVER_ERROR` where the reference refuses
`BAD_USER_INPUT` + `subCode: INVALID_OTP` + "Invalid verification code. Please try again.". The
mechanism was already in main (`metadata/api.rs:111` maps `INVALID_OTP` to `user_input` with a
subCode; `metadata/api/handlers.rs:2151` holds the friendly text); what was missing was the SCENARIO —
the service only reaches the TOTP comparison once a method row exists, so the fixture now provisions a
PENDING method first (`two_factor.rs:608`), which is what the reference's own enrollment does. The
assertion was not weakened: it still names the reference's frame.

### Two cross-run state leaks found by the BM9 red legs, and what each one looked like

The clean BM9 run on the folded tree failed 13 legs, and every one of them had been GREEN in the
published BM6 log (`rust/parity/batch-bm6/gate-2026-12-05-round1/gate-BM6-harness.log` contains each
name with a passing result). Only one of them is a fold regression; the rest are state leaks between
runs, and the folds are what made them visible.

Leak 1 — the adopted metadata redis. `rust/tools/test-workspace.sh` REUSES a metadata redis when one
already answers on a candidate port ("Reusing the metadata redis already answering on 6380") and never
clears it, so the run inherits the previous run's state. Measured on the BM9 run:
`redis-cli -p 6380 -n 15 dbsize` = 1, holding
`nudge:webhook:delivery:v1:receipt:eeddbe4beebe691ff410e929b5d2bb868dddb11fdc41fa607a6ca7b6b1cb69c9`
— a webhook delivery receipt left behind by the run that was killed mid-leg. The webhook legs read that
instance directly (`rust/crates/server/src/webhook/queue.rs:1177` reads `TEST_METADATA_REDIS_URL`), and
eleven one leftover receipt is a dedupe fence a fresh leg must not inherit. The harness now flushes
database 15 of an ADOPTED instance (never the whole instance, and never the instance it starts itself).

Leak 2 — the unbounded schema drop. `rust/crates/server/src/query/runner/test_support.rs:236` still ran
`DROP SCHEMA "<schema>" CASCADE` with no bound, while the workflow lane's copy of that cleanup was
already fixed (`workflow/test_support.rs:648-710`: 3s `lock_timeout`, 3 attempts, an 8s deadline per
attempt, and a WARN naming the blocking sessions). The unbounded drop needs ACCESS EXCLUSIVE while
another session's claim connections hold ACCESS SHARE, so the leg waits with no verdict line. The query
runner's copy now follows the same bounded pattern.

Both are hygiene fixes that remove a class of false reds; neither weakens an assertion. What is still
open from the same run: `workflow::actions::live::live_step_db_tests::a_live_round_robin_pick_walks_the_candidates_in_id_order`
fails at `live.rs:1293` ("the pick step should return the record it chose") with
`result = None`, i.e. `run_pick_record` (`live.rs:694`) answered a refusal instead of a record. The
dispatch is intact (`step_type_of` parses `PICK_RECORD`), so the failure is inside the candidate
query — `find_many` with `filter: {id: {in: record_ids}}` — or in the plan the workflow lane moved
(`PICK_FAILED_TO_COUNT_MESSAGE` and `PICK_MISSING_LOAD_BALANCE_MESSAGE` now live in
`workflow/actions/exec.rs:1797-1799`). That belongs to the workflow lane's own refactor of
`workflow/actions/live.rs` (+115/-13) and `workflow/filter.rs` (+583/-139); it is not a coordinator
edit.

## RESUME (2026-12-05 19:53Z, coordinator turn)

Published state: `origin/main` is still `316c2363` (batch BM6). Nothing has been pushed since, because no
batch has produced a `GATE_DONE` since BM6. Local `main` is `6a598726` and carries, in order: the
BM9 fold of five lane tips (`meta-converge-2` `9f00efb5`, `workflow-tier` `f0ac3a51`, `front-ui`
`7e20188d`, `coverage-census` `bcf26216`, `dto-field-parity` `40bffd89`), the auth lane's tip
(`1b4f5e2e`), the five spliced ledger row blocks, the two-factor scenario fix, the re-anchored
welcome-plane pin, the harness-database guard, the adopted-metadata-redis flush, the bounded aggregate
drop, and the reference carrier-root map.

Ledger movement already measured and in the tree: `coverage-census-rows` OPEN 23 -> 31 and CLOSED 9 ->
20, `front-ui-rows` OPEN 0 -> 3, `dto-field-rows` OPEN 11 / CLOSED 6 (a new block), `workflow-rows`
spliced, `TOTAL_STATE_MARKERS` 48 -> 88. The census lane's own measurement closes the CC-19..CC-22
cluster (12/12 types present, 10 order-divergent -> CC-30) and moves CC-23 from 129 to 117 ref-only
type names.

What is still red and why (each measured, none hypothetical):
- the two-factor carrier pin failed because the port's provisioning call needs redis and the harness's
  redis refused connections mid-leg (`{"message":"Connection refused (os error 61)"}` inside the
  refusal the pin compares) - an environment event, not a frame bug;
- the same leg's other 47 failures are the same class: metadata events with collection tokens, webhook
  delivery waits, record-export fixtures - all of them reach redis;
- the run's own stamps carry the verdict: read `HARNESS_REDIS_REFUSALS` from
  `/tmp/gate-BM9-chain.log`; a non-zero value means the harness's private redis died under memory
  pressure (usable RAM was 867 MiB, swap 4648/6144 MiB). Kill the lane servers on 3076/3077/3093/3097
  before a gate and the redis survives;
- `workflow::actions::live::live_step_db_tests::a_live_round_robin_pick_walks_the_candidates_in_id_order`
  is a genuine fold regression in the workflow lane's own refactor (`workflow/actions/live.rs` +115/-13,
  `workflow/filter.rs` +583/-139, `PICK_FAILED_TO_COUNT_MESSAGE` moved to `workflow/actions/exec.rs:1797`).
  It belongs to that lane; do not rewrite their executor from the coordinator.

Queued and automatic: `/tmp/gate-bm9-third.sh` (background id `b6vdiogn2`) waits for the machine to be
idle, runs the canonical gate over the current tree, and publishes only if `GATE_DONE` is present.

Next blocks, in the order that unblocks the most:
1. the workflow lane fixes the pick leg and pushes `feature/workflow-tier`; the fold takes it;
2. the meta-converge lane adds the 44 `ROOT_TYPE_TEXTS` edges from
   `rust/parity/coordinator/root-type-edges-missing-2026-12-06.md` - 703 of the 760 missing field
   units, and the only lever that moves `dtoFields 83.3%`;
3. the auth lane removes the remaining route registrations using the measured carrier map at
   `rust/parity/auth-transport-2/carrier-root-map-2026-12-06.md` (every one of the fifteen port-only
   paths has a named reference carrier root with its argument list) and moves the battery legs in
   `rust/tools/**/*.sh` with it;
4. the coverage-census lane converts the motion and hotkey tiers into scored rows (MO-1, KS-1) and
   re-measures CC-19..CC-23 on the folded tree;
5. UI-1: `ui-parity-diff` still holds 1607 lines with no `OPEN` marker - the frontend tier needs the
   census row grammar before any parity claim can be made about items (2) and (3).

### CORRECTION to the resume note above: the pick leg is very likely the same redis refusal, not a fold regression

I wrote that the pick leg is "a genuine fold regression in the workflow lane's own refactor". That was
an inference I did not verify, and the code says otherwise: the pick action's round-robin cursor is
kept in REDIS (`rust/crates/server/src/workflow/actions/live.rs:674-684` - `redis::cmd("INCR")` then
`EXPIRE`), so a refused redis makes the pick answer a failure where the pin expects the chosen
record - exactly the `result = None` the pin reports at `live.rs:1293`. The candidate COUNT that
precedes it is a database query (`group_by(...)` at `live.rs:600-641`, failing as
`PICK_FAILED_TO_COUNT_MESSAGE` at `:642`), so the count is not the redis-dependent part.

The same leg's carrier pin carries the proof in its own message: the refusal it compares is
`{"message":"Connection refused (os error 61)"}`, i.e. the port's own 2FA provisioning could not reach
redis while the pin ran. So the whole failure set of that leg is the redis outage, not nine
independent code regressions.

Consequence: do NOT hand the pick leg to the workflow lane as a refactor defect. The workflow lane's
executor change may still be sound; the leg has to be re-run on a machine where the harness's private
redis survives, and the harness stamps (`HARNESS_REDIS_REFUSALS`) are the evidence. If the pick leg
is still red on a leg whose refusal stamp is 0, THEN the lane's refactor is implicated.

### The differ's +259 lines add subCode scoring and move no denominator

I audited `rust/tools/api-surface-diff.py` between `origin/main` (7358 lines) and the folded tree
(7617 lines), because a ledger percentage is only interpretable if the compared sets did not move:

- constants: 88 -> 91, and the three additions are exactly the subCode contract -
  `ERROR_ENVELOPE_FIELDS` (`http`, `code`, `subCode`, `extensions`, ...), `REFUSED_BEFORE_PERSISTENCE`,
  and `SUB_CODE_RULE` (`legs`, `byReferenceCode`, `legsCompared`).
- functions: four added - `envelope_field_diffs`, `refusal_proof_missing`, `sub_code_rule_record` and
  `assert_excused_roots_are_exercised` (the last one makes the instrument check its own excuse list);
  none removed.
- row kinds: the set of emitted kinds is identical on both sides - nothing added, nothing dropped.
- compared sets: `CORE_ROOT_FIELDS` 3 -> 3, `UNION_REGISTRY` 0 -> 0, and the other literal lists are
  absent on both sides.

So the change scores what CO-1 needed (the per-frame `subCode` and the error envelope) WITHOUT moving
any denominator: a percentage published after this batch stays comparable with the one before it. That
answers the question I put to the meta-converge lane, and it means the next measurement can be read
directly - no old-instrument replay is needed for the DTO columns. It also means the instrument now
refuses to let a root sit "excused" without exercising it, which is the self-check the ledger needed.

### The last three reds are one redis accept-backlog overflow, not three defects

After the harness moved to ONE private redis container (indexes 0 / 1 / 15), the leg went from 48
failures to 3, and all three carry the same signature: `Connection refused (os error 61)` from inside
a test that opens a redis connection - `webhook::queue::tests::redis_metadata_jobs_are_enqueued_claimed_and_delivered`
at `webhook/queue.rs:1187` and the two-factor carrier pin, whose refusal literally reads
`{"message":"Connection refused (os error 61)"}`. The container itself stayed up and answered PONG
before and after, and the URL was correct (`redis://127.0.0.1:6385/15`), so the connection was
refused in a BURST: the queue and service fixtures open many connections at once, redis' default
accept backlog (511) overflows, and the client sees a refused connection instead of a slow answer.

The harness now starts its redis with `--tcp-backlog 1024 --maxclients 20000` (both the container and
the local fallback), and the leftover metadata-url line from the one-container edit is gone. That edit
was mine and it is worth recording as the sharpest lesson of this stretch: a mechanical string
replacement inside a shell script left a fragment that overrode the new value, and I only found it by
reading the URL the harness actually printed, not by reading the diff.

For the record, the numbers this stretch moved: 48 -> 3 failures on the same tree, the redis
container count 2 -> 1, `TOTAL_STATE_MARKERS` 48 -> 88, and the ledger's counted rows
`coverage-census-rows` OPEN 23 -> 31 / CLOSED 9 -> 20, `front-ui-rows` OPEN 0 -> 3, and the new
`dto-field-rows` OPEN 11 / CLOSED 6.

### A browser leg that returns rc=0 can still be a fake measurement (front-ui lane, 20:35Z)

The front-ui lane reported that its port leg "failed" at 20:35Z and corrected its own earlier
attribution: the parity database was NOT lost. The workspace
`24b38e00-7cb8-4c6b-95d8-59bb8f29bf98` was still in `core.workspace` and its schema
`workspace_267ynv75amhlr15gh2jv3wqzc` still held the fixture row `bc41a498-...`. The real cause was
an EXPIRED TOKEN: minted at 20:04Z, the leg ran at 20:35:52Z, i.e. ~31 minutes later, past the ~30
minute TTL.

The shape of that failure is worth stating precisely, because it is the most dangerous kind of red:
the browser still answered, the shell still rendered (`elCount=250`), the run still exited 0, and
every row selector reported `matches=0` with a `div.record-error[role=alert]` in the page. A leg that
asserts only "the page loaded" or only the exit code records a PASS over an empty application. The
lane's instrument now refuses to open the browser unless a preflight row check passes
(`GET /rest/people?limit=1` with the same token must return a row), and stamps
`PREFLIGHT|port|rows=<n>` before it starts. The leg that ran after the fix printed
`PREFLIGHT|port|rows=1`.

Rules that follow, and that apply to every browser leg in this project:
- a port token minted more than ~25 minutes ago must be re-minted, and the token's own TTL must be
  checked before the leg, not inferred after it;
- a leg must assert that the application rendered DATA (a row count), never that it rendered a shell
  or exited 0;
- the preflight row check is the cheap guard: one request before the browser, not a screenshot after.

Also measured by that lane for the record: the reference's token sheet carries `--t-last-layer-z-index:
2147480000` in exactly one of its 123 stylesheets, and the `2147483647` occurrences in that capture
are the repeated FIELD name `count_2147483647`, not the value - reading the JSON path instead of
grepping the file is what separates the two. The port now agrees: the token is 2147480000 in both
sheets, and the int32 ceiling survives in exactly one place (`crates/front-app/assets/record-table.css`).

### CLOSED by evidence: the workflow pick leg was never a fold regression

I suspected the fold broke `workflow::actions::live::live_step_db_tests::a_live_round_robin_pick_walks_the_candidates_in_id_order`
and retracted that when the round-robin cursor turned out to live in REDIS. The retraction is now
MEASURED, not argued: in the BM11 harness leg - `passed=3648 failed=1`, `db_state=reachable`,
`db_loss_lines=0`, **`redis_refusals=0`**, `transitions=0` - both pick legs pass:

    test workflow::actions::live::live_step_db_tests::a_live_round_robin_pick_walks_the_candidates_in_id_order ... ok
    test workflow::actions::live::live_step_db_tests::a_live_pick_step_returns_one_of_the_candidate_people ... ok

So the pick divergence was the redis outage, not the workflow lane's executor refactor
(`workflow/actions/live.rs` +115/-13, `workflow/filter.rs` +583/-139). The single failure left in that
leg is the two-factor carrier's recovery guard, which belongs to the meta-converge lane.

And the DTO gap moved: the `ROOT_TYPE_TEXTS` table on the folded tree holds **406 entries, up from
364** - the meta-converge tip added **42 of the 44** root-to-type edges DT-1 identified, leaving two
(`upsertRowLevelPermissionRules -> UpsertRowLevelPermissionRulesResult`,
`accessGroupPropagationProgress -> AccessGroupPropagationProgress`), and the port declares both type
names. Verified artifact: `rust/parity/coordinator/root-type-edges-verified-2026-12-06.json`.

### Dated open-row inventory across the seven generated blocks (2026-12-06 01:27Z, tree `c128280e`)

| block | lines | OPEN | CLOSED | distinct ids |
| --- | --- | --- | --- | --- |
| `api-surface-diff` | 61 | 0 | 0 | 0 (its 15 rows are table rows; state is their presence) |
| `ui-parity-diff` | 1607 | 0 | 1 | 3 |
| `motion-parity-diff` | 32 | 0 | 0 | 0 |
| `coverage-census` | 123 | 0 | 0 | 0 (an overview; its rows live in the block below) |
| `coverage-census-rows` | 659 | 28 | 9 | 43 |
| `front-ui-rows` | 374 | 0 | 0 | 3 |
| `dto-field-rows` | 423 | 11 | 6 | 18 |
| `workflow-rows` | 138 | 0 | 0 | 0 |
| `coordinator-rows` | 106 | 5 | 2 | 8 |

44 OPEN/SPLIT rows in total, and the distribution is the finding: the state lives in
`coverage-census-rows` (28), `dto-field-rows` (11) and `coordinator-rows` (5), while `ui-parity-diff`
(1607 lines), `motion-parity-diff`, `front-ui-rows` and `workflow-rows` still carry almost no state.
That is the honest picture of items (2) and (3) of the objective: the frontend, motion and
app-behavior tiers are NARRATIVE, and no row in them can fail a batch.

One concrete drift found while counting: `coverage-census-rows` still lists CC-4..CC-9 as OPEN while the
front-ui lane closed them with two-sided captures (CC-4, CC-7, CC-8, CC-9 CLOSED; CC-5 split into
CC-27/CC-28; CC-6 premise-corrected into CEILING + OPEN). Two lanes filing the same rows is what
makes the copies disagree - the fix is to reconcile or de-duplicate, not to leave both.

## RESUME (2026-12-06 01:30Z, supersedes the 19:53Z resume note)

Where the tree is: `origin/main` is still `316c2363` (batch BM6) because no batch has published since
- every batch since BM6 was red on ONE test, the two-factor carrier's recovery guard, which the
meta-converge lane's tip `0254a465` now addresses. Local main carries: the BM9/BM10/BM11/BM12 folds
(meta-converge, workflow-tier, front-ui, coverage-census, dto-field-parity, auth-transport), five
spliced ledger blocks, and the harness fixes (one private redis with three database indexes and a
1024 accept backlog, `nudge_pg_recreate` refusing to drop the harness database under a live leg, the
bounded aggregate drop) plus the pin re-anchors and the pin-count guard.

BM12 is gating the folded tree as of 01:24:54Z; the leg was at 2260 lines with 0 failures and 0
refusals. `bash /tmp/gate-bm12.sh` publishes it automatically when the gate is green: the publish
requires `GATE_DONE` + `HARNESS_RC=0`, then re-measures, splices the api-surface block, commits the
verdict and the gate logs, and pushes (`git push origin main`, `PUSH_RC`). `/tmp/bm11-queue.sh` is the
supervisor: it folds every lane tip that is not yet an ancestor of main, gates it, publishes it, and
loops - so a lane push needs no coordinator action.

Measured since the last note:
- **The DTO gap moved.** `ROOT_TYPE_TEXTS` on the folded tree holds 406 entries, up from 364: the
  meta-converge tip added **42 of the 44** missing root-to-type edges. Two remain
  (`upsertRowLevelPermissionRules -> UpsertRowLevelPermissionRulesResult`,
  `accessGroupPropagationProgress -> AccessGroupPropagationProgress`), and the port declares both type
  names. Artifact: `rust/parity/coordinator/root-type-edges-verified-2026-12-06.json`. The published
  `dtoFields 83.3%` / `dtoTypes 87.3%` are STALE until the publish re-measures - the dto-field-parity
  lane owns that re-measure.
- **The workflow pick leg is closed by evidence**, not by argument: it passes in a leg with
  `redis_refusals=0` and `db_loss_lines=0`. It was the redis outage, never the executor refactor.
- **The ledger's open-row inventory is dated** (01:27Z): 44 OPEN/SPLIT rows, concentrated in
  `coverage-census-rows` (28), `dto-field-rows` (11) and `coordinator-rows` (5); `ui-parity-diff`
  (1607 lines), `motion-parity-diff`, `front-ui-rows` and `workflow-rows` still carry almost no state.
- **Drift found:** `coverage-census-rows` still lists CC-4..CC-9 as OPEN while the front-ui lane
  closed them with two-sided captures; the census lane owns the reconciliation.

What each lane owes, with the file that carries the answer:
- meta-converge: the 2 remaining edges; the recovery-guard mechanism (file:line); the intent of the
  differ's `+259/-16` (three constants, four functions, no denominator moved).
- auth-transport: remove the 13 remaining port-only route registrations, using the measured carrier
  map at `rust/parity/auth-transport-2/carrier-root-map-2026-12-06.md`, re-anchoring each pin into
  `assert_cannot_route_frame` against the captured 404 frame, and moving the battery legs in
  `rust/tools/**/*.sh` with them.
- coverage-census: re-measure CC-19..CC-22 per type and CC-23 on the folded tree; one scored row
  family each for KS-1, MO-1 and PR-1; reconcile the duplicated CC rows; apply the row grammar to
  their own headings.
- dto-field-parity: the new `dtoFields`/`dtoTypes` numbers from a run, and whether their leg still
  charges the old 703 units on a tree that now carries the edges.
- workflow-tier: where the trigger kinds live on each side (the reference database exposes no trigger
  enum at all) and what the MCP_TOOL ceiling (CC-1) is now.
- front-ui: CC-13 focusables, with the reachability split (a `hidden` node is not a tab stop); CC-11
  residue and the rest of its queue.

## PUBLISHED: batch BM12 — the `/metadata` DTO plane is closed (2026-12-06 01:34Z)

`origin/main = 6286978d` "Batch BM12: fold the lane tips, publish the measured ledger and the gate
verdict". Gate stamps: `FMT_RC=0`, `CLIPPY_RC=0`, three wasm legs `0`, `HARNESS_RC=0`,
`HARNESS_RESULT_LINES=11`, `HARNESS_REDIS_REFUSALS=0`, `GATE_DONE`. Publish stamps: `BUILD_RC=0`,
`BIN_FRESH=1`, `SEED_RC=0`, `MEASURE_RC=0`, and the push landed.

The measured movement on the `/metadata` plane, old to new, from the published block:

| plane | operations | arguments | argument order | DTO fields | DTO types |
| --- | --- | --- | --- | --- | --- |
| BM6 `316c2363` | 477/477 (100.0%) | 569/569 (100.0%) | 92/92 (100.0%) | 3802/4562 (**83.3%**) | 357/409 (**87.3%**) |
| BM12 `6286978d` | 477/477 (100.0%) | 569/569 (100.0%) | 92/92 (100.0%) | **4562/4562 (100.0%)** | **409/409 (100.0%)** |

`core /graphql` is unchanged and still 100% on every column (534/534, 1296/1296, 268/268,
15226/15226, 534/534).

This is what the 42 `ROOT_TYPE_TEXTS` edges bought: 703 field units and 46 type units, closed by one
table, and the gap was never 760 separate field defects - it was one registration table. The
published 15 remaining rows are all `rest-route-extra` (the port's extra REST auth routes), owned by
the auth-transport lane, and the reference's carrier root for each of them is measured at
`rust/parity/auth-transport-2/carrier-root-map-2026-12-06.md`.

### CORRECTION to the entry-count figures published earlier (2026-12-06 01:55Z)

Two numbers I published are wrong, and the cause is my own counting method, not the tree.

- "the table holds 406 entries, up from 364" and "42 of the 44 edges are already satisfied, 2 still
  missing" were produced by a regex that required the closing parenthesis immediately after the second
  string. `cargo fmt` had split 63 of the entries across several lines with a trailing comma, and that
  regex silently skipped every one of them. Counting by STRUCTURE - a line that is exactly `    (` or
  `    ("` inside the table - gives the real figures: **469 entries** (406 single-line + 63 multi-line),
  every root appearing exactly once, on `origin/main` as well as on this tree.
- The two edges I then "added" (`upsertRowLevelPermissionRules -> UpsertRowLevelPermissionRulesResult!`
  and `accessGroupPropagationProgress -> AccessGroupPropagationProgress!`) were **already in
  `origin/main`**: the meta-converge tip had added them. My edit therefore created DUPLICATED entries,
  and the duplicates have been removed again; the table is byte-equivalent to `origin/main`'s, compiles
  (`cargo check -p nudge-server` rc=0) and is `cargo fmt --all --check` clean.

What survives of the original claim: the DIRECTION was right - the meta-converge tip grew the table and
that is what moved `/metadata` DTO fields from 3802/4562 (83.3%) to 4562/4562 (100%) - but the exact
before/after entry counts were wrong, and "two edges still missing" was an artefact of my parser, not a
gap in the tree. There was never a 44-edge task outstanding on this table; the remaining DTO work is
elsewhere.

Two process lessons worth keeping, both paid for in rewrites:
- a table written as a Rust slice is parsed two ways (single-line and multi-line entries), so ANY count
  over it must handle both forms or it under-counts silently;
- a "fix" that only ADDS to a file whose content I had just mis-measured is a fix to my own
  mis-measurement. The tell was that the resulting count did not move: 406 + 2 was supposed to be 408
  and stayed 471/469 unique.

### CORRECTION: the KS / MO / PR / FO legs DID exist - in an unmerged branch (folded at 02:0xZ)

I filed `KS-1`, `MO-1`, `PR-1` and `UI-1` on the grounds that no instrument existed for those tiers
and the batch never ran one. The first half was wrong: the coverage-census lane had already BUILT the
instrument - `ROW_FAMILY_LEGS` and `LEDGER_GRAMMAR` in `rust/tools/measure-batch-ledger.sh`, plus four
spliced row families and their marker spans. The second half was the real defect: **their 17 commits
were never folded**, so no published batch had ever run those legs. The proof was structural, not a
timestamp: on `origin/main` the measure script was 255 lines against their 470, `ROW_FAMILY_LEGS` and
`LEDGER_GRAMMAR` both counted 0, and `rust/UI_PARITY.md` carried none of the four
`census-{ks,mo,pr,fo}-rows` marker pairs.

Folded now: `origin/feature/coverage-census` at `f810f143` was a plain fast-forward onto `e56a4c3e`
(`git merge-base --is-ancestor` confirmed), and the four empty marker spans were added to
`rust/UI_PARITY.md` so the instrument has somewhere to splice. The next gate therefore RUNS the four
family legs for the first time, and the ledger gains scored rows for hotkeys, motion, row-level
permissions and app behaviour instead of narrative.

Region counts the lane reports for those legs: **KS 30 / MO 17 / PR 98 / FO 16**, with PR OPEN
22 -> 23 and PR-100 filed (the no-payload validation claim pruned to its measured class).

Ownership notes that were wrong on my side and are corrected here:
- the coverage-census lane is `feature/coverage-census` in `.worktrees/coverage-census`; front-ui is a
  separate live session with its own worktree;
- `CC-19`, `CC-20`, `CC-21`, `CC-22` and `CC-30` carry `meta-converge lane` in the published owner
  column, so the type cluster is not blocked on the census lane and nothing needs handing back;
- **PR-96** (`objectRecordCounts` registered as a StubRoot, so `stub_root_value` answers `json!([])`
  for any list-typed stub root and the port reports a clean empty workspace while it holds records -
  `selection.rs:6318` registration, `service.rs:13977-13981`, `api.rs:951` validation pass) is
  granted to the coverage-census lane: implementing it for real needs a file set no other lane named,
  and the lane has asked for it explicitly.

### Coordinator-side ledger hygiene (2026-12-06 10:45Z)

Three corrections to the ledger's own structure, all found by running the census lane's
`check-ledger-grammar.py` against the PUBLISHED ledger rather than reading it by eye.

1. **`CO-3` had six columns where its region declares five.** The checker's rule (`region_width`) takes
   the width the region's own rows agree on, or the header's width when a separator row is present;
   `coordinator-rows` is a five-column table. A row with a surplus column does not fail loudly - it
   simply stops being counted, which is the same failure mode as a prose state cell. `CO-3`'s two
   trailing cells are now merged into its description cell.
2. **The coordinator's tier rows are renamed `CO-KS-1`, `CO-MO-1`, `CO-PR-1`, `CO-UI-1`.** The census
   lane's four machine-written families use the ids `KS-1`, `MO-1`, `PR-1` and `FO-1` inside
   `coverage-census-rows`; two different findings under one id is how a tally double-counts or hides a
   row. The coordinator's rows are headings in a different region, so they never collided as table rows,
   but a reader could not tell which `KS-1` was which.
3. **The fold script spliced the census block from the LANE WORKTREE instead of the merged tree.** The
   worktree copy can be older than the pushed tip, and it was: the published ledger carried 45 scored
   rows where the merged tree carries 230. Re-splicing from `rust/parity/coverage-census-2026-12-05/ledger-rows.md`
   in the merged tree restored the hotkey / motion / permission / app-behaviour families, and the
   grammar violations fell from 23 to 10.

What the remaining ten are, and who owns them: seven are COLUMN-WIDTH mismatches inside
`coverage-census-rows` (`CC-18a` 7, `CC-29` 9, `KS-1` 7, `MO-1` 7, `PR-1` 8, `KS-1g` 7, `KS-1h` 6 against a five-column header - the census lane's own files), and three are prose state cells on `CC-11`, `CC-12`, `CC-13` in the front-ui lane's copies of rows the census lane also files.

### The four objective tiers now carry scored state (measured on the BM11 tree, 10:46Z)

Items (2), (3) and (4) of the objective - frontend surface, animation parity, app behaviour - and the
row-level permission rules were, until this batch, NARRATIVE: the ledger held their evidence but no
countable row, so a regression inside them could not fail a gate. After the census lane's emitters
(`emit-{ab,db,cc}-rows.py`) and their four family legs ran, the published ledger carries:

| tier | id family | rows | states |
| --- | --- | --- | --- |
| hotkeys | `KS-*` | 43 | OPEN 29, CLOSED 3, OPEN-DOC 10, OPEN-PORT 1 |
| motion | `MO-*` | 18 | OPEN 7, CLOSED 3, OPEN-TAG 5, OPEN-COUNT 1, CEILING 2 |
| row-level permission | `PR-*` | 99 | CLOSED 69, OPEN 23, CEILING 4, OPEN-PLANE 3 |
| app behaviour | `FO-*` | 16 | OPEN 14, CLOSED 2 |
| coordinator | `CO-*` | 4 | CLOSED 3, OPEN 1 |
| cross-cutting | `CC-*` | 47 | spread over `coverage-census-rows` (35), `ui-parity-diff` (9), `front-ui-rows` (3) |

227 scored rows in total, all inside generated regions, with the state cell in the vocabulary the
grammar checker accepts (a bare token, optionally with a suffix such as `OPEN-DOC` or `OPEN-PLANE`).
The machine-written family artifacts behind them are `rust/parity/coverage-census-2026-12-05/{hotkeys/ks-rows.json,
motion/mo-rows.json, permissions/pr-rows.json, field-order/fo-rows.json}`.

What is still true and worth stating plainly: this is the tier becoming COUNTED, not the tier being
CLOSED. The open counts are real - 29 hotkey rows, 23 permission rows, 14 app-behaviour rows and 7
motion rows are open, each with a file:line anchor and a capture behind it. What changed is that they
now fail a gate when they regress, and that the census lane's PR-96 work (the `objectRecordCounts`
stub that reports a clean empty workspace while the port holds records) is a product fix inside the
99-row permission tier.

Remaining grammar violations, ten, all in other lanes' files: seven COLUMN-WIDTH mismatches in
`coverage-census-rows` (the census lane's own rows: `CC-18a` 7 columns, `CC-29` 9, `KS-1` 7, `MO-1` 7,
`PR-1` 8, `KS-1g` 7, `KS-1h` 6 against a five-column header), and three prose state cells on `CC-11`,
`CC-12`, `CC-13` in the front-ui copies of rows the census lane also files - one id, one owner.

### The DTO leg exists but is not wired into the batch, and its expectations are stale

`rust/tools/dto-field-parity-rootleg.py` (168 lines, the dto-field-parity lane's deliverable) replays two
captured artifacts - `dto-port-live-metadata-2026-12-06.json` and
`dto-reference-metadata-2026-12-06.json` - and fails when the replayed totals differ from its
expectations, which default to `--expect-types 357/409` and `--expect-fields 3802/4562`. It is NOT
invoked by `rust/tools/measure-batch-ledger.sh` (`grep` counts `dto-field-parity-rootleg` = 0), so today
nothing re-checks the DTO plane in a batch and those numbers can go stale silently.

Wiring it as it stands would red the next batch for the wrong reason: the published numbers are now
`409/409` types and `4562/4562` fields, and the artifacts it replays predate the 42 edges, so a replay
would still produce the pre-fold totals. The order is therefore: the lane re-captures both artifacts on
the folded tree, sets the expectations to the totals its own fresh replay produces (so the leg is a
regression check against the published numbers, not a hardcoded historical constant), and only then does
the coordinator invoke it next to `check-ledger-grammar.py` in the measure script. A residual
`chargedUnits` / `unpaired` count in that replay is the instrument for a root that still has no return
type, and becomes a new open row with the root name and the missing edge's file:line.

Also measured on this tree: the published `/metadata` plane is `477/477` operations, `569/569` arguments,
`92/92` argument order, `4562/4562` DTO fields, `409/409` DTO types - 100% on every column - and
`core /graphql` is 100% on every column. The published route-extra rows fell from 15 to 14.

### The first port-only REST route is closed: the published rows fell 15 -> 14

`/auth/otp/provision` is no longer a `rest-route-extra` row. Its reference carrier is
`Mutation.initiateOTPProvisioning(loginToken, origin)`, and the port no longer answers the REST path -
the registration is gone, the pin moved into `assert_cannot_route_frame` against the reference's
captured 404 frame, the battery legs moved with it, and the differ's next measurement stopped counting
the row. The fourteen that remain, with the file:line the ledger cites:

    /auth/workspace-invitations          rust/crates/server/src/auth/account_tokens.rs:58
    /auth/workspace-invitations/accept   rust/crates/server/src/auth/account_tokens.rs:62
    /auth/sign-up                        rust/crates/server/src/auth/routes.rs:18
    /auth/tokens                         rust/crates/server/src/auth/routes.rs:19
    /auth/token                          rust/crates/server/src/auth/routes.rs:20
    /auth/sign-out                       rust/crates/server/src/auth/routes.rs:21
    /auth/otp/verify                     rust/crates/server/src/auth/two_factor.rs:1545
    /auth/otp/backup-codes               rust/crates/server/src/auth/two_factor.rs:1546
    /auth/otp/recovery/generate           rust/crates/server/src/auth/two_factor.rs:1547
    /auth/workspace                      rust/crates/server/src/auth/workspace_lifecycle.rs:1581
    /auth/workspace/activate             rust/crates/server/src/auth/workspace_lifecycle.rs:1582
    /auth/impersonate                    rust/crates/server/src/auth/workspace_lifecycle.rs:1583
    /auth/impersonation/tokens           rust/crates/server/src/auth/workspace_lifecycle.rs:1584
    /auth/stop-impersonation             rust/crates/server/src/auth/workspace_lifecycle.rs:1585

The carrier map for all fifteen is at `rust/parity/auth-transport-2/carrier-root-map-2026-12-06.md`.
One caveat for whoever removes the next one: the differ keeps counting a route-extra row until the PORT
stops answering the path, so the pin has to assert the reference's exact 404 frame rather than only that
the route is absent - otherwise the row clears for the wrong reason.

### The completion-audit baseline: 227 scored rows, 121 open (10:48Z)

`python3 rust/tools/ledger-open-rows.py` lists the ledger's open rows per row rather than per tally, so a
batch can be judged on the rows themselves. On the tree that carries the BM11 fold, the published
ledger holds **227 scored rows** across 9 regions and **121 of them are open**:

| family | tier | open | states |
| --- | --- | --- | --- |
| `KS-*` | hotkeys | 40 | OPEN 29, OPEN-DOC 10, OPEN-PORT 1 |
| `PR-*` | row-level permission | 30 | OPEN 23, CEILING 4, OPEN-PLANE 3 |
| `FO-*` | app behaviour | 14 | OPEN 14 |
| `CC-*` | cross-cutting | 21 | OPEN 7, CEILING 6, OPEN-ORDER 4, OPEN-EVIDENCE 3, OPEN-DOM 1 |
| `MO-*` | motion | 15 | OPEN 7, OPEN-TAG 5, CEILING 2, OPEN-COUNT 1 |
| `CO-*` | coordinator | 1 | OPEN 1 |

Eight ids appear in more than one region - `CC-11`, `CC-12`, `CC-13`, `CC-4`, `CC-6`, `CC-7`, `CC-8`,
`CC-9` - because the front-ui lane's narrative lines inside the generated `ui-parity-diff` region reuse
ids the census lane's machine-written rows already own. One id, one owner, one region.

This is the number the objective's stopping condition is written against: stop when every row in the
ledger is closed by measured evidence. The two api-surface planes are already at 100% on every column
and the first port-only REST route is closed, so what remains is concentrated in the four tier
families and the cross-cutting `CC-*` rows - and every one of those rows now has a file:line anchor and
a capture behind it, which is what was missing before this batch.

### Independent confirmation of the DTO plane (the dto lane's own leg, post-fold, two-sided)

`rust/parity/dto-field-parity/root-return-type-leg-406-2026-12-06.json` (measured 08:43+0700 on the
post-fold tree) carries the totals the lane's leg computed from BOTH captures:

    richRoots 409 | paired 409 | fieldUnits 4562 | nameHits 4562 | chargedUnits 0 | unpaired 0

`chargedUnits = 0` is the number that matters: nothing is left charged against the port, and no root is
left unpaired. This is the same conclusion the published block reaches from the other side
(`4562/4562` DTO fields, `409/409` DTO types on `/metadata`, and `core /graphql` 100% on every column),
but it comes from the lane's own replay of a live port capture against a reference capture, so the two
numbers are independent of each other.

For the record, the sequence that produced it: the meta-converge tip added 42 root-to-type edges to
`ROOT_TYPE_TEXTS`, the table went from 364 to 469 entries (the 406 figure I first published counted
only the single-line entries, because a regex that required the closing parenthesis right after the
second string skipped every entry rustfmt had split across lines), and the DTO plane closed from
`3802/4562` + `357/409` to `4562/4562` + `409/409` in one step.

### The re-splice found where the prose state cells actually live (10:58Z)

BM11 went green (`HARNESS_RC=0`, 11 result lines, `HARNESS_REDIS_REFUSALS=0`, `GATE_DONE`) and its
measure ran the family legs for the first time inside a batch: `ROW_FAMILY_LEGS=10`,
`ROW_FAMILY_REGRESSION=0`, `ROW_FAMILY_UNJUDGED=0`. The census lane's own row file is now CLEAN
(`regions=9, inside_rows=279, bad_state=0, bad_cells=0, dups=0`), so the grammar defects moved out of
their file and into the OTHER lanes' files.

Re-splicing all five blocks from the merged tree raised the scored inventory from **227 rows / 121 open**
to **286 rows / 145 open** - more findings are now counted, which is the point, and the open count rose
because previously-invisible rows became countable rather than because anything regressed. The
remaining violations in the published ledger are 26 prose state cells, 3 column-width mismatches and 9
duplicated ids, and they are NOT in the census file: they are in the dto-field-parity row file
(`rust/parity/dto-field-parity/ledger-rows.md`, the `DT-*` rows) and the front-ui row file
(`rust/parity/frontui/2026-12-05-ledger-rows.md`, the `CC-*` rows), plus the nine narrative lines the
front-ui lane still keeps inside the generated `ui-parity-diff` region (`CC-4`, `CC-5`, `CC-6`, `CC-7`,
`CC-8`, `CC-9`, `CC-11`, `CC-12`, `CC-13`). A state cell that holds prose counts as NEITHER open NOR
closed, so those rows print and then vanish from the tally - they are the rows that made a tier look
clean while it was not.

### Verified: the merge-gate consumer fix, with a flip that bites (11:01Z)

`rust/parity/frontui/merge-gate/flip.log` (folded in `68110502`, 87 lines) is the proof, not a claim:

    BASE_RESULT  test result: ok. 20 passed; 0 failed
    FLIP_A       record_merge::tests::an_unanswered_target_gates_as_unavailable_not_denied --- FAILED
                 test result: FAILED. 19 passed; 1 failed      FLIP_A_FAILED=2
    RESTORE      test result: ok. 20 passed; 0 failed

So the pin `an_unanswered_target_gates_as_unavailable_not_denied` names exactly the distinction the
`PR-MERGE-GATE` finding asked for - an UNANSWERED target must gate as unavailable, not as denied - and
it bites when the behaviour is flipped. `record_merge.rs` grew by 200 lines for it, and the server side
(the resolver answering one empty list for every target) is the meta-converge lane's half; the two land
in one batch so the gate proves both together.

Note the naming discipline this follows, and it is worth keeping: the pin's name says what the behaviour
MUST be, not what the implementation does, and the flip script proves the pin is load-bearing instead of
merely present.

### Published measurement after BM17 (`origin/main 8ca7158b`)

The re-measure after the batch, read from the published tree rather than from a local artifact:

    /metadata      477/477 operations, 569/569 arguments, 92/92 argument order,
                   4562/4562 DTO fields, 409/409 DTO types
    core /graphql  534/534 operations, 1296/1296 arguments, 268/268 argument order,
                   15226/15226 DTO fields, 534/534 DTO types
    route-extra rows: 14

Ledger inventory in the published tree: **277 scored rows, 145 open**, by family -
`PR-*` 114 scored / 36 open, `CC-*` 50 / 21, `KS-*` 39 / 31, `UI-*` 19 / 17, `WF-*` 18 / 10,
`MO-*` 17 / 15, `FO-*` 16 / 14, `CO-*` 4 / 1.

That is the number the objective's stopping condition is written against. Two of the four api-plane
columns that were open a few hours ago are now closed, and the four tier families that carried no state
at all are counted; what remains is 145 real findings, each with a file:line anchor and a capture
behind it, concentrated in row-level permission (36), hotkeys (31), cross-cutting (21), the UI tier
(17), motion (15), app behaviour (14) and the workflow tier (10).

BM18 (in flight) folds the workflow-tier tip and re-splices its rows block, which is where the
`WF-*` family comes from - including `WF-17`, the Handlebars variable-resolution leg that the objective
names explicitly and that is still `NOT_MEASURED`.

### Published measurement after BM18 (`origin/main ccfd4d6d`)

BM18 folded the workflow-tier tip, re-spliced every block from the merged tree, and published:
`HARNESS_RC=0`, `HARNESS_RESULT_LINES=11`, `HARNESS_REDIS_REFUSALS=0`, `GATE_DONE`, `PUBLISH_RC=0`.

    /metadata      477/477 operations, 569/569 arguments, 92/92 argument order,
                   4562/4562 DTO fields, 409/409 DTO types
    core /graphql  534/534, 1296/1296, 268/268, 15226/15226, 534/534
    route-extra rows: 14

Ledger inventory: **292 scored rows, 150 open** - `PR-*` 114/36, `CC-*` 60/22, `KS-*` 39/31, `WF-*` 23/14,
`UI-*` 19/17, `MO-*` 17/15, `FO-*` 16/14, `CO-*` 4/1. The workflow family grew from 18 to 23 scored rows
because the workflow lane's rows landed in the ledger for the first time - the count rose because the
tier became countable, not because anything diverged.

Open owners, as of this publication: row-level permission 36 (coverage-census for the rules,
meta-converge for the `recordPermissions` resolver, front-ui for the merge-gate consumer), hotkeys 31
(front-ui-2, seventeen missing bindings and five missing from the help modal), cross-cutting 22
(front-ui for the prose state cells and the duplicated ids, workflow for the MCP_TOOL ceiling and the
trigger-kind question, dto for the type-shape rows), the UI tier 17 (front-ui), motion 15
(coverage-census for the scored rows, front-ui-2 for the measured behaviour), app behaviour 14
(coverage-census), workflow 14 (the Handlebars leg that is still NOT_MEASURED, and three capture dirs
that hold no tracks), coordinator 1.

### Published measurement after BM001 (`origin/main cf20e757`) - all eight lanes in one batch

BM001 folded every lane tip at once (meta-converge, front-ui, auth-transport, coverage-census,
dto-field-parity, workflow-tier, field-renderers, front-ui-2), re-spliced the ledger from the merged tree
and published: `HARNESS_RC=0`, `HARNESS_RESULT_LINES=11`, `HARNESS_REDIS_REFUSALS=0`, `GATE_DONE`,
`PUSH_RC=0`.

    /metadata      477/477 operations, 569/569 arguments, 92/92 argument order,
                   4562/4562 DTO fields, 409/409 DTO types
    core /graphql  534/534, 1296/1296, 268/268, 15226/15226, 534/534
    route-extra rows: 13   (was 15 at BM6, 14 after BM17, 13 now - the auth lane's removals are landing)

Ledger inventory in the published tree: **302 scored rows, 158 open** - `PR-*` 36 open, `KS-*` 31,
`CC-*` 22, `MO-*` 15, `UI-*` 15, `FO-*` 14, `WF-*` 14, `DT-*` 10, `CO-*` 1. The count keeps rising
because the tiers keep BECOMING countable - the dto lane's type-shape rows (`DT-*`) and the UI tier's
rows are now in the ledger for the first time. Nothing here is a regression: the two api planes have
been at 100% on every column since BM12 and the route-extra count is falling as the auth lane removes
registrations.

Where the remaining 158 sit, and who owns each:
- `PR-*` 36 - row-level permission rules: coverage-census for the rule semantics, meta-converge for the
  `recordPermissions` resolver that answers one empty list for every target (so the 100-target cap and
  the UUID coercions never run), front-ui for the merge-gate consumer that turns `None` into a refusal;
- `KS-*` 31 - hotkeys: seventeen bindings the reference registers and the port does not, five bound but
  absent from the help modal, front-ui-2 owns the file;
- `CC-*` 22 - the prose state cells and the duplicated ids (front-ui), the MCP_TOOL ceiling (workflow),
  the type-shape rows (dto);
- `MO-*` 15 and `FO-*` 14 - motion and app behaviour, coverage-census's scored rows with front-ui's
  behavioural captures;
- `UI-*` 15 and `DT-*` 10 - the UI tier and the dto type shapes, both newly counted;
- `WF-*` 14 - the Handlebars variable-resolution leg that is still `NOT_MEASURED`, three capture dirs
  that hold no tracks, and the trigger-kind question;
- `CO-*` 1 - the coordinator's own.

### The completion audit is now a tracked instrument, and it exposes thin evidence

`python3 rust/tools/objective-audit.py [ref]` (default `origin/main`) maps every clause of the objective
to the evidence that exists and refuses to call a clause done while its rows are open. On the published
tree it prints: 308 scored rows, **162 open** (`CC` 22, `CO` 1, `DT` 10, `FO` 14, `KS` 31, `MO` 15, `PR`
36, `UI` 15, `WF` 18), both api planes at 100% on every column, 13 route-extra rows, and a capture
inventory of **3862 tracked artifacts** under `rust/parity/`.

The inventory shows where the evidence is THIN, which is the risk the row count alone hides:

    hotkeys         5 artifacts for 31 open rows
    motion          2 artifacts for 15 open rows
    permissions     5 artifacts for 36 open rows
    app-behaviour  24 artifacts for 14 open rows
    dto            33 artifacts for 10 open rows
    workflow       46 artifacts for 18 open rows

Motion and row-level permission are the two tiers with the most open rows and the fewest captures
behind them: 15 rows resting on 2 artifacts, and 36 rows on 5. A row is only as good as the capture
behind it, so those two tiers need their captures REFRESHED as part of the work, not after it - the
same rule that caught the hotkey baseline (captured 18:54 against a `hotkeys.rs` last changed 12-04).

### The honest tally after the front-ui tier became countable

`rust/tools/ledger-open-rows.py` did not recognise the `FU` id prefix, so the front-ui tier scored
ZERO rows: its rows printed in the ledger but never entered the count. With `FU` added to the id
pattern the instrument now reports **scored_rows=341, open_rows=180** (it read 310/163 while the
tier was invisible — the count was understated, not the work).

Two more corrections landed in the same pass:

- the front-ui region's rows now carry ONE bare token in the state cell, and the nine `CC-` copies of
  the census rows were re-keyed into front-ui's own `FU-` family, so no id lives in two regions any
  more (`check-ledger-grammar.py`: `violations=0`);
- `rust/Cargo.toml` builds the dev and test profiles with `debug = "line-tables-only"` for the
  workspace crates and `debug = 0` for the dependencies, and `rust/tools/reclaim-build-cache.sh`
  (called at the end of every publish) reclaims a folded lane's cache only when no process holds it
  and nothing was written into it for 180 minutes.

### The objective is now auditable clause by clause

`rust/tools/objective-audit.py` now maps every clause the objective NAMES to the rows that score it,
and refuses to call the objective auditable while a clause has no row at all. On the published tree:

    scored rows=341  open=180
    open per family: CC 22, CO 1, DT 10, FO 14, FU 17, KS 31, MO 15, PR 36, UI 15, WF 19

    SCORED  REST routes + error contract            SCORED  cell renderers
    SCORED  GraphQL operations                      SCORED  filter / sort UI
    SCORED  permission rules                        SCORED  keyboard shortcuts
    SCORED  migrations                              SCORED  focus flow
    SCORED  webhooks / events / job queue           SCORED  animation: transition / duration / easing
    SCORED  workflow: 23 action types               SCORED  icons: colour + behavioural state
    SCORED  workflow: trigger kinds                 SCORED  app behaviour: modal / toast / panel / menu / drag
    SCORED  workflow: Handlebars variables          SCORED  frontend pages / panels / settings
    SCORED  AI agents / skills / MCP

Two fixes made that table honest rather than flattering. The first version searched ONE cell of a row
(the divergence cell) and reported "GraphQL operations" and "cell renderers" as UNSCORED — a matcher
artefact, not a gap: those clauses ARE scored, by rows that carry the keyword in another cell. The
matcher now searches the whole row. The second fix is the `FU` prefix in the id pattern, without which
the front-ui tier scored ZERO rows: it printed in the ledger and never entered the count, so the open
count was understated (310/163 instead of 341/180).

The verdict is still NOT COMPLETE: 180 rows are open, and every one of them now belongs to a lane with
one owner. The clause table is the completion audit's backbone — a clause with no row cannot be
called done, and a row with no clause cannot be closed in isolation.

### The audit also proves the PUBLISHED tree came from a green gate

`rust/tools/objective-audit.py` now reads the last batch's chain log OUT OF THE PUBLISHED TREE and
reports its markers, so the completion audit checks the publishing machinery and not only the
ledger. On the published tree it reads:

    rust/parity/batch-bm18/gate-2026-12-06-round1/gate-BM18-chain.log
    GATE_DONE                    yes
    GATE_RED                     no
    HARNESS_RC=0                 yes
    HARNESS_DB_STATE=reachable   yes
    HARNESS_REDIS_REFUSALS=0     yes
    HARNESS_DB_LOSS_LINES=0      yes

Those are the stamps that decide whether a red leg is a code verdict or an environment event, and
the audit states them for the tree anyone reads. A completion claim without them would be a claim
about a ledger nobody gated.

### BM040 was a ENVIRONMENT EVENT, not a code verdict — and the cause is now closed

Batch BM040's gate ran `cargo fmt` rc 0, `cargo clippy` rc 0 and all three wasm clippy legs rc 0, then
the harness leg printed:

    [2026-12-06T12:28:59Z] harness precheck free_kib=35227976 db_state=reachable
    [2026-12-06T12:28:59Z] harness leg start (canonical test-workspace.sh)
    DB_TRANSITION=down@2026-12-06T12:42:39Z

The transition is FOURTEEN MINUTES INTO THE RUN — not at the harness's own start, where it recreates
`nudge_workspace_test` — and the harness's own legs then failed in a burst
(`metadata::api::collections::collection_tests::… FAILED`). At that moment a `cargo` process was
running in the `meta-converge` worktree.

The mechanism is the one `AGENTS.md` names: every `nudge-server` test binary targets the SAME shared
`nudge_workspace_test`, so a lane's own db test run recreates it and takes the database away from
the gate's live leg. A leg that dies that way is an ENVIRONMENT EVENT — it must be re-run, and
nothing may be published from it. `rust/tools/pg-shared.sh` refuses `nudge_pg_recreate` on the
harness database while a leg is live, but that guard only covers the script: a test binary's own
setup is not covered by it.

The fix is a rule, now written into `rust/parity/coordinator/briefs-2026-12-06-b.md` and sent to
every server-side lane (meta-converge, workflow, permissions, auth): never run a db_test of
`nudge-server` while `pgrep -f 'test-workspac[e].sh'` prints anything; wait instead. The supervisor's
`needs-gate` flag then re-runs the batch on the next cycle, so the work is not lost — but the
verdict for the re-run has to be read as a verdict for the re-run's own tree.

### The harness-database guard now has no hole, and a self-check proves it

Measured 2026-12-06: a harness leg died mid-run (`DB_TRANSITION=down@2026-12-06T12:42:39Z`, fourteen
minutes into the run) and its own legs failed in a burst. The cause was a lane recreating the harness
database while the leg was live. The guard in `rust/tools/pg-shared.sh` should have refused it, and
the reason it did not is now fixed: `nudge_harness_db` was `"${NUDGE_TEST_DATABASE_NAME:-…}"`, so a
lane that set `NUDGE_TEST_DATABASE_NAME` made the guard compare against its own name and the drop
proceeded with no refusal at all.

Three changes close it:
- `nudge_harness_db_name` / `nudge_parity_db_name` are CONSTANTS, and `nudge_pg_assert_writable`
  accepts only those two literal names — an environment override can no longer disarm the guard or
  widen the set of writable databases;
- ownership is proved by a live PID whose own argv names the harness (`NUDGE_HARNESS_OWNS_DB=$$`),
  not by a bare `1` that any caller can type;
- the harness writes a live marker for the whole leg and the marker refuses a recreate by itself —
  `pgrep -f 'test-workspac[e].sh'` matches ANY command line containing that text, including a lane's
  own script, so the pattern was a second hole.

`bash rust/tools/test-harness-db-guard.sh` measures the guard rather than asserting it:

    ok   a bare 1 is not ownership proof
    ok   a dead pid is not ownership proof
    ok   the harness's own pid proves ownership
    ok   the live marker refused the recreate (rc=1)
    ok   a fake ownership token was refused (rc=1)
    ok   a third database name is refused (rc=1)
    ok   no recreate reached the container call
    HARNESS_DB_GUARD fails=0

The last case is the one that makes the rest honest: a stub `docker` on PATH refuses every container
call, so no database can be dropped even if the guard were broken, and the stub's call log is EMPTY —
the refusal happens BEFORE the drop is attempted.

### PR-88: the port's row-level rule FAILS OPEN when a predicate cannot be expressed

Batch BM042's live leg answered on the port (`PR_LIVE origin=http://127.0.0.1:3027 answered=yes
mutation_fields=299 query_fields=162 reason=ok`) and then found one row that reads open there:

    PR_REGRESSION PR-88: ledger CLOSED -> measured OPEN
    PR_LIVE_LEG_RC=1
    ROW_FAMILY_LIVE_REGRESSION=1

The publish stopped, which was correct: a family regression must be fixed, not re-baselined.

Reading the port's own code shows the mechanism, and it is a FAIL-OPEN, not a parity nit.
`rust/crates/server/src/query/runner/rls.rs`:

    row_level_rule_filter        :903
    row_level_group_filter      :938
    row_level_predicate_filter  :989   -> Option<Value>

`row_level_predicate_filter` returns `None` for every predicate it cannot express — the field is
unknown to the snapshot (`:994-997`), the operand is missing (`:998`), the predicate is
relation-typed (`:1000-1011`), the value is null/empty for an operand that is not one of
IS_NOT_NULL / IS_EMPTY / IS_NOT_EMPTY / IS_IN_PAST / IS_IN_FUTURE / IS_TODAY (`:1013-1022`), the
operand is unsupported for the field type (`:1028-1030`), or an IS_RELATIVE date cannot be resolved
(`:1031-1038`). `None` means "this predicate contributes NO FILTER", so a rule whose predicate the
port cannot evaluate stops narrowing the query: the rule becomes a no-op and access is ALLOW-ALL.

The reference cannot be asked here — asking it needs a permission WRITE to twenty_ref, which the
read-only rule forbids — so the contract for this row is the SEMANTIC one: a row-level rule that
cannot be evaluated must FAIL CLOSED. An unevaluable predicate yields an empty set, never the full
set. The observable requirement: such a rule returns NO rows, and the merge/record gate stays
closed.

The published ledger carries the row as OPEN with that reason, so nothing claims a parity that the
port does not have. It closes when the product fails closed and the live leg measures it again.

### BM064 was RED on clippy: a code verdict on the newly folded permission code

Batch BM064 folded `mc`, `mo` and `pr` (101 files, +54494/-32, three server files from the
permissions lane) and then the gate stopped BEFORE the harness:

    gate RED before harness: clippy

The clippy error:

    error: redundant closure
    error: could not compile `nudge-server` (lib) due to 1 previous error
    error[E0277]: can't compare `serde_json::Value` with `std::vec::Vec<({integer}, usize)>`
    error: could not compile `nudge-server` (lib test) due to 1 previous error

At: crates/server/src/query/entry/graphql.rs:504:14, crates/server/src/metadata/api/graphql.rs:2364:9

This is a CODE VERDICT, not an environment event: the gate refused before the harness, so
nothing was published and the published tree still reads 344 scored / 162 open. The failing
files are the permissions lane's own (`metadata/api/graphql.rs`, `metadata/api/selection.rs`,
`query/entry/graphql.rs`), so the fix belongs to that lane (`8dc3da27`) — it must be applied
and gated in the next batch. The fix is a lint, never a weakened assertion, and the batch
must not publish until clippy is green again.

### The publish/fold race is closed in the supervisor

The fix is tracked as `rust/tools/batch/supervisor-v7.sh` (the coordinator's supervisor; the running
copy is `/tmp/supervisor-v7.sh`). Three changes over v6:
- the publish is only believed when it finished AND `PUSH_RC=0`, and the flag is only cleared then;
- a fold does not run while a publish is in flight (`pgrep -f 'batch/publish[.]sh'`), because a
  publish pushes `main` and would otherwise push the NEXT batch's fold - code no gate compiled;
- the cycle counter resumes at 66 so the batch letters continue instead of overwriting the older
  batches' evidence directories.

The rule this encodes: a push carries exactly the tree the gate compiled. If a publish ever lands
code that no gate compiled, the published tree is not evidence.

### BM072: the first real code verdict of this wave — two permission defects, routed with file:line

Batch BM072 was green on `fmt` and `clippy` (the two lints the coordinator fixed in main are gone) and
the harness stamps were clean — `db_state=reachable`, `db_loss_lines=0`, `redis_refusals=0`,
`transitions=0` — so the harness leg's two failures are a CODE VERDICT, not an environment event:

    test result: FAILED. 2787 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 466.63s

**1. `metadata::api::selection::tests::the_permission_tree_rejects_fields_the_reference_does_not_expose`**
    panicked at crates/server/src/metadata/api/selection.rs
    ["Field \"operand\" of type \"RowLevelPermissionPredicateOperand!\" must have a selection of
      subfields. Did you mean \"operand { ... }\"?"]

The port declares `RowLevelPermissionPredicateOperand` as a LEAF in its permission tree, so a field of
that type cannot be selected without a subfield selection; the reference exposes it as an OBJECT with
subfields. The port's type definition for the permission tree has the wrong SHAPE. The reference
cannot be re-asked here (asking it needs a permission WRITE to twenty_ref), so the shape has to come
from the captured artifact.

**2. `query::entry::graphql::tests::the_core_type_universe_covers_declared_input_types_not_only_scalars`**
    panicked at crates/server/src/query/entry/graphql.rs:1340
      left:  ["Cannot query field \"findManyPeople\" on type \"Query\".", "Variable \"$f\" is never used."]
      right: ["Variable \"$f\" is never used."]

The core type universe LOST `findManyPeople`, so the port rejects a field the reference serves. The
commits that touched it (`c93bb917`, `1393f947`, `f61ffaf4`) are the permissions lane's own, so the
regression came in with the permission work — not with MC's CC-30 reorder, which changed ORDER in the
type registry and is not implicated.

Both defects are owned by the permissions lane (`8dc3da27`): fix the product code, keep the pins
exactly as they are, and push a fast-forward so the next gate can publish the 54 motion + permission
rows that are already folded and waiting.

### CORRECTION: the trigger kinds are FOUR, and it is measured on both planes

The lead recorded earlier in this file — that the reference exposes five shared `*TriggerSettings`
OBJECT types and that the objective's phrase "4 trigger kinds" is a mis-count — is WITHDRAWN. The
workflow lane measured both planes and the number is FOUR:

    DATABASE_EVENT  MANUAL  CRON  WEBHOOK          4 == 4

reference bundle `wf-workflow-trigger.type.js:12-15` against the port's
`rust/crates/server/src/workflow/trigger.rs:117-133`. The "5" was the count of `LogicFunction`
FIELD names (18 == 18), not kinds; `*TriggerSettings` as a TYPE is 0/0 on both sides and a trigger
ENUM is 0/0 on both sides. So the objective's number is right and WF-29 is CLOSED — the question
that was open is settled by measurement, not by a number in a brief.

The workflow tier's rows, as the lane measured them: 12 `WF-` rows → **5 CLOSED / 7 OPEN**, and
`check-ledger-grammar.py` reads `violations=0` (rows=12, bad_state=0, bad_cells=0).
- WF-24 CLOSED: the seam is `Option<Value>` instead of `unwrap_or_null()`, with each reference arm
  re-ported; same instrument, same matrix, only `filter.rs` differs — divergent **38 → 3**, mechanisms
  **5 → 2**; the group counts after it: decision 30/0, operand 15/0, and the sweeps NUMBER / TEXT /
  ARRAY / BOOLEAN / RAW_JSON all 60/0.
- WF-25 CLOSED: a new `RAW_JSON` arm (`parse_raw_json_operand` + `evaluate_raw_json_filter`, four raw
  operands) → sweep:RAW_JSON **60/0** (was 8 divergent), and 276/390 cases throw identically.
- WF-26 still OPEN: exactly three `S-DATE_TIME-IS_RELATIVE-*` cases remain, and the matrix holds no
  relative-date string it can parse yet — it must not be closed "by luck".

### The fleet is down to ONE code defect, and it is the permission tree's shape

Batch BM091: `FMT_RC=0`, `CLIPPY_RC=0`, and the harness red on exactly one test:

    metadata::api::selection::tests::the_permission_tree_rejects_fields_the_reference_does_not_expose
    ["Field \"operand\" of type \"RowLevelPermissionPredicateOperand!\" must have a selection of
      subfields. Did you mean \"operand { ... }\"?"]

The port declares `RowLevelPermissionPredicateOperand` as a LEAF in its permission tree, so a field of
that type cannot be selected without a subfield selection; the reference exposes it as an OBJECT with
subfields. That is a product shape divergence in `rust/crates/server/src/metadata/api/selection.rs`
— the permission tree's own file, which the permissions lane (`8dc3da27`) owns — and it is also what
makes the enforcement family unmeasurable: the leg writes its rules through that field, the write
returns 0 rows (`rule_sql=0`), the setup never lands, and PR-86/87/88 run out of material.

The reference cannot be re-asked for this shape (a permission WRITE to twenty_ref is forbidden), so
the shape comes from the captured artifact, and the fix must make the port's introspection match it.
The owner has the spec; the pin stays exactly as it is.

Everything else in the fleet is green: `fmt` and `clippy` pass, the guard fixes hold, the two new
ledger regions are spliced, and the published tally is honest for the first time — **367 scored rows,
121 open** (`CC` 19 · `CO` 1 · `DT` 8 · `FO` 4 · `FU` 31 · `KS` 13 · `MO` 5 · `PR` 8 · `UI` 15 ·
`WF` 17), with `dups=0` after the census lane removed the 131 duplicate MO/PR rows that had been
inflating every count. The 28 permission rows the leg could not re-ask are listed by the audit as
LOST READINGS: their CLOSED state is an earlier capture, not a fresh verification.

### The gate must probe the plane before it arms, and the resolver premise was stale

Two measured corrections from the permissions lane, recorded so no later session acts on the old
story:

(1) THE PLANE CAN BE DOWN, not merely busy. At 12:47-12:49Z `docker info` exited 1 with "Docker
Desktop is unable to start" and NOTHING listened on 5432, 6379 or 3001. A harness leg armed in that
window dies on the environment and publishes nothing, however good the tree is. So the supervisor must
PROBE the plane before it arms a batch: if the database does not answer, bring the containers up
(`docker start infra-db-1 infra-redis-1`), wait, and re-probe; only then gate. A batch that starts
into a down plane burns its whole gate window and teaches nobody anything.

(2) THE `recordPermissions` RESOLVER IS ALREADY DONE — the coordinator's headline premise was stale.
Commit `9b53137e` ("Route the recordPermissions root past the stub and prove its two refusal
frames") landed at 18:15 local, AFTER the tracked legs (04:41Z) the 36 open rows were scored from.
A fresh two-sided capture under a newly minted reference token (38 objects on both sides) reads
`rcount=1, 2, 3, 100` for 1/2/3/100 targets and `pkeys=canDelete, canRead, canSoftDelete, canUpdate`,
byte-matching the reference INCLUDING the refusal frames. So the consumer contract's array shape, one
entry per target, verbatim `objectMetadataId` and boolean-permission legs are already satisfied on
main, and the re-capture alone flipped ten rows OPEN→CLOSED (PR-2, 4, 8, 10, 12, 14, 24, 26, 32, 34)
with `closed_to_open=0`.

WHAT IS ACTUALLY LEFT in that family is the VALIDATION DIAGNOSTIC, not the resolver: the port emits
ONE error where the reference emits TWO, on both planes, because `variable_validation_errors` never
checks a variable's TYPE. The lane implemented it (`c93bb917`, 3 files, +206/-17) with the core
universe derived from the same `schema_type_specs` + `core_hidden_introspection_type` expression that
backs the core plane's own `__type` lookup, so it is self-consistent by construction — but it is
UNBUILT and UNTESTED (the daemon outage stopped it before cargo). It must not be folded until its
pins run.

(3) OWNERSHIP: `rust/crates/server/src/query/entry/selection.rs` does not exist. The file meta-converge
reorders is `rust/crates/server/src/metadata/api/selection.rs` — the same file the permissions lane
touches (+26 lines: `pub(super)` on `known_type` / `known_type_names` / `named_type`, and
`unknown_type_error` split into `unknown_type_error_on`). The coordinator's earlier "do not edit
selection.rs" was aimed at a path that does not exist, so it never protected anything; the collision
is real and is ruled as follows: meta-converge's ORDER work is already landed (its commits are
folded), the permissions lane's change is in the VALIDATION-diagnostic region of the same file, and
the two concerns are disjoint — so the permissions lane merges `origin/main` into its branch so its
diff against main is only those +26 lines, and if a conflict still remains the coordinator resolves
it by keeping BOTH sides' hunks and gates the result.

### The last blocking defect, located: the port's OBJECT_FIELD_TYPES table misclassifies an ENUM as an object

The harness leg that keeps the batch from publishing fails on exactly one test:

    metadata::api::selection::tests::the_permission_tree_rejects_fields_the_reference_does_not_expose
    ["Field \"operand\" of type \"RowLevelPermissionPredicateOperand!\" must have a selection of
      subfields. Did you mean \"operand { ... }\"?"]

The port's own contract artifact settles the SHAPE, two-sided
(`rust/parity/permissions/rls-schema-contract.json`, `sides/{reference,port}/enums/RowLevelPermissionPredicateOperand`):
both sides report `"kind": "ENUM"`, `"kindInList": "ENUM"`, `"resolved": true`, and the SAME member
list via the type query — `IS, IS_NOT_NULL, IS_NOT, LESS_THAN_OR_EQUAL, GREATER_THAN_OR_EQUAL,
IS_BEFORE, IS_AFTER, CONTAINS, DOES_NOT_CONTAIN, IS_EMPTY, IS_NOT_EMPTY, IS_RELATIVE, IS_IN_PAST,
IS_IN_FUTURE, IS_TODAY, VECTOR_SEARCH`. So the reference exposes `operand` as an ENUM VALUE, and the
port's own registry agrees (`selection.rs:9045` declares `RowLevelPermissionPredicateOperand` with its
member list).

The port nevertheless REJECTS the reference's own query shape, and the mechanism is a table, not the
type registry:

- `selection.rs:2975` — `const OBJECT_FIELD_TYPES: &[(&str, &str, &str)]` maps (owner type, field,
  field type text) for the fields whose type is an OBJECT and therefore needs a subfield selection;
- `selection.rs:3263` — its row `("RowLevelPermissionPredicate", "operand", "RowLevelPermissionPredicateOperand!")`
  puts an ENUM-typed field in the OBJECT table;
- `selection.rs:12689` — the validator asks `object_field_type(type_name, &field.name)` and, when it
  answers, emits "must have a selection of subfields … Did you mean \"operand { ... }\"?";
- `selection.rs:12821` — `object_field_type` is a plain lookup into that table, with no kind check.

So the port asks for a subfield selection on a field whose type is an enum, and the reference asks for
none. The fix belongs to the owner of `rust/crates/server/src/metadata/api/selection.rs` (the
permissions lane): either drop that row from `OBJECT_FIELD_TYPES`, or make the lookup consult the
enum registry first (`ENUM_VALUES`, which `known_type` at `:12028` already consults) so an enum-typed
field never demands a selection. Either way the port must accept the reference's own query shape, and
the pin must stay exactly as it is.

### Twelve published regions, and what the publish's own WARN meant

The published ledger now carries twelve generated regions: `api-surface-diff`, `ui-parity-diff`,
`motion-parity-diff`, `coverage-census`, `coverage-census-rows` (187 rows: AB/AI/CC/DB/FO/KS/UI/WF),
`front-ui-rows` (47 FU), `dto-field-rows` (24 DT), `workflow-rows` (12 WF), `coordinator-rows` (4 CO),
`motion-parity-rows` (20 MO), `permissions-rows` (120 PR) and `field-renderers-rows` (5 FR).

Two readings of the publish's own output, so neither is mistaken for a defect later:

- `MO_MOVEMENT tracked_rows=0 owned=17` / `PR_MOVEMENT tracked_rows=0 owned=115` with the note "this
  family has no published row yet - nothing to regress against, so 0 by contract" was an ORDERING
  effect, not a missing measurement: the measure runs BEFORE the splice, and in that batch the MO and PR
  regions did not yet exist in the published tree. The next batch's leg sees them (20 and 120 rows) and
  regresses against them properly.
- `WARN: a row-family region was not written (marker pair or empty emitter output) - the published rows
  for that family are a paste, not a measurement` is about the FR family: the batch's emitter loop has
  no FR spec and its `ROW_DIR` still points at the census directory, so the five cell-renderer rows are
  spliced rather than emitted. The census lane has identified exactly that and is fixing the emitter;
  until the FR spec lands, the FR rows are honest MEASUREMENTS but not yet emitted by the batch's own
  instrument — the difference between "measured and pasted" and "measured and emitted", and the ledger
  says which.

### Two corrections the permissions lane forced, recorded so they are not re-litigated

(1) THE GATE GUARD MUST KEY ON THE GATE'S OWN FOOTPRINT, not on "is any cargo running". The lane
shipped a guard that refuses while the `test-workspace.sh` wrapper is alive, while a live
`gate-batch.sh` exists, or while any process runs out of the main tree's
`rust/target/debug/deps/nudge_server-*` — and it exits 9 on an ORPHANED test binary even when the
wrapper is already gone (`GATE_WRAPPER=none CANONICAL_TEST_BINARY=39874` ⇒ still refuses). That is
the right predicate for two reasons: a sibling lane's build must not block the batch (a rule that can
never open starves the whole fleet), and a wrapper that died while its test binary keeps writing the
gate's log is exactly the case a `test-workspace.sh`-only check misses. The coordinator's earlier
"do not start while `pgrep -x cargo` is nonzero" was wrong for that reason and is withdrawn.

(2) THE MEMORY FIGURE IS DISK, NOT RAM. `vm_stat` on this 16 GiB box reports **4.16 GiB usable**
((free 4034 + inactive 252867 + speculative 16248) x 16384) with 5.4 GiB of swap already in use.
A sibling poller printing `avail_gib=33` was reading `df`, not memory — and a cold lane build that
decides on a 33 GiB figure is deciding on disk space. `df -k /Users/<you>` for disk, and
`(free + inactive + speculative) x 16384` for usable RAM; the `vm_stat` counters end with a PERIOD,
so an unstripped `int()` silently reads 0.

### The publication is blocked by exactly three rows, and the tree is green

Three consecutive batches (BM121, BM122, BM123) had a GREEN gate and a REFUSED publish, all with the
same cause:

    PR_REGRESSION PR-86: ledger CLOSED -> measured OPEN
    PR_REGRESSION PR-87: ledger CLOSED -> measured OPEN
    PR_REGRESSION PR-88: ledger CLOSED -> measured OPEN
    ABORT: ROW_FAMILY_LIVE_REGRESSION=1 - a CLOSED root-surface row reads open on the live port.

So the enforcement family of the row-level permission plane is the ONLY thing standing between a green
tree and a published ledger. Its rows are the ones that measure the fail-closed contract: a rule whose
predicate cannot be evaluated must EXCLUDE rows, never admit them. The live leg distinguishes the two
possible causes and must say which in its stamp: the port's rule still admits everything it should
exclude, OR the leg's SETUP still cannot write its rules (the write returns 0 rows, so the leg has no
material to enforce and every row reads OPEN). The second cause is the one observed on 2026-12-06
(`rule_sql=0`).

Two smaller items ride along: `MO_BLOCK_UNMARKED=1 rows_not_written=17` and
`PR_BLOCK_UNMARKED=1 rows_not_written=120` — the motion and permissions rows files still lack their
region's marker pair, so the batch refuses to WRITE those regions and they stay a paste rather than
an emitted measurement.

### WHICH of the two causes is still open for PR-86/87/88 — the tip says the product side is not done

The permissions lane's branch tip at 15:5xZ was `75ea5b61`, three commits ahead of `origin/main`:

    75ea5b61 Record the spec-meta pin's green and the rr script's own BUILD_RC bug
    264eb2ff Publish the precondition stamps so the audit's lost readings carry their reason
    31785b92 Prove the operand pin bites on the table row and correct the enum-walk reading

and `git diff origin/main...origin/feature/permissions-parity` shows **no change** in
`query/runner/rls.rs`, `events/record.rs` or `metadata/api/selection.rs`. So the work that landed is
INSTRUMENT-side (precondition stamps, the operand pin, a script bug), and the fail-closed PRODUCT
change for the enforcement family is NOT in the branch.

That narrows the open question to two, and the leg must say which in its stamp:
1. the product's enforcement path still admits rows it should exclude (the pin asserts the contract,
   the runtime does not honour it yet), or
2. the leg's SETUP still cannot write its rules — the write returns 0 rows, so the leg has no
   material to enforce and every row reads OPEN by construction.

Measured on 2026-12-06 the second shape was the one observed (`rule_sql=0`). Whichever it is, the fix
belongs to the permissions lane, and the publish stays refused until the live leg reads those three
rows CLOSED — a green gate that cannot publish is the system working, not failing.

### The cleanup pass: what was reclaimed and what was deliberately kept

The coordinator ran the repo's own rule over the fleet: `rust/tools/reclaim-build-cache.sh` (folded
branch + no process holding the directory + nothing written into it for 180 minutes) plus the
worktrees of finished lanes. Reclaimed **63.5 GiB** — the largest single item was the auth
transport lane's build cache at 61 GiB — and the volume went from ~92 GiB free to **149 GiB free**.
Three finished worktrees were removed with their local branches: `auth-transport`
(`feature/auth-transport-2`), `core-introspection` (`feature/core-introspection-2`) and `front-ui-2`
(`feature/front-ui-2`); each was already an ancestor of `origin/main`, idle, and clean. The auth
transport lane was told to recreate its worktree from the REMOTE branch, which still exists.

Kept on purpose, with the reason: `coverage-census`, `dto-field-parity`, `field-renderers`,
`front-ui`, `meta-converge`, `motion-parity`, `workflow-tier` and `permissions-parity` all have files
written inside the last 180 minutes or a process holding them — live lanes, not rubbish. The
`chat-surface-2` and `core-transport` worktrees are kept because their branches are NOT folded yet.
`rust/target/debug/incremental` is the gate's and was left alone (a cargo process was alive).

### The PR live leg's own stamps show it cannot ask a valid question — the blocker is the INSTRUMENT

The publish kept aborting on `PR_REGRESSION PR-86/87/88` (ledger CLOSED -> measured OPEN), but the
leg's own stamp says the measurement was not a verdict:

    PR_LIVE_TOKEN initial=alive minted=no reused=299/162
    PR_LIVE origin=http://127.0.0.1:3027 answered=yes mutation_fields=299 query_fields=162 reason=ok
    PR_RLS legs=5 live=1/3 marked=2/2 denied=200(-) control=3 narrow=3/3 restore=1/1
            rule_sql=1 pred_sql=1 swept_persons=0 swept_perm=0 swept_rules=0 target=1->1 echo=None

Read the counters: the setup DID write its rule (`rule_sql=1`, `pred_sql=1` — up from the `rule_sql=0`
of 2026-12-06), but the sweep found NOTHING to filter (`swept_persons=0 swept_perm=0 swept_rules=0`),
and the leg REUSED a token instead of minting its own (`minted=no`, `reused=299/162`). A leg with an
empty fixture and a reused token measures "the port serves rows" against a set that does not exist
and against a reference answer that may be stale. That is not a product verdict, and it is the same
class of failure as the offline pass that was superseded by the live pass earlier.

So the open question is INSTRUMENT-SIDE first, and the ledger's CLOSED state for PR-86/87/88 may well
be correct: the leg must (a) mint its OWN token inside the leg (a reused token is the thing that
produced a 31-row CEILING event), (b) sweep a fixture that actually CONTAINS persons, permissions and
rules to filter, and (c) stamp the swept counts next to the verdict so a reader can see the
measurement had material. Until then the publish's refusal is correct behaviour against an
untrustworthy measurement — the tree is green, and a green gate that will not publish a family whose
live measurement contradicts it is the instrument working.
