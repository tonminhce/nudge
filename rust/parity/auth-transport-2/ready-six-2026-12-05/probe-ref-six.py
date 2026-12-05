#!/usr/bin/env python3
"""Reference half of the six ready rows.

Read-only wherever the reference itself is read-only. The mutation probes are
invalid by construction (dead uuids, unroutable role) so nothing persists, and
the row census is taken before and after each family to prove that.
"""
import json
import subprocess
import time

CREDS = json.load(open("/tmp/nudge-ref-creds.json"))
TOKEN = json.load(open("/tmp/nudge-at-carrier-ref-token.json"))["accessToken"]
BASE = CREDS["origin"].rstrip("/")
DEAD = "00000000-0000-4000-8000-000000000000"
FUTURE = "2099-01-01T00:00:00.000Z"


def gql(query, variables=None):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    proc = subprocess.run(
        ["curl", "-s", "--max-time", "45", BASE + "/metadata",
         "-H", "content-type: application/json", "-H", "origin: " + CREDS["origin"],
         "-H", "authorization: Bearer " + TOKEN, "-d", json.dumps(payload)],
        capture_output=True, text=True, check=True)
    return json.loads(proc.stdout)


def shape(body):
    if not isinstance(body, dict):
        return str(body)[:220]
    if body.get("errors"):
        e = body["errors"][0]
        ext = e.get("extensions") or {}
        return "errors[0].message=%r code=%s path=%s" % (
            e.get("message", "")[:120], ext.get("code"), e.get("path"))
    return "data=%s" % json.dumps(body.get("data"))[:220]


print("REF %s token_len=%d" % (time.strftime("%Y-%m-%dT%H:%MZ", time.gmtime()), len(TOKEN)))

print("\n=== carrier type shapes (introspection, read-only) ===")
for tn in ("ApiKey", "ApiKeyToken", "SendInvitations", "WorkspaceInvitation", "TwoFactorAuthenticationRecoveryStatus",
           "TwoFactorAuthenticationBackupCodeStatus", "DeleteTwoFactorAuthenticationMethod"):
    body = gql('{ __type(name: "%s") { kind name fields(includeDeprecated:true) '
               '{ name type { kind name ofType { kind name ofType { kind name } } } } } }' % tn)
    t = (body.get("data") or {}).get("__type")
    if not t:
        print("%-46s %s" % (tn, shape(body)))
        continue

    def nm(x, d=0):
        if not x or d > 4:
            return "?"
        return x.get("name") or nm(x.get("ofType"), d + 1)
    print("%-46s kind=%s fields=%s" % (tn, t["kind"],
          [(f["name"], nm(f["type"])) for f in (t.get("fields") or [])]))

print("\n=== input object shapes (so the mutation payloads are the reference's own) ===")
for tn in ("CreateApiKeyInput", "RevokeApiKeyInput", "GetApiKeyInput"):
    body = gql('{ __type(name: "%s") { kind inputFields { name type { kind name ofType { kind name } } } } }' % tn)
    t = (body.get("data") or {}).get("__type")
    if not t:
        print("%-22s %s" % (tn, shape(body)))
        continue

    def nm2(x):
        return x.get("name") or ((x.get("ofType") or {}).get("name")) or x.get("kind")
    print("%-22s %s" % (tn, [(f["name"], nm2(f["type"])) for f in (t.get("inputFields") or [])]))

print("\n=== api-key family ===")
print("before apiKeys      ", shape(gql("{ apiKeys { id name } }")))
print("createApiKey deadRole", shape(gql(
    'mutation($r: UUID!) { createApiKey(input: {name: "at-probe", expiresAt: "%s", '
    'roleId: $r}) { id name } }' % FUTURE,
    {"r": DEAD})))
print("revokeApiKey deadId ", shape(gql(
    'mutation($i: UUID!) { revokeApiKey(input: {id: $i}) { id revokedAt } }', {"i": DEAD})))
print("revokeApiKey noInput", shape(gql("mutation { revokeApiKey(input: {}) { id } }")))
print("genApiKeyToken dead ", shape(gql(
    'mutation($i: UUID!) { generateApiKeyToken(apiKeyId: $i, expiresAt: "%s") { token } }' % FUTURE,
    {"i": DEAD})))
print("after apiKeys       ", shape(gql("{ apiKeys { id name } }")))

print("\n=== invitation family ===")
print("before findWorkspaceInvitations", shape(gql("{ findWorkspaceInvitations { id email roleId expiresAt } }")))
print("deleteWorkspaceInvitation dead ", shape(gql(
    'mutation($t: String!) { deleteWorkspaceInvitation(appTokenId: $t) }', {"t": "dead-token-value"})))
print("sendInvitations empty          ", shape(gql(
    "mutation { sendInvitations(emails: []) { success errors result { id email } } }")))
print("resendWorkspaceInvitation dead ", shape(gql(
    'mutation($t: String!) { resendWorkspaceInvitation(appTokenId: $t) { success errors } }',
    {"t": "dead-token-value"})))
print("after findWorkspaceInvitations ", shape(gql("{ findWorkspaceInvitations { id email roleId expiresAt } }")))

print("\n=== otp family ===")
print("backupCodeStatus        ", shape(gql(
    "{ twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }")))
print("deleteMethod deadId     ", shape(gql(
    'mutation($i: UUID!) { deleteTwoFactorAuthenticationMethod('
    'twoFactorAuthenticationMethodId: $i) { success } }', {"i": DEAD})))
print("recoveryStatus          ", shape(gql(
    "{ twoFactorAuthenticationRecoveryStatus { __typename } }")))

print("\n=== REST premise for the same capabilities (POST) ===")
for path in ("/auth/api-keys", "/auth/api-keys/token", "/auth/api-keys/revoke",
             "/auth/workspace-invitations/delete", "/auth/otp/backup-codes/status",
             "/auth/otp/method/delete"):
    proc = subprocess.run(
        ["curl", "-s", "-o", "/dev/null", "-w", "%{http_code}", "--max-time", "20",
         "-X", "POST", BASE + path, "-H", "content-type: application/json",
         "-H", "authorization: Bearer " + TOKEN, "-d", "{}"],
        capture_output=True, text=True, check=True)
    print("REF POST %-40s http=%s" % (path, proc.stdout))
