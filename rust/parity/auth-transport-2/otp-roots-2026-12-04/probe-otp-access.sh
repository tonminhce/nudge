#!/bin/sh
# Third pass: the seven authenticated OTP roots answered the workspace guard, which runs BEFORE the
# dispatcher, so they neither prove nor disprove an arm. This obtains a workspace-scoped ACCESS token
# entirely on the metadata plane (signIn -> availableWorkspacesForSignIn.loginToken ->
# getAuthTokensFromLoginToken) and re-issues the nine well-formed documents, so the answer can only be
# "arm ran" or "fallthrough: Cannot query field \"X\" on type." (empty type name).
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
DIR=$WT/rust/parity/auth-transport-2/otp-roots-2026-12-04
PORT=3075
BASE="http://127.0.0.1:$PORT"
LOG=$DIR/probe-access-token.txt
RAW=/tmp/otp-arms-raw
mkdir -p "$RAW"
# shellcheck source=/dev/null
. "$WT/rust/tools/pg-shared.sh"
PG_DATABASE_URL=$(nudge_pg_url nudge_ui_parity)
REDIS_URL=$(nudge_redis_url_live) || { echo "REDIS_UNREACHABLE"; exit 3; }
secret_env=$(nudge_app_secret_env "$PG_DATABASE_URL" || true)
case "$secret_env" in
  '') echo "ENV_APP_SECRET_MISMATCH"; exit 3 ;;
  *) . "$secret_env" ;;
esac
if lsof -nP -iTCP:$PORT -sTCP:LISTEN -t >/dev/null 2>&1; then echo "PORT_BUSY=$PORT"; exit 1; fi

