import json, urllib.request, urllib.error, re

creds = json.load(open("/tmp/ref-token-creds.json"))
origin = creds["origin"]
token = creds["token"]
host = origin.split("://", 1)[1]
tail = host.split(".localhost", 1)[1]
api = "http://127.0.0.1" + tail

Q = ("query{ __schema { queryType { fields { name args { name type { kind name "
     "ofType { kind name ofType { name } } } } } } "
     "mutationType { fields { name args { name type { kind name ofType { kind name "
     "ofType { name } } } } } } } }")

OPS = ["checkUserExists", "signUp", "getLoginTokenFromCredentials",
       "getAuthTokensFromLoginToken", "renewToken", "signOut", "currentUser",
       "createApiKey", "generateApiKeyToken", "revokeApiKey",
       "verifyEmailAndGetLoginToken", "resendEmailVerificationToken",
       "emailPasswordResetLink", "validatePasswordResetToken",
       "updatePasswordViaResetToken", "sendInvitations", "findWorkspaceInvitations",
       "resendWorkspaceInvitation", "deleteWorkspaceInvitation", "signUpInWorkspace",
       "checkWorkspaceInviteHashIsValid", "findWorkspaceFromInviteHash",
       "initiateOTPProvisioning", "initiateOTPProvisioningForAuthenticatedUser",
       "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
       "getAuthTokensFromOTP", "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
       "generateTwoFactorAuthenticationBackupCodes",
       "twoFactorAuthenticationBackupCodeStatus", "deleteTwoFactorAuthenticationMethod",
       "generateTwoFactorAuthenticationRecoveryCode", "activateWorkspace",
       "impersonate", "stopImpersonation", "getAuthTokensFromSSOExchangeToken", "roles"]

result = {}
for plane in ("metadata", "graphql"):
    req = urllib.request.Request(
        api + "/" + plane,
        data=json.dumps({"query": Q}).encode(),
        headers={"Content-Type": "application/json", "Host": host,
                 "authorization": "Bearer " + token},
        method="POST")
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            raw = resp.read()
    except urllib.error.HTTPError as err:
        raw = err.read()
    doc = json.loads(raw)
    sch = (doc.get("data") or {}).get("__schema")
    if not sch:
        result[plane] = {"error": json.dumps(doc)[:300]}
        continue
    fields = {}
    for kind in ("queryType", "mutationType"):
        for f in (sch.get(kind) or {}).get("fields") or []:
            fields[f["name"]] = {"kind": kind,
                                 "args": [a["name"] for a in f.get("args") or []]}
    result[plane] = {"total": len(fields),
                     "ops": {op: fields[op] for op in OPS if op in fields}}

for plane, v in result.items():
    if "error" in v:
        print(plane, "ERROR", v["error"])
        continue
    print("=== %s: %d root fields" % (plane, v["total"]))
    for op, meta in v["ops"].items():
        print("   %-56s %s args=%s" % (op, meta["kind"].replace("Type", ""),
                                       ",".join(meta["args"])))
    missing = [o for o in OPS if o not in v["ops"]]
    print("   absent:", ", ".join(missing))
json.dump(result, open("/tmp/auth-ref-roots.json", "w"), indent=1)
