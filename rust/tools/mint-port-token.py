#!/usr/bin/env python3
"""Mint a parity token against a running nudge-server.

Usage: python3 rust/tools/mint-port-token.py [origin] [out-file]

Reads email/password from /tmp/nudge-parity-creds.json (or NUDGE_PARITY_CREDS),
resolves the workspace id from the core schema of the parity database, then exchanges the credentials over the
/metadata GraphQL plane (signIn -> getAuthTokensFromLoginToken). Prints only
lengths, never the token.
"""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

CREDS = os.environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-parity-creds.json")
PG_PORT = os.environ.get("NUDGE_PG_PORT", "5432")
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
DATABASE = os.environ.get("NUDGE_PARITY_DB", "nudge_ui_parity")


def post(url, payload):
    request = urllib.request.Request(
        url,
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as error:
        return {"_http": error.code, "_body": error.read()[:200].decode("utf8", "replace")}


def graphql(url, query):
    request = urllib.request.Request(
        url,
        data=json.dumps({"query": query}).encode(),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as error:
        return {"_http": error.code, "_body": error.read()[:200].decode("utf8", "replace")}


def workspace_id(email):
    # The token minted below authenticates the workspace the server offers for THIS email. Picking
    # the oldest workspace in the database records an id the token cannot see once the parity
    # database holds hundreds of workspaces, which reads to the differ as an empty workspace.
    query = (
        'select uw."workspaceId" from core."userWorkspace" uw '
        'join core.user u on u.id = uw."userId" '
        "where u.email = '%s' and uw.\"deletedAt\" is null order by uw.\"createdAt\" limit 1;"
        % email.replace("'", "''")
    )
    result = subprocess.run(
        [
            f"{PG_BIN}/psql",
            "-h",
            "127.0.0.1",
            "-p",
            PG_PORT,
            "-U",
            "postgres",
            "-d",
            DATABASE,
            "-tAc",
            query,
        ],
        capture_output=True,
        text=True,
        env={**os.environ, "PGPASSWORD": "postgres"},
    )
    return result.stdout.strip() or None


def main():
    origin = (sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3000").rstrip("/")
    out = sys.argv[2] if len(sys.argv) > 2 else "/tmp/nudge-token-mine.json"
    creds = json.load(open(CREDS))
    workspace = os.environ.get("NUDGE_WORKSPACE_ID") or workspace_id(creds["email"])
    if not workspace:
        print("workspace id not found")
        return 1
    login = graphql(
        f"{origin}/metadata",
        "mutation signIn { signIn(email: %s, password: %s) { availableWorkspaces "
        "{ availableWorkspacesForSignIn { id loginToken } } } }"
        % (json.dumps(creds["email"]), json.dumps(creds["password"])),
    )
    entries = (
        (((login.get("data") or {}).get("signIn") or {}).get("availableWorkspaces") or {}).get(
            "availableWorkspacesForSignIn"
        )
        or []
    )
    login_token = entries[0].get("loginToken") if entries else None
    if not login_token:
        print("mint failed:", json.dumps(login)[:160])
        return 1
    offered = entries[0].get("id")
    if offered and offered != workspace:
        # The token authenticates the workspace the server offered, so that id is the one the differ
        # may filter by; a database lookup that disagrees would describe a workspace the token sees
        # as empty.
        print("workspace id taken from the sign-in response:", offered, "(database said", workspace, ")")
        workspace = offered
    exchanged = graphql(
        f"{origin}/metadata",
        "mutation ex { getAuthTokensFromLoginToken(loginToken: %s, origin: %s) "
        "{ tokens { accessOrWorkspaceAgnosticToken { token } } } }"
        % (json.dumps(login_token), json.dumps(origin)),
    )
    token = (
        (
            (((exchanged.get("data") or {}).get("getAuthTokensFromLoginToken") or {}).get("tokens"))
            or {}
        ).get("accessOrWorkspaceAgnosticToken")
        or {}
    ).get("token")
    if not token:
        print("token exchange failed:", json.dumps(exchanged)[:160])
        return 1
    with open(out, "w") as handle:
        json.dump({"origin": origin, "token": token, "workspaceId": workspace}, handle)
    os.chmod(out, 0o600)
    print("workspace", workspace, "token len", len(token), "->", out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
