import argparse
import json
import os
import subprocess
from urllib.parse import unquote
from urllib.parse import urlsplit
from urllib.parse import urlunsplit

REFERENCE_CONTAINER = os.environ.get("NUDGE_REFERENCE_CONTAINER", "infra-db-1")
STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER = (
    "20202020-64aa-4b6f-b003-9c74b97cee20"
)

SKIPPED_COLUMNS = {"workspaceId", "applicationId", "createdAt", "updatedAt", "id"}

RELATIONS = {
    "view": {
        "objectMetadataId": "objectMetadata",
        "kanbanAggregateOperationFieldMetadataId": "fieldMetadata",
        "mainGroupByFieldMetadataId": "fieldMetadata",
        "calendarFieldMetadataId": "fieldMetadata",
        "calendarEndFieldMetadataId": "fieldMetadata",
    },
    "viewField": {
        "viewId": "view",
        "fieldMetadataId": "fieldMetadata",
        "viewFieldGroupId": "viewFieldGroup",
    },
    "viewFieldGroup": {"viewId": "view"},
    "pageLayout": {
        "objectMetadataId": "objectMetadata",
        "defaultTabToFocusOnMobileAndSidePanelId": "pageLayoutTab",
    },
    "pageLayoutTab": {"pageLayoutId": "pageLayout"},
    "pageLayoutWidget": {
        "pageLayoutTabId": "pageLayoutTab",
        "objectMetadataId": "objectMetadata",
    },
    "commandMenuItem": {
        "availabilityObjectMetadataId": "objectMetadata",
        "navigationTargetObjectMetadataId": "objectMetadata",
        "coreWorkflowVersionId": "workflowVersion",
    },
    "navigationMenuItem": {
        "targetObjectMetadataId": "objectMetadata",
        "parentId": "navigationMenuItem",
    },
}

ORDERING = {
    "view": ["objectName", "position", "universalIdentifier"],
    "viewField": ["viewObjectName", "viewName", "position", "universalIdentifier"],
    "viewFieldGroup": [
        "viewObjectName",
        "viewName",
        "position",
        "universalIdentifier",
    ],
    "pageLayout": ["objectName", "type", "universalIdentifier"],
    "pageLayoutTab": ["pageLayoutObjectName", "pageLayoutType", "position", "title"],
    "pageLayoutWidget": [
        "pageLayoutObjectName",
        "pageLayoutType",
        "tabTitle",
        "position",
        "title",
        "universalIdentifier",
    ],
    "commandMenuItem": ["position", "universalIdentifier"],
    "navigationMenuItem": ["position", "universalIdentifier"],
    "timelineActivityType": ["name"],
    "role": ["label"],
}

TABLES = [
    "view",
    "viewField",
    "viewFieldGroup",
    "pageLayout",
    "pageLayoutTab",
    "pageLayoutWidget",
    "commandMenuItem",
    "navigationMenuItem",
    "timelineActivityType",
    "role",
]

REFERENCE_TABLES = sorted(
    {table for relations in RELATIONS.values() for table in relations.values()}
)


def container_url(database_url):
    parsed = urlsplit(database_url)
    host, _, _ = parsed.netloc.rpartition(":")
    credentials, _, _ = host.rpartition("@")
    prefix = credentials + "@" if credentials else ""
    return urlunsplit(parsed._replace(netloc=prefix + "localhost:5432"))


def redact(text, database_url):
    parsed = urlsplit(database_url)
    secrets = {
        parsed.username,
        parsed.password,
        unquote(parsed.username or ""),
        unquote(parsed.password or ""),
    }
    for secret in secrets:
        if secret:
            text = text.replace(secret, "***")
    return text


