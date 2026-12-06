#!/bin/bash
# Ask BOTH sides: is `predicates` a field of RowLevelPermissionRule, and with what shape?
# Reference: read-only introspection only. Port: /metadata needs a token and refuses multi-root queries.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
cd "$WT" || exit 3
REF=http://127.0.0.1:3001
OUT=/tmp/pr-shape-probe.txt
: > "$OUT"

python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-pr.json > /tmp/pr-mint.log 2>&1
echo "REF_MINT_RC=$?" >> "$OUT"
REFTOK=$(python3 -c "import json;d=json.load(open('/tmp/ref-token-pr.json'));print(d.get('accessToken') or d.get('token') or '')" 2>/dev/null)
echo "REF_TOKEN_LEN=${#REFTOK}" >> "$OUT"

ask() { # $1=origin $2=token $3=label $4=typename
  local origin="$1" tok="$2" label="$3" tname="$4"
  local body='{"query":"query($n:String!){__type(name:$n){name kind fields{ name type{ name kind ofType{ name kind ofType{ name kind } } } }}}","variables":{"n":"'$tname'"}}'
  curl -s -m 25 -X POST "$origin/metadata" \
    -H "authorization: Bearer $tok" -H 'content-type: application/json' \
    --data "$body" | python3 -c "
import json,sys
d=json.load(sys.stdin)
t=((d.get('data') or {}).get('__type') or {})
fs=t.get('fields') or []
print('$label','$tname','kind=',t.get('kind'),'nfields=',len(fs))
for f in fs:
    ty=f.get('type') or {}
    inner=(ty.get('ofType') or {}).get('ofType') or {}
    print('   ',f['name'], ty.get('kind'), ty.get('name') or (('['+str(((ty.get('ofType') or {}).get('name')) or inner.get('name'))+']!') if not ty.get('name') else ''))
if d.get('errors'): print('   ERR',json.dumps(d['errors'])[:260])
" >> "$OUT" 2>&1
}

for T in RowLevelPermissionRule RowLevelPermissionPredicate RowLevelPermissionPredicateGroup; do
  ask "$REF" "$REFTOK" REF "$T"
done
echo "--- single-root fallback (refuses multi-root) ---" >> "$OUT"
head -40 "$OUT"
