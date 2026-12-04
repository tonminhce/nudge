import json
import os
import urllib.error
import urllib.request

BASE = os.environ.get("BASE", "http://127.0.0.1:3076")
LEGS = [
    ("auth surface", "GET", "/auth/me", None),
    ("auth surface", "GET", "/auth/roles", None),
    ("auth surface", "POST", "/auth/api-keys", {"name": "x"}),
    ("auth surface", "POST", "/auth/workspace", {"displayName": "x"}),
    ("auth surface", "POST", "/auth/impersonate", {"workspaceId": "0" * 36}),
    ("auth surface", "POST", "/auth/stop-impersonation", {}),
    ("auth surface", "POST", "/auth/workspace-invitations", {"emails": ["a@b.test"]}),
    ("auth surface", "GET", "/auth/workspace-invitations", None),
    ("data plane", "GET", "/rest/people?limit=2", None),
    ("data plane", "GET", "/rest/objects", None),
]
GRAPHQL_DOC = '{"query":"query { objects(paging: { first: 1 }) { edges { node { id } } } }"}'
CORE_DOC = '{"query":"query { currentUser { id } }"}'

rows = []
for plane, method, path, payload in LEGS:
    data = None if payload is None else json.dumps(payload).encode()
    req = urllib.request.Request(f"{BASE}{path}", data=data, method=method)
    req.add_header("content-type", "application/json")
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            rows.append((plane, method, path, r.status, r.read().decode("utf8", "replace")[:220]))
    except urllib.error.HTTPError as e:
        rows.append((plane, method, path, e.code, e.read().decode("utf8", "replace")[:220]))
    except Exception as e:
        rows.append((plane, method, path, None, f"{type(e).__name__}: {e}"))

for plane, path, doc in (("graphql plane", "/metadata", GRAPHQL_DOC), ("core plane", "/graphql", CORE_DOC)):
    req = urllib.request.Request(f"{BASE}{path}", data=doc.encode(), method="POST")
    req.add_header("content-type", "application/json")
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            rows.append((plane, "POST", path, r.status, r.read().decode("utf8", "replace")[:300]))
    except urllib.error.HTTPError as e:
        rows.append((plane, "POST", path, e.code, e.read().decode("utf8", "replace")[:300]))

lines = [f"{p} {m} {u} -> {st} {body}" for p, m, u, st, body in rows]
open("/tmp/plane-shapes-after.txt", "w").write("\n".join(lines) + "\n")
print("\n".join(lines))
