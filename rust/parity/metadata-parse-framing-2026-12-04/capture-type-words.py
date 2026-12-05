"""The type words the reference prints, measured shape by shape.

The port borrows JavaScript's `typeof` for the body of the message, which is wrong for an array and
untested for an object. This file measures the exact word for each non-string `query` value and the
exact answer for a single empty form field, so the pin can assert the captured text instead of a
guessed one.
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
FORM = "application/x-www-form-urlencoded"

LEGS = [
    ("json-object-query", "application/json", b'{"query":{"a":1}}'),
    ("json-array-query", "application/json", b'{"query":[]}'),
    ("json-bool-query", "application/json", b'{"query":true}'),
    ("json-object-variables", "application/json", b'{"query":"query{ __typename }","variables":{"a":1}}'),
    ("single-empty-form-query", FORM, b"query="),
    ("only-variables-form", FORM, b"variables=%7B%7D"),
    ("repeated-form-query", FORM, b"query=query%7B__typename%7D&query=query%7B__typename%7D"),
    ("repeated-form-operation", FORM, b"query=query%7B__typename%7D&operationName=a&operationName=b"),
    ("form-array-variable", FORM, b"query=query%7B__typename%7D&variables%5B%5D=a"),
    ("json-number-operation-name", "application/json", b'{"query":"query{ __typename }","operationName":1}'),
]


def probe(base, token, host, media, raw):
    headers = {"Origin": base, "Content-Type": media, "Authorization": "Bearer " + token}
    if host:
        headers["Host"] = host
    req = urllib.request.Request(base + "/metadata", data=raw, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40) as resp:
            return resp.status, list(resp.headers.items()), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read().decode("utf-8", "replace")


for name, media, raw in LEGS:
    for label, base, token, host in (
        ("ref ", REF, REF_TOKEN["token"], REF_HOST),
        ("port", PORT, PORT_TOKEN, None),
    ):
        status, pairs, body = probe(base, token, host, media, raw)
        kept = {
            k.lower(): v
            for k, v in pairs
            if k.lower() in ("content-type", "content-length", "allow")
        }
        print("WORD %s %s http=%s %s body=%s" % (name, label, status, kept, body[:200]))
