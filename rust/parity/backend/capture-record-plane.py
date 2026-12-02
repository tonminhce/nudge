#!/usr/bin/env python3
"""Measure the custom-object RECORD plane after the `id` seed, port leg and reference leg.

Port leg: create a `probe` record, read it back through the connection and singular roots,
soft-delete it, then hard-delete so the seeded fixture table is left as found. Reference leg:
read-only — the declared root arguments and one `probes` call per argument shape.
"""

import json
import subprocess
import urllib.error
import urllib.request

PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
PORT = "http://127.0.0.1:3041"
REF = "http://127.0.0.1:3001"
DB = "nudge_ui_parity"
SCHEMA = "workspace_2190d9uoeg8tjf8kgv258ik1y"
OUT = (
    "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/obj-field-naming/"
    "rust/parity/backend/record-plane-idseed-2026-12-03.json"
)


def gql(origin, token, query, path="/graphql"):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(
        origin + path,
        data=body,
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    try:
        return json.load(urllib.request.urlopen(request, timeout=60))
    except urllib.error.HTTPError as error:
        return {"http_status": error.code, "body": error.read().decode()[:400]}


def psql(sql):
    return subprocess.run(
        [PG_BIN + "/psql", "-h", "127.0.0.1", "-p", "5444", "-U", "postgres", "-d", DB, "-tAc", sql],
        capture_output=True,
        text=True,
    ).stdout.strip()


def roots(origin, token):
    payload = gql(
        origin, token, '{ __type(name:"Query"){ fields{ name args{ name } } } }', "/metadata"
    )
    fields = ((payload.get("data") or {}).get("__type") or {}).get("fields") or []
    return {
        f["name"]: [a["name"] for a in f["args"]]
        for f in fields
        if f["name"] in ("probes", "probe", "companies")
    }


def main():
    port_token = json.load(open("/tmp/nudge-token-ofn-3041.json"))["token"]
    ref_token = json.load(open("/tmp/ref-token-ofn.json"))["token"]
    out = {
        "port_record_roots": roots(PORT, port_token),
        "reference_record_roots": roots(REF, ref_token),
        "port_rows_before": psql('select count(*) from %s."_probe";' % SCHEMA),
        "reference_probes_first": gql(REF, ref_token, "{ probes(first:2){ edges{ node{ id } } } }"),
        "reference_probes_paging": gql(
            REF, ref_token, "{ probes(paging:{first:2}){ edges{ node{ id } } } }"
        ),
        "port_probes_paging": gql(
            PORT, port_token, "{ probes(paging:{first:2}){ edges{ node{ id } } } }"
        ),
        "port_create_object_envelope": gql(
            PORT,
            port_token,
            'mutation { createProbe(data:{name:"ofn-envelope"}){ object{ id } } }',
        ),
        "port_create_flat": gql(
            PORT,
            port_token,
            'mutation { createProbe(data:{name:"ofn-flat"}){ id name position } }',
        ),
    }
    flat = (out["port_create_flat"].get("data") or {}).get("createProbe") or {}
    record_id = flat.get("id")
    if not record_id:
        envelope = ((out["port_create_object_envelope"].get("data") or {}).get("createProbe") or {})
        record_id = (envelope.get("object") or {}).get("id")
    out["port_rows_after_create"] = psql('select count(*) from %s."_probe";' % SCHEMA)
    if record_id:
        out["port_read_connection"] = gql(
            PORT,
            port_token,
            '{ probes(first:5){ edges{ node{ id name position createdAt updatedAt } } totalCount } }',
        )
        out["port_read_singular"] = gql(
            PORT, port_token, '{ probe(filter:{id:{eq:"%s"}}){ id name } }' % record_id
        )
        out["port_delete"] = gql(
            PORT, port_token, 'mutation { deleteProbe(id:"%s"){ deletedAt } }' % record_id
        )
        out["port_rows_after_soft_delete"] = psql(
            'select count(*) from %s."_probe" where "deletedAt" is null;' % SCHEMA
        )
        psql('delete from %s."_probe" where id = \'%s\';' % (SCHEMA, record_id))
    out["port_rows_after_cleanup"] = psql('select count(*) from %s."_probe";' % SCHEMA)
    out["record_id"] = record_id
    with open(OUT, "w") as handle:
        json.dump(out, handle, indent=2, sort_keys=True)
    for key in (
        "port_record_roots",
        "reference_record_roots",
        "reference_probes_first",
        "reference_probes_paging",
        "port_probes_paging",
        "port_create_object_envelope",
        "port_create_flat",
        "port_read_connection",
        "port_read_singular",
        "port_delete",
    ):
        print(key, "->", json.dumps(out.get(key))[:260])
    print(
        "rows before/after create/after soft delete/after cleanup:",
        out["port_rows_before"],
        out["port_rows_after_create"],
        out.get("port_rows_after_soft_delete"),
        out["port_rows_after_cleanup"],
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
