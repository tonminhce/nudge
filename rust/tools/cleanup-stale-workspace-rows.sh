#!/usr/bin/env bash
# Standalone, bounded cleanup for the core.workspace fixture rows that no schema backs any more.
# Deliberately NOT part of drop_workflow_workspace: the row delete there aborted the schema drop
# because 73 of the 74 foreign keys pointing at core.workspace cascade and one sets null into a
# two-hundred-thousand-row table without an index.
#
# Usage:
#   bash rust/tools/cleanup-stale-workspace-rows.sh [database]            # census only, writes nothing
#   bash rust/tools/cleanup-stale-workspace-rows.sh [database] --apply    # delete, one row per transaction
#
# nudge_ui_parity is the ledger instrument's fixture: applying deletes there changes the numbers the
# instrument measures, so the census is the default and --apply is a deliberate act.
set -euo pipefail
export PATH="/opt/homebrew/bin:/opt/homebrew/opt/node@24/bin:/Users/tonminh-mac/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"
command -v psql >/dev/null 2>&1 || { printf 'psql is not on PATH\n' >&2; exit 3; }

WT="/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/workflow-tier"
. "$WT/rust/tools/pg-shared.sh"

db="${1:-$nudge_harness_db}"
mode="${2:-}"
if [ "$mode" != "--apply" ]; then check_only=1; else check_only=0; fi
if [ "$mode" = "--apply" ] && { pgrep -f 'test-workspac[e].sh' >/dev/null 2>&1 || pgrep -f 'gate-batc[h].sh' >/dev/null 2>&1; }; then
  printf 'ABORT: a canonical gate or harness is alive, so no row may be deleted from %s\n' "$db" >&2
  exit 1
fi
if ! nudge_pg_can_connect; then
  printf 'ABORT: no Postgres answers on %s:%s (state: %s)\n' "$nudge_pg_host" "$nudge_pg_port" "$(nudge_pg_state)" >&2
  exit 1
fi
nudge_pg_assert_writable "$db"

url="$(nudge_pg_url "$db")"
census=$(psql "$url" -X -tA -F'|' <<'SQL'
SELECT count(*),
       count(*) FILTER (WHERE w."databaseSchema" IS NULL),
       count(*) FILTER (WHERE w."databaseSchema" IS NOT NULL
         AND NOT EXISTS (SELECT 1 FROM pg_namespace n WHERE n.nspname = w."databaseSchema")),
       count(*) FILTER (WHERE w."databaseSchema" LIKE 'core' OR w."databaseSchema" LIKE 'migration\_%'
         OR w."databaseSchema" LIKE 'workspace\_2%')
FROM core."workspace" w;
SQL
)
printf 'CHECK db=%s rows=%s null_schema=%s orphan_schema=%s protected=%s\n' "$db" \
  "$(printf '%s' "$census" | cut -d'|' -f1)" "$(printf '%s' "$census" | cut -d'|' -f2)" \
  "$(printf '%s' "$census" | cut -d'|' -f3)" "$(printf '%s' "$census" | cut -d'|' -f4)"
if [ "$check_only" = "1" ]; then
  exit 0
fi

psql "$url" -X -q -v ON_ERROR_STOP=1 <<'SQL'
SET lock_timeout = '3s';
DROP TABLE IF EXISTS public.workspace_row_ids_cleanup;
CREATE TABLE public.workspace_row_ids_cleanup (
  id text PRIMARY KEY,
  tried smallint NOT NULL DEFAULT 0
);
INSERT INTO public.workspace_row_ids_cleanup (id)
SELECT w.id::text
FROM core."workspace" w
WHERE NOT EXISTS (
  SELECT 1 FROM pg_namespace n WHERE n.nspname = w."databaseSchema"
)
AND w."databaseSchema" <> 'core'
AND w."databaseSchema" NOT LIKE 'migration\\_%'
AND w."databaseSchema" NOT LIKE 'workspace\\_2%';
SQL

total=$(psql "$url" -X -tA -c 'SELECT count(*) FROM public.workspace_row_ids_cleanup')
printf 'CLEANUP census rows_without_schema=%s\n' "$total"

pass=1
while [ "$pass" -le 4 ]; do
  remaining=$(psql "$url" -X -tA -c 'SELECT count(*) FROM public.workspace_row_ids_cleanup WHERE tried = 0')
  printf 'CLEANUP pass=%s pending=%s\n' "$pass" "$remaining"
  [ "$remaining" = "0" ] && break
  while read -r id; do
    out=$(psql "$url" -X -q -v ON_ERROR_STOP=1 <<SQL 2>&1 || true
SET lock_timeout = '3s';
BEGIN;
DELETE FROM core."workspace" WHERE id = '$id'::uuid RETURNING "databaseSchema";
COMMIT;
SQL
)
    psql "$url" -X -q -c "UPDATE public.workspace_row_ids_cleanup SET tried = tried + 1 WHERE id = '$id'" >/dev/null
    schema=$(printf '%s' "$out" | grep -E '^[a-z0-9_]+$' | head -1 || true)
    if printf '%s' "$out" | grep -qi 'canceling a statement\|lock_timeout\|deadlock'; then
      printf 'CLEANUP slow_id=%s schema=%s deferred_for_a_quiet_window\n' "$id" "$schema"
    elif printf '%s' "$out" | grep -qi 'error'; then
      printf 'CLEANUP error_id=%s msg=%s\n' "$id" "$(printf '%s' "$out" | grep -i error | head -1 | cut -c1-140)"
    else
      printf 'CLEANUP deleted_id=%s schema=%s\n' "$id" "$schema"
    fi
  done < <(psql "$url" -X -tA -c 'SELECT id FROM public.workspace_row_ids_cleanup WHERE tried = 0 ORDER BY id')
  pass=$((pass + 1))
done

before=$(psql "$url" -X -tA -c 'SELECT count(*) FROM core."workspace"')
printf 'CLEANUP done workspace_rows=%s orphan_schema_rows=%s still_blocked=%s\n' \
  "$before" "$total" "$(psql "$url" -X -tA -c 'SELECT count(*) FROM public.workspace_row_ids_cleanup WHERE tried = 0')"
psql "$url" -X -q -c 'DROP TABLE IF EXISTS public.workspace_row_ids_cleanup'
