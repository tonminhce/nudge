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

# The env file is a mutable /tmp artifact: it has been seen carrying PG_DATABASE_URL for the Homebrew server
# on :5444, where no parity database exists, and a REDIS_URL for a port nothing binds. The instance this
# script measures through is therefore pointed at the single sanctioned Postgres (AGENTS.md), keeping only
# the database name from the file, and at a redis that actually answers.
. "$(dirname "$0")/pg-shared.sh"
differ_db="${PG_DATABASE_URL##*/}"
case "$differ_db" in
  "$nudge_parity_db" | "$nudge_harness_db") : ;;
  *) differ_db="$nudge_parity_db" ;;
esac
PG_DATABASE_URL=$(nudge_pg_url "$differ_db")
REDIS_URL=$(nudge_redis_url_live) || {
  printf 'no redis answered on the env URL or 127.0.0.1:6379\n' >&2
  exit 3
}
export PG_DATABASE_URL REDIS_URL
echo "instance database=$differ_db redis=$REDIS_URL"

# The database is signed by whichever APP_SECRET provisioned it (core.signingKey stores the private
# key in an enc:v2 envelope keyed by that secret's fingerprint). Booting with a different one makes
# /auth/sign-up answer 500 `no encryption key matches the envelope key id`, and the differ then
# measures a workspace that has nothing in it.
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) : ;;
  '')
    printf 'no /tmp env file carries the APP_SECRET whose fingerprint matches %s core.signingKey: sign-up will 500. Boot with the secret that provisioned the database, or re-provision it.\n' "$differ_db" >&2
    exit 3
    ;;
  *)
    APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
    if [ -z "$APP_SECRET" ]; then
      printf 'APP_SECRET could not be read from %s\n' "$secret_env" >&2
      exit 3
    fi
    export APP_SECRET
    printf 'instance APP_SECRET taken from %s (it signed %s)\n' "$secret_env" "$differ_db"
    ;;
esac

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

# The token is minted for whatever email the creds file carries, and the differ's record legs filter by
# the workspace that email owns. When the fixture seeded a different workspace the ports disagree and the
# ledger reads an empty workspace, so both halves of a measurement take the same identity file.
nudge_ledger_creds > /dev/null || true
echo "instance creds=${NUDGE_PARITY_CREDS:-/tmp/nudge-parity-creds.json}"

python3 "$WORKTREE/rust/tools/mint-port-token.py" "http://localhost:$NUDGE_PORT" "$TOKEN_FILE"
python3 "$WORKTREE/rust/tools/mint-reference-token.py" /tmp/nudge-ref-creds.json "$REF_TOKEN_FILE"

# Server-free proof that each leg changes a decision rather than a wording. It runs against the
# pinned upstream sources and the captured probe bodies, so it must pass before the two-sided run
# is worth anything. DIFF_FRAMING_CAP sizes the framing sample.
python3 "$WORKTREE/rust/tools/api-surface-diff.py" --differ-fidelity-selftest
python3 "$WORKTREE/rust/tools/api-surface-diff.py" --route-selftest
python3 "$WORKTREE/rust/tools/api-surface-diff.py" --dispatch-clear-selftest
python3 "$WORKTREE/rust/tools/api-surface-diff.py" --introspection-selftest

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
