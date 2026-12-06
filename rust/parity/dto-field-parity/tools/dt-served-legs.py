#!/usr/bin/env python3
"""Ask the live lane port the DT-21/DT-4 served questions, one node at a time."""
import json
import os
import urllib.request
import urllib.error

ORIGIN = os.environ.get("PORT_ORIGIN", "http://127.0.0.1:3078")
HOST = os.environ.get("PORT_HOST", ORIGIN.split("//", 1)[1])
TOKEN = json.load(open(os.environ.get("PORT_TOKEN_FILE",
                                "/tmp/nudge-token-dto-field-parity.json"))).get("token", "")


def gql(q):
    body = json.dumps({"query": q}).encode()
    req = urllib.request.Request(
        ORIGIN + "/metadata",
        data=body,
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + TOKEN,
            "Host": HOST,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:
            return e.code, {"raw": raw[:300]}
    except Exception as e:
        return -1, {"err": repr(e)[:200]}


ROOTS = [
    "deleteOneRole",
    "deleteView",
    "deleteViewFilterGroup",
    "deleteViewSort",
    "destroyView",
    "destroyViewFilterGroup",
    "destroyViewSort",
    "updateWorkspaceMemberSettings",
]
st, doc = gql(
    "query { __type(name: \"Mutation\") { fields { name type { kind name ofType { kind name } } } } }"
)
names = {}
if st == 200 and "data" in doc and doc["data"].get("__type"):
    for f in doc["data"]["__type"]["fields"]:
        t = f.get("type") or {}
        names[f["name"]] = t.get("name") or (t.get("ofType") or {}).get("name")
print("MUTATION_TYPE_STATUS=%s fields_returned=%d" % (st, len(names)))
print("MUTATION_ERRORS=%s" % json.dumps(doc.get("errors", []))[:300])
for r in ROOTS:
    print("ROOT_%s=%s" % (r, names.get(r, "ABSENT")))

for label, q in [
    ("bogus_getRoles", 'query { getRoles { zzzBogusDt4 } }'),
    ("bogus_webhooks", 'query { webhooks { zzzBogusDt4 } }'),
    ("edges_selection", "query { fields { edges { node { id } } } }"),
    ("edges_bare", "query { fields { edges } }"),
    ("signIn_accessToken", 'mutation { signIn { accessToken } }'),
]:
    st, doc = gql(q)
    codes = [
        (e.get("extensions") or {}).get("code") or "?"
        for e in doc.get("errors", [])
    ]
    msgs = [e.get("message", "")[:110] for e in doc.get("errors", [])]
    print("LEG %s status=%s n_errors=%d codes=%s" % (label, st, len(msgs), codes))
    for m in msgs:
        print("   msg=%s" % m)
