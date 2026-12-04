# #160 residual 1 — the searchVector GIN index is seeded on custom object create (2026-12-04)

Lane `meta-converge`, branch `feature/meta-converge-2` at `8ceb2f49`, sole owner `metadata/api/**`.
Premise and the two-sided measurement of the gap live in
`rust/parity/meta-converge/search-vector-residuals-160-2026-12-03.md`: the reference gains exactly one
`searchVector` GIN index per custom searchable object (`probe` in the parity workspace,
`IDX_dc40dda0466bb954260f5380eba`), while the port's create path emitted no `MetadataName::Index`
action at all. That doc named the landing spot and the closure condition:

> one `MetadataName::Index` push at `service.rs:2729` + an index-count assertion

## What landed

All of it is in `rust/crates/server/src/metadata/api/service.rs` (+311 lines, the only file this change
touches):

| site | what it is |
| --- | --- |
| `:63` | `pub const INDEX_NAMESPACE: &str = "index";` — the namespace upstream passes to `computeDeterministicUuid` |
| `:361` | `index_universal_identifier(app_uid, object_uid, name)` → `compute_deterministic_uuid(INDEX_NAMESPACE, "{object_uid}:{name}", app_uid)` |
| `:1099` | `build_search_vector_gin_index(object, search_vector_field_identifier)` → a `UniversalFlatIndexMetadata` with `index_type: IndexType::Gin`, `is_unique: false`, `is_system_side_effect: true`, one `order: 0` field entry |
| `:2675` | `seed_search_field_metadata` — the create-side seeder, now three pushes instead of two |
| `:2697` | `seeded_gin_indexes: HashSet<String>` so one object cannot emit two identical index creates |
| `:2793`-`:2805` | the push itself, after the `rebuild_search_vector` update |
| `:3335` | `the_search_vector_index_name_reproduces_the_reference_pair` |
| `:3361` | `the_search_vector_index_identifier_is_keyed_by_object_and_generated_name` |
| `:3386` | `a_created_custom_object_seeds_one_gin_index_over_its_search_vector_field` (shape of the seeded action) |
| `:3471` | `an_object_labelled_by_its_id_field_seeds_no_search_vector_index` |
| `:6544` | the extended db leg: `core."indexMetadata"` census `:6655`-`:6667` ("exactly one indexMetadata row"), name `:6678`, `index_type` `:6682`, `pg_indexes.indexdef` contains `USING gin` `:6693`/`:6707`, `remaining_indexes == 0` after `deleteOneObject` `:6743`-`:6753` |

## Why the name comes from `nameSingular`, not `targetTableName`

`build_unique_backing_index` derives its index name from the object's table name, but upstream's
`generate-deterministic-index-name.ts` hashes `computeTableName(nameSingular, isCustom)` — the
*derived* name, before any custom `targetTableName` override — over `nameSingular` plus the app
identifier. So the builder calls the existing
`generate_object_deterministic_index_name(&object.name_singular, &object.application_universal_identifier,
&["searchVector"], false, None)`. That choice is measured, not argued: three golden vectors reproduce,
including the reference's own captured name for a custom `_probe` object (`IDX_dc40dda0466bb954260f5380eba`),
which only comes out if the digest input is the derived table name and the column list is
`searchVector`.

## What needed no change

The consumer side already existed on main, which is why the change is one push rather than a subsystem:
the runner dispatches the index create to `apply_index_create` (`workspace_migrations/runner.rs:490`,
body `:2407`), `index_definition(index_column_names)` resolves the column from the `indexFieldMetadata`
row, the DDL writer emits `USING gin`, and `index_is_deferrable` (`runner.rs:2305-2310`) requires
`index_type == IndexType::Btree`, so a GIN index is never made deferrable.
`ACTION_EMISSION_ORDER` (`metadata/order.rs`) puts the `Index` create bucket after the
`SearchFieldMetadata` buckets, so the `searchVector` field identifier exists by the time the index row
is read. Two interactions were checked rather than assumed: the cap in
`createOneIndex` (`handlers.rs:1218-1225`) counts only `!is_system_side_effect`, and the seeded index
carries `is_system_side_effect: true`, so it consumes no user slot; and
`delete_field_cascades_options_index_and_search_vector` is field-scoped
(`index_names_for_field(title_id)` at `service.rs:6871`), so it never counted the object-wide index set
that this change grows.

## Instruments

`flip-160-search-vector-gin.sh` + `corrupt.py` (five anchors, each asserting `PATTERN_HITS=1`), filter
`search_vector` → 8 tests. Raw markers, per-leg rc table, and the reading notes are in
`FLIP-MARKERS.txt` beside this file. Summary of what the log printed: `PRE_GREEN_RC=0`, five legs
`FLIP_RED_RC=101` with `RED_LEG_COMPILE_ERRORS=0` and a real `test result: FAILED.` line,
`RESTORED_DIFF_LINES[f1..f5]=0`, `FINAL_GREEN_RC=0`, `FMT_CHECK_RC=0`, `CLIPPY_RC=0` with 0 warning
lines, `FLIP_DONE=2026-12-04T03:47:28Z`. Module legs in `/tmp/mc160-legs.log`: `cargo test --lib
metadata::api` 358 passed / 0 failed, crate clippy rc 0.

## Still open in #160

- **Residual 1's reference-side uid.** The port's digest is pinned against upstream
  `get-index-universal-identifier.util.ts` + `compute-deterministic-uuid.util.ts` and the pin goes red
  when either input changes, but the reference's actual `indexMetadata.universalIdentifier` for the
  captured `probe` object was never read: `:3001` probes `http 000` / `curl rc 7` with no listener and
  the docker socket `rc 28`. Until that port is back, no sentence in this file may be read as a
  two-sided uid match. The index *name* is two-sided (captured read-only in
  `rust/parity/core-workflows/search-vector-seeding-2026-12-03.md`).
- **Residual 2** (one extra `fieldMetadata:updated` outbox event per custom create): still needs a
  reference event-set capture, which requires creating an object on the reference — out of bounds.
  This change adds a third action to the same batch, so the port side of that row grows by one
  `indexMetadata:created` event too; neither half is captured.
- **Residual 3** (re-seed when `labelIdentifierFieldMetadataId` moves): untouched — the seeder is still
  called from the create normaliser only and skips non-`Create` actions.
- Standard-app path: `standard_objects/definitions.rs` owns the 10-object standard GIN set and is not
  this lane's file; the seed set was measured identical to the reference (`STANDARD_GIN_SETS_IDENTICAL=1`)
  and is deliberately not touched here.
