"""The reference's `recordPermissions` type shape and its leaf-selection messages.

Run twice, once per section, because the two logs answer two different questions:

    SECTION=shape python3 capture-record-permissions-shape.py > legs-record-permissions-typerefs.txt
    SECTION=leaf  python3 capture-record-permissions-shape.py > legs-record-permissions-leaf-selection.txt

`shape` asks for the full `ofType` chain so the nullability of every field is a measurement rather than an
inference: `objectMetadataId: UUID!`, `recordId: UUID!`, `permissions: RecordPermissionsDTO!`, and the four
`Boolean!` leaves. `leaf` asks what the reference says when a leaf is given a selection, which is the text
the new `SCALAR_FIELD_TYPES` rows have to reproduce.

Introspection and validation only - every leg sends an empty target list, so no record is looked up.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
SECTION = os.environ.get("SECTION", "shape")
token = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-az-ref-token.json")))
HEADERS = {
    "Content-Type": "application/json",
    "Origin": REF,
    "Host": urllib.parse.urlsplit(token["origin"]).netloc,
    "Authorization": "Bearer " + token["token"],
}
FRAG = 'typeRef: type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }'
TYPES = ("RecordPermissionsResult", "RecordPermissionsDTO", "RecordTargetInput")
LEGS = (
    ("uuid-leaf-with-selection", "query{ recordPermissions(targets: []) { objectMetadataId { x } recordId permissions } }"),
    ("dto-leaf-with-selection", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { canRead { y } } } }"),
    ("dto-all-flags", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }"),
    ("dto-typo-suggest", "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { canRed } } }"),
)


def post(query):
    request = urllib.request.Request(REF + "/metadata", data=json.dumps({"query": query}).encode(),
                                     headers=HEADERS, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=150) as resp:
            return resp.status, resp.read(40_000)
    except urllib.error.HTTPError as err:
        return err.code, err.read(40_000)


def render(type_ref):
    chain = []
    while type_ref:
        chain.append(type_ref.get("name") or type_ref.get("kind"))
        type_ref = type_ref.get("ofType")
    inner = "".join(name for name in chain if name and name != "NON_NULL")
    return inner + "!" if chain and chain[0] == "NON_NULL" else inner


if SECTION == "shape":
    for name in TYPES:
        query = 'query{ __type(name: "%s"){ name kind fields{ name %s } inputFields{ name %s } } }' % (name, FRAG, FRAG)
        doc = json.loads(post(query)[1])
        entry = (doc.get("data") or {}).get("__type") or {}
        print("TYPE %s kind=%s" % (name, entry.get("kind")))
        for group in ("fields", "inputFields"):
            for field in entry.get(group) or []:
                prefix = "FIELD" if group == "fields" else "INPUT"
                print("  %s %s -> %s (%s)" % (prefix, field["name"], render(field["typeRef"]),
                                              field["typeRef"].get("kind")))
else:
    for name, query in LEGS:
        status, raw = post(query)
        parsed = json.loads(raw)
        messages = [str(err.get("message")) for err in (parsed.get("errors") or [])]
        print(
            "REF leg=%s http=%s bytes=%d errors=%d msgs=%s"
            % (name, status, len(raw), len(messages), " || ".join(messages)[:400])
        )
