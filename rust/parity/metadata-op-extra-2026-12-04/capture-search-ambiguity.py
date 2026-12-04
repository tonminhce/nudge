"""Follow-up on three defects in `capture-root-existence.py`'s output.

1. The `search` leg on the reference core plane returned three validation errors and I printed only the
   first, which mentioned `SearchRecord` — that is inconsistent with the name census, which found no
   `search` root there. Full message list, both ref planes.
2. The census used `objectRecordCounts` on `/graphql`, where it does not exist. Its real plane and
   selection shape are captured first, then the count runs before and after a probe.
3. The EQUIV leg read only 1200 bytes, so the introspection body was unparsable. Whole body now, with the
   arg list rendered for the candidate search equivalents.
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

SEARCH_LEG = "query{ search { edges { node { id } } } }"
CANDIDATES = ("commandMenuItems", "commandMenuItem", "objectRecordCounts", "recordPermissions")
CAND_QUERY = "query{ __schema{ queryType{ fields{ name args{ name type{ kind name ofType{ kind name } } } } } } }"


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


def type_str(t):
    if not t:
        return "?"
    if t.get("name"):
        return t["name"]
    inner = t.get("ofType") or {}
    if t.get("kind") == "LIST":
        return "[%s]" % type_str(inner)
    if t.get("kind") == "NON_NULL":
        return "%s!" % type_str(inner)
    return t.get("kind", "?")


print("=== full error list for the search leg")
for label, base, path, token, host in (
    ("ref /metadata", REF, "/metadata", REF_TOKEN["token"], REF_HOST),
    ("ref /graphql ", REF, "/graphql", REF_TOKEN["token"], REF_HOST),
    ("port /graphql", PORT, "/graphql", PORT_TOKEN, None),
):
    status, data = gql(base, path, token, host, SEARCH_LEG)
    errs = data.get("errors") or []
    print("SEARCH %s http=%s errors=%d" % (label, status, len(errs)))
    for e in errs:
        print("   - [%s] %s" % ((e.get("extensions") or {}).get("code"), e.get("message", "")[:160]))
    if not errs:
        print("   data=%s" % json.dumps(data.get("data"))[:200])

print("=== candidate root signatures on the reference metadata plane")
status, data = gql(REF, "/metadata", REF_TOKEN["token"], REF_HOST, CAND_QUERY)
fields = ((data.get("data") or {}).get("__schema") or {}).get("queryType", {}).get("fields", [])
for f in fields:
    if f["name"] in CANDIDATES:
        args = ", ".join("%s:%s" % (a["name"], type_str(a.get("type"))) for a in (f.get("args") or []))
        print("CAND ref /metadata %s(%s)" % (f["name"], args))
names = sorted(f["name"] for f in fields)
print("CAND ref /metadata roots matching /search|command|count/ = %s" % [n for n in names if any(k in n.lower() for k in ("search", "command", "count"))])
status, data = gql(PORT, "/graphql", PORT_TOKEN, None, CAND_QUERY)
fields = ((data.get("data") or {}).get("__schema") or {}).get("queryType", {}).get("fields", [])
names = sorted(f["name"] for f in fields)
print("CAND port /graphql roots matching /search|command|count/ = %s" % [n for n in names if any(k in n.lower() for k in ("search", "command", "count"))])
