"""Signed two-plane placement probe — current tip, live reference.

The reference's core transport answers `Authentication required` before schema
validation, so an anonymous probe cannot read core placement. With a read-only
minted token, each root is requested with its arguments OMITTED: presence yields a
field-specific validation error (missing required argument / needs subselection)
and absence yields `Cannot query field`. Neither form executes a resolver, so no
row is written even though the caller is authenticated. This settles the `search`
question — served on ref core but hidden from its __schema.
"""

import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
tok = json.load(open("/tmp/mc-av-ref-token.json"))
REF_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi"
TOKEN = tok["token"]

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
            "Authorization": "Bearer " + TOKEN,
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


def classify(root, doc):
    errors = doc.get("errors") or []
    joined = " | ".join(e.get("message", "") for e in errors)
    if "Cannot query field" in joined:
        return "ABSENT", joined
    if "Authentication required" in joined:
        return "GATED", joined
    if errors:
        return "PRESENT", joined
    return "ANSWERED", json.dumps(doc.get("data"))[:200]


rows = {}
for root, query in ROOTS.items():
    rows[root] = {}
    for path in PLANES:
        doc = probe(path, query)
        kind, detail = classify(root, doc)
        rows[root][path] = {"classification": kind, "detail": detail, "raw": doc}
        print("SIGNED %-20s %-11s -> %-9s %s" % (root, path, kind, detail[:110]))

with open(
    "rust/parity/meta-converge-2/op-extra-placement/reference-placement-signed.json",
    "w",
) as fh:
    json.dump(rows, fh, indent=2, sort_keys=True)
print("\nwrote reference-placement-signed.json")
