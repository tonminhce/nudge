#!/usr/bin/env sh
# Starts the lane's already-built server on its parity port and probes both sides' created-by cells.
# Runs no cargo and no trunk build: the binary and dist must already exist.
set -eu

ROOT=$(cd "$(dirname "$0")/../../../.." && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
DIST=${DIST:-$ROOT/rust/crates/front-app/dist}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
PORT=${UI_PARITY_PORT:-3093}
DB=nudge_ui_parity
OUT_DIR=${OUT_DIR:-$ROOT/rust/parity/frontui/created-by}
PROBE=${PROBE_SCRIPT:-$OUT_DIR/capture-createdby-cell.mjs}
OUT_PREFIX=${OUT_PREFIX:-cell}

[ -x "$BIN" ] || { echo "BIN_MISSING=$BIN (build the lane binary first; this script starts no cargo)"; exit 3; }
[ -r "$DIST/index.html" ] || { echo "DIST_MISSING=$DIST"; exit 3; }

if lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t >/dev/null 2>&1; then
  echo "PORT_BUSY=$PORT pid=$(lsof -nP -iTCP:$PORT -sTCP:LISTEN -t | tr '\n' ' ')"
  exit 1
fi

set -a
. "$ENV_FILE"
set +a
# shellcheck source=/dev/null
. "$ROOT/rust/tools/pg-shared.sh"
PG_DATABASE_URL=$(nudge_pg_url "$DB")
if REDIS_URL=$(nudge_redis_url_live); then
  export PG_DATABASE_URL REDIS_URL
else
  echo "REDIS_UNREACHABLE=no redis answered. Not a code verdict."
  exit 3
fi
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) : ;;
  '') echo "ENV_APP_SECRET_MISMATCH=no /tmp env file signs $DB's key."
     exit 3 ;;
  *) APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
     [ -n "$APP_SECRET" ] || { echo "ENV_APP_SECRET_ADOPT_FAILED=$secret_env"; exit 3; }
     export APP_SECRET ;;
esac

SERVER_LOG=/tmp/fui-cell-server.log
NODE_PORT="$PORT" \
SERVER_URL="http://127.0.0.1:$PORT" \
FRONTEND_URL="http://localhost:$PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > "$SERVER_LOG" 2>&1 &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT INT TERM

ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then
    owners=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
    case " $owners" in
      *" $SERVER_PID "*) ready=1 ;;
      *) echo "PORT_OWNER_MISMATCH expected=$SERVER_PID got=$owners"; exit 1 ;;
    esac
    break
  fi
  sleep 2
done
[ "$ready" = 1 ] || { echo "PORT_READY=0"; tail -12 "$SERVER_LOG"; exit 1; }
echo "PORT_READY=1 PID=$SERVER_PID BIN=$BIN"

node "$PROBE" --port "${CDP_PORT_PORT:-9551}" \
  --origin "http://127.0.0.1:$PORT" \
  --creds /tmp/nudge-parity-creds.json \
  --out "$OUT_DIR/$OUT_PREFIX-port.json"
echo "CELL_PROBE_PORT_RC=$?"

node "$PROBE" --port "${CDP_PORT_REF:-9552}" \
  --creds /tmp/nudge-ref-creds.json \
  --out "$OUT_DIR/$OUT_PREFIX-reference.json"
echo "CELL_PROBE_REF_RC=$?"
