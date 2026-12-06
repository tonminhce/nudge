#!/bin/bash
# Two-sided probe: is findManyPeople a Query root on the reference's core plane, and on the port's?
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
cd "$WT" || exit 3
REF=http://127.0.0.1:3001

echo "LISTENERS:"
lsof -nP -iTCP -sTCP:LISTEN 2>/dev/null | grep -E ':(30[0-9][0-9]|31[0-9][0-9])' | awk '{print "  ",$1,$9}' | sort -u

echo "REF_PROBE_CODE=$(curl -s -o /dev/null -w '%{http_code}' -X POST "$REF/graphql" -H 'content-type: application/json' --data '{"query":"query{__schema{queryType{name}}}"}')"

if [ ! -f /tmp/nudge-ref-creds.json ]; then echo "REF_CREDS=absent"; exit 4; fi
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-pr2.json > /tmp/ref-mint2.log 2>&1
echo "MINT_RC=$? TOKEN_BYTES=$(wc -c < /tmp/ref-token-pr2.json 2>/dev/null | tr -d ' ')"
tok=$(python3 -c "import json;d=json.load(open('/tmp/ref-token-pr2.json'));print(d.get('accessToken') or d.get('token') or (d.get('data') or {}).get('accessToken') or '')" 2>/dev/null)
echo "TOKEN_LEN=${#tok}"

q='query{ findManyPeople(limit:1){ id } }'
echo "--- reference core plane (/graphql) ---"
curl -s -X POST "$REF/graphql" -H "authorization: Bearer $tok" -H 'content-type: application/json' \
  --data "{\"query\":\"query{ findManyPeople(limit:1){ id } }\"}" | head -c 600
echo ""
echo "--- reference introspection: is findManyPeople a Query root there? ---"
curl -s -X POST "$REF/graphql" -H "authorization: Bearer $tok" -H 'content-type: application/json' \
  --data '{"query":"query{__schema{queryType{fields{name}}}}"}' \
  | python3 -c "
import json,sys
d=json.load(sys.stdin)
f=[x['name'] for x in (((d.get('data') or {}).get('__schema') or {}).get('queryType') or {}).get('fields') or []]
print('REF_CORE_QUERY_FIELDS=',len(f))
print('REF_HAS_findManyPeople=', 'findManyPeople' in f)
print('REF_HAS_findManyCompanies=', 'findManyCompanies' in f)
print('SAMPLE=', f[:12])
print('ERR=', json.dumps(d.get('errors'))[:200] if d.get('errors') else 'none')
"
