#!/bin/sh
# Seed THIS lane's parity workspace with enough person rows that the record grid renders a body, then stamp
# the environment so a later reader can tell a data change from an environment event.
#
# It writes to `nudge_ui_parity` (this lane's writable database per AGENTS.md) and only into the schema whose
# person table is empty — the ledger instrument's pinned schema `workspace_90huxmbondqjbmook04069xw7` is left
# untouched, so the next `measure-batch-ledger.sh` run sees the fixture it seeded.
#
#   sh rust/parity/frontui/drag-handle/seed-port-rows.sh [n]
set -u
N=${1:-4}
export PATH="/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
DB=nudge_ui_parity
URL=postgres://postgres:postgres@127.0.0.1:5432/$DB
PINNED=workspace_90huxmbondqjbmook04069xw7

fp=$(psql "$URL" -tAqc "select split_part(\"privateKey\", ':', 3) from core.\"signingKey\" limit 1" | tr -d '[:space:]')
echo "STAMP utc=$(date -u +%H:%M:%S) signing_fp=$fp ws=$(psql "$URL" -tAc 'select count(*) from core.workspace' | tr -d ' ')"
psql "$URL" -tAF'|' -c "select table_schema, (select count(*) from information_schema.columns c where c.table_schema=t.table_schema and c.table_name='person') cols from information_schema.tables t where table_name='person' and table_schema like 'workspace_%' order by 1" | sed 's/^/SCHEMA: /'

target=""
for s in $(psql "$URL" -tAc "select table_schema from information_schema.tables where table_name='person' and table_schema like 'workspace_%' order by 1"); do
  c=$(psql "$URL" -tAc "select count(*) from \"$s\".person")
  echo "PERSONS $s=$c"
  [ "$s" = "$PINNED" ] && continue
  [ "$c" = "0" ] && target=$s
done
[ -n "$target" ] || { echo "TARGET=none (no unpinned empty person table)"; exit 0; }
echo "TARGET=$target"

i=0
while [ "$i" -lt "$N" ]; do
  i=$((i + 1))
  psql "$URL" -qc "insert into \"$target\".person (id, \"createdAt\", \"updatedAt\", \"nameFirstName\", \"nameLastName\", position)
    values (gen_random_uuid(), now() - interval '$i minutes', now() - interval '$i minutes', 'Probe', 'Row_' || $i::text, $i)" >/dev/null \
    && echo "INSERT row=$i rc=0" || echo "INSERT row=$i rc=1"
done

fp2=$(psql "$URL" -tAqc "select split_part(\"privateKey\", ':', 3) from core.\"signingKey\" limit 1" | tr -d '[:space:]')
echo "STAMP utc=$(date -u +%H:%M:%S) signing_fp=$fp2 same_as_before=$([ "$fp" = "$fp2" ] && echo YES || echo NO)"
psql "$URL" -tAF'|' -c "select 'persons', count(*) from \"$target\".person" | sed 's/^/AFTER: /'
echo "SEED_DONE target=$target"
