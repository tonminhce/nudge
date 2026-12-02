#!/usr/bin/env python3
"""Seed a Nudge parity database with the dashboards-plane fixture.

Usage: python3 rust/tools/seed-dashboards-fixture.py <database> [--empty-only]

Reads the widget shapes from the committed wire capture
(rust/parity/dashboards/port-layout-2026-12-01.json) and recreates them in the
target database: one DASHBOARD page layout with the captured tab and eight
widgets, plus a second DASHBOARD layout with a single empty tab so the
first-widget placeholder can be captured. Each layout gets a dashboard row in
the workspace schema because createDashboard does not provision a page layout.

Metadata references are resolved in the target database (workspace, standard
application, opportunities object) instead of copied, so the fixture survives a
database rebuild. Prints the ids the capture tooling needs.
"""

import json
import os
import subprocess
import sys

PG_PORT = 5444
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
FIXTURE = "parity/dashboards/port-layout-2026-12-01.json"
GRAPH_OBJECT = "opportunities"


def psql(database, statement, modify=False):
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
    result = subprocess.run(
        command,
        capture_output=True,
        text=True,
        env={**os.environ, "PGPASSWORD": "postgres"},
    )
    if result.returncode != 0:
        raise SystemExit(f"psql failed: {result.stderr.strip()[:400]}")
    return result.stdout.strip()


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    database = sys.argv[1]
    empty_only = "--empty-only" in sys.argv

    workspace_id = psql(database, "select id from core.workspace limit 1;")
    schema = psql(
        database,
        "select schema_name from information_schema.schemata "
        "where schema_name like 'workspace_%' limit 1;",
    )
    application_id = psql(database, "select id from core.application where name = 'Standard' limit 1;")
    object_metadata_id = psql(
        database,
        f'select id from core."objectMetadata" where "namePlural" = \'{GRAPH_OBJECT}\' limit 1;',
    )
    if not (workspace_id and schema and application_id):
        raise SystemExit("workspace/schema/application not found - sign up through the server first")

    print("database", database, "workspace", workspace_id, "schema", schema)
    print("graph objectMetadataId resolved from", GRAPH_OBJECT, "=", object_metadata_id or "none")

    rows = []
    if not empty_only:
        fixture_path = FIXTURE if os.path.exists(FIXTURE) else f"rust/{FIXTURE}"
        payload = json.load(open(fixture_path))
        layout = payload["data"]["getPageLayout"]
        tab = layout["tabs"][0]
        layout_id = "7a7a0000-0000-4000-8000-000000000001"
        tab_id = "7a7a0000-0000-4000-8000-000000000011"
        rows.append(
            (
                "layout",
                f'''insert into core."pageLayout" (id, name, "workspaceId", type, "universalIdentifier",
                        "applicationId", "createdAt", "updatedAt", "isSystemSideEffect", "isFirstTabPinned")
                    values ('{layout_id}', '{layout["name"]}', '{workspace_id}', 'DASHBOARD',
                            gen_random_uuid(), '{application_id}', now(), now(), false, false)
                    on conflict (id) do nothing;''',
            )
        )
        rows.append(
            (
                "tab",
                f'''insert into core."pageLayoutTab" (id, title, "workspaceId", position, "pageLayoutId",
                        "universalIdentifier", "applicationId", "createdAt", "updatedAt", "layoutMode", "isActive",
                        "isSystemSideEffect")
                    values ('{tab_id}', {sql_text(tab["title"])}, '{workspace_id}', 0, '{layout_id}',
                            gen_random_uuid(), '{application_id}', now(), now(), 'GRID', true, false)
                    on conflict (id) do nothing;''',
            )
        )
        for index, widget in enumerate(tab["widgets"]):
            widget_id = widget["id"]
            grid = dollar_quote(json.dumps(widget["gridPosition"]))
            position_shape = {"layoutMode": "GRID", **widget["gridPosition"]}
            position = dollar_quote(json.dumps(position_shape))
            configuration = dollar_quote(json.dumps(widget["configuration"]))
            linked_object = object_metadata_id if widget["type"] == "GRAPH" else None
            rows.append(
                (
                    f"widget {index}",
                    f'''insert into core."pageLayoutWidget" (id, "pageLayoutTabId", "workspaceId", title, type,
                            "objectMetadataId", "gridPosition", configuration, position, "universalIdentifier",
                            "applicationId", "createdAt", "updatedAt", "isActive", "isSystemSideEffect")
                        values ('{widget_id}', '{tab_id}', '{workspace_id}', {sql_text(widget["title"])},
                                '{widget["type"]}', {quote_or_null(linked_object)}, {grid}::jsonb,
                                {configuration}::jsonb, {position}::jsonb, gen_random_uuid(),
                                '{application_id}', now(), now(), true, false)
                        on conflict (id) do nothing;''',
                )
            )
        rows.append(
            (
                "dashboard",
                dashboard_sql(schema, "7a7a0000-0000-4000-8000-000000000021", "Parity Board", layout_id, 0),
            )
        )

    empty_layout_id = "7a7a0000-0000-4000-8000-000000000031"
    empty_tab_id = "7a7a0000-0000-4000-8000-000000000032"
    rows.extend(
        [
            (
                "empty layout",
                f'''insert into core."pageLayout" (id, name, "workspaceId", type, "universalIdentifier",
                        "applicationId", "createdAt", "updatedAt", "isSystemSideEffect", "isFirstTabPinned")
                    values ('{empty_layout_id}', 'Empty Parity Board', '{workspace_id}', 'DASHBOARD',
                            gen_random_uuid(), '{application_id}', now(), now(), false, false)
                    on conflict (id) do nothing;''',
            ),
            (
                "empty tab",
                f'''insert into core."pageLayoutTab" (id, title, "workspaceId", position, "pageLayoutId",
                        "universalIdentifier", "applicationId", "createdAt", "updatedAt", "layoutMode", "isActive",
                        "isSystemSideEffect")
                    values ('{empty_tab_id}', 'Tab 1', '{workspace_id}', 0, '{empty_layout_id}',
                            gen_random_uuid(), '{application_id}', now(), now(), 'GRID', true, false)
                    on conflict (id) do nothing;''',
            ),
            (
                "empty dashboard",
                dashboard_sql(schema, "7a7a0000-0000-4000-8000-000000000041", "Empty Parity Board", empty_layout_id, 1),
            ),
        ]
    )

    for label, statement in rows:
        psql(database, statement)
        print("seeded", label)

    print("capture routes:")
    if not empty_only:
        print("  /object/dashboard/7a7a0000-0000-4000-8000-000000000021")
    print("  /object/dashboard/7a7a0000-0000-4000-8000-000000000041")
    return 0


def sql_text(value):
    return "'" + (value or "").replace("'", "''") + "'"


def dollar_quote(value):
    tag = "nudgejson"
    if f"${tag}$" in value:
        raise SystemExit("fixture content collides with the dollar-quote tag")
    return f"${tag}${value}${tag}$"


def quote_or_null(value):
    return f"'{value}'" if value else "null"


def dashboard_sql(schema, dashboard_id, title, layout_id, position):
    return f'''insert into "{schema}".dashboard (id, "createdAt", "updatedAt", title, position, "pageLayoutId", "_isPrivate")
        values ('{dashboard_id}', now(), now(), {sql_text(title)}, {position}, '{layout_id}', false)
        on conflict (id) do nothing;'''


if __name__ == "__main__":
    raise SystemExit(main())
