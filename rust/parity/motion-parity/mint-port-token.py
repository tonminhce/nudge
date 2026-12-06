#!/usr/bin/env python3
"""Mint a PORT access token for the lane's own port server.

The reference token and the port token are different products' credentials: the reference carries a
workspace-scoped bearer token from /tmp/ref-token-mo.json, the port one comes from its own
signIn -> getAuthTokensFromLoginToken exchange against the lane's port. Prints a verdict only.
"""
import json
import sys
import urllib.request

port = sys.argv[1] if len(sys.argv) > 1 else "3055"
out = sys.argv[2] if len(sys.argv) > 2 else "/tmp/nudge-token-mo.json"
creds = json.load(open("/tmp/nudge-parity-creds.json"))
base = "http://127.0.0.1:" + port


def gql(path, query, token=None):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(base + path, data=body, method="POST")
    req.add_header("Content-Type", "application/json")
    if token:
        req.add_header("Authorization", "Bearer " + token)
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.loads(r.read().decode())


sign_in_query = (
    "mutation signIn { signIn(email: %s, password: %s) { availableWorkspaces "
    "{ availableWorkspacesForSignIn { id loginToken } } } }"
    % (json.dumps(creds["email"]), json.dumps(creds["password"]))
)
login = gql("/metadata", sign_in_query)
workspaces = (((login.get("data") or {}).get("signIn") or {}).get("availableWorkspaces") or {})
entries = workspaces.get("availableWorkspacesForSignIn") or []
if not entries:
    print("PORTMINT|sign_in_failed " + json.dumps(login)[:200])
    sys.exit(2)

entry = entries[0]
exchange_query = (
    'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
    "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }" % (entry["loginToken"], base)
)
exchanged = gql("/metadata", exchange_query)
tokens = (((exchanged.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens") or {})
token = (tokens.get("accessOrWorkspaceAgnosticToken") or {}).get("token")
if not token:
    print("PORTMINT|exchange_failed " + json.dumps(exchanged)[:200])
    sys.exit(2)

json.dump({"origin": base, "token": token, "workspaceId": entry["id"], "serverUrl": base},
          open(out, "w"), indent=1)
print("PORTMINT|ok workspace=%s token_len=%d" % (entry["id"], len(token)))
