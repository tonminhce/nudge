# Tracker #183 — connection-aggregate-family over `targetProbe` (2026-12-03)

## Symptom

`rust/tools/api-surface-diff.py` reported a 50-row `core/dto/connection-aggregate-family`
divergence (`kind: dto-field-missing`) on `main` (`64359551`). The five reference aggregates
`countEmpty` / `countNotEmpty` / `countUniqueValues` / `percentageEmpty` / `percentageNotEmpty`
were absent on the port for the inverse `TargetProbe` morph connections of five standard objects
(`Attachment`, `NoteTarget`, `TaskTarget`, `TimelineActivity`, `AgentChatThreadTarget`) plus their
five `GroupBy` twins — 10 objects × 5 aggregates = 50 rows.

Measured before artifact: `api-surface-diff-2026-12-03-relation-aggs-before.json` (160 rows,
`byFamily["core/dto/connection-aggregate-family"] = 50`).
Measured after artifact: `api-surface-diff-2026-12-03-relation-aggs-after.json` (110 rows,
`byFamily` has no aggregate-family key). Identity diff by `surface|kind|case`: 50 rows removed,
0 added.

## Real root cause (NOT a schema.rs defect)

The port's aggregate renderer `group_by_aggregate_output_fields`
(`rust/crates/server/src/query/entry/schema.rs:1225`) deliberately skips
`CoreRelationFieldKind::RelationColumn` and `CoreRelationFieldKind::MorphHead`. That matches the
reference: a plain relation column (`accountOwner`, `company`) carries no aggregate family, only a
morph relation child does.

The divergence lived in the parity **fixture**, not the product code. The seeded inverse link
`targetProbe` was created through the port's own metadata API as a plain `RELATION`:

```text
mutation { createOneField(input: { field: { type: RELATION, name: "targetProbe", ...
  relationCreationPayload: { targetObjectMetadataId: <probe>, type: "MANY_TO_ONE", ... } } }) { ... } }
```

The reference synthesizes `targetProbe` as the inverse of `probe`'s own `ONE_TO_MANY` relation to
the standard object, so it is a **morph child** sharing that object's polymorphic `target` head
(`type = MORPH_RELATION`, `morphId = <the object's own target head universalIdentifier>`). With the
plain `RELATION`, the port classifies it as `RelationColumn` and correctly emits no aggregates —
so the differ scored a fixture-shape mismatch as a product divergence.

Live proof on the port's own DB (workspace `225e7928-607e-438c-b6c2-950a7b675206`),
`core.fieldMetadata` baseline:

```text
noteTarget | targetProbe | RELATION | morphId = NULL | relationTarget = <probe>
noteTarget | target      | MORPH_RELATION | universalIdentifier = 20202020-f635-… = morphId  (head)
```

## Fix

`rust/tools/seed-parity-fixture.py`: after the idempotent `createOneField`, `targetProbe` is
promoted to the morph child shape the reference stores — `type = 'MORPH_RELATION'`,
`morphId = <that object's target head universalIdentifier>` — with a correlated `UPDATE` that is a
no-op when the row already carries the head's `morphId`. `core_relation_field_kind` then returns
`MorphChild`, and the family renders. `AttachmentConnection` went 109→114 fields /
100→105 aggregates (+ exactly the 5 `…TargetProbe`, 0 removed, 0 changed) under this flip.

## Residual (NOT in scope here)

The port's `createOneField` for a `RELATION` payload onto a morph-target object does not, by
itself, synthesize the inverse morph child the way Twenty's object-creation pipeline does. Making
the port produce that shape at creation time (rather than the fixture correcting it afterwards)
lives in the metadata create/mutation layer — `metadata/api/collections.rs` /
`metadata/api/handlers.rs` — which another lane owns. This lane did not edit those files; the seed
correction reproduces the reference's stored shape so the read-path parity is measurable. If a
later lane ports the creation side effect, the seed's promote step becomes redundant and should be
removed there, not here.

## Regression pin

`rust/crates/server/src/query/entry/schema.rs` — new test
`a_morph_child_over_a_custom_object_carries_the_target_probe_aggregate_family` and its fixture
`custom_target_morph_fixture_schema`. It asserts that a morph child whose target is a **custom**
object (`targetProbe` → `probe`) is classified `MorphChild` and yields the five `…TargetProbe`
aggregates on both `NoteTargetConnection` and `NoteTargetGroupByConnection` SDL blocks, while a
plain `RELATION` to the same custom object (`probePlain`) stays a `RelationColumn` with no family.
Complements the existing `targetCompany` (standard-target) pin at
`the_relation_classifier_splits_heads_from_children_and_plain_relations`.
