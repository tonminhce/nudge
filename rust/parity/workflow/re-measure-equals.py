#!/usr/bin/env python3
"""Two-sided re-measurement of the four workflow items the coverage census found equal.

The census (rust/parity/coverage-census-2026-12-05/report.md) measured these before this lane
changed the dispatch channel and the resolver. A fix can silently move one of them, so this
instrument asks the same questions again against the live reference and the live port.

Read-only by construction: every Postgres statement is a SELECT, every HTTP call is a GraphQL
introspection query, and the reference container is only read with a SELECT. Nothing writes to
twenty_ref or to its database.

Usage:
  REF_TOKEN_FILE=/tmp/ref-token-creds.json \
  PORT_ORIGIN=http://127.0.0.1:3071 PORT_TOKEN_FILE=/tmp/wf-tier-port-token.json \
    python3 rust/parity/workflow/re-measure-equals.py
Without PORT_ORIGIN the port halves are recorded as SKIPPED with the reason rather than assumed.
"""

import json
import os
import subprocess
import urllib.request
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
RUST_DIR = os.path.normpath(os.path.join(HERE, "..", ".."))
REF_ORIGIN = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
PORT_ORIGIN = os.environ.get("PORT_ORIGIN", "")
PORT_TOKEN_FILE = os.environ.get("PORT_TOKEN_FILE", "")
OUT = os.path.join(HERE, "re-measure-equals-2026-12-05.json")

PG = os.environ.get(
    "NUDGE_PG_URL_TEMPLATE",
    "postgres://postgres:postgres@127.0.0.1:5432/{db}",
)

# One SELECT per database: the workflow enums live in core (version status) and in the
# per-workspace schemas (run status, actor source). Representative oid per typname so the
# many workspace schemas of the reference do not repeat every label.
ENUM_SQL = (
    "with rep as (select min(t.oid) as oid, t.typname from pg_type t "
    "join pg_namespace n on n.oid = t.typnamespace "
    "where (n.nspname = 'core' or n.nspname like 'workspace%') "
    "and t.typname ~* 'workflow|databaseevent' group by t.typname) "
    "select r.typname, array_agg(e.enumlabel order by e.enumsortorder) "
    "from rep r join pg_enum e on e.enumtypid = r.oid group by r.typname order by r.typname;"
)

TRIGGER_KIND_SQL = (
    "select string_agg(type, ',' order by type) from (select distinct t->>'type' as type "
    "from (select jsonb_array_elements(\"triggers\"::jsonb) as t "
    "from core.\"workflowVersion\") x) y;"
)

VERSION_COUNT_SQL = 'select count(*) from core."workflowVersion";'

ENUM_TYPES = [
    "WorkflowActionType",
    "DatabaseEventAction",
    "WorkflowRunStatusEnum",
    "WorkflowStepStatusEnum",
]


def psql(db, sql):
    proc = subprocess.run(
        ["psql", PG.format(db=db), "-tA", "-c", sql],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        return {"error": proc.stderr.strip()[:200]}
    return {"rows": [line for line in proc.stdout.splitlines() if line.strip()]}


def graphql(origin, token, plane, query):
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(
        origin + plane,
        data=body,
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + token,
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=25) as res:
            return json.loads(res.read().decode())
    except Exception as error:  # recorded, never guessed over
        return {"transportError": str(error)[:200]}


def enum_order(origin, token, plane, name):
    data = graphql(
        origin,
        token,
        plane,
        '{ __type(name: "%s") { name kind enumValues { name } } }' % name,
    )
    hit = (data.get("data") or {}).get("__type") if isinstance(data, dict) else None
    if hit is None:
        return {"resolved": False, "raw": data if isinstance(data, dict) else str(data)[:160]}
    return {"resolved": True, "values": [v["name"] for v in (hit.get("enumValues") or [])]}


def compare(label, ref, port):
    if isinstance(ref, dict) and isinstance(port, dict):
        equal = ref.get("values") == port.get("values")
        return {
            "item": label,
            "reference": ref,
            "port": port,
            "orderEqual": bool(equal) if "values" in ref and "values" in port else None,
            "counts": [len(ref.get("values", [])), len(port.get("values", []))],
        }
    return {"item": label, "reference": ref, "port": port, "orderEqual": None}


def main():
    ref_token = ""
    if os.path.exists(REF_TOKEN_FILE):
        ref_token = json.load(open(REF_TOKEN_FILE)).get("token", "")

    port_token = ""
    if PORT_TOKEN_FILE and os.path.exists(PORT_TOKEN_FILE):
        port_token = json.load(open(PORT_TOKEN_FILE)).get("token", "")

    verdict = {
        "lane": "workflow-tier",
        "measuredAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "readOnly": "SELECT-only on both databases, introspection-only on both HTTP planes",
        "referenceOrigin": REF_ORIGIN,
        "portOrigin": PORT_ORIGIN or "NOT_BOOTED",
        "databases": {"reference": "twenty_ref", "port": "nudge_ui_parity"},
        "postgresEnums": {},
        "postgresTriggerKindRows": {},
        "graphql": [],
    }

    for db in ("twenty_ref", "nudge_ui_parity"):
        verdict["postgresEnums"][db] = psql(db, ENUM_SQL)
        kinds = psql(db, TRIGGER_KIND_SQL)
        count = psql(db, VERSION_COUNT_SQL)
        verdict["postgresTriggerKindRows"][db] = {
            "kinds": kinds,
            "workflowVersionRows": count.get("rows", count),
        }

    ref_live = bool(ref_token)
    port_live = bool(PORT_ORIGIN and port_token)

    for plane in ("/metadata", "/graphql"):
        for name in ENUM_TYPES:
            ref = enum_order(REF_ORIGIN, ref_token, plane, name) if ref_live else {"skipped": "no reference token"}
            if not port_live:
                port = {"skipped": "no port origin/token"}
            else:
                port = enum_order(PORT_ORIGIN, port_token, plane, name)
            if ref.get("resolved") or port.get("resolved"):
                verdict["graphql"].append(compare("%s%s" % (plane, name), ref, port))

    with open(OUT, "w") as handle:
        json.dump(verdict, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(OUT)
    for row in verdict["graphql"]:
        print(
            json.dumps(
                {
                    "item": row["item"],
                    "orderEqual": row.get("orderEqual"),
                    "counts": row.get("counts"),
                    "refResolved": (row["reference"] or {}).get("resolved"),
                    "portResolved": (row["port"] or {}).get("resolved"),
                }
            )
        )
    for db, data in verdict["postgresEnums"].items():
        print(db, "enum_rows=", len(data.get("rows", [])) if "rows" in data else data)
    print("trigger_kind_rows", json.dumps(verdict["postgresTriggerKindRows"]))


if __name__ == "__main__":
    main()
