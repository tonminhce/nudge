#!/usr/bin/env python3
"""Mint a port access token against a running nudge-server without seeding any rows.

Reuses the fixture's two-step sign-in (signIn -> getAuthTokensFromLoginToken) so the token is the
one the port itself issues, then writes it with 0600. Prints no secret material.

    python3 rust/tools/dto-field-parity-token.py --origin http://127.0.0.1:3077 \
        --out /tmp/nudge-token-dto-field-parity.json
"""

import argparse
import base64
import json
import os
import time
import urllib.error
import urllib.request

CREDS = os.environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-ledger-creds.json")


def gql(origin, token, path, query):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(origin + path, data=json.dumps({"query": query}).encode(),
                                 headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return json.loads(resp.read())
    except urllib.error.HTTPError as err:
        return {"_http": err.code, "_body": err.read()[:200].decode("utf8", "replace")}


def claims(token):
    part = token.split(".")[1]
    part += "=" * (-len(part) % 4)
    return json.loads(base64.urlsafe_b64decode(part))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--origin", default="http://127.0.0.1:3077")
    ap.add_argument("--out", default="/tmp/nudge-token-dto-field-parity.json")
    args = ap.parse_args()
    creds = json.load(open(CREDS, encoding="utf-8"))
    body = gql(args.origin, None, "/metadata",
               "mutation signIn { signIn(email: %s, password: %s) { availableWorkspaces "
               "{ availableWorkspacesForSignIn { id loginToken } } } }"
               % (json.dumps(creds["email"]), json.dumps(creds["password"])))
    entries = ((((body.get("data") or {}).get("signIn") or {})
                .get("availableWorkspaces") or {}).get("availableWorkspacesForSignIn")) or []
    if not entries:
        raise SystemExit("signIn returned no workspace: %s"
                         % json.dumps(body.get("errors"))[:200])
    login_token = entries[0]["loginToken"]
    exchanged = gql(args.origin, None, "/metadata",
                    'mutation { getAuthTokensFromLoginToken(loginToken: "%s", origin: "%s") '
                    "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
                    % (login_token, args.origin))
    try:
        token = exchanged["data"]["getAuthTokensFromLoginToken"]["tokens"][
            "accessOrWorkspaceAgnosticToken"]["token"]
    except (KeyError, TypeError):
        raise SystemExit("exchange failed: %s" % json.dumps(exchanged)[:200])
    payload = {"origin": args.origin, "token": token,
               "workspaceId": claims(token).get("workspaceId")}
    with open(args.out, "w", encoding="utf-8") as handle:
        json.dump(payload, handle)
    os.chmod(args.out, 0o600)
    print("wrote %s workspace=%s exp=%s (in %d s) token len %d" % (
        args.out, payload["workspaceId"], claims(token).get("exp"),
        (claims(token).get("exp") or 0) - int(time.time()), len(token)))


if __name__ == "__main__":
    main()
