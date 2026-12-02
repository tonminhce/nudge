#!/usr/bin/env python3
"""Capture the discovery-route contract for the 11 mounted paths on one side.

Reference traffic never mutates: the only non-GET legs are POST /app/billing/charge
and POST /mcp sent WITHOUT an APPLICATION_ACCESS token, so the Nest guard rejects them
with 403/401 before any handler body runs; every other non-GET leg is a method
mismatch that resolves to a 404/405. No successful write is possible.
"""

import argparse
import json
import sys
import urllib.error
import urllib.request
from pathlib import Path

HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost"

# (name, path, method, needs_token)
PRIMARY = [
    ("client-config", "/client-config", "GET", False),
    ("open-api-core", "/open-api/core", "GET", False),
    ("open-api-metadata", "/open-api/metadata", "GET", False),
    ("app-billing-credits", "/app/billing/credits", "GET", False),
    ("app-billing-charge", "/app/billing/charge", "POST", False),
    ("mcp-post", "/mcp", "POST", False),
    ("well-known-api-catalog", "/.well-known/api-catalog", "GET", False),
    ("well-known-server-card", "/.well-known/mcp/server-card.json", "GET", False),
    ("well-known-oauth-authorization-server", "/.well-known/oauth-authorization-server", "GET", False),
    ("well-known-oauth-protected-resource", "/.well-known/oauth-protected-resource", "GET", False),
    ("well-known-oauth-protected-resource-mcp", "/.well-known/oauth-protected-resource/mcp", "GET", False),
]

# method-mismatch legs used to pin the fallback shape on each side
MISMATCH = [
    ("mcp-get", "/mcp", "GET"),
    ("mcp-put", "/mcp", "PUT"),
    ("mcp-delete", "/mcp", "DELETE"),
    ("app-billing-credits-post", "/app/billing/credits", "POST"),
    ("app-billing-charge-get", "/app/billing/charge", "GET"),
    ("well-known-api-catalog-post", "/.well-known/api-catalog", "POST"),
    ("open-api-core-post", "/open-api/core", "POST"),
]

TRACKED = ["content-type", "cache-control", "vary", "allow", "www-authenticate", "content-encoding"]


def key_shapes(node, prefix="", depth=0, out=None):
    if out is None:
        out = {}
    if depth > 7:
        return out
    if isinstance(node, dict):
        for key, value in node.items():
            path = f"{prefix}.{key}" if prefix else key
            if isinstance(value, (dict, list)):
                out[path] = type(value).__name__
                key_shapes(value, path, depth + 1, out)
            else:
                out[path] = "null" if value is None else type(value).__name__
    elif isinstance(node, list):
        for index, value in enumerate(node):
            path = f"{prefix}[{index}]"
            if isinstance(value, (dict, list)):
                out[path] = type(value).__name__
                key_shapes(value, path, depth + 1, out)
            else:
                out[path] = "null" if value is None else type(value).__name__
    return out


def probe(base, path, method, host, token):
    url = base + path
    headers = {"Accept": "*/*"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    data = b"{}" if method == "POST" else None
    if method == "POST":
        headers["content-type"] = "application/json"
    req = urllib.request.Request(url, method=method, headers=headers, data=data)
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            raw = resp.read()
            hdrs = {k.lower(): v for k, v in resp.getheaders()}
            status = resp.status
    except urllib.error.HTTPError as err:
        raw = err.read()
        hdrs = {k.lower(): v for k, v in err.headers.items()}
        status = err.code
    except Exception as err:
        return {"method": method, "status": None, "error": repr(err), "body": None,
                "tracked": {}, "header_keys": []}
    try:
        body = raw.decode("utf-8")
    except UnicodeDecodeError:
        body = f"<{len(raw)} binary bytes>"
    record = {
        "method": method,
        "url": url,
        "status": status,
        "body": body,
        "tracked": {h: hdrs.get(h) for h in TRACKED},
        "header_keys": sorted(k for k in hdrs if k in TRACKED),
    }
    try:
        parsed = json.loads(body)
        record["json"] = True
        record["top_level_keys"] = list(parsed) if isinstance(parsed, dict) else None
        record["key_shapes"] = key_shapes(parsed)
        record["parsed"] = parsed
    except (json.JSONDecodeError, TypeError):
        record["json"] = False
    return record


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", default="http://127.0.0.1:3001")
    ap.add_argument("--side", required=True, choices=["reference", "port"])
    ap.add_argument("--host", default=HOST)
    ap.add_argument("--token-file", default=None)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    token = None
    if args.token_file and Path(args.token_file).exists():
        token = json.load(open(args.token_file)).get("token")
    use_token = token if args.side == "reference" else None

    document = {
        "side": args.side,
        "base": args.base,
        "host_header": args.host,
        "token_minted": bool(use_token),
        "token_len": len(use_token) if use_token else 0,
        "routes": {},
        "method_mismatches": {},
    }

    for name, path, method, needs_token in PRIMARY:
        document["routes"][name] = {
            "path": path,
            "result": probe(args.base, path, method, args.host, use_token if needs_token else None),
        }
    for name, path, method in MISMATCH:
        document["method_mismatches"][name] = {
            "path": path,
            "result": probe(args.base, path, method, args.host, None),
        }

    Path(args.out).write_text(
        json.dumps(document, indent=2, ensure_ascii=False, sort_keys=False) + "\n",
        encoding="utf-8",
    )
    for name in document["routes"]:
        r = document["routes"][name]["result"]
        print(f"{name:42s} {r['method']:5s} {r['status']}  ct={str(r['tracked'].get('content-type'))[:40]}")
    print("wrote", args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
