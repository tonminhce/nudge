#!/bin/sh
# Read-only: the person table's actual columns in the reference parity workspace, then the row itself.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
SCHEMA=workspace_17jjf9u2w16ju9hkk0noxopgi
# shellcheck source=/dev/null
. "$REPO/rust/tools/pg-shared.sh"

echo "== columns =="
nudge_psql twenty_ref -At -c \
  "select column_name from information_schema.columns where table_schema='$SCHEMA' and table_name='person' order by ordinal_position" \
  | tr '\n' ' '
echo
echo "== row =="
nudge_psql twenty_ref -At -c \
  "select row_to_array(t) from (select * from \"$SCHEMA\".person where \"deletedAt\" is null limit 1) t" 2>/dev/null \
  || nudge_psql twenty_ref -At -c \
  "select id from \"$SCHEMA\".person where \"deletedAt\" is null limit 1"
