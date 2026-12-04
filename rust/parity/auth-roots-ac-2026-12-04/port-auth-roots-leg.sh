#!/bin/sh
# Port-side half of the auth-root capture: boots this worktree's own build on a private port and
# runs the same probes the reference half used, so every root has a two-sided record.
#
# The batch gate's 3040 mutex is never touched. The token files live under /tmp and are removed on
# the way out; the saved captures carry no token.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/auth-roots-ac-2026-12-04
PORT=${PORT:-3052}
BIN=${NUDGE_BIN:-$WT/rust/target/debug/nudge-server}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
PORT_TOKEN=/tmp/acc-port-token.json
LOG=${LOG:-/tmp/acc-port-roots.log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
for tool in curl python3 lsof; do
  command -v "$tool" >/dev/null 2>&1 || { say "ENV_MISSING=$tool"; exit 3; }
done
[ -x "$BIN" ] || { say "BIN_MISSING=$BIN"; exit 1; }
SRC=$WT/rust/crates/server/src/metadata/api/handlers.rs
say "BIN_MTIME=$(stat -f %Sm -t %FT%TZ "$BIN") SRC_MTIME=$(stat -f %Sm -t %FT%TZ "$SRC")"
[ "$(stat -f %m "$BIN")" -ge "$(stat -f %m "$SRC")" ] || { say "BIN_STALE=1"; exit 1; }
[ -r "$ENV_FILE" ] || { say "ENV_FILE_MISSING=$ENV_FILE"; exit 3; }
if lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t >/dev/null 2>&1; then
  say "PORT_BUSY=$PORT pid=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t | tr '\n' ' ')"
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
"$BIN" > /tmp/acc-port-server.log 2>&1 &
SERVER_PID=$!
say "SERVER_PID=$SERVER_PID NODE_PORT=$PORT"
cleanup() {
  kill "$SERVER_PID" 2>/dev/null || true
  rm -f "$PORT_TOKEN"
}
trap cleanup EXIT INT TERM

ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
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
[ "$ready" = 1 ] || { say "SERVER_READY=0"; tail -12 /tmp/acc-port-server.log >> "$LOG"; exit 1; }
say "SERVER_READY=1"

python3 "$WT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$PORT_TOKEN" >> "$LOG" 2>&1
say "MINT_PORT_RC=$?"
[ -s "$PORT_TOKEN" ] || { say "PORT_TOKEN_ABSENT=1"; exit 1; }

for plane in Query Mutation; do
  python3 "$PDIR/probe-auth-roots.py" "$PORT_TOKEN" "$plane" > "$PDIR/port-$plane.txt" 2>&1
  say "PROBE_${plane}_RC=$?"
done
python3 "$PDIR/probe-root-shapes.py" "$PORT_TOKEN" > "$PDIR/port-shapes.txt" 2>&1
say "SHAPES_RC=$?"
python3 "$PDIR/probe-answer-cells.py" "$PORT_TOKEN" > "$PDIR/port-answer-cells.txt" 2>&1
say "ANSWER_CELLS_RC=$?"

kill "$SERVER_PID" 2>/dev/null || true
wait "$SERVER_PID" 2>/dev/null || true
say "SERVER_STOPPED=1"
rm -f "$PORT_TOKEN"
say "PORT_AUTH_ROOTS_LEG_DONE=$(date -u +%FT%TZ)"
