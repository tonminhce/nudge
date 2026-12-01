#!/usr/bin/env python3
"""Expand captured grid-request fixtures into matched latency scenarios.

Usage: python3 rust/tools/perf-build-fixtures.py --in /tmp/perf-query-fixtures.json \
    --out /tmp/perf-scenario-fixtures.json [--side-offset 1500] [--limit 60]

Each side keeps the selection its own grid really sends; only the variables change,
so every scenario is a shape both apps serve and the row count is reported per side.
"""

import argparse
import copy
import json
import re


def declared_variables(query):
    header = query.split("{", 1)[0]
    return {match.group(1) for match in re.finditer(r"\$(\w+)\s*:", header)}


def scenario(request, label, **variables):
    body = copy.deepcopy(request)
    body["label"] = label
    declared = declared_variables(body["query"])
    merged = {k: v for k, v in (body.get("variables") or {}).items() if k in declared}
    for key, value in variables.items():
        if key not in declared:
            continue
        if value is None:
            merged.pop(key, None)
        else:
            merged[key] = value
    body["variables"] = merged
    return body


def find_and_aggregate(requests):
    find = next(r for r in requests if "edges" in r["query"])
    aggregate = next(r for r in requests if "totalCount" in r["query"] and "edges" not in r["query"])
    return find, aggregate


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--in", dest="source", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--limit", type=int, default=60)
    parser.add_argument("--offset", type=int, default=1500)
    parser.add_argument("--filter-value", default="Role 3")
    args = parser.parse_args()

    with open(args.source) as handle:
        fixtures = json.load(handle)

    start = args.filter_value
    output = {}
    for side, requests in fixtures.items():
        find, aggregate = find_and_aggregate(requests)
        output[side] = [
            scenario(find, "find_page1", limit=args.limit, offset=0, filter={}),
            scenario(
                find,
                "find_filtered",
                limit=args.limit,
                offset=0,
                filter={"jobTitle": {"startsWith": start}},
            ),
            scenario(find, "find_deep_page", limit=args.limit, offset=args.offset, filter={}),
            scenario(find, "find_large_page", limit=200, offset=0, filter={}),
            scenario(aggregate, "agg_all", filter={}),
            scenario(
                aggregate,
                "agg_filtered",
                filter={"jobTitle": {"startsWith": start}},
            ),
        ]

    with open(args.out, "w") as handle:
        json.dump(output, handle, indent=1)
    print(
        "wrote",
        args.out,
        {side: [r["label"] for r in rows] for side, rows in output.items()},
    )


if __name__ == "__main__":
    raise SystemExit(main())
