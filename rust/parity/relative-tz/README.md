# relative-tz (#271)

Evidence set for the delegation "thread the viewer timezone through
`relative_distance`". That threading rode the branch as a probe commit, reached `main` in batch U's
`d0450d94` and was reverted there by `e682bb29`, which pins the label as zone-free with
`the_relative_label_takes_no_viewer_timezone` (`rust/crates/front-core/src/date_format.rs:620`);
that pin is untouched here. What the revert left behind is the band gap, and this branch closes it:
`relative_distance` now reproduces the reference band table on all 259 measured rows, and the
field-display pre-bucket is gated on a 24 h span instead of any local date difference. The two-sided
DOM leg is complete (`dom-leg.md`) and covers the field-display path, not those two call sites. See
`provenance.json` for shas and gate markers.

Line numbers are this branch. On the pre-change base `7e378b07` `relative_distance_in_zone` is at
`:253` and `format_distance` at `:281`; on the batch U base `e682bb29` the pin that must not move is
at `:533`.

## What landed in Rust

| surface | branch | reference |
| --- | --- | --- |
| `relative_distance` (`:252`) | elapsed only, no calendar pre-bucket, `includeSeconds` tiers on | `date-utils.ts:96-120` `beautifyPastDateRelativeToNow` → `formatDistanceToNow(target, { addSuffix: true, includeSeconds: true })` |
| `relative_distance_in_zone` (`:267`) | pre-bucket only when the local date differs **and** `|elapsed| ≥ 24 h`; still zone-aware; no seconds tiers | `formatDateISOStringToRelativeDate.ts:6-61` |
| `format_distance` (`:323`) | date-fns 4.4.0 bands: `1 day` held to 42 h, `about 24 hours` at 23 h 59 m, `about N months` only to 60 d, `N months`/`about`/`over`/`almost N years` from a calendar-month term | `formatDistance` in `/app/node_modules/date-fns` 4.4.0 |
| `whole_months_between` (`:309`) | calendar months between the two instants, the term behind the 2-month/1-year bands | `differenceInMonths` |

Three band tests pin it: `the_relative_label_matches_every_moving_anchor_reference_band` (`:715`,
37 rows), `the_relative_label_matches_every_fixed_base_reference_band` (`:737`, 74 rows) and
`the_field_display_bands_follow_the_viewer_zone_without_seconds_tiers` (`:761`, 74 rows × 4 zones
plus an explicit no-seconds-tier assertion). `dumps_the_port_band_table_for_the_census` (`:814`,
`#[ignore]`) is the census's port side.

## Artifacts

