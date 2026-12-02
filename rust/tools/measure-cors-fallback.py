#!/usr/bin/env python3
"""Compare the CORS headers and unmatched-path contracts of two HTTP surfaces."""

import argparse
import http.client
import json
import sys
import urllib.parse

HEADER_FIELDS = (
    "access-control-allow-origin",
    "access-control-allow-credentials",
    "access-control-allow-methods",
    "access-control-allow-headers",
    "access-control-expose-headers",
    "vary",
    "content-type",
)

ENVELOPE_FIELDS = (
    "allow",
    "accept-ranges",
    "content-range",
    "content-length",
    "transfer-encoding",
    "etag",
    "last-modified",
    "cache-control",
    "cdn-cache-control",
    "cloudflare-cdn-cache-control",
    "content-encoding",
    "x-content-type-options",
    "x-frame-options",
    "permissions-policy",
    "content-security-policy",
    "x-powered-by",
)

ORIGIN = "http://localhost:3000"

LEGS = (
    ("GET", "/graphql", {}),
    ("POST", "/graphql", {"content-type": "application/json"}, '{"query":"{ __typename }"}'),
    ("GET", "/graphql", {"origin": ORIGIN}),
    ("POST", "/graphql", {"origin": ORIGIN, "content-type": "application/json"}, '{"query":"{ __typename }"}'),
    ("PUT", "/graphql", {"origin": ORIGIN}),
    ("HEAD", "/graphql", {"origin": ORIGIN}),
    ("HEAD", "/metadata", {"origin": ORIGIN}),
    ("OPTIONS", "/graphql", {"origin": ORIGIN, "access-control-request-method": "POST"}),
    ("OPTIONS", "/graphql", {
        "origin": ORIGIN,
        "access-control-request-method": "POST",
        "access-control-request-headers": "authorization, content-type, apollo-require-preflight",
    }),
    ("OPTIONS", "/graphql", {"access-control-request-method": "POST"}),
    ("GET", "/metadata", {"origin": ORIGIN}),
    ("POST", "/metadata", {"origin": ORIGIN, "content-type": "application/json"}, '{"query":"{ __typename }"}'),
    ("PUT", "/metadata", {"origin": ORIGIN}),
    ("DELETE", "/metadata", {"origin": ORIGIN}),
    ("PATCH", "/metadata", {"origin": ORIGIN}),
    ("OPTIONS", "/metadata", {"origin": ORIGIN, "access-control-request-method": "POST"}),
    ("GET", "/healthz", {"origin": ORIGIN}),
    ("GET", "/healthz", {"accept-encoding": "gzip, br"}),
    ("PUT", "/rest", {"origin": ORIGIN}),
    ("HEAD", "/people", {"origin": ORIGIN}),
    ("GET", "/client-config", {"origin": ORIGIN}),
    ("OPTIONS", "/app/billing", {"origin": ORIGIN, "access-control-request-method": "POST"}),
    ("GET", "/app/billing", {"origin": ORIGIN}),
    ("GET", "/rest", {"origin": ORIGIN}),
    ("GET", "/rest/nope", {"origin": ORIGIN}),
    ("POST", "/rest/nope", {"origin": ORIGIN}),
    ("GET", "/auth/nope", {}),
    ("POST", "/auth/nope", {}),
    ("GET", "/graphql/nope", {"origin": ORIGIN}),
    ("POST", "/graphql/nope", {"origin": ORIGIN, "content-type": "application/json"}, '{"query":"{ __typename }"}'),
    ("GET", "/metadata/nope", {"origin": ORIGIN}),
    ("POST", "/metadata/nope", {"origin": ORIGIN}),
    ("PUT", "/metadata/nope", {"origin": ORIGIN}),
    ("GET", "/api/nope", {"origin": ORIGIN}),
    ("GET", "/assets/missing.js", {"origin": ORIGIN}),
    ("POST", "/assets/missing.js", {"origin": ORIGIN}),
    ("GET", "/people", {"origin": ORIGIN}),
    ("GET", "/some/deep/route", {"origin": ORIGIN}),
    ("POST", "/graphql", {"content-type": "application/json"}, '{"query":"{ __typename }"}', True),
    ("POST", "/graphql", {"content-type": "application/json"}, '{"query":"query {"}', True),
    ("POST", "/graphql", {"content-type": "application/json"}, '{"query":"query($x:Int!){ findManyPeople(limit:$x) { id } }","variables":null}', True),
    ("GET", "/graphql?query=%7B__typename%7D", {}, None, True),
    ("POST", "/metadata", {"content-type": "application/json"}, '{"query":"{ __typename }"}', True),
    ("GET", "/rest/people?limit=1", {}, None, True),
    ("HEAD", "/rest/people?limit=1", {}, None, True),
    ("GET", "/rest/nope", {}, None, True),
    ("GET", "/client-config", {}, None, True),
)

