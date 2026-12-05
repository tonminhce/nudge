"""Where is the reference's request-size limit, and what does it answer past it?

`metadata/api.rs:74` caps the read at 1 MiB and `:385`-`:395` answers **200** with
`Request body was too large or could not be read.` The reference executed a 2 MB JSON body as data
(`legs-body-limit.txt`, leg `big-json-2m`), so both the size and the status are wrong on the port side.
Each leg carries a valid document, so a side that accepts the size answers `{"data":{"__typename"}}`
rather than a refusal, and the refusal shape past the limit is captured verbatim.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

SIZES_MB = (2, 4, 5, 8, 10, 16)


def probe(path, raw):
    headers = {
        "Content-Type": "application/json",
        "Origin": REF,
        "Host": REF_HOST,
        "Authorization": "Bearer " + REF_TOKEN["token"],
    }
    req = urllib.request.Request(REF + path, data=raw, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=120) as resp:
            return resp.status, list(resp.headers.items()), resp.read(400).decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, list(err.headers.items()), err.read(400).decode("utf-8", "replace")


for mb in SIZES_MB:
    pad = "x" * (mb * 1024 * 1024)
    raw = ('{"query":"query{ __typename }","variables":{"pad":"%s"}}' % pad).encode()
    for path in ("/metadata", "/graphql"):
        status, pairs, body = probe(path, raw)
        kept = {k.lower(): v for k, v in pairs if k.lower() in ("content-type", "content-length")}
        print(
            "SIZE %dMB %s sent=%d http=%s %s body=%s"
            % (mb, path, len(raw), status, kept, body[:190].replace("\n", " "))
        )
