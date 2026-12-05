#!/usr/bin/env python3
"""Two-sided framing census for POST /metadata: which malformed request frames the reference
refuses with an HTTP status while the port answers 200.

Each case is sent to both planes with the same bytes and the same credentials. Prints the status,
the Content-Type, the Transfer-Encoding and a body prefix so the pin can name the exact frame the
reference produces instead of the envelope shape.
"""

import json
import os
import subprocess
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001/metadata"
PORT = "http://127.0.0.1:3097/metadata"
SIGNED_HOST = json.load(open(os.environ.get("MC_REF_TOKEN_FILE", "/tmp/mc-av-ref-token.json")))["origin"].split("://", 1)[1].split(":3001")[0]

QUERY = {"query": "query { __typename }"}
BAD_JSON = b'{"query": "query { __typename }", "x": }'
NO_QUERY = b'{"notQuery": 1}'
QUERY_NOT_STRING = b'{"query": 42}'
OPERATION_NOT_STRING = b'{"query": "query { __typename }", "operationName": 7}'
VARIABLES_NOT_OBJECT = b'{"query": "query { __typename }", "variables": 7}'
EMPTY_BODY = b""
ARRAY_BODY = b"[1,2,3]"
NULL_BODY = b"null"
STRING_BODY = b'"just a string"'
CHUNKED = b'{"query": "query { __typename }", "variables": {"a": ' + b'"x"' * 40000 + b"}}\x00\x00"
TRAILING_JUNK = b'{"query": "query { __typename }"}trailing'
UNKNOWN_KEY = b'{"query": "query { __typename }", "bogusKey": 1}'

CASES = [
    ("control-valid-query", json.dumps(QUERY).encode(), True),
    ("malformed-json", BAD_JSON, False),
    ("no-query-key", NO_QUERY, False),
    ("query-not-string", QUERY_NOT_STRING, False),
    ("operation-name-not-string", OPERATION_NOT_STRING, False),
    ("variables-not-object", VARIABLES_NOT_OBJECT, False),
    ("empty-body", EMPTY_BODY, False),
    ("array-body", ARRAY_BODY, False),
    ("null-body", NULL_BODY, False),
    ("string-body", STRING_BODY, False),
    ("trailing-junk", TRAILING_JUNK, False),
    ("unknown-top-level-key", UNKNOWN_KEY, True),
]


def creds(path):
    with open(path) as handle:
        return json.load(handle)


def token(path, key):
    try:
        return creds(path).get(key) or creds(path).get("accessToken")
    except Exception as error:  # noqa: BLE001
        print("CREDS_MISSING %s %s" % (path, error))
        return None


def request(url, host, body, bearer, extra_headers=None):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    if bearer:
        headers["Authorization"] = "Bearer " + bearer
    for key, value in (extra_headers or {}).items():
        headers[key] = value
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=25) as res:
            payload = res.read(65536)
            return (
                res.status,
                res.headers.get("Content-Type"),
                res.headers.get("Transfer-Encoding"),
                res.headers.get("Content-Length"),
                payload.decode("utf-8", "replace")[:220].replace("\n", " "),
            )
    except urllib.error.HTTPError as error:
        payload = error.read(65536)
        return (
            error.code,
            error.headers.get("Content-Type"),
            error.headers.get("Transfer-Encoding"),
            error.headers.get("Content-Length"),
            payload.decode("utf-8", "replace")[:220].replace("\n", " "),
        )
    except Exception as error:  # noqa: BLE001
        return ("ERR", type(error).__name__, "", "", str(error)[:180])


def main():
    ref_token = token("/tmp/nudge-ref-creds.json", "token")
    port_token = token("/tmp/nudge-parity-creds.json", "token")
    print("REF_TOKEN_PRESENT=%d PORT_TOKEN_PRESENT=%d" % (bool(ref_token), bool(port_token)))
    divergences = []
    for name, body, expect_ok in CASES:
        ref = request(REF, SIGNED_HOST, body, ref_token)
        port = request(PORT, None, body, port_token)
        print("CASE %s" % name)
        print("  ref  status=%s ct=%s te=%s cl=%s body=%s" % ref)
        print("  port status=%s ct=%s te=%s cl=%s body=%s" % port)
        if str(ref[0]) != str(port[0]):
            divergences.append(name)
            print("  DIVERGENT_STATUS")
    print("DIVERGENT_CASES=%s" % " ".join(divergences))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
