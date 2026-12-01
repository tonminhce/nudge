#!/usr/bin/env python3
"""Ask the reference which fields its metadata `User` type actually declares.

usage: ref-user-shape-probe.py OUT_JSON [PORT_BASE_URL PORT_TOKEN_JSON]

The reference answers a credential-less `/metadata` document with schema validation before the
credential guard, so field existence is provable without a live token and without touching the
reference database. With a token file the same documents are replayed against a port build so the
artifact records both sides of every row.
"""

import json
import os
import sys
import urllib.error
import urllib.request

FIELDS = [
    "id",
    "email",
    "firstName",
    "lastName",
    "locale",
    "timeZone",
    "dateFormat",
    "timeFormat",
    "numberFormat",
    "colorScheme",
    "uiScale",
    "openRecordIn",
    "calendarStartDay",
    "name",
    "avatarUrl",
    "userVars",
    "workspaceMember",
    "currentUserWorkspace",
]


def post(endpoint_url, query, token):
    body = json.dumps({"query": query}).encode()
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    request = urllib.request.Request(endpoint_url, data=body, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as error:
        return json.loads(error.read())


def classify(payload):
    for error in payload.get("errors") or []:
        message = error.get("message") or ""
        if "Cannot query field" in message:
            return "absent"
        code = (error.get("extensions") or {}).get("code")
        if code in ("GRAPHQL_VALIDATION_FAILED", "BAD_USER_INPUT"):
            return "rejected: " + message[:80]
    if payload.get("errors"):
        return "resolved-past-validation"
    return "served" if payload.get("data") else "empty"


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 1
    out = sys.argv[1]
    reference = "http://127.0.0.1:3001/metadata"
    port_base = sys.argv[2] if len(sys.argv) > 2 else None
    port_token = None
    if len(sys.argv) > 3 and os.path.exists(sys.argv[3]):
        port_token = json.load(open(sys.argv[3]))["token"]

    rows = {}
    for field in FIELDS:
        document = "query{ currentUser { %s } }" % field
        row = {"reference": classify(post(reference, document, None))}
        if port_base and port_token:
            row["port"] = classify(post(port_base + "/metadata", document, port_token))
        rows[field] = row

    nested = "query{ currentUser { workspaceMember { timeZone colorScheme } } }"
    extra = {"workspaceMemberPreferences": {"reference": classify(post(reference, nested, None))}}
    if port_base and port_token:
        extra["workspaceMemberPreferences"]["port"] = classify(
            post(port_base + "/metadata", nested, port_token)
        )

    json.dump(
        {
            "source": "live read-only probe, credential-less on the reference, 2026-12-01",
            "document": "query{ currentUser { <field> } }",
            "fields": rows,
            "nested": extra,
        },
        open(out, "w"),
        indent=1,
        sort_keys=True,
    )
    for field, row in rows.items():
        print("%-18s ref=%-28s port=%s" % (field, row["reference"], row.get("port", "-")))
    print("nested", json.dumps(extra))
    print("wrote", out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
