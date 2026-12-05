#!/usr/bin/env sh
# Re-runs the CC-11 / CC-13 / motion probe against the CURRENTLY SERVED bundle. The first pair of artifacts
# (dragfocus-port.json, 22:xx) was taken from a dist that predated the row-handle fix, so the handle count it
# reported (8) says nothing about the fix. This round stamps the served-bundle skew first, then measures both
# sides in one go with the extended probe (un-sampled tabindex tally, the search/command buttons' tabindex,
# the header cells' computed transition, and the drag-select gater's inherited user-select).
set -eu

ROOT=$(cd "$(dirname "$0")/../../../.." && pwd)
DIR=$(cd "$(dirname "$0")" && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
DIST=${DIST:-$ROOT/rust/crates/front-app/dist}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server-ui-parity.env}
PORT=${UI_PARITY_PORT:-3093}
DB=nudge_ui_parity
ROUTES=${ROUTES:-/objects/people,/settings/profile}

sh "$ROOT/rust/parity/frontui/check-served-bundle.sh" "http://127.0.0.1:$PORT" \
  > /tmp/fui-df2-skew.log 2>&1 || true
grep -E '^(DIST=|SERVED_BUNDLE_STALE=|HTML_LINKED_BUNDLE=|LIVE_SERVED)' /tmp/fui-df2-skew.log

STARTED_PID=""
if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then
  echo "PORT_REUSE=1 pid=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t | tr '\n' ' ')"
else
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
  NODE_PORT="$PORT" SERVER_URL="http://127.0.0.1:$PORT" FRONTEND_URL="http://localhost:$PORT" \
  NUDGE_FRONTEND_DIST="$DIST" SKIP_MIGRATIONS=true \
    "$BIN" > /tmp/fui-df2-server.log 2>&1 &
  STARTED_PID=$!
  trap 'kill "$STARTED_PID" 2>/dev/null || true' EXIT INT TERM
  ready=0
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
    if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then ready=1; break; fi
    sleep 2
  done
  [ "$ready" = 1 ] || { echo "PORT_READY=0"; tail -12 /tmp/fui-df2-server.log; exit 1; }
  echo "PORT_READY=1 PID=$STARTED_PID"
fi

TOKEN_FILE=/tmp/fui-df2-port-token.json
python3 "$ROOT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$TOKEN_FILE" \
  || { echo "TOKEN_MINT_RC=$?"; exit 3; }
REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])")

node "$DIR/probe-drag-and-focus.mjs" --token "$TOKEN_FILE" --origin "http://127.0.0.1:$PORT" \
  --routes "$ROUTES" --port "${CDP_PORT_PORT:-9561}" --out "$DIR/dragfocus2-port.json" \
  > "$DIR/dragfocus2-port.log" 2>&1 || echo "port_probe_rc=$?"
node "$DIR/probe-drag-and-focus.mjs" --creds /tmp/nudge-ref-creds.json --origin "$REF_ORIGIN" \
  --routes "$ROUTES" --port "${CDP_PORT_REF:-9562}" --out "$DIR/dragfocus2-reference.json" \
  > "$DIR/dragfocus2-reference.log" 2>&1 || echo "ref_probe_rc=$?"

python3 "$DIR/score-dragfocus2.py" "$DIR"
