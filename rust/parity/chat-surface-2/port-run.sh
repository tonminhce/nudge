#!/bin/sh
# Port-half capture for the chat-surface DOM pair: serve THIS worktree's trunk bundle on a
# dedicated instance, then run the same passes as the reference leg (core / hash / named / bar / kf)
# with the same instrument, so the two halves are measured by one code path.
#
# The canonical harness owns port 3040, so this instance takes NUDGE_PORT (default 3041) and never
# starts the harness. This lane touches no server code, so the binary is main's warm build; the
# bundle under test is always this worktree's dist. The mutation guard stays enabled on the port
# too: that is what makes the "no live run observable" condition symmetric across both halves.
set -e

WORKTREE=$(cd "$(dirname "$0")/../../.." && pwd)
# 3080 is this lane's assigned parity instance; the canonical harness owns 3040 and is never
# started from here.
NUDGE_PORT=${NUDGE_PORT:-3080}
BIN=${NUDGE_BIN:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/target/debug/nudge-server}
DIST=${NUDGE_FRONTEND_DIST:-$WORKTREE/rust/crates/front-app/dist}
DIR="$WORKTREE/rust/parity/chat-surface-2"
ORIGIN="http://127.0.0.1:$NUDGE_PORT"
TOKEN_FILE=/tmp/nudge-token-chat-surface-2.json
CREDS_FILE=/tmp/nudge-port-creds-chat-surface-2.json
UUID=/chat/00000000-0000-4000-8000-000000000000
CORE_ROUTES="/chat,$UUID,/inbox,/agents,/settings/ai,/settings/ai/models"
HASH_ROUTES="/settings/ai#mcp,/settings/ai#models,/settings/ai#skills,/settings/ai#tools,/settings/ai#usage,/settings/ai#overview"
PATHS_ROUTES="/settings/ai,/settings/ai/models,/settings/ai/skills,/settings/ai/tools,/settings/ai/usage"
NAMED_ROUTES="/chat,$UUID,/settings/ai#mcp"
# The port token lives ~30 min, so it is minted per theme, not once per run.
THEME_FILTER=${THEME:-"light dark"}
ONLY=${ONLY:-"core hash named bar"}

for tool in curl node python3; do
  command -v "$tool" >/dev/null || { printf 'missing %s\n' "$tool" >&2; exit 3; }
done
[ -x "$BIN" ] || { printf 'no nudge-server binary at %s\n' "$BIN" >&2; exit 1; }
[ -f "$DIST/index.html" ] || { printf 'no bundle at %s, run rust/tools/build-frontend.sh\n' "$DIST" >&2; exit 1; }
if curl -s -o /dev/null --max-time 2 "$ORIGIN/metadata"; then
  printf 'port %s is already served, pick NUDGE_PORT\n' "$NUDGE_PORT" >&2
  exit 1
fi

set -a
. /tmp/nudge-server.env
set +a

NODE_PORT=$NUDGE_PORT \
SERVER_URL="$ORIGIN" \
FRONTEND_URL="http://localhost:$NUDGE_PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > /tmp/cs2-port-server.log 2>&1 &
SERVER_PID=$!
echo "server pid $SERVER_PID on $NUDGE_PORT dist=$DIST"
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT INT TERM

ready=0
for attempt in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "$ORIGIN/metadata"; then
    ready=1
    break
  fi
  sleep 2
done
[ "$ready" = 1 ] || { printf 'the instance never answered, see /tmp/cs2-port-server.log\n' >&2; exit 1; }

mint() {
  python3 "$WORKTREE/rust/tools/mint-port-token.py" "$ORIGIN" "$TOKEN_FILE"
  python3 - "$TOKEN_FILE" "$CREDS_FILE" <<'PY'
import json
import sys

state = json.load(open(sys.argv[1]))
json.dump({"token": state["token"], "workspaceId": state["workspaceId"]}, open(sys.argv[2], "w"))
print("port creds written", sys.argv[2])
PY
  NUDGE_CHAT_CREDS="$(cat "$CREDS_FILE")"
  export NUDGE_CHAT_CREDS
}

run() {
  theme=$1
  label=$2
  shift 2
  out="/tmp/cs2-port-$theme-$label"
  echo "---- $theme/$label"
  set +e
  node "$DIR/capture-ai-ref.mjs" side=port origin="$ORIGIN" theme="$theme" label="$label" out="$out" docOps="${DOC_OPS:-}" "$@"
  rc=$?
  set -e
  echo "CAPTURE_${theme}_${label}_RC=$rc"
}

for theme in $THEME_FILTER; do
  mint
  for label in $ONLY; do
    case "$label" in
      core) run "$theme" core type=1 maxTargets=12 routes="$CORE_ROUTES" ;;
      hash) run "$theme" hash maxTargets=0 routes="$HASH_ROUTES" ;;
      paths) run "$theme" paths maxTargets=0 routes="$PATHS_ROUTES" ;;
      named) run "$theme" named named=1 maxTargets=0 routes="$NAMED_ROUTES" ;;
      # Single-target named leg: the full `named` order ends on an /objects route (a Home
      # activation redirects there), and the port mounts its side-panel trigger only in the chat
      # view, so the style contract has to be read before anything moves the page.
      menu) run "$theme" menu named=1 maxTargets=0 routes="/chat" namedSel='header-command-menu=[data-testid="page-header-side-panel-button"]' ;;
      bar) run "$theme" bar routes=- tabs=mcp ;;
      kf) run "$theme" kf keyframes=1 maxTargets=0 type=0 routes="/chat,$UUID" ;;
      typing) run "$theme" typing type=1 maxTargets=0 routes="/chat,$UUID" ;;
      rules) run "$theme" rules rules=1 maxTargets=0 type=0 routes="/chat" ;;
    esac
  done
done

kill "$SERVER_PID" 2>/dev/null || true
echo "PORT_CAPTURE_DONE"
