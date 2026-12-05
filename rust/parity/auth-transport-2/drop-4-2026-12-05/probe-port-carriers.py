#!/usr/bin/env python3
"""Port half of the api-key / invitation / otp carrier contract, measured on a live boot.

The metadata plane answers HTTP 200 for every outcome, so a leg that moves off REST cannot keep its
decision in the status code any more — the code that used to be 201/403/400 now lives in
extensions.code. This captures what the port actually writes there for each converted leg so the script
asserts the measured frame instead of a guessed one, and so "rejected" legs still prove a refusal.

Reads /tmp/nudge-parity-creds.json for the token rather than hardcoding one, and mints its own keys so it
never depends on rows another run left behind.
"""
import json
import time
import urllib.error
import urllib.request
import uuid

BASE = "http://127.0.0.1:3000"


def raw(path, payload, token=None):
    headers = {"content-type": "application/json"}
    if token:
        headers["authorization"] = "Bearer " + token
    req = urllib.request.Request(BASE + path, data=json.dumps(payload).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode())
    except Exception as e:  # noqa: BLE001
        return "ERR", {"error": str(e)[:160]}


# The parity credential file names an account in a workspace the ledger instrument owns, and a peer lane
# recreates nudge_ui_parity without warning (observed 2026-12-05, mid-suite). So this probe signs up its own
# workspace over the REST route that stays registered, and reads nothing from another run's rows.
SUFFIX = str(int(time.time()))
PROBE_EMAIL = "drop4-probe-%s@nudge.test" % SUFFIX
PROBE_PASSWORD = "SuperSecret123"

st, body = raw(
    "/auth/sign-up",
    {
        "email": PROBE_EMAIL,
        "password": PROBE_PASSWORD,
        "workspaceDisplayName": "Drop4 Probe",
        "subdomain": "drop4-probe-%s" % SUFFIX,
    },
)
tokens = (body or {}).get("accessToken") or ((body.get("tokens") or {}).get("accessToken") or {}).get("token") or ""
login = (body or {}).get("loginToken") or ""
workspace_id = (body or {}).get("workspaceId") or ""
if not tokens and login:
    st2, body2 = raw("/auth/tokens", {"loginToken": login, "workspaceId": workspace_id})
    tokens = body2.get("accessToken") or ((body2.get("tokens") or {}).get("accessToken") or {}).get("token") or ""
    workspace_id = workspace_id or body2.get("workspaceId") or ""
TOKEN = tokens or ""
print("sign-up http=%s token_acquired=%s workspace=%s" % (st, bool(TOKEN), str(workspace_id)[:8]))


def gql(query, variables=None, token=None):
    payload = {"query": query}
    if variables is not None:
        payload["variables"] = variables
    return raw("/metadata", payload, token=TOKEN if token is None else token)



def frame(body):
    errs = body.get("errors") or []
    if not errs:
        return "NO_ERROR", "", ""
    e = errs[0]
    ext = e.get("extensions") or {}
    return ext.get("code", ""), ext.get("subCode", ""), e.get("message", "")[:100]


print("=== who am I ===")
st, body = gql("query { currentUser { email } }")
print("currentUser http=%s code=%s email=%s" % (st, frame(body)[0], (body.get("data") or {}).get("currentUser")))

print("\n=== roles: find the Admin role id ===")
st, body = gql("query { getRoles { id label } }")
roles = ((body.get("data") or {}).get("getRoles")) or []
admin = next((r["id"] for r in roles if r.get("label") == "Admin"), str(uuid.uuid4()))
print("getRoles http=%s rows=%s admin=%s" % (st, len(roles), admin[:8]))

plus = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(time.time() + 365 * 86400))
past = "2020-01-01T00:00:00Z"

print("\n=== createApiKey ===")
st, body = gql(
    'mutation($i: CreateApiKeyInput!) { createApiKey(input: $i) { id name expiresAt } }',
    {"i": {"name": "probe-ok", "expiresAt": plus, "roleId": admin}},
)
code, sub, msg = frame(body)
created = (body.get("data") or {}).get("createApiKey") or {}
print("valid       http=%s code=%s/%s msg=%s node=%s" % (st, code, sub, msg, json.dumps(created)[:90]))
key_id = created.get("id", "")

st, body = gql(
    'mutation($i: CreateApiKeyInput!) { createApiKey(input: $i) { id } }',
    {"i": {"name": "probe-expired", "expiresAt": past, "roleId": admin}},
)
code, sub, msg = frame(body)
expired_id = ((body.get("data") or {}).get("createApiKey") or {}).get("id", "")
print("expired key http=%s code=%s/%s msg=%s node=%s" % (st, code, sub, msg, json.dumps(body.get("data"))[:90]))

