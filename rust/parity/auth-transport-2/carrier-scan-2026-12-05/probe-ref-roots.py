#!/usr/bin/env python3
"""Stage 1: mint a reference token and list the real carrier root names.

Read-only: introspection plus GETs only. No mutation is executed here.
"""
import json
import subprocess
import time

CRED = "/tmp/nudge-ref-creds.json"
OUT = "/tmp/nudge-at-carrier-ref-token.json"
FAMILIES = ("apikey", "invitation", "otp", "factor", "backup", "recovery",
            "impersonat", "sso", "workspace", "role", "token")


def load_creds():
    return json.load(open(CRED))


def gql(creds, query, token=None, endpoint="/metadata"):
    headers = ["-H", "content-type: application/json", "-H", "origin: " + creds["origin"]]
    if token:
        headers += ["-H", "authorization: Bearer " + token]
    proc = subprocess.run(
        ["curl", "-s", "--max-time", "40", creds["origin"].rstrip("/") + endpoint,
         *headers, "-d", json.dumps({"query": query})],
        capture_output=True, text=True, check=True)
    return json.loads(proc.stdout)


def type_name(t):
    if not t:
        return "?"
    if t.get("name"):
        return t["name"]
    return type_name(t.get("ofType")) + ("!" if t["kind"] == "NON_NULL" else "")


def rest(creds, path, token=None):
    headers = ["-o", "/dev/null", "-w", "%{http_code}"]
    if token:
        headers += ["-H", "authorization: Bearer " + token]
    proc = subprocess.run(["curl", "-s", "--max-time", "20", "-X", "GET",
                           creds["origin"].rstrip("/") + path, *headers],
                          capture_output=True, text=True, check=True)
    return proc.stdout


creds = load_creds()
import os
access = None
if os.path.exists(OUT) and time.time() - os.path.getmtime(OUT) < 1200:
    access = json.load(open(OUT))["accessToken"]
    print("REUSE token_len=%d age=%ds" % (len(access), int(time.time() - os.path.getmtime(OUT))))
if access is None:
    data = gql(creds, "mutation { signIn(email: %s, password: %s) { availableWorkspaces "
                      "{ availableWorkspacesForSignIn { id loginToken } } } }"
               % (json.dumps(creds["email"]), json.dumps(creds["password"])))
    ws_list = ((data.get("data") or {}).get("signIn") or {}).get("availableWorkspaces", {}) \
        .get("availableWorkspacesForSignIn") or []
    if not ws_list:
        raise SystemExit("signIn produced no workspace: " + json.dumps(data)[:400])
    ws = ws_list[0]
    scoped = gql(creds, "mutation { getAuthTokensFromLoginToken(loginToken: %s, origin: %s) "
                        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
                 % (json.dumps(ws["loginToken"]), json.dumps(creds["origin"])))
    tokens = ((scoped.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens")
    if not tokens:
        raise SystemExit("getAuthTokensFromLoginToken produced no tokens: " + json.dumps(scoped)[:400])
    access = tokens["accessOrWorkspaceAgnosticToken"]["token"]
    json.dump({"accessToken": access, "origin": creds["origin"], "mintedAt": int(time.time())},
              open(OUT, "w"))
    print("MINT_OK token_len=%d" % len(access))

for kind in ("Query", "Mutation"):
    body = gql(creds, "{ __schema { %sType { fields(includeDeprecated:true) { name "
                       "args { name type { kind name ofType { kind name ofType { kind name } } } } "
                       "type { kind name ofType { kind name } } } } } }"
               % kind.lower(), access)
    if "data" not in body:
        print("%s introspection refused: %s" % (kind, json.dumps(body)[:400]))
        continue
    fields = body["data"]["__schema"][kind.lower() + "Type"]["fields"]
    print("\n=== %s roots (%d total) matching families ===" % (kind, len(fields)))
    for f in fields:
        low = f["name"].lower()
        if not any(k in low for k in FAMILIES):
            continue
        args = ", ".join("%s: %s" % (a["name"], type_name(a["type"])) for a in f["args"])
        print("%-52s (%s) -> %s" % (f["name"], args, type_name(f["type"])))

print("\n=== reference REST premise check (expect 404 = not routed) ===")
for path in ("/auth/api-keys", "/auth/api-keys/token", "/auth/api-keys/revoke",
             "/auth/workspace-invitations", "/auth/workspace-invitations/delete",
             "/auth/workspace-invitations/accept", "/auth/otp/provision",
             "/auth/otp/backup-codes/status", "/auth/otp/method/delete",
             "/auth/otp/verify", "/auth/otp/tokens", "/auth/otp/recovery/tokens",
             "/auth/otp/backup-codes", "/auth/otp/provision-user",
             "/auth/otp/recovery/generate", "/auth/impersonate",
             "/auth/stop-impersonation", "/auth/impersonation/tokens",
             "/auth/workspace", "/auth/workspace/activate", "/auth/sso/exchange-token",
             "/auth/sign-up", "/auth/tokens", "/auth/token", "/auth/sign-out"):
    print("REF GET %-40s http=%s" % (path, rest(creds, path, access)))
