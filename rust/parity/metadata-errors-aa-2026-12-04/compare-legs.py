#!/usr/bin/env python3
"""Compare the two /metadata error captures case by case.

Reads port-metadata-errors.txt and reference-metadata-errors.txt from this directory and prints,
for every case whose scored field differs, both sides. Then one MATCH_<field> tally per field, so
a ledger row can be tied to a named field instead of to a whole response, and an ENVELOPE_DRIFT
counter for any `http`, `code` or `message` movement: only the content type and the locations may
change on this leg, so a nonzero drift means the fix moved something it must not touch.
"""

import os
import re
import sys

KEYS = ("http", "contentType", "hasLocations", "locations", "code", "message")
SCORED = ("http", "contentType", "hasLocations", "locations", "code", "message")
LINE = re.compile(r"^(?P<case>\S+)\s+(?P<body>.*=)")
FIELD = re.compile(
    r"(?P<key>%s)=(?P<val>.*?)(?=\s+(?:%s)=|$)" % ("|".join(KEYS), "|".join(KEYS)),
    re.S,
)


def parse(path):
    rows = {}
    for raw in open(path):
        head = LINE.match(raw.strip())
        if not head:
            continue
        values = {}
        for match in FIELD.finditer(head.group("body")):
            values[match.group("key")] = " ".join(match.group("val").split())
        if "http" in values and "code" in values:
            rows[head.group("case")] = values
    return rows


def main():
    here = os.path.dirname(os.path.abspath(__file__))
    port = parse(os.path.join(here, "port-metadata-errors.txt"))
    reference = parse(os.path.join(here, "reference-metadata-errors.txt"))

    if not port or not reference:
        print("EMPTY_CAPTURE port=%d reference=%d" % (len(port), len(reference)))
        return 1

    drift = 0
    agree = {field: 0 for field in SCORED}
    for case in sorted(reference):
        mine = port.get(case, {})
        theirs = reference[case]
        differ = False
        for field in SCORED:
            same = mine.get(field) == theirs.get(field)
            agree[field] += 1 if same else 0
            differ = differ or not same
            if not same and field in ("http", "code", "message"):
                drift += 1
                print("DRIFT %s %s port=%r reference=%r" % (
                    case, field, mine.get(field), theirs[field]))
        if differ:
            print("case=%s" % case)
            for side, row in (("port", mine), ("reference", theirs)):
                print("    %-10s http=%s contentType=%r hasLocations=%s locations=%s code=%s" % (
                    side, row.get("http"), row.get("contentType"),
                    row.get("hasLocations"), row.get("locations"), row.get("code")))

    print("CASES=%d" % len(reference))
    for field in SCORED:
        print("MATCH_%s=%d/%d" % (field.upper(), agree[field], len(reference)))
    print("ENVELOPE_DRIFT=%d" % drift)
    return 1 if drift else 0


if __name__ == "__main__":
    sys.exit(main())
