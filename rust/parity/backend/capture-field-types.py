#!/usr/bin/env python3
"""Read the reference's noteTarget.targetProbe field type through its own /metadata plane.

Read-only introspection: one objects listing and one fields filter per object. Used to decide
whether the connection aggregate family over `targetProbe` comes from a RELATION field or from a
field the reference stores under another type.
"""

import json
import os
import sys
import urllib.request

ORIGINS = {
    "ref": ("http://127.0.0.1:3001", "/tmp/ref-token-ofn.json"),
    "port": ("http://127.0.0.1:3041", "/tmp/nudge-token-ofn-3041.json"),
}


def post(origin, token, path, query):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(
        origin + path,
        data=body,
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    payload = json.load(urllib.request.urlopen(request, timeout=40))
    if payload.get("errors"):
        print("ERRORS:", json.dumps(payload["errors"])[:400])
    return payload


def main(plane, object_name, field_names):
    origin, token_file = ORIGINS[plane]
    token = json.load(open(token_file))["token"]
    listing = post(
        origin,
        token,
        "/metadata",
        "{ objects(paging:{first:1000}){ edges{ node{ id nameSingular } } } }",
    )
    edges = ((listing.get("data") or {}).get("objects") or {}).get("edges") or []
    targets = [e["node"] for e in edges if e["node"]["nameSingular"] == object_name]
    print(plane, object_name, "objects:", len(targets))
    captured = []
    for obj in targets:
        fields = post(
            origin,
            token,
            "/metadata",
            '{ fields(filter:{objectMetadataId:{eq:"%s"}},paging:{first:300})'
            "{ edges{ node{ name type isSystem isNullable isUnique } } } }" % obj["id"],
        )
        nodes = ((fields.get("data") or {}).get("fields") or {}).get("edges") or []
        print("  total field rows:", len(nodes))
        for index, edge in enumerate(nodes):
            node = edge["node"]
            captured.append(
                {
                    "ordinal": index,
                    "name": node["name"],
                    "type": node["type"],
                    "isSystem": node["isSystem"],
                    "isNullable": node["isNullable"],
                    "isUnique": node["isUnique"],
                }
            )
            if not field_names or node["name"] in field_names:
                print(
                    "  ",
                    index,
                    node["name"],
                    node["type"],
                    "isSystem=", node["isSystem"],
                    "isNullable=", node["isNullable"],
                    "isUnique=", node["isUnique"],
                )
    out = os.environ.get("FIELD_ORDER_OUT")
    if out:
        with open(out, "w") as handle:
            json.dump(
                {"plane": plane, "object": object_name, "rows": captured},
                handle,
                indent=2,
                sort_keys=True,
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1], sys.argv[2], sys.argv[3:]))
