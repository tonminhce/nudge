#!/usr/bin/env sh
# Re-runs only the hover/tooltip legs of the motion tier on both sides. Starts no cargo and no trunk
# build: it serves the dist the lane already built and boots the already-built binary.
set -eu

ROOT=$(cd "$(dirname "$0")/../../../.." && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
DIST=${DIST:-$ROOT/rust/crates/front-app/dist}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
PORT=${UI_PARITY_PORT:-3093}
DB=nudge_ui_parity
OUT=${OUT:-$ROOT/rust/parity/frontui/motion-2026-12-05-tooltip}
CAPTURE=$ROOT/rust/tools/capture-motion-tokens.mjs
mkdir -p "$OUT"

[ -x "$BIN" ] || { echo "BIN_MISSING=$BIN"; exit 3; }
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

SERVER_LOG=/tmp/fui-tooltip-server.log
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
echo "PORT_READY=1 PID=$SERVER_PID"

# The token is minted here rather than reused from an earlier batch: a capture that rides an expired
# token renders the record grid's error state, which silently drops the row-hover and side-panel legs.
TOKEN_FILE=${TOKEN_FILE:-/tmp/nudge-token-frontui.json}
if python3 "$ROOT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$TOKEN_FILE"; then
  echo "TOKEN_MINTED=1"
else
  echo "TOKEN_MINTED=0 refusing to capture against an aged token"
  exit 3
fi

PORT_OFFSET=${PORT_OFFSET_PORT:-41} node "$CAPTURE" \
  --mode nudge --token "$TOKEN_FILE" --routes /objects/people \
  --label tooltip-port --out "$OUT"
echo "TOOLTIP_PORT_RC=$?"

# A port index that fell into its error state is not a measurement: stamp which page was scanned and
# refuse to diff it against a healthy reference capture.
last_port=$(ls "$OUT"/tooltip-port-*.json | tail -1)
health=$(python3 - "$last_port" <<'PY'
import json
import sys

doc = json.load(open(sys.argv[1]))
surfaces = doc.get('surfaces', {})
rows = surfaces.get('/objects/people', {}).get('rows', [])
descs = ' '.join((r.get('desc') or '') for r in rows)
legs = [k for k in surfaces if k.startswith('/objects/people:')]
print('empty_state' if 'record-grid-empty' in descs else 'healthy')
print('hover_legs=%s' % ','.join(sorted(legs)), file=sys.stderr)
PY
)
echo "PORT_INDEX_HEALTH=$health file=$(basename "$last_port")"
[ "$health" = healthy ] || { echo "TOOLTIP_PORT_UNMEASURABLE=the port index rendered its error state"; exit 3; }

PORT_OFFSET=${PORT_OFFSET_REF:-42} node "$CAPTURE" \
  --mode reference --routes /objects/people --label tooltip-ref --out "$OUT"
echo "TOOLTIP_REF_RC=$?"

python3 "$ROOT/rust/parity/frontui/motion-diff.py" \
  "$(ls "$OUT"/tooltip-ref-*.json | tail -1)" \
  "$(ls "$OUT"/tooltip-port-*.json | tail -1)" \
  "$OUT/motion-parity-diff.md"
echo "TOOLTIP_DIFF_RC=$?"
