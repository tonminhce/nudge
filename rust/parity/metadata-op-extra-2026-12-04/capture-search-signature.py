"""The reference's core-plane `search` root: signature, shape, and why `__schema` does not list it.

`capture-root-existence.py` showed the reference refusing `search` on `/metadata` at execution time
(`Cannot query field`) but accepting it on `/graphql` with two required arguments (`searchInput String!`,
`limit Int!`) — while the root-name dump of `/graphql` contains no `search`. That means the reference's
core introspection hides roots its executor still resolves, so an `op-extra` row built from that dump is
not evidence of absence. This file pins the real signature: an unknown-argument leg makes graphql-js
enumerate the accepted names, a wrong-type leg states the declared types, and a valid leg returns the
connection shape. Record census on `/metadata` (`objectRecordCounts` takes no arguments) runs before and
after; nothing here writes a row.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3095"
REF_TOKEN = json.load(open("/tmp/mc-ae-ref-token.json"))
PORT_TOKEN = json.load(open("/tmp/mc-ae-port-token.json"))["token"]
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

CENSUS = "query{ objectRecordCounts { __typename } }"

LEGS = (
    ("unknown-arg", 'query{ search(searchInput:"a", limit:1, zzz:1) { edges { node { __typename } } } }'),
    ("wrong-types", 'query{ search(searchInput:1, limit:"x") { edges { node { __typename } } } }'),
    ("valid-min", 'query{ search(searchInput:"acme", limit:2) { edges { node { __typename } } } }'),
    ("conn-fields", 'query{ search(searchInput:"acme", limit:2) { pageInfo { __typename } } }'),
    ("node-inline", 'query{ search(searchInput:"acme", limit:2) { edges { node { id } } } }'),
    ("extra-arg-after", 'query{ search(searchInput:"a", limit:1, after:"x") { edges { node { __typename } } } }'),
    (
        "extra-arg-objects",
        'query{ search(searchInput:"a", limit:1, includedObjectNameSingulars:["company"]) { edges { node { __typename } } } }',
    ),
    (
        "extra-arg-filter",
        'query{ search(searchInput:"a", limit:1, filter:{}) { edges { node { __typename } } } }',
    ),
    ("scalar-node", 'query{ search(searchInput:"a", limit:1) { nodes { __typename } } }'),
)

TYPE_ARGS = "query{ __schema{ queryType{ fields{ name args{ name type{ kind name ofType{ kind name ofType{ kind name ofType{ name } } } } } } } } }"


def gql(base, path, token, host, query):
    headers = {"Content-Type": "application/json", "Origin": base, "Authorization": "Bearer " + token}
    if host:
        headers["Host"] = host
    req = urllib.request.Request(
        base + path, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8", "replace"))
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"raw": raw[:300]}


def show(label, path, status, data, note=""):
    errs = data.get("errors") or []
    if errs:
        msgs = " | ".join(
            "%s:%s" % ((e.get("extensions") or {}).get("code"), e.get("message", "")[:150]) for e in errs
        )
        print("SEARCH %-18s %-10s http=%s errors=%d %s%s" % (label, path, status, len(errs), msgs, note))
    else:
        print("SEARCH %-18s %-10s http=%s data=%s%s" % (label, path, status, json.dumps(data.get("data"))[:220], note))


print("CENSUS before ref /metadata %s" % json.dumps(gql(REF, "/metadata", REF_TOKEN["token"], REF_HOST, CENSUS)[1])[:200])
for label, query in LEGS:
    for path in ("/graphql", "/metadata"):
        host = REF_HOST if path == "/graphql" else REF_HOST
        status, data = gql(REF, path, REF_TOKEN["token"], host, query)
        show("ref " + label, path, status, data)
status, data = gql(PORT, "/graphql", PORT_TOKEN, None, LEGS[2][1])
show("port valid-min", "/graphql", status, data)
print("CENSUS after  ref /metadata %s" % json.dumps(gql(REF, "/metadata", REF_TOKEN["token"], REF_HOST, CENSUS)[1])[:200])

print("=== deep arg types for the roots the reference metadata plane declares")
status, data = gql(REF, "/metadata", REF_TOKEN["token"], REF_HOST, TYPE_ARGS)
for f in ((data.get("data") or {}).get("__schema") or {}).get("queryType", {}).get("fields", []):
    if f["name"] in ("recordPermissions", "search", "objectRecordCounts"):
        print("ARGS ref /metadata %s %s" % (f["name"], json.dumps(f.get("args"))[:300]))
