set -u
export PATH="/Users/tonminh-mac/.cargo/bin:/usr/local/bin:/opt/homebrew/bin:/bin:/usr/bin:/usr/local/bin:/sbin:/usr/sbin"
export CARGO_TARGET_DIR=/tmp/nudge-target-rest-routes
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-routes
LOG=/tmp/rest-routes-livecheck.log
PORT=3055
REF_TOKEN_FILE=/tmp/rest-routes-ref-token.json
: > "$LOG"
cd "$WT" || exit 1

BUSY="$(/usr/sbin/lsof -nP -tiTCP:$PORT -sTCP:LISTEN | /usr/bin/head -1)"
if [ -n "$BUSY" ]; then
  /bin/echo "PORT_${PORT}_BUSY pid=$BUSY refusing to steal another listener"
  exit 3
fi

{
  /bin/date -u "+capturedAtUtc=%Y-%m-%dT%H:%M:%SZ"
  BR="$(/usr/bin/git rev-parse --abbrev-ref HEAD)"
  SH="$(/usr/bin/git rev-parse --short HEAD)"
  echo "tool=/tmp/rest-routes-livecheck.sh"
  echo "branch=$BR"
  echo "head=$SH"
  echo "cargo=$(command -v cargo)"
} >> "$LOG" 2>&1

BUILD_START="$(/bin/date -u +%s)"
( cd "$WT/rust" && cargo build -j 2 -p nudge-server ) >> "$LOG" 2>&1
BUILD_RC=$?
echo "BUILD_RC=$BUILD_RC" >> "$LOG"
BIN=/tmp/nudge-target-rest-routes/debug/nudge-server
/bin/ls -la "$BIN" >> "$LOG" 2>&1
BIN_MTIME="$(/usr/bin/stat -f %m "$BIN" 2>/dev/null || echo 0)"
if [ "$BUILD_RC" != 0 ] || [ "$BIN_MTIME" -lt "$BUILD_START" ]; then
  echo "BINARY_NOT_REBUILT=refusing to serve (buildStart=$BUILD_START binMtime=$BIN_MTIME)" >> "$LOG"
  /bin/tail -6 "$LOG"
  exit 4
fi
echo "BINARY_IS_BRANCH_BUILD=start=$BUILD_START mtime=$BIN_MTIME" >> "$LOG"

export SERVER_URL="http://127.0.0.1:$PORT"
export NODE_PORT="$PORT"
export PG_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/nudge_ui_parity
export REDIS_URL=redis://127.0.0.1:6380
export NUDGE_FRONTEND_DIST=/Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/dist
# Read variable-by-variable so the shared env file cannot re-point NODE_PORT; value never echoed.
if [ -f /tmp/nudge-server.env ]; then
  APP_SECRET="$(/usr/bin/grep '^APP_SECRET=' /tmp/nudge-server.env | /usr/bin/head -1 | /usr/bin/cut -d= -f2-)"
  export APP_SECRET
fi
if [ -n "${APP_SECRET:-}" ]; then SECRET=yes; else SECRET=no; fi
echo "dist=$NUDGE_FRONTEND_DIST appSecretSet=$SECRET" >> "$LOG"

"$BIN" >> /tmp/rest-routes-server.log 2>&1 &
SRV=$!
echo "SERVER_PID=$SRV" >> "$LOG"
READY=no
for i in $(/usr/bin/seq 1 90); do
  if /usr/bin/curl -sS -o /dev/null --max-time 2 "$SERVER_URL/rest/open-api/core"; then READY=yes; break; fi
  sleep 2
done
echo "READY=$READY after ${i:-0} probes" >> "$LOG"
LISTENER="$(/usr/sbin/lsof -nP -tiTCP:$PORT -sTCP:LISTEN | /usr/bin/head -1)"
echo "listener_pid=$LISTENER" >> "$LOG"

python3 rust/tools/mint-port-token.py "$SERVER_URL" /tmp/nudge-token-rest-routes.json >> "$LOG" 2>&1
echo "MINT_RC=$?" >> "$LOG"

PORT_ORIGIN="$SERVER_URL" PORT_TOKEN_FILE=/tmp/nudge-token-rest-routes.json REF_TOKEN_FILE="$REF_TOKEN_FILE" \
  python3 rust/parity/backend/rest-routes/openapi_probe.py >> "$LOG" 2>&1
echo "OPENAPI_PROBE_RC=$?" >> "$LOG"

PORT_BASE="$SERVER_URL" PORT_TOKEN_FILE=/tmp/nudge-token-rest-routes.json REF_TOKEN_FILE="$REF_TOKEN_FILE" \
  python3 rust/parity/backend/rest-routes/capture.py >> "$LOG" 2>&1
echo "CAPTURE_RC=$?" >> "$LOG"

PORT_BASE="$SERVER_URL" PORT_TOKEN_FILE=/tmp/nudge-token-rest-routes.json REF_TOKEN_FILE="$REF_TOKEN_FILE" \
  python3 rust/parity/backend/rest-routes/probes/segment-order.py >> "$LOG" 2>&1
echo "SEGORDER_BOTH_LEGS_RC=$?" >> "$LOG"

PORT_ORIGIN="$SERVER_URL" PORT_TOKEN_FILE=/tmp/nudge-token-rest-routes.json \
  python3 rust/parity/backend/rest-routes/port_probe.py >> "$LOG" 2>&1
echo "PORT_PROBE_RC=$?" >> "$LOG"

/bin/kill "$SRV" 2>> "$LOG"
echo "KILLED=$SRV" >> "$LOG"
/bin/echo "see /tmp/rest-routes-livecheck.log"
