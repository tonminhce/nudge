# Branch audit — unlanded work in the remote refs (2026-12-03)

Baseline: local `main` = `39369f5e` ("Merge branch 'feature/error-contract'"). Every "main side"
line number below was read from that tree; they drift one batch at a time.

Method. For each ref: `git merge-base main <ref>`, then `git diff <merge-base>..<ref>` per path,
then the same behaviour looked for in main's tree at HEAD (Read/Grep) and in `git log main -S
<symbol>`. `git cherry` was not used as evidence: six of these seven refs were merged in
reformulated shape (squashed, renamed helpers, re-implemented), so patch-id inequality says nothing.
No build, test, clippy or `cargo check` was run anywhere in this audit — a canonical harness gate
was executing on the machine — so every verdict is static (code read + git history) and nothing
here is claimed as test-verified.

| ref | verdict |
| --- | --- |
| `origin/rls-criteria-deny` | LANDED-EQUIVALENT |
| `origin/record-defects-f26efe19` | LANDED-EQUIVALENT |
| `origin/feature/kanban-hardening-gpt` | PARTIAL |
| `origin/feature/file-attachment-hardening-gpt` | LANDED-EQUIVALENT |
| `origin/feature/validation-rule-management` | LANDED-EQUIVALENT |
| `origin/feature/records-plane-fetch` | LANDED-EQUIVALENT (code), artifacts stale |
| `origin/feature/bulk-record-events-rate-limit` | LANDED-EQUIVALENT |

Only one ref, `feature/kanban-hardening-gpt`, carries work main does not have.

---

## 1. origin/rls-criteria-deny — LANDED-EQUIVALENT

`f0a4f138` (tip), `a2d5eb8a`; merge-base `19142fca`; one file, +560/-11 in
`rust/crates/server/src/permissions/kernel.rs`. Neither commit is an ancestor of main, and the
content is on main in another form.

Ref-side hunks (four, all in `permissions/kernel.rs`):
- `@@ -462,20 +462,19 @@` — replaces the two `main_role_ids.iter().filter_map(|r| workspace.role(*r))`
  collects with `let (Some(main_roles), Some(limiting_roles)) = (cached_role_permissions(...),
  cached_role_permissions(...)) else { return attach_company_access(RoleRecordsPermissions::empty(), ...) }`,
  so an unresolvable role id now denies instead of silently narrowing the set.
- `@@ -486,6 +485,16 @@` — the `fn cached_role_permissions<'a>(...) -> Option<Vec<&'a RoleRecordsPermissions>>` helper.
- `@@ -558,11 +567,14 @@` — test imports (`PermissionErrorCode`, `ObjectPermissionDefinition`,
  `assert_operation_allowed`).
- `@@ -1276,4 +1288,541 @@` — nine new tests plus the `criteria_limiting_role` /
  `criteria_probe_role` / `criteria_probe_permissions` / `principal_context` / `workspace_with_roles`
  fixtures.

Main side: [rust/crates/server/src/permissions/kernel.rs:464-465](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/permissions/kernel.rs#L464)
calls `cached_role_permissions`, the helper is at
[kernel.rs:514](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/permissions/kernel.rs#L514),
and the empty-permission early return is in the same position in the function. All nine test names
resolve on main, e.g.
[kernel.rs:1546](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/permissions/kernel.rs#L1546)
`a_criteria_limiting_role_denies_the_whole_object_read`, `a_missing_main_role_denies_every_object`,
`the_same_role_without_a_readable_rule_denies_the_company_read`,
`a_missing_limiting_role_denies_even_alongside_an_all_records_main_role`.

Comparison of the central test, body for body: identical except the fixture helper name — the ref
calls `principal_context(vec![main_role_id], vec![limiting_role_id])`, main calls
`context_with_roles(...)`
([kernel.rs:1358](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/permissions/kernel.rs#L1358)),
and keeps the same three `assert!`s plus
`assert_eq!(error.code, PermissionErrorCode::PermissionDenied)`.

Landing commit: `129ca138` "Port RLS criteria deny and unknown role permission denial to permissions
kernel" (ancestor of main; found with `git log main -S cached_role_permissions`).

Next action: none. The ref is closed evidence-wise and nothing from it is batch material.

---

## 2. origin/record-defects-f26efe19 — LANDED-EQUIVALENT

`fe607d91` (tip), `20f41259`; merge-base `74d140c2`; 14 files, +1085/-169. Both commits are
non-ancestors of main. Content splits three ways and all three are resolved.

(a) Product source — landed, main strictly richer.
- Ref `query/repository/sql.rs:308` `pub fn cast_named_parameters` (quote-aware tokenizer, `::`
  skip, `Unterminated {c} quoted token`) versus main
  [sql.rs:308](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/repository/sql.rs#L308)
  — same symbol, same line, byte-equal.
- Ref `InsertExecution` / `build_insert_execution` / `cast_set_parameters` versus main
  [sql.rs:396](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/repository/sql.rs#L396),
  :401, :500, re-exported from `query/repository/mod.rs`.
- Ref `create.rs` (deletes the `compiled_text.replace(&parameter, &cast)` loop, uses
  `execution.columns` plus an arity check) versus main
  [create.rs:539](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/runner/create.rs#L539),
  :543 `if compiled.values.len() != execution.columns.len()`, :551.
- Ref `mutation.rs:144` `cast_set_parameters(...)` versus main
  [mutation.rs:677](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/runner/mutation.rs#L677);
  main additionally carries `set_column_cast` / `enum_column_cast` and the
  `MultiSelect → ::text[]::{enum}[]` rule, which the ref does not have.
- Tests: ref 25 `#[test]` in `sql.rs`, main 26.

