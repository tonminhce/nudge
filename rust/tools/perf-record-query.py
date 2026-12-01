#!/usr/bin/env python3
"""Authenticated record-query latency/throughput bench for the Nudge port.

Usage:
  python3 rust/tools/perf-record-query.py --origin http://127.0.0.1:3000 \
      --token-file /tmp/nudge-token-perf.json --fixtures /tmp/perf-query-fixtures.json \
      --side nudge --out rust/parity/performance/query-<label>.json

The fixture file maps a side name to a list of GraphQL requests captured live
from the wire: [{"operationName", "query", "variables"}]. Sequential samples
measure per-request latency the way the grid experiences it; the concurrent
phase measures throughput under the same pool the server boots with.
"""

import argparse
import json
import os
import statistics
import threading
import time
import urllib.error
import urllib.request

UA = "nudge-perf-bench"


def load_token(path):
    if not path:
        return None, None
    with open(path) as handle:
        payload = json.load(handle)
    token = payload.get("token") or payload.get("accessToken")
    return token, payload.get("hostHeader")


def send(base, body, token, timeout=30, host=None):
    headers = {
        "Content-Type": "application/json",
        "User-Agent": UA,
        **({"Host": host} if host else {}),
        **({"Authorization": f"Bearer {token}"} if token else {}),
    }
    request = urllib.request.Request(
        base.rstrip("/") + "/graphql",
        data=json.dumps(body).encode(),
        headers=headers,
        method="POST",
    )
    opener = urllib.request.build_opener()
    started = time.perf_counter()
    try:
        with opener.open(request, timeout=timeout) as response:
            payload = json.loads(response.read())
        elapsed = (time.perf_counter() - started) * 1000
        errors = payload.get("errors")
        return elapsed, ("graphql-errors" if errors else None), payload
    except urllib.error.HTTPError as error:
        error.read()
        return (time.perf_counter() - started) * 1000, f"http-{error.code}", None
    except Exception as exc:  # noqa: BLE001 - a bench records any failure reason
        return (time.perf_counter() - started) * 1000, f"{type(exc).__name__}", None


def row_count(payload, operation):
    if not payload:
        return None
    data = payload.get("data") or {}
    node = data.get("people")
    if isinstance(node, dict):
        if node.get("edges") is not None:
            return len(node["edges"])
        if node.get("totalCount") is not None:
            return node["totalCount"]
    return None


def percentiles(samples):
    ordered = sorted(samples)
    total = len(ordered)

    def pick(fraction):
        return round(ordered[min(total - 1, int(total * fraction))], 2)

    return {
        "count": total,
        "p50_ms": round(statistics.median(ordered), 2),
        "p95_ms": pick(0.95),
        "p99_ms": pick(0.99),
        "max_ms": round(ordered[-1], 2),
        "mean_ms": round(statistics.fmean(ordered), 2),
    }


def sequential(base, token, request_body, samples, warmup, host=None):
    latencies = []
    failures = {}
    rows = None
    for index in range(samples + warmup):
        elapsed, failure, payload = send(base, request_body, token, host=host)
        if index >= warmup:
            if failure:
                failures[failure] = failures.get(failure, 0) + 1
            else:
                latencies.append(elapsed)
                rows = row_count(payload, request_body.get("operationName"))
        else:
            rows = row_count(payload, request_body.get("operationName")) or rows
    return latencies, failures, rows


def concurrent(base, token, request_body, workers, per_worker, host=None):
    latencies = []
    failures = {}
    lock = threading.Lock()

    def worker():
        local = []
        local_failures = {}
        for _ in range(per_worker):
            elapsed, failure, _payload = send(base, request_body, token, host=host)
            if failure:
                local_failures[failure] = local_failures.get(failure, 0) + 1
            local.append(elapsed)
        with lock:
            latencies.extend(local)
            for key, value in local_failures.items():
                failures[key] = failures.get(key, 0) + value

    threads = [threading.Thread(target=worker) for _ in range(workers)]
    started = time.perf_counter()
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    wall = time.perf_counter() - started
    report = percentiles(latencies) if latencies else {}
    report["rps"] = round(len(latencies) / wall, 1) if latencies else 0.0
    report["failures"] = failures
    return report


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--origin", required=True)
    parser.add_argument("--token-file")
    parser.add_argument("--fixtures", required=True)
    parser.add_argument("--side", required=True)
    parser.add_argument("--samples", type=int, default=60)
    parser.add_argument("--warmup", type=int, default=10)
    parser.add_argument("--workers", type=int, default=8)
    parser.add_argument("--per-worker", type=int, default=25)
    parser.add_argument("--out")
    parser.add_argument("--note", default="")
    parser.add_argument("--host-header", default=None)
    args = parser.parse_args()

    with open(args.fixtures) as handle:
        fixtures = json.load(handle)
    requests_for_side = fixtures[args.side]
    token, stored_host = load_token(args.token_file)
    host = args.host_header or stored_host

    result = {
        "capturedAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "origin": args.origin,
        "side": args.side,
        "authenticated": bool(token),
        "sample_plan": {
            "sequential_samples": args.samples,
            "sequential_warmup": args.warmup,
            "concurrent_workers": args.workers,
            "concurrent_requests_per_worker": args.per_worker,
        },
        "note": args.note,
        "scenarios": {},
    }

    for request_body in requests_for_side:
        name = request_body.get("label") or request_body.get("operationName") or "anonymous"
        seq_latencies, seq_failures, rows = sequential(
            args.origin, token, request_body, args.samples, args.warmup, host
        )
        entry = {
            "query_chars": len(request_body["query"]),
            "variables": request_body.get("variables"),
            "sequential": percentiles(seq_latencies) if seq_latencies else {"failures": seq_failures},
            "concurrent": concurrent(
                args.origin, token, request_body, args.workers, args.per_worker, host
            ),
        }
        if rows is not None:
            entry["result_rows_or_total_count"] = rows
        result["scenarios"][name] = entry
        sequential_report = entry["sequential"]
        print(
            f"{args.side:9} {name:16} "
            f"seq p50 {sequential_report.get('p50_ms', 'n/a'):>7} ms "
            f"p95 {sequential_report.get('p95_ms', 'n/a'):>7} ms "
            f"p99 {sequential_report.get('p99_ms', 'n/a'):>7} ms "
            f"rows={entry.get('result_rows_or_total_count')} "
            f"conc rps {entry['concurrent'].get('rps', 0):>7} "
            f"p95 {entry['concurrent'].get('p95_ms', 'n/a')} "
            f"failures {entry['concurrent'].get('failures') or seq_failures}"
        )

    if args.out:
        os.makedirs(os.path.dirname(args.out), exist_ok=True)
        with open(args.out, "w") as handle:
            json.dump(result, handle, indent=1, sort_keys=True)
        print("wrote", args.out)
    if not token:
        print("WARNING: no token supplied - unauthenticated responses only")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
