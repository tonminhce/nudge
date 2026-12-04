#!/usr/bin/env python3
"""Tally the two `__type` cell captures field by field.

Usage: compare-type-cells.py <port-file> <reference-file>

Only the structural columns are compared (`fields=` and `typeNull=`), because the planes legitimately
declare different member counts; `code` and `message` are compared so a refusal on one side shows up as
a divergence with the wording that produced it.
"""

import sys


def read(path):
    cells = {}
    for line in open(path):
        line = line.rstrip("\n")
        if not line or line.startswith("#"):
            continue
        parts = line.split(" ", 2)
        if len(parts) < 3:
            continue
        cell, label, tail = parts
        fields = {}
        for pair in tail.split(" "):
            if "=" in pair:
                key, value = pair.split("=", 1)
                fields[key] = value
        message = line.split(" message=", 1)[1] if " message=" in line else "-"
        fields["message"] = message
        cells[(cell, label)] = fields
    return cells


def main():
    port = read(sys.argv[1])
    reference = read(sys.argv[2])
    shared = sorted(set(port) & set(reference))
    for group, keys in (("ANSWERED", ("typeNull", "fields")), ("ENVELOPE", ("code", "message"))):
        scored = [
            key for key in shared
            if port[key].get("typeNull") == "False" or reference[key].get("typeNull") == "False"
        ]
        matched = [
            key for key in scored
            if all(port[key].get(field) == reference[key].get(field) for field in keys)
        ]
        print("MATCH_%s=%d/%d scored=%d" % (group, len(matched), len(shared), len(scored)))
        for key in scored:
            if key in matched:
                continue
            print("  DIVERGE %s %s" % (key[1], key[0]))
            for field in keys:
                print("    %s port=%s reference=%s" % (
                    field, port[key].get(field), reference[key].get(field)))
    for key in shared:
        print("CELL %s %s port_fields=%s reference_fields=%s" % (
            key[0], key[1], port[key].get("fields"), reference[key].get("fields")))
    return 0


if __name__ == "__main__":
    sys.exit(main())
