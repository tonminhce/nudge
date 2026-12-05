"""The three shapes the framing row turns on, captured side by side, plus the same shapes on the core plane.

The question is which layer of the reference produces its 400: the body parser (before the document
exists), the handler's parameter guard (after the document string is read), or the document parser.
Every document here is `__typename` or an unnamed pair of `__typename` operations, so no leg can
write a row on the read-only reference.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = "http://127.0.0.1:3095"
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
PORT_TOKEN = json.load(open("/tmp/mc-ae-port-token.json"))["token"]
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

LEGS = [
    ("empty-body", "application/json", b""),
    ("empty-string-body", "application/json", b'""'),
    ("object-without-query", "application/json", b"{}"),
    ("object-without-query-no-media", None, b"{}"),
    ("single-anonymous-operation", "application/json", b'{"query":"query{ __typename }"}'),
    ("two-operations-no-name", "application/json", b'{"query":"query A{ __typename } query B{ __typename }"}'),
    ("two-operations-named", "application/json", b'{"query":"query A{ __typename } query B{ __typename }","operationName":"A"}'),
]


def probe(base, path, media, raw, token, host):
    headers = {"Origin": base, "Authorization": "Bearer " + token}
    if media:
        headers["Content-Type"] = media
    if host:
        headers["Host"] = host
    req = urllib.request.Request(base + path, data=raw, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, list(resp.headers.items()), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read().decode("utf-8", "replace")


for path in ("/metadata", "/graphql"):
    for name, media, raw in LEGS:
        for label, base, token, host in (
            ("ref ", REF, REF_TOKEN["token"], REF_HOST),
            ("port", PORT, PORT_TOKEN, None),
        ):
            status, pairs, body = probe(base, path, media, raw, token, host)
            kept = {
                k.lower(): v
                for k, v in pairs
                if k.lower() in ("content-length", "allow")
            }
            print("SHAPE %s %s %s http=%s %s body=%s" % (name, label, path, status, kept, body[:180]))
