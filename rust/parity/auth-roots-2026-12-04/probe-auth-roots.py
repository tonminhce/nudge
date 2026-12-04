#!/usr/bin/env python3
"""Two-sided probe for the auth roots this lane wires.

Every document is invalid BY CONSTRUCTION (a token or id that cannot verify, or an input the
reference's own scalar guards refuse), so neither plane can persist a row from this battery. The
script prints the status line, the first error code/message, and the keys of any data node, so a
stub answer and a real resolver answer are distinguishable in the capture. It never prints a token.

An `activateWorkspace(data:{displayName:"x"})` case was in this battery and is gone: the reference
answered it with data rather than an error, so the payload was not invalid by construction. A
read-only follow-up (`currentWorkspace { displayName activationStatus }`) showed the workspace still
`My Workspace` / `ACTIVE`, i.e. the mutation is idempotent on an already-active workspace, but a
probe that depends on that is not safe to keep here.
"""
import json
import sys
import urllib.request

CASES = [
    (
        "renewToken",
        'mutation { renewToken(appToken: "not-a-real-refresh-token") { tokens { '
        'accessOrWorkspaceAgnosticToken { token expiresAt } refreshToken { token expiresAt } } } }',
    ),
    (
        "getAuthTokensFromSSOExchangeToken",
        'mutation { getAuthTokensFromSSOExchangeToken(ssoExchangeToken: "bogus") { tokens { '
        'accessOrWorkspaceAgnosticToken { token } } } }',
    ),
    (
        "generateApiKeyToken",
        'mutation { generateApiKeyToken(apiKeyId: "00000000-0000-4000-8000-000000000000", '
        'expiresAt: "2030-01-01T00:00:00.000Z") { token } }',
    ),
    (
        "revokeApiKey",
        'mutation { revokeApiKey(input: { id: "00000000-0000-4000-8000-000000000000" }) { id } }',
    ),
    (
        "createApiKey",
        'mutation { createApiKey(input: { name: "probe", expiresAt: '
        '"2030-01-01T00:00:00.000Z", roleId: "00000000-0000-4000-8000-000000000000" }) { id } }',
    ),
    (
        "signUp",
        'mutation { signUp(email: "not-an-email", password: "short") { availableWorkspaces { '
        'availableWorkspacesForSignIn { id } } } }',
    ),
    (
        "emailPasswordResetLink",
        'mutation { emailPasswordResetLink(email: "not-an-email") { success } }',
    ),
    (
        "validatePasswordResetToken",
        'query { validatePasswordResetToken(passwordResetToken: "bogus") { id } }',
    ),
    (
        "impersonate",
        'mutation { impersonate(userId: "00000000-0000-4000-8000-000000000000", '
        'workspaceId: "00000000-0000-4000-8000-000000000000") { loginToken { token } } }',
    ),
    (
        "stopImpersonation",
        'mutation { stopImpersonation { canRestoreImpersonatorSession } }',
    ),
    (
        "apiKey",
        'query { apiKey(input: { id: "00000000-0000-4000-8000-000000000000" }) { id name } }',
    ),
    (
        "apiKeys",
        'query { apiKeys { id } }',
    ),
    (
        "currentWorkspace",
        'query { currentWorkspace { id displayName } }',
    ),
]


def describe(answer, raw_status):
    data = answer.get("data")
    errors = answer.get("errors") or []
    first = errors[0] if errors else {}
    extensions = first.get("extensions") or {}
    keys = "-"
    if isinstance(data, dict):
        keys = ",".join(sorted(data.keys())) or "(empty)"
        for name, node in data.items():
            if isinstance(node, dict):
                keys = "%s[%s]" % (keys, ",".join(sorted(node.keys())))
    return "http=%s data_keys=%s code=%s message=%s" % (
        raw_status,
        keys,
        extensions.get("code") or first.get("code") or "-",
        (first.get("message") or "-").replace("\n", " ")[:120],
    )


def main():
    token_file, plane = sys.argv[1], sys.argv[2]
    data = json.load(open(token_file))
    token, origin = data["token"], data["origin"].split("://", 1)[1]
    base = sys.argv[3]
    for name, document in CASES:
        if name == "currentWorkspace" and plane == "/metadata":
            pass
        body = json.dumps({"query": document}).encode()
        req = urllib.request.Request(base + plane, data=body, method="POST")
        req.add_header("Content-Type", "application/json")
        req.add_header("Authorization", "Bearer " + token)
        req.add_header("Host", origin)
        try:
            with urllib.request.urlopen(req, timeout=30) as resp:
                status, payload = resp.status, resp.read().decode()
        except urllib.error.HTTPError as error:
            status, payload = error.code, error.read().decode()
        except Exception as error:  # noqa: BLE001
            print("%-38s transport-error=%s" % (name, error))
            continue
        try:
            answer = json.loads(payload)
        except json.JSONDecodeError:
            print("%-38s http=%s non-json=%s" % (name, status, payload[:80]))
            continue
        print("%-38s %s" % (name, describe(answer, status)))


main()
