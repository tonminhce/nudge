"""Confirm which layer answers a body that does not decode, on both sides, with framing headers.

The reference's JSON-decode failure answers its framework exception document
(`{"message":…,"error":"Bad Request","statusCode":400}`) at 400 with
`content-type: application/json; charset=utf-8`, while the port's `json_payload` answers the GraphQL
error envelope for the same bytes. This measures the shapes that separate those two answers and stamps
content-type, content-length, allow and etag, so the charset rewrite done by `routes/json_charset.rs`
over `/metadata` is visible on the wire rather than asserted from the handler.

Every leg is a refusal: nothing is executed, so no row can be written. The record census before and
after still gates the run.
"""

import json
import os
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001"
PORT = os.environ.get("MC_PORT_ORIGIN", "http://127.0.0.1:3095")
REF_TOKEN = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-ax-ref-token.json")))
REF_HOST = urllib.parse.urlsplit(REF_TOKEN["origin"]).netloc

JSON = "application/json"
LEGS = (
    ("empty-body", b""),
    ("open-brace", b"{"),
    ("truncated-key", b'{"query":"query{ __typename }","var'),
    ("binary-body", b"\x00\x01\x02\xff\xfe"),
    ("trailing-garbage", b'{"query":"query{ __typename }"}garbage'),
    ("double-object", b'{"query":"query{ __typename }"}{"query":"query{ __typename }"}'),
    ("bare-string", b'"query{ __typename }"'),
    ("json-null", b"null"),
    ("unterminated-escape", b'{"query":"query{ \\"}'),
)


def probe(url, raw, headers, limit=400):
    request = urllib.request.Request(url + "/metadata", data=raw, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=120) as resp:
            return resp.status, lower(resp.headers), resp.read(limit)
    except urllib.error.HTTPError as err:
        return err.code, lower(err.headers), err.read(limit)
    except Exception as exc:  # noqa: BLE001 - a transport event must be recorded, not hidden
        return 0, {}, str(exc).encode()


def lower(hdrs):
    return {k.lower(): v for k, v in hdrs.items()}


def ref_headers():
    return {
        "Content-Type": JSON,
        "Origin": REF,
        "Host": REF_HOST,
        "Authorization": "Bearer " + REF_TOKEN["token"],
    }


def port_headers():
    headers = {"Content-Type": JSON, "Origin": PORT}
    path = os.environ.get("MC_PORT_TOKEN_FILE")
    if path and os.path.exists(path):
        headers["Authorization"] = "Bearer " + json.load(open(path))["token"]
    return headers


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
    for name, raw in LEGS:
        status, hdrs, body = probe(url, raw, headers)
        print(
            "%s %s sent=%d http=%s body_bytes=%d content_type=%s allow=%s etag=%s body=%s"
            % (
                label,
                name,
                len(raw),
                status,
                len(body),
                hdrs.get("content-type", "-"),
                hdrs.get("allow", "-"),
                hdrs.get("etag", "-"),
                body.decode("utf-8", "replace")[:150].replace("\n", " "),
            )
        )


print("CENSUS_REF_BEFORE=%s" % census(REF, ref_headers()))
print("CENSUS_PORT_BEFORE=%s" % census(PORT, port_headers()))
report("DECODE ref", REF, ref_headers())
report("DECODE port", PORT, port_headers())
print("CENSUS_REF_AFTER=%s" % census(REF, ref_headers()))
print("CENSUS_PORT_AFTER=%s" % census(PORT, port_headers()))
