import json
import sys
import urllib.error
import urllib.request
from datetime import date

REFERENCE_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
DEAD_EMAIL = "probe+deadbeef@example.invalid"
DEAD_UUID = "00000000-0000-4000-8000-000000000000"
DEAD_ORIGIN = "http://localhost:3000"

PROBES = [
    ("checkUserExists", 'query{checkUserExists(email:"{email}"){exists}}'),
    ("checkWorkspaceInviteHashIsValid",
     'query{checkWorkspaceInviteHashIsValid(inviteHash:"0123456789abcdef"){isValid}}'),
    ("emailPasswordResetLink",
     'mutation{emailPasswordResetLink(email:"{email}"){__typename}}'),
    ("findWorkspaceFromInviteHash",
     'query{findWorkspaceFromInviteHash(inviteHash:"0123456789abcdef"){id}}'),
    ("findWorkspaceFromInviteHash short hash",
     'query{findWorkspaceFromInviteHash(inviteHash:"deadbeef"){id}}'),
    ("getAuthTokensFromLoginToken",
     'mutation{getAuthTokensFromLoginToken(loginToken:"deadbeef",origin:"{origin}"){__typename}}'),
    ("getAuthTokensFromOTP",
     'mutation{getAuthTokensFromOTP(otp:"000000",loginToken:"deadbeef",origin:"{origin}"){__typename}}'),
    ("getAuthTokensFromSSOExchangeToken",
     'mutation{getAuthTokensFromSSOExchangeToken(ssoExchangeToken:"deadbeef"){__typename}}'),
    ("getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
     'mutation{getAuthTokensFromTwoFactorAuthenticationRecoveryCode('
     'recoveryCode:"AAAA-BBBB-CCCC-DDDD",loginToken:"deadbeef",origin:"{origin}"){__typename}}'),
    ("getAuthorizationUrlForSSO",
     'mutation{getAuthorizationUrlForSSO(input:{identityProviderId:"{uuid}"}){__typename}}'),
    ("getLoginTokenFromCredentials",
     'mutation{getLoginTokenFromCredentials(email:"{email}",password:"deadbeef",'
     'origin:"{origin}"){__typename}}'),
    ("renewToken", 'mutation{renewToken(appToken:"deadbeef"){__typename}}'),
    ("signIn", 'mutation{signIn(email:"{email}",password:"deadbeef"){__typename}}'),
    ("signOut", 'mutation{signOut}'),
    ("signUp", 'mutation{signUp(email:"{email}",password:"deadbeef"){__typename}}'),
    ("signUpInWorkspace",
     'mutation{signUpInWorkspace(email:"{email}",password:"deadbeef",workspaceId:"{uuid}"){__typename}}'),
    ("updatePasswordViaResetToken",
     'mutation{updatePasswordViaResetToken(passwordResetToken:"deadbeef",'
     'newPassword:"deadbeef"){__typename}}'),
    ("validatePasswordResetToken",
     'query{validatePasswordResetToken(passwordResetToken:"deadbeef"){email hasPassword id}}'),
    ("verifyEmailAndGetLoginToken",
     'mutation{verifyEmailAndGetLoginToken(emailVerificationToken:"deadbeef",email:"{email}",'
     'origin:"{origin}"){__typename}}'),
    ("verifyEmailAndGetWorkspaceAgnosticToken",
     'mutation{verifyEmailAndGetWorkspaceAgnosticToken(emailVerificationToken:"deadbeef",'
     'email:"{email}"){__typename}}'),
    ("CONTROL checkWorkspaceSubdomainAvailability",
     'query{checkWorkspaceSubdomainAvailability(subdomain:"deadbeef"){__typename}}'),
    ("CONTROL getWorkspaceCreationDefaults",
     'query{getWorkspaceCreationDefaults{__typename}}'),
]


def fill(query):
    return (
        query.replace("{email}", DEAD_EMAIL)
        .replace("{uuid}", DEAD_UUID)
        .replace("{origin}", DEAD_ORIGIN)
    )


def answer(raw):
    try:
        payload = json.loads(raw)
    except Exception:
        return "RAW " + raw.decode("utf8", "replace")[:200]
    if "errors" in payload:
        first = payload["errors"][0]
        keys = sorted(first.get("extensions", {}).keys())
        return (
            "ERR " + json.dumps(first.get("message"), ensure_ascii=False)
            + " | ext=" + ",".join(keys)
            + " | code=" + str(first.get("extensions", {}).get("code"))
            + " | subCode=" + str(first.get("extensions", {}).get("subCode"))
        )
    return "DATA " + json.dumps(payload.get("data"), sort_keys=True)


def post(base, headers, query):
    request = urllib.request.Request(
        base + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={**headers, "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except Exception as error:
        return 0, str(error).encode()


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "both"
    port = sys.argv[2] if len(sys.argv) > 2 else "3000"
    stamp = sys.argv[3] if len(sys.argv) > 3 else "before"
    raw_store = {}
    sides = []
    if which in ("both", "reference"):
        sides.append(("REFERENCE", "http://127.0.0.1:3001", {"Host": REFERENCE_HOST}, "reference"))
    if which in ("both", "port"):
        sides.append(("PORT", f"http://127.0.0.1:{port}", {}, f"port-{stamp}"))
    lines = [
        "# Anonymous /metadata answers for the 19 upstream PublicEndpointGuard auth roots,",
        f"# captured {date.today()}. Reference :3001 (Host {REFERENCE_HOST}) vs port :{port}.",
        "# repro: python3 rust/parity/auth-transport/probe-roots.py both",
        "# The reference is READ-ONLY: every probe carries a dead identifier (nonexistent",
        "# email, all-zero uuid, 8-char token, 16-char invite hash) so it stops at the first",
        "# guard and no resolver row can be written.",
        "# The two CONTROL probes are the auth roots upstream puts behind",
        "# AccessPolicyGuard(WORKSPACE_CREATION_ACCESS_POLICY) instead of PublicEndpointGuard",
        "# (auth.resolver.ts:724 and :732), so the reference is expected to gate them.",
        "",
    ]
    for label, base, headers, store_key in sides:
        lines.append(f"== {label} /metadata (no Authorization header)")
        raw_store[store_key] = {}
        for name, query in PROBES:
            full = fill(query)
            status, body = post(base, headers, full)
            lines.append(f"  {name}")
            lines.append(f"    query: {full}")
            lines.append(f"    http={status} -> {answer(body)}")
            try:
                raw_store[store_key][name] = {
                    "query": full,
                    "http": status,
                    "payload": json.loads(body),
                }
            except Exception:
                raw_store[store_key][name] = {
                    "query": full,
                    "http": status,
                    "raw": body.decode("utf8", "replace"),
                }
        lines.append("")
    text = "\n".join(lines)
    text_path = (
        "rust/parity/auth-transport/public-roots.txt"
        if which == "both"
        else f"rust/parity/auth-transport/public-roots-port-{stamp}.txt"
    )
    with open(text_path, "w") as handle:
        handle.write(text)
    for store_key, payload in raw_store.items():
        with open(f"rust/parity/auth-transport/public-roots-{store_key}.json", "w") as handle:
            json.dump(payload, handle, indent=1, sort_keys=True)
    print(text)


if __name__ == "__main__":
    main()
