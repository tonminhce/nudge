#!/usr/bin/env python3
"""Two record-plane probes: undefined subfield handling and the `position` value sequence.

Both legs are read-only queries (plus, on the port, one scratch record create/delete so the
sequence can be compared against the reference's stored rows).
"""

import json
import subprocess
import urllib.request

PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
PORT = "http://127.0.0.1:3041"
REF = "http://127.0.0.1:3001"
SCHEMA = "workspace_2190d9uoeg8tjf8kgv258ik1y"
OUT = (
    "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/obj-field-naming/"
    "rust/parity/backend/record-plane-strictness-2026-12-03.json"
)


def gql(origin, token, query):
    body = json.dumps({"query": query}).encode()
    request = urllib.request.Request(
        origin + "/graphql",
        data=body,
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + token},
        method="POST",
    )
    return json.load(urllib.request.urlopen(request, timeout=60))


def psql(sql):
    return subprocess.run(
        [
            PG_BIN + "/psql", "-h", "127.0.0.1", "-p", "5444", "-U", "postgres",
            "-d", "nudge_ui_parity", "-tAc", sql,
        ],
        capture_output=True,
        text=True,
    ).stdout.strip()


def main():
    port_token = json.load(open("/tmp/nudge-token-ofn-3041.json"))["token"]
    ref_token = json.load(open("/tmp/ref-token-ofn.json"))["token"]
    out = {}
    for plane, origin, token in (("port", PORT, port_token), ("reference", REF, ref_token)):
        out[plane] = {}
        out[plane]["undefined_subfield"] = gql(
            origin, token, '{ probes(first:1){ edges{ node{ id nope } } } }'
        )
        out[plane]["undefined_argument"] = gql(
            origin, token, "{ probes(paging:{first:1}){ edges{ node{ id } } } }"
        )
        out[plane]["positions"] = gql(
            origin, token, "{ probes(first:20){ edges{ node{ name position } } totalCount } }"
        )
        print(plane, "undefined_subfield:", json.dumps(out[plane]["undefined_subfield"])[:260])
        print(plane, "undefined_argument:", json.dumps(out[plane]["undefined_argument"])[:260])
        print(plane, "positions:", json.dumps(out[plane]["positions"])[:260])
    rows = []
    for name in ("ofn-pos-a", "ofn-pos-b", "ofn-pos-c"):
        created = gql(
            PORT, port_token, 'mutation { createProbe(data:{name:"%s"}){ id } }' % name
        )
        record_id = ((created.get("data") or {}).get("createProbe") or {}).get("id")
        rows.append(
            {
                "name": name,
                "id": record_id,
                "create_response": created,
                "position_after_create": psql(
                    'select "position" from %s."_probe" where id = \'%s\';' % (SCHEMA, record_id)
                ),
            }
        )
    out["port_position_sequence"] = rows
    out["port_sequence_read"] = gql(
        PORT, port_token, "{ probes(first:20){ edges{ node{ name position } } totalCount } }"
    )
    print("port create sequence:", json.dumps(rows)[:600])
    psql('delete from %s."_probe" where name like \'ofn-pos-%%\';' % SCHEMA)
    out["port_rows_after_cleanup"] = psql('select count(*) from %s."_probe";' % SCHEMA)
    print("port rows after cleanup:", out["port_rows_after_cleanup"])
    with open(OUT, "w") as handle:
        json.dump(out, handle, indent=2, sort_keys=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
