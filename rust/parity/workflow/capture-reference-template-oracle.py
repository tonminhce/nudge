#!/usr/bin/env python3
"""Reference half of the template-variable family leg (the WF-17 ask).

The reference has no dry-run root that renders a step template, so its contract is captured where it
actually runs: the shipped 2.61.0 bundle inside the twenty-ref container. Every function called here
is pure over (input, context) - `parseTemplateVariableWithFallback`, `formatTemplateVariableWithFallback`,
`replaceTemplateVariables`, `findMalformedTemplateVariable`, `TEMPLATE_VARIABLE_PATTERN`,
`isVariableReference`, `resolveFilterValueAndOperand`. Read-only: `docker exec ... node` imports and
calls, writes nothing to the container, the reference database, or the reference's HTTP surface.

The same matrix is fed to the port's `workflow::variable::template` functions by
`port-template-harness.rs`; `diff-template-oracles.py` compares the two halves case by case.

Usage: python3 rust/parity/workflow/capture-reference-template-oracle.py
"""

import hashlib
import json
import os
import subprocess
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
MATRIX = os.path.join(HERE, "template-matrix-2026-12-06.json")
OUT_DIR = os.path.join(HERE, "handlebars")
OUT = os.path.join(OUT_DIR, "template-family.ref-2026-12-06.json")
CONTAINER = os.environ.get("NUDGE_REF_CONTAINER", "twenty-ref")

SHARED = "/app/packages/twenty-shared/dist/utils"
MODULES = {
    "parse": SHARED + "/template-variable/parse-template-variable-with-fallback.mjs",
    "format": SHARED + "/template-variable/format-template-variable-with-fallback.mjs",
    "replace": SHARED + "/template-variable/replace-template-variables.mjs",
    "malformed": SHARED + "/template-variable/find-malformed-template-variable.mjs",
    "pattern": SHARED + "/template-variable/template-variable-pattern.mjs",
    "resolver": SHARED + "/variable-resolver.mjs",
    "operand": "/app/packages/twenty-server/dist/modules/workflow/workflow-executor/utils/resolve-filter-value-and-operand.util.js",
    "evaluator": "/app/packages/twenty-server/dist/modules/workflow/workflow-executor/workflow-actions/filter/utils/evaluate-step-filters.util.js",
}
# The committed captures the parallel session landed for the same modules, so the run proves it is
# executing the bytes the repo says it is.
CAPTURES = {
    "parse": "ref-parse-template-variable-with-fallback.mjs",
    "format": "ref-format-template-variable-with-fallback.mjs",
    "replace": "ref-replace-template-variables.mjs",
    "malformed": "ref-find-malformed-template-variable.mjs",
    "pattern": "ref-template-variable-pattern.mjs",
    "operand": "ref-resolve-filter-value-and-operand.util.js",
}

NODE_SCRIPT = """
import { parseTemplateVariableWithFallback as parse } from "__PARSE__";
import { formatTemplateVariableWithFallback as format } from "__FORMAT__";
import { replaceTemplateVariables as replace } from "__REPLACE__";
import { findMalformedTemplateVariable as malformed } from "__MALFORMED__";
import { TEMPLATE_VARIABLE_PATTERN as pattern } from "__PATTERN__";
import { resolveInput, isVariableReference } from "__RESOLVER__";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire("/app/packages/twenty-server/dist/index.js");
const { resolveFilterValueAndOperand } = require("__OPERAND__");
const { evaluateStepFilters } = require("__EVALUATOR__");

// The matrix arrives on stdin: 390 decision rows do not fit in an exec argv.
const matrix = JSON.parse(readFileSync(0, "utf8"));
const replaceText = matrix.replacementText;
const encode = (value) =>
  value === undefined ? { state: "undefined" } : { state: "json", value: value };

const templateRows = matrix.cases.map((c) => {
  const parsed = parse(c.template);
  const formatted = parsed === undefined ? undefined : format(parsed);
  const roundtrip = formatted === undefined ? undefined : parse(formatted);
  const matches = c.template.match(pattern);
  return {
    id: c.id,
    group: c.group,
    input: c.template,
    parse: encode(parsed),
    format: encode(formatted),
    roundtrip: encode(roundtrip),
    replaced: replace(c.template, (v) => replaceText),
    malformed: encode(malformed(c.template)),
    matches: encode(matches),
    isVariableReference: isVariableReference(c.template),
  };
});

const formatRows = matrix.formatCases.map((c) => ({
  id: c.id,
  variable: c.variable,
  formatted: encode(format(c.variable)),
  reparsed: encode(parse(format(c.variable))),
}));

const operandRows = matrix.operandCases.map((c) => {
  const out = resolveFilterValueAndOperand({
    value: c.value,
    operand: c.operand,
    context: matrix.operandContext,
  });
  return {
    id: c.id,
    input: c.value,
    operand: c.operand,
    resolved: encode(out.value),
    operandOut: encode(out.operand),
  };
});

const decisionRows = matrix.decisionCases.map((c) => {
  let answer;
  try {
    answer = {
      state: "json",
      value: evaluateStepFilters({
        stepFilters: c.stepFilters,
        stepFilterGroups: c.stepFilterGroups,
        context: matrix.decisionContext,
      }),
    };
  } catch (error) {
    answer = { state: "error", message: String(error === null || error === void 0 ? void 0 : error.message) };
  }
  return { id: c.id, note: c.note, answer };
});

process.stdout.write(
  JSON.stringify({ templateRows, formatRows, operandRows, decisionRows }, null, 2)
);
"""


