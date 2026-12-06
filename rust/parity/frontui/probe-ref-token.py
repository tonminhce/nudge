#!/usr/bin/env python3
"""Probe whether the reference token in a creds file still answers a row-returning read.

Prints only a verdict (no token, no credential text). Used before any instrument that would
write a reference-side artifact, because an expired token still exits 0 and yields matches=0.
"""
import json
import sys
import urllib.request

path = sys.argv[1] if len(sys.argv) > 1 else "/tmp/ref-token-creds.json"
d = json.load(open(path))
origin = d["origin"].rstrip("/")
tok = d["token"]

# Python's resolver on macOS does not answer the reference's `ws-<id>.localhost` host, so the request goes
# to the loopback address the docker port is published on while the vhost is carried in the Host header.
# Passing the origin's scheme+workspace host through verbatim only ever produced URLError.
from urllib.parse import urlsplit  # noqa: E402

parts = urlsplit(origin)
host_header = parts.netloc
base = "%s://127.0.0.1:%s" % (parts.scheme, parts.port or "80")


def probe(label, path, body=None):
    req = urllib.request.Request(base + path, method="POST" if body else "GET")
    req.add_header("Authorization", "Bearer " + tok)
    req.add_header("Host", host_header)
    if body:
        req.add_header("Content-Type", "application/json")
    data = body.encode() if body else None
    try:
        with urllib.request.urlopen(req, data, timeout=20) as r:
            raw = r.read().decode("utf-8", "replace")
    except Exception as exc:  # noqa: BLE001
        print("REFPROBE|%s|ERR=%s" % (label, type(exc).__name__))
        return
    err = "UNAUTHENTICATED" in raw or "Token has expired" in raw or '"errors"' in raw
    print("REFPROBE|%s|status=%s|auth_error_fragment=%s|bytes=%d" % (label, r.status, err, len(raw)))


# GraphQL: one row of the reference's own people object, count only.
q = json.dumps({"query": "query { people(limit: 1, offset: 0) { id } }"})
probe("graphql:people", "/graphql", q)
probe("rest:people", "/rest/v1/people?limit=1")
print("REFPROBE|done|token_len=%d" % len(tok))
