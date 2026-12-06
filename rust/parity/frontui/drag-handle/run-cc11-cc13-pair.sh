#!/usr/bin/env sh
# CC-11 / CC-13 two-sided re-measure with the property-vs-attribute and region fields.
#
# Boots THIS lane's server on THIS lane's port from THIS lane's target dir, captures the port leg and the
# reference leg with the identical route list and the identical injected expression, then scores both
# artifacts. It runs no cargo: the wasm must already be built (run the trunk build first, then this).
#
#   sh rust/parity/frontui/drag-handle/run-cc11-cc13-pair.sh
#
# Constraints it respects: no canonical harness port (3040), no db_test, the shared docker Postgres, and the
# lane's own CDP ports. The reference leg signs in through the UI form, so it does not read the API token.
set -eu

ROOT=$(cd "$(dirname "$0")/../../../.." && pwd)
OUT=$(cd "$(dirname "$0")" && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
DIST=${DIST:-$ROOT/rust/crates/front-app/dist}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server-ui-parity.env}
PORT=${UI_PARITY_PORT:-3093}
CDP_PORT=${CDP_PORT:-9563}
CDP_REF=${CDP_REF:-9564}
DB=nudge_ui_parity
ROUTES=${PAIR_ROUTES:-/objects/people,/settings/profile}
TAG=${PAIR_TAG:-dragfocus3}

[ -x "$BIN" ] || { echo "BIN_MISSING=$BIN"; exit 3; }
[ -r "$DIST/index.html" ] || { echo "DIST_MISSING=$DIST"; exit 3; }
[ -r "$ENV_FILE" ] || { echo "ENV_MISSING=$ENV_FILE"; exit 3; }
WASM=$(grep -o 'nudge-front-app-[0-9a-f]*_bg\.wasm' "$DIST/index.html" | head -1)
echo "DIST_WASM=$WASM epoch=$(stat -f %m "$DIST/$WASM" 2>/dev/null || echo MISSING) utc=$(date -u -r "$(stat -f %m "$DIST/$WASM" 2>/dev/null || echo 0)" +%Y-%m-%dT%H:%M:%SZ)"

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

SERVER_LOG=/tmp/fui-pair-server.log
NODE_PORT="$PORT" \
SERVER_URL="http://127.0.0.1:$PORT" \
FRONTEND_URL="http://localhost:$PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > "$SERVER_LOG" 2>&1 &
SERVER_PID=$!
cleanup() { kill "$SERVER_PID" 2>/dev/null || true; }
trap cleanup EXIT INT TERM

ready=0
i=0
while [ "$i" -lt 20 ]; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then
    owners=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
    case " $owners" in
      *" $SERVER_PID "*) ready=1 ;;
      *) echo "PORT_OWNER_MISMATCH expected=$SERVER_PID got=$owners"; exit 1 ;;
    esac
    break
  fi
  i=$((i + 1))
  sleep 2
done
[ "$ready" = 1 ] || { echo "PORT_READY=0"; tail -12 "$SERVER_LOG"; exit 1; }
echo "PORT_READY=1 PID=$SERVER_PID PORT=$PORT"

echo "PAIR_START routes=$ROUTES tag=$TAG"
# The parity creds file carries ANOTHER lane's origin (127.0.0.1:3000), so the port leg must be told this
# lane's port explicitly. Relying on creds.origin signs into the wrong server and fails at the email input.
node "$OUT/probe-drag-and-focus.mjs" \
  --creds /tmp/nudge-parity-creds.json \
  --origin "${PORT_ORIGIN:-http://127.0.0.1:$PORT}" \
  --out "$OUT/$TAG-port.json" \
  --port "$CDP_PORT" \
  --routes "$ROUTES" > "$OUT/$TAG-port.log" 2>&1
echo "PORT_LEG_RC=$? log=$OUT/$TAG-port.log"

if [ "${RUN_REF:-1}" = 1 ]; then
node "$OUT/probe-drag-and-focus.mjs" \
  --creds /tmp/nudge-ref-creds.json \
  --out "$OUT/$TAG-reference.json" \
  --port "$CDP_REF" \
  --routes "$ROUTES" > "$OUT/$TAG-reference.log" 2>&1
echo "REFERENCE_LEG_RC=$? log=$OUT/$TAG-reference.log"
else
echo "REFERENCE_LEG_SKIPPED=RUN_REF=0 half=$OUT/${REF_TAG:-dragfocus6}-reference.json"
fi

python3 "$OUT/score-drag-props.py" --port "$OUT/$TAG-port.json" --reference "${REF_ARTIFACT:-$OUT/$TAG-reference.json}" \
  > "$OUT/$TAG-score.log" 2>&1
echo "SCORE_RC=$? out=$OUT/$TAG-score.log"
grep -c '|' "$OUT/$TAG-score.log" | sed 's/^/SCORE_LINES=/'
cleanup
trap - EXIT INT TERM
echo "PAIR_DONE"
