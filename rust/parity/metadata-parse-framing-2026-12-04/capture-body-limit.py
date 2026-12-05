"""What does each side answer for a body over the read limit, and for a body that is not readable JSON at all?

`graphql_endpoint` caps the read at 1 MiB (`metadata/api.rs:74`, used at `:385`) and answers **200** with
`Request body was too large or could not be read.` The reference's metadata plane is an express
body-parser with its own limit, so the status and the frame shape are both open questions. Sent on both
planes, both sides, with a valid document inside the oversized payload so a side that ignores the limit
answers data instead of a refusal.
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

PAD = "x" * (1024 * 1024)
BIG_JSON = ('{"query":"query{ __typename }","variables":{"pad":"%s"}}' % PAD).encode()
BIG_FORM = ("query=" + urllib.parse.quote("query{ __typename }") + "&pad=" + PAD).encode()
TRUNC = '{"query":"query{ __typename }","var' .encode()
BINARY = b"\x00\x01\x02\xff"

LEGS = (
    ("big-json-2m", "application/json", BIG_JSON),
    ("big-form-2m", "application/x-www-form-urlencoded", BIG_FORM),
    ("big-nomedia-2m", None, BIG_JSON),
    ("truncated-json", "application/json", TRUNC),
    ("binary-body", "application/json", BINARY),
)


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
        with urllib.request.urlopen(req, timeout=90) as resp:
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
                if k.lower() in ("content-type", "content-length", "allow", "connection")
            }
            print(
                "LIMIT %s %s %s http=%s %s bytes=%d body=%s"
                % (name, label, path, status, kept, len(body), body[:220].replace("\n", " "))
            )
