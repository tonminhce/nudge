#!/usr/bin/env python3
"""Print, per leg and per plane, what the committed 2026-12-06 captures actually say.

The three leg files use three different line shapes (`side=ref leg=` in the contract file,
`side=ref plane=metadata leg=` in the nesting file, `RAW side=ref/metadata leg=` in the raw file), so a
single regex over one shape silently reports zero rows. This parses all three and aligns reference against
port on the same leg and plane.
"""
import glob
import os
import re
import sys

D = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
KEYS = ("http", "bytes", "len", "rcount", "errors", "codes", "rows", "words", "pkeys")

rows = {}
for path in sorted(glob.glob(os.path.join(D, "legs-record-permissions-*.txt"))):
    fam = os.path.basename(path).replace("legs-record-permissions-", "").replace(".txt", "")
    for line in open(path, encoding="utf8"):
        if "leg=" not in line:
            continue
        side = None
        m = re.search(r"side=(\S+)", line)
        if m:
            side = m.group(1)
        if side is None:
            continue
        leg = re.search(r"leg=(\S+)", line).group(1)
        plane = None
        pm = re.search(r"plane=(\S+)", line)
        if pm:
            plane = pm.group(1)
        elif side and "/" in side:
            side, plane = side.split("/", 1)
        else:
            plane = "core" if side.endswith("-core") else "metadata"
            side = side.replace("-core", "")
        if side not in ("ref", "port"):
            continue
        fields = {}
        for k in KEYS:
            fm = re.search(r"\b%s=(\S+)" % k, line)
            if fm:
                fields[k] = fm.group(1)
        rows.setdefault((fam, plane, leg), {})[side] = fields

census = []
for path in sorted(glob.glob(os.path.join(D, "legs-record-permissions-*.txt"))):
    fam = os.path.basename(path)
    for line in open(path, encoding="utf8"):
        if line.startswith(("CENSUS_", "REF_PROBE", "PORT_PROBE", "WRITE_SAFETY")):
            census.append((fam, line.strip()))

for (fam, plane, leg), sides in sorted(rows.items()):
    r, p = sides.get("ref"), sides.get("port")
    if r is None or p is None:
        print("SINGLE %s/%s %s ref=%s port=%s" % (fam, plane, leg, "y" if r else "n", "y" if p else "n"))
        continue
    keys = sorted(set(r) | set(p))
    same = all(r.get(k) == p.get(k) for k in keys)
    diff = ",".join("%s:%s/%s" % (k, r.get(k, "-"), p.get(k, "-")) for k in keys if r.get(k) != p.get(k))
    print("%s %s/%s %s %s" % ("EQUAL" if same else "DIFF", fam, plane, leg,
                              "" if same else diff[:200]))
print("== census ==")
for fam, line in census:
    print("%s %s" % (fam, line))
