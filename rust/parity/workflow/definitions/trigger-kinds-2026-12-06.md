# Trigger kinds: where they actually live on each side (measured 2026-12-06)

Captured read-only with no build, while a canonical harness leg owned port 3040. This exists because
the objective for the row said "4 trigger kinds" and a `pg_enum` / `%trigger%`-table probe on the
reference returns nothing: the kinds are not a Postgres enum on either side.

## Reference (twenty-ref)

Declaration — a TypeScript string enum in the shipped bundle, four members:

```
/app/packages/twenty-server/dist/modules/workflow/workflow-trigger/types/workflow-trigger.type.js
    WorkflowTriggerType["DATABASE_EVENT"] = "DATABASE_EVENT";
    WorkflowTriggerType["MANUAL"]         = "MANUAL";
    WorkflowTriggerType["CRON"]           = "CRON";
    WorkflowTriggerType["WEBHOOK"]        = "WEBHOOK";
```

There is no `workflow-trigger/enums/` directory (`ls` of it prints nothing), so `pg_type`/`pg_enum`
cannot see it. Confirmed negative probes on `twenty_ref`:

```sql
select table_schema||'.'||table_name from information_schema.tables
 where table_name ilike '%trigger%'
   and table_schema not in ('pg_catalog','information_schema');   -- 0 rows
```

Storage — the kind is a `"type"` string inside each element of a **jsonb array column** on the version
row, not a keyed `workflowTrigger` row:

```sql
select column_name, data_type from information_schema.columns
 where table_schema='core' and table_name='workflowVersion';      -- triggers : jsonb, steps : jsonb,
                                                                  -- status : USER-DEFINED (the only
                                                                  -- workflow enum in the schema)
```

`core.workflowVersion."triggers"`, first element as stored:

```json
[
  {
    "name": "Launch manually",
    "type": "MANUAL",
    "settings": { "icon": "IconUserPlus", "availability": { "type": "GLOBAL" }, "outputSchema": {} }
  },
  ...
```

Consumption — a `switch` over the four members in the metadata/trigger schema service:

```
/app/packages/twenty-server/dist/modules/workflow/workflow-builder/workflow-schema/workflow-schema.workspace-service.js
  :45   case WorkflowTriggerType.DATABASE_EVENT:
  :52   case WorkflowTriggerType.MANUAL:
  :63   case WorkflowTriggerType.CRON:
  :128  case WorkflowTriggerType.WEBHOOK:
  :476  case WorkflowTriggerType.MANUAL:      -- a second, partial switch
  :492  case WorkflowTriggerType.WEBHOOK:
```

`grep -o 'registerEnumType([^)]*)'` on that file prints nothing, so `WorkflowTriggerType` is **not** a
GraphQL enum: it is invisible to `/metadata` introspection on the reference side.

Data census (why a SELECT cannot score this row): `select count(*) from core."workflowVersion"` = **2**,
both with a non-empty `triggers` array, and `select t->>'type', count(*) ... group by 1` over
`jsonb_array_elements("triggers")` returns exactly `MANUAL|1`, `DATABASE_EVENT|1`. Two of four kinds are
exercised by the shipped data; the set has to come from the bundle.

## Port

`rust/crates/server/src/workflow/trigger.rs:117-122` declares the enum, and `:125-133` gives the wire
spellings it parses:

```rust
pub enum WorkflowTriggerType { DatabaseEvent, Cron, Manual, Webhook }
// parse(): "DATABASE_EVENT" | "CRON" | "MANUAL" | "WEBHOOK", anything else -> None
```

It is read from the same jsonb shape at `rust/crates/server/src/workflow/repository.rs:113-116`
(`first_database_event_trigger`): `trigger.get("type")` → `as_str` → `WorkflowTriggerType::parse`.
`grep -rln WorkflowTriggerType rust/crates/server/src` matches only `workflow/trigger.rs` and
`workflow/repository.rs`, so the port does not expose it through GraphQL either.

## The reference database, counted (2026-12-06 second pass)

