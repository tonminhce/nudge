#!/usr/bin/env python3
"""Read the waits each UI-tier capture actually applied (UI-26).

Usage: python3 rust/parity/frontui/stamp-waits.py <run-dir> [...run-dir]

The row this answers is not "is the settle long enough" but "can a reader tell from the artifact how long
the instrument waited". Three waits are in play and only one was ever visible: the capture-level `settleMs`,
the constant post-navigation settle, and the ready-poll ceiling. A scenario could also declare its own
`settleMs` that the runner never read, so this prints the declared value next to the applied ones and marks
whether any side differs - a dead declaration should show up as a mismatch, not as silence.
"""
import json
import os
import sys


def read(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def sides(run_dir):
    for name in sorted(os.listdir(run_dir)):
        if not name.endswith(".json") or name.endswith("-diff.json"):
            continue
        if name in ("surface-status.json", "scenario-status.json"):
            # The runner's own status file, not a browser capture, so it holds no waits to name.
            continue
        stem, _, surface = name[: -len(".json")].rpartition("-")
        yield stem, surface, os.path.join(run_dir, name)


def main():
    if len(sys.argv) < 2:
        print("usage: stamp-waits.py <run-dir> [...run-dir]")
        return 2
    rows = []
    declared = {}
    for run_dir in sys.argv[1:]:
        for stem, surface, path in sides(run_dir):
            cap = read(path)
            waits = cap.get("appliedWaits") or {}
            meta = cap.get("capture") or {}
            rows.append((os.path.basename(run_dir), stem, surface, meta.get("settleMs"),
                         waits.get("postNavigationSettleMs"), waits.get("readyPollCeilingMs"),
                         waits.get("readyPollApplied"), cap.get("ready"), bool(waits),
                         waits.get("declaredSettleMs"), waits.get("declaredSettleApplied")))
            declared.setdefault(stem, set()).add(meta.get("settleMs"))
    print("WAIT_STAMPS sides=%d stamped=%d unstamped=%d"
          % (len(rows), sum(1 for r in rows if r[8]), sum(1 for r in rows if not r[8])))
    print("SIDES | scenario-surface | capture.settleMs | postNavMs | readyCeilingMs | readyApplied | ready | declaredMs | declaredApplied")
    for run, stem, surface, s, nav, ceil, applied, ready, has, decl, decl_applied in rows:
        print("WAIT %s %s-%s settleMs=%s postNav=%s ceiling=%s pollApplied=%s ready=%s declaredMs=%s declaredApplied=%s%s"
              % (run, stem, surface, s, nav, ceil, applied, ready, decl, decl_applied,
                 "" if has else " APPLIED_WAITS_ABSENT"))
    per_side = {stem: {r[3] for r in rows if r[1] == stem} for stem, _ in declared.items()}
    for stem, values in sorted(per_side.items()):
        print("SAME_WAIT %s values=%s comparable_across_sides=%s"
              % (stem, sorted(str(v) for v in values), len(values) == 1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
