#!/usr/bin/env python3
"""Read-only HTTP method matrix for the live reference's two GraphQL planes.

Every leg carries a pure query document (query{ people { totalCount } }), so no method
that the reference accepts can persist anything. Writes the capture to
/tmp/ci-method-matrix.json for promotion into rust/parity/core/.

    python3 /tmp/ci-method-matrix.py
"""

import json
import time
import urllib.error
import urllib.request

REF_CREDS = "/tmp/nudge-ref-creds.json"
MY_TOKEN = "/tmp/ci-ref-token.json"
OUT = "/tmp/ci-method-matrix.json"

DOC = "query{ people { totalCount } }"
METHODS = ("GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS")
PLANES = (("metadata", "/metadata"), ("core", "/graphql"))


def loopback(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        tail = host.split(".localhost", 1)[1]
    elif host.startswith("localhost:"):
        tail = host[len("localhost"):]
    else:
        return origin, None
    return "http://127.0.0.1" + tail, host


def call(base, host, path, method, token, body=None, extra=None):
    headers = {"Host": host}
    if token:
        headers["Authorization"] = "Bearer " + token
    if body is not None:
        headers["Content-Type"] = "application/json"
    for key, value in (extra or {}).items():
        headers[key] = value
    req = urllib.request.Request(base + path, data=(body.encode() if body is not None else None),
                                 headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read().decode("utf-8", "replace")
            return resp.status, dict(resp.headers), raw
    except urllib.error.HTTPError as err:
        return err.code, dict(err.headers), err.read().decode("utf-8", "replace")
    except Exception as exc:
        return 0, {}, "%s: %s" % (type(exc).__name__, exc)


def scrub(raw):
    return " ".join(raw.split())[:180]


creds = json.load(open(REF_CREDS))
token = json.load(open(MY_TOKEN))["token"]
base, host = loopback(creds["origin"])
capture = {"capturedAt": int(time.time()), "target": base, "document": DOC, "legs": {}}

for plane, path in PLANES:
    for method in METHODS:
        body = None if method in ("GET", "HEAD", "OPTIONS") else json.dumps({"query": DOC})
        extra = {"Origin": creds["origin"].split("://", 1)[1],
                 "Access-Control-Request-Method": "POST"} if method == "OPTIONS" else None
        status, headers, raw = call(base, host, path, method, token, body, extra)
        name = "%s %s" % (plane, method)
        capture["legs"][name] = {
            "status": status,
            "contentType": headers.get("Content-Type") or headers.get("content-type"),
            "contentLength": headers.get("Content-Length") or headers.get("content-length"),
            "transferEncoding": headers.get("Transfer-Encoding") or headers.get("transfer-encoding"),
            "allow": headers.get("Allow") or headers.get("allow"),
            "bytes": len(raw.encode()),
            "body": scrub(raw),
        }
        leg = capture["legs"][name]
        print("%-16s http=%-4s bytes=%-5s ct=%-32s allow=%-12s body=%s" % (
            name, status, leg["bytes"], leg["contentType"], leg["allow"], leg["body"][:80]))

json.dump(capture, open(OUT, "w"), indent=1)
print("wrote %s" % OUT)
