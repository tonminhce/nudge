#!/usr/bin/env python3
"""Reference legs that separate the two dead-appTokenId answers measured on 2026-12-05.

One capture said the reference refuses a random v4 uuid with "Invalid appToken"; another says it
refuses the literal 00000000-dead-4000-8000-000000000000 with a Postgres cast message, even though
that string parses as a uuid. The row can only compare the two planes on a value both accept, so this
probe sends several shapes in one session and reports which answer each one gets.

Read-only by construction: every id names no invitation row. Invitation counts are still taken before
and after because an accepted mutation on the reference cannot be undone.
"""
import json
import urllib.error
import urllib.request
import uuid

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/skill-plane-ref-token.json"))["token"]


def gql(query):
    req = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={"content-type": "application/json", "authorization": "Bearer " + TOKEN},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:  # noqa: BLE001
            return e.code, raw[:240]


def shape(body):
    errs = (body.get("errors") or []) if isinstance(body, dict) else []
    e = (errs[0].get("extensions") or {}) if errs else {}
    return (e.get("code"), e.get("subCode"),
            (errs[0].get("message", "-") if errs else "data=%s" % str(body.get("data"))[:70])[:95])


def count(tag, what):
    st, body = gql("query { findWorkspaceInvitations { id email } }")
    rows = body.get("data", {}).get("findWorkspaceInvitations") if isinstance(body, dict) else None
    print("%s %s http=%s rows=%s" % (tag, what, st, len(rows) if isinstance(rows, list) else str(rows)[:50]))


print("TOKEN len=%d" % len(TOKEN))
count("COUNT", "before")

values = [
    ("nil-uuid", "00000000-0000-0000-0000-000000000000"),
    ("dead-hex-uuid", "00000000-dead-4000-8000-000000000000"),
    ("random-v4-a", str(uuid.uuid4())),
    ("random-v4-b", str(uuid.uuid4())),
    ("non-uuid", "not-a-uuid"),
]
for label, val in values:
    st, body = gql('mutation { resendWorkspaceInvitation(appTokenId: "%s") { success errors } }' % val)
    print("%-16s %-40s http=%s code=%s sub=%s msg=%s" % (label, val, st, *shape(body)))

count("COUNT", "after")
