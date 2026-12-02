#!/usr/bin/env python3
"""Compare the port's tabled type field lists against the live reference.

CAVEAT: the reference's introspection omits some queryable names (Application.defaultRoleId,
View.isCustom, NavigationMenuItem.folderId, Object.isUIReadOnly ...), so a "port-only" row here is
NOT proof that the port serves a name the reference rejects. Ask the query instead:
tools/port-only-field-probe.py.
"""

import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request

REFERENCE_ROOT = "http://127.0.0.1:3001"
REFERENCE_TOKEN = "/tmp/ref-token-creds.json"
SELECTION = "rust/crates/server/src/metadata/api/selection.rs"

FIELD_SELECTION = (
    "t%d: __type(name: %s) { name kind fields { name type { kind name ofType "
    "{ kind name ofType { kind name ofType { kind name } } } } } }"
)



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
        return (type_text(node.get("ofType")) or "?") + "!"
    if node["kind"] == "LIST":
        return "[" + (type_text(node.get("ofType")) or "?") + "]"
    return node["name"]


def named_type(node):
    if node is None:
        return None
    if node["kind"] in ("NON_NULL", "LIST"):
        return named_type(node.get("ofType"))
    return node["name"]


def introspect_raw(query):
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


def introspect(names):
    parts = [
        FIELD_SELECTION % (index, json.dumps(name)) for index, name in enumerate(names)
    ]
    return introspect_raw("query { " + " ".join(parts) + " }")


def union_members(name):
    body = introspect_raw(
        'query { __type(name: %s) { kind possibleTypes { name } } }' % json.dumps(name)
    )
    entry = (body.get("data") or {}).get("__type") or {}
    return entry.get("possibleTypes") or []


def member_fields(name):
    body = introspect_raw("query { " + (FIELD_SELECTION % (0, json.dumps(name))) + " }")
    entry = (body.get("data") or {}).get("t0") or {}
    return [
        {
            "name": field["name"],
            "typeText": type_text(field["type"]),
            "namedType": named_type(field["type"]),
        }
        for field in entry.get("fields") or []
    ]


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
        fields = re.findall(r'"([A-Za-z0-9_]+)"', match.group(2))
        entries[match.group(1)] = fields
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
    unions = []
    missing = []
    for index, name in enumerate(names):
        entry = data.get("t%d" % index)
        if not entry:
            missing.append(name)
            continue
        if entry.get("kind") == "UNION":
            members = []
            for member in union_members(name):
                fields = member_fields(member["name"])
                members.append({"name": member["name"], "fields": sorted(f["name"] for f in fields)})
                for field in fields:
                    rows.append(
                        {
                            "type": name,
                            "field": field["name"],
                            "typeText": field["typeText"],
                            "namedType": field["namedType"],
                            "unionMember": member["name"],
                        }
                    )
            unions.append({"union": name, "members": members})
            continue
        for field in entry.get("fields") or []:
            rows.append(
                {
                    "type": name,
                    "field": field["name"],
                    "typeText": type_text(field["type"]),
                    "namedType": named_type(field["type"]),
                }
            )

    port = port_registry()
    reference_fields = {}
    for row in rows:
        reference_fields.setdefault(row["type"], []).append(row["field"])
    divergences = []
    for name in names:
        port_fields = port.get(name, [])
        reference_list = reference_fields.get(name, [])
        for field in sorted(set(port_fields) - set(reference_list)):
            divergences.append({"type": name, "field": field, "kind": "port-only"})
        for field in sorted(set(reference_list) - set(port_fields)):
            divergences.append({"type": name, "field": field, "kind": "reference-only"})

    payload = {
        "capturedAt": subprocess.run(
            ["date", "-u", "+%Y-%m-%dT%H:%M:%SZ"], capture_output=True, text=True
        ).stdout.strip(),
        "types": names,
        "missingTypes": missing,
        "fields": rows,
        "unions": unions,
        "fieldListDivergences": divergences,
    }
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=1)
    print("types", len(names), "missing", len(missing), "fields", len(rows))
    print("field-list divergences:", len(divergences))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
