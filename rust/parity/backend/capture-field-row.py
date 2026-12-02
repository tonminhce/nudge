#!/usr/bin/env python3
"""Dump the full field-metadata row for a named field on a named object, one plane at a time.

Used to compare how the reference stores a morph child (`noteTarget.targetProbe`) against what the
port's own morph children carry, so the fixture can create the same shape.
"""

import json
import sys
import urllib.request

ORIGINS = {
    "ref": ("http://127.0.0.1:3001", "/tmp/ref-token-ofn.json"),
    "port": ("http://127.0.0.1:3041", "/tmp/nudge-token-ofn-3041.json"),
}

QUERY = (
    '{ fields(filter:{objectMetadataId:{eq:"%s"}},paging:{first:300}){ edges{ node{ '
    "id name label type isSystem isNullable isUnique morphId settings defaultValue "
    "relation { type targetFieldName targetObjectMetadataSingularName sourceFieldMetadataName "
    "relationType targetObjectMetadata { id nameSingular } } "
    "morphRelations { type sourceFieldMetadataName targetFieldName } "
    "} } } }"
)


def main(plane, object_id, wanted):
    origin, token_file = ORIGINS[plane]
    token = json.load(open(token_file))["token"]
    req = urllib.request.Request(
        origin + "/metadata",
        data=json.dumps({"query": QUERY % object_id}).encode(),
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    res = json.load(urllib.request.urlopen(req, timeout=40))
    if res.get("errors"):
        print(plane, "errors:", json.dumps(res["errors"])[:400])
        return 1
    edges = ((res.get("data") or {}).get("fields") or {}).get("edges") or []
    for edge in edges:
        node = edge["node"]
        if wanted and node["name"] not in wanted:
            continue
        print(plane, json.dumps(node, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1], sys.argv[2], sys.argv[3:]))
