#!/usr/bin/env python3
"""Replay the reference's own GetCoreWorkflows document against a GraphQL plane.

Reads a minted token file ({"token": ...}), posts the query to one origin/plane pair and
writes the raw wire response plus the field-order projection extracted from it.

Usage:
  python3 rust/tools/capture-core-workflows.py <token-file> <origin> <plane> <out.json> [case.json]

`case.json` optionally supplies {"operationName":..,"variables":..} overrides; the query document
stays the one captured from the reference browser session.
"""

import json
import os
import sys
import urllib.error
import urllib.request

QUERY = open(
    os.path.join(
        os.path.dirname(os.path.abspath(__file__)),
        "get-core-workflows.graphql",
    ),
    encoding="utf-8",
).read()

DEFAULT_CASE = {
    "operationName": "GetCoreWorkflows",
    "variables": {
        "first": 60,
        "orderBy": "UPDATED_AT",
        "orderByDirection": "DESC",
        "filter": {
            "logicalOperator": "AND",
            "rules": [{"fieldKey": "IS_SYSTEM", "operand": "IS", "value": "false", "timezone": None}],
        },
    },
}


def projection(obj, path=(), out=None):
    if out is None:
        out = {}
    if not isinstance(obj, dict):
        return out
    for key, value in obj.items():
        if key == "__typename":
            continue
        child_path = path + (key,)
        if isinstance(value, dict):
            projection(value, child_path, out)
        elif isinstance(value, list):
            out[".".join(child_path)] = "list"
            for item in value:
                if isinstance(item, dict):
                    projection(item, child_path, out)
        else:
            out[".".join(child_path)] = type(value).__name__ if value is not None else "null"
    return out


def request_target(origin, plane):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        port = host.split(":", 1)[1] if ":" in host else "80"
        return f"http://127.0.0.1:{port}{plane}", host
    return f"{origin}{plane}", None


def main():
    token_file, origin, plane, out_path = sys.argv[1:5]
    case = DEFAULT_CASE
    if len(sys.argv) > 5:
        case = {**DEFAULT_CASE, **json.load(open(sys.argv[5], encoding="utf-8"))}
    token = json.load(open(token_file, encoding="utf-8"))["token"]
    body = {"operationName": case["operationName"], "variables": case["variables"], "query": QUERY}
    url, vhost = request_target(origin, plane)
    headers = {
        "Content-Type": "application/json",
        "Accept": "application/graphql-response+json, application/json",
        "Authorization": f"Bearer {token}",
    }
    if vhost:
        headers["host"] = vhost
    request = urllib.request.Request(
        url,
        data=json.dumps(body).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            status = response.status
            payload = json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        status = error.code
        raw = error.read().decode(errors="replace")
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError:
            payload = {"raw": raw}
    record = {
        "origin": origin,
        "plane": plane,
        "httpStatus": status,
        "variables": case["variables"],
        "response": payload,
        "fieldTypes": projection(payload.get("data")) if payload.get("data") else None,
        "errors": payload.get("errors"),
    }
    with open(out_path, "w", encoding="utf-8") as handle:
        json.dump(record, handle, indent=2, sort_keys=False)
    print(f"{plane} -> http {status}, keys {list(payload)}")
    if payload.get("errors"):
        for err in payload["errors"][:4]:
            print("  error:", err.get("message"), err.get("extensions", {}).get("code"))
    if payload.get("data"):
        connection = payload["data"].get("coreWorkflows") or {}
        print("  totalCount:", connection.get("totalCount"))
        print("  edges:", len(connection.get("edges") or []))
        print("  runSummaries:", len(connection.get("runSummaries") or []))


if __name__ == "__main__":
    main()
