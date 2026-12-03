"""Two-sided capture of the 19 public auth roots answered on /metadata with no token.

Replays the parked auth-transport probe's dead-identifier documents (a nonexistent email, an
all-zero uuid, an 8-char token, a 16-char invite hash) so the reference stops at its first guard
and no row can be written. Adds the sub-field selections the frontend actually sends and the
positive cases, where each side joins with its OWN live-read invite hash, so a stub node is
distinguishable from a real resolver answer on both the hit and the miss.

usage: probe-public-roots.py <out-prefix> <ref-host:3001> <port-base> [ref-token] [port-token]
"""

import json
import re
import sys
import urllib.error
import urllib.request
from datetime import date

EXACT = "exact"
SHAPE = "shape"

CASES = [
    ("checkUserExists", 'query{checkUserExists(email:"{email}"){exists}}', EXACT),
    ("checkWorkspaceInviteHashIsValid",
     'query{checkWorkspaceInviteHashIsValid(inviteHash:"0123456789abcdef"){isValid}}', EXACT),
    ("checkWorkspaceInviteHashIsValid short hash",
     'query{checkWorkspaceInviteHashIsValid(inviteHash:"deadbeef"){isValid}}', EXACT),
    ("checkWorkspaceInviteHashIsValid empty hash",
     'query{checkWorkspaceInviteHashIsValid(inviteHash:""){isValid}}', EXACT),
    ("checkWorkspaceInviteHashIsValid without the argument",
     'query{checkWorkspaceInviteHashIsValid{isValid}}', EXACT),
    ("emailPasswordResetLink",
     'mutation{emailPasswordResetLink(email:"{email}"){__typename}}', EXACT),
    ("findWorkspaceFromInviteHash",
     'query{findWorkspaceFromInviteHash(inviteHash:"0123456789abcdef"){id}}', EXACT),
    ("findWorkspaceFromInviteHash short hash",
     'query{findWorkspaceFromInviteHash(inviteHash:"deadbeef"){id}}', EXACT),
    ("findWorkspaceFromInviteHash empty hash",
     'query{findWorkspaceFromInviteHash(inviteHash:""){id}}', EXACT),
    ("findWorkspaceFromInviteHash without the argument",
     'query{findWorkspaceFromInviteHash{id}}', EXACT),
    ("getAuthTokensFromLoginToken",
     'mutation{getAuthTokensFromLoginToken(loginToken:"deadbeef",origin:"{origin}"){__typename}}',
     EXACT),
    ("getAuthTokensFromOTP",
     'mutation{getAuthTokensFromOTP(otp:"000000",loginToken:"deadbeef",origin:"{origin}"){__typename}}',
     EXACT),
    ("getAuthTokensFromSSOExchangeToken",
     'mutation{getAuthTokensFromSSOExchangeToken(ssoExchangeToken:"deadbeef"){__typename}}', EXACT),
    ("getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
     'mutation{getAuthTokensFromTwoFactorAuthenticationRecoveryCode('
     'recoveryCode:"AAAA-BBBB-CCCC-DDDD",loginToken:"deadbeef",origin:"{origin}"){__typename}}',
     EXACT),
    ("getAuthorizationUrlForSSO",
     'mutation{getAuthorizationUrlForSSO(input:{identityProviderId:"{uuid}"}){__typename}}', EXACT),
    ("getLoginTokenFromCredentials",
     'mutation{getLoginTokenFromCredentials(email:"{email}",password:"deadbeef",'
     'origin:"{origin}"){__typename}}', EXACT),
    ("renewToken", 'mutation{renewToken(appToken:"deadbeef"){__typename}}', EXACT),
    ("signIn", 'mutation{signIn(email:"{email}",password:"deadbeef"){__typename}}', EXACT),
    ("signOut", 'mutation{signOut}', EXACT),
    ("signUp", 'mutation{signUp(email:"{email}",password:"deadbeef"){__typename}}', EXACT),
    ("signUpInWorkspace",
     'mutation{signUpInWorkspace(email:"{email}",password:"deadbeef",workspaceId:"{uuid}"){__typename}}',
     EXACT),
    ("updatePasswordViaResetToken",
     'mutation{updatePasswordViaResetToken(passwordResetToken:"deadbeef",'
     'newPassword:"deadbeef"){__typename}}', EXACT),
    ("validatePasswordResetToken",
     'query{validatePasswordResetToken(passwordResetToken:"deadbeef"){email hasPassword id}}', EXACT),
    ("verifyEmailAndGetLoginToken",
     'mutation{verifyEmailAndGetLoginToken(emailVerificationToken:"deadbeef",email:"{email}",'
     'origin:"{origin}"){__typename}}', EXACT),
    ("verifyEmailAndGetWorkspaceAgnosticToken",
     'mutation{verifyEmailAndGetWorkspaceAgnosticToken(emailVerificationToken:"deadbeef",'
     'email:"{email}"){__typename}}', EXACT),
    ("CONTROL checkWorkspaceSubdomainAvailability",
     'query{checkWorkspaceSubdomainAvailability(subdomain:"deadbeef"){__typename}}', EXACT),
    ("CONTROL getWorkspaceCreationDefaults", 'query{getWorkspaceCreationDefaults{__typename}}', EXACT),
    ("FIELD checkWorkspaceInviteHashIsValid",
     'query{checkWorkspaceInviteHashIsValid(inviteHash:"0123456789abcdef"){isValid __typename}}',
     EXACT),
    ("FIELD findWorkspaceFromInviteHash",
     'query{findWorkspaceFromInviteHash(inviteHash:"0123456789abcdef"){id name}}', EXACT),
    ("FIELD validatePasswordResetToken",
     'query{validatePasswordResetToken(passwordResetToken:"deadbeef"){email hasPassword id}}', EXACT),
    ("ALIAS signIn", 'mutation{login:signIn(email:"{email}",password:"deadbeef"){__typename}}', EXACT),
    ("ALIAS findWorkspaceFromInviteHash",
     'query{join:findWorkspaceFromInviteHash(inviteHash:"0123456789abcdef"){id}}', EXACT),
    # Each side joins with its own live-read invite hash, so only the shape is comparable.
    ("POSITIVE checkWorkspaceInviteHashIsValid",
     'query{checkWorkspaceInviteHashIsValid(inviteHash:"{live_hash}"){isValid}}', SHAPE),
    ("POSITIVE findWorkspaceFromInviteHash",
     'query{findWorkspaceFromInviteHash(inviteHash:"{live_hash}")'
     '{id displayName logo allowImpersonation}}', SHAPE),
]

