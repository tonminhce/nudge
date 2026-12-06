#!/usr/bin/env python3
"""One-off read-only probe: the reference shapes of the parent types the carrier rows need.

Writes nothing; answers the question the eleven-type spec does not cover — what the reference declares
for MarketplaceAppRole and EventSubscription, whose fields are the only paths to the event types.
"""

import json
import urllib.request

CRED = "/tmp/ref-token-creds.json"
REF = "http://127.0.0.1:3001/metadata"
NAMES = ["MarketplaceAppRole", "EventSubscription", "EnqueueJobsResult", "EventLogQueryResult"]


def call(query):
    creds = json.load(open(CRED))
    req = urllib.request.Request(
        REF,
        data=json.dumps({"query": query}).encode(),
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + creds["token"],
            "host": creds["origin"].split("://", 1)[1],
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=25) as resp:
        return json.load(resp)


def flat(t):
    if not t:
        return "?"
    if t.get("kind") == "NON_NULL":
        return flat(t.get("ofType")) + "!"
    if t.get("kind") == "LIST":
        return "[" + flat(t.get("ofType")) + "]"
    return t.get("name") or "?"


def sel(depth):
    return "name" if depth == 0 else "kind name ofType { %s }" % sel(depth - 1)


for name in NAMES:
    doc = call('query{ __type(name:"%s"){ kind fields { name type { %s } } } }' % (name, sel(4)))
    errs = [e.get("message") for e in (doc.get("errors") or [])]
    ty = (doc.get("data") or {}).get("__type")
    if not ty:
        print(f"{name}: NO_DATA errors={errs}")
        continue
    rows = [(f["name"], flat(f["type"])) for f in (ty.get("fields") or [])]
    print(f"{name}: kind={ty['kind']} fields={len(rows)}")
    for fname, fty in rows:
        print(f"   (\"{fname}\", \"{fty}\"),")
