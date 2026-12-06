"""Decide the introspection legs against the reference's own payload, not against its error count.

`score-pr-frames.py` pairs (http, errors, rp_rows, messages). A leg whose err=0 on both sides is only a
pass once the `data` cell is compared: `__type(name:)` answers `{name kind fields}` on one plane and
`{name kind fields}` on one plane and `null` on the other, and an equal error count hides that. This
compares the decoded `data` for the shape legs and prints the differing paths.
"""

import json
import os
import sys

D = sys.argv[1] if len(sys.argv) > 1 else os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "2026-12-06")
DOC = json.load(open(os.path.join(D, "frames.json")))
F = DOC["frames"]

SHAPE_LEGS = (
    "type-absence", "orc-shape", "orc-root", "rls-rule-shape", "rls-pred-shape",
    "rls-input-shape", "rls-result-shape", "roles-root", "flags-root", "core-type-count",
    "unknown-subfield-roles", "rls-payload-valid", "rls-group-shape", "workspace-member-shape",
    "rls-rule-predicates-sub", "workflow-step-status-type",
)

PROJ_LEGS = ("schema-fields-proj", "schema-enum-proj")


def score_projections():
    """The __schema walk claim is a count, not a payload, so compare the counters the capture stored."""
    for leg in PROJ_LEGS:
        stored = F.get(leg) or {}
        if not stored:
            print("MISSING leg=%s" % leg)
            continue
        for plane, ref, port in (("metadata", "ref/metadata", "port/metadata"),
                                 ("core", "ref/core", "port/core")):
            r, p = stored.get(ref) or {}, stored.get(port) or {}
            same = all(r.get(k) == p.get(k) for k in set(r) | set(p))
            print("PROJ plane=%s %s ref=%s port=%s" % (
                plane, "EQUAL" if same else "DIFF",
                json.dumps(r, sort_keys=True), json.dumps(p, sort_keys=True)))



def flatten(node, path=""):
    if isinstance(node, dict):
        for k in sorted(node):
            yield from flatten(node[k], "%s.%s" % (path, k))
    elif isinstance(node, list):
        for i, v in enumerate(node):
            yield from flatten(v, "%s[%d]" % (path, i))
    else:
        yield path, node


def shape_of(data):
    """The `__type` legs wrap a single key, so compare the type body regardless of the root name."""
    if not isinstance(data, dict):
        return data
    if set(data) == {"__type"}:
        t = data["__type"]
        return t
    return data


def diff(a, b):
    pa, pb = dict(flatten(a)), dict(flatten(b))
    only_ref = sorted(set(pa) - set(pb))
    only_port = sorted(set(pb) - set(pa))
    mismatched = sorted(k for k in set(pa) & set(pb) if pa[k] != pb[k])
    return only_ref, only_port, [(k, pa[k], pb[k]) for k in mismatched]


for leg in SHAPE_LEGS:
    if leg not in F:
        print("MISSING leg=%s" % leg)
        continue
    for plane, ref, port in (("metadata", "ref/metadata", "port/metadata"),
                             ("core", "ref/core", "port/core")):
        r = shape_of((F[leg].get(ref) or {}).get("data"))
        p = shape_of((F[leg].get(port) or {}).get("data"))
        if r is None and p is None:
            print("DEAD leg=%s plane=%s both sides answered data:null - non-decisive" % (leg, plane))
            continue
        if r == p:
            print("DATA_EQUAL leg=%s plane=%s" % (leg, plane))
        else:
            only_ref, only_port, mismatched = diff(r, p)
            print("DATA_DIFF leg=%s plane=%s ref_only=%d port_only=%d mismatched=%d"
                  % (leg, plane, len(only_ref), len(only_port), len(mismatched)))
            for k in only_ref[:8]:
                print("   ref-only %s=%s" % (k, dict(flatten(r)).get(k)))
            for k in only_port[:8]:
                print("   port-only %s=%s" % (k, dict(flatten(p)).get(k)))
            for k, a, b in mismatched[:8]:
                print("   value %s ref=%s port=%s" % (k, a, b))

score_projections()
