"""Names each side actually declares for the six `op-extra` roots.

The plane census showed the reference carries four of them on `/metadata` and none on `/graphql`,
while the port carries all six on `/graphql`. This lists every root whose name contains a fragment so
the remaining two (`search`, `abortFileUpload`) can be checked for a differently-named counterpart
instead of being called port-only from absence of an exact match.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3095"
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
PORT_TOKEN = json.load(open("/tmp/mc-ae-port-token.json"))["token"]
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

FRAGMENTS = ("upload", "file", "search", "workspace", "permission", "abort")
QUERY = (
    "query{ __schema{ queryType{ fields{ name } } mutationType{ fields{ name } } } }"
)


def gql(base, path, token, host):
    headers = {
        "Content-Type": "application/json",
        "Origin": base,
        "Authorization": "Bearer " + token,
    }
    if host:
        headers["Host"] = host
    req = urllib.request.Request(
        base + path, data=json.dumps({"query": QUERY}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return json.loads(resp.read().decode("utf-8", "replace"))
    except urllib.error.HTTPError as err:
        return {"httpError": err.code, "body": err.read().decode("utf-8", "replace")[:160]}


for label, base, token, host in (
    ("ref ", REF, REF_TOKEN["token"], REF_HOST),
    ("port", PORT, PORT_TOKEN, None),
):
    for path in ("/metadata", "/graphql"):
        data = gql(base, path, token, host)
        schema = (data.get("data") or {}).get("__schema")
        if not schema:
            print("NAMECENSUS %s %s -> %s" % (label, path, json.dumps(data)[:160]))
            continue
        for kind, key in (("query", "queryType"), ("mutation", "mutationType")):
            names = [f["name"] for f in (schema.get(key) or {}).get("fields", [])]
            hits = sorted(n for n in names if any(fr in n.lower() for fr in FRAGMENTS))
            print("NAMECENSUS %s %s %s total=%d matches=%s" % (label, path, kind, len(names), hits))
