#!/usr/bin/env python3
"""Read-only discriminator: is the reference core plane's non-standard-verb answer decided by
body size or by the operation the body carries?

Every query is a pure read; the padded variants change only whitespace, which GraphQL ignores, so
a size threshold and a content rule make opposite predictions on legs 5 and 6.
"""

import json
import time
import urllib.error
import urllib.parse
import urllib.request

REF_CREDS = "/tmp/nudge-ref-creds.json"
MY_TOKEN = "/tmp/ci-ref-token.json"
OUT = "/tmp/ci-method-threshold.json"


def loopback(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        tail = host.split(".localhost", 1)[1]
    elif host.startswith("localhost:"):
        tail = host[len("localhost"):]
    else:
        return origin, None
    return "http://127.0.0.1" + tail, host


def call(base, host, path, method, token, body, ctype="application/json"):
    headers = {"Host": host, "Authorization": "Bearer " + token, "Content-Type": ctype}
    req = urllib.request.Request(base + path, data=body.encode(), headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return resp.status, dict(resp.headers), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, dict(err.headers), err.read().decode("utf-8", "replace")
    except Exception as exc:
        return 0, {}, "%s: %s" % (type(exc).__name__, exc)


typename = "query{ __typename }"
people = "query{ people { totalCount } }"
roles = "query{ roles { __typename } }"

LEGS = [
    # same operation, whitespace only grows the body: content rule says all 200, size rule flips at N
    ("typename-plain", json.dumps({"query": typename})),
    ("typename-pad40", json.dumps({"query": "query{  __typename  %s }" % (" " * 12)})),
    ("typename-pad60", json.dumps({"query": "query{  __typename  %s }" % (" " * 40)})),
    ("typename-pad120", json.dumps({"query": "query{  __typename  %s }" % (" " * 100)})),
    # the known-executing body, compressed below the suspected threshold
    ("people-tight", json.dumps({"query": "query{people{totalCount}}"})),
    ("people-plain", json.dumps({"query": people})),
    ("roles-plain", json.dumps({"query": roles})),
    # multipart-free form bodies at two sizes, same operation
    ("form-people", "query=" + urllib.parse.quote(people)),
    ("form-typename", "query=" + urllib.parse.quote(typename)),
    ("form-typename-padded", "query=" + urllib.parse.quote("query{ __typename %s }" % (" " * 60))),
]

creds = json.load(open(REF_CREDS))
token = json.load(open(MY_TOKEN))["token"]
base, host = loopback(creds["origin"])
capture = {"capturedAt": int(time.time()), "target": base, "legs": {}}

print("%-24s %-6s %-5s %s" % ("leg", "verb", "http", "bytes/body"))
for name, body in LEGS:
    row = {}
    for method in ("PUT", "POST"):
        status, headers, raw = call(base, host, "/graphql", method, token, body)
        row[method] = {"status": status, "bytes": len(raw.encode()), "len": len(body.encode()),
                       "ct": headers.get("Content-Type") or headers.get("content-type"),
                       "allow": headers.get("Allow") or headers.get("allow"),
                       "te": headers.get("Transfer-Encoding") or headers.get("transfer-encoding"),
                       "body": " ".join(raw.split())[:90]}
        print("%-24s %-6s %-5s body=%-4d resp=%-5d ct=%-30s allow=%-11s %s" % (
            name, method, status, len(body.encode()), row[method]["bytes"], row[method]["ct"],
            row[method]["allow"], row[method]["body"][:52]))
    capture["legs"][name] = {"sentLen": len(body.encode()), "responses": row}

json.dump(capture, open(OUT, "w"), indent=1)
print("wrote %s" % OUT)
