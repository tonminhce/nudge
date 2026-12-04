#!/bin/sh
# Two-sided /metadata error-envelope leg for the batch AB error family.
#
# The port half runs against a private instance of this worktree's own build on its own port, so
# the batch gate's 3040 mutex is never touched. The reference half is read-only: every document
# here is one the ledger battery already sends, and none of them can persist (they are refused by
# construction). Token files live under /tmp and are deleted on the way out; the saved captures
# carry no token.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/metadata-errors-aa-2026-12-04
PORT=${PORT:-3049}
BIN=${NUDGE_BIN:-$WT/rust/target/debug/nudge-server}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server.env}
REF_CREDS=${NUDGE_REF_CREDS:-/tmp/nudge-ref-creds.json}
PORT_TOKEN=/tmp/aab-port-token.json
LOGIN_TOKEN=/tmp/aab-login-token.json
REF_TOKEN=/tmp/aab-ref-token.json
LOG=${LOG:-/tmp/aab-error-leg.log}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }

say "START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
for tool in curl python3 lsof; do
  command -v "$tool" >/dev/null 2>&1 || { say "ENV_MISSING=$tool"; exit 3; }
done
[ -x "$BIN" ] || { say "BIN_MISSING=$BIN"; exit 1; }
say "BIN_MTIME=$(stat -f %Sm -t %FT%TZ "$BIN") BIN_BYTES=$(wc -c < "$BIN" | tr -d ' ')"
[ -r "$ENV_FILE" ] || { say "ENV_FILE_MISSING=$ENV_FILE"; exit 3; }
[ -r "$REF_CREDS" ] || { say "REF_CREDS_MISSING=$REF_CREDS"; exit 3; }
# A listener that answers nothing still owns the port, so ask the kernel rather than HTTP.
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
"$BIN" > /tmp/aab-error-server.log 2>&1 &
SERVER_PID=$!
say "SERVER_PID=$SERVER_PID NODE_PORT=$PORT"
cleanup() {
  kill "$SERVER_PID" 2>/dev/null || true
  rm -f "$PORT_TOKEN" "$LOGIN_TOKEN" "$REF_TOKEN"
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
[ "$ready" = 1 ] || { say "SERVER_READY=0"; tail -12 /tmp/aab-error-server.log >> "$LOG"; exit 1; }
say "SERVER_READY=1"

python3 "$WT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$PORT_TOKEN" >> "$LOG" 2>&1
say "MINT_PORT_RC=$?"
python3 "$PDIR/mint-login-token.py" "$PORT_TOKEN" "$LOGIN_TOKEN" >> "$LOG" 2>&1
say "MINT_LOGIN_RC=$?"
python3 "$WT/rust/tools/mint-reference-token.py" "$REF_CREDS" "$REF_TOKEN" >> "$LOG" 2>&1
say "MINT_REF_RC=$?"
REF_HEALTH=$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 \
  -H "Host: $(python3 -c "import json;print(json.load(open('$REF_TOKEN'))['origin'].split('://',1)[1])")" \
  http://127.0.0.1:3001/healthz 2>/dev/null)
say "REF_HEALTH=http=$REF_HEALTH"

python3 "$PDIR/probe-error-envelope.py" "$PORT_TOKEN" /metadata --login-file "$LOGIN_TOKEN" \
  > "$PDIR/port-metadata-errors.txt" 2>&1
say "PROBE_PORT_RC=$?"
python3 "$PDIR/probe-error-envelope.py" "$REF_TOKEN" /metadata --login-file "$LOGIN_TOKEN" \
  > "$PDIR/reference-metadata-errors.txt" 2>&1
say "PROBE_REF_RC=$?"

kill "$SERVER_PID" 2>/dev/null || true
wait "$SERVER_PID" 2>/dev/null || true
say "SERVER_STOPPED=1"
rm -f "$PORT_TOKEN" "$LOGIN_TOKEN" "$REF_TOKEN"
say "ERROR_LEG_DONE=$(date -u +%FT%TZ)"
