#!/usr/bin/env sh
# Runs the chord-behaviour battery on BOTH sides for each screen and files the artifacts under
# rust/parity/hotkeys/<screen>/<date>/. It runs no cargo: the wasm must already be built.
#
#   sh rust/parity/hotkeys/run-chord-pair.sh                      # all screens
#   SCREENS=people-table sh rust/parity/hotkeys/run-chord-pair.sh # one screen
#
# Respects the lane contract: no canonical harness port (3040), no db_test, the shared docker Postgres,
# the lane's own CDP ports, and a reference leg that only navigates and presses keys.
set -eu

ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
OUT=$(cd "$(dirname "$0")" && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
DIST=${DIST:-$ROOT/rust/crates/front-app/dist}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server-ui-parity.env}
PORT=${UI_PARITY_PORT:-3095}
CDP_PORT=${CDP_PORT:-9581}
CDP_REF=${CDP_REF:-9582}
DB=nudge_ui_parity
REF_BASE=${REF_BASE:-http://127.0.0.1:3001}
TOKEN=/tmp/ref-token-ks.json
DATE=${DATE_TAG:-$(date -u +%Y-%m-%d)}
SCREENS=${SCREENS:-people-table command-menu record-panel shortcuts-dialog}
SETTLE=${CHORD_SETTLE:-900}
# ui-parity-cdp resolves the first Chrome for Testing in the puppeteer cache, which includes a directory an
# earlier batch marked broken for http pages, so the known-good binary is pinned here.
export CHROME_BIN=${CHROME_BIN:-$HOME/.cache/puppeteer/chrome/mac_arm-158.0.8127.88/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing}

[ -x "$BIN" ] || { echo "BIN_MISSING=$BIN"; exit 3; }
[ -r "$DIST/index.html" ] || { echo "DIST_MISSING=$DIST"; exit 3; }
[ -r "$ENV_FILE" ] || { echo "ENV_MISSING=$ENV_FILE"; exit 3; }
WASM=$(grep -o 'nudge-front-app-[0-9a-f]*_bg\.wasm' "$DIST/index.html" | head -1)
echo "HEAD=$(git -C "$ROOT" rev-parse --short HEAD)"
echo "DIST_WASM=$WASM utc=$(date -u -r "$(stat -f %m "$DIST/$WASM" 2>/dev/null || echo 0)" +%Y-%m-%dT%H:%M:%SZ)"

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

SERVER_LOG=/tmp/ks-chord-server.log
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
while [ "$i" -lt 25 ]; do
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

# A dead bearer token yields a well-formed capture over an empty page, so the token is minted here and
# probed by the reference leg itself before it writes anything.
python3 "$ROOT/rust/tools/mint-reference-token.py" /tmp/nudge-ref-creds.json "$TOKEN" > "/tmp/ks-token-mint.log" 2>&1 || echo "TOKEN_MINT_RC=$? see /tmp/ks-token-mint.log"
echo "TOKEN_MINTED=$([ -s "$TOKEN" ] && echo yes || echo no)"

# A targeted re-measure (post-fix verification) passes only the chords it needs. The names carry `*` and
# `?`, so they travel as one quoted positional argument rather than an expanded variable.
if [ -n "${CHORDS:-}" ]; then
  set -- --chords "$CHORDS"
  echo "CHORD_FILTER=$CHORDS"
else
  set --
fi

for screen in $SCREENS; do
  dir="$OUT/$screen/$DATE"
  mkdir -p "$dir"
  # A run whose output directory does not exist produces an rc-1 leg and an empty artifact set, so the
  # directory is proved before either side is started rather than discovered through redirect failures.
  [ -d "$dir" ] || { echo "DIR_MISSING=$dir"; exit 4; }
  echo "LEG_START side=port screen=$screen utc=$(date -u +%H:%M:%S)"
  rc=0
  node "$OUT/capture-chords.mjs" \
    --mode nudge --base "http://127.0.0.1:$PORT" \
    --creds /tmp/nudge-parity-creds.json \
    --screen "$screen" --port "$CDP_PORT" --settle "$SETTLE" "$@" \
    --out "$dir/port.json" > "$dir/port.log" 2>&1 || rc=$?
  echo "PORT_LEG screen=$screen rc=$rc legs=$(grep -c '^LEG ' "$dir/port.log" 2>/dev/null | tr -d ' ')"
  echo "LEG_START side=ref screen=$screen utc=$(date -u +%H:%M:%S)"
  rc=0
  node "$OUT/capture-chords.mjs" \
    --mode reference --base "$REF_BASE" \
    --creds /tmp/nudge-ref-creds.json --tokenfile "$TOKEN" \
    --screen "$screen" --port "$CDP_REF" --settle "$SETTLE" "$@" \
    --out "$dir/ref.json" > "$dir/ref.log" 2>&1 || rc=$?
  echo "REF_LEG screen=$screen rc=$rc legs=$(grep -c '^LEG ' "$dir/ref.log" 2>/dev/null | tr -d ' ')"
  rc=0
  python3 "$OUT/score-chords.py" "$dir/port.json" "$dir/ref.json" > "$dir/score.txt" 2>&1 || rc=$?
  echo "SCORE screen=$screen rc=$rc lines=$(wc -l < "$dir/score.txt" | tr -d ' ')"
  cat "$dir/score.txt"
done
echo "CHORD_RUN_DONE date=$DATE screens=$SCREENS"
