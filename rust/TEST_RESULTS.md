# Test results

Record the command, commit/build, environment and result. A green suite is evidence only
for the behavior it actually exercises.

## Baseline workspace gate

- Command: `bash tools/test-workspace.sh`
- Environment: `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_INCREMENTAL=false`
- Result: 1,181 passed, 1 ignored, 0 failed.
- Log: `/tmp/email-durability-baseline.log`.
- Note: this baseline predates the current icon slice.

## Current icon-slice gate

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed
  (log `/tmp/icon-clippy.log`).
- `bash tools/test-workspace.sh`: 1,187 passed, 1 ignored, 0 failed
  (log `/tmp/icon-workspace-gate.log`).

## Current overlay/navigation gate

- `cargo fmt --all --check`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `cargo test -p nudge-front-ui --lib -- --test-threads=1`: 149 passed, 0 failed.
- `cargo test -p nudge-front-app --bin nudge-front-app`: 55 passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `bash tools/test-workspace.sh`: 1,192 passed, 1 ignored, 0 failed
  (log `/tmp/overlay-workspace-gate.log`).
- Browser exercise on debug bundle `nudge-front-app-5c50779a6f0fdf5b.js` covered
  Modal focus entry/Escape/unmount, root inert and body overflow restoration,
  Popover dynamic mount/focus/Escape/unmount and bottom-to-top collision flip,
  Modal-over-Popover stacking with focus restoration, Menu arrow movement, Tabs
  arrow-focus/Enter activation and `ResizeObserver` indicator updates. Evidence is
  stored in `parity/overlays/browser-evidence.json` with two screenshots. This is
  behavior evidence, not an authenticated zero-diff visual certificate.

## Metadata/access-context gate

- `cargo test -p nudge-front-core -p nudge-front-app`: 62 front-core and 56 front-app
  tests passed.
- `cargo clippy -p nudge-front-core -p nudge-front-app --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,200 passed, 1 ignored, 0 failed.
- The live front-core metadata round trip remains ignored because `PARITY_TOKEN` is
  not set; the public client-config feature-flag shape was checked against the
  running 2.61.0 reference without credentials.

## Metadata-driven record UI gate

- `cargo test -p nudge-front-core`: 76 passed.
- `cargo test -p nudge-front-app`: 65 passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `cargo clippy -p nudge-front-core -p nudge-front-app --all-targets -- -D warnings`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `bash tools/test-workspace.sh`: 1,233 passed, 1 ignored, 0 failed.
- Coverage includes custom label identifiers, ViewField ordering/visibility,
  composite/relation display, generic create/edit payloads, metadata-driven
  List/Kanban/Calendar behavior and unchanged 240-slot virtualization.
- The browser `/object/people` check redirected to `/welcome`; no authenticated
  record-page E2E or visual parity is claimed.

## Icon slice

- `cargo check -p nudge-front-ui --all-targets`: passed.
- `cargo test -p nudge-front-ui icons::tests -- --test-threads=1`:
  22 passed, 0 failed.
- `cargo check -p nudge-front-core -p nudge-front-app --target wasm32-unknown-unknown`:
  passed.
- `cargo fmt --all --check`: passed at the time of writing.
- `bash tools/check-icon-catalog.sh`: both generated catalogs reproduce exactly after
  regeneration and `rustfmt`.
- Gallery SSR tests now render under `Owner::default()` because the complete custom
  catalog uses a keyed `<For>`; all five gallery tests pass.
- Browser comparison of the local gallery against the built reference:
  - sampled Tabler/custom address-book DOM: canonical match;
  - 40 exported custom icons: path geometry and computed styles match;
  - three special icons: canonical SVG match;
  - five tree-shaken custom assets: pinned source/raw SVG match.

## Differential baselines recorded in FEATURE-PARITY.md

- `tools/record-parity.py`: 0 gaps / 0 diffs.
- `tools/access-group-parity.py`: MATCH for the visible-company fixture.
- `tools/metadata-parity.sh`: object/field/option/index/search-field counts match.
- `tools/permissions-parity.py`: 29 historical `workspace.permissionFlags` differences
  were addressed by the 12-flag synchronization; re-run before treating this as current.

## Contextual navigation, settings and delivery gate

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,294 passed, 1 ignored, 0 failed against an
  isolated workspace database. Counts: nudge-core 5, front-app 81, front-core 86,
  front-ui 150 and server 972.
- `cargo test -p nudge-server command_menu -- --test-threads=1`: 10 passed.
- `cargo test -p nudge-server standard_objects -- --test-threads=1`: 16 passed.
- `cargo test -p nudge-server file:: -- --test-threads=1`: 11 passed, including SVG
  sanitizer and S3 multipart-response security cases.
- `cargo test -p nudge-server webhook:: -- --test-threads=1`: 66 passed.
- `TEST_REDIS_URL=redis://127.0.0.1:6381 cargo test -p nudge-server redis_scripts_enqueue_retry_finish_deduplicate_and_fence_leases`:
  passed against an isolated Redis 7 container; the container was removed afterward.
- Conditional command availability: six test groups passed; the port also ran 236
  differential cases against the pinned upstream evaluator with zero mismatches.
- Browser exercise on release bundle `nudge-front-app-912478bb4f14347a.js` covered
  Cmd-K and `/` opening, input focus, ARIA active-descendant, command-menu-over-Modal
  stacking, top-only Escape, focus return and shared scroll-lock restoration.
  Evidence: `parity/ui/command-menu-evidence.json` and
  `parity/ui/command-menu.png`. The gallery had no authenticated workspace token,
  so metadata commands, record search and authenticated visual parity remain open.

## Metadata filters, durable email delivery and RLS criteria-read gate

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,327 passed, 1 ignored, 0 failed against an
  isolated workspace database. Counts: nudge-core 5, front-app 94, front-core 88,
  front-ui 150 and server 990.
- `cargo test -p nudge-server email:: -- --test-threads=1`: 59 passed, including
  the queue policy tests and the Redis integration tests.
- `TEST_REDIS_URL=redis://127.0.0.1:6382 cargo test -p nudge-server email:: -- --test-threads=1`:
  passed against an isolated Redis 7 container; the container was removed afterward.
  Covered: enqueue/deduplicate, claim/lease expiry/reclaim, renew, retry release with
  backoff, attempt counting, complete/fail receipts and retention, ack re-queue, the
  fenced worker lease and an end-to-end worker delivery that records the receipt.
- `bash tools/test-workspace.sh` also covers the new database-backed metadata test
  `view_filter_and_sort_queries_are_workspace_scoped_and_project_frontend_shapes`,
  which found and fixed an `INT4`/`FLOAT8` mismatch in the `viewSorts` position column.
- `tools/access-group-parity.py` against the live `twenty-ref` container:
  - criteria-limited role: reference `visible n=1` and cold Nudge `visible n=1`,
    identical record ids;
  - rule without usable criteria: reference `denied` (`FORBIDDEN` /
    `PERMISSION_DENIED`, "Entity performing the request does not have permission")
    and cold Nudge `denied`;
  - the temporary role, rule, predicate group and predicate rows were removed again
    with `tools/access-group-parity.py --restore`.
- The Nudge server started with `tools/run-same-db-server.py` installs the email
  delivery worker and the webhook dispatcher against the shared database.

## Record index browser gate and metadata nested resolvers

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,330 passed, 1 ignored, 0 failed against an
  isolated workspace database. Counts: nudge-core 5, front-app 94, front-core 90,
  front-ui 150 and server 991.
- `metadata::api::service::db_tests::object_queries_resolve_nested_fields_and_relation_targets`:
  passed against the isolated database. It asserts the metadata API resolves
  `fieldsList` on objects, `relation.type` plus `relation.targetObjectMetadata`
  on fields (bounded to two nesting levels), that
  `labelIdentifierFieldMetadataId` carries the field id the way the reference
  does, and that the create response now lists the seeded name field. The
  reference shape was read from the live container before the port:
  `accountOwner -> {"type":"MANY_TO_ONE","targetObjectMetadata":{...}}` with
  `labelIdentifierFieldMetadataId` equal to the field id, not the universal
  identifier.
