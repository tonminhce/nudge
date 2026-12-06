#!/usr/bin/env python3
"""Port half of the template-variable family leg (the WF-17 ask).

Compiles the REAL port files - `workflow/variable/{path,value,template,resolve}.rs` plus
`workflow/filter.rs` - into a throwaway bin crate with `#[path]`/`include!`, without touching
`rust/target` and without a workspace build (a canonical gate may be live; a cold `cargo test -p
nudge-server` here would recompiles the crate and can OOM the harness). The generated program answers
the same `template-matrix-2026-12-06.json` cases the reference oracle answered inside twenty-ref, in the
same row schema, so `diff-template-oracles.py` can compare them case by case.

Nothing here mutates the repo state beyond the one artifact it writes.

Usage:
  python3 rust/parity/workflow/capture-port-template-oracle.py
Env:
  NUDGE_WORKFLOW_SRC   override the workflow source dir
  NUDGE_TARGET_DIR     warm cargo target dir to borrow rlibs from
                       (default /tmp/nudge-target-workflow-tier)
"""

import hashlib
import json
import os
import shutil
import subprocess
import sys
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
SRC = os.environ.get(
    "NUDGE_WORKFLOW_SRC", os.path.join(ROOT, "rust", "crates", "server", "src", "workflow"))
TARGET = os.environ.get("NUDGE_TARGET_DIR", "/tmp/nudge-target-workflow-tier")
DEPS = os.path.join(TARGET, "debug", "deps")
MATRIX = os.path.join(HERE, "template-matrix-2026-12-06.json")
OUT_DIR = os.path.join(HERE, "handlebars")
OUT = os.path.join(OUT_DIR, "template-family.port-2026-12-06.json")
WORK = "/tmp/nudge-wf17-port-harness"

SOURCES = {
    "path": os.path.join(SRC, "variable", "path.rs"),
    "value": os.path.join(SRC, "variable", "value.rs"),
    "template": os.path.join(SRC, "variable", "template.rs"),
    "resolve": os.path.join(SRC, "variable", "resolve.rs"),
    "filter": os.path.join(SRC, "filter.rs"),
}

