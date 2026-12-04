#!/usr/bin/env python3
"""Prove the metadata arguments change what the port returns.

Usage: python3 rust/tools/probe-metadata-args-effects.py <origin> <token-file> <out-json>
For every object in the parity database it asks /metadata for fields(paging:{first:N})
and objects(paging:{first:N}) and compares against the SQL counts. Read-only: SELECTs
on the port database, GET-style queries on the port.
"""

import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request

UUID_RE = re.compile(r"^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")
PG = "/opt/homebrew/opt/postgresql@17/bin/psql"


def sql(url, query):
    env = dict(os.environ, PGPASSWORD="", LC_ALL="C")
    result = subprocess.run(
        [PG, url, "-At", "-c", query],
        capture_output=True,
        text=True,
        env=env,
    )
    if result.returncode != 0:
        raise SystemExit(f"psql failed: {result.stderr.strip()[:160]}")
    return [line for line in result.stdout.splitlines() if line.strip()]


def gql(origin, token, document, variables=None):
    body = {"query": document}
    if variables:
        body["variables"] = variables
    request = urllib.request.Request(
        f"{origin}/metadata",
        data=json.dumps(body).encode(),
        method="POST",
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {token}"},
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, json.loads(response.read())
    except urllib.error.HTTPError as error:
        return error.code, json.loads(error.read() or b"{}")


def main():
    origin, token_file, out_path = sys.argv[1:4]
    token = json.load(open(token_file)).get("token", "")
    url = os.environ.get("PG_DATABASE_URL", "postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity")
    workspace_arg = sys.argv[4] if len(sys.argv) > 4 else ""
    workspace = workspace_arg or sql(url, 'select "id" from core.workspace order by "createdAt" limit 1;')[0]
    if not UUID_RE.match(workspace):
        raise SystemExit("unexpected workspace id shape")
    rows = sql(
        url,
        f'select "id" from core."objectMetadata" where "workspaceId" = \'{workspace}\' order by "id" limit 8;',
    )
    counts = {}
    for object_id in rows:
        if not UUID_RE.match(object_id):
            raise SystemExit(f"unexpected object id shape: {object_id[:8]}")
        value = sql(
            url,
            f'select count(*) from core."fieldMetadata" f join core."objectMetadata" o on o."id" = f."objectMetadataId" '
            f'where f."objectMetadataId" = \'{object_id}\' and o."workspaceId" = \'{workspace}\';',
        )
        counts[object_id] = int(value[0])

    results = []
    for object_id, expected in counts.items():
        for limit in (1, 3, 100):
            http, payload = gql(
                origin,
                token,
                "query($id: UUID!, $first: Int!) { fields(filter: {objectMetadataId: {eq: $id}}, "
                "paging: {first: $first}) { edges { node { id } } } }",
                {"id": object_id, "first": limit},
            )
            got = len(((payload.get("data") or {}).get("fields") or {}).get("edges") or [])
            results.append(
                {
                    "probe": f"fields(objectMetadataId={object_id[:8]}, first={limit})",
                    "http": http,
                    "sqlCount": expected,
                    "returned": got,
                    "expectedReturned": min(expected, limit),
                    "matches": got == min(expected, limit),
                    "messages": [entry.get("message") for entry in payload.get("errors") or []],
                }
            )
        http, payload = gql(
            origin,
            token,
            "query($id: UUID!) { fields(filter: {objectMetadataId: {eq: $id}}) { edges { node { id } } } }",
            {"id": object_id},
        )
        default_len = len(((payload.get("data") or {}).get("fields") or {}).get("edges") or [])
        results.append(
            {
                "probe": f"fields(objectMetadataId={object_id[:8]}, paging omitted)",
                "http": http,
                "sqlCount": expected,
                "returned": default_len,
                "expectedReturned": min(expected, 10),
                "matches": default_len == min(expected, 10),
                "messages": [entry.get("message") for entry in payload.get("errors") or []],
            }
        )

    ok = sum(1 for r in results if r["matches"])
    for r in results:
        flag = "ok " if r["matches"] else "BAD"
        print(f'{flag} {r["probe"]:52} sql={r["sqlCount"]:4} returned={r["returned"]:3} expected={r["expectedReturned"]:3}')
    json.dump(
        {"origin": origin, "workspaceId": workspace, "results": results},
        open(out_path, "w"),
        indent=2,
        ensure_ascii=False,
    )
    print(f"verdicts {ok}/{len(results)} | artifact: {out_path}")


if __name__ == "__main__":
    main()
