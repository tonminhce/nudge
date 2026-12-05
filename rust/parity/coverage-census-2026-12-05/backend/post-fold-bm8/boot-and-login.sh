#!/bin/sh
# Boot my folded tree on port 3079, sign in, capture port __type + __schema for 12 + aggregate.
set -u
LOG=/tmp/cc-hk/boot-$(date +%H%M%S).log
: > "$LOG"
say() { printf '%s\n' "$*" | tee -a "$LOG"; }

BIN=/tmp/nudge-target-coverage-census/debug/nudge-server
[ -x "$BIN" ] || { say "BIN_MISSING"; exit 1; }
say "BIN_MTIME=$(stat -f %Sm -t %Y-%m-%dT%H:%M:%S "$BIN")"
say "BIN_SIZE=$(stat -f %z "$BIN")"

# 3079 must be free (checked earlier).
if lsof -nP -iTCP:3079 -sTCP:LISTEN -t >/dev/null 2>&1; then
  say "PORT_TAKEN=3079"; exit 2
fi

# Load parity env, override the port.
. /tmp/nudge-server-ui-parity.env 2>/dev/null || true
export APP_SECRET PG_DATABASE_URL REDIS_URL NUDGE_FRONTEND_DIST
export NODE_PORT=3079 SERVER_URL=http://127.0.0.1:3079
unset NUDGE_PORT

say "starting server NODE_PORT=$NODE_PORT"
"$BIN" > /tmp/cc-hk/server-$(date +%H%M%S).out 2>&1 &
SERVER_PID=$!
say "SERVER_PID=$SERVER_PID"
for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do
  sleep 2
  if curl -sS -m 2 http://127.0.0.1:3079/healthz >/dev/null 2>&1 \
     || curl -sS -m 2 -X POST http://127.0.0.1:3079/graphql \
          -H 'content-type: application/json' \
          --data '{"query":"{__typename}"}' | grep -q '__typename'; then
    say "SERVER_READY after ${i}x2s"
    break
  fi
done

# Sign in with parity creds, save token.
python3 - <<PY > "$LOG.append" 2>&1
import json, subprocess, sys
c = json.load(open('/tmp/nudge-parity-creds.json'))
q = {"query":"mutation(\$email: String!, \$password: String!) { signIn(email: \$email, password: \$password) { tokens { accessOrWorkspaceAgnosticToken { token } } } }","variables":{"email":c['email'],"password":c['password']}}
p = subprocess.run(['curl','-sS','-X','POST','http://127.0.0.1:3079/graphql','-H','content-type: application/json','--data',json.dumps(q)],capture_output=True,text=True)
try: body = json.loads(p.stdout)
except Exception as e:
    print("SIGNIN_PARSE_FAIL:", p.stdout[:400]); sys.exit(1)
if 'errors' in body:
    print("SIGNIN_ERRORS:", json.dumps(body['errors'])[:400]); sys.exit(1)
tok = (body['data']['signIn']['tokens']['accessOrWorkspaceAgnosticToken'] or {}).get('token')
if not tok:
    print("SIGNIN_NO_TOKEN"); sys.exit(1)
open('/tmp/cc-hk/port-token.json','w').write(json.dumps({'origin':'http://127.0.0.1:3079','token':tok,'len':len(tok)}))
print(f"PORT_TOKEN_LEN={len(tok)}")
PY
cat "$LOG.append" >> "$LOG"
rm -f "$LOG.append"
say "SERVER_PID=$SERVER_PID"
