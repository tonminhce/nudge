#!/usr/bin/env python3
"""Project the raw network log of a wire capture into an operation contract.

Usage: op-contract.py <wire.json> <OperationName> [OperationName...]

For each requested operation it prints the kind, the variables the page actually
sent, the GraphQL document text, and a structural projection of the JSON response
(keys with value types, one level of arrays), so a dependency row can cite the real
contract instead of a guessed one. Token-shaped strings are masked.
"""
import json
import re
import sys

TOKEN = re.compile(r"^(?:[A-Za-z0-9_-]{20,}\.)[A-Za-z0-9_-]*\.[A-Za-z0-9_-]+$|[0-9a-f]{32,}")


def mask(value):
    if isinstance(value, str) and TOKEN.search(value):
        return "<masked:%d chars>" % len(value)
    return value


def shape(node, depth=0):
    if isinstance(node, dict):
        if depth > 6:
            return "..."
        return {key: shape(value, depth + 1) for key, value in sorted(node.items())}
    if isinstance(node, list):
        if not node:
            return []
        return [shape(node[0], depth + 1), "len=%d" % len(node)]
    if isinstance(node, str):
        text = mask(node)
        return text if not isinstance(text, str) or len(text) <= 120 else text[:120] + "..."
    return node


def main():
    path, names = sys.argv[1], sys.argv[2:]
    log = json.load(open(path))
    entries = log.get("netlog") or []
    found = set()
    for entry in entries:
        if entry.get("operationName") not in names:
            continue
        found.add(entry["operationName"])
        try:
            payload = json.loads(entry.get("postData") or "{}")
        except ValueError:
            payload = {}
        print("=== %s ===" % entry["operationName"])
        print("url=%s status=%s" % (entry.get("url"), entry.get("status")))
        print("variables=%s" % json.dumps(payload.get("variables"), sort_keys=True))
        print("document:")
        print((payload.get("query") or "").strip())
        body = entry.get("response")
        try:
            parsed = json.loads(body) if isinstance(body, str) else body
        except (TypeError, ValueError):
            parsed = None
        print("response_shape=%s" % json.dumps(shape(parsed), indent=1))
        print()
    missing = [name for name in names if name not in found]
    print("REQUESTED=%d SEEN=%d MISSING=%s" % (len(names), len(found), ",".join(missing) or "none"))
    other = sorted({e.get("operationName") for e in entries if e.get("operationName")})
    print("ALL_OPERATIONS=%s" % json.dumps(other, indent=0))


if __name__ == "__main__":
    main()
