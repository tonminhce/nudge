#!/usr/bin/env python3
"""Read-only reference probe: which upload-shaped root fields does the core plane publish?

Introspection only; no mutation is executed, so no row can be written on the reference.
"""

import json
import re
import sys
import urllib.request

TOKEN = json.load(open(sys.argv[1]))
ORIGIN = TOKEN["origin"]
HOST = ORIGIN.split("://", 1)[1]
BASE = "http://127.0.0.1" + HOST.split(".localhost", 1)[1]
PATTERN = re.compile(r"[Ff]ile|[Uu]pload")


def call(path, query):
    req = urllib.request.Request(
        BASE + path,
        data=json.dumps({"query": query}).encode(),
        headers={
            "content-type": "application/json",
            "host": HOST,
            "authorization": "Bearer " + TOKEN["token"],
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=45) as response:
        return json.loads(response.read().decode())


for plane, path in (("core", "/graphql"), ("metadata", "/metadata")):
    result = call(
        path,
        "query { __schema { mutationType { name fields { name "
        "type { kind name ofType { kind name ofType { kind name } } } } } } }",
    )
    if result.get("errors"):
        print(plane, "ERRORS", json.dumps(result["errors"])[:200])
        continue
    fields = result["data"]["__schema"]["mutationType"]["fields"]
    hits = [f["name"] for f in fields if PATTERN.search(f["name"])]
    print("%s %s: total=%d upload-shaped=%s" % (plane, path, len(fields), hits))
    for name in ("createFileUpload", "completeFileUpload", "abortFileUpload"):
        print("   %-20s %s" % (name, "PRESENT" if name in hits else "absent"))
