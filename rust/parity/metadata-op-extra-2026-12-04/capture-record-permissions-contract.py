"""The reference's `recordPermissions` argument contract: dedup, grouping, the 100-target cap, UUID coercion.

`record-permissions.resolver.ts` groups record ids per object through a `Set`, returns `[]` for an empty
list, and throws `UserInputError("Too many permission targets")` above `MAX_PERMISSION_TARGETS = 100`.
Every one of those is a number the port's metadata plane cannot show while the root is a stub: it answers
`[]` for all of them. The cap is measured at http 200 with `data:null` (execution started) while the
required-field and UUID refusals are http 400 (pre-execution) - the phase split the coordinator recorded
in `rust/parity/core-transport-shape-2026-12-04/reference-core-writer-raw.txt`.

Queries only, with random UUIDs, so no target resolves and nothing is written.
"""

import json
import urllib.error
import urllib.parse
import urllib.request
import uuid

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3095"
SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
QUERY = "query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS
A = str(uuid.uuid4())
B = str(uuid.uuid4())


def headers(token, origin):
    return {
        "Content-Type": "application/json",
        "Origin": origin,
        "Host": urllib.parse.urlsplit(token["origin"]).netloc,
        "Authorization": "Bearer " + token["token"],
    }


def ask(base, path, variables, token, origin):
    body = json.dumps({"query": QUERY, "variables": variables}).encode()
    request = urllib.request.Request(base + path, data=body, headers=headers(token, origin), method="POST")
    try:
        with urllib.request.urlopen(request, timeout=150) as resp:
            return resp.status, resp.read(40_000)
    except urllib.error.HTTPError as err:
        return err.code, err.read(40_000)


LEGS = (
    ("duplicate-target", {"targets": [{"objectMetadataId": A, "recordId": B}] * 2}),
    ("same-object-two-records", {"targets": [
        {"objectMetadataId": A, "recordId": B},
        {"objectMetadataId": A, "recordId": str(uuid.uuid4())},
    ]}),
    ("interleaved-objects", {"targets": [
        {"objectMetadataId": A, "recordId": B},
        {"objectMetadataId": B, "recordId": A},
        {"objectMetadataId": A, "recordId": str(uuid.uuid4())},
    ]}),
    ("empty-entry", {"targets": [{}]}),
    ("over-limit-101", {"targets": [{"objectMetadataId": A, "recordId": str(uuid.uuid4())} for _ in range(101)]}),
    ("at-limit-100", {"targets": [{"objectMetadataId": A, "recordId": str(uuid.uuid4())} for _ in range(100)]}),
    ("non-uuid-string", {"targets": [{"objectMetadataId": "not-a-uuid", "recordId": B}]}),
)

SIDES = (
    ("ref", REF, "/metadata", "/tmp/mc-az-ref-token.json", REF),
    ("port", PORT, "/metadata", "/tmp/mc-az-tok-3095.json", PORT),
    ("port-core", PORT, "/graphql", "/tmp/mc-az-tok-3095.json", PORT),
)

for label, base, path, key, origin in SIDES:
    token = json.load(open(key))
    for name, variables in LEGS:
        status, doc = ask(base, path, variables, token, origin)
        print(
            "RAW side=%s leg=%s http=%s bytes=%d body=%s"
            % (label, name, status, len(doc), doc.decode("utf8", "replace")[:420])
        )
