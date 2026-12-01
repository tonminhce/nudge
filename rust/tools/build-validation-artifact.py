"""Fold the two-sided probe artifacts into the committed parity file.

Writes parity/backend/validation-probe-2026-12-01.json with a reference section, a port section
and a per-case verdict map, keeps the server-validation lane's original per-op table under
`server_validation_lane`, and folds any front-document sweep files given as extra arguments.
"""

import importlib.util
import json
import os
import sys

_helper = os.path.join(os.path.dirname(os.path.abspath(__file__)), "compare-validation-artifacts.py")
_spec = importlib.util.spec_from_file_location("compare_validation_artifacts", _helper)
compare = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(compare)
flatten = compare.flatten
shape = compare.shape


def main():
    if len(sys.argv) < 5:
        raise SystemExit(
            "usage: build-validation-artifact.py REFERENCE.json PORT.json PRIOR.json OUT.json [SWEEP.json ...]"
        )
    reference = json.load(open(sys.argv[1]))
    port = json.load(open(sys.argv[2]))
    prior = json.load(open(sys.argv[3]))
    left = flatten(reference)
    right = flatten(port)
    verdicts = {}
    counts = {"match": 0, "differing": 0, "one_sided": 0}
    for key in sorted(set(left) | set(right)):
        a = shape(left.get(key))[0]
        b = shape(right.get(key))[0]
        if a is None or b is None:
            verdict = "one-sided"
            counts["one_sided"] += 1
        elif a == b:
            verdict = "match"
            counts["match"] += 1
        else:
            verdict = "differing"
            counts["differing"] += 1
        verdicts[key] = {
            "verdict": verdict,
            "reference": shape(left.get(key))[1],
            "port": shape(right.get(key))[1],
        }
    artifact = {
        "generated": "2026-12-01",
        "lane": "feature/backend-validation-rest",
        "summary": counts,
        "reference": {
            "base": reference.get("base"),
            "credential": reference.get("credential", "token"),
            "ops": reference.get("ops"),
            "rest": reference.get("rest"),
        },
        "port": {
            "base": port.get("base"),
            "credential": port.get("credential", "token"),
            "ops": port.get("ops"),
            "rest": port.get("rest"),
        },
        "verdicts": verdicts,
        "server_validation_lane": prior,
    }
    sweeps = {}
    for path in sys.argv[5:]:
        rows = json.load(open(path))
        sweeps[os.path.basename(path)] = {
            key: {
                "verdict": row["verdict"],
                "reference": [row["reference"]["http"]] + row["reference"]["messages"][:3],
                "port": [row["port"]["http"]] + row["port"]["messages"][:3],
                "variables": row["variables"],
                "document": row["document"][:300],
            }
            for key, row in rows.items()
        }
    if sweeps:
        artifact["front_document_sweeps"] = sweeps
    with open(sys.argv[4], "w") as handle:
        json.dump(artifact, handle, indent=1, sort_keys=True)
    print(
        "wrote %s: %d match, %d differing, %d one-sided"
        % (sys.argv[4], counts["match"], counts["differing"], counts["one_sided"])
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
