#!/usr/bin/env python3
"""Read-only census of the reference's stored workflow runs.

Answers the ceiling question: can the reference's per-step resolved shape be recovered from a REAL
run's persisted state instead of a dry-run endpoint? Prints one row per workspace schema plus the
aggregate, and dumps the stepLogs/state element shape for the richest schemas. SELECT only.
"""
import json
import subprocess
import sys

URL = "postgres://postgres:postgres@127.0.0.1:5432/twenty_ref"


def psql(sql):
    r = subprocess.run(
        ["psql", URL, "-X", "-tA", "-F", "|", "-c", sql],
        capture_output=True, text=True,
    )
    if r.returncode != 0:
        return "ERR:" + r.stderr.strip().splitlines()[0][:120]
    return r.stdout.strip()


schemas = psql("select schemaname from pg_tables where tablename = 'workflowRun' order by 1").splitlines()
print("run_tables=%d" % len(schemas))

rows = []
for s in schemas:
    one = psql(
        "select count(*), "
        "count(*) filter (where jsonb_typeof(\"stepLogs\") = 'array' and jsonb_array_length(\"stepLogs\") > 0), "
        "count(*) filter (where jsonb_typeof(state) = 'object' and state <> '{}'::jsonb), "
        "count(*) filter (where status::text = 'COMPLETED') "
        "from \"%s\".\"workflowRun\"" % s
    )
    if one.startswith("ERR:"):
        print("SKIP %s %s" % (s, one))
        continue
    runs, logs, state, done = (int(x) for x in one.split("|"))
    rows.append((s, runs, logs, state, done))

print("TOTALS runs=%d with_step_logs=%d with_state=%d completed=%d" % (
    sum(r[1] for r in rows), sum(r[2] for r in rows),
    sum(r[3] for r in rows), sum(r[4] for r in rows)))

rows.sort(key=lambda r: (-r[2], -r[3]))
for r in rows[:8]:
    print("RICHEST ws=%s runs=%d step_logs=%d state=%d completed=%d" % r)

for s, runs, logs, state, _ in rows[:3]:
    if not logs and not state:
        continue
    shape = psql(
        "select jsonb_pretty(\"stepLogs\"->0) from \"%s\".\"workflowRun\" "
        "where jsonb_typeof(\"stepLogs\") = 'array' and jsonb_array_length(\"stepLogs\") > 0 limit 1" % s
    )
    print("--- stepLogs[0] shape in %s ---\n%s" % (s, shape[:1500]))
    keys = psql(
        "select distinct jsonb_object_keys(state) from \"%s\".\"workflowRun\" "
        "where jsonb_typeof(state) = 'object' and state <> '{}'::jsonb limit 20" % s
    )
    print("--- state top keys in %s ---\n%s" % (s, keys))
