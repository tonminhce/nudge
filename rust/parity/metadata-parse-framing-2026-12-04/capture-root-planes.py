"""Where does each side declare the six `op-extra` roots?

The ledger reads these as port-only roots, but the port declares them on the metadata plane while the
reference may declare the same operation under another name or on the core plane. If a root exists on
the reference core plane, the parity answer is a move rather than a removal, and the frontend callers
(`front-app/src/record_merge.rs:30`, `front-core/src/file_upload.rs:13/:14/:16`) keep working.

Read-only: two introspection queries per side per plane, no mutation sent.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3095"
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc
PORT_TOKEN = json.load(open("/tmp/mc-ae-port-token.json"))["token"]

ROOTS = [
    "completeFileUpload",
    "createFileUpload",
    "abortFileUpload",
    "currentWorkspace",
    "recordPermissions",
    "search",
    "resolveFileUpload",
    "uploadFile",
]

QUERY = (
    "query{ __schema{ queryType{ fields{ name type{ kind name ofType{ kind name ofType{ name } } } } }"
    " mutationType{ fields{ name type{ kind name ofType{ kind name ofType{ name } } } } } } }"
)


def gql(base, path, token, host):
    headers = {
        "Content-Type": "application/json",
        "Origin": base,
        "Authorization": "Bearer " + token,
    }
    if host:
        headers["Host"] = host
    body = json.dumps({"query": QUERY}).encode()
    req = urllib.request.Request(base + path, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return json.loads(resp.read().decode("utf-8", "replace"))
    except urllib.error.HTTPError as err:
        return {"httpError": err.code, "body": err.read().decode("utf-8", "replace")[:200]}


def shape(t):
    if not t:
        return "?"
    if t.get("name"):
        return t["name"]
    inner = t.get("ofType") or {}
    return "%s%s" % (t.get("kind"), shape(inner) if inner else "")


for label, base, token, host in (
    ("ref ", REF, REF_TOKEN["token"], REF_HOST),
    ("port", PORT, PORT_TOKEN, None),
):
    for path in ("/metadata", "/graphql"):
        data = gql(base, path, token, host)
        schema = (data.get("data") or {}).get("__schema")
        if not schema:
            print("PLANES %s %s -> %s" % (label, path, json.dumps(data)[:220]))
            continue
        for kind, key in (("query", "queryType"), ("mutation", "mutationType")):
            fields = {f["name"]: shape(f.get("type")) for f in (schema.get(key) or {}).get("fields", [])}
            found = {name: fields[name] for name in ROOTS if name in fields}
            print("PLANES %s %s %s total=%d hit=%s" % (label, path, kind, len(fields), found or "{}"))
            missing = [n for n in ROOTS if n not in fields]
            print("PLANES %s %s %s absent=%s" % (label, path, kind, missing))
