"""Pin the exact byte count of the reference's request-size wall.

Last run: 20,971,528 accepted, 25,165,832 refused with 413 `Request body too large` /
`REQUEST_ENTITY_TOO_LARGE` (98-byte body). This builds each body to an exact byte length so the winning
constant can be quoted in bytes rather than in MiB, and tests the round decimal values a framework would
plausibly configure (10/16/20/24/25/26 MB decimal and 21/22/23 MiB binary).
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
HOST = urllib.parse.urlsplit(TOKEN["origin"]).netloc

HEAD = '{"query":"query{ __typename }","variables":{"pad":"'
TAIL = '"}}'
TARGETS = (21 * 1024 * 1024, 22 * 1024 * 1024, 23 * 1024 * 1024, 24_000_000, 25_000_000, 26_000_000)


def body_of(total):
    pad = total - len(HEAD) - len(TAIL)
    raw = (HEAD + "x" * pad + TAIL).encode()
    assert len(raw) == total, (len(raw), total)
    return raw


def probe(raw):
    req = urllib.request.Request(
        REF + "/metadata",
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
            return resp.status, resp.read(200).decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read(200).decode("utf-8", "replace")


for total in TARGETS:
    status, body = probe(body_of(total))
    print("WALL bytes=%d http=%s body=%s" % (total, status, body[:100].replace("\n", " ")))
