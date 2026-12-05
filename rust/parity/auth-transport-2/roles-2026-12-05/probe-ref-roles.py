#!/usr/bin/env python3
"""Read-only reference capture for the /auth/roles capability.

Introspects the getRoles root (args + return type + Role fields), asks the root with the live
reference token, and checks whether the REST path is routed at all. Prints no token value.
"""
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/ci-ref-token.json"))["token"]


def gql(query, endpoint="/metadata"):
    req = urllib.request.Request(
        REF + endpoint,
        data=json.dumps({"query": query}).encode(),
        headers={"content-type": "application/json", "authorization": "Bearer " + TOKEN},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, raw[:200]


def rest(path, method="GET"):
    req = urllib.request.Request(REF + path, headers={"authorization": "Bearer " + TOKEN}, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return r.status, r.headers.get("content-type"), r.read().decode()[:220]
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("content-type"), e.read().decode()[:220]


print("TOKEN len=%d exp_in=%s" % (len(TOKEN), json.load(open("/tmp/ci-ref-token.json")).get("exp")))

st, body = gql("{ __schema { queryType { fields(includeDeprecated:true) "
               "{ name args{ name type{ kind name ofType{ kind name } } } type{ kind name ofType{ kind name } } } } } }")
fields = (((body.get("data") or {}).get("__schema") or {}).get("queryType") or {}).get("fields") or []
hits = [f for f in fields if "role" in f["name"].lower()]
print("getRoles-introspect http=%s role-ish-roots=%s" % (st, [f["name"] for f in hits]))
for f in hits:
    print("  %s args=%s -> %s" % (
        f["name"],
        [(a["name"], a["type"].get("name") or (a["type"].get("ofType") or {}).get("name") or a["type"]["kind"]) for a in f["args"]],
        f["type"].get("name") or ((f["type"].get("ofType") or {}).get("name")) or f["type"]["kind"]))

for tn in ("Role",):
    st, body = gql('{ __type(name:"%s") { kind name fields(includeDeprecated:true) '
                   '{ name type{ kind name ofType{ kind name ofType{ kind name } } } } } }' % tn)
    t = (body.get("data") or {}).get("__type") if isinstance(body, dict) else None
    if not t:
        print("%s-type http=%s body=%s" % (tn, st, str(body)[:160]))
        continue
    print("%s kind=%s fields=%s" % (tn, t["kind"], [
        (f["name"], f["type"].get("name") or ((f["type"].get("ofType") or {}).get("name")) or f["type"]["kind"])
        for f in (t.get("fields") or [])]))

st, body = gql("{ getRoles { id key label isWorkspaceDefault } }")
print("REF { getRoles { id key label isWorkspaceDefault } } -> http=%s %s" % (
    st, str(body.get("data") if isinstance(body, dict) and body.get("data") is not None else body)[:300]))

for p in ("/auth/roles", "/auth/api-keys"):
    print("REF GET %s -> http=%s ct=%s body=%s" % ((p,) + rest(p)))