- Browser exercise on release bundle `nudge-front-app-7cef0e138c9b176b.js` at
  `/objects/companies` with a live workspace session: metadata-driven columns
  (Name, Creation date), two seeded company rows, "Showing 2 of 2", the filter
  builder's field list taken from field metadata including the many-to-one
  relation field, applying `name contains "Company A"` narrowing the table to
  one row and the count to 1, and removing the rule restoring both rows.
  Evidence: `parity/ui/record-filter-evidence.json`.
- Request budget on the same page: 13 fetch/XHR requests six seconds after load
  and still 13 ten seconds later. Before this slice the page issued 512 additional
  requests in eight seconds: the live-update effect re-subscribed on every
  metadata refresh and every metadata frame reloaded the list. The effect now
  derives the subscription target from a memo over the object name and ignores a
  repeated `updatedCollectionHash`.

## Routed record panel projection gate

- `cargo test -p nudge-front-core --lib`: 90 passed, including
  `relation_fields_without_metadata_stay_out_of_the_projection` and
  `a_nested_target_keeps_scalars_and_drops_its_own_relations`.
- Browser exercise on release bundle wasm `nudge-front-app-c8ee013d134fa948_bg.wasm`
  at `/objects/companies` with a live workspace session: opening a row routes to
  `/objects/companies/b5131124-…` and the panel renders the record fields (Name,
  Account Owner, Address, Annual Revenue, Domain Name, Linkedin, Created by,
  Last update, Updated by, Record ID). Escape returns the URL to
  `/objects/companies`, removes the panel and leaves no `inert` on `main`.
  Total fetch/XHR after the whole interaction: 28.
- Before this fix the panel body answered
  `Column "accountOwnerForCompanies" does not exist on "workspaceMember"`: the
  metadata now carries the nested target `fieldsList`, whose relation fields have
  no `relation` payload, and the projector treated a relation field without
  metadata as a scalar column. The projector now drops `RELATION` and
  `MORPH_RELATION` fields that have no relation metadata, which is how the
  reference shapes the same selection.

## Standard index view sweep

- `NUDGE_TEST_DATABASE_URL=<isolated database> cargo test -p nudge-server the_index_view_sweep --
  --test-threads=1`: passed. The fixture signs a workspace into the standard objects,
  deletes its `core.view` and `core.viewField` rows, runs
  `backfill_missing_index_views`, and asserts the same view and view-field counts return;
  a second sweep leaves the counts unchanged.
- Building the sweep surfaced that `core."objectMetadata"` has no `deletedAt` column in the
  ported schema: the first scan raised `column om.deletedAt does not exist` and the sweep
  silently returned zero candidates. The scan now checks object presence only.

## Not yet run for the current slice

- Release frontend build and WASM size comparison.
- Full browser interaction/visual regression for non-icon components.
- Side-by-side browser comparison of the record filter builder against the
  authenticated reference UI.

## 2026-11-29 view mutation slice

- `cargo test -p nudge-server metadata::api -- --test-threads=1` against a throwaway database:
  65 passed, 0 failed. New tests:
  `metadata::api::service::db_tests::view_mutations_create_update_and_destroy_a_named_view`
  (create TABLE view, copy view fields with auto positions, filters with auto
  `positionInViewFilterGroup`, sort, rename through `updateView` with `key` ignored,
  destroy + FK cascade to children, Kanban `viewGroup` seeding, last-view refusal) and
  `view_creation_guards_reject_reserved_keys_and_invalid_shapes` (reserved key, duplicate
  universalIdentifier and INDEX key, unknown object, Kanban/Calendar/limit validation,
  canonical view-field conflict, operand whitelist, filter group create/update/destroy cascade).
- `standard_objects::tests::the_index_view_sweep_recreates_views_missing_from_a_workspace` now
  loops over both `CREATED` and `ACTIVE` activation statuses.
- Live check against the local dev database with `NUDGE_STANDARD_VIEW_BACKFILL=true`: the first run
  reported 49 backfilled workspaces but the signed-in fixture workspace was skipped, which exposed
  that the sweep only matched `activationStatus = 'CREATED'` while real Twenty workspaces are
  `ACTIVE`. After widening the scan (`standard_objects.rs:1246`) a second run backfilled 13 more
  workspaces, and the people index rendered the standard INDEX view columns
  (Name, Emails, Created by, Company, Phones, Creation date, Job Title, Linkedin) instead of the
  two-column fallback.
- The local dev database `nudge` therefore now holds standard INDEX views and view fields for the
  workspaces that lacked them; the reference container database was not touched.
- Correction on 2026-11-29: there is no `nudge` database on `infra-db-1` any more. The database
  list is `42` databases and none of them is named `nudge`; the parity fixture workspace
  `workspace_2uyacdvjhehfx4qxnjecohfkd` lives in `twenty_ref`, which is the database the
  `twenty-ref` container uses. The "local dev database" wording above is stale.

## 2026-11-29 create view browser slice

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,335 passed, 1 ignored, 0 failed. Counts: nudge-core 5,
  front-app 95, front-core 90, front-ui 150 and server 995
  (log `/tmp/nudge-workspace-gate-view-flow.log`).
- Browser exercise in the Qoder in-app browser against the Nudge server on
  `http://127.0.0.1:3000/objects/people`, served from the server itself, with the session handed
  to the page through a short-lived localhost broker that was deleted afterwards:
  - the view picker trigger reads `All People` and the table shows the eight standard INDEX
    columns with their geometry;
  - the picker lists `All People`, the other workspace views, the four view types and
    `Create view`;
  - `Create view` opens the panel; the name field accepts `Browser Verified View` and the type
    select reads `TABLE`;
  - submitting sends `createView`, `createManyViewFields`, `createViewFilter` and `createViewSort`
    (the source INDEX view carried one filter and one sort, so the copy path issued all four);
  - the new view appears in the picker marked selected, the trigger reads `Browser Verified View`,
    `localStorage nudge.viewId.people` holds the new view id and `nudge.view.people` holds `TABLE`;
  - the eight `viewField` rows of the new view, in position order, are exactly the eight rendered
    column headers;
  - a hard reload restores the view: the trigger still reads `Browser Verified View`, the columns
    are unchanged and `nudge.viewId.people` still points at the new view.
  - Evidence: `parity/ui/create-view-flow-evidence.json` and
    `parity/ui/create-view-mutations.json` (the four request/response shapes).
  - The in-app browser synthetic click does not run the native form activation behaviour, so the
    form submit was dispatched with the standard DOM `requestSubmit()` path. The accessibility
    clicks on the picker trigger, the `Create view` menu item and the name field are real.
  - A screenshot needs the Browser panel visible; `tab.screenshot()` reported
    `NATIVE_BROWSER_VIEWPORT_UNAVAILABLE`, so no image is stored for this slice. The DOM,
    computed-style and geometry reads are the evidence.
- Three defects were found by that exercise and are fixed in this slice:
  - every record page aborted the WASM instance on load. `leptos_router` 0.8.17 rebuilds the
    matched nested route once the loaders resolve, which disposes the record index component
    while its metadata task was still in flight; the task then read a disposed signal and the
    panic (`panic = "abort"`) killed the page. The frontend tasks now run through
    `spawn_local_scoped_with_cancellation` (`crates/front-app/src/app.rs:114`,
    `crates/front-ui/src/lib.rs:11`), so they are aborted with their owner.
  - the view picker trigger read `selected_view_label` statically, so the label never left `All`
    after a view was selected (`crates/front-app/src/record_index.rs:1163`).
  - `RecordViewType::as_str` returned `table` while the metadata API accepts `TABLE`, so
    `createView` was rejected with `Field "type" must be one of TABLE, KANBAN, ...`, and the type
    select never showed a value (`crates/front-app/src/record_views.rs:41`).

## 2026-11-29 column visibility slice

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,338 passed, 1 ignored, 0 failed. Counts: nudge-core 5,
  front-app 98, front-core 90, front-ui 150 and server 995
  (log `/tmp/nudge-workspace-gate-columns.log`).
- New unit tests in `crates/front-app/src/records.rs`:
  `an_existing_view_field_is_updated_in_place`,
  `a_new_column_is_created_after_the_last_position_with_size_one_hundred` and
  `the_last_position_only_counts_the_fields_of_the_same_view`. They pin the upstream
  `useChangeRecordFieldVisibility` rules: an existing view field is updated in place, a new one is
  created with `size: 100` and `position: lastPosition + 1`, and the last position only counts
  the fields of the same view.
