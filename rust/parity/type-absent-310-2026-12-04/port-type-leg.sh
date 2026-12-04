#!/bin/sh
# Live `__type` leg for #310 against a private instance of this worktree's own build.
#
# The instance gets its own port and its own token file under /tmp; the saved artifacts carry no
# token. The database is the seeded parity workspace, so nothing here writes schema or rows.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/type-absent-310-2026-12-04
PORT=${PORT:-3046}
BIN=${NUDGE_BIN:-$WT/rust/target/debug/nudge-server}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
TOKEN=/tmp/aa310-port-token.json
LOG=${LOG:-/tmp/aa310-port-leg.log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
[ -x "$BIN" ] || { say "BIN_MISSING=$BIN"; exit 1; }
say "BIN_MTIME=$(stat -f %Sm -t %FT%TZ "$BIN") BIN_BYTES=$(wc -c < "$BIN" | tr -d ' ')"
[ -r "$ENV_FILE" ] || { say "ENV_FILE_MISSING=$ENV_FILE"; exit 3; }
if curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$PORT/metadata"; then
  say "PORT_BUSY=$PORT"
  exit 1
fi

set -a
. "$ENV_FILE"
set +a
DIST=$WT/rust/crates/front-app/dist
[ -d "$DIST" ] || say "DIST_MISSING=$DIST"

NODE_PORT=$PORT \
SERVER_URL="http://127.0.0.1:$PORT" \
FRONTEND_URL="http://localhost:$PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > /tmp/aa310-port-server.log 2>&1 &
SERVER_PID=$!
say "SERVER_PID=$SERVER_PID NODE_PORT=$PORT"
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT INT TERM

ready=0
for attempt in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/metadata"; then
    owners=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
    case " $owners" in
      *" $SERVER_PID "*) ready=1 ;;
      *) say "OWNER_MISMATCH expected=$SERVER_PID got=$owners"; exit 1 ;;
    esac
    break
  fi
  sleep 2
done
[ "$ready" = 1 ] || { say "SERVER_READY=0"; tail -12 /tmp/aa310-port-server.log >> "$LOG"; exit 1; }
say "SERVER_READY=1"

python3 "$WT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$TOKEN" >> "$LOG" 2>&1
say "MINT_RC=$?"

python3 "$PDIR/probe-type-contract.py" "$TOKEN" /metadata \
  RichTextBody IndexFilter Index RichText RichTextFilterInput \
  > "$PDIR/port-metadata.txt" 2>&1
say "PRODE_RC=$?"
python3 "$PDIR/probe-type-contract.py" "$TOKEN" /metadata --default-view \
  RichTextBody IndexFilter Index \
  > "$PDIR/port-metadata-default-view.txt" 2>&1
say "PROBE_DEFAULT_RC=$?"

kill "$SERVER_PID" 2>/dev/null || true
wait "$SERVER_PID" 2>/dev/null || true
say "SERVER_STOPPED=1"
rm -f "$TOKEN"
say "PORT_LEG_DONE=$(date -u +%FT%TZ)"
