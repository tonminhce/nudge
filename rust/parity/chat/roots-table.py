#!/usr/bin/env python3
"""Emit the per-root wire table from the saved capture JSONs.

Reads the reference probe (rust/parity/chat/reference/ops-roots-full.json) and the port
probes (rust/parity/chat/port/{light,dark}/ops-port-*.json), prints one row per root per
side with the status and the first error message or the data payload, and marks rows whose
bodies are byte-identical across sides. The interpretation lives in LEDGER-ROWS.md; this
script only reports what the artifacts contain.
"""

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent


def load(path):
    data = json.loads(pathlib.Path(path).read_text())
    return {c["name"]: c for c in data["captures"]}


def answer(capture):
    body = json.loads(capture["body"])
    errors = body.get("errors")
    if errors:
        err = errors[0]
        msg = err.get("message", "")
        ext = err.get("extensions", {}) or {}
        code = ext.get("code", "")
        sub = ext.get("subCode", "")
        tail = f" code={code}" + (f" subCode={sub}" if sub else "")
        return f"errors[{msg[:110]}{tail}]"
    data = body.get("data")
    if data is None:
        return "data:null"
    keys = ", ".join(f"{k}:{json.dumps(v)[:60]}" for k, v in data.items())
    return f"data{{{keys}}}"


def main():
    ref = load(ROOT / "reference" / "ops-roots-full.json")
    port_light = load(ROOT / "port" / "light" / "ops-port-light.json")
    port_dark = load(ROOT / "port" / "dark" / "ops-port-dark.json")
    out = []
    out.append("| root | reference answer | port (light) answer | port (dark) answer | bodies identical? |")
    out.append("| --- | --- | --- | --- | --- |")
    order = list(ref)
    for name in order:
        rc = ref[name]
        lc = port_light.get(name)
        dc = port_dark.get(name)
        ident = "yes" if (lc and rc["body"] == lc["body"]) else "no"
        out.append(
            f"| `{name}` | `{answer(rc)}` | `{answer(lc)}` | `{answer(dc)}` | {ident} |"
        )
    port_only = sorted(set(port_light) - set(ref))
    if port_only:
        out.append("")
        out.append(f"Port probes not present in the reference set: {', '.join(port_only)}")
    print("\n".join(out))


if __name__ == "__main__":
    sys.exit(main())
