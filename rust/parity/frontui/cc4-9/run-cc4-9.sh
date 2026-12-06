#!/usr/bin/env sh
# Drives cc4-9/probe-cc4-9.mjs on both surfaces and then scores the pair.
#
# The two browser sessions run SEQUENTIALLY, not in parallel: an earlier two-sided round of this lane was
# killed by the OOM killer between its legs, which leaves a port artifact with no reference half and a verdict
# that cannot be written.
#
# usage: sh rust/parity/frontui/cc4-9/run-cc4-9.sh          (both sides)
#        SIDE=port sh .../run-cc4-9.sh                       (one side only)
set -eu

ROOT=$(cd "$(dirname "$0")/../../../.." && pwd)
DIR=$(cd "$(dirname "$0")" && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
DIST=${DIST:-$ROOT/rust/crates/front-app/dist}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server-ui-parity.env}
PORT=${UI_PARITY_PORT:-3093}
DB=nudge_ui_parity
SIDE=${SIDE:-both}
# PROBE/PREFIX let one boot/token/skew harness drive a second, narrower instrument (the CC-7 caret pairing)
# without duplicating the server plumbing.
PROBE=${PROBE:-$DIR/probe-cc4-9.mjs}
PREFIX=${PREFIX:-cc49}
EXTRA=${EXTRA:-}
STARTED_PID=""

cleanup() {
  [ -n "$STARTED_PID" ] && kill "$STARTED_PID" 2>/dev/null || true
}
trap cleanup EXIT INT TERM

if [ "$SIDE" = "both" ] || [ "$SIDE" = "port" ]; then
  if ! curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then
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
      "$BIN" > /tmp/fui-cc49-server.log 2>&1 &
    STARTED_PID=$!
    ready=0
    for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
      if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then ready=1; break; fi
      sleep 2
    done
    [ "$ready" = 1 ] || { echo "PORT_READY=0"; tail -12 /tmp/fui-cc49-server.log; exit 1; }
    echo "PORT_READY=1 PID=$STARTED_PID started_by_runner=1"
  else
    echo "PORT_REUSE=1 pid=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t | tr '\n' ' ')"
  fi

  sh "$ROOT/rust/parity/frontui/check-served-bundle.sh" "http://127.0.0.1:$PORT" 2>&1 \
    | grep -E '^(DIST=|SERVED_BUNDLE_STALE=|PROBE\[|HTML_LINKED_BUNDLE=|LIVE_SERVED)' || echo "SKEW_STAMPS_MISSING=1"

  TOKEN_FILE=/tmp/fui-cc49-port-token.json
  python3 "$ROOT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$TOKEN_FILE" \
    || { echo "TOKEN_MINT_RC=$?"; exit 3; }
  echo "TOKEN_MINT_RC=0"

  # Streamed (tee) rather than redirected: a background task whose child is silent for a whole browser round
  # gets reaped, which is how the previous two-sided round lost its reference half. The rc is stamped to a
  # side file because a pipeline reports tee's status, not node's.
  sh -c "node '$PROBE' --token '$TOKEN_FILE' --origin 'http://127.0.0.1:$PORT' --port '${CDP_PORT_PORT:-9581}' --out '$DIR/$PREFIX-port.json' $EXTRA 2>&1; echo RC=\$? > /tmp/fui-$PREFIX-port.rc" | tee "$DIR/$PREFIX-port.log"
  echo "port_probe_rc=$(sed -n 's/^RC=//p' /tmp/fui-$PREFIX-port.rc | tail -1)"
fi

if [ "$SIDE" = "both" ] || [ "$SIDE" = "reference" ]; then
  REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])")
  echo "REF_ORIGIN=$REF_ORIGIN ref_health=$(curl -s -o /dev/null -w '%{http_code}' --max-time 8 -H "Host: ${REF_ORIGIN#http://}" http://127.0.0.1:3001/)"
  sh -c "node '$PROBE' --creds /tmp/nudge-ref-creds.json --origin '$REF_ORIGIN' --port '${CDP_PORT_REF:-9582}' --out '$DIR/$PREFIX-reference.json' $EXTRA 2>&1; echo RC=\$? > /tmp/fui-$PREFIX-ref.rc" | tee "$DIR/$PREFIX-reference.log"
  echo "ref_probe_rc=$(sed -n 's/^RC=//p' /tmp/fui-$PREFIX-ref.rc | tail -1)"
fi

if [ "$PREFIX" = "cc49" ]; then
  python3 "$DIR/score-cc4-9.py" "$DIR"
fi
