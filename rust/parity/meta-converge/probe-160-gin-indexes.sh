#!/usr/bin/env bash
# Read-only reference-DB measurement for the #160 search-vector GIN residual.
set -uo pipefail
WS_REF="${WS_REF:-064c2b5d-f091-4e39-9d60-6da646dffc15}"
WS_PARITY="${WS_PARITY:-146e25fe-b7ca-4e0d-8e59-2c51e63d27e2}"
DB="${DB:-twenty_ref}"

gin_sql() {
  cat <<SQL
select fm."universalIdentifier", o."nameSingular"
from core."indexMetadata" im
join core."indexFieldMetadata" ifm on ifm."indexMetadataId" = im.id
join core."fieldMetadata" fm on fm.id = ifm."fieldMetadataId"
join core."objectMetadata" o on o.id = im."objectMetadataId"
where im."indexType" = 'GIN' and fm.name = 'searchVector' and im."workspaceId" = '$1'
order by 2;
SQL
}

search_sql() {
  cat <<SQL
select count(distinct "objectMetadataId") from core."searchFieldMetadata" where "workspaceId" = '$1';
SQL
}

per_workspace() {
  cat <<SQL
select im."workspaceId", count(*) from core."indexMetadata" im
join core."indexFieldMetadata" ifm on ifm."indexMetadataId" = im.id
join core."fieldMetadata" fm on fm.id = ifm."fieldMetadataId"
where im."indexType" = 'GIN' and fm.name = 'searchVector'
group by 1 order by 2 desc limit 5;
SQL
}

echo "## reference container infra-db-1 / database $DB"
echo "# searchable objects in clean workspace $WS_REF"
docker exec infra-db-1 psql -U postgres -d "$DB" -tAc "$(search_sql "$WS_REF")"
echo "# searchable objects in parity workspace $WS_PARITY"
docker exec infra-db-1 psql -U postgres -d "$DB" -tAc "$(search_sql "$WS_PARITY")"
echo "# GIN indexes on searchVector, clean workspace"
docker exec infra-db-1 psql -U postgres -d "$DB" -tAc "$(gin_sql "$WS_REF")"
echo "# GIN indexes on searchVector, parity workspace"
docker exec infra-db-1 psql -U postgres -d "$DB" -tAc "$(gin_sql "$WS_PARITY")"
echo "# per-workspace GIN counts (top 5)"
docker exec infra-db-1 psql -U postgres -d "$DB" -tAc "$(per_workspace)"

echo
echo "## port seed definitions (static count, this checkout)"
cd "$(dirname "$0")/../../.." || exit 1
DEFS="rust/crates/server/src/standard_objects/definitions.rs"
echo "gin_index_defs=$(grep -c 'index_type: \"GIN\"' "$DEFS")"
echo "search_field_defs=$(grep -c 'StandardSearchFieldDefinition {' "$DEFS")"
echo "distinct_objects_with_search_rows=$(grep -A 10 'StandardSearchFieldDefinition {' "$DEFS" | grep -o 'object_universal_identifier: "[0-9a-f-]*"' | sort -u | wc -l | tr -d ' ')"
echo "gin_tsvector_uids:"
grep -A 3 'index_type: "GIN"' "$DEFS" | grep -o 'COLUMNS_IDX_[0-9A-F]*' | sort -u | while read -r c; do
  grep -A 6 "$c:" "$DEFS" | grep -o 'field_universal_identifier: "[0-9a-f-]*"' | head -1 | cut -d'"' -f2
done

echo
echo "## port /metadata custom-object create path"
grep -n "MetadataName::Index" rust/crates/server/src/metadata/api/service.rs | head -5
echo "seed_call=$(grep -n 'seed_search_field_metadata(actions);' rust/crates/server/src/metadata/api/service.rs | head -1)"
echo "seed_fn=$(grep -n 'fn seed_search_field_metadata' rust/crates/server/src/metadata/api/service.rs | head -1)"
echo "seed_pushes=$(grep -c 'seeds.push' rust/crates/server/src/metadata/api/service.rs)"
echo "outbox_builder=$(grep -n 'pub fn metadata_batches_from_actions' rust/crates/server/src/events/outbox.rs | head -1)"
echo "rebuild_hook=$(grep -n 'update.rebuild_search_vector == Some(true)' rust/crates/server/src/workspace_migrations/runner.rs | head -1)"

echo
echo "## set comparison: reference clean workspace vs port standard seed"
docker exec infra-db-1 psql -U postgres -d "$DB" -tAc "$(gin_sql "$WS_REF")" | cut -d'|' -f1 | sort > /tmp/mc-160-ref-gin-uids.txt
grep -A 3 'index_type: "GIN"' "$DEFS" | grep -o 'COLUMNS_IDX_[0-9A-F]*' | sort -u | while read -r c; do
  grep -A 6 "$c:" "$DEFS" | grep -o 'field_universal_identifier: "[0-9a-f-]*"' | head -1 | cut -d'"' -f2
done | sort > /tmp/mc-160-port-gin-uids.txt
echo "ref_count=$(wc -l < /tmp/mc-160-ref-gin-uids.txt | tr -d ' ') port_count=$(wc -l < /tmp/mc-160-port-gin-uids.txt | tr -d ' ')"
if diff /tmp/mc-160-ref-gin-uids.txt /tmp/mc-160-port-gin-uids.txt > /tmp/mc-160-gin-diff.txt; then
  echo "STANDARD_GIN_SETS_IDENTICAL=1"
else
  echo "STANDARD_GIN_SETS_DIFFER:"
  cat /tmp/mc-160-gin-diff.txt
fi