def run_query(database_url, sql):
    result = subprocess.run(
        [
            "docker",
            "exec",
            "-e",
            "PGOPTIONS=-c default_transaction_read_only=on",
            REFERENCE_CONTAINER,
            "psql",
            container_url(database_url),
            "-X",
            "-q",
            "-At",
            "-v",
            "ON_ERROR_STOP=1",
            "-c",
            sql,
        ],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(
            "reference query failed: %s\n%s"
            % (redact(result.stderr.strip(), database_url), sql)
        )
    return [line for line in result.stdout.splitlines() if line]


def run_records(database_url, select, source):
    rows = run_query(
        database_url,
        "select json_build_object(%s) from %s" % (select, source),
    )
    return [json.loads(line) for line in rows]


def standard_application_id(database_url, workspace_id):
    rows = run_query(
        database_url,
        "select id from core.application where \"universalIdentifier\" = '%s' "
        "and \"workspaceId\" = '%s' limit 1"
        % (STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER, workspace_id),
    )
    if not rows:
        raise SystemExit("standard application row not found for workspace")
    return rows[0]


def column_names(database_url, table):
    return run_query(
        database_url,
        "select attname from pg_attribute a join pg_class c on c.oid = a.attrelid "
        "join pg_namespace n on n.oid = c.relnamespace "
        "where n.nspname = 'core' and c.relname = '%s' and a.attnum > 0 "
        "and attname not like '%%pg.dropped%%' order by attnum" % table,
    )


def identifier_to_universal(database_url, table):
    return {
        row["id"]: row["uid"]
        for row in run_records(
            database_url,
            "'id', id::text, 'uid', \"universalIdentifier\"::text",
            'core."%s"' % table,
        )
    }


def context_maps(database_url):
    objects = {
        row["uid"]: row["name"]
        for row in run_records(
            database_url,
            "'uid', \"universalIdentifier\"::text, 'name', \"nameSingular\"",
            'core."objectMetadata"',
        )
    }
    views = {
        row["uid"]: row
        for row in run_records(
            database_url,
            "'uid', v.\"universalIdentifier\"::text, 'objectName', o.\"nameSingular\", "
            "'name', v.\"name\"",
            'core."view" v join core."objectMetadata" o on o.id = v."objectMetadataId"',
        )
    }
    layouts = {
        row["uid"]: row
        for row in run_records(
            database_url,
            "'uid', p.\"universalIdentifier\"::text, 'objectName', o.\"nameSingular\", "
            "'type', p.\"type\"::text",
            'core."pageLayout" p left join core."objectMetadata" o '
            'on o.id = p."objectMetadataId"',
        )
    }
    tabs = {
        row["uid"]: row
        for row in run_records(
            database_url,
            "'uid', t.\"universalIdentifier\"::text, 'objectName', o.\"nameSingular\", "
            "'layoutType', p.\"type\"::text, 'title', t.\"title\"",
            'core."pageLayoutTab" t join core."pageLayout" p on p.id = t."pageLayoutId" '
            'left join core."objectMetadata" o on o.id = p."objectMetadataId"',
        )
    }
    return objects, views, layouts, tabs


def translate(row, table, maps):
    relations = RELATIONS.get(table, {})
    translated = {}
    for column, value in row.items():
        if column in relations:
            reference_column = column[:-2] + "UniversalIdentifier"
            if value is None:
                translated[reference_column] = None
                continue
            reference = maps[relations[column]].get(value)
            if reference is None:
                raise SystemExit(
                    "missing universal identifier for %s.%s" % (table, column)
                )
            translated[reference_column] = reference
            continue
        if column.endswith("Id") and value is not None:
            raise SystemExit("untranslated identifier column %s.%s" % (table, column))
        translated[column] = value
    return translated


def sort_key(table, row, objects, views, layouts, tabs):
    parts = []
    for field in ORDERING[table]:
        if field == "objectName":
            parts.append(objects.get(row.get("objectMetadataUniversalIdentifier"), ""))
        elif field == "viewObjectName":
            parts.append(
                views.get(row.get("viewUniversalIdentifier"), {}).get("objectName", "")
            )
        elif field == "viewName":
            parts.append(
                views.get(row.get("viewUniversalIdentifier"), {}).get("name", "")
            )
        elif field == "pageLayoutObjectName":
            reference = row.get("pageLayoutTabUniversalIdentifier") or row.get(
                "universalIdentifier"
            )
            parts.append(tabs.get(reference, {}).get("objectName", ""))
        elif field == "pageLayoutType":
            reference = row.get("pageLayoutTabUniversalIdentifier") or row.get(
                "universalIdentifier"
            )
            parts.append(tabs.get(reference, {}).get("layoutType", ""))
        elif field == "tabTitle":
            parts.append(
                tabs.get(row.get("pageLayoutTabUniversalIdentifier"), {}).get(
                    "title", ""
                )
            )
        elif field == "type":
            parts.append(
                layouts.get(row.get("universalIdentifier"), {}).get("type", "")
            )
        else:
            value = row.get(field)
            parts.append("" if value is None else value)
    return [
        "%.6f" % part if isinstance(part, float) else str(part) for part in parts
    ]


def capture(database_url, application_id):
    maps = {
        table: identifier_to_universal(database_url, table)
        for table in REFERENCE_TABLES
    }
    objects, views, layouts, tabs = context_maps(database_url)
    payload = {
        "standardApplicationUniversalIdentifier": STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER,
        "tables": {},
    }
    for table in TABLES:
        columns = [
            column
            for column in column_names(database_url, table)
            if column not in SKIPPED_COLUMNS
        ]
        projection = ", ".join(
            "'%s', \"%s\"" % (column, column) for column in columns
        )
        rows = run_query(
            database_url,
            "select json_build_object(%s) from core.\"%s\" "
            "where \"applicationId\" = '%s'" % (projection, table, application_id),
        )
        captured = [translate(json.loads(row), table, maps) for row in rows]
        captured.sort(
            key=lambda row: sort_key(table, row, objects, views, layouts, tabs)
        )
        payload["tables"][table] = captured
    return payload


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--workspace-id", required=True)
    parser.add_argument("--database-url")
    parser.add_argument("--output", required=True)
    args = parser.parse_args()

    database_url = args.database_url or os.environ.get("NUDGE_REFERENCE_DATABASE")
    if not database_url:
        raise SystemExit(
            "NUDGE_REFERENCE_DATABASE must hold the read-only reference database url"
        )

    application_id = standard_application_id(database_url, args.workspace_id)
    payload = capture(database_url, application_id)
    payload["workspaceId"] = args.workspace_id

    with open(args.output, "w") as handle:
        json.dump(payload, handle, indent=1, sort_keys=True)
        handle.write("\n")

    print(
        json.dumps(
            {table: len(rows) for table, rows in payload["tables"].items()},
            sort_keys=True,
        )
    )


if __name__ == "__main__":
    main()
