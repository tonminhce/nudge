#!/bin/sh
# workflow-tier lane: boot the port server against the one shared Postgres's parity database on a
# free lane port, then mint a token so the re-measure instrument can ask the port the same
# introspection questions it asks the reference. Modelled on the tracked ledger instrument's boot
# idiom (measure-batch-ledger.sh): the database url and the redis url come from pg-shared.sh rather
# than from the hand-written /tmp env file, and the APP_SECRET is the one that signed this
# database's core.signingKey.
#
# usage: sh rust/parity/workflow/boot-port-server.sh
set -u
RUST_DIR=$(CDPATH= cd -- "$(dirname "$0")/../.." && pwd)
BIN=${WF_TIER_BIN:-/tmp/nudge-target-workflow-tier/debug/nudge-server}
CREDS=${WF_TIER_CREDS:-/tmp/nudge-ledger-creds.json}
TOKEN_OUT=${WF_TIER_TOKEN_OUT:-/tmp/wf-tier-port-token.json}
PID_FILE=/tmp/wf-tier-port.pid
PORT_FILE=/tmp/wf-tier-port.port
LOG=/tmp/wf-tier-port-server.log

command -v cargo >/dev/null 2>&1 || { echo "cargo missing from PATH"; exit 3; }
command -v curl >/dev/null 2>&1 || { echo "curl missing"; exit 3; }

# shellcheck source=/dev/null
. "$RUST_DIR/tools/pg-shared.sh"

DB_URL=$(nudge_pg_url nudge_ui_parity)
REDIS=$(nudge_redis_url_live) || { echo "no live redis"; exit 3; }

if [ ! -x "$BIN" ]; then
  echo "BUILD=start (the lane binary is missing, building -j 1)"
  ( cd "$RUST_DIR" && CARGO_TARGET_DIR=/tmp/nudge-target-workflow-tier cargo build -j 1 -p nudge-server ) \
    > /tmp/wf-tier-boot-build.log 2>&1
  echo "BUILD_RC=$?"
fi
echo "BIN=$(ls -l "$BIN" | awk '{print $5" bytes mtime "$6" "$7" "$8}')"

core_tables=$(psql "$DB_URL" -tAc "select count(*) from information_schema.tables where table_schema='core';" 2>/dev/null | tr -d '[:space:]')
echo "DB_CORE_TABLES=${core_tables:-unknown}"
[ "${core_tables:-0}" != "0" ] || { echo "DB_EMPTY=$DB_URL has no core schema - seed it first, do not measure"; exit 3; }

ENV_FILE=/tmp/nudge-server-ui-parity.env
if [ -r "$ENV_FILE" ]; then
  # shellcheck source=/dev/null
  . "$ENV_FILE" >/dev/null 2>&1 || true
fi
APP_SECRET=${APP_SECRET:-}
export APP_SECRET
matching=$(nudge_app_secret_env "$DB_URL" || true)
case "$matching" in
  CURRENT) SECRET_ENV="$ENV_FILE" ;;
  "")
    echo "NO_APP_SECRET signs $DB_URL - boot with the secret that provisioned its core.signingKey"
    exit 3 ;;
  *)
    APP_SECRET=$(nudge_env_value "$matching" APP_SECRET)
    [ -n "$APP_SECRET" ] || { echo "ENV_ADOPT_FAILED=$matching"; exit 3; }
    SECRET_ENV="$matching" ;;
esac
export APP_SECRET
echo "SECRET_ENV=$SECRET_ENV"

PORT=""
for probe in 3071 3073 3075 3077 3079 3081; do
  if ! lsof -nP -iTCP:"$probe" -sTCP:LISTEN -t >/dev/null 2>&1; then
    PORT=$probe
    break
  fi
done
[ -n "$PORT" ] || { echo "NO_FREE_LANE_PORT"; exit 3; }
echo "LANE_PORT=$PORT"

NODE_PORT="$PORT" \
SERVER_URL="http://127.0.0.1:$PORT" \
FRONTEND_URL="http://localhost:$PORT" \
PG_DATABASE_URL="$DB_URL" \
REDIS_URL="$REDIS" \
APP_SECRET="$APP_SECRET" \
SKIP_MIGRATIONS=true \
nohup "$BIN" > "$LOG" 2>&1 &
SERVER_PID=$!
echo "$SERVER_PID" > "$PID_FILE"
echo "$PORT" > "$PORT_FILE"

ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30; do
  code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 3 "http://127.0.0.1:$PORT/healthz" 2>/dev/null)
  [ "$code" = "200" ] && { ready=1; break; }
  sleep 2
done

# lsof can answer empty for a listener that curl just reached, so the owner check is retried rather
# than treated as a readiness gate: the port was probed free before this process bound it.
owners=""
match=no
for _ in 1 2 3 4 5; do
  owners=$(lsof -nP -iTCP:"$PORT" -sTCP:LISTEN -t 2>/dev/null | tr '\n' ' ')
  case " $owners" in
    *" $SERVER_PID "*) match=yes; break ;;
  esac
  sleep 1
done
echo "HEALTHZ=$ready PID=$SERVER_PID PORT=$PORT LISTENERS=$owners OWNER_MATCH=$match"
[ "$ready" = 1 ] || { tail -15 "$LOG"; exit 1; }

python3 "$RUST_DIR/tools/mint-drawer-token.py" "$CREDS" "http://localhost:$PORT" "$TOKEN_OUT" \
  > /tmp/wf-tier-mint.log 2>&1
echo "MINT_RC=$?"
python3 - "$TOKEN_OUT" <<'PY'
import json, sys
try:
    d = json.load(open(sys.argv[1]))
except Exception as error:
    print("TOKEN=file_unreadable", error)
    raise SystemExit(1)
print("TOKEN_LEN=%s ORIGIN=%s WORKSPACE=%s" % (len(d.get("token") or ""), d.get("origin"), d.get("workspaceId")))
PY