- Browser exercise in the Qoder in-app browser on `/objects/people`, every entry driven with an
  accessibility click on the Columns button and on the menu entry:
  - the Columns menu lists the 24 fields of the person object and marks the eight visible columns
    as checked;
  - hiding `Linkedin` sent `updateViewField` and the column disappeared from the table;
  - adding `Last update` sent `createViewField` and the column appeared; the new `viewField` row
    has `size: 100` and `position: 8`, the last position plus one;
  - hiding `Job Title` set `isVisible` false on its `viewField` row and the column disappeared;
  - showing `Linkedin` again set `isVisible` back to true and the column came back.
  - Evidence: `parity/ui/column-visibility-evidence.json`.
- The Menu item now carries a `value` so the record index can address an entry by field id; the
  label stays the visible text and the two `Emails` fields of the person object stay independent.

## 2026-11-29 live reference comparison for the view plane

- Reference: container `twenty-ref`, Twenty 2.61.0, `http://127.0.0.1:3001`; the fixture token is
  issued by Nudge and accepted by the reference because both read `twenty_ref` and share the JWT
  secret. Captured evidence: `parity/reference/view-metadata-schema.json`,
  `parity/reference/view-roots-comparison.json`, `parity/reference/create-view-comparison.json`.
- `getViews` returns the same 25 rows with the same keys on both sides; `getViewFields` returns the
  same list on both sides.
- `createView` on the people object: the reference answers `FORBIDDEN` "You do not have permission
  to create workspace-level views" for the fixture member, and the port answers the same message
  with the same code after the guard was ported. Before the guard the port created the view, which
  the live comparison exposed.
- `bash tools/test-workspace.sh`: 1,342 passed, 1 ignored, 0 failed. Counts: nudge-core 5,
  front-app 98, front-core 90, front-ui 150, server 999.
- New server tests: `the_upstream_view_roots_return_plain_lists_filtered_by_object`,
  `view_updates_accept_the_upstream_nested_payload`,
  `view_groups_and_view_field_groups_are_mutable` and
  `view_mutations_follow_the_upstream_view_permission_guard`.

### Data state of the shared `twenty_ref` database

The Nudge dev server and the reference container both use the `twenty_ref` database in the
`infra-db-1` container; there is no separate Nudge development database. The standard index view
sweep (`NUDGE_STANDARD_VIEW_BACKFILL=true`) therefore wrote 1,551 views and 9,060 view fields
into it for the 62 workspaces that had no index view, all of them workspaces created by Nudge
sign-ups rather than by Twenty. The rows were compared field by field against the rows Twenty
itself seeds: same `universalIdentifier` values, same view field order, same sizes, same
`isCanonical`, `key`, `icon`, `groupLoadLimit` and `visibility`. The reference container reads
those rows without complaint and its own `getViews` answers 25 views per workspace. No row was
deleted.

### Browser check of the create view flow with the private toggle

`parity/ui/create-view-private-evidence.json` records the flow on `/objects/people` in the built-in
browser: the picker lists the named index view `All People`, `Create view` opens a panel with a name
field, a `Private` checkbox and a type select. A workspace level create is refused with the same
message the reference returns for that member, and a private create writes a view row with
`visibility = UNLISTED`, a `createdByUserWorkspaceId` and the eight copied view fields, keeps the
new view selected through `localStorage nudge.viewId.people` and survives a hard reload. The probe
view was destroyed again through `destroyView`.

### Live merge check against the reference (2026-11-30)

The merge roots were compared by GraphQL introspection: the reference and Nudge expose the same
`mergePeople`, `mergeCompanies`, `mergeTasks`, … mutations with `ids`, `conflictPriorityIndex` and
`dryRun`. Two probe person records were created on Nudge, `mergePeople` with `dryRun: true`
returned a preview id and with `dryRun: false` returned the priority record id while the second
record disappeared; both probe records were deleted afterwards. Evidence:
`parity/reference/merge-people-live.json`.

### File upload flow (2026-11-30)

Live on the local stack: `createFileUpload` with `fileFolder: files-field` and the person's FILES
field returned a signed upload URL, `PUT` of the bytes answered 204 and `completeFileUpload`
returned the file with its path, size and signed download URL. The first attempt failed with
`STORAGE_INCONSISTENT` / `no column found for name: workspace_id`, which the `sqlx` rename fix in
`crates/server/src/file/upload.rs` resolves; `file::upload::db_tests` now covers the row mapping.
The probe file row and its bytes were removed afterwards.

### Metadata events (2026-11-30)

`metadata::api::service::db_tests::view_mutations_publish_metadata_events_to_the_subscribers`
asserts the created and deleted events reach a subscribed stream with the upstream names
(`metadataName: view`, `type: created|deleted`) and the record payload. The live browser check is in
`parity/ui/metadata-event-evidence.json`. `bash tools/test-workspace.sh`: 1,345 passed, 1 ignored,
0 failed (server 1,001).

`metadata::api::service::db_tests::index_mutations_publish_metadata_events_to_the_subscribers`
covers the index create and delete events. The workspace branches `rls-criteria-deny-37` and
`channel-visibility-36` are ancestors of main, so nothing of theirs is left unmerged.

`metadata::api::service::db_tests::update_many_objects_publishes_one_event_per_updated_object`
asserts one `objectMetadata updated` event per input in a batch. Full workspace gate: 1,346
passed, 1 ignored, 0 failed.

### Database user-input errors (2026-11-30)

`query::runner::tests` covers unique, bind, not-null, foreign-key, restrict and unknown SQLSTATE
classification. `query::entry::graphql::tests::database_user_input_errors_keep_the_upstream_code_and_guidance`
checks the GraphQL payload has code BAD_USER_INPUT and the upstream guidance, without subCode.
Full workspace gate: 1,348 passed, 1 ignored, 0 failed.

### findMany-first2 company-edge verification (2026-11-30)

After refreshing the cached parity session through the normal login-token exchange, the live
`findMany-first2` scenario on commit `386aaac` returned MATCH for both `anchorPersonId` and
`findMany`, with 0 gaps and 0 diffs. The later composite projection merge `b9d93a5` changed the
shared select builder used by `findMany`; the company-edge divergence reported after `7d553ed`
is not present on the current HEAD. Evidence: `parity/reference/find-many-first2-verification.json`.
No database rows were deleted or modified.

### Email templates and webhook delivery merge (2026-11-30)

`feature/email-templates` was reviewed against exact Twenty 2.61.0 source and merged at
`3d2ffcc`. All production upstream email templates are covered by rendered-output/hash tests;
the upstream non-production test email is not exposed. Webhook event IDs are generated at
event production, receiver HTTP failures are terminal, processing failures retain bounded
queue retries, and legacy queued payloads without `eventId` remain readable. Main gates passed:
fmt, workspace clippy with `-D warnings`, wasm check and 1,025 server tests (0 failed). After
rebuilding and restarting Nudge, `findMany-first2` and the API shell comparison both reported
0 differences; the authenticated People page loaded with no console errors or failed requests.
Live reference webhook delivery and Redis integration remain follow-up gates.

### Read-only record parity sweep (2026-11-30)

All 11 read-only `record-parity.py` scenarios matched Twenty 2.61.0 on commit `8375393` with
0 gaps and 0 diffs: findMany-first2, findOne, company-filter, orderBy-pagination,
error-bad-filter, rest-findMany, filter-operators, bad-cursor, reverse-relation,
order-nulls-first and rest-detail. Mutation/merge scenarios were excluded because they create
and destroy records. Evidence: `parity/reference/read-only-record-parity-2026-11-30.json`.

### Dual-token REST parity harness (2026-11-30)

`feature/parity-harness-token-fix` was merged at `ed4bd77`. The harness now routes `NODE_TOKEN`
only to the Twenty reference and `RUST_TOKEN` only to Nudge, with an offline token-routing
selftest. The selftest passed and all 18 live REST error/shape cases matched with 0 differences.
The existing parity-pair loader remains the only credential fallback and keeps its `/tmp` mode
0600 handle; no credentials were printed or committed.

### Webhook replay and worker regression coverage (2026-11-30)

`feature/webhook-regression-coverage` was reviewed and merged at `5c12d48`. The new tests prove
canonical fallback event IDs are stable across recursively reordered producer-ID-less events,
receiver HTTP failures finish terminally through `process_claimed`, and subscription-reload
failures retain bounded queue retries. The branch passed full workspace gates with 1,028 server
tests; the focused webhook suite passed 71 tests, including explicit isolated Redis integration.

