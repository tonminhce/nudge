#!/usr/bin/env python3
"""Count the relation-aggregate family on both planes for the named object types.

Reference leg is read-only introspection over core /graphql. Port legs are the same query
against whichever instance the caller passes. Writes a committed artifact under
rust/parity/backend so the aggregate counts stay attributable.
"""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

WORKTREE = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/obj-field-naming"
OUT = os.environ.get(
    "AGG_OUT",
    f"{WORKTREE}/rust/parity/backend/relation-aggregate-resweep-2026-12-03.json",
)
AGG_PREFIXES = (
    "countEmpty",
    "countNotEmpty",
    "countUniqueValues",
    "percentageEmpty",
    "percentageNotEmpty",
    "min",
    "max",
    "sum",
    "average",
)
TYPES = ["Probe", "NoteTarget", "TaskTarget", "Attachment", "TimelineActivity", "AgentChatThreadTarget"]


def gql(endpoint, token, query, variables=None):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    request = urllib.request.Request(
        endpoint,
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {token}"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as error:
        return {"_http": error.code, "_body": error.read()[:300].decode("utf8", "replace")}


def type_fields(endpoint, token, type_name):
    query = (
        'query T($n: String!) { __type(name: $n) { name kind fields { name type { kind name ofType { kind name } } } } }'
    )
    response = gql(endpoint, token, query, {"n": type_name})
    node = ((response.get("data") or {}).get("__type")) or {}
    return node, response.get("errors")


def unwrap(field):
    t = field.get("type") or {}
    while t.get("kind") in ("NON_NULL", "LIST") and t.get("ofType"):
        t = t["ofType"]
    return t


def measure(endpoint, token, object_type):
    node, errors = type_fields(endpoint, token, object_type)
    fields = node.get("fields") or []
    names = [f["name"] for f in fields]
    relations = [
        f["name"]
        for f in fields
        if unwrap(f).get("kind") == "OBJECT" and unwrap(f).get("name") not in (None,)
    ]
    out = {
        "objectType": object_type,
        "fieldCount": len(names),
        "fields": names,
        "relationFields": relations,
        "introspectionError": errors,
        "connections": {},
    }
    for suffix in ("Connection", "GroupByConnection"):
        conn_name = f"{object_type}{suffix}"
        cnode, cerr = type_fields(endpoint, token, conn_name)
        cfields = [f["name"] for f in (cnode.get("fields") or [])]
        aggs = [f for f in cfields if any(f.startswith(p) for p in AGG_PREFIXES)]
        by_suffix = {}
        for agg in aggs:
            for prefix in AGG_PREFIXES:
                if agg.startswith(prefix):
                    target = agg[len(prefix) :]
                    by_suffix.setdefault(target, []).append(prefix)
                    break
        relation_suffixes = {n[0].upper() + n[1:] for n in relations}
        scalar_suffixes = {n[0].upper() + n[1:] for n in names if n not in relations}
        out["connections"][conn_name] = {
            "present": bool(cnode.get("fields")),
            "fieldCount": len(cfields),
            "aggregateCount": len(aggs),
            "aggregates": sorted(aggs),
            "relationAggregateCount": sum(len(v) for s, v in by_suffix.items() if s in relation_suffixes),
            "aggregateTargets": {k: sorted(v) for k, v in sorted(by_suffix.items())},
            "targetsNotOnObjectType": sorted(
                s for s in by_suffix if s not in relation_suffixes and s not in scalar_suffixes
            ),
            "error": cerr,
        }
    return out


def main():
    legs = {}
    argv = sys.argv[1:]
    for spec in argv:
        label, endpoint, token_file = spec.split("=", 2)
        token = json.load(open(token_file))["token"]
        legs[label] = {"endpoint": endpoint, "types": {}}
        for object_type in TYPES:
            legs[label]["types"][object_type] = measure(endpoint, token, object_type)

    with open(OUT, "w") as handle:
        json.dump(legs, handle, indent=2, sort_keys=True)
    print("wrote", OUT)
    for label, leg in legs.items():
        for object_type, data in leg["types"].items():
            conn = data["connections"]
            summary = ", ".join(
                f"{name}:{c['fieldCount']}f/{c['aggregateCount']}a/{c['relationAggregateCount']}rel"
                for name, c in conn.items()
                if c["present"]
            )
            print(f"{label} {object_type} fields={data['fieldCount']} rel={len(data['relationFields'])} {summary}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
