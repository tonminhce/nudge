#!/usr/bin/env python3
"""Second leg of the reference probe: the flat plane's OWN signature for the impersonation roots.

The first pass guessed the field shape from the port's schema and died on
`Cannot query field "canRestoreImpersonatorSession" on type "Impersonate"`, which is a parse/validation
frame (extensions key set = ['code'] only), not the refusal I need. This reads the reference's own
argument list and return-type fields, then builds the payload from what it measured.
"""

import json
import sys
import urllib.request

CREDS = "/tmp/ref-token-mc2.json"
FLAT = "http://127.0.0.1:3001/metadata"
NIL = "00000000-0000-0000-0000-000000000000"
TYPE_SEL = (
    "kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"
)
WANT = ("impersonate", "stopImpersonation", "resendWorkspaceInvitation")


def call(query):
    doc = json.load(open(CREDS))
    if isinstance(doc, list):
        doc = doc[0]
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(
        FLAT,
        data=body,
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + doc["token"],
            "host": doc["origin"].split("://", 1)[1],
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=25) as resp:
        out = json.load(resp)
    return out, doc


def flat(t):
    if not t:
        return "?"
    if t.get("kind") == "NON_NULL":
        return flat(t.get("ofType")) + "!"
    if t.get("kind") == "LIST":
        return "[" + flat(t.get("ofType")) + "]"
    return t.get("name") or "?"


def frame(doc):
    errs = doc.get("errors") or []
    if not errs:
        return ("NO_ERRORS", None, None, (doc.get("data") is not None))
    ext = errs[0].get("extensions") or {}
    return (
        tuple(sorted(ext.keys())),
        ext.get("code"),
        ext.get("subCode"),
        (errs[0].get("message") or "")[:110],
    )


doc, creds = call(
    "query{ __schema { mutationType { fields { name args { name type { %s } } } } } }" % TYPE_SEL
)
sig = {}
for f in ((((doc.get("data") or {}).get("__schema") or {}).get("mutationType") or {}).get("fields")) or []:
    if f["name"] in WANT:
        sig[f["name"]] = {a["name"]: flat(a["type"]) for a in f.get("args") or []}
        print(f"SIG[{f['name']}] args={sig[f['name']]}")
if not sig:
    print("NO_SIG_ERRORS", frame(doc))
    sys.exit(1)

rt = call('query{ __type(name:"Impersonate"){ name kind fields { name type { %s } } } }' % TYPE_SEL)
imp_fields = ((((rt[0].get("data") or {}).get("__type") or {})).get("fields")) or []
print("RET[Impersonate] fields=", [(f["name"], flat(f["type"])) for f in imp_fields])

sel = " ".join(f["name"] for f in imp_fields) or "__typename"
a = sig.get("impersonate", {})
ws = creds.get("workspaceId") or (creds.get("workspaces") or [None])[0]
arg_pairs = []
for name, ty in a.items():
    if "Uuid" in ty or "UUID" in ty or "ID" in ty:
        val = ws if "orkspace" in name else NIL
    else:
        val = NIL
    arg_pairs.append('%s: "%s"' % (name, val))
q = "mutation{ impersonate(%s) { %s } }" % (", ".join(arg_pairs), sel)
print("PROBE", q)
out, _ = call(q)
keys, code, sub, msg = frame(out)
print(f"FRAME impersonate keys={list(keys)} code={code} subCode={sub}")
print(f"      message={msg!r}")
print("      raw=", json.dumps(out)[:300])

if "resendWorkspaceInvitation" in sig:
    r = sig["resendWorkspaceInvitation"]
    pairs = []
    for name, ty in r.items():
        if name.lower().startswith("workspace"):
            pairs.append('%s: "%s"' % (name, ws))
        elif "Uuid" in ty or "ID" in ty or "uuid" in ty:
            pairs.append('%s: "%s"' % (name, NIL))
        else:
            pairs.append('%s: "nobody@example.invalid"' % name)
    q2 = "mutation{ resendWorkspaceInvitation(%s) { %s } }" % (
        ", ".join(pairs),
        "id" if imp_fields else "__typename",
    )
    print("PROBE2", q2)
    out2, _ = call(q2)
    k2, c2, s2, m2 = frame(out2)
    print(f"FRAME resend keys={list(k2)} code={c2} subCode={s2} message={m2!r}")