### Dependency security upgrade (2026-11-30)

`feature/security-advisory-fixes` was reviewed and merged. `cargo audit` now reports zero
vulnerabilities (three unmaintained warnings remain): crypto-bigint 0.7.11, libsqlite3-sys 0.39.0,
quick-xml 0.41.0 and rsa 0.10.0. OIDC remains RS256/PKCS#1 v1.5 with issuer/audience/expiry checks,
XML entity handling remains bounded, and SVG attribute decoding strengthens sanitization. Main
fmt, workspace Clippy with `-D warnings`, wasm check and 1,033 server tests passed after the merge.

The security-updated release server also re-passed all 11 read-only record parity scenarios with
0 gaps and 0 diffs, and the authenticated People page loaded with no console errors or failed
requests. Evidence: `parity/reference/read-only-record-parity-security-release-2026-11-30.json`.

### SAML XML parsing contract and Redis-gated test coverage (2026-11-30)

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,394 passed, 1 ignored, 0 failed against an isolated
  workspace database and an isolated Redis container. Counts: nudge-core 5, front-app 99,
  front-core 90, front-ui 150 and server 1,050. Log: `/tmp/saml-redis-workspace-gate.log`.
- The five Redis-backed tests ran inside the harness instead of skipping:
  `auth::sso::saml::tests::redis_replay_guard_consumes_an_assertion_only_once`,
  `email::queue::tests::redis_scripts_cover_retention_idempotency_and_fencing`,
  `email::queue::tests::redis_scripts_release_for_retry_and_fence_a_second_worker`,
  `email::worker::tests::the_worker_delivers_a_queued_email_and_records_the_receipt` and
  `webhook::queue::tests::redis_scripts_enqueue_retry_finish_deduplicate_and_fence_leases`.
- `NUDGE_REQUIRE_REDIS_TESTS=1 cargo test -p nudge-server redis_replay_guard` without
  `TEST_REDIS_URL` fails with "TEST_REDIS_URL must be set when NUDGE_REQUIRE_REDIS_TESTS is
  set", which is the guard against the replay test reporting success without having run.
- The SAML response parser refuses document types and undeclared entities: a document type
  declaration, an internal entity declaration, an external entity declaration, a nested
  entity expansion and an undeclared entity reference in text or in an attribute value are
  all rejected. The stored-certificate success, wrong-certificate, wrapped duplicate, email
  precedence, onboarding and membership tests are unchanged and pass.

### Merged with origin/main 250fe97 (2026-11-30)

- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,417 passed, 1 ignored, 0 failed. Log:
  `/tmp/merge-workspace-gate.log`. Counts: nudge-core 5, front-app 99, front-core 90,
  front-ui 150, gen-tokens 0 and server 1,073. The harness header printed
  `Running workspace tests against isolated database nudge_workspace_test_3867, isolated
  redis 64247 and metadata redis redis://127.0.0.1:6380/15`, which is the merged
  configuration: main's metadata Redis and the isolated container coexist.
- Both Redis families executed in the same run: the SAML replay guard, the two email queue
  scripts tests, the email worker delivery test and the webhook queue scripts test against
  the ephemeral container, and
  `metadata::api::events::tests::redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation`
  plus `webhook::queue::tests::redis_metadata_jobs_are_enqueued_claimed_and_delivered`
  against the metadata database.
- Parallel execution was tried first and is not viable: without `--test-threads=1`,
  `webhook::queue::tests::redis_scripts_enqueue_retry_finish_deduplicate_and_fence_leases`
  and `webhook::service::tests::process_claimed_retries_subscription_reload_failures_only_to_the_queue_limit`
  failed intermittently across three runs because both use the fixed
  `nudge:webhook:delivery:v1` queue prefix on the same database. The harness and the gate
  job therefore keep serial execution.
- Open, outside this merge: the CI gate job on origin/main is red by itself. Run
  46370070309 failed with `1054 passed; 3 failed`, the three
  `query::record_export::tests::*` cases that expect `NUDGE_TEST_DATABASE_URL` at
  `crates/server/src/query/record_export.rs:1320`. That job sets no database URL, so those
  tests can only pass in the `db-tests` job. The record-export tests are not touched here.
  Closed by the follow-up below.

### Record-export lifecycle tests moved to the database job (2026-11-30)

- CI evidence: run 46376547524 on `4c3f19b` failed only in `fmt, clippy and tests` with
  `test result: FAILED. 1071 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished
  in 14.80s`. The three failures all panicked at
  `crates/server/src/query/record_export.rs:1320:14` (`.expect("lifecycle tests require the
  isolated workspace test database")`): `fixture_cleanup_retains_the_file_row_when_storage_delete_fails`,
  `fixture_download_rechecks_changed_permissions_and_removes_the_export` and
  `fixture_http_sse_download_is_bound_to_auth_single_use_and_cleans_up`.
- The gate job provisions Redis only, and the fixture additionally hardcoded
  `redis://127.0.0.1:6380`, the developer machine's metadata port, so no hosted runner could
  have satisfied it even with Postgres. `http_export_fixture` now reads its Redis URL from
  `crate::test_support::test_redis_url()` (`record_export.rs:1326-1327`).
- `cargo fmt --all --check`: passed.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo check -p nudge-front-app --target wasm32-unknown-unknown`: passed.
- `bash tools/test-workspace.sh`: 1,417 passed, 1 ignored, 0 failed (server 1,073). Log:
  `/tmp/followup-workspace-gate.log`. The three lifecycle cases still pass there, now against
  the harness's ephemeral Redis instead of the local 6380 instance, alongside
  `redis_replay_guard_consumes_an_assertion_only_once`.
- CI-equivalent, against a freshly created isolated database and a fresh Redis container:
  - gate command `cargo test -p nudge-server -p nudge-core -- --test-threads=1 --skip
    query::record_export::tests::fixture_` with `TEST_REDIS_URL`, `TEST_METADATA_REDIS_URL`
    and `NUDGE_REQUIRE_REDIS_TESTS`, no database URL: nudge-core 5 passed, server
    `1070 passed; 0 failed; 3 filtered out` in 18.77s.
  - db-tests command `cargo test -p nudge-server -- --test-threads=1
    query::record_export::tests::fixture_` with `NUDGE_TEST_DATABASE_URL` and `TEST_REDIS_URL`:
    `3 passed; 0 failed; 1070 filtered out` in 11.11s.
- Metadata Redis stays on database 15 and the general Redis tests stay on their own instance;
  both the gate and the db-tests steps keep `--test-threads=1`.
- Harness cleanup no longer drops a database. `tools/test-workspace.sh:35-37` removes only the
  ephemeral Redis container, and the run header reports the retained database. Re-ran
  `bash tools/test-workspace.sh`: 1,417 passed, 1 ignored, 0 failed (server 1,073 in 67.58s).
  Log: `/tmp/nodrop-workspace-gate.log`. Header:
  `Running workspace tests against isolated database nudge_workspace_test_81197 (retained after
  the run), isolated redis 57719 and metadata redis redis://127.0.0.1:6380/15`. After the run
  `nudge_workspace_test_81197` still exists on the instance and the
  `nudge_test_redis_81197` container is gone; `twenty_ref` is untouched at 67 workspaces.

### GraphQL GroupBy argument surface and visibility masking (2026-11-30)

- Reference tree verified at the pinned commit before reading it:
  `git -C /Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0 log --oneline -1` returns
  `4bac2940dcd Emit permissions metrics for adoption, access group sync, propagation and the read
  path (#31148)`.
- The GroupBy root published `includeRecords: Boolean`, but the 2.61.0 schema builder declares only
  `groupBy`, `filter`, `orderBy`, `orderByForRecords`, `viewId`, `limit`, `offsetForRecords`
  (`workspace-schema-builder/utils/get-resolver-args.util.ts:183-212`). `includeRecords` appears in
  the direct-execution allowlist instead
  (`direct-execution/utils/assert-group-by-args.util.ts:27-36`). Removed from the SDL
  (`query/entry/schema.rs:328`) and introspection (`query/entry/graphql.rs:3058-3062`); the
  validator keeps it (`query/entry/graphql.rs:1234-1242`), mirroring the same asymmetry upstream
  has. `schema.rs` now asserts the full argument string and that `includeRecords` is absent.
