#!/bin/sh
# Introspect the metadata plane this tip ships and print the auth-token exchange family with argument
# names, then diff the three carrier queries the e2e suite posts against those signatures. Also reads
# the reference's schema (introspection needs no credential, and the reference's auth token is dead in
# /tmp/nudge-ref-creds.json, which is why its halves for the public carrier op are still usable).
#
# Measured outcome on 2026-12-05, recorded so this artifact is not read as an instrument that works:
# BOTH planes refuse `query { __schema { ... } }` with code GRAPHQL_VALIDATION_FAILED, message 'GraphQL
# introspection has been disabled', so the carrier argument contract has to be read from a validation
# frame instead of a schema dump. otp-recovery-shape-probe.sh does exactly that and is the instrument
# that found the missing `origin: String!` argument on both planes.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
D=$WT/rust/parity/auth-transport-2/sso-drop-2026-12-05
LOG=$D/schema-family-2026-12-05.log
BIN=/tmp/nudge-target-auth-transport/debug/nudge-server
PORT=3043
BOOT_LOG=/tmp/auth-transport-3043-schema.boot.log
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

READY=0
i=0
while [ $i -lt 40 ]; do
  [ "$(curl -s -o /dev/null -w '%{http_code}' -m 3 "http://127.0.0.1:$PORT/healthz" 2>/dev/null)" = "200" ] && { READY=1; break; }
  i=$((i + 1)); sleep 1
done
say "HEALTHZ=$READY after ${i} probes"
if [ "$READY" -ne 1 ]; then
  say "ABORT no /healthz"; tail -8 "$BOOT_LOG" | sed 's/^/   BOOT /' | tee -a "$LOG"; kill "$BOOT_PID" 2>/dev/null; exit 3
fi

say "=== the queries the e2e suite posts (field + argument literals) ==="
grep -nE '^(SSO_EXCHANGE|OTP_TOKENS|RECOVERY_TOKENS)_QUERY=' "$WT/rust/tools/auth-e2e.sh" \
  | sed -E 's/.*(getAuthTokens[A-Za-z]+)\(([^)]*)\).*/  query \1 args: \2/' | tee -a "$LOG"
grep -oE '(getAuthTokens[A-Za-z]+|renewToken|signOut)' "$WT/rust/tools/auth-e2e.sh" | sort -u | sed 's/^/  op_literal /' | tee -a "$LOG"

say "=== port metadata schema for that family ==="
python3 "$D/schema-family-cmp.py" "http://127.0.0.1:$PORT" 2>&1 | tee -a "$LOG"

say "=== reference metadata schema for the same family (read-only introspection) ==="
REF_ORIGIN=$(python3 -c "
import json,re
blob=open('/tmp/nudge-ref-creds.json').read()
m=re.search(r'\"origin\"\s*:\s*\"(https?://[^\"]+)\"', blob)
print(m.group(1) if m else '')")
say "REF_ORIGIN=$REF_ORIGIN"
python3 "$D/schema-family-cmp.py" "$REF_ORIGIN" 2>&1 | tee -a "$LOG"

kill "$BOOT_PID" 2>/dev/null
say "KILLED_BOOT_PID=$BOOT_PID"
say "RUN_DONE=$(date -u +%FT%TZ)"
