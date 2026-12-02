# Relation aggregates: the measured contract on both sides (2026-12-03)

Instrument: live authenticated introspection over core `/graphql` on the reference
(`http://127.0.0.1:3001`) and on the port (`http://127.0.0.1:3000`, token minted by
`rust/tools/mint-port-token.py`, workspace `225e7928-607e-438c-b6c2-950a7b675206`). Reference leg
read-only. Scripts: `/tmp/probe-relation-aggs.py`, `/tmp/probe2.py`; machine-readable output in
`relation-aggregate-contract-2026-12-03.json`, raw console legs in
`relation-aggregate-contract-2026-12-03-raw.txt`.

## What this corrects

Item 10 of the probe-fixture section in `rust/FEATURE-PARITY.md` attributes **142 rows** to
"the aggregate family is never generated over a relation field", pointing at
`rust/crates/server/src/query/entry/schema.rs:1231-1236` and the pinned assertion at
`schema.rs:1713` (`!connection.contains("countEmptyCompanyId")`, message "relation fields stay out
of the connection's aggregate set"). Live introspection contradicts that as a general rule.

Counts of aggregate-shaped fields (`countEmpty*`, `countNotEmpty*`, `countUniqueValues*`,
`percentageEmpty*`, `percentageNotEmpty*`, `min*`, `max*`, `sum*`, `average*`) whose suffix names an
OBJECT-typed field of the same object type:

| object / connection | reference | port |
| --- | --- | --- |
| `Person` / `PersonConnection` | 35 relation aggs (81 aggs total) | 35 relation aggs (81 aggs total) |
| `Person` / `PersonGroupByConnection` | 35 (81) | 35 (81) |
| `Company` / `CompanyConnection` | 30 (71) | 30 (71) |
| `WorkflowRun` / `WorkflowRunConnection` | 10 (97) | 10 (97) |
| `WorkflowRun` / `WorkflowRunGroupByConnection` | 10 (97) | 10 (97) |
| `NoteTarget` / `NoteTargetConnection` | 30 (66) | 25 (61) |
| `Probe` / `ProbeConnection` | 10 (51) | 0 (5) |
| `Probe` / `ProbeGroupByConnection` | 10 (51) | 0 (5) |

The port therefore DOES emit the aggregate family over object-typed relation fields
(`countEmptyAvatarFile`, `countEmptyCreatedBy`, `countEmptyAddress`, `countEmptyTargetPerson`, …),
and `WorkflowRun`/`Person`/`Company` match the reference aggregate-for-aggregate. Removing the
`RelationColumn`/`MorphHead` exclusion would ADD fields the reference does not have: on
`PersonConnection` and `CompanyConnection` neither side emits `countEmptyCompanyId`, and the
`WorkflowRun` totals are already equal at 101 connection fields.

## What the rows actually measure

1. **`Probe` carries no system fields on the port (the dominant half).** The port's live `Probe`
   has 2 fields and 0 relations; the reference's has 14 fields and 7
   (`attachments`, `noteTargets`, `taskTargets`, `timelineActivities`, `agentChatThreadTargets`,
   `createdBy`, `updatedBy`). Every `ref-only` aggregate name is over a field the port-created
   custom object never got: `Id`, `createdAt`, `updatedAt`, `deletedAt`, `createdBy`, `updatedBy`,
   `position`, `searchVector` — the reference gives each of them the 5-op count/percentage family
   and the `DateTime` ones also `min*`/`max*`, on BOTH `ProbeConnection` and
   `ProbeGroupByConnection`. Root cause is `transpile_create_object`
   (`rust/crates/server/src/metadata/api/service.rs:522`) seeding only the `name` TEXT field, not
   the aggregate emitter. One fix, both row families.
2. **The 5 rows per polymorphic target (`*TargetProbe`) are fixture/cache state, not proven code.**
   The port's `NoteTarget` shows 16 fields / 6 relations where the reference shows 18 / 7 — the
   instance answering on :3000 does not see the `targetProbe` relation the fixture created. That
   must be re-measured on an instance seeded by the current `rust/tools/seed-parity-fixture.py`
   before it is called either a gap or a match.
3. **`unmatchedAggs` (3 on `Company`, 5 on `WorkflowRun`, identical on both sides)** are aggregate
   names whose suffix is not a field of the object type — same set on the port and the reference,
   so they are not divergences.

## Open tasks this leaves

- Custom-object system fields at creation (`service.rs:522`) — tracked as task #146, lane
  `feature/obj-field-naming`. Closing it also removes the denominator behind the `Probe` aggregate
  rows; re-measure rather than re-attribute.
- Re-measure the polymorphic-target aggregate rows against a fixture-current port instance — task
  #145's run covers the row counts; the two-sided aggregate name lists need a capture on that
  seeded instance.
- The `RelationColumn`/`MorphHead` exclusion and its pinning test stay as they are: this
  measurement is evidence FOR the exclusion, not against it. Task #147 is withdrawn.
