# #160 — the four search-vector residuals re-measured (2026-12-03)

Original evidence: `rust/parity/core-workflows/search-vector-seeding-2026-12-03.md` (four open rows,
lines 156-187). This file re-measures each one against the tree this lane carries
(`feature/meta-converge-2`, base `1441a87b`) and states which are still open and why.
Probe: `rust/parity/meta-converge/probe-160-gin-indexes.sh`, log
`rust/parity/meta-converge/measures-2026-12-03/mc-160-gin.txt`. The reference queries are read-only
`SELECT`s against `twenty_ref` in container `infra-db-1`; nothing was written on that side.

## What is on the tree

The create-side seeding landed with core-workflows and is on main:

- call site `metadata/api/service.rs:2380` — `seed_search_field_metadata(actions);` inside
  `normalize_create_action_entities`
- body `metadata/api/service.rs:2618-2736`, which pushes exactly two action kinds: a
  `SearchFieldMetadata` create at `:2708` and a `FieldMetadata` update with
  `rebuild_search_vector: Some(true)` at `:2729` (the third `seeds.push` in the file, `:2547`,
  belongs to `seed_reserved_system_fields`)
- pins: `the_search_field_identifier_reproduces_the_reference_pair` (`:3256`),
  `a_created_custom_object_seeds_one_search_field_row_for_its_label_identifier` (`:3268`),
  `an_object_labelled_by_its_id_field_seeds_no_search_field_row` (`:3356`),
  `a_skip_name_field_object_seeds_one_id_row_at_the_label_identifier` (`:3435`),
  db test `a_created_custom_object_indexes_its_name_field_into_the_search_vector` (`:6239`),
  `delete_field_cascades_options_index_and_search_vector` (`:6378`)

## Residual 1 — the GIN index half: still open, and now narrowed to the custom path

Measured on the reference (read-only):

| workspace | objects with `searchFieldMetadata` rows | `GIN` indexes on a `searchVector` field |
|---|---|---|
| `064c2b5d-…` (untouched) | 26 | 10 |
| `146e25fe-…` (parity ws, one custom `probe` object) | 27 | **11** |
| five other workspaces sampled | — | 10 each |

The 10 indexed fields of an untouched reference workspace are exactly the ten `tsVector`
identifiers the port's standard seed marks `index_type: "GIN"` — the probe diff prints
`ref_count=10 port_count=10` / `STANDARD_GIN_SETS_IDENTICAL=1`. So:

- the reference leaves 16 of its 26 searchable standard objects without a searchVector GIN index,
  and the port reproduces that choice exactly — **not a divergence** (an earlier reading of this
  lane assumed the 10-vs-26 gap was port-only; the numbers say otherwise);
- the parity workspace's 11th index is `probe`, the object created through the reference's own
  UI, with `tsVector` field identifier `b16d9bb4-ad0c-51ec-99de-2ead0d41acf7`.

On the port side the create path emits no index action at all: `grep -n "MetadataName::Index"
metadata/api/service.rs` hits only `:257`, `:305` and `:2344`, which are name mapping and
batch-ordering tables, and the only `index_create_action` in the tree is
`standard_objects.rs:621` pushed at `:997` for the standard seed. Net divergence: **one missing
GIN index per custom searchable object**, which is the same count the reference gains (+1 for the
one custom object it has).

Landing spot, named so the next lane does not have to find it: a third push inside
`seed_search_field_metadata` next to `:2729`, a `MetadataName::Index` create with
`index_type: Gin` over the object's own `searchVector` field identifier
(`search_vector_identifier`, computed at `:2676`). Ordering is already correct — the
`ACTION_EMISSION_ORDER` table (`metadata/order.rs:9`) puts the three `SearchFieldMetadata` buckets
at `:11-22` and the `Index` create/update buckets at `:60-61`, i.e. last in the schema block. Not
landed in this lane: it changes the DDL emitted for every custom object create, so it needs its own
index-count assertion on the port DB plus a check that the existing cascade test
(`:6378`) still sees one index per field rather than one per row. No comment on either side is
weakened by leaving it open.

## Residual 2 — one extra metadata outbox event per custom create: still open, port side confirmed, reference side uncapturable

`events/outbox.rs:291` `metadata_batches_from_actions` publishes one event per action in the batch:
the `Create` arm builds `Created { after }`, the `Update` arm (`:303-336`) builds
`Updated { after, before: {}, updatedFields, diff }`. The seeded `rebuildSearchVector` update
(`service.rs:2729-2735`, `update: json!({})`) is in the same batch, so a `createOneObject` publishes
one more `fieldMetadata:updated` for the `searchVector` field than an unseeded batch would.

This row needs the reference's own side-effect event set to close, and that set can only be read by
creating an object on the reference — which this lane's brief forbids (strictly read-only). It stays
**OPEN** with that reason, not with a guess.

## Residual 3 — re-seeding when the label identifier moves: still open

`seed_search_field_metadata` is called from one place, the create normaliser
(`service.rs:2380`), and its loop skips every non-`Create` action (`:2645-2647`).
An `updateOneObjectMetadata` / `updateManyObjectMetadata` that moves
`labelIdentifierFieldMetadataId` therefore leaves the original row pointing at the old field, while
upstream recomputes it
(`…/flat-search-field-metadata/utils/compute-search-field-metadata-to-create-on-label-identifier-update.util.ts`,
named in the original doc at `:174-177`; that upstream-file reference is a code reading, not a
capture made by this lane).

## Residual 4 — id-labelled objects and the standard seed: no divergence left to chase

The custom path skips objects labelled by their derived `id` field (`service.rs:2672`,
`if label_identifier == &id_field_identifier { continue; }`), which matches upstream's guard, and
the behaviour is pinned by `an_object_labelled_by_its_id_field_seeds_no_search_field_row` (`:3356`).
The multi-row search fields come from the standard seed, and the seed is present in full:
35 `StandardSearchFieldDefinition` rows over 26 distinct objects, with positions beyond 0
(`definitions.rs:16043` … `16251` carry `position: 1.0`-`5.0`), and its GIN set is identical to the
reference's (`STANDARD_GIN_SETS_IDENTICAL=1`). The reference's `COALESCE((id)::text, ''::text)`
expressions for `calendarEventTarget` / `messageListMember` / `noteTarget` are seed products, so
they belong to `standard_objects/definitions.rs`, which this lane does not own.

## Verdict

| residual | state on `feature/meta-converge-2` | what would close it |
|---|---|---|
| 1 GIN index for custom objects | OPEN, measured both sides | one `MetadataName::Index` push at `service.rs:2729` + an index-count assertion |
| 2 extra outbox event | OPEN, port side confirmed | a reference event-set capture — needs write access to the reference, which is out of bounds |
| 3 label-change re-seed | OPEN | an update-side seed path (no call site exists today) |
| 4 id-label / standard-seed rows | CLOSED as "no divergence" — measured | nothing; `definitions.rs` ownership noted |
