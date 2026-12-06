#!/usr/bin/env sh
# CC-11 / CC-12 / CC-13 recount: the same named-selector census run on BOTH surfaces in one round, plus the
# stacking tokens each page actually serves. It exists because the ledger's numbers for these rows came from
# artifacts that clipped class attributes and sampled the drag list, and because CC-12's pair (port
# 2147483647 vs reference 10002) was read out of source files rather than off a served page.
#
# Boots the lane's own server on :3093 only if nothing is already listening there, and always kills the PID
# it started — a path-based kill took the other worktree's server down once already.
set -eu

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
DIR=$(cd "$(dirname "$0")" && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
DIST=${DIST:-$ROOT/rust/crates/front-app/dist}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server-ui-parity.env}
PORT=${UI_PARITY_PORT:-3093}
DB=nudge_ui_parity
ROUTES=${ROUTES:-/objects/people,/settings/profile}
REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])")

[ -x "$BIN" ] || { echo "BIN_MISSING=$BIN"; exit 3; }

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
  NODE_PORT="$PORT" SERVER_URL="http://127.0.0.1:$PORT" FRONTEND_URL="http://localhost:$PORT" \
  NUDGE_FRONTEND_DIST="$DIST" SKIP_MIGRATIONS=true \
    "$BIN" > /tmp/fui-recount-server.log 2>&1 &
  STARTED_PID=$!
  trap 'kill "$STARTED_PID" 2>/dev/null || true' EXIT INT TERM
  ready=0
  for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
    if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then
      case " $(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t | tr '\n' ' ')" in
        *" $STARTED_PID "*) ready=1 ;;
        *) echo "PORT_OWNER_MISMATCH expected=$STARTED_PID"; exit 1 ;;
      esac
      break
    fi
    sleep 2
  done
  [ "$ready" = 1 ] || { echo "PORT_READY=0"; tail -12 /tmp/fui-recount-server.log; exit 1; }
  echo "PORT_READY=1 PID=$STARTED_PID"
fi

sh "$ROOT/rust/parity/frontui/check-served-bundle.sh" "http://127.0.0.1:$PORT" 2>&1 \
  | grep -E '^(DIST=|SERVED_BUNDLE_STALE=|PROBE\[|HTML_LINKED_BUNDLE=|LIVE_SERVED)' || echo "SKEW_STAMPS_MISSING=1"

TOKEN_FILE=/tmp/fui-recount-port-token.json
python3 "$ROOT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$TOKEN_FILE" \
  || { echo "TOKEN_MINT_RC=$?"; exit 3; }
echo "TOKEN_MINT_RC=0"

OUT=${OUT:-$DIR/drag-handle}
node "$DIR/drag-handle/probe-drag-and-focus.mjs" --token "$TOKEN_FILE" --origin "http://127.0.0.1:$PORT" \
  --routes "$ROUTES" --port "${CDP_PORT_PORT:-9571}" --out "$OUT/recount-cc11-port.json" \
  > "$OUT/recount-cc11-port.log" 2>&1 || echo "port_probe_rc=$?"
# SKIP_REFERENCE=1 runs the port half only, for a re-measure of a port-side fix. Both browser sessions at once
# is what the OOM killer took this round down on before, and a reference token value cannot move: it ships in a
# static bundle, so the earlier capture stays the reference half.
if [ "${SKIP_REFERENCE:-0}" = 1 ]; then
  echo "REFERENCE_LEG=skipped (reference half from $(basename "${REF_ARTIFACT:-recount-cc11-reference.json}"))"
else
node "$DIR/drag-handle/probe-drag-and-focus.mjs" --creds /tmp/nudge-ref-creds.json --origin "$REF_ORIGIN" \
  --routes "$ROUTES" --port "${CDP_PORT_REF:-9572}" --out "$OUT/recount-cc11-reference.json" \
  > "$OUT/recount-cc11-reference.log" 2>&1 || echo "ref_probe_rc=$?"
fi

echo "--- css tokens, port ---"
python3 "$DIR/css-token-probe.py" "http://127.0.0.1:$PORT" "" "$OUT/recount-cc11-css-port.json" \
  || echo "css_probe_port_rc=$?"
if [ "${SKIP_REFERENCE:-0}" != 1 ]; then
echo "--- css tokens, reference ---"
python3 "$DIR/css-token-probe.py" "$REF_ORIGIN" "" "$OUT/recount-cc11-css-reference.json" \
  || echo "css_probe_ref_rc=$?"
fi

python3 "$DIR/drag-handle/score-recount.py" "$OUT"
