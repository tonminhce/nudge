#!/bin/sh
# Re-measure the /metadata operation-kind surface with the branch build.
#
# The instance serves on NUDGE_PORT so it never touches the server another lane holds on 3000,
# and the differ writes its own dated artifact instead of overwriting the shared baseline.
set -e

WORKTREE=$(cd "$(dirname "$0")/../../.." && pwd)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/tmp/nudge-meta-op-kind-target}
NUDGE_PORT=${NUDGE_PORT:-3010}
RUN_LABEL=${RUN_LABEL:-2026-12-02-opkind}
BIN="$CARGO_TARGET_DIR/debug/nudge-server"

cd "$WORKTREE/rust"
cargo build -j 2 -p nudge-server --bins

if curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$NUDGE_PORT/metadata"; then
  printf 'port %s is already served by another instance, pick NUDGE_PORT\n' "$NUDGE_PORT" >&2
  exit 1
fi

set -a
. /tmp/nudge-server.env
set +a

FRONTEND_DIST=${NUDGE_FRONTEND_DIST:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/dist}

NODE_PORT=$NUDGE_PORT \
SERVER_URL="http://127.0.0.1:$NUDGE_PORT" \
FRONTEND_URL="http://localhost:$NUDGE_PORT" \
NUDGE_FRONTEND_DIST="$FRONTEND_DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > /tmp/nudge-opkind-server.log 2>&1 &
SERVER_PID=$!
echo "server pid $SERVER_PID on $NUDGE_PORT"
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT INT TERM

for attempt in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$NUDGE_PORT/metadata"; then
    break
  fi
  sleep 2
done
if ! curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$NUDGE_PORT/metadata"; then
  printf 'the instance on %s never answered, see /tmp/nudge-opkind-server.log\n' "$NUDGE_PORT" >&2
  kill "$SERVER_PID" 2>/dev/null || true
  exit 1
fi
if ! kill -0 "$SERVER_PID" 2>/dev/null; then
  printf 'the instance %s died, see /tmp/nudge-opkind-server.log\n' "$SERVER_PID" >&2
  tail -5 /tmp/nudge-opkind-server.log >&2
  exit 1
fi

cd "$WORKTREE"
python3 rust/tools/mint-port-token.py "http://localhost:$NUDGE_PORT" "/tmp/nudge-token-opkind.json"

# The 2026-12-02 baseline instance serves the built app shell, so the instance above carries
# NUDGE_FRONTEND_DIST: without it every path the shell answers lands in route-missing.
REPO_ROOT="$WORKTREE" \
PORT_ORIGIN="http://127.0.0.1:$NUDGE_PORT" \
PORT_TOKEN_FILE="/tmp/nudge-token-opkind.json" \
RUN_DATE="$RUN_LABEL" \
python3 rust/tools/api-surface-diff.py

kill "$SERVER_PID" 2>/dev/null || true
echo "stopped $SERVER_PID"
