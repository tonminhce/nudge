#!/usr/bin/env python3
"""WF-20 instrument: the MCP tool step's result framing, measured on both planes.

One shared fixture list (`mcp-error-shapes-2026-12-06.json`) of CallToolResult shapes is executed by
the reference's shipped selector inside the running container and by the port's own
`from_call_tool_result`, then diffed. The port side needs no workspace build: the two pure functions
are sliced out of `workflow/actions/mcp_client.rs` at run time and compiled into a throwaway crate
against the serde_json rlib, so this runs beside a live gate without touching `rust/target`.

Provenance is asserted, not assumed: the container's live bytes for the util are md5-compared against
the tracked copy in `ref-source/`, and the port slice is taken from the file on disk in the same
invocation, so neither half can be a stale quote.

Usage:
  python3 rust/parity/workflow/run-mcp-error-shapes.py [--flip]
Env:
  NUDGE_REF_CONTAINER   defaults to twenty-ref
  NUDGE_TARGET_DIR      dir holding debug/deps with the serde_json rlib (read-only borrow)
"""

import hashlib
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
MATRIX = os.path.join(HERE, "mcp-error-shapes-2026-12-06.json")
CAPTURE = os.path.join(HERE, "ref-source", "capture-mcp-error-shapes.cjs")
TRACKED_UTIL = os.path.join(HERE, "ref-source", "wf-from-call-tool-result-to-tool-output.util.js")
CONTAINER_UTIL = ("/app/packages/twenty-server/dist/engine/metadata-modules/mcp-server/utils/"
                  "from-call-tool-result-to-tool-output.util.js")
MCP_RS = os.path.join(ROOT, "rust", "crates", "server", "src", "workflow", "actions", "mcp_client.rs")
EXEC_RS = os.path.join(ROOT, "rust", "crates", "server", "src", "workflow", "actions", "exec.rs")
TARGET = os.environ.get("NUDGE_TARGET_DIR", "/tmp/nudge-target-workflow-tier")
DEPS = os.path.join(TARGET, "debug", "deps")
CONTAINER = os.environ.get("NUDGE_REF_CONTAINER", "twenty-ref")
WORK = "/tmp/nudge-wf20-mcp-shapes"
DATE = "2026-12-06"
# The reference's message field is built from the tool name and is not part of the port's outcome
# type, so the comparison is limited to the fields both planes carry.
COMPARED = ("success", "error", "result", "throw")

CRATE_HEAD = r"""#![allow(dead_code)]

use serde_json::{json, Map, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum McpToolCallOutcome {
    Succeeded { result: Value },
    Failed { error: String },
}

pub const MCP_TOOL_REPORTED_ERROR_MESSAGE: &str = "__REFUSAL__";

__BODY__

fn main() {
    let mut raw = String::new();
    std::io::Read::read_to_string(&mut std::io::stdin(), &mut raw).expect("matrix on stdin");
    let matrix: Value = serde_json::from_str(&raw).expect("matrix is json");
    let cases = matrix["cases"].as_array().expect("cases is an array");
    let mut rows = Vec::new();
    for case in cases {
        let outcome = from_call_tool_result(&case["result"]);
        let mut out = Map::new();
        match outcome {
            McpToolCallOutcome::Succeeded { result } => {
                out.insert(String::from("success"), Value::Bool(true));
                out.insert(String::from("result"), result);
            }
            McpToolCallOutcome::Failed { error } => {
                out.insert(String::from("success"), Value::Bool(false));
                out.insert(String::from("error"), Value::String(error));
            }
        }
        let mut row = Map::new();
        row.insert(String::from("id"), case["id"].clone());
        row.insert(String::from("out"), Value::Object(out));
        rows.push(Value::Object(row));
    }
    let mut doc = Map::new();
    doc.insert(String::from("rows"), Value::Array(rows));
    println!("{}", serde_json::to_string(&Value::Object(doc)).expect("rows serialize"));
}
"""


