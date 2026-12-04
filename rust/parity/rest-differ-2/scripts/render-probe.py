#!/usr/bin/env python3
"""Render-ledger arity probe: exercise every optional-block branch of render_ledger so an
unbalanced format string cannot survive into a measure run."""
import copy
import importlib.machinery
import importlib.util
import json
import os
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch"
OUT = open("/tmp/rd/render-probe.out", "w")


def say(*a):
    print(*a)
    print(*a, file=OUT)


spec = importlib.util.spec_from_loader("asd", importlib.machinery.SourceFileLoader("asd", os.path.join(WT, "rust/tools/api-surface-diff.py")))
mod = importlib.util.module_from_spec(spec)
sys.modules["asd"] = mod
spec.loader.exec_module(mod)

base = json.load(open(os.path.join(WT, "rust/parity/backend/api-surface-diff-2026-12-03-dcaf4d79-seeded.json")))

COERCION_PRESENT = {
    "comparisons": 6, "source": "live", "divergentComparisons": 2,
    "controlCases": ["scalar-at-list", "string-at-int"],
    "control": {"usable": True, "legs": [{"name": "scalar-at-list", "axis": None},
                                         {"name": "string-at-int", "axis": None}]},
    "rowsReleased": 2, "rowsVoided": 0, "payloadMismatch": [],
    "baselineDivergentComparisons": 5,
}
COERCION_DIVERGING = copy.deepcopy(COERCION_PRESENT)
COERCION_DIVERGING["control"] = {"usable": False, "legs": [{"name": "scalar-at-list", "axis": "status"}]}
COERCION_DIVERGING["payloadMismatch"] = [{"name": "float-at-first", "quoted": "2.5", "query": "first:1.5"}]
COERCION_DIVERGING["baselineDivergentComparisons"] = None
COERCION_EMPTY = {}

FRAMING_PRESENT = {
    "comparisons": 29, "sampledPaths": ["/graphql", "/healthz"], "divergentComparisons": 9,
    "causes": {"etag": 1, "method-dispatch": 3},
    "invariants": {"reference": {"lengthMatchesBody": 29, "of": 29},
                   "port": {"lengthMatchesBody": 28, "of": 29}},
    "handCaptureCrosscheck": {"counts": {"same": 14}},
    "fixtureControl": {"usable": False, "legs": [{"method": "get", "path": "/healthz", "axis": "status"}]},
    "rowsReleased": 7, "rowsVoided": 2,
    "corsCoverage": {"options": {"referenceHeaders": ["allow"], "comparisons": 8,
                                 "portHeaders": [], "valueDivergences": 8}},
}

cases = [
    ("artifact-as-tracked (no coercion, framing block absent)", lambda a: None),
    ("coercion present, control usable", lambda a: a.__setitem__("graphqlCoercion", copy.deepcopy(COERCION_PRESENT))),
    ("coercion present, control diverged + payload mismatch + no baseline",
     lambda a: a.__setitem__("graphqlCoercion", copy.deepcopy(COERCION_DIVERGING))),
    ("coercion block empty dict", lambda a: a.__setitem__("graphqlCoercion", {})),
    ("framing present", lambda a: a.__setitem__("restFraming", copy.deepcopy(FRAMING_PRESENT))),
    ("framing + coercion present, both controls diverged", lambda a: (
        a.__setitem__("restFraming", copy.deepcopy(FRAMING_PRESENT)),
        a.__setitem__("graphqlCoercion", copy.deepcopy(COERCION_DIVERGING)))),
]

for label, mutate in cases:
    art = copy.deepcopy(base)
    art["totals"] = dict(base["totals"])
    mutate(art)
    ledger = mod.group_rows(art["rows"])
    try:
        text = mod.render_ledger(art, ledger)
        line = [l for l in text.split("\n") if l.startswith("Variable coercion:") or l.startswith("REST framing:")]
        say("CASE %-58s RENDER=ok chars=%d paragraphs=%d" % (label, len(text), len(line)))
        for l in line:
            say("    %s" % l[:300])
    except Exception as e:
        say("CASE %-58s RENDER_RAISED=%s: %s" % (label, type(e).__name__, e))

say("RENDER_PROBE_DONE=%s" % __import__("datetime").datetime.now(
    __import__("datetime").timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"))
OUT.flush()