- Two aggregate lists disagreed: introspection omitted Currency, the resolver candidate list
  omitted RawJson, TsVector, Files, Position and composites, so the resolver accepted aggregates the
  schema never published. One shared predicate `is_group_by_aggregatable_field`
  (`query/entry/schema.rs:366`) now drives both (`query/entry/graphql.rs:1521-1524`).
- `maxSubject` was asserted on a Text column, which upstream cannot aggregate: min/max are gated on
  `isFieldMetadataDateKind` (DATE | DATE_TIME only,
  `twenty-shared/src/utils/fieldMetadata/isFieldMetadataDateKind.ts:3-9`, applied at
  `get-available-aggregations-from-object-fields.util.ts:77`). The product code was correct and the
  assertion was not. Replaced with `countUniqueValuesSubject` plus `maxCreatedAt`, which keeps
  date-kind coverage, and the unit test now asserts `minSubject` is rejected rather than merely
  dropping the case. Same reasoning for the group counts: a fourth message seeded earlier in that
  test joins the `isDraft = false` group, so 2 became 3; the masking assertion was added, not
  removed.
- `group_by_with_records` had no caller left, so it and its re-export are gone.
- New coverage: `group_by_relation_dimension_masks_channel_restricted_target_field`
  (`query/visibility.rs:2861`) groups `messageChannelMessageAssociations` by
  `{"message": {"subject": true}}` over a real MANY_TO_ONE relation and shows the channel outsider
  never receives the restricted subject; three unit tests in `query/entry/graphql.rs:3830+` cover
  groupable field types, the declared-aggregate gate, and the order/aggregate coupling.
  `attachment.targetMessage` turned out to be MORPH_RELATION, so it cannot exercise the join path.
- The channel-visibility DB tests could not have run in CI: both early-returned when
  `NUDGE_TEST_DATABASE_URL` was absent, and no job provided it. They now use the loud `.expect`
  idiom (`query/visibility.rs:2097`, `2863`) and run in `db-tests`, excluded from `gate` by module
  path the way `query::record_export::tests::fixture_` already is. Confirmed the failure mode is
  real, not cosmetic: with no database URL the pair reports
  `0 passed; 2 failed` instead of skipping.
- Local reproduction of both CI commands: gate-equivalent (no database URL, `TEST_REDIS_URL`,
  `TEST_METADATA_REDIS_URL`, `NUDGE_REQUIRE_REDIS_TESTS=1`) → nudge-core 5 passed, server
  `1076 passed; 0 failed; 5 filtered out` in 14.11s. db-tests-equivalent
  (`query::visibility::db_tests`) → `2 passed; 0 failed; 1079 filtered out` in 3.04s.
  Logs: `/tmp/ci_gate.log`, `/tmp/ci_dbtests.log`.
- Gates on the merged tree (`7023c71`, origin/main `19bcb0f` merged in):
  `cargo fmt --all --check` exit 0; `cargo clippy --workspace --all-targets -- -D warnings` exit 0
  (`/tmp/clippy_m.log`); `cargo check -p nudge-front-app -p nudge-front-ui -p nudge-front-core
  --target wasm32-unknown-unknown` exit 0 (`/tmp/wasm_m.log`); `bash tools/test-workspace.sh` exit 0
  → 1,425 passed, 1 ignored, 0 failed (server 1,081 in 59.62s), log `/tmp/ws_m.log`, header
  `Running workspace tests against isolated database nudge_workspace_test_5817 (retained after the
  run), isolated redis 63825 and metadata redis redis://127.0.0.1:6380/15`. Both
  `query::visibility::db_tests` cases appear as `... ok` in that log, so they executed rather than
  skipped. `twenty_ref` untouched at 67 workspaces before and after.
- Merge fallout, not a GroupBy defect: `application_id` reached `AuthContext` through the branch
  commit `5866b7f`, so the two fixtures on origin/main that build an `AuthContext` needed the field
  (`query/record_export.rs:2185`, `metadata/api/service.rs:2220`). Three `sqlx::query(&String)`
  calls in the visibility tests needed `sqlx::AssertSqlSafe`; they predate the merge and mean the
  branch's DB tests had never compiled under `--all-targets`.
- The REST group-by endpoint used to keep its own `group_by` call (`query/entry/rest.rs:426`) with
  no records or `orderByForRecords`; the finding-5 section below replaces that. Still open: the SDL
  types GroupBy `filter` as `JSON` while upstream emits the object filter input type; that
  difference is common to every resolver in this entry layer and is untouched here.

### Relation filters fold the target object's permissions into the join (2026-11-30)

Third review blocker on the same permission boundary, ported against Twenty 2.61.0
(`4bac2940dc`). A filter on a related record used to compile to a plain join or `EXISTS` with the
target's own row-level and access-group predicates nowhere in it, so `{"company": {"name": {"eq":
"Hidden"}}}` answered with the root rows whose company the actor is not allowed to see. Two separate
leaks: the predicate itself, and the target's field permissions, which the caller only checked
against the root object.

Upstream folds both. `applyRowLevelPermissionPredicates`
(`workspace-repository.ts:2062-2092`) walks every alias the builder created — `getJoinAliases()`
(`workspace-select-query-builder.ts:124-134`) returns join clauses *and* exists-filter clauses — and
pushes the result through `denyAccessForAlias` (`:2288`, an `ALWAYS_FALSE_CONDITION`) or
`addConditionForAlias` (`:2308`), both of which land in `addJoinCondition` (`:797-810`) and write
`additionalOnConditions` on the join clause and the exists clause. `build-select-statement.util.ts:594`
renders them inside the `ON`, with the child `deletedAt IS NULL` guard at `:628-631`. Per-alias
column checks come separately from `assertCanRunOperationOrThrow({selectedColumns})`
(`workspace-repository.ts:2026-2059`), and role-wide readability of a relation key is enforced by
`assertFieldIsReadableOrThrow` in `common-query-filter-field.parser.ts:119-123` at
`MAX_RELATION_FILTER_DEPTH = 1`.

- One decision point for both shapes: `alias_access_condition` (`query/runner/rls.rs:205`) returns
  `"FALSE"` when the role cannot read the target object at all, otherwise the resolved predicates of
  `row_access_filter_with_alias`, and `None` when the object carries no row-level condition. The two
  attachment functions only differ in where they put the result —
  `attach_relation_access_conditions` (`rls.rs:143`) appends to each `EXISTS` target's conditions,
  `attach_relation_join_access_conditions` (`rls.rs:176`) adds them to the `ON` of the to-one joins.
- `RelationJoin` gained `access_object`/`conditions` (`query/runner/find_many.rs:481`, `:510`,
  `:521`) and `sql() folds each condition into the `ON`. The field is `Option` because
  `add_group_by_relation_join` (`query/runner/group_by.rs:798-866`) already builds its own access
  predicate for grouped dimensions; registering those as targets would apply the same condition
  twice and duplicate the bind parameters.
- `ClauseKind::ExistsToken` gained `additional_conditions` (`query/filter/model.rs:297`), rendered in
  `resolve_clause` (`query/runner/base.rs:605`) before the inner filter. The compiler still leaves it
  empty: the runner owns access predicates, the compiler owns shape.
- Call sites: `find_many.rs:146`/`:156`, `aggregate.rs:139`/`:152`, `group_by.rs:246`/`:302` get both
  halves; `find_one.rs:63`, `mutation.rs:193`, `search.rs:580` get the `EXISTS` half only because
  those paths never call `collect_filter_relation_joins` — a to-one relation filter there still
  compiles without a join, which is the remaining gap noted below.
- `validate_filter_read` now checks nested keys against the *target* object's unreadable fields
  (`query/runner/permissions.rs:212-227`) instead of matching them only against the root's id set.
  A target the role cannot read is deliberately not rejected here — the folded `FALSE` makes the
  relation match nothing, which is what upstream does.
