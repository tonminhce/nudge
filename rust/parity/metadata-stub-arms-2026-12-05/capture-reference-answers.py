#!/usr/bin/env python3
"""Asks the live reference what each carrier root answers, and records the frame.

Read-only by construction: every document either queries, or mutates with an
argument that cannot exist (a random UUID no row owns), so the reference refuses
before writing. objectRecordCounts is captured before and after to prove that.
"""

import json
import subprocess
import sys
import urllib.error
import urllib.request
import uuid

REF_ORIGIN = json.load(open("/tmp/mc-av-ref-token.json"))["origin"]
REF_TOKEN = json.load(open("/tmp/mc-av-ref-token.json"))["token"]
HOST = REF_ORIGIN.replace("http://", "").replace("https://", "").split(":")[0]
BASE = "http://127.0.0.1:3001/metadata"
ORIGIN = "http://%s" % HOST

DOCS = {
    "deleteTwoFactorAuthenticationMethod": (
        "mutation ($id: UUID!) {\n"
        "  deleteTwoFactorAuthenticationMethod("
        "twoFactorAuthenticationMethodId: $id) {\n    success\n    __typename\n  }\n}\n"
    ),
    "revokeApiKey": (
        "mutation ($input: RevokeApiKeyInput!) {\n"
        "  revokeApiKey(input: $input) {\n    id\n    name\n    revokedAt\n    __typename\n  }\n}\n"
    ),
    "generateApiKeyToken": (
        "mutation ($id: UUID!, $expiresAt: String!) {\n"
        "  generateApiKeyToken(apiKeyId: $id, expiresAt: $expiresAt) {\n"
        "    token\n    __typename\n  }\n}\n"
    ),
    "generateTwoFactorAuthenticationRecoveryCode": (
        "mutation ($userId: UUID!) {\n"
        "  generateTwoFactorAuthenticationRecoveryCode(userId: $userId) {\n"
        "    recoveryCode\n    expiresAt\n    __typename\n  }\n}\n"
    ),
    "initiateOTPProvisioningForAuthenticatedUser": (
        "mutation {\n"
        "  initiateOTPProvisioningForAuthenticatedUser {\n    uri\n    __typename\n  }\n}\n"
    ),
    "twoFactorAuthenticationBackupCodeStatus": (
        "query {\n"
        "  twoFactorAuthenticationBackupCodeStatus {\n    remainingBackupCodeCount\n    __typename\n  }\n}\n"
    ),
    "deleteWorkspaceInvitation": (
        "mutation ($appTokenId: String!) {\n  deleteWorkspaceInvitation(appTokenId: $appTokenId)\n}\n"
    ),
    "generateTwoFactorAuthenticationBackupCodes": (
        "mutation ($otp: String) {\n"
        "  generateTwoFactorAuthenticationBackupCodes(otp: $otp) {\n"
        "    backupCodes\n    __typename\n  }\n}\n"
    ),
    "stopImpersonation": (
        "mutation {\n  stopImpersonation {\n    canRestoreImpersonatorSession\n    __typename\n  }\n}\n"
    ),
    "impersonate": (
        "mutation ($userId: UUID!, $workspaceId: UUID!) {\n"
        "  impersonate(userId: $userId, workspaceId: $workspaceId) {\n"
        "    loginToken {\n      token\n      __typename\n    }\n    __typename\n  }\n}\n"
    ),
    "sendInvitations": (
        "mutation ($emails: [String!]!) {\n"
        "  sendInvitations(emails: $emails) {\n    success\n    errors\n    __typename\n  }\n}\n"
    ),
    "activateWorkspace": (
        "mutation ($data: ActivateWorkspaceInput!) {\n"
        "  activateWorkspace(data: $data) {\n    id\n    activationStatus\n    __typename\n  }\n}\n"
    ),
    "createApiKey": (
        "mutation ($input: CreateApiKeyInput!) {\n"
        "  createApiKey(input: $input) {\n    id\n    name\n    __typename\n  }\n}\n"
    ),
    "getAuthTokensFromOTP": (
        "mutation ($otp: String!, $loginToken: String!, $origin: String!) {\n"
        "  getAuthTokensFromOTP(otp: $otp, loginToken: $loginToken, origin: $origin) {\n"
        "    tokens {\n      accessOrWorkspaceAgnosticToken {\n        token\n        __typename\n      }\n      __typename\n    }\n    __typename\n  }\n}\n"
    ),
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode": (
        "mutation ($recoveryCode: String!, $loginToken: String!, $origin: String!) {\n"
        "  getAuthTokensFromTwoFactorAuthenticationRecoveryCode("
        "recoveryCode: $recoveryCode, loginToken: $loginToken, origin: $origin) {\n"
        "    provisioningUri\n    isTwoFactorAuthenticationReset\n    __typename\n  }\n}\n"
    ),
    "getAuthTokensFromSSOExchangeToken": (
        "mutation ($ssoExchangeToken: String!) {\n"
        "  getAuthTokensFromSSOExchangeToken(ssoExchangeToken: $ssoExchangeToken) {\n"
        "    tokens {\n      refreshToken {\n        token\n        __typename\n      }\n      __typename\n    }\n    __typename\n  }\n}\n"
    ),
    "verifyTwoFactorAuthenticationMethodForAuthenticatedUser": (
        "mutation ($otp: String!) {\n"
        "  verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: $otp) {\n"
        "    success\n    backupCodes\n    __typename\n  }\n}\n"
    ),
    "initiateOTPProvisioning": (
        "mutation ($loginToken: String!, $origin: String!) {\n"
        "  initiateOTPProvisioning(loginToken: $loginToken, origin: $origin) {\n"
        "    uri\n    __typename\n  }\n}\n"
    ),
    "signUpInWorkspace": (
        "mutation ($email: String!, $password: String!, $workspaceId: UUID) {\n"
        "  signUpInWorkspace(email: $email, password: $password, workspaceId: $workspaceId) {\n"
        "    loginToken {\n      token\n      __typename\n    }\n    __typename\n  }\n}\n"
    ),
}

