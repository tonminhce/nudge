#!/usr/bin/env python3
"""Capture the credential-state error surface of a nudge/twenty server.

usage: auth-credential-probe.py LABEL BASE_URL OUT_JSON [TOKEN_JSON]

Every case is a read or a malformed request, so the reference stays untouched.
Mutating REST cases only run without a credential. The token value is never
written to the artifact; the summary keeps message text, the full extensions
object and whether the response carried a `data` key.
"""

import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request

UUID_RE = re.compile(
    r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}", re.I
)
TOKEN_RE = re.compile(r"eyJ[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}")

VIEW_DOC = "query{ getViews{ id } }"
USER_DOC = "query{ currentUser { id } }"
OBJECT_DOC = "query{ objects(filter:{}){ edges { node { id } } } }"
BOGUS_SUBFIELD_DOC = "query{ currentUser { bogusZzz } }"
FIXED_UUID = "11111111-1111-1111-1111-111111111111"

CREDENTIALS = {
    "none": None,
    "empty_bearer": "Bearer ",
    "garbage_bearer": "Bearer garbage",
    "jwt_shaped_bearer": "Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.notsignature",
    "no_scheme": "garbage",
    "basic": "Basic dXNlcjpwYXNz",
    "token": "TOKEN",
}


def scrub(text):
    return UUID_RE.sub("<uuid>", TOKEN_RE.sub("<jwt>", text))


def graphql_body(query, variables=None):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    return json.dumps(payload).encode()


def cases():
    out = []
    for path in ("/metadata", "/graphql"):
        for doc_name, doc in (
            ("views", VIEW_DOC),
            ("currentUser", USER_DOC),
            ("objects", OBJECT_DOC),
            ("bogus_subfield", BOGUS_SUBFIELD_DOC),
        ):
            for cred in ("none", "empty_bearer", "garbage_bearer", "jwt_shaped_bearer", "no_scheme", "basic", "token"):
                out.append(
                    {
                        "name": "POST %s %s %s" % (path, doc_name, cred),
                        "method": "POST",
                        "path": path,
                        "body": graphql_body(doc),
                        "cred": cred,
                    }
                )
        out.append(
            {
                "name": "GET %s views none" % path,
                "method": "GET",
                "path": "%s?query=%s" % (path, urllib.parse.quote(VIEW_DOC)),
                "body": None,
                "cred": "none",
            }
        )
    for cred in ("none", "empty_bearer", "garbage_bearer", "jwt_shaped_bearer", "no_scheme", "basic", "token"):
        out.append(
            {
                "name": "GET /rest/people %s" % cred,
                "method": "GET",
                "path": "/rest/people",
                "body": None,
                "cred": cred,
            }
        )
    for cred in ("none", "garbage_bearer", "token"):
        out.append(
            {
                "name": "GET /rest/by-id %s" % cred,
                "method": "GET",
                "path": "/rest/people/" + FIXED_UUID,
                "body": None,
                "cred": cred,
            }
        )
    for cred in ("none", "garbage_bearer", "token"):
        out.append(
            {
                "name": "GET /rest/bogus-object %s" % cred,
                "method": "GET",
                "path": "/rest/bogus-object-zzz",
                "body": None,
                "cred": cred,
            }
        )
    for cred in ("none", "garbage_bearer", "token"):
        out.append(
            {
                "name": "GET /rest/people?limit=bogus %s" % cred,
                "method": "GET",
                "path": "/rest/people?limit=bogus",
                "body": None,
                "cred": cred,
            }
        )
    for cred in ("none", "garbage_bearer"):
        out.append(
            {
                "name": "PATCH /rest/people/by-id %s" % cred,
                "method": "PATCH",
                "path": "/rest/people/" + FIXED_UUID,
                "body": json.dumps({"first_name": "probe"}).encode(),
                "cred": cred,
            }
        )
    for cred in ("none", "garbage_bearer"):
        out.append(
            {
                "name": "POST /rest/people not-json %s" % cred,
                "method": "POST",
                "path": "/rest/people",
                "body": b"not-json",
                "cred": cred,
            }
        )
    for cred in ("none", "garbage_bearer"):
        out.append(
            {
                "name": "POST /rest/people json %s" % cred,
                "method": "POST",
                "path": "/rest/people",
                "body": json.dumps({"first_name": "probe"}).encode(),
                "cred": cred,
            }
        )
    return out


def request(base, case, header_value):
    req = urllib.request.Request(
        base.rstrip("/") + case["path"],
        data=case["body"],
        method=case["method"],
    )
    req.add_header("content-type", "application/json")
    if header_value:
        req.add_header("authorization", header_value)
    try:
        with urllib.request.urlopen(req, timeout=30) as response:
            return response.status, response.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as error:
        return error.code, error.read().decode("utf-8", "replace")
    except Exception as error:
        return 0, json.dumps({"transport_error": str(error)})


def summarise(status, raw):
    try:
        body = json.loads(raw)
    except Exception:
        return {"http": status, "raw": scrub(raw)[:300]}
    if not isinstance(body, dict):
        return {"http": status, "body": scrub(json.dumps(body))[:300]}
    if "errors" in body:
        errors = []
        for err in body.get("errors", []):
            errors.append(
                {
                    "message": scrub(str(err.get("message"))),
                    "extensions": json.loads(scrub(json.dumps(err.get("extensions")))),
                }
            )
        return {
            "http": status,
            "dataKeyPresent": "data" in body,
            "dataIsNull": "data" in body and body.get("data") is None,
            "errors": errors,
        }
    if "data" in body:
        return {"http": status, "dataKeyPresent": True, "hasData": True}
    return {
        "http": status,
        "body": scrub(json.dumps(body))[:300],
        "keys": sorted(body.keys()),
    }


def main():
    if len(sys.argv) < 4:
        print(__doc__)
        return 1
    label, base, out = sys.argv[1], sys.argv[2], sys.argv[3]
    token = None
    if len(sys.argv) > 4 and os.path.exists(sys.argv[4]):
        token = json.load(open(sys.argv[4]))["token"]
    result = {"label": label, "base": base, "credential": "token" if token else "none", "cases": {}}
    for case in cases():
        header_value = CREDENTIALS[case["cred"]]
        if header_value == "TOKEN":
            header_value = "Bearer " + token if token else None
        if CREDENTIALS[case["cred"]] == "TOKEN" and not token:
            result["cases"][case["name"]] = {"skipped": "no token supplied"}
            continue
        status, raw = request(base, case, header_value)
        result["cases"][case["name"]] = summarise(status, raw)
    directory = os.path.dirname(os.path.abspath(out))
    if directory:
        os.makedirs(directory, exist_ok=True)
    with open(out, "w") as handle:
        json.dump(result, handle, indent=2, sort_keys=True)
    print("wrote", out, "cases:", len(result["cases"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
