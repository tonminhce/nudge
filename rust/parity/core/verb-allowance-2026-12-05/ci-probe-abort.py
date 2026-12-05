#!/usr/bin/env python3
"""Read-only census of the live reference for the port-only core root abortFileUpload.

Mints its own reference token into /tmp/ci-ref-token.json instead of touching
/tmp/nudge-ref-creds.json, whose aged access token the ledger instrument keeps as fuel
for the expired-token leg. Introspection plus rejected-by-construction execution probes:
every mutation leg omits its required arguments, so nothing can persist.

    python3 /tmp/ci-probe-abort.py            # prints, writes /tmp/ci-ref-census.json
"""

import json
import time
import urllib.error
import urllib.request

REF_CREDS = "/tmp/nudge-ref-creds.json"
MY_TOKEN = "/tmp/ci-ref-token.json"
OUT = "/tmp/ci-ref-census.json"

SCHEMA = ("query{ __schema { mutationType { fields { name args { name type { kind name "
          "ofType { kind name } } } type { kind name ofType { kind name ofType { kind name } } } } } "
          "queryType { fields { name } } } }")
UPLOAD_WORDS = ("abort", "upload", "file", "cancel", "detach", "sign", "url")


def loopback(origin):
    """Same rewrite the ledger instrument uses: keep the port tail, keep the virtual host in Host."""
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        tail = host.split(".localhost", 1)[1]
    elif host.startswith("localhost:"):
        tail = host[len("localhost"):]
    else:
        return origin, None
    return "http://127.0.0.1" + tail, host


def post(base, host, path, query, token=None):
    headers = {"Content-Type": "application/json", "Host": host}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(base + path, data=json.dumps({"query": query}).encode(),
                                 headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            return resp.status, json.loads(resp.read())
    except urllib.error.HTTPError as err:
        raw = err.read().decode("utf-8", "replace")
        try:
            return err.code, json.loads(raw)
        except ValueError:
            return err.code, {"_raw": raw[:200]}
    except Exception as exc:
        return 0, {"_transport": str(exc)[:200]}


def token_for(creds):
    base, host = loopback(creds["origin"])
    try:
        cached = json.load(open(MY_TOKEN))
        if cached.get("exp", 0) - int(time.time()) > 300:
            return cached["token"], base, host
    except Exception:
        pass
    st, sign_in = post(base, host, "/metadata",
        'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces '
        "{ availableWorkspacesForSignIn { id loginToken } } } }"
        % (creds["email"], creds["password"]), None)
    if not sign_in.get("data"):
        raise SystemExit("signIn refused http=%s %s" % (st, json.dumps(sign_in)[:200]))
    entry = sign_in["data"]["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"][0]
    st, ex = post(base, host, "/metadata",
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (entry["loginToken"], creds["origin"]), None)
    if not ex.get("data"):
        raise SystemExit("exchange refused http=%s %s" % (st, json.dumps(ex)[:200]))
    tok = ex["data"]["getAuthTokensFromLoginToken"]["tokens"]["accessOrWorkspaceAgnosticToken"]["token"]
    claims = json.loads(__import__("base64").urlsafe_b64decode(tok.split(".")[1] + "=="))
    json.dump({"token": tok, "exp": claims["exp"]}, open(MY_TOKEN, "w"))
    return tok, base, host


PROBES = ("mutation{ abortFileUpload }", "mutation{ createFileUpload }",
          "mutation{ completeFileUpload }", "mutation{ deleteFileUpload }",
          "mutation{ updateFileUpload }", "mutation{ uploadFile }")

creds = json.load(open(REF_CREDS))
token, base, host = token_for(creds)
capture = {"capturedAt": int(time.time()), "target": base, "host": host, "planes": {}}
print("reference %s (Host: %s)" % (base, host))

for plane, path in (("metadata", "/metadata"), ("core", "/graphql")):
    st, body = post(base, host, path, SCHEMA, token)
    schema = (body.get("data") or {}).get("__schema") or {}
    mfields = (schema.get("mutationType") or {}).get("fields") or []
    qfields = (schema.get("queryType") or {}).get("fields") or []
    errs = [e.get("message") for e in (body.get("errors") or [])]
    print("== /%s: http=%s introspected mutation_roots=%d query_roots=%d errors=%s"
          % (plane, st, len(mfields), len(qfields), json.dumps(errs)[:140]))
    near = [f for f in mfields if any(w in f["name"].lower() for w in UPLOAD_WORDS)]
    for f in near:
        print("   root %-22s args=%s returns=%s" % (f["name"],
            json.dumps([[a["name"], a["type"].get("name") or ("LIST of " + str((a["type"].get("ofType") or {}).get("name")))]
                        for a in f["args"]]), json.dumps(f["type"])))
    print("   mutation roots naming abort/upload/file: %s" % (
        " ".join(sorted(f["name"] for f in mfields if "abort" in f["name"].lower()
                        or "upload" in f["name"].lower() or "file" in f["name"].lower())) or "(none)"))
    legs = {}
    for probe in PROBES:
        p_st, p_body = post(base, host, path, probe, token)
        msgs = [e.get("message") for e in (p_body.get("errors") or [])]
        root = probe.split("{")[1].split(" ")[0].strip("}")
        verdict = "ABSENT" if any("Cannot query field" in m for m in msgs) else (
            "PRESENT, refused on arguments" if msgs else "EXECUTED")
        legs[root] = {"http": p_st, "verdict": verdict, "messages": msgs}
        print("   probe %-38s http=%s %-30s %s" % (root, p_st, verdict, json.dumps(msgs)[:170]))
    capture["planes"][plane] = {
        "mutationRootCount": len(mfields),
        "queryRootNames": sorted(f["name"] for f in qfields),
        "mutationRootNames": sorted(f["name"] for f in mfields),
        "uploadNearRoots": near,
        "probeLegs": legs,
        "introspectionErrors": errs,
    }

json.dump(capture, open(OUT, "w"), indent=1)
print("wrote %s (%d bytes)" % (OUT, len(json.dumps(capture))))
