import argparse
import json
import os
import re
import subprocess
from urllib.parse import unquote
from urllib.parse import urlsplit
from urllib.parse import urlunsplit

REFERENCE_CONTAINER = os.environ.get("NUDGE_REFERENCE_CONTAINER", "infra-db-1")
STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER = (
    "20202020-64aa-4b6f-b003-9c74b97cee20"
)
UUID_PATTERN = re.compile(
    r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"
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
    "viewGroup": {"viewId": "view"},
    "viewFilter": {
        "viewId": "view",
        "fieldMetadataId": "fieldMetadata",
        "viewFilterGroupId": "viewFilterGroup",
        "relationTargetFieldMetadataId": "fieldMetadata",
    },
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
    "viewGroup": [
        "viewObjectName",
        "viewName",
        "position",
        "universalIdentifier",
    ],
    "viewFilter": [
        "viewObjectName",
        "viewName",
        "fieldMetadataUniversalIdentifier",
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
    "viewGroup",
    "viewFilter",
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


def require_uuid(value, label):
    if not UUID_PATTERN.fullmatch(value.strip().lower()):
        raise SystemExit("%s must be a uuid" % label)
    return value.strip().lower()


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
    return require_uuid(rows[0], "standard application id")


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


def core_tables(database_url):
    return run_query(
        database_url,
        "select c.relname from pg_class c join pg_namespace n on n.oid = c.relnamespace "
        "where n.nspname = 'core' and c.relkind = 'r' "
        "and exists (select 1 from pg_attribute a where a.attrelid = c.oid "
        "and a.attname = 'id' and a.attnum > 0) "
        "and exists (select 1 from pg_attribute a where a.attrelid = c.oid "
        "and a.attname = 'universalIdentifier' and a.attnum > 0) order by 1",
    )


def nested_identifier_maps(database_url, workspace_id):
    maps = {}
    for table in core_tables(database_url):
        scoped = bool(
            run_query(
                database_url,
                "select 1 from pg_attribute a join pg_class c on c.oid = a.attrelid "
                "join pg_namespace n on n.oid = c.relnamespace "
                "where n.nspname = 'core' and c.relname = '%s' "
                "and a.attname = 'workspaceId' limit 1" % table,
            )
        )
        source = (
            '(select id, "universalIdentifier" from core."%s" where "workspaceId" = \'%s\') "%s"'
            % (table, workspace_id, table)
            if scoped
            else 'core."%s"' % table
        )
        for row in run_records(
            database_url,
            "'id', id::text, 'uid', \"universalIdentifier\"::text",
            source,
        ):
            claimed = maps.get(row["id"])
            if claimed is not None and claimed[0] != table:
                raise SystemExit(
                    "reference identifier %s belongs to both %s and %s"
                    % (row["id"], claimed[0], table)
                )
            maps[row["id"]] = (table, row["uid"])
    return maps


def remap_nested(value, maps, tally, path):
    if isinstance(value, dict):
        return {
            key: remap_nested(item, maps, tally, "%s.%s" % (path, key))
            for key, item in value.items()
        }
    if isinstance(value, list):
        return [
            remap_nested(item, maps, tally, "%s[%d]" % (path, index))
            for index, item in enumerate(value)
        ]
    if not isinstance(value, str):
        return value

    def replace(match):
        reference = maps.get(match.group(0))
        if reference is None:
            return match.group(0)
        table, universal_identifier = reference
        marker = "@@nudge:%s:%s@@" % (table, universal_identifier)
        tally["counts"]["%s.%s" % (path, table)] = (
            tally["counts"].get("%s.%s" % (path, table), 0) + 1
        )
        tally["markers"].add(marker)
        tally["replaced"].add(match.group(0))
        return marker

    return UUID_PATTERN.sub(replace, value)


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


def translate(row, table, maps, nested, tally):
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
        translated[column] = remap_nested(
            value, nested, tally, "%s.%s" % (table, column)
        )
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


def capture(database_url, workspace_id, application_id):
    maps = {
        table: identifier_to_universal(database_url, table)
        for table in REFERENCE_TABLES
    }
    nested = nested_identifier_maps(database_url, workspace_id)
    tally = {"counts": {}, "markers": set(), "replaced": set()}
    objects, views, layouts, tabs = context_maps(database_url)
    payload = {
        "standardApplicationUniversalIdentifier": STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER,
        "nestedIdentifiers": {},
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
        captured = [
            translate(json.loads(row), table, maps, nested, tally) for row in rows
        ]
        captured.sort(
            key=lambda row: sort_key(table, row, objects, views, layouts, tabs)
        )
        payload["tables"][table] = captured
    payload["nestedIdentifiers"] = {
        "counts": dict(sorted(tally["counts"].items())),
        "markers": sorted(tally["markers"]),
        "referenceIdentifiers": sorted(tally["replaced"]),
    }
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

    workspace_id = require_uuid(args.workspace_id, "--workspace-id")
    require_uuid(STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER, "standard application uid")

    application_id = standard_application_id(database_url, workspace_id)
    payload = capture(database_url, workspace_id, application_id)
    payload["workspaceId"] = workspace_id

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
