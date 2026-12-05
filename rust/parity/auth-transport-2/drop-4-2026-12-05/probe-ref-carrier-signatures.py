#!/usr/bin/env python3
"""Argument signatures for the five carriers, read from the reference's own validation refusals.

Introspection is disabled, and a request that fails validation never reaches a resolver, so the
signatures can be read without a credential and without any possibility of a write: each query below
omits the argument the schema requires, and the server answers with the sentence naming it. Every leg
is anonymous, so even a well-formed one stops at the guard.
"""
import json
import urllib.error
import urllib.request

REF = "http://127.0.0.1:3001"

LEG = [
    ("createApiKey", 'mutation { createApiKey(input: {name: "x"}) { id } }'),
    ("createApiKey-typed", 'mutation($i: CreateApiKeyInput!) { createApiKey(input: $i) { id } }'),
    ("generateApiKeyToken", 'mutation { generateApiKeyToken { token } }'),
    ("deleteWorkspaceInvitation", 'mutation { deleteWorkspaceInvitation }'),
    ("revokeApiKey", 'mutation { revokeApiKey { id } }'),
    ("revokeApiKey-typed", 'mutation($i: RevokeApiKeyInput!) { revokeApiKey(input: $i) { id } }'),
    ("twoFactorAuthenticationBackupCodeStatus",
     'query { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }'),
    ("deleteTwoFactorAuthenticationMethod", 'mutation { deleteTwoFactorAuthenticationMethod { success } }'),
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
            return r.status, json.loads(r.read().decode())
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()[:300]
    except Exception as e:  # noqa: BLE001
        return "ERR", str(e)[:150]


def errs_of(body):
    return (body.get("errors") or []) if isinstance(body, dict) else []


for label, q in LEG:
    st, body = call(q)
    errs = errs_of(body)
    if not errs:
        print("%-42s http=%s outcome=%s" % (label, st, str(body)[:140].replace("\n", " ")))
        continue
    for e in errs[:3]:
        ext = e.get("extensions") or {}
        print("%-42s http=%s %s/%s :: %s" % (label, st, ext.get("code"), ext.get("subCode"), e.get("message", "")[:160]))

print("\n=== well-formed shapes, anonymous (expect the guard, not validation) ===")
FORM = [
    ("createApiKey", 'mutation($i: CreateApiKeyInput!) { createApiKey(input: $i) { id name expiresAt } }',
     {"i": {"name": "x", "expiresAt": "2030-01-01T00:00:00Z", "roleId": "00000000-0000-4000-8000-000000000000"}}),
    ("generateApiKeyToken", 'mutation($k: UUID!, $e: String!) { generateApiKeyToken(apiKeyId: $k, expiresAt: $e) { token } }',
     {"k": "00000000-0000-4000-8000-000000000000", "e": "2030-01-01T00:00:00Z"}),
    ("deleteWorkspaceInvitation", 'mutation($t: String!) { deleteWorkspaceInvitation(appTokenId: $t) }',
     {"t": "00000000-0000-4000-8000-000000000000"}),
    ("revokeApiKey", 'mutation($i: RevokeApiKeyInput!) { revokeApiKey(input: $i) { id name revokedAt } }',
     {"i": {"id": "00000000-0000-4000-8000-000000000000"}}),
    ("backupCodeStatus", 'query { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }', None),
    ("deleteTfaMethod", 'mutation($m: UUID!) { deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: $m) { success } }',
     {"m": "00000000-0000-4000-8000-000000000000"}),
]
for label, q, v in FORM:
    st, body = call(q, v)
    errs = errs_of(body)
    if not errs:
        print("%-28s http=%s outcome=%s" % (label, st, str(body)[:140].replace("\n", " ")))
        continue
    for e in errs[:2]:
        ext = e.get("extensions") or {}
        print("%-28s http=%s %s/%s :: %s" % (label, st, ext.get("code"), ext.get("subCode"), e.get("message", "")[:120]))

# Validation runs before the guard, so a selection-set field that the reference's type does not declare is
# refused with a named validation error while a declared one falls through to the guard. Each pair below is
# (the shape the legs select, a sibling that cannot exist), and the control leg proves the probe is not
# vacuous: without it, "we reached the guard" would be indistinguishable from "the field was never checked".
SHAPE = [
    ("createApiKey{id,name,expiresAt}",
     'mutation($i: CreateApiKeyInput!) { createApiKey(input: $i) { id name expiresAt } }',
     {"i": {"name": "x", "expiresAt": "2030-01-01T00:00:00Z", "roleId": "00000000-0000-4000-8000-000000000000"}},
     'mutation($i: CreateApiKeyInput!) { createApiKey(input: $i) { noSuchApiKeyField } }',
     {"i": {"name": "x", "expiresAt": "2030-01-01T00:00:00Z", "roleId": "00000000-0000-4000-8000-000000000000"}}),
    ("revokeApiKey{id,name,revokedAt}",
     'mutation($i: RevokeApiKeyInput!) { revokeApiKey(input: $i) { id name revokedAt } }',
     {"i": {"id": "00000000-0000-4000-8000-000000000000"}},
     'mutation($i: RevokeApiKeyInput!) { revokeApiKey(input: $i) { noSuchApiKeyField } }',
     {"i": {"id": "00000000-0000-4000-8000-000000000000"}}),
    ("generateApiKeyToken{token}",
     'mutation($k: UUID!, $e: String!) { generateApiKeyToken(apiKeyId: $k, expiresAt: $e) { token } }',
     {"k": "00000000-0000-4000-8000-000000000000", "e": "2030-01-01T00:00:00Z"},
     'mutation($k: UUID!, $e: String!) { generateApiKeyToken(apiKeyId: $k, expiresAt: $e) { noSuchTokenField } }',
     {"k": "00000000-0000-4000-8000-000000000000", "e": "2030-01-01T00:00:00Z"}),
    ("backupCodeStatus{remainingBackupCodeCount}",
     'query { twoFactorAuthenticationBackupCodeStatus { remainingBackupCodeCount } }', None,
     'query { twoFactorAuthenticationBackupCodeStatus { noSuchStatusField } }', None),
    ("deleteTfaMethod{success}",
     'mutation($m: UUID!) { deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: $m) { success } }',
     {"m": "00000000-0000-4000-8000-000000000000"},
     'mutation($m: UUID!) { deleteTwoFactorAuthenticationMethod(twoFactorAuthenticationMethodId: $m) { noSuchOut } }',
     {"m": "00000000-0000-4000-8000-000000000000"}),
]

print("\n=== selection-set shapes vs a control field that cannot exist ===")
for label, q, v, bad_q, bad_v in SHAPE:
    st, body = call(q, v)
    good = ["%s/%s :: %s" % ((e.get("extensions") or {}).get("code"),
                             (e.get("extensions") or {}).get("subCode"),
                             e.get("message", "")[:90]) for e in errs_of(body)][:1] or ["NO_ERROR"]
    bst, bbody = call(bad_q, bad_v)
    ctrl = ["%s :: %s" % ((e.get("extensions") or {}).get("code"), e.get("message", "")[:90])
            for e in errs_of(bbody)][:1] or ["NO_ERROR"]
    print("%-46s shape=%s" % (label, good[0]))
    print("%-46s control=%s" % ("", ctrl[0]))

