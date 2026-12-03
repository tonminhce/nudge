#!/usr/bin/env python3
"""Enumerate the metadata stub responder and measure which of its declared defaults are reachable.

Tracker #154 asks whether the stub-responder roots actually answer the defaults they declare. This
script answers that in three measured steps, with no writes on either side:

  1. it parses STUB_ROOTS out of `crates/server/src/metadata/api/service.rs` and recomputes the value
     `stub_root_value` would answer for each declared return type (`crates/server/src/metadata/api/
     handlers.rs` stub arm);
  2. it scans the frontend crates for roots that are actually called by the port's own UI, which is
     the subset where a wrong default is user-visible;
  3. it asks the port and the reference for each of those roots, read-only, in both a bare and a
     `__typename`-selected document, and records whether the port's answer is its declared default.

Subscriptions are skipped over POST because metadata/api.rs answers them on the SSE leg, and roots
whose declared kind is Mutation are sent as mutations but only with empty arguments, so no resolver
can persist anything.

Usage:
  python3 rust/parity/core-workflows/probe-stub-roots-2026-12-03.py <out.json> \
      <label> <token-file> <origin> [<label> <token-file> <origin> ...]
"""

import json
import os
import re
import sys
import urllib.error
import urllib.request

RUST_ROOT = os.path.join(
    os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))),
    "crates",
    "server",
    "src",
)
FRONT_ROOTS = ["crates/front-app/src", "crates/front-ui/src", "crates/front-core/src"]
SCALAR_DEFAULTS = {
    "Boolean": "false",
    "Int": "0",
    "Float": "0",
    "String": '""',
    "ID": '""',
    "UUID": '""',
    "DateTime": '""',
    "Timestamp": '""',
    "TSVector": '""',
}


def parse_stub_roots():
    lines = open(os.path.join(RUST_ROOT, "metadata", "api", "service.rs")).read().split("\n")
    start = next(i for i, line in enumerate(lines) if line.startswith("pub const STUB_ROOTS"))
    body = "\n".join(lines[start:])
    body = body[: body.index("\n];")]
    rows = []
    for match in re.finditer(
        r'StubRoot \{\s*name: "([^"]+)",\s*kind: StubRootKind::(\w+),\s*return_type: "([^"]+)",',
        body,
    ):
        rows.append(
            {
                "name": match.group(1),
                "kind": match.group(2),
                "returnType": match.group(3),
                "line": start + body[: match.start()].count("\n") + 1,
            }
        )
    return rows


def declared_default(return_type):
    if return_type.startswith("["):
        return []
    nullable = not return_type.endswith("!")
    named = return_type.rstrip("!")
    if nullable:
        return None
    if named in SCALAR_DEFAULTS:
        return json.loads(SCALAR_DEFAULTS[named])
    return {"__typename": named}


def frontend_references(names):
    workspace = os.path.dirname(os.path.dirname(os.path.dirname(RUST_ROOT)))
    blob = []
    for rel in FRONT_ROOTS:
        root = os.path.join(workspace, rel)
        if not os.path.isdir(root):
            raise SystemExit("missing frontend source root: " + root)
        for dirpath, _, files in os.walk(root):
            for fname in files:
                if fname.endswith(".rs"):
                    blob.append(open(os.path.join(dirpath, fname), errors="replace").read())
    text = "\n".join(blob)
    counts = {}
    for name in names:
        pattern = "[\\s\"({:]" + re.escape(name) + "[\\s\")\\},:]"
        hits = len(re.findall(pattern, text))
        if hits:
            counts[name] = hits
    return counts


def request_target(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        port = host.split(":", 1)[1] if ":" in host else "80"
        return "http://127.0.0.1:" + port, host
    return origin, None


def post(url, token, host, document):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        url, data=json.dumps({"query": document}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            raw = response.read(4096).decode("utf8", "replace")
    except urllib.error.HTTPError as error:
        raw = error.read(4096).decode("utf8", "replace")
    except Exception as error:
        return 0, {"_transport": str(error)[:200]}
    try:
        return 200 if raw.startswith("{") else 0, json.loads(raw)
    except Exception:
        return 0, {"_non_json": raw[:200]}


def documents(row):
    name = row["name"]
    kind = "query" if row["kind"] == "Query" else "mutation"
    return [
        ("bare", "%s { %s }" % (kind, name)),
        ("typed", "%s { %s { __typename } }" % (kind, name)),
    ]


def main():
    out_path = sys.argv[1]
    argv = sys.argv[2:]
    rows = parse_stub_roots()
    refs = frontend_references([row["name"] for row in rows])
    interesting = [row for row in rows if row["name"] in refs]
    print("stub rows=%d frontend-referenced=%d" % (len(rows), len(interesting)))

    sides = []
    for index in range(0, len(argv), 3):
        label, token_file, origin = argv[index : index + 3]
        token = json.load(open(token_file))["token"]
        base, host = request_target(origin)
        cases = {}
        for row in interesting:
            if row["kind"] == "Subscription":
                cases[row["name"]] = {"skipped": "subscription leg is served outside dispatch"}
                continue
            if row["kind"] == "Mutation" and label.startswith("reference"):
                cases[row["name"]] = {"skipped": "read-only reference, mutation not sent"}
                continue
            probes = {}
            for probe_label, document in documents(row):
                status, body = post(base + "/metadata", token, host, document)
                node = (body.get("data") or {}).get(row["name"]) if isinstance(body.get("data"), dict) else None
                probes[probe_label] = {
                    "document": document,
                    "http": status,
                    "body": body,
                    "answeredDeclaredDefault": node == declared_default(row["returnType"]),
                }
            cases[row["name"]] = probes
        sides.append({"label": label, "origin": origin, "cases": cases})

    report = {
        "stubRows": len(rows),
        "frontendReferenced": len(interesting),
        "declaredDefaults": {
            row["name"]: {"kind": row["kind"], "returnType": row["returnType"],
                          "default": declared_default(row["returnType"]), "refs": refs[row["name"]]}
            for row in interesting
        },
        "sides": sides,
    }
    with open(out_path, "w") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)

    for row in interesting:
        line = "%-40s %-11s default=%-26s" % (
            row["name"],
            row["kind"],
            json.dumps(declared_default(row["returnType"]))[:26],
        )
        for side in sides:
            case = side["cases"][row["name"]]
            if "skipped" in case:
                line += " | %s=skip" % side["label"]
                continue
            typed = case["typed"]
            line += " | %s=%s%s" % (
                side["label"],
                "default" if typed["answeredDeclaredDefault"] else "other",
                "" if not typed["body"].get("errors") else "/" + str(
                    (typed["body"]["errors"][0].get("extensions") or {}).get("code")
                ),
            )
        print(line)


if __name__ == "__main__":
    main()
