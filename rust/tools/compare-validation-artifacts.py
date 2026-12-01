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
        return None, "<not probed>"
    errors = result.get("errors")
    if errors is None:
        return (result["http"], normalise_body(result.get("body"))), normalise_body(result.get("body"))
    if not errors:
        verdict = "%s %s" % (result["http"], "DATA" if result.get("hasData") else "EMPTY")
        return (result["http"], (), ()), verdict
    codes = tuple(error.get("code", "?") for error in errors)
    messages = tuple(error.get("message", "") for error in errors)
    verdict = "%s %s :: %s" % (result["http"], ",".join(codes), " | ".join(messages))
    return (result["http"], codes, messages), "%s %s :: %s" % (
        result["http"],
        ",".join(codes[:3]),
        " | ".join(messages)[:150],
    )


def flatten(artifact):
    rows = {}
    for op, scenarios in (artifact.get("ops") or {}).items():
        endpoint = scenarios.get("endpoint") or "/metadata"
        for scenario, result in scenarios.items():
            if scenario == "endpoint":
                continue
            rows["%s %s.%s" % (endpoint.strip("/"), op, scenario)] = result
    for path, result in (artifact.get("rest") or {}).items():
        rows["rest %s" % path] = result
    return rows


def main() -> int:
    if len(sys.argv) != 4:
        raise SystemExit("usage: compare-validation-artifacts.py REFERENCE.json PORT.json OUT.md")
    reference = flatten(json.load(open(sys.argv[1])))
    port = flatten(json.load(open(sys.argv[2])))
    differing = 0
    one_sided = 0
    rows = []
    for key in sorted(set(reference) | set(port)):
        left = shape(reference.get(key))[0]
        right = shape(port.get(key))[0]
        left_text = shape(reference.get(key))[1]
        right_text = shape(port.get(key))[1]
        if left is None or right is None:
            one_sided += 1
            differs = True
            verdict = "one-sided"
        else:
            differs = left != right
            differing += int(differs)
            verdict = "DIFF" if differs else "match"
        rows.append((key, left_text, right_text, differs, verdict))
    with open(sys.argv[3], "w") as handle:
        handle.write("# metadata and REST validation probe comparison\n\n")
        handle.write("| case | reference | port | verdict |\n| --- | --- | --- | --- |\n")
        for key, left, right, _, verdict in rows:
            handle.write(
                "| %s | %s | %s | %s |\n" % (key, left.replace("|", "\\|"), right.replace("|", "\\|"), verdict)
            )
        handle.write(
            "\n%d differing cases of %d comparable, %d one-sided (port-shaped or reference-only queries)\n"
            % (differing, len(rows) - one_sided, one_sided)
        )
    print(
        "%d differing cases of %d comparable, %d one-sided"
        % (differing, len(rows) - one_sided, one_sided)
    )
    for key, left, right, differs, verdict in rows:
        if differs:
            print("DIFF %-52s\n  ref  %s\n  port %s" % (key, left, right))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
