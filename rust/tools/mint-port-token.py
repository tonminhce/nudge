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


def workspace_id():
    query = 'select "id" from core.workspace order by "createdAt" limit 1;'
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
    workspace = os.environ.get("NUDGE_WORKSPACE_ID") or workspace_id()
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
