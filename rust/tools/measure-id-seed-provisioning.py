#!/usr/bin/env python3
"""Measure what the reserved-system-field seed provisions on the wire.

Usage: python3 rust/tools/measure-id-seed-provisioning.py <origin> <port-token.json> \
        <database> <reference-probe-fields.json> <out.json>

Creates three custom objects through the port's own createOneObject, reads the
provisioned rows back from core."fieldMetadata", answers the three questions the
seed raises (one id row? at the label identifier? a caller-supplied id seeded twice?),
compares the fresh port set against the reference's stored probe field set, then
deletes the objects and reports the row counts before and after.

The port database is written; the reference side is only read from a stored capture,
so the port rows are fresh and the reference rows are the stored ones.
"""

import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request

PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
PG_PORT = 5444
PG_USER = "postgres"
PG_PASSWORD = "postgres"


def psql(database, statement):
    result = subprocess.run(
        [
            f"{PG_BIN}/psql", "-h", "127.0.0.1", "-p", str(PG_PORT),
            "-U", PG_USER, "-d", database, "-tAc", statement,
        ],
        capture_output=True,
        text=True,
        env={**os.environ, "PGPASSWORD": PG_PASSWORD},
    )
    if result.returncode != 0:
        return "ERROR: " + result.stderr.strip()[:160]
    return result.stdout.strip()


