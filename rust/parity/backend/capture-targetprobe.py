#!/usr/bin/env python3
"""Answer, on both planes, what field row the polymorphic `targetProbe` actually is.

The connection aggregate family is the observable consequence: a field the reference stores as
MORPH_RELATION still receives the aggregates, a field the port stores as RELATION does not
(upstream skips only FieldMetadataType.RELATION). This script reads the `target*` field rows of
each polymorphic target type on the reference (read-only introspection) and on the lane instance,
plus the reference's own `Field` shape so the subselection is the one the plane answers.

Usage: python3 rust/parity/backend/capture-targetprobe.py OUT=<artifact.json> <plane>=<origin>=<token-file> [...]
"""

import json
import os
import sys
import urllib.request

FIELD_SHAPE = {
    "ref": (
        "name type isSystem isNullable relation { type } "
        "morphRelations { id name type targetObjectMetadata { nameSingular } }"
    ),
    "port": "name type isSystem isNullable relation { type }",
}


def post(origin, token, query):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(
        origin + "/metadata",
        data=body,
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    return json.load(urllib.request.urlopen(request, timeout=60))


def main(blocks):
    out = blocks.pop("OUT")
    evidence = {}
    for label, spec in blocks.items():
        origin, token_file = spec.split("=")[0], spec.split("=")[1]
        token = json.load(open(token_file))["token"]
        kind = "ref" if label.startswith("ref") else "port"
        objects = post(origin, token, "{ objects(paging:{first:1000}){ edges{ node{ id nameSingular } } } }")
        ids = {
            edge["node"]["nameSingular"]: edge["node"]["id"]
            for edge in ((objects.get("data") or {}).get("objects") or {}).get("edges") or []
        }
        rows = {}
        for name in ("noteTarget", "taskTarget", "attachment", "timelineActivity", "agentChatThreadTarget"):
            object_id = ids.get(name)
            if not object_id:
                rows[name] = {"missing": True}
                continue
            response = post(
                origin,
                token,
                '{ fields(filter:{objectMetadataId:{eq:"%s"}},paging:{first:400})'
                "{ edges{ node{ %s } } } }" % (object_id, FIELD_SHAPE[kind]),
            )
            if response.get("errors"):
                response = post(
                    origin,
                    token,
                    '{ fields(filter:{objectMetadataId:{eq:"%s"}},paging:{first:400})'
                    "{ edges{ node{ name type isSystem } } } }" % object_id,
                )
                rows[name] = {
                    "rejectedSelection": json.dumps(response.get("errors"))[:300],
                    "fallback": [
                        edge["node"]
                        for edge in ((response.get("data") or {}).get("fields") or {}).get("edges") or []
                        if str(edge["node"].get("name", "")).startswith("target")
                    ],
                }
                continue
            rows[name] = {
                "targetFields": [
                    edge["node"]
                    for edge in ((response.get("data") or {}).get("fields") or {}).get("edges") or []
                    if str(edge["node"].get("name", "")).startswith("target")
                ]
            }
        evidence[label] = {"origin": origin, "rows": rows}
    with open(out, "w") as handle:
        json.dump(evidence, handle, indent=2, sort_keys=True)
    print("wrote", out)
    for label, block in evidence.items():
        print("===", label)
        for name, rows in block["rows"].items():
            print("  ", name, json.dumps(rows)[:400])
    return 0


if __name__ == "__main__":
    raise SystemExit(main(dict(arg.split("=", 1) for arg in sys.argv[1:])))
