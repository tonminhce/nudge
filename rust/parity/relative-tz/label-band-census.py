#!/usr/bin/env python3
"""Score the port's relative bands against the captured reference band tables.

Reference columns come from three captures, all taken inside the reference container
against its own date-fns 4.4.0:
  reference-band-table.json           37 offsets, moving anchor, formatDistanceToNow
  reference-band-table-extended.json  74 offsets, fixed base, four zones, plus the
                                      reference's formatDateISOStringToRelativeDate output
  reference-band-table-edge-bases.json 148 offsets over two extra bases that cross the
                                      late-January and February month-end edges (label only)

Port columns are not modelled here. The census runs the ignored Rust test
`date_format::tests::dumps_the_port_band_table_for_the_census`, which calls the shipped
relative_distance and format_date_time_at for every reference row, so the scored port side
is the product code rather than a mirror of it.

The `preRewrite*` columns are a faithful python transcription of the reverted state
main@e682bb29 date_format.rs (relative_distance :249, relative_distance_in_zone :253,
relative_distance_days :272, format_distance :281). They exist so the before number stays
reproducible next to the measured one, and they reproduce that revision's own census count of
15 divergent offsets over the 37-row legacy table.
"""
import datetime as dt
import json
import math
import os
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
MILLIS_PER_DAY = 86_400_000
ZONE_OFFSETS = {
    "UTC": 0,
    "Asia_Tokyo": 540,
    "Asia_Saigon": 420,
    "America_Los_Angeles": -480,
}


def rnd(value):
    """chrono's f64::round rounds half away from zero, python's round() does not."""
    return math.floor(value + 0.5) if value >= 0 else math.ceil(value - 0.5)


def parse(text):
    return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))


def iso_of(moment):
    return moment.strftime("%Y-%m-%dT%H:%M:%S.") + f"{moment.microsecond // 1000:03d}Z"


def old_format_distance(milliseconds):
    """main@e682bb29 date_format.rs:281-320, band for band."""
    minutes = rnd(milliseconds / 60_000)
    if minutes < 1:
        return "less than a minute"
    if minutes < 2:
        return "1 minute"
    if minutes < 45:
        return f"{minutes} minutes"
    if minutes < 90:
        return "about 1 hour"
    hours = rnd(minutes / 60)
    if hours < 24:
        return f"about {hours} hours"
    days = rnd(hours / 24)
    if days <= 1:
        return "1 day"
    if days < 30:
        return f"{days} days"
    if days < 365:
        months = rnd(days / 30)
        return "about 1 month" if months <= 1 else f"about {months} months"
    years = rnd(days / 365)
    return "about 1 year" if years <= 1 else f"about {years} years"


def old_distance_from_days(days):
    return old_format_distance(abs(days) * MILLIS_PER_DAY)


def pre_rewrite_label(target, now):
    """main@e682bb29 relative_distance routes the label through the UTC date pre-bucket."""
    days = (now.date() - target.date()).days
    if abs(days) >= 1:
        return old_distance_from_days(days) + " ago"
    return old_format_distance(abs((now - target).total_seconds() * 1000)) + " ago"


def pre_rewrite_field(target, now, offset_minutes):
    shift = dt.timedelta(minutes=offset_minutes)
    days = ((now + shift).date() - (target + shift).date()).days
    if abs(days) >= 1:
        return old_distance_from_days(days) + " ago"
    return old_format_distance(abs((now - target).total_seconds() * 1000)) + " ago"


def load_tables():
    tables = []
    legacy = json.load(open(os.path.join(HERE, "reference-band-table.json")))
    tables.append(
        {
            "name": "legacy",
            "rows": [
                {
                    "offset": row["offset"],
                    "targetIso": row["targetIso"],
                    "nowIso": iso_of(
                        parse(row["targetIso"]) + dt.timedelta(milliseconds=row["offsetMillis"])
                    ),
                    "label": row["labelPath"],
                    "zones": {},
                    "labelZones": {},
                }
                for row in legacy["rows"]
            ],
        }
    )
    extended = json.load(open(os.path.join(HERE, "reference-band-table-extended.json")))
    tables.append(
        {
            "name": "extended",
            "baseIso": extended["baseIso"],
            "rows": [
                {
                    "offset": row["offset"],
                    "targetIso": row["targetIso"],
                    "nowIso": extended["baseIso"],
                    "label": row["labelPath"],
                    "zones": row.get("relativeFieldDateByZone") or {},
                    "labelZones": row.get("labelPathByZone") or {},
                }
                for row in extended["rows"]
            ],
        }
    )
    edges = json.load(open(os.path.join(HERE, "reference-band-table-edge-bases.json")))
    for table in edges["tables"]:
        tables.append(
            {
                "name": f"edge-bases:{table['baseIso']}",
                "baseIso": table["baseIso"],
                "rows": [
                    {
                        "offset": row["offset"],
                        "targetIso": row["targetIso"],
                        "nowIso": table["baseIso"],
                        "label": row["labelPath"],
                        "zones": {},
                        "labelZones": {},
                    }
                    for row in table["rows"]
                ],
            }
        )
    return tables


