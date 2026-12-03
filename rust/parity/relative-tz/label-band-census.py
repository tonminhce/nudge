#!/usr/bin/env python3
"""Score the port's relative bands against the reference band tables.

Two tables are read:
  reference-band-table.json         37 offsets, date-fns 4.4.0 formatDistanceToNow,
                                    moving anchor (measured on main)
  reference-band-table-extended.json 74 offsets, fixed base 2026-12-03T11:18:17.975Z,
                                    both date-fns option sets AND the reference's own
                                    formatDateISOStringToRelativeDate output, four zones

Four port columns are re-implemented branch for branch from
rust/crates/front-core/src/date_format.rs:
  labelCurrent   relative_distance (249) -> relative_distance_in_zone with UTC dates (253)
  labelProposed  elapsed only, includeSeconds tiers, no calendar pre-bucket
  fieldCurrent   relative_distance_in_zone with the viewer wall clock
  fieldProposed  same, pre-bucket gated on |elapsed| >= 24h instead of a date difference
Both use format_distance (281), here in its reference form, with the seconds tiers
switched on only for the label path.
"""
import datetime as dt
import json
import math
import os
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
MILLIS_PER_DAY = 86_400_000
MINUTES_IN_DAY = 1440
MINUTES_IN_MONTH = 43_200
MINUTES_IN_ALMOST_TWO_DAYS = 2520


def rnd(value):
    """chrono's f64::round rounds half away from zero, python's round() does not."""
    return math.floor(value + 0.5) if value >= 0 else math.ceil(value - 0.5)


def parse(text):
    return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))


def iso(moment):
    return moment.strftime("%Y-%m-%dT%H:%M:%S.") + f"{moment.microsecond // 1000:03d}Z"


def calendar_months(earlier, later):
    """date-fns differenceInMonths: whole calendar months between two instants."""
    months = (later.year - earlier.year) * 12 + (later.month - earlier.month)
    if later.day < earlier.day:
        months -= 1
    return abs(months)


def format_distance(milliseconds, include_seconds):
    """date-fns 4.4.0 formatDistance band selection, en-US, no DST offset term."""
    seconds = milliseconds // 1000
    minutes = rnd(seconds / 60)
    if minutes < 2:
        if include_seconds:
            if seconds < 5:
                return "less than 5 seconds"
            if seconds < 10:
                return "less than 10 seconds"
            if seconds < 20:
                return "less than 20 seconds"
            if seconds < 40:
                return "half a minute"
            if seconds < 60:
                return "less than a minute"
            return "1 minute"
        if minutes == 0:
            return "less than a minute"
        return "1 minute" if minutes == 1 else f"{minutes} minutes"
    if minutes < 45:
        return f"{minutes} minutes"
    if minutes < 90:
        return "about 1 hour"
    if minutes < MINUTES_IN_DAY:
        return f"about {rnd(minutes / 60)} hours"
    if minutes < MINUTES_IN_ALMOST_TWO_DAYS:
        return "1 day"
    if minutes < MINUTES_IN_MONTH:
        return f"{rnd(minutes / MINUTES_IN_DAY)} days"
    if minutes < MINUTES_IN_MONTH * 2:
        months = rnd(minutes / MINUTES_IN_MONTH)
        return "about 1 month" if months <= 1 else f"about {months} months"
    whole = calendar_months_around(milliseconds)
    if whole < 12:
        return f"{rnd(minutes / MINUTES_IN_MONTH)} months"
    years = whole // 12
    rest = whole % 12
    if rest < 3:
        return "about 1 year" if years == 1 else f"about {years} years"
    if rest < 9:
        return "over 1 year" if years == 1 else f"over {years} years"
    return "almost 1 year" if years + 1 == 1 else f"almost {years + 1} years"


BASE = None


def calendar_months_around(milliseconds):
    """The month term needs both instants, so the census resolves it from the pair."""
    later = BASE
    earlier = BASE - dt.timedelta(milliseconds=milliseconds)
    return calendar_months(earlier, later)


def label_current(target, now):
    days = (now.date() - target.date()).days
    if abs(days) >= 1:
        return format_distance(abs(days) * MILLIS_PER_DAY, False) + " ago"
    return format_distance(abs((now - target).total_seconds() * 1000), False) + " ago"


def label_proposed(target, now):
    return format_distance(abs((now - target).total_seconds() * 1000), True) + " ago"


