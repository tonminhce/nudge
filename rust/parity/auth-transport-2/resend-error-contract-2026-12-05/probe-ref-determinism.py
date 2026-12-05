#!/usr/bin/env python3
"""Determinism check for the reference's dead-appTokenId answer.

Two captures on 2026-12-05 sent the SAME literal (00000000-dead-4000-8000-000000000000) to
resendWorkspaceInvitation and got two different refusals: a Postgres cast message in one run and
"Invalid appToken" in the next. The row cannot claim a port/reference match on a leg that moves, so
this repeats one value several times and counts the distinct answers.

Read-only: the id names no invitation. Counts are taken around the loop anyway.
"""
import collections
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


def answer(body):
    errs = (body.get("errors") or []) if isinstance(body, dict) else []
    e = (errs[0].get("extensions") or {}) if errs else {}
    msg = (errs[0].get("message", "-") if errs else "data=%s" % str(body.get("data"))[:60])
    return "%s|sub=%s|%s" % (e.get("code"), e.get("subCode"), msg[:70])


def count(tag):
    st, body = gql("query { findWorkspaceInvitations { id email } }")
    rows = body.get("data", {}).get("findWorkspaceInvitations") if isinstance(body, dict) else None
    print("%s http=%s rows=%s" % (tag, st, len(rows) if isinstance(rows, list) else str(rows)[:50]))


count("COUNT-before")
tally = {}
for value in ("00000000-dead-4000-8000-000000000000", str(uuid.uuid4())):
    seen = collections.Counter()
    for _ in range(6):
        st, body = gql('mutation { resendWorkspaceInvitation(appTokenId: "%s") { success errors } }' % value)
        seen["http=%s %s" % (st, answer(body))] += 1
    print("value=%s distinct_answers=%d" % (value, len(seen)))
    for text, n in seen.items():
        print("   x%d %s" % (n, text))
count("COUNT-after")