CONDITIONAL_LEGS = (
    ("GET", "/healthz", {"origin": ORIGIN}, None),
    ("GET", "/healthz", {"accept-encoding": "gzip, br"}, None),
    ("GET", "/rest/nope", {"origin": ORIGIN}, None),
    ("GET", "/client-config", {"origin": ORIGIN}, None),
    ("GET", "/metadata?query=%7B__typename%7D", {"origin": ORIGIN}, None),
    ("GET", "/graphql?query=%7B__typename%7D", {"origin": ORIGIN}, None),
    ("GET", "/people", {"origin": ORIGIN}, None),
    ("GET", "/rest/people?limit=1", {}, None, True),
)


def capture(base, method, path, headers, body=None):
    target = urllib.parse.urlsplit(base)
    port = target.port or (443 if target.scheme == "https" else 80)
    client = http.client.HTTPConnection(target.hostname, port, timeout=25)
    client.request(method, path, body=body, headers=headers)
    response = client.getresponse()
    raw = response.read()
    pairs = [(name.lower(), value) for name, value in response.getheaders()]
    client.close()
    lowered = dict(pairs)
    digest = raw.decode("utf-8", "replace") if looks_textual(raw) else ""
    return {
        "status": response.status,
        "headers": {name: lowered.get(name) for name in HEADER_FIELDS if lowered.get(name) is not None},
        "envelope": {name: lowered.get(name) for name in ENVELOPE_FIELDS if lowered.get(name) is not None},
        "header_order": [name for name, _ in pairs if name in HEADER_FIELDS],
        "content_length": len(raw),
        "body_kind": classify(raw),
        "body": normalize_body(raw),
    }


def looks_textual(raw):
    return b"\0" not in raw[:4096]


def classify(raw):
    if not raw:
        return "empty"
    head = raw[:200].decode("utf-8", "replace").strip().lower()
    if head.startswith("<!doctype") or head.startswith("<html"):
        return "shell"
    if head.startswith("{") or head.startswith("["):
        return "json"
    return "other"


def normalize_body(raw):
    if not looks_textual(raw):
        return "<binary>"
    text = raw.decode("utf-8", "replace").strip()
    if text[:1] in "{[":
        try:
            return json.dumps(json.loads(text), separators=(",", ":"))
        except ValueError:
            return text
    if text[:15].lower().startswith("<!doctype html"):
        return "<shell>"
    return text


def conditional_capture(base, method, path, headers, body=None):
    initial = capture(base, method, path, headers, body)
    tag = initial["envelope"].get("etag")
    if tag is None:
        return {"etag": None, "conditional": None, "initial_status": initial["status"]}
    headers = dict(headers)
    headers["if-none-match"] = tag
    return {
        "etag": tag,
        "conditional": capture(base, method, path, headers, body),
        "initial_status": initial["status"],
    }


def compare_condition(reference, port):
    if reference["etag"] is None or port["etag"] is None:
        if reference["etag"] is None and port["etag"] is None:
            return []
        return [f"etag-presence\t{reference['etag']!r}\t{port['etag']!r}"]
    return compare(reference["conditional"], port["conditional"], opaque=("etag",))


