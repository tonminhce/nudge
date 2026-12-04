#!/usr/bin/env python3
"""Two-sided capture of the core-plane filter error contract (#290).

Fifteen filter payloads, every one invalid by construction, so neither side can write a row. Each leg
is sent to the reference's `/graphql` and the port's `/graphql`; the reference token comes from a minted
token file and the port token from its own. Reads only -- no mutation is issued.

Usage:
  python3 rust/parity/operator-message-290-2026-12-04/capture-operator-contract.py \
    --ref-token /tmp/ci290-ref-token.json --port-token /tmp/ci290-port-token.json \
    --out rust/parity/operator-message-290-2026-12-04/operator-contract-after.json \
    --port-tip "$(git rev-parse --short HEAD)"

`--only-agreement` prints the table without writing the artifact.
"""

import argparse
import json
import re
import urllib.error
import urllib.request

LEGS = [
    ("uuid bogus operator", {"id": {"bogusOp": "x"}}),
    ("text bogus operator", {"jobTitle": {"bogusOp": "x"}}),
    ("date bogus operator", {"createdAt": {"bogusOp": "x"}}),
    ("ts_vector bogus operator", {"searchVector": {"bogusOp": "x"}}),
    ("text contains", {"jobTitle": {"contains": "x"}}),
    ("composite text contains", {"bodyV2": {"markdown": {"contains": "x"}}}),
    ("scalar on uuid", {"id": "x"}),
    ("scalar on text", {"jobTitle": "x"}),
    ("composite scalar", {"bodyV2": "x"}),
    ("composite bogus sub", {"bodyV2": {"bogusOp": {"eq": "x"}}}),
    ("emails bogus sub", {"emails": {"bogusOp": {"eq": "x"}}}),
    ("bad is operand", {"jobTitle": {"is": "nope"}}),
    ("two operators", {"id": {"eq": "a", "neq": "b"}}),
    ("unknown field", {"nopeNotAField": {"eq": "x"}}),
    ("empty filter", {}),
]

OPERATORS_RE = re.compile(r"Allowed operators: (.*)$")
FIELD_TYPE_RE = re.compile(r'is not valid for field "([^"]+)" of type ([A-Z_]+)')


def endpoint(token_file):
    token = json.load(open(token_file))
    host = token["origin"].split("://", 1)[1]
    if ".localhost" in host:
        return "http://127.0.0.1" + host.split(".localhost", 1)[1], host, token["token"]
    return token["origin"].rstrip("/"), None, token["token"]


def gql(value):
    if isinstance(value, dict):
        return "{ " + ", ".join("%s: %s" % (key, gql(item)) for key, item in value.items()) + " }"
    if isinstance(value, list):
        return "[" + ", ".join(gql(item) for item in value) + "]"
    if isinstance(value, bool):
        return "true" if value else "false"
    if value is None:
        return "null"
    if isinstance(value, (int, float)):
        return str(value)
    return json.dumps(value)


def run_leg(base, host, token, filter_value):
    # The filter is inlined rather than passed as a typed variable so the leg does not depend on the
    # filter input type name, which is itself part of the measured surface.
    query = "query { people(filter: %s) { edges { node { id } } } }" % gql(filter_value)
    body = {"query": query}
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    request = urllib.request.Request(
        base + "/graphql", data=json.dumps(body).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            payload = json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        try:
            payload = json.loads(raw)
        except json.JSONDecodeError:
            return {"ok": False, "code": "HTTP_%s" % error.code, "message": raw[:200]}
    except urllib.error.URLError as error:
        return {"ok": False, "code": "UNREACHABLE", "message": str(error.reason)[:200]}

    errors = payload.get("errors") or []
    if not errors:
        edges = payload.get("data", {}).get("people", {})
        return {
            "ok": True,
            "edges": len((edges or {}).get("edges") or []),
            "code": None,
            "message": None,
        }

    first = errors[0]
    message = first.get("message", "")
    entry = {
        "ok": False,
        "code": (first.get("extensions") or {}).get("code"),
        "message": message,
    }
    ops = OPERATORS_RE.search(message)
    entry["allowed"] = ops.group(1).split(", ") if ops else None
    pair = FIELD_TYPE_RE.search(message)
    entry["fieldPath"] = pair.group(1) if pair else None
    entry["fieldType"] = pair.group(2) if pair else None
    return entry


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ref-token", required=True)
    ap.add_argument("--port-token", required=True)
    ap.add_argument("--out")
    ap.add_argument("--port-tip", default="unknown")
    args = ap.parse_args()

    ref = endpoint(args.ref_token)
    port = endpoint(args.port_token)
    artifact = {"portTip": args.port_tip, "legs": {}}

    agree = 0
    for name, payload in LEGS:
        rows = {}
        for side, target in (("reference", ref), ("port", port)):
            rows[side] = run_leg(target[0], target[1], target[2], payload)
            artifact["legs"]["%s|%s" % (side, name)] = rows[side]
        same = rows["reference"].get("message") == rows["port"].get("message")
        same = same and rows["reference"].get("code") == rows["port"].get("code")
        agree += same
        print("%-26s agree=%-5s ref_code=%-18s port_code=%-18s" % (
            name, same, rows["reference"].get("code"), rows["port"].get("code")))
        print("   ref : %s" % str(rows["reference"].get("message"))[:150])
        print("   port: %s" % str(rows["port"].get("message"))[:150])

    print("AGREE %d/%d" % (agree, len(LEGS)))
    artifact["agreement"] = {"agree": agree, "legs": len(LEGS)}
    if args.out:
        json.dump(artifact, open(args.out, "w"), indent=1, sort_keys=True)
        print("wrote", args.out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