def gql(origin, token, path, query):
    request = urllib.request.Request(
        origin.rstrip("/") + path,
        data=json.dumps({"query": query}).encode(),
        headers={"content-type": "application/json", "authorization": "Bearer " + token},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        return {
            "_http": error.code,
            "_body": error.read()[:300].decode("utf8", "replace"),
        }


def create_object(origin, token, singular, plural, skip_name_field):
    object_input = (
        '{nameSingular: "%s", namePlural: "%s", labelSingular: "%s", labelPlural: "%s"%s}'
        % (singular, plural, singular.capitalize(), plural.capitalize(),
           ", skipNameField: true" if skip_name_field else "")
    )
    reply = gql(
        origin,
        token,
        "/metadata",
        'mutation { createOneObject(input: {object: %s}) { id nameSingular } }'
        % object_input,
    )
    return reply


def read_fields(database, workspace_id, object_id):
    rows = psql(
        database,
        'select "name", type, "isSystem", "isNullable", label, "defaultValue" '
        'from core."fieldMetadata" where "workspaceId"::text = \'%s\' '
        'and "objectMetadataId"::text = \'%s\' order by "createdAt", "name";'
        % (workspace_id, object_id),
    )
    fields = []
    for line in (rows or "").splitlines():
        parts = line.split("|")
        if len(parts) == 6:
            fields.append({
                "name": parts[0],
                "type": parts[1],
                "isSystem": parts[2],
                "isNullable": parts[3],
                "label": parts[4],
                "defaultValue": parts[5],
            })
    return fields, rows if fields else rows


def object_row(database, object_id):
    return psql(
        database,
        'select "nameSingular", "labelIdentifierFieldMetadataId" from core."objectMetadata" '
        'where id::text = \'%s\';' % object_id,
    )


def label_field_name(database, field_id):
    if not field_id or field_id.startswith("ERROR"):
        return None
    return psql(database, 'select "name" from core."fieldMetadata" where id::text = \'%s\';' % field_id)


def main():
    origin, token_file, database, reference_file, out = sys.argv[1:6]
    token = json.load(open(token_file))["token"]
    workspace_id = json.load(open(token_file)).get("workspaceId")
    if not workspace_id:
        workspace_id = psql(
            database, 'select id::text from core.workspace order by "createdAt" limit 1;'
        )
    reference = json.load(open(reference_file))["probeTypeFields"]

    artifact = {
        "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "origin": origin,
        "workspaceId": workspace_id,
        "binary": os.environ.get("PORT_BINARY_MD5"),
        "portBuild": os.environ.get("PORT_BUILD_TREE"),
        "referenceSide": {
            "source": "stored capture probe-fields-reference-2026-12-03.json",
            "note": "read-only: the reference workspace is never written by this probe, "
                    "so the port object is fresh and the reference field set is the stored one",
            "probeTypeFields": reference,
        },
        "before": {
            "objectMetadata": psql(database, 'select count(*) from core."objectMetadata";'),
            "fieldMetadata": psql(database, 'select count(*) from core."fieldMetadata";'),
        },
        "objects": [],
        "cleanup": {},
    }

    cases = [
        ("idseedname", "idseednames", False),
        ("idseednoname", "idseednonames", True),
        ("idseeddup", "idseeddups", False),
    ]
    created = []
    for singular, plural, skip in cases:
        reply = create_object(origin, token, singular, plural, skip)
        node = (reply.get("data") or {}).get("createOneObject") or {}
        entry = {
            "nameSingular": singular,
            "skipNameFieldRequested": skip,
            "mutation": node or reply,
            "objectId": node.get("id"),
        }
        created.append((singular, node.get("id")))
        if not node.get("id"):
            artifact["objects"].append(entry)
            continue
        fields, raw = read_fields(database, workspace_id, node["id"])
        obj = object_row(database, node["id"])
        parts = (obj or "").split("|")
        label_id = parts[1] if len(parts) == 2 else None
        entry["fieldRowCount"] = len(fields)
        entry["fields"] = fields
        entry["fieldNames"] = [f["name"] for f in fields]
        entry["idRowCount"] = sum(1 for f in fields if f["name"] == "id")
        entry["labelIdentifierFieldMetadataId"] = label_id
        entry["labelIdentifierFieldName"] = label_field_name(database, label_id)
        entry["rawFieldRows"] = raw
        artifact["objects"].append(entry)

    artifact["skipNameFieldSelectionOnPortObjectDto"] = gql(
        origin,
        token,
        "/metadata",
        "{ objects(paging:{first:1}) { edges { node { id skipNameField } } } }",
    )

    dup_case = next((e for e in artifact["objects"] if e["nameSingular"] == "idseeddup"), {})
    if dup_case.get("objectId"):
        reply = gql(
            origin,
            token,
            "/metadata",
            'mutation { createOneField(input: { field: { type: UUID, name: "id", '
            'label: "Identifier", objectMetadataId: "%s" } }) { id name } }'
            % dup_case["objectId"],
        )
        dup_case["callerIdFieldMutation"] = (reply.get("data") or {}).get("createOneField") or reply
        fields, raw = read_fields(database, workspace_id, dup_case["objectId"])
        dup_case["fieldRowCountAfterCallerId"] = len(fields)
        dup_case["idRowCountAfterCallerId"] = sum(1 for f in fields if f["name"] == "id")
        dup_case["fieldsAfterCallerId"] = fields

    for entry in artifact["objects"]:
        names = set(entry.get("fieldNames") or [])
        reference_scalars = {s.split()[0] for s in reference["scalars"]}
        entry["vsReferenceStoredScalars"] = {
            "referenceHasPortLacks": sorted(reference_scalars - names),
            "portHasReferenceLacks": sorted(names - reference_scalars),
            "idPresent": "id" in names,
        }

    artifact["before"] = artifact["before"]
    for singular, object_id in created:
        if not object_id:
            continue
        reply = gql(
            origin,
            token,
            "/metadata",
            'mutation { deleteOneObject(input: { id: "%s" }) { id } }' % object_id,
        )
        artifact["cleanup"][singular] = {
            "mutation": (reply.get("data") or {}).get("deleteOneObject") or reply,
            "fieldRowsStillPresent": psql(
                database,
                'select count(*) from core."fieldMetadata" where "objectMetadataId"::text = \'%s\';'
                % object_id,
            ),
            "objectRowsStillPresent": psql(
                database,
                'select count(*) from core."objectMetadata" where id::text = \'%s\';' % object_id,
            ),
        }
    artifact["after"] = {
        "objectMetadata": psql(database, 'select count(*) from core."objectMetadata";'),
        "fieldMetadata": psql(database, 'select count(*) from core."fieldMetadata";'),
    }

    json.dump(artifact, open(out, "w"), indent=1)
    print("wrote", out)
    for entry in artifact["objects"]:
        print(
            "  %-14s rows=%s idRows=%s label=%s skipped=%s"
            % (
                entry["nameSingular"],
                entry.get("fieldRowCount"),
                entry.get("idRowCount"),
                entry.get("labelIdentifierFieldName"),
                entry.get("skipNameFieldRequested"),
            )
        )
    print("  after caller id create: rows=%s idRows=%s" % (
        dup_case.get("fieldRowCountAfterCallerId"), dup_case.get("idRowCountAfterCallerId")))
    print("  counts before", artifact["before"], "after", artifact["after"])
    return 0


if __name__ == "__main__":
    sys.exit(main())
