#!/usr/bin/env python3
"""Mint a port access token through the lane server's own auth flow.

Usage:
    python3 mint-port-token.py --creds /tmp/nudge-parity-creds.json \
        --workspace-id 225e7928-607e-438c-b6c2-950a7b675206 \
        --out /tmp/et-port-token.json

Reuses the reference's login exchange (POST /auth/login-token, then the
`getAuthTokensFromLoginToken` metadata mutation) so the token carries a real
`sub`/`workspaceId` claim set instead of a forged one. The token file holds
`{origin, token, workspaceId}` with mode 0600. Nothing secret is printed: only
the decoded claims (subject, workspace, expiry, ttl) go to stdout.

The server's own access-token lifetime is what makes the `expired` probe state
reachable without touching either credential store - wait past `exp`, then
replay the battery with `--states expired`.
"""

import argparse
import base64
import json
import os
import stat
import sys
import urllib.error
import urllib.request


def post(url, body, token=None):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    request = urllib.request.Request(
        url,
        data=json.dumps(body).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        raise SystemExit(
            "%s -> HTTP %s %s"
            % (url, error.code, error.read()[:200].decode("utf8", "replace"))
        )


def gql(origin, query):
    return post(origin.rstrip("/") + "/metadata", {"query": query})


def decode_claims(token):
    try:
        payload = token.split(".")[1]
        payload += "=" * (-len(payload) % 4)
        return json.loads(base64.urlsafe_b64decode(payload))
    except Exception:
        return {}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--creds", default="/tmp/nudge-parity-creds.json")
    parser.add_argument("--origin", help="overrides the creds file origin")
    parser.add_argument(
        "--workspace-id",
        help="the port requires workspaceId in the login body; creds file value wins "
        "only when this flag is absent",
    )
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    with open(args.creds) as handle:
        creds = json.load(handle)
    origin = args.origin or creds["origin"]

    body = {"email": creds["email"], "password": creds["password"]}
    workspace_id = args.workspace_id or creds.get("workspaceId")
    if workspace_id:
        body["workspaceId"] = workspace_id
    login = post(origin.rstrip("/") + "/auth/login-token", body)
    login_token = login.get("loginToken")
    if not login_token:
        raise SystemExit("no loginToken in the /auth/login-token answer")

    exchanged = gql(
        origin,
        'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (login_token, origin),
    )
    try:
        token = exchanged["data"]["getAuthTokensFromLoginToken"]["tokens"][
            "accessOrWorkspaceAgnosticToken"
        ]["token"]
    except (KeyError, TypeError):
        raise SystemExit(
            "no access token in the exchange: %s" % json.dumps(exchanged)[:200]
        )

    claims = decode_claims(token)
    payload = json.dumps(
        {
            "origin": origin,
            "token": token,
            "workspaceId": claims.get("workspaceId"),
        },
        indent=2,
    ).encode()

    fd = os.open(args.out, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "wb") as handle:
        handle.write(payload)
    os.chmod(args.out, stat.S_IRUSR | stat.S_IWUSR)

    print(
        "wrote %s (mode 0600) sub=%s workspaceId=%s iat=%s exp=%s ttl=%ss"
        % (
            args.out,
            claims.get("sub"),
            claims.get("workspaceId"),
            claims.get("iat"),
            claims.get("exp"),
            (claims.get("exp") or 0) - (claims.get("iat") or 0),
        ),
        file=sys.stderr,
    )
    if not claims.get("exp"):
        raise SystemExit("minted token carries no exp claim")


if __name__ == "__main__":
    main()
