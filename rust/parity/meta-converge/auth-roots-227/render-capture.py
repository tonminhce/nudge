#!/usr/bin/env python3
"""Render a public-roots capture as a markdown table.

Usage: render-capture.py <capture.json>
Reads the {"REFERENCE": {case: ...}, "PORT": {case: ...}} shape written by
probe-public-roots.py and prints one row per case with the fields that decide
whether the port answers like the reference.
"""

import json
import sys


def describe(entry):
    if entry is None:
        return "NO RESPONSE"
    if entry.get("kind") == "DATA":
        return "DATA " + json.dumps(entry.get("node"), ensure_ascii=False, sort_keys=True)
    if entry.get("kind") == "ERR":
        return "ERR {}/{} \"{}\" fr={}".format(
            entry.get("code"),
            entry.get("subCode"),
            entry.get("message"),
            json.dumps(entry.get("userFriendlyMessage"), ensure_ascii=False),
        )
    return json.dumps(entry, ensure_ascii=False, sort_keys=True)


def main():
    with open(sys.argv[1]) as handle:
        capture = json.load(handle)

    reference = capture["REFERENCE"]
    port = capture["PORT"]

    print("| case | reference | port | verdict |")
    print("| --- | --- | --- | --- |")

    matched = 0
    for case in sorted(reference):
        ref = describe(reference[case])
        got = describe(port.get(case))
        same = ref == got
        matched += 1 if same else 0
        print("| `{}` | {} | {} | {} |".format(case, ref, got, "same" if same else "DIFF"))

    print("cases={} matched={}".format(len(reference), matched))


if __name__ == "__main__":
    main()
