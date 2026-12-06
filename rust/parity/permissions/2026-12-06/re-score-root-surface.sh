#!/bin/bash
# Fresh two-sided re-score of the 12 lost root-surface rows (PR-63..PR-74).
# Reference half: /metadata introspection with a token minted inside this script.
# Port half: only asked when a lane port is answering on LANE_PORT.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/permissions-parity
cd "$WT" || exit 3
LANE_PORT=${LANE_PORT:-3114}
OUT=/tmp/pr-rescore.txt
NAMES="createOneRole deleteOneRole updateOneRole updateWorkspaceMemberRole updateWorkspaceMemberSettings upsertRowLevelPermissionRules upsertObjectPermissions upsertFieldPermissions upsertPermissionFlags assignRoleToAgent assignRoleToApiKey removeRoleFromAgent"

ask_names() { # origin token_file label
  local origin="$1" tf="$2" label="$3"
  local tok
  tok=$(python3 -c "import json;d=json.load(open('$tf'));print(d.get('accessToken') or d.get('token') or '')" 2>/dev/null)
  curl -s -m 30 -X POST "$origin/metadata" -H "authorization: Bearer $tok" -H 'content-type: application/json' \
    --data '{"query":"query{__schema{mutationType{fields{name}} queryType{fields{name}}}}"}' \
  | python3 -c "
import json,sys
names='''$NAMES'''.split()
d=json.load(sys.stdin)
sch=(d.get('data') or {}).get('__schema') or {}
muts=[f['name'] for f in (sch.get('mutationType') or {}).get('fields') or []]
qrys=[f['name'] for f in (sch.get('queryType') or {}).get('fields') or []]
print('$label','mut=',len(muts),'qry=',len(qrys))
if not muts:
    print('   FRAME_ERR',json.dumps(d.get('errors'))[:180])
for n in names:
    print('   ',n,'served' if n in muts else 'ABSENT')
" >> "$OUT" 2>&1
}

python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-pr.json > /tmp/pr-rescore-mint.log 2>&1
echo "REF_MINT_RC=$?" >> "$OUT"
ask_names http://127.0.0.1:3001 /tmp/ref-token-pr.json REF

if lsof -nP -iTCP:"$LANE_PORT" -sTCP:LISTEN -t > /dev/null 2>&1; then
  PORT_LISTENING=yes
  [ -f /tmp/pr-lane/port-token.json ] || python3 rust/tools/mint-port-token.py "http://127.0.0.1:$LANE_PORT" /tmp/pr-lane/port-token.json > /tmp/pr-rescore-portmint.log 2>&1
  ask_names "http://127.0.0.1:$LANE_PORT" /tmp/pr-lane/port-token.json PORT
else
  PORT_LISTENING=no
  echo "PORT side not asked: nothing listening on $LANE_PORT" >> "$OUT"
fi
echo "PORT_LISTENING=$PORT_LISTENING" >> "$OUT"
cat "$OUT"
