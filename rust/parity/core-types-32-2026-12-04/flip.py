#!/usr/bin/env python3
"""Save / apply / restore one flipped literal line across the two owned files."""
import filecmp
import shutil
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/core-introspection"
FILES = {
    "gql": WT + "/rust/crates/server/src/query/entry/graphql.rs",
    "sch": WT + "/rust/crates/server/src/query/entry/schema.rs",
}
SNAP = {k: "/tmp/ci312-snapshot-" + k for k in FILES}


def main():
    cmd = sys.argv[1]
    if cmd == "save":
        for key, path in FILES.items():
            shutil.copyfile(path, SNAP[key])
            print("SAVED", key, path)
        return 0
    if cmd == "restore":
        for key, path in FILES.items():
            shutil.copyfile(SNAP[key], path)
            print("RESTORE_EXACT", key, filecmp.cmp(SNAP[key], path, shallow=False))
        return 0
    key, line, lit, new = sys.argv[2], int(sys.argv[3]), sys.argv[4], sys.argv[5]
    path = FILES[key]
    src = open(path).read().split("\n")
    hits = [i for i, l in enumerate(src) if lit in l]
    if len(hits) != 1:
        print("APPLY_REFUSED hits=%d for %s" % (len(hits), lit[:60]))
        return 2
    idx = hits[0]
    if line and idx + 1 != line:
        print("APPLY_REFUSED line_mismatch anchor=%d found=%d" % (line, idx + 1))
        return 2
    src[idx] = src[idx].replace(lit, new)
    open(path, "w").write("\n".join(src))
    print("APPLIED %s line=%d -> %s" % (key, idx + 1, new[:70]))
    return 0


sys.exit(main())