def md5(text):
    return hashlib.md5(text.encode("utf-8")).hexdigest()


def rlib(name):
    found = [
        (os.path.getmtime(os.path.join(DEPS, entry)), os.path.join(DEPS, entry))
        for entry in os.listdir(DEPS)
        if entry.startswith("lib%s-" % name) and entry.endswith(".rlib")
    ] if os.path.isdir(DEPS) else []
    if not found:
        raise SystemExit("no %s rlib in %s - rebuild the lane's dep set first" % (name, DEPS))
    return sorted(found, reverse=True)[0][1]


def port_slice(flipped):
    """Cut from_call_tool_result and its strip helper out of the live module, byte for byte."""
    with open(MCP_RS, encoding="utf-8") as handle:
        text = handle.read()
    start = text.index("pub fn from_call_tool_result(")
    helper = text.index("fn content_items_without_binary_payload(")
    depth = 0
    end = text.index("{", helper)
    while end < len(text):
        if text[end] == "{":
            depth += 1
        elif text[end] == "}":
            depth -= 1
            if depth == 0:
                end += 1
                break
        end += 1
    body = text[start:end]
    lines = body.count("\n") + 1

    with open(EXEC_RS, encoding="utf-8") as handle:
        exec_text = handle.read()
    refusal = re.search(
        r'pub const MCP_TOOL_REPORTED_ERROR_MESSAGE: &str = "([^"]+)";', exec_text)
    if not refusal:
        raise SystemExit("the refusal const is not where the harness expects it in exec.rs")

    if flipped:
        # The one-line fix the row proposes: filter on the item type after the same strip the
        # success path uses. If this does not change the divergent count, the table never saw the
        # bug and the measurement is decorative.
        needle = '.filter_map(|item| item.get("text").and_then(Value::as_str))'
        if needle not in body:
            raise SystemExit("flip needle absent - the error join changed shape, re-read the module")
        body = body.replace(
            needle,
            '.filter_map(|item| if item.get("type").and_then(Value::as_str) == Some("text") '
            '{ item.get("text").and_then(Value::as_str) } else { None })')

    crate = CRATE_HEAD.replace("__BODY__", body).replace("__REFUSAL__", refusal.group(1))
    return crate, lines


def build_and_run(crate, matrix_json, tag):
    os.makedirs(WORK, exist_ok=True)
    crate_path = os.path.join(WORK, "wf20_%s.rs" % tag)
    binary = os.path.join(WORK, "wf20-%s" % tag)
    with open(crate_path, "w", encoding="utf-8") as handle:
        handle.write(crate)
    compile = subprocess.run(
        ["rustc", "--edition", "2021", "-C", "debuginfo=0", "-o", binary, crate_path,
         "-L", "dependency=%s" % DEPS, "--extern", "serde_json=%s" % rlib("serde_json")],
        capture_output=True, text=True, timeout=600)
    if compile.returncode != 0:
        print(compile.stderr[-4000:])
        raise SystemExit("port harness compile failed (tag=%s)" % tag)
    run = subprocess.run([binary], input=matrix_json, capture_output=True, text=True, timeout=120)
    if run.returncode != 0:
        raise SystemExit("port harness run failed: %s" % run.stderr[-1500:])
    return json.loads(run.stdout.strip().splitlines()[-1])


def reference(matrix_json):
    with open(CAPTURE, encoding="utf-8") as handle:
        script = handle.read()
    result = subprocess.run(
        ["docker", "exec", "-i", "-w", "/app/packages/twenty-server", CONTAINER,
         "node", "-e", script],
        input=matrix_json, capture_output=True, text=True, timeout=300)
    if result.returncode != 0:
        raise SystemExit("reference capture failed rc=%s: %s" % (
            result.returncode, (result.stderr or result.stdout)[:900]))
    payload = json.loads(result.stdout)
    live = subprocess.run(["docker", "exec", CONTAINER, "md5sum", CONTAINER_UTIL],
                          capture_output=True, text=True, timeout=60)
    live_md5 = live.stdout.split()[0] if live.returncode == 0 and live.stdout else None
    with open(TRACKED_UTIL, encoding="utf-8") as handle:
        tracked = handle.read()
    return payload, live_md5, md5(tracked)


