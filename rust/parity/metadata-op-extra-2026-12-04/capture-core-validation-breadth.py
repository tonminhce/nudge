"""Does the port's CORE plane validate a variable's TYPE, or only its use?

The tracked contract file shows the reference's core plane answering `recordPermissions` with TWO
GRAPHQL_VALIDATION_FAILED errors where the port answers ONE (`legs-record-permissions-contract.txt`).
"One instead of two" is only a finding once you can say WHICH diagnostic is missing and whether the cause is a
leaked type registration, so this capture separates them:

* `vartype-nonsense` uses a type name that exists nowhere, so a port that emits `Unknown type` at all has to
  say so. `vartype-metadata-input` uses `WorkspaceWhereInput`, a metadata-plane input the core plane does not
  declare, and `vartype-in-root` is the real `RecordTargetInput` operation. If the port omits the type
  diagnostic in all three, the gap is validation breadth and not one stale registration.
* `type-absence` asks each plane for the type by name. `__type(name:"RecordTargetInput")` returning null on
  BOTH planes is what rules out "the port's core schema leaked the input type, so there is nothing to report".
* the two `/metadata` legs establish whether the same omission exists on the plane where the root actually
  lives, which is the half that decides whether a resolver fix alone closes the pair.

Queries only, against a read-only reference, with unused scratch types, so nothing is written.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request
import uuid

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3079")
REF_TOKEN = os.environ.get("NUDGE_REF_TOKEN_FILE", "/tmp/ref-token-cc.json")
PORT_TOKEN = os.environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/ccs-port-token.json")

# Random, unresolvable ids: the operation has to be executable on the reference plane for its validation
# difference to be the thing under test, and a required variable with no value makes both sides answer the
# MISSING-VARIABLE refusal instead - a question this file does not ask.
TARGETS = {"targets": [{"objectMetadataId": str(uuid.uuid4()), "recordId": str(uuid.uuid4())}]}

LEGS = (
    ("vartype-nonsense", 'query Q($x: DefinitelyNotAType123!) { __typename }', {}),
    ("vartype-metadata-input", 'query Q($w: WorkspaceWhereInput!) { __typename }', {}),
    ("vartype-in-root", 'query RP($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) '
                        '{ objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }',
     TARGETS),
    # Single root field on purpose: the port's `/metadata` parser rejects a multi-root query ("more than one
    # root field"), and that refusal would then read as a validation difference.
    ("type-absence", 'query { __type(name: "RecordTargetInput") { name kind } }', {}),
)

SIDES = (
    ("ref-core", REF, "/graphql", REF_TOKEN, REF),
    ("port-core", PORT, "/graphql", PORT_TOKEN, PORT),
    ("ref-metadata", REF, "/metadata", REF_TOKEN, REF),
    ("port-metadata", PORT, "/metadata", PORT_TOKEN, PORT),
)


def headers(token, origin):
    head = {"Content-Type": "application/json", "Origin": origin, "Authorization": "Bearer " + token["token"]}
    if token.get("origin"):
        head["Host"] = urllib.parse.urlsplit(token["origin"]).netloc
    return head


def ask(base, path, query, token, origin, variables):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    body = json.dumps(payload).encode()
    request = urllib.request.Request(base + path, data=body, headers=headers(token, origin), method="POST")
    try:
        with urllib.request.urlopen(request, timeout=60) as resp:
            return resp.status, resp.read(20_000)
    except urllib.error.HTTPError as err:
        return err.code, err.read(20_000)


for label, base, path, key, origin in SIDES:
    token = json.load(open(key))
    for name, query, variables in LEGS:
        status, raw = ask(base, path, query, token, origin, variables)
        text = raw.decode("utf8", "replace")
        try:
            doc = json.loads(text)
        except ValueError:
            doc = {}
        errs = doc.get("errors") or []
        codes = "/".join(sorted({str((e.get("extensions") or {}).get("code", "None")) for e in errs})) or "none"
        msgs = " ".join('"%s"' % (e.get("message") or "").replace('"', "'")[:90] for e in errs)
        typed = ""
        if name == "type-absence":
            t = ((doc.get("data") or {}) or {}).get("__type")
            typed = "typeLookup=%s" % ("null" if t is None else "present")
        print("RAW side=%s leg=%s http=%s bytes=%d errors=%d codes=[%s] %sbody=%s"
              % (label, name, status, len(raw), len(errs), codes, (typed + " ") if typed else "", text[:400]))
