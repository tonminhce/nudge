#!/usr/bin/env python3
"""Attribute each same-plane message difference to a family, so a fix's reach is counted not claimed.

`legs-pr-frames.txt` holds 48 legs x 4 sides. Comparing whole frames over-claims: the record ids in `order=`
are data from two different workspaces, so the comparable property is the shape (status, error count, code
list, message set, rcount) and, separately, the object-prefix grouping. This script splits the differing legs
by WHICH message is missing, which is what says how many rows one validator fix can close.
"""
import json
import re
import sys
from pathlib import Path

LINE = re.compile(r"^RAW side=(\w+)/(\w+) leg=(\S+) http=(\d+) bytes=(\d+) errors=(\d+) codes=(\[[^\]]*\])(.*)$")


def load(path):
    frames = {}
    for line in path.read_text(encoding="utf8", errors="replace").splitlines():
        m = LINE.match(line.strip())
        if not m:
            continue
        side, plane, leg, http, byt, errs, codes, rest = m.groups()
        mm = re.search(r"msgs=(\[.*?\])(?:\s|$)", rest)
        rc = re.search(r"\brcount=(\d+)", rest)
        od = re.search(r"\border=(\S+)", rest)
        groups = []
        for pair in (od.group(1).split(",") if od else []):
            obj = pair.split("/")[0]
            if not groups or groups[-1] != obj:
                groups.append(obj)
        frames.setdefault(leg, {})[(side, plane)] = {
            "http": http, "errs": int(errs), "codes": codes,
            "msgs": json.loads(mm.group(1)) if mm else None,
            "rcount": rc.group(1) if rc else None, "groups": groups,
        }
    return frames


def main(argv):
    frames = load(Path(argv[1]) if len(argv) > 1 else Path("legs-pr-frames.txt"))
    print("LEGS=%d" % len(frames))
    for plane in ("metadata", "core"):
        fam = {}
        shape_eq = 0
        for leg in sorted(frames):
            sides = frames[leg]
            a, b = sides.get(("ref", plane)), sides.get(("port", plane))
            if not a or not b:
                continue
            ka = (a["http"], a["errs"], a["codes"], a["msgs"], a["rcount"])
            kb = (b["http"], b["errs"], b["codes"], b["msgs"], b["rcount"])
            if ka == kb:
                shape_eq += 1
                continue
            ref_only = [x for x in (a["msgs"] or []) if x not in (b["msgs"] or [])]
            port_only = [x for x in (b["msgs"] or []) if x not in (a["msgs"] or [])]
            if len(ref_only) == 1 and ref_only[0].startswith("Unknown type") and not port_only:
                tag = "unknown_type_only"
            elif any(x.startswith("Unknown type") for x in ref_only):
                tag = "unknown_type_plus_other"
            elif ref_only and all("Did you mean" in x for x in ref_only):
                tag = "suggestion_suffix_only"
            elif not ref_only and not port_only:
                tag = "envelope_or_rcount"
            else:
                tag = "other"
            fam.setdefault(tag, []).append((leg, ref_only, port_only))
        print("PLANE=%s shape_equal=%d shape_diff=%d" % (plane, shape_eq, sum(len(v) for v in fam.values())))
        for tag in sorted(fam):
            print("  family=%s n=%d" % (tag, len(fam[tag])))
            for leg, r, q in fam[tag]:
                print("     %s | ref_only=%s | port_only=%s" % (leg, (r or ["-"])[0][:80], (q or ["-"])[0][:60]))
        g_legs = [(leg, s[("ref", plane)]["groups"], s[("port", plane)]["groups"])
                  for leg, s in frames.items()
                  if ("ref", plane) in s and ("port", plane) in s
                  and (s[("ref", plane)]["groups"] or s[("port", plane)]["groups"])]
        g_eq = [(l, x, y) for l, x, y in g_legs if [len(g) for g in x] == [len(g) for g in y]]
        print("ORDER_GROUPS plane=%s legs=%d equal=%d" % (plane, len(g_legs), len(g_eq)))
        for l, x, y in g_legs:
            if (l, x, y) not in g_eq:
                print("     GROUP_DIFF %s ref=%s port=%s" % (l, x, y))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
