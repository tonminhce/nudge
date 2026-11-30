import json
import os
import re
import sys
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import importlib.util

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location(
    "parity_compare", os.path.join(here, "parity-compare.py")
)
pc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pc)


def authorization_header(server, node_token, rust_token):
    if server == "node":
        token = node_token
    elif server == "rust":
        token = rust_token
    else:
        raise ValueError("unknown parity server")
    return f"Bearer {token}"


def build_request(server, base, method, path, node_token, rust_token):
    req = urllib.request.Request(base + path, method=method)
    req.add_header("content-type", "application/json")
    req.add_header(
        "authorization", authorization_header(server, node_token, rust_token)
    )
    return req


def load_tokens():
    node_token = os.environ.get("NODE_TOKEN")
    rust_token = os.environ.get("RUST_TOKEN")
    if node_token and rust_token:
        return node_token, rust_token
    try:
        pair_node, pair_rust, _ = pc.fetch_parity_pair()
    except Exception:
        raise SystemExit("could not load token pair from the parity pair loader")
    node_token = node_token or pair_node
    rust_token = rust_token or pair_rust
    if not node_token or not rust_token:
        raise SystemExit("parity pair loader returned an incomplete token pair")
    return node_token, rust_token


def selftest():
    node_token = "node-selftest-token"
    rust_token = "rust-selftest-token"
    node_request = build_request(
        "node", pc.NODE_BASE, "GET", "/rest/people", node_token, rust_token
    )
    rust_request = build_request(
        "rust", pc.RUST_BASE, "GET", "/rest/people", node_token, rust_token
    )
    matches = (
        node_request.full_url == pc.NODE_BASE + "/rest/people"
        and node_request.get_header("Authorization") == "Bearer node-selftest-token"
        and rust_request.full_url == pc.RUST_BASE + "/rest/people"
        and rust_request.get_header("Authorization") == "Bearer rust-selftest-token"
    )
    print("selftest token routing -> %s" % ("MATCH" if matches else "DIFF"))
    return 0 if matches else 1


CASES = [
    ("GET", "/rest/people?limit=bogus"),
    ("GET", "/rest/people?filter=bogus"),
    ("GET", "/rest/people?depth=2"),
    ("GET", "/rest/people?order_by=bogus"),
    ("GET", "/rest/people?starting_after=bogus"),
    ("GET", "/rest/people?ending_before=bogus&starting_after=bogus"),
    ("GET", "/rest/people?fields=name,companyId"),
    ("GET", "/rest/people?fields=name,bogusField"),
    ("GET", "/rest/people?fields="),
    ("GET", "/rest/people/bogus-uuid"),
    ("GET", "/rest/bogus-object"),
    ("GET", "/rest/people/11111111-1111-1111-1111-111111111111"),
    ("GET", "/rest/people/too/many/segments"),
    ("PATCH", "/rest/people"),
    ("DELETE", "/rest/people?filter=%7B%7D"),
    ("GET", "/rest/people?group_by=bogus&limit=1"),
    ("GET", "/rest/people?fields=company&limit=1"),
    ("GET", "/rest/people?fields=company&depth=1&limit=1"),
]


def fetch(server, base, method, path, node_token, rust_token):
    req = build_request(server, base, method, path, node_token, rust_token)
    try:
        with urllib.request.urlopen(req, timeout=60) as response:
            return response.status, json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode()
        try:
            return error.code, json.loads(raw)
        except Exception:
            return error.code, raw


def deep_diff(path, node, rust, out):
    if isinstance(node, dict) and isinstance(rust, dict):
        for key in sorted(set(node) | set(rust)):
            deep_diff(
                f"{path}.{key}",
                node.get(key, "<missing>"),
                rust.get(key, "<missing>"),
                out,
            )
    elif isinstance(node, list) and isinstance(rust, list):
        if len(node) != len(rust):
            out.append(f"{path}: len node={len(node)} rust={len(rust)}")
        else:
            for index, (left, right) in enumerate(zip(node, rust)):
                deep_diff(f"{path}[{index}]", left, right, out)
    else:
        normalized_node = redact_credentials(pc.normalize(json.dumps(node)))
        normalized_rust = redact_credentials(pc.normalize(json.dumps(rust)))
        if normalized_node != normalized_rust:
            out.append(
                f"{redact_credentials(path)}: node={normalized_node[:80]} "
                f"rust={normalized_rust[:80]}"
            )


def redact_credentials(value):
    value = str(value)
    for credential in CREDENTIALS:
        value = value.replace(credential, "<redacted>")
    return value


if "--selftest" in sys.argv:
    sys.exit(selftest())

NODE_TOKEN, RUST_TOKEN = load_tokens()
CREDENTIALS = (NODE_TOKEN, RUST_TOKEN)

failures = 0
for method, path in CASES:
    node_status, node_body = fetch(
        "node", pc.NODE_BASE, method, path, NODE_TOKEN, RUST_TOKEN
    )
    rust_status, rust_body = fetch(
        "rust", pc.RUST_BASE, method, path, NODE_TOKEN, RUST_TOKEN
    )
    diffs = []
    if node_status != rust_status:
        diffs.append(f"status: node={node_status} rust={rust_status}")
    deep_diff("<root>", node_body, rust_body, diffs)
    label = "MATCH" if not diffs else "DIFF "
    print(f"{label} {method} {path}")
    for diff in diffs[:6]:
        print(f"  {diff}")
    failures += bool(diffs)

print(f"\n{failures} differences")
sys.exit(1 if failures else 0)
