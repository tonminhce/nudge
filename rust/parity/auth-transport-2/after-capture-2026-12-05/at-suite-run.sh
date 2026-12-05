#!/bin/sh
# Boot THIS lane's binary (BIN from the caller, never the main checkout's target) on $PORT,
# run rust/tools/auth-e2e.sh against it, stop. $1 = RUN_LABEL.
set -u
LABEL="${1:?usage: at-suite-run.sh <label>}"
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
BIN="${BIN:?set BIN to the lane target binary}"
PORT="${PORT:-3000}"
BOOT_LOG="/tmp/e2e-boot-$LABEL.log"
SUITE_LOG="/tmp/e2e-suite-$LABEL.log"
# shellcheck source=/dev/null
. "$WT/rust/tools/pg-shared.sh"
DB=nudge_ui_parity
PG_DATABASE_URL=$(nudge_pg_url "$DB")
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE"; exit 3; }
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) echo "ENV_APP_SECRET=current env file" ;;
  '') echo "ENV_APP_SECRET_MISMATCH=no env file signs $DB"; exit 3 ;;
  *) . "$secret_env"; echo "ENV_APP_SECRET_ADOPTED=$secret_env" ;;
esac
if lsof -nP -iTCP:$PORT -sTCP:LISTEN -t >/dev/null 2>&1; then echo "PORT_BUSY=$PORT"; exit 1; fi
[ -x "$BIN" ] || { echo "BIN_NOT_EXECUTABLE=$BIN"; exit 1; }
set -a
NODE_PORT=$PORT SERVER_URL="http://localhost:$PORT" FRONTEND_URL="http://localhost:$PORT" \
NUDGE_FRONTEND_DIST=$WT/rust/crates/front-app/dist SKIP_MIGRATIONS=true NODE_ENV=development \
PG_DATABASE_URL=$PG_DATABASE_URL REDIS_URL=$REDIS_URL APP_SECRET=$APP_SECRET \
  "$BIN" > "$BOOT_LOG" 2>&1 &
BOOT_PID=$!
trap 'kill $BOOT_PID 2>/dev/null || true' EXIT INT TERM
ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/metadata"; then ready=1; break; fi
  sleep 2
done
echo "BOOT_READY=$ready BOOT_PID=$BOOT_PID BIN=$BIN"
[ "$ready" = 1 ] || { tail -8 "$BOOT_LOG"; exit 1; }
BASE="http://127.0.0.1:$PORT" E2E_DATABASE_URL="$PG_DATABASE_URL" SUFFIX="$(date +%H%M%S)" \
  bash "$WT/rust/tools/auth-e2e.sh" > "$SUITE_LOG" 2>&1
echo "SUITE_RC=$?"
tail -2 "$SUITE_LOG"
grep -c '^FAIL' "$SUITE_LOG" | xargs echo "fail_lines="
grep '^FAIL' "$SUITE_LOG" | head -20
kill $BOOT_PID 2>/dev/null || true
wait $BOOT_PID 2>/dev/null || true
echo "BOOT_STOPPED=1"
echo "SUITE_RUN_DONE"
