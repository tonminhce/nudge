#!/usr/bin/env python3
"""Ask both planes for the command menu: reference /graphql vs /metadata, and the port's answers."""

import json
import sys
import urllib.error
import urllib.request
from pathlib import Path

REF_CREDS = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/nudge-ref-creds.json")
PORT_TOKEN = Path(sys.argv[2] if len(sys.argv) > 2 else "/tmp/cmd-menu-port-token.json")
OUT = Path(sys.argv[3] if len(sys.argv) > 3 else "rust/parity/cmd-menu/plane-probe-2026-12-03.json")
REF_ORIGIN = "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
PORT_ORIGIN = "http://localhost:3000"

ITEM_FIELDS = (
    "id label shortLabel icon isPinned availabilityType availabilityObjectMetadataId "
    "availabilityCoreObjectName engineComponentKey hotKeys position isActive frontComponentId "
    "workflowVersionId coreWorkflowVersionId navigationTargetObjectMetadataId pageLayoutId "
    "conditionalAvailabilityExpression"
)
SHELL_DOCUMENT = (
    "query FindManyCommandMenuItems {\n"
    "  commandMenuItems {\n"
    "    ...CommandMenuItemFields\n"
    "    __typename\n"
    "  }\n"
    "}\n"
    "\n"
    "fragment CommandMenuItemFields on CommandMenuItem {\n"
    "  id\n  universalIdentifier\n  applicationId\n  coreWorkflowVersionId\n  workflowVersionId\n"
    "  frontComponentId\n  frontComponent {\n    id\n    name\n    isHeadless\n    __typename\n  }\n"
    "  engineComponentKey\n  label\n  icon\n  shortLabel\n  position\n  isPinned\n"
    "  payload {\n    ... on PathCommandMenuItemPayload {\n      path\n      __typename\n    }\n"
    "    __typename\n  }\n  hotKeys\n  conditionalAvailabilityExpression\n"
    "  conditionalPinnedExpression\n  availabilityType\n  availabilityObjectMetadataId\n"
    "  availabilityCoreObjectName\n  navigationTargetObjectMetadataId\n  pageLayoutId\n"
    "  isActive\n  __typename\n}"
)
CASES = {
    "core-applications-nested": (
        "/graphql",
        "query FindManyApplicationsCore { findManyApplications { id name commandMenuItems { "
        + ITEM_FIELDS
        + " } } }",
    ),
    "metadata-applications-nested": (
        "/metadata",
        "query FindManyApplicationsMeta { findManyApplications { id name commandMenuItems { "
        + ITEM_FIELDS
        + " } } }",
    ),
    "metadata-application-single": (
        "/metadata",
        "query { application { id name commandMenuItems { " + ITEM_FIELDS + " } } }",
    ),
    "metadata-shell-document": (
        "/metadata",
        SHELL_DOCUMENT,
    ),
    "metadata-root-argless-ours": (
        "/metadata",
        "query FindManyCommandMenuItems { commandMenuItems { " + ITEM_FIELDS + " } }",
    ),
}


def post(url, payload, token, host=None):
    body = json.dumps(payload).encode()
    headers = {"Content-Type": "application/json"}
    if host:
        origin = "http://" + host
        headers["host"] = host
        headers["Origin"] = origin
        headers["Referer"] = origin + "/"
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode("utf-8", "replace")
    except Exception as error:  # noqa: BLE001
        return 0, str(error)


def shape(data, root):
    payload = (data.get("data") or {}).get(root) if isinstance(data.get("data"), dict) else None
    if isinstance(payload, list):
        return payload, "list"
    return [], "absent"


def describe(status, text, roots):
    try:
        data = json.loads(text)
    except json.JSONDecodeError:
        return {"status": status, "nonJson": text[:400]}
    entry = {"status": status, "errors": data.get("errors")}
    for root in roots:
        rows, kind = shape(data, root)
        if kind == "list":
            entry["root"] = root
            entry["shape"] = kind
            entry["rowCount"] = len(rows)
            entry["rows"] = [
                {
                    "id": row.get("id"),
                    "name": row.get("name"),
                    "commandMenuItems": (
                        [item.get("label") for item in row["commandMenuItems"]]
                        if isinstance(row.get("commandMenuItems"), list)
                        else row.get("commandMenuItems")
                    ),
                }
                if "commandMenuItems" in row
                else row
                for row in rows
            ]
            entry["rowKeys"] = sorted(rows[0].keys()) if rows else []
            break
    else:
        entry["shape"] = "absent"
        entry["dataKeys"] = sorted((data.get("data") or {}).keys()) if data.get("data") else []
    return entry


def main():
    ref_token = json.loads(REF_CREDS.read_text()).get("token")
    ref_host = REF_ORIGIN.split("://", 1)[1]
    port = json.loads(PORT_TOKEN.read_text()) if PORT_TOKEN.exists() else {}
    port_token = port.get("token")

    result = {"reference": {}, "port": {}}
    for name, (path, query) in CASES.items():
        roots = ["findManyApplications", "application", "commandMenuItems"]
        ref_status, ref_text = post(
            "http://127.0.0.1:3001" + path,
            {"operationName": None, "query": query, "variables": {}},
            ref_token,
            ref_host,
        )
        result["reference"][name] = describe(ref_status, ref_text, roots)
        port_status, port_text = post(PORT_ORIGIN + path, {"query": query}, port_token)
        result["port"][name] = describe(port_status, port_text, roots)
        print(
            name,
            "ref",
            result["reference"][name].get("status"),
            result["reference"][name].get("shape"),
            result["reference"][name].get("rowCount"),
            "| port",
            result["port"][name].get("status"),
            result["port"][name].get("shape"),
            result["port"][name].get("rowCount"),
        )
        for side in ("reference", "port"):
            errs = result[side][name].get("errors")
            if errs:
                print("   ", side, "error:", str(errs[0].get("message"))[:150])
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(result, indent=2))
    print("written", str(OUT))


if __name__ == "__main__":
    main()
