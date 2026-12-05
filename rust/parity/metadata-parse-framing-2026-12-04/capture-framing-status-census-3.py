#!/usr/bin/env python3
"""Third framing census: the operation-resolution family and the `operationName` type family.

The first two censuses covered the payload layers (media type, parse, parameter shape). This one
sends documents whose only defect is that no operation can be selected, plus the same document with
`operationName` carrying each JSON type, because the reference answers HTTP 400 with
OPERATION_RESOLUTION_FAILURE where the port used to answer HTTP 200 with a validation error.

Status, Content-Type, Transfer-Encoding and Content-Length are printed for both planes: the ledger row
scores the status, and the tracked byte lengths are what the pins declare. No leg here can write a
row, and the reference row census is printed before and after anyway.
"""

import hashlib
import json
import urllib.error
import urllib.parse
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
PORT = "http://127.0.0.1:3097/metadata"
REF_TOKEN_FILE = "/tmp/mc-av-ref-token.json"
PORT_TOKEN_FILE = "/tmp/mc-port-3097-token.json"


def reference_host(path):
    """The workspace host the reference routes on, read from the same file as the token.

    Hardcoding a workspace id is what made this census stale: the reference was re-seeded onto a new
    workspace, so every leg answered the old tenant (or a redirect) while the script still printed
    `status=200` and the diff looked like a port regression. The token and its tenant are issued
    together, so one file decides both.
    """
    with open(path) as handle:
        origin = json.load(handle)["origin"]
    return origin.split("://", 1)[1].split(":3001")[0]


REF_HOST = reference_host(REF_TOKEN_FILE)

SINGLE = "query A { __typename }"
TWO_ANONYMOUS = "query { __typename } query { __typename }"
TWO_NAMED = "query A { __typename } query B { __typename }"
CENSUS = "query { objectRecordCounts { totalCount } }"

# (name, body) - every body is valid JSON with a string `query`, so the only variable is how the
# `operationName` parameter is typed and whether the document has a selectable operation.
CASES = [
    ("single-named-no-operation-name", json.dumps({"query": SINGLE}).encode()),
    ("two-anonymous-operations", json.dumps({"query": TWO_ANONYMOUS}).encode()),
    ("two-named-no-operation-name", json.dumps({"query": TWO_NAMED}).encode()),
    ("two-named-unknown-operation-name", json.dumps({"query": TWO_NAMED, "operationName": "Z"}).encode()),
    ("two-named-matching-operation-name", json.dumps({"query": TWO_NAMED, "operationName": "A"}).encode()),
    ("operation-name-number", json.dumps({"query": SINGLE, "operationName": 7}).encode()),
    ("operation-name-null", json.dumps({"query": SINGLE, "operationName": None}).encode()),
    ("operation-name-boolean", json.dumps({"query": SINGLE, "operationName": True}).encode()),
    ("operation-name-object", json.dumps({"query": SINGLE, "operationName": {"a": 1}}).encode()),
    ("operation-name-array", json.dumps({"query": SINGLE, "operationName": ["A"]}).encode()),
    ("operation-name-number-two-anonymous", json.dumps({"query": TWO_ANONYMOUS, "operationName": 7}).encode()),
    ("empty-operation-name", json.dumps({"query": SINGLE, "operationName": ""}).encode()),
]


def token(path):
    try:
        with open(path) as handle:
            return json.load(handle).get("token")
    except Exception:  # noqa: BLE001
        return None


def send(url, body, bearer, host, read_limit=300):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if bearer:
        headers["Authorization"] = "Bearer " + bearer
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(request, timeout=45) as res:
            return res.status, res.headers, res.read(read_limit)
    except urllib.error.HTTPError as error:
        return error.code, error.headers, error.read(read_limit)
    except Exception as error:  # noqa: BLE001
        return "ERR", {}, str(error).encode()[:200]


def line(label, status, headers, raw):
    return "%s status=%s ct=%s te=%s cl=%s body=%s" % (
        label,
        status,
        headers.get("Content-Type"),
        headers.get("Transfer-Encoding"),
        headers.get("Content-Length"),
        raw.decode("utf-8", "replace").replace("\n", " ")[:200],
    )


def main():
    ref_token = token(REF_TOKEN_FILE)
    port_token = token(PORT_TOKEN_FILE)
    print("REF_TOKEN_LEN=%s PORT_TOKEN_LEN=%s" % (
        len(ref_token or ""), len(port_token or "")))

    def census(url, bearer, host):
        _, _, raw = send(url, json.dumps({"query": CENSUS}).encode(), bearer, host, 65536)
        try:
            rows = (json.loads(raw).get("data") or {}).get("objectRecordCounts") or []
            totals = [row.get("totalCount") or 0 for row in rows]
            return "objects=%d sum=%d sha=%s" % (
                len(rows),
                sum(totals),
                hashlib.sha256(json.dumps(totals, sort_keys=True).encode()).hexdigest()[:12],
            )
        except ValueError:
            return "non_json"

    print("REF_CENSUS_BEFORE=%s" % census(REF, ref_token, REF_HOST))

    divergent_status = []
    divergent_frame = []
    for name, body in CASES:
        ref = send(REF, body, ref_token, REF_HOST)
        port = send(PORT, body, port_token, None)
        print("CASE %s" % name)
        print("  " + line("ref ", *ref))
        print("  " + line("port", *port))
        if str(ref[0]) != str(port[0]):
            divergent_status.append(name)
        elif json.dumps(json.loads(ref[2]), sort_keys=True) != json.dumps(
            json.loads(port[2]), sort_keys=True
        ):
            divergent_frame.append(name)

    print("REF_CENSUS_AFTER=%s" % census(REF, ref_token, REF_HOST))
    print("DIVERGENT_STATUS=%s" % " ".join(divergent_status))
    print("DIVERGENT_FRAME_ONLY=%s" % " ".join(divergent_frame))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
