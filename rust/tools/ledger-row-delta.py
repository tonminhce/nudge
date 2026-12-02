#!/usr/bin/env python3
"""Classify the rows that disappeared between two ledger captures.

Compares a baseline capture with a later one by row IDENTITY (surface|kind|case|reference|port),
buckets the vanished rows, and diffs the coverage blocks so a denominator change on the
reference side shows up as an instrument cause rather than a port closure.
"""

import collections
import json
import sys


def key(r):
    return (r.get("surface", "?"), r.get("kind", "?"), r.get("case", "?"))


def load(path):
    return json.load(open(path))


def main():
    base = load(sys.argv[1])
    new = load(sys.argv[2])
    brows = base["rows"]
    nrows = new["rows"]
    bkeys = collections.Counter(key(r) for r in brows)
    nkeys = collections.Counter(key(r) for r in nrows)
    vanished = sorted((bkeys - nkeys).elements())
    appeared = sorted((nkeys - bkeys).elements())
    print("baseline rows %s groups %s | new rows %s groups %s" % (
        base["totals"]["rows"], base["totals"]["groups"],
        new["totals"]["rows"], new["totals"]["groups"]))
    print("vanished %d | appeared %d" % (len(vanished), len(appeared)))
    print("\n--- vanished by surface+kind ---")
    for (s, k), n in collections.Counter((s, k) for s, k, _c in vanished).most_common(25):
        print("%4d  %s / %s" % (n, s, k))
    print("\n--- vanished by coarse bucket (case stem) ---")
    def stem(case):
        c = case
        for pre in ("missing-route:", "extra-route:", "missing-field:", "extra-op:",
                    "arg-order:", "union:"):
            if c.startswith(pre) or c.startswith("/" + pre):
                c = c.split(":", 1)[1]
        if c.startswith("/"):
            seg = c.strip("/").split("/")
            return "/" + seg[0] if len(seg) > 1 else c
        if "." in c:
            return c.split(".")[0] + ".*"
        return c
    buck = collections.Counter()
    for s, k, c in vanished:
        buck[(k, stem(c))] += 1
    for (kind, st), n in buck.most_common(22):
        print("%4d  %-22s %s" % (n, kind, st))
    print("\n--- appeared rows (all) ---")
    for s, k, c in appeared[:20]:
        print("  %s / %s / %s" % (s, k, c))
    print("\n--- coverage deltas (denominator movement = instrument, not port) ---")
    bc, nc = base.get("coverage", {}), new.get("coverage", {})
    def walk(a, b, path=""):
        if isinstance(a, dict) and isinstance(b, dict):
            for kk in sorted(set(a) | set(b)):
                walk(a.get(kk), b.get(kk), path + "/" + str(kk))
        elif a != b:
            print("  %-46s %s -> %s" % (path, a, b))
    walk(bc, nc)
    return 0


if __name__ == "__main__":
    sys.exit(main())
