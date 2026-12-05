#!/usr/bin/env python3
"""Read-only reference legs for the appTokenId error contract.

The row filed in ../resend-error-contract-2026-12-05/ROW.md needs the reference's answer for an
appTokenId that is not a uuid at all. The earlier capture only proved the reference's refusal of a
well-formed but dead uuid, so claiming BAD_USER_INPUT for the malformed case would have been an
inference, not a measurement.

Everything sent here is invalid by construction: a non-uuid string cannot resolve to an invitation row,
so no write is possible. The probe still counts invitations before and after, because an accepted
mutation on the reference persists rows that nobody can undo.
"""
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
TOKEN = json.load(open("/tmp/skill-plane-ref-token.json"))["token"]
DEAD = "00000000-dead-4000-8000-0000-000000000000"


def gql(query, variables=None):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    req = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps(payload).encode(),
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


def ext(body):
    errs = (body.get("errors") or []) if isinstance(body, dict) else []
    e = (errs[0].get("extensions") or {}) if errs else {}
    return (e.get("code"), e.get("subCode"),
            (errs[0].get("message", "-") if errs else "-")[:90])


def count():
    """How many invitations the reference can see, as an integrity counter around the mutations."""
    st, body = gql("query { findWorkspaceInvitations { id email } }")
    if isinstance(body, dict) and body.get("data"):
        node = body["data"].get("findWorkspaceInvitations")
        return "http=%s rows=%s" % (st, len(node) if isinstance(node, list) else str(node)[:60])
    return "http=%s shape=%s code=%s" % (st, str(body)[:70].replace("\n", " "), ext(body)[0])


print("TOKEN len=%d" % len(TOKEN))
print("COUNT before  %s" % count())

for root, arg in (("resendWorkspaceInvitation", DEAD), ("deleteWorkspaceInvitation", DEAD)):
    st, body = gql('mutation { %s(appTokenId: "%s") { success errors } }' % (root, arg))
    print("%-28s dead-uuid   http=%s code=%s sub=%s msg=%s" % (root, st, *ext(body)))

for root in ("resendWorkspaceInvitation", "deleteWorkspaceInvitation"):
    st, body = gql('mutation { %s(appTokenId: "not-a-uuid") { success errors } }' % root)
    print("%-28s non-uuid    http=%s code=%s sub=%s msg=%s" % (root, st, *ext(body)))

st, body = gql('mutation { resendWorkspaceInvitation(appTokenId: 12345) { success errors } }')
print("%-28s int-arg     http=%s code=%s sub=%s msg=%s" % ("resendWorkspaceInvitation", st, *ext(body)))

st, body = gql('mutation { resendWorkspaceInvitation(appTokenId: null) { success errors } }')
print("%-28s null-arg    http=%s code=%s sub=%s msg=%s" % ("resendWorkspaceInvitation", st, *ext(body)))

print("COUNT after   %s" % count())
