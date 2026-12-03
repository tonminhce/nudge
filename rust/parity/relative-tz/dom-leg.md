# DOM leg (#271) — completed, and what the earlier block actually was

This file replaces the note that claimed the browser leg was blocked by the host.
That claim was wrong and is retracted here: the cause was the Chrome-for-Testing
**build**, not macOS. The build I had exported as `CHROME_BIN`
(`mac_arm-158.0.8127.107`) never completes an `http(s)` navigation; the
`158.0.8127.88` build that the harness's `resolveChromeBinary` picks from
`~/.cache/puppeteer/chrome` does.

## Cause evidence (measured 2026-12-03, this lane)

| probe | `.107` | `.88` |
| --- | --- | --- |
| `--headless=new --dump-dom http://127.0.0.1:3001/` | 155-byte document | 106406 bytes |
| `--dump-dom http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001/welcome` | never returned | 106406 bytes |
| netlog for the `.107` run | `URL_REQUEST` created, STS + network-delegate phases, then no socket and no stream job before the teardown cancel | — |

Not memory pressure, not proxy, not firewall: `systemextensionsctl list` reports 0
extensions, the netlog records `proxy_info: DIRECT`, and the earlier
`socketfilterfw` / `scutil --proxy` readings in the retired version of this file stay
valid. Everything in this leg ran with
`CHROME_BIN=$HOME/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing`.

## What was captured

Both sides render the **People record-index grid** for the same instant, four browser
timezones each, with `rust/tools/capture-date-timezone.mjs` (CDP
`Emulation.setTimezoneOverride`, 1440x900, `deviceScaleFactor 2`).

- `port-grid-{UTC,Asia_Tokyo,Asia_Ho_Chi_Minh,America_Los_Angeles}.json` + `.png`
- `reference-grid-{UTC,Asia_Tokyo,Asia_Ho_Chi_Minh,America_Los_Angeles}.json` + `.png`
- `grid-zone-comparison.json` — the four-zone table pulled out of those eight files
- `grid-row-identity.json` — proves both sides format the *same* instant

| zone (override) | resolved in page | port label | reference label | agree |
| --- | --- | --- | --- | --- |
| `UTC` | UTC | `5 days ago` | `5 days ago` | yes |
| `Asia/Tokyo` | Asia/Tokyo | `4 days ago` | `4 days ago` | yes |
| `Asia/Ho_Chi_Minh` | Asia/Saigon | `5 days ago` | `5 days ago` | yes |
| `America/Los_Angeles` | America/Los_Angeles | `5 days ago` | `5 days ago` | yes |

Row identity: reference `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed`, port
`8136c07b-d9fe-4972-ba5e-a44ae47ae287`, both `createdAt = 2026-11-28T16:44:12.635Z`,
`totalCount = 1` on each side. Elapsed at capture `4d19h25m` (port) / `4d19h26-27m`
(reference), so the two legs are within ~2 minutes of each other and no zone was
within 25 minutes of a local midnight.

The Tokyo row is the load-bearing one: raw elapsed is 4 d 19 h, and a plain
`formatDistanceToNow` bucket would say `5 days ago` in every zone (that is the label
path, `date-utils.ts:96-120`). Both sides instead shorten the count to `4 days ago`
once the viewer zone pushes the target past its local midnight — which is the
`Temporal.Now.zonedDateTimeISO(timeZone)` day arithmetic of
`formatDateISOStringToRelativeDate.ts:23-45` and, on the port, the wall-clock pre-bucket
of `relative_distance_in_zone` (`rust/crates/front-core/src/date_format.rs:259-276`)
reached through `format_date_time_at` (`:212-213`).

## Scope limits, stated plainly

1. This is the **field-display** path, not the two call sites #271 changes. The grid
   cell is `display_date_time` → `format_date_time_at`
   (`rust/crates/front-core/src/record_fields.rs:349`), which was already viewer-zone
   threaded on the base. The `relative_distance` sites at
   `rust/crates/front-app/src/pages/core_index.rs:1439` and `:1635` render
   `Created <label>` on `/workflow/:id` and `/agent/:id`.
2. Those two surfaces have no live DOM twin. Measured in `grid-row-identity.json`:
   `coreWorkflows.totalCount = 0` on the port **and** on the reference, and the
   reference answers `findManyAgents` with `FORBIDDEN / PERMISSION_DENIED` for this
   credential (the port has zero agent rows). Producing a twin would mean creating a
   workflow or agent row, which the reference's read-only rule forbids and the shared
   parity database should not absorb from this lane.
