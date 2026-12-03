#!/usr/bin/env python3
"""Score the port's relative-label band against the reference band table.

Reads reference-band-table.json (date-fns 4.4.0 formatDistanceToNow inside
twenty-ref) and re-implements rust/crates/front-core/src/date_format.rs
relative_distance (249) + format_distance (281-320) so each row is classified
by which divergence group it falls in. Writes label-band-census-main.json.
"""
import datetime as dt
import json
import math
import os
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
MILLIS_PER_DAY = 86_400_000


def rnd(value):
    """chrono's f64::round rounds half away from zero, python's round() does not."""
    return math.floor(value + 0.5) if value >= 0 else math.ceil(value - 0.5)


def parse(text):
    return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))


def format_distance(millis):
    minutes = rnd(millis / 60_000)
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


def relative_distance(target, now):
    days = (now.date() - target.date()).days
    if abs(days) >= 1:
        return format_distance(abs(days) * MILLIS_PER_DAY) + " ago"
    return format_distance(abs((now - target).total_seconds() * 1000)) + " ago"


def cause(offset, reference, port, crossed_midnight):
    if offset in ("5s", "10s", "20s", "40s", "59s"):
        return "seconds-tiers-absent"
    if crossed_midnight and reference.startswith("about ") and reference.endswith("hours ago"):
        return "utc-calendar-prebucket"
    if reference in ("1 day ago", "about 24 hours ago") and port == "2 days ago":
        return "early-hours-to-days-flip"
    return "long-band-prefix"


def main():
    band = json.load(open(os.path.join(HERE, "reference-band-table.json")))
    rows = []
    for row in band["rows"]:
        target = parse(row["targetIso"])
        now = target + dt.timedelta(milliseconds=row["offsetMillis"])
        port = relative_distance(target, now)
        reference = row["labelPath"]
        rows.append(
            {
                "offset": row["offset"],
                "targetIso": row["targetIso"],
                "nowIso": now.strftime("%Y-%m-%dT%H:%M:%S.")
                + f"{now.microsecond // 1000:03d}Z",
                "referenceLabel": reference,
                "portLabel": port,
                "agree": reference == port,
                "cause": cause(row["offset"], reference, port, target.date() != now.date()),
            }
        )
    divergent = [r for r in rows if not r["agree"]]
    by_cause = {}
    for r in divergent:
        by_cause[r["cause"]] = by_cause.get(r["cause"], 0) + 1
    pins = [
        ("2026-12-03T06:18:17.975Z", "about 5 hours ago"),
        ("2026-12-02T05:18:17.975Z", "1 day ago"),
        ("2026-12-01T17:18:17.975Z", "2 days ago"),
        ("2026-11-26T11:18:17.975Z", "7 days ago"),
        ("2026-11-03T11:18:17.975Z", "about 1 month ago"),
    ]
    pin_now = parse("2026-12-03T11:18:17.975Z")
    pin_check = [
        {"targetIso": target, "expected": label, "computed": relative_distance(parse(target), pin_now)}
        for target, label in pins
    ]
    artifact = {
        "measuredAt": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.")
        + f"{dt.datetime.now(dt.timezone.utc).microsecond // 1000:03d}Z",
        "portSha": subprocess.run(
            ["git", "-C", REPO, "rev-parse", "HEAD"], capture_output=True, text=True
        ).stdout.strip(),
        "referenceColumnSource": "rust/parity/relative-tz/reference-band-table.json "
        "(date-fns 4.4.0 in twenty-ref, addSuffix, includeSeconds:true)",
        "portColumnSource": "python re-implementation of rust/crates/front-core/src/date_format.rs:249 "
        "relative_distance and :281-320 format_distance",
        "comparedOffsets": len(rows),
        "divergentOffsets": len(divergent),
        "divergentByCause": by_cause,
        "mainLabelPinCheck": pin_check,
        "rows": rows,
    }
    path = os.path.join(HERE, "label-band-census-main.json")
    with open(path, "w") as handle:
        json.dump(artifact, handle, indent=1, sort_keys=False)
        handle.write("\n")
    print("compared", artifact["comparedOffsets"], "divergent", artifact["divergentOffsets"], by_cause)
    print("pin mismatches", [p for p in pin_check if p["computed"] != p["expected"]])
    print("wrote", path)


if __name__ == "__main__":
    main()
