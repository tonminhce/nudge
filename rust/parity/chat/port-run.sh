#!/bin/sh
# Port-side chat capture: build the bundle from this worktree, serve it on a dedicated
# instance, then record light/dark DOM+pixel pairs and the wire answers for the chat roots.
#
# The canonical harness owns port 3040, so this instance takes NUDGE_PORT (default 3041)
# and never starts the harness. The front-end is static, so the server binary is the warm
# workspace build; the bundle under test is always this worktree's dist.
set -e

WORKTREE=$(cd "$(dirname "$0")/../../.." && pwd)
NUDGE_PORT=${NUDGE_PORT:-3041}
BIN=${NUDGE_BIN:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/target/debug/nudge-server}
DIST=${NUDGE_FRONTEND_DIST:-$WORKTREE/rust/crates/front-app/dist}
THEME=${THEME:-light}
ROUTES=${ROUTES:-/chat,/chat/00000000-0000-4000-8000-000000000000,/chat/thread-not-a-uuid,/inbox}
OUT=${OUT:-/tmp/chat-port-$THEME}
TOKEN_FILE=${PORT_TOKEN_FILE_TMP:-/tmp/nudge-token-chat.json}
CREDS=/tmp/nudge-chat-creds-$THEME.json

if [ ! -x "$BIN" ]; then
  printf 'no nudge-server binary at %s\n' "$BIN" >&2
  exit 1
fi
if curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$NUDGE_PORT/metadata"; then
  printf 'port %s is already served, pick NUDGE_PORT\n' "$NUDGE_PORT" >&2
  exit 1
fi

set -a
. /tmp/nudge-server.env
set +a

NODE_PORT=$NUDGE_PORT \
SERVER_URL="http://127.0.0.1:$NUDGE_PORT" \
FRONTEND_URL="http://localhost:$NUDGE_PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > "/tmp/nudge-chat-port-$THEME.log" 2>&1 &
SERVER_PID=$!
echo "server pid $SERVER_PID on $NUDGE_PORT"
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT INT TERM

ready=0
for attempt in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$NUDGE_PORT/metadata"; then
    ready=1
    break
  fi
  sleep 2
done
if [ "$ready" != 1 ]; then
  printf 'the instance on %s never answered, see /tmp/nudge-chat-port-%s.log\n' "$NUDGE_PORT" "$THEME" >&2
  exit 1
fi

python3 "$WORKTREE/rust/tools/mint-port-token.py" "http://localhost:$NUDGE_PORT" "$TOKEN_FILE"
python3 - "$TOKEN_FILE" "$CREDS" <<'PY'
import json
import sys

state = json.load(open(sys.argv[1]))
json.dump({"token": state["token"], "workspaceId": state["workspaceId"]}, open(sys.argv[2], "w"))
print("creds written", sys.argv[2])
PY

NUDGE_CHAT_CREDS="$(cat "$CREDS")" node "$WORKTREE/rust/parity/chat/capture-chat.mjs" \
  side=port origin="http://127.0.0.1:$NUDGE_PORT" theme=$THEME out=$OUT routes=$ROUTES

NUDGE_CHAT_CREDS="$(cat "$CREDS")" python3 "$WORKTREE/rust/parity/chat/probe-ops.py" \
  port "$TOKEN_FILE" "$OUT/ops-port-$THEME.json" "http://127.0.0.1:$NUDGE_PORT" \
  "$WORKTREE/rust/parity/chat/ops-documents.json"

kill "$SERVER_PID" 2>/dev/null || true
echo "stopped $SERVER_PID"
