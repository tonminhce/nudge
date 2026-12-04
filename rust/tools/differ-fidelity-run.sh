#!/bin/sh
# Drive the API-surface differ against a dedicated instance of the current build.
#
# The instance carries NUDGE_FRONTEND_DIST so the REST leg sees the same app-shell
# behaviour the merged baseline was measured with, and the run lands in its own artifact
# pair instead of overwriting the shared one.
set -e

WORKTREE=$(cd "$(dirname "$0")/../.." && pwd)
NUDGE_PORT=${NUDGE_PORT:-3021}
RUN_LABEL=${RUN_LABEL:-2026-12-03-differ-fidelity}
OUT=${OUT_DIR:-$WORKTREE/rust/parity/backend}
BIN=${NUDGE_BIN:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/target/debug/nudge-server}
DIST=${NUDGE_FRONTEND_DIST:-/Users/tonminh-mac/Documents/GitHub/nudge/rust/crates/front-app/dist}
TOKEN_FILE=${PORT_TOKEN_FILE_TMP:-/tmp/nudge-token-differ.json}
REF_TOKEN_FILE=${REF_TOKEN_FILE_TMP:-/tmp/ref-token-creds.json}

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
"$BIN" > "/tmp/nudge-differ-$RUN_LABEL.log" 2>&1 &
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
  printf 'the instance on %s never answered, see /tmp/nudge-differ-%s.log\n' "$NUDGE_PORT" "$RUN_LABEL" >&2
  exit 1
fi

python3 "$WORKTREE/rust/tools/mint-port-token.py" "http://localhost:$NUDGE_PORT" "$TOKEN_FILE"
python3 "$WORKTREE/rust/tools/mint-reference-token.py" /tmp/nudge-ref-creds.json "$REF_TOKEN_FILE"

# Server-free proof that each leg changes a decision rather than a wording. It runs against the
# pinned upstream sources and the captured probe bodies, so it must pass before the two-sided run
# is worth anything. DIFF_FRAMING_CAP sizes the framing sample.
python3 "$WORKTREE/rust/tools/api-surface-diff.py" --differ-fidelity-selftest
python3 "$WORKTREE/rust/tools/api-surface-diff.py" --route-selftest
python3 "$WORKTREE/rust/tools/api-surface-diff.py" --dispatch-clear-selftest

# The generated ledger block goes to its own artifact file, not to rust/UI_PARITY.md: the shared
# copy is rewritten by other lanes while this run is in flight, and a block rendered from a stale
# tree reads as a measurement of the merged one. SYNC_UI_PARITY=1 aims the sync at the repo copy,
# which is what a run against the merged tree wants. The artifact is seeded with the markers so
# sync_ui_parity replaces the block instead of appending another copy of it.
if [ "${SYNC_UI_PARITY:-0}" = 1 ]; then
  LEDGER_TARGET="$WORKTREE/rust/UI_PARITY.md"
else
  LEDGER_TARGET="$OUT/api-surface-diff-$RUN_LABEL-ui-parity-block.md"
  if [ ! -e "$LEDGER_TARGET" ]; then
    printf '<!-- BEGIN GENERATED api-surface-diff -->\n<!-- END GENERATED api-surface-diff -->\n' \
      > "$LEDGER_TARGET"
  fi
fi

REPO_ROOT="$WORKTREE" \
OUT_DIR="$OUT" \
PORT_ORIGIN="http://127.0.0.1:$NUDGE_PORT" \
PORT_TOKEN_FILE="$TOKEN_FILE" \
REF_TOKEN_FILE="$REF_TOKEN_FILE" \
RUN_DATE="$RUN_LABEL" \
UI_PARITY_MD="$LEDGER_TARGET" \
DIFF_FRAMING_CAP="${DIFF_FRAMING_CAP:-12}" \
python3 "$WORKTREE/rust/tools/api-surface-diff.py"

kill "$SERVER_PID" 2>/dev/null || true
echo "stopped $SERVER_PID"
