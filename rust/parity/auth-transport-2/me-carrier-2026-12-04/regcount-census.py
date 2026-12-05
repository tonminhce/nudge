#!/usr/bin/env python3
"""Registration census for the /auth/me drop, in the same shape as registration-drop-3/regcount-*.txt.

Counts `.route("<auth path>")` sites (multi-line aware) in the production region of every
crates/server/src/auth/**.rs file, for a git revision and for the working tree.
"""
import re
import subprocess
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
BASE = sys.argv[1] if len(sys.argv) > 1 else "6becd47c"
RX = re.compile(r'\.route\(\s*"(/auth[^"]*)"')
CUT = re.compile(r'#\[cfg\(test\)\]\s*\n\s*(mod|use)')


def prod(source):
    return CUT.split(source, maxsplit=1)[0]


def lines(text):
    return text.splitlines()


def sites(source):
    out = []
    for i, line in enumerate(lines(source), start=1):
        m = RX.search(line)
        if m:
            out.append((i, m.group(1)))
    return out


files = subprocess.run(["git", "ls-tree", "-r", "--name-only", BASE, "--",
                        "rust/crates/server/src/auth"], cwd=WT,
                       capture_output=True, text=True).stdout.split()
files = [f for f in files if f.endswith(".rs")]

grand_b = grand_a = 0
for side, source_of in (("before", lambda f: subprocess.run(
        ["git", "show", "%s:%s" % (BASE, f)], cwd=WT, capture_output=True,
        text=True).stdout), ("after", lambda f: open("%s/%s" % (WT, f)).read())):
    total = 0
    print("=== %s (%s) ===" % (side, BASE if side == "before" else "worktree"))
    for f in files:
        got = sites(prod(source_of(f)))
        if not got:
            continue
        total += len(got)
        print("%s: %d" % (f.split("/")[-1], len(got)))
        for lineno, path in got:
            print("   :%d %s" % (lineno, path))
    print("TOTAL %s = %d" % (side, total))
    grand_b, grand_a = (total, grand_a) if side == "before" else (grand_b, total)
print("DELTA %d -> %d" % (grand_b, grand_a))
