#!/usr/bin/env python3
"""Two-sided wire capture of the 32 core filter types (ledger #312).

Reads only: every request is a `__type` introspection document, so no row is written on either side.

  python3 capture-type-shapes-two-sided.py <ref-token-json> <port-token-json> <port-base> <out-json>

For each of the 32 names the script asks BOTH servers for kind, name and the ordered inputFields
list with each member's rendered type (nullability included), its defaultValue and its
isDeprecated/deprecationReason pair, then scores:

  kind          the reference's declared kind equals the port's
  members       the ordered `name:KIND:rendered` signature lists are equal
  no-defaults   neither side ships a defaultValue on any member
  no-deprec     neither side marks any member deprecated

`AGREE n/32` is the headline: a name the port does not declare cannot be compared, so it counts as a
divergence rather than a skip. The reference half is re-fetched live here instead of being read from
`reference-type-shapes.json` so a stale capture cannot be scored as agreement.
"""

import json
import os
import sys
import urllib.parse
import urllib.request

REF_BASE = "http://127.0.0.1:3001"
REF_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
NAMES = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "names.json")))
TYPE_REF = (
    "kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"
)
DOC = (
    "query { __type(name: \"%s\") { kind name inputFields { name defaultValue isDeprecated "
    "deprecationReason type { %s } } } }"
)


def render(t):
    if not t:
        return "?"
    kind = t.get("kind")
    if kind == "NON_NULL":
        return render(t.get("ofType")) + "!"
    if kind == "LIST":
        return "[" + render(t.get("ofType")) + "]"
    return t.get("name") or "?"


def post(base, name, token, host=None):
    headers = {"content-type": "application/json", "authorization": "Bearer " + token,
               "cookie": "token=%s" % token}
    if host:
        headers["host"] = host
    req = urllib.request.Request(
        base + "/graphql",
        data=json.dumps({"query": DOC % (name, TYPE_REF)}).encode(),
        headers=headers,
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=45) as response:
        return json.loads(response.read().decode()), response.status


def shape(side, name, token):
    base = REF_BASE if side == "reference" else PORT_BASE
    host = REF_HOST if side == "reference" else None
    body, status = post(base, name, token, host)
    t = (body.get("data") or {}).get("__type")
    if not t:
        return {"http": status, "present": False, "raw": json.dumps(body)[:200]}
    members = t.get("inputFields") or []
    return {
        "http": status,
        "present": True,
        "kind": t.get("kind"),
        "members": ["%s:%s:%s" % (m["name"], (m.get("type") or {}).get("kind"), render(m["type"]))
                    for m in members],
        "defaults": [m["name"] for m in members if m.get("defaultValue")],
        "deprecated": [m["name"] for m in members if m.get("isDeprecated")],
    }


def main():
    global PORT_BASE, REF_HOST
    ref_creds = json.load(open(sys.argv[1]))
    ref_token = ref_creds["token"]
    REF_HOST = urllib.parse.urlparse(ref_creds["origin"]).netloc or REF_HOST
    port_token = json.load(open(sys.argv[2]))["token"]
    PORT_BASE = sys.argv[3]
    out = sys.argv[4]
    result = {}
    agreed = 0
    for name in NAMES:
        ref = shape("reference", name, ref_token)
        port = shape("port", name, port_token)
        same = (
            ref.get("present")
            and port.get("present")
            and ref.get("kind") == port.get("kind")
            and ref.get("members") == port.get("members")
            and not ref.get("defaults")
            and not port.get("defaults")
            and not ref.get("deprecated")
            and not port.get("deprecated")
        )
        agreed += 1 if same else 0
        result[name] = {"reference": ref, "port": port, "agree": same}
        if not same:
            print("DIFFER %s ref=%s/%s port=%s/%s"
                  % (name, ref.get("present"), ref.get("kind"),
                     port.get("present"), port.get("kind")))
            for index in range(max(len(ref.get("members") or []), len(port.get("members") or []))):
                left = (ref.get("members") or [])[index:index + 1]
                right = (port.get("members") or [])[index:index + 1]
                if left != right:
                    print("  slot %d ref=%s port=%s" % (index, left, right))
    json.dump({"referenceBase": REF_BASE, "referenceHostHeader": REF_HOST,
               "portBase": PORT_BASE, "readsOnly": True, "count": len(NAMES),
               "types": result}, open(out, "w"), indent=2, sort_keys=True)
    print("AGREE %d/%d" % (agreed, len(NAMES)))
    print("CAPTURED %s" % out)


main()