MAIN_TEMPLATE = r"""
#![allow(dead_code)]

// serde_json::Value is already in this module scope: workflow/filter.rs imports it, and
// include! splices that file into the crate root.
use std::io::Read;

mod workflow {
    pub mod variable {
        #[path = "__PATH_RS__"]
        pub mod path;
        #[path = "__VALUE_RS__"]
        pub mod value;
        #[path = "__TEMPLATE_RS__"]
        pub mod template;
        #[path = "__RESOLVE_RS__"]
        pub mod resolve;
    }
}

// The real step-filter operand resolver lives in workflow/filter.rs. include! (rather than a `mod`
// declaration) keeps its private items reachable from this crate root, so the operand rows are the
// port's own answer and not a re-implementation of it.
include!("__FILTER_RS__");

use workflow::variable::resolve as port_resolve;
use workflow::variable::template as port_template;
use workflow::variable::template::TemplateVariableWithFallback as PortVariable;

fn encode(value: Option<Value>) -> Value {
    match value {
        None => serde_json::json!({ "state": "undefined" }),
        Some(inner) => serde_json::json!({ "state": "json", "value": inner }),
    }
}

fn encode_variable(variable: Option<PortVariable>) -> Value {
    match variable {
        None => serde_json::json!({ "state": "undefined" }),
        Some(variable) => serde_json::json!({
            "state": "json",
            "value": {
                "name": variable.name,
                "fallback": match variable.fallback {
                    None => Value::Null,
                    Some(text) => Value::String(text),
                },
            },
        }),
    }
}

fn variable_from_json(raw: &Value) -> PortVariable {
    PortVariable {
        name: raw.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
        fallback: raw
            .get("fallback")
            .and_then(Value::as_str)
            .map(|text| text.to_string()),
    }
}

fn main() -> Result<(), String> {
    let path = std::env::args().nth(1).ok_or("usage: harness <matrix.json>")?;
    let mut raw = String::new();
    std::fs::File::open(&path)
        .map_err(|error| format!("matrix open: {error}"))?
        .read_to_string(&mut raw)
        .map_err(|error| format!("matrix read: {error}"))?;
    let matrix: Value =
        serde_json::from_str(&raw).map_err(|error| format!("matrix parse: {error}"))?;

    let replace_text = matrix["replacementText"].as_str().unwrap_or("[REPLACED]").to_string();
    let operand_context = matrix
        .get("operandContext")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));

    let mut template_rows = Vec::new();
    for case in matrix["cases"].as_array().unwrap_or(&Vec::new()) {
        let template = case["template"].as_str().unwrap_or_default().to_string();
        let parsed = port_template::parse_template_variable_with_fallback(&template);
        let formatted = parsed
            .as_ref()
            .map(|variable| port_template::format_template_variable_with_fallback(variable));
        let roundtrip = formatted
            .as_ref()
            .and_then(|text| port_template::parse_template_variable_with_fallback(text));
        let replaced = port_template::replace_template_variables(
            &template,
            &|_| replace_text.clone(),
        );
        let malformed = port_template::find_malformed_template_variable(&template);
        let tokens = port_resolve::find_variable_tokens(&template);
        // The reference's side of this field is `template.match(/{{[^{}]+}}/g)`, which is JSON null
        // when nothing matched, so an empty token list answers `null` here rather than `undefined`.
        let matches = Some(if tokens.is_empty() {
            Value::Null
        } else {
            Value::Array(
                tokens
                    .iter()
                    .map(|(_, _, text)| Value::String(text.clone()))
                    .collect(),
            )
        });

        template_rows.push(serde_json::json!({
            "id": case["id"],
            "group": case["group"],
            "input": template.clone(),
            "parse": encode_variable(parsed),
            "format": encode(formatted.map(Value::String)),
            "roundtrip": encode_variable(roundtrip),
            "replaced": replaced,
            "malformed": encode(malformed.map(Value::String)),
            "matches": encode(matches),
            "isVariableReference": port_resolve::is_variable_reference(&Value::String(template)),
        }));
    }

    let mut format_rows = Vec::new();
    for case in matrix["formatCases"].as_array().unwrap_or(&Vec::new()) {
        let variable = variable_from_json(&case["variable"]);
        let formatted = port_template::format_template_variable_with_fallback(&variable);
        let reparsed = port_template::parse_template_variable_with_fallback(&formatted);
        format_rows.push(serde_json::json!({
            "id": case["id"],
            "variable": case["variable"].clone(),
            "formatted": encode(Some(Value::String(formatted))),
            "reparsed": encode_variable(reparsed),
        }));
    }

    let mut operand_rows = Vec::new();
    for case in matrix["operandCases"].as_array().unwrap_or(&Vec::new()) {
        let value = case["value"].clone();
        let operand = case["operand"].as_str().unwrap_or_default();
        let before = port_resolve::resolve_input(&value, &operand_context);
        let was_undefined = before.is_undefined();
        let (pair_value, pair_operand) =
            resolve_filter_value_and_operand(&value, operand, &operand_context);

        operand_rows.push(serde_json::json!({
            "id": case["id"],
            "input": value,
            "operand": operand,
            "resolved": encode(Some(pair_value)),
            "operandOut": encode(Some(Value::String(pair_operand))),
            "resolvedWasUndefined": was_undefined,
        }));
    }

    let decision_context = matrix
        .get("decisionContext")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    let mut decision_rows = Vec::new();
    for case in matrix["decisionCases"].as_array().unwrap_or(&Vec::new()) {
        let answer = match (|| -> Result<bool, FilterError> {
            let filters: Vec<StepFilter> = serde_json::from_value(case["stepFilters"].clone())
                .map_err(|error| FilterError { message: format!("stepFilters: {error}") })?;
            let groups: Vec<StepFilterGroup> = serde_json::from_value(case["stepFilterGroups"].clone())
                .map_err(|error| FilterError { message: format!("stepFilterGroups: {error}") })?;
            evaluate_step_filters(&filters, &groups, &decision_context)
        })() {
            Ok(flag) => serde_json::json!({ "state": "json", "value": flag }),
            Err(error) => serde_json::json!({ "state": "error", "message": error.message }),
        };
        decision_rows.push(serde_json::json!({
            "id": case["id"],
            "note": case.get("note").cloned().unwrap_or(Value::Null),
            "answer": answer,
        }));
    }

    println!(
        "{}",
        serde_json::json!({
            "templateRows": template_rows,
            "formatRows": format_rows,
            "operandRows": operand_rows,
            "decisionRows": decision_rows,
        })
    );

    Ok(())
}
"""