st, body = gql(
    'mutation($i: CreateApiKeyInput!) { createApiKey(input: $i) { id } }',
    {"i": {"name": "probe-badrole", "expiresAt": plus, "roleId": str(uuid.uuid4())}},
)
print("dead roleId http=%s frame=%s data=%s" % (st, frame(body), json.dumps(body.get("data"))[:60]))

st, body = gql(
    'mutation($i: CreateApiKeyInput!) { createApiKey(input: $i) { id } }',
    {"i": {"name": "probe-anon", "expiresAt": plus, "roleId": admin}},
    token="",
)
print("no token    http=%s frame=%s" % (st, frame(body)))

print("\n=== generateApiKeyToken ===")
for label, kid, exp in (
    ("ok", key_id, plus),
    ("expired key", expired_id, plus),
    ("dead id", str(uuid.uuid4()), plus),
):
    st, body = gql(
        'mutation($k: UUID!, $e: String!) { generateApiKeyToken(apiKeyId: $k, expiresAt: $e) { token } }',
        {"k": kid, "e": exp},
    )
    has_token = bool(((body.get("data") or {}).get("generateApiKeyToken") or {}).get("token"))
    print("%-12s http=%s frame=%s token_present=%s" % (label, st, frame(body), has_token))

print("\n=== revokeApiKey ===")
for label, kid in (("live key", key_id), ("dead id", str(uuid.uuid4()))):
    st, body = gql(
        'mutation($i: RevokeApiKeyInput!) { revokeApiKey(input: $i) { id name revokedAt } }',
        {"i": {"id": kid}},
    )
    print("%-8s http=%s frame=%s data=%s" % (label, st, frame(body), json.dumps(body.get("data"))[:110]))

print("\n=== a revoked key used against getRoles ===")
if key_id:
    st, body = gql(
        'mutation($k: UUID!, $e: String!) { generateApiKeyToken(apiKeyId: $k, expiresAt: $e) { token } }',
        {"k": key_id, "e": plus},
    )
    print("mint after revoke http=%s frame=%s" % (st, frame(body)))
st, body = gql("query { getRoles { id } }")
print("getRoles with user token http=%s rows=%d" % (st, len(((body.get("data") or {}).get("getRoles")) or [])))

print("\n=== twoFactorAuthenticationBackupCodeStatus (no 2fa enrolled) ===")
st, body = gql("query { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }")
print("http=%s frame=%s data=%s" % (st, frame(body), json.dumps(body.get("data"))[:90]))

print("\n=== deleteTwoFactorAuthenticationMethod with a dead uuid ===")
st, body = gql(
    'mutation($m: UUID!) { deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: $m) { success } }',
    {"m": str(uuid.uuid4())},
)
print("http=%s frame=%s data=%s" % (st, frame(body), json.dumps(body.get("data"))[:90]))

print("\n=== deleteWorkspaceInvitation with a dead uuid ===")
st, body = gql('mutation($t: String!) { deleteWorkspaceInvitation(appTokenId: $t) }', {"t": str(uuid.uuid4())})
print("http=%s frame=%s data=%s" % (st, frame(body), json.dumps(body.get("data"))[:90]))
st, body = gql('mutation($t: String!) { deleteWorkspaceInvitation(appTokenId: $t) }', {"t": "dead-token-value"})
print("malformed  http=%s frame=%s data=%s" % (st, frame(body), json.dumps(body.get("data"))[:90]))

print("\n=== the dropped REST paths now 404 (raw, both planes) ===")
for path, method in (
    ("/auth/api-keys", "POST"),
    ("/auth/api-keys/token", "POST"),
    ("/auth/api-keys/revoke", "POST"),
    ("/auth/workspace-invitations/delete", "POST"),
    ("/auth/otp/backup-codes/status", "GET"),
    ("/auth/otp/method/delete", "POST"),
):
    req = urllib.request.Request(
        BASE + path,
        data=b"{}" if method == "POST" else None,
        headers={"content-type": "application/json"},
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            pcode, pbody = r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        pcode, pbody = e.code, e.read().decode()
    except Exception as e:  # noqa: BLE001
        pcode, pbody = "ERR", str(e)[:100]
    req = urllib.request.Request(
        "http://127.0.0.1:3001" + path,
        data=b"{}" if method == "POST" else None,
        headers={"content-type": "application/json"},
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            rcode, rbody = r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        rcode, rbody = e.code, e.read().decode()
    except Exception as e:  # noqa: BLE001
        rcode, rbody = "ERR", str(e)[:100]
    print(
        "%-4s %-40s port=%s ref=%s body_match=%s"
        % (method, path, pcode, rcode, "YES" if pbody == rbody else "NO port=%s ref=%s" % (pbody[:70], rbody[:70]))
    )
