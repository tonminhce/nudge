#!/usr/bin/env python3
"""Two-sided framing census, round 2: document-level and transport-level frames.

Round 1 (parity/metadata-parse-framing-2026-12-04/capture-framing-status-census.py) showed every
JSON-parse frame answers 400 on both planes, so the scored `framing:POST /metadata` row cannot be
one of those. This round sends the frames that are refused before execution starts on the reference
(Apollo parses and validates the document, and the express pipeline checks method/content-type) and
the transport variants a differ might use. Prints status, Content-Type, length and a body prefix.
"""

import json
import os
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
PORT = "http://127.0.0.1:3097/metadata"
SIGNED_HOST = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))["origin"].split("://", 1)[1].split(":3001")[0]

CASES = [
    ("invalid-document-syntax", b'{"query": "query {"}', "application/json", "POST"),
    ("empty-query-string", b'{"query": ""}', "application/json", "POST"),
    ("whitespace-query", b'{"query": "   "}', "application/json", "POST"),
    ("missing-query-key", b'{"variables": {}}', "application/json", "POST"),
    ("two-anonymous-operations", b'{"query": "{ __typename } { __typename }"}', "application/json", "POST"),
    ("unknown-operation-name", b'{"query": "query A { __typename }", "operationName": "B"}', "application/json", "POST"),
    ("anonymous-with-operation-name", b'{"query": "{ __typename }", "operationName": "A"}', "application/json", "POST"),
    ("operation-mismatch-subscription", b'{"query": "subscription S { __typename }"}', "application/json", "POST"),
    ("no-content-type", b'{"query": "query { __typename }"}', None, "POST"),
    ("text-plain-content-type", b'{"query": "query { __typename }"}', "text/plain", "POST"),
    ("form-urlencoded-content-type", b'{"query": "query { __typename }"}', "application/x-www-form-urlencoded", "POST"),
    ("charset-suffixed-content-type", b'{"query": "query { __typename }"}', "application/json; charset=utf-8", "POST"),
    ("get-with-query-param", None, "application/json", "GET"),
    ("get-plain", None, None, "GET"),
    ("only-extensions-key", b'{"extensions": {"persistedQuery": {"version": 1}}}', "application/json", "POST"),
    ("persisted-query-missing-hash", b'{"extensions": {"persistedQuery": {"version": 1}}}', "application/json", "POST"),
]


def token(path):
    try:
        with open(path) as handle:
            data = json.load(handle)
        return data.get("token") or data.get("accessToken")
    except Exception as error:  # noqa: BLE001
        print("CREDS_MISSING %s %s" % (path, error))
        return None


def request(url, host, body, bearer, content_type, method):
    headers = {}
    if content_type:
        headers["Content-Type"] = content_type
    if host:
        headers["Host"] = host
    if bearer:
        headers["Authorization"] = "Bearer " + bearer
    target = url + ("?query=query+%7B+__typename+%7D" if method == "GET" else "")
    req = urllib.request.Request(target, data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=25) as res:
            payload = res.read(400)
            return (
                res.status,
                res.headers.get("Content-Type"),
                res.headers.get("Content-Length"),
                payload.decode("utf-8", "replace")[:200].replace("\n", " "),
            )
    except urllib.error.HTTPError as error:
        payload = error.read(400)
        return (
            error.code,
            error.headers.get("Content-Type"),
            error.headers.get("Content-Length"),
            payload.decode("utf-8", "replace")[:200].replace("\n", " "),
        )
    except Exception as error:  # noqa: BLE001
        return ("ERR", type(error).__name__, "", str(error)[:160])


def main():
    ref_token = token("/tmp/nudge-ref-creds.json")
    port_token = token("/tmp/nudge-parity-creds.json")
    print("REF_TOKEN_PRESENT=%d PORT_TOKEN_PRESENT=%d" % (bool(ref_token), bool(port_token)))
    status_div = []
    body_div = []
    for name, body, ctype, method in CASES:
        ref = request(REF, SIGNED_HOST, body, ref_token, ctype, method)
        port = request(PORT, None, body, port_token, ctype, method)
        print("CASE %s" % name)
        print("  ref  status=%s ct=%s cl=%s body=%s" % ref)
        print("  port status=%s ct=%s cl=%s body=%s" % port)
        if str(ref[0]) != str(port[0]):
            status_div.append(name)
            print("  DIVERGENT_STATUS ref=%s port=%s" % (ref[0], port[0]))
        elif ref[3] != port[3]:
            body_div.append(name)
            print("  SAME_STATUS_BODY_DIFFERS")
    print("DIVERGENT_STATUS_CASES=%s" % " ".join(status_div))
    print("BODY_ONLY_DIFF_CASES=%s" % " ".join(body_div))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
