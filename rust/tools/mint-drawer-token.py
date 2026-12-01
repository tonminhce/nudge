#!/usr/bin/env python3
"""Mint a workspace token for a local nudge-server and store it for the drawer captures."""

import json
import sys
import urllib.error
import urllib.request


def post(origin, query):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(
        origin.rstrip("/") + "/metadata",
        data=body,
        headers={"content-type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.loads(response.read().decode())
    except urllib.error.HTTPError as error:
        raise SystemExit("http %s: %s" % (error.code, error.read().decode()[:200]))


def main() -> int:
    if len(sys.argv) != 4:
        raise SystemExit("usage: mint-drawer-token.py CREDS_JSON ORIGIN OUT_JSON")
    creds = json.load(open(sys.argv[1]))
    origin = sys.argv[2]
    sign_in = post(
        origin,
        'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces '
        "{ availableWorkspacesForSignIn { id loginToken } } } }"
        % (creds["email"], creds["password"]),
    )
    if not sign_in.get("data"):
        raise SystemExit("signIn failed: %s" % json.dumps(sign_in)[:200])
    workspace = sign_in["data"]["signIn"]["availableWorkspaces"][
        "availableWorkspacesForSignIn"
    ][0]
    exchanged = None
    for origin_argument in (f', origin: "{origin}"', ""):
        payload = post(
            origin,
            'mutation { getAuthTokensFromLoginToken(loginToken: "%s"%s) '
            "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
            % (workspace["loginToken"], origin_argument),
        )
        if payload.get("data"):
            exchanged = payload
            break
    if not exchanged:
        raise SystemExit("token exchange failed")
    token = exchanged["data"]["getAuthTokensFromLoginToken"]["tokens"][
        "accessOrWorkspaceAgnosticToken"
    ]["token"]
    with open(sys.argv[3], "w") as handle:
        json.dump({"origin": origin, "token": token, "workspaceId": workspace["id"]}, handle)
    print("wrote", sys.argv[3])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
