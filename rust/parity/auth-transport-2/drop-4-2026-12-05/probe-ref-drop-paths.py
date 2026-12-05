#!/usr/bin/env python3
"""Reference half of the pair for the routes this batch proposes to drop.

Read-only by construction: every REST leg is sent ANONYMOUSLY, so a path the reference serves answers
401/400 and a path it does not serve answers 404 `Cannot <VERB> <path>`. Neither can write a row. The
GraphQL legs are introspection plus argument-shape refusals (an id that cannot resolve), so no accepted
mutation is possible either.
"""
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"
PATHS = [
    ("/auth/sign-out", "POST"),
    ("/auth/sign-out", "GET"),
    ("/auth/api-keys", "POST"),
    ("/auth/api-keys", "GET"),
    ("/auth/api-keys/token", "POST"),
    ("/auth/api-keys/revoke", "POST"),
    ("/auth/workspace-invitations", "POST"),
    ("/auth/workspace-invitations", "GET"),
    ("/auth/workspace-invitations/delete", "POST"),
    ("/auth/otp/recovery/tokens", "POST"),
    ("/auth/otp/backup-codes", "POST"),
    ("/auth/otp/backup-codes/status", "GET"),
    ("/auth/otp/method/delete", "POST"),
    ("/auth/otp/tokens", "POST"),
    ("/auth/otp/verify", "POST"),
    ("/auth/workspace-invitations/accept", "POST"),
]
ROOTS = [
    "signOut",
    "createApiKey",
    "generateApiKeyToken",
    "revokeApiKey",
    "sendInvitations",
    "findWorkspaceInvitations",
    "deleteWorkspaceInvitation",
    "twoFactorAuthenticationBackupCodeStatus",
    "regenerateBackupCodes",
    "revokeTfaMethod",
    "twoFactorAuthToken",
    "recoveryTokens",
]


def call(query, variables=None):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    req = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps(payload).encode(),
        headers={"content-type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()
    except Exception as e:  # noqa: BLE001
        return "ERR", str(e)[:120]


print("=== REST: anonymous probe (404 = the reference does not serve it) ===")
for path, method in PATHS:
    req = urllib.request.Request(
        REF + path,
        data=b"{}" if method == "POST" else None,
        headers={"content-type": "application/json"},
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            print("%-4s %-42s http=%s body=%s" % (method, path, r.status, r.read().decode()[:90].replace("\n", " ")))
    except urllib.error.HTTPError as e:
        print("%-4s %-42s http=%s body=%s" % (method, path, e.code, e.read().decode()[:90].replace("\n", " ")))
    except Exception as e:  # noqa: BLE001
        print("%-4s %-42s ERR %s" % (method, path, str(e)[:80]))

print("\n=== Mutation roots declared by the reference (introspection, anonymous) ===")
q = ('{ __type(name: "Mutation") { fields { name args { name type { kind name ofType { kind name } } } } } }')
st, body = call(q)
try:
    fields = json.loads(body)["__type"]["fields"]
    by_name = {f["name"]: f for f in fields}
    for root in ROOTS:
        f = by_name.get(root)
        if not f:
            print("%-42s DECLARED=no" % root)
            continue
        args = ",".join(
            "%s:%s" % (a["name"], (a["type"].get("name") or (a["type"].get("ofType") or {}).get("name") or a["type"]["kind"]))
            for a in f["args"]
        )
        print("%-42s DECLARED=yes args=[%s]" % (root, args))
except Exception as e:  # noqa: BLE001
    print("INTROSPECT http=%s err=%s body=%s" % (st, str(e)[:80], body[:200].replace("\n", " ")))

print("\n=== Query roots ===")
st, body = call('{ __type(name: "Query") { fields { name } } }')
try:
    names = sorted(f["name"] for f in json.loads(body)["__type"]["fields"])
    for root in ("findWorkspaceInvitations", "twoFactorAuthenticationBackupCodeStatus", "getRoles", "currentUser"):
        print("%-42s on Query: %s" % (root, "yes" if root in names else "no"))
except Exception as e:  # noqa: BLE001
    print("INTROSPECT http=%s err=%s" % (st, str(e)[:80]))
