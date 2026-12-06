#!/usr/bin/env python3
"""MO matcher: pair the two motion captures on the SAME COMPONENT, then score the pair.

Why the label alone is not a component
--------------------------------------
The previous matcher paired rows by the accessible LABEL (the last `#`-segment of `desc`). That
measured nothing wherever a label is shared by two different components, and it produced the five
`OPEN-VIS` rows of the tier: on `/objects/people` the reference hangs a `background 0.1s ease`
transition on a VISIBLE table header cell (`div.s5e6ds0`, text "Company"), while the port hangs a
`background 0.1s ease` transition on a HIDDEN field-picker menu item
(`button.t-menu-item[role=menuitem]`, text "Company"). Same label, same values, different
components - and the matcher called the pair a "hidden label" it could not decide.

The fix has two parts.

1. The component key is the accessible label PLUS the element's own tag and ARIA role, with the
   ancestor chain as the disambiguator when a label occurs more than once on a side. Class names
   are NOT part of the key: the reference's classes are emotion hashes (`s5e6ds0`) and the port's
   are semantic (`record-header-cell`), so no class name pairs across the two sides.

2. The POPULATION comes from the CENSUS, not from the scan. The scan only sees elements that
   animate, so a component the port renders WITHOUT a transition is invisible to it - the measured
   port table header cell computes `transition: all 0s`, so it never enters the scan and the
   reference's `background 0.1s` on the same component reads as "the port does not have it". The
   census records every labelled element with its computed values, so the matcher can say the
   port DOES render that component and it is unanimated, which is a different finding from the
   port not rendering it at all.

A pair is formed only when both sides agree on the component key. A component one side renders and
the other does not is reported as such, never compared against a different component.

Usage:
  python3 match-motion.py --pair <ref.json>:<port.json> [--json OUT]
Exit 0 = the pair scored; 1 = the pair could not be scored (an instrument fault).
"""
import argparse
import json
import re
import sys
from collections import defaultdict
from pathlib import Path

# The motion properties the tier compares.
PROPS = ("transitionProperty", "transitionDuration", "transitionTimingFunction",
         "transitionDelay", "animationName", "animationDuration", "animationTimingFunction",
         "animationIterationCount")
TOKENS = ("tokenFast", "tokenNormal", "tokenInstant")
# A numeric prefix, so `.15` and `0.15` compare equal.
NUM = re.compile(r"^[-+]?\d*\.?\d+")


def strip_class(ancestor):
    """`div._panel_x._contained_y` -> `div`; `button[role=menuitem].t-menu-item` -> `button[role=menuitem]`."""
    tag = ancestor.split('.')[0]
    role = ""
    if "[role=" in tag:
        role = tag.split("[role=")[1].split("]")[0]
        tag = tag.split("[")[0]
    return tag + ("[role=%s]" % role if role else "")


def norm_chain(row, depth=2):
    """The component's ancestor chain, class names dropped - implementation-independent."""
    parts = [strip_class(a) for a in (row.get("ancestors") or [])[1:depth]]
    return " < ".join(parts)


def own(row):
    """The element's own kind: tag plus ARIA role."""
    tag = row.get("tag") or "?"
    role = row.get("role") or ""
    return tag + ("[role=%s]" % role if role else "")


def same(a, b):
    na, nb = NUM.match(str(a or "").strip()), NUM.match(str(b or "").strip())
    if na and nb:
        try:
            return float(na.group()) == float(nb.group())
        except ValueError:
            pass
    return str(a or "").strip() == str(b or "").strip()


def values_match(ref_row, port_row):
    """True when the two sides' computed motion values agree."""
    for prop in PROPS + TOKENS:
        rv, pv = ref_row.get(prop), port_row.get(prop)
        if rv is None or pv is None:
            continue
        if not same(rv, pv):
            return False
    return True


def value_diffs(ref_rows, port_rows):
    diffs = []
    for prop in PROPS + TOKENS:
        rv = sorted({str(r.get(prop)) for r in ref_rows if r.get(prop) is not None})
        pv = sorted({str(r.get(prop)) for r in port_rows if r.get(prop) is not None})
        if not rv or not pv:
            continue
        if not all(same(a, b) for a in rv for b in pv):
            diffs.append((prop, rv, pv))
    return diffs


def build_population(surface):
    """The census keyed by (label, own kind). This is the component POPULATION."""
    population = defaultdict(list)
    for row in (surface or {}).get("census") or []:
        population[(row.get("label") or "", own(row))].append(row)
    return population