- New coverage: `to_one_relation_filters_join_the_target_objects_row_access_predicate`
  (`query/runner/rls.rs:2044`) asserts the `ON` clause is free of the target predicate before the
  fold and carries `"person_company"."status" = :status` plus the `"ACTIVE"` parameter after it;
  `to_many_relation_filters_fold_the_target_predicate_into_the_exists` (`rls.rs:2088`) does the same
  for the `EXISTS` path on a one-to-many. Against a real database:
  `relation_filters_fold_the_target_objects_row_level_permissions`
  (`permissions/access_group.rs:3275`) seeds two people and two companies, gives the company object a
  `name IS 'Visible'` rule and the person object a `jobTitle IS 'ok'` rule, and shows
  `{company:{name:{eq:"Visible"}}}` returns 1 while `{company:{name:{eq:"Hidden"}}}` returns nothing —
  the unfiltered person read still returns 2, so the person rule alone is not what hides the row.
  `relation_filters_on_a_denied_target_object_match_nothing` (`access_group.rs:3357`) turns on access
  groups and private records, proves the company object is `PERMISSION_DENIED` on its own, and shows
  the relation filter over it yields nothing instead of revealing the row. `access_group.rs` also
  gained `insert_rule` (`:2558`), the object-generic builder the person rules need; the company wrapper
  now delegates to it and keeps the cache-clear and flag-update steps.
- Proof the tests can fail: with `alias_access_condition` returning `Ok(None)` unconditionally, the
  `relation_filters` selection drops from `6 passed; 0 failed` (`/tmp/rel_restored.log`) to
  `2 passed; 4 failed` (`/tmp/neuter_rel.log`) — the two `rls` unit tests report the `ON` clause and
  the `EXISTS` subquery missing the target predicate, and both database cases fail on row counts.
  Restoring only the product code brings the same selection back to `6 passed`; no assertion was
  edited.
- Where each high-severity finding is now executed: REST GroupBy unreadable fields — unit
  `rest_masking_still_rejects_group_by_fields_the_role_cannot_read` (`query/runner/base.rs:1211`) and
  route-level database
  `group_by_rejects_fields_the_role_cannot_read_before_running_sql` (`query/runner/aggregate.rs:760`),
  which asserts `PERMISSION_DENIED` for both an unreadable dimension and an unreadable
  `percentageNotEmpty` aggregate and that a readable grouping still returns its two groups.
  Restricted-filter oracle — database
  `restricted_field_filters_cannot_reveal_group_counts` (`query/visibility.rs:2985`). Relation-filter
  RLS — the four tests above. The percentage decode fix (`c602a36`) is covered by
  `percentage_aggregates_decode_as_numbers_in_aggregate_and_group_by` (`query/runner/aggregate.rs:627`).
  Harness log lines for each: `1052`, `1061`, `823`, `824`, `1051`, `1110`, `1111`, `1130`.
- The EOF blank line that `git diff --check origin/main..HEAD` flagged at `rust/TEST_RESULTS.md:609`
  is gone; `git diff --check` is clean for the working tree and after the commit.
- Gates on this tree: `cargo fmt --all --check` exit 0; `cargo clippy --workspace --all-targets --
  -D warnings` exit 0 (`/tmp/clippy_rel3.log`, re-run after the tests as `/tmp/clippy_final.log`);
  `cargo check -p nudge-front-app -p nudge-front-ui -p nudge-front-core
  --target wasm32-unknown-unknown` exit 0 (`/tmp/wasm_rel.log`, re-run as `/tmp/wasm_final.log`);
  `bash tools/test-workspace.sh` exit 0 → 1,436 passed, 1 ignored, 0 failed (server bin 1,092 in
  134.26s), log `/tmp/ws_rel.log`, header `Running workspace tests against isolated database
  nudge_workspace_test_93613 (retained after the run), isolated redis 63486 and metadata redis
  redis://127.0.0.1:6380/15`. All six high-severity cases above appear as `... ok` in that log
  (`823`, `824`, `1051`, `1110`, `1111`, `1130`), so they executed rather than skipped. `twenty_ref`
  is untouched (67 rows in `core.workspace`, same as before the run); the only databases written are
  the harness's own `nudge_workspace_test_93613` and the local scratch `nudge_pct_test_20261130`.
- Open: `find_one.rs:63`, `mutation.rs:193` and `search.rs:580` only reach the `EXISTS` fold. They
  never call `collect_filter_relation_joins`, so the to-one branch of the compiler
  (`query/filter/model.rs:653`, a plain group of child-alias predicates) has no join on those paths
  for the target predicate to fold into. What a to-one relation filter actually returns there — a
  database error on the unresolved alias, or a match — was not measured in this session, so it is
  recorded as open rather than assumed safe.

### GroupBy per-group records rank before the page cut (2026-11-30)

Fourth review blocker. The group query published `jsonb_agg(id::text)` — no ordering — and the
GraphQL root then issued one `find_many` per group with `first: 10, offset: offsetForRecords` over
that unordered id list. Two defects: the page was cut against an arbitrary aggregation order, and a
fifty-group response cost fifty round trips. Upstream resolves the ranking first
(`group-by-with-records.service.ts:200-233`): a `ROW_NUMBER() OVER (PARTITION BY <group expressions>
ORDER BY <orderByForRecords>)` subquery, then
`JSONB_AGG(record ORDER BY record_row_number) FILTER (WHERE record_row_number > start AND
record_row_number <= end)`, with `RECORDS_PER_GROUP_LIMIT = 10`
(`group-by-with-records.constants.ts:1`) and the record order's relation joins added before
`applyRowLevelPermissions()` (`:278-285`), so the target predicates fold into them the same way
finding 3 does.

- `group_by_with_options` and `group_by_internal` take `record_order_by`
  (`query/runner/group_by.rs:167`, `:202`). The order resolves through the same
  `parse_order_by` that `find_many` uses — so composite paths, to-one relation keys and rejected
  to-many keys behave identically — followed by
  `mask_channel_visibility_order_expressions` and the `id_order` tie-breaker
  (`query/runner/group_by.rs:309`). It is parsed before
  `attach_relation_join_access_conditions`, so a join the record order introduces gets the target
  access predicate folded into its `ON`.
- The aggregate became `jsonb_agg("person"."id"::text ORDER BY <record order>, id)`
  (`query/runner/group_by.rs:482`). Because the tie-breaker is always appended, the list a group
  publishes is deterministic whether or not the caller supplied `orderByForRecords`.
- The entry layer now slices each group's ranked list in Rust
  (`query/entry/graphql.rs:1076`) and loads every page through one `find_many`, chunked at
  `QUERY_MAX_RECORDS` (`graphql.rs:1093`), then rebuilds each group's edges in ranked order from the
  id map (`graphql.rs:1090` and the loop at `:1126`). A fifty-group page costs two or three
  statements instead of fifty-one.
- Deviation from upstream, deliberate: upstream scopes its ranked subquery to the resolved groups
  with `buildGroupByRecordConditions` and cuts the page in SQL. That needs the group key values bound
  back as typed parameters, and our row decoder returns group keys as JSON text
  (`base.rs:855` binds a string for `Value::String`), which Postgres rejects against a `date` or
  enum column. Paging a ranked list in Rust keeps the property the review asked for — the ranking is
  settled before the limit and offset — without inventing a cast table for every group expression.
  The trade-off is that the aggregate still materialises every id in a group rather than ten.
- Not a gap: `hasNextPage`/`hasPreviousPage` stay `false` for GroupBy connections because upstream
  hardcodes them (`workspace-resolver-runner.service.ts:215-216`) and encodes record cursors from
  `orderByForRecords ?? []`, which the chunked `find_many` already passes.
- Coverage: `group_by_record_ids_rank_by_the_record_order_before_the_page_cut`
  (`query/runner/group_by.rs:974`) seeds twelve people in one `jobTitle` group and asserts the
  published ids equal the ids read back with `ORDER BY "nameFirstName" DESC`, then with `ASC`, then
  that an unordered call returns the id-ascending ranking and repeats identically. Deleting only the
  `ORDER BY` from the aggregate turns it into `0 passed; 1 failed` with the ids coming back in the
  exact reverse of the requested order; restoring the product code returns it to green. No assertion
  was edited. The existing entry-level page assertions
  (`query::visibility::db_tests::channel_visibility_masks_database_queries_and_injections...`,
  offset case at `query/visibility.rs:2718`) still pass through the new single-fetch path.
- `insert_rows` moved from `query::runner::aggregate::db_tests` to
  `query/runner/test_support.rs:46` so both runner suites share one insert helper.
