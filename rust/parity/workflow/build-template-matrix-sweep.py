#!/usr/bin/env python3
"""Regenerate the step-filter sweep cases inside template-matrix-2026-12-06.json.

The sweep is the operand-vocabulary inventory: every member of the reference's ViewFilterOperand enum
(captured read-only from the shipped bundle) x four field types x three value states, run through the
SAME decision family on both planes. Ids read S-<type>-<operand>-<state> so a verdict row names one case
without re-explaining the grid.

Usage: python3 rust/parity/workflow/build-template-matrix-sweep.py
"""

import collections
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
MATRIX = os.path.join(HERE, "template-matrix-2026-12-06.json")

# The reference enum, measured in /app/packages/twenty-shared/dist/types/ViewFilterOperand.mjs.
OPERANDS = [
    "IS", "IS_NOT", "IS_NOT_NULL", "IS_EMPTY", "IS_NOT_EMPTY",
    "CONTAINS", "DOES_NOT_CONTAIN", "IN", "NOT_IN",
    "LESS_THAN_OR_EQUAL", "GREATER_THAN_OR_EQUAL", "IS_BEFORE", "IS_AFTER",
    "IS_RELATIVE", "IS_IN_PAST", "IS_IN_FUTURE", "IS_TODAY", "VECTOR_SEARCH",
    "BETWEEN", "END_WITH",
]

TYPES = {
    "TEXT": {"left": "{{trigger.name}}", "match": "Acme", "miss": "Other"},
    "NUMBER": {"left": "{{trigger.five}}", "match": 5, "miss": 99},
    "DATE_TIME": {"left": "{{trigger.date}}", "match": "2026-01-01T00:00:00Z", "miss": "2030-01-01T00:00:00Z"},
    "BOOLEAN": {"left": "{{trigger.flag}}", "match": False, "miss": True},
    "ARRAY": {"left": "{{trigger.list}}", "match": "a", "miss": "zzz"},
    "RAW_JSON": {"left": "{{trigger.list}}", "match": "a", "miss": "zzz"},
}

STATES = [
    ("defined-match", "the value is a literal the left operand matches"),
    ("defined-miss", "the value is a literal the left operand does not match"),
    ("undefined", "the value is a variable that resolves to nothing"),
]

UNDEFINED_VALUE = "{{trigger.absent}}"


def main():
    with open(MATRIX, encoding="utf-8") as handle:
        data = json.load(handle, object_pairs_hook=collections.OrderedDict)

    kept = [c for c in data["decisionCases"] if not str(c["id"]).startswith("S-")]
    swept = []
    for type_name, spec in TYPES.items():
        for operand in OPERANDS:
            for state_id, note in STATES:
                value = {
                    "defined-match": spec["match"],
                    "defined-miss": spec["miss"],
                    "undefined": UNDEFINED_VALUE,
                }[state_id]
                swept.append(collections.OrderedDict([
                    ("id", "S-%s-%s-%s" % (type_name, operand, state_id)),
                    ("note", "%s / %s / %s (%s)" % (type_name, operand, state_id, note)),
                    ("stepFilters", [collections.OrderedDict([
                        ("id", "f1"),
                        ("type", type_name),
                        ("stepOutputKey", spec["left"]),
                        ("operand", operand),
                        ("value", value),
                        ("stepFilterGroupId", "g1"),
                    ])]),
                    ("stepFilterGroups", [collections.OrderedDict([
                        ("id", "g1"),
                        ("logicalOperator", "AND"),
                    ])]),
                ]))

    data["decisionCases"] = kept + swept
    data["sweepShape"] = "%d types x %d operands x %d value states" % (
        len(TYPES), len(OPERANDS), len(STATES))

    with open(MATRIX, "w", encoding="utf-8") as handle:
        json.dump(data, handle, indent=2, ensure_ascii=False)
        handle.write("\n")

    print("KEPT=%d SWEPT=%d TOTAL_DECISION=%d" % (len(kept), len(swept), len(data["decisionCases"])))


if __name__ == "__main__":
    main()
