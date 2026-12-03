#!/usr/bin/env python3
"""Mint a reference token into a 0600 /tmp file for the skill-plane captures."""

import json
import os
import sys
import urllib.error
import urllib.request

CREDS = "/tmp/nudge-ref-creds.json"
OUT = "/tmp/skill-plane-ref-token.json"


def metadata_url(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host:
        return "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata", host
    return origin + "/metadata", None


def main():
    creds = json.load(open(CREDS))
    url, host = metadata_url(creds["origin"])
    headers = {"content-type": "application/json"}
    if host:
        headers["host"] = host

    def call(query):
        req = urllib.request.Request(
            url,
            data=json.dumps({"query": query}).encode(),
            headers=headers,
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=60) as response:
                return json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            raise SystemExit("http %s" % error.code)

    sign_in = call(
        'mutation { signIn(email: "%s", password: "%s") { availableWorkspaces '
        "{ availableWorkspacesForSignIn { id loginToken } } } }"
        % (creds["email"], creds["password"])
    )
    if not sign_in.get("data"):
        raise SystemExit("signIn rejected")
    workspaces = sign_in["data"]["signIn"]["availableWorkspaces"][
        "availableWorkspacesForSignIn"
    ]
    workspace = workspaces[0]
    exchanged = call(
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (workspace["loginToken"], creds["origin"])
    )
    if not exchanged.get("data"):
        raise SystemExit("exchange rejected")
    token = exchanged["data"]["getAuthTokensFromLoginToken"]["tokens"][
        "accessOrWorkspaceAgnosticToken"
    ]["token"]

    fd = os.open(OUT, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as handle:
        json.dump(
            {
                "origin": creds["origin"],
                "token": token,
                "workspaceId": workspace["id"],
            },
            handle,
        )
    print("wrote", OUT, "token_len", len(token), "workspaces", len(workspaces))
    return 0


if __name__ == "__main__":
    sys.exit(main())
