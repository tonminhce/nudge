#!/usr/bin/env python3
"""Probe which `__type` sub-selections the metadata plane actually answers.

Usage: probe-type-cells.py <token-file>

The auth-root capture needs the plane's own field list to build its signatures, and this lane owns
the `/metadata` introspection answer (`introspection_type_answer` in `metadata/api.rs`). Each cell
below differs from the previous one by exactly one selection feature, so the first cell where the
port stops matching the reference names the mechanism that is missing. Read-only: every document is a
query against `__type`.
"""

import json
import sys
import urllib.error
import urllib.request

CELLS = [
    ("name-only", '{ __type(name: "Query") { name } }'),
    ("literal-fields", '{ __type(name: "Query") { name fields { name } } }'),
    ("literal-fields-type", '{ __type(name: "Query") { fields { name type { kind name } } } }'),
    ("literal-include-deprecated",
     '{ __type(name: "Query") { fields(includeDeprecated: true) { name } } }'),
    ("literal-fields-args",
     '{ __type(name: "Query") { fields { name args { name type { kind name } } } } }'),
    ("variable-fields", 'query T($name: String!) { __type(name: $name) { name fields { name } } }'),
    ("ofType-nested", '{ __type(name: "Query") { fields { name type { kind name '
     "ofType { kind name ofType { kind name } } } } } }"),
    ("input-object", '{ __type(name: "CreateApiKeyInput") { name kind inputFields { name '
     "type { kind name } } } }"),
    ("object-nested", '{ __type(name: "CheckUserExist") { name kind fields { name '
     "type { kind name } } } }"),
]
VARIABLES = {"name": "Query"}


def call(url, headers, query, variables=None):
    body = {"query": query}
    if variables is not None:
        body["variables"] = variables
    request = urllib.request.Request(
        url, data=json.dumps(body).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read().decode("utf8", "replace"))
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        try:
            return error.code, json.loads(raw)
        except ValueError:
            return error.code, {"raw": raw[:300]}
    except Exception as error:
        return 0, {"transport": str(error)[:200]}


def count_fields(info):
    if not isinstance(info, dict):
        return -1, "-"
    members = info.get("fields")
    if members is None:
        members = info.get("inputFields")
    if members is None:
        return (-1, "null-fields") if info else (0, info.get("name") or "-")
    with_args = sum(len(field.get("args") or []) for field in members)
    with_type = sum(1 for field in members if field.get("type"))
    return len(members), "args=%d typed=%d" % (with_args, with_type)


def main():
    signed = json.load(open(sys.argv[1]))
    host = signed["origin"].split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
        base = {"host": host}
    else:
        url = signed["origin"].rstrip("/") + "/metadata"
        base = {}
    base["content-type"] = "application/json"
    authed = dict(base)
    authed["authorization"] = "Bearer " + signed["token"]

    for label, document in CELLS:
        for cell, headers in (("SIGNED", authed), ("ANON", base)):
            variables = VARIABLES if label == "variable-fields" else None
            status, payload = call(url, headers, document, variables)
            payload = payload if isinstance(payload, dict) else {}
            errors = payload.get("errors") or []
            first = errors[0] if errors else {}
            extensions = first.get("extensions") or {}
            info = (payload.get("data") or {}).get("__type")
            total, extra = count_fields(info)
            print("%s %s http=%s typeNull=%s fields=%d %s code=%s message=%s" % (
                cell, label, status, info is None, total, extra,
                extensions.get("code", "-"),
                json.dumps(first.get("message", "-"))[:150],
            ))
    return 0


if __name__ == "__main__":
    sys.exit(main())
