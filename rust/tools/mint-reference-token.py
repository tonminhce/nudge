#!/usr/bin/env python3
"""Mint a reference token through 127.0.0.1 so `.localhost` subdomains resolve.

Reads {"origin","email","password"} and writes {"origin","token","workspaceId"}.
"""

import json
import sys
import urllib.error
import urllib.request


def target(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata", host
    return origin + "/metadata", None


def main():
    creds = json.load(open(sys.argv[1]))
    out = sys.argv[2]
    url, host = target(creds["origin"])
    headers = {"content-type": "application/json"}
    if host:
        headers["host"] = host

    def call(query):
        req = urllib.request.Request(
            url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
        )
        try:
            with urllib.request.urlopen(req, timeout=45) as response:
                return json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            raise SystemExit("http %s: %s" % (error.code, error.read()[:200].decode("utf8", "replace")))

    sign_in = call(
        'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces '
        "{ availableWorkspacesForSignIn { id loginToken } } } }"
        % (creds["email"], creds["password"])
    )
    if not sign_in.get("data"):
        raise SystemExit("signIn failed: %s" % json.dumps(sign_in)[:240])
    workspaces = sign_in["data"]["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"]
    workspace = workspaces[0]
    exchanged = call(
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (workspace["loginToken"], creds["origin"])
    )
    if not exchanged.get("data"):
        raise SystemExit("exchange failed: %s" % json.dumps(exchanged)[:240])
    token = exchanged["data"]["getAuthTokensFromLoginToken"]["tokens"][
        "accessOrWorkspaceAgnosticToken"
    ]["token"]
    json.dump(
        {"origin": creds["origin"], "token": token, "workspaceId": workspace["id"]},
        open(out, "w"),
    )
    print("wrote", out, "token_len", len(token), "workspaces", len(workspaces))
    return 0


if __name__ == "__main__":
    sys.exit(main())
