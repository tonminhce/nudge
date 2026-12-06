#!/bin/bash
# Ask one origin for the rule-write surface: result types, the mutation root, and its input shapes.
# usage: probe-rule-write-surface.sh <origin> <token-file> <label> <out>
set -u
ORIGIN="$1"; TOKENFILE="$2"; LABEL="$3"; OUT="$4"
: > "$OUT"
TOK=$(python3 -c "import json;d=json.load(open('$TOKENFILE'));print(d.get('accessToken') or d.get('token') or '')" 2>/dev/null)
echo "$LABEL token_len=${#TOK}" >> "$OUT"

type_of() { # typename
  local tname="$1"
  curl -s -m 25 -X POST "$ORIGIN/metadata" -H "authorization: Bearer $TOK" -H 'content-type: application/json' \
    --data '{"query":"query($n:String!){__type(name:$n){name kind fields{ name type{ name kind ofType{ name kind ofType{ name kind } } } } inputFields{ name type{ name kind ofType{ name kind ofType{ name kind } } } }}}","variables":{"n":"'"$tname"'"}}' \
  | python3 -c "
import json,sys
d=json.load(sys.stdin)
t=((d.get('data') or {}).get('__type') or {})
def tt(x):
    if not x: return '?'
    if x.get('name'): return x['name']+('!' if x.get('kind')=='NON_NULL' else '')
    o=x.get('ofType') or {}
    if o.get('name'): return '['+o['name']+']!'
    return x.get('kind') or '?'
print('$LABEL',t.get('kind'),t.get('name'),'fields=',len(t.get('fields') or []),'inputs=',len(t.get('inputFields') or []))
for f in (t.get('fields') or []): print('   F',f['name'],tt(f.get('type')))
for f in (t.get('inputFields') or []): print('   I',f['name'],tt(f.get('type')))
if d.get('errors'): print('   ERR',json.dumps(d['errors'])[:200])
" >> "$OUT" 2>&1
}

for T in UpsertRowLevelPermissionRulesResult RowLevelRecordsPermissions RowLevelPermissionRule RowLevelPermissionPredicate; do type_of "$T"; done

echo "--- mutation roots naming rowLevelPermission ---" >> "$OUT"
curl -s -m 25 -X POST "$ORIGIN/metadata" -H "authorization: Bearer $TOK" -H 'content-type: application/json' \
  --data '{"query":"query{__schema{mutationType{fields{name}}}}"}' \
| python3 -c "
import json,sys
d=json.load(sys.stdin)
f=[x['name'] for x in (((d.get('data') or {}).get('__schema') or {}).get('mutationType') or {}).get('fields') or []]
print('$LABEL MUT_ROOTS=',len(f),'MATCHES=',[x for x in f if 'owLevel' in x or 'ermission' in x])
" >> "$OUT" 2>&1

echo "--- args of the rule-write root ---" >> "$OUT"
curl -s -m 25 -X POST "$ORIGIN/metadata" -H "authorization: Bearer $TOK" -H 'content-type: application/json' \
  --data '{"query":"query($n:String!){__type(name:$n){fields{name args{ name type{ name kind ofType{ name kind } }}}}}","variables":{"n":"Mutation"}}' \
| python3 -c "
import json,sys
d=json.load(sys.stdin)
for f in (((d.get('data') or {}).get('__type') or {}).get('fields') or []):
    if 'owLevel' in f['name']:
        print('$LABEL',f['name'],'args=',[(a['name'],(a.get('type') or {}).get('name') or ((a['type'].get('ofType') or {}).get('name'))) for a in (f.get('args') or [])])
" >> "$OUT" 2>&1
cat "$OUT"
