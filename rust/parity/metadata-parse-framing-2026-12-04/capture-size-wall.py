"""Bisect the reference's request-size wall and capture the 413 headers.

Between 16 MB (data) and 32 MB (413 `Request body too large`, code `REQUEST_ENTITY_TOO_LARGE`) the
reference must declare a concrete limit, and the port's `MAX_BODY_BYTES` has to land on the right side
of it. Metadata plane only after the first steps showed both planes moving together.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
HOST = urllib.parse.urlsplit(TOKEN["origin"]).netloc

MB = 1024 * 1024
SIZES = (16 * MB + 1, 18 * MB, 20 * MB, 24 * MB, 25 * MB, 26 * MB, 30 * MB, 31 * MB)


def probe(path, raw):
    req = urllib.request.Request(
        REF + path,
        data=raw,
        headers={
            "Content-Type": "application/json",
            "Origin": REF,
            "Host": HOST,
            "Authorization": "Bearer " + TOKEN["token"],
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=240) as resp:
            return resp.status, list(resp.headers.items()), resp.read(300).decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read(300).decode("utf-8", "replace")


last_ok = None
for want in SIZES:
    pad = "x" * max(0, want - 46)
    raw = ('{"query":"query{ __typename }","variables":{"pad":"%s"}}' % pad).encode()
    status, pairs, body = probe("/metadata", raw)
    kept = {k.lower(): v for k, v in pairs if k.lower() in ("content-type", "content-length", "allow")}
    print("WALL sent=%d http=%s %s body=%s" % (len(raw), status, kept, body[:120].replace("\n", " ")))
    if status == 200:
        last_ok = len(raw)
print("WALL last_accepted_bytes=%s" % last_ok)
