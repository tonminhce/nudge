#!/usr/bin/env python3
"""Read-only re-probe of /auth/me on the reference WITH a live credential.

The earlier capture (ref-auth-me-status-2026-12-05.txt) could not run the valid-token leg:
/tmp/nudge-ref-creds.json stores email/origin/password and no token, so that row printed
"skipped, no stored token". This script finds a reference access token in the lane's own
/tmp token files, keeps only the ones the reference authenticates, and then asks the four
questions the 401 claim needs answered:

  1. does the reference route GET/POST /auth/me for an AUTHENTICATED caller?
  2. is the frame the same as for an unauthenticated caller (routing precedes guards)?
  3. does an unknown NON-auth path still answer the SPA shell (the control that keeps the
     /auth JSON 404 a real distinction rather than a global fallback)?
  4. do two of the eighteen dropped paths still answer the JSON 404 with a live token?

Nothing here writes: GET only, plus POST bodies that are unrouted paths or read-only queries.
Tokens are never printed — only their lengths and the verdict they produce.
"""
import glob
import json
import os
import subprocess
import sys

REF = "http://127.0.0.1:3001"
META = REF + "/metadata"


def curl(args, body=None):
    cmd = ["curl", "-s", "-m", "12", "-w", "\n%{http_code}|%{content_type}"] + args
    if body is not None:
        cmd += ["--data", body]
    out = subprocess.run(cmd, capture_output=True, text=True).stdout
    head, _, stamp = out.rpartition("\n")
    code, _, ctype = stamp.partition("|")
    return code, ctype, head


def token_from(path):
    try:
        raw = open(path).read()
    except OSError:
        return ""
    for loader in (lambda t: json.loads(t), lambda t: {"token": t.strip()}):
        try:
            data = loader(raw)
        except Exception:
            continue
        if isinstance(data, dict):
            for key in ("accessToken", "accessOrWorkspaceAgnosticToken", "token", "access_token"):
                val = data.get(key)
                if isinstance(val, str) and val.count(".") == 2:
                    return val
                if isinstance(val, dict) and isinstance(val.get("token"), str):
                    return val["token"]
    return ""


def authenticates(token):
    code, _, body = curl(["-X", "POST", META, "-H", "content-type: application/json",
                          "-H", f"authorization: Bearer {token}"],
                         json.dumps({"query": "query { currentUser { id } }"}))
    return code == "200" and "currentUser" in body and "UNAUTHENTICATED" not in body, body[:120]


live = []
for path in sorted(glob.glob("/tmp/*ref-token*")):
    tok = token_from(path)
    if not tok:
        continue
    ok, snippet = authenticates(tok)
    print(f"{os.path.basename(path):44s} len={len(tok):4d} authenticates={ok}")
    if ok:
        live.append((path, tok))
        print(f"    currentUser frame: {snippet[:100]}")
    if len(live) >= 2:
        break

if not live:
    print("\nNO_LIVE_REFERENCE_TOKEN: every candidate file failed the currentUser probe.")
    print("The valid-credential /auth/me leg therefore stays unmeasured, not assumed.")
    sys.exit(0)

token = live[0][1]
print(f"\nusing token from {os.path.basename(live[0][0])} (len {len(token)})\n")

CASES = [
    ("GET", "/auth/me"),
    ("POST", "/auth/me"),
    ("GET", "/definitely-not-a-route-xyz"),
    ("POST", "/auth/sso/exchange-token"),
    ("POST", "/auth/otp/tokens"),
    ("GET", "/auth/roles"),
]
for method, path in CASES:
    args = ["-X", method, REF + path, "-H", "content-type: application/json",
            "-H", f"authorization: Bearer {token}"]
    body = "{}" if method == "POST" else None
    code, ctype, resp = curl(args, body)
    print(f"REF {method:4s} {path:30s} valid-token -> {code} {ctype.split(';')[0]}")
    print(f"      keys={sorted(json.loads(resp).keys()) if resp.startswith('{') else 'non-json'}")
    print(f"      body={resp[:170]}")
    print()
