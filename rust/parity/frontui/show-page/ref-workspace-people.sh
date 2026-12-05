#!/bin/sh
# Read-only: which reference workspace actually carries 8 people (the surface earlier captures scanned),
# and its Bob Diaz-equivalent record id. The credential file's origin host names a workspace with a
# single person row, so it is not the one the browser landed on.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
# shellcheck source=/dev/null
. "$REPO/rust/tools/pg-shared.sh"

for schema in $(nudge_psql twenty_ref -At -c "select nspname from pg_namespace where nspname like 'workspace_%' order by 1"); do
  n=$(nudge_psql twenty_ref -At -c "select count(*) from \"$schema\".person where \"deletedAt\" is null" 2>/dev/null || echo 0)
  if [ "$n" -ge 5 ]; then
    names=$(nudge_psql twenty_ref -At -c "select coalesce(string_agg(\"nameFirstName\" || ' ' || \"nameLastName\", ' / '), '-') from (select * from \"$schema\".person where \"deletedAt\" is null limit 4) p" 2>/dev/null || echo err)
    echo "schema=$schema people=$n first4=$names"
  fi
done
