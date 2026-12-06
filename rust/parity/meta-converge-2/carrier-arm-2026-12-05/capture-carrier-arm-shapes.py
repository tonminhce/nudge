#!/usr/bin/env python3
"""Read-only: the reference shapes the seven unarmed metadata carriers must answer.

For each of the seven roots the ledger scores NO-ARM on `feature/meta-converge-2` this captures

* the root's ARGUMENT list (validation-probe method: a bogus argument name makes the reference name
  every declared argument, because its parser reports declared arguments even while rejecting the
  unknown one), and
* the field list of the root's return TYPE via `__type(name: ...)` introspection, which is a read-only
  query and writes no row.

No mutation is sent to the reference with valid inputs, so no reference row is written.

usage: capture-carrier-arm-shapes.py <url> <token> <out.json>
"""
import json
import ssl
import sys
import urllib.error
import urllib.request

ROOTS = [
    ("verifyTwoFactorAuthenticationMethodForAuthenticatedUser", "VerifyTwoFactorAuthenticationMethod"),
    ("generateTwoFactorAuthenticationBackupCodes", "TwoFactorAuthenticationBackupCodes"),
    ("generateTwoFactorAuthenticationRecoveryCode", "TwoFactorAuthenticationRecoveryCode"),
    ("activateWorkspace", "Workspace"),
    ("impersonate", "Impersonate"),
    ("stopImpersonation", "StopImpersonation"),
    ("findWorkspaceInvitations", "WorkspaceInvitation"),
]
BIG_TYPES = {"Workspace"}

ctx = ssl.create_default_context()
ctx.check_hostname = False
ctx.verify_mode = ssl.CERT_NONE


def post(url, token, query, op):
    body = json.dumps({"query": query, "operationName": op}).encode()
    host = url.split("://", 1)[1]
    if ".localhost" in host:
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1]
        host = host.split("/", 1)[0]
    else:
        host = None
    headers = {
        "Content-Type": "application/json",
        "Authorization": "Bearer " + token,
        "Accept": "application/json",
    }
    if host:
        # The reference resolves tenants from the Host header, and Python cannot resolve the
        # `ws-….localhost` label itself.
        headers["Host"] = host
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=40, context=ctx) as res:
            return res.status, json.loads(res.read())
    except urllib.error.HTTPError as err:
        raw = err.read()
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"_nonJson": raw[:300].decode("utf-8", "replace")}


def type_text(node):
    if node is None:
        return "?"
    if node.get("kind") in ("SCALAR", "ENUM", "OBJECT", "INPUT_OBJECT", "UNION"):
        return node.get("name") or "?"
    inner = type_text(node.get("ofType"))
    if node.get("kind") == "LIST":
        return "[" + inner + "]" + ("!" if node.get("kind") == "NON_NULL" else "")
    return inner + "!" if node.get("kind") == "NON_NULL" else inner


def flatten(node):
    """Return (kind, name, typeText) for a field/argument type node."""
    out = node
    text = type_text(out)
    while out is not None and out.get("kind") in ("NON_NULL", "LIST"):
        out = out.get("ofType")
    return {"name": (out or {}).get("name"), "kind": (out or {}).get("kind"), "text": text}


SCHEMA_ARGS = """{
  __schema { %s { fields(includeDeprecated: true) {
    name
    args { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } defaultValue }
  } } }
}"""

TYPE_FRAGMENT = """{
  __type(name: "%s") { name kind
    fields(includeDeprecated: true) { name type { kind name ofType { kind name ofType { kind name } } } }
  }
}"""

url, token, out_path = sys.argv[1], sys.argv[2], sys.argv[3]
result = {"roots": {}, "types": {}}

# Two schema reads (query plane, mutation plane) instead of one per root: each returns every declared
# root's argument list, so the seven roots are resolved from those two responses.
declared = {}
for plane, field in (("query", "queryType"), ("mutation", "mutationType")):
    status, payload = post(url, token, SCHEMA_ARGS % field, "RefArgs")
    fields = ((((payload.get("data") or {}).get("__schema") or {}).get(field) or {}).get("fields") or [])
    for f in fields:
        args = []
        for a in f.get("args") or []:
            node = a["type"]
            base = node
            while base is not None and base.get("kind") in ("NON_NULL", "LIST"):
                base = base.get("ofType")
            args.append({"name": a["name"], "type": type_text(node),
                         "kind": (base or {}).get("kind"), "base": (base or {}).get("name"),
                         "default": a.get("defaultValue")})
        declared[f["name"]] = {"plane": plane, "args": args}

for root, ret in ROOTS:
    entry = declared.get(root)
    if entry is None:
        sys.stderr.write("%-55s NOT DECLARED\n" % root)
        continue
    result["roots"][root] = {"plane": entry["plane"], "returnType": ret, "args": entry["args"]}
    if ret not in result["types"]:
        t = ((payload.get("data") or {}).get("__type") or {})
        fields = [{"name": f["name"], "type": type_text(f["type"]),
                   "base": flatten(f["type"])["name"], "kind": flatten(f["type"])["kind"]}
                  for f in (t.get("fields") or [])]
        result["types"][ret] = {"kind": t.get("kind"), "fieldCount": len(fields), "fields": fields}
    sys.stderr.write(
        "%-55s args=%s  %s fields=%s\n"
        % (
            root,
            ",".join(a["name"] for a in result["roots"].get(root, {}).get("args", [])) or "-",
            ret,
            result["types"].get(ret, {}).get("fieldCount", "?"),
        )
    )

# only keep the small types in full; for Workspace keep the identity/display fields the carrier answers
for name in list(result["types"]):
    if name in BIG_TYPES:
        keep = ("id", "name", "displayName", "domainKey", "domainCharacters", "allowImpersonation",
                "isGoogleAuthEnabled", "isMicrosoftAuthEnabled", "isSamlEnabled", "ssoEnforced",
                "status", "workspaceUrls", "logo", "inviteHash", "activationTime", "createdBy",
                "disablePasswordAuth", "isTwoFactorAuthenticationEnabled")
        result["types"][name]["selected"] = [f for f in result["types"][name]["fields"] if f["name"] in keep]
        result["types"][name]["fields"] = []

with open(out_path, "w") as handle:
    json.dump(result, handle, indent=1, sort_keys=True)
print("wrote", out_path, "roots:", len(result["roots"]), "types:", len(result["types"]))
