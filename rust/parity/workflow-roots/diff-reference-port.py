#!/usr/bin/env python3
"""Diff the reference and port coreWorkflows wire captures.

Compares the connection envelope key order, the typenames and the leaf field sets extracted from
each side's saved capture, then reports the seeded port-only case against the manifest so the
value branches are checked as well.

Usage: python3 rust/parity/workflow-roots/diff-reference-port.py
"""

import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))

REFERENCE_NODE_FIELDS = [
    "id",
    "name",
    "statuses",
    "workspaceWorkflowId",
    "isSystem",
    "visibility",
    "canChangeVisibility",
    "updatedAt",
    "__typename",
]


def load(name):
    with open(os.path.join(HERE, name), encoding="utf-8") as handle:
        return json.load(handle)


def connection(payload):
    return (payload.get("response") or {}).get("data") or {}


def key_order(obj, path=(), out=None):
    if out is None:
        out = []
    if isinstance(obj, dict):
        for key, value in obj.items():
            if key == "__typename":
                out.append(".".join(path + [key]))
                continue
            out.append(".".join(path + [key]))
            key_order(value, path + (key,), out)
    elif isinstance(obj, list):
        for item in obj:
            key_order(item, path, out)
    return out


def typenames(payload):
    found = {}

    def walk(node, path=()):
        if isinstance(node, dict):
            if "__typename" in node:
                found[".".join(path) or "$"] = node["__typename"]
            for key, value in node.items():
                walk(value, path + (key,))
        elif isinstance(node, list):
            for item in node:
                walk(item, path)

    walk((payload.get("response") or {}).get("data") or {})
    return found


def main():
    ref = load("2026-12-03-reference-graphql-empty.json")
    port = load("2026-12-03-port-graphql-empty.json")
    ref_conn = connection(ref)["coreWorkflows"]
    port_conn = connection(port)["coreWorkflows"]

    envelope = {
        "referenceKeys": list(ref_conn),
        "portKeys": list(port_conn),
        "orderMatches": list(ref_conn) == list(port_conn),
        "pageInfoReferenceKeys": list(ref_conn["pageInfo"]),
        "pageInfoPortKeys": list(port_conn["pageInfo"]),
        "pageInfoOrderMatches": list(ref_conn["pageInfo"]) == list(port_conn["pageInfo"]),
        "typenamesReference": typenames(ref),
        "typenamesPort": typenames(port),
        "typenamesMatch": typenames(ref) == typenames(port),
        "fieldTypesReference": ref.get("fieldTypes"),
        "fieldTypesPort": port.get("fieldTypes"),
        "httpStatus": {"reference": ref["httpStatus"], "port": port["httpStatus"]},
    }

    populated = load("2026-12-03-port-graphql-populated-port-only.json")
    manifest = json.load(open("/tmp/cw-parity-seed.json", encoding="utf-8"))
    conn = connection(populated)["coreWorkflows"]
    nodes = [edge["node"] for edge in conn["edges"]]
    names = [node["name"] for node in nodes]
    summaries = {s["coreWorkflowId"]: s for s in conn["runSummaries"]}
    checks = {
        "visibleNames": {
            "expected": manifest["expectation"]["visibleNames"],
            "actual": names,
            "match": names == manifest["expectation"]["visibleNames"],
        },
        "hiddenPrivateForeignCreator": {
            "expected": manifest["expectation"]["hiddenPrivateForeignCreator"] not in names,
            "actual": manifest["expectation"]["hiddenPrivateForeignCreator"] not in names,
            "match": (
                manifest["expectation"]["hiddenPrivateForeignCreator"] not in names
            ),
        },
        "hiddenBySystemFilter": {
            "expected": manifest["expectation"]["hiddenBySystemFilter"] not in names,
            "actual": manifest["expectation"]["hiddenBySystemFilter"] not in names,
            "match": manifest["expectation"]["hiddenBySystemFilter"] not in names,
        },
        "nodeFieldOrder": {
            "expected": REFERENCE_NODE_FIELDS,
            "actual": list(nodes[0]) if nodes else [],
            "match": (list(nodes[0]) if nodes else []) == REFERENCE_NODE_FIELDS,
        },
        "runCountLast14Days": {
            "expected": manifest["expectation"]["runCountLast14DaysActive"],
            "actual": summaries.get(manifest["workflowIds"][0], {}).get("runCountLast14Days"),
            "match": summaries.get(manifest["workflowIds"][0], {}).get("runCountLast14Days")
            == manifest["expectation"]["runCountLast14DaysActive"],
        },
        "recentRunsCapped": {
            "expected": manifest["expectation"]["recentRunsLength"],
            "actual": len(
                summaries.get(manifest["workflowIds"][0], {}).get("recentRuns", [])
            ),
            "match": len(summaries.get(manifest["workflowIds"][0], {}).get("recentRuns", []))
            == manifest["expectation"]["recentRunsLength"],
        },
    }
    checks["allMatch"] = all(
        value["match"] for value in checks.values() if isinstance(value, dict)
    )

    pagination = {}
    for case in ("page1-first-1", "page2-after-1", "name-filter", "statuses-filter", "asc-order"):
        capture = load(f"2026-12-03-port-graphql-{case}-port-only.json")
        target = connection(capture)["coreWorkflows"]
        pagination[case] = {
            "totalCount": target["totalCount"],
            "edges": [edge["node"]["name"] for edge in target["edges"]],
            "hasNextPage": target["pageInfo"]["hasNextPage"],
            "endCursor": target["pageInfo"]["endCursor"],
        }

    out = {
        "note": (
            "Reference is read-only and its workspace holds zero workflows, so only the empty "
            "branch is two-sided. The populated branch is port-only evidence."
        ),
        "emptyCaseTwoSided": envelope,
        "populatedCasePortOnly": checks,
        "paginationAndFilterCasesPortOnly": pagination,
    }
    path = os.path.join(HERE, "2026-12-03-diff.json")
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(out, handle, indent=2)
    print(json.dumps(out["emptyCaseTwoSided"], indent=2)[:1200])
    print("populated checks allMatch:", checks["allMatch"])
    for name, value in checks.items():
        if isinstance(value, dict):
            print(f"  {name}: match={value['match']}")
    print("wrote", path)


if __name__ == "__main__":
    main()
