#!/bin/sh
# Replay the e2e suite's OWN carrier query literals with arguments that are invalid by construction, on
# both planes, and print each side's refusal frame. This separates "the port's metadata schema does not
# carry this field/selection" (a shape gap I must fix) from "the port answers the flow differently" (a
# parity gap). Nothing here writes: garbage tokens cannot redeem, and the reference is only POSTed a
# public carrier operation with an invalid argument.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
LOG=$D/otp-recovery-shape-2026-12-05.log
BIN=/tmp/nudge-target-auth-transport/debug/nudge-server
PORT=3043
BOOT_LOG=/tmp/auth-transport-3043-shape.boot.log
export PATH="/opt/homebrew/bin:$PATH"
: > "$LOG"
say() { printf '%s\n' "$*" | tee -a "$LOG"; }

. "$WT/rust/tools/pg-shared.sh"
ADOPTED=""
if secret_env=$(nudge_app_secret_env "postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity"); then
  case "$secret_env" in
    CURRENT) say "APP_SECRET_ENV=CURRENT" ;;
    *) ADOPTED=$(nudge_env_value "$secret_env" APP_SECRET); say "APP_SECRET_ENV_ADOPTED=${secret_env##*/}" ;;
  esac
fi

: > "$BOOT_LOG"
( set -a; . /tmp/nudge-server-ui-parity.env
  if [ -n "$ADOPTED" ]; then APP_SECRET="$ADOPTED"; fi
  set +a
  export NODE_ENV=development NODE_PORT=$PORT SERVER_URL="http://localhost:$PORT" \
    NUDGE_FRONTEND_DIST="$WT/front-app/dist" SKIP_MIGRATIONS=true
  exec "$BIN" ) >> "$BOOT_LOG" 2>&1 &
BOOT_PID=$!
say "BOOT_PID=$BOOT_PID"
READY=0; i=0
while [ $i -lt 40 ]; do
  [ "$(curl -s -o /dev/null -w '%{http_code}' -m 3 "http://127.0.0.1:$PORT/healthz" 2>/dev/null)" = "200" ] && { READY=1; break; }
  i=$((i + 1)); sleep 1
done
say "HEALTHZ=$READY after ${i} probes"
if [ "$READY" -ne 1 ]; then
  say "ABORT no /healthz"; tail -8 "$BOOT_LOG" | sed 's/^/   BOOT /' | tee -a "$LOG"; kill "$BOOT_PID" 2>/dev/null; exit 3
fi

# Lift the exact query literals out of the tracked suite so this probe cannot drift from it: read the
# NAME='...' lines, fill each %s placeholder in order with an argument that is invalid by construction.
python3 - "$WT/rust/tools/auth-e2e.sh" <<'PY'
import re, sys
text = open(sys.argv[1]).read()
fills = {
    "OTP_TOKENS_QUERY": ["garbage-login-token", "000000"],
    "RECOVERY_TOKENS_QUERY": ["garbage-login-token", "gggg-rrrr-oooo"],
    "SSO_EXCHANGE_QUERY": ["a" * 64],
}
for name, values in fills.items():
    m = re.search(r"^%s='(.*)'$" % name, text, re.M)
    if not m:
        print("%s=NOT_FOUND" % name)
        continue
    body = m.group(1)
    for value in values:
        body = body.replace("%s", value, 1)
    open("/tmp/probe-%s.json" % name, "w").write(body)
    print("%s=OK len=%d remaining_placeholders=%d" % (name, len(body), body.count("%s")))
PY
Q_OTP=/tmp/probe-OTP_TOKENS_QUERY.json
Q_REC=/tmp/probe-RECOVERY_TOKENS_QUERY.json
Q_SSO=/tmp/probe-SSO_EXCHANGE_QUERY.json

say "=== literals the suite posts ==="
for f in "$Q_OTP" "$Q_REC" "$Q_SSO"; do
  [ -f "$f" ] && printf '   %s\n' "$(head -c 220 "$f")" | tee -a "$LOG"
done

probe() {
  label="$1"; file="$2"; base="$3"
  [ -f "$file" ] || { say "$label SKIP no literal file"; return; }
  out=$(curl -s -m 25 -w '\n%{http_code}' -X POST "$base/metadata" -H 'content-type: application/json' --data-binary "@$file")
  code="${out##*$'\n'}"; r="${out%$'\n'*}"
  say "$label http=$code errcode=$(printf '%s' "$r" | grep -o '"code":"[^"]*"' | head -1 | cut -d'"' -f4) subcode=$(printf '%s' "$r" | grep -o '"subCode":"[^"]*"' | head -1 | cut -d'"' -f4)"
  printf '%s\n' "$r" | head -c 300 | sed 's/^/     /' >> "$LOG"; printf '\n' >> "$LOG"
  tail -1 "$LOG" | cut -c1-320
}

for side in "port http://127.0.0.1:$PORT" "reference http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"; do
  name="${side%% *}"; base="${side#* }"
  say "=== $name ==="
  probe "  getAuthTokensFromOTP " "$Q_OTP" "$base"
  probe "  recoveryCode tokens  " "$Q_REC" "$base"
  probe "  ssoExchangeToken     " "$Q_SSO" "$base"
done

kill "$BOOT_PID" 2>/dev/null
say "KILLED_BOOT_PID=$BOOT_PID"
say "RUN_DONE=$(date -u +%FT%TZ)"
