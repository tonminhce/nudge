#!/usr/bin/env python3
"""Probe which metadata query shape returns a field list on each plane.

Tries three shapes and prints the row counts so the field-type comparison below rests on a query
that actually answers on both sides.
"""

import json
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
    return json.load(urllib.request.urlopen(request, timeout=40))


def main(plane, object_id):
    origin, token_file = ORIGINS[plane]
    token = json.load(open(token_file))["token"]
    shapes = {
        "filter-eq": '{ fields(filter:{objectMetadataId:{eq:"%s"}},paging:{first:300})'
        "{ edges{ node{ name type } } } }" % object_id,
        "filter-plain": '{ fields(filter:{objectMetadataId:"%s"},paging:{first:300})'
        "{ edges{ node{ name type } } } }" % object_id,
        "id-filter": '{ fields(filter:{id:{eq:"%s"}})' "{ edges{ node{ name type } } } }" % object_id,
    }
    for label, query in shapes.items():
        try:
            res = post(origin, token, "/metadata", query)
        except Exception as exc:  # noqa: BLE001
            print(plane, label, "raised", str(exc)[:160])
            continue
        errors = res.get("errors")
        if errors:
            print(plane, label, "errors:", json.dumps(errors)[:220])
            continue
        edges = ((res.get("data") or {}).get("fields") or {}).get("edges") or []
        print(plane, label, "rows:", len(edges), [e["node"]["name"] for e in edges][:12])
    nested = '{ objects(filter:{id:"%s"}){ edges{ node{ nameSingular fieldsList{ name type } } } } }' % object_id
    try:
        res = post(origin, token, "/metadata", nested)
        edges = ((res.get("data") or {}).get("objects") or {}).get("edges") or []
        if edges:
            fl = edges[0]["node"].get("fieldsList") or []
            print(plane, "nested fieldsList", edges[0]["node"]["nameSingular"], "rows:", len(fl),
                  [f["name"] for f in fl][:12])
        else:
            print(plane, "nested fieldsList: no object rows", json.dumps(res)[:200])
    except Exception as exc:  # noqa: BLE001
        print(plane, "nested fieldsList raised", str(exc)[:200])
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1], sys.argv[2]))
