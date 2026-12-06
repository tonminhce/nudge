#!/usr/bin/env python3
"""What the REFERENCE actually stamps for the two auth carriers my DB pin asserts.

The red leg (`the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults`) failed on
`extensions.subCode == "USER_WORKSPACE_NOT_FOUND"` — an expectation I copied from the port's own error
constructor (`auth/workspace_lifecycle.rs:491`), not from a reference frame. This measures the reference
instead: the arg signature first (so a probe cannot die on a wrong argument name and read like a
refusal), then the frame on both reference planes for the same payload.

Read-only: every payload is invalid by construction (a nil UUID no row can own), so the resolver refuses
before it can write. Token liveness is proved by payload, never by HTTP status.
"""

import json
import subprocess
import sys
import urllib.request

CREDS = "/tmp/ref-token-mc2.json"
NIL = "00000000-0000-0000-0000-000000000000"
PLANES = {
    "core": "http://127.0.0.1:3001/graphql",
    "flat": "http://127.0.0.1:3001/metadata",
}


def load():
    doc = json.load(open(CREDS))
    if isinstance(doc, list):
        doc = doc[0]
    return doc


def call(url, query, creds, token=None):
    body = json.dumps({"query": query}).encode()
    headers = {"content-type": "application/json"}
    tok = token if token is not None else creds["token"]
    if tok:
        headers["authorization"] = "Bearer " + tok
    headers["host"] = creds["origin"].split("://", 1)[1]
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=25) as resp:
            return json.load(resp)
    except Exception as exc:  # noqa: BLE001
        return {"transport_error": repr(exc)[:160]}


def shape(doc):
    """(extensions key set, code, subCode, userFriendlyMessage kind, message) of the first error."""
    errs = doc.get("errors") or []
    if not errs:
        return ("NO_ERRORS", None, None, None, None, (doc.get("data") is not None))
    ext = errs[0].get("extensions") or {}
    ufm = ext.get("userFriendlyMessage")
    return (
        tuple(sorted(ext.keys())),
        ext.get("code"),
        ext.get("subCode"),
        type(ufm).__name__ if "userFriendlyMessage" in ext else "absent",
        (errs[0].get("message") or "")[:90],
        None,
    )


def main():
    creds = load()
    ws = creds.get("workspaceId") or (creds.get("workspaces") or [None])[0]
    alive = call(PLANES["core"], 'query{ __typename }', creds)
    if alive.get("errors"):
        print("TOKEN_NOT_PROVEN_ALIVE errors=%s" % shape(alive)[:2])
        return 2
    print(f'TOKEN_PROVEN_ALIVE __typename={alive["data"]["__typename"]} workspace={ws}')

    sig = call(
        PLANES["core"],
        "query{ __schema { mutationType { fields { name args { name type { kind name ofType"
        " { kind name ofType { kind name } } } } } } } }",
        creds,
    )
    want = {"impersonate", "stopImpersonation", "resendWorkspaceInvitation"}
    for f in ((((sig.get("data") or {}).get("__schema") or {}).get("mutationType") or {}).get("fields")) or []:
        if f["name"] in want:
            args = [
                "%s:%s" % (a["name"], (a["type"] or {}).get("name") or json.dumps(a["type"]))
                for a in f.get("args") or []
            ]
            print(f"SIG[{f['name']}] args={args}")

    probes = {
        "impersonate_nil_user": (
            'mutation{ impersonate(userId: "%s", workspaceId: "%s")'
            " { canRestoreImpersonatorSession } }" % (NIL, ws)
        ),
        "stopImpersonation": "mutation{ stopImpersonation { canRestoreImpersonatorSession } }",
        "resendWorkspaceInvitation_missing": (
            'mutation{ resendWorkspaceInvitation(email: "no-such-invite@example.invalid",'
            ' workspaceId: "%s") { email } }' % ws
        ),
    }
    for label, q in probes.items():
        for plane, url in PLANES.items():
            doc = call(url, q, creds)
            keys, code, sub, ufm_kind, msg, _ = shape(doc)
            print(f"FRAME {label} plane={plane} keys={list(keys)} code={code} subCode={sub} ufm={ufm_kind}")
            print(f"      message={msg!r}")
        if "transport_error" in json.dumps(doc)[:200]:
            print(f"      transport: {doc.get('transport_error')}")

    dead = call(PLANES["flat"], "query{ __typename }", creds, token="stale.token.value")
    print(f"CONTROL expired_token flat keys={list(shape(dead)[0])} code={shape(dead)[1]} subCode={shape(dead)[2]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
