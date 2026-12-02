#!/usr/bin/env python3
"""Capture port-side evidence for the custom-object field families.

Runs against the lane's own nudge-server instance (PORT argument) and writes a committed
artifact next to the differ output: the post-fix field set of the seeded Probe object, the
field set of a scratch object created through the port's createOneObject, the metadata row
counts before and after the scratch destroy, and the record-plane answer for the seeded
system fields. No request in this file targets the reference instance.
"""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

WORKTREE = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/obj-field-naming"
ARTIFACT = os.environ.get(
    "OBJ_VERIFY_OUT",
    f"{WORKTREE}/rust/parity/backend/obj-field-naming-port-verify-2026-12-03.json",
)
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin/psql"
DATABASE = os.environ.get("NUDGE_PARITY_DB", "nudge_ui_parity")


def token():
    return json.load(open(os.environ.get("PORT_TOKEN_FILE_TMP", "/tmp/ofn-token3025.json")))["token"]


def post(origin, query, variables=None, root="/metadata"):
    payload = {"query": query}
    if variables:
        payload["variables"] = variables
    request = urllib.request.Request(
        f"{origin}{root}",
        data=json.dumps(payload).encode(),
        headers={
            "Content-Type": "application/json",
            "Authorization": f"Bearer {token()}",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            return json.loads(response.read())
    except urllib.error.HTTPError as error:
        return {
            "_http": error.code,
            "_body": error.read()[:400].decode("utf8", "replace"),
        }


def psql(query):
    result = subprocess.run(
        [
            PG_BIN,
            "-h",
            "127.0.0.1",
            "-p",
            os.environ.get("NUDGE_PG_PORT", "5444"),
            "-U",
            "postgres",
            "-d",
            DATABASE,
            "-tAc",
            query,
        ],
        capture_output=True,
        text=True,
        env={**os.environ, "PGPASSWORD": "postgres", "LC_ALL": "C"},
    )
    return (result.stdout or result.stderr).strip()


def table_row_count(singular):
    qualified = psql(
        "select table_schema || '.' || table_name from information_schema.tables"
        " where table_schema like 'workspace_' || chr(37) || ' and table_name = ' || quote_literal('_"
        + singular
        + "') limit 1;"
    )
    if not qualified or "." not in qualified:
        return {"table": qualified, "count": None}
    return {"table": qualified, "count": psql("select count(*) from " + qualified + ";")}


def object_ids(origin):
    response = post(origin, "{ objects(paging:{first:1000}){ edges{ node{ id nameSingular } } } }")
    edges = ((response.get("data") or {}).get("objects") or {}).get("edges") or []
    return {edge["node"]["nameSingular"]: edge["node"]["id"] for edge in edges}


def field_set(origin, object_id):
    response = post(
        origin,
        'query FieldSet($filter: FieldFilterOneInput!) { fields(filter: $filter) { edges { node {'
        " name label type isNullable isSystem isUnique settings } } } }",
        {"filter": {"objectMetadataId": {"eq": object_id}}},
    )
    if response.get("errors"):
        response = post(
            origin,
            '{ fields(filter:{objectMetadataId:{eq:"%s"}}){ edges{ node{'
            " name label type isNullable isSystem isUnique settings } } } }" % object_id,
        )
    edges = ((response.get("data") or {}).get("fields") or {}).get("edges") or []
    nodes = [edge.get("node") or {} for edge in edges]
    return {
        "error": response.get("errors"),
        "order": [node.get("name") for node in nodes],
        "fields": [
            {
                "name": node.get("name"),
                "label": node.get("label"),
                "type": node.get("type"),
                "isNullable": node.get("isNullable"),
                "isSystem": node.get("isSystem"),
                "isUnique": node.get("isUnique"),
                "settings": node.get("settings"),
            }
            for node in nodes
        ],
    }


def ddl_columns(object_id):
    singular = psql(
        "select \"nameSingular\" from core.\"objectMetadata\" where \"id\"::text = '%s';" % object_id
    )
    if not singular:
        return {"nameSingular": None}
    columns = psql(
        "select c.table_schema || '.' || c.table_name || '.' || c.column_name || '|' || c.data_type"
        " from information_schema.columns c"
        " where c.table_schema like 'workspace_' || chr(37) || ' and c.table_name = ' || quote_literal('_"
        + singular
        + "') order by c.ordinal_position;"
    )
    rows = psql(
        "select count(*) from information_schema.columns"
        " where table_schema like 'workspace_' || chr(37) || ' and table_name = ' || quote_literal('_"
        + singular
        + "');"
    )
    return {
        "nameSingular": singular,
        "columns": columns.splitlines(),
        "column_count": rows,
    }


def main():
    origin = (sys.argv[1] if len(sys.argv) > 1 else "http://localhost:3025").rstrip("/")
    evidence = {"origin": origin, "database": DATABASE}
    ids = object_ids(origin)
    evidence["object_count"] = len(ids)
    probe_id = ids.get("probe")
    if not probe_id:
        print("the seeded probe object is missing from this workspace")
        return 1
    evidence["probe_after_reseed"] = field_set(origin, probe_id)
    evidence["probe_ddl"] = ddl_columns(probe_id)

    counts = {
        "objectMetadata": psql('select count(*) from core."objectMetadata";'),
        "fieldMetadata": psql('select count(*) from core."fieldMetadata";'),
        "indexMetadata": psql('select count(*) from core."indexMetadata";'),
    }
    evidence["metadata_rows_before_scratch"] = counts

    created = post(
        origin,
        'mutation { createOneObject(input: {object: {nameSingular: "recordprobe", namePlural: "recordprobes",'
        ' labelSingular: "Recordprobe", labelPlural: "Recordprobes", icon: "IconSettings", color: "#1fb16e"}})'
        ' { id nameSingular } }',
    )
    evidence["create_scratch"] = created
    node = (created.get("data") or {}).get("createOneObject") or {}
    scratch_id = node.get("id")
    if not scratch_id:
        print("scratch create failed:", json.dumps(created)[:300])
        return 1
    scratch_ids = object_ids(origin)
    evidence["scratch_new_object"] = field_set(origin, scratch_ids.get("recordprobe"))
    evidence["scratch_ddl"] = ddl_columns(scratch_ids.get("recordprobe"))
    base_columns = {}
    for column in evidence["scratch_ddl"].get("columns") or []:
        name = column.split(".")[-1].split("|")[0]
        if name in ("id", "createdAt", "updatedAt", "deletedAt"):
            base_columns[name] = base_columns.get(name, 0) + 1
    evidence["scratch_base_column_counts"] = base_columns

    evidence["scratch_record_create_singular"] = post(
        origin,
        'mutation { createRecordprobe(data: {name: "row-one"}) { id } }',
    )
    evidence["scratch_record_create_one_prefixed"] = post(
        origin,
        'mutation { createOnerecordprobe(data: {name: "row-two"}) { id } }',
    )
    evidence["scratch_record_read"] = post(
        origin,
        '{ recordprobes(paging:{first:5}){ edges{ node{ id name position createdAt } } } }',
    )
    evidence["scratch_record_count_after_create"] = table_row_count("recordprobe")
    evidence["probe_record_count"] = table_row_count("probe")

    destroyed = post(
        origin,
        'mutation { deleteOneObject(input: {id: "%s"}) { id nameSingular } }' % scratch_id,
    )
    evidence["destroy_scratch"] = destroyed
    evidence["metadata_rows_after_scratch"] = {
        "objectMetadata": psql('select count(*) from core."objectMetadata";'),
        "fieldMetadata": psql('select count(*) from core."fieldMetadata";'),
        "indexMetadata": psql('select count(*) from core."indexMetadata";'),
    }
    if not (destroyed.get("data") or {}).get("deleteOneObject"):
        evidence["destroy_fallback"] = post(
            origin,
            'mutation { destroyOneObject(filter: {id: {eq: "%s"}}) { id } }' % scratch_id,
        )

    with open(ARTIFACT, "w") as handle:
        json.dump(evidence, handle, indent=2, sort_keys=True)

    print("wrote", ARTIFACT)
    print("probe order:", evidence["probe_after_reseed"]["order"])
    print("scratch order:", evidence["scratch_new_object"]["order"])
    print("scratch types:", json.dumps(
        [[field["name"], field["type"], field["isNullable"]] for field in evidence["scratch_new_object"]["fields"]]
    ))
    print("metadata rows:", counts, "->", evidence["metadata_rows_after_scratch"])
    print("record create:", json.dumps(evidence["scratch_record_create_singular"])[:260])
    print("record create one-prefixed:", json.dumps(evidence["scratch_record_create_one_prefixed"])[:200])
    print("record read:", json.dumps(evidence["scratch_record_read"])[:260])
    print("scratch ddl:", json.dumps(evidence["scratch_ddl"]["columns"])[:400])
    print("scratch base columns:", json.dumps(evidence["scratch_base_column_counts"]))
    print("probe field rows:", len(evidence["probe_after_reseed"]["fields"]))
    print("destroy:", json.dumps(destroyed)[:200])
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
