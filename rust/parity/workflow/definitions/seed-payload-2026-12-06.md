# Seed payload for `core.workflowVersion` — handoff to the coordinator, 2026-12-06

Task 3 of the brief: `rust/tools/seed-parity-fixture.py` never writes `core.workflowVersion`, so the
port's rows in that table are test residue and the WAIT divergence stays open. The file is yours, so
nothing below is an edit request I made — it is the exact payload plus the constraints that decide
whether it can be inserted at all.

## The two reference rows, verbatim column values

Read SELECT-only from `twenty_ref` → `core.workflowVersion` (the reference has exactly **2** rows there,
and `core.workflow` has exactly **2**):

| column | row 1 | row 2 |
| --- | --- | --- |
| `id` | `5db3c6bb-e22d-54bb-9784-e2dc5d189aa4` | `07b0d539-d774-5ae1-9f2f-a70fa08f75a0` |
| `workspaceId` | `00162a10-daa0-485a-953d-9b4fdc26883c` | same |
| `applicationId` | `7fabf7b5-9e71-4980-86af-3e63b7b46e27` | same |
| `coreWorkflowId` | `1453c045-ef37-5537-8712-67e57624f2b4` | `00d4b80b-8875-592e-b33b-a6eccd37bc7b` |
| `workflowId` | **NULL** | **NULL** |
| `status` | `ACTIVE` | `ACTIVE` |
| `isSystemSideEffect` | `false` | `false` |
| `steps` | 3 objects, 15,815 B | 9 objects, 8,604 B |
| `triggers` | 1 object (`MANUAL` / "Launch manually") | 1 object (`DATABASE_EVENT` / "Record is created or updated", `person.upserted`) |

Step types as the reference authors them: row 1 = FORM, CREATE_RECORD, CREATE_RECORD; row 2 = CODE,
FILTER, CODE, FIND_RECORDS, CODE, IF_ELSE, UPDATE_RECORD, CREATE_RECORD, UPDATE_RECORD. All 12 are inside
the port's accepted set (`actions/settings.rs:27 WORKFLOW_ACTION_TYPE_NAMES: [&str; 23]`), and
`validate_steps_params()` (`actions/settings.rs:305`) returns **0 issues** over these exact bytes —
measured earlier in this lane.

The full JSON, including the verbatim `steps`/`triggers` arrays, is committed at
`rust/parity/workflow/definitions/ref-workflowVersion-2026-12-05.json` (`versions[]`, one entry per row,
plus the captured `status` block). Take the bytes from there rather than retyping them.

## Why a straight copy will not insert

Three of the four id columns are NOT NULL **and** carry foreign keys (`twenty_ref`,
`information_schema.table_constraints`):

| constraint | column | references |
| --- | --- | --- |
| `FK_4316468725741b8e11e02b144f3` | `workspaceId` | `core.workspace.id` |
| `FK_29f62766c5b109981244b97060d` | `applicationId` | `core.application.id` |
| `FK_a94dcf82da41ca8e07cc6d912a9` | `coreWorkflowId` | `core.workflow.id` |

Measured in `nudge_ui_parity`: the reference `workspaceId` → **0 rows**, `applicationId` → **0 rows**,
both `coreWorkflowId`s → **0 rows**. So the insert must re-point all three, and re-pointing
`coreWorkflowId` means creating (or reusing) `core.workflow` rows too, which changes what
`core.workflow`'s row count means as a parity number.

The remaining columns and their defaults, so a seed that omits them behaves predictably:
`createdAt`/`updatedAt` default `now()`, `id` defaults `uuid_generate_v4()`, `status` defaults
`'DRAFT'::core."workflowVersion_status_enum"`, `isSystemSideEffect` defaults `false`;
`universalIdentifier` is **NOT NULL with no default** — it must be supplied. `workflowId`,
`workspaceWorkflowVersionId`, `steps`, `triggers` are nullable.

A re-point target that already satisfies both the workspace and application FKs in the port (measured:
each has ≥1 `core.application` row and 3 existing `core.workflowVersion` rows):

```
cd9ae91e-9fcc-4863-917c-c68399e39563   "Aggregate Parity"
1a0c3c36-035a-4deb-ab85-08d904a39400   "Aggregate Parity"
be9fc946-9b14-4dd0-bfb0-1e7f44a2fa5e   "Aggregate Parity"
```

If you seed the reference's `ACTIVE` rows, note that they will sit beside the residue below and the
counts stop being comparable across batches unless the census is filtered by `workspaceId` (the
`PIN_WS=UNPINNED` trap from the created-by work applies here too).

## The residue this is meant to replace — measured 2026-12-05T18:43Z

`nudge_ui_parity`, read-only:

| measurement | value |
| --- | --- |
| `core.workflowVersion` rows | **220** |
| …with `steps = '[]'` | 183 |
| …whose steps contain a `"type"` key | 18 — **every one of them contains `WAIT`** |
| …with step objects but no `"type"` key anywhere | 19 |
| total step objects across the table | 43 |
| distinct `workspaceId` values in the table | **201** |
| `core.workflow` rows | 262 |

The row count moved 66 → 99 → 220 over roughly two hours while other lanes ran db_tests, so **any count
from this table needs a timestamp to mean anything**. 201 distinct workspaces against 201 rows is the
clearest sign: these are per-test throwaway workspaces, not product output — which is why the
stored-row diff is not a parity measurement and why seeding alone will not clean the table. The `WAIT`
literal exists in product source only as the test fixture at `workflow/wake.rs:666`.

Two things therefore need deciding together: seed the 2 reference rows, **and** bound the residue (a
seed without a cleanup leaves 220 unwitnessable rows next to 2 real ones, and the next census is
meaningless either way).

## What I did not do

I did not touch `seed-parity-fixture.py` (yours), did not write to `twenty_ref` or its database, and did
not seed anything into `nudge_ui_parity` from this doc — every number above is a `SELECT`.