The coordinator's probe came back empty and read as "no trigger enum exists, and no workflow enum either beyond
run status and version status". Both halves need correction, and the correction strengthens rather than weakens
the row. All readings are SELECT-only against the database that actually holds `twenty_ref`, which is the Docker
container **`infra-db-1`**, not the `twenty-ref` app container — `docker exec twenty-ref psql` dies with
`No such file or directory` because there is no local socket in that container, and a wrapper that swallows that
stderr prints an empty section that looks like a zero result.

```
docker exec -e PGPASSWORD=postgres infra-db-1 psql -U postgres -d twenty_ref -At
```

| question | measured answer |
| --- | --- |
| how many enums does the reference expose at all? | **57** distinct `core`-schema enum type names (joined `pg_type`→`pg_namespace`, deduped by name — joining by name across the ~63 workspace schemas multiplies and invents labels) |
| how many of them carry "trigger" in the name? | **exactly 1**: `routeTrigger_httpmethod_enum` |
| what are its labels? | `GET, POST, PUT, PATCH, DELETE` (5) — HTTP methods of a route trigger, not trigger kinds |
| does any column use it? | **0** `pg_attribute` rows reference any oid with that typname, and `information_schema.tables … 'routeTrigger%'` is **0** — it is an orphan type the ORM sync created and nothing reads |
| `%trigger%` as TABLES outside `pg_catalog` | **0** (this is what the coordinator saw) |
| `%trigger%` as COLUMNS | **9** real ones: `core.workflowVersion.triggers`, `core.agent.triggers`, `core.logicFunction.{cron,databaseEvent,httpRoute,serverRoute,tool,workflowAction}TriggerSettings`, `core.timelineActivityType.triggerFieldUniversalIdentifiers` |
| workflow-named enums | **4**: `workflowRun_createdBySource_enum`, `workflowRun_status_enum`, `workflowRun_updatedBySource_enum`, `workflowVersion_status_enum` — none is a trigger kind |
| rows actually exercising a kind | `core."workflowVersion"` = **2** rows; `jsonb_array_elements("triggers")` grouped by `t->>'type'` = `DATABASE_EVENT` 1, `MANUAL` 1; rows carrying `CRON` or `WEBHOOK` = **0** |

So the kind set has exactly one witness, and it is the bundle's TypeScript string enum — which is why the row is
two-sided **by artifact**. The count is four. Nothing in the database contradicts that; the database simply does
not carry the contract.

The bundle also settles the gate order the port has to match, since only one of those three gates is about
capability: `ref-source/wf-workflow-executor.workspace-service.js` runs `assertActionTypeEnabled` (defined
`:287-292`, called `:425`), then `assertRunApplicationMayUseStepOrThrow` (`:429`), then `getNodeRunRefusal`
(`:434`, refusal returned at `:437-440`). A disabled flag, an unpermitted application and an exhausted quota are
three different refusals with three different messages, and the port currently implements the first only.

## Verdict

Four on each side, and the four strings are byte-equal: `DATABASE_EVENT`, `MANUAL`, `CRON`, `WEBHOOK`.
Set equality, not a subset: no kind exists on one side and not the other. The row is **two-sided by
artifact class** (reference bundle file + port source file) and **not introspection-scoreable** on either
side, so an api-surface instrument cannot close or open it — a diff of GraphQL enums would report "no
such enum" on both sides, which is agreement but is not the measurement.

**This lifts `WF-5`.** That census row is `CEILING` and states its own blocker as "closing it needs the
trigger-handling source read, which is the ceiling" (`rust/UI_PARITY.md:11457` on `origin/main 87518394`). The
source read is now done on both sides and the count is four with no side-only member, so the row can move to
`CLOSED` — the proposed replacement line is in
`rust/parity/workflow/LEDGER-ROWS-workflow-tier-2026-12-06.md` under "Proposed edits to rows other regions own".
`WF-4` (the `__type(name:"WorkflowTriggerType")` null probe) is unaffected and agrees with this file: absence
from introspection is a fact about the plane, not about the contract.

## Why a database probe cannot succeed (added after the coordinator's probe came back empty)

