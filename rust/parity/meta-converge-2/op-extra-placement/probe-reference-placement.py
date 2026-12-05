"""op-extra placement probe — current tip, live reference, read-only.

For each root, ask BOTH reference planes for it with a minimal, argument-omitted
selection. Validation runs before auth and before any resolver, so:
  - a plane that does NOT declare the root answers `Cannot query field "<root>"`;
  - a plane that DOES declare it answers a field-specific error (missing required
    argument / needs a subselection) — proving presence without executing anything.
No resolver runs, so nothing can persist. Classification is from the message text.
"""

import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
REF_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi"

ROOTS = {
    "recordPermissions": "query { recordPermissions }",
    "createFileUpload": "mutation { createFileUpload }",
    "completeFileUpload": "mutation { completeFileUpload }",
    "search": "query { search }",
}
PLANES = ("/metadata", "/graphql")


def probe(path, query):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(
        REF + path,
        data=body,
        headers={
            "Content-Type": "application/json",
            "Host": REF_HOST,
            "Origin": REF,
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return json.loads(resp.read().decode("utf-8", "replace"))
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return json.loads(raw)
        except json.JSONDecodeError:
            return {"httpError": err.code, "raw": raw[:300]}


def classify(doc):
    errors = doc.get("errors") or []
    joined = " | ".join(e.get("message", "") for e in errors)
    if "Cannot query field" in joined:
        return "ABSENT", joined
    if errors:
        return "PRESENT", joined
    return "ANSWERED", json.dumps(doc.get("data"))[:200]


rows = {}
for root, query in ROOTS.items():
    rows[root] = {}
    for path in PLANES:
        doc = probe(path, query)
        kind, detail = classify(doc)
        rows[root][path] = {"classification": kind, "detail": detail, "raw": doc}
        print("%-20s %-11s -> %-9s %s" % (root, path, kind, detail[:120]))

with open(
    "rust/parity/meta-converge-2/op-extra-placement/reference-placement-probe.json",
    "w",
) as fh:
    json.dump(rows, fh, indent=2, sort_keys=True)
print("\nwrote reference-placement-probe.json")
