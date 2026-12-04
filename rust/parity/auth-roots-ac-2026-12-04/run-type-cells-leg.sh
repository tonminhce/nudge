#!/bin/sh
# Two-sided `__type` cell leg: which introspection selections the metadata plane answers.
#
# Boots this worktree's own build on a private port (3053 by default, never the gate's 3040), mints
# one port token and one reference token, runs the same nine documents against both, and removes the
# token files on the way out. Every document is a query, so neither side can persist.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/auth-roots-ac-2026-12-04
PORT=${PORT:-3053}
BIN=${NUDGE_BIN:-$WT/rust/target/debug/nudge-server}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
REF_CREDS=${NUDGE_REF_CREDS:-/tmp/nudge-ref-creds.json}
PORT_TOKEN=/tmp/acc-type-port-token.json
REF_TOKEN=/tmp/acc-type-ref-token.json
LOG=${LOG:-/tmp/acc-type-cells.log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
for tool in curl python3 lsof; do
  command -v "$tool" >/dev/null 2>&1 || { say "ENV_MISSING=$tool"; exit 3; }
done
[ -x "$BIN" ] || { say "BIN_MISSING=$BIN"; exit 1; }
SRC=$WT/rust/crates/server/src/metadata/api.rs
say "BIN_MTIME=$(stat -f %Sm -t %FT%TZ "$BIN") SRC_MTIME=$(stat -f %Sm -t %FT%TZ "$SRC")"
[ "$(stat -f %m "$BIN")" -ge "$(stat -f %m "$SRC")" ] || { say "BIN_STALE=1"; exit 1; }
[ -r "$ENV_FILE" ] || { say "ENV_FILE_MISSING=$ENV_FILE"; exit 3; }
[ -r "$REF_CREDS" ] || { say "REF_CREDS_MISSING=$REF_CREDS"; exit 3; }
if lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t >/dev/null 2>&1; then
  say "PORT_BUSY=$PORT pid=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t | tr '\n' ' ')"
  exit 1
fi

set -a
. "$ENV_FILE"
set +a

NODE_PORT=$PORT \
SERVER_URL="http://127.0.0.1:$PORT" \
FRONTEND_URL="http://localhost:$PORT" \
SKIP_MIGRATIONS=true \
"$BIN" > /tmp/acc-type-server.log 2>&1 &
SERVER_PID=$!
say "SERVER_PID=$SERVER_PID NODE_PORT=$PORT"
cleanup() {
  kill "$SERVER_PID" 2>/dev/null || true
  rm -f "$PORT_TOKEN" "$REF_TOKEN"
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
[ "$ready" = 1 ] || { say "SERVER_READY=0"; tail -12 /tmp/acc-type-server.log >> "$LOG"; exit 1; }
say "SERVER_READY=1"

python3 "$WT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$PORT_TOKEN" >> "$LOG" 2>&1
say "MINT_PORT_RC=$?"
python3 "$WT/rust/tools/mint-reference-token.py" "$REF_CREDS" "$REF_TOKEN" >> "$LOG" 2>&1
say "MINT_REF_RC=$?"

python3 "$PDIR/probe-type-cells.py" "$PORT_TOKEN" > "$PDIR/port-type-cells.txt" 2>&1
say "PROBE_PORT_RC=$?"
python3 "$PDIR/probe-type-cells.py" "$REF_TOKEN" > "$PDIR/reference-type-cells.txt" 2>&1
say "PROBE_REF_RC=$?"
python3 "$PDIR/compare-type-cells.py" "$PDIR/port-type-cells.txt" "$PDIR/reference-type-cells.txt" \
  > "$PDIR/type-cells-compare.txt" 2>&1
say "COMPARE_RC=$?"

kill "$SERVER_PID" 2>/dev/null || true
wait "$SERVER_PID" 2>/dev/null || true
say "SERVER_STOPPED=1"
rm -f "$PORT_TOKEN" "$REF_TOKEN"
say "TYPE_CELLS_LEG_DONE=$(date -u +%FT%TZ)"
