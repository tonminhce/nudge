#!/bin/sh
# Boot this lane's build on the port the suite's origin literals expect, run the auth legs, stop.
#
# The DB this runs on (nudge_ui_parity) is shared with the ledger instrument and other lanes, and a peer
# `nudge_pg_recreate` mid-suite produces dozens of red legs that are not code verdicts (observed
# 2026-12-05: a peer dropped the schema between the sign-up and the activation legs, so the boot log filled
# with "terminating connection due to administrator command" and the suite reported 378 checks / 62
# failures against an empty database). So the run stamps the schema shape before, mid and after, and
# prints ENV_EVENT=1 only when the core tables or the workspace schemas SHRANK (or the server logged an
# admin-side kill) - a growing schema count is the suite's own sign-ups, so it must not void the verdict.
#
# Measured on 2026-12-06: the pre-drop tip ran this suite at 419 checks / 18 failures
# (/tmp/at-chain5-2026-12-05.log) and the post-drop tree at 447 / 18 with an identical FAIL label set, so
# the residual 18 are a pre-existing lane condition, not fallout from the route removal.
#
# $1 = RUN_LABEL, $2 = optional script path (defaults to the whole auth-e2e.sh suite).
set -u
LABEL="${1:?usage: drop4-suite-run.sh <label> [script]}"
TARGET="${2:-}"
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
BIN=$WT/rust/target/debug/nudge-server
BOOT_LOG="/tmp/drop4-boot-$LABEL.log"
SUITE_LOG="/tmp/drop4-suite-$LABEL.log"
PORT=3000
# shellcheck source=/dev/null
. "$WT/rust/tools/pg-shared.sh"
DB=nudge_ui_parity
PG_DATABASE_URL=$(nudge_pg_url "$DB")
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE"; exit 3; }

schema_shape() {
  nudge_psql "$DB" -tAc \
    "select (select count(*) from information_schema.tables where table_schema='core')
            || '/' || (select count(*) from information_schema.schemata where schema_name like 'workspace%')" \
    2>/dev/null | tr -d '[:space:]'
}

secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  CURRENT) echo "ENV_APP_SECRET=current env file" ;;
  '') echo "ENV_APP_SECRET=adopt-boot-default" ;;
  *) . "$secret_env"; echo "ENV_APP_SECRET_ADOPTED=$secret_env" ;;
esac
# The adopted env file is a peer lane's boot environment and may name a different database, and the
# server line below re-exports these names from the shell rather than from the file, so re-assert
# them here after the sourcing. Without this the boot dies on the peer's missing database and the
# suite reports nothing.
PG_DATABASE_URL=$(nudge_pg_url "$DB")
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE"; exit 3; }
if lsof -nP -iTCP:$PORT -sTCP:LISTEN -t >/dev/null 2>&1; then echo "PORT_BUSY=$PORT"; exit 1; fi
nudge_pg_up || { echo "DB_STATE=unreachable"; exit 3; }

# An empty schema needs the boot itself to build it, so migrations are only skipped when the shape is there.
PRE_SHAPE="$(schema_shape)"
MIGRATE=false
case "$PRE_SHAPE" in
  '' | 0/*) MIGRATE=true ;;
esac
echo "DB_STATE=reachable DB=$DB SCHEMA_PRE=$PRE_SHAPE MIGRATE=$MIGRATE"
echo "BIN=$BIN BIN_MTIME=$(stat -f '%Sm' -t '%Y-%m-%dT%H:%M:%S' "$BIN" 2>/dev/null)"

set -a
[ "$MIGRATE" = true ] && SKIP_MIGRATIONS=false || SKIP_MIGRATIONS=true
NODE_PORT=$PORT SERVER_URL="http://localhost:$PORT" FRONTEND_URL="http://localhost:$PORT" \
NUDGE_FRONTEND_DIST=$WT/rust/crates/front-app/dist SKIP_MIGRATIONS=$SKIP_MIGRATIONS NODE_ENV=development \
PG_DATABASE_URL=$PG_DATABASE_URL REDIS_URL=$REDIS_URL APP_SECRET=${APP_SECRET:-nudge-dev-secret} \
  "$BIN" > "$BOOT_LOG" 2>&1 &
BOOT_PID=$!
trap 'kill $BOOT_PID 2>/dev/null || true' EXIT INT TERM
ready=0
for _ in $(seq 1 30); do
  if curl -s -o /dev/null --max-time 3 "http://127.0.0.1:$PORT/metadata"; then ready=1; break; fi
  sleep 2
done
echo "BOOT_READY=$ready BOOT_PID=$BOOT_PID"
[ "$ready" = 1 ] || { tail -8 "$BOOT_LOG"; exit 1; }
MID_SHAPE="$(schema_shape)"
echo "SCHEMA_MID=$MID_SHAPE WS_ROWS=$(nudge_psql "$DB" -tAc 'select count(*) from core.workspace' 2>/dev/null | tr -d '[:space:]')"
[ -n "$MID_SHAPE" ] || { echo "SCHEMA_ABSENT_MID_RUN - the database was dropped, this is not a code verdict"; exit 4; }

RUN_TARGET="$TARGET"
[ -n "$RUN_TARGET" ] || RUN_TARGET="$WT/rust/tools/auth-e2e.sh"
BASE="http://127.0.0.1:$PORT" E2E_DATABASE_URL="$PG_DATABASE_URL" SUFFIX="$(date +%H%M%S)" \
  bash "$RUN_TARGET" > "$SUITE_LOG" 2>&1
echo "SUITE_RC=$?"
tail -2 "$SUITE_LOG"
grep -c '^FAIL' "$SUITE_LOG" | xargs echo "fail_lines="
POST_SHAPE="$(schema_shape)"
DB_ADMIN_KILLS=$(grep -c 'terminating connection due to administrator command' "$BOOT_LOG")
echo "SCHEMA_POST=$POST_SHAPE DB_ADMIN_KILL_LINES=$DB_ADMIN_KILLS"
# Every sign-up and workspace-creation leg founds a new schema, so a HIGHER workspace count is the suite
# doing its job. Only a LOSS (a peer recreate) or a vanishing shape makes the run unreadable.
post_core="${POST_SHAPE%%/*}"; post_ws="${POST_SHAPE##*/}"
mid_core="${MID_SHAPE%%/*}"; mid_ws="${MID_SHAPE##*/}"
env_event=0
case "$POST_SHAPE" in '' | *[!0-9/]* | /* | */) env_event=1 ;; esac
[ "$post_core" -lt "$mid_core" ] 2>/dev/null && env_event=1
[ "$post_ws" -lt "$mid_ws" ] 2>/dev/null && env_event=1
[ "$DB_ADMIN_KILLS" != 0 ] && env_event=1
if [ "$env_event" = 1 ]; then
  echo "ENV_EVENT=1 - the core tables or workspace schemas shrank, or the server killed connections, during the run: NOT a code verdict"
else
  echo "ENV_EVENT=0 CORE_TABLES=$post_core WS_SCHEMAS=$mid_ws->$post_ws"
fi
kill $BOOT_PID 2>/dev/null || true
wait $BOOT_PID 2>/dev/null || true
echo "BOOT_STOPPED=1"
grep '^FAIL' "$SUITE_LOG" | head -40
echo "SUITE_RUN_DONE"
