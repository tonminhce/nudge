# enum-rich-types lane — findings (2026-12-03, feature/enum-rich-types, base origin/main 1f3abb9a)

Lane owner files: `metadata/api/collections.rs`, `metadata/api/handlers.rs`,
`metadata/api/events.rs`, `standard_objects/definitions.rs`.

## Summary

The assigned cluster (15 `core/dto dto-field-type` rows of family `enum-flattened-to-string`,
6 of the 15 `core/dto dto-field-missing object-field` rows attributed to lane files) cannot be
closed inside the lane-owned files. Every row's root cause is in a file the lane is forbidden to
edit (`query/entry/graphql.rs`, `query/entry/schema.rs`, `metadata/api/service.rs`). The differ's
`portFileLine` for these rows is a token-index heuristic (it reports where the field-name string
first appears in `INDEX_FILES`), not the emission site — verified below. No `.rs` changes were
made; only artifacts and this report.

## The differ line attribution is cosmetic

`rust/tools/api-surface-diff.py:line_for` (758-784) resolves `portFileLine` for a `core/dto`
`dto-field-type` row by `_INDEX["lit"][field-name]` — the first quoted-string occurrence of the
field name across `INDEX_FILES`. So:

- `MessageParticipant.role` → `collections.rs:25` is `"role"` inside `TRACKED_COLLECTIONS`, not a
  field declaration.
- `Blocklist.scope` → `collections.rs:443` is `"scope": scope` in the `ConnectedAccountPublicDTO`
  runtime JSON, a different type.
- `WorkspaceMember.dateFormat/timeFormat/numberFormat` → `handlers.rs:2057-2059` is `row.date_format`
  serialization, not a declared type.
- The four `status` rows all collapse to `events.rs:509` = `"status": "ACTIVE"` in a unit test.

Grep of the four lane files for `schema_type_specs`, `output_type`, `declared_object_type`,
`FieldMetadataType::Select`, and any of the 15 `*Enum` type names returns **zero** matches. The lane
files carry runtime JSON (data) and `StandardFieldDefinition { field_type: "SELECT" }` metadata;
they do not emit the core `/graphql` SDL. The git history confirms the earlier
"core rich type shapes" cluster (`7978a1ea`, `cc784f0a`, 330 → 15 rows) edited
`query/entry/graphql.rs`, not these files.

## Where the core SDL field type is actually produced

`query/entry/graphql.rs:4740-4809` builds each record object's introspection field list from
`schema.fields()`; the per-field type comes from the `output_type` match at `4751-4806`. That match
has arms for Relation, Uuid, Boolean, Numeric, MorphRelation, Number, Rating, Position, DateTime,
TsVector, RawJson, Actor, FullName, Links, Emails, Phones, Address, Currency, RichText,
Array/MultiSelect, Files — **and no `FieldMetadataType::Select` arm**, so Select falls to
`_ => scalar_type(graphql_scalar_name(field.field_type))`, and `graphql_scalar_name` (`4990-5003`)
returns `"String"` for Select. The enum TYPE itself is already emitted (same function, `4922-4935`)
and the create/update inputs already use it (`schema.rs:1043-1046`); only the object field's output
type is flattened to `String`. That is exactly the `enum-flattened-to-string` family.

## Two-sided measurement (live)

Reference leg: read-only Twenty 2.61.0 at `ws-17jjf9u2….localhost:3001` via authenticated core
`/graphql` introspection (`enumrich-ref-types.json`, `enumrich-ref-types2.json`, `enumrich-ref-probe.json`).
Port leg: `http://127.0.0.1:3000/graphql` (`enumrich-port-types*.json`). `:3000` runs main's build;
its `query/entry/graphql.rs` is byte-identical to this lane's base (no lane change touched it), so it
reproduces the same dynamic generator that emits `String`. See `two-sided-verdict.md` for the table;
all 13 lane-attributed fields report `String` on the port against the reference's named enum.

The 2 enum rows the lane does not own point at `selection.rs:871`
(`MessageChannelMessageAssociation.direction → MessageChannelMessageAssociationDirectionEnum!`) and
`service.rs:5560` (`Opportunity.stage → OpportunityStageEnum!`). Both share the identical root cause
(the missing Select arm), so a single graphql.rs fix closes all 15.

## Proposed fix (NOT applied — file is outside lane ownership)

Add one arm before the `_ =>` at `query/entry/graphql.rs:4805`:

```rust
FieldMetadataType::Select => declared_object_type(
    field,
    &super::schema::record_enum_type_name(&object.name_singular, &field.name),
),
```

`record_enum_type_name` (`schema.rs:990`) = `pascal_case(object) + capitalize_first(field) + "Enum"`,
which reproduces all 15 reference names measured above (e.g. `CallRecording` + `RecordingRequestStatus`
+ `Enum`). `declared_object_type` follows `field.is_nullable`, giving `TaskStatusEnum` (Task.status is
nullable) and `…Enum!` for the rest — matching the reference exactly. The owner must also confirm the
runner hazard: a field declared as a named enum must still read and filter (the reference answers the
enum token; a `text`-typed column against an enum value has broken select writes/filters in this port
before — see the query-engine enum note). A read + filter round-trip test for one enum field (e.g.
`CallRecording { status }` and `filter: { status: { eq: IN_SYNC } }`) should be added there.

## The 6 lane-attributed `dto-field-missing object-field` rows (all on `Probe`)

`Probe` is a runtime custom object the differ creates via the port's own create path; it is not a
`StandardFieldDefinition` (grep of `definitions.rs` for `probe` is empty), so `definitions.rs` cannot
supply its fields. The reference derives the standard audit columns + inverse relation connections for
any object; the port exposes only what `createOneObject` seeds. Per the prior
probe-fixtures analysis (memory `project-probe-fixtures-field-half.md`) and the ledger's item-10
correction, the surviving Probe rows root-cause to:

- `metadata/api/service.rs:522` `transpile_create_object` seeds only `name`
  (`updatedAt`, `deletedAt`, `position`, `searchVector`, `createdBy`, `updatedBy`).
- `metadata/api/service.rs:820` inverse relation named from label vs object-plural
  (`taskTargets`, `timelineActivities`, `agentChatThreadTargets`, `noteTargets`).
- `query/entry/schema.rs:1231` / `:1713` relation aggregates skipped (the `*ProbeConnection` rows).

None of these files are lane-owned. The `:3000` `Probe` capture shows only `id` + `name` because
`:3000`'s fixture DB was not seeded with the targetProbe relations that the differ's own run-instance
uses, so it overstates the gap; the authoritative row set is the postbatchC ledger's 6.

## Rows the lane could not close, with responsible file:line

| rows | family | responsible file:line (not lane-owned) | why |
| --- | --- | --- | --- |
| 15 `dto-field-type` enum (13 lane-attributed + direction + stage) | enum-flattened-to-string | `query/entry/graphql.rs:4751-4806` `output_type` match | no `Select` arm → `_ => String` via `graphql_scalar_name` (`graphql.rs:5001`) |
| 6 `dto-field-missing object-field` on Probe (updatedAt, deletedAt, position, taskTargets, timelineActivities, agentChatThreadTargets) | object-field | `metadata/api/service.rs:522` (create seeds name only), `:820` (inverse naming), `query/entry/schema.rs:1231/1713` (relation aggregates) | custom-object derivation is not in the lane files |

## What the lane did

- No `.rs` edits (every row needs a non-owned file).
- Captured two-sided core `/graphql` introspection for the 13 lane-attributed enum fields + `Probe`.
- Recorded the single-arm graphql.rs fix and the runner round-trip requirement for the owner.
