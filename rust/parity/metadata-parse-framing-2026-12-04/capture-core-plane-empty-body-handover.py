"""Two-sided capture of the core-plane empty/invalid-body legs, for handover to the core lane.

The framing row `empty-body-acceptance` (ref=400, port=200) is produced on the CORE plane: this stamp
shows `POST /graphql` with a JSON body that carries no query answering 200 on the port and 400 on the
reference, while the same body on `/metadata` already answers 400 on both sides after the framing fold.
The metadata half is owned by the lane that wrote `metadata/api.rs`; the core half is not, so this file
exists to hand the measurement over rather than to fix it.

Read-only: a body that never parses to a query cannot reach the executor, and the record census before
and after each side proves nothing was written. Reference side needs a signed workspace Host.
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

BODIES = {"empty_json_object": b"{}", "empty_body": b""}


def lower(hdrs):
    return {k.lower(): v for k, v in hdrs.items()}


def probe(url, path, raw, headers, limit=400):
    request = urllib.request.Request(
        url + path,
        data=raw if raw else b"",
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as resp:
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


def census(url, headers):
    raw = json.dumps(
        {"query": "query{ objectRecordCounts{ objectNamePlural totalCount } }"}
    ).encode()
    status, _, body = probe(url, "/metadata", raw, headers, 200_000)
    if status != 200:
        return "unavailable http=%s" % status
    data = json.loads(body).get("data") or {}
    rows = data.get("objectRecordCounts")
    if not isinstance(rows, list):
        return "unparsable body=%s" % body.decode("utf-8", "replace")[:90]
    return "objects=%d records=%d" % (
        len(rows),
        sum(int(r["totalCount"]) for r in rows),
    )


for label, url, headers in (
    ("ref", REF, ref_headers()),
    ("port", PORT, port_headers()),
):
    print("CENSUS_%s_BEFORE=%s" % (label.upper(), census(url, headers)))
    for path in ("/graphql", "/metadata"):
        for name, raw in BODIES.items():
            status, hdrs, body = probe(url, path, raw, headers)
            print(
                "side=%s plane=%s body=%s sent=%d http=%s body_bytes=%d content_type=%s "
                "etag=%s allow=%s body=%s"
                % (
                    label,
                    path,
                    name,
                    len(raw),
                    status,
                    len(body),
                    hdrs.get("content-type", "-"),
                    hdrs.get("etag", "-"),
                    hdrs.get("allow", "-"),
                    body.decode("utf-8", "replace")[:180].replace("\n", " "),
                )
            )
    print("CENSUS_%s_AFTER=%s" % (label.upper(), census(url, headers)))
