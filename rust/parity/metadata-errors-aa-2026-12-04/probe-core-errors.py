#!/usr/bin/env python3
"""Measure the CORE plane's error envelope for the five `core/contentType` ledger cases.

Usage: probe-core-errors.py TOKEN_FILE

The AA ledger anchors all seven `error-contentType` rows on `metadata/api.rs:991` because the
differ's anchor is chosen per kind, but five of the seven cases carry the `core/error` surface and
their documents are the core-plane variants in rust/tools/api-surface-diff.py. This prints, for
each of those five plus the two auth cases, the status, response content type, whether the first
error has `locations`, the code and the message, so the two planes can be compared separately.
Read-only, writes nothing, prints no token.
"""

import json
import sys
import urllib.error
import urllib.request

CASES = [
    ("malformed-bearer", "query{ findManyPeople(limit:1){ edges{ node{ id } } } }", "raw"),
    ("wrong-token-type", "query{ findManyPeople(limit:1){ edges{ node{ id } } } }", "login"),
    ("unknown-field-under-connection-node",
     "query{ people(first:1){ edges { node { id bogusZzz } } } }", "good"),
    ("missing-required-argument", "mutation{ destroyPerson { id } }", "good"),
    ("typename-alongside-root-field",
     "query{ __typename people(first:1){ edges{ node{ id } } } }", "good"),
    ("page-layout-create-bad-payload", "mutation{ createPerson { id } }", "good"),
    ("page-layout-destroy-bad-payload", "mutation{ destroyPerson { id } }", "good"),
]


def main():
    creds = json.load(open(sys.argv[1]))
    login_file = sys.argv[2] if len(sys.argv) > 2 else None
    login = json.load(open(login_file))["token"] if login_file else None
    host = creds["origin"].split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/graphql"
        extra = {"host": host}
    else:
        url = creds["origin"].rstrip("/") + "/graphql"
        extra = {}

    print("connect=%s login_token=%s" % (url, "present" if login else "absent"))
    for name, query, kind in CASES:
        auth = "Bearer not-a-jwt" if kind == "raw" else (login if kind == "login" else creds["token"])
        headers = {"content-type": "application/json", "authorization": "Bearer " + auth}
        headers.update(extra)
        req = urllib.request.Request(url, data=json.dumps({"query": query}).encode(),
                                     headers=headers, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=45) as resp:
                status, headers_out, body = resp.status, dict(resp.getheaders()), resp.read()
        except urllib.error.HTTPError as error:
            status, headers_out, body = error.code, dict(error.headers.items()), error.read()
        text = body.decode("utf8", "replace")
        try:
            payload = json.loads(text)
        except ValueError:
            payload = {}
        errors = payload.get("errors") or []
        first = errors[0] if errors else {}
        ext = first.get("extensions") or {}
        locations = first.get("locations")
        print("%-46s http=%s contentType=%-34s hasLocations=%-5s locations=%s code=%s message=%s" % (
            name, status, headers_out.get("content-type", "-"), str(locations is not None),
            json.dumps(locations) if locations else "-", ext.get("code", "-"),
            (first.get("message") or text[:60]).replace("\n", " ")[:90]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
