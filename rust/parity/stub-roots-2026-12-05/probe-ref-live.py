"""Two-sided probe: the 18 carriers against the reference (anonymous, inert args).

Nothing here authenticates, so no reference row can be written. The point is the
refusal contract: which roots the reference guards with UNAUTHENTICATED and which
it parses first (so a missing/typed argument is what comes back).
"""

import json
import sys
import urllib.error
import urllib.request

REF = json.load(open("/tmp/nudge-ref-creds.json"))
REF_HOST = REF["origin"].split("://", 1)[1]
REF_TOKEN = json.load(open("/tmp/ref-token-creds.json"))["token"]

UUID_ZERO = "00000000-0000-4000-8000-000000000001"

CASES = [
    ("initiateOTPProvisioning", "mutation", "loginToken: \"bogus\", origin: \"http://localhost:3001\"", "uri"),
    ("initiateOTPProvisioningForAuthenticatedUser", "mutation", "", "uri"),
    ("verifyTwoFactorAuthenticationMethodForAuthenticatedUser", "mutation", "otp: \"000000\"", "success backupCodes"),
    ("getAuthTokensFromOTP", "mutation", "otp: \"000000\", loginToken: \"bogus\", origin: \"http://localhost:3001\"", "tokens { accessOrWorkspaceAgnosticToken { token expiresAt } }"),
    ("getAuthTokensFromTwoFactorAuthenticationRecoveryCode", "mutation", "recoveryCode: \"AAAAAA\", loginToken: \"bogus\", origin: \"http://localhost:3001\"", "tokens { accessOrWorkspaceAgnosticToken { token } } provisioningUri isTwoFactorAuthenticationReset"),
    ("generateTwoFactorAuthenticationBackupCodes", "mutation", "otp: \"000000\"", "backupCodes"),
    ("twoFactorAuthenticationBackupCodeStatus", "query", "", "remainingBackupCodeCount"),
    ("deleteTwoFactorAuthenticationMethod", "mutation", "twoFactorAuthenticationMethodId: \"%s\"" % UUID_ZERO, "success"),
    ("generateTwoFactorAuthenticationRecoveryCode", "mutation", "userId: \"%s\"" % UUID_ZERO, "recoveryCode expiresAt"),
    ("createApiKey", "mutation", "input: {name: \"zz-probe\", expiresAt: \"1970-01-01T00:00:00.000Z\", roleId: \"%s\"}" % UUID_ZERO, "id name revokedAt"),
    ("generateApiKeyToken", "mutation", "apiKeyId: \"%s\", expiresAt: \"1970-01-01T00:00:00.000Z\"" % UUID_ZERO, "token"),
    ("revokeApiKey", "mutation", "input: {id: \"%s\"}" % UUID_ZERO, "id revokedAt"),
    ("getApiKeyRoles", "query", "", "id label"),
    ("impersonate", "mutation", "userId: \"%s\", workspaceId: \"%s\"" % (UUID_ZERO, UUID_ZERO), "loginToken { token }"),
    ("stopImpersonation", "mutation", "", "canRestoreImpersonatorSession"),
    ("activateWorkspace", "mutation", "data: {displayName: \"zz-probe\"}", "id displayName activationStatus"),
    ("getAuthorizationUrlForSSO", "mutation", "input: {identityProviderId: \"%s\"}" % UUID_ZERO, "authorizationURL id type"),
    ("getAuthTokensFromSSOExchangeToken", "mutation", "ssoExchangeToken: \"bogus\"", "tokens { accessOrWorkspaceAgnosticToken { token } }"),
    ("deleteWorkspaceInvitation", "mutation", "appTokenId: \"%s\"" % UUID_ZERO, "__typename"),
]

# A bearer token plus a live workspace makes these able to commit; the reference
# is read-only, so they are only ever probed anonymously.
SKIP_FOR_WRITE_RISK = ["activateWorkspace", "createApiKey", "generateApiKeyToken"]


def scalar_root(name):
    return name in ("deleteWorkspaceInvitation",)


def gq(endpoint, query, token=None):
    headers = {"Content-Type": "application/json", "Host": REF_HOST}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(
        "http://127.0.0.1:3001" + endpoint,
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=90) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        return {"httpError": e.code, "body": e.read().decode("utf-8", "replace")[:400]}


def summarise(label, doc):
    if "httpError" in doc:
        return "%-24s http=%s %s" % (label, doc["httpError"], doc["body"][:120])
    errors = doc.get("errors") or []
    if errors:
        e = errors[0]
        ext = e.get("extensions") or {}
        return "error=%s subCode=%s msg=%s" % (
            ext.get("code"), ext.get("subCode"), (e.get("message") or "")[:150])
    data = doc.get("data") or {}
    return "DATA " + json.dumps(data, sort_keys=True)[:200]


def main():
    # The anonymous pass cannot write: no credential reaches the resolver. The
    # bearer pass is opt-in because an accepted mutation persists on the
    # reference, so it only runs behind an explicit argument and with a census.
    authed = "--authed" in sys.argv[1:]
    out = []
    for name, kind, args, sel in CASES:
        if not authed and name in SKIP_FOR_WRITE_RISK:
            continue
        call = "%s(%s)" % (name, args) if args else name
        if scalar_root(name):
            query = "%s { %s }" % (kind, call)
        else:
            query = "%s { %s { %s } }" % (kind, call, sel)
        anon = summarise("anon", gq("/metadata", query))
        auth = summarise("auth", gq("/metadata", query, REF_TOKEN)) if authed else "skipped"
        out.append({"root": name, "kind": kind, "args": args, "selection": sel,
                    "anonymous": anon, "authenticated": auth})
        print("%-52s anon: %s" % (name, anon), flush=True)
        print("%-52s auth: %s" % ("", auth), flush=True)
    json.dump(out, open("/tmp/ref-stub-roots-probe.json", "w"), indent=1, sort_keys=True)
    print("PROBE_DONE")


if __name__ == "__main__":
    main()
