"""Diff two validation probe artifacts and write the per-case verdict table.

Reads the nested per-op artifacts written by validation-probe-rest.py (one for the live reference,
one for the port) and reports every case whose status, payload presence or error list differs.
"""

import json
import sys


def normalise_body(body):
    try:
        parsed = json.loads(body)
    except Exception:
        return "%s non-json:%s" % (body[0] if body else "?", str(body)[:60])
    if isinstance(parsed, dict) and parsed.get("errors"):
        errors = parsed["errors"]
        return "%s %s :: %s" % (
            parsed.get("statusCode", ""),
            ",".join((error.get("extensions") or {}).get("code", "?") for error in errors[:3]),
            " | ".join(error.get("message", "") for error in errors)[:150],
        )
    if isinstance(parsed, dict) and parsed.get("message"):
        return "%s %s :: %s" % (
            parsed.get("statusCode", ""),
            parsed.get("error", ""),
            str(parsed.get("message"))[:120],
        )
    if isinstance(parsed, dict) and parsed.get("error"):
        return "%s %s :: %s" % (
            parsed.get("statusCode", ""),
            parsed.get("error"),
            str(parsed.get("messages"))[:120],
        )
    return "%s payload" % parsed.get("statusCode", "200") if isinstance(parsed, dict) else "payload"


def shape(result):
    if not isinstance(result, dict) or "http" not in result:
        return "<not probed>"
    errors = result.get("errors")
    if errors is None:
        return normalise_body(result.get("body"))
    if not errors:
        return "%s %s" % (result["http"], "DATA" if result.get("hasData") else "EMPTY")
    parts = [error.get("code", "?") for error in errors]
    messages = [error.get("message", "") for error in errors]
    return "%s %s :: %s" % (result["http"], ",".join(parts[:3]), " | ".join(messages)[:150])


def flatten(artifact):
    rows = {}
    for op, scenarios in (artifact.get("ops") or {}).items():
        for scenario, result in scenarios.items():
            if scenario == "endpoint":
                continue
            rows["metadata %s.%s" % (op, scenario)] = result
    for path, result in (artifact.get("rest") or {}).items():
        rows["rest %s" % path] = result
    return rows


def main() -> int:
    if len(sys.argv) != 4:
        raise SystemExit("usage: compare-validation-artifacts.py REFERENCE.json PORT.json OUT.md")
    reference = flatten(json.load(open(sys.argv[1])))
    port = flatten(json.load(open(sys.argv[2])))
    differing = 0
    rows = []
    for key in sorted(set(reference) | set(port)):
        left = shape(reference.get(key))
        right = shape(port.get(key))
        differs = left != right
        differing += int(differs)
        rows.append((key, left, right, differs))
    with open(sys.argv[3], "w") as handle:
        handle.write("# metadata and REST validation probe comparison\n\n")
        handle.write("| case | reference | port | verdict |\n| --- | --- | --- | --- |\n")
        for key, left, right, differs in rows:
            handle.write(
                "| %s | %s | %s | %s |\n" % (key, left.replace("|", "\\|"), right.replace("|", "\\|"), "DIFF" if differs else "match")
            )
        handle.write("\n%d differing cases of %d probed\n" % (differing, len(rows)))
    print("%d differing cases of %d" % (differing, len(rows)))
    for key, left, right, differs in rows:
        if differs:
            print("DIFF %-52s\n  ref  %s\n  port %s" % (key, left, right))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
