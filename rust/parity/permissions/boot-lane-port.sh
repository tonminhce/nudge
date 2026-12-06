#!/bin/sh
# Boot this lane's own port server against the shared parity database on the lane's own port.
# Never :3040 (the gate mutex) and never the gate's nudge_workspace_test.
set -eu
LANE_PORT="${1:-3112}"
BIN="${PR_BIN:-/tmp/nudge-target-permissions-parity/debug/nudge-server}"
DB="${PR_DB:-nudge_ui_parity}"
[ -x "$BIN" ] || { echo "NO_BIN=$BIN"; exit 3; }
command -v psql >/dev/null 2>&1 || PATH="$PATH:/opt/homebrew/bin"
. "$(cd "$(dirname "$0")/../.." && pwd)/tools/pg-shared.sh"
PG="$(nudge_pg_url "$DB")" || { echo "PG_PROBE_FAILED"; exit 3; }
REDIS="$(nudge_redis_url_live)" || { echo "REDIS_PROBE_FAILED"; exit 3; }
SECRET_ENV="$(nudge_app_secret_env "$PG" || true)"
APP_SECRET_VALUE=""
if [ -n "$SECRET_ENV" ]; then
  APP_SECRET_VALUE="$(nudge_env_value "$SECRET_ENV" APP_SECRET)"
fi
[ -n "$APP_SECRET_VALUE" ] || { echo "ENV_APP_SECRET_MISMATCH=no secret signed $DB"; exit 3; }
export PG_DATABASE_URL="$PG" REDIS_URL="$REDIS" APP_SECRET="$APP_SECRET_VALUE"
export NODE_PORT="$LANE_PORT" SERVER_URL="http://127.0.0.1:$LANE_PORT" FRONTEND_URL="http://127.0.0.1:$LANE_PORT"
export SKIP_MIGRATIONS="${PR_SKIP_MIGRATIONS:-true}"
echo "BOOT port=$LANE_PORT db=$DB redis=$REDIS secret=len:${#APP_SECRET_VALUE}"
exec "$BIN"
