#!/bin/sh
# Two-sided capture for the /auth/me -> metadata carrier close: the port must STOP answering the REST
# route and the replacement roots must answer live on both planes. Reference side is read-only
# (one GET + unauthenticated queries, no mutation, so no reference rows are written).
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
BIN=$WT/rust/target/debug/nudge-server
PORT=3074
BASE="http://127.0.0.1:$PORT"
REF="http://127.0.0.1:3001"
REF_HOST="ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
RAW=/tmp/me-carrier-raw
mkdir -p "$RAW"
# shellcheck source=/dev/null
. "$WT/rust/tools/pg-shared.sh"
DB=nudge_ui_parity
PG_DATABASE_URL=$(nudge_pg_url "$DB")
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE"; exit 3; }
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  '') echo "ENV_APP_SECRET_MISMATCH"; exit 3 ;;
  *) . "$secret_env" ;;
esac
if lsof -nP -iTCP:$PORT -sTCP:LISTEN -t >/dev/null 2>&1; then echo "PORT_BUSY=$PORT"; exit 1; fi
set -a
NODE_PORT=$PORT SERVER_URL="http://localhost:3000" FRONTEND_URL="http://localhost:3000" \
NUDGE_FRONTEND_DIST=$WT/rust/crates/front-app/dist SKIP_MIGRATIONS=true NODE_ENV=development \
PG_DATABASE_URL=$PG_DATABASE_URL REDIS_URL=$REDIS_URL APP_SECRET=$APP_SECRET \
  "$BIN" > "$RAW/boot.log" 2>&1 &
BOOT_PID=$!
trap 'kill "$BOOT_PID" 2>/dev/null || true' EXIT INT TERM
ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
  curl -s -o /dev/null --max-time 3 "$BASE/metadata" && { ready=1; break; }
  sleep 2
done
echo "BOOT_READY=$ready"
[ "$ready" = 1 ] || { tail -12 "$RAW/boot.log"; exit 1; }

SFX="$(date +%H%M%S)"
EMAIL="carrier-$SFX@nudge.test"
PASSWORD="SuperSecret123"
OPT_IN="x-twenty-session-cookie: 1"
HDRS="$RAW/hdrs.txt"

curl -s -D "$HDRS" -o "$RAW/signup.json" -X POST "$BASE/auth/sign-up" \
  -H 'content-type: application/json' -H "$OPT_IN" -H "origin: $BASE" \
  -d "{\"email\":\"$EMAIL\",\"password\":\"$PASSWORD\",\"workspaceDisplayName\":\"Carrier HQ\",\"subdomain\":\"carrier-$SFX\"}"
COOKIE="$(grep -o 'twenty-session=sess_[A-Za-z0-9_-]*' "$HDRS" | head -1 | cut -d= -f2)"
TOKEN="$(python3 -c '
import json,sys
d=json.load(open(sys.argv[1])) or {}
v=(d.get("tokens") or {}).get("accessOrWorkspaceAgnosticToken")
if isinstance(v,dict): v=v.get("token")
print(v or d.get("accessToken") or "")' "$RAW/signup.json" 2>/dev/null)"
TYPE_CLAIM="$(printf '%s' "$TOKEN" | cut -d. -f2 | tr '_-' '/+' | python3 -c \
  'import base64,json,sys;c=json.loads(base64.b64decode(sys.stdin.read()+"=="));print("type=%s workspaceId_claim=%s"%(c.get("type"),bool(c.get("workspaceId"))))')"
echo "PORT_TOKEN_len=${#TOKEN} COOKIE_len=${#COOKIE} $TYPE_CLAIM"
rm -f "$RAW/signup.json"

q() { # q <url> <selection> [extra curl args...]
  url="$1"; sel="$2"; shift 2
  body="$(python3 -c 'import json,sys;print(json.dumps({"query":"{ "+sys.argv[1]+" }"}))' "$sel")"
  curl -s --max-time 20 -X POST "$url" -H 'content-type: application/json' "$@" -d "$body"
}

printf '== PORT: the REST identity route is gone ==\n'
printf 'GET  /auth/me (no token)    -> '; curl -s -o "$RAW/a" -w 'http %{http_code} ct %{content_type}\n' --max-time 15 "$BASE/auth/me"; head -c 120 "$RAW/a"; printf '\n'
printf 'GET  /auth/me (parity token)-> '; curl -s -o "$RAW/b" -w 'http %{http_code} ct %{content_type}\n' --max-time 15 -H "authorization: Bearer $TOKEN" "$BASE/auth/me"; head -c 120 "$RAW/b"; printf '\n'
printf 'POST /auth/me (parity token)-> '; curl -s -o "$RAW/c" -w 'http %{http_code}\n' --max-time 15 -X POST -H 'content-type: application/json' -H "authorization: Bearer $TOKEN" -d '{}' "$BASE/auth/me"; head -c 120 "$RAW/c"; printf '\n'
printf 'GET  /auth/roles (control, still registered) -> '; curl -s -o /dev/null -w 'http %{http_code}\n' --max-time 15 "$BASE/auth/roles"
printf 'GET  /rest/people (control, still registered) -> '; curl -s -o /dev/null -w 'http %{http_code}\n' --max-time 15 "$BASE/rest/people"

printf '\n== PORT: the replacement roots answer on the metadata plane ==\n'
for sel in 'currentUser { id email currentWorkspace { id } }' 'currentWorkspace { id }' 'currentUserSessions { id isImpersonating isCurrent }'; do
  printf '  bearer { %s } ->\n    ' "$sel"
  q "$BASE/metadata" "$sel" -H "authorization: Bearer $TOKEN" | head -c 240; printf '\n'
done
printf '  cookie+opt-in { currentUser { id email } } ->\n    '
q "$BASE/metadata" 'currentUser { id email }' -H "cookie: twenty-session=$COOKIE" -H "$OPT_IN" -H "origin: $BASE" | head -c 240
printf '\n'

printf '\n== REFERENCE (read-only) ==\n'
printf 'GET  /auth/me -> '; curl -s -o "$RAW/r" -w 'http %{http_code}\n' --max-time 20 -H "host: $REF_HOST" "$REF/auth/me"; head -c 160 "$RAW/r"; printf '\n'
for sel in 'currentUser { id }' 'currentWorkspace { id }' 'currentUserSessions { id }'; do
  printf '  unauthenticated { %s } ->\n    ' "$sel"
  q "$REF/metadata" "$sel" -H "host: $REF_HOST" | head -c 300; printf '\n'
done
echo "CAPTURE_DONE"
kill "$BOOT_PID" 2>/dev/null || true
