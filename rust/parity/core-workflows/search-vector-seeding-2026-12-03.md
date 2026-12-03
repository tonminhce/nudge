# #160 — custom-object `searchVector` seeding (2026-12-03)

Tracker row: a custom object created through the port's `/metadata` `createOneObject` gets a
degenerate full-text surface — the generated column folds to `NULL::text` and no
`core."searchFieldMetadata"` row is written — while the reference object of the same shape
indexes its label field.

## Measured before-state

Port (`nudge_ui_parity` on 127.0.0.1:5444, parity workspace
`workspace_2190d9uoeg8tjf8kgv258ik1y`, object `probe`):

    _probe.searchVector = to_tsvector('simple'::regconfig, NULL::text)
    core."searchFieldMetadata" rows for this object = 0
      (isSearchable = t, labelIdentifierFieldMetadataId = b9707012-6537-4c20-a7be-0c9979657fd5)
    indexes on _probe: _probe_pkey, IDX_ACCESS_GROUP_IDS_…, IDX_PRIVATE_RECORD_…

Reference (`twenty_ref`, container `infra-db-1`, read-only SELECTs, parity workspace
`workspace_17jjf9u2w16ju9hkk0noxopgi`, same `probe` object):

    _probe.searchVector = to_tsvector('simple'::regconfig,
                                      COALESCE(unaccent_immutable(name), ''::text))
    core."searchFieldMetadata": universalIdentifier 27b2120d-98b3-5389-96df-43e413e8e2e6
      id dfc2af7d-bdeb-42b3-bda2-77688acb4c28, position 0, isSystemSideEffect t
      object 2dc3a119-45b4-48a9-ae67-f0ce1974ab67 (id bbf1f80d-8042-4328-a986-8454ac75f6ee)
      field  ecc9a361-c142-514f-b722-3630127c8ad3 (id 2f63765e-c143-4402-a440-c64d45f577ea)
      tsVector field id 0781a911-0728-4f7f-b80e-d839b8c941f7
      application a9a498ba-1890-4c8f-9899-fcbd305fe99d
    index: IDX_dc40dda0466bb954260f5380eba USING gin ("searchVector")

## The upstream rule being ported

`twenty-v2.61.0/packages/twenty-server/src/engine/metadata-modules/metadata-side-effect/handlers/object-metadata/services/object-search-vector-on-create-side-effect-handler.service.ts`
is the object-create side effect that provisions the whole search surface in one place:

- `:36-61` — the `searchVector` system field and the GIN index backing it (the index itself
  comes from `…/object-metadata/utils/build-search-vector-gin-index-for-custom-object.util.ts:23-34`,
  `indexType: IndexType.GIN` on the searchVector field).
- `:95-131` — the guards for the `searchFieldMetadata` row, in order: `isSearchable !== true`
  → skip; label identifier undefined → skip; label identifier equals the derived `id` field
  identifier (`:106-118`) → skip; label field type failing `isSearchableFieldType`
  (`:120-131`) → skip.
- `:133-143` — build the row with `position: 0`.
- `packages/twenty-server/src/engine/metadata-modules/flat-search-field-metadata/utils/build-flat-search-field-metadata-for-field.util.ts:18-42`
  — the row body: `isSystemSideEffect: true`, the application / object / field / tsVector
  universal identifiers, and the derived `universalIdentifier`.
- `packages/twenty-shared/src/application/deterministic-identifier/get-search-field-universal-identifier.util.ts:4-15`
  — the identifier recipe: `computeDeterministicUuid(entityNamespace: 'searchFieldMetadata',
  value: fieldMetadataUniversalIdentifier, applicationUniversalIdentifier)`. The comment at
  `:3` states why: a search field is 1:1 with the field it makes searchable, so it is keyed by
  that field, not by the object.

Because `computeDeterministicUuid`
(`packages/twenty-shared/src/application/deterministic-identifier/compute-deterministic-uuid.util.ts`)
hashes `${entityNamespace}:${value}` into the application uuid namespace, the port reproduces
the reference value exactly. Verified against the live reference row above:

    uuid5("a9a498ba-1890-4c8f-9899-fcbd305fe99d",
          "searchFieldMetadata:ecc9a361-c142-514f-b722-3630127c8ad3")
      = 27b2120d-98b3-5389-96df-43e413e8e2e6

