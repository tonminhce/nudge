#!/usr/bin/env python3
"""Seed a populated coreWorkflows case into the PORT parity database.

The reference workspace holds zero workflows, so the populated branch cannot be captured
two-sided. This script builds the value branches on the port only and every row it writes is
named `CW-PARITY ...` so `--teardown` removes exactly what it added.

NEVER point this at the reference: it writes.

Usage:
  python3 rust/parity/workflow-roots/seed-port-workflows.py [--db nudge_ui_parity] [--workspace <id>]
  python3 rust/parity/workflow-roots/seed-port-workflows.py --teardown
"""

import argparse
import json
import subprocess
import sys

PSQL = "/opt/homebrew/opt/postgresql@17/bin/psql"
PGPORT = "5444"
NAME_PREFIX = "CW-PARITY"
MANIFEST = "/tmp/cw-parity-seed.json"


def psql(database, sql):
    env = {"PGPASSWORD": "postgres", "PATH": "/usr/bin:/bin:/opt/homebrew/bin"}
    result = subprocess.run(
        [PSQL, "-h", "127.0.0.1", "-p", PGPORT, "-U", "postgres", "-d", database,
         "-v", "ON_ERROR_STOP=1", "-tAc", sql],
        env=env,
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        raise SystemExit(f"psql failed: {result.stderr.strip()}")
    return result.stdout.strip()


def resolve_reader(database, workspace):
    rows = psql(
        database,
        "select id from core.\"userWorkspace\" where \"workspaceId\" = '"
        + workspace
        + "' order by \"createdAt\" limit 1",
    ).splitlines()
    if not rows:
        raise SystemExit("the parity workspace has no user workspace to read as")
    return rows[0]


def resolve_application(database, workspace):
    rows = psql(
        database,
        "select id from core.\"application\" where \"workspaceId\" = '"
        + workspace
        + "' and state = 'INSTALLED' order by \"createdAt\" limit 1",
    ).splitlines()
    if not rows:
        raise SystemExit("the parity workspace has no installed application")
    return rows[0]


def teardown(database):
    drop_runs_known(database)
    psql(
        database,
        f"""DELETE FROM core."workflowVersion" WHERE "coreWorkflowId" IN
  (SELECT id FROM core."workflow" WHERE name LIKE '{NAME_PREFIX}%');
DELETE FROM core."workflow" WHERE name LIKE '{NAME_PREFIX}%';
DELETE FROM core."userWorkspace" WHERE "userId" IN
  (SELECT id FROM core."user" WHERE email LIKE 'cw-parity%');
DELETE FROM core."user" WHERE email LIKE 'cw-parity%';""",
    )


def drop_runs(database, schema):
    psql(
        database,
        f"DELETE FROM \"{schema}\".\"workflowRun\" WHERE name LIKE '{NAME_PREFIX}%'",
    )


def seed(database, workspace):
    reader = resolve_reader(database, workspace)
    application = resolve_application(database, workspace)
    other_user = "7f1a0000-0000-4000-8000-00000000c001"
    other_uw = "7f1a0000-0000-4000-8000-00000000c002"

    schema_row = psql(
        database,
        "select \"databaseSchema\" from core.\"workspace\" where id = '" + workspace + "'",
    )
    schema = schema_row.splitlines()[0]

    sql = f"""
INSERT INTO core."user" (id, email, "firstName", "lastName")
  VALUES ('{other_user}', 'cw-parity-other@example.com', 'Parity', 'Other')
  ON CONFLICT (id) DO NOTHING;
INSERT INTO core."userWorkspace" (id, "userId", "workspaceId")
  VALUES ('{other_uw}', '{other_user}', '{workspace}')
  ON CONFLICT (id) DO NOTHING;

INSERT INTO core."workflow"
  (id, "universalIdentifier", name, "applicationId", "workspaceId", visibility,
   "createdByUserWorkspaceId", "isSystem", "updatedAt")
  VALUES
  ('7f1a0000-0000-4000-8000-00000000000a', gen_random_uuid(), '{NAME_PREFIX} Active',
   '{application}', '{workspace}', 'WORKSPACE', '{reader}', false,
   now() - interval '1 hour'),
  ('7f1a0000-0000-4000-8000-00000000000b', gen_random_uuid(), '{NAME_PREFIX} Draft Only',
   '{application}', '{workspace}', 'WORKSPACE', '{reader}', false,
   now() - interval '2 hour'),
  ('7f1a0000-0000-4000-8000-00000000000c', gen_random_uuid(), '{NAME_PREFIX} Foreign Private',
   '{application}', '{workspace}', 'PRIVATE', '{other_uw}', false,
   now() - interval '3 hour'),
  ('7f1a0000-0000-4000-8000-00000000000d', gen_random_uuid(), '{NAME_PREFIX} System',
   '{application}', '{workspace}', 'WORKSPACE', '{reader}', true,
   now() - interval '4 hour');

INSERT INTO core."workflowVersion"
  (id, "universalIdentifier", "workflowId", "workspaceId", "applicationId",
   "coreWorkflowId", status, "createdAt", "updatedAt")
  VALUES
  (gen_random_uuid(), gen_random_uuid(), NULL, '{workspace}', '{application}',
   '7f1a0000-0000-4000-8000-00000000000a', 'DRAFT', now(), now()),
  (gen_random_uuid(), gen_random_uuid(), NULL, '{workspace}', '{application}',
   '7f1a0000-0000-4000-8000-00000000000a', 'ACTIVE', now(), now()),
  (gen_random_uuid(), gen_random_uuid(), NULL, '{workspace}', '{application}',
   '7f1a0000-0000-4000-8000-00000000000a', 'DEACTIVATED', now(), now()),
  (gen_random_uuid(), gen_random_uuid(), NULL, '{workspace}', '{application}',
   '7f1a0000-0000-4000-8000-00000000000b', 'DRAFT', now(), now()),
  (gen_random_uuid(), gen_random_uuid(), NULL, '{workspace}', '{application}',
   '7f1a0000-0000-4000-8000-00000000000c', 'ACTIVE', now(), now()),
  (gen_random_uuid(), gen_random_uuid(), NULL, '{workspace}', '{application}',
   '7f1a0000-0000-4000-8000-00000000000d', 'ACTIVE', now(), now());
"""
    psql(database, sql)

    run_values = []
    for index in range(9):
        status = ["COMPLETED", "FAILED", "RUNNING", "COMPLETED", "STOPPED"][index % 5]
        run_values.append(
            "(gen_random_uuid(), "
            f"'{NAME_PREFIX} recent {index}', '{status}'::\"{schema}\".\"workflowRun_status_enum\", "
            f"now() - interval '{index} days', '{{}}'::jsonb, "
            "'7f1a0000-0000-4000-8000-00000000000a')"
        )
    for index in range(3):
        run_values.append(
            "(gen_random_uuid(), "
            f"'{NAME_PREFIX} stale {index}', 'COMPLETED'::\"{schema}\".\"workflowRun_status_enum\", "
            f"now() - interval '{20 + index} days', '{{}}'::jsonb, "
            "'7f1a0000-0000-4000-8000-00000000000a')"
        )
    run_values.append(
        "(gen_random_uuid(), "
        f"'{NAME_PREFIX} draft run', 'FAILED'::\"{schema}\".\"workflowRun_status_enum\", "
        "now() - interval '1 day', '{}'::jsonb, "
        "'7f1a0000-0000-4000-8000-00000000000b')"
    )
    psql(
        database,
        f"DELETE FROM \"{schema}\".\"workflowRun\" WHERE name LIKE '{NAME_PREFIX}%';\n"
        "INSERT INTO "
        f"\"{schema}\".\"workflowRun\" (id, name, status, \"createdAt\", state, \"coreWorkflowId\")\n  VALUES\n  "
        + ",\n  ".join(run_values)
        + ";\n",
    )

    manifest = {
        "database": database,
        "workspace": workspace,
        "schema": schema,
        "readerUserWorkspaceId": reader,
        "applicationId": application,
        "foreignUserWorkspaceId": other_uw,
        "workflowIds": [
            "7f1a0000-0000-4000-8000-00000000000a",
            "7f1a0000-0000-4000-8000-00000000000b",
            "7f1a0000-0000-4000-8000-00000000000c",
            "7f1a0000-0000-4000-8000-00000000000d",
        ],
        "expectation": {
            "visibleNames": [f"{NAME_PREFIX} Active", f"{NAME_PREFIX} Draft Only"],
            "hiddenPrivateForeignCreator": f"{NAME_PREFIX} Foreign Private",
            "hiddenBySystemFilter": f"{NAME_PREFIX} System",
            "activeStatuses": ["DRAFT", "ACTIVE"],
            "draftOnlyStatuses": ["DRAFT"],
            "runCountLast14DaysActive": 9,
            "recentRunsLength": 10,
        },
    }
    open(MANIFEST, "w").write(json.dumps(manifest, indent=2))
    print(json.dumps(manifest, indent=2))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--db", default="nudge_ui_parity")
    parser.add_argument(
        "--workspace", default="225e7928-607e-438c-b6c2-950a7b675206"
    )
    parser.add_argument("--teardown", action="store_true")
    args = parser.parse_args()
    if args.teardown:
        drop_runs_known(args.db)
        teardown(args.db)
        remaining = psql(
            args.db,
            f"select count(*) from core.\"workflow\" where name like '{NAME_PREFIX}%'",
        )
        print("remaining seeded workflows:", remaining)
        sys.exit(0 if remaining == "0" else 1)
    seed(args.db, args.workspace)


def drop_runs_known(database):
    rows = psql(
        database,
        "select \"databaseSchema\" from core.\"workspace\" "
        "where \"databaseSchema\" is not null and "
        "to_regclass('\"' || \"databaseSchema\" || '\".\"workflowRun\"') is not null",
    ).splitlines()
    for schema in rows:
        psql(
            database,
            f"DELETE FROM \"{schema}\".\"workflowRun\" WHERE name LIKE '{NAME_PREFIX}%'",
        )


if __name__ == "__main__":
    main()
