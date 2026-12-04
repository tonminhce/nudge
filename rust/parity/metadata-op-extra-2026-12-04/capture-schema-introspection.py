"""Ask the reference's metadata plane whether it serves `__schema`, and what it answers.

The ledger's `port/metadata/introspection` row claims the port refuses `__schema`/`__type` where the
reference serves them. This is the reference half of that pair, read-only and signed: the schema roots,
the whole type list by kind, the directive set, and one fully-shaped field walk.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request
from collections import Counter

REF = "http://127.0.0.1:3001"
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-aw-ref-token.json")))
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

LEGS = (
    (
        "schema_roots",
        "query{ __schema{ queryType{name} mutationType{name} description } }",
    ),
    ("type_count", "query{ __schema{ types{ name kind } } }"),
    (
        "directives",
        "query{ __schema{ directives{ name locations args{ name type{ kind name ofType{ kind name } } } } } }",
    ),
    (
        "field_shape",
        "query{ __schema{ queryType{ fields{ name args{ name type{ kind name ofType{ kind name"
        " ofType{ kind name } } } } type{ kind name ofType{ kind name } } } } } }",
    ),
)


def post(document):
    request = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps({"query": document}).encode(),
        headers={
            "Content-Type": "application/json",
            "Origin": REF,
            "Host": REF_HOST,
            "Authorization": "Bearer " + REF_TOKEN["token"],
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=180) as response:
            return response.status, response.read().decode()
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode()


for label, document in LEGS:
    status, body = post(document)
    print("LEG %s http=%s bytes=%d" % (label, status, len(body)))
    parsed = json.loads(body) if status == 200 else {}
    if label == "type_count":
        types = parsed.get("data", {}).get("__schema", {}).get("types")
        if types:
            kinds = Counter(entry["kind"] for entry in types)
            print("  types=%d by_kind=%s" % (len(types), dict(sorted(kinds.items()))))
        else:
            print("  body=%s" % body[:220])
    elif label == "directives":
        directives = parsed.get("data", {}).get("__schema", {}).get("directives")
        print("  directives=%s" % ([d["name"] for d in directives] if directives else body[:220]))
    else:
        print("  %s" % body[:240])