def md5(path):
    with open(path, "rb") as handle:
        return hashlib.md5(handle.read()).hexdigest()


PROBES = {
    "serde_json": 'fn main() { let _ = serde_json::json!({"a": 1}); }\n',
    # filter.rs derives Serialize/Deserialize, so the probe has to prove the derive re-export works
    # in this rlib, not just that the trait is nameable.
    "serde": (
        "use serde::Deserialize;\nuse serde::Serialize;\n"
        "#[derive(Serialize, Deserialize)]\nstruct Probe { a: u32 }\n"
        "fn main() { let _ = Probe { a: 1 }; }\n"
    ),
    "chrono": 'fn main() { let _ = chrono::Utc::now(); }\n',
}


def candidates(name):
    """Every rlib/dylib for a crate name in the warm deps dir, newest first."""
    found = []
    for entry in os.listdir(DEPS):
        if entry.startswith("lib%s-" % name) and entry.endswith((".rlib", ".dylib")):
            found.append((os.path.getmtime(os.path.join(DEPS, entry)), os.path.join(DEPS, entry)))
    return [path for _, path in sorted(found, reverse=True)]


def probe(name, path, extra):
    """Does THIS rustc actually load this rlib? The warm dir holds several builds per crate name and
    only some are readable by the host toolchain, so the answer has to be measured, not assumed."""
    src = os.path.join(WORK, "probe_%s.rs" % name)
    with open(src, "w", encoding="utf-8") as handle:
        handle.write(PROBES[name])
    command = [
        "rustc", "--edition", "2021", "-o", os.path.join(WORK, "probe_%s" % name), src,
        "-L", "dependency=%s" % DEPS,
        "--extern", "%s=%s" % (name, path),
    ]
    for other in extra:
        command += ["--extern", "%s=%s" % (other, extra[other])]
    return subprocess.run(command, capture_output=True, text=True, timeout=600).returncode == 0


def chosen_rlibs():
    """MEASURED rlib selection: the warm dir carries several builds per crate name and some are not
    loadable by the host rustc (it reports E0463 for them), so each candidate is compile-probed and the
    first one the toolchain actually reads is used."""
    picked = {}
    for name in ("serde_json", "serde", "chrono"):
        for path in candidates(name):
            if probe(name, path, picked):
                picked[name] = path
                break
    if len(picked) != 3:
        raise SystemExit("no loadable rlib for: %s (checked %s)" % (
            ", ".join(n for n in ("serde_json", "serde", "chrono") if n not in picked), DEPS))
    return picked