3. Therefore the label-path contract stays what it was: node-side measurement of the
   reference's own `date-fns@4.4.0` in `reference-band-table.json`, the four
   `label-zone-*.json` invariance runs, and `label-divergence-cases.json` /
   `band-function-vs-datefns.json` for the divergences. No DOM capture can rescue or
   contradict those.
4. Cell geometry is not comparable across the two columns: the reader's smallest-leaf
   rule picked a `67.34x16` text node on the port and a `141x20` wrapper on the
   reference. Same `x = 1079` column origin, different node.

## What the leg wrote on the reference: nothing except sign-in sessions

The zone came from **browser state only** — CDP `Emulation.setTimezoneOverride` on the
capture tab. It never leaves the page; the reference picks it up through its own
`detectTimeZone()` because `getTimeZoneFromWorkspaceMember.ts:5-11` prefers
`workspaceMember.timeZone` and falls back to detection only when that value is `'system'`
or empty. No preference mutation of any kind was issued, so there was no value to restore.

Proved against the reference database with SELECT-only psql
(`docker exec -i twenty-ref sh -lc 'psql "$PG_DATABASE_URL" ...'`), recorded in
`reference-write-audit.json`:

| surface | measured | reading |
| --- | --- | --- |
| `workspace_17jjf9u2w16ju9hkk0noxopgi."workspaceMember"` for my user `af0aa949-a253-4280-be73-20b9b655161c` | `timeZone = system`, `createdAt 2026-11-30T13:58.102Z`, `updatedAt 2026-12-02T10:16.240Z` | the row still holds the seeded `system`; its last write is ~25 h before the capture window |
| the captured person row `bc41a498-9c3b-44b7-a7b4-29d3b31af2ed` | `createdAt == updatedAt == 2026-11-28T16:44.635Z`, `deletedAt null`, `count = 1` | never edited, never soft-deleted, nothing inserted |
| `core."user"` for the probe account | `createdAt == updatedAt == 2026-11-30T13:58.076Z` | no user write |
| `core."userSession"` rows for this user between `2026-12-03T11:47Z` and `12:13Z` | 13 rows | the only writes, and they are what `signIn` itself creates (authorised in the brief); 1152 exist for this user all-time because every lane signs in |

Why the read-back is a database read and not a GraphQL one: the persisted timezone is not
reachable through the API. `POST /metadata` rejects `timeZone` on `User`
(`Cannot query field "timeZone" on type "User"`), `currentUser.workspaceMembers` yields a
list whose `WorkspaceMember` type has no selectable `edges`, `POST /graphql` has no
`currentUser` at all, and `__type(name: "User")` / `__type(name: "WorkspaceMember")` come
back with an empty `fieldList`. This matches the same negative probe recorded on the
coordinator's side.

## Environment for reproduction

- Port server: second read-only `nudge-server`, `NODE_PORT=3121`,
  `NUDGE_FRONTEND_DIST=<worktree>/rust/crates/front-app/dist` (the `WASM_RC=0` bundle,
  served as `nudge-front-app-f69726b4f5a0ea46_bg.wasm` — confirmed by reading
  `GET http://127.0.0.1:3121/`), binary copied to `/tmp/reltz-bin/nudge-server`
  (sha256 `d49e2d452e39aa46…`, built 2026-12-03T17:54 from the main worktree; the
  branch diff touches no server-crate file, so the backend is main's).
- Port token: `python3 rust/tools/mint-port-token.py http://127.0.0.1:3121
  /tmp/relative-tz-port-token.json` → workspace `225e7928-607e-438c-b6c2-950a7b675206`,
  590 characters, never printed.
- Reference: signed in through the app UI at
  `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` with `/tmp/nudge-ref-creds.json`.
  For the row read: `signIn` succeeds against `POST /metadata` (the same call on
  `POST /graphql` returns `UNAUTHENTICATED`), the exchange gives a 668-character token
  kept in `/tmp/ref-token-creds.json` (0600), and records are read with
  `POST /graphql` `query P { people(first: 20) { edges { node { … } } } }` — the
  `/metadata` plane has no record queries (`findManyPeople` is not a field there).
  Nothing was written to the reference.
- Logs: `/tmp/reltz/port-{UTC,Asia_Tokyo,Asia_Ho_Chi_Minh,America_Los_Angeles}.log`
  carry `PORT_<zone>_RC=0`; `/tmp/reltz/ref-*.log` carry `REF_<zone>_RC=0`.
