#!/bin/sh
# Serve a lane's Trunk bundle from the shared parity database without touching :3000/:3001.
set -eu
PORT="${1:?port}"
DIST="${2:?abs path to rust/crates/front-app/dist}"
BIN="${NUDGE_SERVER_BIN:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/target/debug/nudge-server}"
ENV_FILE="${NUDGE_ENV_FILE:-/tmp/nudge-server.env}"
cd "$(dirname "$BIN")"
set -a
. "$ENV_FILE"
set +a
DB_URL="$PG_DATABASE_URL"
if [ -n "${LANE_PG_DATABASE_NAME:-}" ]; then
  DB_URL="$(printf '%s' "$PG_DATABASE_URL" | sed -E "s#/[^/?]+\$#/${LANE_PG_DATABASE_NAME}#")"
fi
NODE_PORT="$PORT" \
SERVER_URL="http://127.0.0.1:$PORT" \
FRONTEND_URL="http://127.0.0.1:$PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
PG_DATABASE_URL="$DB_URL" \
SKIP_MIGRATIONS="${LANE_SKIP_MIGRATIONS:-true}" \
exec "$BIN"