def field(target, now, offset_minutes, gate_on_elapsed):
    shift = dt.timedelta(minutes=offset_minutes)
    days = ((now + shift).date() - (target + shift).date()).days
    elapsed = abs((now - target).total_seconds() * 1000)
    if abs(days) >= 1 and (not gate_on_elapsed or elapsed >= MILLIS_PER_DAY):
        return format_distance(abs(days) * MILLIS_PER_DAY, False) + " ago"
    return format_distance(elapsed, False) + " ago"


ZONES = {"UTC": 0, "Asia_Tokyo": 540, "Asia_Saigon": 420, "America_Los_Angeles": -480}


def load_tables():
    tables = []
    legacy = os.path.join(HERE, "reference-band-table.json")
    extended = os.path.join(HERE, "reference-band-table-extended.json")
    if os.path.exists(legacy):
        tables.append(("legacy", json.load(open(legacy))))
    if os.path.exists(extended):
        tables.append(("extended", json.load(open(extended))))
    return tables


def score():
    rows = []
    for name, table in load_tables():
        for row in table["rows"]:
            target = parse(row["targetIso"])
            now = target + dt.timedelta(milliseconds=row["offsetMillis"])
            entry = {
                "table": name,
                "offset": row["offset"],
                "targetIso": row["targetIso"],
                "referenceLabel": row["labelPath"],
                "portLabelCurrent": label_current(target, now),
                "portLabelProposed": label_proposed(target, now),
            }
            zones = row.get("relativeFieldDateByZone")
            entry["labelPathByZone"] = row.get("labelPathByZone") or {}
            entry["labelZoneDivergent"] = any(
                zone_label != row["labelPath"]
                for zone_label in entry["labelPathByZone"].values()
            )
            if zones:
                entry["referenceFieldByZone"] = zones
                entry["portFieldCurrentByZone"] = {
                    zone: field(target, now, ZONES.get(zone, 0), False) for zone in zones
                }
                entry["portFieldProposedByZone"] = {
                    zone: field(target, now, ZONES.get(zone, 0), True) for zone in zones
                }
                entry["fieldCurrentAgree"] = all(
                    zones[zone] == entry["portFieldCurrentByZone"][zone] for zone in zones
                )
                entry["fieldProposedAgree"] = all(
                    zones[zone] == entry["portFieldProposedByZone"][zone] for zone in zones
                )
            entry["labelCurrentAgree"] = entry["referenceLabel"] == entry["portLabelCurrent"]
            entry["labelProposedAgree"] = entry["referenceLabel"] == entry["portLabelProposed"]
            entry["labelZoneInvariant"] = len({row["labelPath"], *row.get("labelPathByZone", {}).values()}) == 1
            rows.append(entry)
    return rows


def classify(rows):
    label_current_bad = [r for r in rows if not r["labelCurrentAgree"]]
    label_proposed_bad = [r for r in rows if not r["labelProposedAgree"]]
    scored = [r for r in rows if "fieldCurrentAgree" in r]
    field_current_bad = [r for r in scored if not r["fieldCurrentAgree"]]
    field_proposed_bad = [r for r in scored if not r["fieldProposedAgree"]]

    def group(rows_, key):
        out = {}
        for r in rows_:
            out.setdefault(key(r), []).append(r["offset"])
        return {k: {"count": len(v), "offsets": v} for k, v in out.items()}

    def label_cause(r):
        ref, port = r["referenceLabel"], r["portLabelCurrent"]
        if port.startswith("less than a minute") or ref.startswith(("less than 5", "less than 10", "less than 20", "half a minute")):
            return "seconds-tiers-absent"
        if ref.startswith("about ") and ref.endswith("hours ago") and port.endswith("day ago"):
            return "utc-calendar-prebucket"
        if ref in ("1 day ago", "about 24 hours ago") and port == "2 days ago":
            return "early-hours-to-days-flip"
        if ref.replace("about ", "") == port.replace("about ", ""):
            return "long-band-prefix"
        if "year" in ref or "year" in port:
            return "year-band-months-term"
        return "other"

    def field_cause(r):
        bad = [
            (zone, r["referenceFieldByZone"][zone], r["portFieldCurrentByZone"][zone])
            for zone in r["referenceFieldByZone"]
            if r["referenceFieldByZone"][zone] != r["portFieldCurrentByZone"][zone]
        ]
        if any(port.endswith("day ago") and ref.startswith("about ") for _, ref, port in bad):
            return "sub-day-date-diff-prebucket"
        if any("month" in ref or "month" in port or "year" in ref or "year" in port for _, ref, port in bad):
            return "long-band-or-months-term"
        return "other"

    return {
        "labelCurrentDivergent": len(label_current_bad),
        "labelProposedDivergent": len(label_proposed_bad),
        "fieldCurrentDivergent": len(field_current_bad),
        "fieldScoredOffsets": len(scored),
        "labelZoneDependentOffsets": sum(1 for r in rows if r["labelZoneDivergent"]),
        "fieldProposedDivergent": len(field_proposed_bad),
        "labelCurrentByCause": group(label_current_bad, label_cause),
        "labelProposedByCause": group(label_proposed_bad, label_cause),
        "fieldCurrentByCause": group(field_current_bad, field_cause),
        "fieldProposedByCause": group(field_proposed_bad, field_cause),
    }


