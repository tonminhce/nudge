#!/usr/bin/env python3
"""Reference INPUT-object field oracle, read-only.

No token is sent, so a field the type defines passes validation and stops at the auth guard
(UNAUTHENTICATED, nothing written), while a field the type does not define is rejected during
validation. That asymmetry names the fields without ever reaching a resolver.

  python3 ref-input-field-oracle.py > ref-input-fields-2026-12-06.txt
"""
import json
import time
import urllib.request

REF = "http://127.0.0.1:3001"
CAND = ["name", "displayName", "workspaceDisplayName", "workspaceName", "checkUserExistsRedirectPath",
        "hosting", "captchaToken", "verifyEmailRedirectPath", "affiliatePartnerName", "locale",
        "email", "password", "inviteHash", "workspaceId", "allowMemberPublicOutput", "newDisplayName",
        "domain", "customDomain", "defaultAvatarKey", "isReadOnly"]
ROOTS = [("SignUpInNewWorkspaceInput", "signUpInNewWorkspace", "input"),
         ("UpdateWorkspaceInput", "updateWorkspace", "data"),
         ("SignUpWorkspaceInviteInput", "signUpInWorkspace", "input")]


def gql(query):
    req = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={"content-type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=10) as resp:
            return json.loads(resp.read().decode("utf-8", "replace"))
    except Exception as exc:  # noqa: BLE001
        return {"errors": [{"message": type(exc).__name__}]}


def verdict(payload):
    for err in payload.get("errors") or []:
        ext = err.get("extensions") or {}
        msg = err.get("message") or ""
        if "is not defined by type" in msg:
            return "ABSENT"
        if "Missing authentication token" in msg:
            return "KNOWN (auth guard stopped it, no write)"
        return "OTHER %s: %s" % (ext.get("code", "-"), msg[:90])
    return "NO AUTH GUARD HIT: " + json.dumps(payload.get("data"))[:80]


print("# reference input-object field oracle %s" % time.strftime("%FT%TZ"))
print("# ABSENT = validation rejects the field | KNOWN = validation passed, auth guard refused, "
      "no row written")
for typ, root, arg in ROOTS:
    print("\n== %s via Mutation.%s(%s:)" % (typ, root, arg))
    for field in CAND:
        out = verdict(gql('mutation { %s(%s: {%s: "x"}) { __typename } }' % (root, arg, field)))
        if not out.startswith("ABSENT"):
            print("   %-30s %s" % (field, out))
