# Backend census raw captures (2026-12-05)

## Migrations (DB-only, no port boot required)
- `cc-ref-core-tables.txt`  reference `twenty_ref.core` table names (82)
- `cc-port-core-tables.txt` port `nudge_ui_parity.core` table names (84)
- `cc-ref-core-cols.txt` / `cc-port-core-cols.txt` `table.column` for core (1229 / 1280)
- `cc-ref-ws-tables.txt` reference parity-workspace tables (41, `workspace_17jjf9u2...`)
- `cc-port-ws-tables.txt` port parity-workspace tables (41, `workspace_51n8...`)
- `cc-ref-ws-cols.txt` / `cc-port-ws-cols.txt` `table.column` (880 / 880)
- `cc-ref-sig.txt` / `cc-port-ws-sig.txt` full column signature (`col | type | null | len`)
- `cc-baseline-tables.txt` tables parsed from `rust/baseline/workspace-schema-2.61.0.sql` (39 CREATE TABLE)
- `cc-ref-ws-pgclass-live.txt` re-query of the reference parity workspace via `pg_class` on `twenty_ref` (41 rows; matches `cc-ref-ws-tables.txt`, includes `accessGroupState` and `_probe`)
- `cc-agstate-cols.txt` two-sided `accessGroupState` column shape: `side|ordinal|column|type|null` (port + ref, identical 3 columns)
- `cc-agstate-constraints.txt` two-sided `accessGroupState` constraint list: `side|conname|contype` (both `accessGroupState_pkey` + `accessGroupState_id_check`)

## GraphQL schema introspection (live two-sided)
- `cc-ref-schema-metadata.json` reference `/metadata` full `__schema` (162q / 299m / 5sub / 730 types)
- `cc-ref-schema-graphql.json` reference `/graphql` full `__schema` (116q / 418m / 0sub / 664 types)
- `cc-port-schema-metadata.json` port `/metadata` full `__schema` (162 / 299 / 5 / 605 types)
- `cc-port-typenames.txt` port metadata type-name list
- `cc-ref-types.json` / `cc-port-types.json` __type field shapes (12 types per file)
- `cc-ref-types2.json` / `cc-port-types2.json` additional __type captures
- `cc-ref-job.json` / `cc-port-job.json` JobState/EnqueueJobsResult/EventLogQueryResult/RecordPermissionsResult
- `cc-port-mut-rt.json` port mutation return-type chain

No token bodies, no credentials, no secret values captured. Env fingerprint (ports, hosts, token
lengths, DB ids, timestamps) recorded in `../ledger-rows.md` and `../report.md`.

## CC-23 family census (2026-12-05, this pass)
- `cc-23-ref-types-kinds.json` reference `__schema { types { name kind } }` (730 entries)
- `cc-23-port-types-kinds.json` port `__schema { types { name kind } }` (603 entries)
- `cc-23-ref-only.txt` 129 names + kinds present on the ref but not the port
- `cc-23-port-only.txt` 2 names + kinds present on the port but not the ref (`Timestamp`, `Void`)
- `cc-23-ref-schema-full.json` reference full-schema capture with per-field type chains (fields + inputFields + enumValues)
- `cc-23-port-schema-full.json` port's equivalent (note: the port's `__schema.types[].fields` returns empty; the port's per-type `__type(name:…)` DOES return fields — this file is the aggregate view)
- `cc-23-family-a.txt` 38 OBJECT names with a `selection.rs` string reference
- `cc-23-family-a-null.txt` 4 (Webhook, ValidationRule, BillingSubscriptionItem, BillingSubscriptionSchedulePhase) — __type returns null
- `cc-23-family-a-null-anchors.txt` exact selection.rs line numbers per (a-NULL) name
- `cc-23-family-a-unlisted.txt` 34 — __type resolves but aggregate `__schema.types` omits the name (kind + field/enum counts per row)
- `cc-23-family-e.txt` 83 OBJECT types with NO string reference in selection.rs (reference implementation, not port bugs)
- `cc-23-family-b.txt` 0 (INPUT_OBJECTs — none)
- `cc-23-family-c.txt` 2 ENUM (`__DirectiveLocation`, `__TypeKind` — GraphQL spec introspection meta)
- `cc-23-family-d.txt` 4 SCALAR (`BigInt`, `ConnectionCursor`, `JSONObject`, `Upload`)
- `cc-23-family-f.txt` 2 pagination wrappers (`FieldConnection`, `SSOConnection`)
- `cc-23-family-census.md` the narrative table + MC handoff list + sanity-control probe of 5 siblings measured-equal in earlier tiers
- `cc-23-port-referenced.txt` 340 leaf type names collected from the port's per-type field-return chains (used to distinguish dangling vs unreferenced)