def main():
    global BASE
    BASE = parse("2026-12-03T11:18:17.975Z")
    rows = score()
    summary = classify(rows)
    pins = [
        ("2026-12-03T06:18:17.975Z", "about 5 hours ago"),
        ("2026-12-02T05:18:17.975Z", "1 day ago"),
        ("2026-12-01T17:18:17.975Z", "2 days ago"),
        ("2026-11-26T11:18:17.975Z", "7 days ago"),
        ("2026-11-03T11:18:17.975Z", "about 1 month ago"),
    ]
    pin_now = parse("2026-12-03T11:18:17.975Z")
    pin_check = [
        {
            "targetIso": target,
            "expected": label,
            "current": label_current(parse(target), pin_now),
            "proposed": label_proposed(parse(target), pin_now),
        }
        for target, label in pins
    ]
    artifact = {
        "measuredAt": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.")
        + f"{dt.datetime.now(dt.timezone.utc).microsecond // 1000:03d}Z",
        "portSha": subprocess.run(
            ["git", "-C", REPO, "rev-parse", "HEAD"], capture_output=True, text=True
        ).stdout.strip(),
        "tables": [name for name, _ in load_tables()],
        "referenceColumnSource": "reference-band-table.json (37 offsets, moving anchor) and "
        "reference-band-table-extended.json (74 offsets, fixed base, four zones, plus the "
        "reference's own formatDateISOStringToRelativeDate output)",
        "portColumnSource": "python re-implementation of rust/crates/front-core/src/date_format.rs "
        "relative_distance :249, relative_distance_in_zone :253, format_distance :281",
        "zoneModel": "fixed offsets UTC 0 / Asia_Tokyo +540 / Asia_Saigon +420 / America_Los_Angeles -480; "
        "a span crossing the US DST change is advisory only, which is what the 45d and 60d "
        "labelPathByZone rows in America_Los_Angeles demonstrate",
        "comparedOffsets": len(rows),
        **summary,
        "mainLabelPinCheck": pin_check,
        "rows": rows,
    }
    path = os.path.join(HERE, "label-band-census-main.json")
    with open(path, "w") as handle:
        json.dump(artifact, handle, indent=1, sort_keys=False)
        handle.write("\n")
    print("compared", len(rows))
    for key in (
        "labelCurrentDivergent",
        "labelProposedDivergent",
        "fieldCurrentDivergent",
        "fieldProposedDivergent",
    ):
        print(key, artifact[key])
    print("labelZoneDependentOffsets", artifact["labelZoneDependentOffsets"])
    for key in ("labelCurrentByCause", "labelProposedByCause", "fieldCurrentByCause", "fieldProposedByCause"):
        print(key, {k: v["count"] for k, v in artifact[key].items()})
    print("pin mismatches", [p for p in pin_check if p["proposed"] != p["expected"]])
    extended = [t for n, t in load_tables() if n == "extended"]
    if artifact["fieldScoredOffsets"] != (extended[0]["rowCount"] if extended else 0):
        raise SystemExit(
            f"CENSUS_COVERAGE_REDUCED field rows {artifact['fieldScoredOffsets']} "
            f"vs table {extended[0]['rowCount'] if extended else 0}"
        )
    if artifact["labelCurrentDivergent"] < 1:
        raise SystemExit("CENSUS_VACUOUS no label divergence scored")
    print("wrote", path)


if __name__ == "__main__":
    main()
