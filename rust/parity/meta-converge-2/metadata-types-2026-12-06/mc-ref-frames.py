#!/usr/bin/env python3
"""The exact `extensions` objects behind the four measured reference frames.

Printed as raw JSON because the pin has to assert the key SET and the friendly-message VALUE, not just
the two codes: `userFriendlyMessage` is a plain string on some reference classes and an object with
`{id, message}` on others, and that difference is the whole CO-1 claim.
"""

import json
import urllib.request

CREDS = "/tmp/ref-token-mc2.json"
FLAT = "http://127.0.0.1:3001/metadata"
NIL = "00000000-0000-0000-0000-000000000000"


def call(query, token=None):
    doc = json.load(open(CREDS))
    if isinstance(doc, list):
        doc = doc[0]
    req = urllib.request.Request(
        FLAT,
        data=json.dumps({"query": query}).encode(),
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + (token if token is not None else doc["token"]),
            "host": doc["origin"].split("://", 1)[1],
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=25) as resp:
        return json.load(resp), doc


_, creds = call("query{ __typename }")
ws = creds.get("workspaceId") or (creds.get("workspaces") or [None])[0]

CASES = [
    (
        "impersonate_nil_user",
        'mutation{ impersonate(userId: "%s", workspaceId: "%s")'
        " { loginToken { token expiresAt } workspace { id } } }" % (NIL, ws),
    ),
    (
        "stopImpersonation_not_impersonating",
        "mutation{ stopImpersonation { canRestoreImpersonatorSession } }",
    ),
    (
        "resendWorkspaceInvitation_nil_appToken",
        "mutation{ resendWorkspaceInvitation(appTokenId: \"%s\") { success errors } }" % NIL,
    ),
    ("expired_token", "query{ __typename }"),
]
for label, q in CASES:
    tok = "stale.value" if label == "expired_token" else None
    doc, _ = call(q, tok)
    errs = doc.get("errors") or []
    ext = (errs[0].get("extensions") if errs else None) or {}
    print(f"REF_FRAME {label}")
    print("   extensions=" + json.dumps(ext, sort_keys=True)[:300])
    print("   message=" + json.dumps((errs[0].get("message") if errs else None))[:140])
    print("   top_level_keys=" + json.dumps(sorted(doc.keys())))
    print("   data=" + json.dumps(doc.get("data"))[:120])
