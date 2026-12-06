"""Raw `recordPermissions` bodies on four sides, with the origins read from the environment.

A verbatim copy of `rust/parity/metadata-op-extra-2026-12-04/capture-record-permissions-raw.py` with its
four hardcoded literals (reference origin, port origin on 3095, and two `/tmp/mc-az-*` token paths) replaced
by environment reads, so a lane that owns its own booted port can re-capture this file instead of inheriting
a stale one. The leg names, the query, the four side labels and the 700-char body slice are unchanged: the
PR emitter parses this file by those shapes, and a refreshed capture that prints a different line is not a
re-capture, it is a new instrument.

Queries only. Ids are random UUIDs, so nothing resolves and the read-only reference is not written.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request
import uuid

REF = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
PORT = os.environ.get("NUDGE_PORT_ORIGIN", "http://127.0.0.1:3074")
REF_TOKEN = os.environ.get("NUDGE_REF_TOKEN_FILE", "/tmp/pr-lane/ref-token.json")
PORT_TOKEN = os.environ.get("NUDGE_PORT_TOKEN_FILE", "/tmp/pr-lane/port-token.json")
MISS = str(uuid.uuid4())
SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
QUERY = "query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS


def headers(token, origin):
    head = {
        "Content-Type": "application/json",
        "Origin": origin,
        "Authorization": "Bearer " + token["token"],
    }
    host = (token.get("origin") or origin).rstrip("/")
    head["Host"] = urllib.parse.urlsplit(host).netloc
    return head


def ask(base, path, variables, token, origin):
    body = json.dumps({"query": QUERY, "variables": variables}).encode()
    request = urllib.request.Request(base + path, data=body, headers=headers(token, origin), method="POST")
    try:
        with urllib.request.urlopen(request, timeout=150) as resp:
            return resp.status, resp.read(20_000)
    except urllib.error.HTTPError as err:
        return err.code, err.read(20_000)


LEGS = (
    ("one-unknown", {"targets": [{"objectMetadataId": MISS, "recordId": MISS}]}),
    ("two-unknown", {"targets": [
        {"objectMetadataId": MISS, "recordId": MISS},
        {"objectMetadataId": str(uuid.uuid4()), "recordId": str(uuid.uuid4())},
    ]}),
    ("null-entry", {"targets": [None]}),
    ("empty", {"targets": []}),
)

SIDES = (
    ("ref/metadata", REF, "/metadata", REF_TOKEN, REF),
    ("port/core", PORT, "/graphql", PORT_TOKEN, PORT),
    ("port/metadata", PORT, "/metadata", PORT_TOKEN, PORT),
    ("ref/core", REF, "/graphql", REF_TOKEN, REF),
)

for label, base, path, key, origin in SIDES:
    token = json.load(open(key))
    for name, variables in LEGS:
        status, doc = ask(base, path, variables, token, origin)
        print(
            "RAW side=%s leg=%s http=%s bytes=%d body=%s"
            % (label, name, status, len(doc), doc.decode("utf8", "replace")[:700])
        )