## CC-12/13/14/15 premise-correction pass (2026-12-06, this session — after coordinator's directive)
- Re-scored the four UI-tier rows against front-ui's tracked `dce62690` captures rather than the original truncated/stale-bundle reads. The un-truncated selector over `rust/parity/frontui/settings-sections/*.json` (11 files, `html` + `text` fields) is what produced the numbers now in `../ledger-rows.md`. No new instrument run; the artifact bytes are already tracked in main.
- **CC-14 CLOSED** as premise correction — reference `/settings/workflows`, `/ai-templates`, `/emails` all return the same 1142/589/2256/0-heading fallback card with URL unchanged (measured on `ref-settings-workflows.json`, `ref2-settings-workflows.json`, `ref2-settings-ai-templates.json`, `ref2-settings-emails.json` from front-ui's `2026-12-05T17:47Z` round). My original `n2277` figure does not appear in any of these. The port's real divergence was the redirect, closed by `front-app/src/settings.rs:504-505` (`unresolvable_leaf` → `NotFoundPage()`), flip-tested rc 101 on both pins. **Do NOT add a Workflows/AiTemplates `SettingsSection` variant — the reference has none.**
- **CC-15 CLOSED** — same class as CC-14, measured on `ref2-settings-ai-templates.json` (1142/589/2256/0).
- **CC-12 CLOSED as token/component conflation** — the port's toast viewport rule already reads `z-index: 10002` at `front-app/assets/style.css:158` + `front-app/src/main.rs:435`, landed at `5acc3433` (`Sat Dec 5 00:50 +07`). My original `app-behavior/toast/port.json z="2147483647"` was a stale-bundle read. The `2147483647` in the tree is only the token `--t-last-layer-z-index` (`tokens-light.css:74`, `tokens-dark.css:74`) consumed by modal rules.
- **CC-13 SPLIT** — the button `tabindex` leg is CLOSED on `4c3fda93` (`button[tabindex=0]` 7==7, two pins flip-tested rc 101); the focusable-mount-count leg stays OPEN (71 vs 52 / 30 vs 3, direction INVERTED from my original `121 vs 35 / 61 vs 5`). Motion header duration is NOT a divergence (both `0s`, `0.075s` absent from the served bundle).
- Ledger edits: `../ledger-rows.md` rows CC-12/CC-13/CC-14/CC-15 replaced with the corrected state + the verification table and flip-suite blocks under `### CC-12/13/14/15 verification pass`.

## CC-16 / CC-17 evidence (2026-12-05, this pass)
- `cc-16-evidence.md` the "port-only table list vs live reference = empty" measurement, with the exact `pg_class` query used, the fresh reference-side capture, and the closure framing (tracked-baseline staleness, NOT a port-only product table)
- `cc-17-evidence.md` per-table exact column lists for the 4 port-only core tables (`queueJob` 29, `databaseEvent` 18, `messageView` 6, `shortLinkClick` 7) and each one's reference-side counterpart (BullMQ keyspaces measured live on `infra-redis-1`: 48 `bull:*` keys total, including `bull:entity-events-to-db-queue:*`; `messageView` and `shortLinkClick` have no Redis keyspace — ceiling). Header records the 2026-12-05T17:47:44Z live re-count that corrected an off-by-one in the original prose (`queueJob` = 29, not 30).
- `cc-17-port-only-tables-cols.txt` full column-shape dump (from `information_schema.columns` on `nudge_ui_parity.core`) for the four port-only tables

## CC-23 family residual split (2026-12-05, this pass — after CO-3 withdrawal at `d59dc227`)
- `cc-23-family-e-residual.md` splits the original family-(e) 83 into **10 OPEN** (real port gaps where the port declares a containing-type field NAME but not the return-type triple: `ObjectRecordEvent`, `ObjectRecordEventProperties`, `ObjectRecordEventWithQueryIds`, `MetadataEvent`, `EventLogPageInfo`, `EnqueuedJob`, `PermissionFlag`, `MarketplaceAppRoleObjectPermission`, `MarketplaceAppRoleFieldPermission`, `UpsertRowLevelPermissionRulesResult`) **+ 73 CLOSED** (legitimate reference-internal OBJECTs no port field references). Records the residual arithmetic: 4 (a-null) + 34 (a-unlisted) + 4 (d-scalar) + 10 (e-open) = **52 OPEN** / 129; 2 (c) + 2 (f) + 73 (e-closed) = **77 CLOSED** / 129. Proof that the 10 (e-open) names don't appear in `selection.rs` (`grep -nE '"(MetadataEvent|ObjectRecordEvent|EnqueuedJob|PermissionFlag|UpsertRowLevelPermissionRulesResult)"' rust/crates/server/src/metadata/api/selection.rs` returns 0 hits) and the field-triple pattern to follow (`("Role", "permissionFlags", "[RolePermissionFlag!]")` at `:3071`).
- `cc-182425-ceiling-evidence.md` the measured numbers backing the CC-18 / CC-24 / CC-25 ceiling reasons: `twenty_ref.core.webhook = 0 rows @ 2026-12-05T19:02:52.464549+00` (control: `nudge_ui_parity.core.webhook = 12 rows` at `+52.488538+00`); the reference's 995 GraphQL roots with no dry-run/test/execute root (`../workflow/ceiling-2026-12-05/CEILING-VERDICT.md:46` + `no-dryrun-proof.json`); the reference has 0 stored workflow runs across 63 per-workspace `workflowRun` tables (`../workflow/ceiling-2026-12-05/ref-run-census.txt`). Restates each ceiling with those specific numbers instead of "cannot observe".

## Ledger edits this pass (CO-3 reframing)
- `../ledger-rows.md`: CC-27 reframed from "OPEN-EVIDENCE" (new class claim) to **"REFAMED → EVIDENCE FOR CC-19..CC-23"** — the instrument `rust/tools/api-surface-diff.py:266` `BULK_TYPES` already covers the field-shape and enum-label layers (`dto-field-missing/extra/type`, `enum-value-order/missing/extra/deprecated/deprecation-reason`); the artifacts stay as concrete data for MC, not as a new class.
- `../ledger-rows.md`: CC-28 kept OPEN — the differ strips `__`-prefixed names (`:290` `is_meta`, `:295` `strip_meta`), so the 6 GraphQL spec-meta OBJECTs (`__Directive`, `__EnumValue`, `__Field`, `__InputValue`, `__Schema`, `__Type`) are genuinely outside its coverage.
- `../ledger-rows.md`: **CC-29 added** for the 10 (e-open) names needing both `(containingType, fieldName, returnType)` triples in `OBJECT_FIELD_TYPES` AND `schema_type_specs()` entries.
- `../ledger-rows.md`: CC-23 row updated with the family split (52 open / 77 closed) and pointer to `cc-23-family-e-residual.md`.
- `../ledger-rows.md`: CC-18 / CC-24 / CC-25 rows now cite the measured numbers (0 webhook rows, 995 roots, 63 runs=0) instead of "cannot observe", with the evidence-file path.

## Enum-label census (2026-12-05, this pass)
- `cc-enum-labels-ref.json` reference `/metadata` per-enum label dump: `__type(name:X){ enumValues(includeDeprecated:true){name deprecationReason} }` for all 112 ENUM names from the earlier `cc-23-ref-types-kinds.json` walk
- `cc-enum-labels-port.json` port `/metadata` equivalent, 110 names (port booted on :3061 against `nudge_ui_parity`, `SKIP_MIGRATIONS=true`, single-root query loop because the port's parser rejects multi-root)
- `cc-enum-divergences.json` machine diff over the 110 shared names — 0 divergences; the 28-label gap is entirely in the 2 ref-only GraphQL spec-meta enums (`__DirectiveLocation` 20, `__TypeKind` 8)
- `cc-enum-divergences.md` narrative with instrument recipe, histogram sanity control, and cross-check against the coordinator's 11-type seed (its enum-typed fields resolve on the port and match label-for-label)

## CC-16 / CC-17 timestamped re-capture (2026-12-05 17:47 UTC, this pass)
- `cc-1617-timestamped/` — every DB count that supports CC-16 and CC-17 was re-read from the live databases with `now()::text` captured in the same connection so the numbers can be honestly compared across batches:
  - `port_now.txt` `2026-12-05 17:47:34.922707+00` (against `nudge_ui_parity` on `infra-db-1`)
  - `ref_now.txt` `2026-12-05 17:47:34.937909+00` (against the read-only `twenty_ref` on `infra-db-1`)
  - `port_ws_tables.txt` (41 rows) and `ref_ws_tables.txt` (41 rows) — `comm -3` diff is empty, CC-16 re-proves live-vs-live equality
  - `port_core_count.txt` = 84 and `ref_core_count.txt` = 82 core tables — the 2-table net gap is 4 port-only minus 2 ref-only (`_typeorm_migrations`, `_typeorm_generated_columns_and_materialized_views`)
  - `port_only_core_tables.txt` re-count via `pg_attribute` (drops soft-deleted cols): `databaseEvent=18`, `messageView=6`, `queueJob=29` (corrects the earlier prose "30"), `shortLinkClick=7`

## Field-shape census (2026-12-05, this pass — reference half inside the coordinator's 30-min window)
- `cc-field-shapes-ref.json` reference `/metadata` per-type field/arg/input capture over 480 shared names (`__type(name:$n){ fields(includeDeprecated:true){ name type{ kind name ofType{ kind name ofType{ kind name ofType{ kind name } } } } args{ name type{ … } } } inputFields{ name type{ … } } }`, 4-level `ofType` walk). 2140 fields, 0 unresolved.
- `cc-field-shapes-port.json` port equivalent, 480 entries. 921/2140 fields return `{kind:"NON_NULL",name:null,ofType:null}` or truncated chains — the port's per-type introspection registers the field names but cannot resolve the field's TYPE. 160 OBJECT types are fully null; 40 more are partial-null; 49 are fully resolved.
- `cc-ref-measured-at.json` / `cc-port-measured-at.json` — separate timestamps per half (`referenceMeasuredAt = portMeasuredAt = 2026-12-05T17:55:50Z`; captured independently because the reference token has ~30-min TTL and the two halves are not atomic).
- `cc-field-enum-divergences.json` — machine diff for the CC-27 field-shape layer AND the CC-26 enum-label layer in one artifact: buckets `spec_meta_per_type_absent` (6), `all_null_field_types` (160 rows: `name` + `field_count` + `null_count`), `partial_null_field_types` (40 rows: also carries the per-type list of null field names), `mutation_null_returns` (43 rows with reference return type + selection.rs anchor lines for the null returns on `Mutation` — CC-23 family (a) generalised), `real_field_missing` (0), `real_field_extra` (0), `real_arg_missing` (2 — `Object.indexMetadatas(filter, paging)`), `real_arg_extra` (11 — Application/Field/CommandMenuItem/GenerateResult/MarketplaceAppDetail add `filter`/`paging`/`id` args the reference doesn't declare), `real_input_extra` (4 — `CreateViewInput.isPrivate/isSystemSideEffect/universalIdentifier`, `UpdateViewInput.isPrivate`), `real_type_mismatch` (0), `real_input_type_mismatch` (0), `enum_divergences` (0).
- `cc-field-enum-divergences.md` — narrative for the field-shape layer: the buckets, the "what null type means on the port" section (the resolver drops the element type on the floor when `schema_type_specs()` returns None), the top 20 all-null types, the full `Mutation` 43-row null-return table with per-name selection.rs anchors, the 40 partial-null rows with their null field names, the real arg/input name divergences, and the instrument recipe (curl subprocess per type, single-root, `Connection: close`, 4-level `ofType` walk).

## Reference-half validity (this pass)
The reference half is valid: it ran with `/tmp/ref-token-creds.json` (freshly minted by the coordinator at ~17:52Z via `python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-new.json && cp /tmp/ref-token-new.json /tmp/ref-token-creds.json`, TTL 29.9 min). My two `/tmp/cc-*.py` instruments detect token expiry by inspecting `payload["errors"][0]["message"]` (never HTTP status — GraphQL returns 200 with an `errors` array on expiry) and abort mid-census; both halves completed with 0 aborts. The prior cf7b18b7 enum-label half is intact (I re-verified the payload before re-capturing).


## BM8 post-fold measurement pass (2026-12-06, this session — after coordinator's 19:15Z directive)
- `post-fold-bm8/re-measure-2026-12-06.json` — per-type live two-sided `__type(name:X)` + aggregate `__schema{types{name}}` on the folded tree (12 entries under `per_type`, plus `summary` with `port_name_count_fresh=615`, `ref_name_count_fresh=730`, `ref_only_fresh=117`, `port_only_fresh=2`).
- `post-fold-bm8/re-measure.py` — the instrument. Boots 12 single-root `__type` per side (port's `/metadata` rejects multi-root) + 2 aggregate `__schema` calls.
- `post-fold-bm8/ref-typenames-fresh.txt` — the 730 reference type names from this pass (matches the pre-fold `cc-23-ref-types-kinds.json` byte-for-byte; used to prove the reference bearer was still alive at 19:25Z).
- `post-fold-bm8/ref-mcp-shape.json` — live reference `__type(name:"McpServerTool")` capture; `McpServerTool` was NOT in the saved `rust/parity/metadata-missing-types/ref-type-shapes.json` seed set, so this is the reference side probed live under the 19:11Z bearer.
- `post-fold-bm8/boot-and-login.sh` — the sign-in → workspace-login-token → `getAuthTokensFromLoginToken` flow against the port's `/metadata` (with the `APP_SECRET` sourcing note: this DB's active envelope key is `c4bba86f`, so `APP_SECRET` comes from `/tmp/acs-lane.env`, NOT `/tmp/nudge-server-ui-parity.env`).

**Live verdicts**: all 12 BM8-registered types PRESENT on the port. 2 fully match (name+set+order): `EnqueuedJob`, `EventLogPageInfo`. 10 have identical field SETS but different ORDER (port = alphabetical, reference = declaration): `Webhook`, `ObjectRecordEvent`, `ObjectRecordEventProperties`, `ObjectRecordEventWithQueryIds`, `MetadataEvent`, `PermissionFlag`, `MarketplaceAppRoleObjectPermission`, `MarketplaceAppRoleFieldPermission`, `UpsertRowLevelPermissionRulesResult`, `McpServerTool`. Filed as one systematic row **CC-30** covering the 10 (single mechanism in `metadata/api/selection.rs::schema_type_specs()`).

**CC-23 recount (fresh, two independent runs)**: pre-fold tracked artifact (`backend/cc-23-port-types-kinds.json`, ~17:xxZ on 2026-12-05) recomputes to **port=605** (the ledger's "603" was stale prose — corrected in the CC-23 row), ref=730, ref_only=129, port_only=2. Post-fold (this pass, 19:25Z on 2026-12-06): **port=615**, ref=730, **ref_only=117** (delta −12), port_only=2 unchanged. The 12 delta entries are the CC-19..CC-22 + CC-2 cluster; all 12 moved from ref-only → shared.

No `.rs` code changed by this pass (pure measurement on the folded tree). Server killed after data capture (port 3079 released).


## BM12 two-sided re-measure on the published fold (2026-12-06T01:42Z–01:45Z)

The coordinator's directive was to take the numbers on the tree BM12 publishes. `origin/main` moved to `9307903d`
("Publish the BM12 verdict") mid-pass, so the port was rebuilt from it (`-j 1`, `CARGO_TARGET_DIR=/tmp/nudge-target-coverage-census`,
never `rust/target`) and everything below re-measured against that binary.

- `measure-post-fold-types.py` — the instrument: 12 single-root live `__type` on the port + one aggregate `__schema{types{name}}`.
- `measure-bm12.json` — the artifact. `port_tree = 9307903d7613402e7826162e4fa2d4d9d0fccfbb`, `measuredAt = 2026-12-06T01:42:55Z`.
  10 `PORT_ORDER_DIFF` + 2 `PORT_MATCHES`; `port_schema` carries the 620-name list, the 114 ref-only names and `port_only = [Timestamp, Void]`.
- `measure-bm12-port.log` — the run's stdout (per-type `ref=/port=` counts + `PORT_TYPES=620 REF_TYPES=730 REF_ONLY=114 PORT_ONLY=2`).
- `seed-port-for-measure.sh` — recreate + seed `nudge_ui_parity` the way `measure-batch-ledger.sh` does and leave a server on `:3079`.
  Records `PRE_SIGNINGKEY_ROWS`/`POST_SIGNINGKEY_ROWS` and `ACTIVE_KEY_ID` because an unseeded parity DB makes
  `measure-batch-ledger.sh:110` exit 3 on `ENV_APP_SECRET_MISMATCH` (that is what BM12's own measure step would have hit).
- `ref-live-halves.json` + `ref-typenames-live-bm12.txt` — **live reference halves** captured read-only at 01:44:21Z by `measure-ref-halves-live.py`.
  12 type shapes + the 730-name aggregate + per-name kinds. 11/12 agree with the tracked halves on **set and order**
  (`McpServerTool` has no half in `metadata-missing-types/ref-type-shapes.json` by design; it matches `post-fold-bm8/ref-mcp-shape.json`).
- `measure-ref-halves-live.py` — the reference-side instrument. Gates on a countable read (`REF_GATE mutation_fields=299`) before
  it captures anything, validates every half's own payload (a dead token answers HTTP 200 with an `UNAUTHENTICATED` frame),
  writes to `/tmp` by default, and `--install` refuses unless all 12 halves came back clean and leaves `.bak-pre-bm12-live` copies.
  Reference origin is `ws-<id>.localhost`, which does not resolve from here — the instrument goes to `127.0.0.1:3001` with a `host:` header.
- `two-sided-summary-bm12.txt` — port-vs-reference per-type field lists with the first divergence index, and the set arithmetic.
- `union-census.json` — **new finding (CC-31)**: the port answers `possibleTypes = 0` for all 3 UNION types
  (`CommandMenuItemPayload`, `PageLayoutWidgetPosition`, `WidgetConfiguration`) where the reference answers 2 / 3 / 29, and 2 of those names
  appear twice in the port's aggregate list (once `kind=UNION`, once `kind=OBJECT`) → port list 620 entries / **618 unique names**;
  reference 730 / 730. Source anchors: `metadata/api/selection.rs:783`, `:986`, `:2782`, `:2796`, `:11965`.
- `ref-only-post-bm12.txt` — the surviving 114-name ref-only list (byte-identical between the `ee768905` run and the `9307903d` run).

**Why the fold could not move these numbers (proved, not assumed)**: `git diff --name-only ee768905..9307903d -- '*.rs'` = 3 files
(`auth/routes.rs`, `auth/two_factor.rs`, `metadata/api/handlers.rs`); the only scored-plane hunk is inside `handlers.rs`'s `mod tests`
(+4/−1, `ON CONFLICT` idempotency). `rust/crates/front-app/src/**` has 0 delta, so the KS/MO/PR instruments re-ran with identical
tallies and `*_IDS new=0`.

## Instrument families created for the unscored tiers (KS / MO / PR)

Each lives in its own directory with its own row-id map so ids stay stable across batches, and each is `--check`-runnable with no
server, token or database, so a batch can wire it into a gate without a port.

- `../hotkeys/emit-hotkey-rows.py` → rows `KS-2`..`KS-31` (`KS_TALLY combos=30 CLOSED=2 OPEN=17 OPEN-DOC=10 OPEN-PORT=1 raw_listener_files=3`).
  Scores the port's THREE registration sources (`HotkeySpec::parse`, raw `add_event_listener_with_callback("keydown")`, and the
  documentation-only `SHORTCUT_GROUPS` table) against the tracked reference bundle registry.
- `../motion/emit-motion-rows.py` → rows `MO-2`..`MO-14` (`MO_TALLY rows=13 CLOSED=1 OPEN=5 OPEN-TAG=4 OPEN-COUNT=1 CEILING=2`,
  `MO_XCHECK tracked_table=AGREES`). Reads the front-ui lane's tracked captures read-only and downgrades a zero-difference surface whose
  fingerprint repeats within its own side to `CEILING` (that is what `/objects/people` does — 4 captures, one fingerprint).
- `../permissions/emit-permission-rows.py` → rows `PR-2`..`PR-62` (`PR_TALLY rows=61 CLOSED=36 OPEN=6 OPEN-PLANE=10 CEILING=9 leg_files=6 live=0`).
  Scores the six tracked `../../metadata-op-extra-2026-12-04/legs-record-permissions-*.txt` leg files in both dialects on the frame signature
  `(status, rows, codes, errors)` **per plane**, plus the `recordPermissions` root-surface rows. `--live` self-refuses while a canonical leg is running.
- `../ledger-state-tally.py` — asserts the row grammar: strict state cells, no duplicate ids, every mentioned id has a row, and the
  narrative-vs-layout split of headings. Run it as `python3 rust/parity/coverage-census-2026-12-05/ledger-state-tally.py HEAD WORKTREE`
  to see movement between the published file and the working one. It takes `LEDGER_PATH=<file>`, so the same instrument judges any lane's
  source; a prefix whose rows live in another lane's file is resolved there instead of being counted as a gap here (`EXTERNAL_LEDGERS=FU=<path>,CC=<path>`
  overrides the default map). A **row** pointing at another lane's id is a dependency and must find a *countable* row; **prose** naming those
  ids is a report about their file and is counted separately, otherwise writing about another lane's broken cells reads as this ledger's own
  gap. Measured on this tree: this file `EXTERNAL_POINTERS=18 POINTER_RESOLVED=16 POINTER_UNRESOLVED=2` (`FU-7`, `FU-9`) and
  `EXTERNAL_PROSE_MENTIONS=5 PROSE_UNCOUNTABLE_THERE=5`; their file `EXTERNAL_POINTERS=17 POINTER_RESOLVED=17 POINTER_UNRESOLVED=0`,
  `STATE_ROWS=21 {CLOSED: 8, CEILING: 1, OPEN: 12}`, `PROSE_PADDED_CELLS=7`, `IDS_WITHOUT_COUNTABLE_ROW=1` (`UI-1`, whose row lives in the
  spliced `ui-parity-diff` block, not in either lane's source). **The pointer path is non-vacuous**: deleting exactly `| FU-15 |` and
  `| FU-21 |` from a scratch copy of the front-ui source moved `POINTER_RESOLVED` 16 → 14 and `POINTER_UNRESOLVED` 2 → 4 naming both ids,
  with every other line of the tally unchanged; the scratch copy was deleted after the reading.
- `../parity_row_contract.py` — the exit rule the three emitters above import, so one leg means one thing. Measured on this tree:

  | leg | `--check` rc | bare rc | movement line |
  | --- | --- | --- | --- |
  | KS | 0 | 0 | `KS_MOVEMENT … tracked_rows=30 measured_rows=30` |
  | MO | 0 | 0 | `MO_MOVEMENT … tracked_rows=13 measured_rows=13` |
  | PR | 0 | 0 | `PR_MOVEMENT … tracked_rows=61 measured_rows=61` |
  | any, `--ledger /nonexistent.md` | 2 | 2 | `*_MOVEMENT unavailable: … No such file` |

  rc 0 = nothing moved, rc 1 = a row the published ledger scores `CLOSED` is open in the measurement, rc 2 = the leg could not judge.
  `--check` deliberately does not appear in that decision: it only stops the id map being written. Both emitters that disagreed with this
  (`motion` and `permissions` returned 1 **only** under `--check`, so a batch that forgot the flag got green from the same red rows) were
  changed to it, and the `hotkeys` rule ("fail whenever a combo is unbound") was replaced too — the ledger already publishes those 17 rows
  as `OPEN`, so that leg would have been red from the day it was wired and would have taught a batch nothing.
  **Non-vacuity proved, not assumed**: with one ledger row rewritten `CLOSED` in a scratch copy (`--ledger`), each emitter returned rc 1 and
  named the victim — `KS_REGRESSION KS-2`, `MO_REGRESSION MO-3`, `PR_REGRESSION PR-10` — then the scratch copies were deleted.

