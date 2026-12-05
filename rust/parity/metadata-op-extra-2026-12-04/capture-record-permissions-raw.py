"""Raw `recordPermissions` bodies on four sides: reference metadata, reference core, port metadata, port core.

The `op-extra` row says the port's CORE plane declares a root the reference's core plane does not. The
reference's own resolver is `engine/permissions/record-permissions/record-permissions.resolver.ts`
(`@MetadataResolver()`), so the fold is a plane move, and the move is only safe if the port's metadata
plane answers the same bytes the reference's does. `legs-record-permissions-raw.txt` shows the port's
core plane already does (232 / 432 bytes, identical) while its metadata plane answers `[]` (33 bytes).

Queries only. Ids are random UUIDs, so nothing resolves and nothing is written.
"""

import json
import urllib.error
import urllib.parse
import urllib.request
import uuid

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3095"
MISS = str(uuid.uuid4())
SUBS = "objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete }"
QUERY = "query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { %s } }" % SUBS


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
    ("ref/metadata", REF, "/metadata", "/tmp/mc-az-ref-token.json", REF),
    ("port/core", PORT, "/graphql", "/tmp/mc-az-tok-3095.json", PORT),
    ("port/metadata", PORT, "/metadata", "/tmp/mc-az-tok-3095.json", PORT),
    ("ref/core", REF, "/graphql", "/tmp/mc-az-ref-token.json", REF),
)

for label, base, path, key, origin in SIDES:
    token = json.load(open(key))
    for name, variables in LEGS:
        status, doc = ask(base, path, variables, token, origin)
        print(
            "RAW side=%s leg=%s http=%s bytes=%d body=%s"
            % (label, name, status, len(doc), doc.decode("utf8", "replace")[:700])
        )
