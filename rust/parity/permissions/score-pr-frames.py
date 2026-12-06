"""Score the refreshed permission frames side-by-side and print the PR row verdicts.

Reads `frames.json` written by `capture-pr-frames.py` and prints, per leg, the four sides in the
pairing the ledger must use: the metadata plane against the reference's metadata plane, and the core
plane against the reference's core plane. A cross-plane pair is reported as the instrument defect it
is rather than as a divergence.
"""

import json
import os
import sys

D = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "2026-12-06")
DOC = json.load(open(os.path.join(D, "frames.json")))
F = DOC["frames"]
SIDES = ("ref/metadata", "port/metadata", "ref/core", "port/core")


def side(leg, s):
    return (F.get(leg) or {}).get(s) or {}


def brief(f):
    if not f:
        return "-"
    bits = ["http=%s" % f.get("http"), "err=%s" % f.get("errors")]
    if "rp_rows" in f:
        bits.append("rows=%s" % f.get("rp_rows"))
        bits.append("flags=%s" % json.dumps(f.get("rp_flags", [])[:1]))
    if f.get("codes"):
        bits.append("codes=%s" % ",".join(sorted({c for c in f["codes"]})))
    msgs = f.get("messages") or []
    if msgs and "rp_rows" not in f:
        bits.append("msg=%s" % (" | ".join(msgs))[:110])
    if f.get("locations") and msgs:
        bits.append("loc=%s" % json.dumps(f["locations"])[:70])
    return " ".join(str(b) for b in bits)


print("probe: %s" % json.dumps(DOC.get("probe") or {}))
print("pairs: %s" % json.dumps(DOC.get("pairs") or {}))
print("census: %s" % json.dumps(F.get("census") or {}, sort_keys=True))
order = [k for k in F if k != "_probe" and k != "census"]
print("legs=%d" % len(order))
for leg in order:
    same_plane = [
        ("METADATA", "ref/metadata", "port/metadata"),
        ("CORE", "ref/core", "port/core"),
    ]
    print("\n### leg=%s" % leg)
    for s in SIDES:
        print("   %-14s %s" % (s, brief(side(leg, s))))
    for plane, ref, port in same_plane:
        r, p = side(leg, ref), side(leg, port)
        if not r and not p:
            continue
        rsum = (r.get("http"), r.get("errors"), r.get("rp_rows"), tuple(r.get("messages") or []))
        psum = (p.get("http"), p.get("errors"), p.get("rp_rows"), tuple(p.get("messages") or []))
        print("   => %s %s" % (plane, "EQUAL" if rsum == psum else "DIFF"))
        if rsum != psum:
            if r.get("messages") != p.get("messages"):
                print("      ref msgs: %s" % json.dumps(r.get("messages"), ensure_ascii=False)[:300])
                print("      port msgs: %s" % json.dumps(p.get("messages"), ensure_ascii=False)[:300])
            if r.get("locations") != p.get("locations"):
                print("      ref loc: %s" % json.dumps(r.get("locations"))[:200])
                print("      port loc: %s" % json.dumps(p.get("locations"))[:200])
