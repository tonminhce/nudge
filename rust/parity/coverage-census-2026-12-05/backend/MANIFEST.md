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

## CC-16 / CC-17 evidence (2026-12-05, this pass)
- `cc-16-evidence.md` the "port-only table list vs live reference = empty" measurement, with the exact `pg_class` query used, the fresh reference-side capture, and the closure framing (tracked-baseline staleness, NOT a port-only product table)
- `cc-17-evidence.md` per-table exact column lists for the 4 port-only core tables (`queueJob` 30, `databaseEvent` 18, `messageView` 6, `shortLinkClick` 7) and each one's reference-side counterpart (BullMQ keyspaces measured live on `infra-redis-1`: 48 `bull:*` keys total, including `bull:entity-events-to-db-queue:*`; `messageView` and `shortLinkClick` have no Redis keyspace — ceiling)
- `cc-17-port-only-tables-cols.txt` full column-shape dump (from `information_schema.columns` on `nudge_ui_parity.core`) for the four port-only tables

## Enum-label census (2026-12-05, this pass)
- `cc-enum-labels-ref.json` reference `/metadata` per-enum label dump: `__type(name:X){ enumValues(includeDeprecated:true){name deprecationReason} }` for all 112 ENUM names from the earlier `cc-23-ref-types-kinds.json` walk
- `cc-enum-labels-port.json` port `/metadata` equivalent, 110 names (port booted on :3061 against `nudge_ui_parity`, `SKIP_MIGRATIONS=true`, single-root query loop because the port's parser rejects multi-root)
- `cc-enum-divergences.json` machine diff over the 110 shared names — 0 divergences; the 28-label gap is entirely in the 2 ref-only GraphQL spec-meta enums (`__DirectiveLocation` 20, `__TypeKind` 8)
- `cc-enum-divergences.md` narrative with instrument recipe, histogram sanity control, and cross-check against the coordinator's 11-type seed (its enum-typed fields resolve on the port and match label-for-label)
