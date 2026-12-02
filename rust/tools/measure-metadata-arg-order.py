#!/usr/bin/env python3
"""Measure /metadata argument declaration order in the port registry against the live reference.

The differ compares arguments as a set, so a reordered declaration is invisible there. This tool
reads the reference's introspected order and the order the port's ARG_SPECS literal declares.

usage: measure-metadata-arg-order.py [out-json] [--lane-roots file]
"""

import importlib.util
import json
import os
import sys
import urllib.request

TOOLS = os.path.dirname(os.path.abspath(__file__))
SPEC = importlib.util.spec_from_file_location(
    "api_surface_diff", os.path.join(TOOLS, "api-surface-diff.py")
)
surface = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(surface)

INTROSPECTION = (
    "query{ __schema{ queryType{ fields{ name args{ name } } }"
    " mutationType{ fields{ name args{ name } } }"
    " subscriptionType{ fields{ name args{ name } } } } }"
)


def reference_order():
    token_file = surface.REF_TOKEN_FILE
    with open(token_file) as handle:
        creds = json.load(handle)
    token = creds.get("token") or next(
        value for value in creds.values() if isinstance(value, str) and len(value) > 100
    )
    origin, host = surface.loopback(creds.get("origin", "http://127.0.0.1:3001"))
    status, body = surface.post(origin + "/metadata", token, host, INTROSPECTION)
    if status != 200 or "data" not in body:
        raise SystemExit("reference introspection failed: http %s %s" % (status, str(body)[:200]))
    order = {}
    kinds = {}
    schema = body["data"]["__schema"]
    for type_key, kind in (
        ("queryType", "Query"),
        ("mutationType", "Mutation"),
        ("subscriptionType", "Subscription"),
    ):
        node = schema.get(type_key) or {}
        for field in node.get("fields") or []:
            if field.get("args"):
                order[field["name"]] = [arg["name"] for arg in field["args"]]
                kinds[field["name"]] = kind
    return order, kinds, origin


def lane_roots(path):
    if not path or not os.path.exists(path):
        return set()
    with open(path) as handle:
        payload = json.load(handle)
    if isinstance(payload, dict):
        for key in ("laneRoots", "thisLaneRoots", "roots"):
            if key in payload:
                return set(payload[key])
    return set(payload)


def main():
    out_path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(
        surface.OUT_DIR, "metadata-arg-order-%s.json" % surface.RUN_DATE
    )
    lane_file = None
    if "--lane-roots" in sys.argv:
        lane_file = sys.argv[sys.argv.index("--lane-roots") + 1]
    mine = lane_roots(lane_file)

    ref_order, ref_kinds, ref_origin = reference_order()
    meta = surface.parse_port_metadata()
    port = meta["ops"]
    spec_lines = meta["argSpecLines"]

    comparable = 0
    divergent = []
    for root, declared in port.items():
        args = list(declared.get("args") or {})
        if root not in ref_order or len(args) < 2 or len(ref_order[root]) < 2:
            continue
        comparable += 1
        if args != ref_order[root]:
            divergent.append(
                {
                    "root": root,
                    "kind": ref_kinds.get(root),
                    "reference": ref_order[root],
                    "port": args,
                    "declaredAt": ":".join(str(part) for part in spec_lines.get(root, ())),
                    "ownedByThisLane": root in mine,
                }
            )

    payload = {
        "referenceOrigin": ref_origin,
        "referenceSelection": surface.SELECTION_RS,
        "referenceRootsWithArgs": len(ref_order),
        "portRootsWithMultipleArgs": comparable,
        "orderMatches": comparable - len(divergent),
        "orderDiffers": len(divergent),
        "laneRootFile": lane_file or "",
        "divergent": divergent,
    }
    with open(out_path, "w") as handle:
        json.dump(payload, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(
        "comparable %d | matches %d | differs %d -> %s"
        % (comparable, payload["orderMatches"], len(divergent), out_path)
    )
    for row in divergent[:15]:
        print(
            "  %s %s ref=%s port=%s%s"
            % (
                row["kind"],
                row["root"],
                ",".join(row["reference"]),
                ",".join(row["port"]),
                " [this lane]" if row["ownedByThisLane"] else "",
            )
        )


if __name__ == "__main__":
    main()
