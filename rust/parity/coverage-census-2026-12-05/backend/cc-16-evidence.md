# CC-16 — Evidence for the closure framing

**Coordinator's ask:** produce the precise statement of "which schema/table the
live port adds that the reference does NOT have" (the port-only table list) with
the live `information_schema` query and both rows' values, so the row can be
closed either as "port-only product table" or "re-dump the baseline".

**Measurement result:** the port-only list vs the LIVE reference parity workspace
is **empty**. The row closes as tracked-baseline staleness, not as a port-only
product divergence.

## Live-vs-live workspace table set

Query (identical shape on both sides, run from `infra-db-1`):

```sql
-- port
SELECT relname FROM pg_class c
  JOIN pg_namespace n ON n.oid = c.relnamespace
 WHERE n.nspname = 'workspace_51n8pnntqxxbuzejsyqz4ltnn'
   AND c.relkind = 'r'
 ORDER BY relname;

-- reference (twenty_ref database on the same Postgres container)
SELECT relname FROM pg_class c
  JOIN pg_namespace n ON n.oid = c.relnamespace
 WHERE n.nspname = 'workspace_17jjf9u2w16ju9hkk0noxopgi'
   AND c.relkind = 'r'
 ORDER BY relname;
```

Result: **41 rows on each side**. `comm` diff (sorted sets, both directions):
**0 port-only rows, 0 reference-only rows**. Captures:
`cc-port-ws-tables.txt` (41 rows, existing), `cc-ref-ws-pgclass-live.txt` (41
rows, re-queried via `pg_class` this pass to satisfy the coordinator's
suggestion), `cc-ref-ws-tables.txt` (41 rows, existing) — the fresh re-query
matches the existing capture exactly, so the earlier diff was not a
`information_schema`-vs-`pg_class` artifact.

Both 41-row sets include:

- **`_probe`** — the seed-parity-fixture table (owned by the objective's
  harness, present on both sides; excluded from "real" counts).
- **`accessGroupState`** — the product table the coordinator flagged. Present
  on BOTH live sides (port `51n8pnn…`, reference parity `17jjf9u2…`).

## `accessGroupState` column shape — two-sided, identical

Capture: `cc-agstate-cols.txt`.

```
port|1|id|smallint|NO
port|2|generation|bigint|NO
port|3|materializedGeneration|integer|NO
ref |1|id|smallint|NO
ref |2|generation|bigint|NO
ref |3|materializedGeneration|integer|NO
```

Constraints: `cc-agstate-constraints.txt`.

```
port|accessGroupState_id_check|c
port|accessGroupState_pkey|p
ref |accessGroupState_id_check|c
ref |accessGroupState_pkey|p
```

Materialized views in either workspace schema: **0** on both sides (`relkind='m'`
count via `pg_class` = 0 for both `workspace_51n8pnn…` and `workspace_17jjf9u2…`).
So `accessGroupState` is a real product table on both sides, not a
PostgreSQL-internal artifact.

## The tracked baseline — what it actually is

`rust/baseline/workspace-schema-2.61.0.sql`:

- Header: `-- Dumped from database version 16.16 (Debian 16.16-1.pgdg13+1)`
  → dumped by pg_dump 16.16 from a Debian postgres, i.e. the `twenty-ref`
  container's own Postgres (which shares the `infra-db-1` process per
  `PG_DATABASE_URL=postgresql://postgres:postgres@infra-db-1:5432/twenty_ref`
  inside the twenty-ref container).
- Creates schema `workspace_6n57znb4w89f8r7xudebmf0`. That schema **still
  exists on the live `twenty_ref`** (queried via `pg_namespace`) and **still
  holds exactly 39 `relkind='r'` tables** (measured this pass, output:
  `workspace_6n57znb4w89f8r7xudebmf0|39`). No `accessGroupState` in it
  (direct `pg_class` query for that name in that schema returned 0 rows).
- Table count 39 (parsed from the SQL file with the line-based regex
  `CREATE TABLE (?:IF NOT EXISTS )?(.+?)\s*\(` + `.split('.')[-1].strip('"')`)
  matches the live count of the schema it was dumped from, byte-for-byte.

So the baseline is a **faithful snapshot of a specific reference workspace**
that was provisioned before the reference's own `accessGroupState` migration
ran. It is not a snapshot of the CURRENT reference parity workspace (`17jjf9u2…`,
41 tables) nor of the port's live parity workspace (`51n8pnn…`, 41 tables). The
tracked artifact is one product table behind both live sides.

## Closure statement

CC-16 closes as:

> The workspace-schema baseline `rust/baseline/workspace-schema-2.61.0.sql` is a
> Debian-postgres pg_dump of the reference's `workspace_6n57znb4w89f8r7xudebmf0`
> schema, captured before the reference's own `accessGroupState` migration
> existed. The live port parity workspace (`workspace_51n8pnntqxxbuzejsyqz4ltnn`)
> and the live reference parity workspace
> (`workspace_17jjf9u2w16ju9hkk0noxopgi`) are **measured-equal** at 41 tables
> each (40 real + the shared `_probe` fixture), zero port-only tables, zero
> reference-only tables, and `accessGroupState` is present on BOTH sides with
> identical column types + `accessGroupState_pkey` + `accessGroupState_id_check`
> and no materialized views behind it. The fix is to re-dump the baseline from
> a reference workspace that has run the current migrations (e.g. re-dump from
> `workspace_17jjf9u2…`, or from a fresh reference-provisioned workspace), so
> the tracked artifact matches what both live sides currently carry. **Do NOT
> add the table to the port (it already has it) and do NOT drop it (the
> reference has it too).**

This is NOT the same class as CC-17. CC-17's four port-only core tables
(`queueJob`, `databaseEvent`, `messageView`, `shortLinkClick`) are genuinely
absent from the reference's `twenty_ref.core` schema — CC-17 is a real
port-vs-ref divergence. CC-16 is tracked-artifact staleness only.

## Owner

migrations/baseline owner (whatever lane owns `rust/baseline/**`) — re-dump the
`.sql` from a current reference workspace. No product code change; the port
already matches the reference's live workspace set.

## Evidence files

- `cc-ref-ws-pgclass-live.txt` — fresh reference parity workspace pg_class list,
  41 rows, matches existing `cc-ref-ws-tables.txt`.
- `cc-agstate-cols.txt` — two-sided column-shape capture.
- `cc-agstate-constraints.txt` — two-sided pkey + check-constraint capture.
- Existing `cc-port-ws-tables.txt` / `cc-ref-ws-tables.txt` /
  `cc-baseline-tables.txt` / `cc-{port,ref}-sig.txt`.
