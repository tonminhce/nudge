#!/usr/bin/env python3
"""Read-only: which documents does the reference's core plane hand to the engine, and what does
each non-standard verb do to them?

The suspected rule is that the record engine ignores the HTTP method while the framework handler
refuses anything but GET/POST. These legs carry that prediction: every document here is either a
pure read or refused-by-construction (missing required arguments), so nothing can persist. The
metadata plane is included as the control that the guard there is unconditional.
"""

import json
import time
import urllib.error
import urllib.request

REF_CREDS = "/tmp/nudge-ref-creds.json"
MY_TOKEN = "/tmp/ci-ref-token.json"
OUT = "/tmp/ci-core-engine-split.json"

DOCS = [
    ("record-root", "query{ people { totalCount } }"),
    ("record-root-other", "query{ companies { totalCount } }"),
    ("record-root-args", "query{ people(first:1){ totalCount } }"),
    ("typename-only", "query{ __typename }"),
    ("unknown-root", "query{ zzzUnknownRoot { id } }"),
    ("record-plus-typename", "query{ __typename people { totalCount } }"),
    ("typename-then-record", "query{ people { totalCount } __typename }"),
    ("record-bad-arg-type", 'query{ people(first:"x"){ totalCount } }'),
    ("record-missing-arg", "query{ findManyCompanies { id } }"),
    ("mutation-missing-args", "mutation{ destroyPerson }"),
    ("metadata-root-on-core", "query{ objects(paging:{first:1}){ edges{ node{ id } } } }"),
    ("introspection-on-core", "query{ __schema { queryType { name } } }"),
]
PLANES = (("core", "/graphql"), ("metadata", "/metadata"))
VERBS = ("POST", "PUT", "PATCH", "DELETE")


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


def writer(headers, raw):
    """Which of the reference's two JSON writers answered: engine/raw or framework/charset."""
    ct = headers.get("Content-Type") or headers.get("content-type") or ""
    return "engine" if ct == "application/json" else ("framework" if "charset=utf-8" in ct else ct or "none")


creds = json.load(open(REF_CREDS))
token = json.load(open(MY_TOKEN))["token"]
base, host = loopback(creds["origin"])
capture = {"capturedAt": int(time.time()), "target": base, "legs": {}}

for plane, path in PLANES:
    print("== %s %s ==" % (plane, path))
    for name, doc in DOCS:
        body = json.dumps({"query": doc}).encode()
        row = {}
        for verb in VERBS:
            status, headers, raw = call(base, host, path, verb, token, json.dumps({"query": doc}))
            row[verb] = {"status": status, "bytes": len(raw.encode()), "writer": writer(headers, raw),
                         "allow": headers.get("Allow") or headers.get("allow"),
                         "body": " ".join(raw.split())[:110]}
        capture["legs"]["%s/%s" % (plane, name)] = {"doc": doc, "sentLen": len(body), "verbs": row}
        line = "  %-22s" % name
        for verb in VERBS:
            r = row[verb]
            line += " %s=%s/%s/%s" % (verb[:2], r["status"], r["bytes"], r["writer"][:4])
        print(line)
        if plane == "core":
            print("      POST body: %s" % row["POST"]["body"][:96])

json.dump(capture, open(OUT, "w"), indent=1)
print("wrote %s" % OUT)