def main():
    missing = [key for key, path in SOURCES.items() if not os.path.exists(path)]
    if missing:
        raise SystemExit("port sources absent: %s" % ", ".join(missing))

    os.makedirs(WORK, exist_ok=True)
    externs = chosen_rlibs()

    source = MAIN_TEMPLATE
    for key in ("path", "value", "template", "resolve", "filter"):
        source = source.replace("__%s_RS__" % key.upper(), SOURCES[key])
    main_rs = os.path.join(WORK, "main.rs")
    with open(main_rs, "w", encoding="utf-8") as handle:
        handle.write(source)

    binary = os.path.join(WORK, "port-template-harness")
    command = [
        "rustc",
        "--edition",
        "2021",
        "-C",
        "debuginfo=0",
        "-o",
        binary,
        main_rs,
        "-L",
        "dependency=%s" % DEPS,
    ]
    for name in ("serde_json", "serde", "chrono"):
        if name in externs:
            command += ["--extern", "%s=%s" % (name, externs[name])]

    build = subprocess.run(command, capture_output=True, text=True, timeout=900)
    if build.returncode != 0:
        print("RUSTC_RC=%s" % build.returncode)
        print(build.stderr[-4000:])
        raise SystemExit("port harness compile failed")

    run = subprocess.run(
        [binary, MATRIX], capture_output=True, text=True, timeout=300)
    if run.returncode != 0:
        raise SystemExit("port harness run failed rc=%s: %s" % (
            run.returncode, run.stderr[:600]))

    payload = json.loads(run.stdout)
    head = subprocess.run(["git", "-C", ROOT, "rev-parse", "HEAD"],
                          capture_output=True, text=True)
    branch = subprocess.run(["git", "-C", ROOT, "rev-parse", "--abbrev-ref", "HEAD"],
                            capture_output=True, text=True)
    report = {
        "capturedAt": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "side": "port",
        "captureMethod": (
            "rustc --edition 2021 of a generated bin crate that #[path]-includes the real "
            "workflow/variable/{{path,value,template,resolve}}.rs and include!s workflow/filter.rs, so "
            "every answer comes from the shipped port code; rlibs borrowed read-only from %s, "
            "rust/target and the live gate untouched" % DEPS),
        "gitHead": head.stdout.strip(),
        "gitBranch": branch.stdout.strip(),
        "sourceMd5": {key: md5(path) for key, path in SOURCES.items()},
        "externs": externs,
        "matrix": "rust/parity/workflow/template-matrix-2026-12-06.json",
        "patternSurfaceNote": (
            "matches come from resolve::find_variable_tokens, the port's public token scan; "
            "template.rs keeps the byte-identical private twin find_pattern_tokens, which the harness "
            "cannot reach - the existing cargo pin pattern_scanning_matches_the_reference_regex_on_"
            "nested_braces covers that one"),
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
    print("GIT_HEAD=%s BRANCH=%s" % (head.stdout.strip(), branch.stdout.strip()))
    for key, digest in sorted(report["sourceMd5"].items()):
        print("SRC_MD5_%s=%s" % (key, digest))
    undefined_parse = [r["id"] for r in payload["templateRows"] if r["parse"]["state"] == "undefined"]
    print("PORT_PARSE_UNDEFINED=%d %s" % (len(undefined_parse), ",".join(undefined_parse)))
    malformed_hits = [r["id"] for r in payload["templateRows"] if r["malformed"]["state"] == "json"]
    print("PORT_MALFORMED_FOUND=%d %s" % (len(malformed_hits), ",".join(malformed_hits)))
    switched = [
        r["id"] for r in payload["operandRows"] if r["operandOut"]["value"] != r["operand"]]
    print("PORT_OPERAND_SWITCHED=%d %s" % (len(switched), ",".join(switched)))
    print("PORT_RESOLVER_UNDEFINED_ROWS=%s" % ",".join(
        r["id"] for r in payload["operandRows"] if r.get("resolvedWasUndefined")))
    threw = [r["id"] for r in payload["decisionRows"] if r["answer"]["state"] == "error"]
    print("PORT_DECISION_THREW=%d %s" % (len(threw), ",".join(threw)))
    print("PORT_DECISION_TRUE=%s" % ",".join(
        r["id"] for r in payload["decisionRows"]
        if r["answer"]["state"] == "json" and r["answer"]["value"] is True))
    print("PORT_DECISION_FALSE=%s" % ",".join(
        r["id"] for r in payload["decisionRows"]
        if r["answer"]["state"] == "json" and r["answer"]["value"] is False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
