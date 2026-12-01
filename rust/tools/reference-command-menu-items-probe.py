#!/usr/bin/env python3
"""Probe the reference's command menu items over its metadata API (read-only)."""

import json
import sys
import urllib.error
import urllib.request
from pathlib import Path

CREDS = Path(sys.argv[1] if len(sys.argv) > 1 else "/tmp/nudge-ref-creds.json")
OUT = Path(sys.argv[2] if len(sys.argv) > 2 else "rust/parity/ui/reference-command-menu-items.json")
ORIGIN = sys.argv[3] if len(sys.argv) > 3 else None
TOKEN_FILE = sys.argv[4] if len(sys.argv) > 4 else None
APP_ORIGIN = sys.argv[5] if len(sys.argv) > 5 else None
FIELDS = (
    "id label shortLabel icon isPinned availabilityType availabilityObjectMetadataId "
    "availabilityCoreObjectName engineComponentKey hotKeys position isActive "
    "frontComponentId workflowVersionId coreWorkflowVersionId navigationTargetObjectMetadataId "
    "pageLayoutId conditionalAvailabilityExpression isSystemSideEffect"
)
QUERIES = {
    "reference-shape": ("query FindManyCommandMenuItems { commandMenuItems { " + FIELDS + " __typename } }", "commandMenuItems"),
    "payload-type": (
        "query CommandMenuItemPayloadType { commandMenuItems { id label payload { __typename } "
        "conditionalAvailabilityExpression } }",
        "commandMenuItems",
    ),
    "port-shape": (
        "query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { "
        + FIELDS
        + " } } } }",
        "commandMenuItems",
    ),
    "minimal-shape": (
        "query CommandMenuItemsMinimal { commandMenuItems { id label engineComponentKey "
        "availabilityType isActive conditionalAvailabilityExpression } }",
        "commandMenuItems",
    ),
    "bare-payload": ("query BarePayload { commandMenuItems { id label payload } }", "commandMenuItems"),
}


def post(url, payload, token=None, extra_headers=None):
    body = json.dumps(payload).encode()
    headers = {"Content-Type": "application/json"}
    if extra_headers:
        headers.update(extra_headers)
    if token:
        headers["Authorization"] = "Bearer " + token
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
        return payload, "list"
    if isinstance(payload, dict) and isinstance(payload.get("edges"), list):
        return [edge.get("node") for edge in payload["edges"] if edge], "connection"
    return [], "absent"


def main():
    creds = json.loads(CREDS.read_text())
    app_origin = (APP_ORIGIN or creds["origin"]).rstrip("/")
    origin = (ORIGIN or app_origin).rstrip("/")
    headers = {"Origin": app_origin, "Referer": app_origin + "/", "host": app_origin.split("://", 1)[1]}
    token = creds.get("accessToken")
    refresh = creds.get("refreshToken")
    renewed = None
    if TOKEN_FILE:
        token = json.loads(Path(TOKEN_FILE).read_text()).get("token") or token
        refresh = None
    if refresh:
        status, text = post(origin + "/auth/token", {"refreshToken": refresh}, None, headers)
        if status == 200:
            try:
                payload = json.loads(text)
                token = (
                    payload.get("accessToken")
                    or payload.get("access_token")
                    or (payload.get("data") or {}).get("accessToken")
                )
                renewed = status
            except json.JSONDecodeError:
                renewed = "unparsed"
        else:
            renewed = status
    result = {"origin": origin, "appOrigin": app_origin, "refreshStatus": renewed, "queries": {}}
    for name, (query, root) in QUERIES.items():
        status, text = post(origin + "/metadata", {"query": query}, token, headers)
        try:
            data = json.loads(text)
        except json.JSONDecodeError:
            result["queries"][name] = {"status": status, "nonJson": text[:400]}
            continue
        rows, shape = rows_from(data, root)
        gated = [row for row in rows if row.get("conditionalAvailabilityExpression")]
        expressions = {}
        for row in gated:
            for token_name in set(
                part.split(".")[0]
                for part in str(row["conditionalAvailabilityExpression"]).replace("  ", " ").split(" ")
                if part[:1].isalpha()
            ):
                expressions[token_name] = expressions.get(token_name, 0) + 1
        result["queries"][name] = {
            "status": status,
            "shape": shape,
            "rowCount": len(rows),
            "gatedCount": len(gated),
            "errors": data.get("errors"),
            "responseKeys": sorted(((data.get("data") or {}) if isinstance(data.get("data"), dict) else {}).keys()),
            "sampleLabels": [row.get("label") for row in rows[:12]],
            "expressionRootCounts": dict(sorted(expressions.items(), key=lambda kv: -kv[1])[:40]),
            "rows": [
                {
                    "label": row.get("label"),
                    "engineComponentKey": row.get("engineComponentKey"),
                    "availabilityType": row.get("availabilityType"),
                    "isActive": row.get("isActive"),
                    "conditionalAvailabilityExpression": row.get("conditionalAvailabilityExpression"),
                }
                for row in gated
            ],
        }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(result, indent=2))
    for name, entry in result["queries"].items():
        print(
            name,
            "status",
            entry.get("status"),
            "shape",
            entry.get("shape"),
            "rows",
            entry.get("rowCount"),
            "gated",
            entry.get("gatedCount"),
            "errors",
            (str(entry.get("errors"))[:120] if entry.get("errors") else None),
        )
    print("written", str(OUT))


if __name__ == "__main__":
    main()
