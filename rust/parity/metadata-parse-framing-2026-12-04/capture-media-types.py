"""Media-type legs for `POST /metadata`: which types does the reference parse, and what does it answer?

The framing fix has to decide what the metadata plane does with a body whose media type is not JSON.
The ledger's residual capture already measured `text/plain` -> 415 with an empty streamed frame. The
one type that would make an over-eager 415 branch wrong is `application/graphql`, which the core
plane accepts, so this file measures it on both planes and both sides with a real document.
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

LEG_TYPES = [
    ("graphql-media", "application/graphql", b"query{ __typename }"),
    ("text-plain", "text/plain", b'{"query":"query{ __typename }"}'),
    ("json-charset", "application/json; charset=utf-8", b'{"query":"query{ __typename }"}'),
    ("no-media-post", None, b'{"query":"query{ __typename }"}'),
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
            pairs = list(resp.headers.items())
            return resp.status, pairs, resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read().decode("utf-8", "replace")


for path in ("/metadata", "/graphql"):
    for name, media, raw in LEG_TYPES:
        for label, base, token, host in (
            ("ref ", REF, REF_TOKEN["token"], REF_HOST),
            ("port", PORT, PORT_TOKEN, None),
        ):
            status, pairs, body = probe(base, path, media, raw, token, host)
            kept = {k.lower(): v for k, v in pairs if k.lower() in ("content-type", "content-length", "allow")}
            print("MEDIA %s %s %s http=%s %s body=%s" % (name, label, path, status, kept, body[:150]))
