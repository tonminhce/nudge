"""Generate a metadata selection-validation registry from the live reference introspection.

BFS from the 10 reference-only metadata root ops' return types, collecting every reachable
OBJECT type -> [(field, returnNamedType)] so Nudge can reject unknown subfields with the same
graphql-js message. Read-only introspection.
"""

import json
import os
import urllib.error
import urllib.request

REF = json.load(open(os.environ.get("REF_TARGET_FILE", "/tmp/ref-token-creds.json")))

ROOTS = {
    "objects": "ObjectConnection",
    "getPageLayouts": "PageLayout",
    "findManyApplications": "Application",
    "myConnectedAccounts": "ConnectedAccountPublicDTO",
    "frontComponents": "FrontComponent",
    "findManyLogicFunctions": "LogicFunction",
    "navigationMenuItems": "NavigationMenuItem",
    "minimalMetadata": "MinimalMetadata",
    "checkUserExists": "CheckUserExist",
    "trackAnalytics": "Analytics",
}

FIELDS_Q = """
query F($name: String!) {
  __type(name: $name) {
    name
    kind
    fields(includeDeprecated: true) {
      name
      type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
    }
  }
}
"""


def call(query, variables):
    origin = REF["origin"]
    host = origin.split("://", 1)[1]
    url = (
        "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
        if (".localhost" in host or host.startswith("localhost:"))
        else origin + "/metadata"
    )
    body = json.dumps({"query": query, "variables": variables}).encode()
    headers = {"Content-Type": "application/json", "Authorization": "Bearer " + REF["token"]}
    if ".localhost" in host or host.startswith("localhost:"):
        headers["Host"] = host
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    with urllib.request.urlopen(req, timeout=90) as r:
        return json.loads(r.read())


def named(t):
    while t and not t.get("name"):
        t = t.get("ofType")
    return (t.get("kind"), t.get("name")) if t else (None, None)


types = {}
queue = list(ROOTS.values()) + ["Query"]
seen = set()
while queue:
    name = queue.pop(0)
    if name in seen:
        continue
    seen.add(name)
    payload = call(FIELDS_Q, {"name": name})
    node = (payload.get("data") or {}).get("__type")
    if not node or node.get("kind") != "OBJECT":
        continue
    entry = {}
    for f in node.get("fields") or []:
        kind, tname = named(f["type"])
        entry[f["name"]] = (kind, tname)
        if kind in ("OBJECT", "INTERFACE") and tname and tname not in seen:
            queue.append(tname)
    types[name] = entry

json.dump(types, open("/tmp/ref-metadata-registry.json", "w"), indent=2, sort_keys=True)
print("collected", len(types), "object types")
for tname in sorted(types):
    print(" ", tname, len(types[tname]), "fields")
