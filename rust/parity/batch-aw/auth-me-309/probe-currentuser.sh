#!/bin/sh
# Boot the gated AV binary against the parity DB and ask the metadata plane the three currentUser
# shapes the auth lane said it could not reach, with the workspace-bearing parity token.
set -u
W=/Users/tonminh-mac/Documents/GitHub/nudge
BIN=$W/rust/target/debug/nudge-server
PORT=3071
DB=nudge_ui_parity
. "$W/rust/tools/pg-shared.sh"
set -a; . /tmp/nudge-server.env; set +a
# Source first, override second: the env file carries a PG_DATABASE_URL for the Homebrew server on
# :5444, which holds no parity database (measure-batch-ledger.sh does the same rewrite for this reason).
PG_DATABASE_URL=$(nudge_pg_url "$DB")
REDIS_URL=$(nudge_redis_url_live) || { echo "NO_REDIS"; exit 3; }
SECRET_ENV=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$SECRET_ENV" in
  '') echo "APP_SECRET_MISMATCH"; exit 3 ;;
  CURRENT) APP_SECRET=$(nudge_env_value /tmp/nudge-server.env APP_SECRET) ;;
  *) APP_SECRET=$(nudge_env_value "$SECRET_ENV" APP_SECRET) ;;
esac
export PG_DATABASE_URL REDIS_URL APP_SECRET NODE_PORT=$PORT SKIP_MIGRATIONS=true
export NUDGE_FRONTEND_DIST=$W/rust/crates/front-app/dist
LOG=/tmp/currentuser-probe-server.log
"$BIN" > "$LOG" 2>&1 &
PID=$!
trap 'kill "$PID" 2>/dev/null || true' EXIT INT TERM
for _ in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  curl -s -o /dev/null --max-time 2 "http://127.0.0.1:$PORT/metadata" && break
  sleep 2
done
TOKEN=$(python3 -c 'import json;print(json.load(open("/tmp/nudge-token-mine.json"))["token"])')
for sel in 'id' 'id email' 'id email currentUserWorkspace { id }'; do
  printf 'PORT  { %s } -> ' "$sel"
  curl -s --max-time 15 -X POST "http://127.0.0.1:$PORT/metadata" \
    -H 'content-type: application/json' -H "authorization: Bearer $TOKEN" \
    -d "{\"query\":\"{ currentUser { $sel } }\"}" | head -c 260
  printf '\n'
done
printf 'PORT  REST /auth/me -> '
curl -s -o /dev/null -w 'http %{http_code}\n' --max-time 10 \
  -H "authorization: Bearer $TOKEN" "http://127.0.0.1:$PORT/auth/me"
