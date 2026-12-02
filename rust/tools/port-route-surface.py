"""Collect every Axum route the nudge server registers, including multi-line .route() calls."""

import json
import os
import re
import sys

route_re = re.compile(r"\.route\(\s*\"([^\"]+)\"\s*,\s*([\w:]+)\s*\(", re.S)
verb_re = re.compile(r"\b(get|post|put|patch|delete|head|options|trace)\s*\(")


def collect(root="rust/crates/server/src"):
    entries = []
    for dirpath, _, filenames in os.walk(root):
        for name in filenames:
            if not name.endswith(".rs"):
                continue
            path = os.path.join(dirpath, name)
            lines = open(path, errors="replace").read().splitlines()
            source = "\n".join(lines)
            for match in route_re.finditer(source):
                methods = sorted(set(verb_re.findall(match.group(2))))
                line = source[: match.start()].count("\n") + 1
                entries.append(
                    {
                        "path": match.group(1),
                        "methods": ",".join(methods) if methods else "router-nest",
                        "at": "%s:%s" % (path, line),
                    }
                )
    return sorted(entries, key=lambda entry: (entry["path"], entry["at"]))


if __name__ == "__main__":
    entries = collect()
    target = sys.argv[1] if len(sys.argv) > 1 else "/tmp/port-routes-recollected.json"
    with open(target, "w") as handle:
        json.dump(entries, handle, indent=1, sort_keys=True)
    print("registrations:", len(entries))
    print("auth routes:", len({entry["path"] for entry in entries if entry["path"].startswith("/auth/")}))