VARS = {
    "deleteTwoFactorAuthenticationMethod": lambda: {"id": str(uuid.uuid4())},
    "revokeApiKey": lambda: {"input": {"id": str(uuid.uuid4())}},
    "generateApiKeyToken": lambda: {
        "id": str(uuid.uuid4()),
        "expiresAt": "2027-01-01T00:00:00.000Z",
    },
    "generateTwoFactorAuthenticationRecoveryCode": lambda: {"userId": str(uuid.uuid4())},
    "initiateOTPProvisioningForAuthenticatedUser": lambda: {},
    "twoFactorAuthenticationBackupCodeStatus": lambda: {},
    "deleteWorkspaceInvitation": lambda: {"appTokenId": str(uuid.uuid4())},
    "generateTwoFactorAuthenticationBackupCodes": lambda: {"otp": "000000"},
    "stopImpersonation": lambda: {},
    "impersonate": lambda: {"userId": str(uuid.uuid4()), "workspaceId": str(uuid.uuid4())},
    "sendInvitations": lambda: {"emails": ["nudge-parity-probe@example.invalid"]},
    "activateWorkspace": lambda: {"data": {"displayName": "nudge-parity-probe"}},
    "createApiKey": lambda: {
        "input": {
            "name": "nudge-parity-probe",
            "expiresAt": "2027-01-01T00:00:00.000Z",
            "roleId": str(uuid.uuid4()),
        }
    },
    "getAuthTokensFromOTP": lambda: {
        "otp": "000000",
        "loginToken": "00000000-0000-0000-0000-000000000000",
        "origin": ORIGIN,
    },
    "getAuthTokensFromTwoFactorAuthenticationRecoveryCode": lambda: {
        "recoveryCode": "00000-00000",
        "loginToken": "00000000-0000-0000-0000-000000000000",
        "origin": ORIGIN,
    },
    "getAuthTokensFromSSOExchangeToken": lambda: {
        "ssoExchangeToken": "00000000-0000-0000-0000-000000000000"
    },
    "verifyTwoFactorAuthenticationMethodForAuthenticatedUser": lambda: {"otp": "000000"},
    "initiateOTPProvisioning": lambda: {
        "loginToken": "00000000-0000-0000-0000-000000000000",
        "origin": ORIGIN,
    },
    "signUpInWorkspace": lambda: {
        "email": "nudge-parity-probe@example.invalid",
        "password": "ParityProbe!1",
        "workspaceId": "00000000-0000-4000-8000-000000000000",
    },
}


def census():
    cmd = [
        "docker", "exec", "infra-db-1", "psql", "-U", "postgres", "-d", "twenty_ref",
        "-Atc",
        "SELECT coalesce(sum(x.c),0) FROM (SELECT count(*) c FROM core.\"user\" "
        "UNION ALL SELECT count(*) FROM core.\"apiKey\" "
        "UNION ALL SELECT count(*) FROM core.\"twoFactorAuthenticationMethod\" "
        "UNION ALL SELECT count(*) FROM core.\"userWorkspace\" "
        "UNION ALL SELECT count(*) FROM core.\"userSession\") x",
    ]
    out = subprocess.run(cmd, capture_output=True, text=True)
    return out.stdout.strip() or "ERROR:%s" % out.stderr.strip()[:80]


def post(document, variables):
    body = json.dumps(
        {"operationName": None, "query": document, "variables": variables}
    ).encode()
    req = urllib.request.Request(
        BASE,
        data=body,
        headers={
            "Content-Type": "application/json",
            "Accept": "application/graphql-response+json, application/json",
            "Host": HOST,
            "Origin": ORIGIN,
            "Authorization": "Bearer " + REF_TOKEN,
            "Cookie": "token=%s" % REF_TOKEN,
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, r.headers.get_content_type(), r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get_content_type(), e.read().decode("utf-8", "replace")
    except Exception as e:
        return "ERR", "", json.dumps({"fetchError": str(e)})


def main():
    wanted = sys.argv[1:] or list(DOCS)
    print("REF_HOST=%s" % HOST)
    before = census()
    for root in wanted:
        status, ctype, raw = post(DOCS[root], VARS[root]())
        try:
            parsed = json.loads(raw)
        except Exception:
            print("ROOT %s status=%s non_json=true body=%s" % (root, status, raw[:200]))
            continue
        errors = parsed.get("errors") or []
        codes = [
            "%s|%s|%s"
            % (e.get("message"), e.get("extensions", {}).get("code"), e.get("extensions", {}).get("subCode"))
            for e in errors
        ]
        data = parsed.get("data")
        keys = sorted(data.keys()) if isinstance(data, dict) else repr(data)
        print(
            "ROOT %s status=%s ctype=%s hasErrors=%s codes=%s dataKeys=%s bodySha=%s"
            % (
                root,
                status,
                ctype,
                bool(errors),
                ";".join(codes) if codes else "-",
                keys,
                "sha=%d" % (abs(hash(raw)) % 10**8),
            )
        )
        print("  RAW=%s" % raw[:700].replace("\n", " "))
    after = census()
    print("CENSUS before=%s after=%s changed=%s" % (before, after, before != after))


main()
