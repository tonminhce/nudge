set -u
export PATH="/Users/tonminh-mac/.cargo/bin:/usr/local/bin:/opt/homebrew/bin:/bin:/usr/bin:/usr/local/bin:/sbin:/usr/sbin"
export CARGO_TARGET_DIR=/tmp/nudge-target-rest-routes
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-routes
BIN=/tmp/nudge-target-rest-routes/debug/nudge-server
LOG=/tmp/rest-routes-verify.log
PORT=3055
: > "$LOG"

{
  /bin/date -u "+capturedAtUtc=%Y-%m-%dT%H:%M:%SZ"
  BR="$(/usr/bin/git -C "$WT" rev-parse --abbrev-ref HEAD)"
  SH="$(/usr/bin/git -C "$WT" rev-parse --short HEAD)"
  echo "tool=/tmp/parity/rest-routes-verify.sh"
  echo "branch=$BR head=$SH"
  /usr/bin/df -h /System/Volumes/Data | /usr/bin/tail -1 | /usr/bin/awk '{print "free="$4}'
} >> "$LOG" 2>&1

cd "$WT/rust" || exit 1
cargo fmt --all >> "$LOG" 2>&1
echo "FMT_APPLY_RC=$?" >> "$LOG"
cargo fmt --all --check >> "$LOG" 2>&1
echo "FMT_CHECK_RC=$?" >> "$LOG"

cargo test -j 2 -p nudge-server --lib -- rest_app >> "$LOG" 2>&1
echo "TEST_RC=$?" >> "$LOG"

# The binary must be newer than every source the alias change touches, otherwise the
# capture would describe some other build.
NEWEST_SRC=0
for f in "$WT"/rust/crates/server/src/routes/rest_app/*.rs "$WT"/rust/crates/server/src/routes/mod.rs; do
  m="$(/usr/bin/stat -f %m "$f" 2>/dev/null || echo 0)"
  [ "$m" -gt "$NEWEST_SRC" ] && NEWEST_SRC="$m"
done
BIN_MTIME="$(/usr/bin/stat -f %m "$BIN" 2>/dev/null || echo 0)"
echo "freshness bin=$BIN_MTIME newestSrc=$NEWEST_SRC" >> "$LOG"
if [ "$BIN_MTIME" -lt "$NEWEST_SRC" ]; then
  echo "BINARY_STALE=exiting before serve" >> "$LOG"
  ( cargo build -j 2 -p nudge-server >> "$LOG" 2>&1 )
  echo "REBUILD_RC=$?" >> "$LOG"
  BIN_MTIME="$(/usr/bin/stat -f %m "$BIN" 2>/dev/null || echo 0)"
  echo "rebuilt bin=$BIN_MTIME newestSrc=$NEWEST_SRC" >> "$LOG"
  [ "$BIN_MTIME" -lt "$NEWEST_SRC" ] && exit 5
fi

BUSY="$(/usr/sbin/lsof -nP -tiTCP:$PORT -sTCP:LISTEN | /usr/bin/head -1)"
[ -n "$BUSY" ] && { echo "PORT_${PORT}_BUSY pid=$BUSY" >> "$LOG"; exit 3; }

export SERVER_URL="http://127.0.0.1:$PORT"
export NODE_PORT="$PORT"
export PG_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/nudge_ui_parity
export REDIS_URL=redis://127.0.0.1:6380
export NUDGE_FRONTEND_DIST=/Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/dist
APP_SECRET="$(/usr/bin/grep '^APP_SECRET=' /tmp/nudge-server.env | /usr/bin/head -1 | /usr/bin/cut -d= -f2-)"
export APP_SECRET
[ -n "$APP_SECRET" ] && echo "appSecretSet=yes" >> "$LOG" || echo "appSecretSet=no" >> "$LOG"

"$BIN" >> /tmp/rest-routes-server.log 2>&1 &
SRV=$!
echo "SERVER_PID=$SRV" >> "$LOG"
READY=no
for i in $(/usr/bin/seq 1 90); do
  if /usr/bin/curl -sS -o /dev/null --max-time 2 "$SERVER_URL/rest/open-api/core"; then READY=yes; break; fi
  sleep 2
done
echo "READY=$READY iterations=$i" >> "$LOG"
echo "listener_pid=$( /usr/sbin/lsof -nP -tiTCP:$PORT -sTCP:LISTEN | /usr/bin/head -1 )" >> "$LOG"

python3 "$WT/rust/tools/mint-port-token.py" "$SERVER_URL" /tmp/nudge-token-rest-routes.json >> "$LOG" 2>&1
echo "PORT_MINT_RC=$?" >> "$LOG"
cd "$WT" || exit 1
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/rest-routes-ref-token.json >> "$LOG" 2>&1
echo "REF_MINT_RC=$?" >> "$LOG"

export PORT_ORIGIN="$SERVER_URL" PORT_BASE="$SERVER_URL"
export PORT_TOKEN_FILE=/tmp/nudge-token-rest-routes.json
export REF_TOKEN_FILE=/tmp/rest-routes-ref-token.json
python3 rust/parity/backend/rest-routes/openapi_probe.py >> "$LOG" 2>&1
echo "OPENAPI_PROBE_RC=$?" >> "$LOG"
python3 rust/parity/backend/rest-routes/capture.py >> "$LOG" 2>&1
echo "CAPTURE_RC=$?" >> "$LOG"
python3 rust/parity/backend/rest-routes/probes/segment-order.py >> "$LOG" 2>&1
echo "SEGORDER_BOTH_LEGS_RC=$?" >> "$LOG"
python3 rust/parity/backend/rest-routes/port_probe.py >> "$LOG" 2>&1
echo "PORT_PROBE_RC=$?" >> "$LOG"

/bin/kill "$SRV" 2>> "$LOG"
echo "KILLED=$SRV" >> "$LOG"
bash /tmp/parity/rest-routes-flip.sh > /tmp/rest-routes-flip.stdout 2>&1
echo "FLIP_SCRIPT_RC=$?" >> "$LOG"
/usr/bin/grep -E "^(FMT_APPLY|FMT_CHECK|TEST|OPENAPI_PROBE|CAPTURE|SEGORDER_BOTH_LEGS|PORT_PROBE|KILLED|FLIP_SCRIPT)_RC=|READY=|freshness|listener_pid=|appSecretSet=" "$LOG"
/usr/bin/grep -E "FLIP_RED_RC=|FLIP_GREEN_RC=|running [0-9]+ test|test result:" /tmp/rest-routes-flip.log | /usr/bin/head -10
