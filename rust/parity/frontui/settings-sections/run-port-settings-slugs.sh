#!/usr/bin/env sh
# Measures the PORT side of the CC-14/CC-15 premise with the exact probe that produced the reference table
# (rust/tools/capture-show-page.mjs, CAPTURE_ROOT_EXPR=document.body, CAPTURE_SKIP_CLICK=1), so the six
# slugs are scored like-for-like against the reference's 1142 nodes / 2256 characters / no headings.
# The control /settings/profile is captured in the same round on purpose: a fallback page can only be
# identified as a fallback next to a page that really is a settings screen.
#
# Boots the lane's already-built server on the port it owns (3093) and kills it by PID, never by binary
# path — the two front-ui worktrees share /tmp/nudge-target-front-ui and a path kill took the other
# lane's :3093 down.
set -eu

ROOT=$(cd "$(dirname "$0")/../../../.." && pwd)
DIR=$(cd "$(dirname "$0")" && pwd)
BIN=${BIN:-/tmp/nudge-target-front-ui/debug/nudge-server}
DIST=${DIST:-$ROOT/rust/crates/front-app/dist}
ENV_FILE=${NUDGE_MEASURE_ENV:-/tmp/nudge-server-ui-parity.env}
PORT=${UI_PARITY_PORT:-3093}
DB=nudge_ui_parity
SLUGS=${SLUGS:-profile workflows ai-templates emails roles zz-not-a-section}
# The bare /settings route is captured on BOTH sides in the same round because it is the case the port's
# redirect exists for: an empty rest must land on the first permitted section, while a non-empty unknown
# one is what the reference answers with its not-found shape. Without this control the two cases cannot be
# told apart in resolve_settings_section, and a fix that renders not-found for both would break /settings.
REF_ORIGIN=$(python3 -c "import json;print(json.load(open('/tmp/nudge-ref-creds.json'))['origin'])")

[ -x "$BIN" ] || { echo "BIN_MISSING=$BIN"; exit 3; }
[ -r "$DIST/index.html" ] || { echo "DIST_MISSING=$DIST"; exit 3; }
if lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t >/dev/null 2>&1; then
  echo "PORT_BUSY=$PORT pid=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t | tr '\n' ' ')"
  exit 1
fi

skew_log=/tmp/fui-settings-skew.log
# Dist-vs-source only: the origin probe belongs after the boot below, because nothing is listening yet here
# and a live-HTML read that fails prints HTML_LINKED_BUNDLE=none, which is indistinguishable from a page that
# genuinely links no hashed stylesheet.
sh "$ROOT/rust/parity/frontui/check-served-bundle.sh" > "$skew_log" 2>&1 || true
grep -E '^(DIST=|SERVED_BUNDLE_STALE=|PROBE\[)' "$skew_log" || echo "SKEW_STAMPS_MISSING=1"

set -a
. "$ENV_FILE"
set +a
# shellcheck source=/dev/null
. "$ROOT/rust/tools/pg-shared.sh"
PG_DATABASE_URL=$(nudge_pg_url "$DB")
if REDIS_URL=$(nudge_redis_url_live); then
  export PG_DATABASE_URL REDIS_URL
else
  echo "REDIS_UNREACHABLE=no redis answered. Not a code verdict."
  exit 3
fi
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) : ;;
  '') echo "ENV_APP_SECRET_MISMATCH=no /tmp env file signs $DB's key."
     exit 3 ;;
  *) APP_SECRET=$(nudge_env_value "$secret_env" APP_SECRET)
     [ -n "$APP_SECRET" ] || { echo "ENV_APP_SECRET_ADOPT_FAILED=$secret_env"; exit 3; }
     export APP_SECRET ;;
esac

SERVER_LOG=/tmp/fui-settings-server.log
NODE_PORT="$PORT" \
SERVER_URL="http://127.0.0.1:$PORT" \
FRONTEND_URL="http://localhost:$PORT" \
NUDGE_FRONTEND_DIST="$DIST" \
SKIP_MIGRATIONS=true \
"$BIN" > "$SERVER_LOG" 2>&1 &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT INT TERM

ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/healthz"; then
    owners=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
    case " $owners" in
      *" $SERVER_PID "*) ready=1 ;;
      *) echo "PORT_OWNER_MISMATCH expected=$SERVER_PID got=$owners"; exit 1 ;;
    esac
    break
  fi
  sleep 2
