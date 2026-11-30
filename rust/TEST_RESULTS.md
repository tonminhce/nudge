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
  (`query/entry/schema.rs:328`) and introspection (`query/entry/graphql.rs:3034-3035`); the
  validator keeps it (`query/entry/graphql.rs:1148-1157`), mirroring the same asymmetry upstream
  has. `schema.rs` now asserts the full argument string and that `includeRecords` is absent.
- Two aggregate lists disagreed: introspection omitted Currency, the resolver candidate list
  omitted RawJson, TsVector, Files, Position and composites, so the resolver accepted aggregates the
  schema never published. One shared predicate `is_group_by_aggregatable_field`
  (`query/entry/schema.rs:366`) now drives both (`query/entry/graphql.rs:1495-1498`).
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
  (`query/visibility.rs:2822`) groups `messageChannelMessageAssociations` by
  `{"message": {"subject": true}}` over a real MANY_TO_ONE relation and shows the channel outsider
  never receives the restricted subject; three unit tests in `query/entry/graphql.rs:3801+` cover
  groupable field types, the declared-aggregate gate, and the order/aggregate coupling.
  `attachment.targetMessage` turned out to be MORPH_RELATION, so it cannot exercise the join path.
- The channel-visibility DB tests could not have run in CI: both early-returned when
  `NUDGE_TEST_DATABASE_URL` was absent, and no job provided it. They now use the loud `.expect`
  idiom (`query/visibility.rs:2057`, `2824`) and run in `db-tests`, excluded from `gate` by module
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
- Open: the REST group-by endpoint keeps its own `group_by` runner call
  (`query/entry/rest.rs:439`) with no records or `orderByForRecords`, matching upstream's separate
  `include_records_sample` REST utility rather than the GraphQL root. The SDL still types GroupBy
  `filter` as `JSON` while upstream emits the object filter input type; that difference is common to
  every resolver in this entry layer and is untouched here.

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

- One decision point for both shapes: `alias_access_condition` (`query/runner/rls.rs:216`) returns
  `"FALSE"` when the role cannot read the target object at all, otherwise the resolved predicates of
  `row_access_filter_with_alias`, and `None` when the object carries no row-level condition. The two
  attachment functions only differ in where they put the result —
  `attach_relation_access_conditions` (`rls.rs:147`) appends to each `EXISTS` target's conditions,
  `attach_relation_join_access_conditions` (`rls.rs:183`) adds them to the `ON` of the to-one joins.
- `RelationJoin` gained `access_object`/`conditions` (`query/runner/find_many.rs:493`, `:513`,
  `:524`) and `sql()` folds each condition into the `ON`. The field is `Option` because
  `add_group_by_relation_join` (`query/runner/group_by.rs:708-766`) already builds its own access
  predicate for grouped dimensions; registering those as targets would apply the same condition
  twice and duplicate the bind parameters.
- `ClauseKind::ExistsToken` gained `additional_conditions` (`query/filter/model.rs:300`), rendered in
  `resolve_clause` (`query/runner/base.rs:605`) before the inner filter. The compiler still leaves it
  empty: the runner owns access predicates, the compiler owns shape.
- Call sites: `find_many.rs:146`/`:156`, `aggregate.rs:139`/`:152`, `group_by.rs:246`/`:302` get both
  halves; `find_one.rs:63`, `mutation.rs:193`, `search.rs:580` get the `EXISTS` half only because
  those paths never call `collect_filter_relation_joins` — a to-one relation filter there still
  compiles without a join, which is the remaining gap noted below.
- `validate_filter_read` now checks nested keys against the *target* object's unreadable fields
  (`query/runner/permissions.rs:212-231`) instead of matching them only against the root's id set.
  A target the role cannot read is deliberately not rejected here — the folded `FALSE` makes the
  relation match nothing, which is what upstream does.
- New coverage: `to_one_relation_filters_join_the_target_objects_row_access_predicate`
  (`query/runner/rls.rs:2055`) asserts the `ON` clause is free of the target predicate before the
  fold and carries `"person_company"."status" = :status` plus the `"ACTIVE"` parameter after it;
  `to_many_relation_filters_fold_the_target_predicate_into_the_exists` (`rls.rs:2099`) does the same
  for the `EXISTS` path on a one-to-many. Against a real database:
  `relation_filters_fold_the_target_objects_row_level_permissions`
  (`permissions/access_group.rs:3275`) seeds two people and two companies, gives the company object a
  `name IS 'Visible'` rule and the person object a `jobTitle IS 'ok'` rule, and shows
  `{company:{name:{eq:"Visible"}}}` returns 1 while `{company:{name:{eq:"Hidden"}}}` returns nothing —
  the unfiltered person read still returns 2, so the person rule alone is not what hides the row.
  `relation_filters_on_a_denied_target_object_match_nothing` (`access_group.rs:3362`) turns on access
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
  `rest_masking_still_rejects_group_by_fields_the_role_cannot_read` (`query/runner/base.rs:1213`) and
  route-level database
  `group_by_rejects_fields_the_role_cannot_read_before_running_sql` (`query/runner/aggregate.rs:805`),
  which asserts `PERMISSION_DENIED` for both an unreadable dimension and an unreadable
  `percentageNotEmpty` aggregate and that a readable grouping still returns its two groups.
  Restricted-filter oracle — database
  `restricted_field_filters_cannot_reveal_group_counts` (`query/visibility.rs:2985`). Relation-filter
  RLS — the four tests above. The percentage decode fix (`c602a36`) is covered by
  `percentage_aggregates_decode_as_numbers_in_aggregate_and_group_by` (`query/runner/aggregate.rs:671`).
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
  (`query/filter/model.rs:660`, a plain group of child-alias predicates) has no join on those paths
  for the target predicate to fold into. What a to-one relation filter actually returns there — a
  database error on the unresolved alias, or a match — was not measured in this session, so it is
  recorded as open rather than assumed safe. Finding 4 (per-group records ordering before limit and
  offset) is still open too.
