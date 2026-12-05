"""Which parameter the reference names first, and the word for a body carrying two bad ones.

The port walks `variables` then `extensions`, which is only right if the reference does. This is the
one ordering claim in the framing gate that a byte-for-byte body comparison cannot derive from the
other legs.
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
    ("both-parameters-strings", b'{"query":"query{ __typename }","variables":"v","extensions":"e"}'),
    ("extensions-before-variables", b'{"extensions":"e","query":"query{ __typename }","variables":"v"}'),
    ("variables-array-extensions-string", b'{"query":"query{ __typename }","variables":[1],"extensions":"e"}'),
    ("variables-object-extensions-number", b'{"query":"query{ __typename }","variables":{},"extensions":7}'),
]


def probe(base, token, host, raw):
    headers = {
        "Origin": base,
        "Content-Type": "application/json",
        "Authorization": "Bearer " + token,
    }
    if host:
        headers["Host"] = host
    req = urllib.request.Request(base + "/metadata", data=raw, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, list(resp.headers.items()), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read().decode("utf-8", "replace")


for name, raw in LEGS:
    for label, base, token, host in (
        ("ref ", REF, REF_TOKEN["token"], REF_HOST),
        ("port", PORT, PORT_TOKEN, None),
    ):
        status, pairs, body = probe(base, token, host, raw)
        kept = {k.lower(): v for k, v in pairs if k.lower() in ("allow",)}
        print("ORDER %s %s http=%s %s body=%s" % (name, label, status, kept, body[:200]))
