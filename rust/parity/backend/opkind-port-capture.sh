#!/bin/sh
set -e
WORKTREE=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$WORKTREE"
: "${CARGO_TARGET_DIR:=/tmp/nudge-meta-op-kind-target}"
: "${OPKIND_PORT:=3011}"
: "${OPKIND_PORT_ORIGIN:=http://127.0.0.1:$OPKIND_PORT}"
: "${OPKIND_TOKEN_FILE:=/tmp/nudge-token-opkind.json}"
: "${OPKIND_ARTIFACT:=rust/parity/backend/metadata-operation-kind-port-2026-12-02.json}"
set -a
. /tmp/nudge-server.env
set +a
: "${NODE_PORT:=$OPKIND_PORT}"
export NODE_PORT="$OPKIND_PORT"
export SERVER_URL="$OPKIND_PORT_ORIGIN"
export FRONTEND_URL="http://localhost:$OPKIND_PORT"
export NUDGE_FRONTEND_DIST="${NUDGE_FRONTEND_DIST:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/dist}"
export SKIP_MIGRATIONS=true
if curl -s -o /dev/null --max-time 2 "$OPKIND_PORT_ORIGIN/metadata"; then
  echo "port $OPKIND_PORT is already served by another instance, pick OPKIND_PORT" >&2
  exit 1
fi
"$CARGO_TARGET_DIR/debug/nudge-server" > /tmp/nudge-opkind-port.log 2>&1 &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT INT TERM
READY=0
for _ in $(seq 1 90); do
  if curl -fsS -o /dev/null "$OPKIND_PORT_ORIGIN/metadata" 2>/dev/null; then READY=1; break; fi
  sleep 1
done
[ "$READY" = 1 ] || { echo "port instance never answered $OPKIND_PORT_ORIGIN/metadata"; tail -20 /tmp/nudge-opkind-port.log; exit 1; }
python3 rust/tools/mint-port-token.py "http://localhost:$OPKIND_PORT" "$OPKIND_TOKEN_FILE"
OPERATION_KIND_ORIGIN="$OPKIND_PORT_ORIGIN/metadata" \
OPERATION_KIND_HOST="127.0.0.1:$OPKIND_PORT" \
OPERATION_KIND_SKIP_INTROSPECTION=1 \
  python3 rust/parity/backend/metadata-operation-kind-probe.py "$OPKIND_TOKEN_FILE" "$OPKIND_ARTIFACT"
