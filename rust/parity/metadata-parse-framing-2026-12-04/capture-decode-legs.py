"""The four decode legs the framing pin asserts, measured on both sides before they are pinned.

Each leg names one mechanism in the port's payload path: the media type is compared after the
parameters are dropped and the text is lower-cased, a form value is percent-decoded with `+` read as
a space, and `variables`/`extensions` are type-checked as the strings a form or a JSON body carries.
Every document here is `__typename`, so nothing on the reference can write a row.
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
    ("media-upper-with-params", "application/JSON; CHARSET=UTF-8", b'{"query":"query{ __typename }"}'),
    ("media-json-with-params", "application/json;charset=utf-8", b'{"query":"query{ __typename }"}'),
    ("form-plus-as-space", "application/x-www-form-urlencoded", b"query=query+{+__typename+}"),
    ("form-percent-encoded", "application/x-www-form-urlencoded", b"query=query%7B__typename%7D"),
    ("form-empty-extensions", "application/x-www-form-urlencoded", b"query=query%7B__typename%7D&extensions="),
    ("form-string-extensions", "application/x-www-form-urlencoded", b"query=query%7B__typename%7D&extensions=x"),
    ("json-string-extensions", "application/json", b'{"query":"query{ __typename }","extensions":"x"}'),
    ("json-string-operation-name", "application/json", b'{"query":"query{ __typename }","operationName":"x"}'),
    ("json-array-variables", "application/json", b'{"query":"query{ __typename }","variables":[]}'),
]


def probe(base, path, media, raw, token, host):
    headers = {"Origin": base}
    if token:
        headers["Authorization"] = "Bearer " + token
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


for name, media, raw in LEGS:
    for label, base, token, host in (
        ("ref ", REF, REF_TOKEN["token"], REF_HOST),
        ("port", PORT, PORT_TOKEN, None),
    ):
        status, pairs, body = probe(base, "/metadata", media, raw, token, host)
        kept = {
            k.lower(): v
            for k, v in pairs
            if k.lower() in ("content-type", "content-length", "allow")
        }
        print("DECODE %s %s http=%s %s body=%s" % (name, label, status, kept, body[:200]))
