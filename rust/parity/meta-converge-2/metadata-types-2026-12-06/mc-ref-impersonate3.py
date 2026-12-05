#!/usr/bin/env python3
"""Third pass: valid sub-selections so the reference reaches its RESOLVER refusal.

Both second-pass frames were `GRAPHQL_VALIDATION_FAILED` with extensions key set `['code']` — a parse
class, not the answer. The reference's own return types are needed to write a legal selection, so this
reads them with the same introspection depth and only then fires the mutation.
"""

import json
import sys
import urllib.request

CREDS = "/tmp/ref-token-mc2.json"
FLAT = "http://127.0.0.1:3001/metadata"
NIL = "00000000-0000-0000-0000-000000000000"
SEL = "kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"


def call(query):
    doc = json.load(open(CREDS))
    if isinstance(doc, list):
        doc = doc[0]
    req = urllib.request.Request(
        FLAT,
        data=json.dumps({"query": query}).encode(),
        headers={
            "content-type": "application/json",
            "authorization": "Bearer " + doc["token"],
            "host": doc["origin"].split("://", 1)[1],
        },
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=25) as resp:
        return json.load(resp), doc


def flat(t):
    if not t:
        return "?"
    if t.get("kind") == "NON_NULL":
        return flat(t.get("ofType")) + "!"
    if t.get("kind") == "LIST":
        return "[" + flat(t.get("ofType")) + "]"
    return t.get("name") or "?"


def fields_of(name):
    doc, _ = call('query{ __type(name:"%s"){ kind fields { name type { %s } } } }' % (name, SEL))
    fs = ((((doc.get("data") or {}).get("__type") or {})).get("fields")) or []
    return [(f["name"], flat(f["type"])) for f in fs]


def leaf_sel(name, limit=3):
    """Scalar-only subfield list for a return type, so the mutation passes validation."""
    out = []
    for fname, fty in fields_of(name):
        base = fty.replace("!", "").replace("[", "").replace("]", "")
        if base in ("String", "UUID", "Boolean", "Int", "Float", "DateTime", "JSON", "ID"):
            out.append(fname)
        if len(out) >= limit:
            break
    return " ".join(out) or "__typename"


def frame(doc):
    errs = doc.get("errors") or []
    if not errs:
        return ("NO_ERRORS", None, None, None)
    ext = errs[0].get("extensions") or {}
    return (
        tuple(sorted(ext.keys())),
        ext.get("code"),
        ext.get("subCode"),
        (errs[0].get("message") or "")[:120],
    )


auth = leaf_sel("AuthToken")
urls = leaf_sel("WorkspaceUrlsAndId")
send = leaf_sel("SendInvitations")
print(f"SEL AuthToken=[{auth}] WorkspaceUrlsAndId=[{urls}] SendInvitations=[{send}]")

_, creds = call("query{ __typename }")
ws = creds.get("workspaceId") or (creds.get("workspaces") or [None])[0]

q = (
    'mutation{ impersonate(userId: "%s", workspaceId: "%s") { loginToken { %s } workspace { %s } } }'
    % (NIL, ws, auth, urls)
)
doc, _ = call(q)
k, c, s, m = frame(doc)
print(f"FRAME impersonate_nil_user keys={list(k)} code={c} subCode={s}")
print(f"      message={m!r}")
if not (doc.get("errors")):
    print("      data=", json.dumps(doc.get("data"))[:200])

q2 = 'mutation{ resendWorkspaceInvitation(appTokenId: "%s") { %s } }' % (NIL, send)
doc2, _ = call(q2)
k2, c2, s2, m2 = frame(doc2)
print(f"FRAME resendWorkspaceInvitation_nil keys={list(k2)} code={c2} subCode={s2}")
print(f"      message={m2!r}")
