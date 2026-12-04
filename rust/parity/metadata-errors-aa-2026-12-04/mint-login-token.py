#!/usr/bin/env python3
"""Mint a login token from an already-minted access-token file.

Usage: python3 mint-login-token.py ACCESS_TOKEN_FILE OUT_FILE

Reuses the workspace id the access-token mint resolved so no second database probe is
needed, and writes {"origin","token"} with mode 0600. Prints the length only.
"""

import json
import os
import sys
import urllib.error
import urllib.request

CREDS = os.environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-parity-creds.json")


def main():
    src, out = sys.argv[1], sys.argv[2]
    prior = json.load(open(src))
    creds = json.load(open(CREDS))
    body = json.dumps({"email": creds["email"], "password": creds["password"],
                       "workspaceId": prior["workspaceId"]}).encode()
    req = urllib.request.Request(
        prior["origin"].rstrip("/") + "/auth/login-token",
        data=body, headers={"Content-Type": "application/json"}, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            login_token = json.loads(resp.read()).get("loginToken")
    except urllib.error.HTTPError as error:
        print("login-token mint refused:", error.code, error.read()[:120].decode("utf8", "replace"))
        return 1
    if not login_token:
        print("login-token mint returned no loginToken")
        return 1
    with open(out, "w") as handle:
        json.dump({"origin": prior["origin"], "token": login_token}, handle)
    os.chmod(out, 0o600)
    print("login token len", len(login_token), "->", out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
