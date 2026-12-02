#!/usr/bin/env python3
"""Introspect the reference for the port's tabled types and emit the object-field table."""

import json
import re
import subprocess
import sys
import urllib.request

REFERENCE_ROOT = "http://127.0.0.1:3001"
REFERENCE_TOKEN = "/tmp/ref-token-creds.json"
SELECTION = "rust/crates/server/src/metadata/api/selection.rs"


def registry_types():
    source = open(SELECTION).read()
    start = source.index("const TYPE_REGISTRY")
    end = source.index("const ROOT_FIELDS")
    body = source[start:end]
    names = []
    for match in re.finditer(r'\(\s*"([A-Za-z0-9_]+)",\s*&\[', body):
        if match.group(1) not in names:
            names.append(match.group(1))
    return names


def type_text(node):
    if node is None:
        return None
    if node["kind"] == "NON_NULL":
        inner = type_text(node.get("ofType"))
        return (inner or "?") + "!"
    if node["kind"] == "LIST":
        return "[" + (type_text(node.get("ofType")) or "?") + "]"
    return node["name"]


def named_type(node):
    if node is None:
        return None
    if node["kind"] in ("NON_NULL", "LIST"):
        return named_type(node.get("ofType"))
    return node["name"]


def introspect(names):
    parts = []
    for index, name in enumerate(names):
        parts.append(
            't%d: __type(name: %s) { name kind fields { name type { kind name ofType '
            "{ kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } }"
            % (index, json.dumps(name))
        )
    query = "query { " + " ".join(parts) + " }"
    request = urllib.request.Request(
        REFERENCE_ROOT + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + json.load(open(REFERENCE_TOKEN))["token"],
        },
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        return json.load(response)


def port_registry():
    source = open(SELECTION).read()
    start = source.index("const TYPE_REGISTRY")
    end = source.index("const ROOT_FIELDS")
    body = source[start:end]
    entries = {}
    pattern = re.compile(
        r'\(\s*"([A-Za-z0-9_]+)",\s*&\[(.*?)\],\s*&\[(.*?)\],?\s*\)', re.S
    )
    for match in pattern.finditer(body):
        name = match.group(1)
        fields = re.findall(r'"([A-Za-z0-9_]+)"', match.group(2))
        relations = re.findall(r'\("([A-Za-z0-9_]+)",\s*"([A-Za-z0-9_]+)"\)', match.group(3))
        entries[name] = {"fields": fields, "relations": dict(relations)}
    return entries


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "/tmp/reference-type-fields.json"
    names = registry_types()
    body = introspect(names)
    if body.get("errors"):
        print("introspection error:", body["errors"][0].get("message"))
        return 1
    data = body.get("data") or {}
    rows = []
    missing = []
    for index, name in enumerate(names):
        entry = data.get("t%d" % index)
        if not entry:
            missing.append(name)
            continue
        for field in entry.get("fields") or []:
            text = type_text(field["type"])
            named = named_type(field["type"])
            rows.append(
                {
                    "type": name,
                    "field": field["name"],
                    "typeText": text,
                    "namedType": named,
                }
            )
    port = port_registry()
    reference_fields = {}
    for row in rows:
        reference_fields.setdefault(row["type"], []).append(row["field"])
    divergences = []
    for name in names:
        port_fields = port.get(name, {}).get("fields", [])
        reference_list = reference_fields.get(name, [])
        for field in sorted(set(port_fields) - set(reference_list)):
            divergences.append(
                {"type": name, "field": field, "kind": "port-only"}
            )
        for field in sorted(set(reference_list) - set(port_fields)):
            divergences.append(
                {"type": name, "field": field, "kind": "reference-only"}
            )
    payload = {
        "capturedAt": subprocess.run(
            ["date", "-u", "+%Y-%m-%dT%H:%M:%SZ"], capture_output=True, text=True
        ).stdout.strip(),
        "types": names,
        "missingTypes": missing,
        "fields": rows,
        "fieldListDivergences": divergences,
    }
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=1)
    print("types", len(names), "missing", len(missing), "fields", len(rows))
    print("field-list divergences:", len(divergences))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