def key(out):
    return json.dumps({k: out[k] for k in COMPARED if k in out}, sort_keys=True)


def main():
    flip = "--flip" in sys.argv
    with open(MATRIX, encoding="utf-8") as handle:
        matrix_text = handle.read()
    matrix = json.loads(matrix_text)

    ref, live_md5, tracked_md5 = reference(matrix_text)
    if live_md5 != tracked_md5:
        raise SystemExit(
            "the container's util bytes (%s) no longer match the tracked copy (%s) - re-capture the "
            "carrier before reading this table" % (live_md5, tracked_md5))

    body, lines = port_slice(flip)
    port = build_and_run(body, matrix_text, "flipped" if flip else "port")

    ref_rows = {r["id"]: r["out"] for r in ref["rows"]}
    port_rows = {r["id"]: r["out"] for r in port["rows"]}
    expected = {c["id"]: c["expect"] for c in matrix["cases"]}
    if set(ref_rows) != set(port_rows) or set(ref_rows) != set(expected):
        raise SystemExit("the two halves or the matrix do not cover the same ids")

    divergent = []
    for case_id in sorted(ref_rows):
        if key(ref_rows[case_id]) != key(port_rows[case_id]):
            divergent.append(case_id)
    prediction_miss = [c for c in sorted(ref_rows)
                       if expected[c] != ("diverge" if c in divergent else "agree")]

    verdict = {
        "measuredAt": ref["capturedAt"],
        "flipped": flip,
        "caseCount": len(ref_rows),
        "agree": len(ref_rows) - len(divergent),
        "divergent": divergent,
        "refusalThrows": sorted(cid for cid, out in ref_rows.items() if out.get("throw")),
        "pairs": [{"id": cid, "reference": ref_rows[cid], "port": port_rows[cid]}
                  for cid in sorted(ref_rows)],
        "provenance": {
            "carrier": CONTAINER_UTIL,
            "carrier_md5": live_md5,
            "carrier_md5_matches_tracked_copy": True,
            "port_slice_lines": lines,
            "port_slice_from": os.path.relpath(MCP_RS, ROOT),
            "ref_capture_method": ref["captureMethod"],
        },
    }
    out_path = os.path.join(HERE, "mcp-error-shapes.%s%s.json" % (
        "flipped-" if flip else "", "verdict-" + DATE))
    with open(out_path, "w", encoding="utf-8") as handle:
        handle.write(json.dumps(verdict, indent=2, ensure_ascii=False) + "\n")

    if not flip:
        with open(os.path.join(HERE, "mcp-error-shapes.ref-%s.json" % DATE), "w",
                  encoding="utf-8") as handle:
            handle.write(json.dumps(ref, indent=2, ensure_ascii=False) + "\n")
        with open(os.path.join(HERE, "mcp-error-shapes.port-%s.json" % DATE), "w",
                  encoding="utf-8") as handle:
            handle.write(json.dumps({"side": "port", "rows": port["rows"],
                                     "carrier": verdict["provenance"]}, indent=2) + "\n")

    print("CASES=%s" % verdict["caseCount"])
    print("AGREE=%s" % verdict["agree"])
    print("DIVERGENT=%s %s" % (len(divergent), ",".join(divergent)))
    print("REF_THROWS=%s %s" % (len(verdict["refusalThrows"]), ",".join(verdict["refusalThrows"])))
    print("PREDICTION_MISMATCH=%s %s" % (len(prediction_miss), ",".join(prediction_miss)))
    print("PORT_SLICE_LINES=%s" % lines)
    print("VERDICT=%s" % os.path.relpath(out_path, ROOT))
    return 0


if __name__ == "__main__":
    sys.exit(main())
