"""Compares a reference capture against one or two port captures for the command-menu rows.

Error rows compare the published contract (kind, code, subCode, extension keys, every message
in order); data rows compare only the envelope, because each side has its own row count.

usage: compare-sides.py <reference.json> <port-before.json> <port-after.json>
"""

import json
import sys

reference_path, before_path, after_path = sys.argv[1:4]


def side(path):
    with open(path) as handle:
        payload = json.load(handle)
    return next(iter(payload.values()))


def rows(capture):
    out = {}
    for key, row in capture.items():
        out[key] = [row.get(f) for f in (["kind", "code", "subCode", "extensionKeys",
                                          "message", "messages"]
                                         if row["kind"] == "ERR"
                                         else ["kind", "dataIsNull", "dataKeys"])]
    return out


FIELDS_ERR = ["kind", "code", "subCode", "extensionKeys", "message", "messages"]
FIELDS_DATA = ["kind", "dataIsNull", "dataKeys"]

ref = side(reference_path)
before = rows(side(before_path))
after = rows(side(after_path))
ref_rows = rows(ref)
matched_before = matched_after = 0

for key in sorted(ref):
    fields = FIELDS_ERR if ref[key]["kind"] == "ERR" else FIELDS_DATA
    ok_before = before[key] == ref_rows[key]
    ok_after = after[key] == ref_rows[key]
    matched_before += ok_before
    matched_after += ok_after
    gaps = "" if ok_after else " after_diff=" + ",".join(
        f for f in fields if ref[key].get(f) != side(after_path)[key].get(f))
    print("%-26s ref=%-4s before=%-5s after=%-5s%s"
          % (key, ref[key]["kind"], "MATCH" if ok_before else "diff",
             "MATCH" if ok_after else "diff", gaps))

print("cases=%d matched_before=%d matched_after=%d"
      % (len(ref), matched_before, matched_after))
