#!/usr/bin/env python3
"""Diff the reference and port `__type` captures member by member.

Both files come from probe-type-contract.py, so the line shape is shared: a `Type  kind=X` header
followed by indented `field` / `inputField` rows. The comparison is positional, so an inserted or
reordered member shows up even when the name sets match. Type refs are compared separately because
the port's wire answers them `?` until `__Field.type` is implemented.
"""

import difflib
import sys


def section(path, name):
    lines = []
    keep = False
    for raw in open(path):
        line = raw.rstrip("\n")
        if not line.startswith("    "):
            keep = line.split() and line.split()[0] == name
            if keep:
                lines.append(line.strip())
            continue
        if keep:
            lines.append(line.strip())
    return lines


def main():
    ref_path, port_path = sys.argv[1], sys.argv[2]
    for name in sys.argv[3:]:
        ref = section(ref_path, name)
        port = section(port_path, name)
        print("=== %s ===" % name)
        print("--- reference %s" % ref_path.rsplit("/", 1)[-1])
        for line in ref:
            print("    " + line)
        print("--- port      %s" % port_path.rsplit("/", 1)[-1])
        for line in port:
            print("    " + line)
        diff = [d for d in difflib.unified_diff(ref, port, "reference", "port", lineterm="", n=0)]
        print("--- unified diff (%d lines)" % len(diff))
        for line in diff:
            print("    " + line)
        print()
    return 0


if __name__ == "__main__":
    sys.exit(main())
