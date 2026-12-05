#!/usr/bin/env python3
"""Root-existence probe for the reference, without introspection.

The reference disables GraphQL introspection (GRAPHQL_VALIDATION_FAILED on __type), so a field's
existence is read from the difference between two refusals: an undeclared root fails validation
(`Cannot query field`), a declared root gets past validation and fails at the guard instead
(UNAUTHENTICATED) or at argument coercion. Both are anonymous, so neither can write a row.
"""
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"

# name -> (operation, minimal-args-field-set) so a declared root reaches the guard, not a syntax error.
CANDIDATES = [
    ("signOut", "mutation"),
    ("createApiKey", "mutation"),
    ("generateApiKeyToken", "mutation"),
    ("revokeApiKey", "mutation"),
    ("sendInvitations", "mutation"),
    ("findWorkspaceInvitations", "query"),
    ("deleteWorkspaceInvitation", "mutation"),
    ("twoFactorAuthenticationBackupCodeStatus", "query"),
    ("regenerateBackupCodes", "mutation"),
    ("revokeTfaMethod", "mutation"),
    ("twoFactorAuthToken", "mutation"),
    ("recoveryTokens", "mutation"),
    ("verifyTfaMethod", "mutation"),
    ("enableTfaMethod", "mutation"),
    ("disableTfaMethod", "mutation"),
    ("resendWorkspaceInvitation", "mutation"),
]


def call(query):
    req = urllib.request.Request(
        REF + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={"content-type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except Exception:  # noqa: BLE001
            return e.code, raw[:200]
    except Exception as e:  # noqa: BLE001
        return "ERR", str(e)[:120]


def classify(body):
    errs = (body.get("errors") or []) if isinstance(body, dict) else []
    if not errs:
        return "answered", "-"
    msg = errs[0].get("message", "")
    ext = errs[0].get("extensions") or {}
    kind = "undeclared" if "Cannot query field" in msg else "declared"
    return kind, "%s/%s %s" % (ext.get("code"), ext.get("subCode"), msg[:70])


for name, op in CANDIDATES:
    st, body = call("%s { %s }" % (op, name))
    kind, note = classify(body)
    print("%-42s %-8s op=%-9s http=%s -> %s | %s" % (name, kind, op, st, kind, note))