census() {
  printf '%-24s %s\n' "$1" "$(psql "$PG_DATABASE_URL" -Atc \
    "select 'users=' || (select count(*) from core.\"user\")
       || ' ws=' || (select count(*) from core.workspace)
       || ' methods=' || (select count(*) from core.\"twoFactorAuthenticationMethod\")
       || ' appTokens=' || (select count(*) from core.\"appToken\")" 2>&1 | tail -1)"
}

NODE_PORT=$PORT SERVER_URL="http://localhost:3000" FRONTEND_URL="http://localhost:3000" \
NUDGE_FRONTEND_DIST=$WT/rust/crates/front-app/dist SKIP_MIGRATIONS=true NODE_ENV=development \
PG_DATABASE_URL=$PG_DATABASE_URL REDIS_URL=$REDIS_URL APP_SECRET=$APP_SECRET \
  "$WT/rust/target/debug/nudge-server" > "$RAW/boot.log" 2>&1 &
BOOT_PID=$!
trap 'kill $BOOT_PID 2>/dev/null || true' EXIT INT TERM
ready=0
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do
  curl -s -o /dev/null --max-time 3 "$BASE/metadata" && { ready=1; break; }
  sleep 2
done
[ "$ready" = 1 ] || { echo "BOOT_NOT_READY"; tail -10 "$RAW/boot.log"; exit 1; }

eval "$(python3 -c 'import json;d=json.load(open("/tmp/nudge-parity-creds.json"));print("P_EMAIL=%s P_PASSWORD=%s P_ORIGIN=%s"%(d["email"],d["password"],d.get("origin") or "http://localhost:3000"))')"

jqr() { python3 -c "
import json,re,sys
d=json.load(sys.stdin)
for k in sys.argv[1].split('.'):
    m=re.match(r'^([A-Za-z0-9_]+)(\[(\d+)\])?\$', k)
    name, _, idx = m.group(1), m.group(2), m.group(3)
    d = (d or {}).get(name) if isinstance(d, dict) else None
    if idx is not None and isinstance(d, list):
        d = d[int(idx)] if int(idx) < len(d) else None
print(d if d is not None else '')" "$1"; }

{
  echo "BOOT_READY=1 PORT=$PORT identity=${P_EMAIL%%@*}"
  census 'before='
  sign=$(curl -s --max-time 15 -X POST "$BASE/metadata" -H 'content-type: application/json' \
    -d "{\"query\":\"mutation(\$e: String!, \$p: String!) { signIn(email: \$e, password: \$p) { tokens { accessOrWorkspaceAgnosticToken { token } } availableWorkspaces { availableWorkspacesForSignIn { id displayName loginToken } } } }\",\"variables\":{\"e\":\"$P_EMAIL\",\"p\":\"$P_PASSWORD\"}}")
  LT=$(printf '%s' "$sign" | jqr 'data.signIn.availableWorkspaces.availableWorkspacesForSignIn[0].loginToken')
  WS=$(printf '%s' "$sign" | jqr 'data.signIn.availableWorkspaces.availableWorkspacesForSignIn[0].id')
  echo "signIn loginToken_len=${#LT} workspace_id_present=$([ -n "$WS" ] && echo yes || echo no)"
  ex=$(curl -s --max-time 15 -X POST "$BASE/metadata" -H 'content-type: application/json' \
    -d "{\"query\":\"mutation(\$t: String!, \$o: String!) { getAuthTokensFromLoginToken(loginToken: \$t, origin: \$o) { tokens { accessOrWorkspaceAgnosticToken { token } } } }\",\"variables\":{\"t\":\"$LT\",\"o\":\"$P_ORIGIN\"}}")
  tok=$(printf '%s' "$ex" | jqr 'data.getAuthTokensFromLoginToken.tokens.accessOrWorkspaceAgnosticToken.token')
  claims=$(printf '%s' "$tok" | cut -d. -f2 | tr '_-' '/+' | python3 -c '
import base64,json,sys
c=json.loads(base64.b64decode(sys.stdin.read()+"=="))
print("type=%s workspaceId_claim=%s" % (c.get("type"), bool(c.get("workspaceId"))))' 2>/dev/null)
  echo "ACCESS_TOKEN_len=${#tok} $claims"
} > "$LOG" 2>&1

md() {
  body=$(printf '%s' "$1" | python3 -c 'import json,sys; print(json.dumps({"query": sys.stdin.read()}))')
  out=$(curl -s --max-time 15 -H 'content-type: application/json' -H "authorization: Bearer $tok" \
    -d "$body" "$BASE/metadata")
  printf '%-74s %s\n' "$(printf '%s' "$1" | tr -d '\n' | cut -c1-74)" "$(printf '%s' "$out" | python3 -c '
import json,sys
raw=sys.stdin.read().strip()
try: d=json.loads(raw)
except Exception: print("UNPARSEABLE len=%d" % len(raw)); raise SystemExit
if d.get("errors"):
    e=d["errors"][0]; ext=e.get("extensions") or {}
    msg=e.get("message") or ""
    armless = " on type." in msg
    print("ARMLESS_FALLTHROUGH" if armless else "error=%s subCode=%s msg=%s" % (ext.get("code"), ext.get("subCode"), msg))
else:
    print("DATA %s" % json.dumps(d.get("data"))[:70])')"
}

{
  echo '--- nine OTP carriers, workspace-scoped ACCESS token, well-formed args, bogus values ---'
  md 'mutation { initiateOTPProvisioningForAuthenticatedUser { uri } }'
  md 'mutation { initiateOTPProvisioning(loginToken: "bogus", origin: "http://localhost:3000") { uri } }'
  md 'mutation { verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: "000000") { success } }'
  md 'mutation { getAuthTokensFromOTP(otp: "000000", loginToken: "bogus", origin: "http://localhost:3000") { tokens { accessOrWorkspaceAgnosticToken { token } } } }'
  md 'mutation { getAuthTokensFromTwoFactorAuthenticationRecoveryCode(recoveryCode: "bogus", loginToken: "bogus", origin: "http://localhost:3000") { isTwoFactorAuthenticationReset } }'
  md 'mutation { generateTwoFactorAuthenticationBackupCodes { backupCodes } }'
  md 'query { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }'
  md 'mutation { deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: "00000000-0000-0000-0000-000000000000") { success } }'
  md 'mutation { generateTwoFactorAuthenticationRecoveryCode(userId: "00000000-0000-0000-0000-000000000000") { recoveryCode expiresAt } }'
  echo '--- controls, same boot and token ---'
  md 'query { currentUser { id email } }'
  md 'query { currentWorkspace { id } }'
  md 'mutation { definitelyNotARoot261 { uri } }'
  md 'query { apiKeys { totalCount } }'
  census 'after='
  echo 'PROBE_DONE'
} >> "$LOG" 2>&1

kill $BOOT_PID 2>/dev/null || true
wait $BOOT_PID 2>/dev/null || true
rm -f "$RAW"/boot.log
echo "BOOT_STOPPED=1"
cat "$LOG"
