#!/usr/bin/env python3
"""Enumerate the argument contract of the carrier roots the sign-up migration needs, on the
reference only, using the validation-frame oracle: a missing required arg names itself, an unknown
arg name is rejected, a known arg with the wrong scalar type gives a different error. Nothing here
reaches a resolver, so nothing writes; each mutation body is invalid by construction. Tokens are
never printed.

  python3 arg-contract-oracle.py <out-file>
"""
import json
import sys
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
CREDS = "/tmp/nudge-ref-creds.json"
OUT = sys.argv[1] if len(sys.argv) > 1 else "/tmp/arg-contract-oracle.txt"

CANDIDATES = {
    "signUp": ["email", "password", "locale", "workspaceDisplayName", "workspaceName", "captchaToken",
               "verifyEmailRedirectPath", "affiliatePartnerName", "input", "origin"],
    "signUpInNewWorkspace": ["workspaceName", "workspaceDisplayName", "checkUserExistsRedirectPath",
                             "hosting", "captchaToken", "input"],
    "updateWorkspace": ["input", "id", "displayName", "newDisplayName", "allowMemberPublicOutput"],
    "getAuthTokensFromLoginToken": ["loginToken", "origin", "captchaToken"],
}
# One unrelated type name per root, to see which union members the schema admits.
FRAGMENTS = {
    "signUp": ["AvailableWorkspacesAndAccessTokens", "ApiKeyDenied", "AuthTokensAndWorkspace"],
    "signUpInNewWorkspace": ["SignUp", "AvailableWorkspacesAndAccessTokens", "ApiKeyDenied"],
    "updateWorkspace": ["Workspace", "ApiError"],
    "getAuthTokensFromLoginToken": ["AuthTokens", "AuthTokensAndWorkspace", "ApiKeyDenied"],
}

lines = []
token = json.load(open(CREDS)).get("token", "") if __import__("os").path.exists(CREDS) else ""


def gql(query):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(
        REF + "/metadata",
        data=body,
        headers={"content-type": "application/json", "authorization": "Bearer " + token},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            return r.status, json.loads(r.read().decode("utf-8", "replace"))
    except urllib.error.HTTPError as e:
        try:
            return e.code, json.loads(e.read().decode("utf-8", "replace"))
        except Exception:  # noqa: BLE001
            return e.code, {}
    except Exception as exc:  # noqa: BLE001
        return None, {"transport": type(exc).__name__}


def codes(payload):
    out = []
    for err in payload.get("errors") or []:
        ext = err.get("extensions") or {}
        out.append("%s%s: %s" % (ext.get("code", "-"), "/" + ext["subCode"] if ext.get("subCode") else "",
                                 (err.get("message") or "")[:150]))
    return out


lines.append("# reference carrier-root arg contract, validation-frame oracle, %s" % __import__("time").strftime("%FT%TZ"))
lines.append("# oracle: Unknown argument = arg absent | is required = arg present+required | "
             "cannot represent = arg present, wrong type | Field X doesn't exist = root absent")
for root, args in CANDIDATES.items():
    # a. required-arg report
    st, payload = gql("mutation { %s { __typename } }" % root)
    lines.append("\n%s  no-args -> %s %s" % (root, st, " | ".join(codes(payload))[:400]))
    # b. per-arg type probe: give the arg a wrong-typed value, see if the schema knows the name
    for arg in args:
        st, payload = gql('mutation { %s(%s: 12345) { __typename } }' % (root, arg))
        msgs = " | ".join(codes(payload))
        known = "Unknown argument" not in msgs
        lines.append("   arg %-28s known=%-5s %s" % (arg, known, msgs[:230]))
    # c. union members admitted by the return type
    for frag in FRAGMENTS.get(root, []):
        st, payload = gql('mutation { %s(email: "a@b.co", password: "x") { ... on %s { __typename } } }'
                          % (root, frag)) if root == "signUp" else \
            gql('mutation { %s { ... on %s { __typename } } }' % (root, frag))
        lines.append("   frag %-28s %s" % (frag, (" | ".join(codes(payload)) or "ACCEPTED")[:230]))

text = "\n".join(lines) + "\n"
open(OUT, "w").write(text)
print(text)
