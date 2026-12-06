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

## Verdict

Four on each side, and the four strings are byte-equal: `DATABASE_EVENT`, `MANUAL`, `CRON`, `WEBHOOK`.
Set equality, not a subset: no kind exists on one side and not the other. The row is **two-sided by
artifact class** (reference bundle file + port source file) and **not introspection-scoreable** on either
side, so an api-surface instrument cannot close or open it — a diff of GraphQL enums would report "no
such enum" on both sides, which is agreement but is not the measurement.
