# relative-tz (#271)

Evidence set for the delegation "thread the viewer timezone through
`relative_distance`". The threading is on the branch as a probe commit and is
**held**: the measured reference contract for the two call sites has no timezone
input. See `provenance.json` for shas and gate markers.

Line numbers are the branch tip `cb9e30f0`. On the pre-change base `7e378b07`
`relative_distance_in_zone` is at `:253` and `format_distance` at `:281`.

## Artifacts

| file | how it was produced | what it constrains |
| --- | --- | --- |
| `reference-band-table.json` | `docker exec -w /app -e TZ=UTC twenty-ref node /tmp/bands.mjs`, `formatDistanceToNow` from the reference's own `/app/node_modules/date-fns` (version read in-script: 4.4.0), 37 offsets × 2 option sets | the string bands of the label path (`date-utils.ts:111-115`) and of the no-`includeSeconds` variant |
| `label-zone-UTC.json`, `label-zone-Asia_Tokyo.json`, `label-zone-America_Los_Angeles.json`, `label-zone-Asia_Saigon.json` | same script run with `TZ` set to each zone, target `2026-11-26T17:16:16.066Z` | the reference label is zone-invariant (`7 days ago` in all four) while the `format()` tooltip moves |
| `label-divergence-cases.json` | elapsed/calendar arithmetic computed from the two instants each Rust test uses, reference column copied from `reference-band-table.json` by offset | the three instants where threading `GridTimezone::viewer()` moves the port away from the reference |
| `band-function-vs-datefns.json` | transcription of `rust/crates/front-core/src/date_format.rs:287-326` scored against every row of `reference-band-table.json` | 11 offsets where the band function itself differs from the reference even with the pre-bucket removed |
| `port-row-wire.json` | `GET http://127.0.0.1:3000/rest/people?limit=5` with the lane token | the port fixture row (`8136c07b-d9fe-4972-ba5e-a44ae47ae287`, `createdAt 2026-11-28T16:44:12.635Z`) |
| `browser-capture-blocked.md` | CDP bisect + `--dump-dom` controls | why no DOM capture is in this directory |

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
  The port's equivalent already threads the viewer zone: `format_date_time_at`
  (`rust/crates/front-core/src/date_format.rs:200-223`) through
  `display_field_value_in` / `display_date_time`
  (`rust/crates/front-core/src/record_fields.rs:312-359`), and main pins it with
  `the_viewer_timezone_moves_the_relative_day_boundary` (`date_format.rs:499` on the
  base, `:511` on this branch).
- The two `relative_distance` call sites changed on this branch
  (`rust/crates/front-app/src/pages/core_index.rs:1439` and `:1635`; `:1438` and
  `:1634` on main) sit behind the **label** renderers, whose upstream counterparts are
  `WorkflowCoreShowPage.tsx:183` and `CoreAgentFormContent.tsx:171`.

## Open items this evidence set supports

1. `relative_distance` (`rust/crates/front-core/src/date_format.rs:249-257`) applies a
   UTC calendar pre-bucket through `relative_distance_in_zone` (`:259-276`) that the
   label path does not have: a 5 h span crossing a UTC midnight renders `1 day ago`
   while the reference renders `about 5 hours ago`.
2. `format_distance` (`:287-326`) diverges at 11 measured offsets, including the
   `hours→days` flip at 36 h where the reference holds `1 day ago` until 42 h, the
   `less than a minute`/`1 minute` flip at 30 s where the reference holds until 45 s,
   and the `about N months` prefix.
3. The label path uses `includeSeconds: true` upstream, so it needs the
   `less than 10 seconds` / `less than 20 seconds` / `half a minute` tiers; the
   field-display path must not gain them.
4. `set_user_timezone` (`:184`) has no production caller in the branch base, so the
   port formats in the browser-detected zone while the reference prefers the
   workspace-member preference (`getTimeZoneFromWorkspaceMember.ts:8-10`) and only then
   detects (`detectTimeZone.ts:5`).
5. `format_date` (`:225-247`) buckets `DATE` cells on the UTC `now_millis` date, while
   `formatDateISOStringToRelativeDate.ts:23-45` uses `Temporal.Now.plainDateISO(timeZone)`.
