#!/usr/bin/env python3
"""A/B/A isolation of the reference's two dead-appTokenId answers.

Two scripts on 2026-12-05 sent a byte-identical request and reproducibly got different refusals:
"invalid input syntax for type uuid" versus "Invalid appToken". The only difference between the scripts
was that one of them read findWorkspaceInvitations first. This alternates the two orders in one session
so the answer is attributed to the preceding request rather than to the clock.

Read-only: the id names no invitation, and the read is a query.
"""
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/skill-plane-ref-token.json"))["token"]
MUT = 'mutation { resendWorkspaceInvitation(appTokenId: "00000000-dead-4000-8000-000000000000") { success errors } }'
READ = "query { findWorkspaceInvitations { id email } }"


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


def msg(body):
    errs = (body.get("errors") or []) if isinstance(body, dict) else []
    return (errs[0].get("message", "-") if errs else "data=%s" % str(body.get("data"))[:50])[:65]


for round_no in (1, 2, 3):
    st, read_body = gql(READ)
    invitation_id = ""
    if isinstance(read_body, dict):
        rows = (read_body.get("data") or {}).get("findWorkspaceInvitations") or []
        if rows:
            invitation_id = str((rows[0] or {}).get("id"))[:8]
    st_a, body_a = gql(MUT)
    st_b, body_b = gql(MUT)
    st_c, body_c = gql(MUT)
    print("round %d after-read: %s | 2nd: %s | 3rd: %s | 4th: %s | invitation=%s" % (
        round_no, msg(body_a), msg(body_b), msg(body_c), msg(gql(MUT)[1]), invitation_id))
