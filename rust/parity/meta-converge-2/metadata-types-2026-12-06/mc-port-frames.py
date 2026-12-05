#!/usr/bin/env python3
"""The PORT side of the same seven carrier documents and the live `__type` census.

Fired against this lane's own server (port 3097, database nudge_ui_parity) rather than through a
`nudge-server` db_test, because the canonical harness holds `nudge_workspace_test` right now and a lane
binary pointed at the gate's database is what AGENTS.md forbids. Same documents, same field selections as
the reference probe, so the two logs diff row for row.

The type census is the answer to "how many of the eleven are introspectable now": it asks the served
schema, not the source tables.
"""

import json
import sys
import urllib.request

TOK = json.load(open("/tmp/nudge-token-mc-frames.json"))
ORIGIN = TOK["origin"]
WS = TOK["workspaceId"]
NIL = "00000000-0000-0000-0000-000000000000"
SEL = "kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"
TYPES = [
    "EnqueuedJob",
    "EventLogPageInfo",
    "MarketplaceAppRoleFieldPermission",
    "MarketplaceAppRoleObjectPermission",
    "MetadataEvent",
    "ObjectRecordEvent",
    "ObjectRecordEventProperties",
    "ObjectRecordEventWithQueryIds",
    "PermissionFlag",
    "UpsertRowLevelPermissionRulesResult",
    "Webhook",
    "McpServerTool",
]

DOCS = [
    (
        "impersonate_nil_user",
        'mutation{ impersonate(userId: "%s", workspaceId: "%s")'
        " { loginToken { token expiresAt } workspace { id } } }" % (NIL, WS),
    ),
    (
        "stopImpersonation_not_impersonating",
        "mutation{ stopImpersonation { canRestoreImpersonatorSession } }",
    ),
    ("findWorkspaceInvitations", "query{ findWorkspaceInvitations { id email roleId expiresAt } }"),
    (
        "verify2fa_bad_otp",
        'mutation{ verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: "000000")'
        " { success backupCodes } }",
    ),
    (
        "generate2fa_backup_codes_bad_otp",
        'mutation{ generateTwoFactorAuthenticationBackupCodes(otp: "000000") { backupCodes } }',
    ),
    (
        "generate2fa_recovery_code_nil_user",
        'mutation{ generateTwoFactorAuthenticationRecoveryCode(userId: "%s", otp: "000000")'
        " { recoveryCode expiresAt } }" % NIL,
    ),
    (
        "resendWorkspaceInvitation_nil_appToken",
        'mutation{ resendWorkspaceInvitation(appTokenId: "%s") { success errors } }' % NIL,
    ),
]


def call(query):
    req = urllib.request.Request(
        ORIGIN + "/metadata",
        data=json.dumps({"query": query}).encode(),
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + TOK["token"],
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.load(resp)


def flat(t):
    if not t:
        return "?"
    if t.get("kind") == "NON_NULL":
        return flat(t.get("ofType")) + "!"
    if t.get("kind") == "LIST":
        return "[" + flat(t.get("ofType")) + "]"
    return t.get("name") or "?"


fails = 0
for label, q in DOCS:
    try:
        doc = call(q)
    except Exception as exc:  # noqa: BLE001
        print(f"PORT_FRAME {label} TRANSPORT_ERROR {exc!r}"[:200])
        fails += 1
        continue
    errs = doc.get("errors") or []
    ext = (errs[0].get("extensions") if errs else None) or {}
    ufm = ext.get("userFriendlyMessage")
    print(f"PORT_FRAME {label} keys={json.dumps(sorted(ext.keys()))} code={ext.get('code')} "
          f"subCode={ext.get('subCode')} ufm_kind={type(ufm).__name__ if 'userFriendlyMessage' in ext else 'absent'}")
    print("   extensions=" + json.dumps(ext, sort_keys=True)[:260])
    print("   message=" + json.dumps((errs[0].get("message") if errs else None))[:120])
    print("   data=" + json.dumps(doc.get("data"))[:150])

print("")
found = 0
for name in TYPES:
    doc = call('query{ __type(name: "%s"){ name kind fields { name } } }' % name)
    ty = (doc.get("data") or {}).get("__type")
    fields = sorted(f["name"] for f in ((ty or {}).get("fields") or []))
    if ty:
        found += 1
    print(f"TYPE {name} introspectable={'yes' if ty else 'NO'} fields={len(fields)} {fields[:6]}")
print(f"PORT_TYPE_CENSUS introspectable={found}/{len(TYPES)}")

tools = call(
    'query{ __type(name:"McpServer"){ fields { name type { %s } } } }' % SEL
)["data"]["__type"]["fields"]
pair = [(f["name"], flat(f["type"])) for f in tools if f["name"] == "tools"]
print(f"PORT_FIELD McpServer.tools -> {pair}")
print(f"PORT_FRAMES_DONE errors={fails}")
sys.exit(0)