(b) Tooling — landed, main newer. `rust/tools/parity-compare.py`: `git diff fe607d91 main` on that
path is empty (0 lines). `rust/tools/record-parity.py`: main 752 lines versus ref 606, and every
ref-unique line is a form main already replaced — detail width default 60 → 200, `{"connect":
{"id": …}}` → `{"connect": {"where": {"id": …}}}`, a hard-coded `CAPTURE_DIR` → `PARITY_CAPTURE_DIR`,
and the ref's `{"__error__": …}` fallback → main's `rust_reachable`/GAP model. The ref's banner
claim ("findMany/findOne/mutation not yet served by nudge-server") is false against current main.

(c) Captured artifacts — `rust/tools/e2e-capture/*.node.json` all exist on main and main's copies
were re-taken later (`efd64723` "Refresh the reference captures taken for the post-merge record
measurement"); the ref's rows come from a different seed set, so re-applying them would regress the
baseline rather than add evidence.

Landing commits (all ancestors of main): `d8fc2b5a` via merge `988fcd05` (the placeholder-cast
behaviour), plus `1080be38`, `765a7888`, `50904426`; tooling via `0aac29ee` (merge `fca82411`) and
`efd64723` (merge `7d553ede`).

Next action: none. Do not cherry-pick: the `create.rs` and `mutation.rs` regions both moved (ref
~270 → main 530-556, now under `sqlx::AssertSqlSafe` and the transactional-outbox writes), and the
tool + artifact legs would overwrite newer instruments and newer captures.

---

## 3. origin/feature/kanban-hardening-gpt — PARTIAL

`4deec9ab` (tip), `9a011297`; merge-base `a10a50bf`; 12 files, +1896/-171 including the new
`rust/tools/verify-kanban-browser.mjs`. This ref was replayed rather than merged, and the replay
verdicts are already recorded in main's
[rust/UI_PARITY.md:1757-1802](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/UI_PARITY.md#L1757)
("Kanban-hardening replay verdicts"). That section's last paragraph names exactly the residue this
audit found.

Landed (main side named):
- Principal/apiKey ACL widen: ref `events/gate.rs:513-533` `allowed_user_workspace_ids` →
  `allowed_principal_ids`; main [events/acl.rs:51](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/events/acl.rs#L51)
  `pub principal_id: Uuid` with the `COALESCE(rt."userWorkspaceId", rt."apiKeyId")` read at :133,
  and main's `events/gate.rs` uses `allowed_principal_ids` at :579, :589, :596. Main adds apiKey
  tests the ref does not have.
- View child-op guards: ref added `assert_can_modify_view` at nine call sites; main has 21 in
  [metadata/api/views.rs](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/metadata/api/views.rs)
  (e.g. :1244, :1335, :1431, :1532, …). The principal pick is
  [views.rs:656](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/metadata/api/views.rs#L656)
  `fn views_principal_id` = `auth.user_workspace_id.or(auth.api_key_id)`, which denies when both are
  absent like the ref's `token_type == ApiKey` branch. The WORKSPACE→UNLISTED ownership stamp is
  pinned by main's `workspace_view_privatization_moves_ownership_to_the_publisher`
  ([metadata/api/service.rs:9586](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/metadata/api/service.rs#L9586)).
- Row-level field locks: ref `rls.rs:89,786` `row_uneditable_field_access_filter` /
  `reject_uneditable_field_rows` versus main `row_locked_field_filter`
  ([rls.rs:79](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/runner/rls.rs#L79)),
  `compile_field_lock_rules` :414, `assert_locked_fields_were_unlocked` :1107, wired at
  [mutation.rs:499](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/runner/mutation.rs#L499)
  and :567 — same pre-write `LIMIT 1` gate, same `PERMISSION_DENIED`.
- Kanban paging: ref `RecordGroupPageState` / `load_record_group_page_cancellable` / `has_next_page`
  versus main `KanbanGroupPage`
  ([records.rs:457](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/src/records.rs#L457)),
  `load_group_records_page` :478 (real cursor), `load_kanban_group_pages` :512, `load_more_group`
  in `record_index.rs:1981`/`2231`/`2605`, and the "Load more cards" affordance with
  `column_offers_load_more`
  ([record_views.rs:730](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/src/record_views.rs#L730))
  pinned by `a_column_offers_load_more_only_while_its_page_has_a_cursor` :2797.
- The overlap-direction change (ref: deny when ANY matching rule restricts) was **rejected as
  wrong** — Twenty 2.61 intersects the uneditable lists of all update-granting rules
  (`find-inaccessible-field-metadata-ids-on-record.util.ts:40-41`, `every(...)`), and main asserts
  that at `mutation.rs:1579-1581`. Landing the ref's flip would regress main. Do not treat this as
  an open row.
- `rust/tools/verify-kanban-browser.mjs` and the companion `pressKey` in `ui-parity-cdp.mjs`:
  dropped, per `UI_PARITY.md:1793-1799` — the script asserts `aria-keyshortcuts="Space ArrowLeft
  ArrowRight Enter Escape"` while main renders a longer order
  (`record_views.rs:1201`). Not ported as-is.

Missing from main — verified by a repo-wide grep that returns nothing but a doc mention:
`git grep -i 'replace_view_filters|replaceViewFilters|replace_view_sorts|copyFromViewId|copy_view_children|publish_copied_view_events' main -- rust`
→ only `rust/UI_PARITY.md:1800`.

Open rows (these are the next-batch candidates):

1. **`replaceViewFilters` / `replaceViewSorts` server operations.** Ref side:
   `metadata/api/views.rs:2160` and `:2640` (bodies at ref `views.rs:2157-2309` and
   `2637-2756`), dispatched at ref `metadata/api/handlers.rs:150` and `:161`. The code exists and is
   self-contained in `9a011297`, **but the registration surface moved under it**: current main
   registers a metadata operation in four places — `metadata/api.rs:628` and `:1167`,
   `metadata/api/operation_kind.rs:27`, `metadata/api/selection.rs:4034`/`4568`/`5390` — so a
   straight replay yields ops that 404 and stay invisible to introspection. Needs rework against
   the post-batch-E registration list, then a gate.
2. **Atomic server-side view copy: `createView(input.copyFromViewId)`.** Ref side:
   `metadata/api/views.rs:819` (input read), `:935` `copy_view_children(...)`, `:980`
   `publish_copied_view_events(...)`, helper bodies at `:1117` and `:1376`, plus the fixture at
   ref `metadata/api/service.rs:6534`. Main has none of these; today the copy is client-side only
   (`front-app/src/records.rs:1291`, `:1310`, `:1372-1378`). Needs rework — main's `create_view`
   body grew `validate_rules`, outbox and snapshot paths since the fork.
3. **Front-app transport switch.** Ref `records.rs:819-895` sends `REPLACE_VIEW_FILTERS_MUTATION` /
   `REPLACE_VIEW_SORTS_MUTATION` (ref `records.rs:621-622`) and `copyFromViewId` in
   `create_view_input` (ref `records.rs:902`, asserted `:997`). Main still issues destroy+create
   loops ([records.rs:1259](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/src/records.rs#L1259),
   :1272) and pins that sequence in tests at :2019-2020 and :2134-2147. Blocked by rows 1-2 and
   high conflict risk: it deletes main's optimistic-undo step model, so those pins must move
   deliberately, not as a side effect.
4. **`verify-kanban-browser.mjs` + `pressKey`** — needs rework (rewrite the card assertion against
   main's hotkey attribute order and the current `record_index.rs`) or leave dropped.

---

## 4. origin/feature/file-attachment-hardening-gpt — LANDED-EQUIVALENT

`a7b2ccb2` (tip), `6f7a7fa8`; merge-base `2cccf0c6`; 18 files, +1596/-111. Both are non-ancestors;
`71b0c3e8` (the sibling cleanup commit on the same line) **is** an ancestor. This ref was replayed
behaviour by behaviour; the written verdict is main's
[rust/UI_PARITY.md:1945](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/UI_PARITY.md#L1945)
and [UI_PARITY.md:2001](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/UI_PARITY.md#L2001)
("File-attachment replay"), with landing merges `dea2bc1a`, `13c74efd`, `3a8d12aa`, `a7d9a117`.

Representative comparisons:
- Ref `query/runner/files_field_sync.rs:64-163` (`record_files_for_deletion*`,
  `soft_delete_record_files*`, `files_for_record`) versus main
  [files_field_sync.rs:208](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/runner/files_field_sync.rs#L208)
  `release_file_fields_on_destroy` and `:231` `soft_delete_destroyed_file`, wired inside the destroy
  transaction at [mutation.rs:593](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/runner/mutation.rs#L593)
  — same tombstoning, on every destroy path rather than only the GraphQL one.
- Ref's expiry-token claim/detach (`files_field_sync.rs:454`, `:486`) versus main's claim at
  [files_field_sync.rs:400](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/runner/files_field_sync.rs#L400)
  (`settings = '{"isTemporaryFile": false,"toDelete": false}'`), detach at :429, completion expiry
  at [file/upload.rs:1269](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/file/upload.rs#L1269)
  and the reaper branch at :1616 — equivalent semantics, different mechanism.
- Ref's hard-delete test (`files_field_sync.rs:1085`
  `hard_deleted_records_queue_and_remove_their_files_field_objects`) is on main as the equivalent
  at `files_field_sync.rs:1211`+ (Destroy → tombstoned assert → `cleanup_stale_files` → row count 0,
  `!object.exists()`).
- Ref's auth shape (`TokenType::ApplicationAccess`, flat `application_id` /
  `application_authorization_id` / `application_source_type` fields plus eight fixture deltas)
  versus main's `TokenType::Application`
  ([jwt_service.rs:37](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/auth/jwt_service.rs#L37))
  and the nested `application: Option<ApplicationIdentity>`
  ([auth/middleware.rs:20-32](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/auth/middleware.rs#L20),
  branch at :132, `applicationAuthorization` checks at :257). The ref's flat fields would not
  compile against main's `AuthContext`.
- Ref's GraphQL files-field projection and SDL (`graphql.rs:1418-1516`
  `is_files_field_value_selection`, `:2404`/`:2540` type specs, `schema.rs:313-355`) versus main's
  upstream-named equivalents: `project_record(..., "FileObject")`
  ([graphql.rs:2712](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/entry/graphql.rs#L2712)),
  spec :4089, `Files => list(named_type("FileObject"))` :4855, `abortFileUpload` :3605, and the SDL
  in [schema.rs:523-525](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/entry/schema.rs#L523),
  :825, :1310 with test :1469.
- Ref's AppTarball guard keyed on the literal `"OAUTH_ONLY"` (`graphql.rs:2214`) versus main's
  [graphql.rs:3621](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/query/entry/graphql.rs#L3621),
  :3623, :3650 — scoped to `auth.application` with the lowercase `"oauth-only"` value, pinned by the
  test at :5871. Main's form is the corrected one; the ref's literal never matches a stored value.
- Ref's front-app upload wiring (`front-app/file_field.rs` `temporary_upload_ids` /
  `spawn_file_upload_cleanup`, `front-core/file_upload.rs` `abort_file_upload` + `on_file_id`,
  `client.rs` `map_cancellation_error`) versus main
  [file_field.rs:98](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/src/file_field.rs#L98)
  `abort_all_uploads`, :105 `abort_uploads_missing_from_draft`, :719 `abort_file_uploads`, :468
  preview flag, `file_upload.rs:305`/`:369-385`, `client.rs:399`/`:428`.
- Deliberately NOT ported: `pendingUploadExpiresAt`, `PENDING_UPLOAD_PREFIX_REPLAY_GRACE_SECS`,
  `reap_expired_files_field_pending_prefixes` and the S3 `presigned` replay test. Main's reasoning is
  at [UI_PARITY.md:1992-2000](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/UI_PARITY.md#L1992):
  upstream `pending-file-cleanup.service.ts:39` has only `expiresAt`, and main sweeps by `createdAt`
  ([upload.rs:1759-1810](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/file/upload.rs#L1759)).
  The consequence is recorded as an open gap, not as a ref-side win.

Next action: none batch-ready. The residue is documented and owned elsewhere: the staged-bytes
replay window for a hard-deleted row with a late presigned PUT
([UI_PARITY.md:2067-2070](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/UI_PARITY.md#L2067))
needs an expiry token on the storage path — needs rework, not batch material. `fileFolder` typed
`String` instead of a `FileFolder` enum (`schema.rs:523`, `UI_PARITY.md:2061`) and the global-counter
assertion in `cleanup_removes_a_staged_copy_left_by_a_replayed_upload` (`upload.rs:2189`) are
independent fixture/schema rows. The ref's `tools/test-workspace.sh` existing-DB/Redis override
knobs are stale and conflict with main's rewritten script.

---

## 5. origin/feature/validation-rule-management — LANDED-EQUIVALENT

`4f8c2c33`; merge-base `9a715051` (which already merged main); one commit, +4 lines in
`rust/crates/server/src/metadata/api/service.rs` — `api_key_name` and `application` added to two
`AuthContext` fixtures inside `mod db_tests` (ref `service.rs:4844` region and `:8402` region), to
match the merged principal model.

Main side: both fields are set in the same file — [metadata/api/service.rs:3420](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/metadata/api/service.rs#L3420),
:5968, :5987, :6076, :7400, :7551, :7667 with `api_key_name: None` / `application: None`, and
[service.rs:10312](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/metadata/api/service.rs#L10312)
`api_key_name: Some(api_key.name)` in the API-key validation-rule fixture — i.e. both ref hunks are
present at the same two sites. The fields themselves come from
[auth/middleware.rs:27](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/auth/middleware.rs#L27)
(`api_key_name`) and :30 (`application`).

Landing commits: `be2b6509` "Preserve the API key name in the validation rule fixture" plus the
merged-principal field spread.

Next action: none.

---

## 6. origin/feature/records-plane-fetch — LANDED-EQUIVALENT (code), artifacts stale

`2e9f3661`; merge-base `cda15ff6`; one commit, 8 files, +977/-467 — two code files
(`front-core/src/date_format.rs` +562, `record_fields.rs` +6/-2), `rust/UI_PARITY.md` +70, and four
captured files under `rust/parity/ui/`.

Code: the ref's commit is titled "Format relative grid dates in the browser timezone" and implements
it with `local_offset_minutes()` (`2e9f3661:date_format.rs:19`) threaded through
`format_date_time_at(…, offset_minutes)`. Main solved the same problem eighteen hours later, on the
date-timezone lane, with a richer type:
[date_format.rs:153](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-core/src/date_format.rs#L153)
`pub enum GridTimezone` (`Utc` / `OffsetMinutes` / `Iana`), `::viewer()` at :159-167 resolving
user timezone → `Intl`-detected zone → raw browser offset, `browser::detected_timezone()` :103, and
`set_user_timezone` :184; `format_date_time` delegates at :197. `local_offset_minutes` never appears
on main's lineage (`git log main -S local_offset_minutes -- …/date_format.rs` → empty), which is the
signature of a superseded approach, not a missing one. Landing commits: `501a4982` "Render date-time
cells in the viewer timezone", merged by `1f381bd8`.

The ref's `record_fields.rs` assertion change (ref `:908`: expects `"15:58"` and adds a `"Nov 28,
2026 · 15:58"` case, i.e. the offset applied implicitly to the default path) is superseded, not
missing: main keeps the UTC-pinned default at
[record_fields.rs:1250](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-core/src/record_fields.rs#L1250)
`"Nov 30, 2026 15:58"` and tests the viewer path explicitly through `display_field_value_in` at
:1272 `"Nov 30, 2026 22:58"` (Asia/Tokyo), with `GridTimezone` cases in `date_format.rs:464-493`.

Artifacts — `rust/parity/ui/objects-{diff,nudge,reference}.json` and `objects-*.png`: main's newest
copy is `335f8270` (2026-11-30 23:53), the ref's is `2e9f3661` (2026-12-01 00:44). The ref's capture
is 51 minutes newer than main's but predates main's own implementation by 17 hours, so it documents
the ref's superseded renderer. Importing it would attach evidence to a build main no longer has.

Documentation — the ref's `rust/UI_PARITY.md` paragraph is not on main: `local_offset_minutes`,
`get_timezone_offset`, `record-table-cell-content`, `ui-parity-scenarios.mjs:224`,
`DateTimeFieldDisplay`, `startOfDay` all grep 0 in main's `UI_PARITY.md` (versus 1-2 in the ref's),
and `formatDateISOStringToRelativeDate` appears once on main (:458) in the earlier relative-format
finding, not the timezone one. Two facts in that paragraph are still true of current main and worth
keeping:
- The upstream chain resolves the instant through the user timezone before truncating to start of
  day (`formatDateTimeString.ts:31` → `formatDateISOStringToRelativeDate.ts:47`,
  `Temporal.Now.zonedDateTimeISO(timeZone)`), which is what main's `GridTimezone::viewer` now
  implements — main's doc records the implementation but not the upstream derivation.
- The `objects` UI scenario's reference selectors
  ([rust/tools/ui-parity-scenarios.mjs:217-219](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/tools/ui-parity-scenarios.mjs#L217)
  `.table-cell-0-N .record-table-cell-display`) do not match the reference build, whose cells are
  `record-table-cell-content` addressed by `record-table-cell-people-<viewId>-<column>-<recordId>`,
  so the scenario reports `found: false` for those rows. That selector mismatch is real on main
  today and is a silent-blank instrument, not a cosmetic note.

Next action: no code to land. Two doc/tooling rows worth taking — (i) fix or annotate the `objects`
scenario selectors in `ui-parity-scenarios.mjs:217-219` so the reference leg stops returning
`found: false`; (ii) re-capture `rust/parity/ui/objects-*` against a build containing `501a4982`,
since main's copies predate the shipped viewer-timezone behaviour, and record the upstream
start-of-day derivation next to the `GridTimezone` section. Do not import the ref's artifacts.

---

## 7. origin/feature/bulk-record-events-rate-limit — LANDED-EQUIVALENT

`8f12ed8c`; merge-base `73605762`; one commit, 5 files, +334/-71: `webhook/dispatch.rs` (+2),
`webhook/queue.rs` (+3/-1), `webhook/service.rs` (+333/-71), `KNOWN_ISSUES.md`, `FEATURE-PARITY.md`.

The ref's behaviour: spend the rate-limit budget on the filtered record batch *before* queueing
(`admitWebhookEventsWithinRateLimit` in Twenty 2.61, called from `call-webhook-jobs.job.ts:120-124`),
queue only the admitted prefix, and mark the job so the worker does not pay for it twice. Ref side:
`PreparedRecordEvent` gains `pub rate_limit_admitted: bool` (ref `dispatch.rs:204`, defaulted false
at `:411`), `dispatch_record_events` calls `self.admit_events(...)` then sets the flag (ref
`service.rs:271-282`), `queue.rs:143` forwards `event.rate_limit_admitted` into the job, and
`admit_metadata_events` collapses into a generic `admit_events<T>` (ref `service.rs:482`).

Main implements the same behaviour one layer down:
[rust/crates/server/src/webhook/service.rs:293](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/webhook/service.rs#L293)
`let admitted = self.admit_record_events(&batch.workspace_id, prepared).await;` then
[service.rs:297](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/webhook/service.rs#L297)
`.enqueue_many_admitted(&admitted)`, with `admit_record_events` defined at :302 and the generic
`admit_events<T>` at :507 (the metadata path uses it at :499). The admission flag lives on the queue
job rather than on `PreparedRecordEvent`:
[webhook/queue.rs:140](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/webhook/queue.rs#L140)
`fn new_admitted(event) → with_rate_limit_admission(event, true)` and :144/:151, with
`enqueue_many_admitted` :248 / `enqueue_many_admitted_with_connection` :285. The worker honours it at
[service.rs:410](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/webhook/service.rs#L410)
`if !claimed.job.rate_limit_admitted`, so the token is consumed once. Main therefore carries the
ref's intent without adding a field to the dispatch struct — a structural difference, not a gap.

Test evidence: the ref's
`process_claimed_never_spends_a_second_token_on_an_admitted_job` is on main verbatim
([service.rs:1999](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/webhook/service.rs#L1999)).
The ref's `dispatch_record_events_admits_the_filtered_batch_before_the_queue` is absent by name, and
main covers the same facts with three tests that pre-date nothing in the ref:
`a_record_webhook_burst_is_metered_and_dropped_at_enqueue`
([service.rs:1324](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/webhook/service.rs#L1324),
asserts the admitted prefix equals `WEBHOOK_CALL_RATE_LIMITING_LIMIT` and that a second burst is
refused empty), `an_exhausted_bucket_still_delivers_the_admitted_events_through_the_worker` :1402,
and `an_unavailable_bucket_drops_the_webhook_batch` :1265, plus queue-side assertions on
`claimed.job.rate_limit_admitted` ([queue.rs:1066](file:///Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/server/src/webhook/queue.rs#L1066),
:1171). The one shape difference: main's burst test drives `admit_events` +
`enqueue_many_with_connection` directly rather than going through the DB-seeded
`dispatch_record_events` end to end, so the full path (role-filtered prepare → admit → enqueue →
worker, with a real `core.webhook`/`core."roleTarget"` row and a local sink) is asserted in pieces
rather than in one test.
Documentation: main's `KNOWN_ISSUES.md` and `FEATURE-PARITY.md` webhook entries already state that
the budget is spent on the filtered set before the queue and that queued deliveries carry the
admission — i.e. the ref's doc edit describes what main now does.

Landing commits: `c768904d` "Admit bulk record events before queueing them" (ancestor of main), on
top of the bulk-events merge `e21eba45` and the rate-limiting merge `08793aa`.

Next action: none batch-ready. Optional coverage row, worth one line in the ledger rather than a
lane: an end-to-end `dispatch_record_events` test on the DB fixture that proves the admit-before-queue
seam in one pass instead of three, if the ledger wants the whole path pinned non-vacuously.

---

## Summary for the next batch

- Candidates: **`feature/kanban-hardening-gpt` only**, rows 1-4 of section 3. Rows 1 and 2 are real
  server-side gaps (`replaceViewFilters`, `replaceViewSorts`, `createView.copyFromViewId`) that need
  re-derivation against the four-place metadata registration on post-batch-E main; row 3 is the
  dependent front-app transport switch and is the conflict-prone one; row 4 is a browser verifier
  that must be rewritten against main's current hotkey markup or dropped.
- Section 6 adds two non-code rows: the `objects` scenario selector mismatch
  (`ui-parity-scenarios.mjs:217-219`) and a re-capture of `rust/parity/ui/objects-*` for the shipped
  `GridTimezone` build.
- Nothing else here should enter a batch. Refs 1, 2, 4, 5, 7 are closed; ref 2 and ref 4 would
  actively regress main if replayed (older instrument, older captures, non-compiling auth shape,
  invented `pendingUploadExpiresAt`).
- Every verdict above is static: no build, test or clippy run was performed in this audit.