def pair_group(ref_rows, port_rows):
    """Pair two groups that share a (label, kind).

    The ANCESTOR CHAIN is the disambiguator, not the pairing key: the reference's drawer nav item
    (`a` < div < div) and the port's (`a` < div < nav < aside) are the same KIND but sit in
    different containers, and comparing them as one component would be the old defect wearing a
    different hat. So:
      * one node on each side -> they are the same component;
      * several on one side -> pair them by chain, and a group whose chains do not agree is
        AMBIGUOUS, which is a fact about the capture, never a divergence.
    """
    if len(ref_rows) == 1 and len(port_rows) == 1:
        return [(ref_rows[0], port_rows[0], ref_rows[0], port_rows[0])], []
    ref_by_chain = defaultdict(list)
    port_by_chain = defaultdict(list)
    for row in ref_rows:
        ref_by_chain[norm_chain(row)].append(row)
    for row in port_rows:
        port_by_chain[norm_chain(row)].append(row)
    paired = []
    ambiguous = []
    for chain in sorted(set(ref_by_chain) & set(port_by_chain)):
        ref_group, port_group = ref_by_chain[chain], port_by_chain[chain]
        if not ref_rows[0].get("label"):
            # An UNLABELLED component cannot be paired: two icon-only buttons in the same
            # container are interchangeable by name, so zipping them pairs whichever two the
            # DOM happened to list first. That is the old defect - a pair that matched different
            # components - in a different hat, so the group is reported as undecided instead.
            ambiguous.append(("both", chain, ref_group))
            continue
        for ref_row, port_row in zip(ref_group, port_group):
            paired.append((ref_row, port_row, ref_row, port_row))
    for chain in sorted(set(ref_by_chain) ^ set(port_by_chain)):
        side = "reference" if chain in ref_by_chain else "port"
        rows = ref_by_chain.get(chain) or port_by_chain.get(chain) or []
        ambiguous.append((side, chain, rows))
    return paired, ambiguous


def match_surface(name, ref_surface, port_surface):
    """Pair the two populations and score the pairs. Returns (findings, counts)."""
    ref_pop = build_population(ref_surface)
    port_pop = build_population(port_surface)
    shared = sorted(set(ref_pop) & set(port_pop))
    ref_only = sorted(set(ref_pop) - set(port_pop))
    port_only = sorted(set(port_pop) - set(ref_pop))
    findings = []
    paired_count = 0
    ambiguous_count = 0

    for key in shared:
        label, kind = key
        paired, ambiguous = pair_group(ref_pop[key], port_pop[key])
        paired_count += len(paired)
        ambiguous_count += len(ambiguous)
        for ref_row, port_row, _, _ in paired:
            diffs = value_diffs([ref_row], [port_row])
            if diffs:
                findings.append({
                    "surface": name, "kind": "PROP-DIFF", "component": label or "(no label)",
                    "chain": norm_chain(ref_row), "element": kind,
                    "detail": "; ".join("%s: ref %s vs port %s" % (p, rv, pv) for p, rv, pv in diffs),
                    "reference": describe([ref_row]), "port": describe([port_row]),
                })
        for side, chain, rows in ambiguous:
            findings.append({
                "surface": name, "kind": "AMBIGUOUS", "component": label or "(no label)",
                "chain": chain, "element": kind,
                "detail": "the %s renders %d node(s) with this label and kind that the other side "
                          "does not place in the same container, so this pair cannot decide the "
                          "component's motion" % (side, len(rows)),
                "reference": describe(ref_pop[key]) if side == "reference" else "absent",
                "port": describe(port_pop[key]) if side == "port" else "absent",
            })

    for key in ref_only:
        label, kind = key
        rows = ref_pop[key]
        findings.append({
            "surface": name, "kind": "REF-ONLY", "component": label or "(no label)",
            "chain": norm_chain(rows[0]), "element": kind,
            "detail": "the reference renders this component and the port renders no component with "
                      "the same label and kind",
            "reference": describe(rows), "port": "absent",
        })

    for key in port_only:
        label, kind = key
        rows = port_pop[key]
        findings.append({
            "surface": name, "kind": "PORT-ONLY", "component": label or "(no label)",
            "chain": norm_chain(rows[0]), "element": kind,
            "detail": "the port renders this component and the reference renders no component with "
                      "the same label and kind",
            "reference": "absent", "port": describe(rows),
        })

    return findings, {
        "population_ref": len(ref_pop),
        "population_port": len(port_pop),
        "paired": paired_count,
        "ref_only": len(ref_only),
        "port_only": len(port_only),
        "ambiguous": ambiguous_count,
        "scan_nodes_ref": len((ref_surface or {}).get("rows") or []),
        "scan_nodes_port": len((port_surface or {}).get("rows") or []),
    }


def describe(rows):
    first = rows[0]
    return "%d node(s), transition %s / %s" % (
        len(rows), first.get("transitionProperty"), first.get("transitionDuration"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pair", action="append", required=True,
                    help="ref.json:port.json pair (repeatable)")
    ap.add_argument("--json", default=None)
    args = ap.parse_args()

    all_findings = []
    summary = {}
    for spec in args.pair:
        ref_path, port_path = spec.split(":", 1)
        ref = json.load(open(ref_path))
        port = json.load(open(port_path))
        shared = sorted(set(ref.get("surfaces", {})) & set(port.get("surfaces", {})))
        for name in shared:
            findings, counts = match_surface(name, ref["surfaces"][name], port["surfaces"][name])
            all_findings.extend(findings)
            summary.setdefault(name, []).append(counts)
        missing = sorted(set(ref.get("surfaces", {})) ^ set(port.get("surfaces", {})))
        if missing:
            summary.setdefault("__missing__", []).extend(missing)

    out = {"findings": all_findings, "summary": summary}
    if args.json:
        Path(args.json).write_text(json.dumps(out, indent=1))
    print(json.dumps(out, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
