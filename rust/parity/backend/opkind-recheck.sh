#!/bin/sh
# Re-measure the /metadata operation-kind surface with the branch build.
#
# The instance serves on NUDGE_PORT so it never touches the server another lane holds on 3000,
# and the differ writes its own dated artifact instead of overwriting the shared baseline.
set -e

WORKTREE=$(cd "$(dirname "$0")/../.." && pwd)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/nudge-meta-op-kind-target}
NUDGE_PORT=${NUDGE_PORT:-3010}
RUN_LABEL=${RUN_LABEL:-2026-12-02-opkind}
BIN="$CARGO_TARGET_DIR/debug/nudge-server"

cd "$WORKTREE/rust"
cargo build -j 2 -p nudge-server --bins

set -a
. /tmp/nudge-server.env
set +a

NODE_PORT=$NUDGE_PORT \
SERVER_URL="http://127.0.0.1:$NUDGE_PORT" \
FRONTEND_URL="http://localhost:$NUDGE_PORT" \
SKIP_MIGRATIONS=true \
"$BIN" > /tmp/nudge-opkind-server.log 2>&1 &
SERVER_PID=$!
echo "server pid $SERVER_PID on $NUDGE_PORT"

for attempt in 1 2 3 4 5 6 7 8 9 10; do
  if curl -s -o /dev/null "http://127.0.0.1:$NUDGE_PORT/healthz" 2>/dev/null; then
    break
  fi
  sleep 2
done

cd "$WORKTREE"
python3 rust/tools/mint-port-token.py "http://localhost:$NUDGE_PORT" "/tmp/nudge-token-opkind.json"

REPO_ROOT="$WORKTREE" \
PORT_ORIGIN="http://127.0.0.1:$NUDGE_PORT" \
PORT_TOKEN_FILE="/tmp/nudge-token-opkind.json" \
RUN_DATE="$RUN_LABEL" \
python3 rust/tools/api-surface-diff.py

kill "$SERVER_PID"
echo "stopped $SERVER_PID"
