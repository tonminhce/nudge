"""Read the reference's `RecordPermissionsDTO` shape from the metadata plane it serves.

The port declares `RecordPermissionsResult` with a bare `permissions` name, so the metadata plane
treats it as a scalar and a selection without subfields answers; the reference types it
`RecordPermissionsDTO!` and refuses the same selection. This is the contract the fix has to match, so
it is captured rather than inferred. Read-only introspection.
"""

import json
import os
import urllib.error
import urllib.request
import urllib.parse

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-ay-ref-token.json")))
HOST = urllib.parse.urlsplit(TOKEN["origin"]).netloc

QUERY = (
    "query($n:String!){ __type(name:$n){ name kind description fields{ name type{ kind name"
    " ofType{ kind name ofType{ kind name ofType{ name } } } } } inputFields{ name type{ kind name"
    " ofType{ kind name ofType{ name } } } } enumValues{ name } } }"
)


def ask(query, variables=None):
    request = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps({"query": query, "variables": variables or {}}).encode(),
        headers={
            "Content-Type": "application/json",
            "Origin": REF,
            "Host": HOST,
            "Authorization": "Bearer " + TOKEN["token"],
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=180) as resp:
            return json.loads(resp.read())
    except urllib.error.HTTPError as err:
        return {"_http": err.code, "_body": err.read(2000).decode("utf-8", "replace")}


def type_name(node, depth=0):
    if not node or depth > 6:
        return "?"
    if node.get("name"):
        return node["name"]
    inner = type_name(node.get("ofType"), depth + 1)
    return "[%s]" % inner if node.get("kind") == "LIST" else inner


for name in (
    "RecordPermissionsResult",
    "RecordPermissionsDTO",
    "RecordPermissionsObjectDTO",
    "RecordTargetInput",
):
    doc = ask(QUERY, {"n": name})
    node = (doc.get("data") or {}).get("__type")
    if not node:
        print("TYPE %s absent %s" % (name, json.dumps(doc)[:160]))
        continue
    fields = " ".join(
        "%s:%s" % (f["name"], type_name(f["type"])) for f in node.get("fields") or []
    )
    inputs = " ".join(
        "%s:%s" % (f["name"], type_name(f["type"])) for f in node.get("inputFields") or []
    )
    values = " ".join(v["name"] for v in node.get("enumValues") or [])
    print(
        "TYPE %s kind=%s fields=[%s] inputFields=[%s] enumValues=[%s]"
        % (name, node.get("kind"), fields, inputs, values)
    )
