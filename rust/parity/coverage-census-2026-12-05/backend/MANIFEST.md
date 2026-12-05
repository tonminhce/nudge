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
