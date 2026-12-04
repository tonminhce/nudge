#!/usr/bin/env python3
"""Compare a port capture against the reference capture for the auth-root block.

Usage: compare-auth-roots.py <reference-dir-prefix> <port-dir-prefix>

Both files come from probe-auth-roots.py, so each line is `LABEL name key=value ...`. Fields are
compared per label and the divergent cells are listed, which is what tells the lane which root still
needs work. `SKIP` cells are counted separately because they prove nothing either way.
"""

import sys

LABELS = ("SIGNATURE", "NOARGS", "UNKNOWNARG", "BADARG", "UNAUTH")
ANSWER_FIELDS = ("http", "code", "message")


def read(path):
    cells = {}
    for line in open(path):
        line = line.rstrip("\n")
        if not line or line.startswith("#") or line.startswith("  "):
            continue
        parts = line.split(" ", 1)
        if len(parts) < 2 or parts[0] not in LABELS:
            continue
        label, rest = parts
        head = rest.split(" ", 1)[0]
        name = head.split("(", 1)[0]
        tail = rest[len(name):].strip()
        if " SKIP" in tail:
            cells[(label, name)] = "SKIP"
            continue
        if label == "SIGNATURE":
            cells[(label, name)] = {"signature": tail}
            continue
        fields = {}
        for pair in tail.split(" "):
            if "=" in pair:
                key, value = pair.split("=", 1)
                fields[key] = value
        message = line.split(" message=", 1)[1] if " message=" in line else "-"
        cells[(label, name)] = {
            key: message if key == "message" else fields.get(key, "-")
            for key in ANSWER_FIELDS
        }
    return cells


def fields_for(label):
    return ("signature",) if label == "SIGNATURE" else ANSWER_FIELDS


def main():
    reference = read(sys.argv[1])
    port = read(sys.argv[2])
    shared = sorted(set(reference) & set(port))
    for label in LABELS:
        names = [key for key in shared if key[0] == label]
        scored = [
            key for key in names
            if reference[key] != "SKIP" and port[key] != "SKIP"
        ]
        matched = [
            key for key in scored
            if all(reference[key].get(field) == port[key].get(field)
                   for field in fields_for(label))
        ]
        print("MATCH_%s=%d/%d scored=%d skipped=%d" % (
            label, len(matched), len(names), len(scored), len(names) - len(scored),
        ))
        for key in sorted(scored):
            if key not in matched:
                print("  DIVERGE %s %s" % (key[1], key[0]))
                for field in fields_for(key[0]):
                    left = reference[key].get(field)
                    right = port[key].get(field)
                    if left != right:
                        print("    %s reference=%s port=%s" % (field, left, right))
    only_reference = sorted(set(reference) - set(port))
    only_port = sorted(set(port) - set(reference))
    print("CELLS_ONLY_IN_REFERENCE=%d %s" % (
        len(only_reference), ",".join("%s:%s" % cell for cell in only_reference)))
    print("CELLS_ONLY_IN_PORT=%d %s" % (
        len(only_port), ",".join("%s:%s" % cell for cell in only_port)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
