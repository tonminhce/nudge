#!/bin/sh
# Read-only census of the reference database: it lists the parity workspace's people rows so a
# record-detail capture can name a real row and a real record id. Nothing here writes.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
# shellcheck source=/dev/null
. "$REPO/rust/tools/pg-shared.sh"

nudge_psql twenty_ref -At -c "select nspname from pg_namespace where nspname like 'workspace_%' order by 1" \
  | while read -r schema; do
      count=$(nudge_psql twenty_ref -At -c "select count(*) from \"$schema\".person where \"deletedAt\" is null" 2>/dev/null || echo err)
      echo "schema=$schema people=$count"
    done
