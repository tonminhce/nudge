#!/bin/sh
# Read-only census that settles the created-by contract question: does the reference's parity workspace
# (the schema named by creds.origin) carry ANY non-blank createdByName? If it does, the "name alone, no
# leading dash" leg is measurable; if it does not, that leg stays derived and no pin may assert it.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
# shellcheck source=/dev/null
. "$REPO/rust/tools/pg-shared.sh"

for schema in workspace_17jjf9u2w16ju9hkk0noxopgi workspace_bs1q9gshl7viwnh7q29z7gi5q; do
  echo "== $schema =="
  for table in person company task note opportunity; do
    nudge_psql twenty_ref -At -c "
      select '$table'
             || ' rows=' || count(*)
             || ' name_null=' || count(*) filter (where \"createdByName\" is null)
             || ' name_len1=' || count(*) filter (where coalesce(length(\"createdByName\"),0) = 1)
             || ' name_blank=' || count(*) filter (where coalesce(btrim(\"createdByName\"),'') = '')
             || ' name_nonblank=' || count(*) filter (where coalesce(btrim(\"createdByName\"),'') <> '')
             || ' src=' || coalesce(string_agg(distinct \"createdBySource\"::text, ','), '-')
      from \"$schema\".$table" 2>/dev/null || echo "$table absent"
  done
  nudge_psql twenty_ref -At -c "
    select '  distinct names: ' || coalesce(string_agg(distinct '[' || coalesce(\"createdByName\",'~') || ']', ' '), '(none)')
    from (select \"createdByName\" from \"$schema\".person union all
          select \"createdByName\" from \"$schema\".company) x" 2>/dev/null || true
done
