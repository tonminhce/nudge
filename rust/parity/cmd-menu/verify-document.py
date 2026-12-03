#!/usr/bin/env python3
"""Send the exact command-menu document from records.rs to both sides and store the verdicts."""

import json
import re
import urllib.error
import urllib.request
from pathlib import Path

RECORDS = Path("rust/crates/front-app/src/records.rs")
REF_CREDS = Path("/tmp/ref-token-creds.json")
PORT_CREDS = Path("/tmp/cmd-menu-port-token.json")
OUT = Path("rust/parity/cmd-menu/exact-document-2026-12-03.json")
ORDER = [
    "id",
    "label",
    "shortLabel",
    "icon",
    "isPinned",
    "availabilityType",
    "availabilityObjectMetadataId",
    "availabilityCoreObjectName",
    "engineComponentKey",
    "hotKeys",
    "position",
    "isActive",
    "frontComponentId",
    "workflowVersionId",
    "coreWorkflowVersionId",
    "navigationTargetObjectMetadataId",
    "pageLayoutId",
    "conditionalAvailabilityExpression",
]


def document():
    source = RECORDS.read_text()
    block = re.search(
        r"const COMMAND_MENU_ITEMS_QUERY: &str = concat!\((.*?)\n\);",
        source,
        re.S,
    ).group(1)
    pieces = re.findall(r'"((?:[^"\\]|\\.)*)"', block)
    joined = "".join(p.replace('\\"', '"') for p in pieces)
    operation = re.search(
        r'const COMMAND_MENU_ITEMS_OPERATION: &str = "([^"]+)"', source
    ).group(1)
    return joined, operation


def item_order(rows):
    return [row.get("label") for row in rows]


def probe(url, token, host, query, operation):
    headers = {"content-type": "application/json", "Authorization": "Bearer " + token}
    if host:
        headers["Host"] = host
    body = json.dumps(
        {"query": query, "operationName": operation, "variables": {}}
    ).encode()
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=45) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf-8", "replace")
        try:
            return error.code, json.loads(raw)
        except json.JSONDecodeError:
            return error.code, {"nonJson": raw[:300]}


def main():
    query, operation = document()
    ref = json.loads(REF_CREDS.read_text())
    port = json.loads(PORT_CREDS.read_text())
    host = ref["origin"].rstrip("/").split("://", 1)[1]
    result = {"operationName": operation, "sides": {}, "document": query}
    for label, url, token, h in [
        ("reference", "http://127.0.0.1:3001/metadata", ref["token"], host),
        ("port", port["origin"].rstrip("/") + "/metadata", port["token"], None),
    ]:
        status, data = probe(url, token, h, query, operation)
        rows = (data.get("data") or {}).get("commandMenuItems")
        result["sides"][label] = {
            "status": status,
            "shape": "list" if isinstance(rows, list) else type(rows).__name__,
            "rowCount": len(rows) if isinstance(rows, list) else 0,
            "labels": item_order(rows) if isinstance(rows, list) else [],
            "payloadKeys": sorted(rows[0]["payload"]) if isinstance(rows, list) and rows and rows[0].get("payload") else [],
            "rowKeys": sorted(rows[0]) if isinstance(rows, list) and rows else [],
            "errors": [
                {
                    "message": error.get("message"),
                    "code": (error.get("extensions") or {}).get("code"),
                }
                for error in (data.get("errors") or [])
            ],
        }
    result["selectedFieldsPresent"] = {
        field: (field in query) for field in ORDER
    }
    OUT.write_text(json.dumps(result, indent=2))
    for label, entry in result["sides"].items():
        print(
            label,
            "status",
            entry["status"],
            "shape",
            entry["shape"],
            "rows",
            entry["rowCount"],
            "rowKeys",
            entry["rowKeys"][:4],
            "payloadKeys",
            entry["payloadKeys"],
            "errors",
            [e["message"][:70] for e in entry["errors"]][:3],
        )
    print("written", str(OUT))


if __name__ == "__main__":
    main()