| file | how it was produced | what it constrains |
| --- | --- | --- |
| `reference-band-table.json` | `docker exec -w /app -e TZ=UTC twenty-ref node /tmp/bands.mjs`, `formatDistanceToNow` from the reference's own `/app/node_modules/date-fns` (version read in-script: 4.4.0), 37 offsets × 2 option sets | the string bands of the label path (`date-utils.ts:111-115`) and of the no-`includeSeconds` variant |
| `reference-band-table-extended.json` | `docker cp` of `/tmp/reltz-bands-extended.mjs` into `twenty-ref`, fixed base `2026-12-03T11:18:17.975Z`, 74 offsets, `labelPathByZone` over four zones and `relativeFieldDateByZone` from the reference's own `formatDateISOStringToRelativeDate` re-implemented with temporal-polyfill 0.3.0 | the finer band edges (44 m, 89 m, 1439 m, 1440 m, 2519 m, 2520 m) and the zone behaviour of the field path |
| `reference-band-table-edge-bases.json` | same script with `BASE_ISO` overridden to `2027-01-31T09:00:00.000Z` and `2027-02-28T23:59:59.000Z`, 74 offsets each | the late-January and February month-end edges that drive the calendar-month term; label column only |
| `port-band-table.json` | `cargo test -j 2 -p nudge-front-core dumps_the_port_band_table -- --ignored --nocapture`, run by the census | what the shipped Rust produces for every reference row, so the census scores the product and not a mirror |
| `label-band-census.py` | runs the dump, joins it to the three reference tables | `labelDivergent`, `fieldDivergent`, the `preRewrite*` columns (transcription of main@`e682bb29`) and the guards `CENSUS_COVERAGE_REDUCED` / `CENSUS_BASELINE_MISMATCH` / `CENSUS_VACUOUS_PORT_DUMP` / `PORT_DUMP_RC` / `PORT_DUMP_INCOMPLETE` / `PORT_DUMP_NO_CARGO` |
| `label-band-census-main.json` | output of that script, re-measured on the merged tree `04599ec7` (`portSha` inside the artifact, `portWorktreeDirty false`) | 259 label rows and 296 field cells scored, `labelDivergent 0`, `fieldDivergent 0`; pre-rewrite 110 label rows and 19 field rows divergent, of which the 37 legacy rows are the 15 main's own census counted |
| `label-band-census-pre-rewrite-branch.json` | byte copy of the `feature/relative-tz` run at `8648e5d3`; `git show 8648e5d3:rust/parity/relative-tz/label-band-census.py` is the instrument that emitted it | the same offsets kept with per-row `portLabelCurrent`/`portLabelProposed` columns and the per-zone `labelPathByZone`/`portFieldCurrentByZone`/`referenceFieldByZone` breakdown, which main's artifact only reports as totals, plus `mainLabelPinCheck`; it mirrors the pre-rewrite `date_format.rs`, so it does not re-run against this tip |
| `label-zone-UTC.json`, `label-zone-Asia_Tokyo.json`, `label-zone-America_Los_Angeles.json`, `label-zone-Asia_Saigon.json` | same script run with `TZ` set to each zone, target `2026-11-26T17:16:16.066Z` | the reference label is zone-invariant (`7 days ago` in all four) while the `format()` tooltip moves |
| `label-divergence-cases.json` | elapsed/calendar arithmetic computed from the two instants each Rust test uses, reference column copied from `reference-band-table.json` by offset | the three instants where threading `GridTimezone::viewer()` moves the port away from the reference |
| `band-function-vs-datefns.json` | transcription of `rust/crates/front-core/src/date_format.rs:287-326` scored against every row of `reference-band-table.json` | 11 offsets where the pre-rewrite band function differed from the reference; superseded by the census |
| `port-row-wire.json` | `GET http://127.0.0.1:3000/rest/people?limit=5` with the lane token | the port fixture row (`8136c07b-d9fe-4972-ba5e-a44ae47ae287`, `createdAt 2026-11-28T16:44:12.635Z`) |
| `dom-leg.md` | `rust/tools/capture-date-timezone.mjs` under Chrome for Testing `158.0.8127.88` | the completed two-sided DOM leg, its scope limits, and the measured cause of the earlier block (the `.107` build, not the host) |
| `port-grid-{UTC,Asia_Tokyo,Asia_Ho_Chi_Minh,America_Los_Angeles}.json` + `.png` | second read-only `nudge-server` on `NODE_PORT=3121` serving this lane's `crates/front-app/dist`, `Emulation.setTimezoneOverride` | what the port actually paints in the People grid `Creation date` cell per viewer zone |
| `reference-grid-<same four>.json` + `.png` | signed-in reference at `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, same override, same instant | the reference's paint for the same row, zone by zone |
| `grid-zone-comparison.json` | derived from those eight captures | 4/4 zone agreement, including the `Asia/Tokyo` case where both sides shorten `4 d 19 h` to `4 days ago` |
| `grid-row-identity.json` | read-only `POST /graphql` `people` / `coreWorkflows` and `POST /metadata` `findManyAgents` on both sides | both sides hold one person row at `2026-11-28T16:44:12.635Z`; zero workflow rows on either side and reference agents are `PERMISSION_DENIED`, which is why the `Created <label>` surfaces have no DOM twin |
| `reference-write-audit.json` | SELECT-only psql in the container: `docker exec -i twenty-ref sh -lc 'psql "$PG_DATABASE_URL" -A -F" | "' -f <file>` | the leg wrote nothing beyond `core.userSession` sign-in rows — `workspaceMember.timeZone` still `'system'` with `updatedAt 2026-12-02T10:16.240Z`, the person row's `updatedAt` equals its `createdAt`, `deletedAt` null, `count = 1` |


## Two questions this evidence set has to answer

**Did the dump test lose its `baseIso` assertion to go green?** No. The fixture gained the base and the
assertion stayed where it was. `dumps_the_port_band_table_for_the_census` still panics with
`baseIso missing from band table {name}` (`date_format.rs:821-822`) for any table that claims a fixed
base without carrying one. What the original panic at `:820` exposed was a scope error in the dump
itself: `reference-band-table.json` is a *moving anchor* table and has no `baseIso` key by design, so
for that table the dump derives `now` as `target + offsetMillis` (which is why every row in
`port-band-table.json` still carries both `targetIso` and `nowIso`), while
`reference-band-table-extended.json` carries a top-level `baseIso
2026-12-03T11:18:17.975Z` and `reference-band-table-edge-bases.json` carries one per table, read at
`date_format.rs:670`. The census's own failure modes are unchanged: `PORT_DUMP_NO_CARGO`,
`PORT_DUMP_RC`, `PORT_DUMP_INCOMPLETE`, `CENSUS_COVERAGE_REDUCED` (259 label rows, 74 field rows, 296
cells), `CENSUS_BASELINE_MISMATCH`, `CENSUS_VACUOUS_PORT_DUMP`.

**Is `relative_distance_in_zone` dead code left behind by the revert `e682bb29`?** No, and it is not
`pub`. It has exactly one caller: `format_date_time_at` at `date_format.rs:216`, which is the
field-display path reached from `record_fields.rs` `display_date_time` — the same path whose four
viewer zones the DOM leg measured as 4/4 against the reference. The revert removed the *label* path's
threading (`relative_distance` is two-arg at `:252`, and both `core_index.rs` call sites read
`relative_distance(created, now)`), and left the zone-aware field formatter because the field path is
where the reference actually reads a timezone. An unused private function would also have failed
`cargo clippy` on this crate; `CLIPPY_RC=0` is recorded above.

## Upstream anchors

- Label path used by both port call sites:
  `twenty-front/src/utils/date-utils.ts:96-120` —
  `beautifyPastDateRelativeToNow(pastDate, locale?)`, `<30s → t\`now\``, otherwise
  `formatDistanceToNow(parsedDate, { addSuffix: true, locale, includeSeconds: true })`.
  No timezone is read; date-fns `formatDistance` has no `timeZone` option.
