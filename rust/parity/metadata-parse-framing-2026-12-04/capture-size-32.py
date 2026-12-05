"""Two more size steps on the reference before the port's cap is changed.

`capture-size-limit.py` shows 2/4/5/8/10/16 MB accepted as data on both planes. This finds whether there
is a visible wall at all, because a parity change to `MAX_BODY_BYTES` has to say which side of the wall
it lands on.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
HOST = urllib.parse.urlsplit(TOKEN["origin"]).netloc

for mb in (32, 64):
    raw = ('{"query":"query{ __typename }","variables":{"pad":"%s"}}' % ("x" * (mb * 1024 * 1024))).encode()
    for path in ("/metadata", "/graphql"):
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
                status, body = resp.status, resp.read(300).decode("utf-8", "replace")
        except urllib.error.HTTPError as err:
            status, body = err.code, err.read(300).decode("utf-8", "replace")
        print("SIZE %dMB %s sent=%d http=%s body=%s" % (mb, path, len(raw), status, body[:180].replace("\n", " ")))