- CI execution gap found while wiring this test: the `gate` job skipped only
  `query::visibility::db_tests`, and the `db-tests` job ran only that module, so every other
  `db_tests` module reported success by early-returning in both jobs — including the finding 1
  aggregate route test and the finding 3 `permissions::access_group::db_tests` pair. `gate` now
  skips every `::db_tests::` module and `db-tests` runs four of them explicitly
  (`query::visibility`, `query::runner::group_by`, `query::runner::aggregate`,
  `permissions::access_group`), with `TEST_METADATA_REDIS_URL` added because
  `metadata::api::service` defaults to `redis://127.0.0.1:6399` when it is absent
  (`metadata/api/service.rs:2024`). The nine soft `let Ok(url) = ... else { return }` gates in those
  two modules became loud `.expect` (`permissions/access_group.rs` six,
  `query/runner/aggregate.rs` three); with the URL unset the selection reports
  `access group database tests require the isolated workspace test database: NotPresent` panics and
  exits 101 instead of skipping, and with it set the four modules report `13 passed; 0 failed`
  locally.
- Comment cleanup for the whole branch: every comment line this branch introduced is gone —
  38 lines across `query/runner/rls.rs` (11), `query/filter/model.rs` (7),
  `query/runner/permissions.rs` (5), `query/entry/graphql.rs` (3), `query/runner/aggregate.rs` (3),
  `query/runner/find_many.rs` (3), `query/runner/base.rs` (2), `query/filter/sql.rs` (2) and
  `query/runner/group_by.rs` (2). Enumerated from `git diff fe7e04d -U0 -- '*.rs'` rather than by
  eye, and the same grep now returns nothing for `+` lines starting with `//`, `/*` or `*`. No
  pre-existing comment was touched: the diff of every other file is unchanged, and
  `git diff fe7e04d --numstat` shows deletions only on the lines named above. The invariants those
  comments stated stay executable: the `ON`-clause and `EXISTS` assertions
  (`rls.rs:2044`, `rls.rs:2088`), the denied-target and restricted-filter database cases
  (`permissions/access_group.rs:3271`, `permissions/access_group.rs:3357`,
  `query/visibility.rs:2985`), the NUMERIC decode coverage
  (`query/runner/aggregate.rs:627`) and the new ranking test
  (`query/runner/group_by.rs:974`). Names carry what the comments said: `access_object`,
  `additional_conditions`, `masked_column`, `attach_relation_join_access_conditions`.
### REST GroupBy keeps the upstream parameter surface (2026-11-30)

Fifth review blocker. The REST `groupBy` branch parsed `group_by` into `(field, granularity)` pairs
and threw the rest away: composite sub-fields, relation targets, `unnest`, per-definition `timeZone`,
`weekStartDay` and `QUARTER_OF_THE_YEAR` were unreachable over REST, the group limit defaulted to
`DEFAULT_PAGE_SIZE` (60), and `order_by`, `order_by_for_records` and `include_records_sample` were
ignored outright. Twenty 2.61.0 reads every one of them
(`rest-api-group-by.handler.ts:82-133`); its own error text advertises the composite, relation and
granularity forms (`parse-group-by-rest-request.util.ts:15-17`), and the group limit defaults to
`DEFAULT_NUMBER_OF_GROUPS_LIMIT = 50` (`DefaultNumberOfGroupsLimit.ts:1`,
`parse-limit-rest-request.util.ts:15-36`).

- `parse_group_definitions` (`rest.rs`, deleted) and `rest_parser::parse_group_by` (deleted) are
  replaced by one shared path: `rest_group_by_request` (`query/entry/rest.rs:1097`) calls the
  GraphQL parsers `parse_group_by_definitions` (`query/entry/graphql.rs:1258`),
  `group_by_aggregate_candidates` (`graphql.rs:1521`) and `parse_group_by_order`
  (`graphql.rs:1631`), made `pub(crate)` for this. Nothing about how a definition is validated is
  duplicated, so REST and GraphQL cannot drift again without failing the same tests.
- Limit: `parse_limit` result is passed through unfiltered (`rest.rs:1142-1145`), so an absent
  `limit` reaches `group_by_internal`'s `DEFAULT_NUMBER_OF_GROUPS_LIMIT` default
  (`query/runner/group_by.rs:493`); `0` and negatives fall back to the default, and the value is
  capped at `QUERY_MAX_RECORDS`, which is what upstream's `parseLimitRestRequest` does with
  `Math.min(limit, QUERY_MAX_RECORDS)`.
- Ordering: `order_by` is parsed by the same `parse_group_by_order` the GraphQL root uses, so an
  aggregate referenced only by the ordering is added to the selection exactly as upstream's
  `assertGroupByArgs` does. `Aggregate::total_count()` is appended to the candidates so
  `{"aggregate":{"totalCount":...}}` resolves; `group_by_internal` already ordered by that alias
  (`group_by.rs:505`).
- Records: `include_records_sample=true` turns on `include_record_ids` and
  `order_by_for_records` is the record ranking; `rest_group_by_output` (`rest.rs:1164`) takes the
  first ten ranked ids per group (`GROUP_BY_RECORDS_PER_GROUP_LIMIT`, `graphql.rs:989`), loads them
  through `find_many` in `QUERY_MAX_RECORDS` chunks, shapes them with `shape_rest_records`, and
  attaches `records` per group — the shape upstream publishes
  (`common-group-by-output-item.type.ts:1-18`).
- `viewId` is rejected with a 400 (`rest.rs:1105`) instead of being silently ignored, matching the
  GraphQL root's existing rejection (`graphql.rs:999-1006`). There is no query-side view resolver
  anywhere in this repo — `viewFilter`/`viewSort` exist only as metadata rows — so wiring it is a
  separate subsystem, recorded as open rather than half-built. Two other honest divergences:
  upstream translates day/month names through lingui
  (`format-result-with-group-by-dimension-values.util.ts:107-170`) and this server has no i18n
  layer, so raw English names are returned; and the SDL `filter: JSON` typing noted earlier is
  unchanged.
- Coverage, database `query::entry::rest::db_tests` (added to the `db-tests` CI step,
  `ci.yml:77`): `rest_group_by_request_mirrors_the_upstream_parameter_surface`
  (`rest.rs:2067`) walks every parameter above against a seeded workspace — composite
  `name.firstName`, relation `company.name`, `QUARTER_OF_THE_YEAR`, `WEEK` with
  `timeZone`/`weekStartDay`, `order_by` on a dimension and on `totalCount`, the record order, the
  50-default (limit absent stays `None`), the `viewId` rejection and a granularity on a text field
  failing. `rest_group_by_samples_ranked_records_and_defaults_to_fifty_groups` (`rest.rs:2184`)
  seeds 62 people across 51 job titles and asserts 50 groups come back by default (SQL counts 51
  distinct), the `Eng` group carries `totalCount = 12` and exactly ten records in
  `name.firstName DESC` order read back from SQL. Flipping only the product code — restoring
  `or(Some(DEFAULT_PAGE_SIZE))` and reversing the page slice — turns them red with
  `left: Some(60) right: None`, `left: 51 right: 50` (`/tmp/rest_neuter.log`) and
  `left: ["p00".."p09"] right: ["p11".."p02"]` (`/tmp/rest_neuter2.log`); the restored code returns
  `2 passed` (`/tmp/rest_dbtests.log`). No assertion was edited.

### Day-of-week and month-of-year dimensions order by the calendar (2026-11-30)

Sixth review blocker. Dimension ordering ordered by the projected alias, so `DAY_OF_THE_WEEK`
returned Friday, Monday, Tuesday, Wednesday — alphabetical, not the week — and `MONTH_OF_THE_YEAR`
would return April before January. Upstream builds the ORDER BY term from `getGroupByOrderExpression`
(`get-group-by-order-expression.util.ts:47-82`): a `CASE` numbering the days from `weekStartDay`
(Monday by default, Saturday and Sunday rotate the window, `:12-45`) and the months January to
December (`:78`), with every other granularity falling back to the plain group expression. It is
applied identically for atomic, composite and relation dimensions
(`common-query-order-group-by.parser.ts:405-418`, `:509-518`, `:646-652`).

- `dimension_order_expression` (`query/runner/group_by.rs:693`) renders that `CASE` from the
  definition's `granularity` and `week_start_day`; `order_by_sql` (`group_by.rs:494`) uses it for
  `GroupByOrderTarget::Dimension` and for the default order when no `orderBy` is supplied. It
  composes the group *expression* rather than the alias because Postgres resolves an output name
  only as a bare ORDER BY term, never inside a `CASE`.
