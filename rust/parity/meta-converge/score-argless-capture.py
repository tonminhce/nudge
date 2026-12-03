#!/usr/bin/env python3
"""Score the #154 reference capture against the port's type-generic stub answer.

For every probed root it compares what the reference returned with what
`service::stub_root_value(return_type)` would produce for the same declared type,
and buckets the pair. Run it on the capture written by
probe-reference-argless-roots.py.

Usage:
  python3 rust/parity/meta-converge/score-argless-capture.py \
      rust/parity/meta-converge/reference-captures-2026-12-03/mc-ref-argless.json
"""

import json
import sys
from collections import Counter

SCALARS = {
    "Boolean",
    "Int",
    "Float",
    "String",
    "ID",
    "UUID",
    "DateTime",
    "Timestamp",
    "TSVector",
    "JSON",
    "JSONObject",
}


def port_default(return_type):
    if return_type.startswith("["):
        return []
    if not return_type.endswith("!"):
        return None
    named = return_type.rstrip("!")
    if named == "Boolean":
        return False
    if named in ("Int", "Float"):
        return 0
    if named in SCALARS:
        return ""
    return {"__typename": named}


def classify(entry):
    body = entry["body"]
    errors = body.get("errors") or []
    if errors:
        code = errors[0].get("extensions", {}).get("code", "UNKNOWN")
        return "reference-error:" + str(code)
    if body.get("data") is None:
        return "reference-null-data-no-error"
    value = list(body["data"].values())[0]
    expected = port_default(entry["type"])
    if value == expected:
        return "port-answer-matches"
    if isinstance(value, list) and isinstance(expected, list):
        return "port-empty-reference-has-rows"
    if isinstance(value, dict) and isinstance(expected, dict):
        return "port-shape-matches-values-unknown"
    return "port-answer-differs (%r vs %r)" % (expected, value)


def main():
    capture = json.load(open(sys.argv[1]))
    buckets = Counter(classify(entry) for entry in capture.values())
    print("roots classified: %d" % len(capture))
    for bucket, count in sorted(buckets.items(), key=lambda kv: (-kv[1], kv[0])):
        names = sorted(n for n, e in capture.items() if classify(e) == bucket)
        print("%-46s %3d  %s" % (bucket, count, ", ".join(names[:8]) + (" …" if len(names) > 8 else ""))
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