done
[ "$ready" = 1 ] || { echo "PORT_READY=0"; tail -12 "$SERVER_LOG"; exit 1; }
echo "PORT_READY=1 PID=$SERVER_PID"
sh "$ROOT/rust/parity/frontui/check-served-bundle.sh" "http://127.0.0.1:$PORT" 2>&1 \
  | grep -E '^(HTML_LINKED_BUNDLE=|LIVE_SERVED)' || echo "LIVE_BUNDLE_PROBE_MISSING=1"

TOKEN_FILE=/tmp/fui-settings-port-token.json
python3 "$ROOT/rust/tools/mint-port-token.py" "http://127.0.0.1:$PORT" "$TOKEN_FILE" \
  || { echo "TOKEN_MINT_RC=$?"; exit 3; }
echo "TOKEN_MINT_RC=0"

for slug in $SLUGS; do
  CAPTURE_TARGET=nudge CAPTURE_ORIGIN="http://127.0.0.1:$PORT" CAPTURE_TOKEN_FILE="$TOKEN_FILE" \
  CAPTURE_ROUTE="/settings/$slug" CAPTURE_MODE=html CAPTURE_SKIP_CLICK=1 CAPTURE_ROW=Settings \
  CAPTURE_ROOT_EXPR="document.body" \
  CAPTURE_OUT="$DIR/port-settings-$slug.json" \
    node "$ROOT/rust/tools/capture-show-page.mjs" > "$DIR/port-settings-$slug.log" 2>&1 \
    || echo "probe_rc=$? slug=$slug"
  # Every slug is re-captured on the reference inside the same round rather than compared against the
  # 22:46Z files: the fallback shape embeds the record list ("All Companies · 599"), so a row-count drift
  # between the two capture times would change the node count on one side only and look like a divergence.
  CAPTURE_TARGET=reference CAPTURE_ORIGIN="$REF_ORIGIN" CAPTURE_ROUTE="/settings/$slug" \
  CAPTURE_MODE=html CAPTURE_SKIP_CLICK=1 CAPTURE_ROW=Settings CAPTURE_ROOT_EXPR="document.body" \
  CAPTURE_OUT="$DIR/ref2-settings-$slug.json" \
    node "$ROOT/rust/tools/capture-show-page.mjs" > "$DIR/ref2-settings-$slug.log" 2>&1 \
    || echo "ref_probe_rc=$? slug=$slug"
  echo "captured=$slug"
done

CAPTURE_TARGET=nudge CAPTURE_ORIGIN="http://127.0.0.1:$PORT" CAPTURE_TOKEN_FILE="$TOKEN_FILE" \
CAPTURE_ROUTE="/settings" CAPTURE_MODE=html CAPTURE_SKIP_CLICK=1 CAPTURE_ROW=Settings CAPTURE_ROOT_EXPR="document.body" \
CAPTURE_OUT="$DIR/port-settings-root.json" \
  node "$ROOT/rust/tools/capture-show-page.mjs" > "$DIR/port-settings-root.log" 2>&1 \
  || echo "probe_rc=$? slug=root"
echo "captured=root"

CAPTURE_TARGET=reference CAPTURE_ORIGIN="$REF_ORIGIN" CAPTURE_ROUTE="/settings" CAPTURE_MODE=html \
CAPTURE_SKIP_CLICK=1 CAPTURE_ROW=Settings CAPTURE_ROOT_EXPR="document.body" \
CAPTURE_OUT="$DIR/ref2-settings-root.json" \
  node "$ROOT/rust/tools/capture-show-page.mjs" > "$DIR/ref2-settings-root.log" 2>&1 \
  || echo "ref_probe_rc=$? slug=ref-root"
echo "captured=ref-root"

python3 "$DIR/score-slugs.py" "$DIR" ref- ref2- port-
