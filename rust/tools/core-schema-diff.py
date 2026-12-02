#!/usr/bin/env python3
"""Compare the port's core schema against the live Twenty reference, column by column.

Reads information_schema on both databases. TypeORM's own bookkeeping tables are reported
separately because a Rust port has no ORM migration table to fill.
"""

import argparse
import json
import subprocess
import sys
from collections import Counter

ORM_TABLES = {"_typeorm_migrations", "_typeorm_generated_columns_and_materialized_views"}

QUERY = (
    "select table_name||'#'||column_name||'#'||data_type||'#'||coalesce(udt_name,'')||"
    "'#'||is_nullable||'#'||coalesce(column_default,'<none>') "
    "from information_schema.columns where table_schema='core' order by 1"
)


def columns(conninfo):
    result = subprocess.run(
        ["/opt/homebrew/bin/psql", conninfo, "-tAF", "", "-c", QUERY],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        sys.exit("psql failed: %s" % result.stderr.strip().splitlines()[-1])
    out = {}
    for line in result.stdout.splitlines():
        if not line.strip():
            continue
        table, column, dtype, udt, nullable, default = line.split("#")
        out[(table, column)] = (dtype, udt, nullable, default)
    return out


ENUM_QUERY = (
    "select t.typname||'='||string_agg(e.enumlabel,',' order by e.enumsortorder) "
    "from pg_type t join pg_enum e on e.enumtypid=t.oid join pg_namespace n on n.oid=t.typnamespace "
    "where n.nspname in ('core','public') group by t.typname order by 1"
)
PUBLIC_TABLE_QUERY = "select count(*) from information_schema.tables where table_schema='public'"


def psql_lines(conninfo, query):
    result = subprocess.run(
        ["/opt/homebrew/bin/psql", conninfo, "-tAF", "", "-c", query],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0:
        sys.exit("psql failed: %s" % result.stderr.strip().splitlines()[-1])
    return [line for line in result.stdout.splitlines() if line.strip()]


def enums(conninfo):
    out = {}
    for line in psql_lines(conninfo, ENUM_QUERY):
        name, labels = line.split("=", 1)
        out[name] = labels
    return out


def public_table_count(conninfo):
    return int(psql_lines(conninfo, PUBLIC_TABLE_QUERY)[0])


def shape(value, identity):
    dtype, udt, nullable, default = value
    if identity:
        default = " ".join(default.replace('"', "").split())
    return (dtype, udt, nullable, default)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--reference", required=True)
    ap.add_argument("--port", required=True)
    ap.add_argument("--identity", action="store_true",
                    help="compare raw defaults instead of normalising quoting and whitespace")
    ap.add_argument("--out", help="write the full comparison to this JSON path")
    args = ap.parse_args()

    ref = columns(args.reference)
    port = columns(args.port)
    missing = sorted(set(ref) - set(port))
    extra = sorted(set(port) - set(ref))
    common = sorted(set(ref) & set(port))
    typediff = [k for k in common if shape(ref[k], args.identity)[:3] != shape(port[k], args.identity)[:3]]
    defdiff = [k for k in common if shape(ref[k], args.identity)[3] != shape(port[k], args.identity)[3]]
    orm_missing = [k for k in missing if k[0] in ORM_TABLES]
    real_missing = [k for k in missing if k[0] not in ORM_TABLES]

    ref_enums, port_enums = enums(args.reference), enums(args.port)
    enum_missing = sorted(set(ref_enums) - set(port_enums))
    enum_extra = sorted(set(port_enums) - set(ref_enums))
    enum_labels = sorted(k for k in set(ref_enums) & set(port_enums) if ref_enums[k] != port_enums[k])
    ref_public, port_public = public_table_count(args.reference), public_table_count(args.port)

    report = {
        "method": "information_schema.columns on table_schema=core, both live",
        "identity": args.identity,
        "referenceTables": len({t for t, _ in ref}),
        "portTables": len({t for t, _ in port}),
        "referenceColumns": len(ref),
        "portColumns": len(port),
        "ormBookkeepingColumns": ["%s.%s" % kv for kv in orm_missing],
        "missingOnPort": ["%s.%s" % kv for kv in real_missing],
        "extraOnPort": ["%s.%s" % kv for kv in extra],
        "typeMismatch": ["%s.%s" % kv for kv in typediff],
        "defaultMismatch": ["%s.%s" % kv for kv in defdiff],
        "enumTypes": {"reference": len(ref_enums), "port": len(port_enums),
                      "missingOnPort": enum_missing, "extraOnPort": enum_extra,
                      "labelOrderMismatch": enum_labels},
        "publicTables": {"reference": ref_public, "port": port_public},
    }
    print("reference %d tables / %d columns | port %d tables / %d columns"
          % (report["referenceTables"], report["referenceColumns"],
             report["portTables"], report["portColumns"]))
    print("missing %d (of which ORM bookkeeping %d) | extra %d | type %d | default %d"
          % (len(real_missing), len(orm_missing), len(extra), len(typediff), len(defdiff)))
    print("enums ref=%d port=%d | missing %d extra %d labelOrder %d | public tables ref=%d port=%d"
          % (len(ref_enums), len(port_enums), len(enum_missing), len(enum_extra),
             len(enum_labels), ref_public, port_public))
    for label in ("missingOnPort", "extraOnPort", "typeMismatch", "defaultMismatch"):
        rows = report[label]
        if rows:
            by_table = Counter(r.split(".")[0] for r in rows)
            print("%s: %s" % (label, ", ".join("%s(%d)" % kv for kv in by_table.most_common(8))))
    for label in ("missingOnPort", "extraOnPort", "labelOrderMismatch"):
        rows = report["enumTypes"][label]
        if rows:
            print("enum %s: %s" % (label, rows[:12]))
    if args.out:
        with open(args.out, "w") as fh:
            json.dump(report, fh, indent=1)
        print("wrote", args.out)
    schema_clean = not (real_missing or extra or typediff or defdiff)
    return 0 if schema_clean and not enum_missing and not enum_extra and not enum_labels else 1


if __name__ == "__main__":
    sys.exit(main())
