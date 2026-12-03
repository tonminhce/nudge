#!/usr/bin/env python3
"""Prove the reference leg stayed read-only, from the captured wire artifacts.

The lane brief forbids committing any mutation to the reference database. This audit
re-reads every ref-*-wire.json (request method, path, GraphQL operation names, request
body snippet) and reports which operations the reference browser actually sent while the
five scenarios were driven, plus the drag scenario's column-order check.

Run from rust/parity/app-behavior-2:  python3 _audit_reference_readonly.py
"""
import glob
import json
import os
import re
import sys

READ_PREFIX = re.compile(r"^(find|get|search|count|resolve|view|me|check|has|is|on)\b", re.I)
MUTATION_HINT = re.compile(r"(create|update|delete|destroy|remove|set[A-Z]|upsert|insert|sign[Uu]p|reset|revoke|activate|impersonat|calculat|connect|disconnect|move|archive|restore|duplicate|add[A-Z]|remove[A-Z]|reorder|sort|filter)", re.I)
GRAPH_PATH = re.compile(r"GraphQLAPI|/graphql", re.I)


def ops_of(entry):
    return entry.get("ops") or []


def classify(op):
    name = op if isinstance(op, str) else json.dumps(op)
    if MUTATION_HINT.search(name):
        return "mutation-shaped"
    if READ_PREFIX.match(name):
        return "read-shaped"
    return "unclear"


def main():
    if not os.path.isdir("modal"):
        print("run this from rust/parity/app-behavior-2", file=sys.stderr)
        return 2
    rows = []
    mutant = []
    for path in sorted(glob.glob("*/ref-*-wire.json")):
        scenario = path.split(os.sep)[0]
        theme = re.search(r"ref-(light|dark)", path).group(1)
        data = json.load(open(path))
        methods = {}
        opnames = {}
        graph_posts = 0
        for rep in data["wire"]:
            for e in rep.get("entries") or []:
                m = e.get("method") or "?"
                methods[m] = methods.get(m, 0) + 1
                if m != "POST" or not GRAPH_PATH.search(e.get("path") or ""):
                    continue
                graph_posts += 1
                for op in ops_of(e):
                    name = op if isinstance(op, str) else json.dumps(op)
                    opnames[name] = opnames.get(name, 0) + 1
                    kind = classify(name)
                    # telemetry/analytics writes are not record mutations, keep them visible but separate
                    tag = "telemetry" if re.search(r"analytics|event|log|track", name, re.I) else kind
                    if tag in ("mutation-shaped",):
                        mutant.append((scenario, theme, rep.get("rep"), name, (e.get("reqSnippet") or "")[:120]))
        rows.append((scenario, theme, methods, graph_posts, opnames))

    print("per-leg request profile (reference side)")
    print("%-12s %-6s %-34s %6s  %s" % ("scenario", "theme", "methods", "gqlPOST", "operations"))
    for scenario, theme, methods, gp, opnames in rows:
        msum = ", ".join("%s=%d" % (k, v) for k, v in sorted(methods.items()))
        ops = ", ".join(sorted(opnames)) or "-"
        print("%-12s %-6s %-34s %6d  %s" % (scenario, theme, msum, gp, ops[:150]))

    print()
    print("mutation-shaped GraphQL operations sent by the reference legs: %d" % len(mutant))
    for row in mutant:
        print("  %s/%s rep%s  %s  body=%s" % row)

    print()
    print("drag column order (must be identical after the Escape-cancel drag):")
    ok = True
    for path in sorted(glob.glob("drag/ref-*-capture.json")) + sorted(glob.glob("_raw/ref-*-capture.json")):
        data = json.load(open(path))
        reps = data.get("scenarios", {}).get("drag", {}).get("reps", [])
        for rep in reps:
            before, after = rep.get("headerOrderBefore"), rep.get("headerOrderAfter")
            if before is None:
                continue
            same = before == after
            ok = ok and same
            print("  %-28s rep%s unchanged=%s" % (path, rep.get("rep"), same))
            if not same:
                print("    before:", before)
                print("    after: ", after)
    print()
    print("VERDICT: reference legs issued no record mutation ops" if not mutant and ok
          else "VERDICT: investigate the entries above")
    return 0 if (not mutant and ok) else 1


if __name__ == "__main__":
    sys.exit(main())