DEAD_EMAIL = "probe+deadbeef@example.invalid"
DEAD_UUID = "00000000-0000-4000-8000-000000000000"
DEAD_ORIGIN = "http://localhost:3000"
CHECKED = ["http", "kind", "code", "subCode", "extensionKeys", "message",
           "userFriendlyMessage", "dataIsNull", "dataKeys", "node"]
SHAPE_CHECKED = ["http", "kind", "code", "subCode", "extensionKeys", "dataIsNull", "shape"]


def post(base, headers, query):
    request = urllib.request.Request(
        base + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={**headers, "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=25) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except Exception as error:  # noqa: BLE001 - a transport failure is still a row
        return 0, json.dumps({"unreachable": str(error)}).encode()


def token_of(path):
    data = json.load(open(path))
    token = data.get("token") or data.get("accessToken")
    origin = data.get("origin") or ""
    return token, re.sub(r"^https?://", "", origin)


def summarize(body):
    out = {key: None for key in ("http", "kind", "code", "subCode", "extensionKeys",
                                 "message", "userFriendlyMessage", "dataIsNull",
                                 "dataKeys", "node", "shape", "raw")}
    try:
        payload = json.loads(body)
    except Exception:  # noqa: BLE001
        out["raw"] = body.decode("utf8", "replace")[:400]
        out["kind"] = "RAW"
        return out
    out["kind"] = "ERR" if "errors" in payload else "DATA"
    data = payload.get("data")
    out["dataIsNull"] = data is None
    out["dataKeys"] = sorted(data.keys()) if isinstance(data, dict) else None
    if isinstance(data, dict):
        nodes = [v for v in data.values() if isinstance(v, dict)]
        node = nodes[0] if len(nodes) == 1 else data
        out["node"] = node
        out["shape"] = {key: type(value).__name__ for key, value in sorted(node.items())} \
            if isinstance(node, dict) else type(node).__name__
    if "errors" in payload:
        first = payload["errors"][0]
        ext = first.get("extensions") or {}
        out["code"] = ext.get("code")
        out["subCode"] = ext.get("subCode")
        out["extensionKeys"] = ",".join(sorted(ext))
        out["message"] = first.get("message")
        out["userFriendlyMessage"] = ext.get("userFriendlyMessage")
    return out


def render(row):
    if row["kind"] == "ERR":
        return ("ERR code=%s subCode=%s ext=%s msg=%s friendly=%s data=%s"
                % (row["code"], row["subCode"], row["extensionKeys"],
                   json.dumps(row["message"], ensure_ascii=False),
                   json.dumps(row["userFriendlyMessage"], ensure_ascii=False),
                   "null" if row["dataIsNull"] else row["dataKeys"]))
    return "DATA %s" % json.dumps(row["node"], sort_keys=True, ensure_ascii=False)


def live_hash(label, base, headers, token):
    if not token:
        return None
    status, body = summarize_with_status(base, headers, "{currentWorkspace{inviteHash}}", token)
    payload = json.loads(body) if status else {}
    data = payload.get("data") or {}
    workspace = data.get("currentWorkspace") or {}
    value = workspace.get("inviteHash")
    print("%s live invite hash read: http=%s present=%s"
          % (label, status, bool(value)))
    return value


def summarize_with_status(base, headers, query, token):
    merged = {**headers}
    if token:
        merged["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        base + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={**merged, "Content-Type": "application/json"},
    )
    try:
        with urllib.request.urlopen(request, timeout=25) as response:
            return response.status, response.read()
    except Exception as error:  # noqa: BLE001
        return 0, json.dumps({"unreachable": str(error)}).encode()


def fill(query, live):
    out = (query.replace("{email}", DEAD_EMAIL)
           .replace("{uuid}", DEAD_UUID)
           .replace("{origin}", DEAD_ORIGIN))
    if "{live_hash}" in out:
        out = out.replace("{live_hash}", live or "0123456789abcdef")
    return out


def main():
    prefix, ref_host, port_base = sys.argv[1], sys.argv[2], sys.argv[3]
    ref_token_path = sys.argv[4] if len(sys.argv) > 4 else None
    port_token_path = sys.argv[5] if len(sys.argv) > 5 else None
    ref_token, ref_origin = token_of(ref_token_path) if ref_token_path else (None, ref_host)
    port_token, _ = token_of(port_token_path) if port_token_path else (None, None)
    ref_host = ref_host or ref_origin
    sides = [("REFERENCE", "http://127.0.0.1:3001", {"Host": ref_host}, ref_token),
             ("PORT", port_base, {}, port_token)]
    rows = {}
    lines = [
        "# Anonymous /metadata answers for the 19 upstream PublicEndpointGuard auth roots,",
        f"# captured {date.today()}. Reference :3001 (Host {ref_host}) vs port {port_base}.",
        "# repro: python3 rust/parity/meta-converge/auth-roots-227/probe-public-roots.py \\",
        "#   rust/parity/meta-converge/auth-roots-227/public-roots-two-sided \\",
        "#   <ref-host:3001> http://127.0.0.1:<port> <ref-token.json> <port-token.json>",
        "# No case sends an Authorization header; the token files are used only to read each",
        "# side's own inviteHash for the POSITIVE rows, and that value is masked below.",
        "# The reference is read-only: every document carries either a dead identifier or a",
        "# read of the invite hash, so no resolver can write a row.",
        "",
    ]
    secrets = []
    for label, base, headers, token in sides:
        live = live_hash(label, base, headers, token)
        if live:
            secrets.append(live)
        rows[label] = {}
        lines.append(f"== {label} /metadata (no Authorization header)")
        for name, query, mode in CASES:
            full = fill(query, live)
            status, body = post(base, headers, full)
            row = summarize(body)
            row["http"] = status
            row["mode"] = mode
            row["query"] = full
            rows[label][name] = row
            lines.append(f"  {name}")
            lines.append(f"    query: {full}")
            lines.append(f"    http={status} -> {render(row)}")
        lines.append("")

    matched = 0
    lines.append("== VERDICT (reference vs port)")
    for name, _, mode in CASES:
        ref, port = rows["REFERENCE"][name], rows["PORT"][name]
        checked = SHAPE_CHECKED if mode == SHAPE else CHECKED
        same = all(ref.get(f) == port.get(f) for f in checked)
        matched += same
        lines.append(f'  {"MATCH" if same else "DIFF"}  [{mode}] {name}')
        if not same:
            for f in checked:
                if ref.get(f) != port.get(f):
                    lines.append(f"      {f}: ref={ref.get(f)!r} port={port.get(f)!r}")
    lines.append("")
    lines.append(f"cases={len(CASES)} matched={matched}")

    def mask(text):
        for secret in secrets:
            text = text.replace(secret, "<live-invite-hash-masked>")
        return text

    with open(prefix + ".json", "w") as handle:
        handle.write(mask(json.dumps(rows, indent=1, sort_keys=True)))
    text = mask("\n".join(lines))
    with open(prefix + ".txt", "w") as handle:
        handle.write(text + "\n")
    print(text)


if __name__ == "__main__":
    main()
