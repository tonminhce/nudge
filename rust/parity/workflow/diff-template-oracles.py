#!/usr/bin/env python3
"""Two-sided verdict for the template-variable family (the WF-17 ask).

Feeds the SAME matrix to both halves and compares their ANSWERS case by case:

  reference: rust/parity/workflow/handlebars/template-family.ref-2026-12-06.json
             (capture-reference-template-oracle.py, the shipped 2.61.0 bundle run inside twenty-ref)
  port:      rust/parity/workflow/handlebars/template-family.port-2026-12-06.json
             (capture-port-template-oracle.py, the real workflow/variable/*.rs + workflow/filter.rs)

Writes rust/parity/workflow/handlebars/template-family.verdict-2026-12-06.json with one verdict per
case, so the ledger row points at a measured artifact instead of a source reading.

Usage: python3 rust/parity/workflow/diff-template-oracles.py
"""

import json
import os
import subprocess
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
REF = os.path.join(HERE, "handlebars", "template-family.ref-2026-12-06.json")
PORT = os.path.join(HERE, "handlebars", "template-family.port-2026-12-06.json")
OUT = os.path.join(HERE, "handlebars", "template-family.verdict-2026-12-06.json")
MATRIX = os.path.join(HERE, "template-matrix-2026-12-06.json")

FIELDS = ["parse", "format", "roundtrip", "replaced", "malformed", "matches", "isVariableReference"]
FORMAT_FIELDS = ["formatted", "reparsed"]
OPERAND_FIELDS = ["resolved", "operandOut"]
DECISION_FIELDS = ["answer"]

# The one representation difference that is not a behavioural difference: the reference object carries
# no `fallback` key at all when the token has no fallback, the Rust struct always has Option<String>.
NORMALIZATIONS = [
    "parse/roundtrip/reparsed: a missing `fallback` key (reference) and `fallback: null` (port) are the "
    "same answer, because TemplateVariableWithFallback models the absent case as Option::None",
    "matches: both halves emit JSON null when the pattern found no token (the reference's "
    "`template.match(/{{[^{}]+}}/g)` is null, the port's token scan is empty), so no representation "
    "rule is needed - verified by the empty/nest/malformed/adjacent groups all agreeing",
    "answer: a throwing case is compared on the FACT of throwing and on the boolean otherwise; the "
    "message TEXT is reported in the artifact but not asserted, because the exception types differ by "
    "language (WorkflowStepExecutorException vs FilterError)",
    "decision: `D*` rows are the hand-written legs, `S-<TYPE>-<OPERAND>-<STATE>` rows are the operand "
    "sweep the matrix generator emits (every reference ViewFilterOperand name captured from the bundle "
    "x 6 field types x 3 value states), bucketed per type in byGroup",
    "divergences: each differing case is labelled with a mechanism read off its own answers "
    "(undefined-in-answer / nothing-resolves-to-null / operand-accepted-by-port-only / "
    "operand-supported-by-reference-only), so a family cannot be renamed without the artifact changing",
]


def normalise(field, payload):
    if field == "answer" and isinstance(payload, dict) and payload.get("state") == "error":
        return {"state": "error"}
    if field not in ("parse", "roundtrip", "reparsed"):
        return payload
    if payload.get("state") != "json":
        return payload
    value = dict(payload.get("value") or {})
    value.setdefault("fallback", None)
    return {"state": payload["state"], "value": value}


def compare(side_id, group, ref_row, port_row, fields):
    diffs = []
    for field in fields:
        ref_answer = normalise(field, ref_row.get(field))
        port_answer = normalise(field, port_row.get(field))
        if ref_answer != port_answer:
            diffs.append({
                "field": field,
                "reference": ref_answer,
                "port": port_answer,
            })
    return {
        "id": side_id,
        "group": group,
        "input": ref_row.get("input"),
        "agree": not diffs,
        "diffs": diffs,
    }


def index(rows):
    out = {}
    for row in rows:
        out[row["id"]] = row
    return out


def classify(row, case_value):
    """Name the mechanism a divergence belongs to from the answers themselves.

    `undefined-in-answer`  a side returned JS undefined where the other returned a JSON value.
    `nothing-resolves-to-null` the case's value is a variable that resolves to nothing and the two
        planes then differ -- the port collapses that state to Value::Null before comparing, the
        reference keeps undefined, so equality legs and the emptiness switch both move.
    `operand-rejected-one-side-only` the value was a plain literal, so the difference is which
        (type, operand) pairs each side claims to support.
    """
    states = [(d["reference"] or {}).get("state") for d in row["diffs"]] + \
             [(d["port"] or {}).get("state") for d in row["diffs"]]
    if "undefined" in states:
        return "undefined-in-answer"
    if isinstance(case_value, str) and case_value.startswith("{{"):
        return "nothing-resolves-to-null"
    errored = {(d["reference"] or {}).get("state") == "error" for d in row["diffs"]}
    if errored == {True}:
        return "operand-accepted-by-port-only"
    if errored == {False}:
        return "operand-supported-by-reference-only"
    return "answer-differs-on-a-defined-value"


