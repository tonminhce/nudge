#!/usr/bin/env python3
"""Seed a Nudge parity database with the reference fixture row.

Usage: python3 rust/tools/seed-parity-fixture.py <database> [workspace-id]

Creates the database on the local parity Postgres (127.0.0.1:5444) when it is
missing, signs the parity user up when the workspace does not exist yet, inserts
the reference record (Bob Diaz, id bc41a498-9c3b-44b7-a7b4-29d3b31af2ed, created
2026-11-28T16:44:12.635Z) into the per-workspace schema and writes the token
file to /tmp/nudge-token-mine.json.
"""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

PG_PORT = 5444
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
CREDS = os.environ.get("NUDGE_PARITY_CREDS", "/tmp/nudge-parity-creds.json")
TOKEN_OUT = os.environ.get("NUDGE_TOKEN_OUT", "/tmp/nudge-token-mine.json")
FIXTURE = {
    "id": "bc41a498-9c3b-44b7-a7b4-29d3b31af2ed",
    "created_at": "2026-11-28T16:44:12.635Z",
    "first_name": "Bob",
    "last_name": "Diaz",
}


def psql(database, statement, tuples=False):
    command = [
        f"{PG_BIN}/psql",
        "-h",
        "127.0.0.1",
        "-p",
        str(PG_PORT),
        "-U",
        "postgres",
        "-d",
        database,
        "-tAc",
        statement,
    ]
    result = subprocess.run(command, capture_output=True, text=True, env={**os.environ, "PGPASSWORD": "postgres"})
    if result.returncode != 0:
        return None
    return result.stdout.strip()


def post(origin, path, payload):
    request = urllib.request.Request(
        origin.rstrip("/") + path,
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        return {"_http": error.code, "_body": error.read()[:200].decode("utf8", "replace")}


def main():
    database = sys.argv[1] if len(sys.argv) > 1 else "nudge_ui_parity"
    creds = json.load(open(CREDS))
    origin = creds["origin"].rstrip("/")

    if psql("postgres", "select 1") is None:
        print("parity postgres on 5444 is unreachable - start it with LC_ALL=C")
        return 1

    if psql(database, "select 1") is None:
        subprocess.run(
            [f"{PG_BIN}/createdb", "-h", "127.0.0.1", "-p", str(PG_PORT), "-U", "postgres", database],
            check=True,
        )

    sign_up = post(
        origin,
        "/auth/sign-up",
        {
            "email": creds["email"],
            "password": creds["password"],
            "workspaceDisplayName": "My Workspace",
            "locale": "en",
        },
    )
    token = sign_up.get("accessToken")
    workspace_id = sign_up.get("workspaceId")
    if not workspace_id:
        existing = psql(database, 'select "id" from core.workspace limit 1;')
        if not existing:
            print("sign-up failed:", json.dumps(sign_up)[:200])
            return 1
        workspace_id = existing.strip()
        print("workspace already present:", workspace_id)
        token = None

    schema = psql(
        database,
        "select schema_name from information_schema.schemata where schema_name like 'workspace_%' limit 1;",
    )
    if not schema:
        print("no workspace schema yet - query the metadata API once so the server seeds it")
        return 1
    schema = schema.strip()

    psql(
        database,
        f'''insert into "{schema}".person (id, "createdAt", "updatedAt", "nameFirstName", "nameLastName", position)
            values ('{FIXTURE["id"]}', '{FIXTURE["created_at"]}', '{FIXTURE["created_at"]}',
                    '{FIXTURE["first_name"]}', '{FIXTURE["last_name"]}', 0)
            on conflict (id) do nothing;''',
    )

    if token:
        json.dump(
            {"origin": origin, "token": token, "workspaceId": workspace_id},
            open(TOKEN_OUT, "w"),
        )
        os.chmod(TOKEN_OUT, 0o600)
        print("seeded", database, "workspace", workspace_id, "token ->", TOKEN_OUT)
    else:
        print("seeded", database, "workspace", workspace_id, "(token not refreshed)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
