#!/usr/bin/env python3
"""Capture the port-side metadata REST plane for the parity ledger.

Usage: python3 rust/tools/capture-rest-metadata-port.py [origin] [token-file] [out-dir]

GET requests only. Records status, byte length and top-level key order per entity
so the ledger can quote measured port output instead of code reading.
"""

import json
import os
import sys
import urllib.error
import urllib.request

ORIGIN = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3110"
TOKEN_FILE = sys.argv[2] if len(sys.argv) > 2 else "/tmp/rmc-port-token.json"
OUT = sys.argv[3] if len(sys.argv) > 3 else "rust/parity/backend/rest-metadata-crud-2026-12-03/port"
MISSING = "00000000-0000-0000-0000-000000000000"

ENTITIES = [
    "objects",
    "fields",
    "views",
    "viewFields",
    "viewFilters",
    "viewFilterGroups",
    "viewGroups",
    "viewSorts",
    "pageLayouts",
    "pageLayoutTabs",
    "pageLayoutWidgets",
    "webhooks",
    "apiKeys",
]

TOKEN = json.load(open(TOKEN_FILE))["token"]


def get(path):
    request = urllib.request.Request(
        ORIGIN + path,
        headers={"Authorization": "Bearer " + TOKEN, "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()


def rows(parsed):
    if isinstance(parsed, list):
        return parsed
    if not isinstance(parsed, dict):
        return []
    data = parsed.get("data")
    if isinstance(data, dict):
        for value in data.values():
            return value if isinstance(value, list) else []
    return data if isinstance(data, list) else []


def describe(body):
    try:
        parsed = json.loads(body)
    except Exception as error:
        return "unreadable " + str(error), None
    if isinstance(parsed, list):
        first = parsed[0].get("id") if parsed else None
        return "bare-array len=" + str(len(parsed)), first
    if isinstance(parsed, dict):
        shape = "keys=" + ",".join(parsed.keys())
        items = rows(parsed)
        first = items[0].get("id") if items and isinstance(items[0], dict) else None
        return shape, first
    return "scalar", None


def main():
    os.makedirs(OUT, exist_ok=True)
    index = {}

    for entity in ENTITIES:
        query = ""
        if entity == "pageLayoutTabs":
            status, body = get("/rest/metadata/pageLayouts")
            found = rows(json.loads(body)) if status == 200 else []
            parent = found[0].get("id") if found else MISSING
            query = "pageLayoutId=" + str(parent)
        if entity == "pageLayoutWidgets":
            status, body = get("/rest/metadata/pageLayoutTabs?pageLayoutId=" + parent)
            found = rows(json.loads(body)) if status == 200 else []
            tab = found[0].get("id") if found else MISSING
            query = "pageLayoutTabId=" + str(tab)

        status, body = get("/rest/metadata/" + entity + "?" + query)
        shape, first_id = describe(body)
        open(os.path.join(OUT, entity + ".collection.json"), "wb").write(body)
        index[entity] = {"status": status, "bytes": len(body), "shape": shape, "first_id": first_id}

        for suffix, ident in (("item", first_id or MISSING), ("item-missing", MISSING)):
            if suffix == "item" and not first_id:
                continue
            status, body = get("/rest/metadata/" + entity + "/" + str(ident))
            open(os.path.join(OUT, entity + "." + suffix + ".json"), "wb").write(body)
            index[entity + " " + suffix] = {
                "status": status,
                "bytes": len(body),
                "head": body[:160].decode("utf8", "replace"),
            }

    json.dump(index, open(os.path.join(OUT, "_index.json"), "w"), indent=1)
    print(json.dumps(index, indent=1))


if __name__ == "__main__":
    main()
