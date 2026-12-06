#!/bin/bash
set -u
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
source rust/tools/pg-shared.sh 2>/dev/null || true
REF=http://127.0.0.1:3001
# re-mint a reference token (read-only), then probe with a countable query before writing any capture
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-auth.json >/tmp/mint.out 2>&1
RT="$(python3 -c 'import json,sys;print(json.load(open("/tmp/ref-token-auth.json")).get("token",""))' 2>/dev/null)"
echo "TOKEN_LEN=${#RT}"
# countable probe
curl -s "$REF/metadata" -H "content-type: application/json" -H "authorization: Bearer $RT" \
  -d '{"query":"query { currentUser { id email } }"}' >/tmp/refprobe.json 2>&1
echo "PROBE=$(head -c 300 /tmp/refprobe.json)"
echo "=====INTROSPECT 5 bearer carrier roots (read-only schema)====="
for t in SignUpInNewWorkspaceOutput ActivateWorkspaceOutput ImpersonateOutput ImpersonateData AcceptWorkspaceInvitationOutput WorkspaceInvitationSendOut SendInvitationsOut; do
  echo "--- __type $t ---"
  curl -s "$REF/metadata" -H "content-type: application/json" -H "authorization: Bearer $RT" \
    -d "{\"query\":\"query { __type(name: \\\"$t\\\") { name kind fields { name type { name kind ofType { name kind } } } } }\"}" | head -c 500
  echo
done
echo "=====Mutation root: the 5 field signatures + return types====="
curl -s "$REF/metadata" -H "content-type: application/json" -H "authorization: Bearer $RT" \
  -d '{"query":"query { __schema { mutationType { fields { name args { name type { name kind ofType { name } } } type { name kind ofType { name } } } } } }"}' \
  | python3 -c 'import json,sys
d=json.load(sys.stdin)
f=d["data"]["__schema"]["mutationType"]["fields"]
want={"signUpInNewWorkspace","activateWorkspace","impersonate","stopImpersonation","sendInvitations","acceptWorkspaceInvitation","acceptUserInvitationsByVerifyEmail"}
for x in f:
  if x["name"] in want:
    args=",".join("%s:%s"%(a["name"],(a["type"].get("name") or (a["type"].get("ofType") or {}).get("name"))) for a in x["args"])
    ret=(x["type"].get("name") or (x["type"].get("ofType") or {}).get("name"))
    print("%s(%s) -> %s"%(x["name"],args,ret))'
echo "=====Query root: invitation list + accept-ish fields====="
curl -s "$REF/metadata" -H "content-type: application/json" -H "authorization: Bearer $RT" \
  -d '{"query":"query { __schema { queryType { fields { name type { name kind ofType { name } } } } } }"}' \
  | python3 -c 'import json,sys
d=json.load(sys.stdin)
f=d["data"]["__schema"]["queryType"]["fields"]
for x in f:
  n=x["name"]
  if any(k in n.lower() for k in ("invitation","impersonat","workspace")):
    ret=(x["type"].get("name") or (x["type"].get("ofType") or {}).get("name"))
    print("%s -> %s"%(n,ret))' 2>/dev/null || echo "(query introspection parse issue)"
