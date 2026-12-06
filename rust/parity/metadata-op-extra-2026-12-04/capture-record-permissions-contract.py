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
import os
import urllib.error
import urllib.parse
import urllib.request
import uuid

# Every one of these was a literal before: a lane that owns its own booted port (never the gate's) could not
# re-capture this file at all, so the nine `|core` rows stayed CEILING across batches even with a live reference.
REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3095")
REF_TOKEN = os.environ.get("NUDGE_REF_TOKEN_FILE", "/tmp/mc-az-ref-token.json")
PORT_TOKEN = os.environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/mc-az-tok-3095.json")
SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
QUERY = "query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS
A = str(uuid.uuid4())
B = str(uuid.uuid4())


def headers(token, origin):
    head = {
        "Content-Type": "application/json",
        "Origin": origin,
        "Authorization": "Bearer " + token["token"],
    }
    # A port token written by the local mint has no `origin` to mirror into `Host`; the reference's does, and that
    # one is required because the container routes by it. Refusing to send the header at all is what made this
    # script unusable against a lane's own booted port.
    if token.get("origin"):
        head["Host"] = urllib.parse.urlsplit(token["origin"]).netloc
    return head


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
    ("ref", REF, "/metadata", REF_TOKEN, REF),
    ("port", PORT, "/metadata", PORT_TOKEN, PORT),
    ("port-core", PORT, "/graphql", PORT_TOKEN, PORT),
    # The fourth side is what the nine `|core` CEILING rows were missing: the port's CORE-plane answer had no
    # same-plane counterpart anywhere in the tracked captures, so the emitter could only report the root-presence
    # half (`mcp-ai/ref-roots-full.json`: 116 reference query roots, `recordPermissions` not among them) and never
    # the wording. Queries only, same random UUIDs, so the read-only reference is not written by this side either.
    ("ref-core", REF, "/graphql", REF_TOKEN, REF),
)

def entry_count(doc):
    """`data.recordPermissions` length read from the FULL frame, plus the permission key set.

    The `body=` field below is sliced to 420 chars to keep the tracked file reviewable, and a leg's real answer is
    100 entries at 199 bytes each. Counting `"objectMetadataId"` inside the slice therefore reports 2 for a frame
    that served 100, which is a property of the printer and not of either side. This is the independent counter.
    """
    try:
        rows = json.loads(doc.decode("utf8", "replace"))["data"]["recordPermissions"]
    except Exception:
        return "", ""
    if not isinstance(rows, list):
        return "", ""
    keys = sorted({k for r in rows if isinstance(r, dict) for k in (r.get("permissions") or {})})
    return len(rows), ",".join(keys)


for label, base, path, key, origin in SIDES:
    token = json.load(open(key))
    for name, variables in LEGS:
        status, doc = ask(base, path, variables, token, origin)
        n, pkeys = entry_count(doc)
        stamp = "rcount=%d " % n if n != "" else ""
        stamp += "pkeys=%s " % pkeys if pkeys else ""
        print(
            "RAW side=%s leg=%s http=%s bytes=%d %sbody=%s"
            % (label, name, status, len(doc), stamp, doc.decode("utf8", "replace")[:420])
        )
