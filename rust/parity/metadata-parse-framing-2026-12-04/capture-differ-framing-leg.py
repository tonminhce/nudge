"""Reproduce the ledger's framing leg byte-for-byte and print both full answers.

`rust/tools/api-surface-diff.py` sends the framing probe with only two headers (`Origin` and
`Authorization`) and `b"{}"` as the body for every non-GET method, which makes urllib attach
`Content-Type: application/x-www-form-urlencoded`. That is a different request from the one
`rust/parity/framing-311-2026-12-04` captured, where the body was sent as JSON - and the reference
answers the two with different bodies (195 bytes against a JSON content-type, 111 bytes against the
form-urlencoded one). The row is scored against the second shape, so this file measures exactly that
one on both sides and prints the whole body plus every header name.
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


def probe(base, method, path, raw, token, host):
    headers = {"Origin": base}
    if token:
        headers["Authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    req = urllib.request.Request(base + path, data=raw, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, list(resp.headers.items()), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read().decode("utf-8", "replace")


for path in ("/metadata", "/graphql"):
    for label, base, token, host in (
        ("ref ", REF, REF_TOKEN["token"], REF_HOST),
        ("port", PORT, PORT_TOKEN, None),
    ):
        status, pairs, body = probe(base, "POST", path, b"{}", token, host)
        sent = json.dumps({k: v for k, v in pairs})
        print("FRAMING %s POST %s http=%s bytes=%d" % (label, path, status, len(body.encode())))
        print("   headers=%s" % sent)
        print("   body=%s" % body)
