#!/usr/bin/env python3
"""Reference frames for the remaining carrier legs, so no pin in the DB test is source-derived.

Every payload here is invalid by construction (an OTP no factor accepts, a user id no row owns) or is
a plain read, so nothing can be written. `activateWorkspace` is deliberately NOT probed: its payload is
not invalid by construction, so re-firing it against the read-only reference would be a violation even
if it turns out to refuse.
"""

import json
import urllib.request

CREDS = "/tmp/ref-token-mc2.json"
FLAT = "http://127.0.0.1:3001/metadata"
NIL = "00000000-0000-0000-0000-000000000000"


def call(query):
    doc = json.load(open(CREDS))
    if isinstance(doc, list):
        doc = doc[0]
    req = urllib.request.Request(
        FLAT,
        data=json.dumps({"query": query}).encode(),
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + doc["token"],
            "host": doc["origin"].split("://", 1)[1],
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=25) as resp:
        out = json.load(resp)
    return out, doc


CASES = [
    ("findWorkspaceInvitations", "query{ findWorkspaceInvitations { id email roleId expiresAt } }"),
    (
        "verify2fa_bad_otp",
        'mutation{ verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: "000000")'
        " { success backupCodes } }",
    ),
    (
        "generate2fa_backup_codes_bad_otp",
        'mutation{ generateTwoFactorAuthenticationBackupCodes(otp: "000000") { backupCodes } }',
    ),
    (
        "generate2fa_recovery_code_nil_user",
        'mutation{ generateTwoFactorAuthenticationRecoveryCode(userId: "%s", otp: "000000")'
        " { recoveryCode expiresAt } }" % NIL,
    ),
]

_, creds = call("query{ __typename }")
for label, q in CASES:
    doc, _ = call(q)
    errs = doc.get("errors") or []
    ext = (errs[0].get("extensions") if errs else None) or {}
    print(f"REF_FRAME {label} keys={json.dumps(sorted(ext.keys()))} code={ext.get('code')} "
          f"subCode={ext.get('subCode')}")
    print("   extensions=" + json.dumps(ext, sort_keys=True)[:260])
    print("   message=" + json.dumps((errs[0].get("message") if errs else None))[:120])
    print("   data=" + json.dumps(doc.get("data"))[:160])