def read_token(path):
    if not path:
        return None
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)["token"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", default="http://127.0.0.1:3001")
    parser.add_argument("--port", default="http://127.0.0.1:3000")
    parser.add_argument("--reference-token", help="JSON handle holding the reference token")
    parser.add_argument("--port-token", help="JSON handle holding the port token")
    parser.add_argument("--json", dest="json_out")
    parser.add_argument("--leg", help="limit the verdict printout to legs containing this text")
    args = parser.parse_args()

    tokens = {
        "reference": read_token(args.reference_token),
        "port": read_token(args.port_token),
    }
    rows = []
    errors = []
    for leg in LEGS:
        method, path, headers = leg[0], leg[1], dict(leg[2])
        body = leg[3] if len(leg) > 3 else None
        authed = leg[4] if len(leg) > 4 else False
        entry = {"leg": f"{method} {path}" + (" authed" if authed else ""), "origin": "origin" in headers}
        side_headers = {}
        ready = True
        for side, base in (("reference", args.reference), ("port", args.port)):
            chosen = dict(headers)
            if authed:
                if not tokens[side]:
                    errors.append(f"{method} {path} on {base}: no token handle for {side}")
                    ready = False
                    break
                chosen["authorization"] = "Bearer " + tokens[side]
            side_headers[side] = chosen
        if not ready:
            entry["reference"] = entry["port"] = None
            entry["diffs"] = ["capture-failed"]
            rows.append(entry)
            continue
        for side, base in (("reference", args.reference), ("port", args.port)):
            try:
                entry[side] = capture(base, method, path, side_headers[side], body)
            except Exception as exc:
                errors.append(f"{method} {path} on {base}: {type(exc).__name__}: {exc}")
                entry[side] = None
        if entry["reference"] and entry["port"]:
            entry["diffs"] = compare(entry["reference"], entry["port"])
        else:
            entry["diffs"] = ["capture-failed"]
        rows.append(entry)

    for leg in CONDITIONAL_LEGS:
        method, path = leg[0], leg[1]
        headers = dict(leg[2])
        body = leg[3] if len(leg) > 3 else None
        authed = leg[4] if len(leg) > 4 else False
        entry = {
            "leg": f"{method} {path} if-none-match" + (" authed" if authed else ""),
            "origin": "origin" in headers,
            "conditional": True,
        }
        side_headers = {}
        ready = True
        for side, base in (("reference", args.reference), ("port", args.port)):
            chosen = dict(headers)
            if authed:
                if not tokens[side]:
                    errors.append(
                        f"conditional {method} {path} on {base}: no token handle for {side}"
                    )
                    ready = False
                    break
                chosen["authorization"] = "Bearer " + tokens[side]
            side_headers[side] = chosen
        if not ready:
            entry["reference"] = entry["port"] = None
            entry["diffs"] = ["capture-failed"]
            rows.append(entry)
            continue
        for side, base in (("reference", args.reference), ("port", args.port)):
            try:
                entry[side] = conditional_capture(
                    base, method, path, side_headers[side], body
                )
            except Exception as exc:
                errors.append(f"conditional {method} {path} on {base}: {type(exc).__name__}: {exc}")
                entry[side] = None
        if entry["reference"] and entry["port"]:
            entry["diffs"] = compare_condition(entry["reference"], entry["port"])
        else:
            entry["diffs"] = ["capture-failed"]
        rows.append(entry)

    failures = [row for row in rows if row["diffs"]]
    known_names = {"header-order", "x-powered-by"}
    substantive = [
        row
        for row in rows
        if any(field.split("\t", 1)[0] not in known_names for field in row["diffs"])
    ]
    conditional_rows = sum(1 for row in rows if row.get("conditional"))
    print(
        f"legs: {len(rows)} ({len(rows) - conditional_rows} plain + {conditional_rows} conditional)"
        f"  matching: {len(rows) - len(failures)}  diverging: {len(failures)}"
        f"  beyond-header-order-and-x-powered-by: {len(substantive)}"
    )
    tally = {}
    for row in rows:
        for field in row["diffs"]:
            name = field.split("\t", 1)[0]
            tally[name] = tally.get(name, 0) + 1
    if tally:
        print("\nfield tally (legs where the field diverges):")
        for name, count in sorted(tally.items(), key=lambda item: (-item[1], item[0])):
            print(f"  {name}: {count}/{len(rows)}")
    for row in rows:
        if not row["diffs"]:
            continue
        if args.leg and args.leg not in row["leg"]:
            continue
        print(f"\n{row['leg']}")
        for field in row["diffs"]:
            if field == "capture-failed":
                print("  capture-failed")
                continue
            name, left, right = field.split("\t", 2)
            print(f"  {name}: reference={left} port={right}")
    for error in errors:
        print(f"ERROR {error}", file=sys.stderr)

    if args.json_out:
        payload = {
            "instrument": "rust/tools/measure-cors-fallback.py",
            "reference": args.reference,
            "port": args.port,
            "legs": rows,
            "summary": {"total": len(rows), "matching": len(rows) - len(failures), "diverging": len(failures)},
            "errors": errors,
        }
        with open(args.json_out, "w", encoding="utf-8") as handle:
            json.dump(payload, handle, indent=2, sort_keys=False)
            handle.write("\n")
        print(f"\nartifact: {args.json_out}")

    return 1 if errors else 0


def compare(reference, port, opaque=()):
    diffs = []
    if reference["status"] != port["status"]:
        diffs.append(f"status\t{reference['status']}\t{port['status']}")
    for name in HEADER_FIELDS:
        left = reference["headers"].get(name)
        right = port["headers"].get(name)
        if name == "access-control-allow-origin" and left == "*" and right == ORIGIN:
            continue
        if name == "etag" and reference["body_kind"] == "json" and reference["body"] != port["body"]:
            if (left is None) != (right is None):
                diffs.append(f"etag-presence\t{left is not None}\t{right is not None}")
            continue
        if left != right:
            diffs.append(f"{name}\t{left!r}\t{right!r}")
    for name in ENVELOPE_FIELDS:
        left = reference["envelope"].get(name)
        right = port["envelope"].get(name)
        if name in opaque and left is not None and right is not None:
            continue
        if left != right:
            diffs.append(f"{name}\t{left!r}\t{right!r}")
    if reference["header_order"] != port["header_order"]:
        diffs.append(f"header-order\t{reference['header_order']}\t{port['header_order']}")
    if reference["body_kind"] != port["body_kind"]:
        diffs.append(f"body-kind\t{reference['body_kind']}\t{port['body_kind']}")
    elif reference["body_kind"] in ("json", "empty", "other") and reference["body"] != port["body"]:
        diffs.append(f"body\t{reference['body'][:160]!r}\t{port['body'][:160]!r}")
    return diffs


if __name__ == "__main__":
    sys.exit(main())
