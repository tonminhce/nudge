#!/bin/sh
# Reference-side capture for the auth roots this lane wires. Read-only: introspection documents
# only, no mutation, and the minted token file is deleted on the way out.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
PDIR=$WT/rust/parity/auth-roots-2026-12-04
REF_CREDS=${NUDGE_REF_CREDS:-/tmp/nudge-ref-creds.json}
TOKEN=/tmp/mc-ref-token-introspect.json
LOG=${LOG:-/tmp/mc-ref-contract-leg.log}
ROOTS=${ROOTS:-Mutation:renewToken|signUp|getAuthTokensFromSSOExchangeToken|createApiKey|generateApiKeyToken|revokeApiKey|deleteApiKey,Query:apiKeyTokens|apiKeys|apiKey}
TYPES=${TYPES:-AuthTokensAndAvailableWorkspaces,AvailableWorkspacesAndAccessTokens,ApplicationApiKey,IssuedTokenPair,CreateApiKeyInput,GenerateApiKeyTokenInput}

: > "$LOG"
say() { printf '%s\n' "$*" >> "$LOG"; }
say "START=$(date -u +%FT%TZ)"
say "TIP=$(git -C "$WT" rev-parse --short HEAD)"
[ -r "$REF_CREDS" ] || { say "REF_CREDS_MISSING=$REF_CREDS"; exit 3; }

python3 "$WT/rust/tools/mint-reference-token.py" "$REF_CREDS" "$TOKEN" >> "$LOG" 2>&1
say "MINT_REF_RC=$?"
say "REF_HEALTH=http=$(curl -s -o /dev/null -w '%{http_code}' --max-time 5 \
  -H "Host: $(python3 -c "import json;print(json.load(open('$TOKEN'))['origin'].split('://',1)[1])")" \
  http://127.0.0.1:3001/healthz)"

python3 "$PDIR/probe-root-contracts.py" "$TOKEN" "$ROOTS" "$TYPES" \
  > "$PDIR/reference-root-contracts.txt" 2>&1
say "PROBE_REF_RC=$?"
rm -f "$TOKEN"
say "TOKEN_REMOVED=1"
say "REF_CONTRACT_DONE=$(date -u +%FT%TZ)"
