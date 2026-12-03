#!/usr/bin/env python3
"""Two-sided probe of the command-menu read shapes on the reference and the port."""

import json
import sys
import urllib.error
import urllib.request
from pathlib import Path

REF_CREDS = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/ref-token-creds.json")
PORT_CREDS = Path(sys.argv[2] if len(sys.argv) > 2 else "/tmp/nudge-token-3000.json")
OUT = Path(sys.argv[3] if len(sys.argv) > 3 else "rust/parity/cmd-menu/shapes-2026-12-03.json")

ITEM_FIELDS = (
    "id label shortLabel icon isPinned availabilityType availabilityObjectMetadataId "
    "availabilityCoreObjectName engineComponentKey hotKeys position isActive "
    "frontComponentId workflowVersionId coreWorkflowVersionId "
    "navigationTargetObjectMetadataId pageLayoutId conditionalAvailabilityExpression"
)
PAYLOAD = " payload { ... on PathCommandMenuItemPayload { path __typename } __typename } "

DOCS = {
    "port-current": (
        "query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { "
        + ITEM_FIELDS
        + " isSystemSideEffect } } } }",
        "commandMenuItems",
    ),
    "reference-live-doc": (
        "query FindManyCommandMenuItems { commandMenuItems { ...CommandMenuItemFields "
        "__typename } } fragment CommandMenuItemFields on CommandMenuItem { id "
        "universalIdentifier applicationId coreWorkflowVersionId workflowVersionId "
        "frontComponentId frontComponent { id name isHeadless __typename } "
        "engineComponentKey label icon shortLabel position isPinned "
        "payload { ... on PathCommandMenuItemPayload { path __typename } __typename } "
        "hotKeys conditionalAvailabilityExpression conditionalPinnedExpression "
        "availabilityType availabilityObjectMetadataId availabilityCoreObjectName "
        "navigationTargetObjectMetadataId pageLayoutId isActive }",
        "commandMenuItems",
    ),
    "port-new-doc": (
        "query FindManyCommandMenuItems { commandMenuItems { "
        + ITEM_FIELDS
        + PAYLOAD
        + "} }",
        "commandMenuItems",
    ),
    "application-nested": (
        "query { findManyApplications { commandMenuItems { "
        + ITEM_FIELDS
        + PAYLOAD
        + "} } }",
        "findManyApplications",
    ),
    "application-nested-flat": (
        "query { findManyApplications { id name commandMenuItems { id label "
        "engineComponentKey isActive } } }",
        "findManyApplications",
    ),
    "application-content-nested": (
        "query { findManyApplications { content { commandMenuItems { id label } } } }",
        "findManyApplications",
    ),
}


def post(url, payload, token, host=None):
    body = json.dumps(payload).encode()
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=45) as response:
            return response.status, response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode("utf-8", "replace")
    except Exception as error:  # noqa: BLE001
        return 0, str(error)


def rows_from(data, root):
    payload = (data.get("data") or {}).get(root)
    if isinstance(payload, list):
        if root == "findManyApplications":
            for application in payload:
                nested = application.get("commandMenuItems")
                if isinstance(nested, list):
                    return nested, "list"
                nested = application.get("content")
                if isinstance(nested, dict) and isinstance(
                    nested.get("commandMenuItems"), list
                ):
                    return nested["commandMenuItems"], "list"
            return [], "application-without-items"
        return payload, "list"
    if isinstance(payload, dict) and isinstance(payload.get("edges"), list):
        return [edge.get("node") for edge in payload["edges"] if edge], "connection"
    return [], "absent"


def run(label, url, token, host):
    result = {"url": url, "queries": {}}
    for name, (query, root) in DOCS.items():
        status, text = post(url, {"query": query}, token, host)
        try:
            data = json.loads(text)
        except json.JSONDecodeError:
            result["queries"][name] = {"status": status, "nonJson": text[:300]}
            continue
        rows, shape = rows_from(data, root)
        result["queries"][name] = {
            "status": status,
            "shape": shape,
            "rowCount": len(rows),
            "errors": [
                {
                    "message": error.get("message"),
                    "code": (error.get("extensions") or {}).get("code"),
                }
                for error in (data.get("errors") or [])
            ],
            "sampleLabels": [row.get("label") for row in rows[:6]],
            "samplePayload": [row.get("payload") for row in rows[:2]],
        }
    print("=====", label)
    for name, entry in result["queries"].items():
        print(
            " ",
            name,
            "status",
            entry.get("status"),
            "shape",
            entry.get("shape"),
            "rows",
            entry.get("rowCount"),
            "errors",
            [e["message"][:78] for e in entry.get("errors", [])][:2] or None,
        )
    return result


def main():
    ref = json.loads(REF_CREDS.read_text())
    port = json.loads(PORT_CREDS.read_text())
    app_origin = ref["origin"].rstrip("/")
    host = app_origin.split("://", 1)[1]
    out = {
        "reference": run(
            "reference " + app_origin,
            "http://127.0.0.1:3001/metadata",
            ref["token"],
            host,
        ),
        "port": run(
            "port " + port["origin"],
            port["origin"].rstrip("/") + "/metadata",
            port["token"],
            None,
        ),
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(out, indent=2))
    print("written", str(OUT))


if __name__ == "__main__":
    main()