That triple is pinned as a literal in
`a_created_custom_object_seeds_one_search_field_row_for_its_label_identifier`'s sibling test
`the_search_field_identifier_reproduces_the_reference_pair`
(`rust/crates/server/src/metadata/api/service.rs:3227`).

## What the port does now

One rule at the seeding site, no per-object special case, `standard_objects/definitions.rs`
untouched. `normalize_create_action_entities`
(`metadata/api/service.rs:2333`, new call at `:2354`) now runs
`seed_reserved_system_fields` → `seed_search_field_metadata` → `fold_fields_into_object_creates`:

- `SEARCH_FIELD_METADATA_NAMESPACE` (`:61`) and `search_field_universal_identifier`
  (`:348-358`) mirror the upstream recipe through the port's existing
  `compute_deterministic_uuid` (`metadata/api/input.rs:6`).
- `batch_field_types` (`:2556`) collects `(objectUid, fieldUid, type)` for every field in the
  batch — both the fields already folded into an object create and standalone field creates —
  because a create batch can carry the label field either way.
- `seed_search_field_metadata` (`:2592`) applies the upstream guards in the upstream order for
  each `ObjectMetadata` create, additionally requires that the object's own `searchVector`
  field identifier is present in the batch (the field the row must point at), dedupes against
  `searchFieldMetadata` creates already in the batch by identifier, and appends:
  1. a `SearchFieldMetadata` create with `position: 0`, `isSystemSideEffect: true`, the
     deterministic identifier, and the object's `searchVector` field as
     `tsVectorFieldMetadataUniversalIdentifier`;
  2. a `FieldMetadata` update on that `searchVector` field with `rebuildSearchVector: true`.

The second action is what makes the column expression change. The port computes the TsVector
generated-column expression when the field is created (`workspace_migrations/runner.rs:1315-1325`
and `:1642-1652`) from the rows already in `core."searchFieldMetadata"`
(`search_vector_expression`, `runner.rs:746`), and `apply_search_field_create`
(`runner.rs:2901+`) only inserts — it never rewrites the column. The rebuild hook
(`runner.rs:1940-1970`) is gated on `update.rebuild_search_vector == Some(true)` together with
`existing.field_type == TsVector`, and drops/re-adds the STORED column, which is the port's own
existing mechanism (the same one `deleteOneField` uses). Reordering the search create ahead of
the object create is not available: `build_preallocated_ids` ignores `None` ids, so the row's
object/field lookups would miss.

Order is already correct for the runner: `metadata/order.rs:457-475` and `:645-681` put search
field actions before index creates in the schema block, and
`search_field_actions_run_first_and_index_creates_run_last_of_schema_block` plus
`the_seed_migration_orders_search_fields_first_and_indexes_last` still pass.

`tsvector::is_searchable_field_type` (`workspace_migrations/tsvector.rs:1-42`,
`SEARCHABLE_FIELD_TYPES = [Text, FullName, Emails, Address, Links, Phones, RichText, Uuid]`)
takes the DDL enum, so the flat type is bridged with `runner::ddl_field_type`
(`workspace_migrations/runner.rs:779`) before the check.

## Tests

`metadata/api/service.rs`:

- `the_search_field_identifier_reproduces_the_reference_pair` (`:3227`) — golden triple from the
  live reference row.
- `a_created_custom_object_seeds_one_search_field_row_for_its_label_identifier` (`:3239`) —
  exactly one search create, right object/field/tsVector identifiers, `position == 0.0`,
  `is_system_side_effect`, identifier equals the helper output, exactly one rebuild update.
- `an_object_labelled_by_its_id_field_seeds_no_search_field_row` (`:3327`) — the `:106-118` skip.
- `a_created_custom_object_indexes_its_name_field_into_the_search_vector` (`:6153`, db test) —
  creates a scratch object via `createOneObject`, joins `core."objectMetadata"` →
  `core."searchFieldMetadata"` and asserts one row at position 0 owned by the object's
  `searchVector` field with the deterministic identifier, then reads
  `information_schema.columns.generation_expression` for `_barge."searchVector"` and asserts it
  contains `unaccent_immutable` and does **not** contain `NULL::text`, then deletes the object
  with the port's own `deleteOneObject` and asserts the row count returns to 0.

