#!/usr/bin/env python3
"""Appends the Direction sentence to the WF-28 and WF-30 divergence cells (cell 3 of 6)."""
import os

ROWS = "rust/parity/workflow/LEDGER-ROWS-workflow-tier-2026-12-06.md"

ADDITIONS = {
    "| WF-28 |": (
        "Direction: this is not a capture Qoder can produce, so it does not close here - the number is "
        "three cited directories and zero tracked files in any tree, and the fix belongs to the emitter at "
        "`rust/parity/coverage-census-2026-12-05/workflow/emit-workflow-rows.py:57-58`, which either drops "
        "those `CITED_DIRS` entries or the census lane commits them; nothing under `rust/parity/workflow/**` "
        "is missing, so the row carries no measurement debt for this tier."
    ),
    "| WF-30 |": (
        "Direction: one missing type registration, not an open question - the deciding numbers are 13 "
        "reference names against 12 port names with exactly one side-only entry, so the row closes either "
        "when the port declares `GettingStartedWorkflowPreviewTrigger` beside its siblings at "
        "`rust/crates/server/src/metadata/api/selection.rs:2053,2055` (that file is meta-converge's, so this "
        "lane reports rather than edits) or when the coordinator folds it into the WF-8 type-name denominator."
    ),
}

with open(ROWS, encoding="utf-8") as handle:
    lines = handle.readlines()

done = []
for index, line in enumerate(lines):
    for prefix, addition in ADDITIONS.items():
        if not line.startswith(prefix):
            continue
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if len(cells) != 6 or not all(cells):
            raise SystemExit("%s does not parse as 6 filled cells: %d" % (prefix, len(cells)))
        if "Direction:" in cells[2]:
            raise SystemExit("%s row already carries a Direction" % prefix)
        cells[2] = cells[2] + " " + addition
        lines[index] = "| " + " | ".join(cells) + " |\n"
        done.append(prefix)

if sorted(done) != sorted(ADDITIONS):
    raise SystemExit("only patched %s" % done)

with open(ROWS, "w", encoding="utf-8") as handle:
    handle.writelines(lines)
print("DIRECTION_ROWS=%s" % ",".join(sorted(done)))
