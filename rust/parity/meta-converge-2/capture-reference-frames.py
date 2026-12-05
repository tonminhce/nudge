#!/usr/bin/env python3
"""Read-only reference frame capture for the eleven metadata auth carriers.

Every payload is INVALID BY CONSTRUCTION (bogus tokens, zero uuids, a malformed
email, an empty input) so the reference refuses it without writing a row, and the
captured JSON is the reference's own refusal/behaviour frame. Nothing here sends
an Authorization bearer or a valid credential, so no carrier can mutate the
reference. Introspection is disabled on the reference, so behaviour frames come
from live operations, not __type.

Writes rust/parity/meta-converge-2/<root>/reference-frame.json plus a combined
reference-frames.json.

Usage: REF_HOST=ws-... python3 capture-reference-frames.py
"""
import json
import os
import pathlib
import urllib.request
import urllib.error

HOST = os.environ.get("REF_HOST", "ws-17jjf9u2w16ju9hkk0noxopgi")
URL = "http://127.0.0.1:3001/metadata"
OUT = pathlib.Path("rust/parity/meta-converge-2")

# root -> (operation-kind label, document). Selections are the reference's real
# return fields so an unexpected success still returns its shape, never a write.
CARRIERS = {
    "getAuthTokensFromOTP": (
        "mutation",
        'mutation { getAuthTokensFromOTP(otp: "000000", loginToken: "bogus-unsigned", '
        'origin: "http://localhost:3001") { tokens { accessOrWorkspaceAgnosticToken { token } } } }',
    ),
    "getAuthTokensFromSSOExchangeToken": (
        "mutation",
        'mutation { getAuthTokensFromSSOExchangeToken(ssoExchangeToken: "bogus") '
        '{ tokens { accessOrWorkspaceAgnosticToken { token } } } }',
    ),
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode": (
        "mutation",
        'mutation { getAuthTokensFromTwoFactorAuthenticationRecoveryCode(recoveryCode: "bogus", '
        'loginToken: "bogus-unsigned", origin: "http://localhost:3001") { isTwoFactorAuthenticationReset } }',
    ),
    "signUpInWorkspace": (
        "mutation",
        'mutation { signUpInWorkspace(email: "not-an-email", password: "x") '
        '{ loginToken { token } } }',
    ),
    "initiateOTPProvisioning": (
        "mutation",
        'mutation { initiateOTPProvisioning(loginToken: "bogus-unsigned", origin: "http://localhost:3001") { uri } }',
    ),
    "generateTwoFactorAuthenticationRecoveryCode": (
        "mutation",
        'mutation { generateTwoFactorAuthenticationRecoveryCode(userId: '
        '"00000000-0000-0000-0000-000000000000") { recoveryCode } }',
    ),
    "generateTwoFactorAuthenticationBackupCodes": (
        "mutation",
        'mutation { generateTwoFactorAuthenticationBackupCodes { backupCodes } }',
    ),
    "impersonate": (
        "mutation",
        'mutation { impersonate(userId: "00000000-0000-0000-0000-000000000000", '
        'workspaceId: "00000000-0000-0000-0000-000000000000") { loginToken { token } } }',
    ),
    "stopImpersonation": (
        "mutation",
        'mutation { stopImpersonation { canRestoreImpersonatorSession } }',
    ),
    "findWorkspaceInvitations": (
        "query",
        'query { findWorkspaceInvitations { edges { node { id email status } } } }',
    ),
    "activateWorkspace": (
        "mutation",
        'mutation { activateWorkspace(data: {}) { id activationStatus } }',
    ),
}


def post(document):
    body = json.dumps({"query": document}).encode()
    req = urllib.request.Request(URL, data=body, method="POST")
    req.add_header("Content-Type", "application/json")
    req.add_header("Host", HOST)
    try:
        with urllib.request.urlopen(req, timeout=8) as resp:
            status = resp.status
            headers = dict(resp.headers)
            payload = resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as exc:
        status = exc.code
        headers = dict(exc.headers)
        payload = exc.read().decode("utf-8", "replace")
    except Exception as exc:  # noqa: BLE001 - record transport failure as evidence
        return {"error": f"transport: {exc}"}
    cookies = headers.get("Set-Cookie")
    try:
        parsed = json.loads(payload)
    except json.JSONDecodeError:
        parsed = {"raw": payload}
    return {"status": status, "setCookie": cookies, "body": parsed}


def main():
    combined = {"refHost": HOST, "url": URL, "note": "read-only, invalid-by-construction payloads"}
    for root, (kind, document) in CARRIERS.items():
        d = OUT / root
        d.mkdir(parents=True, exist_ok=True)
        result = post(document)
        result["kind"] = kind
        result["document"] = document
        (d / "reference-frame.json").write_text(json.dumps(result, indent=2) + "\n")
        combined[root] = result
        body = result.get("body", {})
        err = (body.get("errors") or [{}])[0] if isinstance(body, dict) else {}
        print(
            f"{root}\thttp={result.get('status')}\t"
            f"code={err.get('code') or (err.get('extensions') or {}).get('code', '')}\t"
            f"msg={err.get('message', '')[:60]}\t"
            f"setCookie={'yes' if result.get('setCookie') else 'no'}"
        )
    (OUT / "reference-frames.json").write_text(json.dumps(combined, indent=2) + "\n")


if __name__ == "__main__":
    main()
