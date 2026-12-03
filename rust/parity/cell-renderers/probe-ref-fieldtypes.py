#!/usr/bin/env python3
"""Read-only probe of the live reference (:3001) metadata.

Answers the question the census cannot: does any of the four unmeasured
FieldMetadataType values (NUMERIC, RATING, POSITION, TS_VECTOR) have a field
that the reference record table would actually render? A field only reaches a
cell if it is not a system field and is not hidden, so both flags are printed.
No mutation is issued.
"""
import json, sys, urllib.request, urllib.error

TOKEN = json.load(open("/tmp/cr-ref-token.json"))
host = TOKEN["origin"].split("://", 1)[1]
url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
headers = {
    "content-type": "application/json",
    "host": host,
    "authorization": "Bearer " + TOKEN["token"],
}
query = (
    "query { objects { edges { node { id nameSingular namePlural "
    "fieldsList { id name type isSystem } } } } }"
)
req = urllib.request.Request(url, data=json.dumps({"query": query}).encode(),
                             headers=headers, method="POST")
try:
    body = urllib.request.urlopen(req, timeout=90).read().decode()
except urllib.error.HTTPError as exc:
    print("HTTP", exc.code, exc.read()[:400].decode("utf8", "replace"))
    sys.exit(1)

resp = json.loads(body)
if "errors" in resp:
    print("GRAPHQL ERR", json.dumps(resp["errors"])[:600])
    sys.exit(1)

WANT = {"RATING", "NUMERIC", "POSITION", "TS_VECTOR"}
census = {}
targets = {}
objects = 0
for edge in resp["data"]["objects"]["edges"]:
    node = edge["node"]
    objects += 1
    for field in node.get("fieldsList") or []:
        ftype = field["type"]
        census[ftype] = census.get(ftype, 0) + 1
        if ftype in WANT:
            targets.setdefault(ftype, []).append(
                f"{node['nameSingular']}.{field['name']} "
                f"isSystem={field['isSystem']}"
            )

print(f"objects scanned: {objects}")
print(f"published FieldMetadataType values seen: {len(census)}")
for ftype in sorted(census, key=lambda t: (-census[t], t)):
    marker = "  <-- task #209" if ftype in WANT else ""
    print(f"  {ftype}: {census[ftype]}{marker}")
print()
for ftype in sorted(WANT):
    rows = targets.get(ftype, [])
    renderable = [r for r in rows if "isSystem=False" in r]
    print(f"{ftype}: {len(rows)} field(s), {len(renderable)} non-system")
    for row in sorted(rows)[:12]:
        print(f"    {row}")
