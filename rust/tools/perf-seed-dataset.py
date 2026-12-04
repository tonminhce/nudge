#!/usr/bin/env python3
"""Seed a Nudge port database with a measurable record dataset.

Usage: python3 rust/tools/perf-seed-dataset.py <database> [--people 2000] [--companies 200]

Creates a deterministic uuid helper in the target database, then inserts companies
and people with populated relation columns so the grid query exercises the nested
relation path. Measurement data for the port only - the reference is never written.
Re-running replaces the previous perf batch (uuids are keyed by seed, so upserts
land on the same rows).
"""

import argparse
import os
import subprocess

PG_HOST = "127.0.0.1"
PG_PORT = os.environ.get("NUDGE_PG_PORT", "5432")
PG_USER = "postgres"
PG_BIN = "/opt/homebrew/opt/postgresql@17/bin"


def psql(database, statement):
    command = [
        f"{PG_BIN}/psql",
        "-h",
        PG_HOST,
        "-p",
        PG_PORT,
        "-U",
        PG_USER,
        "-d",
        database,
        "-tAc",
        statement,
    ]
    result = subprocess.run(
        command,
        capture_output=True,
        text=True,
        env={**os.environ, "PGPASSWORD": os.environ.get("PGPASSWORD", "postgres")},
    )
    if result.returncode != 0:
        print("psql failed:", result.stderr.strip()[:400])
        return None
    return result.stdout.strip()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("database")
    parser.add_argument("--people", type=int, default=2000)
    parser.add_argument("--companies", type=int, default=200)
    args = parser.parse_args()

    schema = psql(
        args.database,
        "select schema_name from information_schema.schemata where schema_name like 'workspace_%' limit 1;",
    )
    if not schema:
        print("no workspace schema in", args.database)
        return 1

    if psql(
        args.database,
        """
        create or replace function perf_uuid(seed text, n bigint) returns uuid as $$
          select (substr(md5(seed || ':' || n), 1, 8) || '-' || substr(md5(seed || ':' || n), 9, 4)
                  || '-4' || substr(md5(seed || ':' || n), 14, 3) || '-a'
                  || substr(md5(seed || ':' || n), 18, 3) || '-' || substr(md5(seed || ':' || n), 21, 12)
          )::uuid
        $$ language sql immutable;
        """,
    ) is None:
        return 1

    workspace_member = psql(args.database, f'select id from "{schema}"."workspaceMember" limit 1;')
    member_sql = f"'{workspace_member}'::uuid" if workspace_member else "NULL"

    if psql(
        args.database,
        f"""
        insert into "{schema}".company (id, "createdAt", "updatedAt", name, position,
                                        "domainNamePrimaryLinkUrl", "domainNamePrimaryLinkLabel")
        select perf_uuid('perf-company', gs),
               now() - (gs || ' minutes')::interval, now() - (gs || ' minutes')::interval,
               'Company ' || gs, gs::double precision,
               'https://company' || gs || '.example', 'company' || gs || '.example'
        from generate_series(1, {args.companies}) as gs
        on conflict (id) do update set name = excluded.name;
        """,
    ) is None:
        return 1

    if psql(
        args.database,
        f"""
        insert into "{schema}".person (id, "createdAt", "updatedAt", "nameFirstName", "nameLastName",
                                       "jobTitle", position, "emailsPrimaryEmail", "companyId",
                                       "createdByWorkspaceMemberId", "updatedByWorkspaceMemberId")
        select perf_uuid('perf-person', gs),
               now() - (gs || ' minutes')::interval,
               now() - (gs || ' minutes')::interval,
               'First' || (gs % 47),
               'Last' || (gs % 53),
               'Role ' || (gs % 19),
               gs::double precision,
               'person' || gs || '@example.test',
               perf_uuid('perf-company', (gs % {args.companies}) + 1),
               {member_sql},
               {member_sql}
        from generate_series(1, {args.people}) as gs
        on conflict (id) do update set "nameFirstName" = excluded."nameFirstName",
                                       "companyId" = excluded."companyId",
                                       "createdByWorkspaceMemberId" = excluded."createdByWorkspaceMemberId",
                                       "updatedByWorkspaceMemberId" = excluded."updatedByWorkspaceMemberId";
        """,
    ) is None:
        return 1

    people = psql(args.database, f'select count(*) from "{schema}".person;')
    companies = psql(args.database, f'select count(*) from "{schema}".company;')
    with_company = psql(args.database, f'select count(*) from "{schema}".person where "companyId" is not null;')
    print(
        "seeded",
        args.database,
        "schema",
        schema,
        "people",
        people,
        "companies",
        companies,
        "people_with_company",
        with_company,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
