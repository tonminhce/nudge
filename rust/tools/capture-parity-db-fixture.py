#!/usr/bin/env python3
"""Read-only dump of the parity fixture's custom-object state.

Answers two questions the GraphQL differ cannot see: whether the port's probe
object carries core.searchFieldMetadata rows, and what its record table's
searchVector column actually generates. Every statement is a SELECT.

usage: python3 tools/capture-parity-db-fixture.py [database] [out.json]
env:   NUDGE_PARITY_PG_PORT (5432), NUDGE_PARITY_PG_BIN (/opt/homebrew/opt/postgresql@17/bin)
"""
import json
import os
import subprocess
import sys

PG_BIN = os.environ.get("NUDGE_PARITY_PG_BIN", "/opt/homebrew/opt/postgresql@17/bin")
PG_PORT = os.environ.get("NUDGE_PARITY_PG_PORT", "5432")

STATEMENTS = {
    "workspaces": """
        select json_agg(json_build_object('id', w.id, 'createdAt', w."createdAt",
                                          'activationStatus', w."activationStatus",
                                          'databaseSchema', w."databaseSchema",
                                          'subdomain', w."subdomain")
                         order by w."createdAt")
        from core.workspace w
    """,
    "customObjectMetadataRows": """
        select json_agg(to_jsonb(o) order by o."nameSingular")
        from core."objectMetadata" o
        where o."isSystem" = false
    """,
    "probeFields": """
        select json_agg(json_build_object('name', f."name", 'type', f."type", 'createdAt', f."createdAt")
                         order by f."createdAt", f."name")
        from core."fieldMetadata" f
        join core."objectMetadata" o on o.id = f."objectMetadataId"
        where o."nameSingular" = 'probe'
    """,
    "searchFieldMetadataPerObject": """
        select json_agg(row_to_json(x))
        from (
            select o."nameSingular" as object_name, count(*) as rows
            from core."searchFieldMetadata" s
            join core."objectMetadata" o on o.id = s."objectMetadataId"
            group by o."nameSingular"
        ) x
    """,
    "searchFieldMetadataTotal": """
        select count(*) from core."searchFieldMetadata"
    """,
    "searchVectorExpressions": """
        select json_agg(json_build_object('schema', c.table_schema, 'table', c.table_name,
                                          'is_generated', c.is_generated, 'expression', c.generation_expression))
        from information_schema.columns c
        where c.table_schema like 'workspace_%'
          and c.column_name = 'searchVector'
          and c.table_name in ('_probe', '_recordprobe', 'person', 'company', 'shortLink')
    """,
    "probeTables": """
        select json_agg(row_to_json(x))
        from (
            select table_schema, table_name
            from information_schema.tables
            where table_schema like 'workspace_%'
              and table_name in ('_probe', '_recordprobe')
        ) x
    """,
}


def psql(database, statement):
    command = [
        f"{PG_BIN}/psql",
        "-h",
        "127.0.0.1",
        "-p",
        PG_PORT,
        "-U",
        "postgres",
        "-d",
        database,
        "-tAc",
        " ".join(statement.split()),
    ]
    result = subprocess.run(
        command, capture_output=True, text=True, env={**os.environ, "PGPASSWORD": "postgres"}
    )
    if result.returncode != 0:
        lines = [line for line in result.stderr.splitlines() if line.strip()]
        return {"_error": lines[0] if lines else "psql failed"}
    text = result.stdout.strip()
    if not text:
        return None
    try:
        return json.loads(text)
    except json.JSONDecodeError:
        return text


def as_list(value):
    return value if isinstance(value, list) else []


def main():
    database = sys.argv[1] if len(sys.argv) > 1 else "nudge_ui_parity"
    out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(
        os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
        "parity",
        "backend",
        "parity-db-fixture-2026-12-03.json",
    )
    for name, statement in STATEMENTS.items():
        if not " ".join(statement.split()).lower().startswith("select"):
            raise SystemExit(f"refusing non-select statement: {name}")
    checks = {name: psql(database, statement) for name, statement in STATEMENTS.items()}
    probe_fields = as_list(checks["probeFields"])
    search_objects = sorted(r["object_name"] for r in as_list(checks["searchFieldMetadataPerObject"]) if r)
    summary = {
        "probeFieldCount": len(probe_fields),
        "probeFieldNames": sorted(f["name"] for f in probe_fields),
        "searchFieldMetadataObjectCount": len(search_objects),
        "searchFieldMetadataObjects": search_objects,
        "probeHasSearchFieldMetadataRows": "probe" in search_objects,
        "probeSearchVectorExpressions": sorted(
            {
                f'{r["schema"]}.{r["table"]}: {r["expression"]}'
                for r in as_list(checks["searchVectorExpressions"])
                if r and r["table"].startswith("_probe")
            }
        ),
    }
    payload = {"database": database, "pgPort": PG_PORT, "readOnly": True, "summary": summary, "checks": checks}
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=1, sort_keys=True)
    print("wrote", out)
    print(
        "probe fields:", summary["probeFieldCount"],
        "| searchFieldMetadata objects:", summary["searchFieldMetadataObjectCount"],
        "| probe linked:", summary["probeHasSearchFieldMetadataRows"],
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
