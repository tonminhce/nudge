#!/usr/bin/env python3
"""Lane-side leg for the WF-17 filter pins, without a workspace build.

`rust/crates/server/src/workflow/filter.rs` carries the ledger's WF-17 pins in its own `#[cfg(test)]`
module, and a canonical gate is the only thing allowed to compile `nudge-server` into `rust/target`.
This script compiles that module's tests against the three rlibs they actually need (serde, serde_json,
chrono) so they can be run and flip-proven beside a live gate.

Scope limit, printed as `PINS_SKIPPED`: the three pins that reach `crate::workflow::actions` or
`crate::workflow::runner` need the whole server crate, so their `use` lines are cut from the generated
copy and they are NOT run here. The measurement leg for those stays the canonical gate. Everything the
filter module answers on its own runs.

Usage:
  python3 rust/parity/workflow/run-filter-pins.py [test-name-substring]
Env:
  NUDGE_WORKFLOW_SRC   override the workflow source dir
  NUDGE_TARGET_DIR     dir holding debug/deps with the rlibs (read-only borrow)
"""

import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
SRC = os.environ.get(
    "NUDGE_WORKFLOW_SRC", os.path.join(ROOT, "rust", "crates", "server", "src", "workflow"))
TARGET = os.environ.get("NUDGE_TARGET_DIR", "/tmp/nudge-target-workflow-tier")
DEPS = os.path.join(TARGET, "debug", "deps")
WORK = "/tmp/nudge-wf17-pin-harness"
CROSS_MODULE = ("crate::workflow::actions", "crate::workflow::runner")

CRATE = r"""
#![allow(dead_code)]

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

include!("__FILTER_RS__");
"""


def rlib(name):
    found = [
        (os.path.getmtime(os.path.join(DEPS, entry)), os.path.join(DEPS, entry))
        for entry in os.listdir(DEPS)
        if entry.startswith("lib%s-" % name) and entry.endswith(".rlib")
    ] if os.path.isdir(DEPS) else []
    if not found:
        raise SystemExit("no %s rlib in %s" % (name, DEPS))
    return sorted(found, reverse=True)[0][1]


def filtered_filter_rs(text):
    """Cut only the test items whose body names a sibling server module; keep every helper.

    Helpers are matched by brace extent rather than by splitting on the next `#[test]`, because a helper
    declared between two tests would otherwise leave with the test above it.
    """
    if "#[cfg(test)]\nmod tests {" not in text:
        raise SystemExit("filter.rs carries no #[cfg(test)] mod tests")

    skipped = []
    for match in reversed(list(re.finditer(r"(?m)^    #\[test\]\n    fn (\w+)\(", text))):
        brace = text.index("{", match.end())
        depth = 0
        end = brace
        while end < len(text):
            if text[end] == "{":
                depth += 1
            elif text[end] == "}":
                depth -= 1
                if depth == 0:
                    end += 1
                    break
            end += 1
        chunk = text[match.start():end]
        if any(marker in chunk for marker in CROSS_MODULE):
            skipped.append(match.group(1))
            text = text[:match.start()] + text[end + 1:]

    if not skipped:
        raise SystemExit("no cross-module pin cut - the split rule stopped matching, so the leg is stale")
    return text, sorted(skipped)


def main():
    source_path = os.path.join(SRC, "filter.rs")
    with open(source_path, encoding="utf-8") as handle:
        text = handle.read()
    tests, skipped = filtered_filter_rs(text)

    os.makedirs(WORK, exist_ok=True)
    with open(os.path.join(WORK, "filter_under_test.rs"), "w", encoding="utf-8") as handle:
        handle.write(tests)

    crate = CRATE
    for key in ("path", "value", "template", "resolve"):
        crate = crate.replace(
            "__%s_RS__" % key.upper(), os.path.join(SRC, "variable", "%s.rs" % key))
    crate = crate.replace("__FILTER_RS__", os.path.join(WORK, "filter_under_test.rs"))
    crate_rs = os.path.join(WORK, "filter_pins.rs")
    with open(crate_rs, "w", encoding="utf-8") as handle:
        handle.write(crate)

    env = dict(os.environ, CARGO_MANIFEST_DIR=os.path.join(ROOT, "rust", "crates", "server"))
    binary = os.path.join(WORK, "filter-pins")
    command = [
        "rustc", "--edition", "2021", "-C", "debuginfo=0", "--test", "-o", binary, crate_rs,
        "-L", "dependency=%s" % DEPS,
    ]
    for name in ("serde", "serde_json", "chrono"):
        command += ["--extern", "%s=%s" % (name, rlib(name))]

    build = subprocess.run(command, capture_output=True, text=True, timeout=900, env=env)
    if build.returncode != 0:
        print("RUSTC_RC=%s" % build.returncode)
        print(build.stderr[-6000:])
        raise SystemExit("filter pin harness compile failed")

    run = subprocess.run(
        [binary, "--nocapture"] + ([sys.argv[1]] if len(sys.argv) > 1 else []),
        capture_output=True, text=True, timeout=600, env=env)
    print(run.stdout[-9000:])
    if run.stderr.strip():
        print("STDERR:", run.stderr[-2500:])
    print("PINS_SKIPPED=%d %s" % (len(skipped), ",".join(skipped)))
    for line in run.stdout.splitlines():
        if "test result:" in line or "FAILED" in line:
            print("PIN_" + line.strip().replace(" ", "_"))
    return run.returncode


if __name__ == "__main__":
    sys.exit(main())
