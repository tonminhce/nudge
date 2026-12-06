#!/bin/sh
# Row census around a mutation probe on the READ-ONLY reference. Twenty 2.61 keeps login tokens in
# Redis, not a core table, so the writable surfaces a successful impersonate could touch are the
# membership row and the user row: count both plus their max(updatedAt), before and after.
#
# The connection string is derived from pg-shared.sh's own base URL rather than retyped, and the target
# database is the reference's, which this repo declares read-only: nothing here but SELECT runs against it.
set -u
export PATH="/opt/homebrew/bin:$PATH"
command -v psql >/dev/null || { echo "PSQL_ABSENT"; exit 3; }
. rust/tools/pg-shared.sh
URL="${nudge_pg_base_url%/postgres}/twenty_ref"
Q='select
 (select count(*) from core."user") as users,
 (select coalesce(max("updatedAt")::text,'"'"'none'"'"') from core."user") as user_updated,
 (select count(*) from core."userWorkspace") as uws,
 (select coalesce(max("updatedAt")::text,'"'"'none'"'"') from core."userWorkspace") as uws_updated,
 (select count(*) from core."workspace") as workspaces,
 (select count(*) from core."appToken") as app_tokens;'
echo "CENSUS_TARGET_DB=$(printf %s "$URL" | sed -E 's|.*/||') (read-only, SELECT only)"
echo "CENSUS_BEFORE=[$(psql "$URL" -tA -c "$Q" 2>&1)]"
python3 /tmp/mc-ref-impersonate.py 2>&1
echo "PROBE_RC=$?"
echo "CENSUS_AFTER=[$(psql "$URL" -tA -c "$Q" 2>&1)]"
