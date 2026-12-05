#!/usr/bin/env python3
"""Apply exactly one unique edit to a source file as a negative control.

usage: flip-once.py <path> replace|remove <old> [new]

Refuses unless <old> occurs exactly once, so a flip can never silently miss the line it
claims to bite — a flip that lands nowhere reads as a green pin and fakes a verdict.
"""
import sys

path, mode, old = sys.argv[1], sys.argv[2], sys.argv[3]
new = sys.argv[4] if len(sys.argv) > 4 else ""

text = open(path).read()
count = text.count(old)
print("FLIP mode=%s matched=%d" % (mode, count))
if count != 1:
    print("FLIP_REJECTED uniqueness requires exactly 1 match")
    raise SystemExit(1)

out = text.replace(old, new, 1) if mode == "replace" else text.replace(old, new, 1)
if out == text:
    print("FLIP_REJECTED replacement produced no change")
    raise SystemExit(1)

open(path, "w").write(out)
print("FLIP_APPLIED")
raise SystemExit(0)
