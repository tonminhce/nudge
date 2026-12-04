#!/usr/bin/env python3
"""Read-only census of the four unmeasured cell types, on either side.

Usage: probe-cell-types.py <token-file.json>

The token file holds {"origin", "token", "workspaceId"}. The script POSTs one
metadata query to <origin>/metadata and prints, per type, how many fields exist
and how many of them are NOT system fields (a system field never reaches a
record table cell). Nothing is written to the server.
"""
import json
import sys
import urllib.error
import urllib.request

WANT = ("NUMERIC", "RATING", "POSITION", "TS_VECTOR")


def post(url, payload, token, host=None):
    headers = {
        "content-type": "application/json",
        "authorization": "Bearer " + token,
    }
    if host:
        headers["host"] = host
    request = urllib.request.Request(
        url,
        data=json.dumps(payload).encode(),
        headers=headers,
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=90) as response:
        return json.loads(response.read())


def endpoint(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        return "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata", host
    return origin.rstrip("/") + "/metadata", None


def main():
    seeded = json.load(open(sys.argv[1]))
    origin = seeded["origin"].rstrip("/")
    query = (
        "query { objects { edges { node { id nameSingular namePlural "
        "fieldsList { id name type isSystem } } } } }"
    )
    body = post(endpoint(origin)[0], {"query": query}, seeded["token"], endpoint(origin)[1])
    if "errors" in body:
        print("GRAPHQL ERR", json.dumps(body["errors"])[:600])
        return 1

    nodes = [
        edge["node"]
        for edge in body["data"]["objects"]["edges"]
    ]
    print(f"origin: {origin}")
    print(f"objects scanned: {len(nodes)}")
    published = {}
    for node in nodes:
        for field in node.get("fieldsList") or []:
            published[field["type"]] = published.get(field["type"], 0) + 1
    print(f"published FieldMetadataType values seen: {len(published)}")
    for field_type in sorted(published, key=lambda key: -published[key]):
        marker = "  <-- cell type" if field_type in WANT else ""
        print(f"  {field_type}: {published[field_type]}{marker}")

    for field_type in WANT:
        fields = [
            (node["nameSingular"], field["name"], field.get("isSystem"))
            for node in nodes
            for field in (node.get("fieldsList") or [])
            if field["type"] == field_type
        ]
        visible = [item for item in fields if not item[2]]
        print(f"{field_type}: {len(fields)} field(s), {len(visible)} non-system")
        for object_name, field_name, is_system in fields:
            print(f"    {object_name}.{field_name} isSystem={is_system}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
