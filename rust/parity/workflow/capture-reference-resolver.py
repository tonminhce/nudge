#!/usr/bin/env python3
"""Reference leg of the workflow variable-resolver parity matrix.

The reference exposes no dry-run endpoint, so its resolver contract is captured
where it actually runs: the shipped `twenty-shared/utils` bundle inside the
twenty-ref container. `resolveInput`, `isVariableReference` and
`resolveStringTemplate` are pure functions of (input, context), so evaluating
them in that bundle answers the same question the executor would, with no HTTP
mutation and no write to twenty_ref.

Read-only: `docker exec ... node` only imports and calls pure functions. Nothing
here touches the reference database or sends a mutation.

Usage:
  python3 rust/parity/workflow/capture-reference-resolver.py
"""

import json
import os
import subprocess
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
MATRIX = os.path.join(HERE, "resolver-matrix.json")
OUT_DIR = os.path.join(HERE, "handlebars")
OUT = os.path.join(OUT_DIR, "resolveInput.ref-2026-12-05.json")
CONTAINER = os.environ.get("NUDGE_REF_CONTAINER", "twenty-ref")
RESOLVER = "/app/packages/twenty-shared/dist/utils/variable-resolver.mjs"
EVALUATOR = "/app/packages/twenty-shared/dist/utils/evalFromContext.mjs"

NODE_SCRIPT = """
import { resolveInput, isVariableReference, resolveStringTemplate } from "__RESOLVER__";
import { evalFromContext } from "__EVALUATOR__";

const matrix = __MATRIX__;
const context = matrix.context;
const encode = (value) => JSON.stringify(value) === undefined
  ? { state: "undefined" }
  : { state: "json", value: JSON.parse(JSON.stringify(value)) };

const rows = matrix.rows.map((row) => {
  const resolved = resolveInput(row.input, context);
  const isReference = isVariableReference(row.input);
  const template = typeof row.input === "string"
    ? encode(resolveStringTemplate(row.input, context))
    : null;
  const whole = typeof row.input === "string" ? evalFromContext(row.input, context) : undefined;

  return {
    id: row.id,
    kind: row.kind,
    input: row.input,
    isReference: isReference,
    resolved: encode(resolved),
    eval: encode(whole),
    template: template,
    operandSwitch: isReference && resolved === null,
  };
});

process.stdout.write(JSON.stringify({ rows: rows }, null, 2));
"""


def main():
    matrix = json.load(open(MATRIX, encoding="utf-8"))
    script = (
        NODE_SCRIPT
        .replace("__RESOLVER__", RESOLVER)
        .replace("__EVALUATOR__", EVALUATOR)
        .replace("__MATRIX__", json.dumps(matrix))
    )
    result = subprocess.run(
        ["docker", "exec", CONTAINER, "node", "--input-type=module", "-e", script],
        capture_output=True,
        text=True,
        timeout=120,
    )
    if result.returncode != 0:
        raise SystemExit(
            f"reference resolver probe failed rc={result.returncode}: {result.stderr[:400]}"
        )

    payload = json.loads(result.stdout)
    report = {
        "capturedAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "container": CONTAINER,
        "resolverModule": RESOLVER,
        "evaluatorModule": EVALUATOR,
        "captureMethod": (
            "the reference's own shipped twenty-shared bundle evaluated inside the "
            "twenty-ref container (pure functions, read-only, no HTTP mutation, no "
            "database write); the matrix and context come from resolver-matrix.json"
        ),
        "whyNotHttp": (
            "neither plane of the reference exposes a workflow dry-run, test or "
            "execute root that renders a step input, so resolveInput has no live "
            "wire surface to capture"
        ),
        "rowCount": len(payload["rows"]),
        "rows": payload["rows"],
    }

    os.makedirs(OUT_DIR, exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as handle:
        json.dump(report, handle, indent=2, sort_keys=True)
        handle.write("\n")

    print(OUT)
    for row in payload["rows"]:
        state = row["resolved"]["state"]
        value = "undefined" if state == "undefined" else json.dumps(row["resolved"]["value"])
        template = row["template"]
        rendered = (
            "-" if template is None
            else ("undefined" if template["state"] == "undefined" else json.dumps(template["value"]))
        )
        print(f'{row["id"]} {row["kind"]:>22} ref={value[:44]:<44} tpl={rendered[:34]}')


if __name__ == "__main__":
    main()
