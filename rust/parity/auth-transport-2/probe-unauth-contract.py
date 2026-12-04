import json, urllib.request, urllib.error

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3073"

# Exactly the requests the red "expected 401" legs send, with the same unauthenticated
# credentials. Nothing here can write: no valid token or session exists on the reference,
# and every body is empty or garbage.
LEGS = [
    ("me without token", "GET", "/auth/me", None, {}),
    ("me with cookie without opt-in", "GET", "/auth/me", None,
     {"cookie": "twenty-session=sess_notreal"}),
    ("session token as bearer rejected", "GET", "/auth/me", None,
     {"authorization": "Bearer sess_notreal"}),
    ("signed out session rejected", "GET", "/auth/me", None,
     {"cookie": "twenty-session=sess_revoked", "x-twenty-session-cookie": "1"}),
    ("tokens: invitations need auth", "GET", "/auth/workspace-invitations", None, {}),
    ("tokens: invitations list needs auth", "POST", "/auth/workspace-invitations",
     {}, {}),
    ("rest: unauthenticated list", "GET", "/rest/people", None, {}),
    ("rest: unauthenticated list objects", "GET", "/rest/objects", None, {}),
    ("workspace creation needs auth", "POST", "/auth/workspace", {}, {}),
    ("impersonation start needs auth", "POST", "/auth/impersonate", {}, {}),
    ("stop impersonation needs auth", "POST", "/auth/stop-impersonation", {}, {}),
    ("api key creation needs auth", "POST", "/auth/api-keys", {}, {}),
    ("renewal without session", "POST", "/auth/token", {"refreshToken": "garbage"}, {}),
    ("login token with no creds", "POST", "/auth/login-token", {}, {}),
    ("sign out without session", "POST", "/auth/sign-out", {}, {}),
]


def probe(origin, method, path, body, headers):
    req = urllib.request.Request(origin + path,
                                 data=json.dumps(body).encode() if body is not None else None,
                                 headers={"content-type": "application/json", **headers},
                                 method=method)
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return {"http": r.status, "body": r.read().decode("utf-8", "replace")[:300]}
    except urllib.error.HTTPError as e:
        return {"http": e.code, "body": e.read().decode("utf-8", "replace")[:300]}
    except Exception as e:
        return {"error": "%s: %s" % (type(e).__name__, str(e)[:120])}


rows = []
for name, method, path, body, headers in LEGS:
    ref = probe(REF, method, path, body, headers)
    port = probe(PORT, method, path, body, headers)
    rows.append({"leg": name, "method": method, "path": path, "reference": ref, "port": port})
    print("%-34s %-5s %-30s REF=%s %-46s PORT=%s %s" % (
        name, method, path, ref.get("http"), (ref.get("body") or ref.get("error"))[:46],
        port.get("http"), (port.get("body") or port.get("error"))[:70]))

json.dump(rows, open("/tmp/unauth-contract.json", "w"), indent=1)