- Coverage: unit `day_and_month_dimension_orders_follow_the_calendar`
  (`query/runner/group_by.rs:906`) pins the exact `CASE` for Monday, Saturday and Sunday starts,
  the month `CASE` and the pass-through for a plain granularity. Database
  `group_by_orders_day_of_week_and_month_of_year_chronologically` (`group_by.rs:1167`) seeds rows on
  a Wednesday, a Friday, a Monday and a February Tuesday (the timestamps are set with a typed
  `UPDATE ... ::timestamptz` after the insert) and asserts: unordered returns Monday, Tuesday,
  Wednesday, Friday — an alphabetical order would start with Friday; explicit `DescNullsLast`
  reverses it; `MONTH_OF_THE_YEAR` returns January, February. Replacing only the product function's
  body with the old pass-through turns it red with
  `left: [Friday, Monday, Tuesday, Wednesday]` (`/tmp/g6_neuter.log`); restoring it returns green
  (`/tmp/g6_tests.log`). No assertion was edited.

- Gates on the final tree, every one of them after the last edit: `cargo fmt --all --check` exit 0;
  `cargo clippy -j 2 --workspace --all-targets -- -D warnings` exit 0 (`/tmp/clippy_g56.log`);
  `cargo check -j 2 -p nudge-front-app -p nudge-front-ui -p nudge-front-core
  --target wasm32-unknown-unknown` exit 0 (`/tmp/wasm_g56.log`); the five-module DB selection
  `16 passed; 0 failed` in 35.55s (`/tmp/dbtests_g56.log`); `CARGO_BUILD_JOBS=2 bash
  tools/test-workspace.sh` exit 0 → core 150, server 1,097 passed, 0 failed (93.95s), log
  `/tmp/ws_g56.log`, header `isolated database nudge_workspace_test_43847 (retained after the
  run), isolated redis 63452 and metadata redis redis://127.0.0.1:6380/15`. The two REST tests and
  the chronological test appear as `... ok` in that log, and no `nudge_server-*` test binary
  survived the run. Every Cargo command this round ran with `-j 2`, wrappers through
  `CARGO_BUILD_JOBS=2`.
- Open after this round: `viewId` for GroupBy still has no query-side resolver (above), and ten
  `db_tests` modules still run in neither CI job (`metadata::api::service`,
  `permissions::kernel`, `query::repository::sql`, `query::runner::{find_many, mutation, create,
  nested, search}`, `file::mod`, `file::upload`). Widening to those needs each one's redis and
  fixture assumptions checked, which is outside this branch's scope.

### Auth e2e already-verified fixture (2026-11-30)

- CI evidence: main run 46379302043, `gate` and `db-tests` green, `auth end to end` red with
  `370 checks, 2 failures`:
  `FAIL  tokens: verify for verified email rejected HTTP 403 (expected 400)` and
  `FAIL    already verified code`. Only that one scenario failed.
- The check asserts the `EMAIL_ALREADY_VERIFIED` branch, but `tools/e2e/account-tokens.inc.sh`
  only signed the address up through `/auth/sign-up`, and password sign-up creates the user with
  `"isEmailVerified"` false, matching upstream: `signUpInWorkspace` builds its payload from
  `{ email, locale }` with no `isEmailAlreadyVerified`
  (`auth.resolver.ts:674-680`) and `formatUserDataPayload` stores
  `isEmailVerified: isUserExist ? user.isEmailVerified : false` (`auth.service.ts:534`).
  With the flag false, `validate_email_verification_token` falls through its first check
  (`crates/server/src/auth/account_tokens.rs:320-338`) to the token lookup and answers
  403 `INVALID_TOKEN` for the synthetic token, so the scenario never reached the branch it names.
- The order is upstream's, not a port bug: `email-verification-token.service.ts:68-100` looks up
  the verified user before it hashes the token, so an already-verified address short circuits to
  `EMAIL_ALREADY_VERIFIED` even when the token is nonsense. The assertion stays at 400.
- Fix in the harness, revised after review: the scenario does not flip the flag with an `UPDATE`.
  It mints a plaintext token, stores only its SHA-256 digest as an `EMAIL_VERIFICATION_TOKEN` row
  for the disposable `tokens-$SUFFIX@nudge.test` user, the same `e2e_psql_run` idiom
  `e2e/sso.inc.sh:88-95` uses for SSO exchange tokens, and then drives the endpoint for real
  (`tools/e2e/account-tokens.inc.sh:93-120`). The token is seeded rather than emailed because the
  server only issues one when `IS_EMAIL_VERIFICATION_REQUIRED` is set
  (`crates/server/src/auth/account_tokens.rs:766-779`) while CI runs the default configuration, and
  the plaintext is not recoverable from the stored hash. The emailed-token happy path stays covered
  by `tools/email-flow-e2e.py:129-141`.
- What the scenario asserts now: `verify_email_login_token` answers 200 with the verified email and
  a login token (`crates/server/src/auth/account_tokens.rs:544-598`); that login token exchanges at
  `/auth/tokens`; `isEmailVerified` reads `t` from the endpoint's own `mark_email_as_verified`
  (`account_tokens.rs:381-390`); the token row is gone because
  `consume_email_verification_token` deletes it (`account_tokens.rs:410-413`); replaying the used
  token answers 400 `EMAIL_ALREADY_VERIFIED`; and the original synthetic-token case for the
  verified address still answers 400 `EMAIL_ALREADY_VERIFIED`.
- Ordering control inside one run: a synthetic token for an unverified address answers
  403 `INVALID_TOKEN` at `account-tokens.inc.sh:89-91`, and the same-shape request answers 400 once
  the address is genuinely verified, so the 400 comes from the verified state rather than being the
  endpoint's default answer.
- Local reproduction of the CI step: `nudge-server` against a freshly created database with
  CI's env (`NODE_ENV=development`, `APP_SECRET`, `SERVER_URL=http://localhost:3000`), only the
  listen port substituted to 3111 because 3000 belongs to another lane, with
  `AUTH_COOKIE_ALLOWED_ORIGINS` covering the origins the script hardcodes.
  Pass 1 (CI-faithful, no server log): `382 checks, 0 failures`, exit 0. Pass 2 after a restart with
  `REFRESH_TOKEN_REUSE_GRACE_PERIOD=0s` and `EXPECT_ROTATED_REUSE=401`, new suffix:
  `382 checks, 0 failures`, exit 0. Pass 3 with `ACCOUNT_TOKENS_SERVER_LOG` pointed at the server
  output, which additionally activates the hashed password-reset happy path:
  `390 checks, 0 failures`, exit 0. Logs `/tmp/e2e-verify-passA.log`, `/tmp/e2e-verify-passB.log`,
  `/tmp/e2e-verify-passC.log`.
- No Rust source changed in this commit, so the fmt, clippy, wasm and workspace gates from
  `1f607f1` stand; `bash -n` on the edited include passes. The CI-equivalent databases
  `nudge_e2e_ci_1801` through `nudge_e2e_ci_1804` and `nudge_e2e_ci_4101` are left in place for
  inspection and were not dropped. Writes are scoped to the suffix-scoped disposable users created by
  the run; no existing database, `twenty_ref` row, or shared row was modified.

### Merge of main c084ca8 into channel visibility completion (2026-11-30)

- Resolution keeps both lanes: the channel visibility masking and GroupBy work, and main's
  application principal resolution, actor naming, API-key file sync, and standard application
  catalogue. `TokenType::ApplicationAccess` is unified on main's `TokenType::Application`, and
  `AuthContext.application_id` is read from main's `application` identity.
- The application authorization lookup now binds `applicationId` alongside `id` and
  `workspaceId`, retaining the branch's cross-check while keeping main's resolver.
- `cargo fmt --all -- --check` exit 0; `cargo check -p nudge-server -j 2` exit 0;
  `cargo test -p nudge-server --no-run -j 2` exit 0; `cargo clippy -p nudge-server --all-targets
  -j 2 -- -D warnings` exit 0. Every Cargo command ran with `-j 2` and `CARGO_BUILD_JOBS=2`.
- The five CI database selections ran against a fresh isolated database
  `nudge_visibility_merge_1796043720` (retained after the run): `16 passed; 0 failed` in 20.91s.
  `auth::middleware::tests` ran against the same database: `17 passed; 0 failed` in 0.62s.
  The targeted unit selections `auth::jwt_service::tests` (6), `permissions::context::tests` (2)
  and `query::runner::actors::tests` (3) passed. No database, row, or test was dropped or edited.
