#!/usr/bin/env python3
"""Count the SQL statements one GraphQL record request puts on the wire.

Usage: python3 rust/tools/perf-sql-count.py --origin http://127.0.0.1:3199 \
    --token-file /tmp/perf-token-3199.json --fixtures /tmp/perf-scenario-fixtures.json \
    --side nudge --wire /tmp/perf-sql.jsonl --label find_page1

Reads the JSONL produced by perf-sql-proxy.py and advances a stored offset so the
same log can be reused across labels. Statements are grouped by their leading
keywords so a repeated per-row query shows up as one line with a count.
"""

import argparse
import collections
import json
import os
import re
import time

import importlib.util


def load_bench(path):
    spec = importlib.util.spec_from_file_location("perf_bench", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def statement_kind(sql):
    collapsed = re.sub(r"\s+", " ", sql).strip()
    match = re.match(
        r"(?i)^(select|insert|update|delete|with|begin|commit|rollback|savepoint|set|show|"
        r"create|drop|alter|analyze|explain)",
        collapsed,
    )
    verb = match.group(1).upper() if match else collapsed.split(" ", 1)[0].upper()
    target = re.search(r"(?i)\bfrom\s+\"?([a-zA-Z0-9_]+)\"?\.", collapsed)
    table = target.group(1) if target else ""
    marker = ""
    if re.search(r"(?i)count\(\*\)", collapsed):
        marker = " count(*)"
    elif re.search(r"(?i)\bbegin\b", collapsed) and not table:
        marker = ""
    return f"{verb}{' ' + table if table else ''}{marker}"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--origin", required=True)
    parser.add_argument("--token-file")
    parser.add_argument("--fixtures", required=True)
    parser.add_argument("--side", required=True)
    parser.add_argument("--label")
    parser.add_argument("--wire", default="/tmp/perf-sql.jsonl")
    parser.add_argument("--state", default="/tmp/perf-sql-offset.json")
    parser.add_argument("--repeats", type=int, default=1)
    parser.add_argument("--host-header")
    parser.add_argument("--out")
    args = parser.parse_args()

    bench = load_bench(
        os.path.join(os.path.dirname(os.path.abspath(__file__)), "perf-record-query.py")
    )
    token, stored_host = bench.load_token(args.token_file)
    host = args.host_header or stored_host

    with open(args.fixtures) as handle:
        fixtures = json.load(handle)
    requests = [
        request
        for request in fixtures[args.side]
        if not args.label or request.get("label") == args.label
    ]

    offset = 0
    if os.path.exists(args.state):
        with open(args.state) as handle:
            offset = json.load(handle).get(args.wire, 0)

    report = {}
    for request in requests:
        label = request.get("label") or request.get("operationName") or "anonymous"
        with open(args.wire) as handle:
            handle.seek(offset)
            handle.read()
            start = handle.tell()

        body = {
            "operationName": request.get("operationName"),
            "query": request["query"],
            "variables": request.get("variables"),
        }
        latencies = []
        for _ in range(args.repeats):
            elapsed, failure, payload = bench.send(args.origin, body, token, host=host)
            latencies.append((round(elapsed, 2), failure, bench.row_count(payload, "")))
        time.sleep(0.4)

        with open(args.wire) as handle:
            handle.seek(start)
            new = handle.read()
        end = start + len(new.encode())

        events = []
        for line in new.splitlines():
            if not line.strip():
                continue
            event = json.loads(line)
            if event.get("event") in ("query", "parse") and event.get("sql"):
                events.append(statement_kind(event["sql"]))

        counter = collections.Counter(events)
        raws = []
        for line in new.splitlines():
            if not line.strip():
                continue
            event = json.loads(line)
            if event.get("event") in ("query", "parse") and event.get("sql"):
                raws.append(re.sub(r"\s+", " ", event["sql"]).strip())
        report[label] = {
            "http": latencies,
            "statement_total": len(events),
            "statement_kinds": dict(counter),
            "statements": raws,
        }
        offset = end
        print(f"{label}: {len(events)} statements  {dict(counter)}")
        print("   http:", latencies)

    with open(args.state, "w") as handle:
        json.dump({args.wire: offset}, handle)
    if args.out:
        with open(args.out, "w") as handle:
            json.dump(report, handle, indent=1)
        print("wrote", args.out)


if __name__ == "__main__":
    raise SystemExit(main())