`delete_field_cascades_options_index_and_search_vector` needed a fixture change, not an
assertion change: its helper `seed_search_vector_fixture` (`:6490`) used to hand-seed the label
field's row at position 0, which the create path now owns, so the manual insert collided with
the port's own row
(`23505 duplicate key … IDX_SEARCH_FIELD_METADATA_FIELD_OBJECT_UNIQUE`). The helper now seeds
only the second (`title`, position 1) row and the test's asserts are byte-identical, so the
cascade test additionally exercises the port-seeded row surviving a sibling field deletion.

Non-vacuity: with the `seed_search_field_metadata(actions);` call removed, the db test fails at
`metadata/api/service.rs:6206` (`RED_FLIP_RC=101`); restoring the file produced the same md5 it
started with (`f44293e7efa6e113156702e56db892b5`) and the test passed again (`RESTORE_RC=0`).

## Legs

| leg | command | marker |
| --- | --- | --- |
| fmt | `cargo fmt --all --check` | `FMT_RC=0` |
| unit | `cargo test -j 2 -p nudge-server --lib search_field` | `UNIT_RC=0` (7 passed) |
| db test | `cargo test -j 2 -p nudge-server --lib metadata::api::service::db_tests::a_created_custom_object_indexes_its_name_field_into_the_search_vector` | `DBTEST_RC=0` |
| cascade | `… --lib delete_field_cascades_options_index_and_search_vector` | `CASCADE_RC=0` |
| metadata suite | `cargo test -j 2 -p nudge-server --lib metadata::api` | `META_RC=0` (294 passed, 0 failed) |
| clippy | `cargo clippy -j 2 -p nudge-server --lib` | `CLIPPY_RC=0`, 0 warnings |
| non-vacuity | same db test with the seeding call deleted | `RED_FLIP_RC=101` |

Log: `/tmp/cw-160-legs2.log` (markers echoed into the file). `CARGO_TARGET_DIR=/tmp/nudge-target-core-workflows`,
`NUDGE_TEST_DATABASE_URL` → fresh `nudge_cw_fresh` on 127.0.0.1:5444,
`TEST_REDIS_URL=redis://127.0.0.1:6379/12`, `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/13`.

## Open rows handed back

1. **The GIN index half of the same side effect is still missing.** The reference's custom
   table carries `IDX_dc40dda0466bb954260f5380eba USING gin ("searchVector")`; the port's
   `_probe` has no searchVector index, and the `/metadata` create path emits no `MetadataName::Index`
   action for custom objects (only `standard_objects.rs:621` `index_create_action` emits those,
   for the standard seed). Upstream builds it in the same handler at
   `…/object-search-vector-on-create-side-effect-handler.service.ts:44-61` via
   `build-search-vector-gin-index-for-custom-object.util.ts:23-34`. The natural landing spot is
   the same `seed_search_field_metadata` in `metadata/api/service.rs:2592`, next to the row it
   accompanies; it was left out of this commit because it changes DDL for every custom object and
   needs its own index-count evidence on both sides.
2. **Every created custom object now emits one extra metadata outbox event.** Each action in a
   migration batch becomes an event
   (`crates/server/src/events/outbox.rs:291 metadata_batches_from_actions`), so the
   `rebuildSearchVector` update also publishes a `fieldMetadata:updated` for the `searchVector`
   field. Worth confirming against the reference's own side-effect event set before a
   subscription-parity claim.
3. **Re-seeding on a label change is not ported.** Upstream recomputes the row when
   `labelIdentifier` moves
   (`…/compute-search-field-metadata-to-create-on-label-identifier-update.util.ts`), so an object
   relabelled after creation still needs the update path; this commit covers creation only.
   Multi-row search fields (`company`, `person`, `note` in the reference fold several columns)
   come from the standard-object seed
   (`crates/server/src/standard_objects.rs:591-619` + `standard_objects/definitions.rs`), which is
   outside this lane's ownership.
4. **Objects labelled by their `id` field stay degenerate on the custom path**, matching upstream
   `:106-118`. The reference's `COALESCE((id)::text, ''::text)` expressions
   (`calendarEventTarget`, `messageListMember`, `noteTarget`) come from the standard seed, not
   from this handler — measured in the reference with
   `select o."nameSingular", f.name, sf.position, sf."isSystemSideEffect" from core."searchFieldMetadata" sf …`.
