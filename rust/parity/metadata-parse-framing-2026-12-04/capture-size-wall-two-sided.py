"""Measure the request-size wall on both sides at exact byte lengths.

The reference refuses one byte past 25,000,000 with 413 `Request body too large` /
`REQUEST_ENTITY_TOO_LARGE` (98 bytes, no `allow`), on both planes. The port used to cap at 1 MiB and
answer 200 with a validation frame. This drives the same bodies at the lengths that separate those two
answers - the old cap, axum's 2 MiB default limit, and the reference wall plus/minus one byte - and
stamps the record count before and after so the accepted legs are provably read-only.

Reference side needs a signed workspace Host; the port side answers before authentication, so no token.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = os.environ.get("MC_PORT_ORIGIN", "http://127.0.0.1:3097")
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

HEAD = '{"query":"query{ __typename }","variables":{"pad":"'
TAIL = '"}}'
TARGETS = (
    1024 * 1024 + 1,
    2 * 1024 * 1024,
    2 * 1024 * 1024 + 1,
    24_000_000,
    25_000_000,
    25_000_001,
    26_000_000,
)


def body_of(total):
    raw = (HEAD + "x" * (total - len(HEAD) - len(TAIL)) + TAIL).encode()
    assert len(raw) == total, (len(raw), total)
    return raw


def probe(url, raw, headers, limit=400):
    return _probe(url, raw, headers, limit)


def _probe(url, raw, headers, limit):
    request = urllib.request.Request(
        url + "/metadata", data=raw, headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=240) as resp:
            return resp.status, lower(resp.headers), resp.read(limit)
    except urllib.error.HTTPError as err:
        return err.code, lower(err.headers), err.read(limit)


def ref_headers():
    return {
        "Content-Type": "application/json",
        "Origin": REF,
        "Host": REF_HOST,
        "Authorization": "Bearer " + REF_TOKEN["token"],
    }


def port_headers():
    return {"Content-Type": "application/json"}


def lower(hdrs):
    return {k.lower(): v for k, v in hdrs.items()}


def census(url, headers):
    raw = json.dumps({"query": "query{ objectRecordCounts{ objectNamePlural totalCount } }"}).encode()
    status, _, body = probe(url, raw, headers, 200_000)
    if status != 200:
        return "unavailable http=%s" % status
    data = (json.loads(body).get("data") or {})
    rows = data.get("objectRecordCounts")
    if not isinstance(rows, list):
        return "unparsable body=%s" % body.decode("utf-8", "replace")[:90]
    return "objects=%d records=%d" % (len(rows), sum(int(r["totalCount"]) for r in rows))


def report(label, url, headers):
    for total in TARGETS:
        status, hdrs, body = probe(url, body_of(total), headers)
        print(
            "%s bytes=%d http=%s body_bytes=%d allow=%s content_type=%s body=%s"
            % (
                label,
                total,
                status,
                len(body),
                hdrs.get("allow", "-"),
                hdrs.get("content-type", "-"),
                body.decode("utf-8", "replace")[:110].replace("\n", " "),
            )
        )


print("CENSUS_REF_BEFORE=%s" % census(REF, ref_headers()))
print("CENSUS_PORT_BEFORE=%s" % census(PORT, port_headers()))
report("WALL ref", REF, ref_headers())
report("WALL port", PORT, port_headers())
print("CENSUS_REF_AFTER=%s" % census(REF, ref_headers()))
print("CENSUS_PORT_AFTER=%s" % census(PORT, port_headers()))
