r"""Emit the metadata deprecation registries from the tracked reference capture.

`rust/parity/deprecation/reference-live-2026-12-03.json` is the wire contract: every deprecation the
running reference published on `/metadata`, per member class. The port has to declare the same pair, so
the reason strings are copied out of that file here rather than typed by hand, and a member whose type or
name the port does not declare is reported as skipped instead of being declared against nothing.

Prints the four Rust consts to stdout; `--json` prints the decision table instead.
"""

import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.environ.get("REPO_ROOT") or os.path.abspath(os.path.join(HERE, "..", ".."))
CAPTURE = os.environ.get(
    "DEPRECATION_CAPTURE", os.path.join(REPO, "rust/parity/deprecation/reference-live-2026-12-03.json"))

spec = importlib.util.spec_from_file_location("api_surface_diff", os.path.join(HERE, "api-surface-diff.py"))
diff = importlib.util.module_from_spec(spec)
spec.loader.exec_module(diff)

CLASS_NAMES = {
    "field": "FIELD_DEPRECATIONS",
    "rootField": "ROOT_FIELD_DEPRECATIONS",
    "argument": "ARGUMENT_DEPRECATIONS",
    "inputField": "INPUT_FIELD_DEPRECATIONS",
}


def rust_str(value):
    return '"%s"' % value.replace("\\", "\\\\").replace('"', '\\"')


def decisions(capture, port_meta):
    """(class, key tuple, reason, declared, why) for every reference /metadata deprecation."""
    meta = capture["planes"]["/metadata"]["deprecations"]
    registry = port_meta["typeRegistry"]
    inputs = port_meta["inputTypes"]
    ops = port_meta["ops"]
    # A union's TYPE_REGISTRY tuple is an empty placeholder; the member's own field list lives in
    # UNION_REGISTRY, so a deprecated member of a union variant is declared even with no registry row.
    union_fields = {}
    for members in (port_meta.get("unionRegistry") or {}).values():
        for member, fields in members:
            union_fields.setdefault(member, set()).update(fields)
    out = []
    for row in meta["objectFields"]:
        fields = set((registry.get(row["type"]) or {}).get("fields") or {})
        fields |= union_fields.get(row["type"], set())
        declared = row["field"] in fields
        out.append(("field", (row["type"], row["field"]), row["reason"], declared,
                    "" if declared else "%s declares no field %s (TYPE_REGISTRY/UNION_REGISTRY)" % (
                        row["type"], row["field"])))
    for row in meta["rootFields"]:
        declared = row["field"] in ops
        out.append(("rootField", (row["type"], row["field"]), row["reason"], declared,
                    "" if declared else "%s absent from ROOT_FIELDS/ARG_SPECS" % row["field"]))
    for row in meta["arguments"]:
        args = ops.get(row["field"], {}).get("args") or {}
        names = list(args) if not isinstance(args, dict) else list(args)
        declared = row["field"] in ops and row["arg"] in names
        out.append(("argument", (row["type"], row["field"], row["arg"]), row["reason"], declared,
                    "" if declared else "%s.%s absent from ARG_SPECS" % (row["field"], row["arg"])))
    for row in meta["inputFields"]:
        members = inputs.get(row["type"]) or ()
        declared = row["type"] in inputs and row["inputField"] in members
        out.append(("inputField", (row["type"], row["inputField"]), row["reason"], declared,
                    "" if declared else "%s absent from INPUT_TYPES" % row["type"]
                    if row["type"] not in inputs else "%s absent from %s's input set" % (
                        row["inputField"], row["type"])))
    return out


def render(rows):
    parts = []
    for cls, name in CLASS_NAMES.items():
        entries = [r for r in rows if r[0] == cls and r[3]]
        ty = "(&str, &str, &str, &str)" if cls == "argument" else "(&str, &str, &str)"
        parts.append("const %s: &[%s] = &[" % (name, ty))
        for entry in entries:
            key, reason = entry[1], entry[2]
            parts.append("    (%s, %s)," % (", ".join(rust_str(k) for k in key), rust_str(reason)))
        parts.append("];")
        parts.append("")
    return "\n".join(parts).rstrip() + "\n"


def main():
    argv = sys.argv[1:]
    capture_path = argv[0] if argv and not argv[0].startswith("--") else CAPTURE
    capture = json.load(open(capture_path))
    port_meta = diff.parse_port_metadata()
    rows = sorted(decisions(capture, port_meta), key=lambda r: (list(CLASS_NAMES).index(r[0]), r[1]))
    if "--json" in argv:
        json.dump([{"cls": r[0], "key": list(r[1]), "reason": r[2], "declared": r[3], "why": r[4]}
                   for r in rows], sys.stdout, indent=1)
        print()
        return 0
    sys.stdout.write(render(rows))
    skipped = [r for r in rows if not r[3]]
    for cls in CLASS_NAMES:
        kept = sum(1 for r in rows if r[0] == cls and r[3])
        total = sum(1 for r in rows if r[0] == cls)
        sys.stderr.write("%s: %d/%d declared\n" % (cls, kept, total))
    for r in skipped:
        sys.stderr.write("  skipped %s %s: %s\n" % (r[0], ".".join(r[1]), r[4]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