def main():
    for path in (REF, PORT, MATRIX):
        if not os.path.exists(path):
            raise SystemExit("missing artifact: %s" % path)

    ref = json.load(open(REF, encoding="utf-8"))
    port = json.load(open(PORT, encoding="utf-8"))
    matrix = json.load(open(MATRIX, encoding="utf-8"))

    ref_t, port_t = index(ref["templateRows"]), index(port["templateRows"])
    ref_f, port_f = index(ref["formatRows"]), index(port["formatRows"])
    ref_o, port_o = index(ref["operandRows"]), index(port["operandRows"])
    ref_d, port_d = index(ref["decisionRows"]), index(port["decisionRows"])

    missing = sorted(
        {c["id"] for c in matrix["cases"]} - set(ref_t) - set(port_t)
        | {c["id"] for c in matrix["formatCases"]} - set(ref_f) - set(port_f)
        | {c["id"] for c in matrix["operandCases"]} - set(ref_o) - set(port_o)
        | {c["id"] for c in matrix.get("decisionCases", [])} - set(ref_d) - set(port_d))

    results = []
    for case in matrix["cases"]:
        cid = case["id"]
        if cid in ref_t and cid in port_t:
            results.append(compare(cid, "template:" + case["group"], ref_t[cid], port_t[cid], FIELDS))
    for case in matrix["formatCases"]:
        cid = case["id"]
        if cid in ref_f and cid in port_f:
            results.append(compare(cid, "format", ref_f[cid], port_f[cid], FORMAT_FIELDS))
    for case in matrix["operandCases"]:
        cid = case["id"]
        if cid in ref_o and cid in port_o:
            results.append(compare(cid, "operand", ref_o[cid], port_o[cid], OPERAND_FIELDS))
    for case in matrix.get("decisionCases", []):
        cid = case["id"]
        if cid in ref_d and cid in port_d:
            # S-<TYPE>-<OPERAND>-<STATE> rows bucket per field type so the operand-vocabulary inventory
            # and the hand-written legs stay separately countable in byGroup.
            group = "sweep:" + cid.split("-")[1] if cid.startswith("S-") else "decision"
            results.append(compare(cid, group, ref_d[cid], port_d[cid], DECISION_FIELDS))

    divergent = [r for r in results if not r["agree"]]
    value_by_case = {c["id"]: (c["stepFilters"][0].get("value") if c.get("stepFilters") else None)
                     for c in matrix.get("decisionCases", [])}
    operand_value = {c["id"]: c.get("value") for c in matrix.get("operandCases", [])}
    mechanisms = {}
    for row in divergent:
        case_value = value_by_case.get(row["id"], operand_value.get(row["id"]))
        name = classify(row, case_value)
        bucket = mechanisms.setdefault(name, {"cases": 0, "ids": []})
        bucket["cases"] += 1
        bucket["ids"].append(row["id"])
        row["mechanism"] = name
    by_group = {}
    for row in results:
        bucket = by_group.setdefault(row["group"], {"cases": 0, "divergent": 0})
        bucket["cases"] += 1
        bucket["divergent"] += 0 if row["agree"] else 1

    head = subprocess.run(["git", "-C", os.path.abspath(os.path.join(HERE, "..", "..", "..")),
                           "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()

    report = {
        "measuredAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "item": "workflow template-variable family + filter operand resolution (WF-17)",
        "method": (
            "one shared input matrix, both sides executed: the reference's own shipped bundle inside "
            "the twenty-ref container, the port's real workflow/variable/*.rs and workflow/filter.rs "
            "compiled into a throwaway harness crate; answers compared per case per field"),
        "normalizations": NORMALIZATIONS,
        "matrix": "rust/parity/workflow/template-matrix-2026-12-06.json",
        "referenceArtifact": "rust/parity/workflow/handlebars/template-family.ref-2026-12-06.json",
        "portArtifact": "rust/parity/workflow/handlebars/template-family.port-2026-12-06.json",
        "referenceProvenance": ref.get("moduleProvenance"),
        "portProvenance": {"gitHead": head, "sourceMd5": port.get("sourceMd5")},
        "counts": {
            "casesCompared": len(results),
            "agree": len(results) - len(divergent),
            "divergent": len(divergent),
            "unscoredIds": missing,
            "fieldsPerTemplateCase": len(FIELDS),
            "checks": sum(
                len(FIELDS) if r["group"].startswith("template")
                else len(OPERAND_FIELDS) if r["group"] == "operand"
                else len(FORMAT_FIELDS) if r["group"] == "format"
                else len(DECISION_FIELDS) for r in results),
        },
        "byGroup": by_group,
        "mechanisms": mechanisms,
        "verdict": "MEASURED-EQUAL" if not divergent else "MEASURED-DIVERGENT",
        # The agree rows keep only their identity; the differing rows carry their field evidence below.
        "cases": [{"id": r["id"], "group": r["group"], "agree": r["agree"]} for r in results],
        "divergences": divergent,
    }

    with open(OUT, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(OUT)
    print("VERDICT=%s COMPARED=%d AGREE=%d DIVERGENT=%d CHECKS=%d UNSCORED=%d" % (
        report["verdict"], len(results), report["counts"]["agree"], len(divergent),
        report["counts"]["checks"], len(missing)))
    for group, bucket in sorted(by_group.items()):
        print("GROUP %-22s cases=%-3d divergent=%d" % (
            group, bucket["cases"], bucket["divergent"]))
    for name, bucket in sorted(mechanisms.items(), key=lambda kv: -kv[1]["cases"]):
        print("MECHANISM %-38s cases=%-3d %s" % (
            name, bucket["cases"], ",".join(bucket["ids"][:8]) + ("..." if bucket["cases"] > 8 else "")))
    for row in divergent:
        for diff in row["diffs"]:
            print("DIVERGE %s [%s] %s ref=%s port=%s" % (
                row["id"], row["group"], diff["field"],
                json.dumps(diff["reference"])[:150], json.dumps(diff["port"])[:150]))
    return 0 if not divergent else 3


if __name__ == "__main__":
    raise SystemExit(main())
