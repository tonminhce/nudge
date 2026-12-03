#!/bin/bash
# Serves the feature/toolcall-seam build on a private port + database, mints a
# token through its own sign-up, and runs both capture legs against it.
# Reference legs never go through this script (the reference stays read-only).
set -u

LANE=nudge-target-toolcall-seam
PORT=3041
DB=nudge_toolcall_seam_port
ORIGIN="http://127.0.0.1:$PORT"
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../../.." && pwd)"
ENV_FILE=/tmp/toolcall-seam-port.env
LOG=/tmp/toolcall-seam-port-server.log
TOKEN=/tmp/toolcall-seam-port-token.json

if [ ! -x "/tmp/$LANE/debug/nudge-server" ]; then
  echo "MISSING_BINARY build it first: cargo build -j 2 -p nudge-server --bin nudge-server"
  exit 1
fi

/usr/sbin/lsof -nP -iTCP:$PORT -sTCP:LISTEN > /dev/null 2>&1 && {
  echo "PORT_BUSY $PORT"; exit 1; }

sed -e "s#^NODE_PORT=.*#NODE_PORT=$PORT#" \
    -e "s#^SERVER_URL=.*#SERVER_URL=$ORIGIN#" \
    -e "s#/nudge_ui_parity\$#/nudge_toolcall_seam_port#" \
    /tmp/nudge-server.env > "$ENV_FILE"

set -a; . "$ENV_FILE"; set +a
"/tmp/$LANE/debug/nudge-server" > "$LOG" 2>&1 &
SERVER_PID=$!

ready=0
for _ in $(seq 1 90); do
  code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 3 \
    -X POST "$ORIGIN/graphql" -H 'Content-Type: application/json' \
    -d '{"query":"{ __typename }"}' 2>/dev/null)
  [ "$code" = "200" ] || [ "$code" = "401" ] || [ "$code" = "400" ] && { ready=1; break; }
  sleep 2
done
[ "$ready" = "1" ] || { echo "SERVER_NOT_READY see $LOG"; kill "$SERVER_PID" 2>/dev/null; exit 1; }

python3 - "$ORIGIN" "$TOKEN" <<'PY'
import json, sys, urllib.request, urllib.error, uuid
origin, out = sys.argv[1], sys.argv[2]
email = "toolcall-seam-%s@nudge.test" % uuid.uuid4().hex[:16]
password = "Ts-" + uuid.uuid4().hex
body = json.dumps({"email": email, "password": password}).encode()
req = urllib.request.Request(origin + "/auth/sign-up", data=body,
                             headers={"Content-Type": "application/json"}, method="POST")
try:
    with urllib.request.urlopen(req, timeout=120) as r:
        payload = json.loads(r.read())
except urllib.error.HTTPError as e:
    print("SIGNUP_FAILED", e.code, e.read()[:200].decode("utf8", "replace")); sys.exit(1)
json.dump({"origin": origin, "token": payload["accessToken"],
           "workspaceId": payload.get("workspaceId"), "email": email,
           "password": password}, open(out, "w"), indent=1)
print("TOKEN_OK", payload.get("workspaceId"))
PY
[ -s "$TOKEN" ] || { echo "NO_TOKEN"; kill "$SERVER_PID" 2>/dev/null; exit 1; }

TOK=$(python3 -c "import json;print(json.load(open('$TOKEN'))['token'])")
echo "--- capture-core-seam.py (port)"
python3 "$HERE/capture-core-seam.py" port "$ORIGIN" "$TOK"
echo "--- capture-sibling-roots.py (port)"
python3 "$HERE/capture-sibling-roots.py" port "$ORIGIN" "$TOK"

kill "$SERVER_PID" 2>/dev/null
wait "$SERVER_PID" 2>/dev/null
echo "CAPTURE_DONE origin=$ORIGIN pid=$SERVER_PID"
