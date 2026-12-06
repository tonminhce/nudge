#!/usr/bin/env sh
# Boots the lane's own parity server on :3093 and stays in the foreground so a caller can run several
# probes against one live process (the batch runner kills its own server when it exits, which is why a
# separate API-level check got connection-refused). Reuses a live listener instead of stealing the port.
set -eu
ROOT=$(cd "$(dirname "$0")/../../../.." && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server-ui-parity.env}
PORT=${UI_PARITY_PORT:-3093}
DB=nudge_ui_parity

[ -x "$BIN" ] || { echo "BIN_MISSING=$BIN"; exit 3; }
if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then
  echo "PORT_REUSE=1 pid=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t | tr '\n' ' ')"
  echo "ALREADY_LISTENING=1"
  exit 0
fi

set -a
. "$ENV_FILE"
set +a
# shellcheck source=/dev/null
. "$ROOT/rust/tools/pg-shared.sh"
PG_DATABASE_URL=$(nudge_pg_url "$DB")
if REDIS_URL=$(nudge_redis_url_live); then export PG_DATABASE_URL REDIS_URL; else
  echo "REDIS_UNREACHABLE=no redis answered. Not a code verdict."; exit 3
fi
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) : ;;
  '') echo "ENV_APP_SECRET_MISMATCH=no /tmp env file signs $DB's key."; exit 3 ;;
  *) APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
     [ -n "$APP_SECRET" ] || { echo "ENV_APP_SECRET_ADOPT_FAILED=$secret_env"; exit 3; }
     export APP_SECRET ;;
esac

echo "BOOT_PID=$$"
exec env NODE_PORT="$PORT" SERVER_URL="http://127.0.0.1:$PORT" FRONTEND_URL="http://localhost:$PORT" \
  NUDGE_FRONTEND_DIST="$ROOT/rust/crates/front-app/dist" SKIP_MIGRATIONS=true "$BIN"