def dump_port_rows():
    cargo = subprocess.run(["bash", "-lc", "command -v cargo"], capture_output=True, text=True)
    if cargo.returncode != 0 or not cargo.stdout.strip():
        raise SystemExit("PORT_DUMP_NO_CARGO cargo is not on PATH")
    env = dict(os.environ)
    env.setdefault("CARGO_TARGET_DIR", "/tmp/nudge-target-relative-tz")
    run = subprocess.run(
        [
            "cargo", "test", "-j", "2", "-p", "nudge-front-core",
            "dumps_the_port_band_table", "--", "--ignored", "--nocapture",
        ],
        cwd=os.path.join(REPO, "rust"),
        capture_output=True,
        text=True,
        env=env,
    )
    line = next(
        (entry for entry in run.stdout.splitlines() if entry.startswith("BAND_DUMP ")),
        None,
    )
    if run.returncode != 0 or line is None:
        raise SystemExit(
            f"PORT_DUMP_RC={run.returncode} the band dump produced no artifact: "
            f"{run.stdout[-500:]}{run.stderr[-500:]}"
        )
    artifact = json.loads(line[len("BAND_DUMP "):])
    with open(os.path.join(HERE, "port-band-table.json"), "w") as handle:
        json.dump(artifact, handle, indent=1)
        handle.write("\n")
    return artifact


def index_port(artifact):
    return {(row["table"], row["offset"]): row for row in artifact["rows"]}


def cause(reference, port):
    if reference == port:
        return None
    if port == "less than a minute ago" and reference.startswith(
        ("less than 5", "less than 10", "less than 20", "half a minute")
    ):
        return "seconds-tiers-absent"
    if reference.startswith("about ") and reference.endswith("hours ago") and port.endswith("day ago"):
        return "calendar-prebucket-on-sub-day-span"
    if reference in ("1 day ago", "about 24 hours ago") and port == "2 days ago":
        return "early-hours-to-days-flip"
    if reference.replace("about ", "") == port.replace("about ", ""):
        return "long-band-prefix"
    if ("year" in reference or "year" in port) or ("month" in reference or "month" in port):
        return "long-band-months-term"
    return "other"


def group(rows):
    out = {}
    for row in rows:
        reason = cause(row["reference"], row["port"])
        if reason is None:
            continue
        out.setdefault(reason, []).append(row["where"])
    return {reason: {"count": len(items), "offsets": items} for reason, items in out.items()}


def score(tables, port):
    rows = []
    for table in tables:
        for row in table["rows"]:
            shipped = port.get((table["name"], row["offset"]))
            if shipped is None:
                raise SystemExit(
                    f"PORT_DUMP_INCOMPLETE no port row for {table['name']} {row['offset']}"
                )
            target = parse(row["targetIso"])
            now = parse(row["nowIso"])
            entry = {
                "table": table["name"],
                "offset": row["offset"],
                "targetIso": row["targetIso"],
                "nowIso": row["nowIso"],
                "referenceLabel": row["label"],
                "portLabel": shipped["label"],
                "labelAgree": row["label"] == shipped["label"],
                "preRewriteLabel": pre_rewrite_label(target, now),
                "preRewriteLabelAgree": row["label"] == pre_rewrite_label(target, now),
                "labelZoneDependent": any(
                    value != row["label"] for value in row["labelZones"].values()
                ),
            }
            if row["zones"]:
                entry["referenceFieldByZone"] = row["zones"]
                entry["portFieldByZone"] = {
                    zone: shipped["fieldByZone"][zone] for zone in row["zones"]
                }
                entry["fieldAgree"] = all(
                    row["zones"][zone] == shipped["fieldByZone"][zone] for zone in row["zones"]
                )
                entry["preRewriteFieldByZone"] = {
                    zone: pre_rewrite_field(target, now, ZONE_OFFSETS.get(zone, 0))
                    for zone in row["zones"]
                }
                entry["preRewriteFieldAgree"] = all(
                    row["zones"][zone] == entry["preRewriteFieldByZone"][zone]
                    for zone in row["zones"]
                )
            rows.append(entry)
    return rows


def classify(rows):
    label_rows = [
        {
            "where": f"{r['table']}:{r['offset']}",
            "reference": r["referenceLabel"],
            "port": r["portLabel"],
        }
        for r in rows
    ]
    field_rows = [
        {
            "where": f"{r['table']}:{r['offset']}:{zone}",
            "reference": r["referenceFieldByZone"][zone],
            "port": r["portFieldByZone"][zone],
        }
        for r in rows
        if "fieldAgree" in r
        for zone in r["referenceFieldByZone"]
    ]
    return {
        "labelRowsScored": len(rows),
        "portDistinctLabels": len({row["portLabel"] for row in rows}),
        "portDistinctFieldCells": len(
            {
                field
                for row in rows
                if "portFieldByZone" in row
                for field in row["portFieldByZone"].values()
            }
        ),
        "fieldRowsScored": sum(1 for r in rows if "fieldAgree" in r),
        "fieldCellsScored": len(field_rows),
        "labelDivergent": sum(1 for r in rows if not r["labelAgree"]),
        "fieldDivergent": sum(1 for r in rows if "fieldAgree" in r and not r["fieldAgree"]),
        "preRewriteLabelDivergent": sum(1 for r in rows if not r["preRewriteLabelAgree"]),
        "preRewriteFieldDivergent": sum(
            1 for r in rows if "preRewriteFieldAgree" in r and not r["preRewriteFieldAgree"]
        ),
        "preRewriteLegacyLabelDivergent": sum(
            1
            for r in rows
            if r["table"] == "legacy" and not r["preRewriteLabelAgree"]
        ),
        "labelZoneDependentOffsets": sum(1 for r in rows if r["labelZoneDependent"]),
        "labelByCause": group(label_rows),
        "fieldByCause": group(field_rows),
    }