- Consumers of that label: `RecordIdentifierBarCreatedAt.tsx:40-52`,
  `CoreObjectIdentifierBar.tsx:136`, `WorkflowCoreShowPage.tsx:183`,
  `CoreAgentFormContent.tsx:171`.
- The zone-aware relative formatter is a different path — the field-display one:
  `twenty-front/src/modules/localization/utils/formatDateISOStringToRelativeDate.ts:6-61`,
  reached from `object-record/record-field/ui/utils/formatDateTimeString.ts:31-37`.
  The port's equivalent threads the viewer zone: `format_date_time_at`
  (`rust/crates/front-core/src/date_format.rs:203-226`) through
  `display_field_value_in` / `display_date_time`
  (`rust/crates/front-core/src/record_fields.rs:312-359`), and main pins it with
  `the_viewer_timezone_moves_the_relative_day_boundary` (`date_format.rs:586` on this branch,
  `:499` on `7e378b07`).
- The two `relative_distance` call sites sit behind the **label** renderers
  (`rust/crates/front-app/src/pages/core_index.rs:1438` and `:1634`), whose upstream counterparts are
  `WorkflowCoreShowPage.tsx:183` and `CoreAgentFormContent.tsx:171`.

## Open items this evidence set supports

Closed by this branch:

1. The label pre-bucket. `relative_distance` (`:252`) no longer routes through the calendar
   pre-bucket at all; the 5 h span crossing midnight renders `about 5 hours ago`. The pre-bucket
   stays on the field-display path, where `grid-zone-comparison.json` shows both sides agreeing in
   all four viewer zones (`Asia/Tokyo` shortens `4 d 19 h` to `4 days ago` on both).
2. `format_distance` (`:323`) reproduces the date-fns 4.4.0 band selection at every measured offset,
   including the `hours→days` carry at 36 h / 41 h 59 m, the `about 24 hours` hold at 23 h 59 m and
   the `about N months` prefix above 60 d. Census: `labelDivergent 0` over 259 rows.
3. Seconds tiers exist on the label path only (`less than 5/10/20 seconds`, `half a minute`,
   `less than a minute`, `1 minute`); `the_field_display_bands_follow_the_viewer_zone_without_seconds_tiers`
   asserts the field path still renders `less than a minute ago` for the same sub-60 s span. Census:
   `fieldDivergent 0` over 74 rows × 4 zones.

Still open:

4. #271b — `set_user_timezone` (`:187`) has no production caller, so the port formats in the
   browser-detected zone while the reference prefers the workspace-member preference
   (`getTimeZoneFromWorkspaceMember.ts:8-10`) and only then detects (`detectTimeZone.ts:5`). This is
   a measurement ceiling, not an unimplemented branch: the persisted member zone cannot be read back
   over GraphQL (`User` rejects `timeZone` and `userPreferences`, `__type(name:"User")` returns an
   empty fieldList) and setting it would be a write to the read-only reference. See
   `reference-write-audit.json`.
5. `format_date` (`:228`) buckets `DATE` cells on the UTC `now_millis` date, while
   `formatDateISOStringToRelativeDate.ts:23-45` uses `Temporal.Now.plainDateISO(timeZone)`. The
   band function it now shares is reference-exact; the bucket date is not.
6. The label renderers have no rows on either side (`grid-row-identity.json`: workflow
   `totalCount 0` both sides, reference agents `PERMISSION_DENIED`), so items 1–3 are pinned
   node-side only. No DOM pair for the label path is possible without seeding rows.

