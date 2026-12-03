#!/usr/bin/env python3
"""Seed the union-configuration lane database with page-layout widgets.

Inserts one DASHBOARD page layout, one GRID tab and nine widgets in the probe
workspace: the eight configuration members the port renders plus a
FieldsConfiguration widget shaped after the reference record page. The
BarChartConfiguration row deliberately carries a `url` key that belongs to
IframeConfiguration so a non-union-aware projection leaks it.

Usage: python3 rust/parity/union-configuration/seed-union-widgets.py <database>
"""

import json
import os
import subprocess
import sys

PG_PORT = 5444
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"
WORKSPACE = "225e7928-607e-438c-b6c2-950a7b675206"
LAYOUT = "7b7b0000-0000-4000-8000-000000000001"
TAB = "7b7b0000-0000-4000-8000-000000000011"

WIDGETS = [
    (
        "7b7b0000-0000-4000-8000-000000000101",
        "FIELDS",
        "Fields",
        {
            "configurationType": "FIELDS",
            "viewId": "7dd189d2-5d31-4159-9840-2098f4f5649d",
            "newFieldDefaultVisibility": True,
            "shouldAllowUserToSeeHiddenFields": None,
        },
    ),
    (
        "7b7b0000-0000-4000-8000-000000000102",
        "GRAPH",
        "Vertical Bar Chart",
        {
            "configurationType": "BAR_CHART",
            "layout": "VERTICAL",
            "aggregateFieldMetadataId": "amount",
            "primaryAxisGroupByFieldMetadataId": "stage",
            "color": "CINNAMON",
            "isCumulative": False,
            "url": "https://leaked.invalid",
        },
    ),
    (
        "7b7b0000-0000-4000-8000-000000000103",
        "GRAPH",
        "Line Chart",
        {
            "configurationType": "LINE_CHART",
            "aggregateFieldMetadataId": "amount",
            "primaryAxisGroupByFieldMetadataId": "createdAt",
            "primaryAxisDateGranularity": "MONTH",
            "isStacked": False,
        },
    ),
    (
        "7b7b0000-0000-4000-8000-000000000104",
        "GRAPH",
        "Pie Chart",
        {
            "configurationType": "PIE_CHART",
            "aggregateFieldMetadataId": "amount",
            "groupByFieldMetadataId": "stage",
            "showCenterMetric": True,
            "displayLegend": True,
        },
    ),
    (
        "7b7b0000-0000-4000-8000-000000000105",
        "GRAPH",
        "Aggregate Chart",
        {
            "configurationType": "AGGREGATE_CHART",
            "aggregateFieldMetadataId": "amount",
            "aggregateOperation": "SUM",
            "label": "Total revenue",
            "prefix": "$",
        },
    ),
    (
        "7b7b0000-0000-4000-8000-000000000106",
        "RECORD_TABLE",
        "People table",
        {
            "configurationType": "RECORD_TABLE",
            "viewId": "11111111-2222-3333-4444-555555555555",
            "recordLimit": 10,
            "isUIEditable": True,
        },
    ),
    (
        "7b7b0000-0000-4000-8000-000000000107",
        "IFRAME",
        "Market frame",
        {
            "configurationType": "IFRAME",
            "url": "https://www.tradingview.com/embed-widget/hotlists/?locale=en",
        },
    ),
    (
        "7b7b0000-0000-4000-8000-000000000108",
        "STANDALONE_RICH_TEXT",
        "Notes block",
        {
            "configurationType": "STANDALONE_RICH_TEXT",
            "body": {"tiptap": "{\"type\":\"doc\",\"content\":[]}"},
        },
    ),
    (
        "7b7b0000-0000-4000-8000-000000000109",
        "FRONT_COMPONENT",
        "Front block",
        {
            "configurationType": "FRONT_COMPONENT",
            "frontComponentId": "99999999-8888-7777-6666-555555555555",
            "headerCommandMenuItemUniversalIdentifiers": [],
        },
    ),
]


def psql(database, statement):
    env = {**os.environ, "PGPASSWORD": "postgres"}
    result = subprocess.run(
        [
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
        ],
        capture_output=True,
        text=True,
        env=env,
    )
    if result.returncode != 0:
        raise SystemExit(f"psql failed: {result.stderr.strip()[:400]}")
    return result.stdout.strip()


def json_text(value):
    return "$nudgejson$" + json.dumps(value) + "$nudgejson$"


def main():
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    database = sys.argv[1]
    application = psql(
        database,
        f"select id from core.application where name = 'Standard' and \"workspaceId\" = '{WORKSPACE}' limit 1;",
    )
    if not application:
        raise SystemExit("no Standard application in the probe workspace")

    psql(
        database,
        f'''insert into core."pageLayout" (id, name, "workspaceId", type, "universalIdentifier",
                "applicationId", "createdAt", "updatedAt", "isSystemSideEffect", "isFirstTabPinned")
            values ('{LAYOUT}', 'Union Parity Board', '{WORKSPACE}', 'DASHBOARD',
                    gen_random_uuid(), '{application}', now(), now(), false, false)
            on conflict (id) do update set name = excluded.name;''',
    )
    psql(
        database,
        f'''insert into core."pageLayoutTab" (id, title, "workspaceId", position, "pageLayoutId",
                "universalIdentifier", "applicationId", "createdAt", "updatedAt", "layoutMode",
                "isActive", "isSystemSideEffect")
            values ('{TAB}', 'Tab 1', '{WORKSPACE}', 0, '{LAYOUT}', gen_random_uuid(),
                    '{application}', now(), now(), 'GRID', true, false)
            on conflict (id) do nothing;''',
    )

    for index, (widget_id, widget_type, title, configuration) in enumerate(WIDGETS):
        grid = {"row": index * 4, "column": (index % 3) * 4, "rowSpan": 4, "columnSpan": 4}
        position = dict(grid)
        position["layoutMode"] = "GRID"
        grid_sql = json_text(grid)
        configuration_sql = json_text(configuration)
        position_sql = json_text(position)
        psql(
            database,
            f'''insert into core."pageLayoutWidget" (id, "pageLayoutTabId", "workspaceId", title,
                        type, "gridPosition", configuration, position, "universalIdentifier",
                        "applicationId", "createdAt", "updatedAt", "isActive", "isSystemSideEffect")
                    values ('{widget_id}', '{TAB}', '{WORKSPACE}', '{title}', '{widget_type}',
                            {grid_sql}::jsonb, {configuration_sql}::jsonb,
                            {position_sql}::jsonb,
                            gen_random_uuid(), '{application}', now(), now(), true, false)
                    on conflict (id) do update set configuration = excluded.configuration;''',
        )

    print("seeded layout", LAYOUT, "tab", TAB, "widgets", len(WIDGETS), "database", database)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