The question was asked as "a column? a JSONB field? a GraphQL enum?" and the answer is *jsonb for the data,
a TypeScript union for the contract, neither for the enum*. So a `pg_enum` lookup, a
`information_schema.tables … '%trigger%'` lookup and a `/metadata __schema` enum scan all return **nothing
on the reference, correctly** — that empty result is the finding, not a failed probe. Anything that looks
like an enum here is a different contract: `workflowVersion_status_enum` (DRAFT / ACTIVE / DEACTIVATED /
ARCHIVED) is the version lifecycle, not a trigger kind, and must not be filed as one.

Seven commands, read-only, no build, no writes to the reference. The enum file is captured in this repo at
`rust/parity/workflow/ref-source/wf-workflow-trigger.type.js` (586 B, `docker exec twenty-ref cat`, four members
at `:12-15`, `registerEnumType` count 0), so steps 1 and 2 can be answered from the tracked artifact without a
container at all.

```bash
# 1. the contract — 4 members, source of truth
docker exec twenty-ref grep -A6 'WorkflowTriggerType\[' \
  /app/packages/twenty-server/dist/modules/workflow/workflow-trigger/types/workflow-trigger.type.js

# 2. proof it is NOT a GraphQL enum: this prints nothing on the reference
docker exec twenty-ref grep -c registerEnumType \
  /app/packages/twenty-server/dist/modules/workflow/workflow-trigger/types/workflow-trigger.type.js

# 3. proof it is NOT a Postgres enum or table — the database is in infra-db-1, the DB is named twenty_ref
docker exec -e PGPASSWORD=postgres infra-db-1 psql -U postgres -d twenty_ref -Atc \
  "select count(*) from pg_enum e join pg_type t on t.oid=e.enumtypid where t.typname ilike '%trigger%'"
# reads 5, and all 5 belong to ONE type — so count the TYPES, not the values:
docker exec -e PGPASSWORD=postgres infra-db-1 psql -U postgres -d twenty_ref -Atc \
  "select t.typname, string_agg(e.enumlabel, ', ' order by e.enumsortorder)
     from pg_type t join pg_enum e on e.enumtypid=t.oid
    where t.typname ilike '%trigger%' group by 1"
docker exec -e PGPASSWORD=postgres infra-db-1 psql -U postgres -d twenty_ref -Atc \
  "select count(*) from information_schema.tables
     where table_name ilike '%trigger%' and table_schema not in ('pg_catalog','information_schema')"

# 4. where the value physically lives — jsonb, not a column
docker exec -e PGPASSWORD=postgres infra-db-1 psql -U postgres -d twenty_ref -Atc \
  "select column_name, data_type from information_schema.columns
     where table_schema='core' and table_name='workflowVersion' and column_name in ('triggers','status')"

# 5. the census that shows why a SELECT reads 2, not 4
docker exec -e PGPASSWORD=postgres infra-db-1 psql -U postgres -d twenty_ref -Atc \
  "select t->>'type', count(*) from core.\"workflowVersion\" v,
     jsonb_array_elements(v.\"triggers\") t group by 1 order by 1"

# 6. the orphan proof — a trigger-named enum that no column references
docker exec -e PGPASSWORD=postgres infra-db-1 psql -U postgres -d twenty_ref -Atc \
  "select count(a.attrelid) from pg_attribute a join pg_type t on t.oid=a.atttypid
     where t.typname='routeTrigger_httpmethod_enum'"

# 7. total enum census, so '57 core enums, 1 trigger-named' is checkable
docker exec -e PGPASSWORD=postgres infra-db-1 psql -U postgres -d twenty_ref -Atc \
  "select count(distinct t.typname) from pg_type t join pg_namespace n on n.oid=t.typnamespace
     where n.nspname='core' and t.typtype='e'"

grep -n 'enum WorkflowTriggerType' -A6 rust/crates/server/src/workflow/trigger.rs   # port side, 4 variants
grep -rn 'WorkflowTriggerType' rust/crates/server/src | cut -d: -f1 | sort -u       # only trigger.rs + repository.rs
```

Reference container for the bundle is `twenty-ref`; the database is `twenty_ref` inside `infra-db-1`
(postgres:16, `127.0.0.1:5432`, `postgres`/`postgres`) — it is **read-only** here: no drop, no alter, no seed.
If step 1 prints nothing, the bundle layout moved — `docker exec twenty-ref sh -c 'find /app/packages/twenty-server/dist -name
"workflow-trigger.type.js"'` relocates it.
