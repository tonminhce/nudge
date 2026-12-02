#!/usr/bin/env python3
"""Capture the discovery-route contract on both sides of the port.

Reference traffic is GET-only by construction: ROUTES never leaves the verb list
below and any non-GET against the reference raises before a socket opens.
"""

import argparse
import json
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROUTES = [
    ("client-config", "/client-config"),
    ("open-api-core", "/open-api/core"),
    ("open-api-metadata", "/open-api/metadata"),
    ("rest-open-api-core", "/rest/open-api/core"),
    ("rest-open-api-metadata", "/rest/open-api/metadata"),
    ("app-billing-credits", "/app/billing/credits"),
    ("mcp-get", "/mcp"),
    ("well-known-api-catalog", "/.well-known/api-catalog"),
    ("well-known-server-card", "/.well-known/mcp/server-card.json"),
    ("well-known-oauth-authorization-server", "/.well-known/oauth-authorization-server"),
    ("well-known-oauth-protected-resource", "/.well-known/oauth-protected-resource"),
    ("well-known-oauth-protected-resource-mcp", "/.well-known/oauth-protected-resource/mcp"),
    ("auth-apps-client-metadata", "/auth/apps/client-metadata.json"),
]

METHOD_PROBES = {
    "mcp-get": ["PUT", "DELETE", "PATCH"],
    "app-billing-credits": ["PUT", "DELETE"],
    "app-billing-charge": ["GET"],
}

INTERESTING = [
    "content-type",
    "cache-control",
    "vary",
    "allow",
    "x-powered-by",
    "content-encoding",
]


def key_shapes(node, prefix="", depth=0, out=None):
    if out is None:
        out = {}
    if depth > 6:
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


def request(url, method="GET", host=None):
    headers = {"Accept": "*/*"}
    if host:
        headers["Host"] = host
    req = urllib.request.Request(url, method=method, headers=headers)
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            body = resp.read()
            return {
                "method": method,
                "status": resp.status,
                "headers": {k.lower(): v for k, v in resp.getheaders()},
                "body": decode(body),
            }
    except urllib.error.HTTPError as err:
        body = err.read()
        return {
            "method": method,
            "status": err.code,
            "headers": {k.lower(): v for k, v in err.headers.items()},
            "body": decode(body),
        }
    except Exception as err:  # unreachable/timeout
        return {"method": method, "status": None, "error": repr(err), "body": None}


def decode(raw):
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return f"<{len(raw)} binary bytes>"


def measure(base, route_path, method="GET", host=None):
    result = request(base + route_path, method, host)
    headers = result.get("headers", {})
    record = {
        "method": method,
        "url": base + route_path,
        "status": result.get("status"),
        "content_type": headers.get("content-type"),
        "cache_control": headers.get("cache-control"),
        "vary": headers.get("vary"),
        "allow": headers.get("allow"),
        "content_encoding": headers.get("content-encoding"),
        "body": result.get("body"),
        "error": result.get("error"),
    }
    body = record["body"]
    if isinstance(body, str):
        record["byte_length"] = len(body.encode("utf-8"))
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
    ap.add_argument("--reference", default="http://127.0.0.1:3001")
    ap.add_argument("--port", default="http://127.0.0.1:3000")
    ap.add_argument("--origin-host", default=None, help="Host header to send for origin-derived docs")
    ap.add_argument(
        "--out",
        default=str(Path(__file__).resolve().parent.parent / "parity/backend/discovery-routes-2026-12-03"),
    )
    args = ap.parse_args()

    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    rows = []

    for name, path in ROUTES:
        entry = {"route": path, "reference": {}, "port": {}}
        entry["reference"] = measure(args.reference, path, "GET", args.origin_host)
        if entry["reference"]["method"] != "GET":
            raise SystemExit(f"reference probe for {path} is not GET")
        entry["port"] = measure(args.port, path, "GET", args.origin_host)
        for method in METHOD_PROBES.get(name, []):
            entry["port"].setdefault("method_probes", []).append(
                measure(args.port, path, method, args.origin_host)
            )
        (out / f"{name}.json").write_text(
            json.dumps(entry, indent=2, ensure_ascii=False, sort_keys=False) + "\n",
            encoding="utf-8",
        )
        rows.append((name, path, entry["reference"], entry["port"]))

    for name, path in [("app-billing-charge", "/app/billing/charge")]:
        probe = {"route": path, "reference": None, "port": measure(args.port, path, "GET", args.origin_host)}
        (out / f"{name}-port-methods.json").write_text(
            json.dumps(probe, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
        )

    lines = ["route | ref_status ref_ct | port_status port_ct"]
    for name, path, ref, port in rows:
        lines.append(
            f"{path:52s} {str(ref['status']):4s} {str(ref['content_type'])[:44]:44s} | "
            f"{str(port['status']):4s} {str(port['content_type'])[:44]}"
        )
    (out / "summary.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print("\n".join(lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
