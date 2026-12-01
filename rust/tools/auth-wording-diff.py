#!/usr/bin/env python3
"""Diff two auth-credential-probe.py captures case by case.

usage: auth-wording-diff.py REFERENCE_JSON PORT_JSON [--all]

A case signature keeps the HTTP status, the GraphQL error code/subCode pair, the
message text, the userFriendlyMessage shape and whether the payload carried a
`data` key, so wording and extension drift show up in the same row.
"""

import json
import sys


def signature(case):
    if not isinstance(case, dict):
        return str(case)
    if case.get("skipped"):
        return "skipped: " + case["skipped"]
    if case.get("raw"):
        return "HTTP %s :: raw %s" % (case["http"], case["raw"])
    if case.get("errors"):
        parts = []
        for err in case["errors"]:
            ext = err.get("extensions") or {}
            friendly = ext.get("userFriendlyMessage")
            if isinstance(friendly, dict):
                friendly = "msg:%s" % friendly.get("id")
            elif isinstance(friendly, str):
                friendly = "text"
            else:
                friendly = "none"
            data = "data-absent"
            if case.get("dataKeyPresent"):
                data = "data:null" if case.get("dataIsNull") else "data:set"
            parts.append(
                "%s/%s uf=%s %s msg=%s"
                % (
                    ext.get("code"),
                    ext.get("subCode"),
                    friendly,
                    data,
                    err.get("message"),
                )
            )
        return "HTTP %s :: %s" % (case["http"], " | ".join(parts))
    return "HTTP %s :: %s" % (case["http"], case.get("body") or case.get("keys") or "ok")


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return 1
    ref = json.load(open(sys.argv[1]))["cases"]
    port = json.load(open(sys.argv[2]))["cases"]
    show_all = "--all" in sys.argv[3:]
    match = 0
    diffs = []
    for name in sorted(ref):
        left = signature(ref[name])
        right = signature(port.get(name, {"skipped": "not in port capture"}))
        if left == right:
            match += 1
            if show_all:
                print("MATCH %s\n   %s" % (name, left))
            continue
        diffs.append((name, left, right))
    for name, left, right in diffs:
        print("DIFF %s\n   REF : %s\n   PORT: %s" % (name, left, right))
    print(
        "\nmatched %d / %d, differing %d" % (match, len(ref), len(diffs))
    )
    return 0 if not diffs else 2


if __name__ == "__main__":
    sys.exit(main())