def container_md5(path):
    result = subprocess.run(
        ["docker", "exec", CONTAINER, "md5sum", path],
        capture_output=True, text=True, timeout=60,
    )
    if result.returncode != 0:
        return None
    return result.stdout.split()[0] if result.stdout.strip() else None


def local_md5(path):
    if not os.path.exists(path):
        return None
    return hashlib.md5(open(path, "rb").read()).hexdigest()


def main_md5(capture):
    result = subprocess.run(
        ["git", "show", "origin/main:rust/parity/workflow/ref-source/" + capture],
        cwd=os.path.dirname(HERE), capture_output=True, text=True, timeout=60,
    )
    if result.returncode != 0:
        return None
    return hashlib.md5(result.stdout.encode("utf-8")).hexdigest()


def main():
    matrix = json.load(open(MATRIX, encoding="utf-8"))
    script = NODE_SCRIPT
    for key, path in MODULES.items():
        script = script.replace("__%s__" % key.upper(), path)
    provenance = {}
    live_md5 = {}
    for key, capture in CAPTURES.items():
        live = container_md5(MODULES[key])
        live_md5[key] = live
        if live is None:
            provenance[key] = "container_module_unreadable"
            continue
        others = {
            "worktree": local_md5(os.path.join(HERE, "ref-source", capture)),
            "origin_main": main_md5(capture),
        }
        matched = [name for name, digest in others.items() if digest == live]
        if matched:
            provenance[key] = "live_bytes_identical_to_" + "_and_".join(sorted(matched))
        else:
            provenance[key] = "DIFFERS live=%s worktree=%s origin_main=%s" % (
                live, others["worktree"], others["origin_main"])

    result = subprocess.run(
        ["docker", "exec", "-i", CONTAINER, "node", "--input-type=module", "-e", script],
        input=json.dumps(matrix), capture_output=True, text=True, timeout=300,
    )
    if result.returncode != 0:
        raise SystemExit("reference oracle failed rc=%s: %s" % (
            result.returncode, (result.stderr or result.stdout)[:900]))

    payload = json.loads(result.stdout)
    report = {
        "capturedAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "container": CONTAINER,
        "side": "reference",
        "modules": MODULES,
        "moduleMd5": live_md5,
        "moduleProvenance": provenance,
        "captureMethod": (
            "docker exec twenty-ref node --input-type=module importing the shipped 2.61.0 bundle "
            "modules; every call is a pure function of its input, so nothing is written to the "
            "reference, its database, or its HTTP surface"),
        "whyNotHttp": (
            "no dry-run / test / execute root on either plane renders a step template, so the "
            "template-variable family has no live wire surface - the bundle IS the contract"),
        "matrix": "rust/parity/workflow/template-matrix-2026-12-06.json",
        "counts": {
            "templateRows": len(payload["templateRows"]),
            "formatRows": len(payload["formatRows"]),
            "operandRows": len(payload["operandRows"]),
            "decisionRows": len(payload["decisionRows"]),
        },
        "templateRows": payload["templateRows"],
        "formatRows": payload["formatRows"],
        "operandRows": payload["operandRows"],
        "decisionRows": payload["decisionRows"],
    }

    os.makedirs(OUT_DIR, exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(OUT)
    print("TEMPLATE_ROWS=%d FORMAT_ROWS=%d OPERAND_ROWS=%d DECISION_ROWS=%d" % (
        len(payload["templateRows"]), len(payload["formatRows"]), len(payload["operandRows"]),
        len(payload["decisionRows"])))
    for key, verdict in sorted(provenance.items()):
        print("PROVENANCE_%s=%s" % (key, verdict))
    undefined_parse = [r["id"] for r in payload["templateRows"] if r["parse"]["state"] == "undefined"]
    print("REF_PARSE_UNDEFINED=%d %s" % (len(undefined_parse), ",".join(undefined_parse)))
    malformed_hits = [r["id"] for r in payload["templateRows"] if r["malformed"]["state"] == "json"]
    print("REF_MALFORMED_FOUND=%d %s" % (len(malformed_hits), ",".join(malformed_hits)))
    switched = [r["id"] for r in payload["operandRows"] if r["operandOut"]["value"] != r["operand"]]
    print("REF_OPERAND_SWITCHED=%d %s" % (len(switched), ",".join(switched)))
    threw = [r["id"] for r in payload["decisionRows"] if r["answer"]["state"] == "error"]
    print("REF_DECISION_THREW=%d %s" % (len(threw), ",".join(threw)))
    print("REF_DECISION_TRUE=%s" % ",".join(
        r["id"] for r in payload["decisionRows"]
        if r["answer"]["state"] == "json" and r["answer"]["value"] is True))
    print("REF_DECISION_FALSE=%s" % ",".join(
        r["id"] for r in payload["decisionRows"]
        if r["answer"]["state"] == "json" and r["answer"]["value"] is False))


if __name__ == "__main__":
    main()