def main():
    tables = load_tables()
    port = index_port(dump_port_rows())
    rows = score(tables, port)
    summary = classify(rows)
    artifact = {
        "measuredAt": iso_of(dt.datetime.now(dt.timezone.utc)),
        "portSha": subprocess.run(
            ["git", "-C", REPO, "rev-parse", "HEAD"], capture_output=True, text=True
        ).stdout.strip(),
        "portWorktreeDirty": bool(
            subprocess.run(
                ["git", "-C", REPO, "status", "--porcelain", "rust/crates/front-core/src/date_format.rs"],
                capture_output=True,
                text=True,
            ).stdout.strip()
        ),
        "tables": [table["name"] for table in tables],
        "referenceColumnSource": "reference-band-table.json (37 offsets, moving anchor), "
        "reference-band-table-extended.json (74 offsets, fixed base 2026-12-03T11:18:17.975Z, "
        "four zones, the reference's own formatDateISOStringToRelativeDate output) and "
        "reference-band-table-edge-bases.json (148 offsets over two extra bases, label only)",
        "portColumnSource": "cargo test -j 2 -p nudge-front-core dumps_the_port_band_table "
        "-- --ignored --nocapture, which calls the shipped relative_distance and "
        "format_date_time_at for every reference row; raw rows kept in port-band-table.json",
        "preRewriteColumnSource": "python transcription of main@e682bb29 date_format.rs "
        "relative_distance :249, relative_distance_in_zone :253, relative_distance_days :272, "
        "format_distance :281 - the reverted state, kept so the before number is reproducible",
        "zoneModel": "fixed offsets UTC 0 / Asia_Tokyo +540 / Asia_Saigon +420 / "
        "America_Los_Angeles -480; a span crossing the US DST change is advisory only, "
        "which is what the 45d and 60d labelZone rows in America_Los_Angeles demonstrate",
        "comparedOffsets": len(rows),
        **summary,
        "rows": rows,
    }
    path = os.path.join(HERE, "label-band-census-main.json")
    with open(path, "w") as handle:
        json.dump(artifact, handle, indent=1, sort_keys=False)
        handle.write("\n")
    print("compared", artifact["comparedOffsets"])
    for key in (
        "labelRowsScored",
        "portDistinctLabels",
        "portDistinctFieldCells",
        "fieldRowsScored",
        "fieldCellsScored",
        "labelDivergent",
        "fieldDivergent",
        "preRewriteLabelDivergent",
        "preRewriteLegacyLabelDivergent",
        "preRewriteFieldDivergent",
        "labelZoneDependentOffsets",
        "portWorktreeDirty",
    ):
        print(key, artifact[key])
    for key in ("labelByCause", "fieldByCause"):
        print(key, {name: bucket["count"] for name, bucket in artifact[key].items()})
    if artifact["labelRowsScored"] < 259:
        raise SystemExit(f"CENSUS_COVERAGE_REDUCED label rows {artifact['labelRowsScored']} of 259")
    if artifact["fieldRowsScored"] != 74:
        raise SystemExit(f"CENSUS_COVERAGE_REDUCED field rows {artifact['fieldRowsScored']} of 74")
    if artifact["fieldCellsScored"] != 296:
        raise SystemExit(
            f"CENSUS_COVERAGE_REDUCED field cells {artifact['fieldCellsScored']} of 296"
        )
    if artifact["preRewriteLegacyLabelDivergent"] != 15:
        raise SystemExit(
            "CENSUS_BASELINE_MISMATCH the pre-rewrite model scores "
            f"{artifact['preRewriteLegacyLabelDivergent']} of 37 legacy rows, "
            "main@e682bb29's own census measured 15"
        )
    if artifact["portDistinctLabels"] < 12:
        raise SystemExit(
            f"CENSUS_VACUOUS_PORT_DUMP only {artifact['portDistinctLabels']} distinct port labels"
        )
    if artifact["labelDivergent"] or artifact["fieldDivergent"]:
        print(
            "CENSUS_RED",
            artifact["labelDivergent"],
            "label and",
            artifact["fieldDivergent"],
            "field rows diverge",
        )
    print("wrote", path)


if __name__ == "__main__":
    main()
