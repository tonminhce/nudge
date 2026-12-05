#!/usr/bin/env python3
"""Read-only sweep: on the reference's core plane, what decides a non-standard verb's answer?

Pass 1 and pass 2 run the same legs in opposite order, so a result that depends on ordering or
on a warm cache shows up as a disagreement instead of being pinned as a contract. Every body is
a pure query or a shape that cannot execute, so nothing persists.
"""

import json
import time
import urllib.error
import urllib.parse
import urllib.request

REF_CREDS = "/tmp/nudge-ref-creds.json"
MY_TOKEN = "/tmp/ci-ref-token.json"
OUT = "/tmp/ci-method-sweep.json"

GOOD = "query{ people { totalCount } }"
LEGS = [
    ("json-good", "application/json", json.dumps({"query": GOOD})),
    ("json-empty-object", "application/json", "{}"),
    ("json-empty-query", "application/json", json.dumps({"query": ""})),
    ("json-space-query", "application/json", json.dumps({"query": "   "})),
    ("json-short-query", "application/json", json.dumps({"query": "query{ __typename }"})),
    ("json-operation-only", "application/json", json.dumps({"operationName": "x"})),
    ("json-array", "application/json", "[]"),
    ("json-unknown-key", "application/json", json.dumps({"zzz": 1})),
    ("json-bad", "application/json", "{\"query\":"),
    ("graphql-media", "application/graphql", GOOD),
    ("form-body", "application/x-www-form-urlencoded", "query=" + urllib.parse.quote(GOOD)),
    ("no-body", "application/json", ""),
]
METHODS = ("PUT", "PATCH", "DELETE", "POST", "GET")


def loopback(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        tail = host.split(".localhost", 1)[1]
    elif host.startswith("localhost:"):
        tail = host[len("localhost"):]
    else:
        return origin, None
    return "http://127.0.0.1" + tail, host


def call(base, host, path, method, token, body, ctype):
    headers = {"Host": host, "Authorization": "Bearer " + token, "Content-Type": ctype}
    req = urllib.request.Request(base + path, data=body.encode(), headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, dict(resp.headers), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, dict(err.headers), err.read().decode("utf-8", "replace")
    except Exception as exc:
        return 0, {}, "%s: %s" % (type(exc).__name__, exc)


creds = json.load(open(REF_CREDS))
token = json.load(open(MY_TOKEN))["token"]
base, host = loopback(creds["origin"])
result = {"capturedAt": int(time.time()), "target": base, "passes": {}}

for pass_no, ordered in ((1, LEGS), (2, list(reversed(LEGS)))):
    rows = {}
    for method in METHODS:
        for name, ctype, body in ordered:
            key = "%s/%s" % (method, name)
            status, headers, raw = call(base, host, "/graphql", method, token, body, ctype)
            rows[key] = {
                "status": status,
                "bytes": len(raw.encode()),
                "ct": headers.get("Content-Type") or headers.get("content-type"),
                "allow": headers.get("Allow") or headers.get("allow"),
                "te": headers.get("Transfer-Encoding") or headers.get("transfer-encoding"),
                "cl": headers.get("Content-Length") or headers.get("content-length"),
                "body": " ".join(raw.split())[:120],
            }
    result["passes"]["pass%d" % pass_no] = rows
    print("== pass %d ==" % pass_no)
    for method in METHODS:
        line = "  %-6s" % method
        for name, _, _ in ordered:
            r = rows["%s/%s" % (method, name)]
            line += " %s=%s/%s" % (name.replace("json-", "").replace("-body", "nb"), r["status"], r["bytes"])
        print(line)

diffs = [k for k in result["passes"]["pass1"] if result["passes"]["pass1"][k] != result["passes"]["pass2"][k]]
result["passDisagreements"] = diffs
print("pass1 vs pass2 disagreements: %s" % (diffs or "none"))
json.dump(result, open(OUT, "w"), indent=1)
print("wrote %s" % OUT)
